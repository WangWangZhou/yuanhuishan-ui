//! Win32 窗口、鼠标事件、DPI 与上屏：`PlatformWindow` 的 Windows 实现。
//!
//! 上屏纪律（开发文档 §17 红线 3）：
//! - **一次 `StretchDIBits`** 把整帧交给 GDI，不跨边界逐像素操作；
//! - RGBA → BGRA 换序在平台层内部完成，上层只给预乘 RGBA；
//! - 失败返回 [`PresentError`]，不 panic。
//!
//! 事件纪律（W2/D9）：
//! - 平台层只做「Win32 消息 → 平台无关 [`PointerEvent`]」的翻译，**不含业务状态机**；
//! - 鼠标按下即 `SetCapture`，保证拖出窗口仍能收到 `WM_MOUSEMOVE` / `WM_LBUTTONUP`；
//! - `Esc` 与 `WM_CAPTURECHANGED` 都翻译成 `Cancel`，由 core 状态机决定语义。
//!
//! 重绘与 DPI（W4/D18–D19）：
//! - 最近一帧 BGRA 存在 `WindowState`，`WM_PAINT` / `WM_PRINTCLIENT` 都能重放，
//!   因此 `PrintWindow` 抓回与离屏 Pixmap 一致；
//! - 进程启动时设 Per-Monitor V2 DPI 感知；`WM_DPICHANGED` 按系统建议矩形缩放。

use std::collections::VecDeque;
use std::ffi::{c_void, OsStr};
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;
use std::ptr::null_mut;
use std::sync::OnceLock;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, GetDC, ReleaseDC, StretchDIBits, BITMAPINFO, BITMAPINFOHEADER, BI_RGB,
    DIB_RGB_COLORS, HBRUSH, HDC, PAINTSTRUCT, SRCCOPY,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    AdjustWindowRectExForDpi, GetDpiForSystem, GetDpiForWindow, SetProcessDpiAwarenessContext,
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect,
    GetWindowLongPtrW, LoadCursorW, PeekMessageW, PostQuitMessage, RegisterClassW,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, TranslateMessage, CREATESTRUCTW, CS_HREDRAW,
    CS_VREDRAW, CW_USEDEFAULT, GWLP_USERDATA, IDC_ARROW, MSG, PM_REMOVE, SWP_NOACTIVATE,
    SWP_NOZORDER, SW_SHOW, WINDOW_EX_STYLE, WM_CAPTURECHANGED, WM_DESTROY, WM_DPICHANGED,
    WM_ERASEBKGND, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_NCCREATE, WM_PAINT,
    WM_PRINT, WM_PRINTCLIENT, WM_QUIT, WM_RBUTTONDOWN, WM_RBUTTONUP, WNDCLASSW,
    WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

use yuanhuishan_core::color::rgba_buf_to_bgra;
use yuanhuishan_core::event::{MouseButton, PointerEvent};
use yuanhuishan_core::platform::{PlatformWindow, PresentError};

/// 事件队列上限：应用长时间不取事件时丢弃最旧的，避免无界增长。
const MAX_QUEUED_EVENTS: usize = 1024;

static DPI_INIT: OnceLock<()> = OnceLock::new();

/// 进程级 DPI 感知只需设置一次；必须在创建任何窗口之前。
fn enable_dpi_awareness() {
    DPI_INIT.get_or_init(|| unsafe {
        // 已由宿主程序设置过会失败，属正常。
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    });
}

#[derive(Default)]
struct WindowState {
    events: VecDeque<PointerEvent>,
    /// 最近一帧的预乘 BGRA；`WM_PAINT` / `WM_PRINTCLIENT` / `present` 共用。
    frame: Vec<u8>,
    frame_w: u32,
    frame_h: u32,
}

impl WindowState {
    fn push(&mut self, ev: PointerEvent) {
        if self.events.len() >= MAX_QUEUED_EVENTS {
            self.events.pop_front();
        }
        self.events.push_back(ev);
    }

    /// 把最近一帧画到指定 DC。返回 `StretchDIBits` 的原生返回值。
    fn blit(&self, hdc: HDC) -> i32 {
        if self.frame_w == 0 || self.frame_h == 0 || self.frame.is_empty() {
            return 0;
        }
        let (w, h) = (self.frame_w, self.frame_h);
        let bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: w as i32,
                // 负高度 = 自上而下 DIB，与 canvas 原点左上一致。
                biHeight: -(h as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            bmiColors: [Default::default()],
        };
        unsafe {
            StretchDIBits(
                hdc,
                0,
                0,
                w as i32,
                h as i32,
                0,
                0,
                w as i32,
                h as i32,
                Some(self.frame.as_ptr() as *const c_void),
                &bmi,
                DIB_RGB_COLORS,
                SRCCOPY,
            )
        }
    }
}

/// Win32 窗口句柄 + 事件队列 + 最近一帧。
pub struct Win32Window {
    hwnd: HWND,
    width: u32,
    height: u32,
    /// 事件与帧缓冲放在堆上：地址稳定，`wnd_proc` 通过 `GWLP_USERDATA` 拿到它。
    state: Box<WindowState>,
}

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect()
}

/// `WM_MOUSEMOVE` / `WM_LBUTTON*` 的 lparam 解码：低 16 位 x、高 16 位 y（有符号）。
fn lparam_point(lparam: LPARAM) -> (f32, f32) {
    let v = lparam.0 as u32;
    let x = (v & 0xFFFF) as u16 as i16;
    let y = ((v >> 16) & 0xFFFF) as u16 as i16;
    (x as f32, y as f32)
}

unsafe fn with_state<R>(hwnd: HWND, f: impl FnOnce(&mut WindowState) -> R) -> Option<R> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WindowState;
    ptr.as_mut().map(f)
}

unsafe fn push_event(hwnd: HWND, ev: PointerEvent) {
    with_state(hwnd, |state| state.push(ev));
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_NCCREATE => {
            // 窗口创建期间绑定状态指针；之后所有消息都从这里取。
            let cs = lparam.0 as *const CREATESTRUCTW;
            if let Some(cs) = cs.as_ref() {
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, cs.lpCreateParams as isize);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            let hdc = BeginPaint(hwnd, &mut ps);
            with_state(hwnd, |state| {
                let _ = state.blit(hdc);
            });
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        // `WM_PRINT` / `PrintWindow(flags = 0)` 走这里：把最近一帧原样交回。
        // （`PW_RENDERFULLCONTENT` 由 DWM 直接抓表面，不经过窗口过程。）
        WM_PRINT | WM_PRINTCLIENT => {
            let hdc = HDC(wparam.0 as *mut c_void);
            with_state(hwnd, |state| {
                let _ = state.blit(hdc);
            });
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1), // 整帧由 present 覆盖，避免闪烁
        WM_DPICHANGED => {
            let suggested = lparam.0 as *const RECT;
            if let Some(r) = suggested.as_ref() {
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    r.left,
                    r.top,
                    (r.right - r.left).max(1),
                    (r.bottom - r.top).max(1),
                    SWP_NOZORDER | SWP_NOACTIVATE,
                );
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_LBUTTONDOWN => {
            let (x, y) = lparam_point(lparam);
            push_event(
                hwnd,
                PointerEvent::Down {
                    x,
                    y,
                    button: MouseButton::Left,
                },
            );
            SetCapture(hwnd);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_LBUTTONUP => {
            let (x, y) = lparam_point(lparam);
            push_event(
                hwnd,
                PointerEvent::Up {
                    x,
                    y,
                    button: MouseButton::Left,
                },
            );
            let _ = ReleaseCapture();
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_RBUTTONDOWN => {
            let (x, y) = lparam_point(lparam);
            push_event(
                hwnd,
                PointerEvent::Down {
                    x,
                    y,
                    button: MouseButton::Right,
                },
            );
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_RBUTTONUP => {
            let (x, y) = lparam_point(lparam);
            push_event(
                hwnd,
                PointerEvent::Up {
                    x,
                    y,
                    button: MouseButton::Right,
                },
            );
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_MOUSEMOVE => {
            let (x, y) = lparam_point(lparam);
            push_event(hwnd, PointerEvent::Move { x, y });
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_KEYDOWN if wparam.0 == VK_ESCAPE.0 as usize => {
            push_event(hwnd, PointerEvent::Cancel);
            let _ = ReleaseCapture();
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        // 捕获被系统/其他窗口抢走（Alt+Tab 等）：取消当前拖拽。
        WM_CAPTURECHANGED => {
            push_event(hwnd, PointerEvent::Cancel);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

impl Win32Window {
    /// 创建固定客户区大小的窗口并立即显示。
    ///
    /// 返回 `None` 表示 Win32 创建失败（正常路径不 panic）。
    pub fn new(title: &str, width: u32, height: u32) -> Option<Self> {
        Self::create(title, width, height, true)
    }

    /// 创建不显示的窗口（集成测试 / 后台离屏窗口用）。
    pub fn new_hidden(title: &str, width: u32, height: u32) -> Option<Self> {
        Self::create(title, width, height, false)
    }

    fn create(title: &str, width: u32, height: u32, visible: bool) -> Option<Self> {
        if width == 0 || height == 0 {
            return None;
        }
        enable_dpi_awareness();

        let hinstance = unsafe { GetModuleHandleW(None) }
            .ok()
            .map(|h| HINSTANCE(h.0))?;
        let class_name = wide("yuanhuishan_window");
        let title = wide(title);

        let wc = WNDCLASSW {
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: Default::default(),
            hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default(),
            hbrBackground: HBRUSH(null_mut()),
            lpszMenuName: PCWSTR::null(),
            lpszClassName: PCWSTR(class_name.as_ptr()),
        };
        // 重复注册同一类名会失败，属正常（多窗口共用类）。
        unsafe {
            RegisterClassW(&wc);
        }

        let style = if visible {
            WS_OVERLAPPEDWINDOW | WS_VISIBLE
        } else {
            WS_OVERLAPPEDWINDOW
        };
        let ex_style = WINDOW_EX_STYLE::default();

        // 客户区精确等于 width×height：把窗口边框算进去，避免上屏被裁掉。
        let mut rect = RECT {
            left: 0,
            top: 0,
            right: width as i32,
            bottom: height as i32,
        };
        unsafe {
            let dpi = GetDpiForSystem();
            let _ = AdjustWindowRectExForDpi(&mut rect, style, false, ex_style, dpi);
        }
        let win_w = (rect.right - rect.left).max(width as i32);
        let win_h = (rect.bottom - rect.top).max(height as i32);

        let mut state = Box::new(WindowState::default());
        let state_ptr = (&mut *state as *mut WindowState).cast::<c_void>();

        let hwnd = unsafe {
            CreateWindowExW(
                ex_style,
                PCWSTR(class_name.as_ptr()),
                PCWSTR(title.as_ptr()),
                style,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                win_w,
                win_h,
                None,
                None,
                hinstance,
                Some(state_ptr),
            )
        }
        .ok()?;
        if visible {
            unsafe {
                let _ = ShowWindow(hwnd, SW_SHOW);
            }
        }

        Some(Self {
            hwnd,
            width,
            height,
            state,
        })
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    /// 当前窗口 DPI 缩放（1.0 = 96 DPI）。文字系统按它缩放字号。
    pub fn dpi_scale(&self) -> f32 {
        let dpi = unsafe { GetDpiForWindow(self.hwnd) };
        if dpi == 0 {
            1.0
        } else {
            dpi as f32 / 96.0
        }
    }

    /// 处理当前线程所有待处理消息（非阻塞）。返回 false 表示收到 `WM_QUIT`。
    ///
    /// 只读 `self.hwnd`，事件通过 `wnd_proc` 写入 `state`，因此取 `&self` 即可；
    /// 调用方随后用 [`Self::take_events`] 取事件，避免同一时刻持有两个可变借用。
    pub fn pump(&self) -> bool {
        let mut msg = MSG::default();
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT {
                    return false;
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        true
    }

    /// 取走自上次调用以来累积的指针事件（FIFO）。
    pub fn take_events(&mut self) -> Vec<PointerEvent> {
        self.state.events.drain(..).collect()
    }
}

impl PlatformWindow for Win32Window {
    fn size(&self) -> (u32, u32) {
        let mut rect = Default::default();
        if unsafe { GetClientRect(self.hwnd, &mut rect) }.is_ok() {
            let w = (rect.right - rect.left).max(0) as u32;
            let h = (rect.bottom - rect.top).max(0) as u32;
            if w > 0 && h > 0 {
                return (w, h);
            }
        }
        (self.width, self.height)
    }

    fn present(&mut self, rgba: &[u8], w: u32, h: u32) -> Result<(), PresentError> {
        let expected = (w as usize) * (h as usize) * 4;
        if w == 0 || h == 0 || rgba.len() != expected {
            return Err(PresentError::BufferSize {
                expected,
                actual: rgba.len(),
            });
        }

        // 一次换序：预乘 RGBA -> Windows DIB 的 BGRA，同时留作重绘帧。
        self.state.frame.resize(expected, 0);
        rgba_buf_to_bgra(&mut self.state.frame, rgba);
        self.state.frame_w = w;
        self.state.frame_h = h;

        unsafe {
            let hdc = GetDC(self.hwnd);
            if hdc.0.is_null() {
                return Err(PresentError::Native(0));
            }
            let written = self.state.blit(hdc);
            let _ = ReleaseDC(self.hwnd, hdc);
            if written == 0 || written == -1 {
                return Err(PresentError::Native(written));
            }
        }
        Ok(())
    }
}

impl Drop for Win32Window {
    fn drop(&mut self) {
        unsafe {
            // 先断开状态指针，再销毁窗口，避免销毁期间的消息访问已释放内存。
            SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lparam_decodes_positive_and_negative_points() {
        let x = 300i32;
        let y = 200i32;
        let packed = LPARAM((((y as u32) << 16) | (x as u32 & 0xFFFF)) as isize);
        assert_eq!(lparam_point(packed), (300.0, 200.0));

        // 负坐标（拖出窗口但仍有鼠标捕获）
        let x = -40i32;
        let y = -10i32;
        let packed = LPARAM(((((y as u32) & 0xFFFF) << 16) | (x as u32 & 0xFFFF)) as isize);
        assert_eq!(lparam_point(packed), (-40.0, -10.0));
    }

    #[test]
    fn event_queue_is_bounded() {
        let mut s = WindowState::default();
        for i in 0..(MAX_QUEUED_EVENTS + 10) {
            s.push(PointerEvent::Move {
                x: i as f32,
                y: 0.0,
            });
        }
        assert_eq!(s.events.len(), MAX_QUEUED_EVENTS, "队列必须有界");
        // 丢的是最旧的，队首应是第 10 个事件
        assert_eq!(
            s.events.front(),
            Some(&PointerEvent::Move { x: 10.0, y: 0.0 })
        );
    }

    #[test]
    fn empty_state_blit_is_noop() {
        let s = WindowState::default();
        let hdc = HDC(null_mut());
        assert_eq!(s.blit(hdc), 0);
    }
}

//! Win32 窗口、鼠标事件与上屏：`PlatformWindow` 的 Windows 实现。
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
//! 说明：M0 用普通窗口 + `StretchDIBits` 验证颜色链路；桌面级逐像素透明
//! （`WS_EX_LAYERED` + `UpdateLayeredWindow`）留到全屏遮罩真上屏时再评估。

use std::collections::VecDeque;
use std::ffi::{c_void, OsStr};
use std::mem::size_of;
use std::os::windows::ffi::OsStrExt;
use std::ptr::null_mut;

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    GetDC, ReleaseDC, StretchDIBits, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBRUSH,
    SRCCOPY,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture, VK_ESCAPE};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetClientRect,
    GetWindowLongPtrW, LoadCursorW, PeekMessageW, PostQuitMessage, RegisterClassW,
    SetWindowLongPtrW, ShowWindow, TranslateMessage, CREATESTRUCTW, CS_HREDRAW, CS_VREDRAW,
    CW_USEDEFAULT, GWLP_USERDATA, IDC_ARROW, MSG, PM_REMOVE, SW_SHOW, WINDOW_EX_STYLE,
    WM_CAPTURECHANGED, WM_DESTROY, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
    WM_NCCREATE, WM_QUIT, WM_RBUTTONDOWN, WM_RBUTTONUP, WNDCLASSW, WS_OVERLAPPEDWINDOW, WS_VISIBLE,
};

use yuanhuishan_core::color::rgba_buf_to_bgra;
use yuanhuishan_core::event::{MouseButton, PointerEvent};
use yuanhuishan_core::platform::{PlatformWindow, PresentError};

/// 事件队列上限：应用长时间不取事件时丢弃最旧的，避免无界增长。
const MAX_QUEUED_EVENTS: usize = 1024;

#[derive(Default)]
struct WindowState {
    events: VecDeque<PointerEvent>,
}

impl WindowState {
    fn push(&mut self, ev: PointerEvent) {
        if self.events.len() >= MAX_QUEUED_EVENTS {
            self.events.pop_front();
        }
        self.events.push_back(ev);
    }
}

/// Win32 窗口句柄 + 事件队列 + 可复用的 BGRA 上屏缓冲。
pub struct Win32Window {
    hwnd: HWND,
    width: u32,
    height: u32,
    /// 事件队列放在堆上：地址稳定，`wnd_proc` 通过 `GWLP_USERDATA` 拿到它。
    state: Box<WindowState>,
    /// 上屏缓冲：避免每帧分配。RGBA → BGRA 换序在这里完成。
    bgra: Vec<u8>,
}

fn wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
}

/// `WM_MOUSEMOVE` / `WM_LBUTTON*` 的 lparam 解码：低 16 位 x、高 16 位 y（有符号）。
fn lparam_point(lparam: LPARAM) -> (f32, f32) {
    let v = lparam.0 as u32;
    let x = (v & 0xFFFF) as u16 as i16;
    let y = ((v >> 16) & 0xFFFF) as u16 as i16;
    (x as f32, y as f32)
}

unsafe fn push_event(hwnd: HWND, ev: PointerEvent) {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut WindowState;
    if let Some(state) = ptr.as_mut() {
        state.push(ev);
    }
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
        WM_LBUTTONDOWN => {
            let (x, y) = lparam_point(lparam);
            push_event(hwnd, PointerEvent::Down { x, y, button: MouseButton::Left });
            SetCapture(hwnd);
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_LBUTTONUP => {
            let (x, y) = lparam_point(lparam);
            push_event(hwnd, PointerEvent::Up { x, y, button: MouseButton::Left });
            let _ = ReleaseCapture();
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_RBUTTONDOWN => {
            let (x, y) = lparam_point(lparam);
            push_event(hwnd, PointerEvent::Down { x, y, button: MouseButton::Right });
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_RBUTTONUP => {
            let (x, y) = lparam_point(lparam);
            push_event(hwnd, PointerEvent::Up { x, y, button: MouseButton::Right });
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
        // 背景不清除：重绘由上层主动 present 控制，避免 DefWindowProc 擦成白底。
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
        let hinstance = unsafe { GetModuleHandleW(None) }.ok().map(|h| HINSTANCE(h.0))?;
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

        let mut state = Box::new(WindowState::default());
        let state_ptr = (&mut *state as *mut WindowState).cast::<c_void>();

        let hwnd = unsafe {
            CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                PCWSTR(class_name.as_ptr()),
                PCWSTR(title.as_ptr()),
                style,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                width as i32,
                height as i32,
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

        Some(Self { hwnd, width, height, state, bgra: Vec::new() })
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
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
            return Err(PresentError::BufferSize { expected, actual: rgba.len() });
        }

        // 一次换序：预乘 RGBA -> Windows DIB 的 BGRA。
        self.bgra.resize(expected, 0);
        rgba_buf_to_bgra(&mut self.bgra, rgba);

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
            let hdc = GetDC(self.hwnd);
            if hdc.0.is_null() {
                return Err(PresentError::Native(0));
            }
            let written = StretchDIBits(
                hdc,
                0,
                0,
                w as i32,
                h as i32,
                0,
                0,
                w as i32,
                h as i32,
                Some(self.bgra.as_ptr() as *const c_void),
                &bmi,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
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
            s.push(PointerEvent::Move { x: i as f32, y: 0.0 });
        }
        assert_eq!(s.events.len(), MAX_QUEUED_EVENTS, "队列必须有界");
        // 丢的是最旧的，队首应是第 10 个事件
        assert_eq!(s.events.front(), Some(&PointerEvent::Move { x: 10.0, y: 0.0 }));
    }
}

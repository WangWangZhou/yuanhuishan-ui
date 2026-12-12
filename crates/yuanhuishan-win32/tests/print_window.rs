//! W4 / D18 集成测试：`PrintWindow` 抓回的像素必须与离屏 Pixmap 一致。
//!
//! 做法：
//! 1. 创建隐藏窗口，移到屏幕外再显示，`present` 一帧
//!    （左上红块、右下绿块，用于抓方向错误）；
//! 2. 建 32bpp 顶向下 DIB，`PrintWindow`（`PW_CLIENTONLY | PW_RENDERFULLCONTENT`）
//!    让 DWM 交回已合成的客户区表面；
//! 3. 逐像素比对（忽略 alpha，GDI 不保留 alpha），并单独断言四角方向。
//!
//! 窗口移到屏幕外再显示，避免测试时弹窗；DWM 仍会合成其表面。
//! `WM_PRINT` 路径由 `window_win.rs` 处理，覆盖不支持 `PW_RENDERFULLCONTENT`
//! 的旧系统与 `PrintWindow(flags = 0)` 调用。

#![cfg(windows)]

use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GdiFlush, GetDC, ReleaseDC,
    SelectObject, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HGDIOBJ,
};
use windows::Win32::Storage::Xps::{PrintWindow, PRINT_WINDOW_FLAGS, PW_CLIENTONLY};
use windows::Win32::UI::WindowsAndMessaging::{
    SendMessageW, SetWindowPos, ShowWindow, PW_RENDERFULLCONTENT, SWP_NOACTIVATE, SWP_NOSIZE,
    SWP_NOZORDER, SW_SHOW, WM_DPICHANGED,
};

use yuanhuishan_core::backend::BackendKind;
use yuanhuishan_core::canvas::Canvas2D;
use yuanhuishan_core::color::Rgba;
use yuanhuishan_core::platform::PlatformWindow;
use yuanhuishan_runtime::BackendRegistry;
use yuanhuishan_win32::Win32Window;

const W: u32 = 200;
const H: u32 = 100;

fn dib_info(w: u32, h: u32) -> BITMAPINFO {
    BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w as i32,
            biHeight: -(h as i32), // 顶向下，与屏幕坐标一致
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        bmiColors: [Default::default()],
    }
}

/// 用 PrintWindow 抓回窗口客户区，返回 BGRA（GDI 的字节序）。
unsafe fn capture_bgra(hwnd: HWND, w: u32, h: u32) -> Vec<u8> {
    let screen = GetDC(HWND::default());
    let mem = CreateCompatibleDC(screen);
    let _ = ReleaseDC(HWND::default(), screen);

    let bmi = dib_info(w, h);
    let mut bits: *mut std::ffi::c_void = std::ptr::null_mut();
    let hbmp = CreateDIBSection(mem, &bmi, DIB_RGB_COLORS, &mut bits, HANDLE::default(), 0)
        .expect("CreateDIBSection 失败");
    let old = SelectObject(mem, HGDIOBJ(hbmp.0));

    // PW_RENDERFULLCONTENT 让 DWM 交回已合成表面；PW_CLIENTONLY 只要客户区，
    // 与 Pixmap 尺寸一一对应。两者可组合（值按位或）。
    let flags = PRINT_WINDOW_FLAGS(PW_CLIENTONLY.0 | PW_RENDERFULLCONTENT);
    let ok = PrintWindow(hwnd, mem, flags);
    let _ = GdiFlush();

    let out = if ok.as_bool() {
        std::slice::from_raw_parts(bits as *const u8, (w * h * 4) as usize).to_vec()
    } else {
        Vec::new()
    };

    SelectObject(mem, old);
    let _ = DeleteObject(HGDIOBJ(hbmp.0));
    let _ = DeleteDC(mem);
    out
}

fn bgra_to_rgba(bgra: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bgra.len());
    for p in bgra.as_chunks::<4>().0 {
        out.extend_from_slice(&[p[2], p[1], p[0], 255]);
    }
    out
}

fn pixel(rgba: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
    let off = ((y * w + x) * 4) as usize;
    [rgba[off], rgba[off + 1], rgba[off + 2], rgba[off + 3]]
}

fn scene() -> Vec<u8> {
    let reg = BackendRegistry::new();
    let backend = reg.create(BackendKind::TinySkia, W, H).expect("tiny-skia");
    let mut canvas = Canvas2D::from_backend(backend);
    canvas.clear(Rgba::new(0x20, 0x20, 0x20, 255));
    canvas.fill_rect(0.0, 0.0, 40.0, 30.0, Rgba::new(255, 0, 0, 255));
    canvas.fill_rect(160.0, 70.0, 40.0, 30.0, Rgba::new(0, 255, 0, 255));
    canvas.rgba_bytes().to_vec()
}

#[test]
fn print_window_matches_pixmap() {
    let mut window =
        Win32Window::new_hidden("yuanhuishan-test-print", W, H).expect("创建隐藏窗口失败");
    assert_eq!(window.size(), (W, H), "客户区必须精确等于请求尺寸（D19）");
    assert!(
        (0.5..=4.0).contains(&window.dpi_scale()),
        "DPI 缩放应在合理范围，实际 {}",
        window.dpi_scale()
    );

    // PrintWindow 对完全隐藏的窗口内容无定义：移到屏幕外再显示，避免弹到桌面。
    unsafe {
        SetWindowPos(
            window.hwnd(),
            None,
            -30_000,
            -30_000,
            0,
            0,
            SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
        )
        .expect("移动窗口到屏幕外失败");
        let _ = ShowWindow(window.hwnd(), SW_SHOW);
    }

    let rgba = scene();
    window.present(&rgba, W, H).expect("present 失败");

    let captured = unsafe { capture_bgra(window.hwnd(), W, H) };
    assert_eq!(captured.len(), (W * H * 4) as usize, "PrintWindow 抓回为空");
    let got = bgra_to_rgba(&captured);

    // 方向：左上红、右下绿
    let [r, g, b, _] = pixel(&got, W, 0, 0);
    assert!(
        r > 240 && g < 20 && b < 20,
        "左上角应为红色，实际 {r},{g},{b}"
    );
    let [r, g, b, _] = pixel(&got, W, W - 1, H - 1);
    assert!(
        g > 240 && r < 20 && b < 20,
        "右下角应为绿色，实际 {r},{g},{b}"
    );

    // 全图：忽略 alpha；容差 3 覆盖 GDI/色彩管理微小差异。
    let (a, _) = got.as_chunks::<4>();
    let (e, _) = rgba.as_chunks::<4>();
    let diff = a
        .iter()
        .zip(e)
        .filter(|(x, y)| (0..3).any(|i| x[i].abs_diff(y[i]) > 3))
        .count();
    let sim = 1.0 - diff as f64 / a.len() as f64;
    assert!(sim >= 0.98, "PrintWindow 与 Pixmap 相似度 {sim:.4} < 0.98");
}

#[test]
fn dpi_change_message_resizes_window() {
    let window = Win32Window::new_hidden("yuanhuishan-test-dpi", W, H).expect("创建隐藏窗口失败");
    let hwnd = window.hwnd();

    // WM_DPICHANGED 只能用 SendMessage 同步发送（PostMessage 会返回 0x80070487）。
    let suggested = RECT {
        left: 0,
        top: 0,
        right: (W + 120) as i32,
        bottom: (H + 80) as i32,
    };
    unsafe {
        SendMessageW(
            hwnd,
            WM_DPICHANGED,
            WPARAM(0),
            LPARAM(&suggested as *const RECT as isize),
        );
    }
    let (w, h) = window.size();
    assert!(w > W && h > H, "WM_DPICHANGED 后客户区应变大，实际 {w}x{h}");
}

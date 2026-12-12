//! M0 骨架示例：把像素画到屏幕上。
//!
//! 链路（计划文档 W1 / D3–D5）：
//!   BackendRegistry → TinySkiaBackend → Canvas2D → 预乘 RGBA
//!   → Win32Window::present（一次 StretchDIBits）→ 屏幕
//!
//! 运行：
//!   cargo run -p yuanhuishan-win32 --example overlay

use std::time::Duration;

use yuanhuishan_core::backend::BackendKind;
use yuanhuishan_core::canvas::Canvas2D;
use yuanhuishan_core::color::Rgba;
use yuanhuishan_core::platform::PlatformWindow;
use yuanhuishan_runtime::BackendRegistry;

const W: u32 = 640;
const H: u32 = 480;

#[cfg(windows)]
fn main() {
    use yuanhuishan_win32::Win32Window;

    let mut window = match Win32Window::new("yuanhuishan — M0 overlay", W, H) {
        Some(w) => w,
        None => {
            eprintln!("创建 Win32 窗口失败");
            return;
        }
    };

    let reg = BackendRegistry::new();
    let backend = match reg.create(BackendKind::TinySkia, W, H) {
        Some(b) => b,
        None => {
            eprintln!("tiny-skia 后端不可用（需要 feature backend-tiny-skia）");
            return;
        }
    };
    let mut canvas = Canvas2D::from_backend(backend);
    // 半透明全屏遮罩 + 两个彩色半透明矩形（彩色用例才能暴露双预乘偏色）。
    canvas.clear(Rgba::new(0, 0, 0, 128));
    canvas.fill_rect(40.0, 40.0, 240.0, 120.0, Rgba::new(255, 102, 0, 200));
    canvas.fill_rect(320.0, 40.0, 240.0, 120.0, Rgba::new(0, 120, 255, 128));

    if let Err(e) = window.present(canvas.rgba_bytes(), W, H) {
        eprintln!("上屏失败：{e}");
        return;
    }

    // M0 的最小消息循环：每帧重绘一次，避免窗口重绘后内容丢失。
    while window.pump() {
        let _ = window.present(canvas.rgba_bytes(), W, H);
        std::thread::sleep(Duration::from_millis(16));
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("M0 overlay 示例仅支持 Windows（N0 单端阶段）");
}

//! M2 命门演示：DirectWrite 把英文 / 中文 / emoji 画到屏幕上。
//!
//! 运行：
//!   cargo run -p yuanhuishan-win32 --example text

use std::time::Duration;

use yuanhuishan_core::backend::BackendKind;
use yuanhuishan_core::canvas::Canvas2D;
use yuanhuishan_core::color::Rgba;
use yuanhuishan_core::platform::PlatformWindow;
use yuanhuishan_runtime::BackendRegistry;

const W: u32 = 720;
const H: u32 = 320;

#[cfg(windows)]
fn main() {
    use yuanhuishan_win32::text_win::DirectWriteText;
    use yuanhuishan_win32::Win32Window;

    let mut window = match Win32Window::new("yuanhuishan — M2 text", W, H) {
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

    let text = match DirectWriteText::new(1.0) {
        Some(t) => t,
        None => {
            eprintln!("DirectWrite 初始化失败");
            return;
        }
    };

    canvas.clear(Rgba::new(0x18, 0x18, 0x18, 255));
    canvas.draw_text(
        &text,
        "English: Hello, yuanhuishan",
        32.0,
        32.0,
        32.0,
        Rgba::WHITE,
    );
    canvas.draw_text(
        &text,
        "中文：鸢晖嬗，文字必须出来",
        32.0,
        96.0,
        32.0,
        Rgba::new(0x66, 0xcc, 0xff, 255),
    );
    canvas.draw_text(
        &text,
        "Emoji: 🙂 😀 🚀",
        32.0,
        160.0,
        32.0,
        Rgba::new(0xff, 0xcc, 0x66, 255),
    );
    canvas.draw_text(
        &text,
        "半透明红字 alpha=160",
        32.0,
        224.0,
        24.0,
        Rgba::new(0xff, 0x55, 0x55, 160),
    );

    if let Err(e) = window.present(canvas.rgba_bytes(), W, H) {
        eprintln!("上屏失败：{e}");
        return;
    }

    while window.pump() {
        let _ = window.present(canvas.rgba_bytes(), W, H);
        std::thread::sleep(Duration::from_millis(16));
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("M2 text 示例仅支持 Windows（N0 单端阶段）");
}

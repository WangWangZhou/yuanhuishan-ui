//! {{PROJECT_NAME}} —— 由 `yuanhuishan new` 生成的桌面小工具骨架。
//!
//! 加载 `ui/main.yhs` → 编译 Widget 树 → tiny-skia 离屏渲染 → Win32 上屏。
//! 修改 `ui/main.yhs` 后重新 `cargo run` 即可看到界面变化（HMR 在 W8）。

use std::time::Duration;

use yuanhuishan_core::backend::BackendKind;
use yuanhuishan_core::canvas::Canvas2D;
use yuanhuishan_core::color::Rgba;
use yuanhuishan_core::platform::PlatformWindow;
use yuanhuishan_core::schema::{parse_yhs, SchemaCompiler};
use yuanhuishan_runtime::BackendRegistry;

const W: u32 = 640;
const H: u32 = 360;
const UI: &str = include_str!("../ui/main.yhs");

#[cfg(windows)]
fn main() {
    use yuanhuishan_win32::text_win::DirectWriteText;
    use yuanhuishan_win32::Win32Window;

    let schema = match parse_yhs(UI) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("ui/main.yhs 解析失败：{e:?}");
            return;
        }
    };
    let widgets = match SchemaCompiler::compile(&schema) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("ui/main.yhs 编译失败：{e:?}");
            return;
        }
    };

    let mut window = match Win32Window::new("{{PROJECT_NAME}}", W, H) {
        Some(w) => w,
        None => {
            eprintln!("创建 Win32 窗口失败");
            return;
        }
    };
    let text = match DirectWriteText::new(window.dpi_scale()) {
        Some(t) => t,
        None => {
            eprintln!("DirectWrite 初始化失败");
            return;
        }
    };

    let reg = BackendRegistry::new();
    let backend = match reg.create(BackendKind::TinySkia, W, H) {
        Some(b) => b,
        None => {
            eprintln!("tiny-skia 后端不可用");
            return;
        }
    };
    let mut canvas = Canvas2D::from_backend(backend);

    while window.pump() {
        canvas.clear(Rgba::TRANSPARENT);
        for widget in &widgets {
            widget.paint(&mut canvas, &text);
        }
        if let Err(e) = window.present(canvas.rgba_bytes(), W, H) {
            eprintln!("上屏失败：{e}");
            break;
        }
        std::thread::sleep(Duration::from_millis(16));
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("{{PROJECT_NAME}} 仅支持 Windows（N0 单端阶段）");
}

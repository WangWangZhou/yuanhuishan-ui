//! M1 选区示例：鼠标左键拖出选区框，Esc 取消。
//!
//! 链路（计划文档 W2）：
//!   Win32 鼠标消息 → `Win32Window::take_events` → core `SelectionMachine`
//!   → 重绘 `SelectionRect` → `present`
//!
//! 运行：
//!   cargo run -p yuanhuishan-win32 --example selection

use std::time::Duration;

use yuanhuishan_core::backend::BackendKind;
use yuanhuishan_core::canvas::Canvas2D;
use yuanhuishan_core::color::Rgba;
use yuanhuishan_core::event::{SelectionMachine, SelectionUpdate};
use yuanhuishan_core::geom::Rect;
use yuanhuishan_core::platform::PlatformWindow;
use yuanhuishan_core::text::NoopText;
use yuanhuishan_core::widget::{SelectionRect, Widget};
use yuanhuishan_runtime::BackendRegistry;

const W: u32 = 800;
const H: u32 = 600;

const OVERLAY: Rgba = Rgba::new(0, 0, 0, 96);
const BORDER: Rgba = Rgba::new(0x33, 0x99, 0xff, 255);

fn render(canvas: &mut Canvas2D, selected: Option<Rect>) {
    canvas.clear(OVERLAY);
    if let Some(r) = selected {
        if r.w >= 1.0 && r.h >= 1.0 {
            SelectionRect {
                x: r.x,
                y: r.y,
                w: r.w,
                h: r.h,
                border: BORDER,
                dashed: false,
            }
            .paint(canvas, &NoopText);
        }
    }
}

#[cfg(windows)]
fn main() {
    use yuanhuishan_win32::Win32Window;

    let mut window = match Win32Window::new("yuanhuishan — M1 selection", W, H) {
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

    let mut machine = SelectionMachine::new();
    let mut selected: Option<Rect> = None;

    loop {
        if !window.pump() {
            break;
        }
        for ev in window.take_events() {
            match machine.handle(ev) {
                SelectionUpdate::Started(r) | SelectionUpdate::Changed(r) => {
                    selected = Some(r);
                }
                SelectionUpdate::Committed(r) => {
                    selected = Some(r);
                }
                SelectionUpdate::Cancelled => {
                    selected = None;
                }
                SelectionUpdate::None => {}
            }
        }

        render(&mut canvas, selected);
        if let Err(e) = window.present(canvas.rgba_bytes(), W, H) {
            eprintln!("上屏失败：{e}");
            break;
        }
        std::thread::sleep(Duration::from_millis(8));
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("M1 selection 示例仅支持 Windows（N0 单端阶段）");
}

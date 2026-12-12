//! M3 交互示例：工具栏按钮悬停 / 按下 / 点击回调。
//!
//! 链路（计划文档 W4/D17）：
//!   Win32 鼠标消息 → `Win32Window::take_events` → core `Ui::dispatch`
//!   → 命中按钮 / 更新状态 / 触发回调 → 重绘 → `present`
//!
//! 运行：
//!   cargo run -p yuanhuishan-win32 --example toolbar

use std::time::Duration;

use yuanhuishan_core::backend::BackendKind;
use yuanhuishan_core::canvas::Canvas2D;
use yuanhuishan_core::color::Rgba;
use yuanhuishan_core::platform::PlatformWindow;
use yuanhuishan_core::ui::Ui;
use yuanhuishan_core::widget::Toolbar;
use yuanhuishan_runtime::BackendRegistry;

const W: u32 = 760;
const H: u32 = 220;

#[cfg(windows)]
fn main() {
    use yuanhuishan_win32::text_win::DirectWriteText;
    use yuanhuishan_win32::Win32Window;

    let mut window = match Win32Window::new("yuanhuishan — M3 toolbar", W, H) {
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

    let text = match DirectWriteText::new(window.dpi_scale()) {
        Some(t) => t,
        None => {
            eprintln!("DirectWrite 初始化失败");
            return;
        }
    };

    let mut toolbar = Toolbar::new(
        20.0,
        20.0,
        720.0,
        72.0,
        14.0,
        Rgba::new(0x2a, 0x2a, 0x2a, 255),
    );
    toolbar = toolbar
        .with_button("rect", "矩形", 120.0)
        .with_button("arrow", "箭头", 120.0)
        .with_button("text", "文字", 120.0)
        .with_button("save", "保存", 120.0);
    toolbar.layout_row(10.0, 10.0);

    let mut ui = Ui::new(toolbar);
    let last = std::rc::Rc::new(std::cell::RefCell::new(String::from("（尚未点击）")));
    for id in ["rect", "arrow", "text", "save"] {
        let label = id.to_owned();
        let slot = last.clone();
        // 每个按钮一个独立回调；闭包按稳定 id 注册。
        ui.on_click(id, move || *slot.borrow_mut() = format!("点击了 {label}"));
    }

    loop {
        if !window.pump() {
            break;
        }
        for ev in window.take_events() {
            // 未消费的事件本应继续冒泡给下层（本示例无下层）。
            let _ = ui.dispatch(ev);
        }

        canvas.clear(Rgba::new(0x18, 0x18, 0x18, 255));
        ui.paint(&mut canvas, &text);
        canvas.draw_text(
            &text,
            &format!("最近一次：{}", last.borrow()),
            20.0,
            130.0,
            24.0,
            Rgba::WHITE,
        );

        if let Err(e) = window.present(canvas.rgba_bytes(), W, H) {
            eprintln!("上屏失败：{e}");
            break;
        }
        std::thread::sleep(Duration::from_millis(8));
    }
}

#[cfg(not(windows))]
fn main() {
    eprintln!("M3 toolbar 示例仅支持 Windows（N0 单端阶段）");
}

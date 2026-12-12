//! 控件事件分发：命中测试 → 控件消费 → 回调；未消费事件向上冒泡。
//!
//! 当前场景层只有工具栏。分发顺序（W4 / D17）：
//! 1. 指针事件先给 [`Ui::dispatch`]；
//! 2. 命中最上层按钮 → 工具栏消费，状态更新、左键抬起触发回调；
//! 3. 返回 `false` 表示没消费（点在空白处 / 非左键），调用方继续交给场景层，
//!    例如截图页把它喂给 [`crate::event::SelectionMachine`] —— 这就是冒泡链。
//!
//! 回调按稳定 [`WidgetId`] 注册，控件本身不持有闭包：
//! 这样 `.yhs` 只描述 id 与事件名，宿主侧用同一份 id 绑定行为（开发文档 §4.2）。

use std::collections::HashMap;

use crate::canvas::Canvas2D;
use crate::event::{MouseButton, PointerEvent};
use crate::text::TextSystem;
use crate::widget::{Toolbar, Widget, WidgetId};

type ClickHandler = Box<dyn FnMut()>;

/// 控件场景 + 事件分发器。
pub struct Ui {
    toolbar: Toolbar,
    handlers: HashMap<WidgetId, ClickHandler>,
    hovered: Option<WidgetId>,
    pressed: Option<WidgetId>,
}

impl Ui {
    pub fn new(toolbar: Toolbar) -> Self {
        Self {
            toolbar,
            handlers: HashMap::new(),
            hovered: None,
            pressed: None,
        }
    }

    /// 注册按钮点击回调。重复注册同一 id 会覆盖旧回调。
    pub fn on_click(
        &mut self,
        id: impl Into<WidgetId>,
        handler: impl FnMut() + 'static,
    ) -> &mut Self {
        self.handlers.insert(id.into(), Box::new(handler));
        self
    }

    pub fn toolbar(&self) -> &Toolbar {
        &self.toolbar
    }

    pub fn toolbar_mut(&mut self) -> &mut Toolbar {
        &mut self.toolbar
    }

    pub fn hovered(&self) -> Option<&str> {
        self.hovered.as_deref()
    }

    pub fn pressed(&self) -> Option<&str> {
        self.pressed.as_deref()
    }

    /// 画整个控件场景。
    pub fn paint(&self, c: &mut Canvas2D, ts: &dyn TextSystem) {
        self.toolbar.paint(c, ts);
    }

    fn hit_id(&self, x: f32, y: f32) -> Option<WidgetId> {
        self.toolbar
            .hit_button(x, y)
            .and_then(|i| self.toolbar.button_id(i))
            .map(str::to_owned)
    }

    fn sync_states(&mut self) {
        let hovered = self.index_of(self.hovered.as_deref());
        let pressed = self.index_of(self.pressed.as_deref());
        self.toolbar.set_states(hovered, pressed);
    }

    fn index_of(&self, id: Option<&str>) -> Option<usize> {
        let id = id?;
        self.toolbar.items.iter().position(|item| item.id == id)
    }

    /// 分发一个指针事件。返回 `true` 表示被控件消费，`false` 表示应继续冒泡。
    pub fn dispatch(&mut self, ev: PointerEvent) -> bool {
        match ev {
            PointerEvent::Move { x, y } => {
                let hit = self.hit_id(x, y);
                if hit != self.hovered {
                    self.hovered = hit;
                    self.sync_states();
                }
                // 悬停在控件上视为消费，避免下层做无意义的 hover 处理。
                self.hovered.is_some()
            }
            PointerEvent::Down {
                x,
                y,
                button: MouseButton::Left,
            } => {
                let Some(id) = self.hit_id(x, y) else {
                    return false;
                };
                self.hovered = Some(id.clone());
                self.pressed = Some(id);
                self.sync_states();
                true
            }
            PointerEvent::Up {
                x,
                y,
                button: MouseButton::Left,
            } => {
                let hit = self.hit_id(x, y);
                let was_pressed = self.pressed.take();
                let clicked = match (&was_pressed, &hit) {
                    (Some(p), Some(h)) if p == h => Some(h.clone()),
                    _ => None,
                };
                self.hovered = hit;
                self.sync_states();

                if let Some(id) = clicked {
                    if let Some(handler) = self.handlers.get_mut(&id) {
                        handler();
                    }
                    return true;
                }
                // 按下过但抬起在别处：消费掉，避免下层把它当成取消/新点击。
                was_pressed.is_some() || self.hovered.is_some()
            }
            PointerEvent::Cancel => {
                let had_press = self.pressed.is_some();
                self.pressed = None;
                self.hovered = None;
                self.sync_states();
                had_press
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Rgba;

    fn ui() -> Ui {
        let mut t = Toolbar::new(0.0, 0.0, 260.0, 44.0, 8.0, Rgba::new(0x2a, 0x2a, 0x2a, 255));
        t = t
            .with_button("rect", "矩形", 60.0)
            .with_button("arrow", "箭头", 60.0)
            .with_button("save", "保存", 60.0);
        t.layout_row(6.0, 6.0);
        Ui::new(t)
    }

    fn down(x: f32, y: f32) -> PointerEvent {
        PointerEvent::Down {
            x,
            y,
            button: MouseButton::Left,
        }
    }

    fn up(x: f32, y: f32) -> PointerEvent {
        PointerEvent::Up {
            x,
            y,
            button: MouseButton::Left,
        }
    }

    #[test]
    fn hover_updates_button_state() {
        let mut ui = ui();
        assert!(
            ui.dispatch(PointerEvent::Move { x: 20.0, y: 20.0 }),
            "悬停工具栏应消费"
        );
        assert_eq!(ui.hovered(), Some("rect"));
        assert!(matches!(
            ui.toolbar().items[0].button.state,
            crate::widget::ButtonState::Hovered
        ));

        assert!(
            !ui.dispatch(PointerEvent::Move { x: 500.0, y: 500.0 }),
            "空白处不消费"
        );
        assert_eq!(ui.hovered(), None);
        assert!(matches!(
            ui.toolbar().items[0].button.state,
            crate::widget::ButtonState::Normal
        ));
    }

    #[test]
    fn click_invokes_callback_once() {
        use std::cell::Cell;
        use std::rc::Rc;

        let mut ui = ui();
        let hits = Rc::new(Cell::new(0));
        let h = hits.clone();
        ui.on_click("save", move || h.set(h.get() + 1));

        // 保存按钮：x = 6 + 60 + 6 + 60 + 6 = 138, 宽 60，y=6..38
        assert!(ui.dispatch(down(150.0, 20.0)));
        assert_eq!(ui.pressed(), Some("save"));
        assert!(matches!(
            ui.toolbar().items[2].button.state,
            crate::widget::ButtonState::Pressed
        ));

        assert!(ui.dispatch(up(150.0, 20.0)));
        assert_eq!(hits.get(), 1, "同一点抬起必须触发一次回调");
        assert_eq!(ui.pressed(), None);
        assert_eq!(ui.hovered(), Some("save"));
    }

    #[test]
    fn click_handler_only_fires_for_registered_id() {
        use std::cell::Cell;
        use std::rc::Rc;

        let mut ui = ui();
        let hits = Rc::new(Cell::new(0));
        let h = hits.clone();
        ui.on_click("rect", move || h.set(h.get() + 1));

        ui.dispatch(down(150.0, 20.0)); // save
        ui.dispatch(up(150.0, 20.0));
        assert_eq!(hits.get(), 0, "未注册回调的按钮点击不应误触发");
    }

    #[test]
    fn press_then_release_outside_does_not_click() {
        use std::cell::Cell;
        use std::rc::Rc;

        let mut ui = ui();
        let hits = Rc::new(Cell::new(0));
        let h = hits.clone();
        ui.on_click("rect", move || h.set(h.get() + 1));

        ui.dispatch(down(20.0, 20.0));
        assert!(
            ui.dispatch(up(500.0, 500.0)),
            "已按下时抬起应消费，避免下层误判"
        );
        assert_eq!(hits.get(), 0);
        assert_eq!(ui.pressed(), None);
        assert_eq!(ui.hovered(), None);
    }

    #[test]
    fn cancel_resets_pressed_state() {
        use std::cell::Cell;
        use std::rc::Rc;

        let mut ui = ui();
        let hits = Rc::new(Cell::new(0));
        let h = hits.clone();
        ui.on_click("rect", move || h.set(h.get() + 1));

        assert!(ui.dispatch(down(20.0, 20.0)));
        assert!(ui.dispatch(PointerEvent::Cancel));
        assert_eq!(hits.get(), 0);
        assert_eq!(ui.pressed(), None);
        // 取消后继续抬起不应触发；光标仍停在按钮上，因此是 Hovered 而非 Pressed。
        ui.dispatch(up(20.0, 20.0));
        assert_eq!(hits.get(), 0);
        assert!(matches!(
            ui.toolbar().items[0].button.state,
            crate::widget::ButtonState::Hovered
        ));
    }

    #[test]
    fn unhandled_events_bubble() {
        let mut ui = ui();
        assert!(!ui.dispatch(PointerEvent::Move { x: 500.0, y: 500.0 }));
        assert!(!ui.dispatch(down(500.0, 500.0)));
        assert!(!ui.dispatch(up(500.0, 500.0)));
        assert!(!ui.dispatch(PointerEvent::Cancel));
        // 右键不归工具栏管
        let right_down = PointerEvent::Down {
            x: 20.0,
            y: 20.0,
            button: MouseButton::Right,
        };
        assert!(!ui.dispatch(right_down));
    }

    #[test]
    fn click_only_on_left_button() {
        let mut ui = ui();
        let right_up = PointerEvent::Up {
            x: 20.0,
            y: 20.0,
            button: MouseButton::Right,
        };
        assert!(!ui.dispatch(right_up));
    }
}

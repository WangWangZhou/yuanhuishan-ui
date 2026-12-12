//! 选区事件状态机（纯逻辑，无窗口依赖）。
//!
//! 状态只有两个：`Idle` / `Dragging`。所谓「抬起」「取消」是事件结果，
//! 不是常驻状态——这样取消了也不会有第三个状态需要清理。
//!
//! 平台层（`yuanhuishan-win32`）把 Win32 消息翻译成 [`PointerEvent`]，
//! 业务层只把事件喂给 [`SelectionMachine::handle`]，据此重绘选区。
//!
//! ```
//! use yuanhuishan_core::event::{MouseButton, PointerEvent, SelectionMachine, SelectionUpdate};
//!
//! let mut m = SelectionMachine::new();
//! assert!(matches!(
//!     m.handle(PointerEvent::Down { x: 10.0, y: 10.0, button: MouseButton::Left }),
//!     SelectionUpdate::Started(_)
//! ));
//! assert!(matches!(
//!     m.handle(PointerEvent::Move { x: 60.0, y: 40.0 }),
//!     SelectionUpdate::Changed(_)
//! ));
//! assert!(matches!(
//!     m.handle(PointerEvent::Up { x: 60.0, y: 40.0, button: MouseButton::Left }),
//!     SelectionUpdate::Committed(_)
//! ));
//! ```

use crate::geom::{Point, Rect};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Other,
}

/// 平台无关的指针事件（由 Win32 消息等翻译而来）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PointerEvent {
    Down {
        x: f32,
        y: f32,
        button: MouseButton,
    },
    Move {
        x: f32,
        y: f32,
    },
    Up {
        x: f32,
        y: f32,
        button: MouseButton,
    },
    /// 取消：Esc、窗口失去鼠标捕获、系统中断、应用主动取消。
    Cancel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Idle,
    Dragging,
}

/// `handle` 的返回值。业务层据此决定重绘/提交/清空选区。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SelectionUpdate {
    /// 事件与选区无关（空闲时移动、非左键等）。
    None,
    /// 左键按下，开始拖拽（矩形宽高暂为 0）。
    Started(Rect),
    /// 拖拽中，矩形更新。
    Changed(Rect),
    /// 左键抬起，选区有效并提交。
    Committed(Rect),
    /// 取消（Esc / 失去捕获 / 太小的一次点击）。
    Cancelled,
}

/// 小于该边长的「拖拽」按点击处理，不产生选区。
const MIN_SELECTION_SIZE: f32 = 1.0;

#[derive(Debug, Clone)]
pub struct SelectionMachine {
    phase: Phase,
    origin: Point,
    current: Point,
}

impl SelectionMachine {
    pub fn new() -> Self {
        Self {
            phase: Phase::Idle,
            origin: Point::default(),
            current: Point::default(),
        }
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    pub fn is_dragging(&self) -> bool {
        self.phase == Phase::Dragging
    }

    /// 当前选区矩形；空闲时为 `None`。
    pub fn active_rect(&self) -> Option<Rect> {
        match self.phase {
            Phase::Idle => None,
            Phase::Dragging => Some(self.rect()),
        }
    }

    /// 等价于喂一个 [`PointerEvent::Cancel`]。
    pub fn cancel(&mut self) -> SelectionUpdate {
        self.handle(PointerEvent::Cancel)
    }

    fn rect(&self) -> Rect {
        Rect::from_points(self.origin, self.current)
    }

    /// 状态迁移的唯一入口。
    pub fn handle(&mut self, ev: PointerEvent) -> SelectionUpdate {
        match (self.phase, ev) {
            (
                Phase::Idle,
                PointerEvent::Down {
                    x,
                    y,
                    button: MouseButton::Left,
                },
            ) => {
                self.origin = Point::new(x, y);
                self.current = self.origin;
                self.phase = Phase::Dragging;
                SelectionUpdate::Started(self.rect())
            }
            (Phase::Dragging, PointerEvent::Move { x, y }) => {
                self.current = Point::new(x, y);
                SelectionUpdate::Changed(self.rect())
            }
            (
                Phase::Dragging,
                PointerEvent::Up {
                    x,
                    y,
                    button: MouseButton::Left,
                },
            ) => {
                self.current = Point::new(x, y);
                self.phase = Phase::Idle;
                let rect = self.rect();
                if rect.w < MIN_SELECTION_SIZE || rect.h < MIN_SELECTION_SIZE {
                    // 只点了一下，没有形成选区：按取消处理，避免留下 0 宽/0 高框。
                    SelectionUpdate::Cancelled
                } else {
                    SelectionUpdate::Committed(rect)
                }
            }
            (Phase::Dragging, PointerEvent::Cancel) => {
                self.phase = Phase::Idle;
                SelectionUpdate::Cancelled
            }
            // 空闲态收到取消/移动/抬起、拖拽中收到第二次按下或非左键，均无副作用。
            _ => SelectionUpdate::None,
        }
    }
}

impl Default for SelectionMachine {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
    fn full_drag_commit() {
        let mut m = SelectionMachine::new();
        assert_eq!(m.phase(), Phase::Idle);

        assert_eq!(
            m.handle(down(10.0, 20.0)),
            SelectionUpdate::Started(Rect::new(10.0, 20.0, 0.0, 0.0))
        );
        assert_eq!(m.phase(), Phase::Dragging);

        assert_eq!(
            m.handle(PointerEvent::Move { x: 110.0, y: 80.0 }),
            SelectionUpdate::Changed(Rect::new(10.0, 20.0, 100.0, 60.0))
        );
        assert_eq!(
            m.handle(up(110.0, 80.0)),
            SelectionUpdate::Committed(Rect::new(10.0, 20.0, 100.0, 60.0))
        );
        assert_eq!(m.phase(), Phase::Idle);
        assert_eq!(m.active_rect(), None);
    }

    #[test]
    fn drag_up_left_normalizes_rect() {
        let mut m = SelectionMachine::new();
        m.handle(down(110.0, 80.0));
        assert_eq!(
            m.handle(PointerEvent::Move { x: 10.0, y: 20.0 }),
            SelectionUpdate::Changed(Rect::new(10.0, 20.0, 100.0, 60.0))
        );
        assert_eq!(
            m.handle(up(10.0, 20.0)),
            SelectionUpdate::Committed(Rect::new(10.0, 20.0, 100.0, 60.0))
        );
    }

    #[test]
    fn cancel_while_dragging_discards_selection() {
        let mut m = SelectionMachine::new();
        m.handle(down(10.0, 10.0));
        m.handle(PointerEvent::Move { x: 50.0, y: 50.0 });
        assert_eq!(m.handle(PointerEvent::Cancel), SelectionUpdate::Cancelled);
        assert_eq!(m.phase(), Phase::Idle, "取消后必须回到空闲");
        assert_eq!(m.active_rect(), None);
        // 取消后抬键不应再产生提交
        assert_eq!(m.handle(up(50.0, 50.0)), SelectionUpdate::None);
    }

    #[test]
    fn cancel_in_idle_is_noop() {
        let mut m = SelectionMachine::new();
        assert_eq!(m.handle(PointerEvent::Cancel), SelectionUpdate::None);
        assert_eq!(m.phase(), Phase::Idle);
    }

    #[test]
    fn move_and_up_without_down_are_ignored() {
        let mut m = SelectionMachine::new();
        assert_eq!(
            m.handle(PointerEvent::Move { x: 5.0, y: 5.0 }),
            SelectionUpdate::None
        );
        assert_eq!(m.handle(up(5.0, 5.0)), SelectionUpdate::None);
    }

    #[test]
    fn tiny_click_is_cancelled_not_committed() {
        let mut m = SelectionMachine::new();
        m.handle(down(10.0, 10.0));
        assert_eq!(m.handle(up(10.5, 10.5)), SelectionUpdate::Cancelled);
        assert_eq!(m.phase(), Phase::Idle);
    }

    #[test]
    fn non_left_button_does_not_start() {
        let mut m = SelectionMachine::new();
        let right = PointerEvent::Down {
            x: 1.0,
            y: 1.0,
            button: MouseButton::Right,
        };
        assert_eq!(m.handle(right), SelectionUpdate::None);
        assert_eq!(m.phase(), Phase::Idle);
    }

    #[test]
    fn second_down_while_dragging_is_ignored() {
        let mut m = SelectionMachine::new();
        m.handle(down(10.0, 10.0));
        let before = m.active_rect();
        assert_eq!(m.handle(down(100.0, 100.0)), SelectionUpdate::None);
        assert_eq!(m.active_rect(), before, "拖拽中再次按下不能重置起点");
    }
}

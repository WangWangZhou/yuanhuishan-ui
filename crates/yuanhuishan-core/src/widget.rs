//! 控件层：截图工具只需要这几种，不需要 Slint 那么完整。
//! Widget 只组合 Canvas2D 的绘制调用，自己不碰 tiny-skia 细节。

use crate::canvas::Canvas2D;
use crate::color::Rgba;
use crate::platform::TextSystem;

pub trait Widget {
    fn paint(&self, c: &mut Canvas2D, ts: &dyn TextSystem);
    fn hit_test(&self, x: f32, y: f32) -> bool;
}

/// 全屏半透明遮罩。
pub struct Overlay { pub color: Rgba }
impl Widget for Overlay {
    fn paint(&self, c: &mut Canvas2D, _ts: &dyn TextSystem) {
        c.clear(self.color);
    }
    fn hit_test(&self, _x: f32, _y: f32) -> bool { false }
}

/// 选区框（拖拽中/完成）。
pub struct SelectionRect {
    pub x: f32, pub y: f32, pub w: f32, pub h: f32,
    pub border: Rgba, pub dashed: bool,
}
impl Widget for SelectionRect {
    fn paint(&self, c: &mut Canvas2D, _ts: &dyn TextSystem) {
        c.stroke_rect(self.x, self.y, self.w, self.h, self.border, 2.0, self.dashed);
    }
    fn hit_test(&self, x: f32, y: f32) -> bool {
        x >= self.x && x <= self.x + self.w && y >= self.y && y <= self.y + self.h
    }
}

/// 工具栏按钮。
pub struct Button {
    pub label: String,
    pub x: f32, pub y: f32, pub w: f32, pub h: f32,
    pub bg: Rgba, pub fg: Rgba, pub radius: f32,
}
impl Widget for Button {
    fn paint(&self, c: &mut Canvas2D, ts: &dyn TextSystem) {
        c.fill_rounded_rect(self.x, self.y, self.w, self.h, self.radius, self.bg);
        let fs = 14.0;
        c.draw_text(ts, &self.label, self.x + 8.0, self.y + self.h / 2.0 - fs / 2.0, fs, self.fg);
    }
    fn hit_test(&self, x: f32, y: f32) -> bool {
        x >= self.x && x <= self.x + self.w && y >= self.y && y <= self.y + self.h
    }
}

/// 文字标注。
pub struct TextMark { pub content: String, pub x: f32, pub y: f32, pub color: Rgba }
impl Widget for TextMark {
    fn paint(&self, c: &mut Canvas2D, ts: &dyn TextSystem) {
        c.draw_text(ts, &self.content, self.x, self.y, 20.0, self.color);
    }
    fn hit_test(&self, _x: f32, _y: f32) -> bool { false }
}

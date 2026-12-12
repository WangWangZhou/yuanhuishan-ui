// few-shot 范例：一个「完整正确」的 Button 控件。
// 照着它写新控件，比看规格文档更快做出对的东西。
// 归属 yuanhuishan-core，零引擎类型 —— 只经 Canvas2D（背后 CanvasBackend）。

use crate::canvas::Canvas2D;
use crate::color::Rgba;
use crate::text::TextSystem;
use crate::widget::{Widget, WidgetId, Rect, HitResult};

#[derive(Debug, Clone)]
pub struct Button {
    id: WidgetId,
    rect: Rect,
    label: String,
    bg: Rgba,
    fg: Rgba,
    radius: f32,
    enabled: bool,
}

impl Button {
    pub fn new(id: impl Into<WidgetId>, rect: Rect, label: impl Into<String>) -> Self {
        Self {
            id: id.into(), rect, label: label.into(),
            bg: Rgba::from_hex("#3399FF"), fg: Rgba::WHITE,
            radius: 6.0, enabled: true,
        }
    }
    pub fn set_enabled(&mut self, v: bool) { self.enabled = v; }
}

impl Widget for Button {
    fn id(&self) -> &WidgetId { &self.id }
    fn bounds(&self) -> Rect { self.rect }

    fn hit_test(&self, x: f32, y: f32) -> HitResult {
        if self.enabled && self.rect.contains(x, y) {
            HitResult::Hit(self.id.clone())
        } else {
            HitResult::Miss
        }
    }

    fn paint(&self, canvas: &mut Canvas2D, ts: &dyn TextSystem) {
        let r = self.rect;
        let bg = if self.enabled { self.bg } else { Rgba::from_hex("#CCCCCC") };
        canvas.fill_rounded_rect(r.x, r.y, r.w, r.h, self.radius, bg);
        // 文字经注入的 TextSystem，core 不知道 DirectWrite 还是 skia
        let tw = ts.measure(&self.label, 14.0).0;
        let tx = r.x + (r.w - tw) / 2.0;
        let ty = r.y + (r.h - 14.0) / 2.0;
        ts.draw(canvas, &self.label, tx, ty, 14.0, self.fg);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn disabled_not_hit() {
        let mut b = Button::new("btn1", Rect::new(0.0, 0.0, 80.0, 28.0), "保存");
        assert!(matches!(b.hit_test(10.0, 10.0), HitResult::Hit(_)));
        b.set_enabled(false);
        assert!(matches!(b.hit_test(10.0, 10.0), HitResult::Miss));
    }
}

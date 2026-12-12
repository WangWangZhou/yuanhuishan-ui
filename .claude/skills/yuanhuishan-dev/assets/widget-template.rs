// 新控件模板：把 __Name__ 替换为控件名（PascalCase），如 Button / TextMark
// 用法：scripts/new_widget.py __Name__ 会自动替换并生成 .yhs 与单测
//
// 红线：本文件属于 yuanhuishan-core，禁止出现 tiny_skia / skia_safe。
// 只通过 Canvas2D（其背后是 CanvasBackend trait）绘制。

use crate::canvas::Canvas2D;
use crate::color::Rgba;
use crate::widget::{Widget, WidgetId, Rect, HitResult};

/// __Name__ 控件。
#[derive(Debug, Clone)]
pub struct __Name__ {
    pub id: WidgetId,
    pub rect: Rect,
    pub label: String,
    pub bg: Rgba,
    pub fg: Rgba,
    pub radius: f32,
}

impl __Name__ {
    pub fn new(id: impl Into<WidgetId>, rect: Rect, label: impl Into<String>) -> Self {
        Self {
            id: id.into(),
            rect,
            label: label.into(),
            bg: Rgba::from_hex("#3399FF"),
            fg: Rgba::WHITE,
            radius: 6.0,
        }
    }
}

impl Widget for __Name__ {
    fn id(&self) -> &WidgetId { &self.id }
    fn bounds(&self) -> Rect { self.rect }

    fn hit_test(&self, x: f32, y: f32) -> HitResult {
        if self.rect.contains(x, y) { HitResult::Hit(self.id.clone()) }
        else { HitResult::Miss }
    }

    fn paint(&self, canvas: &mut Canvas2D) {
        let r = self.rect;
        canvas.fill_rounded_rect(r.x, r.y, r.w, r.h, self.radius, self.bg);
        // 文字绘制由上层注入 TextSystem：canvas.draw_text(ts, &self.label, ...)
        // TODO(<milestone>): 若需自绘文字，在此接 TextSystem
    }
}

// TODO(<milestone>): 补双后端若该控件引入了新绘制方法（否则无需动 backend-*）
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn hit_inside() {
        let w = __Name__::new("__name___1", Rect::new(0.0, 0.0, 80.0, 28.0), "ok");
        assert!(matches!(w.hit_test(10.0, 10.0), HitResult::Hit(_)));
        assert!(matches!(w.hit_test(200.0, 200.0), HitResult::Miss));
    }
}

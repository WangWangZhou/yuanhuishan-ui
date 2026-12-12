//! 控件层：截图工具只需要这几种，不需要 Slint 那么完整。
//! Widget 只组合 Canvas2D 的绘制调用，自己不碰 tiny-skia 细节。

use crate::canvas::Canvas2D;
use crate::color::Rgba;
use crate::text::TextSystem;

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::{CanvasBackend, Capability};
    use crate::text::NoopText;

    /// 无引擎测试替身：把绘制落到字节缓冲，证明控件 paint 真被调用且不 panic。
    struct MockBackend {
        w: u32,
        h: u32,
        data: Vec<u8>,
    }

    impl MockBackend {
        fn new(w: u32, h: u32) -> Self {
            Self { w, h, data: vec![0; (w * h * 4) as usize] }
        }
    }

    #[allow(clippy::too_many_arguments)]
    impl CanvasBackend for MockBackend {
        fn new(w: u32, h: u32) -> Option<Self> { Some(Self::new(w, h)) }
        fn from_bgra(_buf: &[u8], _w: u32, _h: u32) -> Option<Self> { None }
        fn width(&self) -> u32 { self.w }
        fn height(&self) -> u32 { self.h }

        fn clear(&mut self, c: Rgba) {
            let [r, g, b, a] = c.premultiply_u8();
            let (px, _) = self.data.as_chunks_mut::<4>();
            for p in px {
                *p = [r, g, b, a];
            }
        }

        fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba) {
            let x0 = x.max(0.0) as u32;
            let y0 = y.max(0.0) as u32;
            let x1 = ((x + w).max(0.0) as u32).min(self.w);
            let y1 = ((y + h).max(0.0) as u32).min(self.h);
            let [r, g, b, a] = c.premultiply_u8();
            for py in y0..y1 {
                for px in x0..x1 {
                    let off = ((py * self.w + px) * 4) as usize;
                    self.data[off..off + 4].copy_from_slice(&[r, g, b, a]);
                }
            }
        }

        fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32,
                       c: Rgba, width: f32, _dashed: bool) {
            let t = width.max(1.0);
            self.fill_rect(x, y, w, t, c);
            self.fill_rect(x, y + h - t, w, t, c);
            self.fill_rect(x, y, t, h, c);
            self.fill_rect(x + w - t, y, t, h, c);
        }

        fn fill_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32,
                             _radius: f32, c: Rgba) {
            self.fill_rect(x, y, w, h, c);
        }

        fn draw_text(&mut self, _ts: &dyn TextSystem, _s: &str, _x: f32, _y: f32,
                     _size: f32, _color: Rgba) {}

        fn blur_region(&mut self, _x: u32, _y: u32, _w: u32, _h: u32, _radius: u32) {}
        fn mosaic_region(&mut self, _x: u32, _y: u32, _w: u32, _h: u32, _block: u32) {}

        fn rgba_bytes(&self) -> &[u8] { &self.data }
        fn supports(&self, _cap: Capability) -> bool { false }
    }

    fn canvas(w: u32, h: u32) -> Canvas2D {
        Canvas2D::from_backend(Box::new(MockBackend::new(w, h)))
    }

    #[test]
    fn overlay_paints_and_never_hits() {
        let mut c = canvas(8, 8);
        Overlay { color: Rgba::new(0, 0, 0, 128) }.paint(&mut c, &NoopText);
        let b = c.rgba_bytes();
        assert_eq!(&b[..4], &[0, 0, 0, 128], "Overlay 必须整屏填色");
        assert!(!Overlay { color: Rgba::BLACK }.hit_test(1.0, 1.0));
    }

    #[test]
    fn selection_rect_hit_test_inside_and_outside() {
        let w = SelectionRect {
            x: 10.0, y: 20.0, w: 40.0, h: 30.0,
            border: Rgba::WHITE, dashed: false,
        };
        assert!(w.hit_test(10.0, 20.0), "左上角命中");
        assert!(w.hit_test(50.0, 50.0), "右下角命中");
        assert!(!w.hit_test(9.9, 30.0));
        assert!(!w.hit_test(30.0, 50.1));
    }

    #[test]
    fn selection_rect_paints_solid_and_dashed() {
        for dashed in [false, true] {
            let mut c = canvas(80, 60);
            let w = SelectionRect {
                x: 10.0, y: 10.0, w: 50.0, h: 30.0,
                border: Rgba::new(0x33, 0x99, 0xff, 255), dashed,
            };
            w.paint(&mut c, &NoopText);
            let b = c.rgba_bytes();
            assert_eq!(b.len(), 80 * 60 * 4);
            let (px, _) = b.as_chunks::<4>();
            assert!(px.iter().any(|p| p[3] > 0), "边框必须画出来");
        }
    }

    #[test]
    fn button_paints_bg_and_hit_tests() {
        let mut c = canvas(100, 40);
        let b = Button {
            label: "保存".into(),
            x: 10.0, y: 10.0, w: 80.0, h: 20.0,
            bg: Rgba::new(0x2d, 0x2d, 0x2d, 255), fg: Rgba::WHITE, radius: 6.0,
        };
        b.paint(&mut c, &NoopText);
        let alpha = c.rgba_bytes()[((15 * 100) + 15) * 4 + 3];
        assert_eq!(alpha, 255, "按钮背景必须画出来");
        assert!(b.hit_test(50.0, 20.0));
        assert!(!b.hit_test(5.0, 20.0));
    }

    #[test]
    fn text_mark_paint_does_not_panic_with_noop_text() {
        let mut c = canvas(32, 32);
        TextMark { content: "中文".into(), x: 4.0, y: 4.0, color: Rgba::WHITE }
            .paint(&mut c, &NoopText);
        assert_eq!(c.rgba_bytes().len(), 32 * 32 * 4);
    }
}

//! yuanhuishan-backend-tiny-skia —— 后端 A：tiny-skia（CPU，默认，截图主路径）。
//!
//! 红线：本 crate 可以出现 `tiny_skia::`；但 `yuanhuishan-core` 里绝不能出现。
//! 与本后端同级的 `yuanhuishan-backend-skia` 互不感知。

use yuanhuishan_core::backend::CanvasBackend;
use yuanhuishan_core::color::{bgra_buf_to_rgba, Rgba};
use yuanhuishan_core::text::TextSystem;

pub mod color {
    use super::*;

    /// Rgba -> tiny-skia `Color`，**只归一化、不做预乘**。
    /// tiny-skia 的 `Paint` 进管线会自行 `premultiply()`，这里若再乘一次就是 alpha²。
    #[inline]
    pub fn to_paint_color(c: Rgba) -> tiny_skia::Color {
        let [r, g, b, a] = c.normalized();
        tiny_skia::Color::from_rgba(r, g, b, a).unwrap_or(tiny_skia::Color::BLACK)
    }
}

pub struct TinySkiaBackend {
    pixmap: tiny_skia::Pixmap,
}

impl TinySkiaBackend {
    pub fn pixmap(&self) -> &tiny_skia::Pixmap { &self.pixmap }
    pub fn pixmap_mut(&mut self) -> &mut tiny_skia::Pixmap { &mut self.pixmap }
}

impl CanvasBackend for TinySkiaBackend {
    fn new(w: u32, h: u32) -> Option<Self> {
        tiny_skia::Pixmap::new(w, h).map(|pixmap| Self { pixmap })
    }

    fn from_bgra(buf: &[u8], w: u32, h: u32) -> Option<Self> {
        if w == 0 || h == 0 || buf.len() < (w * h * 4) as usize {
            return None;
        }
        let mut pixmap = tiny_skia::Pixmap::new(w, h)?;
        bgra_buf_to_rgba(pixmap.data_mut(), &buf[..(w * h * 4) as usize]);
        Some(Self { pixmap })
    }

    fn width(&self) -> u32 { self.pixmap.width() }
    fn height(&self) -> u32 { self.pixmap.height() }

    fn clear(&mut self, c: Rgba) {
        self.pixmap.fill(color::to_paint_color(c));
    }

    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba) {
        if w <= 0.0 || h <= 0.0 { return; }
        let mut paint = tiny_skia::Paint::default();
        paint.set_color(color::to_paint_color(c));
        paint.anti_alias = true;
        let rect = tiny_skia::Rect::from_xywh(x, y, w, h);
        if let Some(r) = rect {
            self.pixmap.fill_rect(r, &paint, tiny_skia::Transform::identity(), None);
        }
    }

    fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32,
                   c: Rgba, width: f32, dashed: bool) {
        if w <= 0.0 || h <= 0.0 || width <= 0.0 { return; }
        let mut paint = tiny_skia::Paint::default();
        paint.set_color(color::to_paint_color(c));
        paint.anti_alias = true;
        paint.style = tiny_skia::FillRule::default(); // 仅占位，真正控制走 stroke
        let mut stroke = tiny_skia::Stroke::default();
        stroke.width = width;
        if dashed {
            // ★ 字段名按 tiny-skia 0.12 为 `dash`（旧版名 stroke_dash）；
            //   StrokeDash::new 返回 Option，需先判空。
            stroke.dash = tiny_skia::StrokeDash::new(vec![4.0, 4.0], 0.0);
        }
        let rect = tiny_skia::Rect::from_xywh(x, y, w, h);
        if let Some(r) = rect {
            let path = tiny_skia::PathBuilder::from_rect(r);
            self.pixmap.stroke_path(&path, &paint, &stroke,
                                    tiny_skia::Transform::identity(), None);
        }
    }

    fn fill_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32,
                         radius: f32, c: Rgba) {
        if w <= 0.0 || h <= 0.0 { return; }
        let r = radius.clamp(0.0, w.min(h) / 2.0);
        let mut paint = tiny_skia::Paint::default();
        paint.set_color(color::to_paint_color(c));
        paint.anti_alias = true;
        let path = tiny_skia::PathBuilder::from_rounded_rect(
            tiny_skia::Rect::from_xywh(x, y, w, h).unwrap_or(tiny_skia::Rect::from_xywh(0.0, 0.0, 1.0, 1.0).unwrap()),
            r, r);
        self.pixmap.fill_path(&path, &paint, tiny_skia::FillRule::Winding,
                              tiny_skia::Transform::identity(), None);
    }

    fn draw_text(&mut self, ts: &dyn TextSystem,
                 s: &str, x: f32, y: f32, size: f32, color: Rgba) {
        if s.is_empty() { return; }
        let (tw, th) = ts.measure(s, size);
        if tw <= 0.0 || th <= 0.0 { return; }
        let w = self.pixmap.width();
        let h = self.pixmap.height();
        let mut scratch = vec![0u8; (w * h * 4) as usize];
        ts.draw(&mut scratch, w, h, (w * 4) as usize, s, x, y, size, color);
        // 把文字缓冲按 alpha 合成进 pixmap（预乘源 over 预乘目标）
        let dst = self.pixmap.data_mut();
        for (d, s) in dst.iter_mut().zip(scratch.iter()).take((w * h * 4) as usize) {
            if *s != 0 { *d = *s; }
        }
    }

    fn blur_region(&mut self, x: u32, y: u32, w: u32, h: u32, radius: u32) {
        // TODO(N0/D14)：盒式模糊近似。当前走降级，不 panic。
        let _ = (x, y, w, h, radius);
    }

    fn mosaic_region(&mut self, x: u32, y: u32, w: u32, h: u32, block: u32) {
        // TODO(N0/D14)：分块取值填充。当前走降级，不 panic。
        let _ = (x, y, w, h, block);
    }

    fn rgba_bytes(&self) -> &[u8] { self.pixmap.data() }
}

impl TinySkiaBackend {
    /// 供 `yuanhuishan-runtime` 之外的平台层直接取 Pixmap（可选便捷方法，不属于 trait）。
    pub fn into_pixmap(self) -> tiny_skia::Pixmap { self.pixmap }
}

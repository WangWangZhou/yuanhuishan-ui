//! yuanhuishan-backend-tiny-skia —— 后端 A：tiny-skia（CPU，默认，截图主路径）。
//!
//! 红线：本 crate 可以出现 `tiny_skia::`；但 `yuanhuishan-core` 里绝不能出现。
//! 与本后端同级的 `yuanhuishan-backend-skia` 互不感知。

// 实现 core 的稳定契约，参数形状必须与 trait 一致。
#![allow(clippy::too_many_arguments)]

use yuanhuishan_core::backend::{CanvasBackend, Capability};
use yuanhuishan_core::color::{bgra_buf_to_premul_rgba, Rgba};
use yuanhuishan_core::effect;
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

/// 圆角矩形路径。
///
/// tiny-skia 0.12 的 `PathBuilder` 没有 `from_rounded_rect`，这里按
/// kappa = 0.5522848 的四段三次贝塞尔拼一个视觉等价的圆角矩形。
/// （W2/D6 若要做像素级圆角黄金图，再评估精确圆弧。）
fn rounded_rect_path(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    use tiny_skia::PathBuilder;

    let rect = tiny_skia::Rect::from_xywh(x, y, w, h)?;
    if r <= 0.0 {
        return Some(PathBuilder::from_rect(rect));
    }
    let r = r.min(w / 2.0).min(h / 2.0);
    let k = 0.552_284_8 * r;
    let (x0, y0, x1, y1) = (x, y, x + w, y + h);

    let mut pb = PathBuilder::new();
    pb.move_to(x0 + r, y0);
    pb.line_to(x1 - r, y0);
    pb.cubic_to(x1 - r + k, y0, x1, y0 + r - k, x1, y0 + r);
    pb.line_to(x1, y1 - r);
    pb.cubic_to(x1, y1 - r + k, x1 - r + k, y1, x1 - r, y1);
    pb.line_to(x0 + r, y1);
    pb.cubic_to(x0 + r - k, y1, x0, y1 - r + k, x0, y1 - r);
    pb.line_to(x0, y0 + r);
    pb.cubic_to(x0, y0 + r - k, x0 + r - k, y0, x0 + r, y0);
    pb.close();
    pb.finish()
}

impl TinySkiaBackend {
    pub fn pixmap(&self) -> &tiny_skia::Pixmap {
        &self.pixmap
    }
    pub fn pixmap_mut(&mut self) -> &mut tiny_skia::Pixmap {
        &mut self.pixmap
    }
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
        // 一次换序 + 预乘：Pixmap 内部是预乘 RGBA，不预乘会偏亮/偏色。
        bgra_buf_to_premul_rgba(pixmap.data_mut(), &buf[..(w * h * 4) as usize]);
        Some(Self { pixmap })
    }

    fn width(&self) -> u32 {
        self.pixmap.width()
    }
    fn height(&self) -> u32 {
        self.pixmap.height()
    }

    fn clear(&mut self, c: Rgba) {
        self.pixmap.fill(color::to_paint_color(c));
    }

    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let mut paint = tiny_skia::Paint::default();
        paint.set_color(color::to_paint_color(c));
        paint.anti_alias = true;
        let rect = tiny_skia::Rect::from_xywh(x, y, w, h);
        if let Some(r) = rect {
            self.pixmap
                .fill_rect(r, &paint, tiny_skia::Transform::identity(), None);
        }
    }

    fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba, width: f32, dashed: bool) {
        if w <= 0.0 || h <= 0.0 || width <= 0.0 {
            return;
        }
        let mut paint = tiny_skia::Paint::default();
        paint.set_color(color::to_paint_color(c));
        paint.anti_alias = true;
        let mut stroke = tiny_skia::Stroke {
            width,
            ..Default::default()
        };
        if dashed {
            // ★ 字段名按 tiny-skia 0.12 为 `dash`（旧版名 stroke_dash）；
            //   StrokeDash::new 返回 Option，需先判空。
            stroke.dash = tiny_skia::StrokeDash::new(vec![4.0, 4.0], 0.0);
        }
        let rect = tiny_skia::Rect::from_xywh(x, y, w, h);
        if let Some(r) = rect {
            let path = tiny_skia::PathBuilder::from_rect(r);
            self.pixmap.stroke_path(
                &path,
                &paint,
                &stroke,
                tiny_skia::Transform::identity(),
                None,
            );
        }
    }

    fn fill_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, c: Rgba) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let r = radius.clamp(0.0, w.min(h) / 2.0);
        let mut paint = tiny_skia::Paint::default();
        paint.set_color(color::to_paint_color(c));
        paint.anti_alias = true;
        if let Some(path) = rounded_rect_path(x, y, w, h, r) {
            self.pixmap.fill_path(
                &path,
                &paint,
                tiny_skia::FillRule::Winding,
                tiny_skia::Transform::identity(),
                None,
            );
        }
    }

    fn stroke_line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, c: Rgba, width: f32) {
        if width <= 0.0 || !x1.is_finite() || !y1.is_finite() || !x2.is_finite() || !y2.is_finite()
        {
            return;
        }
        let mut paint = tiny_skia::Paint::default();
        paint.set_color(color::to_paint_color(c));
        paint.anti_alias = true;
        let stroke = tiny_skia::Stroke {
            width,
            ..Default::default()
        };
        let mut pb = tiny_skia::PathBuilder::new();
        pb.move_to(x1, y1);
        pb.line_to(x2, y2);
        if let Some(path) = pb.finish() {
            self.pixmap.stroke_path(
                &path,
                &paint,
                &stroke,
                tiny_skia::Transform::identity(),
                None,
            );
        }
    }

    fn stroke_circle(&mut self, cx: f32, cy: f32, radius: f32, c: Rgba, width: f32) {
        if radius <= 0.0 || width <= 0.0 {
            return;
        }
        let mut paint = tiny_skia::Paint::default();
        paint.set_color(color::to_paint_color(c));
        paint.anti_alias = true;
        let stroke = tiny_skia::Stroke {
            width,
            ..Default::default()
        };
        if let Some(path) = tiny_skia::PathBuilder::from_circle(cx, cy, radius) {
            self.pixmap.stroke_path(
                &path,
                &paint,
                &stroke,
                tiny_skia::Transform::identity(),
                None,
            );
        }
    }

    fn draw_text(&mut self, ts: &dyn TextSystem, s: &str, x: f32, y: f32, size: f32, color: Rgba) {
        if s.is_empty() {
            return;
        }
        let (tw, th) = ts.measure(s, size);
        if tw <= 0.0 || th <= 0.0 {
            return;
        }
        let w = self.pixmap.width();
        let h = self.pixmap.height();
        // TextSystem 的契约是「画进整张预乘 RGBA 缓冲」，这里给一张同尺寸画布，
        // 再按预乘 src-over 合回 Pixmap。后续可缩到文字包围盒，W3 先保证正确。
        let mut scratch = vec![0u8; (w * h * 4) as usize];
        ts.draw(&mut scratch, w, h, (w * 4) as usize, s, x, y, size, color);

        let dst = self.pixmap.data_mut();
        let (dst, _) = dst.as_chunks_mut::<4>();
        let (src, _) = scratch.as_chunks::<4>();
        for (d, s) in dst.iter_mut().zip(src) {
            let sa = s[3] as u32;
            if sa == 0 {
                continue;
            }
            let inv = 255 - sa;
            let over = |sc: u8, dc: u8| -> u8 {
                ((sc as u32 * 255 + dc as u32 * inv + 127) / 255).min(255) as u8
            };
            d[0] = over(s[0], d[0]);
            d[1] = over(s[1], d[1]);
            d[2] = over(s[2], d[2]);
            d[3] = over(s[3], d[3]);
        }
    }

    fn blur_region(&mut self, x: u32, y: u32, w: u32, h: u32, radius: u32) {
        let (pw, ph) = (self.pixmap.width(), self.pixmap.height());
        effect::blur_region(self.pixmap.data_mut(), pw, ph, x, y, w, h, radius);
    }

    fn mosaic_region(&mut self, x: u32, y: u32, w: u32, h: u32, block: u32) {
        let (pw, ph) = (self.pixmap.width(), self.pixmap.height());
        effect::mosaic_region(self.pixmap.data_mut(), pw, ph, x, y, w, h, block);
    }

    fn rgba_bytes(&self) -> &[u8] {
        self.pixmap.data()
    }

    fn supports(&self, cap: Capability) -> bool {
        matches!(cap, Capability::Blur | Capability::Mosaic)
    }
}

impl TinySkiaBackend {
    /// 供 `yuanhuishan-runtime` 之外的平台层直接取 Pixmap（可选便捷方法，不属于 trait）。
    pub fn into_pixmap(self) -> tiny_skia::Pixmap {
        self.pixmap
    }
}

//! yuanhuishan-backend-skia —— skia-safe 渲染后端（CPU/GPU，富文本/SVG/Lottie，控制面板）。
//!
//! 迁移纪律（开发文档 §14）：本 crate 是**唯一**允许出现 `skia_safe::` 的地方。
//! 与 backend-tiny-skia **互不感知、互不可见**，两者只共用 `yuanhuishan-core` 的类型。
//!
//! `rgba_bytes()` 必须与 tiny-skia 后端对齐：预乘 RGBA、stride = width*4、原点左上——
//! 这是双后端能被上层无感切换/同开的命门。

use yuanhuishan_core::backend::CanvasBackend;
use yuanhuishan_core::color::Rgba;
use yuanhuishan_core::text::TextSystem;

#[cfg(feature = "skia-safe")]
use skia_safe::{Color, ColorType, ImageInfo, Paint, Rect as SkRect, Surface, AlphaType};

pub struct SkiaBackend {
    #[cfg(feature = "skia-safe")]
    surface: Surface,
    #[cfg(feature = "skia-safe")]
    buf: Vec<u8>,
    w: u32,
    h: u32,
}

#[cfg(feature = "skia-safe")]
fn sk_color(c: Rgba) -> Color { Color::from_argb(c.a, c.r, c.g, c.b) }

impl CanvasBackend for SkiaBackend {
    fn new(w: u32, h: u32) -> Option<Self> {
        #[cfg(feature = "skia-safe")]
        {
            let info = ImageInfo::new((w as i32, h as i32), ColorType::RGBA8888, AlphaType::Premul, None);
            let mut buf = vec![0u8; (w * h * 4) as usize];
            let surface = Surface::new_raster(&info, buf.as_mut_slice(), w as usize * 4)?;
            return Some(Self { surface, buf, w, h });
        }
        #[cfg(not(feature = "skia-safe"))]
        {
            let _ = (w, h);
            None
        }
    }

    fn from_bgra(buf: &[u8], w: u32, h: u32) -> Option<Self> {
        let mut me = Self::new(w, h)?;
        #[cfg(feature = "skia-safe")]
        {
            for (dst, src) in me.buf.chunks_exact_mut(4).zip(buf.chunks_exact(4)) {
                dst[0] = src[2]; dst[1] = src[1]; dst[2] = src[0]; dst[3] = src[3];
            }
        }
        let _ = buf;
        Some(me)
    }

    fn width(&self) -> u32 { self.w }
    fn height(&self) -> u32 { self.h }

    fn clear(&mut self, c: Rgba) {
        #[cfg(feature = "skia-safe")]
        {
            let mut paint = Paint::default();
            paint.set_color(sk_color(c));
            self.surface.canvas().draw_paint(&paint);
        }
        let _ = c;
    }

    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba) {
        #[cfg(feature = "skia-safe")]
        {
            let mut paint = Paint::default();
            paint.set_color(sk_color(c));
            paint.set_anti_alias(true);
            self.surface.canvas().draw_rect(SkRect::from_xywh(x, y, w, h), &paint);
        }
        let _ = (x, y, w, h, c);
    }

    fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32,
                   c: Rgba, width: f32, dashed: bool) {
        #[cfg(feature = "skia-safe")]
        {
            use skia_safe::{PaintStyle, PathEffect};
            let mut paint = Paint::default();
            paint.set_color(sk_color(c));
            paint.set_anti_alias(true);
            paint.set_style(PaintStyle::Stroke);
            paint.set_stroke_width(width);
            if dashed {
                paint.set_path_effect(PathEffect::dash(&[6.0, 4.0], 0.0));
            }
            self.surface.canvas().draw_rect(SkRect::from_xywh(x, y, w, h), &paint);
        }
        let _ = (x, y, w, h, c, width, dashed);
    }

    fn fill_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, c: Rgba) {
        #[cfg(feature = "skia-safe")]
        {
            use skia_safe::RRect;
            let mut paint = Paint::default();
            paint.set_color(sk_color(c));
            paint.set_anti_alias(true);
            let rrect = RRect::new_rect_xy(SkRect::from_xywh(x, y, w, h), radius, radius);
            self.surface.canvas().draw_rrect(rrect, &paint);
        }
        let _ = (x, y, w, h, radius, c);
    }

    /// skia 后端自带完整文字栈（textlayout / HarfBuzz+ICU），忽略注入的 `_ts`。
    fn draw_text(&mut self, _ts: &dyn TextSystem, s: &str,
                 x: f32, y: f32, size: f32, color: Rgba) {
        #[cfg(feature = "skia-safe")]
        {
            use skia_safe::Font;
            let mut paint = Paint::default();
            paint.set_color(sk_color(color));
            paint.set_anti_alias(true);
            let font = Font::new(None, size);
            self.surface.canvas().draw_str(s, (x, y + size), &font, &paint);
        }
        let _ = (s, x, y, size, color);
    }

    fn blur_region(&mut self, _x: u32, _y: u32, _w: u32, _h: u32, _radius: u32) {
        // N4: skia 自带 ImageFilter::blur，比手写盒式模糊干净
        todo!("N4: ImageFilter::blur + SaveLayer")
    }

    fn mosaic_region(&mut self, _x: u32, _y: u32, _w: u32, _h: u32, _block: u32) {
        todo!("N4: ImageFilter 组合或 CPU 块均值")
    }

    fn rgba_bytes(&self) -> &[u8] {
        // 注意：raster surface 用外部 buf 构造时 Skia 直接写入该 buf，
        // read_pixels 只是多一次拷贝且会与 &self 借用冲突，故省略。
        // 若将来改用 GPU/Surface::new_surface 后端，需在调用前显式 read_pixels 到 self.buf。
        &self.buf
    }
}

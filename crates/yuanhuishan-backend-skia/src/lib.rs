//! yuanhuishan-backend-skia —— 后端 B：skia-safe（CPU/GPU，可选，控制面板）。
//!
//! 红线：本 crate 可以出现 `skia_safe::`；但 `yuanhuishan-core` 里绝不能出现。
//! 与 `yuanhuishan-backend-tiny-skia` 互不感知。
//!
//! ⚠️ 本文件按 skia-safe 0.158 常见写法落笔，**未经过 cargo build 验证**
//!    （沙盒无 Rust 工具链）。首次本机构建需核对：Font::new / draw_str /
//!    PathEffect::dash / Surface::read_pixels 的签名。

// 实现 core 的稳定契约，参数形状必须与 trait 一致。
#![allow(clippy::too_many_arguments)]

use yuanhuishan_core::backend::{BackendKind, CanvasBackend, Capability};
use yuanhuishan_core::color::Rgba;
use yuanhuishan_core::effect;
use yuanhuishan_core::text::TextSystem;

pub mod color {
    use yuanhuishan_core::color::Rgba;

    /// Rgba -> skia `Color`，**只归一化、不预乘**（与 tiny-skia 后端同一约定）。
    #[inline]
    pub fn to_color(c: Rgba) -> skia_safe::Color {
        let [r, g, b, a] = c.normalized();
        skia_safe::Color::from_rgba(r, g, b, a)
    }
}

pub struct SkiaBackend {
    surface: skia_safe::Surface,
    /// 预乘 RGBA 缓存，`rgba_bytes()` 返回它。每次绘制后需 `sync_cache`。
    cache: Vec<u8>,
}

impl SkiaBackend {
    fn sync_cache(&mut self) {
        let info = skia_safe::ImageInfo::new(
            (self.surface.width() as i32, self.surface.height() as i32),
            skia_safe::ColorType::RGBA8888,
            skia_safe::AlphaType::Premul,
            None,
        );
        let row = self.surface.width() as usize * 4;
        self.cache.resize(row * self.surface.height() as usize, 0);
        let _ = self
            .surface
            .canvas()
            .read_pixels(&info, self.cache.as_mut_slice(), row, (0, 0));
    }

    /// 把 `cache`（预乘 RGBA）写回 Surface。局部效果在 `cache` 上计算后调用。
    fn write_cache(&mut self) {
        let info = skia_safe::ImageInfo::new(
            (self.surface.width() as i32, self.surface.height() as i32),
            skia_safe::ColorType::RGBA8888,
            skia_safe::AlphaType::Premul,
            None,
        );
        let row = self.surface.width() as usize * 4;
        let _ = self
            .surface
            .canvas()
            .write_pixels(&info, &self.cache, row, (0, 0));
    }
}

impl CanvasBackend for SkiaBackend {
    fn new(w: u32, h: u32) -> Option<Self> {
        let surface = skia_safe::Surfaces::raster_n32_premul((w as i32, h as i32))?;
        let mut me = Self {
            surface,
            cache: Vec::new(),
        };
        me.sync_cache();
        Some(me)
    }

    fn from_bgra(buf: &[u8], w: u32, h: u32) -> Option<Self> {
        if w == 0 || h == 0 || buf.len() < (w * h * 4) as usize {
            return None;
        }
        let mut me = Self::new(w, h)?;
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        // Surface 是 premul：一次换序 + 预乘，避免半透明像素发亮。
        yuanhuishan_core::color::bgra_buf_to_premul_rgba(&mut rgba, &buf[..(w * h * 4) as usize]);
        let info = skia_safe::ImageInfo::new(
            (w as i32, h as i32),
            skia_safe::ColorType::RGBA8888,
            skia_safe::AlphaType::Premul,
            None,
        );
        let _ = me
            .surface
            .canvas()
            .write_pixels(&info, &rgba, (w * 4) as usize, (0, 0));
        me.sync_cache();
        Some(me)
    }

    fn width(&self) -> u32 {
        self.surface.width() as u32
    }
    fn height(&self) -> u32 {
        self.surface.height() as u32
    }

    fn clear(&mut self, c: Rgba) {
        self.surface.canvas().clear(color::to_color(c));
        self.sync_cache();
    }

    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let mut paint = skia_safe::Paint::default();
        paint.set_color(color::to_color(c));
        paint.set_anti_alias(true);
        self.surface
            .canvas()
            .draw_rect(skia_safe::Rect::from_xywh(x, y, w, h), &paint);
        self.sync_cache();
    }

    fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba, width: f32, dashed: bool) {
        if w <= 0.0 || h <= 0.0 || width <= 0.0 {
            return;
        }
        let mut paint = skia_safe::Paint::default();
        paint.set_color(color::to_color(c));
        paint.set_anti_alias(true);
        paint.set_style(skia_safe::PaintStyle::Stroke);
        paint.set_stroke_width(width);
        if dashed {
            paint.set_path_effect(skia_safe::PathEffect::dash(&[4.0, 4.0], 0.0));
        }
        self.surface
            .canvas()
            .draw_rect(skia_safe::Rect::from_xywh(x, y, w, h), &paint);
        self.sync_cache();
    }

    fn stroke_line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, c: Rgba, width: f32) {
        if width <= 0.0 {
            return;
        }
        let mut paint = skia_safe::Paint::default();
        paint.set_color(color::to_color(c));
        paint.set_anti_alias(true);
        paint.set_style(skia_safe::PaintStyle::Stroke);
        paint.set_stroke_width(width);
        self.surface.canvas().draw_line((x1, y1), (x2, y2), &paint);
        self.sync_cache();
    }

    fn stroke_circle(&mut self, cx: f32, cy: f32, radius: f32, c: Rgba, width: f32) {
        if radius <= 0.0 || width <= 0.0 {
            return;
        }
        let mut paint = skia_safe::Paint::default();
        paint.set_color(color::to_color(c));
        paint.set_anti_alias(true);
        paint.set_style(skia_safe::PaintStyle::Stroke);
        paint.set_stroke_width(width);
        self.surface.canvas().draw_circle((cx, cy), radius, &paint);
        self.sync_cache();
    }

    fn fill_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, c: Rgba) {
        if w <= 0.0 || h <= 0.0 {
            return;
        }
        let r = radius.clamp(0.0, w.min(h) / 2.0);
        let mut paint = skia_safe::Paint::default();
        paint.set_color(color::to_color(c));
        paint.set_anti_alias(true);
        let mut path = skia_safe::Path::new();
        path.add_round_rect(
            skia_safe::Rect::from_xywh(x, y, w, h),
            (r, r),
            skia_safe::PathDirection::CW,
            None,
        );
        self.surface.canvas().draw_path(&path, &paint);
        self.sync_cache();
    }

    fn draw_text(&mut self, _ts: &dyn TextSystem, s: &str, x: f32, y: f32, size: f32, color: Rgba) {
        if s.is_empty() {
            return;
        }
        // skia 后端走自带 textlayout / HarfBuzz+ICU，忽略注入的 _ts
        let mut paint = skia_safe::Paint::default();
        paint.set_color(color::to_color(color));
        paint.set_anti_alias(true);
        let font = skia_safe::Font::new(None, size);
        self.surface.canvas().draw_str(s, (x, y), &font, &paint);
        self.sync_cache();
    }

    fn blur_region(&mut self, x: u32, y: u32, w: u32, h: u32, radius: u32) {
        let (pw, ph) = (self.surface.width() as u32, self.surface.height() as u32);
        effect::blur_region(&mut self.cache, pw, ph, x, y, w, h, radius);
        self.write_cache();
    }

    fn mosaic_region(&mut self, x: u32, y: u32, w: u32, h: u32, block: u32) {
        let (pw, ph) = (self.surface.width() as u32, self.surface.height() as u32);
        effect::mosaic_region(&mut self.cache, pw, ph, x, y, w, h, block);
        self.write_cache();
    }

    fn rgba_bytes(&self) -> &[u8] {
        &self.cache
    }

    fn supports(&self, cap: Capability) -> bool {
        matches!(
            cap,
            Capability::Gpu
                | Capability::Blur
                | Capability::Mosaic
                | Capability::RichText
                | Capability::Svg
        )
    }
}

/// 便于 runtime registry 用 `BackendKind::Skia` 分发时取到构造入口。
pub const KIND: BackendKind = BackendKind::Skia;

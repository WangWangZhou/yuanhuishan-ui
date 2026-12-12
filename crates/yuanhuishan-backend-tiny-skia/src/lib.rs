//! yuanhuishan-backend-tiny-skia —— tiny-skia 渲染后端（轻量、纯 CPU，截图主路径）。
//!
//! 迁移纪律（开发文档 §14）：本 crate 是**唯一**允许出现 `tiny_skia::` 的地方，
//! 且不得被 `yuanhuishan-core` 反向依赖。对外只暴露 `TinySkiaBackend` 实现 `CanvasBackend`。

use tiny_skia::{Color, FillRule, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform};
use yuanhuishan_core::backend::CanvasBackend;
use yuanhuishan_core::color::Rgba;
use yuanhuishan_core::text::TextSystem;

pub struct TinySkiaBackend {
    pixmap: Pixmap,
}

impl TinySkiaBackend {
    fn paint(c: Rgba) -> Paint {
        Paint { color: c.to_skia_premul(), ..Default::default() }
    }
}

impl CanvasBackend for TinySkiaBackend {
    fn new(w: u32, h: u32) -> Option<Self> {
        Some(Self { pixmap: Pixmap::new(w, h)? })
    }

    fn from_bgra(buf: &[u8], w: u32, h: u32) -> Option<Self> {
        let mut pm = Pixmap::new(w, h)?;
        // BGRA -> RGBA 一次换序写进 Pixmap（消掉二次换序，对应 SIMD 文档 P0）
        for (dst, src) in pm.data_mut().chunks_exact_mut(4).zip(buf.chunks_exact(4)) {
            dst[0] = src[2]; dst[1] = src[1]; dst[2] = src[0]; dst[3] = src[3];
        }
        Some(Self { pixmap: pm })
    }

    fn width(&self) -> u32 { self.pixmap.width() }
    fn height(&self) -> u32 { self.pixmap.height() }

    fn clear(&mut self, c: Rgba) { self.pixmap.fill(c.to_skia_premul()); }

    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba) {
        if let Some(r) = Rect::from_xywh(x, y, w, h) {
            self.pixmap.fill_rect(r, &Self::paint(c), Transform::identity(), None);
        }
    }

    fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32,
                   c: Rgba, width: f32, dashed: bool) {
        let mut pb = PathBuilder::new();
        pb.push_rect(x, y, w, h);
        if let Some(path) = pb.finish() {
            let stroke = Stroke {
                width,
                line_cap: tiny_skia::LineCap::Butt,
                line_join: tiny_skia::LineJoin::Miter,
                miter_limit: 4.0,
                stroke_dash: if dashed {
                    tiny_skia::StrokeDash::new(vec![6.0, 4.0], 0.0)
                } else {
                    None
                },
            };
            self.pixmap.stroke_path(&path, &Self::paint(c), &stroke,
                                    Transform::identity(), None);
        }
    }

    fn fill_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, c: Rgba) {
        let mut pb = PathBuilder::new();
        pb.push_rounded_rect(x, y, w, h, radius, radius);
        if let Some(path) = pb.finish() {
            self.pixmap.fill_path(&path, &Self::paint(c), FillRule::Winding,
                                  Transform::identity(), None);
        }
    }

    fn draw_text(&mut self, ts: &dyn TextSystem, s: &str,
                 x: f32, y: f32, size: f32, color: Rgba) {
        // 走注入的 TextSystem（Windows 为 DirectWrite）；只传字节缓冲，不漏 Pixmap 类型
        let stride = (self.pixmap.width() * 4) as usize;
        ts.draw(self.pixmap.data_mut(), self.pixmap.width(), self.pixmap.height(),
                stride, s, x, y, size, color);
    }

    fn blur_region(&mut self, _x: u32, _y: u32, _w: u32, _h: u32, _radius: u32) {
        todo!("N1/Dxx: 三次盒式模糊近似高斯，仅处理目标区域")
    }

    fn mosaic_region(&mut self, _x: u32, _y: u32, _w: u32, _h: u32, _block: u32) {
        todo!("N1/Dxx: 块内均值铺满")
    }

    fn rgba_bytes(&self) -> &[u8] { self.pixmap.data() }
}

// 供 spike 与测试直接构造（不经过 dyn 分发）
impl TinySkiaBackend {
    pub fn new_pixmap(w: u32, h: u32) -> Option<Self> { Self::new(w, h) }
}

#[allow(unused_imports)]
use Color as _Color;

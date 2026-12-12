//! `Canvas2D` —— 业务层唯一的绘制入口，只依赖 `CanvasBackend` trait。
//!
//! ★ 修 M0 矛盾：旧版 `Canvas2D` 直接持有 `tiny_skia::Pixmap`，引擎类型进了 core。
//!   现在改为持 `Box<dyn CanvasBackend>`，所有绘制转发给后端。
//!   实例由 `yuanhuishan-runtime::BackendRegistry` 创建，业务层不直接 new。

// 转发方法保持与 `CanvasBackend` 一致的参数形状，避免上层出现两套调用风格。
#![allow(clippy::too_many_arguments)]

use crate::backend::{CanvasBackend, Capability, DrawOp};
use crate::color::Rgba;
use crate::text::TextSystem;

pub struct Canvas2D {
    backend: Box<dyn CanvasBackend>,
}

impl Canvas2D {
    /// 从已构造的后端实例包装而成。业务层不直接调——走 `BackendRegistry`。
    pub fn from_backend(backend: Box<dyn CanvasBackend>) -> Self {
        Self { backend }
    }

    pub fn width(&self) -> u32 {
        self.backend.width()
    }
    pub fn height(&self) -> u32 {
        self.backend.height()
    }

    pub fn clear(&mut self, c: Rgba) {
        self.backend.clear(c);
    }

    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba) {
        self.backend.fill_rect(x, y, w, h, c);
    }

    pub fn stroke_rect(
        &mut self,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        c: Rgba,
        width: f32,
        dashed: bool,
    ) {
        self.backend.stroke_rect(x, y, w, h, c, width, dashed);
    }

    pub fn fill_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, c: Rgba) {
        self.backend.fill_rounded_rect(x, y, w, h, radius, c);
    }

    pub fn stroke_line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, c: Rgba, width: f32) {
        self.backend.stroke_line(x1, y1, x2, y2, c, width);
    }

    pub fn stroke_circle(&mut self, cx: f32, cy: f32, radius: f32, c: Rgba, width: f32) {
        self.backend.stroke_circle(cx, cy, radius, c, width);
    }

    pub fn draw_text(
        &mut self,
        ts: &dyn TextSystem,
        s: &str,
        x: f32,
        y: f32,
        size: f32,
        color: Rgba,
    ) {
        self.backend.draw_text(ts, s, x, y, size, color);
    }

    /// 模糊。后端不支持时静默跳过（降级），不 panic。
    pub fn blur_region(&mut self, x: u32, y: u32, w: u32, h: u32, radius: u32) {
        if self.backend.supports(Capability::Blur) {
            self.backend.blur_region(x, y, w, h, radius);
        }
    }

    /// 马赛克。后端不支持时静默跳过（降级），不 panic。
    pub fn mosaic_region(&mut self, x: u32, y: u32, w: u32, h: u32, block: u32) {
        if self.backend.supports(Capability::Mosaic) {
            self.backend.mosaic_region(x, y, w, h, block);
        }
    }

    /// 上屏用：预乘 RGBA、stride = width*4、原点左上。
    pub fn rgba_bytes(&self) -> &[u8] {
        self.backend.rgba_bytes()
    }

    pub fn supports(&self, cap: Capability) -> bool {
        self.backend.supports(cap)
    }

    pub fn replay(&mut self, ops: &[DrawOp], ts: &dyn TextSystem) {
        self.backend.replay(ops, ts);
    }
}

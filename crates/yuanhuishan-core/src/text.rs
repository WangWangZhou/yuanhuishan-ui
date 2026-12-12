//! 文字系统：tiny-skia 不渲染文字，由后端或平台注入实现。
//!
//! 双后端约定（开发文档 §14）：
//! - tiny-skia 后端调用 `draw`，Windows 实现走 DirectWrite（`yuanhuishan-win32`）；
//! - skia 后端忽略注入实现，走 skia 自带 textlayout / HarfBuzz+ICU。
//!
//! `draw` 目标用 `&mut [u8]`（预乘 RGBA、stride = width*4、原点左上），
//! 而不是 `tiny_skia::Pixmap`——trait 边界不得出现引擎类型。

// 文字绘制天然需要 缓冲/尺寸/stride/文本/坐标/字号/颜色 这些独立参数；
// 拆结构体会把「后端契约」变成一堆临时 DTO，反而增加双后端维护成本。
#![allow(clippy::too_many_arguments)]

use crate::color::Rgba;

pub trait TextSystem {
    /// 把文字栅格化进像素缓冲：`buf` 为预乘 RGBA，每行 `stride` 字节。
    fn draw(
        &self,
        buf: &mut [u8],
        w: u32,
        h: u32,
        stride: usize,
        s: &str,
        x: f32,
        y: f32,
        size: f32,
        color: Rgba,
    );
    /// 测量文本包围盒 (宽, 高)。
    fn measure(&self, s: &str, size: f32) -> (f32, f32);

    /// 兼容旧签名：直接往字节缓冲画，不感知引擎类型。
    fn draw_raw(
        &self,
        buf: &mut [u8],
        w: u32,
        h: u32,
        s: &str,
        x: f32,
        y: f32,
        size: f32,
        color: Rgba,
    ) {
        self.draw(buf, w, h, (w * 4) as usize, s, x, y, size, color);
    }
}

/// 空实现：测试与“未接文字后端”时使用，不画任何东西。
pub struct NoopText;

impl TextSystem for NoopText {
    fn draw(
        &self,
        _buf: &mut [u8],
        _w: u32,
        _h: u32,
        _stride: usize,
        _s: &str,
        _x: f32,
        _y: f32,
        _size: f32,
        _color: Rgba,
    ) {
    }
    fn measure(&self, _s: &str, _size: f32) -> (f32, f32) {
        (0.0, 0.0)
    }
}

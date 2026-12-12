//! DirectWrite 文字后端（Windows）：实现 `yuanhuishan_core::text::TextSystem`。
//!
//! 补 tiny-skia 唯一短板——文字。栅格化到 CPU 位图再贴回 Pixmap，
//! 不引 GPU、不引 Skia 文本栈，系统中文字形/回退免费拿到。
//!
//! ★ 现状（W1）：结构占位。DirectWrite 的 COM 调用在 N0/W3（D12–D13）补齐：
//!   建 factory → 文本布局 → `IDWriteBitmapRenderTarget` 栅格化 → 上色贴回
//!   **预乘 RGBA** 缓冲（stride = width*4，原点左上）。

#![allow(clippy::too_many_arguments)]

use yuanhuishan_core::color::Rgba;
use yuanhuishan_core::text::TextSystem;

pub struct DirectWriteText {
    /// DPI 缩放基准（`GetDpiForWindow` / 96.0）。
    dpi: f32,
}

impl DirectWriteText {
    /// 新建文字系统；dpi 一般取窗口 `GetDpiForWindow` 结果 / 96.0。
    pub fn new(dpi: f32) -> Self {
        Self { dpi }
    }

    pub fn dpi(&self) -> f32 {
        self.dpi
    }
}

impl TextSystem for DirectWriteText {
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
        todo!("N0/D13: DirectWrite 栅格化 + 预乘上色贴回")
    }

    fn measure(&self, _s: &str, _size: f32) -> (f32, f32) {
        todo!("N0/D13: DirectWrite 文本测量")
    }
}

/// 单测里喂这个 Mock，可在无 Win32 环境验证文字布局/非空白像素断言。
#[cfg(test)]
pub struct MockText;

#[cfg(test)]
impl TextSystem for MockText {
    fn draw(
        &self,
        buf: &mut [u8],
        w: u32,
        h: u32,
        stride: usize,
        _s: &str,
        x: f32,
        y: f32,
        size: f32,
        color: Rgba,
    ) {
        // 画一个占位方块，证明“真画了东西”。
        let [r, g, b, a] = color.premultiply_u8();
        let side = size.max(1.0) as u32;
        for py in y.max(0.0) as u32..(y.max(0.0) as u32 + side).min(h) {
            for px in x.max(0.0) as u32..(x.max(0.0) as u32 + side).min(w) {
                let off = py as usize * stride + px as usize * 4;
                if off + 3 < buf.len() {
                    buf[off] = r;
                    buf[off + 1] = g;
                    buf[off + 2] = b;
                    buf[off + 3] = a;
                }
            }
        }
    }

    fn measure(&self, text: &str, size: f32) -> (f32, f32) {
        (text.chars().count() as f32 * size, size)
    }
}

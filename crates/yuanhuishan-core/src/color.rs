//! 颜色与通道换序：yuanhuishan-core 的纯逻辑，零平台依赖、零引擎依赖。
//!
//! ★ 修 M0 矛盾（见开发文档 §14.4 与计划文档 M0 修订说明）：
//!   旧版 `to_skia_premul() -> tiny_skia::Color` 把引擎类型带进了 core，违反红线；
//!   且它先手乘 alpha，而 tiny-skia 的 `Paint` 进管线会再 `premultiply()` 一次，
//!   导致彩色半透明变成 alpha²（黑色遮罩因 rgb=0 掩盖了该 bug）。
//!
//! 现在的分工：
//! - core 只提供**纯数学** `premultiply_u8()` / `premultiply_f32()`（给文字栅格 / 裸缓冲 / 后端复用）；
//! - 给 `Paint` 的转换（**只归一化、不预乘**）位于后端 crate 内，见
//!   `yuanhuishan-backend-tiny-skia::color::to_paint_color`。

/// 8 位 RGBA 颜色（非预乘，接口层用）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rgba {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Rgba {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const TRANSPARENT: Self = Self::new(0, 0, 0, 0);
    pub const BLACK: Self = Self::new(0, 0, 0, 255);
    pub const WHITE: Self = Self::new(255, 255, 255, 255);

    /// 预乘（8 位定点，四舍五入）。**纯数学，不依赖任何引擎。**
    ///
    /// 用途：文字栅格化写裸缓冲、软件合成、后端自己喂给不二次预乘的 API。
    /// ⚠️ 不要把本方法的返回值再交给会自行 `premultiply()` 的 Paint（会 alpha²）。
    #[inline]
    pub fn premultiply_u8(self) -> [u8; 4] {
        let a = self.a as u16;
        let mul = |c: u8| -> u8 { ((c as u16 * a + 127) / 255) as u8 };
        [mul(self.r), mul(self.g), mul(self.b), self.a]
    }

    /// 预乘（f32，0..=1）。纯数学，供需要浮点预乘的后端使用。
    #[inline]
    pub fn premultiply_f32(self) -> [f32; 4] {
        let a = self.a as f32 / 255.0;
        [self.r as f32 / 255.0 * a,
         self.g as f32 / 255.0 * a,
         self.b as f32 / 255.0 * a,
         a]
    }

    /// 只归一化到 0..=1，**不做预乘**。
    /// 供后端把 Rgba 交给会自行预乘的 API（如 tiny-skia `Paint` / `Color`）使用。
    #[inline]
    pub fn normalized(self) -> [f32; 4] {
        [self.r as f32 / 255.0,
         self.g as f32 / 255.0,
         self.b as f32 / 255.0,
         self.a as f32 / 255.0]
    }

    /// BGRA -> RGBA 单像素换序（抓屏缓冲是 BGRA）。
    #[inline]
    pub fn bgra_to_rgba(bgra: [u8; 4]) -> [u8; 4] {
        [bgra[2], bgra[1], bgra[0], bgra[3]]
    }
}

/// 整块 BGRA 缓冲换序写入 RGBA 目标（供各后端 `from_bgra` 用）。
/// 标量兜底实现；tiny-skia 底层已有 SIMD + LLVM 自动向量化，业务层不手写向量化（铁律）。
/// 约定：抓屏拿到 BGRA 后只换一次序进后端像素缓冲，上屏/编码都复用这一份。
pub fn bgra_buf_to_rgba(dst: &mut [u8], src: &[u8]) {
    debug_assert_eq!(dst.len(), src.len());
    for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        d[0] = s[2]; // R <- BGRA 里的 R
        d[1] = s[1]; // G
        d[2] = s[0]; // B
        d[3] = s[3]; // A
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 计划文档 D2 验收：alpha = 0/128/255 三档边界精确断言。
    #[test]
    fn premul_alpha_boundaries_exact_bytes() {
        assert_eq!(Rgba::new(255, 255, 255, 0).premultiply_u8(),   [0, 0, 0, 0]);
        assert_eq!(Rgba::new(255, 255, 255, 255).premultiply_u8(), [255, 255, 255, 255]);
        assert_eq!(Rgba::new(255, 0, 0, 128).premultiply_u8(),     [128, 0, 0, 128]);
    }

    /// ★ 防回归：旧实现双预乘会把彩色半透明压暗。这个用例在旧版下会失败。
    /// 黑色遮罩 (0,0,0,128) 因 rgb=0 掩盖不了问题，所以必须用彩色。
    #[test]
    fn premul_color_semitransparent_not_darkened() {
        assert_eq!(Rgba::new(255, 102, 0, 200).premultiply_u8(), [200, 80, 0, 200]);
        assert_eq!(Rgba::new(200, 100, 50, 128).premultiply_u8(), [100, 50, 25, 128]);
    }

    /// normalized 不预乘：交给会自行预乘的 Paint，避免 alpha²。
    #[test]
    fn normalized_keeps_rgb_intact() {
        let n = Rgba::new(255, 102, 0, 200).normalized();
        assert_eq!(n, [1.0, 102.0 / 255.0, 0.0, 200.0 / 255.0]);
    }

    #[test]
    fn bgra_swap() {
        assert_eq!(Rgba::bgra_to_rgba([0x10, 0x20, 0x30, 0xFF]), [0x30, 0x20, 0x10, 0xFF]);
    }

    #[test]
    fn bgra_buf_swap() {
        let src = [0x10u8, 0x20, 0x30, 0xFF];
        let mut dst = [0u8; 4];
        bgra_buf_to_rgba(&mut dst, &src);
        assert_eq!(dst, [0x30, 0x20, 0x10, 0xFF]);
    }
}

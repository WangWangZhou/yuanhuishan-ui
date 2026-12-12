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
        [
            self.r as f32 / 255.0 * a,
            self.g as f32 / 255.0 * a,
            self.b as f32 / 255.0 * a,
            a,
        ]
    }

    /// 只归一化到 0..=1，**不做预乘**。
    /// 供后端把 Rgba 交给会自行预乘的 API（如 tiny-skia `Paint` / `Color`）使用。
    #[inline]
    pub fn normalized(self) -> [f32; 4] {
        [
            self.r as f32 / 255.0,
            self.g as f32 / 255.0,
            self.b as f32 / 255.0,
            self.a as f32 / 255.0,
        ]
    }

    /// 按比例缩放 RGB（alpha 不变）。用于 hover/pressed 等状态色。
    ///
    /// 结果四舍五入并夹在 0..=255，保证黄金图确定性。
    #[inline]
    pub fn scaled(self, factor: f32) -> Self {
        let f = |c: u8| -> u8 { ((c as f32 * factor).round().clamp(0.0, 255.0)) as u8 };
        Self::new(f(self.r), f(self.g), f(self.b), self.a)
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
    let (dst, _) = dst.as_chunks_mut::<4>();
    let (src, _) = src.as_chunks::<4>();
    for (d, s) in dst.iter_mut().zip(src) {
        d[0] = s[2]; // R <- BGRA 里的 R
        d[1] = s[1]; // G
        d[2] = s[0]; // B
        d[3] = s[3]; // A
    }
}

/// 抓屏 BGRA → **预乘** RGBA：换序的同时做预乘。
///
/// 为什么必须预乘：`rgba_bytes()` 的契约是预乘 RGBA，后端像素缓冲也是预乘的。
/// 桌面抓屏通常 A=255（预乘等于不乘），但换成带 alpha 的缓冲时若不预乘，
/// 后端混合会得到偏亮/偏色的结果。A=255 时本函数等价于纯换序。
pub fn bgra_buf_to_premul_rgba(dst: &mut [u8], src: &[u8]) {
    debug_assert_eq!(dst.len(), src.len());
    let (dst, _) = dst.as_chunks_mut::<4>();
    let (src, _) = src.as_chunks::<4>();
    for (d, s) in dst.iter_mut().zip(src) {
        let a = s[3];
        let mul = |c: u8| -> u8 { ((c as u16 * a as u16 + 127) / 255) as u8 };
        d[0] = mul(s[2]);
        d[1] = mul(s[1]);
        d[2] = mul(s[0]);
        d[3] = a;
    }
}

/// 预乘 RGBA → Windows DIB 的 BGRA（上屏前一次换序）。
/// 只换通道顺序，不动 alpha——DIB 数据本身就是预乘的。
pub fn rgba_buf_to_bgra(dst: &mut [u8], src: &[u8]) {
    debug_assert_eq!(dst.len(), src.len());
    let (dst, _) = dst.as_chunks_mut::<4>();
    let (src, _) = src.as_chunks::<4>();
    for (d, s) in dst.iter_mut().zip(src) {
        d[0] = s[2];
        d[1] = s[1];
        d[2] = s[0];
        d[3] = s[3];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 计划文档 D2 验收：alpha = 0/128/255 三档边界精确断言。
    #[test]
    fn premul_alpha_boundaries_exact_bytes() {
        assert_eq!(Rgba::new(255, 255, 255, 0).premultiply_u8(), [0, 0, 0, 0]);
        assert_eq!(
            Rgba::new(255, 255, 255, 255).premultiply_u8(),
            [255, 255, 255, 255]
        );
        assert_eq!(Rgba::new(255, 0, 0, 128).premultiply_u8(), [128, 0, 0, 128]);
    }

    /// ★ 防回归：旧实现双预乘会把彩色半透明压暗。这个用例在旧版下会失败。
    /// 黑色遮罩 (0,0,0,128) 因 rgb=0 掩盖不了问题，所以必须用彩色。
    #[test]
    fn premul_color_semitransparent_not_darkened() {
        assert_eq!(
            Rgba::new(255, 102, 0, 200).premultiply_u8(),
            [200, 80, 0, 200]
        );
        assert_eq!(
            Rgba::new(200, 100, 50, 128).premultiply_u8(),
            [100, 50, 25, 128]
        );
    }

    /// normalized 不预乘：交给会自行预乘的 Paint，避免 alpha²。
    #[test]
    fn normalized_keeps_rgb_intact() {
        let n = Rgba::new(255, 102, 0, 200).normalized();
        assert_eq!(n, [1.0, 102.0 / 255.0, 0.0, 200.0 / 255.0]);
    }

    #[test]
    fn scaled_clamps_and_keeps_alpha() {
        assert_eq!(
            Rgba::new(100, 50, 0, 128).scaled(1.0),
            Rgba::new(100, 50, 0, 128)
        );
        assert_eq!(
            Rgba::new(100, 50, 0, 128).scaled(2.0),
            Rgba::new(200, 100, 0, 128)
        );
        assert_eq!(
            Rgba::new(200, 100, 10, 255).scaled(2.0),
            Rgba::new(255, 200, 20, 255)
        );
        assert_eq!(
            Rgba::new(100, 50, 0, 255).scaled(0.5),
            Rgba::new(50, 25, 0, 255)
        );
    }

    #[test]
    fn bgra_swap() {
        assert_eq!(
            Rgba::bgra_to_rgba([0x10, 0x20, 0x30, 0xFF]),
            [0x30, 0x20, 0x10, 0xFF]
        );
    }

    #[test]
    fn bgra_buf_swap() {
        let src = [0x10u8, 0x20, 0x30, 0xFF];
        let mut dst = [0u8; 4];
        bgra_buf_to_rgba(&mut dst, &src);
        assert_eq!(dst, [0x30, 0x20, 0x10, 0xFF]);
    }

    /// D4 验收：抓屏 BGRA -> 预乘 RGBA。A=255 时等价纯换序；半透明必须预乘。
    #[test]
    fn bgra_buf_to_premul_rgba_exact() {
        // (B,G,R,A) = (0x00, 0x66, 0xff, 0xff) -> 不透明，纯换序
        let src = [0x00u8, 0x66, 0xff, 0xff];
        let mut dst = [0u8; 4];
        bgra_buf_to_premul_rgba(&mut dst, &src);
        assert_eq!(dst, [0xff, 0x66, 0x00, 0xff]);

        // 半透明：R=255,G=102,B=0,A=128 -> (128, 51, 0, 128)
        let src = [0x00u8, 0x66, 0xff, 0x80];
        bgra_buf_to_premul_rgba(&mut dst, &src);
        assert_eq!(dst, [128, 51, 0, 128]);
    }

    /// 上屏换序必须与 from_bgra 可逆（A=255 场景）。
    #[test]
    fn rgba_bgra_roundtrip() {
        let rgba = [0x30u8, 0x20, 0x10, 0xFF];
        let mut bgra = [0u8; 4];
        rgba_buf_to_bgra(&mut bgra, &rgba);
        assert_eq!(bgra, [0x10, 0x20, 0x30, 0xFF]);
        let mut back = [0u8; 4];
        bgra_buf_to_rgba(&mut back, &bgra);
        assert_eq!(back, rgba);
    }
}

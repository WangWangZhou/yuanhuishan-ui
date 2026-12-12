//! 颜色与通道换序：yuanhuishan-core 的纯逻辑，零平台依赖。
//! tiny-skia 没有全局 alpha，透明度统一在此折进颜色（预乘）。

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

    /// 转成 tiny-skia 的预乘 Color：把 alpha 折进 RGB。
    /// 这是“tiny-skia 没有全局 alpha”的统一对策。
    pub fn to_skia_premul(self) -> tiny_skia::Color {
        let a = self.a as f32 / 255.0;
        tiny_skia::Color::from_rgba(
            self.r as f32 / 255.0 * a,
            self.g as f32 / 255.0 * a,
            self.b as f32 / 255.0 * a,
            a,
        )
    }

    /// BGRA -> RGBA 单像素换序（抓屏缓冲是 BGRA）。
    #[inline]
    pub fn bgra_to_rgba(bgra: [u8; 4]) -> [u8; 4] {
        [bgra[2], bgra[1], bgra[0], bgra[3]]
    }
}

/// 整块 BGRA 缓冲换序写入 RGBA 目标（供 Canvas2D::from_bgra 用）。
/// 标量兜底实现；tiny-skia 底层已有 SIMD + LLVM 自动向量化，业务层不手写向量化。
/// 约定：抓屏拿到 BGRA 后只换一次序进 Pixmap，上屏/编码都复用这一份。
pub fn bgra_buf_to_rgba(dst: &mut [u8], src: &[u8]) {
    debug_assert_eq!(dst.len(), src.len());
    for (d, s) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        d[0] = s[2]; // R <- BGR 里的 R
        d[1] = s[1]; // G
        d[2] = s[0]; // B
        d[3] = s[3]; // A
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn premul_alpha_boundaries() {
        let c = Rgba::new(255, 255, 255, 0).to_skia_premul();
        assert_eq!((c.red(), c.green(), c.blue(), c.alpha()), (0.0, 0.0, 0.0, 0.0));

        let c = Rgba::new(255, 128, 0, 255).to_skia_premul();
        assert_eq!((c.red(), c.green(), c.blue(), c.alpha()), (1.0, 128.0 / 255.0, 0.0, 1.0));

        let c = Rgba::new(200, 100, 50, 128).to_skia_premul();
        assert!(c.red() < 1.0 && c.alpha() < 1.0);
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

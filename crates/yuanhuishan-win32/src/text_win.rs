//! DirectWrite 文字后端（Windows）：实现 `yuanhuishan_core::text::TextSystem`。
//!
//! 补 tiny-skia 唯一短板——文字。栅格化到 CPU 位图再贴回预乘 RGBA 缓冲，
//! 不引 GPU、不引 Skia 文本栈，系统中文字形 / emoji 回退免费拿到。
//!
//! ## 链路（W3 / D12–D14）
//! 1. `DWriteCreateFactory` 拿 `IDWriteFactory`；
//! 2. `CreateTextFormat` + `CreateTextLayout` 做排版（DirectWrite 自带字体回退，
//!    CJK 与 emoji 走系统 fallback），字体族先用 `Segoe UI`，locale 用 `zh-CN`；
//! 3. `IDWriteGdiInterop::CreateBitmapRenderTarget` 建 CPU 位图目标；
//! 4. 实现 `IDWriteTextRenderer`，在 `DrawGlyphRun` 里把字形画成**黑底白字**；
//! 5. `GetDIBits` 读回灰度覆盖度，按调用方颜色做**预乘 src-over** 合成。
//!
//! ## 为什么用黑底白字再取亮度
//! `IDWriteBitmapRenderTarget` 的 DIB alpha 通道不可靠（GDI 文本常不写 alpha）。
//! 黑底白字下亮度即覆盖度，比读 alpha 稳，也避开了 ClearType 彩色条纹——
//! 渲染参数用 `clearTypeLevel = 0` 强制灰度抗锯齿。
//!
//! ## DPI
//! `dpi` 只缩放字号（`size * dpi`），坐标与位图仍是设备像素（1 DIP = 1 px），
//! 这样 `x/y` 与 `Canvas2D` 的像素坐标一致，不会二次缩放。
//! W4/D19 接 `SetProcessDpiAware` 后由窗口层传入真实缩放比。

#![allow(clippy::too_many_arguments)]

use std::ffi::c_void;
use std::mem::size_of;

use windows::core::{implement, IUnknown, PCWSTR};
use windows::Win32::Foundation::{BOOL, COLORREF, RECT};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteBitmapRenderTarget, IDWriteFactory, IDWriteGdiInterop,
    IDWriteInlineObject, IDWritePixelSnapping_Impl, IDWriteRenderingParams, IDWriteTextLayout,
    IDWriteTextRenderer, IDWriteTextRenderer_Impl, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_NORMAL,
    DWRITE_GLYPH_RUN, DWRITE_GLYPH_RUN_DESCRIPTION, DWRITE_MATRIX, DWRITE_MEASURING_MODE,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_PIXEL_GEOMETRY_FLAT, DWRITE_RENDERING_MODE_NATURAL,
    DWRITE_STRIKETHROUGH, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_METRICS, DWRITE_UNDERLINE,
    DWRITE_WORD_WRAPPING_NO_WRAP,
};
use windows::Win32::Graphics::Gdi::{
    FillRect, GdiFlush, GetCurrentObject, GetDIBits, GetStockObject, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, BLACK_BRUSH, DIB_RGB_COLORS, HBITMAP, HBRUSH, OBJ_BITMAP,
};

use yuanhuishan_core::color::Rgba;
use yuanhuishan_core::text::TextSystem;

/// DirectWrite 文本系统。创建失败返回 `None`（正常路径不 panic）。
pub struct DirectWriteText {
    factory: IDWriteFactory,
    gdi_interop: IDWriteGdiInterop,
    rendering_params: IDWriteRenderingParams,
    /// DPI 缩放（1.0 = 100%）。只作用于字号，不作用于坐标。
    dpi: f32,
}

impl DirectWriteText {
    /// 新建文字系统；`dpi` 一般取 `GetDpiForWindow(hwnd) / 96.0`。
    pub fn new(dpi: f32) -> Option<Self> {
        let dpi = if dpi.is_finite() && dpi > 0.0 {
            dpi
        } else {
            1.0
        };
        unsafe {
            let factory: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED).ok()?;
            let gdi_interop = factory.GetGdiInterop().ok()?;
            // clearTypeLevel = 0 → 灰度抗锯齿，避免彩色子像素条纹干扰 alpha 提取。
            let rendering_params = factory
                .CreateCustomRenderingParams(
                    1.8,
                    0.0,
                    0.0,
                    DWRITE_PIXEL_GEOMETRY_FLAT,
                    DWRITE_RENDERING_MODE_NATURAL,
                )
                .or_else(|_| factory.CreateRenderingParams())
                .ok()?;
            Some(Self {
                factory,
                gdi_interop,
                rendering_params,
                dpi,
            })
        }
    }

    pub fn dpi(&self) -> f32 {
        self.dpi
    }

    /// 排版：字号按 DPI 缩放；max width/height 给足，调用方坐标系内不换行。
    fn layout(&self, s: &str, size: f32) -> Option<IDWriteTextLayout> {
        unsafe {
            let family = wide("Segoe UI");
            let locale = wide("zh-CN");
            let format = self
                .factory
                .CreateTextFormat(
                    PCWSTR(family.as_ptr()),
                    None,
                    DWRITE_FONT_WEIGHT_NORMAL,
                    DWRITE_FONT_STYLE_NORMAL,
                    DWRITE_FONT_STRETCH_NORMAL,
                    size * self.dpi,
                    PCWSTR(locale.as_ptr()),
                )
                .ok()?;
            format
                .SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING)
                .ok()?;
            format
                .SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_NEAR)
                .ok()?;
            format.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP).ok()?;

            let utf16: Vec<u16> = s.encode_utf16().collect();
            self.factory
                .CreateTextLayout(&utf16, &format, 10_000.0, 10_000.0)
                .ok()
        }
    }
}

impl TextSystem for DirectWriteText {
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
    ) {
        if s.is_empty() || w == 0 || h == 0 || stride < w as usize * 4 {
            return;
        }
        let Some(layout) = self.layout(s, size) else {
            return;
        };

        let Ok(rt) = (unsafe { self.gdi_interop.CreateBitmapRenderTarget(None, w, h) }) else {
            return;
        };

        unsafe {
            let hdc = rt.GetMemoryDC();
            // 黑底：亮度即覆盖度。
            let rect = RECT {
                left: 0,
                top: 0,
                right: w as i32,
                bottom: h as i32,
            };
            let black = HBRUSH(GetStockObject(BLACK_BRUSH).0);
            FillRect(hdc, &rect, black);

            let renderer: IDWriteTextRenderer = BitmapTextRenderer {
                target: rt.clone(),
                params: self.rendering_params.clone(),
                color: COLORREF(0x00FF_FFFF), // COLORREF 0x00BBGGRR, 白色
            }
            .into();
            if layout.Draw(None::<*const c_void>, &renderer, x, y).is_err() {
                return;
            }
            let _ = GdiFlush();

            // 从渲染目标的 DIB 读回 BGRA。
            let mut scratch = vec![0u8; (w as usize) * (h as usize) * 4];
            let mut bmi = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w as i32,
                    biHeight: -(h as i32),
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                bmiColors: [Default::default()],
            };
            let hbmp = HBITMAP(GetCurrentObject(hdc, OBJ_BITMAP).0);
            let lines = GetDIBits(
                hdc,
                hbmp,
                0,
                h,
                Some(scratch.as_mut_ptr().cast()),
                &mut bmi,
                DIB_RGB_COLORS,
            );
            if lines != h as i32 {
                return;
            }

            composite_premul(buf, stride, w, h, &scratch, color);
        }
    }

    fn measure(&self, s: &str, size: f32) -> (f32, f32) {
        if s.is_empty() {
            return (0.0, 0.0);
        }
        let Some(layout) = self.layout(s, size) else {
            return (0.0, 0.0);
        };
        let mut metrics = DWRITE_TEXT_METRICS::default();
        unsafe {
            if layout.GetMetrics(&mut metrics).is_err() {
                return (0.0, 0.0);
            }
        }
        (metrics.width, metrics.height)
    }
}

/// 黑底白字位图 → 目标预乘 RGBA 缓冲的 src-over 合成。
///
/// `mask` 是 DIB 读回的 BGRA（灰度白字），取最大通道作为覆盖度。
/// `color` 是接口层的**非预乘**颜色。
fn composite_premul(buf: &mut [u8], stride: usize, w: u32, h: u32, mask: &[u8], color: Rgba) {
    let [cr, cg, cb, ca] = color.premultiply_u8();
    let ca = ca as u32;
    let (mask, _) = mask.as_chunks::<4>();
    if mask.len() < (w as usize) * (h as usize) {
        return;
    }
    for row in 0..h as usize {
        for col in 0..w as usize {
            let m = mask[row * w as usize + col];
            // 灰度 AA：三通道相同，取最大防个别 ClearType 残留。
            let cov = m[0].max(m[1]).max(m[2]) as u32;
            if cov == 0 {
                continue;
            }
            let sa = (ca * cov + 127) / 255;
            if sa == 0 {
                continue;
            }
            let sr = (cr as u32 * cov + 127) / 255;
            let sg = (cg as u32 * cov + 127) / 255;
            let sb = (cb as u32 * cov + 127) / 255;

            let di = row * stride + col * 4;
            if di + 3 >= buf.len() {
                continue;
            }
            let inv = 255 - sa;
            let over =
                |sc: u32, dc: u8| -> u8 { (sc + (dc as u32 * inv + 127) / 255).min(255) as u8 };
            buf[di] = over(sr, buf[di]);
            buf[di + 1] = over(sg, buf[di + 1]);
            buf[di + 2] = over(sb, buf[di + 2]);
            buf[di + 3] = over(sa, buf[di + 3]);
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

/// `IDWriteTextRenderer` 的最小实现：只处理字形，下划线/删除线不参与截图文字。
#[implement(IDWriteTextRenderer)]
struct BitmapTextRenderer {
    target: IDWriteBitmapRenderTarget,
    params: IDWriteRenderingParams,
    color: COLORREF,
}

// 注意：windows-rs 0.58 的 `#[implement]` 生成 `<Type>_Impl` 包装类型，
// `_Impl` trait 必须实现在这个生成类型上（0.58 的宏文档注释仍是旧写法）。
impl IDWritePixelSnapping_Impl for BitmapTextRenderer_Impl {
    fn IsPixelSnappingDisabled(
        &self,
        _clientdrawingcontext: *const c_void,
    ) -> windows::core::Result<BOOL> {
        Ok(BOOL(1))
    }

    fn GetCurrentTransform(
        &self,
        _clientdrawingcontext: *const c_void,
        transform: *mut DWRITE_MATRIX,
    ) -> windows::core::Result<()> {
        unsafe {
            if let Some(t) = transform.as_mut() {
                *t = DWRITE_MATRIX {
                    m11: 1.0,
                    m12: 0.0,
                    m21: 0.0,
                    m22: 1.0,
                    dx: 0.0,
                    dy: 0.0,
                };
            }
        }
        Ok(())
    }

    fn GetPixelsPerDip(&self, _clientdrawingcontext: *const c_void) -> windows::core::Result<f32> {
        // 字号已按 DPI 缩放，运行期 1 DIP = 1 px。
        Ok(1.0)
    }
}

impl IDWriteTextRenderer_Impl for BitmapTextRenderer_Impl {
    fn DrawGlyphRun(
        &self,
        _clientdrawingcontext: *const c_void,
        baselineoriginx: f32,
        baselineoriginy: f32,
        measuringmode: DWRITE_MEASURING_MODE,
        glyphrun: *const DWRITE_GLYPH_RUN,
        _glyphrundescription: *const DWRITE_GLYPH_RUN_DESCRIPTION,
        _clientdrawingeffect: Option<&IUnknown>,
    ) -> windows::core::Result<()> {
        unsafe {
            self.target.DrawGlyphRun(
                baselineoriginx,
                baselineoriginy,
                measuringmode,
                glyphrun,
                &self.params,
                self.color,
                None,
            )
        }
    }

    fn DrawUnderline(
        &self,
        _clientdrawingcontext: *const c_void,
        _baselineoriginx: f32,
        _baselineoriginy: f32,
        _underline: *const DWRITE_UNDERLINE,
        _clientdrawingeffect: Option<&IUnknown>,
    ) -> windows::core::Result<()> {
        Ok(())
    }

    fn DrawStrikethrough(
        &self,
        _clientdrawingcontext: *const c_void,
        _baselineoriginx: f32,
        _baselineoriginy: f32,
        _strikethrough: *const DWRITE_STRIKETHROUGH,
        _clientdrawingeffect: Option<&IUnknown>,
    ) -> windows::core::Result<()> {
        Ok(())
    }

    fn DrawInlineObject(
        &self,
        _clientdrawingcontext: *const c_void,
        _originx: f32,
        _originy: f32,
        _inlineobject: Option<&IDWriteInlineObject>,
        _issideways: BOOL,
        _isrighttoleft: BOOL,
        _clientdrawingeffect: Option<&IUnknown>,
    ) -> windows::core::Result<()> {
        Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn composite_full_coverage_replaces_transparent_target() {
        let mut buf = vec![0u8; 4];
        let mask = [255u8, 255, 255, 255];
        composite_premul(&mut buf, 4, 1, 1, &mask, Rgba::new(255, 0, 0, 255));
        assert_eq!(buf, [255, 0, 0, 255]);
    }

    #[test]
    fn composite_half_coverage_is_premultiplied() {
        let mut buf = vec![0u8; 4];
        let mask = [128u8, 128, 128, 255];
        composite_premul(&mut buf, 4, 1, 1, &mask, Rgba::WHITE);
        // 覆盖度 128：预乘 (128,128,128,128)
        assert_eq!(buf, [128, 128, 128, 128]);
    }

    #[test]
    fn composite_semi_transparent_color() {
        let mut buf = vec![0u8; 4];
        let mask = [255u8, 255, 255, 255];
        composite_premul(&mut buf, 4, 1, 1, &mask, Rgba::new(255, 0, 0, 128));
        // 红色 alpha=128 预乘后 (128,0,0,128)
        assert_eq!(buf, [128, 0, 0, 128]);
    }

    #[test]
    fn composite_zero_coverage_leaves_target() {
        let mut buf = vec![1u8, 2, 3, 4];
        let mask = [0u8, 0, 0, 0];
        composite_premul(&mut buf, 4, 1, 1, &mask, Rgba::WHITE);
        assert_eq!(buf, [1, 2, 3, 4]);
    }
}

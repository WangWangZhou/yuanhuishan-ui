//! `CanvasBackend` —— 双后端并存的唯一契约。
//!
//! 设计红线（见开发文档 §14 双后端治理）：
//! 1. 本文件以及 `yuanhuishan-core` 内**不得出现** `tiny_skia::` / `skia_safe::` 字样；
//! 2. trait 边界上只出现自研类型（`Rgba` / `Rect` / `TextSystem`）与 `&[u8]`；
//! 3. `rgba_bytes()` 两个后端必须返回同一格式：预乘 RGBA、stride = width*4、原点左上。
//!    只要这条成立，`PlatformWindow::present` / `Widget` / `SchemaCompiler` 一字不用改。
//!
//! 运行期双后端同开（截图窗口 tiny-skia + 控制面板 skia）由工厂按 `BackendKind` 分发，
//! 两个 impl 互不感知、互不可见。

use crate::color::Rgba;
use crate::text::TextSystem;

/// 后端种类。窗口在创建时选定，一个窗口/面板只持一个后端实例。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BackendKind {
    TinySkia,
    Skia,
}

impl BackendKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TinySkia => "tiny-skia",
            Self::Skia => "skia",
        }
    }
}

/// 绘制指令：跨后端传递的**唯一合法通道**之一（另一条是像素通道 `rgba_bytes`）。
///
/// 截图窗口把标注操作序列化成 `DrawOp` 序列，控制面板（另一后端）replay 成自己的像素，
/// 从而实现 WYSIWYG 一致。禁止跨后端传递 `Pixmap` / `Surface` 等引擎原生类型。
#[derive(Debug, Clone, PartialEq)]
pub enum DrawOp {
    FillRect { x: f32, y: f32, w: f32, h: f32, color: Rgba },
    StrokeRect { x: f32, y: f32, w: f32, h: f32, color: Rgba, width: f32, dashed: bool },
    RoundedRect { x: f32, y: f32, w: f32, h: f32, radius: f32, color: Rgba },
    Text { s: String, x: f32, y: f32, size: f32, color: Rgba },
    Blur { x: u32, y: u32, w: u32, h: u32, radius: u32 },
    Mosaic { x: u32, y: u32, w: u32, h: u32, block: u32 },
}

/// 渲染后端契约。两个 impl 分别位于：
/// - `yuanhuishan-backend-tiny-skia`（CPU，轻量，截图主路径）
/// - `yuanhuishan-backend-skia`（CPU/GPU，富文本/SVG/Lottie，控制面板）
pub trait CanvasBackend: Send {
    fn new(w: u32, h: u32) -> Option<Self>
    where
        Self: Sized;

    /// 从 BGRA 屏幕缓冲直接构造。截图路径的关键：一次换序进后端像素缓冲。
    fn from_bgra(buf: &[u8], w: u32, h: u32) -> Option<Self>
    where
        Self: Sized;

    fn width(&self) -> u32;
    fn height(&self) -> u32;

    fn clear(&mut self, c: Rgba);
    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba);
    fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32,
                   c: Rgba, width: f32, dashed: bool);
    fn fill_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32,
                         radius: f32, c: Rgba);
    /// 文字由后端内部完成：tiny-skia 走注入的 `TextSystem`(DirectWrite)，
    /// skia 走自带 textlayout（此时忽略 `_ts`）。业务层无感。
    fn draw_text(&mut self, _ts: &dyn TextSystem,
                 s: &str, x: f32, y: f32, size: f32, color: Rgba);
    fn blur_region(&mut self, x: u32, y: u32, w: u32, h: u32, radius: u32);
    fn mosaic_region(&mut self, x: u32, y: u32, w: u32, h: u32, block: u32);

    /// 上屏用：预乘 RGBA，stride = width*4，原点左上。两后端必须对齐。
    fn rgba_bytes(&self) -> &[u8];

    /// 回放一份绘制指令（跨后端 WYSIWYG 的落地点）。默认逐条分派，后端可覆写做批处理。
    fn replay(&mut self, ops: &[DrawOp], ts: &dyn TextSystem)
    where
        Self: Sized,
    {
        for op in ops {
            match op {
                DrawOp::FillRect { x, y, w, h, color } =>
                    self.fill_rect(*x, *y, *w, *h, *color),
                DrawOp::StrokeRect { x, y, w, h, color, width, dashed } =>
                    self.stroke_rect(*x, *y, *w, *h, *color, *width, *dashed),
                DrawOp::RoundedRect { x, y, w, h, radius, color } =>
                    self.fill_rounded_rect(*x, *y, *w, *h, *radius, *color),
                DrawOp::Text { s, x, y, size, color } =>
                    self.draw_text(ts, s, *x, *y, *size, *color),
                DrawOp::Blur { x, y, w, h, radius } =>
                    self.blur_region(*x, *y, *w, *h, *radius),
                DrawOp::Mosaic { x, y, w, h, block } =>
                    self.mosaic_region(*x, *y, *w, *h, *block),
            }
        }
    }
}

/// 后端工厂。两个 feature 同时开启时两个分支都编进来，运行期按 `kind` 各 new 各的实例，
/// 因此**同一进程内可同时持有 tiny-skia 与 skia 两个后端**（双后端同开）。
#[cfg(any(feature = "backend-tiny-skia", feature = "backend-skia"))]
pub fn create_backend(kind: BackendKind, w: u32, h: u32)
    -> Option<alloc::boxed::Box<dyn CanvasBackend>>
{
    match kind {
        #[cfg(feature = "backend-tiny-skia")]
        BackendKind::TinySkia => yuanhuishan_backend_tiny_skia::TinySkiaBackend::new(w, h)
            .map(|b| alloc::boxed::Box::new(b) as alloc::boxed::Box<dyn CanvasBackend>),
        #[cfg(feature = "backend-skia")]
        BackendKind::Skia => yuanhuishan_backend_skia::SkiaBackend::new(w, h)
            .map(|b| alloc::boxed::Box::new(b) as alloc::boxed::Box<dyn CanvasBackend>),
        #[allow(unreachable_patterns)]
        _ => None,
    }
}

#[cfg(not(any(feature = "backend-tiny-skia", feature = "backend-skia")))]
pub fn create_backend(_kind: BackendKind, _w: u32, _h: u32)
    -> Option<alloc::boxed::Box<dyn CanvasBackend>>
{
    None
}

extern crate alloc;

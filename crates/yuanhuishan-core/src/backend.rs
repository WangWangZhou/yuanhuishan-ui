//! `CanvasBackend` —— 多后端并存的唯一契约。
//!
//! 设计红线（开发文档 §14 双后端治理 / backend-rules.md）：
//! 1. 本文件以及 `yuanhuishan-core` 内**不得出现** `tiny_skia::` / `skia_safe::` 字样；
//! 2. trait 边界上只出现自研类型（`Rgba` / `Rect` / `TextSystem`）与 `&[u8]`；
//! 3. `rgba_bytes()` 所有后端必须返回同一格式：预乘 RGBA、stride = width*4、原点左上。
//!    只要这条成立，`PlatformWindow::present` / `Widget` / `SchemaCompiler` 一字不用改；
//! 4. **core 不提供后端工厂**。工厂/注册表位于 `yuanhuishan-runtime`——
//!    core 反向依赖后端 crate 会形成 Cargo 依赖环（Cargo 只允许 dev-dependencies 成环）。
//!
//! 多后端形态（见开发文档 §14.9）：
//! - 编译期多选一：feature 选一个后端进二进制；
//! - 运行期同开分工：一进程多实例，按窗口/面板各持一个后端；
//! - 运行期插件化：等 `yuanhuishan-ffi` C ABI 稳定后再议。

// `stroke_rect` 等是双后端的稳定契约，参数拆分意味着所有后端跟改；
// 参数个数是刻意保留的，不是遗漏。改 trait 签名前先按 SKILL 安全阀反问。
#![allow(clippy::too_many_arguments)]

use crate::color::Rgba;
use crate::text::TextSystem;

/// 后端种类。窗口在创建时选定，一个窗口/面板只持一个后端实例。
///
/// 新增后端 = 在此加一个变体 + 在 `yuanhuishan-runtime` 的 registry 加一行 cfg 分支。
/// **不要**为此修改 `CanvasBackend` trait 签名——改一次 trait 意味着所有已有后端都要跟着改，
/// 这是多后端最贵的动作（见 backend-rules.md 四道闸第 3 条）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BackendKind {
    /// 后端 A：tiny-skia，CPU，轻量，截图主路径（默认）
    TinySkia,
    /// 后端 B：skia-safe，CPU/GPU，富文本 / SVG / Lottie，控制面板
    Skia,
    /// 后端 C 样板：Wasm Canvas API（N2 落地），当前未实现
    Canvas,
    /// 后端 D 样板：Direct2D（Windows 原生轻量档，N1 后按需），当前未实现
    Direct2D,
}

impl BackendKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::TinySkia => "tiny-skia",
            Self::Skia => "skia",
            Self::Canvas => "canvas",
            Self::Direct2D => "direct2d",
        }
    }

    /// 该后端是否已在本构建中可用（由 runtime registry 依据 feature 判定）。
    /// core 不知道 feature，永远返回 false；真实判定在 `yuanhuishan-runtime`。
    pub const fn is_available(self) -> bool {
        false
    }
}

/// 能力位。后端缺失某能力时走降级路径，禁止 panic、禁止静默画错（四道闸第 4 条）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Capability {
    Gpu,
    Blur,
    Mosaic,
    RichText,
    Svg,
}

/// 绘制指令：跨后端传递的**唯一合法通道**之一（另一条是像素通道 `rgba_bytes`）。
///
/// 截图窗口把标注操作序列化成 `DrawOp` 序列，控制面板（另一后端）replay 成自己的像素，
/// 从而实现 WYSIWYG 一致。禁止跨后端传递 `Pixmap` / `Surface` 等引擎原生类型。
#[derive(Debug, Clone, PartialEq)]
pub enum DrawOp {
    FillRect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: Rgba,
    },
    StrokeRect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        color: Rgba,
        width: f32,
        dashed: bool,
    },
    /// 直线（标注箭头由三条 `Line` 组成）。
    Line {
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        color: Rgba,
        width: f32,
    },
    /// 圆形描边（标注）。
    Circle {
        cx: f32,
        cy: f32,
        radius: f32,
        color: Rgba,
        width: f32,
    },
    RoundedRect {
        x: f32,
        y: f32,
        w: f32,
        h: f32,
        radius: f32,
        color: Rgba,
    },
    Text {
        s: String,
        x: f32,
        y: f32,
        size: f32,
        color: Rgba,
    },
    Blur {
        x: u32,
        y: u32,
        w: u32,
        h: u32,
        radius: u32,
    },
    Mosaic {
        x: u32,
        y: u32,
        w: u32,
        h: u32,
        block: u32,
    },
}

/// 渲染后端契约。impl 位于各自 crate，互不感知、互不可见：
/// - `yuanhuishan-backend-tiny-skia`（CPU，默认）
/// - `yuanhuishan-backend-skia`（CPU/GPU，可选）
/// - 新增后端照 `assets/backend-method.rs` + 四道闸办理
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
    fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba, width: f32, dashed: bool);
    fn stroke_line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, c: Rgba, width: f32);
    fn stroke_circle(&mut self, cx: f32, cy: f32, radius: f32, c: Rgba, width: f32);
    fn fill_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, c: Rgba);
    /// 文字由后端内部完成：tiny-skia 走注入的 `TextSystem`(DirectWrite)，
    /// skia 走自带 textlayout（此时忽略 `_ts`）。业务层无感。
    fn draw_text(&mut self, _ts: &dyn TextSystem, s: &str, x: f32, y: f32, size: f32, color: Rgba);
    fn blur_region(&mut self, x: u32, y: u32, w: u32, h: u32, radius: u32);
    fn mosaic_region(&mut self, x: u32, y: u32, w: u32, h: u32, block: u32);

    /// 上屏用：预乘 RGBA，stride = width*4，原点左上。所有后端必须对齐。
    fn rgba_bytes(&self) -> &[u8];

    /// 能力查询。默认全不支持，后端按需覆写；上层据此降级而非 panic。
    fn supports(&self, _cap: Capability) -> bool {
        false
    }

    /// 回放一份绘制指令（跨后端 WYSIWYG 的落地点）。默认逐条分派，后端可覆写做批处理。
    ///
    /// ⚠️ 不能加 `where Self: Sized`：`Canvas2D` 持有 `Box<dyn CanvasBackend>`，
    /// 带 Sized 约束的方法在 trait object 上不可调用。
    fn replay(&mut self, ops: &[DrawOp], ts: &dyn TextSystem) {
        for op in ops {
            match op {
                DrawOp::FillRect { x, y, w, h, color } => self.fill_rect(*x, *y, *w, *h, *color),
                DrawOp::StrokeRect {
                    x,
                    y,
                    w,
                    h,
                    color,
                    width,
                    dashed,
                } => self.stroke_rect(*x, *y, *w, *h, *color, *width, *dashed),
                DrawOp::Line {
                    x1,
                    y1,
                    x2,
                    y2,
                    color,
                    width,
                } => self.stroke_line(*x1, *y1, *x2, *y2, *color, *width),
                DrawOp::Circle {
                    cx,
                    cy,
                    radius,
                    color,
                    width,
                } => self.stroke_circle(*cx, *cy, *radius, *color, *width),
                DrawOp::RoundedRect {
                    x,
                    y,
                    w,
                    h,
                    radius,
                    color,
                } => self.fill_rounded_rect(*x, *y, *w, *h, *radius, *color),
                DrawOp::Text {
                    s,
                    x,
                    y,
                    size,
                    color,
                } => self.draw_text(ts, s, *x, *y, *size, *color),
                DrawOp::Blur { x, y, w, h, radius } => {
                    if self.supports(Capability::Blur) {
                        self.blur_region(*x, *y, *w, *h, *radius);
                    }
                }
                DrawOp::Mosaic { x, y, w, h, block } => {
                    if self.supports(Capability::Mosaic) {
                        self.mosaic_region(*x, *y, *w, *h, *block);
                    }
                }
            }
        }
    }
}

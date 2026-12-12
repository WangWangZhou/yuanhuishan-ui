//! # yuanhuishan-core
//!
//! 纯逻辑核心：只定义契约与数学，不认识任何渲染引擎、窗口系统或后端 crate。
//!
//! ## 依赖红线（开发文档 §14.4 / backend-rules.md）
//! - `[dependencies]` 必须为空；
//! - 本 crate 源码内不得出现 `tiny_skia` / `skia_safe` 字样（注释除外）；
//! - 后端工厂/注册表在 `yuanhuishan-runtime`，平台实现在 `yuanhuishan-win32` 等 crate。
//!
//! ## 模块
//! - [`backend`]：`CanvasBackend` 契约、`BackendKind`、`DrawOp`、`Capability`
//! - [`canvas`]：业务层唯一绘制入口 `Canvas2D`
//! - [`color`]：`Rgba` 预乘/归一化/BGRA 换序的纯数学
//! - [`effect`]：三次盒式模糊与块均值马赛克（只处理目标区域）
//! - [`event`]：选区拖拽状态机（平台无关）
//! - [`geom`]：点/矩形/脏矩形合并
//! - [`platform`]：`PlatformWindow` 上屏契约
//! - [`text`]：`TextSystem` 文字栅格化契约
//! - [`widget`]：控件层
//! - [`ui`]：控件事件分发（命中 → 消费 → 回调，未消费向上冒泡）
//! - [`schema`] / [`hot_reload`] / [`state_store`]：`.yhs` 解析、HMR 与状态回填
//!   （W6/W8/W9 补齐）

pub mod backend;
pub mod canvas;
pub mod color;
pub mod effect;
pub mod event;
pub mod geom;
pub mod hot_reload;
pub mod platform;
pub mod schema;
pub mod state_store;
pub mod text;
pub mod ui;
pub mod widget;

pub use backend::{BackendKind, CanvasBackend, Capability, DrawOp};
pub use canvas::Canvas2D;
pub use color::Rgba;
pub use effect::{blur_region, mosaic_region};
pub use event::{MouseButton, PointerEvent, SelectionMachine, SelectionUpdate};
pub use geom::{merge_dirty, Point, Rect};
pub use platform::{PlatformWindow, PresentError};
pub use state_store::{StateStore, WidgetState};
pub use text::TextSystem;
pub use ui::Ui;
pub use widget::{
    ArrowMark, Button, ButtonState, CircleMark, RectMark, SelectionRect, TextMark, Toolbar, Widget,
    WidgetId,
};

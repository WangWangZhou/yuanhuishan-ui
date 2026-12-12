//! yuanhuishan-win32 —— N0 唯一平台实现（DirectWrite + Win32 + GDI）。
//!
//! 现状（W1 / M0）：
//! - `window_win::Win32Window`：Win32 窗口 + 一次 `StretchDIBits` 上屏；
//! - `text_win::DirectWriteText`：DirectWrite 的 `TextSystem` 实现（W3 已完成）。
//!
//! 这两个模块仅在 Windows 下编译，故文档里不写成 intra-doc 链接，
//! 否则在 Linux CI 上 `cargo doc -D warnings` 会因链接目标不存在而失败。
//!
//! 平台 trait 定义在 `yuanhuishan-core::platform`，本 crate 只做 Windows 实现。

#[cfg(windows)]
pub mod text_win;
#[cfg(windows)]
pub mod window_win;

#[cfg(windows)]
pub use window_win::Win32Window;

/// 占位标记：抓屏链路（ScreenCapture）尚未实装，属 N0 后续任务。
pub const CAPTURE_PLACEHOLDER: &str = "yuanhuishan-win32 ScreenCapture 待 N0 后续任务实装";

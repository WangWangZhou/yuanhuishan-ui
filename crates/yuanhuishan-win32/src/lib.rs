//! yuanhuishan-win32 —— N0 唯一平台实现（DirectWrite + Win32 + GDI）。
//!
//! 现状：骨架。text_win.rs 提供 DirectWrite 的 `TextSystem` 实现；
//! `PlatformWindow` / `ScreenCapture` 与 StretchDIBits 上屏链路待 N0/D3-D4 补齐。

pub mod text_win;

/// 占位标记：上屏链路未实装。
pub const PLACEHOLDER: &str = "yuanhuishan-win32 present() 待 N0/D4 实装";

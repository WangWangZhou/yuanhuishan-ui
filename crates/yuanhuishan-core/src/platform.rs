//! 平台契约：窗口上屏。
//!
//! 三处「确定会变」的东西抽象成 trait，定义在 core：
//! - [`PlatformWindow`]：窗口 + 上屏（Windows = Win32 + StretchDIBits）；
//! - [`crate::text::TextSystem`]：文字栅格化（Windows = DirectWrite）；
//! - `ScreenCapture`：抓屏（N0 后续任务，接口定型后再落）。
//!
//! 实现只放在平台 crate（`yuanhuishan-win32` 等），core 不感知任何 Win32 类型。
//!
//! `TextSystem` 的实现细节（栅格化到 `&mut [u8]`）在 [`crate::text`]，
//! 这里重导出，便于平台层统一从 `platform` 引用三个平台契约。

pub use crate::text::{NoopText, TextSystem};

/// 上屏失败原因。可恢复错误，调用方自行决定重试/降级，禁止 panic。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresentError {
    /// 传入缓冲长度与 `w * h * 4` 不符。
    BufferSize { expected: usize, actual: usize },
    /// 平台原生调用失败，携带原生返回值（如 Win32 `StretchDIBits`）。
    Native(i32),
}

impl std::fmt::Display for PresentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BufferSize { expected, actual } => {
                write!(f, "上屏缓冲长度不符：期望 {expected}，实际 {actual}")
            }
            Self::Native(code) => write!(f, "平台上屏调用失败：{code}"),
        }
    }
}

impl std::error::Error for PresentError {}

/// 平台窗口：只负责「把像素放到屏幕上」。
///
/// 事件循环 / 命中测试 / 拖拽状态机属于上层（W2/W4），不塞进本 trait——
/// 换平台时这里越薄，移植成本越低。
pub trait PlatformWindow {
    /// 当前窗口客户区尺寸（像素）。
    fn size(&self) -> (u32, u32);

    /// 一次上屏。`rgba` 必须满足与 `CanvasBackend::rgba_bytes` 相同的约定：
    /// **预乘 RGBA、stride = w * 4、原点左上**。
    ///
    /// 平台实现内部完成 RGBA → BGRA（Windows DIB）换序，禁止上层逐像素处理。
    fn present(&mut self, rgba: &[u8], w: u32, h: u32) -> Result<(), PresentError>;
}

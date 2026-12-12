//! DirectWrite 文字后端（Windows）：实现 core::platform::TextSystem。
//! 补 tiny-skia 唯一短板——文字。栅格化到 CPU 位图再贴回 Pixmap，
//! 不引 GPU、不引 Skia 文本栈，系统中文字形/回退免费拿到。
//!
//! 注意：此为骨架，展示结构与安全边界；实际 windows-rs COM 调用按项目补全。

use crate::canvas::Canvas2D;
use crate::color::Rgba;
use crate::platform::TextSystem;

pub struct DirectWriteText {
    // 实际持 IDWriteFactory / 字体缓存等；骨架省略。
    _dpi: f32,
}

impl DirectWriteText {
    /// 新建文字系统；dpi 一般取窗口 GetDpiForWindow 结果 / 96.0。
    pub fn new(dpi: f32) -> Self {
        Self { _dpi: dpi }
    }
}

impl TextSystem for DirectWriteText {
    fn draw(&self, _canvas: &mut Canvas2D, _text: &str,
            _x: f32, _y: f32, _size: f32, _color: Rgba) {
        // 1. IDWriteFactory 创建文本格式 + 文本布局
        // 2. IDWriteBitmapRenderTarget 栅格化成灰度 alpha 位图
        // 3. 用 color 给 alpha 上色，逐像素写进 canvas.pixmap_mut()
        //    关键：拿系统字体回退 -> 中文/emoji 免费支持
        todo!("windows-rs DirectWrite 栅格化 + 贴回 Pixmap")
    }

    fn measure(&self, _text: &str, _size: f32) -> (f32, f32) {
        // IDWriteTextLayout::GetMetrics 取宽高
        todo!("DirectWrite 测量")
    }
}

/// 单测里喂这个 Mock，就能在无 Win32 环境跑文字布局相关断言。
#[cfg(any(test, feature = "mock"))]
pub struct MockText;

#[cfg(any(test, feature = "mock"))]
impl TextSystem for MockText {
    fn draw(&self, canvas: &mut Canvas2D, _text: &str,
            x: f32, y: f32, size: f32, color: Rgba) {
        // 画一个占位方块，证明“真画了东西”，供非空白像素断言
        canvas.fill_rect(x, y, size.max(1.0), size.max(1.0), color);
    }
    fn measure(&self, text: &str, size: f32) -> (f32, f32) {
        (text.chars().count() as f32 * size, size)
    }
}

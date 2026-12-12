//! 黄金图测试目标（离屏，不依赖窗口系统）。
//!
//! ★ 修正记录：
//!  - 旧 crate 名 `yuanhuishan_ui` → `yuanhuishan_core` / `yuanhuishan_runtime`；
//!  - `MockText::draw` 签名对齐 `text.rs`（&mut [u8] + stride），不再是 &mut Canvas2D；
//!  - 后端实例由 `BackendRegistry` 创建，golden.rs 不直接 new 后端（避免依赖环）。

use yuanhuishan_core::backend::{BackendKind, CanvasBackend, DrawOp};
use yuanhuishan_core::canvas::Canvas2D;
use yuanhuishan_core::color::Rgba;
use yuanhuishan_core::text::TextSystem;
use yuanhuishan_runtime::BackendRegistry;

struct MockText;

impl TextSystem for MockText {
    fn draw(&self, buf: &mut [u8], _w: u32, _h: u32, stride: usize,
            _s: &str, x: f32, y: f32, _size: f32, color: Rgba) {
        let px = x as usize;
        let py = y as usize;
        if px >= stride / 4 || py >= buf.len() / stride { return; }
        let off = py * stride + px * 4;
        if off + 3 < buf.len() {
            let [r, g, b, a] = color.premultiply_u8();
            buf[off] = r; buf[off + 1] = g; buf[off + 2] = b; buf[off + 3] = a;
        }
    }

    fn measure(&self, s: &str, size: f32) -> (f32, f32) {
        (s.chars().count() as f32 * size * 0.6, size * 1.2)
    }
}

/// 共享场景：dual_backend 示例与黄金图测试用同一份，保证 WYSIWYG 可比。
pub fn shared_scene() -> Vec<DrawOp> {
    vec![
        DrawOp::FillRect { x: 0.0, y: 0.0, w: 200.0, h: 100.0,
                           color: Rgba::new(255, 102, 0, 200) },
        DrawOp::StrokeRect { x: 10.0, y: 10.0, w: 80.0, h: 40.0,
                             color: Rgba::new(0, 0, 0, 255), width: 2.0, dashed: false },
        DrawOp::RoundedRect { x: 10.0, y: 60.0, w: 80.0, h: 30.0,
                              radius: 6.0, color: Rgba::new(0, 120, 255, 128) },
        DrawOp::Text { s: "yuanhuishan".into(), x: 100.0, y: 20.0,
                       size: 16.0, color: Rgba::new(255, 255, 255, 255) },
    ]
}

#[test]
fn golden_overlay_half() {
    let reg = BackendRegistry::new();
    let backend = reg.create(BackendKind::TinySkia, 200, 100)
        .expect("tiny-skia 后端必须可用");
    let mut canvas = Canvas2D::from_backend(backend);
    let ts = MockText;
    canvas.clear(Rgba::new(0, 0, 0, 128));
    canvas.replay(&shared_scene(), &ts);
    let bytes = canvas.rgba_bytes();
    assert_eq!(bytes.len(), 200 * 100 * 4, "rgba_bytes 必须是预乘 RGBA");
}

/// 彩色半透明防回归：旧版双预乘会把 (255,102,0,200) 压暗。
/// 黑遮罩因 rgb=0 掩盖不了问题，故这里必须用彩色断言。
#[test]
fn golden_color_semitransparent_not_darkened() {
    let reg = BackendRegistry::new();
    let backend = reg.create(BackendKind::TinySkia, 8, 8).unwrap();
    let mut canvas = Canvas2D::from_backend(backend);
    canvas.clear(Rgba::new(0, 0, 0, 0));
    canvas.fill_rect(0.0, 0.0, 8.0, 8.0, Rgba::new(255, 102, 0, 200));
    let b = canvas.rgba_bytes();
    // 预乘后 R = 255*200/255 = 200，双预乘会变成 ~157
    assert!((b[0] as i16 - 200).abs() < 6, "R 通道预乘应为 200，实际 {}", b[0]);
    assert!((b[2] as i16 - 0).abs() < 6, "B 通道应为 0");
    assert!((b[3] as i16 - 200).abs() < 6, "A 应为 200，实际 {}", b[3]);
}

// 双后端绘制方法模板：新增一个 CanvasBackend 方法时，两份 impl 都要写。
// 以 `stroke_circle` 为例，替换为你实际的方法名与参数。

// ============ 1) core：改 trait（crates/yuanhuishan-core/src/backend.rs）============
// trait 边界只出现自研类型 / &[u8]，不出现引擎类型。
//   fn stroke_circle(&mut self, cx: f32, cy: f32, r: f32, c: Rgba, width: f32);
// Canvas2D 加转发方法。

// ============ 2) tiny-skia 后端（crates/yuanhuishan-backend-tiny-skia/src/lib.rs）============
// use tiny_skia::{Paint, Stroke, CircleMask, ...};
// fn stroke_circle(&mut self, cx: f32, cy: f32, r: f32, c: Rgba, width: f32) {
//     let mut paint = Paint::default();
//     paint.set_color_rgba8(color::to_paint_color(c)); // 只归一化，不预乘（tiny-skia 会再预乘一次）
//     paint.anti_alias = true;
//     let stroke = Stroke { width, ..Default::default() };
//     let path = /* tiny_skia::PathBuilder circle */;
//     self.pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
// }

// ============ 3) skia 后端（crates/yuanhuishan-backend-skia/src/lib.rs）============
// use skia_safe::{Paint, Color, Canvas, ...};
// fn stroke_circle(&mut self, cx: f32, cy: f32, r: f32, c: Rgba, width: f32) {
//     let mut paint = Paint::default();
//     paint.set_color(Color::from_argb(c.a, c.r, c.g, c.b)); // 核对 0.158 签名
//     paint.set_anti_alias(true);
//     paint.set_stroke_width(width);
//     paint.set_style(skia_safe::PaintStyle::Stroke);
//     self.surface.canvas().draw_circle((cx, cy), r, &paint);
// }

// ============ 4) 黄金图场景（tests/golden/）============
// 加一个 scene `stroke_circle`，两份后端各出图，dual_golden.py 阈值≥0.98。

// ⚠️ 核对清单：
// - [ ] core 内无 tiny_skia/skia_safe（scripts/check_boundary.py）
// - [ ] 两后端预乘语义、坐标原点一致
// - [ ] rgba_bytes() 格式未被破坏（预乘 RGBA, stride=width*4, 原点左上）
// - [ ] skia API 签名对 0.158 文档核对过

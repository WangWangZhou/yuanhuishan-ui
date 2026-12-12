//! Canvas2D：yuanhuishan-UI 的核心封装层。
//! 把 tiny-skia 的裸 API 抹平，业务层只跟 Canvas2D / Widget 打交道。
//! 关键设计：文字通过依赖注入（&dyn TextSystem），不硬编码 DirectWrite。

use crate::color::Rgba;
use crate::platform::TextSystem;
use tiny_skia::{FillRule, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform};

pub struct Canvas2D {
    pixmap: Pixmap,
}

impl Canvas2D {
    pub fn new(w: u32, h: u32) -> Option<Self> {
        Some(Self { pixmap: Pixmap::new(w, h)? })
    }

    /// 从抓屏 BGRA 缓冲直接包成 Pixmap（只换一次序，省拷贝）。
    pub fn from_bgra(buf: &[u8], w: u32, h: u32) -> Option<Self> {
        let mut pm = Pixmap::new(w, h)?;
        crate::color::bgra_buf_to_rgba(pm.data_mut(), buf);
        Some(Self { pixmap: pm })
    }

    pub fn clear(&mut self, c: Rgba) {
        self.pixmap.fill(c.to_skia_premul());
    }

    pub fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba) {
        let paint = Paint { color: c.to_skia_premul(), ..Default::default() };
        if let Some(r) = Rect::from_xywh(x, y, w, h) {
            self.pixmap.fill_rect(r, &paint, Transform::identity(), None);
        }
    }

    pub fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32,
                       c: Rgba, width: f32, dashed: bool) {
        let mut pb = PathBuilder::new();
        pb.push_rect(x, y, w, h);
        if let Some(path) = pb.finish() {
            let mut stroke = Stroke::default();
            stroke.width = width;
            if dashed {
                stroke.dash = Some(vec![6.0, 4.0]); // tiny-skia 支持虚线
            }
            let paint = Paint { color: c.to_skia_premul(), ..Default::default() };
            self.pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }

    /// 圆角矩形（工具栏按钮底）。
    pub fn fill_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32,
                             radius: f32, c: Rgba) {
        let mut pb = PathBuilder::new();
        pb.push_rounded_rect(x, y, w, h, radius, radius);
        if let Some(path) = pb.finish() {
            let paint = Paint { color: c.to_skia_premul(), ..Default::default() };
            self.pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
        }
    }

    /// 文字：依赖注入 TextSystem，本方法零平台依赖。
    pub fn draw_text(&mut self, ts: &dyn TextSystem, s: &str,
                     x: f32, y: f32, size: f32, color: Rgba) {
        ts.draw(self, s, x, y, size, color);
    }

    /// 模糊（tiny-skia 无内置，走 effect 盒式模糊近似；此处留桩）。
    pub fn blur_region(&mut self, _x: u32, _y: u32, _w: u32, _h: u32, _radius: u32) {
        // 见开发文档 §4：三次可分离盒式模糊 ≈ 高斯，只处理目标区域
    }

    /// 马赛克（块内取平均色铺满；此处留桩）。
    pub fn mosaic_region(&mut self, _x: u32, _y: u32, _w: u32, _h: u32, _block: u32) {
        // 见开发文档 §4
    }

    /// 上屏/测试用：暴露内部 Pixmap。
    pub fn pixmap_ref(&self) -> &Pixmap { &self.pixmap }
    pub fn pixmap_mut(&mut self) -> &mut Pixmap { &mut self.pixmap }
    pub fn rgba_bytes(&self) -> &[u8] { self.pixmap.data() }
    pub fn width(&self) -> u32 { self.pixmap.width() }
    pub fn height(&self) -> u32 { self.pixmap.height() }
}

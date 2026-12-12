//! 控件层：截图工具只需要这几种，不需要 Slint 那么完整。
//! Widget 只组合 Canvas2D 的绘制调用，自己不碰 tiny-skia 细节。

use crate::canvas::Canvas2D;
use crate::color::Rgba;
use crate::geom::Rect;
use crate::state_store::WidgetState;
use crate::text::TextSystem;

/// 稳定控件 ID：事件回调、HMR 状态回填都按它索引（开发文档 §10.3）。
pub type WidgetId = String;

pub trait Widget {
    fn paint(&self, c: &mut Canvas2D, ts: &dyn TextSystem);
    fn hit_test(&self, x: f32, y: f32) -> bool;

    /// 运行态快照（HMR 用）。无状态控件返回 `None`，默认实现即无状态。
    fn state_snapshot(&self) -> Option<WidgetState> {
        None
    }

    /// 用热替换前的状态回填。类型不匹配时忽略，保证新旧控件可安全过渡。
    fn restore_state(&mut self, _state: &WidgetState) {}
}

/// 全屏半透明遮罩。
pub struct Overlay {
    pub color: Rgba,
}
impl Widget for Overlay {
    fn paint(&self, c: &mut Canvas2D, _ts: &dyn TextSystem) {
        c.clear(self.color);
    }
    fn hit_test(&self, _x: f32, _y: f32) -> bool {
        false
    }
}

/// 选区框（拖拽中/完成）。
pub struct SelectionRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub border: Rgba,
    pub dashed: bool,
}
impl Widget for SelectionRect {
    fn paint(&self, c: &mut Canvas2D, _ts: &dyn TextSystem) {
        c.stroke_rect(
            self.x,
            self.y,
            self.w,
            self.h,
            self.border,
            2.0,
            self.dashed,
        );
    }
    fn hit_test(&self, x: f32, y: f32) -> bool {
        x >= self.x && x <= self.x + self.w && y >= self.y && y <= self.y + self.h
    }

    fn state_snapshot(&self) -> Option<WidgetState> {
        Some(WidgetState::Selection(Rect::new(
            self.x, self.y, self.w, self.h,
        )))
    }

    fn restore_state(&mut self, state: &WidgetState) {
        if let WidgetState::Selection(rect) = state {
            self.x = rect.x;
            self.y = rect.y;
            self.w = rect.w;
            self.h = rect.h;
        }
    }
}

/// 按钮的交互态。颜色由 `bg` 按比例缩放得到，保证单一色源。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonState {
    #[default]
    Normal,
    Hovered,
    Pressed,
}

impl ButtonState {
    /// 状态对应的 RGB 缩放系数（alpha 不变）。
    pub const fn scale(self) -> f32 {
        match self {
            Self::Normal => 1.0,
            Self::Hovered => 1.35,
            Self::Pressed => 0.72,
        }
    }
}

/// 工具栏按钮。
#[derive(Debug, Clone)]
pub struct Button {
    pub label: String,
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub bg: Rgba,
    pub fg: Rgba,
    pub radius: f32,
    pub state: ButtonState,
}

impl Button {
    /// 默认深色按钮（工具栏图标/文字用）。
    pub fn new(label: impl Into<String>, x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            label: label.into(),
            x,
            y,
            w,
            h,
            bg: Rgba::new(0x3c, 0x3c, 0x3c, 255),
            fg: Rgba::WHITE,
            radius: 6.0,
            state: ButtonState::Normal,
        }
    }
}

impl Widget for Button {
    fn paint(&self, c: &mut Canvas2D, ts: &dyn TextSystem) {
        let bg = self.bg.scaled(self.state.scale());
        c.fill_rounded_rect(self.x, self.y, self.w, self.h, self.radius, bg);
        let fs = 14.0;
        c.draw_text(
            ts,
            &self.label,
            self.x + 8.0,
            self.y + self.h / 2.0 - fs / 2.0,
            fs,
            self.fg,
        );
    }
    fn hit_test(&self, x: f32, y: f32) -> bool {
        x >= self.x && x <= self.x + self.w && y >= self.y && y <= self.y + self.h
    }

    fn state_snapshot(&self) -> Option<WidgetState> {
        Some(WidgetState::Button(self.state))
    }

    fn restore_state(&mut self, state: &WidgetState) {
        if let WidgetState::Button(button_state) = state {
            self.state = *button_state;
        }
    }
}

/// 工具栏中的一个具名按钮。
#[derive(Debug, Clone)]
pub struct ToolbarItem {
    pub id: WidgetId,
    pub button: Button,
}

/// 圆角工具栏：背景 + 一排按钮。
///
/// 按钮位置由 [`Toolbar::layout_row`] 统一排版；事件层按 [`Toolbar::hit_button`]
/// 做命中测试，按 id 派发回调（见 `crate::ui::Ui`）。
#[derive(Debug, Clone)]
pub struct Toolbar {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub radius: f32,
    pub bg: Rgba,
    pub items: Vec<ToolbarItem>,
}

impl Toolbar {
    pub fn new(x: f32, y: f32, w: f32, h: f32, radius: f32, bg: Rgba) -> Self {
        Self {
            x,
            y,
            w,
            h,
            radius,
            bg,
            items: Vec::new(),
        }
    }

    /// 追加一个按钮（位置在 `layout_row` 里统一计算）。
    pub fn with_button(
        mut self,
        id: impl Into<WidgetId>,
        label: impl Into<String>,
        width: f32,
    ) -> Self {
        let id = id.into();
        let button = Button::new(label, 0.0, 0.0, width, self.h);
        self.items.push(ToolbarItem { id, button });
        self
    }

    /// 水平排布：等高的按钮从左到右，带内边距与间距。
    pub fn layout_row(&mut self, padding: f32, gap: f32) {
        let inner_h = (self.h - 2.0 * padding).max(1.0);
        let y = self.y + padding;
        let mut x = self.x + padding;
        for item in &mut self.items {
            item.button.x = x;
            item.button.y = y;
            item.button.h = inner_h;
            x += item.button.w + gap;
        }
    }

    /// 命中哪个按钮（后加入的在上层，倒序命中）。
    pub fn hit_button(&self, x: f32, y: f32) -> Option<usize> {
        self.items
            .iter()
            .rposition(|item| item.button.hit_test(x, y))
    }

    pub fn button_id(&self, index: usize) -> Option<&str> {
        self.items.get(index).map(|item| item.id.as_str())
    }

    /// 设置整排按钮的悬停/按下态（事件层调用）。
    pub fn set_states(&mut self, hovered: Option<usize>, pressed: Option<usize>) {
        for (i, item) in self.items.iter_mut().enumerate() {
            item.button.state = if pressed == Some(i) {
                ButtonState::Pressed
            } else if hovered == Some(i) {
                ButtonState::Hovered
            } else {
                ButtonState::Normal
            };
        }
    }
}

impl Widget for Toolbar {
    fn paint(&self, c: &mut Canvas2D, ts: &dyn TextSystem) {
        c.fill_rounded_rect(self.x, self.y, self.w, self.h, self.radius, self.bg);
        for item in &self.items {
            item.button.paint(c, ts);
        }
    }

    fn hit_test(&self, x: f32, y: f32) -> bool {
        (x >= self.x && x <= self.x + self.w && y >= self.y && y <= self.y + self.h)
            || self.hit_button(x, y).is_some()
    }

    fn state_snapshot(&self) -> Option<WidgetState> {
        Some(WidgetState::Toolbar(
            self.items
                .iter()
                .map(|item| (item.id.clone(), item.button.state))
                .collect(),
        ))
    }

    fn restore_state(&mut self, state: &WidgetState) {
        let WidgetState::Toolbar(saved) = state else {
            return;
        };
        for item in &mut self.items {
            if let Some((_, button_state)) = saved.iter().find(|(id, _)| id == &item.id) {
                item.button.state = *button_state;
            }
        }
    }
}

/// 文字标注。
pub struct TextMark {
    pub content: String,
    pub x: f32,
    pub y: f32,
    pub color: Rgba,
}
impl Widget for TextMark {
    fn paint(&self, c: &mut Canvas2D, ts: &dyn TextSystem) {
        c.draw_text(ts, &self.content, self.x, self.y, 20.0, self.color);
    }
    fn hit_test(&self, _x: f32, _y: f32) -> bool {
        false
    }
}

// ---------------------------------------------------------------------------
// 标注图元（W5 / D23）：矩形框、圆形、箭头。全部只描边，不填充。
// ---------------------------------------------------------------------------

/// 标注默认色（截图工具红）。
pub const MARK_COLOR: Rgba = Rgba::new(0xff, 0x3b, 0x30, 255);
/// 标注默认线宽。
pub const MARK_WIDTH: f32 = 3.0;

/// 矩形标注框。
#[derive(Debug, Clone)]
pub struct RectMark {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
    pub color: Rgba,
    pub width: f32,
}

impl RectMark {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            x,
            y,
            w,
            h,
            color: MARK_COLOR,
            width: MARK_WIDTH,
        }
    }
}

impl Widget for RectMark {
    fn paint(&self, c: &mut Canvas2D, _ts: &dyn TextSystem) {
        c.stroke_rect(
            self.x, self.y, self.w, self.h, self.color, self.width, false,
        );
    }

    fn hit_test(&self, x: f32, y: f32) -> bool {
        let pad = self.width / 2.0;
        x >= self.x - pad
            && x <= self.x + self.w + pad
            && y >= self.y - pad
            && y <= self.y + self.h + pad
    }
}

/// 圆形标注（只描边）。
#[derive(Debug, Clone)]
pub struct CircleMark {
    pub cx: f32,
    pub cy: f32,
    pub radius: f32,
    pub color: Rgba,
    pub width: f32,
}

impl CircleMark {
    pub fn new(cx: f32, cy: f32, radius: f32) -> Self {
        Self {
            cx,
            cy,
            radius,
            color: MARK_COLOR,
            width: MARK_WIDTH,
        }
    }
}

impl Widget for CircleMark {
    fn paint(&self, c: &mut Canvas2D, _ts: &dyn TextSystem) {
        c.stroke_circle(self.cx, self.cy, self.radius, self.color, self.width);
    }

    fn hit_test(&self, x: f32, y: f32) -> bool {
        let dx = x - self.cx;
        let dy = y - self.cy;
        let r = self.radius + self.width / 2.0;
        dx * dx + dy * dy <= r * r
    }
}

/// 箭头标注：一条主干 + 两条箭头边。
#[derive(Debug, Clone)]
pub struct ArrowMark {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
    pub color: Rgba,
    pub width: f32,
    /// 箭头边长（像素）；`new` 默认 14。
    pub head: f32,
}

impl ArrowMark {
    pub fn new(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        Self {
            x1,
            y1,
            x2,
            y2,
            color: MARK_COLOR,
            width: MARK_WIDTH,
            head: 14.0,
        }
    }
}

impl Widget for ArrowMark {
    fn paint(&self, c: &mut Canvas2D, _ts: &dyn TextSystem) {
        c.stroke_line(self.x1, self.y1, self.x2, self.y2, self.color, self.width);

        let dx = self.x2 - self.x1;
        let dy = self.y2 - self.y1;
        let len = (dx * dx + dy * dy).sqrt();
        if len < 1.0 {
            return;
        }
        let angle = dy.atan2(dx);
        // 箭头两条边相对主干反向，左右各偏 24°。
        let spread = 0.42_f32;
        let head = self.head.max(self.width * 3.0);
        for sign in [-1.0_f32, 1.0] {
            let a = angle + std::f32::consts::PI + sign * spread;
            c.stroke_line(
                self.x2,
                self.y2,
                self.x2 + head * a.cos(),
                self.y2 + head * a.sin(),
                self.color,
                self.width,
            );
        }
    }

    fn hit_test(&self, x: f32, y: f32) -> bool {
        let head = self.head.max(self.width * 3.0);
        let min_x = self.x1.min(self.x2) - head;
        let max_x = self.x1.max(self.x2) + head;
        let min_y = self.y1.min(self.y2) - head;
        let max_y = self.y1.max(self.y2) + head;
        x >= min_x && x <= max_x && y >= min_y && y <= max_y
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::{CanvasBackend, Capability};
    use crate::text::NoopText;

    /// 无引擎测试替身：把绘制落到字节缓冲，证明控件 paint 真被调用且不 panic。
    struct MockBackend {
        w: u32,
        h: u32,
        data: Vec<u8>,
    }

    impl MockBackend {
        fn new(w: u32, h: u32) -> Self {
            Self {
                w,
                h,
                data: vec![0; (w * h * 4) as usize],
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    impl CanvasBackend for MockBackend {
        fn new(w: u32, h: u32) -> Option<Self> {
            Some(Self::new(w, h))
        }
        fn from_bgra(_buf: &[u8], _w: u32, _h: u32) -> Option<Self> {
            None
        }
        fn width(&self) -> u32 {
            self.w
        }
        fn height(&self) -> u32 {
            self.h
        }

        fn clear(&mut self, c: Rgba) {
            let [r, g, b, a] = c.premultiply_u8();
            let (px, _) = self.data.as_chunks_mut::<4>();
            for p in px {
                *p = [r, g, b, a];
            }
        }

        fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba) {
            let x0 = x.max(0.0) as u32;
            let y0 = y.max(0.0) as u32;
            let x1 = ((x + w).max(0.0) as u32).min(self.w);
            let y1 = ((y + h).max(0.0) as u32).min(self.h);
            let [r, g, b, a] = c.premultiply_u8();
            for py in y0..y1 {
                for px in x0..x1 {
                    let off = ((py * self.w + px) * 4) as usize;
                    self.data[off..off + 4].copy_from_slice(&[r, g, b, a]);
                }
            }
        }

        fn stroke_rect(
            &mut self,
            x: f32,
            y: f32,
            w: f32,
            h: f32,
            c: Rgba,
            width: f32,
            _dashed: bool,
        ) {
            let t = width.max(1.0);
            self.fill_rect(x, y, w, t, c);
            self.fill_rect(x, y + h - t, w, t, c);
            self.fill_rect(x, y, t, h, c);
            self.fill_rect(x + w - t, y, t, h, c);
        }

        fn stroke_line(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, c: Rgba, width: f32) {
            // 测试替身只画包围盒；真实后端画抗锯齿线。
            let t = width.max(1.0);
            let x = x1.min(x2);
            let y = y1.min(y2);
            let w = (x2 - x1).abs().max(t);
            let h = (y2 - y1).abs().max(t);
            self.fill_rect(x, y, w, h, c);
        }

        fn stroke_circle(&mut self, cx: f32, cy: f32, radius: f32, c: Rgba, width: f32) {
            let t = width.max(1.0);
            self.fill_rect(cx - radius, cy - radius, radius * 2.0, t, c);
            self.fill_rect(cx - radius, cy + radius - t, radius * 2.0, t, c);
            self.fill_rect(cx - radius, cy - radius, t, radius * 2.0, c);
            self.fill_rect(cx + radius - t, cy - radius, t, radius * 2.0, c);
        }

        fn fill_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, _radius: f32, c: Rgba) {
            self.fill_rect(x, y, w, h, c);
        }

        fn draw_text(
            &mut self,
            _ts: &dyn TextSystem,
            _s: &str,
            _x: f32,
            _y: f32,
            _size: f32,
            _color: Rgba,
        ) {
        }

        fn blur_region(&mut self, _x: u32, _y: u32, _w: u32, _h: u32, _radius: u32) {}
        fn mosaic_region(&mut self, _x: u32, _y: u32, _w: u32, _h: u32, _block: u32) {}

        fn rgba_bytes(&self) -> &[u8] {
            &self.data
        }
        fn supports(&self, _cap: Capability) -> bool {
            false
        }
    }

    fn canvas(w: u32, h: u32) -> Canvas2D {
        Canvas2D::from_backend(Box::new(MockBackend::new(w, h)))
    }

    fn toolbar() -> Toolbar {
        let mut t = Toolbar::new(
            10.0,
            10.0,
            260.0,
            44.0,
            10.0,
            Rgba::new(0x2a, 0x2a, 0x2a, 255),
        );
        t = t
            .with_button("rect", "矩形", 60.0)
            .with_button("arrow", "箭头", 60.0)
            .with_button("text", "文字", 60.0);
        t.layout_row(6.0, 6.0);
        t
    }

    #[test]
    fn overlay_paints_and_never_hits() {
        let mut c = canvas(8, 8);
        Overlay {
            color: Rgba::new(0, 0, 0, 128),
        }
        .paint(&mut c, &NoopText);
        let b = c.rgba_bytes();
        assert_eq!(&b[..4], &[0, 0, 0, 128], "Overlay 必须整屏填色");
        assert!(!Overlay { color: Rgba::BLACK }.hit_test(1.0, 1.0));
    }

    #[test]
    fn selection_rect_hit_test_inside_and_outside() {
        let w = SelectionRect {
            x: 10.0,
            y: 20.0,
            w: 40.0,
            h: 30.0,
            border: Rgba::WHITE,
            dashed: false,
        };
        assert!(w.hit_test(10.0, 20.0), "左上角命中");
        assert!(w.hit_test(50.0, 50.0), "右下角命中");
        assert!(!w.hit_test(9.9, 30.0));
        assert!(!w.hit_test(30.0, 50.1));
    }

    #[test]
    fn selection_rect_paints_solid_and_dashed() {
        for dashed in [false, true] {
            let mut c = canvas(80, 60);
            let w = SelectionRect {
                x: 10.0,
                y: 10.0,
                w: 50.0,
                h: 30.0,
                border: Rgba::new(0x33, 0x99, 0xff, 255),
                dashed,
            };
            w.paint(&mut c, &NoopText);
            let b = c.rgba_bytes();
            assert_eq!(b.len(), 80 * 60 * 4);
            let (px, _) = b.as_chunks::<4>();
            assert!(px.iter().any(|p| p[3] > 0), "边框必须画出来");
        }
    }

    #[test]
    fn button_paints_bg_and_hit_tests() {
        let mut c = canvas(100, 40);
        let b = Button::new("保存", 10.0, 10.0, 80.0, 20.0);
        b.paint(&mut c, &NoopText);
        let alpha = c.rgba_bytes()[((15 * 100) + 15) * 4 + 3];
        assert_eq!(alpha, 255, "按钮背景必须画出来");
        assert!(b.hit_test(50.0, 20.0));
        assert!(!b.hit_test(5.0, 20.0));
    }

    #[test]
    fn button_states_change_color() {
        let base = Rgba::new(100, 100, 100, 255);
        let mut c = canvas(40, 20);
        let mut b = Button::new("x", 0.0, 0.0, 40.0, 20.0);
        b.bg = base;

        b.state = ButtonState::Normal;
        b.paint(&mut c, &NoopText);
        let normal = c.rgba_bytes()[0];

        let mut c = canvas(40, 20);
        b.state = ButtonState::Hovered;
        b.paint(&mut c, &NoopText);
        let hover = c.rgba_bytes()[0];

        let mut c = canvas(40, 20);
        b.state = ButtonState::Pressed;
        b.paint(&mut c, &NoopText);
        let pressed = c.rgba_bytes()[0];

        assert!(hover > normal, "悬停态应更亮：{normal} → {hover}");
        assert!(pressed < normal, "按下态应更暗：{normal} → {pressed}");
    }

    #[test]
    fn toolbar_layout_row_places_buttons() {
        let t = toolbar();
        assert_eq!(t.items.len(), 3);
        // padding = 6, gap = 6, 宽 60
        assert_eq!(t.items[0].button.x, 16.0);
        assert_eq!(t.items[1].button.x, 82.0);
        assert_eq!(t.items[2].button.x, 148.0);
        assert_eq!(t.items[0].button.y, 16.0);
        assert_eq!(t.items[0].button.h, 32.0);
    }

    #[test]
    fn toolbar_hit_button_and_paint() {
        let t = toolbar();
        assert_eq!(t.hit_button(20.0, 20.0), Some(0));
        assert_eq!(t.hit_button(90.0, 20.0), Some(1));
        assert_eq!(t.hit_button(250.0, 20.0), None, "按钮右侧空白不应命中");
        assert!(Widget::hit_test(&t, 12.0, 12.0), "工具栏背景也应命中");

        let mut c = canvas(300, 60);
        t.paint(&mut c, &NoopText);
        assert_eq!(c.rgba_bytes().len(), 300 * 60 * 4);
    }

    #[test]
    fn text_mark_paint_does_not_panic_with_noop_text() {
        let mut c = canvas(32, 32);
        TextMark {
            content: "中文".into(),
            x: 4.0,
            y: 4.0,
            color: Rgba::WHITE,
        }
        .paint(&mut c, &NoopText);
        assert_eq!(c.rgba_bytes().len(), 32 * 32 * 4);
    }

    fn alpha_at(c: &Canvas2D, x: u32, y: u32) -> u8 {
        let w = c.width() as usize;
        c.rgba_bytes()[((y as usize * w + x as usize) * 4) + 3]
    }

    #[test]
    fn rect_mark_paints_border_and_hit_tests() {
        let mut c = canvas(80, 60);
        let m = RectMark::new(10.0, 10.0, 50.0, 30.0);
        m.paint(&mut c, &NoopText);
        assert!(alpha_at(&c, 10, 10) > 0, "左边框必须画出来");
        assert!(alpha_at(&c, 40, 10) > 0, "上边框必须画出来");
        assert_eq!(alpha_at(&c, 40, 25), 0, "矩形内部不应填充");
        assert!(m.hit_test(10.0, 10.0));
        assert!(m.hit_test(60.0, 40.0));
        assert!(!m.hit_test(0.0, 0.0));
    }

    #[test]
    fn circle_mark_paints_and_hits_inside_radius() {
        let mut c = canvas(80, 60);
        let m = CircleMark::new(40.0, 30.0, 20.0);
        m.paint(&mut c, &NoopText);
        assert!(alpha_at(&c, 40, 10) > 0, "圆上边缘必须画出来");
        assert_eq!(alpha_at(&c, 40, 30), 0, "圆心不应填充");
        assert!(m.hit_test(40.0, 30.0));
        assert!(m.hit_test(59.0, 30.0));
        assert!(!m.hit_test(70.0, 30.0));
    }

    #[test]
    fn arrow_mark_paints_head_and_hit_tests() {
        let mut c = canvas(200, 100);
        let m = ArrowMark::new(20.0, 50.0, 160.0, 50.0);
        m.paint(&mut c, &NoopText);
        assert!(alpha_at(&c, 90, 50) > 0, "主干必须画出来");
        assert!(alpha_at(&c, 150, 45) > 0, "箭头边应覆盖尖端左侧");
        assert!(m.hit_test(160.0, 50.0));
        assert!(m.hit_test(170.0, 55.0), "箭头头部区域应命中");
        assert!(!m.hit_test(0.0, 0.0));

        // 零长度箭头只画主干，不 panic。
        let z = ArrowMark::new(10.0, 10.0, 10.0, 10.0);
        z.paint(&mut c, &NoopText);
    }
}

//! 纯几何：点、矩形、脏矩形合并。零平台/引擎依赖，可在任意环境单测。
//!
//! 坐标约定与 `CanvasBackend` 一致：原点左上，x 向右，y 向下，单位为像素（f32）。

/// 二维点。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// 轴对齐矩形（左上角 + 宽高）。
///
/// `from_points` 会把任意拖拽方向（右下、左上、右上、左下）归一化成非负宽高。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// 由两个对角点构造；宽高恒为非负。
    pub fn from_points(a: Point, b: Point) -> Self {
        Self {
            x: a.x.min(b.x),
            y: a.y.min(b.y),
            w: (a.x - b.x).abs(),
            h: (a.y - b.y).abs(),
        }
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn is_empty(&self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x <= self.right() && y >= self.y && y <= self.bottom()
    }

    /// 相交区域；不相交返回 `None`。边贴边视为空交集。
    pub fn intersection(&self, other: &Rect) -> Option<Rect> {
        let x = self.x.max(other.x);
        let y = self.y.max(other.y);
        let right = self.right().min(other.right());
        let bottom = self.bottom().min(other.bottom());
        if right > x && bottom > y {
            Some(Rect::new(x, y, right - x, bottom - y))
        } else {
            None
        }
    }

    /// 最小外接矩形。
    pub fn union(&self, other: &Rect) -> Rect {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        let right = self.right().max(other.right());
        let bottom = self.bottom().max(other.bottom());
        Rect::new(x, y, right - x, bottom - y)
    }

    /// 相交或边/角相接（脏矩形合并时贴边也应合并，避免缝隙重绘）。
    pub fn intersects_or_touches(&self, other: &Rect) -> bool {
        self.x <= other.right()
            && other.x <= self.right()
            && self.y <= other.bottom()
            && other.y <= self.bottom()
    }
}

/// 合并一组脏矩形：相交或贴边的矩形反复合并，直到不动点。
///
/// 用途：W4/W5 增量重绘时避免逐像素扫描。空矩形直接丢弃。
/// 复杂度 O(n²)，重绘区域数量通常个位数，够用；真成瓶颈再换扫描线。
pub fn merge_dirty(rects: &[Rect]) -> Vec<Rect> {
    let mut out: Vec<Rect> = rects.iter().copied().filter(|r| !r.is_empty()).collect();
    loop {
        let mut merged_any = false;
        let mut i = 0;
        while i < out.len() {
            let mut j = i + 1;
            while j < out.len() {
                if out[i].intersects_or_touches(&out[j]) {
                    out[i] = out[i].union(&out[j]);
                    out.remove(j);
                    merged_any = true;
                } else {
                    j += 1;
                }
            }
            i += 1;
        }
        if !merged_any {
            return out;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_points_normalizes_all_drag_directions() {
        let a = Point::new(10.0, 20.0);
        for b in [
            Point::new(110.0, 80.0),  // 右下
            Point::new(10.0, 80.0),   // 下
            Point::new(110.0, 20.0),  // 右
            Point::new(-30.0, -40.0), // 左上
        ] {
            let r = Rect::from_points(a, b);
            assert_eq!(r, Rect::from_points(b, a), "两对角点必须等价");
            assert!(r.w >= 0.0 && r.h >= 0.0, "归一化后宽高非负");
        }
        assert_eq!(
            Rect::from_points(Point::new(110.0, 80.0), Point::new(10.0, 20.0)),
            Rect::new(10.0, 20.0, 100.0, 60.0)
        );
    }

    #[test]
    fn contains_edges_inclusive() {
        let r = Rect::new(10.0, 10.0, 20.0, 10.0);
        assert!(r.contains(10.0, 10.0), "左上角属于矩形");
        assert!(r.contains(30.0, 20.0), "右下角属于矩形");
        assert!(!r.contains(30.1, 20.0));
        assert!(!r.contains(9.9, 15.0));
    }

    #[test]
    fn intersection_and_union() {
        let a = Rect::new(0.0, 0.0, 10.0, 10.0);
        let b = Rect::new(5.0, 5.0, 10.0, 10.0);
        assert_eq!(a.intersection(&b), Some(Rect::new(5.0, 5.0, 5.0, 5.0)));
        assert_eq!(a.union(&b), Rect::new(0.0, 0.0, 15.0, 15.0));
        let c = Rect::new(20.0, 20.0, 5.0, 5.0);
        assert_eq!(a.intersection(&c), None);
        assert!(!a.intersects_or_touches(&c));
    }

    #[test]
    fn touching_rects_merge() {
        let a = Rect::new(0.0, 0.0, 10.0, 10.0);
        let b = Rect::new(10.0, 0.0, 10.0, 10.0); // 右边贴边
        assert_eq!(merge_dirty(&[a, b]), vec![Rect::new(0.0, 0.0, 20.0, 10.0)]);
    }

    #[test]
    fn merge_dirty_chain_to_fixed_point() {
        // A 与 B 相交，B 与 C 相交，A 与 C 不相交：最终应合并成一个。
        let a = Rect::new(0.0, 0.0, 10.0, 10.0);
        let b = Rect::new(5.0, 5.0, 10.0, 10.0);
        let c = Rect::new(14.0, 14.0, 6.0, 6.0);
        let merged = merge_dirty(&[a, b, c]);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0], Rect::new(0.0, 0.0, 20.0, 20.0));
    }

    #[test]
    fn merge_dirty_keeps_disjoint_and_drops_empty() {
        let a = Rect::new(0.0, 0.0, 5.0, 5.0);
        let b = Rect::new(100.0, 100.0, 5.0, 5.0);
        let empty = Rect::new(50.0, 50.0, 0.0, 5.0);
        let merged = merge_dirty(&[a, empty, b]);
        assert_eq!(merged.len(), 2);
        assert!(merged.contains(&a));
        assert!(merged.contains(&b));
    }
}

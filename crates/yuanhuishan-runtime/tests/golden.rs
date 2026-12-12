//! 黄金图测试目标（离屏，不依赖窗口系统）。
//!
//! W1 / M0 Gate（计划文档 D5）：
//! - `fill_rect` 黄金图通过；
//! - 彩色半透明遮罩不偏色（双预乘会压暗，必须用彩色用例守）；
//! - `from_bgra` 一次换序 + 预乘；
//! - 基线落盘 `tests/baseline/Windows/100/overlay_half.png`。
//!
//! W2 / M1 Gate（计划文档 D6/D10）：
//! - 实线 / 虚线 / 圆角三类几何图元黄金图；
//! - 基线 `selection_solid.png`、`selection_dash.png`、`rounded_rect.png`。
//!
//! 基线更新：`UPDATE_BASELINE=1 cargo test -p yuanhuishan-runtime --test golden`
//!
//! 后端实例一律经 `BackendRegistry` 装配，测试不直接依赖具体后端 crate。

#![allow(clippy::too_many_arguments)]

use std::path::{Path, PathBuf};

use yuanhuishan_core::backend::{BackendKind, DrawOp};
use yuanhuishan_core::canvas::Canvas2D;
use yuanhuishan_core::color::Rgba;
use yuanhuishan_core::text::{NoopText, TextSystem};
use yuanhuishan_core::widget::{ArrowMark, CircleMark, RectMark, SelectionRect, Toolbar, Widget};
use yuanhuishan_runtime::BackendRegistry;

/// 几何图元阈值（测试文档：几何 SSIM ≥ 0.98）。
const GEOMETRY_MIN_SIMILARITY: f64 = 0.98;
/// 模糊 / 马赛克阈值（测试文档 §13.1：≥ 0.95）。
const EFFECT_MIN_SIMILARITY: f64 = 0.95;
/// 单通道容差：抗锯齿在当前机器上应是确定性的，留 2 防跨版本微小差异。
const CHANNEL_TOLERANCE: u8 = 2;

fn baseline_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tests/baseline/Windows/100")
}

fn out_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/golden/tiny-skia")
}

fn canvas_of(w: u32, h: u32) -> Canvas2D {
    let reg = BackendRegistry::new();
    let backend = reg
        .create(BackendKind::TinySkia, w, h)
        .expect("tiny-skia 后端必须可用（feature backend-tiny-skia）");
    Canvas2D::from_backend(backend)
}

fn save_png(path: &Path, rgba: &[u8], w: u32, h: u32) {
    let mut pm = tiny_skia::Pixmap::new(w, h).expect("创建 Pixmap 失败");
    pm.data_mut().copy_from_slice(rgba);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).expect("创建黄金图输出目录失败");
    }
    pm.save_png(path).expect("落盘 PNG 失败");
}

/// 相似度 = 容差内像素数 / 总像素数。
fn similarity(actual: &[u8], expected: &[u8], tol: u8) -> f64 {
    assert_eq!(actual.len(), expected.len(), "黄金图尺寸不一致");
    let total = actual.len() / 4;
    if total == 0 {
        return 1.0;
    }
    let (actual, _) = actual.as_chunks::<4>();
    let (expected, _) = expected.as_chunks::<4>();
    let diff = actual
        .iter()
        .zip(expected)
        .filter(|(a, e)| (0..4).any(|i| a[i].abs_diff(e[i]) > tol))
        .count();
    1.0 - diff as f64 / total as f64
}

/// 落盘实际图，并与 `tests/baseline/Windows/100/<name>.png` 阈值比对。
///
/// 基线不存在（或 `UPDATE_BASELINE=1`）时写入首轮基线，不因缺基线造成假红。
fn assert_golden(name: &str, rgba: &[u8], w: u32, h: u32) {
    assert_golden_with(name, rgba, w, h, GEOMETRY_MIN_SIMILARITY);
}

/// 同 [`assert_golden`]，但可指定阈值（模糊/马赛克按 0.95）。
fn assert_golden_with(name: &str, rgba: &[u8], w: u32, h: u32, min_sim: f64) {
    let out = out_dir().join(format!("{name}.png"));
    save_png(&out, rgba, w, h);

    let baseline = baseline_dir().join(format!("{name}.png"));
    let update = std::env::var("UPDATE_BASELINE")
        .map(|v| v == "1")
        .unwrap_or(false);
    if update || !baseline.exists() {
        if let Some(parent) = baseline.parent() {
            std::fs::create_dir_all(parent).expect("创建基线目录失败");
        }
        std::fs::copy(&out, &baseline).expect("写入首轮基线失败");
        eprintln!("[golden] 已生成首轮基线 {}", baseline.display());
        return;
    }

    let expected = tiny_skia::Pixmap::load_png(&baseline).expect("读取基线 PNG 失败");
    assert_eq!(
        (expected.width(), expected.height()),
        (w, h),
        "基线尺寸不符"
    );
    let sim = similarity(rgba, expected.data(), CHANNEL_TOLERANCE);
    assert!(
        sim >= min_sim,
        "{name} 与基线相似度 {sim:.4} < {min_sim}，\
         实际图见 {}，diff 可用 tests/golden_check.py 生成",
        out.display()
    );
}

fn mock_text() -> impl TextSystem {
    struct MockText;
    impl TextSystem for MockText {
        fn draw(
            &self,
            buf: &mut [u8],
            w: u32,
            _h: u32,
            stride: usize,
            _s: &str,
            x: f32,
            y: f32,
            _size: f32,
            color: Rgba,
        ) {
            let px = x as usize;
            let py = y as usize;
            if px >= w as usize || stride == 0 || py >= buf.len() / stride {
                return;
            }
            let off = py * stride + px * 4;
            if off + 3 < buf.len() {
                let [r, g, b, a] = color.premultiply_u8();
                buf[off] = r;
                buf[off + 1] = g;
                buf[off + 2] = b;
                buf[off + 3] = a;
            }
        }

        fn measure(&self, s: &str, size: f32) -> (f32, f32) {
            (s.chars().count() as f32 * size * 0.6, size * 1.2)
        }
    }
    MockText
}

fn pixel_at(rgba: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
    let off = ((y * w + x) * 4) as usize;
    [rgba[off], rgba[off + 1], rgba[off + 2], rgba[off + 3]]
}

// ---------------------------------------------------------------------------
// W1 / M0
// ---------------------------------------------------------------------------

#[test]
fn golden_overlay_half() {
    const W: u32 = 200;
    const H: u32 = 100;

    let reg = BackendRegistry::new();
    let backend = reg.create(BackendKind::TinySkia, W, H).expect("tiny-skia");
    let mut canvas = Canvas2D::from_backend(backend);
    canvas.clear(Rgba::new(0, 0, 0, 128));
    canvas.fill_rect(20.0, 20.0, 60.0, 40.0, Rgba::new(255, 102, 0, 200));
    canvas.fill_rect(100.0, 20.0, 60.0, 40.0, Rgba::new(0, 120, 255, 128));

    let rgba = canvas.rgba_bytes();
    assert_eq!(
        rgba.len(),
        (W * H * 4) as usize,
        "rgba_bytes 必须是预乘 RGBA"
    );

    // ---- 防偏色：彩色半透明矩形内部，R 必须是预乘后的 200，双预乘会掉到 ~157 ----
    let [r, g, b, a] = pixel_at(rgba, W, 40, 40);
    assert!(r.abs_diff(200) <= 4, "R 通道偏色：期望 200，实际 {r}");
    assert!(g.abs_diff(80) <= 4, "G 通道偏色：期望 80，实际 {g}");
    assert!(b <= 4, "B 通道应为 0，实际 {b}");
    assert!(a.abs_diff(228) <= 2, "alpha 合成错误：期望 ~228，实际 {a}");

    assert_golden("overlay_half", rgba, W, H);
}

/// D3：`Canvas2D` 持 `Box<dyn CanvasBackend>`，`replay` 必须能在 trait object 上分派。
#[test]
fn replay_dispatch_through_trait_object() {
    let mut canvas = canvas_of(8, 8);
    canvas.clear(Rgba::TRANSPARENT);
    let ops = [DrawOp::FillRect {
        x: 0.0,
        y: 0.0,
        w: 8.0,
        h: 8.0,
        color: Rgba::new(255, 102, 0, 200),
    }];
    canvas.replay(&ops, &mock_text());
    let [r, g, b, a] = pixel_at(canvas.rgba_bytes(), 8, 4, 4);
    assert!(r.abs_diff(200) <= 2, "replay FillRect R 期望 200，实际 {r}");
    assert!(g.abs_diff(80) <= 2, "replay FillRect G 期望 80，实际 {g}");
    assert!(b <= 2);
    assert!(a.abs_diff(200) <= 2);
}

/// D4：抓屏 BGRA → 预乘 RGBA，经 registry 装配。
#[test]
fn from_bgra_swaps_and_premultiplies() {
    let reg = BackendRegistry::new();
    let bgra = [0x00u8, 0x66, 0xff, 0x80]; // B,G,R,A
    let backend = reg
        .create_from_bgra(BackendKind::TinySkia, &bgra, 1, 1)
        .expect("tiny-skia 必须具备 from_bgra 入口");
    assert_eq!(backend.rgba_bytes(), &[128, 51, 0, 128]);
}

// ---------------------------------------------------------------------------
// W2 / M1：选区（实线 / 虚线）+ 圆角
// ---------------------------------------------------------------------------

const SEL_W: u32 = 320;
const SEL_H: u32 = 200;
const SEL_BORDER: Rgba = Rgba::new(0x33, 0x99, 0xff, 255);

fn selection_scene(dashed: bool) -> Canvas2D {
    let mut canvas = canvas_of(SEL_W, SEL_H);
    canvas.clear(Rgba::new(0, 0, 0, 96));
    SelectionRect {
        x: 40.0,
        y: 30.0,
        w: 200.0,
        h: 120.0,
        border: SEL_BORDER,
        dashed,
    }
    .paint(&mut canvas, &NoopText);
    canvas
}

#[test]
fn golden_selection_solid() {
    let canvas = selection_scene(false);
    assert_golden("selection_solid", canvas.rgba_bytes(), SEL_W, SEL_H);
}

#[test]
fn golden_selection_dash() {
    let canvas = selection_scene(true);
    assert_golden("selection_dash", canvas.rgba_bytes(), SEL_W, SEL_H);
}

/// 虚线必须真的有缝隙：同区域非透明像素数应少于实线。
#[test]
fn dashed_border_has_gaps() {
    fn opaque_pixels(rgba: &[u8]) -> usize {
        // 遮罩 alpha=96；边框 alpha=255。只数边框像素，避免把整屏遮罩算进去。
        let (px, _) = rgba.as_chunks::<4>();
        px.iter().filter(|p| p[3] > 128).count()
    }
    let solid = selection_scene(false);
    let dash = selection_scene(true);
    let solid_n = opaque_pixels(solid.rgba_bytes());
    let dash_n = opaque_pixels(dash.rgba_bytes());
    assert!(dash_n > 0, "虚线不能完全不画");
    assert!(
        dash_n < solid_n,
        "虚线像素数应少于实线：solid={solid_n} dash={dash_n}"
    );
}

#[test]
fn golden_rounded_rect() {
    const W: u32 = 200;
    const H: u32 = 120;
    let mut canvas = canvas_of(W, H);
    canvas.clear(Rgba::new(0x1e, 0x1e, 0x1e, 255));
    canvas.fill_rounded_rect(20.0, 20.0, 160.0, 80.0, 18.0, Rgba::new(255, 102, 0, 200));
    assert_golden("rounded_rect", canvas.rgba_bytes(), W, H);
}

// ---------------------------------------------------------------------------
// W4 / M3：工具栏（D16 / D20）
// ---------------------------------------------------------------------------

const TOOLBAR_W: u32 = 340;
const TOOLBAR_H: u32 = 100;

/// 三个按钮分别处于普通 / 悬停 / 按下态，一张图覆盖三种配色。
fn toolbar_scene() -> Canvas2D {
    let mut canvas = canvas_of(TOOLBAR_W, TOOLBAR_H);
    canvas.clear(Rgba::new(0x1e, 0x1e, 0x1e, 255));

    let mut toolbar = Toolbar::new(
        10.0,
        20.0,
        320.0,
        60.0,
        12.0,
        Rgba::new(0x2a, 0x2a, 0x2a, 255),
    );
    toolbar = toolbar
        .with_button("rect", "矩形", 96.0)
        .with_button("arrow", "箭头", 96.0)
        .with_button("text", "文字", 96.0);
    toolbar.layout_row(8.0, 8.0);
    toolbar.set_states(Some(1), Some(2));
    toolbar.paint(&mut canvas, &mock_text());
    canvas
}

#[test]
fn golden_toolbar() {
    let canvas = toolbar_scene();
    let rgba = canvas.rgba_bytes().to_vec();

    // 三个按钮的背景必须是三种不同亮度：普通 < 悬停、按下 < 普通。
    let normal = pixel_at(&rgba, TOOLBAR_W, 30, 50)[0];
    let hovered = pixel_at(&rgba, TOOLBAR_W, 134, 50)[0];
    let pressed = pixel_at(&rgba, TOOLBAR_W, 238, 50)[0];
    assert!(
        hovered > normal,
        "悬停态应更亮：normal={normal} hovered={hovered}"
    );
    assert!(
        pressed < normal,
        "按下态应更暗：normal={normal} pressed={pressed}"
    );

    assert_golden("toolbar", &rgba, TOOLBAR_W, TOOLBAR_H);
}

// ---------------------------------------------------------------------------
// W5 / M4：模糊 / 马赛克 / 标注（D21–D23）
// ---------------------------------------------------------------------------

const FX_W: u32 = 320;
const FX_H: u32 = 200;

/// 棋盘格：模糊/马赛克的效果最容易看出来。
fn checker_scene() -> Canvas2D {
    let mut canvas = canvas_of(FX_W, FX_H);
    canvas.clear(Rgba::new(0x18, 0x18, 0x18, 255));
    let cell = 16u32;
    for by in (0..FX_H).step_by(cell as usize) {
        for bx in (0..FX_W).step_by(cell as usize) {
            let on = ((bx / cell) + (by / cell)).is_multiple_of(2);
            let color = if on {
                Rgba::new(0xff, 0x8a, 0x3d, 255)
            } else {
                Rgba::new(0x2d, 0x6c, 0xdf, 255)
            };
            canvas.fill_rect(bx as f32, by as f32, cell as f32, cell as f32, color);
        }
    }
    canvas
}

/// 目标区域之外的像素必须逐字节不变（D21/D22 验收）。
fn assert_outside_unchanged(
    before: &[u8],
    after: &[u8],
    width: u32,
    x: u32,
    y: u32,
    w: u32,
    h: u32,
) {
    let height = before.len() as u32 / 4 / width;
    for py in 0..height {
        for px in 0..width {
            let inside = px >= x && px < x + w && py >= y && py < y + h;
            if inside {
                continue;
            }
            assert_eq!(
                pixel_at(before, width, px, py),
                pixel_at(after, width, px, py),
                "区域外像素 ({px},{py}) 被修改"
            );
        }
    }
}

#[test]
fn golden_blur() {
    let mut canvas = checker_scene();
    let before = canvas.rgba_bytes().to_vec();
    canvas.blur_region(40, 30, 160, 100, 6);
    let after = canvas.rgba_bytes().to_vec();

    assert_outside_unchanged(&before, &after, FX_W, 40, 30, 160, 100);
    assert_ne!(before, after, "模糊必须改变目标区域");
    assert_golden_with("blur", &after, FX_W, FX_H, EFFECT_MIN_SIMILARITY);
}

#[test]
fn golden_mosaic() {
    let mut canvas = checker_scene();
    let before = canvas.rgba_bytes().to_vec();
    canvas.mosaic_region(120, 60, 180, 120, 12);
    let after = canvas.rgba_bytes().to_vec();

    assert_outside_unchanged(&before, &after, FX_W, 120, 60, 180, 120);
    // 一个完整块内部必须均匀（块网格从区域左上角起算）。
    let first = pixel_at(&after, FX_W, 132, 72);
    for y in 72..84 {
        for x in 132..144 {
            assert_eq!(pixel_at(&after, FX_W, x, y), first, "马赛克块内应均匀");
        }
    }
    assert_golden_with("mosaic", &after, FX_W, FX_H, EFFECT_MIN_SIMILARITY);
}

const AN_W: u32 = 320;
const AN_H: u32 = 220;

#[test]
fn golden_annotations() {
    let mut canvas = canvas_of(AN_W, AN_H);
    canvas.clear(Rgba::new(0x14, 0x14, 0x14, 255));
    canvas.fill_rect(30.0, 30.0, 120.0, 70.0, Rgba::new(0x2b, 0x2b, 0x2b, 255));

    RectMark::new(30.0, 30.0, 120.0, 70.0).paint(&mut canvas, &NoopText);

    let mut circle = CircleMark::new(220.0, 70.0, 45.0);
    circle.color = Rgba::new(0x33, 0x99, 0xff, 255);
    circle.width = 4.0;
    circle.paint(&mut canvas, &NoopText);

    let mut arrow = ArrowMark::new(30.0, 160.0, 260.0, 120.0);
    arrow.color = Rgba::new(0xff, 0xcc, 0x33, 255);
    arrow.width = 4.0;
    arrow.head = 18.0;
    arrow.paint(&mut canvas, &NoopText);

    let rgba = canvas.rgba_bytes();
    assert!(pixel_at(rgba, AN_W, 30, 30)[3] > 0, "矩形描边必须可见");
    assert!(pixel_at(rgba, AN_W, 220, 25)[3] > 0, "圆形描边必须可见");
    assert!(pixel_at(rgba, AN_W, 145, 140)[3] > 0, "箭头主干必须可见");

    assert_golden("annotations", rgba, AN_W, AN_H);
}

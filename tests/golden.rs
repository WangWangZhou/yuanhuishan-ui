//! 黄金图快照测试脚手架（离屏渲染 + 阈值比对）。
//! 用法：
//!   - 首次/更新基线：UPDATE_BASELINE=1 cargo test --test golden
//!   - 日常校验：     cargo test --test golden
//! 依赖（dev）：twenty-twenty（SSIM 断言）、raster-diff（失败可视化，可选）。
//! 基线目录：tests/baseline/{os}/{dpi}/{场景}.png

use std::path::Path;
use yuanhuishan_ui::canvas::Canvas2D;
use yuanhuishan_ui::color::Rgba;
#[cfg(feature = "mock")]
use yuanhuishan_ui::text_win::MockText;

fn baseline_dir() -> String {
    let os = std::env::consts::OS;                 // windows / macos / linux
    let dpi = std::env::var("DPI").unwrap_or_else(|_| "100".into());
    format!("tests/baseline/{os}/{dpi}")
}

/// 核心比对逻辑：阈值比，不追求逐字节相等。
/// 这里用“非空白像素占比 + 尺寸一致”做最小可跑断言；
/// 接 twenty-twenty 后替换为 assert_image(SSIM>=0.95)。
fn assert_golden(actual: &Canvas2D, name: &str, ssim_min: f32) {
    let dir = baseline_dir();
    std::fs::create_dir_all(&dir).ok();
    let path = format!("{dir}/{name}.png");

    if std::env::var("UPDATE_BASELINE").is_ok() {
        actual.pixmap_ref().save_png(&path).expect("save baseline");
        println!("[baseline updated] {path}");
        return;
    }

    // 真实比对（骨架用占位断言，落地接 twenty-twenty）：
    assert!(Path::new(&path).exists(), "baseline missing: {path}（跑 UPDATE_BASELINE=1 生成）");
    let expected = tiny_skia::Pixmap::load_png(&path).expect("load baseline");
    assert_eq!(expected.width(), actual.width());
    assert_eq!(expected.height(), actual.height());

    // 占位：真实项目用 twenty-twenty::assert_image(&path, actual.pixmap_ref(), ssim_min)
    let _ = ssim_min;
    let diff = count_diff_pixels(actual.pixmap_ref(), &expected, 2);
    let total = (actual.width() * actual.height()) as f32;
    assert!(diff as f32 / total < 0.01, "diff ratio too high: {}/{}", diff, total);
}

fn count_diff_pixels(a: &tiny_skia::Pixmap, b: &tiny_skia::Pixmap, tol: u8) -> u32 {
    let (da, db) = (a.data(), b.data());
    let mut n = 0;
    for (x, y) in da.iter().zip(db.iter()) {
        if x.abs_diff(*y) > tol { n += 1; }
    }
    n
}

#[test]
fn golden_overlay_half_transparent() {
    let mut c = Canvas2D::new(200, 200).unwrap();
    c.fill_rect(0.0, 0.0, 200.0, 200.0, Rgba::new(0, 0, 0, 128));
    assert_golden(&c, "overlay_half", 0.95);
}

#[test]
fn golden_selection_rect_dashed() {
    let mut c = Canvas2D::new(200, 200).unwrap();
    c.clear(Rgba::new(255, 255, 255, 255));
    c.stroke_rect(10.0, 10.0, 100.0, 60.0, Rgba::new(0x33, 0x99, 0xff, 255), 2.0, true);
    assert_golden(&c, "selection_dashed", 0.95);
}

#[test]
fn golden_rounded_toolbar() {
    let mut c = Canvas2D::new(200, 80).unwrap();
    c.clear(Rgba::new(255, 255, 255, 255));
    c.fill_rounded_rect(8.0, 16.0, 60.0, 48.0, 8.0, Rgba::new(0x2d, 0x2d, 0x30, 255));
    assert_golden(&c, "toolbar_rounded", 0.95);
}

#[cfg(feature = "mock")]
#[test]
fn golden_text_non_blank() {
    let mut c = Canvas2D::new(300, 80).unwrap();
    c.clear(Rgba::new(255, 255, 255, 255));
    let ts = MockText;
    c.draw_text(&ts, "你好，世界 🌍", 10.0, 20.0, 24.0, Rgba::new(0, 0, 0, 255));
    // 命门断言：文字真画出来了（非空白像素足够多）
    let non_blank = c.rgba_bytes().chunks(4).filter(|px| px[3] > 0).count();
    assert!(non_blank > 100, "text not rendered, got {} px", non_blank);
    assert_golden(&c, "text_cn", 0.90);
}

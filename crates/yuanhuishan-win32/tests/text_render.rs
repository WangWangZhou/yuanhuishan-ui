//! W3 / M2 命门：DirectWrite 文字必须真的出字（英文 / 中文 / emoji）。
//!
//! 断言策略（测试文档 §4）：
//! 1. 非空白像素数 > 阈值（防空白，证明字体回退真画出了东西）；
//! 2. DPI 100/125/150 黄金图（SSIM ≥ 0.90）。

#![cfg(windows)]

use std::path::{Path, PathBuf};

use yuanhuishan_core::backend::BackendKind;
use yuanhuishan_core::canvas::Canvas2D;
use yuanhuishan_core::color::Rgba;
use yuanhuishan_core::text::TextSystem;
use yuanhuishan_runtime::BackendRegistry;
use yuanhuishan_win32::text_win::DirectWriteText;

const W: u32 = 420;
const H: u32 = 140;
const BG: Rgba = Rgba::new(24, 24, 24, 255);
const MIXED: &str = "Hello 中文 🙂";

fn render(dpi: f32, text: &str, size: f32) -> Vec<u8> {
    let reg = BackendRegistry::new();
    let backend = reg
        .create(BackendKind::TinySkia, W, H)
        .expect("tiny-skia 后端必须可用（feature backend-tiny-skia）");
    let mut canvas = Canvas2D::from_backend(backend);
    canvas.clear(BG);
    let ts = DirectWriteText::new(dpi).expect("DirectWrite 初始化失败（IDWriteFactory）");
    canvas.draw_text(&ts, text, 16.0, 16.0, size, Rgba::WHITE);
    canvas.rgba_bytes().to_vec()
}

/// 与背景不同的像素数。
fn non_background_pixels(rgba: &[u8]) -> usize {
    let bg = [BG.r, BG.g, BG.b, BG.a];
    let (px, _) = rgba.as_chunks::<4>();
    px.iter().filter(|p| **p != bg).count()
}

#[test]
fn directwrite_factory_available() {
    assert!(
        DirectWriteText::new(1.0).is_some(),
        "必须能拿到 IDWriteFactory + GDI interop"
    );
}

#[test]
fn measure_returns_positive_size() {
    let ts = DirectWriteText::new(1.0).expect("DirectWrite");
    let (w, h) = ts.measure("Hello", 28.0);
    assert!(
        w > 10.0 && h > 10.0,
        "measure 应返回正的文本尺寸，实际 {w}x{h}"
    );
}

#[test]
fn measure_scales_with_dpi() {
    let at_100 = DirectWriteText::new(1.0)
        .expect("DirectWrite")
        .measure("Hello", 28.0)
        .0;
    let at_200 = DirectWriteText::new(2.0)
        .expect("DirectWrite")
        .measure("Hello", 28.0)
        .0;
    assert!(
        at_200 > at_100 * 1.8,
        "2x DPI 的文本宽度应接近 2x：{at_100} → {at_200}"
    );
}

#[test]
fn english_renders() {
    let n = non_background_pixels(&render(1.0, "Hello, yuanhuishan", 28.0));
    assert!(n > 200, "英文未出字或过淡：非背景像素 {n}");
}

#[test]
fn chinese_renders_with_fallback() {
    let n = non_background_pixels(&render(1.0, "中文测试文字", 28.0));
    assert!(n > 200, "中文未出字（字体回退失效？）：非背景像素 {n}");
}

#[test]
fn emoji_renders_with_fallback() {
    let n = non_background_pixels(&render(1.0, "🙂😀🚀", 28.0));
    assert!(n > 20, "emoji 未出字（字体回退失效？）：非背景像素 {n}");
}

// ---------------------------------------------------------------------------
// D15：DPI 100 / 125 / 150 三张文字黄金图
// ---------------------------------------------------------------------------

fn baseline_dir(dpi: u32) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tests/baseline/Windows")
        .join(dpi.to_string())
}

fn out_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/golden/text")
}

fn similarity(actual: &[u8], expected: &[u8], tol: u8) -> f64 {
    assert_eq!(actual.len(), expected.len(), "黄金图尺寸不一致");
    let (a, _) = actual.as_chunks::<4>();
    let (e, _) = expected.as_chunks::<4>();
    let diff = a
        .iter()
        .zip(e)
        .filter(|(x, y)| (0..4).any(|i| x[i].abs_diff(y[i]) > tol))
        .count();
    1.0 - diff as f64 / a.len().max(1) as f64
}

fn assert_text_golden(dpi: u32, dpi_scale: f32) {
    let rgba = render(dpi_scale, MIXED, 26.0);
    let name = "text_mixed";
    let out = out_dir().join(format!("dpi{dpi}.png"));
    {
        let mut pm = tiny_skia::Pixmap::new(W, H).expect("Pixmap");
        pm.data_mut().copy_from_slice(&rgba);
        if let Some(parent) = out.parent() {
            std::fs::create_dir_all(parent).expect("创建输出目录");
        }
        pm.save_png(&out).expect("落盘 PNG");
    }

    let baseline = baseline_dir(dpi).join(format!("{name}.png"));
    let update = std::env::var("UPDATE_BASELINE")
        .map(|v| v == "1")
        .unwrap_or(false);
    if update || !baseline.exists() {
        if let Some(parent) = baseline.parent() {
            std::fs::create_dir_all(parent).expect("创建基线目录");
        }
        std::fs::copy(&out, &baseline).expect("写入首轮基线");
        eprintln!("[golden] 已生成文字基线 {}", baseline.display());
        return;
    }

    let expected = tiny_skia::Pixmap::load_png(&baseline).expect("读取文字基线失败");
    assert_eq!(
        (expected.width(), expected.height()),
        (W, H),
        "基线尺寸不符"
    );
    let sim = similarity(&rgba, expected.data(), 2);
    assert!(
        sim >= 0.90,
        "DPI {dpi}% 文字黄金图相似度 {sim:.4} < 0.90，实际图 {}",
        out.display()
    );
}

#[test]
fn golden_text_dpi100() {
    assert_text_golden(100, 1.0);
}

#[test]
fn golden_text_dpi125() {
    assert_text_golden(125, 1.25);
}

#[test]
fn golden_text_dpi150() {
    assert_text_golden(150, 1.5);
}

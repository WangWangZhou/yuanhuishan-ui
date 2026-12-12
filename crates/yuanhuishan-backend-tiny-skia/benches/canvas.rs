//! D24 性能基线：`fill_rect_1080p` / `from_bgra` / `blur_region`。
//!
//! 运行：
//!   cargo bench -p yuanhuishan-backend-tiny-skia --bench canvas
//!
//! 结果由 criterion 落在 `target/criterion/`；本机基线数字记录在
//! `docs/性能基线.md`，PR 与 main 对比时慢超 5% 视为回归（D25 闸门）。

use std::hint::black_box;

use criterion::{criterion_group, criterion_main, Criterion};

use yuanhuishan_backend_tiny_skia::TinySkiaBackend;
use yuanhuishan_core::backend::CanvasBackend;
use yuanhuishan_core::canvas::Canvas2D;
use yuanhuishan_core::color::Rgba;

const W: u32 = 1920;
const H: u32 = 1080;
const BG: Rgba = Rgba::new(0x18, 0x18, 0x18, 255);
const ACCENT: Rgba = Rgba::new(0xff, 0x8a, 0x3d, 255);

fn canvas() -> Canvas2D {
    let backend = TinySkiaBackend::new(W, H).expect("tiny-skia 后端必须可用");
    let mut canvas = Canvas2D::from_backend(Box::new(backend));
    canvas.clear(BG);
    canvas.fill_rect(0.0, 0.0, W as f32 / 2.0, H as f32 / 2.0, ACCENT);
    canvas
}

fn bench_fill_rect(c: &mut Criterion) {
    let mut canvas = canvas();
    c.bench_function("fill_rect_1080p", |b| {
        b.iter(|| {
            canvas.fill_rect(
                black_box(100.0),
                black_box(100.0),
                black_box(1720.0),
                black_box(880.0),
                black_box(ACCENT),
            );
        });
    });
}

fn bench_from_bgra(c: &mut Criterion) {
    // 1080p BGRA 屏幕缓冲，B 通道填 0x40，其余为 0。
    let bgra = vec![0x40u8; (W * H * 4) as usize];
    c.bench_function("from_bgra", |b| {
        b.iter(|| {
            let backend = TinySkiaBackend::from_bgra(black_box(&bgra), W, H);
            black_box(backend.is_some());
        });
    });
}

fn bench_blur_region(c: &mut Criterion) {
    let mut canvas = canvas();
    c.bench_function("blur_region", |b| {
        b.iter(|| {
            canvas.blur_region(
                black_box(100),
                black_box(100),
                black_box(800),
                black_box(600),
                black_box(12),
            );
        });
    });
}

criterion_group!(benches, bench_fill_rect, bench_from_bgra, bench_blur_region);
criterion_main!(benches);

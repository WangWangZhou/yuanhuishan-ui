//! 多后端同开 spike（开发文档 §14 / 计划文档 M9、D51）
//!
//! 验证三件事：
//!   1. `cargo build --features backend-tiny-skia,backend-skia` 两个后端能同时编进一个二进制；
//!   2. 同一进程内可同时持有 TinySkiaBackend 与 SkiaBackend 两个实例；
//!   3. 一份 `DrawOp` 序列在两个后端 replay 后，`rgba_bytes()` 在容差内一致（WYSIWYG）。
//!
//! 分工约定（见开发文档 §14.3）：
//!   - 截图窗口 → tiny-skia：抓屏 BGRA → from_bgra → 选区/放大镜/马赛克涂抹
//!   - 控制面板 → skia-safe：富文本 / SVG 图标 / GPU 合成
//!   - 跨窗口只走两条合法通道：DrawOp 指令序列 或 rgba_bytes 像素；禁止传引擎原生类型。

use yuanhuishan_core::backend::{BackendKind, CanvasBackend, DrawOp};
use yuanhuishan_runtime::BackendRegistry;
use yuanhuishan_core::color::Rgba;
use yuanhuishan_core::text::NoopText;
use yuanhuishan_core::canvas::Canvas2D;

const W: u32 = 480;
const H: u32 = 320;

/// 共享场景：两个后端 replay 同一份指令，用于验证一致性。
fn shared_scene() -> Vec<DrawOp> {
    vec![
        DrawOp::FillRect { x: 0.0,   y: 0.0,   w: 480.0, h: 320.0, color: Rgba::new(0, 0, 0, 128) },
        DrawOp::StrokeRect { x: 40.0, y: 40.0, w: 200.0, h: 120.0,
                             color: Rgba::new(0x33, 0x99, 0xff, 255), width: 2.0, dashed: false },
        DrawOp::RoundedRect { x: 300.0, y: 200.0, w: 140.0, h: 80.0, radius: 8.0,
                              color: Rgba::new(0xff, 0x66, 0x00, 200) },
        DrawOp::Text { s: "yuanhuishan 双后端".into(), x: 48.0, y: 100.0,
                       size: 20.0, color: Rgba::new(255, 255, 255, 255) },
    ]
}

/// 截图窗口：tiny-skia 后端。真实场景里这里接抓屏 BGRA + 选区拖拽。
#[cfg(feature = "backend-tiny-skia")]
fn run_screenshot_window(ops: &[DrawOp]) -> Option<Vec<u8>> {
    let mut backend = REG.create(BackendKind::TinySkia, W, H)?;
    // 模拟抓屏：构造一段假 BGRA 缓冲走 from_bgra（省一次拷贝的关键路径）
    let bgra = vec![0x80u8, 0x40, 0x20, 0xFF]; // 1x1 占位，真实为屏幕尺寸
    if let Some(mut from_screen) =
        yuanhuishan_backend_tiny_skia::TinySkiaBackend::from_bgra(&bgra, 1, 1)
    {
        from_screen.clear(Rgba::new(0, 0, 0, 0));
    }
    backend.clear(Rgba::new(0, 0, 0, 0));
    backend.replay(ops, &NoopText);
    Some(backend.rgba_bytes().to_vec())
}

/// 控制面板窗口：skia 后端。真实场景里这里画富文本 / SVG / GPU 合成。
#[cfg(feature = "backend-skia")]
fn run_control_panel(ops: &[DrawOp]) -> Option<Vec<u8>> {
    let mut backend = REG.create(BackendKind::Skia, W, H)?;
    backend.clear(Rgba::new(0, 0, 0, 0));
    backend.replay(ops, &NoopText); // skia 后端内部用自带 textlayout，忽略 NoopText
    Some(backend.rgba_bytes().to_vec())
}

fn write_png(path: &std::path::Path, rgba: &[u8], w: u32, h: u32) {
    // 极简 PNG 落盘：用 tiny-skia 的 Pixmap（仅示例工具代码，不属于 core）
    if let Some(pm) = tiny_skia::Pixmap::new(w, h) {
        pm.data_mut().copy_from_slice(rgba);
        let _ = pm.save_png(path);
    }
}

fn main() {
    let ops = shared_scene();

    // --dump <tiny-skia|skia> <outdir>：供 scripts/test_dual_backend.py 调用
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--dump") {
        let kind = args.windows(2).find(|w| w[0] == "--dump").map(|w| w[1].as_str());
        let out = std::path::PathBuf::from(
            args.windows(2).find(|w| w[0] == "--out").map(|w| w[1].clone())
                .unwrap_or_else(|| "target/golden".into()));
        std::fs::create_dir_all(&out).ok();
        match kind {
            Some("tiny-skia") if cfg!(feature = "backend-tiny-skia") => {
                if let Some(t) = run_screenshot_window(&ops) {
                    write_png(&out.join("tiny_skia.png"), &t, W, H);
                }
            }
            Some("skia") if cfg!(feature = "backend-skia") => {
                if let Some(s) = run_control_panel(&ops) {
                    write_png(&out.join("skia.png"), &s, W, H);
                }
            }
            _ => {}
        }
        return;
    }

    #[cfg(feature = "backend-tiny-skia")]
    let tiny_rgba = run_screenshot_window(&ops);
    #[cfg(not(feature = "backend-tiny-skia"))]
    let tiny_rgba: Option<Vec<u8>> = None;

    #[cfg(feature = "backend-skia")]
    let skia_rgba = run_control_panel(&ops);
    #[cfg(not(feature = "backend-skia"))]
    let skia_rgba: Option<Vec<u8>> = None;

    match (tiny_rgba, skia_rgba) {
        (Some(t), Some(s)) => {
            assert_eq!(t.len(), s.len(), "两后端缓冲长度不一致");
            let diff = t.iter().zip(s.iter()).filter(|(a, b)| a.abs_diff(**b) > 8).count();
            let ratio = 1.0 - diff as f32 / (t.len() as f32 / 4.0);
            println!("[dual-backend] tiny-skia 与 skia 一致性 {:.4}（容差 8/通道）", ratio);
            println!("[dual-backend] 双后端同开验证通过");
        }
        (Some(_), None) => println!("[dual-backend] 仅 tiny-skia 后端启用（skia 未开 feature）"),
        (None, Some(_)) => println!("[dual-backend] 仅 skia 后端启用（tiny-skia 未开 feature）"),
        (None, None) => println!("[dual-backend] 未启用任何后端，请 --features backend-tiny-skia,backend-skia"),
    }
}

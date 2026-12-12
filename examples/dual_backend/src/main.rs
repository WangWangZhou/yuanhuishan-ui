//! M9 / D46–D51：一进程同开 tiny-skia 与 skia-safe 两个后端。
//!
//! 三种运行方式：
//! - `cargo run -p example-dual-backend --features backend-tiny-skia,backend-skia`
//!   默认在 Windows 打开两个窗口（截图窗口 tiny-skia / 控制面板窗口 skia）；
//!   其它平台或 `--no-gui` 只做离屏一致性报告。
//! - `--dump <tiny-skia|skia> <outdir>`：把全部场景写到 `<outdir>/<scene>.png`，
//!   供 `scripts/test_dual_backend.py` 双跑对比。
//! - `--scene <name>`：只渲染一个场景（调试/单场景双跑）。
//!
//! 跨后端只走两条合法通道：`DrawOp` 指令序列或 `rgba_bytes()` 像素；
//! 本示例不向任何后端传引擎原生类型。

use std::path::{Path, PathBuf};

use yuanhuishan_core::backend::BackendKind;
use yuanhuishan_core::canvas::Canvas2D;
use yuanhuishan_core::color::Rgba;
use yuanhuishan_core::text::{NoopText, TextSystem};
use yuanhuishan_runtime::BackendRegistry;

const W: u32 = 480;
const H: u32 = 320;

const SCENES: &[(&str, f32)] = &[
    ("overlay", 0.98),
    ("selection_rect", 0.98),
    ("toolbar", 0.98),
    ("text_cn", 0.90),
    ("blur", 0.95),
    ("mosaic", 0.95),
];

fn text_system() -> Option<Box<dyn TextSystem>> {
    #[cfg(windows)]
    {
        yuanhuishan_win32::text_win::DirectWriteText::new(1.0)
            .map(|t| Box::new(t) as Box<dyn TextSystem>)
    }
    #[cfg(not(windows))]
    {
        None
    }
}

fn make_canvas(kind: BackendKind) -> Option<Canvas2D> {
    let reg = BackendRegistry::new();
    let backend = reg.create(kind, W, H)?;
    Some(Canvas2D::from_backend(backend))
}

fn checker(c: &mut Canvas2D) {
    c.clear(Rgba::new(0x18, 0x18, 0x18, 255));
    let cell = 16u32;
    for by in (0..H).step_by(cell as usize) {
        for bx in (0..W).step_by(cell as usize) {
            let on = ((bx / cell) + (by / cell)).is_multiple_of(2);
            let color = if on {
                Rgba::new(0xff, 0x8a, 0x3d, 255)
            } else {
                Rgba::new(0x2d, 0x6c, 0xdf, 255)
            };
            c.fill_rect(bx as f32, by as f32, cell as f32, cell as f32, color);
        }
    }
}

/// 同一份场景在两个后端各画一遍；只使用 Canvas2D 的跨后端 API。
fn draw_scene(c: &mut Canvas2D, scene: &str, ts: &dyn TextSystem) {
    match scene {
        "overlay" => {
            c.clear(Rgba::new(0x10, 0x14, 0x18, 255));
            c.fill_rect(40.0, 40.0, 180.0, 120.0, Rgba::new(0xff, 0x66, 0x00, 200));
            c.fill_rect(260.0, 90.0, 160.0, 120.0, Rgba::new(0x00, 0x78, 0xff, 128));
        }
        "selection_rect" => {
            c.clear(Rgba::new(0x00, 0x00, 0x00, 96));
            c.stroke_rect(
                60.0,
                50.0,
                260.0,
                180.0,
                Rgba::new(0x33, 0x99, 0xff, 255),
                3.0,
                false,
            );
            c.stroke_rect(
                360.0,
                50.0,
                80.0,
                80.0,
                Rgba::new(0xff, 0xcc, 0x33, 255),
                2.0,
                true,
            );
        }
        "toolbar" => {
            c.clear(Rgba::new(0x1e, 0x1e, 0x1e, 255));
            c.fill_rounded_rect(
                20.0,
                24.0,
                440.0,
                64.0,
                14.0,
                Rgba::new(0x2a, 0x2a, 0x2a, 255),
            );
            c.fill_rounded_rect(
                30.0,
                34.0,
                96.0,
                44.0,
                8.0,
                Rgba::new(0x3c, 0x3c, 0x3c, 255),
            );
            c.fill_rounded_rect(
                134.0,
                34.0,
                96.0,
                44.0,
                8.0,
                Rgba::new(0x62, 0x62, 0x62, 255),
            );
            c.fill_rounded_rect(
                238.0,
                34.0,
                96.0,
                44.0,
                8.0,
                Rgba::new(0x2b, 0x2b, 0x2b, 255),
            );
            c.stroke_rect(
                30.0,
                130.0,
                420.0,
                140.0,
                Rgba::new(0x33, 0x99, 0xff, 255),
                2.0,
                false,
            );
        }
        "text_cn" => {
            c.clear(Rgba::new(0x14, 0x14, 0x14, 255));
            c.draw_text(ts, "元晖山 双后端", 28.0, 40.0, 28.0, Rgba::WHITE);
            c.draw_text(
                ts,
                "HMR / DirectWrite / Skia",
                28.0,
                100.0,
                20.0,
                Rgba::new(0x99, 0xcc, 0xff, 255),
            );
            c.stroke_rect(
                24.0,
                30.0,
                420.0,
                120.0,
                Rgba::new(0x33, 0x99, 0xff, 255),
                2.0,
                false,
            );
        }
        "blur" => {
            checker(c);
            c.blur_region(90, 60, 220, 130, 6);
        }
        "mosaic" => {
            checker(c);
            c.mosaic_region(90, 60, 220, 130, 10);
        }
        other => panic!("未知场景 {other}"),
    }
}

fn render_scene(kind: BackendKind, scene: &str, ts: Option<&dyn TextSystem>) -> Option<Vec<u8>> {
    if scene == "text_cn" && ts.is_none() {
        return None;
    }
    let mut canvas = make_canvas(kind)?;
    let noop = NoopText;
    draw_scene(&mut canvas, scene, ts.unwrap_or(&noop));
    Some(canvas.rgba_bytes().to_vec())
}

fn save_png(path: &Path, rgba: &[u8], w: u32, h: u32) {
    let mut pm = tiny_skia::Pixmap::new(w, h).expect("创建 Pixmap 失败");
    pm.data_mut().copy_from_slice(rgba);
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).ok();
    }
    pm.save_png(path).expect("保存 PNG 失败");
}

fn backend_kind(name: &str) -> Option<BackendKind> {
    match name {
        "tiny-skia" | "tiny_skia" => Some(BackendKind::TinySkia),
        "skia" => Some(BackendKind::Skia),
        _ => None,
    }
}

/// 每像素容差 8 的相似度（与 `scripts/test_dual_backend.py` 同一口径）。
fn similarity(a: &[u8], b: &[u8]) -> f32 {
    if a.len() != b.len() || a.is_empty() {
        return 0.0;
    }
    let diff = a.iter().zip(b).filter(|(x, y)| x.abs_diff(**y) > 8).count();
    1.0 - diff as f32 / a.len() as f32
}

fn dump(backend: &str, out: &Path, scene: Option<&str>) {
    let Some(kind) = backend_kind(backend) else {
        eprintln!("未知后端 {backend:?}");
        std::process::exit(2);
    };
    let ts = text_system();
    let scenes: Vec<&str> = match scene {
        Some(name) => vec![name],
        None => SCENES.iter().map(|(name, _)| *name).collect(),
    };
    for name in scenes {
        match render_scene(kind, name, ts.as_deref()) {
            Some(rgba) => save_png(&out.join(format!("{name}.png")), &rgba, W, H),
            None => eprintln!("[skip] {backend}/{name}: 当前平台无文字系统"),
        }
    }
}

fn report() {
    let ts = text_system();
    let mut failures = Vec::new();
    for (scene, threshold) in SCENES {
        let (Some(tiny), Some(skia)) = (
            render_scene(BackendKind::TinySkia, scene, ts.as_deref()),
            render_scene(BackendKind::Skia, scene, ts.as_deref()),
        ) else {
            println!("[skip] {scene}: 当前平台缺文字系统");
            continue;
        };
        let ratio = similarity(&tiny, &skia);
        let ok = ratio >= *threshold;
        println!(
            "[{}] {scene}: similarity={ratio:.4} threshold={threshold}",
            if ok { "pass" } else { "FAIL" }
        );
        if !ok {
            failures.push(*scene);
        }
    }
    if failures.is_empty() {
        println!("[dual-backend] 全部场景通过");
    } else {
        eprintln!("[dual-backend] 失败场景：{failures:?}");
        std::process::exit(1);
    }
}

#[cfg(windows)]
fn run_windows() -> ! {
    use std::time::Duration;
    use yuanhuishan_core::platform::PlatformWindow;
    use yuanhuishan_win32::Win32Window;

    let ts = text_system();
    let demo = |kind: BackendKind| {
        let mut c = make_canvas(kind).expect("后端创建失败");
        draw_scene(&mut c, "toolbar", ts.as_deref().unwrap_or(&NoopText));
        c.rgba_bytes().to_vec()
    };
    let tiny = demo(BackendKind::TinySkia);
    let skia = demo(BackendKind::Skia);

    let Some(mut tiny_window) = Win32Window::new("yuanhuishan — tiny-skia（截图）", W, H)
    else {
        eprintln!("创建 tiny-skia 窗口失败");
        std::process::exit(1);
    };
    let Some(mut skia_window) = Win32Window::new("yuanhuishan — skia-safe（控制面板）", W, H)
    else {
        eprintln!("创建 skia 窗口失败");
        std::process::exit(1);
    };
    while tiny_window.pump() && skia_window.pump() {
        let _ = tiny_window.present(&tiny, W, H);
        let _ = skia_window.present(&skia, W, H);
        std::thread::sleep(Duration::from_millis(16));
    }
    drop(tiny_window);
    drop(skia_window);
    std::process::exit(0);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Some(pos) = args.iter().position(|a| a == "--dump") {
        let backend = args.get(pos + 1).cloned().unwrap_or_default();
        let out = if let Some(o) = args.iter().position(|a| a == "--out") {
            args.get(o + 1).cloned()
        } else {
            args.get(pos + 2).cloned()
        }
        .unwrap_or_else(|| "target/golden".into());
        let scene = args
            .iter()
            .position(|a| a == "--scene")
            .and_then(|i| args.get(i + 1))
            .map(String::as_str);
        dump(&backend, &PathBuf::from(out), scene);
        return;
    }

    if args.iter().any(|a| a == "--no-gui") {
        report();
        return;
    }

    #[cfg(windows)]
    run_windows();
    #[cfg(not(windows))]
    report();
}

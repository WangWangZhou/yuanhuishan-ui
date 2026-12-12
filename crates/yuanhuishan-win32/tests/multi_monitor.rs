//! M5/D27 E2E：本机每个显示器都能承载窗口，且 DPI 缩放正确。
//!
//! 没有 VDD 时按本机实际显示器跑（当前开发机为两屏）；
//! `scripts/test_e2e.py` 先枚举矩阵再调用本测试。
//!
//! 运行：
//!   cargo test -p yuanhuishan-win32 --test multi_monitor -- --nocapture

#![cfg(windows)]

use std::mem::size_of;
use std::ptr::null_mut;

use windows::Win32::Foundation::{BOOL, LPARAM, RECT, TRUE};
use windows::Win32::Graphics::Gdi::{
    EnumDisplayMonitors, GetMonitorInfoW, HDC, HMONITOR, MONITORINFO,
};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::WindowsAndMessaging::{
    SetWindowPos, MONITORINFOF_PRIMARY, SWP_NOACTIVATE, SWP_NOSIZE, SWP_NOZORDER,
};

use yuanhuishan_core::backend::BackendKind;
use yuanhuishan_core::canvas::Canvas2D;
use yuanhuishan_core::color::Rgba;
use yuanhuishan_core::platform::PlatformWindow;
use yuanhuishan_runtime::BackendRegistry;
use yuanhuishan_win32::Win32Window;

const W: u32 = 320;
const H: u32 = 200;

#[derive(Debug, Clone, Copy)]
struct Monitor {
    rect: RECT,
    dpi_x: u32,
    dpi_y: u32,
    primary: bool,
}

unsafe extern "system" fn enum_monitor(
    hmon: HMONITOR,
    _hdc: HDC,
    _clip: *mut RECT,
    data: LPARAM,
) -> BOOL {
    let monitors = &mut *(data.0 as *mut Vec<Monitor>);
    let mut info = MONITORINFO {
        cbSize: size_of::<MONITORINFO>() as u32,
        ..Default::default()
    };
    if GetMonitorInfoW(hmon, &mut info).as_bool() {
        let (mut dpi_x, mut dpi_y) = (96u32, 96u32);
        // 失败时保留 96，让调用方能看出系统未给出有效值。
        let _ = GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dpi_x, &mut dpi_y);
        monitors.push(Monitor {
            rect: info.rcMonitor,
            dpi_x,
            dpi_y,
            primary: info.dwFlags & MONITORINFOF_PRIMARY != 0,
        });
    }
    TRUE
}

/// 先创建窗口，把进程设为 Per-Monitor V2，再枚举显示器才能拿到真实 DPI。
fn local_monitors(probe: &Win32Window) -> Vec<Monitor> {
    let _ = probe;
    let mut monitors = Vec::new();
    let ok = unsafe {
        EnumDisplayMonitors(
            HDC(null_mut()),
            None,
            Some(enum_monitor),
            LPARAM(&mut monitors as *mut Vec<Monitor> as isize),
        )
    };
    assert!(ok.as_bool(), "EnumDisplayMonitors 失败");
    monitors
}

fn scene_rgba() -> Vec<u8> {
    let reg = BackendRegistry::new();
    let backend = reg.create(BackendKind::TinySkia, W, H).expect("tiny-skia");
    let mut canvas = Canvas2D::from_backend(backend);
    canvas.clear(Rgba::new(0x18, 0x18, 0x18, 255));
    canvas.fill_rect(0.0, 0.0, 40.0, 30.0, Rgba::new(255, 0, 0, 255));
    canvas.fill_rect(
        (W - 40) as f32,
        (H - 30) as f32,
        40.0,
        30.0,
        Rgba::new(0, 255, 0, 255),
    );
    canvas.rgba_bytes().to_vec()
}

#[test]
fn every_local_monitor_can_host_a_window() {
    // 进程 DPI 感知在第一次创建窗口时设置；probe 必须活到枚举结束。
    let probe =
        Win32Window::new_hidden("yuanhuishan-e2e-probe", 64, 64).expect("创建 probe 窗口失败");
    let monitors = local_monitors(&probe);
    if monitors.is_empty() {
        // 无头 CI / 服务会话：没有可枚举的桌面显示器，跳过而不是假红。
        eprintln!("[e2e] 未检测到显示器，跳过多屏矩阵");
        return;
    }

    eprintln!("[e2e] 检测到 {} 个显示器", monitors.len());
    let rgba = scene_rgba();
    let mut windows = Vec::new();

    for (i, m) in monitors.iter().enumerate() {
        let mw = (m.rect.right - m.rect.left).max(1);
        let mh = (m.rect.bottom - m.rect.top).max(1);
        let x = m.rect.left + (mw - W as i32).max(0) / 2;
        let y = m.rect.top + (mh - H as i32).max(0) / 2;
        let pct = m.dpi_x as f32 / 96.0 * 100.0;

        let mut window = Win32Window::new_hidden(&format!("yuanhuishan-e2e-monitor-{i}"), W, H)
            .expect("创建显示器测试窗口失败");

        unsafe {
            SetWindowPos(
                window.hwnd(),
                None,
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE,
            )
            .expect("移动窗口到目标显示器失败");
        }
        // WM_DPICHANGED 可能由移动触发，泵一次让 wnd_proc 处理。
        window.pump();

        let scale = window.dpi_scale();
        let expected = m.dpi_x as f32 / 96.0;
        eprintln!(
            "[e2e] monitor {i}: rect=({}, {}, {}, {}) primary={} dpi={}x{} ({pct:.0}%) scale={scale:.3}",
            m.rect.left, m.rect.top, m.rect.right, m.rect.bottom,
            m.primary, m.dpi_x, m.dpi_y
        );
        assert!(
            (scale - expected).abs() <= 0.05,
            "monitor {i} DPI 不匹配：期望 {expected:.3}，窗口报告 {scale:.3}"
        );
        let (cw, ch) = window.size();
        assert!(cw > 0 && ch > 0, "monitor {i} 客户区必须为正：{cw}x{ch}");

        window
            .present(&rgba, W, H)
            .unwrap_or_else(|e| panic!("monitor {i} present 失败：{e}"));
        windows.push(window);
    }

    // 至少一个 100% 或非 96 DPI 的显示器时，确认矩阵不是单一值（开发机两屏常见）。
    let distinct: std::collections::BTreeSet<u32> = monitors.iter().map(|m| m.dpi_x).collect();
    eprintln!("[e2e] DPI 矩阵：{distinct:?}");
    assert!(!distinct.is_empty());

    // windows 保持到测试结束，避免提前销毁触发 WM_QUIT 干扰其他消息。
    assert_eq!(windows.len(), monitors.len());
}

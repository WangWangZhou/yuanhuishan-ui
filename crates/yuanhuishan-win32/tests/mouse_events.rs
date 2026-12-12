//! W2 / D9 集成测试：真实 Win32 消息队列 → `Win32Window` → `SelectionMachine`。
//!
//! 窗口用 `new_hidden` 创建，不弹到桌面；用 `PostMessageW` 注入鼠标/键盘消息，
//! 走与真实输入完全相同的 `wnd_proc` 路径（含 SetCapture/ReleaseCapture）。

#![cfg(windows)]

use std::sync::Mutex;

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::Input::KeyboardAndMouse::VK_ESCAPE;
use windows::Win32::UI::WindowsAndMessaging::{
    PostMessageW, WM_KEYDOWN, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE,
};

use yuanhuishan_core::event::{Phase, SelectionMachine, SelectionUpdate};
use yuanhuishan_core::geom::Rect;
use yuanhuishan_win32::Win32Window;

/// 鼠标捕获是进程级资源：多个测试并行 `SetCapture` 会互相抢捕获，
/// 触发 WM_CAPTURECHANGED → Cancel，造成假失败。这里串行化窗口测试。
static SERIAL: Mutex<()> = Mutex::new(());

fn serial() -> std::sync::MutexGuard<'static, ()> {
    SERIAL.lock().unwrap_or_else(|e| e.into_inner())
}

fn packed(x: i32, y: i32) -> LPARAM {
    LPARAM(((((y as u32) & 0xFFFF) << 16) | ((x as u32) & 0xFFFF)) as isize)
}

fn post(hwnd: windows::Win32::Foundation::HWND, msg: u32, lparam: LPARAM) {
    unsafe {
        PostMessageW(hwnd, msg, WPARAM(0), lparam).expect("PostMessageW 失败");
    }
}

fn drive(machine: &mut SelectionMachine, events: &[yuanhuishan_core::event::PointerEvent]) {
    for ev in events {
        machine.handle(*ev);
    }
}

#[test]
fn mouse_messages_drive_selection_machine() {
    let _guard = serial();
    let mut window = Win32Window::new_hidden("yuanhuishan-test-mouse", 200, 150)
        .expect("创建隐藏窗口失败");
    let hwnd = window.hwnd();

    post(hwnd, WM_LBUTTONDOWN, packed(10, 10));
    post(hwnd, WM_MOUSEMOVE, packed(60, 40));
    post(hwnd, WM_LBUTTONUP, packed(60, 40));

    assert!(window.pump(), "消息循环不应退出");
    let events = window.take_events();
    assert!(events.len() >= 3, "应收到 down/move/up，实际 {events:?}");

    let mut machine = SelectionMachine::new();
    let mut committed = None;
    for ev in events {
        if let SelectionUpdate::Committed(r) = machine.handle(ev) {
            committed = Some(r);
        }
    }
    assert_eq!(
        committed,
        Some(Rect::new(10.0, 10.0, 50.0, 30.0)),
        "Win32 消息必须能驱动出提交选区"
    );
    assert_eq!(machine.phase(), Phase::Idle, "提交后回到空闲");
}

#[test]
fn escape_cancels_drag() {
    let _guard = serial();
    let mut window = Win32Window::new_hidden("yuanhuishan-test-esc", 200, 150)
        .expect("创建隐藏窗口失败");
    let hwnd = window.hwnd();

    post(hwnd, WM_LBUTTONDOWN, packed(10, 10));
    post(hwnd, WM_MOUSEMOVE, packed(80, 70));
    unsafe {
        PostMessageW(hwnd, WM_KEYDOWN, WPARAM(VK_ESCAPE.0 as usize), LPARAM(0))
            .expect("PostMessageW(WM_KEYDOWN) 失败");
    }

    assert!(window.pump(), "消息循环不应退出");
    let mut machine = SelectionMachine::new();
    drive(&mut machine, &window.take_events());

    assert_eq!(machine.phase(), Phase::Idle, "Esc 后必须回到空闲");
    assert_eq!(machine.active_rect(), None, "Esc 必须清掉拖拽中的选区");
}

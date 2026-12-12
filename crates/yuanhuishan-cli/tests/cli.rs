//! CLI 集成测试：直接跑 `target/debug/yuanhuishan`，不依赖已安装的二进制。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{SystemTime, UNIX_EPOCH};

fn temp_dir(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = std::env::temp_dir().join(format!("yhs-cli-it-{tag}-{}-{nanos}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    dir
}

fn yhs(args: &[&str], cwd: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_yuanhuishan"))
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("启动 yuanhuishan 失败")
}

#[test]
fn new_check_and_add_end_to_end() {
    let dir = temp_dir("e2e");
    let out = yhs(&["new", "demo", "--dir", dir.to_str().unwrap()], &dir);
    assert!(out.status.success(), "new 失败：{:?}", out);

    let project = dir.join("demo");
    for rel in [
        "Cargo.toml",
        "src/main.rs",
        "tests/ui.rs",
        "ui/main.yhs",
        "scripts/test_quick.py",
    ] {
        assert!(project.join(rel).is_file(), "缺少 {rel}");
    }
    let cargo = fs::read_to_string(project.join("Cargo.toml")).unwrap();
    assert!(cargo.contains("name = \"demo\""));
    assert!(!cargo.contains("{{YHS_ROOT}}"));

    let ui = project.join("ui/main.yhs");
    let out = yhs(&["check", ui.to_str().unwrap()], &project);
    assert!(out.status.success(), "check 失败：{:?}", out);
    assert!(String::from_utf8_lossy(&out.stdout).contains("OK"));

    let out = yhs(&["add", "Button", "--file", ui.to_str().unwrap()], &project);
    assert!(out.status.success(), "add 失败：{:?}", out);
    let text = fs::read_to_string(&ui).unwrap();
    assert!(text.contains("\"id\": \"button-1\""), "未插入新 id：{text}");

    // 插入后仍然能通过 check。
    let out = yhs(&["check", ui.to_str().unwrap()], &project);
    assert!(out.status.success());
}

#[test]
fn check_reports_line_for_unknown_type() {
    let dir = temp_dir("bad-type");
    let file = dir.join("bad.yhs");
    fs::write(
        &file,
        "{\n  \"version\": 1,\n  \"content\": [\n    { \"type\": \"Nope\", \"id\": \"x\" }\n  ]\n}\n",
    )
    .unwrap();

    let out = yhs(&["check", file.to_str().unwrap()], &dir);
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains(":4:1: error:"), "行号不对：{err}");
    assert!(err.contains("未知组件类型"), "{err}");
}

#[test]
fn check_reports_duplicate_id_line() {
    let dir = temp_dir("dup");
    let file = dir.join("dup.yhs");
    fs::write(
        &file,
        "{\n  \"version\": 1,\n  \"content\": [\n    { \"type\": \"Button\", \"id\": \"same\" },\n    { \"type\": \"Button\", \"id\": \"same\" }\n  ]\n}\n",
    )
    .unwrap();

    let out = yhs(&["check", file.to_str().unwrap()], &dir);
    assert_eq!(out.status.code(), Some(1));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains(":5:1: error:"), "应指向第二个 id：{err}");
    assert!(err.contains("重复的 id"), "{err}");
}

#[test]
fn new_todo_template() {
    let dir = temp_dir("todo");
    let out = yhs(
        &[
            "new",
            "my-todo",
            "--template",
            "todo",
            "--dir",
            dir.to_str().unwrap(),
        ],
        &dir,
    );
    assert!(out.status.success(), "{:?}", out);
    let ui = fs::read_to_string(dir.join("my-todo/ui/main.yhs")).unwrap();
    assert!(ui.contains("Todo"));
    assert!(ui.contains("清除已完成"));
}

#[test]
fn new_rejects_invalid_name_and_existing_dir() {
    let dir = temp_dir("invalid");
    let out = yhs(&["new", "2bad", "--dir", dir.to_str().unwrap()], &dir);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("非法项目名"));

    assert!(yhs(&["new", "demo", "--dir", dir.to_str().unwrap()], &dir)
        .status
        .success());
    let out = yhs(&["new", "demo", "--dir", dir.to_str().unwrap()], &dir);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("目录已存在"));
    // --force 覆盖。
    let out = yhs(
        &["new", "demo", "--dir", dir.to_str().unwrap(), "--force"],
        &dir,
    );
    assert!(out.status.success());
}

#[test]
fn add_unknown_component_fails() {
    let dir = temp_dir("add-bad");
    let out = yhs(&["new", "demo", "--dir", dir.to_str().unwrap()], &dir);
    assert!(out.status.success());
    let ui = dir.join("demo/ui/main.yhs");
    let out = yhs(&["add", "Nope", "--file", ui.to_str().unwrap()], &dir);
    assert_eq!(out.status.code(), Some(1));
    assert!(String::from_utf8_lossy(&out.stderr).contains("未知组件"));
}

#[test]
fn check_backend_scans_core_boundary() {
    let dir = temp_dir("check-backend");
    let out = yhs(&["check", "backend"], &dir);
    assert!(out.status.success(), "{:?}", out);
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("core 边界 OK"), "{stdout}");
    assert!(stdout.contains("后端"), "{stdout}");
}

#[test]
fn reload_validates_then_writes_signal() {
    let dir = temp_dir("reload");
    let ui = dir.join("main.yhs");
    fs::write(&ui, "{\"version\":1,\"content\":[]}").unwrap();

    let out = yhs(&["reload", ui.to_str().unwrap()], &dir);
    assert!(out.status.success(), "{:?}", out);
    assert!(
        String::from_utf8_lossy(&out.stdout).contains("热替换信号"),
        "{out:?}"
    );
    assert!(
        ui.with_file_name("main.yhs.reload").is_file(),
        "应写信号文件"
    );

    // 语法错误时只报错，不打扰运行中的 dev。
    let bad = dir.join("bad.yhs");
    fs::write(&bad, "{ not json").unwrap();
    let out = yhs(&["reload", bad.to_str().unwrap()], &dir);
    assert_eq!(out.status.code(), Some(1));
    assert!(!bad.with_file_name("bad.yhs.reload").exists());
}

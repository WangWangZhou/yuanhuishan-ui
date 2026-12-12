//! `yuanhuishan reload` 与运行中的 `dev` 之间的文件信号通道（D43）。
//!
//! 设计器（后续 Puck 宿主）保存 `.yhs` 后调用 `yuanhuishan reload <path>`，
//! CLI 先做一次 `check`，再写同目录的 `<文件名>.reload` 信号文件；
//! `dev` 的 watcher 同时监听 `.yhs` 与信号文件，两者走完全相同的
//! reload → diff → apply 通道，不另造 IPC。
//!
//! 选文件信号而不是命名管道/TCP：零第三方依赖、跨语言宿主都能写、
//! 且天然复用已有的 notify 去抖；代价是会在 `ui/` 留下一个 `.reload` 文件，
//! 已加入模板 `.gitignore`。

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// 信号文件路径：与 `.yhs` 同目录，例如 `ui/main.yhs` → `ui/main.yhs.reload`。
pub fn trigger_path(ui: &Path) -> PathBuf {
    let name = ui
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| "ui.yhs".into());
    ui.with_file_name(format!("{name}.reload"))
}

/// 写入一次热替换信号（内容含 pid + 时间戳，保证每次都是有效变更）。
pub fn request(ui: &Path) -> Result<PathBuf, String> {
    let trigger = trigger_path(ui);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let body = format!("{}\n{}\n", std::process::id(), nanos);
    fs::write(&trigger, body)
        .map_err(|e| format!("写入热替换信号 {} 失败：{e}", trigger.display()))?;
    Ok(trigger)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trigger_path_is_next_to_schema() {
        assert_eq!(
            trigger_path(Path::new("ui/main.yhs")),
            PathBuf::from("ui/main.yhs.reload")
        );
        assert_eq!(
            trigger_path(Path::new("C:/proj/ui/app.yhs")),
            PathBuf::from("C:/proj/ui/app.yhs.reload")
        );
    }

    #[test]
    fn request_writes_signal_with_pid() {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("yhs-reload-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let ui = dir.join("main.yhs");
        fs::write(&ui, "{\"version\":1,\"content\":[]}").unwrap();

        let trigger = request(&ui).expect("写入信号");
        assert_eq!(trigger, ui.with_file_name("main.yhs.reload"));
        let body = fs::read_to_string(&trigger).unwrap();
        assert!(body.starts_with(&std::process::id().to_string()));
    }
}

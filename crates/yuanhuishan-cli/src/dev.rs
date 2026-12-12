//! `yuanhuishan dev`：监听 `.yhs` → diff → 局部 apply → 状态回填 → 预览重绘
//! （D36/D39/D42）。
//!
//! 只有 `dev` feature 编译本模块；`--no-default-features` 构建不含 notify / watcher（D40）。
//! core 只保留纯逻辑，文件监听放在 CLI，避免破坏 core 零依赖红线。

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, RecvTimeoutError};
use std::time::Duration;

use notify::Watcher;

use yuanhuishan_core::hot_reload::{diff_schema, Patch, StateStore, WidgetTree};
use yuanhuishan_core::schema::{parse_yhs, UISchema};

use crate::reload_channel;

/// 一次 dev 会话：持有当前 schema、增量 Widget 树与跨热替换的状态仓库。
pub struct DevSession {
    pub path: PathBuf,
    pub schema: UISchema,
    pub tree: WidgetTree,
    pub store: StateStore,
}

impl DevSession {
    pub fn load(path: &Path) -> Result<Self, String> {
        let src =
            fs::read_to_string(path).map_err(|e| format!("读取 {} 失败：{e}", path.display()))?;
        let schema = parse_yhs(&src).map_err(|e| format!("{} 解析失败：{e:?}", path.display()))?;
        let tree = WidgetTree::from_schema(&schema)
            .map_err(|e| format!("{} 编译失败：{e:?}", path.display()))?;
        Ok(Self {
            path: path.to_path_buf(),
            schema,
            tree,
            store: StateStore::new(),
        })
    }

    /// 重新读取文件并增量应用。解析失败时保持旧界面不变；
    /// 成功时先按 id 快照运行态，重建变更控件后再回填（D42）。
    pub fn reload(&mut self) -> Result<Vec<Patch>, String> {
        let src = fs::read_to_string(&self.path)
            .map_err(|e| format!("读取 {} 失败：{e}", self.path.display()))?;
        let new =
            parse_yhs(&src).map_err(|e| format!("{} 解析失败：{e:?}", self.path.display()))?;
        let patches = diff_schema(&self.schema, &new);
        self.tree.capture_state(&mut self.store);
        self.tree
            .apply(&patches)
            .map_err(|e| format!("应用补丁失败：{e:?}"))?;
        self.tree.restore_state(&self.store);
        self.tree.prune_state(&mut self.store);
        self.schema = new;
        Ok(patches)
    }

    pub fn patches_preview(&self) -> String {
        format!(
            "{} 个控件，root props {} 项，{} 份运行态",
            self.tree.len(),
            self.tree.root_props().values.len(),
            self.store.len()
        )
    }
}

/// notify 文件监听 + 200ms 静默去抖。
pub struct SchemaWatcher {
    _watcher: notify::RecommendedWatcher,
    rx: Receiver<()>,
}

impl SchemaWatcher {
    pub fn new(path: &Path) -> Result<Self, String> {
        // notify 在 Windows 上回传绝对路径，而 CLI 参数通常是相对的；
        // 统一成绝对路径再比较，避免“监听成功但永远收不到事件”。
        // 信号文件可能尚不存在（canonicalize 失败），`absolute` 会退化为
        // “规范化父目录 + 文件名”。
        let target = absolute(path);
        let trigger = absolute(&reload_channel::trigger_path(path));
        let targets = [target.clone(), trigger];
        let parent = target
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
            .to_path_buf();
        let (raw_tx, raw_rx) = channel();
        let mut watcher = notify::recommended_watcher(move |res: notify::Result<notify::Event>| {
            if let Ok(event) = res {
                // 只关心目标 `.yhs` 与 `reload` 信号文件；编辑器常见的
                // rename/save 也会带该路径。
                let hit = event
                    .paths
                    .iter()
                    .any(|path| targets.contains(&absolute(path)));
                if !event.kind.is_access() && hit {
                    let _ = raw_tx.send(());
                }
            }
        })
        .map_err(|e| format!("创建文件监听器失败：{e}"))?;

        watcher
            .watch(&parent, notify::RecursiveMode::NonRecursive)
            .map_err(|e| format!("监听 {} 失败：{e}", parent.display()))?;

        // 去抖线程：收到首个事件后等待 200ms 静默，再向消费端发一次。
        let (tx, rx) = channel();
        std::thread::spawn(move || {
            while raw_rx.recv().is_ok() {
                loop {
                    match raw_rx.recv_timeout(Duration::from_millis(200)) {
                        Ok(()) => continue,
                        Err(RecvTimeoutError::Timeout) => break,
                        Err(RecvTimeoutError::Disconnected) => return,
                    }
                }
                if tx.send(()).is_err() {
                    return;
                }
            }
        });

        Ok(Self {
            _watcher: watcher,
            rx,
        })
    }

    /// 非阻塞：自上次 poll 以来是否有一次已去抖的变更。
    pub fn poll(&self) -> bool {
        self.rx.try_recv().is_ok()
    }

    /// 阻塞等待（测试用）。
    #[allow(dead_code)]
    pub fn wait(&self, timeout: Duration) -> bool {
        self.rx.recv_timeout(timeout).is_ok()
    }
}

/// 绝对化路径：文件存在时 canonicalize；不存在（如信号文件尚未创建）时
/// 规范化父目录再拼回文件名。
fn absolute(path: &Path) -> PathBuf {
    if let Ok(canonical) = path.canonicalize() {
        return canonical;
    }
    let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) else {
        return path.to_path_buf();
    };
    match parent.canonicalize() {
        Ok(canonical) => canonical.join(path.file_name().unwrap_or_default()),
        Err(_) => path.to_path_buf(),
    }
}

fn resolve_path(dir: Option<&str>, file: Option<&str>) -> PathBuf {
    if let Some(f) = file {
        return PathBuf::from(f);
    }
    if let Some(d) = dir {
        return PathBuf::from(d).join("main.yhs");
    }
    if let Ok(text) = fs::read_to_string("yuanhuishan.toml") {
        for line in text.lines() {
            let line = line.trim();
            if let Some((key, value)) = line.split_once('=') {
                if key.trim() == "ui" {
                    let value = value.trim().trim_matches('"');
                    if !value.is_empty() {
                        return PathBuf::from(value);
                    }
                }
            }
        }
    }
    PathBuf::from("ui/main.yhs")
}

pub fn run(dir: Option<&str>, file: Option<&str>) -> i32 {
    let path = resolve_path(dir, file);
    let mut session = match DevSession::load(&path) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    let watcher = match SchemaWatcher::new(&path) {
        Ok(w) => w,
        Err(e) => {
            eprintln!("{e}");
            return 1;
        }
    };
    println!(
        "[dev] 监听 {}（{}），保存后自动热替换；Ctrl+C 退出",
        path.display(),
        session.patches_preview()
    );

    #[cfg(not(windows))]
    {
        eprintln!("[dev] 预览窗口目前仅支持 Windows（N0 单端阶段）");
        return 2;
    }

    #[cfg(windows)]
    {
        use yuanhuishan_core::backend::BackendKind;
        use yuanhuishan_core::canvas::Canvas2D;
        use yuanhuishan_core::color::Rgba;
        use yuanhuishan_core::platform::PlatformWindow;
        use yuanhuishan_runtime::BackendRegistry;
        use yuanhuishan_win32::text_win::DirectWriteText;
        use yuanhuishan_win32::Win32Window;

        const W: u32 = 640;
        const H: u32 = 360;

        let mut window = match Win32Window::new("yuanhuishan dev", W, H) {
            Some(w) => w,
            None => {
                eprintln!("创建 Win32 窗口失败");
                return 1;
            }
        };
        let text = match DirectWriteText::new(window.dpi_scale()) {
            Some(t) => t,
            None => {
                eprintln!("DirectWrite 初始化失败");
                return 1;
            }
        };
        let reg = BackendRegistry::new();
        let backend = match reg.create(BackendKind::TinySkia, W, H) {
            Some(b) => b,
            None => {
                eprintln!("tiny-skia 后端不可用");
                return 1;
            }
        };
        let mut canvas = Canvas2D::from_backend(backend);

        while window.pump() {
            if watcher.poll() {
                match session.reload() {
                    Ok(patches) => println!(
                        "[dev] 已热替换：{} 个补丁，{}",
                        patches.len(),
                        session.patches_preview()
                    ),
                    Err(e) => eprintln!("[dev] 保持旧界面：{e}"),
                }
            }

            let bg = session
                .tree
                .root_props()
                .color("background", Rgba::TRANSPARENT);
            canvas.clear(bg);
            session.tree.paint(&mut canvas, &text);
            if let Err(e) = window.present(canvas.rgba_bytes(), W, H) {
                eprintln!("上屏失败：{e}");
                break;
            }

            std::thread::sleep(Duration::from_millis(16));
        }
        0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    use yuanhuishan_core::geom::Rect;
    use yuanhuishan_core::hot_reload::WidgetState;
    use yuanhuishan_core::widget::ButtonState;

    fn temp_ui(tag: &str) -> (PathBuf, PathBuf) {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("yhs-dev-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(dir.join("ui")).unwrap();
        let path = dir.join("ui/main.yhs");
        fs::write(&path, THREE_NODES).unwrap();
        (dir, path)
    }

    const THREE_NODES: &str = r#"{
  "version": 1,
  "content": [
    { "type": "Button", "id": "a", "props": { "label": "A", "x": 10 } },
    { "type": "TextMark", "id": "b", "props": { "content": "B", "x": 10 } },
    { "type": "Circle", "id": "c", "props": { "cx": 50, "cy": 50, "radius": 10 } }
  ]
}"#;

    #[test]
    fn reload_applies_patch_and_keeps_unchanged_widgets() {
        let (_dir, path) = temp_ui("reload");
        let mut session = DevSession::load(&path).expect("load");
        let addr_b = session.tree.widget_addr("b").unwrap();
        let addr_c = session.tree.widget_addr("c").unwrap();

        fs::write(
            &path,
            r#"{
  "version": 1,
  "content": [
    { "type": "Button", "id": "a", "props": { "label": "A2", "x": 10 } },
    { "type": "TextMark", "id": "b", "props": { "content": "B", "x": 10 } },
    { "type": "Circle", "id": "c", "props": { "cx": 50, "cy": 50, "radius": 10 } }
  ]
}"#,
        )
        .unwrap();

        let patches = session.reload().expect("reload");
        assert!(patches
            .iter()
            .any(|p| matches!(p, Patch::Update { path, .. } if path == "content/a")));
        assert_eq!(session.tree.widget_addr("b"), Some(addr_b));
        assert_eq!(session.tree.widget_addr("c"), Some(addr_c));
        assert_eq!(
            session.tree.node("a").unwrap().props.string("label", ""),
            "A2"
        );
    }

    #[test]
    fn reload_preserves_selection_and_button_state() {
        let (_dir, path) = temp_ui("state");
        fs::write(
            &path,
            r#"{
  "version": 1,
  "content": [
    { "type": "SelectionRect", "id": "sel", "props": { "x": 10, "y": 10, "w": 20, "h": 20 } },
    { "type": "Button", "id": "a", "props": { "label": "A" } }
  ]
}"#,
        )
        .unwrap();
        let mut session = DevSession::load(&path).expect("load");

        let selection = Rect::new(100.0, 50.0, 200.0, 80.0);
        assert!(session
            .tree
            .set_widget_state("sel", &WidgetState::Selection(selection)));
        assert!(session
            .tree
            .set_widget_state("a", &WidgetState::Button(ButtonState::Pressed)));

        // 改 schema：选区默认值变了，按钮也重建。
        fs::write(
            &path,
            r#"{
  "version": 1,
  "content": [
    { "type": "SelectionRect", "id": "sel", "props": { "x": 0, "y": 0, "w": 1, "h": 1 } },
    { "type": "Button", "id": "a", "props": { "label": "A2" } }
  ]
}"#,
        )
        .unwrap();
        session.reload().expect("reload");

        assert_eq!(
            session.tree.widget_state("sel"),
            Some(WidgetState::Selection(selection)),
            "选区坐标必须跨热替换保留"
        );
        assert_eq!(
            session.tree.widget_state("a"),
            Some(WidgetState::Button(ButtonState::Pressed)),
            "按钮运行态必须跨重建保留"
        );
        assert_eq!(session.store.len(), 2);
    }

    #[test]
    fn reload_invalid_file_keeps_old_tree() {
        let (_dir, path) = temp_ui("invalid");
        let mut session = DevSession::load(&path).expect("load");
        let addr_a = session.tree.widget_addr("a").unwrap();

        fs::write(&path, "{ not json").unwrap();
        assert!(session.reload().is_err());
        assert_eq!(session.tree.len(), 3, "失败时旧界面必须保留");
        assert_eq!(session.tree.widget_addr("a"), Some(addr_a));
    }

    #[test]
    fn watcher_reports_file_change() {
        let (_dir, path) = temp_ui("watch");
        let watcher = SchemaWatcher::new(&path).expect("watcher");
        // 等监听器就绪后再写，避免平台差异导致的丢事件。
        std::thread::sleep(Duration::from_millis(150));
        fs::write(&path, THREE_NODES.replace("\"A\"", "\"A2\"")).unwrap();
        assert!(
            watcher.wait(Duration::from_secs(5)),
            "文件修改后应在超时前收到事件"
        );
    }

    #[test]
    fn reload_signal_wakes_watcher() {
        let (_dir, path) = temp_ui("signal");
        let watcher = SchemaWatcher::new(&path).expect("watcher");
        std::thread::sleep(Duration::from_millis(150));
        let trigger = reload_channel::request(&path).expect("写信号");
        assert_eq!(trigger.file_name().unwrap(), "main.yhs.reload");
        assert!(
            watcher.wait(Duration::from_secs(5)),
            "reload 信号应唤醒 dev watcher（D43）"
        );
    }
}

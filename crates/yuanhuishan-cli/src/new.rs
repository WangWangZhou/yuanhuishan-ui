//! `yuanhuishan new`：把内嵌模板渲染到目标目录（D31/D32）。
//!
//! 模板文件用 `include_str!` 编译进二进制，安装后不依赖仓库相对路径；
//! `{{PROJECT_NAME}}` 与 `{{YHS_ROOT}}` 在生成时替换。

use std::fs;
use std::path::{Path, PathBuf};

/// 模板根目录（本仓库）在**编译期**的绝对路径。
///
/// Windows 的 `canonicalize` 会返回 `\\?\D:\...` verbatim 前缀，直接塞进 Cargo.toml
/// 会变成非法 path url，这里把前缀剥掉。
pub(crate) fn repo_root() -> PathBuf {
    let raw = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap_or_else(|_| PathBuf::from(env!("CARGO_MANIFEST_DIR")));
    let text = raw.to_string_lossy();
    match text.strip_prefix(r"\\?\") {
        Some(stripped) => PathBuf::from(stripped),
        None => raw,
    }
}

fn repo_root_toml() -> String {
    repo_root().to_string_lossy().replace('\\', "/")
}

struct Template {
    /// 模板名（同时用于报错）。
    name: &'static str,
    files: &'static [(&'static str, &'static str)],
}

const DEFAULT_FILES: &[(&str, &str)] = &[
    (
        "Cargo.toml",
        include_str!("../../../templates/default/Cargo.toml"),
    ),
    (
        "src/main.rs",
        include_str!("../../../templates/default/src/main.rs"),
    ),
    (
        "tests/ui.rs",
        include_str!("../../../templates/default/tests/ui.rs"),
    ),
    (
        "ui/main.yhs",
        include_str!("../../../templates/default/ui/main.yhs"),
    ),
    (
        "scripts/test_quick.py",
        include_str!("../../../templates/default/scripts/test_quick.py"),
    ),
    (
        "README.md",
        include_str!("../../../templates/default/README.md"),
    ),
    (
        ".gitignore",
        include_str!("../../../templates/default/.gitignore"),
    ),
    (
        "yuanhuishan.toml",
        include_str!("../../../templates/default/yuanhuishan.toml"),
    ),
];

const TODO_FILES: &[(&str, &str)] = &[
    (
        "Cargo.toml",
        include_str!("../../../templates/todo/Cargo.toml"),
    ),
    (
        "src/main.rs",
        include_str!("../../../templates/todo/src/main.rs"),
    ),
    (
        "tests/ui.rs",
        include_str!("../../../templates/todo/tests/ui.rs"),
    ),
    (
        "ui/main.yhs",
        include_str!("../../../templates/todo/ui/main.yhs"),
    ),
    (
        "scripts/test_quick.py",
        include_str!("../../../templates/todo/scripts/test_quick.py"),
    ),
    (
        "README.md",
        include_str!("../../../templates/todo/README.md"),
    ),
    (
        ".gitignore",
        include_str!("../../../templates/todo/.gitignore"),
    ),
    (
        "yuanhuishan.toml",
        include_str!("../../../templates/todo/yuanhuishan.toml"),
    ),
];

const TEMPLATES: &[Template] = &[
    Template {
        name: "default",
        files: DEFAULT_FILES,
    },
    Template {
        name: "todo",
        files: TODO_FILES,
    },
];

/// 可用模板名（用于错误提示）。
pub fn template_names() -> Vec<&'static str> {
    TEMPLATES.iter().map(|t| t.name).collect()
}

fn find_template(name: &str) -> Option<&'static Template> {
    TEMPLATES.iter().find(|t| t.name == name)
}

/// Cargo 包名规则：字母开头，后续字母数字/`-`/`_`，不能有路径分隔符。
pub fn is_valid_crate_name(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// 生成项目。`parent` 为父目录（默认当前目录），最终目录是 `parent/name`。
pub fn create(
    name: &str,
    template_name: &str,
    parent: &Path,
    force: bool,
) -> Result<PathBuf, String> {
    if !is_valid_crate_name(name) {
        return Err(format!(
            "非法项目名 {name:?}：必须以字母开头，只允许字母/数字/-/_"
        ));
    }
    let template = find_template(template_name).ok_or_else(|| {
        format!(
            "未知模板 {template_name:?}；可用模板：{}",
            template_names().join(", ")
        )
    })?;

    let dest = parent.join(name);
    if dest.exists() {
        if !force {
            return Err(format!(
                "目录已存在：{}（如需覆盖请加 --force）",
                dest.display()
            ));
        }
        if !dest.is_dir() {
            return Err(format!("目标已存在且不是目录：{}", dest.display()));
        }
    }
    fs::create_dir_all(&dest).map_err(|e| format!("创建目录 {} 失败：{e}", dest.display()))?;

    let yhs_root = repo_root_toml();
    for (rel, content) in template.files {
        let rendered = content
            .replace("{{PROJECT_NAME}}", name)
            .replace("{{YHS_ROOT}}", &yhs_root);
        let path = dest.join(rel);
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("创建目录 {} 失败：{e}", dir.display()))?;
        }
        fs::write(&path, rendered).map_err(|e| format!("写入 {} 失败：{e}", path.display()))?;
    }

    Ok(dest)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("yhs-cli-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn valid_crate_names() {
        for ok in ["demo", "todo-app", "app_2", "A"] {
            assert!(is_valid_crate_name(ok), "{ok} 应合法");
        }
        for bad in ["", "2app", "../evil", "a/b", "a b", "中文"] {
            assert!(!is_valid_crate_name(bad), "{bad} 应非法");
        }
    }

    #[test]
    fn create_default_project() {
        let parent = temp_dir("new-default");
        let dest = create("demo", "default", &parent, false).expect("生成失败");
        assert!(dest.join("Cargo.toml").is_file());
        assert!(dest.join("src/main.rs").is_file());
        assert!(dest.join("ui/main.yhs").is_file());
        assert!(dest.join("scripts/test_quick.py").is_file());

        let cargo = fs::read_to_string(dest.join("Cargo.toml")).unwrap();
        assert!(cargo.contains("name = \"demo\""));
        assert!(cargo.contains("yuanhuishan-core"));
        assert!(!cargo.contains("{{YHS_ROOT}}"), "占位符必须被替换");
        assert!(!cargo.contains('\\'), "TOML 路径必须使用正斜杠");
        assert!(
            !cargo.contains("//?/"),
            "Windows verbatim 前缀必须剥掉：{cargo}"
        );

        let ui = fs::read_to_string(dest.join("ui/main.yhs")).unwrap();
        assert!(ui.contains("\"version\": 1"));
        assert!(ui.contains("\"type\": \"Button\""));

        // 同名目录再次生成必须被拒绝。
        assert!(create("demo", "default", &parent, false).is_err());
        // --force 允许覆盖。
        assert!(create("demo", "default", &parent, true).is_ok());
    }

    #[test]
    fn create_todo_project() {
        let parent = temp_dir("new-todo");
        let dest = create("my-todo", "todo", &parent, false).expect("生成失败");
        let ui = fs::read_to_string(dest.join("ui/main.yhs")).unwrap();
        assert!(ui.contains("Todo"));
        assert!(ui.contains("清除已完成"));
    }

    #[test]
    fn unknown_template_rejected() {
        let parent = temp_dir("new-bad-template");
        let err = create("demo", "nope", &parent, false).unwrap_err();
        assert!(err.contains("未知模板"));
        assert!(err.contains("default"));
    }
}

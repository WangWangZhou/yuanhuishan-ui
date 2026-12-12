//! `yuanhuishan add`：从 `components.json` 取白名单组件片段，追加到 `.yhs`（D34）。
//!
//! `components.json` 与设计器共用一份清单；片段先按 Schema v1 解析，再写回目标文件，
//! 因此非法组件 / 非法属性在 CLI 层就会被拒绝。

use std::fs;
use std::path::{Path, PathBuf};

use yuanhuishan_core::schema::{parse_yhs, to_yhs, Node, PropValue};

const COMPONENTS: &str = include_str!("../../../components.json");

/// 组件清单（`add` 的单一来源）。
pub fn component_names() -> Vec<String> {
    parse_yhs(COMPONENTS)
        .map(|s| {
            s.content
                .iter()
                .map(|n| n.id.clone().unwrap_or_else(|| n.kind.as_str().to_string()))
                .collect()
        })
        .unwrap_or_default()
}

/// 从 `yuanhuishan.toml` 的 `ui = "..."` 读取默认界面路径，否则 `ui/main.yhs`。
fn default_ui_path() -> PathBuf {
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

/// 追加一个组件到目标 `.yhs`。返回展示给用户的摘要。
pub fn add(component: &str, file: Option<&Path>) -> Result<String, String> {
    let target = file.map(Path::to_path_buf).unwrap_or_else(default_ui_path);
    let src =
        fs::read_to_string(&target).map_err(|e| format!("读取 {} 失败：{e}", target.display()))?;
    let mut schema =
        parse_yhs(&src).map_err(|e| format!("{} 不是合法的 .yhs：{e:?}", target.display()))?;

    let catalog = parse_yhs(COMPONENTS).map_err(|e| format!("内置 components.json 损坏：{e:?}"))?;
    let template = catalog
        .content
        .iter()
        .find(|n| {
            n.id.as_deref()
                .is_some_and(|id| id.eq_ignore_ascii_case(component))
                || n.kind.as_str().eq_ignore_ascii_case(component)
        })
        .ok_or_else(|| {
            format!(
                "未知组件 {component:?}；可用：{}",
                component_names().join(", ")
            )
        })?;

    let mut node: Node = template.clone();
    node.id = Some(unique_id(&schema.content, &node));
    let id = node.id.clone().unwrap_or_default();
    schema.content.push(node);

    fs::write(&target, to_yhs(&schema))
        .map_err(|e| format!("写入 {} 失败：{e}", target.display()))?;
    Ok(format!(
        "已添加 {} → id={}（{}，共 {} 个控件）",
        component,
        id,
        target.display(),
        schema.content.len()
    ))
}

fn unique_id(existing: &[Node], node: &Node) -> String {
    let base = node
        .id
        .clone()
        .or_else(|| match &node.props.get("label") {
            Some(PropValue::Str(label)) if !label.is_empty() => Some(label.clone()),
            _ => None,
        })
        .unwrap_or_else(|| node.kind.as_str().to_string())
        .to_ascii_lowercase();
    let used: Vec<&str> = existing.iter().filter_map(|n| n.id.as_deref()).collect();
    for n in 1.. {
        let candidate = format!("{base}-{n}");
        if !used.contains(&candidate.as_str()) {
            return candidate;
        }
    }
    unreachable!("id 后缀是无限的")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_ui(tag: &str) -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("yhs-add-{tag}-{}-{nanos}", std::process::id()));
        fs::create_dir_all(dir.join("ui")).unwrap();
        let path = dir.join("ui/main.yhs");
        fs::write(
            &path,
            r#"{
  "version": 1,
  "content": [
    { "type": "TextMark", "id": "title", "props": { "content": "hi" } }
  ]
}"#,
        )
        .unwrap();
        path
    }

    #[test]
    fn adds_button_with_unique_id() {
        let path = temp_ui("button");
        let msg = add("Button", Some(&path)).expect("add 失败");
        assert!(msg.contains("button-1"), "{msg}");

        let schema = parse_yhs(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(schema.content.len(), 2);
        assert!(schema
            .content
            .iter()
            .any(|n| n.id.as_deref() == Some("button-1")));

        // 再加一次应得到 button-2。
        add("button", Some(&path)).unwrap();
        let schema = parse_yhs(&fs::read_to_string(&path).unwrap()).unwrap();
        assert!(schema
            .content
            .iter()
            .any(|n| n.id.as_deref() == Some("button-2")));
    }

    #[test]
    fn unknown_component_rejected() {
        let path = temp_ui("unknown");
        let err = add("Nope", Some(&path)).unwrap_err();
        assert!(err.contains("未知组件"));
        assert!(err.contains("Button"));
        // 文件不应被修改。
        let schema = parse_yhs(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(schema.content.len(), 1);
    }

    #[test]
    fn component_names_are_whitelisted() {
        let names = component_names();
        for expected in ["Button", "TextMark", "Toolbar", "Rect", "Circle", "Arrow"] {
            assert!(names.iter().any(|n| n == expected), "缺少 {expected}");
        }
    }
}

//! HMR（Hot Module Replacement）核心：监听 .yhs → diff → 局部重建 → 状态回填。
//! 仅开发期使用；发布构建不带 watcher（见 Cargo feature "dev"，W8 实现）。
//! 流程：SchemaWatcher(notify + 200ms debounce) → diff_schema → apply_patch → StateStore 回填
//!
//! ★ W1 只保留可编译的纯逻辑骨架；递归子树 diff 与真实替换在 N3/W8（D37–D38）补齐。
use crate::schema::{PropValue, UISchema};
use crate::widget::Widget;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Patch {
    Add {
        path: String,
        node: UISchema,
    },
    Remove {
        path: String,
    },
    SetProp {
        path: String,
        key: String,
        value: String,
    },
}

fn prop_to_string(v: &PropValue) -> String {
    match v {
        PropValue::Str(s) => s.clone(),
        PropValue::Num(n) => n.to_string(),
        PropValue::Bool(b) => b.to_string(),
        PropValue::Color(c) => format!("#{:02x}{:02x}{:02x}{:02x}", c.r, c.g, c.b, c.a),
        PropValue::List(items) => format!("[{}]", items.join(",")),
    }
}

/// 比较两份 schema，产出最小补丁集。
///
/// 当前只做根属性级 diff（W1 可编译骨架）；children 按稳定 id 的递归比较
/// 是 N3/D37 的任务，届时保持本函数签名不变即可。
pub fn diff_schema(old: &UISchema, new: &UISchema) -> Vec<Patch> {
    if old.version != new.version {
        return vec![
            Patch::Remove {
                path: String::new(),
            },
            Patch::Add {
                path: String::new(),
                node: new.clone(),
            },
        ];
    }
    let mut patches = Vec::new();
    for (k, v) in &new.root_props.values {
        if old.root_props.values.get(k) != Some(v) {
            patches.push(Patch::SetProp {
                path: "$root".into(),
                key: k.clone(),
                value: prop_to_string(v),
            });
        }
    }
    // TODO(N3/D37): 递归 children 比较，按稳定 id 匹配
    patches
}

/// 只重建变更子树；未变子树保持原对象（HMR 测试断言指针不变）。
pub fn apply_patch(_root: &mut Vec<Box<dyn Widget>>, _patch: &Patch) {
    todo!("N3/D38: HMR 子树替换")
}

/// 状态按稳定 id 存储；热替换后按 id 回填。无 id 的节点状态不保留（符合预期）
#[derive(Default)]
pub struct StateStore {
    map: HashMap<String, String>,
}
impl StateStore {
    pub fn save(&mut self, id: &str, value: &str) {
        self.map.insert(id.into(), value.into());
    }
    pub fn load(&self, id: &str) -> Option<&str> {
        self.map.get(id).map(|s| s.as_str())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::parse_yhs;

    #[test]
    fn state_store_roundtrip_by_id() {
        let mut store = StateStore::default();
        store.save("mybutton", "pressed");
        assert_eq!(store.load("mybutton"), Some("pressed"));
        assert_eq!(store.load("missing"), None);
    }

    #[test]
    fn diff_root_props() {
        let old = parse_yhs(
            r##"{"version":1,"content":[],"root":{"props":{"background":"#000000ff"}}}"##,
        )
        .expect("old");
        let new = parse_yhs(
            r##"{"version":1,"content":[],"root":{"props":{"background":"#ffffffff"}}}"##,
        )
        .expect("new");
        let patches = diff_schema(&old, &new);
        assert_eq!(patches.len(), 1);
        assert!(matches!(&patches[0], Patch::SetProp { key, .. } if key == "background"));
    }
}

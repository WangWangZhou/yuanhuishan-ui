//! HMR（Hot Module Replacement）核心：监听 .yhs → diff → 局部重建 → 状态回填。
//! 仅开发期使用；发布构建不带 watcher（见 Cargo feature "dev"）。
//! 流程：SchemaWatcher(notify + 200ms debounce) → diff_schema → apply_patch → StateStore 回填
use crate::schema::UISchema;
use crate::widget::Widget;
use std::collections::HashMap;

#[derive(Debug, Clone, PartialEq)]
pub enum Patch { Add { path: String, node: UISchema }, Remove { path: String }, SetProp { path: String, key: String, value: String } }

pub fn diff_schema(old: &UISchema, new: &UISchema) -> Vec<Patch> {
    let mut patches = Vec::new();
    if old.type_name != new.type_name { return vec![Patch::Remove { path: "".into() }, Patch::Add { path: "".into(), node: new.clone() }]; }
    if old.props != new.props {
        for (k, v) in &new.props {
            if old.props.get(k) != Some(v) { patches.push(Patch::SetProp { path: "".into(), key: k.clone(), value: v.clone() }); }
        }
    }
    // TODO(N3/D37): 递归 children 比较，按稳定 id 匹配
    patches
}

/// 只重建变更子树；未变子树保持原对象（HMR 测试断言指针不变）
pub fn apply_patch(_root: &mut Widget, _patch: &Patch) { todo!("N3/D38") }

/// 状态按稳定 id 存储；热替换后按 id 回填。无 id 的节点状态不保留（符合预期）
#[derive(Default)]
pub struct StateStore { map: HashMap<String, String> }
impl StateStore {
    pub fn save(&mut self, id: &str, value: &str) { self.map.insert(id.into(), value.into()); }
    pub fn load(&self, id: &str) -> Option<&str> { self.map.get(id).map(|s| s.as_str()) }
}

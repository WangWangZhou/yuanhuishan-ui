//! HMR（Hot Module Replacement）核心：schema diff → 只替换变更 Widget 子树。
//!
//! 仅开发期使用；发布构建不包含 watcher（见 `yuanhuishan-cli` 的 `dev` feature）。
//! 监听层（notify + 200ms debounce）在 CLI：core 保持零依赖红线，
//! 这里只放可单测的纯逻辑：diff / 局部 apply / 状态存储。
//!
//! 流程：`diff_schema(old, new)` → `WidgetTree::apply(patches)` → 未变 Widget 指针保持。

use std::collections::HashMap;

use crate::canvas::Canvas2D;
use crate::schema::{Node, PropValue, Props, SchemaCompiler, SchemaError, UISchema};
use crate::text::TextSystem;
use crate::widget::Widget;

pub use crate::state_store::{StateStore, WidgetState};

/// 一个 HMR 补丁。路径约定：
/// - 根属性：`$root`
/// - 控件节点：`content/<key>`，key = 稳定 id，缺 id 时用 `@<index>`
#[derive(Debug, Clone, PartialEq)]
pub enum Patch {
    /// 版本变化等无法增量处理的情况：整树重建。
    Reset { schema: UISchema },
    /// root props 新增/修改。
    SetProp {
        path: String,
        key: String,
        value: PropValue,
    },
    /// root props 删除。
    RemoveProp { path: String, key: String },
    /// 新增节点（`index` 为在 content 中的目标位置）。
    Add {
        path: String,
        index: usize,
        node: Node,
    },
    /// 删除节点。
    Remove { path: String },
    /// 节点属性 / 类型变化：只重建该节点。
    Update { path: String, node: Node },
    /// 顺序变化。
    Reorder { order: Vec<String> },
}

/// 节点 key：稳定 id 优先，缺 id 用位置（与 `diff_schema` 的匹配规则一致）。
pub fn node_key(node: &Node, index: usize) -> String {
    node.id.clone().unwrap_or_else(|| format!("@{index}"))
}

fn node_path(key: &str) -> String {
    format!("content/{key}")
}

fn key_from_path(path: &str) -> Result<&str, SchemaError> {
    path.strip_prefix("content/")
        .filter(|k| !k.is_empty())
        .ok_or_else(|| SchemaError::InvalidPatch(format!("非法节点路径 {path:?}")))
}

/// 比较两份 schema，产出最小补丁集。
pub fn diff_schema(old: &UISchema, new: &UISchema) -> Vec<Patch> {
    if old.version != new.version {
        return vec![Patch::Reset {
            schema: new.clone(),
        }];
    }

    let mut patches = Vec::new();

    // ---- root props ----
    for (k, v) in &new.root_props.values {
        if old.root_props.values.get(k) != Some(v) {
            patches.push(Patch::SetProp {
                path: "$root".into(),
                key: k.clone(),
                value: v.clone(),
            });
        }
    }
    for k in old.root_props.values.keys() {
        if !new.root_props.values.contains_key(k) {
            patches.push(Patch::RemoveProp {
                path: "$root".into(),
                key: k.clone(),
            });
        }
    }

    // ---- content：按 key 匹配 ----
    let old_entries: Vec<(String, &Node)> = old
        .content
        .iter()
        .enumerate()
        .map(|(i, n)| (node_key(n, i), n))
        .collect();
    let new_entries: Vec<(String, &Node)> = new
        .content
        .iter()
        .enumerate()
        .map(|(i, n)| (node_key(n, i), n))
        .collect();
    let old_map: HashMap<&str, &Node> = old_entries.iter().map(|(k, n)| (k.as_str(), *n)).collect();
    let new_keys: Vec<&str> = new_entries.iter().map(|(k, _)| k.as_str()).collect();

    // 删除：旧有新无。
    for (key, _) in &old_entries {
        if !new_keys.contains(&key.as_str()) {
            patches.push(Patch::Remove {
                path: node_path(key),
            });
        }
    }

    // 新增 / 修改。
    for (i, (key, node)) in new_entries.iter().enumerate() {
        match old_map.get(key.as_str()) {
            None => patches.push(Patch::Add {
                path: node_path(key),
                index: i,
                node: (*node).clone(),
            }),
            Some(old_node) => {
                if old_node.kind != node.kind || old_node.props != node.props {
                    patches.push(Patch::Update {
                        path: node_path(key),
                        node: (*node).clone(),
                    });
                }
            }
        }
    }

    // 顺序变化：所有 key 都处理完以后统一重排。
    let old_order: Vec<&str> = old_entries.iter().map(|(k, _)| k.as_str()).collect();
    if old_order != new_keys {
        patches.push(Patch::Reorder {
            order: new_keys.iter().map(|k| (*k).to_string()).collect(),
        });
    }

    patches
}

struct WidgetEntry {
    key: String,
    node: Node,
    widget: Box<dyn Widget>,
}

/// 可增量更新的 Widget 树。
///
/// `apply` 只替换 `Update` / `Add` 对应的节点；其余 `Box<dyn Widget>` 原地保留，
/// 因此指针（对象地址）不变，满足 D38 验收。
pub struct WidgetTree {
    root_props: Props,
    entries: Vec<WidgetEntry>,
}

impl WidgetTree {
    pub fn from_schema(schema: &UISchema) -> Result<Self, SchemaError> {
        let mut entries = Vec::with_capacity(schema.content.len());
        for (i, node) in schema.content.iter().enumerate() {
            entries.push(WidgetEntry {
                key: node_key(node, i),
                node: node.clone(),
                widget: SchemaCompiler::compile_node(node)?,
            });
        }
        Ok(Self {
            root_props: schema.root_props.clone(),
            entries,
        })
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn keys(&self) -> Vec<&str> {
        self.entries.iter().map(|e| e.key.as_str()).collect()
    }

    pub fn node(&self, key: &str) -> Option<&Node> {
        self.entries.iter().find(|e| e.key == key).map(|e| &e.node)
    }

    pub fn root_props(&self) -> &Props {
        &self.root_props
    }

    /// 控件对象地址，用于 HMR 测试断言“未变子树没有重建”。
    pub fn widget_addr(&self, key: &str) -> Option<usize> {
        self.entries
            .iter()
            .find(|e| e.key == key)
            .map(|e| e.widget.as_ref() as *const dyn Widget as *const () as usize)
    }

    pub fn paint(&self, canvas: &mut Canvas2D, text: &dyn TextSystem) {
        for entry in &self.entries {
            entry.widget.paint(canvas, text);
        }
    }

    /// 把当前运行态按稳定 key 存入 store（只保存有状态控件）。
    pub fn capture_state(&self, store: &mut StateStore) {
        for entry in &self.entries {
            if let Some(state) = entry.widget.state_snapshot() {
                store.save(entry.key.clone(), state);
            }
        }
    }

    /// 按 key 从 store 回填运行态；类型不匹配由控件自行忽略。
    pub fn restore_state(&mut self, store: &StateStore) {
        for entry in &mut self.entries {
            if let Some(state) = store.load(&entry.key) {
                entry.widget.restore_state(state);
            }
        }
    }

    /// 清理已被删除节点的孤儿状态。
    pub fn prune_state(&self, store: &mut StateStore) {
        store.retain_ids(self.keys());
    }

    /// 读取单个控件的当前运行态（测试与宿主读写用）。
    pub fn widget_state(&self, key: &str) -> Option<WidgetState> {
        self.entries
            .iter()
            .find(|entry| entry.key == key)
            .and_then(|entry| entry.widget.state_snapshot())
    }

    /// 直接设置单个控件的运行态；key 不存在返回 `false`。
    pub fn set_widget_state(&mut self, key: &str, state: &WidgetState) -> bool {
        let Some(entry) = self.entries.iter_mut().find(|entry| entry.key == key) else {
            return false;
        };
        entry.widget.restore_state(state);
        true
    }

    /// 应用一批补丁。`Update` 只重建目标节点，其余节点保持不变。
    pub fn apply(&mut self, patches: &[Patch]) -> Result<(), SchemaError> {
        for patch in patches {
            self.apply_one(patch)?;
        }
        Ok(())
    }

    fn apply_one(&mut self, patch: &Patch) -> Result<(), SchemaError> {
        match patch {
            Patch::Reset { schema } => {
                *self = Self::from_schema(schema)?;
            }
            Patch::SetProp { path, key, value } => {
                if path == "$root" {
                    self.root_props.values.insert(key.clone(), value.clone());
                }
            }
            Patch::RemoveProp { path, key } => {
                if path == "$root" {
                    self.root_props.values.remove(key);
                }
            }
            Patch::Add { path, index, node } => {
                let key = key_from_path(path)?.to_string();
                if self.entries.iter().any(|e| e.key == key) {
                    return Err(SchemaError::InvalidPatch(format!("节点已存在：{key}")));
                }
                let widget = SchemaCompiler::compile_node(node)?;
                let at = (*index).min(self.entries.len());
                self.entries.insert(
                    at,
                    WidgetEntry {
                        key,
                        node: node.clone(),
                        widget,
                    },
                );
            }
            Patch::Remove { path } => {
                let key = key_from_path(path)?;
                let Some(pos) = self.entries.iter().position(|e| e.key == key) else {
                    return Err(SchemaError::InvalidPatch(format!("节点不存在：{key}")));
                };
                self.entries.remove(pos);
            }
            Patch::Update { path, node } => {
                let key = key_from_path(path)?;
                let widget = SchemaCompiler::compile_node(node)?;
                let Some(entry) = self.entries.iter_mut().find(|e| e.key == key) else {
                    return Err(SchemaError::InvalidPatch(format!("节点不存在：{key}")));
                };
                // 只替换这一个 entry 的 widget，其余对象地址不变。
                entry.node = node.clone();
                entry.widget = widget;
            }
            Patch::Reorder { order } => {
                if order.len() != self.entries.len() {
                    return Err(SchemaError::InvalidPatch("Reorder 长度不一致".into()));
                }
                let rank: HashMap<&str, usize> = order
                    .iter()
                    .enumerate()
                    .map(|(i, k)| (k.as_str(), i))
                    .collect();
                if let Some(missing) = self
                    .entries
                    .iter()
                    .find(|e| !rank.contains_key(e.key.as_str()))
                {
                    return Err(SchemaError::InvalidPatch(format!(
                        "Reorder 缺少 {}",
                        missing.key
                    )));
                }
                self.entries.sort_by_key(|e| rank[e.key.as_str()]);
            }
        }
        Ok(())
    }
}

/// 单补丁便捷入口（保留计划文档中的函数名）。
pub fn apply_patch(tree: &mut WidgetTree, patch: &Patch) -> Result<(), SchemaError> {
    tree.apply_one(patch)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::Rect;
    use crate::schema::parse_yhs;
    use crate::widget::ButtonState;

    fn schema(src: &str) -> UISchema {
        parse_yhs(src).expect("测试 schema 必须合法")
    }

    const STATE_OLD: &str = r##"{"version":1,"content":[
        {"type":"Button","id":"a","props":{"label":"A"}},
        {"type":"SelectionRect","id":"sel","props":{"x":10,"y":10,"w":20,"h":20,"borderColor":"#3399ffff"}},
        {"type":"Toolbar","id":"tb","props":{"items":["rect","arrow"],"width":220,"height":44}}
    ]}"##;

    #[test]
    fn capture_and_restore_state_by_id() {
        let old = schema(STATE_OLD);
        let mut tree = WidgetTree::from_schema(&old).expect("tree");

        let selection = Rect::new(40.0, 30.0, 200.0, 120.0);
        assert!(tree.set_widget_state("sel", &WidgetState::Selection(selection)));
        assert!(tree.set_widget_state("a", &WidgetState::Button(ButtonState::Pressed)));
        assert!(tree.set_widget_state(
            "tb",
            &WidgetState::Toolbar(vec![
                ("rect".into(), ButtonState::Hovered),
                ("arrow".into(), ButtonState::Normal),
            ])
        ));

        let mut store = StateStore::new();
        tree.capture_state(&mut store);
        assert_eq!(store.len(), 3, "三个有状态控件都应入 store");

        // schema 全改一遍，强制三个节点都重建。
        let new = schema(
            r##"{"version":1,"content":[
                {"type":"Button","id":"a","props":{"label":"A2"}},
                {"type":"SelectionRect","id":"sel","props":{"x":0,"y":0,"w":1,"h":1,"borderColor":"#ff0000ff"}},
                {"type":"Toolbar","id":"tb","props":{"items":["rect","arrow"],"width":240,"height":48}}
            ]}"##,
        );
        tree.apply(&diff_schema(&old, &new)).expect("apply");
        tree.restore_state(&store);

        assert_eq!(
            tree.widget_state("sel"),
            Some(WidgetState::Selection(selection)),
            "选区坐标必须热替换后保留"
        );
        assert_eq!(
            tree.widget_state("a"),
            Some(WidgetState::Button(ButtonState::Pressed)),
            "按钮按下态必须保留"
        );
        assert_eq!(
            tree.widget_state("tb"),
            Some(WidgetState::Toolbar(vec![
                ("rect".into(), ButtonState::Hovered),
                ("arrow".into(), ButtonState::Normal),
            ])),
            "工具栏内按钮状态必须按 item id 保留"
        );
    }

    #[test]
    fn prune_state_drops_removed_nodes() {
        let old = schema(STATE_OLD);
        let mut tree = WidgetTree::from_schema(&old).expect("tree");
        let mut store = StateStore::new();
        tree.capture_state(&mut store);
        assert!(store.contains("a"));

        let new = schema(
            r##"{"version":1,"content":[
                {"type":"SelectionRect","id":"sel","props":{"x":10,"y":10,"w":20,"h":20}},
                {"type":"Toolbar","id":"tb","props":{"items":["rect","arrow"]}}
            ]}"##,
        );
        tree.apply(&diff_schema(&old, &new)).expect("apply");
        tree.prune_state(&mut store);
        assert!(!store.contains("a"), "删除节点的状态应清理");
        assert!(store.contains("sel"));
        assert!(store.contains("tb"));
    }

    #[test]
    fn state_store_roundtrip_by_id() {
        let mut store = StateStore::default();
        store.save("mybutton", WidgetState::Text("pressed".into()));
        assert_eq!(
            store.load("mybutton"),
            Some(&WidgetState::Text("pressed".into()))
        );
        assert_eq!(store.load("missing"), None);
    }

    #[test]
    fn diff_root_props() {
        let old =
            schema(r##"{"version":1,"content":[],"root":{"props":{"background":"#000000ff"}}}"##);
        let new =
            schema(r##"{"version":1,"content":[],"root":{"props":{"background":"#ffffffff"}}}"##);
        let patches = diff_schema(&old, &new);
        assert_eq!(patches.len(), 1);
        assert!(matches!(&patches[0], Patch::SetProp { key, .. } if key == "background"));
    }

    #[test]
    fn diff_add_remove_update() {
        let old = schema(
            r#"{"version":1,"content":[
                {"type":"Button","id":"a","props":{"label":"A"}},
                {"type":"TextMark","id":"b","props":{"content":"B"}}
            ]}"#,
        );
        let new = schema(
            r#"{"version":1,"content":[
                {"type":"Button","id":"a","props":{"label":"A2"}},
                {"type":"Circle","id":"c","props":{"radius":10}}
            ]}"#,
        );
        let patches = diff_schema(&old, &new);

        assert!(patches
            .iter()
            .any(|p| matches!(p, Patch::Update { path, .. } if path == "content/a")));
        assert!(patches
            .iter()
            .any(|p| matches!(p, Patch::Remove { path } if path == "content/b")));
        assert!(patches
            .iter()
            .any(|p| matches!(p, Patch::Add { path, .. } if path == "content/c")));
        assert!(!patches.iter().any(|p| matches!(p, Patch::SetProp { .. })));
    }

    #[test]
    fn diff_no_changes_is_empty() {
        let s =
            schema(r#"{"version":1,"content":[{"type":"Button","id":"a","props":{"label":"A"}}]}"#);
        assert!(diff_schema(&s, &s).is_empty());
    }

    #[test]
    fn diff_version_change_resets() {
        let old = schema(r#"{"version":1,"content":[]}"#);
        let new = schema(r#"{"version":1,"content":[]}"#);
        // 手工改版本号模拟未来 Schema v2。
        let mut v2 = new.clone();
        v2.version = 2;
        let patches = diff_schema(&old, &v2);
        assert!(matches!(patches.as_slice(), [Patch::Reset { .. }]));
    }

    #[test]
    fn apply_only_rebuilds_changed_widget() {
        let old = schema(
            r#"{"version":1,"content":[
                {"type":"Button","id":"a","props":{"label":"A"}},
                {"type":"TextMark","id":"b","props":{"content":"B"}},
                {"type":"Circle","id":"c","props":{"radius":10}}
            ]}"#,
        );
        let new = schema(
            r#"{"version":1,"content":[
                {"type":"Button","id":"a","props":{"label":"A2"}},
                {"type":"TextMark","id":"b","props":{"content":"B"}},
                {"type":"Circle","id":"c","props":{"radius":10}}
            ]}"#,
        );
        let mut tree = WidgetTree::from_schema(&old).expect("tree");
        let addr_a = tree.widget_addr("a").unwrap();
        let addr_b = tree.widget_addr("b").unwrap();
        let addr_c = tree.widget_addr("c").unwrap();

        let patches = diff_schema(&old, &new);
        tree.apply(&patches).expect("apply");

        assert_ne!(tree.widget_addr("a"), Some(addr_a), "变更节点应重建");
        assert_eq!(tree.widget_addr("b"), Some(addr_b), "未变节点指针必须保持");
        assert_eq!(tree.widget_addr("c"), Some(addr_c), "未变节点指针必须保持");
        assert_eq!(tree.keys(), vec!["a", "b", "c"]);
    }

    #[test]
    fn apply_add_remove_and_reorder() {
        let old = schema(
            r#"{"version":1,"content":[
                {"type":"Button","id":"a","props":{"label":"A"}},
                {"type":"Button","id":"b","props":{"label":"B"}}
            ]}"#,
        );
        let new = schema(
            r#"{"version":1,"content":[
                {"type":"Button","id":"b","props":{"label":"B"}},
                {"type":"Button","id":"a","props":{"label":"A"}},
                {"type":"Button","id":"c","props":{"label":"C"}}
            ]}"#,
        );
        let mut tree = WidgetTree::from_schema(&old).expect("tree");
        let addr_b = tree.widget_addr("b").unwrap();

        let patches = diff_schema(&old, &new);
        tree.apply(&patches).expect("apply");
        assert_eq!(tree.keys(), vec!["b", "a", "c"]);
        assert_eq!(tree.widget_addr("b"), Some(addr_b), "重排不应重建未变节点");

        // 再应用一次“删除 a”的补丁。
        let final_schema = schema(
            r#"{"version":1,"content":[
                {"type":"Button","id":"b","props":{"label":"B"}},
                {"type":"Button","id":"c","props":{"label":"C"}}
            ]}"#,
        );
        let patches = diff_schema(&new, &final_schema);
        tree.apply(&patches).expect("apply remove");
        assert_eq!(tree.keys(), vec!["b", "c"]);
    }

    #[test]
    fn apply_reset_rebuilds_tree() {
        let old =
            schema(r#"{"version":1,"content":[{"type":"Button","id":"a","props":{"label":"A"}}]}"#);
        let mut new = old.clone();
        new.version = 2;
        let mut tree = WidgetTree::from_schema(&old).unwrap();
        tree.apply(&diff_schema(&old, &new)).expect("reset");
        assert_eq!(tree.len(), 1);
        assert_eq!(tree.keys(), vec!["a"]);
    }

    #[test]
    fn update_replaces_node_data() {
        let old =
            schema(r#"{"version":1,"content":[{"type":"Button","id":"a","props":{"label":"A"}}]}"#);
        let new =
            schema(r#"{"version":1,"content":[{"type":"Button","id":"a","props":{"label":"B"}}]}"#);
        let mut tree = WidgetTree::from_schema(&old).unwrap();
        tree.apply(&diff_schema(&old, &new)).unwrap();
        assert_eq!(
            tree.node("a").unwrap().props.string("label", ""),
            "B",
            "节点数据应同步更新"
        );
    }
}

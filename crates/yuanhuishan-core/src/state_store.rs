//! HMR 状态仓库（D41/D42）：按稳定 `WidgetId` 保存控件运行态，热替换后回填。
//!
//! 仓库本身是纯数据结构，不认识窗口/引擎；控件通过 [`crate::widget::Widget`] 的
//! `state_snapshot` / `restore_state` 两个默认方法接入，未实现的控件自然无状态。
//!
//! 约定：
//! - key 必须是 `.yhs` 里的稳定 `id`（无 id 的节点不保留状态）；
//! - 节点被删除后调用 [`StateStore::retain_ids`] 清理孤儿状态；
//! - `Text` 变体预留给未来的输入框控件（当前控件集没有可编辑文本）。

use std::collections::{HashMap, HashSet};

use crate::geom::Rect;
use crate::widget::ButtonState;

/// 一份控件运行态快照。
#[derive(Debug, Clone, PartialEq)]
pub enum WidgetState {
    /// 单个按钮的悬停/按下态。
    Button(ButtonState),
    /// 工具栏内各按钮的状态（按 item id 保存，允许重排后回填）。
    Toolbar(Vec<(String, ButtonState)>),
    /// 选区坐标：用户拖出来的矩形，热替换后不应被 schema 默认值覆盖。
    Selection(Rect),
    /// 文本内容：预留给输入框类控件。
    Text(String),
}

/// 按 id 索引的全局状态仓库。
#[derive(Debug, Clone, Default)]
pub struct StateStore {
    states: HashMap<String, WidgetState>,
}

impl StateStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// 保存（或覆盖）一个控件的状态，返回旧值。
    pub fn save(&mut self, id: impl Into<String>, state: WidgetState) -> Option<WidgetState> {
        self.states.insert(id.into(), state)
    }

    pub fn load(&self, id: &str) -> Option<&WidgetState> {
        self.states.get(id)
    }

    pub fn contains(&self, id: &str) -> bool {
        self.states.contains_key(id)
    }

    pub fn remove(&mut self, id: &str) -> Option<WidgetState> {
        self.states.remove(id)
    }

    pub fn len(&self) -> usize {
        self.states.len()
    }

    pub fn is_empty(&self) -> bool {
        self.states.is_empty()
    }

    pub fn clear(&mut self) {
        self.states.clear();
    }

    /// 只保留仍存在于界面树中的 id（删除节点后清理孤儿状态）。
    pub fn retain_ids<'a>(&mut self, ids: impl IntoIterator<Item = &'a str>) {
        let keep: HashSet<&str> = ids.into_iter().collect();
        self.states.retain(|id, _| keep.contains(id.as_str()));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_and_load_typed_state_by_id() {
        let mut store = StateStore::default();
        assert!(store.is_empty());

        let rect = Rect::new(10.0, 20.0, 100.0, 60.0);
        assert_eq!(
            store.save("sel", WidgetState::Selection(rect)),
            None,
            "首次保存没有旧值"
        );
        assert_eq!(store.save("input", WidgetState::Text("你好".into())), None);
        store.save("btn", WidgetState::Button(ButtonState::Pressed));

        assert_eq!(store.load("sel"), Some(&WidgetState::Selection(rect)));
        assert_eq!(store.load("input"), Some(&WidgetState::Text("你好".into())));
        assert!(store.contains("btn"));
        assert_eq!(store.len(), 3);
    }

    #[test]
    fn overwrite_returns_old_and_remove_clears() {
        let mut store = StateStore::new();
        store.save("btn", WidgetState::Button(ButtonState::Normal));
        let old = store.save("btn", WidgetState::Button(ButtonState::Hovered));
        assert_eq!(old, Some(WidgetState::Button(ButtonState::Normal)));
        assert_eq!(
            store.load("btn"),
            Some(&WidgetState::Button(ButtonState::Hovered))
        );

        assert_eq!(
            store.remove("btn"),
            Some(WidgetState::Button(ButtonState::Hovered))
        );
        assert!(!store.contains("btn"));
    }

    #[test]
    fn retain_ids_drops_orphans() {
        let mut store = StateStore::new();
        store.save("keep", WidgetState::Text("a".into()));
        store.save("gone", WidgetState::Text("b".into()));
        store.save("also-keep", WidgetState::Text("c".into()));

        store.retain_ids(["keep", "also-keep"]);
        assert_eq!(store.len(), 2);
        assert!(store.contains("keep"));
        assert!(store.contains("also-keep"));
        assert!(!store.contains("gone"));
    }
}

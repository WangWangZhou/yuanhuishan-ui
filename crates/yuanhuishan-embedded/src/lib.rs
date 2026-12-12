//! yuanhuishan-embedded —— 占位 crate（对应节点启动前不写实现，见计划文档 §7）。
//!
//! 存在意义：让 workspace `cargo metadata` 能解析通过，不出现"无 target"错误。
//! 启动该节点时，把本文件内容替换为真实实现并在 Cargo.toml 补依赖。

#![allow(unused_variables, dead_code)]

/// 占位标记：该 crate 尚未实现。调用即说明节点未启动却被误用。
pub const PLACEHOLDER: &str = "yuanhuishan-embedded is a placeholder crate";

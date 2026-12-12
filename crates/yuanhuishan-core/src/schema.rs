//! `.yhs` (yuanhuishan Scene) 声明式 UI 描述文件的解析与编译。
//!
//! 定位见《开发文档》§3：yuanhuishan-UI 用 `.yhs` 作为声明式格式，
//! 它是低代码设计器（Puck）与 Rust 运行时之间的唯一契约。
//!
//! 示例 mybutton.yhs:
//! ```json
//! {
//!   "version": 1,
//!   "root": { "props": { "background": "#1e1e1eff" } },
//!   "content": [
//!     { "type": "Button", "id": "mybutton",
//!       "props": { "label": "保存", "width": 80, "height": 28, "radius": 6 } }
//!   ]
//! }
//! ```

use crate::color::Rgba;
use crate::widget::{Button, Overlay, SelectionRect, TextMark, Widget};

/// 组件白名单：与 Puck 的 config.components 由同一份 components.json 生成（开发文档 §8.3 纪律 3）。
/// 这里手工列出，实际项目应由 build.rs 从 components.json 生成，杜绝“前端能拖、后端不认”。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetKind {
    Overlay,
    SelectionRect,
    Button,
    TextMark,
}

impl WidgetKind {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "Overlay" => Some(Self::Overlay),
            "SelectionRect" => Some(Self::SelectionRect),
            "Button" => Some(Self::Button),
            "TextMark" => Some(Self::TextMark),
            _ => None,
        }
    }
}

/// 解析错误：缺字段 / 未知 type / 版本不符都要显式报错（`测试文档` §2）。
#[derive(Debug)]
pub enum SchemaError {
    UnsupportedVersion(u32),
    UnknownWidget(String),
    InvalidColor(String),
}

/// 一个 `.yhs` 节点（编译前的中间形态）。
#[derive(Debug, Clone)]
pub struct Node {
    pub kind: WidgetKind,
    pub id: Option<String>,
    pub props: Props,
}

#[derive(Debug, Clone, Default)]
pub struct Props {
    pub values: std::collections::HashMap<String, PropValue>,
}

#[derive(Debug, Clone)]
pub enum PropValue {
    Str(String),
    Num(f32),
    Bool(bool),
    Color(Rgba),
}

impl Props {
    pub fn get(&self, k: &str) -> Option<&PropValue> {
        self.values.get(k)
    }
    pub fn num(&self, k: &str, default: f32) -> f32 {
        match self.values.get(k) {
            Some(PropValue::Num(v)) => *v,
            _ => default,
        }
    }
    pub fn string(&self, k: &str, default: &str) -> String {
        match self.values.get(k) {
            Some(PropValue::Str(v)) => v.clone(),
            _ => default.to_string(),
        }
    }
    pub fn color(&self, k: &str, default: Rgba) -> Rgba {
        match self.values.get(k) {
            Some(PropValue::Color(v)) => *v,
            _ => default,
        }
    }
}

/// 解析后的 `.yhs` 文档（版本号 + 根节点列表）。
#[derive(Debug, Clone)]
pub struct UISchema {
    pub version: u32,
    pub root_props: Props,
    pub content: Vec<Node>,
}

/// 解析 `.yhs` 文本。真实实现用 serde_json；此处给出结构与校验骨架。
pub fn parse_yhs(src: &str) -> Result<UISchema, SchemaError> {
    let v: serde_json::Value =
        serde_json::from_str(src).map_err(|_| SchemaError::InvalidColor("<json>".into()))?;
    let version = v.get("version").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
    if version != 1 {
        return Err(SchemaError::UnsupportedVersion(version));
    }
    let root_props = parse_props(v.get("root").and_then(|r| r.get("props")));
    let mut content = Vec::new();
    if let Some(arr) = v.get("content").and_then(|c| c.as_array()) {
        for item in arr {
            let ty = item
                .get("type")
                .and_then(|t| t.as_str())
                .ok_or_else(|| SchemaError::UnknownWidget("<missing>".into()))?;
            let kind = WidgetKind::parse(ty).ok_or_else(|| SchemaError::UnknownWidget(ty.into()))?;
            let id = item.get("id").and_then(|i| i.as_str()).map(|s| s.to_string());
            let props = parse_props(item.get("props"));
            content.push(Node { kind, id, props });
        }
    }
    Ok(UISchema { version, root_props, content })
}

fn parse_props(p: Option<&serde_json::Value>) -> Props {
    let mut out = Props::default();
    if let Some(obj) = p.and_then(|x| x.as_object()) {
        for (k, v) in obj {
            let pv = match v {
                serde_json::Value::String(s) => {
                    if let Some(hex) = s.strip_prefix('#') {
                        parse_hex_color(hex)
                            .map(PropValue::Color)
                            .unwrap_or(PropValue::Str(s.clone()))
                    } else {
                        PropValue::Str(s.clone())
                    }
                }
                serde_json::Value::Number(n) => PropValue::Num(n.as_f32().unwrap_or(0.0)),
                serde_json::Value::Bool(b) => PropValue::Bool(*b),
                _ => continue,
            };
            out.values.insert(k.clone(), pv);
        }
    }
    out
}

fn parse_hex_color(hex: &str) -> Option<Rgba> {
    let b = u32::from_str_radix(hex, 16).ok()?;
    if hex.len() == 8 {
        let r = ((b >> 24) & 0xFF) as u8;
        let g = ((b >> 16) & 0xFF) as u8;
        let bl = ((b >> 8) & 0xFF) as u8;
        let a = (b & 0xFF) as u8;
        Some(Rgba::new(r, g, bl, a))
    } else if hex.len() == 6 {
        let r = ((b >> 16) & 0xFF) as u8;
        let g = ((b >> 8) & 0xFF) as u8;
        let bl = (b & 0xFF) as u8;
        Some(Rgba::new(r, g, bl, 255))
    } else {
        None
    }
}

/// 把 `.yhs` 编译成 Widget 树。纯逻辑，可在无 Win32 环境下单测。
pub struct SchemaCompiler;

impl SchemaCompiler {
    pub fn compile(schema: &UISchema) -> Result<Vec<Box<dyn Widget>>, SchemaError> {
        let mut out: Vec<Box<dyn Widget>> = Vec::new();
        for node in &schema.content {
            let w: Box<dyn Widget> = match node.kind {
                WidgetKind::Overlay => Box::new(Overlay {
                    color: node.props.color("background", Rgba::new(0x1e, 0x1e, 0x1e, 0xff)),
                }),
                WidgetKind::SelectionRect => Box::new(SelectionRect {
                    x: node.props.num("x", 0.0),
                    y: node.props.num("y", 0.0),
                    w: node.props.num("w", 0.0),
                    h: node.props.num("h", 0.0),
                    border: node.props.color("borderColor", Rgba::new(0x33, 0x99, 0xff, 0xff)),
                    dashed: matches!(node.props.get("dashed"), Some(PropValue::Bool(true))),
                }),
                WidgetKind::Button => Box::new(Button {
                    label: node.props.string("label", "Button"),
                    x: node.props.num("x", 0.0),
                    y: node.props.num("y", 0.0),
                    w: node.props.num("width", 80.0),
                    h: node.props.num("height", 28.0),
                    bg: node.props.color("bg", Rgba::new(0x2d, 0x2d, 0x2d, 0xff)),
                    fg: node.props.color("fg", Rgba::new(0xff, 0xff, 0xff, 0xff)),
                    radius: node.props.num("radius", 6.0),
                }),
                WidgetKind::TextMark => Box::new(TextMark {
                    content: node.props.string("content", ""),
                    x: node.props.num("x", 0.0),
                    y: node.props.num("y", 0.0),
                    color: node.props.color("color", Rgba::new(0xff, 0xff, 0xff, 0xff)),
                }),
            };
            out.push(w);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_mybutton_yhs() {
        let src = include_str!("../tests/fixtures/mybutton.yhs");
        let schema = parse_yhs(src).expect("parse ok");
        assert_eq!(schema.version, 1);
        let tree = SchemaCompiler::compile(&schema).expect("compile ok");
        assert_eq!(tree.len(), 1);
    }

    #[test]
    fn unknown_widget_rejected() {
        let src = r#"{ "version": 1, "content": [ { "type": "Nope" } ] }"#;
        assert!(matches!(parse_yhs(src), Err(SchemaError::UnknownWidget(_))));
    }

    #[test]
    fn bad_version_rejected() {
        let src = r#"{ "version": 99, "content": [] }"#;
        assert!(matches!(parse_yhs(src), Err(SchemaError::UnsupportedVersion(99))));
    }
}

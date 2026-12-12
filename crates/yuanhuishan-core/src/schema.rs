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
//!
//! ★ 零依赖约束：core 的 `[dependencies]` 必须为空，因此这里内置一个
//!   够用的 JSON 子集解析器，而不是引 serde_json。W6/D26 若需要更完整的
//!   语法支持，再在「不破坏 core 零依赖」的前提下换实现。

use crate::color::Rgba;
use crate::widget::{
    ArrowMark, Button, ButtonState, CircleMark, Overlay, RectMark, SelectionRect, TextMark,
    Toolbar, Widget, MARK_COLOR, MARK_WIDTH,
};

/// 组件白名单：与 Puck 的 config.components 由同一份 components.json 生成（开发文档 §8.3 纪律 3）。
/// 这里手工列出，实际项目应由 build.rs 从 components.json 生成，杜绝“前端能拖、后端不认”。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WidgetKind {
    Overlay,
    SelectionRect,
    Button,
    TextMark,
    Toolbar,
    Rect,
    Circle,
    Arrow,
}

impl WidgetKind {
    pub fn parse(s: &str) -> Option<Self> {
        match s {
            "Overlay" => Some(Self::Overlay),
            "SelectionRect" => Some(Self::SelectionRect),
            "Button" => Some(Self::Button),
            "TextMark" => Some(Self::TextMark),
            "Toolbar" => Some(Self::Toolbar),
            "Rect" => Some(Self::Rect),
            "Circle" => Some(Self::Circle),
            "Arrow" => Some(Self::Arrow),
            _ => None,
        }
    }

    /// 写回 `.yhs` 时的规范名称（round-trip 必须稳定）。
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Overlay => "Overlay",
            Self::SelectionRect => "SelectionRect",
            Self::Button => "Button",
            Self::TextMark => "TextMark",
            Self::Toolbar => "Toolbar",
            Self::Rect => "Rect",
            Self::Circle => "Circle",
            Self::Arrow => "Arrow",
        }
    }
}

/// 解析错误：缺字段 / 未知 type / 版本不符 / id 重复都要显式报错（`测试文档` §2）。
#[derive(Debug, PartialEq)]
pub enum SchemaError {
    UnsupportedVersion(u32),
    UnknownWidget(String),
    InvalidColor(String),
    DuplicateId(String),
    JsonSyntax(String),
}

/// 一个 `.yhs` 节点（编译前的中间形态）。
#[derive(Debug, Clone)]
pub struct Node {
    pub kind: WidgetKind,
    pub id: Option<String>,
    pub props: Props,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Props {
    pub values: std::collections::HashMap<String, PropValue>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PropValue {
    Str(String),
    Num(f32),
    Bool(bool),
    Color(Rgba),
    /// 字符串数组（Toolbar 的 `items` 等）。
    List(Vec<String>),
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
    pub fn strings(&self, k: &str) -> Vec<String> {
        match self.values.get(k) {
            Some(PropValue::List(v)) => v.clone(),
            _ => Vec::new(),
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
#[derive(Debug, Clone, PartialEq)]
pub struct UISchema {
    pub version: u32,
    pub root_props: Props,
    pub content: Vec<Node>,
}

impl PartialEq for Node {
    fn eq(&self, other: &Self) -> bool {
        self.kind == other.kind && self.id == other.id && self.props == other.props
    }
}

/// 解析 `.yhs` 文本。语法是 JSON 子集，校验版本号与组件白名单。
pub fn parse_yhs(src: &str) -> Result<UISchema, SchemaError> {
    let v = json::parse(src).map_err(SchemaError::JsonSyntax)?;
    let version = v.get("version").and_then(json::Json::as_u32).unwrap_or(0);
    if version != 1 {
        return Err(SchemaError::UnsupportedVersion(version));
    }
    let root_props = parse_props(v.get("root").and_then(|r| r.get("props")));
    let mut content = Vec::new();
    if let Some(arr) = v.get("content").and_then(json::Json::as_array) {
        for item in arr {
            let ty = item
                .get("type")
                .and_then(json::Json::as_str)
                .ok_or_else(|| SchemaError::UnknownWidget("<missing>".into()))?;
            let kind =
                WidgetKind::parse(ty).ok_or_else(|| SchemaError::UnknownWidget(ty.into()))?;
            let id = item
                .get("id")
                .and_then(json::Json::as_str)
                .map(|s| s.to_string());
            let props = parse_props(item.get("props"));
            content.push(Node { kind, id, props });
        }
    }

    // id 唯一性：HMR 状态回填按稳定 id 索引，重复 id 必须显式拒绝。
    let mut seen = std::collections::HashSet::new();
    for node in &content {
        if let Some(id) = &node.id {
            if !seen.insert(id.as_str()) {
                return Err(SchemaError::DuplicateId(id.clone()));
            }
        }
    }

    Ok(UISchema {
        version,
        root_props,
        content,
    })
}

fn parse_props(p: Option<&json::Json>) -> Props {
    let mut out = Props::default();
    if let Some(obj) = p.and_then(json::Json::as_object) {
        for (k, v) in obj {
            let pv = match v {
                json::Json::Str(s) => {
                    if let Some(hex) = s.strip_prefix('#') {
                        parse_hex_color(hex)
                            .map(PropValue::Color)
                            .unwrap_or_else(|| PropValue::Str(s.clone()))
                    } else {
                        PropValue::Str(s.clone())
                    }
                }
                json::Json::Num(n) => PropValue::Num(*n as f32),
                json::Json::Bool(b) => PropValue::Bool(*b),
                json::Json::Array(items) => {
                    // 当前只支持字符串数组（Toolbar items）；其它数组留给后续 Schema 版本。
                    let list: Option<Vec<String>> = items
                        .iter()
                        .map(|v| v.as_str().map(str::to_string))
                        .collect();
                    match list {
                        Some(v) => PropValue::List(v),
                        None => continue,
                    }
                }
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
                    color: node
                        .props
                        .color("background", Rgba::new(0x1e, 0x1e, 0x1e, 0xff)),
                }),
                WidgetKind::SelectionRect => Box::new(SelectionRect {
                    x: node.props.num("x", 0.0),
                    y: node.props.num("y", 0.0),
                    w: node.props.num("w", 0.0),
                    h: node.props.num("h", 0.0),
                    border: node
                        .props
                        .color("borderColor", Rgba::new(0x33, 0x99, 0xff, 0xff)),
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
                    state: ButtonState::Normal,
                }),
                WidgetKind::TextMark => Box::new(TextMark {
                    content: node.props.string("content", ""),
                    x: node.props.num("x", 0.0),
                    y: node.props.num("y", 0.0),
                    color: node.props.color("color", Rgba::new(0xff, 0xff, 0xff, 0xff)),
                }),
                WidgetKind::Toolbar => {
                    let items = node.props.strings("items");
                    let padding = node.props.num("padding", 8.0);
                    let gap = node.props.num("gap", 8.0);
                    let item_w = node.props.num("itemWidth", 96.0);
                    let h = node.props.num("height", 64.0);
                    let natural_w = 2.0 * padding
                        + items.len() as f32 * item_w
                        + items.len().saturating_sub(1) as f32 * gap;
                    let w = node.props.num("width", natural_w.max(1.0));
                    let mut toolbar = Toolbar::new(
                        node.props.num("x", 0.0),
                        node.props.num("y", 0.0),
                        w,
                        h,
                        node.props.num("radius", 12.0),
                        node.props.color("bg", Rgba::new(0x2a, 0x2a, 0x2a, 0xff)),
                    );
                    for id in items {
                        toolbar = toolbar.with_button(id.clone(), id, item_w);
                    }
                    toolbar.layout_row(padding, gap);
                    Box::new(toolbar)
                }
                WidgetKind::Rect => {
                    let mut mark = RectMark::new(
                        node.props.num("x", 0.0),
                        node.props.num("y", 0.0),
                        node.props.num("w", 0.0),
                        node.props.num("h", 0.0),
                    );
                    mark.color = node.props.color("color", MARK_COLOR);
                    mark.width = node.props.num("strokeWidth", MARK_WIDTH);
                    Box::new(mark)
                }
                WidgetKind::Circle => {
                    let mut mark = CircleMark::new(
                        node.props.num("cx", 0.0),
                        node.props.num("cy", 0.0),
                        node.props.num("radius", 40.0),
                    );
                    mark.color = node.props.color("color", MARK_COLOR);
                    mark.width = node.props.num("strokeWidth", MARK_WIDTH);
                    Box::new(mark)
                }
                WidgetKind::Arrow => {
                    let mut mark = ArrowMark::new(
                        node.props.num("x1", 0.0),
                        node.props.num("y1", 0.0),
                        node.props.num("x2", 0.0),
                        node.props.num("y2", 0.0),
                    );
                    mark.color = node.props.color("color", MARK_COLOR);
                    mark.width = node.props.num("strokeWidth", MARK_WIDTH);
                    mark.head = node.props.num("head", 14.0);
                    Box::new(mark)
                }
            };
            out.push(w);
        }
        Ok(out)
    }
}

/// 把 `UISchema` 写回 `.yhs` 文本。
///
/// round-trip 契约：`parse_yhs(&to_yhs(&s))? == s`。
/// 属性按 key 排序输出，保证同一份 schema 每次写出的字节一致（便于 HMR diff）。
pub fn to_yhs(schema: &UISchema) -> String {
    let mut out = String::new();
    out.push_str("{\n");
    out.push_str(&format!("  \"version\": {},\n", schema.version));
    out.push_str("  \"root\": { \"props\": ");
    out.push_str(&props_json(&schema.root_props));
    out.push_str(" },\n");

    if schema.content.is_empty() {
        out.push_str("  \"content\": []\n}\n");
        return out;
    }

    out.push_str("  \"content\": [\n");
    for (i, node) in schema.content.iter().enumerate() {
        out.push_str("    { \"type\": ");
        out.push_str(&json_string(node.kind.as_str()));
        if let Some(id) = &node.id {
            out.push_str(", \"id\": ");
            out.push_str(&json_string(id));
        }
        out.push_str(", \"props\": ");
        out.push_str(&props_json(&node.props));
        out.push_str(" }");
        if i + 1 < schema.content.len() {
            out.push(',');
        }
        out.push('\n');
    }
    out.push_str("  ]\n}\n");
    out
}

fn props_json(props: &Props) -> String {
    let mut keys: Vec<&String> = props.values.keys().collect();
    keys.sort();
    let entries: Vec<String> = keys
        .into_iter()
        .map(|k| format!("{}: {}", json_string(k), prop_json(&props.values[k])))
        .collect();
    format!("{{{}}}", entries.join(", "))
}

fn prop_json(v: &PropValue) -> String {
    match v {
        PropValue::Str(s) => json_string(s),
        PropValue::Num(n) => num_json(*n),
        PropValue::Bool(b) => b.to_string(),
        PropValue::Color(c) => {
            json_string(&format!("#{:02x}{:02x}{:02x}{:02x}", c.r, c.g, c.b, c.a))
        }
        PropValue::List(items) => {
            let values: Vec<String> = items.iter().map(|s| json_string(s)).collect();
            format!("[{}]", values.join(", "))
        }
    }
}

fn num_json(v: f32) -> String {
    if v == 0.0 {
        // 同时吃掉 -0.0
        return "0".to_string();
    }
    if v.is_finite() && v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}

fn json_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// 够用就好 JSON 子集解析器（对象/数组/字符串/数字/布尔/null）。///
/// 为什么不用 serde_json：core 必须零依赖（红线）。`.yhs` 的语法由本文件
/// 单点定义，等 W6 需要更完整语法时再评估是否外移解析器。
mod json {
    #[derive(Debug, Clone, PartialEq)]
    pub enum Json {
        Null,
        Bool(bool),
        Num(f64),
        Str(String),
        Array(Vec<Json>),
        Object(Vec<(String, Json)>),
    }

    impl Json {
        pub fn get(&self, key: &str) -> Option<&Json> {
            match self {
                Self::Object(items) => items.iter().find(|(k, _)| k == key).map(|(_, v)| v),
                _ => None,
            }
        }
        pub fn as_array(&self) -> Option<&[Json]> {
            match self {
                Self::Array(a) => Some(a),
                _ => None,
            }
        }
        pub fn as_object(&self) -> Option<&[(String, Json)]> {
            match self {
                Self::Object(o) => Some(o),
                _ => None,
            }
        }
        pub fn as_str(&self) -> Option<&str> {
            match self {
                Self::Str(s) => Some(s),
                _ => None,
            }
        }
        pub fn as_u32(&self) -> Option<u32> {
            match self {
                Self::Num(n) if *n >= 0.0 && *n <= u32::MAX as f64 => Some(*n as u32),
                _ => None,
            }
        }
    }

    pub fn parse(src: &str) -> Result<Json, String> {
        let mut p = Parser {
            b: src.as_bytes(),
            i: 0,
        };
        p.skip_ws();
        let v = p.value()?;
        p.skip_ws();
        if p.i != p.b.len() {
            return Err(format!("位置 {} 存在多余字符", p.i));
        }
        Ok(v)
    }

    struct Parser<'a> {
        b: &'a [u8],
        i: usize,
    }

    impl<'a> Parser<'a> {
        fn skip_ws(&mut self) {
            while self.i < self.b.len() && matches!(self.b[self.i], b' ' | b'\t' | b'\r' | b'\n') {
                self.i += 1;
            }
        }

        fn eat(&mut self, c: u8) -> Result<(), String> {
            if self.i < self.b.len() && self.b[self.i] == c {
                self.i += 1;
                Ok(())
            } else {
                Err(format!("位置 {} 期望 '{}'", self.i, c as char))
            }
        }

        fn value(&mut self) -> Result<Json, String> {
            self.skip_ws();
            let c = *self
                .b
                .get(self.i)
                .ok_or_else(|| "输入意外结束".to_string())?;
            match c {
                b'{' => self.object(),
                b'[' => self.array(),
                b'"' => self.string().map(Json::Str),
                b't' => self.literal("true", Json::Bool(true)),
                b'f' => self.literal("false", Json::Bool(false)),
                b'n' => self.literal("null", Json::Null),
                b'-' | b'0'..=b'9' => self.number(),
                _ => Err(format!("位置 {} 非法字符 '{}'", self.i, c as char)),
            }
        }

        fn literal(&mut self, text: &str, v: Json) -> Result<Json, String> {
            if self.b[self.i..].starts_with(text.as_bytes()) {
                self.i += text.len();
                Ok(v)
            } else {
                Err(format!("位置 {} 期望 {text}", self.i))
            }
        }

        fn object(&mut self) -> Result<Json, String> {
            self.eat(b'{')?;
            let mut out = Vec::new();
            self.skip_ws();
            if self.b.get(self.i) == Some(&b'}') {
                self.i += 1;
                return Ok(Json::Object(out));
            }
            loop {
                self.skip_ws();
                let key = self.string()?;
                self.skip_ws();
                self.eat(b':')?;
                let val = self.value()?;
                out.push((key, val));
                self.skip_ws();
                match self.b.get(self.i) {
                    Some(b',') => self.i += 1,
                    Some(b'}') => {
                        self.i += 1;
                        return Ok(Json::Object(out));
                    }
                    _ => return Err(format!("位置 {} 对象缺少 ',' 或 '}}'", self.i)),
                }
            }
        }

        fn array(&mut self) -> Result<Json, String> {
            self.eat(b'[')?;
            let mut out = Vec::new();
            self.skip_ws();
            if self.b.get(self.i) == Some(&b']') {
                self.i += 1;
                return Ok(Json::Array(out));
            }
            loop {
                out.push(self.value()?);
                self.skip_ws();
                match self.b.get(self.i) {
                    Some(b',') => self.i += 1,
                    Some(b']') => {
                        self.i += 1;
                        return Ok(Json::Array(out));
                    }
                    _ => return Err(format!("位置 {} 数组缺少 ',' 或 ']'", self.i)),
                }
            }
        }

        fn string(&mut self) -> Result<String, String> {
            self.eat(b'"')?;
            let mut out = String::new();
            loop {
                let c = *self
                    .b
                    .get(self.i)
                    .ok_or_else(|| "字符串未闭合".to_string())?;
                self.i += 1;
                match c {
                    b'"' => return Ok(out),
                    b'\\' => {
                        let e = *self.b.get(self.i).ok_or_else(|| "转义未结束".to_string())?;
                        self.i += 1;
                        match e {
                            b'"' => out.push('"'),
                            b'\\' => out.push('\\'),
                            b'/' => out.push('/'),
                            b'n' => out.push('\n'),
                            b'r' => out.push('\r'),
                            b't' => out.push('\t'),
                            b'b' => out.push('\u{0008}'),
                            b'f' => out.push('\u{000C}'),
                            b'u' => {
                                let hex = self
                                    .b
                                    .get(self.i..self.i + 4)
                                    .ok_or_else(|| "\\u 转义不完整".to_string())?;
                                let hex = std::str::from_utf8(hex)
                                    .map_err(|_| "\\u 转义非 UTF-8".to_string())?;
                                let code = u32::from_str_radix(hex, 16)
                                    .map_err(|_| "\\u 转义非法".to_string())?;
                                self.i += 4;
                                // 代理对：合并两个 \uXXXX
                                let ch = if (0xD800..=0xDBFF).contains(&code) {
                                    if !self.b[self.i..].starts_with(b"\\u") {
                                        return Err("孤立的高位代理".to_string());
                                    }
                                    self.i += 2;
                                    let lo_hex = self
                                        .b
                                        .get(self.i..self.i + 4)
                                        .ok_or_else(|| "\\u 低位代理不完整".to_string())?;
                                    let lo = u32::from_str_radix(
                                        std::str::from_utf8(lo_hex)
                                            .map_err(|_| "\\u 转义非 UTF-8".to_string())?,
                                        16,
                                    )
                                    .map_err(|_| "\\u 转义非法".to_string())?;
                                    self.i += 4;
                                    let v = 0x10000 + ((code - 0xD800) << 10) + (lo - 0xDC00);
                                    char::from_u32(v).ok_or_else(|| "代理对非法".to_string())?
                                } else {
                                    char::from_u32(code)
                                        .ok_or_else(|| "\\u 码点非法".to_string())?
                                };
                                out.push(ch);
                            }
                            _ => return Err(format!("未知转义 '\\{}'", e as char)),
                        }
                    }
                    _ => {
                        // 原样收集 UTF-8 字节
                        let start = self.i - 1;
                        let mut end = self.i;
                        while end < self.b.len() && self.b[end] != b'"' && self.b[end] != b'\\' {
                            end += 1;
                        }
                        let chunk = std::str::from_utf8(&self.b[start..end])
                            .map_err(|_| "字符串非 UTF-8".to_string())?;
                        out.push_str(chunk);
                        self.i = end;
                    }
                }
            }
        }

        fn number(&mut self) -> Result<Json, String> {
            let start = self.i;
            if self.b.get(self.i) == Some(&b'-') {
                self.i += 1;
            }
            while matches!(self.b.get(self.i), Some(b'0'..=b'9')) {
                self.i += 1;
            }
            if self.b.get(self.i) == Some(&b'.') {
                self.i += 1;
                while matches!(self.b.get(self.i), Some(b'0'..=b'9')) {
                    self.i += 1;
                }
            }
            if matches!(self.b.get(self.i), Some(b'e') | Some(b'E')) {
                self.i += 1;
                if matches!(self.b.get(self.i), Some(b'+') | Some(b'-')) {
                    self.i += 1;
                }
                while matches!(self.b.get(self.i), Some(b'0'..=b'9')) {
                    self.i += 1;
                }
            }
            let text = std::str::from_utf8(&self.b[start..self.i])
                .map_err(|_| "数字非 UTF-8".to_string())?;
            text.parse::<f64>()
                .map(Json::Num)
                .map_err(|_| format!("位置 {start} 非法数字 '{text}'"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_mybutton_yhs() {
        let src = include_str!("../../../tests/fixtures/mybutton.yhs");
        let schema = parse_yhs(src).expect("parse ok");
        assert_eq!(schema.version, 1);
        let tree = SchemaCompiler::compile(&schema).expect("compile ok");
        assert_eq!(tree.len(), 1);
        assert_eq!(
            schema.content[0].props.string("label", ""),
            "保存",
            "中文字符串必须原样保留"
        );
    }

    #[test]
    fn round_trip_mybutton() {
        let src = include_str!("../../../tests/fixtures/mybutton.yhs");
        let first = parse_yhs(src).expect("parse ok");
        let written = to_yhs(&first);
        let second = parse_yhs(&written).expect("reparse ok");
        assert_eq!(first, second, "round-trip 必须语义一致");
        // 写出是确定性的（同一 schema 两次输出相同）。
        assert_eq!(written, to_yhs(&second));
    }

    #[test]
    fn round_trip_all_widget_kinds() {
        let src = include_str!("../../../tests/fixtures/all_widgets.yhs");
        let first = parse_yhs(src).expect("parse ok");
        assert_eq!(first.content.len(), 8);

        let written = to_yhs(&first);
        let second = parse_yhs(&written).expect("reparse ok");
        assert_eq!(first, second, "所有白名单控件的 round-trip 必须一致");

        let tree = SchemaCompiler::compile(&second).expect("compile ok");
        assert_eq!(tree.len(), 8, "每个节点都应编出 Widget");
        assert_eq!(
            first.content[2].props.strings("items"),
            vec!["rect", "arrow", "text"],
            "Toolbar items 必须解析成字符串数组"
        );
    }

    #[test]
    fn all_widget_kinds_have_stable_names() {
        for (name, kind) in [
            ("Overlay", WidgetKind::Overlay),
            ("SelectionRect", WidgetKind::SelectionRect),
            ("Toolbar", WidgetKind::Toolbar),
            ("Button", WidgetKind::Button),
            ("TextMark", WidgetKind::TextMark),
            ("Rect", WidgetKind::Rect),
            ("Circle", WidgetKind::Circle),
            ("Arrow", WidgetKind::Arrow),
        ] {
            assert_eq!(WidgetKind::parse(name), Some(kind));
            assert_eq!(kind.as_str(), name);
        }
    }

    #[test]
    fn duplicate_ids_rejected() {
        let src = r#"{
            "version": 1,
            "content": [
                { "type": "Button", "id": "x" },
                { "type": "Button", "id": "x" }
            ]
        }"#;
        assert_eq!(
            parse_yhs(src).unwrap_err(),
            SchemaError::DuplicateId("x".into())
        );
    }

    #[test]
    fn unknown_widget_rejected() {
        let src = r#"{ "version": 1, "content": [ { "type": "Nope" } ] }"#;
        assert!(matches!(parse_yhs(src), Err(SchemaError::UnknownWidget(_))));
    }

    #[test]
    fn bad_version_rejected() {
        let src = r#"{ "version": 99, "content": [] }"#;
        assert!(matches!(
            parse_yhs(src),
            Err(SchemaError::UnsupportedVersion(99))
        ));
    }

    #[test]
    fn json_escapes_and_numbers() {
        let src = r##"{"version":1,"content":[],"root":{"props":{"background":"#1e1e1eff","note":"a\nb"}}}"##;
        let schema = parse_yhs(src).expect("parse ok");
        assert_eq!(
            schema.root_props.color("background", Rgba::TRANSPARENT),
            Rgba::new(0x1e, 0x1e, 0x1e, 0xff)
        );
        assert_eq!(schema.root_props.string("note", ""), "a\nb");
        assert_eq!(schema.root_props.num("missing", 7.0), 7.0);
    }
}

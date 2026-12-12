# `.yhs` 格式说明（Schema v1）

`.yhs` 是 yuanhuishan-UI 的声明式界面文件，纯数据、与渲染后端无关。
加载链路：

```
parse_yhs → UISchema → SchemaCompiler → Vec<Box<dyn Widget>> → Canvas2D → 后端
```

实现位于 `crates/yuanhuishan-core/src/schema.rs`，不依赖 serde_json（core 零依赖红线）。

## 1. 文件结构

```json
{
  "version": 1,
  "root": { "props": { "background": "#1e1e1eff" } },
  "content": [
    { "type": "Button", "id": "save", "props": { "label": "保存" } }
  ]
}
```

- `version`：必填，当前只接受 `1`，其它值返回 `UnsupportedVersion`。
- `root.props`：根属性（当前主要用 `background`）。
- `content`：控件数组，按顺序绘制（后画的在上层）。
- `type`：必须在白名单内，否则返回 `UnknownWidget`。
- `id`：控件稳定标识，HMR 状态回填与事件回调按它索引；**同一文件内不得重复**，
  重复返回 `DuplicateId`。允许省略（例如纯装饰的 Overlay），但建议都写。

## 2. 属性值

| JSON 类型 | 解析结果 | 说明 |
|---|---|---|
| 字符串 `"保存"` | `PropValue::Str` | 支持 `\n` `\uXXXX` 等转义 |
| 字符串 `"#3399ff"` / `"#3399ffff"` | `PropValue::Color` | 6 位 RGB 或 8 位 RGBA，大小写不限 |
| 数字 `80` | `PropValue::Num` | 统一转 `f32` |
| 布尔 `true` | `PropValue::Bool` | 例如 `dashed` |
| 字符串数组 `["rect","arrow"]` | `PropValue::List` | 例如 Toolbar `items` |

颜色以 `#RRGGBB` 或 `#RRGGBBAA` 表示；写回 `.yhs` 时统一输出 8 位小写。

## 3. 组件白名单（v1）

| type | 属性（括号内为默认值） |
|---|---|
| `Overlay` | `background` (`#1e1e1eff`) |
| `SelectionRect` | `x`/`y`/`w`/`h` (`0`)、`borderColor` (`#3399ffff`)、`dashed` (`false`) |
| `Toolbar` | `x`/`y` (`0`)、`height` (`64`)、`radius` (`12`)、`bg` (`#2a2a2aff`)、`items` (`[]`)、`itemWidth` (`96`)、`padding` (`8`)、`gap` (`8`)、`width`（缺省按 items 自动计算） |
| `Button` | `label` (`Button`)、`x`/`y` (`0`)、`width` (`80`)、`height` (`28`)、`radius` (`6`)、`bg` (`#2d2d2dff`)、`fg` (`#ffffffff`) |
| `TextMark` | `content` (`""`)、`x`/`y` (`0`)、`color` (`#ffffffff`)，字号固定 20 |
| `Rect` | `x`/`y`/`w`/`h` (`0`)、`color` (`#ff3b30ff`)、`strokeWidth` (`3`) |
| `Circle` | `cx`/`cy` (`0`)、`radius` (`40`)、`color` (`#ff3b30ff`)、`strokeWidth` (`3`) |
| `Arrow` | `x1`/`y1`/`x2`/`y2` (`0`)、`color` (`#ff3b30ff`)、`strokeWidth` (`3`)、`head` (`14`) |

`Toolbar.items` 的每一项同时用作按钮 `id` 与显示文字。
完整示例见 `tests/fixtures/all_widgets.yhs`。

## 4. Round-trip 契约

`to_yhs` 把 `UISchema` 写回文本，保证：

```rust
let a = parse_yhs(src)?;
let b = parse_yhs(&to_yhs(&a))?;
assert_eq!(a, b);
```

- 属性按 key 排序输出，同一 schema 每次写出字节一致（便于 HMR diff）；
- 数字去掉多余小数（`80.0` → `80`）；
- 颜色统一 `#rrggbbaa`；
- 存在性语义由 `UISchema` 的 `PartialEq` 保证，不要求原文逐字节一致。

## 5. 当前边界

- 只解析 JSON 子集；不支持注释、尾逗号。
- `property` 绑定、`callback`、`state`、布局容器是规格演进方向，v1 尚未实现。
- 组件白名单目前手工维护；接设计器后应由 `components.json` 生成，保证前后端单一来源。
- 校验入口 `yuanhuishan check` 已落地（W7/D33），错误会给出 `文件:行:列`；
  类型错误与重复 id 也能定位到具体行。

## 6. CLI 工具链（W7）

```bash
yuanhuishan new demo                 # 生成 default 模板项目
yuanhuishan new todo-demo --template todo
yuanhuishan check ui/main.yhs        # 白名单 / 版本 / id 唯一性，失败给行号
yuanhuishan add Button --file ui/main.yhs
```

`yuanhuishan add` 读取仓库根目录的 `components.json`（同样是一份 Schema v1 文档），
只允许追加白名单组件，并自动生成唯一 `id`（如 `button-1`）。生成后的项目内置
`ui/main.yhs`、`src/main.rs`、`tests/ui.rs` 与 `scripts/test_quick.py`，可脱离仓库独立构建。

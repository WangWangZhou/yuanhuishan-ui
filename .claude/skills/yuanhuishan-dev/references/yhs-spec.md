# .yhs 语法规格（yuanhuishan 界面文件）

.yhs 是声明式 UI 文件，纯数据，与渲染后端无关。
加载链路：`parse → UISchema → SchemaCompiler → Widget 树 → Canvas2D → 后端`。

## 文件约定
- 后缀统一 `.yhs`，例：`mybutton.yhs`、`main.yhs`。
- 第一版必带 `version`（SchemaCompiler 按版本分派）：
  ```json
  { "version": 1, "root": {...}, "content": [...] }
  ```
- 每个控件有唯一 `id`（HMR 状态保留按 id 回填）。

## 核心结构
```json
{
  "version": 1,
  "root": { "props": { "background": "#00000088" } },
  "content": [
    { "type": "SelectionRect",
      "id": "sel1",
      "props": { "borderColor": "#3399FF", "borderWidth": 2, "dashed": false } },
    { "type": "Toolbar",
      "id": "tb1",
      "props": { "position": "bottom", "items": ["rect","arrow","text","mosaic"] } },
    { "type": "Button",
      "id": "mybutton",
      "props": { "label": "保存", "width": 80, "height": 28, "radius": 6 } }
  ]
}
```

## 组件白名单（前端与 Rust 侧须单一来源）
`SelectionRect` / `Toolbar` / `Button` / `TextMark` / `Overlay` / `Rect` / `Arrow` …
- Puck 设计器的 `config.components` 与 Rust 侧 `Widget` enum 由同一份清单生成；
- 前端能拖的，后端必须认，否则调试会疯。

## 声明式语义（对标 Slint，演进方向）
- `property` 可见性：`private`（默认）/ `in` / `out` / `in-out`；
- `:` 响应式绑定（依赖变自动重算） vs `=` 命令式一次赋值；
- `callback` + `=>` 声明并绑定处理逻辑；
- `state` + `animate` 状态切换与过渡；
- `for` / `if` 声明式列表与条件；
- 布局：`HorizontalLayout` / `VerticalLayout` / `GridLayout` / `Flickable`。

> 当前最小实现只吃 JSON（上面的核心结构）；
> property 绑定 / callback / state / 布局是规格演进方向，未实现部分实现时补此文档。

## 校验
- `yuanhuishan check <file.yhs>`：白名单 + 版本 + id 唯一性；
- CI 里对每个 fixtures/*.yhs 跑校验，防前端能拖后端不认。

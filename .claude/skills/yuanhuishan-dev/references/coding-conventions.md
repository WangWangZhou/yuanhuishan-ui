# 编码规范与红线（yuanhuishan-UI）

## 语言与依赖
- Rust 2021，tiny-skia 0.12，skia-safe 0.158（仅 backend-skia），
  windows-rs 0.58（仅 win32 crate）。
- core crate **不得**依赖 windows-rs / tiny-skia / skia-safe。

## 命名
- crate：`yuanhuishan-<模块>`，下划线仅 backend-tiny-skia / backend-skia 内用；
- 类型：PascalCase（`CanvasBackend`、`SelectionRect`）；
- 函数/字段：snake_case；trait 方法用动词（`fill_rect`、`rgba_bytes`）；
- .yhs 控件 type 与 Rust Widget enum 变体一一对应， PascalCase。

## 错误处理
- 可恢复用 `Option` / `Result`，`CanvasBackend::new` 返回 `Option<Self>`；
- 不用 `unwrap()` 于库代码；示例/测试可 `expect("reason")`；
- 未实现能力用 `todo!("<milestone> 补")`，标注对应节点号（如 N0/D13），
  不留裸 `todo!()`。

## 红线（违反即停）
1. tiny-skia 只当"画像素的引擎"，业务语义全在 Canvas2D / Widget。
2. 跨平台**只预留接口不写空实现**，只封文字/窗口上屏/抓屏三处。
3. 不跨边界逐像素操作：上屏一次 `StretchDIBits`。
4. 复用 `from_bgra`，一次换序进 Pixmap。
5. 裁剪优先"小 Pixmap + blend"而非 clip mask。
6. **不手写 SIMD**，依赖 tiny-skia 内置；只 `RUSTFLAGS="-C target-cpu=native"`。
7. core 内零引擎类型（见 backend-rules 闸门 1）。

## 注释
- 公开 API 写 rustdoc（`///`），说明预乘语义、坐标原点、单位；
- 双后端差异处注明"tiny-skia 与 skia 行为不同点"；
- 不写废话注释，只写"为什么"不写"是什么"。

## 提交前
`scripts/verify.sh` 必须全绿：cargo build（含 --features backend-skia）
+ cargo clippy -- -D warnings + cargo test + check_boundary.py。

# 架构参考（yuanhuishan-UI）

## 定位
轻量、声明式、跨平台桌面 UI 框架，底层 tiny-skia，对标 Rust Slint。
支持桌面小工具的低代码开发与测试：截图、待办、桌面收藏夹、项目管理助手、翻译、AI Agent 应用。
**不是通用重型 UI 框架，不绑 WebView 作运行时。**

## 分层（自上而下，依赖只向下）

```
④ 场景层 Scene     遮罩/选区/工具栏/标注 —— 业务控件组合
③ 控件层 Widget    Rect/Text/Arrow/Button —— 可复用图元
② 封装层 Canvas2D  ★ 抹平后端差异（只依赖 CanvasBackend trait）
① 后端层 CanvasBackend  tiny-skia / skia-safe 两个 impl
底座 tiny-skia 或 Skia   只当"画像素的"
       ↓ 上屏 PlatformWindow::present
       ↓ 文字 TextSystem::draw
       ↓ 抓屏 ScreenCapture::capture_region
```

## 四份文档分工（改文档时别串）
- 开发文档：原理/框架/方向/红线/双后端治理
- 计划文档：只排期（N0..N7 节点、逐日任务）
- 测试文档：只讲怎么测、基线怎么管
- 路线图：未来怎么扩平台/语言

## 三个平台 trait（定义在 core，实现在平台 crate）
- `TextSystem`：文字栅格化。Windows=DirectWrite，skia 后端用自带 textlayout。
- `PlatformWindow`：窗口+事件+上屏。Windows=Win32+StretchDIBits。
- `ScreenCapture`：抓屏/遮罩/热键。Windows=Win32 GDI。

## CanvasBackend 契约（双后端命门）
trait 边界**只出现自研类型和 `&[u8]`，不出现任何引擎类型**。
```rust
pub trait CanvasBackend: Send {
    fn new(w: u32, h: u32) -> Option<Self> where Self: Sized;
    fn from_bgra(buf: &[u8], w: u32, h: u32) -> Option<Self> where Self: Sized;
    fn width(&self) -> u32;
    fn height(&self) -> u32;
    fn clear(&mut self, c: Rgba);
    fn fill_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba);
    fn stroke_rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: Rgba, width: f32, dashed: bool);
    fn fill_rounded_rect(&mut self, x: f32, y: f32, w: f32, h: f32, radius: f32, c: Rgba);
    fn draw_text(&mut self, ts: &dyn TextSystem, s: &str, x: f32, y: f32, size: f32, color: Rgba);
    fn blur_region(&mut self, x: u32, y: u32, w: u32, h: u32, radius: u32);
    fn mosaic_region(&mut self, x: u32, y: u32, w: u32, h: u32, block: u32);
    fn rgba_bytes(&self) -> &[u8]; // 预乘 RGBA, stride=width*4, 原点左上
}
```
文字由后端内部经 TextSystem 完成；skia 后端可忽略注入的 ts，用自带字体栈。

## 工厂装配（运行期按窗口选后端）
```rust
// 工厂在 yuanhuishan-runtime（放 core 会依赖环），core 只留 trait + BackendKind
enum BackendKind { TinySkia, Skia, Canvas, Direct2D }
use yuanhuishan_runtime::BackendRegistry;
let b = BackendRegistry::new().create(BackendKind::TinySkia, w, h);
```
截图窗口用 TinySkia，控制面板可用 Skia——按窗口边界分工，**不在同窗口混用**。

## crate 结构
```
crates/
  yuanhuishan-core/           纯逻辑，零引擎依赖，可独立 cargo test
  yuanhuishan-backend-tiny-skia/   后端 A（默认，截图主路径）
  yuanhuishan-backend-skia/        后端 B（可选，控制面板/富文本/GPU）
  yuanhuishan-win32/ macos/ linux/ wasm/ mobile/ embedded/ ffi/ cli/ designer/
bindings/{cpp,javascript,python}   templates/   examples/   scripts/
```

## feature 编排（编译期 / 运行期都支持）
```toml
[features]
default = ["backend-tiny-skia"]
backend-tiny-skia = ["yuanhuishan-backend-tiny-skia"]
backend-skia       = ["yuanhuishan-backend-skia"]
skia-gpu-d3d = ["backend-skia", "yuanhuishan-backend-skia/d3d"]
```
两个后端可同时编入（`--features backend-tiny-skia,backend-skia`），运行期各 new 实例。

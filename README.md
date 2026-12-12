# yuanhuishan-UI

轻量、声明式、**双后端**跨平台桌面 UI 框架，底层为 [tiny-skia](https://github.com/linebender/tiny-skia)（默认）与 [skia-safe](https://github.com/rust-skia/rust-skia)（可选）。
对标 Slint 的定位，面向桌面小工具的低代码开发与测试：截图软件、待办事项、桌面收藏夹、项目管理助手、翻译软件、AI Agent 应用。

中文名称
鸢晖嬗

逐字释义
鸢（高飞之鸟）· 晖（日光，呼应渲染/显示）· 嬗（演进）

意象
轻快上扬、面向显示的演进框架

## 包内有什么

```
docs/
  开发文档.md      原理 / 架构 / 方向 / 红线（含 §14 双后端治理）
  计划文档.md      N0–N7 节点，N0 逐日 D1–D45 + M9 双后端 D46–D51
  测试文档.md      五层测试金字塔 + §13 双后端一致性测试
  路线图.md        桌面 / Wasm / 移动 / 嵌入式 + Rust/C++/JS/Python 绑定
  yhs-格式说明.md  .yhs Schema v1、组件白名单与 round-trip
  性能基线.md      criterion 三项基准与基线数字
  发布放行清单.md  M0–M5 Gate 与九条红线核对
crates/
  yuanhuishan-core            纯逻辑：CanvasBackend 契约 / Rgba / Widget / Schema / 布局 / HMR
  yuanhuishan-backend-tiny-skia  后端 A：tiny-skia（默认，截图主路径）
  yuanhuishan-backend-skia       后端 B：skia-safe（可选，控制面板 / 富文本 / GPU）
  yuanhuishan-win32 / macos / linux / wasm / mobile / embedded / ffi / cli / designer
examples/
  dual_backend    ★ 双后端同开示例（同一场景两窗口 + 离屏一致性比对）
  screenshot / favorites
scripts/
  test_quick.py          一键：单测 + 黄金图 + 边界检查
  golden_check.py        纯 Python 黄金图阈值比对（Pillow，可生成 diff 图）
  test_dual_backend.py   双后端双跑一致性（SSIM）
  test_e2e.py            本机多屏 DPI 矩阵 + 沙盒冒烟编排
  sandbox_launch.py      生成 / 启动 Windows Sandbox 配置
  cli_smoke.py           CLI 端到端：生成 default/todo 项目并 build/test
sandbox/yuanhuishan.wsb.template  干净环境冒烟模板
templates/default/                new 默认模板（可独立 cargo run）
templates/todo/                   Todo 模板
components.json                   `yuanhuishan add` 的组件白名单片段
tests/fixtures/mybutton.yhs       .yhs 界面文件示例
tests/fixtures/all_widgets.yhs    全组件白名单示例
```

## 双后端一句话

**不是替换，是加档。** `CanvasBackend` trait 是唯一契约；tiny-skia 与 skia-safe 互不感知；
同一进程可同时持有两类实例——截图窗口用 tiny-skia，控制面板用 skia；
跨窗口只走 `DrawOp` 指令 或 `rgba_bytes` 像素两条通道。详见开发文档 §14。

```bash
# 仅默认后端
cargo run -p example-dual-backend
# 双后端同开（Windows 双窗口；--no-gui 只打印一致性报告）
cargo run -p example-dual-backend --features backend-tiny-skia,backend-skia
cargo run -p example-dual-backend --features backend-tiny-skia,backend-skia -- --no-gui
# 双后端一致性校验
python scripts/test_dual_backend.py
```

## 快速开始

前置：Windows 11 + Rust 1.87+（本机验证 1.99）；默认只构建 tiny-skia，不需要 skia-safe 工具链。

```bash
cargo build                                  # 默认后端（tiny-skia）
cargo test                                   # 单测 + 黄金图（默认 members）
python scripts/test_quick.py                 # 日常：单测 + 黄金图 + 边界检查
python scripts/test_quick.py --update-baseline  # 首次生成基线
python scripts/test_e2e.py                   # 本机多屏 DPI 矩阵（无 VDD 时按实际显示器）
python scripts/sandbox_launch.py --launch    # Windows Sandbox 干净环境冒烟（需启用沙盒）
python scripts/cli_smoke.py                  # CLI：生成 default/todo 项目并 build/test
cargo bench -p yuanhuishan-backend-tiny-skia --bench canvas  # 性能基线
python scripts/test_dual_backend.py --skip-build             # 双后端比对（需 skia）
```

### CLI 起项目

```bash
cargo run -p yuanhuishan-cli -- new demo            # 生成 ./demo（default 模板）
cargo run -p yuanhuishan-cli -- new todo-demo --template todo
cd demo && cargo run                                # 直接运行
cargo run -p yuanhuishan-cli -- check ui/main.yhs   # 白名单 / 版本 / id 唯一性，错误带行号
cargo run -p yuanhuishan-cli -- add Button --file ui/main.yhs
cargo run -p yuanhuishan-cli -- check backend       # core 边界 + 编译期后端清单（D47）
```

模板内自带 `scripts/test_quick.py`，生成后的项目可独立 `cargo test` / `cargo build`。

最小 `.yhs` → 渲染链路见 [docs/yhs-格式说明.md](docs/yhs-格式说明.md)：

```rust
let schema = yuanhuishan_core::schema::parse_yhs(src)?;
let widgets = yuanhuishan_core::schema::SchemaCompiler::compile(&schema)?;
let text = yuanhuishan_core::schema::to_yhs(&schema); // round-trip
```

## 平台状态

| 平台 | 状态 | 说明 |
|---|---|---|
| Windows 11 | ✅ N0 已实现 | Win32 窗口 + DirectWrite + GDI 上屏 + Per-Monitor V2 DPI |
| Windows 10 | ⚠️ 理论可用 | 依赖 DirectWrite / Per-Monitor V2，未做矩阵验证 |
| macOS | ⏳ 占位 | N1 轨道，平台 crate 已预留 |
| Linux | ⏳ 占位 | N1 轨道，平台 crate 已预留 |
| Wasm | ⏳ 占位 | N2 轨道，Canvas API 后端 |
| Android / iOS | ⏳ 占位 | N5 轨道 |
| 嵌入式 | ⏳ 占位 | N7 独立立项（no_std 核心） |

## 设计红线（摘要）

1. `yuanhuishan-core` 内不得出现 `tiny_skia::` / `skia_safe::`；
2. trait 边界只出现自研类型与 `&[u8]`；`rgba_bytes()` 两后端同为预乘 RGBA、stride=width*4、原点左上；
3. 跨后端只走 `DrawOp` 或像素，禁止传引擎原生类型；
4. 黄金图永远阈值比：几何 ≥0.98、文字 ≥0.90、模糊/马赛克 ≥0.95；
5. 默认发布只带 tiny-skia；tiny-skia 已内建 SIMD + LLVM 向量化，业务层不手写 SIMD。

## 当前状态

**W1–W10 已完成并通过本机验证**（Windows 11 + Rust 1.99）：

- 构建：`cargo build` 通过（默认只构建 tiny-skia；skia-safe 走 `binary-cache` 预编译包，显式 `--features backend-skia` 才拉）；
- 测试：`cargo test` 全绿——core 71 项（含 1 个文档测试）、runtime 6 项、黄金图 12 项、win32 21 项、CLI 29 项；
- `scripts/test_quick.py` 全绿，基线：`overlay_half`、`selection_solid`、`selection_dash`、
  `rounded_rect`、`toolbar`、`blur`、`mosaic`、`annotations`、`text_mixed`（DPI 100/125/150）；
- W1 上屏：`Win32Window::present` 一次 `StretchDIBits`；
  演示：`cargo run -p yuanhuishan-win32 --example overlay`；
- W2 选区：`core::event::SelectionMachine`（空闲/拖拽/提交/取消）+ Win32 鼠标消息接入
  （`SetCapture`、Esc 与 `WM_CAPTURECHANGED` 取消）；
  演示：`cargo run -p yuanhuishan-win32 --example selection`；
- W3 文字：`DirectWriteText`（`IDWriteFactory` → `IDWriteTextLayout` → `IDWriteBitmapRenderTarget`）
  灰度覆盖度 + 预乘 src-over 贴回；英文 / 中文（系统回退）/ emoji 均已出字；
  演示：`cargo run -p yuanhuishan-win32 --example text`；
- W4 交互：`widget::Toolbar` / `Button`（普通/悬停/按下三态）+ `ui::Ui` 事件分发
  （命中测试 → 控件消费 → 按 `WidgetId` 触发回调，未消费事件冒泡给场景层）；
  `WM_PAINT` / `WM_PRINT` 重放最近一帧，`PrintWindow`（客户区）抓回与 Pixmap 一致；
  进程级 Per-Monitor V2 DPI 感知 + `WM_DPICHANGED` 按建议矩形缩放；
  演示：`cargo run -p yuanhuishan-win32 --example toolbar`；
- W5 效果：`core::effect` 三次盒式模糊（水平/垂直各 3 遍，仅处理目标区域）+
  块均值马赛克；`RectMark` / `CircleMark` / `ArrowMark` 标注图元；
  黄金图 `blur` / `mosaic` / `annotations`；
  性能基线：`cargo bench -p yuanhuishan-backend-tiny-skia --bench canvas`，
  数字见 `docs/性能基线.md`；
- W6 发布：`.yhs` Schema v1 解析 / 编译 / `to_yhs` round-trip（8 类白名单控件、id 唯一性）；
  `scripts/test_e2e.py` 枚举本机显示器并按实际 DPI 矩阵跑多屏测试（本机 100% + 150% 两屏）；
  Windows Sandbox `.wsb` 模板 + LogonCommand 冒烟脚本；
  `.yhs` 格式说明与发布放行清单见 `docs/`；
- W7 CLI：`yuanhuishan new`（default / todo 两套内嵌模板，生成即可 `cargo run`）、
  `check`（白名单 / 版本 / id 唯一性，JSON 语法与类型错误带行列号）、
  `add`（从 `components.json` 追加白名单组件）；`scripts/cli_smoke.py` 端到端验证；
- W8 HMR 上半：core `diff_schema` / `apply_patch` 按稳定 `id` 增删改，未变控件
  `Box<dyn Widget>` 指针保持不变；CLI `dev` 子命令（`notify` + 200ms 去抖）串联
  watch → diff → patch → 预览窗口重绘，保存 `.yhs` 即热替换，解析失败时保留旧界面；
  搜文件监听与预览代码位于默认 `dev` feature，`cargo build -p yuanhuishan-cli
  --no-default-features` 的依赖树只剩 core（发布构建不含 watcher）；
  演示：`yuanhuishan dev --dir ui`；
- W9 HMR 下半：`state_store::StateStore` 按稳定 `id` 保存控件运行态（选区矩形、
  按钮/工具栏状态，文本预留），`WidgetTree` 在 apply 前快照、重建后回填并清理孤儿状态；
  `yuanhuishan reload <file>` 校验后写 `<file>.reload` 信号，与保存 `.yhs` 共用
  dev watcher 通道，供后续 Puck 宿主调用；HMR 黄金图
  `hmr_state_restored.png` 验证热替换前后逐像素一致；
- W10 双后端：`backend-skia` 的 `new` / `from_bgra` / 几何 / 文字 / 模糊 / 马赛克全部
  打通；`example-dual-backend` 一进程同开 tiny-skia 与 skia 两个窗口；`scripts/test_dual_backend.py`
  六个场景双跑（overlay / selection / toolbar / text_cn / blur / mosaic），本机相似度
  1.0 / 1.0 / 1.0 / 0.985 / 1.0 / 1.0，全部过阈值；`yuanhuishan check backend`
  提供 core 边界扫描 + 编译期后端清单；独立 `dual-backend.yml` 跑 feature 矩阵；
  演示：`cargo run -p example-dual-backend --features backend-tiny-skia,backend-skia`；
- 几何工具：`Rect` / `Point` / 脏矩形合并 `merge_dirty`（纯逻辑单测）。

待补：VDD 下 125/200% 矩阵、沙盒冒烟提权实跑、彩色 emoji、
文字包围盒级性能优化、效果性能调优；Puck 设计器宿主属 N2 轨道，
`reload` 信号协议已先行固化；skia GPU 档（gl / vulkan / d3d / metal）
保留 feature 透传，等真实控制面板需求再验收。

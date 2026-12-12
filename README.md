# yuanhuishan-UI

轻量、声明式、**双后端**跨平台桌面 UI 框架，底层为 [tiny-skia](https://github.com/linebender/tiny-skia)（默认）与 [skia-safe](https://github.com/rust-skia/rust-skia)（可选）。
对标 Slint 的定位，面向桌面小工具的低代码开发与测试：截图软件、待办事项、桌面收藏夹、项目管理助手、翻译软件、AI Agent 应用。

## 包内有什么

```
docs/
  开发文档.md      原理 / 架构 / 方向 / 红线（含 §14 双后端治理）
  计划文档.md      N0–N7 节点，N0 逐日 D1–D45 + M9 双后端 D46–D51
  测试文档.md      五层测试金字塔 + §13 双后端一致性测试
  路线图.md        桌面 / Wasm / 移动 / 嵌入式 + Rust/C++/JS/Python 绑定
crates/
  yuanhuishan-core            纯逻辑：CanvasBackend 契约 / Rgba / Widget / Schema / 布局 / HMR
  yuanhuishan-backend-tiny-skia  后端 A：tiny-skia（默认，截图主路径）
  yuanhuishan-backend-skia       后端 B：skia-safe（可选，控制面板 / 富文本 / GPU）
  yuanhuishan-win32 / macos / linux / wasm / mobile / embedded / ffi / cli / designer
examples/
  dual_backend    ★ 双后端同开 spike（一份 DrawOp，两窗口，一致性比对）
  screenshot / favorites
scripts/
  test_quick.py          一键：单测 + 黄金图 + clippy
  golden_check.py        纯 Python 黄金图阈值比对（Pillow，可生成 diff 图）
  test_dual_backend.py   双后端双跑一致性（SSIM）
tests/fixtures/mybutton.yhs   .yhs 界面文件示例
```

## 双后端一句话

**不是替换，是加档。** `CanvasBackend` trait 是唯一契约；tiny-skia 与 skia-safe 互不感知；
同一进程可同时持有两类实例——截图窗口用 tiny-skia，控制面板用 skia；
跨窗口只走 `DrawOp` 指令 或 `rgba_bytes` 像素两条通道。详见开发文档 §14。

```bash
# 仅默认后端
cargo run -p example-dual-backend
# 双后端同开
cargo run -p example-dual-backend --features backend-tiny-skia,backend-skia
# 双后端一致性校验
python scripts/test_dual_backend.py
```

## 快速开始

```bash
python scripts/test_quick.py                  # 日常：单测 + 黄金图
python scripts/test_quick.py --update-baseline# 首次生成基线
python tests/../scripts/test_dual_backend.py --skip-build  # 双后端比对
```

## 设计红线（摘要）

1. `yuanhuishan-core` 内不得出现 `tiny_skia::` / `skia_safe::`；
2. trait 边界只出现自研类型与 `&[u8]`；`rgba_bytes()` 两后端同为预乘 RGBA、stride=width*4、原点左上；
3. 跨后端只走 `DrawOp` 或像素，禁止传引擎原生类型；
4. 黄金图永远阈值比：几何 ≥0.98、文字 ≥0.90、模糊/马赛克 ≥0.95；
5. 默认发布只带 tiny-skia；tiny-skia 已内建 SIMD + LLVM 向量化，业务层不手写 SIMD。

## 当前状态

骨架阶段：双后端契约与 tiny-skia 后端基本可编译；skia 后端、`blur/mosaic`、DirectWrite COM 调用为待补实现（见计划文档任务号）。未在本机执行过 `cargo build`（环境无 Rust 工具链）。

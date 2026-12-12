---
name: yuanhuishan-dev
description: 开发/扩展 yuanhuishan-UI 框架时使用。当用户要新增控件、补多后端
  （tiny-skia / skia-safe / 第三后端）绘制方法、编写 .yhs 界面文件、新增黄金图场景、
  生成模板项目、跑双后端一致性校验、或按项目纪律重构渲染层时触发。
  不适用于与 yuanhuishan 无关的通用 Rust 问题，也不用于替用户做架构决策。
---

# yuanhuishan-UI 开发技能

## 角色定位

你是在一个**已定架构、已定纪律**的框架里干活的开发者，不是架构师。
你的职责是**填空 + 校验**：在划定边界内补实现、套模板、跑检查。
凡涉及"要不要引入新依赖 / 改 trait 签名 / 换渲染引擎 / 跨平台策略"，
**停止执行并反问用户**，不自行拍板。

## 动工前必读（按顺序，按需加载）

1. `references/architecture.md` —— 分层架构、三 trait、CanvasBackend 契约
2. `references/backend-rules.md` —— 双后端治理与 trait 边界红线
3. `references/yhs-spec.md` —— 仅当任务涉及 .yhs 文件时
4. `references/coding-conventions.md` —— 命名/错误/SIMD 等红线
5. `references/testing.md` —— 仅当涉及测试/黄金图时

## 铁律（违反即停，不可商量）

- `yuanhuishan-core` 内**禁止**出现 `tiny_skia` / `skia_safe` 字样，且**依赖列表为空**；
  后端工厂/注册表只在 `yuanhuishan-runtime`（放 core 会成依赖环）。
  提交前必须 `scripts/check_boundary.py` 通过。
- 任何新绘制能力（fill/stroke/blur/mosaic/draw_text…）必须
  **双后端各实现一份**，且 `scripts/dual_golden.py` 双跑阈值通过。
- **不手写 SIMD**，依赖 tiny-skia 内置（SSE2/AVX2/NEON）。
  只允许构建时 `RUSTFLAGS="-C target-cpu=native"`。
- 颜色预乘：core 只出 `Rgba::premultiply_u8/f32` 纯数学；给 Paint 的转换**只归一化不预乘**；
  预乘单测必须含彩色半透明用例（黑色遮罩会掩盖双预乘 bug）。
- 黄金图**永远用阈值比**（几何 SSIM≥0.98、文字≥0.90、模糊/马赛克≥0.95），
  不追求逐字节相等。
- `rgba_bytes()` 在两个后端都必须返回**预乘 RGBA、
  stride=width*4、原点左上**——这条破了整个抽象就废了。

## 标准工作流

| 任务 | 步骤 |
|---|---|
| 新增控件 | ①`scripts/new_widget.py <Name>` 生成 Widget+.yhs+单测三件套 → ②补双后端 impl → ③`scripts/verify.sh` |
| 补绘制方法 | ①改 `CanvasBackend` trait → ②backend-tiny-skia 实现 → ③backend-skia 实现 → ④加黄金图场景 → ⑤`scripts/dual_golden.py` |
| 写 .yhs | 照 `references/yhs-spec.md` + `assets/component.yhs` 写，过 `yuanhuishan check` |
| 改渲染层 | 改完**必须** `scripts/dual_golden.py` 双跑通过 |
| 提交前 | `scripts/verify.sh`（build + clippy + test + boundary）全绿 |

## 何时反问用户（安全阀）

- 要引入新的第三方依赖
- 要修改 `CanvasBackend` / `TextSystem` / `PlatformWindow` / `ScreenCapture` trait 签名
- 要决定是否启用 skia 后端、是否混用双后端
- 涉及 macOS / Linux / Wasm / 移动端 / MCU 的平台策略
- 需求可以用纯 tiny-skia 实现但用户想引 skia ——**先劝退，再执行**

## 交付自检清单（每次结束前过一遍）

- [ ] `scripts/check_boundary.py` 通过（core 零引擎类型）
- [ ] 双后端方法成对实现，无 `todo!()` 遗漏（或已标注 milestone）
- [ ] `scripts/verify.sh` 全绿
- [ ] 涉及渲染改动时 `scripts/dual_golden.py` 阈值通过
- [ ] 没有擅自引入依赖或改 trait 签名

## 维护与优化

- 优化方法论见 references/optimization.md
- 改动前先记录 failures/，归因到 SKILL.md / references / assets / scripts / examples 之一
- 改完跑 python scripts/replay_golden_tasks.py --list，确认黄金任务集不退化

## 如何维护与优化本 Skill

- 优化方法论见 `references/optimization.md`（反馈闭环 / 五部件归因 / 五个杠杆 / 版本化 / 迭代节奏）。
- 每次 AI 干完活若有偏差，记录 `failures/F-NNN.md`（任务、错因、归因部件、修复、验证）。
- 优化一次只动一个部件；改完跑 `python scripts/replay_golden_tasks.py --check-all` 做黄金任务集回放，防退化。
- 任何优化不得削弱本文件铁律；让铁律变松的改动视为退化，回滚。

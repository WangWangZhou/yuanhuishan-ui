# 双后端治理规则（红线）

双后端不乱的**唯一秘密**：把混乱关进 `backend-*` 两个 crate，不外溢到上层。

## 四道闸门
1. **trait 边界零容忍**：`yuanhuishan-core/src` 出现 `tiny_skia`/`skia_safe` 即失败。
   由 `scripts/check_boundary.py` 拦截（等价于 `yuanhuishan check backend`）。
2. **两后端互不感知**：backend-tiny-skia 不知道 skia 存在，反之亦然；
   只共享 core 的类型，不 import 对方，不共享实现代码。
3. **黄金图双跑守门**：`scripts/dual_golden.py` 每次 PR/提交自动跑，
   分档阈值：几何 SSIM≥0.98、文字≥0.90、模糊/马赛克≥0.95。
4. **feature 隔离构建**：`default = ["backend-tiny-skia"]`，
   99% 开发/CI 不碰 skia 的 LLVM+Python+Ninja 工具链。

## 分工方式
- 按**窗口/面板边界**切 backend 实例，不在同一窗口混用两个后端。
- 跨窗口传数据只走两条合法通道：
  1. 像素通道：`rgba_bytes()` → 编码 PNG/JPEG → 对端解码成 Image；
  2. 指令通道：标注操作序列化成 `DrawOp` enum，两后端各自 replay（WYSIWYG 正解）。
- **禁止**：把 `tiny_skia::Pixmap` 直接传给 skia 后端，或反向传 `skia_safe::Surface`。

## 复杂度账（诚实）
叠加式成本（可控，不会随代码增长恶化）：
- 多一个 trait + 两个 impl，代码量约 +30%；
- 每个新绘制能力实现两遍；
- 双后端构建/CI 矩阵；
- 高 DPI 下两份缓冲常驻，内存翻倍；
- 文本渲染两后端不一致，接受视觉微差。

## 何时不做双后端（先劝退）
- 没有真实需求逼你用 skia（不需要 GPU/富文本/SVG/PDF/移动统一后端）；
- 团队小、没人维护双后端一致性；
- 还在 N0（Windows 单端）阶段。
→ 此时做法：**单 tiny-skia 后端 + 立好 CanvasBackend trait + 备好黄金图脚手架**，
第二后端留到真需要的那天，从"重构"降级为"新增一个 crate"。

## skia 后端实现要点
- 目标缓冲：`Surface::new_raster_n32_premul((w,h))`；
- 上屏：`surface.read_pixels()` 拷到 `ImageInfo::new_n32_premul` buffer，
  或外部 buffer 包 `skia_safe::Pixmap::new` 作镜像；
- 模糊：`ImageFilter::blur`（比手写盒式模糊干净）；
- 马赛克：`ImageFilter` 组合；
- 虚线：`PathEffect::dash`；
- 文字：`Font` + `draw_str`，用自带 FontMgr，忽略注入的 DirectWrite ts。
- ⚠️ 上述 API 签名须对 skia-safe 0.158 文档逐个核对，未验证前不臆断。


## 多后端扩展（v1.2.0）

- 加第三/第四后端三步：新建 `crates/yuanhuishan-backend-xxx` 实现 `CanvasBackend` → runtime 加 optional 依赖 + feature → `BackendRegistry::new()` 加 cfg 分支。
- 四道闸：boundary 绿 / 黄金图 SSIM / **trait 无新增**（改 trait=所有后端跟着改）/ 能力走 `supports()` 降级禁 panic。
- 已预留：`BackendKind::Canvas`（Wasm）、`BackendKind::Direct2D`。
- M0 已按双后端落地，core 无引擎类型、无工厂；旧版 `to_skia_premul` / `Canvas2D 持 Pixmap` 写法已作废。

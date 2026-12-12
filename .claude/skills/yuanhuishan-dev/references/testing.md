# 测试纪律（yuanhuishan-UI）

## 测试金字塔
```
E2E      真机/虚拟屏  VDD 多屏 + 沙盒冒烟        少、慢、贵
集成     Win32 消息/DIB 上屏  DirectWrite 回退    中量
黄金图   Canvas2D 离屏快照  save_png 比阈值        中量（主力）
单测     Rgba/命中/几何/状态机                     大量、秒级
```
原则：能离屏就离屏，能用黄金图就别开窗口，能用阈值就别逐字节。

## 分层
- 第一层（占 60%，秒级）：Rgba 预乘边界、from_bgra 换序、布局/HitTest/脏矩形、事件状态机。
  yuanhuishan-core 无平台依赖，CI 无需 Windows。
- 第二层 黄金图：离屏渲染比基线 PNG 阈值，SSIM≥0.95 算过；
  失败可视化用 raster-diff；更新基线 `UPDATE_BASELINE=1 cargo test`，禁失败时顺手覆盖；
  基线分目录 `tests/baseline/{os}/{dpi}/{场景}.png`。
  核心场景：半透明遮罩、选区框（实线/虚线）、圆角工具栏、中文文字、模糊/马赛克。
- 第三层 DirectWrite 文字（命门）：非空白像素数>阈值 + 黄金图 SSIM≥0.90；
  覆盖中文/英文/emoji × DPI 100/125/150，不共用基线。
- 第四层 Win32 集成：StretchDIBits BGRA 序/预乘、PrintWindow 回读一致、
  鼠标驱动选区、`SetProcessDpiAware()` 先行；窗口表面与离屏 Pixmap 分别断言。
- 第五层 多屏/DPI E2E：VDD 扩展屏矩阵 + 沙盒冒烟；Linux `xvfb-run cargo test`。

## 双后端一致性（§13）
- `scripts/dual_golden.py` 两后端各跑黄金图，逐场景比对；
- 分档阈值：几何≥0.98、文字≥0.90、模糊/马赛克≥0.95；
- 首次需先各生成基线，再双跑对齐；
- 容差内即过，不追求逐字节。

## 三条必守纪律
- 黄金图永远用阈值比，别追求逐字节相等；
- 测试失败先怀疑基线过期，别急着改代码；
- 每个 bug 修复必须补一个回归测试。

## 脚本
- `tests/test_quick.py`：编排 unit+golden+clippy+integration；
- `tests/golden_check.py`：纯 Python(Pillow) 阈值比对，可脱离 cargo 跑；
- `scripts/test_dual_backend.py`：双后端构建+双跑+boundary 检查；
- `scripts/test_e2e.py`：多屏 DPI 矩阵 + 沙盒冒烟编排。

# examples

yuanhuishan-UI 的示例程序。每个示例是一个独立的 crate（有自己的 `Cargo.toml`），
在 workspace 中以 `examples/*` 成员挂接。

| 示例 | 说明 | 后端 |
|---|---|---|
| `dual_backend/` | **双后端同开 spike**：一个进程、两个窗口，左窗口 tiny-skia 画选区、右窗口 skia 回放同一份 `DrawOp` 序列，验证 WYSIWYG 一致 | tiny-skia + skia-safe（feature 同时开启） |
| `screenshot/` | 截图工具最小实现（单 tiny-skia 后端，占位） | tiny-skia |
| `favorites/` | 桌面收藏夹（占位） | tiny-skia |

## 运行双后端示例

```bash
# 必须同时开启两个后端 feature
cargo run -p example-dual-backend --features backend-tiny-skia,backend-skia

# 只跑 tiny-skia（skia 窗口显示为占位灰）
cargo run -p example-dual-backend --features backend-tiny-skia
```

验收标准见开发文档 §14.5 与测试文档 §11：两个窗口的几何图元 SSIM ≥ 0.98、文字 ≥ 0.90。

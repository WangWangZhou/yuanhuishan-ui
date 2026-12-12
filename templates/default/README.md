# {{PROJECT_NAME}}

由 `yuanhuishan new {{PROJECT_NAME}}` 生成的桌面小工具骨架。

## 运行

```bash
cargo run
python scripts/test_quick.py   # cargo test + cargo build
```

## 结构

- `ui/main.yhs`：声明式界面（Schema v1，JSON 子集）；
- `src/main.rs`：加载 `.yhs` → `SchemaCompiler` → tiny-skia → Win32 上屏；
- `tests/ui.rs`：解析 / 编译 / round-trip 冒烟测试；
- `yuanhuishan.toml`：项目配置（当前只记录界面文件路径）。

界面控件白名单与属性见仓库 `docs/yhs-格式说明.md`。

#!/usr/bin/env python3
"""一键生成控件三件套：Widget.rs + .yhs 片段 + 单测骨架。

用法:
    python new_widget.py <WidgetName> [out_dir]

例:
    python new_widget.py Button crates/yuanhuishan-core/src/widget

生成:
    <name>_widget.rs   —— 复用 assets/widget-template.rs，替换 __Name__
    <name>.yhs         —— 复用 assets/component.yhs 结构
并在 stdout 提示下一步（补双后端 impl + 跑 verify.sh）。
"""
import sys
from pathlib import Path

SKILL_DIR = Path(__file__).resolve().parent.parent
TPL_WIDGET = SKILL_DIR / "assets" / "widget-template.rs"
TPL_YHS = SKILL_DIR / "assets" / "component.yhs"


def main() -> int:
    if len(sys.argv) < 2:
        print("用法: python new_widget.py <WidgetName> [out_dir]")
        return 2
    name = sys.argv[1]
    if not name[:1].isupper():
        print(f"错误: 控件名应 PascalCase，如 Button，收到 {name!r}")
        return 2
    out_dir = Path(sys.argv[2]) if len(sys.argv) > 2 else Path.cwd()
    out_dir.mkdir(parents=True, exist_ok=True)
    lower = "".join(ch.lower() for ch in name)

    widget_tpl = TPL_WIDGET.read_text(encoding="utf-8").replace("__Name__", name).replace("__name__", lower)
    widget_path = out_dir / f"{lower}_widget.rs"
    widget_path.write_text(widget_tpl, encoding="utf-8")

    yhs_tpl = TPL_YHS.read_text(encoding="utf-8").replace("Button", name).replace("mybutton", f"{lower}1")
    yhs_path = out_dir / f"{lower}.yhs"
    yhs_path.write_text(yhs_tpl, encoding="utf-8")

    print(f"[new_widget] 已生成:")
    print(f"  {widget_path}")
    print(f"  {yhs_path}")
    print("\n下一步:")
    print(f"  1. 把 {lower}_widget.rs 挂进 widget/mod.rs 与 Widget enum")
    print(f"  2. 把 {name} 加入组件白名单（config.components 与 Widget enum 同源）")
    print("  3. 若引入新绘制方法 → 套 assets/backend-method.rs 补双后端 impl")
    print("  4. python dual_golden.py <project_root>  双跑通过")
    print("  5. bash verify.sh  全绿后提交")
    return 0


if __name__ == "__main__":
    sys.exit(main())

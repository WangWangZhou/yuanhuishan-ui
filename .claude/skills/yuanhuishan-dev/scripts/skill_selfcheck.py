#!/usr/bin/env python3
"""Skill 自身完整性自检：检查 SKILL.md frontmatter 与目录结构是否齐全。

用法: python skill_selfcheck.py [skill_dir]
"""
import sys
from pathlib import Path

REQUIRED_FILES = [
    "SKILL.md",
    "references/architecture.md",
    "references/backend-rules.md",
    "references/yhs-spec.md",
    "references/coding-conventions.md",
    "references/testing.md",
    "assets/widget-template.rs",
    "assets/backend-method.rs",
    "assets/component.yhs",
    "assets/golden-scene.rs",
    "scripts/check_boundary.py",
    "scripts/new_widget.py",
    "scripts/dual_golden.py",
    "scripts/verify.sh",
    "examples/button-complete.rs",
    "examples/selection-rect.yhs",
]


def main() -> int:
    root = Path(sys.argv[1]) if len(sys.argv) > 1 else Path(__file__).resolve().parent.parent
    missing = [f for f in REQUIRED_FILES if not (root / f).exists()]

    # frontmatter 检查
    sk = root / "SKILL.md"
    fm_ok = False
    if sk.exists():
        txt = sk.read_text(encoding="utf-8")
        fm_ok = txt.startswith("---") and "name:" in txt and "description:" in txt

    print(f"[selfcheck] SKILL.md frontmatter: {'OK' if fm_ok else 'FAIL'}")
    if missing:
        print(f"[selfcheck] 缺失文件 {len(missing)}:")
        for m in missing:
            print(f"  - {m}")
        return 1
    print(f"[selfcheck] OK: {len(REQUIRED_FILES)} 个必需文件齐全")
    return 0 if fm_ok else 1


if __name__ == "__main__":
    sys.exit(main())

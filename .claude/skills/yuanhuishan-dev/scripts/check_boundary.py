#!/usr/bin/env python3
"""闸门 1：yuanhuishan-core 内禁止出现引擎类型（tiny_skia / skia_safe）。

用法:
    python check_boundary.py [project_root]

退出码 0 = 干净；1 = 发现违规。等价于 `yuanhuishan check backend`。
对应开发文档 §14.4 防乱闸门 1 / SKILL 铁律。
"""
import sys
from pathlib import Path

BANNED = ("tiny_skia", "skia_safe")
CORE_REL = Path("crates") / "yuanhuishan-core" / "src"


def check(root: Path) -> int:
    core = root / CORE_REL
    if not core.exists():
        print(f"[boundary] 跳过：未找到 {CORE_REL}（不在 workspace 根目录？）")
        return 0
    hits = []
    for f in core.rglob("*.rs"):
        for i, line in enumerate(f.read_text(encoding="utf-8").splitlines(), 1):
            stripped = line.strip()
            if any(b in stripped for b in BANNED):
                # 允许文档注释里提到（以 // 或 /// 开头且仅出现在注释说明中）
                if stripped.startswith("//"):
                    continue
                hits.append(f"{f.relative_to(root)}:{i}: {stripped}")
    if hits:
        print("[boundary] FAIL: crates/core 内出现引擎类型：")
        print("\n".join(hits))
        print("\n修复：把引擎类型挡在 backend-* crate，core 只经 CanvasBackend trait 交互。")
        return 1
    print("[boundary] OK: crates/core 零引擎类型")
    return 0


if __name__ == "__main__":
    root = Path(sys.argv[1]) if len(sys.argv) > 1 else Path.cwd()
    sys.exit(check(root))

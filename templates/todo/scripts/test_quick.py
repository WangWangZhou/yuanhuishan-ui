#!/usr/bin/env python3
"""模板项目冒烟：cargo test + cargo build，几十秒内出结果。

用法：
    python scripts/test_quick.py
"""

import os
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))


def run(cmd: list[str]) -> int:
    print("$", " ".join(cmd))
    return subprocess.run(cmd, cwd=ROOT).returncode


def main() -> int:
    for cmd in (["cargo", "test"], ["cargo", "build"]):
        code = run(cmd)
        if code != 0:
            print(f"[FAIL] {' '.join(cmd)} 退出码 {code}", file=sys.stderr)
            return code
    print("[OK] 模板 test_quick 全绿")
    return 0


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""W7/M7 CLI 端到端冒烟（计划文档 D31–D35）。

覆盖：
  1. `yuanhuishan new <name>`（default / todo 两套模板）
  2. 生成项目内 `python scripts/test_quick.py`（cargo test + cargo build）
  3. `yuanhuishan check ui/main.yhs`
  4. `yuanhuishan add Button` 后再次 check + test

用法：
    python scripts/cli_smoke.py
"""

import os
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SMOKE = ROOT / "target" / "cli-smoke"
SHARED_TARGET = ROOT / "target" / "cli-smoke-target"


def run(cmd: list[str], cwd: Path, env: dict | None = None) -> None:
    print(f"[cli-smoke] $ {' '.join(cmd)}  (cwd={cwd})")
    merged = dict(os.environ)
    merged["CARGO_TARGET_DIR"] = str(SHARED_TARGET)
    if env:
        merged.update(env)
    subprocess.run(cmd, cwd=cwd, env=merged, check=True)


def cli_bin() -> Path:
    exe = "yuanhuishan.exe" if os.name == "nt" else "yuanhuishan"
    path = SHARED_TARGET / "debug" / exe
    if not path.exists():
        print(f"[cli-smoke] 未找到 {path}，先构建 CLI", file=sys.stderr)
        sys.exit(1)
    return path


def main() -> int:
    if SMOKE.exists():
        shutil.rmtree(SMOKE)
    SMOKE.mkdir(parents=True)

    run(["cargo", "build", "-p", "yuanhuishan-cli"], ROOT)
    cli = cli_bin()

    for template in ("default", "todo"):
        name = f"smoke-{template}"
        dest = SMOKE / name
        run([str(cli), "new", name, "--template", template, "--dir", str(SMOKE)], ROOT)

        # 模板自带冒烟脚本（cargo test + cargo build）。
        run([sys.executable, "scripts/test_quick.py"], dest)
        # CLI 校验 + 追加组件后再校验。
        run([str(cli), "check", "ui/main.yhs"], dest)
        run([str(cli), "add", "Button", "--file", "ui/main.yhs"], dest)
        run([str(cli), "check", "ui/main.yhs"], dest)
        run(["cargo", "test"], dest)

    print("[cli-smoke] OK：default / todo 模板均生成、构建、检查、追加组件通过")
    return 0


if __name__ == "__main__":
    sys.exit(main())

#!/usr/bin/env python3
"""快速测试入口（日常：单测 + 黄金图 + boundary，几分钟内出结果）。

用法：
    python scripts/test_quick.py                 # 默认 tiny-skia
    python scripts/test_quick.py --backend skia  # 目标后端（需本机可构建 skia-safe）
    python scripts/test_quick.py --update-baseline
    UPDATE_BASELINE=1 python scripts/test_quick.py
"""
import argparse
import os
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BASELINE = os.path.join(ROOT, "tests", "baseline", "Windows", "100")

FEATURE_MAP = {
    "tiny-skia": "backend-tiny-skia",
    "skia": "backend-skia",
}


def run(cmd, env=None):
    print("$", " ".join(cmd))
    merged = dict(os.environ)
    if env:
        merged.update(env)
    return subprocess.run(cmd, cwd=ROOT, env=merged)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--backend", default="tiny-skia", choices=list(FEATURE_MAP))
    ap.add_argument("--update-baseline", action="store_true")
    args = ap.parse_args()

    test_env = {}
    if args.update_baseline or os.environ.get("UPDATE_BASELINE"):
        os.makedirs(BASELINE, exist_ok=True)
        test_env["UPDATE_BASELINE"] = "1"
        print(f"[baseline] 将更新 {BASELINE}")

    # 1) core 纯数学单测：零依赖，任何平台都能跑
    r = run(["cargo", "test", "-p", "yuanhuishan-core"])
    if r.returncode != 0:
        print("[FAIL] yuanhuishan-core 单测失败", file=sys.stderr)
        return r.returncode

    # 2) runtime：BackendRegistry 单测 + 黄金图（golden.rs 在 runtime 的 tests/ 下）
    feat = FEATURE_MAP[args.backend]
    r = run([
        "cargo", "test", "-p", "yuanhuishan-runtime",
        "--no-default-features", "--features", feat,
    ], env=test_env)
    if r.returncode != 0:
        print(f"[FAIL] runtime/黄金图测试失败（backend={args.backend}）", file=sys.stderr)
        return r.returncode

    # 3) 平台层：Win32 消息 → 选区状态机集成测试（非 Windows 平台自动为空）
    r = run(["cargo", "test", "-p", "yuanhuishan-win32"])
    if r.returncode != 0:
        print("[FAIL] yuanhuishan-win32 测试失败", file=sys.stderr)
        return r.returncode

    # 4) 边界红线：core 内不得出现引擎类型
    r = run([sys.executable, os.path.join("scripts", "check_boundary.py"), ROOT])
    if r.returncode != 0:
        print("[FAIL] boundary 红线未通过", file=sys.stderr)
        return r.returncode

    print(f"[OK] test_quick 全绿（backend={args.backend}）")
    return 0


if __name__ == "__main__":
    sys.exit(main())

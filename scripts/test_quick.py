#!/usr/bin/env python3
"""快速测试入口（3 分钟内出结果）。

★ 修正记录：
 - 旧版放在 tests/test_quick.py 且调 `cargo test --test golden`（无此 target）；
   现统一到 scripts/，与 README / 计划文档引用一致；
 - 后端选择走 yuanhuishan-runtime 的 BackendRegistry，不再直连具体后端 crate；
 - 新增 --backend 参数，支持多后端快速校验。

用法：
    python3 scripts/test_quick.py                # 默认 tiny-skia
    python3 scripts/test_quick.py --backend skia # 多后端
    UPDATE_BASELINE=1 python3 scripts/test_quick.py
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


def run(cmd, **kw):
    print("$", " ".join(cmd))
    return subprocess.run(cmd, cwd=ROOT, **kw)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--backend", default="tiny-skia",
                    choices=list(FEATURE_MAP))
    ap.add_argument("--update-baseline", action="store_true")
    args = ap.parse_args()

    if args.update_baseline or os.environ.get("UPDATE_BASELINE"):
        os.makedirs(BASELINE, exist_ok=True)
        print(f"[baseline] 清空并重建 {BASELINE}")

    feat = FEATURE_MAP[args.backend]
    # 黄金图测试目标在 tests/golden.rs，由 crates/yuanhuishan-runtime 的 dev 依赖承接；
    # 这里通过 -p 指定包 + --features 走 runtime 的 feature 门控。
    r = run(["cargo", "test", "-p", "yuanhuishan-runtime",
             "--no-default-features", "--features", feat,
             "--test", "golden"])
    if r.returncode != 0:
        print(f"[FAIL] golden 测试失败（backend={args.backend}）", file=sys.stderr)
        return r.returncode

    # 边界红线检查：core 内不得出现引擎类型
    chk = run(["python3", "scripts/check_boundary.py"])
    if chk.returncode != 0:
        print("[FAIL] boundary 红线未通过", file=sys.stderr)
        return chk.returncode

    print(f"[OK] test_quick 全绿（backend={args.backend}）")
    return 0


if __name__ == "__main__":
    sys.exit(main())

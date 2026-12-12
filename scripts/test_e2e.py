#!/usr/bin/env python3
"""N0/M5 E2E：VDD 多屏矩阵 + 沙盒冒烟编排。对应计划文档 D27/D28、测试文档 §6。
用法: python scripts/test_e2e.py --dpi 100 125 150 200 --sandbox"""
import argparse, subprocess, sys
def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--dpi", nargs="+", default=["100", "150"])
    ap.add_argument("--sandbox", action="store_true")
    ap.add_argument("--test-cmd", default="cargo test --test integration")
    a = ap.parse_args()
    rc = 0
    for dpi in a.dpi:
        print(f"[e2e] DPI {dpi}%")
        r = subprocess.run(a.test_cmd, shell=True, env={**__import__("os").environ, "YHS_DPI": dpi})
        rc |= r.returncode
    if a.sandbox:
        print("[e2e] Windows 沙盒冒烟 (.wsb / LogonCommand) —— 在 Windows runner 上执行")
    sys.exit(rc)
main()

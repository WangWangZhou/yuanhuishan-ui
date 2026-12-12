#!/usr/bin/env python3
"""yuanhuishan-UI 一键测试脚本（Python 版）

用法：
    python tests/test_quick.py                     # 纯逻辑单测 + 黄金图校验（不更新基线）
    python tests/test_quick.py --update-baseline   # 首次生成/更新黄金图基线
    python tests/test_quick.py --dpi 150           # 指定 DPI 目录（多 DPI 矩阵）
    python tests/test_quick.py --skip-clippy       # 跳过 clippy
    python tests/test_quick.py --only golden       # 只跑某一阶段: unit|golden|clippy|integration

说明：
    - 本脚本只负责编排 cargo 命令；黄金图的像素比对由 golden_check.py 完成，
      也可脱离 cargo 单独对两张 PNG 做阈值比对。
    - 非 Windows 平台自动跳过 Win32 集成测试（CI 上可用 xvfb-run 跑离屏部分）。
"""
import argparse
import os
import platform
import subprocess
import sys

IS_WINDOWS = platform.system() == "Windows" or os.environ.get("OS") == "Windows_NT"


def run(cmd, *, env=None, allow_fail=False, label=""):
    """执行一条命令，打印分隔线；allow_fail=True 时失败不中断。"""
    print(f"\n==> {label or cmd}")
    print(f"    $ {' '.join(cmd)}")
    result = subprocess.run(cmd, env=env or os.environ)
    if result.returncode != 0:
        if allow_fail:
            print(f"    (非阻断：退出码 {result.returncode})")
            return True
        print(f"    ✗ 失败：退出码 {result.returncode}")
        return False
    print("    ✓ 通过")
    return True


def main() -> int:
    parser = argparse.ArgumentParser(description="yuanhuishan-UI 一键测试")
    parser.add_argument("--update-baseline", action="store_true",
                        help="生成/更新黄金图基线（等价旧 UPDATE_BASELINE=1）")
    parser.add_argument("--dpi", default=os.environ.get("DPI", "100"),
                        help="DPI 目录名，默认 100（多 DPI 矩阵用）")
    parser.add_argument("--skip-clippy", action="store_true", help="跳过 clippy")
    parser.add_argument("--only",
                        choices=["unit", "golden", "clippy", "integration"],
                        help="只跑指定阶段")
    args = parser.parse_args()

    env = dict(os.environ)
    env["DPI"] = str(args.dpi)
    if args.update_baseline:
        env["UPDATE_BASELINE"] = "1"

    only = args.only
    ok = True

    # [1/4] 纯逻辑单测
    if only in (None, "unit"):
        ok &= run(["cargo", "test", "--lib", "-p", "yuanhuishan-core"],
                  label="[1/4] 纯逻辑单测（core，无平台依赖）")

    # [2/4] 黄金图快照
    if only in (None, "golden"):
        if args.update_baseline:
            print("    UPDATE_BASELINE=1 -> 生成/更新基线")
        ok &= run(["cargo", "test", "--test", "golden"], env=env,
                  label="[2/4] 黄金图快照（离屏，阈值比）")

    # [3/4] Clippy
    if only in (None, "clippy") and not args.skip_clippy:
        run(["cargo", "clippy", "--", "-D", "warnings"],
            allow_fail=True, label="[3/4] Clippy 静态检查")

    # [4/4] 集成测试（仅 Windows）
    if only in (None, "integration"):
        if IS_WINDOWS:
            run(["cargo", "test", "--test", "integration_blit"],
                allow_fail=True, label="[4/4] 集成测试（Win32）")
        else:
            print("\n==> [4/4] 集成测试")
            print("    非 Windows，跳过 Win32 集成测试（CI 上用 xvfb-run 跑离屏部分）")

    print("\n==> 完成。黄金图基线目录：tests/baseline/%s/%s/" % (
        platform.system(), args.dpi))
    return 0 if ok else 1


if __name__ == "__main__":
    sys.exit(main())

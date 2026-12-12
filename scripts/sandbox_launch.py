#!/usr/bin/env python3
"""生成并（可选）启动 Windows 沙盒冒烟配置（计划文档 D28）。

用法：
  python scripts/sandbox_launch.py            # 只生成 target/sandbox/yuanhuishan.wsb
  python scripts/sandbox_launch.py --launch   # 生成后启动 Windows Sandbox

前置条件（仅 --launch 需要）：
  - Windows 11 Pro/Enterprise 已启用“Windows 沙盒”功能；
  - 首次启动需要网络：沙盒内脚本会用 rustup 安装 GNU 工具链。

生成的文件把当前仓库挂载到沙盒内 C:\\yuanhuishan，
LogonCommand 执行 scripts/sandbox_smoke.ps1，日志写回仓库 target/sandbox-smoke.log。
"""

import argparse
import os
import shutil
import subprocess
import sys
from xml.sax.saxutils import escape

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
TEMPLATE = os.path.join(ROOT, "sandbox", "yuanhuishan.wsb.template")
DEFAULT_OUT = os.path.join(ROOT, "target", "sandbox", "yuanhuishan.wsb")


def render(out: str) -> str:
    with open(TEMPLATE, encoding="utf-8") as f:
        xml = f.read()
    xml = xml.replace("{{REPO}}", escape(os.path.abspath(ROOT)))
    os.makedirs(os.path.dirname(out), exist_ok=True)
    with open(out, "w", encoding="utf-8", newline="\r\n") as f:
        f.write(xml)
    return out


def find_sandbox() -> str | None:
    exe = shutil.which("WindowsSandbox.exe")
    if exe:
        return exe
    default = os.path.join(os.environ.get("WINDIR", r"C:\Windows"), "System32", "WindowsSandbox.exe")
    return default if os.path.exists(default) else None


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--launch", action="store_true", help="启动 Windows Sandbox")
    ap.add_argument("--out", default=DEFAULT_OUT, help="生成的 .wsb 路径")
    a = ap.parse_args()

    path = render(a.out)
    print(f"[sandbox] 已生成 {path}")

    if not a.launch:
        print("[sandbox] 未指定 --launch；可手动双击 .wsb 或运行：")
        print(f"          WindowsSandbox.exe \"{path}\"")
        return 0

    exe = find_sandbox()
    if not exe:
        print(
            "[sandbox] 未找到 WindowsSandbox.exe：请确认已启用“Windows 沙盒”功能",
            file=sys.stderr,
        )
        return 1
    print("[sandbox] 启动 Windows Sandbox（首次需联网安装 Rust GNU 工具链）...")
    subprocess.Popen([exe, path])
    return 0


if __name__ == "__main__":
    sys.exit(main())

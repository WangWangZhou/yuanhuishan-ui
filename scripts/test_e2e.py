#!/usr/bin/env python3
"""M5 E2E：本机显示器 DPI 矩阵 + Windows 沙盒冒烟（计划文档 D27/D28）。

没有 VDD 时的策略：枚举本机实际显示器与有效 DPI，打印矩阵，再运行
`multi_monitor` 集成测试（每个显示器都建窗口、校验 DPI 缩放并上屏）。

用法：
  python scripts/test_e2e.py                    # 枚举矩阵 + 跑多屏测试
  python scripts/test_e2e.py --dry-run          # 只打印矩阵
  python scripts/test_e2e.py --full             # 额外跑 scripts/test_quick.py
  python scripts/test_e2e.py --sandbox          # 额外启动 Windows 沙盒冒烟
  python scripts/test_e2e.py --expect-dpi 100 125 150 200 --strict
"""

import argparse
import ctypes
import os
import subprocess
import sys
from ctypes import wintypes

# Windows CI 的 stdout 默认是 cp1252，打印中文会 UnicodeEncodeError。
for _stream in (sys.stdout, sys.stderr):
    if hasattr(_stream, "reconfigure"):
        _stream.reconfigure(encoding="utf-8")

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
DEFAULT_TEST = [
    "cargo",
    "test",
    "-p",
    "yuanhuishan-win32",
    "--test",
    "multi_monitor",
    "--",
    "--nocapture",
]
EXPECTED_DPI = [100, 125, 150, 200]


class RECT(ctypes.Structure):
    _fields_ = [
        ("left", wintypes.LONG),
        ("top", wintypes.LONG),
        ("right", wintypes.LONG),
        ("bottom", wintypes.LONG),
    ]


class MONITORINFO(ctypes.Structure):
    _fields_ = [
        ("cbSize", wintypes.DWORD),
        ("rcMonitor", RECT),
        ("rcWork", RECT),
        ("dwFlags", wintypes.DWORD),
    ]


MONITORENUMPROC = ctypes.WINFUNCTYPE(
    wintypes.BOOL,
    wintypes.HANDLE,
    wintypes.HDC,
    ctypes.POINTER(RECT),
    wintypes.LPARAM,
)


def _set_dpi_aware() -> None:
    """枚举前设为 Per-Monitor V2，否则 GetDpiForMonitor 只会返回 96。"""
    try:
        ctypes.windll.shcore.SetProcessDpiAwareness(2)  # PROCESS_PER_MONITOR_DPI_AWARE
    except Exception:
        pass


def enumerate_monitors() -> list[dict]:
    if sys.platform != "win32":
        return []
    _set_dpi_aware()
    user32 = ctypes.windll.user32
    shcore = ctypes.windll.shcore
    monitors: list[dict] = []

    def callback(hmon, _hdc, _clip, _data):
        info = MONITORINFO()
        info.cbSize = ctypes.sizeof(MONITORINFO)
        if not user32.GetMonitorInfoW(hmon, ctypes.byref(info)):
            return True
        dpi_x = wintypes.UINT(96)
        dpi_y = wintypes.UINT(96)
        try:
            # MDT_EFFECTIVE_DPI = 0
            shcore.GetDpiForMonitor(hmon, 0, ctypes.byref(dpi_x), ctypes.byref(dpi_y))
        except Exception:
            pass
        r = info.rcMonitor
        monitors.append(
            {
                "left": r.left,
                "top": r.top,
                "right": r.right,
                "bottom": r.bottom,
                "width": r.right - r.left,
                "height": r.bottom - r.top,
                "dpi": dpi_x.value,
                "primary": bool(info.dwFlags & 1),
            }
        )
        return True

    user32.EnumDisplayMonitors(None, None, MONITORENUMPROC(callback), 0)
    return monitors


def print_matrix(monitors: list[dict]) -> list[int]:
    print(f"[e2e] 检测到 {len(monitors)} 个显示器（无 VDD，按本机实际矩阵执行）")
    percents = []
    for i, m in enumerate(monitors):
        pct = round(m["dpi"] / 96 * 100)
        percents.append(pct)
        print(
            f"[e2e] monitor {i}: {m['width']}x{m['height']} "
            f"@ ({m['left']},{m['top']}) primary={m['primary']} "
            f"dpi={m['dpi']} ({pct}%)"
        )
    print(f"[e2e] DPI 覆盖率：{sorted(set(percents))}%")
    return percents


def run(cmd: list[str]) -> int:
    print(f"[e2e] $ {' '.join(cmd)}")
    return subprocess.run(cmd, cwd=ROOT).returncode


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--dry-run", action="store_true", help="只枚举显示器矩阵")
    ap.add_argument("--full", action="store_true", help="额外运行 test_quick.py")
    ap.add_argument("--sandbox", action="store_true", help="启动 Windows 沙盒冒烟")
    ap.add_argument(
        "--expect-dpi",
        nargs="+",
        type=int,
        default=EXPECTED_DPI,
        help="期望覆盖的 DPI 百分比（默认 100 125 150 200）",
    )
    ap.add_argument("--strict", action="store_true", help="DPI 未覆盖时返回非零")
    a = ap.parse_args()

    monitors = enumerate_monitors()
    if not monitors:
        print("[e2e] 未检测到 Windows 显示器", file=sys.stderr)
        return 1
    percents = print_matrix(monitors)

    missing = sorted(set(a.expect_dpi) - set(percents))
    if missing:
        print(f"[e2e] 本机未覆盖 {missing}%（没有 VDD，无法模拟；不视为失败）")
        if a.strict:
            return 2

    if a.dry_run:
        return 0

    rc = run(DEFAULT_TEST)
    if a.full and rc == 0:
        rc = run([sys.executable, os.path.join(ROOT, "scripts", "test_quick.py")])
    if a.sandbox and rc == 0:
        rc = run([sys.executable, os.path.join(ROOT, "scripts", "sandbox_launch.py"), "--launch"])
    return rc


if __name__ == "__main__":
    sys.exit(main())

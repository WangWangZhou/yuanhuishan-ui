#!/usr/bin/env python3
"""黄金任务集回放脚手架 —— 防止 Skill 优化退化。

用法：
    python scripts/replay_golden_tasks.py --list        # 列出黄金任务
    python scripts/replay_golden_tasks.py --check T001  # 结构式自检某任务
    python scripts/replay_golden_tasks.py --check-all   # 全部自检

说明：
    真正的「让 AI 重做一遍」需在 Agent 内进行。本脚本只做确定性部分：
    1) 校验任务定义文件完整；
    2) 跑 check_boundary / skill_selfcheck 等硬约束；
    3) 报告哪些任务需要人工/Agent 回放。
"""
import argparse
import json
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent

# 黄金任务集：3-5 个最关心的标准任务
GOLDEN_TASKS = {
    "T001": {
        "name": "新增 Button 控件",
        "expect": ["widget-template.rs 生成", ".yhs 片段", "双后端 impl", "单测"],
        "verify": ["skill_selfcheck.py", "check_boundary.py"],
    },
    "T002": {
        "name": "补 skia 后端 blur_region",
        "expect": ["ImageFilter::blur", "与 tiny-skia 黄金图阈值内一致"],
        "verify": ["check_boundary.py"],
    },
    "T003": {
        "name": "写一份 .yhs 界面",
        "expect": ["符合 yhs-spec", "component.yhs 模板套用", "SchemaCompiler 可解析"],
        "verify": ["skill_selfcheck.py"],
    },
    "T004": {
        "name": "跑双后端黄金图校验",
        "expect": ["dual_golden 双跑通过", "core 边界无引擎类型"],
        "verify": ["check_boundary.py"],
    },
}


def run_script(name: str) -> bool:
    path = ROOT / "scripts" / name
    if not path.exists():
        print(f"  [skip] {name} 不存在")
        return True
    cmd = [sys.executable, str(path)]
    if name == "check_boundary.py":
        cmd.append(str(ROOT.parent))  # 指向工程根（若不存在脚本会自行跳过）
    try:
        r = subprocess.run(cmd, capture_output=True, text=True, timeout=60)
        print(f"  [{'ok' if r.returncode == 0 else 'fail'}] {name}")
        if r.stdout.strip():
            print("    " + r.stdout.strip().replace("\n", "\n    "))
        return r.returncode == 0
    except Exception as e:  # noqa: BLE001
        print(f"  [err] {name}: {e}")
        return False


def list_tasks() -> None:
    print("黄金任务集：")
    for tid, t in GOLDEN_TASKS.items():
        print(f"  {tid} {t['name']}")
        for e in t["expect"]:
            print(f"      - {e}")


def check_task(tid: str) -> bool:
    t = GOLDEN_TASKS.get(tid)
    if not t:
        print(f"未知任务 {tid}")
        return False
    print(f"[{tid}] {t['name']}")
    print("  期望产物：")
    for e in t["expect"]:
        print(f"    - {e}")
    print("  硬约束回放：")
    return all(run_script(s) for s in t["verify"])


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--list", action="store_true")
    ap.add_argument("--check", metavar="TID")
    ap.add_argument("--check-all", action="store_true")
    ap.add_argument("--json", action="store_true", help="以 JSON 输出任务集")
    args = ap.parse_args()

    if args.json:
        print(json.dumps(GOLDEN_TASKS, ensure_ascii=False, indent=2))
        return 0
    if args.list:
        list_tasks()
        return 0
    if args.check:
        return 0 if check_task(args.check) else 1
    if args.check_all:
        ok = all(check_task(tid) for tid in GOLDEN_TASKS)
        print("\n结论:", "全部通过" if ok else "存在失败")
        return 0 if ok else 1
    ap.print_help()
    return 0


if __name__ == "__main__":
    sys.exit(main())

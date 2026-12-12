#!/usr/bin/env python3
"""双后端黄金图比对：两后端各出图，逐场景按分档阈值比对。

用法:
    python dual_golden.py [project_root] [--scenes overlay,selection_rect,...]

前提：先用 --features backend-tiny-skia / backend-skia 各生成一次黄金图
到 target/golden/{tiny-skia,skia}/。本脚本只做比对，不负责构建。

阈值分档（默认）：
    几何(rect/rounded/path) 0.98
    文字(text*)             0.90
    模糊/马赛克(blur/mosaic) 0.95

依赖: Pillow（可选 numpy 加速）。缺失时以退出码 3 提示。
对应开发文档 §14 / 测试文档 §13。
"""
import sys
import subprocess
from pathlib import Path

THRESH = {"text": 0.90, "blur": 0.95, "mosaic": 0.95, "default": 0.98}
DEFAULT_SCENES = ["overlay", "selection_rect", "toolbar", "text_cn", "blur", "mosaic"]


def pick_thresh(scene: str) -> float:
    for k, v in THRESH.items():
        if k != "default" and k in scene:
            return v
    return THRESH["default"]


def ssim_sim(a_path: Path, b_path: Path) -> float:
    """用 golden_check 的比对，避免重复实现。返回相似度 0..1。"""
    checker = Path(__file__).resolve().parent.parent.parent / "yuanhuishan-ui" / "tests" / "golden_check.py"
    if checker.exists():
        r = subprocess.run(
            [sys.executable, str(checker), str(a_path), str(b_path), "--json"],
            capture_output=True, text=True,
        )
        if r.returncode == 0 and r.stdout.strip():
            try:
                import json
                return float(json.loads(r.stdout.strip().splitlines()[-1])["similarity"])
            except Exception:
                pass
    # 退化：Pillow 逐像素相关度近似
    try:
        from PIL import Image, ImageChops
        import math
        im1 = Image.open(a_path).convert("L")
        im2 = Image.open(b_path).convert("L")
        if im1.size != im2.size:
            return 0.0
        diff = ImageChops.difference(im1, im2)
        hist = diff.histogram()
        total = sum(hist)
        if total == 0:
            return 1.0
        mse = sum(i * i * n for i, n in enumerate(hist)) / total
        return max(0.0, 1.0 - math.sqrt(mse) / 255.0)
    except ImportError as e:
        print(f"[dual_golden] 需要 Pillow: pip install pillow ({e})")
        sys.exit(3)


def main() -> int:
    args = sys.argv[1:]
    root = Path(args[0]) if args and not args[0].startswith("--") else Path.cwd()
    scenes = DEFAULT_SCENES
    if "--scenes" in args:
        scenes = args[args.index("--scenes") + 1].split(",")

    tiny_dir = root / "target" / "golden" / "tiny-skia"
    skia_dir = root / "target" / "golden" / "skia"
    if not tiny_dir.exists() or not skia_dir.exists():
        print(f"[dual_golden] 缺少黄金图目录，请先两后端各生成一次：")
        print(f"  cargo test --no-default-features --features backend-tiny-skia --test golden_*")
        print(f"  cargo test --no-default-features --features backend-skia --test golden_*")
        return 3

    failed = []
    for s in scenes:
        a, b = tiny_dir / f"{s}.png", skia_dir / f"{s}.png"
        if not (a.exists() and b.exists()):
            print(f"  [skip] {s}: 缺图")
            continue
        th = pick_thresh(s)
        sim = ssim_sim(a, b)
        ok = sim >= th
        print(f"  [{'OK' if ok else 'FAIL'}] {s}: sim={sim:.3f} >= {th}")
        if not ok:
            failed.append(s)
    if failed:
        print(f"\n[dual_golden] FAIL: {len(failed)} 场景不达标: {failed}")
        return 1
    print("\n[dual_golden] OK: 全部场景双后端一致")
    return 0


if __name__ == "__main__":
    sys.exit(main())

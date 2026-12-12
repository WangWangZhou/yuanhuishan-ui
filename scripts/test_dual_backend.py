#!/usr/bin/env python3
"""双后端一致性守门（开发文档 §14.4 / 测试文档 §11）

用同一份黄金图场景，分别在 tiny-skia 与 skia 后端下渲染，逐场景比对 SSIM：
  - 几何图元（rect / rounded rect / path）阈值 >= 0.98
  - 文字              >= 0.90（Skia 与 DirectWrite 栅格化不同）
  - 模糊 / 马赛克      >= 0.95

用法：
    python scripts/test_dual_backend.py                 # 跑全部场景
    python scripts/test_dual_backend.py --scene text_cn # 只跑一个
    python scripts/test_dual_backend.py --update        # 更新基线
    python scripts/test_dual_backend.py --skip-build    # 跳过 cargo build

依赖：Pillow（可选 numpy 加速）。退出码非 0 即 CI 失败。
"""
from __future__ import annotations
import argparse, os, subprocess, sys, json
from pathlib import Path

# Windows CI 的 stdout 默认是 cp1252，打印中文会 UnicodeEncodeError。
for _stream in (sys.stdout, sys.stderr):
    if hasattr(_stream, "reconfigure"):
        _stream.reconfigure(encoding="utf-8")

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / "target" / "golden"
DIFF = ROOT / "target" / "diff"
BASELINE = ROOT / "tests" / "baseline"

SCENES = {
    "overlay":        0.98,
    "selection_rect": 0.98,
    "toolbar":        0.98,
    "text_cn":        0.90,
    "blur":           0.95,
    "mosaic":         0.95,
}


def build() -> None:
    subprocess.run(["cargo", "build", "-p", "example-dual-backend",
                    "--features", "backend-tiny-skia,backend-skia"],
                   cwd=ROOT, check=True)


def render(backend: str) -> None:
    """调用 example 生成该后端下的黄金图到 target/golden/<backend>/。"""
    outdir = OUT / backend
    outdir.mkdir(parents=True, exist_ok=True)
    subprocess.run(["cargo", "run", "-p", "example-dual-backend", "--features",
                    "backend-tiny-skia,backend-skia", "--", "--dump", backend, str(outdir)],
                   cwd=ROOT, check=True)


def ssim(a_path: Path, b_path: Path) -> float:
    try:
        from PIL import Image
    except ImportError:
        print("需要 Pillow：pip install pillow", file=sys.stderr); sys.exit(2)
    a = Image.open(a_path).convert("RGBA")
    b = Image.open(b_path).convert("RGBA")
    if a.size != b.size:
        return 0.0
    pa, pb = a.tobytes(), b.tobytes()
    # 简化：用像素差异率近似 1-SSIM，够守门用；正式版换 twenty-twenty 或 skimage.metrics.ssim
    diff = sum(1 for x, y in zip(pa, pb) if abs(x - y) > 8)
    return 1.0 - diff / max(len(pa), 1)


def main() -> int:
    ap = argparse.ArgumentParser()
    ap.add_argument("--scene", choices=list(SCENES) + [None], default=None)
    ap.add_argument("--update", action="store_true")
    ap.add_argument("--skip-build", action="store_true")
    args = ap.parse_args()

    # D47 闸门 1：core 边界先绿，再谈双跑。
    rc = check_core_boundary(ROOT)
    if rc:
        return rc

    if not args.skip_build:
        build()
    render("tiny-skia")
    render("skia")

    scenes = {args.scene: SCENES[args.scene]} if args.scene else SCENES
    failures: list[str] = []
    for name, thr in scenes.items():
        ta, tb = OUT / "tiny-skia" / f"{name}.png", OUT / "skia" / f"{name}.png"
        if not (ta.exists() and tb.exists()):
            print(f"[skip] {name}: 缺少产物"); continue
        if args.update:
            (BASELINE / "skia").mkdir(parents=True, exist_ok=True)
            tb.replace(BASELINE / "skia" / f"{name}.png")
            print(f"[update] {name}"); continue
        ratio = ssim(ta, tb)
        ok = ratio >= thr
        print(f"[{'pass' if ok else 'FAIL'}] {name}: similarity={ratio:.4} threshold={thr}")
        if not ok:
            failures.append(name)
            DIFF.mkdir(parents=True, exist_ok=True)
            try:
                from PIL import Image, ImageChops
                ImageChops.difference(Image.open(ta).convert("RGB"),
                                      Image.open(tb).convert("RGB")).save(DIFF / f"{name}.png")
            except Exception:
                pass
    if failures:
        print(f"\n双后端一致性失败场景: {failures}，diff 图见 target/diff/")
        return 1
    print("\n双后端一致性全部通过")
    return 0


def check_core_boundary(root: "Path") -> int:
    """开发文档 §14.4 闸门 1：core 内出现引擎类型即失败（yuanhuishan check backend 的脚本版）。"""
    from pathlib import Path as _P
    root = _P(root)
    hits = []
    for f in (root / "crates" / "yuanhuishan-core" / "src").rglob("*.rs"):
        for i, line in enumerate(f.read_text(encoding="utf-8").splitlines(), 1):
            stripped = line.strip()
            if stripped.startswith("//"):
                continue
            if "tiny_skia" in stripped or "skia_safe" in stripped:
                hits.append(f"{f.relative_to(root)}:{i}: {stripped}")
    if hits:
        print("[boundary] FAIL: crates/core 内出现引擎类型：")
        print("\n".join(hits))
        return 1
    print("[boundary] OK: crates/core 零引擎类型")
    return 0


if __name__ == "__main__":
    sys.exit(main())

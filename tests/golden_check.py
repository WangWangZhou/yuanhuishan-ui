#!/usr/bin/env python3
"""yuanhuishan-UI 黄金图比对工具（纯 Python，可脱离 cargo 单独运行）

用途：
    - 对两张 PNG 做阈值比对（抗锯齿差异容差），不追求逐字节相等
    - 供 test_quick.py 之外，人工核对某次渲染产物与基线差异并生成 diff 图

用法：
    # 校验单张：实际图 vs 基线，相似度 < 0.95 判失败
    python tests/golden_check.py actual.png tests/baseline/Windows/100/overlay.png

    # 更新基线（用实际图覆盖基线）
    python tests/golden_check.py actual.png tests/baseline/Windows/100/overlay.png --update

    # 生成可视化 diff 图（品红=仅实际有，青=仅基线有）
    python tests/golden_check.py actual.png baseline.png --diff diff.png

依赖：
    pip install pillow   （可选 numpy 加速；没有也能跑）

设计纪律（对应测试文档 §3）：
    黄金图永远用阈值比，不追求逐字节相等——跨平台抗锯齿必然有微小差异。
"""
import argparse
import os
import sys

try:
    from PIL import Image
except ImportError:
    print("需要 Pillow：pip install pillow", file=sys.stderr)
    sys.exit(2)

try:
    import numpy as np  # 可选加速
except ImportError:
    np = None


def load_rgba(path):
    return Image.open(path).convert("RGBA")


def count_diff(actual, expected, tol=2):
    """返回 (差异像素数, 总像素数)。tol 为单通道允许偏差。"""
    if np is not None:
        a = np.asarray(actual, dtype=np.int16)
        b = np.asarray(expected, dtype=np.int16)
        if a.shape != b.shape:
            return None, None
        diff = (np.abs(a - b) > tol).any(axis=2)
        return int(diff.sum()), int(diff.size // 4)
    # 纯 PIL 兜底
    if actual.size != expected.size:
        return None, None
    pa, pb = actual.load(), expected.load()
    w, h = actual.size
    diff = 0
    for y in range(h):
        for x in range(w):
            ca, cb = pa[x, y], pb[x, y]
            if any(abs(ca[i] - cb[i]) > tol for i in range(4)):
                diff += 1
    return diff, w * h


def make_diff(actual, expected, out_path):
    """生成可视化 diff：仅在 actual / 仅在 expected 用不同颜色标注。"""
    if actual.size != expected.size:
        print("尺寸不一致，无法生成 diff", file=sys.stderr)
        return
    pa, pb = actual.load(), expected.load()
    w, h = actual.size
    out = Image.new("RGBA", (w, h), (0, 0, 0, 0))
    po = out.load()
    for y in range(h):
        for x in range(w):
            ca, cb = pa[x, y], pb[x, y]
            if ca == cb:
                po[x, y] = (0, 0, 0, 0)          # 一致：透明
            elif ca[3] > cb[3]:
                po[x, y] = (255, 0, 255, 255)    # 仅实际有：品红
            else:
                po[x, y] = (0, 255, 255, 255)    # 仅基线有：青
    out.save(out_path)
    print(f"diff 图已生成：{out_path}")


def main():
    parser = argparse.ArgumentParser(description="黄金图阈值比对")
    parser.add_argument("actual", help="实际渲染产物 PNG")
    parser.add_argument("baseline", nargs="?", help="基线 PNG")
    parser.add_argument("--update", action="store_true", help="用实际图覆盖基线")
    parser.add_argument("--diff", help="生成可视化 diff 图路径")
    parser.add_argument("--tol", type=int, default=2, help="单通道容差，默认 2")
    parser.add_argument("--min-similarity", type=float, default=0.95,
                        help="最低相似度阈值，默认 0.95")
    args = parser.parse_args()

    actual = load_rgba(args.actual)

    if args.update:
        if not args.baseline:
            print("--update 需要指定基线路径", file=sys.stderr)
            return 2
        os.makedirs(os.path.dirname(args.baseline) or ".", exist_ok=True)
        actual.save(args.baseline)
        print(f"基线已更新：{args.baseline}")
        return 0

    if not args.baseline:
        print("需要基线路径，或用 --update 更新基线", file=sys.stderr)
        return 2

    expected = load_rgba(args.baseline)
    diff, total = count_diff(actual, expected, args.tol)
    if diff is None:
        print(f"✗ 尺寸不一致：actual={actual.size} expected={expected.size}")
        return 1

    similarity = 1.0 - diff / total if total else 0.0
    print(f"差异像素：{diff}/{total}  相似度：{similarity:.4f}")

    if args.diff:
        make_diff(actual, expected, args.diff)

    if similarity < args.min_similarity:
        print(f"✗ 相似度 {similarity:.4f} < {args.min_similarity}")
        return 1
    print(f"✓ 通过（≥ {args.min_similarity}）")
    return 0


if __name__ == "__main__":
    sys.exit(main())

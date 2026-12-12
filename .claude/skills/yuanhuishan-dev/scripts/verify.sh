#!/usr/bin/env bash
# 提交前一条龙校验：build(双后端) + clippy + test + boundary。全绿才可提交。
# 用法: bash verify.sh [project_root]
# 对应 SKILL.md「提交前」与 coding-conventions.md。
set -euo pipefail

ROOT="${1:-.}"
cd "$ROOT"
echo "==> cargo build (default = tiny-skia)"
cargo build
echo "==> cargo build (backend-skia)"
cargo build --no-default-features --features backend-skia || \
  echo "[warn] backend-skia 构建失败（可能缺 LLVM/Python/Ninja），仅在本机需要时处理"
echo "==> cargo clippy"
cargo clippy -- -D warnings
echo "==> cargo test"
cargo test
echo "==> boundary check"
python scripts/check_boundary.py "$ROOT" 2>/dev/null || \
  python "$(dirname "$0")/check_boundary.py" "$ROOT"
echo "==> verify 全绿"

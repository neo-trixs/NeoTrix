#!/bin/bash
# Crystal kernel/plugin boundary gate — 2026-10-09 内核/插件分离。
#
# 判据（机械）: 内核 = 有生产构造/调用点或被内核使用（顶层保留）；
# 插件 = 两者皆无（plugins/ 孵化位）。方向律：内核禁止引用 plugins::，
# 插件可引用内核。插件间互引同级。
#
# 检查：
#   G1 顶层内核文件（含 tests）不得出现 `plugins::` 字面量（引用即回指）。
#   G2 plugins/ 下每个 .rs（含 plugins/modules/）必须在 plugins/mod.rs 声明。
#   G3 顶层 mod.rs 必须保留全部旧模块路径（`pub use plugins::<mod>` 兼容层），
#      且不得残留已搬迁模块的 `pub mod`（重复声明即编译错，提前拦截）。
#
# Usage: bash scripts/check-crystal-plugins.sh [--strict]
# Note: bash-3.2-safe style. `bash -n` before commit.
set -e

ROOT="neotrix-core/src/l5_cognition/nt_crystal_core"
FAIL=0
if [ "${1:-}" = "--strict" ]; then
  STRICT=1
else
  STRICT=0
fi

echo "=== crystal kernel/plugin boundary (2026-10-09) ==="

echo "--- G1: kernel files must not reference plugins:: ---"
echo "(note: top mod.rs is the boundary declaration itself, excluded)"
G1_HITS=""
for f in "$ROOT"/*.rs; do
  if [ "$(basename "$f")" = "mod.rs" ]; then
    continue
  fi
  hits=$(rg -n "plugins::" "$f" 2>/dev/null || true)
  if [ -n "$hits" ]; then
    echo "VIOLATION(G1): $f"
    echo "$hits" | head -n 5
    G1_HITS="$G1_HITS $f"
  fi
done
if [ -z "$G1_HITS" ]; then
  echo "(clean)"
else
  FAIL=1
fi

echo "--- G2: every plugins/ file declared in plugins/mod.rs ---"
G2_MISS=""
for f in "$ROOT"/plugins/*.rs "$ROOT"/plugins/modules/*.rs; do
  base=$(basename "$f" .rs)
  if [ "$base" = "mod" ]; then
    continue
  fi
  parent_dir=$(basename "$(dirname "$f")")
  if [ "$parent_dir" = "modules" ]; then
    decl_file="$ROOT/plugins/modules/mod.rs"
  else
    decl_file="$ROOT/plugins/mod.rs"
  fi
  if ! rg -q "^pub mod $base;" "$decl_file" 2>/dev/null; then
    echo "VIOLATION(G2): $f not declared in $decl_file"
    G2_MISS="$G2_MISS $f"
  fi
done
if [ -z "$G2_MISS" ]; then
  echo "(clean)"
else
  FAIL=1
fi

echo "--- G3: no stale 'pub mod <moved>' at top level; compat re-exports present ---"
G3_BAD=""
for m in $(ls "$ROOT"/plugins/*.rs | xargs -n1 basename | sed 's/\.rs$//'); do
  # `mod`（目录自身）与 `nt_plugin`（本轮新增的契约/注册表，无旧路径）不查兼容层。
  if [ "$m" = "mod" ] || [ "$m" = "nt_plugin" ]; then
    continue
  fi
  if rg -q "^pub mod $m;" "$ROOT/mod.rs" 2>/dev/null; then
    echo "VIOLATION(G3): stale 'pub mod $m;' still in $ROOT/mod.rs (moved to plugins/)"
    G3_BAD="$G3_BAD $m"
  fi
  if ! rg -q "$m" "$ROOT/mod.rs" 2>/dev/null; then
    echo "VIOLATION(G3): '$m' has no compat path left in $ROOT/mod.rs (old paths must keep working)"
    G3_BAD="$G3_BAD $m"
  fi
done
if [ -z "$G3_BAD" ]; then
  echo "(clean)"
else
  FAIL=1
fi

if [ "$STRICT" -eq 1 ] && [ "$FAIL" -ne 0 ]; then
  echo "FAIL(strict): crystal kernel/plugin boundary violated (see above)."
  exit 1
fi
echo "DONE. (advisory by default; --strict fails.)"

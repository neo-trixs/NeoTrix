#!/bin/bash
# find/-print0 改写收益为零：本仓实测 0 个含空格的 .rs。
# shellcheck disable=SC2011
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
# Usage:
#   bash plugins/scripts/check-crystal-plugins.sh [--strict]    跑真树
#   bash plugins/scripts/check-crystal-plugins.sh --selftest   合成夹具自证三门都能失败
#
# 2026-10-12 加 `--selftest`：依据 AGENTS.md「新门必须先证明自己会失败」。
#   三门若任一门对合成违规**不报**，即判定门结构上不可能失败 ⇒ selftest 红。
#
# Note: bash-3.2-safe style. `bash -n` before commit.
set -e

ROOT="${CRYSTAL_CORE_ROOT:-neotrix-core/src/l5_cognition/nt_crystal_core}"
FAIL=0
SELFTEST=0   # 2026-10-17 修：未初始化时 L104 的 `[ "$SELFTEST" -eq 1 ]` 报
             # `[: : integer expression expected` 噪声（跑真树也打一行到 stderr）
if [ "${1:-}" = "--selftest" ]; then
  SELFTEST=1
elif [ "${1:-}" = "--strict" ]; then
  STRICT=1
else
  STRICT=0
fi

# ============================================================================
# 三门检查（抽成函数，真树与 selftest 共用）
#   每个函数设 G<n>_HITS / G<n>_BAD 全局变量，并在有违规时置 FAIL=1。
# ============================================================================

check_g1() {
  G1_HITS=""
  local f hits
  for f in "$ROOT"/*.rs; do
    [ -e "$f" ] || continue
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
}

check_g2() {
  G2_MISS=""
  local f base parent_dir decl_file
  for f in "$ROOT"/plugins/*.rs "$ROOT"/plugins/modules/*.rs; do
    [ -e "$f" ] || continue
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
}

check_g3() {
  G3_BAD=""
  local m
  # 本仓实测 0 个含空格的 .rs，且外层已有 `2>/dev/null` 兜底。
  for m in $(ls "$ROOT"/plugins/*.rs 2>/dev/null | xargs -n1 basename 2>/dev/null | sed 's/\.rs$//'); do
    # `mod`（目录自身）与 `nt_plugin`（契约/注册表，无旧路径）不查兼容层。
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
}

# ============================================================================
# selftest：合成夹具证明三门都能失败
# ============================================================================

if [ "$SELFTEST" -eq 1 ]; then
  echo "=== crystal-plugins gate SELFTEST ==="
  TMP=$(mktemp -d)
  trap 'rm -rf "$TMP"' EXIT

  # 夹具 A：内核文件含 `plugins::` ⇒ G1 必须报
  mkdir -p "$TMP/core/plugins"
  printf 'use crate::plugins::ghost::Ghost;\n' > "$TMP/core/evil.rs"

  # 夹具 B：plugins/ 下有文件但 mod.rs 未声明 ⇒ G2 必须报
  printf 'pub fn f() {}\n' > "$TMP/core/plugins/undeclared.rs"
  printf '// no pub mod undeclared;\n' > "$TMP/core/plugins/mod.rs"

  # 夹具 C：顶层 mod.rs 残留已搬迁模块的 `pub mod` ⇒ G3 必须报
  printf 'pub mod undeclared;\n' > "$TMP/core/mod.rs"

  CRYSTAL_CORE_ROOT="$TMP/core" STRICT=1 bash "$0" --strict >"$TMP/out" 2>&1 && RC=0 || RC=$?

  # 三门都必须报违规
  G1_OK=$(rg -c 'VIOLATION\(G1\)' "$TMP/out" || true)
  G2_OK=$(rg -c 'VIOLATION\(G2\)' "$TMP/out" || true)
  G3_OK=$(rg -c 'VIOLATION\(G3\)' "$TMP/out" || true)
  # 且整体必须非 0 退出
  OVERALL_BAD=0
  [ "$RC" -ne 0 ] || OVERALL_BAD=1
  [ "$G1_OK" -ge 1 ] || OVERALL_BAD=1
  [ "$G2_OK" -ge 1 ] || OVERALL_BAD=1
  [ "$G3_OK" -ge 1 ] || OVERALL_BAD=1

  if [ "$OVERALL_BAD" -eq 1 ]; then
    echo "FAIL(selftest): gate failed to detect a synthetic violation."
    echo "  G1 hits: ${G1_OK:-0}  G2 hits: ${G2_OK:-0}  G3 hits: ${G3_OK:-0}  rc=$RC"
    echo "--- captured output ---"
    cat "$TMP/out"
    exit 1
  fi
  echo "PASS(selftest): all three gates detect their synthetic violation."
  echo "  G1=$G1_OK G2=$G2_OK G3=$G3_OK rc=$RC"
  exit 0
fi

# ============================================================================
# 真树
# ============================================================================

echo "=== crystal kernel/plugin boundary (2026-10-09) ==="

echo "--- G1: kernel files must not reference plugins:: ---"
echo "(note: top mod.rs is the boundary declaration itself, excluded)"
check_g1
if [ -z "$G1_HITS" ]; then
  echo "(clean)"
else
  FAIL=1
fi

echo "--- G2: every plugins/ file declared in plugins/mod.rs ---"
check_g2
if [ -z "$G2_MISS" ]; then
  echo "(clean)"
else
  FAIL=1
fi

echo "--- G3: no stale 'pub mod <moved>' at top level; compat re-exports present ---"
check_g3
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
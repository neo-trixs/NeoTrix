#!/bin/bash
# Layer dependency check — enforces L0->L1->L2->L3->L4->L5->L6 unidirectional deps.
#
# 2026-09-28 修正：本文件原第 2 行写 "mirrors neotrix-core/tests/architecture_constraints.rs"，
# 但那个 Rust 文件**从未存在**（`git log --all` 查无，`neotrix-core/tests/` 实有
# `evolution_integration.rs` + `g3_metrics.rs`）。即注释在指一个不存在的"孪生实现"，
# 会让下一个 agent 以为 Rust 侧已有等价门而不敢动它。已改为如实描述。
#
# 唯一层归属真源：`.neotrix/layer-map.json`（见 RUST-STANDARDS.md R-P199 口径）。
#
# Usage:
#   bash scripts/check-layer-deps.sh              # advisory: report, never fail
#   bash scripts/check-layer-deps.sh --strict     # fail on NEW violations only
#   bash scripts/check-layer-deps.sh --update-baseline
#   bash scripts/check-layer-deps.sh --selftest   # synthetic L-tree (/tmp+trap)
#
# Env overrides (selftest/isolated rigs; defaults = production scan):
#   LAYER_SRC / LAYER_BASELINE. Default output identical when unset.
#
# Why a baseline (2026-09-28):
#   The gate had no ratchet, so it failed unconditionally: 148 pre-existing
#   L1->L2/L3/L4/L5/L6 references across 11 categories. A gate that is always
#   red is a gate nobody reads — it had been sitting red in CI while the real
#   signal (a *new* violation) was indistinguishable from the standing debt.
#   So the standing debt is recorded as a LIST and the gate blocks on NEW debt,
#   ratcheting down as violations are actually fixed.
#
#   This mirrors scripts/check-truth-surface.sh by design. It does NOT claim the
#   debt is resolved — see TODO.md "分层依赖" for the outstanding work.
#
# Baseline entries are `pattern<TAB>file` (deliberately NO line numbers: lines
# shift on any edit, which would churn the ledger and report phantom new debt).
# Trade-off: swapping one violation for another in the same file+pattern is
# invisible to the ledger. That is the lesser evil versus constant false alarms.
#
# Exit: 0 pass, 1 new violations (--strict), 2 bad usage.

set -uo pipefail

SRC="${LAYER_SRC:-neotrix-core/src}"
BASELINE="${LAYER_BASELINE:-plugins/scripts/layer-deps-baseline.txt}"
STRICT=0
UPDATE=0
SELFTEST=0

# 2026-10-11 修：原 `case "${1:-}"` **只读第一个参数** ⇒ `--strict --update-baseline`
# 会让第二个被**静默忽略**，而本脚本第 239 行自己的提示恰恰让人
# 「re-run --update-baseline to ratchet down」时带上 --strict —— 提示与行为矛盾。
# 改为遍历全部参数；组合可用；未知参数**报错而非忽略**（忽略比报错危险：
# 它会让人以为已经做了想做的事）。
while [ $# -gt 0 ]; do
  case "$1" in
    "")                shift ;;
    --strict)          STRICT=1 ;;
    --update-baseline) UPDATE=1 ;;
    --selftest)        SELFTEST=1 ;;
    -h|--help)         sed -n '2,30p' "$0"; exit 0 ;;
    *) echo "unknown arg: $1 (use --strict | --update-baseline | --selftest)" >&2; exit 2 ;;
  esac
  shift
done

if [ "$SELFTEST" = "1" ]; then
  # 新门自证（T3MP3ST every-script 纪律）：合成 L 树（/tmp＋trap）。
  # 活：L1 引 L2 必 VIOLATION（advisory 列名／strict 红）；死：干净树 PASS。
  # CI×4 调用的门无自证即裸奔。
  T=$(mktemp -d /tmp/nt-layer-selftest-XXXXXX) || { echo "SELFTEST FAIL: mktemp" >&2; exit 1; }
  trap 'rm -rf "$T"' EXIT
  SELF_ABS="$(pwd)/plugins/scripts/check-layer-deps.sh"
  mkdir -p "$T/src/l1_action" "$T/src/l2_perception"
  printf 'use crate::l2_perception::x;\npub fn a() {}\n' > "$T/src/l1_action/a.rs"
  printf 'pub fn x() {}\n' > "$T/src/l2_perception/x.rs"
  # 基线预置一条无关条目：迫使门走 comm 新旧比对分支（基线空时门走另一条
  # 短路分支，comm 反转类变异测不到——本轮实锤探针失明一次）。
  printf 'zz_dummy\tzz_file\n' > "$T/base.txt"
  P=0; F=0
  out=$(LAYER_SRC="$T/src" LAYER_BASELINE="$T/base.txt" bash "$SELF_ABS" 2>&1); rc=$?
  if [ "$rc" = "0" ] && printf '%s' "$out" | grep -q "VIOLATION: L1(action) must not reference l2_perception" \
     && printf '%s' "$out" | grep -A5 "NEW layer violations" | grep -q "a.rs"; then P=$((P + 1)); echo "  ✅ L1引L2必报（含NEW清单点名）"; else F=$((F + 1)); echo "  ❌ L1引L2必报(rc=$rc)"; fi
  LAYER_SRC="$T/src" LAYER_BASELINE="$T/base.txt" bash "$SELF_ABS" --strict >/dev/null 2>&1; rc=$?
  if [ "$rc" = "1" ]; then P=$((P + 1)); echo "  ✅ strict必红"; else F=$((F + 1)); echo "  ❌ strict必红(rc=$rc)"; fi
  printf 'pub fn a() {}\n' > "$T/src/l1_action/a.rs"
  out2=$(LAYER_SRC="$T/src" LAYER_BASELINE="$T/base.txt" bash "$SELF_ABS" --strict 2>&1); rc=$?
  if [ "$rc" = "0" ] && printf '%s' "$out2" | grep -q "no layer violations"; then P=$((P + 1)); echo "  ✅ 干净树strict绿"; else F=$((F + 1)); echo "  ❌ 干净树strict绿(rc=$rc)"; fi
  echo "[layer-deps] selftest: $P 通过 / $F 失败"
  trap - EXIT; rm -rf "$T"
  [ "$F" = "0" ] && exit 0 || exit 1
fi

command -v rg >/dev/null 2>&1 || { echo "rg (ripgrep) not found in PATH" >&2; exit 2; }
[ -d "$SRC" ] || { echo "source dir not found: $SRC (run from repo root)" >&2; exit 2; }

CUR=$(mktemp)
trap 'rm -f "$CUR"' EXIT

echo "=== NeoTrix layer dependency check ==="

# check_layer <layer_dir> <layer_label> <forbidden-pattern>...
# Appends every hit to $CUR as `pattern<TAB>file`; prints at most 20 for humans.
check_layer() {
  local layer_dir="$1"
  local layer_label="$2"
  shift 2
  local pattern hits n
  for pattern in "$@"; do
    # Exclude facade bridge files and cross-layer traits (sanctioned channels).
    # SIM-27: drop full-line comments (//, ///, //!, /*) — migration notes like
    # "migrated from cli::" are not dependencies. Trailing inline comments and
    # string literals still count (conservative: may over-report, never under-).
    #
    # 2026-10-09 已裁决豁免（ADJUDICATED-EXEMPT）：末位 `rg -v 'ALLOW'`。
    #   动机：带 `ALLOW` 标注的跨层引用是**已人工论证的合法通道**
    #   （例：`l1_facade_meta.rs` 62 处行尾 `ALLOW: …字段直访（trait-object 不可行）`）。
    #   这些引用因 facade glob 本就不进门，但一旦有人把它们从 facade「顺手搬」
    #   进消费方，门会突然变红 —— 而它们已被论证过，后人会把「门红」误读成
    #   「新引入的缺陷」而删掉**正确**代码（R-SCAN-1 的同型：门红 ≠ 缺陷）。
    #
    #   ⛔ **只认行尾写法**（引用与 `ALLOW` 同行）。本仓实测 62/68 处是行尾，
    #     另 6 处跨行（`// ALLOW:` 另起一行）**不被本规则豁免** —— 宁可误报
    #     让人来看一眼，也不要一个「看起来在豁免、实际对某些写法无效」的规则。
    #     本轮曾用 `rg -B1` 试图覆盖跨行写法，结果**连干净树都报 60 new**
    #     （`-B1` 的上下文行污染输出、`file-318-` 格式击穿行首判断）。
    #     ⇒ 复杂实现比不实现更危险；如需覆盖跨行，先补 `-B1` 的回归用例再上。
    #
    #   ⚠️ 门只判「是否含 ALLOW 标记」，**不解析理由真伪**。滥用 ALLOW 绕过门
    #     的代价由 code review 承担，不由本脚本承担。
    hits=$(rg --no-heading -n "$pattern" "$SRC/$layer_dir" \
      -g '!*facade*' -g '!*l1_facade*' -g '!traits.rs' 2>/dev/null \
      | rg -v ':[0-9]+:\s*//' | rg -v ':[0-9]+:\s*/\*' \
      | rg -v 'ALLOW' || true)
    [ -n "$hits" ] || continue
    n=$(printf '%s\n' "$hits" | wc -l | tr -d ' ')
    echo "VIOLATION: $layer_label must not reference $pattern  (${n} site(s))"
    printf '%s\n' "$hits" | head -n 20 | sed 's/^/  /'
    [ "$n" -gt 20 ] && echo "  ... and $((n - 20)) more (full set in the ledger)"
    echo "---"
    # Full set (NOT the truncated print) feeds the ledger.
    printf '%s\n' "$hits" | cut -d: -f1 | sort -u | while read -r f; do
      printf '%s\t%s\n' "$pattern" "$f"
    done >> "$CUR"
  done
}

check_layer "l1_action"     "L1(action)"     "l2_perception" "l3_embodiment" "l4_emotion" "l5_cognition" "l6_meta"
check_layer "l2_perception" "L2(perception)" "l3_embodiment" "l4_emotion" "l5_cognition" "l6_meta"
check_layer "l3_embodiment" "L3(embodiment)" "l4_emotion" "l5_cognition" "l6_meta"
check_layer "l4_emotion"    "L4(emotion)"    "l5_cognition" "l6_meta"
check_layer "l5_cognition"  "L5(cognition)"  "l6_meta"

# --- neotrix/ second tree (2026-09-28) -----------------------------------------
# `neotrix-core/src/neotrix/` was 129 files / 43,834 lines at 2026-09-28 that do
# NOT live under any l*_ dir, so the check_layer calls above never see it.
# 2026-09-30 B-scheme reflowed the tree to 1 re-export mod.rs (verified 2026-10-13);
# the mechanism below stays for any future non-l* trees declared in layer-map.
# Its layer ownership is declared in .neotrix/layer-map.json; we enforce the same
# rule against that declared layer. Rationale: docs/architecture/DIR-REMEDY-2026-09-28.md
#   - decoupling layer ownership from directory location is what lets us enforce
#     architecture here WITHOUT moving 129 files (2026-09-28 context; a large
#     regression for zero architectural gain).
#   - Everything here is ratcheted: the tree is live (nt_crystal_core has 6 L1
#     consumers), so it enters the same baseline ledger, not a hard failure.
LAYER_MAP=".neotrix/layer-map.json"
if [ -f "$LAYER_MAP" ]; then
  mapfile_layers=$(python3 - "$LAYER_MAP" <<'PY' 2>/dev/null
import json, sys
try:
    d = json.load(open(sys.argv[1]))
except Exception:
    sys.exit(0)
ORDER = ["l0_substrate", "l1_action", "l2_perception",
         "l3_embodiment", "l4_emotion", "l5_cognition", "l6_meta"]
for path, meta in d.get("trees", {}).items():
    if meta.get("role") != "primary":
        continue
    layer = meta.get("layer")
    if layer not in ORDER:
        continue
    # It may not reference any STRICTLY HIGHER layer.
    for higher in ORDER[ORDER.index(layer) + 1:]:
        print(f"{path}\t{higher}")
PY
)
  if [ -n "$mapfile_layers" ]; then
    echo
    echo "--- neotrix/ second tree (layer declared in $LAYER_MAP) ---"
    while IFS=$'\t' read -r tree higher; do
      [ -n "$tree" ] && [ -n "$higher" ] || continue
      # A declared tree is not necessarily a directory: layer-map.json also
      # registers SINGLE-FILE modules (files:1), e.g. nt_core_error.rs,
      # nt_core_event_bus.rs, nt_capability_bridge.rs, proxy_daemon_wrapper.rs.
      # The old `-d`-only test failed on all of them and `continue`d, so
      # registering them was equivalent to NOT registering them — the blind spot
      # was silent (23 WARNs, 4 trees never scanned). Resolve all three on-disk
      # shapes here; only a genuine miss is worth a WARN.
      _tpath=""
      if [ -d "$SRC/$tree" ]; then
        _tpath="$SRC/$tree"
      elif [ -f "$SRC/$tree.rs" ]; then
        _tpath="$SRC/$tree.rs"
      elif [ -f "$SRC/$tree/mod.rs" ]; then
        _tpath="$SRC/$tree/mod.rs"
      else
        echo "WARN: declared tree missing: $SRC/$tree (tried dir, .rs, /mod.rs)"
        continue
      fi
      # Recover the declared layer from the map for the human-readable message.
      decl=$(python3 -c "import json,sys;d=json.load(open(sys.argv[1]));print(d['trees'][sys.argv[2]].get('layer','?'))" \
             "$LAYER_MAP" "$tree" 2>/dev/null || echo "?")
      # Match either the bare layer name or its absolute crate path.
      # Search the RESOLVED path, not "$SRC/$tree": for a single-file tree that
      # path does not exist and rg errors out (the `|| true` below would then
      # swallow the failure into an empty hit set — a silent false PASS).
      hits=$(rg --no-heading -n "(crate::)?$higher" "$_tpath" \
        -g '!*facade*' -g '!traits.rs' 2>/dev/null \
        | rg -v ':[0-9]+:\s*//' | rg -v ':[0-9]+:\s*/\*' \
        | rg -v 'ALLOW' || true)
      [ -n "$hits" ] || continue
      n=$(printf '%s\n' "$hits" | wc -l | tr -d ' ')
      echo "VIOLATION: $tree (declared $decl) must not reference $higher  (${n} site(s))"
      printf '%s\n' "$hits" | head -n 10 | sed 's/^/  /'
      [ "$n" -gt 10 ] && echo "  ... and $((n - 10)) more"
      echo "---"
      # rg -n prints "file:line:text" ONLY when the target is a DIRECTORY; on a
      # single file it prints "line:text" with no filename column, so the plain
      # `cut -d: -f1` would take the LINE NUMBER and write it to the ledger as
      # if it were a path (garbage rows like "l3_embodiment<TAB>111"). The
      # baseline is documented as `pattern<TAB>file` with no line numbers
      # (see header), so re-attach the filename before cutting.
      if [ -f "$_tpath" ]; then
        _fset=$(printf '%s\n' "$hits" | sed "s|^|$_tpath:|" | cut -d: -f1)
      else
        _fset=$(printf '%s\n' "$hits" | cut -d: -f1)
      fi
      printf '%s\n' "$_fset" | sort -u | while read -r f; do
        printf '%s\t%s\n' "$higher" "$f"
      done >> "$CUR"
    done <<< "$mapfile_layers"
  fi
else
  echo
  echo "NOTE: $LAYER_MAP not found — the neotrix/ second tree is UNCHECKED."
  echo "      See docs/architecture/DIR-REMEDY-2026-09-28.md"
fi

sort -u "$CUR" -o "$CUR"
TOTAL=$(wc -l < "$CUR" | tr -d ' ')

if [ ! -f "$BASELINE" ]; then
  mkdir -p "$(dirname "$BASELINE")"
  : > "$BASELINE"
fi
BASE_N=$(grep -c . "$BASELINE" 2>/dev/null || true)
BASE_N=${BASE_N:-0}

if [ "$UPDATE" -eq 1 ]; then
  cp "$CUR" "$BASELINE"
  echo "baseline updated: $TOTAL entr(ies) -> $BASELINE"
  echo "NOTE: ratchet only downward. Re-run and confirm the count moved in the"
  echo "      intended direction; a baseline that grew hides new debt."
  exit 0
fi

echo
echo "violation sites: $TOTAL   baseline entries: $BASE_N"

if [ "$BASE_N" -eq 0 ]; then
  if [ "$TOTAL" -eq 0 ]; then
    echo "PASS: no layer violations detected."
    exit 0
  fi
  echo "NOTE: baseline is empty. Run --update-baseline to record the standing"
  echo "      debt, or fix the $TOTAL site(s) outright."
  [ "$STRICT" -eq 1 ] && exit 1
  exit 0
fi

NEW=$(comm -23 "$CUR" "$BASELINE" 2>/dev/null | grep . || true)
GONE=$(comm -13 "$CUR" "$BASELINE" 2>/dev/null | grep . || true)
N_NEW=$(printf '%s' "$NEW" | grep -c . || true); N_NEW=${N_NEW:-0}
N_GONE=$(printf '%s' "$GONE" | grep -c . || true); N_GONE=${N_GONE:-0}

if [ "$N_GONE" -gt 0 ]; then
  echo "resolved since baseline: $N_GONE  (re-run --update-baseline to ratchet down)"
fi

if [ "$N_NEW" -gt 0 ]; then
  echo
  echo "NEW layer violations (not in baseline): $N_NEW"
  printf '%s\n' "$NEW" | sed 's/^/  /'
  if [ "$STRICT" -eq 1 ]; then
    echo
    echo "FAIL(strict): $N_NEW new layer violation(s). Fix them, or extend the"
    echo "  baseline only if the new dependency is a sanctioned channel."
    exit 1
  fi
  echo "(advisory mode; --strict would fail here)"
  exit 0
fi

if [ "$TOTAL" -eq 0 ]; then
  echo "PASS: no layer violations at all. Delete the baseline when it empties."
  exit 0
fi
echo "PASS: $N_NEW new violation(s); $TOTAL known/recorded."
echo "  The standing debt is real and unresolved — see TODO.md. This gate now"
echo "  protects against regression; it does not certify the architecture."
echo "  NOTE: references carrying an 'ALLOW' marker are treated as adjudicated"
echo "        exemptions and are NOT counted (line-trailing form only — see"
echo "        check_layer() for why cross-line form is deliberately unsupported)."
exit 0

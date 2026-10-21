#!/bin/bash
# clippy 漂移棘轮 — "no NEW clippy lint"，存量进基线，只拦新增。
#
# 为什么存在（2026-10-21，裁决 T2）：
#   CI 的两条 clippy 腿口径不一致 —— `.github/workflows/lint.yml:11` 有 workflow 级
#   `RUSTFLAGS: -D warnings`（⇒ 判红），而 `.github/workflows/ci.yml:859` 同命令但该
#   workflow 的 env 没有（⇒ **不判红**）；且两条腿都带 `--no-deps` ⇒ **依赖 crate 不被
#   lint** ⇒ `crates/nt-neocode-rules` 等 16 个 workspace crate **从未被 CI lint 过**
#   ⇒ 这就是它积下 20 条存量 lint 的根因。
#   ⇒ 本门与 rustfmt 棘轮同型（`check-fmt-baseline.sh`）：**存量进基线、只拦新增**，
#   存量清零后该 crate 再切 `-D warnings` 硬门。
#
# 基线口径：`plugins/scripts/clippy-baseline.txt`，**逐 crate 一份清单**（⛔ 不用计数 ——
#   理由同 `plugins/scripts/unwrap-baseline.txt:5`：「计数会让『删一条加一条』藏住」）。
#   每行：`<crate> TAB <file>:<line> TAB <lint名>`
#
# 采集口径：`cargo clippy --no-deps -p <crate> --lib --message-format json`
#   ⇒ 从 JSON 的 `reason == "compiler-message"` 项里取 `code.code`（如 `clippy::needless_borrow`）
#   与首个 span 的 `file_name` + `line_start` ⇒ 归一化成「仓库相对路径:行」。
#   ⚠️ lint 名用 `code.code`（**稳定标识**）⇒ 不用 message 文本（会随 rustc 版本变）。
#   ⚠️ 基线口径与 rust-toolchain.toml 钉版绑定 ⇒ **抬钉版 = 显式事件**，
#   抬完须重记基线（照 fmt 棘轮的版本纪律）。
#
# 用法：
#   bash plugins/scripts/check-clippy-baseline.sh                # 报告制（advisory；除执行错误恒 0）
#   bash plugins/scripts/check-clippy-baseline.sh --strict       # CI：新增 lint ⇒ FAIL
#   bash plugins/scripts/check-clippy-baseline.sh --update-baseline
#   bash plugins/scripts/check-clippy-baseline.sh --list
#   bash plugins/scripts/check-clippy-baseline.sh --selftest     # 自证：死/活两态都判对
#   bash plugins/scripts/check-clippy-baseline.sh --crate nt-neocode-rules   # 只跑某 crate
#   bash plugins/scripts/check-clippy-baseline.sh --collected <file>        # 用已采集的 JSON（测试用）
#
# 退出码：0 通过 / 1 新增 lint（--strict）/ 2 执行错误（基线缺失、采集失败、参数错）
set -uo pipefail

SELF="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/$(basename "${BASH_SOURCE[0]}")"
SELF_DIR="$(dirname "$SELF")"
BASELINE="$SELF_DIR/clippy-baseline.txt"
STRICT=0
UPDATE=0
LIST=0
SELFTEST=0
CRATES=""
COLLECTED=""

while [ $# -gt 0 ]; do
  case "$1" in
    --strict)          STRICT=1 ;;
    --update-baseline) UPDATE=1 ;;
    --list)            LIST=1 ;;
    --selftest)        SELFTEST=1 ;;
    --crate)           shift; CRATES="$CRATES $1" ;;
    --baseline)        shift; BASELINE="$1" ;;
    --collected)       shift; COLLECTED="$1" ;;
    -h|--help)         sed -n '2,32p' "$0"; exit 0 ;;
    *) echo "unknown arg: $1" >&2; exit 2 ;;
  esac
  shift
done

# ── 采集（唯一解析点）──────────────────────────────────────────────────
# 输出：`<crate>\t<file>:<line>\t<lint名>`（相对仓库根；sorted -u）
collect_lints() { # $1 = crate 名；读 stdin 的 clippy JSON
  local crate="$1" phys
  phys="$(pwd -P)"
  python3 - "$crate" <<'PY'
import json, os, sys
crate = sys.argv[1]
root = os.getcwd()
phys = os.path.realpath(root)
out = []
try:
    data = json.load(sys.stdin)
except Exception:
    sys.exit(0)
for m in data:
    if m.get("reason") != "compiler-message":
        continue
    msg = m.get("message") or {}
    code = (msg.get("code") or {}).get("code")
    if not code:
        continue
    spans = msg.get("spans") or []
    if not spans:
        continue
    sp = spans[0]
    fn = sp.get("file_name") or ""
    line = sp.get("line_start") or 0
    if not fn or not line:
        continue
    # 归一化成仓库相对路径（clippy 给的可能是相对或绝对）
    if os.path.isabs(fn):
        for base in (root, phys):
            try:
                fn = os.path.relpath(fn, base)
                break
            except ValueError:
                pass
    out.append(f"{crate}\t{fn}:{line}\t{code}")
for row in sorted(set(out)):
    print(row)
PY
}

collect_all() { # 输出全部 crate 的采集结果（每行 <crate>\t<file>:<line>\t<lint>）
  local c
  if [ -n "$COLLECTED" ]; then
    if [ ! -f "$COLLECTED" ]; then
      echo "已采集文件不存在：$COLLECTED" >&2; return 2
    fi
    # 已采集文件格式：<crate>\t<file>:<line>\t<lint>（逐行）
    cat "$COLLECTED"
    return 0
  fi
  local list="$CRATES"
  if [ -z "$list" ] && [ -f "$BASELINE" ]; then
    list="$(awk -F'\t' 'NF>=1 && $1 !~ /^#/ && $1 != "" {print $1}' "$BASELINE" | sort -u | tr '\n' ' ')"
  fi
  if [ -z "$list" ]; then
    echo "未指定 crate，且基线里也没有 crate ⇒ 请用 --crate <name> 或先 --update-baseline" >&2
    return 2
  fi
  for c in $list; do
    local tmp
    tmp="$(mktemp)"
    if ! cargo clippy --no-deps -p "$c" --lib --message-format json > "$tmp" 2>/dev/null; then
      rm -f "$tmp"
      echo "clippy 采集失败：crate=$c（cargo 不可用或编译失败）⇒ 门无法判定 ⇒ 退出码 2" >&2
      return 2
    fi
    collect_lints "$c" < "$tmp"
    rm -f "$tmp"
  done
  return 0
}

# ── 自证（死/活两态都判对）────────────────────────────────────────────
selftest() {
  local T RC=0
  T=$(mktemp -d)
  # 采集产物（<crate>\t<file>:<line>\t<lint>）三份：a=基线内、b=新增、c=已修
  printf 'demo\tcrates/demo/src/lib.rs:10:1\tclippy::needless_borrow\n' > "$T/cur_a.txt"
  printf 'demo\tcrates/demo/src/lib.rs:10:1\tclippy::needless_borrow\n' > "$T/cur_ab.txt"
  printf 'demo\tcrates/demo/src/lib.rs:10:1\tclippy::needless_borrow\n' >> "$T/cur_ab.txt"
  printf 'demo\tcrates/demo/src/lib.rs:20:1\tclippy::redundant_clone\n' >> "$T/cur_ab.txt"
  printf 'demo\tcrates/demo/src/lib.rs:10:1\tclippy::needless_borrow\n' > "$T/base_a.txt"
  printf 'demo\tcrates/demo/src/lib.rs:99:1\tclippy::already_fixed\n' > "$T/base_gone.txt"
  : > "$T/cur_none.txt"   # 现在一个 lint 都没有 ⇒ 基线那条已清偿
  : > "$T/empty.txt"

  # (1) 采集结果与基线一致 ⇒ 放行（不假红）
  if bash "$SELF" --strict --collected "$T/cur_a.txt" --baseline "$T/base_a.txt" >/dev/null 2>&1; then
    echo "SELFTEST ok(1): 与基线一致 ⇒ 放行"
  else echo "SELFTEST FAIL(1): 与基线一致却判红"; RC=1; fi
  # (2) 出现基线外的新 lint ⇒ 判红（门活着）
  if bash "$SELF" --strict --collected "$T/cur_ab.txt" --baseline "$T/base_a.txt" >/dev/null 2>&1; then
    echo "SELFTEST FAIL(2): 新增 lint 未判红（门死了）"; RC=1
  else echo "SELFTEST ok(2): 新增 lint ⇒ 判红"; fi
  # (3) 基线含已清偿项 ⇒ 放行（并报已清偿，不假红）
  if bash "$SELF" --strict --collected "$T/cur_none.txt" --baseline "$T/base_gone.txt" >/dev/null 2>&1; then
    echo "SELFTEST ok(3): 基线含已清偿项 ⇒ 放行"
  else echo "SELFTEST FAIL(3): 已清偿项导致假红"; RC=1; fi
  # (4) 基线文件不存在 ⇒ rc=2（**不等于通过**、也不是「全 NEW」）
  bash "$SELF" --strict --collected "$T/cur_a.txt" --baseline "$T/nonexistent" >/dev/null 2>&1
  if [ "$?" -eq 2 ]; then echo "SELFTEST ok(4): 基线缺失 ⇒ rc=2"
  else echo "SELFTEST FAIL(4): 基线缺失未判 rc=2"; RC=1; fi
  # (5) 已采集文件不存在 ⇒ rc=2（采集失败 ≠ 通过）
  bash "$SELF" --strict --collected "$T/nonexistent.json" --baseline "$T/base_a.txt" >/dev/null 2>&1
  if [ "$?" -eq 2 ]; then echo "SELFTEST ok(5): 采集文件缺失 ⇒ rc=2"
  else echo "SELFTEST FAIL(5): 采集文件缺失未判 rc=2"; RC=1; fi
  # (6) 阳性对照：把新增塞回去 ⇒ 必须再判红（确认 (1) 的绿不是门已死）
  printf 'demo\tcrates/demo/src/lib.rs:30:1\tclippy::new_lint\n' >> "$T/cur_a.txt"
  if bash "$SELF" --strict --collected "$T/cur_a.txt" --baseline "$T/base_a.txt" >/dev/null 2>&1; then
    echo "SELFTEST FAIL(6): 阳性对照未红"; RC=1
  else echo "SELFTEST ok(6): 阳性对照 ⇒ 判红"; fi

  rm -rf "$T"
  if [ "$RC" -eq 0 ]; then echo "SELFTEST: ALL PASS（死/活两态都判对）"; else echo "SELFTEST: FAILED"; fi
  return $RC
}

if [ "$SELFTEST" -eq 1 ]; then selftest; exit $?; fi

if [ "$LIST" -eq 1 ]; then
  if [ -f "$BASELINE" ]; then
    echo "=== clippy 基线（$(grep -c -v '^#' "$BASELINE" 2>/dev/null || echo 0) 条）: $BASELINE ==="
    head -40 "$BASELINE" | sed 's/^/  /'
  else
    echo "无基线：$BASELINE"
  fi
  exit 0
fi

CUR="$(mktemp)"; trap 'rm -f "$CUR"' EXIT
if ! collect_all > "$CUR"; then
  exit 2
fi
if [ ! -f "$BASELINE" ]; then
  echo "基线文件不存在：$BASELINE" >&2
  echo "请先跑：bash $SELF --update-baseline（**不要**把「无基线」当成全 NEW）" >&2
  exit 2
fi

if [ "$UPDATE" -eq 1 ]; then
  {
    echo "# clippy 漂移基线（逐 crate 清单；⛔ 不用计数 —— 计数会让「删一条加一条」藏住）"
    echo "# 格式：<crate> TAB <file>:<line> TAB <lint名>"
    echo "# 采集：cargo clippy --no-deps -p <crate> --lib --message-format json"
    echo "# 口径与 rust-toolchain.toml 钉版绑定 ⇒ 抬钉版须重记基线"
    sort -u "$CUR"
  } > "$BASELINE"
  echo "已更新基线：${BASELINE}（$(grep -c -v '^#' "$BASELINE" || echo 0) 条）"
  exit 0
fi

# 比对：基线外的项 = NEW（判红）；基线里已不存在的 = 已修（报告、不判红）
NEW_LIST="$(mktemp)"; FIXED_LIST="$(mktemp)"
trap 'rm -f "$CUR" "$NEW_LIST" "$FIXED_LIST"' EXIT
# 排序与比较必须**同一 locale**（comm 要求输入已按它排序 ⇒ 混用 locale 会得到无意义结果）
grep -v '^#' "$BASELINE" | grep -v '^[[:space:]]*$' | LC_ALL=C sort -u > "$NEW_LIST".base
LC_ALL=C sort -u "$CUR" > "$NEW_LIST".cur
LC_ALL=C comm -23 "$NEW_LIST".cur "$NEW_LIST".base > "$NEW_LIST"      # cur 有、base 无 ⇒ NEW
LC_ALL=C comm -13 "$NEW_LIST".cur "$NEW_LIST".base > "$FIXED_LIST"    # base 有、cur 无 ⇒ 已修
rm -f "$NEW_LIST".base "$NEW_LIST".cur

NEW_N="$(grep -c . "$NEW_LIST" 2>/dev/null || echo 0)"
FIXED_N="$(grep -c . "$FIXED_LIST" 2>/dev/null || echo 0)"
echo "clippy 棘轮：基线 ${BASELINE}｜NEW=${NEW_N}｜已修=$FIXED_N"
if [ "$FIXED_N" -gt 0 ]; then
  echo "已修（基线里有、现在没有 ⇒ 可收缩基线）："
  head -20 "$FIXED_LIST" | sed 's/^/  /'
fi
if [ "$NEW_N" -gt 0 ]; then
  echo "NEW（基线外 ⇒ 新增 lint）："
  head -40 "$NEW_LIST" | sed 's/^/  /'
  if [ "$STRICT" -eq 1 ]; then
    echo "⇒ 严格模式：存在新增 lint ⇒ FAIL（存量请进基线，不要改判据）"
    exit 1
  fi
  echo "（报告制：不阻断。CI 请用 --strict）"
fi
exit 0

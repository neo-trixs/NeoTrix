#!/bin/bash
# fmt drift ratchet — "no NEW rustfmt drift", with the standing drift in a baseline.
#
# Why this exists (2026-10-19):
#   全树 `cargo fmt --check` 长期红：干净检出实测 2098 文件 / 17334 处漂移
#   （rustfmt 1.9.0-stable @ rust-toolchain.toml 钉版 1.95.0）。本仓是**多窗口
#   共用一个工作树**的协作形态 ⇒ 全量 `cargo fmt --all` 会同时改写多个窗口的
#   未提交 WIP，把「格式化噪音」和「他人在写的改动」搅进同一批 diff 里 ——
#   大爆炸清理在此形态下不可行。
#   ⇒ 同 check-test-baseline.sh / naming-baseline.txt 的信任模型：存量 2098 个
#     漂移文件进基线豁免，只拦**新增**漂移；文件被格式化后 `--update-baseline`
#     收缩基线（棘轮只向下）。全量清理排期见 TODO.yml `ci-fmt-drift-sweep`。
#
# 版本纪律：基线口径 = rust-toolchain.toml 钉版的 rustfmt。本机验证请用
#   rustup 的 cargo/rustfmt（~/.cargo/bin，读 rust-toolchain.toml），别用 brew
#   等旁路工具链 —— 版本不同会假红/假绿。抬钉版 = 显式事件，抬完重跑
#   `--update-baseline` 重记口径（同 rust-toolchain.toml 头注纪律）。
#
# Usage:
#   bash plugins/scripts/check-fmt-baseline.sh              # 报告制（advisory，除执行错误恒 0）
#   bash plugins/scripts/check-fmt-baseline.sh --strict     # CI：新增漂移 ⇒ FAIL
#   bash plugins/scripts/check-fmt-baseline.sh --update-baseline
#   bash plugins/scripts/check-fmt-baseline.sh --list
#   bash plugins/scripts/check-fmt-baseline.sh --selftest   # 自证：死/活两态都判对
#
# Exit: 0 通过, 1 新增漂移(--strict) / 自证失败, 2 执行错误（cargo fmt 起不来）
set -uo pipefail

SELF="${BASH_SOURCE[0]}"
SELF="$(cd "$(dirname "$SELF")" && pwd)/$(basename "$SELF")"
SELF_DIR="$(dirname "$SELF")"
BASELINE="$SELF_DIR/fmt-drift-baseline.txt"
STRICT=0
UPDATE=0
LIST=0
SELFTEST=0

while [ $# -gt 0 ]; do
  case "$1" in
    --strict) STRICT=1 ;;
    --update-baseline) UPDATE=1 ;;
    --list) LIST=1 ;;
    --selftest) SELFTEST=1 ;;
    --baseline)
      shift
      BASELINE="$1"
      ;;
    -h | --help)
      sed -n '2,30p' "$0"
      exit 0
      ;;
    *)
      echo "unknown arg: $1" >&2
      exit 2
      ;;
  esac
  shift
done

# ── 漂移集合解析（唯一解析点）──────────────────────────────────────────
# rustfmt --check 输出：每个 diff 块前一行 `Diff in <abs-path>:<line>:`。
# 行内 diff 与路径都可能带 ANSI（CI 全局 CARGO_TERM_COLOR=always；本机 tty）。
#   `\x1b(B` 为 charset 切换序列（实测出现在 rustfmt 彩色输出里）。
# rustfmt 输出的是**物理路径**（/tmp → /private/tmp 类符号链接会被展开）
#   ⇒ 同时按 $PWD 与 pwd -P 去前缀，再统一为仓库相对路径与基线比对。
extract_drift() { # $1 = 捕获了 stdout+stderr 的文件；输出：仓库相对路径（sorted -u）
  local phys
  phys="$(pwd -P)"
  sed -e 's/\x1b\[[0-9;]*m//g' -e 's/\x1b(B//g' "$1" |
    sed -n 's/^Diff in \(.*\):[0-9][0-9]*:$/\1/p' |
    sed -e "s|^$PWD/||" -e "s|^$phys/||" |
    sort -u
}

selftest() {
  command -v cargo >/dev/null 2>&1 || {
    echo "SELFTEST: cargo not found" >&2
    return 2
  }
  local T RC=0
  T=$(mktemp -d)
  mkdir -p "$T/src"
  printf '[package]\nname = "fmt-selftest"\nversion = "0.0.0"\nedition = "2021"\n' >"$T/Cargo.toml"
  # 未格式化（必被任何 rustfmt 版本重排）与已格式化两态
  printf 'pub fn f( )->u32{1+1}\n' >"$T/src/lib.rs"
  : >"$T/empty.txt"
  printf 'src/lib.rs\n' >"$T/base_hit.txt"
  printf 'src/gone.rs\nsrc/lib.rs\n' >"$T/base_hit_gone.txt"

  # (1) 漂移 + 空基线 ⇒ 必须判红（门活着）
  if (cd "$T" && bash "$SELF" --strict --baseline "$T/empty.txt" >/dev/null 2>&1); then
    echo "SELFTEST FAIL(1): 漂移文件 + 空基线 未被判红"
    RC=1
  else echo "SELFTEST ok(1): 漂移 + 空基线 ⇒ 判红"; fi
  # (2) 同一漂移登记进基线 ⇒ 必须放行（豁免生效、不假红）
  if (cd "$T" && bash "$SELF" --strict --baseline "$T/base_hit.txt" >/dev/null 2>&1); then
    echo "SELFTEST ok(2): 漂移在基线内 ⇒ 放行"
  else
    echo "SELFTEST FAIL(2): 基线豁免未生效（假红）"
    RC=1
  fi
  # (3) 基线含已清偿（不存在）条目 ⇒ 必须放行（comm 两侧不对齐不崩）
  if (cd "$T" && bash "$SELF" --strict --baseline "$T/base_hit_gone.txt" >/dev/null 2>&1); then
    echo "SELFTEST ok(3): 基线含已清偿项 ⇒ 放行（并报已清偿）"
  else
    echo "SELFTEST FAIL(3): 已清偿条目导致假红"
    RC=1
  fi
  # (4) 格式化后 + 空基线 ⇒ 必须放行（干净树不假红）
  (cd "$T" && cargo fmt --all >/dev/null 2>&1)
  if (cd "$T" && bash "$SELF" --strict --baseline "$T/empty.txt" >/dev/null 2>&1); then
    echo "SELFTEST ok(4): 干净文件 ⇒ 放行"
  else
    echo "SELFTEST FAIL(4): 干净文件被假红"
    RC=1
  fi
  # (5) 阳性对照：恢复漂移 ⇒ 必须再判红（确认 (4) 的绿不是门已死）
  printf 'pub fn f( )->u32{1+1}\n' >"$T/src/lib.rs"
  if (cd "$T" && bash "$SELF" --strict --baseline "$T/empty.txt" >/dev/null 2>&1); then
    echo "SELFTEST FAIL(5): 阳性对照未红（门在 (4) 之后死亡）"
    RC=1
  else echo "SELFTEST ok(5): 阳性对照 ⇒ 判红"; fi

  rm -rf "$T"
  if [ "$RC" -eq 0 ]; then echo "SELFTEST: ALL PASS（死/活两态都判对）"; else echo "SELFTEST: FAILED"; fi
  return $RC
}

if [ "$SELFTEST" -eq 1 ]; then
  selftest
  exit $?
fi

if [ "$LIST" -eq 1 ]; then
  if [ -f "$BASELINE" ]; then
    echo "=== fmt 漂移基线（$(grep -c . "$BASELINE" || true) 个文件）: $BASELINE ==="
    head -40 "$BASELINE" | sed 's/^/  /'
    [ "$(grep -c . "$BASELINE" || true)" -gt 40 ] && echo "  ...（其余见文件）"
  else
    echo "无基线：$BASELINE"
  fi
  exit 0
fi

command -v cargo >/dev/null 2>&1 ||
  {
    echo "cargo not found（CI: setup-rust-toolchain；本机: 用 rustup ~/.cargo/bin 的 cargo）" >&2
    exit 2
  }

if [ "$UPDATE" -eq 1 ]; then
  OUT=$(mktemp)
  trap 'rm -f "$OUT"' EXIT
  echo "=== 重跑全树 fmt 检查（rustfmt: $(rustfmt --version 2>/dev/null || echo '?')）==="
  cargo fmt --all --check >"$OUT" 2>&1 || true
  extract_drift "$OUT" >"$BASELINE"
  echo "baseline updated: $(grep -c . "$BASELINE" || true) 个漂移文件 -> $BASELINE"
  echo "NOTE: 棘轮只向下 —— 新增漂移会被 --strict 拦下；本命令把当前全量记为存量。"
  exit 0
fi

OUT=$(mktemp)
DRIFT=$(mktemp)
trap 'rm -f "$OUT" "$DRIFT"' EXIT
echo "=== NeoTrix fmt drift ratchet ==="
echo "  rustfmt: $(rustfmt --version 2>/dev/null || echo '?')  （基线口径=rust-toolchain.toml 钉版）"
cargo fmt --all --check >"$OUT" 2>&1
RC=$?
extract_drift "$OUT" >"$DRIFT"

if [ "$RC" -ge 2 ]; then
  echo "FAIL: cargo fmt 未能运行（rc=${RC}）："
  tail -15 "$OUT" | sed 's/^/  /'
  exit 2
fi

TOTAL=$(grep -c . "$DRIFT" || true)
TOTAL=${TOTAL:-0}

if [ "$RC" -eq 0 ]; then
  echo "PASS: 全树无 fmt 漂移。"
  if [ -s "$BASELINE" ]; then
    echo "  基线（$(grep -c . "$BASELINE" || true) 条）可删除了。"
  fi
  exit 0
fi

if [ -f "$BASELINE" ]; then BASE="$BASELINE"; else
  BASE=$(mktemp)
  : >"$BASE"
fi
# 2026-10-19 修法：comm 对**两侧排序同一性**有强依赖 —— 基线文件在 A 机
#   sort、CI 在 B 机 sort，跨平台 collation 差异会让 comm 误报（假红/假绿）。
#   ⇒ 改 grep 集合差（-F 定长 -x 整行 -f 模式文件），对排序零依赖。
NEW=$(grep -vxF -f "$BASE" "$DRIFT" | grep . || true)
GONE=$(grep -vxF -f "$DRIFT" "$BASE" | grep . || true)
N_NEW=$(printf '%s' "$NEW" | grep -c . || true)
N_NEW=${N_NEW:-0}
N_GONE=$(printf '%s' "$GONE" | grep -c . || true)
N_GONE=${N_GONE:-0}
BASE_N=$(grep -c . "$BASE" || true)
BASE_N=${BASE_N:-0}

# 全角标点吃字节（本仓 R36–R46 血泪）：`$TOTAL（` 在 C locale 下会把全角
#   `（` 首字节并进变量名 ⇒ set -u 崩。此处起所有与全角/中文相邻的变量一律
#   ${VAR} 花括号化 —— 别改回裸 $VAR。
echo "  漂移文件: ${TOTAL}（基线 ${BASE_N}，新增 ${N_NEW}，已清偿 ${N_GONE}）"
if [ "$N_GONE" -gt 0 ]; then
  echo "  已清偿 $N_GONE 个（--update-baseline 收缩基线）："
  printf '%s\n' "$GONE" | head -10 | sed 's/^/    /'
fi

if [ "$N_NEW" -gt 0 ]; then
  echo
  echo "新增 fmt 漂移（不在基线内）: $N_NEW"
  printf '%s\n' "$NEW" | sed 's/^/  /'
  echo
  echo "  修复：对该文件跑 rustfmt（或 cargo fmt，自行按 workspace 成员）；"
  echo "  基线内存量文件见 TODO.yml ci-fmt-drift-sweep（全量清理排期）。"
  if [ "$STRICT" -eq 1 ]; then
    echo "FAIL(strict): $N_NEW 个文件新增 fmt 漂移。"
    exit 1
  fi
  echo "(advisory；--strict 在此判红)"
  exit 0
fi

echo
echo "PASS: 无新增漂移；$TOTAL 个存量文件在基线内（全量清理见 TODO ci-fmt-drift-sweep）。"
exit 0

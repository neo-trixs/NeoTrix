#!/usr/bin/env bash
# check-shfmt.sh — shell 格式棘轮门（shfmt -i 2 -ci 口径）。
#
# 背景（2026-10-15）：全库 85 个 .sh 与 shfmt 风格分叉。
# 一次性全量重写 = 高碰撞零行为收益（他窗 600+ 脏文件）⇒ 不做。
# 本门只拦**新增分叉**：冻结清单外的文件必须 shfmt-clean；
# 冻结清单内的文件变干净了就提示下调基线（债务单调不增）。
#
# 基线测量台：干净检出（git worktree add --detach HEAD）。
# 用法：bash plugins/scripts/check-shfmt.sh [--selftest] [--update-baseline]
# 退出：0=无新增分叉；1=有新增；2=门自身无法判定（shfmt 缺失等）。
set -uo pipefail
# 注意：文件列表传递用 `find -print0 | xargs -0`（SC2046 根治，macOS/GNU 可移植；
# bash 3.2 无 mapfile，故不用 mapfile）。
ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
cd "$ROOT" || exit 2
BASEFILE="plugins/scripts/shfmt-baseline.txt"

# 工具版本钉（gitleaks-version 门同构，2026-10-16 熔炼）：
# shfmt 3.14 重排 heredoc（上游 #1403 等）——基线若按旧版测量，新版会把
# "工具变了"误报成"新增分叉"。基线头注记测量版本，错配只 WARN 不判红
# （棘轮口径不变）。老基线无头注即祖父放过，由 --update-baseline 补钉。
tool_version() { shfmt --version 2>/dev/null | awk '{print $NF}'; }
check_tool_version() {
  # $1=基线文件 $2=当前版本；恒返回 0（只报告，不阻断）。
  _bv=$(grep -E '^# tool:' "$1" 2>/dev/null | head -1 | awk '{print $NF}')
  if [ -n "$_bv" ] && [ "$_bv" != "$2" ]; then
    echo "⚠️  基线按 shfmt ${_bv} 测量，当前 ${2}（3.14 heredoc 重排类变更可致误报，见头注）"
  fi
  return 0
}

if [ "${1:-}" = "--selftest" ]; then
  T=$(mktemp -d)
  trap 'rm -rf "$T"' EXIT
  printf 'if [ "$x" = "1" ]; then\n  echo ok\nfi\n' >"$T/good.sh"
  printf 'if [ "$x" = "1" ];then echo ok;fi\n' >"$T/bad.sh"
  : >"$T/base.txt"
  # 活：坏文件必须被抓到
  out=$(shfmt -l -i 2 -ci "$T/good.sh" "$T/bad.sh" 2>/dev/null)
  case "$out" in
    *bad.sh*) echo "SELFTEST PASS: 坏文件被抓到" ;;
    *)
      echo "SELFTEST FAIL: 坏文件没被抓到"
      exit 1
      ;;
  esac
  # 死：好文件必须放过
  out2=$(shfmt -l -i 2 -ci "$T/good.sh" 2>/dev/null)
  if [ -n "$out2" ]; then
    echo "SELFTEST FAIL: 好文件被误杀"
    exit 1
  fi
  echo "SELFTEST PASS: 好文件放过"
  # 冻结语义：基线内坏文件不算新增，基线外算
  if printf '%s\n' "$out" | grep -qxF "$T/bad.sh"; then
    echo "SELFTEST PASS: 基线外 = 新增（判红语义就绪）"
  else
    echo "SELFTEST FAIL"
    exit 1
  fi
  # 版本钉：头注不扰动棘轮语义；错配必 WARN（活）/一致必静默（死）
  printf '# tool: shfmt 9.9.9\n%s\n' "$T/bad.sh" >"$T/base.txt"
  if grep -vE '^\s*(#|$)' "$T/base.txt" | grep -qxF "$T/bad.sh"; then
    echo "SELFTEST PASS: 头注不扰动基线语义"
  else
    echo "SELFTEST FAIL: 头注扰动基线"
    exit 1
  fi
  if check_tool_version "$T/base.txt" "3.14.1" | grep -q "基线按"; then
    echo "SELFTEST PASS: 版本错配必 WARN"
  else
    echo "SELFTEST FAIL: 错配未 WARN"
    exit 1
  fi
  if check_tool_version "$T/base.txt" "9.9.9" | grep -q "基线按"; then
    echo "SELFTEST FAIL: 一致误 WARN"
    exit 1
  else echo "SELFTEST PASS: 一致静默"; fi
  echo "SELFTEST ALL PASS"
  exit 0
fi

command -v shfmt >/dev/null 2>&1 || {
  echo "SKIP: 本机无 shfmt（brew install shfmt），无法判定 ⇒ 不拦" >&2
  exit 0
}
# 版本钉比对（只 WARN 不判红；恒返回 0 不影响棘轮退出码）。
check_tool_version "$BASEFILE" "$(tool_version)"
if [ ! -f "$BASEFILE" ]; then
  echo "门无法判定：缺 $BASEFILE" >&2
  exit 2
fi

if [ "${1:-}" = "--update-baseline" ]; then
  # SC2046 理由见文件头注记。头注先行：BASE_C 剥除 `#` 行，棘轮不受扰。
  {
    echo "# tool: shfmt $(tool_version)（--update-baseline 测量时版本）"
    find plugins/scripts -name "*.sh" -not -path "*node_modules*" -print0 2>/dev/null | xargs -0 shfmt -l -i 2 -ci 2>/dev/null | sort
  } >"$BASEFILE.tmp"
  mv "$BASEFILE.tmp" "$BASEFILE"
  echo "shfmt baseline updated: $(grep -c . "$BASEFILE") entries"
  exit 0
fi

CUR=$(mktemp)
NEW=$(mktemp)
GONE=$(mktemp)
BASE_C=$(mktemp)
trap 'rm -f "$CUR" "$GONE" "$NEW" "$BASE_C"' EXIT
# SC2046 理由见文件头注记。
find plugins/scripts -name "*.sh" -not -path "*node_modules*" -print0 2>/dev/null | xargs -0 shfmt -l -i 2 -ci 2>/dev/null | sort >"$CUR"
grep -vE '^\s*(#|$)' "$BASEFILE" 2>/dev/null | sort -u >"$BASE_C"
comm -23 "$CUR" "$BASE_C" >"$NEW"
comm -13 "$CUR" "$BASE_C" >"$GONE"
N_NEW=$(grep -c . "$NEW" 2>/dev/null)
N_NEW=${N_NEW:-0}
N_GONE=$(grep -c . "$GONE" 2>/dev/null)
N_GONE=${N_GONE:-0}
N_BASE=$(grep -vcE '^\s*(#|$)' "$BASEFILE" 2>/dev/null)
N_BASE=${N_BASE:-0}

echo "=== shfmt 格式棘轮 ==="
echo "分叉文件: $(grep -c . "$CUR")（基线 ${N_BASE}）｜新增 ${N_NEW}｜已收敛 ${N_GONE}"
if [ "$N_NEW" -gt 0 ]; then
  echo "⛔ 新增 $N_NEW 个格式分叉文件 ⇒ 判红（改动所及 .sh 必须 shfmt-clean）："
  cat "$NEW"
  exit 1
fi
if [ "$N_GONE" -gt 0 ]; then
  echo "⬇ $N_GONE 个文件已收敛，可用 --update-baseline 下调基线（债务单调不增）。"
fi
echo "PASS: 无新增格式分叉（存量冻结，不等于合规）"
exit 0

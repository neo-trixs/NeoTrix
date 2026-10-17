#!/usr/bin/env bash
# rev-list 输出定长 hex 无空格；rm 的 </dev/null 已删。
# shellcheck disable=SC2207,SC2217
# nt_bisect_gate.sh — 门首红二分定位器（Anthropic Scion S2-3 熔炼：automated bisect via cheap API）
#
# ## 为什么要有这道门
#
# 找"门从哪个提交开始变红"时，人工逐个 checkout 跑门又慢又污染主树。
# 本脚本在 [good, bad] 上二分，探针次数 O(log n)，且每次探针都在 /tmp 的
# 临时 worktree 里跑——主树零触碰。
#
# 探针语义（fail-closed：探针跑不起来不硬分）：
#   门 exit 0 = GOOD；exit 1 = BAD；exit >= 2 = INCONCLUSIVE（中止，本脚本 exit 2）。
#
# ## 用法
#
#   bash plugins/scripts/ops/nt_bisect_gate.sh <门脚本路径> <good-ref> [bad-ref=HEAD]
#   bash plugins/scripts/ops/nt_bisect_gate.sh --selftest
#
# 门脚本路径按仓根相对路径解释（仓外绝对路径拒绝）。每轮探针打印
# `probe <短sha> <GOOD|BAD>`；结束打印 `BISECT: first bad = <sha> <subject>`；
# [good, bad] 全绿则打印 `BISECT: no bad commit ...` 并 exit 0。
#
# 前置检查（任一不满足即 exit 2 拒绝）：
#   P1 门脚本在 good/bad 两端都必须存在（git show 缺失即拒；区间中间缺门则
#      该轮探针 exit 127 ⇒ INCONCLUSIVE 中止，不硬分）；
#   P2 good 端跑门必须绿（已红则无法二分）；
#   P3 good 必须是 bad 的祖先，否则不是线性区间。
#
# 清理纪律：探针 worktree 一律 `git worktree remove --force` 回收，
# 不直接删目录；worktree 建失败即 exit 2（fail-closed）。
#
# ## selftest（AGENTS.md：新门必须先证明自己会失败）
#
# /tmp 建迷你仓（init + 3 提交：前 2 门绿第 3 门红，门 = grep marker 的 toy sh）；
# 断言首坏 == 第 3 提交；断言主树 `git status --porcelain` 前后一致（无新增）；
# 断言 worktree 无残留（主仓与迷你仓的 `git worktree list` 均不含 nt-bisect，
# 且 /tmp 下无本轮探针目录/日志）；另追加第 4 个红提交，断言 good 端已红 exit 2。
#
# bash-3.2-safe：只用索引数组与经典展开，不用关联数组等新特性。
set -uo pipefail

ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
REPO="$ROOT"
REL=""
MINI_DIR=""

usage() {
  echo "用法：" >&2
  echo "  bash $0 <门脚本路径> <good-ref> [bad-ref=HEAD]" >&2
  echo "  bash $0 --selftest" >&2
}

# 门路径归一化为仓根相对路径；仓外绝对路径拒绝（exit 2）。
normalize_gate_path() {
  local _p
  _p="$1"
  while :; do
    case "$_p" in
      ./*) _p="${_p#./}" ;;
      *) break ;;
    esac
  done
  case "$_p" in
    /*)
      case "$_p" in
        "$ROOT"/*) _p="${_p#$ROOT/}" ;;
        *)
          echo "门路径必须在仓内（给仓根相对路径）: $1" >&2
          return 2
          ;;
      esac
      ;;
  esac
  if [ -z "$_p" ]; then
    echo "门路径为空" >&2
    return 2
  fi
  printf '%s\n' "$_p"
  return 0
}

# 单轮探针：临时 worktree 建→跑门→回收。stdout 打 probe 行；
# 返回 0=GOOD，1=BAD，2=INCONCLUSIVE（fail-closed 中止）。
probe_commit() {
  local _sha _short _wt _log _rc
  _sha="$1"
  _short="$(git -C "$REPO" rev-parse --short "$_sha" 2>/dev/null)" || {
    echo "rev-parse 失败，中止（fail-closed）: $_sha" >&2
    return 2
  }
  _wt="/tmp/nt-bisect-$$-${_short}"
  if ! git -C "$REPO" worktree add --detach "$_wt" "$_sha" >/dev/null 2>&1; then
    echo "worktree 建立失败，中止（fail-closed）: $_short" >&2
    return 2
  fi
  _log="/tmp/nt-bisect-$$-probe-${_short}.log"
  ( cd "$_wt" || exit 2; bash "$REL" >"$_log" 2>&1 )
  _rc=$?
  if ! git -C "$REPO" worktree remove --force "$_wt" >/dev/null 2>&1; then
    echo "worktree 回收失败，中止（fail-closed）: $_wt" >&2
    rm -f "$_log"
    return 2
  fi
  if [ "$_rc" -eq 0 ]; then
    echo "probe $_short GOOD"
    rm -f "$_log"
    return 0
  fi
  if [ "$_rc" -eq 1 ]; then
    echo "probe $_short BAD"
    rm -f "$_log"
    return 1
  fi
  echo "probe $_short INCONCLUSIVE(exit=$_rc)"
  echo "探针在 $_short 未能跑起来（exit=${_rc}），中止（fail-closed）。门输出头 20 行：" >&2
  sed -n '1,20p' "$_log" >&2
  rm -f "$_log"
  return 2
}

# 二分主体：$1=仓根相对门路径，$2=good-ref，$3=bad-ref。
do_bisect() {
  REL="$1"
  local _good_ref _bad_ref _good _bad _n _rc _lo _hi _mid _first _subject
  _good_ref="$2"
  _bad_ref="$3"
  _good="$(git -C "$REPO" rev-parse --verify "${_good_ref}^{commit}" 2>/dev/null)" || {
    echo "good-ref 解析失败: $_good_ref" >&2
    return 2
  }
  _bad="$(git -C "$REPO" rev-parse --verify "${_bad_ref}^{commit}" 2>/dev/null)" || {
    echo "bad-ref 解析失败: $_bad_ref" >&2
    return 2
  }
  if ! git -C "$REPO" show "${_good}:${REL}" >/dev/null 2>&1; then
    echo "门 ${REL} 在 good 端 ${_good_ref} 不存在，拒绝二分" >&2
    return 2
  fi
  if ! git -C "$REPO" show "${_bad}:${REL}" >/dev/null 2>&1; then
    echo "门 ${REL} 在 bad 端 ${_bad_ref} 不存在，拒绝二分" >&2
    return 2
  fi
  if ! git -C "$REPO" merge-base --is-ancestor "$_good" "$_bad" >/dev/null 2>&1; then
    echo "good 端不是 bad 端祖先（非线性区间），拒绝二分" >&2
    return 2
  fi
  _n="$(git -C "$REPO" rev-list --count "${_good}..${_bad}" 2>/dev/null)" || {
    echo "rev-list 失败，中止" >&2
    return 2
  }
  if [ "$_n" -eq 0 ]; then
    echo "空区间（good 与 bad 无提交差），拒绝二分" >&2
    return 2
  fi
  probe_commit "$_good"
  _rc=$?
  if [ "$_rc" -eq 1 ]; then
    echo "good 端跑门已红，无法二分，拒绝" >&2
    return 2
  fi
  if [ "$_rc" -ne 0 ]; then
    return 2
  fi
  # mapfile 改写在 bash 3.2 下可用但收益为零，风险是改动 bisect 核心循环。
  COMMITS=( $(git -C "$REPO" rev-list --reverse "${_good}..${_bad}") )
  _n=${#COMMITS[@]}
  probe_commit "${COMMITS[$((_n - 1))]}"
  _rc=$?
  if [ "$_rc" -eq 0 ]; then
    echo "BISECT: no bad commit in range [${_good}..${_bad}]（bad 端仍绿）"
    return 0
  fi
  if [ "$_rc" -ne 1 ]; then
    return 2
  fi
  _lo=-1
  _hi=$((_n - 1))
  while [ $((_hi - _lo)) -gt 1 ]; do
    _mid=$(( (_lo + _hi) / 2 ))
    probe_commit "${COMMITS[$_mid]}"
    _rc=$?
    if [ "$_rc" -eq 0 ]; then
      _lo=$_mid
    elif [ "$_rc" -eq 1 ]; then
      _hi=$_mid
    else
      return 2
    fi
  done
  _first="${COMMITS[$_hi]}"
  _subject="$(git -C "$REPO" log -1 --format=%s "$_first" 2>/dev/null)"
  echo "BISECT: first bad = $_first $_subject"
  return 0
}

selftest_fail() {
  echo "SELFTEST FAIL: $1" >&2
  if [ -n "${2:-}" ]; then
    printf '%s\n' "$2" >&2
  fi
  if [ -n "${MINI_DIR:-}" ] && [ -d "${MINI_DIR:-}" ]; then
    chmod -R u+w "$MINI_DIR" 2>/dev/null
    rm -r "$MINI_DIR" 2>/dev/null
  fi
  MINI_DIR=""
  REPO="$ROOT"
  return 1
}

run_selftest() {
  local _main_before _main_after _out _rc _line _found _err _c1 _c2 _c3 _c4 _leftover
  MINI_DIR=""
  _main_before="$(git -C "$ROOT" status --porcelain 2>/dev/null)"
  # 模板名刻意避开 nt-bisect 子串，否则迷你仓自身路径会误命中下文的残留 grep。
  MINI_DIR="$(mktemp -d /tmp/ntbs-selftest-XXXXXX)" || {
    echo "SELFTEST FAIL: mktemp 建仓失败" >&2
    return 1
  }
  _err="$MINI_DIR/stderr.log"
  git -C "$MINI_DIR" init -q 2>/dev/null || { selftest_fail "mini 仓 init 失败"; return 1; }
  git -C "$MINI_DIR" config user.email "selftest@localhost" || { selftest_fail "git config 失败"; return 1; }
  git -C "$MINI_DIR" config user.name "nt-bisect-selftest" || { selftest_fail "git config 失败"; return 1; }
  cat > "$MINI_DIR/gate.sh" <<'TOY_GATE_EOF'
#!/bin/sh
# toy 门：marker.txt 含 FAIL 即红（exit 1），否则绿（exit 0）
if grep -q FAIL marker.txt 2>/dev/null; then
  exit 1
else
  exit 0
fi
TOY_GATE_EOF
  ( cd "$MINI_DIR" && printf 'OK-1\n' > marker.txt && git add -A && git commit -qm "c1 green" ) || { selftest_fail "c1 提交失败"; return 1; }
  _c1="$(git -C "$MINI_DIR" rev-parse HEAD)"
  ( cd "$MINI_DIR" && printf 'OK-2\n' > marker.txt && git add -A && git commit -qm "c2 green" ) || { selftest_fail "c2 提交失败"; return 1; }
  _c2="$(git -C "$MINI_DIR" rev-parse HEAD)"
  ( cd "$MINI_DIR" && printf 'FAIL\n' > marker.txt && git add -A && git commit -qm "c3 red" ) || { selftest_fail "c3 提交失败"; return 1; }
  _c3="$(git -C "$MINI_DIR" rev-parse HEAD)"
  REPO="$MINI_DIR"
  _out="$(do_bisect "gate.sh" "$_c1" "$_c3" 2>"$_err")"
  _rc=$?
  if [ "$_rc" -ne 0 ]; then
    selftest_fail "二分应成功（rc=0），实得 rc=$_rc" "$(cat "$_err" 2>/dev/null)"
    return 1
  fi
  _line="$(printf '%s\n' "$_out" | grep 'BISECT: first bad = ' || true)"
  if [ -z "$_line" ]; then
    selftest_fail "未输出 BISECT 首坏行" "$_out"
    return 1
  fi
  _found="$(printf '%s\n' "$_line" | awk '{print $5}')"
  if [ "$_found" != "$_c3" ]; then
    selftest_fail "首坏应为 $_c3，实得 $_found" "$_out"
    return 1
  fi
  echo "SELFTEST PASS: 首坏 == 第 3 提交（${_c3}）"
  ( cd "$MINI_DIR" && printf 'FAIL-again\n' > marker.txt && git add -A && git commit -qm "c4 red" ) || { selftest_fail "c4 提交失败"; return 1; }
  _c4="$(git -C "$MINI_DIR" rev-parse HEAD)"
  _out="$(do_bisect "gate.sh" "$_c3" "$_c4" 2>"$_err")"
  _rc=$?
  if [ "$_rc" -ne 2 ]; then
    selftest_fail "good 端已红应 exit 2，实得 rc=$_rc" "$_out"
    return 1
  fi
  echo "SELFTEST PASS: good 端已红 ⇒ exit 2"
  _main_after="$(git -C "$ROOT" status --porcelain 2>/dev/null)"
  if [ "$_main_before" != "$_main_after" ]; then
    selftest_fail "主树 status 出现新增" "$_main_after"
    return 1
  fi
  echo "SELFTEST PASS: 主树无新增"
  if git -C "$ROOT" worktree list 2>/dev/null | grep -q "nt-bisect"; then
    selftest_fail "主仓 worktree 残留" "$(git -C "$ROOT" worktree list)"
    return 1
  fi
  if git -C "$MINI_DIR" worktree list 2>/dev/null | grep -q "nt-bisect"; then
    selftest_fail "迷你仓 worktree 残留" "$(git -C "$MINI_DIR" worktree list)"
    return 1
  fi
  _leftover="$(ls -d /tmp/nt-bisect-$$-* 2>/dev/null || true)"
  if [ -n "$_leftover" ]; then
    selftest_fail "/tmp 探针残留" "$_leftover"
    return 1
  fi
  echo "SELFTEST PASS: worktree 无残留"
  chmod -R u+w "$MINI_DIR" 2>/dev/null
  rm -r "$MINI_DIR" 2>/dev/null
  MINI_DIR=""
  REPO="$ROOT"
  echo "SELFTEST: all green"
  return 0
}

if [ $# -eq 0 ]; then
  usage
  exit 2
fi
case "$1" in
  --selftest)
    run_selftest
    exit $?
    ;;
  -h|--help|help)
    usage
    exit 0
    ;;
esac
if [ $# -lt 2 ]; then
  usage
  exit 2
fi
GATE_ARG="$1"
GOOD_REF="$2"
BAD_REF="HEAD"
if [ $# -ge 3 ]; then
  BAD_REF="$3"
fi
if ! git -C "$ROOT" rev-parse --show-toplevel >/dev/null 2>&1; then
  echo "不在 git 仓内，拒绝运行" >&2
  exit 2
fi
REL="$(normalize_gate_path "$GATE_ARG")" || exit 2
do_bisect "$REL" "$GOOD_REF" "$BAD_REF"
exit $?
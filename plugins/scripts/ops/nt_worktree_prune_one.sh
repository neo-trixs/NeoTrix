#!/bin/sh
# nt_worktree_prune_one.sh — 定向回收**单个** worktree（2026-10-18 新增）
#
# 背景：`nt_worktree_gate.sh prune --force` 为**全量**语义（无单目标参数），
# 2026-10-17 实测跨窗误删风险（把别的窗口的活动 worktree 一并收走）。
# 本脚本补齐「只删这一个」安全路径，闸门按 R-DISK-2/5 收紧：
#   闸① dirty=0：`git status --porcelain` 非空即拒（先 patch/提交，或走 gate 的
#        patch 兜底流程）
#   闸② 静默 ≥3h：180 分钟内有文件变动即拒（--now 显式覆盖；用于刚建的
#        合成/自窗 worktree）
# 删除动作只调 `git worktree remove`（无 --force）——git 自带脏树拒删兜底。
# 退出码：0 成功 | 2 用法 | 3 非本仓 worktree/主树/不存在 | 4 脏 | 5 近3h活跃 | 6 删除失败
# 自测：`--selftest`（合成夹具，活态须删对、死态须拒）
set -u

REPO=$(git rev-parse --show-toplevel 2>/dev/null) || {
  echo "ERROR: 非 git 仓库"
  exit 2
}

usage() { echo "[usage] nt_worktree_prune_one.sh <worktree-path> [--now] | --selftest"; }

# ---------- 合成夹具自测 ----------
if [ "${1:-}" = "--selftest" ]; then
  TMPR=${TMPDIR:-/tmp}/nt-wt-one-$$
  mkdir -p "$TMPR" || exit 2
  trap 'cd "$REPO" 2>/dev/null; git worktree remove --force "$TMPR/a" >/dev/null 2>&1; git worktree remove --force "$TMPR/b" >/dev/null 2>&1; git worktree prune >/dev/null 2>&1; rm -rf "$TMPR"' EXIT INT TERM
  cd "$REPO" || exit 2
  git worktree add --detach "$TMPR/a" HEAD >/dev/null 2>&1 || {
    echo "SELFTEST FAIL: 无法建合成 worktree a"
    exit 1
  }
  git worktree add --detach "$TMPR/b" HEAD >/dev/null 2>&1 || {
    echo "SELFTEST FAIL: 无法建合成 worktree b"
    exit 1
  }
  fails=0
  # 活态1：新鲜干净无 --now → 活跃闸拒（rc=5）
  sh "$0" "$TMPR/a" >/dev/null 2>&1
  rc=$?
  [ "$rc" = 5 ] || {
    echo "SELFTEST FAIL: 活跃闸未触发 (rc=$rc 期望 5)"
    fails=1
  }
  # 死态2：脏 + --now → 脏闸仍拒（rc=4，脏优先于活跃）
  echo x >"$TMPR/a/dirty-flag"
  sh "$0" "$TMPR/a" --now >/dev/null 2>&1
  rc=$?
  [ "$rc" = 4 ] || {
    echo "SELFTEST FAIL: 脏闸未触发 (rc=$rc 期望 4)"
    fails=1
  }
  rm -f "$TMPR/a/dirty-flag"
  # 活态3：干净 + --now → 删 a；b 必须存留（定向性实证）
  sh "$0" "$TMPR/a" --now >/dev/null 2>&1
  rc=$?
  [ "$rc" = 0 ] || {
    echo "SELFTEST FAIL: 定向删除失败 (rc=$rc 期望 0)"
    fails=1
  }
  [ -d "$TMPR/a" ] && {
    echo "SELFTEST FAIL: a 未被删除"
    fails=1
  }
  [ -d "$TMPR/b" ] || {
    echo "SELFTEST FAIL: b 被误删（非定向）"
    fails=1
  }
  # 死态4：不存在目标 → rc=3
  sh "$0" "$TMPR/nope" --now >/dev/null 2>&1
  rc=$?
  [ "$rc" = 3 ] || {
    echo "SELFTEST FAIL: 不存在目标 rc=$rc 期望 3"
    fails=1
  }
  [ "$fails" = 0 ] && echo "SELFTEST PASS" || echo "SELFTEST FAIL"
  exit "$fails"
fi

# ---------- 正式路径 ----------
WT=${1:-}
NOW=0
[ -n "$WT" ] || {
  usage
  exit 2
}
[ "${2:-}" = "--now" ] && NOW=1
[ -d "$WT" ] || {
  echo "ERROR: 目标不存在: $WT"
  exit 3
}
ABS=$(cd "$WT" 2>/dev/null && pwd -P) || {
  echo "ERROR: 无法进入: $WT"
  exit 3
}
[ "$ABS" = "$REPO" ] && {
  echo "ERROR: 这是主工作树，拒绝"
  exit 3
}
git -C "$REPO" worktree list --porcelain | awk -v p="$ABS" '$1=="worktree" && $2==p {found=1} END{exit !found}' ||
  {
    echo "ERROR: 非本仓注册 worktree: $ABS"
    exit 3
  }

DIRT=$(git -C "$ABS" status --porcelain 2>/dev/null | head -1)
[ -n "$DIRT" ] && {
  echo "REFUSE: 脏 worktree(R-DISK-2 先 patch/提交): $DIRT"
  exit 4
}

if [ "$NOW" = 0 ]; then
  HOT=$(find "$ABS" -mmin -180 -type f -not -name .git -not -path '*/target/*' 2>/dev/null | head -1)
  [ -n "$HOT" ] && {
    echo "REFUSE: 近 3h 有活动(R-DISK 窗口未收工): $HOT ; 确认后再来或显式 --now"
    exit 5
  }
fi

cd "$REPO" || exit 6
ERRF=${TMPDIR:-/tmp}/nt-wt-one-err.$$
if git worktree remove "$ABS" 2>"$ERRF"; then
  rm -f "$ERRF"
  git worktree prune >/dev/null 2>&1
  echo "[prune-one] removed: $ABS"
  exit 0
else
  head -2 "$ERRF" >&2
  rm -f "$ERRF"
  echo "ERROR: git worktree remove 失败(可能有 ignored 残留,人工核后 --force)"
  exit 6
fi

#!/usr/bin/env bash
# nt_worktree_autoclean.sh — 工作树自动清退机制（2026-10-14）
#
# ## 为什么需要
# 本仓反复出现 worktree 堆积：2026-09-28 实测 22 个 worktree 占 28G、
# 850 处未提交改动不在任何提交里。detached HEAD 的临时 worktree 用完即弃，
# 但人不会记得删 —— 磁盘和 `git worktree list` 的噪音持续累积。
#
# ## 双闸判据（与 AGENTS.md 一致）
# 一个 worktree 可安全删除，当且仅当：
#   ① `git -C <wt> status --porcelain` 为空（无未提交改动）
#   ② `git branch -a --contains <HEAD>` 非空（HEAD 已 merge 到某分支）
# 任一不满足 ⇒ 报告，不删。
#
# ## 用法
#   bash nt_worktree_autoclean.sh              # advisory：报告 + 删安全的
#   bash nt_worktree_autoclean.sh --dry-run    # 只报告，不删
#   bash nt_worktree_autoclean.sh --strict     # 有脏/未 merge 的 worktree ⇒ rc=1
#
# ## 接线
#   Makefile: `make wt-clean` / `make wt-clean-dry`
#   git hook: post-checkout 时自动调 --drun-run（⛔ 不接 --strict，
#      checkout 新分支后旧 worktree 的 HEAD 可能短暂"未 merge"）
#
# ⛔ 本脚本唯一写入面是 `git worktree remove`，不碰主 target/、不碰任何其他文件。

set -uo pipefail

ROOT=$(git rev-parse --show-toplevel 2>/dev/null) || {
  echo "[autoclean] ERROR: 不在 git 仓库内"; exit 2;
}
cd "$ROOT" || exit 2

DRY_RUN=0
STRICT=0
for arg in "$@"; do
  case "$arg" in
    --dry-run) DRY_RUN=1 ;;
    --strict)  STRICT=1 ;;
    -h|--help) sed -n '2,25p' "$0"; exit 0 ;;
    *) echo "[autoclean] unknown arg: $arg" >&2; exit 2 ;;
  esac
done

echo "=== NeoTrix worktree autoclean ==="
echo "root: $ROOT"
echo

REMOVED=0
KEPT_DIRTY=0
KEPT_UNMERGED=0

# 遍历除主工作树外的所有 worktree
while IFS= read -r wt_path; do
  [ -z "$wt_path" ] && continue
  [ "$wt_path" = "$ROOT" ] && continue

  # 跳过已不存在的（竞态保护）
  [ -d "$wt_path" ] || continue

  name=$(basename "$wt_path")
  head=$(git -C "$wt_path" rev-parse --short HEAD 2>/dev/null || echo "?")
  branch=$(git -C "$wt_path" branch --show-current 2>/dev/null || echo "(detached)")

  # 闸①：干净？
  dirty=$(git -C "$wt_path" status --porcelain 2>/dev/null | grep -c . || true)
  dirty=${dirty:-0}

  # 闸②：已 merge？
  contained=$(git branch -a --contains "$head" 2>/dev/null | grep -v "HEAD" | grep -v "^\*" | head -n 1 || true)
  merged=$([ -n "$contained" ] && echo 1 || echo 0)

  if [ "$dirty" -gt 0 ]; then
    KEPT_DIRTY=$((KEPT_DIRTY+1))
    echo "  KEEP (dirty=$dirty): $name [$head] $branch"
    [ "$STRICT" -eq 1 ] && rc=1
    continue
  fi

  if [ "$merged" -eq 0 ]; then
    KEPT_UNMERGED=$((KEPT_UNMERGED+1))
    echo "  KEEP (unmerged): $name [$head] $branch"
    [ "$STRICT" -eq 1 ] && rc=1
    continue
  fi

  # 双闸通过 → 安全删除
  if [ "$DRY_RUN" -eq 1 ]; then
    echo "  DRY-RUN remove: $name [$head] (merged into $contained)"
  else
    if git worktree remove --force "$wt_path" 2>/dev/null; then
      echo "  REMOVED: $name [$head] (merged into $contained)"
      REMOVED=$((REMOVED+1))
    else
      echo "  FAIL (remove error): $name [$head]"
      [ "$STRICT" -eq 1 ] && rc=1
    fi
  fi
done < <(git worktree list --porcelain | grep "^worktree " | sed 's/^worktree //')

echo
echo "=== summary: removed=$REMOVED kept_dirty=$KEPT_DIRTY kept_unmerged=$KEPT_UNMERGED ==="

# rc 变量可能在子shell里丢失，用全局标志
if [ "$STRICT" -eq 1 ]; then
  if [ "$KEPT_DIRTY" -gt 0 ] || [ "$KEPT_UNMERGED" -gt 0 ]; then
    echo "[autoclean] FAIL(strict): $KEPT_DIRTY dirty + $KEPT_UNMERGED unmerged worktree(s)"
    exit 1
  fi
fi

exit 0

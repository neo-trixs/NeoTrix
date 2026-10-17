#!/bin/sh
# NeoTrix git-hook —— TODO.yml 蜕皮门（pre-commit 薄封装）
#
# 2026-10-17 重写（旧版职责已死）：
#   旧版检查「TODO.md 与 TODO.yml 同步」并运行 `neotrix todo sync`。
#   ⛔ 两者都已不存在：TODO.md 已删；`neotrix todo sync` 随 kanban 一并移除
#   （neotrix-core/src/entry/todo.rs 实测返回 Err）——旧版属于
#   「谎称自己不存在的机制」（DOCUMENTATION-MAP.md §四 规则 3 的反例）。
#
# 新职责（判据全部委托正典门 plugins/scripts/ops/nt_molt.py，本脚本不复刻逻辑）：
#   本次提交包含 TODO.yml 时，校验**将要入库的 index 版本**必须过
#   `nt_molt.py --check`：只存未完成项（done 残留即红）、头数字与条目数一致、
#   id 唯一、日期合法。违规 ⇒ 拒绝提交并给出 `--apply` 修法（⛔ 不自动改写）。
#
# 安装（二选一）：
#   ① 本仓活链路（推荐）：
#      ln -sf ../../plugins/scripts/pre-commit-naming-check.sh .git/hooks/pre-commit
#      —— 已内含本门（⑤ 段）；本脚本保留为独立薄封装。
#   ② 仅要本门：
#      ln -sf ../../plugins/skills/dev-tools/git-hook/git-hook.sh .git/hooks/pre-commit
#      （--relative 目标 = 从仓库根数的本文件路径）

PROJECT_ROOT=$(git rev-parse --show-toplevel 2>/dev/null)
[ -z "$PROJECT_ROOT" ] && exit 0
cd "$PROJECT_ROOT" || exit 0

git diff --cached --name-only --diff-filter=ACM | grep -qx "TODO.yml" || exit 0

_molt_tmp="${TMPDIR:-/tmp}/nt_todo_molt_hook.$$"
git show ":TODO.yml" > "$_molt_tmp" 2>/dev/null || {
    rm -f "$_molt_tmp"
    exit 0
}

if ! python3 plugins/scripts/ops/nt_molt.py --check --file "$_molt_tmp"; then
    echo "[GIT-HOOK] ⛔ TODO.yml 蜕皮门未过：完成/取消条目须退场（⛔ 不写 done 状态）。"
    echo "[GIT-HOOK] 修法：python3 plugins/scripts/ops/nt_molt.py --apply 后重新 git add TODO.yml"
    rm -f "$_molt_tmp"
    exit 1
fi
rm -f "$_molt_tmp"
exit 0

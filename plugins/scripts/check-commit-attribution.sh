#!/usr/bin/env bash
# check-commit-attribution.sh — 提交归属门的 shell 包装（2026-10-21）
#
# 为什么要有这层壳（不是多余）：
#   元门 `check-gate-satisfiable.sh` 的**发现口径** = `plugins/scripts/check-*.sh`
#   **且文件内含字面 `--strict`**。判据本体在
#   `plugins/scripts/ops/nt_commit_attribution.py` —— 只放 ops/ 的 py 不进
#   主循环（同型先例见 gate-registry.tsv 的 hooks-consistency / capability-duplication 行）。
#   ⇒ 壳 + 登记行改指封装。判据**不复刻**，全在 py 侧。
#
# 这道门管什么（背景见 py 侧文件头注）：
#   共享工作树里多个窗口并行改同一个文件，`git commit --only <路径...>` 取的是
#   **工作树内容**（无视 index）⇒ 别的窗口在同一文件上的未提交改动会跟着进
#   本窗的 commit ⇒ 归属被混在一起（本仓 2026-10-21 实测复发两次：
#   4959cf453 与 3227f2671，两次都夹带了别窗在 .github/workflows/ci.yml 上的改动）。
#   ⇒ 本门机械判定：commit 的文件集 ⊆ 本窗声明的路径集；多出来的即「夹带」，
#   逐个点名。可选再给本窗自己的补丁（--patch）⇒ 追加判据「声明的改动必须进了
#   这个 commit」。
#
# 用法: bash plugins/scripts/check-commit-attribution.sh --commit <sha> \
#         --declared <file> [--declared-from-stdin] [--patch <file>] [--strict]
#       bash plugins/scripts/check-commit-attribution.sh --selftest
#   --strict 有夹带/声明的改动没进 commit ⇒ 退出码 1；默认 advisory 只报告。
#   --extra-fatal 把 commit 里超出补丁的改动行也算违例（配合 --strict）。
#   退出码：0 通过 / 1 违例（--strict）/ 2 用法错、IO 错、**判据根本没生效**
#   （声明集为空、commit 不存在、路径集读不出来 ⇒ 宁可 rc=2 也不许假绿）。
#
#   刻意不加 -e：本壳只有一条 exec，-e 在这里是 no-op（同族壳一致）。
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
exec python3 "$ROOT/plugins/scripts/ops/nt_commit_attribution.py" "$@"

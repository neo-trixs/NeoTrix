#!/usr/bin/env bash
# check-tool-entrypoints.sh — 工具入口插件装载门的 shell 包装（2026-10-17）
#
# 为什么要有这层壳（不是多余）：
#   元门 `check-gate-satisfiable.sh` 的发现口径 = `plugins/scripts/check-*.sh`
#   **且文件内含字面 `--strict`**。判据本体在
#   `plugins/scripts/ops/check_tool_entrypoints.py` —— 只放 ops/ 的 py 不进
#   主循环（Q0/Q2 缺席，只剩 Q1b；同型修正先例见 gate-registry.tsv 第 67 行）。
#   ⇒ 壳 + 登记行改指封装。判据（跑轮点反向链上须有装载点；方法跳按唯一
#   方法名建反向边）**不复刻**，全在 py 侧，含 --selftest 四组夹具。
#
# 用法: bash plugins/scripts/check-tool-entrypoints.sh [--strict] [--selftest]
#   --strict 与默认同义（判红即 exit 1；供元门 Q2 与 CI 调用）。
#   ⛔ 刻意不加 -e：本壳只有一条 exec，-e 在这里是 no-op（同族壳一致）。
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
exec python3 "$ROOT/plugins/scripts/ops/check_tool_entrypoints.py" "$@"

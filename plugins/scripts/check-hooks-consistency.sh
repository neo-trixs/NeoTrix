#!/usr/bin/env bash
# check-hooks-consistency.sh — neocode hooks 事件表一致性门的 shell 包装（2026-10-20）
#
# 为什么要有这层壳（不是多余）：
#   元门 `check-gate-satisfiable.sh` 的**发现口径** = `plugins/scripts/check-*.sh`
#   **且文件内含字面 `--strict`**。判据本体在
#   `plugins/scripts/ops/check-hooks-consistency.py` —— 只放 ops/ 的 py 门**不进**
#   主循环（Q0 登记 / Q2 恒红检查缺席，只剩 Q1b 探针；同型先例见
#   `gate-registry.tsv` 第 67 行「只放 ops/*.py 不进主循环」修正）。
#   ⇒ 壳 + 登记行改指封装。判据（HookEvent 枚举 == 已注册触发点 + 留表白名单）
#   **不复刻**，全在 py 侧，含 --selftest 10 个合成夹具。
#
# 用法: bash plugins/scripts/check-hooks-consistency.sh [--strict] [--selftest] [--list]
#   --strict 与默认同义（判红即 exit 1；供元门 Q2 与 CI 调用）。
#   --selftest 跑合成夹具（tempdir，不污染工作树），8 类死态必须各自判红。
#   ⛔ 刻意不加 -e：本壳只有一条 exec，-e 在这里是 no-op（同族壳一致）。
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
exec python3 "$ROOT/plugins/scripts/ops/check-hooks-consistency.py" "$@"

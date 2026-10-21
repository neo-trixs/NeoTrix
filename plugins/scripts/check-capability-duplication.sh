#!/usr/bin/env bash
# check-capability-duplication.sh — 能力重复检测门的 shell 包装（2026-10-21）
#
# 为什么要有这层壳（不是多余）：
#   元门 `check-gate-satisfiable.sh` 的**发现口径** = `plugins/scripts/check-*.sh`
#   **且文件内含字面 `--strict`**。判据本体在
#   `plugins/scripts/ops/nt_capability_duplication.py` —— 只放 ops/ 的 py 门**不进**
#   主循环（同型先例见 gate-registry.tsv 的 hooks-consistency 行修正）。
#   ⇒ 壳 + 登记行改指封装。判据（能力名 ⇒ 允许的实现点数、定义与引用的区分）
#   **不复刻**，全在 py 侧，含 --selftest 合成夹具。
#
# 用法: bash plugins/scripts/check-capability-duplication.sh [--strict] [--selftest] [--list]
#   --strict 与默认同义（判红即 exit 1；供元门 Q2 与 CI 调用）。
#   --selftest 跑合成夹具（tempdir，不污染工作树），死态必须判红、活态必须判绿。
#   刻意不加 -e：本壳只有一条 exec，-e 在这里是 no-op（同族壳一致）。
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
exec python3 "$ROOT/plugins/scripts/ops/nt_capability_duplication.py" "$@"

#!/usr/bin/env bash
# check-neocode-readout.sh : neocode 能力面读数门的 shell 包装（2026-10-21）
#
# 为什么要有这层壳（不是多余）：
#   元门 `check-gate-satisfiable.sh` 的**发现口径** = `plugins/scripts/check-*.sh`
#   **且文件内含字面 `--strict`**。判据本体在
#   `plugins/scripts/ops/nt_neocode_readout.py` : 只放 ops/ 的 py 门**不进**
#   主循环（同型先例见 gate-registry.tsv 里 check-hooks-consistency.sh 那行）。
#   所以是「壳 + 登记行改指封装」。判据（文件数/行数/测试数重算并与基线逐域逐字段
#   比对）**不复刻**，全在 py 侧，含 --selftest 合成夹具。
#
# 用法: bash plugins/scripts/check-neocode-readout.sh [--strict] [--selftest]
#       [--update-baseline] [--root <dir>] [--baseline <file>]
#   --strict 与默认同义（判红即 exit 1；供元门 Q2 与 CI 调用）。
#   --selftest 跑合成夹具（tempdir，不污染工作树），三态必须各自判对：
#   一致判绿 / 某域变大判红并标 DRIFT(+) / 某域变小判红并标 DRIFT(-)。
#   刻意不加 -e：本壳只有一条 exec，-e 在这里是 no-op（同族壳一致）。
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
exec python3 "$ROOT/plugins/scripts/ops/nt_neocode_readout.py" "$@"

#!/usr/bin/env bash
# check-supply-chain.sh — 供给链入口门（薄壳 ≤30 行）
#
# 用途：CI 里跑一次真实巡检；--selftest 跑夹具。
# 核心逻辑在 nt_supply_chain_gate.py；本脚本只做转发。
set -euo pipefail
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
if [[ "${1:-}" == "--selftest" ]]; then
  python3 "$SCRIPT_DIR/ops/nt_supply_chain_gate.py" --selftest
  exit $?
fi
python3 "$SCRIPT_DIR/ops/nt_supply_chain_gate.py"
exit $?

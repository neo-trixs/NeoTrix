#!/usr/bin/env bash
# check-trade-plugin-wiring.sh — 贸易域插件装载点门的 shell 包装
#
# 为什么要有这层壳（不是多余）：
#   `plugins/scripts/check-gate-satisfiable.sh` 只发现 `plugins/scripts/check-*.sh`
#   这一层壳，logic 在 `plugins/scripts/ops/` 的 .py 门它**看不见** ⇒ 无论逻辑多对，
#   制度不执行。本仓已有同型先例：`check-plugin-manifest.sh` 是
#   `check_plugin_manifest.py` 的壳、`check-cli-plugin-descriptors.sh` 是
#   `nt_cli_plugin_probe.py` 的壳 ⇒ 逻辑在 scripts/ops/nt_trade_plugin_wiring.py，
#   这里只 exec。
#
# 判据（T1 载体 / T2 装载点 / T3 家族声明 / T4 登记表 / T5 清单与派发器同数）
# **不复刻**，全在 py 侧。见 py 文件顶部文档。
#
# 用法: bash plugins/scripts/check-trade-plugin-wiring.sh [--strict] [--list] [--selftest]
#   默认 advisory（报告，exit 0）；--strict 任一失败 exit 1。
#   --selftest 跑合成夹具（tempdir，不污染工作树），五类违规必须全判红。
#   刻意不加 -e：本壳只有一条 exec，-e 在这里是 no-op（同族三壳一致）。
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
exec python3 "$ROOT/plugins/scripts/ops/nt_trade_plugin_wiring.py" "$@"

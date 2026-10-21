#!/usr/bin/env bash
# check-clippy-baseline.sh — clippy 逐 crate 清单式棘轮门的 shell 包装（2026-10-21）
#
# 为什么要有这层壳（不是多余）：
#   元门 `check-gate-satisfiable.sh` 的**发现口径** = `plugins/scripts/check-*.sh`
#   **且文件内含字面 `--strict`**。判据本体在
#   `plugins/scripts/ops/nt_clippy_baseline.py` —— 只放 ops/ 的 py 不进
#   主循环（同型先例见 gate-registry.tsv 的 hooks-consistency / capability-duplication 行）。
#   ⇒ 壳 + 登记行改指封装。判据**不复刻**，全在 py 侧。
#
# 这道门管什么（背景见 py 侧文件头注）：
#   CI 的两条 clippy 腿口径不一致（lint.yml 有 workflow 级 RUSTFLAGS=-D warnings ⇒ 判红；
#   ci.yml 没有 ⇒ 不判红），且两条腿都带 --no-deps ⇒ 16 个 workspace crate
#   从未被 lint 过（crates/nt-neocode-rules 积了 20 条存量 lint）。
#   ⇒ 本门把「clippy 判红」变成可棘轮的：存量进基线豁免，只拦新增。
#
# 用法: bash plugins/scripts/check-clippy-baseline.sh [--strict] [--update-baseline]
#       bash plugins/scripts/check-clippy-baseline.sh [--list] [--selftest]
#       bash plugins/scripts/check-clippy-baseline.sh [--crate <name>] [--root <dir>]
#       bash plugins/scripts/check-clippy-baseline.sh [--baseline <file>]
#   默认 advisory（报告，退出码 0）；--strict 有新增 lint ⇒ 退出码 1。
#   --update-baseline 重记基线（棘轮只向下）；--selftest 跑合成夹具（不跑 cargo）。
#   退出码：0 无新增；1 有新增（--strict）；2 用法/IO/采集错。
#
#   刻意不加 -e：本壳只有一条 exec，-e 在这里是 no-op（同族壳一致）。
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
exec python3 "$ROOT/plugins/scripts/ops/nt_clippy_baseline.py" "$@"

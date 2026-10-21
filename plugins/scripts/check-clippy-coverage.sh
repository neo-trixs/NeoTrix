#!/usr/bin/env bash
# check-clippy-coverage.sh — workspace crate 覆盖门（每个 crate 都得进 CI 的 clippy 命令）
#
# 为什么要有这层壳（不是多余）：
#   元门 `check-gate-satisfiable.sh` 的**发现口径** = `plugins/scripts/check-*.sh`
#   **且文件内含字面 `--strict`**。判据本体在
#   `plugins/scripts/ops/nt_clippy_coverage.py` —— 只放 ops/ 的 py 不进
#   主循环（同型先例见 gate-registry.tsv 的 capability-duplication 行）。
#   ⇒ 壳 + 登记行改指封装。判据**不复刻**，全在 py 侧。
#
# 这道门管什么：
#   CI 的 clippy 腿是**手写 crate 名单** ⇒ 新增 crate 不会自动进腿
#   ⇒ 2026-10-21 实测：16 个 workspace crate 里 15 个从未被 CI lint 过
#   （crates/nt-neocode-rules 积了 20 条存量 lint 长期无人发现）。
#   ⇒ 本门以根 Cargo.toml 的 `[workspace] members` 为真源，断言每个 crate
#   都出现在某条 `cargo clippy ... -p <包名>` 里。
#
# 用法: bash plugins/scripts/check-clippy-coverage.sh [--strict] [--selftest] [--root <dir>]
#       bash plugins/scripts/check-clippy-coverage.sh [--workflow-dir <dir>]
#   默认 advisory（报告，退出码 0）；--strict 有 crate 没进腿 ⇒ 退出码 1。
#   --selftest 跑合成夹具（不碰仓库、不跑 cargo；6 态：死/活两态 ＋ 2 个「判据失效⇒rc=2」）。
#   退出码：0 全覆盖；1 有 crate 没进腿（--strict）；2 用法/IO/判据无法判定。
#
#   刻意不加 -e：本壳只有一条 exec，-e 在这里是 no-op（同族壳一致）。
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
exec python3 "$ROOT/plugins/scripts/ops/nt_clippy_coverage.py" "$@"

#!/usr/bin/env bash
# check-toolchain-pin.sh — 工具链钉版一致性门（CI 不得跟着最新 stable 跑）
#
# 为什么要有这层壳（不是多余）：
#   元门 `check-gate-satisfiable.sh` 的**发现口径** = `plugins/scripts/check-*.sh`
#   **且文件内含字面 `--strict`**。判据本体在
#   `plugins/scripts/ops/nt_toolchain_pin.py` —— 只放 ops/ 的 py 不进主循环
#   （同型先例见 gate-registry.tsv 的 capability-duplication 行）。
#   ⇒ 壳 + 登记行改指封装。判据**不复刻**，全在 py 侧。
#
# 这道门管什么（真实事故）：
#   仓库钉版在 rust-toolchain.toml（channel = 1.95.0），但 lint.yml 的 test 腿、
#   performance.yml、bench.yml 都用 `dtolnay/rust-toolchain@stable`
#   ⇒ 装「最新 stable」⇒ **覆盖**仓库钉版 ⇒ CI 跑的工具链 ≠ 本地验证面
#   ⇒「本地 0 告警」不迁移到 CI（run-65/66 两条 clippy 腿因此累积 142 条 deny 双红）。
#   ⇒ 本门以 rust-toolchain.toml 的 channel 为真源，断言每个 workflow 的工具链动作服从它。
#
# 用法: bash plugins/scripts/check-toolchain-pin.sh [--strict] [--selftest] [--root <dir>]
#       bash plugins/scripts/check-toolchain-pin.sh [--workflow-dir <dir>]
#   默认 advisory（报告，退出码 0）；--strict 有违例 ⇒ 退出码 1。
#   --selftest 跑合成夹具（不碰仓库；6 态：死/活两态 ＋ 2 个「判据失效⇒rc=2」）。
#   退出码：0 全部服从钉版；1 有 workflow 不服从（--strict）；2 用法/IO/判据无法判定。
#   豁免：某个步确实需要别的工具链时，在步前加 `# nt-toolchain-pin: exempt <理由>`。
#
#   刻意不加 -e：本壳只有一条 exec，-e 在这里是 no-op（同族壳一致）。
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
exec python3 "$ROOT/plugins/scripts/ops/nt_toolchain_pin.py" "$@"

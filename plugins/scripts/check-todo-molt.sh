#!/usr/bin/env bash
# check-todo-molt.sh — TODO.yml 蜕皮门的 shell 包装（蜕皮制，2026-10-17）
#
# 为什么要有这层壳（不是多余）：
#   `plugins/scripts/check-gate-satisfiable.sh` 按 `plugins/scripts/check-*.sh`
#   + 字面 `--strict` 的**发现口径**决定哪些门进主循环（Q0 登记 / Q2 当前
#   非恒红 / Q1 探针证明能红）。只放在 `plugins/scripts/ops/` 的 py 门它
#   **看不见**：2026-10-17 实测，登记行直指 ops/*.py 时主循环永不覆盖该门，
#   只剩 Q1b（登记表独有行）可探针、且没有 Q2 恒红检查。
#   本仓同型先例：check-claims-numbers.sh / check-plugin-manifest.sh /
#   check-orphan-dirs.sh 均为 ops/*.py 的壳。
#   ⇒ 逻辑在 plugins/scripts/ops/nt_molt.py，这里只 exec。
#
# 判据（R1–R4、advisory 口径）**不复刻**，全在 py 侧。见其顶部文档与
#   `DOCUMENTATION-MAP.md` §四「时态模型」。
#
# 用法: bash plugins/scripts/check-todo-molt.sh [--strict] [--selftest] [--apply] [--file F]
#   --strict 与默认/--check 同义（违规即 exit 1；供元门 Q2 与 CI 调用）。
#   --selftest 跑合成夹具（tempdir，不污染工作树），7 类死态必须各自判红。
#   ⛔ 刻意不加 -e：本壳只有一条 exec，-e 在这里是 no-op（同族壳一致）。
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
exec python3 "$ROOT/plugins/scripts/ops/nt_molt.py" "$@"

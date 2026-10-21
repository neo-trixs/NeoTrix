#!/usr/bin/env bash
# check-test-registration.sh — 死用例检测门的 shell 包装（2026-10-21）
#
# 为什么要有这层壳（不是多余）：
#   元门 `check-gate-satisfiable.sh` 的**发现口径** = `plugins/scripts/check-*.sh`
#   **且文件内含字面 `--strict`。判据本体在
#   `plugins/scripts/ops/nt_test_registration_check.py` —— 只放 ops/ 的 py 门**不进**
#   主循环（Q0 登记 / Q2 恒红检查缺席，只剩 Q1b 探针；同型先例见
#   `gate-registry.tsv` 第 67 行「只放 ops/*.py 不进主循环」修正）。
#   ⇒ 壳 + 登记行改指封装。判据（作用域栈 + 花括号配平 ⇒ 找「永不注册进
#   测试清单」的 `#[test]` 用例）**不复刻**，全在 py 侧，含 --selftest 7 个
#   合成夹具（死态 4 组判红 + 活态 3 组判绿）。
#
# 这道门守的是本仓踩过的真坑：N3 的回归钉 `child_gate_cannot_widen_beyond_parent_preset`
# 被插进**另一个测试函数内部** ⇒ Rust 允许函数内嵌套 fn ⇒ 编译过、`cargo check` 绿，
# 但嵌套 fn **不注册进测试清单** ⇒ **该用例从未执行**（filter 匹配 0 条才暴露）。
#
# 用法: bash plugins/scripts/check-test-registration.sh [--strict] [--selftest] [--root DIR] [--ext .rs]
#   --strict 与默认同义（判红即 exit 1；供元门 Q2 与 CI 调用）。
#   --selftest 跑合成夹具（tempdir，不污染工作树），死态必须各自判红。
#   --root 指定扫描根（默认仓库根），--ext 指定扩展名过滤（默认 .rs）。
#   刻意不加 -e：本壳只有一条 exec，-e 在这里是 no-op（同族壳一致）。
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
exec python3 "$ROOT/plugins/scripts/ops/nt_test_registration_check.py" "$@"

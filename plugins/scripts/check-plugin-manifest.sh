#!/usr/bin/env bash
# check-plugin-manifest.sh — 插件装载点门的 shell 包装（PLUGIN-ARCH P1）
#
# 为什么要有这层壳（不是多余）：
#   `scripts/check-gate-satisfiable.sh` 第 77 行只发现 `scripts/check-*.sh`，
#   放在 `scripts/ops/` 的 .py 门它**看不见** ⇒ 无论逻辑多对，制度不执行。
#   本仓已有同型先例：`check-cli-plugin-descriptors.sh` 是
#   `nt_cli_plugin_probe.py` 的壳、`check-claims-numbers.sh` 是
#   `nt_claims_numbers.py` 的壳、`check-orphan-dirs.sh` 是 `nt_orphan_dir.py`
#   的壳。⇒ 逻辑在 scripts/ops/check_plugin_manifest.py，这里只 exec。
#
# 判据（C1–C5）**不复刻**，全在 py 侧。见 py 文件顶部文档。
#
# 用法: bash scripts/check-plugin-manifest.sh [--strict] [--list] [--selftest]
#   默认 advisory（报告，exit 0）；--strict 任一失败 exit 1。
#   --selftest 跑合成夹具（tempdir，不污染工作树），四类违规必须全判红。
#   ⛔ 刻意不加 -e：本壳只有一条 exec，-e 在这里是 no-op（同族三壳一致）。
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
exec python3 "$ROOT/plugins/scripts/ops/check_plugin_manifest.py" "$@"
# 2026-10-15 修：399812d27 把门脚本搬到 plugins/scripts/ 后，本行的
# `$ROOT/scripts/ops/...` 成了不存在的路径 ⇒ 门恒退 2（= 恒红的门 = 没有门）。
# 2026-10-17 修：exec 曾丢 `"$@"`（修复文本误漂进本注释）⇒ 经壳 `--strict` 被
# 吞掉、永走 advisory（= 元门 Q2 结构上不可能失败 — 本仓立规打击的形态）。

#!/usr/bin/env bash
# check-trade-audit-wiring.sh — 贸易写端点审计接线门的 shell 包装（R10）
#
# 为什么要有这层壳（同 check-claims-numbers.sh 的理由）：
#   `plugins/scripts/check-gate-satisfiable.sh` 按字面 `--strict` 在
#   `plugins/scripts/check-*.sh` 里**发现**需要非空性证明的门。只放在
#   `plugins/scripts/ops/` 的 py 门它看不见 ⇒ 有探针也不会被元门跑到。
#   ⇒ 逻辑在 plugins/scripts/ops/nt_trade_audit_wiring.py，这里只 exec。
#
# 判据：server.rs 路由表里 post/put/delete/patch 注册的 api::trade_* handler
#       （= 写端点）必须在 api.rs 函数体内含 audit_or_warn（或带理由豁免）。
# 探针：gate-registry.tsv 的 probe_cmd 直接跑 `bash {GATE} --selftest`
#       （内存夹具五向自证，不触碰真实树）。
# 退出码：0 通过 / 1 违规或解析失效 / 2 用法错。
set -uo pipefail
ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
exec python3 "$ROOT/plugins/scripts/ops/nt_trade_audit_wiring.py" "$@"

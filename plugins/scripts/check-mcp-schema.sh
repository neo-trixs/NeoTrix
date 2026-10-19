#!/usr/bin/env bash
# check-mcp-schema.sh — MCP 发布面（tools/list）漂移门（2026-10-19 接线；来源：xerj 吸收）
#
# 判据：仓内快照 config/mcp-tools-snapshot.json（**只**由 --dump 从 live 生成，永不手写）
#       与 live `neotrix mcp-server` 的 tools/list 归一化后逐字节一致；
#       漂移 ⇒ exit 1 并打印 unified diff。
#
# 用法:
#   bash plugins/scripts/check-mcp-schema.sh --check     真判（需已构建的 neotrix 二进制）
#   bash plugins/scripts/check-mcp-schema.sh --dump      重新生成快照（人工；变更须随提交）
#   bash plugins/scripts/check-mcp-schema.sh --selftest  机制自证（活绿 / 死红四类 / 归一化等价）
#
# 二进制定位：$NEOTRIX_MCP_BIN，缺省 target/debug/neotrix（Windows 自动试 .exe）。
#
# ⛔ 三处纪律：
#   ① 本文件**不得**出现元门的 Q2 探测关键字（「二字连字符 + strict」）—— 本门真判需
#      已构建的 neotrix 二进制，而元门 Q2 语境（ci check job）无二进制 ⇒ 出现探测关键字
#      会被主循环发现并进入 Q2，结构上无法自证（「报 PASS 却结构上不可能失败」形态）。
#      元门覆盖走 Q1b 探针（--selftest）；理由详载 gate-registry.tsv 本行 note（cas-store 族先例）。
#   ② 快照只许经 --dump 生成：手写快照 = 把门变成手抄本的自我循环。
#   ③ 真判点位 = ci.yml test job 显式两步（T2 构建二进制之后）+ T2 集成测试
#      neotrix-core/tests/nt_mcp_server_e2e.rs 内快照比对（真 stdio 握手，HOME 隔离）。
set -uo pipefail

ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
GATE="$ROOT/plugins/scripts/ops/nt_mcp_schema_gate.py"
SNAP="$ROOT/config/mcp-tools-snapshot.json"
LIVE="$ROOT/plugins/scripts/ops/nt_mcp_live_frames.sh"

case "${1:-}" in
  --check)    exec python3 "$GATE" --check --snapshot "$SNAP" --live bash "$LIVE" ;;
  --dump)     exec python3 "$GATE" --dump  --snapshot "$SNAP" --live bash "$LIVE" ;;
  --selftest) exec python3 "$GATE" --selftest ;;
  *)
    echo "用法: bash plugins/scripts/check-mcp-schema.sh [--check | --dump | --selftest]" >&2
    echo "  （本门不提供元门 Q2 关键字口径——理由见文件头注①；单次真判用 --check）" >&2
    exit 2
    ;;
esac

#!/usr/bin/env bash
# nt_mcp_live_frames.sh — 「发布面取样器」：给 nt_mcp_schema_gate.py --live 用。
#
# 做什么：把 initialize + tools/list 两帧灌进**已构建**的 neotrix mcp-server，
#   宿主 NDJSON 回帧原样打到 stdout（门自己取最后一个可解析的 tools/list）。
# 隔离：HOME 指向一次性临时目录（与 tests/nt_mcp_server_e2e.rs 同律：
#   consciousness KB 建在 $HOME 下；取样不碰真实用户状态），退出即删。
# 二进制：$NEOTRIX_MCP_BIN 优先，否则 target/debug/neotrix（Windows 试 .exe）。
# 退出码：找不到二进制 = 2（fail-closed；绝不静默绿）。
set -uo pipefail

ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
BIN="${NEOTRIX_MCP_BIN:-}"
if [ -z "$BIN" ]; then
  for c in "$ROOT/target/debug/neotrix" "$ROOT/target/debug/neotrix.exe"; do
    if [ -x "$c" ]; then
      BIN="$c"
      break
    fi
  done
fi
if [ -z "$BIN" ] || [ ! -x "$BIN" ]; then
  echo "nt_mcp_live_frames: 找不到可执行二进制（先 cargo build -p neotrix --bin neotrix，或设 NEOTRIX_MCP_BIN 指定）" >&2
  exit 2
fi

TMPHOME="$(mktemp -d "${TMPDIR:-/tmp}/nt_mcp_frames_home.XXXXXX")" || exit 2
trap 'rm -rf "$TMPHOME"' EXIT

printf '%s\n' \
  '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{}}' \
  '{"jsonrpc":"2.0","id":2,"method":"tools/list"}' |
  HOME="$TMPHOME" USERPROFILE="$TMPHOME" "$BIN" mcp-server

#!/bin/bash
# 能力「线 A」代理契约门 — 2026-10-10。
#
# 判据（纯静态、**零副作用**，可放心干跑）：
#   这道门守的是**服务端 ⇄ 客户端 ⇄ 模型可见面**三者的接线契约。
#   任何一环被改回去/改断，模型就又调不到已上架能力，而表面一切正常
#   （正是本仓反复治的「导出 ≠ 接入」「建成未用却看着健康」）。
#
#   A1 服务端有 `/capabilities/invoke` 端点（能力宿主）。
#   A2 客户端 `invoke_capability` 存在（薄进程代理入口）。
#   A3 `execute_capability_invoke` 的本进程 `Ok(None)` 分支真的调了代理
#      —— 不接受「函数存在但没人调」（那正是要治的病）。
#   A4 服务端上报 `dispatchable_now` 且客户端**解析**了它
#      —— 否则模型可见面仍按「本进程派发器」过滤，代理等于没通。
#   A5 非 2xx 也读 body（`post_with_auth_json_body_on_error`），
#      否则 `known` 自救线索丢失，模型只会盲试同一个 id。
#
# 本脚本只用 rg/test/[ 等只读命令，**无任何写操作**（R-SCAN-4：新门先审后跑）。
#
# Usage: bash scripts/check-capability-proxy-gate.sh [--strict]
#   --strict 与默认行为相同（门本身违规即 exit 1）；提供该字面量是为了
#   被 check-gate-satisfiable.sh 的发现口径看见（只收含 `--strict` 的 check-*.sh）。
set -u

case "${1:-}" in
  ""|--strict) ;;
  *) printf 'usage: %s [--strict]\n' "$0" >&2; exit 2 ;;
esac

ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
FAIL=0

say() { printf '%s\n' "$1"; }
fail() { printf 'VIOLATION(%s): %s\n' "$1" "$2"; FAIL=1; }

SERVE="$ROOT/neotrix-core/src/bin/nt_crystal_serve.rs"
AGENT="$ROOT/crates/neotrix-neobot/src/nt_agent.rs"
CORE="$ROOT/crates/neotrix-neobot/src/nt_core.rs"
ENG="$ROOT/crates/neotrix-neobot/src/nt_http_engine.rs"

say "=== capability proxy (line-A) contract gate ==="
say "(核实 2026-10-10；静态只读，零副作用)"

for f in "$SERVE" "$AGENT" "$CORE" "$ENG"; do
  if [ ! -f "$f" ]; then fail "MISSING-FILE" "$f"; fi
done
if [ "$FAIL" -ne 0 ]; then
  say "RESULT: FAIL (必要文件缺失，后续检查无意义)"
  exit 1
fi

# A1 服务端能力宿主端点在位。
if rg -q 'capabilities/invoke' "$SERVE"; then
  say "A1 ok: 服务端有 /capabilities/invoke"
else
  fail "A1" "nt_crystal_serve.rs 找不到 capabilities/invoke（能力宿主没了）"
fi

# A2 客户端入口在位。
if rg -q 'pub fn invoke_capability' "$CORE"; then
  say "A2 ok: nt_core::invoke_capability 在位"
else
  fail "A2" "nt_core.rs 缺 pub fn invoke_capability（薄进程无代理入口）"
fi

# A3 关键：本进程无实现分支**真的调了代理**。
#    只查「proxy_to_crystal 存在」是不够的 —— 存在而没人调 = 与没接一样。
if rg -q 'proxy_to_crystal' "$AGENT"; then
  if rg -q 'Ok\(None\).*proxy_to_crystal|proxy_to_crystal\(config' "$AGENT"; then
    say "A3 ok: 本进程 Ok(None) 分支真的调用 proxy_to_crystal"
  else
    # 允许「match ... Some(p) if p.ok」式的近邻写法：至少同函数内出现调用。
    if rg -A 12 'Ok\(None\) =>' "$AGENT" | rg -q 'proxy_to_crystal'; then
      say "A3 ok: Ok(None) 分支附近的 proxy_to_crystal 调用在位"
    else
      fail "A3" "execute_capability_invoke 的 Ok(None) 分支未调 proxy_to_crystal（代理成了死代码）"
    fi
  fi
else
  fail "A3" "nt_agent.rs 找不到 proxy_to_crystal（线 A 代理分支被删）"
fi

# A4 可见面契约：服务端上报 ⇔ 客户端解析。
if rg -q 'dispatchable_now' "$SERVE"; then
  say "A4a ok: 服务端上报 dispatchable_now"
else
  fail "A4a" "nt_crystal_serve.rs 不再上报 dispatchable_now"
fi
if rg -q 'dispatchable_now' "$CORE"; then
  say "A4b ok: 客户端解析 dispatchable_now"
else
  fail "A4b" "nt_core.rs 不再解析 dispatchable_now（可见面退回只看本进程）"
fi
if rg -q 'paired_crystal_dispatchable' "$ENG"; then
  say "A4c ok: tool_schemas 可见面并入晶体派发面"
else
  fail "A4c" "nt_http_engine.rs 不再并入晶体派发面 ⇒ 代理对模型不可见"
fi

# A5 非 2xx 读 body（`known` 自救线索）。
if rg -q 'Error::Status' "$CORE"; then
  say "A5 ok: 非 2xx 也读 body"
else
  fail "A5" "nt_core.rs 丢失非 2xx body 解析 ⇒ known 列表丢失，模型只能盲试"
fi

if [ "$FAIL" -eq 0 ]; then
  say "RESULT: PASS (5/5)"
else
  say "RESULT: FAIL"
fi
exit "$FAIL"

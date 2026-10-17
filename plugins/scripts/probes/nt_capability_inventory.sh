#!/bin/bash
# 非空门证明：capability_inventory（P4 台账门；探针 2026-10-17 补 —— 原登记行
# 直接跑门本体、无注入步骤 ⇒ 健康树上 rc 0 而 want 填 1 ⇒ Q1b 误判「探针失败」）。
# 契约（plugins/scripts/probes/_lib.sh）：注入已知违规 → 跑门 → 断言门变红 → 清理。
#
# 本门三条判据各注入一次，覆盖三种**独立**失败模式 —— 只测一条会让另外两条
# 判据的出口永远不亮（变异验证的粒度要件）：
#   注入 #1 处置闭集：第一条 system 的 disposition 改成闭集外值 ⇒ 门须红并指名
#   注入 #2 证据强制：第一条 system 的 evidence 清空          ⇒ 门须红并指名
#   注入 #3 锚点漂移：第一条 system 的 symbol 改成不存在符号   ⇒ 门须红并指名
# ⚠️ 断言必须**指名错误内容**：只判 rc 会自证循环（门可能因别的体系变红）。
# ⚠️ 台账含大量注释，⛔ 不用 toml 库回写（会丢注释）⇒ 逐字段文本替换；
#    每次注入后按 sha256 还原校验，探针失败也不留脏状态（trap）。
set -uo pipefail
cd "$(git rev-parse --show-toplevel 2>/dev/null || (cd "$(dirname "$0")/../../.." && pwd))" || exit 2
. plugins/scripts/probes/_lib.sh

GATE="plugins/scripts/ops/capability_inventory_gate.py"
LEDGER="config/capability_systems.toml"

[ -f "$GATE" ] || PROBE_FAIL "门不存在: $GATE"
[ -f "$LEDGER" ] || PROBE_FAIL "台账不存在: $LEDGER"

cp "$LEDGER" "$LEDGER.probe.bak"
SUM0=$(shasum -a 256 "$LEDGER" | cut -d' ' -f1)

cleanup() {
  if [ -f "$LEDGER.probe.bak" ]; then cp "$LEDGER.probe.bak" "$LEDGER"; fi
  rm -f "$LEDGER.probe.bak"
  return 0
}
trap cleanup EXIT

restore_ledger() {
  cp "$LEDGER.probe.bak" "$LEDGER"
  local now
  now=$(shasum -a 256 "$LEDGER" | cut -d' ' -f1)
  if [ "$now" != "$SUM0" ]; then
    PROBE_FAIL "还原后校验和不符（脏状态！）: ${now} != ${SUM0}"
  fi
}

inject() {  # $1 = kind（disp|evidence|symbol）
  python3 - "$LEDGER" "$1" <<'PY' || PROBE_FAIL "注入失败（fail-closed，未注入则后续「门没红」不可信）: $1"
import pathlib
import re
import sys

p = pathlib.Path(sys.argv[1])
kind = sys.argv[2]
s = p.read_text(encoding='utf-8')
rules = {
    'disp':     (r'^disposition = "[^"]*"$', 'disposition = "probe-illegal"'),
    'evidence': (r'^evidence = ".*"$', 'evidence = ""'),
    'symbol':   (r'^symbol = "[^"]*"$', 'symbol = "pub struct NtProbeNonexistentXyz"'),
}
pat, repl = rules[kind]
m = re.search(pat, s, flags=re.M)
assert m, f"找不到注入点: {kind}"
p.write_text(s[:m.start()] + repl + s[m.end():], encoding='utf-8')
PY
}

run_and_assert() {  # $1 = kind；$2 = 期望报错子串
  local kind="$1" want="$2" out rc
  inject "$kind"
  out=$(python3 "$GATE" 2>&1)
  rc=$?
  if [ "$rc" -eq 0 ]; then
    echo "PROBE-BROKEN: 注入「${kind}」后门仍 exit=0 ⇒ 该判据是空的" >&2
    exit 2
  fi
  if ! printf '%s' "$out" | grep -qF "$want"; then
    echo "PROBE-BROKEN: 门红了但报错内容不对（找不到「${want}」）—— 红的是别的判据:" >&2
    printf '%s\n' "$out" | head -5 >&2
    exit 2
  fi
  echo "PROBE-OK: 注入「${kind}」⇒ 门 exit=${rc} 且指名「${want}」"
  restore_ledger
}

run_and_assert disp     "不在闭集内"
run_and_assert evidence "缺 evidence"
run_and_assert symbol   "锚点漂移"

echo "PROBE-OK: capability_inventory 三判据注入全部按预期变红并指名（每次还原 sha256 一致）"
exit 0

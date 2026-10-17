#!/bin/bash
# 非空门证明：check-executor-registry
# 契约（scripts/probes/_lib.sh）：注入已知违规 → 跑门 → 断言门变红 → 清理。
#
# 注入形态：**把无执行器的能力谎报为 Executable** —— 正是本轮 4 处
# 「上架了但不可用/是桩」的**记账层**形态。
#
# ⚠️ 断言必须**指名该 id**：只判 rc 的话，门若因别处残留而红就会自证循环。
#
# ── 2026-10-17 修（两块根因，均实测） ──────────────────────────────
# ① 注入曾用**串面精确匹配**（`DeclaredOnly` 行 + `},` + 下一条目头）。
#    market.rs 于 2026-10-15 后给每个条目加了 tags / input_schema_json
#    两行 ⇒ 串面失配、python assert 抛异常 —— 而 bash 侧**不看 python 的
#    rc** ⇒ 在**未注入**的树上继续跑门 ⇒ 报「门未报出谎报项」= 把探针
#    自己的缺陷误诊成门的缺陷。
# ② 修法：注入改为**锚定该 id 的正则**（取该 id 之后最近的 DeclaredOnly，
#    re.S + 非贪婪 ⇒ 对字段行增删免疫）；bash 侧 `|| PROBE_FAIL` fail-closed。
set -uo pipefail
cd "$(git rev-parse --show-toplevel 2>/dev/null || (cd "$(dirname "$0")/../../.." && pwd))" || exit 2
. plugins/scripts/probes/_lib.sh

MANIFEST="crates/nt-core-capability-tree/src/market.rs"
ID="NT-MIND::trade::trade_production_logistics"

[ -f "$MANIFEST" ] || PROBE_FAIL "manifest 不存在: $MANIFEST"
BAK="$(mktemp "${TMPDIR:-/tmp}/nt_probe_manifest.XXXXXX")" || PROBE_FAIL "mktemp 失败"

cleanup() {
  cp "$BAK" "$MANIFEST" 2>/dev/null
  rm -f "$BAK"
  return 0
}
trap cleanup EXIT

python3 - "$MANIFEST" "$BAK" "$ID" <<'PY' || PROBE_FAIL "注入脚本失败 ⇒ 未注入（门未报出 ≠ 门有缺陷；fail-closed 防假诊断）"
import re, sys
manifest, bak, entry_id = sys.argv[1], sys.argv[2], sys.argv[3]
s = open(manifest, encoding="utf-8").read()
open(bak, "w", encoding="utf-8").write(s)
pat = re.compile(
    r'(id: "' + re.escape(entry_id) + r'",.*?)executability: Executability::DeclaredOnly',
    re.S,
)
bad, n = pat.subn(r'\1executability: Executability::Executable', s, count=1)
assert n == 1, f"注入点未命中：{entry_id} 之后找不到 DeclaredOnly"
assert bad != s, "替换后内容未变化"
open(manifest, "w", encoding="utf-8").write(bad)
PY

rc=0
out=$(bash plugins/scripts/check-executor-registry.sh --strict 2>&1) || rc=$?
if [ "$rc" -eq 0 ]; then
  PROBE_FAIL "注入谎报后门仍返回 0 ⇒ 门是空的（假门）"
fi
if printf '%s\n' "$out" | grep -qF "$ID"; then
  echo "PROBE-OK: 门变红（exit=${rc}）且指名报出被谎报为 Executable 的 ${ID}"
  exit 0
fi
echo "PROBE-BROKEN: 门红了（exit=${rc}）但未指名注入的 id ⇒ 排除不了自证循环（门可能因别的原因红）" >&2
printf '%s\n' "$out" | tail -8 >&2
exit 2

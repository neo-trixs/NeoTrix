#!/bin/bash
# 非空门证明：check_adr_landing（ADR 落地门，ADR-0006）
# 契约（scripts/probes/_lib.sh）：注入已知违规 → 跑门 → 断言门变红 → 清理。
#
# 注入两态，覆盖本门三条判据里最容易「空转」的一条（Q1 非空）与「恒红」（Q2）：
#   注入 #1  landed 无 commits ⇒ 必须红，且**指名** 9999-probe.md
#   注入 #2  landed + 验不到的 hash ⇒ 必须红
#   注入前后都跑一次「基线门须绿」——否则「注入后红」可能是因为它**本来就红**
#   （恒红门也能通过 assert_gate_red，那正是元门 Q2 要抓的形态）。
#
# 落点选择（照 `_lib.sh` 里 `inject_unwrap_rs` 的口径：**爆炸半径最小**）：
# 注入一个**全新的未跟踪文件** `docs/adr/9999-probe.md`，cleanup 只需 `rm`
# ⇒ **不碰任何 tracked 文件**，不需要逐字节还原 + 校验和。这比改现有 ADR 安全一档。
#
# ⚠️ 断言必须指名：只判 rc 会自证循环（门可能因别的 ADR 变红）。
set -uo pipefail
cd "$(git rev-parse --show-toplevel 2>/dev/null || (cd "$(dirname "$0")/../../.." && pwd))" || exit 2
. plugins/scripts/probes/_lib.sh

GATE="plugins/scripts/ops/check_adr_landing.py"
INJ="docs/adr/9999-probe.md"

[ -e "$INJ" ] && PROBE_FAIL "注入目标已存在（脏树？）: $INJ"

cleanup() { rm -f "$INJ"; return 0; }
trap cleanup EXIT

# ── 前置：门须先是绿的（防「恒红门也能通过 assert_gate_red」）──────────
python3 "$GATE" >/dev/null 2>&1
BASE_RC=$?
if [ "$BASE_RC" -ne 0 ]; then
  PROBE_FAIL "注入前门就是红的（rc=${BASE_RC}）⇒ 本探针无法区分「注入生效」与「本来就红」；先修门或先清违反"
fi

# ── 注入 #1：landed 但无 commits 条目 ──────────────────────────────────
cat > "$INJ" <<'EOF'
# ADR-9999: probe injection

---
status: landed
date: 2026-10-12
supersedes: []
superseded-by: []
---

## Decision Outcome
probe
EOF

OUT=$(python3 "$GATE" --list 2>&1); RC=$?
assert_gate_red "$GATE" "$RC"
echo "$OUT" | grep -q "9999-probe.md" \
  || { echo "PROBE-BROKEN: 门红了但**没指名** 9999-probe.md ⇒ 断言不自证（门可能因别的原因红）" >&2; exit 2; }
echo "PROBE-OK: 门指名了注入的 ADR（landed 无 commits）"
rm -f "$INJ"

# ── 注入 #2：landed + 验不到的 hash ───────────────────────────────────
cat > "$INJ" <<'EOF'
# ADR-9999: probe injection

---
status: landed
date: 2026-10-12
commits: [0000000000000000000000000000000000000000]
supersedes: []
superseded-by: []
---

## Decision Outcome
probe
EOF

OUT=$(python3 "$GATE" --list 2>&1); RC=$?
assert_gate_red "$GATE" "$RC"
echo "$OUT" | grep -q "9999-probe.md" \
  || { echo "PROBE-BROKEN: 门红了但没指名 9999-probe.md（坏 hash 那一态）" >&2; exit 2; }
echo "PROBE-OK: 门指名了注入的 ADR（landed + 验不到的 hash）"

# ── 后置：cleanup 之后门必须恢复绿（探针自身不留脏状态）────────────────
cleanup
python3 "$GATE" >/dev/null 2>&1
POST_RC=$?
[ "$POST_RC" -eq 0 ] || PROBE_FAIL "cleanup 后门仍红（rc=${POST_RC}）⇒ 探针污染了仓库"
echo "PROBE-OK: cleanup 后门恢复绿，探针无残留"
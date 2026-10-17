#!/bin/bash
# 非空门证明：check_capability_liveness（R-P79「导出≠接入」门）
# 契约（scripts/probes/_lib.sh）：注入已知违规 → 跑门 → 断言门变红 → 清理。
#
# # 为什么要注入一个**新文件**而不是改现有模块
#
# 2026-10-12 修门之前，本门对「整体写成 impl 的能力」**结构性隐形**
# （`CALL_RE` 排除前置 `.` + 「方法一律跳过」）⇒ 那时的门对本类缺陷是空的。
# 修好后判据依赖 `WATCHED_MODULES` 里按**文件名 stem** 匹配。
# ⇒ 注入 `neotrix-core/src/sleep.rs`（stem = `sleep`，且 `sleep` 在 WATCHED 里，
#    而仓内**不存在**同名 .rs 文件——真实的只有 `reason/sleep/mod.rs`，stem 是 `mod`）。
# 落点照 `_lib.sh` 里 `inject_unwrap_rs` 的口径选**爆炸半径最小**：
#   - **不碰任何 tracked 文件** ⇒ 不需要逐字节还原 + 校验和比对；
#   - cleanup 只需 `rm`。
#
# ⚠️ 残留风险（与 `_lib.sh` 同一份警告）：`timeout` 默认 SIGTERM ⇒ bash 跑 EXIT trap
#    ⇒ 能还原；但 **SIGKILL ⇒ trap 不跑 ⇒ 残留一个未声明的 .rs**。
#    元门 `check-gate-satisfiable.sh` 的脏树前置检查就是为这个设的。
#
# ⚠️ 断言必须指名：只判 rc 会自证循环（门可能因别的豁免项变化而红）。
set -uo pipefail
cd "$(git rev-parse --show-toplevel 2>/dev/null || (cd "$(dirname "$0")/../../.." && pwd))" || exit 2
. plugins/scripts/probes/_lib.sh

GATE="plugins/scripts/ops/check_capability_liveness.py"
INJ="neotrix-core/src/sleep.rs"
FUNC="nt_probe_dead_liveness"

[ -e "$INJ" ] && PROBE_FAIL "注入目标已存在（脏树？）: $INJ"

cleanup() { rm -f "$INJ"; return 0; }
trap cleanup EXIT

# ── 前置：门须先是绿的（防「恒红门也能通过 assert_gate_red」）──────────
python3 "$GATE" >/dev/null 2>&1
BASE_RC=$?
if [ "$BASE_RC" -ne 0 ]; then
  PROBE_FAIL "注入前门就是红的（rc=${BASE_RC}）⇒ 无法区分「注入生效」与「本来就红」；先清违反或先修门"
fi

# ── 注入：一个零生产调用方的 pub fn ────────────────────────────────────
cat > "$INJ" <<EOF
//! probe injection —— 零调用方的自由函数（stem=\`sleep\` 在 WATCHED_MODULES 里）
pub fn ${FUNC}() -> u8 {
    1
}
EOF

OUT=$(python3 "$GATE" --list 2>&1); RC=$?
assert_gate_red "$GATE" "$RC"
echo "$OUT" | grep -q "$FUNC" \
  || { echo "PROBE-BROKEN: 门红了但**没指名** $FUNC ⇒ 断言不自证（门可能因别的原因红）" >&2; exit 2; }
echo "PROBE-OK: 门指名了注入的死函数 $FUNC"

# ── 后置：cleanup 之后门必须恢复绿（探针自身不留脏状态）────────────────
cleanup
python3 "$GATE" >/dev/null 2>&1
POST_RC=$?
[ "$POST_RC" -eq 0 ] || PROBE_FAIL "cleanup 后门仍红（rc=${POST_RC}）⇒ 探针污染了仓库"
[ -e "$INJ" ] && PROBE_FAIL "注入文件未被清理: $INJ"
echo "PROBE-OK: cleanup 后门恢复绿，注入文件已清除，探针无残留"
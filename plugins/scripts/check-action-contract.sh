#!/bin/bash
# 动作契约门 — test-action job 的可满足替代（2026-10-19 立，run-66 定性产物）
#
# 背景（run-63/64/65 实证，不是推演）：
#   ci.yml 的 test-action job 直接 `uses: ./.github/actions/neotrix-action`
#   ⇒ 复合动作 Install 步 curl 一个**三重不存在**的地址（org 不存在、仓不存在、
#   其中也无 scripts/install.sh —— curl: (22) 404 单次实证）⇒ 该 job 0m06s 恒红。
#   且本仓**无任何 GitHub releases**、CI 无真实 LLM key ⇒ 端到端 `neotrix exec`
#   用例**结构上不可满足**。本门 = 可满足的契约自检：结构性断言 + 死链回归 +
#   安装两态标记；发布通道就绪后另开单恢复端到端（TODO.yml test-action-install-url）。
#
# 断言（同一 .github/actions/neotrix-action/action.yml；$1 可覆盖路径供探针注入）：
#   ① runs.using = composite
#   ② inputs.prompt 存在
#   ③ 有 Install 步（name: Install NeoTrix）
#   ④ 安装两态：含 NEOTRIX_INSTALL_FROM_SOURCE 标记（源码态 / 显式失败态）
#   ⑤ 无历史死链 URL（github.com/neotrix/neotrix 或 raw.githubusercontent.com/neotrix/）
# 注：本门只做文本级契约断言，**不执行**任何被检查内容（R-SCAN-4 同构）。
set -uo pipefail
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
# 本门恒 strict（无 advisory 态）；接受 --strict 仅为并入元门 check-gate-satisfiable
# 的主循环 Q2+Q1（该循环按文件内 "--strict" 字面量枚举）。$1（非 flag）可覆盖路径。
A=""
for _arg in "$@"; do
  case "$_arg" in
    --strict) : ;;
    *) A="$_arg" ;;
  esac
done
A="${A:-$ROOT/.github/actions/neotrix-action/action.yml}"
rc=0
fail() {
  echo "❌ check-action-contract: $1"
  rc=1
}

[ -f "$A" ] || {
  echo "❌ check-action-contract: action.yml 不存在: $A"
  exit 1
}

grep -qE "using: *'?composite'?" "$A" || fail "runs.using 不是 composite"
grep -qE '^  prompt:' "$A" || fail "缺少 inputs.prompt"
grep -q 'Install NeoTrix' "$A" || fail "缺少 Install 步"
grep -q 'NEOTRIX_INSTALL_FROM_SOURCE' "$A" || fail "安装步缺少两态标记 NEOTRIX_INSTALL_FROM_SOURCE（源码态/显式失败态）"

# 死链：org `neotrix` 从不存在（404 实证）—— 两个字形都不允许再出现
if grep -n 'github\.com/neotrix/neotrix\|raw\.githubusercontent\.com/neotrix/' "$A"; then
  fail "action.yml 含历史死链 URL（org/仓/路径三重不存在；404 实证）—— 命中行见上"
fi

if [ "$rc" -eq 0 ]; then
  echo "✅ check-action-contract: PASS（composite + prompt + Install + 两态标记 + 无死链）"
else
  echo "FAIL: action.yml 契约不再满足（test-action job 会红）"
fi
exit "$rc"

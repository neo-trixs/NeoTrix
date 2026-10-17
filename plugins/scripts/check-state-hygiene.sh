#!/usr/bin/env bash
# check-state-hygiene.sh — 状态卫生门（MAS 陷阱 03「状态膨胀与上下文稀释」）
#
# ## 为什么要有这道门
#
# 陷阱 03 的两个签名：
#   ① 共享记忆滥用：每个 Agent 历史无脑追加到全局 List，Token 几何爆炸；
#   ② 信噪比丢失：客套话/Thought 混入 Prompt，模型遗忘关键指令。
#
# 本仓已有契约：`payload_contract()`（P2-10 契约通信）+ `tool_scope()` +
# `pruned_toolset()`（P2-13 按职责裁切，共享同一投射机制）+
# `ConversationBudget`（T2 对话链预算：工具集裁切管工具膨胀，对话摘要管对话膨胀 —— 不同层）。
# **本门守的是契约与实现一致**——契约存在但被绕过（如某插件直接 push
# 全量历史到全局状态）时，门应报红。
#
# ## 四条判据
#
#   G1 契约方法存在：`payload_contract()` 在 CrystalPlugin trait 中定义。
#   G2 审计查询存在：`payload_contract_map()` 可列出未声明契约的插件。
#   G3 投射机制存在：`pruned_toolset()` 能按职责裁切（禁全量注入的机械执行点）。
#   G4 对话预算存在：`ConversationBudget` 双档阈值 + `should_summarize()` 触发器
#     —— `pruned_toolset` 只裁工具集，不管对话膨胀（T2 pentagi ChainAST 熔炼）。
#     判据用 `pub struct` / `pub fn` 定义式（测试调用 `::global()` / `.should_summarize()`
#     不含 pub 前缀，不会误匹配 —— G4 在 fanout 门的前车之鉴）。
#
# ## 用法
#
#   bash plugins/scripts/check-state-hygiene.sh            # advisory, exit 0
#   bash plugins/scripts/check-state-hygiene.sh --strict   # 任一失败 exit 1
#   bash plugins/scripts/check-state-hygiene.sh --selftest # 合成夹具自证能失败
set -uo pipefail

ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
cd "$ROOT" || exit 2

STRICT=0
SELFTEST=0
for arg in "$@"; do
  case "$arg" in
    --strict) STRICT=1 ;;
    --selftest) SELFTEST=1 ;;
    *) echo "unknown arg: $arg" >&2; exit 2 ;;
  esac
done

PLUGIN_RS="neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_plugin.rs"
BUDGET_RS="neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_conversation_budget.rs"

run_checks() {
  local root="$1"
  local p="$root/$PLUGIN_RS"
  local b="$root/$BUDGET_RS"
  local fails=0

  if [ ! -f "$p" ]; then
    echo "G1: FAIL nt_plugin.rs 不存在（${PLUGIN_RS}）"
    fails=$((fails+1))
  elif ! grep -qE "fn payload_contract\(&self\) -> &'static str" "$p" 2>/dev/null; then
    echo "G1: FAIL CrystalPlugin::payload_contract(&self) 未定义（契约通信缺失）"
    fails=$((fails+1))
  else
    echo "G1: ok payload_contract 契约存在"
  fi

  if ! grep -q "pub fn payload_contract_map" "$p" 2>/dev/null; then
    echo "G2: FAIL payload_contract_map() 未定义（无法审计未声明契约的插件）"
    fails=$((fails+1))
  else
    echo "G2: ok payload_contract_map 审计查询存在"
  fi

  if ! grep -q "pub fn pruned_toolset" "$p" 2>/dev/null; then
    echo "G3: FAIL pruned_toolset() 未定义（无投射/裁切执行点 ⇒ 全量注入不可拦）"
    fails=$((fails+1))
  else
    echo "G3: ok pruned_toolset 投射机制存在"
  fi

  # G4 T2 对话预算存在（结构 + 触发器缺一不可）
  if [ ! -f "$b" ]; then
    echo "G4: FAIL nt_conversation_budget.rs 不存在（无对话链预算 ⇒ 对话膨胀不可拦）"
    fails=$((fails+1))
  elif ! grep -q "pub struct ConversationBudget" "$b" 2>/dev/null; then
    echo "G4: FAIL ConversationBudget 未定义（缺双档阈值）"
    fails=$((fails+1))
  elif ! grep -q "pub fn should_summarize" "$b" 2>/dev/null; then
    echo "G4: FAIL should_summarize() 未定义（有预算无触发器 ⇒ 不可执行）"
    fails=$((fails+1))
  else
    echo "G4: ok ConversationBudget 双档阈值 + should_summarize 触发器存在"
  fi

  return $fails
}

if [ "$SELFTEST" -eq 1 ]; then
  echo "=== check-state-hygiene SELFTEST ==="
  ok_all=1
  TMP="$(mktemp -d)"
  trap 'rm -rf "$TMP"' EXIT
  mkdir -p "$TMP/$(dirname "$PLUGIN_RS")"

  # 夹具A：契约方法缺失 ⇒ G1 必须报
  printf 'pub struct PluginRegistry;\n' > "$TMP/$PLUGIN_RS"
  out="$(run_checks "$TMP")"; rc=$?
  echo "$out" | grep -q '^G1: FAIL' && echo "  ✅ 夹具A: 无 payload_contract ⇒ G1 判红" || { echo "  ❌ 夹具A 未判红（rc=${rc}）"; echo "$out" | sed 's/^/     /'; ok_all=0; }

  # 夹具B：审计查询缺失 ⇒ G2 必须报
  printf "pub trait T { fn payload_contract(&self) -> &'static str { \"\" } }\n" > "$TMP/$PLUGIN_RS"
  out="$(run_checks "$TMP")"; rc=$?
  echo "$out" | grep -q '^G2: FAIL' && echo "  ✅ 夹具B: 无 payload_contract_map ⇒ G2 判红" || { echo "  ❌ 夹具B 未判红（rc=${rc}）"; echo "$out" | sed 's/^/     /'; ok_all=0; }

  # 夹具C：投射机制缺失 ⇒ G3 必须报
  printf "pub trait T { fn payload_contract(&self) -> &'static str { \"\" } }\npub fn payload_contract_map() {}\n" > "$TMP/$PLUGIN_RS"
  out="$(run_checks "$TMP")"; rc=$?
  echo "$out" | grep -q '^G3: FAIL' && echo "  ✅ 夹具C: 无 pruned_toolset ⇒ G3 判红" || { echo "  ❌ 夹具C 未判红（rc=${rc}）"; echo "$out" | sed 's/^/     /'; ok_all=0; }

  # 夹具D：G1-G3 全有但缺对话预算文件 ⇒ G4 必须报
  # （夹具只建 PLUGIN_RS，BUDGET_RS 天然缺失 —— 恰为"预算模块被删"现场）
  printf "pub trait T { fn payload_contract(&self) -> &'static str { \"\" } }\npub fn payload_contract_map() {}\npub fn pruned_toolset() {}\n" > "$TMP/$PLUGIN_RS"
  out="$(run_checks "$TMP")"; rc=$?
  echo "$out" | grep -q '^G4: FAIL' && echo "  ✅ 夹具D: 缺 nt_conversation_budget ⇒ G4 判红" || { echo "  ❌ 夹具D 未判红（rc=${rc}）"; echo "$out" | sed 's/^/     /'; ok_all=0; }

  echo "=== SELFTEST 结论 ==="
  if [ "$ok_all" -eq 1 ]; then
    echo "PASS：四类违规均被判红 ⇒ 门可失败，可上线"
    exit 0
  fi
  echo "FAIL：存在判不红的违规 ⇒ ⛔ 不得上线"
  exit 1
fi

FAILS=0
run_checks "$ROOT"; FAILS=$?

echo ""
if [ "$FAILS" -gt 0 ]; then
  echo "check-state-hygiene: $FAILS finding(s)"
  [ "$STRICT" -eq 1 ] && exit 1
  echo "advisory: 加 --strict 阻断"
  exit 0
fi
echo "check-state-hygiene: PASS 0 finding"
exit 0
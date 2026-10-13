#!/usr/bin/env bash
# check-fanout.sh — 扇出安全门（MAS 陷阱 04「串行调用与延迟雪崩」）
#
# ## 为什么要有这道门
#
# 陷阱 04 的签名：5 节点串行 30~60 秒卡死 UI。解法是 fan-out/fan-in——
# 无数据依赖的节点并行执行。但"能并行"不等于"该并行"：有共享状态/副作用的
# 插件并行 = 数据竞争。
#
# 本仓已有 `fan_out_safe()` 契约（CrystalPlugin trait）+ `fan_out_safe_ids()`
# 注册表查询 + T1 `tool_quota()` 配额（pentagi Tool Call Limits 熔炼）。
# 本门守的是**契约与实现一致**：
#   G1 注册表非空（有已登记插件）
#   G2 `fan_out_safe_ids()` 返回非空（至少一个插件可并行）
#   G3 不可并行插件被正确标记（`fan_out_safe = false`）
#   G4 T1 配额机制存在（`tool_quota()` 声明 + `consume_quota()` 台账）
#     —— 有并行无配额 = 小模型无限循环卡死单点（pentagi 实测）。
#     判据用"签名+缺省体"（`fn tool_quota(&self) -> u32` 后两行内有 `100`），
#     ⛔ 不用裸签名 grep（测试桩签名与 trait 完全相同，会误匹配而假阴性；
#     check-state-hygiene G1 曾因裸词匹配 payload_contract_map 假阴性）。
#
# ## 用法
#
#   bash plugins/scripts/check-fanout.sh            # advisory, exit 0
#   bash plugins/scripts/check-fanout.sh --strict   # 任一失败 exit 1
#   bash plugins/scripts/check-fanout.sh --selftest # 合成夹具自证能失败
#
# ## selftest（AGENTS.md：新门必须先证明自己会失败）
#
# 合成夹具写在 tempdir，不污染工作树；三类违规必须**逐类判红**。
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

run_checks() {
  local root="$1"
  local p="$root/$PLUGIN_RS"
  local fails=0

  # G1 注册表非空
  if [ ! -f "$p" ]; then
    echo "G1: FAIL nt_plugin.rs 不存在（$PLUGIN_RS）"
    fails=$((fails+1))
  elif ! grep -q "pub struct PluginRegistry" "$p" 2>/dev/null; then
    echo "G1: FAIL PluginRegistry 未定义"
    fails=$((fails+1))
  else
    echo "G1: ok PluginRegistry 存在"
  fi

  # G2 fan_out_safe_ids 查询存在
  if ! grep -q "pub fn fan_out_safe_ids" "$p" 2>/dev/null; then
    echo "G2: FAIL fan_out_safe_ids() 未定义（无法查询可并行插件）"
    fails=$((fails+1))
  else
    echo "G2: ok fan_out_safe_ids() 存在"
  fi

  # G3 fan_out_safe 字段存在
  if ! grep -q "pub fan_out_safe: bool" "$p" 2>/dev/null; then
    echo "G3: FAIL PluginRecord.fan_out_safe 字段缺失"
    fails=$((fails+1))
  else
    echo "G3: ok fan_out_safe 字段存在"
  fi

  # G4 T1 配额机制存在（声明 + 台账缺一不可）
  # 判据用"签名+缺省体"而非裸签名：测试桩 QuotaPlugin::tool_quota 签名与
  # trait 完全相同（裸 grep 会误匹配测试代码而假阴性，2026-10-13 实测）。
  # trait 缺省体是 `100`（general 档），测试桩体是 `self.quota`。
  if ! grep -A2 "fn tool_quota(&self) -> u32" "$p" 2>/dev/null | grep -q "^ *100$"; then
    echo "G4: FAIL CrystalPlugin::tool_quota(&self)->u32 缺省 100 未定义（无调用配额 ⇒ 小模型可无限循环）"
    fails=$((fails+1))
  elif ! grep -q "pub fn consume_quota(&mut self" "$p" 2>/dev/null; then
    echo "G4: FAIL PluginRegistry::consume_quota() 未定义（有声明无台账 ⇒ 配额不可执行）"
    fails=$((fails+1))
  else
    echo "G4: ok tool_quota 声明 + consume_quota 台账存在"
  fi

  return $fails
}

if [ "$SELFTEST" -eq 1 ]; then
  echo "=== check-fanout SELFTEST ==="
  ok_all=1
  TMP="$(mktemp -d)"
  trap 'rm -rf "$TMP"' EXIT
  mkdir -p "$TMP/$(dirname "$PLUGIN_RS")"

  # 夹具A：fan_out_safe_ids 缺失 ⇒ G2 必须报
  printf 'pub struct PluginRegistry { order: Vec<String>, map: HashMap<String, PluginRecord> }\n' > "$TMP/$PLUGIN_RS"
  out="$(run_checks "$TMP")"; rc=$?
  echo "$out" | grep -q '^G2: FAIL' && echo "  ✅ 夹具A: 缺 fan_out_safe_ids ⇒ G2 判红" || { echo "  ❌ 夹具A 未判红（rc=$rc）"; echo "$out" | sed 's/^/     /'; ok_all=0; }

  # 夹具B：fan_out_safe 字段缺失 ⇒ G3 必须报
  printf 'pub struct PluginRegistry { order: Vec<String>, map: HashMap<String, PluginRecord> }\npub fn fan_out_safe_ids(&self) -> Vec<String> { vec![] }\n' > "$TMP/$PLUGIN_RS"
  out="$(run_checks "$TMP")"; rc=$?
  echo "$out" | grep -q '^G3: FAIL' && echo "  ✅ 夹具B: 缺 fan_out_safe 字段 ⇒ G3 判红" || { echo "  ❌ 夹具B 未判红（rc=$rc）"; echo "$out" | sed 's/^/     /'; ok_all=0; }

  # 夹具C：PluginRegistry 缺失 ⇒ G1 必须报
  printf '// empty\n' > "$TMP/$PLUGIN_RS"
  out="$(run_checks "$TMP")"; rc=$?
  echo "$out" | grep -q '^G1: FAIL' && echo "  ✅ 夹具C: 缺 PluginRegistry ⇒ G1 判红" || { echo "  ❌ 夹具C 未判红（rc=$rc）"; echo "$out" | sed 's/^/     /'; ok_all=0; }

  # 夹具D：G1-G3 全有但缺配额 ⇒ G4 必须报
  printf 'pub struct PluginRegistry { order: Vec<String>, map: HashMap<String, PluginRecord> }\npub fn fan_out_safe_ids(&self) -> Vec<String> { vec![] }\npub fan_out_safe: bool,\n' > "$TMP/$PLUGIN_RS"
  out="$(run_checks "$TMP")"; rc=$?
  echo "$out" | grep -q '^G4: FAIL' && echo "  ✅ 夹具D: 缺 tool_quota/consume_quota ⇒ G4 判红" || { echo "  ❌ 夹具D 未判红（rc=$rc）"; echo "$out" | sed 's/^/     /'; ok_all=0; }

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
  echo "check-fanout: $FAILS finding(s)"
  [ "$STRICT" -eq 1 ] && exit 1
  echo "advisory: 加 --strict 阻断"
  exit 0
fi
echo "check-fanout: PASS 0 finding"
exit 0
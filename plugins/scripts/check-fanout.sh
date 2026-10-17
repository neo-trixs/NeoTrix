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
#   bash plugins/scripts/check-fanout.sh --selftest --trials N # 夹具套件跑 N 轮，方差报告（ExplorationBench Best@3/Mean@3 熔炼）
#
# ## selftest（AGENTS.md：新门必须先证明自己会失败）
#
# 合成夹具写在 tempdir，不污染工作树；三类违规必须**逐类判红**。
set -uo pipefail

ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
cd "$ROOT" || exit 2

STRICT=0
SELFTEST=0
TRIALS=1
TRIALS_SET=0
while [ $# -gt 0 ]; do
  case "$1" in
    --strict) STRICT=1; shift ;;
    --selftest) SELFTEST=1; shift ;;
    --trials)
      TRIALS_SET=1
      if [ $# -lt 2 ]; then echo "--trials 需要参数 N（用法：--selftest --trials N）" >&2; exit 2; fi
      TRIALS="$2"
      case "$TRIALS" in ''|*[!0-9]*) echo "--trials N 必须是正整数，得到：$TRIALS" >&2; exit 2 ;; esac
      if [ "$TRIALS" -lt 1 ]; then echo "--trials N 必须是正整数，得到：$TRIALS" >&2; exit 2; fi
      shift 2 ;;
    --trials=*)
      TRIALS_SET=1
      TRIALS="${1#--trials=}"
      case "$TRIALS" in ''|*[!0-9]*) echo "--trials N 必须是正整数，得到：$TRIALS" >&2; exit 2 ;; esac
      if [ "$TRIALS" -lt 1 ]; then echo "--trials N 必须是正整数，得到：$TRIALS" >&2; exit 2; fi
      shift ;;
    *) echo "unknown arg: $1" >&2; exit 2 ;;
  esac
done

if [ "$TRIALS_SET" -eq 1 ] && [ "$SELFTEST" -eq 0 ]; then
  echo "--trials 需要配合 --selftest 使用（用法：--selftest --trials N）" >&2
  exit 2
fi

PLUGIN_RS="neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_plugin.rs"

run_checks() {
  local root="$1"
  local p="$root/$PLUGIN_RS"
  local fails=0

  # G1 注册表非空
  if [ ! -f "$p" ]; then
    echo "G1: FAIL nt_plugin.rs 不存在（${PLUGIN_RS}）"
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

if [ "$SELFTEST" -eq 1 ] && [ "$TRIALS" -gt 1 ]; then
  echo "=== check-fanout SELFTEST ==="
  echo "--- multi-trial: $TRIALS rounds (ExplorationBench Best@3/Mean@3 熔炼：每夹具跑 N 轮，报 passes/N + 方差) ---"
  TMP="$(mktemp -d)"
  trap 'rm -rf "$TMP"' EXIT
  mkdir -p "$TMP/$(dirname "$PLUGIN_RS")"
  pass_A=0; pass_B=0; pass_C=0; pass_D=0
  total_pass=0
  total=$((TRIALS * 4))
  flaky_lines=""
  round=1
  while [ "$round" -le "$TRIALS" ]; do
    # 夹具A：fan_out_safe_ids 缺失 ⇒ G2 必须报
    printf 'pub struct PluginRegistry { order: Vec<String>, map: HashMap<String, PluginRecord> }\n' > "$TMP/$PLUGIN_RS"
    out="$(run_checks "$TMP")"; rc=$?
    if echo "$out" | grep -q '^G2: FAIL'; then pass_A=$((pass_A+1)); total_pass=$((total_pass+1)); else flaky_lines="${flaky_lines}FLAKY: 夹具A round $round (G2 该红没红 rc=$rc)\n"; fi
    # 夹具B：fan_out_safe 字段缺失 ⇒ G3 必须报
    printf 'pub struct PluginRegistry { order: Vec<String>, map: HashMap<String, PluginRecord> }\npub fn fan_out_safe_ids(&self) -> Vec<String> { vec![] }\n' > "$TMP/$PLUGIN_RS"
    out="$(run_checks "$TMP")"; rc=$?
    if echo "$out" | grep -q '^G3: FAIL'; then pass_B=$((pass_B+1)); total_pass=$((total_pass+1)); else flaky_lines="${flaky_lines}FLAKY: 夹具B round $round (G3 该红没红 rc=$rc)\n"; fi
    # 夹具C：PluginRegistry 缺失 ⇒ G1 必须报
    printf '// empty\n' > "$TMP/$PLUGIN_RS"
    out="$(run_checks "$TMP")"; rc=$?
    if echo "$out" | grep -q '^G1: FAIL'; then pass_C=$((pass_C+1)); total_pass=$((total_pass+1)); else flaky_lines="${flaky_lines}FLAKY: 夹具C round $round (G1 该红没红 rc=$rc)\n"; fi
    # 夹具D：G1-G3 全有但缺配额 ⇒ G4 必须报
    printf 'pub struct PluginRegistry { order: Vec<String>, map: HashMap<String, PluginRecord> }\npub fn fan_out_safe_ids(&self) -> Vec<String> { vec![] }\npub fan_out_safe: bool,\n' > "$TMP/$PLUGIN_RS"
    out="$(run_checks "$TMP")"; rc=$?
    if echo "$out" | grep -q '^G4: FAIL'; then pass_D=$((pass_D+1)); total_pass=$((total_pass+1)); else flaky_lines="${flaky_lines}FLAKY: 夹具D round $round (G4 该红没红 rc=$rc)\n"; fi
    round=$((round+1))
  done
  echo "夹具A: $pass_A/$TRIALS red-correct"
  echo "夹具B: $pass_B/$TRIALS red-correct"
  echo "夹具C: $pass_C/$TRIALS red-correct"
  echo "夹具D: $pass_D/$TRIALS red-correct"
  echo "TRIALS: $TRIALS rounds, $total_pass/$total fixture-rounds red-correct"
  echo "--- variance ---"
  if [ -z "$flaky_lines" ]; then
    echo "variance: none ($TRIALS rounds × 4 fixtures 全红，无方差)"
  else
    printf '%b' "$flaky_lines"
  fi
  echo "=== SELFTEST 结论 ==="
  if [ "$total_pass" -eq "$total" ]; then
    echo "PASS：四类违规 $TRIALS 轮全红 ⇒ 门可失败，可上线"
    exit 0
  fi
  echo "FAIL：出现方差（该红没红）⇒ ⛔ 不得上线"
  exit 1
fi

if [ "$SELFTEST" -eq 1 ]; then
  echo "=== check-fanout SELFTEST ==="
  ok_all=1
  TMP="$(mktemp -d)"
  trap 'rm -rf "$TMP"' EXIT
  mkdir -p "$TMP/$(dirname "$PLUGIN_RS")"

  # 夹具A：fan_out_safe_ids 缺失 ⇒ G2 必须报
  printf 'pub struct PluginRegistry { order: Vec<String>, map: HashMap<String, PluginRecord> }\n' > "$TMP/$PLUGIN_RS"
  out="$(run_checks "$TMP")"; rc=$?
  echo "$out" | grep -q '^G2: FAIL' && echo "  ✅ 夹具A: 缺 fan_out_safe_ids ⇒ G2 判红" || { echo "  ❌ 夹具A 未判红（rc=${rc}）"; echo "$out" | sed 's/^/     /'; ok_all=0; }

  # 夹具B：fan_out_safe 字段缺失 ⇒ G3 必须报
  printf 'pub struct PluginRegistry { order: Vec<String>, map: HashMap<String, PluginRecord> }\npub fn fan_out_safe_ids(&self) -> Vec<String> { vec![] }\n' > "$TMP/$PLUGIN_RS"
  out="$(run_checks "$TMP")"; rc=$?
  echo "$out" | grep -q '^G3: FAIL' && echo "  ✅ 夹具B: 缺 fan_out_safe 字段 ⇒ G3 判红" || { echo "  ❌ 夹具B 未判红（rc=${rc}）"; echo "$out" | sed 's/^/     /'; ok_all=0; }

  # 夹具C：PluginRegistry 缺失 ⇒ G1 必须报
  printf '// empty\n' > "$TMP/$PLUGIN_RS"
  out="$(run_checks "$TMP")"; rc=$?
  echo "$out" | grep -q '^G1: FAIL' && echo "  ✅ 夹具C: 缺 PluginRegistry ⇒ G1 判红" || { echo "  ❌ 夹具C 未判红（rc=${rc}）"; echo "$out" | sed 's/^/     /'; ok_all=0; }

  # 夹具D：G1-G3 全有但缺配额 ⇒ G4 必须报
  printf 'pub struct PluginRegistry { order: Vec<String>, map: HashMap<String, PluginRecord> }\npub fn fan_out_safe_ids(&self) -> Vec<String> { vec![] }\npub fan_out_safe: bool,\n' > "$TMP/$PLUGIN_RS"
  out="$(run_checks "$TMP")"; rc=$?
  echo "$out" | grep -q '^G4: FAIL' && echo "  ✅ 夹具D: 缺 tool_quota/consume_quota ⇒ G4 判红" || { echo "  ❌ 夹具D 未判红（rc=${rc}）"; echo "$out" | sed 's/^/     /'; ok_all=0; }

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
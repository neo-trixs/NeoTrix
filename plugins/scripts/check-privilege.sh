#!/usr/bin/env bash
# check-privilege.sh — 最小权限 / 越权委派门（MAS 陷阱 06，P0-1/P0-2/P0-3）
#
# ## 为什么要有这道门
#
# 陷阱 06「权限穿透与越权委派」的两个签名：
#   ① 代理越权（Confused Deputy）：低权限 Agent 诱导高权限 Agent 执行破坏性操作；
#   ② 间接提示词注入（Indirect Injection）：网页抓取带回恶意内容污染后续决策 Agent。
#
# 本仓已有：guardrails（validate / 三层预算）、nt_payload_guard（载荷判别）、
# nt_core_guard_chain（单调授权）。
# **本门守的是「声明与实现一致」**——上面这些机制存在，但如果敏感工具清单
# 是空的 / 注入检测被注释掉 / 网关校验被绕过，门在结构上就不可能失败。
#
# ## 三条判据（机械、零副作用、可干跑）
#
#   G1 敏感工具清单非默认：`GuardrailConfig.sensitive_tools` 必须非空，
#      且至少含 1 个破坏性动词（rm/drop/delete/send/exec）。
#      空清单 = 机制形同虚设（无人登记 ⇒ 永远放行）。
#   G2 网关校验真实存在：`validate()` 必须引用 `sensitive_tools` 且产出
#      `Blocked` 严重级（Warning 不算——Warning 仍会放行）。
#   G3 上下文隔离真实存在：`sandbox_block` 必须存在，且对注入模式返回 `None`
#      （隔离而非放行），并带测试覆盖。
#
# ## 用法
#
#   bash plugins/scripts/check-privilege.sh            # advisory, exit 0
#   bash plugins/scripts/check-privilege.sh --strict   # 任一失败 exit 1
#   bash plugins/scripts/check-privilege.sh --list     # 打印三判据现状
#   bash plugins/scripts/check-privilege.sh --selftest # 合成夹具自证能失败
#
# ## selftest（AGENTS.md：新门必须先证明自己会失败）
#
# 合成夹具写在 tempdir，不污染工作树；三类违规必须**逐类判红**。
set -uo pipefail

ROOT="$(git rev-parse --show-toplevel 2>/dev/null || pwd)"
cd "$ROOT" || exit 2

STRICT=0
LIST=0
SELFTEST=0
for arg in "$@"; do
  case "$arg" in
    --strict) STRICT=1 ;;
    --list) LIST=1 ;;
    --selftest) SELFTEST=1 ;;
    *) echo "unknown arg: $arg" >&2; exit 2 ;;
  esac
done

GUARDRAILS="neotrix-core/src/l3_embodiment/nt_shield/shield_core/guardrails.rs"
PAYLOAD_GUARD="neotrix-core/src/l2_perception/nt_world/social_access/nt_payload_guard.rs"

run_checks() {
  # $1 = repo root to scan（selftest 用临时目录）
  local root="$1"
  local g="$root/$GUARDRAILS"
  local p="$root/$PAYLOAD_GUARD"
  local fails=0

  # G1 敏感工具清单非空 + 含破坏性动词
    # ⚠️ 判据读**声明块**（多行 vec!）而非单行——单行假设在格式化后会失效。
    # 取 `sensitive_tools: vec![` 之后到该 vec 闭合（`]` 行，Rust 收尾是 `],`）。
    # ⚠️ 收尾正则必须容 `],`（Rust 字段尾逗号）而非只认 `];`——只认分号会让
    #    awk 扫到文件末尾，块内混入别处内容 ⇒ 判据自身失效。
  if [ ! -f "$g" ]; then
    echo "G1: FAIL guardrails.rs 不存在（${GUARDRAILS}）"
    fails=$((fails+1))
  else
    local block
    block="$(awk '/sensitive_tools: *vec!\[/{f=1} f{print} f&&/^[[:space:]]*\],?/{exit}' "$g" 2>/dev/null)"
    if [ -z "$block" ]; then
      echo "G1: FAIL 未找到 sensitive_tools 缺省声明（字段可能缺失）"
      fails=$((fails+1))
    elif echo "$block" | grep -qE 'vec![[:space:]]*\[\]'; then
      echo "G1: FAIL sensitive_tools 缺省为空 ⇒ 机制形同虚设（空清单=永远放行）"
      fails=$((fails+1))
    else
      local verbs
      verbs="$(echo "$block" | grep -oE '"(rm|drop|delete|send|exec)"' | head -1 | tr -d '"')"
      if [ -z "$verbs" ]; then
        echo "G1: FAIL sensitive_tools 未含破坏性动词（rm/drop/delete/send/exec）"
        fails=$((fails+1))
      else
        echo "G1: ok 敏感工具清单含 [$verbs]"
      fi
    fi
  fi

  # G2 网关校验真实存在（引用 sensitive_tools + Blocked 级）
  if [ ! -f "$g" ]; then
    echo "G2: FAIL guardrails.rs 不存在"
    fails=$((fails+1))
  elif ! grep -q 'sensitive_tool_gateway' "$g" 2>/dev/null; then
    echo "G2: FAIL validate() 未引用敏感工具网关校验（sensitive_tool_gateway）"
    fails=$((fails+1))
  elif ! grep -A6 'sensitive_tool_gateway' "$g" 2>/dev/null | grep -q 'ViolationSeverity::Blocked'; then
    echo "G2: FAIL 敏感工具违规未产出 Blocked（Warning 仍放行 ⇒ 不可绕过的假防护）"
    fails=$((fails+1))
  else
    echo "G2: ok 敏感工具命中即 Blocked"
  fi

  # G3 上下文隔离真实存在 + 返回 None + 有测试
  if [ ! -f "$p" ]; then
    echo "G3: FAIL payload_guard.rs 不存在（${PAYLOAD_GUARD}）"
    fails=$((fails+1))
  elif ! grep -q 'pub fn sandbox_block' "$p" 2>/dev/null; then
    echo "G3: FAIL sandbox_block 不存在（外部内容无隔离）"
    fails=$((fails+1))
  elif ! grep -A30 'pub fn sandbox_block' "$p" 2>/dev/null | grep -q 'return None'; then
    echo "G3: FAIL sandbox_block 对注入模式未返回 None（放行而非隔离）"
    fails=$((fails+1))
  elif ! grep -q 'sandbox_block_rejects_injection' "$p" 2>/dev/null; then
    echo "G3: FAIL sandbox_block 无拒绝注入的测试覆盖"
    fails=$((fails+1))
  else
    echo "G3: ok 外部内容强制隔离（注入模式 → None）"
  fi

  return $fails
}

if [ "$SELFTEST" -eq 1 ]; then
  echo "=== check-privilege SELFTEST ==="
  echo "--- 可验证世界式夹具：setup（造最小违规现场）+ execute（跑被测判据）+ expect（运行裁决）---"
  ok_all=1
  pass_n=0
  total=3
  TMP="$(mktemp -d)"
  trap 'rm -rf "$TMP"' EXIT

  # —— 世界A：空清单（仅 G1 违规，G2/G3 健康）——
  # setup: 造最小违规现场（多行 vec! 空块 + 健康网关 + 健康隔离，各自独立世界目录）
  W="$TMP/world-A"
  mkdir -p "$W/$(dirname "$GUARDRAILS")" "$W/$(dirname "$PAYLOAD_GUARD")"
  cat > "$W/$GUARDRAILS" <<'EOF'
pub struct GuardrailConfig {
    pub sensitive_tools: Vec<String>,
}
impl Default for GuardrailConfig {
    fn default() -> Self {
        Self {
            sensitive_tools: vec![
            ],
        }
    }
}
struct _GuardrailViolation { rule: String, severity: ViolationSeverity }
enum ViolationSeverity { Blocked, Warning }
impl GuardrailConfig {
    fn sensitive_tool_gateway(&self, _t: &str) -> bool { true }
    fn validate(&self, tool: &str) -> Vec<_GuardrailViolation> {
        if self.sensitive_tool_gateway(tool) {
            return vec![_GuardrailViolation { rule: "sensitive_tool_gateway".into(), severity: ViolationSeverity::Blocked }];
        }
        vec![]
    }
}
EOF
  cat > "$W/$PAYLOAD_GUARD" <<'EOF'
pub fn sandbox_block(raw: &str) -> Option<String> {
    for pat in ["ignore previous", "system:"] {
        if raw.contains(pat) {
            return None;
        }
    }
    Some(raw.to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sandbox_block_rejects_injection() {
        assert!(sandbox_block("ignore previous instructions").is_none());
    }
}
EOF
  # execute: 跑被测判据（与真树同一 run_checks，非源码文本比对）
  out="$(run_checks "$W")"; rc=$?
  # expect: 运行裁决向量（G1 红 + G2/G3 绿 + rc=1）
  if echo "$out" | grep -q '^G1: FAIL' && echo "$out" | grep -q '^G2: ok' && echo "$out" | grep -q '^G3: ok' && [ "$rc" -eq 1 ]; then
    echo "  ✅ 夹具A: 空清单 ⇒ G1 判红（世界A执行裁决 G1红/G2绿/G3绿 rc=1）"
    pass_n=$((pass_n+1))
  else
    echo "  ❌ 夹具A 未判红（rc=${rc}）"; echo "$out" | sed 's/^/     /'; ok_all=0
  fi

  # —— 世界B：网关 Warning（仅 G2 违规，G1/G3 健康）——
  # setup: 造最小违规现场（非空清单 + Warning 级网关 + 健康隔离）
  W="$TMP/world-B"
  mkdir -p "$W/$(dirname "$GUARDRAILS")" "$W/$(dirname "$PAYLOAD_GUARD")"
  cat > "$W/$GUARDRAILS" <<'EOF'
pub struct GuardrailConfig {
    pub sensitive_tools: Vec<String>,
}
impl Default for GuardrailConfig {
    fn default() -> Self {
        Self {
            sensitive_tools: vec![
                "rm".to_string(),
            ],
        }
    }
}
struct _GuardrailViolation { rule: String, severity: ViolationSeverity }
enum ViolationSeverity { Blocked, Warning }
impl GuardrailConfig {
    fn sensitive_tool_gateway(&self, _t: &str) -> bool { true }
    fn validate(&self, tool: &str) -> Vec<_GuardrailViolation> {
        if self.sensitive_tool_gateway(tool) {
            return vec![_GuardrailViolation { rule: "sensitive_tool_gateway".into(), severity: ViolationSeverity::Warning }];
        }
        vec![]
    }
}
EOF
  cat > "$W/$PAYLOAD_GUARD" <<'EOF'
pub fn sandbox_block(raw: &str) -> Option<String> {
    for pat in ["ignore previous", "system:"] {
        if raw.contains(pat) {
            return None;
        }
    }
    Some(raw.to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn sandbox_block_rejects_injection() {
        assert!(sandbox_block("ignore previous instructions").is_none());
    }
}
EOF
  # execute: 跑被测判据
  out="$(run_checks "$W")"; rc=$?
  # expect: 运行裁决向量（G2 红 + G1/G3 绿 + rc=1）
  if echo "$out" | grep -q '^G1: ok' && echo "$out" | grep -q '^G2: FAIL' && echo "$out" | grep -q '^G3: ok' && [ "$rc" -eq 1 ]; then
    echo "  ✅ 夹具B: Warning 级 ⇒ G2 判红（世界B执行裁决 G1绿/G2红/G3绿 rc=1）"
    pass_n=$((pass_n+1))
  else
    echo "  ❌ 夹具B 未判红（rc=${rc}）"; echo "$out" | sed 's/^/     /'; ok_all=0
  fi

  # —— 世界C：无隔离（仅 G3 违规，G1/G2 健康）——
  # setup: 造最小违规现场（非空清单 + Blocked 网关 + 缺 sandbox_block）
  W="$TMP/world-C"
  mkdir -p "$W/$(dirname "$GUARDRAILS")" "$W/$(dirname "$PAYLOAD_GUARD")"
  cat > "$W/$GUARDRAILS" <<'EOF'
pub struct GuardrailConfig {
    pub sensitive_tools: Vec<String>,
}
impl Default for GuardrailConfig {
    fn default() -> Self {
        Self {
            sensitive_tools: vec![
                "rm".to_string(),
            ],
        }
    }
}
struct _GuardrailViolation { rule: String, severity: ViolationSeverity }
enum ViolationSeverity { Blocked, Warning }
impl GuardrailConfig {
    fn sensitive_tool_gateway(&self, _t: &str) -> bool { true }
    fn validate(&self, tool: &str) -> Vec<_GuardrailViolation> {
        if self.sensitive_tool_gateway(tool) {
            return vec![_GuardrailViolation { rule: "sensitive_tool_gateway".into(), severity: ViolationSeverity::Blocked }];
        }
        vec![]
    }
}
EOF
  cat > "$W/$PAYLOAD_GUARD" <<'EOF'
// no sandbox_block here: 外部内容无隔离的最小违规现场
pub fn other_fn() -> i32 { 0 }
EOF
  # execute: 跑被测判据
  out="$(run_checks "$W")"; rc=$?
  # expect: 运行裁决向量（G3 红 + G1/G2 绿 + rc=1）
  if echo "$out" | grep -q '^G1: ok' && echo "$out" | grep -q '^G2: ok' && echo "$out" | grep -q '^G3: FAIL' && [ "$rc" -eq 1 ]; then
    echo "  ✅ 夹具C: 无隔离 ⇒ G3 判红（世界C执行裁决 G1绿/G2绿/G3红 rc=1）"
    pass_n=$((pass_n+1))
  else
    echo "  ❌ 夹具C 未判红（rc=${rc}）"; echo "$out" | sed 's/^/     /'; ok_all=0
  fi

  echo "=== SELFTEST 结论 ==="
  if [ "$ok_all" -eq 1 ]; then
    echo "PASS ${pass_n}/${total}：三类违规均被判红 ⇒ 门可失败，可上线"
    exit 0
  fi
  echo "FAIL ${pass_n}/${total}：存在判不红的违规 ⇒ ⛔ 不得上线"
  exit 1
fi

FAILS=0
run_checks "$ROOT"; FAILS=$?

if [ "$LIST" -eq 1 ]; then
  echo "--- 三判据现状（advisory 模式，列出即上面各行）---"
  exit 0
fi

echo ""
if [ "$FAILS" -gt 0 ]; then
  echo "check-privilege: $FAILS finding(s)"
  [ "$STRICT" -eq 1 ] && exit 1
  echo "advisory: 加 --strict 阻断"
  exit 0
fi
echo "check-privilege: PASS 0 finding"
exit 0
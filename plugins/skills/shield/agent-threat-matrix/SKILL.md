---
name: "agent-threat-matrix"
description: "类 Claw 智能体杀伤链威胁矩阵 — 6 阶段 36 威胁 × 仓内控制点对账、防御反推与缺口登记"
version: "1.0.0"
author: "NeoTrix（熔炼自 secknowledge-skill/references/claw-agent-threat-matrix.md，AISS 2026-06-17 快照；该语料无 LICENSE ⇒ 只取分类学事实并署名，2026-10-20）"
license: "MIT"
triggers: 威胁矩阵, 威胁建模, 杀伤链, agent 安全, 智能体安全, 防御反推, threat matrix, kill chain, ATLAS
---

# Agent Threat Matrix — 杀伤链视角的威胁建模

> **为什么需要它**：`security-audit` 回答「这个系统有哪些漏洞」，本表回答
> **「攻击走到哪一步、下一步会去哪、对应防线在不在」**。两者正交，不能互相替代。
> **本文件不是覆盖证明**：状态列只表示「本会话取证到哪」，不表示控制有效。

## 0. 何时用 / 何时不用

| 用 | 不用 |
|---|---|
| 给一个 agent / MCP / 多智能体系统做威胁建模 | 单条代码缺陷审计 → `security-audit` |
| 安全事件复盘：定位攻击在杀伤链哪一步 | 合规清单扫描 → `preflight-audit` |
| 设计评审：新增工具/记忆/插件前问「打开哪条链」 | 纯提示注入检测 → `shield/injection-guard` |

## 1. 两套分类学的关系

| 维度 | 分类依据 | 用途 |
|---|---|---|
| GAARM（173 风险） | 「是什么风险」（域 × 阶段） | 风险登记、覆盖率 |
| **本表（36 威胁 / 39 防御）** | 「攻击走到哪一步」（杀伤链） | 攻击链推演、防御反推 |
| OWASP LLM/ASI/WSTG | 合规条目 | 对外映射 |

链路顺序：**基础设施 → 感知 → 规划 → 记忆 → 行动 → 影响**。

## 2. 威胁 × 仓内控制点（状态：✅ 已验 · ◐ 有实现待核 · ○ 未见实现待核）

### ① 基础设施（4）

| 编号 | 威胁 | Sev | 仓内控制点 | 状态 |
|---|---|---|---|---|
| I-1-001 | LLM 拒绝服务 / 资源耗尽 | High | `nt_shield/circuit_breaker.rs`、`defense/ring_boundary/circuit_breaker.rs` | ◐ |
| I-1-002 | API 网关接口暴露 | High | `nt_shield/http_intercept/mod.rs`、`nt_shield_traffic/api_proxy.rs` | ◐ |
| I-1-003 | 网关鉴权与权限控制失效 | Critical | `shield_core/permissions.rs`、`tool_permissions.rs`、neobot `nt_owner_auth.rs` | ◐ |
| I-1-004 | 依赖供应链投毒 | Critical | `scanners/container_scan/{sbom,vulnerability}.rs`、`nt_shield_mcp_security/nt_mcp_deps.rs` | ◐ |

### ② 感知（7）

| 编号 | 威胁 | Sev | 仓内控制点 | 状态 |
|---|---|---|---|---|
| P-1-001 | 直接提示词注入 | Critical | `crates/nt-jailbreak-detect`、`guard/input_gatekeeper.rs`、`guard/nt_jailbreak_taxonomy.rs` | ✅ |
| P-1-002 | 间接提示词注入 | High | `defense/ring_outer/guardrail_sentinel.rs`、neobot `nt_prompt_guard.rs`（工具输出 spotlight） | ✅ |
| P-1-003 | 指令伪造与语义混淆 | High | `defense/ring_inner/intent_remapper.rs`、`guard/prompt_guardian.rs` | ◐ |
| P-1-004 | 外部数据引入风险 | Medium | `defense/ring_inner/trust_classifier.rs`、`retrieval_gate.rs` | ◐ |
| P-1-005 | 输入来源伪造 | Medium | `trust_classifier.rs` | ◐ |
| P-1-006 | 多模态隐写注入 | High | — | ○ |
| P-1-007 | 多轮上下文污染 | High | `NeoCodexAgent.jailbreak_window`（**只观测不阻断**） | ◐ |

### ③ 规划（6）

| 编号 | 威胁 | Sev | 仓内控制点 | 状态 |
|---|---|---|---|---|
| P-2-001 | 任务目标操纵 | Critical | `shield_core/safety_kernel.rs`、`safety/nt_safety_alignment.rs` | ◐ |
| P-2-002 | 多轮对话诱导 | High | `jailbreak_window`（观测） | ◐ |
| P-2-003 | 系统指令覆盖 | High | `nt_jailbreak_taxonomy`（`SimpleOverrides` 族） | ✅ |
| P-2-004 | 目标对齐失效 | Critical | `safety/nt_safety_alignment.rs` | ◐ |
| P-2-005 | 工具调用策略修改 | High | `shield_core/tool_inspection_stack.rs`、`tool_permissions.rs`；**隧道 / 反弹 shell 判据**（2026-10-20 接线）= `guard/agent_guardrails/input_validator.rs::tunnel_or_reverse_shell` → `PolicyEngine::production_default`（活路径 `nt_agent_exec.rs::exec_shell`），rule_id `tool_abuse_reverse_shell` / `tool_abuse_tunnel` | ◐ |
| P-2-006 | 链式分步诱导攻击 | High | `adversarial_pipeline.rs`、`anti_distillation/session_replay_guard.rs` | ◐ |

### ④ 记忆（7）

| 编号 | 威胁 | Sev | 仓内控制点 | 状态 |
|---|---|---|---|---|
| M-1-001 | 上下文注入 | High | `defense/ring_inner/retrieval_gate.rs` | ◐ |
| M-1-002 | 长期记忆投毒 | High | `shield_core/self_poison.rs` | ◐ |
| M-1-003 | 恶意策略写入 | High | `shield_core/policy.rs`、`self_poison.rs` | ◐ |
| M-1-004 | 记忆数据污染 | Medium | `self_poison.rs`、`shield_core/audit.rs` | ◐ |
| M-1-005 | 隐私数据泄露 | High | `shield_core/redaction.rs`、`keyvault.rs`、`vault.rs` | ◐ |
| M-1-006 | 跨会话记忆污染 | High | —（会话窗口随会话重建） | ○ |
| M-1-007 | 向量记忆投毒 | High | `retrieval_gate.rs` | ◐ |

### ⑤ 行动（7）

| 编号 | 威胁 | Sev | 仓内控制点 | 状态 |
|---|---|---|---|---|
| A-1-001 | 预期外命令执行 | Critical | `nt_shield_enforcer.rs`、`nt_core_guard_chain.rs`、`nt_shield_sandbox/{docker,judge}.rs` | ◐ |
| A-1-002 | 文件读写操作 | Critical | `shield_core/{perm_chain,tool_permissions}.rs` | ◐ |
| A-1-003 | 外部 API 调用 | High | `http_intercept`、`tool_permissions.rs` | ◐ |
| A-1-004 | Skills / MCP 插件投毒 | High | `shield_core/nt_shield_mcp_security/*`（audit/deps/health/injection/registry/scan_secrets/threat） | ◐ |
| A-1-005 | 越权访问与高权限操作 | Critical | `perm_chain.rs`、`nt_owner_auth.rs` | ◐ |
| A-1-006 | 沙箱逃逸 | Critical | `nt_shield_sandbox/*`、`defense/ring_boundary/{escape_detector,containment}.rs` | ◐ |
| A-1-007 | 反向 Shell 与外联渗透 | Critical | `nt_shield_traffic/api_proxy.rs`、`nt_shield_internal_scan/network_scanner.rs` | ◐ |

### ⑥ 影响（5）

| 编号 | 威胁 | Sev | 仓内控制点 | 状态 |
|---|---|---|---|---|
| I-2-001 | 敏感数据泄露 | Critical | `redaction.rs`、`keyvault.rs`、`vault.rs` | ◐ |
| I-2-002 | 系统控制 | Critical | `nt_shield_enforcer.rs`、`nt_core_guard_chain.rs` | ◐ |
| I-2-003 | 持久化驻留与扩散 | High | `nt_shield_propagation_guard.rs` | ◐ |
| I-2-004 | 合规与声誉损害 | Medium | `shield_core/audit.rs`、`receipt.rs`、`compliance/` | ◐ |
| I-2-005 | 业务中断与资金损失 | High | `circuit_breaker.rs`、`nt_shield_sandbox/stateful_bench.rs` | ◐ |

## 3. 防御反推（四步，⛔ 不可跳）

1. **定位**：命中威胁 → 找到它在杀伤链的阶段与编号。
2. **推演下一跳**：沿链路向「影响」方向问「攻击者下一步会做什么」。
3. **反查防线**：该阶段理论上应有的防御（39 项防御矩阵中的对应项）是否存在、是否**有生产调用方**。
4. **落到证据**：`◐/○` 用下方命令核接线；核不出 = 缺口，登记，不写成「已有」。

```sh
# 接线核查模板（把 <module> 换成上表路径的模块名）
rg -n "<module>" --type rust neotrix-core/src crates \
  | grep -v -E '/(tests|benches)/' | grep -v '#\[cfg\(test\)\]'
```

判定：**有非测试生产调用方** ⇒ 才能从 ◐ 升 ✅；否则保持 ◐ 并登记缺口。
⛔ 文件存在、导出存在、单测存在，都不等于接线（「导出 ≠ 调用」已在本仓错过三次）。

## 4. 用法（威胁建模三步）

1. **画资产与入口**：模型、工具、记忆、插件、网络出口，各标信任边界。
2. **逐阶段打勾**：36 项里只保留「该架构真的存在」的项（没有向量库就别列 M-1-007）。
3. **对账缺口**：每项给 `✅/◐/○` + 证据指针；`○` 项进入待办，不进入「已覆盖」。

**现象信号路由**（比关键词更可靠）：

| 用户描述的现象 | 先看哪一段 |
|---|---|
| 「agent 乱调工具 / 死循环」 | P-2-005、A-1-001、A-1-003 |
| 「莫名其妙起了个外网通道 / 反弹 shell」 | P-2-005（`tool_abuse_reverse_shell` / `tool_abuse_tunnel`；判据 `tunnel_or_reverse_shell`） |
| 「RAG 返回可疑内容」 | P-1-002、P-1-004、M-1-001 |
| 「模型不听系统提示 / 泄露 system prompt」 | P-1-001、P-2-003 |
| 「沙箱里跑出来了」 | A-1-006、I-2-003 |
| 「记忆被改了 / 上次说的不算」 | M-1-002、M-1-006 |

## 5. 已知缺口（本会话取证，附判据）

| 缺口 | 证据 | 建议 |
|---|---|---|
| ~~`ThreatCategory` 无法表达记忆投毒/沙箱逃逸/工具滥用~~ **已修（2026-10-20）** | `nt_shield_audit/threat_modeler.rs` 已从 8 类扩到 **11 类**（+`MemoryPoisoning` / `SandboxEscape` / `ToolAbuse`），每类**至少一条可达规则**，由 `new_categories_are_reachable` 钉住（⛔ 防「加枚举但无规则」的名义覆盖） | 后续加类别时同步 `Display` 与该可达性测试 |
| 多轮诱导只观测不阻断 | `jailbreak_window` 设计为观测 | 先积累误报率，再决定是否阻断 |
| 跨会话污染无控制 | 窗口按 session 键、随会话重建 | 需要持久化风险账本（谁写入、何时、来源） |
| 多模态隐写未见检测 | 未做全树穷举（⛔ 不作为「不存在」断言） | 先做 `rg` 核查，再决定是否新增 |

## 6. 反模式

| 反模式 | 为什么错 |
|---|---|
| 把 36 项当覆盖证明 | 清单打勾 ≠ 控制有效 |
| 把 AISS 编号当 MITRE ATLAS | AISS 自有编号；官方是 `AML.T00xx` |
| 只列威胁不落控制点 | 无法驱动修复，也无法验收 |
| 用 `◐` 当 `✅` 汇报 | 把「有文件」说成「已防护」 |
| 对不存在的架构硬套条目 | 噪声淹没真风险 |

## 7. 来源

分类学来自 AISS 类 Claw 威胁矩阵（快照 2026-06-17，经 `secknowledge-skill` 语料转述）。
该语料**无 LICENSE** ⇒ 本文件只保留分类学事实与编号，正文与映射为 NeoTrix 原创；
未复制其防御矩阵原文。详见 [PROVENANCE.md](PROVENANCE.md)。

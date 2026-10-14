# 吸收台账 — LangGraph Supervisor 编排模式（2026-10-14，E2）

> 入参：用户指令"任务编排能力"；按已定选源标准（MIT/Apache、机制可开码验证、
> 有测试/demo）选取 `langchain-ai/langgraph-supervisor-py` 对标。
> 零克隆：README（raw 全文）· LICENSE（raw 全文，MIT）。未取：实现代码
> 细节（README 机制描述已足够判定）。

## 0. 信号初筛

| 字段 | 值 | 来源 |
|---|---|---|
| 许可 | **MIT**（"Copyright (c) 2025 LangChain, Inc."，标准全文） | `LICENSE` raw |
| 定位 | supervisor 中心化：supervisor 控制全部通信流与任务委派 | README |
| 机制 | supervisor agent / handoff tool / forward message tool / 层级嵌套 / 全量 or 末条消息 / 流式 / 记忆 / HITL | README |
| 依赖 | Python≥3.10，LangGraph＋LangChain | README |
| 备注 | 官方已推荐"tool-based supervisor"（手动）替代本库 | README 首注 |

## 1. 化为已有（八机制逐点接地）

| # | 上游机制 | NeoTrix 落点（file:line 实证） | 判定 |
|---|---|---|---|
| 1 | supervisor 中心化控制全部通信 | `NtCrystalTaskLoop::suggest` 拆解＋JEV Choice 路由（`nt_crystal_task_fusion.rs:298-433`）＋`NtOrchestrator` 调度 | 强化。本仓 supervisor 是规则驱动而非 LLM 驱动——这是**有意的**架构选择（可测、可审计），不改为 LLM 委派 |
| 2 | handoff tool（supervisor→子 agent 携全量上下文） | `NtHandoff` 契约（`crates/neotrix-neobot/src/nt_handoff.rs`）＋ `nt_store_handoff` 持久化 | 强化。本仓 handoff 是任务契约级持久化（含 attempts/验收标准），比上游 message 转发更结构化 |
| 3 | forward message tool（末条直出，省 token） | `NtFusedAnswer::text`（representative 直取簇首） | 强化。同语义已覆盖 |
| 4 | 层级嵌套（supervisor 管 supervisor） | `nt_mcp_bridge` 多层＋ `MultiAgentCoordinator` 分解 | 强化。机制同构，无新缺口 |
| 5 | output_mode full_history / last_message | `transcript` Vec＋ `NtSmelterReport` 结构化报告 | 强化。本仓保留全量 transcript（可审计） |
| 6 | 流式（streaming） | `NtLlmAsk::ask_stream`（trait 默认实现＋ `NtModelCliAsk` 真流式） | 强化。trait 已有，无缺口 |
| 7 | 记忆（short-term / long-term / cross-thread） | `CrystalCore` 落盘＋ `CocoonStore` 茧＋ KB 检索 | 强化。cross-thread 对应跨会话茧持久化，机制同构 |
| 8 | HITL（human-in-the-loop） | `NtHumanChannel` trait＋ `NtInnerLoop` 内需循环 | 强化。本仓 HITL 是同步 trait 注入，比上游 LangGraph checkpointer 更轻量 |

## 2. 缺口判定

**无缺口**。八机制全部有活调用点覆盖。本仓 supervisor 与上游 supervisor 的
核心差异（规则驱动 vs LLM 驱动）是产品决策，不是缺陷——规则驱动在
NeoTrix 的"可审计、可复跑"语境下是正确选择。

## 3. 落账

- 码改：**零**。
- 许可归属：MIT（本仓已有多处 MIT 来源，归属链完整）。
- 无新平行管线。无消费者需求（编排三段式已在生产路径）。

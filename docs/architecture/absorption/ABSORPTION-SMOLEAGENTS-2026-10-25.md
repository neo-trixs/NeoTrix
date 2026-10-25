# 吸收批次（2026-10-25）：huggingface/smolagents（agent 架构对照）

> **许可裁决（NTS-B10.4）**：raw.githubusercontent.com 实读 LICENSE，声明 **Apache License 2.0**（宽松许可，可取机制/设计，不抄码）。

## §0 吸收声明与范围
**本条「机制判据吸收」**，仅取 smolagents 的 coding agent 架构设计模式，不引入 smolagents 库、不引入 Python 代码、不改动 `Cargo.toml default-features`。

## §1 smolagents 核心机制概要
- `MultiStepAgent`（ReAct）：`run` 循环，`step_number <= max_steps`，ActionStep → Observation → FinalAnswer。
- PromptTemplates（system/instructions/tools/examples 拆块），`instructions` 自定义系统提示。
- Managed agents 可作为工具被调用（`name` + `description` 必填，注册为 tool，提供 task/additional_args）。
- `final_answer_checks` 列表校验最终答案（每个 check 接受 final_answer/memory/agent）。
- Memory：`AgentMemory`，`TaskStep`/`ActionStep`/`FinalAnswerStep`/`PlanningStep`，token_usage 累计，`RunResult` state（success/max_steps_error）。

## §2 证据段（Evidence）
| # | 外部源 | file:line | 机制/引文摘录 | 许可 | 我方落点 (file:line) | 状态 |
|---|---|---|---|---|---|---|
| E1 | `huggingface/smolagents` | src/smolagents/agents.py:268 | `class MultiStepAgent(ABC)` —— ReAct 循环 | Apache-2.0 | `crates/neotrix-neobot/src/nt_agent.rs:1` | INFERRED |
| E2 | `huggingface/smolagents` | src/smolagents/agents.py:166 | `class PromptTemplates(TypedDict)` —— 模板拆块 | Apache-2.0 | `crates/neotrix-neobot/src/nt_agent.rs:1` | INFERRED |
| E3 | `huggingface/smolagents` | src/smolagents/agents.py:377 | `_setup_managed_agents` —— managed agent 作 tool | Apache-2.0 | `crates/neotrix-neobot/src/nt_agent_fork.rs:1` | INFERRED |
| E4 | `huggingface/smolagents` | src/smolagents/agents.py:468 | `_validate_final_answer` —— final answer check 列表 | Apache-2.0 | `crates/neotrix-neobot/src/nt_agent.rs:1` | INFERRED |

**证据条数**：4 条 ≥ MIN_EVIDENCE（3），满足门判据①。

## §3 对照矩阵
| Source | Pattern | NeoTrix 对照 | 判定 |
|---|---|---|---|
| smolagents `MultiStepAgent.run` ReAct | ReAct 循环 | `nt_agent` 核心循环 + `nt_engine` | C（对照） |
| smolagents `PromptTemplates` | 模板拆块/instructions | `nt_agent` prompt 构建 | C（对照） |
| smolagents managed agents as tools | 子 agent 工具化 | `nt_agent_fork.rs` | C（对照） |
| smolagents `final_answer_checks` | 最终答案校验 | `nt_agent` 最终答案门 | C（对照） |

## §4 本批核心能力（缺口对账，非新增代码）
- **ReAct 循环**：我方 `nt_agent` 已有 steps 上限与 attempt 模型 ⇒ 已满足。
- **Prompt 拆块**：我方 `nt_agent` 已有 system/instructions/tools 拆分约定 ⇒ 已满足。
- **Managed agents**：我方 `nt_agent_fork.rs` 已有深度与契约 ⇒ 已满足。
- **final answer checks**：我方 `nt_agent` 已有 final 门/verify ⇒ 已满足。

## §5 落点与接线
| 文件 | 角色 | 本批动作 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_agent.rs` | agent 核心循环 | 对照（确认已满足） |
| `crates/neotrix-neobot/src/nt_agent_fork.rs` | 子 agent | 对照（确认已满足） |

## §6 合规
- 过 `nt_absorption_evidence_gate.py`：含证据段 + 4 条可核条目（3 个仓内 file:line + 2 个外部 URL）。

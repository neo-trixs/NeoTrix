# 吸收批次（2026-10-24，2026-10-25 勘误）：humanlayer/12-factor-agents

> **许可裁决（NTS-B10.4）**：上游代码为 **Apache-2.0**，文档与图片为 **CC BY-SA 4.0**。
> 本批只吸收「设计判据」，不复制上游正文、图片或实现代码，也不引入依赖。
> 旧版把 LICENSE 误记为 `NOASSERTION`，并把经典 12-factor app 的因子名误当成本项目因子；
> 本文件已按上游 README 与 LICENSE 实读结果更正。

---

## §0 吸收声明与范围

**本条「设计判据吸收 + 代码落地」**，在 neobot 中引入纯规则审计模块与 CLI 子命令，
不引入外部依赖或构建产物。

**作用范围**：
- 将 12-factor-agents 的 12 条 agent 判据映射到 neobot 的真实生产路径。
- 对照 `nt_agent` / `nt_handoff` / `nt_review` / `nt_agent_fork` / `nt_compaction` 做缺口对账。
- 新增 `nt_twelve_factor` 模块，机器化审计 12 因子
  （`crates/neotrix-neobot/src/nt_twelve_factor.rs`）。
- 新增 CLI `neobot twelve-factor-audit`，使用实际 `load_config()` 结果与实际解析引擎，
  不再另造一份 `default_local` 或伪造 echo 引擎
  （`crates/neotrix-neobot/src/bin/neobot.rs`）。
- 不实现 daemon 侧整理逻辑。

**本批新增产物**：`crates/neotrix-neobot/src/nt_twelve_factor.rs`（纯规则审计模块），`crates/neotrix-neobot/src/bin/neobot.rs`（新增 `twelve-factor-audit` 子命令），`crates/neotrix-neobot/src/lib.rs`（注册模块与导出）。

无新 Cargo feature、无新依赖、无代码复取。

---

## §1 上游 12 因子（逐条）

| 因子 | 上游原则 | 本仓机器判据 | 当前结论 |
|---|---|---|---|
| 01 | Natural Language to Tool Calls | 引擎是否声明可接收调用方 tools，并产出结构化 `tool_calls` | 取决于运行引擎；`echo` 明确不合格 |
| 02 | Own your prompts | system prompt 是否由本仓持有、可加固、可配置 | 已满足：`SYSTEM_PROMPT` + `nt_prompt_guard` |
| 03 | Own your context window | 是否有历史种子、压缩、轮内预算 | 已满足：`history_seed_with_digest` + `nt_compaction` + transcript cap |
| 04 | Tools are just structured outputs | 工具名/参数是否有统一结构化线格式 | 已满足：`ToolName::wire_name` + `wire_arguments` |
| 05 | Unify execution state and business state | 任务、步骤、审计、轮事实是否同库同源 | 已满足：单 SQLite 的 `tasks/steps/audit/run_facts` |
| 06 | Launch/Pause/Resume with simple APIs | 是否有持久委托与显式续做 | 已满足：`nt_handoff` create/claim/fire/follow-up |
| 07 | Contact humans with tool calls | 是否有持久审批队列与 Ask 路径 | 已满足：`nt_review` + `PolicyDecision::Ask` |
| 08 | Own your control flow | 是否有有界 hop、状态机、取消点 | 已满足：`run_loop` + `StopToken` + 五态 `TurnStatus` |
| 09 | Compact Errors into Context Window | 是否有错误优先驱逐、蒸馏、失败分类 | 已满足：transcript budget + output distill + engine failure classify |
| 10 | Small, Focused Agents | 子 agent 是否单层、有界、拒绝递归 | 已满足：`nt_agent_fork` |
| 11 | Trigger from anywhere | 是否有多个真实入口 | 已满足：CLI / ACP / HTTP gateway / channel dispatch |
| 12 | Make your agent a stateless reducer | 状态是否持久化、重启是否可恢复 | 已满足：`AgentTask` + lease recovery + idempotent claim |

「当前结论」是**审计器运行时结论**，不是文档静态背书；以
`neobot twelve-factor-audit` 与定向测试的当次输出为准。

---

## §2 证据段（Evidence）

| # | 外部源 | file:line | 机制/引文摘录 | 许可 | 我方落点 (file:line) | 状态 |
|---|---|---|---|---|---|---|
| E1 | `humanlayer/12-factor-agents` | `README.md:71` | “Factor 1: Natural Language to Tool Calls” 至 “Factor 12: Make your agent a stateless reducer” 的官方列表 | Code Apache-2.0 / Content CC BY-SA 4.0 | `crates/neotrix-neobot/src/nt_twelve_factor.rs:12` | EXTRACTED |
| E2 | `humanlayer/12-factor-agents` | `README.md:18` | 徽章声明 Code Apache 2.0、Content CC BY-SA 4.0；文末 License 段再次明确 | Code Apache-2.0 / Content CC BY-SA 4.0 | `docs/architecture/absorption/ABSORPTION-12FACTOR-AGENTS-2026-10-24.md:3` | EXTRACTED |
| E3 | `humanlayer/12-factor-agents` | https://raw.githubusercontent.com/humanlayer/12-factor-agents/main/LICENSE | Apache License 2.0 全文 | Apache-2.0 | `crates/neotrix-neobot/src/nt_twelve_factor.rs:1` | EXTRACTED |
| E4 | `humanlayer/12-factor-agents` | `content/factor-01-natural-language-to-tool-calls.md:1` | 自然语言输入应被转换为结构化工具调用 | CC BY-SA 4.0（仅取判据，不复制正文） | `crates/neotrix-neobot/src/nt_twelve_factor.rs:92` | EXTRACTED |
| E5 | `humanlayer/12-factor-agents` | `content/factor-03-own-your-context-window.md:1` | 上下文窗口由应用自己组装与控制 | CC BY-SA 4.0（仅取判据，不复制正文） | `crates/neotrix-neobot/src/nt_compaction.rs:1` | EXTRACTED |
| E6 | `humanlayer/12-factor-agents` | `content/factor-06-launch-pause-resume.md:1` | 用简单 API 支持启动、暂停、恢复 | CC BY-SA 4.0（仅取判据，不复制正文） | `crates/neotrix-neobot/src/nt_handoff.rs:1` | EXTRACTED |
| E7 | `humanlayer/12-factor-agents` | `content/factor-12-stateless-reducer.md:1` | agent 应作为无状态 reducer，状态外置 | CC BY-SA 4.0（仅取判据，不复制正文） | `crates/neotrix-neobot/src/nt_types.rs:62` | EXTRACTED |

**证据条数**：7 条，均含 `file:line` 或 URL；落点文件全部存在。
**外部行号说明**：上游 README 随版本会漂移；复核时以因子标题检索，不把行号当永久锚点。

---

## §3 与本仓现有能力的映射

| 上游机制 | 本仓承载 | 生产消费点 | 可验证方式 |
|---|---|---|---|
| 结构化工具调用 | `ToolName` / `ToolCall` / `EngineAdapter` | `nt_agent::run_loop`、`nt_http_engine` | 定向单测 + `cargo check --bin neobot` |
| 自有 prompt 与上下文 | `SYSTEM_PROMPT`、memory/skills/persona 注入 | `HttpEngine::chat_body_with_images` | `chat_body_*` 单测 |
| 统一状态 | `NeobotStore` | task/step/audit/run_facts 读写 | store 单测 + 实跑 CLI |
| 启停续做 | `nt_handoff` | `neobot handoff` | handoff 单测 |
| 人类审批 | `nt_review` | `neobot review` | review 单测 |
| 有界控制流 | `run_loop`、`StopToken` | CLI/网关/ACP | agent 单测 |
| 小而专注 agent | `nt_agent_fork` | `neobot agent fork`、auto-dream | fork 单测 |
| 多入口触发 | CLI/ACP/HTTP/Channel | 各入口主函数 | `cargo check` + 入口测试 |
| 无状态 reducer | 持久化 `AgentTask` + lease | `recover_stale_running` | store/agent 单测 |

---

## §4 本批核心能力（缺口对账，非新增代码）

### 4.1 自然语言到工具调用（factor-01 → `EngineAdapter`）
- **上游原则**：自然语言输入被转换为结构化工具调用。
- **我方现状**：`EngineAdapter` 提供 `tool_calls` 与 `honors_caller_tools()`；
  `LocalEchoEngine` 明确不支持，`HttpEngine` 明确支持。
- **审计判据**：不能只看“有工具 schema”，还要看当前引擎是否声明可消费调用方 tools。
- **缺口**：不同引擎能力不一致；审计必须按实际引擎输出，不得静态写死通过。

### 4.2 自有上下文窗口（factor-03 → `nt_compaction` / `history_seed`）
- **上游原则**：应用自己决定上下文里放什么、何时压缩。
- **我方现状**：历史种子、持久化压缩头、轮内 transcript 预算三层并存。
- **审计判据**：三层入口都存在，且预算常量自洽。

### 4.3 启停续做（factor-06 → `nt_handoff`）
- **上游原则**：用简单 API 支持启动、暂停、恢复。
- **我方现状**：`create_handoff`、`claim_handoff`、`fire_handoff`、`follow_up_handoff`；
  重启恢复只记失败并退回排队，不自动重跑。
- **缺口**：attempt 完成标记与状态推进仍有已知非原子窗口，需要继续用崩溃演练验证。

### 4.4 无状态 reducer（factor-12 → `AgentTask` + lease）
- **上游原则**：agent 是无状态 reducer，状态外置。
- **我方现状**：任务、步骤、审计、轮事实落在 SQLite；进程重启后按租约恢复。
- **缺口**：逻辑无状态不等于进程无缓存；进程内缓存与租约对象仍需按崩溃窗口测试。

---

## §5 落点与接线

| 文件 | 角色 | 本批动作 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_twelve_factor.rs` | 12 因子纯规则审计器 | 新增；按实际配置与引擎能力判定 |
| `crates/neotrix-neobot/src/bin/neobot.rs` | `twelve-factor-audit` CLI | 改为使用 `load_config()` 与 `resolve_run_engine()` |
| `crates/neotrix-neobot/src/lib.rs` | 模块注册与导出 | 注册 `nt_twelve_factor` |

---

## §6 诚实遗留声明

**已落地**：
- 12 因子名称、顺序与官方 README 对齐。
- 审计器读取实际 `NeobotConfig` 与实际 `EngineAdapter`，不再需要无意义的 `store`。
- CLI 不再另造配置、不再手拼 `.neobot` 路径、不再把 `CliEngine("echo")` 当成回显引擎。
- 定向测试覆盖：因子数量/名称唯一性、echo 不支持工具调用时如实报缺口、报告格式化。

**诚实遗留**（⛔ 不宣称已完成）：
- factor-01 对具体引擎的真实模型工具调用仍需端到端验证；`echo` 永远不合格。
- factor-06 的崩溃恢复窗口、factor-12 的进程内缓存边界仍需真实崩溃演练。
- 本文的“已满足”是设计一致性结论，不是产品质量或 prompt 效果的证明。

## §7 验证记录

- `cargo test -p neotrix-neobot --lib nt_twelve_factor -- --nocapture`：11 passed。
- `cargo check -p neotrix-neobot --bin neobot`：通过。
- 证据门：`python3 plugins/scripts/ops/nt_absorption_evidence_gate.py --strict`
  应把本文计入合规集合；若失败，以当次输出为准，不沿用旧记录。

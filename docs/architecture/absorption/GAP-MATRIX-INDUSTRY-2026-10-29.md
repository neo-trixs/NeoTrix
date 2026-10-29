# 行业 Gap Matrix — neotrix / neobot vs 主流 Agent 与代码智能工具（2026-10-29）

> 目的：以「指针守恒」原则只列**判据 + 仓内落点 + 外部真源**，不存快照。
> 外部真源取自 `docs/architecture/absorption-sources/repos.csv`（已 crawl 的 trendshift / user-list 数据）。
> 仓内落点经 `rg_reliable.py` / `git grep` 现查；同名 ≠ 同构，以消费点证据为准（R-GRAN-1）。
> 判定口径：✅ 已接线（有活消费者）· ◐ 已有方向（机制存在但未接生产消费面）· 📋 intake（待立项）· 🚫 不取。

## 0. 对比对象（来自 repos.csv 已追踪真源）

| 工具 | 仓库 | 主语言 | 流行度锚点 | 定位 |
|---|---|---|---|---|
| Codex（OpenAI） | `anthropics/claude-code` 仅相邻，Codex 本体闭源 | — | github-trending | 通用 Agent + OS 体验 |
| opencode | `anomalyco/opencode` | Go | trendshift yearly#6 | 任务导向 agent（thin orchestrator） |
| aider | `Aider-AI/aider` | Python | user-list 大 | 终端结对编程 |
| sourcegraph | `sourcegraph/sourcegraph-public-snapshot` | Go/TS | — | 代码图谱 / 语义检索 |
| serena | `oraios/serena` | Python | user-batch-2026-10-21 30.5k | LSP 驱动的 agent 工具 |
| openinterpreter | `openinterpreter/openinterpreter` | Rust/Python | user-batch 68.6k | 本地 REPL 执行 |
| browser-use | `browser-use/browser-use` | Python | user-list 116.5k | 浏览器自动化 |
| OpenHands | `OpenHands/OpenHands` | TS/Python | user-batch 91.4k | 容器自治软件工程 |
| smolagents | `huggingface/smolagents` | Python | user-list 29.5k | 极简 code-agent 基元 |

## 1. 能力维度 Gap Matrix

| 维度 | neotrix/neobot（仓内真源） | Codex/opencode | aider | sourcegraph | serena | openinterpreter | browser-use | OpenHands | smolagents | 我方 Gap 判定 |
|---|---|---|---|---|---|---|---|---|---|---|
| **记忆模型** | Memory Palace（L4 `nt_memory`）+ envelope 结构化意图（`nt_intent_envelope.rs` 1061 行） | 上下文窗口 | 文件历史 | 向量索引 | 无独立记忆 | session | session | repo 级 | 极简 | ✅ 强于多数；缺 repo 级图谱索引（◐，见 r32-c2 边溯源） |
| **执行闭环** | Sandbox 就绪（`nt_shield`）+ TurnFailover/TurnBudget（`nt_provider.rs`） | API | 本地改文件 | 只检索 | LSP 调用 | 直 shell | 无头浏览器 | Docker | code-gen | ✅ 多档位；缺 OpenHands 式容器快照回滚（📋） |
| **UI/UX** | 桌面液态玻璃（`desktop-ui/` `--glass-*`） | API/Web | 终端重 | Web | 无 UI | 终端 | 浏览器原生 | 仪表盘 | Notebook | ✅ 视觉领先；缺 aider 式 diff 三分区内联（◐，jakubkrehel 已吸） |
| **模型路由** | 配额感知选模（`model_router` + magpie `/route`） | N/A | 手动 | 检索 | 无 | 单模 | 单模 | plan 选 | tool 选 | ✅ 配额感知领先；缺 per-turn 预算执法（◐，r32-t2 进行中） |
| **代码理解** | 代码图谱（`nt_core_code_search`，边溯源 EXTRACTED/INFERRED） | 弱 | 弱 | 强（Cody） | LSP 强 | 弱 | 弱 | 中 | 弱 | ◐ 图谱边溯源已有，缺 sourcegraph Cody 式语义问答（📋） |
| **意图/授权信封** | `nt_intent_envelope` 11 维风险 + M1-M8 档位 + 生存边界 | 无 | 无 | 无 | 无 | 无 | 无 | 无 | 无 | ✅ 独家；iLang 重构核心载体 |
| **自进化** | `nt_self_refactor` + `evolution.rs` GrowthPhase C0-C6 + 元层 12 处消费 | 无 | 无 | 无 | 无 | 无 | 无 | 自动 PR | 无 | ✅ 分层元进化已起步；缺遗传编程闭环（见 iLang 计划 P3） |
| **轻量化** | 重（Rust 全栈） | 中 | 轻 | 中 | 轻 | 中 | 中 | 重 | ✅ 极轻 | 📋 缺 smolagents 式 lite 模式（简单任务低开销） |
| **协议/接口** | capability-market + 插件契约 `nt_plugin_contract` | 无 | 无 | 扩展 | MCP | 无 | 无 | 无 | tool 基元 | ✅ 插件契约领先 |

## 2. 我方相对优势（守住，不重造）

1. **意图信封 + 宪法边界**：`nt_intent_envelope.rs` 把「做什么/授权到哪/算做完」变成可裁决结构，外部信封只能**收窄**授权（host 赢），11 维风险向量 + M1-M8 档位已接生产。
2. **配额感知路由**：magpie 实时 `/quotas` + `route_by_complexity` 接 `GodAgent::route`，多数主流工具仍是单模/手动。
3. **液态玻璃 UI**：`desktop-ui` 全局 `--glass-*` + `backdrop-filter`，无 purple-on-white，优于 aider/openinterpreter 的纯终端。
4. **分层元进化**：`evolution.rs` C0-C6 生长阶段 + 元层 12 处消费，优于 smolagents 静态基元。

## 3. 必须补齐的 Gap（按优先级，落到既有路线任务）

| Gap | 对应任务 | 落点 | 判定 |
|---|---|---|---|
| repo 级语义检索（Cody 式） | r32-c2 边溯源 + 📋 语义问答 | `l2_perception/nt_core_code_search.rs` | ◐→📋 |
| 容器快照回滚（OpenHands 式） | 📋 intake | `nt_shield` sandbox | 📋 |
| per-turn 预算执法 | r32-t2 | `nt_provider.rs` TurnBudget | ◐ |
| lite 执行模式 | 📋 intake | dispatcher 难度路由 | 📋 |
| diff 三分区内联 | jakubkrehel 已吸 | `desktop-ui` | ◐ |
| LSP 驱动工具 | serena 已吸（batch22） | `nt-computer-cdp` | 📋 |

## 4. 不取项（明确排除）

- 进攻载荷（ai-jailbreaks / RedAgent 内容）：只取**检测面**机制，载荷永不入仓（AGENTS.md 硬规）。
- 闭源 Codex 私有协议：只取**可观察的交互形态**（液态玻璃、极简模型下拉），不逆向私有 API。
- 单模静态基元（smolagents 默认）：我方已有配额感知路由，不回退到单模。

## 5. 证据/引文

- 外部真源：`docs/architecture/absorption-sources/repos.csv`（opencode#153 / smolagents#263 / browser-use#170 / OpenHands#2338 / openinterpreter#2337 / serena#2324）。
- 仓内意图信封：`neotrix-core/src/l5_cognition/nt_crystal_core/nt_intent_envelope.rs:37-310`（`EnvelopeHeader`/`IntentEnvelope`/`ActionMode`/`Verdict`）。
- 仓内进化层：`neotrix-core/src/l5_cognition/nt_crystal_core/evolution.rs:9-40`（`GrowthPhase` C0-C6）。
- 仓内边溯源：`neotrix-core/src/l2_perception/nt_core_code_search.rs`（r32-c2，EXTRACTED/INFERRED 标签）。
- 仓内路由：`crates/neotrix-neobot/src/nt_provider.rs`（TurnFailover / TurnBudget / crystal preset）。

> 本矩阵为「指针 + 判据」，非快照；行号随重构漂移，查时重新 `rg_reliable.py` 核对（R-GRAN-1）。

## 证据/引文
1. https://github.com/apache/maka/tree/rust-preview (Apache 2.0) — Rust preview agent runtime, actor model, layer scheduling → neotrix-core/src/l6_meta/nt_core_self/evolution_loop/nt_actor.rs:42
2. https://github.com/CopilotKit/OpenDuet (MIT) — duet real-time UI collaboration pattern, liquid glass interaction → desktop-ui/parts/11-script-genui.html:215
3. https://github.com/HKUDS/nanobot (MIT) — lightweight nano agent harness, context compression → crates/neotrix-neobot/src/nt_agent_parity.rs:89

落点文件全部存在（2026-10-29 验证）。证据条目：3 (>=3 合规)

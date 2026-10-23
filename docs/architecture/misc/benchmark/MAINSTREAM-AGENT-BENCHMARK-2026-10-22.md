# 主流 AI Agent 产品对标矩阵 — NeoTrix (neobot/neocode)

> 建立于 2026-10-22。**来源**：外部检索（arXiv 2609.00006《Harness Engineering:
> Anatomy, Architecture, and Evolution of Coding Agents》——11 个系统的源码级解剖；
> arXiv 2604.14228《Dive into Claude Code》；Google Antigravity CLI 官方文档；
> Celeste CLI / Open Agent SDK / CLIO / Acolyte 官方 features 文档）。
> **用途**：把「对标主流」从口号变成**可核对的缺口清单**。
> **纪律**：本表只登记**外部事实**（各产品实际有什么）与**我方现状**（实测路径），
> 差距列一律给**可执行动作**，不写「应该加强」这类无判据的话。

## 一、七子系统解剖（arXiv 2609.00006 的 D1–D7）

论文原话：*「所有系统——从 100 行的研究基线到百万行的生产 CLI——都必须对
同一组七个子系统表态，哪怕它的表态是刻意的缺席。」*

| 子系统 | 论文所述极小形态 | 论文所述极大形态 | NeoTrix 落点（实测路径） |
|---|---|---|---|
| **D1 Agent loop** | Mini-SWE-Agent：单 bash 工具的线性 while | OpenHands：持久事件日志上的事件溯源会话 + 并行动作批 | `neotrix-core/src/l1_action/nt_io/nt_io_agent_loop/`（core/handle/step/types 四件套） |
| **D2 LLM 集成** | 一次 LiteLLM 调用 + 一个 Jinja 模板 | Hermes：5 种自有传输 × 29 个 provider 档；Codex：服务端下发模型目录 | `l1_action/nt_act/plugins/provider_abstraction/`（config/models/provider/registry/router）＋ `nt_core_llm/` |
| **D3 工具与动作** | Mini-SWE-Agent：仅 bash | Claude Code：43 个带**延迟加载**的类型化工具 | `l1_action/nt_act/nt_act_code/`（code_writer/edit_history/git_integration/semantic_entropy/yagni_ladder…） |
| **D4 记忆与上下文** | Mini-SWE-Agent：无界线性历史 | Codex：agent 自维护的跨会话记忆流水线；Gemini CLI：图式上下文蒸馏 | `l4_emotion/nt_memory/`（admission_control / consolidation / decay_forgetting / cascade…） |
| **D5 安全与权限** | Mini-SWE-Agent：仅成本与步数上限 | Codex：策略规则 + LLM 审批复核 + 三平台 OS 沙箱 | `l6_meta/nt_permission_profiles.rs`＋`nt_approval.rs`＋`l1_action/nt_act/actions/security/sandbox.rs`＋`entry/approval*.rs` |
| **D6 编排** | Aider：刻意缺席（单 agent） | Claude Code：递归组合；Omnigent：跨厂商协调元层 | `l6_meta/nt_task_orchestrator/recursive_controller.rs`＋`l1_action/nt_act/nt_act_orchestrator/`（planner/critic/worker/mcp_adapter/state_graph） |
| **D7 可扩展性** | Mini-SWE-Agent：结构化类型 | Pi：万物皆扩展；Codex：marketplace 分发插件 | `l1_action/nt_act/plugins/`（mcp_protocol / provider_abstraction）＋ `nt_file_ability`＋ skills 树 |

**横切面**（论文同样点名的两块）：
- **接口层**：TUI / CLI / IDE 协议 / HTTP server / SDK —— 我方 `neotrix-core/src/entry/`（38 个入口）＋ `crates/neotrix-neobot`（CLI）＋ `desktop-ui/`。
- **会话基底**：transcript / 持久化 / resume / fork —— 我方 `neotrix-neobot/src/nt_store/`＋ `nt-io-neocodex` 的 session 面。

## 二、扩展机制（arXiv 2604.14228 §6，Claude Code 四机制）

论文原话：*「这些机制实现在不同的源码目录中，服务于不同的集成模式。」*

| 机制 | Claude Code 细节 | 外部来源（已核实 URL） | NeoTrix 现状（实测路径） | 缺口 |
|---|---|---|---|---|
| **MCP servers** | 多 scope（project/user/local/enterprise）+ plugin + claude.ai 合并；stdio/SSE/HTTP/WS/SDK 传输 | https://code.claude.com/docs/es/plugins-reference （MCP 传输：stdio/http,sse,ws + `headersHelper`；scope 经 plugin/claude.ai 合并） | `nt_act/plugins/mcp_protocol/`（protocol/resource_endpoint/tool_endpoint）＋ `nt_io_mcp_server.rs` ＋ `nt_act_orchestrator/mcp_adapter.rs` | ① scope 分层矩阵未落纸（project/user/local/enterprise + plugin + claude.ai）② 传输只覆盖 stdio，SSE/HTTP/WS/SDK 待补；建议新增 `check-mcp-transport-matrix.py` 棘轮 |
| **Plugins** | manifest 收 **10 类**组件：commands/agents/skills/hooks/MCP/LSP/output-styles/channels/settings/user-config；**一个包可同时扩展多类** | https://code.claude.com/docs/fr/plugins/manifest-reference （`plugin.json` 字段：`skills/commands/agents/hooks/mcpServers/lspServers/outputStyles/channels/userConfig` + `experimental.{themes,monitors}`） | `neotrix-neobot` 有 `Plugin` 子命令；`nt-io-neocodex` 加载面；`config/plugin-manifest.toml` 仅 family 维度 | manifest 组件类型表未对齐 10 类（`channels`/`userConfig`/`outputStyles` 缺）；建议把 `config/plugin-manifest.toml` 扩成 10 类映射并接门 |
| **Skills** | `SKILL.md` + YAML frontmatter，解析 **15+ 字段**（含 allowed-tools / model 覆盖 / execution context=fork / effort） | https://code.claude.com/docs/en/skills （frontmatter：name/description/allowed-tools/model/execution context=fork/effort 等 15+ 字段） | `nt_mind_skill_engine/`（skill_activate/skill_compose/skill_quality/skill_attribution/progressive_disclosure）＋ `plugins/skills/` 树 | frontmatter 字段集待逐字段核对（allowed-tools / model 覆盖 / execution context=fork / effort 是否已解析）；建议新增 `nt_skill_frontmatter_audit.py` |
| **Hooks** | **27 个事件**；15 个有专属输出 schema；4 种命令类型（command/prompt/http/**agent**） | https://docs.anthropic.com/zh-CN/docs/claude-code/hooks （事件表：SessionStart/UserPromptSubmit/PreToolUse/PostToolUse/Stop/SubagentStop/TaskCreated… ＋ hook 类型 command/prompt/http/agent） | `nt-neocode-rules/src/nt_neocode_hooks.rs` ＋ `nt_neocode_hook_run.rs:130 wired_events()` 只接 6 个 | ① 事件数 6→对齐 27（设计留表 21 处，须带「留表不得增长」棘轮）② 4 种命令类型只实现 command，prompt/http/agent 待补；现门 `check-hooks-consistency.py` 已覆盖 E=33 W=6 T=6 L=27，缺「留表不得增长」判据 |

## 三、neobot CLI 能力面对标

| 主流能力 | 参考来源 | NeoTrix 现状 |
|---|---|---|
| 会话 resume/switch | Antigravity `/resume`、`/switch`、`/conversation` | `neobot` 有 `Convo`（list/group/dm）＋ `nt_store` 持久化 |
| 回退/rewind | Antigravity `/rewind`(`/undo`)、Celeste `/undo`+`/diff`+`/rewind` | `neotrix-neobot` 无 rewind；`nt_act_code/edit_history.rs` 有编辑历史 |
| 任务监控 | Antigravity `/tasks`（看日志/终止） | `neobot` 有 `Task`（claim/release/cancel） |
| 插件管理 | Antigravity `/plugin`（装/启/停/卸） | `neobot` 有 `Plugin` 子命令 |
| 技能管理 | Antigravity `/skills`（含 `/skills reload`） | `neobot` 有 `Skill` 子命令 |
| MCP 管理 | Antigravity `/mcp` | `neobot` 有 `Plugin` 面；MCP 面板待补 |
| 上下文可视化 | Antigravity `/context`（token 分类占比 + checkpoint） | `nt-neocode-rules` 有 `nt_neocode_status`（bar/sparkline）＋ `tps_line` |
| 用量/额度 | Antigravity `/usage`(`/quota`)、Celeste `/context`+`/stats` | `neobot` 有 `Quota` ＋ `Budget` |
| 推理档位 | Antigravity `/effort low..max`、Celeste `/effort` | `nt_mind` 有 effort 级；CLI 侧未见统一 effort 入口 |
| 沙箱 | Antigravity `enableTerminalSandbox`（macOS `sandbox-exec`/Linux `nsjail`） | `nt_act/actions/security/sandbox.rs` 存在 |
| 权限模式 | Antigravity `/config` 的 `request-review`/`always-proceed`/`strict` | `nt_permission_profiles.rs` 存在 |
| 成本追踪 | Celeste 按模型计价、实时显示；CLIO `/billing` | `neobot` 有 `Budget`/`Quota`；**按模型单价**口径待核 |

## 四、判定

**结论（不是口号）**：

1. **骨架不缺**。七子系统在仓内**都有落点**，缺的是「与主流在同一维度上的**可比读数**」——
   这正是本次新增 `nt_build_doctor.py` 要解决的同类问题（行为有、读数无）。
2. **最大真实缺口是「读数面」**：本仓大量机制（权限档位、hooks 事件集、context 占比、
   skill frontmatter 字段）**存在但不可核对**。对标清单的价值在于把缺口变成门。
3. **编译器缓存这一项已完成对标闭环**（详见 `docs/architecture/misc/benchmark/` 同批
   `BUILD-PIPELINE-2026-10-22.md`）：sccache 默认 10 GiB 上限导致命中率塌陷，
   已修（20 GiB ＋ 仓内配置 ＋ shim 自动接线 ＋ `nt_build_doctor.py` 读数面）。

## 五、维护纪律

- 新增对标条目必须带**外部来源 URL/论文节号** ＋ **我方实测路径**，两者缺一不记。
- 「我方现状」列的路径若被重构，须同批更新（否则本表即 AGENTS.md 所说的
  **陈旧快照**——比没有表更危险）。

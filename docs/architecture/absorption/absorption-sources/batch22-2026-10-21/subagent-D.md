# Subagent-D — 外部仓吸收研究（2026-10-21）· 9 仓 + 1 架构文章

> **范围**：9 个外部 GitHub 仓 + 1 篇 Meta 工程文章的 **zero-clone** 读取（`raw.githubusercontent.com` + `github.com` HTML 渲染页）。
> **未执行任何 `git clone`**；未把任何外部源码写入 NeoTrix。
> **取证纪律**：每个 NeoTrix 侧断言都附「真实路径 + 短引文」，可用 `rg`/`read` 重放。
> **量化断言分级**：**CODE-ENFORCED** = 我读到了强制该行为的代码；**PROSE-ONLY** = 只有 README/文档的文字主张，代码未核实。
> **否定断言纪律**：凡「不存在」类判断，用无截断枚举 / `rg -c` 计数双证（遵 `RUST-STANDARDS.md §17.11`）；无法核实的一律写「未核实」。

---

## §0 采集与核实方法

| 项 | 做法 |
|---|---|
| 许可核实 | 逐仓 fetch `raw.githubusercontent.com/<owner>/<repo>/<default_branch>/LICENSE`，读**首行原文**。`graphify` 的 default branch 实测是 **`master`**（`main/LICENSE` 404，`master/LICENSE` 200）；其余 8 仓为 `main`。 |
| 星标 / fork | 来自 `github.com/<owner>/<repo>` HTML 渲染页实读（`Stars 5.7k stars` / `Forks 820 forks` 字样）。匿名 `api.github.com` 本轮 **403**（已按 B10 主路径改走 raw/HTML）。 |
| 语言 | 来自**实际 fetch 的仓内清单文件**（`package.json` / `pyproject.toml` / `go.mod` / `Cargo.toml`），非 API 猜测。`layerfs` 的 `Cargo.toml` 在 `core/` 子目录（根目录 404），仓根文件树实读见下。 |
| 上游量化主张 | 全部标 **PROSE-ONLY**（token 节省 %、SWEBench 分数、召回率、体积压缩比等均无代码强制）。 |

---

## §1 源 1 — `CopilotKit/OpenDots`

### 1.1 元数据

| 字段 | 值 |
|---|---|
| 许可 | **MIT**。`raw.githubusercontent.com/CopilotKit/OpenDots/main/LICENSE` 实读，首行 **`The MIT License`**，次行 `Copyright (c) Atai Barkai`。SPDX：`MIT` |
| stars / forks | **5.7k / 820**（`github.com/CopilotKit/OpenDots` HTML 实读：`Stars 5.7k stars` `Forks 820 forks`） |
| 语言 | **TypeScript**（实读 `package.json`：`"name": "opendots"`，含 `tsx`/`vite` 链；仓根实存 `tsconfig.json`、`tsconfig.server.json`） |
| 已在册？ | **FOUND-ROW** — `docs/architecture/absorption-sources/repos.csv` 第 ? 行：<br>`"CopilotKit/OpenDots","trendshift","4542","TypeScript \| Your always-on AI coworkers that move between text, calls, and Slack.","absorb-2026-10-09#MIT #monthly"` |
| 既有吸收档？ | 无专门 `ABSORPTION-*.md` 专档（ledger 只记 `absorb-2026-10-09#MIT #monthly` 标签）⇒ **本条为首次机制级熔炼** |

### 1.2 具体机制（file path + 短引文）

**M1.1 人机协同审批卡（Approve & save / Decline）在写动作前挂起会话** — README「Review before saving」：
> "A CopilotKit human-in-the-loop card pauses the conversation for **Approve & save** or **Decline**. … A changed draft needs a new review."

**M1.2 每个 Dot 一台自己的「电脑」**：容器 + 独立浏览器 profile + 按 Dot 授权 browser/file/shell** — README「Dot computers」：
> "Each Dot can have its own computer … Its browser profile and workspace files persist across stop/start. … browser, file, and shell permissions set per Dot. The application keeps service credentials on the server and derives a different computer credential for each Dot."

**M1.3 MCP 工具按只读/写分级审批** — README「Connections」：
> "Read-only tools run on their own. Any other tool pauses for an **Approve & run** card in chat, and only your approval runs it. You can turn each tool on or off per Dot."

**M1.4 后台计划任务：租约过期 ⇒ 标记 Interrupted ⇒ 显式重试** — README「Features」：
> "Scheduled tasks run in their original conversation. If a worker stops or its lease expires during a run, OpenDots marks that run **Interrupted** and waits for an explicit retry."

**M1.5 自动保存三态**：报告进度 / 失败保留草稿 / 修订号防陈旧覆盖 — README「Spaces」：
> "Autosave reports its progress, failed saves retain your draft, and revision checks prevent stale edits from overwriting newer content."

**M1.6 遥测可关闭 + 缺配置须给出清晰 setup 态** — README：
> "Set `COPILOTKIT_TELEMETRY_DISABLED=true` or `DO_NOT_TRACK=1` to opt out"; "Missing configuration should produce a clear setup state, and test fixtures should remain visibly separate from live integrations."

### 1.3 映射表

| Source | Pattern (mechanism) | NeoTrix mapping node | 判定(强化/新增/design-only) + consumer |
|---|---|---|---|
| OpenDots | HITL 审批卡：写动作前挂起会话，改稿需重新审批 | `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_approval/human_approval.rs:12`（`ApprovalRequest { id, action, risk_level, expires_at, status }`）+ `PermissionMode {Ask, Auto{scope_dir}, Full}`（`human_approval.rs:36-40`）· `confirmation_gate/mod.rs:17` `ConfirmationType::{BrowserCreation,Login,FormSubmission,FileUpload,…}` | **强化** — 机制已在位；消费者：`nt_shield_sandbox` 执行面 + `nt_contract_registry` 的 `ControlledReplay` authority（`crates/neotrix-neobot/src/nt_contract_registry.rs:343`） |
| OpenDots | 每 agent 一容器：独立 browser profile + per-agent 凭据 + 按粒度授权 | `neotrix-core/src/l1_action/nt_io/nt_io_browser_engine/engine/nt_cdp.rs:899`（`if let Some(profile) = self.config.profile_dir.as_deref() { … builder = builder.user_data_dir(profile); }`）· `nt_shield_sandbox/docker.rs:208` `LocalDockerProvider`（容器形态） | **强化** — profile 复用与容器执行面均已实现；消费者：`nt_io_browser_engine` 抓取面 + `shield_core/guard.rs` 权限面 |
| OpenDots | MCP 工具按只读/写分级，写工具须审批，可逐 Dot 开关 | `neotrix-core/src/l1_action/nt_act/plugins/mcp_protocol/tool_endpoint.rs` · `neotrix-core/src/l3_embodiment/nt_shield/shield_core/tool_inspection_stack.rs:10-14`（`InspectionResult {Allow, Deny(String), RequireApproval(String)}`） | **强化** — 审批三态已实现；消费者：`nt_contract_registry` 的 authority 判定 + `tool_inspection_stack` 的 `ToolInspector` 链 |
| OpenDots | 后台轮次租约：租约过期 ⇒ Interrupted ⇒ 显式重试（不自动重放外部写） | `neotrix-core/src/l6_meta/nt_core_scheduler/event_driven_claim.rs:26`（`Claim { task_id, attempt_id, attempt_seq, worker }`）+ `:8` 注释「冷恢复: idle/ready 成员仍持 open task (中断/进程重启后) → 新 attempt 重试同一任务而非视为 busy」· `engine.rs` `ScheduledJob { max_retries, retry_count, cooldown_secs }` | **强化** — 单调 attempt 代际 + 冷恢复重试同一任务已在位；消费者：`l6_meta` 后台循环 |
| OpenDots | 自动保存三态（进度上报 / 失败保草稿 / 修订号防陈旧写） | `neotrix-core/src/l1_action/nt_act/actions/core/checkpoint_persistence.rs` | **强化（对照）** — 持久化面已在位；**未核实**：是否实现「修订号比对防陈旧覆盖」这一条子语义 |
| OpenDots | 遥测可关闭 + 缺配置须显式 setup 态（不静默降级） | `neotrix-core/src/l1_action/nt_io/nt_io_provider/common/privacy_guard.rs`（`egress_privacy_guard`，经 `nt_context_shrink.rs:31` import 实读）· `nt_io_provider/gateway/necessity.rs:13`（`enforce` 未实现时「不做任何改写」的诚实姿态） | **强化（对照）** — 出口隐私闸 + 「不静默降级」姿态已在位；**未核实**：是否存在与 `COPILOTKIT_TELEMETRY_DISABLED` 等价的一等开关（未做穷举 grep ⇒ 按未核实记） |

**上游量化主张**：无 token/召回类数字，仅有定性描述 ⇒ 无 PROSE-ONLY 数字需要标注。

**最小 Rust 侧落地成本**：**小**（M1.1–M1.4 全部命中既有节点，零新建；若要补 M1.6 的一等遥测开关，约 1 个模块 + 1 个门）。

---

## §2 源 2 — `CopilotKit/openmuse`

### 2.1 元数据

| 字段 | 值 |
|---|---|
| 许可 | **MIT**。raw `main/LICENSE` 实读，首行 **`MIT License`**，次行 `Copyright (c) 2026 OpenMuse contributors`。SPDX：`MIT` |
| stars / forks | **5.4k / 756**（`github.com/CopilotKit/openmuse` HTML 实读） |
| 语言 | **TypeScript**（实读 `package.json`：`"name": "openmuse"`、`"packageManager": "pnpm@11.19.0"`、`apps/server`/`apps/mobile`/`apps/worker` 目录） |
| 已在册？ | **FOUND-ROW** — `"CopilotKit/OpenMuse","user-list","2674","TypeScript \| A personal agent with a browser, terminal, files, and work that keeps going built with CopilotKit and AG-UI.",""`（注意 ledger 里 owner 段写作 `CopilotKit/OpenMuse`，实际仓库名是 **`openmuse`**，大小写不一致 ⇒ 台账小瑕疵） |
| 既有吸收档？ | 无专档 ⇒ 首次机制级熔炼 |

### 2.2 具体机制

**M2.1 持久任务 worker + SQL 租约恢复中断工作** — README「Application storage」：
> "task workers coordinate through SQL leases."
> "No hidden retry occurs after an uncertain external write."

**M2.2 每次外发动作都要独立存档复核（stored action review）** — README「Google credentials」段：
> "Every send or calendar change still requires its own stored review."

**M2.3 隔离 Linux 电脑**：非 root、无宿主挂载、终端断网、30 秒上限、存 output/exit 回执 — README「Linux terminal and workspace」：
> "Commands run in a nonroot container with no host-directory mounts or credentials. … Terminal networking is disabled; public web access uses the browser worker. Commands have a 30-second limit and saved output/exit receipts."

**M2.4 持久 Chromium profile + 人类接管** — README：
> "Sessions have persistent Chromium profiles; the app can open a live screenshot console and import PDF downloads. Agent tools can read public pages and hand interactive work to the person."

**M2.5 目标监测去重 + 失败退避** — README「Goals & Tracking」：
> "recurring public-page checks for changes, text availability, or USD price thresholds, with deduplicated alerts and failure backoff."

**M2.6 命令收据（receipts）作为一等公民** — README：「saved command receipts」「saved output/exit receipts」。

### 2.3 映射表

| Source | Pattern (mechanism) | NeoTrix mapping node | 判定(强化/新增/design-only) + consumer |
|---|---|---|---|
| openmuse | 持久任务 worker + 租约：中断后新 attempt 重试同一任务，不静默重放 | `neotrix-core/src/l6_meta/nt_core_scheduler/event_driven_claim.rs:18`（`EventDrivenClaimPool` —「idle 边 + 图变更 → 原子认领并唤醒 (零轮询)」）· `l1_action/nt_act/nt_act_orchestrator/task_state_dag.rs:22`（`AttemptToken { task_id, attempt_id, attempt_seq, owner }`） | **强化** — 单调 attempt + 能力令牌 + 冷恢复语义完全对应；消费者：`l6_meta` 后台循环 / `task_state_dag` 领取门禁 |
| openmuse | 外发动作必须独立存档复核（evidence-before-claim） | `neotrix-core/src/l3_embodiment/nt_shield/shield_core/receipt.rs:19`（`AgentReceipt { run_id, input_hash, output_hash, timestamp, signature }`，`sign()` 对四元组 SHA-256）· `shield_core/audit.rs` | **强化** — 可验证回放收据已实现（比上游「存档复核」更硬：带签名）；消费者：`nt_shield_audit` 审计面 |
| openmuse | 非 root / 无宿主挂载 / 断网 / 30s 上限 / 存回执的隔离容器 | `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_sandbox/docker.rs:196`（`"docker sandbox port publish must bind loopback (127.0.0.1): got \`{}\`"`）· `shield_core/guard.rs:235-274`（`blocked_path_prefixes` 含 `/System` `/etc` `/usr/bin` …，`blocked_commands` 含 `sudo` `rm -rf /` `dd if=` `chmod 777` `| sh` `| bash` `mkfs` `reboot` …） | **强化** — 硬路径/命令 denylist + loopback 强制已在位；**缺口**：未见「容器内终端断网」等价机制（未核实） |
| openmuse | 持久浏览器 profile + 人类接管（takeover） | `neotrix-core/src/l1_action/nt_io/nt_io_browser_engine/engine/nt_cdp.rs:898-902`（`// profile 复用：继承已登录会话` → `builder.user_data_dir(profile)`）· `nt_io_browser_engine/cookies.rs`、`session.rs` | **强化** — profile 持久化已实现；**未核实**：是否有等价于「人接管同一会话」的产品面（NeoTrix 侧为 CDP 直控，未见 takeover UI 面） |
| openmuse | 周期检查去重 + 失败退避 | `neotrix-core/src/l6_meta/nt_core_scheduler/engine.rs`（`ScheduledJob { max_retries, retry_count, cooldown_secs, anchor_ts, context_gate }`）· `history.rs`（`JobRunHistory` / `JobRunRecord`） | **强化** — 退避/重试/历史已在位；**未核实**：是否有「告警去重」等价物（未找到去重键实现） |
| openmuse | 命令收据为一等公民（output/exit 存证） | `neotrix-core/src/l3_embodiment/nt_shield/shield_core/receipt.rs:41`（`AgentReceipt::emit(run_id, input, output)`） | **强化（对照）** — 收据机制已实现；**未核实**：是否覆盖「shell 退出码 + stdout」这一具体载荷形态 |

**上游量化主张**：无。

**最小 Rust 侧落地成本**：**小**（6 条中 4 条完全命中既有节点，2 条为「未核实的小语义」）。

---

## §3 源 3 — `Graphify-Labs/graphify`

### 3.1 元数据

| 字段 | 值 |
|---|---|
| 许可 | **Apache-2.0**。raw **`master`**/LICENSE 实读，首行 **`Apache License`**，次行 **`Version 2.0, January 2004`**。SPDX：`Apache-2.0`（注：`main/LICENSE` 与 `main/LICENSE.md` 均 404 ⇒ default branch = `master`） |
| stars / forks | **130.4k / 12.5k**（`github.com/Graphify-Labs/graphify` HTML 实读） |
| 语言 | **Python**（实读 `master/pyproject.toml`：`[build-system] requires = ["setuptools>=83.0.0"]`，`name = "graphifyy"`，`version = "0.9.93"`） |
| 已在册？ | **FOUND-ROW** — `"Graphify-Labs/graphify","trendshift","","","yearly#22"`（ledger 未记 stars/language） |
| 既有吸收档？ | **YES — `docs/architecture/absorption/ABSORPTION-GRAPHIFY.md`（2026-09-21，状态「Pattern Extraction Complete」）** ⇒ 本条**不复吸**，改为**审既有映射是否正确** |

### 3.2 具体机制

**M3.1 每条边带来源置信标签**（`EXTRACTED` = 源码显式；`INFERRED` = 解析推导）— README：
> "Each connection is tagged `EXTRACTED` (explicit in the source) or `INFERRED` (resolved by graphify), so you can tell what was read directly from what was inferred."

**M3.2 确定性本地 AST 解析（tree-sitter），不用 LLM** — README：
> "Code is parsed with tree-sitter AST: deterministic, no LLM, nothing leaves your machine."

**M3.3 社区发现（Leiden）+ god nodes（最连通概念）** — README「What it does」表：*"Communities — The graph split into subsystems (Leiden), with LLM-free labels"*；*"God nodes — The most-connected concepts"*

**M3.4 产物带 schema 版本，可检测不兼容格式变更** — README：
> "The persisted graph includes `graph.schema_version` so integrations can detect incompatible format changes"

**M3.5 CLI 三态退出码**（0 有答案 / 3 名字歧义 / 4 无匹配节点）— README「Using the graph directly」：
> "A name that matches several nodes is refused with the candidates listed rather than guessed. Scripts can read the outcome from the exit code: `0` an answer, `3` an ambiguous name, `4` no matching node."

**M3.6 一次安装写入 20+ 助手（项目级 vs 用户级），无服务无守护** — README「Install」/「Agent integration」：`graphify install --project` 写 `.claude/skills/graphify/SKILL.md` 或 `.agents/skills/graphify/SKILL.md`（+ `references/` sidecar）。

**M3.7 hook-guard 有界且 fail-open** — README：
> "It needs … a bounded two-second, 256 KiB-in/64 KiB-out call, and fails open."

### 3.3 既有映射审查（ABSORPTION-GRAPHIFY.md 是否正确）

| 既有档的断言 | 实测 | 判定 |
|---|---|---|
| 「Confidence Labels：EXTRACTED/INFERRED/AMBIGUOUS on every edge → L0 cross-layer types, L5 decision traces」 | 档 §2.1 提的是**适配计划**（ASCII 框图）。实读代码：`neotrix-core/src/l5_cognition/nt_core_arch_fitness.rs:575` `pub struct ConfidenceLabelFitness`，`:573` 自述「每条**直接引用按定义标注 EXTRACTED**」⇒ **INFERRED / AMBIGUOUS 两档在代码中不存在**；且覆盖面是 **L0–L6 跨层引用**，不是「每条知识图谱边」 | **既有映射部分正确、且被高估**：EXTRACTED 存在；INFERRED/AMBIGUOUS 未实现；覆盖面被说宽了 |
| 「Knowledge Graph Query → L2 Perception knowledge graph」 | `neotrix-core/src/l2_perception/nt_world/temporal_kg/mod.rs:1`「NT-WORLD Temporal Knowledge Graph: 带时间维度的知识图谱」· `graph_traversal.rs` · `pagerank.rs` | **正确** |
| 「Pipeline Architecture → L1/L2 pipeline」 | `l1_action/nt_act/actions/core/nt_act_workflow.rs`（DAG 编排）· `l2_perception/nt_core_e8/` 分阶段 | **正确（对照）** |
| 「Anti-Drift Generation：skillgen --check in pre-commit」 | 本仓对应物是 `plugins/scripts/ops/check_derived_freshness.py:21`（`freshness_check(artifact, root) -> (FRESH\|STALE\|UNKNOWN, reason)`，试点产物 `.neotrix/layer-map.json`） | **正确（等价形态）** |
| 「Every edge explained（置信标签）→ L0 cross-layer types」 | 见上 | **部分正确** |

### 3.4 映射表

| Source | Pattern (mechanism) | NeoTrix mapping node | 判定(强化/新增/design-only) + consumer |
|---|---|---|---|
| graphify | 边级来源置信标签（EXTRACTED / INFERRED） | `neotrix-core/src/l5_cognition/nt_core_arch_fitness.rs:575` `ConfidenceLabelFitness`（`:573` 注释：「每条直接引用按定义标注 EXTRACTED」）· `l2_perception/nt_core_code_search.rs:179` `pub confidence: f64` + `:452`（`MayBreak`=0.8 / `Review`=0.5 的数值置信） | **强化（部分，需修既有档的表述）** — 已有**数值**置信（1.0/0.8/0.5）；**无** EXTRACTED/INFERRED/AMBIGUOUS 三值来源标签；消费者：`nt_core_arch_fitness` 自检面 + `nt_core_code_search` 冲击分析 |
| graphify | 确定性本地 AST 解析（tree-sitter），零 LLM | `neotrix-core/src/l2_perception/nt_core_code_search.rs:31`（`std::process::Command::new("rg")`）+ 正则符号索引（`by_name` / `by_file`） | **强化（对照，机制不同）** — 我方是 **rg + 正则**，非 AST；无 tree-sitter 依赖。**差异入账**：rg 拿不到「调用点解析」，故只能做同名/邻近启发式（这正是 `analyze_impact` 置信度只有 0.8/0.5 的原因） |
| graphify | 社区发现 + god nodes（最连通概念） | `neotrix-core/src/l2_perception/nt_world/temporal_kg/pagerank.rs`（`personalized_page_rank` 导出）· `graph_traversal.rs` | **强化（对照）** — 有重要性排序与图遍历；**未核实**：是否有 Leiden 式**社区划分**（未找到 community detection 实现） |
| graphify | 产物带 schema 版本，供集成方检测不兼容 | `crates/neotrix-neobot/src/nt_contract_registry.rs:346`（`CapabilityContract { …, schema_version: 1 }`） | **强化** — 契约注册表已带 `schema_version`；消费者：`nt_http_engine` 的 `tool_schemas()` |
| graphify | CLI 三态退出码（0 答案 / 3 歧义 / 4 无匹配） | `plugins/scripts/ops/nt_worktree_gate.sh:15`（`# check 体检 + 分类（退出码：0 无可回收 / 3 有可回收 target / 4 有脏 worktree）`）· `plugins/scripts/ops/nt_find.py:60`（`sys.exit(f"nt_find: index not found: {INDEX}")`） | **强化（对照）** — **同一约定已在另一域落地**（worktree 门 0/3/4）；**缺口**：`nt_find.py` 只有 0/1，无「歧义 ⇒ 3」态 ⇒ 若要复制 graphify 的三态 CLI 语义，需改 `nt_find.py`（**新增**，约 1 门 + 1 测试） |
| graphify | 一键写入 20+ 助手的 skill（项目级/用户级二分） | `plugins/skills/SKILL-SPEC.md:9-15`（`skill-<name>/ SKILL-SPEC.md + references/ + scripts/ + tests/`）· `:64`「**references/ loaded on-demand** — not preloaded into context」· 71 个 `SKILL.md`（frontmatter 统一：`name/description/version/author/license/triggers`） | **强化** — 统一 skill 契约 + 按需加载侧车已在位；消费者：`plugins/skills/` 全族 + `nt_find.py` 索引 |
| graphify | hook-guard 有界（2s / 256KiB-in / 64KiB-out）且 fail-open | 无等价物 | **新增（design-only）** — 我方 hook 面为 `plugins/scripts/ops/*.sh` 门，无「拦模型工具调用并 fail-open 降级」的面。落地成本：约 1 个 shell 门 + `--selftest` 双向夹具（遵「新门必须先证明自己会失败」硬规） |

**上游量化主张（全部 PROSE-ONLY，代码未强制）**：LOCOMO recall@10 = 0.497（对比 mem0 0.048 / supermemory 0.149）；LongMemEval-S QA 76%；ERPNext key-fact coverage 82.0%（基线 70.8%）；「Cut agent token spend by 80%」；judge 复核「90.6% agreement, Cohen's kappa 0.81」；32 语言 README 转译。⇒ **不引用这些数字作为结论**。

**最小 Rust 侧落地成本**：**小—中**（多数已命中；真要补的是 EXTRACTED/INFERRED/AMBIGUOUS 三值标签 ≈ 1 个枚举 + 1 处 `analyze_impact` 赋值改造 + 1 门，属**新增**；AST 解析层是**大**，不建议）。

---

## §4 源 4 — `thesysdev/openui`

### 4.1 元数据

| 字段 | 值 |
|---|---|
| 许可 | **MIT**。raw `main/LICENSE` 实读，首行 **`The MIT License (MIT)`**，次行 `Copyright (c) 2011-2024 Thesys Inc.`。SPDX：`MIT` |
| stars / forks | **12.7k / 857**（`github.com/thesysdev/openui` HTML 实读） |
| 语言 | **TypeScript**（实读 `package.json`：`"name": "OpenUI"`, `"packageManager": "pnpm@10.33.0"`，`packages/*` 十余个 npm 包） |
| 已在册？ | **FOUND-ROW** — `"thesysdev/openui","user-submitted","10466","TypeScript \| The Open Standard for Generative UI","absorb-2026-10-09#MIT #analyzed #artifact:ts-H4b #wired:SkillEntry.requirements"` |
| 既有吸收档？ | **YES — `docs/architecture/absorption/ABSORPTION-OPENUI-2026-10-16.md`（+ §3 追熔炼）+ `ABSORPTION-UI-GENERATIVE-2026-10-19.md`** ⇒ **不复吸**，改为**审既有映射** |

### 4.2 具体机制

**M4.1 组件库 ⇒ 生成 system prompt（规格即供给，同一物）** — README「How it works」：
> "1. Define or reuse a component library. 2. Generate a system prompt from that library."

**M4.2 流式优先的紧凑 UI 语言 + 逐 token 增量渲染** — README：「OpenUI Lang - A compact language for structured UI generation designed for streaming output.」

**M4.3 类型化组件契约（Zod）** — README：「Typed component contracts - Define component props and structure up front with Zod schemas.」

**M4.4 流式错误纪律：`meta{incomplete, unresolved, orphaned, errors}`，错误压到结束** — 既有档 `ABSORPTION-OPENUI-2026-10-16.md §3.0` 实读 `src/parser/parser.ts` 记录。

**M4.5 可观测事件总线 + 云 sink** — README 仓结构列 `packages/observability/`「Framework-free observability event bus」· `packages/observability-cloud/`。

**M4.6 反馈卫生：代发反馈前剥离个人信息与代码，且须先取得批准** — README「Feedback」：
> "They remove personal details and code from the message and ask for your approval before sending it."

### 4.3 既有映射审查（ABSORPTION-OPENUI-2026-10-16.md 是否正确）

| 既有档断言 | 实测 | 判定 |
|---|---|---|
| 「库→提示约束＋Zod 契约 → NTS-C02 typed 契约＋facade」 | 既有档 §3.1 落地为 `register_builtin_tool_contracts()`：**实读** `crates/neotrix-neobot/src/nt_contract_registry.rs:339`（15 个内置工具逐字登记 description + `input_schema`），`:391` `ensure_builtin_tool_contracts()` 用 `OnceLock` 包一次；调用点 `crates/neotrix-neobot/src/nt_http_engine.rs:706` 与 `:3096` | **正确且已物化** |
| 「覆盖门 `tool_schemas_covered_by_contract_registry`」 | **实读** `crates/neotrix-neobot/src/nt_http_engine.rs:3094` `fn tool_schemas_covered_by_contract_registry()` ⇒ 门真实存在 | **正确** |
| 「反馈先剥离＋先批准 → `redact_secrets`（`docker.rs:206` 日志边界）」 | **实读** `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_sandbox/docker.rs:206` ⇒ `crate::l3_embodiment::nt_shield::shield_core::redaction::redact_secrets(&args.join(" "))`（函数本体在 `shield_core/redaction.rs:153`）⇒ **行号引用精确命中** | **正确** |
| 「observability 事件总线 → 我方仅注释提及，无活 bus → ledger-intake」 | 既有档已判为缺口。本轮复核 `neotrix-core/src/l3_embodiment/nt_shield/shield_core/guardrails.rs:2` 仅有「output screening」注释，**未找到**框架无关事件总线 ⇒ 该缺口**仍然成立** | **正确（缺口仍在）** |

### 4.4 映射表

| Source | Pattern (mechanism) | NeoTrix mapping node | 判定(强化/新增/design-only) + consumer |
|---|---|---|---|
| openui | 组件库 ⇒ 生成 prompt（规格即供给） | `crates/neotrix-neobot/src/nt_contract_registry.rs:339` `register_builtin_tool_contracts()`（description/input_schema 与 `tool_schemas()` 字面量逐字一致，authority 统一 `ControlledReplay`） | **强化（已物化，确认）** — 消费者：`nt_http_engine.rs:706` 供给侧 + `:3094` 覆盖门 |
| openui | 类型化工具契约（schema 前置定义） | `neotrix-core/src/l1_action/nt_act/tool_contract/mod.rs:3`（`ToolContract { name, version, input_schema, output_schema, required_permissions, max_execution_ms, cost_per_call }` + `validate_input()`） | **强化** — 契约结构已在位；消费者：`nt_contract_registry` + 工具调用面 |
| openui | 流式增量解析 + 显式 incomplete/orphaned/errors 元数据 | `neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/nt_context_shrink.rs:1-13`（出口上下文压缩：只压 `Role::Tool` 大输出；system/assistant/user 一律不动；`meta` 级完整性记录） | **强化（对照，机制不同）** — 我方是**出口压缩**而非**生成侧流式渲染**；**未核实**：是否存在「incomplete/orphaned」式解析元数据（未找到生成侧解析器） |
| openui | 反馈先剥离个人信息与代码 + 先批准再发送 | `neotrix-core/src/l3_embodiment/nt_shield/shield_core/redaction.rs:153` `redact_secrets()` · `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_sandbox/docker.rs:206`（日志边界调用点）· `nt_shield_approval/human_approval.rs:36` `PermissionMode::Ask` | **强化（确认）** — 既有档映射与行号均正确；消费者：`nt_shield_sandbox` 执行面 + `redaction` 出口面 |
| openui | 框架无关 observability 事件总线 + 云 sink | 无活 bus（既有档 §1 已判缺口；本轮复核 `shield_core/guardrails.rs:2` 仅注释） | **design-only（ledger-intake，触发条件：遥测/可观测需求出现时不预建）** — 消费者：暂无 |
| openui | 紧凑流式 UI 语言（token 效率）本身 | `plugins/skills/design/`（设计族）+ `desktop-ui/`（渲染面） | **design-only** — NeoTrix 侧无「模型产出组件树 → 渲染」的语言层；`ABSORPTION-UI-GENERATIVE-2026-10-19.md` 已把方向定为 Generative UI。**未核实**：是否已有 Rust 侧组件树协议落地 |

**上游量化主张（PROSE-ONLY）**：OpenUI Lang vs JSON token 数 −52.8%（total 4800 vs Vercel 10180 / C1 9948，7 场景 tiktoken GPT-5 encoder，仓库自带 `benchmarks/`）；「up to 67% fewer tokens」；对比表「Latency 4.9s vs 14.2s」。⇒ 数字仅记为上游自报，**未独立复现**。

**最小 Rust 侧落地成本**：**小**（既有映射已物化且经本轮复核正确，零新代码；若要补流式 UI 语言本身 = **大**）。

---

## §5 源 5 — `trailhq/Trail-Code`

### 5.1 元数据

| 字段 | 值 |
|---|---|
| 许可 | **MIT**。raw `main/LICENSE` 实读，首行 **`MIT License`**，次行 `Copyright (c) 2026 Context Graph Engine contributors`。SPDX：`MIT` |
| stars / forks | **10.5k / 931**（`github.com/trailhq/Trail-Code` HTML 实读） |
| 语言 | **TypeScript**（实读 `package.json`：`"name": "@nanonets/graft"`, `"version": "0.23.0"`, `"license": "MIT"`，description「Build a repo's context graph as a folder of linked markdown files」⇒ **graft 更名 Trail-code**，包名未改） |
| 已在册？ | **NOT-IN-CENSUS** — `grep -i "trailhq\|trail-code\|Trail Code" docs/architecture/absorption-sources/repos.csv` **零命中**（同批 `yc-software/qm` 亦零命中）⇒ **本条为台账新增源** |
| 既有吸收档？ | 无专档 ⇒ 首次机制级熔炼 |

### 5.2 具体机制

**M5.1 graft map 双层**：tree-sitter 逐符号调用图（`graft/.graph/wiring.json`）+ 可读 markdown 节点图 — README「How the graph gets built」：
> "Tier 1 is tree-sitter: every symbol and call edge, no model, no key."
> "Alongside the markdown graph, `trail build` builds `graft/.graph/wiring.json` (a per-symbol code graph) plus a per-file wiring card mirroring your source tree."

**M5.2 一节点三深度**（summary 说「是什么」/ crux 给「怎么做」/ sources 指「去哪」）— README「What's in a node」：
> "**Crux** | The handful of lines that actually carry the logic … Lifted straight from the source and stored inline"
> "The crux is stored as the code itself, not as a line range, on purpose. Line numbers drift whenever unrelated code above them shifts"

**M5.3 编辑后即时「blast radius」** — README：*"editing a file surfaces what depends on it (blast radius)"*；MCP 工具 `trail_trace_calls`（`direction: out`, N levels deep for blast radius）。

**M5.4 learning = 带 frontmatter 的文件**（`title/author/date/cost/touches`），`touches` 决定下轮召回 — README：
> "```yaml\n---\ntitle: Keep the default retry count at 4\nauthor: Anirudh\ndate: 2026-10-09\ncost: { tokens: 27400 }\ntouches:\n  - client.go\n---"
> "`touches` is how the next session on `client.go` finds it."

**M5.5 `trail check`：分支 diff × 全队 learning，冲突 ⇒ exit 1** — README：
> "checking 1 changed file against 1 learning and 0 skills\n✗ client.go:51 … · 1 conflict · fix it, or say why in the commit message or PR description"

**M5.6 陈旧检测**：statusline 显示 `⚠ N stale`（图落后于代码）— README「Claude Code (deep integration)」。

**M5.7 每次查询先按工作树指纹刷新，只重建变动部分** — README：
> "A retrieval call stats the tree against the last build's fingerprint (about 50ms on this repo), and rebuilds only if something moved … uncommitted, unstaged, or staged all look the same."

### 5.3 映射表

| Source | Pattern (mechanism) | NeoTrix mapping node | 判定(强化/新增/design-only) + consumer |
|---|---|---|---|
| Trail-Code | 编辑后 blast radius（谁依赖我） | `neotrix-core/src/l2_perception/nt_core_code_search.rs:408` `analyze_impact(&self, changed: &[&str])` → `ImpactResult { symbol, depth: ImpactDepth::{WillBreak,MayBreak,Review}, confidence }`，`:422` `confidence: 1.0` / `:452` `0.8` / `:455` `0.5` | **强化（强匹配）** — 深度分组 + 置信度 + 变更前风险评估，与上游 `trail_trace_calls` 语义同构；消费者：`nt_core_code_search` 检索面 + `R-P85` blast-radius 语义 |
| Trail-Code | 学习 = 带 frontmatter 的文件，`touches` 决定召回范围 | `neotrix-core/src/l4_emotion/nt_memory/`（KB / `nt_memory_kb/nt_memory_snapshot.rs` / `add_only_writes/memory_entry.rs`）· `experience/` 目录 | **强化（对照，形态不同）** — 我方记忆是 KB 行 + 快照，非「可进 PR 的 markdown 文件」；**缺口**：无 `touches`（改动文件 → 关联记忆）这类**文件级反向索引**（未核实） |
| Trail-Code | `trail check`：分支 diff × 学习冲突 ⇒ exit 1 | `plugins/scripts/ops/nt_handoff_attest.py`（交接 stamp，防无声篡改）· `plugins/scripts/ops/nt_worktree_gate.sh`（双闸） | **新增（design-only）** — 无「分支 diff × 团队学习冲突检测」门；落地 ≈ 1 个 python 门 + 变异自证（成本 **小—中**） |
| Trail-Code | 派生图陈旧检测（`⚠ N stale`） | `plugins/scripts/ops/check_derived_freshness.py:21`（`freshness_check(artifact, root) -> (FRESH\|STALE\|UNKNOWN, reason)`，三态判据，试点 `.neotrix/layer-map.json`） | **强化** — 三态新鲜度门已在位且有实测痛史驱动；消费者：CI 门面 |
| Trail-Code | 查询前按工作树指纹刷新（增量重建） | `neotrix-core/src/l0_substrate/nt_cas.rs:37` `put()` 内容寻址去重（**注**：该文件哈希实为 FNV-1a，见 §9） | **强化（对照）** — 有内容寻址缓存；**缺口**：无「按工作树指纹判定图是否陈旧并增量重建」的等价自动路径（未核实） |
| Trail-Code | crux 存代码文本而非行号（行号会漂移） | `neotrix-core/src/l2_perception/nt_core_code_search.rs:14`（`CodeSearchResult { file, line, column, content }` — **带行号**） | **design-only** — 我方仍以行号为主；上游「存文本不存行号」是可选设计，落地 ≈ 改 `CodeSearchResult` 载荷（成本 **小**），但会牵动消费方（**未核实**影响面） |
| Trail-Code | 逐符号调用边（tree-sitter `calls` 解析） | `nt_core_code_search.rs:31`（`Command::new("rg")` + 正则符号索引 `by_name`/`by_file`） | **强化（对照，机制不同）** — 我方无 AST 级调用边 ⇒ 只能同名/邻近启发式（这解释了 0.8/0.5 置信） |

**上游量化主张（PROSE-ONLY）**：SWE-bench Verified 33/50 vs 冷启 27/50（+12 分）；162 轮基准「成本 −32%、未缓存输入 token −42%、工具调用 −46%、延迟 −60%、正确率持平 93%」；pull 变体正确率 98%；PocketBase「−21% 成本 / −14% 墙钟 / 5/5 PR 复现」。⇒ 全部为上游自报，**未独立复现**，不引用为结论。

**最小 Rust 侧落地成本**：**中**（blast radius 已命中；真新增的是「分支 × 记忆冲突门」+「文件级记忆反向索引」两项，各 ≈ 1 模块 + 1 门）。

---

## §6 源 6 — `jiwoochris/artex-global`

### 6.1 元数据

| 字段 | 值 |
|---|---|
| 许可 | **AGPL-3.0 — 非宽松 copyleft，必须显式说明**。raw `main/LICENSE` 实读，首行 **`GNU AFFERO GENERAL PUBLIC LICENSE`**，次行 **`Version 3, 19 November 2007`**。SPDX：`AGPL-3.0`。⛔ **AGPL 的网络条款**：若修改并「通过网络向用户提供服务」，必须向这些用户提供完整对应源码。⇒ **NeoTrix 只取「机制/架构模式」，逐字代码零取用**（与 BATCH-18 记录的 2 条 AGPL 处置一致） |
| stars / forks | **1.9k / 2.1k**（`github.com/jiwoochris/artex-global` HTML 实读） |
| 语言 | **Go**（实读 `go.mod`：`module github.com/Autumn-27/artex`，`go 1.26.3`，依赖 `jackc/pgx/v5`、`lqqyt2423/go-mitmproxy` 等） |
| 已在册？ | **FOUND-ROW** — `"jiwoochris/artex-global","trendshift","","","census-2026-10-19 topics_pentesting#8"`（ledger 未记 stars/language ⇒ 本轮补齐） |
| 既有吸收档？ | 无专档 ⇒ 首次机制级熔炼。⚠️ 该仓 README 自带「仅限授权环境」的强约束与 2026-10 韩国金融机构数据泄露报道 ⇒ **只取防御/架构侧机制** |

### 6.2 具体机制

**M6.1 双图结构**：全局共享 asset graph（`root_domain/subdomain/ip/service/app/endpoint`，去重键由程序算，agent 只交原始信息）+ 每任务独立的 exploration graph（`goal/intent/fact/finding/hint`，边 `spawns/derived_from/yields/proves`），两图用 anchor 双向索引 — README「The dual graph」：
> "**Asset graph (globally shared)** — the source-of-truth asset store shared across tasks … the dedup keys are all computed by the program; agents submit only the raw information."
> "**The two graphs are linked by anchors** — `exploration_anchors(node_id, asset_id)` pins intents, facts, and findings to concrete assets."

**M6.2 planner 是唯一意图生产者；worker 只领一个 intent、执行、写入、然后停** — README：
> "**A worker** takes a **single intent**, executes it with real tools, writes the new assets/facts/findings into both graphs, and then stops."

**M6.3 图变更 → debounce → 唤醒 planner ⇒ 闭环** — README「The engine and the intent lifecycle」：
> "The engine is an **event-driven closed loop**. When the graph changes it wakes the planner; when the planner emits an intent a worker claims and executes it and writes the results; that write in turn triggers the next round."

**M6.4 worker 间「执行过程」级信息交换** — README：
> "`search_all_worker_traces(q)` — search the execution processes of other workers in the same task by keyword (the worker's own intent steps are excluded automatically)."

**M6.5 planner 跨轮持久的共享 todolist（串行攻击链，一步一intent）** — README：
> "the planner holds a **planning todolist that persists per task and is shared across wakes.** … assigns intents **one step at a time in dependency order** (it does not unfold the whole chain ahead of time in a single round)."

**M6.6 guard / intercept 工具审批闸** + **MITM 流量录制代理（带 CA）** + **异步 DNS/HTTP enrichment** — README 架构图 `PROXY["traffic-recording proxy　MITM + CA recording"]` / `GUARD["guard / intercept　tool approval gate"]` / `ENR["enrich　async DNS / HTTP enrichment"]`。

### 6.3 映射表

| Source | Pattern (mechanism) | NeoTrix mapping node | 判定(强化/新增/design-only) + consumer |
|---|---|---|---|
| artex-global | 图变更 → 零轮询唤醒 → 原子领取 → 执行 → 写回 → 再唤醒（事件驱动闭环） | `neotrix-core/src/l6_meta/nt_core_scheduler/event_driven_claim.rs:1`（「event_driven_claim — 事件驱动共享调度: idle 边 + 图变更 → 原子认领并唤醒 (**零轮询**)」）· `:14`「分发唤醒失败仅回滚本次精确 dispatch (attemptId 等值校验)」 | **强化（强匹配）** — 语义几乎逐条对应；消费者：`l6_meta` 后台循环 |
| artex-global | worker 只领一个 intent、执行、写入、停（单粒度任务边界） | `neotrix-core/src/l1_action/nt_act/nt_act_orchestrator/task_state_dag.rs:8`（「任务带显式 `dependencies`; 仅当全部依赖 reach completed 才可 claim; 严格状态迁移表 `pending → claimed → in_progress → completed`（终态不可变）」）· `:22` `AttemptToken` | **强化** — 依赖感知 + 单次认领 + 终态不可变已在位；消费者：`task_state_dag` 领取门禁 |
| artex-global | 工具审批闸（guard / intercept） | `neotrix-core/src/l3_embodiment/nt_shield/shield_core/tool_inspection_stack.rs:9`（`InspectionResult { Allow, Deny(String), RequireApproval(String) }`，5 层 `ToolInspector`）· `shield_core/guard.rs:255-273`（`blocked_commands` denylist） | **强化** — Allow/Deny/RequireApproval 三态 + denylist 已在位；消费者：`nt_shield_sandbox` 执行面 |
| artex-global | MITM 流量录制（带 CA） | `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_traffic/mitm.rs:12-15`（`use … nt_shield_stealth_net::ca_cert::{build_client_tls_config, build_mitm_server_config, parse_sni_from_client_hello, CaCertManager}`）· `nt_shield_traffic/analyzer.rs` | **强化** — MITM + CA 已在位；**未核实**：是否保留「完整过程录制」用于事后回放（`analyzer.rs` 侧未见进程级录制断言） |
| artex-global | 双图（全局共享资产图 + 每任务进度图）用 anchor 双向索引 | `neotrix-core/src/l2_perception/nt_world/temporal_kg/`（`knowledge_graph.rs` / `graph_traversal.rs` / `pagerank.rs`）· `neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_knowledge_graph.rs` · `nt_multi_graph_memory.rs` | **强化（对照）** — 有时序知识图谱与多图记忆；**缺口**：未核实存在「全局共享图 ↔ 每任务进度图」的显式 anchor 双向索引（**未核实**，不写「无」） |
| artex-global | 跨轮持久的共享 todolist（串行链，一步一 intent） | `neotrix-core/src/l1_action/nt_act/actions/core/nt_act_workflow.rs:26`（`Workflow { id, name, tasks: Vec<TaskDefinition>, edges: Vec<TaskEdge>, config }`，`max_parallel` / `retry_policy` / `error_handling`） | **强化** — DAG + 依赖 + 并行上限已在位；**未核实**：是否实现「跨轮持久化、每次只推进一步」的 planner 侧语义 |
| artex-global | worker 间执行过程级检索（`search_all_worker_traces`） | `neotrix-core/src/l6_meta/nt_core_scheduler/history.rs`（`JobRunHistory` / `JobRunRecord`）· `l4_emotion/nt_memory/evidence_ledger/mod.rs` | **design-only** — 有运行历史与证据账本；**未核实**：是否提供「跨 worker 过程全文检索且自动排除自身」的接口 |

**上游量化主张**：README 未给 token/召回类数字；`gpt-4o` token-cap 陷阱（16,384 vs 32,768）与 `claude-opus-4-8` 四角色语言一致性是**实测描述**（PROSE-ONLY，无代码强制）。

**最小 Rust 侧落地成本**：**小—中**（7 条中 4 条强命中既有节点；真新增是「anchor 双向索引」与「跨 worker 过程检索」，各 ≈ 1 模块）。

---

## §7 源 7 — `rlaope/oh-my-hermes`

### 7.1 元数据

| 字段 | 值 |
|---|---|
| 许可 | **MIT**。raw `main/LICENSE` 实读，首行 **`MIT License`**，次行 `Copyright (c) 2026 oh-my-hermes contributors`。SPDX：`MIT` |
| stars / forks | **3.5k / 263**（`github.com/rlaope/oh-my-hermes` HTML 实读） |
| 语言 | **Python**（实读 `pyproject.toml`：`[build-system] requires = ["setuptools>=77"]`，`name = "oh-my-hermes"`，`version = "4.0.0"`，`requires-python = ">=3.11"`，`license = "MIT"`） |
| 已在册？ | **FOUND-ROW** — `"rlaope/oh-my-hermes","user-list","2997","Python \| All in one plugin for Hermes Agent ⚚ the coding intelligence, a long-term memory system and model optimized wo",""` |
| 既有吸收档？ | 无专档 ⇒ 首次机制级熔炼 |

### 7.2 具体机制

**M7.1 请求打分后再派发，且「哪个信号抬高了分数」必须被点名** — README「01 · Per-model tuning」：
> "It starts here, at routing: every request is scored before dispatch, and every signal that moved the score is named. A rename scores light and goes to the quick lane."

**M7.2 类别链（model + effort）+ provider 拒绝时沿链回退；无法服务时拒绝派发而非静默降级** — README「02 · Categories you own」：
> "A chain advances when a provider rejects a model, and a dispatch that would inherit a provider which cannot serve the model is refused instead of silently downgraded."

**M7.3 并行单元文件集互斥、各自 worktree 从一个 pinned SHA 分出、单轮内发工具调用** — README「04 · Parallel where it is safe」：
> "`ulw-work` splits an accepted plan into units that never share a file, gives each one its own worktree branched from one pinned SHA, and lets a unit issue its tool calls in one turn."

**M7.4 四态 typed 结果**（process exited / schema valid / verification observed / integration ready），exit 0 无证据仍停在 `reported done` — README：
> "Exit 0 with no evidence stays `reported done` until a gate checks it, and a verification receipt is reused only when revision, command, and environment all match."

**M7.5 证据分级**（`Plan · not run` / `Code · running` / `Code · reported done` / `Test · verified`）— README「Evidence Before Claims」表：
> "| `Code · reported done` | The executor said it finished. Nobody checked the result. |"

**M7.6 计价遥测：不可计价必须读 `unknown`，绝不读 `$0`** — README：
> "A cost of zero renders only when the host confirmed it; an unpriced call says `unknown`, not `$0`."

**M7.7 长期记忆：先落审阅卡 → 记/拒/延（写明理由）→ 注意力分层（active→reference→archive）→ 按预算裁剪的 recall pack** — README「08 · A long-term memory that a reviewer admitted」。

### 7.3 映射表

| Source | Pattern (mechanism) | NeoTrix mapping node | 判定(强化/新增/design-only) + consumer |
|---|---|---|---|
| oh-my-hermes | 派发前打分，且每个影响分数的信号被点名 | `neotrix-core/src/l1_action/nt_act/semantic_routing/pattern.rs:14`（`BehaviorPattern { id, name, pattern_type, keywords, embedding, associated_skills, trust_boundary, priority, policy_trace, fan_in_queue }`）· `semantic_routing/router.rs:9`（`PatternRouter` 持 `policy_traces: Vec<PolicyTrace>` + `routing_cache`） | **强化（强匹配）** — `policy_trace` 即「哪个信号抬高了分数」的记账面；消费者：`semantic_routing` 派发面 |
| oh-my-hermes | 类别链 + provider 拒绝则回退；不可服务则**拒绝**而非静默降级 | `neotrix-core/src/l1_action/nt_io/nt_io_provider/catalog/model_pool.rs:29`（`UnifiedModelEntry { id, display_name, category: ProviderCategory, … }`，统一模型池聚合本地 GGUF + 云端免费 API + 运行中端点）· `catalog/provider_catalog.rs` · `gateway/routing/selection.rs` · `pool/nt_provider_pool.rs` | **强化** — 模型池 + 类别 + 选择面已在位；**未核实**：是否有「provider 拒绝 → 沿链回退 / 无法服务 → 拒绝派发」的显式实现（未找到该分支代码） |
| oh-my-hermes | 并行单元文件集互斥 + 各自 worktree + 单轮发工具 | `plugins/scripts/ops/nt_worktree_gate.sh:1-18`（worktree 门：创建/回收约束 + 磁盘体检；`check` 退出码 0/3/4）· `neotrix-core/src/l1_action/nt_act/nt_act_orchestrator/task_state_dag.rs:22` `AttemptToken`（属主唯一） | **强化（对照）** — 隔离机制在位；**缺口**：未核实存在「计划切分时保证文件集互斥」的静态检查（未找到该判据） |
| oh-my-hermes | 证据分级：reported done ≠ verified | `neotrix-core/src/l1_action/nt_act/agent_loop/manager.rs:29`（`TaskStatus { Pending, InProgress, Completed, Failed, Escalated }`）+ `agent_loop/auditor.rs` + `agent_loop/checker_executor.rs`（只读校验执行体） | **强化（对照，粒度不同）** — 我方有「执行体 + 独立审计体」与 `Escalated` 态；**缺口**：未见与上游一字对应的 4 级证据标签（`not run` / `running` / `reported done` / `verified`） |
| oh-my-hermes | 记忆先过审阅门（记/拒/延，理由留痕） | `neotrix-core/src/l4_emotion/nt_memory/admission_control/gate.rs:5`（`AdmissionDecision { Accept, Reject, FlagForReview }`）· `admission_control/scorer.rs` · `admission_control/policy.rs` | **强化（强匹配）** — 三态准入 + 决策日志（`log: Vec<String>`）已在位；消费者：`nt_memory` 写面 |
| oh-my-hermes | 记忆注意力分层 + 衰减剪枝 | `neotrix-core/src/l4_emotion/nt_memory/decay_forgetting/config.rs:22`（`DecayConfig { half_life_days, min_salience_threshold, max_entries, enable_pruning, weights }`）· `decay_forgetting/pruner.rs` · `decay_forgetting/salience.rs` | **强化** — 半衰期 + 显著度阈值 + 硬上限剪枝已在位；**未核实**：是否为「显式三档（active/reference/archive）」而非连续衰减 |
| oh-my-hermes | 按 token 预算裁剪的 recall pack | `neotrix-core/src/l1_action/nt_io/nt_io_provider/health/context_budget.rs` · `gateway/nt_context_composition.rs` | **强化（对照）** — 有上下文预算与组装面；**未核实**：是否有「召回包按任务排序 + 预算裁剪 + 冲突消解」的完整三段式 |
| oh-my-hermes | 不可计价必须读 `unknown`，绝不读 `$0` | `neotrix-core/src/l1_action/nt_io/nt_io_provider/common/cost_attribution.rs:1`（按缓存类别分段计价；`Zone::Input/Output`、`Section::Static/Messages`） | **新增（design-only）** — `grep -n -i "unknown" cost_attribution.rs` **零命中** ⇒ 我方**无**「未知价」表达；落地 ≈ 1 个 `Option<Price>`/枚举 + 1 处渲染 + 1 个门（成本 **小**） |

**上游量化主张（PROSE-ONLY）**：「same answers for $0.66 instead of $4.29, in 5 minutes instead of 23」（18/30 同解）；Astra 首稿「cost 10% more for the same answers」；`benchmarks/product-ab/v1` **自陈「No measured run has been published yet」** ⇒ 上游自己承认主基准未出数，引用需更谨慎。

**最小 Rust 侧落地成本**：**小—中**（8 条中 6 条命中；真新增只有「unknown 价态」这一小项）。

---

## §8 源 8 — `yc-software/qm`

### 8.1 元数据

| 字段 | 值 |
|---|---|
| 许可 | **MIT**。raw `main/LICENSE` 实读，首行 **`MIT License`**，次行 `Copyright (c) 2026 QM contributors`。SPDX：`MIT`（README 亦写「Except where otherwise noted, QM is available under the MIT License」） |
| stars / forks | **15.5k / 1.9k**（`github.com/yc-software/qm` HTML 实读） |
| 语言 | **TypeScript**（实读 `package.json`：`"name": "qm"`, `"private": true`, `"license": "MIT"`, `"engines": {"node": ">=24.15.0"}`，description「Headless core for the shared org agent (managed-agents architecture)」） |
| 已在册？ | **NOT-IN-CENSUS** — `grep -i "yc-software" docs/architecture/absorption-sources/repos.csv` **零命中** ⇒ **台账新增源** |
| 既有吸收档？ | 无专档 ⇒ 首次机制级熔炼 |

### 8.2 具体机制

**M8.1 小而固定的工具面；`execute` 在 scope 自己的持久沙箱里跑** — README「How it works」：
> "The agent has a small, fixed tool surface; one of those tools is `execute`, which runs commands in the scope's own isolated sandbox — its durable computer, where installed tools stay installed."

**M8.2 三档安全姿态（strict / auto / dangerous），窄 scope 只能收紧不能放宽** — README「Security and secrets」：
> "**Strict** — every harness tool call pauses for human approval… **Auto** (default) — blocks private-network access. **Dangerous** — no tool approval gates, and content screening only observes."
> "An org picks one security posture, which narrower scopes can only tighten"

**M8.3 预声明命令策略：审批规则 + 对递归删除/破坏性 SQL 的硬拒；在**所有**姿态下都生效（含 Dangerous）** — README：
> "The predeclared command policy — approval rules and hard denials for things like recursive deletes or destructive SQL — applies in every posture, Dangerous included."

**M8.4 独立于安全姿态的共享姿态（isolated / open）** — README：
> "**Isolated** (default) — resources stay in their scope unless explicitly shared. **Open** — on a live authenticated internal human turn, the speaker's opted-in personal files, artifacts, skills, and memory may be read in an opted-in shared room."

**M8.5 每个「人」和每个「房间」各自有 scope 化的记忆/文件/钥匙链视图/权限/crons/web apps/持久沙箱** — README「Overview」：
> "Each person and each room has its own scoped memory, files, keychain view, permissions, crons, web apps, and durable sandbox."

**M8.6 内容筛查三档（off / observe / enforce），enforce 下隔离被标记内容待放行审批** — README：
> "`securityScreen.mode`: `off` (default), `observe`, or `enforce` … `enforce` quarantines flagged content pending release approval, except under Dangerous, which caps screening at `observe`."

**M8.7 组织专属的一切收在「deployment 目录」，所有基质坐接口之后** — README「Architecture」：
> "The core itself is generic. Everything specific to one company — org config, custom tools and skills, sandbox image, infrastructure — lives in a **deployment directory** … Every substrate (harness, session store, sandbox, memory) sits behind an interface."

### 8.3 映射表

| Source | Pattern (mechanism) | NeoTrix mapping node | 判定(强化/新增/design-only) + consumer |
|---|---|---|---|
| qm | 窄 scope 只能收紧、绝不放宽（权限单调性） | `neotrix-core/src/l3_embodiment/nt_shield/shield_core/policy.rs:6`（`PolicyDecision { Allow, RequireConfirmation, Deny }`）+ `:16`（`strictness()`：Allow=0 < RequireConfirmation=1 < Deny=2）+ `:26`（`tightened_with()`「保证低信任源 (env/config 覆盖) 永远无法提升权限」） | **强化（强匹配）** — 权限单调性已实现（比上游三档姿态更一般）；消费者：`shield_core/policy` 策略面 |
| qm | 预声明命令策略：硬拒递归删除 / 破坏性 SQL | `neotrix-core/src/l3_embodiment/nt_shield/shield_core/guard.rs:255-273`（`blocked_commands`: `rm -rf /`、`rm -rf /*`、`dd if=`、`chmod 777`、`> /dev/`、`| sh`、`| bash`、`mkfs`、`reboot`…）· `shield_core/context_boundary.rs:118-125`（`dangerous_patterns`: `"rm -rf"`、`"DROP TABLE"`、`"DELETE FROM"`、`"eval("`、`"exec("`、`"__import__"`）· `shield_core/nt_shield_skill_router.rs:31-35`（deny 名单 `rm -rf` / `format` / `drop table` / `curl|bash`） | **强化（强匹配）** — 三处独立的 denylist 均已实现，含破坏性 SQL；消费者：`shield_core/guard` + `context_boundary` + `skill_router` |
| qm | 小而固定的工具面（供给即契约，单源） | `crates/neotrix-neobot/src/nt_contract_registry.rs:339` `register_builtin_tool_contracts()`（15 个内置工具逐字登记）· `crates/neotrix-neobot/src/nt_http_engine.rs:3094` 覆盖门 `tool_schemas_covered_by_contract_registry` | **强化** — 固定工具面 + 单源登记 + 覆盖门已在位；消费者：`nt_http_engine` 供给面 |
| qm | 所有基质坐接口之后；组织专属配置外置 | `crates/nt-core-capability-tree/src/lib.rs`（`spine.rs`「能力脊柱：运行时能力唯一真源（可拔可换 + executability 派生）」· `nt_hub.rs`「统一热插拔编排层（无状态；只定义插件来源 trait）」· `nt_rollback.rs`「版本化回滚栈：热替换保留上一版执行器，可原子换回」· `market.rs`「能力市场清单（纯数据，两侧共读）」） | **强化（强匹配）** — 「唯一真源 + 端口 + 热插拔 + 可回滚」正是其接口化架构；消费者：`nt-core-capability-tree` crate + `neobot` 派发面 |
| qm | scope 化隔离：每人/每房 各自记忆/文件/钥匙链/权限/crons/沙箱 | **未核实/缺口** — `grep -rn -i "principal\|scope_id\|tenant" neotrix-core/src/l1_action neotrix-core/src/l3_embodiment` 仅命中 `nt_shield_stealth_net/pgl_domains.txt`（无关）；`grep -n -i "scope" nt_shield_sandbox/mod.rs` 零命中 ⇒ **l3 沙箱面无 scope 概念**（已用 `rg` 无截断枚举双证） | **新增（design-only，缺口中最大的一项）** — 落地 ≈ 1 个 scope 上下文类型 + 记忆/文件/权限三处按 scope 分区（成本 **大**） |
| qm | 内容筛查 off/observe/enforce，enforce 隔离待放行 | `neotrix-core/src/l3_embodiment/nt_shield/shield_core/guardrails.rs:2`（`// Pre-execution checks, post-execution validation, and output screening.`） | **design-only（部分）** — 有筛查面；**未核实**：是否存在 `observe`/`enforce` 两态与「隔离待放行」队列（`grep -i quarantine` 在 shield_core/*.rs 零命中） |
| qm | 共享姿态与安全姿态正交（isolated / open） | `neotrix-core/src/l3_embodiment/nt_shield/shield_core/context_boundary.rs:86-117`（`TrustLevel::{…, Tool, External, Untrusted}` → `allowed_actions`：Tool=只读+search、External=只读、Untrusted=无操作） | **强化（对照）** — 信任级别 → 动作矩阵已在位，与「isolated/open」正交思路一致；消费者：`shield_core/context_boundary` |
| qm | 一人多身份（principal linking） | 无 | **未核实/缺口** — 未找到 principal 抽象 |

**上游量化主张**：无（README 无 token/召回数字）。

**最小 Rust 侧落地成本**：**中—大**（4 条强命中既有节点；真缺口是 **scope 化隔离**（记忆/文件/权限/沙箱按人+房间分区）—— 这是本批最重的一项，约 **大**）。

---

## §9 源 9 — `Ephemeral-AI-Lab/layerfs`

### 9.1 元数据

| 字段 | 值 |
|---|---|
| 许可 | **MIT**。raw `main/LICENSE` 实读，首行 **`MIT License`**，次行 `Copyright (c) 2026 Ephemeral-AI`。SPDX：`MIT` |
| stars / forks | **1.0k / 45**（`github.com/Ephemeral-AI-Lab/layerfs` HTML 实读；仓根实存 `core/ sdk/js/ dsh/ benchmark/ tools/ .agents/ skills/ .cargo/`） |
| 语言 | **Rust**（实读 `core/Cargo.toml`：`[workspace]` 14 个成员 crate：`layerfs-content` / `layerfs-storage` / `layerfs-persistence` / `layerfs-project` / `layerfs-history` / `layerfs-overlay` / `layerfs-workspace` / `layerfs-store-service` / `layerfs-daemon` / `layerfs-api` / `layerfs-bridge` / `layerfs-sandbox` / `layerfs-fuse` / `layerfs-telemetry`；`rust-version = "1.85"`，`license = "MIT"`。⚠️ `main/Cargo.toml` 404 ⇒ Rust 工程在 `core/` 子目录） |
| 已在册？ | **FOUND-ROW** — `"Ephemeral-AI-Lab/layerfs","user-submitted","798","Rust \| LayerFS gives every agent an isolated, disposable filesystem fork without copying the shared base. Useful states become durable.","absorb-2026-10-18#MIT #analyzed #revisit-2026-10-19"` |
| 既有吸收档？ | **YES — `docs/architecture/absorption/ABSORPTION-BATCH-19-2026-10-18.md`（§1 第 2/4/5 行）+ `ABSORPTION-UI-GENERATIVE-2026-10-19.md` §4** ⇒ **不复吸**，改为**审既有映射** |

### 9.2 具体机制

**M9.1 临时计算**：每次 Bash 调用 mount 一个 Workspace → 跑 → commit → unmount — README「01 · Ephemeral Computing」。

**M9.2 递归分支**：任一 Commit 任意深度 fork — README「04 · Recursive Filesystem」。

**M9.3 append-only 对象：存的永不改，Store 只增 — README「08 · Append-only Objects」。

**M9.4 `.lww` 冲突规则**：点名「哪些文件永不该冲突」，最新编辑胜 — README「09 · Conflict Rules (`.lww`)」。

**M9.5 大文件小编辑**：一次编辑只付编辑的大小，不付文件大小（CDC 分块）— README「10 · Big File, Small Edit」。

**M9.6 即时 bootstrap**：依赖随每次 mount 一起到，不用重装 — README「06 · Instant Bootstrap」。

**M9.7 自动 checkpoint**：agent 每一步都是可回退点 — README「07 · Auto Checkpoints」。

### 9.3 既有映射审查（BATCH-19 映射是否正确）

| 既有档的断言 | 实测 | 判定 |
|---|---|---|
| 「CAS 内容寻址不可变提交史（对象=**SHA-256**）→ `l0_substrate/nt_cas.rs:4,19`」 | **实读 `neotrix-core/src/l0_substrate/nt_cas.rs`**：`:4` 是**文档注释**「每个对象由其内容的 SHA-256 唯一标识（content-addressed）」；`:12` 同样写「SHA-256 的 hex 前 16 字符」；**但实现是 FNV-1a**：`:80-81` `fn compute_hash` / `// 简化：用 FNV-1a 代替 SHA-256（生产应换成 sha2 crate）`，用的是 `0xcbf29ce484222325` / `0x1000000001b3` 常量 | **既有映射的「SHA-256」证据为文档级、实现级不成立 ⇒ 须修正**（不是错在映射方向，是错在证据强度） |
| 「不可变**提交史**」 | `nt_cas.rs` 全文 149 行，API 仅 `put/get/get_entry/dedup_ratio/object_count/total_logical_size/total_physical_size` ⇒ **是 blob 存储，不是 commit 历史**（无 tree、无 commit、无 branch、无 parent） | **既有映射措辞被高估**（其自身第 3 行已写「差异入账：其=文件系统级 COW；我方=worktree+KB 快照」，该 caveat 是**正确**的，应保留） |
| 「零拷贝 fork：分支共享未修改的对象」（`nt_cas.rs:7` 注释） | `:7` 是**不变量声明**，代码里**没有 fork/branch API**（只有 `get()` 返回 `&[u8]` 借用 ⇒ 语义上零拷贝，但无分支抽象） | **部分不成立**（声明 ≠ 实现） |
| 「COW 存储引擎（README 称 16 次确定性编辑增量 0.2250MiB…PROSE-ONLY）」 | 未核实（未读其 benchmark 文档） | 维持 PROSE-ONLY |
| 「插件束零侵入宿主（dsh 子树）」 | 与 layerfs README「Works with: LayerFS × DSH (preview)」一致 | **正确** |

### 9.4 映射表

| Source | Pattern (mechanism) | NeoTrix mapping node | 判定(强化/新增/design-only) + consumer |
|---|---|---|---|
| layerfs | 内容寻址不可变对象 + 去重 | `neotrix-core/src/l0_substrate/nt_cas.rs:37` `put()`（相同内容只存一份，`ref_count` 递增）· `:66` `dedup_ratio()` · `:31` `ContentAddressedStore { objects: HashMap<ContentHash, Vec<u8>>, index: … }` | **强化（须修证据强度）** — CAS 原语在位；但 **`compute_hash` 实为 FNV-1a（`:81` 自陈）**，既有档「对象=SHA-256」的证据（`:4` 文档）**不成立**；消费者：`nt_cas` 目前**仅**被 BATCH-19 台账引用（未核实有生产消费方 ⇒ 按「零读点」风险记） |
| layerfs | 递归分支 / 工作区 fork / rewind | `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_snapshot.rs` · `neotrix-core/src/l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/checkpoint.rs`（不可变单元 + 时间戳 + checksum 帧）· `plugins/scripts/ops/nt_worktree_gate.sh` | **强化（差异入账）** — 我方=worktree + KB 快照，上游=文件系统级 COW；既有档此表述**正确**；消费者：KB 快照面 + worktree 门 |
| layerfs | `.lww` 冲突规则（点名不冲突文件，最新编辑胜） | 无等价物 | **新增（design-only，缺口）** — 我方无「按文件粒度声明冲突策略」的机制（worktree 双闸是整树判定） |
| layerfs | 大文件小编辑（CDC 分块） | 无 | **design-only（路线图，重评条件：引入工作区快照需求）** — 既有档已如此记账，本轮维持 |
| layerfs | 即时 bootstrap（依赖随 mount 到） | `plugins/scripts/ops/nt_worktree_gate.sh`（只管生成物清理，不 provision 依赖） | **新增（design-only，缺口）** — 未核实任何依赖随挂载供给的机制 |
| layerfs | 自动 checkpoint（每步可回退） | `neotrix-core/src/l1_action/nt_act/actions/core/checkpoint_persistence.rs` · `l1_action/nt_act/nt_act_orchestrator/task_state_dag.rs:22` `AttemptToken`（代际令牌） | **强化** — 检查点持久化 + 代际令牌已在位；消费者：`nt_act` 执行面 |
| layerfs | 临时计算（命令结束即消失） | `neotrix-core/src/l1_action/nt_act/nt_act_cleanup/`（`cleaning_engine.rs` / `safe_deleter.rs` / `cache_cleaner.rs`） | **强化（对照）** — 有清理面；**未核实**：是否与「每次调用挂载→提交→卸载」的挂载语义对位 |

**上游量化主张（PROSE-ONLY）**：「10 copies compress into 0.31」；BATCH-19 记的「16 次确定性编辑增量 0.2250MiB / 32MiB 前置 10B 增 0.0256MiB」；「0.1.7 未发布 fs-bench-pro 结果」。

**最小 Rust 侧落地成本**：**小—中**（既有映射方向正确，仅需修正 `nt_cas.rs` 的 SHA-256 证据表述；真缺口 `.lww` 冲突规则 ≈ 1 个策略类型 + 1 处合并判定）。

---

## §10 源 10 — Meta 工程文章《The Thin Orchestrator》（非仓）

### 10.1 元数据

| 字段 | 值 |
|---|---|
| 来源 | `https://engineering.fb.com/2026/10/19/ml-applications/thin-orchestrator-ai-agent-architecture/`（POSTED ON OCTOBER 19, 2026；作者 Plawan Rath / Akhil Jindal / Ashwini Verma） |
| 许可 | 文章正文为 Meta 工程博客；本文只**取架构原则**，无代码许可问题 |
| 已在册？ | 不适用（文章非仓；`docs/architecture/absorption-sources/PAPERS.md` 另有论文册） |
| 性质 | **架构文章** ⇒ 本节按「原则 → NeoTrix 已有/缺口」逐条对账 |

### 10.2 文章主张的机制（原文要点）

- **M10.0 薄编排器**：1,300 行编排器路由 20+ 工作流到 14 个专职 agent，「It performs zero domain work itself.」
  > 「1. **A deterministic orchestrator** that performs zero domain work. It classifies intent, gathers required fields, runs reliability checks, and delegates to the right specialist. It never reasons about code, never generates configurations, and never touches the codebase.」
- **M10.1 固定 7 步协议**：①读子 agent 指令文件 ②查重（防重复） ③向用户收集必填字段 ④自动推断可推断项 ⑤**可靠性闸门**（活动告警/必需复核人） ⑥**委派**（唯一 LLM 步） ⑦处理结果与报错、确认成功
  > 「Steps 1–5 and 7 are deterministic. Only step 6 involves large language model (LLM) reasoning, and it happens inside an isolated subagent with only its domain knowledge loaded.」
- **M10.2 工作流模板**（确定性状态机，收窄 LLM 决策空间），复用同一批 agent 不同序列
  > 「Column Onboarding: Schema → Validation → Population → Testing」
  > 「When we needed to support pipeline migration … we didn't build new agents. We wrote a new workflow template … Zero new agent code.」
- **M10.3 子 agent 结构统一**：knowledge sources / pre-gathering checklist / step-by-step workflow / discovery patterns / troubleshooting
- **M10.4 知识运行时加载**（25+ 知识文件按工作流域组织；更新即时生效，无需改编排器）
  > 「Knowledge files are loaded on demand at subagent execution time, not embedded in the orchestrator.」
- **M10.5 确定性/概率性边界显式化**
  > 「Don't use an LLM for it [routing].」
  > 「Context isolation prevents cross-contamination.」
  > 「Failures are contained. If a subagent fails, the orchestrator retries or escalates. The failure doesn't corrupt the orchestrator's state or other subagents' contexts.」
- **M10.6 扩展性**：换更好的模型 ⇒ 14 个 agent 同时变好；加新用例 ⇒ 加模板不加 agent

### 10.3 逐原则对账表

| Source | Pattern (mechanism) | NeoTrix mapping node | 判定(强化/新增/design-only) + consumer |
|---|---|---|---|
| FB Thin Orchestrator | **路由与推理分离**：编排器零领域推理（只分类/收集/校验/委派） | `neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/routing/`（`capability_router.rs` / `inference_router.rs` / `market_router.rs` / `search_router.rs` / `selection.rs` / `free_providers.rs`）· `l1_action/nt_act/semantic_routing/router.rs:9` `PatternRouter` | **强化（部分）** — 路由已是独立关注点（多个 router + 选择面）。**缺口**：`nt_io_provider/gateway/necessity.rs:11-18` 自陈「**enforce 仍未实现**… 任何拦截/跳过都须先靠影子数据测得预筛假阳性率」⇒ 「只把需要 LLM 的问题丢给 LLM」的边界目前是 **shadow-only** |
| FB Thin Orchestrator | **固定 7 步协议**（只有第 6 步是 LLM） | `neotrix-core/src/l1_action/nt_act/agent_loop/mod.rs:1-27`（Manager → Executor → Auditor 三角色图；`PlannerExecutor` / `OperatorExecutor` / `CheckerExecutor` 三执行体）· `agent_loop/manager.rs:29` `TaskStatus` | **强化（对照）** — 有「管理者 / 执行者 / 独立审计者」角色分离，且 `checker_executor.rs` 为**只读**校验体（≈ 可靠性闸）；**缺口**：无一处把 7 步编成一个**显式常量协议**（步骤散在 4 个 executor 中） |
| FB Thin Orchestrator | **工作流模板（确定性状态机）而非新 agent** | `neotrix-core/src/l1_action/nt_act/actions/core/nt_act_workflow.rs:17`（`WorkflowEngine { workflows, running, task_executors, stats }`）+ `:26`（`Workflow { tasks: Vec<TaskDefinition>, edges: Vec<TaskEdge>, config: WorkflowConfig { max_parallel, timeout, retry_policy, error_handling } }`）· `nt_act_orchestrator/task_state_dag.rs:4`（严格状态机 `pending → claimed → in_progress → completed`，终态不可变） | **强化（强匹配）** — 模板化工作流 + 严格状态迁移已在位，且「加新用例只加模板」天然成立（`Workflow` 是数据不是代码）；消费者：`nt_act` 编排面 |
| FB Thin Orchestrator | **子 agent 结构统一**（knowledge sources / 预收集清单 / 步骤 / 发现模式 / 排错） | `plugins/skills/SKILL-SPEC.md:9-15`（强制契约：`SKILL-SPEC.md` + `references/` + `scripts/` + `tests/`；正文要求 Identity / Purpose / Input Contract / Output Contract / Execution Steps / Dependencies）· 71 个 `SKILL.md` 统一 frontmatter（`name/description/version/author/license/triggers`） | **强化（部分，有量化缺口）** — 契约文本在位。**但实测**：`find plugins/skills -name SKILL.md` 共 **71** 个，其中带 `references/` 的仅 **4** 个、带 `tests/` 的仅 **5** 个 ⇒ **契约的执行率极低** ⇒ 「结构统一的专家」尚未真正统一（**这是本条最实的缺口**） |
| FB Thin Orchestrator | **知识运行时加载**（更新即时生效，无需改编排器） | `plugins/skills/SKILL-SPEC.md:64`（「**references/ loaded on-demand** — not preloaded into context」）· `neotrix-core/src/l1_action/nt_act/deferred_loader.rs:1-3`（`DeferredLoader — Lazy Resource Loading … with prefetch and eviction support`）+ `:46`（`DeferredLoader { resources, loaded_keys, capacity, current_size }`） | **强化（强匹配）** — skill 侧车按需加载 + 资源级惰性加载（容量/驱逐）双实现；消费者：`plugins/skills/` 全族 + `nt_act/deferred_loader` |
| FB Thin Orchestrator | **确定性/概率性边界显式化** | `neotrix-core/src/l1_action/nt_act/nt_act_autonomy/oracle_gate.rs:4`（`OracleReason { CriticalCapabilityGap, UnknownTask, RepeatedFailure, ArchitectureDecision }` + `OracleGate { max_critical_gaps_before_oracle, max_attempts_before_oracle, oracle_call_count }`）· `shield_core/tool_inspection_stack.rs:10`（`Allow/Deny/RequireApproval`）· `shield_core/policy.rs:6` | **强化** — 边界在代码里是**类型**而非注释（`OracleGate` 判「要不要问人」，`InspectionResult` 判「要不要人批」）；**缺口**：同 `necessity.rs` 的 enforce 未落地 |
| FB Thin Orchestrator | **上下文隔离防串味**（A 源的 agent 看不到 B 源的规则） | `neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/nt_context_shrink.rs:1-13`（只压 `Role::Tool` 大输出；system/assistant/user 一律不动；原文按内容哈希入有界 TTL 存储，`retrieve` 可取回；`MIN_SAVING_PCT = 30` 不足则原样返回）· `shield_core/context_boundary.rs:86-117`（`TrustLevel → allowed_actions`） | **强化（部分）** — **出口**侧隔离（按信任级别限制动作 + 压缩时不动非 tool 角色）已在位。**缺口**：未核实存在「每个子 agent 独立上下文存储、彼此不可见」的机制（我方隔离面是 **workspace/worktree 级**，非上下文级） |
| FB Thin Orchestrator | **失败被隔离**：子 agent 失败 ⇒ 编排器重试或升级，不污染编排器状态 | `neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/resilience/nt_circuit_breaker.rs`（229 行）· `resilience/nt_retry_backoff.rs` · `resilience/nt_detection.rs` · `resilience/nt_policy.rs` · `l1_action/nt_act/agent_loop/manager.rs:29`（`TaskStatus::Escalated`） | **强化（强匹配）** — 断路器 + 退避重试 + 检测 + 策略 + `Escalated` 升级态全套在位；**未核实**：断路器状态是否按子 agent 隔离（未读到 per-agent 键） |
| FB Thin Orchestrator | **换模型 ⇒ 全部子 agent 同时变好**（模型是注册表项，不是嵌进代码） | `neotrix-core/src/l1_action/nt_io/nt_io_provider/catalog/model_pool.rs:29`（`UnifiedModelEntry { id, display_name, category: ProviderCategory, … }`；统一池聚合本地 GGUF + 云端免费 API + 运行中端点）· `catalog/provider_catalog.rs` · `pool/nt_provider_pool.rs` | **强化（对照）** — 模型是**注册表项**，skill 不含模型 ⇒ 换模型不改编排器这一性质天然成立；**未核实**：是否有「一改模型 ⇒ 14 个专家同时生效」的回归测试 |
| FB Thin Orchestrator | **加新用例只加模板，不加 agent** | `neotrix-core/src/l1_action/nt_act/actions/core/nt_act_workflow.rs:26`（`Workflow` 是纯数据：`tasks` + `edges` + `config`）· `crates/nt-core-capability-tree/src/lib.rs`（`market.rs`「能力市场清单（纯数据，两侧共读）」· `nt_hub.rs`「统一热插拔编排层（无状态；只定义插件来源 trait）」） | **强化** — 模板即数据 + 热插拔端口 + 可回滚栈（`nt_rollback.rs`「热替换保留上一版执行器，可原子换回」）已在位；消费者：`nt_act` 编排面 + `nt-core-capability-tree` |

**文章量化主张（PROSE-ONLY，全部为 Meta 自报，本轮未独立复现）**：单 agent 方案「success 70-80%（逐任务手写 system prompt）/ 无手写时降到 10-20%」；「配置一列 3-4 天手写 → 早期配置驱动系统约 1 天 → 薄编排器 < 1 小时」；「约三分之二的系统改动无需人工大改」；引用的预印本「多 agent 编排在 80 任务批次下 65.3% 准确率 vs 单 agent 16.6%，token 用量最多降 65 倍」；「1,300 行编排器 / 20+ 工作流 / 14 个子 agent / 25+ 知识文件」。

**最小 Rust 侧落地成本**：**中**（9 条原则中 7 条已实现；两处实缺口：(a) `SKILL-SPEC` 契约执行率（71 个 skill 中仅 4 有 `references/`、5 有 `tests/`）⇒ 需要一轮补齐 + 一个「契约齐备度」门（成本 **中**）；(b) `necessity.rs` enforce 落地（成本 **中—大**，但既有档已明确前置条件：须先测得预筛假阳性率）。）

---

## §11 汇总表

| # | Source | 许可（SPDX / 首行） | stars / forks | 语言 | 已在册？ | 机制条数 | 判定分布 | Rust 侧落地成本 |
|---|---|---|---|---|---|---|---|---|
| 1 | `CopilotKit/OpenDots` | `MIT` / `The MIT License` | 5.7k / 820 | TypeScript | FOUND-ROW | 6 | 强化 6 | 小 |
| 2 | `CopilotKit/openmuse` | `MIT` / `MIT License` | 5.4k / 756 | TypeScript | FOUND-ROW（owner 段大小写与实际仓名不符） | 6 | 强化 6（2 条带未核实小语义） | 小 |
| 3 | `Graphify-Labs/graphify` | `Apache-2.0` / `Apache License` | 130.4k / 12.5k | Python | FOUND-ROW | 7 | 强化 5（含 1 需修既有档）· 新增 1 · design-only 1 | 小—中 |
| 4 | `thesysdev/openui` | `MIT` / `The MIT License (MIT)` | 12.7k / 857 | TypeScript | FOUND-ROW | 6 | 强化 4（全部确认）· design-only 2 | 小 |
| 5 | `trailhq/Trail-Code` | `MIT` / `MIT License` | 10.5k / 931 | TypeScript | **NOT-IN-CENSUS** | 7 | 强化 5 · 新增 1 · design-only 1 | 中 |
| 6 | `jiwoochris/artex-global` | **`AGPL-3.0`** / `GNU AFFERO GENERAL PUBLIC LICENSE` | 1.9k / 2.1k | Go | FOUND-ROW | 7 | 强化 5 · design-only 2 | 小—中 |
| 7 | `rlaope/oh-my-hermes` | `MIT` / `MIT License` | 3.5k / 263 | Python | FOUND-ROW | 8 | 强化 7 · 新增 1 | 小—中 |
| 8 | `yc-software/qm` | `MIT` / `MIT License` | 15.5k / 1.9k | TypeScript | **NOT-IN-CENSUS** | 8 | 强化 5 · design-only 2 · 缺口 1（最大） | 中—大 |
| 9 | `Ephemeral-AI-Lab/layerfs` | `MIT` / `MIT License` | 1.0k / 45 | Rust | FOUND-ROW | 7 | 强化 4 · design-only 2 · 缺口 1 | 小—中 |
| 10 | Meta《The Thin Orchestrator》文章 | 文章（非仓） | — | — | 不适用 | 9 原则 | 强化 7（2 条带实缺口） | 中 |

### §11.1 跨源共性（可合并成一次落地）

| 共性机制 | 上游出处 | NeoTrix 现状 | 最小动作 |
|---|---|---|---|
| **预声明命令 denylist** | qm「applies in every posture, Dangerous included」· artex「guard / intercept」 | 已有 3 处（`shield_core/guard.rs:255`、`context_boundary.rs:118`、`nt_shield_skill_router.rs:31`） | **零动作**（记入账，防重造） |
| **HITL 审批三态** | OpenDots 审批卡 · openmuse 存档复核 · artex guard · qm strict 姿态 | 已有 `human_approval.rs` + `tool_inspection_stack.rs` + `policy.rs` 三态 | **零动作** |
| **事件驱动领取闭环** | artex 图变更唤醒 · openmuse SQL 租约 | 已有 `event_driven_claim.rs`（零轮询）+ `task_state_dag.rs`（AttemptToken） | **零动作** |
| **知识按需加载** | FB 文章 · graphify `references/` sidecar | 已有 `SKILL-SPEC.md:64` + `deferred_loader.rs` | **零动作**（但契约执行率需补，见下） |
| **模型/能力注册表化** | FB 文章「换模型即全量变好」· qm「基质坐接口之后」· oh-my-hermes 类别链 | 已有 `model_pool.rs` + `nt-core-capability-tree`（spine/hub/rollback/market） | **零动作** |
| **作用域化隔离（人/房间）** | qm | **无** ⇒ 本批最大缺口 | 新增，成本**大** |
| **技能契约执行率** | FB 文章「结构统一」 | 71 skill 中仅 4 有 `references/`、5 有 `tests/` | 新增一个「契约齐备度」门 + 一轮补齐，成本**中** |
| **三值来源标签** | graphify `EXTRACTED/INFERRED` | 只有数值置信（1.0/0.8/0.5）+ 跨层 `EXTRACTED` | 新增枚举 + 改造 `analyze_impact`，成本**小** |
| **「未知价」表达** | oh-my-hermes「unpriced ⇒ `unknown`, never `$0`」 | `cost_attribution.rs` 中 `unknown` **零命中** | 新增，成本**小** |
| **分支 × 记忆冲突门** | Trail-Code `trail check` | 无 | 新增 1 门，成本**小—中** |

### §11.2 台账待办（供父会话决策，本子代理不写 csv）

1. `repos.csv` 追加两行（`NOT-IN-CENSUS` 的新源）：
   - `"trailhq/Trail-Code","user-submitted","10500","TypeScript \| The self-learning context layer for coding agents.","absorb-2026-10-21#MIT #analyzed"`
   - `"yc-software/qm","user-submitted","15500","TypeScript \| A multiplayer agent harness for work. In Slack and on the web.","absorb-2026-10-21#MIT #analyzed"`
2. `repos.csv` 补空字段：`"Graphify-Labs/graphify"`（stars/language 空）、`"jiwoochris/artex-global"`（stars/language 空）。
3. `CopilotKit/OpenMuse` 大小写：台账 owner 段应为 `CopilotKit/openmuse`（实际仓库名小写）。
4. **既有档证据修正（重要）**：`docs/architecture/absorption/ABSORPTION-BATCH-19-2026-10-18.md` 第 15 行把 `nt_cas.rs:4,19` 当作「对象=SHA-256」的证据；实读 `nt_cas.rs:81` 为 `// 简化：用 FNV-1a 代替 SHA-256（生产应换成 sha2 crate）` ⇒ 该证据应降级为「文档级声明」，实现级为 FNV-1a。建议在该档加勘误行（**本子代理未改动任何文件**）。
5. `docs/architecture/absorption/ABSORPTION-GRAPHIFY.md` §2.1「EXTRACTED/INFERRED/AMBIGUOUS」为**适配计划**；实读 `l5_cognition/nt_core_arch_fitness.rs:573` 显示只有 EXTRACTED 且覆盖面是跨层引用 ⇒ 该档应加勘误行。

### §11.3 本节自证伪与未核实清单

- **自证伪 1**：「NeoTrix 已有 CAS 内容寻址 ⇒ layerfs 已吸收」——实读 `nt_cas.rs` 全文（149 行）后改判：它是 blob 存储，**无 commit 历史、无分支、无 tree**；且哈希是 FNV-1a。⇒ 既有映射方向对、证据强度错。
- **自证伪 2**：「graphify 的 EXTRACTED/INFERRED/AMBIGUOUS 已落地」——实读 `nt_core_arch_fitness.rs:573` 后改判：只有 EXTRACTED（按定义），INFERRED/AMBIGUOUS 未实现。
- **自证伪 3**：「NeoTrix 无 destructive SQL 防护」——先 grep 后发现 `context_boundary.rs:121` 与 `nt_shield_skill_router.rs:32` 均含 `DROP TABLE` ⇒ 改判为「已有」。
- **未核实（不得写成「无」）**：scope/principal/tenant 抽象（已用 `rg` 无截断枚举双证 ⇒ 沙箱面确无 scope 概念，但全局是否另有实现未穷举）；`necessity.rs` enforce 分支；per-agent 熔断器隔离键；qm 的 quarantine 队列；Trail-Code 的 `touches` 反向索引；OpenMuse 的容器断网；artex 的 anchor 双向索引；OpenDots 的一等遥测开关；oh-my-hermes 的三档注意力标签与 `unknown` 价态。

---

## §12 取证 URL 清单（可重放）

| 源 | 取证 URL（全部 HTTP GET，零克隆） |
|---|---|
| OpenDots | `raw.githubusercontent.com/CopilotKit/OpenDots/main/{LICENSE,README.md,package.json}` · `github.com/CopilotKit/OpenDots` |
| openmuse | `raw.githubusercontent.com/CopilotKit/openmuse/main/{LICENSE,README.md,package.json}` · `github.com/CopilotKit/openmuse` |
| graphify | `raw.githubusercontent.com/Graphify-Labs/graphify/master/{LICENSE,README.md,pyproject.toml}`（`main/*` 404）· `github.com/Graphify-Labs/graphify` |
| openui | `raw.githubusercontent.com/thesysdev/openui/main/{LICENSE,README.md,package.json}` · `github.com/thesysdev/openui` |
| Trail-Code | `raw.githubusercontent.com/trailhq/Trail-Code/main/{LICENSE,README.md,package.json}` · `github.com/trailhq/Trail-Code` |
| artex-global | `raw.githubusercontent.com/jiwoochris/artex-global/main/{LICENSE,README.md,go.mod}` · `github.com/jiwoochris/artex-global` |
| oh-my-hermes | `raw.githubusercontent.com/rlaope/oh-my-hermes/main/{LICENSE,README.md,pyproject.toml}` · `github.com/rlaope/oh-my-hermes` |
| qm | `raw.githubusercontent.com/yc-software/qm/main/{LICENSE,README.md,package.json}` · `github.com/yc-software/qm` |
| layerfs | `raw.githubusercontent.com/Ephemeral-AI-Lab/layerfs/main/{LICENSE,README.md}` + `.../main/core/Cargo.toml`（根 `Cargo.toml` 404）· `github.com/Ephemeral-AI-Lab/layerfs` |
| 文章 | `engineering.fb.com/2026/10/19/ml-applications/thin-orchestrator-ai-agent-architecture/` |
| NeoTrix 侧 | `neotrix-core/src/{l0_substrate/nt_cas.rs, l1_action/nt_io/nt_io_provider/**, l1_action/nt_act/**, l2_perception/nt_core_code_search.rs, l2_perception/nt_world/temporal_kg/**, l3_embodiment/nt_shield/**, l4_emotion/nt_memory/**, l5_cognition/nt_core_arch_fitness.rs, l6_meta/nt_core_scheduler/**}` · `crates/{nt-core-capability-tree/src/lib.rs, neotrix-neobot/src/{nt_contract_registry.rs,nt_http_engine.rs}}` · `plugins/skills/{SKILL-SPEC.md, **/SKILL.md}` · `plugins/scripts/ops/{nt_find.py,nt_worktree_gate.sh,check_derived_freshness.py}` · `docs/architecture/absorption/{ABSORPTION-GRAPHIFY.md, ABSORPTION-OPENUI-2026-10-16.md, ABSORPTION-BATCH-19-2026-10-18.md}` · `docs/architecture/absorption-sources/repos.csv` |

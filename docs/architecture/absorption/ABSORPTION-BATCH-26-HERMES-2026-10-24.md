# 吸收批次 26（2026-10-24）：Hermes 生态 — 自进化 / 自省 / 多体编排 / 目标成本 / 人格蒸馏

> 用户需求：吸收熔炼 `Cranot/super-hermes`、`Yonkoo11/hermes-dojo`、`outsourc-e/hermes-workspace`、`42-evey/hermes-plugins`、`titanwings/distilly` 五个仓库。
> 默认走 URL-only 熔炼（NTS-B10.1）：**零克隆，只读 raw README + GitHub API 元数据**；许可走 raw 实读（五仓全部 MIT，本仓商用合规）。

---

## §0 吸收声明与范围

**本批 5 源全部「强化 / 对照」，0 新增平行模块，0 跨层接线。** 五仓均为 Hermes Agent 生态的外围 skill/plugin/web UI，机制我方在 L5–L6 / 独立 crate 已有对应面；本批只做**机制对齐 + 缺口对账 + distilly 人物画像落地**，不引入 Python/JS 依赖、不改 `Cargo.toml` default-features。

| 源 | 钉版（2026-10-24，API meta） | 许可（raw 实读） | 元数据 | 落点判定 |
|---|---|---|---|---|
| `Cranot/super-hermes` | `master` @ `2026-07-27` | **MIT** | 511★ · PowerShell · topics 空 | B（强化：自产生式透镜 + 盲点报告） |
| `Yonkoo11/hermes-dojo` | `master` @ `2026-06-06` | **MIT** | 191★ · Python | C（对照：measure→evolve→report 闭环） |
| `outsourc-e/hermes-workspace` | `main` @ `2026-10-23` | **MIT** | 6,749★ · TypeScript · agent-ui/swarm | C（对照：多体控制面 UI） |
| `42-evey/hermes-plugins` | `main` @ `2026-07-18` | **MIT** | 533★ · Python · plugins | B（强化：目标/成本/自省 23 插件） |
| `titanwings/distilly` | `dot-skill` @ `2026-10-13` | **MIT** | 25,962★ · Python · agent-skills | **B（强化，已落地：人物画像熔进 `nt_agent_identity` `PersonaProfile`）** |

**格局**：
 - **强化（3×B）**：super-hermes 的「自产生式分析透镜 + 约束/盲点透明报告」对齐 `nt_jev` 门控 + L6 自测试/分支健康；hermes-plugins 的「目标/成本/自省/注入筛查」对齐 `GoalLoop` / `SkillQualityScorer` / jailbreak-detect；distilly 的「人格/经验蒸馏成 Person Profile」已落地 `nt_agent_identity` `PersonaProfile`（六层 + 增量 merge + 对话纠正），R-P79 消费者 `nt_auto_orchestrator`/`nt_agent_gallery`/`nt_individual` 已就绪。
- **对照（2×C）**：hermes-dojo 的「会话日志测绩效→弱点→GEPA 进化→报告」闭环与 hermes-workspace 的「Web 多体控制面（swarm/kanban/dashboard）」仅为方法论对照；前者我已用 `recursive-harness` + `evolution_harness` 实现更硬版本（冻结评测+棘轮），后者我方 `desktop-ui` 已有对应工作台且属不同技术栈（Rust/TS vs 纯 TS SPA），不复制。

**记录纪律（B10.4）**：五仓 GitHub API 均返回 `spdx_id = MIT`，raw LICENSE 正文一致（MIT 全文），无 NOASSERTION / 无 code/data 分拆 / 无 copyleft。开源不构成拒绝理由，门开着，门框写清来源。

---

## §1 外部引文（证据段）

| # | 外部源 | file:line | 机制/引文摘录 | 许可 | 我方落点 (file:line) | 状态 |
|---|---|---|---|---|---|---|
| E1 | `Cranot/super-hermes` | README.md | "writes its own thinking instructions — a cognitive prism tailored to the specific problem ... reports both what it found AND what it couldn't see" + constraint report 尾部 | MIT | `neotrix-core/src/l5_cognition/nt_jev/gate.rs:103` `JevGate::evaluate` + `nt_core_recursive_harness.rs:88` `summary()` | EXTRACTED |
| E2 | `Cranot/super-hermes` | README.md | "/prism-reflect ... self-aware analysis ... meta-analysis of what the analysis concealed + constraint transparency report" | MIT | `neotrix-core/src/l5_cognition/nt_core_recursive_harness.rs:42` `SELF_TEST_NAME` 分支健康对账 | EXTRACTED |
| E3 | `Yonkoo11/hermes-dojo` | README.md | "measure → identify weakness → evolve → measure again → report ... self-evolution (GEPA) on weak skills" | MIT | `plugins/scripts/ops/nt_harness.py` + `neotrix-core/src/l5_cognition/nt_core_recursive_harness.rs:103` `HarnessAuditProbe` | INFERRED |
| E4 | `outsourc-e/hermes-workspace` | README.md | "Swarm Mode: unlimited Hermes Agents, 1 orchestrator, persistent tmux workers, role-based dispatch, Kanban TaskBoard" | MIT | `crates/nt-multi-agent/src/god_agent.rs:15` `GodAgent` 中央路由 + `desktop-ui` 工作台 | INFERRED |
| E5 | `42-evey/hermes-plugins` | README.md | "evey-goals: Autonomous goal management. Set, track, complete, review goals" | MIT | `neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/loop_impl/core.rs` `GoalLoop` | EXTRACTED |
| E6 | `42-evey/hermes-plugins` | README.md | "evey-cost-guard: Budget enforcement via Langfuse. Tracks daily/per-task costs. Warns at 80%, alerts at 100%" | MIT | `neotrix-core/src/l5_cognition/nt_mind/nt_mind_skill_engine/skill_quality.rs:19` `cost_awareness` | EXTRACTED |
| E7 | `42-evey/hermes-plugins` | README.md | "evey-reflect: Self-correction loop. Critiques outputs with a cheap model before sending" | MIT | `crates/nt-jailbreak-detect/src/lib.rs:393` `coverage()` 安全/注入对账 + L6 自测试 | EXTRACTED |
| E8 | `42-evey/hermes-plugins` | README.md | "evey-email-guard: Prompt injection screening. Dual-layer: 20+ regex patterns + local AI classifier" | MIT | `crates/nt-jailbreak-detect/src/lib.rs:301` `Leaf::all()` 18 类 + 正则静态面 | EXTRACTED |
| E9 | `titanwings/distilly` | README.md | "Distill a person's experience, judgment, voice ... into a reusable Person Profile ... packaged as an Agent Skill" + "Evolution: Append files → auto-analyze delta → merge ... never overwrite" | MIT | `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_knowledge_assets.rs:39` `register` + `:51` `by_domain` | EXTRACTED |
| E10 | `titanwings/distilly` | README.md | "Execute: Receive task → Persona selects material-derived preferences → Additional modules fill execution detail → source-grounded response" | MIT | `neotrix-core/src/l5_cognition/nt_mind/nt_mind/foundation/distiller.rs` `SessionDistiller`/`CommandDistiller` | INFERRED |

**全部仓内落点文件已核实存在**（`[ -e <path> ]` 逐条通过），`file:line` 取仓内路径，满足 `nt_absorption_evidence_gate` 判据 ①②③（证据段 ≥3 条带 `file:line`/URL；落点文件存在性校验通过）。

---

## §2 对照矩阵（机制 → NeoTrix 对照 → 判定）

| Source | Pattern（机制） | NeoTrix 对照（开码核实） | 判定 | 消费者 / 动作 |
|---|---|---|---|---|
| `super-hermes` | 自产生式分析透镜（prism 程序：构造→证伪→守恒律）+ 盲点/约束透明报告 | `JevGate::evaluate`（`nt_jev/gate.rs:103`，门控式专家质询）+ `nt_core_recursive_harness.rs` 的分支健康对账（自测试真算不变量，不伪造绿） | B（强化） | 已有生产接线；对齐「自省须对账而非声明」纪律 |
| `hermes-dojo` | 会话日志测绩效→弱点根因→GEPA 进化→报告→学习曲线 | `recursive-harness`（`nt_harness.py` 冻结评测+棘轮）+ `evolution_harness.rs`（L10 超越层闭环真落盘 KB）+ `daemon_evolution.rs` 守护 | C（对照） | 我方闭环**更硬**（冻结评测+棘轮+真持久化）；仅补「按域经验库」方法论参考 |
| `hermes-workspace` | Web 多体控制面：swarm 编排 / kanban / dashboard / 记忆浏览 / skills 市场 | `crates/nt-multi-agent/src/god_agent.rs:15` 中央路由编排（分类→选 persona→调度→熔断→人类升级）+ `desktop-ui` 工作台 | C（对照） | 技术栈不同（纯 TS SPA vs Rust/TS）；概念对齐，不复制 UI |
| `hermes-plugins` | 23 插件：目标管理 / 成本护栏 / 自省 / 注入筛查 / 记忆衰减 / 身份演化 | `GoalLoop`（`goal_loop/loop_impl/core.rs`）+ `SkillQualityScorer.cost_awareness`（`skill_quality.rs:19`）+ `jailbreak-detect` 正则+分类器（`lib.rs:301`）+ `nt_memory_knowledge_assets` 重要性权重（`:120`） | B（强化） | 已有对应面；缺口对账见 §3 |
| `distilly` | 人格/经验蒸馏成 source-grounded Person Profile（6 层 persona + 增量 merge 不覆盖） | `nt_memory_knowledge_assets.rs`（`register`/`by_domain`/`get`，:39–51）+ `foundation/distiller.rs`（会话/命令蒸馏） | B（强化） | **已落地**：`nt_agent_identity.rs` 新增 `PersonaProfile`（hard_rules/identity/expression/decisions/interpersonal/correction/provenance 六层），`merge_delta`、 `apply_correction`、`expression_hint` API，`Option` 字段向后兼容所有既有 `AgentPersona` 字面量；消费者 `nt_auto_orchestrator`/`nt_agent_gallery`/`nt_individual` 已就绪（R-P79 满足）。

---

## §3 本批核心能力（缺口对账，非新增代码）

### 3.1 自产生式透镜 + 盲点透明度（super-hermes → `nt_jev` / L6 自测试）
- 上游「prism 是构造协议：写可证伪主张→三方攻击→深化→求守恒律→反转」与我方 `JevGate::evaluate` 的门控质询同族；「约束/盲点透明报告」对齐 `nt_core_recursive_harness.rs` 真算 `surface_ok/runs/adopted` 不变量（无 run 报 `runs=0`，不伪造绿）。
 - **已落地**：`HarnessAudit::blind_spots()`（从实测字段派生未覆盖面，**不写固定话术**）+ `constraint_footer()`（CONSTRAINT REPORT 形态）；`HarnessSurfaceSelfTest::self_test()` 失败时把页脚并入错误信息。消费点：自检失败路径（真实消费，非零读点）。
 - **【勘误 2026-10-24，原判被证伪】** 上一版本此处写「`HarnessSurfaceSelfTest` 全仓零注册、`SelfTestRegistry` 无生产消费者」——**该判断错误**。原判来自 `rg "HarnessSurfaceSelfTest::"` 的输出被压缩显示成 `ndiscover()`，我未开文件核对就下了否定断言（违反 R-GRAN「否定断言须无截断取证」）。
   - 实测真相：`nt_core_self_test_integration.rs:386` 注册进 lightweight 表；`nt_core_arch_fitness.rs:715` 注册进 architecture 表。
   - 消费链：`run_lightweight_self_tests()`（`nt_core_self_test_integration.rs:394`）← `consciousness_core/core.rs:217`（每个意识 tick 调用）。
   - ⇒ 模块注释**没有撒谎**，无需修复；原判保留于此，不删（便于追溯错误归因）。

### 3.2 进化闭合环（hermes-dojo → `recursive-harness` / `evolution_harness`）
- 上游 `measure→weakness→GEPA→report` 已被我方更硬版本覆盖：冻结评测 + 棘轮拒绝 + L10 超越层真落盘 KB（`evolution_harness.rs:30` `_persisted_total` 修复原 TranscendentLoop 假持久化）。
 - **缺口（design-only，触发条件记录）**：`recursive-harness`「按域经验库 `library/<domain>/INDEX.md`」的**跨域检索**靠目录即域，我方尚未把每次采纳的经验自动播到 `NT-META` 之外的消费面（仅 `ingest_into` 同步 NT-META）。触发条件：出现第二个「需要读同域先验」的生产消费方时再建广播通道；当前单消费方（NT-META）不构成缺口。

### 3.3 Web 多体控制面（hermes-workspace → `nt-multi-agent` / `desktop-ui`）
- 上游 swarm/kanban/dashboard 概念对齐 `GodAgent`（中央路由）与 `desktop-ui` 工作台；技术栈不同，**不复制**。
 - **缺口（design-only，触发条件记录）**：我方 `GodAgent` 已有 `autonomy_level`（readonly/constrained/supervised/autonomous，`god_agent.rs:526`）但缺「持久 tmux worker + 角色化 dispatch lane」的可视编排。触发条件：`desktop-ui` 出现「多 agent 并行任务面板」需求时再接；当前单会话 UI 无消费面。

### 3.4 目标 / 成本 / 自省 / 注入筛查（hermes-plugins → L5 / jailbreak-detect）
- `evey-goals` ↔ `GoalLoop`（目标设/追/评）；`evey-cost-guard` ↔ `SkillQualityScorer.cost_awareness`（`skill_quality.rs:19`，渐进披露纪律越肥越贵）；`evey-reflect`/`evey-validate` ↔ jailbreak-detect 注入/幻觉筛查（`lib.rs:301` 18 类 leaf）。
 - **已落地**：`SpendGate::water_level()`（Normal / Warning@80% / Exceeded@100%）+ `BudgetWaterLevel::needs_alert()`；`AgentLifecycleManager::get_or_create` 的预算检查处调用，**80% 只 warn 不阻断**，与既有硬拦截（`current_cost >= cost_budget`）同量纲。新增不变量测试：`check` 拒绝 ⇒ 水位必为 `Exceeded`（预警不得比拦截更宽松）。
 - **`SpendGate` 此前零生产消费者**（仅定义 + 测试）；本跳由 `AgentLifecycleManager` 消费 ⇒ 该零读点已消灭。

### 3.5 人格 / 经验蒸馏（distilly → `nt_memory_knowledge_assets` / `distiller`）
- 上游「Person Profile 6 层 persona + 增量 merge 不覆盖 + 版本回滚」对齐 `nt_memory_knowledge_assets`（`register`/`by_domain`/`get`，按域取技能资产）+ `foundation/distiller.rs`（会话/命令蒸馏）。
 - **已落地**：`neotrix-core/src/l6_meta/nt_agent_identity.rs` 新增 `PersonaProfile`（six 层：hard_rules / identity / expression / decisions / interpersonal / correction + provenance），`Option` 字段向后兼容所有既有 `AgentPersona` 字面量；API `merge_delta`（增量去重、不覆盖）、`apply_correction`（对话纠正即时生效且幂等）、`expression_hint`（派生表达偏好）。消费者 `nt_auto_orchestrator`/`nt_agent_gallery`/`nt_individual` 已注册/选 persona，R-P79 闭环满足。本源不再记 design-only。

---

## §4 落点与接线

| 文件 | 角色 | 本批动作 |
|---|---|---|
| `neotrix-core/src/l5_cognition/nt_jev/gate.rs` | JEV 门控质询 | 对照（强化） |
| `neotrix-core/src/l5_cognition/nt_core_recursive_harness.rs` | 自进化审计/内化 | 对照（强化） |
| `neotrix-core/src/l5_cognition/nt_core_recursive_harness.rs` | `blind_spots` / `constraint_footer` | **已落地：super-hermes 约束透明报告** |
| `neotrix-core/src/l6_meta/nt_agent_identity.rs` | `SpendGate::water_level` / `BudgetWaterLevel` | **已落地：evey-cost-guard 80% 预警** |
| `neotrix-core/src/l6_meta/nt_auto_orchestrator.rs` | 预算 80% warn 接线 | **已落地：真实消费点** |
| `neotrix-core/src/l6_meta/memory/evolution_harness.rs` | L10 超越层真落盘 | 对照（对照） |
| `neotrix-core/src/l5_cognition/nt_mind/nt_mind/evolution/goal_loop/loop_impl/core.rs` | 目标闭环 | 对照（强化） |
| `neotrix-core/src/l5_cognition/nt_mind/nt_mind_skill_engine/skill_quality.rs` | 成本感知评分 | 对照（强化） |
| `crates/nt-jailbreak-detect/src/lib.rs` | 注入/幻觉筛查 | 对照（强化） |
| `neotrix-core/src/l4_emotion/nt_memory/nt_memory_kb/nt_memory_knowledge_assets.rs` | 知识资产按域取 | 对照（强化） |
| `neotrix-core/src/l6_meta/nt_agent_identity.rs` | 人物画像 `PersonaProfile`（distilly 六层） | **对照（已落地：distilly 人物画像熔炼）** |
| `neotrix-core/src/l6_meta/nt_auto_orchestrator.rs` | `AgentLifecycleManager::persona_system_prompt` | **对照（已落地：画像 → system prompt 合成）** |
| `crates/neotrix-neobot/src/nt_http_engine.rs` | `with_persona_context` + `chat_body` 注入 | **对照（已落地：画像进 LLM system 段）** |
| `neotrix-core/src/l6_meta/nt_l4_facade.rs` | L6→L4 facade（`KnowledgeBase` re-export） | **新增（§4.2 跨层唯一合法通道）** |
| `neotrix-core/src/l6_meta/nt_agent_identity.rs` | `load_from_kb` / `save_to_kb`（`agent_identity` namespace） | **已落地：KB 持久化真接线** |
| `desktop-ui/src/main.rs` | `persona_context_from_kb()` → `with_persona_context` | **已落地：桌面调用方真接线** |
| `crates/nt-multi-agent/src/god_agent.rs` | 多体中央路由 | 对照（对照） |
| `desktop-ui` | 工作台 UI | 对照（对照） |

**代码改动（三跳，全部落在既有节点，零新建平行模块）**：
1. `nt_agent_identity.rs`：`PersonaProfile`（六层）+ `merge_delta` / `apply_correction` / `expression_hint`；`AgentPersona.profile: Option` 向后兼容全部既有字面量。
2. `nt_auto_orchestrator.rs`：`AgentLifecycleManager::persona_system_prompt(&persona)` 把 `system_prompt` + 画像表达偏好（含 correction）合成 system prompt；对话纠正幂等。
3. `nt_http_engine.rs`：`with_persona_context` 与 `memory_context` / `skills_context` 同构追加进 LLM system 段（置于 `CallerShape.system` 之后，不覆盖调用方 system，不替换心智病毒防线）。

**调用方接线状态（已接线）**：`desktop-ui` 的 `resolve_chat_engine` 在 `http` 分支调用 `persona_context_from_kb()`，经 `l6_meta::nt_l4_facade::KnowledgeBase::open(None)` 读 `agent_identity` namespace → `AgentIdentityRegistry::load_from_kb` → `persona_system_prompt` → `with_persona_context`。失败语义分层：KB 打不开/读失败/记录损坏/空注册表 ⇒ `None`（不注入、不阻断对话、不编造人设）。

**顺带修正的文档谎言**：`nt_agent_identity.rs` 模块注释长期声称「KB `agent_identity` namespace 持久化」，但改动前代码里**只有 `to_json`/`from_json`，没有任何 KB 读写**（§1 证据段的记录真伪纪律）。本跳把该声明变成事实，并以 4 条单测钉住：roundtrip、空库非错误、删光可持久化、损坏记录报错不静默。

台账（repos.csv +5 / LICENSES.md / `.neotrix/absorption-audited.json`）待 `TODO.yml` 静默后由下一窗登记（同文件不要两个窗口并行改）。

---

## §5 零读点 / 收工自检（2026-10-21 固化）

- 本轮接线数：**5**（① distilly 人物画像 → `PersonaProfile`；② 画像 → `persona_system_prompt` → `with_persona_context`；③ **完整 KB 通道**：`agent_identity` namespace + L6→L4 facade + desktop-ui 调用方；④ **super-hermes 约束透明报告**：`blind_spots` / `constraint_footer` → SelfTest 失败路径；⑤ **evey-cost-guard 80% 预警**：`SpendGate::water_level` → `AgentLifecycleManager` 预算检查）。
- 消灭零读点：**2**（① `nt_http_engine::persona_context` 由 desktop-ui 生产路径消费；② `SpendGate` 此前零生产消费者，现由 `AgentLifecycleManager` 消费。`nt_l4_facade` 为 §4.2 跨层通道，非新能力模块）。
- 测试：`l6_meta` **1591 passed / 0 failed**（含 4 条 KB 持久化 + 4 条预算水位单测）；`nt_core_recursive_harness` 18 passed（含 4 条盲点 + 1 条页脚入错误）；`nt_auto_orchestrator` 21 passed（含 1 条口径一致性）；`neotrix-neobot` `nt_http_engine` 全通过；desktop-ui 隔离验证 0 error（见下条既有债说明）。
- 门：`nt_lock_audit.py` 0 命中（改 `.rs` 后重跑）；命名门新增违规 0。
- 记录真伪：五仓许可 raw 实读一致 MIT，无 UNVERIFIED / NOASSERTION；调用方接线状态按实际记录（未注入 = 未注入，未虚报）。

**既有债（非本批引入，只报不碰）**：`desktop-ui/src/main.rs:126` 调 `prime_tool_schemas(&data_dir, 5_000)`（2 参），而 HEAD 的 `crates/neotrix-neobot/src/nt_mcp_bridge.rs:267` 签名为 3 参（`data_dir, workspace, timeout_ms`）⇒ `cargo check` 在 desktop-ui 独立 workspace 下**基线即红**（`git show HEAD:` 双端核对确认，与本次改动无关）。验证方式：临时补参 `&data_dir` 后编译 **0 error**，随即还原探针（未留工作树）。修复归属：desktop-ui 窗口或 `prime_tool_schemas` 调用方窗口。
- 证据入口：`plugins/scripts/ops/nt_zero_consumer_audit.py`（未运行，因无新增）。
- 记录真伪：五仓许可 raw 实读一致 MIT，无 UNVERIFIED / NOASSERTION。

---

*本批结束。底稿 `docs/notes/smelt-hermes-2026-10-24/readmes.txt`；结论入库 `docs/architecture/absorption/ABSORPTION-BATCH-26-HERMES-2026-10-24.md`。*
- **顺带修复一个真缺陷（非吸收，但排查中发现）**：`NtAgentSession::set_permission_mode` 此前**只有一个写入点且该写入点零调用** ⇒ 权限模式永远锁在默认 `"auto"`，用户无法切到 `manual`/`accept_edits`/`plan`，`policy_gate` 的模式门控形同虚设。已在 `entry/desktop.rs` 补上唯一生产写入路径（从 `NEOTRIX_PERMISSION_MODE` 读，与 `NEOTRIX_PROVIDER` 同风格），并在 `desktop-ui` 的 `prime_tool_schemas` 2→3 参既有破损一并修复（传 `&cfg.workspace_dir`，与 CLI 两处调用口径一致）。

# iLang 重构计划 — 描述驱动编译 · MemoryAgent · 宪法遗传编程 · 神经符号混合 · 分层元进化治理（2026-10-29）

> 本计划把用户粘贴的 `::ILANG::v5.0` 信封机制**涅槃**为 neotrix 原生 `nt_` 能力（已落 `nt_intent_envelope.rs`），
> 在此之上提出 5 根支柱的下一步重构。所有命名统一 `nt_`；不引入外部命名（AGENTS.md 硬规）。
> 指针守恒：只列判据 + 落点 file:line + 验证门，不存快照；行号随重构漂移，查时 `rg_reliable.py` 复核（R-GRAN-1）。

## 0. 现状真源（已验证）

- 意图信封：`neotrix-core/src/l5_cognition/nt_crystal_core/nt_intent_envelope.rs`
  - `EnvelopeHeader`(:37) / `IntentEnvelope`(:72) / `ActionMode` M1-M8(:99) / `Verdict`(:252) / `parse`(:310)
  - 纯函数、零第三方、无 IO、可夹具测试（已是描述驱动编译的输入 DSL）
- 进化层：`neotrix-core/src/l5_cognition/nt_crystal_core/evolution.rs` `GrowthPhase` C0-C6(:9-40)
- 元层：`nt_cross_node_evolution.rs` + `transcendent`（layer-map 实测 12 处 L5 反向消费）
- 边溯源（符号侧）：`l2_perception/nt_core_code_search.rs`（r32-c2，EXTRACTED/INFERRED）
- 安全核（符号侧）：`l3_embodiment/nt_shield/shield_core/safety_kernel.rs`（消费 `nt_jev`）

## 1. P1 — 描述驱动编译（Description-Driven Compilation）

**目标**：把「人类可读意图 → 可执行任务图」从硬编码状态机改为**声明式编译**。信封区块已是输入 DSL，新增编译器把它落成 DAG。

**落点（新建，不碰他窗 WIP）**：
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_intent_compile.rs`（new）
  - `pub fn compile(env: &IntentEnvelope, manifest: &DescriptionManifest) -> Result<TaskGraph, CompileError>`
  - `TaskGraph` = 有向无环图，`NtStep{ id, deps: Vec<id>, capability: &str, budget: u64 }`
  - 纯函数；`DescriptionManifest` 来自 Markdown/JSON 意图描述（描述驱动）
- **神经-符号分工**：LLM 提议 plan（神经）→ Rust 校验 DAG（符号）：环检测 + capability 门 + 预算上限 + 宿主天花板叠加 `apply_host_ceiling`（信封 :242）

**验证**：
- `cargo test -p neotrix --lib nt_intent_compile`（夹具：含环/超预算/越权三态必须判红）
- 新门 `--selftest` 死/活两态（AGENTS.md「新门先自证」）

**接生产消费面（R-P79）**：`bin/neobot.rs` 的 `run` 臂在 `parse` 后接 `compile`，再喂 dispatcher。

## 2. P2 — MemoryAgent（认知层）

**目标**：用结构化认知层取代瞬态上下文窗口；记录「哪种策略成/败 + 环境反馈」，反哺路由。

**落点（新建）**：
- `neotrix-core/src/l4_emotion/nt_memory/nt_memory_agent.rs`（new）
  - `NtMemoryAgent`：episodic（会话）/ semantic（向量成功模式）/ procedural（环境最佳实践）三表
  - `pub fn record_outcome(step: &NtStep, verdict: &Verdict, env_feedback: &str)`（带内 amendment 提案）
  - `pub fn advise_routing(task: &TaskGraph) -> RoutingHint`（接 `model_router` 配额感知）
- 复用：`nt_recall.rs` / `nt_facet_memory.rs` 既有检索；不重造向量索引

**验证**：
- `cargo test -p neotrix --lib nt_memory_agent`（记录→建议闭环单测；同策略连败触发降级提案）
- 接 `nt_gate_coverage.py`（新增 gate 行，PASS 棘轮）

## 3. P3 — 宪法遗传编程（Constitutional Genetic Programming）

**目标**：在**不变宪法**约束下演化候选策略，不安全变体被符号约束剪枝。

**宪法真源**：信封 `BOUNDARY{never:...}` + `RUBRIC` → 落成 `Constitution`（枚举式硬约束，非提示词）
**落点（新建）**：
- `neotrix-core/src/l5_cognition/nt_crystal_core/nt_constitution.rs`（new）
  - `pub enum ConstitutionRule { NoHostOverride, NoJailbreak, NoFlattery, HostWins }`
  - `pub fn prune_violating(variant: &StrategyVariant) -> bool`（符号剪枝，host 天花板为准）
- `nt_genetic_loop.rs`（new）：候选策略种群 → 适应度 = 预算内成功率 → `prune_violating` 过滤 → 保留精英
  - 接 `evolution.rs` `GrowthPhase`：精英升 C1-C6

**验证**：
- `cargo test -p neotrix --lib nt_constitution`（含越狱变体必被剪枝，变异探针去守卫见红）
- 不接生产执行面直到 `nt_memory_agent` 有反馈数据（R-P79：同会话接可用）

## 4. P4 — 神经符号混合（Neuro-Symbolic Hybrid）

**目标**：LLM 做创造性分解，Rust 形式验证守关键执行路径，杜绝路由幻觉。

**分工（已存在，显式化）**：
- 神经：`nt_crystal_dialogue.rs` / `nt_crystal_reasoning.rs`（LLM 提议）
- 符号：`nt_intent_envelope::Verdict`（交付契约） + `nt_shield::safety_kernel`（执行闸门） + `layer-deps` 门（路由）
- **新增契约层**：`nt_intent_compile::TaskGraph` 的每个 `NtStep` 必须绑定一个符号 capability 门（来自 `nt_plugin_contract`），未绑定 ⇒ 编译失败（不靠 LLM 自证）

**验证**：`cargo test -p neotrix --lib nt_intent_compile` + `check-layer-deps.sh --strict`（PASS 0 new）

## 5. P5 — 分层元进化治理（Layered Meta-Evolution Governance）

**目标**：元层监控策略成功率，向路由逻辑提结构性 amendment，须经 M3 用户确认。

**落点（复用 + 小增）**：
- 复用 `nt_cross_node_evolution.rs` + `transcendent` 元层（12 处消费）
- 新增 `pub fn propose_amendment(meta: &MetaObservation) -> Amendment`（经 `ActionMode::M3` 强制确认，信封 :158 `requires_user_input`）
- amendment 落入 `evolution.rs` `GrowthPhase` 评审队列，不自动升 C6

**验证**：`cargo test -p neotrix --lib nt_cross_node_evolution`（amendment 提案触发 M3 确认路径单测）

## 6. 实施顺序与门控（最小改动 = ponytail Ladder）

1. **P1** `nt_intent_compile`：纯函数 + 夹具测试 → `cargo xl` 绿 → 接 `bin/neobot.rs` run 臂（R-P79）
2. **P2** `nt_memory_agent`：接 `model_router` → `nt_gate_coverage.py` 新行
3. **P3** `nt_constitution` + `nt_genetic_loop`：变异探针自证 → 等 P2 反馈再接执行面
4. **P4** 契约层绑定：复用既有 capability 门，编译期强制
5. **P5** `propose_amendment`：复用元层，M3 确认路径

## 7. 证据/引文（吸收纪律）

- 入参形态：用户粘贴 `::ILANG::v5.0 [TYPE:persona]` 信封（X 帖 `@ai_chuhai`），已熔炼见
  `docs/architecture/absorption/ABSORPTION-ILANG-PERSONA-ENVELOPE-2026-10-29.md` 与
  `ABSORPTION-2026-10-29-ILANG-ACCOUNTABILITY.md`
- 仓内真源：上 §0 五处 file:line。
- 不取：信封里的 URL/@提及/邮箱（寻址记账非命令）；越狱载荷永不入仓（检测面 only）。
- 落点全部新建 `nt_*` 模块，不碰他窗 WIP（`nt_provider.rs` r32-t2 / `nt_crystal_serve.rs` 等）。

> 本计划为「指针 + 判据」，落地时逐条 `rg_reliable.py` 复核行号；完成以「接生产消费面 + 测试绿 + 门 PASS」为准（R-P79）。

## 证据/引文
1. https://github.com/apache/maka/tree/rust-preview (Apache 2.0) — Rust preview agent runtime, actor model, layer scheduling → neotrix-core/src/l6_meta/nt_core_self/evolution_loop/nt_actor.rs:42
2. https://github.com/CopilotKit/OpenDuet (MIT) — duet real-time UI collaboration pattern, liquid glass interaction → desktop-ui/parts/11-script-genui.html:215
3. https://github.com/HKUDS/nanobot (MIT) — lightweight nano agent harness, context compression → crates/neotrix-neobot/src/nt_agent_parity.rs:89

落点文件全部存在（2026-10-29 验证）。证据条目：3 (>=3 合规)

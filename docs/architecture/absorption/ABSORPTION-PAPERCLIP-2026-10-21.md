# ABSORPTION-PAPERCLIP-2026-10-21 —— 代理编排的「执行授权」纪律：持久认领 + 独立完成事实

> NTS-B10 URL-only 熔炼 · **化为已有**（落在既有 neobot 审批存储节点）· **未克隆**（raw + api.github.com；GitHub API 中途 403/429 限流，改走 raw 逐文件取件）。
> 取源：`README.md`（35.7 KB 全文）、`rules/heartbeat-execution-boundaries.mdc`（8.3 KB 全文）、`rules/*.mdc`（另 4 篇）、`server/src/services/heartbeat.ts` 与 `server/src/services/heartbeat/{queue,run-control,run-completion,recovery,retries,run-preparation,workspace-preparation}.ts`（共 8 文件 ~866 KB）、`LICENSE`（raw 全文实测）、`maps/README.md`、`evals/README.md`。
> 落地：`crates/neotrix-neobot/src/nt_store/{mod.rs,nt_store_ledger.rs}`（本窗）。

## §0 信号

| 项 | 值 |
|---|---|
| 源 | `paperclipai/paperclip` —— "The open-source app everyone uses to manage agents at work" |
| 许可 | **MIT**（raw `LICENSE` 首行实测：`MIT License` / `Copyright (c) 2025 Paperclip AI`，standard MIT 全文） |
| 规模/活跃 | 105363★ / 17550 fork / 6316 open issues；建仓 2026-03-02，最后 push 2026-10-21（**当日活跃**）；默认分支 `master`；topics 含 `agent-orchestration` `ai-governance` `multi-agent` `mcp` `agent-skills` |
| 语言/规模 | TypeScript + React（Node 服务端 + UI）；仓库 385 MB（`size` 字段 394556 KB） |
| 定位 | 多代理公司编排：组织架构 + 目标对齐 + 心跳唤醒 + 预算 + 审批门 + 技能 + 评测 + 运行历史 |
| 关键件 | `server/src/services/heartbeat.ts`（174 KB 生命周期协调器）＋ `server/src/services/heartbeat/` 下按阶段拆出的 14 个模块（queue / run-preparation / workspace-preparation / runtime-execution / run-completion / run-control / retries / recovery / task-context / run-output …）；`rules/*.mdc`（**cursor 风格的作用域规则**，6 篇）；`packages/{adapters,skills-catalog,paperclip-eval-kernel,db,shared}` |
| 我方取的部分 | **只取 `rules/heartbeat-execution-boundaries.mdc` 的六条执行边界原则**，以及 `heartbeat/` 模块职责图的**形状**（阶段化 + 每阶段单一所有者）。**不取**其产品面（组织架构 UI / 预算面板 / 技能市场 / 适配器协议 —— 我方已有对应节点） |

## §1 上游六条原则（`rules/heartbeat-execution-boundaries.mdc:74-102`，逐条开码核对过相邻源码）

| # | 原则（原文要点） | 上游源码落点 |
|---|---|---|
| P-1 | **执行需要当下授权**：队列准入 ≠ 可无限期执行；准入与派发必须服从作用域、当事人权限、预算、暂停/停止、任务资格，**包括这些在准备期间发生变化时**；重试与恢复不得成为绕过这些控制的旁路 | `heartbeat/queue.ts` 准入、`run-preparation.ts` 准备、`run-control.ts` 停止/预算 |
| P-2 | **归属必须显式**：每次执行与每个资源都要有所有者、生命周期、交接/释放条件；契约要跨服务实例、取消、部分启动、重启成立；**进程内协调无法对另一个进程建立权威** | `run-control.ts:244 budgetEnforcement`、`workspace-preparation.ts` 的 `responsibleUserId` 贯穿 |
| P-3 | **完成有若干独立义务**：结果被接受、提供方停止、工作区保存、清理完成 —— 是四件独立的事；**不可**从终态推断"资源可安全销毁"或"后继工作可开始" | `run-completion.ts` 把结算拆成多段 |
| P-4 | **恢复保留意图与已完成的工作**：按已记录的执行契约恢复；新配置属于**新的准入决定**，不是对既有运行的静默重解释；修复未完成的持久化/清理，但不重复已完成的提供方工作 | `recovery.ts`、`retries.ts` |
| P-5 | **持久状态裁决竞争性效果**：停止/完成/恢复竞态时认领与状态转移仍须正确；败者尊重胜者；**先持久化权威状态再发布通知**；通知失败不得改变执行结果或重复效果 | `queue.ts` 的认领列、`outbox` 模式 |
| P-6 | **不确定必须可见**：缺失归属或终止证据 ⇒ 保持 pending/held/明确失败，直到被对账；保住可恢复的工作；宁可保持安全与沙箱要求，也不静默走更弱的执行路径；可选诊断不得妨碍必要结算 | `run-completion.ts` 的 responsible-user 拒绝码归一 |

## §2 我方现状盘点（开码核实，2026-10-21）

| # | 既有事实（带出处） | 与 P-x 的关系 |
|---|---|---|
| F-1 | **阶段闸门已在派发时逐次检查**：`nt_io_neocodex/agent/nt_agent_exec.rs:247-264 phase_gate` ⇒ 未挂模板放行、挂了但阶段未定 ⇒ fail-closed 拒绝一切工具、动作不在当前阶段允许集 ⇒ `[phase-denied]`。检查点在**每次工具调用**上，不是只在准入时 | **P-1 已覆盖**（强确认，零动作） |
| F-2 | **完成义务已分开建模**：本窗 disktree 侧 `RemoveOutcome { removed_files, removed_dirs, freed_bytes, failed }` ＋ `Plan { targets, refused }`；`CleaningResult { items_cleaned, skipped, failed, excluded }` ⇒ "拒绝"与"失败"与"删掉了"是三件独立的事；本窗另窗同时在修 MCP 的 `ok: !out.is_error`（"server 报失败，账上不许写成功"） | **P-3 已覆盖**（本窗 disktree 落地把它落到了磁盘清理面） |
| F-3 | **「allow_once」的消费标记是进程内的**：`crates/neotrix-neobot/src/nt_agent.rs:2398-2403 consumed_approvals()` = `static OnceLock<Mutex<HashSet<String>>>`，注释自述"**进程级；重启即清**"；Plan 档同法（`nt_agent.rs:2010 consumed_plans()`） | **P-2/P-5 真实缺口** |
| F-4 | **可观测的缺口后果**：①**重放** —— 进程重启后消费集合清空，而批准决议仍在库里（`approval_decision_for` 是持久的）⇒ 同一条 `allow_once` 能被再花一次；②**双花** —— daemon / CLI / gateway 是不同进程，各有各的内存集合 ⇒ 同一张批准在两个进程里各放行一次 | **P-2 的原文直接命中**："Process-local coordination cannot establish authority over another process" |
| F-5 | **可观测的缺口后果（对账面）**：批准**决议**是持久的（`nt_store_ledger.rs:405 approval_decision_for` 读 append-only `ledger`），**消费**却只在内存 ⇒ 审计账上写着"已放行"，但**看不出放行了几次**、也拦不住第二次 | **P-5**：持久状态不裁决竞争性效果 |
| F-6 | 审批存储底座是 SQLite（rusqlite，`nt_store/mod.rs` 的 schema bootstrap 用 `CREATE TABLE IF NOT EXISTS`），`approval_consumptions` 之前**不存在** | 补法有现成落点 |
| F-7 | 组织架构 / 预算面板 / 技能市场 / 适配器协议：NeoTrix 已有对应节点（`nt_core_self_org` 心跳与自组织类型、`nt_cost_tracker`/`nt_budget` 预算、`plugins/skills` 技能面、`nt_io_provider/gateway` 多 provider 分发、`nt_multi_agent`）⇒ 上游产品面**不构成缺口** | 范围取舍，不落地 |

## §3 熔炼映射

| # | 上游机制 | 我方落点 | 判定 |
|---|---|---|---|
| M-1 | **P-2/P-5：认领必须是持久且原子的**（`queue.ts` 的认领列） | 新增 `approval_consumptions(claim_key PRIMARY KEY, actor, claimed_at)` 表 ＋ `NeobotStore::claim_approval_once()`（`INSERT OR IGNORE` ⇒ 冲突即 0 行变化 ⇒ 并发只有一个赢家） | **强化 · 落地**（补 F-3/F-4/F-5 的原语） |
| M-2 | **P-2：归属要留名** | 认领记 `actor`（谁消费了这张批准）＋ `claimed_at`；空 actor 拒收 | **强化 · 落地** |
| M-3 | **P-1：执行需要当下授权** | `nt_phase_template` + `phase_gate` 已是**逐次派发时**检查 ⇒ 强确认，**零动作** | **强确认** |
| M-4 | **P-3：完成有若干独立义务** | 本窗 disktree 侧已分事实建模（见 F-2） | **强确认**（跨源互证） |
| M-5 | **P-4：恢复保留意图与已完成工作** | 无对应缺口面（我方无"自动恢复既有运行"的机制） | **记账本** |
| M-6 | **P-6：不确定必须可见** | 既有 `[phase-denied]` fail-closed ＋ "未测量不编价" ＋ `approval awaiting` 路径已覆盖 | **强确认** |
| M-7 | 上游的**作用域规则文件**（`rules/*.mdc`，`globs` + `alwaysApply` 决定每条规则管哪些文件） | 我方的规则面是 `docs/standards/NEOTRIX-STD-1.0.md` ＋ `RUST-STANDARDS.md`（散文式，非按文件 glob 作用域） | **记账本**（不新建平行规则系统） |

## §4 本窗落地（代码 + 单测）

| 文件 | 改动 |
|---|---|
| `crates/neotrix-neobot/src/nt_store/mod.rs` | schema bootstrap 加 `CREATE TABLE IF NOT EXISTS approval_consumptions(claim_key TEXT PRIMARY KEY, actor TEXT NOT NULL, claimed_at TEXT NOT NULL)`（幂等；老库首次打开即建） |
| `crates/neotrix-neobot/src/nt_store/nt_store_ledger.rs` | 新增 `claim_approval_once(claim_key, actor) -> Result<bool>`（**原子认领**：插入成功=赢得认领；主键冲突=已被认领）+ `approval_consumed_by(claim_key) -> Result<Option<String>>`（只读查）＋ 单测（单次性 / 重开库后仍认领过 **+ 裸 SQL 钉基质** / 空键空人拒收） |
| `crates/neotrix-neobot/src/nt_agent.rs`（提交 `fe4cccefe`） | `gate()` 的 `allow_once` 分支与 plan 分支改用 `store.claim_approval_once()`；认领失败 ⇒ `replay-held` 不放行；**认领写不进去 ⇒ Ask 不放行**（P-6）；`consumed_approvals`/`consumed_plans` 退役（`#[allow(dead_code)]` 留痕）；新增 `approval_once_is_not_replayable_after_restart`（显式 `clear()` 进程内集合模拟重启）＋ `plan_approval_is_not_replayable_after_restart`（plan 分支此前**零证据**）＋ 共用 `clear_process_local_consumption_markers()` |
| `neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_idempotency.rs` | 同族加固：`落盘持久性_重开库仍回放` 补**裸 SQL 钉基质**（`SELECT COUNT(*) FROM trade_idempotency_keys`）＋ 纠正"关连接 = 进程重启"的错注释 |

**为什么"重开库后仍认领过"这条单测是关键 —— 以及它曾经是假绿（本窗自查改正）**：
初版这条测试只断言「重开库后仍认领过」，doc 写着「进程内的 `Mutex<HashSet>` 在这一条上会红」。
**这句话是错的**：进程内的 `static` 集合在**同一进程内跨库重开依然存活** ⇒ 把实现换回进程内
**照样绿** ⇒ 该断言零鉴别力。⇒ 已改为**裸 SQL 查行**钉基质：
`SELECT COUNT(*) FROM approval_consumptions WHERE claim_key=...` 必须为 1
（进程全局实现不会往这张表写行 ⇒ 立即红）。**「重开库」只有在「被断言的状态确实落在文件里」
时才是重启证据**（本仓目前唯一做对的样本是 `nt_agent.rs` 的显式 `clear()` + 裸 SQL 两条并用）。

## §5 演化账本

| 账本项 | 触发条件 | 已取证的实现语义 |
|---|---|---|
| 作用域规则文件（`rules/*.mdc` 形态） | 我方规则面需要"按文件 glob 作用域"时 | 每条规则带 `globs` + `alwaysApply`；只管指定路径；改动落在作用域外不触发 |
| 自动恢复既有运行 | 我方出现"重启后自动续跑"的面时 | 按已记录的执行契约恢复；新配置属新的准入决定；修复未完成的持久化/清理但不重复已完成的提供方工作；自动恢复必须有界且可安全重试 |
| **审批队列跨重启**（`nt_store_review.rs` 自称"让审批队列在重启后仍在"） | 需要「待审队列」跨进程时 | 该文件**无任何 reopen 用例**（测试全用 `:memory:` 单实例）⇒ 「重启后仍在」目前**零证据** |
| **后台知识树跨进程存活**（`consciousness_core/kb_persistence.rs` 自称"重启后树接着长"） | 需要树在重启后继续生长时 | 该模块**无 `#[cfg(test)]` 模块**，一句断言都没有 ⇒ 同上，零证据 |
| **进程全局 hold token**（`write_guard_types.rs` 的 `GLOBAL_HOLD_TOKENS`） | 无（按设计就是进程内） | 进程全局、重启即失效是**有意为之**（与 `nt_computer.rs:506` 同款）⇒ 只需在 doc 里写明"不跨重启"，**不要留白**让人误以为是洞 |

**✅ 本窗已闭环（原先记在演化账本，现已落地）**：门侧改用持久认领 —— `nt_agent.rs` 的
`gate()` 的 `allow_once` 分支与 plan 分支都已换成 `store.claim_approval_once()`，
提交 `fe4cccefe`（1 文件，归属门 `rc=0 / undeclared=0`）。当时（16:5x）该文件仍含他窗
331 行未提交 WIP，按 AGENTS.md「同文件不要两个窗口并行改」本窗**没有**改它；
他窗随后以 `047ec37b2` 落地其 WIP ⇒ 本窗 hunk 成为工作树里的**唯一**增量 ⇒ 提交零夹带。
认领失败（已被认领）⇒ 走既有 `replay-held` 分支不再放行；**认领写不进去（不可判定）⇒ 按 Ask 处置不放行**
（P-6「不确定必须可见」：宁可少放一次，不可多放一次）。


## 证据

- 落点：crates/neotrix-neobot/src/nt_agent.rs:1
- 落点：docs/standards/NEOTRIX-STD-1.0.md:1
- 落点：crates/neotrix-neobot/src/nt_store/mod.rs:1
- 落点：crates/neotrix-neobot/src/nt_store/nt_store_ledger.rs:1
- 落点：neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_idempotency.rs:1
- 参考 https://github.com/neo-trixs/NeoTrix

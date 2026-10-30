# ABSORPTION-AGENT-RULES-BOOKS-2026-10-19 —— 单源熔炼裁决（ciembor/agent-rules-books）

> 用户指令：吸收 `https://github.com/ciembor/agent-rules-books`。
> 战果：14 规则集四字段裁决 —— **6 强化（其中 3 技能同会话接线）/ 6 对照 / 2 设计记录**；**零新建模块、零新建技能**；台账两件套 + KB 1 节点。
> 协议：URL-only 熔炼（**零克隆**：raw 首证 14×mini + LICENSE + `git ls-remote` 钉版；主代理直取）。
> 证据分级：14 × mini **全正文**（86,981 B，无 404 占位）+ `LICENSE` 全文 + README 矩阵 + 仓内 5 技能读毕（improve-architecture / testing / tdd / domain-modeling / domain-language）+ 落点机制符号面核实。
> ⚠️ 证据边界：**只读 mini 层**（full/nano 未取）⇒ 裁决粒度 ≈ mini；深吸收按 §0 钉版重取。

## §0 钉版与许可（一手核实）

| 源 | 钉版（2026-10-19） | 许可 | 核实方式 / 备注 |
|---|---|---|---|
| `ciembor/agent-rules-books` | `893a88a6fce3a80c565bf39ac65021b43a8b2990`（main，`git ls-remote`） | **MIT**（raw `LICENSE` 全文直读，`Copyright (c) 2026 Maciej Ciemborowicz`；仓库页 License 徽标互证） | **3.1k★**（shields.io 独立源 + 仓库页互证）；Markdown；v0.6；**14 规则集 × 3 版**（full/mini/nano），mini 合计 86,981 B |

**MIT 处置口径**：可抄码面；本批**零抄码**（技能规则卡为**改写**并注明出处，非逐字复制）。

## §1 源画像

- **它是什么**：给 coding agent（Codex / Cursor / Claude Code）的 AGENTS.md rules / skills，逐本软件工程书蒸馏；每本书目录 = 一个标准 `SKILL.md` skill（默认加载 mini，full 作深参）。
- **每套规则卡结构**：`When to use` / **`Primary bias to correct`** / `Decision rules` / `Trigger rules` / `Final checklist`，头部统一 `# OBEY <book>`。
- **14 本**：Refactoring · Refactoring.Guru · Working Effectively with Legacy Code · Clean Architecture · A Philosophy of Software Design · Clean Code · Code Complete · Domain-Driven Design · DDD Distilled · Implementing DDD · POEAA · DDIA · Release It! · The Pragmatic Programmer。
- **为什么吸**：NeoTrix 已有 67 技能 + 硬规则面（AGENTS.md / RUST-STANDARDS / 门群），缺的是**书级方法论的规则卡化文本**；该仓正好把 14 本经典蒸馏成可直接对照/注入的规则卡 ⇒ 天然是「化为已有」的注入料，而非平行模块。

## §2 十四条四字段裁决表

| # | 源（mini） | Pattern（机制） | NeoTrix 映射节点（本轮开码核实） | 判定 |
|---|---|---|---|---|
| 1 | Refactoring | 行为不变 + 小步可回退 + 安全网 + characterization + 停在阻塞 smell | `plugins/skills/architecture-auditor/improve-architecture/SKILL.md`（Process/Principles）+ `tdd/SKILL.md`（Refactor 相） | **强化**（本会话接线，§3.1） |
| 2 | Refactoring.Guru | smell 分类驱动、最小处置、Rule of Three、停条件 | 同上 + `testing/SKILL.md` Anti-Patterns | **强化**（Rule of Three 已在 improve-architecture「Unify Duplication」；本轮补最小处置/停条件） |
| 3 | Working Effectively with Legacy Code | 无信测试=legacy、characterization、seam、sprout/wrap、行为/结构分离提交 | `testing/SKILL.md`（原缺 characterization/seam 面）；`tdd/SKILL.md` Bug Flow 已有 reproduction-first | **强化**（本会话接线，§3.2） |
| 4 | Clean Architecture | 依赖向内、边界用代码/构建强制、entity/use case、humble adapter | **已强制**：L0–L6 分层 + `plugins/scripts/check-layer-deps.sh`（棘轮，`layer-deps-baseline.txt` 0 行）+ AGENTS.md §4.2 facade 规则 | 对照 |
| 5 | A Philosophy of Software Design | deep module、接口=caller 所需、复杂度下推、注释记契约 | `improve-architecture/SKILL.md`「Find Deepening Opportunities」（deepening 术语已在）；AGENTS.md §4.2「导出≠调用」+ facade | 对照（已有对应，不重复注入） |
| 6 | Release It! | timeout/retry/breaker/bulkhead/背压/可观测 | `neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/resilience/{nt_circuit_breaker,nt_retry_backoff,nt_policy,nt_detection,nt_resilience_types}.rs`（合计 2,183 行）+ `l1_action/nt_infra/nt_breaker.rs` | 对照（机制在；⚠️ **bulkhead/load-shed 本轮未开码核实**，不判缺） |
| 7 | The Pragmatic Programmer | 单一权威表示、正交、自动化、破窗、溯源 | AGENTS.md Always-On Core Rules（指针守恒 / 捷径留痕 / 提交 `--only` + `log -S` 归属 / 门纪律） | 对照（已项目化内化，且更锐） |
| 8 | Clean Code | 名字即意图、命令查询分离、边界外置、测试即生产码 | AGENTS.md（禁 unwrap/expect/panic）+ `RUST-STANDARDS.md`（§17 取证粒度）+ `testing/SKILL.md` | 对照 |
| 9 | Code Complete | 构造质量、控制流可验证、按信任边界校验、小步集成、测量后调优 | `RUST-STANDARDS.md` + `testing/SKILL.md`（边界/错误路径）+ `tdd/SKILL.md` | 对照 |
| 10 | Domain-Driven Design | ubiquitous language、bounded context、Core Domain | `plugins/skills/docs/domain-language/SKILL.md`（薄派 `CONTEXT.md`）+ `architecture-auditor/domain-modeling/SKILL.md`（term 冲突扫描已在）+ AGENTS.md Shared Language | **强化**（本会话接线，§3.3） |
| 11 | DDD Distilled | subdomain 分类（Core/Supporting/Generic）、context 关系、tactical 成本门槛 | 同上 | **强化**（并入 §3.3） |
| 12 | Implementing DDD | aggregate 事务边界、repository 按 aggregate、值对象构造即校验 | 术语面随 #10/#11；**Aggregate 事务边界/仓库面在仓内无对应实现**（NeoTrix 非 CRUD 应用） | **设计记录**（Aggregate 子项；术语面随 #10/#11 强化） |
| 13 | POEAA | Service Layer / DTO / Unit of Work / Identity Map / Data Mapper | 仓内检索：`unit_of_work\|identity_map\|data_mapper\|service_layer` 于 `neotrix-core/src` + `crates` **0 命中** | 设计记录（无企业应用层消费者） |
| 14 | DDIA | 副本/分区/事件流/幂等回放/衍生数据 | 仓内检索：`materialized_view\|stream_processor\|replication_factor`（l1/l2/l5）**0 命中**；KB 面 = `l0_substrate/nt_core_kb_primitives.rs`（FTS5 原语） | 设计记录（单机系统无分布数据面；不新建） |

**计数**：强化 6（#1,2,3,10,11,12-术语面）· 对照 6（#4,5,6,7,8,9）· 设计记录 2（#13,14；#12-Aggregate 附注）。

## §3 本会话接线（R-P79 同会话消费者）

> 注入原则：**只增缺口、不搬全文**（每处 4–5 条规则卡），避免把外部规则集变成平行模块。

1. **`improve-architecture/SKILL.md` +8 行** —— 新增「Refactoring Discipline」5 条（行为不变/小步/characterization/停在阻塞 smell/停条件）。来源 #1+#2 mini。
2. **`testing/SKILL.md` +5 行（另净删 7 行）** —— 新增「Legacy Code & Characterization」5 条（legacy 判据/行为保持声明/legacy loop/最小 seam/提交分离）。来源 #3 mini。**顺带修复：原文件 `## Mutation Triage` 整段重复两遍**（两处 heading 同题、正文近同），删去第二段（12 行），`grep -c` 复证 = 1。
3. **`domain-modeling/SKILL.md` +7 行** —— 新增「Bounded Context」4 条（先定上下文/边界翻译/Core Domain 投资/tactical 成本门槛）。来源 #10+#11 mini。

**消费者**：3 个技能均属 architecture-auditor 族，按 triggers（`refactor` / `test|legacy` / `model|language|term`）加载 ⇒ 规则卡随技能会话被消费（非死文本）。

**不接线项**：#4/#5/#6/#7/#8/#9 已有实现面或更锐的项目化规则，**不重复注入**；#13/#14 无消费者，**宁可记设计记录也不强接**（AGENTS.md 教训「无消费者的能力宁可记 design-only」）。

## §4 落账

- **repos.csv**：+1 行（`user-submitted`，3100★，`absorb-2026-10-19#MIT #analyzed`）。**已落**。
- **LICENSES.md**：「2026-10-19 追加（用户单源：ciembor/agent-rules-books）」。**已落**。
- **KB（nodes）**：`/tmp/arb/node.json` → dry-run `1 would_insert / 0 dup` → 实跑 **1 inserted / 0 duplicated / 1 mapped**（收据 `smelt_node_1792419551_1`，written=1，conf=0.60；`--apply-capability` 写四元组 `{NT-META / agent-rule-cards}`）。**开库对账**（`~/.neotrix/knowledge.db`）：`count(*)=1`，id=`batch_1792419551_4bd9996faeddc4b`，**0 重复**。
- ⚠️ **工具面观察（非本批引入）**：复跑 dry-run 仍报 `would_insert`（batch13 的忠实镜像是 `would_duplicate`）⇒ `absorb-node` 的 dry-run 去重判据疑似**不与写入库同源**（`~/.neotrix/neotrix_knowledge.db` 与 `knowledge.db` 两库并存，本批写入方向 = `knowledge.db`）。最终节点数已开库实证为 1，不构成重复；留作工具面复核项（§6-3）。
- **R-P79 四元组**：14 源 → 映射 → 判定 → 动作（3 技能接线 + 台账两件套 + KB 节点）。闭环完成。

## §5 方法论注记

- **零克隆取源**：README 矩阵（路径真源）→ 14 × raw mini（全正文，404 全无）→ raw `LICENSE` → `git ls-remote` 钉版。即 AGENTS.md「raw 四件套」的单仓 14 文件批变体。
- **「Primary bias to correct」+ Decision/Trigger/Final 清单** = 可注入既有技能的**缺口定向卡**：本批采用最小注入（每处 4–5 条），只补缺口。
- **许可**：MIT ⇒ 可抄码面；本批仍零抄码（改写 + 出处标注）。台账双落。
- **证据边界诚实化**：只读 mini；README 的量化声明（lines/rules/size）仅作路径与规模参考，未作能力声明。
- **同名不同物排雷**：`docs/domain-language`（薄派 CONTEXT.md）vs `architecture-auditor/domain-modeling`（term 冲突工作流）同族不同责 ⇒ 注入点选后者，避免造双源。

## §6 备忘（重评条件）

1. **full 层深吸收**：若某书需要细则（如 Release It! 故障模式全谱），按 §0 钉版重取 `<dir>/<dir>.md`（full）。
2. **POEAA / DDIA**：若未来引入服务边界或分布式数据面（多节点 KB / 事件流），按 §0 钉版重评映射。
3. **dry-run 去重口径**：下次批量吸收前复现即核 `absorb-node` 两库路径逻辑（bin 侧）；本批节点数已实证无重复。
4. **nano 层**：仅当极紧上下文预算场景需要时取（本批未取）。


## 证据

- 落点：plugins/skills/architecture-auditor/improve-architecture/SKILL.md:1
- 落点：plugins/scripts/check-layer-deps.sh:1
- 落点：plugins/skills/docs/domain-language/SKILL.md:1
- 参考 https://github.com/neo-trixs/NeoTrix

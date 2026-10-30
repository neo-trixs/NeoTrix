# 迭代更新核心建议（2026-10-21，批次 22 熔炼产出）

> 依据：`ABSORPTION-BATCH-22-HARNESS-2026-10-21.md`（37 源熔炼）+ Meta《Thin Orchestrator》
> + 本窗对 NeoTrix 的开码核实。**每条都带「现状证据 → 建议 → 落点 → 验收 → 成本」**，
> 没有证据的建议不写；没有落点的建议不算建议。
> 硬约束沿用：R-P79（外部技术须同 session 接到生产）、R-P16（先读后写）、
> 「无消费者不硬接」（否则只造新的零读点）、`#![forbid(unsafe_code)]`、⛔ 不 push 源码。

## 建议 0（一句话总纲）

**把「能力」和「接线」分开记账：先证明有消费者，再谈机制先进。**
本批 37 源里，真正值得立刻动的只有一类——**已建成却零消费者的能力**（本批命中两个：
`context_bundle` 与 `multi_agent/*`）；其余多数是「机制先进但我方无消费面」，
按纪律只能 design-only + 触发条件。

---

## 建议 1（P0）编排器薄化：把「路由」与「推理」的边界写死

**现状证据**

- 我们的主循环是**厚编排器**：`nt_agent_exec.rs:431 react_loop` 里 `while step < max_steps`
  每一步都由 LLM 决定（工具选择、下一跳），编排器自己不做确定性判断。
- 有状态机但**没有阶段模板**：`nt_act_workflow.rs:94 TaskEdge` / `:126 TaskState` / `:224 step()`
  提供了状态与边，却没有「本次任务走哪几个阶段、阶段序固定」的概念。
- 对照 Meta 的做法：编排器 1300 行、**零领域工作**，只做 7 步固定协议
  （读指令 → 查重 → 收集字段 → 自动发现 → 可靠性闸 → 委派 → 处理结果），
  领域推理全在**上下文隔离**的 14 个专职 agent 里；新增场景写**工作流模板**而不是新 agent。

**建议**

1. 在 `nt_act_workflow` 之上加**阶段模板**（phase template）：阶段序是**数据**（可注册、可版本化），
   LLM 只能在当前阶段允许的动作空间里选，不允许跨阶段乱跳。
2. 给编排器加**确定性可靠性闸**：进入昂贵推理前先跑「重复检查 / 必填字段齐备 / 审阅要求」
   这类**不需要 LLM**的判定（对应 Meta 的 step 2/3/5）。
3. 阶段模板与专职 agent 的**知识运行时加载**对齐：知识文件按阶段加载，不进编排器上下文
   （我方 `skill_loader.rs` 已有运行时加载面，缺的是「按阶段」这一维度）。

**落点**：`l1_action/nt_act/actions/core/nt_act_workflow.rs`（模板数据）、
`l1_action/nt_io/nt_io_neocodex/agent/nt_agent_exec.rs`（阶段推进与闸门）。
**验收**：同一任务在阶段模板下**步数上限**可静态推导；跨阶段动作被拒且有可读原因；
模板可注册多个用例而**不新增 agent 代码**。
**成本**：中（模板 + 闸门 + 一次 agent 循环改造）。
**风险**：阶段过细会打断探索型任务 ⇒ 模板须允许「自由模式」旁路，且旁路要记账。

## 建议 2（P0）技能契约从「文档要求」变成「可检门」

**现状证据（实测）**

- `plugins/skills/SKILL-SPEC.md:84` 明文：「❌ No tests/ directory（Dark Forest: compile + test + connect or delete）」。
- 实测：**71 个技能，只有 5 个有 `tests/`（7%）、4 个有 `references/`、3 个有 `scripts/`**。
- 同族问题：技能文档里的**能力声明与实现漂移**——本窗在 `nt-locate/SKILL.md` 里
  发现「四层定位 + `--no-ast`」全是不存在的（脚本只有三层、只有 `--index/--audit`），
  已在本批订正（见吸收账 §4-D2/D3）。

**建议**

1. 落一个**只读审计脚本** `plugins/scripts/ops/nt_skill_contract_audit.py`：
   逐技能检查 `tests/`、`references/`、`scripts/` 与 **SKILL.md 里出现的命令/开关是否真实存在**；
   输出**基线式**报告（存量豁免 + 新增即红），**不得**用「全绿即通过」的形式制造假安全感。
2. 契约本身要**分级**：不是每个技能都需要 `references/`（一个 30 行的脚本型技能不需要），
   但**每个技能都要有可执行的验证入口**（tests/ 或 scripts/ 或 selftest 命令）。
3. 技能**声明的命令/开关必须可执行**（像本窗那样逐条跑一遍）⇒ 文档漂移门。

**落点**：`plugins/skills/SKILL-SPEC.md`（契约文本）+ 新审计脚本 + `scripts/naming-baseline.txt` 同款棘轮清单。
**验收**：审计脚本能对**造出来的违规技能**判红（变异证据：故意删一个技能的 tests/ ⇒ 必红），
且**存量豁免**不会被当成合规。
**成本**：小–中。
**风险**：门若只统计目录存在性，会变成「报 PASS 却没人在乎」⇒ 必须包含**可执行性**检查。

## 建议 3（P1）上下文工件层：把「检索结果」升级为「结构化工件」

**现状证据**

- 已吸收的四个独立项目（gitingest / repomix / serena / opengrok）共同机制一致：
  **把仓库/检索结果压成单一上下文工件**，供模型一次取走。
- 我方 `SymbolIndex::context_bundle` 早就会产出 `file:line [kind] signature` 工件，
  但**只有单测调用**（零读点）⇒ 已在本批接成 agent 的 `code_context` 工具。
- 工具面现状：`read / search / write / edit / shell / mcp_call / mcp_list` + 新增 `code_context`。
  `search` 是**朴素 grep**（逐文件读全文、40 条上限、深度 8）⇒ 噪声大、信号密度低。

**建议**

1. 让 `code_context` 与 `search` **分工明确**：`search` 找字面，`code_context` 给结构（符号级）。
2. 下一步补 **AST 层**（tree-sitter 吸收，MIT）：命中行标**最内层作用域**（`fn/impl/struct`），
   component 命中定义名直接给定义行；缺包自动降级到现有三层。
3. 工件**分层输出**（与 Meta 的「知识文件按阶段加载」同构）：先给符号骨架，
   按需再展开正文（避免一次性灌满窗口）。

**落点**：`l2_perception/nt_core_code_search.rs`（AST 解析 + 作用域标注）、
`plugins/scripts/ops/nt_locate.py`（选择器侧同款 AST 定位）、agent 工具面。
**验收**：AST 命中返回定义行与最内层作用域；无 tree-sitter 环境自动降级且**降级可见**（不静默）。
**成本**：中（tree-sitter 依赖 + 解析缓存）。
**风险**：AST 依赖进仓会触发供应链审查 ⇒ 走既有依赖流程 + 许可记录（MIT）。

## 建议 4（P1）零读点清理优先于新增能力

**现状证据**

- `multi_agent/{aggregation,crew,delegation,graph_orch,role}`：**跨文件消费者 0**
  （只有 `coordinator` 有 2 处同文件命中）⇒ 整块「多 agent 能力」目前是**已建成未接线**。
- `nt_core_code_graph.rs` 曾存在且零消费者，**后被删除**（本窗 find 确认已不存在）
  ⇒ 仓内已有「删零读点」的先例，但**没有门**，同类问题会再长出来。
- 本批另有：`context_bundle`（已接线）、`multi_agent`（待接线）、
  `qm` 的 `scope 化隔离`、`hermes` 的 `unknown` 价态。

**建议**

1. 做一个**零消费者巡检**（读 `l0`–`l6` 的 `pub fn`/类型，统计跨文件引用数），
   输出**清单 + 处置建议**（接线 / 删 / 标 design-only），**别自动删**。
2. 处置口径沿用既有纪律：零消费者 + 无近期路线 ⇒ 删或标 design-only；**不许既不接线也不标**
   （那是最坏的形态：占位又无人认领）。
3. 每次吸收都把「命中已有节点但映射是否正确」当作必答项（本批已做：
   `graphify`/`qm`/`layerfs` 既有映射均已开码复核，`layerfs` 查出**证据不实**并已修）。

**落点**：`plugins/scripts/ops/nt_zero_consumer_audit.py`（新，只读）+ `TODO.yml` 处置条目。
**验收**：能对「造出来的零消费者模块」判红；输出里每条都带处置建议。
**成本**：小–中（脚本本身）；处置工作量另计。

## 建议 5（P2）许可与记录真值：作为**门**而不是**人肉检查**

**现状证据**

- 本批 37 源的许可分布极散：MIT 14、Apache-2.0 6、**ELv2 / LGPL-2.1 / CDDL-1.0 / AGPL-3.0 /
  GPL-3.0 / 专有 Enterprise License / 非 OSI 自定义（MIT+署名）/ LICENSE-UNVERIFIED** 各若干。
- 同一批里还查出**我方记录不实**两处（CAS 哈希算法、nt-locate 文档）⇒ 记录真值是**高频脆面**。
- 既有纪律已写死「raw 全文是唯一许可主路径」「未取到 ≠ 无许可」，但**靠人执行**。

**建议**

1. 把「许可核验」做成**可复跑脚本 + 台账**：raw 首行 + SPDX + 抄码边界三列，
   与 `docs/architecture/absorption-sources/LICENSES.md` 联动（新增仓自动追加待核行）。
2. 把「**文档声称 ⇒ 必须开码核实**」落成习惯性动作：本批两次抓到（CAS、nt-locate），
   第三次是子代理的 L4 AST 误报（我方无 AST ⇒ **子代理断言也可能是错的**，需双向核实）。
3. 量化声明一律 **PROSE-ONLY / CODE-ENFORCED** 二分（本批已用于 impeccable 的「61 条规则」）。

**落点**：`plugins/scripts/ops/nt_absorption_enrich.py`（已有 enrich 面，扩许可列）、
`docs/architecture/absorption-sources/LICENSES.md`。
**验收**：新增仓的许可行必须来自 raw 实测；台账里没有「未核实却当已核实」的行。
**成本**：小（扩现有脚本）。

---

## 迭代节奏建议（每轮吸收的固定动作）

| # | 动作 | 产出 | 防的是什么 |
|---|---|---|---|
| 1 | 抓源（零克隆）+ 查重 | 唯一仓表 + 「已吸收/已登记/首次」三分 | 重复吸收、映射漂移 |
| 2 | raw 许可核验 | 许可表（含非 OSI 与专有） | 抄了不能抄的码 |
| 3 | 机制开码（子代理并行，主 agent 抽验） | 四字段矩阵 + 证据指针 | 凭 README 猜机制（impeccable「61 条」即教训） |
| 4 | **查我方零读点** | 命中即接线（不新建模块） | 「已建成没人用」的假能力 |
| 5 | 落地 ≤2 项 + 定向测试 | 提交 + 可复跑命令 | 纸面吸收（无 R-P79 闭环） |
| 6 | 记 TODO（含 design-only 的触发条件） | TODO.yml | 下个窗口重复调研 |
| 7 | 写交接（含「我没做什么」） | handoff + attest | 假勾选、记录不实 |

**本批的自我评分**：第 4 步命中 2 项（`context_bundle` 已接线；`multi_agent` 待接线），
第 5 步完成 1 项接线 + 2 处记录不实修复，**第 1/2/3/6/7 步完成**；
**第 5 步的「≤2 项」上限被遵守**，但**全量回归未跑**（见交接件待办）⇒ 记为**未完成**而非「通过」。

## 建议 6（P0）吸收的**产能瓶颈在判定，不在取源**

**现状证据（本窗 37 源实测）**

| 环节 | 产出 | 投入产出比 |
|---|---|---|
| 取源（零克隆 + 许可 raw 核验） | 37 源全部有许可结论 | 高（自动化可行） |
| 查重 + 既有映射开码复核 | 9 个已深吸收仓中**查出 1 处记录不实**（layerfs/CAS）、1 处映射待补（graphify 的 INFERRED 档） | **高**（真实缺陷都在这层） |
| 同 session 接线 | **仅 1 项**（`code_context`，因为它是唯一"已建成且零消费者"的能力） | 1/37 |
| design-only 记账 | 12 项（各有触发条件） | 低（可延后） |

⇒ **再抓 50 个仓的边际收益，低于把「已建成未接线」清一遍。**
批次 22 的真正收获不是 37 个新条目，而是：1 条接线 + 2 处记录不实修复 +
1 个可量化的最大缺陷（技能契约 7% 执行率）+ 1 个可自动化的根因（备份按份数）。

**建议**：把每轮吸收的预算按「①查已有节点映射 ②接零消费者 ③新机制 design-only」
重新分配（如 4:4:2）；并在每轮收工时回答一句：**这一轮消灭了几个零读点？**
（答 0 ⇒ 本轮只增不减，下一轮只会更臃肿。）

## 附：与本批 TODO 的对应

| 建议 | TODO 条目 |
|---|---|
| 1 阶段模板 | `thin-orchestrator-phase-template` |
| 2 技能契约门 | `skill-contract-compliance-gate` |
| 3 AST 层 | `nt-locate-ast-layer` |
| 4 零读点清理 | `multi-agent-zero-consumer-cleanup` + `b22-zero-consumer-audit` |
| 5 许可台账自动化 | `b22-license-ledger-auto` |
| 其它缺口 | `qm-scope-isolation` / `hermes-unknown-price-state` / `b22-blocked-sources-recheck` |


## 证据

- 落点：plugins/skills/SKILL-SPEC.md:1
- 落点：plugins/scripts/ops/nt_skill_contract_audit.py:1
- 落点：plugins/scripts/ops/nt_locate.py:1
- 落点：plugins/scripts/ops/nt_zero_consumer_audit.py:1
- 落点：docs/architecture/absorption-sources/LICENSES.md:1
- 落点：plugins/scripts/ops/nt_absorption_enrich.py:1
- 参考 https://github.com/neo-trixs/NeoTrix

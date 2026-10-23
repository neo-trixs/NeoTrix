# 项目级审计 + 主流对标 + 后续进化核心建议（2026-10-23）

> 本文件是**平台仓 NeoTrix + 产品仓 nt-trade** 的联合审计与进化路线建议。
> 与上一份 `handoff-trade-manifest-sync-2026-10-23.md`（已完成 N6/N8/编译期清单同步）衔接：
> 那份是**贸易域 8 项任务的执行落地**，本份是**项目级「对标 — 查漏 — 建议 — 路线」**。
>
> 证据纪律（沿用 `GLOBAL-MAP-DEFECTS-2026-09-30.md`）：每条判断标 **【实测】**（来自门/工具输出）/ **【外部】**（带 URL）/ **【推理】**（未实证的推导）。**未实证的不写成结论。**

---

## 0. 审计范围与口径

- **平台仓**：`/Users/neo/Downloads/neotrix` —— 能力市场、执行器注册、调用图、治理、fake-signal、scaffold 诚实度。
- **产品仓**：`/Users/neo/Downloads/nt-trade` —— 42 节点外贸流程、B2B 贸易基准、负载实测、P1 缺口。
- **已落地的贸易 8 项**（前窗完成，本份不复做）：N3 对象草稿 / N2+N5 SLA+脱敏 / N7 应收台账 / N4 政策校验（✅）/ N6 周期与复盘（39/41/42 ✅）/ N8 否决式评审与归档（26 ✅）/ write-endpoints（设计）/ extension-as-client（设计）/ 编译期清单同步（`market.rs` 两行 `Executable` 已在磁盘、待文件主人提交）。
- **外部对标**：2026-10-23 检索 AutoGPT/OpenHands/MetaGPT/camel/Manus、Google A2A、Anthropic MCP、微软 Agent Framework/Magentic-One、金蝶 Lingee EAOS、ERPNext/Odoo/Cin7/Katana/Zoho/Shopify B2B/Alibaba。

---

## 1. 对标矩阵（能力差距，落到五个维度）

> 五维来自 `LINGEE-INSPIRED-EVOLUTION-ROADMAP.md` 的 Lingee 对标框架，已与内部账务（`GLOBAL-MAP-DEFECTS`、`DEBT-LEDGER`、`CAPABILITY-GAP`）对账。

### 1.1 平台能力维度（NeoTrix vs 主流 agent 框架/OS）

| 维度 | 主流参照（【外部】带 URL） | NeoTrix 现状（【实测】） | 差距 |
|---|---|---|---|
| 可调度的 agent 角色模型 | MetaGPT 的 `Role`/`Action` 结构化（`github.com/geekan/MetaGPT`）；Lingee 六维 Agent 定义 | 有 `ConsciousnessTree` 注意力，但 Agent 缺结构化六维定义（【实测】`LINGEE-INSPIRED-EVOLUTION-ROADMAP.md` 列此项为「Agent 缺乏结构化角色定义」） | 中：定义模型已有设计，未落地为数据/代码 |
| 多 agent 协作编排 | AutoGen（`github.com/microsoft/autogen`）GroupChat；camel 角色对话（`github.com/camel-ai/camel`）；Magentic-One 多专用 agent（`github.com/microsoft/autogen` tree main） | 有 spine/planner/dispatch，但「多 agent 协作」是单一意识核心驱动，无独立 worker 拓扑 | 中 |
| 跨进程/跨组织协议 | **Google A2A**（`github.com/google/A2A`，`google.github.io/A2A`，2025 正式发布）；**Anthropic MCP**（`modelcontextprotocol.io`，`github.com/modelcontextprotocol`） | 能力市场是**仓内静态清单**（`market.rs` + `market-manifest.json`），无跨进程发现/握手协议 | **高（最薄弱）** |
| 能力注册与发现 | Lingee Skill Registry + Agent Protocol；OpenHands 工具集动态装载（`github.com/All-Hands-AI/OpenHands`） | 三条贸易能力靠 `ensure_*_dispatcher` 各层自注册，但**市场无标准注册/发现 API**（【实测】`TODO.yml:trade-product-market-manifest-sync` 证据段） | 高 |
| 企业知识本体层 | Lingee ontology 随使用进化；`experience-tree` 跨会话记忆 | 记忆偏经验级，缺领域本体层（【实测】`LINGEE-INSPIRED-EVOLUTION-ROADMAP.md` 差距列） | 中 |
| 治理宪法引擎 | Lingee 多层纵深防御 + 治理规则形式化 | `nt_shield` 90+ 模块在，但治理规则未形式化为「宪法」（`executability` 判定仍是人工标签）（【实测】`DEBT-LEDGER` fake-signal 22 findings） | 中 |
| 调用图 / 验证可观测性 | RepoZero 用原仓库作 oracle 黑盒验证（`arXiv 2605.07122`）；RePro fingerprint 逐条可验证（`arXiv 2508.16671`） | **有符号索引无调用图**（【实测】`GLOBAL-MAP-DEFECTS-2026-09-30.md` 核心结论）；`check-executor-registry.sh` 只对账注册表，不追踪真实调用链 | **高** |
| 行为正确性验证 | ReproAgent 持久实现契约（`arXiv 2608.24291`，EMNLP 2026 Findings）；AgentXRay 静态功能等价 SFE（`arXiv 2602.05353`） | 「执行成功」即打点的纪律有了（`tree_dispatch` 执行成功后才打点），但**无输出等价验证**；scaffold 能力能跑通却没做实事（【实测】`foreign_trade_full_cycle` 17 段全注释占位） | 高 |

### 1.2 产品维度（nt-trade vs 成熟 B2B/ERP）

> 完整基准见 `nt-trade/docs/BENCHMARK.md`（2026-10-20 桌面基准，带 URL 与负载实测），此处只补「外部检索后需要**补强/修正**」的点。

- **身份与多租户**：基准已列 Bearer+角色=Yes、tenant=dedicated。外部对照 ERPNext 公司/角色/审计、Odoo 公司边界（`docs.frappe.io/erpnext`、`www.odoo.com/documentation`）⇒ 补强点：**phase-2 联系人/地址/价目表**已在基准「What we adopt」第 4 条，但 `BENCHMARK.md` 能力基线表仍标 No/Partial ⇒ 与路线漂移，需回填真实状态。
- **询价单（RFQ）作为一等对象**：Alibaba RFQ 工作流（外部）印证了 nt-trade `P1-GAPS-42-NODES` 节点 9/10/12/13「采购侧 RFQ 缺」是高优先级真实缺口，非过度设计 ⇒ **外部证据支持**把节点 9 提为 P0 序列。
- **审计轨迹**：ERPNext 把审计当产品特性；nt-trade 仅 `customer create` 有审计（【实测】`BENCHMARK.md §3 Audit trail=Partial`）⇒ 节点 16/19/25（报价审核/合同/签署）应补审计，已是 `N4` 政策的延伸。
- **可观测性**：基准 observability=Partial（JSON 日志+request id）。外部成熟产品（Odoo/ERPNext 云）给 metrics+traces+SLO ⇒ nt-trade k6 已能出 p95（【实测】36,594/s、p95 2.58ms，修连接池后），**差的是把 k6 做成 staging 常驻门 + Prometheus 指标**，不是再做一次基准。
- **文档/邮件/导入导出**：基准三项均为 No。外部 Cin7/Zoho 的 integration-hub 模式（idempotent sync）⇒ 与 nt-trade `N3` outbox 草稿方向一致，**扩展-as-client** 设计（`docs/architecture/absorption/EXTERNAL-EXTENSION-AS-CLIENT-2026-10-22.md`）应优先接邮件/对象存储，而非自建。

---

## 2. 查漏补缺清单（五个最薄弱的支柱）

### 2.1 调用图缺失 ——「有符号索引无调用图」【实测】

`GLOBAL-MAP-DEFECTS-2026-09-30.md` 已判定这是全域核心缺陷。`check-executor-registry.sh` 只把**编译期清单**与 `tree_dispatch.rs` 注册表对账，证明「id 被注册」，但**证明不了「被真实调用且产出非桩」**。

- **补法（已部分存在，需升级）**：`nt_topology.py` 生成的 `CODE-TOPOLOGY.md` 是生成物；应补一条**调用方计数门**——对每个 `NT-ACT/NT-MIND/NT-MEMORY` 能力，枚举真实生产调用点（`rg_reliable` 异源兜底，防本机 rg 静默返 0），零调用方即标 `DeclaredOnly`，与 `market.rs` 的 `executability` 对账。
- **外部对齐**：RepoZero 的「~40% 可执行代码仍通不过输出等价」（`arXiv 2605.07122`）⇒ 「能跑通」门槛太低，必须加**输出等价/fingerprint 级**验证（RePro `arXiv 2508.16671`）。

### 2.2 协议层（A2A / MCP）—— 仓内为零【外部】

- **A2A（Agent2Agent）**：Google 2025 发布，解决 agent 间任务委派、状态、认证（`github.com/google/A2A`）。NeoTrix 能力市场是静态清单，跨进程能力（如 `trade_product_queue` 跨到 nt-trade 进程）已有 `TRADE_API_URL/TOKEN` 手工接线，但**无标准协商/能力描述协议** ⇒ 应把 `market-manifest.json` 的 `input_schema_json` 直接对齐 A2A 的 AgentCard schema。
- **MCP**：`modelcontextprotocol.io` 已是工具/资源暴露事实标准。NeoTrix 的 tool 更适合走 MCP server 而非自造 HTTP 面（【实测】`BENCHMARK.md` 已承认 `/v1/capabilities/invoke`「只走了 CLI 面」⇒ HTTP 面证据缺口）。**建议**：贸易能力既有的 `input_schema_json` 同时生成 MCP tool manifest，复用同一份 schema。

### 2.3 能力注册与发现机制 —— 「市场无标准注册 API」【实测】

`LINGEE-INSPIRED-EVOLUTION-ROADMAP.md` 把 Skill Registry 列为进化方向。现状是各层 `ensure_*_dispatcher` 自注册，门靠字符串对账。

- **补法**：把 `market.rs` 的 `ManifestEntry` 作为**唯一真源**（已朝这个方向做了清单同步），新增 `register_capability(ManifestEntry)` 运行时注册 API + `discover_capabilities(filter)` 发现 API；消除「编译期清单 vs 运行期 JSON 漂移」（这正是 `trade-product-market-manifest-sync` 修的问题，根因是两份清单）。

### 2.4 企业知识本体层 —— 经验级记忆缺领域本体【推理+实测】

`experience-tree` 跨会话吸收已就位（【实测】近期 absorption 批次），但吸收的是**经验/教训**，不是**领域本体（如外贸 HS 编码、信用证条款、贸易术语 Incoterms）**。

- **补法**：`trade_product_spec` 已含 HS 8479.89/欧盟美国合规映射（【实测】`TODO.yml:trade-product-write-endpoints` 二进制级真证），应抽成**领域本体引擎**，让「42 节点」的合规/政策校验（N4）消费本体而非硬编码规则。外部：Lingee ontology 随使用进化是正路。

### 2.5 治理宪法引擎 —— 规则未形式化为宪法【实测】

`DEBT-LEDGER-2026-10-07` 的 `check-fake-signal` 22 findings + `foreign_trade_full_cycle` scaffold 诚实度问题，本质是**「声明≠能力」没有机器强制**。

- **补法**：把 `executability` 枚举的判定（DeclaredOnly/Scaffold/Executable）变成**门可证伪**的契约：每个 `Executable` 能力必须有一份非桩证据测试（沿用 `tree_dispatch`「执行成功后才打点」），否则门判红。**已做一半**：`check-executor-registry.sh` 已认「同 id 在其模块有 `ensure_*_dispatcher` 且被入口/serve/意识核心调用」为已接线；缺的是「执行后有非桩产出」这最后一跳。

---

## 3. 后续进化核心建议（落到 ADR / 路线）

> 七条，按「杠杆 × 可行性」排序。每条给：动作、判据（可机检）、外部依据。

### C1 · 把能力市场升级为「单一真源 + 运行时注册/发现 + A2A/MCP 双协议暴露」【高杠杆】
- **动作**：`ManifestEntry` 为唯一真源；删运行期 JSON 双份（已部分做于 `trade-product-market-manifest-sync`）；新增 `register/discover` API；同 schema 生成 MCP tool manifest 与 A2A AgentCard。
- **判据**：`check-executor-registry.sh` 改为「零漂移」（编译期==运行期==MCP==A2A 四份同源）；新增 `check-a2a-mcp-manifest.sh`。
- **外部**：`github.com/google/A2A`、`modelcontextprotocol.io`。

### C2 · 建调用图门，替代「注册即接线」【高杠杆，治本】
- **动作**：`nt_topology.py` 扩展为调用方计数；零调用方 ⇒ `DeclaredOnly`；scaffold 能力须显式标注（已诚实标注 `foreign_trade_full_cycle`）。
- **判据**：门 `check-callgraph-coverage.sh` 输出「每个能力的调用方数」，零调用方红灯。
- **外部**：RepoZero `arXiv 2605.07122`（~40% 可执行仍不通等价）⇒ 验证要下沉到输出。

### C3 · 输出等价验证（fingerprint 级）替代「执行成功」【高杠杆，治本】
- **动作**：对纯函数型能力（如 `trade_production_logistics` 的 ISO 2859-1 AQL 抽样），把 RePro fingerprint 落为可执行断言；对端到端能力，用 ReproAgent 持久实现契约投影为文件级契约。
- **判据**：每个 `Executable` 能力附 `verify_*.rs` 非桩证据测试，门红即退回 `DeclaredOnly`。
- **外部**：RePro `arXiv 2508.16671`、ReproAgent `arXiv 2608.24291`、AgentXRay SFE `arXiv 2602.05353`。

### C4 · 治理宪法引擎形式化【中杠杆】
- **动作**：把 `executability` 判定、`nt_shield` 规则、`N4` 政策校验收敛为一份可机检的「宪法」ADR（`ADR-GOVERNANCE-CONSTITUTION-2026-10-23`）。
- **判据**：`check-fake-signal` 从「扫描告警」升级为「契约断言」，fake-signal 22 findings 归零。
- **外部**：Lingee EAOS 治理形式化（`LINGEE-INSPIRED-EVOLUTION-ROADMAP.md`）。

### C5 · 领域本体引擎（外贸先行）【中杠杆】
- **动作**：把 `trade_product_spec` 的 HS/合规映射抽为本体层，`N4` 政策校验与 42 节点合规消费它。
- **判据**：`trade_product_spec` 的 4 条风险规则 + 欧盟/美国映射改为本体查询，新增本体覆盖测试。
- **推理**：Lingee ontology 随用进化；当前硬编码会随市场增加而腐化。

### C6 · nt-trade 把「节点 9（RFQ）」提为 P0，并补审计轨迹【中杠杆，产品侧】
- **动作**：节点 9/10/12/13（采购侧 RFQ 全缺）按 `P1-GAPS-42-NODES` 设计实现；报价审核/合同/签署补审计（延 N4）。
- **判据**：`BENCHMARK.md` 能力基线表回填真实状态（RFQ/审计从 Partial→Yes），与 ROADMAP 对齐。
- **外部**：Alibaba RFQ 工作流印证「询价→报价→谈判→订单」是自然销售路径。

### C7 · 可观测性从 Partial 到 SLO【低杠杆，产品侧】
- **动作**：k6 接 staging 常驻门（独立发生器主机），接 Prometheus + 仪表盘；`/metrics` 暴露。
- **判据**：k6 独立主机复跑 p95<300ms 且记录 CPU/RSS/DB 体积；`BENCHMARK.md` observability=Partial→Yes。
- **实测**：本地修连接池后 p95 2.58ms/36,594s，但同机干扰 ⇒ 必须独立主机复跑才作数。

---

## 4. 完整进化迭代路线（todos，分层可排入 TODO.yml）

> 按项目纪律（`TODO.yml` 是唯一任务数据源、`nt_molt.py --check` 校验），本路线先落为**路线文档**；标 ⚑ 的应在 G0 决策后/下一蜕皮周期**提升为 TODO.yml 条目**。每条带 `needs`（依赖）与 `effort`（工天/量级）。

### 路线 A — 平台协议与可验证性（C1/C2/C3，最高杠杆）

| id | 任务 | needs | effort | 外部依据 |
|---|---|---|---|---|
| A1 ⚑ | 能力市场单一真源：删运行期 JSON 双份，仅留 `market.rs` | `trade-product-market-manifest-sync`（已完成） | 3 | — |
| A2 ⚑ | `register/discover` 运行时 API | A1 | 5 | A2A `github.com/google/A2A` |
| A3 ⚑ | 同 schema 生成 MCP tool manifest + A2A AgentCard | A1 | 3 | `modelcontextprotocol.io` |
| A4 ⚑ | 调用图门 `check-callgraph-coverage.sh`（零调用方=DeclaredOnly） | `nt_topology.py` | 5 | RepoZero `arXiv 2605.07122` |
| A5 ⚑ | fingerprint 验证：纯函数能力附 `verify_*.rs` | A4 | 8 | RePro `arXiv 2508.16671` |
| A6 ⚑ | scaffold 能力补齐 10 处 `run_phase`（先接线后实现） | `TODO.yml:trade-product-full-cycle-17-stages` | 10 | 【实测】run_phase 只接 7 段 |

### 路线 B — 治理与本体（C4/C5）

| id | 任务 | needs | effort | 外部依据 |
|---|---|---|---|---|
| B1 ⚑ | `ADR-GOVERNANCE-CONSTITUTION-2026-10-23`：executability 判定形式化 | `check-fake-signal` | 3 | Lingee EAOS |
| B2 ⚑ | `check-fake-signal` 升级为契约断言，22 findings 归零 | B1 | 5 | 【实测】DEBT-LEDGER |
| B3 ⚑ | 领域本体引擎（抽 `trade_product_spec` 的 HS/合规） | `trade_product_spec` 已落地 | 5 | Lingee ontology |
| B4 ⚑ | `N4` 政策校验改为消费本体 | B3 | 3 | 【推理】 |

### 路线 C — 产品成熟度（C6/C7，nt-trade）

| id | 任务 | needs | effort | 外部依据 |
|---|---|---|---|---|
| C1p ⚑ | 节点 9 RFQ 对象+状态机+端点（提 P0） | `N3`/`N2` | 3.5 | Alibaba RFQ |
| C2p ⚑ | 节点 10/12/13（审核/回执/成本确认）随 9 | C1p | 5.5 | — |
| C3p ⚑ | 报价审核/合同/签署补审计轨迹 | `N4` | 3 | ERPNext 审计 |
| C4p ⚑ | k6 接 staging 常驻门 + Prometheus `/metrics` | k6 脚本已存在 | 3 | Odoo/ERPNext 云 SLO |
| C5p ⚑ | 节点 17 发送报价（`QuoteStatus::Sent`+outbox） | `N3`/`N1` | 2 | 【实测】P1-GAPS 节点 17 |
| C6p ⚑ | 节点 21 否决式评审（已设计 N8，待产品化） | `N4` | 2.5 | 【实测】P1-GAPS 节点 21 |

### 不自动排期的（需用户拍板 / ≥2 周量级）

- **G0 决策 Q1–Q7**（`TODO.yml:trade-product-g0-decisions`）：试点客户/目标市场/定价/数据驻留/密钥托管/首发范围/内嵌域处置 ⇒ **改产品形态，拍板前不写死代码**。
- **多 agent worker 拓扑**（路线 1.1「协作编排」中档差距）：≥2 周，需要时再做，留在 `LINGEE-INSPIRED-EVOLUTION-ROADMAP.md` 不占 TODO.yml。
- **17 阶段业务逻辑**（A6）：先补 10 处 `run_phase` 接线，再接已有执行器；scaffold 标签保持诚实不谎报。

---

## 5. 与 42 节点外部对照（每节点完善——检索后修正）

> 基于 `P1-GAPS-42-NODES` 14 个「缺」节点 + 11 个「部分」节点，结合外部检索给出方向修正：

- **节点 9/10/12/13（采购侧 RFQ）**：外部 Alibaba RFQ 工作流印证这是**自然销售路径的一等对象**，非过度设计 ⇒ 提 P0。
- **节点 14（加利润报价，利润≥10%）**：Odoo/ERPNext 的 margin 保护是产品特性 ⇒ `N4` 政策校验的「利润率下限」应消费**成本字段**（当前 quotes 无成本列，SKU 分档尚做不到 ⇒ 需先补成本列，属数据模型债）。
- **节点 17（发送报价）**：成熟产品（Shopify B2B 价目表/报价）把「发送」当状态机一等态 ⇒ `QuoteStatus::Sent` 应进核心状态机，不只是 outbox 草稿。
- **节点 21（否决式评审）**：N8 设计已就位（任一否决⇒409 阻断 sign）⇒ 直接产品化，外部 ERPNext 的「多级审批」是同构需求。
- **节点 27/38（客户侧应收/回款台账）**：ERPNext 的应收/应付是财务中枢 ⇒ N7 台账对象方向对，差「客户到账确认动作」（节点 37 部分）。
- **节点 39/41/42（周期关怀/部门反馈）**：外部产品（Zoho/ERPNext）把「周期任务」「满意度」当工作流引擎能力 ⇒ 需新建周期任务对象（节点 39 缺），非塞进 checklist。

---

## 6. 本窗未做 / 留待归属（收工边界）

- `market.rs` 两行 `Executable` 改动**已在磁盘**（前窗执行），但本仓主树有 70+ 文件被他窗改动（`dispatch.rs`/`spine.rs`/`planner.rs`/`market.rs` 等）⇒ **按共享工作树纪律不提交**，留文件主人用 `nt_commit_safe.sh` 走临时索引提交（见 `handoff-trade-manifest-sync-2026-10-23.md` 的提交边界）。
- `TODO.yml` 已被他窗改到 2801+ 行 ⇒ 本路线**不直改 TODO.yml**，先落本路线文档，⚑ 条目待下一蜕皮周期由 `nt_molt.py` 提升。
- G0 七问需用户拍板 ⇒ 见 `TODO.yml:trade-product-g0-decisions`，本文件只给「改产品形态」的预警，不替用户裁定。
- 17 阶段业务逻辑 / 多 agent 拓扑属长周期项，按纪律留路线文档不占 TODO.yml。

## 7. 外部资料出处（检索 2026-10-23）

- RepoZero `arXiv:2605.07122` — https://arxiv.org/abs/2605.07122
- RePro `arXiv:2508.16671` — https://arxiv.org/abs/2508.16671
- ReproAgent `arXiv:2608.24291`（EMNLP 2026 Findings）— https://arxiv.org/abs/2608.24291
- AgentXRay `arXiv:2602.05353` — https://arxiv.org/abs/2602.05353
- Google A2A Protocol — https://github.com/google/A2A · https://google.github.io/A2A
- Anthropic MCP — https://modelcontextprotocol.io · https://github.com/modelcontextprotocol
- Microsoft AutoGen / Magentic-One — https://github.com/microsoft/autogen
- OpenHands — https://github.com/All-Hands-AI/OpenHands
- MetaGPT — https://github.com/geekan/MetaGPT
- camel-ai — https://github.com/camel-ai/camel
- Manus — https://manus.im
- ERPNext — https://docs.frappe.io/erpnext
- Odoo — https://www.odoo.com/documentation
- Alibaba.com RFQ — https://www.alibaba.com
- Shopify B2B — https://help.shopify.com/en/manual/b2b
- 金蝶 Lingee EAOS — 见 `docs/architecture/misc/misc/LINGEE-INSPIRED-EVOLUTION-ROADMAP.md`

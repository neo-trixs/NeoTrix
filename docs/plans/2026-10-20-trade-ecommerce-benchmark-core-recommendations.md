# 外贸电商系统 · 外部成熟产品对标与进化/缺陷修复核心建议

> **基线**：`docs/plans/2026-10-17-trade-procurement-evolution-roadmap.md`（开源对标 9 项 + P0–P4 路线）。
> **本件增量**（不重复该件）：① 对标**商业成熟产品**（Shopify/Global-e、Alibaba.com、Zonos/Avalara、SAP GTS/Descartes、Odoo、富通天下/孚盟/小满、Airwallex）；② 仓内**代码级**缺陷取证（file:line）；③ 把「进化」与「迭代缺陷修复」拆开排序，先地基后楼层。

status: plan
date: 2026-10-20
owner: 贸易/采购域（跨窗）
scope: `neotrix-core/src/l1_action/nt_act/nt_act_trade/**` · `neotrix-core/src/l1_action/nt_io/nt_io_web/**` · `crates/neotrix-neobot/src/nt_trade_*`

---

## 0. 结论摘要（按「先地基后楼层」排序）

| # | 建议 | 为什么现在做 | 验收判据 |
|---|---|---|---|
| 1 | **金额换整数分**（D1） | 现有金额全走 `f64` + SQLite `REAL`，任何对账/毛利/退税都会漂移；越晚迁移越贵 | 金额字段无 `f64`；`0.1+0.2` 类 property test；两套账对账差异 = 0 |
| 2 | **汇率快照 + 本位币**（D2） | 外贸每单至少两种币；现在 `currency` 只是字符串，无汇率、无本位币金额 | 报价/订单/收付款各存 `rate`+`quoted_at`+`base_amount`；退款用原汇率 |
| 3 | **写路径事务 + 幂等**（D3/D4） | 已实测：收货**先写 PO 再写库存**，无事务；库存失败 ⇒ PO 已收货（可重试 ⇒ 重复入库） | 每用例单事务；`Idempotency-Key` 重放返回同结果；并发 20 写 0 locked |
| 4 | **报价→PI 生命周期**（E1） | 现有 `Quote` 只有 `validity_days` 与询价 `round`，无版本冻结、无审批/折扣策略；对标产品的报价是可审计单据 | 报价版本不可变；过期拒转单；折扣超阈值走审批 |
| 5 | **落地成本/HS/Incoterms 计算器**（E3） | 现有 HS 只是字段、Incoterms 枚举不完整（6+Other）且无规则表，**无计算**；DDP 报价是外贸成交前提 | 给定 HS+目的国+货值 → duty+VAT+freight+fees；DDP/DAP 差异可解释 |
| 6 | **合规筛查 fail-closed**（E5） | 现有链路无制裁/出口管制筛查；外贸系统这是「一票否决」能力，不是加分项 | 客户/供应商/最终用户命中 SPL ⇒ 阻断 + 审计；误报可人工放行且留痕 |
| 7 | **三单匹配**（D5） | PO 有收货，但无「发票」实体与三方匹配；付款可先于收货 | 未收货不能付款；差异走 Exception 审批（Odoo 同语义） |
| 8 | **库存台账化**（D7） | 现在 `trade_inventory` 只有余额，无流水/预留；并发收货/发货会丢更新 | 库存 = `Σledger`；预留/释放；并发余额一致 |

> 一句话：**先把「钱、账、库、合规」四条地基打平（D1–D7），再谈 AI 采购与自驱动（P1–P4 已有规划）**。否则智能化只会把误差放大。

---

## 1. 现状（代码级取证）

### 1.1 已有能力（不是从零）

| 面 | 证据 |
|---|---|
| 领域模块 16+ | `nt_act_trade/`：inquiry / purchase_order / purchase / supplier_mgmt / supplier_onboarding / inventory / documents / ledger / audit / crm / email / dashboard / pipeline / store / finance_compliance / event_bus |
| 单测密度 | `nt_act_trade` 内 `#[test]` **665** 处 |
| Schema V1–V10 | `nt_trade_store.rs:65+`：customers/deals/shipments/payments/PR/**PO**/**inquiries+quotes**/**inventory**/**orders**/onboarding/**audit_log** |
| PO 状态机 | `Draft→Sent→Confirmed→PartiallyReceived→Received/Cancelled`，终态拒收、部分收货（`nt_trade_purchase_order.rs:19+`） |
| 询价多轮 | `round` 字段 + `start_new_round()`（`nt_trade_inquiry.rs:93/251`） |
| 单证引擎 | 类型/状态/模板/单证集（`nt_trade_documents.rs:21+`，含 `hs_code` 字段 197/257） |
| 金融合规 | 合同审查、付款凭证、LC 审单、风险旗标（`finance_compliance.rs:17+`，含 `incoterms` 字符串 683）；报价侧 `TradeTerms` 枚举 **6+`Other(String)`**（`unified_types.rs:430`，缺 FAS/CPT/CIP/DAP/DPU） |
| 审计链 | `append_audit` + `prev_hash/hash`（`nt_trade_store.rs:1491+`）；handler 层 `audit_or_warn` **39** 处接线（`api.rs:2893+`） |
| 鉴权 | core HTTP `auth_middleware` Bearer（`nt_io_web/server.rs:261`）；网关 Bearer 可选（`nt_gateway/mod.rs:51/66`） |
| 事件幂等语义 | `idempotency_key` 已在 event_bus（`event_bus.rs:285`），**但 HTTP 层未接** |

### 1.2 已验证的缺陷/风险（本窗实测，非推演）

| ID | 缺陷 | 证据 | 后果 |
|---|---|---|---|
| D1 | 金额用 `f64`；SQLite 存 `REAL` | `nt_trade_store.rs:80/91/126/142/213`（`REAL`）；`data_model.rs:265/331`（`total_amount: f64`） | 尾差、对账不平、退税金额不可复现 |
| D2 | 无汇率/本位币 | `currency: String`（`nt_trade_inquiry.rs:78/99/154`、`nt_trade_purchase_order.rs:86/107`）；全仓 trade 无 `fx_rate` 生产字段 | 多币种报表失真；退款/结算汇损不可归因 |
| D3 | 多写路径无事务 | `nt_trade_store.rs:1190` 先 `upsert_purchase_order`，`:1192-1200` 再 `add_inventory_stock(...)?`（失败仅返回 Err，PO 已落库；注释自认「调用方可重试」，但重试会再次收货） | 部分提交；重试 ⇒ 重复入库 |
| D4 | HTTP 写接口无幂等 | `api.rs` 无 `Idempotency` 命中；trade 路由无该头 | 网络重试/双击 ⇒ 重复 PO、重复付款 |
| D5 | 无发票实体/三单匹配 | schema V1–V10 无 vendor_invoice；`purchase_order` 收货与付款无匹配约束 | 可先付款后收货；差异无审批 |
| D6 | 审计存在但失败不阻断 | `audit_or_warn` 语义=「审计失败只告警不改判」（`api.rs:2895` 注释） | 审计链可静默缺口（需 outbox/重试） |
| D7 | 库存只有余额、无流水/预留 | `trade_inventory` 仅 `current_stock`（`nt_trade_store.rs:207+`）；`InventoryEngine` 为内存计算（`nt_trade_inventory.rs:71`） | 并发丢更新；无「已分配/在途」；无追溯 |
| D8 | 分析口径缺时间 | `days_in_stage: 0 // TODO`（`nt_trade_pipeline.rs:443`） | 泳道/OTIF/DSO 不可算 |

---

## 2. 外部成熟产品对标矩阵（商业产品，非开源仓）

| 产品/品类 | 关键能力（取证） | 可迁移判据 | 不迁移 |
|---|---|---|---|
| **Shopify Managed Markets + Global-e** [1] | DDP 为主；HS 自动分配并按目的国调整；**结账税额保证**（差额平台承担）；本地币/本地支付；退款 30 天锁定原汇率；地址校验 + 欺诈保护；MoR 承担税务登记 | ① 报价即锁定「落地成本 + 汇率」；② 税额保证用「多退少不补」的产品化表达；③ 退款用原汇率 | 不自建 MoR/税务登记（合规主体不在此） |
| **Alibaba.com（RFQ + Trade Assurance）** [2][3] | 买家发 RFQ → 卖家投标；Trade Assurance 托管式保障（支付、发货、售后）；订单保护 | ① RFQ→多轮报价→授标（本仓 `round` 已有，补「授标理由」）；② 资金托管语义可先做「里程碑 + 证据链」 | 不做平台级担保/仲裁 |
| **Zonos / Avalara Cross-Border** [4][5] | Landed Cost API：HS 归类 + duty/VAT/fees + de minimis；217 国家/地区、150+ 币种；HS 分类托管 | ① 计算器接口化（可替换供应商）；② HS 6 位 + 目的国扩展位；③ 税率/门槛**带版本与时点** | 不自建全球税率库（外接或人工复核） |
| **SAP GTS / Descartes** [6][7] | SPL（制裁名单）筛查、进出口管理、许可证、实时合规检查；190+/200+ 名单；重筛与审计轨迹 | ① 客户/供应商/最终用户三面筛查；② fail-closed + 人工放行留痕；③ 定期重筛（名单会变） | 不接全量许可证管理（按需） |
| **Odoo Purchase** [8] | Control Policy（按订单/按收货开票）；**三单匹配**（PO+收货+供应商账单）；`Should Be Paid` = Yes/No/**Exception**；差异不静默 | ① 付款前强制三单匹配；② 差异进 Exception 审批而非报错；③ 部分收货只按已收数量开票 | 不搬其会计科目体系 |
| **Salesforce Revenue Cloud CPQ** [16] | 报价生成 + 版本；**折扣阈值/毛利下限触发审批链**（多级升级）；引导式销售；报价模板/文档生成 | ① 报价版本不可变；② 审批链按「折扣/毛利/金额」可配置；③ 未审批不得发送/打印 | 不搬其对象模型与许可模型 |
| **NetSuite OneWorld** [17] | 190+ 币种、汇率与重估、合并报表；多币种销售订单/落地成本 | ① 每笔交易存汇率时点；② 期末重估（汇兑损益）；③ 原币+本位币双列报表 | 不做集团合并/多法人账套（超范围） |
| **富通天下 / 孚盟 / 小满 OKKI** [9][10][11] | 产品→报价→订单→采购→出运→报关→结汇全流程；**审批路线/折扣策略**（PaaS 版：审批通过才允许打印/发报价）；CRM+ERP 一体 | ① 报价单打印/发送前必须过审批（可配置路线）；② 单证与订单同源；③ 客户 360（邮件+订单+回款） | 不追其「大而全」模块数 |
| **Airwallex（多币种账户）** [12] | 本地收款账户、多币种余额、换汇、批量付款（200 收款人） | 做「收款单 + 核销 + 汇兑损益」，账户能力外接 | 不自建银行/清算 |
| **Incoterms 2020（ICC）** [13] | 11 条规则；DDP 卖方承担进口清关与关税，DAP 不承担 | 补全 11 条枚举（当前 6+Other）+ 规则表（谁付运费/保险/关税/风险转移点）；`Other` 收敛为受控扩展 | — |
| **WCO HS** [14] | 6 位国际标准、5000+ 商品组、200+ 经济体、覆盖 98% 贸易、每 5–6 年修订 | HS 字段校验（6 位）+ 版本号（HS2022/2028）+ 目的国扩展位 | 不做归类裁定（人工/第三方） |
| **EU IOSS** [15] | ≤€150 B2C 进口 VAT 一站式；平台可 deemed supplier；记录保存义务 | B2C 轨道才启用；B2B 走 DDP/DAP + 目的国 VAT | 现阶段不做 B2C 全量税务 |

---

## 3. 差距分析（按闭环，不按模块）

| 闭环 | 现有 | 缺口 | 对标 |
|---|---|---|---|
| 询盘→报价 | 询价+多轮报价+有效期天数；`TradeTerms` 6+Other | 报价**版本冻结**、审批/折扣、Incoterms 补全（缺 FAS/CPT/CIP/DAP/DPU）、落地成本 | 富通天下审批路线；Shopify 税额保证 |
| 报价→订单/PI | Quote/Order 模型 + 单证引擎 | PI 与订单/采购/出运的**同一单据链**；变更留痕 | XeFlow PI 生命周期 |
| 订单→采购/生产 | PR→PO→收货（部分） | 生产/QC 节点、异常、OTIF | 富通天下 出运/报关；CrossBorder 履约 |
| 出运→单证 | 单证类型/模板 + HS 字段 | 单证与 HS/Incoterms/订单金额**一致性校验**；原产地证 | 报关/结汇全流程 |
| 收付款 | payments + LC 审单 + 付款凭证 | 三单匹配、汇兑损益、AR/DSO、核销 | Odoo 三单匹配；Airwallex 多币种 |
| 合规 | 合同审查/风险旗标 | SPL/出口管制/双重用途、原产地规则、IOSS/de minimis | SAP GTS/Descartes |
| 库存 | 余额表 + 补货建议 | 流水/预留/在途/批次；并发一致性 | Odoo/NetSuite |

---

## 4. 进化建议（E1–E6）

### E1 报价→PI 生命周期（P0，2–3 周）
- 报价版本：`quote_version` 自增 + 不可变快照；`valid_until`（由 `validity_days` 计算并固化）。
- `Incoterm` 补全 11 条 + 规则表（运费/保险/关税/风险点），`Other(String)` 收敛为受控扩展；`payment_terms` 结构化（T/T 30/70、L/C at sight…）。
- 审批：折扣/毛利低于阈值 ⇒ 审批通过前禁止「发送/打印」报价（对标富通天下 PaaS 的审批路线）。
- **验收**：改价生成新版本（旧版本可查）；过期报价转单被拒；折扣 5% 触发审批；审批拒绝后发送按钮不可用。

### E2 履约中台（P0/P1，3–4 周）
- 统一状态机：`Quoted → PI → Ordered → InProduction/Procured → QC → Shipped → Documents → Paid → Closed`，每跳带时间戳与责任人。
- 部分履约：PO 部分收货已有；补「部分出运」「部分收款」；异常事件（短装/破损/滞港）独立实体。
- **验收**：一张订单可多次出运/收款；OTIF 可按订单汇总；异常挂起后可恢复。

### E3 落地成本与 HS/Incoterms（P1，2–4 周）
- `LandedCost` 计算器：`goods + freight + insurance + duty + import_vat + fees`；按 `Incoterm` 决定买卖方分摊。
- HS：6 位强校验 + `hs_version`（2022/2028）+ 目的国扩展位；de minimis/IOSS 仅 B2C 轨道。
- 供应商可替换：先做 trait + 本地规则表，再接 Zonos/Avalara 类 API。
- **验收**：DDP/DAP 两种报价差额可解释到分；HS 非法（非 6 位）拒绝保存；税率变更带生效时间。

### E4 资金与对账（P1，2–3 周）
- 每笔金额：`currency` + `fx_rate` + `fx_quoted_at` + `base_amount`（本位币）；退款用原汇率。
- 收款单/付款单 → 核销（订单/发票）→ AR/AP aging → DSO；汇兑损益单列。
- LC 审单：把 `finance_compliance` 的软条款/不符点扩成 UCP600 检查清单（可配置）。
- **验收**：一单多币种收付款可轧平；退款汇损可归因；DSO 与明细一致。

### E5 合规筛查 fail-closed（P1，1–2 周）
- 筛查对象：客户、供应商、收货人/最终用户、银行；名单：OFAC/EU/UN/UK/BIS（可外接）。
- 命中 ⇒ 写操作阻断；人工放行需理由 + 双人复核 + 审计；定期重筛（名单更新触发）。
- **验收**：命中即 403 且无业务落库；放行留痕可查；重筛任务有 SLA。

### E6 智能与差异化（P2，沿用既有 P1-1–P1-4）
- 先补 D1–D7 数据质量，再做：供应商比价、补货建议（EOQ/日销）、异常检测、报价毛利建议。
- 复用现有 evolution engine + MCP；**不做**「AI 直接改金额/绕过审批」。
- **验收**：建议可回放（输入/规则/版本）；人工采纳率与误差可统计。

---

## 5. 迭代缺陷修复（D1–D8，按「风险 × 成本」排序）

### D1 金额整数化（P0，最高优先）
- **修法**：schema 增 `*_minor INTEGER` + `currency_exponent INTEGER`；双写迁移（V11）；读路径统一 `Money` 类型；禁止 `f64` 入账。
- **迁移**：旧 `REAL` 保留只读一版；对账脚本比对 `REAL` vs `minor`；差异 >0 即停。
- **验收**：`0.1+0.2`、`1.005` 四舍五入、分币种 exponent（JPY=0/KRW=0）property test；迁移后对账 0 差异。

### D2 汇率快照（P0，紧随 D1）
- **修法**：`fx_rate`（`i64` 微单位或 decimal 字符串）+ `fx_source` + `fx_quoted_at`；报价/订单/收付款各存快照；报表同时出原币与本位币。
- **验收**：汇率变更不影响已报价单；退款按原快照；汇兑损益可汇总。

### D3 事务与并发（P0）
- **修法**：`receive_purchase_order` 的「PO 更新 + 库存入库」包进单事务（审计在 handler 层 `audit_or_warn`，按 P3-3「审计失败不改判」不入本事务）；`add_inventory_stock` 失败即回滚；`busy_timeout` + `BEGIN IMMEDIATE`。
- **验收**：注入库存失败 ⇒ PO 未收货（回滚）；并发 20 次收货余额一致；`database is locked` 归零。
- **状态（2026-10-20 本窗）**：代码已落（单事务 + 连接级 helper + 回滚单测），**验证待构建窗口**；⛔ 未跑绿前按计划件读。证据见交接 §24.4/§24.5。

### D4 幂等（P0）
- **修法**：写接口收 `Idempotency-Key`，落 `idempotency_keys(key, request_hash, response_json, created_at)`；同 key 同 hash 返回缓存响应，不同 hash 拒绝。
- **验收**：双击/重放返回同响应且只落一单；过期 key 可清理。

### D5 三单匹配（P1）
- **修法**：`vendor_invoice` 实体；`match(po, receipts, invoice)`；差异 → `Exception` 审批；未匹配禁止付款。
- **验收**：未收货付款被拒；数量/金额差异进 Exception；部分收货按已收数量开票（Odoo 语义）。

### D6 审计可靠性（P1）
- **修法**：`audit_or_warn` 改「本地 outbox + 重试」；审计写失败进入待重试队列并可告警；覆盖清单纳入门（每个 trade 写端点至少 1 条审计用例）。
- **验收**：注入审计失败 ⇒ 业务成功但 outbox 有记录、重试后链补齐；覆盖率门红/绿可复现。

### D7 库存台账（P1）
- **修法**：`stock_ledger(id, product_id, delta, reason, ref_type, ref_id, ts)`；余额 = 汇总；`reserve/release` 单列；迁移从 `current_stock` 生成期初。
- **验收**：余额 = Σledger（property test）；并发收/发一致；预留不超可用。

### D8 分析口径（P2）
- **修法**：状态迁移表 `state_transitions(entity, from, to, ts, actor)`；`days_in_stage` 由迁移计算；OTIF/DSO/毛利按订单/SKU/客户。
- **验收**：看板数字与明细可对账；跨时区按 UTC 存、按报表时区出。
- **状态（2026-10-20 本窗）**：`days_in_stage` 已改为按 `stage_history` 计算（新增 `pipeline_view_at(now)` 注入时钟 + 单测）；完整 `state_transitions` 表仍待 P2。验证待构建窗口。

---

## 6. 反范围（明确不做，防「大而全」）

1. **不自建银行/收款通道**：账户与换汇用 Airwallex/PingPong 等；本仓只做收款单/核销/损益。
2. **不自建全球 HS/税率库**：规则表 + 外部 API + 人工复核；HS 归类裁定不进入自动化承诺。
3. **不做 MoR/税务登记**：B2B 走 DDP/DAP 由买卖双方约定；B2C 的 IOSS 后置。
4. **不在 D1 前做报表/对账/AI 定价**：地基未平，指标只会更精确地错。
5. **不做全量多平台 B2C 同步**：先把 B2B 闭环（报价→PI→履约→收汇）做穿；平台适配器（`data_pipeline/extractors`）保持实验态。

---

## 7. 排期（与 2026-10-17 路线图对齐）

| 批次 | 内容 | 对应既有阶段 | 预估 | 出口判据 |
|---|---|---|---|---|
| 批 A（地基） | D1 金额整数 + D2 汇率 + D3 事务 + D4 幂等 | P0 前置（新增） | 1.5–2 周 | 对账 0 差异；并发/幂等测试绿 |
| 批 B（单据） | E1 报价版本/审批 + D5 三单匹配 | P0 | 2–3 周 | 过期拒转单；未收货不付款 |
| 批 C（履约） | E2 履约中台 + D7 库存台账 + D8 指标 | P0/P1 | 3–4 周 | 部分出运/收款；余额=ledger |
| 批 D（合规） | E3 落地成本 + E5 筛查 + D6 审计可靠性 | P1 | 3–4 周 | DDP 可解释；命中阻断 |
| 批 E（资金） | E4 多币种对账 + LC 检查清单 | P1 | 2–3 周 | 多币种轧平；DSO 一致 |
| 批 F（智能） | E6 比价/补货/异常（复用 evolution+MCP） | P1/P2 | 持续 | 建议可回放；不越权 |

> 与旧路线的差异：旧 P0 直接做「询价报价 + PO 状态机 + 看板」，本件把 **D1–D4 地基**提到最前——因为 PO/询价/库存都已在账，缺的不是功能数量，而是金额与写入的**正确性**。

---

## 8. 引用与取证深度

| # | 来源 | URL | 取证深度 |
|---|---|---|---|
| 1 | Shopify Managed Markets（DDP/HS/税额保证/退款汇率） | https://help.shopify.com/en/manual/international/managed-markets/overview | **已抓全文** |
| 2 | Alibaba Trade Assurance | https://tradeassurance.alibaba.com/ | 检索摘要 |
| 3 | Alibaba RFQ 流程 | https://buyer.alibaba.com/page/HowItWorks/Page.html | 检索摘要 |
| 4 | Zonos Landed Cost API | https://zonos.com/docs/supply-chain/landed-cost | 检索摘要 |
| 5 | Avalara AvaTax Cross-Border | https://www.avalara.com/us/en/products/global-commerce-offerings/avatax-cross-border.html | 检索摘要 |
| 6 | SAP GTS（SPL/海关/进出口） | https://www.sap.com/products/financial-management/global-trade-management.html | 检索摘要 |
| 7 | Descartes Export Compliance | https://www.descartes.com/solutions/global-trade-intelligence/export-compliance | 检索摘要 |
| 8 | Odoo 19 Control Policies（三单匹配） | https://www.odoo.com/documentation/19.0/applications/inventory_and_mrp/purchase/manage_deals/control_bills.html | **已抓全文** |
| 9 | 富通天下（全流程/审批路线） | https://sitehd.joinf.com/ · https://www.joinf.com/news-center/news-detail/1281-001.html | 检索摘要 |
| 10 | 孚盟外贸 ERP | https://www.fumasoft.com/ERP.html | 检索摘要 |
| 11 | 小满 OKKI / 外贸软件选型 | https://www.xiaoman.cn/article/979.html | 检索摘要 |
| 12 | Airwallex 多币种账户 | https://www.airwallex.com/cn/blog/foreign-trade-payment-platform-guide | 检索摘要 |
| 13 | ICC Incoterms 2020（11 条；DDP vs DAP） | https://iccwbo.org/business-solutions/incoterms-rules/incoterms-2020/ | 检索摘要 |
| 14 | WCO Harmonized System | https://www.wcoomd.org/en/topics/nomenclature/overview/what-is-the-harmonized-system.aspx | **已抓全文** |
| 15 | EU IOSS（≤€150） | https://vat-one-stop-shop.ec.europa.eu/index_en | **已抓全文** |
| 16 | Salesforce Revenue Cloud CPQ（版本/折扣审批链/引导式） | https://www.salesforce.com/sales/cpq/ · https://www.canidium.com/blog/salesforce-revenue-cloud-cpq-modern-quote-to-cash | 检索摘要 |
| 17 | NetSuite OneWorld（190+ 币种/汇率/重估/合并） | https://www.netsuite.com/portal/products/global-business-management.shtml · https://www.netsuite.com/portal/resource/articles/accounting/multi-currency-accounting.shtml | 检索摘要 |

> ⛔ 证据等级：标「检索摘要」的条目只支持「该产品具备该能力」这一强度；不应据此推断其内部实现或价格承诺。标「已抓全文」的条目可直接引为设计判据。

---

## 9. 与既有文档的关系

- 本件**不替代** `2026-10-17-trade-procurement-evolution-roadmap.md`：该件的 P0–P4 仍是功能路线；本件补「商业对标 + 缺陷地基 + 验收」。
- 本件的 D1–D8 若落地，先更新该路线图 §1 盘点与 §3 阶段判据（R-P199 口径），避免两份文档各自漂移。
- **上线测试规划设计**见 `2026-10-20-trade-web-launch-test-plan.md`（P0 阻断 / 分层用例 / Go-No-Go / 回滚；与本文 §5、§7 对齐）。
- 新任务入 `TODO.yml` 时按「一个缺陷一个票」拆（D1…D8），票面必须带 `file:line` 与可执行验收（本件 §5 即票面草稿）。

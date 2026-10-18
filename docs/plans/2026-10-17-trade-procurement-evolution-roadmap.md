# NeoTrix 贸易/采购域进化路线图（2026-10-17）

> **地位**：本文是贸易/采购域的后续进化规划，对标 GitHub 开源外贸电商/采购系统（见 §2 对标清单），结合 NeoTrix 内部现状与跨节点进化引擎能力，制定分阶段执行计划。每阶段均须可回退、可验证，符合 ADR-longterm-evolution P1/P2/P3/P4 三原则。

status: plan
date: 2026-10-17
owner: 贸易/采购域进化（一体窗口）

## 问题
贸易/采购域已落采购申请单/V4 台账/采购 API/看板指标等（§1 盘点），但缺 PO 状态机
与收货、询价比价、采购-货运-付款关联、泳道看板 —— 闭环断在采购执行段。

## 目标
给出 P0→P4 分阶段进化路线（对照 §2 开源对标），并收敛出即刻可执行的第一步（§4 任务 1–5）。

## 影响面
- 代码：`neotrix-core/src/l1_action/nt_act/nt_act_trade/**`、`nt_io_web/**`、
  `crates/neotrix-neobot/**`（路由/看板）、`neotrix-core/Cargo.toml`（混行收口）
- 数据：V4 台账 schema（`trade_purchase_requests`）及其后续表
- 门：OpenAPI 路径覆盖、路由 allowlist、store 测试

## 约束
- 零 unsafe；状态机守卫（非法迁移必须拒绝）；路由 fail-closed；
- 共享树纪律：`--only` 提交 + `git log -S` 自查；结构与 schema 变更重跑两遍构建。

## 未决问题
- ⛔ 任务 3 前端技术栈（src-tauri 或 web）未定。
- ⛔ 任务 5 与他窗 `nt-arch-diagram` bin 混行未提交的拆分时机（取决于他窗进度）。
- ⛔ P0-1 询价→比价阈值（>2 万）出处仅流程图 step3，需业务确认。

## 改动文件
- §4 任务 1/2：`nt_act_trade/nt_trade_store.rs`、新 PO/收货实体与其 API 路由
- §4 任务 4：询价/报价实体 + `POST/GET /v1/trade/{inquiries,quotes}`
- §4 任务 5：`neotrix-core/Cargo.toml`（混行收口）
- 本件（路线图）为域唯一索引；逐任务开工前补精确清单。

## 施工顺序
任务 5（阻塞项收口）→ 任务 1（PO+收货）→ 任务 2（关联）→ 任务 4（询价报价）→ 任务 3（看板 UI）。

## 风险
- 状态机守卫遗漏 ⇒ 非法迁移入账（兜底：终态拒收/重复收货拒绝测试已列入任务 1）。
- 与他窗同文件混行（Cargo.toml）⇒ 提交归属事故（兜底：等他窗落库或拆独立文件后提交）。

## 证据
- 每任务自带测试判据（如 `purchase_order_lifecycle`、`purchase_to_payment_flow` 全绿）。
- §1 盘点表已给既往提交验收（单测/store/OpenAPI/路由计数）。
- 本件合规：`bash plugins/scripts/check-agent-config.sh --strict` C4 判绿（2026-10-17 补节）。

## §1 现状盘点（已落地，2026-10-17）

| 子系统 | 能力 | 提交 | 验收 |
|---|---|---|---|
| 采购申请单领域模型 | `PurchaseRequest` 状态机（Submitted→Confirmed/Rejected→Contracted）、`required_tier()` 审批推导（≥6W 或新供应商→总经理，否则采购经理） | `6fd9afb5d` | 单测 4/4 |
| 贸易域 V4 台账 | `trade_purchase_requests` 表（id/pi_ref/supplier_id/status/total_amount/currency/is_new_supplier/updated_at/request_json + 2 索引）、schema 3→4 幂等迁移 | `6fd9afb5d` / `96961fdf6` | store 10/10（含恢复的 7 个被删测试） |
| 采购 API | `POST/GET /v1/trade/purchase-requests`、`GET .../{id}`、`POST .../{id}/decide`；OpenAPI 路径 + `openapi_lists_all_trade_routes` 扩展 | `6fd9afb5d` / `7bca3ea29` | OpenAPI 路径覆盖 |
| 采购看板指标 | `TradeDashboard.procurement`（pending_decisions/pending_gm_approval/confirmed/rejected/contracted） | `7bca3ea29` | dashboard 测试通过 |
| 供应商准入审批单 | `SupplierOnboardingEngine`（submit/approve/reject/list/get，状态机守卫，非 Pending 不可再决策） | `ec665f824` | onboarding 3/3 测试 |
| 合同回填 | `mark_contracted()`（仅 Confirmed→Contracted，状态机守卫） | `070d9402f` | store 10/10 |
| 网关贸易代理 | `/v1/trade/*` 透传 core（`trade_api_base`，None 时显式 501，状态码原样回传） | `d8903e5b2` | `nt_trade_dual_e2e` 2/2（12 步断言） |
| neobot 路由 allowlist | `nt_trade_routes` v6，4 条 PR 路由（27→31），fail-closed | `8094171b9` | 路由表 4/4 测试 |
| 跨节点进化引擎 | observe→orient→decide→act→verify 五阶段闭环，37 个测试 | 他窗 `1ecc9578a` | 他窗已验证 |
| neobot evolve CLI | `evolve proposals/execute/feedback` CLI 接线 | `43aef9d60` | 已提交 |

**全量 lib test**：14011 passed / 3 failed（3 敗全在他窗 `nt_cross_node_evolution`，与贸易域无关，零回归）。
> ⚠️ 上行为 2026-10-17 快照，**已过期**；2026-10-18 实测值见 §1.2。

## §1.1 增量盘点（2026-10-18，本域窗口）

| 子系统 | 能力 | 提交 | 验收 |
|---|---|---|---|
| P0-1 询价单（RFQ）与报价 | `PurchaseInquiry`/`SupplierQuote` 实体；比价门槛（≥2 万需比价，≥2 家满足）；step1→step6 | `20e90546a` | 单测通过 |
| P0-1 询价 API | `POST/GET /v1/trade/inquiries`、`GET /{id}`、`send`、`quotes`、`compare`、`award` | `eb3e419c6` | OpenAPI 路径覆盖 |
| P0-2/P0-3 PO 状态机 + 采购-货运-付款关联 | `PurchaseOrder`（Draft→Sent→Confirmed→PartiallyReceived→Received→Cancelled）状态守卫 + 分批收货；PO↔货运/收款关联端点 | `7c1f761ea` | store 生命周期测试 |
| P0-4 采购泳道看板 | 询价/PO/货运/付款四列泳道，状态着色 + 空态诚实 | `138e730af` | 前端（node --check 语法） |
| P1-1 智能补货建议 | `InventoryEngine`（补货点 / EOQ 简化式 / 紧急度分级）、`GET /v1/trade/inventory/replenishment` | `d3eef94fe` / `edbe82558` | 单测通过 |
| P1-1 订单台账 | `trade_orders` V8 表 + `upsert/get/list` | `1bf8453ad` / `11283df12` | 单测通过 |
| P1-2 比价自动化 + 准入触发 | 比价推荐自动选供应商；新供应商自动触发准入审批 | `46cdb8880` | 单测通过 |
| P1-3 进化引擎驱动采购策略 | 采购策略 feedback 写回跨节点进化循环 | `2a12be995` | 他窗引擎 37 测 |
| P1-4 MCP 暴露采购能力 | 采购工具注册 MCP server | `c201e196c` | MCP bridge |
| P2-1（部分）/P2-3 起步 | 多轮竞价/授单（round/winning_supplier）、V9 准入审批台账、PO↔货运/收款关联 | `977e86933` | 单测 + 冻结计数 |
| 网关白名单 v7/v8 | 31→48（采购/补货/策略反馈 17 条）→60（订单 3 条 + 竞价/准入/关联） | `c36866179` / `7b9d55952` / `977e86933` | `nt_trade_routes` 冻结计数测试 |

> §1（2026-10-17）记录 PR MVP 存量；本节记录 10-18 增量。批量 P0 收口 + P1/P2 推进 + P3 起步见 §1.2。

## §1.2 增量盘点（2026-10-18 第二批：P2 收口 + P3 审计，本域窗口）

| 子系统 | 能力 | 提交 | 验收 |
|---|---|---|---|
| P2-4 成本与应付估算 | `GET /v1/trade/procurement/cost-report`：供应商×币种聚合（收货计提 + 关联付款归属） | `10bc0b666` | 单测 |
| 库存→PR 闭环 | `POST /v1/trade/procurement/auto-pr`：补货建议→自动生成 PR（未结去重、`dry_run` 预演、`audit_warnings` 诚实暴露） | `10bc0b666` | 单测 |
| P3-1 审批矩阵（只读队列） | `GET /v1/trade/approvals/pending`：PR/准入/收款跨域聚合（路由依据 + 账龄，只读） | `10bc0b666` | 单测 |
| P2-4/P3-4 成本趋势 | `GET /v1/trade/procurement/cost-trend`：按月×币种（纯算不落库，口径 notes 声明） | `10bc0b666` | 单测 |
| 收货入库联动 | 收货行含 `product_id` 时同步入库（`add_inventory_stock`），响应回 `inventory_update`；无关联行诚实 null | `10bc0b666` | store 单测 |
| 网关白名单 v9 | 60→65（cost-report/auto-pr/cost-trend/approvals-pending/全局收款 + 2 处方法漂移修复 POST→GET） | `10bc0b666` | 冻结计数 65 |
| P2/P3 前端四视图 | 泳道/一键补货/成本报表/待办审批（+147 行，视图函数簇） | `02cdfabcc` | `node --check` |
| P3-3 审计日志 | `trade_audit_log`（V10 迁移 + 2 索引）；链式哈希 `SHA256(prev‖ts‖actor‖action‖entity_type‖entity_id‖detail)`（`\n` 分隔、创世 64×'0'）；**24 个采购写端点** handler 层接线（PO×7 / 询价×8 / PR×2 / auto-pr×1 / 准入×3 / 收款×3；`audit_or_warn` 失败只告警不改判，`audit_warning`/`audit_warnings` 并入响应）；`POST /v1/trade/approvals` 统一审批动作门面（PR 决策/准入批驳/收款推进）；`GET /v1/trade/audit`（entity_type/entity_id/actor/limit 过滤）+ `GET /v1/trade/audit/verify`（全链重算+prev 链接） | 本批 `1fe1c3ddc` | `nt_trade_audit_e2e`（24 端点 HTTP 驱动 + 元组断言 + 过滤 + 链校验）+ store 2 测 + 模块 5 测 |
| 网关白名单 v10 | 65→68（approvals/audit×2） | 本批 `1fe1c3ddc` | 冻结计数 68 |
| 询价比价 NaN 加固 | `compute_comparison` 排序改 `partial_cmp(...).unwrap_or(Ordering::Equal)` + let-else（异常单价不再 panic） | 本批 `1fe1c3ddc` | 模块单测 |
| PO↔货运/收款关联修复 | 新 E2E 首跑抓出两 handler 参数反序（store 签名 `(shipment_id, po_id)`，实传 `(&id=PO, &shipment_id)` ⇒ 恒 400「shipment {PO} not found」）；换正同修收款；两 JSON 转换器补 `purchase_order_id`（关联由「写得进读不回」变为可读回） | 本批 `1fe1c3ddc` | E2E 读回断言（GET shipment / contract payments） |
| associate 防悬挂关联 | store 两关联方法入口补 `get_purchase_order(po_id)` 存在性校验（此前可静默写入指向不存在 PO 的链接 + 200 + 留痕）；E2E 负路径断言（PO-NOPE→400 / 链接不改写 / 审计 0 条） | 本批 `0cce8c814` | E2E 负路径 |

> 本批回执（2026-10-18，C=`1fe1c3ddc` / C1b=`0cce8c814`）：全量 `cargo test -p neotrix --lib` **14143 passed / 1 failed / 41 ignored**（唯一败者 = `nt_shield_agentic_scan` 端口 TOCTOU flaky，isolated 6/6 绿，与贸易批零关联）；`nt_trade_dual_e2e` 2/2；`nt_trade_audit_e2e` 1/1（C1 态；含负路径的 C1b 提交态重跑见交接 §4）；neobot 1133/1133（含白名单 v10 冻结计数）；`cargo check --all-targets -p neotrix` RC=0（29m35s 档；唯一告警 = 他窗 `update.rs` unused imports）。

## §2 对标分析（GitHub 开源外贸电商/采购系统）

调研了 9 个开源项目，提取与 NeoTrix 贸易/采购域相关的能力图谱：

| 项目 | 技术栈 | 核心采购能力 | 与 NeoTrix 差异 |
|---|---|---|---|
| **XeFlow-ERP** (xeqtion/XeFLow-ERP) | Spring Boot 3 + Vue 3 + MySQL | 客户池、报价、PI 生命周期、OEM/PO 采购、分批入库、出货指示、应收应付 | 业务员→报价→PI→采购→出货 全闭环；NeoTrix 现有 deal/pipeline/shipment/payment，缺 PI 生命周期与 OEM 关联 |
| **CrossBorder-ERP-Lite** (platoba/CrossBorder-ERP-Lite) | FastAPI + PostgreSQL + React | PO 生命周期（draft→sent→confirmed→shipped→received）、供应商评级/提前期、补货建议（日销售率、库存周转、EOQ）、多平台订单 | PO 状态机更完整；NeoTrix PR 状态机仅 4 态，缺 receive/shipped |
| **OmniTradeERP** (nplszfl/OmniTradeERP) | Spring Cloud + Vue 3 + AI | AI 智能定价、库存预测（Prophet/ARIMA）、智能采购（采购预测、供应商比价、采购计划）、异常检测、智能选品 | AI 驱动采购是 NeoTrix 缺失的差异化机会（NeoTrix 已有进化引擎可复用） |
| **qihang-erp-open** (zeasin/qihang-erp-open) | Spring Boot 4.1 + Spring AI 2.0 | AI 原生 ERP（11 个 AI Tool）、飞书/钉钉/企微通知推送、多平台多店铺 | AI Tool 调用 ERP 结构化数据；NeoTrix 已有 MCP bridge，可沿此路径 |
| **CrossBorder** (BlueSkyXN/Crossborder-ERP) | Django + SQLite-first | 轻量跨境代购/集运（包裹预报→入库→打包→运单→发货→轨迹）、供应商/成本/应付 | 轻量化、SQLite-first，与 NeoTrix SQLite 真跑口径一致 |
| **WodERP** (kexk/WodERP) | Java + 速卖通/阿里巴巴/京东 API | 平台 API 集成、智能采购建议、实时运费计算、成本核算 | 平台 API 集成是 NeoTrix 未触及的外向能力 |
| **Awesome-Purchase-Order-Management** (ishandutta2007) | 生态图谱 | 采购申请→询价报价→审批→采购订单→验收（Odoo/ERPNext/OFBiz/Tryton/OpenProcurement 对比） | 审批矩阵、三单匹配、供应商门户是标准采购域能力，NeoTrix 尚缺 |

### NeoTrix 差异化定位（基于对标）

| 维度 | 开源外贸 ERP 典型做法 | NeoTrix 差异化方向 |
|---|---|---|
| 核心语言 | Java/Python/Go/Django | **Rust + `#![forbid(unsafe_code)]`**，L0-L6 分层架构 |
| 进化机制 | 人工配置规则 | **跨节点统一进化建议系统**（提议→评估→调度→执行→反馈，37 测试） |
| CLI 接口 | 无或次要 | **neobot CLI**（ureq 调用 core API，allowlist fail-closed） |
| 语言演进 | 无 | **nt-lang 演进路线**（DSL→依赖类型→并行→证明→自举） |
| 数据库 | MySQL/PostgreSQL 为主 | **SQLite 真跑 + PG 双兼容 DDL**（migrations/001-003 已就绪） |

## §3 进化路线（分阶段）

### 阶段 P0：采购闭环补全（当前 → 1 个月）

**目标**：把采购申请单从「提交→确认→合同回填」补齐为完整的采购-履约-付款闭环，与对标系统的 PO 生命周期（draft→sent→confirmed→shipped→received）齐平。

| 能力 | 描述 | 对标参考 | 验收指标 |
|---|---|---|---|
| P0-1 询价单（RFQ）与供应商报价 | 新增 `PurchaseInquiry` / `SupplierQuote` 实体；询价→比价→选供应商→生成 PR | XeFlow 报价/PI；Awesome-PO 询价报价 | API `/v1/trade/inquiries` + `/v1/trade/quotes`；比价阈值（>2 万比价议价，源自流程图 step3） |
| P0-2 采购订单（PO）状态机 | PR Confirmed→PO 发出→供应商确认→部分/全部收货→入库；状态机守卫 | CrossBorder PO lifecycle；XeFlow PO 确认与分批入库 | `POST/GET /v1/trade/purchase-orders`；状态转移测试（终态拒收、重复操作拒绝） |
| P0-3 采购-货运-付款关联 | PO 与 `trade_shipments`/`trade_payments` 关联；收货后触发付款审批；金额门槛（6W 总经理/<6W 采购经理） | XeFlow 出货指示/应收应付；流程图 step9/10/17 | store 关联查询；付款状态机测试（Received→Verified→Paid） |
| P0-4 采购泳道看板 UI | 看板新增采购列（待决策/待收货/待付款），金额+笔数聚合 | XeFlow dashboard stats；CrossBorder dashboard | `GET /v1/trade/dashboard` 返回 `procurement` 字段；前端 swimlane 页面 |

**P0 完成判据**：`cargo test -p neotrix --lib nt_trade` 100% green；dual_e2e 覆盖采购链路（建 PO→收货→付款）2/2。

### 阶段 P1：AI 原生采购（1–3 个月）

**目标**：复用 NeoTrix 跨节点进化引擎 + MCP bridge，实现 AI 驱动的采购决策，对标 OmniTradeERP 的智能采购与 qihang-erp-open 的 AI Tool。

| 能力 | 描述 | 对标参考 | 验收指标 |
|---|---|---|---|
| P1-1 智能采购建议 | 基于历史采购+销售趋势+库存周转，生成补货建议（EOQ/日销售率） | OmniTradeERP 智能采购；CrossBorder restock recommendations | `POST /v1/trade/procurement/suggestions`；建议准确率人工抽检 |
| P1-2 供应商比价与选供应商 | 多供应商报价自动比价；按价格/交期/质量评分排序；新供应商自动触发准入审批 | OmniTradeERP 供应商比价；XeFlow 供应商评级 | `GET /v1/trade/suppliers/compare`；比价结果写入 `SupplierOnboardingRequest` |
| P1-3 进化引擎驱动采购策略自演进 | 采购决策结果（成本/交期/合规）作为 progress feedback 写回 `evolution_loop`，自动调整比价权重、阈值 | NeoTrix 跨节点进化引擎（observe→orient→decide→act→verify） | evolution_loop 测试 37/37；采购策略参数可被进化提议修改 |
| P1-4 MCP 工具暴露采购能力 | 采购申请/询价/比价作为 MCP server 工具，供外部 Agent 调用 | qihang-erp-open 11 个 AI Tool；NeoTrix MCP bridge 已就绪 | `mcp.json` 注册采购 server；`list_server_tools` 返回采购工具列表 |

**P1 完成判据**：P1-1/P1-2 API 2/2 通过；P1-3 evolution_loop 测试 37/37；P1-4 MCP bridge 测试通过。

### 阶段 P2：多供应商协同与进销存联动（3–6 个月）

**目标**：从单供应商采购扩展到多供应商分批采购，打通采购→销售→库存→财务闭环，对标 XeFlow/WodERP。

| 能力 | 描述 | 对标参考 | 验收指标 |
|---|---|---|---|
| P2-1 供应商门户与主数据 | 供应商档案（资质/认证/产能/月产能/交期）、AVL（合格供应商清单）、供应商评级 | XeFlow 供应商档案；WodERP 供应商管理 | `SupplierProfile` 扩展；`set_avl_status` 测试 |
| P2-2 多供应商分批采购 | 一张 PO 可拆分为多供应商交付；部分收货/部分入库；剩余数量跟踪 | XeFlow PO 分批入库；WodERP 一张采购单对应多张订单 | PO 明细行支持多供应商；入库单与 PO 行关联 |
| P2-3 进销存联动 | 采购入库自动登记库存；库存余量校验；低库存预警；采购-销售-库存看板 | XeFlow 库存余量校验；OmniTrade 库存预警 | `GET /v1/trade/inventory`；低库存预警测试 |
| P2-4 应收应付与成本核算 | 供应商付款流水；原币结清；本位币 CNY 报表；采购成本归属 | XeFlow 财务（收付款流水、应收、应付、原币结清） | `GET /v1/trade/finance/settlement/preview`；结算试算测试 |

**P2 完成判断**：P2-1/P2-2/P2-3 API 测试通过；库存余量与采购入库一致性测试通过。

### 阶段 P3：智能治理与合规（6–12 个月）

**目标**：建立审批矩阵、合同管理、审计日志、成本治理，对标 Awesome-PO-Management 的审批矩阵与三单匹配。

| 能力 | 描述 | 对标参考 | 验收指标 |
|---|---|---|---|
| P3-1 审批矩阵 | 按金额/品类/供应商新旧自动路由审批人；审批留痕（谁、何时、何果） | Awesome-PO 审批矩阵；流程图 step9/10/17 | `POST /v1/trade/approvals`；审批状态机测试 |
| P3-2 合同管理 | 采购合同模板、合同生命周期（草稿→审核→签署→履行→归档）、合同与 PO 关联 | XeFlow PI 生命周期；合同模板检测器（已有 `TemplateType::PurchaseRequest`） | 合同状态机；合同与 PO 一致性校验 |
| P3-3 审计日志 | 采购全链路操作审计（谁、何时、改了什么）；审计不可篡改 | Awesome-PO 审计；NeoTrix `nt_contract_registry` | 审计日志写入；审计查询 API |
| P3-4 成本治理 | 采购成本分析（按供应商/品类/币种）；超预算预警；成本趋势 | OmniTradeERP 智能报表；CrossBorder profit analysis | `GET /v1/trade/reports/procurement-cost` |

**P3 完成判断**：P3-1 审批矩阵测试通过；P3-2 合同状态机测试通过；P3-3 审计日志覆盖所有采购写入操作。

### 阶段 P4：自驱动采购中台（12+ 个月）

**目标**：基于 nt-lang 演进路线，将采购策略声明化、可证明、可自驱动，实现人机协作→自驱动采购。

| 能力 | 描述 | 对标参考 | 验收指标 |
|---|---|---|---|
| P4-1 nt-lang 采购策略 DSL | 采购策略（比价权重、阈值、审批路由）用 `.nt` 声明式 DSL 编译到 Rust | nt-lang 演进路线（Phase 0 DSL） | `.nt` 文件 ≥ 5 个核心采购策略；编译通过率 100% |
| P4-2 依赖类型能力检查 | 采购操作按能力（可比价、可审批、可付款）编译时检查 | nt-lang Phase 1 依赖类型模拟 | 编译时拒绝非法采购操作；无运行时越权 |
| P4-3 声明式并行采购 | 多供应商询价并行发送；结果自动汇聚 | nt-lang Phase 2 声明式并行 | `parallel def batch_inquiry` 编译到 rayon::join |
| P4-4 证明层 | 采购不变量（如「已付款金额 ≤ 合同金额」「已收货数量 ≤ 订单数量」）数学保证 | nt-lang Phase 3 证明检查 | 关键不变量 100% 有 proof；证明失败=编译失败 |
| P4-5 自驱动采购 | 进化引擎根据历史成效自动优化采购策略；异常自动升级人工审批 | OmniTradeERP AI 异常检测；反馈闭环 | 采购成本持续下降；异常检测准确率人工抽检 |

**P4 完成判断**：P4-1 `.nt` 文件可编译；P4-2/P4-3 编译时检查通过；P4-4 关键不变量 proof 通过；P4-5 采购成本指标改善。

## §4 第一步行动（即刻可执行，2026-10-17）

根据上一轮收工交接与本轮对标，P0 阶段的第一批任务如下：

### 任务 1：PO 状态机与收货入库（P0-2，高优先级）

- 新增 `PurchaseOrder` 实体与 `PurchaseOrderStatus`（Draft→Sent→Confirmed→PartiallyReceived→Received→Cancelled）
- `nt_trade_store.rs`：`upsert_purchase_order`/`get_purchase_order`/`list_purchase_orders`/`receive_purchase_order`（状态机守卫：仅 Confirmed/PartiallyReceived 可收货）
- API：`POST/GET /v1/trade/purchase-orders`、`POST .../{id}/receive`
- 测试：`purchase_order_lifecycle`（终态拒收、重复收货拒绝、部分收货→全部收货）
- 预估：1 天

### 任务 2：采购-货运-付款关联（P0-3，高优先级）

- `PurchaseOrder` 与 `trade_shipments`（`shipment_id` 外键）/ `trade_payments`（`contract_id`/`payment_id`）关联
- 收货后自动推送付款审批（金额门槛：≥6W 总经理，复用 `required_tier()`）
- 测试：`purchase_to_payment_flow`（PO→收货→付款审批→付款）
- 预估：1 天

### 任务 3：采购泳道看板 UI（P0-4，中优先级）

- `TradeDashboard.procurement` 已有（`7bca3ea29`），补前端 swimlane 页面（待定技术栈：src-tauri 或 web）
- 测试：看板采购指标聚合正确
- 预估：0.5 天

### 任务 4：询价单与供应商报价（P0-1，中优先级）

- `PurchaseInquiry`/`SupplierQuote` 实体；询价→比价（>2 万比价议价，源自流程图 step3）→生成 PR
- API：`POST/GET /v1/trade/inquiries`、`POST/GET /v1/trade/quotes`
- 预估：1.5 天

### 任务 5：Cargo.toml 混行未提交收口（阻塞项，必须先做）

- `neotrix-core/Cargo.toml`：我方 `gateway-http` feature 与他窗未跟踪 `nt-arch-diagram` bin 条目同文件，`--only` 无法拆分
- 待 `nt_arch_diagram.rs` 落库后一并提交；或拆分到独立文件后再提交
- 预估：0.5 天（取决于他窗进度）

## §5 记录纪律

- 每阶段结束须重跑 `cargo check --all-targets -p neotrix` 两遍（结构性改动）
- 改 `.rs` 后重跑 `nt_lock_audit.py`，禁止沿用旧值
- 新门必须先证明自己会失败（`--selftest` 合成夹具，死/活两态都必须判对）
- 提交用 `git commit --only <我的文件...>`，提交后 `git log -S` 自查归属
- 收工前：`nt_worktree_gate.sh check` + 自己开的 worktree prune + 写 handoff + stamp

---

**本文档作为 NeoTrix 贸易/采购域的后续进化规划唯一索引。** 下一轮建议从 P0 任务 1（PO 状态机与收货入库）开始落库。

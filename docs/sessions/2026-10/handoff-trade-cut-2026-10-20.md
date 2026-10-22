# Handoff — trade product cut to standalone repo (2026-10-20)

## 1. 会话标识

- 窗口：opencode `ses_ebd6c711dffelJu91UO4nNZE46`（**本轮为同一窗口的延续**，2026-10-21 10:0x CST 更新）
- NeoTrix 分支：`feat/multi-agent-absorb-2026-10-08`（本轮吸收记录提交 `4d86fa303`；本件自身的提交 hash 见 §9.2l）
- 交接时间：2026-10-20 11:50 CST（**最近更新 2026-10-21 10:08 CST**）

## 2. 目标（一句话）

把外贸电商贸易域从 NeoTrix 内嵌模块切成**独立、可部署、零 `neotrix-*` 运行时依赖**的产品仓，并补齐部署架构、文档、容器/TLS/备份/恢复骨架和真实 HTTP 验证。

## 3. 已完成

- [x] 审计旧内嵌贸易域：`neotrix-core/src/l1_action/nt_act/nt_act_trade/`，78 个 `.rs` / 44,239 行（43 个顶层 `.rs` / 29,236 行；其余在 `capabilities/`、`extractors/`、`nt_trade_kb/`、`tests/`、`workers/`）。先前「78 文件 / 29,236 行」混了文件数与顶层行数，已在 `nt-trade/docs/MIGRATION-INVENTORY.md` 纠正。
- [x] 保存内嵌 L-01/L-02 补丁到 `/private/tmp/nt_cut/embedded-L01-L02.patch`，并回滚 NeoTrix 的 `server.rs` / `api.rs` / `daemon_common.rs` / `main.rs`。**本窗未在 NeoTrix 留下贸易源码改动。**
- [x] 新独立仓 `/Users/neo/Downloads/nt-trade`，本地提交：
  - `110adb6` feat: standalone trade platform vertical slice
  - `272df82` docs: record standalone cut lessons
  - `bc0b8ae` test: add real-server auth, tenant, and rate-limit e2e
  - `9bb90da` test: fail fast when the e2e server is not ready
  - `86da575` docs: add deployment architecture, operations, and benchmark baseline
  - `a611f5f` deploy: add container, compose, Caddy, backups, smoke, and CI
  - `bc58ecb` deploy: validate Caddyfile and record the verification boundary
  - `80e4d6a` docs: state the count scope and working-tree boundary
  - `75bf5d8` docs: add status snapshot and complete follow-up task list
  - `b07753f` docs: align roadmap with the platform-side A-F task list
  - `7a7b77a` feat(auth): enforce token expiry, revocation, and last-used tracking
  - `dc9f148` test: build the router from one route table and gate the HTTP contract
  - `6bf3b52` fix(api): answer unknown paths with the same JSON error envelope
  - `91029b7` feat(deploy): add release bundle builder and container go-live rehearsal
  - `ea876d5` fix(deploy): cap request bodies at the edge and harden the rehearsal
  - `163adf4` feat(quotes): integer money, FX snapshots, and idempotent quote writes
  - `e8af23e` docs: record the money, FX and idempotency foundation
  - `060bbbe` fix(api): fingerprint idempotency keys with the request path
  - `bb46e71` fix(scripts): make the go-live idempotency key unique per run
  - `c4099e3` docs: record the 25-check go-live rehearsal with the quote vertical
  - `d8d5018` feat(purchasing): stock ledger, receipts, three-way match and proforma invoices
  - `db36f42` fix(store): group the audit entry so clippy -D warnings is clean
  - `eb47a6f` fix(scripts): fail fast when the Docker daemon is unreachable
  - `7ed2dde` fix(api): report the receipt id in the receipt response
  - `b999f6c` fix(scripts): anchor id extraction on the first key of the response
  - `fcbc900` fix(scripts): read the match verdict with an ERE grep
  - `8f9b7d8` docs: record the 33-check go-live rehearsal with purchasing
  - `56299f1` feat(compliance): fail-closed screening, tamper-evident audit chain, stage ages
  - `1d5b504` test: cover compliance, dashboard and the audit chain in the go-live check
  - `07ac4e7` docs: record the 38-check rehearsal with the audit chain verified
  - `a777828` feat(landed-cost): tariff engine, settlement and token management
  - `1535f75` test: cover landed cost, token management and settlement in the go-live check
  - `6c9cd82` docs: record the landed-cost, settlement and token-management batch
  - `9b51aa6` docs: record the 44-check rehearsal with landed cost and tokens
  - `6097a9d` feat(inquiry): the company SOP's inquiry flow and a VM-free go-live rehearsal
  - `c84de54` docs: record the final VM-free go-live rehearsal
  - `18f2b08` feat(sales): inquiry-to-customer conversion, contacts, quote revisions and discount approval
  - `370b424` test: cover the sales front in the go-live check
  - `d61c6a5` docs: record the closed sales front, revisions and discount approval
  - `d1860cd` feat(workflow): configurable workflow definitions, instances and guards
  - `1df75c1` test: cover the workflow module in the go-live check
  - `4904449` docs: record the hosting decision and the generic workflow module
  - `2c8b8f4` feat(campaign): promotion plans, plus digest pinning, load script and supply-chain CI
  - `c14ee93` feat(inquiry): run the inquiry flow on the tenant's workflow definition
  - `a6c3336` feat(campaign): the promotion plan in the system, and a valid OpenAPI document
  - `6b0495a` feat(ops): a rollback rehearsal and a host hardening check
  - `00d1088` feat: CSV in and out, generic checklists, and an outbox for queued messages
  - `d3d966d` feat: a transition can trigger an action, attachments, and per-currency positions
  - `5fe6af5` feat: masked exports, the product import, contracts with a version chain, and a rate sheet
  - `60d9b83` feat: an action carries the subject's documents, a configurable attachment store, contracts from quotes, and the watchlist import
  - `4be166b` fix(edge): the oversized-body limit must belong to the edge alone
  - `da51e3b` feat: letters of credit, shipments, and a decision on the company dimension
  - `e3d2f2d` fix(acceptance): the header check could report a present header as missing
  - `eb47acd` feat: the contract, the shipment and the credit form a chain
  - `c0613fa` feat: the FX result of a cross-currency settlement
  - `a662c85` feat: an overview of what is waiting for the operator
  - `f2d25a8` feat: the console's remaining entities, the credit expiry watch, and a clean cargo audit
  - `67125fa`/`7ade9a3` docs: the load baseline has real numbers (and one of them fails)
  - `e40da00` perf: the read path scales — connections are lent, not opened
  - `0af1a75` test: the acceptance suite covers the narrowed token and the scopes
  - `878fed7` feat: the console grows a page per entity, and the outbox can deliver
- [x] 验证（在 `nt-trade` 内）：`cargo fmt --check`、`cargo test --workspace`（**25 passed**：domain 4、store 6、API unit 8、real-server E2E 6、契约门 1）、`cargo clippy --workspace --all-targets -- -D warnings`、`cargo build --release --locked -p trade-api`。
- [x] **本轮执行（2026-10-20 晚，ROADMAP G2-I3 / G3-C9 / D8-lite）**：
  - token 生命周期（`expires_at`、`revoke_token`、`last_used_at`，migration 002）；过期/吊销 token 一律 401；
  - 路由表单一真源（`routes::route_table()`，宏把方法名与 handler 绑死）+ 契约门 `tests/contract.rs`（表 ↔ OpenAPI 文档 ↔ 活服务三方双向）；
  - 版本号暴露到 `/v1/auth/me`；`CHANGELOG.md` + `make release` + `make contract`；部署 env 增加 `TRADE_BOOTSTRAP_TOKEN_TTL_SECONDS`。
  - **先红后绿实证**：契约门首跑即抓两处真 bug（路径抽取器吞 `/`；小写方法名上线路变成非标准方法→405）。
  - **变异证据（探针已全部还原）**：① 去掉过期过滤 ⇒ store 单测 + E2E 双红；② 文档删一条已服务路由 ⇒ 契约门红；③ 文档加幽灵路由 ⇒ 契约门红。
- [x] **第三次执行（2026-10-20 晚，批 A 地基 = D1 金额整数化 / D2 汇率快照 / D3 事务 / D4 幂等）**：
  - 新增**报价**纵深（`/v1/quotes` 创建/列表/详情/接受），让四项地基落在真实实体上而非死代码；
  - 金额一律**最小单位整数**（含币种指数 JPY=0 / BHD=3 / 其余 2，half-up 舍入一次），全程无 `f64`；
  - 汇率**快照**（整数微单位 + `quoted_at`），换汇单次舍入；
  - 写路径**单事务**（报价 + 审计 + 幂等记录），**幂等** `Idempotency-Key`（同体重放同响应、异体 409）；
  - 契约门因此变红 → 补 OpenAPI 后转绿（门按设计起作用）。
  - **变异证据（4 条探针，已全部还原）**：① 去掉 `scaled_mul` 的 half-up 分支 ⇒ **首跑探针没红**，
    暴露测试盲区（`0.005` 解析期已进位）⇒ 补 `0.07 x 1.5 = 11 分` 用例后探针才红；
    ② 跳过幂等重放检查 ⇒ 存储单测 + E2E 双红；③ 把审计写改成「出错也提交」⇒ 原子性用例红；
    ④ 让换汇忽略汇率 ⇒ 汇率用例红。
  - 计数：测试 26 → **51**（domain 20 / store 12 / E2E 11 / 契约门 1 / API unit 8）。
  - 部署面随之变化 ⇒ 上线演练**连跑两跑 25/25 全绿**（新增报价/整数金额/幂等重放/幂等冲突/接受报价 5 项检查），
    build 10–14s · backup 0–2s · restore 3–4s · 合计 92–96s；记录 `nt-trade/docs/GO-LIVE-TEST.md`。
- [x] **第四次执行（2026-10-20 晚，批 B = D5 三单匹配 / D7 库存台账 / D3 收货事务 / E1 报价→PI）**：
  - 采购侧单据纵深：`products`（sku 租户内唯一）、**只追加的 `stock_ledger`**（余额 = Σ流水）、
    `purchase_orders` + 行、**收货（订单状态 + 收货单 + 库存流水同事务）**、`vendor_invoices` + 行、
    **三单匹配**（订单/收货/发票逐产品比对，差异进 exceptions，`allows_payment()` 守门）、
    **`proforma_invoices`（钉住报价版本，只从已接受且未过期的报价开出）**。
  - 新增 11 条路由 ⇒ 契约门如期变红 → 补 OpenAPI 后转绿。
  - **变异证据（4 条探针，已全部还原）**：① 三单匹配恒判 matched ⇒ 领域+存储双红
    （**首跑探针只在领域红**，查出存储层自己重算 matched 的重复逻辑 ⇒ 收敛为「领域判定为准、多票取 AND」）；
    ② 余额只算第一条流水 ⇒ 领域两测红；③ 草稿报价可开 PI ⇒ 领域+存储双红；
    ④ 收货审计失败时提交部分结果 ⇒ 原子性用例红（库存动了 500，期望 0）——旧内嵌域缺陷的形态。
  - **顺带修掉两个真问题**：① 一个提交带着 clippy `-D warnings` 失败出厂（管道吞掉退出码——**「管道的 `$?` 是最后一个命令的」**）；
    ② 存储层曾自己重算 `matched`，与领域判定重复。
  - **上线演练连续两跑 33/33 全绿**（build 10–68s · backup 0–1s · restore 1s · 合计 87–140s；记录跨恢复不变）。
    演练中修掉 3 个**验收脚本自身**缺陷（贪婪 sed 取到嵌套 id、BSD sed 无 BRE 交替、脚本路径参数）与
    1 个**响应字段**错误（`receipt_id` 曾填成采购单 id）。
  - 计数：测试 51 → **75**（domain 37 / store 16 / E2E 13 / 契约门 1 / API unit 8）。
- [x] **第五次执行（2026-10-20 晚，批 C/D = D6 审计可靠性 / E5 合规筛查 / D8 状态迁移）**：
  - **审计哈希链**：`prev_hash`/`entry_hash` 串联同租户审计行，内容改动与中间缺行可检出；
    新增 `trade-api audit verify --tenant <id>` 命令（容器内演练会实跑并判 `intact`）；
    凭据安装（bootstrap token）本身也进链。
  - **合规筛查 fail-closed**：名单命中 ⇒ **不写业务数据**，但写「拦截决定」；唯一放行通道是
    带理由与操作人的豁免（可审计）；名称比对忽略大小写/空格/标点。
  - **状态迁移表 + `days_in_stage` + 看板**（`/v1/dashboard`）：阶段停留时间由迁移日志算。
  - **变异证据（3 条探针，已全部还原）**：① 审计链不写 ⇒ 篡改检测用例红；② 筛查恒不阻断 ⇒ 合规用例红；
    ③ 不读迁移日志 ⇒ 阶段停留用例红。
  - **顺带抓到两个真问题**：① 审计行 actor 填了库里不存在的 id ⇒ **外键约束**当场打回（单测读不出来）；
    ② bootstrap 审计的 actor 必须是**回读的真实 id**（upsert 冲突时保留旧 id）。
  - **上线演练连续两跑 38/38 全绿**（含容器内 `audit verify` ⇒ `intact=true`；build 9–146s · 合计 82–222s）。
  - 计数：测试 75 → **96**（domain 53 / store 19 / E2E 15 / 契约门 1 / API unit 8）。
- [x] **第六次执行（2026-10-20 晚，批 E = E3 落地成本 / E4 对账 DSO + G2 token 管理）**：
  - **落地成本引擎**：HS 前缀 + 目的国 → 关税/税/费用，DAP 与 DDP 双价；费率用微单位、金额用最小单位，全程无浮点；
    **未校准规则拒绝出价**（409 `tariff_not_calibrated`），要估算必须显式声明且被标记 `illustrative`。
  - **对账 + DSO**：收款带自己的汇率快照；订单级 outstanding 与 DSO（按最老发票账龄）。
  - **token 管理 API**：admin 才能建/列/吊销；密钥**只显示一次**、只存哈希；吊销即刻生效。
  - **变异证据（4 条探针，已全部还原）**：① 未校准放行 ⇒ 领域+E2E 双红；
    ② 对账恒判 settled ⇒ **首跑只在领域红**（存储层聚合又自己判了一遍——与三单匹配同型的重复逻辑）
    ⇒ 收敛为「领域判定为准、聚合取 AND」后探针端到端红；③ 吊销 token 无效 ⇒ E2E 红；
    ④ 迁移未注册 ⇒ **新加的门**（每个迁移文件必须注册、版本连续）红。
  - **顺带抓到两个真问题**：① 迁移 007 曾从注册表丢失 ⇒ 运行期 `no such table`（已加门防复发）；
    ② 关税规则与付款端点的 actor/路径语义错位（空 actor 触发 FK；付款路径是订单 id 却按发票查）。
  - **上线演练连续两跑 44/44 全绿**（含 DDP 分解、token 创建/吊销/失效；容器内 `audit verify` ⇒ `intact=true`）。
  - 计数：测试 96 → **113**（domain 66 / store 20 / E2E 18 / 契约门 1 / API unit 8）。
- [x] **第七次执行（2026-10-20 晚：按公司《电商SOP.docx》补齐询盘侧 + 无 VM 演练）**：
  - SOP 五步落成系统节点（对照表 `nt-trade/docs/SOP-NODES.md`）：询盘接收 → 有效性判定
    （无效/争议/有效，**规则是数据不是代码**）→ 争议先问客户 → 分配（区域→渠道→轮转）→ 登记
    （时间/国家/渠道/业务员/区域）→ 跟单登记（报价或未报价原因）→ **月度核对报告**（含
    「已分配但没登记」的清单，正是 SOP 点名的痛点）。
  - **无 VM 演练** `scripts/go-live-native.sh`：同一发布包、同一 Caddyfile、同一套验收，直接跑
    release 二进制 + 本机 Caddy（≥2.10）。起因：macOS 的容器运行时是 Linux VM，宿主机被别窗
    构建压满时 VM 被杀 ⇒ 构建报 `closed pipe`（像构建错，实为 daemon 没了）。VM 已停。
  - **证据**：无 VM 路径 **44/44 全绿**（验收 44 项 + 备份含数据 2 客户 + 恢复后数据仍在 +
    审计链 `rows=16 hashed=12 legacy=4 intact=true`）；容器路径此前已连续两跑 44/44。
  - **探针/演练抓到的真问题（已修）**：① 行映射**列索引错位一格**（status 读了 rule_hits、
    assigned_to 读了 allocated_at）⇒ 询盘列表空/报 NULL；② `ON CONFLICT` 缺唯一索引（第二次犯）；
    ③ 演练把 `TRADE_DB` 漏给 CLI 子命令 ⇒ 备份了另一个空库而演练仍判绿（**弱断言**）⇒ 已改为
    比对恢复前后记录数；④ Caddy 2.8 的 `request_body` 给 502 而非 413 ⇒ 演练现在卡版本。
  - 计数：测试 113 → **123**（domain 74 / store 21 / E2E 19 / 契约门 1 / API unit 8）。
- [x] **第八次执行（2026-10-20 晚：销售前端闭环 + 报价改单与折扣审批）**：
  - **询盘 → 客户 + 首个联系人**（`POST /v1/inquiries/{id}/convert`）；**报价回指询盘**
    （`quotes.source_inquiry_id`）；**询盘跟单回指报价**；联系人（`/v1/customers/{id}/contacts`）。
  - **报价改单**：旧值进 `quote_revisions`、版本 +1、已接受的报价回到 draft、无理由拒绝。
  - **折扣审批**：超过租户阈值（默认 10%）⇒ `pending_approval`，admin 才能批/否。
  - **变异证据（2 条探针，已还原）**：① 忽略审批阈值 ⇒ E2E 红；② 改单不升版本 ⇒ E2E 红。
  - **顺带抓到三个真问题**：① `quotes.status` 的 CHECK 不含新状态，而 SQLite **不能 ALTER CHECK**
    ⇒ 迁移 009 重建表并搬数据；② 批量替换只改了 5 处报价 SELECT 中的 1 处 ⇒ `17 values for 21 columns`；
    ③ 同一 mapper 被 5 条查询共用（列序已写进注释）。
  - **上线演练**：无 VM 路径 **53/53 全绿**（含销售前端闭环），exit 0。
  - 计数：测试 123 → **128**（domain 77 / store 22 / E2E 20 / 契约门 1 / API unit 8）。
- [x] **G0 决策已定（2026-10-20 晚）＋ 第九次执行**：
  - **托管 = 纯本地**（不推任何远端代码托管；交付物是本机发布包 ＋ 运行脚本，容器与原生两条路径都验证过）。
  - **其余六条不细化**——用户明确「构建的是通用的流程模块化」。固化为 `nt-trade/docs/adr/0005-product-shape-and-hosting.md`。
  - **据此新增通用工作流模块**：流程形状（阶段 + 迁移 + 守卫）是**数据**，运行时只执行定义里写的东西；
    **公司的 SOP 现在只是一份定义**，换一家公司换一份数据即可，无需改代码。
  - **分配规则从代码常量改为租户策略**（`tenant_policies.allocation_rules`）。
  - **变异证据（3 条探针，已还原）**：① 不执行守卫 ⇒ E2E 红；② 不校验定义 ⇒ E2E 红；③ 忽略分配策略 ⇒ 存储红。
  - **上线演练**：无 VM 路径 **58/58 全绿**（含工作流模块），exit 0。
  - 计数：测试 128 → **135**（domain 82 / store 23 / E2E 21 / 契约门 1 / API unit 8）。
- [x] **第十次执行（2026-10-20 晚：SOP 真跑在定义上 + 推广计划 + 供应链固化）**：
  - **SOP 不再只是「有一份定义」，而是**真的由定义驱动：迁移 011 加
    `inquiries.workflow_instance_id` 与 `tenant_policies.inquiry_workflow`（默认 `"inquiry"`）；
    绑定后询盘进来即起流程实例，`decide / assign / follow-up` 按**事件名**推进
    （`customer_accepted` / `customer_refused` / `allocated` / `registered`），
    并**在写库之前**用定义里的守卫判一次（要备注 / 要某角色）⇒ 拒绝时**什么都没写**
    （400 `workflow_note_required` / 403）。**事件名是契约，阶段映射是数据**；未绑定定义的租户零影响。
  - **业务分类与流程阶段分工**：`status`（筛查规则的业务结论）留领域，`workflow_stage`（租户的流程位置）是数据。
  - **推广计划模块**（`campaign.rs`，13 测试）：国家/产品/预算（整数分）/状态机/预算不可超支/币种不符即拒。
  - **供应链固化**：基础镜像**按 digest 固定**（rust/debian/caddy 三条 digest **我逐条向注册表核对过**，
    非采信子代理转述）；CI 增 `supply-chain` 作业（cargo audit + cyclonedx SBOM 上传）。
  - **负载基线**：`scripts/k6-load.js`（三档场景）+ BENCHMARK §5 改成真脚本引用；**数字仍未测量**，文档里明写。
  - **变异证据（3 条探针，已还原）**：① 不判守卫 ⇒ E2E 红（红在「什么都没写」那条断言）；
    ② 实例不挂到询盘 ⇒ E2E 红；③ 入口不推进阶段 ⇒ E2E 红（`new` ≠ `allocated`）。
  - **上线演练**：无 VM 路径 **62/62 全绿**（新增 4 项覆盖新能力），**连续两次** exit 0，
    恢复后 `schema_version=11`，审计链 `rows=30 hashed=25 legacy=5 intact=true`。
  - **计数**：测试 135 → **150**（domain 96 / store 23 / E2E 22 / 契约门 1 / API unit 8）。
  - **经验吸收**：cycle `2026-10-20-trade-cut` 41 → **46** 条，新增 5 条（写前守卫 / 事件名契约 /
    双真源禁忌 / digest 必须自核 / 子代理半成品验收），routes **225**、`route-verify --clean` **0 ghost**。
- [x] **第十一次执行（2026-10-20 晚：推广计划上线 + 契约文档的 YAML 真解析）**：
  - **推广计划不再是孤岛**：迁移 012 建 `campaigns`（国家/产品/预算（整数分）/物料状态/状态机），
    `inquiries.source_campaign_id` 连起**推广 → 询盘**；API `/v1/campaigns`（增查）、
    `/v1/campaigns/{id}`、`/start`、`/pause`、`/finish`、`/spend`；
    超预算 ⇒ **409 且什么都没写**；已结束的推广不能重启；询盘指向不存在的推广 ⇒ 404。
    ⇒ **SOP 第 1 步（电商推广）从「只有领域模块」变成「系统里能跑」**。
  - **顺带抓到一个真缺陷：发布的 OpenAPI 文档从来就不是合法 YAML**
    （`description: "true" when the response was replayed…`）。契约门是**手写行扫描器**——
    它能比路径，比不了 YAML ⇒ 这错活了很多轮。修法：引号整句；加 `scripts/check-openapi.py`
    （**真 YAML 解析器**）+ CI `contract` 作业 + 演练一项检查（跑不了报 **SKIP**，绝不记 PASS）。
  - **变异证据（3 条探针，已还原）**：① 不校验预算 ⇒ E2E 红（200 vs 409）；
    ② 询盘不记住推广 ⇒ E2E 红（`source_campaign_id` 为 null）；③ 文档故意写坏 ⇒ YAML 门红（rc=1）。
  - **上线演练**：无 VM 路径 **66/66 全绿**（新增 4 项），**连续两次** exit 0；
    恢复后 `schema_version=12`；审计链 `rows=31 hashed=26 legacy=5 intact=true`。
  - **计数**：测试 150 → **151**（domain 96 / store 23 / E2E 23 / 契约门 1 / API unit 8）。
  - **环境事实**：本机 **crates.io 不可达**（`SSL connect error`）⇒ 依赖集冻结；
    故 YAML 门走 Python + PyYAML（演练机与 CI runner 自带），而不是给 Rust 加依赖。
- [x] **第十二次执行（2026-10-20 晚：回滚演练 + 主机加固检查）**：
  - **回滚演练**（`scripts/rollback-drill.sh`）：schema 只往前走 ⇒ 回滚 = **旧二进制跑新库**；
    用 `git archive <commit>` 取**旧版自己的源码**构建，起旧版接管同一个库，查数据还在、
    审计链还成立，再前滚一次；判据 **≤15 分钟**。**实测 1 秒**。
    **运维手里的回滚单元是发布包不是 commit**（包没有 VCS 历史）⇒ 演练同时接受「目录」，
    两条路径各 **7/7** 通过。
  - **演练自己抓到弱断言**：`audit verify` 漏了 `TRADE_DB` ⇒ 读到**另一个空库** ⇒
    `rows=0 … intact=true`（空洞地绿）。修法两条：补库路径 + **断言拒绝空链**；
    探针（故意去掉库路径）⇒ 演练红（`a vacuous pass`）。
  - **主机加固检查**（`scripts/host-hardening-check.sh`）：监听端口（只有 22/80/443 或回环）、
    SSH 口令/root 登录、自动安全更新、防火墙、数据目录与库文件权限。
    **跑不了的检查报 `UNKNOWN`，绝不报 PASS**；「磁盘加密」「密钥在主机外」这类
    **从主机内部查不到**，如实写成**问运维**。本机实测（macOS）：2 PASS / 1 FAIL / 6 UNKNOWN。
  - 新文档 `docs/HOST-HARDENING.md`（判据、命令、实测、**不能由本件证明的部分**）。
  - **经验吸收**：cycle **52** 条，routes **235**，`route-verify --clean` **0 ghost**。
- [x] **第十三次执行（2026-10-20 晚：CSV 进出 + 通用检查清单 + 邮件 outbox，三轨道并行）**：
  - **并行方式**：三个轨道，**文件归属互不重叠**；两个新领域模块由子代理在**各自的仓库副本**
    （`git archive HEAD` 解包）里开发与自测 ⇒ **不碰共享文件、不抢 cargo 锁**，
    收工时各拷回**一个**文件。共享文件（`lib.rs` / store / API / 契约 / 文档）由本窗统一接线。
  - **CSV 进出**：新领域模块 `csv.rs`（RFC 4180，**列数不符即报错并给行号**）+ 导入映射
    （**按列名匹配**、列序无关、多余列忽略）；API `/v1/export/{customers,quotes,inquiries}.csv`、
    `POST /v1/import/customers`。导出带 `x-export-rows` 与 `x-export-total`
    （**被截断的导出必须自己说**）；导入**按（公司, 国家）upsert**（重跑不重复建档）、
    `?dry_run=true` 先看计划、**坏行报告行号且不拖累好行**。
  - **通用检查清单**（新领域模块 `checklist.rs`）：**清单形状＝租户模板**（信用证单据集只是
    其中一份数据）；**required 项 `waived` 算结清、`not_applicable` **不算**结清**（E2E 明确区分）。
  - **邮件 outbox**（新领域模块 `outbox.rs`）：**模板 + 载荷**＝数据；占位符填不上 ⇒ **整条拒**
    （不留半封邮件）；无收件人/收件人不像地址 ⇒ 拒；已发送 ⇒ **终态**。
  - **变异证据（4 条探针，已还原）**：① 导入只建不更新 ⇒ 红；② required 项 not_applicable
    也算结清 ⇒ 红（E2E + 领域用例）；③ 有洞的消息照发 ⇒ 红（E2E + 领域用例）；
    ④ 导出不再报总数 ⇒ 红。⚠️ **探针 ④ 第一次没红**：用例里两个数字恰好相等 ⇒ **弱断言**；
    补强用例（第二个客户 + `?limit=1`）后探针立刻红 ⇒ **弱断言要自己先看出来**。
  - **上线演练**：无 VM 路径 **75/75 全绿**（新增 9 项），exit 0；恢复后 `schema_version=14`。
  - **计数**：测试 151 → **210**（domain 152 / store 23 / E2E 26 / 契约门 1 / API unit 8）。
  - **仍未做**：**工作流阶段 ↔ outbox 的自动挂钩**（这才是「通用动作挂到节点」）；
    合同与附件的**字节存储**；多币种轧平；LC 清单的**业务模板**（机制已通用，模板要租户给）。
- [x] **第十四次执行（2026-10-20 晚：工作流挂上动作 + 附件 + 多币种头寸）**：
  - **工作流 → 动作**（「通用动作挂到节点」这层补上）：迁移 015 给 `workflow_transitions` 加
    `action_template`；定义里的迁移**点名一个 outbox 模板**，实例推进过该迁移时**在同一事务里**
    把消息排队（模板+载荷＝数据，**无任何 per-flow 代码**）。
    **fail closed**：迁移点名的模板租户没有 ⇒ **推进被拒**（404）；没人可通知 ⇒ 不排队但
    **审计写明** `workflow.action.skipped`。
  - **附件（B4）**：新领域模块 `attachment.rs`（654 行 / 20 测试）——**文件名是名字不是路径**
    （带分隔符/`..`/控制字符拒）、大小上限、SHA-256 必填小写化、**领域端口 `AttachmentStore`**
    （存哪是部署的事）；存储层实现**本地文件适配器**；API 元数据登记 → 内容上传 → 内容读取；
    **内容必须与元数据一致（长度+摘要），否则什么都不写**。
  - **多币种头寸（X3 另一半）**：新领域模块 `currency_position.rs`（691 行 / 17 测试）——
    **币种之间绝不轧差**（轧差要汇率，这个报告刻意没有），逐币种头寸，`balanced` 当且仅当
    每个币种未结清为 0；DSO＝按金额加权账龄（整数）。
  - **抓到并修掉一个真错误**：第一版把**销售侧发票**（proforma）与**采购侧付款**混进同一头寸
    ⇒ 语义错误；改为**只取采购侧**（供应商发票 vs 付款），并用存储层单测的真实数据钉住。
  - **变异证据（3 条探针，已还原）**：① 动作不排队 ⇒ E2E 红；② 内容不校验摘要 ⇒ E2E 红；
    ③ 付款不读 ⇒ 存储单测红。⚠️ **探针 ① 第一次打错调用点**（E2E 走 to_stage 路径，
    我改的是事件路径）⇒ 没红；改对位置后立刻红 ⇒ **探针必须打在用例真正走的那条路径上**。
  - **上线演练**：无 VM 路径 **80/80 全绿**（新增 5 项），exit 0；恢复后 `schema_version=16`。
  - **计数**：测试 210 → **250**（domain 169 / store 24 / E2E 28 / 契约门 1 / API unit 8）。
- [x] **第十五次执行（2026-10-20 晚：导出脱敏 + 商品导入 + 合同版本链 + 汇率表）**：
  - **导出脱敏**（B10 一半）：默认脱敏（email/phone/姓名），`?redact=false` 需 **admin**
    （sales ⇒ 403）；**公司名不脱敏**（生意不是个人信息）。
  - **商品 CSV 导入**（B10 另一半）：按列名匹配（sku/name/unit）、**按 sku upsert**、
    坏行报行号、`?dry_run=true`。
  - **合同版本链**（B4 剩余半程）：新领域模块 `contract.rs`（856 行 / 29 测试）——
    **改价不覆盖旧值**（旧版本进 `contract_revisions`，版本 +1）；**已签署即终态**（409）。
  - **汇率表 + 合并头寸**（X3 最后一块）：迁移 018 `fx_rates` + API `/v1/fx-rates`；
    合并**按方向**匹配汇率，**没有可用汇率的币种进 `unconverted`、不进合计、
    `complete=false`**——**绝不猜汇率**。
    ⚠️ **子代理抓出我规格里的真 bug**：换算公式在**指数不同**的币种对（JPY→USD）
    会算成 0 分 ⇒ 改用本仓 `FxSnapshot::convert` 语义（指数参与）✓。
  - **变异证据（3 条探针，已还原）**：① 版本链不落库 ⇒ E2E 红；② 合并不读汇率 ⇒ 存储单测红；
    ③ 导入只建不更新 ⇒ E2E 红。⚠️ 探针 ① **第一次没红**：E2E 读的是**响应里的内存态**，
    没验证落库 ⇒ 补「重新读库」断言后才红（**弱断言的第三个变体**）。
  - **上线演练**：无 VM 路径 **86/86 全绿**（新增 6 项），exit 0；恢复后 `schema_version=18`。
  - **计数**：测试 250 → **310**（domain 216 / store 25 / E2E 31 / 契约门 1 / API unit 8）。
- [x] **第十六次执行（2026-10-21 凌晨：附件挂到动作 + 存储位置可配 + 报价成合同 + 名单导入 + 信用证模板）**：
  - **附件挂到工作流动作**（「通用动作」最后一环）：动作排出的消息**带上主体的单据**。
  - **附件存储位置可配**（`TRADE_ATTACHMENT_DIR`）：**领域端口 `AttachmentStore` 才是扩展点**；
    纯本地决策（ADR-0005）下交付**本地文件适配器**。
    ⚠️ **刻意不做 S3 适配器**：要手写 SigV4（crates.io 不可达 ⇒ 不能加依赖）且与纯本地相悖
    ——**端口 + 可配置位置**就是本地的正确形态（这条是「按决策裁剪范围」的记录，不是欠账）。
  - **报价一键成合同**（`POST /v1/contracts/from-quote`），**未接受的报价 ⇒ 409**。
  - **合规名单 CSV 导入**（新领域模块 `watchlist_import.rs`，21 测试）：列按名匹配、
    `kind` 用**领域自己的词表**（`name`/`country` —— 子代理据此纠正了我规格里的 "company"）、
    `severity` 缺省 `blocking`、**重跑不重复建条目**。
  - **信用证单据集落成数据**：`docs/templates/letter-of-credit.json`（7 项，3 必填）+ 播种脚本
    + `docs/TEMPLATES.md`；脚本**核对结果**（201/项数/必填数/主体 id/`complete=false`），不符非零退出。
    ⚠️ 子代理只对 mock 测过 ⇒ **我补了真实例**（起 release 二进制 ⇒ 201 / 7 项 / 3 必填 / exit 0 ✓）。
  - **变异证据（3 条探针，已还原）**：① 动作不带附件 ⇒ 红；② 名单导入重复建条目 ⇒ 红；
    ③ 报价状态不检查 ⇒ 红（201 vs 409）。
  - **上线演练**：无 VM 路径 **88/88 全绿**（新增 2 项），exit 0。
  - **计数**：测试 310 → **332**。
- [x] **第十六次执行的收尾（`4be166b`）：修掉一个真间歇性缺陷**
  - 「超大 body ⇒ 413」的验收项**时绿时红**（第二次连续演练抓到 502）。
    根因：**边缘(Caddy)与 API 用了同一个 1MB 限额在赛跑**——API 先拒会**断连接**（客户端还在上传）
    ⇒ 代理把上游 reset 翻译成 **502**。
  - 修法**不是重试而是定序**：公开限额归边缘，API 的限额改成**更大的兜底**（3MB）⇒ 边缘永远先拒
    ⇒ 客户端**确定性 413** ✓。关系（`TRADE_MAX_BODY_BYTES` 必须**大于**边缘的 `max_size`）
    写进 `docs/DEPLOYMENT.md` 与安全基线。
  - 修后**连续两跑 88/88**，该项两跑都绿 ✓。
- [x] **第十七次执行（2026-10-21：信用证流程 + 出运实体 + 公司维度决策）**：
  - **信用证（LC）**：新领域模块（子代理，1486 行 / 43 测试）+ 存储/接口（主窗）——
    开证 → 审单 → **不符点** → 改单 → **交单** → 关单；
    **交单必须带齐信用证要求的全部单据**（缺哪几项会点名）；
    **纸面留痕**：不符点与改单各自存表，**不覆盖**。
  - **出运（shipment）**：新领域模块（子代理，1030 行 / 30 测试 + 9 条变异探针全红）——
    起运国/目的国/运输方式（租户自己的词）/单据/毛净重/件数/ETD-ETA；
    **毛重不得小于净重、ETA 不得早于 ETD、起运≠目的**；状态机
    draft→booked→loading→in_transit→arrived→delivered。
  - **ADR-0006**：「公司」是**业务标签，不是第二隔离边界**；唯一边界仍是 `tenant_id`；
    真要多租户的**触发条件**写死在 ADR 里（互不可见的多公司 / 对外计费），
    先写新 ADR 再动代码 ⇒ 避免「以后再说」变成永远不做。
  - **变异证据（3 条探针，已还原）**：① 交单不校验单据齐全 ⇒ E2E 红（200 vs 409）；
    ② 不符点不落库 ⇒ E2E 红（**读库**断言）；③ 出运单据不落库 ⇒ E2E 红。
  - **上线演练**：无 VM 路径 **92/92 全绿**（新增 4 项），exit 0；恢复后 `schema_version=20`。
  - **计数**：测试 332 → **407**。
- [x] **第十七次执行的收尾（`e3d2f2d`）：修掉一个「验收脚本自身」的假失败**
  - 第二次连续演练报「缺 cache-control 头」，而头**是有的** ⇒ 根因在**判据工具**：
    `printf '%s' "$headers" | grep -qi -- "$header"` ⇒ `grep -q` 命中即退 ⇒ 写端收到
    **SIGPIPE**（`printf: write error: Broken pipe`）⇒ 后续循环读到**截断的流**
    ⇒ **把存在的头报成缺失**（假阴性；因为写是分块的 ⇒ 间歇出现 ⇒ 像产品缺陷）。
  - 修法：头匹配改**无管道的 shell 模式**（两边都小写）。修后**连续三跑 92/92** ✓。
  - 教训：**判据工具自己也会间歇性出错**；两跑不一致时**先查工具**（≠ 只查产品）。
- [x] **第十八次执行（2026-10-21：合同→出运→信用证的串联 + 汇兑结算 + 控制台页面）**：
  - **串联**（`eb47acd`）：`POST /v1/shipments/from-contract`（客户与合同关联取自合同）、
    `POST /v1/letters-of-credit/from-contract`（**金额与币种取自合同**）、
    `POST /v1/letters-of-credit/{id}/present-from-shipment`（**出运的单据种类就是交单内容**，
    齐不齐仍由信用证判，缺项照旧点名）⇒ 三个实体从**孤岛**变成**一条链**。
  - **汇兑结算**（`c0613fa`）：子代理的领域模块（17 测试）+ 主窗接线 ⇒
    `GET /v1/fx-settlements` 给出跨币种收付的**汇兑损益**。
    **顺带补上一个「接口做不到」的洞**：付款接口原本只允许用**发票币种**付款
    ⇒ 跨币种付不了 ⇒ 汇兑报表永远是空的（孤岛陷阱）⇒ 现在付款可带**自己用的汇率**。
    取值规则：**付款自带的汇率优先，租户汇率表兜底**——**不拿别的汇率替代**（那是猜）。
    ⚠️ 探针抓到并修掉一个真 bug：**方向不对的汇率会让整张报表报错**
    ⇒ 现在逐笔列 `unsettled` + 原因 ✓。
  - **控制台页面**：子代理因**网络/供应商错误**挂了（不是代码问题）⇒ 已重开一轨（范围收窄到
    合同/出运/信用证/outbox 四类日常实体）。**交付状态见本节末尾的说明**。
  - **变异证据（2 条探针，已还原）**：① 交单不从出运收集单据 ⇒ E2E 红（409 vs 200）；
    ② 去掉模块的汇率方向守卫 ⇒ **领域用例红**（我自己复核了子代理的「探针会红」声明 ✓）。
  - **上线演练**：无 VM 路径 **96/96 全绿**，exit 0。
  - **计数**：测试 407 → **426**。
- [x] **第十九次执行（2026-10-21：控制台页面 + 邮件 outbox 的本地投递器）**：
  - **控制台页面**（子代理，前端三件套）：客户之外，日常实体各一页
    （**合同** 发/签/改价/取消/过期、**出运** 下一步骤+加单据、**信用证** 开证/审单/交单/
    不符点（逐条解决）/改单/关单、**outbox** 过滤+标记已发/失败）。
    **硬约束**（服务端 CSP 逼出来的）：**无内联脚本**、**无内联事件**、**不用 innerHTML**、
    **无 CDN**、令牌只在 **sessionStorage**。子代理用**真实 headless Chrome** 端到端跑过
    （自测抓到自己的两个 bug ✓）；我复核了五条禁用模式的 grep（**全空** ✓）、`node --check` ✓、
    真实例页面含新卡片 ✓、四个列表接口 200 ✓、CSP 严格 ✓。
  - **邮件 outbox 的本地投递器**：领域加**投递端口 `DeliverySink`** + 纯函数 `render_mail_file`；
    存储实现**本地 spool 适配器**（消息写成 `.mail` 供本机 MTA 取走 ⇒ **纯本地部署下正确的形状** ✓）；
    CLI `trade-api outbox drain --dir <spool> --tenant <id>` ⇒ 写文件 + 标记已发 + 审计。
    ⚠️ **踩到一个真坑**：审计的 actor 必须是**真 token id**（NULL 会让链校验读不出来 ✗）
    ⇒ 投递由**租户自己的操作令牌**署名。
  - **变异证据（1 条探针，已还原）**：投递后不标记已发 ⇒ 存储单测红。
  - **上线演练**：**96/96 全绿** + **outbox 投递入 spool** 一项 ✓；exit 0。
- [x] **第二十次执行（2026-10-21：总览端点 + 控制台补齐 + 到期规则 + 审计清零 + k6 可用了）**：
  - **总览/待办**（`GET /v1/overview`）：已分配未登记的询盘（SOP 的痛点 ✓）、等客户答复的争议单、
    待审/待交单/即将到期的信用证、在途/待交付的出运、待签合同、outbox 积压与失败、未完成清单。
  - **控制台补齐四页**（子代理）：推广计划/检查清单/附件（查得到即可，接口无列表 ✓）/汇率表；
    已有五页**不动** ✓；子代理用**真实 headless Chrome** 跑过 ✓（并自测抓到潜在崩溃 ✓）。
  - **信用证到期规则**（子代理的领域模块，780 行 / 21 测试 / 11 条探针全红）：
    窗口是调用方的数字 ✓、按币种分组不轧差 ✓；**总览改用这条领域规则**（不另写 SQL）⇒ **一个规则一个地方** ✓。
  - **审计清零**：`cargo audit`（本机已装 ✓）报 **rustls-webpki 0.103.15 / RUSTSEC-2026-0382**
    ⇒ 升到 0.103.16 ⇒ **`cargo audit` 现在 0 漏洞** ✓（D6 的一半真成立 ✓）。
    ⚠️ 该依赖只在**测试路径**（reqwest），发布二进制的依赖树里**没有 rustls** ✓。
  - **负载基线首次实跑**（`k6 v2.3.0` ← brew 装上 ✓ ⇒ **D5 的卡点解除** ✓）：
    - A（读，50 VU，5m）：123,518 次 / 411.6 rps / 0 错误 / 0 个 429，
      **p95 = 346.9ms ✗（门槛 < 300ms，未达标）**；
    - B（写，10/s，5m）：3,003 次，p95 = 10.7ms ✓；
    - C（混，10/s，10m）：6,003 次，p95 = 9.9ms ✓；
    - 数据末态：4,202 客户 + 4,203 审计行，库 5.0 MB（WAL 已 checkpoint ✓）。
    - ⚠️ **跑在同一台机器上**（API 与 k6 抢 CPU）⇒ 数字是**下限**不是上限 ✓；
      ⚠️ 跑测时**限流调高**（`TRADE_RATE_LIMIT_PER_MIN`）⇒ 否则测的是限流器不是 API ✓。
    - **失败的分析**：A 是唯一高并发场景 ⇒ **瓶颈在并发读**；最可能是**每请求新开 SQLite
      连接 + 每连接 `PRAGMA journal_mode=WAL`**（要拿锁 ✓）⇒ **待办**：连接复用/连接池
      （阻碍：crates.io 不可达 ⇒ 没有 r2d2 ⇒ 先把 pragma 移出热路径 ✓）。
    - ⚠️ **这是待办，不是完成** ⇒ 下一窗的第一件事。
  - **变异证据（1 条探针，已还原）**：总览的争议单计数取错状态 ⇒ E2E 红（0 vs 1）。
    ⚠️ 第一版用例断言 `disputed == 0` ⇒ **没有区分度** ⇒ 探针打错地方也不红 ⇒
    补一个**真的争议单**才有区分度 ✓（弱断言的第四个变体）。
- [x] **第二十一次执行（2026-10-21：并发读修好 + 作用域矩阵 + 下一步建议）**：
  - **并发读修好**（D5 收口 ✓）：根因＝**每请求新开 SQLite 连接**（0.83ms ✓，
    且开连接要拿文件锁 ⇒ 整个 API 排队）。修法＝**线程级连接池**（借用即归还 ✓）。
    ⇒ **A 场景 p95 346.9ms → 2.58ms（134 倍）**、吞吐 411 → **36,594 rps** ✓；
    B/C 也更快 ✓ ⇒ **三场景全部达标** ✓。
    ⚠️ **两个先验假设被数据否掉**（pragma 锁：只占 0.030ms ✓；last_used_at 写：限流后无变化 ✓）
    ⇒ **先测再改** ✓。
  - **作用域矩阵**（I3/I6 的一半 ✓）：角色×能力**一张表**（领域模块 `scopes.rs` ✓ 20 测试），
    令牌可带**更窄作用域**（交集 ✓，**永远不能超出角色** ✓），API 的写门/令牌管理门**按作用域**判 ✓。
  - **下一步建议**（领域模块 `next_steps.rs` ✓ 31 测试）：只建议**推进状态机**的那一步 ✓；
    API `GET /v1/next-steps/{kind}/{id}` ✓。
  - **抓到一个真缺陷并补上门**：**两个迁移都编号 019** ⇒ 后一个从未执行 ⇒ 信用证的表不存在
    ⇒ 运行期 500（`no such table` ✓）⇒ 新增两道门（**版本号唯一且递增** ✓、**文件数与注册数一致且无缺口** ✓）。
  - **变异证据（2 条探针，已还原）**：作用域不生效 ⇒ 红（201 vs 403）；建议给错步骤 ⇒ 红。
  - **上线演练**：**99/99**（连续两次 ✓）；**负载基线三场景全达标** ✓。
  - **计数**：测试 428 → **503**。
- [x] **第二十二次执行（2026-10-21：统一待办队列 + 会话规则 + 信用证流程定义 + 外部吸收记录）**：
  - **统一待办队列**（新端点 `GET /v1/queue` ✓）：四类记录（信用证/出运/合同/询盘）合成**一个**清单 ✓；
    每条的「下一步」取自领域层 `next_steps` ✓ ⇒ 只会建议**能推进该记录状态机**的动作 ✓；
    到期日**只取记录自带的日期** ✓（没有就不给 ✓），**不发无依据的 SLA 数字** ✓；
    队列是**派生视图**（不落库 ⇒ 不与事实漂移 ✓）。决策 = 产品侧 ADR-0007 ✓。
  - **会话规则**（新领域模块 `session.rs` ✓ 21 测试）：**闲置超时**
    （`TRADE_IDLE_TIMEOUT_SECONDS` ✓，默认 0 = 不限 ✓；**从未用过**的令牌不算闲置 ✓；
    整秒比较、**恰好等于上限不算过期** ✓；**未来时间戳是错误不是放行** ✓）
    + `POST /v1/tokens/revoke-all`（「登出全部设备」✓：吊销同租户其它可用令牌、
    **保留调用者自己的** ✓、需要 `manage_tokens` 作用域 ✓）。决策 = 产品侧 ADR-0008 ✓。
  - **信用证流程定义**（`docs/templates/letter-of-credit-flow.json` ✓）：**8 阶段 / 14 迁移** ✓，
    事件名**就是 API 的真实步骤名** ✓，`present`/`close` 要求备注 ✓、`close` 要求 admin ✓；
    播种脚本 `scripts/seed-letter-of-credit-flow.sh` **原样 POST** ✓，对阶段/迁移失配**报错退出** ✓。
    ⚠️ **尚未绑定工作流运行时**（只有询盘流 raise 事件 ✓）⇒ 如实记为待办。
  - **外部吸收**（OpenDesk `useopendesk/opendesk`，Apache-2.0，**零 clone** ✓；许可用
    `raw.githubusercontent.com` + GitHub API **两路核实一致** ✓）：**只取设计不取码** ⇒
    熔炼到既有节点（`next_steps` + `overview`）⇒ **零新模块、零平行适配器** ✓（NTS-B10 B10.2 ✓）。
    本仓三处记录：吸收记录 + **SIM-69** + 蓝图 **D-13** 索引一行 ✓。
  - **变异证据（1 条探针，已还原）**：把信用证从队列里摘掉 ⇒ E2E **红** ✓
    ⇒ 断言真的咬住「四类都在队列里」，不是恒真断言。
  - **上线演练**：**99/99**（**连续两跑** ✓）；恢复后 **schema_version=21** ✓；审计链 intact ✓。
  - **计数**：测试 503 → **527** ✓；OpenAPI 103 → **104 paths** ✓；clippy 净 ✓。
  - **产品仓提交**：`a164c8e`（信用证流程定义）、`1a9281d`（队列 + 会话规则 + 两份 ADR）、
    `89e77f9`（演练记录 + 架构说明）；**本仓提交** `4d86fa303`（吸收记录 + SIM-69 + 登记表 + 蓝图回写）。
- [x] **第二十三次执行（2026-10-21：贸易域**以插件的形式存在于 NeoTrix**）**：
  - **用户裁定落地**：「外贸电商贸易域作为插件的形式存在于 neotrix」⇒ 之前这句话**没有任何机器可查的凭据**
    （实测：插件清单 5 族无贸易域、登记表 28 行无贸易域行、65 个 `check-*.sh` 无一道看这件事 ⇒
    **删掉整个贸易域目录，清单门仍全绿**）。
  - **族 6 `[family.trade_domain]`**（`config/plugin-manifest.toml` ✓）：四要素 =
    真源 `nt_act_trade/`（46 .rs）· 能力面 `market.rs::TRADE_MANIFEST`（6 条）·
    装载点 `tree_dispatch::ensure_trade_dispatchers` · 门 `check-trade-plugin-wiring.sh` ✓；
    另在 `plugins/scripts/plugin-registry.tsv` 增 `trade_domain` 数据行 ✓（表头同步说明「本表也承载域插件行」）。
  - **新门 `check-trade-plugin-wiring.sh`**（逻辑在 `plugins/scripts/ops/nt_trade_plugin_wiring.py` ✓）：
    T1 载体 / T2 装载锚点 / T3 家族已登记 / T4 登记表 loader 非空且真源可解析 /
    **T5 工具清单条数 == 派发器个数**（防「能力面虚标」✓）。
  - **先红后绿**：立门未登记 ⇒ **2 finding（T3/T4）、rc=1** ✓；登记后 ⇒ **PASS rc=0** ✓。
  - **门可失败**：`--selftest` **6/6 夹具判对**（5 死态各自判红 + 1 活态判绿）✓ ⇒ 不是恒绿门。
  - **连带修正清单门 C5 漂移**：`crystal_kernel_plugins.count_top_level` 73→**74**、
    `scripts.gate_count` 63→**66**（按实测改）⇒ `check-plugin-manifest.sh --strict` **PASS 0 finding（29 records）** ✓。
  - **如实记录不判红**：能力市场清单里贸易能力 **可执行 2 / 仅声明 3 / 脚手架 1** ⇒ 门打印不判红
    （判红会让「如实标缺口」变成「不敢标缺口」✓）。
  - **记录**：ADR `ADR-TRADE-DOMAIN-AS-PLUGIN-2026-10-21` ✓ + SIM-70 ✓ + 蓝图 D-13 一行 ✓ +
    本仓提交 `16872be22` ✓。
  - **不止是声明：插件发现面已能看见它**（R-P79「导出 ≠ 接入」的反面）——
    `python3 plugins/scripts/ops/nt_plugins.py list` ⇒ `trade_domain  [rust-module] loader=✓` ✓；
    `nt_plugins.py audit` ⇒ **PASS 0 finding（29 records）** ✓。
  - ⛔ **本条 ADR 不决定**：产品仓 `nt-trade` 的部署形态（仍独立仓独立部署 ✓）、贸易域与产品仓的代码关系
    （当前同源不同码 ✓）⇒ 触发条件写在 ADR §4，命中即另立 ADR。
- [x] **第二十四次执行（2026-10-21：agent 跨进程驱动产品数据 —— 薄 HTTP 端口）**：
  - **裁定命中**：`ADR-TRADE-DOMAIN-AS-PLUGIN` §4 的触发条件第 1 条（「agent 直接驱动产品仓的贸易数据」）
    ⇒ 另立 **ADR-TRADE-PRODUCT-CROSS-PROCESS** 裁决派发面 ✓。
  - **薄端口**（`nt_trade_product_client.rs` ✓）：`ProductApi` 只做 GET ✓、**无业务规则** ✓、
    **不缓存** ✓、**无写方法** ✓（`reqwest` 是仓内既有依赖 ⇒ **零新 crate** ✓）。
  - **两条脊柱派发器**：`trade_product_queue` → `GET /v1/queue`、
    `trade_product_customers` → `GET /v1/customers` ✓；工具清单 4→**6**、派发器 4→**6**（同增）✓。
  - **失败一律显式报错**：未配置 / 不可达 / 非 2xx / 非 JSON 四种错误 ⇒
    **绝不返回空列表**（空列表会被读成「没有待办」＝最危险的假成功 ✓）。
  - **门加 T6**（端口在位 + 只读 + 产品派发器与产品工具清单同数）⇒ `--selftest` **7/7 夹具判对** ✓；
    真实树 **PASS** ✓。
  - **变异探针 AG（已还原）**：给端口塞一个 `post_json` ⇒ 门 **T6 判红、rc=1** ✓ ⇒ 还原后 **rc=0** ✓。
  - ⚠️ **如实记录「已接线、未上架」**：能力市场清单条目**没加**（`market.rs` 是**他窗 WIP** ⇒ 本轮不碰，
    碰了会把他的改动卷进我的提交 ✓）⇒ 配方写在 ADR §4.2 与 SIM-71 的 G-1 ✓。
- [x] **第二十五次执行（2026-10-21：上架清单补两条 + agent 真入口（贸易 MCP 产品域）+ TODO 补 5 条）**：
  - **上架清单走数据面扩展点**（没碰他窗 WIP 的 `market.rs` ✓）：
    `config/market-manifest.json` 补两条产品能力 ⇒ `nt_registry_audit.py --strict`
    **PASS**（`market: json=9 compiled=7 runtime_only=2` ✓）⇒ **G-1 关闭**。
    ⚠️ 编译期兜底清单仍缺这两条 ⇒ 运行期 JSON 损坏时能力会消失 ⇒ 已登记
    `trade-product-market-manifest-sync`（配方写死）✓。
  - **agent 真入口**（G-4 的第一步）：贸易 MCP 新增**第 4 域** `Product`
    （`neobot trade product --stdio` ✓，2 个工具 ✓）+ 新模块
    `nt_trade_product_call.rs`（**只读** ✓、**闭集放行** `PRODUCT_PATHS` ✓、失败显式 ✓、
    **不猜默认地址** ✓）⇒ 3 个测试绿 ✓。
  - **两个后端不混用**：MCP 域的仓内三个域打仓内 `nt_io_web` 的 `/v1/trade/*`，
    产品域打**产品**的 API（`TRADE_API_URL` + `TRADE_API_TOKEN`）⇒ 事实源不错指 ✓。
  - **TODO.yml**：补 5 条缺口（市场清单同步 / 仓内端口调用方 / 控制台队列页 /
    产品写端点 / 贸易能力执行器）⇒ `nt_molt.py --check` **绿**（74 条在账，`total_items` 同步 74 ✓）。
- [x] **第二十六次执行（2026-10-21：控制台接上统一待办队列 —— 三条建议的第三条）**：
  - **控制台第一屏是队列**（产品仓 `nt-trade` ✓）：表格 = 种类 / 编号 / 摘要 / **下一步** / 紧急度 / 到期 ✓，
    走的是**同一个** `GET /v1/queue` ⇒ 界面与契约同源 ✓。
  - **无到期日显示破折号**（不编造截止日 ✓）；**请求失败/未登录显式提示**（不静默空表 ✓）。
  - **E2E**：控制台 HTML 含 `queue-body` 与 `Queue` ✓、脚本读 `/v1/queue` ✓ ⇒ **41 passed** ✓。
    ⚠️ **诚实边界**：渲染本身**未在浏览器里执行**（测试无浏览器）⇒ 只断言「页面在 + 指向对的端点」；
    队列的**数据面**由它自己的 E2E 覆盖 ✓。
  - **产品仓提交** `c756bce` ✓（69 commits，工作树干净）；全量测试 **527**（**不变** —— 新断言并入既有用例 ✓）、
    clippy 净 ✓。
  - **TODO 退场**（蜕皮制 ✓）：`trade-product-console-queue-page` 完成即退场 ⇒ 75 条在账、门绿 ✓。
  - **门又红了一次（同一会话第二次）**：`scripts.gate_count` 快照又漂移（他窗加了门 ⇒ 实测 67）
    ⇒ 按实测刷新 + 提交 `83ebd9c5e` ✓ ⇒ 清单门回绿 ✓。⇒ 这条快照是**每加一道门的常驻成本**，
    而门抓到它正是它的职责 ⇒ 规矩是「改清单就按实测刷新」，**不是放宽判据** ✓。
- [x] **第二十七次执行（2026-10-21：跨进程调用**真证** + 共享树格式化污染的清理）**：
  - **自造的真缺陷**：第二次变异探针 AG 用的是**第一次的旧备份**还原 ⇒ 把探针之后才加的
    `#[derive(Debug)]` 一起抹掉 ⇒ 编译期 E0277 才暴露 ⇒ 已修回并复验 ✓。
    教训：**探针的备份必须每次现取**，还原后必须**重读文件**（R-P16）✓ ⇒ 已入 KB。
  - **共享树污染的清理**：我误跑 `cargo fmt -p neotrix` ⇒ **整个 package 被格式化**
    （1826 个 .rs 变脏）⇒ 用**可证伪判据**分离：只有「工作区内容 == rustfmt(HEAD 内容)」
    的 **1614 个**文件是纯格式化 ⇒ 已 `git checkout --` 还原（**先喊过一声** ✓）；
    含他窗 WIP 的 **212 个**（含我自己的两个文件）**一律不动** ✓ ⇒ 树复位到 213 个 .rs 变脏 ✓。
    ⚠️ 判据不可用 `git diff -w`（rustfmt 的换行重排在 `-w` 下仍算差异 ⇒ 1786 个全被判「语义变化」✗）。
  - **他窗在途改动挡住了共享树编译**（`nt_agent.rs` 调了还不存在的 `harden_system_prompt_if`）
    ⇒ 按纪律**改用干净检出取证**（detached worktree + 只拷我那两个文件 + 独立 target dir）✓。
  - **共享树的可信度再次被证伪**：同一个符号错误**连续两次**复现，而磁盘上的文件里
    函数**确实存在**（编译器读到的行号比磁盘少 6 行 ⇒ 它读到的是**旧版本**）
    ⇒ 共享树此刻**不能当地面真相** ⇒ 结论一律取自干净检出 ✓（已记入本件）。
- [x] **第二十八次执行（2026-10-21：信用证流程定义**可执行** + TODO 两条 + 经验入库）**：
  - **产品侧**：信用证现在**跑在租户的工作流定义上** ✓（新增迁移 `022_lc_workflow.sql`，
    `tenant_policies.letter_of_credit_workflow` 默认 `letter of credit` = 出厂文件的定义名 ✓；
    建单**同事务**开实例 ✓；每步**同事务** raise 事件 ✓ ⇒ 流程阶段与记录**不会漂移** ✓）。
  - **不绕过租户守卫** ✓：带备注/角色要求的迁移**不由信用证端点 raise**（那条路两者都没有）
    ⇒ 流程等租户自己推进 ⇒ 缺口已登记（`trade-lc-guarded-steps-need-a-note` ✓）。
  - **E2E 用出厂文件逐字 POST** ⇒ 文件与运行时漂移**当场红** ✓（断言：实例存在、阶段跟到
    `under_review`、`definition_id` 对得上 ✓）⇒ 产品 **528 tests** ✓、clippy 净 ✓、OpenAPI 104 ✓。
  - **TODO**：补 2 条（`shared-tree-cargo-fmt-hygiene` 整包格式化污染共享树 ·
    `trade-lc-guarded-steps-need-a-note` 信用证带守卫的迁移）⇒ **77 条在账**、`molt` 门绿 ✓。
  - **经验**：本轮入 KB 2 条（探针备份现取 / 还原后重读）+ 1 条（共享树整包格式化的恢复判据）
    ⇒ routes **300**、KB **1248**、0 ghost ✓。
- [x] **第二十九次执行（2026-10-21：跨进程**真证** + 挖出并修掉一个潜伏缺陷）**：
  - **真跑一次才算数**：核心的**真实 CLI 入口**跨进程拉到了产品的**真实数据** ✓：
    ```text
    TRADE_API_URL=http://127.0.0.1:18099 TRADE_API_TOKEN=… \
      ./target/debug/nt-crystal-serve capability-call \
      'NT-ACT::nt_act_trade::trade_product_queue' '{}'
    ⇒ id=NT-ACT::nt_act_trade::trade_product_queue  可执行性=Executable
    ⇒ {"Ok":[{"kind":"contract","reference":"Cross-process proof","next_action":"send",…}]}
    ```
    ⇒ **仓内薄端口有真实生产调用方** ✓ ⇒ 待办 `trade-product-core-port-caller` **退场** ✓。
  - **挖出潜伏缺陷**：CLI 的 `block_on_dispatch` 构造的 runtime **没开 timer/IO driver**
    ⇒ 任何带超时或做 IO 的异步派发器都会 panic（既有派发器不用定时器 ⇒ 一直没暴露 ✓）
    ⇒ **修在 runtime**（`enable_time` + `enable_io`）⇒ 提交 `a796c4933` ✓。
  - **既有测试抓到了我的改动** ✓（工具清单 4→6，断言写死了 4 ⇒ 红 ✓）⇒ 把期望值改成
    **取自注册表**（扩展不再误红、不同数仍判红 ✓）。
  - **共享树不可信再次被证伪**：同一个符号错误连续两次复现，而磁盘上的函数**确实存在**
    （编译器读到的行号比磁盘少 6 行 ⇒ 它读到的是**旧版本**）⇒ 结论一律取自**干净检出** ✓。
  - **TODO 退场**：`trade-product-core-port-caller` ⇒ **85 条在账**、`molt` 门绿 ✓。
  - **经验**：再入 KB 3 条（runtime 要开 timer / 真跑一次才算数 / 期望值取自真源）
    ⇒ routes **306**、KB **1269**、0 ghost ✓。
- [x] **第三十次执行（2026-10-21：**并行**补贸易能力的执行器 —— Track A 已落地）**：
  - **Track A：产品规格能力从「仅声明」变成真能干活** ✓
    （memory 层的知识包工厂 + 派发器 + **自己登记自己**；层律禁止 L1 引 L4 ⇒
    **不能在贸易层登记** ⇒ 登记点在本层、三个入口各自调用 ✓）；
    真实调用返回**真知识包**（BOM/工艺/包装/认证/HS 码/退税率）✓；
    运行期清单的可执行数 **2 → 5**（8 条里 5 条）✓ ⇒ 提交 `40675ec70` ✓。
  - **编译期清单仍落后**（`market.rs` 是他窗 WIP ⇒ 本轮只改运行期 JSON）⇒
    门现在**两侧都报**（`check-trade-plugin-wiring.sh` 的两条 note ✓）⇒ 缺口不再被藏 ✓
    ⇒ 提交 `1fe080684` ✓。
  - **层门绿** ✓（`check-layer-deps.sh --strict` ⇒ 0 违规）⇒ 登记表自注册这条路**合律** ✓。
  - **Track B（生产物流执行器）**：已并行交给子代理（独立改 `production_logistics.rs`，
    注册行由本窗统一接 ⇒ **不同文件、不并发改同一处** ✓）⇒ 交付后并入本轮。
  - **Track B 已并入** ✓：10 个 op 跑真引擎（输入形状全部取自仓内已有 serde 类型 ✓），
    **4 个故意不接并写明理由**（引擎里是给外部订舱/海关/提单系统的空占位 ⇒ 接上等于把
    「什么都没干」报成成功 ✓）；另把引擎两处**静默兜底**（非法 AQL 档退回 GII、档外值退回
    2 件抽样）改成派发层先拒绝 ✓ ⇒ 10 个新测试（该模块 26 个全绿）✓。
  - **登记位置的讲究**（本轮实测的门行为）：`check-executor-registry.sh` 拿**编译期清单**与
    `tree_dispatch.rs` 的注册表对账 ⇒ 清单还写 `DeclaredOnly` 期间把 id 注册进贸易层，
    门会判「声称没有却已注册」⇒ ⇒ **两个新能力各层自注册**（入口 + serve 三处调用）⇒
    门 **PASS（7 条全部对账一致）** ✓、`check-layer-deps.sh --strict` 绿 ✓。
  - **贸易域子树的测试**：**842 passed / 0 failed** ✓（含子代理的 26 + 我的 22 + 派发面 11）。
  - ⚠️ **二进制级的真调用证明未取**（物流那条）：共享树此刻被他窗的 cleanup/capability-tree
    在途重构挡住（`remove_tree` 未挂进 mod.rs ⇒ 编译不过 ⇒ **非我方**）⇒ 库级已绿、门已绿，
    **二进制真证待共享树恢复后补**（配方：重建 `nt-crystal-serve` 后
    `capability-call 'NT-MIND::trade::trade_production_logistics' '{"op":"aql_plan","lot_qty":100,"level":"GII","aql":2.5}'`）。
  - **运行期清单可执行数 2 → 6**（8 条里 6 条）⇒ 只剩 2 条：
    `trade_finance_compliance`（仅声明）与 `foreign_trade_full_cycle`（脚手架：入口在、业务阶段未实现）✓。
- [x] **第三十一次执行（2026-10-21：全链路脚手架定级审计 + 产品侧「已起草待审」状态）**：
  - **只读审计把 `scaffold` 标签定性为准确** ✓：FT01–FT17 **17/17 段全是注释占位**、
    处理器注册表**生产侧空**、返回值恒为空的 `TradeResult::default()` ⇒
    **不改标签**（改了就是擦掉唯一诚实的描述，且金丝雀会把它记成「真被用过」）✓。
  - **查出一处接线机制缺口**：`run_phase` 只在 7 个阶段被调用 ⇒ 其余 **10 段根本不查注册表**
    ⇒ 将来注册了处理器这 10 段也不会执行 ⇒ 补实现顺序已写进模块头 ✓。
  - **修掉两处不实记录** ✓：`api.rs` 的注释原说「返回包含 lessons_learned 与 knowledge_updates
    的完整 TradeResult」⇒ 实为恒空；`full_cycle.rs` 的模块头原说「编排 3 个 Notable 子技能」
    ⇒ 代码一次都没调 ⇒ 已改成诚实表述 + FT01–FT17 归属/现状表 ⇒ 提交 `76523efd2` ✓。
  - **产品侧：outbox 加「已起草待审」状态** ✓（产品仓 `af1a353`，71 commits）：
    草稿与排队消息**同源**（同一构造体 ⇒ 渲染/收件人校验/附件一致 ✓）、
    **投递口只取 `queued`** ⇒ 草稿天然不会被发 ✓、**放行是唯一入口**（非草稿一律 400 ✓）、
    审计多两个动作（`outbox.draft` / `outbox.approve` ✓）、控制台草稿行给「Approve for sending」✓。
  - **SQLite 不能就地放宽 CHECK** ⇒ 迁移 `023` 照 009 的同款做法**重建表并搬行** ✓
    ⇒ `schema_version` 22 → **23** ✓；产品测试 **530**、clippy 净、OpenAPI **105 paths** ✓。
- [x] **第三十二次执行（2026-10-21：威斯迪 42 节点 → 产品对照表；N1 落地：报价与采购订单进队列）**：
  - **来源**：`/Users/neo/Downloads/河南威斯迪业务部全流程节点清单.docx`
    （五大阶段 42 节点 ＋ 责任岗位/部门/时效/输出 ＋ 五条红线）⇒ 用 stdlib 解
    `word/document.xml`（无第三方依赖）逐节点取到 ⇒ **42 节点全表 + 5 条红线全表** ✓。
  - **先定边界（这一步决定后面怎么做）**：这 42 个节点是**租户的数据**
    （部门/岗位/时效/门槛/红线）⇒ **不写进产品代码** ⇒ 产品负责「节点怎么被记录、提醒、交接」，
    租户负责「节点是什么、谁做、多久做完」⇒ 对照表里逐条标了「落点 = 哪个机制」✓。
  - **对照表落库**：产品仓 `docs/FLOW-NODES-WEISTDI.md` ⇒ 逐节点覆盖状态
    （已覆盖/部分/缺）＋ 五条红线的产品现状 ＋ **缺口编号 N1-N8** ＋ 下一步顺序 ✓。
  - **N1 落地**（对照表查出的第一件事）：**报价与采购订单此前没有下一步步骤**
    ⇒ 威斯迪的阶段二（询价与报价）与阶段四（订单执行与发运）在操作员的统一队列里
    **根本看不见** ⇒ 领域层加 `quote_steps(quote, has_contract)` 与
    `purchase_order_steps(order)`（新动作键 `accept`/`approve`/`convert`/`confirm`/`receive`）、
    存储层队列加两类、`GET /v1/next-steps/{kind}/{id}` 加 `quote`/`purchase_order` 两个 kind、
    OpenAPI 的 kind 枚举同步 ⇒ 产品 **535** 测试绿 ✓；**变异探针**（把两类从队列摘掉）
    **见红** ⇒ 用**本轮现取的备份**还原 ＋ 重读 ⇒ 再跑绿 ✓。
  - **一条诚实的取舍**：报价的「起草合同」步骤**不改变报价自身** ⇒ 领域函数是纯的、看不到别的记录
    ⇒ 由**调用方**告知「合同是否已存在」⇒ 写在函数注释与模块头里 ✓。
  - **分支**：产品仓 `feature/flow-nodes-weistdi-2026-10-21`（`dbf4014`）⇒ 待 cherry-pick 进 `main`。
- [x] **第三十三次执行（2026-10-21：金融合规能力接线 —— 入口/serve 三处/意识核心 + 运行期清单）**：
  - **子代理交付**：`finance_compliance.rs` **876 行纯增量**（0 删除）⇒ 6 个 op 跑**真实引擎**、
    3 个 op（`verify_settlement` / `declare_tax_refund` / `reconcile_accounts`）**故意不接**
    （引擎是空占位 ⇒ 接上等于把「什么都没干」报成成功）⇒ 隔离 worktree + 独立 target 下 **33 测试绿** ✓
    ⇒ 提交 `97f7805a3` ✓。
  - **主窗接线**（`799634324`）：入口 `nt_capabilities.rs` ＋ serve 三处 ＋
    **意识核心路径**（`consciousness_runtime.rs`）—— 顺带补上**生产物流**那条在意识核心路径的同款缺口 ⇒
    四处都调 `ensure_*`（幂等）⇒ 运行期清单改 `executable` ＋ 补 `input_schema`（6 个 op 的闭集）✓。
  - **两处不实记录已改**：① `tree_dispatch.rs` 的模块头原写「其余 3 个顶层执行器数为 0 ⇒ 不注册」
    ⇒ 已改成「各自在自己那层自注册」并写清**为什么不进本文件的 `pairs`**
    （对账门判据 (c) 与编译期清单的 `DeclaredOnly` 相扣）✓；② 阻塞表里那三条的 reason 原写
    「顶层执行器数为 0」⇒ 已改成「执行器已就位，**编译期清单**落后」✓。
  - **门**：`check-executor-registry.sh --strict` **PASS（7 条对账一致）**、
    `check-trade-plugin-wiring.sh --strict` **PASS**、`nt_molt.py --check` **OK（96 条在账）**、
    `nt_registry_audit.py --strict` **PASS** ✓；归属门 `check-commit-attribution.sh` rc=0 ✓。
  - ⛔ **未验证**：共享树此刻 **428 个文件是另一个窗口的在途改动**（`nt_core_capability_tree` 等）
    ⇒ **编译与测试未能在共享树跑** ⇒ 接线本身是文本改动（4 个调用点 + 2 个 JSON），
    但**必须**在干净检出里补一次 `cargo test -p neotrix --lib nt_act_trade`（配方见下）。
- [x] **第三十四次执行（2026-10-21：产品侧两条分支合入 `main` ＋ 契约文档的重复键判红）**：
  - **子代理的「询盘回话」合入** ✓（`301f92e` → cherry-pick 冲突只有 `docs/ROADMAP.md` 一处，
    手工解）⇒ 回话产出 **outbox 草稿**（`drafted`），投递口只取 `queued` ⇒ 草稿天然不会被发 ✓。
  - **主窗复核后补两处**（子代理标为待复核的项）：
    ① **「该回话的时候」才允许回话** ✓：领域加 `InquiryStatus::accepts_a_reply`
    （`Valid`/`Allocated`）⇒ 存储层拒绝（**409 `inquiry_not_ready_for_reply`**，
    **不留草稿**）⇒ 与产品其余端点一致（筛查/指派/登记都按状态机设闸）✓；
    ② **询盘不存在 ⇒ 404**（此前全局映射成 400）⇒ **顺带删掉 handler 里的多余预查**
    （一次查询即可，404 与 409 由存储层错误区分）✓。
  - **产品侧「报价与采购单进队列」也合入** ✓（`67daf69` 合并）⇒ 队列 4 类 → **6 类** ✓。
    冲突处理：`next_steps.rs` 的**模块头两条规则都保留**（回话是待办 ＋ 报价的合同步骤
    是唯一不改自身状态的步骤）⇒ 规则文档与代码一致 ✓；`api_e2e.rs` 改为**以 HEAD 版为底
    + 精确插入我的那条测试**（拼接式解冲突曾丢掉一个括号 ⇒ 报「unclosed delimiter」）✓。
  - **契约文档的重复键 ⇒ 判红** ✓（产品侧）：`scripts/check-openapi.py` 改用**拒绝重复键**的
    加载器 ＋ `--selftest` 合成夹具（死/活两态）⇒ **当场又查出两处真缺陷**：
    `NewOutboxMessage` 两个 `properties:` 块（**`draft` 字段在生效 schema 里消失**）
    ＋ `/v1/purchase-orders/{id}/invoices` **定义了两次**（少一个响应）⇒ ⇒
    **路径数不变这件事本身证明了「路径数绿 ≠ 契约对」** ✓。
  - **产品仓现状**：`main` **79 commits**、工作树干净、**543 测试**绿、clippy 净、fmt 净、
    OpenAPI **106 paths** ✓、CHANGELOG 已补（Unreleased 段按 Added/Changed/Fixed 排序）✓。
  - ⚠️ **台账生存检查（当场实测到一次回退）**：本窗 `cd3de6073` 提交里的贸易账目
    （`trade-domain-missing-executors` 的现状段）**已被别窗基于旧 HEAD 的整文件提交静默回退**
    ⇒ 「提交成功」≠「你的内容还在 HEAD」⇒ ⇒ 本轮已**重加**并按新立规逐条复验
    （`git show HEAD:TODO.yml | rg -c '<条目 id>'`）✓。
  - ⚠️ **本次提交带上了他窗已暂存的 2 条台账条目**（`neobot-skill-body-readout` /
    `neobot-skill-frontmatter-blockscalar` ＋ 计数 99→101）⇒ 内容完整、无回退
    ⇒ 按 AGENTS.md「要提交的文件若含非本会话改动，**要么移出工作树要么说明**」取**说明**路径；
    另：共享树里 `TODO.yml` 的**工作树副本曾是旧版**（缺他窗那 2 条）⇒ 已从 index 复位
    （该副本无任何独有内容，复位不丢东西）⇒ 提交走**临时索引**（`nt_commit_safe.sh`）⇒ 共享 index 不动 ✓。
  - ⚠️ **下一手的新配方（此前没写过）**：等 `market.rs` 脱手、把这三条改成 `Executable` 之后，
    对账门判据 (b)「声称 Executable ⇒ 必须在本文件 `pairs` 里」会**当场报红**（它们是自注册）
    ⇒ ⇒ **门必须先学会认自注册模式**（认「同一 id 在其能力自己的模块里有 `ensure_*_dispatcher`
    且被入口/serve/意识核心调用」为已接线），**再**改清单 ⇒ 顺序反了就是自己把自己挂上；
    判据变更须配 `--selftest` 合成夹具（死/活两态都要判对）＋ 变异证据。
  - ⚠️ **提交归属如实记录**：本轮 `2bc157535` 里 `TODO.yml` 的 diff 有 **790 行**（448+/360-），
    而**没有一行是新增条目** ⇒ 那是**他窗把整个 TODO.yml 重排/重排版**，
    被我的 `--only` 提交**一起带走**（取工作树内容 ⇒ 反向夹带，本会话第三次）⇒
    **已核对**：`molt` 门绿（80 条在账、`total_items` 与实数一致 ✓）、条目未丢 ✓ ⇒
    归属不是「我改的」，**不追改历史**，只在此说明 ✓。
  - ⚠️ **收工时 `molt` 门红（本窗无责）**：他窗正在改 `TODO.yml`，此刻文件是**坏的 YAML**
    （第 6/10 行）⇒ `nt_molt.py --check` 解析失败 ⇒ **本窗提交时它是绿的**（80 条在账 ✓），
    红是他窗的在途状态 ⇒ **不碰他的文件**（碰了会与他打架）⇒ 接手者若见红，先看是不是在途编辑 ✓。
- [x] **第三十五次执行（2026-10-21 晚：收尾交接 —— 后续任务与核心建议落账 ＋ 经验吸收 ＋ 收尾义务）**：
  - **台账落账**：`TODO.yml` **新增 8 条**（116→124）——
    `trade-product-object-drafts`（N3 对象动作产出草稿：询价给采购/催尾款/生产同步；机制已就位但对象动作没接上）·
    `trade-product-policy-checks`（N4 政策型校验：利润率下限/交期下限/评审否决，对应红线 3/4/5；门槛是租户数据，产品只负责校验与拒绝）·
    `trade-product-sla-and-redaction`（N2 逐节点时限 ＋ N5 字段级保密：成本/供应商按角色脱敏，**服务端返回即脱敏**；对应红线 1/2）·
    `trade-product-customer-receivables`（N7 客户侧预付款与应收台账缺位：节点 27/37/38）·
    `trade-product-extension-as-client`（扩展改造成产品客户端；须先补写端点的幂等键/审计归因/审批三项）·
    `trade-product-full-cycle-17-stages`（全链路 17 阶段：先补 10 处 `run_phase`，再接已有执行器）·
    `trade-product-g0-decisions`（产品 G0 决策 Q1–Q7 需用户拍板：试点客户/目标市场/定价/数据驻留/密钥托管/首发范围/内嵌域处置）·
    `trade-platform-clean-checkout-verify`（平台侧接线在干净检出上未验证）⇒
    **更新 1 条**：`trade-product-market-manifest-sync`（复测后配方简化，见下）⇒
    `nt_molt.py --check` **OK（124 条在账，advisory 0）** ✓、`yaml.safe_load` 解析通过 ✓、
    `total_items` 与实数一致（124 = 124）✓。
  - **清单漂移复测（2026-10-21 晚，21:0x）**：`nt_registry_audit.py --strict` **rc=0**
    （输出 `market: json=9 compiled=7 runtime_only=2`）、`check-executor-registry.sh --strict` **PASS**
    （7 条 / 声称可执行 6 / 阻塞记录 1）⇒ ⇒ **上轮担心的三条漂移已消**（HEAD 的 `market.rs` 已把
    `trade_product_spec` / `trade_production_logistics` / `trade_finance_compliance` 改成 `Executable`
    并补了 op schema；对账门也已扩面到「认各层自注册」）⇒ **剩下 2 条** 就是
    `trade_product_queue` 与 `trade_product_customers`，而它们的**本地派发器就在**
    `tree_dispatch.rs` 的 `pairs` 里（:364-365）⇒ ⇒ **配方比原写的那条更简单**：
    在 `market.rs` 加两条 `Executable` 条目 ＋ 补 `input_schema` 即可，**判据 (b) 不必再扩面**
    （原配方担心的「自注册不在 pairs 里」只适用于已修的那三条）⇒ ⛔ 仍阻塞：`market.rs` 在共享树里
    仍是他窗在途（`git status` 为 `MM`）⇒ 等脱手再落，已写进条目 ✓。
  - **经验吸收（第六手 6 条）**：契约里的重复键必须判红（YAML 取最后一个 ⇒ 字段静默消失）·
    能力动作的前置状态闸要在写任何东西之前判定且不满足时**不留痕**（409 ＋ 不留草稿）·
    守卫型步骤不满足要**整步拒绝并回滚**（静默跳过会让阶段落后）·
    领域函数保持纯，「隔壁对象在不在」由调用方把事实传进来（`quote_steps(quote, has_contract)`）·
    子代理交付的实现仍要主窗复核**产品判据**（本轮子代理的「回话」漏了状态闸与 404）·
    交接件盖了章又改内容 ⇒ **改后必须重新盖章** ⇒ ＋ **6** 条 route ⇒
    `route-verify --clean` → **0 ghost**，routes **351**，KB 条目 **1410** ✓。
  - ⛔ **二进制级真调用证明仍未取到**（如实记账）：子代理在干净检出 ＋ 独立 target 构建
    `nt-crystal-serve` 的那一步**没有产出二进制**（2026-10-21 晚核：临时树里无 `target` 目录、
    无 `nt-crystal-serve` 产物）⇒ 当前只能声称「**登记与接线在库级成立**」，
    不能说「真跑一次拿到真实输出」⇒ 已登记为 `trade-platform-clean-checkout-verify`，
    验收含「干净检出 ＋ `cargo test -p neotrix --lib nt_act_trade` ＋ 二进制级 `capability-call`」。
  - **产品仓本轮无改动**：`main` **80 commits**、工作树干净、**543 测试**绿（本轮只落账与吸收经验）。
  - ⚠️ **本轮没有碰他窗在途的 `.rs`**：共享树 304 个脏文件（其中 `nt_act_trade/` 6 个）**全是他的** ⇒
    本窗只改了 `TODO.yml` ＋ 本交接件两个文件。
- [x] **第三十六次执行（2026-10-21 晚：标准数据表格式 ＋ 对标主流系统的节点承载 ＋ 企业真实数据进系统 ＋ 二进制级真证）**：
  - **用户口径的转向（本轮的关键输入）**：G0 的 Q1–Q7（试点客户/目标市场/定价）**不是决策题**，
    而是**系统的数据表** —— 「你做的是一个系统，这些都是之后要存储展示的数据」⇒
    本轮把「客户流程清单」从散文变成**表**，并把「主流外贸系统的优秀设计」对标成**节点承载方式**。
  - **对标富通天下（实测，非推测）**：证据在 `/Users/neo/Downloads/wsd/外贸agent/data/raw/`
    （上一窗登录抓的）。查出它的真实设计：跟进步骤字典 34 行 12 个名字（步骤×业务类型才是节点）、
    客户列表 18 条**列定义**（字段键/中文名/类型/取值字典/是否重要可编辑全局可见）、
    客户记录 44 字段（**节点状态挂在客户对象上**：flowStep ＋ nextRemindTime ＋ recentlyFollowTime
    ＋ activity ＋ approvalStatus ＋ 公海私海/转移记录）、字典（来源 76/类型 14/等级 8/业务 25/国家 272/
    跟进阶段 34/产品 312）。⇒ 结论：**它是 CRM 深度，没有单证/报关/收汇核销** ⇒ 我方不能只抄它。
  - **产品侧交付（独立仓 nt-trade，3 个提交）**：
    ① **迁移 024–026**：十张标准表（`tenant_processes` / `tenant_flow_nodes` / `tenant_positions` /
       `tenant_policy_rules` / `tenant_red_lines` / `tenant_field_visibility` / `tenant_markets` /
       `tenant_price_lists` / `tenant_field_defs` / `tenant_dictionaries` + 取值表 + `customer_receivables`）
       ＋ **客户承载列**（来源/类型/等级/业务类型/国家码/时区/归属/公海私海/当前阶段/提醒时间/最近活动/
       审批状态/自定义字段）＋ 业务员工号与邮箱。
    ② **`docs/DATA-TABLES.md`**：标准数据表格式（唯一说明）＋ `docs/PROCESS-NODES.md`：
       **三层节点模型**（L1 主线 12 节点状态机 / L2 部门流程节点 55 个 / L3 单证链 11 环）
       ＋ 与富通天下、小满、UCP600、报关单要素、退税三单、ISO 2859-1 的逐条对标。
    ③ **防漂移门**：格式文档与 schema 逐字对账（`crates/trade-store/src/table_spec.rs`）⇒
       **变异探针已证其会红**（文档类型改一处 ⇒ 红；节点用未声明的角色槽位 ⇒ 红）⇒ 还原后重读再跑绿。
    ④ **导入入口**：`POST /v1/tenant/seed`（admin，一次事务，upsert 语义，违规文档整份 400 拒收）
       ＋ 域层 `TenantSeed` 校验 ＋ 契约 107 paths。
    ⑤ **企业真实数据进系统**：`scripts/make-tenant-seed.py` 把抓取数据转成租户种子
       （`docs/templates/tenant-seed.json`：21 名业务员、400 家客户、783 个字典取值、55 个节点）
       ⇒ 并**当测试源**（`crates/trade-api/tests/tenant_seed.rs`：导入→列表→维度对得上→
       重复导入不增行→违规文档整份拒收→非管理员被拒）。**两个源数据坑已记在生成器里**：
       `nextRemindTime` 是**相对期限**（还剩-5天，负数＝逾期）⇒ 转绝对时间；
       字典有**重复 code**（COUNTRY_REGION 2 条、CONTINENT 6 条）⇒ 去重并报数，不静默丢。
  - **平台侧：二进制级真证已拿到**（此前记「未取到」，按纪律在原处改判不删原判）：
    干净检出（git archive 0d305a6f2 ⇒ 5227 文件 hash 一致）＋ 独立 target ⇒ 真实 `nt-crystal-serve`（85.7 MB，
    sha256 47d7e482…，构建 124m50s）⇒ 生产物流 aql_plan 真实 ISO 表结果（7 组入参逐组落格子）、
    产品规格真实知识包、跨进程两条能力「未配置时显式失败」与「产品起服后拉到真实数据」
    （且与产品自己的 SQLite 独立对账）、负向对照全 fail-closed、对账门 PASS 且注入假 Executable 会红。
    **仍未取二进制级证据的**（不得声称）：其余 8 个 op、quote_negotiation、full_cycle、trade_kb、office、
    financial_compliance、**金丝雀**、以及同服务的 HTTP 面。
  - **平台侧新查出的真缺陷**（新台账条目 `nt-crystal-serve-capability-call-exit-zero`）：
    `nt-crystal-serve capability-call` **派发失败时仍返回退出码 0**（错误被序列化进 JSON，
    没走到 main() 的 Err 分支）⇒ 只看退出码的脚本会把「没成」读成「跑过了」⇒
    这是本仓记过多次的「失败静默」的一个新实例。
  - **共享树插曲（如实记录）**：本窗两次写 `TODO.yml` 时与别窗的在途编辑相撞（第一次写入被覆盖、
    此刻 YAML 是破的）⇒ 第二次改为「写完立刻用临时索引提交」（`a8c295c1e`）⇒ 台账生存检查逐条验过。
- [x] **第三十七次执行（2026-10-22：并行三线 —— N3/N4/N5 落地 ＋ 平台退出码缺陷修好并二进制级证明）**：
  - **本轮的用户口径**：「按照核心建议并行执行」⇒ 三条产品线 + 一条平台线**同时**开工，
    各自在独立 worktree 里做，文件集互斥（共享文件用**指定锚点**分区），主窗统一合并与验证。
  - **产品侧三条线（都已合入 main，全部有先红后绿与变异探针证据）**：
    ① **N3 对象动作产出草稿**（`d0118e8` → 合并 `f625eed`）：一条**通用**路径
       `draft_object_message`（对象引用 ＋ 动作 ＋ 模板 ＋ 收件人 ＋ 载荷）⇒ `drafted` 草稿；
       **回话与跨部门消息共用同一个写点** `write_drafted_message` ⇒ 同一渲染、同一收件人校验、同一附件；
       动作不满足即 409 且**不留痕**；端点 `POST /v1/objects/{kind}/{id}/messages`。
    ② **N5 字段级保密**（`faa3f70` → 合并 `9d276fc`）：**服务端响应塑形**（visible 原样 /
       masked 值被扣住 / hidden 键不在响应里）；缺省裁决＝**缺规则不等于放行**（成本价/供应商/
       租户自定义列对 sales 打码、对 viewer 不返回，租户自己的规则永远优先）。
    ③ **N4 政策型校验**（`a86196a` → 合并 `b458118`）：域层四个**纯**规则 ＋ 存储层读租户规则
       ⇒ 报价接受/转合同、合同签署三处**动作前**判定，违规 ⇒ 409 ＋ 违规标识 ＋ 中文原因 ＋ **不写库**。
  - **合并里的两处「语义并集」**（不是机械取一边）：
    - `routes.rs`：两条线各自重构了同一个种子端点 ⇒ 合成一个 `TenantSeedRequest`（三段并列：
      `field_visibility` / `policy_rules` / `price_lists`）＋ 一个 `TenantSeedOutcome`（三个计数），
      handler 重写为一个函数（先校验三段，再按序写入）。⛔ 过程中我一度把函数签名压掉、
      又插出**三份重复的 `TenantSeed` schema** ⇒ **是本仓自己那道「拒绝重复键」的契约门当场抓到的**
      ⇒ 重建为一份（这条门第一次在真实合并里派上用场）。
    - `openapi.yaml`：三段请求属性与三个 schema 的层级要对齐（属性 8 空格、schema 4 空格），
      不能机械拼接。
  - **平台侧：派发失败仍退出 0 的缺陷已修好并**二进制级**证明**（`47b3aaf34`）：
    根因是错误被序列化进 JSON、没走 `main()` 的 Err 分支 ⇒ 抽出纯函数 `dispatch_outcome`
    （失败即进程失败，退出码给机器、文本给人）＋ 单测 ＋ **变异探针**（改坏 ⇒ 红 ⇒ 本轮现取的备份还原
    ⇒ 重读确认 ⇒ 再跑绿）；**二进制级前后对照**（干净检出 0d305a6f2 ＋ 独立 target 构建的
    `nt-crystal-serve`）：同一个「产品未配置」场景 **修前退出码 0、修后退出码 1**，JSON 形状不变；
    成功路径仍 0、未知能力仍 1。**已查消费方**：仓内没有任何 shell/脚本/CI 步骤调这个 CLI；
    同服务的 HTTP 面早已把派发失败映射成 500 ⇒ **缺陷只在 CLI 面**。台账条目已退场。
  - **产品侧终态**：`main` 合并后 **620 测试全绿**、clippy 净、fmt 净、OpenAPI **110 paths**。
  - **台账**：`trade-product-object-drafts` / `trade-product-sla-and-redaction`（N5 已做、N2 未做）/
    `trade-product-policy-checks` 三条更新 ＋ `nt-crystal-serve-capability-call-exit-zero` 退场
    ⇒ 152 条在账（`nt_molt.py --check` 绿）。⚠️ 本轮又撞上一次**整文件台账相撞**（第一次写入被别窗覆盖、
    当时 YAML 是破的）⇒ 第二次改为「**写完立刻用临时索引提交**」⇒ 生存检查逐条验过。
- [x] **第三十八次执行（2026-10-22 晚：产品 N2/N7 落地 ＋ 平台 17 阶段接线补齐 ＋ 实施方案表（2 人版））**：
  - **产品侧**：**N2 逐节点时限**（`a2d4de5` → 合并 `b621e26`）＝ 域层 `step_deadline` 纯函数
    （`NextStep` 带 `due_at` ＋ `overdue`）＋ 存储层 `node_sla.rs` 读租户的 `sla_hours`
    ⇒ next-steps 六类记录都带到期时间；新端点 `GET /v1/tenant/overdue-steps`。
    **N7 客户侧应收台账**（`818c47b` → 合并 `c7cdfb8`）＝ 登记/到账/核销/列表 ＋ 状态推导 ＋ 按币种合计；
    客户与合同的读路径多一个 `receivables` 键（待收合计、按币种、下一步该做什么）⇒ 金额服从租户可见性规则。
    合并只撞一处 `openapi.yaml`（两边都按约定插在 `PolicyRule:` 之后 ⇒ 同级并列保留）。
    **产品仓终态：655 测试绿、clippy 净、fmt 净、契约 115 paths。**
  - **平台侧**：**17 阶段每段都查一次处理器注册表**（`628526116`）—— 补上原先不查的那 10 段
    （FT02/04/06/08/09/11/12/13/15/16）；`PhaseRegistry` 记 queried ＋ 新增
    `execute_trade_full_cycle_with_registry`（旧签名不变）；三条新测试断言「17 段都查过」且
    「查询序列与处理器所见序列逐位相同」，变异探针（把 FT02 改成 FT11）⇒ **3/3 全红** ⇒ 非空过。
    ⚠️ **但业务逻辑一段没补**：17 段仍是注释占位、没有任何地方注册处理器、生产路径行为与改前一致
    ⇒ FT11/12/13 的引擎方法本身还是空占位（订舱/报关/提单无外部系统）⇒ `scaffold` 标签与
    「阶段→谁做→现状」表**一字未动** ⇒ 这一条在台账里**仍开着**。
    ⚠️ 共享 index 此刻有别窗的暂存 ⇒ `git cherry-pick` 被拒 ⇒ 改用「**打补丁 ＋ 临时索引提交**」
    （共享 index 不动）⇒ 这条配方本轮再次有效。
  - **实施方案表（2 人版）**：客户明确「实际 2 人，一个开发，一个组长」⇒ 原来的 3.5 人版**作废**，
    按 2 人重排：开发一条实现流（串行）＋ 组长一条并行流（评审/口径/验收/发布/控制台）；
    承诺范围从 109.5 人天压到 **73.0 人天**（46 条任务），**10 项 23.5 人天划到上线后（P7，2027-02 起）**，
    逐项写清为什么后置；产能表按 2 人 × 70% 折算（峰值 98.6%，无超配）；
    生成器自检抓到并修掉四类真问题（10 月把已花掉的工时算进未来产能 · 两个任务跨周末 ·
    培训排在上线之后 · 11 月 112% 超配）。产出：
    `/Users/neo/Downloads/外贸电商系统全流程技术实施方案-2026-10-22.xlsx`（8 页签）。
- [x] ⛔ 2026-10-20 用户新规「源码不推 GitHub」已落地：`nt-trade` 无远端，本地 `push.default=nothing`，README/ROADMAP 已写明分发策略。
- [x] **上线测试实跑（2026-10-20 晚，ROADMAP G1-D1/D3/D9 退场）**：
  - 装上容器运行时（Colima + Docker 29.5.2 + Compose 5.6.0，linux/arm64，4 vCPU / 6 GB）；
  - 产出**独立项目源码发布包** `~/Downloads/nt-trade-release-0.1.0`（54 文件 + `BUNDLE-MANIFEST.txt` 逐文件 SHA-256），
    构建器 `scripts/make-release-bundle.sh`、验收套件 `scripts/go-live-check.sh`、一键演练 `scripts/go-live-run.sh`；
  - 对发布包真跑上线演练（**连续两跑绿**）：build 9–12s · 验收 **20/20 通过** · backup 1s · restore 4–6s ·
    合计 91–103s；API 容器 UID 10001、只读根、`cap_drop: ALL`、**不发布端口**，Caddy 发布 80/443；
    发布包 53 个文件逐个 SHA-256 校验通过；记录 `nt-trade/docs/GO-LIVE-TEST.md`。
  - 演练抓到并修掉的真问题：① 未知路径返回框架空 body（破坏「所有失败同一 JSON 信封」）→ 加 fallback + E2E + 变异验证；
    ② 演练脚本自身 Compose 命令写成字符串，首跑即挂；③ 验收故意打满限流把后续断言打成 429 → 改为重试等窗口；
    ④ **超大 body 间歇性 502**（上游提前 413 断连 ⇒ 代理把 upstream reset 变成 502，Caddy 日志 `broken pipe` 取证）
    → 限额前移到边缘层（Caddy `request_body`，需 Caddy≥2.10，镜像升到 `caddy:2.10-alpine`）；
    ⑤ 绑定挂载的 Caddyfile 改了**不会**重建容器（旧配置继续服务）→ 演练用 `--force-recreate` + 断言「运行镜像 == 刚构建镜像」；
    ⑥ 就绪只看容器 health 会漏「端点还没监听」→ 改为等 `/healthz` 真正应答。
- [x] 真实进程冒烟（此前）：`/healthz` 200、`/readyz` 200、无 token 401、坏 token 401、有效 token 200、创建 201、列表持久化、loopback bind、CSP/request-id 头。
- [x] `nt-trade` 文档：`ARCHITECTURE`、`DEPLOYMENT`、`BENCHMARK`、`MIGRATION-INVENTORY`、`SECURITY-BASELINE`、`RUNBOOK`、`ROADMAP`（状态快照 + 完整后续任务清单，G0–G9 共 7 组）、**8 个 ADR**（本轮 +0007 队列 +0008 会话规则）、独立切割 lessons。
- [x] 部署骨架：Dockerfile（多阶段、UID 10001）+ Compose（`read_only: true`、`cap_drop: ALL`、**API 不 publish 端口**，Caddy 才 80/443）、Caddyfile（Caddy v2.8.4 `caddy validate` 通过）、`.env.example`、smoke/backup/restore 脚本、Makefile、GitHub Actions。
- [x] 经验吸收：cycle `2026-10-20-trade-cut` 现有 7 条 branch；新增计数口径纠正 + 配置校验经验，route 已挂，`route-verify --clean` 清理 0 ghost（177 routes remain）。

## 4. 正在改的文件（关键！逐个列）

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| `/Users/neo/Downloads/nt-trade/**` | 独立仓，工作树干净；**80 个提交**（本轮 +3：`a164c8e` / `1a9281d` / `89e77f9`；此后主窗补了 `32ca398` 等） | 是（已在 nt-trade 提交） |
| `docs/sessions/2026-10/handoff-trade-cut-2026-10-20.md` | 本交接件 | 是（NeoTrix 仅此文件） |
| `TODO.yml` | **第三十五次执行**：新增 8 条 ＋ 更新 1 条（116→124）⇒ `molt` 门绿 | 是（本轮唯一改的台账文件） |
| `docs/architecture/absorption/OPENDESK-UNIFIED-QUEUE-2026-10-21.md` | 本轮吸收记录（新增） | 是（已提交 `4d86fa303`） |
| `docs/architecture/sim/SIM-69-OPENDESK-UNIFIED-QUEUE-2026-10-21.md` | 本轮 SIM（新增） | 是（已提交 `4d86fa303`） |
| `docs/architecture/sim/SIM-PROTOCOL.md` | 登记表末尾追加 SIM-69 一行 | 是（已提交 `4d86fa303`） |
| `docs/architecture/core/NEOTRIX-MASTER-BLUEPRINT.md` | D-13 索引追加一行 | 是（已提交 `4d86fa303`） |
| NeoTrix 内嵌贸易源码 | 本窗未改；旧补丁已回滚 | 否（旧计划冻结） |

**明确不属于本窗、未提交的共享 WIP**（不要当成本窗成果）：

- `neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_pipeline.rs`
- `neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_store.rs`
- `.neotrix/capability_registry.json`（experience absorb 会自动写；本窗吸收也触发了写入，但它此前已被他窗修改）
- `TODO.yml`、`desktop-ui/*`、`crates/neotrix-neobot/*`、`crates/nt-core-capability-tree/*` 等他窗 WIP

## 5. 下一步（按优先级排序）

**完整清单以 `nt-trade/docs/ROADMAP.md` 为准**（状态快照 + G0–G9 分组任务 + 关键路径/波次 + 反重复规则）。以下只是入口顺序：

0. **【2026-10-21 晚新增】产品侧 8 条后续已落进 `TODO.yml`**（116→124，`molt` 门绿）⇒
   **接手者从台账读，不要从本件读**（本件会老）：N3 对象动作产出草稿 · N4 政策型校验 ·
   N2 ＋ N5 时限与字段级保密 · N7 客户侧应收台账 · 扩展改造成产品客户端 ·
   全链路 17 阶段 · 产品 G0 决策（**需用户拍板**）· 平台侧干净检出验证。
   逐条的落点、判据与成本都写在台账条目的 `evidence` 里。
1. **G0 决策闸门（7 条，需用户/产品拍板）**：远端与分支保护、首个试点客户与目标市场、部署形态与定价、内嵌贸易域处置、数据驻留与合规、密钥托管、首发范围。**这些不落，后面全是猜。**
2. **G1 交付可信度（容器/TLS/备份恢复已真跑通过）**：D1 容器首部署、D3 备份恢复演练、D9 部署后自动冒烟
   **已于 2026-10-20 实跑通过**（验收 20/20，记录 `nt-trade/docs/GO-LIVE-TEST.md`）；
   余下：**D2 公网 ACME 签发**（演练用内部 CA）、~~D5 负载基线~~（**已实跑** ✓：
   A 场景 p95 346.9ms → **2.58ms**、吞吐 → **36,594 rps**；⚠️ 压测与 API **同机** ⇒ 数字是下限）、
   ~~D6 镜像 digest/SBOM/audit~~（digest 已按注册表核对固定、CI 增 SBOM 作业，**尚未在 CI 实跑**）、D7 主机加固、
   D8 tag 与回滚实跑、D10 异地加密备份、D11 公网暴露面扫描。
3. **G2 身份**：users/OIDC + token CRUD/expiry/吊销 + 每用户审计归因；当前只有共享 bootstrap token，不可对外销售。
4. **G3 数据地基**：Money 整数化、汇率快照、事务与变异探针、幂等、库存台账、三单匹配、审计 outbox/哈希链、分析口径、OpenAPI 从路由派生。
5. **G4/G5 业务纵深与外贸专属**：contacts → inquiry/RFQ → 报价 PI → 合同 → supplier/PO → 履约 → 收款 → 库存 → 邮件/导入导出/报表；落地成本、合规筛查、多币种对账。
6. **旧计划收尾**：在 owner 确认后，把 `TODO.yml` 与旧 trade handoff（`handoff-2026-10-18-trade-procurement-p2.md` 等）标记为 frozen/superseded；本窗因共享台账未改 TODO。
7. **d3 worktree**：`.worktrees/d3verify1020` 仍有 2 个贸易文件未提交、近 3h 有活动；`/private/tmp/nt_batch13/wt_lib_test.log` 显示 `14325 passed; 0 failed`、`wt_lib_test_rc=0`。**不要手删**；先确认归属，再走 `nt_worktree_gate.sh prune`。
8. **本轮新增的两条（来自 SIM-69 的 tripwire，日期 2026-11-04）**：
   ① **控制台接 `/v1/queue`**（G-1）——队列只走 API，控制台仍是四张实体表；
   ② **信用证流程定义绑工作流运行时**（G-2）——目前只有询盘流 raise workflow 事件，
   信用证实例仍靠手工 `POST /v1/workflows/{id}/instances`。

> ⚠️ 与他窗计划不重复：他窗的 `docs/plans/2026-10-20-trade-web-launch-test-plan.md`（L/C/D/E/O 编号）与
> `docs/architecture/misc/roadmap/FOLLOWUP-TASKS-2026-10-20.md`（平台侧 A–F 组 33 条）针对**内嵌路径/平台侧**；
> 对照表见 `nt-trade/docs/ROADMAP.md` §2（逐条标了本仓「已做/部分/未做」与对应任务 ID）。

## 6. 阻塞点

- ~~**Docker 不可用**~~ → **已解除**（2026-10-20 晚装上 Colima + Docker 29.5.2 + Compose 5.6.0，容器路径已真跑，见 §3）。
- **仍未覆盖**：公网域名的 ACME 签发（演练用 Caddy 内部 CA）、负载/soak、多主机 HA、异地备份副本。
- **环境注意**：本机容器运行时是 Colima VM，**VM 挂掉时构建报 `closed pipe`**（看着像 Dockerfile 问题，
  实则是 daemon 没了）⇒ 先 `docker info`，再 `colima stop && colima delete && colima start`。
  本轮 VM 先后被杀三次，根因是**宿主机内存被别窗的 NeoTrix 构建压满**（非本仓问题）；已把 VM 调成 2 CPU / 2 GB
  并预拉基础镜像；演练预检在 daemon 不可达时立刻报「the Docker daemon is unreachable」而不是重试构建
  （该改动当场见效：一次失败从「误导的 closed pipe」变成 1 秒内的可执行提示）。
- **共享主树未提交**：gate 运行时 49 处；写入本交接件后 50 处（本件自身未跟踪）。本窗不能安全提交他窗 WIP；`TODO.yml` 未改。
- **gWorktree gate rc=4**：4 个 worktree 带未提交改动，5 个近 3h 活跃；按门禁不 prune。
- **旧内嵌贸易域仍是 WIP**：`nt_trade_pipeline.rs` / `nt_trade_store.rs` 有他窗未提交改动；产品仓不 copy 它们，迁移前要 owner 确认。
- **【2026-10-21 晚】清单同步仍被 `market.rs` 占着**：他窗在途（`git status` 为 `MM`）⇒ 按文件归属约定不碰 ⇒
  剩下 2 条（`trade_product_queue` / `trade_product_customers`）的配方已简化写进台账条目。
- **【2026-10-21 晚】二进制级真调用证明没有取到**：干净检出 ＋ 独立 target 的构建那一步没产出二进制 ⇒
  当前只有库级证据 ⇒ 台账条目 `trade-platform-clean-checkout-verify` 承接。
- **【2026-10-21 晚】HEAD 自身有一处编译破损**：`tree_dispatch.rs` 的测试用错 `super` 层级
  （在 `mod tests` 里 `super` ＝ `tree_dispatch` 不是 `nt_act_trade`）⇒ **干净检出编不过** ⇒
  他窗工作树里已修但未提交 ⇒ 台账条目 `head-compile-broken-tree-dispatch` 承接 ⇒
  ⛔ 它没进 HEAD 之前，「干净检出跑 `cargo test -p neotrix --lib nt_act_trade`」这条验收跑不了。

## 7. 给接手会话的话

- 先读本件，再 `cd /Users/neo/Downloads/nt-trade && git log --oneline -7 && git status --short`；独立仓应是干净的。
- 读 `docs/DEPLOYMENT.md` 的 “Validation status” 再动手：不要把 Caddy 语法通过当成部署通过。
- 不要从 NeoTrix 内嵌树整包搬代码；按 `docs/MIGRATION-INVENTORY.md` 的 keep/drop/rewrite 表和依赖切割清单做。
- 不要提交 `.neotrix/capability_registry.json`、`TODO.yml`、`desktop-ui/src/main.rs` 等他窗 WIP。
- ⛔ **不要把 `nt-trade` 源码推到 GitHub**（2026-10-20 用户指令，硬规）：该仓只本地开发，`push.default=nothing`；需要服务端副本时走自建 GitLab/Gitea 或内网镜像。
- `/private/tmp/nt_cut/embedded-L01-L02.patch` 是临时参考；若要长期保留，复制到受控归档。
- `nt-trade` 只有本地提交，没有 remote/push；需要时先决定远端与发布 tag。

## 8. 收工自查

### 8.1 worktree 去向

`sh plugins/scripts/ops/nt_worktree_gate.sh check` → **rc=4**（4 个 worktree 脏，5 个近 3h 活跃；gate 运行时主树 49 处未提交，写入本件后 50）。以下为逐字脏路径行（摘要，非完整表头）：

```text
⛔ /private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/nt_shrink_verify
⛔ /private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/nt_verify_wt
⛔ /Users/neo/.local/share/opencode/worktree/97488a/verify1020
⛔ /Users/neo/Downloads/neotrix/.worktrees/d3verify1020
```

`/private/tmp/nt_fix75` 为 **0 dirty**，不在脏列表中；不要把它当成待抢救 worktree。

本会话**新建** worktree：无。既有 `.worktrees/d3verify1020` 不归本窗收；因 dirty + 近 3h 活动，**未 prune**，移交后确认。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `docs/sessions/2026-10/handoff-trade-cut-2026-10-20.md` | 本交接件 | `git add` + `commit --only`；提交 hash 用 `git log -1 --format=%h -- <path>` 取 |
| `nt-trade/**` | 独立产品仓全部改动 | 已在 nt-trade 提交 8 个 hash（见 §3） |
| NeoTrix 内嵌贸易 `.rs` | 本窗未改；L-01/L-02 已回滚 | patch 兜底 `/private/tmp/nt_cut/embedded-L01-L02.patch` |
| `.neotrix/capability_registry.json` | 他窗 WIP；experience absorb 亦自动写入 | **不提交**；留给能力树 owner |
| `TODO.yml` 等 | 他窗 WIP；本窗未改 | **不提交**；owner 确认后标记旧计划冻结 |

### 8.3 门状态

- worktree gate exit code：`4`（原因见 §8.1；非本窗新增 trade 源码导致）。
- NeoTrix `cargo xl`：**未跑**（本窗未改 NeoTrix `.rs`）；`nt-trade` 跑了 `cargo test --workspace`（22 passed）、clippy、release build。
- 分层/命名门：本窗未改 NeoTrix 代码，未跑；不声称绿。
- `nt_lock_audit.py`：本窗未改 NeoTrix `.rs`，未重跑；不沿用旧值作为本窗证据。

### 8.4 记录硬核验

- [x] `git cat-file -t` 核 **68** 个 nt-trade hash（**65 个上一轮 + 本轮 3 个**）：全部 `commit`。
      本轮用脚本逐个核并**与 `git log --format=%h` 对差**（不是靠印象）：
      **68 个都在仓库的 68 个提交里，无遗漏、无多余** ✓
      （新增 `a164c8e` / `1a9281d` / `89e77f9`）。
- [x] 时间戳用 `date '+%Y-%m-%d %H:%M:%S %Z'` 现取：2026-10-21 10:08:41 CST。
- [x] 计数复核（**本轮用显式命令**，可复跑）：
      `find . -name '*.rs' -not -path './target/*' | wc -l` = **44**（全在 `crates/` 下）；
      `find . -name '*.rs' -not -path './target/*' -print0 | xargs -0 cat | wc -l` = **36,664**；
      测试目录（`*/tests/*`）= **3** 个文件。
      ⚠️ 上一轮记的「78 个 `.rs` / 44,239 行」那条命令**省略了路径**（不可复现）⇒
      **不追改原数字**，只追加本轮可复跑的当前值（口径不同，不构成矛盾）。
- [x] Caddy v2.8.4（在 `nt-trade` 根目录）：
  `TRADE_DOMAIN=trade.example.com TRADE_ACME_EMAIL=ops@example.com /private/tmp/nt_caddy_validate/caddy validate --config deploy/Caddyfile --adapter caddyfile`
  → `Valid configuration`（缺 env 会退出 1；命令必须带这两个 env 才可复跑）。
- [ ] 三载体对账：`TODO.yml` 未更新（共享 WIP）；旧 trade handoff 未改；本件为唯一新增交接。**未达「零已完成滞留」**，接手需 owner 确认后收尾。
- [x] 重章：已执行 `stamp` + `verify`（最终 digest 见同名 `.attest` sidecar；本件之后若有改动须重章）。

### 8.5 非作者读

- 状态：**可采信（非作者只读核验 + 缺陷修复复核均 PASS，2026-10-20；会话 `ses_ea8905909ffe0fergXsR1RSdq5`）**。
- 硬断言核验（命令均为只读；详细输出留在核验会话）：

| 断言 | 命令 | 结果 |
|---|---|---|
| 7 个提交（非作者复核时）+ 37 个后续提交（本窗自查） | `git cat-file -t <hash>` | 44/44 `commit` — PASS |
| `nt-trade` 工作树干净 | `git status --short` | 空 — PASS |
| 78 `.rs` / 44,239 行；顶层 43 / 29,236 | `find ... \| wc -l` 等 | 数字一致 — PASS |
| Caddyfile 合法 | 带 `TRADE_DOMAIN`/`TRADE_ACME_EMAIL` 的 `caddy validate` | `Valid configuration` — PASS |
| 零 `neotrix` 依赖 | `cargo tree -p trade-api \| grep -i neotrix`、`grep -ci neotrix Cargo.lock` | 0 — PASS |
| 22 tests | 测试日志 + 源码 mtime 对照 | 8+5+4+5=22，0 failed — PASS |
| d3 日志 | `grep 'test result'` | 14325 passed / 0 failed — PASS |

- 复核：§8.1 脏 worktree 列表、§8.4 Caddy 可复跑命令、§3 Dockerfile/Compose 归属三处修复全部 PASS；无新增假断言；非作者结论 **「可采信」**。
- `80e4d6a` / `75bf5d8` 为复核后新增的 docs 提交（只改计数口径/工作树边界 + 状态快照与任务清单），本窗用 `git cat-file -t` 自查为 `commit`；不改变前述 5 项技术断言。
- 核验发现并已修正的记录问题（技术断言未变）：
  1. §8.1 曾把 0 dirty 的 `nt_fix75` 写进「脏 worktree」列表 — 已改为门实际打印的 4 条路径。
  2. §8.4 的 Caddy 命令漏了两个 env — 已补全为可复跑命令。
  3. §3 把 Compose 的 `read_only` 误归到 Dockerfile — 已拆开归属。
- 已知不能由本件证明的：Docker/Compose 运行、live TLS、restore drill、OIDC/用户身份、跨租户共享 SaaS 隔离。**这些仍是接手者的第一优先级。**

---

## 9. 第十次执行记录（2026-10-20 晚，SOP 跑在定义上）

### 9.1 做了什么

产品仓 `/Users/neo/Downloads/nt-trade`（**46 commits**，工作树干净）新增两个提交：

| commit | 内容 |
|---|---|
| `2c8b8f4` | 推广计划模块 `campaign.rs`（729 行 / 13 测试）+ 基础镜像 digest 固定 + `scripts/k6-load.js` + CI `supply-chain` 作业 |
| `c14ee93` | 询盘流真正跑在工作流定义上（迁移 011 + 领域 `advance_by_event` + 存储接线 + API 传角色 + E2E + 验收 4 项 + 文档） |

**核心变更（`c14ee93`）**：

- 迁移 011：`inquiries.workflow_instance_id`、`tenant_policies.inquiry_workflow`（默认 `"inquiry"`）。
- 领域：`advance_by_event` / `transition_for_event`（**事件名是契约**，阶段映射是数据）。
- 存储：入口起流程实例（自动分配属流程的一步）；`decide / assign / follow-up`
  **先判守卫再写**，写后推进阶段；守卫拒绝 ⇒ 400 `workflow_note_required` / 403，**什么都没写**。
- API：三个动作把 `context.role` 传进存储层（`requires_role` 才有意义）。
- 领域 `Inquiry` 新增 `workflow_instance_id` / `workflow_stage` 两个字段（业务分类与流程阶段**不合并**）。

### 9.2 证据（先红后绿）

| 判据 | 命令 | 结果 |
|---|---|---|
| 全量测试 | `cargo test --workspace` | **150 passed / 0 failed**（domain 96 / store 23 / E2E 22 / 契约门 1 / API unit 8） |
| 静态门 | `cargo clippy --workspace --all-targets -- -D warnings` | **rc=0** |
| 变异探针 A（去掉写前守卫） | 单跑该 E2E | **红**（红在「什么都没写」的断言：`left=registered right=allocated`） |
| 变异探针 B（实例不挂到询盘） | 单跑该 E2E | **红**（实例断言） |
| 变异探针 C（入口不推进阶段） | 单跑该 E2E | **红**（`left=new right=allocated`） |
| 探针还原 | 还原后复跑 | **绿** |
| 上线演练（无 VM） | `CADDY_BIN=/private/tmp/nt_caddy_210/caddy bash scripts/go-live-native.sh` | **62/62**，exit **0**，**连续两次** |
| 恢复后 schema | 同上 | `schema_version=11` |
| 审计链 | 同上 | `rows=30 hashed=25 legacy=5 intact=true` |
| 镜像 digest | 注册表 API 逐条核对 | rust/debian/caddy **3/3 MATCH**（自核，非转述） |
| CI yaml / compose yaml | `python3 -c "import yaml; ..."` | 均可解析 |
| k6 脚本语法 | `node --check scripts/k6-load.js` | OK |

**探针的取值**（写入经验库 5 条）：

1. 守卫必须**写前**判——否则接口回 4xx 但业务行已提交；
2. 事件名当契约、阶段映射当数据；
3. 业务分类与流程阶段别合并成两个真源；
4. digest 必须自己向注册表核对（第一次 rust 那条还是 SSL 失败，重试才对）；
5. 子代理被中断会留下半成品（deploy/docs 留存、CI 那步缺失）⇒ 逐个验收。

### 9.2b 第十一次执行追加（`a6c3336`）

| 判据 | 命令 | 结果 |
|---|---|---|
| 全量测试 | `cargo test --workspace` | **151 passed / 0 failed** |
| 静态门 | `cargo clippy --workspace --all-targets -- -D warnings` | **rc=0** |
| 探针 D（不校验预算） | 单跑该 E2E | **红**（`left=200 right=409`） |
| 探针 E（询盘不记住推广） | 单跑该 E2E | **红**（`source_campaign_id` 为 null） |
| 探针 F（文档故意写坏） | `python3 scripts/check-openapi.py` | **rc=1**（报出行号与错因） |
| 上线演练（无 VM） | `scripts/go-live-native.sh` | **66/66**，exit **0**，**连续两次** |
| 恢复后 schema | 同上 | `schema_version=12` |
| 审计链 | 同上 | `rows=31 hashed=26 legacy=5 intact=true` |

### 9.2c 第十二次执行追加（`6b0495a`）

| 判据 | 命令 | 结果 |
|---|---|---|
| 回滚演练（仓库路径） | `scripts/rollback-drill.sh` | **7/7**，回滚 **1s**（判据 900s） |
| 回滚演练（**发布包路径**，运维真实流程） | `cd <bundle> && scripts/rollback-drill.sh <old-bundle>` | **7/7**，回滚 **1s** |
| 探针（去掉库路径） | 同上 | **红**：`the chain is empty … a vacuous pass`（rc=1） |
| 主机加固检查 | `scripts/host-hardening-check.sh <data-dir>` | 2 PASS / 1 FAIL / 6 UNKNOWN（本机 macOS，非部署机） |
| 测试与静态门 | `cargo test --workspace` · clippy `-D warnings` | 151 passed · rc=0 |

### 9.2d 第十三次执行追加（`00d1088`）

| 判据 | 命令 | 结果 |
|---|---|---|
| 全量测试 | `cargo test --workspace` | **210 passed / 0 failed** |
| 静态门 | `cargo clippy --workspace --all-targets -- -D warnings` | **rc=0** |
| 契约门 | `cargo test -p trade-api --test contract` | **rc=0**（66 条路径，文档与路由表一致） |
| OpenAPI 真解析 | `python3 scripts/check-openapi.py` | **OK**，66 paths，合法 YAML |
| 探针 G（导入只建不更新） | 单跑该 E2E | **红** |
| 探针 H（not_applicable 也算结清） | 单跑 E2E + 领域用例 | **红**（两边） |
| 探针 I（有洞的消息照发） | 单跑 E2E + 领域用例 | **红**（两边） |
| 探针 J（导出不报总数） | 单跑该 E2E | **第一次没红（弱断言）→ 补强用例后红** |
| 上线演练（无 VM） | `scripts/go-live-native.sh` | **75/75**，exit **0**（连续两次） |

### 9.2e 第十四次执行追加（`d3d966d`）

| 判据 | 命令 | 结果 |
|---|---|---|
| 全量测试 | `cargo test --workspace` | **250 passed / 0 failed** |
| 静态门 | `cargo clippy --workspace --all-targets -- -D warnings` | **rc=0** |
| 契约门 + OpenAPI 真解析 | `cargo test -p trade-api --test contract` · `scripts/check-openapi.py` | rc=0（**70 paths**，合法 YAML） |
| 探针 K（动作不排队） | 单跑该 E2E | **红**（第一次打错调用点 → 改对后红） |
| 探针 L（内容不校验摘要） | 单跑该 E2E | **红**（200 vs 400） |
| 探针 M（付款不读） | 单跑该存储单测 | **红** |
| 上线演练（无 VM） | `scripts/go-live-native.sh` | **80/80**，exit **0**（连续两次） |

### 9.2f 第十五次执行追加（`5fe6af5`）

| 判据 | 命令 | 结果 |
|---|---|---|
| 全量测试 | `cargo test --workspace` | **310 passed / 0 failed** |
| 静态门 | `cargo clippy --workspace --all-targets -- -D warnings` | **rc=0** |
| 契约门 + OpenAPI 真解析 | `cargo test -p trade-api --test contract` · `scripts/check-openapi.py` | rc=0（**80 paths**，合法 YAML） |
| 探针 P（版本链不落库） | 单跑该 E2E | **红**（第一次没红——只读了内存态；补「读库」断言后红） |
| 探针 R（合并不读汇率） | 单跑该存储单测 | **红** |
| 探针 O（导入只建不更新） | 单跑该 E2E | **红** |
| 上线演练（无 VM） | `scripts/go-live-native.sh` | **86/86**，exit **0**（连续两次） |

### 9.2g 第十六次执行追加（`60d9b83`）

| 判据 | 命令 | 结果 |
|---|---|---|
| 全量测试 | `cargo test --workspace` | **332 passed / 0 failed** |
| 静态门 | `cargo clippy --workspace --all-targets -- -D warnings` | **rc=0** |
| 契约门 + OpenAPI 真解析 | `cargo test -p trade-api --test contract` · `scripts/check-openapi.py` | rc=0（**82 paths**，合法 YAML） |
| 探针 S（动作不带附件） | 单跑该 E2E | **红** |
| 探针 T（名单重复建条目） | 单跑该 E2E | **红** |
| 探针 U（报价状态不检查） | 单跑该 E2E | **红**（201 vs 409） |
| **信用证模板脚本对真实例** | 起 release 二进制 + `scripts/seed-letter-of-credit-checklist.sh` | **201 / 7 项 / 3 必填 / exit 0** |
| 上线演练（无 VM） | `scripts/go-live-native.sh` | **88/88**，exit **0**（连续两次） |

### 9.2h 收尾修复（`4be166b`）

| 判据 | 命令 | 结果 |
|---|---|---|
| 修前 | 连续两次演练 | 第一次 88/88，**第二次 87/1（超大 body 拿到 502）** |
| 修后 | 连续两次演练 | **88/88 / 88/88**，该项两跑都 413 ✓ |
| 测试 + 静态门 | `cargo test --workspace` · clippy | 332 passed · rc=0 |

### 9.2i 第十七次执行追加（`da51e3b`）

| 判据 | 命令 | 结果 |
|---|---|---|
| 全量测试 | `cargo test --workspace` | **407 passed / 0 failed** |
| 静态门 | `cargo clippy --workspace --all-targets -- -D warnings` | **rc=0** |
| 契约门 + OpenAPI 真解析 | `cargo test -p trade-api --test contract` · `scripts/check-openapi.py` | rc=0（**96 paths**，合法 YAML） |
| 探针 V（交单不校验单据） | 单跑该 E2E | **红**（200 vs 409） |
| 探针 X（不符点不落库） | 单跑该 E2E | **红**（读库断言） |
| 探针 W（出运单据不落库） | 单跑该 E2E | **红** |
| 上线演练（无 VM） | `scripts/go-live-native.sh` | **92/92**，exit **0**（连续两次） |

### 9.2j 第十八次执行追加

| 判据 | 命令 | 结果 |
|---|---|---|
| 全量测试 | `cargo test --workspace` | **426 passed / 0 failed** |
| 静态门 | `cargo clippy --workspace --all-targets -- -D warnings` | **rc=0** |
| 契约门 + OpenAPI 真解析 | `cargo test -p trade-api --test contract` · `scripts/check-openapi.py` | rc=0（**100 paths**，合法 YAML） |
| 探针 Y（交单不收集出运单据） | 单跑该 E2E | **红**（409 vs 200） |
| 探针 Z（去掉汇率方向守卫） | 单跑领域用例 | **红**（子代理声明已复核 ✓） |
| 上线演练（无 VM） | `scripts/go-live-native.sh` | **96/96**，exit **0**（连续两次） |

### 9.2k 第二十二次执行追加（`a164c8e` / `1a9281d` / `89e77f9`）

| 判据 | 命令 | 结果 |
|---|---|---|
| 全量测试 | `cargo test --workspace` | **527 passed / 0 failed** |
| 静态门 | `cargo clippy --workspace --all-targets -- -D warnings` | **rc=0** |
| 格式门 | `cargo fmt --all -- --check` | 净 |
| 契约门 + OpenAPI 真解析 | `cargo test -p trade-api --test contract` · `scripts/check-openapi.py` | rc=0（**104 paths**，合法 YAML） |
| 新领域模块（会话规则） | `cargo test -p trade-domain session` | **21 passed** |
| 探针 AF（队列漏掉信用证） | 单跑该 E2E | **红**（已还原 ✓） |
| 上线演练（无 VM） | `scripts/go-live-native.sh` | **99/99**，exit **0**（**连续两跑** ✓） |

两跑演练的原始输出：`/private/tmp/nt_golive_1.log`、`/private/tmp/nt_golive_2.log`
（临时目录，进程退出即失 ⇒ 数字与命令已写进 `nt-trade/docs/GO-LIVE-TEST.md`）。
恢复后的库回答 **schema_version=21** ✓；审计链 `intact=true`（rows=47, hashed=42, legacy=5）✓。

### 9.2l 本轮对产品仓的提交归属自查

| 提交 | 内容 | 归属自查 |
|---|---|---|
| `a164c8e` | 信用证流程定义 + 播种脚本 + TEMPLATES 追加 | `git show --stat` = 3 文件、402 行新增、**无删除** ✓ |
| `1a9281d` | 队列 + 会话规则 + 两份 ADR + 契约 + E2E | `git show --stat` = 11 文件、1092 新增 / 23 删除 ✓ |
| `89e77f9` | 演练记录 + 架构说明 + 排期 | `git show --stat` = 3 文件、113 新增 ✓ |
| `4d86fa303`（本仓） | 吸收记录 + SIM-69 + 登记表一行 + 蓝图 D-13 一行 | `git show --stat` = 4 文件、**162 行全新增** ✓ |

三个产品提交用 `git cat-file -t` 逐个核为 `commit` ✓；本仓提交用
`git log -S 'OPENDESK-UNIFIED-QUEUE'` 自查归属（只有 `4d86fa303` 命中 ✓）。

### 9.2m 第二十三次执行追加（`16872be22`，贸易域以插件形式存在于 NeoTrix）

| 判据 | 命令 | 结果 |
|---|---|---|
| 新门自证可失败 | `python3 plugins/scripts/ops/nt_trade_plugin_wiring.py --selftest` | **6/6 夹具判对**（5 死态红 + 1 活态绿） |
| 门先红 | `bash plugins/scripts/check-trade-plugin-wiring.sh --strict`（登记前） | **2 finding（T3 家族未登记 / T4 登记表无行）、rc=1** |
| 门后绿 | 同上（登记后） | **PASS、rc=0**（T1 46 .rs / T2 两个锚点 / T3 族已登记 / T4 loader 非空且真源可解析 / T5 清单 4 == 派发器 4） |
| 插件清单门 | `bash plugins/scripts/check-plugin-manifest.sh --strict` | **PASS 0 finding（29 records）**（含两处 C5 快照按实测改正） |
| 元门（干净检出） | `git worktree add --detach` 干净树 → `bash plugins/scripts/check-gate-satisfiable.sh` | 本窗的门 **Q2=0（可满足）+ Q1=0（非空门）** ✓；`check-plugin-manifest.sh` 同为 Q2=0/Q1=0 ✓。⚠️ 元门整体 **DONE(advisory)**：唯一红项是 `check-orphan-dirs.sh` 的探针失败（**他窗的门，与本窗无关**） |
| 装饰符号门（本窗文件） | `python3 plugins/scripts/ops/nt_decor_noise.py --scan --ext .py,.sh` | 本窗两个新文件**零命中**（全仓红项是他窗的 `nt_basis_audit.py` / `nt_square_audit.py`） |

> 元门**拒在脏树跑**（它要写 tracked 文件再还原 ⇒ 脏树上无法区分他窗 WIP 与探针工件）⇒
> 必须在**干净检出**上跑（AGENTS：数字只信干净检出）。
> 本窗用的干净检出：`git worktree add --detach <临时目录> HEAD`（含本窗提交 `16872be22`），
> 跑完即 `git worktree remove` 收掉 ⇒ **不留新 worktree** ✓。

### 9.2n 第二十四次执行追加（跨进程接线：薄 HTTP 端口）

| 判据 | 命令 | 结果 |
|---|---|---|
| 编译 | `cargo check -p neotrix --lib`（走 `nt_build_lock.sh --strict` 排队） | **rc=0** ✓ |
| 端口测试 | `cargo test -p neotrix --lib nt_trade_product_client` | **5 passed / 0 failed**（14694 filtered out）✓ |
| 门自证可失败 | `python3 plugins/scripts/ops/nt_trade_plugin_wiring.py --selftest` | **7/7 夹具判对**（6 死态红 + 1 活态绿） |
| 门（真实树） | `bash plugins/scripts/check-trade-plugin-wiring.sh --strict` | **PASS rc=0**（T1 47 .rs / T5 6==6 / T6 端口只读 + 产品派发器 2==2） |
| 变异探针 AG（已还原） | 给端口塞 `post_json` ⇒ 跑门 | **T6 判红、rc=1** ⇒ 还原后 **rc=0** ✓ |
| 装饰符号门 | `nt_decor_noise.py --scan --ext .py,.sh,.rs` | 本窗新文件零命中 ✓（全仓红项是他窗文件） |

端口的 4 个测试覆盖：缺配置被拒（**不猜默认地址**）、产品 JSON **原样**取回、
非 2xx 带状态码与响应体片段、响应非 JSON 报解码错、连不上报传输错（**不是空列表**）。

### 9.2o 第二十五次执行追加（上架清单 + agent 真入口 + TODO）

| 判据 | 命令 | 结果 |
|---|---|---|
| 上架清单门 | `python3 plugins/scripts/ops/nt_registry_audit.py --strict` | **PASS**（`market: json=9 compiled=7 runtime_only=2`）✓ |
| 清单可解析 | `python3 -c "import json; ..."` | 9 条，末两条是产品能力 ✓ |
| 产品调用面测试 | `cargo test -p neotrix-neobot --lib nt_trade_product_call` | **3 passed / 0 failed** ✓ |
| 贸易 MCP 回归 | `cargo test -p neotrix-neobot --lib nt_trade` + `--test nt_trade_mcp_e2e` | **26 passed**（含新加的「目录 ↔ 放行闭集双向一致」）+ e2e **2 passed** ✓ |
| TODO 门 | `python3 plugins/scripts/ops/nt_molt.py --check` | **OK —— 74 条在账，无违规** ✓ |
| 装饰符号门 | `nt_decor_noise.py --scan --ext .py,.sh,.rs` | 本窗新文件零命中 ✓ |

> 走 build lock（`nt_build_lock.sh --strict`）排队，未与他窗并发构建 ✓；
> 等锁期间被另一窗的构建占用了约 13 分钟 ⇒ 如实记录，不抢锁。

### 9.3 本窗未做 / 不能由本件证明

- **门不查「装载点是否真被调用」**（SIM-70 的 G-1）：那需要反向调用链 + 判定 `#[cfg(test)]`，
  文本正则必有假阳性 ⇒ 归 `check_tool_entrypoints.py`。**如实记录，不假装已做**。
- **跨进程派发未裁决**（G-2）：若要求「agent 直接驱动产品仓的贸易数据」，需另立 ADR 裁决派发面
  （SIM-64 的 G-3）。**本窗不做**（触发条件写在 ADR §4）。
- **市场清单里 4 条贸易能力无可用执行器**（G-3）：3 条仅声明 + 1 条脚手架 ⇒ 门如实打印、不判红。
- **贸易域与产品仓两码并存**（G-4）：同源不同码（NeoTrix 侧进程内域 vs 独立仓产品）⇒ 触发即另立 ADR。
- **能力台账 `config/capability_systems.toml` 里贸易域的条目**（G-5）描述的是**市场元数据层**，
  不是整个域 ⇒ 本窗**不制造第二处贸易域登记**。
- **跨进程接线的四个缺口**（SIM-71）：
  - **G-1（HIGH）能力市场清单未加** ⇒ 两条产品能力当前是**「已接线、未上架」**
    （`market.rs` 是他窗 WIP ⇒ 本窗不碰，配方见 ADR §4.2）⇒ **不假装已上架**。
  - **G-2（MEDIUM）只读**：写端点（建合同/推进信用证/收款）**刻意未接**
    （写要带幂等键 + 审计归因 + 审批，旁路写入会绕过它们 ⇒ ADR §4.1）。
  - **G-3（MEDIUM）门不查「产品端点还在不在」**：产品改路径时仓里不会红，
    只在运行时显式报错 ⇒ 归契约/观测面。
  - **G-4（LOW）端口还没有调用方**：接线完成，**用起来未完成** ⇒ 下一轮业务流。


- **控制台未接 `/v1/queue`**（G-1）：队列只走 API，控制台仍是四张实体表 ⇒
  操作员在控制台里看不到那个「一处看完」的清单。**本轮如实记为缺口**（SIM-69 的 tripwire）。
- **信用证流程定义未绑工作流运行时**（G-2）：只有询盘流 raise workflow 事件；
  信用证实例仍靠手工 `POST /v1/workflows/{id}/instances`。
- **SLA 数字不发**（G-3）：流程定义里存了 `sla_hours` 但**零读点** ⇒ 不发没有依据的数。
- ~~**负载数字仍不存在**~~ → **已跑**（2026-10-21 第二十一次执行）：k6 v2.3.0 已装
  （`/opt/homebrew/bin/k6`）且三场景都跑过 ⇒ **A 场景 p95 346.9ms → 2.58ms**、
  吞吐 411 → **36,594 rps**（见 `nt-trade/docs/BENCHMARK.md` §5 与本文 §3 第二十一次执行）。
  ⚠️ **本条是陈旧记录的更正**（原文「没有跑过 k6／本机未装 k6」已与事实相反）⇒
  **保留原判并在此标注更正**，不删原文。
- **CI 供应链作业未实跑**：`cargo audit` / `cyclonedx` 只在 workflow 里，GitHub Actions 未执行过。
- **容器路径本轮未跑**：Colima VM 仍会被宿主机内存挤杀；无 VM 路径是本轮的可复现证据路径。
- ~~**推广计划只在领域层**~~ → **已接存储与 API**（`a6c3336`，见 §9.2b）。
- ~~**k6 负载数字仍不存在**~~ → **同上已跑**（原文两处并存，本轮一并标注更正）。
- ~~**工作流阶段 ↔ outbox 未挂钩**~~ → **已做**（`d3d966d`，见 §9.2e）：定义里的迁移可点名
  outbox 模板，推进即在同一事务里排队。
- **合同/附件只有元数据** → **已做**：附件（元数据 + 本地文件适配器 + 摘要校验 + **动作带单据**）+
  **合同版本链** + **报价一键成合同**；**仍缺**：对象存储适配器（**按纯本地决策刻意不做**，
  见 §3 第十六次执行）；存储位置靠 `TRADE_ATTACHMENT_DIR` 可配。
- ~~**导出不脱敏**~~ → **已做**（默认脱敏，关脱敏需 admin）。
- ~~**主机加固**~~ → **部分**：脚本与判据就位并在本机实跑（macOS ⇒ 多数项 UNKNOWN）；
  **部署机上的实证仍未取**（无公网主机/域名）。
- **公网 ACME / 异地备份 / 多租户隔离 / 语义化 tag**：仍未做。

### 9.4 收工自查（本轮）

- [x] `nt-trade` 工作树干净（`git status --short` 空）；三个提交用 `--only` 提交，
      并用 `git log -S 'OPENDESK-UNIFIED-QUEUE'` 自查归属（本仓只有 `4d86fa303` 命中 ✓）。
- [x] 探针全部还原后才提交（探针 AF 已还原并复跑绿 ✓）；提交前 `git diff --stat` 逐个核对。
- [x] **68 个产品仓提交逐个 `git cat-file -t` 核为 `commit`，并与 `git log --format=%h` 对差**
      ⇒ **68/68，无遗漏无多余** ✓（见 §8.4）。
- [x] NeoTrix 侧本窗只改 **5 个文档**（本交接件 + 吸收记录 + SIM-69 + 登记表一行 + 蓝图 D-13 一行），
      **未改任何 NeoTrix `.rs`** ⇒ `cargo xl` 不适用于本窗，**不声称**。
- [x] 经验吸收：`neotrix-experience absorb`（本轮 **6** 条，cycle `2026-10-21-trade-cut`）
      + **6** 条 route + `route-verify --clean` → **0 ghost**，routes **284**，KB 条目 **1221**。
- [x] **第二十三次执行（贸易域以插件形式存在）**：
  - [x] 新门先证明自己会失败：`--selftest` **6/6 夹具判对**（5 死态红 + 1 活态绿）✓
  - [x] 门**先红后绿**：登记前 2 finding rc=1 ⇒ 登记后 PASS rc=0 ✓
  - [x] 新门进 `gate-registry.tsv`（injectable，probe `--selftest`）⇒ 元门可发现 ✓
  - [x] 装饰符号门：本窗两个新文件**零命中**（全仓红项是他窗文件）✓
  - [x] 元门在**干净检出**（detached worktree）上复跑 ⇒ 见 §9.2m ✓
  - [x] 提交用 `--only`（9 个文件，全部本窗）⇒ `git show --stat` 逐个核对 ✓；
        `git log -S 'family.trade_domain'` 自查归属 ✓
  - [x] 经验吸收（本轮第二手 **5** 条：裁定落地三件套 / 抽象层克制 / 元门干净检出 /
        缺口打印不判红 / 快照漂移点）+ **5** 条 route + `route-verify --clean` → **0 ghost**，
        routes **289**，KB 条目 **1231** ✓
- [x] **第二十四次执行（跨进程接线：薄 HTTP 端口）**：
  - [x] `cargo check -p neotrix --lib` **rc=0** ✓（走 `nt_build_lock.sh --strict` 排队，未与他窗并发构建 ✓）
  - [x] 端口测试 **5 passed / 0 failed** ✓（`cargo test -p neotrix --lib nt_trade_product_client`）
  - [x] 门自证 **7/7 夹具判对** ✓；真实树 **PASS rc=0** ✓
  - [x] 变异探针 AG（已还原）：端口塞 `post_json` ⇒ **T6 判红 rc=1** ⇒ 还原后 **rc=0** ✓
        （取 rc 时**不接管道** —— 管道里 `$?` 是 `tail` 的，不是门的）
  - [x] 提交用 `--only`（8 个文件全本窗）✓；**他窗 WIP 的 `market.rs` 未碰** ✓
  - [x] 经验吸收（第三手 **5** 条：薄端口形态 / 端口失败不返空集 / 能力面不重叠判据 /
        他窗 WIP 不碰 / expect_err 要 Debug）+ **5** 条 route + `route-verify --clean` →
        **0 ghost**，routes **294**，KB 条目 **1238** ✓
  - [x] **第二十五次执行（上架清单 + agent 真入口 + TODO 5 条）**：
    - [x] 上架清单门 `nt_registry_audit.py --strict` **PASS**（`runtime_only=2`）✓
    - [x] 产品调用面 **3 passed** ✓；贸易相关 **26 passed** + MCP e2e **2 passed** ✓
    - [x] `nt_molt.py --check` **OK（74 条在账）** ✓ —— ⚠️ 提交时**他窗的 TODO.yml 提交把本窗 5 条一起带走**
          （`--only` 取工作树内容 ⇒ 反向夹带）⇒ 已核对：5 条在 HEAD ✓、`total_items` 由他窗同步到 **76**
          （实数 76 ✓，`molt` 门绿 ✓）⇒ 归属已查清，不是漏提交 ✓
    - [x] 经验吸收（第四手 **4** 条：运行期 JSON 扩展点 / agent 真入口 / 两运行时薄客户端 /
          YAML 冒号空格）+ **4** 条 route + `route-verify --clean` → **0 ghost**，
          routes **298**，KB 条目 **1244** ✓
    - [x] 本仓提交 `8d96445cf`（5 个文件：上架清单 + 产品调用面 + MCP 产品域 + CLI 子命令）✓
- [ ] `TODO.yml` 仍未更新（共享 WIP，他窗在改）——按约定不碰。
      **【2026-10-21 晚 第三十五次执行已更新】**：他窗那阵过了，本窗用**临时索引**提交，
      新增 8 条 ＋ 更新 1 条（116→124）⇒ `molt` 门绿（124 条在账，`total_items` 与实数一致）✓ ⇒
      上行这条「仍未更新」的记述**已被本轮事实取代**（不改原判，按纪律在原处补记）。
- [x] 重章：本件改动后重新 `stamp`（见同名 `.attest` sidecar）。
- [x] **记录纠正（不改原判）**：§8.4 原写「核 44 个 hash」但清单只列了 43 个——漏的是
      `19721a1`（`docs: map the company SOP onto system nodes…`）。本轮复核时用
      `git log --format=%h` 与清单**对差**找出（不是靠印象），现已按仓库实际列出全部 **46** 个，
      并逐个 `git cat-file -t` 验证为 `commit`（45/45 → 46/46 → 47/47）。
- [x] **第三十五次执行（收尾轮）的收工自查**：
  - [x] **worktree 去向**：本窗**没有开 worktree**（产品仓是独立仓，共享树的脏文件全是他窗的 ⇒
        本窗只在共享树上改了 `TODO.yml` ＋ 本交接件两个文件）⇒ 无本窗 worktree 要 prune ✓
  - [x] **台账**：新增 8 条 ＋ 更新 1 条，`molt` 门绿、`yaml.safe_load` 解析通过、
        `total_items`（124）＝ 实数（124）✓ ⇒ 提交后做**台账生存检查**
        （`git show HEAD:TODO.yml | rg -c '<条目 id>'` 逐条验）✓
  - [x] **提交走临时索引**（`nt_commit_safe.sh --declared <清单> --message`）⇒ 共享 index 不动 ✓；
        提交后跑归属门 `check-commit-attribution.sh --commit HEAD --declared <清单>`（rc=0）✓
  - [x] **经验吸收**（第六手 6 条 ＋ 6 条 route）⇒ `route-verify --clean` → **0 ghost**，
        routes **351**，KB 条目 **1410** ✓
  - [x] **重章**：本件改完后重新 `stamp` ✓
  - [x] **门记录带核实时间戳**：`nt_registry_audit.py --strict` rc=0（`runtime_only=2`）、
        `check-executor-registry.sh --strict` PASS、`nt_molt.py --check` OK —— 三条都是
        **2026-10-21 晚现取**的值，不是沿用旧值 ✓
  - [ ] **未完成且已如实记账**：二进制级真调用证明（`trade-platform-clean-checkout-verify`）·
        清单最后 2 条同步（`trade-product-market-manifest-sync`，被 `market.rs` 占着）·
        HEAD 的 `tree_dispatch.rs` 编译破损（`head-compile-broken-tree-dispatch`）——
        三条都**不在本窗的可达范围**（前者缺构建产出，后两者是他窗在途文件）⇒ 不追改、不假装完成。

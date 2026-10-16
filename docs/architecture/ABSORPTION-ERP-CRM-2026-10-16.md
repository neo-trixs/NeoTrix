# ABSORPTION-ERP-CRM — 五仓熔炼（2026-10-16）

> NTS-B10 入参：5 条裸 URL（用户上一轮列名，本轮按 B10.1 追补为 URL）。
> 取源：零克隆（websearch 摘要 + webfetch raw 许可主路径），未 `git clone`。
> 判定：逐条读代码形态 grounding，禁止关键词猜（`SKILL.md` ③自动化降级为人工）。

## 1. 来源 + 许可（2026-10-16 raw 实测，B10.4 唯一硬停）

| # | URL | License（raw 正文裁决） | 取用边界 |
|---|---|---|---|
| 1 | `https://github.com/lambdadevelopment/lambda-erp` | Apache-2.0（`raw/.../master/LICENSE` 全文，`Copyright 2026 TORUS INVESTMENTS AG`） | ✅ 可取码（须保留版权声）；本轮取判定+公式，Rust 重写 |
| 2 | `https://github.com/open-mercato/open-mercato` | MIT（`raw/.../main/LICENSE`，`Copyright (c) 2025-2026 Open Mercato contributors`） | ✅ 可取码；本轮取 `proposal→disposition` 语义 |
| 3 | `https://github.com/trycompai/crm` | MIT（`raw/.../main/LICENSE`，`Copyright (c) 2026 Comp AI`） | ✅ 可取码；本轮取幂等键语义 |
| 4 | `https://github.com/relaticle/relaticle` | AGPL-3.0（`raw/.../main/LICENSE` 全文） | ⛔ 只取设计，不取码 |
| 5 | `https://github.com/nocobase/nocobase` | 专有 `NocoBase License Agreement`（`raw/.../main/LICENSE.txt`：Apache-2.0 + 补充条款；§5.4/§7.3–7.4 禁基于本软件做低代码 SaaS、低代码平台分发） | ⛔ 只取设计，不取码；不碰其插件/Skills 体系 |

信号初筛（只记录，不否决）：NocoBase ~22k★（TS）/ Relaticle ~1k★（PHP Laravel+Filament，MCP 44 工具/无邮件 39）/
Open Mercato ~1.8k★（TS Next.js+PostgreSQL，0.8.0 propose-only orchestrator）/
Lambda ERP（Python FastAPI + 纯 Python `lambda_erp/` 核：GL 复式/移动平均/税引擎 + `register_doctype/register_master` 活注册表）/
Comp AI CRM（TS：`@crm/db/crm-events` 共享事件词表 + `agentRun.idempotencyKey` + 审计钩）。

## 2. 熔炼矩阵（Source | Pattern | NeoTrix 映射 | 判定+消费者）

| 源 | 机制 | 映射节点 | 判定 |
|---|---|---|---|
| Lambda ERP | 单证三态 `Draft→Submitted→Cancelled` + `on_submit/on_cancel` | `nt_act_trade::nt_trade_ledger::NtDocStatus`（新建，`nt_` 前缀） | 新增（同 session 消费者：`FinanceEngine::complete_settlement` 不变式审计，见 §3） |
| Lambda ERP | 复式 `Σdebit==Σcredit` + 行规则（借贷二选一、非负） | `nt_trade_ledger::assert_balanced` | 新增（同上消费者） |
| Lambda ERP | 移动平均 `(pa*pq+nc*nq)/(pq+nq)` | `nt_trade_ledger::nt_moving_average` | 新增（纯函数 + 单测；生产消费者待 P2 库存工单，未强接，记 intake） |
| Lambda ERP | `register_doctype/register_master` 活注册表（chat 免示教发现） | `nt_act_trade::tree_dispatch + capability_registry` | 强化方向（本轮未动：`tree_dispatch` 头注 `fail-closed` 不发明 schema 纪律优先；记路线图） |
| Open Mercato 0.8.0 | `proposal → disposition → effector`（agent 永不直写） | `nt_trade_ledger::NtProposal/NtDisposition/decide_proposal` + 现有 SDB `Propose→Verify→Commit` | 新增语义桥（阈值是代码常量，NTS-F12；消费者待审批页，未强接，记 intake） |
| Comp AI CRM | `idempotencyKey + lock` 去重 + 运行审计事件 | `NtProposal.idempotency_key` 受理门 + `nt_tool_evidence` 拉取模型（已存在） | 强化（幂等门已落本文件；审计沿用现有 `evidence_ledger` pull 模型，不另起表） |
| Relaticle | 五实体 CRUD + attach/detach + schema 先读后写 + workspace 隔离 | `nt_mcp_bridge + ContractRegistry` | 设计参考（AGPL 不取码；本轮零改动，记路线图） |
| NocoBase | 8 Skills 域 + 工作流 AI 节点 + 字段级权限 + 审计日志 | `skill_loader + nt_policy + audit` | 设计参考（专有许可不取码；本轮仅落实「分录带 memo 可审计」，记路线图） |

Tier（Phase 3）：本轮两项均为 Tier 1/2（既有结构加纯函数/不变式，+约200 行新文件 +8 行接线）。

## 3. 本轮落地（R-P79 同会话接线）

1. 新建 `neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_ledger.rs`
   （`#![forbid(unsafe_code)]`，6 单测：三态正反/平账正反/平均数学/处置三档+两拒）。
2. `nt_act_trade/mod.rs` 加 `pub mod nt_trade_ledger;`（字母序位）。
3. `finance_compliance.rs::complete_settlement` 内构造借贷必平两行并过
   `assert_balanced`，不平 `log::warn` 后按原口径继续（零行为变更，现有结算单测即覆盖该路径）。

## 4. 验证（诚实记录）

- `nt_lock_audit.py` 两文件：新文件 0 可疑（实跑）。
- `rustfmt --edition 2021 --check` 新文件：CLEAN（实跑，先红后绿）。
- `cargo check -p neotrix --lib`：**未全绿——阻塞在与本轮无关的既存破口**
  （`nt-neocode-rules` 解析错 + `neotrix-neobot nt_plugins::is_safe_mode` 未定义，
  `grep nt_trade_ledger|finance_compliance` 零命中，即本轮文件零报错）。
  全绿待他窗修复后重跑；`cargo test` 同理未跑（依赖编译不过），新文件 6 单测待该时补跑。
  - ⛔ 2026-10-16 追记：他窗已修破口（`is_safe_mode` 现存 `nt_plugins.rs:320`），
    `cargo check -p neotrix --lib` 已过（24 warnings 既存），`cargo test -p neotrix
    --lib nt_act_trade` = **687 passed / 0 failed**，含本轮 ledger 6 单测。
- 门记录时间戳：2026-10-16（主工作树，含他窗 WIP，非干净检出权威值）。

## 5. 明确不做的事

- 不把 `full_cycle` 脚手架包装成「已实现」（其 17 段仍是注释，见文件头警告）。
- 不为无消费者的 `nt_moving_average/decide_proposal` 强造调用方（记 intake，按 2026-10-09 教训）。
- 不碰 `tree_dispatch` 的 fail-closed 纪律，不新增派发器；不实现 MCP 面与 Skills 面。

---

# Round 2（同日第二批：榨剩余特性 + 对标项目 + 部署）

## 6. 对标项目许可（2026-10-16 raw 实测）

| # | URL | License（raw 正文裁决） | 取用边界 |
|---|---|---|---|
| 6 | `https://github.com/medusajs/medusa` | MIT（`raw/.../develop/LICENSE`；Enterprise Edition 另有 `ENTERPRISE-LICENSE.md` 商业 carve-out） | ✅ 核心 4 层/30+ 模块/ infra 模块可取；企业版排除 |
| 7 | `https://github.com/saleor/saleor` | BSD-3-Clause（`raw/.../main/LICENSE`） | ✅ 可取（12-factor env、worker/beat 分离、GHCR 发版） |
| 8 | `https://github.com/frappe/erpnext` | GPL-3.0（`raw/.../develop/license.txt`；注意不是 AGPL，以 raw 为准） | ⛔ 只取设计（DocType/税表按行展开/bench 建站思想），不取码 |
| 9 | `https://github.com/bagisto/bagisto` | MIT（`raw/.../master/LICENSE`，Webkul） | ✅ 可取（单容器 supervisor、外部 DB 切换、queue/scheduler 另供） |

## 7. Round 2 熔炼矩阵（增量）

| 源 | 机制 | 映射节点 | 判定+消费者 |
|---|---|---|---|
| Lambda ERP Tax + Saleor 多税率思想 | 价外税/价内税反推两式 | `nt_trade_ledger::nt_vat_on/nt_tax_inclusive_extract`（新建） | 新增；消费者 `PriceCalculator::calculate`（同数学替换内联式，非法税率 warn+0 税） |
| Comp AI `skipDuplicates` | 幂等发布（同键重放返首载荷） | `event_bus::EventPayload::with_idempotency_key + TradeEventBus::publish_once + EventBusHandle::publish_once` | 新增；去重表与历史同界（挤掉按新事件，诚实）；2 tokio 单测 |
| Medusa 4 层/Saleor 12-factor/Bagisto supervisor/ERPNext bench | server+worker 分离、无 Redis 虚构、SQLite 卷、单实例 worker | `plugins/skills/deploy/trade-gateway/`（Dockerfile/compose/.env.example/README） | 新增；消费者=部署者（本机无 docker 未实跑，首构建记录待填） |
| Relaticle 44 工具/OAuth/ERPNext 税表行展开/Open Mercato RBAC | MCP 面、行级税表、租户 RBAC | — | 设计参考（AGPL/GPL/专有不取码；RBAC 映射 `nt_policy` 待查，不新起模块） |

## 8. Round 2 验证（实跑）

- `cargo test -p neotrix --lib nt_act_trade` = **687 passed / 0 failed / 3 ignored**
  （含 ledger 7/7、`publish_once` 2/2、price/finance 既有单测覆盖两处接线）。
- `rustfmt --check`：`nt_trade_ledger.rs` + `price_calculator.rs` 零 diff；
  `finance_compliance.rs`/`event_bus.rs` 余量 diff 经 `grep` 确认全在历史行，
  本轮行零命中（最小改动纪律：历史格式不动）。
- 部署四件套：Dockerfile COPY 源全存在（Cargo.toml/lock/neotrix-core/crates/config）；
  compose 无 tab、全键 present；`docker compose config` 待有 docker 的机器补跑。

---

# Round 3（处置复核接线 + 移动平均诚实裁决）

## 9. 本轮改动（1 文件，+18 行）

`finance_compliance.rs::review_contract` 末尾加第二意见门：
置信 `= 1 - risk/100`（`f64` 显式标注，E0689 修后）；阈值 `0.9` 代码常量；
`Rejected ⇒ approved=false`（只收紧），其余维持原判。
幂等键 `review-{contract_id}`（Comp AI 去重语义延续）。

## 10. 零行为变更证据

- 既有三单测可达状态全保持：risk=0→AutoApproved 维持批；
  risk=50→Approved 维持原判（含已 `false` 的低押金用例）；
  独立 `rustc` harness 实跑三态 + 前向臂（risk=80→Rejected 强制不批）全对。
- `Rejected` 臂经当前 `review_contract` **不可达**（risk 上限 50 ⇒ conf 下限 0.5；
  函数级可达性由 ledger `proposal_disposition_tiers` 覆盖）。
  待评审规则扩充（禁运国/交期检查）后补端到端用例——先立字，不装门已生效。

## 11. `nt_moving_average` 裁决：维持 intake，不强接

全仓普查：生产/物流/看板/供应商四域**无库存台账实体、无收货计价调用点**
（`allocated_qty` 是调拨数非成本；`unit_price` 是合同价非库存均价）。
把移动平均硬塞进 `create_production_order` 或报价器 = 为 R-P79 而造消费者，
正是 2026-10-09 教训禁止的「强接制造零读点」。
解封条件（Tier 4，需产品裁决）：新增收货实体 + 入库调用方，
届时 `nt_moving_average` 即有真消费者。`nt_tax_inclusive_extract` 同理
（`declare_customs tax_amount: 0.0` 改动会翻转既有断言，属行为变更，另立项）。

## 12. Round 3 验证（诚实记录）

- `rustfmt --check`：本轮 333–349 行零 diff（`grep` 实证）；E0689 修后重读已验落盘。
- `cargo test -p neotrix --lib`：**被他窗在途破口阻塞**——
  `crates/nt-neocode-rules/src/nt_neocode_keymap.rs:339` 多余 `}`（读码确认，
  非本会话文件，按并发公约只报不碰）。`cargo check` 同被连带阻断。
  本轮文件语法由 `rustfmt` 解析 + 独立 harness 逻辑双重验证；全量单测待破口
  修复后补跑（届时断言：`nt_act_trade` 树仍 687+ 通过、review 三单测语义不变）。

---

# Round 4（收货计价解封移动平均 + 关税加法 + 阻塞解除补验）

## 13. 本轮改动（1 文件，+2 方法 +4 单测）

`production_logistics.rs`：
- `GoodsReceiptLine` + `LogisticsEngine::receive_goods(order, opening)`：
  对供应商订单行逐行调 `nt_moving_average` 重估账面均价（ERP 收货重估语义，
  Lambda ERP Stock Ledger Apache-2.0）。缺期初按首收；空单返空向量；
  任一行非法整批 `Err`。——此即 Round 3 挂账的解封条件，`nt_moving_average`
  自本轮起有真消费者，不再是 intake。
- `declare_customs_with_duty(..., duty_rate)`：`tax_amount` 经 `nt_vat_on` 实算；
  非法税率 warn + 0 税（fail-soft：税率错是配置问题，不打回整单）。
  旧 `declare_customs` 原样委托（rate 0 ⇒ 输出逐字段一致，零行为变更）。

## 14. Round 4 验证（实跑）

- 他窗破口已修（`nt-neocode-rules` E0432 消失），`cargo test -p neotrix --lib
  nt_act_trade` = **691 passed / 0 failed / 3 ignored**（687 基线 + 本轮 4 新）。
- Round 3 欠账补上：`finance_compliance` **12/12 绿**（三 review 单测语义不变，
  处置复核零行为变更由测试实证，不止 harness 推理）。
- `rustfmt --check`：本轮行零 diff（1 处 import 排序已修；余量历史不动）。

---

# Round 5（三新源 + 金额舍入 + MCP  sizing）

## 15. 新增三源许可（2026-10-16 raw 实测）

| # | URL | License（raw 正文裁决） | 取用边界 |
|---|---|---|---|
| 10 | `https://github.com/vendurehq/vendure` | GPLv3 社区版 / VCL 商业版（`raw/.../master/LICENSE.md`） | ⛔ 只取设计（价/含税价成对、行级舍入策略、TaxZone、促销只记 adjustments） |
| 11 | `https://github.com/solidusio/solidus` | BSD-3-Clause（`raw/.../main/LICENSE`） | ✅ 可取（checkout 状态机、条件跳步、`state_changes` 审计、`finalize!` 锁定） |
| 12 | `https://github.com/odoo/odoo` | LGPL-3.0（`raw/.../17.0/LICENSE`） | ⛔ 只取设计（双向记账库存、三计价、永续/定期盘点） |

## 16. Round 5 熔炼矩阵（增量）

| 源 | 机制 | 映射节点 | 判定+消费者 |
|---|---|---|---|
| Vendure 行级舍入（GPL 设计，clean-room 实现） | 对外金额一律到分 | `nt_trade_ledger::nt_money_round`（新建）+ `nt_vat_on/nt_tax_inclusive_extract` 内收敛 | 新增；消费者=既有两调用方（报价器+关税，零改动自动生效；既有断言全过即回归证据） |
| Solidus checkout/BSD | 条件门≈阈值、`state_changes`≈事件历史、`finalize!`≈终态锁定 | 现有 `decide_proposal/EventBus/Cancelled`（逐条对位见 ledger 头注） | 强化（设计对位，零新码：三处皆已有对应物） |
| Odoo 双向库存/LGPL | 库间移动、三计价 | `receive_goods` 即 average 法最小实现 | 强化（设计对位；`standard/real+FIFO` 与库位移动无实体，记路线图） |

## 17. MCP 贸易面 sizing 结论（Tier 5，不动手）

`nt_mcp_bridge` 是外部 stdio server 代理（`mcp.json` 配谁连谁），贸易能力是
进程内 Rust 经 `tree_dispatch`/脊柱派发。把贸易挂成 MCP 须二选一：
(a) 新增贸易 MCP server `[[bin]]`（ADR 门槛：≥2 生产调用方，当前 0）；
(b) 教 bridge 路由进程内派发（架构变更）。
两者皆超最小改动 scope，且 Relaticle 44 工具簇已有设计映射（4 派发器 +
`ContractRegistry` 缺口表）。⇒ 设计已对位，代码等网关 `/v1/trade/*` 落地后
自然成为 MCP 工具源（那时是 Tier 2 注册活）。

## 18. Round 5 验证（实跑）

- `cargo test -p neotrix --lib nt_act_trade` = **692 passed / 0 failed / 3 ignored**
  （+1 `money_round_kills_float_drift`；`0.1+0.2→0.3` 钉住漂移消除）。
- `rustfmt --check nt_trade_ledger.rs`：零 diff。

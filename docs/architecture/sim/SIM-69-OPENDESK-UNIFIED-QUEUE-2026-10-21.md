# SIM-69 —— OpenDesk「统一待办队列」熔炼进贸易产品（DONE）

> **SIM-ID**：SIM-69（顺序分配；登记表见 `SIM-PROTOCOL.md §5` 末尾一行）
> **任务**：把外部工单台 OpenDesk 的「统一收件箱」模式熔炼进独立仓 `nt-trade`，
> 且**不新起模块**（NTS-B10 B10.2：熔炼到已有节点）。
> **认领/时间盒**：本窗（主窗），任务级 ≤ 4h；超时的部分（信用证流程绑运行时、控制台队列页）
> 拆出并记为待办，不延长。
> **配套**：`docs/architecture/absorption/OPENDESK-UNIFIED-QUEUE-2026-10-21.md`（完整记录）

## 探针（只读）

- P-1 `raw.githubusercontent.com/useopendesk/opendesk/main/LICENSE` 取许可全文（许可核实主路径，
  不用 API —— 匿名 API 403 会把可用误判为不可用）。
- P-2 GitHub API 取仓库元数据（`license.spdx_id` / `default_branch` / `language` / `stars` / `updated_at`）。
- P-3 `raw.githubusercontent.com/useopendesk/opendesk/main/README.md` 取项目自述与定位。
- P-4 读 `nt-trade` 的 `docs/adr/`（0001–0006）、`docs/ROADMAP.md`、`crates/trade-domain/src/next_steps.rs`，
  确认「下一步建议」与「总览计数」两个既有节点。

## 证据

- E-1 许可：**Apache-2.0**，raw 路径返回 Apache License Version 2.0 全文；API 的 `spdx_id` 同为
  `Apache-2.0` ⇒ 两路一致，记录为真（B10.4）。
- E-2 源项目：**Go**（不是那个 Laravel 版），`stars=423`，`updated_at=2026-10-20T22:48:39Z` ⇒ 活跃项目。
- E-3 模式取自实读 README：邮件/聊天/帮助中心来件合并进**一个共享收件箱**；每张工单带
  状态、优先级、负责人、团队、标签、SLA 时限。
- E-4 产品侧既有节点（实读）：`next_steps`（领域层 31 测试）、`overview`（store 计数）、
  四类记录列表（信用证/出运/合同/询盘）⇒ 「单队列」缺口成立：四张表 ⇒ 操作员要开四处。
- E-5 落地后实测：工作区全量测试 **527 passed**；`cargo clippy --workspace --all-targets -- -D warnings` 净；
  `scripts/check-openapi.py` ⇒ **104 paths，合法 YAML**。
- E-6 变异探针 AF（已还原）：把信用证从队列里摘掉 ⇒ E2E `the_queue_gathers_what_is_waiting`
  **变红** ⇒ 断言真的咬住「信用证也在队列里」这一条，不是恒真断言。

## 缺口（按影响排序）

- G-1（HIGH）控制台未接 `/v1/queue`：队列只走 API，控制台仍是四张实体表。
  Owner: 本窗后的产品轮次。信号：控制台页面里找不到队列入口。日期: 2026-11-04。
- G-2（MEDIUM）信用证流程定义未绑工作流运行时：只有询盘流会 raise workflow 事件，
  信用证实例仍靠手工 `POST /v1/workflows/{id}/instances`。
  Owner: 本窗后的产品轮次。信号：信用证状态变更不产生 workflow 事件。日期: 2026-11-04。
- G-3（LOW）SLA 数字无处可算：流程定义里存了 `sla_hours` 但无读点 ⇒ 不发没有依据的数。
  Owner: 未来。信号：字段存在而读点为 0。日期: 2026-12-01。
- G-4（LOW）登记表滞后：`SIM-PROTOCOL.md §5` 的登记表只登记到 SIM-54，SIM-55~68 未登记。
  本轮按「末尾追加」登记 SIM-69，不追补历史（追补属另一件事，勿顺手改）。

## 外部方案（先搜再造）

- 选 OpenDesk（Apache-2.0）：**只取设计**（队列形状、建议来源、时限来源），
  **不取逐字代码**；实现按产品既有类型用 Rust 重写。
- 否决的备选：
  1. 直接引入 OpenDesk 本体 —— 否决：Go 服务 + 其自有数据模型，与产品的 SQLite/令牌/作用域模型
     不兼容，且会变成**平行适配器**（违反 B10.2）。
  2. 在产品里新起一个 `ticket` 模块 —— 否决：产品已有 `next_steps` + `overview` 两个节点，
     新起即平行适配器。
  3. 自研「SLA 计算器」 —— 否决：没有依据的时限比没有时限更坏（假截止日会误导排产）。

## 落点（精确到路径）

- `nt-trade/crates/trade-store/src/lib.rs` —— `Store::queue()` + `QueueItem`（四类记录求并集，
  建议取自领域层 `credit_steps` / `shipment_steps` / `contract_steps` / `inquiry_steps`）。
- `nt-trade/crates/trade-api/src/routes.rs` —— `GET /v1/queue`（`limit` 默认 50、上限 200）。
- `nt-trade/crates/trade-api/assets/openapi.yaml` —— `/v1/queue` 契约 + `QueueItem` schema。
- `nt-trade/crates/trade-api/tests/api_e2e.rs` —— `the_queue_gathers_what_is_waiting`。
- 同会话一并落地的会话规则接线（另一条独立决策）：
  `crates/trade-domain/src/session.rs`（21 测试）、`trade-store` 的 `revoke_all_tokens`、
  `POST /v1/tokens/revoke-all`、`TRADE_IDLE_TIMEOUT_SECONDS` 的闲置超时检查。

## 蓝图回写

- `docs/architecture/core/NEOTRIX-MASTER-BLUEPRINT.md` —— **D-13 能力补齐矩阵**（§16）索引表
  追加一行：缺口「跨实体统一待办队列」← 外部方案 OpenDesk（Apache-2.0，零 clone 实读）
  ← 落点 `nt-trade` 的 `GET /v1/queue`（独立仓，见吸收记录）。

## 放行判定

**GO**（附条件）。条件：
1. 落点必须在产品仓**当次会话**内可调用（不许只写文档）—— 已满足（E2E + 探针实测）。
2. 记录必须与现实相符（许可/归属）—— 已满足（E-1 两路一致；只取设计不取码）。
3. 本仓代码零改动（落点在独立仓）—— 已满足。

## tripwire

| 缺口 | 信号 | 日期 | Owner |
|---|---|---|---|
| G-1 控制台无队列入口 | 控制台页面里找不到 `/v1/queue` 的调用 | 2026-11-04 | 产品轮次 |
| G-2 信用证不 raise workflow 事件 | 信用证状态变更后无 workflow 事件产出 | 2026-11-04 | 产品轮次 |
| G-3 `sla_hours` 零读点 | 字段存在但无任何读取点 | 2026-12-01 | 未来轮次 |
| G-4 登记表滞后 | `SIM-PROTOCOL.md §5` 最后登记号 < 最新 SIM 目录号 | 2026-12-01 | 治理轮次 |

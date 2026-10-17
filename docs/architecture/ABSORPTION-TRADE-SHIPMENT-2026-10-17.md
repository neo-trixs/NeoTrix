# 吸收轮 SIM-71：货运事件溯源（2026-10-17）

> 方式：URL-only 熔炼（NTS-B10）。许可主路径 `raw.githubusercontent.com`。
> 判定：1 强化（`production_logistics`＋`TradeStore`＋HTTP＋网关表＋控制台），
> 0 新增模块；遗留 orchestrator 占位标注去向，不动其语义。

## 源与许可（raw 实认）

| 源 | 许可（raw 全文） | 取用 | 判定 |
|---|---|---|---|
| `ShahinHasanov90/cargo-tracking-api`（README＋Cargo.toml＋`src/main.rs`＋`lib.rs`＋`models/{mod,shipment,milestone}.rs`） | Apache-2.0（Copyright 2022 Shahin Hasanov，LICENSE raw 全文） | 事件类型（Departed/Arrived/CustomsHold/Cleared/Delivered）＋状态机（Created/InTransit/CustomsHold/Cleared/Delivered/Cancelled）＋里程碑 `{timestamp,location,event_type,notes}` 形状＋端点族形状（建单/列表/明细/事件/跟踪） | **强化**（Rust 重写；状态推导纯函数化；取消显式化；无 `PUT status` 直写通道） |

## 语义差（熔炼时改判）

- 上游 `PUT /shipments/{id}/status`（状态直写）**不取**：直写是状态谎报之源；
  本实现状态只从事件推导，取消走显式动作。
- 上游状态机照搬；`derive_shipment_status` 空事件⇒Created（上游建单即 Created 同义）。

## 化为已有（同会话消费者，R-P79）

- V2 迁移（`trade_shipments`＋版本表）→ store 5 方法 → HTTP 5 端点 →
  网关表 v4（18 条）→ `trade_call` 自动覆盖 → 控制台货运区 → 双服 e2e
  建单→事件→终态拒收→取消拒绝→看板反射全断言。
- 看板 `logistics_metrics` 真算（总量/延误/准时率/平均时效/清关耗时）。
- 遗留 `track_shipment` 占位：标注真路径，不改遗留 orchestrator 语义。

## 仍缺席

- FT11/12/13（订舱/报关/提单）：仍缺卖方起运港＋承运人数据源。
- PG live wire＋docker 首构（见各自 README 记录）。
- 看板产品分析：无产品主数据。

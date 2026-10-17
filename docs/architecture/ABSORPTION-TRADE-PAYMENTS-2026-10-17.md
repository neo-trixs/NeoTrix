# 吸收轮 SIM-72：收款闭环（2026-10-17）

> 方式：URL-only 熔炼（NTS-B10）＋既有类型复用。Medusa 支付文档为公开方法论
> （授权→收单→退款生命周期），Medusa 核心 MIT 已在早轮吸收；本轮只取
> 生命周期状态机设计，无逐字代码。
> 判定：1 强化（`TradeStore`＋HTTP＋网关表＋控制台），0 新增模块。

## 化为已有（同会话消费者，R-P79）

- V3 迁移（`trade_payments`＋版本表，PG 文件同步，v1/v2 库可升级）。
- store 4 方法：落单/取单/列表/状态机（Received→{Verified,Failed,Disputed}，
  Verified→{Paid,Failed,Disputed}，其余拒绝）。
- HTTP 5 端点：记收款（引擎 `record_payment` 复核，Critical 拒收）/列表/
  复核/到账/结算试算（纯算：已收＝Verified+Paid，汇率调用方显式给）。
- 网关表 v5（23 条）→ `trade_call` 自动覆盖 → 控制台收款区 →
  双服 e2e：记→直跳拒→复核→到账→零金额拒→试算（15000/35000/108000 全断言）。
- OpenAPI 贸易 20 路径登记＋漂移门（加路由不加文档即红；
  `docs/7-REFERENCE/openapi.yaml` 不存在，嵌入常量即事实源，注释已如实）。

## 语义差

- Medusa 的 authorized/captured/refund 全集未照搬：本域只有线下收款
  （T/T 定金/尾款），状态机是其子集；退款端点无调用方需求，未建
  （建了即零读点，按 10-09 纪律不建）。

## 仍缺席

- FT11/12/13（订舱/报关/提单）：卖方起运港＋承运人数据源。
- 看板产品分析：无产品主数据。FT17 增量：无匹配的 KB 写入口（查过
  `ingest_*` 全为台账型，无 lesson/delta 槽；硬塞即污染，记 design-only）。
- PG live wire＋docker 首构（见各自 README 记录）。

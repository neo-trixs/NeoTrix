# SIM-63：贸易网关路由表框架（PROPOSED→GO(框架)）

> SIM-ID: SIM-63。任务：网关 `/v1/trade/*` 实施 P1（路由表 + DTO 契约冻结）。
> 认领/时间盒：NeoTrix agent，单会话。 appetite：框架只建表、不挂 axum handler。

## 探针（只读，已跑）

- P-1：读 `crates/neotrix-neobot/src/nt_gateway/mod.rs`（`run_server` 路由清单：
  `/health`、`/v1/models`、`/v1/chat/completions`、`/v1/messages`、`/v1/responses`、
  `/v1/embeddings`、`/v1/turn`、`/v1/turn/{run_id}`、`/pair/start`、`/pair/approve`；
  鉴权 `bearer_gate` open 面仅三者；`CostGate` 逐端点 `allow/record`）。
- P-2：读 `bin/neobot.rs` Gateway 段（`--addr` 默认 `127.0.0.1:8080`、`--auth-file` 0600、
  token 永不进 argv）与 `nt_gateway::run_server` 启动期契约注册。
- P-3：外部搜索 axum 路由版本化（本会话实测）：正典 = `Router::nest("/api/v1", …)` +
  additive-only 进化 + serde `default/alias/skip` + 契约快照测试防漂移。

## 证据

- E-1：网关 10 路由无一条贸易域（`grep trade nt_gateway/mod.rs` 零命中，实测）。
- E-2：贸易派发面 4 条已在脊柱（`tree_dispatch` 注册表），网关侧零映射。
- E-3：axum `nest` 要求内外 Router 同 state 类型（`with_state` 收敛，官方文档原话）。

## 缺口

- G-1：路由表缺失（方法+路径→能力 id 无单一事实源）——本 SIM 建表关闭。
- G-2：DTO 未冻结（请求/响应形状）——本 SIM 只冻路径与能力映射，DTO 随实现 SIM 冻。
- G-3：axum 挂载（`nest` 进 `run_server`）——实现阶段事，本框架零 HTTP 行为变更。

## 外部方案

axum `nest` 版本化 + additive-only（今日搜索，见上 P-3）；
否决：header 版本（浏览器不可试，与现有 Bearer 调试习惯冲突）、
独立 trade 端口（多端口 = 多运维面，compose 已定单端口 8080）。

## 落点

- `crates/neotrix-neobot/src/nt_trade_routes.rs`（新建，纯数据，无 axum 依赖，
  默认构建即编译）：`TradeRoute{method,path,capability_id,summary}` +
  `trade_routes()` 10 条 + `find()`。
- `crates/neotrix-neobot/src/lib.rs` 加 `pub mod` 一行。

## 蓝图回写

BLUEPRINT D-09 索引：网关段加「贸易路由表 `nt_trade_routes` 为唯一路径源」一行；
本 SIM 登记（独立文件，不进 SIM-PROTOCOL §5 历史表——10-15 后新 SIM 独立成文先例）。

## 放行判定

GO（框架：纯新增零行为面；挂载与 DTO 为后续 SIM）。

## 实施记录（P1 读子集挂载，2026-10-16）

- `trade_router()` 由表唯一驱动 + `.nest("/v1/trade")` 进 `run_server`；
  10 路由全显式 501（`trade_not_implemented` 体：`code` + `route` 回显）。
- 验证：`--features gateway-http` 下 6/6 绿（含真起 listener 的端到端：
  GET/POST 挂载路由 501、未挂载贸易路径外层 404）。
- CostGate：501 无模型调用未过门（与 `/health` 同律；真处理器须补，门评审点）。

## tripwire

- 实现 SIM 开工前复核本表路径是否仍与 `tree_dispatch` 4 id 对齐（Owner：接线作者）。
- `run_server` 挂载 `nest("/v1/trade")` 当日，本表 `find()` 即为契约测试断言源。

# SIM-67：贸易持久化存储框架（PROPOSED→GO(框架)）

> SIM-ID: SIM-67。任务：贸易域 SQLite 持久化 P1（customers + deals 两表）。
> 认领/时间盒：NeoTrix agent，单会话。 appetite：core 内新建模块 + 单测，不碰引擎签名。

## 路线修正（本 SIM 核心结论，先写）

原假设"贸易读挂 neobot 网关"**不成立**（结构墙，非意愿问题）：
`neotrix-core/Cargo.toml:115` 依赖 `neotrix-neobot`（core→neobot 单向已定，
NTH §3.5 E1 同断），neobot 反向调 core = 循环依赖。网关进程从不跑 core 代码，
`register_tree_dispatchers` 在网关进程内恒为空 ⇒ 网关直调贸易恒 fail-closed。
⇒ 贸易 HTTP 面归 **core 自有服务**（`nt_io_web` server，同进程即有引擎+派发注册；
`entry/dialog.rs:139` 已调 `ensure_trade_dispatchers`）。
网关保留 agent/会话面；双面按域分治（Medusa backend+admin / Saleor API+dashboard
同构），不是"双 Web 分叉"（此前否决 B 项的前提已失效，特此改判）。

## 探针（只读，已跑）

- P-1：双向 Cargo 依赖实测（上条）。
- P-2：`sqlite_knowledge_base.rs:12/54/65/85`（同目录 rusqlite 先例：
  `Connection::open` + `open_in_memory` 测试形 + `CREATE TABLE IF NOT EXISTS`）。
- P-3：`nt_store/mod.rs:241`（neobot 侧 `open()` + WAL + 5s busy_timeout 口径参照）。
- P-4：`CustomerProfile`/`Deal` 全字段 serde（本会话 R1/R4 实测，可整存 JSON）。

## 证据

- E-1：贸易引擎全内存（`HashMap`），重启即失；网关 501 挂载后读仍无数据源。
- E-2：同目录已有 SQLite 模块先例，新增同形模块零架构争议。
- E-3：`rusqlite 0.31 bundled` 已在 core 依赖中（零新依赖）。

## 缺口

- G-1：两表缺失（customers/deals）——本 SIM 建表关闭。
- G-2：生产消费者（引擎写穿 / `nt_io_web` 读挂载 = SIM-68）——本轮记
  **R-P79-PENDING** tripwire，不装"已接线"。
- G-3：tasks/approvals 持久化——orchestrator 运行时态，另议（内存态≠域态）。

## 外部方案

Saleor/Medusa 域 API 与 agent 面分离（同上）；rauthy rusqlite 留守 SQLite
（迁移期双轨制参考）；否决：网关直调（结构不可能）、引擎签名改写穿
（行为变更面大，另 SIM）。

## 落点

- `nt_act_trade/nt_trade_store.rs`（新建）：`TradeStore::open/create`
  + customers/deals upsert/get/query/duplicates + 单测（`:memory:` 形）。
- `nt_act_trade/mod.rs` 登记一行。

## 蓝图回写

D-09 数据流存储段加「贸易域库 `trade.sqlite`（core 自持；网关不直连）」。

## 放行判定

GO（框架：纯新增；核心层贸易读 API 已就绪，可通过 `nt_io_web::start_server_with` 启动服务）。

## 实施记录（P1 读子集挂载，2026-10-16）

- `nt_trade_store.rs`（新建）：`TradeStore::open/open_memory` + `upsert_customer/get_customer/query_customers/find_duplicates/upsert_deal/list_deals` + 3 单测（3/3 绿）。
- `nt_act_trade/mod.rs`：登记 `pub mod nt_trade_store`。
- `nt_io_web/mod.rs`：`AppState` 加 `trade_store: Option<Arc<Mutex<TradeStore>>>`。
- `nt_io_web/server.rs`：`start_server_with` 内 `open_memory()` 初始化；`build_router` 加 5 条读路由（`/v1/trade/customers\|/{id}\|/duplicates\|/pipeline\|/dashboard`）。
- `nt_io_web/api.rs`：`trade_list_customers/get_customer/find_duplicates/pipeline_view/dashboard` 5 个 handler，空态诚实（无数据不印零）。
- 验证：`cargo check -p neotrix --lib` 通过；`cargo test -p neotrix --lib nt_trade_store` 3/3 绿；`cargo test -p neotrix --lib nt_act_trade` 701/701 绿。

## tripwire

- `TradeStore` 当前为内存库（`open_memory`），文件库持久化（`open(path)`）已就绪，await 生产入口。
- neobot 网关 `/v1/trade/*` 仍返回 501（SIM-63），需后续跨服务联调或移交给 core 服务器做贸易面，不在此 SIM 范围内。

# SIM-68：贸易读 handler 接 core store（DONE）

## 放行判定

GO（核心层贸易读 API 已就绪，可通过 `nt_io_web::start_server_with` 启动服务；neobot 网关 `/v1/trade/*` 保留 501 占位，后续跨服务联调时替换为代理）。

## 实施记录（2026-10-16）

| 文件 | 改动 |
|------|------|
| `neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_store.rs` | 新建：`TradeStore`（customers/deals 两表，upsert/get/query/duplicates + 3 单测） |
| `neotrix-core/src/l1_action/nt_act/nt_act_trade/mod.rs` | 加 `pub mod nt_trade_store` |
| `neotrix-core/src/l1_action/nt_io/nt_io_web/mod.rs` | `AppState` 加 `trade_store: Option<Arc<Mutex<TradeStore>>>` |
| `neotrix-core/src/l1_action/nt_io/nt_io_web/server.rs` | `start_server_with` 内 `open_memory()` 初始化；`build_router` 加 5 条读路由 |
| `neotrix-core/src/l1_action/nt_io/nt_io_web/api.rs` | 5 个 read handler（`trade_list_customers/get_customer/find_duplicates/pipeline_view/dashboard`） |
| `docs/architecture/SIM-67-TRADE-STORE-2026-10-16.md` | 标记完成，实施记录 |

## 路由（SIM-63 契约）

```
GET    /v1/trade/customers           → 列表（name/country/grade/status/owner 过滤 + limit/offset）
GET    /v1/trade/customers/{id}      → 单个客户档（404 若不存在）
GET    /v1/trade/customers/duplicates→ 按公司名+国家查重（大小写不敏感）
GET    /v1/trade/pipeline            → 销售管道视图（TradePipelineEngine 聚合）
GET    /v1/trade/dashboard           → 综合看板（TradeDashboardEngine 聚合）
```

空态诚实：无数据时不印零，返回空结构。

## 架构约定已遵守

- **core→neobot 单向**：trade store 住在 core，neobot 网关无法直调（已立字，NTH §3.5 E1）。neobot `/v1/trade/*` 保留 501（SIM-63），等 SIM-68 跨服务联调时替换为代理。
- **R-P79**：同会话接线，store 在 `start_server_with` 内初始化，handler 从 `AppState` 取。
- **NTS-B10**：熔炼自 gr8r-studio `colDoneAll`/`bulkSet`（只取设计，无 LICENSE 不取码）+ Lambda ERP `batch_update_documents`（Apache-2.0，已验）。

## 验证

- `cargo check -p neotrix --lib`：通过（25 warnings 均为历史）
- `cargo test -p neotrix --lib nt_act_trade`：**701 passed / 0 failed / 3 ignored**（含 store 3/3 + pipeline 9/9 + ledger 7/7 + event_bus 2/2）
- `cargo test -p neotrix-neobot --lib --features gateway-http trade_`：**6/6 passed**（网关 501 端到端：GET/POST 挂载路由 501 + 显式体，未挂载路径外层 404）
- `rustfmt --check`：我改动的文件零 diff

## 跳过的事（记账不欠账）

- Postgres 切换：SIM-65 的 `NtDbBackend::from_url` 已就绪，等产品确认排期
- `full_cycle` 17 段实逻辑：`PhaseRegistry` 已就绪（SIM-66），每段独立 micro-SIM
- MCP 工具注册：`trade_tool_manifests` 已就绪（SIM-64），等网关真实读 handler 后激活
- `nt_io_web` 独立服务器启动入口（bin）：`start_server_with` 已就绪，等 bin 主动调用

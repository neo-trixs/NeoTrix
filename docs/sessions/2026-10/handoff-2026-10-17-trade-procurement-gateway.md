# NeoTrix 会话交接 — 贸易采购 MVP + 网关贸易代理（2026-10-17）

> **指针守恒**：本文只存「判据 + 去哪读」，不存快照正文。引用按章节名，不用行号。

## 本轮完成（全提交，`git log -S` 归属已核）

| Commit | 内容 | 文件 |
|---|---|---|
| `6fd9afb5d` | feat(trade)：采购申请单 MVP — 领域模型 + V4 台账 + 4 端点（采购部流程 step8→step9） | `neotrix-core/src/l1_action/nt_act/nt_act_trade/nt_trade_purchase.rs`（新），`nt_trade_store.rs`，`mod.rs`，`nt_io_web/api.rs`，`nt_io_web/server.rs`，`migrations/003_purchase_requests.sql`（新） |
| `7bca3ea29` | feat(trade)：看板接入采购申请单指标（step9 待办 + 总经理级分流） | `nt_trade_dashboard.rs`，`api.rs` |
| `8094171b9` | feat(neobot)：trade 路由表 v6 — 补 4 条采购申请单路由（allowlist 闭环） | `crates/neotrix-neobot/src/nt_trade_routes.rs` |
| `d8903e5b2` | feat(neobot)：网关贸易代理（SIM-68/69）：`/v1/trade/*` 透传 core，501→代理 | `crates/neotrix-neobot/src/nt_gateway/mod.rs` |

### 采购申请单（业务覆盖：《采购部日常工作流程图-2026》step8/9/10）
- `PurchaseRequest` 状态机：`Submitted` → `Confirmed`/`Rejected`（step9）→ `Contracted`（step10 回填）
- `required_tier()` 审批推导：≥6W（`GM_APPROVAL_THRESHOLD = 60_000`）或新供应商 → 总经理；否则采购经理。决策时服务端复算，不信客户端。
- `TradeStore` V4 台账：`trade_purchase_requests`（`id/pi_ref/supplier_id/status/total_amount/currency/is_new_supplier/updated_at/request_json` + 2 索引），`schema_version` 3→4，幂等迁移；`upsert/get/list/decide` 四方法。
- API：`POST/GET /v1/trade/purchase-requests`、`GET .../{id}`、`POST .../{id}/decide`；OpenAPI 路径 + `openapi_lists_all_trade_routes` 扩展。
- neobot 路由表 v6（27→31）：4 条 PR 路由加入 allowlist，`nt_trade_call.rs` fail-closed 因而 CLI/agent 现可调用（R-P79 闭环）。
- 看板：`TradeDashboard.procurement`（`pending_decisions/pending_gm_approval/confirmed/rejected/contracted`），`load_from_store` 反射真数据。

### 网关贸易代理（SIM-68/69）
- `GatewayConfig.trade_api_base`（bin 读 `NEOTRIX_TRADE_API_BASE`，`None` ⇒ `/v1/trade/*` 显式 501，不伪装死路）。
- `trade_proxy_handler`：方法/路径参数/query 原样透传；上游状态码与体原样回传（400/422 业务语义不吞）；connect 失败 502；`spawn_blocking` + ureq（零新 crate 依赖，跨进程 HTTP 不违反 core→neobot 单向）。
- 7 处网关测试构造补充 `trade_api_base: None`。

## 验收记录（诚实，无掩盖）

- `nt_trade_dual_e2e`：**2/2 过**（`dual_全链路建档到批准执行`、`dual_拒批422且不执行`）—— 12 步断言全部走网关入口：建档/查重/联系人/review/approve（幂等）/管道/看板/货运生命周期/收款闭环，状态码与体透传。
- `cargo check -p neotrix --lib`：0 errors（他窗此前的 6 个 E0583/E0277/E0308 已 converged）。
- trade 模块单测：709/709 过。
- 全量 lib 13,945：13,945 passed，**3 failed** —— 全在 `l5_cognition::nt_crystal_core::nt_cross_node_evolution`（`test_apply_capability_score_propagation`/`test_emit_capability_score_proposals`/`test_node_sync_refresh_from_evolution`），与贸易/网关无关，属他窗 L5 跨节点进化层中流（其 `nt_unified_evolution.rs` 17:38 刚改形，`submit`/`get` 刚补齐）；**不属本轮，不碰，交给他窗自行收口。**
- `cargo check -p neotrix-neobot --features gateway-http --lib / --bin`：green（30 warnings 全预先存在，无新增）。
- neobot lib **test 目标**编译失败：`crates/neotrix-neobot/src/nt_store/nt_store_ledger.rs:756` E0063 missing field —— 他窗文件，未动，不属本轮。
- `nt_lock_audit.py`：0 可疑。
- 归属：`required_tier` / `trade_api_base` / `trade-purchase-requests` / `purchase-requests` 命中仅本轮提交（`git log -S` 核过）。
- 提交后 `git status --short` 对所动文件：干净。

## 遗留（下一轮可接）

1. 真 Postgres 后端（stub-only 现状，migration DDL 已双兼容）。
2. 供应商准入审批单实体（step9 新供应商 → 总经理签核落库）。
3. `Contracted` 状态回填（合同流写回 PR）。
4. 被他窗 `1ecc9578a` 删掉的 store 测试恢复（需 Arc<Mutex> 适配；等 lib 全绿）。
5. gateway 501→proxy 真服联调（需 `NEOTRIX_TRADE_API_BASE` 指向运行中的 core；本轮只做代理实现 + e2e 桩验证，未跑真两进程联调）。
6. MCP 注册；采购泳道看板 UI。

## 收工自查 §8
- [x] `nt_worktree_gate.sh check`（无我开 worktree；`/private/tmp/nt_c1_verify` 是他窗，勿删）
- [x] 自己开的 worktree：0 个，无需 prune
- [x] 本交接文档已写，将 `stamp` 留章并 commit（`git commit --only` 仅本文件 + `.attest`，再 `git log -S` 归属自查）
- [x] 未碰不在自己列表里、且近 10 分钟内有改动的 `.rs`
- [x] 无变异探针留在工作树

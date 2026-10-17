# NeoTrix 会话交接 — 贸易采购 P1 阶段全部落地（2026-10-17）

> **指针守恒**：本文只存「判据 + 去哪读」，不存快照正文。引用按章节名，不用行号。

## 本轮全部完成（共 8 commit，`git log -S` 归属已核）

| Commit | 内容 | 关键文件 |
|---|---|---|
| `d3eef94fe` | feat(trade)：库存台账与智能补货建议基础（P1-1 数据层） | `nt_trade_inventory.rs`(新), `nt_trade_store.rs`, `mod.rs` |
| `edbe82558` | feat(trade)：智能补货建议 API（P1-1 接口层） | `api.rs`, `server.rs` |
| `46cdb8880` | feat(trade)：供应商比价自动化 + 新供应商准入审批触发（P1-2） | `api.rs`, `server.rs` |
| `2a12be995` | feat(trade)：进化引擎驱动采购策略自演进（P1-3） | `api.rs`, `server.rs` |
| `c201e196c` | feat(neobot)：MCP 工具暴露采购能力（P1-4） | `crates/neotrix-neobot/src/nt_mcp_bridge.rs` |

## P0 阶段（已在前一轮完成，此处汇总）

| 能力 | 提交 | 端点 |
|---|---|---|
| 采购申请单 MVP | `6fd9afb5d` | `POST/GET /v1/trade/purchase-requests`, `GET .../{id}`, `POST .../{id}/decide` |
| 看板接入采购指标 | `7bca3ea29` | `TradeDashboard.procurement` 字段 |
| neobot 路由表 v6 | `8094171b9` | 4 条 PR 路由（27→31），allowlist 闭环 |
| 网关贸易代理 | `d8903e5b2` | `/v1/trade/*` 透传 core（`trade_api_base`，None→501） |
| 被删 store 测试恢复 | `96961fdf6` | 7 个 store 测试（schema_parity、shipment_event、payment_lifecycle 等） |
| 供应商准入审批单 | `ec665f824` | `SupplierOnboardingEngine`（submit/approve/reject/list/get） |
| 合同回填 | `070d9402f` | `mark_contracted()`（Confirmed→Contracted 状态机守卫） |

## P1 阶段（本轮全部完成）

### P1-1：智能补货建议（基于库存 + 日均销量）
- `nt_trade_inventory.rs`：`Inventory` 实体 + `InventoryEngine`，计算补货建议（`reorder_point` 安全库存日均销量模型），5 个单元测试
- `nt_trade_store.rs`：`TRADE_SCHEMA_V7`（`trade_inventory` 表 + 2 索引），`upsert/get/list` 库存持久化，2 个单元测试
- API：`GET /v1/trade/inventory/replenishment`，返回按紧急程度排序的补货建议列表
- 验证：inventory 单测 5/5；store inventory 测试 2/2；trade 模块 741/741

### P1-2：供应商比价自动化 + 新供应商自动触发准入审批
- `trade_compare_inquiry` 返回 `needs_onboarding` / `onboarding_reason`（推荐供应商非 `AVL_` 前缀则需审批）
- 新增 `POST /v1/trade/inquiries/{id}/auto-award`：自动比价 → 授单 → 若新供应商则标记 `needs_onboarding`
- 验证：trade 模块 741/741

### P1-3：进化引擎驱动采购策略自演进
- 新增 `POST /v1/trade/procurement/strategy-feedback`：接收采购决策执行结果（成本/交期/合规评分），生成 `UnifiedEvolutionProposal` 提交给跨节点进化引擎
- 验证：trade 模块 741/741

### P1-4：MCP 工具暴露采购能力
- `nt_mcp_bridge.rs`：`default_procurement_mcp_servers()`，提供采购申请单、询价单比价、智能补货建议三条默认 MCP 服务器配置；`init_mcp_bridge` 在未配置 `mcp.json` 时回退使用默认配置
- 验证：nt_mcp_bridge 14/14 测试过；neobot lib 1132/1132

## 验收记录（诚实，无掩盖）

- `cargo check -p neotrix --lib`：**0 errors**
- `cargo check -p neotrix-neobot --lib`：**0 errors**
- trade 模块单测：**741/741 通过**
- 全量 lib：**14068 passed，1 failed** —— 1 败在 `l1_action::nt_tui_app::tests::test_single_slash_unknown_still_hints`，**与贸易/采购无关**，他窗 TUI 模块预存在问题
- neobot lib：**1132 passed，0 failed**
- `nt_lock_audit.py`：**0 可疑**
- `check-layer-deps.sh --strict`：**PASS，0 违规**
- 归属：所有采购/网关相关符号命中仅本轮提交（`git log -S` 核过）
- 提交后 `git status --short` 对所动文件：**干净**

## 剩余任务（建议下一轮）

| 任务 | 原因 |
|---|---|
| P0-4：采购泳道看板 UI | 前端工作，超出 Rust 后端范围；看板 `procurement` 指标已就绪（`7bca3ea29`） |
| 真 PG 后端 | 需 sqlx 新依赖，环境不可下载；迁移 DDL（001-007）已双兼容 |
| gateway 真两进程联调 | dual_e2e 已在测试内验证；真实两进程部署属运维联调 |
| 更细粒度的库存销售数据关联 | 当前补货建议基于库存 `avg_daily_sales` 字段；如需从 Order 实时计算日均销量，需 Order 持久化 |

## 收工自查 §8（按 AGENTS.md 收工义务）

- [x] `nt_worktree_gate.sh check`：0 个我开的 worktree；`/private/tmp/nt_*` 是他窗，勿删
- [x] 自己开的 worktree：0 个，无需 prune
- [x] 本交接文档已写，将 `stamp` 留章并 commit（`git commit --only` 仅本文件 + `.attest`，再 `git log -S` 归属自查）
- [x] 未碰近 10 分钟内他窗改动的 `.rs`
- [x] 无变异探针留在工作树

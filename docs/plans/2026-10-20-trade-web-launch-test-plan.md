# 外贸电商 Web 上线测试规划（2026-10-20）

> 状态：**规划稿，未执行**（文中「期望」均为设计判据，不是实测结果）。
> 适用对象：贸易后台 Web 控制台（`/trade`）+ `/v1/trade/*` API + SQLite 数据层。
> 关联文档：`docs/plans/2026-10-20-trade-ecommerce-benchmark-core-recommendations.md`（D1–D8 / E1–E6 / 批 A–F）、`docs/sessions/2026-10/handoff-2026-10-18-trade-procurement-p2.md` §24。
> 行号基线：2026-10-20 工作树；文档漂移时以符号名（`auth_middleware` 等）为准。

---

## 0. 结论（TL;DR）

**当前不具备上线条件。** 代码级已确认 3 个必须先关的上线阻断：

| 编号 | 阻断 | 证据 | 后果 |
|---|---|---|---|
| **P0-1** | `/v1/trade/*` **完全未鉴权** | `auth_middleware` 只匹配 `/api/`（`server.rs:265`）；贸易面注册 62 条唯一路径 / 77 条 `.route`（`server.rs:392–612`） | 任何人可创建客户、批准合同、记收款、收货；设置 `NEOTRIX_API_TOKEN` 后反而绑定 `0.0.0.0`（`server.rs:717–719`），公网可达 |
| **P0-2** | 生产贸易库是 **内存库** | `TradeStore::open_memory()`（`server.rs:747–748`） | 进程重启即丢全部客户/合同/PO/付款；不可备份、不可审计追溯 |
| **P0-3** | 贸易面 **无限流** | `rate_limit_middleware` 只匹配 `/api/`（`server.rs:291`） | 写接口可被刷；SQLite 单写者被拖死 |

**上线形态建议（首期）**：单租户 B2B 贸易后台，API + 硬化控制台；HTTPS 由反向代理终止；SQLite 文件库（WAL）；**不做**消费者商城/多租户/支付网关直连/首期 PG（除非运维已就绪）。

**门禁（Go/No-Go 硬门）**：P0-1/2/3 全关 + 业务链 E2E 12/12 + 20 并发收货 0 不一致 + 备份恢复演练成功 + 回滚演练 < 15 min。

**排期**：S0 失败用例（0.5d）→ S1 P0 修复（1d）→ S2 API 契约 + 业务链 E2E（2–3d）→ S3 并发/耐久（1–2d）→ S4 安全/性能（1d）→ S5 UI + staging（1d）→ S6 灰度/回滚（0.5d）。合计 **7–9 人日**，不含 D1/D2/D4 的实现工期。

---

## 1. 系统边界（SUT）

| 面 | 位置 | 现状（2026-10-20） | 上线含义 |
|---|---|---|---|
| 控制台页面 | `GET /trade`（`server.rs:617`；HTML 在 `api.rs:974–1066`） | 12 个 section：看板/客户/查重/管道/报价/合同/货运/收款/AQL/港口；纯静态、无构建 | 公开可加载；`get/post` **不带** `Authorization`（`api.rs:1060–1061`） |
| 贸易 API | 62 条唯一路径（77 条 `.route`，`server.rs:392–612`） | GET/POST 混合；OpenAPI 路径清单在 `server.rs:20+` | 与页面同源；无鉴权/无限流 |
| 鉴权 | `auth_middleware`（`server.rs:261–283`） | 仅 `/api/*`；未设 token 全放行；`==` 比较 | 贸易面永不校验 |
| 绑定策略 | `server.rs:717–719` | 无 token → `127.0.0.1`；有 token → `0.0.0.0` | 「设了 token 更安全」的直觉在此**反向** |
| 限流 | `rate_limit_middleware`（`server.rs:287–305`） | 仅 `/api/*`；全局固定窗口 300/min（`server.rs:740`） | 贸易写接口无上限 |
| 数据层 | `TradeStore`（`nt_trade_store.rs`） | `open(path)` 存在且跑 `migrate()`（`:296–303`）；生产用 `open_memory()` | 重启丢数据；D3 事务只保证进程内原子性 |
| PG 面 | `neotrix-core/tests/nt_trade_pg_e2e.rs` | `#![cfg(feature="postgres")]`；无 `TRADE_PG_DSN` 则 skip；只测 DDL/round-trip | **不是**业务链 E2E；CI 默认空跑 |
| 启动 | `neotrix serve --addr`（`start_server_with`，`daemon_common.rs:60`） | 端口来自 `--addr`，host 被 token 策略覆盖 | 黑盒测试须用固定/探测端口 |
| 可观测 | — | **无 `/health`、无 `/readyz`**（全模块 grep 零命中）；审计面有 `/v1/trade/audit`、`/audit/verify` | 负载均衡/探活/告警无入口 |
| CORS | `cors_headers()`（`api.rs:1072`） | **定义但从未挂载**（死代码） | 同源控制台不需要；前后端分离前必须补白名单 |
| 其他暴露 | `/v1/chat/completions`、`/v1/models`（`server.rs:388–390`）、`/ws`、`/chat`、`/openapi.yaml` | 同样不在 token 范围内 | 公网部署 = 开放 LLM 网关 + 信息泄露；必须反代 allowlist |

**范围外（本计划不覆盖）**：消费者商城/购物车/在线支付、移动 App、多租户/RBAC、对象存储附件、PG 生产运维、E3/E5 合规筛查。

---

## 2. 上线阻断：修复设计与验收

### P0-1 贸易 API 鉴权覆盖

**证据链**：`auth_middleware` 的 `starts_with("/api/")`（`server.rs:265`）→ 贸易路由 `/v1/trade/*`（`server.rs:392+`）→ token 设置后 `bind_host = "0.0.0.0"`（`server.rs:719`）。

**修复设计**：
1. 保护集合改为 `"/api/"` **或** `"/v1/trade/"`（建议抽 `fn requires_auth(path: &str) -> bool`，便于单测）。
2. `/trade` 页面保持公开（页面本身无数据）；控制台顶部加 token 输入，存 `sessionStorage`，`get/post` 统一加 `Authorization: Bearer <token>`；401 时显示输入提示而非静默空表。
3. 401 统一 JSON + `WWW-Authenticate: Bearer`；token 比较改常量时间（`subtle` 若已在依赖树，否则记录为 P2）。
4. 启动日志明确打印：`bind=… auth=/api,/v1/trade token=on|off trade_db=…`。
5. **绑定策略改为显式**：默认 `127.0.0.1`；仅当显式 `NEOTRIX_BIND=0.0.0.0`（或 `--addr` host）时才对外；token 存在**不再**自动绑定 `0.0.0.0`；启动日志对「对外绑定」打 WARN。
6. 反向代理层再加一层 allowlist（只放 `/trade`、`/v1/trade/*`、`/api/*`），把 `/v1/chat/*`、`/ws` 排除在公网之外。

**验收**：AUTH-01/02/03/05/06 全绿；其中 **AUTH-01 必须先证明当前会失败**（无 token 访问 `/v1/trade/dashboard` 期望 401，现状预计 200），再改代码转绿。
**工期/风险**：0.5–1d；仅 `server.rs` + `api.rs` 内嵌 HTML，低风险。

### P0-2 贸易库持久化

**证据**：`server.rs:747–748` 直接 `open_memory()`；`TradeStore::open(Path)` 已具备文件打开 + 迁移（`nt_trade_store.rs:296–303`）。

**修复设计**：
1. 新增 `NEOTRIX_TRADE_DB`（或 config `trade_db_path`）；默认 `~/.neotrix/trade.db`（按 `--profile` 隔离），**不要**静默退回内存。
2. 启动即 `open(path)` 并打印绝对路径 + `PRAGMA user_version`/迁移版本；失败 **fail-closed**（拒绝启动），而非 `expect` 崩溃或降级内存。
3. 连接初始化：`journal_mode=WAL`、`busy_timeout=5000`、`foreign_keys=ON`（核对现有 `migrate()` 是否已设，避免重复）。
4. 备份：文档化 `sqlite3 trade.db ".backup 'trade-<date>.db'"`；恢复演练进 S4。
5. 首期不接 PG；`feature=postgres` 的 DDL 测试保留为 CI 旁路。

**验收**：DUR-01（重启后数据在）、DUR-02（迁移幂等）、DUR-03（备份/恢复）、DUR-04（只读/磁盘满 → 拒绝启动且日志可读）。
**工期/风险**：0.5d；路径权限、profile 隔离、迁移兼容为中风险。

### P0-3 贸易面限流

**修复设计**：限流中间件匹配集合与 P0-1 同步（`/api/` + `/v1/trade/`）；首期保留全局 300/min，写方法（POST）单独 60/min；429 带 `Retry-After`；启动日志打印阈值。**不要**按请求耗时计数，避免 `full_cycle/execute` 长请求被误判。
**验收**：SEC-05（>阈值 429、阈值下不误伤）；PERF-03 并发下无锁死。
**工期**：0.5d。

### P1-1 业务链 E2E 缺失

**现状**：PG e2e 只测 DDL；`api.rs` 仅 8 个 `#[test]/#[tokio::test]`；无 HTTP 业务链、无鉴权、无并发测试。OpenAPI 门（`server.rs:850+`）当前 62 条路径与注册集合**相等**（本窗实测），但它是**硬编码清单 + `OPENAPI_YAML.contains(path)`**，不从 router 派生 ⇒ 新增/删除路由不会自动红，且不验方法/鉴权/错误码。

**修复设计**：新增 `neotrix-core/tests/nt_trade_web_e2e.rs`：
- 黑盒 spawn `target/debug/neotrix serve --addr 127.0.0.1:<free_port>`，env：`NEOTRIX_TRADE_DB=<tempdir>/trade.db`、`NEOTRIX_API_TOKEN=<random>`；轮询 `/v1/trade/dashboard` 直到 401/200 就绪（P0-1 修复后无 token 应为 401）。
- 用 `reqwest`（已是常规依赖）走完整链；每步直连 SQLite 断言（`rusqlite` 已是依赖）。
- 测试结束 kill 子进程、删临时目录；失败保留日志/trace 到 `target/e2e-artifacts/`。
**验收**：E2E-01..12 全绿；AUTH-01 作为前置门。
**工期**：2–3d。

### P1-2 并发/幂等未验收

D3 已有单测（`receive_purchase_order_rolls_back_po_when_inventory_write_fails`），但 HTTP 并发未验；D4 幂等**未实现**，先以「同 key 重放返回首次结果 / 冲突 409」为设计门，未实现前 RECV-06/IDEM-* 标记 **blocked**，不得以「测试未跑」冒充通过。
**工期**：并发用例 1d；D4 实现另计。

### P1-3 数据契约（D1/D2）

金额整数化（D1）与汇率快照（D2）未上线前，先限定**单币种 + 两位小数**并写入 API 契约；否则上线数据不可对账。验收 MONEY-01..05；对账 0 差异作为批 A 出口。

---

## 3. 测试策略

- **左移 + 分层**：L0 静态门（fmt/clippy/forbid/unwrap/layer/naming/feature-gate）→ L1 单测 → L2 API 契约 → L3 业务 E2E → L4 非功能（并发/性能/耐久/恢复/安全）→ L5 UI → L6 UAT/灰度。
- **风险优先**：数据正确性（金额/库存/审计）> 鉴权/越权 > 可用性/并发 > 性能 > UI/兼容。
- **失败优先**：每个 P0 修复先落一个「当前必红」的判据（AUTH-01、DUR-01、SEC-05），再改代码；修复后必须复跑同一判据转绿，禁止只报「已修」。
- **证据粒度**：一条 HTTP 200 只能支持「该请求成功」，不能支持「整链正确」；业务链每步都要 DB 断言。负断言（「无鉴权」）用无截断枚举/门判定，不用 `head` 截断的 grep。

---

## 4. 环境与数据矩阵

| 环境 | 数据 | 鉴权 | 用途 | 备注 |
|---|---|---|---|---|
| Local | `tempdir/trade.db` | token on/off 两态 | 开发、单测 | 默认 loopback |
| CI（Linux/macOS/Windows） | 临时文件库 | token on | L1/L2/E2E | 不用 `open_memory` 跑 E2E |
| CI PG（Linux） | `TRADE_PG_DSN` + scratch schema | token on | DDL 兼容 | 无 DSN 时明确 skip，不伪装绿 |
| Staging | 固定 seed + 每日重置 | token on + 反代 allowlist | 性能/UI/UAT | HTTPS、固定域名、禁止真实 PII |
| Prod-like | 备份 + 监控 + WAL | token on + 反代 | 灰度/回滚演练 | 观察 24h |

**Seed 数据**：3 客户（2 国别）、2 供应商、2 合同、1 PO（含 2 行）、1 收款、1 发货、1 库存品；金额用边界值（0.01、999999.99、负数、零）；客户名含 `<script>`/单引号用于注入/XSS 用例；PII 全部假名。
**隔离**：每个测试用独立 tempdir；并发用例独立库；禁止复用 live `~/.neotrix/knowledge.db`。

---

## 5. 用例设计

> 优先级：P0 = 上线硬门；P1 = 上线前应绿；P2 = 可灰度。`自动化` 列：Rust 集成 / curl / Playwright / 手工。

### 5.1 鉴权与安全

| ID | P | 前置 | 步骤 | 期望 | 自动化 |
|---|---|---|---|---|---|
| AUTH-01 | P0 | token on | 无 `Authorization` GET `/v1/trade/dashboard` | **401** + JSON error（现状预计 200 ⇒ 先红） | Rust/curl |
| AUTH-02 | P0 | token on | `Bearer wrong` GET 同上 | 401 | Rust |
| AUTH-03 | P0 | token on | 正确 token GET 同上 | 200 | Rust |
| AUTH-04 | P0 | token on | GET `/trade` 无 token | 200（公开壳，无数据） | curl |
| AUTH-05 | P0 | token on | 控制台输入 token → 创建客户 | 200/201；`sessionStorage` 有值；请求头含 Bearer | Playwright |
| AUTH-06 | P0 | token on | 控制台无/错 token 点「刷新看板」 | 页面显示 401 提示，不空白 | Playwright |
| AUTH-07 | P1 | token on | 空 Bearer、大小写 `bearer`、多 Authorization 头 | 统一 401，不 500 | Rust |
| AUTH-08 | P1 | token on | OPTIONS `/v1/trade/customers` | 204/200（若启用 CORS）；首期同源可 405，记录契约 | curl |
| AUTH-10 | P0 | token on + 未显式 bind | 仅回环可连；显式 `NEOTRIX_BIND=0.0.0.0` 才对外；启动日志 WARN | Rust/ss |
| SEC-01 | P1 | 单租户 | 用 A 的 id 查 B 的资源 | 首期 N/A（单租户）；多租户前必须补 | 手工 |
| SEC-02 | P1 | — | `name_keyword=' OR 1=1--` | 200 空集/正常，不 500、不泄露 SQL | Rust |
| SEC-03 | P1 | — | 客户名 `<script>alert(1)</script>` → 控制台展示 | `esc()` 转义；`showTo` 的「HTTP 前缀 + JSON」不引入未转义 HTML | Playwright |
| SEC-04 | P1 | 前后端分离前 | 非法 Origin 请求 | 不应 `Access-Control-Allow-Origin: *`（当前 CORS 死代码） | curl |
| SEC-05 | P0 | P0-3 | 60s 内 > 阈值请求贸易写接口 | 429 + `Retry-After`；阈值下正常 | Rust |
| SEC-06 | P1 | — | `cargo audit` / 依赖清单 | 无 critical/high（记录例外） | CI |
| SEC-07 | P1 | — | 触发 401/500/DB 错误 | 日志不含 token、完整金额、联系人 PII | 手工/日志扫描 |
| SEC-08 | P1 | — | 非法 JSON / 缺字段 / 超长字符串 | 4xx 结构化错误，不泄露路径/SQL | Rust |

### 5.2 业务链 E2E（每步 DB 断言）

| ID | P | 链路 | 期望 |
|---|---|---|---|
| E2E-01 | P0 | 创建客户 → `duplicates` 查重 → 加联系人 → 记交互 | 客户 id 稳定；查重命中自己；交互计数 +1 |
| E2E-02 | P0 | 询价 → 报价 → `compare` → `award` | 报价版本递增；award 后状态一致；过期报价不可转单（E1 后） |
| E2E-03 | P0 | 合同 `review` → `approve` | 状态机只允许合法跃迁；approve 幂等/审计 +1 |
| E2E-04 | P0 | PO `create → send → confirm → receive` | 收货后 PO=Received；库存 += 数量；重复 receive 不重复加库存（D3/D4） |
| E2E-05 | P0 | 收款 `create → verify → paid`；结算预览 | 合同余额 = 应收 − 已收；重复 paid 不双记 |
| E2E-06 | P0 | 发货 `create → events → 关联 PO/付款` | 事件时间线有序；取消后不可再加事件；关联后 PO/付款可反查 |
| E2E-07 | P1 | 库存 `reorder-point → replenishment → cost-report` | 补货建议与库存/在途一致；成本报表口径可解释 |
| E2E-08 | P1 | `approvals/pending → approvals(decide)` | 决定后 pending 移除；拒绝不可再批 |
| E2E-09 | P1 | `audit → audit/verify` | 全链后审计链 verify OK；篡改一行应 verify 失败 |
| E2E-10 | P1 | `full_cycle/execute`（17 阶段） | 返回 lessons/knowledge；副作用与单独调用一致；超时可观测 |
| E2E-11 | P2 | `evolution/proposals → execute → feedback` | 建议可回放；执行有审计；feedback 影响下一轮 |
| E2E-12 | P1 | `dashboard` KPI vs DB | MTD 收入/订单/管道值/待报价与 SQL 聚合一致（D8 口径） |
| CONTRACT-01 | P1 | 62 条 OpenAPI 路径逐一请求（带 token） | 路由存在（非 axum 空 404；业务 404 必须返回结构化 JSON 以便区分）；重点覆盖 `full_cycle/execute`、`evolution/*`、`purchase-requests/*` |
| CONTRACT-02 | P1 | 路由表 ↔ OpenAPI 双向集合 | 新增/删除路由必须红；方法与鉴权标注一致（当前门是硬编码清单，不派生） |

### 5.3 收货原子性/并发（D3）

| ID | P | 场景 | 期望 |
|---|---|---|---|
| RECV-01 | P0 | 正常收货（数量 ≤ 订购） | 200；PO Received；库存增加；审计 +1 |
| RECV-02 | P0 | 超收（> 订购） | 4xx/策略拒绝；库存不变；PO 不变 |
| RECV-03 | P0 | 数量 0 / 负数 / 非数字 | 4xx；无写入 |
| RECV-04 | P0 | 同 PO 第二次 receive | 幂等/409；库存不双加 |
| RECV-05 | P0 | 库存写失败（DROP TABLE 造第二写失败） | PO 回滚为 Confirmed、received=0（已有单测，HTTP 面复验） |
| RECV-06 | P0 | 20 并发同 PO receive | 仅合法次数成功；库存 = 成功次数 × 数量；无 500/锁死；其余 409/429 |
| RECV-07 | P1 | `busy_timeout` 下 50 并发混合读写 | p95 可接受；无 `database is locked` 泄漏到用户 |

### 5.4 金额/汇率/对账（D1/D2）

| ID | P | 场景 | 期望 |
|---|---|---|---|
| MONEY-01 | P0 | 0.1+0.2 类累加、分位舍入 | 以分为整数；汇总无浮点尾差 |
| MONEY-02 | P0 | 合同日汇率 vs 付款日汇率 | 付款使用合同快照汇率；可追溯到快照 id |
| MONEY-03 | P1 | 退款/部分退款 | 按原收款汇率冲销；余额正确 |
| MONEY-04 | P1 | 多币种汇总 | 统一折算口径；报表可下钻 |
| MONEY-05 | P0 | 全链后对账 | 应收/已收/余额/库存金额 0 差异 |

### 5.5 耐久/恢复

| ID | P | 场景 | 期望 |
|---|---|---|---|
| DUR-01 | P0 | 创建客户/合同/PO → 重启进程 → 查询 | 数据仍在；id/金额/状态一致 |
| DUR-02 | P0 | 对已迁移库重复启动 | 迁移幂等；`user_version` 不回退；不重复建表报错 |
| DUR-03 | P0 | `.backup` → 删库 → 恢复 → 启动 | 数据完整；审计链 verify OK |
| DUR-04 | P1 | 只读目录/磁盘满 | 启动 fail-closed，日志指明 path/errno；不降级内存 |
| DUR-05 | P1 | WAL 文件权限、checkpoint | 无 `-wal` 残留导致的读旧数据；备份含 WAL 一致性 |

### 5.6 性能（单机 SQLite 基线）

| ID | P | 场景 | 建议阈值（待 staging 校准） |
|---|---|---|---|
| PERF-01 | P1 | `dashboard`/`customers` 读，100 并发 | p95 < 200ms，错误率 < 0.1% |
| PERF-02 | P1 | 创建客户/PO 写，20 并发 | p95 < 500ms；无锁死 |
| PERF-03 | P1 | 1000 客户分页/过滤 | p95 < 300ms；`EXPLAIN QUERY PLAN` 走索引 |
| PERF-04 | P1 | `full_cycle/execute` 长请求 | 有超时/可取消；不拖垮全局 |
| PERF-05 | P1 | 1 万 PO 后库大小/启动迁移 | 迁移 < 10s；库大小线性可解释 |

### 5.7 UI（Playwright，首期 Chromium）

| ID | P | 场景 | 期望 |
|---|---|---|---|
| UI-01 | P0 | 打开 `/trade` | 12 个 section 渲染；控制台无 JS 错误 |
| UI-02 | P0 | token 流（P0-1 后） | 输入→保存→刷新后仍在（sessionStorage）；401 提示 |
| UI-03 | P1 | 空库点各「刷新/查询」 | 空表/零/「—」，不印假数（空态诚实） |
| UI-04 | P1 | 后端 4xx/5xx | 显示 `HTTP <status>` + JSON；不白屏 |
| UI-05 | P1 | 375px 视口 | 无横向溢出；按钮可点 |
| UI-06 | P2 | 键盘 Tab / 对比度 | 焦点可见；正文对比度 ≥ 4.5:1（基础项） |

### 5.8 可观测

| ID | P | 场景 | 期望 |
|---|---|---|---|
| OBS-01 | P0 | 每次写操作 | `trade_audit` +1；actor/action/entity/id 可查 |
| OBS-02 | P1 | 任意请求 | 访问日志含 method/path/status/耗时；**不含** token |
| OBS-03 | P0 | 启动 | 日志含 bind、auth 覆盖、trade_db 绝对路径、限流阈值 |
| OBS-04 | P0 | 探活 | `/healthz` 200（**当前缺失，需新增**）；DB 不可用时应 503 |

### 5.9 迁移/回滚

| ID | P | 场景 | 期望 |
|---|---|---|---|
| MIG-01 | P0 | 空目录启动 | V1..V10 全上；`user_version` 正确 |
| MIG-02 | P0 | 旧版本库升级 | 不丢数据；失败可回滚（备份） |
| MIG-03 | P0 | 回滚演练 | 停服→恢复备份→旧二进制→冒烟 AUTH-03/E2E-01/04；< 15 min |
| MIG-04 | P1 | 迁移后对账 | 行数/金额汇总与迁移前一致 |

---

## 6. 工具与骨架

| 层 | 工具 | 落点 |
|---|---|---|
| L0 | `cargo fmt --check`、`cargo clippy`、`check-unwrap`、`check-forbid-coverage`、`check-layer-deps --strict`、`check-naming`、`check-feature-gates` | 复用现有门；改 `.rs` 后重跑 `nt_lock_audit.py` |
| L1 | `cargo test -p neotrix --lib`（干净检出） | D3/D8 已加单测；主树被他窗 WIP 污染时只用干净 worktree 取证 |
| L2/L3 | `neotrix-core/tests/nt_trade_web_e2e.rs`（spawn 二进制 + `reqwest` + `rusqlite` + `tempfile`） | 新增；黑盒，避免为测试改生产签名 |
| L2 冒烟 | `plugins/scripts/tests/trade_web_smoke.sh`（`curl` + `jq`） | 新增；AUTH-01/02/03 + 健康检查，部署后 30s 内跑完 |
| L4 性能 | `k6`（未安装；`brew install k6`）或 `oha`/`wrk`；无则 Rust 并发 | 首期 k6 脚本 `tests/perf/trade_smoke.js` |
| L4 安全 | `cargo audit`、`semgrep`（若可用）、手工 IDOR/注入 | 记录版本与例外 |
| L5 UI | Playwright（已安装）+ `tests/web/trade-console.spec.ts` | 无构建步骤，直接对 staging/local URL |
| 证据 | JUnit XML、Playwright trace、k6 summary、`sqlite3 .dump`、审计查询 | 每次发布归档到 `target/release-evidence/<date>/` |

**CI 建议**：SQLite E2E 跑 Linux/macOS/Windows；PG DDL 跑 Linux + service（无 DSN 明确 skip）；Playwright 首期只跑 Chromium；性能/安全为 nightly 或 release 前手动门。

---

## 7. 执行排期（与批 A–F 对齐）

| 阶段 | 内容 | 入口 | 出口（可验收） | 工期 |
|---|---|---|---|---|
| **S0** | 失败用例先行：AUTH-01、DUR-01、SEC-05、OBS-04 | P0 设计评审通过 | 4 条判据在当前代码**红**（有日志/rc） | 0.5d |
| **S1** | P0-1/2/3 + `/healthz` 修复 | S0 红 | AUTH-01/02/03/05/06、DUR-01/02、SEC-05、OBS-03/04 绿；无回归 | 1d |
| **S2** | API 契约 + E2E 骨架 + E2E-01..12 | S1 绿 | 12/12 绿；审计链 verify OK；OpenAPI 方法与路由一致（补门） | 2–3d |
| **S3** | 并发/耐久：RECV-05/06/07、DUR-03/04、PERF-01/02 | S2 绿 | 20 并发 0 不一致；备份恢复成功；p95 达标 | 1–2d |
| **S4** | 安全/性能/可观测：SEC-01..08、PERF-03..05、OBS-01/02 | S3 绿 | 无 high/critical；日志脱敏；限流不误伤 | 1d |
| **S5** | UI + staging：UI-01..06、seed、反代 allowlist、HTTPS | S4 绿 | Playwright 6/6；staging 冒烟绿；探活/告警可查 | 1d |
| **S6** | UAT/灰度/回滚：MIG-03、24h soak、Go/No-Go | S5 绿 | 回滚 < 15 min；24h 5xx < 0.1%；签字 | 0.5d |

**并行约束**：S1 只动 `server.rs`/`api.rs` 内嵌 HTML；S2 新增 test 文件；D1/D2/D4 的实现若与本计划并行，必须按文件归属约定先声明，避免共享工作树互相卷入提交。

---

## 8. Go/No-Go 清单（发布前逐项签字）

- [ ] **AUTH-01 已由红转绿**：无 token 访问 `/v1/trade/*` 返回 401（附修复前后各一次运行记录）
- [ ] AUTH-02/03/05/06 绿；控制台 token 流可用
- [ ] **DUR-01 绿**：重启后客户/合同/PO/付款仍在；`trade_db` 路径与迁移版本已打印
- [ ] **SEC-05 绿**：贸易写接口超限 429；正常流量不误伤
- [ ] `/healthz` 200；DB 故障时 503（OBS-04）
- [ ] E2E-01..12 全绿；每步有 DB 断言；审计链 verify OK
- [ ] RECV-05 回滚 + RECV-06 20 并发 0 不一致
- [ ] 备份/恢复演练成功（DUR-03）；回滚演练 < 15 min（MIG-03）
- [ ] 安全：无 high/critical；IDOR 范围已声明（首期单租户）；日志无 token/PII（SEC-07）
- [ ] 反代 allowlist 生效：公网只暴露 `/trade`、`/v1/trade/*`、`/api/*`；`/v1/chat/*`、`/ws` 不对外
- [ ] staging 24h soak：5xx < 0.1%，p95 达标，无 OOM/锁死
- [ ] 值班/告警/回滚负责人明确；发布窗口与数据备份完成

**任一项未勾选 ⇒ No-Go。** 禁止用「本地能跑」替代 staging 证据；禁止用 `open_memory` 的绿测替代持久化验收。

---

## 9. 回滚与应急预案

**发布前**：
1. `sqlite3 <trade.db> ".backup '<trade>-<YYYYMMDD-HHMM>.db'"`，校验 `integrity_check`。
2. 记录二进制版本/tag、迁移 `user_version`、配置快照（token 只记「已设置」，不落明文）。
3. 反代配置版本化；保留上一版二进制。

**发布**：停写 → 备份 → 启动（自动迁移）→ 冒烟（AUTH-03、E2E-01、E2E-04、`/healthz`）→ 放流量 5% → 观察 30 min → 全量。

**回滚触发**：5xx > 1% 持续 5 min；p95 > 1s；对账差异；审计断链；鉴权异常放行。

**回滚步骤**：停服 → 恢复备份（或前滚修复）→ 旧二进制 → 冒烟 → 观察 30 min → 记录 RPO（备份点之后的写入会丢，需业务确认）。

**数据修复**：SQLite 迁移无 down；优先前滚。禁止手工改生产库；必须改时先备份 + 双人复核 + 审计备注。

---

## 10. 风险与反范围

| 风险 | 影响 | 缓解 |
|---|---|---|
| SQLite 单写者 + 进程内 `Mutex<Connection>` | 写吞吐上限；并发收货排队 | WAL、busy_timeout、写接口限流；S3 实测 p95；超阈值再评估 PG |
| 单一共享 token | 审计无法区分操作人；离职轮换难 | 首期记录为已知限制；P1 设计 per-operator token / 反代身份头映射 actor |
| 无 TLS/安全头 | 明文传输 | 反代终止 TLS + HSTS + 安全头；禁止直接暴露 3000 |
| 共享开发机资源争用 | 构建/测试被 SIGKILL、artifact 锁 | 测试用独立 tempdir/端口；重型构建过 `nt_mem_gate`/`nt_build_lock`；数字只信干净检出 |
| 他窗 WIP（`nt_trade_pg_e2e.rs` MM、`desktop-ui/src/main.rs`） | 误提交/误改 | 本计划文件清单外不碰；提交 `--only` 后 `git log -S` 自查 |
| 空模块/门假阳性（`check-orphan-dirs` 对 `#[path]`） | 误删活代码 | 门告警先读现场；`handlers_consciousness` 已证活路径，勿动 |
| 时区/币种/舍入 | 对账差异 | 统一 UTC 存储、展示层本地化；金额整数分；汇率快照 |

**反范围（明确不做）**：消费者商城/购物车/在线支付直连；多租户/RBAC 全套；移动 App；PG 生产化；对象存储附件；E3 落地成本/E5 合规筛查（后续批次）。

---

## 11. 取证索引（2026-10-20）

| 结论 | 证据 |
|---|---|
| 鉴权只覆盖 `/api/` | `neotrix-core/src/l1_action/nt_io/nt_io_web/server.rs:261–283`（`starts_with("/api/")`） |
| 贸易路由 62 条唯一路径（77 条 `.route`） | `server.rs:392–612`（多行 `.route` 写法；行数统计会漏，须按路径字面量去重） |
| 控制台公开、fetch 无 Authorization | `server.rs:617`；`api.rs:974–1066`（`get/post` 在 `:1060–1061`） |
| token 存在 ⇒ 绑定 0.0.0.0 | `server.rs:717–719` |
| 限流只覆盖 `/api/`、300/min | `server.rs:287–305`、`:740` |
| 生产贸易库内存态 | `server.rs:747–748`（`TradeStore::open_memory()`） |
| 文件库能力已存在 | `nt_trade_store.rs:296–303`（`open` + `migrate`） |
| 无 `/health` | `nt_io_web` 模块 grep 零命中 |
| CORS 头函数未挂载 | `api.rs:1072` 仅定义，无调用点 |
| OpenAPI 门只验字符串 | `server.rs:850+`（`OPENAPI_YAML.contains(path)`） |
| PG e2e 只测 DDL/round-trip | `neotrix-core/tests/nt_trade_pg_e2e.rs`（`#![cfg(feature="postgres")]`；无 DSN skip） |
| 其他未鉴权暴露 | `server.rs:388–390`（`/v1/chat/completions`、`/v1/models`）、`:384`（`/ws`）、`:382`（`/chat`） |
| D3/D8 实现 | `nt_trade_store.rs`（事务 + `*_conn` helper + 回滚测试）；`nt_trade_pipeline.rs`（`pipeline_view_at`/`days_in_stage`） |

---

## 12. 核心建议执行实施清单（按依赖排序）

> 用法：每项完成必须在 TODO/交接留「先红后绿」证据；⛔「代码已写」不算完成，只认判据转绿 + 干净检出复跑。
> 顺序：上线阻断 **L** → 契约 **C** → 数据地基 **D** → 进化 **E** → 运营 **O**。ID 可直接搬进 TODO/issue。

### 12.1 第一批：上线阻断（S0–S1，约 3–4 人日）

| ID | 动作（文件/接口） | 验收（先红后绿） | 依赖 |
|---|---|---|---|
| L-01 | 鉴权覆盖 `/v1/trade/*`：抽 `requires_auth`；控制台 token 输入 + `Authorization`（`server.rs` / `api.rs`） | AUTH-01 无 token **401**（当前预计 200）、AUTH-02/03/05/06；predicate 单测 | — |
| L-02 | 绑定策略显式化：默认回环，`NEOTRIX_BIND` 才对外；token 不再隐含 `0.0.0.0`（`server.rs`） | AUTH-10；启动日志 bind/WARN | — |
| L-03 | 持久化：`NEOTRIX_TRADE_DB` → `TradeStore::open`；WAL/busy_timeout；失败 fail-closed（`server.rs`） | DUR-01 重启数据在；DUR-02 迁移幂等；DUR-04 只读拒绝启动 | — |
| L-04 | 限流覆盖 `/v1/trade`：POST 60/min；429 + `Retry-After`（`server.rs`） | SEC-05；20 并发正常流量不误伤 | L-01 |
| L-05 | `/healthz` + `/readyz`（DB 检查）；启动日志（`server.rs`） | OBS-04；DB 故障 503 | L-03 |
| L-06 | 反代：TLS/HSTS/安全头 + allowlist（只放 `/trade`、`/v1/trade/*`、`/api/*`） | 外网扫描仅允许路径；`/v1/chat/*`、`/ws` 不可达 | L-02 |
| L-07 | 测试骨架：`trade_web_smoke.sh` + `nt_trade_web_e2e.rs`（spawn 二进制 + 临时库） | smoke 当前对 AUTH-01 红；L-01/L-03 后转绿；E2E 骨架可编译 | — |

### 12.2 第二批：契约与业务链（S2，2–3 人日）

| ID | 动作（文件/接口） | 验收（先红后绿） | 依赖 |
|---|---|---|---|
| C-01 | 12 条业务链 E2E（询价→报价→合同→PO→收货→付款→发货→结算），每步 DB 断言（`tests/nt_trade_web_e2e.rs`） | E2E-01..12 全绿；审计链 verify OK | L-01/L-03/L-07 |
| C-02 | OpenAPI 门从路由表派生（双向集合 + 方法）；CONTRACT-01/02 | 删/加路由必红；62 条路径无空 404 | C-01 |
| C-03 | 统一错误 JSON；无 SQL/路径泄露；输入校验 | SEC-02/08；4xx 结构化 | L-01 |
| C-04 | 审计/日志：每写 +1；请求日志脱敏 | OBS-01/02；SEC-07 | C-01 |

### 12.3 第三批：数据正确性地基（批 A–D）

| ID | 动作（文件/接口） | 验收（先红后绿） | 依赖 |
|---|---|---|---|
| D1 | 金额整数化（分）：报价/合同/PO/付款字段 + 迁移 + 回填 + 对账查询 | MONEY-01/05；0 差异；金额路径无 `f64` | C-01 |
| D2 | 汇率快照：合同确认时落 `fx_rate_snapshot`；付款/退款引用快照 id | MONEY-02/03；退款原汇率 | D1 |
| D3 | 收货事务验证：干净检出单测 + 变异探针 + HTTP RECV-05/06 | RECV-05 回滚；20 并发 0 不一致；探针红→绿 | C-01 |
| D4 | 幂等：`Idempotency-Key` + 表 + 重放/冲突/TTL/并发 | IDEM-01..04；RECV-06 | D3 |
| D5 | 三单匹配：`vendor_invoice` + PO/收货/发票匹配；不符阻断付款 | 未收货不付款；差异可解释 | D1/D3 |
| D7 | 库存台账：movements 表；余额=流水和；回填/对账 | E2E-07；余额=ledger；0 差异 | D3 |
| D6 | 审计可靠性：哈希链/outbox 与业务同事务；verify/篡改测试 | E2E-09；篡改必红；无静默丢审计 | D3/D5 |
| D8 | 分析口径验证：`pipeline_view_at` + dashboard KPI 测试 | E2E-12；D8 单测 | — |

### 12.4 第四批：进化能力（批 B–F）

| ID | 动作（文件/接口） | 验收（先红后绿） | 依赖 |
|---|---|---|---|
| E1 | 报价→PI 生命周期：版本/过期/审批/转单守卫 | 过期报价不可转单；版本可追溯 | D1/D2 |
| E2 | 履约中台：部分出运/收货、里程碑、异常队列 | 部分履约余额正确；异常可追踪 | D5/D7 |
| E3 | 落地成本/HS/Incoterms：运费/保险/关税拆分，DDP 可解释 | 成本分解可解释；Incoterms 规则 | D1 |
| E4 | 资金/对账：多币种轧平、LC 检查清单、DSO | 多币种 0 差异；DSO 一致 | D2/D5 |
| E5 | 合规筛查 fail-closed：制裁/出口管制；命中阻断；人工复核留痕 | 命中必阻断；无绕过；审计 | D6 |
| E6 | 智能建议：比价/补货/异常；建议可回放；不越权写 | 建议有依据；未批准不执行 | E1/E2 |

### 12.5 第五批：上线运营（S4–S6）

| ID | 动作（文件/接口） | 验收（先红后绿） | 依赖 |
|---|---|---|---|
| O-01 | staging：seed、HTTPS、反代、固定域名、PII 脱敏 | staging 冒烟绿；外部只达允许路径 | L-06 |
| O-02 | 负载/性能：k6/oha；读 p95<200ms、写 p95<500ms（staging 校准） | PERF-01..05；20 并发无锁死 | C-01 |
| O-03 | 备份/恢复 + 回滚演练：`.backup`、旧二进制、<15min | DUR-03/MIG-03；RPO 记录 | L-03 |
| O-04 | 24h soak + Go/No-Go 逐项签字 | 5xx<0.1%；无 OOM/锁死；Go | O-01..O-03 |
| O-05 | runbook/值班/告警：探活、5xx、锁、磁盘、审计断链 | 告警可触发；回滚负责人明确 | O-04 |

### 12.6 关键路径与并行

- **关键路径**：L-01 → L-02 → L-03 → L-07 → C-01 → D3 → D1 → D2 → D4 → D5/D7 → D6 → E1/E2 → O-03 → O-04。
- **可并行**：L-04/L-05（L-01 后）· C-02/C-03/C-04（C-01 后）· E3/E5（D1/D6 后）· O-02（C-01 后）。
- **明确不做**：消费者商城/购物车、支付网关直连、多租户/RBAC 全套、首期 PG 生产化、移动 App。

### 12.7 S0 起手命令（证据模板）

```sh
# 隔离环境；当前未修 L-02 时 token 会绑 0.0.0.0，勿在不可信网络跑
DB=$(mktemp -d)/trade.db
NEOTRIX_API_TOKEN=test NEOTRIX_TRADE_DB="$DB" \
  target/debug/neotrix serve --addr 127.0.0.1:3100 &
# 1) AUTH-01：修复前预计 200，修复后必须 401
curl -s -o /dev/null -w 'no-token=%{http_code}\n' http://127.0.0.1:3100/v1/trade/dashboard
# 2) AUTH-03：正确 token 必须 200
curl -s -o /dev/null -w 'token=%{http_code}\n' -H 'Authorization: Bearer test' http://127.0.0.1:3100/v1/trade/dashboard
# 3) OBS-04：修复前 404，修复后 200
curl -s -o /dev/null -w 'health=%{http_code}\n' http://127.0.0.1:3100/healthz
# 4) 记录后 kill；重启同 DB 验证 DUR-01
kill %1
```

> ⛔ 若当前二进制不存在/过期，先在干净 worktree 构建；不要在主工作树跑全量 `cargo test`。所有输出（HTTP 码、日志、DB 路径）贴进交接/TODO。
> 注：L-03 之前 `NEOTRIX_TRADE_DB` 尚未被读取，DUR-01 必红；AUTH-01/OBS-04 可直接用于 S0。

---

## 13. 与既有文档的关系

- 本文承接 `2026-10-20-trade-ecommerce-benchmark-core-recommendations.md` 的 §5（D1–D8）与 §7（批 A–F），只新增**上线测试设计与门禁**，不改业务语义。
- D3/D8 代码已落，干净 worktree 的全量 lib 验证待构建锁释放后回填；本文不把「已写代码」记作「已验证」。
- 本文的 P0-1/2/3 与 S0–S6 已同步进 `TODO.yml`（`trade-web-launch-blockers`），并在交接文档留指针；实现顺序以「先证明失败，再修」为准。

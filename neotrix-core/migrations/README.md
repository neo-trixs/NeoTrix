# 贸易域迁移（`neotrix-core/migrations/`）

## 现状

- V1 基线 = `trade_customers` + `trade_deals`（客户档/商机，整档 JSON + 索引列）。
- SQLite 真跑（`TradeStore::migrate()`，版本表 `schema_migrations` 幂等）。
  全序列与 `migrate()` 同源：`nt_trade_store.rs::trade_migration_ddl()`
  （`schema_migrations` → V1 … → V10）。
- 文件件与 Rust DDL 的对等关系：
  - `001_trade_core.sql` = V1+V2+V3（`schema_pg_parity` 归一化等值钉死）；
  - `002_payments_shipments.sql` = 审计列 + 事件表增量（含 PG 侧独有内容，
    `schema_pg_parity_v2` 包含式钉死）；
  - `003_purchase_requests.sql` = V4（`schema_pg_parity_v3` 归一化等值钉死）。
- **PG 上机（2026-10-19 实测 · PostgreSQL 16）**：001+002+003 与 V1..V10
  全序列真跑通过——12 生产表 + 2 事件表 + 版本表，客户/审计 round-trip 成真
  （`tests/nt_trade_pg_e2e.rs`，`TRADE_PG_DSN` 门控）。
  上机发现并修复：V10 曾用 SQLite 专有 `AUTOINCREMENT`（PG `syntax error`），
  已改 `id INTEGER PRIMARY KEY`（SQLite 侧仍自增；PG 侧省略 id 插入需显式给值，
  见下表）。

## PG 上机集成测（`TRADE_PG_DSN` 门控）

```sh
# 无 DSN 即 skip（不挂红；CI 无 PG service 走此路）
cargo test -p neotrix --features postgres --test nt_trade_pg_e2e

# 本机真跑（brew postgresql@16 为例）
TRADE_PG_DSN='postgresql://neo@127.0.0.1:5432/postgres' \
  cargo test -p neotrix --features postgres --test nt_trade_pg_e2e
```

- scratch schema `nt_trade_pgtest`：开场重置、跑完即除（可重跑，panic 残留不传染）。
- 默认构建（不带 `--features postgres`）由 Cargo `required-features` 整包跳过该目标。

## Postgres 切流差（查询层，不在 DDL 里）

| 点 | SQLite 现状 | Postgres 改法 |
|---|---|---|
| 占位符 | `?1` | `$1` |
| 大小写不敏感查重 | `COLLATE NOCASE` | `ILIKE` 或 `LOWER()` 双边 |
| 模糊拼接 | `LIKE '%' \|\| ? \|\| '%'` | 同语法通用 |
| upsert | `ON CONFLICT(id) DO UPDATE` | 同语法通用（9.5+） |
| 审计日志 id（trade_audit_log） | `INTEGER PRIMARY KEY` 省略 id 即自增 | 需显式给值，或改 `GENERATED … AS IDENTITY` |

## 驱动接线与下一步

- sqlx 已接线（`postgres = ["dep:sqlx"]`，2026-10-18）；DDL 已上机。
- `PgTradeStoreImpl` 仍为方法级桩（7 方法全 Err，报错串指向本节）；
  **查询层移植未启动**——移植面 = 把 `rusqlite::Connection` 换成 sqlx 连接 +
  按上表改写查询串；`TradeStore` 方法签名已可移植（`Result<_, String>`、
  `&mut self`、参数绑定），单测（roundtrip/query/duplicates/deals）原样复跑即验收。

# 贸易域迁移（`neotrix-core/migrations/`）

## 现状

- V1 基线 = `trade_customers` + `trade_deals`（客户档/商机，整档 JSON + 索引列）。
- SQLite 真跑（`TradeStore::migrate()`，版本表 `schema_migrations` 幂等）。
- Postgres：`001_trade_core.sql` 与 Rust 内 `TRADE_SCHEMA_V1` 逐字对等
  （`schema_pg_parity` 测试钉死）——DDL 双兼容，建表语句可直接 `psql -f`。

## Postgres 切流差（查询层，不在 DDL 里）

| 点 | SQLite 现状 | Postgres 改法 |
|---|---|---|
| 占位符 | `?1` | `$1` |
| 大小写不敏感查重 | `COLLATE NOCASE` | `ILIKE` 或 `LOWER()` 双边 |
| 模糊拼接 | `LIKE '%' \|\| ? \|\| '%'` | 同语法通用 |
| upsert | `ON CONFLICT(id) DO UPDATE` | 同语法通用（9.5+） |

## 驱动接线点（BLOCKED：无网络加依赖、无 docker/现网验证）

- 加 `tokio-postgres`（或 `sqlx`）依赖 → 本机无 crates.io 通路（403），
  待网络恢复后 `cargo add`。
- `TradeStore` 方法签名已可移植（`Result<_, String>`、`&mut self`、
  参数绑定）——移植面 = 把 `rusqlite::Connection` 换成 PG client +
  上表查询串改写，单测（roundtrip/query/duplicates/deals）原样复跑即验收。
- 有现网后：`psql -f 001_trade_core.sql` 建表 → `TRADE_PG_DSN` 门控集成测
  （仿 `INTEGRATION_DATABASE_URL` 跳过模式，无 DSN 即 skip 不挂红）。

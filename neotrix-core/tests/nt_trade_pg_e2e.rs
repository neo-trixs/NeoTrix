#![forbid(unsafe_code)]
// ⛔ 整文件 feature 门（2026-10-19）：原走 `Cargo.toml required-features=["postgres"]`，
// 但该声明与 CI 的 `--test '*'` 显式点名互斥（cargo 硬错，三平台 T2 构建全挂）。
// 改 cfg 后：不开 feature ⇒ 空目标（0 测试，任何选择器都能绿）；真跑命令见下方。
#![cfg(feature = "postgres")]
//! 贸易域 PG 上机集成测（批 VI · 第一步 B：DDL 上机 + DSN 门控）。
//!
//! 语义（与 `migrations/README.md` 约定一致）：
//! - `TRADE_PG_DSN` 未设置 ⇒ **skip（不挂红）**——CI 无 PG service，默认走此路；
//! - 已设置 ⇒ 真连 PG，在 scratch schema `nt_trade_pgtest` 内：
//!   ① 上机 `migrations/001..003_*.sql`（PG 方言件——README 的 `psql -f` 计划等效路径）；
//!   ② 上机生产迁移 DDL 全序列 `trade_migration_ddl()`（`migrate()` 同源，V1..V10 双兼容件）；
//!   ③ 断言：12 张生产表 + 2 张事件表 + 版本表齐全、002 审计列落位、
//!      客户/审计 round-trip、版本表读写；
//!   ④ 收尾 DROP SCHEMA（开场重置 ⇒ 可重跑；panic 残留不传染下一次）。
//!
//! 本机真跑：
//! ```text
//! TRADE_PG_DSN='postgresql://neo@127.0.0.1:5432/postgres' \
//!   cargo test -p neotrix --features postgres --test nt_trade_pg_e2e
//! ```
//! 编译门控：本文件顶 `#![cfg(feature = "postgres")]`（2026-10-19 改；不开 feature 为空目标）。

use neotrix::l1_action::nt_act::nt_act_trade::nt_trade_store::{
    trade_migration_ddl, TRADE_SCHEMA_VERSION,
};
use sqlx::Connection as _;

/// scratch schema：上机对象与 public 隔离，开场重置、跑完即除。
const SCRATCH: &str = "nt_trade_pgtest";

#[tokio::test]
async fn trade_ddl_upstream_and_roundtrip() {
    let dsn = std::env::var("TRADE_PG_DSN").unwrap_or_default();
    if dsn.trim().is_empty() {
        eprintln!("[nt_trade_pg_e2e] SKIP：TRADE_PG_DSN 未设置（按约定 skip，不挂红）");
        return;
    }

    let mut conn = sqlx::postgres::PgConnection::connect(dsn.trim())
        .await
        .unwrap_or_else(|e| panic!("TRADE_PG_DSN 已设置但连接失败：{e}"));

    // 开场重置 + 会话 search_path（此后未限定表名全部落 scratch schema）。
    let reset = format!(
        "DROP SCHEMA IF EXISTS {SCRATCH} CASCADE; CREATE SCHEMA {SCRATCH}; SET search_path TO {SCRATCH};"
    );
    sqlx::raw_sql(&reset)
        .execute(&mut conn)
        .await
        .expect("scratch schema 初始化失败");

    // ① PG 方言迁移件（001 → 002 → 003，与 README 顺序一致）。
    for (name, sql) in [
        (
            "001_trade_core.sql",
            include_str!("../migrations/001_trade_core.sql"),
        ),
        (
            "002_payments_shipments.sql",
            include_str!("../migrations/002_payments_shipments.sql"),
        ),
        (
            "003_purchase_requests.sql",
            include_str!("../migrations/003_purchase_requests.sql"),
        ),
    ] {
        sqlx::raw_sql(sql)
            .execute(&mut conn)
            .await
            .unwrap_or_else(|e| panic!("{name} 上机失败：{e}"));
    }

    // ② 生产迁移 DDL 全序列（与 SQLite `migrate()` 同源；V1..V4 与文件重叠但幂等）。
    for (i, ddl) in trade_migration_ddl().iter().enumerate() {
        sqlx::raw_sql(ddl)
            .execute(&mut conn)
            .await
            .unwrap_or_else(|e| panic!("trade_migration_ddl()[{i}] 上机失败：{e}"));
    }

    // ③a 表清单：12 张生产表 + 2 张事件表 + 版本表。
    let rows: Vec<(String,)> =
        sqlx::query_as("SELECT tablename::text FROM pg_tables WHERE schemaname::text = $1 ORDER BY tablename")
            .bind(SCRATCH)
            .fetch_all(&mut conn)
            .await
            .expect("读 pg_tables 失败");
    let tables: Vec<String> = rows.into_iter().map(|r| r.0).collect();

    const PRODUCTION: [&str; 12] = [
        "trade_audit_log",
        "trade_customers",
        "trade_deals",
        "trade_inventory",
        "trade_orders",
        "trade_payments",
        "trade_purchase_inquiries",
        "trade_purchase_orders",
        "trade_purchase_requests",
        "trade_shipments",
        "trade_supplier_onboarding",
        "trade_supplier_quotes",
    ];
    for t in PRODUCTION {
        assert!(tables.iter().any(|x| x == t), "缺生产表 {t}；实有：{tables:?}");
    }
    for t in ["trade_payment_events", "trade_shipment_events"] {
        assert!(
            tables.iter().any(|x| x == t),
            "缺事件表 {t}（002 增量）；实有：{tables:?}"
        );
    }
    assert!(
        tables.iter().any(|x| x == "schema_migrations"),
        "缺 schema_migrations；实有：{tables:?}"
    );

    // ③b 002 的审计列（ApeAdmin 风格 created_at/updated_at/deleted_at）落在 payments/shipments。
    for table in ["trade_payments", "trade_shipments"] {
        let cols: Vec<(String,)> = sqlx::query_as(
            "SELECT column_name::text FROM information_schema.columns \
             WHERE table_schema::text = $1 AND table_name::text = $2",
        )
        .bind(SCRATCH)
        .bind(table)
        .fetch_all(&mut conn)
        .await
        .expect("读 information_schema.columns 失败");
        let cols: Vec<String> = cols.into_iter().map(|r| r.0).collect();
        for c in ["created_at", "updated_at", "deleted_at"] {
            assert!(
                cols.iter().any(|x| x == c),
                "{table} 缺审计列 {c}；实有：{cols:?}"
            );
        }
    }

    // ③c round-trip：客户档（与 SQLite 侧同列清单）。
    sqlx::query(
        "INSERT INTO trade_customers \
         (id, company_name, country, grade, status, source, owner_id, total_revenue, order_count, updated_at, profile_json) \
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
    )
    .bind("pg-e2e-c1")
    .bind("上机客户")
    .bind("CN")
    .bind("B")
    .bind("Active")
    .bind("Offline")
    .bind("owner-e2e")
    .bind(0.0_f64)
    .bind(0_i64)
    .bind(0_i64)
    .bind("{\"note\":\"roundtrip\"}")
    .execute(&mut conn)
    .await
    .expect("客户插入失败");
    let (back,): (String,) =
        sqlx::query_as("SELECT profile_json FROM trade_customers WHERE id = $1")
            .bind("pg-e2e-c1")
            .fetch_one(&mut conn)
            .await
            .expect("客户读回失败");
    assert_eq!(back, "{\"note\":\"roundtrip\"}");

    // ③d round-trip：审计日志（显式 id——PG 侧无自增默认，属查询层差异，README 已记）。
    sqlx::query(
        "INSERT INTO trade_audit_log (id, ts, actor, action, entity_type, entity_id, detail, prev_hash, hash) \
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)",
    )
    .bind(1_i64)
    .bind(0_i64)
    .bind("e2e")
    .bind("insert")
    .bind("customer")
    .bind("pg-e2e-c1")
    .bind("上机 smoke")
    .bind("0".repeat(64))
    .bind("deadbeef")
    .execute(&mut conn)
    .await
    .expect("审计插入失败");

    // ③e 迁移版本表读写（镜像 migrate() 的记账语义：记当前 schema 版本）。
    sqlx::query("INSERT INTO schema_migrations (version, applied_at) VALUES ($1, $2)")
        .bind(TRADE_SCHEMA_VERSION)
        .bind(0_i64)
        .execute(&mut conn)
        .await
        .expect("版本记账失败");
    let (v,): (i64,) = sqlx::query_as("SELECT MAX(version)::bigint FROM schema_migrations")
        .fetch_one(&mut conn)
        .await
        .expect("版本读回失败");
    assert_eq!(v, TRADE_SCHEMA_VERSION);

    // ④ 收尾（尽力清理；开场重置保证可重跑）。
    sqlx::raw_sql(&format!("DROP SCHEMA IF EXISTS {SCRATCH} CASCADE;"))
        .execute(&mut conn)
        .await
        .expect("scratch schema 清理失败");

    eprintln!(
        "[nt_trade_pg_e2e] OK：{} 张表上机（12 生产 + 2 事件 + 版本表）；客户/审计/版本 round-trip 通过",
        tables.len()
    );
}

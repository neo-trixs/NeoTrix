-- 001_trade_core.sql — 贸易域基线 schema（Postgres 方言）。
--
-- 与 `nt_trade_store.rs::TRADE_SCHEMA_V1` 逐字对等（`schema_pg_parity` 测试钉死，
-- 空白/注释归一化后相等）。DDL 刻意只用双兼容语法：
--   TEXT/REAL/INTEGER 主键与默认值、CREATE TABLE/INDEX IF NOT EXISTS ——
--   SQLite 与 Postgres 逐字通用，无需改写。
-- 查询层方言差（不在本文件，在 Rust 查询串里，见 README）：`?`→`$n` 占位、
-- `COLLATE NOCASE`→`ILIKE`/`LOWER()`、`ON CONFLICT DO UPDATE` 两边通用。
CREATE TABLE IF NOT EXISTS trade_customers (
    id TEXT PRIMARY KEY,
    company_name TEXT NOT NULL,
    country TEXT NOT NULL DEFAULT '',
    grade TEXT NOT NULL DEFAULT '"D"',
    status TEXT NOT NULL DEFAULT '"Lead"',
    source TEXT NOT NULL DEFAULT '"Offline"',
    owner_id TEXT NOT NULL DEFAULT '',
    total_revenue REAL NOT NULL DEFAULT 0,
    order_count INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL DEFAULT 0,
    profile_json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_customers_country ON trade_customers(country);
CREATE INDEX IF NOT EXISTS idx_customers_owner ON trade_customers(owner_id);
CREATE TABLE IF NOT EXISTS trade_deals (
    id TEXT PRIMARY KEY,
    customer_id TEXT NOT NULL DEFAULT '',
    stage TEXT NOT NULL DEFAULT '"NewLead"',
    expected_amount REAL NOT NULL DEFAULT 0,
    actual_amount REAL,
    currency TEXT NOT NULL DEFAULT 'USD',
    owner_id TEXT NOT NULL DEFAULT '',
    updated_at INTEGER NOT NULL DEFAULT 0,
    deal_json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_deals_customer ON trade_deals(customer_id);
CREATE INDEX IF NOT EXISTS idx_deals_stage ON trade_deals(stage);

-- V2（SIM-71 货运台账）：事件溯源存储，状态列与推导值同步。
CREATE TABLE IF NOT EXISTS trade_shipments (
    id TEXT PRIMARY KEY,
    deal_id TEXT NOT NULL DEFAULT '',
    bl_number TEXT NOT NULL DEFAULT '',
    origin TEXT NOT NULL DEFAULT '',
    destination TEXT NOT NULL DEFAULT '',
    carrier TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT '"Created"',
    eta INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL DEFAULT 0,
    shipment_json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_shipments_deal ON trade_shipments(deal_id);
CREATE INDEX IF NOT EXISTS idx_shipments_status ON trade_shipments(status);

-- V3（SIM-72 收款台账）：Medusa 收单生命周期熔炼；状态机由 store 方法把守。
CREATE TABLE IF NOT EXISTS trade_payments (
    id TEXT PRIMARY KEY,
    contract_id TEXT NOT NULL DEFAULT '',
    payment_type TEXT NOT NULL DEFAULT '"Other"',
    amount REAL NOT NULL DEFAULT 0,
    currency TEXT NOT NULL DEFAULT 'USD',
    status TEXT NOT NULL DEFAULT '"Received"',
    updated_at INTEGER NOT NULL DEFAULT 0,
    payment_json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_payments_contract ON trade_payments(contract_id);
CREATE INDEX IF NOT EXISTS idx_payments_status ON trade_payments(status);

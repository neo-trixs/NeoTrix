-- 002_payments_shipments.sql — 贸易域支付与货运增量 schema（Postgres 方言）。
--
-- 参考外部源 `KevinLiss/ApeAdmin`（MIT）的表设计：
--   - IDMixin: id TEXT PRIMARY KEY（NeoTrix 保持 UUID 文本主键，与 ApeAdmin 整数自增不同）
--   - TimestampMixin: created_at/updated_at（DateTime(timezone=True)，server_default=func.now()）
--   - SoftDeleteMixin: deleted_at（DateTime(timezone=True)，nullable，软删除）
--   - 关系表：外键 + 主键复合，ondelete="CASCADE"
--
-- 与 `nt_trade_store.rs` 的 `TRADE_SCHEMA_V2/V3` 对等（`schema_pg_parity` 测试钉死）。
-- DDL 刻意只用双兼容语法：TEXT/REAL/INTEGER/BOOLEAN/TIMESTAMP 主键与默认值、
-- CREATE TABLE/INDEX IF NOT EXISTS —— SQLite 与 Postgres 逐字通用。
-- 查询层方言差（不在本文件，在 Rust 查询串里）：`?`→`$n` 占位、
-- `COLLATE NOCASE`→`ILIKE`/`LOWER()`、`ON CONFLICT DO UPDATE` 两边通用。
--
-- V2：trade_shipments（货运台账，事件溯源，状态列与推导值同步）。
-- V3：trade_payments（收款台账，Medusa 授权→收单→退款生命周期，状态机由 store 方法把守）。
--
-- 本增量在 V1/V2/V3 基础上叠加 ApeAdmin 风格的审计列：
--   created_at/updated_at：行级创建/修改时间戳（服务端默认 now()）。
--   deleted_at：软删除标记（NULL=未删除，非NULL=已删除，查询需过滤）。

-- ============================================================
-- 1. trade_payments 增强列（V3 基础上叠加审计列）
-- ============================================================
ALTER TABLE trade_payments
    ADD COLUMN IF NOT EXISTS created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW(),
    ADD COLUMN IF NOT EXISTS updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW(),
    ADD COLUMN IF NOT EXISTS deleted_at TIMESTAMP WITH TIME ZONE NULL DEFAULT NULL;

-- created_at/updated_at 索引（按时间范围查询常用）
CREATE INDEX IF NOT EXISTS idx_payments_created_at ON trade_payments(created_at);
CREATE INDEX IF NOT EXISTS idx_payments_updated_at ON trade_payments(updated_at);
-- 软删除查询常用（deleted_at IS NULL）
CREATE INDEX IF NOT EXISTS idx_payments_deleted_at ON trade_payments(deleted_at);

-- ============================================================
-- 2. trade_shipments 增强列（V2 基础上叠加审计列）
-- ============================================================
ALTER TABLE trade_shipments
    ADD COLUMN IF NOT EXISTS created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW(),
    ADD COLUMN IF NOT EXISTS updated_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW(),
    ADD COLUMN IF NOT EXISTS deleted_at TIMESTAMP WITH TIME ZONE NULL DEFAULT NULL;

CREATE INDEX IF NOT EXISTS idx_shipments_created_at ON trade_shipments(created_at);
CREATE INDEX IF NOT EXISTS idx_shipments_updated_at ON trade_shipments(updated_at);
CREATE INDEX IF NOT EXISTS idx_shipments_deleted_at ON trade_shipments(deleted_at);

-- ============================================================
-- 3. trade_shipment_events（货运事件溯源明细表，新增）
--    对应 `ShipmentEvent`：event_type/location/timestamp/note，
--    事件溯源的每一条快照，审计追溯用。
-- ============================================================
CREATE TABLE IF NOT EXISTS trade_shipment_events (
    id TEXT PRIMARY KEY,
    shipment_id TEXT NOT NULL,
    event_type TEXT NOT NULL,
    location TEXT NOT NULL DEFAULT '',
    timestamp INTEGER NOT NULL DEFAULT 0,
    note TEXT,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW(),
    CONSTRAINT fk_shipment_events_shipment
        FOREIGN KEY (shipment_id) REFERENCES trade_shipments(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_shipment_events_shipment ON trade_shipment_events(shipment_id);
CREATE INDEX IF NOT EXISTS idx_shipment_events_event_type ON trade_shipment_events(event_type);
CREATE INDEX IF NOT EXISTS idx_shipment_events_timestamp ON trade_shipment_events(timestamp);
CREATE INDEX IF NOT EXISTS idx_shipment_events_created_at ON trade_shipment_events(created_at);

-- ============================================================
-- 4. trade_payment_events（收款事件溯源明细表，新增）
--    对应收款状态机状态变更（Received→Verified→Paid 等），
--    每次 `transition_product` 产生一条事件，审计追溯用。
-- ============================================================
CREATE TABLE IF NOT EXISTS trade_payment_events (
    id TEXT PRIMARY KEY,
    payment_id TEXT NOT NULL,
    event_type TEXT NOT NULL,
    from_status TEXT,
    to_status TEXT NOT NULL,
    note TEXT,
    created_at TIMESTAMP WITH TIME ZONE NOT NULL DEFAULT NOW(),
    CONSTRAINT fk_payment_events_payment
        FOREIGN KEY (payment_id) REFERENCES trade_payments(id) ON DELETE CASCADE
);

CREATE INDEX IF NOT EXISTS idx_payment_events_payment ON trade_payment_events(payment_id);
CREATE INDEX IF NOT EXISTS idx_payment_events_event_type ON trade_payment_events(event_type);
CREATE INDEX IF NOT EXISTS idx_payment_events_created_at ON trade_payment_events(created_at);

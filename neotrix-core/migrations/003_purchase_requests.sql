-- 003_purchase_requests.sql — 贸易域采购申请单增量 schema（Postgres 方言）。
--
-- 来源：《采购部日常工作流程图-2026》——
--   step8 接单提交申请单：提交《采购申请单》+ PI，当日 12:00 前给采购；
--   step9 确认申请单：采购确认，通知跟单制作合同；新进供应商需
--         《供应商准入资格审批单》至总经理；
--   step10 制作合同：>6W 总经理审批，<6W 采购经理审批，新厂商总经理。
--
-- 与 `nt_trade_store.rs` 的 `TRADE_SCHEMA_V4` 对等。
-- DDL 双兼容语法（TEXT/REAL/INTEGER、CREATE TABLE/INDEX IF NOT EXISTS），
-- 可直接 `psql -f`；SQLite 侧由 `TradeStore::migrate()` 幂等应用。
--
-- 状态列存 JSON 字符串（与 V2/V3 同律），枚举取值：
--   "Submitted" / "Confirmed" / "Rejected" / "Contracted"
-- 审批级别（采购经理/总经理）由金额与新供应商标记实时推导，不入库
-- （见 `nt_trade_purchase.rs` 的 `required_tier()`）。

CREATE TABLE IF NOT EXISTS trade_purchase_requests (
    id TEXT PRIMARY KEY,
    pi_ref TEXT NOT NULL DEFAULT '',
    supplier_id TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT '"Submitted"',
    total_amount REAL NOT NULL DEFAULT 0,
    currency TEXT NOT NULL DEFAULT 'CNY',
    is_new_supplier INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL DEFAULT 0,
    request_json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_purchase_requests_status ON trade_purchase_requests(status);
CREATE INDEX IF NOT EXISTS idx_purchase_requests_supplier ON trade_purchase_requests(supplier_id);

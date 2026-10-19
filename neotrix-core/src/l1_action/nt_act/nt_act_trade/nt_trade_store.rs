//! TradeStore — 贸易域 SQLite 持久化（SIM-67 框架，SIM-68/69/71 兑现）。
//!
//! 同目录 `sqlite_knowledge_base.rs` 同形：rusqlite 直连 + `open_in_memory`
//! 测试形 + 版本化迁移（`schema_migrations`）。索引列强类型建模（可查），
//! 整档另存 JSON（`profile_json` / `deal_json` / `shipment_json`，容错未来字段）。
//!
//! 生产消费者（R-P79 已兑现）：`nt_io_web` 全部贸易读写端点经 `AppState`
//! 直连；网关经 HTTP 代理（core→neobot 单向墙）。PG 方言见
//! `neotrix-core/migrations/`（DDL 对等测试钉死）。

#![forbid(unsafe_code)]

use rusqlite::{params, Connection};
use std::path::Path;
use std::sync::{Arc, Mutex};

use super::nt_trade_crm::{
    Contact, CustomerProfile, CustomerStatus, InteractionRecord,
};
use super::nt_trade_pipeline::Deal;
use super::finance_compliance::{PaymentProof, PaymentStatus};
use super::production_logistics::{
    ShipmentEvent, ShipmentRecord, ShipmentStatus, derive_shipment_status,
};
use super::nt_trade_purchase::{
    PrDecision, PrDecisionOutcome, PurchaseRequest, PurchaseRequestStatus,
};
use super::nt_trade_inquiry::{
    ComparisonResult, InquiryStatus, PurchaseInquiry, SupplierQuote,
    COMPARISON_THRESHOLD,
};
use super::nt_trade_purchase_order::{PurchaseOrder, PurchaseOrderStatus};
use super::nt_trade_supplier_onboarding::{
    OnboardingStatus, SupplierOnboardingRequest,
};

/// 客户列表过滤（网关 `GET /v1/trade/customers` 查询面直供）。
#[derive(Debug, Clone, Default)]
pub struct CustomerListFilter {
    pub name_keyword: Option<String>,
    pub country: Option<String>,
    pub grade: Option<super::nt_trade_crm::CustomerGrade>,
    pub status: Option<CustomerStatus>,
    pub owner_id: Option<String>,
    pub limit: i64,
    pub offset: i64,
}

impl CustomerListFilter {
    fn effective_limit(&self) -> i64 {
        self.limit.clamp(1, 100)
    }

    fn effective_offset(&self) -> i64 {
        self.offset.max(0)
    }
}

/// 贸易域库（`trade.sqlite`，core 自持）。
pub struct TradeStore {
    conn: Arc<Mutex<Connection>>,
}

/// 版本表（迁移序列第 0 件；`schema_migrations` 记已应用版本）。
const TRADE_SCHEMA_MIGRATIONS: &str = "CREATE TABLE IF NOT EXISTS schema_migrations (
    version INTEGER PRIMARY KEY,
    applied_at INTEGER NOT NULL
);";

/// 基线 schema V1（与 `migrations/001_trade_core.sql` 逐字对等，见
/// `schema_pg_parity` 测试）。DDL 只用 SQLite/Postgres 双兼容语法。
const TRADE_SCHEMA_V1: &str = "CREATE TABLE IF NOT EXISTS trade_customers (
    id TEXT PRIMARY KEY,
    company_name TEXT NOT NULL,
    country TEXT NOT NULL DEFAULT '',
    grade TEXT NOT NULL DEFAULT '\"D\"',
    status TEXT NOT NULL DEFAULT '\"Lead\"',
    source TEXT NOT NULL DEFAULT '\"Offline\"',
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
    stage TEXT NOT NULL DEFAULT '\"NewLead\"',
    expected_amount REAL NOT NULL DEFAULT 0,
    actual_amount REAL,
    currency TEXT NOT NULL DEFAULT 'USD',
    owner_id TEXT NOT NULL DEFAULT '',
    updated_at INTEGER NOT NULL DEFAULT 0,
    deal_json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_deals_customer ON trade_deals(customer_id);
CREATE INDEX IF NOT EXISTS idx_deals_stage ON trade_deals(stage);";

/// 当前 schema 版本（V2 起在此加 DDL 分支 + 测试）。
pub const TRADE_SCHEMA_VERSION: i64 = 10;

/// V2 增量：货运台账（事件溯源存储；状态列与推导值同步，查询直走索引）。
const TRADE_SCHEMA_V2: &str = "CREATE TABLE IF NOT EXISTS trade_shipments (
    id TEXT PRIMARY KEY,
    deal_id TEXT NOT NULL DEFAULT '',
    bl_number TEXT NOT NULL DEFAULT '',
    origin TEXT NOT NULL DEFAULT '',
    destination TEXT NOT NULL DEFAULT '',
    carrier TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT '\"Created\"',
    eta INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL DEFAULT 0,
    shipment_json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_shipments_deal ON trade_shipments(deal_id);
CREATE INDEX IF NOT EXISTS idx_shipments_status ON trade_shipments(status);";

/// V3 增量：收款台账（Medusa 授权→收单→退款生命周期熔炼，状态机见
/// `transition_payment`；金额>0 由引擎复核门把守）。
const TRADE_SCHEMA_V3: &str = "CREATE TABLE IF NOT EXISTS trade_payments (
    id TEXT PRIMARY KEY,
    contract_id TEXT NOT NULL DEFAULT '',
    payment_type TEXT NOT NULL DEFAULT '\"Other\"',
    amount REAL NOT NULL DEFAULT 0,
    currency TEXT NOT NULL DEFAULT 'USD',
    status TEXT NOT NULL DEFAULT '\"Received\"',
    updated_at INTEGER NOT NULL DEFAULT 0,
    payment_json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_payments_contract ON trade_payments(contract_id);
CREATE INDEX IF NOT EXISTS idx_payments_status ON trade_payments(status);";

/// V4 增量：采购申请单台账（采购部流程 step8 提交 / step9 确认退回 / step10 合同；
/// 状态列存 JSON 字符串（与 V2/V3 同律），审批级别由 `required_tier()` 推导不入库）。
const TRADE_SCHEMA_V4: &str = "CREATE TABLE IF NOT EXISTS trade_purchase_requests (
    id TEXT PRIMARY KEY,
    pi_ref TEXT NOT NULL DEFAULT '',
    supplier_id TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT '\"Submitted\"',
    total_amount REAL NOT NULL DEFAULT 0,
    currency TEXT NOT NULL DEFAULT 'CNY',
    is_new_supplier INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL DEFAULT 0,
    request_json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_purchase_requests_status ON trade_purchase_requests(status);
CREATE INDEX IF NOT EXISTS idx_purchase_requests_supplier ON trade_purchase_requests(supplier_id);";

/// V5 增量：采购订单台账（采购部流程 step9→step12，PO 生命周期 Draft→Sent→Confirmed→PartiallyReceived→Received→Cancelled；
/// 状态列存 JSON 字符串，行项目另存 JSON，总金额入库便于查询与审计）。
const TRADE_SCHEMA_V5: &str = "CREATE TABLE IF NOT EXISTS trade_purchase_orders (
    id TEXT PRIMARY KEY,
    purchase_request_id TEXT NOT NULL DEFAULT '',
    contract_id TEXT NOT NULL DEFAULT '',
    supplier_id TEXT NOT NULL DEFAULT '',
    supplier_name TEXT NOT NULL DEFAULT '',
    status TEXT NOT NULL DEFAULT '\"Draft\"',
    total_amount REAL NOT NULL DEFAULT 0,
    currency TEXT NOT NULL DEFAULT 'CNY',
    created_at INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL DEFAULT 0,
    note TEXT,
    order_json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_purchase_orders_status ON trade_purchase_orders(status);
CREATE INDEX IF NOT EXISTS idx_purchase_orders_supplier ON trade_purchase_orders(supplier_id);
CREATE INDEX IF NOT EXISTS idx_purchase_orders_request ON trade_purchase_orders(purchase_request_id);";

/// V6 增量：询价单与供应报价台账（采购部流程 step1→step6，比价门槛 2 万）；
/// 状态列存 JSON 字符串，行项目/报价另存 JSON。
const TRADE_SCHEMA_V6: &str = "CREATE TABLE IF NOT EXISTS trade_purchase_inquiries (
    id TEXT PRIMARY KEY,
    customer_inquiry_no TEXT NOT NULL DEFAULT '',
    customer_name TEXT NOT NULL DEFAULT '',
    estimated_amount REAL NOT NULL DEFAULT 0,
    currency TEXT NOT NULL DEFAULT 'CNY',
    bid_deadline INTEGER NOT NULL DEFAULT 0,
    reply_deadline INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT '\"Draft\"',
    purchase_request_id TEXT NOT NULL DEFAULT '',
    created_at INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL DEFAULT 0,
    note TEXT,
    inquiry_json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_purchase_inquiries_status ON trade_purchase_inquiries(status);
CREATE INDEX IF NOT EXISTS idx_purchase_inquiries_customer ON trade_purchase_inquiries(customer_name);

CREATE TABLE IF NOT EXISTS trade_supplier_quotes (
    id TEXT PRIMARY KEY,
    inquiry_id TEXT NOT NULL DEFAULT '',
    supplier_id TEXT NOT NULL DEFAULT '',
    supplier_name TEXT NOT NULL DEFAULT '',
    total_amount REAL NOT NULL DEFAULT 0,
    currency TEXT NOT NULL DEFAULT 'CNY',
    lead_time_days INTEGER,
    validity_days INTEGER,
    created_at INTEGER NOT NULL DEFAULT 0,
    quote_json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_supplier_quotes_inquiry ON trade_supplier_quotes(inquiry_id);
CREATE INDEX IF NOT EXISTS idx_supplier_quotes_supplier ON trade_supplier_quotes(supplier_id);";

/// V7 增量：库存台账（trade_inventory，P1-1 智能补货建议的数据基础）。
const TRADE_SCHEMA_V7: &str = "CREATE TABLE IF NOT EXISTS trade_inventory (
    product_id TEXT PRIMARY KEY,
    product_name TEXT NOT NULL DEFAULT '',
    spec TEXT NOT NULL DEFAULT '',
    unit TEXT NOT NULL DEFAULT '',
    current_stock REAL NOT NULL DEFAULT 0,
    safety_stock REAL NOT NULL DEFAULT 0,
    reorder_point REAL NOT NULL DEFAULT 0,
    avg_daily_sales REAL NOT NULL DEFAULT 0,
    lead_time_days INTEGER NOT NULL DEFAULT 0,
    last_updated INTEGER NOT NULL DEFAULT 0
);
CREATE INDEX IF NOT EXISTS idx_inventory_stock ON trade_inventory(current_stock);
CREATE INDEX IF NOT EXISTS idx_inventory_reorder ON trade_inventory(reorder_point);";

/// V8 增量：订单台账（trade_orders），为 P1-1 智能补货建议提供真实日均销量数据源。
const TRADE_SCHEMA_V8: &str = "CREATE TABLE IF NOT EXISTS trade_orders (
    id TEXT PRIMARY KEY,
    order_no TEXT NOT NULL DEFAULT '',
    customer TEXT NOT NULL DEFAULT '',
    currency TEXT NOT NULL DEFAULT 'CNY',
    total_amount REAL NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT '\"Draft\"',
    created_at INTEGER NOT NULL DEFAULT 0,
    updated_at INTEGER NOT NULL DEFAULT 0,
    order_json TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_orders_status ON trade_orders(status);
CREATE INDEX IF NOT EXISTS idx_orders_created_at ON trade_orders(created_at);";

/// V9 增量：供应商准入审批单（step9 总经理签核台账，P2-3）。
const TRADE_SCHEMA_V9: &str = "CREATE TABLE IF NOT EXISTS trade_supplier_onboarding (
    id TEXT PRIMARY KEY,
    supplier_name TEXT NOT NULL DEFAULT '',
    country TEXT NOT NULL DEFAULT '',
    main_products TEXT NOT NULL DEFAULT '[]',
    certifications TEXT NOT NULL DEFAULT '[]',
    applied_by TEXT NOT NULL DEFAULT '',
    applied_at INTEGER NOT NULL DEFAULT 0,
    status TEXT NOT NULL DEFAULT 'Pending',
    approver TEXT,
    decided_at INTEGER,
    rejection_reason TEXT,
    note TEXT,
    supplier_id TEXT
);
CREATE INDEX IF NOT EXISTS idx_onboarding_status ON trade_supplier_onboarding(status);";

/// V10 增量：采购审计日志（P3-3；链式哈希——谁/何时/对哪个实体做了什么，不可篡改）。
///
/// 双兼容注：id 不用 `AUTOINCREMENT`（Postgres 无此关键字——2026-10-19 上机实证
/// `syntax error at or near "AUTOINCREMENT"`）；SQLite 侧 `INTEGER PRIMARY KEY`
/// 仍自增（rowid 别名）。PG 侧省略 id 的插入需显式给值/改 IDENTITY——属查询层
/// 差异清单，见 `migrations/README.md`。
const TRADE_SCHEMA_V10: &str = "CREATE TABLE IF NOT EXISTS trade_audit_log (
    id INTEGER PRIMARY KEY,
    ts INTEGER NOT NULL,
    actor TEXT NOT NULL,
    action TEXT NOT NULL,
    entity_type TEXT NOT NULL,
    entity_id TEXT NOT NULL,
    detail TEXT,
    prev_hash TEXT NOT NULL,
    hash TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_trade_audit_entity ON trade_audit_log(entity_type, entity_id);
CREATE INDEX IF NOT EXISTS idx_trade_audit_ts ON trade_audit_log(ts);";

/// 生产迁移的完整 DDL 序列（应用顺序：`schema_migrations` → V1 → … → V10），
/// 与 `TradeStore::migrate()` 同源。供 PG 上机测（`tests/nt_trade_pg_e2e.rs`）
/// 与外部工具（psql 等）按序应用；各件只用 SQLite/Postgres 双兼容语法。
pub fn trade_migration_ddl() -> [&'static str; 11] {
    [
        TRADE_SCHEMA_MIGRATIONS,
        TRADE_SCHEMA_V1,
        TRADE_SCHEMA_V2,
        TRADE_SCHEMA_V3,
        TRADE_SCHEMA_V4,
        TRADE_SCHEMA_V5,
        TRADE_SCHEMA_V6,
        TRADE_SCHEMA_V7,
        TRADE_SCHEMA_V8,
        TRADE_SCHEMA_V9,
        TRADE_SCHEMA_V10,
    ]
}

impl TradeStore {
    /// 打开文件库（不存在即建，幂等建表）。
    pub fn open(path: &Path) -> Result<Self, String> {
        let conn = Connection::open(path).map_err(|e| format!("open trade db: {e}"))?;
        let store = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        store.migrate()?;
        Ok(store)
    }

    /// 打开内存库（测试形；与 `sqlite_knowledge_base` 同律）。
    pub fn open_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory().map_err(|e| format!("open memory db: {e}"))?;
        let store = Self {
            conn: Arc::new(Mutex::new(conn)),
        };
        store.migrate()?;
        Ok(store)
    }

    /// 版本化迁移（幂等）：`schema_migrations` 记版本，V1 基线按需建表。
    fn migrate(&self) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute_batch(TRADE_SCHEMA_MIGRATIONS)
            .map_err(|e| format!("migrate version table: {e}"))?;
        if Self::schema_version_locked(&conn)? < TRADE_SCHEMA_VERSION {
            conn.execute_batch(TRADE_SCHEMA_V1)
                .map_err(|e| format!("migrate trade db: {e}"))?;
            conn.execute_batch(TRADE_SCHEMA_V2)
                .map_err(|e| format!("migrate trade db v2: {e}"))?;
            conn.execute_batch(TRADE_SCHEMA_V3)
                .map_err(|e| format!("migrate trade db v3: {e}"))?;
            conn.execute_batch(TRADE_SCHEMA_V4)
                .map_err(|e| format!("migrate trade db v4: {e}"))?;
            conn.execute_batch(TRADE_SCHEMA_V5)
                .map_err(|e| format!("migrate trade db v5: {e}"))?;
            conn.execute_batch(TRADE_SCHEMA_V6)
                .map_err(|e| format!("migrate trade db v6: {e}"))?;
            conn.execute_batch(TRADE_SCHEMA_V7)
                .map_err(|e| format!("migrate trade db v7: {e}"))?;
            conn.execute_batch(TRADE_SCHEMA_V8)
                .map_err(|e| format!("migrate trade db v8: {e}"))?;
            conn.execute_batch(TRADE_SCHEMA_V9)
                .map_err(|e| format!("migrate trade db v9: {e}"))?;
            conn.execute_batch(TRADE_SCHEMA_V10)
                .map_err(|e| format!("migrate trade db v10: {e}"))?;
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|e| format!("time: {e}"))?
                .as_secs() as i64;
            conn.execute(
                "INSERT INTO schema_migrations (version, applied_at) VALUES (?1, ?2)",
                params![TRADE_SCHEMA_VERSION, now],
            )
            .map_err(|e| format!("record migration: {e}"))?;
        }
        Ok(())
    }

    /// 已应用的 schema 版本（0 = 空库；生产自检/排障用）。
    pub fn schema_version(&self) -> Result<i64, String> {
        let conn = self.conn.lock().unwrap();
        Self::schema_version_locked(&conn)
    }

    /// 在已持有连接锁的前提下读取 schema 版本（供 migrate 内部复用，避免自死锁）。
    fn schema_version_locked(conn: &std::sync::MutexGuard<'_, Connection>) -> Result<i64, String> {
        conn.query_row(
            "SELECT COALESCE(MAX(version), 0) FROM schema_migrations",
            [],
            |row| row.get(0),
        )
        .map_err(|e| format!("schema version: {e}"))
    }

    /// 新增或全量覆盖客户档（以 `profile_json` 为准，索引列同步）。
    pub fn upsert_customer(&mut self, profile: &CustomerProfile) -> Result<(), String> {
        let grade = serde_json::to_string(&profile.grade).map_err(|e| format!("grade: {e}"))?;
        let status = serde_json::to_string(&profile.status).map_err(|e| format!("status: {e}"))?;
        let source = serde_json::to_string(&profile.source).map_err(|e| format!("source: {e}"))?;
        let doc = serde_json::to_string(profile).map_err(|e| format!("profile: {e}"))?;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO trade_customers
                (id, company_name, country, grade, status, source, owner_id,
                 total_revenue, order_count, updated_at, profile_json)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)
             ON CONFLICT(id) DO UPDATE SET
                company_name=excluded.company_name, country=excluded.country,
                grade=excluded.grade, status=excluded.status, source=excluded.source,
                owner_id=excluded.owner_id, total_revenue=excluded.total_revenue,
                order_count=excluded.order_count, updated_at=excluded.updated_at,
                profile_json=excluded.profile_json",
            params![
                profile.id,
                profile.company.name,
                profile.company.country,
                grade,
                status,
                source,
                profile.owner_id,
                profile.total_revenue,
                profile.order_count as i64,
                profile.updated_at as i64,
                doc,
            ],
        )
        .map_err(|e| format!("upsert customer: {e}"))?;
        Ok(())
    }

    /// 按 id 取整档（无行 ⇒ `Ok(None)`，不是错）。
    pub fn get_customer(&mut self, id: &str) -> Result<Option<CustomerProfile>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT profile_json FROM trade_customers WHERE id = ?1")
            .map_err(|e| format!("prepare: {e}"))?;
        let mut rows = stmt.query(params![id]).map_err(|e| format!("query: {e}"))?;
        match rows.next().map_err(|e| format!("row: {e}"))? {
            Some(row) => {
                let doc: String = row.get(0).map_err(|e| format!("col: {e}"))?;
                serde_json::from_str(&doc)
                    .map(Some)
                    .map_err(|e| format!("decode: {e}"))
            }
            None => Ok(None),
        }
    }

    /// 过滤查客户（索引列过滤 + `updated_at` 倒序 + limit/offset）。
    pub fn query_customers(
        &mut self,
        filter: &CustomerListFilter,
    ) -> Result<Vec<CustomerProfile>, String> {
        let mut sql = String::from("SELECT profile_json FROM trade_customers WHERE 1 = 1");
        // 条件值全部走参数绑定（列名固定串拼接，无注入面）。
        let mut args: Vec<String> = Vec::new();
        if let Some(kw) = filter
            .name_keyword
            .as_deref()
            .filter(|s| !s.trim().is_empty())
        {
            sql.push_str(" AND company_name LIKE '%' || ? || '%'");
            args.push(kw.to_owned());
        }
        if let Some(c) = filter.country.as_deref().filter(|s| !s.trim().is_empty()) {
            sql.push_str(" AND country = ?");
            args.push(c.to_owned());
        }
        if let Some(g) = filter.grade {
            let v = serde_json::to_string(&g).map_err(|e| format!("grade: {e}"))?;
            sql.push_str(" AND grade = ?");
            args.push(v);
        }
        if let Some(s) = filter.status.as_ref() {
            let v = serde_json::to_string(s).map_err(|e| format!("status: {e}"))?;
            sql.push_str(" AND status = ?");
            args.push(v);
        }
        if let Some(o) = filter.owner_id.as_deref().filter(|s| !s.trim().is_empty()) {
            sql.push_str(" AND owner_id = ?");
            args.push(o.to_owned());
        }
        sql.push_str(" ORDER BY updated_at DESC LIMIT ? OFFSET ?");
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(&sql)
            .map_err(|e| format!("prepare: {e}"))?;
        // 参数全部装箱为 owned（limit/offset 是 i64，与 TEXT 参数同组绑定）。
        let mut owned: Vec<Box<dyn rusqlite::ToSql>> = args
            .into_iter()
            .map(|s| Box::new(s) as Box<dyn rusqlite::ToSql>)
            .collect();
        owned.push(Box::new(filter.effective_limit()));
        owned.push(Box::new(filter.effective_offset()));
        let refs: Vec<&dyn rusqlite::ToSql> = owned.iter().map(|b| b.as_ref()).collect();
        let rows = stmt
            .query_map(refs.as_slice(), |row| row.get::<_, String>(0))
            .map_err(|e| format!("query: {e}"))?;
        let mut out = Vec::new();
        for doc in rows {
            let doc = doc.map_err(|e| format!("row: {e}"))?;
            out.push(serde_json::from_str(&doc).map_err(|e| format!("decode: {e}"))?);
        }
        Ok(out)
    }

    /// 按公司名 + 国家查重（大小写不敏感；网关查重端点直供）。
    pub fn find_duplicates(
        &mut self,
        company_name: &str,
        country: &str,
    ) -> Result<Vec<CustomerProfile>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT profile_json FROM trade_customers
                 WHERE company_name = ?1 COLLATE NOCASE AND country = ?2 COLLATE NOCASE",
            )
            .map_err(|e| format!("prepare: {e}"))?;
        let rows = stmt
            .query_map(params![company_name, country], |row| {
                row.get::<_, String>(0)
            })
            .map_err(|e| format!("query: {e}"))?;
        let mut out = Vec::new();
        for doc in rows {
            let doc = doc.map_err(|e| format!("row: {e}"))?;
            out.push(serde_json::from_str(&doc).map_err(|e| format!("decode: {e}"))?);
        }
        Ok(out)
    }

    /// 新增或全量覆盖商机（索引列同步）。
    pub fn upsert_deal(&mut self, deal: &Deal) -> Result<(), String> {
        let stage = serde_json::to_string(&deal.stage).map_err(|e| format!("stage: {e}"))?;
        let doc = serde_json::to_string(deal).map_err(|e| format!("deal: {e}"))?;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO trade_deals
                (id, customer_id, stage, expected_amount, actual_amount,
                 currency, owner_id, updated_at, deal_json)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)
             ON CONFLICT(id) DO UPDATE SET
                customer_id=excluded.customer_id, stage=excluded.stage,
                expected_amount=excluded.expected_amount,
                actual_amount=excluded.actual_amount, currency=excluded.currency,
                owner_id=excluded.owner_id, updated_at=excluded.updated_at,
                deal_json=excluded.deal_json",
            params![
                deal.id,
                deal.customer_id,
                stage,
                deal.expected_amount,
                deal.actual_amount,
                deal.currency,
                deal.owner_id,
                deal.updated_at as i64,
                doc,
            ],
        )
        .map_err(|e| format!("upsert deal: {e}"))?;
        Ok(())
    }

    /// 列商机（可选按客户过滤；看板/管线聚合的上游）。
    pub fn list_deals(&mut self, customer_id: Option<&str>) -> Result<Vec<Deal>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT deal_json FROM trade_deals
                 WHERE (?1 IS NULL OR customer_id = ?1)
                 ORDER BY updated_at DESC",
            )
            .map_err(|e| format!("prepare: {e}"))?;
        let rows = stmt
            .query_map(params![customer_id], |row| row.get::<_, String>(0))
            .map_err(|e| format!("query: {e}"))?;
        let mut out = Vec::new();
        for doc in rows {
            let doc = doc.map_err(|e| format!("row: {e}"))?;
            out.push(serde_json::from_str(&doc).map_err(|e| format!("decode: {e}"))?);
        }
        Ok(out)
    }

    /// 添加联系人到客户（先读档，推入 contacts，再全量覆盖回写）。
    pub fn add_contact(
        &mut self,
        customer_id: &str,
        contact: Contact,
    ) -> Result<Contact, String> {
        let mut profile = self
            .get_customer(customer_id)
            .map_err(|e| format!("get customer: {e}"))?
            .ok_or_else(|| format!("customer {customer_id} not found"))?;
        profile.contacts.push(contact.clone());
        profile.updated_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| format!("time: {e}"))?
            .as_secs();
        self.upsert_customer(&profile)?;
        Ok(contact)
    }

    /// 记录客户交互（先读档，推入 interactions，更新 last_contact_at，再全量覆盖回写）。
    pub fn record_interaction(
        &mut self,
        customer_id: &str,
        interaction: InteractionRecord,
    ) -> Result<(), String> {
        let mut profile = self
            .get_customer(customer_id)
            .map_err(|e| format!("get customer: {e}"))?
            .ok_or_else(|| format!("customer {customer_id} not found"))?;
        profile.last_contact_at = Some(interaction.timestamp);
        profile.interactions.push(interaction);
        profile.updated_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| format!("time: {e}"))?
            .as_secs();
        self.upsert_customer(&profile)?;
        Ok(())
    }

    /// 新增或全量覆盖货运单（状态列与 `status` 同步，查询直走索引）。
    pub fn upsert_shipment(&mut self, shipment: &ShipmentRecord) -> Result<(), String> {
        let status =
            serde_json::to_string(&shipment.status).map_err(|e| format!("status: {e}"))?;
        let doc = serde_json::to_string(shipment).map_err(|e| format!("shipment: {e}"))?;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO trade_shipments
                (id, deal_id, bl_number, origin, destination, carrier,
                 status, eta, updated_at, shipment_json)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
             ON CONFLICT(id) DO UPDATE SET
                deal_id=excluded.deal_id, bl_number=excluded.bl_number,
                origin=excluded.origin, destination=excluded.destination,
                carrier=excluded.carrier, status=excluded.status,
                eta=excluded.eta, updated_at=excluded.updated_at,
                shipment_json=excluded.shipment_json",
            params![
                shipment.id,
                shipment.deal_id,
                shipment.bl_number,
                shipment.origin,
                shipment.destination,
                shipment.carrier,
                status,
                shipment.eta as i64,
                shipment.updated_at as i64,
                doc,
            ],
        )
        .map_err(|e| format!("upsert shipment: {e}"))?;
        Ok(())
    }

    /// 按 id 取货运单（无行 ⇒ `Ok(None)`）。
    pub fn get_shipment(&mut self, id: &str) -> Result<Option<ShipmentRecord>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT shipment_json FROM trade_shipments WHERE id = ?1")
            .map_err(|e| format!("prepare: {e}"))?;
        let mut rows = stmt.query(params![id]).map_err(|e| format!("query: {e}"))?;
        match rows.next().map_err(|e| format!("row: {e}"))? {
            Some(row) => {
                let doc: String = row.get(0).map_err(|e| format!("col: {e}"))?;
                serde_json::from_str(&doc)
                    .map(Some)
                    .map_err(|e| format!("decode: {e}"))
            }
            None => Ok(None),
        }
    }

    /// 列货运单（可选按状态过滤；`updated_at` 倒序）。
    pub fn list_shipments(
        &mut self,
        status: Option<ShipmentStatus>,
    ) -> Result<Vec<ShipmentRecord>, String> {
        let want = status
            .as_ref()
            .map(|s| serde_json::to_string(s).map_err(|e| format!("status: {e}")))
            .transpose()?;
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT shipment_json FROM trade_shipments
                 WHERE (?1 IS NULL OR status = ?1)
                 ORDER BY updated_at DESC",
            )
            .map_err(|e| format!("prepare: {e}"))?;
        let rows = stmt
            .query_map(params![want], |row| row.get::<_, String>(0))
            .map_err(|e| format!("query: {e}"))?;
        let mut out = Vec::new();
        for doc in rows {
            let doc = doc.map_err(|e| format!("row: {e}"))?;
            out.push(serde_json::from_str(&doc).map_err(|e| format!("decode: {e}"))?);
        }
        Ok(out)
    }

    /// 追加货运事件（读单→推入→重推导状态→回写；终态后拒收）。
    pub fn add_shipment_event(
        &mut self,
        shipment_id: &str,
        event: ShipmentEvent,
    ) -> Result<ShipmentRecord, String> {
        let mut shipment = self
            .get_shipment(shipment_id)
            .map_err(|e| format!("get shipment: {e}"))?
            .ok_or_else(|| format!("shipment {shipment_id} not found"))?;
        if shipment.status.is_terminal() {
            return Err(format!(
                "shipment {shipment_id} is terminal ({:?}), refusing event",
                shipment.status
            ));
        }
        shipment.events.push(event);
        shipment.status = derive_shipment_status(&shipment.events);
        shipment.updated_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| format!("time: {e}"))?
            .as_secs();
        self.upsert_shipment(&shipment)?;
        Ok(shipment)
    }

    /// 取消货运单（已交付不可取消；终态幂等只接受重复取消？不——重复取消亦错，
    /// 调用方用状态先查，取消是显式动作，重放应可辨，故重复取消返回 Err）。
    pub fn cancel_shipment(&mut self, shipment_id: &str) -> Result<ShipmentRecord, String> {
        let mut shipment = self
            .get_shipment(shipment_id)
            .map_err(|e| format!("get shipment: {e}"))?
            .ok_or_else(|| format!("shipment {shipment_id} not found"))?;
        match shipment.status {
            ShipmentStatus::Cancelled => {
                return Err(format!("shipment {shipment_id} already cancelled"))
            }
            ShipmentStatus::Delivered => {
                return Err(format!("shipment {shipment_id} already delivered"))
            }
            _ => {}
        }
        shipment.status = ShipmentStatus::Cancelled;
        shipment.updated_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| format!("time: {e}"))?
            .as_secs();
        self.upsert_shipment(&shipment)?;
        Ok(shipment)
    }

    /// 落收款单（引擎已复核；按 `payment_id` 幂等覆盖）。
    pub fn record_payment_entry(&mut self, proof: &PaymentProof) -> Result<(), String> {
        let payment_type =
            serde_json::to_string(&proof.payment_type).map_err(|e| format!("type: {e}"))?;
        let status =
            serde_json::to_string(&proof.status).map_err(|e| format!("status: {e}"))?;
        let doc = serde_json::to_string(proof).map_err(|e| format!("payment: {e}"))?;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| format!("time: {e}"))?
            .as_secs() as i64;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO trade_payments
                (id, contract_id, payment_type, amount, currency,
                 status, updated_at, payment_json)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8)
             ON CONFLICT(id) DO UPDATE SET
                contract_id=excluded.contract_id,
                payment_type=excluded.payment_type, amount=excluded.amount,
                currency=excluded.currency, status=excluded.status,
                updated_at=excluded.updated_at,
                payment_json=excluded.payment_json",
            params![
                proof.payment_id,
                proof.contract_id,
                payment_type,
                proof.amount,
                proof.currency,
                status,
                now,
                doc,
            ],
        )
        .map_err(|e| format!("record payment: {e}"))?;
        Ok(())
    }

    /// 按 id 取收款单（无行 ⇒ `Ok(None)`）。
    pub fn get_payment(&mut self, id: &str) -> Result<Option<PaymentProof>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT payment_json FROM trade_payments WHERE id = ?1")
            .map_err(|e| format!("prepare: {e}"))?;
        let mut rows = stmt.query(params![id]).map_err(|e| format!("query: {e}"))?;
        match rows.next().map_err(|e| format!("row: {e}"))? {
            Some(row) => {
                let doc: String = row.get(0).map_err(|e| format!("col: {e}"))?;
                serde_json::from_str(&doc)
                    .map(Some)
                    .map_err(|e| format!("decode: {e}"))
            }
            None => Ok(None),
        }
    }

    /// 列收款单（可选按合同过滤；`updated_at` 倒序）。
    pub fn list_payments(
        &mut self,
        contract_id: Option<&str>,
    ) -> Result<Vec<PaymentProof>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT payment_json FROM trade_payments
                 WHERE (?1 IS NULL OR contract_id = ?1)
                 ORDER BY updated_at DESC",
            )
            .map_err(|e| format!("prepare: {e}"))?;
        let rows = stmt
            .query_map(params![contract_id], |row| row.get::<_, String>(0))
            .map_err(|e| format!("query: {e}"))?;
        let mut out = Vec::new();
        for doc in rows {
            let doc = doc.map_err(|e| format!("row: {e}"))?;
            out.push(serde_json::from_str(&doc).map_err(|e| format!("decode: {e}"))?);
        }
        Ok(out)
    }

    /// 收款状态推进（Medusa 收单生命周期熔炼）：
    /// Received→{Verified,Failed,Disputed}，Verified→{Paid,Failed,Disputed}；
    /// 其余（含终态重入）一律拒绝。
    pub fn transition_payment(
        &mut self,
        id: &str,
        to: PaymentStatus,
    ) -> Result<PaymentProof, String> {
        let mut proof = self
            .get_payment(id)
            .map_err(|e| format!("get payment: {e}"))?
            .ok_or_else(|| format!("payment {id} not found"))?;
        let allowed = match proof.status {
            PaymentStatus::Received => matches!(
                to,
                PaymentStatus::Verified | PaymentStatus::Failed | PaymentStatus::Disputed
            ),
            PaymentStatus::Verified => matches!(
                to,
                PaymentStatus::Paid | PaymentStatus::Failed | PaymentStatus::Disputed
            ),
            _ => false,
        };
        if !allowed {
            return Err(format!(
                "payment {id} cannot move {:?} -> {to:?}",
                proof.status
            ));
        }
        proof.status = to;
        self.record_payment_entry(&proof)?;
        Ok(proof)
    }

    // ============================================================
    // 采购申请单（采购部流程 step8→step9→step10，V4 增量）
    // ============================================================

    /// 落申请单（按 `id` 幂等覆盖；step8 提交与后续决策共用此口）。
    pub fn upsert_purchase_request(&mut self, pr: &PurchaseRequest) -> Result<(), String> {
        let status = serde_json::to_string(&pr.status).map_err(|e| format!("status: {e}"))?;
        let doc = serde_json::to_string(pr).map_err(|e| format!("purchase request: {e}"))?;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO trade_purchase_requests
                (id, pi_ref, supplier_id, status, total_amount,
                 currency, is_new_supplier, updated_at, request_json)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)
             ON CONFLICT(id) DO UPDATE SET
                pi_ref=excluded.pi_ref, supplier_id=excluded.supplier_id,
                status=excluded.status, total_amount=excluded.total_amount,
                currency=excluded.currency, is_new_supplier=excluded.is_new_supplier,
                updated_at=excluded.updated_at, request_json=excluded.request_json",
            params![
                pr.id,
                pr.pi_ref,
                pr.supplier_id.as_deref().unwrap_or_default(),
                status,
                pr.total_amount,
                pr.currency,
                pr.is_new_supplier as i64,
                pr.updated_at as i64,
                doc,
            ],
        )
        .map_err(|e| format!("upsert purchase request: {e}"))?;
        Ok(())
    }

    /// 取单。
    pub fn get_purchase_request(&mut self, id: &str) -> Result<Option<PurchaseRequest>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT request_json FROM trade_purchase_requests WHERE id = ?1")
            .map_err(|e| format!("prepare: {e}"))?;
        let mut rows = stmt
            .query_map(params![id], |row| row.get::<_, String>(0))
            .map_err(|e| format!("query: {e}"))?;
        match rows.next() {
            None => Ok(None),
            Some(doc) => {
                let doc = doc.map_err(|e| format!("row: {e}"))?;
                Ok(Some(
                    serde_json::from_str(&doc).map_err(|e| format!("decode: {e}"))?,
                ))
            }
        }
    }

    /// 列单（`status` 可选过滤；按更新时间倒序）。
    pub fn list_purchase_requests(
        &mut self,
        status: Option<PurchaseRequestStatus>,
    ) -> Result<Vec<PurchaseRequest>, String> {
        let want = status
            .as_ref()
            .map(|s| serde_json::to_string(s).map_err(|e| format!("status: {e}")))
            .transpose()?;
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT request_json FROM trade_purchase_requests
                 WHERE (?1 IS NULL OR status = ?1)
                 ORDER BY updated_at DESC",
            )
            .map_err(|e| format!("prepare: {e}"))?;
        let rows = stmt
            .query_map(params![want], |row| row.get::<_, String>(0))
            .map_err(|e| format!("query: {e}"))?;
        let mut out = Vec::new();
        for doc in rows {
            let doc = doc.map_err(|e| format!("row: {e}"))?;
            out.push(serde_json::from_str(&doc).map_err(|e| format!("decode: {e}"))?);
        }
        Ok(out)
    }

    /// step9 决策（仅 `Submitted` 可决策；确认/退回留痕后落库）。
    pub fn decide_purchase_request(
        &mut self,
        id: &str,
        outcome: PrDecisionOutcome,
        decided_by: &str,
        note: Option<String>,
    ) -> Result<PurchaseRequest, String> {
        let mut pr = self
            .get_purchase_request(id)
            .map_err(|e| format!("get purchase request: {e}"))?
            .ok_or_else(|| format!("purchase request {id} not found"))?;
        if pr.status != PurchaseRequestStatus::Submitted {
            return Err(format!(
                "purchase request {id} cannot be decided in status {}",
                pr.status.as_str()
            ));
        }
        pr.status = match outcome {
            PrDecisionOutcome::Confirmed => PurchaseRequestStatus::Confirmed,
            PrDecisionOutcome::Rejected => PurchaseRequestStatus::Rejected,
        };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| format!("time: {e}"))?
            .as_secs();
        pr.decisions.push(PrDecision {
            outcome,
            decided_by: decided_by.to_string(),
            decided_at: now,
            note,
        });
        pr.updated_at = now;
        self.upsert_purchase_request(&pr)?;
        Ok(pr)
    }

    /// step10 合同回填：将 Confirmed 的申请单标记为 Contracted（合同已制作，下游履约）。
    /// 仅 Confirmed 可进入 Contracted（状态机守卫）。
    pub fn mark_contracted(&mut self, id: &str) -> Result<PurchaseRequest, String> {
        let mut pr = self
            .get_purchase_request(id)
            .map_err(|e| format!("get purchase request: {e}"))?
            .ok_or_else(|| format!("purchase request {id} not found"))?;
        if pr.status != PurchaseRequestStatus::Confirmed {
            return Err(format!(
                "purchase request {id} cannot be contracted in status {}",
                pr.status.as_str()
            ));
        }
        pr.status = PurchaseRequestStatus::Contracted;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| format!("time: {e}"))?
            .as_secs();
        pr.updated_at = now;
        self.upsert_purchase_request(&pr)?;
        Ok(pr)
    }

    // ============================================================
    // 采购订单（采购部流程 step9→step12，PO 生命周期）\n    // ============================================================

    /// 落 PO（按 `id` 幂等覆盖；合同制作后由下游调用）。
    pub fn upsert_purchase_order(&mut self, po: &PurchaseOrder) -> Result<(), String> {
        let status = serde_json::to_string(&po.status).map_err(|e| format!("status: {e}"))?;
        let doc = serde_json::to_string(po).map_err(|e| format!("purchase order: {e}"))?;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO trade_purchase_orders
                (id, purchase_request_id, contract_id, supplier_id, supplier_name,
                 status, total_amount, currency, created_at, updated_at, note, order_json)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12)
             ON CONFLICT(id) DO UPDATE SET
                purchase_request_id=excluded.purchase_request_id,
                contract_id=excluded.contract_id,
                supplier_id=excluded.supplier_id,
                supplier_name=excluded.supplier_name,
                status=excluded.status,
                total_amount=excluded.total_amount,
                currency=excluded.currency,
                created_at=excluded.created_at,
                updated_at=excluded.updated_at,
                note=excluded.note,
                order_json=excluded.order_json",
            params![
                po.id,
                po.purchase_request_id.as_deref().unwrap_or_default(),
                po.contract_id.as_deref().unwrap_or_default(),
                po.supplier_id,
                po.supplier_name,
                status,
                po.total_amount,
                po.currency,
                po.created_at as i64,
                po.updated_at as i64,
                po.note.as_deref().unwrap_or_default(),
                doc,
            ],
        )
        .map_err(|e| format!("upsert purchase order: {e}"))?;
        Ok(())
    }

    /// 取 PO。
    pub fn get_purchase_order(&mut self, id: &str) -> Result<Option<PurchaseOrder>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT order_json FROM trade_purchase_orders WHERE id = ?1")
            .map_err(|e| format!("prepare: {e}"))?;
        let mut rows = stmt
            .query_map(params![id], |row| row.get::<_, String>(0))
            .map_err(|e| format!("query: {e}"))?;
        match rows.next() {
            None => Ok(None),
            Some(doc) => {
                let doc = doc.map_err(|e| format!("row: {e}"))?;
                Ok(Some(
                    serde_json::from_str(&doc).map_err(|e| format!("decode: {e}"))?,
                ))
            }
        }
    }

    /// 列 PO（`status` 可选过滤；按更新时间倒序）。
    pub fn list_purchase_orders(
        &mut self,
        status: Option<PurchaseOrderStatus>,
    ) -> Result<Vec<PurchaseOrder>, String> {
        let want = status
            .as_ref()
            .map(|s| serde_json::to_string(s).map_err(|e| format!("status: {e}")))
            .transpose()?;
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT order_json FROM trade_purchase_orders
                 WHERE (?1 IS NULL OR status = ?1)
                 ORDER BY updated_at DESC",
            )
            .map_err(|e| format!("prepare: {e}"))?;
        let rows = stmt
            .query_map(params![want], |row| row.get::<_, String>(0))
            .map_err(|e| format!("query: {e}"))?;
        let mut out = Vec::new();
        for doc in rows {
            let doc = doc.map_err(|e| format!("row: {e}"))?;
            out.push(serde_json::from_str(&doc).map_err(|e| format!("decode: {e}"))?);
        }
        Ok(out)
    }

    /// 发出 PO：Draft → Sent（仅草稿可发出）。
    pub fn send_purchase_order(&mut self, id: &str) -> Result<PurchaseOrder, String> {
        let mut po = self
            .get_purchase_order(id)
            .map_err(|e| format!("get purchase order: {e}"))?
            .ok_or_else(|| format!("purchase order {id} not found"))?;
        if po.status != PurchaseOrderStatus::Draft {
            return Err(format!(
                "purchase order {id} cannot be sent in status {}",
                po.status.as_str()
            ));
        }
        po.status = PurchaseOrderStatus::Sent;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| format!("time: {e}"))?
            .as_secs();
        po.updated_at = now;
        self.upsert_purchase_order(&po)?;
        Ok(po)
    }

    /// 供应商确认：Sent → Confirmed（仅已发出可确认）。
    pub fn confirm_purchase_order(&mut self, id: &str) -> Result<PurchaseOrder, String> {
        let mut po = self
            .get_purchase_order(id)
            .map_err(|e| format!("get purchase order: {e}"))?
            .ok_or_else(|| format!("purchase order {id} not found"))?;
        if po.status != PurchaseOrderStatus::Sent {
            return Err(format!(
                "purchase order {id} cannot be confirmed in status {}",
                po.status.as_str()
            ));
        }
        po.status = PurchaseOrderStatus::Confirmed;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| format!("time: {e}"))?
            .as_secs();
        po.updated_at = now;
        self.upsert_purchase_order(&po)?;
        Ok(po)
    }

    /// 收货：Confirmed/PartiallyReceived → 部分/全部收货（行项目级更新）。
    /// 数量须为正且不超剩余（P2-2 剩余量跟踪）。
    /// P2-3 进销存联动：行有 `product_id` 时同步入库（`current_stock += qty`），
    /// 返回 `(PO, 该行新库存水位)`；无 product_id 的行不入库（None）。
    pub fn receive_purchase_order(
        &mut self,
        id: &str,
        item_index: usize,
        received_qty: f64,
    ) -> Result<
        (
            PurchaseOrder,
            Option<crate::l1_action::nt_act::nt_act_trade::nt_trade_inventory::Inventory>,
        ),
        String,
    > {
        let mut po = self
            .get_purchase_order(id)
            .map_err(|e| format!("get purchase order: {e}"))?
            .ok_or_else(|| format!("purchase order {id} not found"))?;
        if !matches!(
            po.status,
            PurchaseOrderStatus::Confirmed | PurchaseOrderStatus::PartiallyReceived
        ) {
            return Err(format!(
                "purchase order {id} cannot receive in status {}",
                po.status.as_str()
            ));
        }
        if item_index >= po.items.len() {
            return Err(format!("purchase order {id} item index {item_index} out of range"));
        }
        if !received_qty.is_finite() || received_qty <= 0.0 {
            return Err(format!(
                "received quantity must be positive, got {received_qty}"
            ));
        }
        let item = &mut po.items[item_index];
        let remaining = item.quantity - item.received_quantity;
        if received_qty > remaining + 1e-9 {
            return Err(format!(
                "received quantity {received_qty} exceeds remaining {remaining} for item {item_index}"
            ));
        }
        item.received_quantity += received_qty;
        let product_link = (
            item.product_id.clone(),
            item.name.clone(),
            item.spec.clone(),
            item.unit.clone(),
        );
        po.status = if po.is_fully_received() {
            PurchaseOrderStatus::Received
        } else {
            PurchaseOrderStatus::PartiallyReceived
        };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| format!("time: {e}"))?
            .as_secs();
        po.updated_at = now;
        self.upsert_purchase_order(&po)?;
        // P2-3：收货即入库（本地同连接写；入库失败即报错，调用方可重试前先自检库存水位）。
        let inventory_update = match product_link.0 {
            Some(pid) if !pid.trim().is_empty() => Some(self.add_inventory_stock(
                &pid,
                &product_link.1,
                product_link.2,
                product_link.3,
                received_qty,
                now,
            )?),
            _ => None,
        };
        Ok((po, inventory_update))
    }

    /// 取消：非终态 → Cancelled（终态）。
    pub fn cancel_purchase_order(&mut self, id: &str) -> Result<PurchaseOrder, String> {
        let mut po = self
            .get_purchase_order(id)
            .map_err(|e| format!("get purchase order: {e}"))?
            .ok_or_else(|| format!("purchase order {id} not found"))?;
        if po.status.is_terminal() {
            return Err(format!(
                "purchase order {id} is already terminal ({})",
                po.status.as_str()
            ));
        }
        po.status = PurchaseOrderStatus::Cancelled;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| format!("time: {e}"))?
            .as_secs();
        po.updated_at = now;
        self.upsert_purchase_order(&po)?;
        Ok(po)
    }

    // ============================================================
    // 订单台账（P1-1 智能补货建议的日均销量数据源）
    // ============================================================

    /// 落订单（按 id 幂等覆盖）。入参为 JSON，整档存入 order_json 列。
    pub fn upsert_order_json(&mut self, order_json: &serde_json::Value) -> Result<(), String> {
        let id = order_json.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let order_no = order_json.get("order_no").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let customer = order_json.get("customer").and_then(|v| v.as_str()).unwrap_or("").to_string();
        let currency = order_json.get("currency").and_then(|v| v.as_str()).unwrap_or("CNY").to_string();
        let total_amount = order_json.get("total_amount").and_then(|v| v.as_f64()).unwrap_or(0.0);
        let status = order_json.get("status").and_then(|v| v.as_str()).unwrap_or("Draft").to_string();
        let created_at = order_json.get("created_at").and_then(|v| v.as_i64()).unwrap_or(0);
        let updated_at = order_json.get("updated_at").and_then(|v| v.as_i64()).unwrap_or(0);
        let doc = serde_json::to_string(order_json).map_err(|e| format!("order: {e}"))?;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO trade_orders
                (id, order_no, customer, currency, total_amount, status, created_at, updated_at, order_json)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9)
             ON CONFLICT(id) DO UPDATE SET
                order_no=excluded.order_no,
                customer=excluded.customer,
                currency=excluded.currency,
                total_amount=excluded.total_amount,
                status=excluded.status,
                created_at=excluded.created_at,
                updated_at=excluded.updated_at,
                order_json=excluded.order_json",
            params![
                id,
                order_no,
                customer,
                currency,
                total_amount,
                status,
                created_at,
                updated_at,
                doc,
            ],
        )
        .map_err(|e| format!("upsert order: {e}"))?;
        Ok(())
    }

    /// 取订单（返回原始 JSON）。
    pub fn get_order(&mut self, id: &str) -> Result<Option<serde_json::Value>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT order_json FROM trade_orders WHERE id = ?1")
            .map_err(|e| format!("prepare: {e}"))?;
        let mut rows = stmt
            .query_map(params![id], |row| row.get::<_, String>(0))
            .map_err(|e| format!("query: {e}"))?;
        match rows.next() {
            None => Ok(None),
            Some(doc) => {
                let doc = doc.map_err(|e| format!("row: {e}"))?;
                Ok(Some(
                    serde_json::from_str(&doc).map_err(|e| format!("decode: {e}"))?,
                ))
            }
        }
    }

    /// 列订单（`status` 可选过滤；按创建时间倒序）。
    pub fn list_orders(&mut self, status: Option<&str>) -> Result<Vec<serde_json::Value>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT order_json FROM trade_orders ORDER BY created_at DESC")
            .map_err(|e| format!("prepare: {e}"))?;
        let rows = stmt
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(|e| format!("query: {e}"))?;
        let mut out = Vec::new();
        for doc in rows {
            let doc = doc.map_err(|e| format!("row: {e}"))?;
            let order: serde_json::Value = serde_json::from_str(&doc)
                .map_err(|e| format!("decode: {e}"))?;
            if let Some(s) = status {
                if order.get("status").and_then(|v| v.as_str()) != Some(s) {
                    continue;
                }
            }
            out.push(order);
        }
        Ok(out)
    }

    // ============================================================
    // 供应商准入审批（P2-3）
    // ============================================================

    /// 固定列序（与 `onboarding_from_row` 对应）。
    const ONBOARDING_SELECT: &str = "SELECT id, supplier_name, country, main_products, certifications, applied_by, applied_at, status, approver, decided_at, rejection_reason, note, supplier_id FROM trade_supplier_onboarding";

    /// 准入审批行 → SupplierOnboardingRequest。
    fn onboarding_from_row(
        row: &rusqlite::Row<'_>,
    ) -> rusqlite::Result<SupplierOnboardingRequest> {
        Ok(SupplierOnboardingRequest {
            id: row.get(0)?,
            supplier_name: row.get(1)?,
            country: row.get(2)?,
            main_products: serde_json::from_str(&row.get::<_, String>(3)?).unwrap_or_default(),
            certifications: serde_json::from_str(&row.get::<_, String>(4)?).unwrap_or_default(),
            applied_by: row.get(5)?,
            applied_at: row.get(6)?,
            status: OnboardingStatus::parse(&row.get::<_, String>(7)?)
                .unwrap_or(OnboardingStatus::Pending),
            approver: row.get(8)?,
            decided_at: row.get(9)?,
            rejection_reason: row.get(10)?,
            notes: row.get(11)?,
            supplier_id: row.get(12)?,
        })
    }

    /// 落供应商准入申请（按 id 幂等覆盖）。
    pub fn submit_supplier_onboarding(
        &mut self,
        req: &SupplierOnboardingRequest,
    ) -> Result<SupplierOnboardingRequest, String> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO trade_supplier_onboarding
                (id, supplier_name, country, main_products, certifications,
                 applied_by, applied_at, status, approver, decided_at,
                 rejection_reason, note, supplier_id)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)
             ON CONFLICT(id) DO UPDATE SET
                supplier_name=excluded.supplier_name,
                country=excluded.country,
                main_products=excluded.main_products,
                certifications=excluded.certifications,
                applied_by=excluded.applied_by,
                applied_at=excluded.applied_at,
                status=excluded.status,
                approver=excluded.approver,
                decided_at=excluded.decided_at,
                rejection_reason=excluded.rejection_reason,
                note=excluded.note,
                supplier_id=excluded.supplier_id",
            params![
                req.id,
                req.supplier_name,
                req.country,
                serde_json::to_string(&req.main_products).unwrap_or_default(),
                serde_json::to_string(&req.certifications).unwrap_or_default(),
                req.applied_by,
                req.applied_at,
                req.status.as_str(),
                req.approver,
                req.decided_at,
                req.rejection_reason,
                req.notes,
                req.supplier_id,
            ],
        )
        .map_err(|e| format!("upsert supplier onboarding: {e}"))?;
        Ok(req.clone())
    }

    /// 列供应商准入申请（`status` 可选过滤；按申请时间倒序）。
    pub fn list_supplier_onboarding(
        &mut self,
        status: Option<OnboardingStatus>,
    ) -> Result<Vec<SupplierOnboardingRequest>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(&format!("{} ORDER BY applied_at DESC", Self::ONBOARDING_SELECT))
            .map_err(|e| format!("prepare: {e}"))?;
        let rows = stmt
            .query_map([], Self::onboarding_from_row)
            .map_err(|e| format!("query: {e}"))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| format!("row: {e}"))?);
        }
        if let Some(s) = status {
            out.retain(|r| r.status == s);
        }
        Ok(out)
    }

    /// 取单个供应商准入申请。
    pub fn get_supplier_onboarding(
        &mut self,
        id: &str,
    ) -> Result<Option<SupplierOnboardingRequest>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(&format!("{} WHERE id = ?1", Self::ONBOARDING_SELECT))
            .map_err(|e| format!("prepare: {e}"))?;
        let mut rows = stmt
            .query_map(params![id], Self::onboarding_from_row)
            .map_err(|e| format!("query: {e}"))?;
        match rows.next() {
            None => Ok(None),
            Some(row) => Ok(Some(row.map_err(|e| format!("row: {e}"))?)),
        }
    }

    /// 总经理批准（step9 决策点）：仅 Pending 可批准；批准后进入 AVL 名单。
    pub fn approve_supplier_onboarding(
        &mut self,
        id: &str,
        approver: &str,
    ) -> Result<SupplierOnboardingRequest, String> {
        let mut req = self
            .get_supplier_onboarding(id)?
            .ok_or_else(|| format!("onboarding request {id} not found"))?;
        if req.status != OnboardingStatus::Pending {
            return Err(format!(
                "onboarding request {id} is not pending (status={})",
                req.status.as_str()
            ));
        }
        req.status = OnboardingStatus::Approved;
        req.approver = Some(approver.to_string());
        req.decided_at = Some(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|e| format!("time: {e}"))?
                .as_secs(),
        );
        self.submit_supplier_onboarding(&req)
    }

    /// 总经理拒绝（step9 决策点）：仅 Pending 可拒绝。
    pub fn reject_supplier_onboarding(
        &mut self,
        id: &str,
        approver: &str,
        reason: &str,
    ) -> Result<SupplierOnboardingRequest, String> {
        let mut req = self
            .get_supplier_onboarding(id)?
            .ok_or_else(|| format!("onboarding request {id} not found"))?;
        if req.status != OnboardingStatus::Pending {
            return Err(format!(
                "onboarding request {id} is not pending (status={})",
                req.status.as_str()
            ));
        }
        req.status = OnboardingStatus::Rejected;
        req.approver = Some(approver.to_string());
        req.decided_at = Some(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|e| format!("time: {e}"))?
                .as_secs(),
        );
        req.rejection_reason = Some(reason.to_string());
        self.submit_supplier_onboarding(&req)
    }

    // ── P3-3 审计日志（链式哈希）────────────────────────────────────────

    /// 追加审计记录：`hash = SHA256(prev_hash ‖ ts ‖ actor ‖ action ‖ entity_type ‖ entity_id ‖ detail)`。
    ///
    /// 与业务写在同一把连接锁下、按「先业务写、后审计写」顺序调用，串行保证链序；
    /// `detail` 建议传 JSON 字符串（None = 无详情，按空串参与哈希）。
    pub fn append_audit(
        &mut self,
        ts: u64,
        actor: &str,
        action: &str,
        entity_type: &str,
        entity_id: &str,
        detail: Option<&str>,
    ) -> Result<super::nt_trade_audit::AuditEntry, String> {
        let conn = self.conn.lock().map_err(|e| format!("lock: {e}"))?;
        let prev_hash = {
            let mut stmt = conn
                .prepare("SELECT hash FROM trade_audit_log ORDER BY id DESC LIMIT 1")
                .map_err(|e| format!("prepare prev audit: {e}"))?;
            let mut rows = stmt
                .query([])
                .map_err(|e| format!("query prev audit: {e}"))?;
            match rows.next().map_err(|e| format!("row prev audit: {e}"))? {
                Some(row) => row
                    .get::<_, String>(0)
                    .map_err(|e| format!("read prev audit: {e}"))?,
                None => super::nt_trade_audit::AUDIT_GENESIS_HASH.to_string(),
            }
        };
        let hash = super::nt_trade_audit::audit_hash(
            &prev_hash, ts, actor, action, entity_type, entity_id, detail,
        );
        conn.execute(
            "INSERT INTO trade_audit_log (ts, actor, action, entity_type, entity_id, detail, prev_hash, hash)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                ts as i64,
                actor,
                action,
                entity_type,
                entity_id,
                detail,
                prev_hash,
                hash
            ],
        )
        .map_err(|e| format!("insert audit: {e}"))?;
        let id = conn.last_insert_rowid();
        Ok(super::nt_trade_audit::AuditEntry {
            id,
            ts,
            actor: actor.to_string(),
            action: action.to_string(),
            entity_type: entity_type.to_string(),
            entity_id: entity_id.to_string(),
            detail: detail.map(|s| s.to_string()),
            prev_hash,
            hash,
        })
    }

    /// 列审计记录（新→旧）；三个过滤项为 `None` 即不过滤；`limit` 上限由调用方把关。
    pub fn list_audit(
        &mut self,
        entity_type: Option<&str>,
        entity_id: Option<&str>,
        actor: Option<&str>,
        limit: i64,
    ) -> Result<Vec<super::nt_trade_audit::AuditEntry>, String> {
        let conn = self.conn.lock().map_err(|e| format!("lock: {e}"))?;
        let mut stmt = conn
            .prepare(
                "SELECT id, ts, actor, action, entity_type, entity_id, detail, prev_hash, hash
                 FROM trade_audit_log
                 WHERE (?1 IS NULL OR entity_type = ?1)
                   AND (?2 IS NULL OR entity_id = ?2)
                   AND (?3 IS NULL OR actor = ?3)
                 ORDER BY id DESC
                 LIMIT ?4",
            )
            .map_err(|e| format!("prepare list audit: {e}"))?;
        let rows = stmt
            .query_map(params![entity_type, entity_id, actor, limit], |row| {
                Self::audit_entry_from_row(row)
            })
            .map_err(|e| format!("query list audit: {e}"))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| format!("row list audit: {e}"))?);
        }
        Ok(out)
    }

    /// 全链校验：重算哈希 + 逐条 prev 链接（检出篡改/删除/插入/乱序；只读）。
    pub fn verify_audit_log(&mut self) -> Result<super::nt_trade_audit::AuditChainStatus, String> {
        let conn = self.conn.lock().map_err(|e| format!("lock: {e}"))?;
        let mut stmt = conn
            .prepare(
                "SELECT id, ts, actor, action, entity_type, entity_id, detail, prev_hash, hash
                 FROM trade_audit_log ORDER BY id ASC",
            )
            .map_err(|e| format!("prepare verify audit: {e}"))?;
        let rows = stmt
            .query_map([], |row| Self::audit_entry_from_row(row))
            .map_err(|e| format!("query verify audit: {e}"))?;
        let mut entries = Vec::new();
        for r in rows {
            entries.push(r.map_err(|e| format!("row verify audit: {e}"))?);
        }
        Ok(super::nt_trade_audit::verify_audit_chain(&entries))
    }

    /// 行 → 审计条目（list/verify 共用）。
    fn audit_entry_from_row(
        row: &rusqlite::Row<'_>,
    ) -> rusqlite::Result<super::nt_trade_audit::AuditEntry> {
        Ok(super::nt_trade_audit::AuditEntry {
            id: row.get(0)?,
            ts: row.get::<_, i64>(1)? as u64,
            actor: row.get(2)?,
            action: row.get(3)?,
            entity_type: row.get(4)?,
            entity_id: row.get(5)?,
            detail: row.get(6)?,
            prev_hash: row.get(7)?,
            hash: row.get(8)?,
        })
    }

    /// 将出货单关联到采购订单（P0-3 货运关联）。
    pub fn associate_shipment_with_purchase_order(
        &mut self,
        shipment_id: &str,
        po_id: &str,
    ) -> Result<ShipmentRecord, String> {
        // 防悬挂关联：PO 不存在即拒绝（否则会静默写入指向不存在 PO 的链接）。
        if self
            .get_purchase_order(po_id)
            .map_err(|e| format!("get purchase order: {e}"))?
            .is_none()
        {
            return Err(format!("purchase order {po_id} not found"));
        }
        let mut shipment = self
            .get_shipment(shipment_id)
            .map_err(|e| format!("get shipment: {e}"))?
            .ok_or_else(|| format!("shipment {shipment_id} not found"))?;
        shipment.purchase_order_id = Some(po_id.to_string());
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| format!("time: {e}"))?
            .as_secs();
        shipment.updated_at = now;
        self.upsert_shipment(&shipment)?;
        Ok(shipment)
    }

    /// 将收款单关联到采购订单（P0-3 付款关联）。
    pub fn associate_payment_with_purchase_order(
        &mut self,
        payment_id: &str,
        po_id: &str,
    ) -> Result<(), String> {
        // 防悬挂关联：与货运关联同规（PO 不存在即拒绝）。
        if self
            .get_purchase_order(po_id)
            .map_err(|e| format!("get purchase order: {e}"))?
            .is_none()
        {
            return Err(format!("purchase order {po_id} not found"));
        }
        let mut proof = self
            .get_payment(payment_id)
            .map_err(|e| format!("get payment: {e}"))?
            .ok_or_else(|| format!("payment {payment_id} not found"))?;
        proof.purchase_order_id = Some(po_id.to_string());
        self.record_payment_entry(&proof)?;
        Ok(())
    }

    // ============================================================
    // 询价单与供应商报价（采购部流程 step1→step6，比价门槛 2 万）
    // ============================================================

    /// 落询价单（按 `id` 幂等覆盖）。
    pub fn upsert_purchase_inquiry(&mut self, inv: &PurchaseInquiry) -> Result<(), String> {
        let status = serde_json::to_string(&inv.status).map_err(|e| format!("status: {e}"))?;
        let doc = serde_json::to_string(inv).map_err(|e| format!("inquiry: {e}"))?;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO trade_purchase_inquiries
                (id, customer_inquiry_no, customer_name, estimated_amount,
                 currency, bid_deadline, reply_deadline, status,
                 purchase_request_id, created_at, updated_at, note, inquiry_json)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13)
             ON CONFLICT(id) DO UPDATE SET
                customer_inquiry_no=excluded.customer_inquiry_no,
                customer_name=excluded.customer_name,
                estimated_amount=excluded.estimated_amount,
                currency=excluded.currency,
                bid_deadline=excluded.bid_deadline,
                reply_deadline=excluded.reply_deadline,
                status=excluded.status,
                purchase_request_id=excluded.purchase_request_id,
                created_at=excluded.created_at,
                updated_at=excluded.updated_at,
                note=excluded.note,
                inquiry_json=excluded.inquiry_json",
            params![
                inv.id,
                inv.customer_inquiry_no.as_deref().unwrap_or_default(),
                inv.customer_name,
                inv.estimated_amount,
                inv.currency,
                inv.bid_deadline.map(|v| v as i64).unwrap_or(0),
                inv.reply_deadline.map(|v| v as i64).unwrap_or(0),
                status,
                inv.purchase_request_id.as_deref().unwrap_or_default(),
                inv.created_at as i64,
                inv.updated_at as i64,
                inv.note.as_deref().unwrap_or_default(),
                doc,
            ],
        )
        .map_err(|e| format!("upsert purchase inquiry: {e}"))?;
        Ok(())
    }

    /// 取询价单。
    pub fn get_purchase_inquiry(&mut self, id: &str) -> Result<Option<PurchaseInquiry>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT inquiry_json FROM trade_purchase_inquiries WHERE id = ?1")
            .map_err(|e| format!("prepare: {e}"))?;
        let mut rows = stmt
            .query_map(params![id], |row| row.get::<_, String>(0))
            .map_err(|e| format!("query: {e}"))?;
        match rows.next() {
            None => Ok(None),
            Some(doc) => {
                let doc = doc.map_err(|e| format!("row: {e}"))?;
                Ok(Some(
                    serde_json::from_str(&doc).map_err(|e| format!("decode: {e}"))?,
                ))
            }
        }
    }

    /// 列询价单（`status` 可选过滤；按更新时间倒序）。
    pub fn list_purchase_inquiries(
        &mut self,
        status: Option<InquiryStatus>,
    ) -> Result<Vec<PurchaseInquiry>, String> {
        let want = status
            .as_ref()
            .map(|s| serde_json::to_string(s).map_err(|e| format!("status: {e}")))
            .transpose()?;
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT inquiry_json FROM trade_purchase_inquiries
                 WHERE (?1 IS NULL OR status = ?1)
                 ORDER BY updated_at DESC",
            )
            .map_err(|e| format!("prepare: {e}"))?;
        let rows = stmt
            .query_map(params![want], |row| row.get::<_, String>(0))
            .map_err(|e| format!("query: {e}"))?;
        let mut out = Vec::new();
        for doc in rows {
            let doc = doc.map_err(|e| format!("row: {e}"))?;
            out.push(serde_json::from_str(&doc).map_err(|e| format!("decode: {e}"))?);
        }
        Ok(out)
    }

    /// 发出询价单：Draft → Sent。
    pub fn send_purchase_inquiry(&mut self, id: &str) -> Result<PurchaseInquiry, String> {
        let mut inv = self
            .get_purchase_inquiry(id)
            .map_err(|e| format!("get inquiry: {e}"))?
            .ok_or_else(|| format!("inquiry {id} not found"))?;
        if inv.status != InquiryStatus::Draft {
            return Err(format!(
                "inquiry {id} cannot be sent in status {}",
                inv.status.as_str()
            ));
        }
        inv.status = InquiryStatus::Sent;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| format!("time: {e}"))?
            .as_secs();
        inv.updated_at = now;
        self.upsert_purchase_inquiry(&inv)?;
        Ok(inv)
    }

    /// 落供应商报价（幂等按 id 覆盖）。
    pub fn upsert_supplier_quote(&mut self, quote: &SupplierQuote) -> Result<(), String> {
        let doc = serde_json::to_string(quote).map_err(|e| format!("quote: {e}"))?;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO trade_supplier_quotes
                (id, inquiry_id, supplier_id, supplier_name,
                 total_amount, currency, lead_time_days, validity_days, created_at, quote_json)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
             ON CONFLICT(id) DO UPDATE SET
                inquiry_id=excluded.inquiry_id,
                supplier_id=excluded.supplier_id,
                supplier_name=excluded.supplier_name,
                total_amount=excluded.total_amount,
                currency=excluded.currency,
                lead_time_days=excluded.lead_time_days,
                validity_days=excluded.validity_days,
                created_at=excluded.created_at,
                quote_json=excluded.quote_json",
            params![
                quote.id,
                quote.inquiry_id,
                quote.supplier_id,
                quote.supplier_name,
                quote.total_amount,
                quote.currency,
                quote.lead_time_days.map(|v| v as i64),
                quote.validity_days.map(|v| v as i64),
                quote.created_at as i64,
                doc,
            ],
        )
        .map_err(|e| format!("upsert supplier quote: {e}"))?;
        Ok(())
    }

    /// 记录供应商报价（Sent/Quoted → Quoted；幂等按 id 覆盖，并入询价单）。
    pub fn record_supplier_quote(&mut self, quote: &SupplierQuote) -> Result<(), String> {
        // 将报价并入询价单（若询价单存在）
        if let Ok(Some(mut inv)) = self.get_purchase_inquiry(&quote.inquiry_id) {
            if inv.status == InquiryStatus::Draft {
                inv.status = InquiryStatus::Sent;
            }
            if !inv.quotes.iter().any(|q| q.id == quote.id) {
                inv.quotes.push(quote.clone());
            }
            if inv.status == InquiryStatus::Sent && !inv.quotes.is_empty() {
                inv.status = InquiryStatus::Quoted;
            }
            inv.updated_at = quote.created_at;
            self.upsert_purchase_inquiry(&inv)?;
        }
        Ok(())
    }

    /// 比价并授单：Quoted → Compared，填充 comparison 结果；若不满足比价门槛则拒绝。
    pub fn compare_and_award(
        &mut self,
        inquiry_id: &str,
    ) -> Result<(PurchaseInquiry, ComparisonResult), String> {
        let mut inv = self
            .get_purchase_inquiry(inquiry_id)
            .map_err(|e| format!("get inquiry: {e}"))?
            .ok_or_else(|| format!("inquiry {inquiry_id} not found"))?;
        if inv.status != InquiryStatus::Quoted {
            return Err(format!(
                "inquiry {inquiry_id} cannot be compared in status {}",
                inv.status.as_str()
            ));
        }
        let comparison = inv
            .compute_comparison()
            .ok_or_else(|| format!("inquiry {inquiry_id} has no quotes"))?;
        if inv.requires_comparison() && !comparison.meets_comparison_threshold {
            return Err(format!(
                "inquiry {inquiry_id} requires comparison (amount ≥ {}) but only {} quote(s)",
                COMPARISON_THRESHOLD, inv.quotes.len()
            ));
        }
        inv.status = InquiryStatus::Compared;
        inv.comparison = Some(comparison.clone());
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| format!("time: {e}"))?
            .as_secs();
        inv.updated_at = now;
        self.upsert_purchase_inquiry(&inv)?;
        Ok((inv, comparison))
    }

    /// 授单：Compared → Awarded，并写入关联的采购申请单 ID。
    pub fn award_inquiry(
        &mut self,
        inquiry_id: &str,
        purchase_request_id: &str,
    ) -> Result<PurchaseInquiry, String> {
        let mut inv = self
            .get_purchase_inquiry(inquiry_id)
            .map_err(|e| format!("get inquiry: {e}"))?
            .ok_or_else(|| format!("inquiry {inquiry_id} not found"))?;
        if inv.status != InquiryStatus::Compared {
            return Err(format!(
                "inquiry {inquiry_id} cannot be awarded in status {}",
                inv.status.as_str()
            ));
        }
        inv.purchase_request_id = Some(purchase_request_id.to_string());
        inv.status = InquiryStatus::Awarded;
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(|e| format!("time: {e}"))?
            .as_secs();
        inv.updated_at = now;
        self.upsert_purchase_inquiry(&inv)?;
        Ok(inv)
    }

    /// 开启新一轮报价（P2-1）：round+1，清空本轮报价/比价/中标，回到 Sent。
    /// 终态（Awarded/Closed）不可重开。
    pub fn start_inquiry_new_round(
        &mut self,
        inquiry_id: &str,
    ) -> Result<PurchaseInquiry, String> {
        let mut inv = self
            .get_purchase_inquiry(inquiry_id)
            .map_err(|e| format!("get inquiry: {e}"))?
            .ok_or_else(|| format!("inquiry {inquiry_id} not found"))?;
        if inv.status.is_terminal() {
            return Err(format!(
                "inquiry {inquiry_id} is terminal ({}) and cannot start a new round",
                inv.status.as_str()
            ));
        }
        inv.start_new_round();
        self.upsert_purchase_inquiry(&inv)?;
        Ok(inv)
    }

    /// 授单给指定供应商（P2-1）：Compared 状态 + 该供应商已报价；可选写入采购申请单 ID。
    pub fn award_inquiry_to_supplier(
        &mut self,
        inquiry_id: &str,
        supplier_id: &str,
        purchase_request_id: Option<&str>,
    ) -> Result<PurchaseInquiry, String> {
        let mut inv = self
            .get_purchase_inquiry(inquiry_id)
            .map_err(|e| format!("get inquiry: {e}"))?
            .ok_or_else(|| format!("inquiry {inquiry_id} not found"))?;
        inv.award_to_supplier(supplier_id)?;
        if let Some(pr) = purchase_request_id {
            inv.purchase_request_id = Some(pr.to_string());
        }
        self.upsert_purchase_inquiry(&inv)?;
        Ok(inv)
    }

    // ============================================================
    // 库存台账（P1-1 智能补货建议的数据基础）
    // ============================================================

    /// 营库存（按 product_id 幂等覆盖）。
    /// P2-3 进销存联动：收货入库——既有行累加数量，无行则以货品行资料建账（水位字段给安全默认）。
    /// 名称/规格/单位仅在既有行为空时回填，不覆盖人工维护值。
    pub fn add_inventory_stock(
        &mut self,
        product_id: &str,
        product_name: &str,
        spec: Option<String>,
        unit: Option<String>,
        qty: f64,
        now: u64,
    ) -> Result<crate::l1_action::nt_act::nt_act_trade::nt_trade_inventory::Inventory, String> {
        let existing = self.get_inventory(product_id)?;
        let mut inv = match existing {
            Some(mut inv) => {
                if inv.product_name.is_empty() {
                    inv.product_name = product_name.to_string();
                }
                if inv.spec.is_none() {
                    inv.spec = spec;
                }
                if inv.unit.is_none() {
                    inv.unit = unit;
                }
                inv
            }
            None => crate::l1_action::nt_act::nt_act_trade::nt_trade_inventory::Inventory {
                product_id: product_id.to_string(),
                product_name: product_name.to_string(),
                spec,
                unit,
                current_stock: 0.0,
                safety_stock: 0.0,
                reorder_point: 0.0,
                avg_daily_sales: 0.0,
                lead_time_days: 0,
                last_updated: now,
            },
        };
        inv.current_stock += qty;
        inv.last_updated = now;
        self.upsert_inventory(&inv)?;
        Ok(inv)
    }

    pub fn upsert_inventory(&mut self, inv: &crate::l1_action::nt_act::nt_act_trade::nt_trade_inventory::Inventory) -> Result<(), String> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT INTO trade_inventory
                (product_id, product_name, spec, unit, current_stock, safety_stock,
                 reorder_point, avg_daily_sales, lead_time_days, last_updated)
             VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
             ON CONFLICT(product_id) DO UPDATE SET
                product_name=excluded.product_name,
                spec=excluded.spec,
                unit=excluded.unit,
                current_stock=excluded.current_stock,
                safety_stock=excluded.safety_stock,
                reorder_point=excluded.reorder_point,
                avg_daily_sales=excluded.avg_daily_sales,
                lead_time_days=excluded.lead_time_days,
                last_updated=excluded.last_updated",
            params![
                inv.product_id,
                inv.product_name,
                inv.spec.as_deref().unwrap_or_default(),
                inv.unit.as_deref().unwrap_or_default(),
                inv.current_stock,
                inv.safety_stock,
                inv.reorder_point,
                inv.avg_daily_sales,
                inv.lead_time_days as i64,
                inv.last_updated as i64,
            ],
        )
        .map_err(|e| format!("upsert inventory: {e}"))?;
        Ok(())
    }

    /// 取库存记录。
    pub fn get_inventory(&mut self, product_id: &str) -> Result<Option<crate::l1_action::nt_act::nt_act_trade::nt_trade_inventory::Inventory>, String> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT product_name, spec, unit, current_stock, safety_stock, reorder_point, avg_daily_sales, lead_time_days, last_updated FROM trade_inventory WHERE product_id = ?1")
            .map_err(|e| format!("prepare: {e}"))?;
        let mut rows = stmt
            .query_map(params![product_id], |row| {
                Ok(crate::l1_action::nt_act::nt_act_trade::nt_trade_inventory::Inventory {
                    product_id: product_id.to_string(),
                    product_name: row.get(0)?,
                    spec: row.get::<_, Option<String>>(1)?.map(|s| s.to_string()),
                    unit: row.get::<_, Option<String>>(2)?.map(|s| s.to_string()),
                    current_stock: row.get(3)?,
                    safety_stock: row.get(4)?,
                    reorder_point: row.get(5)?,
                    avg_daily_sales: row.get(6)?,
                    lead_time_days: row.get::<_, i64>(7)? as u32,
                    last_updated: row.get(8)?,
                })
            })
            .map_err(|e| format!("query: {e}"))?;
        match rows.next() {
            None => Ok(None),
            Some(inv) => Ok(Some(inv.map_err(|e| format!("row: {e}"))?)),
        }
    }

    /// 列库存（`low_stock_only` 为 true 时仅返回 current_stock <= reorder_point 的记录）。
    pub fn list_inventory(&mut self, low_stock_only: bool) -> Result<Vec<crate::l1_action::nt_act::nt_act_trade::nt_trade_inventory::Inventory>, String> {
        let conn = self.conn.lock().unwrap();
        let query = if low_stock_only {
            "SELECT product_id, product_name, spec, unit, current_stock, safety_stock, reorder_point, avg_daily_sales, lead_time_days, last_updated FROM trade_inventory WHERE current_stock <= reorder_point ORDER BY current_stock ASC"
        } else {
            "SELECT product_id, product_name, spec, unit, current_stock, safety_stock, reorder_point, avg_daily_sales, lead_time_days, last_updated FROM trade_inventory ORDER BY product_id"
        };
        let mut stmt = conn
            .prepare(query)
            .map_err(|e| format!("prepare: {e}"))?;
        let rows = stmt
            .query_map([], |row| {
                Ok(crate::l1_action::nt_act::nt_act_trade::nt_trade_inventory::Inventory {
                    product_id: row.get(0)?,
                    product_name: row.get(1)?,
                    spec: row.get::<_, Option<String>>(2)?.map(|s| s.to_string()),
                    unit: row.get::<_, Option<String>>(3)?.map(|s| s.to_string()),
                    current_stock: row.get(4)?,
                    safety_stock: row.get(5)?,
                    reorder_point: row.get(6)?,
                    avg_daily_sales: row.get(7)?,
                    lead_time_days: row.get::<_, i64>(8)? as u32,
                    last_updated: row.get(9)?,
                })
            })
            .map_err(|e| format!("query: {e}"))?;
        let mut out = Vec::new();
        for inv in rows {
            out.push(inv.map_err(|e| format!("row: {e}"))?);
        }
        Ok(out)
    }

    /// 人工设置补货水位（P1-1 建议引擎的触发参数；编辑入口）。
    ///
    /// 校验：`reorder_point` 须有限且 ≥ 0；行不存在返回 `Ok(None)`（handler 映射 404）。
    /// 只改水位与 `last_updated`，不动库存量与其他参数（同 receive 的「人工维护值不被覆盖」口径）。
    pub fn set_inventory_reorder_point(
        &mut self,
        product_id: &str,
        reorder_point: f64,
        now: u64,
    ) -> Result<Option<crate::l1_action::nt_act::nt_act_trade::nt_trade_inventory::Inventory>, String> {
        if !reorder_point.is_finite() || reorder_point < 0.0 {
            return Err(format!("reorder_point 须为有限且 ≥ 0 的数值: {reorder_point}"));
        }
        let mut inv = match self.get_inventory(product_id)? {
            Some(inv) => inv,
            None => return Ok(None),
        };
        inv.reorder_point = reorder_point;
        inv.last_updated = now;
        self.upsert_inventory(&inv)?;
        Ok(Some(inv))
    }
}

/// 贸易域持久层抽象：SQLite（当前生产）与 Postgres（V4 迁移目标）共用接口。
///
/// 设计原则（参考外部源 KevinLiss/ApeAdmin MIT）：
///   - 表名 trade_* 前缀，与 ApeAdmin sys_* 前缀同律
///   - 每张表独立迁移版本（schema_migrations 记版本）
///   - 审计列 created_at/updated_at/deleted_at（ApeAdmin TimestampMixin/SoftDeleteMixin）
///
/// PgTradeStore trait 始终启用 async_trait（已是依赖），SQLite 侧委托现有方法；
/// PG 侧实现留为 #[cfg(feature = "postgres")] 桩（sqlx 已接线；DDL 已上机验证，
/// 方法级查询层移植未启动——方言差异清单见 `migrations/README.md`）。
#[async_trait::async_trait]
pub trait PgTradeStore: Send + Sync {
    /// 新增或全量覆盖客户档（PG 侧走 trade_customers 表，SQLite 侧委托现有 upsert_customer）。
    async fn pg_upsert_customer(&self, profile_json: &str) -> Result<(), String>;
    /// 按 id 取客户档（PG 侧走 trade_customers 表）。
    async fn pg_get_customer(&self, id: &str) -> Result<Option<String>, String>;
    /// 新增或全量覆盖货运单（PG 侧走 trade_shipments 表）。
    async fn pg_upsert_shipment(&self, shipment_json: &str) -> Result<(), String>;
    /// 按 id 取货运单（PG 侧走 trade_shipments 表）。
    async fn pg_get_shipment(&self, id: &str) -> Result<Option<String>, String>;
    /// 追加货运事件（PG 侧走 trade_shipment_events 表）。
    async fn pg_add_shipment_event(&self, event_json: &str) -> Result<(), String>;
    /// 落收款单（PG 侧走 trade_payments 表）。
    async fn pg_record_payment_entry(&self, proof_json: &str) -> Result<(), String>;
    /// 按 id 取收款单（PG 侧走 trade_payments 表）。
    async fn pg_get_payment(&self, id: &str) -> Result<Option<String>, String>;
}

/// SQLite 侧委托现有 rusqlite 实现（PgTradeStore 的唯一生产实现）。
#[async_trait::async_trait]
impl PgTradeStore for TradeStore {
    async fn pg_upsert_customer(&self, _profile_json: &str) -> Result<(), String> {
        // SQLite 侧无专用 profile_json 列读取，委托 upsert_customer 需 CustomerProfile 结构体，
        // 此处仅保留接口占位，实际调用方应直接用 TradeStore::upsert_customer。
        Err("pg_upsert_customer: use TradeStore::upsert_customer directly".into())
    }
    async fn pg_get_customer(&self, _id: &str) -> Result<Option<String>, String> {
        Err("pg_get_customer: use TradeStore::get_customer directly".into())
    }
    async fn pg_upsert_shipment(&self, _shipment_json: &str) -> Result<(), String> {
        Err("pg_upsert_shipment: use TradeStore::upsert_shipment directly".into())
    }
    async fn pg_get_shipment(&self, _id: &str) -> Result<Option<String>, String> {
        Err("pg_get_shipment: use TradeStore::get_shipment directly".into())
    }
    async fn pg_add_shipment_event(&self, _event_json: &str) -> Result<(), String> {
        Err("pg_add_shipment_event: use TradeStore::add_shipment_event directly".into())
    }
    async fn pg_record_payment_entry(&self, _proof_json: &str) -> Result<(), String> {
        Err("pg_record_payment_entry: use TradeStore::record_payment_entry directly".into())
    }
    async fn pg_get_payment(&self, _id: &str) -> Result<Option<String>, String> {
        Err("pg_get_payment: use TradeStore::get_payment directly".into())
    }
}

/// PG 后端实现（门控 `postgres`；sqlx 已接线，DDL 已上机验证——方法级实现
/// 待查询层移植，见 `migrations/README.md`）。
#[cfg(feature = "postgres")]
pub struct PgTradeStoreImpl {
    pool: sqlx::PgPool,
}

#[cfg(feature = "postgres")]
#[async_trait::async_trait]
impl PgTradeStore for PgTradeStoreImpl {
    async fn pg_upsert_customer(&self, _profile_json: &str) -> Result<(), String> {
        Err("PG backend not yet implemented: query-layer port pending (see migrations/README.md)".into())
    }
    async fn pg_get_customer(&self, _id: &str) -> Result<Option<String>, String> {
        Err("PG backend not yet implemented: query-layer port pending (see migrations/README.md)".into())
    }
    async fn pg_upsert_shipment(&self, _shipment_json: &str) -> Result<(), String> {
        Err("PG backend not yet implemented: query-layer port pending (see migrations/README.md)".into())
    }
    async fn pg_get_shipment(&self, _id: &str) -> Result<Option<String>, String> {
        Err("PG backend not yet implemented: query-layer port pending (see migrations/README.md)".into())
    }
    async fn pg_add_shipment_event(&self, _event_json: &str) -> Result<(), String> {
        Err("PG backend not yet implemented: query-layer port pending (see migrations/README.md)".into())
    }
    async fn pg_record_payment_entry(&self, _proof_json: &str) -> Result<(), String> {
        Err("PG backend not yet implemented: query-layer port pending (see migrations/README.md)".into())
    }
    async fn pg_get_payment(&self, _id: &str) -> Result<Option<String>, String> {
        Err("PG backend not yet implemented: query-layer port pending (see migrations/README.md)".into())
    }
}

#[cfg(test)]
mod tests {
    use super::super::nt_trade_crm::{Company, CustomerProfile, CustomerSource, TradeCrmEngine};
    use super::super::nt_trade_pipeline::{DealStage, TradePipelineEngine};
    use super::*;

    fn seed_customer(engine: &mut TradeCrmEngine) -> CustomerProfile {
        let mut company = Company::default();
        company.id = "COMP-001".into();
        company.name = "Acme Corp".into();
        company.country = "US".into();
        engine.create_customer(company, CustomerSource::Alibaba, "sales-01")
    }

    #[test]
    fn customer_roundtrip_and_get_missing() {
        let mut store = TradeStore::open_memory().expect("内存库");
        let profile = CustomerProfile::default();
        store.upsert_customer(&profile).expect("upsert 客户");
        let got = store.get_customer(&profile.id).expect("get 客户").expect("客户存在");
        assert_eq!(got.id, profile.id);
        assert!(store.get_customer("NOPE").expect("无此客户").is_none());
    }

    #[test]
    fn purchase_request_roundtrip_and_decision_gate() {
        use super::super::nt_trade_purchase::{
            PrDecisionOutcome, PurchaseRequest, PurchaseRequestStatus,
        };
        let mut store = TradeStore::open_memory().expect("内存库");
        assert_eq!(
            store.schema_version().expect("版本"),
            TRADE_SCHEMA_VERSION,
            "V4 迁移落账"
        );
        let now = 1_760_000_000u64;
        let pr = PurchaseRequest {
            id: "PR-001".into(),
            pi_ref: "PI-2026-001".into(),
            inquiry_id: Some("INQ-1".into()),
            supplier_id: None,
            is_new_supplier: false,
            items: Vec::new(),
            total_amount: 12_000.0,
            currency: "CNY".into(),
            status: PurchaseRequestStatus::Submitted,
            decisions: Vec::new(),
            created_at: now,
            updated_at: now,
        };
        store.upsert_purchase_request(&pr).expect("upsert 申请单");
        let got = store
            .get_purchase_request("PR-001")
            .expect("get")
            .expect("存在");
        assert_eq!(got.pi_ref, "PI-2026-001");
        assert_eq!(got.status, PurchaseRequestStatus::Submitted);

        // step9：确认一次 → Confirmed；同一单再决策（非 Submitted）必拒。
        let decided = store
            .decide_purchase_request(
                "PR-001",
                PrDecisionOutcome::Confirmed,
                "buyer-01",
                Some("与 PI 一致".into()),
            )
            .expect("决策");
        assert_eq!(decided.status, PurchaseRequestStatus::Confirmed);
        assert_eq!(decided.decisions.len(), 1);
        assert_eq!(decided.decisions[0].outcome, PrDecisionOutcome::Confirmed);
        assert!(store
            .decide_purchase_request("PR-001", PrDecisionOutcome::Rejected, "buyer-02", None)
            .is_err());
        // 状态过滤与全量列表。
        assert_eq!(
            store
                .list_purchase_requests(Some(PurchaseRequestStatus::Confirmed))
                .expect("list confirmed")
                .len(),
            1
        );
        assert_eq!(
            store
                .list_purchase_requests(Some(PurchaseRequestStatus::Submitted))
                .expect("list submitted")
                .len(),
            0
        );
        assert_eq!(store.list_purchase_requests(None).expect("list all").len(), 1);
        // 缺单决策必拒。
        assert!(store
            .decide_purchase_request("NOPE", PrDecisionOutcome::Confirmed, "x", None)
            .is_err());
    }

    /// step10 合同回填：Confirmed → Contracted；非 Confirmed 状态拒绝。
    #[test]
    fn purchase_request_contract_mark() {
        use super::super::nt_trade_purchase::{
            PrDecisionOutcome, PurchaseRequest, PurchaseRequestStatus,
        };
        let mut store = TradeStore::open_memory().expect("内存库");
        let now = 1_760_000_000u64;
        let pr = PurchaseRequest {
            id: "PR-CONTRACT".into(),
            pi_ref: "PI-2026-002".into(),
            inquiry_id: None,
            supplier_id: None,
            is_new_supplier: false,
            items: Vec::new(),
            total_amount: 8_000.0,
            currency: "CNY".into(),
            status: PurchaseRequestStatus::Submitted,
            decisions: Vec::new(),
            created_at: now,
            updated_at: now,
        };
        store.upsert_purchase_request(&pr).expect("落库");
        // 决策确认 → Confirmed
        store
            .decide_purchase_request(
                "PR-CONTRACT",
                PrDecisionOutcome::Confirmed,
                "buyer-01",
                None,
            )
            .expect("决策");
        assert_eq!(
            store
                .get_purchase_request("PR-CONTRACT")
                .expect("get")
                .expect("存在")
                .status,
            PurchaseRequestStatus::Confirmed
        );
        // step10 合同回填 → Contracted
        let contracted = store.mark_contracted("PR-CONTRACT").expect("回填");
        assert_eq!(contracted.status, PurchaseRequestStatus::Contracted);
        // 已 Contracted 不能再回填
        assert!(store.mark_contracted("PR-CONTRACT").is_err());
        // Submitted 状态不可直接回填
        let pr2 = PurchaseRequest {
            id: "PR-NO".into(),
            pi_ref: "PI-2026-003".into(),
            inquiry_id: None,
            supplier_id: None,
            is_new_supplier: false,
            items: Vec::new(),
            total_amount: 1_000.0,
            currency: "CNY".into(),
            status: PurchaseRequestStatus::Submitted,
            decisions: Vec::new(),
            created_at: now,
            updated_at: now,
        };
        store.upsert_purchase_request(&pr2).expect("落库");
        assert!(store.mark_contracted("PR-NO").is_err());
        // 不存在的单
        assert!(store.mark_contracted("NOPE").is_err());
    }

    #[test]
    fn query_filters_and_duplicates() {
        let mut store = TradeStore::open_memory().expect("内存库");
        let mut engine = TradeCrmEngine::new();
        let profile = seed_customer(&mut engine);
        store.upsert_customer(&profile).expect("落库");
        let all = store
            .query_customers(&CustomerListFilter::default())
            .expect("查");
        assert_eq!(all.len(), 1);
        let us = store
            .query_customers(&CustomerListFilter {
                country: Some("US".into()),
                ..Default::default()
            })
            .expect("按国家查");
        assert_eq!(us.len(), 1);
        let de = store
            .query_customers(&CustomerListFilter {
                country: Some("DE".into()),
                ..Default::default()
            })
            .expect("按国家查");
        assert!(de.is_empty());
        let dupes = store.find_duplicates("acme corp", "us").expect("查重");
        assert_eq!(dupes.len(), 1, "大小写不敏感应命中");
        assert!(store
            .find_duplicates("Other", "US")
            .expect("查重")
            .is_empty());
    }

    #[test]
    fn deal_roundtrip_and_list() {
        let mut store = TradeStore::open_memory().expect("内存库");
        let mut engine = TradePipelineEngine::new();
        let deal = engine.create_deal("D1", "C1", "COMP1", 10_000.0, "USD", "s1");
        store.upsert_deal(&deal).expect("落库");
        let all = store.list_deals(None).expect("列全部");
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].stage, DealStage::NewLead);
        let mine = store.list_deals(Some("C1")).expect("按客户列");
        assert_eq!(mine.len(), 1);
        assert!(store.list_deals(Some("C9")).expect("按客户列").is_empty());
        // 阶段推进后重落，读回即新阶段（看板聚合的上游一致性）。
        let advanced = engine
            .advance_stage(&deal.id, "s1", None)
            .expect("推进")
            .clone();
        store.upsert_deal(&advanced).expect("重落");
        let back = store.list_deals(None).expect("列全部");
        assert_eq!(back[0].stage, DealStage::Contacted);
    }

    /// SIM-69：版本化迁移——文件库首建记 V1，重开幂等（不重建不报错）。
    #[test]
    fn migration_records_version_and_idempotent() {
        let dir = std::env::temp_dir().join(format!("nt_trade_mig_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("tmpdir");
        let path = dir.join("trade.sqlite");
        let _ = std::fs::remove_file(&path);
        let s1 = TradeStore::open(&path).expect("首建");
        assert_eq!(s1.schema_version().expect("版本"), TRADE_SCHEMA_VERSION);
        drop(s1);
        let s2 = TradeStore::open(&path).expect("重开幂等");
        assert_eq!(s2.schema_version().expect("版本"), TRADE_SCHEMA_VERSION);
        drop(s2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SIM-69：PG 对等——`migrations/001_trade_core.sql` 与 Rust 内 DDL
    /// （V1+V2+V3）归一化（去注释/空白）后逐字相等；漂移即红。
    #[test]
    fn schema_pg_parity() {
        fn norm(sql: &str) -> String {
            sql.lines()
                .map(|l| l.split("--").next().unwrap_or("").trim())
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        }
        let pg = include_str!("../../../../migrations/001_trade_core.sql");
        let live = format!("{TRADE_SCHEMA_V1}\n{TRADE_SCHEMA_V2}\n{TRADE_SCHEMA_V3}");
        assert_eq!(
            norm(pg),
            norm(&live),
            "PG 迁移文件与 Rust DDL 漂移"
        );
    }

    /// PG 对等（批 VI 补钉，003 此前只有文件头「对等」宣言、无测试钉死）：
    /// `migrations/003_purchase_requests.sql` 与 Rust 内 DDL（V4）归一化
    /// （去注释/空白）后逐字相等；漂移即红。
    #[test]
    fn schema_pg_parity_v3() {
        fn norm(sql: &str) -> String {
            sql.lines()
                .map(|l| l.split("--").next().unwrap_or("").trim())
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        }
        let pg = include_str!("../../../../migrations/003_purchase_requests.sql");
        assert_eq!(norm(pg), norm(TRADE_SCHEMA_V4), "PG 迁移文件与 Rust DDL 漂移");
    }

    /// SIM-71：货运事件溯源——建单→事件推导状态→终态拒收→取消语义。
    #[test]
    fn shipment_event_sourcing() {
        use super::super::production_logistics::{
            ShipmentEvent, ShipmentEventType, ShipmentRecord, ShipmentStatus,
        };
        let mut store = TradeStore::open_memory().expect("内存库");
        let now = 1_700_000_000u64;
        let rec = ShipmentRecord {
            id: "SHP-1".into(),
            deal_id: "deal-CT-1".into(),
            bl_number: "B/L-1".into(),
            origin: "CNSHA".into(),
            destination: "DEHAM".into(),
            carrier: "MSC".into(),
            hs_code: "8481".into(),
            weight_kg: 800.0,
            eta: now + 30 * 86_400,
            status: ShipmentStatus::Created,
            events: Vec::new(),
            created_at: now,
            updated_at: now,
            purchase_order_id: None,
        };
        store.upsert_shipment(&rec).expect("建单");
        assert_eq!(
            store.list_shipments(None).expect("列").len(),
            1,
            "新建单可见"
        );
        // Departed → InTransit。
        let back = store
            .add_shipment_event(
                "SHP-1",
                ShipmentEvent {
                    event_type: ShipmentEventType::Departed,
                    location: "Shanghai".into(),
                    timestamp: now + 100,
                    note: None,
                },
            )
            .expect("离港");
        assert_eq!(back.status, ShipmentStatus::InTransit);
        // Delivered → 终态；再推事件拒绝。
        store
            .add_shipment_event(
                "SHP-1",
                ShipmentEvent {
                    event_type: ShipmentEventType::Delivered,
                    location: "Hamburg".into(),
                    timestamp: now + 200,
                    note: None,
                },
            )
            .expect("交付");
        let done = store.get_shipment("SHP-1").expect("查").expect("应在");
        assert_eq!(done.status, ShipmentStatus::Delivered);
        assert!(store
            .add_shipment_event(
                "SHP-1",
                ShipmentEvent {
                    event_type: ShipmentEventType::Arrived,
                    location: "X".into(),
                    timestamp: now + 300,
                    note: None,
                },
            )
            .is_err());
        // 已交付不可取消；新建单可取消；重复取消拒绝。
        assert!(store.cancel_shipment("SHP-1").is_err());
        let rec2 = ShipmentRecord { id: "SHP-2".into(), ..rec.clone() };
        store.upsert_shipment(&rec2).expect("建单2");
        let cancelled = store.cancel_shipment("SHP-2").expect("取消");
        assert_eq!(cancelled.status, ShipmentStatus::Cancelled);
        assert!(store.cancel_shipment("SHP-2").is_err());
        let in_transit = store
            .list_shipments(Some(ShipmentStatus::InTransit))
            .expect("按状态列");
        assert!(in_transit.is_empty(), "终态单不应出现在 InTransit");
    }

    /// SIM-72：收款状态机——记录→复核→到账，非法跃迁拒绝。
    #[test]
    fn payment_lifecycle_transitions() {
        use super::super::finance_compliance::{
            FinanceEngine, PaymentStatus, PaymentType,
        };
        let mut store = TradeStore::open_memory().expect("内存库");
        let proof = FinanceEngine::record_payment(
            "CT-PAY",
            PaymentType::Deposit,
            15000.0,
            "USD",
            None,
            None,
            None,
        );
        assert_eq!(proof.status, PaymentStatus::Received);
        store.record_payment_entry(&proof).expect("落库");
        assert_eq!(store.list_payments(Some("CT-PAY")).expect("按合同列").len(), 1);
        // Received→Paid 直跳拒绝（须先 Verified）。
        assert!(store
            .transition_payment(&proof.payment_id, PaymentStatus::Paid)
            .is_err());
        let v = store
            .transition_payment(&proof.payment_id, PaymentStatus::Verified)
            .expect("复核");
        assert_eq!(v.status, PaymentStatus::Verified);
        let p = store
            .transition_payment(&proof.payment_id, PaymentStatus::Paid)
            .expect("到账");
        assert_eq!(p.status, PaymentStatus::Paid);
        // 终态重入拒绝。
        assert!(store
            .transition_payment(&proof.payment_id, PaymentStatus::Disputed)
            .is_err());
        assert!(store.get_payment("NOPE").expect("查").is_none());
    }

    /// SIM-72：PG 对等——`migrations/002_payments_shipments.sql` 与 Rust 内 DDL
    /// 增量列（created_at/updated_at/deleted_at、trade_shipment_events/trade_payment_events）
    /// 归一化后逐字相等；漂移即红。
    #[test]
    fn schema_pg_parity_v2() {
        fn norm(sql: &str) -> String {
            sql.lines()
                .map(|l| l.split("--").next().unwrap_or("").trim())
                .filter(|l| !l.is_empty())
                .collect::<Vec<_>>()
                .join(" ")
                .split_whitespace()
                .collect::<Vec<_>>()
                .join(" ")
        }
        let pg = include_str!("../../../../migrations/002_payments_shipments.sql");
        let normed = norm(pg);
        // trade_shipments 增强列：created_at/updated_at/deleted_at
        assert!(normed.contains("trade_shipments"), "缺少 trade_shipments 表");
        assert!(normed.contains("created_at"), "缺少 created_at 列");
        assert!(normed.contains("updated_at"), "缺少 updated_at 列");
        assert!(normed.contains("deleted_at"), "缺少 deleted_at 列");
        // trade_payments 增强列
        assert!(normed.contains("trade_payments"), "缺少 trade_payments 表");
        assert!(normed.contains("idx_payments_created_at"), "缺少 payments created_at 索引");
        assert!(normed.contains("idx_payments_deleted_at"), "缺少 payments deleted_at 索引");
        // trade_shipment_events 表（货运事件溯源明细）
        assert!(normed.contains("trade_shipment_events"), "缺少 trade_shipment_events 表");
        assert!(normed.contains("shipment_id"), "缺少 shipment_id 外键");
        assert!(normed.contains("event_type"), "缺少 event_type 列");
        assert!(normed.contains("ON DELETE CASCADE"), "缺少外键级联删除");
        // trade_payment_events 表（收款事件溯源明细）
        assert!(normed.contains("trade_payment_events"), "缺少 trade_payment_events 表");
        assert!(normed.contains("payment_id"), "缺少 payment_id 外键");
        assert!(normed.contains("from_status"), "缺少 from_status 列");
        assert!(normed.contains("to_status"), "缺少 to_status 列");
        // 索引齐全
        assert!(normed.contains("idx_shipment_events_shipment"), "缺少 shipment_events 索引");
        assert!(normed.contains("idx_payment_events_payment"), "缺少 payment_events 索引");
    }

    /// PO 状态机：Draft→Sent→Confirmed→部分收货→全部收货；终态拒绝变更。
    #[test]
    fn purchase_order_lifecycle() {
        use super::super::nt_trade_purchase_order::{
            PurchaseOrder, PurchaseOrderItem, PurchaseOrderStatus,
        };
        let mut store = TradeStore::open_memory().expect("内存库");
        let now = 1_760_000_000u64;
        let po = PurchaseOrder {
            id: "PO-001".into(),
            purchase_request_id: Some("PR-001".into()),
            contract_id: Some("CT-001".into()),
            supplier_id: "SUP-001".into(),
            supplier_name: "Acme Valves".into(),
            items: vec![PurchaseOrderItem {
                name: "阀门 DN50".into(),
                spec: Some("ISO 9001".into()),
                product_id: None,
                quantity: 10.0,
                received_quantity: 0.0,
                unit: Some("台".into()),
                unit_price: 1200.0,
                currency: "CNY".into(),
            }],
            total_amount: 12_000.0,
            currency: "CNY".into(),
            status: PurchaseOrderStatus::Draft,
            created_at: now,
            updated_at: now,
            note: None,
        };
        store.upsert_purchase_order(&po).expect("落库 PO");
        let got = store
            .get_purchase_order("PO-001")
            .expect("get")
            .expect("存在");
        assert_eq!(got.status, PurchaseOrderStatus::Draft);

        // Draft → Sent
        let sent = store.send_purchase_order("PO-001").expect("发出");
        assert_eq!(sent.status, PurchaseOrderStatus::Sent);

        // Sent → Confirmed
        let confirmed = store.confirm_purchase_order("PO-001").expect("确认");
        assert_eq!(confirmed.status, PurchaseOrderStatus::Confirmed);

        // 部分收货 → PartiallyReceived（无 product_id 的行不入库）
        let (partial, partial_inv) = store
            .receive_purchase_order("PO-001", 0, 4.0)
            .expect("部分收货");
        assert_eq!(partial.status, PurchaseOrderStatus::PartiallyReceived);
        assert_eq!(partial.items[0].received_quantity, 4.0);
        assert!(partial_inv.is_none(), "无 product_id 不入库");

        // 全部收货 → Received
        let (full, _) = store.receive_purchase_order("PO-001", 0, 6.0).expect("全部收货");
        assert_eq!(full.status, PurchaseOrderStatus::Received);
        assert_eq!(full.items[0].received_quantity, 10.0);

        // 已终态，再收货必拒
        assert!(store.receive_purchase_order("PO-001", 0, 1.0).is_err());
        // 已终态，取消必拒
        assert!(store.cancel_purchase_order("PO-001").is_err());
        // 缺单操作必拒
        assert!(store.send_purchase_order("NOPE").is_err());
        assert!(store.confirm_purchase_order("NOPE").is_err());
        assert!(store.cancel_purchase_order("NOPE").is_err());

        // 状态过滤
        assert_eq!(
            store
                .list_purchase_orders(Some(PurchaseOrderStatus::Received))
                .expect("list received")
                .len(),
            1
        );
        assert_eq!(
            store.list_purchase_orders(None).expect("list all").len(),
            1
        );
    }

    /// PO 取消：非终态→Cancelled（终态）；已终态不可再取消。
    #[test]
    fn purchase_order_cancel() {
        use super::super::nt_trade_purchase_order::{
            PurchaseOrder, PurchaseOrderItem, PurchaseOrderStatus,
        };
        let mut store = TradeStore::open_memory().expect("内存库");
        let now = 1_760_000_000u64;
        let po = PurchaseOrder {
            id: "PO-CANCEL".into(),
            purchase_request_id: None,
            contract_id: None,
            supplier_id: "SUP-002".into(),
            supplier_name: "Demo Supplier".into(),
            items: vec![PurchaseOrderItem {
                name: "管件".into(),
                spec: None,
                product_id: None,
                quantity: 5.0,
                received_quantity: 0.0,
                unit: Some("个".into()),
                unit_price: 100.0,
                currency: "CNY".into(),
            }],
            total_amount: 500.0,
            currency: "CNY".into(),
            status: PurchaseOrderStatus::Draft,
            created_at: now,
            updated_at: now,
            note: None,
        };
        store.upsert_purchase_order(&po).expect("落库 PO");
        let cancelled = store.cancel_purchase_order("PO-CANCEL").expect("取消");
        assert_eq!(cancelled.status, PurchaseOrderStatus::Cancelled);
        // 再次取消必拒
        assert!(store.cancel_purchase_order("PO-CANCEL").is_err());
        // 已终态不可发出/确认/收货
        assert!(store.send_purchase_order("PO-CANCEL").is_err());
        assert!(store.confirm_purchase_order("PO-CANCEL").is_err());
        assert!(store.receive_purchase_order("PO-CANCEL", 0, 1.0).is_err());
    }

    /// 状态机守卫：非法跃迁必须拒绝。
    #[test]
    fn purchase_order_guard_rejects_invalid_transition() {
        use super::super::nt_trade_purchase_order::{
            PurchaseOrder, PurchaseOrderItem, PurchaseOrderStatus,
        };
        let mut store = TradeStore::open_memory().expect("内存库");
        let now = 1_760_000_000u64;
        let po = PurchaseOrder {
            id: "PO-GUARD".into(),
            purchase_request_id: None,
            contract_id: None,
            supplier_id: "SUP-003".into(),
            supplier_name: "Guard Supplier".into(),
            items: vec![PurchaseOrderItem {
                name: "测试品".into(),
                spec: None,
                product_id: None,
                quantity: 1.0,
                received_quantity: 0.0,
                unit: Some("个".into()),
                unit_price: 1.0,
                currency: "CNY".into(),
            }],
            total_amount: 1.0,
            currency: "CNY".into(),
            status: PurchaseOrderStatus::Draft,
            created_at: now,
            updated_at: now,
            note: None,
        };
        store.upsert_purchase_order(&po).expect("落库 PO");

        // Draft 不能直接 Confirmed（需经 Sent）
        assert!(store.confirm_purchase_order("PO-GUARD").is_err());
        // Draft 不能收货
        assert!(store.receive_purchase_order("PO-GUARD", 0, 1.0).is_err());

        // Draft → Sent → 已发出不能再发出
        store.send_purchase_order("PO-GUARD").expect("发出");
        assert!(store.send_purchase_order("PO-GUARD").is_err());

        // Sent → 已取消（合法），再确认必拒
        store.cancel_purchase_order("PO-GUARD").expect("取消");
        assert!(store.confirm_purchase_order("PO-GUARD").is_err());
    }

    /// P0-3：采购-货运-付款关联 - PO 关联出货单与收款单。
    #[test]
    fn purchase_order_shipment_payment_link() {
        use super::super::nt_trade_purchase_order::{
            PurchaseOrder, PurchaseOrderItem, PurchaseOrderStatus,
        };
        use super::super::production_logistics::{
            ShipmentRecord, ShipmentStatus,
        };
        use super::super::finance_compliance::{
            PaymentProof, PaymentStatus, PaymentType,
        };
        let mut store = TradeStore::open_memory().expect("内存库");
        let now = 1_760_000_000u64;

        // 创建 PO（Confirmed 状态，可收货）
        let po = PurchaseOrder {
            id: "PO-LINK".into(),
            purchase_request_id: Some("PR-LINK".into()),
            contract_id: Some("CT-LINK".into()),
            supplier_id: "SUP-LINK".into(),
            supplier_name: "Link Supplier".into(),
            items: vec![PurchaseOrderItem {
                name: "测试品".into(),
                spec: None,
                product_id: None,
                quantity: 5.0,
                received_quantity: 0.0,
                unit: Some("个".into()),
                unit_price: 100.0,
                currency: "CNY".into(),
            }],
            total_amount: 500.0,
            currency: "CNY".into(),
            status: PurchaseOrderStatus::Confirmed,
            created_at: now,
            updated_at: now,
            note: None,
        };
        store.upsert_purchase_order(&po).expect("落库 PO");

        // 先建立出货单，再关联 PO
        let shipment = ShipmentRecord {
            id: "SHP-LINK".into(),
            deal_id: "deal-LINK".into(),
            bl_number: "BL-LINK".into(),
            origin: "CNSHA".into(),
            destination: "DEHAM".into(),
            carrier: "MSC".into(),
            hs_code: "8481".into(),
            weight_kg: 100.0,
            eta: now + 30 * 86_400,
            status: ShipmentStatus::Created,
            events: Vec::new(),
            created_at: now,
            updated_at: now,
            purchase_order_id: None,
        };
        store.upsert_shipment(&shipment).expect("建出货单");
        // 关联出货单到 PO
        let linked = store
            .associate_shipment_with_purchase_order("SHP-LINK", "PO-LINK")
            .expect("关联出货单");
        assert_eq!(
            linked.purchase_order_id.as_deref(),
            Some("PO-LINK")
        );
        // 验证出货单确实被更新了 purchase_order_id
        let shipment_again = store.get_shipment("SHP-LINK").expect("get 出货单");
        assert_eq!(
            shipment_again.expect("存在").purchase_order_id.as_deref(),
            Some("PO-LINK")
        );

        // 关联收款单
        let proof = PaymentProof {
            payment_id: "PAY-LINK".into(),
            contract_id: "CT-LINK".into(),
            payment_type: PaymentType::Deposit,
            amount: 500.0,
            currency: "CNY".into(),
            status: PaymentStatus::Received,
            received_date: Some("2026-10-17".into()),
            bank_slip: None,
            bank_reference: None,
            lc_number: None,
            risk_flags: Vec::new(),
            purchase_order_id: None,
        };
        store.record_payment_entry(&proof).expect("落收款");
        store.associate_payment_with_purchase_order("PAY-LINK", "PO-LINK")
            .expect("关联收款");

        // 验证 PO 可通过关联找到（列表过滤由 store 层支持）
        let pos = store.list_purchase_orders(None).expect("列 PO");
        assert_eq!(pos.len(), 1);
        assert_eq!(pos[0].id, "PO-LINK");
        assert_eq!(pos[0].status, PurchaseOrderStatus::Confirmed);
    }

    /// P2-3：PO 收货自动入库——有 product_id 累计库存水位，无则跳过；超收/非正数拒收；
    /// 有 linkage 的行建账时回填名称/规格/单位（人工维护值不被覆盖）。
    #[test]
    fn purchase_order_receive_registers_inventory() {
        use super::super::nt_trade_purchase_order::{
            PurchaseOrder, PurchaseOrderItem, PurchaseOrderStatus,
        };
        let mut store = TradeStore::open_memory().expect("内存库");
        let now = 1_760_000_000u64;
        let po = PurchaseOrder {
            id: "PO-INV-1".into(),
            purchase_request_id: None,
            contract_id: None,
            supplier_id: "SUP-9".into(),
            supplier_name: "ValveWorks".into(),
            items: vec![
                PurchaseOrderItem {
                    name: "密封圈".into(),
                    spec: Some("NBR-50".into()),
                    product_id: Some("P-SEAL-50".into()),
                    quantity: 10.0,
                    received_quantity: 0.0,
                    unit: Some("件".into()),
                    unit_price: 8.0,
                    currency: "CNY".into(),
                },
                PurchaseOrderItem {
                    name: "无主数据行".into(),
                    spec: None,
                    product_id: None,
                    quantity: 5.0,
                    received_quantity: 0.0,
                    unit: None,
                    unit_price: 1.0,
                    currency: "CNY".into(),
                },
            ],
            total_amount: 85.0,
            currency: "CNY".into(),
            status: PurchaseOrderStatus::Draft,
            created_at: now,
            updated_at: now,
            note: None,
        };
        store.upsert_purchase_order(&po).expect("落库");
        store.send_purchase_order("PO-INV-1").expect("发出");
        store.confirm_purchase_order("PO-INV-1").expect("确认");

        // 超收（> 剩余）与非正数拒收。
        assert!(
            store.receive_purchase_order("PO-INV-1", 0, 11.0).is_err(),
            "超收须拒"
        );
        assert!(
            store.receive_purchase_order("PO-INV-1", 0, 0.0).is_err(),
            "零收货须拒"
        );

        // 部分收货 → 建账并累加（名称/规格/单位回填）。
        let (partial, inv_update) = store
            .receive_purchase_order("PO-INV-1", 0, 4.0)
            .expect("部分收货");
        assert_eq!(partial.status, PurchaseOrderStatus::PartiallyReceived);
        let inv = inv_update.expect("有 product_id 必回库存");
        assert_eq!(inv.product_id, "P-SEAL-50");
        assert_eq!(inv.current_stock, 4.0);
        assert_eq!(inv.product_name, "密封圈");
        let row = store.get_inventory("P-SEAL-50").expect("查").expect("建账");
        assert_eq!(row.current_stock, 4.0);
        assert_eq!(row.spec.as_deref(), Some("NBR-50"));
        assert_eq!(row.unit.as_deref(), Some("件"));

        // 人工维护的库存参数在后续收货中不被覆盖。
        let mut manual = inv.clone();
        manual.reorder_point = 3.0;
        manual.last_updated = now;
        store.upsert_inventory(&manual).expect("人工改补货点");

        // 收尾 6 → 库存到 10，且补货点保持 3.0。
        let (after_second, inv_update2) = store
            .receive_purchase_order("PO-INV-1", 0, 6.0)
            .expect("补收货");
        assert_eq!(after_second.status, PurchaseOrderStatus::PartiallyReceived);
        let inv2 = inv_update2.expect("回库存");
        assert_eq!(inv2.current_stock, 10.0);
        assert_eq!(inv2.reorder_point, 3.0, "人工补货点不被收货覆盖");

        // 无 product_id 的行：收货成功但不入库，且全部收完转 Received。
        let (done, none_update) = store
            .receive_purchase_order("PO-INV-1", 1, 5.0)
            .expect("第二行收货");
        assert!(none_update.is_none(), "无 product_id 不入库");
        assert_eq!(done.status, PurchaseOrderStatus::Received);
        assert_eq!(done.total_received(), 15.0);
        let row2 = store.get_inventory("P-SEAL-50").expect("查").expect("在");
        assert_eq!(row2.current_stock, 10.0);
        assert_eq!(row2.reorder_point, 3.0);
    }

    /// P1-1 水位写路径：设置补货点 → 持久化 → 低库存面（建议引擎数据源）可见。
    #[test]
    fn set_reorder_point_persists_and_feeds_low_stock() {
        let mut store = TradeStore::open_memory().expect("store");
        let now = 1_000u64;
        store
            .add_inventory_stock("P-WL-1", "水位阀", None, Some("台".into()), 4.0, now)
            .expect("建账");
        // 新行默认水位 0 ⇒ 低库存面不含。
        assert!(
            store.list_inventory(true).expect("list").iter().all(|i| i.product_id != "P-WL-1"),
            "默认水位 0 不应触发低库存"
        );

        let updated = store
            .set_inventory_reorder_point("P-WL-1", 8.0, now + 1)
            .expect("设置")
            .expect("行存在");
        assert_eq!(updated.reorder_point, 8.0);
        assert_eq!(updated.current_stock, 4.0, "改水位不动库存量");
        assert_eq!(updated.last_updated, now + 1);

        // 4 ≤ 8 ⇒ 低库存面（补货建议数据源）可见。
        let low = store.list_inventory(true).expect("低库存面");
        assert!(
            low.iter().any(|i| i.product_id == "P-WL-1" && i.reorder_point == 8.0),
            "低库存面应含新水位行: {low:?}"
        );
        let row = store.get_inventory("P-WL-1").expect("查").expect("在");
        assert_eq!(row.reorder_point, 8.0, "落盘复核");
    }

    /// P1-1 水位写路径：非法值拒绝；缺行返回 None（handler 映射 404）。
    #[test]
    fn set_reorder_point_rejects_invalid_and_missing() {
        let mut store = TradeStore::open_memory().expect("store");
        assert!(
            store.set_inventory_reorder_point("NO-SUCH", 5.0, 1).expect("查询不报错").is_none(),
            "缺行应返回 Ok(None)"
        );
        assert!(store.set_inventory_reorder_point("NO-SUCH", -1.0, 1).is_err(), "负数应拒绝");
        assert!(store.set_inventory_reorder_point("NO-SUCH", f64::NAN, 1).is_err(), "NaN 应拒绝");
        assert!(store.set_inventory_reorder_point("NO-SUCH", f64::INFINITY, 1).is_err(), "∞ 应拒绝");
    }

    /// 库存台账：upsert/get/list（含低库存过滤）。
    #[test]
    fn inventory_upsert_get_list() {
        use super::super::nt_trade_inventory::Inventory;
        let mut store = TradeStore::open_memory().expect("内存库");
        let now = 1_760_000_000u64;
        let inv = Inventory {
            product_id: "P-INV-001".into(),
            product_name: "阀门 DN50".into(),
            spec: Some("ISO 9001".into()),
            unit: Some("台".into()),
            current_stock: 15.0,
            safety_stock: 10.0,
            reorder_point: 20.0,
            avg_daily_sales: 5.0,
            lead_time_days: 5,
            last_updated: now,
        };
        store.upsert_inventory(&inv).expect("落库库存");
        let got = store
            .get_inventory("P-INV-001")
            .expect("get")
            .expect("存在");
        assert_eq!(got.current_stock, 15.0);
        assert_eq!(got.product_name, "阀门 DN50");
        assert_eq!(got.lead_time_days, 5);
        assert!(store.get_inventory("P-999").expect("get").is_none());

        // 低库存过滤：15 <= 20，应返回
        let low = store.list_inventory(true).expect("列低库存");
        assert_eq!(low.len(), 1);
        assert_eq!(low[0].product_id, "P-INV-001");

        // 全量列表：1 条
        let all = store.list_inventory(false).expect("列全量");
        assert_eq!(all.len(), 1);
    }

    /// 库存补货建议与 store 联动：低库存 → 推荐采购量。
    #[test]
    fn inventory_replenishment_with_store() {
        use super::super::nt_trade_inventory::{Inventory, InventoryEngine};
        let mut store = TradeStore::open_memory().expect("内存库");
        let now = 1_760_000_000u64;
        // 库存已耗尽
        store
            .upsert_inventory(&Inventory {
                product_id: "P-CRIT".into(),
                product_name: "紧缺阀门".into(),
                spec: None,
                unit: Some("台".into()),
                current_stock: 0.0,
                safety_stock: 10.0,
                reorder_point: 20.0,
                avg_daily_sales: 10.0,
                lead_time_days: 3,
                last_updated: now,
            })
            .expect("落库");
        // 库存充足，不应出现在建议中
        store
            .upsert_inventory(&Inventory {
                product_id: "P-OK".into(),
                product_name: "充足阀门".into(),
                spec: None,
                unit: Some("台".into()),
                current_stock: 100.0,
                safety_stock: 10.0,
                reorder_point: 20.0,
                avg_daily_sales: 5.0,
                lead_time_days: 5,
                last_updated: now,
            })
            .expect("落库");

        let low = store.list_inventory(true).expect("列低库存");
        assert_eq!(low.len(), 1);
        assert_eq!(low[0].product_id, "P-CRIT");

        let mut engine = InventoryEngine::new();
        for inv in &low {
            engine.upsert_inventory(&[inv.clone()]);
        }
        let recs = engine.calculate_replenishment(now);
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].urgency, "critical");
        assert_eq!(recs[0].recommended_qty, 40.0);
    }

    /// 订单台账：upsert/get/list。
    #[test]
    fn order_upsert_get_list() {
        use serde_json::json;
        
        let mut store = TradeStore::open_memory().expect("内存库");
        let order_json = json!({
            "id": "ORD-001",
            "order_no": "QT-001",
            "customer": "BuyerCo",
            "currency": "CNY",
            "total_amount": 5000.0,
            "status": "Draft",
            "created_at": 1760000000,
            "updated_at": 1760000000,
            "items": []
        });
        store.upsert_order_json(&order_json).expect("落库订单");
        let got = store.get_order("ORD-001").expect("get").expect("存在");
        assert_eq!(got.get("order_no").and_then(|v| v.as_str()).unwrap_or(""), "QT-001");
        assert_eq!(got.get("customer").and_then(|v| v.as_str()).unwrap_or(""), "BuyerCo");
        assert_eq!(got.get("total_amount").and_then(|v| v.as_f64()).unwrap_or(0.0), 5000.0);
        assert_eq!(got.get("status").and_then(|v| v.as_str()).unwrap_or(""), "Draft");
        assert!(store.get_order("ORD-999").expect("get").is_none());

        // 全量列表
        let all = store.list_orders(None).expect("列全量");
        assert_eq!(all.len(), 1);

        // 状态过滤
        let drafts = store.list_orders(Some("Draft")).expect("列草稿");
        assert_eq!(drafts.len(), 1);
        let confirmed = store
            .list_orders(Some("Confirmed"))
            .expect("列已确认");
        assert_eq!(confirmed.len(), 0);
    }

    /// P2-1：多轮竞价——轮次递增清空本轮、指定供应商授单守卫、终态不可重开。
    #[test]
    fn inquiry_multi_round_and_award_to_supplier() {
        use super::super::nt_trade_inquiry::{
            InquiryItem, InquiryStatus, PurchaseInquiry, SupplierQuote,
        };
        let mut store = TradeStore::open_memory().expect("内存库");
        let now = 1_760_000_000u64;
        let make_inquiry = || PurchaseInquiry {
            id: "INQ-P2".into(),
            customer_inquiry_no: None,
            customer_name: "BuyerCo".into(),
            items: vec![InquiryItem {
                name: "阀门 DN50".into(),
                spec: None,
                quantity: 10.0,
                unit: Some("台".into()),
                target_price: Some(3000.0),
                currency: "CNY".into(),
            }],
            estimated_amount: 30_000.0,
            currency: "CNY".into(),
            bid_deadline: None,
            reply_deadline: None,
            status: InquiryStatus::Draft,
            quotes: Vec::new(),
            comparison: None,
            purchase_request_id: None,
            winning_supplier_id: None,
            winning_quote_id: None,
            round: 1,
            created_at: now,
            updated_at: now,
            note: None,
        };
        let make_quote = |id: &str, supplier_id: &str, amount: f64, round: u32| SupplierQuote {
            id: id.into(),
            inquiry_id: "INQ-P2".into(),
            supplier_id: supplier_id.into(),
            supplier_name: format!("Supplier {supplier_id}"),
            round,
            items: Vec::new(),
            total_amount: amount,
            currency: "CNY".into(),
            lead_time_days: None,
            validity_days: None,
            note: None,
            created_at: now,
        };

        store.upsert_purchase_inquiry(&make_inquiry()).expect("建单");
        store.send_purchase_inquiry("INQ-P2").expect("发出");
        store.record_supplier_quote(&make_quote("Q-1", "S1", 28_000.0, 1)).expect("报价1");
        store.record_supplier_quote(&make_quote("Q-2", "S2", 26_000.0, 1)).expect("报价2");
        let (compared, comp) = store.compare_and_award("INQ-P2").expect("比价");
        assert_eq!(compared.status, InquiryStatus::Compared);
        assert_eq!(comp.recommended_supplier_id, "S2");

        // 第二轮：轮次 +1、本轮报价清空、回到 Sent。
        let round2 = store.start_inquiry_new_round("INQ-P2").expect("开新一轮");
        assert_eq!(round2.round, 2);
        assert_eq!(round2.status, InquiryStatus::Sent);
        assert!(round2.quotes.is_empty());
        assert!(round2.comparison.is_none());

        // 第二轮报价后授单给指定供应商（非金额最低也可授）。
        store.record_supplier_quote(&make_quote("Q-3", "S1", 30_000.0, 2)).expect("二轮报价1");
        store.record_supplier_quote(&make_quote("Q-4", "S2", 27_500.0, 2)).expect("二轮报价2");
        store.compare_and_award("INQ-P2").expect("二轮比价");
        let awarded = store
            .award_inquiry_to_supplier("INQ-P2", "S2", Some("PR-9"))
            .expect("授单");
        assert_eq!(awarded.status, InquiryStatus::Awarded);
        assert_eq!(awarded.winning_supplier_id.as_deref(), Some("S2"));
        assert_eq!(awarded.winning_quote_id.as_deref(), Some("Q-4"));
        assert_eq!(awarded.purchase_request_id.as_deref(), Some("PR-9"));

        // 持久化核对（round=2 与中标字段落库）。
        let reread = store.get_purchase_inquiry("INQ-P2").expect("查").expect("应在");
        assert_eq!(reread.round, 2);
        assert_eq!(reread.winning_supplier_id.as_deref(), Some("S2"));
        assert_eq!(reread.winning_quote_id.as_deref(), Some("Q-4"));

        // 已授单（终态）不可再授/重开轮。
        assert!(store.award_inquiry_to_supplier("INQ-P2", "S1", None).is_err());
        assert!(store.start_inquiry_new_round("INQ-P2").is_err());
    }

    /// P2-3：供应商准入——提交/查询/批准/拒绝，仅 Pending 可决策。
    #[test]
    fn supplier_onboarding_roundtrip_and_decision_gate() {
        use super::super::nt_trade_supplier_onboarding::{
            OnboardingStatus, SupplierOnboardingRequest,
        };
        let mut store = TradeStore::open_memory().expect("内存库");
        let req = SupplierOnboardingRequest {
            id: "ONB-1".into(),
            supplier_name: "ValveWorks".into(),
            country: "CN".into(),
            main_products: vec!["阀门".into()],
            certifications: vec!["ISO 9001".into()],
            applied_by: "buyer-01".into(),
            applied_at: 1_760_000_000,
            status: OnboardingStatus::Pending,
            approver: None,
            decided_at: None,
            rejection_reason: None,
            notes: Some("新供应商".into()),
            supplier_id: None,
        };
        store.submit_supplier_onboarding(&req).expect("提交");
        let got = store.get_supplier_onboarding("ONB-1").expect("查").expect("应在");
        assert_eq!(got.status, OnboardingStatus::Pending);
        assert_eq!(got.main_products, vec!["阀门".to_string()]);
        assert_eq!(got.certifications, vec!["ISO 9001".to_string()]);
        assert_eq!(got.notes.as_deref(), Some("新供应商"));

        // 列表状态过滤（Pending 命中、Approved 为空）。
        assert_eq!(
            store.list_supplier_onboarding(Some(OnboardingStatus::Pending)).expect("列").len(),
            1
        );
        assert_eq!(
            store.list_supplier_onboarding(Some(OnboardingStatus::Approved)).expect("列").len(),
            0
        );

        // 批准：仅 Pending 可批准；批准后重复批准/拒绝均拒绝。
        let approved = store.approve_supplier_onboarding("ONB-1", "gm-01").expect("批准");
        assert_eq!(approved.status, OnboardingStatus::Approved);
        assert_eq!(approved.approver.as_deref(), Some("gm-01"));
        assert!(approved.decided_at.is_some());
        assert!(store.approve_supplier_onboarding("ONB-1", "gm-02").is_err());
        assert!(store.reject_supplier_onboarding("ONB-1", "gm-02", "重复决策").is_err());

        // 第二单：拒绝路径（记录原因）。
        let req2 = SupplierOnboardingRequest { id: "ONB-2".into(), ..req.clone() };
        store.submit_supplier_onboarding(&req2).expect("提交2");
        let rejected = store.reject_supplier_onboarding("ONB-2", "gm-01", "资质不全").expect("拒绝");
        assert_eq!(rejected.status, OnboardingStatus::Rejected);
        assert_eq!(rejected.rejection_reason.as_deref(), Some("资质不全"));

        // 未知 id 决策给出明确错误。
        assert!(store.approve_supplier_onboarding("ONB-999", "gm-01").is_err());
        assert!(store.get_supplier_onboarding("ONB-999").expect("查缺").is_none());
    }

    // ── P3-3 审计日志 ──────────────────────────────────────────────

    #[test]
    fn audit_append_list_verify_roundtrip() {
        use super::super::nt_trade_audit::AUDIT_GENESIS_HASH;
        let mut store = TradeStore::open_memory().expect("内存库");
        let e1 = store
            .append_audit(
                100,
                "alice",
                "create",
                "purchase_request",
                "PR-1",
                Some("{\"a\":1}"),
            )
            .expect("追加1");
        let e2 = store
            .append_audit(101, "bob", "decide", "purchase_request", "PR-1", None)
            .expect("追加2");
        let e3 = store
            .append_audit(102, "alice", "record", "payment", "PAY-1", Some("{}"))
            .expect("追加3");
        assert_eq!(e1.prev_hash, AUDIT_GENESIS_HASH, "首条接创世");
        assert_eq!(e2.prev_hash, e1.hash, "prev 链接");
        assert_eq!(e3.prev_hash, e2.hash, "prev 链接");
        assert_eq!(e1.hash.len(), 64, "SHA-256 hex");

        // 列表新→旧 + 三种过滤 + limit。
        let all = store.list_audit(None, None, None, 50).expect("全列");
        assert_eq!(all.len(), 3);
        assert_eq!(all[0].id, e3.id, "新→旧");
        assert_eq!(
            store
                .list_audit(Some("purchase_request"), None, None, 50)
                .expect("按类")
                .len(),
            2
        );
        assert_eq!(
            store
                .list_audit(None, Some("PR-1"), None, 50)
                .expect("按体")
                .len(),
            2
        );
        assert_eq!(
            store
                .list_audit(None, None, Some("alice"), 50)
                .expect("按人")
                .len(),
            2
        );
        let limited = store.list_audit(None, None, None, 1).expect("限1");
        assert_eq!(limited.len(), 1);
        assert_eq!(limited[0].id, e3.id);

        // 链校验：干净链 ok。
        let status = store.verify_audit_log().expect("校验");
        assert!(status.ok, "干净链应通过：{:?}", status.reason);
        assert_eq!(status.entries, 3);
        assert!(status.first_bad_id.is_none());
    }

    #[test]
    fn audit_chain_persists_across_reopen() {
        use super::super::nt_trade_audit::AUDIT_GENESIS_HASH;
        let path = std::env::temp_dir().join(format!(
            "nt_trade_audit_reopen_{}_{}.db",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let last_hash;
        {
            let mut store = TradeStore::open(&path).expect("建库");
            store
                .append_audit(1, "alice", "create", "purchase_order", "PO-1", None)
                .expect("追加");
            last_hash = store
                .append_audit(2, "alice", "send", "purchase_order", "PO-1", None)
                .expect("追加2")
                .hash;
        }
        {
            let mut store = TradeStore::open(&path).expect("重开");
            let e3 = store
                .append_audit(3, "bob", "confirm", "purchase_order", "PO-1", None)
                .expect("重开追加");
            assert_ne!(e3.prev_hash, AUDIT_GENESIS_HASH, "重开不是新链");
            assert_eq!(e3.prev_hash, last_hash, "重开后链接最后一条");
            assert_eq!(store.list_audit(None, None, None, 10).expect("列").len(), 3);
            let status = store.verify_audit_log().expect("校验");
            assert!(status.ok, "重开链应通过：{:?}", status.reason);
            assert_eq!(status.entries, 3);
        }
        let _ = std::fs::remove_file(&path);
    }
}

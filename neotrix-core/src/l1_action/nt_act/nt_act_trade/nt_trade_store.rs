//! TradeStore — 贸易域 SQLite 持久化（SIM-67 框架）。
//!
//! 同目录 `sqlite_knowledge_base.rs` 同形：rusqlite 直连 + `open_in_memory`
//! 测试形 + `CREATE TABLE IF NOT EXISTS`。索引列强类型建模（可查），
//! 整档另存 JSON（`profile_json` / `deal_json`，容错未来字段）。
//!
//! ⛔ 本轮无生产消费者（R-P79-PENDING，见 SIM-67 tripwire）：引擎仍走内存，
//! 网关不直连（core→neobot 单向墙）。兑现点 = SIM-68（`nt_io_web` 读挂载）。

#![forbid(unsafe_code)]

use rusqlite::{params, Connection};
use std::path::Path;

use super::nt_trade_crm::{CustomerProfile, CustomerStatus};
use super::nt_trade_pipeline::Deal;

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
    conn: Connection,
}

impl TradeStore {
    /// 打开文件库（不存在即建，幂等建表）。
    pub fn open(path: &Path) -> Result<Self, String> {
        let conn = Connection::open(path).map_err(|e| format!("open trade db: {e}"))?;
        let store = Self { conn };
        store.migrate()?;
        Ok(store)
    }

    /// 打开内存库（测试形；与 `sqlite_knowledge_base` 同律）。
    pub fn open_memory() -> Result<Self, String> {
        let conn = Connection::open_in_memory().map_err(|e| format!("open memory db: {e}"))?;
        let store = Self { conn };
        store.migrate()?;
        Ok(store)
    }

    fn migrate(&self) -> Result<(), String> {
        self.conn
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS trade_customers (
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
                CREATE INDEX IF NOT EXISTS idx_deals_stage ON trade_deals(stage);",
            )
            .map_err(|e| format!("migrate trade db: {e}"))?;
        Ok(())
    }

    /// 新增或全量覆盖客户档（以 `profile_json` 为准，索引列同步）。
    pub fn upsert_customer(&self, profile: &CustomerProfile) -> Result<(), String> {
        let grade = serde_json::to_string(&profile.grade).map_err(|e| format!("grade: {e}"))?;
        let status = serde_json::to_string(&profile.status).map_err(|e| format!("status: {e}"))?;
        let source = serde_json::to_string(&profile.source).map_err(|e| format!("source: {e}"))?;
        let doc = serde_json::to_string(profile).map_err(|e| format!("profile: {e}"))?;
        self.conn
            .execute(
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
    pub fn get_customer(&self, id: &str) -> Result<Option<CustomerProfile>, String> {
        let mut stmt = self
            .conn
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
        &self,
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
        let mut stmt = self
            .conn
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
        &self,
        company_name: &str,
        country: &str,
    ) -> Result<Vec<CustomerProfile>, String> {
        let mut stmt = self
            .conn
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
    pub fn upsert_deal(&self, deal: &Deal) -> Result<(), String> {
        let stage = serde_json::to_string(&deal.stage).map_err(|e| format!("stage: {e}"))?;
        let doc = serde_json::to_string(deal).map_err(|e| format!("deal: {e}"))?;
        self.conn
            .execute(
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
    pub fn list_deals(&self, customer_id: Option<&str>) -> Result<Vec<Deal>, String> {
        let mut stmt = self
            .conn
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
        let store = TradeStore::open_memory().expect("内存库");
        assert!(store.get_customer("NOPE").expect("查无行").is_none());
        let mut engine = TradeCrmEngine::new();
        let profile = seed_customer(&mut engine);
        store.upsert_customer(&profile).expect("落库");
        let back = store
            .get_customer(&profile.id)
            .expect("回查")
            .expect("应在");
        assert_eq!(back.id, profile.id);
        assert_eq!(back.company.name, "Acme Corp");
        assert_eq!(back.total_revenue, profile.total_revenue);
        // 覆盖写：改名后重落，读回即新值。
        let mut updated = profile.clone();
        updated.company.name = "Acme Renamed".into();
        store.upsert_customer(&updated).expect("覆盖");
        let back2 = store
            .get_customer(&profile.id)
            .expect("回查")
            .expect("应在");
        assert_eq!(back2.company.name, "Acme Renamed");
    }

    #[test]
    fn query_filters_and_duplicates() {
        let store = TradeStore::open_memory().expect("内存库");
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
        let store = TradeStore::open_memory().expect("内存库");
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
}

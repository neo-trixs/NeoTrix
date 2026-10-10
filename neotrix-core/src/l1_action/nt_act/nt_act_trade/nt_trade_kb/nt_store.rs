//! 知识库存储层 — SQLite (结构化优先, 检索即溯源)
//!
//! 检索策略 (**为什么不是 RAG**):
//! 价格表是**结构化目录**, 不是散文。对 6440 行 × 76 列的规格/价格表做
//! 向量检索, 模型要么把 DN50 的价报成 DN65 的, 要么直接编一个数。
//! 2026 年的共识做法是: 结构化抽取 → 归一化 schema → **混合检索**
//! (精确 SQL 过滤 + FTS 关键词), 且答案必须带出处。
//!
//! 本模块因此把三条路分开:
//! - [`TradeKbStore::lookup_price`]   — 精确规格取价 (SQL, 确定性, 带溯源)
//! - [`TradeKbStore::search_text`]    — 文本/型号关键词 (FTS5 trigram, 支持中文)
//! - [`TradeKbStore::search_assets`]  — 图文/视频/表格资产定位 (结构化过滤)

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::nt_error::{TradeKbError, TradeKbResult};
use super::nt_schema::{SCHEMA_DDL, SCHEMA_VERSION};
use super::nt_stages;

/// 稳定 ID: 内容寻址。前 16 hex, 够短且碰撞概率可忽略。
pub fn stable_id(prefix: &str, parts: &[&str]) -> String {
    let mut h = Sha256::new();
    h.update(prefix.as_bytes());
    for p in parts {
        // 分隔符防拼接歧义: ("ab","c") vs ("a","bc") 必须不同
        h.update([0u8]);
        h.update(p.as_bytes());
    }
    let out = h.finalize();
    let hex: String = out.iter().take(8).map(|b| format!("{b:02x}")).collect();
    format!("{prefix}_{hex}")
}

/// 供应商 slug: 中文名 → 稳定 ASCII 安全的 id (仍可读, 便于排查)
pub fn supplier_slug(name: &str) -> String {
    let trimmed = name.trim();
    let mut slug: String = trimmed
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    // 折叠连续分隔符 ("hebei  yibao" → "hebei-yibao")
    while slug.contains("--") {
        slug = slug.replace("--", "-");
    }
    let slug = slug.trim_matches('-').to_string();
    if slug.is_empty() {
        stable_id("sup", &[trimmed])
    } else {
        slug
    }
}

/// 宽松数值解析 (与 nt_file_ability 合并引擎同口径: 千分位/货币符/单位后缀)。
/// 解析不出来返回 None —— 宁可 `value IS NULL`, 也不猜。
pub fn parse_number(raw: &str) -> Option<f64> {
    let t = raw
        .replace([',', '￥', '¥', '$', ' ', '　'], "")
        .replace('−', "-");
    let body: String = t
        .chars()
        .take_while(|c| {
            c.is_ascii_digit() || *c == '.' || *c == '-' || *c == '+' || *c == 'e' || *c == 'E'
        })
        .collect();
    if body.is_empty() {
        return None;
    }
    body.parse::<f64>().ok()
}

// ============================================================
// 查询结果类型 — 全部强制携带溯源
// ============================================================

/// 一次价格命中的完整出处。Agent 回给用户时必须带上 `source_file`。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PriceHit {
    pub variant_id: String,
    pub category: String,
    pub subcategory: String,
    pub model: String,
    pub dn: String,
    pub pn: String,
    pub weight_kg: Option<f64>,
    pub supplier: String,
    pub grade: String,
    pub price_kind: String,
    pub value: Option<f64>,
    pub raw_text: String,
    pub as_of: String,
    pub source_file: String,
    pub source_row: i64,
}

impl PriceHit {
    /// 可直接回给业务员的溯源串 (人可读, 非结构化)。
    pub fn cite(&self) -> String {
        format!(
            "{} {} {}/{} · {} {} · 依据 {}(第{}行, {}版)",
            self.category,
            self.model,
            self.dn,
            self.pn,
            self.supplier,
            self.price_kind,
            self.source_file,
            self.source_row,
            self.as_of
        )
    }
}

/// 规格过滤条件 (全部精确匹配, 允许 None = 不限)。
#[derive(Debug, Clone, Default)]
pub struct SpecQuery {
    pub model: Option<String>,
    pub subcategory: Option<String>,
    pub dn: Option<String>,
    pub pn: Option<String>,
    pub supplier: Option<String>,
    pub price_kind: Option<String>,
    pub as_of: Option<String>,
    pub limit: Option<u32>,
}

/// 资产检索结果 (图文/视频/表格定位)。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct AssetHit {
    pub asset_id: String,
    pub rel_path: String,
    pub file_name: String,
    pub kind: String,
    pub domain: String,
    pub topic: String,
    pub trade_stage: String,
    pub size_bytes: i64,
}

/// 客户检索条件 (全部精确匹配, 除 `keyword` 走 LIKE)。
#[derive(Debug, Clone, Default)]
pub struct CustomerQuery {
    pub name: Option<String>,
    pub country: Option<String>,
    pub grade: Option<String>,
    pub salesman: Option<String>,
    pub source: Option<String>,
    /// 对 `name` / `activity` 做子串匹配 (询盘 RFQ 原文也在此列)。
    pub keyword: Option<String>,
    pub limit: Option<u32>,
}

/// 一条客户命中。`activity` 是最近活动原文 —— **内含询盘/RFQ 文本**, 是获客线索。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct CustomerHit {
    pub customer_id: String,
    pub code: String,
    pub name: String,
    pub grade: String,
    pub country: String,
    pub source: String,
    pub salesman: String,
    pub flow_step: String,
    pub activity: String,
    pub activity_type: String,
    pub last_follow_at: Option<i64>,
}

/// 合同检索条件。
///
/// ⚠️ `Default` 是**手写**的, 不用派生: 派生 `Default` 会把 `exclude_suspect`
/// 设成 `false` (= 放行离群金额), 与「默认必须挡掉解析串味金额」的语义**相反**。
/// 2026-10-10 回归测试正是这么抓到这个坑的。
#[derive(Debug, Clone)]
pub struct ContractQuery {
    pub country: Option<String>,
    pub customer: Option<String>,
    pub order_no: Option<String>,
    pub contract_no: Option<String>,
    pub salesperson: Option<String>,
    /// 只回可信金额 (**默认 true**)。⚠️ 离群金额见 `amount_suspect`。
    pub exclude_suspect: bool,
    pub limit: Option<u32>,
}

impl Default for ContractQuery {
    fn default() -> Self {
        Self {
            country: None,
            customer: None,
            order_no: None,
            contract_no: None,
            salesperson: None,
            exclude_suspect: true,
            limit: None,
        }
    }
}

/// 一条合同命中。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ContractHit {
    pub contract_id: String,
    pub contract_no: String,
    pub order_no: String,
    pub customer: String,
    pub country: String,
    pub salesperson: String,
    pub contract_date: String,
    pub total_amount: Option<f64>,
    pub total_qty: Option<f64>,
    pub qty_unit: String,
    pub payment_terms: String,
    /// 非空 = 该行 `total_amount` 不可信 (解析串味), 聚合时必须过滤。
    pub amount_suspect: String,
    pub source_file: String,
    pub source_path: String,
}

// ============================================================
// Store
// ============================================================

/// 外贸知识库存储。
pub struct TradeKbStore {
    conn: Connection,
}

impl TradeKbStore {
    /// 打开 (不存在则创建) 并初始化 schema。
    pub fn open(db_path: impl AsRef<Path>) -> TradeKbResult<Self> {
        if let Some(parent) = db_path.as_ref().parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let conn = Connection::open(db_path.as_ref())?;
        Self::init_conn(conn)
    }

    /// 内存库 (测试用)。
    pub fn open_in_memory() -> TradeKbResult<Self> {
        Self::init_conn(Connection::open_in_memory()?)
    }

    fn init_conn(conn: Connection) -> TradeKbResult<Self> {
        // WAL + foreign_keys: 引用完整性是"规格→变体→价格"链可信的前提
        conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;
        conn.execute_batch(SCHEMA_DDL)?;
        // ⛔ 必须在写 meta **之前**迁移: 否则老库上 `INSERT INTO kb_meta` 之后
        // 才补列, 中途任何写 ingest_run 的调用都会撞 `no such column`。
        super::nt_schema::apply_migrations(&conn)?;
        // 去重修复: 旧库 (无唯一键) 累积的重复行。幂等, 无重复时零开销。
        let _ = super::nt_schema::dedup_repair(&conn)?;
        conn.execute(
            "INSERT INTO kb_meta(key,value) VALUES('schema_version',?1)
             ON CONFLICT(key) DO UPDATE SET value=excluded.value",
            params![SCHEMA_VERSION],
        )?;
        nt_stages::seed(&conn)?;
        Ok(Self { conn })
    }

    /// 底层连接 —— **可变**借用, 供 ingest 开启事务 (批量写入)。
    /// 只应在 ingest 模块内使用; 只读查询请走 `lookup_*` / `search_*`。
    pub fn conn_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    /// 只读连接。⛔ 不能用它开事务 ( rusqlite 的 `transaction()` 需 `&mut` )。
    pub fn conn(&self) -> &Connection {
        &self.conn
    }

    // ---------- 1. 精确取价 ----------

    /// 按规格取价。**确定性**: 结果每行都带出处, 无出处不出现在结果里。
    pub fn lookup_price(&self, q: &SpecQuery) -> TradeKbResult<Vec<PriceHit>> {
        let base = "SELECT v.variant_id, COALESCE(p.category,''), COALESCE(p.subcategory,''),
                    COALESCE(p.model,''), COALESCE(v.dn,''), COALESCE(v.pn,''),
                    v.weight_kg, s.name, COALESCE(s.grade,''),
                    pr.price_kind, pr.value, pr.raw_text, pr.as_of,
                    pr.source_file, pr.source_row
             FROM price pr
             JOIN variant   v ON v.variant_id = pr.variant_id
             JOIN product   p ON p.product_id = v.product_id
             JOIN supplier s ON s.supplier_id = pr.supplier_id
             WHERE 1=1";
        let mut sql = String::from(base);
        let mut args: Vec<String> = Vec::new();
        // 只追加被指定的过滤项; 全为空串/None 时退化为全表 (仍带 LIMIT)
        for (cond, val) in [
            (" AND p.model =", q.model.as_deref()),
            (" AND p.subcategory =", q.subcategory.as_deref()),
            (" AND v.dn =", q.dn.as_deref()),
            (" AND v.pn =", q.pn.as_deref()),
            (" AND s.name =", q.supplier.as_deref()),
            (" AND pr.price_kind =", q.price_kind.as_deref()),
            (" AND pr.as_of =", q.as_of.as_deref()),
        ] {
            if let Some(v) = val.map(str::trim).filter(|s| !s.is_empty()) {
                args.push(v.to_string());
                sql.push_str(cond);
                sql.push_str(" ?");
            }
        }
        // LIMIT 内联为已 clamp 的字面量: 无需把它当绑定参数, 避免混合类型参数数组
        let limit = q.limit.unwrap_or(200).clamp(1, 5000);
        sql.push_str(&format!(" ORDER BY p.subcategory, v.dn LIMIT {limit}"));

        let mut stmt = self.conn.prepare(&sql)?;
        let args: Vec<&dyn rusqlite::ToSql> = args.iter().map(|a| a as &dyn rusqlite::ToSql).collect();
        let rows = stmt.query_map(args.as_slice(), |r| {
            Ok(PriceHit {
                variant_id: r.get(0)?,
                category: r.get(1)?,
                subcategory: r.get(2)?,
                model: r.get(3)?,
                dn: r.get(4)?,
                pn: r.get(5)?,
                weight_kg: r.get(6)?,
                supplier: r.get(7)?,
                grade: r.get(8)?,
                price_kind: r.get(9)?,
                value: r.get(10)?,
                raw_text: r.get(11)?,
                as_of: r.get(12)?,
                source_file: r.get(13)?,
                source_row: r.get(14)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    // ---------- 1b. 客户 / 合同 ----------

    /// 客户检索。`keyword` 对 `name` 与 `activity` (含询盘/RFQ 原文) 做子串匹配。
    /// 无命中返回空 vec (「查不到」是合法结论, 不是错误)。
    pub fn lookup_customers(&self, q: &CustomerQuery) -> TradeKbResult<Vec<CustomerHit>> {
        let base = "SELECT COALESCE(customer_id,''), COALESCE(code,''), COALESCE(name,''),
                    COALESCE(grade,''), COALESCE(country,''), COALESCE(source,''),
                    COALESCE(salesman,''), COALESCE(flow_step,''),
                    COALESCE(activity,''), COALESCE(activity_type,''), last_follow_at
             FROM customer
             WHERE 1=1";
        let mut sql = String::from(base);
        let mut args: Vec<String> = Vec::new();
        for (cond, val) in [
            (" AND name =", q.name.as_deref()),
            (" AND country =", q.country.as_deref()),
            (" AND grade =", q.grade.as_deref()),
            (" AND salesman =", q.salesman.as_deref()),
            (" AND source =", q.source.as_deref()),
        ] {
            if let Some(v) = val.map(str::trim).filter(|s| !s.is_empty()) {
                args.push(v.to_string());
                sql.push_str(cond);
                sql.push_str(" ?");
            }
        }
        // LIKE 子串匹配 (RFQ 检索入口)。参数仍走绑定, 不内联。
        if let Some(kw) = q.keyword.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            args.push(format!("%{kw}%"));
            sql.push_str(" AND (name LIKE ? OR activity LIKE ?)");
            args.push(format!("%{kw}%"));
        }
        let limit = q.limit.unwrap_or(50).clamp(1, 2000);
        sql.push_str(&format!(" ORDER BY last_follow_at DESC, name LIMIT {limit}"));

        let mut stmt = self.conn.prepare(&sql)?;
        let args: Vec<&dyn rusqlite::ToSql> = args.iter().map(|a| a as &dyn rusqlite::ToSql).collect();
        let rows = stmt.query_map(args.as_slice(), |r| {
            Ok(CustomerHit {
                customer_id: r.get(0)?,
                code: r.get(1)?,
                name: r.get(2)?,
                grade: r.get(3)?,
                country: r.get(4)?,
                source: r.get(5)?,
                salesman: r.get(6)?,
                flow_step: r.get(7)?,
                activity: r.get(8)?,
                activity_type: r.get(9)?,
                last_follow_at: r.get(10)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// 合同检索。`exclude_suspect=true` (默认) 时排除 `amount_suspect` 非空的离群行 ——
    /// 那些金额是表格解析串味 (实测 201 万亿 / 134 亿), 照存是为保留事实,
    /// 但任何聚合/统计都必须把它们挡在外面。
    pub fn lookup_contracts(&self, q: &ContractQuery) -> TradeKbResult<Vec<ContractHit>> {
        let base = "SELECT COALESCE(contract_id,''), COALESCE(contract_no,''),
                    COALESCE(order_no,''), COALESCE(customer,''), COALESCE(country,''),
                    COALESCE(salesperson,''), COALESCE(contract_date,''), total_amount,
                    total_qty, COALESCE(qty_unit,''), COALESCE(payment_terms,''),
                    COALESCE(amount_suspect,''), COALESCE(source_file,''), COALESCE(source_path,'')
             FROM contract
             WHERE 1=1";
        let mut sql = String::from(base);
        let mut args: Vec<String> = Vec::new();
        for (cond, val) in [
            (" AND country =", q.country.as_deref()),
            (" AND customer =", q.customer.as_deref()),
            (" AND order_no =", q.order_no.as_deref()),
            (" AND contract_no =", q.contract_no.as_deref()),
            (" AND salesperson =", q.salesperson.as_deref()),
        ] {
            if let Some(v) = val.map(str::trim).filter(|s| !s.is_empty()) {
                args.push(v.to_string());
                sql.push_str(cond);
                sql.push_str(" ?");
            }
        }
        if q.exclude_suspect {
            sql.push_str(" AND amount_suspect IS NULL");
        }
        let limit = q.limit.unwrap_or(50).clamp(1, 2000);
        sql.push_str(&format!(" ORDER BY contract_date DESC LIMIT {limit}"));

        let mut stmt = self.conn.prepare(&sql)?;
        let args: Vec<&dyn rusqlite::ToSql> = args.iter().map(|a| a as &dyn rusqlite::ToSql).collect();
        let rows = stmt.query_map(args.as_slice(), |r| {
            Ok(ContractHit {
                contract_id: r.get(0)?,
                contract_no: r.get(1)?,
                order_no: r.get(2)?,
                customer: r.get(3)?,
                country: r.get(4)?,
                salesperson: r.get(5)?,
                contract_date: r.get(6)?,
                total_amount: r.get(7)?,
                total_qty: r.get(8)?,
                qty_unit: r.get(9)?,
                payment_terms: r.get(10)?,
                amount_suspect: r.get(11)?,
                source_file: r.get(12)?,
                source_path: r.get(13)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    // ---------- 2. 文本/型号检索 ----------

    /// FTS5 关键词检索 (trigram 切分器 ⇒ 支持中文子串, 无需分词器)。
    /// 无命中返回空 vec (不是错误) —— 「查不到」是合法结论。
    pub fn search_text(&self, query: &str, limit: u32) -> TradeKbResult<Vec<String>> {
        let q = query.trim().replace('"', " ");
        if q.is_empty() {
            return Ok(Vec::new());
        }
        // trigram 要求 ≥3 字符; 更短的查询退化为 LIKE, 保证「英标闸阀」这类短词可用
        let limit = limit.clamp(1, 500);
        let mut out = Vec::new();
        if q.chars().count() >= 3 {
            let mut stmt = self.conn.prepare(
                "SELECT asset_id FROM doc_chunk WHERE doc_chunk MATCH ?1 ORDER BY rank LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![format!("\"{q}\""), limit], |r| r.get::<_, String>(0))?;
            for row in rows {
                out.push(row?);
            }
        }
        if out.is_empty() {
            let mut stmt = self.conn.prepare(
                "SELECT asset_id FROM doc_chunk WHERE title LIKE ?1 OR body LIKE ?1 LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![format!("%{q}%"), limit], |r| r.get::<_, String>(0))?;
            for row in rows {
                let v = row?;
                if !out.contains(&v) {
                    out.push(v);
                }
            }
        }
        Ok(out)
    }

    // ---------- 3. 资产定位 ----------

    /// 按种类/阶段/领域定位资产 —— 图文视频表格的统一查询面。
    pub fn search_assets(
        &self,
        kind: Option<&str>,
        stage: Option<&str>,
        domain: Option<&str>,
        name_like: Option<&str>,
        limit: u32,
    ) -> TradeKbResult<Vec<AssetHit>> {
let mut sql = String::from(
            "SELECT asset_id, rel_path, file_name, kind, COALESCE(domain,''),
                    COALESCE(topic,''), COALESCE(trade_stage,''), COALESCE(size_bytes,0)
             FROM asset WHERE 1=1",
        );
        let mut args: Vec<String> = Vec::new();
        for (col, val) in [
            ("kind", kind),
            ("trade_stage", stage),
            ("domain", domain),
        ] {
            if let Some(v) = val.map(str::trim).filter(|s| !s.is_empty()) {
                args.push(v.to_string());
                sql.push_str(&format!(" AND {col} = ?"));
            }
        }
        if let Some(v) = name_like.map(str::trim).filter(|s| !s.is_empty()) {
            args.push(format!("%{v}%"));
            sql.push_str(" AND file_name LIKE ?");
        }
        // LIMIT 内联为已 clamp 的字面量 (避免末位绑定参数类型不一致)
        let limit = limit.clamp(1, 5000);
        sql.push_str(&format!(" ORDER BY domain, topic, file_name LIMIT {limit}"));

        let mut stmt = self.conn.prepare(&sql)?;
        let args: Vec<&dyn rusqlite::ToSql> = args.iter().map(|a| a as &dyn rusqlite::ToSql).collect();
        let rows = stmt.query_map(args.as_slice(), |r| {
            Ok(AssetHit {
                asset_id: r.get(0)?,
                rel_path: r.get(1)?,
                file_name: r.get(2)?,
                kind: r.get(3)?,
                domain: r.get(4)?,
                topic: r.get(5)?,
                trade_stage: r.get(6)?,
                size_bytes: r.get(7)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    // ---------- 4. 规则检索 (加价装配) ----------

    /// 取某规格可用的价格规则 (加价/优惠/配件)。
    /// 这是**确定性报价装配**的原料: Agent 不做算术, 只选规则。
    pub fn lookup_rules(&self, variant_id: &str) -> TradeKbResult<Vec<PriceRuleHit>> {
        let mut stmt = self.conn.prepare(
            "SELECT rule_code, rule_label, rule_kind, amount, raw_text, as_of,
                    source_file, source_row, COALESCE(s.name,'')
             FROM price_rule pr JOIN supplier s ON s.supplier_id = pr.supplier_id
             WHERE pr.variant_id = ?1 AND pr.rule_kind IN ('surcharge','discount','accessory')
             ORDER BY pr.rule_kind, pr.rule_code",
        )?;
        let rows = stmt.query_map(params![variant_id], |r| {
            Ok(PriceRuleHit {
                rule_code: r.get(0)?,
                rule_label: r.get(1)?,
                rule_kind: r.get(2)?,
                amount: r.get(3)?,
                raw_text: r.get(4)?,
                as_of: r.get(5)?,
                source_file: r.get(6)?,
                source_row: r.get(7)?,
                supplier: r.get(8)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    // ---------- 5. 确定性报价装配 ----------

    /// 装配一个规格的报价: 基础价 + 选中的加价/优惠 = 单价合计。
    ///
    /// ⛔ **算术在这里, 不在模型里**。模型只负责「语义判断哪些加价适用」
    /// (例如客户要 316 阀杆 ⇒ 选 `316(分体式阀杆)加价`), 金额计算与求和
    /// 由本函数完成 —— 这是「报价不能由模型算」这条规则的落地点。
    ///
    /// 返回的每一项都带出处, 便于 agent 逐项引用。
    pub fn assemble_quote(
        &self,
        q: &SpecQuery,
        applied_rule_codes: &[&str],
    ) -> TradeKbResult<QuoteAssembly> {
        // ⛔ 必须钉死基础价种类。`lookup_price` 不带 price_kind 时返回该规格的
        // **所有**种类 (含 `discount_*` / `brass_nut` 等), 取 `base[0]` 会把
        // 一条「优惠 20」当成基础价, 于是 20 − 20 = 0 —— 报出一个看似正常的 0 元。
        // (实测: 加个「球铁优惠价格」列就触发了, 而默认 base 恰是 discount 行。)
        const DEFAULT_BASE: &str = "cny_incl_tax";
        let kind = q
            .price_kind
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(DEFAULT_BASE);
        if !is_base_price_kind(kind) {
            return Ok(QuoteAssembly {
                found: false,
                reason: Some(format!(
                    "`{kind}` 不是基础价种类 (基础价仅: {}); 报价的底价必须取基础价",
                    BASE_PRICE_KINDS.join(", ")
                )),
                items: Vec::new(),
                rules: Vec::new(),
                total: None,
            });
        }
        let mut q2 = SpecQuery { price_kind: Some(kind.to_string()), ..q.clone() };
        q2.limit = q.limit.or(Some(1));

        let base = self.lookup_price(&q2)?;
        if base.is_empty() {
            return Ok(QuoteAssembly {
                found: false,
                reason: Some(format!("知识库中无该规格的 `{kind}` 基础价记录")),
                items: Vec::new(),
                rules: Vec::new(),
                total: None,
            });
        }
        let hit = &base[0];
        let items = vec![QuoteItem {
            label: format!("{} {}/{} 含税单价", hit.model, hit.dn, hit.pn),
            amount: hit.value,
            raw_text: hit.raw_text.clone(),
            citation: hit.cite(),
        }];

        // 只装配**确实存在于知识库**的规则: 模型编出的 rule_code 一律被静默丢弃。
        // 静默丢弃是刻意的 —— 这里不是错误路径, 而是"模型说了句知识库里没有的话",
        // 把它静默变成"该项不适用", 而不是一个金额, 就是本函数的核心价值。
        let available = self.lookup_rules(&hit.variant_id)?;
        let matched: Vec<PriceRuleHit> = applied_rule_codes
            .iter()
            .filter_map(|code| available.iter().find(|r| r.rule_code == *code).cloned())
            .collect();

        // 求和: 优惠按负数计。任一项解析不出金额则不参与求和 (宁可不合计, 不猜数)。
        let mut total = hit.value.unwrap_or(0.0);
        let mut priced = hit.value.is_some();
        for r in &matched {
            match r.amount {
                Some(a) => {
                    total += if r.rule_kind == "discount" { -a } else { a };
                    priced = true;
                }
                None => {} // raw_text 非数字 ⇒ 不计价
            }
        }

        Ok(QuoteAssembly {
            found: true,
            reason: None,
            items,
            rules: matched,
            total: if priced { Some(total) } else { None },
        })
    }

    // ---------- 6. 统计 ----------

    /// 各表行数 (体检用)。
    pub fn stats(&self) -> TradeKbResult<HashMap<String, i64>> {
        let mut m = HashMap::new();
        for t in [
            "trade_stage",
            "supplier",
            "product",
            "variant",
            "price",
            "price_rule",
            "asset",
            "doc_chunk",
            "customer",
            "contract",
            "certification",
            "project_case",
        ] {
            let n: i64 = self
                .conn
                .query_row(&format!("SELECT count(*) FROM {t}"), [], |r| r.get(0))?;
            m.insert(t.to_string(), n);
        }
        Ok(m)
    }

    /// schema 版本。
    pub fn schema_version(&self) -> TradeKbResult<String> {
        Ok(self
            .conn
            .query_row("SELECT value FROM kb_meta WHERE key='schema_version'", [], |r| {
                r.get(0)
            })
            .optional()?
            .unwrap_or_else(|| SCHEMA_VERSION.to_string()))
    }
}

/// 可作为**报价底价**的 price_kind。其它种类 (优惠/配件/其它港口 FOB) 只能
/// 参与加价装配, 不能当底价。
pub const BASE_PRICE_KINDS: &[&str] = &["cny_incl_tax", "usd"];

/// 该 kind 是否可作为报价底价。
fn is_base_price_kind(kind: &str) -> bool {
    BASE_PRICE_KINDS.contains(&kind)
}

/// 一条价格规则命中。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct PriceRuleHit {
    pub rule_code: String,
    pub rule_label: String,
    pub rule_kind: String,
    pub amount: Option<f64>,
    pub raw_text: String,
    pub as_of: String,
    pub source_file: String,
    pub source_row: i64,
    pub supplier: String,
}

/// 报价装配的单项 (基础价或加价), 带出处。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct QuoteItem {
    pub label: String,
    pub amount: Option<f64>,
    pub raw_text: String,
    pub citation: String,
}

/// 报价装配结果 —— **这是 agent 该看到的一切**, 且它无法自己编出金额。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct QuoteAssembly {
    /// 是否找到基础价。false ⇒ 知识库里没这个规格, agent 必须回"无记录", 不能估。
    pub found: bool,
    /// 未命中原因 (found=false 时给出)
    pub reason: Option<String>,
    pub items: Vec<QuoteItem>,
    pub rules: Vec<PriceRuleHit>,
    /// 装配后的单价合计; 全部项都无法解析金额时为 None
    pub total: Option<f64>,
}

impl QuoteAssembly {
    /// 逐项出处串 (给业务员/客户看的可追溯清单)。
    pub fn citations(&self) -> Vec<String> {
        let mut v: Vec<String> = self.items.iter().map(|i| i.citation.clone()).collect();
        for r in &self.rules {
            v.push(format!(
                "{} {} · 依据 {}(第{}行)",
                match r.rule_kind.as_str() {
                    "discount" => "优惠",
                    "surcharge" => "加价",
                    _ => "配件",
                },
                r.rule_label,
                r.source_file,
                r.source_row
            ));
        }
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stable_id_is_prefixed_and_stable() {
        let a = stable_id("p", &["阀门", "闸阀", "英标暗杆闸阀"]);
        let b = stable_id("p", &["阀门", "闸阀", "英标暗杆闸阀"]);
        assert_eq!(a, b, "同输入必须同 ID (幂等 upsert 的前提)");
        assert!(a.starts_with("p_"), "{a}");
    }

    /// 分隔符必须防拼接歧义 —— 否则 ("ab","c") 与 ("a","bc") 撞 ID,
    /// 两条不同规格会被 upsert 成一条, 报价就串了。
    #[test]
    fn stable_id_resists_part_boundary_collision() {
        assert_ne!(stable_id("p", &["ab", "c"]), stable_id("p", &["a", "bc"]));
    }

    #[test]
    fn stable_id_differs_on_prefix() {
        assert_ne!(stable_id("p", &["x"]), stable_id("v", &["x"]));
    }

    #[test]
    fn supplier_slug_handles_cjk_and_ascii() {
        assert_eq!(supplier_slug("爱阀"), supplier_slug("爱阀"));
        assert!(!supplier_slug("爱阀").is_empty());
        let s = supplier_slug("Hebei Yibao");
        assert_eq!(s, "hebei-yibao", "{s}");
        assert!(!supplier_slug("   ").is_empty());
    }

    #[test]
    fn parse_number_matches_merge_engine_semantics() {
        assert_eq!(parse_number("177.75"), Some(177.75));
        assert_eq!(parse_number("￥1,234.50"), Some(1234.50));
        assert_eq!(parse_number("8kg"), Some(8.0));
        assert_eq!(parse_number("/"), None);
        assert_eq!(parse_number(""), None);
        assert_eq!(parse_number("待定"), None);
        assert_eq!(parse_number("-12"), Some(-12.0));
    }

    #[test]
    fn open_in_memory_seeds_stages() {
        let kb = TradeKbStore::open_in_memory().expect("open");
        assert_eq!(kb.schema_version().unwrap(), SCHEMA_VERSION);
        let st = kb.stats().unwrap();
        assert_eq!(st.get("trade_stage").copied(), Some(12), "12 节点流程必须齐全");
    }

    #[test]
    fn lookup_price_on_empty_db_returns_empty_not_error() {
        let kb = TradeKbStore::open_in_memory().unwrap();
        let hits = kb
            .lookup_price(&SpecQuery { dn: Some("DN50".into()), ..Default::default() })
            .unwrap();
        assert!(hits.is_empty(), "空库查询应返回空 vec, 不是错误");
    }

    #[test]
    fn search_text_short_query_falls_back_to_like() {
        let kb = TradeKbStore::open_in_memory().unwrap();
        // 2 字符 (< trigram 阈值) 应走 LIKE 分支且不 panic
        assert!(kb.search_text("闸阀", 10).unwrap().is_empty());
        assert!(kb.search_text("", 10).unwrap().is_empty());
        assert!(kb.search_text("   ", 10).unwrap().is_empty());
    }

    #[test]
    fn search_assets_on_empty_db_returns_empty() {
        let kb = TradeKbStore::open_in_memory().unwrap();
        assert!(kb.search_assets(Some("video"), None, None, None, 10).unwrap().is_empty());
    }

    // ---------- 客户 / 合同 ----------

    #[test]
    fn lookup_customers_on_empty_db_returns_empty() {
        let kb = TradeKbStore::open_in_memory().unwrap();
        assert!(kb
            .lookup_customers(&CustomerQuery { keyword: Some("闸阀".into()), ..Default::default() })
            .unwrap()
            .is_empty());
    }

    #[test]
    fn lookup_contracts_on_empty_db_returns_empty() {
        let kb = TradeKbStore::open_in_memory().unwrap();
        assert!(kb.lookup_contracts(&ContractQuery::default()).unwrap().is_empty());
    }

    /// `keyword` 必须命中 **activity (RFQ 原文)** —— 这是获客线索的唯一入口。
    /// 若只匹配 name, 2451/2616 条带询盘原文的客户就全部不可检索了。
    #[test]
    fn lookup_customers_keyword_matches_activity_rfq() {
        let kb = TradeKbStore::open_in_memory().unwrap();
        kb.conn
            .execute(
                "INSERT INTO customer(customer_id,name,country,grade,activity)
                 VALUES ('c1','PT Valvo','印尼','B类','求购 DN50 英标暗杆闸阀 500 只'),
                        ('c2','Acme','美国','A类','年度框架, 品类待定')",
                [],
            )
            .unwrap();
        let hits = kb
            .lookup_customers(&CustomerQuery { keyword: Some("暗杆闸阀".into()), ..Default::default() })
            .unwrap();
        assert_eq!(hits.len(), 1, "keyword 应命中 activity 原文");
        assert_eq!(hits[0].customer_id, "c1");

        // 精确字段过滤与 keyword 可叠加
        let hits = kb
            .lookup_customers(&CustomerQuery {
                country: Some("美国".into()),
                keyword: Some("暗杆闸阀".into()),
                ..Default::default()
            })
            .unwrap();
        assert!(hits.is_empty(), "country 与 keyword 是 AND 关系");
    }

    /// ⚠️ 核心不变式: 金额离群行默认必须被挡在外面。
    /// 那些 201 万亿 / 134 亿是表格解析串味, 照存是为保留事实,
    /// 但任何聚合/统计都不能把它们算进去。
    #[test]
    fn lookup_contracts_excludes_suspect_by_default() {
        let kb = TradeKbStore::open_in_memory().unwrap();
        kb.conn
            .execute(
                "INSERT INTO contract(contract_id,contract_no,country,customer,total_amount,
                                      amount_suspect,source_file,source_path)
                 VALUES ('k_ok','HT-001','印尼','PT Valvo',12345.5,NULL,'a.xlsx','目录'),
                        ('k_bad','HT-002','印尼','PT Valvo',2.01e14,'金额离群 x2e14','b.xlsx','目录')",
                [],
            )
            .unwrap();

        let hits = kb.lookup_contracts(&ContractQuery::default()).unwrap();
        assert_eq!(hits.len(), 1, "默认应排除离群行");
        assert_eq!(hits[0].contract_id, "k_ok");
        assert_eq!(hits[0].total_amount, Some(12345.5));

        // 显式放行才回离群行, 且标记必须随行返回 (不能被吞掉)
        let hits = kb
            .lookup_contracts(&ContractQuery { exclude_suspect: false, ..Default::default() })
            .unwrap();
        assert_eq!(hits.len(), 2, "显式放行应返回全部");
        let bad = hits.iter().find(|c| c.contract_id == "k_bad").expect("离群行");
        assert!(bad.amount_suspect.contains("离群"), "标记必须随行返回: {}", bad.amount_suspect);
    }
}
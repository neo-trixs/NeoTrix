//! 标准数据格式 — 外贸行业知识库 DDL (单一事实源)
//!
//! 设计原则 (**不可协商**, 违反即本格式失效):
//!
//! 1. **价格只存事实, 永不由模型计算**。`price` 表的每个数值都带
//!    `source_file` + `source_row` + `raw_text`, Agent 引用价格时必须回带溯源。
//!    模型算不出价格 ⇒ 报价必须由 `quote_assembly` 确定性装配。
//! 2. **稀疏宽列 ⇒ 规则行**。原始价格表把「加价」摊成 55 个稀疏列
//!    (实测 6440 行里 56~315 行非空), 对模型是噪声。归一化成 `price_rule`
//!    行, 才是可查询的领域知识。
//! 3. **规格 = 身份, 变体 = 可报价单元**。`product` 是型号身份 (材料/标准/驱动),
//!    `variant` 是 (product, DN, PN) —— 报价的最小单位。混淆二者会让
//!    "DN50 PN16 英标暗杆闸阀多少钱" 变成不可解的问题。
//! 4. **一切资产都要归到外贸流程阶段**。`trade_stage` 是把图文视频表格
//!    接到 agent 工作流上的唯一挂载点。
//! 5. **溯源不可省**。没有 `source_file` 的行, 一律视为不可信, 不得进入报价。

//!    DDL 常量: SQLite 方言, 幂等 (全部 `IF NOT EXISTS`)。

/// 知识库 schema 版本。格式不兼容变更时 +1, `kb_meta.schema_version` 随之更新。
pub const SCHEMA_VERSION: &str = "1.2.0";

/// **增量迁移**清单: (表, 新增列, 列类型)。
///
/// ⛔ 全部 DDL 都是 `CREATE TABLE IF NOT EXISTS` —— 对**已存在的旧库**它一句都不做。
/// 所以新增列必须在这里登记, 否则老库里缺列, 写入时报
/// `no such column: xxx` (实测踩中: `ingest_run.customers_upserted`)。
///
/// 只允许**加列**; 改类型/删列属于不兼容变更, 应改 SCHEMA_VERSION 并重建
/// (知识库是从源数据派生的, 重建永远可行)。
pub const ADDITIVE_MIGRATIONS: &[(&str, &str, &str)] = &[
    // v1.1.0: 新增 customer 表 + 批次计数列
    ("ingest_run", "customers_upserted", "INTEGER DEFAULT 0"),
    ("ingest_run", "contracts_upserted", "INTEGER DEFAULT 0"),
    ("contract", "amount_suspect", "TEXT"),
];

/// 修复型迁移: 去重 `price_rule` (唯一键缺失时累积的重复行)。
///
/// 唯一键不能用 `ALTER TABLE ... ADD CONSTRAINT` 加, 必须重建表。
/// 保留策略: 每个业务键保留 **rowid 最大** 的那行 (最后写入 = 最新数据)。
///
/// ⛔ 只在确有重复时才重建 —— 否则每次开库都要重写整张表。
/// 返回被删除的重复行数。
pub fn dedup_repair(conn: &rusqlite::Connection) -> rusqlite::Result<usize> {
    const KEY: &str = "variant_id, supplier_id, rule_code, as_of";
    let before: i64 =
        conn.query_row("SELECT count(*) FROM price_rule", [], |r| r.get(0))?;
    let distinct: i64 = conn.query_row(
        "SELECT count(*) FROM (SELECT DISTINCT variant_id, supplier_id, rule_code, as_of FROM price_rule)",
        [],
        |r| r.get(0),
    )?;
    if distinct == before {
        return Ok(0);
    }

    conn.execute_batch(
        r#"BEGIN IMMEDIATE;
           CREATE TABLE price_rule_dedup (
               rule_id     INTEGER PRIMARY KEY,
               variant_id  TEXT NOT NULL REFERENCES variant(variant_id),
               supplier_id TEXT NOT NULL REFERENCES supplier(supplier_id),
               rule_code   TEXT NOT NULL,
               rule_label  TEXT NOT NULL,
               rule_kind   TEXT NOT NULL,
               amount      REAL,
               raw_text    TEXT NOT NULL,
               as_of       TEXT NOT NULL,
               source_file TEXT NOT NULL,
               source_row  INTEGER NOT NULL,
               UNIQUE (variant_id, supplier_id, rule_code, as_of));
           INSERT INTO price_rule_dedup
             (rule_id,variant_id,supplier_id,rule_code,rule_label,rule_kind,
              amount,raw_text,as_of,source_file,source_row)
           SELECT rule_id,variant_id,supplier_id,rule_code,rule_label,rule_kind,
              amount,raw_text,as_of,source_file,source_row
           FROM price_rule t
           WHERE t.rowid IN (
               SELECT max(rowid) FROM price_rule GROUP BY variant_id, supplier_id, rule_code, as_of);
           DROP TABLE price_rule;
           ALTER TABLE price_rule_dedup RENAME TO price_rule;
           COMMIT;"#,
    )?;
    let _ = KEY;
    Ok((before - distinct) as usize)
}

/// 对已有库执行缺失列的增量迁移 (幂等)。
pub fn apply_migrations(conn: &rusqlite::Connection) -> rusqlite::Result<()> {
    for (table, column, coltype) in ADDITIVE_MIGRATIONS {
        // 表本身不存在 ⇒ 这条迁移与本库版本无关, 跳过。
        // (SCHEMA_DDL 通常已建好表, 但迁移的输入是"可能很旧的库",
        //  不该因为一条与它无关的加列而整体失败。)
        let table_exists: i64 = conn.query_row(
            "SELECT count(*) FROM sqlite_master WHERE type='table' AND name=?1",
            rusqlite::params![table],
            |r| r.get(0),
        )?;
        if table_exists == 0 {
            continue;
        }
        let exists: i64 = conn.query_row(
            "SELECT count(*) FROM pragma_table_info(?1) WHERE name = ?2",
            rusqlite::params![table, column],
            |r| r.get(0),
        )?;
        if exists == 0 {
            conn.execute(
                &format!("ALTER TABLE {table} ADD COLUMN {column} {coltype}"),
                [],
            )?;
        }
    }
    Ok(())
}

/// 全量 DDL。`init()` 按此顺序执行。
pub const SCHEMA_DDL: &str = r#"
-- ============ 0. 元数据 ============
CREATE TABLE IF NOT EXISTS kb_meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

-- ============ 1. 外贸流程阶段 (12 节点, 单一事实源) ============
-- 把「整个流程」显式化: 每条知识/每个资产都挂一个 stage,
-- Agent 才能回答"报价阶段该看哪份文件"。
CREATE TABLE IF NOT EXISTS trade_stage (
    code        TEXT PRIMARY KEY,          -- inquiry / quotation / ...
    seq         INTEGER NOT NULL UNIQUE,   -- 1..12, 流程序
    name_zh     TEXT NOT NULL,
    name_en     TEXT NOT NULL,
    description TEXT
);

-- ============ 2. 供应商 ============
CREATE TABLE IF NOT EXISTS supplier (
    supplier_id TEXT PRIMARY KEY,          -- 稳定 slug
    name        TEXT NOT NULL,             -- 供应商名称
    grade       TEXT,                      -- 档次: 中低档/中档/中高档
    source_dir  TEXT,                      -- 来源目录 (同名供应商可能分目录)
    UNIQUE (name, source_dir)
);

-- ============ 3. 产品主数据 (型号身份) ============
CREATE TABLE IF NOT EXISTS product (
    product_id   TEXT PRIMARY KEY,         -- 稳定 hash(category|sub|model)
    category     TEXT,                     -- 产品大类 阀门
    subcategory  TEXT,                     -- 产品小类 闸阀
    model        TEXT,                     -- 产品型号 英标暗杆闸阀
    body_material   TEXT,                  -- 阀体材质
    disc_material   TEXT,                  -- 阀板材质
    stem_material   TEXT,                  -- 阀杆材质
    seat_material   TEXT,                  -- 阀座材质
    drive        TEXT,                     -- 驱动方式 手轮/方帽
    connection   TEXT,                     -- 连接方式 法兰
    standard     TEXT,                     -- 标准 英标/德标/美标
    certifications TEXT,                   -- 认证 FM/UL
    flange_no    TEXT,                     -- 法兰号 F05
    surface      TEXT,                     -- 表面处理 热镀锌
    remark       TEXT
);
CREATE INDEX IF NOT EXISTS idx_product_sub     ON product(subcategory);
CREATE INDEX IF NOT EXISTS idx_product_model   ON product(model);
CREATE INDEX IF NOT EXISTS idx_product_cat     ON product(category);

-- ============ 4. 规格变体 (可报价最小单元) ============
CREATE TABLE IF NOT EXISTS variant (
    variant_id   TEXT PRIMARY KEY,
    product_id   TEXT NOT NULL REFERENCES product(product_id),
    dn           TEXT,                     -- 口径 DN50
    pn           TEXT,                     -- 压力 PN10/16
    weight_kg    REAL,                     -- 单重
    structure_len_mm REAL,                 -- 结构长
    port_type    TEXT,                     -- 孔型
    structure_type TEXT,                   -- 结构型式
    inner_parts  TEXT,                     -- 内件及外围配件
    UNIQUE (product_id, dn, pn)
);
CREATE INDEX IF NOT EXISTS idx_variant_dn ON variant(dn);
CREATE INDEX IF NOT EXISTS idx_variant_pn ON variant(pn);
CREATE INDEX IF NOT EXISTS idx_variant_prod ON variant(product_id);

-- ============ 5. 价格事实 (只存事实, 永不由模型计算) ============
CREATE TABLE IF NOT EXISTS price (
    price_id    INTEGER PRIMARY KEY,
    variant_id  TEXT NOT NULL REFERENCES variant(variant_id),
    supplier_id TEXT NOT NULL REFERENCES supplier(supplier_id),
    price_kind  TEXT NOT NULL,             -- cny_incl_tax/usd/fob_qingdao/...
    value       REAL,                      -- 解析出的数值; 解析失败为 NULL
    raw_text    TEXT NOT NULL,             -- 原始单元格文本 (保真, 解析器可被证伪)
    as_of       TEXT NOT NULL,             -- 价格版本 (目录名日期), 如 2026-08-10
    source_file TEXT NOT NULL,             -- 溯源: 文件名::sheet
    source_row  INTEGER NOT NULL,          -- 溯源: 表内行号 (1-based, 含表头)
    UNIQUE (variant_id, supplier_id, price_kind, as_of)
);
CREATE INDEX IF NOT EXISTS idx_price_kind  ON price(price_kind);
CREATE INDEX IF NOT EXISTS idx_price_asof  ON price(as_of);
CREATE INDEX IF NOT EXISTS idx_price_var   ON price(variant_id);

-- ============ 6. 价格规则 (加价/优惠, 由 55 个稀疏列归一化) ============
-- rule_kind: surcharge 加价 / discount 优惠 / accessory 配件单价 / attribute 附加属性
CREATE TABLE IF NOT EXISTS price_rule (
    rule_id     INTEGER PRIMARY KEY,
    variant_id  TEXT NOT NULL REFERENCES variant(variant_id),
    supplier_id TEXT NOT NULL REFERENCES supplier(supplier_id),
    rule_code   TEXT NOT NULL,             -- 原始列名 (如 "304(分体式阀杆)加价")
    rule_label  TEXT NOT NULL,             -- 人类可读标签
    rule_kind   TEXT NOT NULL,             -- surcharge/discount/accessory/attribute
    amount      REAL,
    raw_text    TEXT NOT NULL,
    as_of       TEXT NOT NULL,
    source_file TEXT NOT NULL,
    source_row  INTEGER NOT NULL,
    -- ⛔ 必须有唯一键: 缺了它每次重建都追加一份 ⇒ 知识库越用越"胖",
    --    而同一个加价被重复计入报价。(实测: 跑 3 次 ⇒ 5194 行膨胀到 15582 行,
    --    而 distinct 只有 2863。)
    UNIQUE (variant_id, supplier_id, rule_code, as_of)
);
CREATE INDEX IF NOT EXISTS idx_rule_code ON price_rule(rule_code);
CREATE INDEX IF NOT EXISTS idx_rule_kind ON price_rule(rule_kind);
CREATE INDEX IF NOT EXISTS idx_rule_var  ON price_rule(variant_id);

-- ============ 7. 资产索引 (图文/视频/表格分门别类) ============
CREATE TABLE IF NOT EXISTS asset (
    asset_id      TEXT PRIMARY KEY,        -- rel_path 稳定 hash
    rel_path      TEXT NOT NULL UNIQUE,    -- 相对素材库根的路径
    file_name     TEXT NOT NULL,
    ext           TEXT NOT NULL,
    kind          TEXT NOT NULL,          -- table/slide/pdf/doc/image/video/audio/archive/other
    domain        TEXT,                    -- 一级目录 销售资料/营销资料/订单管理
    topic         TEXT,                    -- 二级语义 价格表/公司资质/项目案例/产品图/展会
    trade_stage   TEXT REFERENCES trade_stage(code),
    size_bytes    INTEGER,
    mtime         TEXT,
    sha1          TEXT,
    extract_status TEXT NOT NULL DEFAULT 'indexed'  -- indexed/parsed/failed/skipped
);
CREATE INDEX IF NOT EXISTS idx_asset_kind   ON asset(kind);
CREATE INDEX IF NOT EXISTS idx_asset_stage  ON asset(trade_stage);
CREATE INDEX IF NOT EXISTS idx_asset_domain ON asset(domain);
CREATE INDEX IF NOT EXISTS idx_asset_topic  ON asset(topic);
CREATE INDEX IF NOT EXISTS idx_asset_name   ON asset(file_name);

-- ============ 8. 文本切片 (FTS5, trigram 切分器支持中文子串) ============
CREATE VIRTUAL TABLE IF NOT EXISTS doc_chunk USING fts5(
    chunk_id UNINDEXED,
    asset_id UNINDEXED,
    trade_stage UNINDEXED,
    title,
    body,
    tokenize = 'trigram'
);

-- ============ 9. 客户 (询盘阶段主体) ============
-- 与 `price` 同源的纪律: 客户数据来自 CRM 抓取, `customer_id` 保留原系统 ID,
-- 不做"清洗后更好看"的加工 —— 业务员回查富通天下时必须能对上。
CREATE TABLE IF NOT EXISTS customer (
    customer_id   TEXT PRIMARY KEY,          -- 原系统 ID, 可回查
    code          TEXT,                      -- 客户编码 WSD01626091512685
    name          TEXT NOT NULL,
    contact_name  TEXT,
    grade         TEXT,                      -- 等级 D类/C类/B类/A类/S类
    country       TEXT,                      -- 中文国名
    country_code  TEXT,                      -- ISO 数字码
    region        TEXT,
    source        TEXT,                      -- 来源渠道 (悉知单品站/Facebook广告账户03/...)
    salesman      TEXT,                      -- 负责业务员
    business_type TEXT,                      -- 业务类型 (贸易公司采购/...)
    customer_type TEXT,                      -- 客户类型 (贸易公司/项目客户/...)
    flow_step     TEXT,                      -- 跟进阶段 (询盘流程 11 步)
    activity      TEXT,                      -- 最近活动原文 (含 RFQ 文本)
    activity_type TEXT,                      -- sendemail/whatsapp/receiveemail
    last_follow_at INTEGER,                  -- Unix 秒
    share_status  TEXT,                      -- 公海状态
    approval_status TEXT
);
CREATE INDEX IF NOT EXISTS idx_customer_grade    ON customer(grade);
CREATE INDEX IF NOT EXISTS idx_customer_country  ON customer(country);
CREATE INDEX IF NOT EXISTS idx_customer_salesman ON customer(salesman);
CREATE INDEX IF NOT EXISTS idx_customer_source   ON customer(source);

-- ============ 10. 资质证书 ============
CREATE TABLE IF NOT EXISTS certification (
    cert_id     TEXT PRIMARY KEY,          -- rel_path hash
    scope       TEXT,                      -- API/CE/WRAS/UL/FM/ISO9001/...
    issuer      TEXT,
    holder      TEXT,
    cert_no     TEXT,
    valid_from  TEXT,
    valid_to    TEXT,
    country     TEXT,
    covers      TEXT,                      -- 覆盖产品/系列
    asset_id    TEXT REFERENCES asset(asset_id),
    source_file TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_cert_scope ON certification(scope);

-- ============ 11. 项目案例 ============
CREATE TABLE IF NOT EXISTS project_case (
    case_id    TEXT PRIMARY KEY,           -- rel_path hash
    country    TEXT,
    client     TEXT,
    project    TEXT,                       -- 项目名
    industry   TEXT,
    products   TEXT,
    year       INTEGER,
    summary    TEXT,
    asset_id   TEXT REFERENCES asset(asset_id),
    source_file TEXT NOT NULL
);
CREATE INDEX IF NOT EXISTS idx_case_country ON project_case(country);

-- ============ 12. 合同 (流程节点 contract / 合同签署) ============
-- 来源: `sales-contract-summary` 解析出的真实合同 (778 份, 2026 国内订单)。
-- ⚠️ 这些是**国内侧**合同 (买方=河南威斯迪, 供方=温州炜博), 但目录名里带
--    `order_no` / `country` / `customer`, 把它链到了**最终国际客户** ——
--    这正是「外贸全流程」要的链路, 缺了这三个字段就只是一张孤立的采购单。
CREATE TABLE IF NOT EXISTS contract (
    contract_id    TEXT PRIMARY KEY,       -- contract_no (缺失时退化为 file_name hash)
    contract_no    TEXT NOT NULL,
    order_no       TEXT,                   -- WSD-Z-25121905 → 国际订单号
    salesperson    TEXT,
    buyer          TEXT,                   -- 需方
    seller         TEXT,                   -- 供方
    country        TEXT,                   -- 最终国际客户所在国
    customer       TEXT,                   -- 最终国际客户
    contract_date  TEXT,                   -- 规范化 YYYY-MM-DD (解析不出则原样)
    delivery_date  TEXT,
    order_date     TEXT,                   -- 原样 (形如 "2026.1.14", 不强转)
    total_amount   REAL,                   -- ⚠️ 仅事实; 算术在调用方
    total_qty      REAL,
    qty_unit       TEXT,
    total_weight_kg REAL,
    freight_fee    REAL,
    packaging_fee  REAL,
    payment_terms  TEXT,
    delivery_terms TEXT,
    packing        TEXT,                   -- packing_requirement
    quality_standard TEXT,
    include_packaging INTEGER,             -- 0/1 (SQLite 无 bool)
    include_freight   INTEGER,
    include_tax       INTEGER,
    signatory     TEXT,
    remarks       TEXT,
    other_requirements TEXT,
    source_file   TEXT NOT NULL,           -- 溯源: 解析自哪个 xlsx
    source_path   TEXT NOT NULL,            -- 溯源: 目录名 (合同归属)
    -- 解析异常标记 (非空 = 该行的 total_amount 不可信, 见 ingest 的判据)。
    -- ⛔ 不静默丢弃也不静默当真: 金额照存 (事实), 但查询方能一眼过滤掉。
    --    实测本批 700 条非零金额里 698 条 < 100 万, 另 2 条是 134 亿 / 201 万亿
    --    (4~8 个数量级偏离), 明显是表格解析串味, 不是真实合同额。
    amount_suspect TEXT
);
CREATE INDEX IF NOT EXISTS idx_contract_country ON contract(country);
CREATE INDEX IF NOT EXISTS idx_contract_order ON contract(order_no);
CREATE INDEX IF NOT EXISTS idx_contract_no ON contract(contract_no);
CREATE INDEX IF NOT EXISTS idx_contract_seller ON contract(seller);
CREATE INDEX IF NOT EXISTS idx_contract_salesperson ON contract(salesperson);

-- ============ 13. 吸收批次 (溯源/幂等) ============
CREATE TABLE IF NOT EXISTS ingest_run (
    run_id       INTEGER PRIMARY KEY,
    started_at   TEXT NOT NULL,
    source_root  TEXT NOT NULL,
    schema_version TEXT NOT NULL,
    assets_indexed INTEGER DEFAULT 0,
    products_upserted INTEGER DEFAULT 0,
    variants_upserted INTEGER DEFAULT 0,
    prices_upserted INTEGER DEFAULT 0,
    rules_upserted INTEGER DEFAULT 0,
    customers_upserted INTEGER DEFAULT 0,
    contracts_upserted INTEGER DEFAULT 0,
    chunks_upserted INTEGER DEFAULT 0,
    errors       INTEGER DEFAULT 0,
    notes        TEXT
);
"#;

#[cfg(test)]
mod tests {
    use super::{SCHEMA_DDL, SCHEMA_VERSION};
    use rusqlite::Connection;

    /// DDL 必须能在空库上幂等执行两次 (首次建表 + 二次 no-op)。
    ///
    /// ⛔ 不断言 `kb_meta.schema_version` 有值 —— 写 meta 是 `store::init_conn`
    /// 的职责, 不是 DDL 的。这里若断言它, 会把"DDL 自己写 meta"这个
    /// 不存在的契约写成测试, 随后 init_conn 的 upsert 就成了冗余代码。
    #[test]
    fn schema_ddl_is_idempotent() {
        let conn = Connection::open_in_memory().expect("in-memory db");
        conn.execute_batch(SCHEMA_DDL).expect("first apply");
        conn.execute_batch(SCHEMA_DDL).expect("second apply must be no-op");
        // DDL 不写数据行: 确认第一次应用后表是空的 (即 DDL 纯建表)
        let n: i64 = conn
            .query_row("SELECT count(*) FROM product", [], |r| r.get(0))
            .expect("product 表存在");
        assert_eq!(n, 0, "DDL 不应插入业务数据");
    }

    /// 关键表必须存在 —— 缺表 = 格式不完整。
    #[test]
    fn schema_creates_all_core_tables() {
        let conn = Connection::open_in_memory().expect("in-memory db");
        conn.execute_batch(SCHEMA_DDL).expect("apply ddl");
        for t in [
            "kb_meta",
            "trade_stage",
            "supplier",
            "product",
            "variant",
            "price",
            "price_rule",
            "asset",
            "doc_chunk",
            "customer",
            "certification",
            "project_case",
            "ingest_run",
        ] {
            let n: i64 = conn
                .query_row(
                    "SELECT count(*) FROM sqlite_master WHERE type IN ('table','view') AND name=?1",
                    [t],
                    |r| r.get(0),
                )
                .unwrap_or(0);
            assert!(n > 0, "missing table: {t}");
        }
    }

    #[test]
    fn schema_version_is_semver_like() {
        assert_eq!(SCHEMA_VERSION.split('.').count(), 3, "{SCHEMA_VERSION}");
    }

    /// 回归: **增量迁移**。全 DDL 都是 `CREATE TABLE IF NOT EXISTS`, 对已存在的
    /// 旧库一句都不做 —— 新增列若不登记迁移, 老库会报 `no such column`。
    /// 实测踩中过: 加 `ingest_run.customers_upserted` 时, 老库直接构建失败。
    #[test]
    fn additive_migration_adds_missing_column_to_existing_table() {
        let conn = Connection::open_in_memory().expect("in-memory db");
        // 造一个"旧库": 只建旧版 ingest_run, 故意缺 customers_upserted
        conn.execute_batch(
            "CREATE TABLE ingest_run (
                run_id INTEGER PRIMARY KEY, started_at TEXT NOT NULL,
                source_root TEXT NOT NULL, schema_version TEXT NOT NULL,
                assets_indexed INTEGER DEFAULT 0, products_upserted INTEGER DEFAULT 0,
                variants_upserted INTEGER DEFAULT 0, prices_upserted INTEGER DEFAULT 0,
                rules_upserted INTEGER DEFAULT 0, chunks_upserted INTEGER DEFAULT 0,
                errors INTEGER DEFAULT 0, notes TEXT);",
        )
        .expect("legacy table");
        let before: i64 = conn
            .query_row(
                "SELECT count(*) FROM pragma_table_info('ingest_run') WHERE name='customers_upserted'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(before, 0, "前置条件: 旧库确实缺这一列");

        super::apply_migrations(&conn).expect("migration");
        super::apply_migrations(&conn).expect("migration 幂等");

        let after: i64 = conn
            .query_row(
                "SELECT count(*) FROM pragma_table_info('ingest_run') WHERE name='customers_upserted'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(after, 1, "迁移后列必须存在");
        // 迁移后写入必须能用新列
        conn.execute("INSERT INTO ingest_run(started_at,source_root,schema_version,customers_upserted) VALUES('t','r','1',7)", [])
            .expect("写入新列");
        let n: i64 = conn
            .query_row("SELECT customers_upserted FROM ingest_run", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 7);
    }
}

#[cfg(test)]
mod dedup_tests {
    use super::dedup_repair;
    use rusqlite::Connection;

    /// 建一个**没有 UNIQUE** 的旧版 price_rule, 灌入含重复的数据。
    fn legacy_db(rows: usize) -> Connection {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            r#"CREATE TABLE variant(variant_id TEXT PRIMARY KEY, product_id TEXT);
               CREATE TABLE supplier(supplier_id TEXT PRIMARY KEY, name TEXT);
               CREATE TABLE price_rule(
                   rule_id INTEGER PRIMARY KEY, variant_id TEXT NOT NULL, supplier_id TEXT NOT NULL,
                   rule_code TEXT NOT NULL, rule_label TEXT NOT NULL, rule_kind TEXT NOT NULL,
                   amount REAL, raw_text TEXT NOT NULL, as_of TEXT NOT NULL,
                   source_file TEXT NOT NULL, source_row INTEGER NOT NULL);
               INSERT INTO variant VALUES('v1','p1');
               INSERT INTO supplier VALUES('s1','爱阀');"#,
        ).unwrap();
        for i in 0..rows {
            conn.execute(
                "INSERT INTO price_rule(rule_id,variant_id,supplier_id,rule_code,rule_label,
                    rule_kind,amount,raw_text,as_of,source_file,source_row)
                 VALUES(?1,'v1','s1','304(分体式阀杆)加价','304(分体式阀杆)加价','surcharge',
                    ?2,'9','2026-09-15','src.xlsx',3)",
                rusqlite::params![i, if i == rows - 1 { 99.0 } else { 9.0 }],
            ).unwrap();
        }
        conn
    }

    /// 回归: 重复行必须被清掉, 且**保留最新**那行 (max rowid 的值)。
    #[test]
    fn dedup_repair_removes_duplicates_keeping_latest() {
        let conn = legacy_db(4);
        let before: i64 = conn.query_row("SELECT count(*) FROM price_rule", [], |r| r.get(0)).unwrap();
        assert_eq!(before, 4);

        let removed = dedup_repair(&conn).unwrap();
        assert_eq!(removed, 3, "应删掉 3 条重复");

        let after: i64 = conn.query_row("SELECT count(*) FROM price_rule", [], |r| r.get(0)).unwrap();
        assert_eq!(after, 1);
        let amount: f64 = conn.query_row("SELECT amount FROM price_rule", [], |r| r.get(0)).unwrap();
        assert_eq!(amount, 99.0, "必须保留最后写入 (最新) 的值");

        // 重建后表上必须真的有 UNIQUE —— 重复插入必须被数据库拒绝,
        // 否则下次重建又会长回去 (这正是本修复要防的复发路径)。
        let dup = conn.execute(
            "INSERT INTO price_rule(rule_id,variant_id,supplier_id,rule_code,rule_label,
                rule_kind,amount,raw_text,as_of,source_file,source_row)
             VALUES(99,'v1','s1','304(分体式阀杆)加价','x','surcharge',1,'9','2026-09-15','s',1)",
            [],
        );
        assert!(dup.is_err(), "重复键必须被 UNIQUE 拒绝, 否则行数会重新长起来");
    }

    /// 幂等: 无重复时零改动、零删除。
    #[test]
    fn dedup_repair_is_noop_when_no_duplicates() {
        let conn = legacy_db(1);
        assert_eq!(dedup_repair(&conn).unwrap(), 0);
        let n: i64 = conn.query_row("SELECT count(*) FROM price_rule", [], |r| r.get(0)).unwrap();
        assert_eq!(n, 1);
    }
}

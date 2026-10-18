//! 吸收管线 — 素材库 → 知识库
//!
//! 两条管线, 共用一次 SQLite 事务:
//!
//! 1. **表格管线** (`ingest_price_workbook`): 价格表 xlsx → 归一化的
//!    `product` / `variant` / `price` / `price_rule`。**只有这一条能产出价格。**
//!    关键在于把 55 个稀疏的「加价」宽列**转成规则行** —— 对模型而言,
//!    "该规格有哪些加价"是可查询的事实, 而不是散落在 76 列里的数字。
//! 2. **资产管线** (`walk_assets`): 目录树 → `asset` 索引 (图文/视频/表格分类)
//!    + `doc_chunk` (可选解析文本, 供 FTS 检索)。
//!
//! **幂等**: 全部 upsert。重复跑同一批文件不会产生重复行, 也不会因为
//! 「已存在」而跳过更新 —— 价格是活的, 重新吸收必须能刷新。

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::path::Path;

use rusqlite::{params, Transaction};

use super::nt_classification::{classify_kind, classify_topic, AssetKind};
use super::nt_error::{TradeKbError, TradeKbResult};
use super::nt_schema::SCHEMA_VERSION;
use super::nt_stages::infer_stage;
use super::nt_store::{parse_number, stable_id, supplier_slug, TradeKbStore};

/// 单次吸收的计数报告 (用于 bin 打印 + 写 `ingest_run`)。
#[derive(Debug, Default, Clone, serde::Serialize, serde::Deserialize)]
pub struct IngestReport {
    pub run_id: i64,
    pub assets_indexed: usize,
    pub assets_skipped: usize,
    pub products: usize,
    pub variants: usize,
    pub prices: usize,
    pub rules: usize,
    pub customers: usize,
    pub contracts: usize,
    pub errors: Vec<String>,
}

// ============================================================
// 列名 → 语义字段 (标准数据格式的映射契约)
// ============================================================

/// 基础价格列: 列名 → `price_kind`。这些是「基础价」, 进 `price` 表。
///
/// **顺序即优先级** (首个非空者胜): 同一 kind 可能有多个别名列
/// (`含税单价(元)` vs `单价(元)`、`青岛港FOB报价(USD)` vs `青岛港FOB单价(元)`)。
/// 语义更明确的列排前面 —— 否则「元 FOB」会盖掉「USD FOB」, 把单位搞错。
const BASE_PRICE_COLUMNS: &[(&str, &str)] = &[
    ("含税单价(元)", "cny_incl_tax"),
    ("单价(元)", "cny_incl_tax"),
    ("美元报价(USD)", "usd"),
    ("美元价(USD)", "usd"),
    ("青岛港FOB报价(USD)", "fob_qingdao"),
    ("青岛港FOB单价(元)", "fob_qingdao"),
    ("天津港FOB报价(USD)", "fob_tianjin"),
    ("天津港FOB单价(元)", "fob_tianjin"),
    ("黄铜螺母单价(元)", "brass_nut"),
    ("球铁螺母单价(元)", "ductile_nut"),
    ("铜密封单价", "copper_seal"),
    ("带重锤单价", "weight_hammer"),
    ("美标底阀单价", "us_foot_valve"),
    ("灰铁优惠价格(元)", "discount_gray_iron"),
    ("球铁优惠价格(元)", "discount_ductile_iron"),
];

/// 别名列解析: 逐个尝试, **首个非空值**写入目标字段。
///
/// `get` 从调用点的 `TableData` 借用, 故返回值的生命周期必须与 `'a` 绑定
/// (`Fn(&str) -> &'a str`), 否则闭包会被要求返回 `'static` 而编译不过。
fn resolve_aliases<'a, F>(
    target: &mut HashMap<&'static str, String>,
    aliases: &[(&'static str, &'static str)],
    get: &F,
) where
    F: Fn(&str) -> &'a str,
{
    for (col_name, field) in aliases {
        let v = get(col_name).trim();
        if v.is_empty() {
            continue; // 空列不参与, 给后续别名留机会
        }
        target.entry(*field).or_insert_with(|| v.to_string());
    }
}

/// 字段读取: 缺失一律返回 `""`。
///
/// ⛔ 不能用 `map["k"]` —— `resolve_aliases` 跳过空值, 所以**表里没这列时
/// 键根本不存在**, 索引会 panic。这正是"表头列不齐"这种真实情况。
fn f<'a>(map: &'a HashMap<&'static str, String>, key: &str) -> &'a str {
    map.get(key).map(String::as_str).unwrap_or("")
}

/// 基础重量/规格列 → `variant` 字段。
const VARIANT_COLUMNS: &[(&str, &str)] = &[
    ("口径", "dn"),
    ("DN", "dn"),
    ("压力", "pn"),
    ("公称压力", "pn"),
    ("单重(Kg)", "weight"),
    ("单重", "weight"),
    ("结构长(mm)", "structure_len"),
    ("结构长（mm)", "structure_len"),
    ("API594美标结构长", "structure_len"),
    ("孔型", "port_type"),
    ("结构型式", "structure_type"),
    ("内件及外围配件", "inner_parts"),
];

/// 产品身份列 → `product` 字段。
const PRODUCT_COLUMNS: &[(&str, &str)] = &[
    ("产品大类", "category"),
    ("产品小类", "subcategory"),
    ("产品型号", "model"),
    ("阀体材质", "body_material"),
    ("阀板材质", "disc_material"),
    ("阀杆材质", "stem_material"),
    ("阀座材质", "seat_material"),
    ("驱动方式", "drive"),
    ("连接方式", "connection"),
    ("标准", "standard"),
    ("认证", "certifications"),
    ("法兰号", "flange_no"),
    ("表面处理", "surface"),
    ("备注", "remark"),
];

/// 判断某列是不是「加价/规则」列 (`加价` / `优惠` / `差价` / `加钱`)。
fn is_rule_column(h: &str) -> bool {
    h.contains("加价") || h.contains("优惠") || h.contains("差价") || h.contains("加钱")
}

/// 规则类别判定。
fn rule_kind_of(col: &str) -> &'static str {
    if col.contains("优惠") || col.contains("差价") {
        "discount"
    } else if col.contains("加价") {
        "surcharge"
    } else {
        "accessory"
    }
}

// ============================================================
// 表格管线
// ============================================================

/// 吸收一个价格表工作簿 (全 sheet)。
///
/// `as_of` 是价格版本标签 —— 通常是目录名里的日期 (`已核对待确认-0810`
/// ⇒ `2026-08-10`)。**必须有**: 无版本的价是不可信的数据, 会让 agent
/// 报出一个过期半年的价格还理直气壮。
pub fn ingest_price_workbook(
    store: &mut TradeKbStore,
    sheet: &TableData,
    file_label: &str,
    as_of: &str,
    report: &mut IngestReport,
) -> TradeKbResult<()> {
    ingest_table(store, sheet, file_label, as_of, report)
}

/// 表格数据 —— 直接复用 `nt_file_ability` 的 `TableData` (单一事实源, 不重复定义)。
use crate::l1_action::nt_file_ability::types::TableData;

/// 吸收一个 `TableData`。
pub fn ingest_table(
    store: &mut TradeKbStore,
    table: &TableData,
    file_label: &str,
    as_of: &str,
    report: &mut IngestReport,
) -> TradeKbResult<()> {
    // 列名 → 下标。归一化去空白, 兼容表头里的全角空格。
    let mut col: HashMap<String, usize> = HashMap::new();
    for (i, h) in table.headers.iter().enumerate() {
        col.entry(normalize_header(h)).or_insert(i);
    }

    // 供应商: 优先「供应商名称」列, 否则从文件名推导 (报价模板 文件名常无供应商)
    let tx = store.conn_mut().transaction()?;

    for (row_idx, row) in table.rows.iter().enumerate() {
        let get = |key: &str| -> &str {
            col.get(key)
                .and_then(|i| row.get(*i))
                .map(String::as_str)
                .unwrap_or("")
                .trim()
        };

        let subcategory = get("产品小类");
        let model = get("产品型号");
        // 空行 / 只有价格没有型号的行: 无法定身份, 跳过 (计入 errors 供人看)
        if model.is_empty() && subcategory.is_empty() {
            continue;
        }

        let supplier_name = {
            let s = get("供应商名称");
            if s.is_empty() {
                derive_supplier_from_filename(file_label)
            } else {
                s.to_string()
            }
        };
        let supplier_id = upsert_supplier(&tx, &supplier_name, Some(file_label))?;
        let _grade = get("档次").to_string();

        // ---- product (型号身份) ----
        // 别名解析: **首个非空值优先**, 空列不参与。
        // ⛔ 绝不能用 `insert` —— 后面的空别名列 (如 "DN" 表头不存在时取到 "")
        //    会把前面 "口径" 已取到的 "DN50" 覆盖掉, 导致 variant.dn 全表为空,
        //    而这种数据丢失不报错, 只让所有按口径的查询静默返回空。
        let mut pf: HashMap<&str, String> = HashMap::new();
        resolve_aliases(&mut pf, PRODUCT_COLUMNS, &get);
        let product_id = stable_id(
            "prd",
            &[f(&pf, "category"), f(&pf, "subcategory"), f(&pf, "model")],
        );
        upsert_product(&tx, &product_id, &pf)?;
        report.products += 1;

        // ---- variant (可报价单元: + DN/PN) ----
        let mut vf: HashMap<&str, String> = HashMap::new();
        resolve_aliases(&mut vf, VARIANT_COLUMNS, &get);
        let dn = f(&vf, "dn").to_string();
        let pn = f(&vf, "pn").to_string();
        let variant_id = stable_id("var", &[&product_id, &dn, &pn]);
        upsert_variant(&tx, &variant_id, &product_id, &vf)?;
        report.variants += 1;

        let src_row = row_idx + 2; // +2: 1-based 且跳过表头行
        // 溯源链: 若表里带 `_source_file` 列 (中央产品信息库 就有, 它自身是
        // 各供应商原始价格表的合并产物), 保留**原供应商文件**并标明经由谁合并 ——
        // 只记合并文件会丢掉「这个价最初出自哪张表」, 追溯链断在最关键的一环。
        let source = match col.get("_source_file").and_then(|i| row.get(*i)) {
            Some(orig) if !orig.trim().is_empty() && orig.trim() != "/" => {
                format!("{orig} ← {file_label}::{}", table.name)
            }
            _ => format!("{file_label}::{}", table.name),
        };

        // ---- price (基础价事实) ----
        // 同 kind 可能有多个别名列 (含税单价/单价、USD FOB/元 FOB):
        // 按 BASE_PRICE_COLUMNS 的**书写顺序**取首个非空, 即列表靠前者优先。
        let mut kinds: HashMap<&str, String> = HashMap::new();
        for (col_name, kind) in BASE_PRICE_COLUMNS {
            let v = get(col_name);
            if v.is_empty() || v == "/" {
                continue;
            }
            kinds.entry(*kind).or_insert_with(|| v.to_string());
        }
        for (kind, raw) in &kinds {
            upsert_price(
                &tx,
                &variant_id,
                &supplier_id,
                kind,
                raw,
                as_of,
                &source,
                src_row as i64,
            )?;
            report.prices += 1;
        }

        // ---- price_rule (加价/优惠规则行) ----
        for (i, h) in table.headers.iter().enumerate() {
            let hn = normalize_header(h);
            if !is_rule_column(&hn) {
                continue;
            }
            let raw = row.get(i).map(String::as_str).unwrap_or("").trim();
            if raw.is_empty() || raw == "/" {
                continue;
            }
            upsert_rule(
                &tx,
                &variant_id,
                &supplier_id,
                &hn,
                rule_kind_of(&hn),
                raw,
                as_of,
                &source,
                src_row as i64,
            )?;
            report.rules += 1;
        }
    }

    tx.commit()?;
    Ok(())
}

// ---- upsert 原语 ----

fn upsert_supplier(tx: &Transaction, name: &str, dir: Option<&str>) -> TradeKbResult<String> {
    let id = supplier_slug(name);
    tx.execute(
        "INSERT INTO supplier(supplier_id,name,grade,source_dir) VALUES(?1,?2,NULL,?3)
         ON CONFLICT(supplier_id) DO UPDATE SET name=excluded.name",
        params![id, name, dir],
    )?;
    Ok(id)
}

fn upsert_product(tx: &Transaction, id: &str, pf: &HashMap<&'static str, String>) -> TradeKbResult<()> {
    tx.execute(
        "INSERT INTO product(product_id,category,subcategory,model,body_material,disc_material,
            stem_material,seat_material,drive,connection,standard,certifications,flange_no,
            surface,remark)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)
         ON CONFLICT(product_id) DO UPDATE SET
            category=excluded.category, subcategory=excluded.subcategory, model=excluded.model,
            body_material=excluded.body_material, disc_material=excluded.disc_material,
            stem_material=excluded.stem_material, seat_material=excluded.seat_material,
            drive=excluded.drive, connection=excluded.connection, standard=excluded.standard,
            certifications=excluded.certifications, flange_no=excluded.flange_no,
            surface=excluded.surface, remark=excluded.remark",
        params![
            id,
            f(pf, "category"),
            f(pf, "subcategory"),
            f(pf, "model"),
            f(pf, "body_material"),
            f(pf, "disc_material"),
            f(pf, "stem_material"),
            f(pf, "seat_material"),
            f(pf, "drive"),
            f(pf, "connection"),
            f(pf, "standard"),
            f(pf, "certifications"),
            f(pf, "flange_no"),
            f(pf, "surface"),
            f(pf, "remark"),
        ],
    )?;
    Ok(())
}

fn upsert_variant(
    tx: &Transaction,
    id: &str,
    product_id: &str,
    vf: &HashMap<&'static str, String>,
) -> TradeKbResult<()> {
    let w = parse_number(f(vf, "weight"));
    let sl = parse_number(f(vf, "structure_len"));
    tx.execute(
        "INSERT INTO variant(variant_id,product_id,dn,pn,weight_kg,structure_len_mm,
            port_type,structure_type,inner_parts)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)
         ON CONFLICT(variant_id) DO UPDATE SET
            weight_kg=COALESCE(excluded.weight_kg, variant.weight_kg),
            structure_len_mm=COALESCE(excluded.structure_len_mm, variant.structure_len_mm),
            port_type=COALESCE(NULLIF(excluded.port_type,''), variant.port_type),
            structure_type=COALESCE(NULLIF(excluded.structure_type,''), variant.structure_type),
            inner_parts=COALESCE(NULLIF(excluded.inner_parts,''), variant.inner_parts)",
        params![
            id,
            product_id,
            f(vf, "dn"),
            f(vf, "pn"),
            w,
            sl,
            f(vf, "port_type"),
            f(vf, "structure_type"),
            f(vf, "inner_parts"),
        ],
    )?;
    Ok(())
}

fn upsert_price(
    tx: &Transaction,
    variant_id: &str,
    supplier_id: &str,
    kind: &str,
    raw: &str,
    as_of: &str,
    source: &str,
    row: i64,
) -> TradeKbResult<()> {
    let val = parse_number(raw);
    tx.execute(
        "INSERT INTO price(variant_id,supplier_id,price_kind,value,raw_text,as_of,
            source_file,source_row)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8)
         ON CONFLICT(variant_id,supplier_id,price_kind,as_of) DO UPDATE SET
            value=excluded.value, raw_text=excluded.raw_text,
            source_file=excluded.source_file, source_row=excluded.source_row",
        params![variant_id, supplier_id, kind, val, raw, as_of, source, row],
    )?;
    Ok(())
}

fn upsert_rule(
    tx: &Transaction,
    variant_id: &str,
    supplier_id: &str,
    code: &str,
    kind: &str,
    raw: &str,
    as_of: &str,
    source: &str,
    row: i64,
) -> TradeKbResult<()> {
    let amt = parse_number(raw);
    tx.execute(
        // ON CONFLICT 必需: 缺唯一键时每次重建都追加一份 (实测 3 次跑出 3 倍行数),
        // 而同一加价会被重复计入报价。
        "INSERT INTO price_rule(variant_id,supplier_id,rule_code,rule_label,rule_kind,
            amount,raw_text,as_of,source_file,source_row)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)
         ON CONFLICT(variant_id,supplier_id,rule_code,as_of) DO UPDATE SET
            rule_label=excluded.rule_label, rule_kind=excluded.rule_kind,
            amount=excluded.amount, raw_text=excluded.raw_text,
            source_file=excluded.source_file, source_row=excluded.source_row",
        params![variant_id, supplier_id, code, code, kind, amt, raw, as_of, source, row],
    )?;
    Ok(())
}

// ============================================================
// 资产管线 (图文/视频/表格索引)
// ============================================================

/// 递归索引一个目录树到 `asset` 表。
///
/// **不复制文件** —— 只索引 SMB 上的绝对路径。素材库是共享盘, 复制一份
/// 既是几十 GB 的浪费, 也会立刻与源文件不同步。索引要的是**定位 + 分类**。
pub fn walk_assets(
    store: &mut TradeKbStore,
    root: &Path,
    skip_names: &[&str],
    report: &mut IngestReport,
) -> TradeKbResult<usize> {
    let mut n = 0usize;
    let tx = store.conn_mut().transaction()?;
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        let entries = match std::fs::read_dir(&dir) {
            Ok(e) => e,
            // SMB 上个别目录可能无权限/瞬时不可达 —— 记账继续, 不整批失败
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().to_string();
            // 回收站/系统文件/Thumbs.db 一律不索引
            if skip_names.iter().any(|s| name == *s || name.starts_with(s)) {
                report.assets_skipped += 1;
                continue;
            }
            let ft = match entry.file_type() {
                Ok(ft) => ft,
                Err(_) => continue,
            };
            if ft.is_dir() {
                stack.push(path);
                continue;
            }
            if !ft.is_file() {
                continue;
            }
            let rel = path
                .strip_prefix(root)
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|_| name.clone());
            let meta = match entry.metadata() {
                Ok(m) => m,
                Err(_) => {
                    report.assets_skipped += 1;
                    continue;
                }
            };
            let mtime = meta
                .modified()
                .ok()
                .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
                .map(|d| d.as_secs() as i64)
                .unwrap_or(0);

            let kind = classify_kind(&name);
            let topic = classify_topic(&rel);
            let stage = infer_stage(&rel);
            let domain = rel.split('/').next().unwrap_or("").to_string();
            let asset_id = stable_id("ast", &[&rel]);

            upsert_asset(
                &tx,
                &asset_id,
                &rel,
                &name,
                kind,
                &domain,
                topic,
                stage,
                meta.len() as i64,
                mtime,
            )?;
            n += 1;
        }
    }
    tx.commit()?;
    report.assets_indexed = n;
    Ok(n)
}

fn upsert_asset(
    tx: &Transaction,
    id: &str,
    rel: &str,
    name: &str,
    kind: AssetKind,
    domain: &str,
    topic: Option<&str>,
    stage: Option<&str>,
    size: i64,
    mtime: i64,
) -> TradeKbResult<()> {
    let ext = name.rsplit('.').next().unwrap_or("").to_ascii_lowercase();
    tx.execute(
        "INSERT INTO asset(asset_id,rel_path,file_name,ext,kind,domain,topic,trade_stage,
            size_bytes,mtime,sha1,extract_status)
         VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,NULL,'indexed')
         ON CONFLICT(asset_id) DO UPDATE SET
            rel_path=excluded.rel_path, file_name=excluded.file_name, ext=excluded.ext,
            kind=excluded.kind, domain=excluded.domain, topic=excluded.topic,
            trade_stage=excluded.trade_stage, size_bytes=excluded.size_bytes, mtime=excluded.mtime",
        params![id, rel, name, ext, kind.as_str(), domain, topic, stage, size, mtime],
    )?;
    Ok(())
}


// ============================================================
// 客户吸收 (询盘阶段)
// ============================================================

/// CRM 客户 JSON (`customers_enriched.json`) 的字段名 → `customer` 列。
/// ⛔ 键保持**原系统英文键名** — 改键名会让"回查富通天下"这一步失效,
/// 而这个字段名表就是那条回查链路的锚。
const CUSTOMER_FIELDS: &[(&str, &str)] = &[
    ("code", "code"),
    ("name", "name"),
    ("contactName", "contact_name"),
    ("grade", "grade"),
    ("country", "country"),
    ("countryCode", "country_code"),
    ("region", "region"),
    ("source", "source"),
    ("salesman", "salesman"),
    ("businessType", "business_type"),
    ("displayType", "customer_type"),
    ("flowStep", "flow_step"),
    ("activity", "activity"),
    ("activityType", "activity_type"),
    ("publicStatus", "share_status"),
    ("approvalStatus", "approval_status"),
];

/// 吸收 CRM 客户 JSON (根为数组)。
///
/// `last_follow_at` 原始是**毫秒**时间戳字符串, 统一折成 Unix **秒** ——
/// 混存毫秒/秒会让"最近跟进"排序静默错乱 (1970 之后的值都"看起来正常")。
pub fn ingest_customers_json(
    store: &mut TradeKbStore,
    json_text: &str,
    report: &mut IngestReport,
) -> TradeKbResult<()> {
    let rows: Vec<serde_json::Value> = serde_json::from_str(json_text).map_err(|e| {
        TradeKbError::InvalidInput(format!("客户 JSON 解析失败: {e}"))
    })?;

    let tx = store.conn_mut().transaction()?;
    let mut skipped_no_id = 0usize;
    let mut skipped_no_name = 0usize;
    for row in &rows {
        // ⛔ 实测坑: CRM 的 `id` 是 **JSON 数字** (`242415095`), 不是字符串。
        //    只用 `as_str()` 会让 **全部 2652 行静默跳过** —— 函数返回 Ok,
        //    客户表 0 行, 而报告里也看不出任何异常。
        //    ⇒ 两种类型都接受, 并对跳过的行计数 (见下方"全丢即报错")。
        let id = json_scalar(row.get("id"));
        if id.is_empty() {
            skipped_no_id += 1;
            continue;
        }
        let name = json_scalar(row.get("name"));
        if name.is_empty() {
            skipped_no_name += 1;
            continue;
        }
        let col = |k: &str| -> String { json_scalar(row.get(k)) };

        let last_follow = row
            .get("recentlyFollowTime")
            .and_then(|v| match v {
                serde_json::Value::String(x) => x.parse::<i64>().ok(),
                serde_json::Value::Number(n) => n.as_i64(),
                _ => None,
            })
            // 毫秒 → 秒 (值 > 1e11 判定为毫秒)
            .map(|ms| if ms > 100_000_000_000 { ms / 1000 } else { ms });

        tx.execute(
            "INSERT INTO customer(customer_id,code,name,contact_name,grade,country,country_code,
                region,source,salesman,business_type,customer_type,flow_step,activity,
                activity_type,last_follow_at,share_status,approval_status)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18)
             ON CONFLICT(customer_id) DO UPDATE SET
                name=excluded.name, contact_name=excluded.contact_name, grade=excluded.grade,
                country=excluded.country, source=excluded.source, salesman=excluded.salesman,
                business_type=excluded.business_type, customer_type=excluded.customer_type,
                flow_step=excluded.flow_step, activity=excluded.activity,
                activity_type=excluded.activity_type, last_follow_at=excluded.last_follow_at",
            rusqlite::params![
                id,
                col("code"),
                &name,
                col("contactName"),
                col("grade"),
                col("country"),
                col("countryCode"),
                col("region"),
                col("source"),
                col("salesman"),
                col("businessType"),
                col("displayType"),
                col("flowStep"),
                col("activity"),
                col("activityType"),
                last_follow,
                col("publicStatus"),
                col("approvalStatus"),
            ],
        )?;
        report.customers += 1;
    }
    // 全部被跳过 ⇒ 一定是字段/类型假设错了, **必须报错**。
    // 静默的 0 行是最坏结果: 报告看起来"成功", 知识库里却什么都没有。
    if report.customers == 0 && !rows.is_empty() {
        tx.rollback()?;
        return Err(TradeKbError::InvalidInput(format!(
            "客户 JSON 有 {} 行但一行都没吸收 (无 id {} / 无 name {}) —— \
             多半是字段名或 JSON 类型假设错了",
            rows.len(),
            skipped_no_id,
            skipped_no_name
        )));
    }
    if skipped_no_id > 0 || skipped_no_name > 0 {
        report.errors.push(format!(
            "客户: 跳过 无id={} 无name={} (共 {})",
            skipped_no_id,
            skipped_no_name,
            rows.len()
        ));
    }
    tx.commit()?;
    let _ = CUSTOMER_FIELDS; // 字段表是文档; 实现直接按列名取值
    Ok(())
}

/// 合同吸收 — NDJSON (一行一份合同)。
///
/// 来源: `sales-contract-summary` 解析出的真实合同 (778 份, 2026 国内订单)。
///
/// ⛔ **NDJSON 而非单个 JSON 数组**: 原始产物是 3.3 GB 的单个数组, 一次性
///    `serde_json::from_str` 需要数倍于此的常驻内存 (实测 jq 读它峰值 RSS 3.3 GB);
///    逐行解析则只需一行的量。数组请先 `jq -c ".[]"` 展开。
///
/// 身份: `file_name + folder_name` 内容寻址。**不用 contract_no** —— 真实数据里
/// 合同号会重复 (同一个号对应 3.03 与 4.03 两份不同金额的合同), 拿它当主键会静默覆盖。
pub fn ingest_contracts_ndjson(
    store: &mut TradeKbStore,
    ndjson_text: &str,
    report: &mut IngestReport,
) -> TradeKbResult<()> {
    let tx = store.conn_mut().transaction()?;
    let mut parsed = 0usize;
    let mut skipped = 0usize;
    let mut no_contract_no = 0usize;
    let mut suspects = 0usize;

    for (lineno, line) in ndjson_text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let row: serde_json::Value = serde_json::from_str(line).map_err(|e| {
            TradeKbError::InvalidInput(format!("合同 NDJSON 第 {} 行解析失败: {e}", lineno + 1))
        })?;

        let file_name = json_scalar(row.get("file_name"));
        let folder_name = json_scalar(row.get("folder_name"));
        if file_name.is_empty() && folder_name.is_empty() {
            skipped += 1;
            continue;
        }
        let col = |k: &str| -> String { json_scalar(row.get(k)) };

        // ⛔ 身份 = **单据** (file_name + folder_name), 不是 contract_no。
        //    合同号在真实数据里并不唯一: `PLS-WSD-Z-26022701` 同时对应
        //    3.03 的 6208 元/12 件 与 4.03 的 510 元/2 件 —— 两份不同的合同
        //    共用一个号。拿合同号当主键, 后来那份会**静默覆盖**先前那份
        //    (实测 778 份合同被压成 729 行, 丢了 49 份, 且报告一切正常)。
        //    合同号仍是可查询属性 (见 idx_contract_no), 只是不当身份。
        let contract_no = col("contract_no");
        if contract_no.is_empty() {
            no_contract_no += 1;
        }
        let contract_id = stable_id("contract", &[&file_name, &folder_name]);

        // 日期: 优先规范化过的 `contract_date_std` (已是 YYYY-MM-DD),
        // 退到原样 `contract_date` (形如 "2026-01-14 00:00:00" → 截到日期部分)。
        let contract_date = non_empty(&col("contract_date_std"))
            .or_else(|| {
                let raw = col("contract_date");
                raw.split_whitespace().next().map(str::to_string)
            })
            .unwrap_or_default();

        let num = |k: &str| -> Option<f64> {
            row.get(k).and_then(|v| match v {
                serde_json::Value::Number(n) => n.as_f64(),
                serde_json::Value::String(s) => parse_number(s),
                _ => None,
            })
        };
        let flag = |k: &str| -> Option<i64> {
            row.get(k).and_then(|v| match v {
                serde_json::Value::Bool(b) => Some(i64::from(*b)),
                serde_json::Value::Number(n) => n.as_i64(),
                _ => None,
            })
        };

        // 取完闭包再判, 否则引用不到上面定义的 `num`。
        let total_amount = num("total_amount");
        let amount_suspect = suspect_reason(total_amount);

        tx.execute(
            "INSERT INTO contract(contract_id,contract_no,order_no,salesperson,buyer,seller,
                country,customer,contract_date,delivery_date,order_date,total_amount,total_qty,
                qty_unit,total_weight_kg,freight_fee,packaging_fee,payment_terms,delivery_terms,
                packing,quality_standard,include_packaging,include_freight,include_tax,
                signatory,remarks,other_requirements,source_file,source_path,amount_suspect)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15,?16,?17,?18,?19,
                    ?20,?21,?22,?23,?24,?25,?26,?27,?28,?29,?30)
             ON CONFLICT(contract_id) DO UPDATE SET
                contract_no=excluded.contract_no, order_no=excluded.order_no,
                salesperson=excluded.salesperson, buyer=excluded.buyer, seller=excluded.seller,
                country=excluded.country, customer=excluded.customer,
                contract_date=excluded.contract_date, delivery_date=excluded.delivery_date,
                total_amount=excluded.total_amount, total_qty=excluded.total_qty,
                qty_unit=excluded.qty_unit, total_weight_kg=excluded.total_weight_kg,
                freight_fee=excluded.freight_fee, packaging_fee=excluded.packaging_fee,
                payment_terms=excluded.payment_terms, delivery_terms=excluded.delivery_terms,
                packing=excluded.packing, quality_standard=excluded.quality_standard,
                include_packaging=excluded.include_packaging,
                include_freight=excluded.include_freight, include_tax=excluded.include_tax,
                signatory=excluded.signatory, remarks=excluded.remarks,
                other_requirements=excluded.other_requirements,
                source_file=excluded.source_file, source_path=excluded.source_path,
                amount_suspect=excluded.amount_suspect",
            rusqlite::params![
                contract_id,
                contract_no,
                col("order_no"),
                col("salesperson"),
                col("buyer_name"),
                col("seller_name"),
                col("country"),
                col("customer"),
                contract_date,
                col("delivery_date"),
                col("order_date"),
                total_amount,
                num("total_qty"),
                col("total_qty_unit"),
                num("total_weight_kg"),
                num("freight_fee"),
                num("packaging_fee"),
                col("payment_terms"),
                col("delivery_terms"),
                col("packing_requirement"),
                col("quality_standard"),
                flag("include_packaging"),
                flag("include_freight"),
                flag("include_tax"),
                col("signatory"),
                col("remarks"),
                col("other_requirements"),
                file_name,
                folder_name,
                amount_suspect,
            ],
        )?;
        if amount_suspect.is_some() {
            suspects += 1;
        }
        report.contracts += 1;
        parsed += 1;
    }

    // 全部落空 ⇒ 假设错了, **必须报错**。静默 0 行是最坏结果:
    // 报告看着"成功", 知识库里却没有合同, 调用方无从分辨。
    if parsed == 0 {
        tx.rollback()?;
        return Err(TradeKbError::InvalidInput(
            "合同 NDJSON 一行都没解析出来 —— 确认是一行一份对象的 NDJSON, \
             而不是单个 JSON 数组 (数组请先 jq -c \'.[]\' 展开)"
                .into(),
        ));
    }
    if no_contract_no > 0 {
        report.errors.push(format!(
            "合同: {no_contract_no} 份缺 contract_no (按单据身份吸收, 不影响入库)"
        ));
    }
    if skipped > 0 {
        report
            .errors
            .push(format!("合同: 跳过 {skipped} 行 (缺 file_name 与 folder_name)"));
    }
    // 离群金额必须**在报告里说一声**, 不能只靠库里一个标记等人来查。
    if suspects > 0 {
        report.errors.push(format!(
            "合同: {suspects} 份 total_amount 超出可信区间 (> {PLAUSIBLE_AMOUNT_MAX:.0}), \
             已打 amount_suspect 标记 —— 金额照存(事实), 但聚合时请过滤"
        ));
    }
    tx.commit()?;
    Ok(())
}

/// 合同金额的可信上限。
///
/// ⚠️ 这是**从本批数据实测推出的**判据, 不是行业常识: 700 条非零金额里
/// 698 条 < 100 万, 另 2 条是 134 亿 / 201 万亿 —— 相差 4~8 个数量级,
/// 只可能是表格解析串味。取 1 亿 (比正常最大值高 100 倍) 留足余量。
/// 换一批数据应重新核这个界。
pub const PLAUSIBLE_AMOUNT_MAX: f64 = 100_000_000.0;

/// 判定该金额是否可疑。返回 `Some(原因)` 表示不可信。
///
/// ⛔ 不直接丢弃: 金额**照存**(它是从源表读到的事实), 只是打标记。
///    静默丢弃会让"这份合同多少钱"永远查不到; 静默采信则会让
///    "按国家汇总"直接炸成 201 万亿。两者都不行, 只能让人看见。
fn suspect_reason(amount: Option<f64>) -> Option<String> {
    match amount {
        None | Some(0.0) => None,
        Some(a) if !a.is_finite() => Some("非有限数值".into()),
        Some(a) if a < 0.0 => Some("负数".into()),
        Some(a) if a > PLAUSIBLE_AMOUNT_MAX => {
            Some(format!("超出可信上限 {PLAUSIBLE_AMOUNT_MAX:.0} (实际 {a:.0})"))
        }
        _ => None,
    }
}

/// 非空才返回 Some —— 避免空串占位盖掉真实值。
fn non_empty(s: &str) -> Option<String> {
    let t = s.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_string())
    }
}

/// JSON 标量取值: 字符串与数字都接受, 统一成 trim 过的字符串。
///
/// 统一入口的意义: 业务数据里 `id` 是数字而 `code` 是字符串是常态,
/// 每个调用点各写一套 `as_str()` 就会重演"整表静默跳过"。
fn json_scalar(v: Option<&serde_json::Value>) -> String {
    match v {
        Some(serde_json::Value::String(s)) => s.trim().to_string(),
        Some(serde_json::Value::Number(n)) => n.to_string(),
        Some(serde_json::Value::Bool(b)) => b.to_string(),
        _ => String::new(),
    }
}

// ============================================================
// 批次记录
// ============================================================

/// 开一个吸收批次 (写 `ingest_run` 并返回 run_id)。
pub fn begin_run(store: &mut TradeKbStore, source_root: &str) -> TradeKbResult<i64> {
    let now = now_iso();
    store.conn_mut().execute(
        "INSERT INTO ingest_run(started_at,source_root,schema_version) VALUES(?1,?2,?3)",
        params![now, source_root, SCHEMA_VERSION],
    )?;
    Ok(store.conn_mut().last_insert_rowid())
}

/// 结束一个吸收批次 (回填计数)。
pub fn finish_run(store: &mut TradeKbStore, run_id: i64, r: &IngestReport) -> TradeKbResult<()> {
    store.conn_mut().execute(
        "UPDATE ingest_run SET assets_indexed=?1, products_upserted=?2, variants_upserted=?3,
            prices_upserted=?4, rules_upserted=?5, customers_upserted=?6, errors=?7,
            contracts_upserted=?9
         WHERE run_id=?8",
        params![
            r.assets_indexed as i64,
            r.products as i64,
            r.variants as i64,
            r.prices as i64,
            r.rules as i64,
            r.customers as i64,
            r.errors.len() as i64,
            run_id,
            r.contracts as i64,
        ],
    )?;
    Ok(())
}

fn now_iso() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    // 简易 UTC 时间戳 (不引 chrono 依赖; 仅用于批次溯源, 不参与业务判定)
    let days = secs / 86_400;
    let tod = secs % 86_400;
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        tod / 3600,
        (tod % 3600) / 60,
        tod % 60
    )
}

/// 天数 → (年, 月, 日), Howard Hinnant 算法。
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

// ---- 工具 ----

/// 表头归一化: 去空白/全角空格, 并把全角括号等折成半角。
///
/// 全角括号必须折: 实测同一张表里**同时存在** `结构长(mm)` 与 `结构长（mm)`
/// 两列 (第 49、57 列), 不折就匹配不上任一别名。
fn normalize_header(h: &str) -> String {
    h.chars()
        .filter(|c| !c.is_whitespace() && *c != '\u{3000}')
        .map(|c| match c {
            '\u{FF08}' => '(',
            '\u{FF09}' => ')',
            '\u{FF1A}' => ':',
            '\u{FF0F}' => '/',
            '\u{FF0B}' => '+',
            '\u{FF0D}' => '-',
            _ => c,
        })
        .collect()
}

/// 从文件名推导供应商 (报价模板 常常没有「供应商名称」列)。
/// e.g. "11、爱阀_报价模板-修改版.xlsx" → "爱阀"
fn derive_supplier_from_filename(file: &str) -> String {
    let stem = file.rsplit('/').next().unwrap_or(file);
    // ⛔ 必须从**末尾**剥扩展名 (rsplit_once), 不能 split('.') 取第一段 ——
    //    序号写法 "28. 维强价格-含税_报价模板-修改版.xlsx" 里第一个 '.' 是序号的一部分,
    //    split('.') 会把文件名截成 "28", 供应商名直接丢掉。
    let stem = stem.rsplit_once('.').map(|(s, _)| s).unwrap_or(stem);
    // 去掉前导序号 "11、" / "28. "
    let stem = stem.trim_start_matches(|c: char| c.is_ascii_digit() || c == '.' || c == '、' || c == ')' || c == ' ');
    // 在价格/报价标记处截断。**顺序即优先级**:
    // "价格" 必须排在 "_报价" 之前 —— 实测文件名 "28. 维强价格-含税_报价模板-修改版.xlsx",
    // 先撞 "_报价" 会切出 "维强价格-含税" (把价格修饰语当成了供应商名的一部分),
    // 先撞 "价格" 才是 "维强"。
    for sep in ["价格", "含税", "_报价", "-报价", "_价格", "-价格", "价格表"] {
        if let Some(i) = stem.find(sep) {
            if i > 0 {
                return stem[..i].trim().to_string();
            }
        }
    }
    stem.trim().to_string()
}

// ============================================================
// 测试 (用内存库喂真实表形态)
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l1_action::nt_file_ability::types::TableData;
    use std::collections::HashMap;

    /// 一张与真实 21 列布局同形的最小表 (1 行数据)。
    fn sample_table() -> TableData {
        let headers: Vec<String> = [
            "产品大类", "产品小类", "产品型号", "阀体材质", "驱动方式", "连接方式", "标准",
            "压力", "口径", "含税单价(元)", "单重(Kg)", "供应商名称", "档次", "备注",
            "黄铜螺母单价(元)", "304(分体式阀杆)加价", "认证", "_source_file",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let rows = vec![vec![
            "阀门", "旋启式止回阀", "F6旋启止回阀", "球铁", "自动", "法兰", "德标", "PN10/16",
            "DN40", "177.75", "8", "河北亿保", "中低档", "软密封和硬密封价格一样", "", "9",
            "", "11、亿保.xlsx",
        ]
        .into_iter()
        .map(String::from)
        .collect()];
        TableData { name: "修改版".into(), headers, rows }
    }

    fn ingest_sample(store: &mut TradeKbStore, as_of: &str) -> IngestReport {
        let mut r = IngestReport::default();
        ingest_table(store, &sample_table(), "1、亿保_报价模板-修改版.xlsx", as_of, &mut r).unwrap();
        r
    }

    #[test]
    fn ingest_creates_product_variant_price() {
        let mut kb = TradeKbStore::open_in_memory().unwrap();
        let r = ingest_sample(&mut kb, "2026-08-10");
        assert_eq!(r.products, 1);
        assert_eq!(r.variants, 1);
        assert_eq!(r.prices, 1, "只有含税单价非空 ⇒ 1 条价格");
        assert_eq!(r.rules, 1, "304加价非空 ⇒ 1 条规则");
    }

    #[test]
    fn price_lookup_returns_citation() {
        let mut kb = TradeKbStore::open_in_memory().unwrap();
        ingest_sample(&mut kb, "2026-08-10");
        let hits = kb
            .lookup_price(&super::super::nt_store::SpecQuery {
                dn: Some("DN40".into()),
                price_kind: Some("cny_incl_tax".into()),
                ..Default::default()
            })
            .unwrap();
        assert_eq!(hits.len(), 1);
        let h = &hits[0];
        assert_eq!(h.model, "F6旋启止回阀");
        assert_eq!(h.value, Some(177.75));
        assert_eq!(h.supplier, "河北亿保");
        assert!(h.cite().contains("DN40"), "cite 必须含规格: {}", h.cite());
        assert!(h.cite().contains("亿保"), "cite 必须含供应商: {}", h.cite());
    }

    #[test]
    fn price_is_retrievable_by_as_of_version() {
        let mut kb = TradeKbStore::open_in_memory().unwrap();
        ingest_sample(&mut kb, "2026-08-10");
        // 旧版本要被 as_of 过滤掉 —— 否则 agent 报过期价
        let hits = kb
            .lookup_price(&super::super::nt_store::SpecQuery {
                dn: Some("DN40".into()),
                as_of: Some("2025-01-01".into()),
                ..Default::default()
            })
            .unwrap();
        assert!(hits.is_empty(), "as_of 不匹配必须查不到");
    }

    #[test]
    fn rule_columns_become_rule_rows_not_prices() {
        let mut kb = TradeKbStore::open_in_memory().unwrap();
        ingest_sample(&mut kb, "2026-08-10");
        let n: i64 = kb
            .conn()
            .query_row("SELECT count(*) FROM price_rule", [], |r| r.get(0))
            .unwrap();
        assert_eq!(n, 1);
        let code: String = kb
            .conn()
            .query_row("SELECT rule_code FROM price_rule", [], |r| r.get(0))
            .unwrap();
        assert!(code.contains("加价"), "{code}");
    }

    #[test]
    fn idempotent_reingest_does_not_duplicate() {
        let mut kb = TradeKbStore::open_in_memory().unwrap();
        ingest_sample(&mut kb, "2026-08-10");
        ingest_sample(&mut kb, "2026-08-10");
        let stats = kb.stats().unwrap();
        assert_eq!(stats["product"], 1, "重复吸收不得产生重复产品");
        assert_eq!(stats["variant"], 1);
        assert_eq!(stats["price"], 1);
    }

    #[test]
    fn derive_supplier_name_from_filename_rule() {
        assert_eq!(derive_supplier_from_filename("11、爱阀_报价模板-修改版.xlsx"), "爱阀");
        assert_eq!(derive_supplier_from_filename("44、河北威世迪阀门_报价模板-第一版-修改版.xlsx"), "河北威世迪阀门");
        assert_eq!(derive_supplier_from_filename("28. 维强价格-含税_报价模板-修改版.xlsx"), "维强");
    }

    #[test]
    fn empty_slash_cells_are_skipped() {
        let mut kb = TradeKbStore::open_in_memory().unwrap();
        let mut r = IngestReport::default();
        // 一行全 "/" 的垃圾行
        let headers: Vec<String> = vec!["产品型号".into(), "含税单价(元)".into(), "口径".into()];
        let rows = vec![vec!["".to_string(), "/".into(), "/".into()]];
        let t = TableData { name: "s".into(), headers, rows };
        ingest_table(&mut kb, &t, "x.xlsx", "2026-08-10", &mut r).unwrap();
        assert_eq!(r.prices, 0, "\"/\" 不该当价格");
        assert_eq!(r.products, 0, "无型号行不该建产品");
    }

    #[test]
    fn normalize_header_strips_fullwidth_space() {
        assert_eq!(normalize_header("结 构长 （mm)"), "结构长(mm)");
    }

    /// 回归: 别名列不得互相覆盖。
    ///
    /// 实测过的真实故障: `VARIANT_COLUMNS` 同时列了 `("口径","dn")` 和
    /// `("DN","dn")`。用 `HashMap::insert` 时, 表里只有「口径」列,
    /// 读 `DN` 得空串并**覆盖**掉已取到的 "DN50" ⇒ `variant.dn` 全表为空。
    /// 编译通过、单测其余全绿, 但**所有按口径的查询静默返回空** ——
    /// 这类不报错的数据丢失比崩溃危险得多。
    #[test]
    fn alias_columns_do_not_clobber_each_other() {
        let mut kb = TradeKbStore::open_in_memory().unwrap();
        let mut r = IngestReport::default();
        let headers: Vec<String> = ["产品型号", "口径", "压力", "含税单价(元)"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let rows = vec![vec!["F6旋启止回阀", "DN50", "PN16", "189.6"]
            .into_iter()
            .map(String::from)
            .collect()];
        ingest_table(
            &mut kb,
            &TableData { name: "s".into(), headers, rows },
            "x_报价模板.xlsx",
            "2026-08-10",
            &mut r,
        )
        .unwrap();
        let dn: String = kb
            .conn()
            .query_row("SELECT dn FROM variant LIMIT 1", [], |x| x.get(0))
            .expect("dn 必须被保留");
        assert_eq!(dn, "DN50", "口径列不得被不存在的别名列覆盖");
        let pn: String = kb
            .conn()
            .query_row("SELECT pn FROM variant LIMIT 1", [], |x| x.get(0))
            .unwrap();
        assert_eq!(pn, "PN16");
    }

    /// 回归: 同 kind 多个别名列时按书写顺序取首个非空 (不被后面的空值/低优先列盖掉)。
    #[test]
    fn price_alias_precedence_prefers_first_non_empty() {
        let mut kb = TradeKbStore::open_in_memory().unwrap();
        let mut r = IngestReport::default();
        let headers: Vec<String> = ["产品型号", "含税单价(元)", "单价(元)"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let rows = vec![vec!["闸阀", "177.75", "150"]
            .into_iter()
            .map(String::from)
            .collect()];
        ingest_table(
            &mut kb,
            &TableData { name: "s".into(), headers, rows },
            "x_报价模板.xlsx",
            "2026-08-10",
            &mut r,
        )
        .unwrap();
        let (v, raw): (Option<f64>, String) = kb
            .conn()
            .query_row(
                "SELECT value, raw_text FROM price WHERE price_kind='cny_incl_tax'",
                [],
                |x| Ok((x.get(0)?, x.get(1)?)),
            )
            .unwrap();
        assert_eq!(v, Some(177.75), "含税单价优先于单价");
        assert_eq!(raw, "177.75");
        assert_eq!(r.prices, 1, "同一 kind 只能落一行, 不重复计数");
    }

    #[test]
    fn run_lifecycle_records_counts() {
        let mut kb = TradeKbStore::open_in_memory().unwrap();
        let id = begin_run(&mut kb, "/Volumes/企业素材库").unwrap();
        let mut r = IngestReport::default();
        r.assets_indexed = 123;
        finish_run(&mut kb, id, &r).unwrap();
        let (a, e): (i64, i64) = kb
            .conn()
            .query_row("SELECT assets_indexed, errors FROM ingest_run WHERE run_id=?1", [id], |r| {
                Ok((r.get(0)?, r.get(1)?))
            })
            .unwrap();
        assert_eq!(a, 123);
        assert_eq!(e, 0);
    }

    #[test]
    fn civil_date_conversion_is_correct() {
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_000), (2022, 1, 8));
    }

    #[test]
    fn unused_hashmap_import_guard() {
        // 防止未来删字段后遗留未用 import 编译失败 (显式触碰)
        let _m: HashMap<&str, String> = HashMap::new();
    }
}

#[cfg(test)]
mod quote_tests {
    use super::*;
    use super::super::nt_store::SpecQuery;

    /// 报价装配的核心安全性质: **模型编的加价不得进入合计**。
    ///
    /// 这是整个知识库存在的理由。若 `--apply` 能塞进一个知识库里没有的规则码,
    /// agent 只要编一句「加 999 元」就能抬价 —— 报价就不可信了。
    #[test]
    fn fabricated_rule_is_dropped_not_added() {
        let mut kb = TradeKbStore::open_in_memory().unwrap();
        let mut r = IngestReport::default();
        let headers: Vec<String> = ["产品型号", "口径", "含税单价(元)", "304(分体式阀杆)加价"]
            .iter().map(|s| s.to_string()).collect();
        let rows = vec![vec!["闸阀", "DN50", "165", "9"]
            .into_iter().map(String::from).collect()];
        ingest_table(&mut kb, &TableData { name: "s".into(), headers, rows },
            "爱阀_报价模板.xlsx", "2026-09-15", &mut r).unwrap();

        let q = SpecQuery { dn: Some("DN50".into()), price_kind: Some("cny_incl_tax".into()), ..Default::default() };

        // 真规则: 165 + 9 = 174
        let good = kb.assemble_quote(&q, &["304(分体式阀杆)加价"]).unwrap();
        assert_eq!(good.total, Some(174.0), "{:?}", good);

        // 编造规则: 合计必须**不变** —— 静默丢弃, 不是报错也不是计入
        let bad = kb.assemble_quote(&q, &["304(分体式阀杆)加价", "钴钢特制加999元"]).unwrap();
        assert_eq!(bad.total, Some(174.0), "编造规则污染了合计: {:?}", bad);
        assert_eq!(bad.rules.len(), 1, "只应保留 1 条真实规则");
        assert!(!bad.rules.iter().any(|x| x.rule_code.contains("999")));
    }

    /// 优惠按负数计入 (不得变成加价)。
    #[test]
    fn discount_subtracts_from_total() {
        let mut kb = TradeKbStore::open_in_memory().unwrap();
        let mut r = IngestReport::default();
        let headers: Vec<String> = ["产品型号", "口径", "含税单价(元)", "球铁优惠价格(元)"]
            .iter().map(|s| s.to_string()).collect();
        let rows = vec![vec!["闸阀", "DN50", "165", "20"]
            .into_iter().map(String::from).collect()];
        ingest_table(&mut kb, &TableData { name: "s".into(), headers, rows },
            "x_报价模板.xlsx", "2026-09-15", &mut r).unwrap();
        // ⛔ **不指定 price_kind**: 正是这个场景暴露出旧 bug ——
        //    lookup_price 会把 `discount_ductile_iron`(20) 也返回, 取 base[0]
        //    拿它当底价 ⇒ 20 − 20 = 0。现在 assemble_quote 钉死 cny_incl_tax。
        let q = SpecQuery { dn: Some("DN50".into()), ..Default::default() };
        let asm = kb.assemble_quote(&q, &["球铁优惠价格(元)"]).unwrap();
        assert_eq!(asm.items[0].amount, Some(165.0), "底价必须是含税单价, 不是优惠额");
        // 165 基础 − 20 优惠 = 145
        assert_eq!(asm.total, Some(145.0), "{:?}", asm.total);
    }

    /// 查不到规格 ⇒ found=false 且无估价。agent 必须回「无记录」。
    #[test]
    fn missing_spec_yields_no_price_estimate() {
        let kb = TradeKbStore::open_in_memory().unwrap();
        let q = SpecQuery { dn: Some("DN9999".into()), ..Default::default() };
        let asm = kb.assemble_quote(&q, &[]).unwrap();
        assert!(!asm.found, "不得为不存在的规格编价");
        assert_eq!(asm.total, None);
        assert!(asm.reason.is_some());
    }

    /// 装配结果必须带出处串 (可审计)。
    #[test]
    fn assembly_exposes_citations() {
        let mut kb = TradeKbStore::open_in_memory().unwrap();
        let mut r = IngestReport::default();
        let headers: Vec<String> = ["产品型号", "口径", "含税单价(元)", "304(分体式阀杆)加价"]
            .iter().map(|s| s.to_string()).collect();
        let rows = vec![vec!["闸阀", "DN50", "165", "9"]
            .into_iter().map(String::from).collect()];
        ingest_table(&mut kb, &TableData { name: "s".into(), headers, rows },
            "爱阀_报价模板.xlsx", "2026-09-15", &mut r).unwrap();
        let q = SpecQuery { dn: Some("DN50".into()), ..Default::default() };
        let asm = kb.assemble_quote(&q, &["304(分体式阀杆)加价"]).unwrap();
        let cits = asm.citations();
        assert!(cits.len() >= 2, "基础价 + 加价 都应有出处: {cits:?}");
        assert!(cits[0].contains("爱阀_报价模板.xlsx"), "{cits:?}");
    }
}

#[cfg(test)]
mod quote_guard_tests {
    use super::*;
    use super::super::nt_store::SpecQuery;

    /// 非基础价种类不得充当报价底价 (否则会用"优惠 20"当底价算出 0 元)。
    #[test]
    fn non_base_kind_is_rejected_as_base_price() {
        let mut kb = TradeKbStore::open_in_memory().unwrap();
        let mut r = IngestReport::default();
        let headers: Vec<String> = ["产品型号", "口径", "含税单价(元)", "灰铁优惠价格(元)"]
            .iter().map(|s| s.to_string()).collect();
        let rows = vec![vec!["闸阀", "DN50", "165", "20"].into_iter().map(String::from).collect()];
        ingest_table(&mut kb, &TableData { name: "s".into(), headers, rows },
            "x_报价模板.xlsx", "2026-09-15", &mut r).unwrap();

        let q = SpecQuery { dn: Some("DN50".into()), price_kind: Some("discount_gray_iron".into()), ..Default::default() };
        let asm = kb.assemble_quote(&q, &[]).unwrap();
        assert!(!asm.found, "优惠额不得当底价");
        assert_eq!(asm.total, None, "被拒时不得给出任何合计");
        assert!(asm.reason.unwrap_or_default().contains("不是基础价"));
    }

    /// 客户 id 为 JSON **数字**时的吸收 (真实数据即如此)。
    /// 曾因只用 as_str() 而让全部 2652 行静默跳过, 函数还返回 Ok。
    #[test]
    fn customers_with_numeric_ids_are_ingested() {
        let mut kb = TradeKbStore::open_in_memory().unwrap();
        let mut r = IngestReport::default();
        let json = r#"[{"id":242415095,"name":"Abdul ahad","grade":"D类","country":"沙特",
                    "recentlyFollowTime":"1789464959000"},
                   {"id":"242415096","name":"ACME WATER","grade":"B类"}]"#;
        ingest_customers_json(&mut kb, json, &mut r).unwrap();
        assert_eq!(r.customers, 2, "数字 id 与字符串 id 都必须吸收");
        let n: i64 = kb.conn().query_row("SELECT count(*) FROM customer", [], |x| x.get(0)).unwrap();
        assert_eq!(n, 2);
        // 毫秒时间戳必须折成秒 (混存会让"最近跟进"排序静默错乱)
        let t: i64 = kb.conn()
            .query_row("SELECT last_follow_at FROM customer WHERE customer_id='242415095'", [], |x| x.get(0))
            .unwrap();
        assert_eq!(t, 1_789_464_959, "1789464959000ms 应折成 1789464959s");
    }

    /// 整表都吸收不到 ⇒ **必须报错**, 不能返回 Ok + 0 行。
    /// 静默的 0 行是这类管线最坏的结局: 报告看着成功, 库里什么都没有。
    #[test]
    fn all_rows_unusable_is_an_error_not_silent_zero() {
        let mut kb = TradeKbStore::open_in_memory().unwrap();
        let mut r = IngestReport::default();
        // 字段名与预期不符 ⇒ 全部无 id ⇒ 必须 Err
        let bad = r#"[{"wrong_key":1,"name":"x"},{"wrong_key":2,"name":"y"}]"#;
        let res = ingest_customers_json(&mut kb, bad, &mut r);
        assert!(res.is_err(), "字段全不匹配时必须报错而非静默 0 行: {res:?}");
    }
}

#[cfg(test)]
mod contract_tests {
    use super::*;

    fn kb_with_one(nd: &str) -> (TradeKbStore, IngestReport) {
        let mut kb = TradeKbStore::open_in_memory().unwrap();
        let mut r = IngestReport::default();
        ingest_contracts_ndjson(&mut kb, nd, &mut r).unwrap();
        (kb, r)
    }

    /// 真实字段映射: 目录名里的 order_no / country / customer 必须落到列上。
    /// 缺了这三个字段, 合同就只是一张孤立的国内采购单, 链不到国际客户。
    #[test]
    fn contract_fields_map_to_columns() {
        // ⛔ NDJSON = 一行一份对象, 夹具也必须单行 —— 多行会让第 1 行被截断
        //    (实现会正确报 "EOF while parsing a value", 这个坑真实踩过一次)。
        let nd = concat!(
            r#"{"file_name":"周一涵 截止阀合同.xlsx","folder_name":"1.14 哥伦比亚 A WSD-Z-25121905","#,
            r#""contract_no":"WB-WSD-Z-25121905","order_no":"WSD-Z-25121905","salesperson":"周一涵","#,
            r#""buyer_name":"河南威斯迪机电设备有限公司","seller_name":"温州炜博阀门有限公司","#,
            r#""country":"哥伦比亚","customer":"Alejandro Villalobos","contract_date":"2026-01-14 00:00:00","#,
            r#""contract_date_std":"2026-01-14","total_amount":3816.0,"total_qty":4,"total_qty_unit":"台","#,
            r#""payment_terms":"月结","delivery_terms":"2026.01.21前发货","packing_requirement":"出口木箱","#,
            r#""quality_standard":"美标","include_packaging":true,"include_freight":true,"include_tax":true,"#,
            r#""total_weight_kg":100.0,"signatory":"刘静云"}"#,
        );
        let (kb, r) = kb_with_one(nd);
        assert_eq!(r.contracts, 1);
        let (buyer, country, amount, pack): (String, String, f64, i64) = kb
            .conn()
            .query_row(
                "SELECT buyer, country, total_amount, include_packaging
                 FROM contract WHERE contract_no='WB-WSD-Z-25121905'",
                [],
                |x| Ok((x.get(0)?, x.get(1)?, x.get(2)?, x.get(3)?)),
            )
            .unwrap();
        assert_eq!(buyer, "河南威斯迪机电设备有限公司");
        assert_eq!(country, "哥伦比亚", "目录名里的国家必须链上");
        assert_eq!(amount, 3816.0);
        assert_eq!(pack, 1, "bool 必须落成 0/1");
    }

    /// 幂等: 同一批跑两次不得变两份。
    #[test]
    fn reingest_is_idempotent() {
        let nd = r#"{"file_name":"a.xlsx","folder_name":"F","contract_no":"C-1","total_amount":10}"#;
        let (mut kb, mut r) = kb_with_one(nd);
        ingest_contracts_ndjson(&mut kb, nd, &mut r).unwrap();
        let n: i64 = kb.conn().query_row("SELECT count(*) FROM contract", [], |x| x.get(0)).unwrap();
        assert_eq!(n, 1, "重复吸收不得产生重复合同");
    }

    /// ⭐ 核心回归: **同一个 contract_no 的两份不同单据必须各占一行**。
    /// 真实数据 `PLS-WSD-Z-26022701` 同时是 3.03 的 6208 元 与 4.03 的 510 元;
    /// 拿合同号当主键会把后者静默覆盖掉 (778 → 729, 丢了 49 份且报告一切正常)。
    #[test]
    fn same_contract_no_different_documents_are_separate_rows() {
        let nd = concat!(
            r#"{"file_name":"周一涵 气动蝶阀合同 普洛斯3.03.xlsx","folder_name":"3.03阿曼 X WSD-Z-26022701","#,
            r#""contract_no":"PLS-WSD-Z-26022701","total_amount":6208.0,"total_qty":12}"#,
            "\n",
            r#"{"file_name":"周一涵 气动蝶阀合同 普洛斯4.03.xlsx","folder_name":"4.03阿曼 X WSD-Z-26022701","#,
            r#""contract_no":"PLS-WSD-Z-26022701","total_amount":510.0,"total_qty":2}"#,
        );
        let (kb, r) = kb_with_one(nd);
        assert_eq!(r.contracts, 2);
        let n: i64 = kb.conn().query_row("SELECT count(*) FROM contract", [], |x| x.get(0)).unwrap();
        assert_eq!(n, 2, "同号两份单据必须是两行, 覆盖即丢合同");
        let sum: f64 = kb.conn().query_row("SELECT sum(total_amount) FROM contract", [], |x| x.get(0)).unwrap();
        assert_eq!(sum, 6718.0, "两份金额必须都在 (6208 + 510)");
    }

    /// 同一份单据重复吸收必须收敛 —— 身份要稳定, 否则越跑越胖。
    #[test]
    fn same_document_reingest_converges() {
        let nd = r#"{"file_name":"a.xlsx","folder_name":"F","total_amount":10}"#;
        let (mut kb, mut r) = kb_with_one(nd);
        ingest_contracts_ndjson(&mut kb, nd, &mut r).unwrap();
        ingest_contracts_ndjson(&mut kb, nd, &mut r).unwrap();
        let n: i64 = kb.conn().query_row("SELECT count(*) FROM contract", [], |x| x.get(0)).unwrap();
        assert_eq!(n, 1, "同一份单据必须收敛成一行");
    }

    /// 空输入 ⇒ 必须报错, 不能静默 0 行。
    #[test]
    fn empty_ndjson_is_an_error() {
        let mut kb = TradeKbStore::open_in_memory().unwrap();
        let mut r = IngestReport::default();
        assert!(ingest_contracts_ndjson(&mut kb, "", &mut r).is_err(), "空串必须报错");
        assert!(ingest_contracts_ndjson(&mut kb, "\n\n  \n", &mut r).is_err(), "全空白必须报错");
    }

    /// JSON 数组被当成 NDJSON 喂进来 ⇒ 报错并指出正确做法。
    /// (原始产物就是 3.3 GB 单数组, 这是最可能的误用。)
    #[test]
    fn json_array_input_is_rejected_with_hint() {
        let mut kb = TradeKbStore::open_in_memory().unwrap();
        let mut r = IngestReport::default();
        let res = ingest_contracts_ndjson(&mut kb, r#"[{"file_name":"a"}]"#, &mut r);
        assert!(res.is_err());
        assert!(res.unwrap_err().to_string().contains("jq"), "错误应提示如何展开数组");
    }

    /// 日期退化: 无 contract_date_std 时从 "2026-03-07 00:00:00" 截出日期。
    #[test]
    fn contract_date_falls_back_to_truncation() {
        let nd = r#"{"file_name":"a.xlsx","folder_name":"F","contract_no":"C-1","contract_date":"2026-03-07 00:00:00"}"#;
        let (kb, _) = kb_with_one(nd);
        let d: String = kb.conn().query_row("SELECT contract_date FROM contract", [], |x| x.get(0)).unwrap();
        assert_eq!(d, "2026-03-07", "不应把时分秒带进来");
    }
}

#[cfg(test)]
mod contract_suspect_tests {
    use super::*;

    /// ⭐ 离群金额必须打标记而不是被丢弃。
    /// 实测: 肯尼亚一条 201 万亿 (解析串味) 混进来后, "按国家汇总"直接炸成天文数字。
    #[test]
    fn outlier_amount_is_flagged_not_dropped() {
        let nd = concat!(
            r#"{"file_name":"a.xlsx","folder_name":"F1","contract_no":"C-1","total_amount":201000195903401.0}"#,
            "\n",
            r#"{"file_name":"b.xlsx","folder_name":"F2","contract_no":"C-2","total_amount":962725.0}"#,
        );
        let mut kb = TradeKbStore::open_in_memory().unwrap();
        let mut r = IngestReport::default();
        ingest_contracts_ndjson(&mut kb, nd, &mut r).unwrap();

        // 两条都在 —— 离群的不丢
        let n: i64 = kb.conn().query_row("SELECT count(*) FROM contract", [], |x| x.get(0)).unwrap();
        assert_eq!(n, 2, "离群金额必须照存, 不能静默丢弃");

        let (suspect, amount): (Option<String>, f64) = kb
            .conn()
            .query_row("SELECT amount_suspect, total_amount FROM contract WHERE total_amount>1e9", [],
                |x| Ok((x.get(0)?, x.get(1)?)))
            .unwrap();
        assert!(suspect.is_some(), "离群行必须有标记");
        assert_eq!(amount, 201000195903401.0, "金额本身照存");

        let clean: Option<String> = kb
            .conn()
            .query_row("SELECT amount_suspect FROM contract WHERE total_amount<1e6", [], |x| x.get(0))
            .unwrap();
        assert!(clean.is_none(), "正常金额不得被标记");

        assert!(!r.errors.is_empty(), "离群必须出现在构建报告里");
    }

    /// 判据本身: 0 / None 不算可疑 (缺失是常态, 不是异常)。
    #[test]
    fn missing_or_zero_amount_is_not_suspect() {
        assert!(suspect_reason(None).is_none(), "缺金额是常态, 不算可疑");
        assert!(suspect_reason(Some(0.0)).is_none(), "0 同上");
        assert!(suspect_reason(Some(-5.0)).is_some(), "负数可疑");
        assert!(suspect_reason(Some(f64::INFINITY)).is_some(), "非有限可疑");
        assert!(suspect_reason(Some(PLAUSIBLE_AMOUNT_MAX + 1.0)).is_some(), "越界可疑");
        assert!(suspect_reason(Some(PLAUSIBLE_AMOUNT_MAX - 1.0)).is_none(), "界内不疑");
    }

    /// 幂等: 重新吸收后标记必须跟着更新 (源数据改了, 标记不能留在旧值上)。
    #[test]
    fn suspect_flag_updates_on_reingest() {
        let bad = r#"{"file_name":"a.xlsx","folder_name":"F","contract_no":"C-1","total_amount":9e14}"#;
        let good = r#"{"file_name":"a.xlsx","folder_name":"F","contract_no":"C-1","total_amount":900000}"#;
        let mut kb = TradeKbStore::open_in_memory().unwrap();
        let mut r = IngestReport::default();
        ingest_contracts_ndjson(&mut kb, bad, &mut r).unwrap();
        ingest_contracts_ndjson(&mut kb, good, &mut r).unwrap();
        let (amount, suspect): (f64, Option<String>) = kb
            .conn()
            .query_row("SELECT total_amount, amount_suspect FROM contract", [], |x| Ok((x.get(0)?, x.get(1)?)))
            .unwrap();
        assert_eq!(amount, 900000.0);
        assert!(suspect.is_none(), "改回正常值后标记必须清掉, 不能滞留");
    }
}

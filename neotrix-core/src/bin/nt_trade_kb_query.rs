//! neotrix-trade-kb-query — 外贸知识库查询 (agent 的唯一取数入口)
//!
//! ⛔ **这是 agent 拿价格/规则的唯一通道**。设计成 CLI 而非库, 是为了让
//! 「agent 报的价有没有出处」这件事**可被外部审计**: 任何人都能复跑同一条
//! 命令, 核对输出与 `source_file` 指向的原始价格表是否一致。
//!
//! 用法:
//! ```text
//! neotrix-trade-kb-query --db <path> stats
//! neotrix-trade-kb-query --db <path> price --dn DN50 --model 英标暗杆闸阀
//! neotrix-trade-kb-query --db <path> quote --dn DN50 --model 英标暗杆闸阀 \
//!                         --apply 304(分体式阀杆)加价
//! neotrix-trade-kb-query --db <path> rules --dn DN50 --model 英标暗杆闸阀
//! neotrix-trade-kb-query --db <path> assets --kind video
//! neotrix-trade-kb-query --db <path> customers --keyword DN50
//! neotrix-trade-kb-query --db <path> contracts --country 印尼
//! ```

#![forbid(unsafe_code)]

use std::process::ExitCode;

use neotrix::l1_action::nt_act::nt_act_trade::nt_trade_kb::{
    ContractQuery, CustomerQuery, SpecQuery, TradeKbStore,
};

fn main() -> ExitCode {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    if argv.is_empty() || argv.iter().any(|a| a == "-h" || a == "--help") {
        usage();
        return ExitCode::FAILURE;
    }

    let parsed = parse_argv(&argv);
    let rest = &parsed.flags;

    let sub = match &parsed.subcommand {
        Some(s) => s.clone(),
        None => {
            eprintln!("缺少子命令");
            usage();
            return ExitCode::FAILURE;
        }
    };

    let db = parsed.db.clone().unwrap_or_else(default_db);
    let store = match TradeKbStore::open(&db) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("打不开知识库 {db}: {e}");
            return ExitCode::FAILURE;
        }
    };

    let result = match sub.as_str() {
        "stats" => cmd_stats(&store),
        "price" => cmd_price(&store, rest),
        "quote" => cmd_quote(&store, rest),
        "rules" => cmd_rules(&store, rest),
        "assets" => cmd_assets(&store, rest),
        "customers" => cmd_customers(&store, rest),
        "contracts" => cmd_contracts(&store, rest),
        other => {
            eprintln!("未知子命令 {other}");
            usage();
            return ExitCode::FAILURE;
        }
    };

    match result {
        Ok(code) => code,
        Err(e) => {
            eprintln!("查询失败: {e}");
            ExitCode::FAILURE
        }
    }
}

struct Parsed {
    db: Option<String>,
    subcommand: Option<String>,
    flags: Vec<(String, String)>,
}

/// 布尔标志: **永不**吞下一个 token 当值。
///
/// ⛔ 2026-10-10 实测事故: 通用解析器对任何 `--k` 都「后面非 `--` 就当它的值」,
/// 于是 `--json price --dn DN50` 把子命令 `price` 当成了 `--json` 的值 ⇒
/// 报「缺少子命令」。`--json` 是布尔位, 放哪都该只置位。
const VALUELESS_FLAGS: &[&str] = &["json", "help"];

/// 解析 `--k v` / `--flag` / 位置参数。
///
/// ⛔ 不能假设子命令在 `argv[0]`: 文档写的是 `--db <path> stats`, 于是
/// `argv[0]` 是 `--db` 而不是子命令 (实测踩中, 报「未知子命令 --db」)。
/// 正确做法: 跳过所有 `--k v` 对后, 取第一个**位置参数**当子命令。
fn parse_argv(argv: &[String]) -> Parsed {
    let mut db = None;
    let mut sub = None;
    let mut flags: Vec<(String, String)> = Vec::new();
    let mut i = 0;
    while i < argv.len() {
        let a = &argv[i];
        if let Some(name) = a.strip_prefix("--") {
            let takes_value = !VALUELESS_FLAGS.contains(&name)
                && i + 1 < argv.len()
                && !argv[i + 1].starts_with("--");
            let val = if takes_value {
                i += 1;
                argv[i].clone()
            } else {
                "true".to_string()
            };
            if name == "db" {
                db = Some(val.clone());
            }
            // --apply 可重复 ⇒ 累积而非覆盖
            if name == "apply" {
                flags.push(("apply".to_string(), val));
            } else {
                flags.push((name.to_string(), val));
            }
        } else if sub.is_none() {
            sub = Some(a.clone());
        }
        i += 1;
    }
    Parsed { db, subcommand: sub, flags }
}

fn default_db() -> String {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    format!("{home}/Downloads/wsd/外贸agent/kb/trade_kb.sqlite3")
}

fn get<'a>(kv: &'a [(String, String)], key: &str) -> Option<&'a str> {
    kv.iter().find(|(k, _)| k == key).map(|(_, v)| v.as_str())
}

fn cmd_stats(store: &TradeKbStore) -> Result<ExitCode, String> {
    let st = store.stats().map_err(|e| e.to_string())?;
    println!("schema_version = {}", store.schema_version().map_err(|e| e.to_string())?);
    println!("外贸流程阶段:");
    let mut stmt = store
        .conn()
        .prepare("SELECT seq, code, name_zh FROM trade_stage ORDER BY seq")
        .map_err(|e| e.to_string())?;
    let rows = stmt
        .query_map([], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))
        })
        .map_err(|e| e.to_string())?;
    for row in rows {
        let (seq, code, zh) = row.map_err(|e| e.to_string())?;
        println!("  {seq:>2}. {zh} ({code})");
    }
    println!("\n知识行数:");
    let mut keys: Vec<&String> = st.keys().collect();
    keys.sort();
    for k in keys {
        println!("  {k:<16} {}", st[k]);
    }
    Ok(ExitCode::SUCCESS)
}

fn spec_from(kv: &[(String, String)]) -> SpecQuery {
    SpecQuery {
        model: get(kv, "model").map(str::to_string),
        subcategory: get(kv, "sub").map(str::to_string),
        dn: get(kv, "dn").map(str::to_string),
        pn: get(kv, "pn").map(str::to_string),
        supplier: get(kv, "supplier").map(str::to_string),
        price_kind: get(kv, "kind").map(str::to_string),
        as_of: get(kv, "as-of").map(str::to_string),
        limit: get(kv, "limit").and_then(|s| s.parse().ok()),
    }
}

fn cmd_price(store: &TradeKbStore, kv: &[(String, String)]) -> Result<ExitCode, String> {
    let hits = store
        .lookup_price(&spec_from(kv))
        .map_err(|e| e.to_string())?;
    if hits.is_empty() {
        println!("无记录 —— agent 必须回「知识库中无该规格价格记录」, 不得估价。");
        return Ok(ExitCode::SUCCESS);
    }
    if get(kv, "json").is_some() {
        println!("{}", serde_json::to_string_pretty(&hits).unwrap_or_default());
        return Ok(ExitCode::SUCCESS);
    }
    println!("命中 {} 条:\n", hits.len());
    for h in &hits {
        println!(
            "  {:<12} {:<10} {:<14} {:>10}  {}",
            h.model, format!("{}/{}", h.dn, h.pn), h.supplier,
            h.value.map(|v| format!("{v:.2}")).unwrap_or_else(|| "—".into()),
            h.price_kind
        );
        println!("      ↳ {}", h.cite());
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_quote(store: &TradeKbStore, kv: &[(String, String)]) -> Result<ExitCode, String> {
    // --apply 可重复; 也支持逗号分隔
    let mut apply: Vec<String> = Vec::new();
    let mut i = 0;
    while i < kv.len() {
        if kv[i].0 == "apply" {
            for part in kv[i].1.split(',') {
                let p = part.trim();
                if !p.is_empty() {
                    apply.push(p.to_string());
                }
            }
        }
        i += 1;
    }
    let refs: Vec<&str> = apply.iter().map(String::as_str).collect();
    let asm = store
        .assemble_quote(&spec_from(kv), &refs)
        .map_err(|e| e.to_string())?;
    if !asm.found {
        println!(
            "未找到基础价: {}",
            asm.reason.unwrap_or_else(|| "无匹配记录".into())
        );
        return Ok(ExitCode::SUCCESS);
    }
    if get(kv, "json").is_some() {
        println!("{}", serde_json::to_string_pretty(&asm).unwrap_or_default());
        return Ok(ExitCode::SUCCESS);
    }
    println!("报价装配 (算术由本程序完成, 非模型):\n");
    for it in &asm.items {
        println!(
            "  + {:<28} {:>10}   [{}]",
            it.label,
            it.amount.map(|v| format!("{v:.2}")).unwrap_or_else(|| "—".into()),
            it.raw_text
        );
        println!("      ↳ {}", it.citation);
    }
    for r in &asm.rules {
        println!(
            "  + {:<28} {:>10}   [{}]",
            r.rule_label,
            r.amount.map(|v| format!("{v:.2}")).unwrap_or_else(|| "—".into()),
            r.raw_text
        );
    }
    match asm.total {
        Some(t) => println!("\n  = 单价合计 {:.2} 元 (含税)", t),
        None => println!("\n  = 合计不可计算 (无可解析金额) —— 不得估算"),
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_rules(store: &TradeKbStore, kv: &[(String, String)]) -> Result<ExitCode, String> {
    let hits = store
        .lookup_price(&spec_from(kv))
        .map_err(|e| e.to_string())?;
    if hits.is_empty() {
        println!("无该规格, 无规则。");
        return Ok(ExitCode::SUCCESS);
    }
    let rules = store
        .lookup_rules(&hits[0].variant_id)
        .map_err(|e| e.to_string())?;
    println!(
        "{} {}/{} 可用规则 {} 条:\n",
        hits[0].model,
        hits[0].dn,
        hits[0].pn,
        rules.len()
    );
    for r in &rules {
        println!(
            "  {:<10} {:<26} {:>8}",
            r.rule_kind,
            r.rule_code,
            r.amount.map(|v| format!("{v:.2}")).unwrap_or_else(|| "—".into())
        );
    }
    Ok(ExitCode::SUCCESS)
}

fn cmd_assets(store: &TradeKbStore, kv: &[(String, String)]) -> Result<ExitCode, String> {
    let limit: u32 = get(kv, "limit").and_then(|s| s.parse().ok()).unwrap_or(40);
    let hits = store
        .search_assets(
            get(kv, "kind"),
            get(kv, "stage"),
            get(kv, "domain"),
            get(kv, "name"),
            limit,
        )
        .map_err(|e| e.to_string())?;
    println!("资产命中 {} 条:\n", hits.len());
    for a in &hits {
        println!(
            "  {:<7} {:<10} {:<10} {}",
            a.kind, a.domain, a.trade_stage, a.rel_path
        );
    }
    Ok(ExitCode::SUCCESS)
}

/// 客户检索。`--keyword` 走子串匹配 (同时命中名称与询盘/RFQ 原文) —— 这是获客线索入口。
fn cmd_customers(store: &TradeKbStore, kv: &[(String, String)]) -> Result<ExitCode, String> {
    let q = CustomerQuery {
        name: get(kv, "name").map(str::to_string),
        country: get(kv, "country").map(str::to_string),
        grade: get(kv, "grade").map(str::to_string),
        salesman: get(kv, "salesman").map(str::to_string),
        source: get(kv, "source").map(str::to_string),
        keyword: get(kv, "keyword").map(str::to_string),
        limit: get(kv, "limit").and_then(|s| s.parse().ok()),
    };
    let hits = store.lookup_customers(&q).map_err(|e| e.to_string())?;
    if hits.is_empty() {
        println!("无记录 —— agent 必须回「知识库中无匹配客户」, 不得虚构客户。");
        return Ok(ExitCode::SUCCESS);
    }
    if get(kv, "json").is_some() {
        println!("{}", serde_json::to_string_pretty(&hits).unwrap_or_default());
        return Ok(ExitCode::SUCCESS);
    }
    println!("客户命中 {} 条:\n", hits.len());
    for c in &hits {
        println!(
            "  {:<24} {:<10} {:<6} {:<8} {}",
            c.name, c.country, c.grade, c.source, c.customer_id
        );
        // activity 是最近活动原文, **内含询盘/RFQ** —— 必须露出来给 agent 读。
        let act = c.activity.trim();
        if !act.is_empty() {
            let shown: String = act.chars().take(80).collect();
            println!("      ↳ 活动: {shown}{}", if act.chars().count() > 80 { "…" } else { "" });
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// 合同检索。默认**排除** `amount_suspect` 非空的离群金额行 (那些是表格解析串味,
/// 实测 201 万亿 / 134 亿), 需要时用 `--include-suspect` 显式放行。
fn cmd_contracts(store: &TradeKbStore, kv: &[(String, String)]) -> Result<ExitCode, String> {
    let q = ContractQuery {
        country: get(kv, "country").map(str::to_string),
        customer: get(kv, "customer").map(str::to_string),
        order_no: get(kv, "order").map(str::to_string),
        contract_no: get(kv, "no").map(str::to_string),
        salesperson: get(kv, "salesman").map(str::to_string),
        exclude_suspect: get(kv, "include-suspect").is_none(),
        limit: get(kv, "limit").and_then(|s| s.parse().ok()),
    };
    let hits = store.lookup_contracts(&q).map_err(|e| e.to_string())?;
    if hits.is_empty() {
        println!("无记录 —— agent 必须回「知识库中无匹配合同」, 不得虚构合同号或金额。");
        return Ok(ExitCode::SUCCESS);
    }
    if get(kv, "json").is_some() {
        println!("{}", serde_json::to_string_pretty(&hits).unwrap_or_default());
        return Ok(ExitCode::SUCCESS);
    }
    println!("合同命中 {} 条 (已排除金额离群行, 可用 --include-suspect 放行):\n", hits.len());
    for c in &hits {
        println!(
            "  {:<12} {:<10} {:<20} {:>14} {}",
            c.contract_no,
            c.contract_date,
            c.customer,
            c.total_amount
                .map(|v| format!("{v:.2}"))
                .unwrap_or_else(|| "—".into()),
            c.salesperson
        );
    }
    Ok(ExitCode::SUCCESS)
}

fn usage() {
    eprintln!(
        "子命令:\n  \
   stats                       知识库体检 + 12 节点流程\n  \
   price   [--dn DN50] [--model M] [--kind K] [--supplier S] [--as-of D]\n  \
   quote   [--dn DN50] [--model M] [--apply 规则码]...   确定性报价装配\n  \
   rules   [--dn DN50] [--model M]                      该规格可用加价/优惠\n  \
   assets  [--kind video|image|table] [--stage quoting] [--domain D] [--name 关键字]\n  \
   customers [--keyword KW] [--country C] [--grade D|C|B|A|S] [--salesman N]\n           检索客户; activity 列内含询盘/RFQ 原文\n  \
   contracts [--country C] [--customer N] [--order NO] [--no NO] [--salesman N]\n            [--include-suspect]  合同; 默认排除金额离群行\n\n\
   通用: --db <path>  (默认 ~/Downloads/wsd/外贸agent/kb/trade_kb.sqlite3)\n      \
   --json         输出 JSON (供 agent 消费)"
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    /// 回归: `--json` 放子命令**前**时, 不得把子命令吞成它的值。
    /// 2026-10-10 实测: 通用解析器对任何 `--k` 都「后面非 `--` 就当值」,
    /// 于是 `--json price --dn DN50` 报「缺少子命令」。
    #[test]
    fn json_flag_before_subcommand_does_not_eat_it() {
        let p = parse_argv(&args(&["--json", "price", "--dn", "DN50"]));
        assert_eq!(p.subcommand.as_deref(), Some("price"), "子命令不得被 --json 吞掉");
        assert_eq!(get(&p.flags, "dn"), Some("DN50"));
        assert!(get(&p.flags, "json").is_some(), "--json 仍须置位");
    }

    /// `--json` 放末尾 (文档推荐写法) 仍生效。
    #[test]
    fn json_flag_at_end_still_sets() {
        let p = parse_argv(&args(&["price", "--dn", "DN50", "--json"]));
        assert_eq!(p.subcommand.as_deref(), Some("price"));
        assert!(get(&p.flags, "json").is_some());
        assert_eq!(get(&p.flags, "dn"), Some("DN50"));
    }

    /// `--db` 仍要吃值; 子命令是第一个位置参数。
    #[test]
    fn db_flag_takes_value_and_sub_is_first_positional() {
        let p = parse_argv(&args(&["--db", "/tmp/x.sqlite3", "stats"]));
        assert_eq!(p.db.as_deref(), Some("/tmp/x.sqlite3"));
        assert_eq!(p.subcommand.as_deref(), Some("stats"));
    }

    /// `--apply` 可重复 ⇒ 累积而非覆盖。
    #[test]
    fn apply_accumulates() {
        let p = parse_argv(&args(&[
            "quote", "--apply", "规则A", "--apply", "规则B",
        ]));
        let applies: Vec<&str> = p.flags.iter()
            .filter(|(k, _)| k == "apply")
            .map(|(_, v)| v.as_str())
            .collect();
        assert_eq!(applies, vec!["规则A", "规则B"]);
    }
}
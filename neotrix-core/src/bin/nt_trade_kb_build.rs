//! neotrix-trade-kb-build — 构建外贸行业知识库 (标准数据格式)
//!
//! 把共享素材库 (SMB `企业素材库`) 的业务数据, 归一化成本仓标准数据格式,
//! 写入 `<out>/trade_kb.sqlite3`, 供外贸 agent 确定性检索与引用。
//!
//! 用法:
//! ```text
//! cargo run -p neotrix --release --bin neotrix-trade-kb-build -- \
//!     --root "/Volumes/企业素材库" \
//!     --out  "/Users/neo/Downloads/wsd/外贸agent/kb" \
//!     --as-of 2026-08-10 \
//!     --price-glob "销售资料/价格表/2026年最新价格表/5月份价格表-已核对待确认-0810"
//! ```
//!
//! 设计取舍 (为什么不是 RAG, 详见 `nt_trade_kb::nt_schema`):
//! 价格是**事实**, 每行带 `source_file`/`source_row`/`raw_text`; Agent 不做价格算术,
//! 报价由 `price` + `price_rule` 确定性装配。

#![forbid(unsafe_code)]

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use neotrix::l1_action::nt_act::nt_act_trade::nt_trade_kb::{
    begin_run, finish_run, ingest_contracts_ndjson, ingest_customers_json, ingest_table,
    walk_assets, IngestReport,
    TradeKbStore,
};

/// 不索引的系统/垃圾文件 (与素材库里实测存在的同名文件对应)。
const SKIP_NAMES: &[&str] = &[
    ".DS_Store",
    "Thumbs.db",
    "desktop.ini",
    ".lnk",
    "#recycle",
    "驱动精灵搬家目录",
];

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().collect();
    let opt = match parse_args(&args[1..]) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("参数错误: {e}");
            print_usage();
            return ExitCode::FAILURE;
        }
    };

    match run(&opt) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("构建失败: {e}");
            ExitCode::FAILURE
        }
    }
}

struct Options {
    root: PathBuf,
    out: PathBuf,
    as_of: String,
    price_dirs: Vec<PathBuf>,
    customers: Option<PathBuf>,
    contracts: Option<PathBuf>,
}

fn parse_args(args: &[String]) -> Result<Options, String> {
    let mut root: Option<PathBuf> = None;
    let mut out: Option<PathBuf> = None;
    let mut as_of = String::new();
    let mut price_dirs: Vec<PathBuf> = Vec::new();
    let mut customers: Option<PathBuf> = None;
    let mut contracts: Option<PathBuf> = None;

    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--root" => {
                root = Some(PathBuf::from(next(args, &mut i, "--root")?));
            }
            "--out" => {
                out = Some(PathBuf::from(next(args, &mut i, "--out")?));
            }
            "--as-of" => {
                as_of = next(args, &mut i, "--as-of")?;
            }
            "--price-dir" => {
                let v = next(args, &mut i, "--price-dir")?;
                price_dirs.push(PathBuf::from(v));
            }
            "--customers" => {
                customers = Some(PathBuf::from(next(args, &mut i, "--customers")?));
            }
            "--contracts" => {
                contracts = Some(PathBuf::from(next(args, &mut i, "--contracts")?));
            }
            "-h" | "--help" => {
                print_usage();
                std::process::exit(0);
            }
            other => return Err(format!("未知参数 {other}")),
        }
        i += 1;
    }

    Ok(Options {
        root: root.ok_or("缺少 --root <素材库根目录>")?,
        out: out.ok_or("缺少 --out <知识库输出目录>")?,
        as_of: if as_of.is_empty() {
            "unspecified".to_string()
        } else {
            as_of
        },
        price_dirs,
        customers,
        contracts,
    })
}

fn next(args: &[String], i: &mut usize, flag: &str) -> Result<String, String> {
    *i += 1;
    args.get(*i)
        .cloned()
        .ok_or_else(|| format!("{flag} 缺参数值"))
}

fn print_usage() {
    eprintln!(
        "用法:\n  \
  --root <素材库根目录>        (如 /Volumes/企业素材库)\n  \
  --out <知识库输出目录>       (如 .../外贸agent/kb)\n  \
  --as-of <价格版本>           (如 2026-08-10; 不给则记 unspecified)\n  \
  --price-dir <价格表目录>     可重复; 相对 --root 或绝对路径\n  \
  --customers <客户JSON>       CRM 客户 JSON (根为数组)\n  \
  --contracts <合同NDJSON>     合同一行一份对象 (sales-contract-summary 产物)"
    );
}

fn run(opt: &Options) -> Result<(), String> {
    if !opt.root.is_dir() {
        return Err(format!("素材库根目录不存在: {}", opt.root.display()));
    }
    std::fs::create_dir_all(&opt.out).map_err(|e| format!("建输出目录失败: {e}"))?;
    let db_path = opt.out.join("trade_kb.sqlite3");
    let mut store = TradeKbStore::open(&db_path).map_err(|e| e.to_string())?;
    println!("知识库: {}", db_path.display());

    let run_id = begin_run(&mut store, &opt.root.display().to_string()).map_err(|e| e.to_string())?;
    let mut report = IngestReport { run_id, ..Default::default() };

    // ---- 1. 资产索引 (图文/视频/表格分类) ----
    println!("[1/4] 素材库资产索引 …");
    let n = walk_assets(&mut store, &opt.root, SKIP_NAMES, &mut report).map_err(|e| e.to_string())?;
    println!(
        "      资产 {} 个 (跳过 {} 个系统/垃圾文件)",
        n, report.assets_skipped
    );

    // ---- 2. 价格表吸收 ----
    println!("[2/4] 价格表归一化 …");
    let mut wb_ok = 0usize;
    let mut wb_fail = 0usize;
    for dir in &opt.price_dirs {
        let abs = if dir.is_absolute() {
            dir.clone()
        } else {
            opt.root.join(dir)
        };
        if !abs.is_dir() {
            report
                .errors
                .push(format!("价格表目录不存在: {}", abs.display()));
            continue;
        }
        let mut files: Vec<PathBuf> = std::fs::read_dir(&abs)
            .map_err(|e| format!("读目录失败 {}: {e}", abs.display()))?
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.is_file()
                    && matches!(
                        p.extension().and_then(|s| s.to_str()).map(str::to_ascii_lowercase).as_deref(),
                        Some("xlsx") | Some("xlsm") | Some("csv")
                    )
            })
            .collect();
        files.sort();

        for f in &files {
            let label = f
                .strip_prefix(&opt.root)
                .unwrap_or(f)
                .display()
                .to_string();
            match read_and_ingest(&mut store, f, &label, &opt.as_of, &mut report) {
                Ok(k) => {
                    wb_ok += 1;
                    println!("      ✓ {} ({} 表)", label, k);
                }
                Err(e) => {
                    wb_fail += 1;
                    let msg = format!("{label}: {e}");
                    report.errors.push(msg.clone());
                    println!("      ✗ {msg}");
                }
            }
        }
    }

    // ---- 3. 客户 (询盘阶段) ----
    if let Some(cpath) = &opt.customers {
        println!("[3/4] 吸收 CRM 客户 …");
        match std::fs::read_to_string(cpath) {
            Ok(txt) => match ingest_customers_json(&mut store, &txt, &mut report) {
                Ok(()) => println!("      ✓ {} 个客户", report.customers),
                Err(e) => {
                    report.errors.push(format!("客户吸收失败: {e}"));
                    println!("      ✗ 客户吸收失败: {e}");
                }
            },
            Err(e) => {
                let m = format!("读客户文件失败 {}: {e}", cpath.display());
                report.errors.push(m.clone());
                println!("      ✗ {m}");
            }
        }
    }

    // ---- 4. 合同 (合同签署阶段) ----
    if let Some(ppath) = &opt.contracts {
        println!("[4/4] 吸收合同 …");
        match std::fs::read_to_string(ppath) {
            Ok(txt) => match ingest_contracts_ndjson(&mut store, &txt, &mut report) {
                Ok(()) => println!("      ✓ {} 份合同", report.contracts),
                Err(e) => {
                    report.errors.push(format!("合同吸收失败: {e}"));
                    println!("      ✗ 合同吸收失败: {e}");
                }
            },
            Err(e) => {
                let m = format!("读合同文件失败 {}: {e}", ppath.display());
                report.errors.push(m.clone());
                println!("      ✗ {m}");
            }
        }
    }

    finish_run(&mut store, run_id, &report).map_err(|e| e.to_string())?;

    let stats = store.stats().map_err(|e| e.to_string())?;
    println!("\n— 构建报告 —");
    println!("工作簿: 成功 {wb_ok} / 失败 {wb_fail}");
    println!(
        "产品 {} · 变体 {} · 价格 {} · 加价规则 {} · 资产 {}",
        stats.get("product").copied().unwrap_or(0),
        stats.get("variant").copied().unwrap_or(0),
        stats.get("price").copied().unwrap_or(0),
        stats.get("price_rule").copied().unwrap_or(0),
        stats.get("asset").copied().unwrap_or(0),
    );
    println!(
        "客户 {} · 合同 {}",
        stats.get("customer").copied().unwrap_or(0),
        stats.get("contract").copied().unwrap_or(0)
    );
    println!("价格版本 as_of = {}", opt.as_of);
    if !report.errors.is_empty() {
        println!("错误 {} 条 (前 10):", report.errors.len());
        for e in report.errors.iter().take(10) {
            println!("  - {e}");
        }
    }

    // 导出 DDL 快照 (格式即文档, 便于业务方/其它 agent 直接建同构库)
    let ddl = neotrix::l1_action::nt_act::nt_act_trade::nt_trade_kb::nt_schema::SCHEMA_DDL;
    std::fs::write(opt.out.join("schema.sql"), ddl)
        .map_err(|e| format!("写 schema.sql 失败: {e}"))?;
    println!("DDL 快照: {}", opt.out.join("schema.sql").display());

    Ok(())
}

/// 读一个工作簿的**全部 sheet** 并吸收。
/// 返回吸收的表数。
fn read_and_ingest(
    store: &mut TradeKbStore,
    path: &Path,
    label: &str,
    as_of: &str,
    report: &mut IngestReport,
) -> Result<usize, String> {
    let sheets = neotrix::l1_action::nt_file_ability::excel::tables::read_xlsx_sheets_all(path)
        .map_err(|e| format!("读取失败: {e}"))?;
    let mut k = 0;
    for sheet in &sheets {
        ingest_table(store, sheet, label, as_of, report).map_err(|e| format!("吸收失败: {e}"))?;
        k += 1;
    }
    Ok(k)
}


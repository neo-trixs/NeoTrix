//! `neotrix clean` CLI 入口 (吸收 PureMac CLI `puremac clean`)
//!
//! 子命令语义对齐:
//! - 默认 / `all` — 扫描 dev,junk,ai,trash
//! - `dev|junk|ai|trash` — 单类别
//! - `scan <dir>` — 任意目录树的扫描 (2026-10-21 吸收 tobi/disktree):
//!   固定目标表只认已知缓存路径；树扫描认的是"这一坨是什么、能不能再生"
//! - `--dry-run` — 只报告，不删
//! - `--json` — 机读输出，不删
//! - `--force` — 跳过交互确认 (非 TTY 必需)
//! - `--exclude <path>` / `exclude list|add|rm` — 排除表

use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};

use neotrix::l1_action::nt_act::nt_act_cleanup::{
    catalog::{CATEGORY_TITLES, VALID_IDS},
    cleaning_engine::{CleaningConfig, CleaningEngine},
    exclusions::CleanupExclusions,
    format_size,
    scan_engine::{scan_category, scan_tree, CategoryResult, CleanableItem, TreeCandidate},
};

/// 主入口
pub fn run_clean(args: &[String]) -> Result<(), String> {
    if args.is_empty() {
        return run_pipeline(&["all".into()], CleanFlags::default());
    }
    match args[0].as_str() {
        "exclude" => run_exclude(&args[1..]),
        "scan" => run_scan(&args[1..]),
        "help" | "-h" | "--help" => {
            println!("{}", help_text());
            Ok(())
        }
        _ => run_pipeline(args, CleanFlags::default()),
    }
}

fn help_text() -> &'static str {
    "Usage: neotrix clean [dev|junk|ai|trash|all] [--dry-run] [--json] [--force]\n\
     \n\
     Categories:\n  dev    package-manager & build-tool caches\n  junk   user logs & Xcode junk\n  ai     AI-tool caches & logs\n  trash  empty Trash\n  all    dev+junk+ai+trash (default)\n\
     \n\
     Tree scan (any directory):\n  neotrix clean scan <dir> [--min-bytes N] [--json] [--remove] [--force]\n\
     \n\
     Flags:\n  --dry-run   scan and report only\n  --json      machine-readable JSON (never deletes)\n  --force     skip interactive confirm\n\
     \n\
     Exclusions:\n  neotrix clean exclude list\n  neotrix clean exclude add <path>\n  neotrix clean exclude rm <path>"
}

#[derive(Debug, Clone, Default)]
struct CleanFlags {
    dry_run: bool,
    json: bool,
    force: bool,
}

fn parse_flags(args: &[String]) -> (Vec<String>, CleanFlags) {
    let mut cats = Vec::new();
    let mut f = CleanFlags::default();
    for a in args {
        match a.as_str() {
            "--dry-run" => f.dry_run = true,
            "--json" => f.json = true,
            "--force" => f.force = true,
            other if other.starts_with("--") => {
                eprintln!("warning: unknown flag {other} ignored");
            }
            other => cats.push(other.to_string()),
        }
    }
    if cats.is_empty() {
        cats.push("all".into());
    }
    (cats, f)
}

fn expand_categories(cats: &[String]) -> Result<Vec<&'static str>, String> {
    let mut out = Vec::new();
    for c in cats {
        match c.as_str() {
            "all" => out.extend_from_slice(VALID_IDS),
            id if VALID_IDS.contains(&id) => {
                // static lifetime: VALID_IDS is &'static str
                let s = VALID_IDS
                    .iter()
                    .find(|x| **x == id)
                    .copied()
                    .ok_or_else(|| format!("unknown category {id}"))?;
                if !out.contains(&s) {
                    out.push(s);
                }
            }
            other => {
                return Err(format!(
                    "Unknown category '{other}'. Use one of: {}, all",
                    VALID_IDS.join(", ")
                ))
            }
        }
    }
    Ok(out)
}

fn title_of(id: &str) -> &str {
    CATEGORY_TITLES
        .iter()
        .find(|(i, _)| *i == id)
        .map(|(_, t)| *t)
        .unwrap_or(id)
}

fn run_pipeline(args: &[String], base: CleanFlags) -> Result<(), String> {
    let (raw, flags) = parse_flags(args);
    let flags = CleanFlags {
        dry_run: base.dry_run || flags.dry_run,
        json: base.json || flags.json,
        force: base.force || flags.force,
    };
    let ids = expand_categories(&raw)?;

    let home = dirs::home_dir().ok_or_else(|| "cannot resolve home".to_string())?;
    let ex_store = CleanupExclusions::load_default();
    let excluded: Vec<PathBuf> = ex_store.paths().to_vec();

    if !flags.json {
        eprintln!(
            "Scanning {} …",
            ids.iter()
                .map(|i| title_of(i))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }

    let results: Vec<CategoryResult> = ids
        .iter()
        .filter_map(|id| {
            let r = scan_category(id, title_of(id), &home, &excluded);
            if r.items.is_empty() {
                None
            } else {
                Some(r)
            }
        })
        .collect();

    if flags.json {
        return emit_json(&results);
    }

    if results.is_empty() {
        println!("No cleanup candidates found in readable locations.");
        return Ok(());
    }

    // 打印扫描结果
    let mut grand_all = 0u64;
    let mut grand_sel = 0u64;
    // 2026-10-05 迁移到 nt_term_viz::panel。
    //
    // 首版缺陷：手画框 + `{:<16}`，而 `cat.title` 与文件路径长度**不可预知**
    // ⇒ 内容宽随数据变化，而顶/底边是**手数横线**（各 52 个 `─`，vis=54）
    // ⇒ 路径一长就冲出框外。实测 `│ TOTAL  all 12  default-selected 3`
    // vis=35，而顶边 vis=54 ⇒ 首屏就已错位 19 列。
    //
    // 必须**先收集再渲染**：首版在 `for cat in &results` 里直接 println，
    //   而 render_panel 需要先知道全部行才能算内容宽 ⇒ 改成两段式。
    let mut lines: Vec<String> = Vec::new();
    for cat in &results {
        lines.push(format!(
            "{:<16} {:>6} items  all {}  default {}",
            cat.title,
            cat.items.len(),
            format_size(cat.total_bytes()),
            format_size(cat.selected_bytes())
        ));
        grand_all += cat.total_bytes();
        grand_sel += cat.selected_bytes();
        // 最多列前 8 项
        for item in cat.items.iter().take(8) {
            let reason = item
                .reclaim
                .map(|r| format!("  [{}]", r.label()))
                .unwrap_or_default();
            lines.push(format!(
                "  {}{}  {}",
                format_size(item.size_bytes),
                reason,
                item.path.display()
            ));
        }
        if cat.items.len() > 8 {
            lines.push(format!("  … +{} more", cat.items.len() - 8));
        }
    }
    lines.push(format!(
        "TOTAL  all {}  default-selected {}",
        format_size(grand_all),
        format_size(grand_sel)
    ));
    let borrowed: Vec<&str> = lines.iter().map(String::as_str).collect();
    for r in nt_term_viz::panel::render_panel("Cleanup Scan", &borrowed) {
        println!("{}", r);
    }

    let selected: Vec<_> = results
        .iter()
        .flat_map(|c| c.items.iter().filter(|i| i.selected).cloned())
        .collect();

    if selected.is_empty() {
        println!("No items selected. Nothing removed.");
        return Ok(());
    }

    if flags.dry_run {
        let eng = CleaningEngine::new(CleaningConfig {
            dry_run: true,
            use_allowlist: true,
            home: home.clone(),
            excluded: excluded.clone(),
        });
        let out = eng.clean_items(&selected);
        println!(
            "dry-run: would clean {} items ({}), skipped {}, failed {}",
            out.items_cleaned,
            format_size(out.freed_bytes),
            out.skipped.len(),
            out.failed.len()
        );
        return Ok(());
    }

    // 确认
    if !flags.force {
        if !std::io::stdin().is_terminal() {
            return Err(
                "Non-interactive terminal: re-run with --force to delete, or --dry-run/--json to report only."
                    .into(),
            );
        }
        print!(
            "Remove {} items ({})? [y/N] ",
            selected.len(),
            format_size(selected.iter().map(|i| i.size_bytes).sum::<u64>())
        );
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        if std::io::stdin().read_line(&mut line).is_err() {
            return Err("read failed".into());
        }
        let ans = line.trim().to_ascii_lowercase();
        if ans != "y" && ans != "yes" {
            println!("Cancelled. Nothing removed.");
            return Ok(());
        }
    }

    let eng = CleaningEngine::new(CleaningConfig {
        dry_run: false,
        use_allowlist: true,
        home: home.clone(),
        excluded: excluded.clone(),
    });
    let out = eng.clean_items(&selected);
    println!(
        "Cleaned {} items, freed {}",
        out.items_cleaned,
        format_size(out.freed_bytes)
    );
    if !out.skipped.is_empty() {
        println!("Skipped {}:", out.skipped.len());
        for (p, r) in out.skipped.iter().take(10) {
            println!("  {r}: {}", p.display());
        }
    }
    if !out.failed.is_empty() {
        println!("Failed {}:", out.failed.len());
        for (p, e) in out.failed.iter().take(10) {
            println!("  {e}: {}", p.display());
        }
        return Err(format!("{} item(s) failed", out.failed.len()));
    }
    Ok(())
}

fn emit_json(results: &[CategoryResult]) -> Result<(), String> {
    let cats: Vec<serde_json::Value> = results
        .iter()
        .map(|c| {
            serde_json::json!({
                "id": c.id,
                "title": c.title,
                "totalBytes": c.total_bytes(),
                "selectedBytes": c.selected_bytes(),
                "itemCount": c.items.len(),
                "items": c.items.iter().map(|i| serde_json::json!({
                    "path": i.path.to_string_lossy(),
                    "sizeBytes": i.size_bytes,
                    "selected": i.selected,
                    "tool": i.tool,
                })).collect::<Vec<_>>(),
            })
        })
        .collect();
    let out = serde_json::json!({
        "totalBytes": results.iter().map(|c| c.total_bytes()).sum::<u64>(),
        "categories": cats,
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?
    );
    Ok(())
}

/// 任意目录树的扫描 —— 找出"可回收"的目录，按落盘占用从大到小排。
///
/// 与默认流水线的分工：默认流水线走**固定目标表**（dev/junk/ai/trash），
/// 只认已知缓存路径；树扫描认的是目录本身 —— 它叫什么、旁边有没有清单文件、
/// 里面是不是缓存。任何目录都能扫。
fn run_scan(args: &[String]) -> Result<(), String> {
    let mut root: Option<PathBuf> = None;
    let mut min_bytes: u64 = 1024 * 1024;
    let mut remove = false;
    let mut json = false;
    let mut force = false;
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => json = true,
            "--force" => force = true,
            "--remove" => remove = true,
            "--min-bytes" => {
                index += 1;
                let raw = args
                    .get(index)
                    .ok_or_else(|| "--min-bytes needs a number".to_string())?;
                min_bytes = raw
                    .parse()
                    .map_err(|_| format!("--min-bytes needs a number, got {raw}"))?;
            }
            other if other.starts_with('-') => {
                return Err(format!("unknown flag {other}"));
            }
            other => {
                if root.is_some() {
                    return Err("only one directory at a time".into());
                }
                root = Some(PathBuf::from(other));
            }
        }
        index += 1;
    }
    let root = root.ok_or_else(|| {
        "usage: neotrix clean scan <dir> [--min-bytes N] [--json] [--remove] [--force]".to_string()
    })?;
    let root = std::fs::canonicalize(&root)
        .map_err(|e| format!("{}: {e}", root.display()))?;

    let candidates = scan_tree(&root, min_bytes);

    if json {
        return emit_scan_json(&root, &candidates);
    }

    if candidates.is_empty() {
        println!(
            "No reclaimable candidates under {} (>= {}).",
            root.display(),
            format_size(min_bytes)
        );
        return Ok(());
    }

    let mut lines: Vec<String> = Vec::new();
    for c in &candidates {
        lines.push(format!(
            "{:>9}  {:<14} {}",
            format_size(c.disk_bytes),
            c.reason.label(),
            c.path.display()
        ));
    }
    let total: u64 = candidates.iter().map(|c| c.disk_bytes).sum();
    lines.push(format!(
        "{} candidate(s), reclaimable {} (disk usage)",
        candidates.len(),
        format_size(total)
    ));
    let borrowed: Vec<&str> = lines.iter().map(String::as_str).collect();
    for r in nt_term_viz::panel::render_panel("Disk Tree Scan", &borrowed) {
        println!("{}", r);
    }

    if !remove {
        return Ok(());
    }

    // 真的要删：只删认得出原因、且原因本身允许默认回收的那些。
    let chosen: Vec<CleanableItem> = candidates
        .iter()
        .filter(|c| c.reason.selected_by_default())
        .map(|c| CleanableItem {
            name: c.name.clone(),
            path: c.path.clone(),
            size_bytes: c.disk_bytes,
            category: c.reason.label().to_string(),
            selected: true,
            age_days: c.age_days,
            tool: "tree scan".into(),
            reclaim: Some(c.reason),
        })
        .collect();

    if chosen.is_empty() {
        println!("Nothing in the default-reclaim set. Nothing removed.");
        return Ok(());
    }

    if !force {
        if !std::io::stdin().is_terminal() {
            return Err(
                "Non-interactive terminal: re-run with --force to delete, or drop --remove to report only."
                    .into(),
            );
        }
        print!(
            "Remove {} candidate(s) ({})? [y/N] ",
            chosen.len(),
            format_size(chosen.iter().map(|i| i.size_bytes).sum::<u64>())
        );
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        if std::io::stdin().read_line(&mut line).is_err() {
            return Err("read failed".into());
        }
        let ans = line.trim().to_ascii_lowercase();
        if ans != "y" && ans != "yes" {
            println!("Cancelled. Nothing removed.");
            return Ok(());
        }
    }

    let home = dirs::home_dir().ok_or_else(|| "cannot resolve home".to_string())?;
    let ex_store = CleanupExclusions::load_default();
    let excluded: Vec<PathBuf> = ex_store.paths().to_vec();
    let eng = CleaningEngine::new(CleaningConfig {
        dry_run: false,
        // 树扫描的路径不在固定 allow-list 里 ⇒ allow-list 不适用；
        // 其余守卫（根路径/符号链接/挂载点/系统树/凭据/云盘/排除表）照旧。
        use_allowlist: false,
        home,
        excluded,
    })
    // 扫描根边界：看着这棵树点头的，是这棵树，不是整台机器。
    .with_root(root);

    let out = eng.clean_items(&chosen);
    println!(
        "Cleaned {} candidate(s), freed {}",
        out.items_cleaned,
        format_size(out.freed_bytes)
    );
    if !out.skipped.is_empty() {
        println!("Skipped {}:", out.skipped.len());
        for (p, r) in out.skipped.iter().take(10) {
            println!("  {r}: {}", p.display());
        }
    }
    if !out.failed.is_empty() {
        println!("Failed {}:", out.failed.len());
        for (p, e) in out.failed.iter().take(10) {
            println!("  {e}: {}", p.display());
        }
        return Err(format!("{} item(s) failed", out.failed.len()));
    }
    Ok(())
}

fn emit_scan_json(root: &Path, candidates: &[TreeCandidate]) -> Result<(), String> {
    let items = candidates
        .iter()
        .map(|c| {
            serde_json::json!({
                "path": c.path.to_string_lossy(),
                "kind": c.kind.label(),
                "reason": c.reason.label(),
                "diskBytes": c.disk_bytes,
                "apparentBytes": c.apparent_bytes,
                "ageDays": c.age_days,
                "selectedByDefault": c.reason.selected_by_default(),
            })
        })
        .collect::<Vec<_>>();
    let out = serde_json::json!({
        "root": root.to_string_lossy(),
        "totalDiskBytes": candidates.iter().map(|c| c.disk_bytes).sum::<u64>(),
        "candidates": items,
    });
    println!(
        "{}",
        serde_json::to_string_pretty(&out).map_err(|e| e.to_string())?
    );
    Ok(())
}

fn run_exclude(args: &[String]) -> Result<(), String> {
    let mut store = CleanupExclusions::load_default();
    match args.first().map(String::as_str) {
        None | Some("list") => {
            if store.paths().is_empty() {
                println!("(no exclusions)");
            } else {
                for p in store.paths() {
                    println!("{}", p.display());
                }
            }
            Ok(())
        }
        Some("add") => {
            let path = args
                .get(1)
                .ok_or_else(|| "usage: neotrix clean exclude add <path>".to_string())?;
            let p = Path::new(path);
            if store.add(p).map_err(|e| e.to_string())? {
                println!("excluded {}", p.display());
            } else {
                println!("already excluded or invalid: {}", p.display());
            }
            Ok(())
        }
        Some("rm") | Some("remove") => {
            let path = args
                .get(1)
                .ok_or_else(|| "usage: neotrix clean exclude rm <path>".to_string())?;
            let p = Path::new(path);
            if store.remove(p).map_err(|e| e.to_string())? {
                println!("removed exclusion {}", p.display());
            } else {
                println!("not excluded: {}", p.display());
            }
            Ok(())
        }
        Some(other) => Err(format!(
            "unknown exclude subcommand {other}; use list|add|rm"
        )),
    }
}

//! `nt-audit` — 可脚本化审计 CLI (OCR `delegate/rules/session` 对应物).
//!
//! ```sh
//! nt-audit rules explain <path> [--layer custom --pattern 'src/**' --rule '...']
//! nt-audit diff-baseline <before.json> <after.json> [--reviewed a.rs,b.rs]
//! nt-audit filter-prompt   # 打印 review_filter prompt (喂给 LLM 后处理)
//! nt-audit parity --vectors .neotrix/parity/<name>.vectors.json [--check]
//! nt-audit fn-drift --db .project-map/edges-<crate>.jsonl [--only-different]
//! nt-audit mirror-scan [--min-overlap 0.5]
//! ```
//!
//! findings JSON schema: `[{path,category,severity,content,
//! suggestion?,existing_code?,start_line?,end_line?}]`.
//!
//! 收编说明（2026-10-14，EVOLUTION-ARCH Task 3）：`parity` / `fn-drift` /
//! `mirror-scan` 三工具仍是 Python 实现（语言无关方法论：行为对位与文本审计
//! 不值得重写为 Rust），本 CLI 只做**薄门面** —— 参数透传 + exit code 透传 +
//! 脚本缺失时 fail-closed 报错。真身仍在 `plugins/scripts/ops/nt_*.py`。

#![forbid(unsafe_code)]

use clap::{Parser, Subcommand};
use neotrix_audit::{
    AuditFinding, RuleScope, RuleResolver, compare_baseline, review_filter_prompt,
};
use neotrix_audit::nt_rules::builtin_system_rules;

#[derive(Debug, Parser)]
#[command(name = "nt-audit", version, about = "NeoTrix deterministic audit core")]
struct Cli {
    #[command(subcommand)]
    cmd: Cmd,
}

#[derive(Debug, Subcommand)]
enum Cmd {
    /// 解释某路径命中的审计规则 (OCR `rules check` 对应物).
    Rules {
        #[command(subcommand)]
        cmd: RulesCmd,
    },
    /// 基线对比四桶 (OCR `session compare` 对应物).
    DiffBaseline {
        before: String,
        after: String,
        /// 本轮看过的文件 (逗号分隔).
        #[arg(long, default_value = "")]
        reviewed: String,
    },
    /// 打印误报抑制 prompt.
    FilterPrompt,
    /// 行为对位 oracle（透传 plugins/scripts/ops/nt_parity_ref.py）.
    Parity {
        /// `.neotrix/parity/<name>.vectors.json`.
        #[arg(long)]
        vectors: String,
        /// 对方 crate 坐标（如 `lru@0.18.5`），缺省只列能力.
        #[arg(long, default_value = "")]
        krate: String,
        /// 输出 reference JSON 路径.
        #[arg(long, default_value = "")]
        out: String,
        /// 仅校验 vectors schema，不跑采集.
        #[arg(long, default_value_t = false)]
        check: bool,
    },
    /// 同名函数漂移审计（透传 plugins/scripts/ops/nt_fn_drift.py）.
    FnDrift {
        /// per-crate 边表（如 `.project-map/edges-neotrix.jsonl`）.
        #[arg(long)]
        db: String,
        /// 只报实现不同的对.
        #[arg(long, default_value_t = false)]
        only_different: bool,
    },
    /// 镜像分叉审计（透传 plugins/scripts/ops/nt_mirror_scan.py）.
    MirrorScan {
        /// 只看重叠度 >= 此值的对.
        #[arg(long, default_value_t = 0.5)]
        min_overlap: f64,
    },
}

#[derive(Debug, Subcommand)]
enum RulesCmd {
    Explain {
        path: String,
        /// 追加 custom 层规则文本.
        #[arg(long, default_value = "")]
        rule: String,
        /// custom 层 glob.
        #[arg(long, default_value = "**")]
        pattern: String,
    },
}

fn main() {
    if let Err(err) = real_main() {
        eprintln!("nt-audit: {err}");
        std::process::exit(1);
    }
}

fn real_main() -> Result<(), String> {
    let cli = Cli::parse();
    match cli.cmd {
        Cmd::Rules { cmd: RulesCmd::Explain { path, rule, pattern } } => {
            let mut resolver = RuleResolver::new();
            if !rule.trim().is_empty() {
                resolver.add(RuleScope::Custom, pattern.trim(), rule.trim());
            }
            for entry in builtin_system_rules() {
                resolver.add(RuleScope::System, &entry.pattern, &entry.rule);
            }
            match resolver.resolve(path.trim()) {
                Some(hit) => {
                    println!("layer={} pattern={}", hit.layer.as_str(), hit.pattern);
                    println!("---");
                    println!("{}", hit.text);
                }
                None => println!("no rule matched"),
            }
            Ok(())
        }
        Cmd::DiffBaseline { before, after, reviewed } => {
            let before_findings = read_findings(&before)?;
            let after_findings = read_findings(&after)?;
            let reviewed_list: Vec<String> = reviewed
                .split(',')
                .map(str::trim)
                .filter(|item| !item.is_empty())
                .map(str::to_owned)
                .collect();
            let diff = compare_baseline(&before_findings, &after_findings, &reviewed_list);
            println!(
                "{}",
                serde_json::json!({
                    "new": diff.new,
                    "persisting": diff.persisting,
                    "resolved": diff.resolved,
                    "not_reviewed": diff.not_reviewed,
                })
            );
            Ok(())
        }
        Cmd::FilterPrompt => {
            print!("{}", review_filter_prompt());
            Ok(())
        }
        Cmd::Parity { vectors, krate, out, check } => {
            let mut args: Vec<String> = vec![
                script_path("nt_parity_ref.py"),
                "--vectors".to_string(),
                vectors,
            ];
            if !krate.trim().is_empty() {
                args.push("--crate".to_string());
                args.push(krate);
            }
            if !out.trim().is_empty() {
                args.push("--out".to_string());
                args.push(out);
            }
            if check {
                args.push("--check".to_string());
            }
            run_audit_script(&args)
        }
        Cmd::FnDrift { db, only_different } => {
            let mut args: Vec<String> = vec![
                script_path("nt_fn_drift.py"),
                "--db".to_string(),
                db,
            ];
            if only_different {
                args.push("--only-different".to_string());
            }
            run_audit_script(&args)
        }
        Cmd::MirrorScan { min_overlap } => run_audit_script(&[
            script_path("nt_mirror_scan.py"),
            "--min-overlap".to_string(),
            min_overlap.to_string(),
        ]),
    }
}

fn read_findings(path: &str) -> Result<Vec<AuditFinding>, String> {
    let raw = std::fs::read_to_string(path).map_err(|err| err.to_string())?;
    serde_json::from_str(&raw).map_err(|err| err.to_string())
}

/// 收编脚本路径：相对仓库根 `plugins/scripts/ops/<name>`。
/// 定位策略：从 cwd 向上找 `plugins/scripts/ops/<name>`，找不到即 fail-closed。
fn script_path(name: &str) -> String {
    let mut dir = std::env::current_dir().unwrap_or_else(|_| std::path::PathBuf::from("."));
    loop {
        let cand = dir.join("plugins").join("scripts").join("ops").join(name);
        if cand.is_file() {
            return cand.to_string_lossy().into_owned();
        }
        match dir.parent() {
            Some(p) => dir = p.to_path_buf(),
            None => break,
        }
    }
    // 降级：相对路径（run_audit_script 会报 python3 的真实错误）。
    format!("plugins/scripts/ops/{name}")
}

/// 薄门面执行器：`python3 <script> <args...>`，stdio 继承，exit code 透传。
/// fail-closed：脚本缺失 / python3 缺失 / 非零退出一律 Err（不静默绿）。
fn run_audit_script(args: &[String]) -> Result<(), String> {
    let (script, rest) = args.split_first().ok_or_else(|| "empty audit args".to_string())?;
    if !std::path::Path::new(script).is_file() {
        return Err(format!("audit script missing (run from repo root): {script}"));
    }
    let status = std::process::Command::new("python3")
        .arg(script)
        .args(rest)
        .stdin(std::process::Stdio::inherit())
        .stdout(std::process::Stdio::inherit())
        .stderr(std::process::Stdio::inherit())
        .status()
        .map_err(|err| format!("spawn python3: {err}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("audit script failed: {script} exit={status}"))
    }
}

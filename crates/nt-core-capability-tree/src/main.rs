use clap::Parser;
use nt_core_capability_tree::nt_term::{self, Basis};
use nt_core_capability_tree::CapabilityCli;

/// `term-check` 子命令的参数。
///
/// 与 `CapabilityCli` **分开定义**：`cli.rs` 是他窗 WIP（ADR P0 action 6
/// 未改写路径），不在本任务的可改文件清单里 ⇒ 子命令解析放在本文件，
/// 既不动既有子命令的行为，又让类型检查器有**生产入口**
/// （R-P79：导出 ≠ 接入，只有测试不算接线）。
#[derive(Parser, Debug)]
#[command(name = "neotrix-capability term-check", about = "能力项类型检查（ADR §4.5.4）")]
struct TermCheckCli {
    /// 子命令名（固定 `term-check`；由 `main` 分派进来，故不参与语义）
    #[arg(value_name = "SUBCOMMAND", default_value = "term-check", hide = true)]
    subcommand: String,

    /// 待检查的项（前缀 s-表达式，如 `seq(p.pure.kernel, lift(p.pure.kernel))`）
    #[arg(long)]
    term: String,

    /// 期望签名（如 `Any -> Any`、`A -> B`）；省略则只验良构
    #[arg(long)]
    goal: Option<String>,

    /// 描述长度预算（ADR §4.5.4：成本里必须含 description length）
    #[arg(long, default_value_t = 64)]
    budget: usize,
}

fn main() {
    // `term-check` 在本文件接管；其余子命令原样走 `CapabilityCli`（行为不变）。
    if let Some(argv) = term_check_argv() {
        std::process::exit(run_term_check(argv));
    }
    let cli = CapabilityCli::parse();
    if let Err(e) = cli.run() {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}

/// 判定本次调用是不是 `term-check`（返回完整 argv 供子解析器使用）。
///
/// 只跳过 `CapabilityCli` 的两个**全局**选项（`--registry` / `--cycle`）
/// 及其取值，其余位置上的第一个非选项参数即子命令名。
fn term_check_argv() -> Option<Vec<String>> {
    let argv: Vec<String> = std::env::args().collect();
    if argv.len() < 2 {
        return None;
    }
    let mut i = 1usize;
    while i < argv.len() {
        let arg = argv[i].clone();
        if arg == "--registry" || arg == "--cycle" {
            i += 2;
            continue;
        }
        if arg.starts_with("--registry=") || arg.starts_with("--cycle=") {
            i += 1;
            continue;
        }
        if arg.starts_with('-') {
            i += 1;
            continue;
        }
        if arg == "term-check" {
            return Some(argv);
        }
        return None;
    }
    None
}

/// 跑 `term-check`：成功退出码 0，失败退出码非 0（fail-closed）。
fn run_term_check(argv: Vec<String>) -> i32 {
    let cli = match TermCheckCli::try_parse_from(&argv) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("term-check: 参数错误: {e}");
            return 2;
        }
    };
    let basis = match Basis::load() {
        Ok(b) => b,
        Err(e) => {
            eprintln!("term-check: FAIL\n  原因: {e}");
            return 1;
        }
    };
    match nt_term::check_term_text(&basis, &cli.term, cli.goal.as_deref(), cli.budget) {
        Ok(report) => {
            print!("{report}");
            0
        }
        Err(e) => {
            eprintln!("term-check: FAIL\n  原因: {e}");
            1
        }
    }
}

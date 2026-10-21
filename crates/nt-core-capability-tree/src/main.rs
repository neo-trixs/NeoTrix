use clap::Parser;
use nt_core_capability_tree::nt_synth::{self, CostLedger, SynthOptions, SynthOutcome};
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
    // `term-check` / `synthesize` 在本文件接管；其余子命令原样走 `CapabilityCli`（行为不变）。
    if let Some(argv) = term_check_argv() {
        std::process::exit(run_term_check(argv));
    }
    if let Some(argv) = synthesize_argv() {
        std::process::exit(run_synthesize(argv));
    }
    let cli = CapabilityCli::parse();
    if let Err(e) = cli.run() {
        eprintln!("Error: {}", e);
        std::process::exit(1);
    }
}

/// `synthesize` 子命令的参数。
///
/// 与 `TermCheckCli` **分开定义**：`cli.rs` 是他窗 WIP ⇒ 子命令解析放在本文件，
/// 既不动既有子命令的行为，又让合成器有**生产入口**
/// （R-P79：导出 ≠ 接入，只有测试不算接线）。
#[derive(Parser, Debug)]
#[command(name = "neotrix-capability synthesize", about = "能力项合成（ADR §4.5.4）")]
struct SynthCli {
    /// 子命令名（固定 `synthesize`；由 `main` 分派进来，故不参与语义）
    #[arg(value_name = "SUBCOMMAND", default_value = "synthesize", hide = true)]
    subcommand: String,

    /// 目标签名（如 `Any -> Any`、`Int -> Bool`）；与 `--cell/--slice` 二选一
    #[arg(long)]
    goal: Option<String>,

    /// 幻方格 id（如 `p_g`）—— 目标由**该格的切片契约**给出
    #[arg(long)]
    cell: Option<String>,

    /// 切片 id（如 `input_length_admission`）—— 须与 `--cell` 同时给
    #[arg(long)]
    slice: Option<String>,

    /// 描述长度预算（ADR §4.5.4：成本里必须含 description length）
    #[arg(long, default_value_t = 64)]
    budget: usize,

    /// 反向搜索的最大深度（law 应用层数）
    #[arg(long, default_value_t = 3)]
    max_depth: usize,

    /// 信任级别（ADR 伪码的 `trust`；本轮只记账，不据此调整搜索范围）
    #[arg(long, default_value = "")]
    trust: String,
}

/// 判定本次调用是不是 `synthesize`（返回完整 argv 供子解析器使用）。
fn synthesize_argv() -> Option<Vec<String>> {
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
        if arg == "synthesize" {
            return Some(argv);
        }
        return None;
    }
    None
}

/// 跑 `synthesize`：找到项退出码 0；`Hole`（合不出来）退出码 1
/// （fail-closed：调用方不许把「合不出来」当成功）。
fn run_synthesize(argv: Vec<String>) -> i32 {
    let cli = match SynthCli::try_parse_from(&argv) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("synthesize: 参数错误: {e}");
            return 2;
        }
    };
    let basis = match Basis::load() {
        Ok(b) => b,
        Err(e) => {
            eprintln!("synthesize: FAIL\n  原因: {e}");
            return 1;
        }
    };
    let opts = SynthOptions {
        budget: cli.budget,
        max_depth: cli.max_depth,
        trust: cli.trust,
        ..SynthOptions::default()
    };
    // 两条路径：**显式目标**（`--goal`）与**切片契约**（`--cell/--slice`）。
    // `--slice` 也接受**合并写法** `<格 id>/<切片 id>`（与子代理给的接口一致 ⇒ 两种都能用）。
    let mut cell_arg = cli.cell.clone();
    let mut slice_arg = cli.slice.clone();
    if cell_arg.is_none() {
        if let Some(spec) = slice_arg.as_deref() {
            if let Some((cell_id, slice_id)) = spec.split_once('/') {
                cell_arg = Some(cell_id.to_owned());
                slice_arg = Some(slice_id.to_owned());
            }
        }
    }
    let has_cell = cell_arg.is_some() || slice_arg.is_some();
    if has_cell {
        let (Some(cell_id), Some(slice_id)) = (cell_arg.as_deref(), slice_arg.as_deref()) else {
            eprintln!("synthesize: 参数错误: `--cell` 与 `--slice` 必须同时给（或 `--slice <格id>/<切片id>`）");
            return 2;
        };
        let ledger = match CostLedger::load() {
            Ok(l) => l,
            Err(e) => {
                eprintln!("synthesize: FAIL\n  原因: {e}");
                return 1;
            }
        };
        let square = match nt_synth::SquareLedger::load() {
            Ok(s) => s,
            Err(e) => {
                eprintln!("synthesize: FAIL\n  原因: {e}");
                return 1;
            }
        };
        return match nt_synth::synthesize_slice(&basis, &ledger, &square, cell_id, slice_id, &opts) {
            Ok(outcome) => {
                print!("{outcome}");
                if matches!(outcome, nt_synth::SliceOutcome::Found(_)) {
                    0
                } else {
                    1
                }
            }
            Err(e) => {
                eprintln!("synthesize: FAIL\n  原因: {e}");
                1
            }
        };
    }
    let Some(goal) = cli.goal.as_deref() else {
        eprintln!("synthesize: 参数错误: 必须给 `--goal` 或 `--cell` + `--slice`");
        return 2;
    };
    match nt_synth::synthesize(&basis, goal, &opts) {
        Ok(SynthOutcome::Found(sol)) => {
            print!("{sol}");
            0
        }
        Ok(SynthOutcome::Hole(hole)) => {
            eprint!("{hole}");
            1
        }
        Err(e) => {
            eprintln!("synthesize: FAIL\n  原因: {e}");
            1
        }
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

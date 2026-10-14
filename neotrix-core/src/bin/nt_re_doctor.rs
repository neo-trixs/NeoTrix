//! `nt_re_doctor` — RE 能力面的诊断 CLI（R-P79 生产接线）
//!
//! ## 为什么要有这个 bin
//!
//! RE 域的裁决是「某目标此刻能不能被可信地分析」，但**没人会去调库函数**。
//! 没有 CLI 就没有生产消费者 ⇒ 按 R-P79「导出 ≠ 接入」，这个域等于没建成。
//! 本 bin 把裁决变成一条命令，让人在**准备分析之前**就知道缺什么工具。
//!
//! ## 用法
//!
//! ```text
//! nt_re_doctor                 # 列出全部已注册工具与可用性
//! nt_re_doctor --target apk    # 只看某个目标的适用工具
//! nt_re_doctor --verdict       # 只输出「可不可分析」结论（机器可读）
//! ```
//!
//! ## 退出码
//!
//! - `0`：`--verdict` 且该目标可分析；或非 verdict 模式（纯报告）
//! - `2`：参数错
//! - `3`：`--verdict` 且该目标**不可分析**（缺工具）—— CI 可用它当门

use neotrix::l2_perception::nt_world::re::{
    analyzability_line, probe_report, ReRegistry, ReTarget,
};

const USAGE: &str = "\
用法: nt_re_doctor [--target apk|dotnet|js|il2cpp|network|native] [--verdict]

  （无参）      列出全部已注册 RE 工具与本机可用性
  --target T    只看目标形态 T 的适用工具，并给出可分析性结论
  --verdict     只打印结论行（机器可读）；可分析 exit 0，不可分析 exit 3
";

fn main() {
    let argv: Vec<String> = std::env::args().skip(1).collect();
    let mut target: Option<ReTarget> = None;
    let mut verdict_only = false;

    let mut i = 0;
    while i < argv.len() {
        match argv[i].as_str() {
            "--help" | "-h" => {
                println!("{USAGE}");
                return;
            }
            "--verdict" => verdict_only = true,
            "--target" => {
                i += 1;
                let raw = argv.get(i).cloned().unwrap_or_default();
                match parse_target(&raw) {
                    Some(t) => target = Some(t),
                    None => {
                        eprintln!("未知目标形态 `{raw}`\n{USAGE}");
                        std::process::exit(2);
                    }
                }
            }
            other => {
                eprintln!("未知参数 {other}\n{USAGE}");
                std::process::exit(2);
            }
        }
        i += 1;
    }

    let reg = ReRegistry::with_defaults();

    // ── 结论模式：只回答「能不能分析」，供 CI 当门 ──
    if let Some(t) = target {
        let line = analyzability_line(&reg, t);
        if verdict_only {
            println!("{line}");
        } else {
            println!("══ 目标：{t:?} ══");
            print_tools(&reg, Some(t));
            println!("\n结论：{line}");
        }
        if verdict_only {
            std::process::exit(if is_analyzable(&reg, t) { 0 } else { 3 });
        }
        return;
    }

    // 无 --target 的 verdict 模式无意义（没有裁决对象）。
    if verdict_only {
        eprintln!("--verdict 必须与 --target 同用（要对哪个目标下结论？）");
        std::process::exit(2);
    }

    println!("══ RE 工具可用性（本机实测）══");
    print_tools(&reg, None);
    println!("\n提示：`--target <形态>` 可下「该目标可否分析」的结论。");
}

fn print_tools(reg: &ReRegistry, only: Option<ReTarget>) {
    let rows = probe_report(reg);
    let mut any = false;
    for (name, probe) in rows {
        let cap = reg.all().into_iter().find(|c| c.name == name);
        let cap = match cap {
            Some(c) => c,
            None => continue,
        };
        if let Some(t) = only {
            if cap.target != t {
                continue;
            }
        }
        any = true;
        match probe {
            neotrix::l2_perception::nt_world::re::ReProbe::Available { version } => {
                let v = if version.is_empty() {
                    "（未报版本）"
                } else {
                    &version
                };
                println!("  ✅ {:<12} {:<10} {}", cap.name, cap.kind.to_string(), v);
            }
            neotrix::l2_perception::nt_world::re::ReProbe::Missing { hint } => {
                println!(
                    "  ❌ {:<12} {:<10} {}",
                    cap.name,
                    cap.kind.to_string(),
                    hint
                );
            }
        }
    }
    if !any {
        println!("  （该目标形态下没有已注册工具）");
    }
}

fn is_analyzable(reg: &ReRegistry, target: ReTarget) -> bool {
    let probe = neotrix::l2_perception::nt_world::re::system_probe(reg);
    reg.analyzable(target, &probe).is_ready()
}

fn parse_target(raw: &str) -> Option<ReTarget> {
    match raw {
        "apk" | "android" => Some(ReTarget::AndroidApk),
        "native" | "bin" => Some(ReTarget::NativeBinary),
        "dotnet" | "assembly" => Some(ReTarget::DotNetAssembly),
        "js" | "javascript" => Some(ReTarget::JavaScriptBundle),
        "il2cpp" => Some(ReTarget::Il2CppBinary),
        "network" | "traffic" => Some(ReTarget::NetworkTraffic),
        _ => None,
    }
}

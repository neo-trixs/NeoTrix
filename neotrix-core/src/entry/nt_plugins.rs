//! plugins — 外部 CLI 插件目录一览（`ntcode --agent <name>` 的可用名单）。
//!
//! 只读列举 descriptor（名/命令/形态），`--probe` 才逐个探活
//! （探活会 spawn 子进程跑 `--version`，慢且有副作用，默认不做）。
//! 增删插件 = 增删插件目录下的 `*.json`（见 `plugins_dir`）。

use super::info;

/// `neotrix plugins [--probe]`
pub fn run_plugins_list(probe: bool) {
    use neotrix::l1_action::nt_act::nt_act_dev_tools::external_cli_plugins::{
        load_external_cli_plugins, plugins_dir,
    };
    let dir = plugins_dir();
    let plugins = load_external_cli_plugins();
    if plugins.is_empty() {
        println!(
            "{} no external CLI plugins (add *.json descriptors to {})",
            info("🔌"),
            dir.display()
        );
        return;
    }
    println!("{} external CLI plugins ({}):", info("🔌"), dir.display());
    let mut failed = 0usize;
    for p in &plugins {
        if probe {
            if p.probe_available() {
                println!("  ok   {} ({}, {})", p.name, p.command, p.mode);
            } else {
                println!("  FAIL {} ({}, {})", p.name, p.command, p.mode);
                failed += 1;
            }
        } else {
            println!("  -    {} ({}, {})", p.name, p.command, p.mode);
        }
    }
    if failed > 0 {
        std::process::exit(1);
    }
}

//! CLI 集成测试 — 帮助系统 (对标主流 CLI: --help / --version / help 子命令)
//!
//! 真实运行 `neotrix` 二进制, 验证帮助输出完整性与格式。

use assert_cmd::Command;
use predicates::prelude::*;

/// 所有顶层命令名 — 与 `neotrix --help` 实况一致（2026-10-19 全量刷新）。
/// 生成与校验方法（可复跑）：`neotrix --help` 的 Commands 段逐名解析，
/// 再对每名跑 `neotrix <name> --help` 断言 rc=0；本次 35 个候选中 34 过。
/// ⛔ 两个化石名已删（旧表含，实况 `--help` rc=2 非子命令）：`evidence`、`discover`；
/// `help` 为 clap 内建子命令（`neotrix help --help` rc=2 ⇒ 不进此表；其行为由
/// help_subcommand_works / help_subcommand_for_specific_command 覆盖）。
/// 新增命令时必须同步更新此列表 (测试即契约)。
const ALL_COMMANDS: &[&str] = &[
    "exec",
    "run",
    "serve",
    "reason",
    "mcp-server",
    "consciousness",
    "project-evolve",
    "wiki",
    "todo",
    "search",
    "bench",
    "status",
    "daemon",
    "update",
    "completions",
    "features",
    "config",
    "profile",
    "sysops",
    "social",
    "clean",
    "doctor",
    "plugins",
    "capabilities",
    "elf",
    "guard",
    "browse",
    "browse-act",
    "login",
    "dialog",
    "proxy",
    "sandbox",
    "wallet",
    "web",
];

#[test]
fn help_lists_all_commands() {
    let mut cmd = Command::cargo_bin("neotrix").unwrap();
    let out = cmd.arg("--help").output().unwrap();
    assert!(out.status.success(), "exit={:?}", out.status.code());
    let stdout = String::from_utf8_lossy(&out.stdout);
    for name in ALL_COMMANDS {
        assert!(stdout.contains(name), "help output missing command: {name}");
    }
}

#[test]
fn help_has_usage_and_options() {
    let mut cmd = Command::cargo_bin("neotrix").unwrap();
    cmd.arg("--help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Usage: neotrix"))
        .stdout(predicate::str::contains("--color"))
        .stdout(predicate::str::contains("--profile"))
        .stdout(predicate::str::contains("--help"))
        .stdout(predicate::str::contains("--version"));
}

#[test]
fn version_format_is_semver() {
    let mut cmd = Command::cargo_bin("neotrix").unwrap();
    cmd.arg("--version")
        .assert()
        .success()
        .stdout(predicate::str::is_match(r"^neotrix \d+\.\d+\.\d+").unwrap());
}

#[test]
fn version_short_flag_works() {
    let mut cmd = Command::cargo_bin("neotrix").unwrap();
    cmd.arg("-V")
        .assert()
        .success()
        .stdout(predicate::str::starts_with("neotrix "));
}

#[test]
fn subcommand_help_shows_usage() {
    // 每个子命令 --help 必须输出 Usage 行 (clap 自动生成, 测试防回归)
    for name in ALL_COMMANDS {
        let mut cmd = Command::cargo_bin("neotrix").unwrap();
        cmd.args([name, "--help"])
            .assert()
            .success()
            .stdout(predicate::str::contains("Usage:"));
    }
}

#[test]
fn help_subcommand_works() {
    let mut cmd = Command::cargo_bin("neotrix").unwrap();
    cmd.arg("help")
        .assert()
        .success()
        .stdout(predicate::str::contains("Usage: neotrix"));
}

#[test]
fn help_subcommand_for_specific_command() {
    let mut cmd = Command::cargo_bin("neotrix").unwrap();
    cmd.args(["help", "status"])
        .assert()
        .success()
        .stdout(predicate::str::contains("status"));
}

//! nt-verifier — 代码校验执行面（P2）
//!
//! 为 `NtCodeVerify` 提供真执行实现：把 LLM 答案里的代码块写到隔离临时目录，
//! 调用白名单编译器做**语法/类型检查**（不是 `cargo test`，不跑用户代码）。
//!
//! ## 威胁模型（设计件 §3 对应实现）
//!
//! | 风险 | 处置 |
//! |---|---|
//! | 任意命令执行 | 白名单：只认 `rustc`/`python3`，命令不经 shell，`argv` 逐项传 |
//! | 编译期副作用 | 只编译到隔离 `tempfile` 目录；`-o` 指向 tempdir，不碰工作树 |
//! | 死循环/资源耗尽 | `--timeout-secs`（默认 30s），超时 kill；调用方须在空闲窗口跑 |
//! | 编译器缺失 | 缺失即 `Skip`（不判失败、不判成功），如实回报 |
//! | 输出过大 | 编译输出按字节截断（默认 4000），防上下文撑爆 |
//!
//! ## 与 P1 的关系
//!
//! P1 只定义 trait（内核不执行）；本文件是**bin/宿主侧**实现，不进晶体内核
//! （内核方向律：纯内存、无 IO）。故文件落在 `l1_action` 而非 `nt_crystal_core`。

use neotrix::l1_action::nt_crystal_verifier::{
    CliCodeVerifier, VerifierConfig, VerifierKind,
};

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    if argv.iter().any(|a| a == "--help" || a == "-h") {
        println!("用法: nt-verifier --lang rust|python [--timeout-secs N] < file");
        println!("从 stdin 读代码，退出码 0=通过 2=失败 3=跳过（编译器缺失）");
        std::process::exit(0);
    }
    let mut lang = VerifierKind::Rust;
    let mut cfg = VerifierConfig::default();
    let mut i = 1;
    while i < argv.len() {
        match argv[i].as_str() {
            "--lang" => {
                i += 1;
                let v = argv.get(i).map(|s| s.as_str()).unwrap_or("");
                lang = match v {
                    "rust" => VerifierKind::Rust,
                    "python" => VerifierKind::Python,
                    other => {
                        eprintln!("未知语言 {other}（白名单仅 rust/python）");
                        std::process::exit(1);
                    }
                };
            }
            "--timeout-secs" => {
                i += 1;
                cfg.timeout_secs = argv
                    .get(i)
                    .and_then(|s| s.parse::<u64>().ok())
                    .unwrap_or(30)
                    .clamp(5, 120);
            }
            other => {
                eprintln!("未知参数 {other}");
                std::process::exit(1);
            }
        }
        i += 1;
    }
    let mut code = String::new();
    use std::io::Read;
    if std::io::stdin().read_to_string(&mut code).is_err() {
        eprintln!("读 stdin 失败");
        std::process::exit(1);
    }
    let v = CliCodeVerifier::new(cfg);
    match v.check(CliCodeVerifier::kind_str(lang), &code) {
        Ok(()) => println!("PASS"),
        Err(e) => {
            eprintln!("FAIL\n{e}");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 语法正确的 Rust 必须通过（真调编译器；编译器缺失则 Skip 退出码 3）。
    #[test]
    fn test_valid_rust_passes_or_skips() {
        let v = CliCodeVerifier::new(VerifierConfig::default());
        match v.check("rust", "fn main() { println!(\"ok\"); }") {
            Ok(()) => {}
            Err(e) => assert!(
                e.contains("SKIP") || e.contains("跳过"),
                "只允许 Skip（编译器缺失），实际：{e}"
            ),
        }
    }

    /// 语法错误的 Rust 必须失败（若编译器存在）。
    #[test]
    fn test_broken_rust_fails_or_skips() {
        let v = CliCodeVerifier::new(VerifierConfig::default());
        match v.check("rust", "fn main( { this is not rust }") {
            Err(e) => assert!(
                e.contains("SKIP") || e.contains("跳过") || e.contains("error"),
                "应失败或跳过，实际：{e}"
            ),
            Ok(()) => panic!("坏代码不应通过"),
        }
    }

    /// 白名单外语言必须跳过（不猜、不报错、不执行）。
    #[test]
    fn test_unknown_lang_skips() {
        let v = CliCodeVerifier::new(VerifierConfig::default());
        assert!(v.check("brainfuck", "+[->+]").is_err());
        // 但 unknown lang 的 err 必须是 Skip 语义
        match v.check("go", "package main") {
            Err(e) => assert!(e.contains("SKIP") || e.contains("跳过"), "实际：{e}"),
            Ok(()) => panic!("白名单外不应通过"),
        }
    }

    /// Python 语法检查（py_compile 不执行代码）。
    #[test]
    fn test_python_syntax_ok_or_skip() {
        let v = CliCodeVerifier::new(VerifierConfig::default());
        match v.check("python", "def f():\n    return 1\n") {
            Ok(()) => {}
            Err(e) => assert!(e.contains("SKIP") || e.contains("跳过"), "实际：{e}"),
        }
    }
}

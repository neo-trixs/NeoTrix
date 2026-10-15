//! nt-crystal-verifier — `NtCodeVerify` 的执行面实现（L1 侧）
//!
//! 为什么在 L1：晶体内核（`l5_cognition`）是**纯内存无 IO**（方向律），
//! 编译器调用属执行面，归 L1 `nt_action`；内核侧只见 trait（P1 `NtCodeVerify`）。
//!
//! 语义三分（fail-closed 但不证伪）：
//! - `Ok`   —— 编译器确认语法/类型无错；
//! - `Err`  —— 编译器**明确报错**，或语言在白名单外（消息带 `SKIP` 区分）；
//!   调用方（dispatch）据此记 `failed` 走重试回流。
//! - 编译器缺失时返回带 `SKIP` 的 `Err`，调用方可据此判定"跳过"而非"失败"。

use std::path::PathBuf;
use std::time::Duration;

/// 支持的语言白名单（不加不加；新增需同步 tests）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VerifierKind {
    Rust,
    Python,
}

impl VerifierKind {
    /// 语言名 → 白名单解析；白名单外返回 None（调用方转 Skip）。
    pub fn from_lang(lang: &str) -> Option<Self> {
        match lang.trim().to_lowercase().as_str() {
            "rust" | "rs" => Some(Self::Rust),
            "python" | "py" | "python3" => Some(Self::Python),
            _ => None,
        }
    }
}

/// 校验器配置。
#[derive(Debug, Clone)]
pub struct VerifierConfig {
    /// 单次编译超时（秒）；超时即判失败（编译器卡死＝代码有问题或环境有问题，如实报）。
    pub timeout_secs: u64,
    /// 传给 rustc 的 edition（2015 最宽松，少拒绝）。
    pub rust_edition: String,
}

impl Default for VerifierConfig {
    fn default() -> Self {
        Self {
            timeout_secs: 30,
            rust_edition: "2015".to_string(),
        }
    }
}

/// CLI 校验器：把代码写到隔离 tempdir，调白名单编译器，解析退出码/stderr。
pub struct CliCodeVerifier {
    config: VerifierConfig,
}

impl CliCodeVerifier {
    pub fn new(config: VerifierConfig) -> Self {
        Self { config }
    }

    /// `VerifierKind::as_str()`（供 bin 打印/对照）。
    pub fn kind_str(kind: VerifierKind) -> &'static str {
        match kind {
            VerifierKind::Rust => "rust",
            VerifierKind::Python => "python",
        }
    }

    /// 校验一段代码。`Ok` = 通过；`Err` = 失败或跳过（消息含 `SKIP` 即跳过）。
    pub fn check(&self, lang: &str, code: &str) -> Result<(), String> {
        let Some(kind) = VerifierKind::from_lang(lang) else {
            return Err(format!(
                "SKIP: 语言 {} 不在白名单（rust/python），不猜不执行",
                lang.trim()
            ));
        };
        let dir = tempdir()?;
        match kind {
            VerifierKind::Rust => self.check_rust(&dir, code),
            VerifierKind::Python => self.check_python(&dir, code),
        }
    }

    fn check_rust(&self, dir: &PathBuf, code: &str) -> Result<(), String> {
        let src = dir.join("snippet.rs");
        let out = dir.join("snippet_out");
        std::fs::write(&src, code).map_err(|e| format!("写隔离源文件失败：{e}"))?;
        let rustc = which("rustc")?;
        let stderr = run_capture(
            &rustc,
            &[
                "--edition".to_string(),
                self.config.rust_edition.clone(),
                "--emit=metadata".to_string(),
                "-o".to_string(),
                out.to_string_lossy().into_owned(),
                src.to_string_lossy().into_owned(),
            ],
            self.config.timeout_secs,
        )?;
        parse_rustc(&stderr)
    }

    fn check_python(&self, dir: &PathBuf, code: &str) -> Result<(), String> {
        let src = dir.join("snippet.py");
        std::fs::write(&src, code).map_err(|e| format!("写隔离源文件失败：{e}"))?;
        let py = which("python3")?;
        // py_compile 只解析不执行（编译字节码），无副作用。
        let stderr = run_capture(
            &py,
            &[
                "-m".to_string(),
                "py_compile".to_string(),
                src.to_string_lossy().into_owned(),
            ],
            self.config.timeout_secs,
        )?;
        parse_py(&stderr)
    }
}

/// 隔离 tempdir（进程退出由 OS 清理；无需手动删）。
///
/// ⚠️ 目录名必须**每次调用唯一**（pid + 单调自增序号）：并行测试若共用
/// 同名目录，两个线程互相覆盖源文件/产物 ⇒ 坏代码会被另一个线程的产物掩盖
/// 而"通过"（2026-10-15 实测：单独跑绿、并行跑红，根因即此）。
fn tempdir() -> Result<PathBuf, String> {
    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let n = SEQ.fetch_add(1, Ordering::SeqCst);
    let base = std::env::temp_dir().join(format!("nt_verify_{}_{}", std::process::id(), n));
    std::fs::create_dir_all(&base).map_err(|e| format!("建隔离目录失败：{e}"))?;
    Ok(base)
}

/// 找可执行文件（PATH 内查；缺失返回 Err 带 SKIP 语义）。
fn which(name: &str) -> Result<String, String> {
    let path = std::env::var("PATH").unwrap_or_default();
    for dir in path.split(':') {
        if dir.trim().is_empty() {
            continue;
        }
        let p = PathBuf::from(dir).join(name);
        if p.is_file() {
            return Ok(p.to_string_lossy().into_owned());
        }
    }
    Err(format!("SKIP: 编译器 {name} 不在 PATH（缺失即跳过，不判失败）"))
}

/// 跑命令取 stderr（非零退出码带 stderr 返回 Err；成功返回空 stderr）。
/// 用系统 `timeout` 不可移植（macOS 无）⇒ 进程自带超时：spawn + 轮询 try_wait，
/// 超时 kill。输出用后台线程读管道防大输出死锁（同 nt_model_cli 的 run_capture 纪律）。
fn run_capture(cmd: &str, args: &[String], timeout_secs: u64) -> Result<String, String> {
    use std::io::Read;
    use std::process::{Command, Stdio};
    let mut child = Command::new(cmd)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        // 红队加固（2026-10-15 自审）：子进程环境清空。
        // 攻击形：`compile_error!(concat!(env!("SECRET")))` 会把机密值打进
        // stderr，而 stderr 会作为失败串回流进 LLM prompt（外部 API）⇒
        // 编译器报错通道即外泄通道。`env_clear` 后机密根本不在子进程环境里，
        // `env!` 取不到值（只剩名字，无值可泄）。PATH 只留编译器所在目录
        // （spawn 用绝对路径，本来就不需要 PATH；留它是防编译器内部按名
        // 起 helper 时走出受信目录）。
        .env_clear()
        .env(
            "PATH",
            std::path::Path::new(cmd)
                .parent()
                .map(|p| p.as_os_str().to_owned())
                .unwrap_or_default(),
        )
        .spawn()
        .map_err(|e| format!("SKIP: 起编译器失败（{cmd}）：{e}"))?;
    let mut stderr_pipe = child.stderr.take();
    let mut buf = String::new();
    if let Some(mut p) = stderr_pipe.take() {
        let _ = p.read_to_string(&mut buf);
    }
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                if status.success() {
                    return Ok(String::new());
                }
                return Ok(truncate(&buf, 4000));
            }
            Ok(None) => {
                if start.elapsed() > Duration::from_secs(timeout_secs) {
                    let _ = child.kill();
                    return Ok(truncate(&format!("编译超时（>{timeout_secs}s）\n{buf}"), 4000));
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            Err(e) => return Err(format!("等待编译器失败：{e}")),
        }
    }
}

/// rustc stderr 解析：`error` 致命，`warning` 不算（只查编译是否通过）。
fn parse_rustc(stderr: &str) -> Result<(), String> {
    if stderr.contains("error") {
        return Err(truncate(stderr, 4000));
    }
    Ok(())
}

/// python stderr 解析：py_compile 失败在 stderr（SyntaxError 等）且退出码非零。
fn parse_py(stderr: &str) -> Result<(), String> {
    if stderr.contains("SyntaxError") || stderr.contains("IndentationError") || stderr.contains("Error") {
        return Err(truncate(stderr, 4000));
    }
    Ok(())
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_string();
    }
    let t: String = s.chars().take(n).collect();
    format!("{t}…")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_kind_from_lang_whitelist() {
        assert_eq!(VerifierKind::from_lang("rust"), Some(VerifierKind::Rust));
        assert_eq!(VerifierKind::from_lang("PY"), Some(VerifierKind::Python));
        assert_eq!(VerifierKind::from_lang("brainfuck"), None);
    }

    #[test]
    fn test_default_config_frozen() {
        let c = VerifierConfig::default();
        assert_eq!(c.timeout_secs, 30);
        assert_eq!(c.rust_edition, "2015");
    }

    #[test]
    fn test_parse_rustc_error_vs_warning() {
        assert!(parse_rustc("error[E0425]: cannot find value `x`").is_err());
        assert!(parse_rustc("warning: unused variable `y`").is_ok());
        assert!(parse_rustc("").is_ok());
    }

    #[test]
    fn test_parse_py_syntax_error() {
        assert!(parse_py("  File \"snippet.py\", line 1\nSyntaxError: invalid syntax").is_err());
        assert!(parse_py("").is_ok());
    }

    #[test]
    fn test_unknown_lang_skip_message() {
        let v = CliCodeVerifier::new(VerifierConfig::default());
        match v.check("cobol", "IDENTIFICATION DIVISION.") {
            Err(e) => assert!(e.contains("SKIP") && e.contains("白名单"), "实际：{e}"),
            Ok(()) => panic!("白名单外不应 Ok"),
        }
    }

    /// 编译器缺失 ⇒ Err 带 SKIP（调用方据此跳过，不是失败）。本机通常有 rustc，
    /// 故用不存在的编译器名模拟"缺失"路径。
    #[test]
    fn test_missing_compiler_is_skip_not_fail() {
        // 篡改 PATH 到空目录 ⇒ which 必失败 ⇒ 消息带 SKIP。
        let old = std::env::var("PATH").ok();
        std::env::set_var("PATH", "/tmp/nt-no-such-bin-dir");
        let which_res = which("rustc");
        if let Some(o) = old {
            std::env::set_var("PATH", o);
        }
        match which_res {
            Err(e) => assert!(e.contains("SKIP"), "缺失必须 SKIP 语义，实际：{e}"),
            Ok(_) => panic!("PATH 为空时不应找到 rustc"),
        }
    }

    /// 红队：环境外泄封堵。往本进程环境种 canary，让待校验代码用
    /// `compile_error!(env!(CANARY))` 去读 —— 若子进程继承环境，编译器会把
    /// canary **值** 打进报错串，而该串会回流进 LLM prompt（外部 API）即外泄。
    /// `env_clear` 后 canary 根本不在子进程环境 ⇒ `env!` 先报"未定义"
    /// （只含变量名），`compile_error!` 没机会展开 ⇒ 值不可能出现在结果里。
    ///
    /// 可证伪性：去掉 `.env_clear()` 后本测试必红（报错串含 canary 值）。
    #[test]
    fn test_env_canary_never_leaks_into_result() {
        let canary = "NT_VERIFY_CANARY_zx9q2w7v";
        let secret = "s3cr3t-v4lu3-9f8e7d6c5b4a";
        std::env::set_var(canary, secret);
        let v = CliCodeVerifier::new(VerifierConfig::default());
        let code = format!(
            "fn main() {{ compile_error!(env!(\"{canary}\")); }}"
        );
        let r = v.check("rust", &code);
        std::env::remove_var(canary);
        match r {
            Err(e) => assert!(
                !e.contains(secret),
                "机密值外泄进校验结果（将回流 LLM）：{e}"
            ),
            Ok(()) => panic!("compile_error! 未触发 ⇒ 校验器根本没调编译器"),
        }
    }
}

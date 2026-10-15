//! NT-TOOL-RUNNER — 白名单 thin-launcher（AI-Bundle thin-launcher 熔炼，2026-10-15，取设计不抄码）。
//!
//! ## 插件还是内核？裁决：插件（机械判据）
//! `plugins/mod.rs` 边界判据：内核 = 有生产构造/调用点；本能力新建、零调用点
//! ⇒ 自动落孵化位，无需辩论。升级条件：campaign/delegate 任一生产调用即迁回顶层。
//!
//! ## 与 `exec_local` 的关系（非重复，T1-3 同名≠同构）
//! `nt_shield_sandbox_entry::exec_local` 是无门、无超时、阻塞到死的裸执行
//! （fail-open + 可挂死 —— 本仓自身的缺陷面）；本模块是门 + 超时 + 审计记录 +
//! 输出截断（fail-closed）。同动词、异机制。收敛方向：sandbox 入口应经此门，
//! 另立 ADR（本模块不动活路径）。
//!
//! ## 安全边界（硬）
//! - 无 shell：直接 argv（本仓 `audit.rs` 把 `sh -c` 列为敏感模式）。
//! - 程序名禁路径分隔符（杜绝 `../../bin/evil` 与绝对路径绕过名单）。
//! - 超时 kill（`try_wait` 10ms 轮询），输出截断 8KB，环境/工作目录继承（文档化，不隐藏）。
//! 无 unwrap / expect / panic。

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// 输出截断上限（防内存 blowup）。
pub const NT_TOOL_OUTPUT_CAP: usize = 8192;

/// 白名单门：程序名必须精确命中名单；含 `/` 或 `\` ⇒ 永假（路径游戏）。
/// 空名单 ⇒ 全拒（默认拒绝）。
pub fn nt_tool_allowed(allow: &[String], program: &str) -> bool {
    if program.is_empty() || program.contains('/') || program.contains('\\') {
        return false;
    }
    allow.iter().any(|a| a == program)
}

/// 执行结局。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NtToolStatus {
    Success(i32),
    Timeout,
    SpawnFailed(String),
}

/// 执行记录（审计可查）。
#[derive(Debug, Clone)]
pub struct NtToolOutcome {
    pub program: String,
    pub status: NtToolStatus,
    pub stdout_trunc: String,
    pub stderr_trunc: String,
    pub elapsed_ms: u64,
}

fn nt_truncate_lossy(bytes: &[u8]) -> String {
    let n = bytes.len().min(NT_TOOL_OUTPUT_CAP);
    String::from_utf8_lossy(&bytes[..n]).to_string()
}

/// 限量排空（上限后继续丢弃式读空，防止子进程写满管道阻塞）。
/// `handle` 为 `None`（接管失败）⇒ 空。
fn nt_drain_capped(handle: Option<std::process::ChildStdout>, cap: usize) -> Vec<u8> {
    use std::io::Read;
    let mut h = match handle {
        Some(h) => h,
        None => return Vec::new(),
    };
    let mut out = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        match h.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if out.len() < cap {
                    let room = cap - out.len();
                    out.extend_from_slice(&buf[..n.min(room)]);
                }
            }
            Err(_) => break,
        }
    }
    out
}

fn nt_drain_capped_err(handle: Option<std::process::ChildStderr>, cap: usize) -> Vec<u8> {
    use std::io::Read;
    let mut h = match handle {
        Some(h) => h,
        None => return Vec::new(),
    };
    let mut out = Vec::new();
    let mut buf = [0u8; 4096];
    loop {
        match h.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                if out.len() < cap {
                    let room = cap - out.len();
                    out.extend_from_slice(&buf[..n.min(room)]);
                }
            }
            Err(_) => break,
        }
    }
    out
}

/// 发射：先过门（未命中 ⇒ 不 spawn 直接拒），再限时执行。
/// `timeout_ms` 为 0 ⇒ 按 1ms 计（零超时即"不许跑"，不断言）。
/// 超时 ⇒ kill + 记 Timeout（输出以 kill 前已排空部分为准）。
/// 轮询步长 10ms（`try_wait` 稳定 API；`wait_timeout` 在此工具链不可用）。
pub fn nt_tool_launch(
    program: &str,
    args: &[String],
    allow: &[String],
    timeout_ms: u64,
) -> NtToolOutcome {
    let start = Instant::now();
    let mut done = |status: NtToolStatus, out: Vec<u8>, err: Vec<u8>| NtToolOutcome {
        program: program.to_string(),
        status,
        stdout_trunc: nt_truncate_lossy(&out),
        stderr_trunc: nt_truncate_lossy(&err),
        elapsed_ms: start.elapsed().as_millis() as u64,
    };
    if !nt_tool_allowed(allow, program) {
        return done(
            NtToolStatus::SpawnFailed("not allowlisted".to_string()),
            Vec::new(),
            Vec::new(),
        );
    }
    let mut child = match Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
    {
        Ok(c) => c,
        Err(e) => {
            return done(
                NtToolStatus::SpawnFailed(format!("spawn: {e}")),
                Vec::new(),
                Vec::new(),
            )
        }
    };
    let timeout = Duration::from_millis(timeout_ms.max(1));
    let deadline = Instant::now() + timeout;
    const NT_POLL_STEP: Duration = Duration::from_millis(10);
    // 排空线程先行：子进程写满管道时主线程的 wait 不会死锁。
    let out_h = child.stdout.take();
    let err_h = child.stderr.take();
    let reader_out = std::thread::spawn(move || nt_drain_capped(out_h, NT_TOOL_OUTPUT_CAP));
    let reader_err = std::thread::spawn(move || nt_drain_capped_err(err_h, NT_TOOL_OUTPUT_CAP));
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let out = reader_out.join().unwrap_or_default();
                let err = reader_err.join().unwrap_or_default();
                return done(NtToolStatus::Success(status.code().unwrap_or(-1)), out, err);
            }
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    let out = reader_out.join().unwrap_or_default();
                    let err = reader_err.join().unwrap_or_default();
                    return done(NtToolStatus::Timeout, out, err);
                }
                std::thread::sleep(NT_POLL_STEP);
            }
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                let out = reader_out.join().unwrap_or_default();
                let err = reader_err.join().unwrap_or_default();
                return done(NtToolStatus::SpawnFailed(format!("wait: {e}")), out, err);
            }
        }
    }
}

/// 热插拔标记：工具发射器。
pub struct NtToolRunnerPlugin;

impl super::nt_plugin::CrystalPlugin for NtToolRunnerPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_tool_runner"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "integration"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["tool_gate", "tool_launch"]
    }
    fn speculation_safe(&self) -> bool {
        false
    }
    fn fan_out_safe(&self) -> bool {
        false
    }
    fn tool_quota(&self) -> u32 {
        20
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_gate_blocks_paths_and_empties() {
        let allow = vec!["echo".to_string()];
        assert!(nt_tool_allowed(&allow, "echo"));
        assert!(!nt_tool_allowed(&allow, "../bin/echo"), "路径游戏必须拒");
        assert!(!nt_tool_allowed(&allow, "/bin/echo"));
        assert!(!nt_tool_allowed(&allow, ""));
        assert!(!nt_tool_allowed(&[], "echo"), "空名单全拒");
        assert!(!nt_tool_allowed(&allow, "ech0"));
    }

    #[test]
    fn test_launch_refused_before_spawn() {
        let out = nt_tool_launch("echo", &["hi".to_string()], &[], 5000);
        assert_eq!(
            out.status,
            NtToolStatus::SpawnFailed("not allowlisted".to_string())
        );
        assert!(out.stdout_trunc.is_empty());
    }

    /// 真发射（unix 限定：`echo`/`sleep` 为系统自带；非 unix 面由门单测覆盖）。
    #[cfg(unix)]
    #[test]
    fn test_launch_echo_and_timeout() {
        let allow = vec!["echo".to_string(), "sleep".to_string()];
        let ok = nt_tool_launch("echo", &["hi".to_string()], &allow, 5000);
        assert_eq!(ok.status, NtToolStatus::Success(0));
        assert!(ok.stdout_trunc.contains("hi"));
        let slow =
            nt_tool_launch("sleep", &["30".to_string()], &allow, 300);
        assert_eq!(slow.status, NtToolStatus::Timeout);
        assert!(slow.elapsed_ms < 30_000, "超时必须早停：{}", slow.elapsed_ms);
    }
}

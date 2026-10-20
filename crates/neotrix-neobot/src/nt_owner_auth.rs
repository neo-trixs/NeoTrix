//! `nt_owner_auth` —— 主人认证（Touch ID，回退登录密码）人本面证明。
//!
//! # 吸收来源（外部熔炼，2026-10-19）
//!
//! | 项目 | 地址 | 协议 | 熔炼点 |
//! |------|------|------|--------|
//! | amontlabs/lcu | https://github.com/amontlabs/lcu | MIT | `scripts/native/lcu-owner-auth.swift`：`LAContext.evaluatePolicy(.deviceOwnerAuthentication)` + 退出码协议（0 通过 / 1 取消或失败 / 2 不可用 / 64 用法错误） |
//!
//! # 判据
//!
//! 模型可**唤起**提示，但无法**代为作答** —— 提示只能由在场的人在 Touch ID
//! 传感器/密码框上应答。故本模块证明的是「本机图形会话的主人在场并按了确认」，
//! 而不是「调用方声称自己是主人」；据此接到审批决议路径上，模型再调 CLI 也自批不了。
//!
//! # 边界（fail-closed，⛔ 不静默放行）
//!
//! - 无图形会话（SSH 登录、后台启动）⇒ `Unavailable`（提示无法展示）；
//! - 无认证方式（未设密码、未录 Touch ID）⇒ `Unavailable`；
//! - 无 swiftc / 编译失败 ⇒ `Setup`（提示需 Xcode 命令行工具）；
//! - 认证取消或失败 ⇒ `Denied`；非 macOS 直接 `Unavailable`（LCU 同款边界）。
//!
//! 所有不可用路径都返回 `Err` —— 调用方拿不到 `Ok` 就不落决议。
//!
//! # 实现形态
//!
//! 辅助程序源码 `native/nt_owner_auth.swift` 随 crate 内嵌（`include_str!`），
//! 首次使用时经 `swiftc -O` 编译到 `<cache_dir>/bin/nt_owner_auth`，
//! 之后直接复用（一次编译，后续调用零编译开销）。

use std::path::Path;
// `PathBuf` 只出现在 `#[cfg(target_os = "macos")]` 的 `ensure_helper` 里；
// 无条件导入会让 linux/windows 的 `-D warnings` 因 unused import 变红（2026-10-19 TODO 条）。
#[cfg(target_os = "macos")]
use std::path::PathBuf;

/// Swift 辅助程序源码（macOS 编译为 `nt_owner_auth` 后执行，见 `ensure_helper`）。
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const SWIFT_SRC: &str = include_str!("../native/nt_owner_auth.swift");

/// 主人认证失败分类。
#[derive(Debug)]
pub enum OwnerAuthError {
    /// 取消或认证失败（辅助程序退出码 1）。
    Denied,
    /// 不可用（无图形会话/无认证方式；辅助程序退出码 2 或非 macOS）。
    Unavailable(String),
    /// 环境未就绪（swiftc 缺失、编译失败、退出码不可识别等）。
    Setup(String),
}

impl std::fmt::Display for OwnerAuthError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Denied => write!(f, "已取消或认证失败"),
            Self::Unavailable(reason) => write!(f, "不可用：{reason}"),
            Self::Setup(reason) => write!(f, "环境未就绪：{reason}"),
        }
    }
}

impl std::error::Error for OwnerAuthError {}

/// 按辅助程序退出码归类：0 → `Ok`；1 → `Denied`；2 → `Unavailable`（stderr 原文）；
/// 其它与 `None` → `Setup`（带码；`None` = 未正常退出，疑似被信号终止）。
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub(crate) fn classify_exit(code: Option<i32>, stderr: &str) -> Result<(), OwnerAuthError> {
    let detail = stderr.trim();
    match code {
        Some(0) => Ok(()),
        Some(1) => Err(OwnerAuthError::Denied),
        Some(2) => Err(OwnerAuthError::Unavailable(detail.to_owned())),
        Some(code) => Err(OwnerAuthError::Setup(format!(
            "nt_owner_auth 异常退出码 {code}（stderr: {detail}）"
        ))),
        None => Err(OwnerAuthError::Setup(format!(
            "nt_owner_auth 未正常退出（无退出码，疑似被信号终止；stderr: {detail}）"
        ))),
    }
}

/// 要求主人认证（Touch ID / 登录密码）。
///
/// `Ok` 仅当在场的人完成了应答；`Denied` = 取消/失败；`Unavailable`/`Setup` = 环境
/// 不具备认证条件（调用方应原样 fail-closed，不得降级放行）。
#[cfg(target_os = "macos")]
pub fn require_owner_auth(reason: &str, cache_dir: &Path) -> Result<(), OwnerAuthError> {
    let helper = ensure_helper(cache_dir)?;
    let output = std::process::Command::new(&helper)
        .arg("--reason")
        .arg(reason)
        .output()
        .map_err(|e| OwnerAuthError::Setup(format!("无法执行 {}：{e}", helper.display())))?;
    classify_exit(
        output.status.code(),
        &String::from_utf8_lossy(&output.stderr),
    )
}

/// 取（必要时编译）辅助程序路径 `<cache_dir>/bin/nt_owner_auth`。
///
/// 已编译过直接复用；否则把内嵌源码写到 `<cache_dir>/bin/nt_owner_auth.swift`
/// 并 `swiftc -O` 编译一次（失败 → `Setup` 带 stderr；swiftc 不存在 → `Setup`
/// 提示需 Xcode CLT）。
#[cfg(target_os = "macos")]
fn ensure_helper(cache_dir: &Path) -> Result<PathBuf, OwnerAuthError> {
    let bin = cache_dir.join("bin").join("nt_owner_auth");
    if bin.is_file() {
        return Ok(bin);
    }
    let bin_dir = cache_dir.join("bin");
    let src = bin_dir.join("nt_owner_auth.swift");
    std::fs::create_dir_all(&bin_dir)
        .map_err(|e| OwnerAuthError::Setup(format!("无法创建 {}：{e}", bin_dir.display())))?;
    std::fs::write(&src, SWIFT_SRC)
        .map_err(|e| OwnerAuthError::Setup(format!("无法写 {}：{e}", src.display())))?;
    let out = std::process::Command::new("swiftc")
        .arg("-O")
        .arg("-o")
        .arg(&bin)
        .arg(&src)
        .output()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                OwnerAuthError::Setup(
                    "找不到 swiftc —— 需安装 Xcode 命令行工具（xcode-select --install）".to_owned(),
                )
            } else {
                OwnerAuthError::Setup(format!("无法启动 swiftc：{e}"))
            }
        })?;
    if !out.status.success() {
        return Err(OwnerAuthError::Setup(format!(
            "swiftc 编译失败（退出码 {:?}）：{}",
            out.status.code(),
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(bin)
}

/// 非 macOS：主人认证不可用（LCU 同款边界）—— fail-closed，⛔ 不静默放行。
#[cfg(not(target_os = "macos"))]
pub fn require_owner_auth(_reason: &str, _cache_dir: &Path) -> Result<(), OwnerAuthError> {
    Err(OwnerAuthError::Unavailable(
        "主人认证当前仅 macOS 可用（LCU 同款边界）".to_owned(),
    ))
}

#[cfg(test)]
mod tests {
    use super::{classify_exit, OwnerAuthError};

    #[test]
    fn classify_exit_maps_protocol_codes() {
        // 0 = 认证通过。
        assert!(classify_exit(Some(0), "").is_ok());
        // 1 = 取消/失败。
        assert!(matches!(
            classify_exit(Some(1), "user cancelled"),
            Err(OwnerAuthError::Denied)
        ));
        // 2 = 不可用；stderr trim 后的原文随错误携带。
        match classify_exit(Some(2), "  no graphical login session \n") {
            Err(OwnerAuthError::Unavailable(reason)) => {
                assert_eq!(reason, "no graphical login session");
            }
            other => panic!("期望 Unavailable，实得 {other:?}"),
        }
        // 其它码 = Setup，消息带码。
        match classify_exit(Some(99), "boom") {
            Err(OwnerAuthError::Setup(reason)) => {
                assert!(reason.contains("99"), "Setup 消息应带退出码：{reason}");
            }
            other => panic!("期望 Setup，实得 {other:?}"),
        }
        // None = 未正常退出（疑似信号终止），同样判 Setup。
        match classify_exit(None, "killed") {
            Err(OwnerAuthError::Setup(reason)) => {
                assert!(
                    reason.contains("无退出码"),
                    "Setup 消息应说明无退出码：{reason}"
                );
            }
            other => panic!("期望 Setup，实得 {other:?}"),
        }
    }

    /// 真编译：`ensure_helper` 产出可执行辅助程序。
    /// ⛔ 只测编译产物，不跑需要人应答的认证流程。
    #[cfg(target_os = "macos")]
    #[test]
    fn ensure_helper_compiles_executable() {
        use std::os::unix::fs::PermissionsExt;
        let dir = crate::nt_testutil::temp_dir("owner-auth");
        std::fs::create_dir_all(&dir).expect("建临时目录");
        let bin = super::ensure_helper(&dir).expect("ensure_helper 应编译出辅助程序");
        assert!(bin.is_file(), "辅助程序不存在：{}", bin.display());
        let mode = std::fs::metadata(&bin)
            .expect("stat 辅助程序")
            .permissions()
            .mode();
        assert_ne!(mode & 0o111, 0, "辅助程序应带可执行位：{mode:o}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

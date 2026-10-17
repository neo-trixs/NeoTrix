//! Platform Trait — 沙箱平台抽象（litebox 熔炼）。
//!
//! North 接口（nix/rustix 风格：fork/exec/signal/wait）+ South Platform 接口。
//! 大幅削减 host 表面（攻击面）。支持 kernel/user-mode；各平台实现为桩，
//! 生产实现（Linux：clone3 + seccomp；macOS：seatbelt；Windows：Job Objects）
//! 在本 trait 后替换，不改消费方。

use serde::{Deserialize, Serialize};

/// 平台能力（North 接口：fork/exec/signal/wait）
pub trait Platform {
    /// fork 新进程
    fn fork(&self, config: &SandboxConfig) -> Result<Pid, PlatformError>;
    /// exec 程序
    fn exec(&self, pid: Pid, path: &str, args: &[&str]) -> Result<(), PlatformError>;
    /// 发送信号
    fn signal(&self, pid: Pid, sig: Signal) -> Result<(), PlatformError>;
    /// 等待进程
    fn wait(&self, pid: Pid) -> Result<ExitStatus, PlatformError>;
}

/// 进程 ID
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pid(pub u32);

/// 信号
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Signal {
    Sigterm,
    Sigkill,
    Sigint,
}

/// 退出状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExitStatus {
    pub code: i32,
    pub signaled: bool,
}

/// 沙箱配置
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SandboxConfig {
    pub network: bool,        // 是否允许网络
    pub filesystem: FsAccess, // 文件系统访问级别
    pub process_limit: u32,   // 进程数限制
    pub memory_limit_mb: u32, // 内存限制
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FsAccess {
    ReadOnly,
    Workspace, // 只能写 workspace
    None,
}

/// 平台错误
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlatformError {
    NotSupported,
    PermissionDenied,
    ProcessNotFound,
    ResourceExhausted,
}

/// 当前平台（编译期选择）
pub fn current_platform() -> &'static dyn Platform {
    #[cfg(target_os = "linux")]
    {
        &LinuxPlatform
    }
    #[cfg(target_os = "macos")]
    {
        &MacosPlatform
    }
    #[cfg(target_os = "windows")]
    {
        &WindowsPlatform
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos", target_os = "windows")))]
    {
        &UnsupportedPlatform
    }
}

// ── 平台实现（桩） ─────────────────────────────────────────

pub struct LinuxPlatform;
impl Platform for LinuxPlatform {
    fn fork(&self, _config: &SandboxConfig) -> Result<Pid, PlatformError> {
        // 生产：clone3 + seccomp
        Err(PlatformError::NotSupported)
    }
    fn exec(&self, _pid: Pid, _path: &str, _args: &[&str]) -> Result<(), PlatformError> {
        Err(PlatformError::NotSupported)
    }
    fn signal(&self, _pid: Pid, _sig: Signal) -> Result<(), PlatformError> {
        Err(PlatformError::NotSupported)
    }
    fn wait(&self, _pid: Pid) -> Result<ExitStatus, PlatformError> {
        Err(PlatformError::NotSupported)
    }
}

pub struct MacosPlatform;
impl Platform for MacosPlatform {
    fn fork(&self, _config: &SandboxConfig) -> Result<Pid, PlatformError> {
        Err(PlatformError::NotSupported)
    }
    fn exec(&self, _pid: Pid, _path: &str, _args: &[&str]) -> Result<(), PlatformError> {
        Err(PlatformError::NotSupported)
    }
    fn signal(&self, _pid: Pid, _sig: Signal) -> Result<(), PlatformError> {
        Err(PlatformError::NotSupported)
    }
    fn wait(&self, _pid: Pid) -> Result<ExitStatus, PlatformError> {
        Err(PlatformError::NotSupported)
    }
}

pub struct WindowsPlatform;
impl Platform for WindowsPlatform {
    fn fork(&self, _config: &SandboxConfig) -> Result<Pid, PlatformError> {
        Err(PlatformError::NotSupported)
    }
    fn exec(&self, _pid: Pid, _path: &str, _args: &[&str]) -> Result<(), PlatformError> {
        Err(PlatformError::NotSupported)
    }
    fn signal(&self, _pid: Pid, _sig: Signal) -> Result<(), PlatformError> {
        Err(PlatformError::NotSupported)
    }
    fn wait(&self, _pid: Pid) -> Result<ExitStatus, PlatformError> {
        Err(PlatformError::NotSupported)
    }
}

pub struct UnsupportedPlatform;
impl Platform for UnsupportedPlatform {
    fn fork(&self, _config: &SandboxConfig) -> Result<Pid, PlatformError> {
        Err(PlatformError::NotSupported)
    }
    fn exec(&self, _pid: Pid, _path: &str, _args: &[&str]) -> Result<(), PlatformError> {
        Err(PlatformError::NotSupported)
    }
    fn signal(&self, _pid: Pid, _sig: Signal) -> Result<(), PlatformError> {
        Err(PlatformError::NotSupported)
    }
    fn wait(&self, _pid: Pid) -> Result<ExitStatus, PlatformError> {
        Err(PlatformError::NotSupported)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sandbox_config_default_fs_access() {
        let config = SandboxConfig {
            network: false,
            filesystem: FsAccess::Workspace,
            process_limit: 10,
            memory_limit_mb: 512,
        };
        assert!(!config.network);
        assert_eq!(config.filesystem, FsAccess::Workspace);
    }

    #[test]
    fn unsupported_platform_returns_not_supported() {
        let p = UnsupportedPlatform;
        assert!(matches!(
            p.fork(&SandboxConfig {
                network: false,
                filesystem: FsAccess::None,
                process_limit: 1,
                memory_limit_mb: 64,
            }),
            Err(PlatformError::NotSupported)
        ));
    }

    #[test]
    fn platform_error_display() {
        let e = PlatformError::ResourceExhausted;
        assert_eq!(format!("{:?}", e), "ResourceExhausted");
    }

    #[test]
    fn current_platform_stubs_report_not_supported() {
        let p = current_platform();
        let config = SandboxConfig {
            network: false,
            filesystem: FsAccess::None,
            process_limit: 1,
            memory_limit_mb: 64,
        };
        assert!(matches!(p.fork(&config), Err(PlatformError::NotSupported)));
    }
}

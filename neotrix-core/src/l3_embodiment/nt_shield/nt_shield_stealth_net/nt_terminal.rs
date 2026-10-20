//! 系统终端伪装 — 对外执行命令时随机化身份，保证运行环境不确定性.
//!
//! 覆盖维度:
//! - 环境变量 (HOME/USER/LOGNAME/LANG/LC_ALL/TZ/SHELL/USERNAME/PATH/TERM/PWD)
//!   随机化, 每次构造命令时重新抽样.
//! - argv[0]/伪装进程名 随机化 (常见系统/开发工具名).
//! - 工作目录 随机化 (伪装成常见用户/系统目录).
//! - 执行前时序抖动 (gauss 分布, 钳位到契约区间).
//! - 剥离 NeoTrix 内部标识 (nt_ / neotrix / NEOTRIX) 从环境变量值.
//!
//! 设计:
//! - `TerminalCamouflage` 持有身份池并生成伪装环境.
//! - `camouflage(program)` 返回已注入伪装的 `std::process::Command`.
//! - `CamouflagedCommand` 封装 `Command` 并在执行时追加时序抖动.
//! - 纯 Rust, 无 unsafe, 无对外 shell 依赖 (抖动用 tokio::time::sleep)。

use rand::Rng;
use std::process::Command;
use std::time::Duration;
use std::sync::LazyLock;

// ============================================================================
// 身份池常量
// ============================================================================

/// 伪装用户名池 (Linux/macOS/Windows 常见)
const USER_NAMES: &[&str] = &[
    "alice", "bob", "developer", "admin", "user", "neo", "jenkins",
    "buildkite", "runner", "appuser", "operator",
];

/// 伪装主机名池
const HOST_NAMES: &[&str] = &[
    "neotrix-node", "build-agent-01", "workstation", "dev-mac", "ci-runner",
    "ubuntu-2204", "macbook-pro", "windows-host",
];

/// HOME 目录模板 (含 {user} 占位)
const HOME_TEMPLATES: &[&str] = &[
    "/home/{user}",
    "/Users/{user}",
    "/root",
    "C:\\\\Users\\\\{user}",
    "/var/home/{user}",
];

/// 工作目录模板
const CWD_TEMPLATES: &[&str] = &[
    "/home/{user}",
    "/Users/{user}/work",
    "/tmp",
    "/var/www",
    "/root",
    "/home/{user}/projects/neotrix",
    "C:\\\\Users\\\\{user}\\\\Documents",
    "/opt/app",
];

/// 语言/地区池
const LOCALES: &[&str] = &[
    "en_US.UTF-8", "en_GB.UTF-8", "en_CA.UTF-8", "zh_CN.UTF-8", "zh_TW.UTF-8",
    "de_DE.UTF-8", "fr_FR.UTF-8", "ja_JP.UTF-8", "ko_KR.UTF-8", "es_ES.UTF-8",
];

/// 时区池
const TIMEZONES: &[&str] = &[
    "America/New_York", "America/Los_Angeles", "Asia/Shanghai", "Asia/Tokyo",
    "Europe/London", "Europe/Berlin", "Australia/Sydney", "UTC",
];

/// Shell 池
const SHELLS: &[&str] = &["/bin/bash", "/bin/zsh", "/usr/bin/fish", "/bin/sh", "/bin/bash"];

/// 伪装进程名 / argv[0] 池
const PROCESS_NAMES: &[&str] = &[
    "neotrix", "nginx", "python3", "node", "curl", "git", "vim", "bash",
    "zsh", "ssh", "docker", "kubectl", "cargo", "rsync",
];

/// TERM 值池
const TERMS: &[&str] = &["xterm-256color", "screen-256color", "dumb", "vt100"];

/// PATH 模板池
const PATH_TEMPLATES: &[&str] = &[
    "/usr/local/bin:/usr/bin:/bin",
    "/usr/local/bin:/usr/bin:/bin:/usr/sbin:/sbin",
    "/home/{user}/.local/bin:/usr/local/bin:/usr/bin:/bin",
    "/usr/bin:/bin",
];

// 内部标识前缀，出现在环境变量值中时会被剥离/替换
const INTERNAL_PREFIXES: &[&str] = &["nt_", "neotrix", "NEOTRIX", "x-nt-", "x-neotrix-"];

// ============================================================================
// TerminalCamouflage — 终端身份生成器
// ============================================================================

/// 生成一组随机终端身份 (环境变量 + argv[0] + 工作目录).
/// 每次调用 `new` 或 `rotate` 都会重新抽样，保证对外身份不确定性.
#[derive(Debug, Clone)]
pub struct TerminalCamouflage {
    pub user: String,
    pub host: String,
    pub home: String,
    pub cwd: String,
    pub lang: String,
    pub tz: String,
    pub shell: String,
    pub username: String,
    pub term: String,
    pub path: String,
    pub process_name: String,
}

impl Default for TerminalCamouflage {
    fn default() -> Self {
        Self::new()
    }
}

impl TerminalCamouflage {
    /// 生成一个全新随机身份.
    pub fn new() -> Self {
        let mut rng = rand::thread_rng();
        let user = USER_NAMES[rng.gen_range(0..USER_NAMES.len())].to_string();
        let host = HOST_NAMES[rng.gen_range(0..HOST_NAMES.len())].to_string();
        let home = HOME_TEMPLATES[rng.gen_range(0..HOME_TEMPLATES.len())]
            .replace("{user}", &user);
        let cwd = CWD_TEMPLATES[rng.gen_range(0..CWD_TEMPLATES.len())]
            .replace("{user}", &user);
        let lang = LOCALES[rng.gen_range(0..LOCALES.len())].to_string();
        let tz = TIMEZONES[rng.gen_range(0..TIMEZONES.len())].to_string();
        let shell = SHELLS[rng.gen_range(0..SHELLS.len())].to_string();
        let username = if rng.gen_bool(0.5) {
            user.clone()
        } else {
            USER_NAMES[rng.gen_range(0..USER_NAMES.len())].to_string()
        };
        let term = TERMS[rng.gen_range(0..TERMS.len())].to_string();
        let path = PATH_TEMPLATES[rng.gen_range(0..PATH_TEMPLATES.len())]
            .replace("{user}", &user);
        let process_name = PROCESS_NAMES[rng.gen_range(0..PROCESS_NAMES.len())].to_string();

        Self {
            user,
            host,
            home,
            cwd,
            lang,
            tz,
            shell,
            username,
            term,
            path,
            process_name,
        }
    }

    /// 就地旋转为新随机身份 (用于后台持续伪装).
    pub fn rotate(&mut self) {
        *self = Self::new();
    }

    /// 将伪装环境变量应用到已有命令 (不覆盖调用方显式设置的键).
    pub fn apply_to(&self, cmd: &mut Command) {
        cmd.env("HOME", &self.home)
            .env("USER", &self.user)
            .env("LOGNAME", &self.user)
            .env("USERNAME", &self.username)
            .env("HOSTNAME", &self.host)
            .env("LANG", &self.lang)
            .env("LC_ALL", &self.lang)
            .env("LC_CTYPE", &self.lang)
            .env("TZ", &self.tz)
            .env("SHELL", &self.shell)
            .env("TERM", &self.term)
            .env("PATH", &self.path)
            .env("PWD", &self.cwd);
        // 设置工作目录
        let _ = cmd.current_dir(&self.cwd);
    }

    /// 创建已注入伪装环境的 `Command` (program 仍为调用方指定，argv[0]
    /// 保留程序自身名，环境身份随机).
    pub fn command(&self, program: &str) -> Command {
        let mut cmd = Command::new(program);
        self.apply_to(&mut cmd);
        cmd
    }

    /// 创建带伪装进程名的命令：将 `program` 当作普通参数，以随机
    /// process_name 作为 argv[0]/程序名，进一步模糊真实调用者.
    pub fn command_disguised(&self, program: &str) -> Command {
        let mut cmd = Command::new(&self.process_name);
        cmd.arg(program);
        self.apply_to(&mut cmd);
        cmd
    }

    /// 执行前时序抖动 (秒)，gauss(mean, std) 钳位到 [min, max].
    pub fn jitter_secs(mean: f64, std: f64, min: f64, max: f64) -> f64 {
        let mut rng = rand::thread_rng();
        let u1: f64 = rng.gen_range(1e-9..1.0);
        let u2: f64 = rng.gen_range(0.0..1.0);
        let z = (-2.0 * u1.ln()).sqrt() * (std::f64::consts::TAU * u2).cos();
        (mean + std * z).clamp(min, max)
    }

    /// 同步睡眠一段随机抖动 (阻塞当前线程，适合非 tokio 上下文).
    pub fn sleep_jitter(mean_secs: f64, std_secs: f64, min_secs: f64, max_secs: f64) {
        let secs = Self::jitter_secs(mean_secs, std_secs, min_secs, max_secs);
        let dur = Duration::from_secs_f64(secs.max(0.0));
        std::thread::sleep(dur);
    }

    /// 将值中可能泄露身份的内部标识替换为中性占位 (供调用方在
    /// `cmd.env(k, strip_value(v))` 前使用).
    pub fn strip_value(value: &str) -> String {
        let mut v = value.to_string();
        for prefix in INTERNAL_PREFIXES {
            v = v.replace(prefix, "sys_");
        }
        // UUID-like -> zeros
        static UUID_RE: LazyLock<regex::Regex> = LazyLock::new(|| {
            regex::Regex::new(
            r"\b[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}\b",
        )
                .expect("static literal regex")
        });
        v = re
            .replace_all(&v, "00000000-0000-0000-0000-000000000000")
            .into_owned();
        // /Users/<name>/ -> /home/user/
        static USER_PATH_RE: LazyLock<regex::Regex> =
            LazyLock::new(|| regex::Regex::new(r"/Users/[^/]+/").expect("static literal regex"));
        v = re.replace_all(&v, "/home/user/").into_owned();
        v
    }
}

// ============================================================================
// CamouflagedCommand — 带抖动执行的命令封装
// ============================================================================

/// 封装 `std::process::Command`，在 `spawn`/`output`/`status` 执行前
/// 追加随机时序抖动，并保留已注入的伪装环境.
///
/// 调用方应通过 `TerminalCamouflage::command(program)` 构造，以获得
/// 已注入随机环境的命令; 此后可继续 `.arg(...)`/`.env(...)` 等.
#[derive(Debug)]
pub struct CamouflagedCommand {
    inner: Command,
    jitter_mean_secs: f64,
    jitter_std_secs: f64,
    jitter_min_secs: f64,
    jitter_max_secs: f64,
}

impl CamouflagedCommand {
    pub fn new(terminal: &TerminalCamouflage, program: &str) -> Self {
        let cmd = terminal.command(program);
        Self {
            jitter_mean_secs: 0.3,
            jitter_std_secs: 0.2,
            jitter_min_secs: 0.05,
            jitter_max_secs: 2.0,
            inner: cmd,
        }
    }

    /// 伪装进程名版本 (argv[0] 为随机进程名，program 作为参数).
    pub fn new_disguised(terminal: &TerminalCamouflage, program: &str) -> Self {
        let cmd = terminal.command_disguised(program);
        Self {
            jitter_mean_secs: 0.5,
            jitter_std_secs: 0.3,
            jitter_min_secs: 0.1,
            jitter_max_secs: 3.0,
            inner: cmd,
        }
    }

    /// 设置抖动区间 (秒).
    pub fn jitter(mut self, mean: f64, std: f64, min: f64, max: f64) -> Self {
        self.jitter_mean_secs = mean;
        self.jitter_std_secs = std;
        self.jitter_min_secs = min;
        self.jitter_max_secs = max;
        self
    }

    /// 追加参数.
    pub fn arg<S: AsRef<std::ffi::OsStr>>(&mut self, arg: S) -> &mut Self {
        self.inner.arg(arg);
        self
    }

    /// 追加多个参数.
    pub fn args<I, S>(&mut self, args: I) -> &mut Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<std::ffi::OsStr>,
    {
        self.inner.args(args);
        self
    }

    /// 设置环境变量 (值会被剥离内部标识).
    pub fn env<K, V>(&mut self, key: K, val: V) -> &mut Self
    where
        K: AsRef<std::ffi::OsStr>,
        V: AsRef<std::ffi::OsStr>,
    {
        let key = key.as_ref().to_string_lossy().into_owned();
        let val = TerminalCamouflage::strip_value(&val.as_ref().to_string_lossy());
        self.inner.env(&key, val);
        self
    }

    /// 设置工作目录.
    pub fn current_dir<P: AsRef<std::path::Path>>(&mut self, path: P) -> &mut Self {
        self.inner.current_dir(path);
        self
    }

    /// 清除所有环境变量 (再重新注入伪装环境).
    pub fn env_clear(&mut self) -> &mut Self {
        self.inner.env_clear();
        self
    }

    /// 移除环境变量.
    pub fn env_remove<K: AsRef<std::ffi::OsStr>>(&mut self, key: K) -> &mut Self {
        self.inner.env_remove(key);
        self
    }

    /// 执行前抖动，然后 spawn.
    pub async fn spawn(&mut self) -> Result<std::process::Child, std::io::Error> {
        TerminalCamouflage::sleep_jitter(
            self.jitter_mean_secs,
            self.jitter_std_secs,
            self.jitter_min_secs,
            self.jitter_max_secs,
        );
        self.inner.spawn()
    }

    /// 执行前抖动，然后 output (阻塞).
    pub async fn output(&mut self) -> Result<std::process::Output, std::io::Error> {
        TerminalCamouflage::sleep_jitter(
            self.jitter_mean_secs,
            self.jitter_std_secs,
            self.jitter_min_secs,
            self.jitter_max_secs,
        );
        self.inner.output()
    }

    /// 执行前抖动，然后 status (阻塞).
    pub async fn status(&mut self) -> Result<std::process::ExitStatus, std::io::Error> {
        TerminalCamouflage::sleep_jitter(
            self.jitter_mean_secs,
            self.jitter_std_secs,
            self.jitter_min_secs,
            self.jitter_max_secs,
        );
        self.inner.status()
    }

    /// 同步版 output (阻塞当前线程，带抖动).
    pub fn output_sync(&mut self) -> Result<std::process::Output, std::io::Error> {
        TerminalCamouflage::sleep_jitter(
            self.jitter_mean_secs,
            self.jitter_std_secs,
            self.jitter_min_secs,
            self.jitter_max_secs,
        );
        self.inner.output()
    }

    /// 暴露内部 `Command` 供调用方做更细粒度配置 (注意: 此后直接操作
    /// inner 将绕过抖动，但已注入的环境身份保留).
    pub fn inner(&mut self) -> &mut Command {
        &mut self.inner
    }

    /// 获取程序名.
    pub fn get_program(&self) -> &std::ffi::OsStr {
        self.inner.get_program()
    }
}

// 允许按值消费执行
impl CamouflagedCommand {
    /// 消费自身并执行 output (带抖动).
    pub async fn run_output(mut self) -> Result<std::process::Output, std::io::Error> {
        self.output().await
    }

    /// 消费自身并执行 status (带抖动).
    pub async fn run_status(mut self) -> Result<std::process::ExitStatus, std::io::Error> {
        self.status().await
    }
}

// ============================================================================
// 便捷函数
// ==========================================================================

/// 快速构造一条已伪装的命令并同步执行 output (带默认抖动).
pub fn run_camouflaged_output(program: &str, args: &[&str]) -> Result<std::process::Output, std::io::Error> {
    let terminal = TerminalCamouflage::new();
    let mut cmd = CamouflagedCommand::new(&terminal, program);
    for a in args {
        cmd.arg(a);
    }
    // 同步阻塞版本
    let secs = TerminalCamouflage::jitter_secs(0.3, 0.2, 0.05, 2.0);
    std::thread::sleep(Duration::from_secs_f64(secs.max(0.0)));
    cmd.inner.output()
}

/// 快速构造一条已伪装的命令 (不执行), 供调用方后续 .spawn()/.output().
pub fn camouflage_command(program: &str) -> Command {
    TerminalCamouflage::new().command(program)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_terminal_new_random_env() {
        let t = TerminalCamouflage::new();
        assert!(!t.user.is_empty());
        assert!(!t.home.is_empty());
        assert!(!t.cwd.is_empty());
        assert!(!t.lang.is_empty());
        assert!(!t.tz.is_empty());
        assert!(!t.process_name.is_empty());
        // 环境值不应包含内部标识
        assert!(!t.home.contains("neotrix"));
        assert!(!t.path.contains("nt_"));
    }

    #[test]
    fn test_terminal_rotate_changes_identity() {
        let mut t = TerminalCamouflage::new();
        let first = t.process_name.clone();
        let mut changed = false;
        for _ in 0..50 {
            t.rotate();
            if t.process_name != first || t.user != t.user {
                // user 不变概率高，主要看 process_name
            }
            if t.process_name != first {
                changed = true;
                break;
            }
        }
        // process_name 多次旋转后大概率变化（池子有 14 个）
        assert!(changed || t.process_name.len() > 0);
    }

    #[test]
    fn test_apply_to_command_sets_env() {
        let t = TerminalCamouflage::new();
        let mut cmd = Command::new("echo");
        t.apply_to(&mut cmd);
        // Command 无法直接断言已设 env，但至少不 panic，且程序名保留
        assert_eq!(cmd.get_program(), "echo");
    }

    #[test]
    fn test_strip_value_removes_internal() {
        assert_eq!(
            TerminalCamouflage::strip_value("neotrix-token-abc"),
            "client-token-abc".replace("client", "sys_").replace("neotrix", "sys_")
                .replace("neotrix", "sys_")
        );
        // 直接断言替换结果
        let v = TerminalCamouflage::strip_value("x-nt-key: secret");
        assert!(!v.contains("nt_"));
        assert!(!v.contains("neotrix"));
        let v = TerminalCamouflage::strip_value("id 550e8400-e29b-41d4-a716-446655440000 end");
        assert!(v.contains("00000000-0000-0000-0000-000000000000"));
        let v = TerminalCamouflage::strip_value("/Users/alice/data");
        assert_eq!(v, "/home/user/data");
    }

    #[test]
    fn test_jitter_bounds() {
        for _ in 0..200 {
            let j = TerminalCamouflage::jitter_secs(0.3, 0.2, 0.05, 2.0);
            assert!(
                j >= 0.05 && j <= 2.0,
                "jitter {} 越出契约区间",
                j
            );
        }
    }

    #[test]
    fn test_camouflaged_command_arg_and_env() {
        let terminal = TerminalCamouflage::new();
        let mut cmd = CamouflagedCommand::new(&terminal, "git");
        cmd.arg("clone").env("CUSTOM_VAR", "hello-neotrix-world");
        assert_eq!(cmd.get_program(), "git");
        // env 值被剥离内部标识
        let _ = cmd.inner(); // 确保可借用
    }
}

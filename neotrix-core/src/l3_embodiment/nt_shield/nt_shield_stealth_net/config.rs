//! 配置中心 — 从 ~/.neotrix/config.toml 加载 NT-SHIELD StealthNet 所有可调参数
//!
//! 替代散落各处的硬编码常量。
//! 文件不存在时自动创建默认配置。
//!
//! 注意: 本配置为 NT-SHIELD 专属 (`StealthNetConfig`), 与主配置
//! `crate::config::NeoTrixConfig` (LLM/provider) 是不同事实源, 类型名已区分。

use std::fs;
use std::path::PathBuf;
use std::sync::{LazyLock, RwLock, Arc};

// DI: use _resolve_config() for DI-aware access, or register via nt_core_di::register_global
pub static INSTANCE: LazyLock<RwLock<Arc<StealthNetConfig>>> = LazyLock::new(|| {
    RwLock::new(Arc::new(init_config()))
});

/// DI-aware 配置访问 — 优先从容器解析，回退到静态 INSTANCE
pub fn _resolve_config() -> Arc<StealthNetConfig> {
    use crate::l0_substrate::nt_core_di;
    if let Some(v) = nt_core_di::resolve_global::<Arc<StealthNetConfig>>() {
        return v;
    }
    INSTANCE.read().unwrap_or_else(|e| e.into_inner()).clone()
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct StealthNetConfig {
    pub proxy: ProxyConfig,
    pub rotation: _RotationConfig,
    pub tor: _TorConfigSection,
    pub pool: PoolConfig,
    pub bandit: _BanditConfig,
    pub stealth_browser: BrowserConfig,
    #[serde(default)]
    pub firewall: _FirewallConfigSection,
    #[serde(default)]
    pub rule_api: _RuleApiConfigSection,
    #[serde(default)]
    pub ip_rotation: _IpRotationConfigSection,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct _FirewallConfigSection {
    pub enabled: bool,
    pub divert_to_port: u16,
    pub sync_interval_secs: u64,
    pub auto_apply_rules: bool,
}

impl Default for _FirewallConfigSection {
    fn default() -> Self {
        Self {
            enabled: true,
            divert_to_port: 11081,
            sync_interval_secs: 15,
            auto_apply_rules: true,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct _RuleApiConfigSection {
    pub enabled: bool,
    pub auto_start: bool,
    pub max_external_rules: u32,
}

impl Default for _RuleApiConfigSection {
    fn default() -> Self {
        Self { enabled: true, auto_start: true, max_external_rules: 100 }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct _IpRotationConfigSection {
    pub enabled: bool,
    pub auto_add_alias_ips: bool,
    pub rotate_gateway: bool,
    pub alias_prefix: String,
    pub interval_secs: u64,
}

impl Default for _IpRotationConfigSection {
    fn default() -> Self {
        Self {
            enabled: false,
            auto_add_alias_ips: false,
            rotate_gateway: false,
            alias_prefix: "10.0.0".into(),
            interval_secs: 30,
        }
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ProxyConfig {
    pub local_port: u16,
    pub socks_port: u16,
    pub direct_timeout_secs: u64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct _RotationConfig {
    pub gaussian_mean_secs: f64,
    pub gaussian_std_dev_secs: f64,
    pub max_interval_secs: f64,
    pub min_interval_secs: f64,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct _TorConfigSection {
    pub auto_start: bool,
    pub circuit_rotate_interval: u64,
    pub socks_addr: String,
    pub control_addr: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct PoolConfig {
    pub min_nodes: u32,
    pub health_check_interval_secs: u64,
    /// 节点选择策略: auto / fastest / least_latency / least_failure / weighted_random / round_robin / adaptive / geo:JP
    #[serde(default = "default_selection_strategy")]
    pub selection_strategy: String,
}

fn default_selection_strategy() -> String { "auto".into() }

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct _BanditConfig {
    pub persistence_path: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct BrowserConfig {
    pub headless: bool,
    pub window_width: u32,
    pub window_height: u32,
}

impl Default for StealthNetConfig {
    fn default() -> Self {
        Self {
            proxy: ProxyConfig {
                local_port: 11080,
                socks_port: 9050,
                direct_timeout_secs: 3,
            },
            rotation: _RotationConfig {
                gaussian_mean_secs: 7.5,
                gaussian_std_dev_secs: 2.5,
                max_interval_secs: 9.0,
                min_interval_secs: 0.5,
            },
            tor: _TorConfigSection {
                auto_start: true,
                circuit_rotate_interval: 300,
                socks_addr: "127.0.0.1:9050".into(),
                control_addr: "127.0.0.1:9051".into(),
            },
            pool: PoolConfig {
                min_nodes: 5,
                health_check_interval_secs: 60,
                selection_strategy: "auto".into(),
            },
            bandit: _BanditConfig {
                persistence_path: "~/.neotrix/bandit.json".into(),
            },
            stealth_browser: BrowserConfig {
                headless: true,
                window_width: 1920,
                window_height: 1080,
            },
            firewall: _FirewallConfigSection::default(),
            rule_api: _RuleApiConfigSection::default(),
            ip_rotation: _IpRotationConfigSection::default(),
        }
    }
}

fn config_path() -> PathBuf {
    let home = dirs::home_dir().unwrap_or_else(|| PathBuf::from("."));
    home.join(".neotrix").join("config.toml")
}

fn default_config_content() -> String {
    r#"# NeoTrix StealthNet Configuration
[proxy]
local_port = 11080
socks_port = 9050
direct_timeout_secs = 3

[rotation]
gaussian_mean_secs = 7.5
gaussian_std_dev_secs = 2.5
max_interval_secs = 9.0
min_interval_secs = 0.5

[tor]
auto_start = true
circuit_rotate_interval = 300
socks_addr = "127.0.0.1:9050"
control_addr = "127.0.0.1:9051"

[pool]
min_nodes = 5
health_check_interval_secs = 60
selection_strategy = "auto"

[bandit]
persistence_path = "~/.neotrix/bandit.json"

[stealth_browser]
headless = true
window_width = 1920
window_height = 1080

[firewall]
enabled = true
divert_to_port = 11081
sync_interval_secs = 15
auto_apply_rules = true

[rule_api]
enabled = true
auto_start = true
max_external_rules = 100

[ip_rotation]
enabled = false
auto_add_alias_ips = false
rotate_gateway = false
alias_prefix = "10.0.0"
interval_secs = 30
"#.to_string()
}

/// 加载配置（惰性初始化）
pub fn load() -> Arc<StealthNetConfig> {
    INSTANCE.read().unwrap_or_else(|e| e.into_inner()).clone()
}

fn init_config() -> StealthNetConfig {
    let path = config_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }
    if !path.exists() {
        let _ = fs::write(&path, default_config_content());
        log::info!("[config] created default at {:?}", path);
        return StealthNetConfig::default();
    }
    match fs::read_to_string(&path) {
        Ok(content) => {
            match toml::from_str::<StealthNetConfig>(&content) {
                Ok(cfg) => {
                    log::info!("[config] loaded from {:?}", path);
                    cfg
                }
                Err(e) => {
                    log::warn!("[config] parse error: {}, using defaults", e);
                    StealthNetConfig::default()
                }
            }
        }
        Err(e) => {
            log::warn!("[config] read error: {}, using defaults", e);
            StealthNetConfig::default()
        }
    }
}

/// 热重载配置 — 重新读取 config.toml 并原子替换
pub fn reload() -> Result<(), String> {
    let path = config_path();
    let content = fs::read_to_string(&path).map_err(|e| format!("read error: {}", e))?;
    let cfg: StealthNetConfig = toml::from_str(&content).map_err(|e| format!("parse error: {}", e))?;
    *INSTANCE.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(cfg);
    log::info!("[config] hot-reloaded from {:?}", path);
    Ok(())
}

/// 返回当前生效配置的不可变快照 (revertible effects 的逆操作载体)。
///
/// 吸收自 cordis revertible effects: 每次变换携带逆变换。调用方在 apply
/// 前置快照, 后续步骤失败时用 [`restore`] 回滚到该快照。
pub fn snapshot() -> Arc<StealthNetConfig> {
    INSTANCE.read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// 回滚到指定快照 — 失败重载的逆操作。
pub fn restore(prev: Arc<StealthNetConfig>) {
    *INSTANCE.write().unwrap_or_else(|e| e.into_inner()) = prev;
    log::info!("[config] reverted to previous snapshot");
}

/// 返回配置路径字符串（供外部日志/调试）
pub fn config_file_path() -> String {
    config_path().display().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config_valid_toml() {
        let content = default_config_content();
        let cfg: StealthNetConfig = toml::from_str(&content).expect("default config should be valid toml");
        assert_eq!(cfg.proxy.local_port, 11080);
        assert_eq!(cfg.rotation.gaussian_mean_secs, 7.5);
        assert_eq!(cfg.pool.min_nodes, 5);
        assert!(cfg.stealth_browser.headless);
    }

    #[test]
    fn test_config_all_sections_present() {
        let cfg = StealthNetConfig::default();
        assert_eq!(cfg.proxy.local_port, 11080);
        assert_eq!(cfg.rotation.gaussian_std_dev_secs, 2.5);
        assert_eq!(cfg.tor.circuit_rotate_interval, 300);
        assert_eq!(cfg.bandit.persistence_path, "~/.neotrix/bandit.json");
        assert_eq!(cfg.pool.health_check_interval_secs, 60);
    }

    #[test]
    fn test_config_path_is_valid() {
        let p = config_path();
        // Windows 路径分隔符为 `\`（run-69 windows ledger 首曝 ×1）⇒ 归一后断言。
        let s = p.to_string_lossy().replace('\\', "/");
        assert!(s.contains(".neotrix/config.toml"));
    }

    #[test]
    fn test_load_uses_default_when_no_file() {
        // 没有文件时不应 panic，返回默认
        let cfg = load();
        assert_eq!(cfg.proxy.local_port, 11080);
    }

    #[test]
    fn test_save_load_roundtrip() {
        use std::io::Write;
        let tmp = std::env::temp_dir().join(format!("neotrix_test_config.toml_{}", std::process::id()));
        let content = default_config_content();
        let mut f = fs::File::create(&tmp).expect("failed to create temp config file");
        write!(f, "{}", content).expect("failed to write config content");

        let read_back = fs::read_to_string(&tmp).expect("failed to read back config file");
        let cfg: StealthNetConfig = toml::from_str(&read_back).expect("read config should be valid toml");
        assert_eq!(cfg.proxy.local_port, 11080);
        assert_eq!(cfg.pool.min_nodes, 5);
        let _ = fs::remove_file(&tmp);
    }
}

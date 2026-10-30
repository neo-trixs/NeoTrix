use crate::l3_embodiment::nt_shield::shield_core::key_encryption;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Default, Deserialize, Serialize, Clone)]
pub struct NeoTrixConfig {
    pub default_llm_provider: Option<String>,
    pub provider: Option<String>,
    pub api_key: Option<String>,
    pub default_model: Option<String>,
    pub custom_endpoint: Option<String>,
    pub color_mode: Option<String>,
    pub log_level: Option<String>,
    pub prefer_free: Option<bool>,
    /// 出网隐私守卫总开关 (默认 true)。关闭则退化为仅脱密钥。
    pub privacy_guard: Option<bool>,
    /// Untrusted provider 命中 NeoTrix 内部指纹时是否阻断 (默认 true, fail-closed)。
    /// 设为 false 退化为脱敏放行。
    pub privacy_block_untrusted: Option<bool>,
    /// 出网可逆 PII 掩码开关 (默认 false)。开启后邮箱/银行卡/身份证/公网 IP/
    /// 电话/密钥换成稳定占位符，回复时还原（见 `nt_privacy_mask`）。
    pub privacy_mask: Option<bool>,
}

impl NeoTrixConfig {
    pub fn path() -> PathBuf {
        dirs::home_dir()
            .unwrap_or_default()
            .join(".config")
            .join("neotrix")
            .join("config.toml")
    }

    /// 已知顶层键集合（与上结构体字段 1:1；humanize 吸收反模式对照：
    /// legacy 键静默忽略。本函数是"列出真相"的唯一来源，`load` 的警告与
    /// `save_field` 的可写集都以它为准，不各维护一份）。
    pub fn known_keys() -> &'static [&'static str] {
        &[
            "default_llm_provider",
            "provider",
            "api_key",
            "default_model",
            "custom_endpoint",
            "color_mode",
            "log_level",
            "prefer_free",
            "privacy_guard",
            "privacy_block_untrusted",
            "privacy_mask",
        ]
    }

    /// 审计 TOML 文本中的未知顶层键（纯函数，无 FS；humanize `loop_reviewer_model`
    /// 教训：改名/拼错的键被 serde 静默丢弃，用户以为生效）。解析失败返回空
    /// （解析错误本身由 `load` 报告，不在此重复）。
    pub fn unknown_keys_in(content: &str) -> Vec<String> {
        let value: toml::Value = match content.parse() {
            Ok(v) => v,
            Err(_) => return Vec::new(),
        };
        let mut out: Vec<String> = value
            .as_table()
            .map(|t| {
                t.keys()
                    .filter(|k| !Self::known_keys().contains(&k.as_str()))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        out.sort();
        out
    }

    /// 纯内存字段应用（`save_field` 的 FS 无关部分，可单测；humanize 4 层
    /// 配置思想：CLI 层只写已知键，未知键返回 false 而非静默丢弃）。
    /// 注意与 `known_keys()` 同步：新增字段必须两边同时加（本函数末尾测试锁）。
    pub fn apply_field(&mut self, field: &str, value: &str) -> bool {
        match field {
            "default_llm_provider" => self.default_llm_provider = Some(value.to_string()),
            "provider" => self.provider = Some(value.to_string()),
            "api_key" => self.api_key = Some(value.to_string()),
            "default_model" => self.default_model = Some(value.to_string()),
            "custom_endpoint" => self.custom_endpoint = Some(value.to_string()),
            "color_mode" => self.color_mode = Some(value.to_string()),
            "log_level" => self.log_level = Some(value.to_string()),
            "prefer_free" => self.prefer_free = value.parse::<bool>().ok(),
            "privacy_guard" => self.privacy_guard = value.parse::<bool>().ok(),
            "privacy_block_untrusted" => {
                self.privacy_block_untrusted = value.parse::<bool>().ok()
            }
            "privacy_mask" => self.privacy_mask = value.parse::<bool>().ok(),
            _ => return false,
        }
        true
    }

    pub fn load() -> Self {
        let p = Self::path();
        if p.exists() {
            match std::fs::read_to_string(&p) {
                Ok(content) => {
                    // humanize 吸收接线：未知键警告（生产路径）。serde 默认静默丢弃
                    // 未知键；在此点名，避免"我以为生效了"类漂移。
                    for key in Self::unknown_keys_in(&content) {
                        eprintln!(
                            "[config] warning: unknown key '{}' in {} (known: {})",
                            key,
                            p.display(),
                            Self::known_keys().join(", ")
                        );
                    }
                    match toml::from_str::<Self>(&content) {
                        Ok(mut cfg) => {
                        // Auto-decrypt any securely-stored API keys
                        if let Some(ref key) = cfg.api_key.clone() {
                            if key_encryption::is_encrypted(key) {
                                match key_encryption::decrypt(key) {
                                    Ok(plain) => {
                                        cfg.api_key = Some(plain);
                                    }
                                    Err(e) => {
                                        eprintln!(
                                            "[config] warning: failed to decrypt api_key: {}",
                                            e
                                        );
                                    }
                                }
                            }
                        }
                        if std::env::var("NEOTRIX_QUIET").is_err() {
                            eprintln!("[config] loaded from {}", p.display());
                        }
                        cfg
                    }
                    Err(e) => {
                        eprintln!("[config] parse error in {}: {}", p.display(), e);
                        Self::default()
                    }
                    }
                }
                Err(e) => {
                    eprintln!("[config] read error: {}", e);
                    Self::default()
                }
            }
        } else {
            Self::default()
        }
    }

    /// 将指定字段写回配置文件（保留已有字段，缺失的以 None 保存）。
    /// 支持全部 `NeoTrixConfig` 字段；未知 key 返回 false。
    pub fn save_field(&self, field: &str, value: &str) -> bool {
        let mut cfg = Self::load();
        // 可写集以 `apply_field` 为准（未知键返回 false）；`prefer_free` 缺臂
        // 已补（此前有字段无写臂，`save_field("prefer_free",…)` 恒 false）。
        if !cfg.apply_field(field, value) {
            return false;
        }
        if let Some(dir) = Self::path().parent() {
            if !dir.exists() {
                let _ = std::fs::create_dir_all(dir);
            }
        }
        let toml_str = match toml::to_string(&cfg) {
            Ok(s) => s,
            Err(e) => {
                eprintln!("[config] serialize error: {}", e);
                return false;
            }
        };
        if let Err(e) = std::fs::write(Self::path(), toml_str) {
            eprintln!("[config] write error: {}", e);
            false
        } else {
            eprintln!("[config] saved {}={} to {}", field, value, Self::path().display());
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_known_keys_covers_all_struct_fields() {
        // 新增字段必须两边同时加：结构体字段数 == known_keys 长度。
        // 字段数用 serde 序列化往返计数（10 个 Option 字段全 None 时键全省略，
        // 故此处直接断言已知集合包含结构体全部字段名）。
        for key in [
            "default_llm_provider",
            "provider",
            "api_key",
            "default_model",
            "custom_endpoint",
            "color_mode",
            "log_level",
            "prefer_free",
            "privacy_guard",
            "privacy_block_untrusted",
            "privacy_mask",
        ] {
            assert!(
                NeoTrixConfig::known_keys().contains(&key),
                "struct field '{key}' missing from known_keys"
            );
        }
    }

    #[test]
    fn test_unknown_keys_empty_for_known_only() {
        let content = "provider = \"deepseek\"\nlog_level = \"info\"\nprefer_free = true\n";
        assert!(NeoTrixConfig::unknown_keys_in(content).is_empty());
    }

    #[test]
    fn test_unknown_keys_flags_typo_and_legacy() {
        // humanize `loop_reviewer_model` 教训：改名残留 + 拼写错误必须点名。
        let content =
            "provider = \"deepseek\"\nloglevel = \"info\"\nloop_reviewer_model = \"x\"\n";
        assert_eq!(
            NeoTrixConfig::unknown_keys_in(content),
            vec!["loglevel", "loop_reviewer_model"]
        );
    }

    #[test]
    fn test_unknown_keys_invalid_toml_returns_empty() {
        // 解析失败由 load 报告，此处不重复报错。
        assert!(NeoTrixConfig::unknown_keys_in("[[[broken").is_empty());
    }

    #[test]
    fn test_apply_field_prefer_free_arm_exists() {
        // 附带缺陷回归：`prefer_free` 曾有字段无写臂，save_field 恒 false。
        let mut cfg = NeoTrixConfig::default();
        assert!(cfg.apply_field("prefer_free", "true"));
        assert_eq!(cfg.prefer_free, Some(true));
        assert!(cfg.apply_field("prefer_free", "notabool"));
        assert_eq!(cfg.prefer_free, None);
    }

    #[test]
    fn test_apply_field_rejects_unknown() {
        let mut cfg = NeoTrixConfig::default();
        assert!(!cfg.apply_field("loop_reviewer_model", "x"));
    }
}

//! config_keys — 从 `entry/mod.rs` 拆分 (行为零变更).
//! 原文逐行搬运, 仅补可见性/导入。


use super::{err, info, success, warn};

pub fn run_config_encrypt_keys() {
    use neotrix::l3_embodiment::nt_shield::shield_core::key_encryption;
    let config_path = neotrix::config::NeoTrixConfig::path();
    if !config_path.exists() {
        eprintln!(
            "{} No config file found at {}",
            err("Error:"),
            config_path.display()
        );
        return;
    }
    let content = match std::fs::read_to_string(&config_path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{} Failed to read config: {}", err("Error:"), e);
            return;
        }
    };
    let mut cfg: toml::Value = match content.parse() {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{} Failed to parse config: {}", err("Error:"), e);
            return;
        }
    };
    let mut changed = false;
    if let Some(table) = cfg.as_table_mut() {
        let keys_to_encrypt: Vec<String> = table
            .iter()
            .filter(|(k, v)| {
                let k_lower = k.to_lowercase();
                (k_lower.contains("api_key")
                    || k_lower.contains("apikey")
                    || k_lower.contains("secret"))
                    && v.is_str()
                    && !key_encryption::is_encrypted(v.as_str().unwrap_or_default())
            })
            .map(|(k, _)| k.clone())
            .collect();
        for key in &keys_to_encrypt {
            if let Some(toml::Value::String(plain)) = table.remove(key) {
                if plain.is_empty() {
                    table.insert(key.clone(), toml::Value::String(plain));
                    continue;
                }
                match key_encryption::encrypt(&plain) {
                    Ok(enc) => {
                        table.insert(key.clone(), toml::Value::String(enc));
                        println!("  {} Encrypted '{}'", success("✓"), key);
                        changed = true;
                    }
                    Err(e) => {
                        eprintln!("  {} Failed to encrypt '{}': {}", err("✗"), key, e);
                        table.insert(key.clone(), toml::Value::String(plain));
                    }
                }
            }
        }
    }
    if !changed {
        println!(
            "  {} No plaintext API keys or secrets found in config",
            info("ℹ")
        );
        return;
    }
    let output = toml::to_string_pretty(&cfg).unwrap_or(content);
    if let Err(e) = std::fs::write(&config_path, &output) {
        eprintln!("{} Failed to write config: {}", err("Error:"), e);
        return;
    }
    println!(
        "  {} Config written to {}",
        success("✓"),
        config_path.display()
    );
}

pub fn run_config_decrypt_keys() {
    use neotrix::l3_embodiment::nt_shield::shield_core::key_encryption;
    let config_path = neotrix::config::NeoTrixConfig::path();
    if !config_path.exists() {
        eprintln!(
            "{} No config file found at {}",
            err("Error:"),
            config_path.display()
        );
        return;
    }
    let content = match std::fs::read_to_string(&config_path) {
        Ok(c) => c,
        Err(e) => {
            eprintln!("{} Failed to read config: {}", err("Error:"), e);
            return;
        }
    };
    let mut cfg: toml::Value = match content.parse() {
        Ok(v) => v,
        Err(e) => {
            eprintln!("{} Failed to parse config: {}", err("Error:"), e);
            return;
        }
    };
    let mut changed = false;
    if let Some(table) = cfg.as_table_mut() {
        let keys_to_decrypt: Vec<String> = table
            .iter()
            .filter(|(_, v)| {
                v.is_str() && key_encryption::is_encrypted(v.as_str().unwrap_or_default())
            })
            .map(|(k, _)| k.clone())
            .collect();
        for key in &keys_to_decrypt {
            if let Some(toml::Value::String(enc)) = table.remove(key) {
                match key_encryption::decrypt(&enc) {
                    Ok(plain) => {
                        table.insert(key.clone(), toml::Value::String(plain));
                        println!("  {} Decrypted '{}'", warn("⚠"), key);
                        changed = true;
                    }
                    Err(e) => {
                        eprintln!("  {} Failed to decrypt '{}': {}", err("✗"), key, e);
                        table.insert(key.clone(), toml::Value::String(enc));
                    }
                }
            }
        }
    }
    if !changed {
        println!("  {} No encrypted values found in config", info("ℹ"));
        return;
    }
    let output = toml::to_string_pretty(&cfg).unwrap_or(content);
    if let Err(e) = std::fs::write(&config_path, &output) {
        eprintln!("{} Failed to write config: {}", err("Error:"), e);
        return;
    }
    println!(
        "{} API keys are now stored in plaintext. Consider re-encrypting with `neotrix config encrypt-keys`.",
        warn("⚠")
    );
    println!(
        "  {} Config written to {}",
        success("✓"),
        config_path.display()
    );
}

// ── Wallet commands ──

/// 脱敏规则（键名 + 值嗅探，双保险），纯函数以便被测试钉住：
///
/// · 键名含 key/token/secret/password 即视为凭据（大小写不敏感）；
/// · 值含 `@`（URL userinfo）或 `token=`/`key=`（查询串凭据）同样脱敏 ——
///   如 `custom_endpoint` 常把 token 藏在 URL 里，只看键名会漏。
pub(crate) fn is_secret_value(key: &str, value: &Option<String>) -> bool {
    let kl = key.to_ascii_lowercase();
    if kl.contains("key") || kl.contains("token") || kl.contains("secret") || kl.contains("password") {
        return true;
    }
    match value {
        Some(s) => {
            let sl = s.to_ascii_lowercase();
            sl.contains('@') || sl.contains("token=") || sl.contains("key=")
        }
        None => false,
    }
}

/// 展示值：None→`(unset)`，空→`(empty)`，凭据→`<redacted>`，其余原文。
pub(crate) fn display_value(key: &str, value: &Option<String>) -> String {
    match value {
        None => "(unset)".to_string(),
        Some(_) if is_secret_value(key, value) => "<redacted>".to_string(),
        Some(s) if s.is_empty() => "(empty)".to_string(),
        Some(s) => s.clone(),
    }
}

/// `neotrix config list [--json]` — 只读展示配置键，secret 一律脱敏。
///
/// 安全边界：`api_key` 无论明文/密文一律打印 `<redacted>` ——
/// 本命令**绝不**输出任何可能作为凭据的值（含密文形态，避免被误作可用）。
/// 如需轮换 key，请走 `encrypt-keys` 流程，不走查看。
pub fn run_config_list(json: bool) {
    let cfg = neotrix::config::NeoTrixConfig::load();
    let show = |k: &str, v: &Option<String>| -> String { display_value(k, v) };
    let show_bool = |v: &Option<bool>| -> String {
        v.map(|b| b.to_string()).unwrap_or_else(|| "(unset)".to_string())
    };
    if json {
        let mut map = serde_json::Map::new();
        let put = |m: &mut serde_json::Map<String, serde_json::Value>, k: &str, v: String| {
            m.insert(k.to_string(), serde_json::Value::String(v));
        };
        put(&mut map, "default_llm_provider", show("default_llm_provider", &cfg.default_llm_provider));
        put(&mut map, "provider", show("provider", &cfg.provider));
        put(&mut map, "api_key", show("api_key", &cfg.api_key));
        put(&mut map, "default_model", show("default_model", &cfg.default_model));
        put(&mut map, "custom_endpoint", show("custom_endpoint", &cfg.custom_endpoint));
        put(&mut map, "color_mode", show("color_mode", &cfg.color_mode));
        put(&mut map, "log_level", show("log_level", &cfg.log_level));
        put(&mut map, "prefer_free", show_bool(&cfg.prefer_free));
        put(&mut map, "privacy_guard", show_bool(&cfg.privacy_guard));
        put(&mut map, "privacy_block_untrusted", show_bool(&cfg.privacy_block_untrusted));
        put(&mut map, "privacy_mask", show_bool(&cfg.privacy_mask));
        println!("{}", serde_json::to_string_pretty(&map).unwrap_or_default());
        return;
    }
    println!("{} neotrix config ({})", info("⚙"), neotrix::config::NeoTrixConfig::path().display());
    let row = |k: &str, v: String| println!("  {:<24} {}", k, v);
    row("default_llm_provider", show("default_llm_provider", &cfg.default_llm_provider));
    row("provider", show("provider", &cfg.provider));
    row("api_key", show("api_key", &cfg.api_key));
    row("default_model", show("default_model", &cfg.default_model));
    row("custom_endpoint", show("custom_endpoint", &cfg.custom_endpoint));
    row("color_mode", show("color_mode", &cfg.color_mode));
    row("log_level", show("log_level", &cfg.log_level));
    row("prefer_free", show_bool(&cfg.prefer_free));
    row("privacy_guard", show_bool(&cfg.privacy_guard));
    row("privacy_block_untrusted", show_bool(&cfg.privacy_block_untrusted));
    row("privacy_mask", show_bool(&cfg.privacy_mask));
}

#[cfg(test)]
mod config_list_tests {
    use super::{display_value, is_secret_value};

    fn some(s: &str) -> Option<String> {
        Some(s.to_string())
    }

    /// 键名命中即脱敏（大小写不敏感），与值无关。
    #[test]
    fn key_name_hits_redact() {
        for k in ["api_key", "API_KEY", "auth_token", "mySecret", "db_password"] {
            assert!(is_secret_value(k, &some("plain")), "{k} 应脱敏");
            assert_eq!(display_value(k, &some("plain")), "<redacted>");
        }
    }

    /// 值嗅探：URL userinfo / 查询串凭据即使键名无辜也脱敏。
    #[test]
    fn value_sniffing_redacts_embedded_credentials() {
        assert!(is_secret_value("custom_endpoint", &some("https://u:p@host/v1")));
        assert!(is_secret_value("custom_endpoint", &some("https://host/v1?token=abc")));
        assert!(is_secret_value("custom_endpoint", &some("https://host/?api_key=x")));
        assert_eq!(display_value("custom_endpoint", &some("https://u:p@host/v1")), "<redacted>");
    }

    /// 干净值原样输出；None/空有明确占位（不与脱敏混淆）。
    #[test]
    fn clean_values_pass_through() {
        assert_eq!(display_value("provider", &some("openai")), "openai");
        assert_eq!(display_value("provider", &None), "(unset)");
        assert_eq!(display_value("provider", &some("")), "(empty)");
        assert_eq!(display_value("custom_endpoint", &some("https://host/v1")), "https://host/v1");
    }
}

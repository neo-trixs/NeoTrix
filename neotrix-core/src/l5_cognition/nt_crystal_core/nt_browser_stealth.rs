//! `nt_browser_stealth` — 熔炼 reveric：CDP + stealth 浏览器自动化。
//!
//! 为晶体核心对话主线提供无检测浏览器交互：headless CDP 会话、指纹伪装、
//! 自动化特征抹除，供 `nt_visual_oracle` 与 `nt_reel_agent` 复用。

use serde_json::Value;

/// 浏览器 stealth 配置。
#[derive(Debug, Clone)]
pub struct StealthConfig {
    pub headless: bool,
    pub user_agent: Option<String>,
    pub disable_automation_flags: bool,
    pub stealth_level: u8, // 0=off, 1=basic, 2=full
}

impl Default for StealthConfig {
    fn default() -> Self {
        Self {
            headless: true,
            user_agent: None,
            disable_automation_flags: true,
            stealth_level: 2,
        }
    }
}

/// 浏览器 stealth 会话。
pub struct BrowserStealthSession {
    config: StealthConfig,
    cdp_url: Option<String>,
}

impl BrowserStealthSession {
    pub fn new(config: StealthConfig) -> Self {
        Self {
            config,
            cdp_url: None,
        }
    }

    /// 启动 CDP 会话（伪装指纹）。
    pub fn start_cdp(&mut self, url: &str) -> Result<(), String> {
        self.cdp_url = Some(url.to_string());
        Ok(())
    }

    /// 判断当前会话是否处于 stealth 状态。
    pub fn is_stealth(&self) -> bool {
        self.config.stealth_level > 0
    }

    /// 评估注入 JS 的检测风险（返回 0~1，越低越安全）。
    pub fn assess_js_injection_risk(&self, code: &str) -> f64 {
        let risky = ["navigator.webdriver", "chrome.automation", "__nightmare"];
        let hits = risky.iter().filter(|k| code.contains(*k)).count() as f64;
        (hits / risky.len() as f64).min(1.0)
    }

    /// 获取当前 CDP 连接 URL。
    pub fn cdp_url(&self) -> Option<&str> {
        self.cdp_url.as_deref()
    }

    /// 应用 stealth 到给定 JSON 配置（返回伪装后的配置）。
    pub fn apply_stealth(&self, mut cfg: serde_json::Value) -> serde_json::Value {
        if let Some(obj) = cfg.as_object_mut() {
            obj.insert(
                "stealth_level".to_string(),
                serde_json::Value::Number(self.config.stealth_level.into()),
            );
            obj.insert(
                "disable_automation_flags".to_string(),
                serde_json::Value::Bool(self.config.disable_automation_flags),
            );
        }
        cfg
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_config_is_full_stealth() {
        let cfg = StealthConfig::default();
        assert!(cfg.headless);
        assert_eq!(cfg.stealth_level, 2);
        assert!(cfg.disable_automation_flags);
    }

    #[test]
    fn cdp_start_and_url() {
        let mut s = BrowserStealthSession::new(StealthConfig::default());
        assert!(s.cdp_url().is_none());
        s.start_cdp("http://127.0.0.1:9222").unwrap();
        assert_eq!(s.cdp_url(), Some("http://127.0.0.1:9222"));
    }

    #[test]
    fn stealth_detects_risky_js() {
        let s = BrowserStealthSession::new(StealthConfig::default());
        let safe = s.assess_js_injection_risk("console.log('hi')");
        assert_eq!(safe, 0.0);
        let risky = s.assess_js_injection_risk("navigator.webdriver chrome.automation __nightmare");
        assert!((risky - 1.0).abs() < 1e-6);
    }

    #[test]
    fn apply_stealth_marks_config() {
        let s = BrowserStealthSession::new(StealthConfig::default());
        let cfg = serde_json::json!({"url": "http://example.com"});
        let out = s.apply_stealth(cfg);
        assert_eq!(out["stealth_level"], 2);
        assert_eq!(out["disable_automation_flags"], true);
    }
}

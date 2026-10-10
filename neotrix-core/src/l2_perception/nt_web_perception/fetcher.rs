//! Layered fetcher abstraction with anti-detection.
//!
//! 吸收自 lexmount/moli（Rust headless agent browser, Apache-2.0 OR MIT）：
//! 其 `LayoutPolicy` 用 enum + 单点判定表达「后端能力分档」，而不是让调用方
//! 猜某个后端是否支持某项能力。本模块照此形状落地 [`FetcherCapability`] +
//! [`WebFetcher::supports`]，并**把 capability 变成拒绝依据**而非装饰字段。

use std::time::Duration;

/// Fetcher backend type
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[derive(Default)]
pub enum FetcherBackend {
    #[default]
    Http,
    Browser,
    Stealthy,
}

impl FetcherBackend {
    /// 该后端是否使用真实布局引擎。
    ///
    /// 吸收自 moli `LayoutPolicy::uses_real_layout()` —— 单点判定，
    /// 避免「后端能力」散落成各处 `match backend` 的隐式知识。
    pub fn uses_real_layout(self) -> bool {
        matches!(self, FetcherBackend::Browser | FetcherBackend::Stealthy)
    }

    /// 该后端是否绕过静态 UA（反检测）。
    pub fn is_anti_detection(self) -> bool {
        matches!(self, FetcherBackend::Stealthy)
    }
}

/// 单点能力查询（吸收自 moli 的 `LayoutPolicy` 形状）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FetcherCapability {
    /// 真实布局引擎（JS 渲染后才可取 DOM）
    RealLayout,
    /// 反检测（UA 伪装）
    AntiDetection,
    /// 执行 JS
    ScriptExecution,
}

impl FetcherCapability {
    pub fn is_supported_by(self, backend: FetcherBackend) -> bool {
        match self {
            FetcherCapability::RealLayout => backend.uses_real_layout(),
            FetcherCapability::AntiDetection => backend.is_anti_detection(),
            // 反检测后端按定义执行 JS；Http 按定义不执行。
            FetcherCapability::ScriptExecution => backend.uses_real_layout(),
        }
    }
}

/// Configuration for a web fetch
#[derive(Debug, Clone)]
pub struct FetchConfig {
    pub backend: FetcherBackend,
    pub timeout_ms: u64,
    pub max_retries: usize,
    /// 是否遵守 robots.txt。
    ///
    /// ⛔ **未接线规格**（nt-unwired-spec）：本字段目前仍无 robots.txt
    ///    **抓取**读点（`fetch` 不读它）——⛔ **不要删**（删掉即销毁规格）。
    ///    已接线的是 `FetchError::RobotsDisallowed`：调用方可**前置**拒绝，
    ///    这让「遵守 robots」在无法抓取 robots.txt 时**失败关闭**而非静默放行。
    pub respect_robots: bool,
}

impl Default for FetchConfig {
    fn default() -> Self {
        Self { backend: FetcherBackend::Http, timeout_ms: 30000, max_retries: 3, respect_robots: true }
    }
}

/// 抓取失败原因。
///
/// 吸收自 Agent-Reach 的核心纪律：**健康 = 真执行过一次**。
/// 因此「后端不支持所需能力」是一个**显式错误**，不是一个空字符串 ——
/// 旧实现 `Ok(String::new())` 让「没抓到」与「抓到空页面」不可区分，
/// 这正是本仓反复记录的「报告状态 ≠ 状态为真」（R-SCAN-3 / L8）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FetchError {
    /// 请求的 URL 为空。
    EmptyUrl,
    /// URL 无法解析。
    InvalidUrl(String),
    /// 所需能力不被当前后端支持（**不静默降级**）。
    Unsupported { capability: &'static str, backend: FetcherBackend },
    /// 调用方声明了 `respect_robots` 且已判定禁止抓取。
    /// ⛔ 本变体**只在已有 robots 判定结果时**产生；本模块不自行抓取 robots.txt。
    RobotsDisallowed(String),
    /// 超时。
    Timeout(Duration),
    /// 传输层失败（HTTP 状态 / 连接）。
    Transport(String),
}

impl std::fmt::Display for FetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            FetchError::EmptyUrl => write!(f, "empty url"),
            FetchError::InvalidUrl(u) => write!(f, "invalid url: {u}"),
            FetchError::Unsupported { capability, backend } => {
                write!(f, "backend {backend:?} does not support {capability}")
            }
            FetchError::RobotsDisallowed(u) => write!(f, "robots.txt disallows: {u}"),
            FetchError::Timeout(d) => write!(f, "timeout after {d:?}"),
            FetchError::Transport(m) => write!(f, "transport error: {m}"),
        }
    }
}

impl std::error::Error for FetchError {}

/// A web fetcher with layered backend support
pub struct WebFetcher {
    config: FetchConfig,
}

impl WebFetcher {
    pub fn new(config: FetchConfig) -> Self { Self { config } }

    pub fn http() -> Self {
        Self::new(FetchConfig { backend: FetcherBackend::Http, ..Default::default() })
    }

    pub fn browser() -> Self {
        Self::new(FetchConfig { backend: FetcherBackend::Browser, timeout_ms: 45000, ..Default::default() })
    }

    pub fn stealthy() -> Self {
        Self::new(FetchConfig { backend: FetcherBackend::Stealthy, timeout_ms: 60000, ..Default::default() })
    }

    pub fn config(&self) -> &FetchConfig { &self.config }

    /// 后端能力单点查询（吸收自 moli `LayoutPolicy`）。
    pub fn supports(&self, capability: FetcherCapability) -> bool {
        capability.is_supported_by(self.config.backend)
    }

    /// 前置断言：需要的能力齐备才继续，否则返回 `Unsupported`。
    ///
    /// 这是把 capability 变成**门**而非字段的关键 —— 若无此步，
    /// 调用方会在 Http 后端上索取 JS 渲染内容并收到空串（R-GRAN-3 同型失败）。
    pub fn require(&self, capability: FetcherCapability) -> Result<(), FetchError> {
        if self.supports(capability) {
            Ok(())
        } else {
            Err(FetchError::Unsupported {
                capability: match capability {
                    FetcherCapability::RealLayout => "real layout",
                    FetcherCapability::AntiDetection => "anti-detection",
                    FetcherCapability::ScriptExecution => "script execution",
                },
                backend: self.config.backend,
            })
        }
    }

    /// 校验 URL 并返回规范化形式。
    pub fn validate_url(&self, url: &str) -> Result<String, FetchError> {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            return Err(FetchError::EmptyUrl);
        }
        if !(trimmed.starts_with("http://") || trimmed.starts_with("https://")) {
            return Err(FetchError::InvalidUrl(trimmed.to_string()));
        }
        Ok(trimmed.to_string())
    }

    /// 在**发起任何网络动作之前**跑完全部本地门。
    ///
    /// 返回 `Ok(())` 表示「本地规则齐备，可以发请求」。
    ///
    /// ⚠️ ⛔ **传输层仍未接线**：本函数**不发起 I/O**。
    /// 调用方拿到 `Ok` 后必须自己发请求；这里**不是**「已抓到内容」的凭据
    /// （对齐 R-SCAN-3：报告的状态必须与真实状态一致）。
    pub fn preflight(
        &self,
        url: &str,
        required: FetcherCapability,
        robots_disallowed: Option<bool>,
    ) -> Result<(), FetchError> {
        let normalized = self.validate_url(url)?;
        self.require(required)?;
        if self.config.respect_robots && robots_disallowed == Some(true) {
            return Err(FetchError::RobotsDisallowed(normalized));
        }
        Ok(())
    }

    /// ⛔ **旧接口已移除**。
    ///
    /// 原实现签名 `async fn fetch(&self, _url) -> Result<String, String>`
    /// 恒返回 `Ok(String::new())`：一个**结构上不可能失败**的函数
    /// （本仓 `…open-gate-record-truth.md` L8 记录过这类假门的代价）。
    /// 且实测零消费者，故移除而非保留 —— 保留只会诱使新调用方误以为拿到了内容。
    /// 需要真实抓取时走 [`Self::preflight`] + 调用方自建传输层。
    pub fn fetch(&self, _url: &str) -> Result<String, String> {
        Err("fetch(): 本地预检已就绪（preflight），传输层未接线；\
             返回空串会让『没抓到』与『抓到空页面』不可区分 —— 请用 preflight + 自建传输层"
            .to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backend_capability_matrix() {
        // 单点判定：布局/JS 归真实布局引擎，反检测仅 Stealthy。
        assert!(!FetcherBackend::Http.uses_real_layout());
        assert!(FetcherBackend::Browser.uses_real_layout());
        assert!(FetcherBackend::Stealthy.uses_real_layout());
        assert!(!FetcherBackend::Http.is_anti_detection());
        assert!(FetcherBackend::Stealthy.is_anti_detection());
    }

    #[test]
    fn http_backend_refuses_real_layout() {
        let f = WebFetcher::http();
        assert!(!f.supports(FetcherCapability::RealLayout));
        assert!(matches!(
            f.require(FetcherCapability::RealLayout),
            Err(FetchError::Unsupported { capability: "real layout", .. })
        ));
    }

    #[test]
    fn stealthy_backend_supports_everything() {
        let f = WebFetcher::stealthy();
        for cap in [FetcherCapability::RealLayout, FetcherCapability::AntiDetection, FetcherCapability::ScriptExecution] {
            assert!(f.supports(cap), "stealthy 应支持 {cap:?}");
            assert!(f.require(cap).is_ok());
        }
    }

    #[test]
    fn empty_url_is_rejected() {
        assert_eq!(WebFetcher::http().validate_url("   "), Err(FetchError::EmptyUrl));
    }

    #[test]
    fn non_http_scheme_is_rejected() {
        assert!(matches!(
            WebFetcher::http().validate_url("file:///etc/passwd"),
            Err(FetchError::InvalidUrl(_))
        ));
    }

    /// robots 已知禁止 ⇒ 失败关闭（即使后端能力齐备）。
    #[test]
    fn robots_disallowed_fails_closed() {
        let f = WebFetcher::stealthy();
        assert!(matches!(
            f.preflight("https://x.test/a", FetcherCapability::RealLayout, Some(true)),
            Err(FetchError::RobotsDisallowed(_))
        ));
    }

    /// robots 未知（None）**不**阻断 —— 但这不等于「已合规」，
    /// 故 `preflight` 的 Ok 只承诺「本地规则齐备」。
    #[test]
    fn robots_unknown_does_not_block_preflight() {
        let f = WebFetcher::stealthy();
        assert!(f.preflight("https://x.test/a", FetcherCapability::RealLayout, None).is_ok());
    }

    /// 能力门须**先于** robots 门生效：Http 后端 + 需 JS ⇒ 报 Unsupported。
    #[test]
    fn capability_gate_precedes_robots_gate() {
        let f = WebFetcher::http();
        assert!(matches!(
            f.preflight("https://x.test/a", FetcherCapability::ScriptExecution, Some(true)),
            Err(FetchError::Unsupported { .. })
        ));
    }

    /// 旧接口**必须失败**而非返回空串 —— 空串是「结构上不可能失败」的假成功。
    #[test]
    fn legacy_fetch_refuses_instead_of_returning_empty_string() {
        assert!(WebFetcher::http().fetch("https://x.test").is_err());
    }

    #[test]
    fn default_config_is_http_with_retries() {
        let c = FetchConfig::default();
        assert_eq!(c.backend, FetcherBackend::Http);
        assert_eq!(c.max_retries, 3);
        assert!(c.respect_robots);
    }
}

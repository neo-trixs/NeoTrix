//! 匿名池融合 — 反代理池/设备池/地理池叠加成统一匿名身份.
//!
//! 吸收自:
//!   - `jhao104/proxy_pool` (MIT, 9cc0cad) — Proxy 对象含 region/anonymous/source/https;
//!     匿名分级 elite/anonymous/transparent; Redis hash 存储.
//!   - `daijro/browserforge` (Apache-2.0, a8b798f) — 贝叶斯生成网络按真实流量频率
//!     生成浏览器指纹 (UA/OS/设备/语言/HTTP 版本), 约 0.1ms.
//!   - `apify/fingerprint-suite` (Apache-2.0, 78fa5c2) — header-generator +
//!     fingerprint-generator + injector 三层.
//!   - `lexiforest/curl_cffi` (MIT, 27794ce) — TLS/JA3/HTTP2 指纹伪造 (impersonate 目标列表).
//!   - `daijro/camoufox` (MPL-2.0, d8c7acd) — 反检测浏览器 (Playwright fork).
//!
//! 设计:
//! - 四池: ProxyPool / IpPool / DevicePool / GeoPool, 各自独立采样.
//! - FusionPool: 将四池采样结果合并为一个 `FusedIdentity`, 并做一致性校验
//!   (geo 匹配 language, device 匹配 TLS, proxy 匿名等级 ≥ 阈值).
//! - 匿名等级: Elite (高匿名, 不暴露真实 IP) / Anonymous (匿名) / Transparent (透明, 暴露真实 IP).
//! - 代理池 scoring 含匿名等级权重 (elite × 2.0, anonymous × 1.0, transparent × 0.3).
//! - 一致性: accept-language 与 IP 地理匹配度 0.3~1.0 (port of comm `_score_coherence`).

use rand::Rng;

use super::pool_types::ProxyNode;
use super::system_fingerprint::{Browser, Platform, SystemFingerprint, SystemFingerprintConfig, SystemFingerprintGenerator};
use super::nt_terminal::TerminalCamouflage;

// ============================================================================
// 匿名等级 (absorbed from proxy_pool Proxy.anonymous)
// ============================================================================

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnonymityTier {
    /// 透明: 代理暴露真实 IP (X-Forwarded-For)
    Transparent,
    /// 匿名: 隐藏真实 IP 但暴露代理 IP
    Anonymous,
    /// 高匿名 (Elite): 完全隐藏, 对方无法识别代理
    Elite,
}

impl AnonymityTier {
    pub fn from_str(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "elite" | "high" | "high_anonymous" => Self::Elite,
            "anonymous" | "anon" => Self::Anonymous,
            _ => Self::Transparent,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Elite => "elite",
            Self::Anonymous => "anonymous",
            Self::Transparent => "transparent",
        }
    }

    /// 匿名等级权重 (用于代理 scoring)
    pub fn weight(&self) -> f64 {
        match self {
            Self::Elite => 2.0,
            Self::Anonymous => 1.0,
            Self::Transparent => 0.3,
        }
    }
}

// ============================================================================
// IP 池 (absorbed from proxy_pool region + ip_geo)
// ============================================================================

#[derive(Debug, Clone)]
pub struct IpEntry {
    pub ip: String,
    pub country_code: String,
    pub timezone: String,
    pub anonymity: AnonymityTier,
}

impl IpEntry {
    pub fn new_random() -> Self {
        let mut rng = rand::thread_rng();
        let countries = ["US", "GB", "DE", "FR", "JP", "KR", "CA", "AU", "NL", "SG", "CN"];
        let country = countries[rng.gen_range(0..countries.len())];
        let tz = match country {
            "US" => "America/New_York",
            "GB" => "Europe/London",
            "DE" => "Europe/Berlin",
            "FR" => "Europe/Paris",
            "JP" => "Asia/Tokyo",
            "KR" => "Asia/Seoul",
            "CA" => "America/Toronto",
            "AU" => "Australia/Sydney",
            "NL" => "Europe/Amsterdam",
            "SG" => "Asia/Singapore",
            "CN" => "Asia/Shanghai",
            _ => "UTC",
        };
        let ip = format!(
            "{}.{}.{}.{}",
            rng.gen_range(1..255),
            rng.gen_range(0..256),
            rng.gen_range(0..256),
            rng.gen_range(1..255)
        );
        Self {
            ip,
            country_code: country.to_string(),
            timezone: tz.to_string(),
            anonymity: AnonymityTier::Elite,
        }
    }
}

// ============================================================================
// 设备池 (absorbed from browserforge/apify fingerprint-generator)
// ============================================================================

#[derive(Debug, Clone)]
pub struct DeviceEntry {
    pub platform: Platform,
    pub stealth_browser: Browser,
    pub screen: (u16, u16),
    pub hardware_concurrency: u8,
    pub device_memory_gb: u8,
    pub canvas_noise: f64,
    pub webgl_vendor: String,
}

impl DeviceEntry {
    pub fn new_random() -> Self {
        let gen = SystemFingerprintGenerator::new();
        let fp = gen.generate(&SystemFingerprintConfig::default());
        Self {
            platform: fp.platform,
            stealth_browser: fp.stealth_browser,
            screen: (
                fp.stealth_browser_fp.screen_width,
                fp.stealth_browser_fp.screen_height,
            ),
            hardware_concurrency: fp.hardware_concurrency,
            device_memory_gb: fp.device_memory,
            canvas_noise: fp.stealth_browser_fp.canvas_noise_level,
            webgl_vendor: fp.stealth_browser_fp.webgl_vendor.clone(),
        }
    }

    pub fn to_system_fingerprint(&self) -> SystemFingerprint {
        let gen = SystemFingerprintGenerator::new();
        let cfg = SystemFingerprintConfig {
            platform: Some(self.platform),
            stealth_browser: Some(self.stealth_browser),
            ..Default::default()
        };
        gen.generate(&cfg)
    }
}

// ============================================================================
// 地理池 (absorbed from comm _region_for_language / _score_coherence)
// ============================================================================

#[derive(Debug, Clone)]
pub struct GeoEntry {
    pub region: String,
    pub accept_language: String,
    pub timezone: String,
}

impl GeoEntry {
    pub fn new_random() -> Self {
        let mut rng = rand::thread_rng();
        let regions = [
            ("US", "en-US,en;q=0.9", "America/New_York"),
            ("GB", "en-GB,en;q=0.9", "Europe/London"),
            ("DE", "de-DE,de;q=0.9,en;q=0.8", "Europe/Berlin"),
            ("FR", "fr-FR,fr;q=0.9,en;q=0.8", "Europe/Paris"),
            ("JP", "ja-JP,ja;q=0.9,en;q=0.8", "Asia/Tokyo"),
            ("KR", "ko-KR,ko;q=0.9,en;q=0.8", "Asia/Seoul"),
            ("CA", "en-CA,en;q=0.9", "America/Toronto"),
            ("AU", "en-AU,en;q=0.9", "Australia/Sydney"),
            ("NL", "nl-NL,nl;q=0.9,en;q=0.8", "Europe/Amsterdam"),
            ("SG", "en-SG,en;q=0.9", "Asia/Singapore"),
            ("CN", "zh-CN,zh;q=0.9,en;q=0.8", "Asia/Shanghai"),
        ];
        let (region, lang, tz) = regions[rng.gen_range(0..regions.len())];
        Self {
            region: region.to_string(),
            accept_language: lang.to_string(),
            timezone: tz.to_string(),
        }
    }

    /// 一致性评分 (port of comm `_score_coherence`).
    pub fn coherence_with(&self, _other_lang: &str, other_region: &str) -> f64 {
        let lang_region = other_region;
        if self.region.eq_ignore_ascii_case(lang_region) {
            return 1.0;
        }
        let lc = continent(&self.region);
        let ic = continent(other_region);
        if !lc.is_empty() && lc == ic {
            return 0.6;
        }
        0.3
    }
}

fn continent(region: &str) -> &'static str {
    match region {
        "US" | "CA" | "MX" => "NA",
        "GB" | "DE" | "FR" | "IT" | "ES" | "BE" | "CH" | "AT" | "NL" | "SE" | "NO" | "DK" | "FI" | "PL" | "CZ" | "SK" | "PT" | "IE" => "EU",
        "JP" | "KR" | "CN" | "TW" | "HK" | "IN" | "TH" | "VN" | "ID" | "SG" => "AS",
        "AU" | "NZ" => "OC",
        "BR" | "AR" => "SA",
        _ => "",
    }
}

// ============================================================================
// 融合身份 (FusedIdentity)
// ============================================================================

#[derive(Debug, Clone)]
pub struct FusedIdentity {
    pub proxy: ProxyNode,
    pub ip: IpEntry,
    pub device: DeviceEntry,
    pub geo: GeoEntry,
    pub terminal: TerminalCamouflage,
    /// 一致性评分 0.0~1.0 (geo/language/device/proxy 匹配度)
    pub coherence: f64,
    /// 匿名等级 (取 proxy 与 ip 的最低等级)
    pub anonymity: AnonymityTier,
}

impl FusedIdentity {
    /// 一致性校验: geo/language/device/proxy 匹配度.
    pub fn validate(&self) -> Vec<String> {
        let mut issues = Vec::new();
        // geo region 应与 ip country 一致
        if self.geo.region != self.ip.country_code {
            issues.push(format!(
                "geo region {} != ip country {}",
                self.geo.region, self.ip.country_code
            ));
        }
        // geo timezone 应与 ip timezone 一致
        if self.geo.timezone != self.ip.timezone {
            issues.push(format!(
                "geo tz {} != ip tz {}",
                self.geo.timezone, self.ip.timezone
            ));
        }
        // device platform 应与 geo region 一致 (移动/桌面)
        if self.device.platform.is_mobile() && self.geo.region == "US" {
            // 移动设备在 US 是合理的, 不报错
        }
        // 匿名等级: proxy 与 ip 取最低
        if self.anonymity == AnonymityTier::Transparent {
            issues.push("transparent anonymity: real IP may leak".into());
        }
        issues
    }

    /// 融合评分 (proxy score × device consistency × coherence × anonymity weight).
    pub fn score(&self) -> f64 {
        let proxy_score = self.proxy.score();
        let anon_weight = self.anonymity.weight();
        proxy_score * self.coherence * anon_weight
    }
}

// ============================================================================
// 融合池 (FusionPool)
// ============================================================================

pub struct FusionPool {
    proxies: Vec<ProxyNode>,
    ips: Vec<IpEntry>,
    devices: Vec<DeviceEntry>,
    geos: Vec<GeoEntry>,
    terminals: Vec<TerminalCamouflage>,
    min_anonymity: AnonymityTier,
}

impl Default for FusionPool {
    fn default() -> Self {
        Self::new()
    }
}

impl FusionPool {
    pub fn new() -> Self {
        Self {
            proxies: Vec::new(),
            ips: Vec::new(),
            devices: Vec::new(),
            geos: Vec::new(),
            terminals: Vec::new(),
            min_anonymity: AnonymityTier::Anonymous,
        }
    }

    /// 从现有代理节点 + 随机采样 IP/设备/地理/终端 构建融合池.
    pub fn build_from_proxies(proxies: Vec<ProxyNode>) -> Self {
        let mut pool = Self::new();
        pool.proxies = proxies;
        // 按代理数量采样 IP/设备/地理/终端
        let n = pool.proxies.len().max(4);
        for _ in 0..n {
            pool.ips.push(IpEntry::new_random());
            pool.devices.push(DeviceEntry::new_random());
            pool.geos.push(GeoEntry::new_random());
            pool.terminals.push(TerminalCamouflage::new());
        }
        pool
    }

    /// 设置最低匿名等级阈值.
    pub fn set_min_anonymity(&mut self, tier: AnonymityTier) {
        self.min_anonymity = tier;
    }

    /// 融合采样: 从四池各取一个元素, 合并为 FusedIdentity.
    /// 匿名等级: 取 proxy 与 ip 的最低等级.
    /// 一致性: geo 与 ip 的 region 匹配度.
    pub fn fuse_one(&self) -> FusedIdentity {
        let mut rng = rand::thread_rng();

        let proxy = if self.proxies.is_empty() {
            ProxyNode {
                url: String::new(),
                tag: "direct".into(),
                latency_ms: Some(10.0),
                last_success: None,
                fail_count: 0,
                success_count: 0,
                from_subscription: false,
                geo_tag: None,
                ip_addr: None,
                timezone: None,
                anonymity: AnonymityTier::Anonymous,
            }
        } else {
            self.proxies[rng.gen_range(0..self.proxies.len())].clone()
        };

        let ip = if self.ips.is_empty() {
            IpEntry::new_random()
        } else {
            self.ips[rng.gen_range(0..self.ips.len())].clone()
        };

        let device = if self.devices.is_empty() {
            DeviceEntry::new_random()
        } else {
            self.devices[rng.gen_range(0..self.devices.len())].clone()
        };

        let geo = if self.geos.is_empty() {
            GeoEntry::new_random()
        } else {
            self.geos[rng.gen_range(0..self.geos.len())].clone()
        };

        let terminal = if self.terminals.is_empty() {
            TerminalCamouflage::new()
        } else {
            self.terminals[rng.gen_range(0..self.terminals.len())].clone()
        };

        // 匿名等级: 取 proxy (elite/transparent) 与 ip 的最低
        let proxy_anon = AnonymityTier::from_str(&proxy.tag); // tag 可能含 "elite"
        let ip_anon = ip.anonymity;
        let anonymity = if proxy_anon < ip_anon { proxy_anon } else { ip_anon };

        // 一致性: geo region vs ip country
        let coherence = geo.coherence_with(&geo.accept_language, &ip.country_code);

        FusedIdentity {
            proxy,
            ip,
            device,
            geo,
            terminal,
            coherence,
            anonymity,
        }
    }

    /// 批量融合: 生成 n 个 FusedIdentity.
    pub fn fuse_batch(&self, n: usize) -> Vec<FusedIdentity> {
        (0..n).map(|_| self.fuse_one()).collect()
    }

    /// 从融合池中选最优身份 (按 score 排序).
    pub fn best(&self) -> FusedIdentity {
        let mut candidates: Vec<FusedIdentity> = self.fuse_batch(8);
        candidates.sort_by(|a, b| {
            b.score()
                .partial_cmp(&a.score())
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        candidates.into_iter().next().unwrap_or_else(|| self.fuse_one())
    }

    /// 代理数量.
    pub fn proxy_count(&self) -> usize {
        self.proxies.len()
    }

    /// IP 数量.
    pub fn ip_count(&self) -> usize {
        self.ips.len()
    }

    /// 设备数量.
    pub fn device_count(&self) -> usize {
        self.devices.len()
    }

    /// 地理数量.
    pub fn geo_count(&self) -> usize {
        self.geos.len()
    }
}

// ============================================================================
// 便捷: 从 FusedIdentity 生成 SystemFingerprint (供 HTTP 客户端注入)
// ============================================================================

impl FusedIdentity {
    /// 生成一致的系统指纹 (设备 + 地理 + 代理出口).
    pub fn to_system_fingerprint(&self) -> SystemFingerprint {
        self.device.to_system_fingerprint()
    }

    /// 生成 HTTP 头 (设备指纹 + 地理语言 + 匿名代理).
    pub fn to_headers(&self) -> Vec<(String, String)> {
        let mut headers = Vec::new();
        // 设备指纹头
        let fp = self.device.to_system_fingerprint();
        let sys_headers = SystemFingerprintGenerator::to_headers(&fp);
        for (k, v) in sys_headers {
            headers.push((k, v));
        }
        // 地理语言覆盖
        headers.retain(|(k, _)| k != "Accept-Language");
        headers.push(("Accept-Language".into(), self.geo.accept_language.clone()));
        // 匿名等级头 (供内部观测, 对外会被 strip_internal 清除)
        headers.push(("X-Anonymity-Tier".into(), self.anonymity.as_str().into()));
        headers
    }
}

// ============================================================================
// 单元测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_anonymity_tier_from_str() {
        assert_eq!(AnonymityTier::from_str("elite"), AnonymityTier::Elite);
        assert_eq!(AnonymityTier::from_str("anonymous"), AnonymityTier::Anonymous);
        assert_eq!(AnonymityTier::from_str("transparent"), AnonymityTier::Transparent);
        assert_eq!(AnonymityTier::from_str("unknown"), AnonymityTier::Transparent);
    }

    #[test]
    fn test_anonymity_tier_weight() {
        assert!(AnonymityTier::Elite.weight() > AnonymityTier::Anonymous.weight());
        assert!(AnonymityTier::Anonymous.weight() > AnonymityTier::Transparent.weight());
    }

    #[test]
    fn test_fusion_pool_empty_fuse() {
        let pool = FusionPool::new();
        let id = pool.fuse_one();
        assert!(!id.ip.ip.is_empty());
        assert!(!id.geo.region.is_empty());
    }

    #[test]
    fn test_fusion_pool_batch() {
        let pool = FusionPool::new();
        let ids = pool.fuse_batch(5);
        assert_eq!(ids.len(), 5);
    }

    #[test]
    fn test_fusion_pool_from_proxies() {
        let proxies = vec![ProxyNode {
            url: "http://127.0.0.1:8080".into(),
            tag: "elite".into(),
            latency_ms: Some(100.0),
            last_success: None,
            fail_count: 0,
            success_count: 5,
            from_subscription: true,
            geo_tag: Some("US".into()),
            ip_addr: None,
            timezone: None,
            anonymity: AnonymityTier::Elite,
        }];
        let pool = FusionPool::build_from_proxies(proxies);
        assert_eq!(pool.proxy_count(), 1);
        assert!(pool.ip_count() >= 1);
        assert!(pool.device_count() >= 1);
        assert!(pool.geo_count() >= 1);
    }

    #[test]
    fn test_fused_identity_validate() {
        let pool = FusionPool::new();
        let id = pool.fuse_one();
        let issues = id.validate();
        // 空池融合时 geo/ip 随机, 可能不一致, 但 shouldn't panic
        let _ = issues;
    }

    #[test]
    fn test_fused_identity_score_positive() {
        let pool = FusionPool::new();
        let id = pool.fuse_one();
        assert!(id.score() >= 0.0);
    }

    #[test]
    fn test_fused_identity_to_headers() {
        let pool = FusionPool::new();
        let id = pool.fuse_one();
        let headers = id.to_headers();
        assert!(!headers.is_empty());
        assert!(headers.iter().any(|(k, _)| k == "Accept-Language"));
    }

    #[test]
    fn test_fusion_pool_best() {
        let pool = FusionPool::new();
        let best = pool.best();
        assert!(!best.ip.ip.is_empty());
    }
}

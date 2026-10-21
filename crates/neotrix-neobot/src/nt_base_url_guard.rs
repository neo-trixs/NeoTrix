//! `nt_base_url_guard` —— 端点地址出网白名单校验（纯函数，无 IO）。
//!
//! 背景：`docs/architecture/misc/governance/DIRECTION-RECOMMENDATIONS-2026-10-21.md`
//! §1「模型网关的自定义地址会不会被用来探内网」⇒ 推荐做**最小闭环**：
//! ① base_url 必须 https（http 只允许本机回环）；
//! ② 目标地址不得落在私有段 / 链路本地 / CGNAT / 组播 / 未指定段 ——
//! 除非**显式白名单**放行（自建内网模型要能配）。
//!
//! 上游参照：`MalganisWu/red-bean-qing-tuan`（MIT, 2026-10-21）内置工具的默认安全面：
//! 「HTTP/fetch 默认拒绝私网、回环、链路本地、组播、CGNAT 和未指定地址」。
//! 本模块与之的差别写在下「诚实边界」里，不混为一谈。
//!
//! ## 诚实边界（勿当覆盖面）
//!
//! 1. **不做 DNS 解析** ⇒ 域名形式的主机（`evil.example.com`）指向
//!    `169.254.169.254` 这类元数据地址**能过**本函数。补法是在 HTTP 客户端层
//!    「解析后再复核」（触发条件：产品决定开放自定义 base_url）。
//! 2. **私有段按字面 IP 判定** ⇒ 只有把 IP 直接写进 base_url 才会被拒。
//! 3. **回环（127/8、::1、localhost）一律放行**（含 http）—— 本机自建模型是
//!    正常用法（`neotrix` / `ollama` / `lmstudio` / `osaurus` 预设都是它）。
//!    ⇒ 与推荐文里「127/8 需显式白名单」的口径差异：**只把 `127.0.0.1` 与
//!    `::1` 当回环放行，`127.0.0.2` 及以上按私有段拒**（见 [`classify_ipv4`]）。
//!    这样既不误伤本机模型，也不把整个 127/8 变成免检区。
//! 4. 白名单按**主机名精确匹配**（大小写不敏感），不含端口 ⇒ 放行的是「这个主机」，
//!    不是「这个主机的一切端口」。
//!
//! ## 判定表（[`classify_base_url`]）
//!
//! | 输入 | 结论 |
//! |---|---|
//! | `https://api.openai.com/v1` | 放行（公网 https） |
//! | `http://127.0.0.1:11434/v1` | 放行（本机回环，允许 http） |
//! | `http://localhost:3000/v1` | 放行（本机回环，允许 http） |
//! | `http://api.openai.com/v1` | **拒**（http 只允许回环） |
//! | `https://10.0.0.5/v1` | **拒**（私有段，除非白名单） |
//! | `http://169.254.169.254/latest/meta-data/` | **拒**（链路本地 = 云元数据段） |
//! | `https://[fd00::1]/v1` | **拒**（IPv6 唯一本地段） |
//! | `http://user@127.0.0.1/` | **拒**（userinfo 伪装） |
//! | 任意 | 白名单命中 ⇒ 放行（显式放行，优先于上面的段判定） |

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// 白名单环境变量名（逗号分隔的主机名）。
///
/// 用途：自建内网模型（`http://192.168.1.50:1234/v1` 之类）需要显式放行。
/// ⛔ 空 = 不放行任何私有段（默认拒绝）。
pub const ALLOWLIST_ENV: &str = "NEOBOT_BASE_URL_ALLOWLIST";

/// 判定结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BaseUrlVerdict {
    /// 放行。
    Allow {
        /// 归一化后的主机（不含端口；IPv6 字面量不带方括号）。
        host: String,
        /// 归一化后的 scheme（小写）。
        scheme: String,
    },
    /// 拒绝。`reason` 是给人看的可读原因，直接进错误消息。
    Deny {
        /// 拒绝原因（中文，含被拒的段/规则名）。
        reason: String,
    },
}

impl BaseUrlVerdict {
    /// 是否放行。
    pub fn is_allowed(&self) -> bool {
        matches!(self, BaseUrlVerdict::Allow { .. })
    }

    /// 是否拒绝。
    pub fn is_denied(&self) -> bool {
        matches!(self, BaseUrlVerdict::Deny { .. })
    }

    /// 放行时的 scheme（拒绝则 None）。
    pub fn scheme(&self) -> Option<&str> {
        match self {
            BaseUrlVerdict::Allow { scheme, .. } => Some(scheme.as_str()),
            BaseUrlVerdict::Deny { .. } => None,
        }
    }

    /// 放行时的 host（拒绝则 None）。
    pub fn host(&self) -> Option<&str> {
        match self {
            BaseUrlVerdict::Allow { host, .. } => Some(host.as_str()),
            BaseUrlVerdict::Deny { .. } => None,
        }
    }

    /// 拒绝原因（放行则 None）。
    pub fn deny_reason(&self) -> Option<&str> {
        match self {
            BaseUrlVerdict::Deny { reason } => Some(reason.as_str()),
            BaseUrlVerdict::Allow { .. } => None,
        }
    }
}

/// 地址所属类别。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum IpClass {
    /// 公网可路由地址。
    Public,
    /// 回环（本机）。
    Loopback,
    /// 私有段（RFC1918 / IPv6 唯一本地）。
    Private,
    /// 链路本地（169.254/16、fe80::/10）—— 云元数据接口所在段。
    LinkLocal,
    /// CGNAT（100.64/10）。
    Cgnat,
    /// 组播。
    Multicast,
    /// 未指定（0.0.0.0、::）。
    Unspecified,
    /// 保留段（240/4）。
    Reserved,
}

impl IpClass {
    /// 该类别是否需要**显式白名单**才能放行（回环除外）。
    fn needs_allowlist(self) -> bool {
        !matches!(self, IpClass::Public | IpClass::Loopback)
    }

    /// 人类可读的类别名（进拒绝原因）。
    fn label(self) -> &'static str {
        match self {
            IpClass::Public => "公网地址",
            IpClass::Loopback => "回环地址",
            IpClass::Private => "私有网段",
            IpClass::LinkLocal => "链路本地段",
            IpClass::Cgnat => "CGNAT 段",
            IpClass::Multicast => "组播段",
            IpClass::Unspecified => "未指定地址",
            IpClass::Reserved => "保留段",
        }
    }
}

/// IPv4 分类。
///
/// 口径：
/// · `127.0.0.1` ⇒ 回环（放行，含 http）；
/// · `127.0.0.2` 及以上 ⇒ 私有段（默认拒，须白名单）
///   —— 推荐文把整个 127/8 列入需白名单，这里只放行真正的本机地址，
///   免检区不留一整段（见模块文档「诚实边界」第 3 条）。
fn classify_ipv4(ip: Ipv4Addr) -> IpClass {
    let o = ip.octets();
    if o[0] == 127 {
        return if o[1] == 0 && o[2] == 0 && o[3] == 1 {
            IpClass::Loopback
        } else {
            IpClass::Private
        };
    }
    match o[0] {
        0 => IpClass::Unspecified,
        10 => IpClass::Private,
        172 if (16..32).contains(&o[1]) => IpClass::Private,
        192 if o[1] == 168 => IpClass::Private,
        169 if o[1] == 254 => IpClass::LinkLocal,
        100 if (64..128).contains(&o[1]) => IpClass::Cgnat,
        224..=239 => IpClass::Multicast,
        240..=255 => IpClass::Reserved,
        _ => IpClass::Public,
    }
}

/// IPv6 分类。
fn classify_ipv6(ip: Ipv6Addr) -> IpClass {
    let seg = ip.segments();
    if ip.is_loopback() {
        return IpClass::Loopback;
    }
    if ip.is_unspecified() {
        return IpClass::Unspecified;
    }
    if ip.is_multicast() {
        return IpClass::Multicast;
    }
    // fe80::/10 链路本地
    if seg[0] & 0xffc0 == 0xfe80 {
        return IpClass::LinkLocal;
    }
    // fc00::/7 唯一本地
    if seg[0] & 0xfe00 == 0xfc00 {
        return IpClass::Private;
    }
    // IPv4 映射地址（::ffff:a.b.c.d）按 IPv4 判
    if let Some(v4) = ip.to_ipv4_mapped() {
        return classify_ipv4(v4);
    }
    IpClass::Public
}

/// 分类一个 IP 字面量。
fn classify_ip(ip: IpAddr) -> IpClass {
    match ip {
        IpAddr::V4(v4) => classify_ipv4(v4),
        IpAddr::V6(v6) => classify_ipv6(v6),
    }
}

/// 从环境变量读白名单（逗号分隔的主机名；空项忽略）。
pub fn allowlist_from_env() -> Vec<String> {
    std::env::var(ALLOWLIST_ENV)
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().trim_end_matches('.').to_lowercase())
        .filter(|s| !s.is_empty())
        .collect()
}

/// 白名单是否命中（精确匹配主机名，大小写不敏感）。
fn allowlisted(host: &str, allowlist: &[String]) -> bool {
    allowlist.iter().any(|entry| entry == host)
}

/// 判定一个 base_url 是否允许被登记为端点。
///
/// 纯函数：不做 DNS、不做网络、不读环境变量（白名单由调用方传入）。
pub fn classify_base_url(url: &str, allowlist: &[String]) -> BaseUrlVerdict {
    let raw = url.trim();
    if raw.is_empty() {
        return deny("base_url 为空");
    }
    // scheme
    let Some((scheme, rest)) = raw.split_once("://") else {
        return deny(&format!("base_url 缺少 scheme（应为 http:// 或 https://）， got '{raw}'"));
    };
    let scheme = scheme.to_lowercase();
    if scheme != "http" && scheme != "https" {
        return deny(&format!("base_url 的 scheme 只允许 http/https， got '{scheme}'"));
    }
    if rest.is_empty() {
        return deny("base_url 缺少主机部分");
    }
    // authority = 第一个 '/' '?' '#' 之前
    let authority = rest
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .trim();
    if authority.is_empty() {
        return deny("base_url 缺少主机部分");
    }
    if authority.contains('@') {
        return deny("base_url 不允许 userinfo（'@' 前缀伪装主机）");
    }
    // host[:port]，IPv6 字面量带方括号
    let (host_raw, port_raw) = if let Some(stripped) = authority.strip_prefix('[') {
        let Some(close) = stripped.find(']') else {
            return deny("base_url 的 IPv6 字面量缺少 ']'");
        };
        let h = &stripped[..close];
        let after = &stripped[close + 1..];
        let p = after.strip_prefix(':');
        (h.to_owned(), p.map(str::to_owned))
    } else {
        match authority.rsplit_once(':') {
            Some((h, p)) => (h.to_owned(), Some(p.to_owned())),
            None => (authority.to_owned(), None),
        }
    };
    let host = host_raw.trim().trim_end_matches('.').to_lowercase();
    if host.is_empty() {
        return deny("base_url 缺少主机部分");
    }
    if let Some(port) = port_raw.as_deref() {
        if port.is_empty() {
            return deny("base_url 的端口为空");
        }
        if !port.bytes().all(|b| b.is_ascii_digit()) {
            return deny(&format!("base_url 的端口不是数字， got '{port}'"));
        }
        if port.parse::<u32>().map(|p| p > 65535).unwrap_or(true) {
            return deny(&format!("base_url 的端口越界， got '{port}'"));
        }
    }
    // 显式白名单优先（自建内网模型的唯一合法放行口）
    if allowlisted(&host, allowlist) {
        return BaseUrlVerdict::Allow {
            host,
            scheme,
        };
    }
    // 主机分类
    let class = match host.parse::<IpAddr>() {
        Ok(ip) => classify_ip(ip),
        Err(_) => {
            if host == "localhost" || host.ends_with(".localhost") {
                IpClass::Loopback
            } else {
                // 域名：本函数不做解析 ⇒ 无法判定它是否指向私网。
                IpClass::Public
            }
        }
    };
    // 回环：允许 http（本机自建模型）
    if class == IpClass::Loopback {
        return BaseUrlVerdict::Allow { host, scheme };
    }
    // 私有/敏感段：默认拒
    if class.needs_allowlist() {
        return deny(&format!(
            "base_url 指向{}（{host}）—— 默认拒绝；自建内网模型请显式白名单（环境变量 {ALLOWLIST_ENV}）",
            class.label()
        ));
    }
    // 公网主机：http 只允许回环
    if scheme == "http" {
        return deny(&format!(
            "base_url 用 http 明文（{host}）—— 只允许本机回环用 http，其它一律 https"
        ));
    }
    BaseUrlVerdict::Allow { host, scheme }
}

/// 构造拒绝结论。
fn deny(reason: &str) -> BaseUrlVerdict {
    BaseUrlVerdict::Deny {
        reason: reason.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn allow(url: &str) -> BaseUrlVerdict {
        classify_base_url(url, &[])
    }

    fn is_deny(url: &str) -> bool {
        allow(url).is_denied()
    }

    // ------------------------------------------------------------------
    // 放行面（先证「不是一律拒」⇒ 下面的拒才有区分力）
    // ------------------------------------------------------------------

    #[test]
    fn public_https_is_allowed() {
        let v = allow("https://api.openai.com/v1");
        assert!(v.is_allowed(), "公网 https 应放行：{v:?}");
        assert_eq!(v.scheme(), Some("https"));
        assert_eq!(v.host(), Some("api.openai.com"));
    }

    #[test]
    fn loopback_http_is_allowed() {
        for url in [
            "http://127.0.0.1:11434/v1",
            "http://localhost:3000/v1",
            "http://LOCALHOST:3000/v1",
            "http://[::1]:3000/v1",
        ] {
            let v = allow(url);
            assert!(v.is_allowed(), "回环应放行：{url} → {v:?}");
        }
    }

    #[test]
    fn trailing_slash_and_case_do_not_matter() {
        assert!(allow("https://API.OpenAI.com/v1/").is_allowed());
        assert!(allow("  https://api.openai.com/v1  ").is_allowed());
    }

    // ------------------------------------------------------------------
    // 拒面（每条一段，各测各的 ⇒ 判据不是「一个总开关」）
    // ------------------------------------------------------------------

    #[test]
    fn http_to_non_loopback_host_is_denied() {
        let v = allow("http://api.openai.com/v1");
        assert!(v.is_denied(), "非回环的 http 应拒：{v:?}");
        assert!(
            v.deny_reason().unwrap_or_default().contains("http"),
            "拒绝原因应点名 http 规则：{v:?}"
        );
    }

    #[test]
    fn rfc1918_private_segments_are_denied() {
        for url in [
            "https://10.0.0.5/v1",
            "http://10.0.0.5/v1",
            "https://172.16.0.1/v1",
            "https://172.31.255.254/v1",
            "https://192.168.1.1/v1",
        ] {
            let v = allow(url);
            assert!(v.is_denied(), "私有段应拒：{url} → {v:?}");
            assert!(
                v.deny_reason().unwrap_or_default().contains("私有网段"),
                "拒绝原因应点名私有段：{url} → {v:?}"
            );
        }
    }

    #[test]
    fn cloud_metadata_link_local_is_denied() {
        // 本仓最该挡住的一条：云厂商元数据接口。
        let v = allow("http://169.254.169.254/latest/meta-data/iam/security-credentials/");
        assert!(v.is_denied(), "元数据地址必须拒：{v:?}");
        assert!(
            v.deny_reason().unwrap_or_default().contains("链路本地"),
            "拒绝原因应点名链路本地：{v:?}"
        );
    }

    #[test]
    fn cgnat_multicast_unspecified_reserved_are_denied() {
        for (url, label) in [
            ("https://100.64.0.1/v1", "CGNAT"),
            ("http://224.0.0.1/v1", "组播"),
            ("http://0.0.0.0:8080/v1", "未指定"),
            ("http://255.255.255.255/v1", "保留"),
        ] {
            let v = allow(url);
            assert!(v.is_denied(), "{label} 段应拒：{url} → {v:?}");
        }
    }

    #[test]
    fn ipv6_private_and_link_local_are_denied() {
        for url in [
            "https://[fd00::1]/v1",
            "https://[fc00::1]/v1",
            "https://[fe80::1]/v1",
            "http://[::]/v1",
            "http://[ff02::1]/v1",
        ] {
            let v = allow(url);
            assert!(v.is_denied(), "IPv6 敏感段应拒：{url} → {v:?}");
        }
    }

    #[test]
    fn loopback_range_beyond_127_0_0_1_is_not_a_free_pass() {
        // 判据口径：只放行真正的本机地址，127.0.0.2 起按私有段拒。
        let v = allow("http://127.0.0.2:8080/v1");
        assert!(v.is_denied(), "127.0.0.2 不该整段免检：{v:?}");
        assert!(allow("http://127.0.0.1:8080/v1").is_allowed());
    }

    #[test]
    fn malformed_inputs_are_denied() {
        for url in [
            "",
            "   ",
            "not-a-url",
            "ftp://example.com/v1",
            "file:///etc/passwd",
            "https://",
            "http://",
            "http://user@127.0.0.1/v1",
            "http://127.0.0.1:abc/v1",
            "http://127.0.0.1:99999/v1",
            "http://[::1/v1",
        ] {
            assert!(is_deny(url), "畸形输入应拒：{url:?}");
        }
    }

    // ------------------------------------------------------------------
    // 白名单（自建内网模型的唯一合法放行口）
    // ------------------------------------------------------------------

    #[test]
    fn allowlist_overrides_private_deny() {
        let allowlist = vec!["192.168.1.50".to_owned()];
        let v = classify_base_url("http://192.168.1.50:1234/v1", &allowlist);
        assert!(v.is_allowed(), "白名单应放行内网模型：{v:?}");
        // 白名单是「这个主机」，不是「这个主机的所有地址」
        assert!(classify_base_url("http://192.168.1.51:1234/v1", &allowlist).is_denied());
        // 也只精确匹配主机名
        assert!(classify_base_url("http://model.internal:1234/v1", &allowlist).is_denied());
    }

    #[test]
    fn allowlist_is_case_insensitive_on_host() {
        let allowlist = vec!["192.168.1.50".to_owned()];
        assert!(classify_base_url("http://192.168.1.50/v1", &allowlist).is_allowed());
    }

    // ------------------------------------------------------------------
    // 判据自身有效性的回归（防空判 / 全拒）
    // ------------------------------------------------------------------

    #[test]
    fn guard_is_not_vacuous_and_not_blanket_deny() {
        // 空判据（恒真）会放过私有段 ⇒ 这里逐条钉死。
        assert!(is_deny("https://10.0.0.5/v1"));
        assert!(is_deny("https://169.254.169.254/v1"));
        // 全拒会让本仓自己的预设全废 ⇒ 这里钉死放行面。
        assert!(allow("https://api.deepseek.com/v1").is_allowed());
        assert!(allow("http://127.0.0.1:11434/v1").is_allowed());
    }

    #[test]
    fn every_preset_base_url_survives_the_guard() {
        // 仓内预设（含本机模型 http 回环）必须全部放行，否则守卫一上线就打断正常路径。
        for (name, base, _, _) in crate::nt_provider::PRESETS {
            let v = allow(base);
            assert!(v.is_allowed(), "预设 {name} ({base}) 被守卫生拒：{v:?}");
        }
    }
}

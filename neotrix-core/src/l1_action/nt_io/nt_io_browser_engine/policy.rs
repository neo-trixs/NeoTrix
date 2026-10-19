//! policy — 从 `nt_io_browser_engine.rs` 拆分 (行为零变更).
//! 原文逐行搬运, 仅补可见性/导入。


use super::types::BrowserAction;

/// SSRF 拒绝判定（纯函数）：回环/私网/元数据/空主机一律拒绝
pub(crate) fn ssrf_refused(host: &str) -> bool {
    let h = host.trim().trim_matches(['[', ']']).to_lowercase();
    let h = h.strip_suffix('.').unwrap_or(&h);
    if h.is_empty() || h == "localhost" || h == "0.0.0.0" || h == "::1" {
        return true;
    }
    if h.ends_with(".localhost") || h.ends_with(".internal") || h.ends_with(".local") {
        return true;
    }
    // IPv4 私网段（点分 / inet_aton 短写 / 十进制整数 / 0x 十六进制 —— 浏览器对
    // 这些写法都可能按 IPv4 连接：http://2130706433/ 即 127.0.0.1，P3 补）
    if ssrf_refused_v4(h) {
        return true;
    }
    // P3：IPv4-mapped IPv6（::ffff:127.0.0.1 / ::ffff:7f00:1）—— 浏览器按 IPv4
    // 连接，字面量检查原先不认 ⇒ 归一化后按 IPv4 规则复核。
    if let Some(tail) = h.strip_prefix("::ffff:") {
        if ssrf_refused_v4(tail) {
            return true;
        }
        if let Some(oct) = mapped_v6_octets(tail) {
            if ssrf_refused_octets(oct) {
                return true;
            }
        }
    }
    // IPv6 回环/未指定/链路本地/唯一本地
    if h == "::1" || h == "::" {
        return true;
    }
    let hl = h.to_lowercase();
    if hl.starts_with("fe80:") || hl.starts_with("fc") || hl.starts_with("fd") {
        return true;
    }
    false
}

/// IPv4 私网判定（三种字面量写法；非 IPv4 形态返回 false）。
fn ssrf_refused_v4(h: &str) -> bool {
    let h = h.trim();
    if h.is_empty() {
        return false;
    }
    let parts: Vec<&str> = h.split('.').collect();
    match inet_aton_octets(&parts) {
        Some(o) => ssrf_refused_octets(o),
        None => false,
    }
}

/// 私网/回环/元数据 IPv4 八位组判定（字面量与 DNS 解析结果共用单一判据）。
fn ssrf_refused_octets(o: [u8; 4]) -> bool {
    o[0] == 127
        || o[0] == 10
        || (o[0] == 172 && (16..=31).contains(&o[1]))
        || (o[0] == 192 && o[1] == 168)
        || (o[0] == 169 && o[1] == 254)
        || o == [0, 0, 0, 0]
}

/// inet_aton 风格解析：`2130706433` / `0x7f000001` / `127.1` / `0x7f.0.0.1`。
/// ⚠️ 前导 0 按十进制而非八进制解释（Chrome 用八进制）⇒ 可能**过度拒绝**
/// 少数公网写法（安全方向，接受）。
fn inet_aton_octets(parts: &[&str]) -> Option<[u8; 4]> {
    if parts.is_empty() || parts.len() > 4 {
        return None;
    }
    let mut vals = [0u64; 4];
    for (i, p) in parts.iter().enumerate() {
        if p.is_empty() {
            return None;
        }
        let v = if let Some(hex) = p.strip_prefix("0x") {
            u64::from_str_radix(hex, 16).ok()?
        } else {
            p.parse::<u64>().ok()?
        };
        vals[i] = v;
    }
    let n = match parts.len() {
        4 => (vals[0] << 24) | (vals[1] << 16) | (vals[2] << 8) | vals[3],
        3 => (vals[0] << 24) | (vals[1] << 16) | vals[2],
        2 => (vals[0] << 24) | vals[1],
        1 => vals[0],
        _ => return None,
    };
    if n > 0xffff_ffff {
        return None;
    }
    Some((n as u32).to_be_bytes())
}

/// `::ffff:7f00:1` 形式的两段 u16 → IPv4 八位组（点分形式走 `ssrf_refused_v4`）。
fn mapped_v6_octets(tail: &str) -> Option<[u8; 4]> {
    let mut it = tail.split(':');
    let a = u16::from_str_radix(it.next()?, 16).ok()?;
    let b = u16::from_str_radix(it.next()?, 16).ok()?;
    if it.next().is_some() {
        return None;
    }
    Some([(a >> 8) as u8, (a & 0xff) as u8, (b >> 8) as u8, (b & 0xff) as u8])
}

/// DNS 解析结果的私网判定（咽喉点用；含 IPv4-mapped IPv6 归一化）。
pub(crate) fn is_private_ip(ip: std::net::IpAddr) -> bool {
    match ip {
        std::net::IpAddr::V4(v4) => ssrf_refused_octets(v4.octets()),
        std::net::IpAddr::V6(v6) => {
            if let Some(v4) = v6.to_ipv4_mapped() {
                return ssrf_refused_octets(v4.octets());
            }
            let s = v6.segments()[0];
            v6.is_loopback()
                || v6.is_unspecified()
                || (s & 0xffc0) == 0xfe80
                || (s & 0xfe00) == 0xfc00
        }
    }
}

/// allowlist 判定（精确或后缀匹配，大小写不敏感）
pub(crate) fn domain_allowed(host: &str, allowlist: &[String]) -> bool {
    let h = host.trim().trim_end_matches('.').to_lowercase();
    allowlist.iter().any(|entry| {
        let e = entry.trim().trim_end_matches('.').to_lowercase();
        !e.is_empty() && (h == e || h.ends_with(&format!(".{e}")))
    })
}

/// Retry-After 解析（仅秒数；HTTP 日期不算，默认 60s；上限 300s）
pub(crate) fn parse_retry_after_secs(headers: &reqwest::header::HeaderMap) -> u64 {
    headers
        .get(reqwest::header::RETRY_AFTER)
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.trim().parse::<u64>().ok())
        .unwrap_or(60)
        .min(300)
}

/// 审计事件（无正文：只留路由类元数据，secrets 永不进审计）
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct AuditEvent {
    pub ts_ms: u64,
    pub session_id: String,
    pub action_kind: String,
    pub url: String,
    pub success: bool,
    pub duration_ms: u64,
    pub error_kind: Option<String>,
}

pub(crate) fn action_kind(action: &BrowserAction) -> &'static str {
    match action {
        BrowserAction::Navigate { .. } => "navigate",
        BrowserAction::Click { .. } => "click",
        BrowserAction::Type { .. } => "type",
        BrowserAction::Screenshot => "screenshot",
        BrowserAction::GetContent => "get_content",
        BrowserAction::Scroll { .. } => "scroll",
        BrowserAction::FillField { .. } => "fill",
        BrowserAction::SelectOption { .. } => "select",
        BrowserAction::Check { .. } => "check",
        BrowserAction::Uncheck { .. } => "uncheck",
        BrowserAction::Press { .. } => "press",
        BrowserAction::GetText { .. } => "gettext",
        BrowserAction::PrintPdf => "pdf",
        BrowserAction::SubmitForm { .. } => "submit",
        BrowserAction::WaitForElement { .. } => "wait",
        BrowserAction::Sleep { .. } => "sleep",
        BrowserAction::ExecuteJs { .. } => "execjs",
        BrowserAction::GoBack => "back",
        BrowserAction::GoForward => "forward",
        BrowserAction::Reload => "reload",
        BrowserAction::CloseTab => "closetab",
        BrowserAction::NewTab { .. } => "newtab",
        BrowserAction::SwitchTab { .. } => "switchtab",
        BrowserAction::SaveState { .. } => "save",
        BrowserAction::LoadState { .. } => "load",
        BrowserAction::Download { .. } => "download",
        BrowserAction::Upload { .. } => "upload",
    }
}

// ============================================================================
// 礼貌爬取（P1）：站点限速 + robots.txt（TTL 缓存，失败放行）
// ============================================================================

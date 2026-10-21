//! `nt_redirect_guard` —— 出网重定向的逐跳复核（纯函数，无 IO）。
//!
//! 背景：HTTP 客户端默认跟随重定向（ureq 默认最多 5 跳）⇒ 「登记时合法的
//! 地址」可以把请求一路带到私网 / 云元数据地址（`169.254.169.254`）。
//! 本模块把「跟不跟下一跳」拆成纯函数：给定当前地址、`Location`、已跳次数
//! 与出网白名单 ⇒ 给出「跟这一跳 / 停下报错」的裁决。
//! 地址段判定复用 [`crate::nt_base_url_guard::classify_base_url`]（同一份判据，
//! 不复制第二套）。
//!
//! ## 语义
//!
//! - 跟随的 3xx 只限 `301 / 302 / 303 / 307 / 308`；其余 3xx 不跟随，
//!   响应原样交给调用方。
//! - 相对 `Location` 按 RFC 3986 的常用子集拼到当前地址上（绝对路径、相对
//!   路径、协议相对地址、只带查询串）。
//! - 每一跳的目标都要过一遍 `classify_base_url`；被拒 ⇒ 立即停（错误串只带
//!   守卫原因与目标主机名，不带凭据 / 请求头）。
//! - 跳数上限 [`MAX_REDIRECTS`]，超限即停。
//!
//! ## 诚实边界
//!
//! 1. **不做 DNS 解析** ⇒ 域名形式的目标（`evil.example.com` 解析到私网）
//!    仍能过；补法在 HTTP 客户端层「解析后再复核」。
//! 2. **相对地址拼接是 RFC 3986 的子集**（不处理 `;` 参数、不做百分号
//!    规范化、不做 IDNA）。
//! 3. 只判「能不能跟」，不判「该不该跟」（跨主机跳转是否合理由调用方决定；
//!    调用方还要决定重定向时要不要继续带凭据）。

use crate::nt_base_url_guard::{classify_base_url, BaseUrlVerdict};

/// 最大跟随跳数（与 ureq 的默认上限同量级）。
pub const MAX_REDIRECTS: u32 = 5;

/// 一次重定向的裁决。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RedirectDecision {
    /// 目标过了出网复核，可以跟这一跳。
    Follow {
        /// 复核通过的目标地址（绝对地址）。
        url: String,
        /// 跟完这一跳之后的累计跳数（从 1 开始）。
        hop: u32,
    },
    /// 停下并报错（`reason` 可直接进错误消息，不含凭据）。
    Stop { reason: String },
}

impl RedirectDecision {
    /// 是否可以跟下一跳。
    pub fn is_follow(&self) -> bool {
        matches!(self, RedirectDecision::Follow { .. })
    }

    /// 是否停下报错。
    pub fn is_stop(&self) -> bool {
        matches!(self, RedirectDecision::Stop { .. })
    }

    /// 可以跟时的目标地址（停下则 None）。
    pub fn follow_url(&self) -> Option<&str> {
        match self {
            RedirectDecision::Follow { url, .. } => Some(url.as_str()),
            RedirectDecision::Stop { .. } => None,
        }
    }

    /// 停下时的原因（可以跟则 None）。
    pub fn stop_reason(&self) -> Option<&str> {
        match self {
            RedirectDecision::Stop { reason } => Some(reason.as_str()),
            RedirectDecision::Follow { .. } => None,
        }
    }
}

/// 该状态码是不是要跟随的重定向。
///
/// 只认 `301 / 302 / 303 / 307 / 308`：`304 Not Modified` 之类带 3xx 但没有
/// 「换个地址」语义的状态不跟随（跟随与否由状态码决定，不由「有没有
/// `Location` 头」决定 ⇒ 判据唯一）。
pub fn is_followable_status(status: u16) -> bool {
    matches!(status, 301 | 302 | 303 | 307 | 308)
}

/// 裁决：给定当前地址、`Location`、已跳次数 ⇒ 跟下一跳还是停下报错。
///
/// `hop` 是**已经跟过**的跳数（第一次遇到重定向时为 0）。跟完一跳后返回值里
/// 的 `hop` 是 `hop + 1`。
pub fn decide_redirect(
    current: &str,
    location: &str,
    hop: u32,
    allowlist: &[String],
) -> RedirectDecision {
    if hop >= MAX_REDIRECTS {
        return RedirectDecision::Stop {
            reason: format!("重定向跳数超限（上限 {MAX_REDIRECTS} 跳）"),
        };
    }
    let target = match resolve_location(current, location) {
        Ok(target) => target,
        Err(reason) => {
            return RedirectDecision::Stop {
                reason: format!("重定向目标无法解析：{reason}"),
            }
        }
    };
    match classify_base_url(&target, allowlist) {
        BaseUrlVerdict::Deny { reason } => RedirectDecision::Stop {
            reason: format!(
                "重定向目标被出网守卫拒绝（{}）：{reason}",
                host_label(&target)
            ),
        },
        BaseUrlVerdict::Allow { .. } => RedirectDecision::Follow {
            url: target,
            hop: hop + 1,
        },
    }
}

/// 把 `Location` 拼成绝对地址。
///
/// 绝对地址原样返回；相对地址按 RFC 3986 的常用子集拼到 `base` 上。
/// 返回 `Err` 时给出可读原因（不回显地址本身，避免把凭据带进错误串）。
pub fn resolve_location(base: &str, location: &str) -> Result<String, String> {
    let reference = location.trim();
    if reference.is_empty() {
        return Err("Location 为空".to_owned());
    }
    // 带 scheme 的引用按绝对地址处理（`file:` / `ftp:` 这类由出网守卫去拒）。
    if has_scheme(reference) {
        return Ok(reference.to_owned());
    }
    let parsed = parse_url(base).ok_or("当前地址不是绝对地址（缺 scheme）".to_owned())?;
    // 协议相对地址（`//host/path`）：沿用当前 scheme，换主机。
    if let Some(rest) = reference.strip_prefix("//") {
        return Ok(format!("{}://{rest}", parsed.scheme));
    }
    let (path_part, query_part, fragment_part) = split_reference(reference);
    let new_path = if path_part.is_empty() {
        // 只带查询串 / 只带片段：路径保持不变。
        parsed.path.clone()
    } else if path_part.starts_with('/') {
        remove_dot_segments(path_part)
    } else {
        remove_dot_segments(&merge_paths(&parsed.path, path_part))
    };
    // 引用自带查询串就用它；引用没有查询串但也没有路径 ⇒ 继承基准的查询串；
    // 引用换了路径 ⇒ 查询串清空（RFC 3986）。
    let new_query = match query_part {
        Some(query) => Some(query.to_owned()),
        None if path_part.is_empty() => parsed.query.clone(),
        None => None,
    };
    let mut out = format!("{}://{}{}", parsed.scheme, parsed.authority, new_path);
    if let Some(query) = new_query {
        out.push('?');
        out.push_str(&query);
    }
    if let Some(fragment) = fragment_part {
        out.push('#');
        out.push_str(fragment);
    }
    Ok(out)
}

/// 地址的安全标签（`scheme://host[:port]`）。
///
/// 去掉 userinfo / 查询串 / 片段 ⇒ 可以直接进错误消息，不会回显凭据。
pub fn host_label(url: &str) -> String {
    let Some(parsed) = parse_url(url) else {
        return "<无法解析的地址>".to_owned();
    };
    let authority = match parsed.authority.rsplit_once('@') {
        Some((_, host)) => host.to_owned(),
        None => parsed.authority.clone(),
    };
    if authority.is_empty() {
        return format!("{}://<无主机>", parsed.scheme);
    }
    format!("{}://{}", parsed.scheme, authority)
}

/// 拆开的地址。
struct ParsedUrl {
    scheme: String,
    authority: String,
    path: String,
    query: Option<String>,
}

/// 拆 `scheme://authority/path?query#fragment`（拆不出来返回 None）。
fn parse_url(url: &str) -> Option<ParsedUrl> {
    let (scheme, rest) = url.split_once("://")?;
    if scheme.is_empty() {
        return None;
    }
    let authority_end = rest
        .find(|c| c == '/' || c == '?' || c == '#')
        .unwrap_or(rest.len());
    let authority = rest[..authority_end].to_owned();
    let remainder = &rest[authority_end..];
    // 基准地址的片段不继承给引用（RFC 3986）。
    let path_and_query = remainder.split('#').next().unwrap_or(remainder);
    let (path, query) = match path_and_query.split_once('?') {
        Some((p, q)) => (p.to_owned(), Some(q.to_owned())),
        None => (path_and_query.to_owned(), None),
    };
    Some(ParsedUrl {
        scheme: scheme.to_lowercase(),
        authority,
        path,
        query,
    })
}

/// 引用是否自带 scheme（`https://x` / `mailto:x` / `file:///x`）。
fn has_scheme(reference: &str) -> bool {
    let Some(idx) = reference.find(':') else {
        return false;
    };
    if idx == 0 {
        return false;
    }
    // 冒号必须出现在路径分隔符之前，否则只是路径里的冒号。
    if reference[..idx].contains(['/', '?', '#']) {
        return false;
    }
    let candidate = &reference[..idx];
    let mut chars = candidate.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphabetic() {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '+' || c == '-' || c == '.')
}

/// 拆引用成 `(路径, 查询串, 片段)`。
fn split_reference(reference: &str) -> (&str, Option<&str>, Option<&str>) {
    let (head, fragment) = match reference.split_once('#') {
        Some((head, frag)) => (head, Some(frag)),
        None => (reference, None),
    };
    let (path, query) = match head.split_once('?') {
        Some((p, q)) => (p, Some(q)),
        None => (head, None),
    };
    (path, query, fragment)
}

/// 相对路径与基准路径合并（RFC 3986 的 merge 步骤）。
fn merge_paths(base_path: &str, reference: &str) -> String {
    if base_path.is_empty() {
        return format!("/{reference}");
    }
    match base_path.rfind('/') {
        Some(idx) => format!("{}{}", &base_path[..=idx], reference),
        None => format!("/{reference}"),
    }
}

/// 去掉路径里的 `.` / `..` 段（RFC 3986 的 remove_dot_segments 简化版）。
fn remove_dot_segments(path: &str) -> String {
    let absolute = path.starts_with('/');
    let mut stack: Vec<&str> = Vec::new();
    let mut trailing_slash = false;
    let mut first = true;
    for segment in path.split('/') {
        if first {
            first = false;
            // 开头的 "/" 单独处理，不进段栈。
            if absolute && segment.is_empty() {
                continue;
            }
        }
        match segment {
            "." => trailing_slash = true,
            ".." => {
                stack.pop();
                trailing_slash = true;
            }
            other => {
                stack.push(other);
                trailing_slash = false;
            }
        }
    }
    let mut out = String::new();
    if absolute {
        out.push('/');
    }
    out.push_str(&stack.join("/"));
    if trailing_slash && !out.ends_with('/') {
        out.push('/');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn empty_allowlist() -> Vec<String> {
        Vec::new()
    }

    // ------------------------------------------------------------------
    // ① 私网 / 元数据目标 ⇒ 拒绝，且不给出可跟的地址
    // ------------------------------------------------------------------

    #[test]
    fn private_and_metadata_targets_are_refused() {
        for location in [
            "http://169.254.169.254/latest/meta-data/",
            "https://10.0.0.5/v1",
            "https://172.16.0.1/v1",
            "https://192.168.1.1/v1",
            "https://[fd00::1]/v1",
            "https://[fe80::1]/v1",
            "https://100.64.0.1/v1",
            "http://127.0.0.2:8080/v1",
            "//169.254.169.254/latest/meta-data/",
        ] {
            let decision =
                decide_redirect("https://api.openai.com/v1", location, 0, &empty_allowlist());
            assert!(
                decision.is_stop(),
                "私网 / 元数据目标必须停：{location} → {decision:?}"
            );
            assert!(
                decision.follow_url().is_none(),
                "被拒的目标不该给出可跟地址：{location}"
            );
        }
    }

    #[test]
    fn metadata_target_reason_names_the_segment() {
        let decision = decide_redirect(
            "https://api.openai.com/v1",
            "http://169.254.169.254/latest/meta-data/",
            0,
            &empty_allowlist(),
        );
        let reason = decision.stop_reason().unwrap_or_default();
        assert!(
            reason.contains("链路本地"),
            "拒绝原因应点名链路本地段：{reason}"
        );
        assert!(
            reason.contains("出网守卫"),
            "拒绝原因应点名出网守卫：{reason}"
        );
    }

    // ------------------------------------------------------------------
    // ② 公网 https 目标 ⇒ 允许，并给出正确跳数
    // ------------------------------------------------------------------

    #[test]
    fn public_https_target_is_followed_with_correct_hop_count() {
        let decision = decide_redirect(
            "https://api.openai.com/v1",
            "https://api.openai.com/v2/models",
            0,
            &empty_allowlist(),
        );
        assert_eq!(
            decision,
            RedirectDecision::Follow {
                url: "https://api.openai.com/v2/models".to_owned(),
                hop: 1,
            }
        );
        // 已跳过的次数会累加进去。
        let decision = decide_redirect(
            "https://api.openai.com/v1",
            "https://api.openai.com/v2/models",
            MAX_REDIRECTS - 1,
            &empty_allowlist(),
        );
        match decision {
            RedirectDecision::Follow { hop, .. } => assert_eq!(hop, MAX_REDIRECTS),
            other => panic!("应可跟：{other:?}"),
        }
    }

    #[test]
    fn allowlisted_private_target_is_followed() {
        // 与登记路径同一份白名单：自建内网模型显式放行后，重定向过去也放行。
        let allowlist = vec!["192.168.1.50".to_owned()];
        let decision = decide_redirect(
            "https://api.openai.com/v1",
            "http://192.168.1.50:1234/v1",
            0,
            &allowlist,
        );
        assert!(
            decision.is_follow(),
            "白名单内的内网目标应放行：{decision:?}"
        );
    }

    // ------------------------------------------------------------------
    // ③ 跳数超限 ⇒ 拒绝
    // ------------------------------------------------------------------

    #[test]
    fn hop_limit_is_refused() {
        for hop in [MAX_REDIRECTS, MAX_REDIRECTS + 1, MAX_REDIRECTS + 7] {
            let decision = decide_redirect(
                "https://api.openai.com/v1",
                "https://api.openai.com/v2/models",
                hop,
                &empty_allowlist(),
            );
            assert!(decision.is_stop(), "超限必须停：hop={hop} → {decision:?}");
            let reason = decision.stop_reason().unwrap_or_default();
            assert!(
                reason.contains("跳数超限"),
                "拒绝原因应点名跳数超限：{reason}"
            );
        }
    }

    // ------------------------------------------------------------------
    // ④ 相对 Location ⇒ 正确拼接；拼不出就明确报错
    // ------------------------------------------------------------------

    #[test]
    fn relative_location_is_resolved() {
        let base = "https://api.openai.com/v1/chat/completions";
        assert_eq!(
            resolve_location(base, "/v2/models").unwrap_or_default(),
            "https://api.openai.com/v2/models"
        );
        assert_eq!(
            resolve_location(base, "models").unwrap_or_default(),
            "https://api.openai.com/v1/chat/models"
        );
        assert_eq!(
            resolve_location(base, "./models").unwrap_or_default(),
            "https://api.openai.com/v1/chat/models"
        );
        assert_eq!(
            resolve_location(base, "../models").unwrap_or_default(),
            "https://api.openai.com/v1/models"
        );
        assert_eq!(
            resolve_location(base, "//cdn.example.com/x").unwrap_or_default(),
            "https://cdn.example.com/x"
        );
        assert_eq!(
            resolve_location(base, "?v=2").unwrap_or_default(),
            "https://api.openai.com/v1/chat/completions?v=2"
        );
        // 只带片段：路径与查询串都不变。
        assert_eq!(
            resolve_location(base, "#frag").unwrap_or_default(),
            "https://api.openai.com/v1/chat/completions#frag"
        );
        // 换了路径 ⇒ 查询串清空。
        assert_eq!(
            resolve_location("https://api.openai.com/v1?k=1", "/v2").unwrap_or_default(),
            "https://api.openai.com/v2"
        );
    }

    #[test]
    fn relative_location_to_private_host_is_refused() {
        // 协议相对地址能换主机 ⇒ 换了私网主机也必须被守卫拦下。
        let decision = decide_redirect(
            "https://api.openai.com/v1",
            "//169.254.169.254/x",
            0,
            &empty_allowlist(),
        );
        assert!(decision.is_stop(), "换到私网主机必须停：{decision:?}");
    }

    #[test]
    fn unresolvable_location_is_refused() {
        let decision = decide_redirect("not-a-url", "/v2", 0, &empty_allowlist());
        assert!(
            decision.is_stop(),
            "基准地址不是绝对地址时应停：{decision:?}"
        );
        let reason = decision.stop_reason().unwrap_or_default();
        assert!(
            reason.contains("无法解析"),
            "拒绝原因应点名无法解析：{reason}"
        );
    }

    #[test]
    fn empty_location_is_refused() {
        let decision = decide_redirect("https://api.openai.com/v1", "   ", 0, &empty_allowlist());
        assert!(decision.is_stop(), "空 Location 应停：{decision:?}");
    }

    // ------------------------------------------------------------------
    // 非 http(s) 目标 / 凭据不进错误串
    // ------------------------------------------------------------------

    #[test]
    fn non_http_scheme_target_is_refused() {
        for location in [
            "file:///etc/passwd",
            "ftp://example.com/x",
            "gopher://example.com/x",
            "data:text/plain,hello",
        ] {
            let decision =
                decide_redirect("https://api.openai.com/v1", location, 0, &empty_allowlist());
            assert!(decision.is_stop(), "非 http(s) 目标应停：{location}");
        }
    }

    #[test]
    fn deny_reason_never_echoes_credentials() {
        let decision = decide_redirect(
            "https://api.openai.com/v1",
            "https://user:secret-token@example.com/x",
            0,
            &empty_allowlist(),
        );
        assert!(decision.is_stop(), "带 userinfo 的目标应停：{decision:?}");
        let reason = decision.stop_reason().unwrap_or_default();
        assert!(
            !reason.contains("secret-token"),
            "错误串不该回显凭据：{reason}"
        );
        assert!(
            !reason.contains("user:"),
            "错误串不该回显 userinfo：{reason}"
        );
    }

    #[test]
    fn host_label_drops_userinfo_query_and_fragment() {
        assert_eq!(
            host_label("https://user:secret@example.com:8443/v1?k=1#frag"),
            "https://example.com:8443"
        );
        assert_eq!(host_label("not-a-url"), "<无法解析的地址>");
    }

    // ------------------------------------------------------------------
    // 判据自身有效性（防空判 / 全拒）
    // ------------------------------------------------------------------

    #[test]
    fn followable_status_set_is_explicit() {
        for status in [301, 302, 303, 307, 308] {
            assert!(is_followable_status(status), "{status} 应可跟随");
        }
        for status in [200, 300, 304, 305, 400, 404, 500] {
            assert!(!is_followable_status(status), "{status} 不该跟随");
        }
    }

    #[test]
    fn guard_is_not_vacuous_and_not_blanket_deny() {
        // 私网必须拒（空判据会放过它）。
        assert!(decide_redirect(
            "https://api.openai.com/v1",
            "http://169.254.169.254/x",
            0,
            &empty_allowlist()
        )
        .is_stop());
        // 公网必须放（全拒会让正常网关不可用）。
        assert!(decide_redirect(
            "https://api.openai.com/v1",
            "https://api.openai.com/v2",
            0,
            &empty_allowlist()
        )
        .is_follow());
    }
}

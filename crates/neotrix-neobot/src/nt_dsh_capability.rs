//! `nt_dsh_capability` — DSH 能力面的 HTTP 客户端（M4 闭环）。
//!
//! nth 侧的工具（`dsh_file_read` / `dsh_file_write`）不直接猜 Harness 地址，
//! 也不把启动 token 拼进 URL：它们读桌面端在 Harness 就绪后发布的连接文件，
//! 再用“`GET /?token` 换 cookie → 带 cookie 调 `/api/capability/*`”这条与
//! 移动桥、修复代理完全相同的握手路径。
//!
//! ## 为什么是文件而不是环境变量
//!
//! nth 网关在 Harness 就绪**之前** spawn，进程环境在那一刻就冻结了；
//! Harness 的 URL 和启动 token 只有就绪后才知道。桌面端把本次启动的连接信息
//! 写进 nth 数据目录（`dsh-capability.json`，0600），nth 每次调用现读 ——
//! Harness 重启换端口/token 后，旧文件会被桌面端先吊销，不会误用。
//!
//! ## ⛔ 安全纪律
//!
//! 1. token/cookie 只出现在内存与出站 `Cookie` 头里，**永不进错误串与日志**。
//!    错误里只说“缺哪个字段/哪一步失败”，不复述任何密钥材料。
//! 2. 只接受 loopback 裸 origin；token 只接受 base64url 形态，
//!    防止把密钥拼进非法 URL 或注入新的 query。
//! 3. 401 只重握手**一次**；第二次仍 401 就是 token 失效/过期，显式失败。

use std::path::{Path, PathBuf};
use std::time::Duration;

use crate::nt_error::NtBotError;

pub(crate) const DSH_CAPABILITY_FILE_NAME: &str = "dsh-capability.json";
const HANDSHAKE_TIMEOUT_SECS: u64 = 5;
const CAPABILITY_TIMEOUT_SECS: u64 = 10;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DshConnection {
    pub(crate) base_url: String,
    pub(crate) launch_token: String,
}

pub(crate) fn dsh_connection_file(data_dir: &Path) -> PathBuf {
    data_dir.join(DSH_CAPABILITY_FILE_NAME)
}

/// 连接文件形状（桌面端写入；`serde` 只做解析，校验另有显式判据）。
#[derive(Debug, serde::Deserialize)]
struct DshSnapshotFile {
    base_url: Option<String>,
    launch_token: Option<String>,
}

fn is_loopback_host(host: &str) -> bool {
    host == "127.0.0.1" || host == "localhost" || host == "[::1]"
}

/// 只要有一个 loopback 前缀就收窄成裸 origin；其余一律拒绝。
fn normalize_loopback_origin(raw: &str) -> Result<String, NtBotError> {
    let text = raw.trim();
    let (scheme, rest) = text
        .split_once("://")
        .ok_or_else(|| NtBotError::Invalid("DSH capability base_url is not a URL".to_owned()))?;
    if scheme != "http" && scheme != "https" {
        return Err(NtBotError::Invalid(
            "DSH capability base_url must use http or https".to_owned(),
        ));
    }
    // authority 到第一个 `/`、`?`、`#` 为止；之后必须为空或 `/`。
    let end = rest
        .find(['/', '?', '#'])
        .map(|index| &rest[..index])
        .unwrap_or(rest);
    let tail = &rest[end.len()..];
    if tail != "" && tail != "/" {
        return Err(NtBotError::Invalid(
            "DSH capability base_url must be a bare origin".to_owned(),
        ));
    }
    if end.contains('@') {
        return Err(NtBotError::Invalid(
            "DSH capability base_url must not contain userinfo".to_owned(),
        ));
    }
    let host = end
        .strip_prefix('[')
        .and_then(|rest| rest.split_once("]:" ).map(|(host, _)| format!("[{host}]")))
        .or_else(|| {
            end.split_once(':').map(|(host, _)| host.to_owned()).or_else(|| {
                if end.is_empty() {
                    None
                } else {
                    Some(end.to_owned())
                }
            })
        })
        .ok_or_else(|| NtBotError::Invalid("DSH capability base_url is missing a host".to_owned()))?;
    if !is_loopback_host(&host) {
        return Err(NtBotError::Invalid(
            "DSH capability base_url must be a loopback origin".to_owned(),
        ));
    }
    if let Some(port) = end.rsplit(':').next().filter(|_| end.contains(':')) {
        // IPv6 的 `]` 后才算端口；上面已处理，这里只校验十进制端口。
        let port = port.trim_matches(']');
        if !port.is_empty() && (port.parse::<u16>().is_err() || port.starts_with('0') && port != "0") {
            // `parse::<u16>` 已拒绝越界与非数字；`00` 这类写法一并拒绝，避免歧义。
            return Err(NtBotError::Invalid(
                "DSH capability base_url has an invalid port".to_owned(),
            ));
        }
    }
    Ok(format!("{scheme}://{end}"))
}

/// token 只接受 base64url 形态：DSH 的启动 token 本来就是这个形态，
/// 其他字符只可能是误拼或注入，绝不能进 URL。
fn normalize_launch_token(raw: &str) -> Result<String, NtBotError> {
    let token = raw.trim();
    if token.is_empty() || token.len() > 256 {
        return Err(NtBotError::Invalid(
            "DSH capability launch_token is missing".to_owned(),
        ));
    }
    let ok = token
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_');
    if !ok {
        return Err(NtBotError::Invalid(
            "DSH capability launch_token has an unexpected shape".to_owned(),
        ));
    }
    Ok(token.to_owned())
}

pub(crate) fn parse_dsh_snapshot(text: &str) -> Result<DshConnection, NtBotError> {
    let file: DshSnapshotFile = serde_json::from_str(text)
        .map_err(|_| NtBotError::Invalid("DSH capability file is not valid JSON".to_owned()))?;
    let base_url = file
        .base_url
        .as_deref()
        .ok_or_else(|| NtBotError::Invalid("DSH capability file is missing base_url".to_owned()))?;
    let launch_token = file
        .launch_token
        .as_deref()
        .ok_or_else(|| NtBotError::Invalid("DSH capability file is missing launch_token".to_owned()))?;
    Ok(DshConnection {
        base_url: normalize_loopback_origin(base_url)?,
        launch_token: normalize_launch_token(launch_token)?,
    })
}

/// 读桌面端发布的连接信息。
///
/// 文件不存在 ⇒ Harness 还没发布，直接说“没发布”（不猜地址、不静默）。
/// 文件坏了 ⇒ 说“坏文件”（不含任何密钥材料）。
pub(crate) fn read_dsh_connection(
    data_dir: &Path,
    static_base_url: &str,
) -> Result<DshConnection, NtBotError> {
    let path = dsh_connection_file(data_dir);
    let text = match std::fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
            if static_base_url.trim().is_empty() {
                return Err(NtBotError::Invalid(
                    "DSH capabilities unavailable: connection is not published (fail-closed)".to_owned(),
                ));
            }
            // 有静态地址也没用：没有握手 token 就换不到 cookie，调 `/api` 只会 401。
            return Err(NtBotError::Invalid(
                "DSH capability auth is not published (fail-closed)".to_owned(),
            ));
        }
        Err(error) => return Err(NtBotError::Io(format!("read DSH capability file: {error}"))),
    };
    parse_dsh_snapshot(&text)
}

fn agent_no_redirect() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(HANDSHAKE_TIMEOUT_SECS))
        .redirects(0)
        .build()
}

/// 从多条 `Set-Cookie` 里取出 `name=value` 对，拼成一个 `Cookie` 头。
///
/// 只取分号前的第一段：`Path` / `Expires` / `HttpOnly` 这些属性**不能**回送，
/// 回送了等于把服务端指令当成身份凭证发回去。
pub(crate) fn cookie_pair_from(set_cookie: &[String]) -> Option<String> {
    let mut pairs = Vec::new();
    for header in set_cookie {
        let Some((pair, _)) = header.split_once(';') else {
            continue;
        };
        let pair = pair.trim();
        let Some((name, value)) = pair.split_once('=') else {
            continue;
        };
        if name.trim().is_empty() || value.trim().is_empty() {
            continue;
        }
        pairs.push(format!("{}={}", name.trim(), value.trim()));
    }
    if pairs.is_empty() {
        None
    } else {
        Some(pairs.join("; "))
    }
}

/// 用启动 token 换 session cookie（`GET /?token=…` → 303 + `Set-Cookie`）。
///
/// 302/303 都接受：要的是“换到了 cookie”这个事实，不是某个固定状态码。
/// 401 或无 cookie ⇒ token 无效/过期，显式失败。
fn establish_cookie(agent: &ureq::Agent, conn: &DshConnection) -> Result<String, NtBotError> {
    let url = format!("{}/?token={}", conn.base_url, conn.launch_token);
    let result = agent.get(&url).call();
    let response = match result {
        Ok(response) => response,
        Err(ureq::Error::Status(301 | 302 | 303 | 307 | 308, response)) => response,
        Err(ureq::Error::Status(401, _)) => {
            return Err(NtBotError::Invalid(
                "DSH capability auth was rejected (fail-closed)".to_owned(),
            ));
        }
        Err(ureq::Error::Status(status, _)) => {
            return Err(NtBotError::Invalid(format!(
                "DSH capability handshake failed with HTTP {status} (fail-closed)"
            )));
        }
        Err(ureq::Error::Transport(transport)) => {
            return Err(NtBotError::Io(format!("DSH capability handshake failed: {transport}")));
        }
    };
    if response.status() == 401 {
        return Err(NtBotError::Invalid(
            "DSH capability auth was rejected (fail-closed)".to_owned(),
        ));
    }
    let headers: Vec<String> = response
        .all("set-cookie")
        .into_iter()
        .map(str::to_owned)
        .collect();
    cookie_pair_from(&headers).ok_or_else(|| {
        NtBotError::Invalid("DSH capability handshake did not issue a cookie (fail-closed)".to_owned())
    })
}

fn post_once(
    agent: &ureq::Agent,
    conn: &DshConnection,
    endpoint: &str,
    body: &serde_json::Value,
    cookie: &str,
) -> Result<serde_json::Value, NtBotError> {
    let url = format!("{}/api/capability/{endpoint}", conn.base_url);
    let request = ureq::Agent::post(agent, &url)
        .timeout(Duration::from_secs(CAPABILITY_TIMEOUT_SECS))
        .set("Content-Type", "application/json")
        .set("Cookie", cookie);
    let response = match request.send_json(body) {
        Ok(response) => response,
        Err(ureq::Error::Status(401, _)) => {
            return Err(NtBotError::Denied {
                rule: "dsh-capability-unauthorized".to_owned(),
                reason: "DSH capability auth was rejected".to_owned(),
            });
        }
        Err(ureq::Error::Status(status, _)) => {
            return Err(NtBotError::Invalid(format!(
                "DSH capability request failed with HTTP {status}"
            )));
        }
        Err(ureq::Error::Transport(transport)) => {
            return Err(NtBotError::Io(format!("DSH capability request failed: {transport}")));
        }
    };
    response.into_json::<serde_json::Value>().map_err(|_| {
        NtBotError::Invalid("DSH capability response parse failed".to_owned())
    })
}

/// 带一次 401 自愈的 capability 调用：第一次 401 就重握手一次；
/// 第二次仍 401 就是 token 真的失效了，显式失败。
pub(crate) fn post_capability(
    conn: &DshConnection,
    endpoint: &str,
    body: &serde_json::Value,
) -> Result<serde_json::Value, NtBotError> {
    let agent = agent_no_redirect();
    let cookie = establish_cookie(&agent, conn)?;
    let attempt = |cookie: &str| post_once(&agent, conn, endpoint, body, cookie);
    match attempt(&cookie) {
        Ok(json) => Ok(json),
        Err(NtBotError::Denied { rule, .. }) if rule == "dsh-capability-unauthorized" => {
            // 只自愈一次：重握手后仍 401，就是 token 真的失效了。
            let cookie = establish_cookie(&agent, conn)?;
            match attempt(&cookie) {
                Ok(json) => Ok(json),
                Err(NtBotError::Denied { rule, .. })
                    if rule == "dsh-capability-unauthorized" =>
                {
                    Err(NtBotError::Invalid(
                        "DSH capability auth expired during the call (fail-closed)".to_owned(),
                    ))
                }
                Err(error) => Err(error),
            }
        }
        Err(error) => Err(error),
    }
    .and_then(|json| {
        if !json.get("ok").and_then(|value| value.as_bool()).unwrap_or(false) {
            let message = json
                .get("error")
                .and_then(|value| value.as_str())
                .unwrap_or("unknown DSH capability error");
            return Err(NtBotError::Invalid(format!("DSH capability error: {message}")));
        }
        Ok(json)
    })
}

/// 工具层入口：读连接 → 带认证调端点 → 校验 `{ok}` 信封。
pub(crate) fn call_capability(
    data_dir: &std::path::Path,
    static_base_url: &str,
    endpoint: &str,
    body: &serde_json::Value,
) -> Result<serde_json::Value, NtBotError> {
    let conn = read_dsh_connection(data_dir, static_base_url)?;
    post_capability(&conn, endpoint, body)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::{TcpListener, TcpStream};

    #[test]
    fn parses_a_published_snapshot() {
        let conn = parse_dsh_snapshot(
            r#"{"base_url":"http://127.0.0.1:43130/","launch_token":"abcDEF_019"}"#,
        )
        .expect("valid snapshot");
        assert_eq!(conn.base_url, "http://127.0.0.1:43130");
        assert_eq!(conn.launch_token, "abcDEF_019");
    }

    #[test]
    fn rejects_non_loopback_or_token_bearing_urls() {
        for base_url in [
            "http://192.168.1.2:43130",
            "https://example.com/",
            "http://user@127.0.0.1:43130/",
            "http://127.0.0.1:43130/?token=abc",
            "http://127.0.0.1:43130/#/x",
            "http://127.0.0.1:43130/api",
        ] {
            let text = format!(r#"{{"base_url":{base_url:?},"launch_token":"abc"}}"#);
            assert!(
                parse_dsh_snapshot(&text).is_err(),
                "must reject {base_url}"
            );
        }
    }

    #[test]
    fn rejects_malformed_tokens_without_echoing_them() {
        for token in ["", "   ", "abc def", "abc;def", "é"] {
            let text = format!(
                r#"{{"base_url":"http://127.0.0.1:43130","launch_token":{token:?}}}"#
            );
            let err = parse_dsh_snapshot(&text).expect_err("must reject");
            if token.trim().is_empty() {
                assert!(
                    err.to_string().contains("missing"),
                    "空 token 必须报缺失，实际：{err}"
                );
            } else {
                assert!(
                    !err.to_string().contains(token.trim()),
                    "错误里绝不能复述 token，实际：{err}"
                );
            }
        }
    }

    #[test]
    fn missing_snapshot_is_an_explicit_unpublished_error() {
        let dir = crate::nt_testutil::temp_dir("dsh-missing");
        std::fs::create_dir_all(&dir).expect("mkdir");
        let err = read_dsh_connection(&dir, "").expect_err("必须显式失败");
        assert!(err.to_string().contains("not published"));
    }

    #[test]
    fn static_base_without_published_auth_still_fails_closed() {
        let dir = crate::nt_testutil::temp_dir("dsh-noauth");
        std::fs::create_dir_all(&dir).expect("mkdir");
        let err = read_dsh_connection(&dir, "http://127.0.0.1:43130")
            .expect_err("没有 token 就没有认证");
        assert!(err.to_string().contains("auth is not published"));
    }

    #[test]
    fn cookie_selection_sends_pairs_not_attributes() {
        let pair = cookie_pair_from(&[
            "dsh-auth-127.0.0.1%3A43130=abc123; Path=/; HttpOnly; SameSite=Lax".to_owned(),
            "other=; Path=/".to_owned(),
        ])
        .expect("cookie");
        assert_eq!(pair, "dsh-auth-127.0.0.1%3A43130=abc123");
    }

    /// 最小 loopback 桩：只够覆盖“握手换 cookie → 带 cookie 调能力 → 401 自愈”
    /// 这条协议，不模拟 DSH 的任何业务。
    struct FakeRequest {
        line: String,
        headers: Vec<(String, String)>,
        body: Vec<u8>,
    }

    fn read_request(stream: &mut TcpStream) -> FakeRequest {
        let mut raw = Vec::new();
        let mut chunk = [0_u8; 1024];
        loop {
            let read = stream.read(&mut chunk).expect("read headers");
            assert!(read > 0, "连接意外关闭");
            raw.extend_from_slice(&chunk[..read]);
            if raw.windows(4).any(|window| window == b"\r\n\r\n") {
                break;
            }
            assert!(raw.len() < 64 * 1024, "请求头过大");
        }
        let split = raw
            .windows(4)
            .position(|window| window == b"\r\n\r\n")
            .expect("headers");
        let head = String::from_utf8(raw[..split].to_vec()).expect("headers utf8");
        let mut lines = head.lines();
        let line = lines.next().expect("request line").to_owned();
        let mut headers = Vec::new();
        for header in lines {
            let (name, value) = header.split_once(':').expect("header");
            headers.push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
        }
        let mut body = raw[split + 4..].to_vec();
        let length = headers
            .iter()
            .find(|(name, _)| name == "content-length")
            .and_then(|(_, value)| value.parse::<usize>().ok())
            .unwrap_or(0);
        while body.len() < length {
            let read = stream.read(&mut chunk).expect("read body");
            assert!(read > 0, "body 意外截断");
            body.extend_from_slice(&chunk[..read]);
        }
        body.truncate(length);
        FakeRequest {
            line,
            headers,
            body,
        }
    }

    fn header<'a>(request: &'a FakeRequest, name: &str) -> Option<&'a str> {
        request
            .headers
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }

    fn respond(stream: &mut TcpStream, status: &str, headers: &[(&str, &str)], body: &str) {
        let mut response = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n", body.len());
        for (name, value) in headers {
            response.push_str(&format!("{name}: {value}\r\n"));
        }
        response.push_str("\r\n");
        response.push_str(body);
        stream.write_all(response.as_bytes()).expect("write");
        stream.flush().expect("flush");
    }

    #[test]
    fn posts_with_a_handshake_cookie_and_reads_the_ok_envelope() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("port").port();
        let server = std::thread::spawn(move || {
            // 1) 握手：只认 query 里的 token，回 303 + Set-Cookie。
            let (mut stream, _) = listener.accept().expect("handshake");
            let request = read_request(&mut stream);
            assert_eq!(request.line, "GET /?token=abc123 HTTP/1.1");
            respond(
                &mut stream,
                "303 See Other",
                &[("Set-Cookie", "dsh-auth-test=cookie-1; Path=/; HttpOnly")],
                "",
            );
            // 2) 能力调用：必须带上换到的 cookie。
            let (mut stream, _) = listener.accept().expect("capability");
            let request = read_request(&mut stream);
            assert_eq!(request.line, "POST /api/capability/file.read HTTP/1.1");
            assert_eq!(
                header(&request, "cookie"),
                Some("dsh-auth-test=cookie-1"),
                "必须带 cookie，不能裸调"
            );
            assert_eq!(header(&request, "content-type"), Some("application/json"));
            let body: serde_json::Value =
                serde_json::from_slice(&request.body).expect("json body");
            assert_eq!(body.get("path").and_then(|value| value.as_str()), Some("x"));
            respond(
                &mut stream,
                "200 OK",
                &[("Content-Type", "application/json")],
                r#"{"ok":true,"content":"hello"}"#,
            );
        });
        let conn = DshConnection {
            base_url: format!("http://127.0.0.1:{port}"),
            launch_token: "abc123".to_owned(),
        };
        let out = post_capability(&conn, "file.read", &serde_json::json!({ "path": "x" }))
            .expect("authed call");
        assert_eq!(
            out.get("content").and_then(|value| value.as_str()),
            Some("hello")
        );
        server.join().expect("server");
    }

    #[test]
    fn retries_once_after_401_then_fails_closed_on_a_second_401() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("port").port();
        let server = std::thread::spawn(move || {
            let mut cookies = Vec::new();
            // 首次握手 → cookie-a。
            let (mut stream, _) = listener.accept().expect("handshake 1");
            let request = read_request(&mut stream);
            assert_eq!(request.line, "GET /?token=abc123 HTTP/1.1");
            respond(
                &mut stream,
                "303 See Other",
                &[("Set-Cookie", "dsh-auth-test=cookie-a; Path=/; HttpOnly")],
                "",
            );
            // 首次调用带旧 cookie ⇒ 401。
            let (mut stream, _) = listener.accept().expect("call 1");
            let request = read_request(&mut stream);
            assert_eq!(header(&request, "cookie"), Some("dsh-auth-test=cookie-a"));
            respond(&mut stream, "401 Unauthorized", &[], "");
            // 重握手 → cookie-b。
            let (mut stream, _) = listener.accept().expect("handshake 2");
            read_request(&mut stream);
            respond(
                &mut stream,
                "303 See Other",
                &[("Set-Cookie", "dsh-auth-test=cookie-b; Path=/; HttpOnly")],
                "",
            );
            // 重调用带新 cookie，但仍 401。
            let (mut stream, _) = listener.accept().expect("call 2");
            let request = read_request(&mut stream);
            let cookie = header(&request, "cookie").expect("cookie").to_owned();
            assert_eq!(cookie, "dsh-auth-test=cookie-b");
            cookies.push(cookie);
            respond(&mut stream, "401 Unauthorized", &[], "");
            cookies
        });
        let conn = DshConnection {
            base_url: format!("http://127.0.0.1:{port}"),
            launch_token: "abc123".to_owned(),
        };
        let err = post_capability(&conn, "file.read", &serde_json::json!({ "path": "x" }))
            .expect_err("第二次仍 401 必须显式失败");
        assert!(err.to_string().contains("expired"));
        let cookies = server.join().expect("server");
        assert_eq!(cookies, vec!["dsh-auth-test=cookie-b".to_owned()]);
    }

    /// **M4 live 取证**：真 Rust 客户端对真 Harness（非 stub）。
    ///
    /// 跑法（CI 永远跳过）：先起一个挂了 `neobot-dsh-capabilities` 的 Harness，
    /// 再 `NEOBOT_E2E_DSH_URL=http://127.0.0.1:PORT NEOBOT_E2E_DSH_TOKEN=... \
    /// cargo test -p neotrix-neobot --lib live_e2e -- --ignored`。
    /// 断言：写读字节一致 + `{ok}` 信封被客户端强制执行。
    #[test]
    #[ignore = "needs a live DSH Harness with neobot-dsh-capabilities mounted"]
    fn live_e2e_rust_client_roundtrip() {
        let base_url = std::env::var("NEOBOT_E2E_DSH_URL").expect("NEOBOT_E2E_DSH_URL 未设");
        let launch_token =
            std::env::var("NEOBOT_E2E_DSH_TOKEN").expect("NEOBOT_E2E_DSH_TOKEN 未设");
        let text = format!("{{\"base_url\":{base_url:?},\"launch_token\":{launch_token:?}}}");
        // 解析走真发布文件的形状（含 loopback/token 双校验）。
        let conn = parse_dsh_snapshot(&text).expect("发布文件形状必须合法");
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("时钟")
            .as_millis();
        let path = format!("probe/rust-live-{nonce}.txt");
        let payload = format!("RUST-CLIENT-LIVE-{nonce}-字节\n");
        let written = post_capability(
            &conn,
            "file.write",
            &serde_json::json!({ "path": path, "content": payload }),
        )
        .expect("真 Harness 写必须 ok");
        assert_eq!(written.get("ok").and_then(|v| v.as_bool()), Some(true));
        let read_back = post_capability(&conn, "file.read", &serde_json::json!({ "path": path }))
            .expect("真 Harness 读必须 ok");
        assert_eq!(
            read_back.get("content").and_then(|v| v.as_str()),
            Some(payload.as_str()),
            "真链路读写必须字节一致"
        );
    }
}

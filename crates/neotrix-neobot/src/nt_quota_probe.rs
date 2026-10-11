//! `nt_quota_probe` — N6.1 P1：provider 额度的**只读**探针（首片）。
//!
//! ⛔ **首片范围**（TODO.md N6.1 P1 原文）：「先做只读探针并把原始头落 `probe_raw`，
//! 解析规则由主人确认后再上」。所以本模块只做三件事：
//!   ① 解析探针端点；② 发一个**只读**请求；③ 把**原始响应头原样**落库。
//! 它**不**解析头、**不**回填 `quota_limits` 的 `limit_*`。
//!
//! ## 为什么不做解析
//! 一旦解析并回填，`quota_limits.source` 就再也分不出「人填的」与「供应商报的」
//! —— 而 schema 里那列的存在意义正是让二者可分。解析口径（哪个头映射到哪个
//! `limit_*`、单位、窗口语义）须主人确认后才上；在此之前回填等于替用户做主张。
//!
//! ## 为什么是这个机器上的预期结果
//! 本机配置 `provider = "llamacpp"`（本地 llama.cpp）。本地服务**没有**
//! `x-ratelimit-*` 一类额度头、也没有计费。⇒ 本模块在本机的诚实结论就是
//! **「未发现额度信号」**，那是预期答案而非失败。
//! ⛔ 不许为了让输出「好看」而编一个上限出来。

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use super::nt_store::NeobotStore;
use super::nt_store::nt_store_quota::QuotaProbeRun;
use crate::nt_error::NtBotError;

/// 只读探针的 HTTP 超时。探针是诊断性质，不该把调用方挂住。
const PROBE_TIMEOUT_MS: u64 = 4_000;

/// 一次只读探针的可控输出。
#[derive(Debug, Clone, PartialEq)]
pub struct ProbeOutcome {
    pub endpoint: String,
    pub http_status: u16,
    /// 原始响应行 + 头，逐行原样，`\n` 分隔；**不做归一**。
    pub raw_lines: Vec<String>,
    /// 是否看到任何 `x-ratelimit-*` / `x-quota-*` 形状的头。
    pub saw_quota_signal: bool,
    /// 如未看到，如实说明；不做任何猜测。
    pub note: String,
}

/// 把头名字按「是否像额度信号」粗筛。
///
/// ⛔ 这只是为了让人类扫一眼时不用在几十个头里翻，**不是解析规则**：
/// 不读值、不做单位换算、不决定它意味着哪个上限。真正的解析规则由主人定。
fn looks_like_quota_header(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.starts_with("x-ratelimit")
        || n.starts_with("x-quota")
        || n.starts_with("x-cost")
        // ⛔ Anthropic 的额度头**不带 `x-` 前缀**（TODO N6.1 点名的
        //    `anthropic-ratelimit-*`）。只认 `x-*` 会把它们整片漏掉 ⇒ 探针对
        //    Anthropic 端点报「未发现额度信号」，**而那时这个诚实结论本身就是错的**
        //    —— 比不探测更坏，因为它披着「如实」的外衣误导。
        || n.starts_with("anthropic-ratelimit")
        || n.starts_with("anthropic-quota")
}

/// `host:port` → `(host, port)`；无端口 ⇒ 80。容忍 IPv6 方括号形式。
///
/// ⛔ 这不是可选优化，是**让探针可用**的前提：
/// `TcpStream::connect(&str, u16)` 的元组形式把**字符串当 host 名**解析。
/// 若直接传 `127.0.0.1:8080` ⇒ 实际行为是「解析主机名 `127.0.0.1:8080` 于端口 80」
/// ⇒ 必然失败。而**本机 llama.cpp 就跑在带端口的地址上**，不拆就等于探针只对
/// 「恰好用 80 端口且不写端口」的端点有效 —— 本仓的主用例恰好不在其中。
///
/// ⚠️ 此前只有 `split_endpoint` 的纯字符串测试（`127.0.0.1:8080` 切分正确），
///    **从未走到 connect** ⇒ 测试全绿而探针实际不可用（checked ≠ verified 的现场）。
fn split_host_port(hostport: &str) -> (String, u16) {
    // IPv6 方括号形式：`[::1]:8080`
    if hostport.starts_with('[') {
        if let Some(end) = hostport.find(']') {
            let host = hostport[..=end].to_owned();
            let port = hostport[end + 1..]
                .strip_prefix(':')
                .and_then(|p| p.parse::<u16>().ok());
            return (host, port.unwrap_or(80));
        }
    }
    match hostport.rsplit_once(':') {
        Some((h, p)) if !h.is_empty() && !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()) => {
            match p.parse::<u16>() {
                Ok(port) => (h.to_owned(), port),
                // 5 位数端口越界 ⇒ 不猜，整串当 host、回退 80（连不上会如实报错）。
                Err(_) => (hostport.to_owned(), 80),
            }
        }
        _ => (hostport.to_owned(), 80),
    }
}

/// 对 `endpoint` 做一次**只读** HEAD/GET，捕获原始响应头。
///
/// ⛔ 只读：只发请求行 + Host 头，**不带任何 body**，也绝不发 chat completion
/// —— 那会真的烧 token，而探针的目的是诊断而非使用。
fn fetch_head(endpoint: &str) -> Result<ProbeOutcome, NtBotError> {
    let (hostport, path) = split_endpoint(endpoint)?;
    // ⛔ 必须拆出真实端口：`connect((hostport, 80))` 会把 `127.0.0.1:8080` 当
    //    主机名去解析 ⇒ 必失败（详见 split_host_port 文档）。
    let (host, port) = split_host_port(&hostport);
    let mut stream = TcpStream::connect((host.as_str(), port))
        .map_err(|e| NtBotError::Invalid(format!("connect {hostport} failed: {e}")))?;
    stream
        .set_read_timeout(Some(Duration::from_millis(PROBE_TIMEOUT_MS)))
        .map_err(|e| NtBotError::Invalid(format!("set timeout: {e}")))?;
    stream
        .set_write_timeout(Some(Duration::from_millis(PROBE_TIMEOUT_MS)))
        .map_err(|e| NtBotError::Invalid(format!("set timeout: {e}")))?;

    // HEAD：服务端应只回头不回 body。本地 llama.cpp 若对 HEAD 不合作，
    // 会在调用方落到「读到了状态行但头不完整」的分支，由 note 如实说。
    let req = format!("HEAD {path} HTTP/1.1\r\nHost: {hostport}\r\nConnection: close\r\n\r\n");
    stream
        .write_all(req.as_bytes())
        .map_err(|e| NtBotError::Invalid(format!("write request: {e}")))?;

    let mut buf = Vec::new();
    // 只读到头结束为止：读到 "\r\n\r\n" 就停，绝不把 body 也吞进来（只读）。
    let mut chunk = [0u8; 4096];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if buf.windows(4).any(|w| w == b"\r\n\r\n") {
                    break;
                }
                if buf.len() > 64 * 1024 {
                    break;
                }
            }
            Err(ref e)
                if e.kind() == std::io::ErrorKind::WouldBlock
                    || e.kind() == std::io::ErrorKind::TimedOut =>
            {
                break
            }
            Err(e) => return Err(NtBotError::Invalid(format!("read: {e}"))),
        }
    }

    let text = String::from_utf8_lossy(&buf).to_string();
    let raw_lines: Vec<String> = text
        .split("\r\n")
        .filter(|l| !l.is_empty())
        .map(|l| l.to_string())
        .collect();

    let http_status = raw_lines
        .first()
        .and_then(|l| l.split_whitespace().nth(1))
        .and_then(|c| c.parse::<u16>().ok())
        .unwrap_or(0);

    let saw_quota_signal = raw_lines
        .iter()
        .filter_map(|l| l.split(':').next())
        .any(looks_like_quota_header);

    let note = if saw_quota_signal {
        "发现疑似额度信号的头；解析规则待主人确认，本片不解析".to_owned()
    } else {
        "未发现额度信号（本地 llama.cpp 无 x-ratelimit/x-quota 类头属预期；不作猜测）".to_owned()
    };

    Ok(ProbeOutcome {
        endpoint: endpoint.to_owned(),
        http_status,
        raw_lines,
        saw_quota_signal,
        note,
    })
}

/// `http://host:port/path` → `(host:port, /path)`。
///
/// ⛔ 只认 `http://`：本机 llama.cpp 就是 http；上 https 需要把 TLS 接进来，
/// 而那是新的外部依赖（本仓要求「不进行外部依赖」），且诊断用途不必走 TLS。
fn split_endpoint(endpoint: &str) -> Result<(String, String), NtBotError> {
    let rest = endpoint
        .strip_prefix("http://")
        .ok_or_else(|| NtBotError::Invalid("probe endpoint must be http:// (no TLS dep)".to_owned()))?;
    let (hostport, path) = match rest.find('/') {
        Some(i) => (&rest[..i], &rest[i..]),
        None => (rest, "/"),
    };
    if hostport.is_empty() {
        return Err(NtBotError::Invalid("probe endpoint has no host".to_owned()));
    }
    Ok((hostport.to_owned(), path.to_owned()))
}

/// 探一个端点并把**原始回执**落库。
///
/// ⛔ 不回填 `quota_limits`。失败也如实记一条（`http_status=0` + 失败 note），
/// 不静默成功、不 panic。
pub fn probe_and_record(
    store: &NeobotStore,
    key_env: &str,
    provider: &str,
    endpoint: &str,
) -> Result<ProbeOutcome, NtBotError> {
    let (outcome, http_status, note) = match fetch_head(endpoint) {
        Ok(o) => {
            let note = o.note.clone();
            (o.clone(), o.http_status, note)
        }
        Err(e) => {
            // 如实：连不上/超时/只读失败都记下来，状态 0 + 原因。
            let outcome = ProbeOutcome {
                endpoint: endpoint.to_owned(),
                http_status: 0,
                raw_lines: Vec::new(),
                saw_quota_signal: false,
                note: format!("probe failed: {e}"),
            };
            (outcome, 0, format!("probe failed: {e}"))
        }
    };

    store.insert_quota_probe_run(&QuotaProbeRun {
        key_env: key_env.to_owned(),
        provider: provider.to_owned(),
        endpoint: outcome.endpoint.clone(),
        http_status,
        headers_json: serde_json::to_string(&outcome.raw_lines)
            .map_err(|e| NtBotError::Invalid(format!("serialize headers: {e}")))?,
        note,
        probed_at: chrono::Utc::now().to_rfc3339(),
    })?;

    Ok(outcome)
}

/// 出表给人看的那句：**如实**，不把「没信号」说成「没上限」，也不说不成能用。
pub fn probe_summary(o: &ProbeOutcome) -> String {
    let mut s = format!(
        "probe {}: http_status={} raw_header_lines={}",
        o.endpoint,
        o.http_status,
        o.raw_lines.len()
    );
    if o.saw_quota_signal {
        s.push_str("\n发现疑似额度信号的头（解析规则待主人确认，本片不解析、不回填上限）。");
    } else {
        s.push_str("\n未发现额度信号。⇒ 这不是「没有上限」，只是本次响应里没有可读的额度头。");
    }
    s.push_str("\nlimit_* 未被修改：上限仍只由人工声明（neobot quota set）。");
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_endpoint_rejects_non_http() {
        // 只读探针不引入 TLS 依赖；非 http 一律如实拒绝而非硬猜。
        assert!(split_endpoint("https://example.com/v1").is_err());
        assert!(split_endpoint("ftp://example.com").is_err());
    }

    #[test]
    fn split_endpoint_takes_path() {
        let (h, p) = split_endpoint("http://127.0.0.1:8080/v1/models").expect("ok");
        assert_eq!(h, "127.0.0.1:8080");
        assert_eq!(p, "/v1/models");
        // 无路径时落到 `/`，不发一个空路径请求。
        let (h2, p2) = split_endpoint("http://127.0.0.1:8080").expect("ok");
        assert_eq!((h2.as_str(), p2.as_str()), ("127.0.0.1:8080", "/"));
    }

    #[test]
    fn quota_header_shape_matches_only_signal_like_names() {
        assert!(looks_like_quota_header("x-ratelimit-remaining-requests"));
        assert!(looks_like_quota_header("X-RateLimit-Limit-Tokens"));
        assert!(looks_like_quota_header("x-quota-limit"));
        // 普通头不算信号：误把 content-length 当额度会让出表撒谎。
        assert!(!looks_like_quota_header("content-length"));
        assert!(!looks_like_quota_header("content-type"));
        assert!(!looks_like_quota_header("date"));
    }

    #[test]
    fn split_host_port_extracts_port_and_defaults() {
        // 有端口 ⇒ 拆开（否则 connect 会把 `127.0.0.1:8080` 当主机名解析）。
        assert_eq!(split_host_port("127.0.0.1:8080"), ("127.0.0.1".into(), 8080));
        // 无端口 ⇒ 默认 80，且**不得**把 host 改坏。
        assert_eq!(split_host_port("example.com"), ("example.com".into(), 80));
        // IPv6 方括号形式不得被 rsplit 切碎。
        assert_eq!(split_host_port("[::1]:8080"), ("[::1]".into(), 8080));
        assert_eq!(split_host_port("[::1]"), ("[::1]".into(), 80));
        // 端口越界（65536）⇒ 不猜，整串回退 80，交由 connect 如实报错。
        assert_eq!(split_host_port("h:99999"), ("h:99999".into(), 80));
    }

    #[test]
    fn anthropic_ratelimit_headers_count_as_quota_signal() {
        // ⛔ Anthropic 头不带 `x-` 前缀。漏掉它们 ⇒ 探针会对着**有额度头**的
        //    端点报「未发现额度信号」，把一个错误结论披上「如实」的外衣。
        assert!(looks_like_quota_header("anthropic-ratelimit-requests-limit"));
        assert!(looks_like_quota_header("Anthropic-RateLimit-Tokens-Remaining"));
        assert!(looks_like_quota_header("anthropic-ratelimit-requests-reset"));
        // 与额度无关的 anthropic 头不算（误报会让「发现信号」失去意义）。
        assert!(!looks_like_quota_header("anthropic-version"));
        assert!(!looks_like_quota_header("anthropic-organization-id"));
    }

    /// 端到端真连一次：**非 80 端口 + 真实额度头**，一条测试同时钉住两个缺陷。
    ///
    /// ⛔ 这条测试存在的理由：此前只有 `split_endpoint` 的纯字符串切分测试，
    ///    **从未走到 connect** ⇒ `TcpStream::connect(("127.0.0.1:8080", 80))`
    ///    那个 bug 测不出来（测试全绿而探针对本机主用例完全不可用）。
    ///    这里必须真开监听、真连、真读回执，否则仍是 checked 而非 verified。
    #[test]
    fn fetch_head_connects_on_non_default_port_and_sees_quota_headers() {
        use std::io::{Read as _, Write as _};
        use std::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("local_addr").port();

        let server = std::thread::spawn(move || {
            let Ok((mut sock, _)) = listener.accept() else { return };
            let _ = sock.set_read_timeout(Some(Duration::from_secs(2)));
            let mut buf = [0u8; 1024];
            let _ = sock.read(&mut buf);
            let resp = concat!(
                "HTTP/1.1 200 OK\r\n",
                "x-ratelimit-limit-requests: 3500\r\n",
                "x-ratelimit-limit-tokens: 250000\r\n",
                "content-type: application/json\r\n",
                "content-length: 2\r\n",
                "\r\n",
                "{}"
            );
            let _ = sock.write_all(resp.as_bytes());
        });

        // ⛔ 端口是随机高位端口 —— 若 connect 仍硬编码 80，这条必失败。
        let endpoint = format!("http://127.0.0.1:{port}/v1/models");
        let out = fetch_head(&endpoint).expect("带端口的端点必须能连上");
        assert_eq!(out.http_status, 200, "状态行应解析出 200: {out:?}");
        assert!(out.saw_quota_signal, "应识别 x-ratelimit-*: {out:?}");
        assert!(
            out.raw_lines.iter().any(|l| l.contains("x-ratelimit-limit-tokens")),
            "原始头应原样保留（解析规则才谈得上）: {out:?}"
        );
        server.join().expect("server thread");
    }

    #[test]
    fn summary_explicitly_denies_the_no_limit_claim() {
        // 「没信号」与「没上限」是两回事，出表文案必须把它俩分开说清。
        //
        // ⛔ 首版断言 `!s.contains("没有上限")` **过弱且自相矛盾**：文案诚实地写
        // 「这不是『没有上限』」，子串自然命中 ⇒ 断言把正确文案判成错的（首版已炸）。
        // 正确的判据不是「不含这几个字」，而是**必须有那条否定标记**在，
        // 否则 wording 一改（或有人把否定删了）测试就无声失效。
        let o = ProbeOutcome {
            endpoint: "http://127.0.0.1:8080".to_owned(),
            http_status: 200,
            raw_lines: vec!["HTTP/1.1 200 OK".to_owned()],
            saw_quota_signal: false,
            note: "x".to_owned(),
        };
        let s = probe_summary(&o);
        assert!(s.contains("未发现额度信号"), "结论要在：{s}");
        assert!(
            s.contains("这不是「没有上限」"),
            "必须显式否认「没上限」这个推论，否则用户会把「没信号」读成「没上限」：{s}"
        );
        // 且必须交代 limit_* 没动 —— 上限仍只由人工声明。
        assert!(s.contains("limit_* 未被修改"), "要交代上限未被动：{s}");
    }
}

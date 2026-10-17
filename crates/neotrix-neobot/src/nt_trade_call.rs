//! `trade_call` agent 工具执行面（SIM-69 MCP 注册）。
//!
//! 模型经 `tool_schemas` 看到 `trade_call`，经 `build_builtin_routes` 调到
//! 此处，经 `ureq` 同步打到 core `nt_io_web`（agent 执行函数是同步的，
//! 与网关异步手写客户端分属两运行时，不复用）。
//!
//! 纪律（与 `dsh_file_read` 同律）：schema 期不隐藏，执行期诚实失败 ——
//! 未设后端 / 未知路径 / 非 2xx 一律显式 `Err`，不臆造数据。
//! `approve` 的真实执行语义由 core 端保证（本层只透传，不二次确认 ——
//! 确认责任在调用模型的 prompt 侧，schema 描述已明示）。

#![forbid(unsafe_code)]

use crate::nt_error::NtBotError;
use crate::nt_types::{ToolCall, ToolResult};
use crate::NeobotConfig;

/// 贸易后端默认超时（core 本地回环，真超时即后端有问题）。
/// `pub(crate)` 供 `enforced_timeout_ms` 同源引用，不各自写死。
pub(crate) const TRADE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);

/// 解析后端基址：配置优先，环境变量兜底；都没有 ⇒ 诚实失败。
fn trade_base(config: &NeobotConfig) -> Result<String, NtBotError> {
    let from_cfg = config.trade_api_url.trim();
    let base = if !from_cfg.is_empty() {
        from_cfg.to_owned()
    } else {
        std::env::var("NEOTRIX_TRADE_API_BASE")
            .unwrap_or_default()
            .trim()
            .to_owned()
    };
    if base.is_empty() {
        return Err(NtBotError::Invalid(
            "trade backend unset: set NEOTRIX_TRADE_API_BASE or trade_api_url".to_owned(),
        ));
    }
    Ok(base.trim_end_matches('/').to_owned())
}

/// 执行 `trade_call`：`{method, path, body?}` → core → 原样回体。
pub(crate) fn execute_trade_call(
    config: &NeobotConfig,
    call: &ToolCall,
) -> Result<ToolResult, NtBotError> {
    let method = call
        .args
        .get("method")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_uppercase();
    if method != "GET" && method != "POST" {
        return Err(NtBotError::Invalid(
            "trade_call requires method GET or POST".to_owned(),
        ));
    }
    let path = call
        .args
        .get("path")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim();
    if path.is_empty() {
        return Err(NtBotError::Invalid("trade_call requires {path}".to_owned()));
    }
    // 路由表 allowlist：未知路径直接拒绝，不透传（fail-closed）。
    if crate::nt_trade_routes::match_route(&method, path).is_none() {
        return Err(NtBotError::Invalid(format!(
            "unknown trade path for {method} {path}"
        )));
    }
    let base = trade_base(config)?;
    let url = format!("{base}{path}");
    let agent = ureq::AgentBuilder::new().timeout(TRADE_TIMEOUT).build();
    let body = call.args.get("body").cloned().unwrap_or_else(|| {
        serde_json::json!({})
    });
    let text = if method == "POST" {
        agent
            .post(&url)
            .send_json(body)
            .map_err(|e| map_ureq_err(&url, e))?
            .into_string()
            .map_err(|e| NtBotError::Io(format!("trade response read: {e}")))?
    } else {
        agent
            .get(&url)
            .call()
            .map_err(|e| map_ureq_err(&url, e))?
            .into_string()
            .map_err(|e| NtBotError::Io(format!("trade response read: {e}")))?
    };
    Ok(ToolResult {
        ok: true,
        output: text,
        truncated: false,
    })
}

/// ureq 错误映射：状态码 + 体一起带出来（core 的 4xx/5xx 体是诊断信息，
/// 吞掉等于撒谎说“工具坏了”）。
fn map_ureq_err(url: &str, err: ureq::Error) -> NtBotError {
    match err {
        ureq::Error::Status(code, resp) => {
            let body = resp.into_string().unwrap_or_else(|_| String::new());
            NtBotError::Invalid(format!("trade backend {code} for {url}: {body}"))
        }
        other => NtBotError::Io(format!("trade request to {url}: {other}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read as _, Write as _};

    /// 桩 core：读完请求头 + `Content-Length` 体再回固定 JSON（200）。
    /// 先读全再回 —— 提前 close 会让客户端写 body 时吃 RST（macOS 下读端
    /// 报 EINVAL，并行负载必现；GET 无体故此前偶发只炸 POST）。
    fn stub_core() -> (std::net::SocketAddr, std::thread::JoinHandle<()>) {
        fn content_len(head: &str) -> usize {
            head.lines()
                .filter_map(|l| l.split_once(':'))
                .find(|(k, _)| k.trim().eq_ignore_ascii_case("content-length"))
                .and_then(|(_, v)| v.trim().parse().ok())
                .unwrap_or(0)
        }
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let handle = std::thread::spawn(move || {
            for stream in listener.incoming().take(8) {
                let mut stream = stream.expect("accept");
                stream
                    .set_read_timeout(Some(std::time::Duration::from_secs(5)))
                    .expect("timeout");
                let mut buf = vec![0u8; 65536];
                let mut got = 0usize;
                let mut need = usize::MAX;
                while got < buf.len() {
                    match stream.read(&mut buf[got..]) {
                        Ok(0) => break,
                        Ok(n) => {
                            got += n;
                            if need == usize::MAX {
                                if let Some(p) = buf[..got]
                                    .windows(4)
                                    .position(|w| w == b"\r\n\r\n")
                                {
                                    let head = String::from_utf8_lossy(&buf[..p]);
                                    need = p + 4 + content_len(&head);
                                }
                            }
                            if got >= need {
                                break;
                            }
                        }
                        Err(_) => break,
                    }
                }
                let req = String::from_utf8_lossy(&buf[..got]).into_owned();
                let first = req.lines().next().unwrap_or("").to_owned();
                let body = serde_json::json!({"echo": first}).to_string();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(resp.as_bytes());
            }
        });
        (addr, handle)
    }

    fn cfg_for(addr: std::net::SocketAddr) -> NeobotConfig {
        NeobotConfig {
            trade_api_url: format!("http://{addr}"),
            ..Default::default()
        }
    }

    fn call(method: &str, path: &str, body: Option<serde_json::Value>) -> ToolCall {
        let mut args = serde_json::json!({"method": method, "path": path});
        if let Some(b) = body {
            args["body"] = b;
        }
        ToolCall {
            id: "t".to_owned(),
            name: crate::nt_types::ToolName::TradeCall,
            args,
        }
    }

    /// GET 透传：方法/路径/串原样到桩，后端体原样回。
    #[test]
    fn get_透传方法路径() {
        let (addr, _srv) = stub_core();
        let out = execute_trade_call(&cfg_for(addr), &call("GET", "/v1/trade/dashboard", None))
            .expect("exec");
        assert!(out.ok);
        assert!(
            out.output.contains("GET /v1/trade/dashboard"),
            "桩应收到原样请求行：{}",
            out.output
        );
    }

    /// POST 带体透传 + `{id}` 模板路径放行。
    #[test]
    fn post_带体与参数路径放行() {
        let (addr, _srv) = stub_core();
        let out = execute_trade_call(
            &cfg_for(addr),
            &call(
                "POST",
                "/v1/trade/customers/abc-123/contacts",
                Some(serde_json::json!({"name": "Li"})),
            ),
        )
        .expect("exec");
        assert!(out.output.contains("POST /v1/trade/customers/abc-123/contacts"));
    }

    /// 未知路径 fail-closed（不发出任何网络请求）。
    #[test]
    fn unknown_path_直接拒绝() {
        let cfg = NeobotConfig {
            trade_api_url: "http://127.0.0.1:9".to_owned(),
            ..Default::default()
        };
        let err = execute_trade_call(&cfg, &call("POST", "/v1/trade/nope", None))
            .expect_err("未知路径须拒");
        assert!(err.to_string().contains("unknown trade path"));
    }

    /// 方法与表不一致拒绝（如对只读路径 POST）。
    #[test]
    fn method_mismatch_拒绝() {
        let cfg = NeobotConfig {
            trade_api_url: "http://127.0.0.1:9".to_owned(),
            ..Default::default()
        };
        let err = execute_trade_call(&cfg, &call("DELETE", "/v1/trade/quotes", None))
            .expect_err("非法方法须拒");
        assert!(err.to_string().contains("GET or POST"));
    }

    /// 未设后端诚实失败（表内路径也拒，不悬挂）。
    #[test]
    fn unset_backend_诚实失败() {
        let cfg = NeobotConfig::default();
        let err = execute_trade_call(&cfg, &call("GET", "/v1/trade/dashboard", None))
            .expect_err("无后端须失败");
        assert!(err.to_string().contains("trade backend unset"));
    }
}

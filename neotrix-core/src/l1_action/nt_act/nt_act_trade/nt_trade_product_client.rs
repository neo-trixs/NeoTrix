//! 贸易产品（独立仓 `nt-trade`）的**薄 HTTP 端口** —— agent 跨进程驱动产品数据。
//!
//! # 为什么是这个形态（2026-10-21 用户裁定「agent 直接驱动产品数据」）
//!
//! 贸易数据由**产品**拥有（独立部署、独立 SQLite、自己的 API 与规则）。
//! NeoTrix 侧要驱动它，只有三条路：
//!
//! 1. **共享产品库文件** —— 两个写者争同一个 SQLite，且 NeoTrix 会耦合产品的
//!    表结构 ⇒ 迁移一改就断。否决。
//! 2. **把产品的域代码搬进 NeoTrix** —— 规则会出现两份（产品一份、仓内一份），
//!    产品就此失去独立交付能力。否决。
//! 3. **走产品的 API**（本模块）—— 产品是唯一事实源，NeoTrix 侧只做传输。
//!
//! ⇒ 本模块是**端口**，不是适配器：里面**没有一条业务规则**，
//! **不复制**产品的 DTO/状态机/金额口径，**不做缓存**（缓存会与事实漂移），
//! 只是一次 HTTP 取数 + 把产品的 JSON 原样带走。
//!
//! # 失败语义（fail-closed）
//!
//! - 未配置（`TRADE_API_URL` / `TRADE_API_TOKEN` 缺一）⇒ [`ProductError::NotConfigured`]
//!   ⇒ 派发面**明确报错**，**绝不**回退成「空列表」（空列表会被读成「没有待办」，
//!   是最危险的假成功）。
//! - 产品不可达 / 非 2xx / 响应不是 JSON ⇒ 各自一种错误，**都带上下文的原文**。
//!
//! # 环境变量
//!
//! - `TRADE_API_URL` —— 产品 API 根地址（如 `https://trade.example.com`）。
//! - `TRADE_API_TOKEN` —— 产品的 Bearer 令牌（**不进日志**）。

use serde_json::Value;

/// 端口的错误类型（自有错误，不混用 anyhow/Box<dyn Error>）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProductError {
    /// 未配置产品地址或令牌 ⇒ 派发面必须 fail-closed。
    NotConfigured,
    /// 传输层失败（连不上、超时、TLS 失败等）。
    Transport(String),
    /// 产品回了非 2xx（带状态码与响应体片段，便于定位）。
    Status { code: u16, body: String },
    /// 响应体不是可解析的 JSON。
    Decode(String),
}

impl std::fmt::Display for ProductError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ProductError::NotConfigured => write!(
                f,
                "产品未配置：设 TRADE_API_URL 与 TRADE_API_TOKEN 后才可驱动产品数据"
            ),
            ProductError::Transport(e) => write!(f, "产品不可达：{e}"),
            ProductError::Status { code, body } => {
                write!(f, "产品回 {code}：{body}")
            }
            ProductError::Decode(e) => write!(f, "产品响应不是 JSON：{e}"),
        }
    }
}

impl std::error::Error for ProductError {}

/// 响应体里最多保留多少字符进错误信息（够定位，不把整库倒进日志）。
const ERROR_BODY_LIMIT: usize = 400;

/// 贸易产品的 API 客户端（只读端口）。
///
/// 只提供 GET：**端口不做写**。产品里的写操作（建合同、推进信用证）走产品自己的
/// 业务入口与审计链，不从 agent 这侧旁路写入。
#[derive(Debug)]
pub struct ProductApi {
    base: String,
    token: String,
    client: reqwest::Client,
}

impl ProductApi {
    /// 产品地址的环境变量名。
    pub const ENV_URL: &'static str = "TRADE_API_URL";
    /// 产品令牌的环境变量名。
    pub const ENV_TOKEN: &'static str = "TRADE_API_TOKEN";

    /// 从环境变量构造；缺配置 ⇒ [`ProductError::NotConfigured`]（**不猜默认值**）。
    pub fn from_env() -> Result<Self, ProductError> {
        let base = std::env::var(Self::ENV_URL).unwrap_or_default();
        let token = std::env::var(Self::ENV_TOKEN).unwrap_or_default();
        if base.trim().is_empty() || token.trim().is_empty() {
            return Err(ProductError::NotConfigured);
        }
        Self::new(base, token)
    }

    /// 显式构造（测试与嵌入式调用用）。
    pub fn new(base: impl Into<String>, token: impl Into<String>) -> Result<Self, ProductError> {
        let base = base.into();
        let token = token.into();
        if base.trim().is_empty() || token.trim().is_empty() {
            return Err(ProductError::NotConfigured);
        }
        let client = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(20))
            .build()
            .map_err(|e| ProductError::Transport(e.to_string()))?;
        Ok(Self {
            base: base.trim_end_matches('/').to_string(),
            token,
            client,
        })
    }

    /// 产品 API 根地址（不含令牌）。
    pub fn base(&self) -> &str {
        &self.base
    }

    /// 取一个 GET 端点，返回产品的 JSON（**原样**，不做字段重命名）。
    pub async fn get_json(
        &self,
        path: &str,
        query: &[(String, String)],
    ) -> Result<Value, ProductError> {
        let url = format!("{}{}", self.base, path);
        let mut request = self.client.get(&url).bearer_auth(&self.token);
        for (key, value) in query {
            request = request.query(&[(key.as_str(), value.as_str())]);
        }
        let response = request
            .send()
            .await
            .map_err(|e| ProductError::Transport(e.to_string()))?;
        let status = response.status();
        let body = response
            .text()
            .await
            .map_err(|e| ProductError::Transport(e.to_string()))?;
        if !status.is_success() {
            let clipped: String = body.chars().take(ERROR_BODY_LIMIT).collect();
            return Err(ProductError::Status {
                code: status.as_u16(),
                body: clipped,
            });
        }
        serde_json::from_str(&body).map_err(|e| ProductError::Decode(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};

    /// 起一个极小的 HTTP 响应器（只回一个固定响应）⇒ 测试不依赖网络。
    fn spawn_mock(status: &str, body: &str) -> (String, std::thread::JoinHandle<()>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let body = body.to_string();
        let status = status.to_string();
        let handle = std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 2048];
                let _ = stream.read(&mut buf);
                let response = format!(
                    "HTTP/1.1 {status}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes());
                let _ = stream.flush();
            }
        });
        (format!("http://{addr}"), handle)
    }

    #[test]
    fn 缺配置就是缺配置_不猜默认值() {
        let err = ProductApi::new("", "token").expect_err("空地址必须被拒");
        assert_eq!(err, ProductError::NotConfigured);
        let err = ProductApi::new("http://127.0.0.1:1", "  ").expect_err("空令牌必须被拒");
        assert_eq!(err, ProductError::NotConfigured);
    }

    #[tokio::test]
    async fn 取到的是产品原样的_json() {
        let (base, handle) = spawn_mock("200 OK", r#"[{"kind":"credit","next_action":"present"}]"#);
        let api = ProductApi::new(base, "tok").expect("构造");
        let value = api
            .get_json("/v1/queue", &[("limit".to_string(), "50".to_string())])
            .await
            .expect("取队列");
        assert_eq!(value[0]["next_action"], "present");
        handle.join().expect("mock 收尾");
    }

    #[tokio::test]
    async fn 非二xx带着状态码与响应体() {
        let (base, handle) = spawn_mock("403 Forbidden", r#"{"error":"forbidden"}"#);
        let api = ProductApi::new(base, "tok").expect("构造");
        let err = api.get_json("/v1/queue", &[]).await.expect_err("403 必须报错");
        match err {
            ProductError::Status { code, body } => {
                assert_eq!(code, 403);
                assert!(body.contains("forbidden"), "错误体要带上下文：{body}");
            }
            other => panic!("错误类型不对：{other:?}"),
        }
        handle.join().expect("mock 收尾");
    }

    #[tokio::test]
    async fn 响应不是_json就是解码失败() {
        let (base, handle) = spawn_mock("200 OK", "not json at all");
        let api = ProductApi::new(base, "tok").expect("构造");
        let err = api.get_json("/v1/queue", &[]).await.expect_err("非 JSON 必须报错");
        assert!(matches!(err, ProductError::Decode(_)), "错误类型不对：{err:?}");
        handle.join().expect("mock 收尾");
    }

    #[tokio::test]
    async fn 连不上就是传输错误_不是空列表() {
        // 借一个必然没人监听的端口（先绑后放，端口即失效）。
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        drop(listener);
        let api = ProductApi::new(format!("http://{addr}"), "tok").expect("构造");
        let err = api.get_json("/v1/queue", &[]).await.expect_err("连不上必须报错");
        assert!(
            matches!(err, ProductError::Transport(_)),
            "错误类型不对：{err:?}"
        );
    }
}

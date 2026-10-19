#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::State;
use axum::http::StatusCode;
use axum::response::sse::{Event, Sse};
use axum::response::{IntoResponse, Json, Response};
use axum::routing::{get, post};
use axum::Router;
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;
use tokio_stream::wrappers::ReceiverStream;

use super::analyzer::TrafficAnalyzer;
use crate::l3_embodiment::l1_facade::{
    FinishReason, GatewayV2, LlmRequest, LlmResponse, Message, Role, Tool, Usage,
};

#[derive(Debug, Clone)]
pub struct ApiProxyConfig {
    pub listen_addr: String,
    pub upstream_timeout: Duration,
    /// ⛔ **未接线规格**（nt-unwired-spec）：本字段零读点 ——
    ///    功能已**声明**但读者未实现。⛔ **不要删**（删掉即销毁规格）。
    pub debug: bool,
}

impl Default for ApiProxyConfig {
    fn default() -> Self {
        Self {
            listen_addr: "127.0.0.1:8082".into(),
            upstream_timeout: Duration::from_secs(360),
            debug: false,
        }
    }
}

#[derive(Clone)]
struct AppState {
    gateway: Arc<GatewayV2>,
    analyzer: Arc<Mutex<TrafficAnalyzer>>,
}

pub struct ApiProxy {
    config: ApiProxyConfig,
    gateway: Arc<GatewayV2>,
    analyzer: Arc<Mutex<TrafficAnalyzer>>,
}

impl ApiProxy {
    pub fn new(config: ApiProxyConfig, gateway: Arc<GatewayV2>) -> Self {
        Self {
            config,
            gateway,
            analyzer: Arc::new(Mutex::new(TrafficAnalyzer::new())),
        }
    }

    pub fn analyzer(&self) -> Arc<Mutex<TrafficAnalyzer>> {
        self.analyzer.clone()
    }

    pub async fn start(&self) -> Result<(), String> {
        let state = AppState {
            gateway: self.gateway.clone(),
            analyzer: self.analyzer.clone(),
        };

        let app = Router::new()
            .route("/health", get(health_handler))
            .route("/v1/models", get(models_handler))
            .route("/v1/messages", post(messages_handler))
            .with_state(state);

        let addr = self.config.listen_addr.clone();
        let listener = tokio::net::TcpListener::bind(&addr)
            .await
            .map_err(|e| format!("bind {}: {}", addr, e))?;

        println!("[api-proxy] L7 API proxy on {}", addr);

        axum::serve(listener, app)
            .await
            .map_err(|e| format!("serve: {}", e))
    }
}

#[derive(Debug, Deserialize)]
struct AnthropicRequest {
    model: String,
    messages: Vec<AnthropicMessage>,
    max_tokens: u32,
    #[serde(default)]
    tools: Vec<AnthropicTool>,
    #[serde(default)]
    stream: bool,
    #[serde(default)]
    temperature: Option<f32>,
    #[serde(default)]
    system: Option<String>,
    #[serde(default)]
    metadata: Option<HashMap<String, String>>,
    #[serde(default)]
    stop_sequences: Vec<String>,
}

#[derive(Debug, Deserialize)]
struct AnthropicMessage {
    role: String,
    content: String,
}

#[derive(Debug, Deserialize)]
struct AnthropicTool {
    name: String,
    description: Option<String>,
    #[serde(default)]
    input_schema: serde_json::Value,
}

#[derive(Debug, Serialize)]
struct AnthropicResponse {
    id: String,
    #[serde(rename = "type")]
    resp_type: String,
    role: String,
    content: Vec<AnthropicContent>,
    model: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    stop_reason: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    stop_sequence: Option<String>,
    usage: AnthropicUsage,
}

#[derive(Debug, Serialize)]
struct AnthropicContent {
    #[serde(rename = "type")]
    content_type: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<String>,
}

#[derive(Debug, Serialize)]
struct AnthropicUsage {
    input_tokens: u32,
    output_tokens: u32,
    /// Anthropic 原生 `cache_read_input_tokens`：命中 prompt cache 的输入。
    /// 恒序列化（无缓存时为零）—— 客户端按字段存在性记账，⛔ 不得 skip。
    cache_read_input_tokens: u32,
    /// Anthropic 原生 `cache_creation_input_tokens`：重新写入 cache 的输入。
    cache_creation_input_tokens: u32,
}

#[derive(Debug, Serialize)]
struct AnthropicModel {
    #[serde(rename = "type")]
    model_type: String,
    id: String,
    display_name: String,
    created_at: String,
}

#[derive(Debug, Serialize)]
struct HealthResponse {
    status: String,
    uptime: String,
    providers: usize,
    sessions: usize,
    version: String,
}

async fn health_handler(State(state): State<AppState>) -> Json<HealthResponse> {
    let sessions = {
        let a = state.analyzer.lock().await;
        a.total_sessions()
    };

    Json(HealthResponse {
        status: "ok".into(),
        uptime: "running".into(),
        providers: 0,
        sessions,
        version: "neotrix-api-proxy/0.1".into(),
    })
}

async fn models_handler(State(_state): State<AppState>) -> Json<Vec<AnthropicModel>> {
    let models = vec![
        AnthropicModel {
            model_type: "model".into(),
            id: "claude-sonnet-4-6".into(),
            display_name: "Claude Sonnet 4.6".into(),
            created_at: "2026-01-01T00:00:00Z".into(),
        },
        AnthropicModel {
            model_type: "model".into(),
            id: "claude-opus-4-7".into(),
            display_name: "Claude Opus 4.7".into(),
            created_at: "2026-01-01T00:00:00Z".into(),
        },
        AnthropicModel {
            model_type: "model".into(),
            id: "claude-haiku-4-5".into(),
            display_name: "Claude Haiku 4.5".into(),
            created_at: "2026-01-01T00:00:00Z".into(),
        },
    ];
    Json(models)
}

fn to_internal_role(role: &str) -> Role {
    match role {
        "user" => Role::User,
        "assistant" => Role::Assistant,
        _ => Role::User,
    }
}

fn to_anthropic_request(req: AnthropicRequest) -> LlmRequest {
    let mut messages: Vec<Message> = req
        .messages
        .into_iter()
        .map(|m| Message::new(to_internal_role(&m.role), &m.content))
        .collect();

    if let Some(sys) = req.system {
        messages.insert(
            0,
            Message {
                role: Role::System,
                content: sys,
                tool_calls: None,
                tool_call_id: None,
            },
        );
    }

    let tools: Vec<Tool> = req
        .tools
        .into_iter()
        .map(|t| Tool {
            name: t.name,
            description: t.description.unwrap_or_default(),
            input_schema: t.input_schema,
        })
        .collect();

    LlmRequest {
        model: req.model,
        messages,
        temperature: req.temperature,
        max_tokens: req.max_tokens,
        tools,
        image_data: None,
        thinking_budget: None,
        provider_params: HashMap::new(),
        constraint_json: None,
        structured_output: None,
        cacheable_prefix_tokens: None,
    }
}

/// 内部归一化 `Usage` → Anthropic 原生 usage 口径。
///
/// **单一映射源**：非流式响应体与流式 `message_delta` 同用此函数，防口径漂移。
/// Anthropic 原生语义（`anthropic.rs::parse_usage` 的逆映射）：
/// - `input_tokens` = 新鲜输入 = `prompt - cache_read - cache_write`
///   （saturating —— 畸形上游 cache 之和 > prompt 时不下溢不 panic）；
/// - cache 两字段原样搬出；总量守恒：三者之和 == 内部 `prompt_tokens`（未畸形时）。
fn to_anthropic_usage(u: &Usage) -> AnthropicUsage {
    AnthropicUsage {
        input_tokens: u
            .prompt_tokens
            .saturating_sub(u.cache_read_tokens)
            .saturating_sub(u.cache_write_tokens),
        output_tokens: u.completion_tokens,
        cache_read_input_tokens: u.cache_read_tokens,
        cache_creation_input_tokens: u.cache_write_tokens,
    }
}

fn to_anthropic_response(resp: &LlmResponse, model: &str) -> AnthropicResponse {
    let stop_reason = match resp.finish_reason {
        FinishReason::Stop => Some("end_turn".into()),
        FinishReason::Length => Some("max_tokens".into()),
        FinishReason::Tool => Some("tool_use".into()),
        _ => None,
    };

    AnthropicResponse {
        id: format!("msg_{:x}", rand::random::<u64>()),
        resp_type: "message".into(),
        role: "assistant".into(),
        content: vec![AnthropicContent {
            content_type: "text".into(),
            text: Some(resp.content.clone()),
        }],
        model: model.to_string(),
        stop_reason,
        stop_sequence: None,
        usage: to_anthropic_usage(&resp.usage),
    }
}

async fn messages_handler(
    State(state): State<AppState>,
    Json(body): Json<AnthropicRequest>,
) -> Result<Response, (StatusCode, Json<serde_json::Value>)> {
    let is_stream = body.stream;
    let model = body.model.clone();

    let internal = to_anthropic_request(body);

    let session_id = {
        let mut a = state.analyzer.lock().await;
        let body_text = format!("{:?}", internal);
        let headers = vec![
            ("x-api-key".into(), "***".into()),
            ("content-type".into(), "application/json".into()),
        ];
        a.capture_request(
            &format!("api-proxy:{}", internal.model),
            8082,
            "POST",
            "/v1/messages",
            &headers,
            body_text.as_bytes(),
        )
    };

    if is_stream {
        return handle_stream(state, internal, model, session_id).await;
    }

    match state.gateway.complete_with_selection(&internal).await {
        Ok(selection) => {
            let mut a = state.analyzer.lock().await;
            let resp_text = serde_json::to_string(&selection.response).unwrap_or_default();
            a.capture_response(session_id, 200, "OK", &[], resp_text.as_bytes());

            let anthropic = to_anthropic_response(&selection.response, &model);
            Ok(Json(anthropic).into_response())
        }
        Err(e) => {
            let mut a = state.analyzer.lock().await;
            a.capture_response(session_id, 500, "Error", &[], format!("{:?}", e).as_bytes());

            let err_body = serde_json::json!({
                "error": {
                    "type": "api_error",
                    "message": format!("{:?}", e)
                }
            });
            Err((StatusCode::INTERNAL_SERVER_ERROR, Json(err_body)))
        }
    }
}

async fn handle_stream(
    state: AppState,
    request: LlmRequest,
    model: String,
    session_id: u64,
) -> Result<Response, (StatusCode, Json<serde_json::Value>)> {
    match state.gateway.stream_complete_with_selection(&request).await {
        Ok(rx) => {
            let a2 = state.analyzer.clone();

            let (tx, rx_out) =
                tokio::sync::mpsc::channel::<Result<Event, std::convert::Infallible>>(64);

            tokio::spawn(relay_stream_to_sse(rx, tx, model, a2, session_id));

            let stream = Sse::new(ReceiverStream::new(rx_out)).keep_alive(
                axum::response::sse::KeepAlive::new().interval(Duration::from_secs(15)),
            );

            Ok(stream.into_response())
        }
        Err(e) => {
            let err_body = serde_json::json!({
                "error": { "type": "api_error", "message": format!("{:?}", e) }
            });
            Err((StatusCode::INTERNAL_SERVER_ERROR, Json(err_body)))
        }
    }
}

/// gateway 流式 chunk → Anthropic SSE 事件转发（从 `handle_stream` 的 spawn 闭包
/// 原样搬出，使记账接线（usage 捕获 → message_delta 回传）可被单测覆盖）。
///
/// 泛型 `E` 仅用于 `{:?}` 错误格式化，不绑定 L1 `LlmError` 具体类型 —— 测试可用
/// 本地错误桩覆盖错误路径，无需构造真实网关。
async fn relay_stream_to_sse<E: std::fmt::Debug>(
    mut rx: tokio::sync::mpsc::Receiver<Result<LlmResponse, E>>,
    tx: tokio::sync::mpsc::Sender<Result<Event, std::convert::Infallible>>,
    model: String,
    analyzer: Arc<Mutex<TrafficAnalyzer>>,
    session_id: u64,
) {
    let _ = tx
        .send(Ok(Event::default().event("message_start").data(
            r#"{"type":"message_start","message":{"id":"msg_","type":"message","role":"assistant","content":[],"model":""#.to_string()
            + &serde_json::to_string(&model).unwrap_or_default() + r#""}}"#,
        )))
        .await;

    let mut full_content = String::new();
    // 全链末块契约：usage 只在 `total_tokens > 0` 的收尾块携带（中间块恒零）；
    // 观测后的尾零块不得覆盖真值；全程未观测保持零 —— 不臆造
    // （与 `anthropic.rs` `dead_stream_terminal_usage` 同纪律）。
    let mut observed_usage: Option<Usage> = None;

    while let Some(chunk) = rx.recv().await {
        match chunk {
            Ok(partial) => {
                if partial.usage.total_tokens > 0 {
                    observed_usage = Some(partial.usage);
                }
                full_content.push_str(&partial.content);
                let _ = tx
                    .send(Ok(Event::default().event("content_block_delta").data(
                        serde_json::json!({
                            "type": "content_block_delta",
                            "index": 0,
                            "delta": {
                                "type": "text_delta",
                                "text": partial.content
                            }
                        })
                        .to_string(),
                    )))
                    .await;
            }
            Err(e) => {
                let _ = tx
                    .send(Ok(Event::default().event("error").data(format!(
                        "{{\"type\":\"error\",\"error\":\"{:?}\"}}",
                        e
                    ))))
                    .await;
                break;
            }
        }
    }

    // 记账回传：与响应体同口径（`to_anthropic_usage` 单一源）。零观测时全零。
    let delta_usage = to_anthropic_usage(&observed_usage.unwrap_or_default());
    let _ = tx
        .send(Ok(Event::default().event("message_delta").data(
            serde_json::json!({
                "type": "message_delta",
                "delta": {
                    "stop_reason": "end_turn",
                    "stop_sequence": null
                },
                "usage": serde_json::to_value(&delta_usage).unwrap_or_default()
            })
            .to_string(),
        )))
        .await;

    {
        let mut a = analyzer.lock().await;
        a.capture_response(session_id, 200, "OK", &[], full_content.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l2_perception::nt_core_llm::Usage;

    #[test]
    fn test_to_internal_role() {
        assert_eq!(to_internal_role("user"), Role::User);
        assert_eq!(to_internal_role("assistant"), Role::Assistant);
        assert_eq!(to_internal_role("system"), Role::User);
    }

    #[test]
    fn test_to_anthropic_req() {
        let ext = AnthropicRequest {
            model: "claude-sonnet-4-6".into(),
            messages: vec![AnthropicMessage {
                role: "user".into(),
                content: "hello".into(),
            }],
            max_tokens: 4096,
            tools: vec![],
            stream: false,
            temperature: Some(0.7),
            system: Some("be helpful".into()),
            metadata: None,
            stop_sequences: vec![],
        };
        let internal = to_anthropic_request(ext);
        assert_eq!(internal.model, "claude-sonnet-4-6");
        assert_eq!(internal.messages.len(), 2);
        assert!(internal.messages[0].content.contains("helpful"));
        assert_eq!(internal.messages[1].content, "hello");
    }

    #[test]
    fn test_api_proxy_config_default() {
        let cfg = ApiProxyConfig::default();
        assert_eq!(cfg.listen_addr, "127.0.0.1:8082");
        assert_eq!(cfg.upstream_timeout, Duration::from_secs(360));
    }

    #[test]
    fn test_to_anthropic_response() {
        let resp = LlmResponse {
            content: "Hello, I'm Claude.".into(),
            finish_reason: FinishReason::Stop,
            usage: Usage {
                prompt_tokens: 10,
                completion_tokens: 5,
                total_tokens: 15,
                // 2026-09-27: 测试桩, 无真实缓存, 恒 0。
                cache_read_tokens: 0,
                cache_write_tokens: 0,
                provider_cost_usd: None,
            },
            model: "claude-sonnet-4-6".into(),
            tool_calls: None,
            reasoning: None,
        };
        let anthropic = to_anthropic_response(&resp, "claude-sonnet-4-6");
        assert_eq!(anthropic.role, "assistant");
        assert_eq!(anthropic.stop_reason.as_deref(), Some("end_turn"));
        assert!(!anthropic.content.is_empty());
        assert_eq!(
            anthropic.content[0].text.as_deref(),
            Some("Hello, I'm Claude.")
        );
    }

    // ── 2026-10-19 第 2 轮（代理层 token 记账）回归 ─────────────────────────

    /// 解析 SSE 线格式文本中的 `data:` 帧（语义断言用；axum `Event` 无公开读回
    /// getter，故经 `into_response` + `to_bytes` 取真实线格式）。
    fn sse_data_frames(text: &str) -> Vec<serde_json::Value> {
        text.lines()
            .filter_map(|line| line.strip_prefix("data: "))
            .filter_map(|data| serde_json::from_str(data).ok())
            .collect()
    }

    /// relay 输出通道 → SSE 线格式文本；顺带等待 relay 任务收束。
    async fn drain_sse(
        rx_out: tokio::sync::mpsc::Receiver<Result<Event, std::convert::Infallible>>,
        relay: tokio::task::JoinHandle<()>,
    ) -> String {
        let stream = Sse::new(ReceiverStream::new(rx_out)).keep_alive(
            axum::response::sse::KeepAlive::new().interval(Duration::from_secs(15)),
        );
        let resp = stream.into_response();
        let bytes = axum::body::to_bytes(resp.into_body(), usize::MAX)
            .await
            .expect("collect SSE body");
        relay.await.expect("relay task joins");
        String::from_utf8_lossy(&bytes).to_string()
    }

    fn text_chunk(content: &str, usage: Usage) -> LlmResponse {
        LlmResponse {
            content: content.to_string(),
            finish_reason: FinishReason::Unknown,
            usage,
            model: "claude-unit".into(),
            tool_calls: None,
            reasoning: None,
        }
    }

    /// 回归锁（第 2 轮缺陷 1）：非流式 usage 必须区分回传
    /// `cache_read_input_tokens` / `cache_creation_input_tokens`。
    /// 修复前红：usage 只剩 input_tokens/output_tokens —— 缓存两字段整体丢失，
    /// 且 input_tokens 直接拿 prompt（混计缓存），Anthropic 客户端侧缓存记账不可见。
    #[test]
    fn test_to_anthropic_response_preserves_cache_usage_breakdown() {
        let resp = LlmResponse {
            content: "hi".into(),
            finish_reason: FinishReason::Stop,
            usage: Usage {
                prompt_tokens: 1003,
                completion_tokens: 50,
                total_tokens: 1053,
                cache_read_tokens: 900,
                cache_write_tokens: 100,
                provider_cost_usd: None,
            },
            model: "claude-unit".into(),
            tool_calls: None,
            reasoning: None,
        };
        let anthropic = to_anthropic_response(&resp, "claude-unit");
        let usage = serde_json::to_value(&anthropic)
            .expect("serialize anthropic response")["usage"]
            .clone();

        assert_eq!(usage["cache_read_input_tokens"].as_u64(), Some(900));
        assert_eq!(usage["cache_creation_input_tokens"].as_u64(), Some(100));
        assert_eq!(usage["output_tokens"].as_u64(), Some(50));
        // Anthropic 原生语义：input_tokens 只计「未命中缓存」的新鲜输入
        // （total_input = input + cache_read + cache_creation，见 anthropic.rs parse_usage 文档）。
        assert_eq!(usage["input_tokens"].as_u64(), Some(3));
        // 总量不丢：input + cache_read + cache_creation == 内部 prompt。
        let total_input = usage["input_tokens"].as_u64().unwrap_or(0)
            + usage["cache_read_input_tokens"].as_u64().unwrap_or(0)
            + usage["cache_creation_input_tokens"].as_u64().unwrap_or(0);
        assert_eq!(total_input, 1003, "输入总量不得因拆分丢失");
    }

    /// 无缓存 / 畸形上游两态：零填充不炸；cache 之和 > prompt 时 saturating 不下溢。
    #[test]
    fn test_to_anthropic_usage_zero_and_saturating() {
        let no_cache = LlmResponse {
            content: "hi".into(),
            finish_reason: FinishReason::Stop,
            usage: Usage {
                prompt_tokens: 42,
                completion_tokens: 7,
                total_tokens: 49,
                cache_read_tokens: 0,
                cache_write_tokens: 0,
                provider_cost_usd: None,
            },
            model: "m".into(),
            tool_calls: None,
            reasoning: None,
        };
        let usage = serde_json::to_value(&to_anthropic_response(&no_cache, "m"))
            .expect("serialize")["usage"]
            .clone();
        assert_eq!(usage["input_tokens"].as_u64(), Some(42));
        assert_eq!(usage["cache_read_input_tokens"].as_u64(), Some(0));
        assert_eq!(usage["cache_creation_input_tokens"].as_u64(), Some(0));

        let malformed = LlmResponse {
            usage: Usage {
                prompt_tokens: 10,
                completion_tokens: 1,
                total_tokens: 11,
                cache_read_tokens: 8,
                cache_write_tokens: 5,
                provider_cost_usd: None,
            },
            ..no_cache
        };
        let usage = serde_json::to_value(&to_anthropic_response(&malformed, "m"))
            .expect("serialize")["usage"]
            .clone();
        assert_eq!(
            usage["input_tokens"].as_u64(),
            Some(0),
            "cache 之和 > prompt（畸形上游）时 saturating，不下溢不 panic"
        );
    }

    /// 回归锁（第 2 轮缺陷 2）：流式 message_delta 必须回传真实 usage ——
    /// 输入侧（input/cache）与输出侧（output）取自网关流末块（全链末块契约：
    /// usage 只在 `total_tokens > 0` 的收尾块携带；中间块恒零，尾零块不得覆盖真值），
    /// 且与非流式同一映射（单一源）。
    /// 修复前红：message_delta 硬编码 `output_tokens: 0`，输入侧计数整体消失。
    #[tokio::test]
    async fn test_relay_stream_message_delta_carries_real_usage() {
        let analyzer = Arc::new(Mutex::new(TrafficAnalyzer::new()));
        let session_id = {
            let mut a = analyzer.lock().await;
            a.capture_request("api-proxy:claude-unit", 8082, "POST", "/v1/messages", &[], b"{}")
        };

        let (tx_in, rx_in) = tokio::sync::mpsc::channel::<Result<LlmResponse, &'static str>>(8);
        let (tx_out, rx_out) =
            tokio::sync::mpsc::channel::<Result<Event, std::convert::Infallible>>(64);
        let relay = tokio::spawn(relay_stream_to_sse(
            rx_in,
            tx_out,
            "claude-unit".into(),
            analyzer,
            session_id,
        ));

        let terminal_usage = Usage {
            prompt_tokens: 1003,
            completion_tokens: 50,
            total_tokens: 1053,
            cache_read_tokens: 900,
            cache_write_tokens: 100,
            provider_cost_usd: None,
        };
        tx_in
            .send(Ok(text_chunk("Hel", Usage::default())))
            .await
            .expect("send 1");
        tx_in
            .send(Ok(text_chunk("lo", Usage::default())))
            .await
            .expect("send 2");
        tx_in
            .send(Ok(text_chunk("", terminal_usage)))
            .await
            .expect("send 3");
        // 尾零块（观测后的空块）不得覆盖已观测真值。
        tx_in
            .send(Ok(text_chunk("", Usage::default())))
            .await
            .expect("send 4");
        drop(tx_in);

        let sse_text = drain_sse(rx_out, relay).await;
        assert!(
            sse_text.contains("event: message_start"),
            "message_start 必须存在: {sse_text}"
        );

        let frames = sse_data_frames(&sse_text);
        let text: String = frames
            .iter()
            .filter(|v| v["type"].as_str() == Some("content_block_delta"))
            .filter_map(|v| v["delta"]["text"].as_str())
            .collect();
        assert_eq!(text, "Hello", "内容增量必须原样透传");

        let md = frames
            .iter()
            .find(|v| v["type"].as_str() == Some("message_delta"))
            .expect("message_delta 必须存在");
        let u = &md["usage"];
        assert_eq!(u["output_tokens"].as_u64(), Some(50), "output 取自末块真实值");
        assert_eq!(u["cache_read_input_tokens"].as_u64(), Some(900));
        assert_eq!(u["cache_creation_input_tokens"].as_u64(), Some(100));
        assert_eq!(
            u["input_tokens"].as_u64(),
            Some(3),
            "input = prompt - cache_read - cache_write（原生新鲜输入）"
        );

        // 与非流式同一映射（单一源）。
        let non_stream = serde_json::to_value(&to_anthropic_response(
            &text_chunk("", terminal_usage),
            "claude-unit",
        ))
        .expect("serialize");
        assert_eq!(u, &non_stream["usage"], "流式与非流式 usage 必须同口径");
    }

    /// 零观测不臆造（与 anthropic.rs `dead_stream_terminal_usage` 同纪律）：
    /// 全程无 usage 块时 message_delta 的 usage 保持零。
    #[tokio::test]
    async fn test_relay_stream_zero_observation_stays_zero() {
        let analyzer = Arc::new(Mutex::new(TrafficAnalyzer::new()));
        let (tx_in, rx_in) = tokio::sync::mpsc::channel::<Result<LlmResponse, &'static str>>(8);
        let (tx_out, rx_out) =
            tokio::sync::mpsc::channel::<Result<Event, std::convert::Infallible>>(64);
        let relay = tokio::spawn(relay_stream_to_sse(
            rx_in,
            tx_out,
            "claude-unit".into(),
            analyzer,
            1,
        ));

        tx_in
            .send(Ok(text_chunk("hi", Usage::default())))
            .await
            .expect("send");
        drop(tx_in);

        let frames = sse_data_frames(&drain_sse(rx_out, relay).await);
        let u = frames
            .iter()
            .find(|v| v["type"].as_str() == Some("message_delta"))
            .map(|v| v["usage"].clone())
            .expect("message_delta 必须存在");
        assert_eq!(u["output_tokens"].as_u64(), Some(0));
        assert_eq!(u["input_tokens"].as_u64(), Some(0));
    }

    /// 错误路径：error 帧透传后仍以 message_delta 收尾（保持既有结构），
    /// 且不因错误回传臆造 usage。
    #[tokio::test]
    async fn test_relay_stream_error_emits_error_event_and_terminal() {
        let analyzer = Arc::new(Mutex::new(TrafficAnalyzer::new()));
        let (tx_in, rx_in) = tokio::sync::mpsc::channel::<Result<LlmResponse, &'static str>>(8);
        let (tx_out, rx_out) =
            tokio::sync::mpsc::channel::<Result<Event, std::convert::Infallible>>(64);
        let relay = tokio::spawn(relay_stream_to_sse(
            rx_in,
            tx_out,
            "claude-unit".into(),
            analyzer,
            1,
        ));

        tx_in
            .send(Ok(text_chunk("hi", Usage::default())))
            .await
            .expect("send");
        tx_in.send(Err("boom")).await.expect("send err");
        drop(tx_in);

        let sse_text = drain_sse(rx_out, relay).await;
        assert!(
            sse_text.contains("event: error"),
            "error 帧必须透传: {sse_text}"
        );
        // 错误帧 data 经 `{:?}` 拼串对带引号错误文本不保证是合法 JSON
        // （预存在行为，非本轮记账范围，见交接遗留）⇒ 只按线格式断言收尾帧存在。
        assert!(
            sse_text.contains("event: message_delta"),
            "错误后仍以 message_delta 收尾（既有结构）: {sse_text}"
        );
    }
}

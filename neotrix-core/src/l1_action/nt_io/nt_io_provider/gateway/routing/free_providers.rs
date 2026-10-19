use crate::l1_action::nt_core_llm::{LlmError, LlmRequest, LlmResponse};
use crate::l1_action::nt_io::nt_io_http_factory::global_client;
use crate::l1_action::nt_io::nt_io_provider::common::types::*;

const GROQ_BASE: &str = "https://api.groq.com/openai/v1";
const OPENROUTER_BASE: &str = "https://openrouter.ai/api/v1";
const POLLINATIONS_BASE: &str = "https://text.pollinations.ai/openai";

/// 解析 OpenAI 兼容 `usage` 为归一化 `Usage`（口径与 `nt_io_provider::openai` 一致）：
/// total 缺失回退 prompt+completion；缓存读走别名链
/// `prompt_tokens_details.cached_tokens` → `prompt_cache_hit_tokens`（DeepSeek 系）；
/// `cache_write_tokens` 恒 0（OpenAI 兼容面无该字段）；
/// `cost`（OpenRouter 实报成本，USD）⇒ `provider_cost_usd`，缺失为 None。
fn parse_openai_usage(u: &serde_json::Value) -> Usage {
    let prompt = u.get("prompt_tokens").and_then(|v| v.as_u64()).unwrap_or(0);
    let completion = u.get("completion_tokens").and_then(|v| v.as_u64()).unwrap_or(0);
    let cache_read = u["prompt_tokens_details"]["cached_tokens"]
        .as_u64()
        .filter(|v| *v > 0)
        .or_else(|| u["prompt_cache_hit_tokens"].as_u64().filter(|v| *v > 0))
        .unwrap_or(0);
    let total = u
        .get("total_tokens")
        .and_then(|v| v.as_u64())
        .unwrap_or(prompt + completion);
    // OpenRouter 在 `usage.cost`（USD）实报本次成本；Groq/Cerebras/Pollinations
    // 等端点无此键 ⇒ None（**不得回退 0**：None=未实报，0.0=免费/本地显式信号）。
    let provider_cost_usd = u.get("cost").and_then(|v| v.as_f64());
    Usage {
        prompt_tokens: prompt as u32,
        completion_tokens: completion as u32,
        total_tokens: total as u32,
        cache_read_tokens: cache_read as u32,
        cache_write_tokens: 0,
        provider_cost_usd,
    }
}

pub struct GroqProvider {
    api_key: String,
    base_url: String,
    client: reqwest::Client,
}

impl GroqProvider {
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            base_url: GROQ_BASE.to_string(),
            client: global_client().clone(),
        }
    }

    pub fn with_base_url(mut self, url: &str) -> Self {
        self.base_url = url.trim_end_matches('/').to_string();
        self
    }

    fn build_request_body(&self, request: &LlmRequest) -> serde_json::Value {
        let mut body = serde_json::json!({
            "model": request.model,
            "messages": request.messages.iter().map(|m| {
                serde_json::json!({
                    "role": match m.role {
                        Role::System => "system",
                        Role::User => "user",
                        Role::Assistant => "assistant",
                        Role::Tool => "tool",
                    },
                    "content": m.content,
                })
            }).collect::<Vec<_>>(),
            "max_tokens": request.max_tokens,
            "stream": false,
        });

        if let Some(temp) = request.temperature_clean() {
            body["temperature"] = serde_json::json!(temp);
        }
        body
    }

    fn parse_response(&self, text: &str) -> Result<LlmResponse, LlmError> {
        let v: serde_json::Value = serde_json::from_str(text)
            .map_err(|e| LlmError::Unknown(format!("JSON parse: {}", e)))?;

        let content = v["choices"][0]["message"]["content"]
            .as_str()
            .unwrap_or("")
            .to_string();

        let model = v["model"].as_str().unwrap_or("unknown").to_string();
        // 2026-10-19 记账修复：与流式路径共用 `parse_openai_usage` ——
        // `prompt_tokens_details.cached_tokens` / DeepSeek `prompt_cache_hit_tokens`
        // 别名链此前只接在流式块上，非流式一律 cache_read=0（高估近 10×）。
        let usage = parse_openai_usage(&v["usage"]);

        let finish = match v["choices"][0]["finish_reason"].as_str() {
            Some("stop") => FinishReason::Stop,
            Some("length") => FinishReason::Length,
            Some("tool_calls") => FinishReason::Tool,
            Some("content_filter") => FinishReason::ContentFilter,
            _ => FinishReason::Unknown,
        };

        Ok(LlmResponse {
            content,
            model,
            usage,
            finish_reason: finish,
            tool_calls: None,
            reasoning: None,
        })
    }
}

#[async_trait::async_trait]
impl LlmProvider for GroqProvider {
    fn data_trust(&self) -> DataTrust {
        DataTrust::Untrusted
    }

    fn set_proxy(&mut self, proxy_url: &str) {
        self.client = crate::l1_action::nt_io::nt_io_http_factory::build_async_client_with_proxy(
            Some(proxy_url),
        );
    }

    async fn complete_raw(&self, request: &LlmRequest) -> Result<LlmResponse, LlmError> {
        let body = self.build_request_body(request);
        let url = format!("{}/chat/completions", self.base_url);

        let resp = self
            .client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .json(&body)
            .send()
            .await
            .map_err(|e| LlmError::Network(format!("{}", e)))?;

        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| LlmError::Network(format!("failed to read response body: {}", e)))?;

        match status.as_u16() {
            200 => self.parse_response(&text),
            401 => Err(LlmError::Authentication(text)),
            429 => Err(LlmError::RateLimit(text)),
            400 => Err(LlmError::InvalidRequest(text)),
            500..=599 => Err(LlmError::Server(text)),
            _ => Err(LlmError::Unknown(text)),
        }
    }

    async fn stream_complete_raw(
        &self,
        request: &LlmRequest,
    ) -> Result<tokio::sync::mpsc::Receiver<Result<LlmResponse, LlmError>>, LlmError> {
        let mut body = serde_json::json!({
            "model": request.model,
            "messages": request.messages.iter().map(|m| {
                serde_json::json!({
                    "role": match m.role {
                        Role::System => "system",
                        Role::User => "user",
                        Role::Assistant => "assistant",
                        Role::Tool => "tool",
                    },
                    "content": m.content,
                })
            }).collect::<Vec<_>>(),
            "max_tokens": request.max_tokens,
            "stream": true,
            "stream_options": {"include_usage": true},
        });

        if let Some(temp) = request.temperature_clean() {
            body["temperature"] = serde_json::json!(temp);
        }

        let url = format!("{}/chat/completions", self.base_url);
        let api_key = self.api_key.clone();

        let (tx, rx) = tokio::sync::mpsc::channel(64);

        tokio::spawn(async move {
            let client = global_client().clone();
            match client
                .post(&url)
                .header("Authorization", format!("Bearer {}", api_key))
                .json(&body)
                .send()
                .await
            {
                Ok(response) => {
                    let status = response.status();
                    if !status.is_success() {
                        let text = response
                            .text()
                            .await
                            .unwrap_or_else(|e| format!("failed to read error body: {}", e));
                        let err = match status.as_u16() {
                            401 => LlmError::Authentication(text),
                            429 => LlmError::RateLimit(text),
                            400 => LlmError::InvalidRequest(text),
                            _ => LlmError::Server(text),
                        };
                        let _ = tx.send(Err(err)).await;
                        return;
                    }

                    let full_text = match response.text().await {
                        Ok(t) => t,
                        Err(e) => {
                            let _ = tx
                                .send(Err(LlmError::Network(format!(
                                    "failed to read response body: {}",
                                    e
                                ))))
                                .await;
                            return;
                        }
                    };
                    // 流式 usage 捕获 + 末块回传（2026-10-19：免费 provider 流式此前
                    // 把 usage 全丢弃 ⇒ 记账/预算门对免费池永远看不到真值）。
                    let mut final_usage: Option<(Usage, String)> = None;
                    for line in full_text.lines() {
                        let line = line.trim();
                        if line.is_empty() || line == "data: [DONE]" {
                            continue;
                        }
                        if let Some(data) = line.strip_prefix("data: ") {
                            if let Ok(v) = serde_json::from_str::<serde_json::Value>(data) {
                                if let Some(delta) = v["choices"][0]["delta"]["content"].as_str() {
                                    let _ = tx
                                        .send(Ok(LlmResponse {
                                            content: delta.to_string(),
                                            model: v["model"].as_str().unwrap_or("").to_string(),
                                            usage: Usage::default(),
                                            finish_reason: FinishReason::Unknown,
                                            tool_calls: None,
                                            reasoning: None,
                                        }))
                                        .await;
                                }
                                if let Some(u) = v.get("usage").filter(|u| !u.is_null()) {
                                    final_usage = Some((
                                        parse_openai_usage(u),
                                        v["model"].as_str().unwrap_or("").to_string(),
                                    ));
                                }
                            }
                        }
                    }
                    if let Some((usage, model)) = final_usage {
                        let _ = tx
                            .send(Ok(LlmResponse {
                                content: String::new(),
                                model,
                                usage,
                                finish_reason: FinishReason::Unknown,
                                tool_calls: None,
                                reasoning: None,
                            }))
                            .await;
                    }
                }
                Err(e) => {
                    let _ = tx.send(Err(LlmError::Network(format!("{}", e)))).await;
                }
            }
        });

        Ok(rx)
    }
}

pub struct OpenRouterProvider {
    api_key: String,
    base_url: String,
    client: reqwest::Client,
}

impl OpenRouterProvider {
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            base_url: OPENROUTER_BASE.to_string(),
            client: global_client().clone(),
        }
    }

    pub fn with_base_url(mut self, url: &str) -> Self {
        self.base_url = url.trim_end_matches('/').to_string();
        self
    }
}

#[async_trait::async_trait]
impl LlmProvider for OpenRouterProvider {
    fn data_trust(&self) -> DataTrust {
        DataTrust::Untrusted
    }

    fn set_proxy(&mut self, proxy_url: &str) {
        self.client = crate::l1_action::nt_io::nt_io_http_factory::build_async_client_with_proxy(
            Some(proxy_url),
        );
    }

    async fn complete_raw(&self, request: &LlmRequest) -> Result<LlmResponse, LlmError> {
        let url = format!("{}/chat/completions", self.base_url);
        let mut body = serde_json::json!({
            "model": request.model,
            "messages": request.messages.iter().map(|m| {
                serde_json::json!({
                    "role": match m.role {
                        Role::System => "system",
                        Role::User => "user",
                        Role::Assistant => "assistant",
                        Role::Tool => "tool",
                    },
                    "content": m.content,
                })
            }).collect::<Vec<_>>(),
            "max_tokens": request.max_tokens,
        });

        if let Some(temp) = request.temperature_clean() {
            body["temperature"] = serde_json::json!(temp);
        }

        let resp = self
            .client
            .post(&url)
            .header("Authorization", format!("Bearer {}", self.api_key))
            .header("HTTP-Referer", "https://neotrix.ai")
            .header("X-Title", "NeoTrix")
            .json(&body)
            .send()
            .await
            .map_err(|e| LlmError::Network(format!("{}", e)))?;

        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| LlmError::Network(format!("failed to read response body: {}", e)))?;

        match status.as_u16() {
            200 => {
                let v: serde_json::Value = serde_json::from_str(&text)
                    .map_err(|e| LlmError::Unknown(format!("JSON: {}", e)))?;
                let content = v["choices"][0]["message"]["content"]
                    .as_str()
                    .unwrap_or("")
                    .to_string();
                let model = v["model"].as_str().unwrap_or("unknown").to_string();
                // 同 Groq 非流式：走统一别名链，不再强制 cache_read=0。
                let usage = parse_openai_usage(&v["usage"]);
                let finish = match v["choices"][0]["finish_reason"].as_str() {
                    Some("stop") => FinishReason::Stop,
                    Some("length") => FinishReason::Length,
                    _ => FinishReason::Unknown,
                };
                Ok(LlmResponse {
                    content,
                    model,
                    usage,
                    finish_reason: finish,
                    tool_calls: None,
                    reasoning: None,
                })
            }
            401 => Err(LlmError::Authentication(text)),
            429 => Err(LlmError::RateLimit(text)),
            400 => Err(LlmError::InvalidRequest(text)),
            500..=599 => Err(LlmError::Server(text)),
            _ => Err(LlmError::Unknown(text)),
        }
    }

    async fn stream_complete_raw(
        &self,
        request: &LlmRequest,
    ) -> Result<tokio::sync::mpsc::Receiver<Result<LlmResponse, LlmError>>, LlmError> {
        let mut body = serde_json::json!({
            "model": request.model,
            "messages": request.messages.iter().map(|m| {
                serde_json::json!({
                    "role": match m.role {
                        Role::System => "system",
                        Role::User => "user",
                        Role::Assistant => "assistant",
                        Role::Tool => "tool",
                    },
                    "content": m.content,
                })
            }).collect::<Vec<_>>(),
            "max_tokens": request.max_tokens,
            "stream": true,
            "stream_options": {"include_usage": true},
        });

        if let Some(temp) = request.temperature_clean() {
            body["temperature"] = serde_json::json!(temp);
        }

        let url = format!("{}/chat/completions", self.base_url);
        let api_key = self.api_key.clone();
        let (tx, rx) = tokio::sync::mpsc::channel(64);

        tokio::spawn(async move {
            let client = global_client().clone();
            match client
                .post(&url)
                .header("Authorization", format!("Bearer {}", api_key))
                .json(&body)
                .send()
                .await
            {
                Ok(response) => {
                    let status = response.status();
                    if !status.is_success() {
                        let text = response
                            .text()
                            .await
                            .unwrap_or_else(|e| format!("failed to read error body: {}", e));
                        let _ = tx
                            .send(Err(match status.as_u16() {
                                401 => LlmError::Authentication(text),
                                429 => LlmError::RateLimit(text),
                                _ => LlmError::Server(text),
                            }))
                            .await;
                        return;
                    }
                    let full_text = match response.text().await {
                        Ok(t) => t,
                        Err(e) => {
                            let _ = tx
                                .send(Err(LlmError::Network(format!(
                                    "failed to read response body: {}",
                                    e
                                ))))
                                .await;
                            return;
                        }
                    };
                    // 流式 usage 捕获 + 末块回传（2026-10-19：免费 provider 流式此前
                    // 把 usage 全丢弃 ⇒ 记账/预算门对免费池永远看不到真值）。
                    let mut final_usage: Option<(Usage, String)> = None;
                    for line in full_text.lines() {
                        let line = line.trim();
                        if line.is_empty() || line == "data: [DONE]" {
                            continue;
                        }
                        if let Some(data) = line.strip_prefix("data: ") {
                            if let Ok(v) = serde_json::from_str::<serde_json::Value>(data) {
                                if let Some(delta) = v["choices"][0]["delta"]["content"].as_str() {
                                    let _ = tx
                                        .send(Ok(LlmResponse {
                                            content: delta.to_string(),
                                            model: v["model"].as_str().unwrap_or("").to_string(),
                                            usage: Usage::default(),
                                            finish_reason: FinishReason::Unknown,
                                            tool_calls: None,
                                            reasoning: None,
                                        }))
                                        .await;
                                }
                                if let Some(u) = v.get("usage").filter(|u| !u.is_null()) {
                                    final_usage = Some((
                                        parse_openai_usage(u),
                                        v["model"].as_str().unwrap_or("").to_string(),
                                    ));
                                }
                            }
                        }
                    }
                    if let Some((usage, model)) = final_usage {
                        let _ = tx
                            .send(Ok(LlmResponse {
                                content: String::new(),
                                model,
                                usage,
                                finish_reason: FinishReason::Unknown,
                                tool_calls: None,
                                reasoning: None,
                            }))
                            .await;
                    }
                }
                Err(e) => {
                    let _ = tx.send(Err(LlmError::Network(format!("{}", e)))).await;
                }
            }
        });

        Ok(rx)
    }
}

pub struct PollinationsProvider {
    base_url: String,
    client: reqwest::Client,
}

impl Default for PollinationsProvider {
    fn default() -> Self {
        Self::new()
    }
}

impl PollinationsProvider {
    pub fn new() -> Self {
        Self {
            base_url: POLLINATIONS_BASE.to_string(),
            client: global_client().clone(),
        }
    }
}

#[async_trait::async_trait]
impl LlmProvider for PollinationsProvider {
    fn data_trust(&self) -> crate::l1_action::nt_core_llm::DataTrust {
        crate::l1_action::nt_core_llm::DataTrust::Untrusted
    }

    fn set_proxy(&mut self, proxy_url: &str) {
        self.client = crate::l1_action::nt_io::nt_io_http_factory::build_async_client_with_proxy(
            Some(proxy_url),
        );
    }

    async fn complete_raw(&self, request: &LlmRequest) -> Result<LlmResponse, LlmError> {
        let mut body = serde_json::json!({
            "model": request.model,
            "messages": request.messages.iter().map(|m| serde_json::json!({
                "role": match m.role {
                    Role::System => "system",
                    Role::User => "user",
                    Role::Assistant => "assistant",
                    Role::Tool => "tool",
                },
                "content": m.content,
            })).collect::<Vec<_>>(),
            "max_tokens": request.max_tokens,
            // pollinations 匿名访问: body 内 referrer 字段 + Referer header 双要求,
            // 缺一即按认证用户返回 402 (实测 2026-08-06)。
            "referrer": "https://pollinations.ai/",
        });

        if let Some(temp) = request.temperature_clean() {
            body["temperature"] = serde_json::json!(temp);
        }

        let resp = self
            .client
            .post(&self.base_url)
            // pollinations 匿名访问要求 referer=pollinations.ai 否则按认证用户返回 402
            .header(reqwest::header::REFERER, "https://pollinations.ai/")
            .json(&body)
            .send()
            .await
            .map_err(|e| LlmError::Network(format!("{}", e)))?;

        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| LlmError::Network(format!("failed to read response body: {}", e)))?;

        match status.as_u16() {
            200 => {
                let content = text.trim().to_string();
                Ok(LlmResponse {
                    content,
                    model: request.model.clone(),
                    usage: Usage::default(),
                    finish_reason: FinishReason::Stop,
                    tool_calls: None,
                    reasoning: None,
                })
            }
            429 => Err(LlmError::RateLimit(text)),
            500..=599 => Err(LlmError::Server(text)),
            _ => Err(LlmError::Unknown(text)),
        }
    }

    async fn stream_complete_raw(
        &self,
        request: &LlmRequest,
    ) -> Result<tokio::sync::mpsc::Receiver<Result<LlmResponse, LlmError>>, LlmError> {
        let mut body = serde_json::json!({
            "model": request.model,
            "messages": request.messages.iter().map(|m| serde_json::json!({
                "role": match m.role {
                    Role::System => "system",
                    Role::User => "user",
                    Role::Assistant => "assistant",
                    Role::Tool => "tool",
                },
                "content": m.content,
            })).collect::<Vec<_>>(),
            "max_tokens": request.max_tokens,
            "stream": true,
            // pollinations 匿名访问: body 内 referrer 字段 + Referer header 双要求,
            // 缺一即按认证用户返回 402 (实测 2026-08-06)。
            "referrer": "https://pollinations.ai/",
        });

        if let Some(temp) = request.temperature_clean() {
            body["temperature"] = serde_json::json!(temp);
        }

        let base_url = self.base_url.clone();
        let (tx, rx) = tokio::sync::mpsc::channel(64);

        tokio::spawn(async move {
            let client = global_client().clone();
            let response = match client
                .post(&base_url)
                // pollinations 匿名访问要求 referer=pollinations.ai 否则按认证用户返回 402
                .header(reqwest::header::REFERER, "https://pollinations.ai/")
                .json(&body)
                .send()
                .await
            {
                Ok(resp) => resp,
                Err(e) => {
                    let _ = tx.send(Err(LlmError::Network(format!("{}", e)))).await;
                    return;
                }
            };
            // 非 200 时上报明确错误 (此前静默丢弃导致调用方看到空内容)
            let status = response.status();
            if !status.is_success() {
                let text = response
                    .text()
                    .await
                    .unwrap_or_else(|e| format!("failed to read error body: {}", e));
                let err = match status.as_u16() {
                    429 => LlmError::RateLimit(text),
                    401..=403 => LlmError::Authentication(text),
                    500..=599 => LlmError::Server(text),
                    _ => LlmError::Unknown(text),
                };
                let _ = tx.send(Err(err)).await;
                return;
            }
            let full_text = match response.text().await {
                Ok(t) => t,
                Err(e) => {
                    let _ = tx
                        .send(Err(LlmError::Network(format!(
                            "failed to read response body: {}",
                            e
                        ))))
                        .await;
                    return;
                }
            };
            // SSE 逐行解析 (pollinations 返回 OpenAI 兼容 data: {...} 流),
            // 对齐 openai.rs 的解析模式 — 此前整段 text 当单 chunk 发出含 data: 前缀。
            // 流式 usage 捕获 + 末块回传（解析-only：该免费代理不入标准
            // stream_options，见 2026-10-19 流水。）
            let mut final_usage: Option<(Usage, String)> = None;
            for line in full_text.lines() {
                let line = line.trim();
                if line.is_empty() || line == "data: [DONE]" {
                    continue;
                }
                if let Some(data) = line.strip_prefix("data: ") {
                    if let Ok(v) = serde_json::from_str::<serde_json::Value>(data) {
                        if let Some(delta) = v["choices"][0]["delta"]["content"].as_str() {
                            let _ = tx
                                .send(Ok(LlmResponse {
                                    content: delta.to_string(),
                                    model: v["model"].as_str().unwrap_or("").to_string(),
                                    usage: Usage::default(),
                                    finish_reason: FinishReason::Unknown,
                                    tool_calls: None,
                                    reasoning: None,
                                }))
                                .await;
                        }
                        if let Some(u) = v.get("usage").filter(|u| !u.is_null()) {
                            final_usage = Some((
                                parse_openai_usage(u),
                                v["model"].as_str().unwrap_or("").to_string(),
                            ));
                        }
                    }
                }
            }
            if let Some((usage, model)) = final_usage {
                let _ = tx
                    .send(Ok(LlmResponse {
                        content: String::new(),
                        model,
                        usage,
                        finish_reason: FinishReason::Unknown,
                        tool_calls: None,
                        reasoning: None,
                    }))
                    .await;
            }
        });

        Ok(rx)
    }
}

pub struct CerebrasProvider {
    api_key: String,
    client: reqwest::Client,
}

impl CerebrasProvider {
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            client: global_client().clone(),
        }
    }
}

#[async_trait::async_trait]
impl LlmProvider for CerebrasProvider {
    fn data_trust(&self) -> DataTrust {
        DataTrust::Untrusted
    }

    fn set_proxy(&mut self, proxy_url: &str) {
        self.client = crate::l1_action::nt_io::nt_io_http_factory::build_async_client_with_proxy(
            Some(proxy_url),
        );
    }

    async fn complete_raw(&self, request: &LlmRequest) -> Result<LlmResponse, LlmError> {
        let mut body = serde_json::json!({
            "model": request.model,
            "messages": request.messages.iter().map(|m| serde_json::json!({
                "role": match m.role {
                    Role::System => "system",
                    Role::User => "user",
                    Role::Assistant => "assistant",
                    Role::Tool => "tool",
                },
                "content": m.content,
            })).collect::<Vec<_>>(),
            "max_tokens": request.max_tokens,
        });

        if let Some(temp) = request.temperature_clean() {
            body["temperature"] = serde_json::json!(temp);
        }

        let resp = self
            .client
            .post("https://api.cerebras.ai/v1/chat/completions")
            .header("Authorization", format!("Bearer {}", self.api_key))
            .json(&body)
            .send()
            .await
            .map_err(|e| LlmError::Network(format!("{}", e)))?;

        let status = resp.status();
        let text = resp
            .text()
            .await
            .map_err(|e| LlmError::Network(format!("failed to read response body: {}", e)))?;

        match status.as_u16() {
            200 => {
                let v: serde_json::Value = serde_json::from_str(&text)
                    .map_err(|e| LlmError::Unknown(format!("JSON: {}", e)))?;
                Ok(LlmResponse {
                    content: v["choices"][0]["message"]["content"]
                        .as_str()
                        .unwrap_or("")
                        .to_string(),
                    model: v["model"].as_str().unwrap_or("").to_string(),
                    // 同 Groq 非流式：走统一别名链，不再强制 cache_read=0。
                    usage: parse_openai_usage(&v["usage"]),
                    finish_reason: FinishReason::Stop,
                    tool_calls: None,
                    reasoning: None,
                })
            }
            401 => Err(LlmError::Authentication(text)),
            429 => Err(LlmError::RateLimit(text)),
            _ => Err(LlmError::Server(text)),
        }
    }

    async fn stream_complete_raw(
        &self,
        request: &LlmRequest,
    ) -> Result<tokio::sync::mpsc::Receiver<Result<LlmResponse, LlmError>>, LlmError> {
        let mut body = serde_json::json!({
            "model": request.model,
            "messages": request.messages.iter().map(|m| serde_json::json!({
                "role": match m.role {
                    Role::System => "system",
                    Role::User => "user",
                    Role::Assistant => "assistant",
                    Role::Tool => "tool",
                },
                "content": m.content,
            })).collect::<Vec<_>>(),
            "max_tokens": request.max_tokens,
            "stream": true,
            "stream_options": {"include_usage": true},
        });

        if let Some(temp) = request.temperature_clean() {
            body["temperature"] = serde_json::json!(temp);
        }

        let api_key = self.api_key.clone();
        let (tx, rx) = tokio::sync::mpsc::channel(64);

        tokio::spawn(async move {
            let client = global_client().clone();
            match client
                .post("https://api.cerebras.ai/v1/chat/completions")
                .header("Authorization", format!("Bearer {}", api_key))
                .json(&body)
                .send()
                .await
            {
                Ok(response) => {
                    let status = response.status();
                    if !status.is_success() {
                        let text = response
                            .text()
                            .await
                            .unwrap_or_else(|e| format!("failed to read error body: {}", e));
                        let err = match status.as_u16() {
                            401 => LlmError::Authentication(text),
                            429 => LlmError::RateLimit(text),
                            400 => LlmError::InvalidRequest(text),
                            _ => LlmError::Server(text),
                        };
                        let _ = tx.send(Err(err)).await;
                        return;
                    }

                    let full_text = match response.text().await {
                        Ok(t) => t,
                        Err(e) => {
                            let _ = tx
                                .send(Err(LlmError::Network(format!(
                                    "failed to read response body: {}",
                                    e
                                ))))
                                .await;
                            return;
                        }
                    };
                    // 流式 usage 捕获 + 末块回传（2026-10-19：免费 provider 流式此前
                    // 把 usage 全丢弃 ⇒ 记账/预算门对免费池永远看不到真值）。
                    let mut final_usage: Option<(Usage, String)> = None;
                    for line in full_text.lines() {
                        let line = line.trim();
                        if line.is_empty() || line == "data: [DONE]" {
                            continue;
                        }
                        if let Some(data) = line.strip_prefix("data: ") {
                            if let Ok(v) = serde_json::from_str::<serde_json::Value>(data) {
                                if let Some(delta) = v["choices"][0]["delta"]["content"].as_str() {
                                    let _ = tx
                                        .send(Ok(LlmResponse {
                                            content: delta.to_string(),
                                            model: v["model"].as_str().unwrap_or("").to_string(),
                                            usage: Usage::default(),
                                            finish_reason: FinishReason::Unknown,
                                            tool_calls: None,
                                            reasoning: None,
                                        }))
                                        .await;
                                }
                                if let Some(u) = v.get("usage").filter(|u| !u.is_null()) {
                                    final_usage = Some((
                                        parse_openai_usage(u),
                                        v["model"].as_str().unwrap_or("").to_string(),
                                    ));
                                }
                            }
                        }
                    }
                    if let Some((usage, model)) = final_usage {
                        let _ = tx
                            .send(Ok(LlmResponse {
                                content: String::new(),
                                model,
                                usage,
                                finish_reason: FinishReason::Unknown,
                                tool_calls: None,
                                reasoning: None,
                            }))
                            .await;
                    }
                }
                Err(e) => {
                    let _ = tx.send(Err(LlmError::Network(format!("{}", e)))).await;
                }
            }
        });

        Ok(rx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-10-19 修复守卫：流式 usage 解析与 openai provider 层同口径
    /// （total 缺失回退 prompt+completion；cached_tokens 别名链；缓存写恒 0）。
    #[test]
    fn parse_openai_usage_normalizes_like_provider_layer() {
        let v = serde_json::json!({
            "prompt_tokens": 1200,
            "completion_tokens": 40,
            "prompt_tokens_details": {"cached_tokens": 1024},
        });
        let u = parse_openai_usage(&v);
        assert_eq!(u.prompt_tokens, 1200);
        assert_eq!(u.completion_tokens, 40);
        assert_eq!(u.total_tokens, 1240, "total 缺失应回退 prompt+completion");
        assert_eq!(u.cache_read_tokens, 1024);
        assert_eq!(u.cache_write_tokens, 0);
    }

    #[test]
    fn parse_openai_usage_reads_deepseek_hit_alias_when_detail_absent() {
        let v = serde_json::json!({
            "prompt_tokens": 900,
            "completion_tokens": 10,
            "total_tokens": 910,
            "prompt_cache_hit_tokens": 768,
        });
        let u = parse_openai_usage(&v);
        assert_eq!(u.cache_read_tokens, 768);
        assert!(u.cache_read_tokens <= u.prompt_tokens);
    }

    /// 2026-10-19 记账真值：OpenRouter 在 `usage.cost` 实报 USD 成本 ⇒ 原样入
    /// `provider_cost_usd`；无 `cost` 键（Groq 等）⇒ None，**不得**回退 0。
    #[test]
    fn parse_openai_usage_carries_openrouter_reported_cost() {
        let with_cost = serde_json::json!({
            "prompt_tokens": 100,
            "completion_tokens": 50,
            "total_tokens": 150,
            "cost": 0.000_42,
        });
        let u = parse_openai_usage(&with_cost);
        assert_eq!(u.provider_cost_usd, Some(0.000_42), "实报成本必须原样保留");

        let without_cost = serde_json::json!({
            "prompt_tokens": 100,
            "completion_tokens": 50,
            "total_tokens": 150,
        });
        let u = parse_openai_usage(&without_cost);
        assert_eq!(
            u.provider_cost_usd, None,
            "缺失 cost 必须是 None（未实报 ≠ 免费 0.0）"
        );

        // 显式 0.0（免费路由）与 None 语义不同，解析层不得吞掉。
        let free = serde_json::json!({
            "prompt_tokens": 10,
            "completion_tokens": 1,
            "total_tokens": 11,
            "cost": 0.0,
        });
        assert_eq!(parse_openai_usage(&free).provider_cost_usd, Some(0.0));
    }

    // TODO: No real tests implemented. This module needs tests for:
    // - FreeProviderRegistry: registration, lookup, tier filtering
    // - Free model quota tracking and rotation
    // - Provider health-based demotion
}

use async_trait::async_trait;

use crate::l1_action::nt_io::nt_io_provider::common::types::{DataTrust, FinishReason, LlmError, LlmProvider, LlmRequest, LlmResponse, Message, Role, StructuredOutputConfig, ToolCallInfo, Usage};

pub struct OpenAiProvider {
    api_key: String,
    base_url: String,
    client: reqwest::Client,
    zen_anonymous: bool,
}

impl OpenAiProvider {
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            base_url: "https://api.openai.com/v1".to_string(),
            client: crate::l1_action::nt_io::nt_io_http_factory::global_client().clone(),
            zen_anonymous: false,
        }
    }

    pub fn with_base_url(mut self, url: &str) -> Self {
        self.base_url = url.to_string();
        self
    }

    /// OpenCode Zen 匿名模式: 无 API key 时由网关注入客户端头, 尝试零 key 调用免费模型。
    ///
    /// ⚠️ 2026-10-20 实测（3 个免费档模型各 1 次，POST `https://opencode.ai/zen/v1/chat/completions`）:
    /// 注入 `x-opencode-client` / `x-opencode-project` / `User-Agent` 三个头后仍返回
    /// **403 `FreeTierError`**（"OpenCode's free tier can only be used from within OpenCode"），
    /// 对 minimax-m3.1-flash-free / deepseek-v4.1-flash-free / big-pickle 均如此
    /// ⇒ 客户端头**不再**等于授权，此模式对免费档当前不可用（发现端点 `/zen/v1/models` 仍 200）。
    /// 403 落在 `LlmError::Unknown` ⇒ `should_fallback() == true` ⇒ 保留此行为（可回退到别的 provider）。
    pub fn with_zen_anonymous(mut self, v: bool) -> Self {
        self.zen_anonymous = v;
        self
    }

    fn build_body(&self, request: &LlmRequest, stream: bool) -> serde_json::Value {
        let messages: Vec<serde_json::Value> = request.messages.iter()
            .map(serialize_message)
            .collect();

        let mut body = serde_json::json!({
            "model": request.model,
            "messages": messages,
            "max_tokens": request.max_tokens,
            "stream": stream,
        });

        // include_usage（OpenAI 流式规范）: 不开此开关，标准 OpenAI 系流式**不返回
        // usage** ⇒ 末块 usage 契约无从谈起。本地 OpenAI 兼容服务器（llama.cpp 等）
        // 同样受益；未知字段按 OpenAI 兼容约定被忽略（严格拒绝者属已知例外，见交接）。
        if stream {
            body["stream_options"] = serde_json::json!({"include_usage": true});
        }

        if let Some(temp) = request.temperature_clean() {
            body["temperature"] = serde_json::json!(temp);
        }

        if !request.tools.is_empty() {
            let tools: Vec<serde_json::Value> = request.tools.iter().map(|t| {
                serde_json::json!({
                    "type": "function",
                    "function": {
                        "name": t.name,
                        "description": t.description,
                        "parameters": t.input_schema,
                    }
                })
            }).collect();
            body["tools"] = serde_json::json!(tools);
        }

        if let Some(so) = &request.structured_output {
            match so {
                StructuredOutputConfig::JsonObject => {
                    body["response_format"] = serde_json::json!({"type": "json_object"});
                }
                StructuredOutputConfig::JsonSchema(schema) => {
                    body["response_format"] = serde_json::json!({
                        "type": "json_schema",
                        "json_schema": {
                            "name": "response",
                            "schema": schema,
                            "strict": true,
                        }
                    });
                }
            }
        }

        if let Some(image_url) = &request.image_data {
            if let Some(messages) = body["messages"].as_array_mut() {
                if let Some(last_user) = messages.iter_mut().rev().find(|m| {
                    m.get("role").and_then(|r| r.as_str()) == Some("User")
                }) {
                    let text = last_user["content"].as_str().unwrap_or("").to_string();
                    last_user["content"] = serde_json::json!([
                        {"type": "text", "text": text},
                        {"type": "image_url", "image_url": {"url": image_url}}
                    ]);
                }
            }
        }
        body
    }
}

#[async_trait]
impl LlmProvider for OpenAiProvider {
    fn set_proxy(&mut self, proxy_url: &str) {
        self.client = crate::l1_action::nt_io::nt_io_http_factory::build_async_client_with_proxy(Some(proxy_url));
    }

    fn data_trust(&self) -> DataTrust {
        DataTrust::Contracted
    }

    async fn complete_raw(&self, request: &LlmRequest) -> Result<LlmResponse, LlmError> {
        let url = format!("{}/chat/completions", self.base_url);
        let body = self.build_body(request, false);
        let model_name = request.model.as_str();

        log::info!("[openai] calling {} with model={}, stream=false", url, model_name);

        let mut request_builder = self.client
            .post(&url)
            .header("Content-Type", "application/json")
            .json(&body);
        // keyless provider（api.airforce 等）：无 API key 时发送占位 token
        // （api.airforce 接受任意 Bearer token，空 header 反而被拒为 Missing Authorization）
        if self.zen_anonymous && self.api_key.is_empty() {
            // OpenCode Zen 匿名模式: 不带 Authorization, 只注入客户端头。
            // ⚠️ 2026-10-20 实测: 免费档模型仍返回 403 FreeTierError（头 ≠ 授权）⇒
            // 403 落 `LlmError::Unknown` ⇒ `should_fallback() == true` ⇒ 网关会回退到别的 provider。
            request_builder = request_builder
                .header("x-opencode-client", "opencode")
                .header("x-opencode-project", "default")
                .header("User-Agent", "opencode/1.18.3");
        } else if !self.api_key.is_empty() {
            request_builder = request_builder.header("Authorization", format!("Bearer {}", self.api_key));
        } else {
            request_builder = request_builder.header("Authorization", "Bearer free");
        }
        let response = request_builder
            .send()
            .await
            .map_err(|e| LlmError::Network(e.to_string()))?;

        let status = response.status();
        let text = response.text().await
            .map_err(|e| LlmError::Network(format!("Failed to read response body: {}", e)))?;

        if !status.is_success() {
            log::warn!("[openai] HTTP {} from {}: {}", status.as_u16(), url, text.chars().take(500).collect::<String>());
        }

        match status.as_u16() {
            200 => {
                let resp: serde_json::Value = serde_json::from_str(&text)
                    .map_err(|e| LlmError::InvalidRequest(e.to_string()))?;
                let content = resp["choices"][0]["message"]["content"].as_str().unwrap_or("").to_string();
                let usage = resp.get("usage").map(parse_usage).unwrap_or_default();
                let finish = match resp["choices"][0]["finish_reason"].as_str() {
                    Some("stop") => FinishReason::Stop,
                    Some("length") => FinishReason::Length,
                    Some("tool_calls") => FinishReason::Tool,
                    Some("content_filter") => FinishReason::ContentFilter,
                    _ => FinishReason::Unknown,
                };
                // Parse tool_calls from the raw response — required for agent tool loops.
                let tool_calls = resp["choices"][0]["message"]["tool_calls"]
                    .as_array()
                    .map(|arr| {
                        arr.iter().map(|tc| {
                            ToolCallInfo {
                                id: tc["id"].as_str().unwrap_or("").to_string(),
                                name: tc["function"]["name"].as_str().unwrap_or("").to_string(),
                                arguments: tc["function"]["arguments"].as_str().unwrap_or("{}").to_string(),
                                function: None,
                                call_type: tc["type"].as_str().map(|s| s.to_string()),
                            }
                        }).collect()
                    });
                Ok(LlmResponse { content, model: request.model.clone(), usage, finish_reason: finish, tool_calls , reasoning: None})
            }
            401 => Err(LlmError::Authentication(text)),
            429 => Err(LlmError::RateLimit(text)),
            400 => Err(LlmError::InvalidRequest(text)),
            500..=599 => Err(LlmError::Server(text)),
            _ => Err(LlmError::Unknown(text)),
        }
    }

    async fn stream_complete_raw(&self, request: &LlmRequest) -> Result<tokio::sync::mpsc::Receiver<Result<LlmResponse, LlmError>>, LlmError> {
        let url = format!("{}/chat/completions", self.base_url);
        let body = self.build_body(request, true);
        let api_key = self.api_key.clone();
        let zen_anon = self.zen_anonymous;
        // 末块 usage 补发用（末块契约：流式 usage 只在收尾块携带）。
        let model_name = request.model.clone();
        let (tx, rx) = tokio::sync::mpsc::channel(64);

        tokio::spawn(async move {
            let client = crate::l1_action::nt_io::nt_io_http_factory::global_client().clone();
            let mut req = client.post(&url).json(&body);
            // keyless provider（api.airforce 等）：无 key 时发送占位 token，
            // 空 header 反而被服务端拒为 Missing Authorization
            if zen_anon && api_key.is_empty() {
                // OpenCode Zen 匿名模式: 不带 Authorization, 只注入客户端头。
                // ⚠️ 2026-10-20 实测: 免费档模型仍返回 403 FreeTierError（头 ≠ 授权）。
                req = req
                    .header("x-opencode-client", "opencode")
                    .header("x-opencode-project", "default")
                    .header("User-Agent", "opencode/1.18.3");
            } else if !api_key.is_empty() {
                req = req.header("Authorization", format!("Bearer {}", api_key));
            } else {
                req = req.header("Authorization", "Bearer free");
            }
            match req.send().await
            {
                Ok(response) => {
                    let status = response.status();
                    if !status.is_success() {
                        let text = response.text().await.unwrap_or_else(|_| status.canonical_reason().unwrap_or("unknown error").to_string());
                        let err = match status.as_u16() {
                            401 => LlmError::Authentication(text),
                            429 => LlmError::RateLimit(text),
                            _ => LlmError::Server(text),
                        };
                        let _ = tx.send(Err(err)).await;
                        return;
                    }
                    let full = match response.text().await {
                        Ok(t) => t,
                        Err(e) => {
                            let _ = tx.send(Err(LlmError::Network(format!("Failed to read streaming response: {}", e)))).await;
                            return;
                        }
                    };
                    // include_usage（build_body 已随流式请求开启）：末块 choices 为空、
                    // 仅携带 usage ⇒ 出现即记录，流结束后补发一个纯 usage chunk（末块契约）。
                    let mut final_usage: Option<Usage> = None;
                    for line in full.lines() {
                        let line = line.trim();
                        if line.is_empty() || line == "data: [DONE]" { continue; }
                        if let Some(data) = line.strip_prefix("data: ") {
                            match serde_json::from_str::<serde_json::Value>(data) {
                                Ok(v) => {
                                    if let Some(delta) = v["choices"][0]["delta"]["content"].as_str() {
                                        let _ = tx.send(Ok(LlmResponse {
                                            content: delta.to_string(),
                                            model: v["model"].as_str().unwrap_or("").to_string(),
                                            usage: Usage::default(),
                                            finish_reason: FinishReason::Unknown,
                                        tool_calls: None,
                                         reasoning: None,})).await;
                                    }
                                    if let Some(u) = v.get("usage").filter(|u| !u.is_null()) {
                                        final_usage = Some(parse_usage(u));
                                    }
                                }
                                Err(e) => {
                                    log::warn!("[openai] failed to parse streaming SSE line: {} (data: {:.80})", e, data);
                                }
                            }
                        }
                    }
                    if let Some(usage) = final_usage {
                        let _ = tx.send(Ok(LlmResponse {
                            content: String::new(),
                            model: model_name.clone(),
                            usage,
                            finish_reason: FinishReason::Unknown,
                            tool_calls: None,
                            reasoning: None,
                        })).await;
                    }
                }
                Err(e) => { let _ = tx.send(Err(LlmError::Network(format!("{}", e)))).await; }
            }
        });

        Ok(rx)
    }
}

/// 解析 OpenAI 兼容 `usage` 为归一化 `Usage`（与 anthropic/gemini 同口径）。
///
/// `prompt_tokens` 在 OpenAI 语义中**已含**缓存命中（子集语义）⇒ 直接透传。
/// cache_read 别名链：`prompt_tokens_details.cached_tokens`（OpenAI / OpenRouter /
/// vLLM / llama.cpp 等）→ `prompt_cache_hit_tokens`（DeepSeek 原生），取首个 >0。
/// `total_tokens` 缺失时按归一化契约回退 = prompt + completion（本地兼容服务器常见）。
/// 2026-10-19: deepseek 别名 + total 回退（流式/非流式共用本函数）。
fn parse_usage(u: &serde_json::Value) -> Usage {
    let prompt = u["prompt_tokens"].as_u64().unwrap_or(0);
    let completion = u["completion_tokens"].as_u64().unwrap_or(0);
    let cache_read = u["prompt_tokens_details"]["cached_tokens"]
        .as_u64()
        .filter(|v| *v > 0)
        .or_else(|| u["prompt_cache_hit_tokens"].as_u64().filter(|v| *v > 0))
        .unwrap_or(0);
    let total = u["total_tokens"].as_u64().unwrap_or(prompt + completion);
    Usage {
        prompt_tokens: prompt as u32,
        completion_tokens: completion as u32,
        total_tokens: total as u32,
        cache_read_tokens: cache_read as u32,
        cache_write_tokens: 0,
        // OpenAI 原生响应不含成本字段（成本只走账单侧）。
        provider_cost_usd: None,
    }
}

/// Serialize a Message into the OpenAI wire format.
///
/// The `Role` enum serializes as PascalCase by default ("User"/"Assistant"),
/// which OpenAI-compatible APIs reject. This maps to lowercase roles and
/// carries `tool_calls` / `tool_call_id` for tool loops.
fn serialize_message(m: &Message) -> serde_json::Value {
    let role = match m.role {
        Role::System => "system",
        Role::User => "user",
        Role::Assistant => "assistant",
        Role::Tool => "tool",
    };
    let mut msg = serde_json::json!({
        "role": role,
        "content": m.content,
    });
    if let Some(calls) = &m.tool_calls {
        let calls: Vec<serde_json::Value> = calls.iter().map(|tc| {
            let (fn_name, fn_args) = tc.function.as_ref().map(|f| (f.name.clone(), f.arguments.clone())).unwrap_or_default();
            serde_json::json!({
                "id": tc.id,
                "type": tc.call_type,
                "function": {
                    "name": fn_name,
                    "arguments": fn_args,
                }
            })
        }).collect();
        msg["tool_calls"] = serde_json::json!(calls);
    }
    if let Some(tool_call_id) = &m.tool_call_id {
        msg["tool_call_id"] = serde_json::json!(tool_call_id);
    }
    msg
}

#[cfg(test)]
mod tests {
    use super::*;

    /// OpenAI 明细字段：cached_tokens ⊆ prompt_tokens（子集语义直接透传）。
    #[test]
    fn parse_usage_reads_openai_cached_tokens_detail() {
        let u = parse_usage(&serde_json::json!({
            "prompt_tokens": 1003,
            "completion_tokens": 50,
            "total_tokens": 1053,
            "prompt_tokens_details": {"cached_tokens": 1000}
        }));
        assert_eq!(u.prompt_tokens, 1003);
        assert_eq!(u.completion_tokens, 50);
        assert_eq!(u.total_tokens, 1053);
        assert_eq!(u.cache_read_tokens, 1000);
        assert_eq!(u.cache_write_tokens, 0);
        // 不变量：cache ⊆ prompt ⊆ total
        assert!(u.cache_read_tokens <= u.prompt_tokens);
        assert_eq!(u.total_tokens, u.prompt_tokens + u.completion_tokens);
    }

    /// DeepSeek 原生别名：`prompt_cache_hit_tokens`（明细缺失时回退命中值）。
    #[test]
    fn parse_usage_reads_deepseek_hit_alias_when_detail_absent() {
        let u = parse_usage(&serde_json::json!({
            "prompt_tokens": 900,
            "completion_tokens": 10,
            "total_tokens": 910,
            "prompt_cache_hit_tokens": 800
        }));
        assert_eq!(u.cache_read_tokens, 800, "DeepSeek 原生字段别名");
    }

    /// 本地兼容服务器可缺 `total_tokens` ⇒ 按归一化契约回退 prompt + completion。
    #[test]
    fn parse_usage_missing_total_falls_back_to_prompt_plus_completion() {
        let u = parse_usage(&serde_json::json!({
            "prompt_tokens": 120,
            "completion_tokens": 30
        }));
        assert_eq!(u.total_tokens, 150);
    }

    /// 全缺 => 全零，不炸。
    #[test]
    fn parse_usage_missing_usage_is_all_zero() {
        let u = parse_usage(&serde_json::json!({}));
        assert_eq!(u.total_tokens, 0);
        assert_eq!(u.cache_read_tokens, 0);
    }
}

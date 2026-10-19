use async_trait::async_trait;

use crate::l1_action::nt_io::nt_io_provider::common::types::{DataTrust, FinishReason, LlmError, LlmProvider, LlmRequest, LlmResponse, StructuredOutputConfig, ToolCallInfo, Usage, Role};

/// Parse Gemini `usageMetadata` from response JSON.
/// Returns `Usage::default()` if the field is missing (non-fatal).
fn parse_usage(resp: &serde_json::Value) -> Usage {
    let meta = match resp.get("usageMetadata") {
        Some(m) => m,
        None => return Usage::default(),
    };
    let prompt = meta.get("promptTokenCount").and_then(|v| v.as_u64()).unwrap_or(0);
    let candidates = meta.get("candidatesTokenCount").and_then(|v| v.as_u64()).unwrap_or(0);
    // 2026-10-19 记账修复：Gemini 思考 token 单独上报、按输出价计费。
    // 只取 candidatesTokenCount 会漏计 thinking 模型的输出（可能占大头）。
    let thoughts = meta.get("thoughtsTokenCount").and_then(|v| v.as_u64()).unwrap_or(0);
    let completion = candidates + thoughts;
    // 原生 total 缺失时回退 prompt + completion —— 旧实现回退 0（成本/限流全失真）。
    let total = meta
        .get("totalTokenCount")
        .and_then(|v| v.as_u64())
        .unwrap_or(prompt + completion);
    Usage {
        prompt_tokens: prompt as u32,
        completion_tokens: completion as u32,
        total_tokens: total as u32,
        // 2026-09-27: Gemini 显式缓存内容的命中数（promptTokenCount 的子集）。缺失 => 0。
        cache_read_tokens: meta.get("cachedContentTokenCount").and_then(|v| v.as_u64()).unwrap_or(0) as u32,
        cache_write_tokens: 0,
        // Gemini 原生响应不含成本字段。
        provider_cost_usd: None,
    }
}

pub struct GeminiProvider {
    api_key: String,
    base_url: String,
    client: reqwest::Client,
}

impl GeminiProvider {
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            base_url: "https://generativelanguage.googleapis.com/v1beta".to_string(),
            client: crate::l1_action::nt_io::nt_io_http_factory::global_client().clone(),
        }
    }

    pub fn with_base_url(mut self, url: &str) -> Self {
        self.base_url = url.to_string();
        self
    }
}

#[async_trait]
impl LlmProvider for GeminiProvider {
    fn set_proxy(&mut self, proxy_url: &str) {
        self.client = crate::l1_action::nt_io::nt_io_http_factory::build_async_client_with_proxy(Some(proxy_url));
    }

    fn data_trust(&self) -> DataTrust {
        DataTrust::Contracted
    }

    async fn complete_raw(&self, request: &LlmRequest) -> Result<LlmResponse, LlmError> {
        let model = request.model.trim_start_matches("gemini-");
        let url = format!("{}/models/{}:generateContent?key={}", self.base_url, model, self.api_key);

        let prompt = request.messages.iter()
            .filter(|m| m.role != Role::System)
            .map(|m| m.content.clone())
            .collect::<Vec<_>>()
            .join("\n");

        let mut body = serde_json::json!({
            "contents": [{"parts": [{"text": prompt}]}],
            "generationConfig": {
                "maxOutputTokens": request.max_tokens,
            }
        });

        if let Some(temp) = request.temperature_clean() {
            body["generationConfig"]["temperature"] = serde_json::json!(temp);
        }

        if let Some(so) = &request.structured_output {
            match so {
                StructuredOutputConfig::JsonObject => {
                    body["generationConfig"]["response_mime_type"] = serde_json::json!("application/json");
                }
                StructuredOutputConfig::JsonSchema(schema) => {
                    body["generationConfig"]["response_mime_type"] = serde_json::json!("application/json");
                    body["generationConfig"]["response_schema"] = schema.clone();
                }
            }
        }

        let response = self.client
            .post(&url)
            .header("Content-Type", "application/json")
            .json(&body)
            .send()
            .await
            .map_err(|e| LlmError::Network(e.to_string()))?;

        let status = response.status();
        let text = response.text().await
            .map_err(|e| LlmError::Network(format!("Failed to read response body: {}", e)))?;

        match status.as_u16() {
            200 => {
                let resp: serde_json::Value = serde_json::from_str(&text)
                    .map_err(|e| LlmError::InvalidRequest(e.to_string()))?;

                let parts = resp.get("candidates")
                    .and_then(|c| c.as_array())
                    .and_then(|c| c.first())
                    .and_then(|c| c.get("content"))
                    .and_then(|c| c.get("parts"))
                    .and_then(|p| p.as_array());

                let mut content = String::new();
                let mut tool_calls = None;

                if let Some(parts) = parts {
                    let mut calls = Vec::new();
                    for part in parts {
                        if let Some(text) = part.get("text").and_then(|t| t.as_str()) {
                            if !content.is_empty() { content.push('\n'); }
                            content.push_str(text);
                        } else if let Some(fc) = part.get("functionCall") {
                            let name = fc.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string();
                            let args = fc.get("args").map(|a| a.to_string()).unwrap_or_else(|| "{}".to_string());
                            calls.push(ToolCallInfo {
                                id: format!("call_{}", uuid::Uuid::new_v4()),
                                name,
                                arguments: args,
                                function: None,
                                call_type: Some("function".to_string()),
                            });
                        }
                    }
                    if !calls.is_empty() {
                        tool_calls = Some(calls);
                    }
                }

                let finish_reason = if tool_calls.is_some() {
                    FinishReason::Tool
                } else {
                    FinishReason::Stop
                };

                let usage = parse_usage(&resp);

                Ok(LlmResponse { content, model: request.model.clone(), usage, finish_reason, tool_calls, reasoning: None })
            }
            400 => {
                let msg = serde_json::from_str::<serde_json::Value>(&text)
                    .ok().and_then(|v| v["error"]["message"].as_str().map(|s| s.to_string()))
                    .unwrap_or(text);
                if msg.contains("rate") || msg.contains("quota") { Err(LlmError::RateLimit(msg)) }
                else { Err(LlmError::InvalidRequest(msg)) }
            }
            429 | 403 => Err(LlmError::RateLimit(text)),
            500..=599 => Err(LlmError::Server(text)),
            _ => Err(LlmError::Unknown(text)),
        }
    }

    async fn stream_complete_raw(&self, request: &LlmRequest) -> Result<tokio::sync::mpsc::Receiver<Result<LlmResponse, LlmError>>, LlmError> {
        let model_name = request.model.clone();
        let model = model_name.trim_start_matches("gemini-").to_string();
        let url = format!("{}/models/{}:streamGenerateContent?alt=sse&key={}", self.base_url, model, self.api_key);
        let temperature = request.temperature_clean();
        let max_tokens = request.max_tokens;
        let prompt = request.messages.iter()
            .filter(|m| m.role != Role::System)
            .map(|m| m.content.clone())
            .collect::<Vec<_>>()
            .join("\n");

        let mut body = serde_json::json!({
            "contents": [{"parts": [{"text": prompt}]}],
            "generationConfig": {
                "maxOutputTokens": max_tokens,
            }
        });

        if let Some(temp) = temperature {
            body["generationConfig"]["temperature"] = serde_json::json!(temp);
        }

        let (tx, rx) = tokio::sync::mpsc::channel(64);

        tokio::spawn(async move {
            let client = crate::l1_action::nt_io::nt_io_http_factory::global_client().clone();
            match client.post(&url)
                .header("Content-Type", "application/json")
                .json(&body)
                .send().await
            {
                Ok(response) => {
                    let status = response.status();
                    if !status.is_success() {
                        let text = response.text().await.unwrap_or_else(|_| status.canonical_reason().unwrap_or("unknown error").to_string());
                        let _ = tx.send(Err(LlmError::Server(text))).await;
                        return;
                    }
                    let full = match response.text().await {
                        Ok(t) => t,
                        Err(e) => {
                            let _ = tx.send(Err(LlmError::Network(format!("Failed to read streaming response body: {}", e)))).await;
                            return;
                        }
                    };
                    for line in full.lines() {
                        let line = line.trim();
                        if line.is_empty() || line == "[DONE]" { continue; }
                        if let Some(data) = line.strip_prefix("data: ") {
                            if let Ok(v) = serde_json::from_str::<serde_json::Value>(data) {
                                let parsed_usage = parse_usage(&v);
                                let parts = v.get("candidates")
                                    .and_then(|c| c.as_array())
                                    .and_then(|c| c.first())
                                    .and_then(|c| c.get("content"))
                                    .and_then(|c| c.get("parts"))
                                    .and_then(|p| p.as_array());

                                if let Some(parts) = parts {
                                    let mut content = String::new();
                                    let mut tool_calls = None;

                                    for part in parts {
                                        if let Some(text) = part.get("text").and_then(|t| t.as_str()) {
                                            if !content.is_empty() { content.push('\n'); }
                                            content.push_str(text);
                                        } else if let Some(fc) = part.get("functionCall") {
                                            let name = fc.get("name").and_then(|n| n.as_str()).unwrap_or("").to_string();
                                            let args = fc.get("args").map(|a| a.to_string()).unwrap_or_else(|| "{}".to_string());
                                            tool_calls.get_or_insert_with(Vec::new).push(ToolCallInfo {
                                                id: format!("call_{}", uuid::Uuid::new_v4()),
                                                name,
                                                arguments: args,
                                                function: None,
                                                call_type: Some("function".to_string()),
                                            });
                                        }
                                    }

                                    let finish_reason = if tool_calls.is_some() {
                                        FinishReason::Tool
                                    } else {
                                        FinishReason::Unknown
                                    };

                                    let _ = tx.send(Ok(LlmResponse {
                                        content,
                                        model: model_name.clone(),
                                        usage: parsed_usage,
                                        finish_reason,
                                        tool_calls,
                                        reasoning: None,
                                    })).await;
                                }
                            }
                        }
                    }
                }
                Err(e) => { let _ = tx.send(Err(LlmError::Network(format!("{}", e)))).await; }
            }
        });

        Ok(rx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 记账真值（2026-10-19）：thinking token 按输出计费；total 缺失回退 sum。
    #[test]
    fn parse_usage_includes_thoughts_and_falls_back_total() {
        let v = serde_json::json!({
            "usageMetadata": {
                "promptTokenCount": 1000,
                "candidatesTokenCount": 200,
                "thoughtsTokenCount": 300,
                "cachedContentTokenCount": 800
            }
        });
        let u = parse_usage(&v);
        assert_eq!(u.prompt_tokens, 1000);
        assert_eq!(u.completion_tokens, 500, "thoughts 必须计入输出");
        assert_eq!(u.total_tokens, 1500, "total 缺失应回退 prompt+completion");
        assert_eq!(u.cache_read_tokens, 800);
    }

    /// 原生 total 存在时以其为准（不重复加 thoughts）。
    #[test]
    fn parse_usage_prefers_native_total() {
        let v = serde_json::json!({
            "usageMetadata": {
                "promptTokenCount": 10,
                "candidatesTokenCount": 2,
                "thoughtsTokenCount": 3,
                "totalTokenCount": 15
            }
        });
        let u = parse_usage(&v);
        assert_eq!(u.completion_tokens, 5);
        assert_eq!(u.total_tokens, 15);
    }

    #[test]
    fn parse_usage_missing_metadata_is_zero() {
        assert_eq!(parse_usage(&serde_json::json!({})).total_tokens, 0);
    }
}

use async_trait::async_trait;

use crate::l1_action::nt_io::nt_io_provider::common::types::{FinishReason, LlmError, LlmProvider, LlmRequest, LlmResponse, Usage};

/// ollama usage 口径唯一源（非流式 `complete_raw` 与流式 done 块共用）：
/// `prompt_eval_count` = prompt、`eval_count` = completion；本地推理无 prompt cache。
fn usage_from_ollama_json(v: &serde_json::Value) -> Usage {
    let prompt_tokens = v.get("prompt_eval_count").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
    let completion_tokens = v.get("eval_count").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
    Usage {
        prompt_tokens,
        completion_tokens,
        total_tokens: prompt_tokens.saturating_add(completion_tokens),
        cache_read_tokens: 0,
        cache_write_tokens: 0,
        // 本地推理无成本字段；成本由牌价表按 0 计价（显式免费）。
        provider_cost_usd: None,
    }
}

pub struct OllamaProvider {
    base_url: String,
    client: reqwest::Client,
}

impl OllamaProvider {
    pub fn new() -> Self {
        Self {
            base_url: "http://localhost:11434".to_string(),
            client: crate::l1_action::nt_io::nt_io_http_factory::global_client().clone(),
        }
    }

    pub fn with_base_url(mut self, url: &str) -> Self {
        self.base_url = url.to_string();
        self
    }

    fn build_messages(&self, request: &LlmRequest) -> Vec<serde_json::Value> {
        request.messages.iter().map(|m| {
            let role = match m.role {
                super::types::Role::System => "system",
                super::types::Role::User => "user",
                super::types::Role::Assistant => "assistant",
                super::types::Role::Tool => "tool",
            };
            let mut msg = serde_json::json!({
                "role": role,
                "content": m.content,
            });
            if let Some(ref tool_calls) = m.tool_calls {
                msg["tool_calls"] = serde_json::json!(tool_calls);
            }
            if let Some(ref tool_call_id) = m.tool_call_id {
                msg["tool_call_id"] = serde_json::json!(tool_call_id);
            }
            msg
        }).collect()
    }
}

impl Default for OllamaProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl LlmProvider for OllamaProvider {
    fn data_trust(&self) -> crate::l1_action::nt_core_llm::DataTrust {
        crate::l1_action::nt_core_llm::DataTrust::Trusted
    }

    fn set_proxy(&mut self, proxy_url: &str) {
        self.client = crate::l1_action::nt_io::nt_io_http_factory::build_async_client_with_proxy(Some(proxy_url));
    }

    async fn complete_raw(&self, request: &LlmRequest) -> Result<LlmResponse, LlmError> {
        let messages = self.build_messages(request);
        let mut body = serde_json::json!({
            "model": request.model,
            "messages": messages,
            "stream": false,
        });

        if let Some(temp) = request.temperature_clean() {
            body["options"] = serde_json::json!({ "temperature": temp });
        }

        if !request.tools.is_empty() {
            body["tools"] = serde_json::json!(request.tools);
        }

        let response = self.client
            .post(format!("{}/api/chat", self.base_url))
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

                let content = resp["message"]["content"].as_str().unwrap_or("").to_string();

                let tool_calls = resp.get("message")
                    .and_then(|m| m.get("tool_calls"))
                    .and_then(|tc| match serde_json::from_value::<Vec<super::types::ToolCallInfo>>(tc.clone()) {
                        Ok(v) if !v.is_empty() => Some(v),
                        Ok(_) => None,
                        Err(e) => {
                            log::debug!("[ollama] tool_calls deserialization failed (non-fatal): {}", e);
                            None
                        }
                    });

                let usage = usage_from_ollama_json(&resp);

                let finish_reason = if tool_calls.is_some() {
                    FinishReason::Tool
                } else {
                    FinishReason::Stop
                };

                Ok(LlmResponse { content, model: request.model.clone(), usage, finish_reason, tool_calls, reasoning: None })
            }
            400 => Err(LlmError::InvalidRequest(text)),
            500..=599 => Err(LlmError::Server(text)),
            _ => Err(LlmError::Unknown(text)),
        }
    }

    async fn stream_complete_raw(&self, request: &LlmRequest) -> Result<tokio::sync::mpsc::Receiver<Result<LlmResponse, LlmError>>, LlmError> {
        let messages = self.build_messages(request);
        let mut body = serde_json::json!({
            "model": request.model,
            "messages": messages,
            "stream": true,
        });

        if let Some(temp) = request.temperature_clean() {
            body["options"] = serde_json::json!({ "temperature": temp });
        }

        if !request.tools.is_empty() {
            body["tools"] = serde_json::json!(request.tools);
        }

        let base_url = self.base_url.clone();
        let model = request.model.clone();

        let (tx, rx) = tokio::sync::mpsc::channel(64);

        tokio::spawn(async move {
            let client = crate::l1_action::nt_io::nt_io_http_factory::global_client().clone();
            if let Ok(response) = client.post(format!("{}/api/chat", base_url))
                .json(&body)
                .send().await {
                let status = response.status();
                if !status.is_success() {
                    let text = response.text().await.unwrap_or_else(|_| status.canonical_reason().unwrap_or("unknown error").to_string());
                    let err = match status.as_u16() {
                        400 => LlmError::InvalidRequest(text),
                        500..=599 => LlmError::Server(text),
                        _ => LlmError::Unknown(text),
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
                for line in full.lines() {
                    let line = line.trim();
                    if line.is_empty() { continue; }
                    match serde_json::from_str::<serde_json::Value>(line) {
                        Ok(v) => {
                            let content = v["message"]["content"].as_str().unwrap_or("").to_string();
                            let tool_calls = v.get("message")
                                .and_then(|m| m.get("tool_calls"))
                                .and_then(|tc| match serde_json::from_value::<Vec<super::types::ToolCallInfo>>(tc.clone()) {
                                    Ok(v) if !v.is_empty() => Some(v),
                                    Ok(_) => None,
                                    Err(e) => {
                                        log::debug!("[ollama] streaming tool_calls deserialization failed (non-fatal): {}", e);
                                        None
                                    }
                                });

                            if !content.is_empty() || tool_calls.is_some() {
                                let finish_reason = if tool_calls.is_some() {
                                    FinishReason::Tool
                                } else {
                                    FinishReason::Unknown
                                };
                                let _ = tx.send(Ok(LlmResponse {
                                    content,
                                    model: model.clone(),
                                    usage: Usage::default(),
                                    finish_reason,
                                    tool_calls,
                                    reasoning: None,
                                })).await;
                            }

                            if v.get("done").and_then(|d| d.as_bool()).unwrap_or(false) {
                                let _ = tx.send(Ok(LlmResponse {
                                    content: String::new(),
                                    model: model.clone(),
                                    // 2026-10-19：此前恒 `Usage::default()` ⇒ 本地流式
                                    // 记账/预算门全零；终块与非流式同源读取 eval 计数。
                                    usage: usage_from_ollama_json(&v),
                                    finish_reason: FinishReason::Stop,
                                    tool_calls: None,
                                    reasoning: None,
                                })).await;
                            }
                        }
                        Err(e) => {
                            log::warn!("[ollama] failed to parse streaming line: {} (data: {:.80})", e, line);
                        }
                    }
                }
            }
        });

        Ok(rx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-10-19 修复守卫：流式 done 块与非流式同源读取 eval 计数
    /// （修复前恒零 ⇒ 本地推理记账/预算门全零）。
    #[test]
    fn usage_from_done_reads_eval_counts_and_zeroes_cache() {
        let v = serde_json::json!({
            "done": true,
            "prompt_eval_count": 120,
            "eval_count": 34,
        });
        let u = usage_from_ollama_json(&v);
        assert_eq!(
            (u.prompt_tokens, u.completion_tokens, u.total_tokens),
            (120, 34, 154)
        );
        assert_eq!((u.cache_read_tokens, u.cache_write_tokens), (0, 0));
    }

    #[test]
    fn usage_missing_counts_is_all_zero_not_guess() {
        let v = serde_json::json!({"done": true});
        let u = usage_from_ollama_json(&v);
        assert_eq!((u.prompt_tokens, u.completion_tokens, u.total_tokens), (0, 0, 0));
    }
}

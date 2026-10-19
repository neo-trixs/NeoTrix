use async_trait::async_trait;

use crate::l1_action::nt_io::nt_io_provider::health::context_budget::estimate_tokens;
use crate::l1_action::nt_io::nt_io_provider::common::cost_attribution;
use crate::l1_action::nt_io::nt_io_provider::common::types::{DataTrust, FinishReason, LlmError, LlmProvider, LlmRequest, LlmResponse, Message, StructuredOutputConfig, Usage, Role};

pub struct AnthropicProvider {
    api_key: String,
    base_url: String,
    client: reqwest::Client,
}

impl AnthropicProvider {
    pub fn new(api_key: String) -> Self {
        Self {
            api_key,
            base_url: "https://api.anthropic.com".to_string(),
            client: crate::l1_action::nt_io::nt_io_http_factory::global_client().clone(),
        }
    }
}

/// 计算稳定前缀边界消息索引 (在非 System 消息序列上): 从头累积
/// `estimate_tokens` (含每消息 ~4 token 协议开销), 累计越过 `prefix_tokens`
/// 时返回该消息索引 — 在此消息上打 Anthropic `cache_control` 断点, 使
/// ReAct 每轮重发时该稳定前缀命中 provider 缓存 (对标 E1/E10 prefix caching)。
fn prefix_boundary_index(messages: &[&Message], prefix_tokens: usize) -> Option<usize> {
    let mut acc = 0usize;
    for (i, m) in messages.iter().enumerate() {
        acc += estimate_tokens(&m.content) + 4;
        if acc >= prefix_tokens {
            return Some(i);
        }
    }
    None
}

/// 序列化单条非 System 消息; `cache` 为 true 时把 content 转为带
/// `cache_control` 断点的文本块数组 (Anthropic 语义要求)。
fn serialize_message(m: &Message, cache: bool) -> serde_json::Value {
    let content = if cache {
        serde_json::json!([
            {"type": "text", "text": m.content, "cache_control": {"type": "ephemeral"}}
        ])
    } else {
        serde_json::json!(m.content)
    };
    serde_json::json!({
        "role": match m.role {
            Role::User => "user",
            Role::Assistant => "assistant",
            Role::Tool => "tool",
            _ => "user",
        },
        "content": content,
    })
}

/// 序列化 system 提示: `cache` 为 true 时转文本块数组并打 `cache_control`
/// (system 在会话内恒定, 是最高价值的缓存前缀)。
fn serialize_system(s: &str, cache: bool) -> serde_json::Value {
    if cache {
        serde_json::json!([
            {"type": "text", "text": s, "cache_control": {"type": "ephemeral"}}
        ])
    } else {
        serde_json::json!(s)
    }
}

/// 解析并**归一化** Anthropic `usage` 为 `Usage` —— 与 openai/gemini 逐字段同口径。
///
/// Anthropic 原生语义：`input_tokens` 只计「最后一个 cache 断点之后」的新鲜输入，
/// **不含**缓存（官方 FAQ：`total_input_tokens = input_tokens + cache_read_input_tokens
/// + cache_creation_input_tokens`）。本仓 `Usage` 契约（对齐 LiteLLM 归一化 /
/// OTel `gen_ai.usage.input_tokens`）：`cache_read/write` 是 `prompt_tokens` 的
/// **明细子集**（非加项），`total_tokens = prompt_tokens + completion_tokens`，两者均含缓存。
///
/// 2026-10-19 修复（cache-read 消耗漏计）：此前直接把原生 `input_tokens` 当
/// `prompt_tokens` 且 `total_tokens` 漏加缓存 ⇒（a）凡 `total_tokens` 口径的消耗记账
/// （free pool 预算 / 限速 / 遥测 / 成本账本）全链路**漏计缓存读取/写入**；
/// （b）成本归因的 `fresh = prompt - cache_read - cache_write` 被二次扣减、
/// saturating 到 0。归一化后两处同时转正：fresh 恰好还原为原生新鲜输入。
/// 缺失键 => 0（老模型/代理不返回这些键时不炸）。
fn parse_usage(resp: &serde_json::Value) -> Usage {
    let u = &resp["usage"];
    usage_from_parts(
        u["input_tokens"].as_u64().unwrap_or(0),
        u["cache_read_input_tokens"].as_u64().unwrap_or(0),
        u["cache_creation_input_tokens"].as_u64().unwrap_or(0),
        u["output_tokens"].as_u64().unwrap_or(0),
    )
}

/// 归一化公式唯一源（non-stream `parse_usage` 与 stream `StreamUsageAccum` 共用）：
/// prompt = 全部输入（新鲜 + 缓存读 + 缓存写）；total = prompt + output。
fn usage_from_parts(input: u64, cache_read: u64, cache_write: u64, output: u64) -> Usage {
    let prompt = input + cache_read + cache_write;
    Usage {
        prompt_tokens: prompt as u32,
        completion_tokens: output as u32,
        total_tokens: (prompt + output) as u32,
        cache_read_tokens: cache_read as u32,
        cache_write_tokens: cache_write as u32,
        // Anthropic 响应不返回成本；成本只走 Admin/Billing API（不在此链路）。
        provider_cost_usd: None,
    }
}

/// 流式 usage 累积器（anthropic SSE：输入侧在 `message_start.message.usage`，
/// 输出侧最终值在 `message_delta.usage`；content 事件为 no-op）。
///
/// 2026-10-19 补：此前流式每个 chunk 都发 `Usage::default()`（全 0）⇒
/// 凡按「末块携带 usage」消费的下游（TUI tokens_used / ACP / 成本账本）
/// 对流式调用零计量。本累积器让 message_delta / message_stop 的收尾块
/// 携带与 non-stream 同公式的归一化 usage。
/// 2026-10-19 再补：流在 message_delta/message_stop **前**中断时上述收尾块不会到达 ——
/// 循环自然结束处经 `emit_dead_stream_terminal_usage` 兜底补一个纯 usage 块
/// （守卫：未发终块 + 有非零观测才补）。
#[derive(Debug, Default, Clone, Copy)]
struct StreamUsageAccum {
    input: u64,
    cache_read: u64,
    cache_write: u64,
    output: u64,
}

impl StreamUsageAccum {
    /// 观察一个 SSE 事件 JSON（非 usage 事件 no-op；缺失键 => 保持旧值/0）。
    fn observe(&mut self, v: &serde_json::Value) {
        match v["type"].as_str() {
            Some("message_start") => {
                let u = &v["message"]["usage"];
                self.input = u["input_tokens"].as_u64().unwrap_or(0);
                self.cache_read = u["cache_read_input_tokens"].as_u64().unwrap_or(0);
                self.cache_write = u["cache_creation_input_tokens"].as_u64().unwrap_or(0);
                // output_tokens 起始值(1) 不采信；最终值以 message_delta 为准。
            }
            Some("message_delta") => {
                let u = &v["usage"];
                if let Some(out) = u["output_tokens"].as_u64() {
                    self.output = out;
                }
                // 兼容：代理可能在 message_delta 重发输入侧计数（以最新为准）。
                if let Some(i) = u["input_tokens"].as_u64() {
                    self.input = i;
                }
                if let Some(c) = u["cache_read_input_tokens"].as_u64() {
                    self.cache_read = c;
                }
                if let Some(c) = u["cache_creation_input_tokens"].as_u64() {
                    self.cache_write = c;
                }
            }
            _ => {}
        }
    }

    /// 收束为归一化 `Usage`（与 `parse_usage` 同公式同口径）。
    fn finish(self) -> Usage {
        usage_from_parts(self.input, self.cache_read, self.cache_write, self.output)
    }
}

/// 断流兜底判定（2026-10-19，可单测的纯函数）：仅当**未发过终块**（`usage_emitted=false`）
/// 且确有非零观测（`total_tokens > 0`）时返回待补的归一化 usage；否则 None。
/// 防两类错账：已发终块再补 ⇒ 双份；零观测硬发 ⇒ 臆造。
fn dead_stream_terminal_usage(usage_emitted: bool, accum: StreamUsageAccum) -> Option<Usage> {
    if usage_emitted {
        return None;
    }
    let u = accum.finish();
    if u.total_tokens > 0 { Some(u) } else { None }
}

/// `message_stop` 的终块发送决策（2026-10-19 防双计，可单测的纯函数）。
///
/// Anthropic 工具调用流的事件序是：`message_start` → … → `message_delta`
/// （携带最终 usage）→ `message_stop`。旧实现在 `message_delta` 发 Tool 终块、
/// 又在 `message_stop` 发 Stop 终块，**两个块都带同一份 usage**；求和型消费者
/// （`sum(usage)`）会把一次调用计两遍。已发过终块 ⇒ None。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum TerminalEmit {
    /// 已发过带 usage 的终块，`message_stop` 静默到 EOF。
    None,
    /// 发 Tool 终块（工具调用场景，usage 已收齐）。
    Tool,
    /// 发 Stop 终块（纯文本场景）。
    Stop,
}

fn terminal_emit(usage_emitted: bool, has_tool_calls: bool) -> TerminalEmit {
    if usage_emitted {
        TerminalEmit::None
    } else if has_tool_calls {
        TerminalEmit::Tool
    } else {
        TerminalEmit::Stop
    }
}

/// 断流兜底发送（异步助手，供单测覆盖「发送侧」；判据侧见 `dead_stream_terminal_usage`）：
/// 条件满足时向流通道补发一个纯 usage 收尾块，返回是否发送。发送失败（消费者已弃流）静默。
async fn emit_dead_stream_terminal_usage(
    tx: &tokio::sync::mpsc::Sender<Result<LlmResponse, LlmError>>,
    usage_emitted: bool,
    accum: StreamUsageAccum,
    model: &str,
) -> bool {
    if let Some(u) = dead_stream_terminal_usage(usage_emitted, accum) {
        let _ = tx.send(Ok(LlmResponse {
            content: String::new(),
            model: model.to_string(),
            usage: u,
            finish_reason: FinishReason::Unknown,
            tool_calls: None,
            reasoning: None,
        })).await;
        true
    } else {
        false
    }
}

#[async_trait]
impl LlmProvider for AnthropicProvider {
    fn set_proxy(&mut self, proxy_url: &str) {
        self.client = crate::l1_action::nt_io::nt_io_http_factory::build_async_client_with_proxy(Some(proxy_url));
    }

    fn data_trust(&self) -> DataTrust {
        DataTrust::Contracted
    }

    async fn complete_raw(&self, request: &LlmRequest) -> Result<LlmResponse, LlmError> {
        let url = format!("{}/v1/messages", self.base_url);

        let system_msg = request.messages.iter().find(|m| m.role == Role::System);
        let system = system_msg.map(|m| m.content.clone());
        let cache_prefix = request.cacheable_prefix_tokens;

        let non_system: Vec<&Message> = request
            .messages
            .iter()
            .filter(|m| m.role != Role::System)
            .collect();
        // P0-4 prefix caching: 在稳定前缀边界消息上打 cache_control 断点。
        let boundary = cache_prefix.and_then(|n| prefix_boundary_index(&non_system, n));
        let messages: Vec<serde_json::Value> = non_system
            .iter()
            .enumerate()
            .map(|(i, m)| serialize_message(m, Some(i) == boundary))
            .collect();

        let mut body = serde_json::json!({
            "model": request.model,
            "messages": messages,
            "max_tokens": request.max_tokens,
        });

        if let Some(temp) = request.temperature_clean() {
            body["temperature"] = serde_json::json!(temp);
        }

        if let Some(budget) = request.thinking_budget {
            if budget > 0 {
                body["thinking"] = serde_json::json!({
                    "type": "enabled",
                    "budget_tokens": budget,
                });
            } else {
                body["thinking"] = serde_json::json!({"type": "disabled"});
            }
        }

        if let Some(s) = system {
            body["system"] = serialize_system(&s, cache_prefix.is_some());
        }

        if let Some(so) = &request.structured_output {
            match so {
                StructuredOutputConfig::JsonObject => {
                    body["output_config"] = serde_json::json!({
                        "format": {"type": "json_object"}
                    });
                }
                StructuredOutputConfig::JsonSchema(schema) => {
                    body["output_config"] = serde_json::json!({
                        "format": {
                            "type": "json_schema",
                            "json_schema": {"name": "response", "schema": schema}
                        }
                    });
                }
            }
        }

        // Apply provider-specific overrides
        for (key, val) in &request.provider_params {
            body[key] = val.clone();
        }

        let response = self.client
            .post(&url)
            .header("x-api-key", &self.api_key)
            .header("anthropic-version", "2023-06-01")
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

                // Extract text content from content blocks
                let text_content = resp["content"].as_array()
                    .map(|blocks| {
                        blocks.iter()
                            .filter_map(|b| b["text"].as_str())
                            .collect::<Vec<_>>()
                            .join("")
                    })
                    .unwrap_or_default();

                // Parse tool_use blocks from content array
                let tool_calls = resp["content"].as_array()
                    .and_then(|blocks| {
                        let calls: Vec<super::types::ToolCallInfo> = blocks.iter()
                            .filter_map(|block| {
                                if block["type"].as_str() == Some("tool_use") {
                                    Some(super::types::ToolCallInfo {
                                        id: block["id"].as_str().unwrap_or("").to_string(),
                                        name: block["name"].as_str().unwrap_or("").to_string(),
                                        arguments: block["input"].to_string(),
                                        function: None,
                                        call_type: Some("function".to_string()),
                                    })
                                } else {
                                    None
                                }
                            })
                            .collect();
                        if calls.is_empty() { None } else { Some(calls) }
                    });

                let finish_reason = if tool_calls.is_some() {
                    FinishReason::Tool
                } else {
                    FinishReason::Stop
                };

                // 归一化解析（Anthropic 原生语义 → 本仓 Usage 契约，见 parse_usage 文档与回归测试）。
                let usage = parse_usage(&resp);
                // 2026-09-27 成本归因接线 (3.1): 此处是「系统提示 + tool schema +
                // 消息在内存组装完成、且从不写入 transcript」的唯一漏斗。
                // 用刚解析出的 usage.cache_* 真实值跑全链路 (blocks -> cut -> price)。
                {
                    let role_str = |r: &Role| match r {
                        Role::System => "system",
                        Role::User => "user",
                        Role::Assistant => "assistant",
                        Role::Tool => "tool",
                    };
                    let sys_text: Option<&str> = request
                        .messages
                        .iter()
                        .find(|m| m.role == Role::System)
                        .map(|m| m.content.as_str());
                    let tool_names: Vec<String> =
                        request.tools.iter().map(|t| t.name.clone()).collect();
                    let msgs: Vec<(String, String)> = request
                        .messages
                        .iter()
                        .filter(|m| m.role != Role::System)
                        .map(|m| (role_str(&m.role).to_string(), m.content.clone()))
                        .collect();
                    let est = |s: &str| estimate_tokens(s) as u32;
                    let blocks = cost_attribution::classify_input(
                        sys_text,
                        &[],
                        &tool_names,
                        &msgs,
                        &est,
                    );
                    let pu = cost_attribution::ProviderUsage {
                        // parse_usage 已归一化（prompt ⊇ cache_read/cache_write）⇒ 减法成立：
                        // fresh 还原为原生「断点之后、未命中缓存」的新鲜输入；
                        // 修复前此处被二次扣减，saturating 到 0。
                        fresh: usage
                            .prompt_tokens
                            .saturating_sub(usage.cache_read_tokens + usage.cache_write_tokens),
                        cached: usage.cache_read_tokens,
                        rewrote: usage.cache_write_tokens,
                        output: usage.completion_tokens,
                        write_1h: false,
                    };
                    // 单价未知时用 Anthropic 典型值占位, 只用于结构化日志的相对拆分。
                    // 残差 input_err 会如实反映估算偏差, 见 Attribution.residual_ratio。
                    let rates = cost_attribution::Rates::from_input(3e-6);
                    let attr = cost_attribution::attribute(&blocks, &pu, &rates);
                    log::debug!(
                        "[cost] model={} blocks={} cache_hit={:.2} resid={:.3} static_schema={} msgs={}",
                        request.model,
                        attr.blocks.len(),
                        attr.cache_hit,
                        attr.residual_ratio(),
                        attr.blocks
                            .iter()
                            .filter(|b| b.block.bucket == cost_attribution::Bucket::Schema)
                            .count(),
                        attr.blocks
                            .iter()
                            .filter(|b| b.block.section == cost_attribution::Section::Messages)
                            .count(),
                    );
                }
                Ok(LlmResponse { content: text_content, model: request.model.clone(), usage, finish_reason, tool_calls, reasoning: None })
            }
            401 => Err(LlmError::Authentication(text)),
            429 => Err(LlmError::RateLimit(text)),
            400 => Err(LlmError::InvalidRequest(text)),
            500..=599 => Err(LlmError::Server(text)),
            _ => Err(LlmError::Unknown(text)),
        }
    }

    async fn stream_complete_raw(&self, request: &LlmRequest) -> Result<tokio::sync::mpsc::Receiver<Result<LlmResponse, LlmError>>, LlmError> {
        let url = format!("{}/v1/messages", self.base_url);
        let api_key = self.api_key.clone();

        let model_name = request.model.clone();
        let max_tokens = request.max_tokens;
        let thinking_budget = request.thinking_budget;
        let temperature = request.temperature_clean();
        let provider_params = request.provider_params.clone();

        let system_msg = request.messages.iter().find(|m| m.role == Role::System);
        let system = system_msg.map(|m| m.content.clone());
        let cache_prefix = request.cacheable_prefix_tokens;

        let non_system: Vec<&Message> = request
            .messages
            .iter()
            .filter(|m| m.role != Role::System)
            .collect();
        // P0-4 prefix caching: 在稳定前缀边界消息上打 cache_control 断点。
        let boundary = cache_prefix.and_then(|n| prefix_boundary_index(&non_system, n));
        let messages: Vec<serde_json::Value> = non_system
            .iter()
            .enumerate()
            .map(|(i, m)| serialize_message(m, Some(i) == boundary))
            .collect();

        let mut body = serde_json::json!({
            "model": model_name,
            "messages": messages,
            "max_tokens": max_tokens,
            "stream": true,
        });

        if let Some(temp) = temperature {
            body["temperature"] = serde_json::json!(temp);
        }

        if let Some(budget) = thinking_budget {
            if budget > 0 {
                body["thinking"] = serde_json::json!({
                    "type": "enabled",
                    "budget_tokens": budget,
                });
            } else {
                body["thinking"] = serde_json::json!({"type": "disabled"});
            }
        }

        for (key, val) in &provider_params {
            body[key] = val.clone();
        }

        if let Some(s) = system { body["system"] = serialize_system(&s, cache_prefix.is_some()); }

        let (tx, rx) = tokio::sync::mpsc::channel(64);

        tokio::spawn(async move {
            let client = crate::l1_action::nt_io::nt_io_http_factory::global_client().clone();
            match client.post(&url)
                .header("x-api-key", &api_key)
                .header("anthropic-version", "2023-06-01")
                .json(&body)
                .send().await
            {
                Ok(response) => {
                    let status = response.status();
                    if !status.is_success() {
                        let text = response.text().await.unwrap_or_else(|_| status.canonical_reason().unwrap_or("unknown error").to_string());
                        let _ = tx.send(Err(match status.as_u16() {
                            401 => LlmError::Authentication(text),
                            429 => LlmError::RateLimit(text),
                            _ => LlmError::Server(text),
                        })).await;
                        return;
                    }
                    let full = match response.text().await {
                        Ok(t) => t,
                        Err(e) => {
                            let _ = tx.send(Err(LlmError::Network(format!("Failed to read streaming response: {}", e)))).await;
                            return;
                        }
                    };

                    // Accumulator state for streaming tool_use blocks
                    let mut tool_calls: Vec<super::types::ToolCallInfo> = Vec::new();
                    let mut current_tool_input = String::new();
                    let mut in_tool_block = false;
                    // 流式 usage 累积（末块携带，见 StreamUsageAccum 文档）。
                    let mut usage_accum = StreamUsageAccum::default();
                    // 终块已发守卫（断流兜底用：置位后不再补发，防双份，2026-10-19）。
                    let mut usage_emitted = false;

                    for line in full.lines() {
                        let line = line.trim();
                        if line.is_empty() { continue; }
                        if let Some(data) = line.strip_prefix("data: ") {
                            match serde_json::from_str::<serde_json::Value>(data) {
                                Ok(v) => {
                                    usage_accum.observe(&v);
                                    match v["type"].as_str() {
                                        Some("content_block_start") => {
                                            if v["content_block"]["type"].as_str() == Some("tool_use") {
                                                in_tool_block = true;
                                                current_tool_input.clear();
                                                let id = v["content_block"]["id"].as_str().unwrap_or("").to_string();
                                                let name = v["content_block"]["name"].as_str().unwrap_or("").to_string();
                                                // Store id and name for later; arguments come via deltas
                                                // Use a placeholder that will be updated
                                                tool_calls.push(super::types::ToolCallInfo {
                                                    id,
                                                    name,
                                                    arguments: String::new(),
                                                    function: None,
                                                    call_type: Some("function".to_string()),
                                                });
                                            }
                                        }
                                        Some("content_block_delta") => {
                                            if in_tool_block && v["delta"]["type"].as_str() == Some("input_json_delta") {
                                                if let Some(partial) = v["delta"]["partial_json"].as_str() {
                                                    current_tool_input.push_str(partial);
                                                }
                                            } else if let Some(text) = v["delta"]["text"].as_str() {
                                                let _ = tx.send(Ok(LlmResponse {
                                                    content: text.to_string(),
                                                    model: model_name.clone(),
                                                    usage: Usage::default(),
                                                    finish_reason: FinishReason::Unknown,
                                                    tool_calls: None,
                                                    reasoning: None,
                                                })).await;
                                            }
                                        }
                                        Some("content_block_stop") => {
                                            if in_tool_block {
                                                // Finalize the current tool call with accumulated input
                                                if let Some(last) = tool_calls.last_mut() {
                                                    if let Some(ref mut f) = last.function {
                                                        f.arguments = current_tool_input.clone();
                                                    }
                                                }
                                                in_tool_block = false;
                                                current_tool_input.clear();
                                            }
                                        }
                                        Some("message_delta") => {
                                            // Final message — emit tool_calls if any
                                            // （usage 已收齐：输入侧来自 message_start，
                                            //   output 来自本事件 usage.output_tokens）
                                            if !tool_calls.is_empty() {
                                                let _ = tx.send(Ok(LlmResponse {
                                                    content: String::new(),
                                                    model: model_name.clone(),
                                                    usage: usage_accum.finish(),
                                                    finish_reason: FinishReason::Tool,
                                                    tool_calls: Some(tool_calls.clone()),
                                                    reasoning: None,
                                                })).await;
                                                usage_emitted = true;
                                                tool_calls.clear();
                                            }
                                        }
                                        Some("message_stop") => {
                                            // 终块决策见 terminal_emit：
                                            // ⛔ 已发过带 usage 的终块 ⇒ None（防求和方双计）。
                                            match terminal_emit(usage_emitted, !tool_calls.is_empty()) {
                                                TerminalEmit::None => {}
                                                TerminalEmit::Tool => {
                                                    let _ = tx.send(Ok(LlmResponse {
                                                        content: String::new(),
                                                        model: model_name.clone(),
                                                        usage: usage_accum.finish(),
                                                        finish_reason: FinishReason::Tool,
                                                        tool_calls: Some(tool_calls.clone()),
                                                        reasoning: None,
                                                    })).await;
                                                }
                                                TerminalEmit::Stop => {
                                                    let _ = tx.send(Ok(LlmResponse {
                                                        content: String::new(),
                                                        model: model_name.clone(),
                                                        usage: usage_accum.finish(),
                                                        finish_reason: FinishReason::Stop,
                                                        tool_calls: None,
                                                        reasoning: None,
                                                    })).await;
                                                }
                                            }
                                            usage_emitted = true;
                                        }
                                        _ => {}
                                    }
                                }
                                Err(e) => {
                                    log::warn!("[anthropic] failed to parse streaming SSE line: {} (data: {:.80})", e, data);
                                }
                            }
                        }
                    }
                    // 断流边缘态（2026-10-19）：收尾块未到（无 message_delta/message_stop）时，
                    // 已观测计量在此兜底补账（决策与发送见 emit_dead_stream_terminal_usage）。
                    let _ = emit_dead_stream_terminal_usage(&tx, usage_emitted, usage_accum, &model_name).await;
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

    fn resp_with_usage(
        input: u64,
        cache_read: u64,
        cache_write: u64,
        output: u64,
    ) -> serde_json::Value {
        serde_json::json!({
            "id": "msg_unit",
            "type": "message",
            "role": "assistant",
            "content": [{"type": "text", "text": "ok"}],
            "model": "claude-unit",
            "usage": {
                "input_tokens": input,
                "cache_read_input_tokens": cache_read,
                "cache_creation_input_tokens": cache_write,
                "output_tokens": output
            }
        })
    }

    /// 回归锁（2026-10-19 修 cache-read 消耗漏计）。
    /// 修复前红：prompt=3 / total=53 —— 缓存读取/写入从 total 口径的消耗记账里消失。
    #[test]
    fn parse_usage_normalizes_cache_into_prompt_and_total() {
        let resp = resp_with_usage(3, 900, 100, 50);
        let u = parse_usage(&resp);
        assert_eq!(u.prompt_tokens, 1003, "prompt = input + cache_read + cache_write");
        assert_eq!(u.completion_tokens, 50);
        assert_eq!(u.total_tokens, 1053, "total 必须含缓存（opencode/LiteLLM 口径）");
        assert_eq!(u.cache_read_tokens, 900);
        assert_eq!(u.cache_write_tokens, 100);
        // 不变量：cache_* ⊆ prompt ⊆ total
        assert!(u.cache_read_tokens + u.cache_write_tokens <= u.prompt_tokens);
        assert_eq!(u.total_tokens, u.prompt_tokens + u.completion_tokens);
        // 下游成本归因的 fresh（= prompt - cache_read - cache_write）还原为原生新鲜输入
        assert_eq!(
            u.prompt_tokens
                .saturating_sub(u.cache_read_tokens + u.cache_write_tokens),
            3
        );
    }

    /// 老模型/代理不返回缓存键 => 零填充不炸，prompt 即原生 input。
    #[test]
    fn parse_usage_missing_cache_keys_fall_back_to_zero() {
        let resp = serde_json::json!({"usage": {"input_tokens": 42, "output_tokens": 7}});
        let u = parse_usage(&resp);
        assert_eq!(u.prompt_tokens, 42);
        assert_eq!(u.completion_tokens, 7);
        assert_eq!(u.total_tokens, 49);
        assert_eq!(u.cache_read_tokens, 0);
        assert_eq!(u.cache_write_tokens, 0);
    }

    /// usage 块整体缺失 => 全零（与旧行为一致，不炸）。
    #[test]
    fn parse_usage_missing_usage_block_is_all_zero() {
        let resp = serde_json::json!({"content": []});
        let u = parse_usage(&resp);
        assert_eq!(u.prompt_tokens, 0);
        assert_eq!(u.completion_tokens, 0);
        assert_eq!(u.total_tokens, 0);
    }

    /// 流式累积器与 non-stream 同公式：message_start(输入侧) + message_delta(输出侧)。
    /// 修复前红：流式末块全零 ⇒ prompt=0/total=0，缓存读取在流式路径整体消失。
    #[test]
    fn stream_usage_accum_normalizes_like_parse_usage() {
        let mut acc = StreamUsageAccum::default();
        acc.observe(&serde_json::json!({
            "type": "message_start",
            "message": {"usage": {
                "input_tokens": 3,
                "cache_read_input_tokens": 900,
                "cache_creation_input_tokens": 100,
                "output_tokens": 1
            }}
        }));
        acc.observe(&serde_json::json!({
            "type": "content_block_delta",
            "delta": {"type": "text_delta", "text": "hi"}
        }));
        acc.observe(&serde_json::json!({
            "type": "message_delta",
            "delta": {"stop_reason": "end_turn"},
            "usage": {"output_tokens": 50}
        }));
        let u = acc.finish();
        assert_eq!(u.prompt_tokens, 1003, "prompt = input + cache_read + cache_write");
        assert_eq!(u.completion_tokens, 50, "output 以 message_delta 最终值为准");
        assert_eq!(u.total_tokens, 1053, "total 必须含缓存（与 non-stream 同口径）");
        assert_eq!(u.cache_read_tokens, 900);
        assert_eq!(u.cache_write_tokens, 100);
        // 两态一致性：流式 finish() == non-stream parse_usage()（同夹具）
        let non_stream = parse_usage(&serde_json::json!({
            "usage": {
                "input_tokens": 3,
                "cache_read_input_tokens": 900,
                "cache_creation_input_tokens": 100,
                "output_tokens": 50
            }
        }));
        assert_eq!(u.prompt_tokens, non_stream.prompt_tokens);
        assert_eq!(u.total_tokens, non_stream.total_tokens);
    }

    /// 事件缺失/键缺失 => 零填充不炸；非 usage 事件为 no-op。
    #[test]
    fn stream_usage_accum_tolerates_missing_events() {
        let mut acc = StreamUsageAccum::default();
        acc.observe(&serde_json::json!({"type": "ping"}));
        acc.observe(&serde_json::json!({"type": "message_start", "message": {}}));
        acc.observe(&serde_json::json!({"type": "message_delta"}));
        let u = acc.finish();
        assert_eq!(u.total_tokens, 0);
        // message_delta 重发输入侧计数时以最新为准（代理兼容）
        let mut acc2 = StreamUsageAccum::default();
        acc2.observe(&serde_json::json!({
            "type": "message_start",
            "message": {"usage": {"input_tokens": 1, "cache_read_input_tokens": 2, "cache_creation_input_tokens": 3}}
        }));
        acc2.observe(&serde_json::json!({
            "type": "message_delta",
            "usage": {"output_tokens": 7, "input_tokens": 10, "cache_read_input_tokens": 20}
        }));
        let u2 = acc2.finish();
        assert_eq!(u2.prompt_tokens, 33, "10 + 20 + 3（cache_write 未重发 => 保留）");
        assert_eq!(u2.total_tokens, 40);
    }

    /// 断流兜底守卫（2026-10-19）：三态 —— 未发终块+有观测 ⇒ 补块；已发终块 ⇒ 不补（防双份）；
    /// 零观测 ⇒ 不臆造。
    #[test]
    fn test_dead_stream_terminal_usage_guard() {
        let mut acc = StreamUsageAccum::default();
        acc.observe(&serde_json::json!({
            "type": "message_start",
            "message": {"usage": {"input_tokens": 100, "cache_read_input_tokens": 40}}
        }));
        let u = dead_stream_terminal_usage(false, acc)
            .expect("仅 message_start 后断流：应补发输入侧计量");
        assert_eq!(u.prompt_tokens, 140, "input + cache_read（与非流式同公式）");
        assert_eq!(u.total_tokens, 140, "输出侧未到 ⇒ total = prompt");
        assert!(dead_stream_terminal_usage(true, acc).is_none(), "已发终块不得再补（防双份）");
        assert!(
            dead_stream_terminal_usage(false, StreamUsageAccum::default()).is_none(),
            "零观测不得臆造"
        );
    }

    /// 终块去重（2026-10-19）：`message_delta` 已发 Tool 终块后，`message_stop`
    /// 不得再发第二个带 usage 的终块（旧行为 ⇒ 求和方把一次调用计两遍）。
    #[test]
    fn test_terminal_emit_never_repeats_usage_terminal() {
        assert_eq!(terminal_emit(false, false), TerminalEmit::Stop, "纯文本：发 Stop");
        assert_eq!(terminal_emit(false, true), TerminalEmit::Tool, "工具调用：发 Tool");
        assert_eq!(terminal_emit(true, true), TerminalEmit::None, "已发 Tool 终块 ⇒ 静默");
        assert_eq!(terminal_emit(true, false), TerminalEmit::None, "已发 Stop 终块 ⇒ 静默");
    }

    /// 断流兜底发送侧：条件满足时必须真的把纯 usage 块写进流通道（接线回归）。
    #[tokio::test]
    async fn test_emit_dead_stream_terminal_usage_sends_fallback_chunk() {
        let (tx, mut rx) = tokio::sync::mpsc::channel(4);
        let mut acc = StreamUsageAccum::default();
        acc.observe(&serde_json::json!({
            "type": "message_start",
            "message": {"usage": {"input_tokens": 12, "cache_read_input_tokens": 8}}
        }));
        assert!(emit_dead_stream_terminal_usage(&tx, false, acc, "claude-unit").await);
        let chunk = rx
            .recv()
            .await
            .expect("兜底块必须到达")
            .expect("兜底块必须是 Ok");
        assert_eq!(chunk.usage.prompt_tokens, 20, "input + cache_read");
        assert_eq!(chunk.usage.total_tokens, 20);
        assert_eq!(chunk.finish_reason, FinishReason::Unknown, "断流非正常 Stop");
        assert!(chunk.content.is_empty(), "兜底块只携带 usage，不带内容");
        assert!(
            !emit_dead_stream_terminal_usage(&tx, true, acc, "claude-unit").await,
            "已发终块守卫：不再补发"
        );
        assert!(rx.try_recv().is_err(), "守卫场景不得写上第二个块");
        assert!(
            !emit_dead_stream_terminal_usage(&tx, false, StreamUsageAccum::default(), "claude-unit").await,
            "零观测不得臆造发送"
        );
    }

    /// 断流端到端接线回归（2026-10-19）：本地 TCP 假服务器发出 message_start +
    /// content_block_delta 后立即关闭（无 message_delta/message_stop）⇒ 消费方必须
    /// 收到兜底 usage 块（input + cache_read）。本测覆盖**循环末尾的接线行本身** ——
    /// 拔掉 `emit_dead_stream_terminal_usage` 调用本轮必红（仅测 decide/send 两半不够）。
    #[tokio::test]
    async fn test_dead_stream_end_to_end_emits_fallback_usage() {
        use std::io::{Read as _, Write as _};

        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind mock server");
        let addr = listener.local_addr().expect("mock addr");
        std::thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                // 读掉请求头（到空行为止）后再回包，避免与请求写侧竞争。
                let mut buf = [0u8; 8192];
                let mut seen = String::new();
                loop {
                    match stream.read(&mut buf) {
                        Ok(0) => break,
                        Ok(n) => {
                            seen.push_str(&String::from_utf8_lossy(&buf[..n]));
                            if seen.contains("\r\n\r\n") { break; }
                        }
                        Err(_) => break,
                    }
                }
                let body = concat!(
                    "event: message_start\n",
                    "data: {\"type\":\"message_start\",\"message\":{\"usage\":{\"input_tokens\":30,\"cache_read_input_tokens\":10}}}\n\n",
                    "event: content_block_delta\n",
                    "data: {\"type\":\"content_block_delta\",\"delta\":{\"type\":\"text_delta\",\"text\":\"hi\"}}\n\n",
                );
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    body.len(),
                    body
                );
                let _ = stream.write_all(resp.as_bytes());
                let _ = stream.flush();
                // drop(stream) ⇒ 断流（这正是被测边缘态）
            }
        });

        let mut provider = AnthropicProvider::new("test-key".to_string());
        provider.base_url = format!("http://{}", addr);
        // 本地回环不走环境代理解析，并加超时防卡死（失败则测试红而非挂起）。
        provider.client = reqwest::Client::builder()
            .no_proxy()
            .timeout(std::time::Duration::from_secs(10))
            .build()
            .expect("build test client");

        let req = LlmRequest::new("claude-unit", "hello");
        let mut rx = provider
            .stream_complete_raw(&req)
            .await
            .expect("stream should start");
        let mut saw_text = false;
        let mut fallback_usage = None;
        while let Some(item) = rx.recv().await {
            let resp = item.expect("chunk should be Ok");
            if resp.content == "hi" {
                saw_text = true;
            }
            if resp.content.is_empty() && resp.usage.total_tokens > 0 {
                fallback_usage = Some(resp.usage);
            }
        }
        assert!(saw_text, "文本增量必须原样透传");
        let usage = fallback_usage.expect("断流后必须收到兜底 usage 块（接线回归）");
        assert_eq!(usage.prompt_tokens, 40, "input 30 + cache_read 10（同公式）");
        assert_eq!(usage.total_tokens, 40, "输出侧未到 ⇒ total = prompt");
        assert_eq!(usage.cache_read_tokens, 10);
    }
}

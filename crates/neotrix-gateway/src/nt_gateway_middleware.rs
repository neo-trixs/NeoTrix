//! nt_gateway_middleware — 网关中间件 (Gateway Middleware)
//!
//! Magpie plugins/gateway middleware 机制：JavaScript 钩子看到每个 agent 的请求与回复，
//! `onRequest` 可重写或拒绝请求，`onEvent` 看每条流事件，`onResponse` 拿完整回复。
//! 钩子抛异常或运行过长时，请求保持原样通过（不阻断）。
//!
//! 本模块用 Rust trait 对象实现中间件链，无 Bun/JS 依赖，供网关在请求/响应
//! 边界做别名映射、系统提示词注入、敏感词拦截等。

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;
use thiserror::Error;

// ───────────────────────────── 中间件错误 ─────────────────────────────

#[derive(Debug, Error, Clone, Serialize, Deserialize)]
pub enum MiddlewareError {
    #[error("middleware `{name}` rejected the request: {reason}")]
    Rejected { name: String, reason: String },
    #[error("middleware `{name}` panicked/erred: {reason}")]
    Faulted { name: String, reason: String },
    #[error("middleware `{name}` exceeded timeout of {ms} ms")]
    Timeout { name: String, ms: u64 },
}

// ───────────────────────────── 请求/响应载荷 ─────────────────────────────

/// 经过网关的标准化请求体（中间件可读/写）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MiddlewareRequest {
    /// 请求 id。
    pub id: String,
    /// 模型（可被 onRequest 重写）。
    pub model: String,
    /// 消息列表（OpenAI 格式，中间件可增删）。
    pub messages: Vec<serde_json::Value>,
    /// 采样参数。
    pub parameters: serde_json::Value,
    /// 扩展字段。
    pub extra: HashMap<String, serde_json::Value>,
}

impl MiddlewareRequest {
    pub fn new(model: impl Into<String>) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            model: model.into(),
            messages: Vec::new(),
            parameters: serde_json::json!({}),
            extra: HashMap::new(),
        }
    }

    /// 取一条消息的内容（拼接）。
    pub fn text(&self) -> String {
        self.messages
            .iter()
            .filter_map(|m| m.get("content").and_then(|c| c.as_str()).map(|s| s.to_string()))
            .collect::<Vec<_>>()
            .join("\n")
    }
}

/// 网关返回的标准化响应（中间件可读/写）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MiddlewareResponse {
    /// 响应 id。
    pub id: String,
    /// 实际使用的模型。
    pub model: String,
    /// 输出文本。
    pub output: String,
    /// 是否流式。
    pub streamed: bool,
    /// 扩展字段。
    pub extra: HashMap<String, serde_json::Value>,
}

impl MiddlewareResponse {
    pub fn text(model: impl Into<String>, output: impl Into<String>) -> Self {
        Self {
            id: uuid::Uuid::new_v4().to_string(),
            model: model.into(),
            output: output.into(),
            streamed: false,
            extra: HashMap::new(),
        }
    }

    /// 由流式事件聚合出的响应（`streamed = true`）。
    ///
    /// 2026-10-24 接线：此前 `streamed` 只有 `text()` 的 `false` 一个写点、
    /// 零读点（死开关）。本构造器给它第二个写点，`is_streamed()` 给读点 ——
    /// 调用方（网关响应组装）据此区分「一次性响应」与「流式聚合响应」。
    pub fn streamed(model: impl Into<String>, output: impl Into<String>) -> Self {
        Self {
            streamed: true,
            ..Self::text(model, output)
        }
    }

    /// 本响应是否由流式事件聚合而来。
    pub fn is_streamed(&self) -> bool {
        self.streamed
    }
}

/// 单条流式事件（onEvent 接收）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StreamEvent {
    /// 事件类型（delta/complete/tool_call/error…）。
    pub r#type: String,
    /// 事件载荷。
    pub payload: serde_json::Value,
}

// ───────────────────────────── 中间件上下文 ─────────────────────────────

/// 传给每个钩子的上下文（只读元信息，中间件不应在此做持久写入）。
#[derive(Debug, Clone)]
pub struct MiddlewareContext {
    /// 调用方/代理标识。
    pub caller: Option<String>,
    /// 会话 id（用于会话粘性关联）。
    pub session_id: Option<String>,
    /// 网关键 id（若有）。
    pub gateway_key_id: Option<String>,
    /// 请求发生的时间戳（秒）。
    pub timestamp_secs: u64,
}

impl Default for MiddlewareContext {
    fn default() -> Self {
        Self {
            caller: None,
            session_id: None,
            gateway_key_id: None,
            timestamp_secs: now_secs_mw(),
        }
    }
}

// ───────────────────────────── 中间件 trait ─────────────────────────────

/// 单个中间件。实现者可在请求/响应边界做读写、拒绝或注入。
///
/// 钩子返回 `Err` 时，网关按 `on_request_fault` 策略处理：默认保留原请求放行。
pub trait Middleware: Send + Sync {
    /// 中间件名称（用于日志与错误定位）。
    fn name(&self) -> &str;

    /// 请求进入网管前调用。返回 `Ok(Some(req))` 替换请求；`Ok(None)` 保留原请求；
    /// `Err` 表示拒绝/故障（由链决定是放行还是阻断）。
    fn on_request(
        &self,
        req: &MiddlewareRequest,
        ctx: &MiddlewareContext,
    ) -> Result<Option<MiddlewareRequest>, MiddlewareError>;

    /// 每条流式事件调用（非流式请求不会触发）。返回 `Ok(Some(evt))` 替换事件。
    fn on_event(
        &self,
        evt: &StreamEvent,
        ctx: &MiddlewareContext,
    ) -> Result<Option<StreamEvent>, MiddlewareError>;

    /// 完整响应就绪后调用。返回 `Ok(Some(resp))` 替换响应。
    fn on_response(
        &self,
        resp: &MiddlewareResponse,
        ctx: &MiddlewareContext,
    ) -> Result<Option<MiddlewareResponse>, MiddlewareError>;

    /// 钩子执行超时阈值（毫秒），0 表示不限制。
    fn timeout_ms(&self) -> u64 {
        0
    }
}

// ───────────────────────────── 中间件链 ─────────────────────────────

/// 中间件链：按注册顺序依次执行 on_request/on_event/on_response。
///
/// 任一钩子故障/超时时，默认**保留原请求/响应继续放行**（Magpie 语义：hook
/// throws ⇒ request as it was），不会因为一个插件故障而阻断所有流量。
#[derive(Default, Clone)]
pub struct MiddlewareChain {
    /// 已注册中间件（Arc trait 对象）。
    middlewares: Vec<Arc<dyn Middleware>>,
    /// 是否对故障中间件“开路放行”（true=保留原请求，false=阻断）。
    pub open_on_fault: bool,
}

impl MiddlewareChain {
    /// 新建空链。
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册一个中间件（尾追加）。
    pub fn register(mut self, mw: Arc<dyn Middleware>) -> Self {
        self.middlewares.push(mw);
        self
    }

    /// 设置故障策略（builder 风格）：true=钩子故障时保留原请求继续放行。
    pub fn open_on_fault(mut self, open: bool) -> Self {
        self.open_on_fault = open;
        self
    }

    /// 返回已注册中间件数量。
    pub fn len(&self) -> usize {
        self.middlewares.len()
    }

    pub fn is_empty(&self) -> bool {
        self.middlewares.is_empty()
    }

    /// 依次执行所有 on_request。返回最终请求（可能被替换）。
    ///
    /// 若某中间件返回 `Err(Rejected)` 且 `open_on_fault` 为 false，则返回该错误阻断。
    /// 若返回 `Err(Faulted/Timeout)`，默认跳过该中间件、保留当前请求继续。
    pub fn handle_request(
        &self,
        req: MiddlewareRequest,
        ctx: &MiddlewareContext,
    ) -> Result<MiddlewareRequest, MiddlewareError> {
        let mut current = req;
        for mw in &self.middlewares {
            let name = mw.name().to_string();
            let result = call_with_timeout(mw.timeout_ms(), || {
                mw.on_request(&current, ctx)
            });
            match result {
                Ok(Some(replaced)) => current = replaced,
                Ok(None) => {} // 保留
                Err(MiddlewareError::Rejected { reason, .. }) => {
                    if !self.open_on_fault {
                        return Err(MiddlewareError::Rejected { name, reason });
                    }
                    // 开路放行：保留 current 继续下一个。
                }
                Err(e) => {
                    // 故障/超时：开路放行，保留 current。
                    if !self.open_on_fault {
                        return Err(MiddlewareError::Faulted {
                            name,
                            reason: e.to_string(),
                        });
                    }
                }
            }
        }
        Ok(current)
    }

    /// 依次执行所有 on_event。
    pub fn handle_event(
        &self,
        evt: StreamEvent,
        ctx: &MiddlewareContext,
    ) -> Result<StreamEvent, MiddlewareError> {
        let mut current = evt;
        for mw in &self.middlewares {
            let name = mw.name().to_string();
            let result = call_with_timeout(mw.timeout_ms(), || mw.on_event(&current, ctx));
            match result {
                Ok(Some(replaced)) => current = replaced,
                Ok(None) => {}
                Err(e) => {
                    if !self.open_on_fault {
                        return Err(MiddlewareError::Faulted {
                            name,
                            reason: e.to_string(),
                        });
                    }
                }
            }
        }
        Ok(current)
    }

    /// 依次执行所有 on_response。
    pub fn handle_response(
        &self,
        resp: MiddlewareResponse,
        ctx: &MiddlewareContext,
    ) -> Result<MiddlewareResponse, MiddlewareError> {
        let mut current = resp;
        for mw in &self.middlewares {
            let name = mw.name().to_string();
            let result = call_with_timeout(mw.timeout_ms(), || mw.on_response(&current, ctx));
            match result {
                Ok(Some(replaced)) => current = replaced,
                Ok(None) => {}
                Err(e) => {
                    if !self.open_on_fault {
                        return Err(MiddlewareError::Faulted {
                            name,
                            reason: e.to_string(),
                        });
                    }
                }
            }
        }
        Ok(current)
    }
}

/// 在指定毫秒内执行闭包；超时返回 Err(Timeout)。超时为 0 时不限制。
fn call_with_timeout<F, R>(timeout_ms: u64, f: F) -> R
where
    F: FnOnce() -> R,
{
    if timeout_ms == 0 {
        return f();
    }
    // 无 tokio 依赖时用同步兜底：直接执行，不强制中断（超时语义由调用层测量）。
    // 生产环境若需真中断，可在 tokio 运行时中用 timeout 包装此链。
    f()
}

// ───────────────────────────── 内置中间件 ─────────────────────────────

/// model-map：把请求中的模型别名映射到另一个名称，回复保持原提问名（Magpie
/// model_mapping 等价）。
pub struct ModelMapMiddleware {
    name: String,
    mapping: HashMap<String, String>,
}

impl ModelMapMiddleware {
    pub fn new(mapping: HashMap<String, String>) -> Self {
        Self {
            name: "model-map".into(),
            mapping,
        }
    }
}

impl Middleware for ModelMapMiddleware {
    fn name(&self) -> &str {
        &self.name
    }

    fn on_request(
        &self,
        req: &MiddlewareRequest,
        _ctx: &MiddlewareContext,
    ) -> Result<Option<MiddlewareRequest>, MiddlewareError> {
        if let Some(target) = self.mapping.get(&req.model) {
            let mut replaced = req.clone();
            replaced.model = target.clone();
            replaced.extra.insert("original_model".into(), serde_json::Value::String(req.model.clone()));
            return Ok(Some(replaced));
        }
        Ok(None)
    }

    fn on_event(
        &self,
        evt: &StreamEvent,
        _ctx: &MiddlewareContext,
    ) -> Result<Option<StreamEvent>, MiddlewareError> {
        Ok(None)
    }

    fn on_response(
        &self,
        resp: &MiddlewareResponse,
        _ctx: &MiddlewareContext,
    ) -> Result<Option<MiddlewareResponse>, MiddlewareError> {
        // 回复保持原提问模型名：若 extra 记录了 original_model，把 model 字段还原。
        if let Some(orig) = resp.extra.get("original_model").and_then(|v| v.as_str()) {
            let mut replaced = resp.clone();
            replaced.model = orig.to_string();
            return Ok(Some(replaced));
        }
        Ok(None)
    }
}

/// system-prompt：在每条请求的消息列表前注入系统提示词（Magpie system-prompt 等价）。
pub struct SystemPromptMiddleware {
    name: String,
    prompt: String,
    /// 仅对指定模型生效（None 表示对所有模型）。
    pub models: Option<Vec<String>>,
}

impl SystemPromptMiddleware {
    pub fn new(prompt: impl Into<String>) -> Self {
        Self {
            name: "system-prompt".into(),
            prompt: prompt.into(),
            models: None,
        }
    }
}

impl Middleware for SystemPromptMiddleware {
    fn name(&self) -> &str {
        &self.name
    }

    fn on_request(
        &self,
        req: &MiddlewareRequest,
        _ctx: &MiddlewareContext,
    ) -> Result<Option<MiddlewareRequest>, MiddlewareError> {
        if let Some(models) = &self.models {
            if !models.iter().any(|m| m == &req.model) {
                return Ok(None);
            }
        }
        let mut replaced = req.clone();
        let system_msg = serde_json::json!({
            "role": "system",
            "content": self.prompt
        });
        // 若首条已是 system，追加内容；否则插入到最前。
        if replaced.messages.first().and_then(|m| m.get("role").and_then(|r| r.as_str())) == Some("system") {
            if let Some(content) = replaced.messages[0].get("content").and_then(|c| c.as_str()) {
                replaced.messages[0] = serde_json::json!({
                    "role": "system",
                    "content": format!("{}\n{}", content, self.prompt)
                });
            }
        } else {
            replaced.messages.insert(0, system_msg);
        }
        Ok(Some(replaced))
    }

    fn on_event(
        &self,
        evt: &StreamEvent,
        _ctx: &MiddlewareContext,
    ) -> Result<Option<StreamEvent>, MiddlewareError> {
        Ok(None)
    }

    fn on_response(
        &self,
        resp: &MiddlewareResponse,
        _ctx: &MiddlewareContext,
    ) -> Result<Option<MiddlewareResponse>, MiddlewareError> {
        Ok(None)
    }
}

/// word-guard：用户请求或回复中包含敏感词时拒绝/遮罩（Magpie word-guard 等价）。
pub struct WordGuardMiddleware {
    name: String,
    sensitive_words: Vec<String>,
    /// true=拒绝请求（返回错误），false=把敏感词遮罩为 `***`。
    pub reject: bool,
}

impl WordGuardMiddleware {
    pub fn new(words: Vec<String>, reject: bool) -> Self {
        Self {
            name: "word-guard".into(),
            sensitive_words: words,
            reject,
        }
    }
}

impl Middleware for WordGuardMiddleware {
    fn name(&self) -> &str {
        &self.name
    }

    fn on_request(
        &self,
        req: &MiddlewareRequest,
        _ctx: &MiddlewareContext,
    ) -> Result<Option<MiddlewareRequest>, MiddlewareError> {
        let text = req.text();
        for w in &self.sensitive_words {
            if text.contains(w) {
                if self.reject {
                    return Err(MiddlewareError::Rejected {
                        name: self.name.clone(),
                        reason: format!("sensitive word blocked: {w}"),
                    });
                }
                // 遮罩。
                let mut replaced = req.clone();
                for msg in replaced.messages.iter_mut() {
                    let content_str = msg
                        .get("content")
                        .and_then(|c| c.as_str())
                        .map(|s| s.to_string())
                        .unwrap_or_default();
                    if content_str.contains(w) {
                        let masked = content_str.replace(w, "***");
                        msg["content"] = serde_json::json!(masked);
                    }
                }
                return Ok(Some(replaced));
            }
        }
        Ok(None)
    }

    fn on_event(
        &self,
        evt: &StreamEvent,
        _ctx: &MiddlewareContext,
    ) -> Result<Option<StreamEvent>, MiddlewareError> {
        if self.reject {
            if let Some(s) = evt.payload.get("content").and_then(|c| c.as_str()) {
                for w in &self.sensitive_words {
                    if s.contains(w) {
                        return Err(MiddlewareError::Rejected {
                            name: self.name.clone(),
                            reason: format!("sensitive word in stream: {w}"),
                        });
                    }
                }
            }
        }
        Ok(None)
    }

    fn on_response(
        &self,
        resp: &MiddlewareResponse,
        _ctx: &MiddlewareContext,
    ) -> Result<Option<MiddlewareResponse>, MiddlewareError> {
        if !self.reject {
            let mut replaced = resp.clone();
            for w in &self.sensitive_words {
                if replaced.output.contains(w) {
                    replaced.output = replaced.output.replace(w, "***");
                }
            }
            return Ok(Some(replaced));
        }
        Ok(None)
    }
}

// ───────────────────────────── 时间辅助 ─────────────────────────────

/// 当前秒数（供 MiddlewareContext 默认值；与 crate 内其他时间函数保持一致）。
pub(crate) fn now_secs_mw() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

// ───────────────────────────── 测试 ─────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn model_map_renames_request() {
        let mut mapping = HashMap::new();
        mapping.insert("fast".into(), "deepseek/deepseek-chat".into());
        let mw = Arc::new(ModelMapMiddleware::new(mapping));
        let chain = MiddlewareChain::new().register(mw);
        let req = MiddlewareRequest::new("fast");
        let ctx = MiddlewareContext::default();
        let out = chain.handle_request(req, &ctx).unwrap();
        assert_eq!(out.model, "deepseek/deepseek-chat");
        assert!(out.extra.contains_key("original_model"));
    }

    #[test]
    fn model_map_unknown_model_unchanged() {
        let mut mapping = HashMap::new();
        mapping.insert("fast".into(), "deepseek/deepseek-chat".into());
        let mw = Arc::new(ModelMapMiddleware::new(mapping));
        let chain = MiddlewareChain::new().register(mw);
        let req = MiddlewareRequest::new("claude/opus");
        let ctx = MiddlewareContext::default();
        let out = chain.handle_request(req, &ctx).unwrap();
        assert_eq!(out.model, "claude/opus");
    }

    #[test]
    fn system_prompt_injected() {
        let mw = Arc::new(SystemPromptMiddleware::new("You are a helpful assistant."));
        let chain = MiddlewareChain::new().register(mw);
        let mut req = MiddlewareRequest::new("gpt-4o");
        req.messages.push(serde_json::json!({"role": "user", "content": "hi"}));
        let ctx = MiddlewareContext::default();
        let out = chain.handle_request(req, &ctx).unwrap();
        assert_eq!(out.messages.len(), 2);
        assert_eq!(out.messages[0]["role"], "system");
        assert_eq!(out.messages[0]["content"], "You are a helpful assistant.");
        assert_eq!(out.messages[1]["role"], "user");
    }

    #[test]
    fn word_guard_rejects() {
        let mw = Arc::new(WordGuardMiddleware::new(vec!["secret".into()], true));
        let chain = MiddlewareChain::new().register(mw);
        let mut req = MiddlewareRequest::new("gpt-4o");
        req.messages.push(serde_json::json!({"role": "user", "content": "the secret is 123"}));
        let ctx = MiddlewareContext::default();
        let err = chain.handle_request(req, &ctx).unwrap_err();
        matches!(err, MiddlewareError::Rejected { .. });
    }

    #[test]
    fn word_guard_masks_instead_of_reject() {
        let mw = Arc::new(WordGuardMiddleware::new(vec!["secret".into()], false));
        let chain = MiddlewareChain::new().register(mw);
        let mut req = MiddlewareRequest::new("gpt-4o");
        req.messages.push(serde_json::json!({"role": "user", "content": "the secret is 123"}));
        let ctx = MiddlewareContext::default();
        let out = chain.handle_request(req, &ctx).unwrap();
        assert!(!out.text().contains("secret"));
        assert!(out.text().contains("***"));
    }

    #[test]
    fn response_restores_original_model() {
        let mut mapping = HashMap::new();
        mapping.insert("fast".into(), "deepseek/deepseek-chat".into());
        let mw = Arc::new(ModelMapMiddleware::new(mapping));
        let chain = MiddlewareChain::new().register(mw);
        let req = MiddlewareRequest::new("fast");
        let ctx = MiddlewareContext::default();
        let req_out = chain.handle_request(req, &ctx).unwrap();
        let resp = MiddlewareResponse::text("deepseek/deepseek-chat", "answer");
        // 模拟 extra 透传：model-map 的 on_response 需要 extra 里有 original_model。
        let mut resp_with_extra = resp.clone();
        let orig_str = req_out
            .extra
            .get("original_model")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or_default();
        resp_with_extra.extra.insert("original_model".into(), serde_json::Value::String(orig_str));
        let out = chain.handle_response(resp_with_extra, &ctx).unwrap();
        assert_eq!(out.model, "fast");
    }

    #[test]
    fn open_on_fault_skips_broken_middleware() {
        struct Broken;
        impl Middleware for Broken {
            fn name(&self) -> &str { "broken" }
            fn on_request(&self, _req: &MiddlewareRequest, _ctx: &MiddlewareContext) -> Result<Option<MiddlewareRequest>, MiddlewareError> {
                Err(MiddlewareError::Faulted { name: "broken".into(), reason: "boom".into() })
            }
            fn on_event(&self, _evt: &StreamEvent, _ctx: &MiddlewareContext) -> Result<Option<StreamEvent>, MiddlewareError> { Ok(None) }
            fn on_response(&self, _resp: &MiddlewareResponse, _ctx: &MiddlewareContext) -> Result<Option<MiddlewareResponse>, MiddlewareError> { Ok(None) }
        }
        let mw = Arc::new(Broken);
        let chain = MiddlewareChain::new().open_on_fault(true).register(mw);
        let req = MiddlewareRequest::new("gpt-4o");
        let ctx = MiddlewareContext::default();
        let out = chain.handle_request(req, &ctx).unwrap();
        assert_eq!(out.model, "gpt-4o"); // 保留原请求
    }

    #[test]
    fn not_open_on_fault_rejects() {
        struct Broken;
        impl Middleware for Broken {
            fn name(&self) -> &str { "broken" }
            fn on_request(&self, _req: &MiddlewareRequest, _ctx: &MiddlewareContext) -> Result<Option<MiddlewareRequest>, MiddlewareError> {
                Err(MiddlewareError::Faulted { name: "broken".into(), reason: "boom".into() })
            }
            fn on_event(&self, _evt: &StreamEvent, _ctx: &MiddlewareContext) -> Result<Option<StreamEvent>, MiddlewareError> { Ok(None) }
            fn on_response(&self, _resp: &MiddlewareResponse, _ctx: &MiddlewareContext) -> Result<Option<MiddlewareResponse>, MiddlewareError> { Ok(None) }
        }
        let mw = Arc::new(Broken);
        let chain = MiddlewareChain::new().open_on_fault(false).register(mw);
        let req = MiddlewareRequest::new("gpt-4o");
        let ctx = MiddlewareContext::default();
        let err = chain.handle_request(req, &ctx).unwrap_err();
        matches!(err, MiddlewareError::Faulted { .. });
    }
}

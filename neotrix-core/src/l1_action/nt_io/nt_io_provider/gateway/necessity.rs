//! P2 影子必要性闸门（shadow-only）—— 只打标，不拦截、不改请求/响应。
//!
//! 动机（2026-10-19 评测轮）：调用体积 ≈ N（轮次）× C（上下文）× P（档位）。
//! 「只把需要 LLM 的问题丢给 LLM」要成立，先得能**量化**哪些补全本可规则化；
//! 本模块在每次成功补全后按「响应形态」打点（纯观测，零行为变更）：
//!
//! - `tool_only`：响应为纯工具调用、零自然语言正文 —— 调度类回合，
//!   程序/规则可模仿的强候选（「可机械替换率」下界取此口径）；
//! - `mixed`：正文 + 工具调用；`text`：纯文本；`empty`：两者皆无。
//!
//! ⛔ 本模块永不修改请求/响应（enforce 是后续独立步骤，须过闸门评审；
//!    见 docs/sessions/2026-10/handoff-llm-usage-stream-2026-10-19.md §5.6）。
//!
//! 开关与路径：
//! - `NEOTRIX_NECESSITY_SHADOW=1|true|on` 开启（默认关，零成本）；
//! - 输出 `NEOTRIX_NECESSITY_LOG`：`0`/`off` 关、路径则改道；未设 ⇒ 落到
//!   出口账同路径（`NEOTRIX_EGRESS_LOG` 语义；以 `event` 字段区分两类行）。
//!
//! 已知盲区：流式路径按块聚合打标（`tool_call` 分片只记「出现过」与单块
//! 最大工具数，不重组参数）—— 与出口账的流式口径一致（observability.rs）。

use crate::l1_action::nt_io::nt_io_provider::common::types::{LlmRequest, LlmResponse};

/// 响应形态（必要性影子判据的观测维；非「是否需要 LLM」的结论）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResponseKind {
    /// 纯文本，无工具调用。
    Text,
    /// 纯工具调用，零自然语言正文（规则可模仿强候选）。
    ToolOnly,
    /// 正文 + 工具调用混合。
    Mixed,
    /// 正文与工具调用皆空。
    Empty,
}

impl ResponseKind {
    pub fn as_str(self) -> &'static str {
        match self {
            ResponseKind::Text => "text",
            ResponseKind::ToolOnly => "tool_only",
            ResponseKind::Mixed => "mixed",
            ResponseKind::Empty => "empty",
        }
    }
}

/// 请求侧特性快照（逐调用计算一次；流式泵任务内复用，避免块级开销）。
#[derive(Debug, Clone)]
pub struct NecessityFeatures {
    pub model: String,
    pub msg_count: usize,
    pub tools_declared: usize,
    pub prompt_chars: usize,
    pub stream: bool,
}

impl NecessityFeatures {
    pub fn from_request(request: &LlmRequest, stream: bool) -> Self {
        Self {
            model: request.model.clone(),
            msg_count: request.messages.len(),
            tools_declared: request.tools.len(),
            prompt_chars: request.messages.iter().map(|m| m.content.chars().count()).sum(),
            stream,
        }
    }
}

/// `NEOTRIX_NECESSITY_SHADOW` 取值 → 是否开启（纯函数，供测试）。
pub fn shadow_requested(val: Option<&str>) -> bool {
    matches!(
        val,
        Some(v) if v == "1" || v.eq_ignore_ascii_case("true") || v.eq_ignore_ascii_case("on")
    )
}

pub fn necessity_shadow_enabled() -> bool {
    shadow_requested(std::env::var("NEOTRIX_NECESSITY_SHADOW").ok().as_deref())
}

/// 影子账路径：`NEOTRIX_NECESSITY_LOG` 优先（`0`/`off` 关、路径改道）；
/// 未设 ⇒ 与出口账同路径。
pub fn necessity_log_path() -> Option<std::path::PathBuf> {
    match std::env::var("NEOTRIX_NECESSITY_LOG") {
        Ok(v) if v == "0" || v.eq_ignore_ascii_case("off") => None,
        Ok(v) if !v.trim().is_empty() => Some(std::path::PathBuf::from(v)),
        _ => super::observability::egress_log_path(),
    }
}

/// 纯响应分类（非流式：终态响应直判）。
pub fn classify_response(resp: &LlmResponse) -> ResponseKind {
    let has_text = !resp.content.trim().is_empty();
    let has_tools = resp.tool_calls.as_ref().is_some_and(|v| !v.is_empty());
    match (has_text, has_tools) {
        (true, false) => ResponseKind::Text,
        (false, true) => ResponseKind::ToolOnly,
        (true, true) => ResponseKind::Mixed,
        (false, false) => ResponseKind::Empty,
    }
}

/// 流式聚合分类（块观测布尔聚合；分片不重组，保守口径）。
pub fn classify_stream_aggregate(saw_text: bool, saw_tools: bool) -> ResponseKind {
    match (saw_text, saw_tools) {
        (true, false) => ResponseKind::Text,
        (false, true) => ResponseKind::ToolOnly,
        (true, true) => ResponseKind::Mixed,
        (false, false) => ResponseKind::Empty,
    }
}

/// 单条影子事件 → JSONL 行（纯函数，供测试与对账）。
pub fn necessity_event_line(
    features: &NecessityFeatures,
    provider: &str,
    kind: ResponseKind,
    tool_calls: usize,
    content_chars: usize,
    ts_ms: u128,
) -> String {
    serde_json::json!({
        "ts": ts_ms as u64,
        "event": "necessity_shadow",
        "provider": provider,
        "model": features.model,
        "msg_count": features.msg_count,
        "tools_declared": features.tools_declared,
        "prompt_chars": features.prompt_chars,
        "stream": features.stream,
        "resp_kind": kind.as_str(),
        "tool_calls": tool_calls,
        "content_chars": content_chars,
    })
    .to_string()
}

/// 非流式成功补全落一条影子账（开关与路径均在此判定；IO 失败静默降级）。
pub fn note_necessity_shadow(request: &LlmRequest, response: &LlmResponse, provider: &str) {
    if !necessity_shadow_enabled() {
        return;
    }
    let path = match necessity_log_path() {
        Some(p) => p,
        None => return,
    };
    let features = NecessityFeatures::from_request(request, false);
    let kind = classify_response(response);
    let tool_calls = response.tool_calls.as_ref().map_or(0, |v| v.len());
    let line = necessity_event_line(
        &features,
        provider,
        kind,
        tool_calls,
        response.content.chars().count(),
        super::observability::now_ms(),
    );
    super::observability::append_line_to(&path, &line);
}

/// 流式成功流终了落一条影子账（聚合口径；features/path 受理时已解析）。
pub fn note_necessity_shadow_stream(
    path: &std::path::Path,
    features: &NecessityFeatures,
    provider: &str,
    saw_text: bool,
    saw_tools: bool,
    max_tool_calls: usize,
    content_chars: usize,
) {
    let kind = classify_stream_aggregate(saw_text, saw_tools);
    let line = necessity_event_line(
        features,
        provider,
        kind,
        max_tool_calls,
        content_chars,
        super::observability::now_ms(),
    );
    super::observability::append_line_to(path, &line);
}

/// 受理时快照（流式出口用）：开启且路径可用 ⇒ `Some((features, path))`；
/// 泵任务内不再读 env（一次解析，块级零环境开销）。
pub fn shadow_capture(
    request: &LlmRequest,
    stream: bool,
) -> Option<(NecessityFeatures, std::path::PathBuf)> {
    if !necessity_shadow_enabled() {
        return None;
    }
    let path = necessity_log_path()?;
    Some((NecessityFeatures::from_request(request, stream), path))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l1_action::nt_io::nt_io_provider::common::types::{FinishReason, ToolCallInfo, Usage};

    fn make_response(content: &str, tools: usize) -> LlmResponse {
        LlmResponse {
            content: content.to_string(),
            model: "mock".to_string(),
            usage: Usage::default(),
            finish_reason: FinishReason::Stop,
            tool_calls: if tools == 0 {
                None
            } else {
                Some(
                    (0..tools)
                        .map(|i| ToolCallInfo {
                            id: format!("tc-{}", i),
                            name: "tool".to_string(),
                            arguments: "{}".to_string(),
                            function: None,
                            call_type: None,
                        })
                        .collect(),
                )
            },
            reasoning: None,
        }
    }

    #[test]
    fn test_classify_response_kinds() {
        assert_eq!(classify_response(&make_response("hello", 0)), ResponseKind::Text);
        assert_eq!(classify_response(&make_response("", 1)), ResponseKind::ToolOnly);
        // 纯空白正文不算文本 ⇒ 仍是 tool_only
        assert_eq!(classify_response(&make_response("   \n", 2)), ResponseKind::ToolOnly);
        assert_eq!(classify_response(&make_response("hi", 1)), ResponseKind::Mixed);
        assert_eq!(classify_response(&make_response("", 0)), ResponseKind::Empty);
    }

    #[test]
    fn test_classify_stream_aggregate() {
        assert_eq!(classify_stream_aggregate(true, false), ResponseKind::Text);
        assert_eq!(classify_stream_aggregate(false, true), ResponseKind::ToolOnly);
        assert_eq!(classify_stream_aggregate(true, true), ResponseKind::Mixed);
        assert_eq!(classify_stream_aggregate(false, false), ResponseKind::Empty);
    }

    #[test]
    fn test_shadow_requested_gate() {
        assert!(shadow_requested(Some("1")));
        assert!(shadow_requested(Some("true")));
        assert!(shadow_requested(Some("ON")));
        assert!(!shadow_requested(Some("0")));
        assert!(!shadow_requested(Some("false")));
        assert!(!shadow_requested(None));
    }

    #[test]
    fn test_necessity_event_line_fields() {
        let features = NecessityFeatures {
            model: "mock-model".into(),
            msg_count: 2,
            tools_declared: 1,
            prompt_chars: 42,
            stream: false,
        };
        let line = necessity_event_line(&features, "prov", ResponseKind::ToolOnly, 1, 7, 123);
        let v: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(v["event"], "necessity_shadow");
        assert_eq!(v["model"], "mock-model");
        assert_eq!(v["msg_count"], 2);
        assert_eq!(v["tools_declared"], 1);
        assert_eq!(v["prompt_chars"], 42);
        assert_eq!(v["stream"], false);
        assert_eq!(v["resp_kind"], "tool_only");
        assert_eq!(v["tool_calls"], 1);
        assert_eq!(v["content_chars"], 7);
        assert_eq!(v["ts"], 123);
    }

    #[test]
    fn test_features_from_request() {
        let req = LlmRequest::new("m", "hello world");
        let f = NecessityFeatures::from_request(&req, true);
        assert_eq!(f.model, "m");
        assert_eq!(f.msg_count, 1);
        assert_eq!(f.tools_declared, 0);
        assert_eq!(f.prompt_chars, 11);
        assert!(f.stream);
    }

    #[test]
    fn test_note_stream_writes_jsonl_line() {
        let path = std::env::temp_dir().join(format!(
            "nt_necessity_append_test_{}.jsonl",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&path);
        let features = NecessityFeatures {
            model: "m2".into(),
            msg_count: 3,
            tools_declared: 2,
            prompt_chars: 9,
            stream: true,
        };
        note_necessity_shadow_stream(&path, &features, "prov-x", false, true, 1, 5);
        let body = std::fs::read_to_string(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        let v: serde_json::Value = serde_json::from_str(body.lines().next().unwrap()).unwrap();
        assert_eq!(v["event"], "necessity_shadow");
        assert_eq!(v["resp_kind"], "tool_only");
        assert_eq!(v["stream"], true);
        assert_eq!(v["provider"], "prov-x");
    }
}

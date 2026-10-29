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
//! P3 干跑（2026-10-19）：每次落账附三项纯函数裁决字段——`dry_run_verdict`
//! （响应侧归因，见 `dry_run_verdict`）与 `prefilter_candidate`/`prefilter_reason`
//! （请求侧预筛，见 `prefilter_candidate`）；本步仍是**零行为变更**。
//! ⛔ **enforce 仍未实现**：任何拦截/跳过都须先靠影子数据测得预筛假阳性率
//!    （宁可漏判、不可错杀），再过闸门评审单独做；且响应侧证据只能事后归因，
//!    enforce 起步只能依赖请求侧判据。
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

#[cfg(test)]
thread_local! {
    /// 测试专用线程局部覆盖（`(enabled, path)`）。
    ///
    /// 为什么必须有它：`std::env::set_var` 与其它测试线程的并发 `env::var` 读
    /// 是**数据竞争**（Rust 2024 已把 `set_var` 标 unsafe）。本套件实测抖动：
    /// 单跑 8/8 绿、并行偶发假红（2026-10-29，`test_necessity_shadow_jsonl_roundtrip`）。
    /// 线程局部 ⇒ 并行测试互不干扰，且生产路径零变化（`cfg(test)` 专属）。
    static TEST_SHADOW: std::cell::RefCell<Option<(bool, Option<std::path::PathBuf>)>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(test)]
pub fn set_test_shadow(enabled: bool, path: Option<std::path::PathBuf>) {
    TEST_SHADOW.with(|c| *c.borrow_mut() = Some((enabled, path)));
}

#[cfg(test)]
pub fn clear_test_shadow() {
    TEST_SHADOW.with(|c| *c.borrow_mut() = None);
}

#[cfg(test)]
fn test_shadow_override() -> Option<(bool, Option<std::path::PathBuf>)> {
    TEST_SHADOW.with(|c| c.borrow().clone())
}

pub fn necessity_shadow_enabled() -> bool {
    #[cfg(test)]
    if let Some((enabled, _)) = test_shadow_override() {
        return enabled;
    }
    shadow_requested(std::env::var("NEOTRIX_NECESSITY_SHADOW").ok().as_deref())
}

/// 影子账路径：`NEOTRIX_NECESSITY_LOG` 优先（`0`/`off` 关、路径改道）；
/// 未设 ⇒ 与出口账同路径。
pub fn necessity_log_path() -> Option<std::path::PathBuf> {
    #[cfg(test)]
    if let Some((_, path)) = test_shadow_override() {
        return path;
    }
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

/// 请求侧预筛阈值：单条消息、零工具声明、提示词字符数**严格小于**此值才成候选。
/// 保守起手（见 `prefilter_candidate`）；仅用于打标，⛔ 不得用于跳过任何调用。
pub const PREFILTER_PROMPT_CHARS_MAX: usize = 64;

/// 干跑裁决（post-hoc 归因，仅落账；enforce 未实现、⛔ 不得据此拦截）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkipVerdict {
    /// 证据不足或形态不符 —— 仍需 LLM（保守默认）。
    NeedsLlm,
    /// 强候选：响应纯工具调用且请求声明过工具 ⇒ 规则/程序可模仿。
    RuleReplaceable,
    /// 退化/不可判：空响应且未声明工具 —— 需人工复核。
    NeedsReview,
}

impl SkipVerdict {
    pub fn as_str(self) -> &'static str {
        match self {
            SkipVerdict::NeedsLlm => "needs_llm",
            SkipVerdict::RuleReplaceable => "rule_replaceable",
            SkipVerdict::NeedsReview => "needs_review",
        }
    }
}

/// 干跑裁决（响应侧归因）：
/// - `tool_only` 且声明过工具 ⇒ `RuleReplaceable`（调度类回合，规则可模仿强候选，
///   即「可机械替换率」下界口径的逐条版）；
/// - `empty` 且未声明工具 ⇒ `NeedsReview`（degenerate/不可判，进人工抽样队列）；
/// - 其余（含「空响应但声明过工具」）⇒ `NeedsLlm`（保守默认，宁可漏判）。
///
/// ⛔ 已知盲区：本判据消费**响应侧**证据，只能在调用后归因；enforce 若要下调请求，
///    必须先有纯请求侧判据（见 `prefilter_candidate`）并用影子数据测得假阳性率。
pub fn dry_run_verdict(features: &NecessityFeatures, kind: ResponseKind) -> SkipVerdict {
    match kind {
        ResponseKind::ToolOnly if features.tools_declared > 0 => SkipVerdict::RuleReplaceable,
        ResponseKind::Empty if features.tools_declared == 0 => SkipVerdict::NeedsReview,
        _ => SkipVerdict::NeedsLlm,
    }
}

/// 请求侧预筛候选（enforce 将来**在调用前**唯一能看到的判据；当前仅落账）。
///
/// 判据（保守起手）：`msg_count == 1 && tools_declared == 0
/// && prompt_chars < PREFILTER_PROMPT_CHARS_MAX`（64）。
/// 理由：单轮、无工具、极短提示 ≈ 路由标签/分类/模板补全形态，规则最可能兜住。
/// 假阳性风险：短提示也可能含高难推理（数学/代码片段），或真实上下文在 system/
/// 配置侧而不在消息里 —— 故只作干跑打标，⛔ 不得用于跳过任何调用。
pub fn prefilter_candidate(features: &NecessityFeatures) -> bool {
    features.msg_count == 1
        && features.tools_declared == 0
        && features.prompt_chars < PREFILTER_PROMPT_CHARS_MAX
}

/// 预筛理由（落账用；给出首个未过条件，便于后续按理由分桶测假阳性率）。
pub fn prefilter_reason(features: &NecessityFeatures) -> &'static str {
    if features.msg_count != 1 {
        "msg_count_not_one"
    } else if features.tools_declared > 0 {
        "tools_declared"
    } else if features.prompt_chars >= PREFILTER_PROMPT_CHARS_MAX {
        "prompt_chars_over_threshold"
    } else {
        "single_turn_no_tools_short_prompt"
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
        "dry_run_verdict": dry_run_verdict(features, kind).as_str(),
        "prefilter_candidate": prefilter_candidate(features),
        "prefilter_reason": prefilter_reason(features),
    })
    .to_string()
}

/// 非流式成功补全落一条影子账（开关与路径均在此判定；IO 失败静默降级）。
/// 行内干跑字段由 `necessity_event_line` 计算（`dry_run_verdict`/`prefilter_*`），
/// 本函数签名与行为不变。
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
/// 行内干跑字段同非流式路径（由 `necessity_event_line` 计算），签名不变。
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
    fn test_dry_run_verdict_branches() {
        let mut f = NecessityFeatures {
            model: "m".into(),
            msg_count: 1,
            tools_declared: 1,
            prompt_chars: 10,
            stream: false,
        };
        // 纯工具调用 + 声明过工具 ⇒ 规则可替换强候选
        assert_eq!(dry_run_verdict(&f, ResponseKind::ToolOnly), SkipVerdict::RuleReplaceable);
        assert_eq!(SkipVerdict::RuleReplaceable.as_str(), "rule_replaceable");
        // 纯文本 / 混合 ⇒ 仍需 LLM
        assert_eq!(dry_run_verdict(&f, ResponseKind::Text), SkipVerdict::NeedsLlm);
        assert_eq!(dry_run_verdict(&f, ResponseKind::Mixed), SkipVerdict::NeedsLlm);
        // 空响应且未声明工具 ⇒ 退化/不可判
        f.tools_declared = 0;
        assert_eq!(dry_run_verdict(&f, ResponseKind::Empty), SkipVerdict::NeedsReview);
        assert_eq!(SkipVerdict::NeedsReview.as_str(), "needs_review");
        assert_eq!(SkipVerdict::NeedsLlm.as_str(), "needs_llm");
        // 护栏：tool_only 但未声明工具（模型自说自话）不判可替换
        assert_eq!(dry_run_verdict(&f, ResponseKind::ToolOnly), SkipVerdict::NeedsLlm);
    }

    #[test]
    fn test_prefilter_candidate_boundaries() {
        let base = |msgs: usize, tools: usize, chars: usize| NecessityFeatures {
            model: "m".into(),
            msg_count: msgs,
            tools_declared: tools,
            prompt_chars: chars,
            stream: false,
        };
        // 阈值恰下方 ⇒ 候选
        let below = base(1, 0, PREFILTER_PROMPT_CHARS_MAX - 1);
        assert!(prefilter_candidate(&below));
        assert_eq!(prefilter_reason(&below), "single_turn_no_tools_short_prompt");
        // 恰到阈值（严格小于语义）与上方 ⇒ 非候选
        let at = base(1, 0, PREFILTER_PROMPT_CHARS_MAX);
        assert!(!prefilter_candidate(&at));
        assert_eq!(prefilter_reason(&at), "prompt_chars_over_threshold");
        assert!(!prefilter_candidate(&base(1, 0, PREFILTER_PROMPT_CHARS_MAX + 1)));
        // 声明了工具 ⇒ 无论多短都非候选
        let tools = base(1, 1, 1);
        assert!(!prefilter_candidate(&tools));
        assert_eq!(prefilter_reason(&tools), "tools_declared");
        // 多消息 ⇒ 非候选
        let multi = base(2, 0, 1);
        assert!(!prefilter_candidate(&multi));
        assert_eq!(prefilter_reason(&multi), "msg_count_not_one");
        // 记录口径：零字符提示（空串）也算候选，便于对账
        assert!(prefilter_candidate(&base(1, 0, 0)));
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
        // P3 干跑字段：tool_only + 声明过工具 ⇒ 可替换；多消息 ⇒ 非预筛候选
        assert_eq!(v["dry_run_verdict"], "rule_replaceable");
        assert_eq!(v["prefilter_candidate"], false);
        assert_eq!(v["prefilter_reason"], "msg_count_not_one");
    }

    #[test]
    fn test_event_line_prefilter_candidate_true() {
        let features = NecessityFeatures {
            model: "m3".into(),
            msg_count: 1,
            tools_declared: 0,
            prompt_chars: 5,
            stream: false,
        };
        let line = necessity_event_line(&features, "prov", ResponseKind::Text, 0, 3, 9);
        let v: serde_json::Value = serde_json::from_str(&line).unwrap();
        assert_eq!(v["dry_run_verdict"], "needs_llm");
        assert_eq!(v["prefilter_candidate"], true);
        assert_eq!(v["prefilter_reason"], "single_turn_no_tools_short_prompt");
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
        // 流式路径同时带干跑字段（与新字段接线一致）
        assert_eq!(v["dry_run_verdict"], "rule_replaceable");
        assert_eq!(v["prefilter_candidate"], false);
        assert_eq!(v["prefilter_reason"], "msg_count_not_one");
    }
}

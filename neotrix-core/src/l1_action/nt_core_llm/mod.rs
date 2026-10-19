//! Backward-compatible re-export: types migrated to l1_action::nt_io::nt_io_llm
//!
//! Provides `LlmProvider` trait (old interface) alongside `UnifiedLlm` (new interface).
//! Note: `LlmProviderType` is defined in `nt_io_provider::common::factory` (comprehensive 30+ variants).

pub use crate::l1_action::nt_io::nt_io_llm::{
    LlmError, LlmRequest, LlmResponse, Message, Role, Usage, FinishReason,
    Tool, ToolCallInfo, StructuredOutputConfig, DataTrust,
    UnifiedLlm, LlmRegistry, LlmProviderType,
};

use std::borrow::Cow;

use async_trait::async_trait;
use tokio::sync::mpsc;

/// Backward-compatible LlmProvider trait (old interface).
///
/// The new interface is `UnifiedLlm`. This trait exists so that existing
/// implementations (`OpenAiProvider`, `AnthropicProvider`, etc.) continue to compile.
/// Providers should implement both traits for full compatibility.
#[async_trait]
pub trait LlmProvider: Send + Sync {
    /// Set proxy URL for HTTP requests.
    fn set_proxy(&mut self, proxy_url: &str);

    /// Raw completion: send request, get full response.
    async fn complete_raw(&self, request: &LlmRequest) -> Result<LlmResponse, LlmError>;

    /// Streaming completion: returns a channel receiver of response chunks.
    async fn stream_complete_raw(
        &self,
        request: &LlmRequest,
    ) -> Result<mpsc::Receiver<Result<LlmResponse, LlmError>>, LlmError>;

    /// Data trust level for this provider.
    fn data_trust(&self) -> DataTrust;

    /// Complete (non-raw): delegates to complete_raw by default.
    async fn complete(&self, request: &LlmRequest) -> Result<LlmResponse, LlmError> {
        self.complete_raw(request).await
    }

    /// Stream complete: delegates to stream_complete_raw by default.
    async fn stream_complete(
        &self,
        request: &LlmRequest,
    ) -> Result<mpsc::Receiver<Result<LlmResponse, LlmError>>, LlmError> {
        self.stream_complete_raw(request).await
    }
}

/// CJK / 全角 字符判定 (1 token/char 口径)。
///
/// 2026-09-29：本地副本已删，改用唯一事实源。
/// 本处是**计量**（1 token/char 估算）⇒ 用宽口径 `is_cjk_wide`。
/// ⛔ 勿改用窄口径 `is_cjk_han` —— 那会让假名/谚文/全角被错判为
/// 「英文 1/4 char」，直接低估 token 数。
fn is_cjk_char(c: char) -> bool {
    neotrix_types::core::nt_cjk::is_cjk_wide(c)
}

/// Backward-compatible: estimate_tokens helper
///
/// CJK 感知: CJK/全角 1 token/char, 其余 4 chars/token (向下取整)。
/// 纯字节数 `len()/4` 会把中文高估 3 倍 (一个汉字 3 字节), 预算推导随之失真。
/// 非空输入至少 1 token; 空串 0 token。
///
/// 2026-09-27: ASCII 段由向上取整改为向下取整 ——
/// `nt_forecast::test_estimate_tokens_cjk_aware` 把本函数标为"单一事实源
/// (P0-7)", 要求 11 个 ASCII 字符 = 2 token (与 tiktoken cl100k 一致);
/// 向上取整会得 3。非空最小 1 的约定保留, 预算不足时由调用方按需加严。
///
/// ⚠️ 本函数是**估算（estimated 态）**，非 BPE 计数；需要真计数（counted 态）用
/// [`count_tokens`]（tiktoken cl100k，构建不可用自回退本函数）。两态数值可不同，
/// 见 [`count_tokens`] 口径警告。
pub fn estimate_tokens(text: &str) -> usize {
    // 空串同样走 `.max(1)`: nt_forecast 的"单一事实源"契约要求空串 = 1
    // (保守上界, 预算侧不为空串开口子)。
    let mut cjk = 0usize;
    let mut rest = 0usize;
    for c in text.chars() {
        if is_cjk_char(c) {
            cjk += 1;
        } else {
            rest += 1;
        }
    }
    (cjk + rest / 4).max(1)
}

/// counted 态：tiktoken cl100k_base **真计数**（T4 记账诚实化, 2026-10-19）。
///
/// 词表编译期嵌入（tiktoken-rs 0.12 `include_str!("assets/cl100k_base.tiktoken")`
/// 实证）⇒ 无运行期网络依赖；构建失败仅剩理论可能 ⇒ 返回 `None` 交由调用方回退。
/// CoreBPE 进程级 `OnceLock` 构建一次（首次调用有一次性构建开销）。
/// 空串 counted = 0（与 `estimate_tokens` 的空串=1 契约不同，见 `count_tokens`）。
pub fn count_tokens_precise(text: &str) -> Option<usize> {
    static CL100K: std::sync::OnceLock<Option<tiktoken_rs::CoreBPE>> = std::sync::OnceLock::new();
    let bpe = CL100K
        .get_or_init(|| tiktoken_rs::cl100k_base().ok())
        .as_ref()?;
    Some(bpe.encode_ordinary(text).len())
}

/// counted/estimated **二态统一入口**（T4）。
///
/// 优先 [`count_tokens_precise`]（counted 态）；仅构建不可用时回退
/// [`estimate_tokens`]（estimated 态，CJK 启发式）。
/// ⚠️ 两态数值可不同（长重复串/罕见字符差异最大）——**同一预算断言必须固定口径**，
/// 混用两态比较会让「预算内」判定漂移。热路径（逐行/逐字符循环）保持
/// `estimate_tokens`；结算/记账点用本函数。
pub fn count_tokens(text: &str) -> usize {
    resolve_token_count(count_tokens_precise(text), text)
}

/// 二态选择（纯函数，独立可测：counted 优先 / estimated 回退两个分支）。
fn resolve_token_count(precise: Option<usize>, text: &str) -> usize {
    precise.unwrap_or_else(|| estimate_tokens(text))
}

/// 截断标记 —— 全仓唯一字面源（T1 截断诚实化, 2026-10-19）。
///
/// 识别口径：输出**以本串结尾**（`ends_with`）即发生过截断。
/// ⛔ 不要拼接/改写本串 —— 识别方依赖精确等值。
pub const TRUNCATION_MARKER: &str = "…[truncated]";

/// 前缀裁剪：返回 `text` 的最长 char 边界前缀，使其内部计数 < `max_tokens`。
///
/// 内部计数与 `estimate_tokens` 同口径（CJK 1/char、其余 4/char 向下取整），
/// 但**不做** `.max(1)` 兜底 ⇒ 预算为 0 时返回空串。仅 `truncate_preserving` 消费。
fn truncate_prefix_at(text: &str, max_tokens: usize) -> &str {
    let mut cjk = 0usize;
    let mut ascii = 0usize;
    for (i, c) in text.char_indices() {
        if cjk + ascii / 4 >= max_tokens {
            return &text[..i];
        }
        if is_cjk_char(c) {
            cjk += 1;
        } else {
            ascii += 1;
        }
    }
    text
}

/// 截断到 `max_tokens`，**永不静默**（T1, 2026-10-19；签名 `&str` → `Cow`）。
///
/// 契约：
/// - 未超预算 ⇒ `Cow::Borrowed(text)`：零拷贝、字节不变。
/// - 超预算 ⇒ `Cow::Owned(prefix + TRUNCATION_MARKER)`：
///   ① 输出必以 `TRUNCATION_MARKER` 结尾（截断即标记，`ends_with` 可识别）；
///   ② `prefix` 是 `text` 的 char 边界前缀（绝不多字节切分、无重排/改写）；
///   ③ `max_tokens > tokens(标记)` 时 `estimate_tokens(输出) <= max_tokens`
///      （标记计入预算；拼接整串计数与分段计数之差 ≤ 1 ⇒ 预留 1 个 token 余量）；
///   ④ 退化 `max_tokens <= tokens(标记)` ⇒ 只返回标记本身
///      （诚实优先于预算：宁可超预算，不可无标记）。
///
/// ⚠️ token 数为 `estimate_tokens` 的保守估算（非真 tokenizer 计数）；
/// 真计数升级见 TODO `token-accounting-truthfulness`。
pub fn truncate_preserving(text: &str, max_tokens: usize) -> Cow<'_, str> {
    // 2026-09-27 修复: 原按**字节**切 (`&text[..max_chars]`), 对中文会切在
    // 多字节字符中间 → 直接 panic (违反禁 panic 铁律)。改为按 char 边界单调回退,
    // token 口径与 estimate_tokens 一致 (CJK 1 字 1 token, ASCII 4 字符 1 token)。
    // 2026-10-19 (T1): 静默截断 → 显式标记; 返回类型 `&str` → `Cow<'_, str>`。
    if estimate_tokens(text) <= max_tokens {
        return Cow::Borrowed(text);
    }
    let marker_tokens = estimate_tokens(TRUNCATION_MARKER);
    if max_tokens <= marker_tokens {
        return Cow::Owned(TRUNCATION_MARKER.to_string());
    }
    // 预留 `tokens(标记) + 1`：拼接后整串计数与分段计数之差 ≤ 1
    // （4/char 向下取整不可加所致），多留 1 使「输出 ≤ max_tokens」严格成立。
    let head = truncate_prefix_at(text, max_tokens - marker_tokens - 1);
    Cow::Owned(format!("{}{}", head, TRUNCATION_MARKER))
}

// ─── Additional backward-compatible stubs ──────────────────────────

/// Context budget calculation result
#[derive(Debug, Clone, Default)]
pub struct BudgetResult {
    pub input_tokens: usize,
    pub output_tokens: usize,
    /// ⛔ **未接线规格**（nt-unwired-spec）：本字段零读点 ——
    ///    功能已**声明**但读者未实现。⛔ **不要删**（删掉即销毁规格）。
    pub within_budget: bool,
    pub is_cliff: bool,
    pub messages_evicted: usize,
    pub tool_outputs_truncated: usize,
}

impl BudgetResult {
    pub fn retention_ratio(&self) -> f64 {
        if self.input_tokens + self.output_tokens == 0 {
            1.0
        } else {
            (self.input_tokens + self.output_tokens - self.messages_evicted) as f64
                / (self.input_tokens + self.output_tokens) as f64
        }
    }
}

/// Apply the context budget in place: evict oldest turns until the estimated
/// token count fits `max_tokens`.
///
/// Eviction order = oldest first, and the load-bearing anchors are never
/// dropped: System messages (task definition) and the trailing message (the
/// current request). `max_tokens == 0` means "budget disabled" → no eviction.
///
/// `tool_outputs_truncated` stays 0: this pass evicts whole turns only; tool
/// output truncation belongs to ContextPipeline layer 3
/// (`nt_agent_exec::budget_react_messages` documents the same contract).
pub fn apply_context_budget(messages: &mut Vec<Message>, max_tokens: usize) -> BudgetResult {
    let input_tokens = estimate_messages_tokens(messages);
    let mut total = input_tokens;
    let mut messages_evicted = 0usize;

    if max_tokens > 0 {
        while total > max_tokens {
            // 末条 (当前请求) 不可驱逐, System 不可驱逐。
            let evictable = messages.len().saturating_sub(1);
            match messages[..evictable].iter().position(|m| m.role != Role::System) {
                Some(idx) => {
                    // 同 estimate_messages_tokens 口径: content tokens + 4 协议开销
                    total = total.saturating_sub(estimate_tokens(&messages[idx].content) + 4);
                    messages.remove(idx);
                    messages_evicted += 1;
                }
                None => break,
            }
        }
    }

    BudgetResult {
        input_tokens,
        output_tokens: 0,
        within_budget: max_tokens == 0 || total <= max_tokens,
        // W1.1 compaction cliff: 上下文被压到保留率 < 35% = 任务成功率坍缩前兆。
        is_cliff: messages_evicted > 0
            && total.saturating_mul(100) < input_tokens.saturating_mul(35),
        messages_evicted,
        tool_outputs_truncated: 0,
    }
}

/// Estimate tokens in a list of messages.
///
/// 口径与下沉前 `core::nt_core_llm` 一致 (e2d73656): 每条 `estimate_tokens(content) + 4`
/// (role 标签 + tool 协议开销)。636d379c 误留 stub 返回 0, 导致 compaction
/// 预算推导为 0 并命中 `budget == 0` 早返, 测试 `test_compaction_*` 漂移, 故恢复真实现。
pub fn estimate_messages_tokens(messages: &[Message]) -> usize {
    let mut total = 0usize;
    for m in messages {
        total += estimate_tokens(&m.content);
        // role 标签 + 可能的 tool_calls/tool_call_id 协议开销
        total += 4;
    }
    total
}

/// Unified provider metadata (stub)
#[derive(Debug, Clone, Default)]
pub struct ProviderMetadata {
    pub name: String,
    pub version: String,
}

/// Provider capability flags
#[derive(Debug, Clone, Default)]
pub struct ProviderCapabilities {
    // ℹ️ `text` / `vision` 曾标为「未接线规格」，2026-10-12 复核后**撤销该标注**：
    // 本类型已被**同名但活着的** `nt_io_provider::catalog::ProviderCapabilities`
    // 取代（gateway `execution.rs` 以 `CatalogCapabilities` 消费，字段更全：
    // text/vision/audio/function_calling/streaming/context_window）。
    // 而本类型的 `UnifiedProvider::capabilities()` **恒返回 `default()`**
    // ⇒ 即使「接上」，得到的也是全 false 的默认值，与真实能力无关。
    // ⇒ 正确处置是**重复债**（本类型整体待退役），⛔ **不是**给这两个字段接线 ——
    //    接了等于引入第二个恒假的 capability 来源。
    // ⚠️ 这正是「同名 ≠ 同一符号」的活样本：按名字看「别处有引用」会判成
    //    「消费方已存在」，而引用到的其实是**另一个类型**。
    pub text: bool,
    pub vision: bool,
    pub tools: bool,
    pub streaming: bool,
}

/// Unified provider trait (stub, distinct from LlmProvider)
pub trait UnifiedProvider: Send + Sync {
    fn metadata(&self) -> ProviderMetadata;

    fn estimate_cost(&self, _request: &LlmRequest) -> CostEstimate {
        CostEstimate::default()
    }

    fn capabilities(&self) -> ProviderCapabilities {
        ProviderCapabilities::default()
    }

    fn health(&self) -> std::pin::Pin<Box<dyn std::future::Future<Output = HealthStatus> + Send + '_>> {
        Box::pin(async { HealthStatus::healthy() })
    }
}

/// Health status (stub)
#[derive(Debug, Clone, Default)]
pub struct HealthStatus {
    /// ⛔⚠️ **伪信号**（审计裁定 2026-10-07，`check-fake-signal` R1 命中）。
    ///
    /// **实测证据**：
    ///  1. 本 struct **零外部消费**（`nt_core_llm::HealthStatus` 全仓 0 处引用）；
    ///  2. `healthy: true` 的**唯一**赋值点是 `healthy()` 构造器（L233）
    ///     ⇒ 字面量取值集合 = `{true}`（**没有**任何 `false` 路径）
    ///     ⇒ ⛔ **不存在**「不健康」这个状态；
    ///  3. 唯一调用点 L220 `Box::pin(async { HealthStatus::healthy() })`
    ///     ⛔ **不检查任何东西**，直接返回「健康」；
    ///  4. 类型自称 `Health status (stub)` ⇒ 作者已标注它是桩。
    ///
    /// ⚠️ 后果：任何调用它做健康判断的代码，
    ///   得到的**永远是「健康 + OK」** ⇒ 比「没有健康 API」更危险。
    ///
    /// ⚠️ ⭐ **同名异型 ×13**：全仓至少 **8 个** `HealthStatus` 定义
    ///   （`ffi/types.rs`、`nt_core_platform/health.rs`、`runtime_monitor.rs`、
    ///   `healing/self_healing/health_monitor.rs` 等）
    ///   外加 `neotrix-types/shared_types.rs:64` 的**枚举**版本
    ///   （`Healthy/Degraded/Unhealthy` —— ⭐ **那个才有真正的三态**）。
    ///   ⇒ 只按名字查找**必然**取到错的那个。
    ///
    /// ⭐ 正解（需 owner 决策）：
    ///  (a) 让 L220 **真的检查**（它已有 `&self`/provider 列表可查）
    ///      并按结果构造 `healthy: true/false`；
    ///  (b) 或改用 `neotrix-types::shared_types::HealthStatus`（**已有三态**）
    ///      ⇒ ⛔ 别再定义第 9 个同名类型；
    ///  (c) ⛔ 或删除本 stub（零消费 ⇒ 删除无破坏）。
    /// ⛔ 我**不擅自删除**：属公开 API（L1 trait 的一部分）。
    pub healthy: bool,
    pub message: String,
}

impl HealthStatus {
    /// ⚠️ 返回**恒定**「健康」⇒ ⛔ 不是检查结果（见字段文档的裁定）
    pub fn healthy() -> Self {
        Self { healthy: true, message: "OK".into() }
    }
}

/// Cost estimate (stub)
#[derive(Debug, Clone, Default)]
pub struct CostEstimate {
    pub input_cost: f64,
    pub output_cost: f64,
    pub total_cost: f64,
    pub estimated_cost_usd: f64,
}

/// Register LLM self tests (stub)
pub fn register_llm_self_tests() -> Vec<String> {
    vec![]
}

/// Redact internal content (stub)
pub fn redact_internals(content: &str) -> String {
    content.to_string()
}

/// Egress privacy guard (stub)
pub fn egress_privacy_guard(content: &str) -> Result<String, LlmError> {
    Ok(content.to_string())
}

// ═══════════════════════════════════════════════════════════════════════════
// T1 截断诚实化（2026-10-19）—— 契约钉死
// 变异证据：去掉 `TRUNCATION_MARKER` 追加（即回到静默截断）⇒ 本组见红。
// 未截断路径零拷贝（Cow::Borrowed）⇒ 字节不变的 golden 约束。
// ═══════════════════════════════════════════════════════════════════════════
#[cfg(test)]
mod t1_truncation_honesty_tests {
    use super::*;

    /// 未超预算 ⇒ 零拷贝借出且字节不变。
    #[test]
    fn fits_returns_borrowed_byte_identical() {
        let text = "hello world 你好";
        let out = truncate_preserving(text, estimate_tokens(text));
        assert!(matches!(&out, Cow::Borrowed(_)), "未超预算必须零拷贝借出");
        let s: &str = &out;
        assert_eq!(s, text);
    }

    /// 截断发生 ⇒ 必以标记结尾；标记计入预算；前缀逐字节保留。
    #[test]
    fn truncation_marked_and_within_budget() {
        let text = "x".repeat(10_000);
        let out = truncate_preserving(&text, 100);
        let s: &str = &out;
        assert!(s.ends_with(TRUNCATION_MARKER), "截断未标记：静默截断复发");
        assert!(estimate_tokens(s) <= 100, "标记计入后不得超预算");
        let head = s.strip_suffix(TRUNCATION_MARKER).expect("尾标记存在");
        assert!(!head.is_empty(), "预算充裕时不得只剩标记");
        assert!(text.starts_with(head), "输出前缀必须逐字节是原文前缀");
    }

    /// 多字节安全：CJK 前缀不得切碎字符（回归 2026-09-27 字节切 panic 修复）。
    #[test]
    fn cjk_prefix_never_splits_char() {
        let text = "中".repeat(50);
        let out = truncate_preserving(&text, 5);
        let s: &str = &out;
        assert!(s.ends_with(TRUNCATION_MARKER));
        let head = s.strip_suffix(TRUNCATION_MARKER).expect("尾标记存在");
        assert!(head.chars().all(|c| c == '中'), "前缀只能是完整 CJK 字符");
        assert!(estimate_tokens(s) <= 5);
    }

    /// 退化预算（小于标记自身）⇒ 只给标记：宁可超预算，不可无标记。
    #[test]
    fn degenerate_budget_returns_marker_only() {
        let text = "z".repeat(64);
        let out = truncate_preserving(&text, 2); // tokens(标记)==3 > 2
        let s: &str = &out;
        assert_eq!(s, TRUNCATION_MARKER);
    }

    /// 二次截断：同预算原样借出（幂等）；再缩预算仍单标记结尾、仍守预算。
    #[test]
    fn already_marked_input_no_double_marker() {
        let text = "y".repeat(4096);
        let once = truncate_preserving(&text, 200);
        let once_s: &str = &once;
        assert!(once_s.ends_with(TRUNCATION_MARKER));
        let same = truncate_preserving(once_s, 200);
        let same_s: &str = &same;
        assert_eq!(same_s, once_s, "同预算应原样借出（幂等）");
        let twice = truncate_preserving(once_s, 100);
        let twice_s: &str = &twice;
        assert!(twice_s.ends_with(TRUNCATION_MARKER));
        assert!(estimate_tokens(twice_s) <= 100);
    }
}

#[cfg(test)]
mod t4_token_counting_tests {
    use super::*;

    #[test]
    fn counted_state_hits_cl100k_reference() {
        // P0-7 校准用例：cl100k("hello world") = 2。counted 态必须命中参考值。
        assert_eq!(count_tokens_precise("hello world"), Some(2));
        // 统一入口在 counted 可用时必须走 counted（不得静默回退）。
        assert_eq!(count_tokens("hello world"), 2);
    }

    #[test]
    fn counted_and_estimated_diverge_on_repetition() {
        // 长重复串是两态差异最大的形态之一（BPE 有长合并 token；估算按 len/4）。
        let text = "a".repeat(200);
        let est = estimate_tokens(&text); // 200/4 = 50
        let cnt = count_tokens(&text);
        assert!(
            cnt < est,
            "counted {} 应低于 estimated {}（200×'a' 合并不足 50 token）",
            cnt,
            est
        );
        assert_eq!(count_tokens_precise(&text), Some(cnt));
    }

    #[test]
    fn two_state_selection_both_branches_execute() {
        // counted 优先分支
        assert_eq!(resolve_token_count(Some(7), "任意文本"), 7);
        // 回退分支（真实执行，非空洞）：None ⇒ estimate 口径
        assert_eq!(
            resolve_token_count(None, "任意文本"),
            estimate_tokens("任意文本")
        );
        // 空串二态差异显式化：counted=0 / estimated=1 —— 记账须知悉。
        assert_eq!(resolve_token_count(Some(0), ""), 0);
        assert_eq!(resolve_token_count(None, ""), estimate_tokens(""));
    }
}

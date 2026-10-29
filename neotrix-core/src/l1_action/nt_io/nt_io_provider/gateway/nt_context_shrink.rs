//! 出口上下文压缩 — 吸收 headroom 的 ContentRouter / SmartCrusher / LogCompressor / CCR 模式。
//!
//! 判据（2026-10-20，`docs/architecture/ABSORPTION-HEADROOM-2026-10-20.md`）：
//! - 只压 `Role::Tool` 的大输出；system / assistant / user 一律不动。
//! - 两路确定性压缩：JSON（同构表格先无损折叠，否则保首尾/错误/数值离群/等距采样）、
//!   日志（保错误 ± 上下文/首尾；无 warn 去重）。
//! - 原文按内容哈希存入有界 TTL 存储，标记带 `id=`，`retrieve` 可取回。
//! - 必须在 `egress_privacy_guard` **之后**调用：先让隐私闸看全文，再压缩，
//!   否则被省略的密钥/隐私内容会绕过出口扫描。
//! - 默认开（`NEOTRIX_CONTEXT_SHRINK=0|off|false|no` 关）；
//!   压缩率不足 30% 或结构不匹配时原样返回，不做任何改写。

use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use sha2::{Digest, Sha256};

use crate::l1_action::nt_core_llm::{
    apply_context_budget, estimate_messages_tokens, estimate_tokens, DataTrust, LlmError, LlmProvider,
    LlmRequest, LlmResponse, Role,
};
use crate::l1_action::nt_io::nt_io_provider::common::privacy_guard::{
    egress_privacy_guard, trust_from_name,
};

/// JSON 数组至少这么多项才考虑压缩。
const JSON_MIN_ITEMS: usize = 8;
/// JSON 默认最多保留项数（对齐 headroom `max_items_after_crush=15`，此处 16）。
const JSON_MAX_KEEP: usize = 16;
/// 日志至少这么多行才考虑压缩。
const LOG_MIN_LINES: usize = 24;
/// 日志默认最多保留行数。
const LOG_MAX_KEEP: usize = 120;
/// 至少节省 30% 才采用压缩结果。
const MIN_SAVING_PCT: usize = 30;
/// 可恢复存储容量与空闲 TTL（对齐 headroom CCR 默认 30 分钟）。
const STORE_CAPACITY: usize = 128;
const STORE_TTL: Duration = Duration::from_secs(1800);
const STORE_MAX_LIFETIME_MULTIPLIER: u32 = 8;
/// 单条原文上限：超过则不压缩（保证 marker 一定可恢复，且不撑爆内存）。
const STORE_MAX_ENTRY_BYTES: usize = 4 * 1024 * 1024;
/// 存储总字节上限：超出按 LRU 逐出。
const STORE_MAX_TOTAL_BYTES: usize = 64 * 1024 * 1024;

const ERROR_KEYWORDS: &[&str] = &[
    "error",
    "failed",
    "failure",
    "exception",
    "panic",
    "fatal",
    "denied",
    "timeout",
    "timed out",
    "refused",
    "segfault",
    // 中文日志（本仓/本机常见）：只加高信号词，避免把普通叙述当错误。
    "错误",
    "失败",
    "异常",
    "超时",
    "拒绝",
];

/// 压缩配置。`from_env` 每次请求读一次环境变量（几次 `getenv`，相对网络可忽略）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShrinkConfig {
    pub enabled: bool,
    pub min_chars: usize,
    pub json_max_keep: usize,
    pub log_max_keep: usize,
}

impl Default for ShrinkConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            min_chars: 4096,
            json_max_keep: JSON_MAX_KEEP,
            log_max_keep: LOG_MAX_KEEP,
        }
    }
}

impl ShrinkConfig {
    /// 从环境读取配置：
    /// - `NEOTRIX_CONTEXT_SHRINK`：`0|off|false|no` 关闭，缺省开。
    /// - `NEOTRIX_CONTEXT_SHRINK_MIN_CHARS`：最小字符数，缺省 4096，下限 512。
    pub fn from_env() -> Self {
        let enabled = std::env::var("NEOTRIX_CONTEXT_SHRINK")
            .map(|v| {
                !matches!(
                    v.trim().to_ascii_lowercase().as_str(),
                    "0" | "off" | "false" | "no"
                )
            })
            .unwrap_or(true);
        let min_chars = std::env::var("NEOTRIX_CONTEXT_SHRINK_MIN_CHARS")
            .ok()
            .and_then(|v| v.trim().parse::<usize>().ok())
            .filter(|v| *v >= 512)
            .unwrap_or(4096);
        Self {
            enabled,
            min_chars,
            ..Self::default()
        }
    }
}

/// 压缩类型；`None` 表示本次调用没有实际替换任何消息。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ShrinkKind {
    #[default]
    None,
    Json,
    Log,
    Mixed,
}

impl ShrinkKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Json => "json",
            Self::Log => "log",
            Self::Mixed => "mixed",
        }
    }
}

/// 一次请求的出口压缩字符账（Unicode 标量数，不是 UTF-8 字节）。
///
/// 只统计**实际被替换**的 `Role::Tool` 消息；无压缩时为 `Default`。
/// 用 owned 值随调用链传递，不用全局原子量（并发流会串账）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ShrinkStats {
    pub kind: ShrinkKind,
    pub messages: u32,
    pub original_chars: u64,
    pub kept_chars: u64,
}

impl ShrinkStats {
    /// 由 `original - kept` 派生，避免字段漂移。
    pub fn saved_chars(&self) -> u64 {
        self.original_chars.saturating_sub(self.kept_chars)
    }

    fn record(&mut self, kind: ShrinkKind, original_chars: u64, kept_chars: u64) {
        self.messages = self.messages.saturating_add(1);
        self.original_chars = self.original_chars.saturating_add(original_chars);
        self.kept_chars = self.kept_chars.saturating_add(kept_chars);
        self.kind = match (self.kind, kind) {
            (ShrinkKind::None, next) => next,
            (current, next) if current == next => current,
            _ => ShrinkKind::Mixed,
        };
    }
}

/// 「装得下」判据的数字口径（由调用方送下来）。
///
/// 为什么不 import `ConversationBudget`：那属 L5（`nt_crystal_core::plugins`），
/// 本文件在 L1 —— 分层门（`check-layer-deps.sh --strict`，棘轮）会判红。故这里收
/// **裸数字**，由 L5 侧的 `ConversationBudget::fit_limits()` 把自己的档位送下来：
/// 依赖方向合法，且数字仍只有一个真源（本结构不定义任何新阈值）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FitLimits {
    /// 末段字节上限（= `ConversationBudget::last_section_bytes`）。
    pub last_section_bytes: usize,
    /// 单条消息字节上限（= `max_pair_bytes`）。
    pub max_pair_bytes: usize,
    /// 必须保留的最近消息条数（= `keep_qa_sections`）。底线保障：`shrink_request_to_fit`
    /// 永不丢掉最近这么多条，也永不丢 system。
    pub keep_recent: usize,
}

impl FitLimits {
    /// 兜底档（数字与 `ConversationBudget::global()` 一致）。仅在调用方拿不到预算
    /// 时使用 —— 口径真源仍是 L5 的预算，本函数只是把那份数字搬来兜底。
    pub fn fallback() -> Self {
        Self { last_section_bytes: 51_200, max_pair_bytes: 16_384, keep_recent: 1 }
    }
}

/// 一次「装窗」动作的账。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct FitReport {
    /// 丢掉的旧消息条数。
    pub dropped: u32,
    /// 截断过的消息条数。
    pub truncated: u32,
    /// 触到保护线（最近 N 条 / system）后**没**继续丢的次数 = 已不可再压。
    pub protected_hits: u32,
    /// 压完后的估算 token（含生成余量）。
    pub est_tokens: u32,
    /// 目标窗口（token）。
    pub target_tokens: u32,
    /// 是否已装进目标窗口。
    pub fits: bool,
}

/// 估算请求的 token 需求：prompt 估算 + `max_tokens` 生成余量。
///
/// 估算走**既有单一口径** `nt_core_llm::estimate_messages_tokens`（CJK 感知 +
/// 每条 4 token 协议开销），不新造第二套计数（AGENTS.md：复制即漂移源）。
pub fn estimate_request_tokens(request: &LlmRequest) -> u32 {
    let prompt = estimate_messages_tokens(&request.messages);
    u32::try_from(prompt).unwrap_or(u32::MAX).saturating_add(request.max_tokens)
}

/// 字节下切点：不切进 UTF-8 字符中间（`&s[..n]` 在非边界会 panic）。
fn floor_char_boundary(s: &str, n: usize) -> usize {
    if n >= s.len() {
        return s.len();
    }
    let mut i = n;
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

/// 把请求压进 `target_tokens`：先截断超长单条，再丢最旧的非 system 消息。
///
/// 保护线（写在逻辑里，不只是注释）：
/// - 永不丢 `Role::System`；
/// - 永不丢最近 `limits.keep_recent` 条（最近几段问答＝上下文的承重墙）；
/// - 单条超 `max_pair_bytes` 先截断（带 `…[fitted]` 标记）：截断优先于整条丢。
///
/// 驱逐与计数**复用** `apply_context_budget`（既有真源，只驱逐整轮、保 system 与
/// 末条）：做法是把保护区切下来暂存，只对「可动前缀」跑既有预算，再拼回。
/// 压不进就 `fits: false` 如实返回 —— 调用方据此扩窗/改路由，而不是假装压好了。
pub fn shrink_request_to_fit(
    request: &LlmRequest,
    target_tokens: u32,
    limits: FitLimits,
) -> (LlmRequest, FitReport) {
    let keep_recent = limits.keep_recent.max(1);
    let mut owned = request.clone();
    let mut report = FitReport { target_tokens, ..Default::default() };

    // 1) 截断超长单条（不动 system，也不动最近保护区）。
    let boundary = owned.messages.len().saturating_sub(keep_recent);
    for i in 0..owned.messages.len().min(boundary) {
        if matches!(owned.messages[i].role, Role::System) {
            continue;
        }
        let body = owned.messages[i].content.clone();
        if body.len() > limits.max_pair_bytes {
            let cut = floor_char_boundary(&body, limits.max_pair_bytes.saturating_sub(12));
            owned.messages[i].content = format!("{}…[fitted]", &body[..cut]);
            report.truncated = report.truncated.saturating_add(1);
        }
    }

    // 2) 驱逐：保护区暂存 ⇒ 只对前缀用既有 `apply_context_budget`。
    //    预算要同时扣掉「生成余量」**和「保护区自身占用」**：不扣保护区 ⇒ 前缀
    //    驱逐不足，拼回去照样超窗，被误判成「压不进」（本机实测 est 2333 > 2000）。
    let gen = request.max_tokens;
    let mut prefix: Vec<crate::l1_action::nt_core_llm::Message> =
        owned.messages.drain(0..owned.messages.len().min(boundary)).collect();
    let protected: Vec<crate::l1_action::nt_core_llm::Message> =
        std::mem::take(&mut owned.messages);
    let protected_est = estimate_messages_tokens(&protected) as u32;
    let budget = target_tokens
        .saturating_sub(gen)
        .saturating_sub(protected_est)
        .max(1) as usize;
    let before = prefix.len();
    let res = apply_context_budget(&mut prefix, budget);
    if !res.within_budget {
        report.protected_hits = report.protected_hits.saturating_add(1);
    }
    report.dropped = before.saturating_sub(prefix.len()) as u32;

    owned.messages = prefix;
    owned.messages.extend(protected);

    // 3) 末段上限：最后 keep_recent 条（会话末尾那一段）的字节不得超过
    //    last_section_bytes —— 它是会话的承重墙之一。这里从段里**最旧**的开始丢，
    //    绝不丢最后一条（当前请求）；丢到只剩一条仍超限 ⇒ fits=false，如实报告，
    //    不假装压进去了。
    let section_start = owned
        .messages
        .len()
        .saturating_sub(limits.keep_recent.max(1));
    let last_idx = owned.messages.len().saturating_sub(1);
    // 单位纪律：`last_section_bytes` 是**字节**上限（与 `max_pair_bytes`、
    // L5 `ConversationBudget::last_section_bytes` 同口径），故此处必须按
    // `content.len()` 字节计。早前误用 `estimate_tokens`（token）⇒ 阈值被
    // 放宽约 4 倍（ASCII），末段保护形同虚设（2026-10-29 修）。
    let mut section_bytes: usize = owned.messages[section_start..]
        .iter()
        .map(|m| m.content.len())
        .sum();
    let mut idx = section_start;
    while section_bytes > limits.last_section_bytes && idx < last_idx {
        let removed = owned.messages[idx].content.len();
        owned.messages.remove(idx);
        section_bytes = section_bytes.saturating_sub(removed);
        report.protected_hits = report.protected_hits.saturating_add(1);
        // remove 后同一索引处是下一条，idx 不增
    }

    report.est_tokens = estimate_request_tokens(&owned);
    report.fits = report.est_tokens <= target_tokens;
    (owned, report)
}

/// 对请求做出口压缩。无压缩时返回 `Cow::Borrowed`（零拷贝）。
pub fn shrink_request(request: &LlmRequest) -> Cow<'_, LlmRequest> {
    shrink_request_with_stats(request).0
}

/// 纯函数版本，便于测试与显式配置。
pub fn shrink_request_with<'a>(
    request: &'a LlmRequest,
    config: ShrinkConfig,
) -> Cow<'a, LlmRequest> {
    shrink_request_with_config_stats(request, config).0
}

/// 同 `shrink_request`，但同时返回压缩字符账（供出口账/自我循环消费）。
pub fn shrink_request_with_stats(request: &LlmRequest) -> (Cow<'_, LlmRequest>, ShrinkStats) {
    shrink_request_with_config_stats(request, ShrinkConfig::from_env())
}

/// 显式配置 + 字符账版本；测试与嵌入式调用方使用。
pub fn shrink_request_with_config_stats<'a>(
    request: &'a LlmRequest,
    config: ShrinkConfig,
) -> (Cow<'a, LlmRequest>, ShrinkStats) {
    if !config.enabled {
        return (Cow::Borrowed(request), ShrinkStats::default());
    }
    let mut owned: Option<LlmRequest> = None;
    let mut stats = ShrinkStats::default();
    for (idx, message) in request.messages.iter().enumerate() {
        if message.role != Role::Tool || message.content.len() < config.min_chars {
            continue;
        }
        let Some(shrunk) = shrink_content(&message.content, config) else {
            continue;
        };
        let kind = if serde_json::from_str::<serde_json::Value>(&message.content).is_ok() {
            ShrinkKind::Json
        } else {
            ShrinkKind::Log
        };
        stats.record(
            kind,
            message.content.chars().count() as u64,
            shrunk.chars().count() as u64,
        );
        let target = owned.get_or_insert_with(|| request.clone());
        if let Some(slot) = target.messages.get_mut(idx) {
            slot.content = shrunk;
        }
    }
    let result = match owned {
        Some(request) => Cow::Owned(request),
        None => Cow::Borrowed(request),
    };
    (result, stats)
}

/// 按内容哈希取回被压缩前的原文。返回 `None` 表示不存在或已过期。
pub fn retrieve(id: &str) -> Option<String> {
    let mut store = store().lock().unwrap_or_else(|e| e.into_inner());
    store.get(id)
}

/// 当前可恢复条目数（诊断用）。
pub fn stored_entries() -> usize {
    let store = store().lock().unwrap_or_else(|e| e.into_inner());
    store.map.len()
}

// ═══════════════════════════════════════════════════════════════════
// Provider 装饰器 — 对话主路径的接缝
// ═══════════════════════════════════════════════════════════════════

/// 在真实 provider 外面套一层「隐私闸 → 上下文压缩」。
///
/// 为什么需要它：`NeoCodexAgent` 通过 `ProviderCatalog::to_llm_provider()`
/// 直连 provider，**不经过 `GatewayV2::call_provider`**；只把压缩接在 gateway
/// 上，对话主路径（`react_loop` / `stream_react_loop` / interaction）吃不到。
/// 本装饰器挂在 `to_llm_provider` 的返回处，保持 provider 选择与模型参数不变。
///
/// 安全顺序与 gateway 一致：`egress_privacy_guard` 先看全文，再压缩；
/// 否则被省略的密钥/隐私内容会绕过出口扫描。
pub struct ShrinkProvider {
    inner: Arc<dyn LlmProvider>,
    provider_name: String,
    config: ShrinkConfig,
}

impl ShrinkProvider {
    /// 按环境配置（`NEOTRIX_CONTEXT_SHRINK*`）装饰 provider。
    pub fn new(inner: Arc<dyn LlmProvider>, provider_name: impl Into<String>) -> Self {
        Self::with_config(inner, provider_name, ShrinkConfig::from_env())
    }

    /// 显式配置版本；测试与嵌入式调用方使用。
    pub fn with_config(
        inner: Arc<dyn LlmProvider>,
        provider_name: impl Into<String>,
        config: ShrinkConfig,
    ) -> Self {
        Self {
            inner,
            provider_name: provider_name.into(),
            config,
        }
    }

    /// 先过隐私闸，再做压缩。返回 owned 请求；无压缩时避免二次 clone。
    fn prepare(&self, request: &LlmRequest) -> Result<LlmRequest, LlmError> {
        let mut req = request.clone();
        egress_privacy_guard(
            &mut req,
            trust_from_name(&self.provider_name),
            &self.provider_name,
        )
        .map_err(LlmError::InvalidRequest)?;
        let shrunk = shrink_request_with(&req, self.config);
        if let Cow::Owned(shrunk) = shrunk {
            return Ok(shrunk);
        }
        Ok(req)
    }
}

#[async_trait::async_trait]
impl LlmProvider for ShrinkProvider {
    fn set_proxy(&mut self, _proxy_url: &str) {
        // inner 是共享 `Arc`，且 provider 在创建时已用配置完成代理设置；
        // 运行期改代理不在本装饰器职责内，避免用 `Mutex` 包住整个 provider。
    }

    fn data_trust(&self) -> DataTrust {
        self.inner.data_trust()
    }

    async fn complete_raw(&self, request: &LlmRequest) -> Result<LlmResponse, LlmError> {
        let req = self.prepare(request)?;
        self.inner.complete_raw(&req).await
    }

    async fn stream_complete_raw(
        &self,
        request: &LlmRequest,
    ) -> Result<tokio::sync::mpsc::Receiver<Result<LlmResponse, LlmError>>, LlmError> {
        let req = self.prepare(request)?;
        self.inner.stream_complete_raw(&req).await
    }
}

fn store() -> &'static Mutex<ShrinkStore> {
    static GLOBAL: OnceLock<Mutex<ShrinkStore>> = OnceLock::new();
    GLOBAL.get_or_init(|| Mutex::new(ShrinkStore::new(STORE_CAPACITY, STORE_TTL)))
}

/// 内容路由：只识别 JSON 数组与日志两类；其余原样返回。
fn shrink_content(content: &str, config: ShrinkConfig) -> Option<String> {
    if content.len() > STORE_MAX_ENTRY_BYTES {
        return None;
    }
    // 合法 JSON 只走 JSON 路径：即使没有可压的大数组，也绝不能当日志压 ——
    // 日志路径会插入 `... [N lines omitted] ...` 文本，破坏 JSON 语法。
    if serde_json::from_str::<serde_json::Value>(content).is_ok() {
        return shrink_json(content, config);
    }
    // 我们只实现 JSON + 日志，没有 CodeCompressor。源码/代码块若被日志路径
    // 压掉中间行，模型拿到的是不可执行的片段，而自动取回尚未接线 ⇒ 直接跳过。
    if looks_like_code(content) {
        return None;
    }
    shrink_log(content, config)
}

/// 粗粒度源码探测：命中则不走日志压缩。
///
/// 只看前 80 行非空行，满足 ≥50% 的「代码形状」即判源码：行首语言关键字、
/// 行尾 `{` / `;` / `}`，或 diff 标记。这是**保守**启发式：宁可少压日志，
/// 也不把源码当日志丢掉中间行（headroom 的 CodeCompressor 未吸收）。
fn looks_like_code(content: &str) -> bool {
    const KEYWORDS: &[&str] = &[
        "fn ",
        "pub fn ",
        "impl ",
        "struct ",
        "enum ",
        "trait ",
        "use ",
        "mod ",
        "let ",
        "const ",
        "static ",
        "class ",
        "def ",
        "import ",
        "from ",
        "function ",
        "interface ",
        "package ",
        "public ",
        "private ",
        "protected ",
        "return ",
        "if ",
        "for ",
        "while ",
        "match ",
        "switch ",
        "#include",
        "#define",
        "///",
        "//",
        "/*",
        "*/",
        "```",
        "diff --git",
        "@@ ",
    ];
    let mut total = 0usize;
    let mut code = 0usize;
    for line in content.lines().take(80) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        total += 1;
        if KEYWORDS.iter().any(|keyword| trimmed.starts_with(keyword))
            || trimmed.ends_with('{')
            || trimmed.ends_with(';')
            || trimmed.ends_with('}')
        {
            code += 1;
        }
    }
    total >= 4 && code * 2 >= total
}

// ═══════════════════════════════════════════════════════════════════
// JSON 数组
// ═══════════════════════════════════════════════════════════════════

enum JsonTarget<'a> {
    /// 顶层数组。
    Top(&'a [serde_json::Value]),
    /// 对象里的单个大数组字段，例如 `{"results": [...]}`。
    Field {
        object: &'a serde_json::Map<String, serde_json::Value>,
        field: &'a str,
        items: &'a [serde_json::Value],
    },
}

fn shrink_json(content: &str, config: ShrinkConfig) -> Option<String> {
    let value: serde_json::Value = serde_json::from_str(content).ok()?;
    let target = json_target(&value)?;
    let items = match &target {
        JsonTarget::Top(items) => *items,
        JsonTarget::Field { items, .. } => *items,
    };

    // 先走 headroom 的「无损表格折叠」：同构对象数组 → columns + rows，
    // 保留全部值，只去掉重复键名；达到 30% 节省才采用，否则才降级为有损采样。
    if let Some(table) = lossless_table_value(items) {
        let output = match &target {
            JsonTarget::Top(_) => table,
            JsonTarget::Field { object, field, .. } => {
                let mut map = serde_json::Map::clone(object);
                map.insert(field.to_string(), table);
                serde_json::Value::Object(map)
            }
        };
        if let Ok(serialized) = serde_json::to_string(&output) {
            if is_worth_shrinking(content.len(), serialized.len()) {
                return Some(serialized);
            }
        }
    }

    let kept_indices = select_indices(items, config.json_max_keep);
    if kept_indices.len() >= items.len() {
        return None;
    }
    let kept: Vec<serde_json::Value> = kept_indices
        .iter()
        .filter_map(|idx| items.get(*idx).cloned())
        .collect();
    // 先算内容 id 用于 marker；只有确认值得压缩后才入库，避免无效尝试挤占存储。
    let id = content_id(content);
    let retrieve_hint = format!("neotrix context retrieve {id}");
    let meta = serde_json::json!({
        "id": id,
        "kind": "json_array",
        "original_items": items.len(),
        "kept_items": kept.len(),
        "omitted_items": items.len().saturating_sub(kept.len()),
        "retrieve": retrieve_hint,
    });

    let output = match target {
        // 顶层数组：`_neotrix_shrink` 哨兵作为首元素，仍是合法 JSON 数组
        // （对齐 headroom 的 `_constant_fields` / `_ccr_dropped` 哨兵约定）。
        JsonTarget::Top(_) => {
            let mut out = Vec::with_capacity(kept.len() + 1);
            out.push(serde_json::json!({ "_neotrix_shrink": meta }));
            out.extend(kept);
            serde_json::Value::Array(out)
        }
        // 字段数组：元数据作为对象的 `_neotrix_shrink` 键。
        JsonTarget::Field { object, field, .. } => {
            let mut map = serde_json::Map::clone(object);
            map.insert(field.to_string(), serde_json::Value::Array(kept));
            map.insert("_neotrix_shrink".to_string(), meta);
            serde_json::Value::Object(map)
        }
    };

    let serialized = serde_json::to_string(&output).ok()?;
    if !is_worth_shrinking(content.len(), serialized.len()) {
        return None;
    }
    insert_original(content);
    Some(serialized)
}

/// 同构对象数组 → `{"_neotrix_table": {"columns": [...], "rows": [[...]]}}`。
/// 值全保留（无损），只去掉每行重复的键名；非对象/键集不一致则返回 `None`。
fn lossless_table_value(items: &[serde_json::Value]) -> Option<serde_json::Value> {
    let first = items.first()?.as_object()?;
    if first.is_empty() {
        return None;
    }
    let keys: Vec<&String> = first.keys().collect();
    for item in items.iter().skip(1) {
        let object = item.as_object()?;
        if object.len() != keys.len() || keys.iter().any(|key| !object.contains_key(key.as_str())) {
            return None;
        }
    }
    let mut rows = Vec::with_capacity(items.len());
    for item in items {
        let object = item.as_object()?;
        let row: Vec<serde_json::Value> = keys
            .iter()
            .map(|key| {
                object
                    .get(key.as_str())
                    .cloned()
                    .unwrap_or(serde_json::Value::Null)
            })
            .collect();
        rows.push(serde_json::Value::Array(row));
    }
    let columns: Vec<serde_json::Value> = keys
        .iter()
        .map(|key| serde_json::Value::String((*key).clone()))
        .collect();
    Some(serde_json::json!({
        "_neotrix_table": {
            "columns": columns,
            "rows": rows,
            "row_count": items.len(),
        }
    }))
}

fn json_target(value: &serde_json::Value) -> Option<JsonTarget<'_>> {
    match value {
        serde_json::Value::Array(items) if items.len() >= JSON_MIN_ITEMS => {
            Some(JsonTarget::Top(items.as_slice()))
        }
        serde_json::Value::Object(map) => {
            let mut found: Option<(&str, &[serde_json::Value])> = None;
            for (key, value) in map {
                if let serde_json::Value::Array(items) = value {
                    if items.len() >= JSON_MIN_ITEMS {
                        if found.is_some() {
                            // 多个大数组：不猜，原样返回。
                            return None;
                        }
                        found = Some((key.as_str(), items.as_slice()));
                    }
                }
            }
            found.map(|(field, items)| JsonTarget::Field {
                object: map,
                field,
                items,
            })
        }
        _ => None,
    }
}

/// 选择要保留的下标：错误项 100%、首尾、数值离群、等距采样。
fn select_indices(items: &[serde_json::Value], max_keep: usize) -> Vec<usize> {
    let n = items.len();
    if n == 0 {
        return Vec::new();
    }
    let max_keep = max_keep.max(1).min(n);
    // 下标 -> 优先级（0 错误 / 1 首尾 / 2 离群 / 3 采样）。
    let mut priority: BTreeMap<usize, u8> = BTreeMap::new();

    // 首 30%（最多 4 项）/ 尾 15%（最多 3 项）。
    let first = ((n as f64 * 0.30).ceil() as usize).clamp(1, 4);
    for idx in 0..first.min(n) {
        mark_priority(&mut priority, idx, 1);
    }
    let last = ((n as f64 * 0.15).ceil() as usize).clamp(1, 3);
    for idx in n.saturating_sub(last)..n {
        mark_priority(&mut priority, idx, 1);
    }

    // 错误项全部保留，最多 8 项（先到先得，但不越过 max_keep）。
    let mut error_count = 0usize;
    for (idx, item) in items.iter().enumerate() {
        if error_count >= 8 {
            break;
        }
        if has_error_value(item) {
            mark_priority(&mut priority, idx, 0);
            error_count += 1;
        }
    }

    // 数值离群（> 2σ），最多 4 项。
    for idx in numeric_outliers(items).into_iter().take(4) {
        mark_priority(&mut priority, idx, 2);
    }

    // 不够 max_keep 时等距补齐。
    if priority.len() < max_keep {
        let need = max_keep - priority.len();
        let stride = n as f64 / (need + 1) as f64;
        for k in 1..=need {
            let idx = ((k as f64 * stride) as usize).min(n - 1);
            mark_priority(&mut priority, idx, 3);
        }
    }

    let mut scored: Vec<(u8, usize)> = priority.into_iter().map(|(idx, p)| (p, idx)).collect();
    scored.sort_unstable();
    scored.truncate(max_keep);
    let mut indices: Vec<usize> = scored.into_iter().map(|(_, idx)| idx).collect();
    indices.sort_unstable();
    indices.dedup();
    indices
}

fn mark_priority(priority: &mut BTreeMap<usize, u8>, idx: usize, p: u8) {
    priority
        .entry(idx)
        .and_modify(|existing| *existing = (*existing).min(p))
        .or_insert(p);
}

fn has_error_value(value: &serde_json::Value) -> bool {
    match value {
        serde_json::Value::String(text) => is_error_text(text),
        serde_json::Value::Array(items) => items.iter().any(has_error_value),
        serde_json::Value::Object(map) => map.values().any(has_error_value),
        _ => false,
    }
}

fn is_error_text(text: &str) -> bool {
    let lower = text.to_ascii_lowercase();
    ERROR_KEYWORDS.iter().any(|keyword| lower.contains(keyword))
}

/// 对每个数值字段做 2σ 离群检测；样本 < 5 的字段跳过。
fn numeric_outliers(items: &[serde_json::Value]) -> Vec<usize> {
    let mut by_field: HashMap<&str, Vec<(usize, f64)>> = HashMap::new();
    for (idx, item) in items.iter().enumerate() {
        if let serde_json::Value::Object(map) = item {
            for (key, value) in map {
                if let Some(number) = value.as_f64() {
                    if number.is_finite() {
                        by_field
                            .entry(key.as_str())
                            .or_default()
                            .push((idx, number));
                    }
                }
            }
        }
    }
    let mut outliers = Vec::new();
    for values in by_field.values() {
        if values.len() < 5 {
            continue;
        }
        let mean = values.iter().map(|(_, v)| *v).sum::<f64>() / values.len() as f64;
        let variance =
            values.iter().map(|(_, v)| (v - mean).powi(2)).sum::<f64>() / values.len() as f64;
        let sigma = variance.sqrt();
        if sigma <= f64::EPSILON {
            continue;
        }
        for (idx, value) in values {
            if ((value - mean) / sigma).abs() > 2.0 {
                outliers.push(*idx);
            }
        }
    }
    outliers.sort_unstable();
    outliers.dedup();
    outliers
}

// ═══════════════════════════════════════════════════════════════════
// 日志 / 构建输出
// ═══════════════════════════════════════════════════════════════════

fn shrink_log(content: &str, config: ShrinkConfig) -> Option<String> {
    let lines: Vec<&str> = content.lines().collect();
    if lines.len() < LOG_MIN_LINES {
        return None;
    }

    // 优先级：0 错误行 / 1 错误上下文 / 2 首尾。
    let mut priority: BTreeMap<usize, u8> = BTreeMap::new();
    let mut important = 0usize;
    for (idx, line) in lines.iter().enumerate() {
        if !is_important_line(line) {
            continue;
        }
        important += 1;
        priority
            .entry(idx)
            .and_modify(|existing| *existing = 0)
            .or_insert(0);
        let start = idx.saturating_sub(2);
        let end = (idx + 3).min(lines.len());
        for context in start..end {
            priority.entry(context).or_insert(1);
        }
    }
    if important == 0 {
        return None;
    }

    for idx in 0..3.min(lines.len()) {
        priority.entry(idx).or_insert(2);
    }
    for idx in lines.len().saturating_sub(8)..lines.len() {
        priority.entry(idx).or_insert(2);
    }

    // 保留超过 80% 说明没有压缩价值。
    if priority.len() * 5 >= lines.len() * 4 {
        return None;
    }

    let max_keep = config.log_max_keep.clamp(8, lines.len());
    let mut scored: Vec<(u8, usize)> = priority.into_iter().map(|(idx, p)| (p, idx)).collect();
    scored.sort_unstable();
    scored.truncate(max_keep);
    let mut chosen: Vec<usize> = scored.into_iter().map(|(_, idx)| idx).collect();
    chosen.sort_unstable();

    // 同 JSON：先算 id，确认值得压缩后再入库。
    let id = content_id(content);
    let mut output = String::with_capacity(content.len().min(16 * 1024));
    output.push_str(&format!(
        "[neotrix-shrink log id={id} lines={} kept={}]\n",
        lines.len(),
        chosen.len()
    ));
    let mut cursor = 0usize;
    for idx in chosen {
        if idx > cursor {
            output.push_str(&format!(
                "... [{} lines omitted] ...\n",
                idx.saturating_sub(cursor)
            ));
        }
        output.push_str(lines[idx]);
        output.push('\n');
        cursor = idx + 1;
    }
    if cursor < lines.len() {
        output.push_str(&format!(
            "... [{} lines omitted] ...\n",
            lines.len().saturating_sub(cursor)
        ));
    }
    output.push_str(&format!("[full output retrievable: id={id}]\n"));

    if !is_worth_shrinking(content.len(), output.len()) {
        return None;
    }
    insert_original(content);
    Some(output)
}

fn is_important_line(line: &str) -> bool {
    let lower = line.to_ascii_lowercase();
    ERROR_KEYWORDS.iter().any(|keyword| lower.contains(keyword))
        || lower.contains("traceback")
        || lower.contains("assert")
        || lower.contains("warning:")
        || lower.contains("npm err!")
        || lower.starts_with("error[")
        || lower.starts_with("failed")
}

// ═══════════════════════════════════════════════════════════════════
// 可恢复存储（CCR 模式）
// ═══════════════════════════════════════════════════════════════════

struct StoreEntry {
    original: String,
    created: Instant,
    last_access: Instant,
}

struct ShrinkStore {
    capacity: usize,
    ttl: Duration,
    max_total_bytes: usize,
    total_bytes: usize,
    map: HashMap<String, StoreEntry>,
    order: VecDeque<String>,
}

impl ShrinkStore {
    fn new(capacity: usize, ttl: Duration) -> Self {
        Self {
            capacity: capacity.max(1),
            ttl,
            max_total_bytes: STORE_MAX_TOTAL_BYTES,
            total_bytes: 0,
            map: HashMap::new(),
            order: VecDeque::new(),
        }
    }

    fn put(&mut self, original: &str) -> String {
        let id = content_id(original);
        let now = Instant::now();
        if original.len() > self.max_total_bytes {
            return id;
        }
        if self.map.contains_key(&id) {
            if let Some(entry) = self.map.get_mut(&id) {
                entry.last_access = now;
            }
            self.touch(&id);
            return id;
        }
        // 同时受条数与总字节约束；逐出最久未使用条目（`order` 队首）。
        while self.map.len() >= self.capacity
            || self.total_bytes.saturating_add(original.len()) > self.max_total_bytes
        {
            let Some(oldest) = self.order.pop_front() else {
                break;
            };
            if let Some(removed) = self.map.remove(&oldest) {
                self.total_bytes = self.total_bytes.saturating_sub(removed.original.len());
            }
        }
        self.total_bytes = self.total_bytes.saturating_add(original.len());
        self.map.insert(
            id.clone(),
            StoreEntry {
                original: original.to_string(),
                created: now,
                last_access: now,
            },
        );
        self.order.push_back(id.clone());
        id
    }

    /// 把最近访问的 id 移到队尾；`order` 容量 ≤128，O(n) 可接受。
    fn touch(&mut self, id: &str) {
        if let Some(pos) = self.order.iter().position(|item| item.as_str() == id) {
            if let Some(item) = self.order.remove(pos) {
                self.order.push_back(item);
            }
        }
    }

    fn get(&mut self, id: &str) -> Option<String> {
        let now = Instant::now();
        let expired = match self.map.get(id) {
            Some(entry) => {
                now.duration_since(entry.last_access) > self.ttl
                    || now.duration_since(entry.created)
                        > self.ttl.saturating_mul(STORE_MAX_LIFETIME_MULTIPLIER)
            }
            None => return None,
        };
        if expired {
            if let Some(removed) = self.map.remove(id) {
                self.total_bytes = self.total_bytes.saturating_sub(removed.original.len());
            }
            self.order.retain(|item| item.as_str() != id);
            return None;
        }
        let original = {
            let entry = self.map.get_mut(id)?;
            entry.last_access = now;
            entry.original.clone()
        };
        self.touch(id);
        Some(original)
    }
}

fn insert_original(original: &str) -> String {
    let mut store = store().lock().unwrap_or_else(|e| e.into_inner());
    store.put(original)
}

fn content_id(content: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(content.as_bytes());
    let digest = hasher.finalize();
    let mut id = String::with_capacity(24);
    for byte in digest.iter().take(12) {
        use std::fmt::Write;
        let _ = write!(id, "{:02x}", *byte);
    }
    id
}

fn is_worth_shrinking(original_len: usize, shrunk_len: usize) -> bool {
    if original_len == 0 {
        return false;
    }
    shrunk_len.saturating_mul(100) <= original_len.saturating_mul(100 - MIN_SAVING_PCT)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l1_action::nt_core_llm::{FinishReason, Message, Usage};
    use serde_json::json;

    fn test_config() -> ShrinkConfig {
        ShrinkConfig {
            enabled: true,
            min_chars: 512,
            json_max_keep: 16,
            log_max_keep: 120,
        }
    }

    struct CapturingProvider {
        seen: Mutex<Vec<LlmRequest>>,
    }

    #[async_trait::async_trait]
    impl LlmProvider for CapturingProvider {
        fn set_proxy(&mut self, _proxy_url: &str) {}

        fn data_trust(&self) -> DataTrust {
            DataTrust::Trusted
        }

        async fn complete_raw(&self, request: &LlmRequest) -> Result<LlmResponse, LlmError> {
            self.seen
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(request.clone());
            Ok(LlmResponse {
                content: "captured".to_string(),
                model: "capturing".to_string(),
                usage: Usage::default(),
                finish_reason: FinishReason::Stop,
                tool_calls: None,
                reasoning: None,
            })
        }

        async fn stream_complete_raw(
            &self,
            _request: &LlmRequest,
        ) -> Result<tokio::sync::mpsc::Receiver<Result<LlmResponse, LlmError>>, LlmError> {
            Err(LlmError::Unknown(
                "stream not used in this test".to_string(),
            ))
        }
    }

    #[test]
    fn stats_record_json_shrink_and_chars() {
        let original = sample_json_array();
        let request = LlmRequest {
            messages: vec![Message::tool("call_1", original.clone())],
            ..LlmRequest::new("m", "")
        };
        let (out, stats) = shrink_request_with_config_stats(&request, test_config());
        let Cow::Owned(out) = out else {
            panic!("large JSON tool output should shrink");
        };
        assert_eq!(stats.kind, ShrinkKind::Json);
        assert_eq!(stats.messages, 1);
        assert_eq!(stats.original_chars, original.chars().count() as u64);
        assert_eq!(
            stats.kept_chars,
            out.messages[0].content.chars().count() as u64
        );
        assert_eq!(stats.saved_chars(), stats.original_chars - stats.kept_chars);
        assert!(stats.saved_chars() > 0);
    }

    /// 回归：对话主路径用 `ShrinkProvider` 装饰真实 provider，
    /// 大工具输出必须在 inner provider 看到之前被压缩。
    #[tokio::test]
    async fn shrink_provider_compresses_tool_output_before_inner_provider() {
        let inner = Arc::new(CapturingProvider {
            seen: Mutex::new(Vec::new()),
        });
        let provider = ShrinkProvider::with_config(inner.clone(), "ollama", test_config());
        let original = sample_json_array();
        let request = LlmRequest {
            messages: vec![Message::tool("call_1", original.clone())],
            ..LlmRequest::new("m", "")
        };

        let response = provider.complete(&request).await.expect("complete");
        assert_eq!(response.content, "captured");

        let seen = inner.seen.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(seen.len(), 1, "inner provider must see exactly one request");
        let sent = &seen[0].messages[0].content;
        assert!(
            sent.len() < original.len(),
            "expected compressed tool output: {} -> {}",
            original.len(),
            sent.len()
        );
        assert!(
            sent.contains("_neotrix_shrink"),
            "compressed output must carry the recoverable marker"
        );
    }

    fn sample_json_array() -> String {
        let mut items: Vec<serde_json::Value> = (0..100)
            .map(|idx| json!({"id": idx, "status": "ok", "message": "all good"}))
            .collect();
        // 多一个键 ⇒ 非严格同构，强制走有损采样路径（无损表格路径另测）。
        items[57] = json!({
            "id": 57,
            "status": "error",
            "message": "connection timeout",
            "code": 500
        });
        serde_json::to_string(&items).unwrap_or_default()
    }

    #[test]
    fn json_array_keeps_error_and_round_trips() {
        let original = sample_json_array();
        let shrunk = shrink_content(&original, test_config()).expect("json array should shrink");
        assert!(
            shrunk.len() * 100 <= original.len() * 70,
            "expected >=30% savings: {} -> {}",
            original.len(),
            shrunk.len()
        );
        assert!(shrunk.contains("connection timeout"));
        assert!(shrunk.contains("_neotrix_shrink"));

        let parsed: serde_json::Value = serde_json::from_str(&shrunk).expect("valid json");
        let id = parsed[0]["_neotrix_shrink"]["id"]
            .as_str()
            .expect("metadata id");
        assert_eq!(retrieve(id).as_deref(), Some(original.as_str()));
    }

    #[test]
    fn json_object_with_results_field_keeps_shape() {
        let items: Vec<serde_json::Value> = (0..50)
            .map(|i| {
                if i == 7 {
                    json!({"id": i, "v": "ok", "code": 500})
                } else {
                    json!({"id": i, "v": "ok"})
                }
            })
            .collect();
        let original = json!({ "results": items }).to_string();
        let shrunk = shrink_content(&original, test_config()).expect("field array should shrink");
        let parsed: serde_json::Value = serde_json::from_str(&shrunk).expect("valid json");
        assert!(parsed.get("results").map(|v| v.is_array()).unwrap_or(false));
        assert!(parsed.get("_neotrix_shrink").is_some());
    }

    #[test]
    fn tabular_json_folds_losslessly() {
        let items: Vec<serde_json::Value> =
            (0..100).map(|i| json!({"id": i, "status": "ok"})).collect();
        let original = serde_json::to_string(&items).unwrap_or_default();
        let shrunk = shrink_content(&original, test_config()).expect("tabular array should fold");
        assert!(shrunk.len() * 100 <= original.len() * 70);
        let parsed: serde_json::Value = serde_json::from_str(&shrunk).expect("valid json");
        let rows = parsed["_neotrix_table"]["rows"]
            .as_array()
            .expect("rows array");
        assert_eq!(rows.len(), 100, "lossless fold must keep every row");
        assert_eq!(
            parsed["_neotrix_table"]["columns"]
                .as_array()
                .map(|columns| columns.len()),
            Some(2)
        );
    }

    #[test]
    fn log_keeps_errors_and_round_trips() {
        let mut lines: Vec<String> = (0..200)
            .map(|idx| format!("2026-10-20T00:00:00Z INFO tick {idx}"))
            .collect();
        lines[42] = "ERROR: database connection refused".to_string();
        lines[143] = "thread 'main' panicked at src/lib.rs:1: boom".to_string();
        let original = lines.join("\n");
        let shrunk = shrink_content(&original, test_config()).expect("log should shrink");
        assert!(shrunk.contains("database connection refused"));
        assert!(shrunk.contains("panicked"));
        assert!(shrunk.len() * 2 < original.len());
        let id = shrunk
            .split("id=")
            .nth(1)
            .and_then(|rest| rest.split_whitespace().next())
            .expect("marker id");
        assert_eq!(retrieve(id).as_deref(), Some(original.as_str()));
    }

    #[test]
    fn pretty_json_object_is_never_log_compressed() {
        let mut object = serde_json::Map::new();
        for idx in 0..80 {
            let value = if idx == 40 {
                json!({
                    "status": "error",
                    "payload": "x".repeat(20),
                })
            } else {
                json!({
                    "status": "ok",
                    "payload": "x".repeat(20),
                })
            };
            object.insert(format!("field_{idx}"), value);
        }
        let original = serde_json::to_string_pretty(&serde_json::Value::Object(object))
            .expect("serialize pretty json");
        assert!(original.lines().count() >= 24);
        assert!(
            shrink_content(&original, test_config()).is_none(),
            "valid JSON without a big array must not be mangled by the log path"
        );
    }

    #[test]
    fn source_code_is_never_log_compressed() {
        let mut source = String::from("// error handling in module\nfn main() {\n");
        for idx in 0..40 {
            source.push_str(&format!("    let value_{idx} = compute({idx});\n"));
        }
        source.push_str("}\n");

        // 夹具本身必须会被日志路径压，否则本测试没有区分力。
        assert!(
            shrink_log(&source, test_config()).is_some(),
            "fixture must be compressible by the log path"
        );
        assert!(
            shrink_content(&source, test_config()).is_none(),
            "source code must not be treated as a log (no CodeCompressor absorbed)"
        );
    }

    #[test]
    fn plain_tool_text_is_untouched() {
        let content = "a".repeat(10_000);
        let request = LlmRequest {
            messages: vec![Message::tool("call_1", content.clone())],
            ..LlmRequest::new("m", "")
        };
        let outcome = shrink_request_with(&request, test_config());
        assert!(matches!(&outcome, Cow::Borrowed(_)));
        assert_eq!(outcome.messages[0].content, content);
    }

    #[test]
    fn system_and_user_messages_are_never_shrunk() {
        let original = sample_json_array();
        let request = LlmRequest {
            messages: vec![
                Message::system(original.clone()),
                Message::user(original.clone()),
                Message::tool("call_1", original.clone()),
            ],
            ..LlmRequest::new("m", "")
        };
        let outcome = shrink_request_with(&request, test_config());
        assert!(matches!(&outcome, Cow::Owned(_)));
        assert_eq!(outcome.messages[0].content, original);
        assert_eq!(outcome.messages[1].content, original);
        assert_ne!(outcome.messages[2].content, original);
    }

    #[test]
    fn disabled_config_is_zero_copy() {
        let original = sample_json_array();
        let request = LlmRequest {
            messages: vec![Message::tool("call_1", original)],
            ..LlmRequest::new("m", "")
        };
        let config = ShrinkConfig {
            enabled: false,
            ..test_config()
        };
        assert!(matches!(
            &shrink_request_with(&request, config),
            Cow::Borrowed(_)
        ));
    }

    #[test]
    fn store_evicts_oldest_and_expires() {
        let mut store = ShrinkStore::new(2, Duration::from_secs(60));
        let a = store.put("alpha");
        let b = store.put("beta");
        let _c = store.put("gamma");
        assert!(store.get(&a).is_none());
        assert!(store.get(&b).is_some());

        let mut ttl_store = ShrinkStore::new(4, Duration::from_millis(1));
        let id = ttl_store.put("short lived");
        std::thread::sleep(Duration::from_millis(5));
        assert!(ttl_store.get(&id).is_none());
    }

    #[test]
    fn store_lru_keeps_recently_read_entry() {
        let mut store = ShrinkStore::new(2, Duration::from_secs(60));
        let a = store.put("alpha");
        let b = store.put("beta");
        assert_eq!(store.get(&a).as_deref(), Some("alpha"));
        let _c = store.put("gamma");
        assert_eq!(
            store.get(&a).as_deref(),
            Some("alpha"),
            "recently read entry must survive eviction"
        );
        assert!(store.get(&b).is_none(), "untouched entry is the LRU");
    }

    #[test]
    fn store_reinsert_after_expiry_does_not_self_evict() {
        let mut store = ShrinkStore::new(2, Duration::from_millis(50));
        let first = store.put("alpha");
        std::thread::sleep(Duration::from_millis(60));
        assert!(store.get(&first).is_none());
        let a = store.put("alpha");
        let _b = store.put("beta");
        // Touch `a` so `beta` is the LRU. A stale duplicate order entry would make
        // the next insert evict the live `alpha` instead.
        assert_eq!(store.get(&a).as_deref(), Some("alpha"));
        let _c = store.put("gamma");
        assert_eq!(store.get(&a).as_deref(), Some("alpha"));
    }

    #[test]
    fn small_json_array_is_not_worth_shrinking() {
        let original = json!([{"id": 1}, {"id": 2}, {"id": 3}]).to_string();
        assert!(shrink_content(&original, test_config()).is_none());
    }
}

//! # nt_crystal_task_fusion — 晶体任务闭环
//!
//! 之前设计的任务机制落地：晶体内核智能拆解 → 需要推理的小任务分发给
//! LLM 问答 → 答案智能融合 → 汇总成后续任务。
//!
//! ```text
//! goal ──suggest（晶体记忆感知拆解：Solution/Theory/Episode 命中 + 兜底切分）
//!           │
//!           ▼
//!        dispatch（Reasoning 走 NtLlmAsk 问答；Deterministic 走晶体经验直给，零 LLM 开销）
//!           │
//!           ▼
//!        fuse（置信度加权共识聚类 + 少数派/矛盾报告）──后续任务队列 follow_ups
//!           │                                              （失败重试 / 矛盾裁决 / 低置信复核 / 人工确认）
//!           ▼
//!        report（含 JEV 决策留痕 + 校准分；follow_ups 可直接再跑 run 闭环）
//! ```
//!
//! ## JEV 接线点（R-P79：外部机制同会话接到生产）
//! - **J1 拆解分级 = JEV Choice**：每个候选子任务在
//!   `{reasoning, deterministic, skip}` 上的概率分布 → `ChoiceAnswer::new`
//!   自动给出 confidence + margin；胶着（margin < 0.05）经
//!   `abstain_if_contested` 弃权转人工确认。
//! - **J2 回复可信 = JEV Noul**：每条 LLM 回答经 `NoulAnswer::new`
//!   归一（"该回答可信？"），`< 0.7` 自动挂 `needs_review`。
//! - **J3 融合裁决 = Noul + RiskTier**：获胜簇权重占比 → Noul
//!   （"融合结论为真？"）；`RiskTier::decide` 定 Automate 直接进后续任务
//!   还是 HumanReview 进人工队列。
//! - **J4 校准尺 = eval::brier_score**：报告 `calibration = 1 - brier`
//!   （簇权重作概率、是否共识作正确性代理），融合质量可度量。
//! - **J5 决策留痕 = JevResultSet**：每子任务分级 Choice + 融合 Noul
//!   全量记录，可审计、可复跑。
//!
//! # Safety
//! - 纯内存 + trait 注入的 LLM，无 IO、无锁、无 unsafe (R-P1)。
//! - 生产代码无 `unwrap/expect/panic`；浮点排序用
//!   `partial_cmp().unwrap_or(Equal)`（与 `nt_core_task_dispatcher` 一致）。
//! - 单条 LLM 失败只记 `failed`，不掀翻整轮（弹性）。

use super::CrystalCore;
use super::nt_star_atlas::NtStarAtlas;
use super::nt_crystal_reasoning::NtCrystalReasoningKernel;
use crate::l5_cognition::nt_jev::{
    abstain_if_contested, brier_score, is_abstained, ChoiceAnswer, JevDecision, JevResultSet,
    NoulAnswer, RiskDecision, RiskTier,
};
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

// ============================================================================
// 文本相似度（分词/截断核心见 `neotrix_types::nt_text_util`；此处仅留 Jaccard）
// ============================================================================

/// 关键词集（Jaccard 集合形状；小写）。
/// 2026-10-10: 分词核心收至 `neotrix_types::nt_text_util::recall_tokens`
/// （与 serve agent 环共用）；此处仅保留小写 + HashSet 适配。
/// 行为修正：旧实现先过滤全部 CJK 字再 windows(2)，产跨标点伪 bigram
/// （如"好,世界"→"好世"）；现连续段内组词，与 serve 同口径。
/// 重建注：本委托曾被他窗回退，经裁决重建（见 nt_text_util 模块头注记）。
fn keywords(text: &str) -> HashSet<String> {
    neotrix_types::nt_text_util::recall_tokens(text, true)
        .into_iter()
        .collect()
}

fn jaccard(a: &HashSet<String>, b: &HashSet<String>) -> f64 {
    if a.is_empty() || b.is_empty() {
        return 0.0;
    }
    let inter = a.intersection(b).count() as f64;
    let union = (a.len() + b.len()) as f64 - inter;
    if union <= 0.0 {
        0.0
    } else {
        (inter / union).clamp(0.0, 1.0)
    }
}

/// 2026-10-10: 唯一实现收至 `neotrix_types::nt_text_util::truncate_chars`
/// （与 serve agent 环共用）。重建注：同上。
fn truncate_chars(s: &str, n: usize) -> String {
    neotrix_types::nt_text_util::truncate_chars(s, n)
}

/// 单轮 prompt 侧 token 估计（目标＋各子任务问题），口径与
/// `l1_action::nt_core_llm::estimate_tokens` 一致（CJK 1 字 1 token，
/// ASCII 4 字符 1 token）。只计 prompt，不含模型输出 ——
/// 输出不可预知，估计值是预算下界而非实际开销（调用方须按此理解）。
pub fn estimate_run_tokens(goal: &str, subtasks: &[NtCrystalSubtask]) -> usize {
    let mut total = crate::l1_action::nt_core_llm::estimate_tokens(goal);
    for st in subtasks {
        total = total.saturating_add(crate::l1_action::nt_core_llm::estimate_tokens(&st.question));
    }
    total
}

// ============================================================================
// 类型
// ============================================================================

/// 子任务路由：推理走 LLM，确定性走晶体经验直给，胶着/低价值跳过。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NtSubtaskRoute {
    Reasoning,
    Deterministic,
    Skip,
}

/// 晶体拆解出的子任务（J1：route 由 JEV Choice 产生并留痕）。
#[derive(Debug, Clone)]
pub struct NtCrystalSubtask {
    pub id: String,
    pub title: String,
    pub question: String,
    pub route: NtSubtaskRoute,
    pub route_decision: JevDecision,
    pub confidence: f64,
    /// 来源：`Solution:<id>` / `Theory:<id>` / `Episode:<id>` / `Star:<id>` / `fallback:split`。
    pub provenance: String,
    /// Deterministic 子任务的本地直给答案（晶体经验原文）。
    pub local_answer: Option<String>,
    /// 晶核基于本地记忆为 Reasoning 子任务生成的草案（"晶核先试"）。
    /// 若 `Some` 且 `local_confidence >= config.local_draft_threshold`，
    /// dispatch 直接用草案，不再调用第三方 LLM —— 降低非必要模型调用。
    pub local_draft: Option<String>,
    /// 草案置信度 0.0..=1.0，由 provenance 命中记忆的质量分数导出。
    pub local_confidence: f64,
    /// 子任务领域标签（来自命中的 Solution/Theory/Episode 的 domain），
    /// 供 `NtLlmAsk::ask_with_domain` 按 domain 选模型。空字符串 = 未知，走默认模型。
    pub domain: String,
}

/// LLM 单次问答回复。
#[derive(Debug, Clone)]
pub struct NtLlmReply {
    pub text: String,
    pub confidence: f64,
    pub model: String,
}

/// LLM 问答抽象：同步 trait（与 L1 `ReasoningEngineProvider` 同形），
///
/// 异步 Provider 由调用方桥接（block_on 或产出回复后注入），晶体侧保持纯同步可测。
pub trait NtLlmAsk: Send + Sync {
    fn ask(&self, prompt: &str) -> Result<NtLlmReply, NtTaskFusionError>;

    /// 带 domain 的问答：实现类可根据 domain 选不同模型（"晶核主导，模型按需调用"）。
    /// 默认回退到 `ask`，忽略 domain —— 现有实现无需改动即可继续工作。
    fn ask_with_domain(
        &self,
        prompt: &str,
        _domain: &str,
    ) -> Result<NtLlmReply, NtTaskFusionError> {
        self.ask(prompt)
    }

    /// 流式问答：逐块回调，返回 false 即取消。
    /// 默认实现 = 非流式 ask + 全文一次回调（行为与 ask 一致）。
    fn ask_stream(
        &self,
        prompt: &str,
        on_chunk: &dyn Fn(&str) -> bool,
    ) -> Result<NtLlmReply, NtTaskFusionError> {
        let reply = self.ask(prompt)?;
        let _ = on_chunk(&reply.text);
        Ok(reply)
    }

    /// 带 domain 的流式问答：默认回退到 `ask_stream`，忽略 domain。
    fn ask_stream_with_domain(
        &self,
        prompt: &str,
        _domain: &str,
        on_chunk: &dyn Fn(&str) -> bool,
    ) -> Result<NtLlmReply, NtTaskFusionError> {
        self.ask_stream(prompt, on_chunk)
    }
}

/// 进度接收器（TUI 工作相实时渲染用；None = 静默）。
/// 全默认空实现，按需覆盖；`cancelled` 被轮询用于 Esc 中断。
pub trait NtProgressSink: Send + Sync {
    fn on_subtask_start(&self, _subtask_id: &str, _title: &str) {}
    fn on_answer_chunk(&self, _subtask_id: &str, _delta: &str) {}
    fn on_subtask_done(&self, _subtask_id: &str, _success: bool) {}
    fn cancelled(&self) -> bool {
        false
    }
}

/// 代码校验抽象：P1 纯内存接线（执行面 P2 由调用方实现）。
/// 默认不接线（`verifier=None`）时行为零变更；校验失败记 `failed`，
/// 由既有 `follow_ups` 重试语义回流。
pub trait NtCodeVerify: Send + Sync {
    fn check(&self, lang: &str, code: &str) -> Result<(), String>;
}

/// 测试用计数校验器：记录被调次数与收到的语言（供透传测试断言"真的被调到"）。
///
/// 为什么住在本文件（trait 定义处）而不是各自测试模块：`NtCodeVerify` 的桩
/// 必须与 trait 同源，trait 改签名时只有一处需要改，避免两个模块各写一份
/// 悄悄漂移的副本。`#[cfg(test)]` ⇒ 不进任何生产二进制。
#[cfg(test)]
pub(crate) struct CountingVerifier {
    pub(crate) calls: std::sync::Mutex<Vec<(String, String)>>,
    /// 非 `Ok` 时返回该消息（模拟编译器报错），`None` = 一律通过。
    pub(crate) fail_with: Option<String>,
}

#[cfg(test)]
impl CountingVerifier {
    pub(crate) fn passing() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            calls: std::sync::Mutex::new(Vec::new()),
            fail_with: None,
        })
    }

    pub(crate) fn failing(msg: &str) -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            calls: std::sync::Mutex::new(Vec::new()),
            fail_with: Some(msg.to_string()),
        })
    }

    pub(crate) fn count(&self) -> usize {
        self.calls.lock().map(|c| c.len()).unwrap_or(0)
    }
}

#[cfg(test)]
impl NtCodeVerify for CountingVerifier {
    fn check(&self, lang: &str, code: &str) -> Result<(), String> {
        if let Ok(mut c) = self.calls.lock() {
            c.push((lang.to_string(), code.to_string()));
        }
        match &self.fail_with {
            Some(m) => Err(m.clone()),
            None => Ok(()),
        }
    }
}

/// 从答案文本提取首个围栏代码块（纯函数，无 IO）。
/// 返回 `(语言, 代码)`；无围栏或围栏无语言即 `("", code)`（未知语言不校验）。
/// 支持 ```lang / ~~~lang 与 ` ``` ` 闭合；内容保留原样。
pub fn extract_code_block(text: &str) -> Option<(&str, String)> {
    let lines = text.lines();
    let mut current: Option<(&str, Vec<&str>)> = None;
    for line in lines {
        let trimmed = line.trim();
        if trimmed.starts_with("```") || trimmed.starts_with("~~~") {
            if let Some((lang, code)) = current.take() {
                let joined = code.join("\n");
                return Some((lang, joined.trim().to_string()));
            }
            let info = trimmed[3..].trim();
            let lang = info.split_whitespace().next().unwrap_or("").trim();
            current = Some((lang, Vec::new()));
        } else {
            let closes = trimmed.starts_with("```") || trimmed.starts_with("~~~");
            if closes {
                let done = current.take();
                if let Some((lang, lines)) = done {
                    let joined = lines.join("\n");
                    return Some((lang, joined.trim().to_string()));
                }
            } else if let Some((_, code)) = current.as_mut() {
                code.push(line);
            }
        }
    }
    current.map(|(lang, lines)| {
        let joined = lines.join("\n");
        (lang, joined.trim().to_string())
    })
}

/// 校验答案中的代码块：无围栏/未知语言即跳过（不证伪，R-SCAN）。
fn verify_code_answer(verifier: &dyn NtCodeVerify, text: &str) -> Result<(), String> {
    match extract_code_block(text) {
        None => Ok(()),
        Some((lang, code)) => {
            if lang.is_empty() {
                return Ok(());
            }
            verifier
                .check(lang, &code)
                .map_err(|e| format!("{lang} 校验失败：{e}"))
        }
    }
}

/// 融合错误。
#[derive(Debug, thiserror::Error)]
pub enum NtTaskFusionError {
    #[error("LLM ask failed: {0}")]
    Llm(String),
}

/// 带评分的单条答案（J2：verdict 为 JEV Noul）。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct NtScoredAnswer {
    pub subtask_id: String,
    pub text: String,
    pub confidence: f64,
    pub verdict: NoulAnswer,
    pub model: String,
}

/// 答案共识簇。
#[derive(Debug, Clone)]
pub struct NtAnswerCluster {
    pub representative: String,
    pub member_ids: Vec<String>,
    pub weight: f64,
    pub avg_confidence: f64,
}

/// 融合结论（J3：verdict Noul + risk RiskTier 裁决）。
#[derive(Debug, Clone)]
pub struct NtFusedAnswer {
    pub text: String,
    pub confidence: f64,
    pub verdict: NoulAnswer,
    pub risk: RiskDecision,
    pub clusters: Vec<NtAnswerCluster>,
    pub minority: Vec<String>,
    pub contradictions: Vec<String>,
    /// 实际熔入结论的子任务 ID。
    pub used_ids: Vec<String>,
}

/// 整轮报告：follow_ups 可直接再跑 `run`，形成后续任务闭环。
#[derive(Debug, Clone)]
pub struct NtTaskLoopReport {
    pub goal: String,
    pub subtasks: Vec<NtCrystalSubtask>,
    pub answers: Vec<NtScoredAnswer>,
    /// (subtask_id, error)：单点失败记录，不阻断整轮。
    pub failed: Vec<(String, String)>,
    pub fused: NtFusedAnswer,
    pub follow_ups: Vec<String>,
    /// J5：子任务分级 Choice + 融合 Noul，全量留痕。
    pub decisions: JevResultSet,
    /// J4：`1 - brier_score`，融合校准度 0.0..=1.0。
    pub calibration: f64,
}

/// 闭环配置。
#[derive(Debug, Clone, Copy)]
pub struct NtTaskLoopConfig {
    pub max_subtasks: usize,
    pub min_answer_chars: usize,
    pub consensus_jaccard: f64,
    pub contra_lo: f64,
    pub contra_hi: f64,
    pub max_follow_ups: usize,
    pub risk_tier: RiskTier,
    /// 并行执行 Reasoning 子任务（默认 true）。
    pub parallel: bool,
    /// 并行子任务最大并发数（0=不限，由 CPU/模型配额决定）。
    pub max_concurrent: usize,
    /// 重叠检测阈值：Jaccard ≥ 此值视为冗余可跳过（0.0=禁用）。
    pub overlap_threshold: f64,
    /// 星图指引：true 时 `suggest()` 在经验/理论/情境之后、兜底切分之前
    /// 插入星辰候选（provenance `Star:<id>`，证据双锚随附）。
    /// 默认 false（行为零变更）；`ntcode` bin 生产接线置 true。
    pub star_guidance: bool,
    /// 晶核先试阈值：Reasoning 子任务若 `local_confidence >=` 本值，
    /// 直接用晶核草案，不再调用第三方 LLM（0.0=全部本地优先，1.0=全部调 LLM）。
    /// 默认 0.6，与 NoulAnswer 可信阈值同量级。
    pub local_draft_threshold: f64,
    /// Reasoning 调用预算：单轮内最多发起几次 LLM 问答（`None`=不限）。
    /// 熔炼自 Loop Engineering 的预算纪律（turns/tokens/cost 必有上限）：
    /// Deterministic 直给零开销不受影响；超限者记 `failed`（`budget-deferred`），
    /// 不掀翻整轮（与单条 LLM 失败同语义）。默认 `None`，行为零变更。
    pub max_reasoning_calls: Option<usize>,
}

impl Default for NtTaskLoopConfig {
    fn default() -> Self {
        Self {
            max_subtasks: 5,
            min_answer_chars: 8,
            consensus_jaccard: 0.5,
            contra_lo: 0.25,
            contra_hi: 0.5,
            max_follow_ups: 6,
            risk_tier: RiskTier::Recoverable,
            parallel: true,
            max_concurrent: 0,
            overlap_threshold: 0.6,
            star_guidance: false,
            local_draft_threshold: 0.6,
            max_reasoning_calls: None,
        }
    }
}

// ============================================================================
// 引擎
// ============================================================================

/// 晶体任务闭环引擎。
pub struct NtCrystalTaskLoop {
    config: NtTaskLoopConfig,
    verifier: Option<std::sync::Arc<dyn NtCodeVerify>>,
    /// 内置推理内核（2026-10-25 缺陷补齐）：Reasoning 分支在出网前的二级本地兜底。
    /// `None` = 未接线，行为与从前逐字一致（零变更默认）。
    reasoning_kernel: Option<NtCrystalReasoningKernel>,
}

/// 拆解候选（内部）。
struct Candidate {
    title: String,
    question: String,
    score: f64,
    provenance: String,
    deterministic: bool,
    local_answer: Option<String>,
    /// 晶核基于本地记忆为本候选生成的草案（"晶核先试"）。
    local_draft: Option<String>,
    /// 草案置信度 0.0..=1.0。
    draft_confidence: f64,
    /// 领域标签（来源解的所属域）。
    domain: String,
}

impl NtCrystalTaskLoop {
    pub fn new(config: NtTaskLoopConfig) -> Self {
        Self {
            config,
            verifier: None,
            reasoning_kernel: None,
        }
    }

    /// 注入代码校验器（P1 接线入口）。默认 `None` 时行为零变更。
    pub fn with_verifier(mut self, verifier: Option<std::sync::Arc<dyn NtCodeVerify>>) -> Self {
        self.verifier = verifier;
        self
    }

    /// 注入内置推理内核（P0 缺陷补齐接线入口，2026-10-25）。
    ///
    /// 接线后 Reasoning 分支的优先级变为：
    /// ① `local_draft`（记忆原文草案）→ ② **内置推理内核**（前向/反向链 +
    /// 模板合成）→ ③ 外部 LLM。①② 都不达标才出网。
    /// 默认 `None` 时行为零变更（不接线 = 与从前逐字一致）。
    pub fn with_reasoning_kernel(mut self, kernel: Option<NtCrystalReasoningKernel>) -> Self {
        self.reasoning_kernel = kernel;
        self
    }

    /// 一轮闭环：拆解 → 分发问答 → 融合 → 后续任务汇总。
    pub fn run(
        &self,
        goal: &str,
        core: &CrystalCore,
        llm: &dyn NtLlmAsk,
    ) -> NtTaskLoopReport {
        self.run_with_sink(goal, core, llm, None)
    }

    /// 带进度接收器的闭环（TUI 工作相实时渲染 + Esc 取消走这里）。
    ///
    /// `config.parallel = true` 时自动走并行路径。
    pub fn run_with_sink(
        &self,
        goal: &str,
        core: &CrystalCore,
        llm: &dyn NtLlmAsk,
        sink: Option<&dyn NtProgressSink>,
    ) -> NtTaskLoopReport {
        if self.config.parallel {
            self.run_with_sink_parallel(goal, core, llm, sink)
        } else {
            self.run_with_sink_sequential(goal, core, llm, sink)
        }
    }

    // ── 1. 晶体记忆感知拆解 ──

    fn suggest(&self, goal: &str, core: &CrystalCore) -> Vec<NtCrystalSubtask> {
        let goal_kws = keywords(goal);
        let mut cands: Vec<Candidate> = Vec::new();

        // L3 成功经验：可复用 Solution 命中 → Deterministic 直给候选
        for sol in &core.experience.successes {
            let text = format!("{} {}", sol.problem, sol.approach);
            let mem_kws = keywords(&text);
            if mem_kws.is_disjoint(&goal_kws) {
                continue;
            }
            let j = jaccard(&goal_kws, &mem_kws);
            if j > 0.0 {
                let score = j * 0.7 + if sol.reusable { 0.3 } else { 0.0 };
                let det = sol.reusable && score >= 0.3;
                cands.push(Candidate {
                    title: truncate_chars(&sol.problem, 24),
                    question: format!("基于晶体经验解决：{}", sol.problem),
                    score,
                    provenance: format!("Solution:{}", sol.id),
                    deterministic: det,
                    local_answer: Some(sol.approach.clone()),
                    local_draft: Some(sol.approach.clone()),
                    draft_confidence: score.clamp(0.0, 1.0),
                    domain: sol.domain.clone(),
                });
            }
        }

        // L2 理论：core_claim 命中 → Reasoning 候选
        for theory in core.knowledge.theories.values() {
            let text = format!("{} {}", theory.name, theory.core_claim);
            let mem_kws = keywords(&text);
            if mem_kws.is_disjoint(&goal_kws) {
                continue;
            }
            let j = jaccard(&goal_kws, &mem_kws);
            if j > 0.0 {
                cands.push(Candidate {
                    title: truncate_chars(&theory.name, 24),
                    question: format!("用「{}」分析：{}（{}）", theory.name, goal, theory.core_claim),
                    score: j * theory.confidence.clamp(0.0, 1.0),
                    provenance: format!("Theory:{}", theory.id),
                    deterministic: false,
                    local_answer: None,
                    local_draft: Some(theory.core_claim.clone()),
                    draft_confidence: (j * theory.confidence.clamp(0.0, 1.0)).clamp(0.0, 1.0),
                    domain: String::new(),
                });
            }
        }

        // L3 情境：高质量 Episode 命中 → Reasoning 候选
        for ep in &core.experience.episodes {
            if ep.quality < 0.6 {
                continue;
            }
            let text = format!("{} {}", ep.context, ep.reflection);
            let mem_kws = keywords(&text);
            if mem_kws.is_disjoint(&goal_kws) {
                continue;
            }
            let j = jaccard(&goal_kws, &mem_kws);
            if j > 0.0 {
                cands.push(Candidate {
                    title: truncate_chars(&ep.context, 24),
                    question: format!("参考历史情境推理：{}（行动：{}）", ep.context, ep.action),
                    score: j * ep.quality.clamp(0.0, 1.0),
                    provenance: format!("Episode:{}", ep.id),
                    deterministic: false,
                    local_answer: None,
                    local_draft: Some(format!("{} → {}", ep.action, ep.result)),
                    draft_confidence: ep.quality.clamp(0.0, 1.0),
                    domain: ep.domain.clone(),
                });
            }
        }

        // 星图指引：有据星辰命中 → 候选（provenance `Star:<id>`）。
        // 位置在兜底之前：星辰命中即 grounded 步骤，压住盲切；
        // 无命中时直落兜底，行为与从前一致。分数带 0.15 + 0.45·归一命中：
        // 低于可复用经验（0.3 起），高于盲切兜底（0.1）。
        if self.config.star_guidance {
            let atlas = NtStarAtlas::seed();
            for hit in atlas.guide(goal, self.config.max_subtasks.max(1)) {
                let route_hint = if hit.path.is_empty() {
                    String::new()
                } else {
                    format!("；路径：{}", hit.path.join("｜"))
                };
                cands.push(Candidate {
                    title: truncate_chars(&hit.label, 24),
                    question: format!(
                        "按星图指引执行：{}（工具：{}，落点：{}{}）",
                        hit.label, hit.tool, hit.file, route_hint
                    ),
                    score: 0.15 + 0.45 * hit.norm.clamp(0.0, 1.0),
                    provenance: format!("Star:{}", hit.id),
                    deterministic: false,
                    local_answer: None,
                    local_draft: Some(format!("{} {}", hit.tool, hit.file)),
                    draft_confidence: (0.15 + 0.45 * hit.norm.clamp(0.0, 1.0)).clamp(0.0, 1.0),
                    domain: String::new(),
                });
            }
        }

        // 兜底：晶体无命中 → 按连词切分（中英），切不出则整题单问
        if cands.is_empty() {
            let parts = split_goal(goal);
            if parts.len() > 1 {
                for (i, p) in parts.iter().enumerate() {
                    cands.push(Candidate {
                        title: truncate_chars(p, 24),
                        question: format!("步骤{}：{}", i + 1, p),
                        score: 0.1,
                        provenance: "fallback:split".to_string(),
                        deterministic: false,
                        local_answer: None,
                        local_draft: None,
                        draft_confidence: 0.0,
                        domain: String::new(),
                    });
                }
            } else {
                cands.push(Candidate {
                    title: truncate_chars(goal, 24),
                    question: goal.to_string(),
                    score: 0.1,
                    provenance: "fallback:single".to_string(),
                    deterministic: false,
                    local_answer: None,
                    local_draft: None,
                    draft_confidence: 0.0,
                    domain: String::new(),
                });
            }
        }

        // 分数降序、provenance 升序（确定性），截断到上限
        cands.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.provenance.cmp(&b.provenance))
        });
        cands.truncate(self.config.max_subtasks.max(1));

        cands
            .into_iter()
            .enumerate()
            .map(|(i, c)| {
                let (route, decision) = route_choice(&c, self.config.local_draft_threshold);
                NtCrystalSubtask {
                    id: format!("st-{}", i + 1),
                    title: c.title,
                    question: c.question,
                    route,
                    confidence: decision.confidence(),
                    route_decision: decision,
                    provenance: c.provenance,
                    local_answer: c.local_answer,
                    local_draft: c.local_draft,
                    local_confidence: c.draft_confidence,
                    domain: c.domain.clone(),
                }
            })
            .collect()
    }

    // ── 2. 分发：Reasoning 问 LLM，Deterministic 晶体直给 ──

    fn dispatch(
        &self,
        subtasks: &[NtCrystalSubtask],
        core: &CrystalCore,
        llm: &dyn NtLlmAsk,
        sink: Option<&dyn NtProgressSink>,
    ) -> (Vec<NtScoredAnswer>, Vec<(String, String)>) {
        let mut answers = Vec::new();
        let mut failed = Vec::new();
        let mut reasoning_used = 0usize;

        for st in subtasks {
            match st.route {
                NtSubtaskRoute::Skip => continue,
                NtSubtaskRoute::Deterministic => match &st.local_answer {
                    Some(text) if !text.trim().is_empty() => {
                        let conf = st.confidence.clamp(0.0, 1.0).max(0.5);
                        if let Some(s) = sink {
                            s.on_subtask_start(&st.id, &st.title);
                        }
                        answers.push(NtScoredAnswer {
                            subtask_id: st.id.clone(),
                            text: text.clone(),
                            confidence: conf,
                            verdict: NoulAnswer::new(conf),
                            model: "crystal-memory".to_string(),
                        });
                        if let Some(s) = sink {
                            s.on_subtask_done(&st.id, true);
                        }
                    }
                    _ => {
                        failed.push((st.id.clone(), "no local answer".to_string()));
                        if let Some(s) = sink {
                            s.on_subtask_done(&st.id, false);
                        }
                    }
                },
                NtSubtaskRoute::Reasoning => {
                    // 晶核先试：本地草案置信达标则直给，不调第三方 LLM
                    if let Some(draft) = &st.local_draft {
                        if st.local_confidence >= self.config.local_draft_threshold {
                            if let Some(s) = sink {
                                s.on_subtask_start(&st.id, &st.title);
                            }
                            let conf = st.local_confidence.clamp(0.0, 1.0);
                            answers.push(NtScoredAnswer {
                                subtask_id: st.id.clone(),
                                text: draft.clone(),
                                confidence: conf,
                                verdict: NoulAnswer::new(conf),
                                model: "crystal-memory".to_string(),
                            });
                            if let Some(s) = sink {
                                s.on_subtask_done(&st.id, true);
                            }
                            continue;
                        }
                    }
                    // 二级本地兜底（2026-10-25 缺陷补齐）：内置推理内核
                    // （前向/反向链 + 模板合成）先试，达标即免出网。
                    // 未接线内核 = 本块整体跳过，行为与从前逐字一致。
                    if let Some(kernel) = &self.reasoning_kernel {
                        if let Some((text, conf)) =
                            kernel.try_local(&st.question, core, self.config.local_draft_threshold)
                        {
                            if let Some(s) = sink {
                                s.on_subtask_start(&st.id, &st.title);
                            }
                            let conf = conf.clamp(0.0, 1.0);
                            answers.push(NtScoredAnswer {
                                subtask_id: st.id.clone(),
                                text,
                                confidence: conf,
                                verdict: NoulAnswer::new(conf),
                                model: "crystal-reasoning".to_string(),
                            });
                            if let Some(s) = sink {
                                s.on_subtask_done(&st.id, true);
                            }
                            continue;
                        }
                    }
                    if self
                        .config
                        .max_reasoning_calls
                        .is_some_and(|m| reasoning_used >= m)
                    {
                        failed.push((st.id.clone(), "budget-deferred".to_string()));
                        if let Some(s) = sink {
                            s.on_subtask_start(&st.id, &st.title);
                            s.on_subtask_done(&st.id, false);
                        }
                        continue;
                    }
                    reasoning_used += 1;
                    if let Some(s) = sink {
                        s.on_subtask_start(&st.id, &st.title);
                    }
                    let stream_result =
                        llm.ask_stream_with_domain(&st.question, &st.domain, &|chunk| {
                        if let Some(s) = sink {
                            s.on_answer_chunk(&st.id, chunk);
                            !s.cancelled()
                        } else {
                            true
                        }
                    });
                    match stream_result {
                        Ok(reply) => {
                            if let Some(v) = &self.verifier {
                                if let Err(e) = verify_code_answer(v.as_ref(), &reply.text) {
                                    failed.push((st.id.clone(), e));
                                    if let Some(s) = sink {
                                        s.on_subtask_done(&st.id, false);
                                    }
                                    continue;
                                }
                            }
                            let conf = reply.confidence.clamp(0.0, 1.0);
                            answers.push(NtScoredAnswer {
                                subtask_id: st.id.clone(),
                                text: reply.text,
                                confidence: conf,
                                verdict: NoulAnswer::new(conf),
                                model: reply.model,
                            });
                            if let Some(s) = sink {
                                s.on_subtask_done(&st.id, true);
                            }
                        }
                        Err(e) => {
                            failed.push((st.id.clone(), e.to_string()));
                            if let Some(s) = sink {
                                s.on_subtask_done(&st.id, false);
                            }
                        }
                    }
                }
            }
        }
        (answers, failed)
    }

    // ── 2b. 并行分发：多 Reasoning 子任务同时执行，共享 SharedMind ──

    /// 串行闭环（向后兼容，config.parallel = false 时走这里）。
    fn run_with_sink_sequential(
        &self,
        goal: &str,
        core: &CrystalCore,
        llm: &dyn NtLlmAsk,
        sink: Option<&dyn NtProgressSink>,
    ) -> NtTaskLoopReport {
        let subtasks = self.suggest(goal, core);
        let (answers, failed) = self.dispatch(&subtasks, core, llm, sink);
        let fused = self.fuse(&answers);
        let calibration = self.calibrate(&fused);
        let follow_ups = self.follow_ups(goal, &subtasks, &fused, &failed);

        let mut decisions: JevResultSet = HashMap::new();
        for st in &subtasks {
            decisions.insert(st.id.clone(), st.route_decision.clone());
        }
        decisions.insert(
            "fused".to_string(),
            JevDecision::Noul(fused.verdict.clone()),
        );

        NtTaskLoopReport {
            goal: goal.to_string(),
            subtasks,
            answers,
            failed,
            fused,
            follow_ups,
            decisions,
            calibration,
        }
    }

    /// 带进度接收器的闭环（并行版本）。
    ///
    /// 与 `run_with_sink` 相同语义，但 Reasoning 子任务通过 `thread::scope` 并行执行，
    /// 共享 `SharedMind` 实时交换发现、检测重叠、避免冗余 LLM 调用。
    pub fn run_with_sink_parallel(
        &self,
        goal: &str,
        core: &CrystalCore,
        llm: &dyn NtLlmAsk,
        sink: Option<&dyn NtProgressSink>,
    ) -> NtTaskLoopReport {
        let subtasks = self.suggest(goal, core);
        let shared = super::SharedMind::new();
        let (answers, failed) = self.dispatch_parallel(&subtasks, core, llm, sink, &shared);
        let fused = self.fuse(&answers);
        let calibration = self.calibrate(&fused);
        let follow_ups = self.follow_ups(goal, &subtasks, &fused, &failed);

        let mut decisions: JevResultSet = HashMap::new();
        for st in &subtasks {
            decisions.insert(st.id.clone(), st.route_decision.clone());
        }
        decisions.insert(
            "fused".to_string(),
            JevDecision::Noul(fused.verdict.clone()),
        );

        NtTaskLoopReport {
            goal: goal.to_string(),
            subtasks,
            answers,
            failed,
            fused,
            follow_ups,
            decisions,
            calibration,
        }
    }

    /// 并行分发：Deterministic 顺序处理，Reasoning 通过 `thread::scope` 并行。
    ///
    /// - 每个 Reasoning 线程先查 `SharedMind` 重叠：高覆盖则跳过（省 LLM 调用）。
    /// - 每个 Reasoning 线程完成后 `post` 发现到 `SharedMind`。
    /// - `config.overlap_threshold`：Jaccard ≥ 此值视为重叠（0.0=禁用, 0.6=默认）。
    /// - `config.max_concurrent`：> 0 时限制并行线程数（超出部分排队）。
    fn dispatch_parallel(
        &self,
        subtasks: &[NtCrystalSubtask],
        core: &CrystalCore,
        llm: &dyn NtLlmAsk,
        sink: Option<&dyn NtProgressSink>,
        shared: &super::SharedMind,
    ) -> (Vec<NtScoredAnswer>, Vec<(String, String)>) {
        use std::sync::mpsc;

        let overlap_threshold = self.config.overlap_threshold;
        let max_concurrent = self.config.max_concurrent;

        // 1) Deterministic 子任务：顺序处理（零 LLM 开销）
        let mut answers = Vec::new();
        let mut failed = Vec::new();
        for st in subtasks {
            if st.route != NtSubtaskRoute::Deterministic {
                continue;
            }
            match &st.local_answer {
                Some(text) if !text.trim().is_empty() => {
                    let conf = st.confidence.clamp(0.0, 1.0).max(0.5);
                    if let Some(s) = sink {
                        s.on_subtask_start(&st.id, &st.title);
                    }
                    answers.push(NtScoredAnswer {
                        subtask_id: st.id.clone(),
                        text: text.clone(),
                        confidence: conf,
                        verdict: NoulAnswer::new(conf),
                        model: "crystal-memory".to_string(),
                    });
                    if let Some(s) = sink {
                        s.on_subtask_done(&st.id, true);
                    }
                    // 确定性答案也写入共享心智（供后续并行子任务参考）
                    shared.post(super::Discovery {
                        text: text.clone(),
                        source_id: st.id.clone(),
                        confidence: conf,
                    });
                }
                _ => {
                    failed.push((st.id.clone(), "no local answer".to_string()));
                    if let Some(s) = sink {
                        s.on_subtask_done(&st.id, false);
                    }
                }
            }
        }

        // 2) Reasoning 子任务：先过滤重叠，再并行
        let reasoning: Vec<&NtCrystalSubtask> = subtasks
            .iter()
            .filter(|st| st.route == NtSubtaskRoute::Reasoning)
            .collect();

        if reasoning.is_empty() {
            return (answers, failed);
        }

        // 2a) 顺序预过滤：重叠检测（廉价关键词匹配）+ 发布确定性发现
        //     双向检测：(1) 问题 vs 已发布发现 (2) 问题 vs 已排队子任务
        //     确保后续并行线程能看到已有发现，避免竞态。
        let mut to_run: Vec<(usize, &NtCrystalSubtask)> = Vec::new();
        let mut queued_kws: Vec<HashSet<String>> = Vec::new(); // 已排队子任务的关键词
        for (i, st) in reasoning.iter().enumerate() {
            // 晶核先试：本地草案置信达标则直给，不调第三方 LLM
            if let Some(draft) = &st.local_draft {
                if st.local_confidence >= self.config.local_draft_threshold {
                    if let Some(s) = sink {
                        s.on_subtask_start(&st.id, &st.title);
                    }
                    let conf = st.local_confidence.clamp(0.0, 1.0);
                    answers.push(NtScoredAnswer {
                        subtask_id: st.id.clone(),
                        text: draft.clone(),
                        confidence: conf,
                        verdict: NoulAnswer::new(conf),
                        model: "crystal-memory".to_string(),
                    });
                    if let Some(s) = sink {
                        s.on_subtask_done(&st.id, true);
                    }
                    shared.post(super::Discovery {
                        text: draft.clone(),
                        source_id: st.id.clone(),
                        confidence: conf,
                    });
                    continue;
                }
            }
            // 二级本地兜底（2026-10-25 缺陷补齐）：与串行路径同语义。
            if let Some(kernel) = &self.reasoning_kernel {
                if let Some((text, conf)) =
                    kernel.try_local(&st.question, core, self.config.local_draft_threshold)
                {
                    if let Some(s) = sink {
                        s.on_subtask_start(&st.id, &st.title);
                    }
                    let conf = conf.clamp(0.0, 1.0);
                    answers.push(NtScoredAnswer {
                        subtask_id: st.id.clone(),
                        text: text.clone(),
                        confidence: conf,
                        verdict: NoulAnswer::new(conf),
                        model: "crystal-reasoning".to_string(),
                    });
                    if let Some(s) = sink {
                        s.on_subtask_done(&st.id, true);
                    }
                    shared.post(super::Discovery {
                        text,
                        source_id: st.id.clone(),
                        confidence: conf,
                    });
                    continue;
                }
            }
            let q_kws = super::SharedMind::keywords_of(&st.question);
            // 双向重叠检测
            let overlaps = if overlap_threshold > 0.0 {
                shared.has_overlap(&st.question, overlap_threshold)
                    || queued_kws.iter().any(|kws| {
                        let inter = q_kws.intersection(kws).count() as f64;
                        let union = (q_kws.len() + kws.len()) as f64 - inter;
                        union > 0.0 && (inter / union) >= overlap_threshold
                    })
            } else {
                false
            };
            if overlaps {
                if let Some(s) = sink {
                    s.on_subtask_start(&st.id, &st.title);
                    s.on_subtask_done(&st.id, true);
                }
                continue;
            }
            queued_kws.push(q_kws);
            to_run.push((i, st));
        }

        if to_run.is_empty() {
            return (answers, failed);
        }

        // 预算：Reasoning 调用上限（与串行路径同语义，确定性排序保证可复现）。
        // 超限者在线程派生前记 `failed`（`budget-deferred`），不进线程池。
        if let Some(max) = self.config.max_reasoning_calls {
            if to_run.len() > max {
                for (_, st) in to_run.drain(max..) {
                    failed.push((st.id.clone(), "budget-deferred".to_string()));
                    if let Some(s) = sink {
                        s.on_subtask_start(&st.id, &st.title);
                        s.on_subtask_done(&st.id, false);
                    }
                }
            }
        }

        // 2b) 并行执行：线程间共享已过滤的子任务列表
        let (tx, rx) = mpsc::channel::<(
            usize,
            Result<NtScoredAnswer, (String, String)>,
        )>();

        std::thread::scope(|scope| {
            // max_concurrent 限流：AtomicUsize 计数 + yield 自旋等待
            let active = Arc::new(std::sync::atomic::AtomicUsize::new(0));
            for (i, st) in to_run.iter() {
                let i = *i;

                // 限流：等待活跃线程数 < max_concurrent
                if max_concurrent > 0 {
                    while active.load(std::sync::atomic::Ordering::SeqCst) >= max_concurrent {
                        std::thread::yield_now();
                    }
                }

                if let Some(s) = sink {
                    s.on_subtask_start(&st.id, &st.title);
                }

                shared.register_active(&st.id);
                let tx = tx.clone();
                let shared = shared.clone();
                let st = (*st).clone();
                let sink_ref: Option<&(dyn NtProgressSink + '_)> = sink;
                let active = active.clone();
                let verifier = self.verifier.clone();

                active.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                scope.spawn(move || {
                    // RAII guard: 线程结束时自动 decrement active count
                    struct ActiveGuard(Arc<std::sync::atomic::AtomicUsize>);
                    impl Drop for ActiveGuard {
                        fn drop(&mut self) {
                            self.0.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
                        }
                    }
                    let _guard = ActiveGuard(active);
                    // panic 安全：单线程 panic 不炸整轮
                    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                        // 注入已有发现作为上下文（避免重复回答）
                        let context = shared.relevant_context(&st.question, 3);
                        let enhanced_question = if context.is_empty() {
                            st.question.clone()
                        } else {
                            format!(
                                "{}\n\n[已有发现供参考，避免重复]\n{}",
                                st.question,
                                context.join("\n")
                            )
                        };

                        llm.ask_stream_with_domain(&enhanced_question, &st.domain, &|chunk| {
                            if let Some(s) = sink_ref {
                                s.on_answer_chunk(&st.id, chunk);
                                !s.cancelled()
                            } else {
                                true
                            }
                        })
                    }));

                    match result {
                        Ok(Ok(reply)) => {
                            let code_error = verifier.as_ref().and_then(|v| {
                                verify_code_answer(v.as_ref(), &reply.text).err()
                            });
                            if let Some(err) = code_error {
                                shared.unregister_active(&st.id);
                                let _ = tx.send((i, Err((st.id.clone(), err))));
                            } else {
                                let conf = reply.confidence.clamp(0.0, 1.0);
                                let answer = NtScoredAnswer {
                                    subtask_id: st.id.clone(),
                                    text: reply.text.clone(),
                                    confidence: conf,
                                    verdict: NoulAnswer::new(conf),
                                    model: reply.model,
                                };
                                shared.post(super::Discovery {
                                    text: reply.text,
                                    source_id: st.id.clone(),
                                    confidence: conf,
                                });
                                shared.unregister_active(&st.id);
                                let _ = tx.send((i, Ok(answer)));
                            }
                        }
                        Ok(Err(e)) => {
                            shared.unregister_active(&st.id);
                            let _ = tx.send((i, Err((st.id.clone(), e.to_string()))));
                        }
                        Err(panic) => {
                            shared.unregister_active(&st.id);
                            let msg = if let Some(s) = panic.downcast_ref::<&str>() {
                                s.to_string()
                            } else if let Some(s) = panic.downcast_ref::<String>() {
                                s.clone()
                            } else {
                                "子任务线程 panic".to_string()
                            };
                            let _ = tx.send((i, Err((st.id.clone(), msg))));
                        }
                    }
                });
            }

            drop(tx);

            for (i, result) in rx.into_iter() {
                match result {
                    Ok(answer) => {
                        if let Some(s) = sink {
                            s.on_subtask_done(&reasoning[i].id, true);
                        }
                        answers.push(answer);
                    }
                    Err((id, err)) => {
                        if let Some(s) = sink {
                            s.on_subtask_done(&id, false);
                        }
                        failed.push((id, err));
                    }
                }
            }
        });

        (answers, failed)
    }

    // ── 3. 融合：置信度加权共识聚类 ──

    pub(crate) fn fuse(&self, answers: &[NtScoredAnswer]) -> NtFusedAnswer {
        let mut clusters: Vec<NtAnswerCluster> = Vec::new();

        for a in answers {
            if a.text.chars().count() < self.config.min_answer_chars {
                continue;
            }
            let kws = keywords(&a.text);
            let mut best: Option<usize> = None;
            let mut best_j = 0.0;
            for (i, c) in clusters.iter().enumerate() {
                let j = jaccard(&kws, &keywords(&c.representative));
                if j >= self.config.consensus_jaccard && j > best_j {
                    best = Some(i);
                    best_j = j;
                }
            }
            match best {
                Some(i) => {
                    let c = &mut clusters[i];
                    if a.confidence > c.avg_confidence {
                        c.representative = a.text.clone();
                    }
                    c.member_ids.push(a.subtask_id.clone());
                    c.weight += a.confidence;
                    let n = c.member_ids.len() as f64;
                    c.avg_confidence = if n > 0.0 { c.weight / n } else { 0.0 };
                }
                None => clusters.push(NtAnswerCluster {
                    representative: a.text.clone(),
                    member_ids: vec![a.subtask_id.clone()],
                    weight: a.confidence,
                    avg_confidence: a.confidence,
                }),
            }
        }

        clusters.sort_by(|a, b| {
            b.weight
                .partial_cmp(&a.weight)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.representative.cmp(&b.representative))
        });

        let total: f64 = clusters.iter().map(|c| c.weight).sum();
        let share = clusters
            .first()
            .map(|c| {
                if total > 0.0 {
                    (c.weight / total).clamp(0.0, 1.0)
                } else {
                    0.0
                }
            })
            .unwrap_or(0.0);

        let text = clusters
            .first()
            .map(|c| c.representative.clone())
            .unwrap_or_default();
        let used_ids = clusters
            .first()
            .map(|c| c.member_ids.clone())
            .unwrap_or_default();

        // 少数派：未形成共识的孤簇
        let minority: Vec<String> = clusters
            .iter()
            .skip(1)
            .filter(|c| c.member_ids.len() == 1)
            .take(3)
            .map(|c| truncate_chars(&c.representative, 120))
            .collect();

        // 矛盾：部分重叠但未达共识的簇对
        let mut contradictions = Vec::new();
        for (i, a) in clusters.iter().enumerate() {
            for b in clusters.iter().skip(i + 1) {
                let j = jaccard(&keywords(&a.representative), &keywords(&b.representative));
                if j >= self.config.contra_lo && j < self.config.contra_hi {
                    contradictions.push(format!(
                        "{} ↔ {}",
                        truncate_chars(&a.representative, 60),
                        truncate_chars(&b.representative, 60)
                    ));
                    if contradictions.len() >= 3 {
                        break;
                    }
                }
            }
            if contradictions.len() >= 3 {
                break;
            }
        }

        let verdict = NoulAnswer::new(share);
        let risk = self.config.risk_tier.decide(share, verdict.needs_review);

        NtFusedAnswer {
            text,
            confidence: share,
            verdict,
            risk,
            clusters,
            minority,
            contradictions,
            used_ids,
        }
    }

    // ── J4：校准分 ──

    pub(crate) fn calibrate(&self, fused: &NtFusedAnswer) -> f64 {
        let total: f64 = fused.clusters.iter().map(|c| c.weight).sum();
        if total <= 0.0 || fused.clusters.is_empty() {
            return 0.0;
        }
        let items: Vec<(f64, bool)> = fused
            .clusters
            .iter()
            .map(|c| ((c.weight / total).clamp(0.0, 1.0), c.member_ids.len() >= 2))
            .collect();
        (1.0 - brier_score(&items)).clamp(0.0, 1.0)
    }

    // ── 4. 后续任务汇总 ──

    pub(crate) fn follow_ups(
        &self,
        goal: &str,
        subtasks: &[NtCrystalSubtask],
        fused: &NtFusedAnswer,
        failed: &[(String, String)],
    ) -> Vec<String> {
        let mut ups = Vec::new();

        // 人工复核优先（J3 RiskTier 裁决）
        if fused.risk == RiskDecision::HumanReview {
            ups.push(format!("人工复核融合结论后推进：{}", truncate_chars(goal, 60)));
        }
        // 失败重试
        for (id, err) in failed {
            ups.push(format!("重试子任务 {}（上次失败：{}）", id, truncate_chars(err, 80)));
        }
        // 弃权确认（J1 abstain）
        for st in subtasks {
            if st.route == NtSubtaskRoute::Skip && is_abstained(&st.route_decision) {
                ups.push(format!("人工确认子任务「{}」是否执行", st.title));
            }
        }
        // 矛盾裁决
        for c in &fused.contradictions {
            ups.push(format!("裁决矛盾：{}", c));
        }
        // 少数派核查
        for m in fused.minority.iter().take(2) {
            ups.push(format!("核查少数派观点：{}", m));
        }
        // 低置信复核
        if fused.confidence < 0.5 && !fused.text.is_empty() {
            ups.push(format!("复核低置信结论：{}", truncate_chars(goal, 60)));
        }

        ups.truncate(self.config.max_follow_ups);
        ups
    }
}

// ============================================================================
// J1：路由 Choice（模块级函数，单独可测）
// ============================================================================

/// 候选 → JEV Choice 路由：概率由晶体命中强度推导，胶着自动弃权。
/// 晶核先试：若本地草案置信 >= threshold，直接 Deterministic，不再将子任务
/// 抽签送给第三方 LLM —— 这是减少非必要模型调用的核心闸门。
fn route_choice(c: &Candidate, local_draft_threshold: f64) -> (NtSubtaskRoute, JevDecision) {
    // 晶核先试：本地草案置信达标，直接 Deterministic，probability 接近 1。
    if let Some(draft) = &c.local_draft {
        if !draft.trim().is_empty() && c.draft_confidence >= local_draft_threshold {
            let mut probs = HashMap::new();
            probs.insert("reasoning".to_string(), 0.05);
            probs.insert("deterministic".to_string(), 0.90);
            probs.insert("skip".to_string(), 0.05);
            let decision = abstain_if_contested(JevDecision::Choice(ChoiceAnswer::new(
                "deterministic".to_string(),
                probs,
            )));
            let route = if is_abstained(&decision) {
                NtSubtaskRoute::Skip
            } else {
                NtSubtaskRoute::Deterministic
            };
            return (route, decision);
        }
    }

    let (pr, pd, ps) = if c.deterministic {
        (0.25, 0.70, 0.05)
    } else if c.score >= 0.5 {
        (0.70, 0.20, 0.10)
    } else {
        (0.55, 0.15, 0.30)
    };
    let sum = pr + pd + ps;
    let mut probs = HashMap::new();
    probs.insert("reasoning".to_string(), pr / sum);
    probs.insert("deterministic".to_string(), pd / sum);
    probs.insert("skip".to_string(), ps / sum);
    let top = if pr >= pd && pr >= ps {
        "reasoning"
    } else if pd >= ps {
        "deterministic"
    } else {
        "skip"
    };
    let decision = abstain_if_contested(JevDecision::Choice(ChoiceAnswer::new(
        top.to_string(),
        probs,
    )));
    let route = if is_abstained(&decision) {
        NtSubtaskRoute::Skip
    } else {
        match &decision {
            JevDecision::Choice(c) if c.choice == "reasoning" => NtSubtaskRoute::Reasoning,
            JevDecision::Choice(c) if c.choice == "deterministic" => {
                NtSubtaskRoute::Deterministic
            }
            _ => NtSubtaskRoute::Skip,
        }
    };
    (route, decision)
}

/// 兜底切分：中英连词。
fn split_goal(goal: &str) -> Vec<String> {
    let delims = [
        "然后", "接着", "和", "与", "并", "、", "；", ";", " and ", " then ", " & ",
    ];
    let mut parts = vec![goal.to_string()];
    for d in delims {
        let mut next = Vec::new();
        for p in parts {
            for s in p.split(d) {
                let t = s.trim();
                if !t.is_empty() {
                    next.push(t.to_string());
                }
            }
        }
        parts = next;
    }
    parts
        .into_iter()
        .filter(|p| p.chars().count() >= 4)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    use super::super::knowledge::CausalPattern;

    struct StubAsk {
        replies: HashMap<String, NtLlmReply>,
        fail_on: Vec<String>,
        calls: Mutex<Vec<String>>,
    }

    impl StubAsk {
        fn new() -> Self {
            Self {
                replies: HashMap::new(),
                fail_on: Vec::new(),
                calls: Mutex::new(Vec::new()),
            }
        }

        /// 逐 prompt 指定回复（代码校验测试用：需要答案含围栏代码）。
        fn with_reply(mut self, prompt: &str, text: &str) -> Self {
            self.replies.insert(
                prompt.to_string(),
                NtLlmReply {
                    text: text.to_string(),
                    confidence: 0.8,
                    model: "stub".to_string(),
                },
            );
            self
        }
    }

    impl NtLlmAsk for StubAsk {
        fn ask(&self, prompt: &str) -> Result<NtLlmReply, NtTaskFusionError> {
            self.calls.lock().unwrap().push(prompt.to_string());
            if self.fail_on.iter().any(|f| prompt.contains(f)) {
                return Err(NtTaskFusionError::Llm("boom".to_string()));
            }
            Ok(self
                .replies
                .get(prompt)
                .cloned()
                .unwrap_or(NtLlmReply {
                    text: "stub 默认回答内容足够长可以过长度门槛".to_string(),
                    confidence: 0.6,
                    model: "stub".to_string(),
                }))
        }
    }

    fn seeded_core() -> CrystalCore {
        let mut core = CrystalCore::new("test");
        core.experience.record_success(
            "支付功能接入",
            "调用支付网关SDK并做幂等下单",
            "接入成功",
            true,
            "网关幂等模式",
            "pay",
        );
        core.experience.record_episode(
            "数据库慢查询",
            "加索引",
            "恢复正常",
            "先看执行计划再加索引",
            "db",
            0.9,
        );
        core
    }

    fn engine() -> NtCrystalTaskLoop {
        NtCrystalTaskLoop::new(NtTaskLoopConfig::default())
    }

    /// 测试用空晶核（`dispatch` 自 2026-10-25 起签名带 `core`：
    /// Reasoning 二级本地兜底要读晶体记忆）。
    fn core() -> CrystalCore {
        CrystalCore::new("test")
    }

    fn engine_with_stars() -> NtCrystalTaskLoop {
        NtCrystalTaskLoop::new(NtTaskLoopConfig {
            star_guidance: true,
            ..NtTaskLoopConfig::default()
        })
    }

    #[test]
    fn test_star_guidance_defaults_off() {
        assert!(!NtTaskLoopConfig::default().star_guidance);
    }

    #[test]
    fn test_star_guidance_off_yields_no_star_provenance() {
        let core = seeded_core();
        let subs = engine().suggest("扫描孤儿目录并治理", &core);
        assert!(!subs.is_empty());
        assert!(subs.iter().all(|s| !s.provenance.starts_with("Star:")));
    }

    #[test]
    fn test_star_guidance_on_yields_grounded_star_candidate() {
        let core = seeded_core();
        let subs = engine_with_stars().suggest("扫描孤儿目录并治理", &core);
        let hit = subs
            .iter()
            .find(|s| s.provenance == "Star:star-orphan")
            .expect("star-orphan 候选缺失");
        assert!(hit.question.contains("check-orphan-dirs.sh"));
        assert!(hit.question.contains("路径："));
    }

    fn reasoning_pair() -> Vec<NtCrystalSubtask> {
        // 两个确定 Reasoning 路由候选（经真实 route_choice，非手写 route）。
        // 候选结构贴近 test_dispatch_parallel_basic 的写法。
        ["什么是幂等性", "分布式系统如何做一致性"]
            .iter()
            .enumerate()
            .map(|(i, q)| {
                let c = Candidate {
                    title: (*q).to_string(),
                    question: (*q).to_string(),
                    score: 0.9,
                    provenance: "test".to_string(),
                    deterministic: false,
                    local_answer: None,
                    local_draft: None,
                    draft_confidence: 0.0,
                    domain: String::new(),
                };
                let (route, decision) = route_choice(&c, 0.6);
                assert_eq!(route, NtSubtaskRoute::Reasoning);
                NtCrystalSubtask {
                    id: format!("st-{}", i + 1),
                    title: c.title,
                    question: c.question,
                    route,
                    confidence: decision.confidence(),
                    route_decision: decision,
                    provenance: c.provenance,
                    local_answer: c.local_answer,
                    local_draft: c.local_draft,
                    local_confidence: c.draft_confidence,
                    domain: c.domain.clone(),
                }
            })
            .collect()
    }

    #[test]
    fn test_reasoning_budget_none_is_unlimited_by_default() {
        let eng = engine();
        assert!(eng.config.max_reasoning_calls.is_none());
        let subs = reasoning_pair();
        let (answers, failed) = eng.dispatch(&subs, &core(), &StubAsk::new(), None);
        assert_eq!(answers.len(), 2);
        assert!(failed.is_empty());
    }

    #[test]
    fn test_reasoning_budget_defers_overflow_sequential() {
        let eng = NtCrystalTaskLoop::new(NtTaskLoopConfig {
            max_reasoning_calls: Some(1),
            ..NtTaskLoopConfig::default()
        });
        let subs = reasoning_pair();
        let (answers, failed) = eng.dispatch(&subs, &core(), &StubAsk::new(), None);
        assert_eq!(answers.len(), 1);
        assert_eq!(
            failed,
            vec![("st-2".to_string(), "budget-deferred".to_string())]
        );
    }

    #[test]
    fn test_reasoning_budget_defers_overflow_parallel() {
        use crate::l5_cognition::nt_crystal_core::SharedMind;
        let eng = NtCrystalTaskLoop::new(NtTaskLoopConfig {
            parallel: true,
            overlap_threshold: 0.0,
            max_reasoning_calls: Some(1),
            ..NtTaskLoopConfig::default()
        });
        let subs = reasoning_pair();
        let shared = SharedMind::new();
        let (answers, failed) = eng.dispatch_parallel(&subs, &core(), &StubAsk::new(), None, &shared);
        assert_eq!(answers.len(), 1);
        assert_eq!(answers[0].subtask_id, "st-1");
        assert_eq!(
            failed,
            vec![("st-2".to_string(), "budget-deferred".to_string())]
        );
    }

    #[test]
    fn test_estimate_run_tokens_counts_prompt_side() {
        // 口径：CJK 1 字 1 token，ASCII 4 字符 1 token，每项至少 1。
        assert_eq!(estimate_run_tokens("hi", &[]), 1);
        let subs = reasoning_pair();
        // "hi"→1 ＋ "什么是幂等性"(6 CJK→6) ＋ "分布式系统如何做一致性"(11 CJK→11) ＝ 18。
        assert_eq!(estimate_run_tokens("hi", &subs), 18);
        // 确定性：同输入同输出。
        assert_eq!(
            estimate_run_tokens("hi", &subs),
            estimate_run_tokens("hi", &subs)
        );
    }

    #[test]
    fn test_suggest_hits_reusable_solution_as_deterministic() {
        let core = seeded_core();
        let subs = engine().suggest("如何接入支付功能", &core);
        assert!(!subs.is_empty());
        let hit = subs
            .iter()
            .find(|s| s.provenance.starts_with("Solution:"))
            .unwrap();
        assert_eq!(hit.route, NtSubtaskRoute::Deterministic);
        assert!(hit.local_answer.is_some());
    }

    #[test]
    fn test_suggest_fallback_splits_goal() {
        let core = CrystalCore::new("empty");
        let subs = engine().suggest("先设计数据库然后接入支付功能", &core);
        assert!(subs.len() >= 2);
        assert!(subs.iter().all(|s| s.provenance == "fallback:split"));
    }

    #[test]
    fn test_route_choice_contested_abstains_to_skip() {
        // 0.34/0.33/0.33：margin < 0.05 → 弃权 → Skip
        let mut probs = HashMap::new();
        probs.insert("reasoning".to_string(), 0.34);
        probs.insert("deterministic".to_string(), 0.33);
        probs.insert("skip".to_string(), 0.33);
        let d = abstain_if_contested(JevDecision::Choice(ChoiceAnswer::new(
            "reasoning".to_string(),
            probs,
        )));
        assert!(is_abstained(&d));
        assert!(d.needs_review());
    }

    #[test]
    fn test_dispatch_routes_reasoning_to_llm_and_skips_llm_for_memory() {
        let core = seeded_core();
        let eng = engine();
        let subs = eng.suggest("如何接入支付功能", &core);
        assert!(subs.iter().any(|s| s.route == NtSubtaskRoute::Deterministic));
        let llm = StubAsk::new();
        let (answers, failed) = eng.dispatch(&subs, &core, &llm, None);
        assert!(failed.is_empty());
        // Deterministic 不耗 LLM：calls 只来自 Reasoning 子任务
        let reasoning_count = subs
            .iter()
            .filter(|s| s.route == NtSubtaskRoute::Reasoning)
            .count();
        assert_eq!(llm.calls.lock().unwrap().len(), reasoning_count);
        assert!(answers.iter().any(|a| a.model == "crystal-memory"));
    }

    /// "晶核先试"：Reasoning 子任务若本地草案置信达标（≥阈值），
    /// dispatch 直接直给，不调第三方 LLM。
    #[test]
    fn test_local_draft_prevents_llm_call_when_confident() {
        let subs = vec![NtCrystalSubtask {
            id: "st-1".to_string(),
            title: "支付接入".to_string(),
            question: "如何接入支付功能".to_string(),
            route: NtSubtaskRoute::Reasoning,
            route_decision: JevDecision::Noul(NoulAnswer::new(0.6)),
            confidence: 0.6,
            provenance: "Solution:pay".to_string(),
            local_answer: None,
            local_draft: Some("调用支付网关SDK并做幂等下单".to_string()),
            local_confidence: 0.8,
            domain: String::new(),
        }];
        let eng = engine(); // 阈值默认 0.6，0.8 >= 0.6 → 直给
        let llm = StubAsk::new();
        let (answers, failed) = eng.dispatch(&subs, &core(), &llm, None);
        assert!(failed.is_empty());
        assert_eq!(llm.calls.lock().unwrap().len(), 0, "置信达标时不应调第三方 LLM");
        assert!(
            answers.iter().any(|a| a.text.contains("调用支付网关SDK")),
            "应使用本地草案，实际：{:?}",
            answers.iter().map(|a| a.text.as_str()).collect::<Vec<_>>()
        );
        assert!(answers.iter().any(|a| a.model == "crystal-memory"));
    }

    /// 阈值可配：设置为 1.0 时即使有草案（置信 0.8）也应调 LLM。
    #[test]
    fn test_local_draft_threshold_configurable() {
        let subs = vec![NtCrystalSubtask {
            id: "st-1".to_string(),
            title: "支付接入".to_string(),
            question: "如何接入支付功能".to_string(),
            route: NtSubtaskRoute::Reasoning,
            route_decision: JevDecision::Noul(NoulAnswer::new(0.6)),
            confidence: 0.6,
            provenance: "Solution:pay".to_string(),
            local_answer: None,
            local_draft: Some("调用支付网关SDK并做幂等下单".to_string()),
            local_confidence: 0.8,
            domain: String::new(),
        }];
        let eng = NtCrystalTaskLoop::new(NtTaskLoopConfig {
            local_draft_threshold: 1.0,
            ..NtTaskLoopConfig::default()
        }); // 0.8 < 1.0 → 不直给，走 LLM
        let llm = StubAsk::new();
        let (_answers, failed) = eng.dispatch(&subs, &core(), &llm, None);
        assert!(failed.is_empty());
        assert_ne!(
            llm.calls.lock().unwrap().len(),
            0,
            "阈值 1.0 时应仍调用 LLM"
        );
    }

    /// 兜底盲切草案为 None、置信 0，低于任何正阈值 → 仍调 LLM。
    #[test]
    fn test_local_draft_none_still_calls_llm() {
        let core = CrystalCore::new("empty");
        let eng = engine();
        let subs = eng.suggest("先设计数据库然后接入支付功能", &core);
        assert!(!subs.is_empty());
        assert!(subs.iter().all(|s| s.local_draft.is_none() && s.local_confidence == 0.0));
        let llm = StubAsk::new();
        let (_answers, failed) = eng.dispatch(&subs, &core, &llm, None);
        assert!(failed.is_empty());
        let reasoning_count = subs
            .iter()
            .filter(|s| s.route == NtSubtaskRoute::Reasoning)
            .count();
        assert_eq!(llm.calls.lock().unwrap().len(), reasoning_count, "无草案应仍调 LLM");
    }

    #[test]
    fn test_dispatch_failure_recorded_not_fatal() {
        let subs = vec![NtCrystalSubtask {
            id: "st-1".to_string(),
            title: "t".to_string(),
            question: "一定会炸的问题".to_string(),
            route: NtSubtaskRoute::Reasoning,
            route_decision: JevDecision::Noul(NoulAnswer::new(0.9)),
            confidence: 0.9,
            provenance: "test".to_string(),
            local_answer: None,
            local_draft: None,
            local_confidence: 0.0,
            domain: String::new(),
        }];
        let mut llm = StubAsk::new();
        llm.fail_on.push("会炸".to_string());
        let (answers, failed) = engine().dispatch(&subs, &core(), &llm, None);
        assert!(answers.is_empty());
        assert_eq!(failed.len(), 1);
        assert!(failed[0].1.contains("boom"));
    }

    #[test]
    fn test_fuse_weights_by_confidence() {
        let eng = engine();
        let mk = |id: &str, text: &str, conf: f64| NtScoredAnswer {
            subtask_id: id.to_string(),
            text: text.to_string(),
            confidence: conf,
            verdict: NoulAnswer::new(conf),
            model: "m".to_string(),
        };
        let answers = vec![
            mk("a", "结论是采用方案甲进行系统重构工作", 0.9),
            mk("b", "结论是采用方案甲进行系统重构任务", 0.8),
            mk("c", "结论是全部推倒重写毫无保留余地", 0.3),
        ];
        let fused = eng.fuse(&answers);
        assert!(fused.text.contains("方案甲"));
        assert!(fused.confidence > 0.5);
        assert!(!fused.verdict.needs_review);
        assert_eq!(fused.risk, RiskDecision::Automate);
    }

    #[test]
    fn test_fuse_low_share_flags_review_and_followup() {
        let eng = engine();
        let mk = |id: &str, text: &str| NtScoredAnswer {
            subtask_id: id.to_string(),
            text: text.to_string(),
            confidence: 0.4,
            verdict: NoulAnswer::new(0.4),
            model: "m".to_string(),
        };
        let answers = vec![
            mk("a", "苹果是水果中维生素含量最高的一种"),
            mk("b", "汽车发动机需要定期更换机油保养"),
            mk("c", "数据库索引可以显著提升查询速度"),
        ];
        let fused = eng.fuse(&answers);
        assert!(fused.verdict.needs_review);
        assert_eq!(fused.risk, RiskDecision::HumanReview);
        // 后续任务汇总直接消费该 fused（而非 run 的单答案闭环）
        let ups = eng.follow_ups("互不相关的三件事", &[], &fused, &[]);
        assert!(ups.iter().any(|u| u.contains("人工复核")));
    }

    #[test]
    fn test_run_end_to_end_with_memory_and_llm() {
        let core = seeded_core();
        let llm = StubAsk::new();
        let report = engine().run("如何接入支付功能", &core, &llm);
        assert!(!report.answers.is_empty());
        assert!(!report.fused.text.is_empty());
        assert!(report.decisions.contains_key("fused"));
        assert!((0.0..=1.0).contains(&report.calibration));
        // 后续任务可闭环：follow_ups 能再跑
        for up in &report.follow_ups {
            assert!(!up.is_empty());
        }
    }

    // ── 代码校验（P1）测试 ──

    struct StubCodeVerify {
        checks: std::sync::Arc<std::sync::atomic::AtomicUsize>,
        fail_on: Vec<String>,
    }

    impl StubCodeVerify {
        fn new(fail_on: Vec<String>) -> std::sync::Arc<Self> {
            std::sync::Arc::new(Self {
                checks: std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0)),
                fail_on,
            })
        }
    }

    impl NtCodeVerify for StubCodeVerify {
        fn check(&self, _lang: &str, code: &str) -> Result<(), String> {
            self.checks.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if self.fail_on.iter().any(|m| code.contains(m)) {
                return Err("boom".to_string());
            }
            Ok(())
        }
    }

    #[test]
    fn test_extract_code_block_rust_unknown_multiple_and_none() {
        assert!(extract_code_block("无围栏文本").is_none());
        let (lang, code) = extract_code_block("```rust\nfn main(){}\n```").unwrap();
        assert_eq!(lang, "rust");
        assert_eq!(code, "fn main(){}");
        let (lang, code) = extract_code_block("```\nfn main(){}\n```").unwrap();
        assert_eq!(lang, "");
        assert_eq!(code, "fn main(){}");
        let (lang, _) = extract_code_block("前\n```python\nx=1\n```\n```rust\ny=2\n```").unwrap();
        assert_eq!(lang, "python");
    }

    #[test]
    fn test_dispatch_default_verifier_is_zero_behavior() {
        let subs = vec![mk_reasoning("st-1", "写代码")];
        let llm = StubAsk::new();
        let (answers, failed) = engine().dispatch(&subs, &core(), &llm, None);
        assert_eq!(answers.len(), 1);
        assert!(failed.is_empty());
    }

    #[test]
    fn test_dispatch_verifier_fail_records_retry() {
        let verify = StubCodeVerify::new(vec!["boom".to_string()]);
        let eng = engine().with_verifier(Some(verify));
        let subs = vec![mk_reasoning("st-1", "一定会炸的问题")];
        // 答案必须真的含 rust 围栏且含被拦标记，否则不触发校验（默认跳过）。
        let llm = StubAsk::new().with_reply("一定会炸的问题", "```rust\nboom\n```");
        let (answers, failed) = eng.dispatch(&subs, &core(), &llm, None);
        assert!(answers.is_empty());
        assert_eq!(failed.len(), 1);
        assert!(failed[0].1.contains("rust 校验失败"));
    }

    #[test]
    fn test_dispatch_verifier_unknown_language_skipped() {
        let verify = StubCodeVerify::new(vec!["boom".to_string()]);
        let checks = verify.clone();
        let eng = engine().with_verifier(Some(verify));
        let subs = vec![mk_reasoning("st-1", "写代码")];
        // 无语言标记的围栏：跳过校验（不证伪），答案照常入池。
        let llm = StubAsk::new().with_reply("写代码", "```\nboom\n```");
        let (answers, _) = eng.dispatch(&subs, &core(), &llm, None);
        assert_eq!(answers.len(), 1);
        assert_eq!(checks.checks.load(std::sync::atomic::Ordering::SeqCst), 0);
    }

    #[test]
    fn test_dispatch_verifier_pass_keeps_answer() {
        let verify = StubCodeVerify::new(vec!["never-appears".to_string()]);
        let checks = verify.clone();
        let eng = engine().with_verifier(Some(verify));
        let subs = vec![mk_reasoning("st-1", "写代码")];
        let llm = StubAsk::new().with_reply("写代码", "```rust\nfn main(){}\n```");
        let (answers, failed) = eng.dispatch(&subs, &core(), &llm, None);
        assert_eq!(answers.len(), 1);
        assert!(failed.is_empty());
        assert_eq!(checks.checks.load(std::sync::atomic::Ordering::SeqCst), 1);
    }

    #[test]
    fn test_dispatch_parallel_verifier_fail_records_retry() {
        use crate::l5_cognition::nt_crystal_core::SharedMind;
        let verify = StubCodeVerify::new(vec!["boom".to_string()]);
        let eng = engine().with_verifier(Some(verify));
        let subtasks = vec![mk_reasoning("st-1", "一定会炸"), mk_reasoning("st-2", "无代码")];
        let llm = ScriptParallelAsk::new(vec![
            "```rust\nboom\n```".to_string(),
            "纯文字答案".to_string(),
        ]);
        let shared = SharedMind::new();
        let (answers, failed) = eng.dispatch_parallel(&subtasks, &core(), &llm, None, &shared);
        assert_eq!(answers.len(), 1);
        assert_eq!(failed.len(), 1);
        assert!(failed[0].1.contains("rust 校验失败"));
    }

    // ── 并行分发测试 ──

    /// 脚本 LLM：按顺序返回预设答案，带延迟模拟真实并行。
    struct ScriptParallelAsk {
        answers: std::sync::Mutex<Vec<String>>,
    }

    impl ScriptParallelAsk {
        fn new(answers: Vec<String>) -> Self {
            Self {
                answers: std::sync::Mutex::new(answers),
            }
        }
    }

    impl NtLlmAsk for ScriptParallelAsk {
        fn ask(
            &self,
            _prompt: &str,
        ) -> Result<NtLlmReply, NtTaskFusionError> {
            let mut pool = self.answers.lock().unwrap();
            let text = pool.remove(0);
            Ok(NtLlmReply {
                text,
                confidence: 0.8,
                model: "parallel-test".to_string(),
            })
        }
    }

    /// 带并发度追踪的脚本 LLM（max_concurrent 测试用）。
    struct ScriptParallelAskWithConcurrency {
        answers: std::sync::Mutex<Vec<String>>,
        current: Arc<std::sync::atomic::AtomicUsize>,
        peak: Arc<std::sync::atomic::AtomicUsize>,
    }

    impl NtLlmAsk for ScriptParallelAskWithConcurrency {
        fn ask(
            &self,
            _prompt: &str,
        ) -> Result<NtLlmReply, NtTaskFusionError> {
            let prev = self.current.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
            // 更新峰值
            self.peak.fetch_max(prev, std::sync::atomic::Ordering::SeqCst);
            // 模拟工作
            std::thread::sleep(std::time::Duration::from_millis(10));
            let mut pool = self.answers.lock().unwrap();
            let text = if pool.is_empty() {
                "默认答案".to_string()
            } else {
                pool.remove(0)
            };
            self.current.fetch_sub(1, std::sync::atomic::Ordering::SeqCst);
            Ok(NtLlmReply {
                text,
                confidence: 0.8,
                model: "concurrency-test".to_string(),
            })
        }
    }

    /// 构造 Reasoning 子任务（测试辅助）。
    fn mk_reasoning(id: &str, question: &str) -> NtCrystalSubtask {
        NtCrystalSubtask {
            id: id.to_string(),
            title: format!("title-{id}"),
            question: question.to_string(),
            route: NtSubtaskRoute::Reasoning,
            route_decision: JevDecision::Noul(NoulAnswer::new(0.8)),
            confidence: 0.8,
            provenance: "test".into(),
            local_answer: None,
            local_draft: None,
            local_confidence: 0.0,
            domain: String::new(),
        }
    }

    /// 并行分发 + SharedMind 基础功能验证。
    #[test]
    fn test_dispatch_parallel_basic() {
        use crate::l5_cognition::nt_crystal_core::SharedMind;
        let eng = engine();
        let subtasks = vec![
            NtCrystalSubtask {
                id: "st-1".into(),
                title: "子任务一".into(),
                question: "什么是幂等性".into(),
                route: NtSubtaskRoute::Reasoning,
                route_decision: JevDecision::Noul(NoulAnswer::new(0.8)),
                confidence: 0.8,
                provenance: "test".into(),
                local_answer: None,
                local_draft: None,
                local_confidence: 0.0,
                domain: String::new(),
            },
            NtCrystalSubtask {
                id: "st-2".into(),
                title: "子任务二".into(),
                question: "分布式系统一致性".into(),
                route: NtSubtaskRoute::Reasoning,
                route_decision: JevDecision::Noul(NoulAnswer::new(0.7)),
                confidence: 0.7,
                provenance: "test".into(),
                local_answer: None,
                local_draft: None,
                local_confidence: 0.0,
                domain: String::new(),
            },
        ];
        let llm = ScriptParallelAsk::new(vec![
            "幂等性是多次调用结果相同".into(),
            "分布式一致性保证数据同步".into(),
        ]);
        let shared = SharedMind::new();
        let (answers, failed) = eng.dispatch_parallel(&subtasks, &core(), &llm, None, &shared);
        assert_eq!(answers.len(), 2);
        assert!(failed.is_empty());
        // SharedMind 应有 2 条发现
        assert_eq!(shared.snapshot().len(), 2);
    }

    /// 跳过与重叠：子任务二的问题被子任务一的答案覆盖 → 跳过。
    #[test]
    fn test_dispatch_parallel_overlap_skips() {
        use crate::l5_cognition::nt_crystal_core::SharedMind;
        // 阈值 0.05：中文 Jaccard 天然低，0.05 即可检测同领域重叠
        let eng = NtCrystalTaskLoop::new(NtTaskLoopConfig {
            parallel: true,
            overlap_threshold: 0.05,
            ..Default::default()
        });
        let subtasks = vec![
            NtCrystalSubtask {
                id: "st-1".into(),
                title: "幂等性定义".into(),
                question: "什么是幂等性".into(),
                route: NtSubtaskRoute::Reasoning,
                route_decision: JevDecision::Noul(NoulAnswer::new(0.9)),
                confidence: 0.9,
                provenance: "test".into(),
                local_answer: None,
                local_draft: None,
                local_confidence: 0.0,
                domain: String::new(),
            },
            NtCrystalSubtask {
                id: "st-2".into(),
                title: "幂等性应用".into(),
                question: "幂等性在 HTTP 中的应用".into(),
                route: NtSubtaskRoute::Reasoning,
                route_decision: JevDecision::Noul(NoulAnswer::new(0.8)),
                confidence: 0.8,
                provenance: "test".into(),
                local_answer: None,
                local_draft: None,
                local_confidence: 0.0,
                domain: String::new(),
            },
        ];
        let llm = ScriptParallelAsk::new(vec![
            // 只需要 st-1 的答案，st-2 应被跳过
            "幂等性是指操作可重复执行".into(),
        ]);
        let shared = SharedMind::new();
        // 阈值 0.05：中文 Jaccard 天然低，0.05 即可检测同领域重叠
        let (answers, failed) = eng.dispatch_parallel(&subtasks, &core(), &llm, None, &shared);
        // 只有 st-1 被执行
        assert_eq!(answers.len(), 1);
        assert_eq!(answers[0].subtask_id, "st-1");
        assert!(failed.is_empty());
    }

    /// Deterministic + Reasoning 混合并行。
    #[test]
    fn test_dispatch_parallel_mixed() {
        use crate::l5_cognition::nt_crystal_core::SharedMind;
        let eng = engine();
        let subtasks = vec![
            NtCrystalSubtask {
                id: "det-1".into(),
                title: "晶体经验".into(),
                question: "基于经验".into(),
                route: NtSubtaskRoute::Deterministic,
                route_decision: JevDecision::Noul(NoulAnswer::new(0.9)),
                confidence: 0.9,
                provenance: "Solution:1".into(),
                local_answer: Some("经验方案：按步骤执行".into()),
                local_draft: Some("经验方案：按步骤执行".into()),
                local_confidence: 0.9,
                domain: String::new(),
            },
            NtCrystalSubtask {
                id: "reason-1".into(),
                title: "推理分析".into(),
                question: "分析最佳方案".into(),
                route: NtSubtaskRoute::Reasoning,
                route_decision: JevDecision::Noul(NoulAnswer::new(0.8)),
                confidence: 0.8,
                provenance: "Theory:1".into(),
                local_answer: None,
                local_draft: None,
                local_confidence: 0.0,
                domain: String::new(),
            },
        ];
        let llm = ScriptParallelAsk::new(vec!["最佳方案是方案甲".into()]);
        let shared = SharedMind::new();
        let (answers, failed) = eng.dispatch_parallel(&subtasks, &core(), &llm, None, &shared);
        assert_eq!(answers.len(), 2);
        assert!(failed.is_empty());
        // 确定性答案应来自 crystal-memory
        let det = answers.iter().find(|a| a.model == "crystal-memory");
        assert!(det.is_some());
        // 推理答案应来自 parallel-test
        let reason = answers.iter().find(|a| a.model == "parallel-test");
        assert!(reason.is_some());
        // SharedMind 应有 2 条发现
        assert_eq!(shared.snapshot().len(), 2);
    }

    /// 并行闭环：run_with_sink_parallel 端到端。
    #[test]
    fn test_run_with_sink_parallel_end_to_end() {
        let core = seeded_core();
        let llm = ScriptParallelAsk::new(vec![
            "接入支付需要 API 网关".into(),
            "支付安全需要加密认证".into(),
        ]);
        let report = engine().run_with_sink_parallel(
            "如何安全接入支付功能",
            &core,
            &llm,
            None,
        );
        assert!(!report.answers.is_empty());
        assert!(!report.fused.text.is_empty());
        assert!(report.decisions.contains_key("fused"));
    }

    /// panic 安全：LLM 线程 panic 不炸整轮，转为 failed 记录。
    #[test]
    fn test_dispatch_parallel_panic_safety() {
        use crate::l5_cognition::nt_crystal_core::SharedMind;
        struct PanicAsk;
        impl NtLlmAsk for PanicAsk {
            fn ask(&self, _: &str) -> Result<NtLlmReply, NtTaskFusionError> {
                panic!("boom")
            }
        }
        let eng = NtCrystalTaskLoop::new(NtTaskLoopConfig {
            parallel: true,
            overlap_threshold: 0.0, // 禁用重叠检测
            ..Default::default()
        });
        let subtasks = vec![
            NtCrystalSubtask {
                id: "st-1".into(),
                title: "会炸的任务".into(),
                question: "必炸问题".into(),
                route: NtSubtaskRoute::Reasoning,
                route_decision: JevDecision::Noul(NoulAnswer::new(0.8)),
                confidence: 0.8,
                provenance: "test".into(),
                local_answer: None,
                local_draft: None,
                local_confidence: 0.0,
                domain: String::new(),
            },
            NtCrystalSubtask {
                id: "st-2".into(),
                title: "正常任务".into(),
                question: "正常问题".into(),
                route: NtSubtaskRoute::Reasoning,
                route_decision: JevDecision::Noul(NoulAnswer::new(0.7)),
                confidence: 0.7,
                provenance: "test".into(),
                local_answer: None,
                local_draft: None,
                local_confidence: 0.0,
                domain: String::new(),
            },
        ];
        let shared = SharedMind::new();
        let (_answers, failed) = eng.dispatch_parallel(&subtasks, &core(), &PanicAsk, None, &shared);
        // panic 的子任务进 failed，另一个也被 panic 炸了（scope 传播）
        // 但不会导致进程 abort
        assert!(failed.len() >= 1);
        assert!(failed.iter().any(|(_, e)| e.contains("panic") || e.contains("boom")));
    }

    /// parallel=false 走串行路径。
    #[test]
    fn test_run_sequential_path() {
        let core = seeded_core();
        let llm = StubAsk::new();
        let eng = NtCrystalTaskLoop::new(NtTaskLoopConfig {
            parallel: false,
            ..Default::default()
        });
        let report = eng.run("如何接入支付功能", &core, &llm);
        assert!(!report.answers.is_empty());
        assert!(!report.fused.text.is_empty());
    }

    /// max_concurrent=1 串行执行（并行但实际单线程）。
    #[test]
    fn test_dispatch_parallel_max_concurrent_1() {
        use crate::l5_cognition::nt_crystal_core::SharedMind;
        use std::sync::atomic::{AtomicUsize, Ordering};
        let eng = NtCrystalTaskLoop::new(NtTaskLoopConfig {
            parallel: true,
            max_concurrent: 1,
            overlap_threshold: 0.0,
            ..Default::default()
        });
        let peak = Arc::new(AtomicUsize::new(0));
        let current = Arc::new(AtomicUsize::new(0));
        let peak_clone = peak.clone();
        let current_clone = current.clone();
        let llm = ScriptParallelAskWithConcurrency {
            answers: std::sync::Mutex::new(vec![
                "答案甲".into(),
                "答案乙".into(),
                "答案丙".into(),
            ]),
            current: current_clone,
            peak: peak_clone,
        };
        let subtasks = vec![
            mk_reasoning("s1", "问题一"),
            mk_reasoning("s2", "问题二"),
            mk_reasoning("s3", "问题三"),
        ];
        let shared = SharedMind::new();
        let (answers, failed) = eng.dispatch_parallel(&subtasks, &core(), &llm, None, &shared);
        assert_eq!(answers.len(), 3);
        assert!(failed.is_empty());
        // max_concurrent=1 → 峰值并行度 ≤ 1
        assert!(peak.load(Ordering::SeqCst) <= 1);
    }
    // ── 内置推理内核接线（2026-10-25 缺陷补齐）──

    /// 计数型 LLM：记录被问次数（用于断言「内核命中 ⇒ 不出网」）。
    struct CountingAsk {
        calls: Mutex<usize>,
    }

    impl CountingAsk {
        fn new() -> Self {
            Self {
                calls: Mutex::new(0),
            }
        }
        fn count(&self) -> usize {
            self.calls.lock().map(|c| *c).unwrap_or(0)
        }
    }

    impl NtLlmAsk for CountingAsk {
        fn ask(&self, _prompt: &str) -> Result<NtLlmReply, NtTaskFusionError> {
            if let Ok(mut c) = self.calls.lock() {
                *c += 1;
            }
            Ok(NtLlmReply {
                text: "外部 LLM 的回答内容足够长可以过长度门槛".to_string(),
                confidence: 0.9,
                model: "external".to_string(),
            })
        }
    }

    /// 装了内置推理内核的引擎（阈值压低以便内核容易命中）。
    fn engine_with_kernel() -> NtCrystalTaskLoop {
        NtCrystalTaskLoop::new(NtTaskLoopConfig {
            local_draft_threshold: 0.3,
            ..NtTaskLoopConfig::default()
        })
        .with_reasoning_kernel(Some(NtCrystalReasoningKernel::new()))
    }

    #[test]
    fn reasoning_kernel_not_wired_by_default() {
        // 零变更默认：未接线时 reasoning_kernel 必须是 None。
        let eng = NtCrystalTaskLoop::new(NtTaskLoopConfig::default());
        assert!(eng.reasoning_kernel.is_none());
    }

    #[test]
    fn kernel_hit_suppresses_external_llm_call() {
        // 内核能本地答（前向链 concluded + 置信达标）⇒ 外部 LLM 零调用。
        let mut core = CrystalCore::new("test");
        core.knowledge.patterns.push(CausalPattern {
            id: "kp1".into(),
            if_conditions: vec!["磁盘写满".into()],
            then_consequences: vec!["清理旧日志".into()],
            so_implications: vec!["磁盘写满问题解决".into()],
            theory_origin: "kt".into(),
            confidence: 0.9,
        });
        let llm = CountingAsk::new();
        let report = engine_with_kernel().run("磁盘写满问题解决", &core, &llm);
        assert_eq!(
            llm.count(),
            0,
            "内核命中后不应再调外部 LLM（R-P79 接线生效）"
        );
        assert!(
            report.answers.iter().any(|a| a.model == "crystal-reasoning"),
            "答案必须带 crystal-reasoning 模型标记（证明走了内核路径）"
        );
    }

    #[test]
    fn kernel_miss_falls_through_to_external_llm() {
        // 内核答不了（无任何记忆）⇒ 必须回落外部 LLM，不能假装完成。
        let core = CrystalCore::new("empty");
        let llm = CountingAsk::new();
        let report = engine_with_kernel().run("完全无关的陌生查询zzz", &core, &llm);
        assert!(
            llm.count() >= 1,
            "内核未命中必须出网调 LLM（fail-closed，不许静默降级）"
        );
        assert!(!report.answers.is_empty());
    }

    #[test]
    fn kernel_parallel_path_also_wired() {
        // 并行路径同样接线（config.parallel 默认 true）。
        let mut core = CrystalCore::new("test");
        core.knowledge.patterns.push(CausalPattern {
            id: "kp2".into(),
            if_conditions: vec!["内存泄漏".into()],
            then_consequences: vec!["定位泄漏点".into()],
            so_implications: vec!["内存泄漏问题解决".into()],
            theory_origin: "kt".into(),
            confidence: 0.85,
        });
        let llm = CountingAsk::new();
        let report = engine_with_kernel().run("内存泄漏问题解决", &core, &llm);
        assert_eq!(llm.count(), 0, "并行路径内核命中同样不应出网");
        assert!(report
            .answers
            .iter()
            .any(|a| a.model == "crystal-reasoning"));
    }

    #[test]
    fn no_kernel_behaviour_unchanged_when_absent() {
        // 未接线内核时，同一输入必须照旧走 LLM（证明零变更默认成立）。
        let mut core = CrystalCore::new("test");
        core.knowledge.patterns.push(CausalPattern {
            id: "kp3".into(),
            if_conditions: vec!["磁盘写满".into()],
            then_consequences: vec!["清理旧日志".into()],
            so_implications: vec!["磁盘写满问题解决".into()],
            theory_origin: "kt".into(),
            confidence: 0.9,
        });
        let llm = CountingAsk::new();
        let _ = NtCrystalTaskLoop::new(NtTaskLoopConfig {
            local_draft_threshold: 0.3,
            ..NtTaskLoopConfig::default()
        })
        .run("磁盘写满问题解决", &core, &llm);
        assert!(
            llm.count() >= 1,
            "未接线内核 ⇒ 必须仍走 LLM（否则说明默认行为被改）"
        );
    }
}

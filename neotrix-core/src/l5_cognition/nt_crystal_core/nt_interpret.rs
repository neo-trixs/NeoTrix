//! # P4 解释层 —— 晶体决策的「为什么」
//!
//! ## 定位
//!
//! 创作者的成长链七段是「经历 → 解释 → 情绪 → 记忆 → 信念 → 行为 → 人格」，
//! 其中「解释」这一段问的是「**这对我意味着什么**」。
//!
//! 讲义明说解释层属于**上层模型**：本仓不发明语义，
//! 只提供**可审计的落点** ——
//! 输入「动作 + 可用证据集合」，输出**带证据锚的**解释文本与**可计算的**可信度。
//! 解释层不执行任何动作、不改任何状态，只**解释**。
//!
//! ## 两条硬判据（都能被单测钉住）
//!
//! 1. **无输入就无解释** —— 没有可指认的证据（记忆 / 目标 / 身份 / 关系）时
//!    返回 `None`，**不产出任何解释文本**。
//!    「为了更好地发展」这类无锚空话在本模块里**无法被构造出来**：
//!    每条断言都必须挂一个**调用方给的**证据 id，否则整条断言被丢弃，
//!    全部丢弃 ⇒ 整个解释返回 `None`。
//! 2. **推断成分越高，可信度越低** —— 解释里每条断言都标注它是
//!    `Evidence`（有证据锚直接支撑）还是 `Inference`（推断），
//!    推断占比 `inference_ratio` 是**可计算的量**，
//!    可信度由它**推导**出来，不是拍脑袋给的常数。
//!
//! ## 可信度推导式
//!
//! 设：
//!
//! - `base` = 动作自身的置信度（`NtInterpretAction::confidence`，夹到 `0..=1`）；
//! - `w_i` = 第 `i` 条断言的权重（缺省 1.0；非正数或非有限数按 1.0 算）；
//! - `W` = 全部断言权重之和；
//! - `W_inf` = 其中 `Inference` 断言的权重之和；
//!
//! 则
//!
//! ```text
//! inference_ratio = W_inf / W
//! confidence      = base * (1 - inference_ratio)
//! ```
//!
//! **单调性**（硬判据 2 的形式化）：
//! `base` 固定时，`inference_ratio` 严格增 ⇒ `(1 - inference_ratio)` 严格减
//! ⇒ `confidence` 严格减（`base > 0` 时）；`base = 0` 时恒为 0
//! —— 动作本身就没把握，解释**不该**比动作更自信。
//! ⇒ 「推断成分越高，可信度越低」是**公式的直接推论**，不是额外约定，
//! 也无法被某条调用路径偷偷绕过（唯一的入口都走这个式子）。
//!
//! ## 证据锚不许编造
//!
//! 证据 id 一律由**调用方**给（记忆 id / 目标 id / 公理 id / 关系 key）。
//! 本模块**只搬运不生成**：
//!
//! - id 为空（去掉空白后）⇒ 丢弃；
//! - 摘要为空（去掉空白后）⇒ 丢弃；
//! - 同名 id 重复出现 ⇒ 只保留**第一条**（顺序确定，不做「取强」这类隐式改写）。
//!
//! ⇒ 解释文本里出现的每一个 id，都能在**输入证据集合**里指认出来。
//!
//! ## 依赖
//!
//! **零第三方依赖**：只用 `std` + `serde`（+ 测试里的 `serde_json`）。
//! 纯逻辑、零 I/O、零网络、零 `unwrap` / `expect` / `panic!`（生产码）。
//!
//! ## 与成长链缺口的关系
//!
//! `nt_activation::NtGrowthStage::Interpretation` 目前是**显式缺口**
//! （`crystal_node()` 返回 `None`，讲义：解释层留给上层模型）。
//! 本模块是那个缺口的**候选实现**，但**接线未做** ——
//! 「有文件」不等于「已接线」（R-P79）：接线由上层调用点完成，
//! 缺口标记的改动应与接线**同一批次**发生。

use serde::{Deserialize, Serialize};
use std::fmt;

// ═══════════════════════════════════════════════════════════════
// 常量
// ═══════════════════════════════════════════════════════════════

/// 低可信度门槛 —— 解释可信度低于它时，自报「证据不足，仅供参考」。
///
/// 这是**工程口径**，不是讲义给的数：讲义只说「脑补越多越该怀疑自己」。
pub const NT_INTERPRET_LOW_CONFIDENCE: f64 = 0.35;

/// 断言缺省权重（没给权重就按等权算）。
pub const NT_INTERPRET_DEFAULT_WEIGHT: f64 = 1.0;

/// 夹紧到 `0..=1`；`NaN` 归零（`f64::clamp` 遇 `NaN` 会原样返回 `NaN`，故要显式挡）。
fn clamp01(v: f64) -> f64 {
    if v.is_nan() {
        0.0
    } else {
        v.clamp(0.0, 1.0)
    }
}

/// 权重清洗：非有限数或非正数 ⇒ 回到缺省权重。
///
/// 之所以不把 0 当合法权重：权重和为 0 会让 `inference_ratio` 无定义，
/// 而「没给权重」与「权重为 0」在解释语义上没有区别。
fn sanitize_weight(w: f64) -> f64 {
    if !w.is_finite() || w <= 0.0 {
        NT_INTERPRET_DEFAULT_WEIGHT
    } else {
        w
    }
}

// ═══════════════════════════════════════════════════════════════
// 证据（输入侧）
// ═══════════════════════════════════════════════════════════════

/// 证据种类 —— 讲义里「这对我意味着什么」的立足点只有四类。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum NtEvidenceKind {
    /// 记忆 —— 发生过什么。
    #[default]
    Memory,
    /// 目标 —— 我要什么。
    Goal,
    /// 身份 —— 我是谁（公理 / 价值观）。
    Identity,
    /// 关系 —— 谁与谁之间发生了什么。
    Relation,
}

impl NtEvidenceKind {
    /// 中文名（写进解释文本用）。
    pub fn zh(self) -> &'static str {
        match self {
            NtEvidenceKind::Memory => "记忆",
            NtEvidenceKind::Goal => "目标",
            NtEvidenceKind::Identity => "身份",
            NtEvidenceKind::Relation => "关系",
        }
    }
}

/// 断言的立足性质 —— 「有证据锚直接支撑」还是「推断」。
///
/// 这是硬判据 2 的**输入侧标记**：调用方标明每条证据是直接支撑还是推断，
/// 本模块据此**算出**推断占比，**不**反过来由模块替调用方编语义。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum NtGrounding {
    /// 有证据锚直接支撑。
    #[default]
    Evidence,
    /// 推断 —— 需要跨过一步推理才成立。
    Inference,
}

impl NtGrounding {
    /// 中文连接词（写进解释文本用）。
    pub fn zh(self) -> &'static str {
        match self {
            NtGrounding::Evidence => "依据",
            NtGrounding::Inference => "据推断",
        }
    }

    /// 是否为推断。
    pub fn is_inference(self) -> bool {
        matches!(self, NtGrounding::Inference)
    }
}

/// 一条证据锚 —— **调用方给的**、可被指认的事实。
///
/// **id 由调用方给**（记忆 id / 目标 id / 公理 id / 关系 key）：
/// 本模块**只搬运不生成**，也**不校验**这个 id 是否真实存在
/// （它没有那份知识）；但它保证「解释里出现的 id 一定来自输入」，
/// 且 id 重复/为空的锚会被丢掉。
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct NtEvidenceAnchor {
    /// 证据锚 id（**调用方给**；为空 ⇒ 该锚被丢弃）。
    #[serde(default)]
    pub id: String,
    /// 证据种类。
    #[serde(default)]
    pub kind: NtEvidenceKind,
    /// 一句话摘要（写进解释文本；为空 ⇒ 该锚被丢弃）。
    #[serde(default)]
    pub summary: String,
    /// 这条断言是「有证据锚直接支撑」还是「推断」。
    #[serde(default)]
    pub grounding: NtGrounding,
    /// 权重（缺省 1.0；非正数或非有限数按 1.0 算）。
    #[serde(default)]
    pub weight: f64,
}

impl NtEvidenceAnchor {
    /// 造一条证据锚（权重缺省 1.0）。
    pub fn new(
        id: impl Into<String>,
        kind: NtEvidenceKind,
        summary: impl Into<String>,
        grounding: NtGrounding,
    ) -> Self {
        Self {
            id: id.into(),
            kind,
            summary: summary.into(),
            grounding,
            weight: NT_INTERPRET_DEFAULT_WEIGHT,
        }
    }

    /// 覆盖权重。
    pub fn with_weight(mut self, weight: f64) -> Self {
        self.weight = weight;
        self
    }

    /// 这条锚能不能用（id 与摘要都要有内容）。
    pub fn is_usable(&self) -> bool {
        !self.id.trim().is_empty() && !self.summary.trim().is_empty()
    }

    /// 清洗后的有效权重。
    pub fn effective_weight(&self) -> f64 {
        sanitize_weight(self.weight)
    }
}

/// 动作的**最小只读视图** —— 上层把 `NtAction` 转成本视图即可。
///
/// 刻意**不**直接依赖 `nt_activation::NtAction`：
/// 本模块只认「动作长什么样」，不认「谁生产的动作」，
/// 这样接线方换动作来源时不需要改本文件。
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct NtInterpretAction {
    /// 动作类型名（如 `advance` / `guard`）。
    #[serde(default)]
    pub kind: String,
    /// 动作目标（领域名等）。
    #[serde(default)]
    pub target: Option<String>,
    /// 决策层给出的理由（**不是证据锚**，写进解释文本时明确标注来源）。
    #[serde(default)]
    pub reason: String,
    /// 动作自身置信度 `0..=1` —— 可信度推导式里的 `base`。
    #[serde(default)]
    pub confidence: f64,
}

impl NtInterpretAction {
    /// 造一个动作视图。
    pub fn new(
        kind: impl Into<String>,
        target: Option<String>,
        reason: impl Into<String>,
        confidence: f64,
    ) -> Self {
        Self {
            kind: kind.into(),
            target,
            reason: reason.into(),
            confidence,
        }
    }

    /// 这个动作有没有内容（空动作 ⇒ 没有东西可解释）。
    pub fn is_empty(&self) -> bool {
        self.kind.trim().is_empty()
            && self
                .target
                .as_deref()
                .map(str::trim)
                .unwrap_or("")
                .is_empty()
            && self.reason.trim().is_empty()
    }

    /// 清洗后的 `base`（夹到 `0..=1`；`NaN` 归零）。
    pub fn base_confidence(&self) -> f64 {
        clamp01(self.confidence)
    }
}

// ═══════════════════════════════════════════════════════════════
// 输出
// ═══════════════════════════════════════════════════════════════

/// 解释里的一条断言。
///
/// **每条断言至少挂一个证据锚**（`evidence` 非空）——
/// 这是硬判据 1 在输出侧的可断言形式。
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct NtExplanationClaim {
    /// 断言文本（含证据种类、id 与摘要）。
    #[serde(default)]
    pub text: String,
    /// 这条断言是「有证据锚直接支撑」还是「推断」。
    #[serde(default)]
    pub grounding: NtGrounding,
    /// 该断言挂着的证据锚 id（**至少一个**）。
    #[serde(default)]
    pub evidence: Vec<String>,
    /// 该断言的权重（缺省 1.0）。
    #[serde(default)]
    pub weight: f64,
}

impl NtExplanationClaim {
    /// 这条断言是否合格（有内容、有证据锚）。
    pub fn is_anchored(&self) -> bool {
        !self.text.trim().is_empty() && self.evidence.iter().any(|e| !e.trim().is_empty())
    }
}

/// 一次解释 —— 晶体对「我为什么这么做」的可审计回答。
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct NtExplanation {
    /// 解释正文（中文；每条断言都带证据 id）。
    #[serde(default)]
    pub text: String,
    /// 解释可信度 `0..=1` —— 由 `base * (1 - inference_ratio)` 推导。
    #[serde(default)]
    pub confidence: f64,
    /// 本次解释用到的**全部证据锚 id**（去重、保序；必定非空）。
    #[serde(default)]
    pub evidence: Vec<String>,
    /// 推断占比 `0..=1` —— 推断断言的权重占比。
    #[serde(default)]
    pub inference_ratio: f64,
    /// 逐条断言（可审计；每条至少一个证据锚）。
    #[serde(default)]
    pub claims: Vec<NtExplanationClaim>,
    /// 是否处于「证据不足」的降级态（可信度低于门槛）。
    #[serde(default)]
    pub degraded: bool,
}

impl NtExplanation {
    /// 有证据锚支撑的断言条数。
    pub fn evidence_claim_count(&self) -> usize {
        self.claims
            .iter()
            .filter(|c| !c.grounding.is_inference())
            .count()
    }

    /// 推断断言条数。
    pub fn inference_claim_count(&self) -> usize {
        self.claims
            .iter()
            .filter(|c| c.grounding.is_inference())
            .count()
    }

    /// 是否每条断言都挂着证据锚（硬判据 1 的输出侧自检）。
    pub fn all_claims_anchored(&self) -> bool {
        !self.claims.is_empty() && self.claims.iter().all(|c| c.is_anchored())
    }
}

impl fmt::Display for NtExplanation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.text)
    }
}

// ═══════════════════════════════════════════════════════════════
// 核心：解释
// ═══════════════════════════════════════════════════════════════

/// 可信度公式 —— 硬判据 2 的**唯一**实现点。
///
/// `confidence = base * (1 - inference_ratio)`
///
/// 单调性：`base` 固定时，`inference_ratio` 严格增 ⇒ `confidence` 严格减
/// （`base > 0`）；`base = 0` 时恒为 0。
///
/// 单独暴露成函数，是为了让「公式可推导」这件事**可被单测直接断言**，
/// 也避免以后有人在别处另写一份相似但不同的公式。
pub fn confidence_for(base: f64, inference_ratio: f64) -> f64 {
    clamp01(base) * (1.0 - clamp01(inference_ratio))
}

/// 解释一个动作 —— **无证据则无解释**。
///
/// 返回 `None` 的情形（全部是硬判据 1 的体现）：
///
/// - 证据集合为空；
/// - 动作本身是空的（没有类型、没有目标、也没有理由）；
/// - 所有证据锚都不可用（id 或摘要为空）—— 清洗后一条都不剩。
///
/// 返回 `Some` 时保证：
///
/// - `evidence` 非空，且每个 id 都来自**输入**的证据集合（不编造）；
/// - 每条断言至少挂一个证据锚；
/// - `confidence` 严格由 `base * (1 - inference_ratio)` 推导。
pub fn interpret_action(
    action: &NtInterpretAction,
    evidence: &[NtEvidenceAnchor],
) -> Option<NtExplanation> {
    // 硬判据 1：没东西可解释（动作是空的）⇒ 不给解释。
    if action.is_empty() {
        return None;
    }
    // 硬判据 1：没有可指认的证据 ⇒ 不给解释。
    if evidence.is_empty() {
        return None;
    }

    let claims = build_claims(evidence);
    // 硬判据 1：清洗后一条可用断言都不剩 ⇒ 不给解释。
    if claims.is_empty() {
        return None;
    }

    let total_weight: f64 = claims.iter().map(|c| c.weight).sum();
    let inference_weight: f64 = claims
        .iter()
        .filter(|c| c.grounding.is_inference())
        .map(|c| c.weight)
        .sum();
    // `claims` 非空且每条权重都经过 `sanitize_weight`（恒 > 0）⇒ 分母恒 > 0。
    let inference_ratio = if total_weight > 0.0 {
        (inference_weight / total_weight).clamp(0.0, 1.0)
    } else {
        0.0
    };

    let base = action.base_confidence();
    let confidence = confidence_for(base, inference_ratio);

    let mut ids: Vec<String> = Vec::with_capacity(claims.len());
    for c in &claims {
        for id in &c.evidence {
            if !ids.contains(id) {
                ids.push(id.clone());
            }
        }
    }

    let degraded = confidence < NT_INTERPRET_LOW_CONFIDENCE;
    let text = build_text(action, &claims, inference_ratio, confidence, degraded);

    Some(NtExplanation {
        text,
        confidence,
        evidence: ids,
        inference_ratio,
        claims,
        degraded,
    })
}

/// 把证据锚清洗成断言：去空、去重、按输入顺序。
fn build_claims(evidence: &[NtEvidenceAnchor]) -> Vec<NtExplanationClaim> {
    let mut claims: Vec<NtExplanationClaim> = Vec::with_capacity(evidence.len());
    let mut seen: Vec<&str> = Vec::with_capacity(evidence.len());
    for anchor in evidence {
        if !anchor.is_usable() {
            continue;
        }
        let id = anchor.id.trim();
        // 同名 id 只保留第一条（顺序确定，不做隐式改写）。
        if seen.contains(&id) {
            continue;
        }
        seen.push(id);
        let summary = anchor.summary.trim();
        claims.push(NtExplanationClaim {
            text: format!("{} {}「{}」", anchor.kind.zh(), id, summary),
            grounding: anchor.grounding,
            evidence: vec![id.to_string()],
            weight: anchor.effective_weight(),
        });
    }
    claims
}

/// 组装解释正文。
///
/// 正文里出现的**断言部分**全部由证据锚拼成（每条都带 id）；
/// 决策层自己的理由会**单独标注来源**，不让它冒充证据。
fn build_text(
    action: &NtInterpretAction,
    claims: &[NtExplanationClaim],
    inference_ratio: f64,
    confidence: f64,
    degraded: bool,
) -> String {
    let label = match action.target.as_deref().map(str::trim) {
        Some(t) if !t.is_empty() => format!("{}·{}", action.kind.trim(), t),
        _ => action.kind.trim().to_string(),
    };

    let mut out = String::new();
    out.push_str(&format!("本次行动「{}」的解释：\n", label));

    let reason = action.reason.trim();
    if !reason.is_empty() {
        out.push_str(&format!(
            "决策层给出的理由是「{}」（这句来自决策层本身，不是证据锚）；\n",
            reason
        ));
    }

    let clauses: Vec<String> = claims
        .iter()
        .map(|c| format!("{}{}", c.grounding.zh(), c.text))
        .collect();
    out.push_str(&format!("{}。\n", clauses.join("，")));

    let evidence_count = claims
        .iter()
        .filter(|c| !c.grounding.is_inference())
        .count();
    let inference_count = claims.len() - evidence_count;
    out.push_str(&format!(
        "共 {} 条断言：{} 条有证据锚直接支撑、{} 条为推断；推断占比 {:.1}%，解释可信度 {:.2}。",
        claims.len(),
        evidence_count,
        inference_count,
        inference_ratio * 100.0,
        confidence
    ));
    if degraded {
        out.push_str("证据不足，仅供参考。");
    }
    out
}

// ═══════════════════════════════════════════════════════════════
// 单测
// ═══════════════════════════════════════════════════════════════

#[cfg(test)]
mod tests {
    use super::*;

    fn anchor_evidence(id: &str) -> NtEvidenceAnchor {
        NtEvidenceAnchor::new(
            id,
            NtEvidenceKind::Memory,
            "上次在 beta 域的熔炼因跳过校验而失败",
            NtGrounding::Evidence,
        )
    }

    fn anchor_inference(id: &str) -> NtEvidenceAnchor {
        NtEvidenceAnchor::new(
            id,
            NtEvidenceKind::Identity,
            "公理：先验证再推进",
            NtGrounding::Inference,
        )
    }

    fn action() -> NtInterpretAction {
        NtInterpretAction::new(
            "advance",
            Some("beta".to_string()),
            "域 'beta' 有承诺目标 —— 推进目标",
            0.75,
        )
    }

    // ── 硬判据 1：无输入就无解释 ───────────────────────────

    #[test]
    fn test_no_evidence_returns_none() {
        assert!(
            interpret_action(&action(), &[]).is_none(),
            "没有证据 ⇒ 必须返回 None，不产出任何解释文本"
        );
    }

    #[test]
    fn test_empty_action_returns_none() {
        let empty = NtInterpretAction::default();
        assert!(
            interpret_action(&empty, &[anchor_evidence("m-1")]).is_none(),
            "空动作（没有类型/目标/理由）⇒ 没有什么可解释 ⇒ None"
        );
    }

    #[test]
    fn test_all_anchors_unusable_returns_none() {
        let bad = vec![
            NtEvidenceAnchor::new(
                "   ",
                NtEvidenceKind::Memory,
                "有摘要但没有 id",
                NtGrounding::Evidence,
            ),
            NtEvidenceAnchor::new("m-2", NtEvidenceKind::Memory, "   ", NtGrounding::Evidence),
        ];
        assert!(
            interpret_action(&action(), &bad).is_none(),
            "所有锚都不可用（id 或摘要为空）⇒ None"
        );
    }

    #[test]
    fn test_unusable_anchor_is_dropped_but_usable_one_survives() {
        let mixed = vec![
            NtEvidenceAnchor::new("", NtEvidenceKind::Memory, "空 id", NtGrounding::Evidence),
            anchor_evidence("m-1"),
        ];
        let e = interpret_action(&action(), &mixed).expect("有一条可用锚");
        assert_eq!(e.evidence, vec!["m-1".to_string()]);
        assert_eq!(e.claims.len(), 1);
    }

    #[test]
    fn test_duplicate_anchor_id_dedup_keeps_first() {
        let dup = vec![
            NtEvidenceAnchor::new(
                "m-1",
                NtEvidenceKind::Memory,
                "第一条",
                NtGrounding::Evidence,
            ),
            NtEvidenceAnchor::new(
                "m-1",
                NtEvidenceKind::Memory,
                "第二条",
                NtGrounding::Inference,
            ),
        ];
        let e = interpret_action(&action(), &dup).expect("有一条可用锚");
        assert_eq!(e.claims.len(), 1, "同名 id 只保留第一条");
        assert_eq!(e.evidence, vec!["m-1".to_string()]);
        assert_eq!(
            e.inference_ratio, 0.0,
            "被丢掉的是推断那条 ⇒ 推断占比必须为 0"
        );
    }

    // ── 硬判据 2：推断成分越高，可信度越低 ─────────────────

    #[test]
    fn test_pure_evidence_gives_high_confidence() {
        let ev = vec![
            anchor_evidence("m-1"),
            NtEvidenceAnchor::new(
                "g-1",
                NtEvidenceKind::Goal,
                "推进 beta 域交付",
                NtGrounding::Evidence,
            ),
        ];
        let e = interpret_action(&action(), &ev).expect("有证据");
        assert_eq!(e.inference_ratio, 0.0, "全是直接证据 ⇒ 推断占比为 0");
        assert!(
            (e.confidence - 0.75).abs() < 1e-9,
            "纯证据解释的可信度必须等于动作自身置信度，实际={}",
            e.confidence
        );
        assert!(e.confidence >= 0.7, "纯证据解释必须是高可信度");
        assert!(!e.degraded, "纯证据解释不该是降级态");
    }

    #[test]
    fn test_inference_ratio_monotonic_confidence_non_increasing() {
        // 同一个 base，逐级抬高推断占比 ⇒ 可信度必须单调不增。
        let base = action();
        let mut prev = f64::INFINITY;
        for inf_count in 0..=4 {
            let mut ev: Vec<NtEvidenceAnchor> = (0..4)
                .map(|i| anchor_evidence(&format!("m-{}", i)))
                .collect();
            for i in 0..inf_count {
                ev.push(anchor_inference(&format!("i-{}", i)));
            }
            let e = interpret_action(&base, &ev).expect("有证据");
            assert!(
                e.confidence <= prev + 1e-12,
                "推断条数 {} 时可信度必须不高于上一档：{} vs {}",
                inf_count,
                e.confidence,
                prev
            );
            prev = e.confidence;
        }
    }

    #[test]
    fn test_inference_ratio_monotonic_strictly_decreasing() {
        let base = action();
        let pure = interpret_action(&base, &[anchor_evidence("m-1")]).expect("有证据");
        let mixed = interpret_action(&base, &[anchor_evidence("m-1"), anchor_inference("i-1")])
            .expect("有证据");
        let all_inf = interpret_action(&base, &[anchor_inference("i-1")]).expect("有证据");
        assert!(
            mixed.confidence < pure.confidence,
            "推断占比升高 ⇒ 可信度必须更低：{} vs {}",
            mixed.confidence,
            pure.confidence
        );
        assert!(
            all_inf.confidence < mixed.confidence,
            "推断占比继续升高 ⇒ 可信度必须继续更低：{} vs {}",
            all_inf.confidence,
            mixed.confidence
        );
    }

    #[test]
    fn test_confidence_formula_matches_explanation() {
        let ev = vec![anchor_evidence("m-1"), anchor_inference("i-1")];
        let e = interpret_action(&action(), &ev).expect("有证据");
        let expected = confidence_for(0.75, e.inference_ratio);
        assert!(
            (e.confidence - expected).abs() < 1e-12,
            "输出可信度必须等于公式值：{} vs {}",
            e.confidence,
            expected
        );
    }

    #[test]
    fn test_confidence_for_is_monotone_in_inference_ratio() {
        let base = 0.8;
        let mut prev = f64::INFINITY;
        let mut ratio = 0.0;
        while ratio <= 1.000_001 {
            let c = confidence_for(base, ratio);
            assert!(
                c <= prev + 1e-12,
                "推断占比 {} 时可信度必须不增：{} vs {}",
                ratio,
                c,
                prev
            );
            prev = c;
            ratio += 0.1;
        }
        assert!((confidence_for(base, 0.0) - base).abs() < 1e-12);
        assert!((confidence_for(base, 1.0) - 0.0).abs() < 1e-12);
    }

    #[test]
    fn test_weights_decide_inference_ratio() {
        let ev = vec![
            anchor_evidence("m-1").with_weight(3.0),
            anchor_inference("i-1").with_weight(1.0),
        ];
        let e = interpret_action(&action(), &ev).expect("有证据");
        assert!(
            (e.inference_ratio - 0.25).abs() < 1e-9,
            "推断占比必须由权重推出（1/(3+1)），实际={}",
            e.inference_ratio
        );
    }

    #[test]
    fn test_all_inference_gives_zero_confidence_but_still_returns() {
        let e = interpret_action(&action(), &[anchor_inference("i-1")]).expect("有证据锚");
        assert_eq!(e.inference_ratio, 1.0);
        assert!(
            e.confidence < 1e-12,
            "全是推断 ⇒ 可信度必须归零，实际={}",
            e.confidence
        );
        assert!(e.degraded, "可信度归零 ⇒ 必须自报降级");
    }

    #[test]
    fn test_zero_base_confidence_gives_zero_confidence() {
        let weak = NtInterpretAction::new("advance", Some("beta".to_string()), "理由", 0.0);
        let e = interpret_action(&weak, &[anchor_evidence("m-1")]).expect("有证据");
        assert!(
            e.confidence < 1e-12,
            "动作自己没把握 ⇒ 解释不能比动作更自信"
        );
    }

    #[test]
    fn test_nan_confidence_treated_as_zero() {
        let nan_action =
            NtInterpretAction::new("advance", Some("beta".to_string()), "理由", f64::NAN);
        let e = interpret_action(&nan_action, &[anchor_evidence("m-1")]).expect("有证据");
        assert_eq!(e.confidence, 0.0, "NaN 置信度必须归零，不得原样传播");
    }

    // ── 证据锚纪律 ──────────────────────────────────────────

    #[test]
    fn test_every_claim_has_at_least_one_evidence_anchor() {
        let ev = vec![
            anchor_evidence("m-1"),
            anchor_inference("i-1"),
            NtEvidenceAnchor::new(
                "g-1",
                NtEvidenceKind::Goal,
                "推进 beta 域交付",
                NtGrounding::Evidence,
            ),
        ];
        let e = interpret_action(&action(), &ev).expect("有证据");
        assert!(e.all_claims_anchored(), "每条断言都必须挂证据锚");
        for c in &e.claims {
            assert!(!c.evidence.is_empty(), "断言「{}」没有证据锚", c.text);
        }
    }

    #[test]
    fn test_evidence_ids_come_from_input_only() {
        let ev = vec![anchor_evidence("m-1"), anchor_inference("i-1")];
        let e = interpret_action(&action(), &ev).expect("有证据");
        for id in &e.evidence {
            assert!(
                ev.iter().any(|a| a.id.trim() == id),
                "解释里的证据 id 必须来自输入，疑似编造：{}",
                id
            );
        }
        assert_eq!(e.evidence.len(), 2, "证据 id 必须去重");
    }

    #[test]
    fn test_text_mentions_action_and_anchor_ids() {
        let ev = vec![anchor_evidence("m-1"), anchor_inference("i-1")];
        let e = interpret_action(&action(), &ev).expect("有证据");
        assert!(e.text.contains("advance"), "解释必须点明动作类型");
        assert!(e.text.contains("beta"), "解释必须点明动作目标");
        assert!(e.text.contains("m-1"), "解释必须点明证据 id");
        assert!(e.text.contains("i-1"), "解释必须点明推断依据 id");
        assert!(
            e.text.contains("依据") && e.text.contains("据推断"),
            "解释必须区分「依据」与「据推断」"
        );
    }

    #[test]
    fn test_decision_reason_is_labelled_as_not_evidence() {
        let e = interpret_action(&action(), &[anchor_evidence("m-1")]).expect("有证据");
        assert!(
            e.text.contains("不是证据锚"),
            "决策层自己的理由必须标注来源，不许冒充证据"
        );
    }

    // ── serde 往返 ──────────────────────────────────────────

    #[test]
    fn test_serde_roundtrip() {
        let e = interpret_action(
            &action(),
            &[anchor_evidence("m-1"), anchor_inference("i-1")],
        )
        .expect("有证据");
        let s = serde_json::to_string(&e).expect("序列化");
        let back: NtExplanation = serde_json::from_str(&s).expect("反序列化");
        assert_eq!(back, e, "serde 往返必须逐字段相等");
    }

    #[test]
    fn test_serde_missing_fields_fall_back_to_defaults() {
        // 老快照没有新字段 ⇒ 必须能读出来（缺 default 会让整盘反序列化失败）。
        let raw = r#"{"text":"旧解释","confidence":0.5}"#;
        let e: NtExplanation = serde_json::from_str(raw).expect("反序列化");
        assert_eq!(e.text, "旧解释");
        assert!(e.evidence.is_empty());
        assert_eq!(e.inference_ratio, 0.0);
        assert!(!e.degraded);
    }
}

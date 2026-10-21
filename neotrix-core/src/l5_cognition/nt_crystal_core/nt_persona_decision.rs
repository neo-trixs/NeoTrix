//! # 人格接进决策 —— 让「决定」带上人格，但硬约束不受影响
//!
//! ## 本模块补的缺口
//!
//! 人格层（`nt_persona`）已经能算出一份**涌现**的人格画像，
//! 但决策层（`consciousness::decide_next()`）**不用它**：
//! 那一步只看「局面」（威胁 / 矛盾 / 目标 / 记忆强度），不看「我是谁」。
//! ⇒ 同样的局面，不同的人会做出同样的选择。
//!
//! 本模块是决策层与人格层之间的**一道薄闸**：把人格写进决策理由，
//! 并让置信度被**有界地**微调，于是决策「看得见人格」。
//!
//! ## 四条不可协商的规则
//!
//! 1. **人格只进理由，不改动作类别与目标。**
//!    `kind` 与 `target` 原样保留 —— 人格解释「为什么这么选」，
//!    不参与「选哪个」的优先级裁决（那是 `decide_next()` 里
//!    防御 > 消歧 > 推进目标 > 巩固 > 深化 > 探索 的硬顺序管的）。
//!
//! 2. **硬约束动作人格不许碰。**
//!    `NtActionKind::Guard`（守护）与 `NtActionKind::Seal`（封存）
//!    返回**逐字节相同**的动作：理由一字不改，置信度一位不改。
//!    保护机制的优先级**绝不**被人格稀释。
//!
//! 3. **置信度调整幅度有界。**
//!    `|Δ| ≤ PERSONA_DECISION_MAX_CONF_DELTA`（0.05），且结果夹回 `[0, 1]`。
//!    一个人格维度**不可能**把置信度从 0.2 拉到 0.9。
//!
//! 4. **无依据不动手。**
//!    画像为空、或缺少支配该动作的维度、或该维度分数落在死区内
//!    ⇒ **原样返回**，绝不编造「人格影响」。
//!
//! ## 动作类别 ← 支配它的人格维度
//!
//! 维度名全部来自 `nt_persona` 的真实坐标系（`PERSONA_AXIS_*`），
//! 分数正负的含义也来自那张表（正 = 落在正极）。
//!
//! | 动作 | 支配维度（按优先级，取第一个**画像里真实存在**的） | 人话含义 |
//! |---|---|---|
//! | `Explore` 探索 | `开放` → `开阔` | 愿不愿意靠近新东西 / 见识面广不广 |
//! | `Deepen` 深化 | `聚焦` → `热望` | 注意力聚不聚 / 欲望强不强 |
//! | `Consolidate` 巩固 | `笃定` → `聚焦` | 信念稳不稳 / 注意力聚不聚 |
//! | `Resolve` 消歧 | `笃定` → `开阔` | 敢不敢拍板 / 见识面广不广 |
//! | `Advance` 推进 | `热望` → `聚焦` | 欲望强不强 / 注意力聚不聚 |
//! | `Initiate` 主动发起 | `亲近` → `开放` | 在不在意 / 愿不愿意靠近 |
//! | `Guard` 守护 | 无 | 硬约束：人格一律不参与 |
//! | `Seal` 封存 | 无 | 硬约束：人格一律不参与 |
//!
//! 「此刻」类维度（`心境` / `起伏`）是**当下的情感读数**，不是人格，
//! 因此**不进入**这张表 —— 否则人格与情感的边界就糊了。
//!
//! ## 置信度调整规则（有界 + 方向可解释）
//!
//! `Δ = 维度分数 × 画像可信度 × PERSONA_DECISION_MAX_CONF_DELTA`
//!
//! - **维度分数** `∈ [-1, 1]`：正 = 该动作更贴合我 ⇒ 置信度上调；负 = 下调。
//! - **画像可信度** `∈ [0, 1]`（由证据量决定）：证据不足时人格几乎没有话语权。
//! - **上限** `0.05`：`Δ` 的绝对值天然不超过它（末端再夹一次作为浮点保险）。
//!
//! ## 依赖
//!
//! - `nt_activation::NtAction` / `NtActionKind` —— 决策动作（只读）。
//! - `nt_persona::NtPersonaProfile` / `NtPersonaTrait` —— 人格画像（只读）。
//!
//! 零 I/O、零网络、纯函数。

use serde::{Deserialize, Serialize};

use super::nt_activation::{NtAction, NtActionKind};
use super::nt_persona::{
    NtPersonaProfile, NtPersonaTrait, PERSONA_AXIS_BREADTH, PERSONA_AXIS_CLOSE,
    PERSONA_AXIS_CONFIRM, PERSONA_AXIS_DRIVE, PERSONA_AXIS_FOCUS, PERSONA_AXIS_OPEN,
    PERSONA_TRAIT_MIN_SCORE,
};

/// 人格影响置信度的**幅度上限**（绝对值；单位与 `NtAction::confidence` 相同）。
///
/// 取 0.05 的理由：置信度是「这一刻我对这个决定有多确定」的读数，
/// 人格只能**微调**它，不能改写它。0.05 意味着最坏情况下
/// 人格也只能把置信度挪动 5 个百分点 —— 相对量级上足够可读，
/// 绝对量级上不足以掀翻硬约束的判断。
pub const PERSONA_DECISION_MAX_CONF_DELTA: f64 = 0.05;

/// 追加到决策理由里的人格标记（便于事后 grep 审计）。
pub const PERSONA_DECISION_REASON_TAG: &str = "人格依据";

/// 人格对某一次决策的影响（审计用；字段全带 `serde(default)` 便于落盘回读）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtPersonaDecisionTrace {
    /// 支配该动作的人格维度名（坐标系里的名字）。
    #[serde(default)]
    pub axis: String,
    /// 该维度分数（`-1..=1`）：正 = 落在正极。
    #[serde(default)]
    pub score: f64,
    /// 该维度的人话措辞（正极 / 负极；未知维度为空串）。
    #[serde(default)]
    pub phrase: String,
    /// 该维度的人话依据（来自 `nt_persona` 的 `note`）。
    #[serde(default)]
    pub note: String,
    /// 置信度增量（有界，方向可解释）。
    #[serde(default)]
    pub confidence_delta: f64,
    /// 追加到理由末尾的那段话。
    #[serde(default)]
    pub reason_suffix: String,
}

/// 这个动作类别是不是**硬约束**（保护机制）—— 人格不许碰。
///
/// `Guard`（守护）与 `Seal`（封存）是意识的两档保护动作：
/// 它们的优先级由威胁判定决定，**不是**由「我是什么人」决定。
pub fn is_hard_constraint_kind(kind: NtActionKind) -> bool {
    matches!(kind, NtActionKind::Guard | NtActionKind::Seal)
}

/// 动作类别 → 支配它的人格维度（按优先级排列）。
fn candidate_axes(kind: NtActionKind) -> &'static [&'static str] {
    match kind {
        // 探索：愿不愿意靠近新东西，其次是见识面广不广。
        NtActionKind::Explore => &[PERSONA_AXIS_OPEN, PERSONA_AXIS_BREADTH],
        // 深化：注意力聚不聚，其次是欲望强不强。
        NtActionKind::Deepen => &[PERSONA_AXIS_FOCUS, PERSONA_AXIS_DRIVE],
        // 巩固：信念稳不稳，其次是注意力聚不聚。
        NtActionKind::Consolidate => &[PERSONA_AXIS_CONFIRM, PERSONA_AXIS_FOCUS],
        // 消歧：敢不敢拍板，其次是见识面广不广。
        NtActionKind::Resolve => &[PERSONA_AXIS_CONFIRM, PERSONA_AXIS_BREADTH],
        // 推进目标：欲望强不强，其次是注意力聚不聚。
        NtActionKind::Advance => &[PERSONA_AXIS_DRIVE, PERSONA_AXIS_FOCUS],
        // 主动发起：在不在意，其次是愿不愿意靠近。
        NtActionKind::Initiate => &[PERSONA_AXIS_CLOSE, PERSONA_AXIS_OPEN],
        // 守护 / 封存：硬约束，人格一律不参与。
        NtActionKind::Guard | NtActionKind::Seal => &[],
    }
}

/// 取支配该动作的人格维度。
///
/// 只取**画像里真实存在**、**分数有限**、且**过了死区**的维度：
/// 证据不够的维度按 `nt_persona` 的口径「不说」，本模块也不拿它说事。
pub fn persona_basis_for(
    kind: NtActionKind,
    persona: &NtPersonaProfile,
) -> Option<&NtPersonaTrait> {
    if persona.is_empty() {
        return None;
    }
    for name in candidate_axes(kind) {
        let Some(trait_ref) = persona.trait_of(name) else {
            continue;
        };
        if !trait_ref.score.is_finite() {
            continue;
        }
        if trait_ref.score.abs() < PERSONA_TRAIT_MIN_SCORE {
            continue;
        }
        return Some(trait_ref);
    }
    None
}

/// 维度的人话措辞（正极 / 负极）。
///
/// `nt_persona` 的措辞表是**私有**的（`axis_phrases` 未公开），
/// 这里按同样的正负极写一份公开可见的映射；
/// **未知维度返回空串**（不编造措辞）。
fn axis_phrase(name: &str, score: f64) -> &'static str {
    let positive = score >= 0.0;
    match name {
        PERSONA_AXIS_FOCUS => {
            if positive {
                "心思集中"
            } else {
                "兴趣分散"
            }
        }
        PERSONA_AXIS_DRIVE => {
            if positive {
                "渴望强烈"
            } else {
                "比较淡漠"
            }
        }
        PERSONA_AXIS_OPEN => {
            if positive {
                "愿意靠近"
            } else {
                "倾向回避"
            }
        }
        PERSONA_AXIS_CONFIRM => {
            if positive {
                "信念坚定"
            } else {
                "还在犹疑"
            }
        }
        PERSONA_AXIS_BREADTH => {
            if positive {
                "见识得广"
            } else {
                "认准一点"
            }
        }
        PERSONA_AXIS_CLOSE => {
            if positive {
                "亲近依赖"
            } else {
                "保持距离"
            }
        }
        _ => "",
    }
}

/// 人格对置信度的增量 —— 有界且方向可解释。
///
/// 规则（写在这里，便于审计）：
/// `Δ = 维度分数 × 画像可信度 × PERSONA_DECISION_MAX_CONF_DELTA`
///
/// - 维度分数 `∈ [-1, 1]`：正 = 该动作更贴合我 ⇒ 上调；负 = 下调。
/// - 画像可信度 `∈ [0, 1]`：证据不足时人格几乎没有话语权。
/// - 上限 `0.05`：绝对值天然不超过它（末端再夹一次作为浮点保险）。
///
/// 硬约束动作（守护 / 封存）恒为 `0.0`。
pub fn persona_confidence_delta(kind: NtActionKind, persona: &NtPersonaProfile) -> f64 {
    if is_hard_constraint_kind(kind) {
        return 0.0;
    }
    let Some(trait_ref) = persona_basis_for(kind, persona) else {
        return 0.0;
    };
    let profile_confidence = if persona.confidence.is_finite() {
        persona.confidence.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let raw = trait_ref.score * profile_confidence * PERSONA_DECISION_MAX_CONF_DELTA;
    raw.clamp(
        -PERSONA_DECISION_MAX_CONF_DELTA,
        PERSONA_DECISION_MAX_CONF_DELTA,
    )
}

/// 人格依据的人话描述（追加到决策理由后面）。
///
/// 返回 `None` = 这次决策**没有**人格参与（画像空 / 缺维度 / 硬约束动作）。
pub fn persona_reason_suffix(kind: NtActionKind, persona: &NtPersonaProfile) -> Option<String> {
    if is_hard_constraint_kind(kind) {
        return None;
    }
    let trait_ref = persona_basis_for(kind, persona)?;
    let phrase = axis_phrase(&trait_ref.name, trait_ref.score);
    let mut text = String::new();
    text.push_str(PERSONA_DECISION_REASON_TAG);
    text.push('：');
    text.push_str(&trait_ref.name);
    if !phrase.is_empty() {
        text.push('·');
        text.push_str(phrase);
    }
    text.push_str(&format!(" {:+.2}", trait_ref.score));
    if !trait_ref.note.is_empty() {
        text.push_str(&format!("（{}）", trait_ref.note));
    }
    let delta = persona_confidence_delta(kind, persona);
    if delta != 0.0 {
        text.push_str(&format!("；置信度随之 {:+.3}", delta));
    }
    Some(text)
}

/// 人格对某次决策的影响（审计用）。
///
/// 返回 `None` = 这次决策没有人格参与（画像空 / 缺维度 / 硬约束动作）。
pub fn persona_trace(
    kind: NtActionKind,
    persona: &NtPersonaProfile,
) -> Option<NtPersonaDecisionTrace> {
    if is_hard_constraint_kind(kind) {
        return None;
    }
    let trait_ref = persona_basis_for(kind, persona)?;
    Some(NtPersonaDecisionTrace {
        axis: trait_ref.name.clone(),
        score: trait_ref.score,
        phrase: axis_phrase(&trait_ref.name, trait_ref.score).to_string(),
        note: trait_ref.note.clone(),
        confidence_delta: persona_confidence_delta(kind, persona),
        reason_suffix: persona_reason_suffix(kind, persona).unwrap_or_default(),
    })
}

/// 把人格写进一次决策（主入口）。
///
/// 纯函数：输入不可变 ⇒ 同一份输入永远得到同一份输出（便于单测与回放审计）。
///
/// - 硬约束动作（守护 / 封存）⇒ **逐字节原样返回**。
/// - 画像为空 / 缺支配维度 / 维度分数在死区内 ⇒ **原样返回**。
/// - 其余 ⇒ 理由末尾追加一段可读的人格依据，置信度按有界规则微调；
///   `kind` 与 `target` **不变**。
pub fn apply_persona_to_action(action: &NtAction, persona: &NtPersonaProfile) -> NtAction {
    // 规则二：硬约束动作原样返回（理由与置信度逐字节不变）。
    if is_hard_constraint_kind(action.kind) {
        return action.clone();
    }
    // 规则四：无依据不动手。
    let Some(suffix) = persona_reason_suffix(action.kind, persona) else {
        return action.clone();
    };
    let delta = persona_confidence_delta(action.kind, persona);
    let confidence = adjust_confidence(action.confidence, delta);
    let reason = format!("{}｜{}", action.reason, suffix);
    NtAction::new(action.kind, action.target.clone(), reason, confidence)
}

/// 在原置信度上加一个有界增量，并夹回 `[0, 1]`。
fn adjust_confidence(base: f64, delta: f64) -> f64 {
    if !base.is_finite() {
        // 原值不是有限数（不该发生）⇒ 不动它，也不拿它做算术。
        return base;
    }
    (base + delta).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l5_cognition::nt_crystal_core::nt_affect::NtAffect;
    use crate::l5_cognition::nt_crystal_core::nt_persona::{
        derive_persona, NtBeliefView, NtPersonaInput, NtRelationView,
    };
    use crate::l5_cognition::nt_crystal_core::nt_yunqi::NtPreference;

    /// 造一条偏好。
    fn pref(key: &str, weight: f64, samples: u32) -> NtPreference {
        NtPreference {
            key: key.to_string(),
            weight,
            samples,
            last_at: 1_700_000_000,
        }
    }

    /// 造一段关系。
    fn relation(
        key: &str,
        valence: f64,
        trust: f64,
        attachment: f64,
        boundary: f64,
        evidence: u32,
    ) -> NtRelationView {
        NtRelationView::new(key, valence, trust, attachment, boundary, evidence)
    }

    /// 手写一份画像（用于把维度分数钉死在边界值上做断言）。
    fn profile_with(axis: &str, score: f64, confidence: f64) -> NtPersonaProfile {
        NtPersonaProfile {
            traits: vec![NtPersonaTrait {
                name: axis.to_string(),
                score,
                evidence: 6,
                note: "测试夹具：来自证据".to_string(),
            }],
            summary: "测试夹具".to_string(),
            confidence,
            revision: 1,
        }
    }

    /// 真实涌现出来的一份画像：强偏好 + 强信念 + 亲密关系。
    fn emerged_profile() -> NtPersonaProfile {
        let prefs = vec![pref("晶体", 1.0, 8)];
        let beliefs = vec![NtBeliefView::new("记忆可靠", 1.0, 8)];
        let relations = vec![relation("主人", 1.0, 1.0, 1.0, 1.0, 8)];
        let input = NtPersonaInput::new(&prefs, &beliefs, &relations, NtAffect::new(0.3, 0.4));
        derive_persona(&input)
    }

    // ── 1. 人格维度存在 ⇒ 理由里出现可读的人格描述 ──────────────

    #[test]
    fn test_reason_grows_readable_persona_basis() {
        let persona = emerged_profile();
        assert!(!persona.is_empty(), "夹具画像不该是空的");
        // 涌现出来的维度名必须是真实坐标系里的名字。
        assert!(
            persona.trait_of(PERSONA_AXIS_FOCUS).is_some(),
            "强偏好应当涌现出「{}」维度：{:?}",
            PERSONA_AXIS_FOCUS,
            persona.traits
        );

        let action = NtAction::new(
            NtActionKind::Deepen,
            Some("晶体".to_string()),
            "域 '晶体' 有 8 条已巩固记忆 —— 归纳模式",
            0.6,
        );
        let out = apply_persona_to_action(&action, &persona);

        // 原理由必须保留在前面。
        assert!(
            out.reason.starts_with(action.reason.as_str()),
            "原理由必须原样保留在前面：{}",
            out.reason
        );
        // 人格依据可读：标记 + 维度名 + 措辞 + 分数 + 依据。
        assert!(
            out.reason.contains(PERSONA_DECISION_REASON_TAG),
            "理由里必须写明人格依据：{}",
            out.reason
        );
        assert!(
            out.reason.contains(PERSONA_AXIS_FOCUS),
            "理由里必须点明是哪个维度：{}",
            out.reason
        );
        assert!(
            out.reason.contains("心思集中"),
            "理由里必须给出可读的维度措辞：{}",
            out.reason
        );
        // 人话依据（来自 nt_persona 的 note）也要在。
        let note = persona
            .trait_of(PERSONA_AXIS_FOCUS)
            .map(|t| t.note.clone())
            .unwrap_or_default();
        assert!(
            out.reason.contains(&note),
            "理由里必须带人格的人话依据「{}」：{}",
            note,
            out.reason
        );
    }

    #[test]
    fn test_persona_never_changes_kind_or_target() {
        let persona = emerged_profile();
        let action = NtAction::new(
            NtActionKind::Advance,
            Some("晶体".to_string()),
            "域 '晶体' 有承诺目标 —— 推进目标",
            0.75,
        );
        let out = apply_persona_to_action(&action, &persona);
        assert_eq!(out.kind, action.kind, "人格不许改动作类别");
        assert_eq!(out.target, action.target, "人格不许改动作目标");
    }

    // ── 2. 硬约束动作：理由与置信度逐字节不变 ───────────────────

    #[test]
    fn test_guard_and_seal_are_byte_identical() {
        let persona = emerged_profile();
        assert!(!persona.is_empty());
        for kind in [NtActionKind::Guard, NtActionKind::Seal] {
            let action = NtAction::new(
                kind,
                Some("晶体".to_string()),
                "威胁因子 0.91 ≥ 阈值 0.60 —— 启动保护机制，其余议程让位",
                0.83,
            );
            let out = apply_persona_to_action(&action, &persona);

            assert_eq!(
                out.reason.as_bytes(),
                action.reason.as_bytes(),
                "{:?} 的理由必须逐字节不变：{}",
                kind,
                out.reason
            );
            assert_eq!(
                out.confidence.to_bits(),
                action.confidence.to_bits(),
                "{:?} 的置信度必须逐字节不变：{}",
                kind,
                out.confidence
            );
            assert_eq!(out, action, "{:?} 的动作必须整体原样返回", kind);
        }
    }

    #[test]
    fn test_hard_constraint_delta_is_zero_and_trace_is_none() {
        let persona = emerged_profile();
        assert_eq!(persona_confidence_delta(NtActionKind::Guard, &persona), 0.0);
        assert_eq!(persona_confidence_delta(NtActionKind::Seal, &persona), 0.0);
        assert!(persona_reason_suffix(NtActionKind::Guard, &persona).is_none());
        assert!(persona_trace(NtActionKind::Seal, &persona).is_none());
        assert!(is_hard_constraint_kind(NtActionKind::Guard));
        assert!(is_hard_constraint_kind(NtActionKind::Seal));
        assert!(!is_hard_constraint_kind(NtActionKind::Explore));
    }

    // ── 3. 空人格 ⇒ 动作完全不变 ───────────────────────────────

    #[test]
    fn test_empty_persona_leaves_action_untouched() {
        let empty = NtPersonaProfile::empty();
        assert!(empty.is_empty());
        let action = NtAction::new(
            NtActionKind::Explore,
            None,
            "意识工作空间为空 —— 无内容可意识，去探索",
            0.5,
        );
        let out = apply_persona_to_action(&action, &empty);
        assert_eq!(out, action, "空人格时动作必须完全不变");
        assert_eq!(out.reason.as_bytes(), action.reason.as_bytes());
        assert_eq!(out.confidence.to_bits(), action.confidence.to_bits());
        assert_eq!(persona_confidence_delta(NtActionKind::Explore, &empty), 0.0);
        assert!(persona_reason_suffix(NtActionKind::Explore, &empty).is_none());
    }

    // ── 4. 置信度调整幅度有界 ───────────────────────────────────

    #[test]
    fn test_confidence_delta_never_exceeds_cap() {
        // 最坏情况：分数顶格、画像可信度顶格。
        for axis in [
            PERSONA_AXIS_FOCUS,
            PERSONA_AXIS_DRIVE,
            PERSONA_AXIS_OPEN,
            PERSONA_AXIS_CONFIRM,
            PERSONA_AXIS_BREADTH,
            PERSONA_AXIS_CLOSE,
        ] {
            for score in [-1.0, -0.5, 0.5, 1.0] {
                let persona = profile_with(axis, score, 1.0);
                for kind in [
                    NtActionKind::Explore,
                    NtActionKind::Deepen,
                    NtActionKind::Consolidate,
                    NtActionKind::Resolve,
                    NtActionKind::Advance,
                    NtActionKind::Initiate,
                ] {
                    let action = NtAction::new(kind, None, "原始理由", 0.2);
                    let out = apply_persona_to_action(&action, &persona);
                    let moved = (out.confidence - action.confidence).abs();
                    assert!(
                        moved <= PERSONA_DECISION_MAX_CONF_DELTA + 1e-12,
                        "{} / {} / {} 的置信度偏移 {} 越过了上限 {}",
                        axis,
                        score,
                        kind.as_str(),
                        moved,
                        PERSONA_DECISION_MAX_CONF_DELTA
                    );
                    assert!(
                        out.confidence >= 0.0 && out.confidence <= 1.0,
                        "置信度必须留在 [0, 1]：{}",
                        out.confidence
                    );
                }
            }
        }
    }

    #[test]
    fn test_confidence_cannot_jump_from_low_to_high() {
        // 一个人格维度不许把 0.2 拉到 0.9。
        let persona = profile_with(PERSONA_AXIS_FOCUS, 1.0, 1.0);
        let action = NtAction::new(NtActionKind::Deepen, None, "原始理由", 0.2);
        let out = apply_persona_to_action(&action, &persona);
        assert!(
            out.confidence <= 0.2 + PERSONA_DECISION_MAX_CONF_DELTA,
            "置信度从 0.2 只许微升：{}",
            out.confidence
        );
    }

    #[test]
    fn test_confidence_direction_follows_trait_sign() {
        let positive = profile_with(PERSONA_AXIS_FOCUS, 0.8, 1.0);
        let negative = profile_with(PERSONA_AXIS_FOCUS, -0.8, 1.0);
        let action = NtAction::new(NtActionKind::Deepen, None, "原始理由", 0.5);

        let up = apply_persona_to_action(&action, &positive);
        let down = apply_persona_to_action(&action, &negative);
        assert!(up.confidence > action.confidence, "正向人格应上调置信度");
        assert!(down.confidence < action.confidence, "负向人格应下调置信度");
        // 幅度 = 分数 × 上限（不是上限本身）：0.8 × 0.05 = 0.04。
        let expected = 0.8 * PERSONA_DECISION_MAX_CONF_DELTA;
        assert!(
            (up.confidence - action.confidence - expected).abs() < 1e-9,
            "正向调整幅度应等于上限乘分数：{}",
            up.confidence - action.confidence
        );
        let expected_down = -0.8 * PERSONA_DECISION_MAX_CONF_DELTA;
        assert!(
            (down.confidence - action.confidence - expected_down).abs() < 1e-9,
            "负向调整幅度应等于上限乘分数：{}",
            down.confidence - action.confidence
        );
    }

    // ── 5. 缺维度 / 死区内 ⇒ 不编造人格影响 ─────────────────────

    #[test]
    fn test_missing_trait_does_not_fabricate_persona_effect() {
        // 画像里只有「亲近」，没有支配深化的「聚焦」也没有「热望」。
        let persona = profile_with(PERSONA_AXIS_CLOSE, 0.9, 1.0);
        let action = NtAction::new(
            NtActionKind::Deepen,
            Some("晶体".to_string()),
            "域 '晶体' 有 8 条已巩固记忆 —— 归纳模式",
            0.6,
        );
        let out = apply_persona_to_action(&action, &persona);
        assert_eq!(out, action, "缺维度时必须原样返回，不许编造影响");
        assert!(
            !out.reason.contains(PERSONA_DECISION_REASON_TAG),
            "缺维度时理由里不许出现人格标记：{}",
            out.reason
        );
        assert_eq!(
            persona_confidence_delta(NtActionKind::Deepen, &persona),
            0.0
        );
        assert!(persona_trace(NtActionKind::Deepen, &persona).is_none());
    }

    #[test]
    fn test_trait_below_dead_zone_is_not_used() {
        // 分数落在死区（|score| < PERSONA_TRAIT_MIN_SCORE）⇒ 按「不说」口径处理。
        let persona = profile_with(PERSONA_AXIS_FOCUS, 0.05, 1.0);
        let action = NtAction::new(NtActionKind::Deepen, None, "原始理由", 0.6);
        let out = apply_persona_to_action(&action, &persona);
        assert_eq!(out, action, "死区内的维度不参与决策");
        assert_eq!(
            persona_confidence_delta(NtActionKind::Deepen, &persona),
            0.0
        );
    }

    #[test]
    fn test_low_profile_confidence_shrinks_effect() {
        // 画像整体可信度低 ⇒ 人格话语权小。
        let strong = profile_with(PERSONA_AXIS_FOCUS, 0.8, 1.0);
        let weak = profile_with(PERSONA_AXIS_FOCUS, 0.8, 0.05);
        let action = NtAction::new(NtActionKind::Deepen, None, "原始理由", 0.5);
        let strong_out = apply_persona_to_action(&action, &strong);
        let weak_out = apply_persona_to_action(&action, &weak);
        assert!(
            (strong_out.confidence - weak_out.confidence).abs() > 1e-6,
            "画像可信度必须影响调整幅度：{} vs {}",
            strong_out.confidence,
            weak_out.confidence
        );
        assert!(
            (weak_out.confidence - action.confidence).abs() <= PERSONA_DECISION_MAX_CONF_DELTA,
            "弱画像的调整也必须有界"
        );
    }

    // ── 6. 审计轨迹 ─────────────────────────────────────────────

    #[test]
    fn test_trace_reports_axis_and_delta() {
        let persona = profile_with(PERSONA_AXIS_CONFIRM, 0.6, 0.8);
        let trace = match persona_trace(NtActionKind::Consolidate, &persona) {
            Some(t) => t,
            None => panic!("应当能取到人格轨迹"),
        };
        assert_eq!(trace.axis, PERSONA_AXIS_CONFIRM);
        assert_eq!(trace.phrase, "信念坚定");
        assert!(trace.confidence_delta > 0.0);
        assert!(trace.reason_suffix.contains(PERSONA_DECISION_REASON_TAG));
        assert!(trace.reason_suffix.contains(PERSONA_AXIS_CONFIRM));
    }

    #[test]
    fn test_reason_suffix_mentions_delta_when_nonzero() {
        let persona = profile_with(PERSONA_AXIS_DRIVE, 0.7, 1.0);
        let suffix = match persona_reason_suffix(NtActionKind::Advance, &persona) {
            Some(s) => s,
            None => panic!("应当能取到人格依据"),
        };
        assert!(suffix.contains("渴望强烈"), "{}", suffix);
        assert!(suffix.contains("置信度随之"), "{}", suffix);
    }

    // ── 7. 每个动作类别都能找到自己的支配维度（映射表自检）──────

    #[test]
    fn test_each_action_kind_maps_to_a_real_axis() {
        let persona = emerged_profile();
        for kind in [
            NtActionKind::Explore,
            NtActionKind::Deepen,
            NtActionKind::Consolidate,
            NtActionKind::Resolve,
            NtActionKind::Advance,
            NtActionKind::Initiate,
        ] {
            let axes = candidate_axes(kind);
            assert!(!axes.is_empty(), "{:?} 应当有支配维度", kind);
            for name in axes {
                assert!(
                    persona.trait_of(name).is_some(),
                    "{:?} 的支配维度「{}」必须是真实涌现出来的：{:?}",
                    kind,
                    name,
                    persona.traits
                );
            }
        }
    }
}

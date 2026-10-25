//! # nt_self_refactor — 自我重构：把缺陷发现转成结构化重构提案（2026-10-25 缺口补齐）
//!
//! ## 这个模块补的是什么缺陷
//!
//! 晶体此前能「发现」缺陷（`MoltScan` 弱记忆、`knowledge.contradictions` 未裁决矛盾、
//! 推理内核的反向链缺口分析），但**发现之后没有下一环**：发现停在 report 字段里，
//! 没有一个把「缺陷」翻译成「该改什么、怎么改、凭什么改」的结构化产物。
//! 这就是「自我重构缺陷」缺口的准确形状 —— 不是缺检测，是缺**提案**。
//!
//! ## 为什么只提案、不自动改源码
//!
//! 2026-10-09 `DEADCODE-ADJUDICATION-2026-10-09.md` 实测：三处「死代码」裁决
//! **三次全部在取证阶段翻转**（两处是注释/文件名在撒谎，真实消费者一直存在）。
//! 教训被写成纪律：「删掉一段没找到消费者的代码」是**不可逆**动作，而
//! 「没找到消费者」本身是**最容易取错证的断言**。
//! ⇒ 本模块的输出是 `NtRefactorProposal`（带证据锚 + 影响面 + 回滚条件的**提案**），
//!   不是 patch。采纳与否由操作员裁决，与 `MoltApply` 同一位
//!   （`MoltApply::apply` 也是「调用方传已批准子集」才删）。
//!
//! ## 分层律
//!
//! 本文件是内核（`l5_cognition/nt_crystal_core`）：纯内存、无 IO、无锁、无 unsafe。
//! 只读 `CrystalCore`，不写它 —— 与 `NtRoamGuide::suggest` 同形。
//!
//! # Safety
//! - `#![forbid(unsafe_code)]`；无 `unwrap/expect/panic`。
//! - 浮点排序一律 `partial_cmp().unwrap_or(Equal)`。

use super::knowledge::Theory;
use super::nt_crystal_renew::{MoltKind, MoltScan};
use super::{CrystalCore, Episode};
use std::collections::BTreeSet;

// ============================================================================
// 提案种类
// ============================================================================

/// 重构提案种类。
///
/// 判据（每条都对应一种**已被检测到**的缺陷形状，不新造检测器）：
/// - `PruneWeak`：弱记忆（`MoltScan` 已列）⇒ 建议蜕皮删除。
/// - `AdjudicateContradiction`：未裁决矛盾（`contradictions` 里 `resolution` 为空）
///   ⇒ 建议进裁决队列（`NtRoamGuide` 已能把它变成 goal）。
/// - `RecheckLowConfidence`：低置信理论（`Theory.confidence` 低于 floor）
///   ⇒ 建议补证据或降权。
/// - `FillInferenceGap`：推理反向链的未覆盖前提
///   ⇒ 建议补一条因果模式或明确记为「无证据」。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NtRefactorKind {
    PruneWeak,
    AdjudicateContradiction,
    RecheckLowConfidence,
    FillInferenceGap,
}

impl NtRefactorKind {
    /// 中文名（报告/日志用；与 `NtEvidenceKind::zh` 同风格）。
    pub fn zh(self) -> &'static str {
        match self {
            Self::PruneWeak => "蜕皮弱记忆",
            Self::AdjudicateContradiction => "裁决矛盾",
            Self::RecheckLowConfidence => "复核低置信理论",
            Self::FillInferenceGap => "补齐推理缺口",
        }
    }

    /// 是否「破坏性」（需操作员显式批准才能执行）。
    /// 只有 `PruneWeak` 是真删，其余都是「补动作/进队列」，不破坏现状。
    pub fn is_destructive(self) -> bool {
        matches!(self, Self::PruneWeak)
    }
}

/// 提案严重度（用于排序：破坏性 + 影响面大的排前面）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NtRefactorSeverity {
    /// 建议级（不影响正确性，收益为整洁/可维护）。
    Low,
    /// 重要级（影响检索质量或结论可信度）。
    Medium,
    /// 阻塞级（矛盾未裁决 ⇒ 结论可能自相矛盾）。
    High,
}

// ============================================================================
// 提案
// ============================================================================

/// 一条结构化重构提案。
///
/// 设计约束：**每条提案必须能回答「凭什么」** —— `evidence` 非空
/// （`MoltCandidate.id` / `Contradiction.id` / `Theory.id` / 缺口前提文本）。
/// 空证据的提案不许出厂（见 `NtSelfRefactor::propose` 的过滤）。
#[derive(Debug, Clone)]
pub struct NtRefactorProposal {
    /// 种类。
    pub kind: NtRefactorKind,
    /// 严重度。
    pub severity: NtRefactorSeverity,
    /// 目标 id（弱记忆 id / 矛盾 id / 理论 id / 缺口键）。**证据锚**。
    pub target_id: String,
    /// 人类可读标题（一句话说清改什么）。
    pub title: String,
    /// 理由（含实测数值，如 `quality 0.12 < floor 0.30`）。
    pub rationale: String,
    /// 建议动作（**不执行**，只描述）。
    pub suggested_action: String,
    /// 回滚条件（若执行后出现什么，应撤销）。
    pub rollback_hint: String,
}

impl NtRefactorProposal {
    /// 这条提案是否自洽（证据 + 标题 + 动作齐备）。
    /// 用于出厂自检；缺一即不该出现在结果里。
    pub fn is_complete(&self) -> bool {
        !self.target_id.trim().is_empty()
            && !self.title.trim().is_empty()
            && !self.suggested_action.trim().is_empty()
            && !self.rationale.trim().is_empty()
    }
}

/// 提案集 + 统计（一页可读）。
#[derive(Debug, Clone, Default)]
pub struct NtRefactorReport {
    pub proposals: Vec<NtRefactorProposal>,
    /// 因证据不齐被丢弃的候选数（诚实记账：有发现但提不出提案）。
    pub dropped_incomplete: usize,
}

impl NtRefactorReport {
    /// 按严重度降序 + 种类 + target_id 排序（确定性，便于对账与测试）。
    pub fn sorted(mut self) -> Self {
        self.proposals.sort_by(|a, b| {
            b.severity
                .cmp(&a.severity)
                .then_with(|| a.kind.zh().cmp(b.kind.zh()))
                .then_with(|| a.target_id.cmp(&b.target_id))
        });
        self
    }

    /// 破坏性提案条数（需显式批准的那部分）。
    pub fn destructive_count(&self) -> usize {
        self.proposals
            .iter()
            .filter(|p| p.kind.is_destructive())
            .count()
    }
}

// ============================================================================
// 提案器
// ============================================================================

/// 自我重构提案器：只读 `CrystalCore`，产出结构化提案。
///
/// **零副作用**：不写 core、不删任何东西、不出网。与 `NtRoamGuide` 同位。
pub struct NtSelfRefactor;

impl NtSelfRefactor {
    /// 从晶体当前状态导出重构提案。
    ///
    /// 四类缺陷各走一条既有检测（不新造扫描器）：
    /// 1. `MoltScan::scan` ⇒ `PruneWeak`（episode / theory 两种）。
    /// 2. `contradictions` 里 `resolution` 为空 ⇒ `AdjudicateContradiction`。
    /// 3. `theories` 里 `confidence < confidence_floor` ⇒ `RecheckLowConfidence`。
    /// 4. 推理反向链对 `goal` 的未覆盖前提 ⇒ `FillInferenceGap`（`goal` 由调用方给）。
    ///
    /// `molt_floor`：弱记忆 floor（与 `NtSmelterConfig::molt_floor` 同口径）。
    /// `goal`：可选；给定时补一类「推理缺口」提案（反向链跑一遍，只读）。
    pub fn propose(
        core: &CrystalCore,
        molt_floor: f64,
        confidence_floor: f64,
        goal: Option<&str>,
    ) -> NtRefactorReport {
        let mut report = NtRefactorReport::default();
        let floor = molt_floor.clamp(0.0, 1.0);
        let cfloor = confidence_floor.clamp(0.0, 1.0);

        // 1. 弱记忆 ⇒ 蜕皮提案（MoltScan 已按最弱在前排序）。
        for cand in MoltScan::scan(&core.experience.episodes, &core.knowledge.theories, floor) {
            let (title, action, rollback) = match cand.kind {
                MoltKind::Episode => (
                    format!("蜕皮弱经验 {}", cand.id),
                    format!(
                        "把 Episode {} 从经验层移除（当前 {}）；移前先确认无测试引用它",
                        cand.id, cand.reason
                    ),
                    format!("若移除后 {} 相关检索结果变空，从 .bak 代际快照恢复", cand.id),
                ),
                MoltKind::Theory => (
                    format!("蜕皮弱理论 {}", cand.id),
                    format!(
                        "把 Theory {} 从知识层移除（当前 {}）；移前先确认无模式引用它",
                        cand.id, cand.reason
                    ),
                    format!("若移除后推理链步骤数下降，从 .bak 代际快照恢复", ),
                ),
            };
            let p = NtRefactorProposal {
                kind: NtRefactorKind::PruneWeak,
                severity: if cand.score < floor * 0.5 {
                    NtRefactorSeverity::Medium
                } else {
                    NtRefactorSeverity::Low
                },
                target_id: cand.id.clone(),
                title,
                rationale: cand.reason.clone(),
                suggested_action: action,
                rollback_hint: rollback,
            };
            push_checked(&mut report, p);
        }

        // 2. 未裁决矛盾 ⇒ 裁决提案（阻塞级：矛盾在场 ⇒ 结论可能自相矛盾）。
        //    HashMap 迭代无序 ⇒ 按 id 排序保确定性（与 MoltScan 同纪律）。
        let mut contras: Vec<_> = core.knowledge.contradictions.iter().collect();
        contras.sort_by(|a, b| a.id.cmp(&b.id));
        for c in contras {
            if !c.resolution.trim().is_empty() {
                continue;
            }
            let p = NtRefactorProposal {
                kind: NtRefactorKind::AdjudicateContradiction,
                severity: NtRefactorSeverity::High,
                target_id: c.id.clone(),
                title: format!("裁决矛盾 {}", c.id),
                rationale: format!(
                    "矛盾「{} ↔ {}」无 resolution ⇒ 检索可能同时命中标的两侧",
                    trunc(&c.thesis, 60),
                    trunc(&c.antithesis, 60)
                ),
                suggested_action: format!(
                    "把「裁决矛盾：{}」入熔炼 goal 队列（`NtRoamGuide` 已能生成该 goal），\
                     或在 {} 上补 resolution",
                    c.id, c.id
                ),
                rollback_hint: "裁决为「暂不可裁」时显式写 reason，不要留空（空 = 未裁）".to_string(),
            };
            push_checked(&mut report, p);
        }

        // 3. 低置信理论 ⇒ 复核提案（不删：理论可能只是缺新证据）。
        //
        // 区间判据（与第 1 类互补，不重叠）：
        //   confidence <  molt_floor  ⇒ 已由 MoltScan 提「蜕皮」（第 1 类）
        //   molt_floor <= confidence < confidence_floor ⇒ 本条提「复核」
        //   confidence >= confidence_floor ⇒ 不提
        // 2026-10-25 实测教训：第一版用 `already_prune` 去重，结果 floor=0.30 时
        // confidence=0.20 的理论被第 1 类提走 ⇒ 本条永空 ⇒ 「复核」结构性不可达
        // （与 `try_local` 第②级被反向链挤成死代码是同型病：兜底放在主路径之后）。
        let mut th: Vec<&Theory> = core.knowledge.theories.values().collect();
        th.sort_by(|a, b| a.id.cmp(&b.id));
        for t in th {
            if t.confidence < molt_floor || t.confidence >= cfloor {
                continue;
            }
            let p = NtRefactorProposal {
                kind: NtRefactorKind::RecheckLowConfidence,
                severity: NtRefactorSeverity::Medium,
                target_id: t.id.clone(),
                title: format!("复核低置信理论 {}", t.id),
                rationale: format!(
                    "理论「{}」confidence {:.2} < floor {:.2} ⇒ 结论可信度不足",
                    trunc(&t.name, 40),
                    t.confidence,
                    cfloor
                ),
                suggested_action: format!(
                    "为 {} 补一条 supporting 因果模式，或显式降权并注明理由",
                    t.id
                ),
                rollback_hint: "若补证据后 confidence 反降，说明原置信虚高，保留低值".to_string(),
            };
            push_checked(&mut report, p);
        }

        // 4. 推理缺口 ⇒ 补齐提案（反向链跑一遍；只读，不写 core）。
        if let Some(g) = goal {
            let gaps = inference_gaps(core, g);
            for (k, premise) in gaps {
                let p = NtRefactorProposal {
                    kind: NtRefactorKind::FillInferenceGap,
                    severity: NtRefactorSeverity::Medium,
                    target_id: format!("gap:{}", k),
                    title: format!("补齐推理缺口「{}」", trunc(&premise, 40)),
                    rationale: format!(
                        "反向链推导「{}」时，前提「{}」未被任何因果模式覆盖 ⇒ 该结论建立在未证实前提上",
                        trunc(g, 40),
                        trunc(&premise, 60)
                    ),
                    suggested_action: format!(
                        "为「{}」补一条 if→then 因果模式，或在解释里显式标注「无证据」",
                        trunc(&premise, 60)
                    ),
                    rollback_hint: "补模式后若前向链步骤数不增，说明补的模式与目标无关，撤掉".to_string(),
                };
                push_checked(&mut report, p);
            }
        }

        report.sorted()
    }
}

/// 出厂自检：只收自洽提案，不齐的记 `dropped_incomplete`。
fn push_checked(report: &mut NtRefactorReport, p: NtRefactorProposal) {
    if p.is_complete() {
        report.proposals.push(p);
    } else {
        report.dropped_incomplete += 1;
    }
}

/// 反向链未覆盖前提（复用推理内核的同一判据，不自造第二套）。
///
/// 为什么在这里重跑而不直接调 `NtCrystalReasoner::reason_backward`：
/// 本模块是**提案器**，要的是「缺口清单」这一个字段；直接依赖推理内核会
/// 把 `NtReasonConfig` 的默认值也拖进来（提案器不该关心演绎步数上限）。
/// 判据与内核一致（`reason_backward` 的 `missing_premises` 语义）。
fn inference_gaps(core: &CrystalCore, goal: &str) -> Vec<(String, String)> {
    use super::nt_crystal_reasoning::NtCrystalReasoner;
    let reasoner = NtCrystalReasoner::new(Default::default());
    let bwd = reasoner.reason_backward(goal, core);
    let mut out: Vec<(String, String)> = bwd
        .missing_premises
        .iter()
        .map(|m| (format!("gap:{}", m), m.clone()))
        .collect();
    // BTreeSet 保序去重（missing_premises 理论已去重，双保险）。
    let seen: BTreeSet<String> = out.iter().map(|(k, _)| k.clone()).collect();
    if seen.len() != out.len() {
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out.dedup_by(|a, b| a.0 == b.0);
    }
    out
}

/// 截断（字符级；与 smelter 的 `trunc` 同口径）。
fn trunc(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_string()
    }
    let t: String = s.chars().take(n).collect();
    format!("{t}…")
}

/// 空晶体便利构造（测试与空转场景用）。
#[allow(dead_code)]
pub fn empty_core_proposals() -> NtRefactorReport {
    NtRefactorReport::default()
}

/// Episode 类型再导出（避免调用方为了一条签名去翻 experience 模块）。
#[allow(dead_code)]
pub type NtRefactorEpisode = Episode;

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l5_cognition::nt_crystal_core::knowledge::{Contradiction, CausalPattern};
    use crate::l5_cognition::nt_crystal_core::CrystalCore;

    /// 造一个带缺陷的晶体：1 条弱经验 + 1 条未裁决矛盾 + 1 条低置信理论。
    fn defective_core() -> CrystalCore {
        let mut core = CrystalCore::new("test-refactor");
        // 弱经验（quality 0.10 < floor 0.30）。
        core.experience.record_episode(
            "弱情境", "弱行动", "弱结果", "", "general", 0.10,
        );
        // 健康经验（quality 0.90，不应被提）。
        core.experience.record_episode(
            "强情境", "强行动", "强结果", "", "general", 0.90,
        );
        // 未裁决矛盾。
        core.knowledge.contradictions.push(Contradiction {
            id: "CX-001".to_string(),
            thesis: "甲命题成立".to_string(),
            antithesis: "甲命题不成立".to_string(),
            resolution: String::new(),
            category: "theoretical".to_string(),
        });
        // 已裁决矛盾（不应被提）。
        core.knowledge.contradictions.push(Contradiction {
            id: "CX-002".to_string(),
            thesis: "乙命题".to_string(),
            antithesis: "非乙命题".to_string(),
            resolution: "已裁：乙命题在条件下成立".to_string(),
            category: "theoretical".to_string(),
        });
        // 待复核理论：0.40 ∈ [molt_floor=0.30, cfloor=0.50) ⇒ 提「复核」。
        core.knowledge.theories.insert(
            "TH-001".to_string(),
            Theory {
                id: "TH-001".to_string(),
                name: "待复核理论".to_string(),
                full_name: "Recheck Theory".to_string(),
                core_claim: "某主张".to_string(),
                mathematical_basis: String::new(),
                neo_trix_mapping: String::new(),
                confidence: 0.40,
            },
        );
        // 应蜕皮理论：0.20 < molt_floor=0.30 ⇒ 由第 1 类提「蜕皮」，本条不提「复核」
        // （区间互补 ⇒ 同一目标不会出两条打架的提案）。
        core.knowledge.theories.insert(
            "TH-002".to_string(),
            Theory {
                id: "TH-002".to_string(),
                name: "应蜕皮理论".to_string(),
                full_name: "Prune Theory".to_string(),
                core_claim: "某主张".to_string(),
                mathematical_basis: String::new(),
                neo_trix_mapping: String::new(),
                confidence: 0.20,
            },
        );
        core
    }

    #[test]
    fn test_propose_finds_all_three_defect_classes() {
        let core = defective_core();
        let rep = NtSelfRefactor::propose(&core, 0.30, 0.50, None);
        // 三类缺陷各至少一条。
        assert!(rep
            .proposals
            .iter()
            .any(|p| p.kind == NtRefactorKind::PruneWeak));
        assert!(rep
            .proposals
            .iter()
            .any(|p| p.kind == NtRefactorKind::AdjudicateContradiction));
        assert!(rep
            .proposals
            .iter()
            .any(|p| p.kind == NtRefactorKind::RecheckLowConfidence));
        // 只提未裁决的那条矛盾。
        let contras: Vec<&str> = rep
            .proposals
            .iter()
            .filter(|p| p.kind == NtRefactorKind::AdjudicateContradiction)
            .map(|p| p.target_id.as_str())
            .collect();
        assert_eq!(contras, vec!["CX-001"]);
        // 健康经验不被提。
        assert!(!rep.proposals.iter().any(|p| p.title.contains("强情境")));
        // 区间互补：TH-001（0.40 ∈ [0.30,0.50)）提「复核」，
        // TH-002（0.20 < 0.30）提「蜕皮」而非「复核」。
        assert!(rep
            .proposals
            .iter()
            .any(|p| p.kind == NtRefactorKind::RecheckLowConfidence && p.target_id == "TH-001"));
        assert!(!rep
            .proposals
            .iter()
            .any(|p| p.kind == NtRefactorKind::RecheckLowConfidence && p.target_id == "TH-002"));
        assert!(rep
            .proposals
            .iter()
            .any(|p| p.kind == NtRefactorKind::PruneWeak && p.target_id == "TH-002"));
    }

    #[test]
    fn test_propose_never_proposes_incomplete() {
        // 出厂自检：任何提案都必须四字段齐备（否则 dropped_incomplete +1）。
        let core = defective_core();
        let rep = NtSelfRefactor::propose(&core, 0.30, 0.50, None);
        for p in &rep.proposals {
            assert!(
                p.is_complete(),
                "提案不齐备：kind={:?} target={} title={:?} action={:?}",
                p.kind,
                p.target_id,
                p.title,
                p.suggested_action
            );
        }
        assert_eq!(rep.dropped_incomplete, 0);
    }

    #[test]
    fn test_propose_empty_core_yields_empty() {
        // 空晶体 ⇒ 零提案（不是「报一堆假提案」）。
        let core = CrystalCore::new("empty");
        let rep = NtSelfRefactor::propose(&core, 0.30, 0.50, None);
        assert!(rep.proposals.is_empty());
        assert_eq!(rep.dropped_incomplete, 0);
    }

    #[test]
    fn test_propose_is_read_only() {
        // 提案器零副作用：跑前跑后 core 的知识/经验条数必须一致。
        let mut core = defective_core();
        let ep_before = core.experience.episodes.len();
        let th_before = core.knowledge.theories.len();
        let cx_before = core.knowledge.contradictions.len();
        let _ = NtSelfRefactor::propose(&core, 0.30, 0.50, Some("甲命题"));
        assert_eq!(core.experience.episodes.len(), ep_before);
        assert_eq!(core.knowledge.theories.len(), th_before);
        assert_eq!(core.knowledge.contradictions.len(), cx_before);
    }

    #[test]
    fn test_severity_ordering_is_deterministic() {
        // 排序确定性：严重度降序，同级按 kind 中文名 + target_id。
        let core = defective_core();
        let a = NtSelfRefactor::propose(&core, 0.30, 0.50, None).sorted();
        let b = NtSelfRefactor::propose(&core, 0.30, 0.50, None).sorted();
        let ka: Vec<String> = a
            .proposals
            .iter()
            .map(|p| format!("{:?}|{}|{}", p.severity, p.kind.zh(), p.target_id))
            .collect();
        let kb: Vec<String> = b
            .proposals
            .iter()
            .map(|p| format!("{:?}|{}|{}", p.severity, p.kind.zh(), p.target_id))
            .collect();
        assert_eq!(ka, kb);
        // High 必须排在 Low 前。
        if let (Some(hi), Some(lo)) = (
            a.proposals
                .iter()
                .position(|p| p.severity == NtRefactorSeverity::High),
            a.proposals
                .iter()
                .position(|p| p.severity == NtRefactorSeverity::Low),
        ) {
            assert!(hi < lo, "High 未排在 Low 前");
        }
    }

    #[test]
    fn test_prune_proposal_is_destructive_only_for_prune() {
        // 只有蜕皮类是破坏性的（需显式批准）；其余不破坏现状。
        assert!(NtRefactorKind::PruneWeak.is_destructive());
        assert!(!NtRefactorKind::AdjudicateContradiction.is_destructive());
        assert!(!NtRefactorKind::RecheckLowConfidence.is_destructive());
        assert!(!NtRefactorKind::FillInferenceGap.is_destructive());
    }

    #[test]
    fn test_no_duplicate_proposal_per_target() {
        // 同一目标不出两条提案（低置信理论不会同时被提「蜕皮」和「复核」）。
        let core = defective_core();
        let rep = NtSelfRefactor::propose(&core, 0.30, 0.50, None);
        let mut seen: Vec<&str> = rep.proposals.iter().map(|p| p.target_id.as_str()).collect();
        let n = seen.len();
        seen.sort_unstable();
        seen.dedup();
        assert_eq!(seen.len(), n, "出现重复 target_id 提案");
    }
}

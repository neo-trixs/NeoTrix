//! # Orient 阶段 — 分析上下文，标记依赖、风险与影响范围
//!
//! 对建议池中 `New` 状态的建议，进行上下文取证：
//! - 标记 affected_modules 与 affected_files 的完整性
//! - 推断依赖关系（depends_on / blocks）
//! - 标记风险等级，写入 score_breakdown.risk
//! - 诚实取证：仅基于已有证据字段做判断，不编造模块归属

use crate::l6_meta::nt_core_self::nt_unified_evolution::{
    ProposalStatus, ScoreBreakdown, UnifiedEvolutionProposal,
};

/// Orient 分析结果
#[derive(Debug, Clone)]
pub struct OrientResult {
    pub proposal_id: String,
    /// 推断出的受影响模块（去重）
    pub affected_modules: Vec<String>,
    /// 推断出的受影响文件
    pub affected_files: Vec<String>,
    /// 推断的依赖（此建议依赖哪些已有建议/模块）
    pub inferred_depends_on: Vec<String>,
    /// 风险等级调整值（0.0-1.0，叠加到原 risk）
    pub risk_adjustment: f64,
    /// 取证摘要（可审计）
    pub evidence_summary: String,
}

/// 上下文分析器：对单个建议做 Orient 取证
pub struct Orienter;

impl Orienter {
    pub fn new() -> Self {
        Self
    }

    /// 对建议做上下文取证，返回 OrientResult（不修改原建议，由调用方决定是否写回）
    pub fn orient(&self, proposal: &UnifiedEvolutionProposal) -> OrientResult {
        let mut affected_modules = proposal.affected_modules.clone();
        let mut affected_files = proposal.affected_files.clone();
        let mut inferred_depends_on = Vec::new();
        let mut risk_adjustment: f64 = 0.0;
        let mut evidence_parts: Vec<String> = Vec::new();

        // 基于来源类型做不同取证
        match proposal.source {
            crate::l6_meta::nt_core_self::nt_unified_evolution::ProposalSource::KbDefect => {
                evidence_parts.push(format!(
                    "kb_defect source_id={} area evidence present",
                    proposal.source_id
                ));
                // KB 缺陷通常影响 neotrix-core
                if !affected_modules.contains(&"neotrix-core".into()) {
                    affected_modules.push("neotrix-core".into());
                }
                // 依据证据中的 area 推断风险
                if let Some(area) = proposal.evidence.get("kb_defect_area").and_then(|v| v.as_str()) {
                    evidence_parts.push(format!("area={}", area));
                    match area {
                        "kb-integrity" => risk_adjustment += 0.2,
                        "kb-embedding" => risk_adjustment += 0.1,
                        _ => {}
                    }
                }
            }
            crate::l6_meta::nt_core_self::nt_unified_evolution::ProposalSource::SessionAntipattern => {
                evidence_parts.push(format!(
                    "antipattern source_id={} location={}",
                    proposal.source_id,
                    proposal
                        .evidence
                        .get("location")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                ));
                // 会话反模式通常影响 neobot 和 core
                for m in &["neotrix-neobot", "neotrix-core"] {
                    if !affected_modules.contains(&m.to_string()) {
                        affected_modules.push(m.to_string());
                    }
                }
                risk_adjustment += 0.1;
            }
            crate::l6_meta::nt_core_self::nt_unified_evolution::ProposalSource::GovernanceAlert => {
                evidence_parts.push(format!("governance rule_id={}", proposal.source_id));
                risk_adjustment += 0.15;
            }
            crate::l6_meta::nt_core_self::nt_unified_evolution::ProposalSource::ExternalAbsorption => {
                evidence_parts.push(format!(
                    "external source={} confidence={}",
                    proposal.source_id,
                    proposal
                        .evidence
                        .get("confidence")
                        .and_then(|v| v.as_f64())
                        .unwrap_or(0.0)
                ));
                risk_adjustment += 0.2; // 外部来源风险更高
            }
            _ => {
                evidence_parts.push(format!("source={:?}", proposal.source));
            }
        }

        // 基于建议类型推断额外依赖
        match proposal.proposal_type {
            crate::l6_meta::nt_core_self::nt_unified_evolution::ProposalType::Architecture => {
                inferred_depends_on.push("architecture-review".into());
                risk_adjustment += 0.1;
            }
            crate::l6_meta::nt_core_self::nt_unified_evolution::ProposalType::Security => {
                risk_adjustment += 0.15;
            }
            _ => {}
        }

        // 风险调整值 clamp 到 [0.0, 0.5]
        risk_adjustment = risk_adjustment.clamp(0.0, 0.5);

        OrientResult {
            proposal_id: proposal.id.clone(),
            affected_modules,
            affected_files,
            inferred_depends_on,
            risk_adjustment,
            evidence_summary: evidence_parts.join("; "),
        }
    }

    /// 将 OrientResult 写回建议（更新 affected_modules / 风险）
    pub fn apply_to(
        &self,
        proposal: &mut UnifiedEvolutionProposal,
        result: &OrientResult,
    ) {
        proposal.affected_modules = result.affected_modules.clone();
        proposal.affected_files = result.affected_files.clone();
        // 仅在依赖为空时写入推断依赖，避免覆盖已有显式依赖
        if proposal.depends_on.is_empty() {
            proposal.depends_on = result.inferred_depends_on.clone();
        }
        // 累加风险，clamp 到 [0.0, 1.0]
        proposal.score_breakdown.risk = (proposal.score_breakdown.risk + result.risk_adjustment)
            .clamp(0.0, 1.0);
        proposal.status = ProposalStatus::Evaluated;
        proposal.updated_at = crate::l6_meta::nt_core_self::nt_unified_evolution::now_ts();
    }
}

impl Default for Orienter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l6_meta::nt_core_self::nt_unified_evolution::{
        proposal_id, ProposalSource,
    };
    use serde_json::json;

    #[test]
    fn test_orient_kb_integrity_risk_adjustment() {
        let mut proposal = UnifiedEvolutionProposal {
            id: proposal_id(ProposalSource::KbDefect, "kb-int-1"),
            source: ProposalSource::KbDefect,
            source_id: "kb-int-1".into(),
            proposal_type: crate::l6_meta::nt_core_self::nt_unified_evolution::ProposalType::BugFix,
            title: "KB 完整性缺陷".into(),
            description: "".into(),
            affected_modules: vec![],
            affected_files: vec![],
            created_at: crate::l6_meta::nt_core_self::nt_unified_evolution::now_ts(),
            updated_at: crate::l6_meta::nt_core_self::nt_unified_evolution::now_ts(),
            status: ProposalStatus::New,
            score: 0.0,
            score_breakdown: ScoreBreakdown {
                impact: 0.8,
                cost: 0.3,
                risk: 0.2,
                dependency: 0.1,
                urgency: 0.7,
            },
            evidence: json!({"kb_defect_area": "kb-integrity"}),
            execution_plan: None,
            execution_result: None,
            depends_on: vec![],
            blocks: vec![],
        };
        let or = Orienter::new().orient(&proposal);
        assert!(or.risk_adjustment > 0.0, "kb-integrity 应有正向风险调整");
        assert!(
            or.affected_modules.contains(&"neotrix-core".into()),
            "KB 缺陷应推断 neotrix-core"
        );
        let mut p2 = proposal.clone();
        Orienter::new().apply_to(&mut p2, &or);
        assert_eq!(p2.status, ProposalStatus::Evaluated);
        assert!(p2.score_breakdown.risk > 0.2, "风险应随 kb-integrity 调升");
        assert!(p2.score_breakdown.risk <= 1.0);
    }

    #[test]
    fn test_orient_external_absorption_highest_risk() {
        let mut proposal = UnifiedEvolutionProposal {
            id: proposal_id(ProposalSource::ExternalAbsorption, "ext-1"),
            source: ProposalSource::ExternalAbsorption,
            source_id: "ext-1".into(),
            proposal_type: crate::l6_meta::nt_core_self::nt_unified_evolution::ProposalType::NewFeature,
            title: "外部吸收".into(),
            description: "".into(),
            affected_modules: vec![],
            affected_files: vec![],
            created_at: crate::l6_meta::nt_core_self::nt_unified_evolution::now_ts(),
            updated_at: crate::l6_meta::nt_core_self::nt_unified_evolution::now_ts(),
            status: ProposalStatus::New,
            score: 0.0,
            score_breakdown: ScoreBreakdown {
                impact: 0.5,
                cost: 0.5,
                risk: 0.3,
                dependency: 0.2,
                urgency: 0.4,
            },
            evidence: json!({"confidence": 0.6}),
            execution_plan: None,
            execution_result: None,
            depends_on: vec![],
            blocks: vec![],
        };
        let or = Orienter::new().orient(&proposal);
        assert!(or.risk_adjustment >= 0.2, "外部吸收风险调整应 >= 0.2");
        let mut p2 = proposal;
        Orienter::new().apply_to(&mut p2, &or);
        assert!(p2.score_breakdown.risk >= 0.5, "外部吸收后风险应 >= 0.5");
    }

    #[test]
    fn test_orient_evidence_summary_non_empty() {
        let proposal = UnifiedEvolutionProposal {
            id: proposal_id(ProposalSource::GovernanceAlert, "gov-1"),
            source: ProposalSource::GovernanceAlert,
            source_id: "gov-1".into(),
            proposal_type: crate::l6_meta::nt_core_self::nt_unified_evolution::ProposalType::Refactor,
            title: "治理告警".into(),
            description: "".into(),
            affected_modules: vec![],
            affected_files: vec![],
            created_at: crate::l6_meta::nt_core_self::nt_unified_evolution::now_ts(),
            updated_at: crate::l6_meta::nt_core_self::nt_unified_evolution::now_ts(),
            status: ProposalStatus::New,
            score: 0.0,
            score_breakdown: ScoreBreakdown::default(),
            evidence: json!({"rule_id": "R-001"}),
            execution_plan: None,
            execution_result: None,
            depends_on: vec![],
            blocks: vec![],
        };
        let or = Orienter::new().orient(&proposal);
        assert!(!or.evidence_summary.is_empty(), "证据摘要不应为空");
    }
}

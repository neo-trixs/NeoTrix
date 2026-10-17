//! # 进化建议来源适配器 (Evolution Source Adapters)
//!
//! 将各领域现有信号转换为统一的 `UnifiedEvolutionProposal`：
//! - KB 缺陷 (KbDefect) - evolution_analysis.rs
//! - 会话反模式 (AntipatternMatch) - session_log_antipattern.rs
//! - 技能建议 (SkillCandidate) - skill_evolution.rs
//! - UI 模式 (SurfacePattern) - nt_ui_patterns.rs
//! - 治理告警 (GovernanceReport / AiSmell) - nt_governance.rs
//!
//! 每个适配器负责：
//! 1. 读取源数据
//! 2. 转换为 UnifiedEvolutionProposal
//! 3. 计算初始 ScoreBreakdown（基于该领域的域知识）
//! 4. 返回可提交到 EvolutionProposalPool 的建议

// 来源信号真身位置：`nt_governance` / `nt_ui_patterns` 在 `neotrix-neobot` crate
// （core 依赖 neobot，见 neotrix-core/Cargo.toml [dependencies]；同层先例：
// `nt_provenance.rs` 引 `neotrix_neobot::nt_determinism`）。
use crate::l6_meta::nt_core_self::nt_unified_evolution::*;

// ============================================================================
// 1. KB 缺陷适配器 (KbDefect -> UnifiedEvolutionProposal)
// ============================================================================

/// 将 KB 健康检查缺陷转换为进化建议
pub fn adapt_kb_defect(defect: &crate::l6_meta::nt_core_self::evolution_analysis::KbDefect) -> UnifiedEvolutionProposal {
    let (proposal_type, score_breakdown) = classify_kb_defect(defect);
    
    UnifiedEvolutionProposal {
        id: proposal_id(ProposalSource::KbDefect, &format!("{}-{}", defect.area, defect.title)),
        source: ProposalSource::KbDefect,
        source_id: format!("{}-{}", defect.area, defect.title),
        proposal_type,
        title: defect.title.clone(),
        description: defect.detail.clone(),
        affected_modules: vec!["neotrix-core".into()],
        affected_files: vec![],
        created_at: now_ts(),
        updated_at: now_ts(),
        status: ProposalStatus::New,
        score: 0.0, // 将在评估引擎中计算
        score_breakdown,
        evidence: serde_json::json!({
            "kb_defect_priority": defect.priority,
            "kb_defect_severity": defect.severity,
            "kb_defect_area": defect.area,
        }),
        execution_plan: None,
        execution_result: None,
        depends_on: vec![],
        blocks: vec![],
    }
}

/// 根据 KB 缺陷的优先级和区域确定建议类型和初始评分
fn classify_kb_defect(defect: &crate::l6_meta::nt_core_self::evolution_analysis::KbDefect) -> (ProposalType, ScoreBreakdown) {
    match defect.priority.as_str() {
        "P0" => {
            // P0 = 生命威胁级，必须立即处理
            let (ptype, impact, cost, risk) = match defect.area.as_str() {
                "kb-content" => (ProposalType::BugFix, 0.9, 0.3, 0.2),
                "kb-integrity" => (ProposalType::BugFix, 0.95, 0.4, 0.3),
                "kb-embedding" => (ProposalType::Performance, 0.85, 0.4, 0.2),
                _ => (ProposalType::BugFix, 0.8, 0.3, 0.2),
            };
            (
                ptype,
                ScoreBreakdown {
                    impact,
                    cost,
                    risk,
                    dependency: 0.3,
                    urgency: 0.95,
                },
            )
        }
        "P1" => {
            let (ptype, impact, cost, risk) = match defect.area.as_str() {
                "kb-content" => (ProposalType::BugFix, 0.7, 0.3, 0.1),
                "kb-integrity" => (ProposalType::Refactor, 0.8, 0.4, 0.3),
                "kb-dedup" => (ProposalType::Refactor, 0.6, 0.3, 0.1),
                "kb-schema" => (ProposalType::Refactor, 0.7, 0.3, 0.2),
                "kb-connectivity" => (ProposalType::Refactor, 0.7, 0.4, 0.3),
                "kb-crawl" => (ProposalType::Performance, 0.5, 0.2, 0.1),
                _ => (ProposalType::BugFix, 0.6, 0.3, 0.1),
            };
            (
                ptype,
                ScoreBreakdown {
                    impact,
                    cost,
                    risk,
                    dependency: 0.2,
                    urgency: 0.7,
                },
            )
        }
        "P2" => {
            let (ptype, impact, cost, risk) = match defect.area.as_str() {
                "kb-content-paper" => (ProposalType::Performance, 0.4, 0.3, 0.1),
                "kb-content" => (ProposalType::Documentation, 0.3, 0.2, 0.0),
                "kb-housekeeping" => (ProposalType::Documentation, 0.3, 0.1, 0.0),
                "kb-legacy" => (ProposalType::Refactor, 0.5, 0.4, 0.3),
                _ => (ProposalType::Documentation, 0.3, 0.2, 0.0),
            };
            (
                ptype,
                ScoreBreakdown {
                    impact,
                    cost,
                    risk,
                    dependency: 0.1,
                    urgency: 0.4,
                },
            )
        }
        _ => (
            ProposalType::Documentation,
            ScoreBreakdown {
                impact: 0.3,
                cost: 0.3,
                risk: 0.1,
                dependency: 0.0,
                urgency: 0.2,
            },
        ),
    }
}

// ============================================================================
// 2. 会话反模式适配器 (AntipatternMatch -> UnifiedEvolutionProposal)
// ============================================================================

/// 将会话反模式匹配转换为进化建议
pub fn adapt_antipattern_match(
    match_: &crate::l6_meta::nt_core_self::session_log_antipattern::AntipatternMatch,
    pattern: &crate::l6_meta::nt_core_self::session_log_antipattern::Antipattern,
) -> UnifiedEvolutionProposal {
    let (proposal_type, score_breakdown) = classify_antipattern(pattern);
    
    UnifiedEvolutionProposal {
        id: proposal_id(ProposalSource::SessionAntipattern, &format!("{}-{}", pattern.id, match_.location)),
        source: ProposalSource::SessionAntipattern,
        source_id: format!("{}-{}", pattern.id, match_.location),
        proposal_type,
        title: format!("会话反模式：{}", pattern.name),
        description: format!("会话中检测到反模式：{}。位置：{}。证据：{}", pattern.description, match_.location, match_.evidence),
        affected_modules: vec!["neotrix-neobot".into(), "neotrix-core".into()],
        affected_files: vec![],
        created_at: now_ts(),
        updated_at: now_ts(),
        status: ProposalStatus::New,
        score: 0.0,
        score_breakdown,
        evidence: serde_json::json!({
            "antipattern_id": pattern.id,
            "antipattern_name": pattern.name,
            "location": match_.location,
            "evidence": match_.evidence,
        }),
        execution_plan: None,
        execution_result: None,
        depends_on: vec![],
        blocks: vec![],
    }
}

/// 根据反模式类型确定建议类型和评分
fn classify_antipattern(pattern: &crate::l6_meta::nt_core_self::session_log_antipattern::Antipattern) -> (ProposalType, ScoreBreakdown) {
    match pattern.id {
        1 => ( // context_overflow
            ProposalType::Performance,
            ScoreBreakdown {
                impact: 0.8,
                cost: 0.4,
                risk: 0.2,
                dependency: 0.1,
                urgency: 0.8,
            },
        ),
        2 => ( // repeated_prompt
            ProposalType::Refactor,
            ScoreBreakdown {
                impact: 0.6,
                cost: 0.3,
                risk: 0.1,
                dependency: 0.0,
                urgency: 0.5,
            },
        ),
        3 => ( // dead_planning
            ProposalType::Refactor,
            ScoreBreakdown {
                impact: 0.5,
                cost: 0.3,
                risk: 0.1,
                dependency: 0.0,
                urgency: 0.4,
            },
        ),
        4 => ( // unchecked_error
            ProposalType::BugFix,
            ScoreBreakdown {
                impact: 0.9,
                cost: 0.4,
                risk: 0.3,
                dependency: 0.2,
                urgency: 0.9,
            },
        ),
        5 => ( // silent_failure
            ProposalType::BugFix,
            ScoreBreakdown {
                impact: 0.95,
                cost: 0.5,
                risk: 0.4,
                dependency: 0.3,
                urgency: 0.95,
            },
        ),
        6 => ( // scope_creep
            ProposalType::Refactor,
            ScoreBreakdown {
                impact: 0.4,
                cost: 0.3,
                risk: 0.1,
                dependency: 0.1,
                urgency: 0.3,
            },
        ),
        _ => (
            ProposalType::Documentation,
            ScoreBreakdown {
                impact: 0.3,
                cost: 0.2,
                risk: 0.1,
                dependency: 0.0,
                urgency: 0.1,
            },
        ),
    }
}

// ============================================================================
// 3. 技能建议适配器 (SkillCandidate -> UnifiedEvolutionProposal)
// ============================================================================

/// 将技能候选转换为进化建议
pub fn adapt_skill_candidate(
    candidate: &crate::l6_meta::coordination::skill_evolution::SkillCandidate,
) -> UnifiedEvolutionProposal {
    let score = if candidate.performance_history.is_empty() {
        0.3
    } else {
        let avg: f64 = candidate.performance_history.iter().sum::<f64>() / candidate.performance_history.len() as f64;
        avg
    };
    
    UnifiedEvolutionProposal {
        id: proposal_id(ProposalSource::SkillCandidate, &candidate.id),
        source: ProposalSource::SkillCandidate,
        source_id: candidate.id.clone(),
        proposal_type: ProposalType::NewFeature,
        title: candidate.name.clone(),
        description: candidate.description.clone(),
        affected_modules: vec!["neotrix-neobot".into()],
        affected_files: vec![],
        created_at: candidate.last_evaluated.map(|t| t as i64).unwrap_or_else(now_ts),
        updated_at: candidate.last_evaluated.map(|t| t as i64).unwrap_or_else(now_ts),
        status: match candidate.maturity {
            crate::l6_meta::coordination::skill_evolution::SkillMaturity::Candidate => ProposalStatus::New,
            crate::l6_meta::coordination::skill_evolution::SkillMaturity::Provisional => ProposalStatus::Evaluated,
            crate::l6_meta::coordination::skill_evolution::SkillMaturity::Trusted => ProposalStatus::Completed,
            crate::l6_meta::coordination::skill_evolution::SkillMaturity::Retired => ProposalStatus::Superseded,
        },
        score,
        score_breakdown: ScoreBreakdown {
            impact: score,
            cost: 0.3,
            risk: 0.2,
            dependency: 0.1,
            urgency: 0.5,
        },
        evidence: serde_json::json!({
            "skill_id": candidate.id,
            "skill_name": candidate.name,
            "evaluation_count": candidate.evaluation_count,
            "maturity": format!("{:?}", candidate.maturity),
            "tags": candidate.tags,
        }),
        execution_plan: None,
        execution_result: None,
        depends_on: vec![],
        blocks: vec![],
    }
}

// ============================================================================
// 4. UI 模式适配器 (SurfacePattern -> UnifiedEvolutionProposal)
// ============================================================================

/// 将 UI 模式分析结果转换为进化建议
pub fn adapt_ui_pattern(pattern: &neotrix_neobot::nt_ui_patterns::SurfacePattern) -> UnifiedEvolutionProposal {
    let override_rate = pattern.override_rate().unwrap_or(0.0);
    
    UnifiedEvolutionProposal {
        id: proposal_id(ProposalSource::UiPattern, &pattern.surface_id),
        source: ProposalSource::UiPattern,
        source_id: pattern.surface_id.clone(),
        proposal_type: ProposalType::Refactor,
        title: format!("UI 界面优化：{}", pattern.surface_id),
        description: format!(
            "UI 界面 {} 有 {} 次展示，{} 次用户覆盖操作，覆盖率 {:.1}%。建议优化该界面的交互设计。",
            pattern.surface_id,
            pattern.views,
            pattern.overrides,
            override_rate * 100.0,
        ),
        affected_modules: vec!["neotrix-neobot".into(), "neobot-frontend".into()],
        affected_files: vec![],
        created_at: now_ts(),
        updated_at: now_ts(),
        status: ProposalStatus::New,
        score: 0.0,
        score_breakdown: ScoreBreakdown {
            impact: override_rate.clamp(0.0, 1.0),
            cost: 0.4,
            risk: 0.1,
            dependency: 0.1,
            urgency: override_rate.clamp(0.0, 1.0),
        },
        evidence: serde_json::json!({
            "surface_id": pattern.surface_id,
            "views": pattern.views,
            "overrides": pattern.overrides,
            "override_rate": override_rate,
        }),
        execution_plan: None,
        execution_result: None,
        depends_on: vec![],
        blocks: vec![],
    }
}

// ============================================================================
// 5. 治理告警适配器 (GovernanceReport / AiSmell -> UnifiedEvolutionProposal)
// ============================================================================

/// 将治理审计结果转换为进化建议
pub fn adapt_governance_report(report: &neotrix_neobot::nt_governance::GovernanceReport) -> Vec<UnifiedEvolutionProposal> {
    report.rule_results.iter().filter(|r| !r.passed).map(|rule_result| {
        UnifiedEvolutionProposal {
            id: proposal_id(ProposalSource::GovernanceAlert, &format!("gov-{}", rule_result.rule_id)),
            source: ProposalSource::GovernanceAlert,
            source_id: format!("gov-{}", rule_result.rule_id),
            proposal_type: ProposalType::Refactor,
            title: format!("治理规则 #{}: {}", rule_result.rule_id, rule_result.detail),
            description: rule_result.detail.clone(),
            affected_modules: vec!["neotrix-neobot".into()],
            affected_files: vec![],
            created_at: now_ts(),
            updated_at: now_ts(),
            status: ProposalStatus::New,
            score: 0.0,
            score_breakdown: ScoreBreakdown {
                impact: 0.6,
                cost: 0.3,
                risk: 0.2,
                dependency: 0.1,
                urgency: 0.6,
            },
            evidence: serde_json::json!({
                "rule_id": rule_result.rule_id,
                "detail": rule_result.detail,
            }),
            execution_plan: None,
            execution_result: None,
            depends_on: vec![],
            blocks: vec![],
        }
    }).collect()
}

/// 将 AI smell 转换为进化建议
pub fn adapt_ai_smell(smell: &neotrix_neobot::nt_governance::AiSmell) -> UnifiedEvolutionProposal {
    UnifiedEvolutionProposal {
        id: proposal_id(ProposalSource::GovernanceAlert, &format!("ai-smell-{}-{}", smell.pattern_id, smell.matched)),
        source: ProposalSource::GovernanceAlert,
        source_id: format!("ai-smell-{}-{}", smell.pattern_id, smell.matched),
        proposal_type: ProposalType::Refactor,
        title: format!("AI 痕迹消除：{}", smell.pattern_id),
        description: format!("检测到机械式 AI 写作痕迹：{}。建议改写：{}。位置：第 {} 行。", smell.pattern_id, smell.suggestion, smell.line),
        affected_modules: vec!["neotrix-core".into(), "neotrix-neobot".into()],
        affected_files: vec![],
        created_at: now_ts(),
        updated_at: now_ts(),
        status: ProposalStatus::New,
        score: 0.0,
        score_breakdown: ScoreBreakdown {
            impact: 0.4,
            cost: 0.2,
            risk: 0.1,
            dependency: 0.0,
            urgency: 0.3,
        },
        evidence: serde_json::json!({
            "pattern_id": smell.pattern_id,
            "line": smell.line,
            "matched": smell.matched,
            "suggestion": smell.suggestion,
        }),
        execution_plan: None,
        execution_result: None,
        depends_on: vec![],
        blocks: vec![],
    }
}

// ============================================================================
// 6. 外部吸收适配器 (External Absorption -> UnifiedEvolutionProposal)
// ============================================================================

/// 将外部吸收源转换为进化建议
pub fn adapt_external_absorption(
    source_name: &str,
    description: &str,
    category: &str,
    confidence: f64,
) -> UnifiedEvolutionProposal {
    UnifiedEvolutionProposal {
        id: proposal_id(ProposalSource::ExternalAbsorption, source_name),
        source: ProposalSource::ExternalAbsorption,
        source_id: source_name.to_string(),
        proposal_type: ProposalType::NewFeature,
        title: format!("外部吸收：{}", source_name),
        description: description.to_string(),
        affected_modules: vec!["neotrix-core".into()],
        affected_files: vec![],
        created_at: now_ts(),
        updated_at: now_ts(),
        status: ProposalStatus::New,
        score: 0.0,
        score_breakdown: ScoreBreakdown {
            impact: confidence,
            cost: 0.5,
            risk: 0.3,
            dependency: 0.2,
            urgency: 0.4,
        },
        evidence: serde_json::json!({
            "source": source_name,
            "category": category,
            "confidence": confidence,
        }),
        execution_plan: None,
        execution_result: None,
        depends_on: vec![],
        blocks: vec![],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_kb_defect_adaptation() {
        use crate::l6_meta::nt_core_self::evolution_analysis::KbDefect;
        
        let defect = KbDefect {
            priority: "P0".into(),
            severity: 0.9,
            title: "空节点过多".into(),
            area: "kb-content".into(),
            detail: "100个节点内容为空".into(),
        };
        
        let proposal = adapt_kb_defect(&defect);
        assert_eq!(proposal.source, ProposalSource::KbDefect);
        assert_eq!(proposal.title, "空节点过多");
        assert_eq!(proposal.proposal_type, ProposalType::BugFix);
        assert!(proposal.score_breakdown.impact >= 0.8);
    }

    #[test]
    fn test_antipattern_adaptation() {
        use crate::l6_meta::nt_core_self::session_log_antipattern::{Antipattern, AntipatternMatch};
        
        let pattern = Antipattern {
            id: 4,
            name: "unchecked_error".into(),
            description: "生产路径使用 unwrap/expect 且无错误处理".into(),
            severity: 3,
        };
        let match_ = AntipatternMatch {
            pattern_id: 4,
            location: "api.rs:42".into(),
            evidence: "unwrap() 调用".into(),
        };
        
        let proposal = adapt_antipattern_match(&match_, &pattern);
        assert_eq!(proposal.source, ProposalSource::SessionAntipattern);
        assert_eq!(proposal.proposal_type, ProposalType::BugFix);
        assert!(proposal.score_breakdown.impact >= 0.9);
    }

    #[test]
    fn test_proposal_id_deterministic() {
        let id1 = proposal_id(ProposalSource::KbDefect, "test-1");
        let id2 = proposal_id(ProposalSource::KbDefect, "test-1");
        assert_eq!(id1, id2);
    }
}
//! 统一进化建议核心模型 — 与 neotrix-core 共享，避免循环依赖。
//!
//! 所有进化建议通过本模块类型，由 neotrix-core 执行具体逻辑，
//! neotrix-neobot 负责 CLI 暴露。

use serde::{Deserialize, Serialize};
use std::time::{SystemTime, UNIX_EPOCH};

/// 进化建议的唯一标识
pub type ProposalId = String;

/// 建议来源类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProposalSource {
    KbDefect,
    SessionAntipattern,
    SkillCandidate,
    UiPattern,
    GovernanceAlert,
    ExternalAbsorption,
    CodeScan,
    PerformanceProfile,
    Manual,
}

/// 建议类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProposalType {
    NewFeature,
    BugFix,
    Refactor,
    Performance,
    Architecture,
    Dependency,
    Documentation,
    TestCoverage,
    Security,
}

/// 建议状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProposalStatus {
    New,
    Evaluated,
    Queued,
    InProgress,
    Completed,
    Verified,
    Rejected,
    AutoRejected,
    Superseded,
}

/// 统一进化建议
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UnifiedEvolutionProposal {
    pub id: ProposalId,
    pub source: ProposalSource,
    pub source_id: String,
    pub proposal_type: ProposalType,
    pub title: String,
    pub description: String,
    pub affected_modules: Vec<String>,
    pub affected_files: Vec<String>,
    pub created_at: i64,
    pub updated_at: i64,
    pub status: ProposalStatus,
    pub score: f64,
    pub score_breakdown: ScoreBreakdown,
    pub evidence: serde_json::Value,
    pub execution_plan: Option<ExecutionPlan>,
    pub execution_result: Option<ExecutionResult>,
    pub depends_on: Vec<ProposalId>,
    pub blocks: Vec<ProposalId>,
}

/// 评分分解
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreBreakdown {
    pub impact: f64,
    pub cost: f64,
    pub risk: f64,
    pub dependency: f64,
    pub urgency: f64,
}

/// 执行计划
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionPlan {
    pub estimated_minutes: u32,
    pub required_skills: Vec<String>,
    pub automation_level: f64,
    pub rollback_plan: Option<String>,
    pub success_criteria: Vec<String>,
}

/// 执行结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExecutionResult {
    pub status: ExecutionResultStatus,
    pub started_at: i64,
    pub completed_at: Option<i64>,
    pub actual_minutes: Option<f64>,
    pub log_summary: String,
    pub verification_passed: Option<bool>,
    pub verification_details: Option<String>,
    pub error: Option<String>,
}

/// 执行结果状态
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ExecutionResultStatus {
    Pending,
    InProgress,
    Success,
    Failed,
    Skipped,
    RolledBack,
}

/// 生成唯一建议 ID
pub fn proposal_id(source: ProposalSource, source_id: &str) -> ProposalId {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut hasher = DefaultHasher::new();
    source_id.hash(&mut hasher);
    format!("{:?}-{:x}", source, hasher.finish())
}

/// 当前时间戳 (Unix 秒)
pub fn now_ts() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

/// 计算综合评分
pub fn compute_score(breakdown: &ScoreBreakdown, weights: &ScoreWeights) -> f64 {
    let impact_score = breakdown.impact * weights.impact_weight;
    let cost_score = (1.0 - breakdown.cost) * weights.cost_weight;
    let risk_score = (1.0 - breakdown.risk) * weights.risk_weight;
    let dep_score = (1.0 - breakdown.dependency) * weights.dependency_weight;
    let urgency_score = breakdown.urgency * weights.urgency_weight;
    let total_weight = weights.impact_weight + weights.cost_weight
        + weights.risk_weight + weights.dependency_weight + weights.urgency_weight;
    if total_weight <= 0.0 {
        return 0.0;
    }
    (impact_score + cost_score + risk_score + dep_score + urgency_score) / total_weight
}

/// 评分权重
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreWeights {
    pub impact_weight: f64,
    pub cost_weight: f64,
    pub risk_weight: f64,
    pub dependency_weight: f64,
    pub urgency_weight: f64,
}

impl Default for ScoreWeights {
    fn default() -> Self {
        Self {
            impact_weight: 0.30,
            cost_weight: 0.20,
            risk_weight: 0.20,
            dependency_weight: 0.15,
            urgency_weight: 0.15,
        }
    }
}

impl Default for ScoreBreakdown {
    fn default() -> Self {
        Self {
            impact: 0.0,
            cost: 0.0,
            risk: 0.0,
            dependency: 0.0,
            urgency: 0.0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_proposal_id_deterministic() {
        let id1 = proposal_id(ProposalSource::KbDefect, "defect-123");
        let id2 = proposal_id(ProposalSource::KbDefect, "defect-123");
        assert_eq!(id1, id2);
        assert_ne!(id1, proposal_id(ProposalSource::SkillCandidate, "defect-123"));
    }

    #[test]
    fn test_compute_score() {
        let breakdown = ScoreBreakdown {
            impact: 0.8,
            cost: 0.2,
            risk: 0.1,
            dependency: 0.0,
            urgency: 0.9,
        };
        let weights = ScoreWeights::default();
        let score = compute_score(&breakdown, &weights);
        assert!(score > 0.0 && score <= 1.0);
        assert!(score > 0.7);
    }
}
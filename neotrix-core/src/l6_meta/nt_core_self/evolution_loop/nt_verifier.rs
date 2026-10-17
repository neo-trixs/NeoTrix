//! # Verify 阶段 — 验证执行结果，计算净改进分数
//!
//! 整合自 `l6_meta/evolution/evolution_loop/verifier.rs`（系统 B）的可解释分解能力：
//! - `ScoreContribution`：per-check 对 net_score 的贡献（正 = 改进，负 = 回归）
//! - `ScoreBinGuard`：分数桶 guardrail，防止单一桶贡献过大掩盖其他问题（收紧层）
//!
//! 对比进化前后系统状态，产生 `VerificationResult`，并驱动反馈闭环更新来源信誉度与权重。

use crate::l6_meta::nt_core_self::nt_unified_evolution::ExecutionResult;

/// 系统状态快照（轻量），用于前后对比
#[derive(Debug, Clone, Default)]
pub struct SystemSnapshot {
    /// 能力模块总数
    pub capability_count: usize,
    /// 整体评分 (0-1)
    pub overall_score: f64,
    /// 单测通过率 (0-1)
    pub test_pass_rate: f64,
    /// 构建是否通过
    pub build_ok: bool,
    /// 元数据（可扩展）
    pub metadata: std::collections::HashMap<String, f64>,
}

/// 单个检查项对 net_score 的贡献（可解释 breakdown）。
/// 【源】Sentinel 的「每个 composite 发出 score breakdown + 触发的 ATT&CK 技术」。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ScoreContribution {
    /// 检查项名称
    pub check: String,
    /// 该检查项对 net_score 的贡献（正 = 改进，负 = 回归）
    pub delta: f64,
}

/// 分数桶 guardrail（收紧层，不放宽结果）。
/// 【源】PinSieve 的 score-bin guardrails —— 按分数桶设 guardrail，
/// 防止单一桶贡献过大而掩盖其他问题。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ScoreBinGuard {
    pub bins: Vec<ScoreBin>,
}

impl ScoreBinGuard {
    pub fn new(bins: Vec<ScoreBin>) -> Self {
        Self { bins }
    }

    /// 判定某贡献是否被 guardrail 截断，返回 (clamp 后值, 是否触发)。
    pub fn apply(&self, delta: f64) -> (f64, bool) {
        let abs = delta.abs();
        for bin in &self.bins {
            if abs >= bin.min && abs < bin.max {
                if abs > bin.max_contribution {
                    let clamped = bin.max_contribution.copysign(delta);
                    return (clamped, true);
                }
                return (delta, false);
            }
        }
        (delta, false)
    }
}

/// 单个分数桶
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ScoreBin {
    /// 桶下界（含）
    pub min: f64,
    /// 桶上界（不含）
    pub max: f64,
    /// 该桶内最大允许贡献（超过则截断）
    pub max_contribution: f64,
}

/// 验证结果
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct VerificationResult {
    /// 改进项描述
    pub improvements: Vec<String>,
    /// 回归项描述
    pub regressions: Vec<String>,
    /// 净改进分数
    pub net_score: f64,
    /// per-check 贡献明细
    #[serde(default)]
    pub score_breakdown: Vec<ScoreContribution>,
    /// guardrail 触发的检查项名称
    #[serde(default)]
    pub guardrail_triggers: Vec<String>,
}

/// 进化验证器
pub struct EvolutionVerifier {
    /// 最小改进阈值 — net_score 低于此值视为无改进
    pub min_improvement_threshold: f64,
    /// 分数桶 guardrail（可选，默认启用保守配置）
    pub score_bin_guard: Option<ScoreBinGuard>,
}

impl Default for EvolutionVerifier {
    fn default() -> Self {
        Self {
            min_improvement_threshold: 0.01,
            score_bin_guard: Some(ScoreBinGuard::new(vec![
                // 小贡献桶：|delta| < 0.1，最多贡献 0.05
                ScoreBin {
                    min: 0.0,
                    max: 0.1,
                    max_contribution: 0.05,
                },
                // 中贡献桶：0.1 <= |delta| < 0.3，最多贡献 0.15
                ScoreBin {
                    min: 0.1,
                    max: 0.3,
                    max_contribution: 0.15,
                },
                // 大贡献桶：|delta| >= 0.3，最多贡献 0.3
                ScoreBin {
                    min: 0.3,
                    max: f64::INFINITY,
                    max_contribution: 0.3,
                },
            ])),
        }
    }
}

impl EvolutionVerifier {
    pub fn new() -> Self {
        Self::default()
    }

    /// 验证一次执行：对比前后快照，计算 net_score 与 per-check 贡献
    pub fn verify(
        &self,
        before: &SystemSnapshot,
        after: &SystemSnapshot,
        check_name: &str,
        execution_result: &ExecutionResult,
    ) -> VerificationResult {
        let mut improvements = Vec::new();
        let mut regressions = Vec::new();
        let mut contributions = Vec::new();
        let mut guardrail_triggers = Vec::new();

        // 1. 整体分数变化作为主贡献
        let overall_delta = after.overall_score - before.overall_score;
        let (clamped_delta, triggered) = self
            .score_bin_guard
            .as_ref()
            .map(|g| g.apply(overall_delta))
            .unwrap_or((overall_delta, false));
        if triggered {
            guardrail_triggers.push(check_name.to_string());
        }
        contributions.push(ScoreContribution {
            check: format!("{}:overall", check_name),
            delta: clamped_delta,
        });

        // 2. 单测通过率变化
        let test_delta = after.test_pass_rate - before.test_pass_rate;
        let (clamped_test, triggered) = self
            .score_bin_guard
            .as_ref()
            .map(|g| g.apply(test_delta))
            .unwrap_or((test_delta, false));
        if triggered {
            guardrail_triggers.push(format!("{}:test_pass_rate", check_name));
        }
        contributions.push(ScoreContribution {
            check: format!("{}:test_pass_rate", check_name),
            delta: clamped_test,
        });

        // 3. 构建状态变化（bool -> f64）
        let build_delta = if after.build_ok && !before.build_ok {
            0.2 // 构建由失败转成功，给予正向贡献
        } else if !after.build_ok && before.build_ok {
            -0.3 // 构建由成功转失败，给予较大负向贡献
        } else {
            0.0
        };
        if build_delta != 0.0 {
            contributions.push(ScoreContribution {
                check: format!("{}:build_status", check_name),
                delta: build_delta,
            });
        }

        // 4. 能力模块数量变化
        let cap_delta = (after.capability_count as f64 - before.capability_count as f64) * 0.01;
        if cap_delta != 0.0 {
            contributions.push(ScoreContribution {
                check: format!("{}:capability_count", check_name),
                delta: cap_delta,
            });
        }

        // 5. 执行结果本身的贡献
        let exec_delta = if execution_result.verification_passed.unwrap_or(false) {
            0.1
        } else {
            -0.1
        };
        if exec_delta != 0.0 {
            contributions.push(ScoreContribution {
                check: format!("{}:execution", check_name),
                delta: exec_delta,
            });
        }

        // 6. 聚合 net_score
        let net_score: f64 = contributions.iter().map(|c| c.delta).sum();

        // 7. 分类改进/回归
        for c in &contributions {
            if c.delta > 0.0 {
                improvements.push(format!("{}: +{:.3}", c.check, c.delta));
            } else if c.delta < 0.0 {
                regressions.push(format!("{}: {:.3}", c.check, c.delta));
            }
        }

        VerificationResult {
            improvements,
            regressions,
            net_score,
            score_breakdown: contributions,
            guardrail_triggers,
        }
    }

    /// 判定 net_score 是否达到最小改进阈值
    pub fn is_improvement(&self, net_score: f64) -> bool {
        net_score >= self.min_improvement_threshold
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l6_meta::nt_core_self::nt_unified_evolution::now_ts;

    fn ok_execution() -> ExecutionResult {
        ExecutionResult {
            status: crate::l6_meta::nt_core_self::nt_unified_evolution::ExecutionResultStatus::Success,
            started_at: now_ts(),
            completed_at: Some(now_ts()),
            actual_minutes: Some(10.0),
            log_summary: "ok".into(),
            verification_passed: Some(true),
            verification_details: Some("pass".into()),
            error: None,
        }
    }

    fn fail_execution() -> ExecutionResult {
        ExecutionResult {
            status: crate::l6_meta::nt_core_self::nt_unified_evolution::ExecutionResultStatus::Failed,
            started_at: now_ts(),
            completed_at: Some(now_ts()),
            actual_minutes: Some(10.0),
            log_summary: "fail".into(),
            verification_passed: Some(false),
            verification_details: Some("fail".into()),
            error: Some("boom".into()),
        }
    }

    #[test]
    fn test_verifier_improvement_detected() {
        let verifier = EvolutionVerifier::new();
        let before = SystemSnapshot {
            capability_count: 10,
            overall_score: 0.6,
            test_pass_rate: 0.8,
            build_ok: true,
            metadata: Default::default(),
        };
        let after = SystemSnapshot {
            capability_count: 12,
            overall_score: 0.8,
            test_pass_rate: 0.9,
            build_ok: true,
            metadata: Default::default(),
        };
        let result = verifier.verify(&before, &after, "check-1", &ok_execution());
        assert!(verifier.is_improvement(result.net_score), "应检测到改进，net_score={:.3}", result.net_score);
        assert!(!result.improvements.is_empty(), "应有改进项");
        assert!(result.regressions.is_empty(), "不应有回归项");
    }

    #[test]
    fn test_verifier_regression_detected() {
        let verifier = EvolutionVerifier::new();
        let before = SystemSnapshot {
            capability_count: 10,
            overall_score: 0.8,
            test_pass_rate: 0.9,
            build_ok: true,
            metadata: Default::default(),
        };
        let after = SystemSnapshot {
            capability_count: 8,
            overall_score: 0.5,
            test_pass_rate: 0.6,
            build_ok: false,
            metadata: Default::default(),
        };
        let result = verifier.verify(&before, &after, "check-2", &fail_execution());
        assert!(!verifier.is_improvement(result.net_score), "应检测到回归，net_score={:.3}", result.net_score);
        assert!(!result.regressions.is_empty(), "应有回归项");
    }

    #[test]
    fn test_verifier_score_bin_guard_clamp() {
        // 构造一个极大的正向 delta，应被 guardrail 截断
        let verifier = EvolutionVerifier::new();
        let before = SystemSnapshot {
            capability_count: 0,
            overall_score: 0.0,
            test_pass_rate: 0.0,
            build_ok: false,
            metadata: Default::default(),
        };
        let after = SystemSnapshot {
            capability_count: 0,
            overall_score: 1.0, // 极大提升
            test_pass_rate: 1.0,
            build_ok: true,
            metadata: Default::default(),
        };
        let result = verifier.verify(&before, &after, "check-guard", &ok_execution());
        // guardrail 应该触发（overall delta=1.0 超过大贡献桶 max_contribution=0.3）
        assert!(
            !result.guardrail_triggers.is_empty(),
            "guardrail 应该触发截断极大贡献"
        );
        // net_score 不应等于原始 delta 之和（1.0+1.0+0.2+0.1=2.3），应被截断
        assert!(
            result.net_score < 1.0,
            "net_score 应被 guardrail 截断，实际 {:.3}",
            result.net_score
        );
    }

    #[test]
    fn test_verifier_empty_change_no_score() {
        let verifier = EvolutionVerifier::new();
        let snap = SystemSnapshot {
            capability_count: 5,
            overall_score: 0.7,
            test_pass_rate: 0.8,
            build_ok: true,
            metadata: Default::default(),
        };
        let result = verifier.verify(&snap, &snap, "check-noop", &ok_execution());
        // 无状态变化，只有 execution delta=0.1
        assert_eq!(result.net_score, 0.1);
        assert!(result.improvements.is_empty() || result.improvements.iter().all(|s| s.contains("execution")));
    }
}

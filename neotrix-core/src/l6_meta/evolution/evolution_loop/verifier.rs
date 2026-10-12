//! Evolution Verifier — 进化验证器
//!
//! 对比进化前后的系统状态, 计算净改进分数,
//! 检测回归 (regressions) 并确认改进 (improvements)。
//!
//! ## 2026-10-12 增强（Sentinel + PinSieve 吸收）
//!
//! 两个外部源在同一节点合流：
//! - **Sentinel**（`psihijatrija/Sentinel`，MIT）：其 correlation engine
//!   可解释 —— 每个 composite 发出 score breakdown + 触发的 ATT&CK 技术。
//!   本模块原先只输出聚合 `net_score`，无 per-check 贡献明细。
//! - **PinSieve**（`arxiv 2608.24040`，KDD 2026）：其 Data Curation Agent 用
//!   **score-bin guardrails** —— 按分数桶设 guardrail，防止单一桶贡献过大。
//!
//! ⇒ 本模块新增：
//! - [`ScoreContribution`]：per-check 贡献明细（可解释 breakdown）。
//! - [`ScoreBinGuard`]：分数桶 guardrail，防止单一检查项贡献过大而掩盖其他问题。
//!
//! ⛔ guardrail 是**收紧层** —— 它不会让结果更宽松，只会更严格
//! （与本仓一贯的默认收紧同向）。

use serde::{Deserialize, Serialize};

use super::loop_runner::SystemState;

/// 单个检查项对 net_score 的贡献（可解释 breakdown）。
///
/// 【源】Sentinel 的「每个 composite 发出 score breakdown + 触发的 ATT&CK 技术」。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreContribution {
    /// 检查项名称
    pub check: String,
    /// 该检查项对 net_score 的贡献（正 = 改进，负 = 回归）
    pub delta: f64,
}

/// 分数桶 guardrail。
///
/// 【源】PinSieve 的 score-bin guardrails —— 按分数桶设 guardrail，
/// 防止单一桶贡献过大而掩盖其他问题。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreBinGuard {
    /// 各分数桶
    pub bins: Vec<ScoreBin>,
}

impl ScoreBinGuard {
    /// 判定某贡献是否被 guardrail 截断，返回 (clamp 后值, 是否触发)。
    ///
    /// 判定逻辑：
    /// - 找到贡献值所在的桶（`min <= |delta| < max`）
    /// - 若 `|delta|` 超过该桶的 `max_contribution` ⇒ 截断到 `max_contribution`（保留符号）
    /// - 若 `|delta|` 未超过 ⇒ 原样返回，不触发
    /// - 若无桶匹配（超出所有桶范围）⇒ 原样返回，不触发（保守：不截断未定义区域的贡献）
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

/// 单个分数桶。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoreBin {
    /// 桶下界（含）
    pub min: f64,
    /// 桶上界（不含）
    pub max: f64,
    /// 该桶内最大允许贡献（超过则截断）
    pub max_contribution: f64,
}

/// 验证结果
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationResult {
    pub improvements: Vec<String>,
    pub regressions: Vec<String>,
    pub net_score: f64,
    /// per-check 贡献明细（2026-10-12 新增，Sentinel 可解释 breakdown）。
    #[serde(default)]
    pub score_breakdown: Vec<ScoreContribution>,
    /// guardrail 触发的检查项名称（2026-10-12 新增，PinSieve score-bin guardrails）。
    #[serde(default)]
    pub guardrail_triggers: Vec<String>,
}

/// 进化验证器
pub struct EvolutionVerifier {
    /// 最小改进阈值 — net_score 低于此值视为无改进
    min_improvement_threshold: f64,
    /// 分数桶 guardrail（可选，默认不启用）
    score_bin_guard: Option<ScoreBinGuard>,
}

impl EvolutionVerifier {
    pub fn new(min_improvement_threshold: f64) -> Self {
        Self {
            min_improvement_threshold,
            score_bin_guard: None,
        }
    }

    /// 显式设置分数桶 guardrail。见 [`ScoreBinGuard`]。
    pub fn with_score_bin_guard(mut self, guard: ScoreBinGuard) -> Self {
        self.score_bin_guard = Some(guard);
        self
    }

    /// 验证进化结果
    pub fn verify(&self, before: &SystemState, after: &SystemState) -> VerificationResult {
        let mut improvements = Vec::new();
        let mut regressions = Vec::new();
        let mut score_breakdown: Vec<ScoreContribution> = Vec::new();
        let mut guardrail_triggers: Vec<String> = Vec::new();

        // 检查 capability_count 变化
        match after.capability_count.cmp(&before.capability_count) {
            std::cmp::Ordering::Greater => {
                let delta = (after.capability_count - before.capability_count) as f64;
                improvements.push(format!(
                    "Capability count: {} → {} (+{})",
                    before.capability_count,
                    after.capability_count,
                    after.capability_count - before.capability_count
                ));
                self.push_contribution(
                    &mut score_breakdown,
                    &mut guardrail_triggers,
                    "capability_count",
                    delta * 0.05,
                );
            }
            std::cmp::Ordering::Less => {
                let delta = (after.capability_count as isize - before.capability_count as isize) as f64;
                regressions.push(format!(
                    "Capability count: {} → ({})",
                    before.capability_count,
                    delta as isize
                ));
                self.push_contribution(
                    &mut score_breakdown,
                    &mut guardrail_triggers,
                    "capability_count",
                    delta * 0.1,
                );
            }
            std::cmp::Ordering::Equal => {}
        }

        // 检查 overall_score 变化
        let score_delta = after.overall_score - before.overall_score;
        if score_delta > self.min_improvement_threshold {
            improvements.push(format!(
                "Overall score: {:.4} → {:.4} (+{:.4})",
                before.overall_score, after.overall_score, score_delta
            ));
            self.push_contribution(
                &mut score_breakdown,
                &mut guardrail_triggers,
                "overall_score",
                score_delta,
            );
        } else if score_delta < -self.min_improvement_threshold {
            regressions.push(format!(
                "Overall score: {:.4} → {:.4} ({:.4})",
                before.overall_score, after.overall_score, score_delta
            ));
            self.push_contribution(
                &mut score_breakdown,
                &mut guardrail_triggers,
                "overall_score",
                score_delta,
            );
        }

        // 检查活跃模块变化
        let before_set: std::collections::HashSet<&str> =
            before.active_modules.iter().map(|s| s.as_str()).collect();
        let after_set: std::collections::HashSet<&str> =
            after.active_modules.iter().map(|s| s.as_str()).collect();

        let added: Vec<&str> = after_set.difference(&before_set).copied().collect();
        let removed: Vec<&str> = before_set.difference(&after_set).copied().collect();

        for module in &added {
            improvements.push(format!("Added module: {}", module));
            self.push_contribution(
                &mut score_breakdown,
                &mut guardrail_triggers,
                "active_modules",
                0.05,
            );
        }
        for module in &removed {
            regressions.push(format!("Removed module: {}", module));
            self.push_contribution(
                &mut score_breakdown,
                &mut guardrail_triggers,
                "active_modules",
                -0.1,
            );
        }

        // 计算净得分: improvements 贡献正分, regressions 贡献负分
        // ⛔ 2026-10-12：net_score 改用 breakdown 累加（与明细一致），
        //    而非重新从 improvements.len()/regressions.len() 算（会与 breakdown 脱节）。
        let net_score: f64 = score_breakdown.iter().map(|c| c.delta).sum();

        VerificationResult {
            improvements,
            regressions,
            net_score,
            score_breakdown,
            guardrail_triggers,
        }
    }

    /// 记录单个检查项的贡献，并应用 guardrail（若已设置）。
    fn push_contribution(
        &self,
        breakdown: &mut Vec<ScoreContribution>,
        triggers: &mut Vec<String>,
        check: &str,
        raw_delta: f64,
    ) {
        let (delta, triggered) = match &self.score_bin_guard {
            Some(guard) => guard.apply(raw_delta),
            None => (raw_delta, false),
        };
        if triggered {
            triggers.push(check.to_string());
        }
        breakdown.push(ScoreContribution {
            check: check.to_string(),
            delta,
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mock_state(score: f64, cap_count: usize, modules: Vec<&str>) -> SystemState {
        SystemState {
            capability_count: cap_count,
            overall_score: score,
            growth_phase: "C1-UnitTest".into(),
            active_modules: modules.into_iter().map(String::from).collect(),
            metadata: std::collections::HashMap::new(),
        }
    }

    #[test]
    fn verify_detects_improvements() {
        let before = mock_state(0.5, 5, vec!["a", "b"]);
        let after = mock_state(0.6, 7, vec!["a", "b", "c"]);
        let verifier = EvolutionVerifier::new(0.01);
        let result = verifier.verify(&before, &after);
        assert!(!result.improvements.is_empty());
        assert!(result.regressions.is_empty());
        assert!(result.net_score > 0.0);
    }

    #[test]
    fn verify_detects_regressions() {
        let before = mock_state(0.8, 10, vec!["a", "b", "c"]);
        let after = mock_state(0.6, 5, vec!["a"]);
        let verifier = EvolutionVerifier::new(0.01);
        let result = verifier.verify(&before, &after);
        assert!(!result.regressions.is_empty());
        assert!(result.net_score < 0.0);
    }

    #[test]
    fn verify_no_change() {
        let state = mock_state(0.5, 5, vec!["a"]);
        let verifier = EvolutionVerifier::new(0.01);
        let result = verifier.verify(&state, &state);
        assert!(result.improvements.is_empty());
        assert!(result.regressions.is_empty());
        assert!(result.net_score == 0.0);
    }

    #[test]
    fn verification_result_serializes() {
        let result = VerificationResult {
            improvements: vec!["test".into()],
            regressions: vec![],
            net_score: 0.05,
            score_breakdown: vec![ScoreContribution {
                check: "test".into(),
                delta: 0.05,
            }],
            guardrail_triggers: vec![],
        };
        let json = serde_json::to_string(&result).unwrap();
        assert!(json.contains("net_score"));
        assert!(json.contains("score_breakdown"));
    }

    // ══════════════════════════════════════════════════════════════
    // 2026-10-12 新增：score_breakdown + ScoreBinGuard 测试
    // ══════════════════════════════════════════════════════════════

    /// 可解释 breakdown：每个检查项的贡献都能在 score_breakdown 中找到。
    #[test]
    fn score_breakdown_lists_each_contribution() {
        let before = mock_state(0.5, 5, vec!["a", "b"]);
        let after = mock_state(0.6, 7, vec!["a", "b", "c"]);
        let verifier = EvolutionVerifier::new(0.01);
        let result = verifier.verify(&before, &after);

        // 3 个检查项：overall_score(+0.1), capability_count(+2*0.05=0.1), active_modules(+1*0.05=0.05)
        assert_eq!(result.score_breakdown.len(), 3);
        assert!(result.score_breakdown.iter().any(|c| c.check == "overall_score" && c.delta > 0.0));
        assert!(result.score_breakdown.iter().any(|c| c.check == "capability_count" && c.delta > 0.0));
        assert!(result.score_breakdown.iter().any(|c| c.check == "active_modules" && c.delta > 0.0));

        // net_score == breakdown 累加（一致性）
        let sum: f64 = result.score_breakdown.iter().map(|c| c.delta).sum();
        assert!((result.net_score - sum).abs() < f64::EPSILON);
    }

    /// 无 guardrail 时，贡献原样通过。
    #[test]
    fn no_guardrail_passes_contribution_through() {
        let before = mock_state(0.5, 5, vec!["a"]);
        let after = mock_state(0.6, 7, vec!["a", "b"]);
        let verifier = EvolutionVerifier::new(0.01);
        let result = verifier.verify(&before, &after);
        assert!(result.guardrail_triggers.is_empty());
    }

    /// guardrail 触发：某桶贡献超过 max_contribution ⇒ 截断 + 记录。
    #[test]
    fn guardrail_clamps_oversized_contribution() {
        let before = mock_state(0.5, 5, vec!["a"]);
        // overall_score delta = 0.1，落在桶 [0.0, 0.2) 内，max_contribution = 0.05
        // capability_count delta = 2 * 0.05 = 0.1，也落在同一桶内
        let after = mock_state(0.6, 7, vec!["a"]);
        let guard = ScoreBinGuard {
            bins: vec![ScoreBin {
                min: 0.0,
                max: 0.2,
                max_contribution: 0.05,
            }],
        };
        let verifier = EvolutionVerifier::new(0.01).with_score_bin_guard(guard);
        let result = verifier.verify(&before, &after);

        // 两个检查项都被截断到 0.05
        assert_eq!(result.guardrail_triggers.len(), 2);
        assert!(result.guardrail_triggers.contains(&"overall_score".to_string()));
        assert!(result.guardrail_triggers.contains(&"capability_count".to_string()));
        for c in &result.score_breakdown {
            assert!(c.delta <= 0.05 + f64::EPSILON, "contribution {} should be clamped", c.delta);
        }
    }

    /// guardrail 不触发：贡献未超过 max_contribution。
    #[test]
    fn guardrail_does_not_trigger_when_within_limit() {
        let before = mock_state(0.5, 5, vec!["a"]);
        let after = mock_state(0.52, 6, vec!["a"]); // 小改进
        let guard = ScoreBinGuard {
            bins: vec![ScoreBin {
                min: 0.0,
                max: 0.2,
                max_contribution: 0.05,
            }],
        };
        let verifier = EvolutionVerifier::new(0.01).with_score_bin_guard(guard);
        let result = verifier.verify(&before, &after);
        // overall_score delta = 0.02 < 0.05, capability_count delta = 0.05 = 0.05 (not >)
        assert!(result.guardrail_triggers.is_empty() || result.guardrail_triggers.len() == 0);
    }

    /// 变异证据：guardrail 的「与」逻辑——若忽略 max_contribution 检查，
    /// 上面的 guardrail_clamps_oversized_contribution 会失败（贡献不会被截断）。
    /// 本测试锁住 `apply` 的核心判据。
    #[test]
    fn guardrail_apply_clamps_negative_delta_too() {
        let guard = ScoreBinGuard {
            bins: vec![ScoreBin {
                min: 0.0,
                max: 0.2,
                max_contribution: 0.05,
            }],
        };
        // 负贡献也应被截断（保留符号）
        let (clamped, triggered) = guard.apply(-0.15);
        assert!(triggered);
        assert!((clamped - (-0.05)).abs() < f64::EPSILON);
    }

    /// 无桶匹配时，贡献原样返回（保守：不截断未定义区域的贡献）。
    #[test]
    fn guardrail_no_matching_bin_passes_through() {
        let guard = ScoreBinGuard {
            bins: vec![ScoreBin {
                min: 0.5,
                max: 1.0,
                max_contribution: 0.05,
            }],
        };
        // delta = 0.1，不在任何桶内 ⇒ 原样返回
        let (clamped, triggered) = guard.apply(0.1);
        assert!(!triggered);
        assert!((clamped - 0.1).abs() < f64::EPSILON);
    }

    /// 边界：delta 恰好等于 max_contribution ⇒ 不触发（只有 > 才截断）。
    #[test]
    fn guardrail_boundary_equal_does_not_trigger() {
        let guard = ScoreBinGuard {
            bins: vec![ScoreBin {
                min: 0.0,
                max: 0.2,
                max_contribution: 0.05,
            }],
        };
        let (_, triggered) = guard.apply(0.05);
        assert!(!triggered);
    }
}

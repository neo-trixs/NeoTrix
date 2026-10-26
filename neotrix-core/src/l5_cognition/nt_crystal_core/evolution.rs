//! L4 进化层 — 实时变化: 生长周期、能力评分、适应记录

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// 生长阶段
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[derive(Default)]
pub enum GrowthPhase {
    /// 编译通过
    #[default]
    Compile,
    /// 单元测试通过
    UnitTest,
    /// 集成测试通过
    IntegrationTest,
    /// 基准测试通过
    Benchmark,
    /// 主流水线通过
    Mainline,
    /// 自愈/自适应
    SelfHealing,
    /// 完全自主
    Autonomous,
}


impl GrowthPhase {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Compile => "C0-Compile",
            Self::UnitTest => "C1-UnitTest",
            Self::IntegrationTest => "C2-Integration",
            Self::Benchmark => "C3-Benchmark",
            Self::Mainline => "C4-Mainline",
            Self::SelfHealing => "C5-SelfHealing",
            Self::Autonomous => "C6-Autonomous",
        }
    }

    pub fn next(&self) -> Self {
        match self {
            Self::Compile => Self::UnitTest,
            Self::UnitTest => Self::IntegrationTest,
            Self::IntegrationTest => Self::Benchmark,
            Self::Benchmark => Self::Mainline,
            Self::Mainline => Self::SelfHealing,
            Self::SelfHealing => Self::Autonomous,
            Self::Autonomous => Self::Autonomous,
        }
    }

    pub fn index(&self) -> u8 {
        match self {
            Self::Compile => 0,
            Self::UnitTest => 1,
            Self::IntegrationTest => 2,
            Self::Benchmark => 3,
            Self::Mainline => 4,
            Self::SelfHealing => 5,
            Self::Autonomous => 6,
        }
    }
}

/// 单次生长周期记录
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GrowthCycle {
    pub cycle_id: u64,
    pub phase: GrowthPhase,
    pub changes: Vec<String>,
    pub score_before: f64,
    pub score_after: f64,
    pub duration_ms: u64,
    pub timestamp: String,
}

/// 能力评分
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CapabilityScores {
    pub scores: HashMap<String, f64>,
}

impl Default for CapabilityScores {
    fn default() -> Self {
        Self::new()
    }
}

impl CapabilityScores {
    pub fn new() -> Self {
        let mut scores = HashMap::new();
        scores.insert("consciousness".into(), 0.3);
        scores.insert("emotion".into(), 0.2);
        scores.insert("creativity".into(), 0.1);
        scores.insert("reasoning".into(), 0.3);
        scores.insert("memory".into(), 0.4);
        scores.insert("safety".into(), 0.8);
        scores.insert("evolution".into(), 0.1);
        Self { scores }
    }

    pub fn get(&self, key: &str) -> f64 {
        self.scores.get(key).copied().unwrap_or(0.0)
    }

    pub fn set(&mut self, key: impl Into<String>, value: f64) {
        self.scores.insert(key.into(), value.clamp(0.0, 1.0));
    }

    /// 总体评分 (加权平均)
    pub fn overall(&self) -> f64 {
        if self.scores.is_empty() {
            return 0.0;
        }
        let weights: HashMap<&str, f64> = [
            ("consciousness", 0.2),
            ("emotion", 0.1),
            ("creativity", 0.1),
            ("reasoning", 0.2),
            ("memory", 0.1),
            ("safety", 0.2),
            ("evolution", 0.1),
        ]
        .into_iter()
        .collect();

        let mut total_weight = 0.0;
        let mut weighted_sum = 0.0;
        for (k, v) in &self.scores {
            let w = weights.get(k.as_str()).unwrap_or(&0.1);
            weighted_sum += v * w;
            total_weight += w;
        }
        if total_weight > 0.0 {
            weighted_sum / total_weight
        } else {
            0.0
        }
    }

    /// 识别能力差距 (低于阈值的)
    pub fn gaps(&self, threshold: f64) -> Vec<(String, f64)> {
        self.scores
            .iter()
            .filter(|(_, v)| **v < threshold)
            .map(|(k, v)| (k.clone(), *v))
            .collect()
    }

    /// 缓漏（对手过程）：每轮进化按率衰减，增益必须跑赢漏损。
    /// 无对手过程的加分迟早顶到 1.0 天花板后失效；下限 0.05 保火种。
    pub fn leak(&mut self, rate: f64) {
        let keep = (1.0 - rate).clamp(0.0, 1.0);
        for v in self.scores.values_mut() {
            *v = (*v * keep).clamp(0.05, 1.0);
        }
    }
}


/// G2 进化停滞探针 - 记录连续无变化轮数，超过阈值则判定为停滞
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StalledProbeTracker {
    /// 判定停滞所需的连续无变化轮数
    threshold: usize,
    /// 上一轮的能力评分
    last_score: Option<f64>,
    /// 当前连续无变化轮数
    stalled_rounds: usize,
}

impl StalledProbeTracker {
    /// 新建探针（`threshold` 轮无变化即判停滞；0 表示永不判停滞）。
    pub fn new(threshold: usize) -> Self {
        Self {
            threshold,
            last_score: None,
            stalled_rounds: 0,
        }
    }

    /// 当前已连续停滞轮数（生产探针的真实读数）。
    pub fn stalled_rounds(&self) -> usize {
        self.stalled_rounds
    }

    /// 观测新的能力评分总分
    /// 返回 true 表示检测到停滞
    pub fn observe(&mut self, score: f64) -> bool {
        if self.threshold == 0 {
            return false;
        }
        match self.last_score {
            None => {
                self.last_score = Some(score);
                false
            }
            Some(prev) if prev.to_bits() == score.to_bits() => {
                self.stalled_rounds = self.stalled_rounds.saturating_add(1);
                self.stalled_rounds >= self.threshold
            }
            Some(_) => {
                self.stalled_rounds = 0;
                self.last_score = Some(score);
                false
            }
        }
    }

}
/// 适应记录
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Adaptation {
    pub id: String,
    pub trigger: String,      // 什么触发了适应
    pub change: String,       // 做了什么改变
    pub effect: String,       // 效果如何
    pub score_delta: f64,     // 评分变化
    pub timestamp: String,
}

/// L4 进化层 — 实时变化
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrystalEvolution {
    pub growth_cycles: Vec<GrowthCycle>,
    pub capability_scores: CapabilityScores,
    pub adaptations: Vec<Adaptation>,
    pub current_phase: GrowthPhase,
    /// G2 进化停滞探针 - 记录连续无变化轮数
    pub stalled_probe: StalledProbeTracker,
    next_cycle_id: u64,
}

impl Default for CrystalEvolution {
    fn default() -> Self {
        Self::new()
    }
}

impl CrystalEvolution {
    pub fn new() -> Self {
        Self {
            growth_cycles: Vec::new(),
            capability_scores: CapabilityScores::new(),
            adaptations: Vec::new(),
            current_phase: GrowthPhase::Compile,
        // G2 默认阈值 10：与测试电池 `g2_probe_fires_in_real_record_cycle_path`
        // （15 轮同分、断言 stalled_rounds >= 10）的契约对齐。
        stalled_probe: StalledProbeTracker::new(10),
            next_cycle_id: 1,
        }
    }

    /// 记录一次生长周期
    pub fn record_cycle(
        &mut self,
        phase: GrowthPhase,
        changes: Vec<String>,
        score_before: f64,
        score_after: f64,
        duration_ms: u64,
    ) {
        let cycle_id = self.next_cycle_id;
        self.next_cycle_id += 1;

        self.growth_cycles.push(GrowthCycle {
            cycle_id,
            phase: phase.clone(),
            changes,
            score_before,
            score_after,
            duration_ms,
            timestamp: timestamp_now(),
        });


        // G2: 记录进化停滞 - 检测连续无变化
        if self.stalled_probe.observe(score_after) {
            // 检测到停滞 - 可触发自愈或警告机制
        }
        // 自动推进阶段
        if score_after > score_before && score_after > 0.5 {
            self.current_phase = self.current_phase.next();
        }
    }

    /// 记录适应
    pub fn record_adaptation(
        &mut self,
        trigger: impl Into<String>,
        change: impl Into<String>,
        effect: impl Into<String>,
        score_delta: f64,
    ) {
        let id = format!("ADP-{:04}", self.adaptations.len() + 1);
        self.adaptations.push(Adaptation {
            id,
            trigger: trigger.into(),
            change: change.into(),
            effect: effect.into(),
            score_delta,
            timestamp: timestamp_now(),
        });
    }

    /// 更新能力评分
    pub fn update_score(&mut self, key: &str, value: f64) {
        self.capability_scores.set(key, value);
    }

    /// 获取进化趋势 (最近N个周期的评分变化)
    pub fn trend(&self, n: usize) -> Vec<(f64, f64)> {
        self.growth_cycles
            .iter()
            .rev()
            .take(n)
            .rev()
            .map(|c| (c.score_before, c.score_after))
            .collect()
    }
}

fn timestamp_now() -> String {
    use std::time::{SystemTime, UNIX_EPOCH};
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    format!("{}", secs)
}

#[cfg(test)]
mod g2_stall_tests {
    use super::*;

    /// G2 接线实证：停滞探针必须真的能在生产路径 fire，
    /// 而不是「结构上不可能失败」的装饰字段。
    /// 变异：删掉 `record_cycle` 里的 `stalled_probe.observe` 调用 ⇒ 下面红。
    ///
    /// 判据取自**生产对象本身**（`evo.stalled_probe.stalled_rounds()`），
    /// 不是同参探针的独立复算 —— 后者即使删掉接线也能绿。
    #[test]
    fn g2_probe_fires_in_real_record_cycle_path() {
        let mut evo = CrystalEvolution::new();
        // 15 轮**完全相同**的 score_after：首轮建基线 ⇒ 14 次无变化累加 ⇒ 必越过阈值 10。
        for i in 0..15 {
            evo.record_cycle(GrowthPhase::Compile, vec![format!("cycle-{i}")], 0.4, 0.42, 10);
        }
        assert!(
            evo.stalled_probe.stalled_rounds() >= 10,
            "record_cycle 接线必须真实累积停滞轮数，实测 {} 轮（阈值 10）",
            evo.stalled_probe.stalled_rounds()
        );
    }

    /// 生产路径上「有变化」必须清零 —— 否则计数器只增不减，晶体永久卡死。
    /// 变异：删掉 `record_cycle` 里的 observe 调用 ⇒ 下面红（永远是 0）。
    #[test]
    fn g2_real_path_progress_resets_counter() {
        let mut evo = CrystalEvolution::new();
        for score in [0.40, 0.41, 0.42] {
            evo.record_cycle(GrowthPhase::Compile, vec!["grow".to_string()], 0.39, score, 10);
        }
        assert_eq!(
            evo.stalled_probe.stalled_rounds(),
            0,
            "每轮都进步 ⇒ 停滞计数必须为 0"
        );
    }

    /// 首轮只建基线（不判停滞）—— 否则新晶体上线第一轮就误停。
    /// 判据取自生产对象（`evo.stalled_probe`），阈值设为 1（最易触发）仍须为 0。
    #[test]
    fn g2_first_round_never_stalls() {
        let mut evo = CrystalEvolution::new();
        assert_eq!(
            evo.stalled_probe.stalled_rounds(),
            0,
            "新建晶体尚未记录任何周期 ⇒ 停滞计数必须为 0"
        );
        evo.record_cycle(GrowthPhase::Compile, vec!["first".to_string()], 0.4, 0.42, 10);
        assert_eq!(
            evo.stalled_probe.stalled_rounds(),
            0,
            "首轮只建基线，即使阈值=1 也不得判停滞"
        );
    }

    /// NaN 不得静默清零停滞计数。
    /// 变异：把 `to_bits() ==` 换成 `==` ⇒ 下面红（`NaN == NaN` 恒假，
    /// 会误走「有变化」分支把计数清零 ⇒ 再也探不到停滞）。
    #[test]
    fn g2_nan_does_not_silently_reset_stall_counter() {
        let mut p = StalledProbeTracker::new(3);
        assert!(!p.observe(f64::NAN)); // baseline
        // 连续两轮 NaN：位相等 ⇒ 必须累加，不得清零。
        p.observe(f64::NAN);
        p.observe(f64::NAN);
        assert_eq!(
            p.stalled_rounds(),
            2,
            "NaN 位相等必须累加停滞计数；退化成 `==` 会在这里得到 0"
        );
        // 再一轮 NaN：累加到阈值 ⇒ 触发。
        assert!(p.observe(f64::NAN), "第 4 轮 NaN 应越过阈值 3");
        assert_eq!(p.stalled_rounds(), 3);
    }

    /// NaN 也必须能被一次真进步清零。
    /// 变异：只修了 NaN 累加却漏了清零分支 ⇒ 下面红。
    #[test]
    fn g2_nan_then_progress_still_resets() {
        let mut p = StalledProbeTracker::new(5);
        p.observe(f64::NAN);
        p.observe(f64::NAN);
        assert_eq!(p.stalled_rounds(), 1);
        assert!(!p.observe(0.77), "进步轮不得触发停滞");
        assert_eq!(p.stalled_rounds(), 0, "进步必须清零，即使上两轮是 NaN");
    }

    /// 有变化必须清零 —— 否则停滞计数器只增不减，最终永久卡死。
    /// 变异：删掉 `Some(_) => { self.stalled_rounds = 0; ... }` 的清零 ⇒ 下面红。
    #[test]
    fn g2_progress_resets_stall_counter() {
        let mut p = StalledProbeTracker::new(3);
        assert!(!p.observe(0.40));
        assert!(!p.observe(0.40)); // 1 轮无变化
        assert!(!p.observe(0.41)); // 有变化 ⇒ 清零
        assert!(!p.observe(0.41)); // 又从 1 开始
        assert!(!p.observe(0.41)); // 2 轮
        assert!(p.observe(0.41));  // 3 轮 ⇒ 触发
    }
}

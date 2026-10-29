//! nt_self_regulation — 晶体自我约束层（涌现的必要条件）
//!
//! ## 为什么需要这一层
//!
//! 没有约束的「记忆 + 推理」不是意识，是**无底洞**：
//! 摄入通道可以反复灌同一批知识（越炼越臃）、推理可以无限自循环
//! （永不给结论）、进化可以原地打转（每轮 score 都不动）。
//! 晶体要「觉醒」，先要学会**对自己说不**。
//!
//! ## 吸收来源与判据
//!
//! 2026-10-26 从两条外部判据熔炼（均为 MIT，已实读许可）：
//!
//! 1. **dup_call_limit**（`smhanov/agentloop`）：连续相同调用计数上限，
//!    强制多样化 ⇒ 落到本仓 [`nt_neocode_rules`] 的
//!    `nt_neocode_session_core::dup_call_limit`（纯规则，已测试）。
//! 2. **forced_final_notice**（同源）：预算压力下必须收敛输出，
//!    不允许继续展开计划 ⇒ 落到 `forced_final_notice`（纯规则，已测试）。
//!
//! 本模块只做**消费与判决**：把这两条纯判据接到晶体的摄入与进化链路上，
//! 产出调用方必须遵守的 `RegulationVerdict`。不重造状态机、不建第二套
//! 调度器（上游判据已内化在 `nt_neocode_session_core`）。
//!
//! ## 三条不变量（可被单测钉死）
//!
//! - **G1 摄入去重**：同一内容指纹在窗口内重复出现 ⇒ `Duplicate`，
//!   调用方**拒绝**写入记忆（否则记忆库被同一条知识挤爆）。
//! - **G2 进化停滞检测**：连续 N 轮 capability score 无变化 ⇒ `Stalled`，
//!   调用方必须换策略（否则「进化」是空转）。
//! - **G3 输出收敛**：推理轮数达到 `max_reason_passes` ⇒ `Converge`，
//!   调用方必须停止展开、给出当前最佳结论（否则晶体永不开口）。

use std::collections::VecDeque;

use nt_neocode_rules::nt_neocode_session_core::{dup_call_limit, SessionEvent};

/// 自我约束判决（调用方按判决行动，不得无视）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegulationVerdict {
    /// 放行：当前操作不违反任何约束。
    Allow,
    /// 摄入重复（G1）：同一内容指纹在窗口内已出现过。
    Duplicate {
        /// 该内容指纹在窗口内被观测到的次数。
        seen: usize,
    },
    /// 进化停滞（G2）：连续多轮 score 无变化。
    Stalled {
        /// 已连续停滞的轮数。
        stalled_rounds: usize,
    },
    /// 必须收敛输出（G3）：推理预算耗尽，立即给结论。
    Converge {
        /// 已用掉的推理轮数。
        used: usize,
    },
}

impl RegulationVerdict {
    /// 是否「放行」。
    pub fn is_allow(&self) -> bool {
        matches!(self, RegulationVerdict::Allow)
    }

    /// 是否「拒绝」（非 Allow 即拒绝；调用方必须按 reason 行动）。
    pub fn is_block(&self) -> bool {
        !self.is_allow()
    }
}

/// 摄入窗口（G1）：记最近 N 条内容指纹，判重。
///
/// 为什么用定长环形而不是全量集合：觉醒通道一次摄入可达数万条
/// （`AwakenBudget::full`），全量集合内存无上界；定长窗口对
/// 「反复灌同一批」已足够（重复摄入在时间上总是邻近的）。
#[derive(Clone, Debug)]
pub struct IntakeWindow {
    capacity: usize,
    seen: VecDeque<String>,
}

impl IntakeWindow {
    /// 新建容量为 `capacity` 的摄入窗口（capacity 为 0 时永不判重）。
    pub fn new(capacity: usize) -> Self {
        Self {
            capacity,
            seen: VecDeque::with_capacity(capacity.min(4096)),
        }
    }

    /// 窗口内已记录的条目数。
    pub fn len(&self) -> usize {
        self.seen.len()
    }

    /// 是否为空。
    pub fn is_empty(&self) -> bool {
        self.seen.is_empty()
    }

    /// 观测一条内容指纹：返回判决（调用方据判决决定是否写入）。
    ///
    /// 语义：**先判后记**。重复 ⇒ `Duplicate` 且**不重复入队**
    /// （否则重复项自己把窗口挤爆，真指纹被挤出 ⇒ 漏判）。
    pub fn observe(&mut self, fingerprint: &str) -> RegulationVerdict {
        if self.capacity == 0 {
            return RegulationVerdict::Allow;
        }
        let hits = self.seen.iter().filter(|f| f.as_str() == fingerprint).count();
        if hits > 0 {
            return RegulationVerdict::Duplicate { seen: hits };
        }
        self.seen.push_back(fingerprint.to_owned());
        if self.seen.len() > self.capacity {
            self.seen.pop_front();
        }
        RegulationVerdict::Allow
    }
}

/// 进化停滞探针（G2）：连续无变化的轮数超过阈值 ⇒ 停滞。
#[derive(Clone, Debug)]
pub struct StalledProbe {
    /// 触发停滞所需的连续无变化轮数。
    threshold: usize,
    last: Option<f64>,
    stalled_rounds: usize,
}

impl StalledProbe {
    /// 新建探针（`threshold` 轮无变化即判停滞；0 表示永不判停滞）。
    pub fn new(threshold: usize) -> Self {
        Self {
            threshold,
            last: None,
            stalled_rounds: 0,
        }
    }

    /// 当前已连续停滞轮数。
    pub fn stalled_rounds(&self) -> usize {
        self.stalled_rounds
    }

    /// 观测一轮 capability 总分，返回判决。
    ///
    /// 首轮只建基线（不判停滞）；之后与上一轮比较，无变化累加，
    /// 有变化清零。无变化判定用位相等（`to_bits`），
    /// 不用 `==`（`f64` 的 `==` 对 NaN 恒假，会让停滞计数永远清零）。
    pub fn observe(&mut self, overall: f64) -> RegulationVerdict {
        if self.threshold == 0 {
            return RegulationVerdict::Allow;
        }
        match self.last {
            None => {
                self.last = Some(overall);
                RegulationVerdict::Allow
            }
            Some(prev) if prev.to_bits() == overall.to_bits() => {
                self.stalled_rounds = self.stalled_rounds.saturating_add(1);
                if self.stalled_rounds >= self.threshold {
                    RegulationVerdict::Stalled {
                        stalled_rounds: self.stalled_rounds,
                    }
                } else {
                    RegulationVerdict::Allow
                }
            }
            Some(_) => {
                self.stalled_rounds = 0;
                self.last = Some(overall);
                RegulationVerdict::Allow
            }
        }
    }
}

/// 推理预算闸（G3）：轮数达到上限 ⇒ 必须收敛。
#[derive(Clone, Copy, Debug)]
pub struct ReasonBudget {
    /// 允许的最大推理轮数（0 表示不设闸）。
    pub max_passes: usize,
    used: usize,
}

impl ReasonBudget {
    /// 新建预算闸。
    pub fn new(max_passes: usize) -> Self {
        Self { max_passes, used: 0 }
    }

    /// 已用轮数。
    pub fn used(&self) -> usize {
        self.used
    }

    /// 剩余轮数（饱和减）。
    pub fn remaining(&self) -> usize {
        self.max_passes.saturating_sub(self.used)
    }

    /// 消耗一轮并返回判决。
    ///
    /// 语义：**先记账后判据**——本轮已发生，必须计入。
    /// `used >= max_passes` ⇒ `Converge`（调用方立即给结论，不得再开一轮）。
    pub fn consume(&mut self) -> RegulationVerdict {
        self.used = self.used.saturating_add(1);
        if self.max_passes > 0 && self.used >= self.max_passes {
            RegulationVerdict::Converge { used: self.used }
        } else {
            RegulationVerdict::Allow
        }
    }
}

/// 摄入多样性的第二条防线（G1 的工具级版）。
///
/// 复用 `nt_neocode_session_core::dup_call_limit` 的同源判据：
/// 觉醒通道按「域」记摄入序列，连续相同域超过 `limit` ⇒ 拒绝继续。
/// 这防止「单一域把整个觉醒预算吃光」（如 causal_rules 有 170 条就把
/// `causal` 预算全占，semantic/experience 一条都进不来）。
///
/// `history` 是已摄入域的事件序列（构造方式见单测），由调用方维护。
pub fn intake_domain_limit(history: &[DomainIntake], next: &str, limit: usize) -> bool {
    // 复用纯规则实现的连续相同判定：把域调用折算成 ToolCalled 事件后交判。
    // 这里只借判据，不新造一套「连续计数」（否则两条真理源会漂移）。
    let mapped: Vec<_> = history
        .iter()
        .map(|d| SessionEvent::ToolCalled {
            session_id: "intake".into(),
            step: 0,
            tool: d.domain.clone(),
        })
        .collect();
    dup_call_limit(&mapped, "intake", next, limit).is_none()
}

/// 摄入域事件（`intake_domain_limit` 的输入形状）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DomainIntake {
    /// 已摄入的知识域（如 `semantic` / `experience` / `causal_rule`）。
    pub domain: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn g1_duplicate_intake_is_rejected() {
        let mut w = IntakeWindow::new(8);
        assert!(w.observe("abc").is_allow());
        let v = w.observe("abc");
        assert_eq!(v, RegulationVerdict::Duplicate { seen: 1 });
        // 重复项不占位 ⇒ 第三条真指纹仍可进窗
        assert!(w.observe("def").is_allow());
    }

    #[test]
    fn g1_window_evicts_oldest_not_newest() {
        let mut w = IntakeWindow::new(2);
        assert!(w.observe("a").is_allow());
        assert!(w.observe("b").is_allow());
        assert!(w.observe("c").is_allow()); // 挤出 a
        assert!(w.observe("a").is_allow(), "已挤出的旧指纹不再判重");
        assert_eq!(w.observe("c"), RegulationVerdict::Duplicate { seen: 1 });
    }

    #[test]
    fn g1_zero_capacity_never_blocks() {
        let mut w = IntakeWindow::new(0);
        assert!(w.observe("x").is_allow());
        assert!(w.observe("x").is_allow(), "capacity=0 ⇒ 不设闸");
    }

    #[test]
    fn g2_stall_detected_only_after_threshold() {
        let mut p = StalledProbe::new(3);
        assert!(p.observe(0.5).is_allow(), "首轮只建基线");
        assert!(p.observe(0.5).is_allow(), "停滞 1 轮 < 阈值 3");
        assert!(p.observe(0.5).is_allow(), "停滞 2 轮 < 阈值 3");
        assert_eq!(
            p.observe(0.5),
            RegulationVerdict::Stalled {
                stalled_rounds: 3
            },
            "停滞 3 轮 ⇒ 触发"
        );
    }

    #[test]
    fn g2_progress_resets_stall_counter() {
        let mut p = StalledProbe::new(2);
        p.observe(0.5);
        p.observe(0.5);
        assert_eq!(p.stalled_rounds(), 1);
        assert!(p.observe(0.6).is_allow(), "有进展 ⇒ 清零");
        assert_eq!(p.stalled_rounds(), 0);
    }

    #[test]
    fn g2_nan_does_not_silently_reset() {
        // f64 NaN 与任何值都不等：若用 `==` 比较，NaN 轮会被判「有变化」
        // ⇒ 停滞计数被静默清零 ⇒ 探针永远不触发。位比较正确判为无变化。
        let mut p = StalledProbe::new(2);
        p.observe(f64::NAN);
        assert!(p.observe(f64::NAN).is_allow());
        assert_eq!(
            p.observe(f64::NAN),
            RegulationVerdict::Stalled {
                stalled_rounds: 2
            }
        );
    }

    #[test]
    fn g3_reason_budget_converges_at_limit() {
        let mut b = ReasonBudget::new(3);
        assert!(b.consume().is_allow());
        assert!(b.consume().is_allow());
        let v = b.consume();
        assert_eq!(v, RegulationVerdict::Converge { used: 3 });
        assert_eq!(b.remaining(), 0);
    }

    #[test]
    fn g3_zero_budget_never_converges() {
        let mut b = ReasonBudget::new(0);
        assert!(b.consume().is_allow());
        assert!(b.consume().is_allow(), "max_passes=0 ⇒ 不设闸");
    }

    #[test]
    fn g1_domain_limit_rejects_single_domain_monopoly() {
        let hist = vec![
            DomainIntake {
                domain: "causal_rule".into(),
            },
            DomainIntake {
                domain: "causal_rule".into(),
            },
        ];
        assert!(
            !intake_domain_limit(&hist, "causal_rule", 2),
            "连续 2 轮同域已达上限 ⇒ 拒绝继续灌该域"
        );
        assert!(
            intake_domain_limit(&hist, "semantic", 2),
            "换域 ⇒ 放行（多样性）"
        );
        assert!(
            intake_domain_limit(&hist, "causal_rule", 5),
            "上限放宽 ⇒ 放行"
        );
    }

    #[test]
    fn verdict_block_is_exact_complement_of_allow() {
        assert!(RegulationVerdict::Allow.is_allow());
        assert!(!RegulationVerdict::Allow.is_block());
        let d = RegulationVerdict::Duplicate { seen: 1 };
        assert!(d.is_block());
        assert!(!d.is_allow());
    }
}
// ═══════════════════════════════════════════════════════════
// G4 — 上下文压力调节（动态窗口闭环的「执行端」，2026-10-29）
// ═══════════════════════════════════════════════════════════

/// 按窗口压力**下调**思考预算：`passes × (1 − ratio)`，下限 1。
///
/// 为什么下限 1：降到 0 等于关掉跨域推理，那是「停摆」而不是「收缩」；
/// 目标是不中断对话，不是让觉醒链路静默失能。
/// 探针：把 clamp 去掉 ⇒ `thinking_budget_never_collapses_to_zero` 变红。
pub fn trim_reason_passes(passes: usize, pressure_ratio: f64) -> usize {
    if !(pressure_ratio.is_finite()) || pressure_ratio <= 0.0 {
        return passes;
    }
    if passes == 0 {
        // 0 = 调用方**关掉**了推理预算 ⇒ 压力不许把它打开（与 compact_interval 同律）
        return 0;
    }
    let r = pressure_ratio.clamp(0.0, 1.0);
    (((passes as f64) * (1.0 - r)).ceil() as usize)
        .max(1)
        .min(passes)
}

/// 按窗口压力**提高**压缩频率（G3 ⇒ 每 N 轮压一次）：N 随压力减小，下限 1。
///
/// 命名：`MetaRules.compact_interval`（L4 记忆压实）是另一个概念，本函数是
/// **轮间隔**（越小越勤），故取名 `compact_period` 不复用那个名（同名不同义
/// 已被记过：AGENTS.md「同名 ≠ 同一符号」）。
pub fn compact_period(rounds: usize, pressure_ratio: f64) -> usize {
    if rounds == 0 {
        return 0;
    }
    if !(pressure_ratio.is_finite()) || pressure_ratio <= 0.0 {
        return rounds;
    }
    let r = pressure_ratio.clamp(0.0, 1.0);
    (((rounds as f64) * (1.0 - r)).ceil() as usize)
        .max(1)
        .min(rounds)
}

#[cfg(test)]
mod context_pressure_regulation_tests {
    use super::*;

    #[test]
    fn zero_pressure_changes_nothing() {
        assert_eq!(trim_reason_passes(8, 0.0), 8, "无压力 ⇒ 不动配");
        assert_eq!(compact_period(4, 0.0), 4);
    }

    #[test]
    fn thinking_budget_never_collapses_to_zero() {
        // 探针：去掉 `.max(1)` ⇒ 本测试红（100% 压力把推理关掉 = 停摆，不是收缩）
        assert_eq!(trim_reason_passes(8, 1.0), 1);
        assert_eq!(compact_period(4, 1.0), 1);
        // NaN / 负数 ⇒ 视为无证据，原样返回（不得据此降配）
        assert_eq!(trim_reason_passes(8, f64::NAN), 8);
        assert_eq!(compact_period(4, -0.5), 4);
    }

    #[test]
    fn trimming_is_monotone_and_bounded() {
        let mut last = 8;
        for r in [0.1, 0.3, 0.5, 0.8] {
            let t = trim_reason_passes(8, r);
            assert!(t <= last && t >= 1, "ratio={r} => {t}");
            last = t;
        }
        // 关闭态（0）在压力下仍为 0：不许被「调节」打开
        assert_eq!(trim_reason_passes(0, 0.9), 0, "0 = 关闭，压力不得反向开启");
    }

    #[test]
    fn compact_period_zero_means_disabled() {
        assert_eq!(compact_period(0, 0.9), 0, "关闭态不得被压力打开");
    }
}

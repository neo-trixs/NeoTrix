//! # nt_neocode_breaker —— 评审熔断＋评审预算（P0-3，drive 轮出口）
//!
//! ## 吸收来源
//!
//! `qiz029/dscode` `docs/auto-review.md`（MIT，2026-10-16 熔炼）：
//! consecutive 三次 deny 即取消本轮 agent run（M2）；
//! 每轮 20 普通评审＋100 浏览器评审，超限转人工（M6）。
//!
//! ## 熔炼判断
//!
//! - 熔断语义逐字对齐上游（连击 3 即跳闸），计数单位换成我方 drive 轮：
//!   **整轮零批准**（有回复但全 `!approved`）记一次连击；任一批准即清零；
//!   人沉默走既有 Stalled 挂起，不计入（沉默≠驳回，不混账）。
//! - 预算取上游普通数 20／轮：单轮上窗内需超 20 即截断呈递，余项**顺延下轮**
//!   ＋实录留痕（可见记录，T0-1），不静默丢。
//! - 本模块只存纯表＋计数器；轮出口接线在
//!   `nt_crystal_dialogue::run_rounds`（调用方喂事件，本表裁决）。
//!
//! ## Safety
//!
//! 纯数据＋纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）.

/// 连击跳闸阈值（dscode M2 原数：consecutive 三次 deny）。
pub const TRIP_LIMIT: u32 = 3;

/// 单轮评审预算（dscode M6 普通数：20／轮；超限顺延不丢）。
pub const DEMANDS_PER_ROUND_CAP: usize = 20;

/// 连拒熔断计数器（跨轮状态；park 快照须带走 streak，防挂起洗连击）。
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct NtBreaker {
    streak: u32,
}

impl NtBreaker {
    /// 新计数器（零连击）。
    pub fn new() -> Self {
        Self::default()
    }

    /// 从快照恢复（park 续跑； streak 照单全收，不重置）。
    pub fn resume(streak: u32) -> Self {
        Self { streak }
    }

    /// 当前连击数。
    pub fn streak(self) -> u32 {
        self.streak
    }

    /// 喂一轮结果：整轮零批准 → 连击＋1，达限返回真（跳闸）；
    /// 任一批准 → 清零返回假。沉默轮调用方不喂（Stalled 另行处理）。
    pub fn observe(&mut self, all_rejected: bool) -> bool {
        if all_rejected {
            self.streak = self.streak.saturating_add(1);
            self.streak >= TRIP_LIMIT
        } else {
            self.streak = 0;
            false
        }
    }
}

/// 单轮呈递切分：超预算则首 `DEMANDS_PER_ROUND_CAP` 项呈递，余项顺延。
///
/// 返回（本轮呈递数，顺延数）。纯算术，不分配——调用方按数切分。
pub fn split_demands_for_round(total: usize) -> (usize, usize) {
    if total <= DEMANDS_PER_ROUND_CAP {
        (total, 0)
    } else {
        (DEMANDS_PER_ROUND_CAP, total - DEMANDS_PER_ROUND_CAP)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn breaker_trips_on_third_consecutive_rejection() {
        // ★ dscode M2 原语义：连 3 拒跳闸（变异探针：阈值 3→4 即红）。
        let mut b = NtBreaker::new();
        assert!(!b.observe(true));
        assert!(!b.observe(true));
        assert!(b.observe(true), "第三连拒须跳闸");
        assert_eq!(b.streak(), 3);
    }

    #[test]
    fn breaker_resets_on_any_approval() {
        // ★ 任一批准清零（删清零即红；沉默不喂由调用方保证，另见 drive 测）。
        let mut b = NtBreaker::new();
        assert!(!b.observe(true));
        assert!(!b.observe(true));
        assert!(!b.observe(false), "批准不清零即错");
        assert_eq!(b.streak(), 0);
        assert!(!b.observe(true));
        assert_eq!(b.streak(), 1);
    }

    #[test]
    fn breaker_resume_keeps_streak() {
        // ★ park 续跑带走连击（置零即防挂起洗连击失效，drive 测锁端到端）。
        let b = NtBreaker::resume(2);
        assert_eq!(b.streak(), 2);
        let mut b = b;
        assert!(b.observe(true), "恢复后一次拒即达 3 跳闸");
    }

    #[test]
    fn budget_split_caps_and_defers() {
        // ★ M6 原数 20：超限截断＋顺延（改 20→21 即红）。
        assert_eq!(split_demands_for_round(0), (0, 0));
        assert_eq!(split_demands_for_round(20), (20, 0));
        assert_eq!(split_demands_for_round(21), (20, 1));
        assert_eq!(split_demands_for_round(45), (20, 25));
    }
}

//! `nt_ctx_gauge` — 动态上下文的**跨层读数台**（2026-10-29）。
//!
//! ## 为什么要有这个文件（而不是让 L1 直接调 L5）
//!
//! 目标链路是 `nt_crystal_router → UnifiedModelPool → GatewayV2 → nt_compaction
//! → ConversationBudget`：网关（L1）观测到 `context_length_exceeded`，晶体（L5）
//! 要把「窗口压力」吃进状态并触发自调节。但分层门（`check-layer-deps.sh --strict`
//! 是棘轮）⛔ 禁 L1→L5 —— 直连会新增一条违规，而这仓里「已论证的合法通道」才允许
//! 留 `ALLOW` 标注。
//!
//! 解法不是绕门，是**换一个方向**：谁都能在编译期依赖轻 crate `neotrix-neobot`
//! （L1 与 L5 的公共下游），于是：
//!
//! ```text
//! L1 GatewayV2 ──record──▶ 本读数台 ──read──▶ L5 晶体路由 / 自调节 / 觉醒 tick
//!                            （单一事实源，原子量，无锁无 unsafe）
//! ```
//!
//! **记账方向 = 低层写、高层读**，与依赖方向一致 ⇒ 门不动、不改道、不留豁免。
//!
//! ## 本模块保证什么、不保证什么
//!
//! 保证：溢出**发生过**、最后一次需求是多少、当前生效窗口、收缩/扩窗次数 ——
//! 都是真实事件的计数，不是估计。
//! 不保证：多进程共享（进程内全局）；也不保证「压力」等于业务语义上的「该摘要了」
//! —— 那判据属 `ConversationBudget`，本台只供事实。
//!
//! 生产代码无 `unwrap`/`panic`/`unsafe`：全部 `Ordering::Relaxed` 原子读写，
//! 并发下「读到旧值」是可接受语义（读数台不是锁）。

use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};

/// 一次窗口压力事件的类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CtxEvent {
    /// 观测到 `context_length_exceeded` 类错误。
    Overflow,
    /// 运行时收缩一档（内存压力）。
    Shrink,
    /// 运行时扩窗一档（需求超过现窗）。
    Grow,
    /// 请求压缩后成功（出口压缩起了作用）。
    Compacted,
}

impl CtxEvent {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Overflow => "overflow",
            Self::Shrink => "shrink",
            Self::Grow => "grow",
            Self::Compacted => "compacted",
        }
    }
}

static OVERFLOWS: AtomicU64 = AtomicU64::new(0);
static SHRINKS: AtomicU64 = AtomicU64::new(0);
static GROWS: AtomicU64 = AtomicU64::new(0);
static COMPACTED: AtomicU64 = AtomicU64::new(0);
/// 成功调用数（`pressure_ratio` 的分母）。
static SUCCESSES: AtomicU64 = AtomicU64::new(0);
/// 「装窗」口径三数（由 L5 的 `ConversationBudget` 推下来；见 [`publish_fit_limits`]）。
/// 0 = 未发布 ⇒ 读侧回落 `FitLimits::fallback()`（数字真源仍是预算，这里只是通道）。
static FIT_LAST_SECTION_BYTES: AtomicU32 = AtomicU32::new(0);
static FIT_MAX_PAIR_BYTES: AtomicU32 = AtomicU32::new(0);
static FIT_KEEP_RECENT: AtomicU32 = AtomicU32::new(0);
/// 最后一次「需要但装不下」的 token 数（0 = 从未发生）。
static LAST_REQUIRED: AtomicU32 = AtomicU32::new(0);
/// 最后一次观测到溢出的**生效窗口**（0 = 未取到）。
static LAST_LIVE_CTX: AtomicU32 = AtomicU32::new(0);

/// 记录一次事件。`required_tokens`/`live_ctx` 仅对 `Overflow` 有意义，
/// 其余传 0 即可（不猜、不编）。
pub fn record(event: CtxEvent, required_tokens: u32, live_ctx: u32) {
    match event {
        CtxEvent::Overflow => {
            OVERFLOWS.fetch_add(1, Ordering::Relaxed);
            if required_tokens > 0 {
                LAST_REQUIRED.store(required_tokens, Ordering::Relaxed);
            }
            LAST_LIVE_CTX.store(live_ctx, Ordering::Relaxed);
        }
        CtxEvent::Shrink => {
            SHRINKS.fetch_add(1, Ordering::Relaxed);
            LAST_LIVE_CTX.store(live_ctx, Ordering::Relaxed);
        }
        CtxEvent::Grow => {
            GROWS.fetch_add(1, Ordering::Relaxed);
            LAST_LIVE_CTX.store(live_ctx, Ordering::Relaxed);
        }
        CtxEvent::Compacted => {
            COMPACTED.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// 读数台的快照（供晶体状态 / 能力摘要 / 健康检查消费）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CtxGauge {
    pub overflows: u64,
    pub shrinks: u64,
    pub grows: u64,
    pub compacted: u64,
    pub successes: u64,
    pub last_required_tokens: u32,
    pub last_live_ctx: u32,
}

/// 记一次成功调用（压力比的分母）。
pub fn record_success() {
    SUCCESSES.fetch_add(1, Ordering::Relaxed);
}

/// 路由侧预告的需求（`nt_crystal_router` 在 route() 时把任务所需 token 数推下来）。
/// 0 = 无预告。**它是提示不是台账**：消费方必须在使用后 [`clear_required_ctx`] 归零，
/// 否则一次长任务会把「高需求」永久留在提示里，让后续所有短任务的选路都被带偏
/// （单调上界只适用于并发窗口内的取大，跨请求就是污染）。
static REQUESTED_CTX: AtomicU32 = AtomicU32::new(0);
/// 历史最大预告值（**只增不清**）：`REQUESTED_CTX` 是瞬态提示（被链构建消费掉），
/// 本字段留作「路由确实推过需求」的持久证据 —— 台账与提示不能是同一个量。
static LAST_REQUIRED_HINT: AtomicU32 = AtomicU32::new(0);

/// 推一次「本任务需要多少 token」：并发窗口内取较大者（大需求不被小需求抹掉）。
pub fn note_required_ctx(tokens: u32) {
    if tokens > 0 {
        let mut cur = LAST_REQUIRED_HINT.load(Ordering::Relaxed);
        while tokens > cur {
            match LAST_REQUIRED_HINT.compare_exchange_weak(cur, tokens, Ordering::Relaxed, Ordering::Relaxed) {
                Ok(_) => break,
                Err(actual) => cur = actual,
            }
        }
    }
    let mut cur = REQUESTED_CTX.load(Ordering::Relaxed);
    while tokens > cur {
        match REQUESTED_CTX.compare_exchange_weak(cur, tokens, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return,
            Err(actual) => cur = actual,
        }
    }
}

/// 读当前预告值。
pub fn required_ctx() -> u32 {
    REQUESTED_CTX.load(Ordering::Relaxed)
}

/// 历史最大预告值（持久证据，不随链构建归零）。
pub fn last_required_hint() -> u32 {
    LAST_REQUIRED_HINT.load(Ordering::Relaxed)
}

/// 消费掉预告值（读后归零）—— 一次请求只该被它自己 route() 时的需求影响一次。
pub fn take_required_ctx() -> u32 {
    REQUESTED_CTX.swap(0, Ordering::Relaxed)
}

/// 归还预告值（把值重新置回，用于「一次链选路要复用同一需求」的场景）。
pub fn put_required_ctx(tokens: u32) {
    if tokens > 0 {
        note_required_ctx(tokens);
    }
}

/// **测试专用串行锁**：读数台是进程内全局，并行测试会串账（本机实测：一次 `reset`
/// 后立刻被别的测试插一条溢出 ⇒ 断言绝对值即闪）。
///
/// 不放 `#[cfg(test)]`：跨 crate 的测试（`neotrix-core` 的 L1/L5 消费方）也要用
/// **同一把**锁 —— 两侧各自一把等于没有锁。生产代码不取它（只用 `record_*`/
/// `snapshot`），故对运行时零影响；`is_poisoned` 一律 `into_inner` 回落，测试不因
/// 某个测试 panic 而连锁红。
pub static GAUGE_TEST_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// 取串行锁（测试用）。
pub fn gauge_test_guard() -> std::sync::MutexGuard<'static, ()> {
    match GAUGE_TEST_LOCK.lock() {
        Ok(g) => g,
        Err(e) => e.into_inner(),
    }
}

/// **L5 → L1 的数字通道**：把对话预算（`ConversationBudget`）的三数推下来。
///
/// 为什么走这里而不是让 L1 直接 `use` L5：分层门禁 L1→L5（棘轮，`PASS 0 new`）。
/// 双方都能依赖本轻 crate ⇒ 由高层写、低层读，依赖方向合法，且**数字仍只有一个
/// 真源**（预算本体），本通道不定义任何阈值。
pub fn publish_fit_limits(last_section_bytes: usize, max_pair_bytes: usize, keep_recent: usize) {
    FIT_LAST_SECTION_BYTES.store(last_section_bytes as u32, Ordering::Relaxed);
    FIT_MAX_PAIR_BYTES.store(max_pair_bytes as u32, Ordering::Relaxed);
    FIT_KEEP_RECENT.store(keep_recent as u32, Ordering::Relaxed);
}

/// 读「装窗」口径；未发布 ⇒ `None`（读侧自行兜底，不在此编数字）。
pub fn fit_limits() -> Option<(usize, usize, usize)> {
    let last = FIT_LAST_SECTION_BYTES.load(Ordering::Relaxed) as usize;
    let pair = FIT_MAX_PAIR_BYTES.load(Ordering::Relaxed) as usize;
    let keep = FIT_KEEP_RECENT.load(Ordering::Relaxed) as usize;
    if last == 0 || pair == 0 || keep == 0 {
        return None;
    }
    Some((last, pair, keep))
}

impl CtxGauge {
    /// 读当前计数（进程内快照）。
    pub fn snapshot() -> Self {
        Self {
            overflows: OVERFLOWS.load(Ordering::Relaxed),
            shrinks: SHRINKS.load(Ordering::Relaxed),
            grows: GROWS.load(Ordering::Relaxed),
            compacted: COMPACTED.load(Ordering::Relaxed),
            successes: SUCCESSES.load(Ordering::Relaxed),
            last_required_tokens: LAST_REQUIRED.load(Ordering::Relaxed),
            last_live_ctx: LAST_LIVE_CTX.load(Ordering::Relaxed),
        }
    }

    /// 窗口压力 0..1：由**事件比例**推，不由猜测推。
    ///
    /// 判据：溢出次数相对成功调用数的占比。分母为 0（从未记过成功）⇒ 0.0
    /// —— 「没数据」必须读成「无压力证据」，不能读成「满压力」，否则一次冷启动
    /// 就会把自调节推去降思考预算（错归因的代价由 AGENTS.md 2026-10-14 记录过）。
    ///
    /// `successes` 由调用方提供（网关侧才有成功计数；本台不越界去拿）。
    pub fn pressure_ratio(&self, successes: u64) -> f64 {
        let total = successes.saturating_add(self.overflows);
        if total == 0 {
            return 0.0;
        }
        (self.overflows as f64 / total as f64).clamp(0.0, 1.0)
    }

    /// 是否需要「让对话不中断」的主动作：溢出过至少一次。
    /// 用布尔量而不是阈值，是为了让**判据留在消费方**（晶体自调节自己决定多快动）。
    pub fn has_overflowed(&self) -> bool {
        self.overflows > 0
    }

    /// 最后一次溢出时，需求比当时的窗口大多少（token）。
    /// 无溢出记录 ⇒ `None`（不编一个差值出来）。
    pub fn required_over_live(&self) -> Option<u32> {
        if self.last_required_tokens == 0 || self.last_live_ctx == 0 {
            return None;
        }
        Some(self.last_required_tokens.saturating_sub(self.last_live_ctx))
    }
}

/// 复位（**只给测试用**）：生产代码不许清零真实台账 —— 计数「归零」会让下一个
/// 读它的人以为没问题。故 `pub` 但命名自证用途。
pub fn reset_for_tests() {
    OVERFLOWS.store(0, Ordering::Relaxed);
    SHRINKS.store(0, Ordering::Relaxed);
    GROWS.store(0, Ordering::Relaxed);
    COMPACTED.store(0, Ordering::Relaxed);
    SUCCESSES.store(0, Ordering::Relaxed);
    FIT_LAST_SECTION_BYTES.store(0, Ordering::Relaxed);
    FIT_MAX_PAIR_BYTES.store(0, Ordering::Relaxed);
    FIT_KEEP_RECENT.store(0, Ordering::Relaxed);
    LAST_REQUIRED.store(0, Ordering::Relaxed);
    LAST_LIVE_CTX.store(0, Ordering::Relaxed);
    REQUESTED_CTX.store(0, Ordering::Relaxed);
    LAST_REQUIRED_HINT.store(0, Ordering::Relaxed);
}

#[cfg(test)]
mod ctx_gauge_tests {
    use super::*;

    /// 读数台是**全局**的 ⇒ 测试之间会串账。本模块的测试用「只看单调增长」的
    /// 断言形态，不去断言绝对值（断言绝对值 = 换台机器/并行跑就红）。
    #[test]
    fn fit_limits_channel_roundtrip_and_absence() {
        let _g = gauge_test_guard();
        reset_for_tests();
        assert_eq!(fit_limits(), None, "未发布 ⇒ None（读侧自行兜底）");
        publish_fit_limits(51_200, 16_384, 3);
        assert_eq!(fit_limits(), Some((51_200, 16_384, 3)));
        // 任一为 0 ⇒ 视为未发布（不许把 0 当成合法预算）
        publish_fit_limits(0, 16_384, 3);
        assert_eq!(fit_limits(), None);
        reset_for_tests();
    }

    #[test]
    fn snapshot_monotonic_after_record() {
        let _g = gauge_test_guard();
        let before = CtxGauge::snapshot();
        record(CtxEvent::Overflow, 40_000, 32_768);
        let after = CtxGauge::snapshot();
        assert_eq!(after.overflows, before.overflows + 1, "溢出计数必须 +1");
        assert_eq!(after.last_required_tokens, 40_000, "最后一次需求要被记下");
        assert_eq!(after.last_live_ctx, 32_768);
        assert_eq!(after.required_over_live(), Some(7_232), "需求−窗口 = 缺口");
        assert!(after.has_overflowed());
    }

    #[test]
    fn counters_are_separate_and_zero_required_does_not_clobber() {
        let _g = gauge_test_guard();
        let before = CtxGauge::snapshot();
        record(CtxEvent::Shrink, 0, 16_384);
        record(CtxEvent::Grow, 0, 32_768);
        record(CtxEvent::Compacted, 0, 0);
        let after = CtxGauge::snapshot();
        assert_eq!(after.shrinks, before.shrinks + 1);
        assert_eq!(after.grows, before.grows + 1);
        assert_eq!(after.compacted, before.compacted + 1);
        // required=0 不得把「最后一次需求」抹成 0（那是抹掉证据）
        assert_eq!(after.last_required_tokens, before.last_required_tokens);
    }

    #[test]
    fn pressure_ratio_is_honest_about_no_data() {
        let g = CtxGauge { overflows: 0, ..Default::default() };
        assert_eq!(g.pressure_ratio(0), 0.0, "无数据 ⇒ 无压力证据，不是满压力");
        assert!(!g.has_overflowed());
        assert_eq!(g.required_over_live(), None, "没溢出过就没有缺口可报");
        let hot = CtxGauge { overflows: 2, ..Default::default() };
        assert!((hot.pressure_ratio(8) - 0.2).abs() < 1e-9, "2/(8+2)=0.2");
        // 溢出多于成功也不会 >1（夹紧，供 UI/自调节直接当比例用）
        let flooded = CtxGauge { overflows: 10, ..Default::default() };
        assert_eq!(flooded.pressure_ratio(1), 1.0_f64.min(flooded.pressure_ratio(1)));
        assert!(flooded.pressure_ratio(1) <= 1.0);
    }

    #[test]
    fn required_ctx_hint_only_moves_up_and_resets() {
        let _g = gauge_test_guard();
        reset_for_tests();
        assert_eq!(required_ctx(), 0, "未预告 ⇒ 0（读侧不得当成需求 0 之外的含义）");
        note_required_ctx(40_000);
        assert_eq!(required_ctx(), 40_000);
        // 更小的需求不许把提示压回去（两个任务并行时，大需求不能被小需求抹掉）
        note_required_ctx(1_000);
        assert_eq!(required_ctx(), 40_000);
        note_required_ctx(80_000);
        assert_eq!(required_ctx(), 80_000);
        // take = 读后归零（提示只作用一次请求；跨请求留着就是污染）
        assert_eq!(take_required_ctx(), 80_000);
        assert_eq!(required_ctx(), 0, "take 之后必须归零");
        // put 不许把 0 写成提示值（0 = 无预告）
        put_required_ctx(0);
        assert_eq!(required_ctx(), 0);
        put_required_ctx(5);
        assert_eq!(required_ctx(), 5);
        reset_for_tests();
        assert_eq!(required_ctx(), 0);
    }

    #[test]
    fn event_labels_are_stable_for_ledgers() {
        // 出口账/交接文档按这些字符串匹配 ⇒ 改名是破坏性变更，锁死。
        assert_eq!(CtxEvent::Overflow.as_str(), "overflow");
        assert_eq!(CtxEvent::Shrink.as_str(), "shrink");
        assert_eq!(CtxEvent::Grow.as_str(), "grow");
        assert_eq!(CtxEvent::Compacted.as_str(), "compacted");
    }

    #[test]
    fn reset_for_tests_clears_everything() {
        let _g = gauge_test_guard();
        // 活夹具：先记一条再复位，必须全 0（复位逻辑漏一个字段即红）。
        record(CtxEvent::Overflow, 9, 8);
        record_success();
        reset_for_tests();
        let g = CtxGauge::snapshot();
        assert_eq!(g, CtxGauge::default(), "复位后必须完全归零");
    }
}

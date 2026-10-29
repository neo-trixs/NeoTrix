//! `nt_context_pressure` — 晶体侧的**上下文压力消费者**（2026-10-29）。
//!
//! ## 闭环位置
//!
//! ```text
//! GatewayV2(L1) 溢出 ──记帐──▶ nt_ctx_gauge(neotrix-neobot) ──读数──▶ 本模块(L5)
//!        ▲                                                            │
//!        └── ConversationBudget 数字推下去（publish_fit_limits） ◀────┘
//! ```
//!
//! 分层合法：L5 读低层（允许），L1 永不引用 L5 —— 通道住在双方共同依赖的轻 crate
//! `neotrix-neobot`（同 `nt_llama` 下沉的理由）。
//!
//! ## 本模块做三件事
//!
//! 1. **推口径**：把 `ConversationBudget` 的三数（末段/单条/保留段）推给 L1 的
//!    「装窗」逻辑 ⇒ 出口压缩与对话预算共用**同一份数字**，不造第二真源。
//! 2. **读压力**：`context_pressure()` = 溢出占比 + 窗口占位（0..1），写进
//!    `CrystalState::capabilities["context_pressure"]`（能力坐标系既有字段，
//!    不新增持久结构 ⇒ 不动 schema、不动 save/load）。
//! 3. **给判据**：`regulation_directive()` 把压力翻译成自属语（下调思考预算 /
//!    提高压缩频率 / 扩窗请求），由 `nt_self_regulation`、`nt_awaken_loop` 消费。
//!
//! ⚠️ 诚实边界：压力**由事件推**，无事件 ⇒ 压力 0（「没数据」不等于「满压力」）。
//! 本机是否真跑过 llama-server 由 `llama_available()` 如实上报，不假称。

use neotrix_neobot::nt_ctx_gauge::{self, CtxGauge};
use neotrix_neobot::nt_llama;

use super::crystal_state::CrystalState;
// 边界修复（G1）：`ConversationBudget` 已在 `mod.rs:133` 经顶层重导出
// （`pub use …nt_conversation_budget::{BudgetPressure, ConversationBudget}`）提到 L5 顶层，
// 内核文件禁止回指插件子树（门强制）。改走顶层重导出路径，零 API 破坏。
use super::ConversationBudget;

/// 能力坐标系里的压力键名（写死单点，消费方按此读）。
pub const CONTEXT_PRESSURE_KEY: &str = "context_pressure";

/// 压力读数（全来自事件计数与实时窗口，无估计成分）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ContextPressure {
    /// 0..1：溢出 ÷（成功 + 溢出）。无数据 ⇒ 0。
    pub ratio: f64,
    /// 生效窗口占天花板的比例（0..1）。未知窗口 ⇒ 0。
    pub ctx_utilisation: f64,
    /// 最后一次溢出时「需求 − 窗口」的缺口（token）。无 ⇒ 0。
    pub deficit_tokens: u32,
    /// 读数台原始快照（留给台账/解释层用，不重复实现计数）。
    pub gauge: CtxGauge,
}

impl ContextPressure {
    /// 是否需要「主动作」（压缩更勤 / 降思考预算 / 扩窗）。
    ///
    /// 判据：溢出至少发生过 **且** 占比过 5%。只看发生过不够 —— 一次偶发溢出
    /// （例如用户手动塞进一段超长文本）不该让晶体长期降配。
    pub fn needs_action(&self) -> bool {
        self.gauge.overflows > 0 && self.ratio >= 0.05
    }
}

/// 读当前压力。纯读，不改任何状态。
pub fn context_pressure() -> ContextPressure {
    let gauge = CtxGauge::snapshot();
    let ratio = gauge.pressure_ratio(gauge.successes);
    let live = nt_llama::live_ctx_tokens();
    let max = nt_llama::live_max_ctx().max(live);
    let ctx_utilisation = if max > 0 { (live as f64 / max as f64).clamp(0.0, 1.0) } else { 0.0 };
    ContextPressure {
        ratio,
        ctx_utilisation,
        deficit_tokens: gauge.required_over_live().unwrap_or(0),
        gauge,
    }
}

/// 把对话预算推给 L1 的「装窗」逻辑（出口压缩与预算共用同一份数字）。
///
/// 幂等：每次调用覆盖为当前档 ⇒ 预算换档（global/assistant）后调一次即生效。
pub fn publish_budget_limits(budget: &ConversationBudget) {
    nt_ctx_gauge::publish_fit_limits(
        budget.last_section_bytes,
        budget.max_pair_bytes,
        budget.keep_qa_sections.max(1),
    );
}

/// 缺省推档：assistant 档（保 3 段近史）—— 对话场景比 global 更吃「保留最近」。
pub fn publish_default_limits() {
    publish_budget_limits(&ConversationBudget::assistant());
}

/// 写进晶体状态（能力坐标系）。`&mut` 而非内部锁：与 `advance_tick`/`remember`
/// 同形态，调用方持写权 ⇒ 不假造共享可变性。
pub fn record_in_state(state: &mut CrystalState, p: &ContextPressure) {
    state.capabilities.insert(CONTEXT_PRESSURE_KEY.to_string(), p.ratio);
}

/// 自调节指令（供 `nt_self_regulation` / `nt_awaken_loop` 消费）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PressureDirective {
    /// 无压力证据：不动。
    None,
    /// 有溢出但占比低：提高出口压缩频率（先压请求，别急着降配）。
    CompactMore,
    /// 压力高且窗口已顶到天花板：下调思考预算（thinking 最吃窗口）。
    TrimThinkingBudget,
    /// 缺口超过当前窗口的一半：申请扩窗（本地才有旋钮）。
    RequestGrow,
}

impl PressureDirective {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::CompactMore => "compact-more",
            Self::TrimThinkingBudget => "trim-thinking",
            Self::RequestGrow => "request-grow",
        }
    }
}

/// 压力 ⇒ 指令。
///
/// 顺序刻意是「先便宜的招」：压缩请求 ≪ 降思考预算 ≪ 重启换窗口。
/// 探针：把 `RequestGrow` 条件挪到最前 ⇒ `low_pressure_prefers_compacting` 变红
/// （我们会为一次偶发溢出就重启 llama-server）。
pub fn regulation_directive(p: &ContextPressure) -> PressureDirective {
    if !p.needs_action() {
        return PressureDirective::None;
    }
    if p.deficit_tokens > 0 && p.gauge.last_live_ctx > 0 && p.deficit_tokens > p.gauge.last_live_ctx / 2 {
        return PressureDirective::RequestGrow;
    }
    if p.ctx_utilisation >= 0.95 {
        return PressureDirective::TrimThinkingBudget;
    }
    PressureDirective::CompactMore
}

/// `nt_awaken_loop` 每 tick 的健康检查：动态窗口档位必须自洽。
///
/// 返回 `Err(描述)` ⇒ tick 侧按 WARN 处理（不 panic、不改配置）：健康检查发现
/// 不自洽时**报告**才是本分，自作主张改窗口会把一次读数抖动变成重启风暴。
pub fn dynamic_ctx_health() -> Result<&'static str, String> {
    let live = nt_llama::live_ctx_tokens();
    if live == 0 {
        // 本进程从未起过本地服务：不是「坏了」，是「没这回事」 ⇒ 如实报 not-running。
        return Ok("not-running");
    }
    // 启动阶梯可以把服务压到 CTX_FLOOR 之下（残窗也比起不来强），故这里用**启动**
    // 底线判异常，而不是用运行底线 —— 用错底线会让一次合法的低档启动被报成故障。
    if live < nt_llama::CTX_BOOT_FLOOR {
        return Err(format!("live ctx {live} below boot floor {}", nt_llama::CTX_BOOT_FLOOR));
    }
    let max = nt_llama::live_max_ctx();
    if max > 0 && live > max {
        return Err(format!("live ctx {live} exceeds published ceiling {max}"));
    }
    Ok("ok")
}

/// 一句话摘要（供 `capabilities` 展示 / 交接台账）。
pub fn describe_pressure() -> String {
    let p = context_pressure();
    format!(
        "context pressure {:.2} (overflows={} successes={} shrinks={} grows={}) live/max={}/{} directive={}",
        p.ratio,
        p.gauge.overflows,
        p.gauge.successes,
        p.gauge.shrinks,
        p.gauge.grows,
        nt_llama::live_ctx_tokens(),
        nt_llama::live_max_ctx(),
        regulation_directive(&p).as_str(),
    )
}

#[cfg(test)]
mod context_pressure_tests {
    use super::*;
    use neotrix_neobot::nt_ctx_gauge::CtxEvent;

    #[test]
    fn no_events_means_no_pressure_not_maximum() {
        // 用纯函数形态验证语义（不依赖全局读数 ⇒ 并行不串账）：
        // 「没数据」必须读成 0 压力，不能读成满压力。
        let empty = CtxGauge::default();
        assert_eq!(empty.pressure_ratio(0), 0.0, "无数据 ⇒ 无压力证据");
        let p = ContextPressure { ratio: 0.0, ctx_utilisation: 0.0, deficit_tokens: 0, gauge: empty };
        assert!(!p.needs_action());
        assert_eq!(regulation_directive(&p), PressureDirective::None);
        // 摘要只验形式（内容含全局计数，不断言绝对值）
        let s = describe_pressure();
        assert!(s.contains("context pressure") && s.contains("directive="), "{s}");
    }

    #[test]
    fn low_pressure_prefers_compacting_over_growing() {
        let _g = nt_ctx_gauge::gauge_test_guard();
        // 探针：把 RequestGrow 的条件挪到最前 ⇒ 本测试红（一次偶发溢出就重启服务）
        nt_ctx_gauge::reset_for_tests();
        for _ in 0..15 {
            nt_ctx_gauge::record_success();
        }
        nt_ctx_gauge::record(CtxEvent::Overflow, 20_000, 16_384);
        let p = context_pressure();
        assert!(p.needs_action(), "占比 1/16=6.25% 应触发：{p:?}");
        // 缺口 3616 < 16384/2 ⇒ 不该申请扩窗
        assert_eq!(regulation_directive(&p), PressureDirective::CompactMore, "{p:?}");
    }

    #[test]
    fn big_deficit_asks_for_grow() {
        let _g = nt_ctx_gauge::gauge_test_guard();
        nt_ctx_gauge::reset_for_tests();
        nt_ctx_gauge::record_success();
        nt_ctx_gauge::record(CtxEvent::Overflow, 60_000, 16_384);
        let p = context_pressure();
        assert_eq!(p.deficit_tokens, 43_616);
        assert_eq!(regulation_directive(&p), PressureDirective::RequestGrow);
    }

    #[test]
    fn ceiling_pinned_utilisation_trims_thinking() {
        // ctx_utilisation=1（live==max，且未取到缺口）⇒ 优先降思考预算
        let p = ContextPressure {
            ratio: 0.5,
            ctx_utilisation: 1.0,
            deficit_tokens: 0,
            gauge: CtxGauge { overflows: 1, successes: 1, last_live_ctx: 0, ..Default::default() },
        };
        assert_eq!(regulation_directive(&p), PressureDirective::TrimThinkingBudget);
    }

    #[test]
    fn budget_numbers_are_pushed_not_reinvented() {
        let _g = nt_ctx_gauge::gauge_test_guard();
        nt_ctx_gauge::reset_for_tests();
        publish_default_limits();
        // assistant 档 = (76800, 16384, 3)：证明推下来的是**预算的数字**而不是新阈值
        assert_eq!(nt_ctx_gauge::fit_limits(), Some((76_800, 16_384, 3)));
        publish_budget_limits(&ConversationBudget::global());
        assert_eq!(nt_ctx_gauge::fit_limits(), Some((51_200, 16_384, 1)));
        // keep_qa_sections=0 的极端档必须被抬到 1（保护区不能是零 ⇒ 会丢光尾巴）
        let zero_keep = ConversationBudget { keep_qa_sections: 0, ..ConversationBudget::global() };
        publish_budget_limits(&zero_keep);
        assert_eq!(nt_ctx_gauge::fit_limits(), Some((51_200, 16_384, 1)), "keep 下限 1");
        nt_ctx_gauge::reset_for_tests();
    }

    #[test]
    fn record_in_state_writes_the_single_key() {
        let mut state = CrystalState::new("pressure-test");
        let p = ContextPressure { ratio: 0.25, ctx_utilisation: 0.5, deficit_tokens: 7, gauge: CtxGauge::default() };
        record_in_state(&mut state, &p);
        assert_eq!(state.capabilities.get(CONTEXT_PRESSURE_KEY), Some(&0.25));
        // 探针：把 record_in_state 变成空函数 ⇒ 本断言红（写了但没人读=死字段）
    }

    #[test]
    fn health_check_reports_absence_not_failure() {
        // 本机多半没在跑 llama-server ⇒ 必须是 Ok("not-running")，不是 Err
        // （把「没跑」判成「坏了」会让 tick 每 30s 报一次假警）。
        let r = dynamic_ctx_health();
        assert!(r.is_ok(), "无服务不得判失败：{r:?}");
    }

    #[test]
    fn directive_labels_are_stable() {
        assert_eq!(PressureDirective::CompactMore.as_str(), "compact-more");
        assert_eq!(PressureDirective::TrimThinkingBudget.as_str(), "trim-thinking");
        assert_eq!(PressureDirective::RequestGrow.as_str(), "request-grow");
        assert_eq!(PressureDirective::None.as_str(), "none");
    }
}

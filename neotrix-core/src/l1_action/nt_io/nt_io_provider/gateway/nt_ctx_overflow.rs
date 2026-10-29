//! `nt_ctx_overflow` — `context_length_exceeded` 的**窗口侧反应**（2026-10-29）。
//!
//! ## 为什么存在（目标：对话不因窗口中断）
//!
//! 溢出此前只有两条出路：进 `RecoveryOrchestrator` 的通用重试，或换 provider 走
//! `attempt_aggressive_retry`。两条都**不碰窗口**：同一个请求换个云 provider 照样
//! 超；本地 llama-server 的 `--ctx-size` 一动不动 ⇒「被 context_length_exceeded
//! 打断」在网关层是无解的。
//!
//! 本模块补第三条出路，按代价从低到高：
//!
//! ```text
//! 溢出 ⇒ ① 压请求（shrink_request_to_fit：最近 N 条 + system 是保护线）
//!        ② 压不进且本地天花板有余量 ⇒ 扩窗（重启 llama-server 换 --ctx-size）
//!        ③ 已在天花板 ⇒ 缩一档保服务活着，并按新窗重压
//!        ④ 非本地 provider ⇒ 只做请求侧压缩（远端窗口不是我们的旋钮）
//! ```
//!
//! 产物是**一个更小的请求**（`Option<LlmRequest>`），重试由调用方（fallback 链）
//! 用既有路径完成 —— 本模块不自己发请求，因此不复制网关的记账/缓存/遥测逻辑。
//!
//! ## 分层
//!
//! 只依赖 L1 同层 + 轻 crate `neotrix-neobot`（`nt_llama` / `nt_ctx_gauge`）。
//! ⛔ 不引 L5：晶体要吃这份事实走 `nt_ctx_gauge` 读数台（低层写、高层读），
//! 分层门（`check-layer-deps.sh --strict`）是棘轮，`PASS 0 new` 不许破。
//!
//! ## 可测性
//!
//! [`plan`] 与 [`recover_local`] 是纯判据（不碰进程）；只有 [`recover`] 会动
//! llama-server。单测覆盖全部分支与压缩底线；真机重启路径由交接文档的实机验收
//! 覆盖（本文件不假称跑过真机）。

use neotrix_neobot::nt_ctx_gauge::{self, CtxEvent};
use neotrix_neobot::nt_error::{classify_engine_failure, EngineFailureKind};
use neotrix_neobot::nt_llama;

use crate::l1_action::nt_core_llm::{DataTrust, LlmError, LlmRequest};
use crate::l1_action::nt_io::nt_io_provider::common::privacy_guard::trust_from_name;
use crate::l1_action::nt_io::nt_io_provider::gateway::nt_context_shrink::{
    shrink_request_to_fit, FitLimits,
};

/// 溢出后该做什么（纯判据的产物）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CtxAction {
    /// 请求压完就装得下 ⇒ 用压后的请求重试同一 provider。
    RetryShrunk,
    /// 压了仍装不下，但本地天花板有余量 ⇒ 先扩窗再按新窗压。
    GrowThenRetry,
    /// 已在天花板 ⇒ 缩一档保命，并按新窗重压。
    ShrinkForSurvival,
    /// 非本地 provider ⇒ 只压一次请求，不动窗口。
    HandBack,
}

impl CtxAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::RetryShrunk => "retry-shrunk",
            Self::GrowThenRetry => "grow-then-retry",
            Self::ShrinkForSurvival => "shrink-for-survival",
            Self::HandBack => "hand-back",
        }
    }
}

/// 判据输入：全是**现场事实**，不是猜测。
#[derive(Debug, Clone, Copy)]
pub struct OverflowFacts {
    /// 该 provider 是否本地（`DataTrust::Trusted` = 本地端点）。
    pub local: bool,
    /// 压缩后是否已装进目标窗口。
    pub fits_after_shrink: bool,
    /// 本地当前生效窗口（非本地传 0）。
    pub live_ctx: u32,
    /// 本地窗口天花板（非本地传 0）。
    pub max_ctx: u32,
    /// 压缩后的估算需求。
    pub required: u32,
}

/// 纯判据：给事实，出动作。
///
/// 探针：删掉 `!f.local` 分支 ⇒ `cloud_never_gets_window_surgery` 变红（我们会
/// 去「扩」一个根本改不动的远端窗口）。
pub fn plan(f: &OverflowFacts) -> CtxAction {
    if f.fits_after_shrink {
        return CtxAction::RetryShrunk;
    }
    if !f.local {
        return CtxAction::HandBack;
    }
    if f.live_ctx >= f.max_ctx {
        // 天花板已给满：剩下的缺口只能靠缩窗保命 + 交回调用方摘要
        return CtxAction::ShrinkForSurvival;
    }
    // 还有余量 ⇒ 扩（哪怕需求超过天花板也先给到天花板，尽力而为）
    CtxAction::GrowThenRetry
}

/// 这条错误是不是「窗口装不下」？
///
/// 复用 `neotrix_neobot::nt_error::classify_engine_failure`（唯一分类真源，含
/// context_length_exceeded / maximum context / prompt is too long 等 7 条词形），
/// 不在此抄第二份关键词表（复制即漂移源）。
pub fn is_context_overflow(err: &LlmError) -> bool {
    classify_engine_failure(&err.to_string()) == EngineFailureKind::ContextOverflow
}

/// 「装窗」口径：优先用 L5 推下来的预算数字，未发布 ⇒ 兜底档（数字同源）。
fn limits() -> FitLimits {
    match nt_ctx_gauge::fit_limits() {
        Some((last, pair, keep)) => {
            FitLimits { last_section_bytes: last, max_pair_bytes: pair, keep_recent: keep }
        }
        None => FitLimits::fallback(),
    }
}

/// 纯函数段：按给定窗口把请求压进去。返回（压后的请求, 是否装得下, 估算）。
pub fn fit_to_window(request: &LlmRequest, target: u32) -> (LlmRequest, bool, u32) {
    let (shrunk, report) = shrink_request_to_fit(request, target, limits());
    (shrunk, report.fits, report.est_tokens)
}

/// 溢出反应：压请求 →（本地）扩窗/缩窗 → 给出**可直接重试的请求**。
///
/// 返回 `None` = 窗口侧已无能为力（底线 + 天花板都到了），调用方按原错误走
/// fallback / 摘要。返回 `Some(req)` = 用这个请求重试同一 provider。
///
/// 只此一次：本模块不做循环（fallback 链已有重试语义，这里再循环会把一次溢出
/// 放大成 N 次 llama-server 重启）。
pub async fn recover(
    provider_name: &str,
    request: &LlmRequest,
    err: &LlmError,
) -> Option<LlmRequest> {
    if !is_context_overflow(err) {
        return None;
    }
    let local = matches!(trust_from_name(provider_name), DataTrust::Trusted);
    let live_ctx = if local { nt_llama::live_ctx_tokens() } else { 0 };
    let max_ctx = if local { nt_llama::live_max_ctx().max(live_ctx) } else { 0 };

    // ① 先按现窗压
    let target = if local && live_ctx > 0 { live_ctx } else { nt_llama::CTX_FLOOR };
    let (shrunk, fits, required) = fit_to_window(request, target);
    nt_ctx_gauge::record(CtxEvent::Compacted, 0, 0);
    let action = plan(&OverflowFacts {
        local,
        fits_after_shrink: fits,
        live_ctx,
        max_ctx,
        required,
    });
    log::info!(
        "[ctx-overflow] provider={} action={} required={} live={} max={} target={}",
        provider_name, action.as_str(), required, live_ctx, max_ctx, target
    );

    match action {
        CtxAction::RetryShrunk => Some(shrunk),
        CtxAction::HandBack => {
            nt_ctx_gauge::record(CtxEvent::Overflow, required, 0);
            // 远端：只给一次压缩机会，压完仍装不下就交回（不假称能改远端窗口）
            (!fits).then_some(shrunk)
        }
        CtxAction::GrowThenRetry => {
            nt_ctx_gauge::record(CtxEvent::Overflow, required, live_ctx);
            let mgr = nt_llama::global_manager();
            let grown = mgr.grow_ctx_for_request(required).await.unwrap_or(live_ctx);
            if grown > live_ctx {
                nt_ctx_gauge::record(CtxEvent::Grow, 0, grown);
                // 窗口变大 ⇒ 按新窗重压（少丢内容）
                let (again, fits2, _) = fit_to_window(request, grown);
                log::info!("[ctx-overflow] grew ctx {live_ctx} -> {grown}, refit fits={fits2}");
                return Some(again);
            }
            // 扩窗失败（配置回滚/起不来）⇒ 交回压缩后的版本试一次
            Some(shrunk)
        }
        CtxAction::ShrinkForSurvival => {
            nt_ctx_gauge::record(CtxEvent::Overflow, required, live_ctx);
            let mgr = nt_llama::global_manager();
            match mgr.shrink_ctx_once().await {
                Some(next) => {
                    nt_ctx_gauge::record(CtxEvent::Shrink, 0, next);
                    let (again, _, _) = fit_to_window(request, next);
                    log::warn!(
                        "[ctx-overflow] at ceiling; shrank ctx {live_ctx} -> {next} to keep serving"
                    );
                    Some(again)
                }
                // 已在底线 ⇒ 窗口侧无解，交回调用方（摘要/换模型）
                None => None,
            }
        }
    }
}

#[cfg(test)]
mod ctx_overflow_tests {
    use super::*;
    use crate::l1_action::nt_core_llm::Message;

    #[test]
    fn fits_means_retry_shrunk_even_for_cloud() {
        for local in [true, false] {
            let a = plan(&OverflowFacts {
                local,
                fits_after_shrink: true,
                live_ctx: 8192,
                max_ctx: 262_144,
                required: 6000,
            });
            assert_eq!(a, CtxAction::RetryShrunk, "local={local}");
        }
    }

    #[test]
    fn cloud_never_gets_window_surgery() {
        let a = plan(&OverflowFacts {
            local: false,
            fits_after_shrink: false,
            live_ctx: 0,
            max_ctx: 0,
            required: 999_999,
        });
        assert_eq!(a, CtxAction::HandBack, "远端窗口不是我们的旋钮");
    }

    #[test]
    fn room_under_ceiling_grows() {
        let a = plan(&OverflowFacts {
            local: true,
            fits_after_shrink: false,
            live_ctx: 32_768,
            max_ctx: 262_144,
            required: 65_536,
        });
        assert_eq!(a, CtxAction::GrowThenRetry, "天花板有余量必须扩窗");
    }

    #[test]
    fn at_ceiling_shrinks_for_survival() {
        let a = plan(&OverflowFacts {
            local: true,
            fits_after_shrink: false,
            live_ctx: 262_144,
            max_ctx: 262_144,
            required: 400_000,
        });
        assert_eq!(a, CtxAction::ShrinkForSurvival, "已在天花板 ⇒ 不许再扩");
    }

    #[test]
    fn max_ctx_unknown_falls_back_to_survival_not_infinite_grow() {
        // live 与 max 都是 0（本进程从未起过服务）⇒ 不得判成「可扩」
        let a = plan(&OverflowFacts {
            local: true,
            fits_after_shrink: false,
            live_ctx: 0,
            max_ctx: 0,
            required: 50_000,
        });
        assert_eq!(a, CtxAction::ShrinkForSurvival, "无天花板信息 ⇒ 不许假装能扩");
    }

    #[test]
    fn overflow_detection_reuses_canonical_classifier() {
        assert!(is_context_overflow(&LlmError::Unknown(
            "context_length_exceeded: prompt is too long".into()
        )));
        assert!(is_context_overflow(&LlmError::Server(
            "maximum context length is 4096 tokens".into()
        )));
        assert!(!is_context_overflow(&LlmError::Unknown(
            "Error 429: rate limit exceeded".into()
        )), "限流不得被当成溢出（否则会被误缩窗）");
        assert!(!is_context_overflow(&LlmError::Authentication("bad key".into())));
    }

    #[test]
    fn limits_prefers_pushed_budget_over_fallback() {
        let _g = nt_ctx_gauge::gauge_test_guard();
        nt_ctx_gauge::reset_for_tests();
        let fb = limits();
        assert_eq!(
            (fb.last_section_bytes, fb.max_pair_bytes, fb.keep_recent),
            (51_200, 16_384, 1),
            "未发布 ⇒ 兜底档"
        );
        // 发布后 ⇒ 读 L5 推下来的数字（证明这是通道而不是硬编码）
        nt_ctx_gauge::publish_fit_limits(76_800, 16_384, 3);
        let got = limits();
        assert_eq!(got.keep_recent, 3, "必须消费 keep_qa_sections");
        assert_eq!(got.last_section_bytes, 76_800);
        nt_ctx_gauge::reset_for_tests();
    }

    #[test]
    fn fit_to_window_keeps_the_load_bearing_tail() {
        let _g = nt_ctx_gauge::gauge_test_guard();
        // 底线保障：system + 最近 2 条永不动（数字口径来自 L5 预算）
        nt_ctx_gauge::reset_for_tests();
        nt_ctx_gauge::publish_fit_limits(51_200, 1_000, 2);
        let mut r = LlmRequest::new("llamacpp/m", "seed");
        r.messages.clear();
        r.messages.push(Message::system("SYSTEM-ANCHOR"));
        for i in 0..8 {
            r.messages.push(Message::user(format!("u{i}{}", "x".repeat(3_000))));
            r.messages.push(Message::new(crate::l1_action::nt_core_llm::Role::Assistant, format!("a{i}{}", "y".repeat(3_000))));
        }
        r.max_tokens = 64;
        let (out, fits, est) = fit_to_window(&r, 2_000);
        assert!(fits, "压完必须装得下（est={est}）");
        assert!(out.messages.iter().any(|m| m.role == crate::l1_action::nt_core_llm::Role::System), "system 不许丢");
        let last = out.messages.last().map(|m| m.content.clone()).unwrap_or_default();
        assert!(last.starts_with("a7"), "最近一条必须是原样的尾巴，实得 {last}");
        nt_ctx_gauge::reset_for_tests();
    }

    #[test]
    fn fit_to_window_reports_honestly_when_impossible() {
        let _g = nt_ctx_gauge::gauge_test_guard();
        // 目标窗口小于「system + 保护区」⇒ fits=false（不假绿）
        nt_ctx_gauge::reset_for_tests();
        let mut r = LlmRequest::new("llamacpp/m", "seed");
        r.messages.clear();
        r.messages.push(Message::system("s"));
        r.messages.push(Message::user("u".repeat(80_000)));
        r.max_tokens = 64;
        let (_out, rep) = shrink_request_to_fit(&r, 1, FitLimits::fallback());
        let (fits, est) = (rep.fits, rep.est_tokens);
        assert!(!fits, "装不下必须报 false");
        assert!(est > 1, "估算须如实反映剩余：{est}");
    }

    #[test]
    fn action_labels_are_stable_for_egress_ledger() {
        assert_eq!(CtxAction::RetryShrunk.as_str(), "retry-shrunk");
        assert_eq!(CtxAction::GrowThenRetry.as_str(), "grow-then-retry");
        assert_eq!(CtxAction::ShrinkForSurvival.as_str(), "shrink-for-survival");
        assert_eq!(CtxAction::HandBack.as_str(), "hand-back");
    }

    #[test]
    fn section_limit_never_exceeds_last_section_bytes() {
        // 底线保障：末段（最近 keep_recent 条）字节数 ≤ last_section_bytes，且
        // 最后一条（当前请求）绝不丢。
        let mut r = LlmRequest::new("m", "tail-kept");
        r.messages.clear();
        r.messages.push(Message::system("S".repeat(200)));
        for i in 0..6 {
            r.messages.push(Message::user(format!("u{i}{}", "x".repeat(2_000))));
        }
        r.max_tokens = 64;
        let (out, rep) = shrink_request_to_fit(
            &r,
            4_000,
            FitLimits {
                last_section_bytes: 2_500,
                max_pair_bytes: 10_000,
                keep_recent: 3,
            },
        );
        // 旧版本此处断言 `tail` 里含 "tail-kept" —— 但那个串在 `messages.clear()`
        // 时已被清掉，永不可能出现（死断言，2026-10-29 修）。真实契约是：
        //   ① 最后一条（当前请求 u5）绝不丢；
        //   ② 原保护区（u3/u4/u5）**幸存部分**的字节数 ≤ last_section_bytes；
        //   ③ 触到末段上限必须留痕。
        let last = out.messages.last().map(|m| m.content.clone()).unwrap_or_default();
        assert!(last.starts_with("u5"), "当前请求（末条）必须原样保留，实得 {:?}", &last[..last.len().min(8)]);
        let surviving_tail_bytes: usize = out
            .messages
            .iter()
            .filter(|m| {
                let c = m.content.as_str();
                c.starts_with("u3") || c.starts_with("u4") || c.starts_with("u5")
            })
            .map(|m| m.content.len())
            .sum();
        assert!(
            surviving_tail_bytes <= 2_512,
            "末段幸存字节 ≤ last_section_bytes(+协议开销)，实得 {surviving_tail_bytes}；报告 {:?}",
            rep.protected_hits
        );
        assert!(
            rep.protected_hits >= 1,
            "触到末段上限必须留痕：{rep:?}"
        );
    }
}

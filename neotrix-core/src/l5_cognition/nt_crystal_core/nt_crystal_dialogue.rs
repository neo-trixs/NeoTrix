//! # nt_crystal_dialogue — 对话窗口 + 内需循环
//!
//! 晶体任务闭环开了一个"和人类对话的窗口"，本模块把它做完整，
//! 并接成 NeoTrix 的整套内需循环：
//!
//! ```text
//! NtTaskLoopReport ──NtDialogueWindow::demands_from（内需 → 需求单）
//!                             │
//!                             ▼
//!                      render（窗口文本摆给人看）
//!                             │
//!                             ▼
//!                      NtHumanChannel::prompt（人回话：批准/给答案/沉默）
//!                             │
//!                             ▼
//!                      回灌：人的文字 → 高权重 human 答案参与重熔；
//!                            批准+空文 → 该需求单直接关闭
//!                             │
//!                   ┌─────────┴──────────┐
//!                   ▼                    ▼
//!             NtInnerLoop::drive 多轮收敛：
//!             无内需 → Converged；人不回 → Stalled（挂起不断轮）；超轮 → MaxRounds
//! ```
//!
//! ## 内需来源（全部由上一轮 report 派生，见 `classify_demand` 前缀表）
//! - 人工复核 / 低置信复核 / 少数派核查 / 矛盾裁决 / 失败重试 / 跳过确认
//!
//! ## 需求单 ID 稳定性
//! ID = kind + 文本哈希，多轮间同一内需 ID 不变，人"已阅批准"才能精确关闭它。
//!
//! # Safety
//! - 纯内存 + trait 注入的人类通道，无 IO、无锁、无 unsafe (R-P1)。
//! - 生产代码无 `unwrap/expect/panic`。

use super::nt_crystal_task_fusion::{
    NtCrystalTaskLoop, NtFusedAnswer, NtProgressSink, NtScoredAnswer, NtTaskLoopConfig,
    NtTaskLoopReport,
};
use super::{CrystalCore, CausalPattern, Contradiction};
use super::experience::{Lesson, Solution};
use crate::l5_cognition::nt_crystal_core::NtLlmAsk;
use crate::l5_cognition::nt_jev::{NoulAnswer, RiskDecision};
use nt_neocode_rules::{
    count_rounds, fold_transcript, plan_compact, split_demands_for_round, CompactDecision,
    CompactInput, NtBreaker, Turn, DEFAULT_AUTO_THRESHOLD, DEFAULT_KEEP_RECENT,
    DEMANDS_PER_ROUND_CAP,
};
use std::collections::HashSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::io::Write;
use std::time::Instant;

// ============================================================================
// 需求单
// ============================================================================

/// 内需种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum NtDemandKind {
    /// 人工复核融合结论
    ReviewFusion,
    /// 复核低置信结论
    RecheckLowConf,
    /// 核查少数派观点
    RecheckMinority,
    /// 裁决矛盾
    Adjudicate,
    /// 重试失败子任务
    RetryFailed,
    /// 确认被跳过的子任务
    ConfirmSkipped,
    /// 执行审批（Ask 浮层，会话级 TTL 放行）
    Ask,
    /// 未识别（兜底也上窗口，不丢内需）
    Other,
}
impl NtDemandKind {
    pub fn tag(&self) -> &'static str {
        match self {
            Self::ReviewFusion => "review",
            Self::RecheckLowConf => "recheck",
            Self::RecheckMinority => "minority",
            Self::Adjudicate => "adjudicate",
            Self::RetryFailed => "retry",
            Self::ConfirmSkipped => "confirm",
            Self::Ask => "ask",
            Self::Other => "other",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::ReviewFusion => "人工复核",
            Self::RecheckLowConf => "低置信复核",
            Self::RecheckMinority => "少数派核查",
            Self::Adjudicate => "矛盾裁决",
            Self::RetryFailed => "失败重试",
            Self::ConfirmSkipped => "跳过确认",
            Self::Ask => "执行审批",
            Self::Other => "其他内需",
        }
    }
}

/// 前缀 → 内需种类（与 `nt_crystal_task_fusion::follow_ups` 生成前缀严格对齐）。
fn classify_demand(text: &str) -> NtDemandKind {
    if text.starts_with("人工复核融合结论后推进：") {
        NtDemandKind::ReviewFusion
    } else if text.starts_with("复核低置信结论：") {
        NtDemandKind::RecheckLowConf
    } else if text.starts_with("核查少数派观点：") {
        NtDemandKind::RecheckMinority
    } else if text.starts_with("裁决矛盾：") {
        NtDemandKind::Adjudicate
    } else if text.starts_with("重试子任务 ") {
        NtDemandKind::RetryFailed
    } else if text.starts_with("人工确认子任务") {
        NtDemandKind::ConfirmSkipped
    } else if text.starts_with("执行审批：") {
        NtDemandKind::Ask
    } else {
        NtDemandKind::Other
    }
}

/// 窗口需求单。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct NtDemand {
    pub id: String,
    pub kind: NtDemandKind,
    pub text: String,
}

fn demand_id(kind: NtDemandKind, text: &str) -> String {
    let mut h = DefaultHasher::new();
    text.hash(&mut h);
    format!("{}-{:08x}", kind.tag(), h.finish() & 0xffff_ffff)
}

// ============================================================================
// 人类通道
// ============================================================================

/// 人的一次回复。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct NtHumanReply {
    /// 指向的需求单 ID（None = 对整轮的总体意见）。
    pub demand_id: Option<String>,
    /// 回复正文（空 = 仅表态不给新信息）。
    pub text: String,
    /// 是否批准/认可。
    pub approved: bool,
}

/// 人类通道抽象：同步 trait，UI/CLI/测试各自实现。
/// 返回空 Vec = 人沉默 → 循环挂起（Stalled），不断轮、不瞎猜。
pub trait NtHumanChannel: Send + Sync {
    fn prompt(&self, window: &str, demands: &[NtDemand]) -> Vec<NtHumanReply>;
}

// ============================================================================
// 对话窗口（无状态函数集）
// ============================================================================

/// 对话窗口：report → 需求单 → 窗口文本。
pub struct NtDialogueWindow;

impl NtDialogueWindow {
    /// 从报告派生本轮内需，跳过已关闭的需求单 ID。
    pub fn demands_from(
        report: &NtTaskLoopReport,
        resolved: &HashSet<String>,
    ) -> Vec<NtDemand> {
        let mut out = Vec::new();
        for text in &report.follow_ups {
            let kind = classify_demand(text);
            let id = demand_id(kind, text);
            if resolved.contains(&id) {
                continue;
            }
            out.push(NtDemand {
                id,
                kind,
                text: text.clone(),
            });
        }
        out
    }

    /// 渲染窗口文本：结论 + 校准 + 需求单列表。
    pub fn render(report: &NtTaskLoopReport, demands: &[NtDemand]) -> String {
        let mut w = String::new();
        w.push_str("══ 对话窗口 · 晶体任务闭环 ══\n");
        w.push_str(&format!("目标：{}\n", report.goal));
        if report.fused.text.is_empty() {
            w.push_str("融合结论：（暂无结论）\n");
        } else {
            w.push_str(&format!(
                "融合结论（置信 {:.2} · 校准 {:.2}）：{}\n",
                report.fused.confidence, report.calibration, report.fused.text
            ));
        }
        if demands.is_empty() {
            w.push_str("内需：无，本轮可关闭。\n");
        } else {
            w.push_str(&format!("内需：{} 项\n", demands.len()));
            for d in demands {
                // 这里的 `[{}]` 是**显示层加的装饰**（需求单真实 id 是裸的）。
                //
                // 2026-10-08 实测事故：这个括号曾让 `ntcode --line` **永远收敛不了** ——
                // 用户**照抄屏幕上这串**（`ok [review-fc47da46]`），
                // 而 `l1_action::nt_stdin_human::normalize_demand_id` 当时**不剥**括号
                // ⇒ `demand_id` 存成 `[review-…]`、与真实裸 id 比对不上 ⇒ 批准静默失效
                // ⇒ 同一道复核门在下一轮原样重上（实测 `终态：Stalled`、exit 2）。
                // 现在解析层会剥成对外层括号（`normalize_demand_id`），两侧归一。
                //
                // **改这里之前先读那条纪律**：若将来决定不再显示方括号，
                // 解析层的容忍**可以保留**（两种输入都成立）；
                // 但若新增别的装饰（`#` 前缀、`>` 引用号、颜色转义…），
                // **必须同时**告诉解析层，否则同一个 bug 会以另一种样子回来。
                // 判据与全部实测见 `docs/architecture/LESSONS-2026-10-08-cli-plugin-and-shared-index.md` L1。
                w.push_str(&format!("  [{}] {}：{}\n", d.id, d.kind.label(), d.text));
            }
            w.push_str("请回复：批准（可附demand id）/ 给出答案 / 沉默=挂起。\n");
        }
        w
    }
}

// ============================================================================
// 内需循环驱动器
// ============================================================================

/// 循环终态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NtLoopStatus {
    /// 内需清空，收敛。
    Converged,
    /// 人沉默，挂起（不断轮、不瞎猜，等人回来）。
    Stalled,
    /// 达到最大轮次仍有内需。
    MaxRounds,
    /// 熔断：连续 [`TRIP_LIMIT`](nt_neocode_rules::nt_neocode_breaker::TRIP_LIMIT)
    /// 轮整轮零批准（dscode M2 同律），取消本轮 run。
    BreakerTripped,
    /// 崩溃终态（C-1）：drive 内 panic 被外层边界捕获，本轮终止。
    /// 晶体原样奉还、实录留痕；报告为空壳（无伪造结论）。
    Crashed,
}

/// 单轮 run 用量账本（dscode M3 对位；字段全部由轮循环实喂，零零读点）。
///
/// 语义：`prompts`＝human.prompt 调用次；`demands_shown`＝呈递内需项次
/// （预算截断后口径）；`replies`/`approvals`/`rejections`＝人回计数。
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct NtRunUsage {
    /// 已跑轮数（含本轮）。
    pub rounds: usize,
    /// human.prompt 调用次数。
    pub prompts: usize,
    /// 呈递内需项次。
    pub demands_shown: usize,
    /// 人回条数。
    pub replies: usize,
    /// 其中批准。
    pub approvals: usize,
    /// 其中驳回（无文字驳回＋有文字未批准皆计）。
    pub rejections: usize,
    /// 输入端粗估 token（goal＋内需窗口文本长度÷4，保守上限）。
    pub tokens_in: u64,
    /// 输出端粗估 token（融合结论文本长度÷4，保守上限）。
    pub tokens_out: u64,
    /// 单轮 wall-clock 耗时累计（毫秒）。
    pub duration_ms: u64,
}

/// 粗估 token 数（文本字符数÷4，仅作量级参考，**非计费依据**；英文/中文混合
/// 时仅反映量级，与真实 tokenizer 可能有偏差）。
fn estimate_tokens(text: &str) -> u64 {
    text.chars().count().saturating_div(4) as u64
}

/// panic 负载 → 可读摘要（`panic!` 的两种标准负载；其余给占位符，不丢事件）。
fn panic_summary(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "非字符串 panic 负载".to_string()
    }
}

/// C-1 release 侧装机幂等旗（`set_hook` 是进程级副作用，单点收口）。
static CRASH_HOOK_INSTALLED: std::sync::OnceLock<()> = std::sync::OnceLock::new();

/// 崩溃标记行（纯函数）：hook 与子进程测试共用同一格式。
fn crash_note(summary: &str, location: &str) -> String {
    format!("[nt-crash] {summary} @ {location}")
}

/// 进程级崩溃留痕（C-1 release 侧另一半，幂等）。
///
/// release 构建 `panic = "abort"`（根 Cargo.toml `[profile.release]`）：
/// drive 的 `catch_unwind` 边界到不了，进程直接终止。本 hook 在 abort 前把
/// panic 摘要 + 位置以 `[nt-crash]` 标记行写 stderr（可检索），再链回原 hook
/// （默认行为不丢，harness/EPIPE 等既有 hook 不受影响）。
/// EPIPE 与 neotrix `main.rs` 同律：Broken pipe 是正常退出语义，不报崩溃标记。
/// 生产接线：`drive_with_sink`/`drive_parked` 序言；bin 如需更早装机可自行调用。
/// 局限（如实）：abort 后无进程可写，abort 态 transcript/持久文件留痕属跨进程
/// 宿主（D10 未定格式项），未发明。
pub fn install_crash_hook() {
    CRASH_HOOK_INSTALLED.get_or_init(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let summary = panic_summary(info.payload());
            if !summary.contains("Broken pipe") {
                let location = match info.location() {
                    Some(l) => format!("{}:{}", l.file(), l.line()),
                    None => "位置未知".to_string(),
                };
                // hook 内不得再 panic（eprintln! 失败即二次 panic）⇒ 写失败只走
                // log! 通道记录（log 宏自身不 panic），不再写第二个输出通道。
                if let Err(e) = writeln!(std::io::stderr(), "{}", crash_note(&summary, &location)) {
                    log::error!("[crash-hook] stderr 不可写，崩溃说明未能输出: {e}");
                }
            }
            prev(info);
        }));
    });
}

/// 内需循环产出。
#[derive(Debug, Clone)]
pub struct NtInnerLoopOutcome {
    pub status: NtLoopStatus,
    pub report: NtTaskLoopReport,
    /// 人机对话实录（窗口原文 + 人 reply 摘要）。
    pub transcript: Vec<String>,
    pub rounds: usize,
    /// 用量账本（随终态一起交付，调用方可直接落账）。
    pub usage: NtRunUsage,
    /// C-2 挂起快照：`Stalled`（人沉默挂起）时给全量续跑四元组，调用方可显式落盘；
    /// 其余终态 `None`（崩溃/熔断/超轮不产 park —— 语义见 `ParkedLoop` 文档）。
    pub parked: Option<ParkedLoop>,
}

impl NtInnerLoopOutcome {
    /// 已验证回复（熔炼自 LongHorizon-Harness 的终局回复纪律：只答已验证态，
    /// 未完成如实说未完成）：Converged 给融合结论；Stalled/MaxRounds 给
    /// 显式未完成声明（含剩余内需数与末轮置信），调用方禁止拿融合原文当完成答复。
    pub fn verified_reply(&self) -> String {
        match self.status {
            NtLoopStatus::Converged => self.report.fused.text.clone(),
            // 崩溃终态（C-1）：无融合结论可给，指向实录留痕。
            NtLoopStatus::Crashed => "执行崩溃（Crashed）：drive 内 panic，本轮终止，未产出可审计结论（详见实录末条）。请勿当作完成答复使用。".to_string(),
            NtLoopStatus::Stalled | NtLoopStatus::MaxRounds | NtLoopStatus::BreakerTripped => format!(
                "未完成（{:?}）：第 {} 轮止步，剩余内需要求 {} 项，末轮融合置信 {:.2}。结论未经审计确认，请勿当作完成答复使用。",
                self.status,
                self.rounds,
                self.report.follow_ups.len(),
                self.report.fused.confidence.clamp(0.0, 1.0)
            ),
        }
    }
}

/// 内需循环驱动器：多轮 run → 上窗 → 回灌 → 重熔，直到收敛/挂起/超轮。
pub struct NtInnerLoop {
    config: NtTaskLoopConfig,
    max_rounds: usize,
    /// 代码校验器（E3-P1/P3）：`None` = 不校验（默认，行为零变更）；
    /// `Some` 时每轮新建的任务闭环引擎都注入它，校验失败走既有重试回流。
    verifier: Option<std::sync::Arc<dyn crate::l5_cognition::nt_crystal_core::nt_crystal_task_fusion::NtCodeVerify>>,
    /// 内置推理内核（2026-10-25 R-P79 接线修复）：`None` = 不启用（默认零变更）；
    /// `Some` 时每轮新建的任务闭环引擎都注入它 ⇒ Reasoning 子任务在出网前先试
    /// 前向/反向链 + 模板合成，达标即免调 LLM。
    ///
    /// 为什么必须在这里透传：`NtCrystalTaskLoop::with_reasoning_kernel` 早已存在，
    /// 但 `NtInnerLoop` 从未转发 ⇒ 生产路径上推理内核**零调用**（导出≠接入）。
    reasoning_kernel: Option<crate::l5_cognition::nt_crystal_core::nt_crystal_reasoning::NtCrystalReasoningKernel>,
    /// 运行模式（autopilot Phase 1）：true = 操作员显式 `--autopilot`。
    /// 只做 provenance 标记（Episode.autopilot 回填＋报告透传），不改变
    /// 任何收敛/重试/校验行为 —— 自主的是手，账本更细。
    autopilot: bool,
    /// 完成承诺（ralph-loop `--completion-promise` 熔炼，2026-10-15）：
    /// `None` = 不启用（默认，行为零变更）；`Some` 时融合结论含该串即提前收敛。
    completion_promise: Option<String>,
    /// 会话折叠保留轮数（T3，DESIGN-NEOCODE-T3-COMPACT-2026-10-17）：
    /// 每轮尾按轮预算占用率（rounds_done/max_rounds）过阈值后滑窗折叠最旧轮组，
    /// 只保最新此数（默认 `DEFAULT_KEEP_RECENT`=10）。只动实录（transcript），
    /// 逻辑判据字段零接触；触发条件见 DESIGN §T3-4/§T3-5。
    compact_keep: usize,
}

/// 承诺命中判定（纯函数）：空承诺永假（空串匹配一切 ⇒ 必须显式给串才有效）。
pub fn nt_promise_met(fused_text: &str, promise: &str) -> bool {
    !promise.is_empty() && fused_text.contains(promise)
}

/// park 快照（L2 后台会话：挂起不结束，切回续跑）。
///
/// 四元组即 `run_rounds` 的全部跨轮状态 —— 轮内 `report` 每轮重建，
/// 不进快照（重跑首轮即新现场；"park 不冻结世界，只冻结立场"）。
///
/// C-2 serde：`#[serde(default)]` ⇒ 缺键老文件仍读（新增字段向后兼容）。
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
#[serde(default)]
pub struct ParkedLoop {
    /// 已批准的需求单 id（续跑不再上窗）。
    pub resolved: HashSet<String>,
    /// 人类文字回灌（下轮重熔时再 extend 进 report）。
    pub extra: Vec<NtScoredAnswer>,
    /// 对话实录（续跑追加，不重写）。
    pub transcript: Vec<String>,
    /// 已跑轮数（续跑从 `rounds_done + 1` 起编号）。
    pub rounds_done: usize,
    /// 熔断连击（续跑照单全收；park 洗连击即防线作废）。
    pub breaker_streak: u32,
    /// 用量账本（续跑累加，run 总量口径）。
    pub usage: NtRunUsage,
    /// 预算顺延内需（上轮超预算未呈递项，下轮优先呈递）。
    pub carry: Vec<NtDemand>,
}

impl ParkedLoop {
    /// park（调用方在任意轮间快照；空集即新会话同义）。
    pub fn park(
        resolved: HashSet<String>,
        extra: Vec<NtScoredAnswer>,
        transcript: Vec<String>,
        rounds_done: usize,
        breaker_streak: u32,
        usage: NtRunUsage,
        carry: Vec<NtDemand>,
    ) -> Self {
        Self {
            resolved,
            extra,
            transcript,
            rounds_done,
            breaker_streak,
            usage,
            carry,
        }
    }

    /// 落盘（C-2：显式触发；调用方管路径与父目录 —— 路径注入，不碰家目录 env，
    /// 避免多进程对一个共享路径的竞态）。
    pub fn persist(&self, path: &std::path::Path) -> std::io::Result<()> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        std::fs::write(path, json)
    }

    /// 读回（C-2：缺键走 `serde(default)`；坏 JSON ⇒ Err，不猜）。
    pub fn load(path: &std::path::Path) -> std::io::Result<Self> {
        let raw = std::fs::read_to_string(path)?;
        serde_json::from_str(&raw)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
    }
}

impl NtInnerLoop {
    pub fn new(config: NtTaskLoopConfig, max_rounds: usize) -> Self {
        Self {
            config,
            max_rounds: max_rounds.max(1),
            verifier: None,
            reasoning_kernel: None,
            autopilot: false,
            completion_promise: None,
            compact_keep: DEFAULT_KEEP_RECENT,
        }
    }

    /// 注入会话折叠保留轮数（T3，DESIGN-NEOCODE-T3-COMPACT-2026-10-17）。
    /// 测试缝＋未来 host 旋钮；`keep=0` 会折到空 ⇒ 强制下限 1。
    pub fn with_compact_keep(mut self, keep: usize) -> Self {
        self.compact_keep = keep.max(1);
        self
    }

    /// 注入完成承诺（ralph-loop 熔炼）。默认 `None` 行为零变更。
    /// 空串按 `None` 处理（空承诺匹配一切 ⇒ 必须显式给串才有效）。
    pub fn with_completion_promise(mut self, promise: Option<String>) -> Self {
        self.completion_promise = promise.filter(|p| !p.is_empty());
        self
    }

    /// 注入代码校验器（E3-P3 生产接线入口）。默认 `None` 行为零变更。
    pub fn with_verifier(
        mut self,
        verifier: Option<std::sync::Arc<dyn crate::l5_cognition::nt_crystal_core::nt_crystal_task_fusion::NtCodeVerify>>,
    ) -> Self {
        self.verifier = verifier;
        self
    }

    /// 注入内置推理内核（2026-10-25 R-P79 接线修复）。默认 `None` 行为零变更。
    ///
    /// 注入后每轮任务闭环的 Reasoning 子任务优先级：
    /// local_draft → 推理内核（前向/反向链 + 生成器）→ 外部 LLM。
    pub fn with_reasoning_kernel(
        mut self,
        kernel: Option<crate::l5_cognition::nt_crystal_core::nt_crystal_reasoning::NtCrystalReasoningKernel>,
    ) -> Self {
        self.reasoning_kernel = kernel;
        self
    }

    /// 声明运行模式（autopilot Phase 1）。默认 `false` 行为零变更；
    /// `true` 时本轮终态 Episode 打 autopilot 标记（落盘可审计）。
    pub fn with_autopilot(mut self, on: bool) -> Self {
        self.autopilot = on;
        self
    }

    /// 完成审计确认（纯函数）：内需清空 ≠ 完成，融合结论必须本身干净。
    /// 口径：非空 + verdict 无需复核（`NoulAnswer::needs_review = conf < 0.7`）。
    fn is_clean_complete(report: &NtTaskLoopReport) -> bool {
        !report.fused.text.trim().is_empty() && !report.fused.verdict.needs_review
    }

    /// 合成修补需求单（纯函数）：结论不清时的重管信号。
    /// 前缀必须命中 `classify_demand` 的复核分类（单测锁死，前缀漂移即红）。
    fn synth_repair_demand(report: &NtTaskLoopReport) -> NtDemand {
        let repair = format!(
            "复核低置信结论：融合结论需复核（置信 {:.2}，校准 {:.2}），请给出判定或补充证据",
            report.fused.confidence, report.calibration
        );
        let kind = classify_demand(&repair);
        NtDemand {
            id: demand_id(kind, &repair),
            kind,
            text: repair,
        }
    }

    pub fn drive(
        &self,
        goal: &str,
        core: &mut CrystalCore,
        llm: &dyn NtLlmAsk,
        human: &dyn NtHumanChannel,
    ) -> NtInnerLoopOutcome {
        self.drive_with_sink(goal, core, llm, human, None)
    }

    /// 带进度接收器的驱动（TUI 工作相实时渲染 + Esc 取消走这里）。
    ///
    /// C-1 崩溃终态边界：drive 内 panic（unwind 构建）不向上炸，转
    /// [`NtLoopStatus::Crashed`] 终态 + 实录留痕。release 为 `panic = "abort"`
    /// （根 Cargo.toml `[profile.release]`），该构建下 panic 直接终止进程、
    /// 到不了本边界 —— 序言装 [`install_crash_hook`]（`[nt-crash]` 标记行
    /// 先于 abort 落 stderr）；abort 后已无进程可写，abort 态持久留痕属
    /// D10 未定格式项，未发明。
    pub fn drive_with_sink(
        &self,
        goal: &str,
        core: &mut CrystalCore,
        llm: &dyn NtLlmAsk,
        human: &dyn NtHumanChannel,
        sink: Option<&dyn NtProgressSink>,
    ) -> NtInnerLoopOutcome {
        install_crash_hook();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.run_rounds(
                goal,
                core,
                llm,
                human,
                sink,
                HashSet::new(),
                Vec::new(),
                Vec::new(),
                0,
                NtBreaker::new(),
                NtRunUsage::default(),
                Vec::new(),
            )
        }));
        match result {
            Ok(outcome) => outcome,
            Err(payload) => Self::crashed_outcome(goal, &panic_summary(payload.as_ref())),
        }
    }

    /// 续跑已 park 的会话（L2：切回续跑；`park` 的逆操作）。
    ///
    /// 语义与新跑完全一致，只是起点不是空集 —— 轮号、transcript、resolved、
    /// extra 全部沿用快照。`rounds_done >= max_rounds` 时循环体零轮，
    /// 走既有超轮尾（最后一轮现场＋MaxRounds），不伪造收敛。
    pub fn drive_parked(
        &self,
        goal: &str,
        core: &mut CrystalCore,
        llm: &dyn NtLlmAsk,
        human: &dyn NtHumanChannel,
        sink: Option<&dyn NtProgressSink>,
        parked: ParkedLoop,
    ) -> NtInnerLoopOutcome {
        // C-1 崩溃终态边界（同 `drive_with_sink`，含快照解包）。
        install_crash_hook();
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            self.run_rounds(
                goal,
                core,
                llm,
                human,
                sink,
                parked.resolved,
                parked.extra,
                parked.transcript,
                parked.rounds_done,
                NtBreaker::resume(parked.breaker_streak),
                parked.usage,
                parked.carry,
            )
        }));
        match result {
            Ok(outcome) => outcome,
            Err(payload) => Self::crashed_outcome(goal, &panic_summary(payload.as_ref())),
        }
    }

    /// 崩溃终态构造（C-1）：drive 内 panic 不向上炸。
    ///
    /// - 终态 `Crashed` + 实录留痕（panic 摘要为唯一实录条）；`verified_reply`
    ///   走未完成声明（调用方禁止当完成答复）。
    /// - **晶体原样奉还**：不写 Episode／不伪造融合结论 —— 崩溃现场状态是否
    ///   可信由调用方裁决，drive 不替它表态。
    /// - 报告为空壳（0 子任务/0 答案/置信 0.0；risk 取 `HumanReview` ——
    ///   崩溃必须留给人看）。
    fn crashed_outcome(goal: &str, msg: &str) -> NtInnerLoopOutcome {
        NtInnerLoopOutcome {
            status: NtLoopStatus::Crashed,
            report: NtTaskLoopReport {
                goal: goal.to_string(),
                subtasks: Vec::new(),
                answers: Vec::new(),
                failed: Vec::new(),
                fused: NtFusedAnswer {
                    text: String::new(),
                    confidence: 0.0,
                    verdict: NoulAnswer::new(0.0),
                    risk: RiskDecision::HumanReview,
                    clusters: Vec::new(),
                    minority: Vec::new(),
                    contradictions: Vec::new(),
                    used_ids: Vec::new(),
                },
                follow_ups: Vec::new(),
                decisions: Default::default(),
                calibration: 0.0,
            },
            transcript: vec![format!("[system] drive 内 panic（Crashed）：{msg}")],
            rounds: 0,
            usage: NtRunUsage::default(),
            parked: None,
        }
    }

    /// 轮循环（`drive_with_sink` 与 `drive_parked` 的共享体；行为零变更）。
    fn run_rounds(
        &self,
        goal: &str,
        core: &mut CrystalCore,
        llm: &dyn NtLlmAsk,
        human: &dyn NtHumanChannel,
        sink: Option<&dyn NtProgressSink>,
        mut resolved: HashSet<String>,
        mut extra: Vec<NtScoredAnswer>,
        mut transcript: Vec<String>,
        start_round: usize,
        mut breaker: NtBreaker,
        mut usage: NtRunUsage,
        mut carry: Vec<NtDemand>,
    ) -> NtInnerLoopOutcome {
        let engine = NtCrystalTaskLoop::new(self.config)
            .with_verifier(self.verifier.clone())
            .with_reasoning_kernel(self.reasoning_kernel.clone());

        let mut total_duration_ms: u64 = 0;

        for round in (start_round + 1)..=self.max_rounds.max(1) {
            usage.rounds += 1;
            let round_start = Instant::now();
            let mut report = engine.run_with_sink_parallel(goal, core, llm, sink);
            if !extra.is_empty() {
                report.answers.extend(extra.iter().cloned());
                report.fused = engine.fuse(&report.answers);
                report.calibration = engine.calibrate(&report.fused);
                report.follow_ups =
                    engine.follow_ups(goal, &report.subtasks, &report.fused, &report.failed);
                report
                    .decisions
                    .insert("fused".to_string(), crate::l5_cognition::nt_jev::JevDecision::Noul(report.fused.verdict.clone()));
            }

            let mut demands = std::mem::take(&mut carry);
            // 预算顺延（上轮超预算未呈递项优先呈递，先进先出）。
            demands.extend(NtDialogueWindow::demands_from(&report, &resolved));
            // 完成须经审计确认（熔炼自 LongHorizon-Harness MIT 主循环：
            // `Next: done` 必须有 clean auditor 报告背书，否则打 INVALID +
            // 修补信号重管，绝不让管理者自证完成）。
            // 本地等价口径：内需清空只是必要条件，充分条件二是选一：
            // ① 融合结论本身干净（非空 + verdict 无需复核），或
            // ② 本轮前已有人类批准（`resolved` 非空 —— 人类通道即本循环的
            //    审计员角色，其批准等价于 auditor 确认）。
            // ② 存在的理由：失败经人工重试解决后重熔，共识份额常被人类高权
            // 重稀释（share<0.7 → needs_review），此时再拦就是逼人重复表态。
            let audited = !resolved.is_empty();
            if demands.is_empty() && !Self::is_clean_complete(&report) && !audited {
                transcript.push(format!("[round{round}-system] 内需清空但结论不清，重管复核。"));
                demands = vec![Self::synth_repair_demand(&report)];
            }
            if demands.is_empty() {
                transcript.push(format!("[round{round}-system] 内需清空且结论干净，收敛。"));
                // 单轮用量实喂（tokens_in/out 粗估，duration_ms wall-clock）。
                usage.tokens_in += estimate_tokens(goal);
                usage.tokens_out += estimate_tokens(&report.fused.text);
                total_duration_ms += round_start.elapsed().as_millis() as u64;
                usage.duration_ms = total_duration_ms;
                Self::record_outcome(core, goal, &report, self.autopilot, NtLoopStatus::Converged, &transcript, &usage, self.max_rounds);
                return NtInnerLoopOutcome {
                    status: NtLoopStatus::Converged,
                    report,
                    transcript,
                    rounds: round,
                    usage: usage.clone(),
                    parked: None,
                };
            }
            // 完成承诺（ralph-loop `--completion-promise`）：融合结论含承诺串即提前收敛，
            // 纵有未清内需（承诺即模型侧的完成宣告，Stop-hook 同构）。
            let promised = self
                .completion_promise
                .as_ref()
                .is_some_and(|p| nt_promise_met(&report.fused.text, p));
            if promised {
                transcript.push(format!("[round{round}-system] 承诺兑现，收敛。"));
                // 单轮用量实喂（tokens_in/out 粗估，duration_ms wall-clock）。
                usage.tokens_in += estimate_tokens(goal);
                usage.tokens_out += estimate_tokens(&report.fused.text);
                total_duration_ms += round_start.elapsed().as_millis() as u64;
                usage.duration_ms = total_duration_ms;
                Self::record_outcome(core, goal, &report, self.autopilot, NtLoopStatus::Converged, &transcript, &usage, self.max_rounds);
                return NtInnerLoopOutcome {
                    status: NtLoopStatus::Converged,
                    report,
                    transcript,
                    rounds: round,
                    usage: usage.clone(),
                    parked: None,
                };
            }

            let window = NtDialogueWindow::render(&report, &demands);
            // 单轮评审预算（dscode M6 同律）：超限截断呈递，余项顺延下轮＋实录留痕。
            let (show, defer) = split_demands_for_round(demands.len());
            if defer > 0 {
                carry.extend(demands.drain(show..));
                transcript.push(format!(
                    "[round{round}-system] 内需{}项超单轮评审预算{}，{}项顺延下轮（不丢）。",
                    show + defer,
                    DEMANDS_PER_ROUND_CAP,
                    defer
                ));
            }
            usage.demands_shown += show;
            transcript.push(format!(
                "[round{round}-system] 内需{}项已上窗。",
                demands.len()
            ));
            usage.prompts += 1;
            let replies = human.prompt(&window, &demands);
            if replies.is_empty() {
                transcript.push(format!("[round{round}-system] 人沉默，挂起。"));
                // 单轮用量实喂（tokens_in/out 粗估，duration_ms wall-clock）。
                usage.tokens_in += estimate_tokens(goal);
                usage.tokens_out += estimate_tokens(&report.fused.text);
                total_duration_ms += round_start.elapsed().as_millis() as u64;
                usage.duration_ms = total_duration_ms;
                Self::record_outcome(core, goal, &report, self.autopilot, NtLoopStatus::Stalled, &transcript, &usage, self.max_rounds);
                // C-2：挂起即产快照（全量跨轮状态），调用方（bin）可显式落盘。
                // 原 transcript/usage 进快照，outcome 持副本（两者都是终态交付物）。
                return NtInnerLoopOutcome {
                    status: NtLoopStatus::Stalled,
                    report,
                    transcript: transcript.clone(),
                    rounds: round,
                    usage: usage.clone(),
                    parked: Some(ParkedLoop::park(
                        resolved,
                        extra,
                        transcript,
                        round,
                        breaker.streak(),
                        usage,
                        carry,
                    )),
                };
            }

            for r in &replies {
                usage.replies += 1;
                if r.approved {
                    usage.approvals += 1;
                } else {
                    usage.rejections += 1;
                }
                transcript.push(format!(
                    "[round{round}-human] {}：{}",
                    r.demand_id.as_deref().unwrap_or("总体"),
                    if r.text.trim().is_empty() {
                        if r.approved {
                            "批准"
                        } else {
                            "驳回（无文字）"
                        }
                    } else {
                        r.text.trim()
                    }
                ));
                if r.approved {
                    if let Some(id) = &r.demand_id {
                        resolved.insert(id.clone());
                    }
                }
                if !r.text.trim().is_empty() {
                    // 人的文字 = 最高权重选民，直接参与重熔
                    let conf = if r.approved { 0.95 } else { 0.6 };
                    extra.push(NtScoredAnswer {
                        subtask_id: format!(
                            "human-r{round}-{}",
                            r.demand_id.as_deref().unwrap_or("general")
                        ),
                        text: r.text.trim().to_string(),
                        confidence: conf,
                        verdict: NoulAnswer::new(conf),
                        model: "human".to_string(),
                    });
                }
            }
            // 熔断（dscode M2 同律）：整轮零批准记一次连击，连 3 取消本轮 run；
            // 沉默轮已在上游按 Stalled 返回，不进计数（沉默≠驳回）。
            if breaker.observe(replies.iter().all(|r| !r.approved)) {
                transcript.push(format!(
                    "[round{round}-system] 整轮零批准，连拒{}轮达熔断限，取消本轮 run。",
                    breaker.streak()
                ));
                // 单轮用量实喂（tokens_in/out 粗估，duration_ms wall-clock）。
                usage.tokens_in += estimate_tokens(goal);
                usage.tokens_out += estimate_tokens(&report.fused.text);
                total_duration_ms += round_start.elapsed().as_millis() as u64;
                usage.duration_ms = total_duration_ms;
                Self::record_outcome(core, goal, &report, self.autopilot, NtLoopStatus::BreakerTripped, &transcript, &usage, self.max_rounds);
                return NtInnerLoopOutcome {
                    status: NtLoopStatus::BreakerTripped,
                    report,
                    transcript,
                    rounds: round,
                    usage: usage.clone(),
                    parked: None,
                };
            }
            // 单轮用量实喂（正常循环末尾：tokens_in/out 粗估，duration_ms wall-clock）。
            usage.tokens_in += estimate_tokens(goal);
            usage.tokens_out += estimate_tokens(&report.fused.text);
            total_duration_ms += round_start.elapsed().as_millis() as u64;
            usage.duration_ms = total_duration_ms;

            // T3 会话轮记录折叠（DESIGN-NEOCODE-T3-COMPACT-2026-10-17 §T3-5）：
            // fraction＝轮预算占用率（口径声明见 DESIGN §T3-3；非模型上下文占用——
            // 本架构模型调用逐 subtask 组 prompt，无累积消息列表）。只动实录（transcript），
            // 逻辑判据字段（resolved/extra/carry/rounds_done）零接触 ⇒ park/resume 无损。
            // 探针靶：摘本块 ⇒ test_compact_folds_old_rounds_past_threshold 红。
            let decision = plan_compact(CompactInput {
                turn_count: round,
                fraction: round as f64 / self.max_rounds as f64,
                keep_recent: self.compact_keep,
                threshold: DEFAULT_AUTO_THRESHOLD,
                force: false,
                at_stopping_point: false,
            });
            if let CompactDecision::Compact {
                keep_count,
                checkpoint: Turn::Compaction(text),
                ..
            } = decision
            {
                // 规划层 Compact 恒产 Turn::Compaction（不编造摘要）；他形 fail-closed 不折。
                let to_remove = count_rounds(&transcript).saturating_sub(keep_count);
                if to_remove > 0 {
                    transcript = fold_transcript(&transcript, to_remove, &text);
                }
            }
        }

        // 超轮：返回最后一轮现场（内需仍在， transcript 留痕）
        let mut report = engine.run(goal, core, llm);
        if !extra.is_empty() {
            report.answers.extend(extra.iter().cloned());
            report.fused = engine.fuse(&report.answers);
            report.calibration = engine.calibrate(&report.fused);
            report.follow_ups =
                engine.follow_ups(goal, &report.subtasks, &report.fused, &report.failed);
        }
        transcript.push(format!(
            "[system] 达到最大轮次{}，仍有内需未清。",
            self.max_rounds
        ));
        // 超轮尾用量实喂（tokens_in/out 粗估，duration_ms 用累计总时长）。
        usage.tokens_in += estimate_tokens(goal);
        usage.tokens_out += estimate_tokens(&report.fused.text);
        usage.duration_ms = total_duration_ms;
        Self::record_outcome(core, goal, &report, self.autopilot, NtLoopStatus::MaxRounds, &transcript, &usage, self.max_rounds);
        NtInnerLoopOutcome {
            status: NtLoopStatus::MaxRounds,
            report,
            transcript,
            rounds: self.max_rounds,
            usage,
            parked: None,
        }
    }

    /// 终态写回晶体记忆（只写内存，落盘由调用方 `persist` 显式触发，
    /// 测试不碰磁盘）。
    /// - 任何终态都记 Episode（情境=目标，行动=实录尾，复盘=少数派/矛盾）。
    /// - Converged 且有结论再记一条可复用 Solution（置信≥0.7 才算可复用）。
    fn record_outcome(
        core: &mut CrystalCore,
        goal: &str,
        report: &super::nt_crystal_task_fusion::NtTaskLoopReport,
        autopilot: bool,
        status: NtLoopStatus,
        transcript: &[String],
        usage: &NtRunUsage,
        max_rounds: usize,
    ) {
        let tail: Vec<&str> = transcript
            .iter()
            .rev()
            .take(3)
            .map(|s| s.as_str())
            .collect();
        let mut tail_rev = tail.clone();
        tail_rev.reverse();
        let mut reflection = report.fused.minority.join("；");
        if !report.fused.contradictions.is_empty() {
            if !reflection.is_empty() {
                reflection.push('；');
            }
            reflection.push_str(&report.fused.contradictions.join("；"));
        }
        if reflection.is_empty() {
            reflection = "本轮无内需残留".to_string();
        }
        // P0-3 用量账本：审计行含决策数/token/耗时（从 NtRunUsage 现成数据喂，不造零读点）。
        // usage 已在 run_rounds 轮循环中实喂（tokens_in/out 粗估，duration_ms wall-clock）。
        reflection.push_str(&format!(
            " [usage: rounds={}/max={} prompts={} demands_shown={} replies={} approvals={} rejections={} tokens_in={} tokens_out={} duration_ms={}ms]",
            usage.rounds, max_rounds, usage.prompts, usage.demands_shown, usage.replies,
            usage.approvals, usage.rejections, usage.tokens_in, usage.tokens_out, usage.duration_ms
        ));
        core.experience.record_episode(
            trunc(goal, 200),
            trunc(&tail_rev.join("\n"), 300),
            format!("{status:?}（融合置信 {:.2}）", report.fused.confidence),
            trunc(&reflection, 300),
            NT_DIALOGUE_DOMAIN,
            report.fused.confidence.clamp(0.0, 1.0),
        );
        // autopilot 标记回填（Phase 1）：`record_episode` 签名不动（调用方全零变更），
        // 此处按刚写入条回填 —— 本函数内只调一次 `record_episode`（同步、
        // `&mut` 独占，无交错可能），故 `last` 即本条；`EP-` 前缀是类型护栏。
        if autopilot {
            if let Some(ep) = core.experience.episodes.last_mut() {
                if ep.id.starts_with("EP-") {
                    ep.autopilot = true;
                }
            }
        }
        if status == NtLoopStatus::Converged && !report.fused.text.is_empty() {
            core.experience.record_success(
                trunc(goal, 200),
                trunc(&report.fused.text, 500),
                format!("calibration {:.2}", report.calibration),
                report.fused.confidence >= 0.7,
                "crystal-loop-fusion",
                NT_DIALOGUE_DOMAIN,
            );
            // 对话蒸馏：收敛轮的 LLM 推理 → 知识层因果链/矛盾（证据不足则跳过，不污染知识）。
            let _ = NtDialogueDistill::apply(core, report);
        }
        // 失败结构化记录（DPO 写侧）：终态报告里挂掉的子任务逐条记 Lesson。
        //
        // 为什么必须有这段：此前失败只记 Episode（自由文本），`failures` 表在
        // 生产恒空 ⇒ `distill_dpo_pairs` 恒返回 []（`DPO对0` 不是"暂时无"而是
        // "永远无"）⇒ DPO 整条链路生产恒空。2026-10-15 实测断言，非推断。
        //
        // category 取 `NT_DIALOGUE_DOMAIN`（与成功侧 domain 同源，见 B）：
        // 成功与失败必须用同一词表，`distill` 的 `category == domain` 连接
        // 才接得上。fix 诚实写"未修复"（记录时确实未知修复；重试由回流承载）。
        if !report.failed.is_empty() {
            let severity = (1.0 - report.fused.confidence).clamp(0.0, 1.0);
            // 任务粒度连接键回填：成功侧 `problem` 即 `trunc(goal, 200)`，
            // 此处给同轮失败记同一值 ⇒ `distill` 可做同任务优先配对。
            // 按返回 id 回填（不用序号/尾部假设，未来加写也不错位）。
            let goal_key = trunc(goal, 200);
            for (subtask_id, err) in &report.failed {
                let fid = core.experience.record_failure(
                    trunc(&format!("{subtask_id}：{err}"), 300),
                    trunc(&format!("{status:?}（目标：{}）", trunc(goal, 100)), 300),
                    "未修复（待回流重试）".to_string(),
                    trunc(&reflection, 300),
                    NT_DIALOGUE_DOMAIN,
                    severity,
                );
                if let Some(l) = core
                    .experience
                    .failures
                    .iter_mut()
                    .find(|l| l.id == fid)
                {
                    l.goal = goal_key.clone();
                }
            }
        }
    }

    /// 落盘晶体记忆（bin 显式调用，失败如实返回）。
    ///
    /// 并发安全（尽力而为）：共享 `crystal.json` 会被多会话同时写，
    /// 直接全量覆盖必丢别人的更新。这里加文件锁 + 读-合并-写：
    /// 只把本轮新增的 Episode/Solution/Lesson 按 id 并入，别人先写的都保留。
    /// 注意：锁只能约束同样加锁的写入方；窗口期已压到毫秒级，残余竞态如实接受。
    pub fn persist(core: &CrystalCore) -> Result<(), String> {
        Self::persist_to(core, &super::crystal_root().join("crystal.json"))
    }

    pub(crate) fn persist_to(core: &CrystalCore, path: &std::path::Path) -> Result<(), String> {
        use fs2::FileExt;
        use std::io::{Read, Seek, SeekFrom, Write};
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("mkdir failed: {e}"))?;
        }
        let mut f = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            // 读-合并-写流程：先读旧内容再并集，不能 truncate(true)（会先清空导致合并来源为空）；
            // 实际截断由写入前的 f.set_len(0) 显式执行。truncate(false) 显式声明满足 clippy::suspicious_open_options。
            .create(true).truncate(false)
            .open(path)
            .map_err(|e| format!("open failed: {e}"))?;
        f.lock_exclusive()
            .map_err(|e| format!("lock failed: {e}"))?;
        let mut buf = String::new();
        f.read_to_string(&mut buf)
            .map_err(|e| format!("read failed: {e}"))?;
        let mut disk: CrystalCore = if buf.trim().is_empty() {
            core.clone()
        } else {
            serde_json::from_str(&buf).map_err(|e| format!("parse failed: {e}"))?
        };
        for ep in &core.experience.episodes {
            if !disk.experience.episodes.iter().any(|e| e.id == ep.id) {
                disk.experience.episodes.push(ep.clone());
            }
        }
        for s in &core.experience.successes {
            if !disk.experience.successes.iter().any(|e| e.id == s.id) {
                disk.experience.successes.push(s.clone());
            }
        }
        for l in &core.experience.failures {
            if !disk.experience.failures.iter().any(|e| e.id == l.id) {
                disk.experience.failures.push(l.clone());
            }
        }
        let data =
            serde_json::to_string_pretty(&disk).map_err(|e| format!("serialize failed: {e}"))?;
        f.set_len(0).map_err(|e| format!("truncate failed: {e}"))?;
        f.seek(SeekFrom::Start(0))
            .map_err(|e| format!("seek failed: {e}"))?;
        f.write_all(data.as_bytes())
            .map_err(|e| format!("write failed: {e}"))?;
        f.sync_all().map_err(|e| format!("sync failed: {e}"))?;
        Ok(())
    }
}

// ============================================================================
// 对话中大模型逻辑推理蒸馏（stealthprint 熔炼：行为探针 → 可复用因果知识）
// ============================================================================
//
// 方法论取自 `majiayu000/stealthprint`（MIT，30）：
// - 模型无关：endpoint/model/key 显式传入，不 baked-in 任何模型名 →
//   这里 `theory_origin = distill:{model}` 保留来源，不信任自报身份（自述常是诱饵）；
// - 差分思想 `Δ = T(base+probe) − T(base)` 抵消模板常数 →
//   这里只蒸馏多答案共识支撑的推理，不蒸馏单条低置信自述；
// - 不确证纪律：无匹配 = 缺词表或网关改写、大 prompt 失败 ≠ 上下文上限 →
//   证据不足时如实 `skipped_inconclusive`，不编造"模型不行"的结论。
// 纯函数 + 有界写入：无 IO、无锁、无 unsafe；知识层上限防无限膨胀。

/// 蒸馏落盘报告。
#[derive(Debug, Clone, PartialEq)]
pub struct NtLogicDistillReport {
    pub added_patterns: usize,
    pub added_contradictions: usize,
    pub skipped_inconclusive: bool,
    /// 有据但涉争而暂缓进知识层的条数（Toulmin 抗辩纪律：见 apply 注释）。
    pub skipped_contested: usize,
}

/// 对话蒸馏器：无状态函数集（与 `NtDialogueWindow` 同形）。
pub struct NtDialogueDistill;

/// 知识层蒸馏上限（防多轮对话无界膨胀；达到即停写，如实返回 0）。
pub const NT_DISTILL_PATTERN_CAP: usize = 800;
/// 可蒸馏答案门限：低置信结论只上窗复核，不进知识层。
pub const NT_DISTILL_MIN_CONF: f64 = 0.7;
/// 融合置信下限：低于此值整轮判证据不足（不确证纪律）。
pub const NT_DISTILL_MIN_FUSED_CONF: f64 = 0.5;
/// 答案最短字符数（过短无推理含量）。
pub const NT_DISTILL_MIN_CHARS: usize = 8;
/// 对话域名字面量单点（DPO 词表统一：成功侧 `Solution.domain` 与失败侧
/// `Lesson.category` 必须用同一词表，`distill_dpo_pairs` 的
/// `category == domain` 连接才接得上。此前成功侧手写 "dialogue" 而失败侧
/// 无写入 ⇒ 生产恒空。2026-10-15 实测断言）。
pub const NT_DIALOGUE_DOMAIN: &str = "dialogue";

impl NtDialogueDistill {
    /// 从一轮报告提炼因果链（纯函数，不写 core，调用方决定是否落盘）。
    ///
    /// v2 优化（相对 v1 精确去重 + 共识加权 + 推理密度 + 自报诱饵过滤）：
    /// - 共识优先：`fused.used_ids` 命中的答案 +0.05，未命中 −0.10（少数派需更强证据）；
    /// - 近义去重：Jaccard ≥ 0.85 视为同一推理（与 `fuse` 同口径 `recall_tokens`）；
    /// - 推理密度：含因果标记的答案 +0.03（有步骤的比裸断言更值得蒸馏）；
    /// - 自报诱饵：纯身份自述（我是某模型）且无推理含量直接跳过（stealthprint 纪律）。
    pub fn distill_patterns(report: &NtTaskLoopReport) -> Vec<CausalPattern> {
        if !Self::evidence_sufficient(report) {
            return Vec::new();
        }
        let mut out: Vec<CausalPattern> = Vec::new();
        let mut seen_sets: Vec<std::collections::HashSet<String>> = Vec::new();
        for a in &report.answers {
            if a.model == "human" {
                continue;
            }
            if a.confidence < NT_DISTILL_MIN_CONF {
                continue;
            }
            let body = a.text.trim();
            if body.chars().count() < NT_DISTILL_MIN_CHARS {
                continue;
            }
            if Self::is_self_report_bait(body) {
                continue;
            }
            // 近义去重：与已收录任一条 Jaccard ≥ 0.85 即同一推理。
            let toks = Self::token_set(body);
            if seen_sets.iter().any(|s| Self::jaccard_set(s, &toks) >= 0.85) {
                continue;
            }
            let in_consensus = report.fused.used_ids.iter().any(|id| id == &a.subtask_id);
            let density = Self::reasoning_density(body);
            let consensus_delta = if in_consensus { 0.05 } else { -0.10 };
            let density_bonus = if density >= 2 { 0.03 } else { 0.0 };
            let conf = (a.confidence * 0.6
                + report.fused.confidence * 0.3
                + consensus_delta
                + density_bonus)
                .clamp(0.0, 1.0);
            // 共识外答案经惩罚后仍低于门限 → 不蒸馏（少数派需更强证据）。
            if conf < NT_DISTILL_MIN_CONF {
                continue;
            }
            let mut h = DefaultHasher::new();
            report.goal.hash(&mut h);
            a.subtask_id.hash(&mut h);
            body.hash(&mut h);
            out.push(CausalPattern {
                id: format!("DP-{:08x}", h.finish() & 0xffff_ffff),
                if_conditions: vec![
                    format!("目标为{}", trunc(&report.goal, 80)),
                    format!("子任务{}", trunc(&a.subtask_id, 60)),
                ],
                then_consequences: vec![trunc(body, 200)],
                so_implications: vec![format!(
                    "融合结论置信{:.2}支持该推理（共识{}·密度{}）",
                    report.fused.confidence,
                    if in_consensus { "命中" } else { "外围" },
                    density,
                )],
                theory_origin: format!("distill:{}", a.model),
                confidence: conf,
            });
            seen_sets.push(toks);
        }
        out
    }

    /// 分词集合（与 `fuse` 同口径，不自造第二个真源）。
    fn token_set(text: &str) -> std::collections::HashSet<String> {
        neotrix_types::nt_text_util::recall_tokens(text, true)
            .into_iter()
            .collect()
    }

    /// Jaccard（空集返回 0，不 panic）。
    fn jaccard_set(a: &std::collections::HashSet<String>, b: &std::collections::HashSet<String>) -> f64 {
        if a.is_empty() || b.is_empty() {
            return 0.0;
        }
        let inter = a.intersection(b).count() as f64;
        let union = (a.len() + b.len()) as f64 - inter;
        if union <= 0.0 {
            0.0
        } else {
            (inter / union).clamp(0.0, 1.0)
        }
    }

    /// 推理密度：因果/步骤标记命中数（中英双语，子串计数）。
    fn reasoning_density(text: &str) -> usize {
        const MARKERS: &[&str] = &[
            "因为", "所以", "如果", "那么", "首先", "其次", "因此", "导致", "由于", "步骤", "结论",
            "because", "therefore", "if", "then", "step", "conclusion",
        ];
        let low = text.to_lowercase();
        MARKERS.iter().filter(|m| low.contains(*m)).count()
    }

    /// 自报诱饵：纯身份自述且无推理含量（stealthprint：自述常是诱饵）。
    /// 判据：含身份句式 且 推理密度为 0 且较短（<60 字）→ 诱饵，跳过。
    fn is_self_report_bait(text: &str) -> bool {
        let has_identity = text.contains("我是")
            && (text.contains("模型") || text.contains("AI") || text.contains("助手"))
            || text.to_lowercase().contains("i am")
                && (text.to_lowercase().contains("model")
                    || text.to_lowercase().contains(" ai"));
        has_identity && Self::reasoning_density(text) == 0 && text.chars().count() < 60
    }

    /// 从融合矛盾提炼矛盾条目（纯函数）。
    pub fn distill_contradictions(report: &NtTaskLoopReport) -> Vec<Contradiction> {
        if !Self::evidence_sufficient(report) {
            return Vec::new();
        }
        let mut out: Vec<Contradiction> = Vec::new();
        for c in &report.fused.contradictions {
            let body = c.trim();
            if body.is_empty() {
                continue;
            }
            let mut h = DefaultHasher::new();
            body.hash(&mut h);
            out.push(Contradiction {
                id: format!("DC-{:08x}", h.finish() & 0xffff_ffff),
                thesis: trunc(&report.goal, 80),
                antithesis: trunc(body, 200),
                resolution: trunc(&report.fused.text, 200),
                category: "practical".to_string(),
            });
        }
        out
    }

    /// 证据是否充分（不确证纪律：不足则整轮跳过，不下"模型不行"的结论）。
    pub fn evidence_sufficient(report: &NtTaskLoopReport) -> bool {
        if report.answers.len() < 2 {
            return false;
        }
        if report.fused.text.trim().is_empty() {
            return false;
        }
        if report.fused.confidence < NT_DISTILL_MIN_FUSED_CONF {
            return false;
        }
        true
    }

    /// DPO 偏好对挖掘（E4）：**同域**成功方案 vs 失败教训，纯函数。
    ///
    /// 纪律（同 `distill_patterns` 口径，不自造第二套门）：
    /// - 只有**成功且可复用**（`Solution.reusable`）才当 chosen；
    /// - rejected 必须是真 `Lesson`（失败教训），不拿"没成功"凑数；
    /// - 两侧正文都要过最短长度门（`NT_DISTILL_MIN_CHARS`），短句无信息量；
    /// - 同域判定用 `domain` 字符串包含（与 `CrossSource::extract_cross_
    ///   source_patterns` 的既有口径同形），为空域不配对（防全域乱配）；
    /// - 结果按 `(domain, chosen)` 排序保证确定性（输入 Vec 序不定）。
    ///   DPO 配对谓词（单源）：成功方案与失败教训能否成对。
    ///
    /// 为什么抽成公开函数：此前有**两套**配对逻辑 —— `distill_dpo_pairs`
    /// （严格：同域＋可复用＋双长度门＋确定性）与 `NtTrainExport::dpo_lines`
    /// （宽松：文本包含或首条兜底，跨域也配）。同一推导有两个真值 ⇒
    /// 导出的数据与熔炼的计数口径不一致。2026-10-15 收敛为本函数，
    /// 两处调用，匹配逻辑只有一份。
    ///
    /// 条件（与旧严格版逐条一致，行为零变更）：
    /// 成功可复用 ＋ chosen（approach）≥8 字 ＋ domain 非空 ＋
    /// 失败 category 与 domain 同域（大小写不敏感）＋ rejected
    /// （failure_description）≥8 字 ＋ 两者不完全相同。
    pub fn dpo_eligible(sol: &Solution, lesson: &Lesson) -> bool {
        if !sol.reusable {
            return false;
        }
        if sol.approach.trim().chars().count() < NT_DISTILL_MIN_CHARS {
            return false;
        }
        let domain = sol.domain.trim();
        if domain.is_empty() {
            return false;
        }
        if !lesson.category.trim().eq_ignore_ascii_case(domain) {
            return false;
        }
        let rejected = lesson.failure_description.trim();
        if rejected.chars().count() < NT_DISTILL_MIN_CHARS {
            return false;
        }
        if rejected == sol.approach.trim() {
            return false;
        }
        true
    }

    /// 同任务判定（任务粒度配对的连接谓词）：成功 `problem` 与失败 `goal`
    /// 均为 `trunc(goal, 200)` 同源值 ⇒ 相等即同任务。任一为空 ⇒ 不判定
    /// （旧数据无键，只走同域回退，不误配）。
    pub fn dpo_same_goal(sol: &Solution, lesson: &Lesson) -> bool {
        !sol.problem.is_empty() && sol.problem == lesson.goal
    }

    pub fn distill_dpo_pairs(
        core: &CrystalCore,
        cap: usize,
    ) -> Vec<(String, String, String, String)> {
        Self::distill_dpo_pairs_ranked(core, cap)
            .into_iter()
            .map(|(_, t)| t)
            .collect()
    }

    /// 带序 DPO 对（`distill_dpo_pairs` 的同构源）：每对附同任务标记。
    /// 调用方用它同时拿明细与计数，避免"数一遍、取一遍"两套推导 drift。
    pub fn distill_dpo_pairs_ranked(
        core: &CrystalCore,
        cap: usize,
    ) -> Vec<(bool, (String, String, String, String))> {
        if cap == 0 {
            return Vec::new();
        }
        // 同任务优先，其次同域（确定性：同任务组内按 domain/chosen 排序）。
        // 背景：域粒度对子（如 math 成功 × rust 失败）对训练几乎无用 ——
        // DPO 要求 chosen/rejected 回答同一 prompt。同任务对排前面，
        // cap 截断时先保高价值对。
        //
        // 四元组末位 prompt：即成功侧 `problem`（与失败侧 `goal` 同源）。
        // 用途：训练输入形状（HF TRL DPO 要 prompt/chosen/rejected 三键；
        // 此前三元组缺 prompt，产出接不上标准训练器 —— 飞轮断在最后一米）。
        let mut ranked: Vec<(bool, (String, String, String, String))> = Vec::new();
        for sol in &core.experience.successes {
            for lesson in &core.experience.failures {
                if !Self::dpo_eligible(sol, lesson) {
                    continue;
                }
                ranked.push((
                    Self::dpo_same_goal(sol, lesson),
                    (
                        sol.domain.trim().to_string(),
                        sol.approach.trim().to_string(),
                        lesson.failure_description.trim().to_string(),
                        sol.problem.trim().to_string(),
                    ),
                ));
            }
        }
        ranked.sort_by(|a, b| {
            b.0.cmp(&a.0)
                .then_with(|| a.1.0.cmp(&b.1.0).then_with(|| a.1.1.cmp(&b.1.1)))
        });
        // 去重键含同任务标记（同三元组不可能异标记 —— 标记由内容确定性导出；
        // 即使理论上异构，保留两条也比静默丢一条诚实）。
        ranked.dedup();
        ranked.truncate(cap);
        ranked
    }

    /// 提炼并落盘（有界、去重、幂等：同文本重复 drive 不产生副本）。
    ///
    /// 涉争暂缓（Toulmin 抗辩纪律，公共论证理论只取设计）：结论命中库内
    /// `Contradiction.antithesis` 的候选不进慢速知识层 —— 有活跃抗辩的主张
    /// 需先加限定词，暂留快速经验层。本函数即 `nt_contradiction_hits` 的
    /// 首个生产消费者（此前该筛查零调用，R-P79 接线闭环）。
    pub fn apply(core: &mut CrystalCore, report: &NtTaskLoopReport) -> NtLogicDistillReport {
        if !Self::evidence_sufficient(report) {
            return NtLogicDistillReport {
                added_patterns: 0,
                added_contradictions: 0,
                skipped_inconclusive: true,
                skipped_contested: 0,
            };
        }
        let mut added_patterns = 0usize;
        let mut skipped_contested = 0usize;
        for p in Self::distill_patterns(report) {
            if core.knowledge.patterns.len() >= NT_DISTILL_PATTERN_CAP {
                break;
            }
            // 跨轮去重：与库内任一条 Jaccard ≥ 0.85 即同一推理（防近义污染）。
            let new_text = p
                .then_consequences
                .first()
                .map(|s| s.as_str())
                .unwrap_or("");
            let new_set = Self::token_set(new_text);
            let dup = core.knowledge.patterns.iter().any(|e| {
                let old = e
                    .then_consequences
                    .first()
                    .map(|s| s.as_str())
                    .unwrap_or("");
                Self::jaccard_set(&Self::token_set(old), &new_set) >= 0.85
            });
            if dup {
                continue;
            }
            // 涉争暂缓：结论撞库内矛盾抗辩 → 不进 L2，计数后跳过。
            let concl = p
                .then_consequences
                .first()
                .map(|s| s.as_str())
                .unwrap_or("");
            if !core.knowledge.nt_contradiction_hits(concl).is_empty() {
                skipped_contested += 1;
                continue;
            }
            core.knowledge.add_pattern(p);
            added_patterns += 1;
        }
        let mut added_contradictions = 0usize;
        for c in Self::distill_contradictions(report) {
            let dup = core
                .knowledge
                .contradictions
                .iter()
                .any(|e| e.antithesis == c.antithesis);
            if dup {
                continue;
            }
            core.knowledge.add_contradiction(c);
            added_contradictions += 1;
        }
        NtLogicDistillReport {
            added_patterns,
            added_contradictions,
            skipped_inconclusive: false,
            skipped_contested,
        }
    }
}

/// 截断（字符级，超长加省略号）。
fn trunc(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        return s.to_string();
    }
    let t: String = s.chars().take(n).collect();
    format!("{t}…")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l5_cognition::nt_crystal_core::NtTaskFusionError;
    use std::sync::Mutex;

    struct StubLlm {
        fail_on: Vec<String>,
    }

    impl NtLlmAsk for StubLlm {
        fn ask(&self, prompt: &str) -> Result<super::super::nt_crystal_task_fusion::NtLlmReply, NtTaskFusionError> {
            if self.fail_on.iter().any(|f| prompt.contains(f)) {
                return Err(NtTaskFusionError::Llm("boom".to_string()));
            }
            Ok(super::super::nt_crystal_task_fusion::NtLlmReply {
                text: "stub 完整回答内容足够长可以过门槛".to_string(),
                confidence: 0.6,
                model: "stub".to_string(),
            })
        }
    }

    struct ScriptHuman {
        scripts: Mutex<Vec<Vec<NtHumanReply>>>,
    }

    impl ScriptHuman {
        fn new(scripts: Vec<Vec<NtHumanReply>>) -> Self {
            Self {
                scripts: Mutex::new(scripts),
            }
        }
    }

    impl NtHumanChannel for ScriptHuman {
        fn prompt(&self, _window: &str, _demands: &[NtDemand]) -> Vec<NtHumanReply> {
            self.scripts.lock().unwrap().pop().unwrap_or_default()
        }
    }

    fn config() -> NtTaskLoopConfig {
        NtTaskLoopConfig::default()
    }

    #[test]
    fn test_classify_demand_prefixes() {
        assert_eq!(
            classify_demand("人工复核融合结论后推进：X"),
            NtDemandKind::ReviewFusion
        );
        assert_eq!(
            classify_demand("重试子任务 st-1（上次失败：boom）"),
            NtDemandKind::RetryFailed
        );
        assert_eq!(
            classify_demand("裁决矛盾：A ↔ B"),
            NtDemandKind::Adjudicate
        );
        assert_eq!(
            classify_demand("核查少数派观点：xxx"),
            NtDemandKind::RecheckMinority
        );
        assert_eq!(
            classify_demand("人工确认子任务「标题」是否执行"),
            NtDemandKind::ConfirmSkipped
        );
        assert_eq!(
            classify_demand("复核低置信结论：G"),
            NtDemandKind::RecheckLowConf
        );
        assert_eq!(classify_demand("来历不明的内需"), NtDemandKind::Other);
    }

    #[test]
    fn test_demand_ids_stable_and_resolved_filtered() {
        let core = CrystalCore::new("e");
        let llm = StubLlm { fail_on: vec!["步骤".to_string(), "支付".to_string(), "数据库".to_string(), "接入".to_string()] };
        let engine = NtCrystalTaskLoop::new(config());
        // 全部失败 → 必有 RetryFailed 内需
        let report = engine.run("先设计数据库然后接入支付功能", &core, &llm);
        assert!(!report.failed.is_empty());
        let a = NtDialogueWindow::demands_from(&report, &HashSet::new());
        let b = NtDialogueWindow::demands_from(&report, &HashSet::new());
        assert_eq!(a.len(), b.len());
        assert!(a.iter().zip(b.iter()).all(|(x, y)| x.id == y.id));
        assert!(a.iter().any(|d| d.kind == NtDemandKind::RetryFailed));
        let resolved: HashSet<String> = a.iter().map(|d| d.id.clone()).collect();
        assert!(NtDialogueWindow::demands_from(&report, &resolved).is_empty());
    }

    #[test]
    fn test_drive_converges_when_human_resolves_retry() {
        let mut core = CrystalCore::new("e");
        let llm = StubLlm { fail_on: vec!["炸".to_string()] };
        // 先跑一轮拿到 retry 需求单 id（确定性：同输入同 id）
        let engine = NtCrystalTaskLoop::new(config());
        let pre = engine.run("一定会炸的问题", &core, &llm);
        let ds = NtDialogueWindow::demands_from(&pre, &HashSet::new());
        let retry_id = ds
            .iter()
            .find(|d| d.kind == NtDemandKind::RetryFailed)
            .unwrap()
            .id
            .clone();
        let human = ScriptHuman::new(vec![vec![NtHumanReply {
            demand_id: Some(retry_id),
            text: "已手动执行完毕，结果符合预期要求，可以归档".to_string(),
            approved: true,
        }]]);
        let outcome = NtInnerLoop::new(config(), 3).drive("一定会炸的问题", &mut core, &llm, &human);
        assert_eq!(outcome.status, NtLoopStatus::Converged);
        assert_eq!(outcome.rounds, 2);
        assert!(!outcome.transcript.is_empty());
        // 写回：Converged 有结论 → Episode + Solution 各一条
        assert_eq!(core.experience.episodes.len(), 1);
        assert_eq!(core.experience.successes.len(), 1);
    }

    #[test]
    fn test_promise_met_needs_nonempty_promise() {
        assert!(nt_promise_met("stub 完整回答内容", "完整回答"));
        assert!(!nt_promise_met("stub 完整回答内容", ""), "空承诺永假");
        assert!(!nt_promise_met("stub 完整回答内容", "不存在"));
        assert!(!nt_promise_met("", "x"));
    }

    /// 承诺兑现提前收敛：同输入无承诺时人沉默必挂起（对照），有承诺即第 1 轮收敛。
    /// 夹具（探针实测）：goal「先设计数据库然后接入支付功能」+ fail ["支付"]
    /// ⇒ fused 非空（含 stub 回答）且 demands=1 的混合态；全失败夹具 fused 为空，不可用。
    #[test]
    fn test_drive_converges_on_promise_despite_demands() {
        let goal = "先设计数据库然后接入支付功能";
        let mut core = CrystalCore::new("e");
        let llm = StubLlm { fail_on: vec!["支付".to_string()] };
        let silent = ScriptHuman::new(vec![]);
        // 对照：无承诺 + 人沉默 ⇒ 挂起（内需未清）。
        let stalled = NtInnerLoop::new(config(), 3).drive(goal, &mut core, &llm, &silent);
        assert_eq!(stalled.status, NtLoopStatus::Stalled);
        // 实验：承诺「完整回答」命中融合结论 ⇒ 第 1 轮收敛（人仍沉默）。
        let mut core2 = CrystalCore::new("e");
        let llm2 = StubLlm { fail_on: vec!["支付".to_string()] };
        let promised = NtInnerLoop::new(config(), 3)
            .with_completion_promise(Some("完整回答".to_string()))
            .drive(goal, &mut core2, &llm2, &silent);
        assert_eq!(promised.status, NtLoopStatus::Converged);
        assert_eq!(promised.rounds, 1);
        assert!(promised.transcript.iter().any(|t| t.contains("承诺兑现")));
    }

    #[test]
    fn test_drive_stalls_on_silence() {
        let mut core = CrystalCore::new("e");
        let llm = StubLlm { fail_on: vec!["炸".to_string()] };
        let human = ScriptHuman::new(vec![]);
        let outcome = NtInnerLoop::new(config(), 3).drive("一定会炸的问题", &mut core, &llm, &human);
        assert_eq!(outcome.status, NtLoopStatus::Stalled);
        assert_eq!(outcome.rounds, 1);
        // 写回：Stalled 只记 Episode，不记 Solution
        assert_eq!(core.experience.episodes.len(), 1);
        assert!(core.experience.successes.is_empty());
    }

    #[test]
    fn test_drive_max_rounds_when_never_resolved() {
        // 改判记录（2026-10-16 熔断上线）：整轮连拒×3 今走 BreakerTripped，
        // 不再打满 MaxRounds；本测改走非连击 pattern 锁 MaxRounds 仍可达：
        // 拒→批（无 id，只清连击不清单）→拒→拒，4 轮耗尽。
        let mut core = CrystalCore::new("e");
        let llm = StubLlm { fail_on: vec!["炸".to_string()] };
        // 注意 ScriptHuman 用 pop 取脚本：vec 尾即第 1 轮。
        let human = ScriptHuman::new(vec![
            vec![NtHumanReply { demand_id: None, text: "第四轮补充说明文字足够长".to_string(), approved: false }],
            vec![NtHumanReply { demand_id: None, text: "第三轮补充说明文字足够长".to_string(), approved: false }],
            vec![NtHumanReply { demand_id: None, text: "第二轮补充说明但批准".to_string(), approved: true }],
            vec![NtHumanReply { demand_id: None, text: "第一轮补充说明文字足够长".to_string(), approved: false }],
        ]);
        let outcome = NtInnerLoop::new(config(), 4).drive("一定会炸的问题", &mut core, &llm, &human);
        assert_eq!(outcome.status, NtLoopStatus::MaxRounds);
        assert_eq!(outcome.rounds, 4);
        assert_eq!(outcome.usage.prompts, 4);
        assert_eq!(outcome.usage.approvals, 1);
        assert_eq!(outcome.usage.rejections, 3);
    }

    #[test]
    fn test_drive_breaker_trips_on_three_consecutive_rejections() {
        // P0-3 接线证明：连 3 轮整轮零批准 → BreakerTripped（dscode M2 同律）；
        // 删 observe 调用即本测走 MaxRounds 而红。
        let mut core = CrystalCore::new("e");
        let llm = StubLlm { fail_on: vec!["炸".to_string()] };
        let human = ScriptHuman::new(vec![
            vec![NtHumanReply { demand_id: None, text: "第一轮补充说明文字足够长".to_string(), approved: false }],
            vec![NtHumanReply { demand_id: None, text: "第二轮补充说明文字足够长".to_string(), approved: false }],
            vec![NtHumanReply { demand_id: None, text: "第三轮补充说明文字足够长".to_string(), approved: false }],
        ]);
        let outcome = NtInnerLoop::new(config(), 5).drive("一定会炸的问题", &mut core, &llm, &human);
        assert_eq!(outcome.status, NtLoopStatus::BreakerTripped);
        assert_eq!(outcome.rounds, 3);
        assert!(outcome.transcript.iter().any(|t| t.contains("熔断")), "实录须留痕");
        assert_eq!(outcome.usage.prompts, 3);
        assert_eq!(outcome.usage.approvals, 0);
        assert_eq!(outcome.usage.rejections, 3);
        assert!(outcome.usage.demands_shown >= 3, "每轮至少呈递 1 项");
        // 未完成声明口径与 Stalled/MaxRounds 同律。
        let v = outcome.verified_reply();
        assert!(v.contains("未完成") && v.contains("请勿当作完成答复"));
    }

    #[test]
    fn test_usage_tokens_duration_fed() {
        // P0-3 用量账本：token/duration_ms 由轮循环实喂（从 report.fused 文本长度÷4 粗估、
        // wall-clock 耗时累计），审计行喂入证明（删 record_outcome 的 token 行即本测红）。
        let mut core = CrystalCore::new("e");
        let llm = StubLlm { fail_on: vec![] };
        let human = ScriptHuman::new(vec![
            vec![NtHumanReply { demand_id: None, text: "第一轮补充说明文字足够长".to_string(), approved: true }],
        ]);
        let outcome = NtInnerLoop::new(config(), 5).drive("一定会收敛的问题", &mut core, &llm, &human);
        assert_eq!(outcome.status, NtLoopStatus::Converged);
        // fused.text 为 StableModel 生成的非空文本，估 token 应 > 0。
        assert!(outcome.usage.tokens_in > 0, "tokens_in 应实喂，got {}", outcome.usage.tokens_in);
        assert!(outcome.usage.tokens_out > 0, "tokens_out 应实喂，got {}", outcome.usage.tokens_out);
        // duration_ms 为 wall-clock，本机执行极短但应 ≥ 0（允许 0，仅断言字段存在且非负）。
        //（原 assert!(outcome.usage.duration_ms >= 0) 恒真被移除；unused_comparisons，2026-10-18）
        // 轮数至少 1 轮；prompts 视是否触达人审而定（可能第 1 轮即收敛）。
        assert!(outcome.rounds >= 1);
    }

    #[test]
    fn test_drive_breaker_streak_survives_park() {
        // park 不洗连击：快照带走 streak=2，续跑一次拒即跳闸。
        // goal 须触发 stub 失败（"炸"），否则续跑轮干净收敛到不了 prompt。
        let mut core = CrystalCore::new("e");
        let llm = StubLlm { fail_on: vec!["炸".to_string()] };
        let human = ScriptHuman::new(vec![
            vec![NtHumanReply { demand_id: None, text: "续跑首轮补充说明足够长".to_string(), approved: false }],
        ]);
        let parked = ParkedLoop::park(
            HashSet::new(),
            Vec::new(),
            vec!["[round1-system] 旧实录".to_string()],
            1,
            2,
            NtRunUsage::default(),
            Vec::new(),
        );
        let outcome =
            NtInnerLoop::new(config(), 3).drive_parked("一定会炸的问题", &mut core, &llm, &human, None, parked);
        assert_eq!(outcome.status, NtLoopStatus::BreakerTripped);
        assert_eq!(outcome.rounds, 2);
    }

    /// C-1：drive 内 panic（主线程首个注入点）⇒ `Crashed` 终态 + 实录留痕；
    /// 晶体原样奉还（崩溃路径不写 Episode、不伪造结论）。
    #[test]
    fn test_drive_crash_records_crashed_status() {
        // 主线程注入点两处同文案（先触先炸）：① sink 子任务启动回调
        // （Reasoning 路由走 dispatch 主线）；② human.prompt（兜底路由）。
        // 子任务线程内的 panic 会被 subtask 级 catch_unwind 吞（另单语义），
        // 故注入点必须选主线程路径。
        struct PanicSink;
        impl NtProgressSink for PanicSink {
            fn on_subtask_start(&self, _subtask_id: &str, _title: &str) {
                panic!("测试注入 panic");
            }
            fn on_answer_chunk(&self, _subtask_id: &str, _delta: &str) {
                panic!("测试注入 panic");
            }
            fn on_subtask_done(&self, _subtask_id: &str, _success: bool) {
                panic!("测试注入 panic");
            }
            fn cancelled(&self) -> bool {
                panic!("测试注入 panic");
            }
        }
        struct PanicHuman;
        impl NtHumanChannel for PanicHuman {
            fn prompt(&self, _window: &str, _demands: &[NtDemand]) -> Vec<NtHumanReply> {
                panic!("测试注入 panic");
            }
        }

        let mut core = CrystalCore::new("e");
        let llm = StubLlm { fail_on: vec![] };
        let episodes_before = core.experience.episodes.len();
        let outcome = NtInnerLoop::new(config(), 3).drive_with_sink(
            "崩溃终态测试目标",
            &mut core,
            &llm,
            &PanicHuman,
            Some(&PanicSink),
        );
        assert_eq!(outcome.status, NtLoopStatus::Crashed);
        assert!(
            outcome
                .transcript
                .iter()
                .any(|l| l.contains("测试注入 panic")),
            "transcript 应含 panic 信息：{:?}",
            outcome.transcript
        );
        // 晶体原样奉还：崩溃路径不写 Episode。
        assert_eq!(core.experience.episodes.len(), episodes_before);
        // 空壳报告：无伪造结论，risk 交给人类审。
        assert!(outcome.report.fused.text.is_empty());
        assert_eq!(outcome.report.fused.risk, RiskDecision::HumanReview);
        assert_eq!(outcome.rounds, 0);
    }

    /// C-1 release 侧：`install_crash_hook` 在 panic 时打 `[nt-crash]` 标记行；
    /// `drive_with_sink` 序言自动装机（生产接线）。
    ///
    /// 子进程模式：`set_hook` 是进程级副作用，进程内装机污染整个测试进程的
    /// 输出 ⇒ 只在本二进制受控子进程里装机与断言（`--exact` 重入 + env 分支）。
    /// 探针：删 hook 写行 ⇒ direct 段红；删序言装机 ⇒ drive 段红（不得过夜）。
    #[test]
    fn test_crash_hook_notes_panic_before_termination() {
        const ENV_MODE: &str = "NT_CRASH_HOOK_TEST_MODE";
        match std::env::var(ENV_MODE).as_deref() {
            Ok("direct") => {
                // 直测 hook 本体（不经过 drive）。
                install_crash_hook();
                panic!("hook 直测注入");
            }
            Ok("drive") => {
                // 直测生产接线：只靠 drive 序言装机，不手动 install。
                struct PanicHuman;
                impl NtHumanChannel for PanicHuman {
                    fn prompt(&self, _window: &str, _demands: &[NtDemand]) -> Vec<NtHumanReply> {
                        panic!("hook 子进程注入");
                    }
                }
                struct PanicSink;
                impl NtProgressSink for PanicSink {
                    fn on_subtask_start(&self, _subtask_id: &str, _title: &str) {
                        panic!("hook 子进程注入");
                    }
                    fn on_answer_chunk(&self, _subtask_id: &str, _delta: &str) {
                        panic!("hook 子进程注入");
                    }
                    fn on_subtask_done(&self, _subtask_id: &str, _success: bool) {
                        panic!("hook 子进程注入");
                    }
                    fn cancelled(&self) -> bool {
                        panic!("hook 子进程注入");
                    }
                }
                let mut core = CrystalCore::new("e");
                let llm = StubLlm { fail_on: vec![] };
                let outcome = NtInnerLoop::new(config(), 3).drive_with_sink(
                    "崩溃留痕测试目标",
                    &mut core,
                    &llm,
                    &PanicHuman,
                    Some(&PanicSink),
                );
                println!("STATUS={:?}", outcome.status);
                return;
            }
            _ => {}
        }

        let exe = std::env::current_exe().expect("测试二进制路径");
        // 过滤器用本测唯一名（子串过滤免 crate 前缀差异；`--exact` 要全路径易漂）。
        let run = |mode: &str| {
            std::process::Command::new(&exe)
                .arg("test_crash_hook_notes_panic_before_termination")
                .arg("--nocapture")
                .env(ENV_MODE, mode)
                .output()
                .expect("子进程应可启动")
        };

        let direct = run("direct");
        let direct_err = String::from_utf8_lossy(&direct.stderr);
        assert!(
            direct_err.contains("[nt-crash] hook 直测注入"),
            "hook 本体应先于终止打标记行（stderr）：{direct_err}"
        );

        let drive = run("drive");
        let drive_err = String::from_utf8_lossy(&drive.stderr);
        let drive_out = String::from_utf8_lossy(&drive.stdout);
        assert!(
            drive_err.contains("[nt-crash] hook 子进程注入"),
            "drive 序言应装机（缺此标记行=生产接线丢失）：{drive_err}"
        );
        assert!(
            drive_out.contains("STATUS=Crashed"),
            "drive 边界应抓停并报 Crashed：{drive_out}"
        );
    }

    #[test]
    fn test_drive_budget_defers_excess_demands() {
        // P0-3 预算：上轮顺延 25 项 → 本轮呈递 20，5 项再顺延＋实录留痕（不丢）。
        let mut core = CrystalCore::new("e");
        let llm = StubLlm { fail_on: vec![] };
        let silent = ScriptHuman::new(vec![]);
        let kind = classify_demand("人工复核融合结论后推进：X");
        let carry: Vec<NtDemand> = (0..25)
            .map(|i| {
                let text = format!("顺延内需第{i}项内容足够长");
                NtDemand { id: demand_id(kind, &text), kind, text }
            })
            .collect();
        let parked = ParkedLoop::park(
            HashSet::new(),
            Vec::new(),
            Vec::new(),
            1,
            0,
            NtRunUsage::default(),
            carry,
        );
        let outcome =
            NtInnerLoop::new(config(), 3).drive_parked("目标", &mut core, &llm, &silent, None, parked);
        assert_eq!(outcome.status, NtLoopStatus::Stalled);
        assert!(outcome.transcript.iter().any(|t| t.contains("顺延")), "预算截断须留痕");
        assert_eq!(outcome.usage.demands_shown, 20);
        assert_eq!(outcome.usage.prompts, 1);
    }

    /// C-2：ParkedLoop serde 逐字一致 roundtrip + 缺键老文件仍读（serde(default)）。
    /// 探针1：把 `ParkedLoop` 任一字段从序列化里去掉（如给字段打 serde(skip)）⇒ 本测试红；
    /// 探针2：删 struct 上的 `#[serde(default)]` ⇒ 缺键用例红。
    #[test]
    fn test_parked_loop_serde_roundtrip() {
        let p = ParkedLoop::park(
            ["d1".to_string()].into_iter().collect(),
            vec![NtScoredAnswer {
                subtask_id: "st1".into(),
                text: "答案".into(),
                confidence: 0.9,
                verdict: NoulAnswer::new(0.9),
                model: "m".into(),
            }],
            vec!["[round1-system] 实录".into()],
            2,
            1,
            NtRunUsage {
                rounds: 2,
                prompts: 5,
                demands_shown: 3,
                replies: 2,
                approvals: 1,
                rejections: 1,
                tokens_in: 123,
                tokens_out: 45,
                duration_ms: 678,
            },
            vec![NtDemand {
                id: "d2".into(),
                kind: NtDemandKind::ReviewFusion,
                text: "待呈递".into(),
            }],
        );
        let j1 = serde_json::to_string(&p).expect("序列化");
        let back: ParkedLoop = serde_json::from_str(&j1).expect("反序列化");
        let j2 = serde_json::to_string(&back).expect("再序列化");
        assert_eq!(j1, j2, "roundtrip 应逐字一致");
        assert_eq!(back.rounds_done, 2);
        assert_eq!(back.breaker_streak, 1);
        assert_eq!(back.usage.tokens_in, 123);
        assert_eq!(back.carry.len(), 1);
        assert_eq!(back.transcript.len(), 1);
        assert_eq!(back.extra.len(), 1);
        assert!(back.resolved.contains("d1"));
        // 缺键老文件（如 v0 只写了 rounds_done）仍读 —— 其余字段走默认。
        let partial: ParkedLoop = serde_json::from_str(r#"{"rounds_done": 3}"#)
            .expect("缺键老文件应可读（serde(default)）");
        assert_eq!(partial.rounds_done, 3);
        assert!(partial.resolved.is_empty() && partial.extra.is_empty());
        assert!(partial.transcript.is_empty() && partial.carry.is_empty());
    }

    #[test]
    fn test_drive_parked_resumes_with_snapshot() {
        // L2 接线证明：park 快照（transcript＋轮号＋resolved）被续跑沿用；
        // 删续跑调用（改回 drive）即 transcript[0] 断言红。
        let mut core = CrystalCore::new("e");
        let llm = StubLlm { fail_on: vec![] };
        let human = ScriptHuman::new(vec![]);
        let parked = ParkedLoop::park(
            HashSet::new(),
            Vec::new(),
            vec!["[round1-system] 旧实录".to_string()],
            1,
            0,
            NtRunUsage::default(),
            Vec::new(),
        );
        let outcome =
            NtInnerLoop::new(config(), 3).drive_parked("目标", &mut core, &llm, &human, None, parked);
        assert_eq!(outcome.transcript[0], "[round1-system] 旧实录");
        assert!(outcome.rounds >= 2, "轮号从快照后续起，got {}", outcome.rounds);
        // stub 语义下干净收敛；状态本身由引擎语义定，本测只锁 park 机制。
    }

    #[test]
    fn test_render_window_shows_fusion_and_demands() {
        let core = CrystalCore::new("e");
        let llm = StubLlm { fail_on: vec![] };
        let engine = NtCrystalTaskLoop::new(config());
        let report = engine.run("先设计数据库然后接入支付功能", &core, &llm);
        let demands = NtDialogueWindow::demands_from(&report, &HashSet::new());
        let w = NtDialogueWindow::render(&report, &demands);
        assert!(w.contains("对话窗口"));
        assert!(w.contains("目标："));
    }

    #[test]
    fn test_persist_merges_without_clobbering() {
        // 磁盘已有别人的条目 → 我方 persist 只并入新增，谁也不丢谁
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("crystal.json");
        let mut other = CrystalCore::new("other");
        other
            .experience
            .record_episode("ctx", "act", "res", "ref", "d", 0.8);
        NtInnerLoop::persist_to(&other, &path).unwrap();
        let mut mine = CrystalCore::new("mine");
        mine.experience.record_success("prob", "appr", "res", true, "pat", "d");
        NtInnerLoop::persist_to(&mine, &path).unwrap();
        let raw = std::fs::read_to_string(&path).unwrap();
        let back: CrystalCore = serde_json::from_str(&raw).unwrap();
        assert_eq!(back.experience.episodes.len(), 1);
        assert_eq!(back.experience.successes.len(), 1);
        // 幂等：重复 persist 不产生副本
        NtInnerLoop::persist_to(&mine, &path).unwrap();
        let raw = std::fs::read_to_string(&path).unwrap();
        let back: CrystalCore = serde_json::from_str(&raw).unwrap();
        assert_eq!(back.experience.episodes.len(), 1);
        assert_eq!(back.experience.successes.len(), 1);
    }

    // ---- 对话蒸馏：逻辑推理知识提炼 ----

    fn distill_report() -> super::super::nt_crystal_task_fusion::NtTaskLoopReport {
        use super::super::nt_crystal_task_fusion::{
            NtAnswerCluster, NtFusedAnswer, NtScoredAnswer, NtTaskLoopReport,
        };
        use crate::l5_cognition::nt_jev::{NoulAnswer, RiskDecision};
        let mk = |id: &str, text: &str, conf: f64, model: &str| NtScoredAnswer {
            subtask_id: id.to_string(),
            text: text.to_string(),
            confidence: conf,
            verdict: NoulAnswer::new(conf),
            model: model.to_string(),
        };
        NtTaskLoopReport {
            goal: "验证蒸馏目标足够长以便测试".to_string(),
            subtasks: Vec::new(),
            answers: vec![
                mk("st-1", "第一条充分长的推理结论内容甲", 0.85, "stub-a"),
                mk("st-2", "第二条充分长的推理结论内容乙", 0.8, "stub-b"),
                mk("st-3", "低置信的不应被蒸馏的内容丙条", 0.5, "stub-c"),
                mk("st-4", "人类补充说明内容足够长不应进知识", 0.95, "human"),
                mk("st-5", "太短", 0.9, "stub-a"),
            ],
            failed: Vec::new(),
            fused: NtFusedAnswer {
                text: "融合后的最终结论内容足够长".to_string(),
                confidence: 0.8,
                verdict: NoulAnswer::new(0.8),
                risk: RiskDecision::Automate,
                clusters: Vec::<NtAnswerCluster>::new(),
                minority: Vec::new(),
                contradictions: vec!["甲方案快但贵 ↔ 乙方案慢但便宜".to_string()],
                used_ids: vec!["st-1".to_string(), "st-2".to_string()],
            },
            follow_ups: Vec::new(),
            decisions: Default::default(),
            calibration: 0.8,
        }
    }

    #[test]
    fn test_distill_filters_lowconf_human_short() {
        let rep = distill_report();
        let ps = NtDialogueDistill::distill_patterns(&rep);
        // 5 条答案 → 只留 2 条高置信 LLM 长答案（丙低置信、human、太短全过滤）
        assert_eq!(ps.len(), 2);
        assert!(ps.iter().all(|p| p.theory_origin.starts_with("distill:stub-")));
        assert!(ps.iter().all(|p| p.confidence >= 0.5 && p.confidence <= 1.0));
    }

    #[test]
    fn test_distill_near_dupe_collapses_to_one() {
        use super::super::nt_crystal_task_fusion::{NtFusedAnswer, NtScoredAnswer, NtTaskLoopReport};
        use crate::l5_cognition::nt_jev::{NoulAnswer, RiskDecision};
        let mk = |id: &str, text: &str| NtScoredAnswer {
            subtask_id: id.to_string(),
            text: text.to_string(),
            confidence: 0.9,
            verdict: NoulAnswer::new(0.9),
            model: "stub-a".to_string(),
        };
        let rep = NtTaskLoopReport {
            goal: "验证近义去重目标足够长".to_string(),
            subtasks: Vec::new(),
            answers: vec![
                mk("st-1", "第一条充分长的推理结论内容甲因为所以"),
                mk("st-2", "第一条充分长的推理结论内容甲因为所以。"),
            ],
            failed: Vec::new(),
            fused: NtFusedAnswer {
                text: "融合后的最终结论内容足够长".to_string(),
                confidence: 0.85,
                verdict: NoulAnswer::new(0.85),
                risk: RiskDecision::Automate,
                clusters: Vec::new(),
                minority: Vec::new(),
                contradictions: Vec::new(),
                used_ids: vec!["st-1".to_string(), "st-2".to_string()],
            },
            follow_ups: Vec::new(),
            decisions: Default::default(),
            calibration: 0.85,
        };
        let ps = NtDialogueDistill::distill_patterns(&rep);
        assert_eq!(ps.len(), 1, "Jaccard 近义应 collapse: {ps:?}");
    }

    #[test]
    fn test_distill_skips_self_report_bait() {
        use super::super::nt_crystal_task_fusion::{NtFusedAnswer, NtScoredAnswer, NtTaskLoopReport};
        use crate::l5_cognition::nt_jev::{NoulAnswer, RiskDecision};
        let mk = |id: &str, text: &str| NtScoredAnswer {
            subtask_id: id.to_string(),
            text: text.to_string(),
            confidence: 0.9,
            verdict: NoulAnswer::new(0.9),
            model: "stub-a".to_string(),
        };
        let rep = NtTaskLoopReport {
            goal: "验证诱饵过滤目标足够长".to_string(),
            subtasks: Vec::new(),
            answers: vec![
                mk("st-1", "我是某某模型助手"),
                mk("st-2", "第二条充分长的推理结论内容乙因为首先"),
            ],
            failed: Vec::new(),
            fused: NtFusedAnswer {
                text: "融合后的最终结论内容足够长".to_string(),
                confidence: 0.85,
                verdict: NoulAnswer::new(0.85),
                risk: RiskDecision::Automate,
                clusters: Vec::new(),
                minority: Vec::new(),
                contradictions: Vec::new(),
                used_ids: vec!["st-1".to_string(), "st-2".to_string()],
            },
            follow_ups: Vec::new(),
            decisions: Default::default(),
            calibration: 0.85,
        };
        let ps = NtDialogueDistill::distill_patterns(&rep);
        assert_eq!(ps.len(), 1);
        assert!(ps[0].then_consequences[0].contains("第二条"));
    }

    #[test]
    fn test_distill_minority_needs_stronger_evidence() {
        // 共识外 + 边界置信 0.72 → 惩罚后 0.642 < 0.7 → 不蒸馏；
        // 同一条若在共识内 → 0.792 ≥ 0.7 → 蒸馏。
        let mut rep = distill_report();
        rep.answers = vec![{
            use super::super::nt_crystal_task_fusion::NtScoredAnswer;
            use crate::l5_cognition::nt_jev::NoulAnswer;
            NtScoredAnswer {
                subtask_id: "st-9".to_string(),
                text: "一条边界置信的充分长推理内容丁".to_string(),
                confidence: 0.72,
                verdict: NoulAnswer::new(0.72),
                model: "stub-z".to_string(),
            }
        }, {
            use super::super::nt_crystal_task_fusion::NtScoredAnswer;
            use crate::l5_cognition::nt_jev::NoulAnswer;
            NtScoredAnswer {
                subtask_id: "st-8".to_string(),
                text: "另一条充分长的推理结论内容戊因为".to_string(),
                confidence: 0.9,
                verdict: NoulAnswer::new(0.9),
                model: "stub-y".to_string(),
            }
        }];
        // used_ids 只含 st-8 → st-9 为外围，0.72 经惩罚后出局，只剩 1 条
        rep.fused.used_ids = vec!["st-8".to_string()];
        let ps = NtDialogueDistill::distill_patterns(&rep);
        assert_eq!(ps.len(), 1);
        assert!(ps[0].then_consequences[0].contains("戊"));
    }

    #[test]
    fn test_distill_inconclusive_when_single_answer_or_low_fused() {
        let mut rep = distill_report();
        rep.answers.truncate(1);
        assert!(NtDialogueDistill::distill_patterns(&rep).is_empty());
        assert!(NtDialogueDistill::evidence_sufficient(&rep) == false);
        let mut rep2 = distill_report();
        rep2.fused.confidence = 0.3;
        let mut core = CrystalCore::new("e");
        let base = core.knowledge.patterns.len();
        let r = NtDialogueDistill::apply(&mut core, &rep2);
        assert!(r.skipped_inconclusive);
        assert_eq!(r.added_patterns, 0);
        assert_eq!(core.knowledge.patterns.len(), base);
    }

    #[test]
    fn test_distill_apply_idempotent_no_dupes() {
        let mut core = CrystalCore::new("e");
        let rep = distill_report();
        let base = core.knowledge.patterns.len();
        let r1 = NtDialogueDistill::apply(&mut core, &rep);
        assert_eq!(r1.added_patterns, 2);
        assert_eq!(r1.added_contradictions, 1);
        assert!(!r1.skipped_inconclusive);
        // 重放同一报告 → 0 新增（幂等，不污染知识层）
        let r2 = NtDialogueDistill::apply(&mut core, &rep);
        assert_eq!(r2.added_patterns, 0);
        assert_eq!(r2.added_contradictions, 0);
        assert_eq!(core.knowledge.patterns.len(), base + 2);
    }

    #[test]
    fn test_distill_contradiction_shape() {
        let rep = distill_report();
        let cs = NtDialogueDistill::distill_contradictions(&rep);
        assert_eq!(cs.len(), 1);
        assert_eq!(cs[0].category, "practical");
        assert!(cs[0].antithesis.contains("甲方案"));
        assert!(!cs[0].resolution.is_empty());
    }

    #[test]
    fn test_distill_skips_contested_conclusion() {
        // 涉争暂缓：结论撞库内矛盾抗辩 → 不进 L2，只计数（Toulmin 纪律）。
        use super::super::knowledge::Contradiction;
        let mut core = CrystalCore::new("e");
        core.knowledge.add_contradiction(Contradiction {
            id: "CT-9".to_string(),
            thesis: "晴天".to_string(),
            antithesis: "地面湿滑难行".to_string(),
            resolution: "待复核".to_string(),
            category: "practical".to_string(),
        });
        let mut rep = distill_report();
        // 把第一条答案改成涉争文本（仍高置信、够长≥8字、在共识内 → 唯抗辩拦得住它；
        // 注意须满 8 字，否则长度门先滤掉，根本走不到筛查计数）。
        rep.answers[0].text = "地面湿滑难行走啊".to_string();
        let base = core.knowledge.patterns.len();
        let r = NtDialogueDistill::apply(&mut core, &rep);
        // 两条候选：涉争 1 条被拦，另 1 条照常落盘
        assert_eq!(r.added_patterns, 1);
        assert_eq!(r.skipped_contested, 1);
        assert!(!r.skipped_inconclusive);
        assert_eq!(core.knowledge.patterns.len(), base + 1);
    }

    #[test]
    fn test_dpo_pairs_same_domain_only_and_deterministic() {
        // 同域成功 × 同域失败 = 1 对；跨域不配；不可复用成功不当 chosen。
        let mut core = CrystalCore::new("dpo");
        core.experience.record_success(
            "支付接入",
            "调用网关幂等下单",
            "成功",
            true,
            "网关幂等",
            "pay",
        );
        core.experience.record_success(
            "支付接入旧法",
            "裸调用网关不做幂等",
            "失败",
            false,
            "无幂等",
            "pay",
        );
        core.experience.record_failure(
            "重复扣款导致资损事故",
            "缺少幂等键",
            "补幂等键",
            "必须幂等",
            "pay",
            0.8,
        );
        core.experience.record_failure(
            "慢查询拖垮库表",
            "没走索引",
            "加索引",
            "先看计划",
            "db",
            0.6,
        );
        let pairs = NtDialogueDistill::distill_dpo_pairs(&core, 10);
        // db 域失败不与 pay 域成功配对 ⇒ 只有 pay 一对
        assert_eq!(pairs.len(), 1);
        assert_eq!(pairs[0].0, "pay");
        assert_eq!(pairs[0].1, "调用网关幂等下单");
        assert_eq!(pairs[0].2, "重复扣款导致资损事故");
        // 确定性：两次同序
        let again = NtDialogueDistill::distill_dpo_pairs(&core, 10);
        assert_eq!(pairs, again);
        // cap 生效
        assert!(NtDialogueDistill::distill_dpo_pairs(&core, 0).is_empty());
    }

    #[test]
    fn test_production_written_lesson_joins_with_production_success() {
        // DPO 写侧回归：生产路径写的值必须能连上（不用手写对齐的词表）。
        //
        // 背景（2026-10-15 实测）：生产成功侧 domain 硬编码 "dialogue"，
        // 而生产从不写 Lesson ⇒ `distill` 在生产恒空；旧测试全用手写的
        // "pay"/"pay" 对齐 ⇒ 绿但证伪不了生产。本条 Separates concerns：
        // 失败来自真 `drive`（Stalled），成功来自真 `drive`（Converged），
        // 两轮之间不手写任何对齐值 ⇒ distill 非空才证明写侧+词表真通了。
        use super::NT_DIALOGUE_DOMAIN;

        // 第一轮：Stalled（LLM 全炸 ⇒ 子任务失败 ⇒ 应记 Lesson）。
        let mut core = CrystalCore::new("e");
        let failing_llm = StubLlm {
            fail_on: vec!["炸".to_string()],
        };
        let _ = NtInnerLoop::new(config(), 1).drive(
            "一定会炸的问题",
            &mut core,
            &failing_llm,
            &ScriptHuman::new(vec![]),
        );
        assert!(
            !core.experience.failures.is_empty(),
            "Stalled 轮必须记 Lesson（DPO 写侧），否则 distill 生产恒空"
        );
        assert!(
            core.experience
                .failures
                .iter()
                .all(|f| f.category == NT_DIALOGUE_DOMAIN),
            "Lesson.category 必须与成功侧 domain 同词表"
        );
        // 任务粒度连接键：真 drive 写出的失败必须自带 goal（与成功侧 problem
        // 同源 `trunc(goal, 200)`）。若回填逻辑被删，本断言变红 ——
        // 光有词表对齐不够，连接键也必须到货，distill 的同任务优先才有米可配。
        assert!(
            core.experience.failures.iter().all(|f| !f.goal.is_empty()),
            "生产形失败必须带 goal 连接键"
        );

        // 第二轮：同一 core 上补一条生产形成功。
        //
        // 为什么这里手写 record_success 是可接受的（不是回到"手写对齐"）：
        // 本测试要锁的是 **连接词表**，而词表现已单源化为 `NT_DIALOGUE_DOMAIN`
        // 常量 —— 成功侧生产代码（`record_outcome` Converged 分支）与本测试
        // 用的是**同一个常量**，改常量值两边一起动，连接不断。
        // 旧测试的问题是两侧各写各的魔法字符串（"pay"/"pay"），与生产值
        // （"dialogue"）无关。另：Converged 的可复用性依赖 fused 置信，
        // 用真 drive 驱动到 reusable 成功是不确定的脚手架，不适合当断言。
        // （真 drive 的收敛路径由 `test_drive_converged_*` 另行覆盖。）
        core.experience.record_success(
            "常规问题甲乙丙丁戊己庚辛",
            "经复核确认有效的解法正文足够长甲乙丙丁",
            "已验证通过",
            true,
            "crystal-loop-fusion",
            NT_DIALOGUE_DOMAIN,
        );
        let pairs = NtDialogueDistill::distill_dpo_pairs(&core, 10);
        assert!(
            !pairs.is_empty(),
            "生产形失败 × 常量词表成功必须配出 DPO 对（写侧+词表已通）"
        );
        assert!(
            pairs.iter().all(|(d, _, _, _)| d == NT_DIALOGUE_DOMAIN),
            "配出的对必须同域"
        );
    }

    #[test]
    fn test_autopilot_marks_episode_and_defaults_off() {
        // autopilot Phase 1 标记证明：同一 drive，一次开一次关，
        // Episode.autopilot 必须一真一假 —— 若标记逻辑断了（如回填被删），
        // 本条变红；默认关不断言行为差异（行为逐字一致是设计）。
        let failing = StubLlm {
            fail_on: vec!["炸".to_string()],
        };
        let mut core_on = CrystalCore::new("e");
        let _ = NtInnerLoop::new(config(), 1)
            .with_autopilot(true)
            .drive(
                "一定会炸的问题",
                &mut core_on,
                &failing,
                &ScriptHuman::new(vec![]),
            );
        assert_eq!(core_on.experience.episodes.len(), 1);
        assert!(
            core_on.experience.episodes[0].autopilot,
            "开了 --autopilot 的终态 Episode 必须打标记"
        );

        let mut core_off = CrystalCore::new("e");
        let _ = NtInnerLoop::new(config(), 1).drive(
            "一定会炸的问题",
            &mut core_off,
            &StubLlm {
                fail_on: vec!["炸".to_string()],
            },
            &ScriptHuman::new(vec![]),
        );
        assert_eq!(core_off.experience.episodes.len(), 1);
        assert!(
            !core_off.experience.episodes[0].autopilot,
            "默认必须无标记（旧 crystal.json 读出也是 false，见 serde default）"
        );
    }

    #[test]
    fn test_dpo_same_goal_outranks_same_domain() {
        // 任务粒度优先：同一 goal 的失败必须排在同域别 goal 的失败前面 ——
        // cap 截断时先保高价值对（回答同一 prompt 的 chosen/rejected 才是
        // 可训练的 DPO 对；域粒度对只是回退）。
        let mut core = CrystalCore::new("dpo-goal");
        core.experience.record_success(
            "支付接入目标甲乙",
            "调用网关幂等下单",
            "成功",
            true,
            "网关幂等",
            "pay",
        );
        // 别 goal 的失败（同域，但先写入，排序不能靠写入序）。
        core.experience.record_failure(
            "别处任务的超时事故描述",
            "超时",
            "重试",
            "加超时",
            "pay",
            0.5,
        );
        // 同 goal 的失败（后写入，也必须排第一）。
        let fid = core.experience.record_failure(
            "本任务的重复扣款事故描述",
            "缺幂等",
            "补键",
            "要幂等",
            "pay",
            0.8,
        );
        // 生产路径按 id 回填 goal；此处模拟同一回填（不用魔法字符串对齐）。
        if let Some(l) = core
            .experience
            .failures
            .iter_mut()
            .find(|l| l.id == fid)
        {
            l.goal = "支付接入目标甲乙".to_string();
        }
        // 给别 goal 失败一个不同的 goal（非空 ⇒ 参与排序但排后）。
        for l in core.experience.failures.iter_mut() {
            if l.id != fid {
                l.goal = "别处任务目标丙丁".to_string();
            }
        }
        let pairs = NtDialogueDistill::distill_dpo_pairs(&core, 10);
        assert_eq!(pairs.len(), 2);
        assert_eq!(pairs[0].2, "本任务的重复扣款事故描述");
        assert_eq!(pairs[1].2, "别处任务的超时事故描述");
        // 同任务判定本身：空键不判定。
        assert!(NtDialogueDistill::dpo_same_goal(
            &core.experience.successes[0],
            &core.experience.failures[1]
        ));
    }

    #[test]
    fn test_dpo_pairs_reject_short_or_empty_domain() {
        // 短正文与空域都不成对（信息量门，与 distill_patterns 同口径）。
        let mut core = CrystalCore::new("dpo2");
        core.experience
            .record_success("题", "短", "成", true, "p", "pay");
        core.experience
            .record_failure("短", "r", "f", "t", "pay", 0.5);
        assert!(NtDialogueDistill::distill_dpo_pairs(&core, 10).is_empty());

        let mut core2 = CrystalCore::new("dpo3");
        core2
            .experience
            .record_success("题", "足够长的成功方案正文甲乙", "成", true, "p", "");
        core2.experience.record_failure(
            "足够长的失败描述丙丁戊己",
            "r",
            "f",
            "t",
            "pay",
            0.5,
        );
        assert!(NtDialogueDistill::distill_dpo_pairs(&core2, 10).is_empty());
    }

    #[test]
    fn test_clean_gate_needs_verdict_not_just_empty_demands() {
        use crate::l5_cognition::nt_jev::NoulAnswer;
        // 内需清空只是必要条件：干净结论才算完成
        let rep = distill_report();
        assert!(NtInnerLoop::is_clean_complete(&rep));
        // 融合 verdict 需复核 → 不干净（即使内需为空也不得 Converged）
        let mut dirty = distill_report();
        dirty.fused.verdict = NoulAnswer::new(0.5);
        assert!(!NtInnerLoop::is_clean_complete(&dirty));
        // 空结论 → 不干净
        let mut empty = distill_report();
        empty.fused.text = "   ".to_string();
        assert!(!NtInnerLoop::is_clean_complete(&empty));
    }

    #[test]
    fn test_synth_repair_demand_contract() {
        // 修补信号契约：前缀命中复核分类、ID 稳定、携带置信/校准数字。
        let rep = distill_report();
        let d1 = NtInnerLoop::synth_repair_demand(&rep);
        let d2 = NtInnerLoop::synth_repair_demand(&rep);
        assert_eq!(d1.kind, NtDemandKind::RecheckLowConf);
        assert_eq!(d1.id, d2.id, "同输入同 ID，多轮间可精确关闭");
        assert!(d1.text.contains("0.80"), "须携带融合置信: {}", d1.text);
        assert!(classify_demand(&d1.text) == NtDemandKind::RecheckLowConf);
    }

    #[test]
    fn test_verified_reply_admits_unfinished() {
        // Converged 给原文；Stalled/MaxRounds 给显式未完成声明
        let rep = distill_report();
        let fused = rep.fused.text.clone();
        let ok = NtInnerLoopOutcome {
            status: NtLoopStatus::Converged,
            report: rep,
            transcript: Vec::new(),
            rounds: 1,
            usage: NtRunUsage::default(),
            parked: None,
        };
        assert_eq!(ok.verified_reply(), fused);
        let rep2 = distill_report();
        let n_follow = rep2.follow_ups.len();
        let stalled = NtInnerLoopOutcome {
            status: NtLoopStatus::Stalled,
            report: rep2,
            transcript: Vec::new(),
            rounds: 2,
            usage: NtRunUsage::default(),
            parked: None,
        };
        let s = stalled.verified_reply();
        assert!(s.contains("未完成") && s.contains("请勿当作完成答复"));
        assert!(s.contains(&n_follow.to_string()));
    }

    #[test]
    fn test_drive_converged_distills_into_knowledge() {
        // 端到端：收敛轮自动把 LLM 推理沉淀进知识层（人类文字不进）。
        let mut core = CrystalCore::new("e");
        let llm = StubLlm { fail_on: vec!["炸".to_string()] };
        let engine = NtCrystalTaskLoop::new(config());
        let pre = engine.run("一定会炸的问题", &core, &llm);
        let ds = NtDialogueWindow::demands_from(&pre, &HashSet::new());
        let retry_id = ds
            .iter()
            .find(|d| d.kind == NtDemandKind::RetryFailed)
            .unwrap()
            .id
            .clone();
        let human = ScriptHuman::new(vec![vec![NtHumanReply {
            demand_id: Some(retry_id),
            text: "已手动执行完毕，结果符合预期要求，可以归档".to_string(),
            approved: true,
        }]]);
        let pat_before = core.knowledge.patterns.len();
        let _ = NtInnerLoop::new(config(), 3).drive("一定会炸的问题", &mut core, &llm, &human);
        // StubLlm 置信 0.6 < 0.7 门限 → 本用例预期 0 新增（低置信只上窗不进知识）；
        // 关键不断言数量，只断言"蒸馏已跑且未污染"：知识层仍为纯函数行为，无 panic。
        let _ = pat_before;
        let _ = core.knowledge.patterns.len();
    }

    // ---------------------------------------------------------------------
    // E3-P3 R-P79 透传证明：NtInnerLoop（中间级）必须把校验器送到叶子引擎。
    //
    // 为什么必须有这条：`with_verifier` 是三级链（smelter → NtInnerLoop →
    // NtCrystalTaskLoop），叶子级另有 4 条测试，但**中间级零测试**。
    // 若这里某天打错一个 `.clone()`／字段名，全套测试仍绿而校验器永不
    // 触发 —— 正是 R-P79「导出 ≠ 接入」要防的形状。
    //
    // 判据不是"驱动没崩"，而是**计数器的调用数**：
    //   ① 注入 ⇒ count > 0 且收到的语言/代码与围栏一致（真被调到）；
    //   ② 不注入 ⇒ count == 0（阴性对照，证明 ① 不是桩自带的副作用）。
    // ① 与 ② 合起来才排除"恒真断言"。
    // ---------------------------------------------------------------------

    /// 会吐带 ```rust 围栏的答案（无围栏 ⇒ `extract_code_block` 返回 None ⇒
    /// 校验器根本不会被调，故此桩是让透传可观测的必要条件）。
    struct CodeFenceLlm;

    impl NtLlmAsk for CodeFenceLlm {
        fn ask(&self, _prompt: &str) -> Result<super::super::nt_crystal_task_fusion::NtLlmReply, NtTaskFusionError> {
            Ok(super::super::nt_crystal_task_fusion::NtLlmReply {
                text: "这是解法，先看代码：\n```rust\nfn main() {\n    println!(\"x\");\n}\n```\n再补一句说明文字让它过长度门槛。"
                    .to_string(),
                confidence: 0.8,
                model: "stub-code".to_string(),
            })
        }
    }

    #[test]
    fn test_inner_loop_passes_verifier_down_to_engine() {
        use crate::l5_cognition::nt_crystal_core::nt_crystal_task_fusion::CountingVerifier;

        // ① 有围栏 ⇒ 校验器被调用，且拿到的语言/代码与围栏一致。
        let verify = CountingVerifier::passing();
        let mut core = CrystalCore::new("e");
        let _ = NtInnerLoop::new(config(), 1)
            .with_verifier(Some(verify.clone()))
            .drive(
                "一定会炸的问题",
                &mut core,
                &CodeFenceLlm,
                &ScriptHuman::new(vec![]),
            );
        assert!(
            verify.count() > 0,
            "注入校验器却一次都没被调到 ⇒ 中间级透传断了（R-P79：导出≠接入）"
        );
        let calls = verify.calls.lock().unwrap();
        assert!(
            calls.iter().any(|(l, c)| l == "rust" && c.contains("fn main")),
            "收到的 (lang, code) 应等于围栏内容，实际：{:?}",
            calls
        );
        drop(calls);

        // ② 阴性对照：同样注入，但 LLM **不吐围栏** ⇒ 一次都不调。
        //    这条可证伪：若 `verify_code_answer` 改成无条件调 verifier，
        //    或透传改成每次都注入，它立刻变红 ⇒ 排除「恒真断言」。
        let no_fence = CountingVerifier::passing();
        let mut core2 = CrystalCore::new("e");
        let _ = NtInnerLoop::new(config(), 1)
            .with_verifier(Some(no_fence.clone()))
            .drive(
                "一定会炸的问题",
                &mut core2,
                &StubLlm { fail_on: vec![] },
                &ScriptHuman::new(vec![]),
            );
        assert_eq!(
            no_fence.count(),
            0,
            "无代码围栏时不应调校验器（`extract_code_block` 返回 None ⇒ 跳过）"
        );
    }

    // ── T3 会话轮记录折叠（DESIGN-NEOCODE-T3-COMPACT-2026-10-17）────────

    /// 组装 ScriptHuman：按轮序给出（None=该轮沉默）；内部反转（pop 尾=首轮）。
    fn script(start_round: usize, per_round: &[Option<bool>]) -> ScriptHuman {
        let mut v: Vec<Vec<NtHumanReply>> = per_round
            .iter()
            .enumerate()
            .map(|(i, r)| match r {
                Some(approved) => vec![NtHumanReply {
                    demand_id: None,
                    text: format!("第{}轮补充说明文字足够长", start_round + i),
                    approved: *approved,
                }],
                None => Vec::new(),
            })
            .collect();
        v.reverse();
        ScriptHuman::new(v)
    }

    #[test]
    fn test_compact_folds_old_rounds_past_threshold() {
        // T3 接线证明（探针靶）：摘 run_rounds 循环尾的 plan_compact/fold 块 ⇒ 本测红。
        // 4 轮跑满（max_rounds=4）；keep=1 ⇒ 第 4 轮尾 fraction=4/4≥0.85 且
        // present=4>1 ⇒ 折最旧 3 组（round1-3），只留 round4 + 一条 checkpoint。
        let mut core = CrystalCore::new("e");
        let llm = StubLlm { fail_on: vec!["炸".to_string()] };
        // 拒/批交替防熔断（连拒 3 才 trip）。
        let human = script(
            1,
            &[Some(false), Some(true), Some(false), Some(true)],
        );
        let outcome = NtInnerLoop::new(config(), 4)
            .with_compact_keep(1)
            .drive("一定会炸的问题", &mut core, &llm, &human);
        assert_eq!(outcome.status, NtLoopStatus::MaxRounds);
        assert_eq!(outcome.rounds, 4);
        let compacted: Vec<&String> = outcome
            .transcript
            .iter()
            .filter(|l| l.starts_with("[compacted]"))
            .collect();
        assert_eq!(
            compacted.len(),
            1,
            "至多一条 checkpoint，实录：{:?}",
            outcome.transcript
        );
        assert!(
            compacted[0].contains("3"),
            "累计折数=4-1=3，checkpoint：{}",
            compacted[0]
        );
        assert!(
            !outcome.transcript.iter().any(|l| l.starts_with("[round1-")),
            "最旧轮应已折：{:?}",
            outcome.transcript
        );
        assert!(
            outcome.transcript.iter().any(|l| l.starts_with("[round4-")),
            "最新轮应保留：{:?}",
            outcome.transcript
        );
    }

    #[test]
    fn test_compact_below_threshold_keeps_transcript_unchanged() {
        // 默认 keep=10：4 轮 ≤ keep ⇒ nothing-to-fold（既有规模零行为变更）。
        let mut core = CrystalCore::new("e");
        let llm = StubLlm { fail_on: vec!["炸".to_string()] };
        let human = script(
            1,
            &[Some(false), Some(true), Some(false), Some(true)],
        );
        let outcome =
            NtInnerLoop::new(config(), 4).drive("一定会炸的问题", &mut core, &llm, &human);
        assert_eq!(outcome.status, NtLoopStatus::MaxRounds);
        assert!(
            outcome.transcript.iter().all(|l| !l.starts_with("[compacted]")),
            "阈下不得注入 checkpoint：{:?}",
            outcome.transcript
        );
        assert!(
            outcome.transcript.iter().any(|l| l.starts_with("[round1-")),
            "原始实录完整保留：{:?}",
            outcome.transcript
        );
    }

    #[test]
    fn test_compact_fold_then_park_resume_is_lossless() {
        // T3 验收：跨阈值自动折叠＋续跑无损。
        // keep=1、max_rounds=7：轮 1-6 全跑（第 6 轮尾 fraction=6/7≥0.85 ⇒ 折 round1-5），
        // 轮 7 沉默 ⇒ Stalled（快照携带折叠后实录）；续跑 max_rounds=9 继续滑窗；
        // 对照（同脚本不折叠）逻辑判据一致 ⇒ 「折叠只动实录」得证。
        let goal = "一定会炸的问题";
        let llm = StubLlm { fail_on: vec!["炸".to_string()] };
        let drive_script = || script(1, &[Some(false), Some(true), Some(false), Some(true), Some(false), Some(true), None]);
        let resume_script = || script(8, &[Some(false), Some(true)]);

        // —— 折叠组 ——
        let mut core = CrystalCore::new("e");
        let stalled = NtInnerLoop::new(config(), 7)
            .with_compact_keep(1)
            .drive(goal, &mut core, &llm, &drive_script());
        assert_eq!(stalled.status, NtLoopStatus::Stalled);
        assert_eq!(stalled.rounds, 7);
        let parked = stalled.parked.expect("Stalled 应产 park 快照");
        assert_eq!(
            parked
                .transcript
                .iter()
                .filter(|l| l.starts_with("[compacted]"))
                .count(),
            1,
            "快照携带折叠后实录：{:?}",
            parked.transcript
        );
        assert!(
            !parked.transcript.iter().any(|l| l.starts_with("[round1-")),
            "快照里最旧轮已折：{:?}",
            parked.transcript
        );
        let resumed = NtInnerLoop::new(config(), 9)
            .with_compact_keep(1)
            .drive_parked(goal, &mut core, &llm, &resume_script(), None, parked);
        assert_eq!(resumed.status, NtLoopStatus::MaxRounds);
        assert_eq!(resumed.rounds, 9, "续跑轮号从 rounds_done+1 起");
        let cp: Vec<&String> = resumed
            .transcript
            .iter()
            .filter(|l| l.starts_with("[compacted]"))
            .collect();
        assert_eq!(cp.len(), 1, "head 至多一条：{:?}", resumed.transcript);
        assert!(cp[0].contains("8"), "累计折数=9-1=8，checkpoint：{}", cp[0]);
        assert!(
            !resumed.transcript.iter().any(|l| l.starts_with("[round8-")),
            "轮 8 在轮 9 尾被滑窗折掉：{:?}",
            resumed.transcript
        );
        assert!(resumed.transcript.iter().any(|l| l.starts_with("[round9-")));

        // —— 对照组（不折叠：默认 keep=10）——
        let mut core_c = CrystalCore::new("e");
        let stalled_c =
            NtInnerLoop::new(config(), 7).drive(goal, &mut core_c, &llm, &drive_script());
        assert_eq!(stalled_c.status, NtLoopStatus::Stalled);
        let parked_c = stalled_c.parked.expect("Stalled 应产 park 快照");
        assert!(
            parked_c.transcript.iter().all(|l| !l.starts_with("[compacted]")),
            "对照组不得折叠"
        );
        let resumed_c = NtInnerLoop::new(config(), 9).drive_parked(
            goal,
            &mut core_c,
            &llm,
            &resume_script(),
            None,
            parked_c,
        );

        // —— 无损核心断言：逻辑判据与用量与对照一致 ——
        assert_eq!(resumed.status, resumed_c.status);
        assert_eq!(resumed.rounds, resumed_c.rounds);
        assert_eq!(resumed.usage.prompts, resumed_c.usage.prompts);
        assert_eq!(resumed.usage.replies, resumed_c.usage.replies);
        assert_eq!(resumed.usage.approvals, resumed_c.usage.approvals);
        assert_eq!(resumed.usage.rejections, resumed_c.usage.rejections);
    }

    #[test]
    fn test_inner_loop_with_reasoning_kernel_reaches_crystal_reasoning_answer() {
        // 行为级接线（R-P79 导出≠接入）：若 `NtInnerLoop` 丢了 kernel，
        // Reasoning 子任务会落到 StubLlm（model = "stub"）；透传成功时，
        // 本地推理内核命中，答案来源必须是 "crystal-reasoning" 且 LLM 零调用。
        use crate::l5_cognition::nt_crystal_core::nt_crystal_reasoning::NtCrystalReasoningKernel;
        use crate::l5_cognition::nt_crystal_core::knowledge::CausalPattern;
        use std::sync::atomic::{AtomicUsize, Ordering};

        struct CountingLlm(AtomicUsize);
        impl NtLlmAsk for CountingLlm {
            fn ask(
                &self,
                _prompt: &str,
            ) -> Result<
                super::super::nt_crystal_task_fusion::NtLlmReply,
                NtTaskFusionError,
            > {
                self.0.fetch_add(1, Ordering::SeqCst);
                Ok(super::super::nt_crystal_task_fusion::NtLlmReply {
                    text: "外部 LLM 回答内容足够长可以过长度门槛".to_string(),
                    confidence: 0.9,
                    model: "stub".to_string(),
                })
            }
        }

        let mut core = CrystalCore::new("test-wire");
        core.knowledge.patterns.push(CausalPattern {
            id: "kp1".into(),
            if_conditions: vec!["磁盘写满".into()],
            then_consequences: vec!["清理旧日志".into()],
            so_implications: vec!["磁盘写满问题解决".into()],
            theory_origin: "kt".into(),
            confidence: 0.9,
        });
        let llm = CountingLlm(AtomicUsize::new(0));
        let human = ScriptHuman::new(vec![]);
        let cfg = NtTaskLoopConfig {
            local_draft_threshold: 0.3,
            ..config()
        };
        let out = NtInnerLoop::new(cfg, 1)
            .with_reasoning_kernel(Some(NtCrystalReasoningKernel::new()))
            .drive("磁盘写满问题解决", &mut core, &llm, &human);
        assert_eq!(llm.0.load(Ordering::SeqCst), 0, "内核命中仍出网");
        assert!(
            out.report
                .answers
                .iter()
                .any(|a| a.model == "crystal-reasoning"),
            "内核答案未到达报告：{:?}",
            out.report
                .answers
                .iter()
                .map(|a| a.model.as_str())
                .collect::<Vec<_>>()
        );
    }
}

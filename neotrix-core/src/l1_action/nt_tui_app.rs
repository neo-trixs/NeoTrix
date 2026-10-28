//! # nt_tui_app — v2 事件驱动会话应用
//!
//! v1（`NtTuiHuman`）是阻塞式"打印+读行"；v2 让 TUI 拥有整个会话
//! （Claude/opencode 形态）：drive 跑工作线程，UI 主循环实时渲染，
//! channel 对话 + sink 进度 + Esc 取消。
//!
//! ```text
//! main 线程（UI）                    工作线程
//!   TuiApp::run ──spawn──drive_with_sink(goal, core, ask, channel_human, sink)
//!       │  UiEvent ◀── mpsc ── sink：SubtaskStart/Chunk/Done
//!       │  Demands ◀── mpsc ── channel_human.prompt（阻塞等回复）
//!       │  replies ── mpsc ──prompt 收齐 Finish 行后一次发回
//!       ▼
//!   crossterm 事件（键/鼠标滚轮）+ 渲染（实录/工作相/选择器/帮助/状态）
//! ```
//!
//! ## v2 能力映射
//! - 工作相：spinner + 流式答案尾行 + 已用时间；Esc 置取消旗（流式 ask 即 kill，
//!   非流式跑到提供方超时为止，如实声明）。
//! - 模型选择器：F2/Alt+P/`/model`，模糊过滤，Enter 定点到池（`set_pinned`），
//!   状态栏实时显示定点。
//! - `/` 命令：help/pool/model/quit/clear（清屏显存，不碰记忆）。
//! - 编辑器：光标/多行/Ctrl+J/历史行感知（状态机在 nt_dialogue_tui）。
//! - 鼠标：滚轮滚动实录（需终端开启鼠标上报）。
//!
//! # Safety
//! - 工作线程只经 mpsc 与 UI 通信；共享可变只有 `AtomicBool` 取消旗与
//!   `Mutex` 通道端点，无 unsafe (R-P1)；生产代码无 `unwrap/expect/panic`。

use crate::l1_action::nt_dialogue_tui::{
    apply_key, demand_row_text, demand_style, toggle_vim, NtPicker, NtTuiState, TuiKeyOutcome,
};
use crate::l1_action::nt_free_pool::NtFreePoolAsk;
use crate::l1_action::nt_stdin_human::NtStdinHuman;
use crate::l1_action::nt_tui_theme as theme;
// 2026-10-09（S2 + 2026-10-09 内核/插件分离追认）：7 个走本层 facade
// （`nt_action_facade` 已转出），剩下的 `CrystalCore` / `NtInnerLoop` /
// `NtInnerLoopOutcome` / `NtTaskLoopConfig` 属**引擎簇**，仍直连 L5。
//
// 【裁决：合法例外，不迁入 facade】理由：
// · L1 拥有全部人类接口（`nt_stdin_human` / `nt_dialogue_tui` / `NtChannelHuman`
//   皆本层），而 `NtInnerLoop` 正是**人机回灌对话循环的驱动器** ——
//   由人类接口层驱动它，与 facade 的 `NtHumanChannel` 簇（L1 实现 / L5 定义）
//   同向，不是"L1 驱动认知引擎"的漫无边际，而是"人类接口层驱动对话循环"。
// · 反方案（把 `run_tui_session` 搬进 ntcode bin）要拖走整套 ratatui 应用 +
//   通道约 700 行，零行为收益 = 增重；拒绝。
// · 本例外仅覆盖对话循环 4 符号；其它引擎类型仍走 facade（`check-layer-deps`
//   棘轮数因此不再增长：本文件引用冻结于此，新增直引即违规）。
// 依据：ADR-nt-crystal-core-layer-adjudication-2026-10-09.md §5 + 本轮追认。
use crate::l1_action::nt_action_facade::{
    NtDemand, NtDemandKind, NtHumanChannel, NtHumanReply, NtLlmAsk, NtProgressSink,
    nt_approval,
};
use crate::l5_cognition::nt_crystal_core::{ // ALLOW: 裁决：nt_tui_app 是 nt_crystal_core 的 L1 消费者之一（AGENTS.md §6.2 明记「nt_crystal_core 是活路径，L1 有 6 个消费者」），CrystalCore/NtInnerLoop 在本文件被用 13 次，是真驱动关系非偶然引用。与既有先例 nt_action_facade.rs 的 ALLOW（「类型/函数直访，trait-object 不可行」）同类。真解是上收共享核心，当前 ALLOW 保留
    CrystalCore, NtInnerLoop, NtInnerLoopOutcome, NtTaskLoopConfig,
};
use crate::l1_action::nt_io::nt_io_multimodal_transform::{
    render_latex_ascii, render_latex_inline, render_mermaid_ascii,
};
use crate::l1_action::nt_openui::{parse as parse_openui, TerminalUiRenderer};
use nt_neocode_rules::nt_neocode_agent::{
    builtin_at, builtin_index, effective_steps, invocable_agent, invocable_profiles,
    parse_agent_invocation, primary_next, profile_named, AgentProfile,
};
use nt_neocode_rules::Keymap;
use nt_neocode_rules::nt_neocode_esc::DOUBLE_ESC_MS;
use nt_neocode_rules::nt_neocode_focus::FocusRing;
use nt_neocode_rules::nt_neocode_gate::preview_rewind;
use nt_neocode_rules::nt_neocode_gallery as nt_gallery;
use nt_neocode_rules::nt_neocode_launchpad::{layout_row, ParamRow, RowOut, SegOut};
use nt_neocode_rules::nt_neocode_markdown::{FenceLang, InlinePart, MdSeg, MdStream};
use nt_neocode_rules::nt_neocode_permission::{can_act, Preset, Risk};
use nt_neocode_rules::nt_neocode_replay::fold_long_line;
use nt_neocode_rules::nt_neocode_sidepanel::{
    split as sidepanel_split, SidePanelGeom, PANEL_MIN_COLS,
};
use nt_neocode_rules::nt_neocode_truncate::truncate_middle;
use nt_neocode_rules::nt_neocode_undo::UndoStack;
use std::sync::{
    atomic::{AtomicBool, AtomicU8, Ordering},
    mpsc, Arc, Mutex,
};
use std::time::{Duration, Instant};

use crossterm::{
    event::{
        self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyModifiers, MouseEvent,
        MouseEventKind,
    },
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    text::{Line, Span},
    widgets::{Block, Borders, List, ListItem, Paragraph, Wrap},
    Terminal,
};

// ============================================================================
// 通道
// ============================================================================

/// 工作线程 → UI 线程事件。
pub enum UiEvent {
    SubtaskStart { id: String, title: String },
    Chunk { id: String, delta: String },
    SubtaskDone { id: String, ok: bool },
    Demands { window: String, demands: Vec<NtDemand> },
    /// T4：人面留痕（生效门拦截等；纯文本入实录，永不触发 UI 退出）。
    Note { text: String },
    /// drive 终态（core 经工作线程 join 交还，不走事件）。
    Finished { outcome: Box<NtInnerLoopOutcome> },
}

/// 进度接收器（工作线程侧）：转交 UI + 暴露取消旗。
pub struct NtUiSink {
    tx: mpsc::Sender<UiEvent>,
    cancel: Arc<AtomicBool>,
}

impl NtUiSink {
    pub fn new(tx: mpsc::Sender<UiEvent>, cancel: Arc<AtomicBool>) -> Self {
        Self { tx, cancel }
    }
}

impl NtProgressSink for NtUiSink {
    fn on_subtask_start(&self, subtask_id: &str, title: &str) {
        let _ = self.tx.send(UiEvent::SubtaskStart {
            id: subtask_id.to_string(),
            title: title.to_string(),
        });
    }

    fn on_answer_chunk(&self, subtask_id: &str, delta: &str) {
        let _ = self.tx.send(UiEvent::Chunk {
            id: subtask_id.to_string(),
            delta: delta.to_string(),
        });
    }

    fn on_subtask_done(&self, subtask_id: &str, success: bool) {
        let _ = self.tx.send(UiEvent::SubtaskDone {
            id: subtask_id.to_string(),
            ok: success,
        });
    }

    fn cancelled(&self) -> bool {
        self.cancel.load(Ordering::SeqCst)
    }
}

// ============================================================================
// 重绘调度（熔炼 `emilk/egui` `crates/egui/src/context.rs`，Apache-2.0/MIT）
// ============================================================================
//
// 取的是设计，不是逐字代码：`ViewportRepaintInfo { outstanding, delay }` +
// `RepaintCause { file, line, reason }` + `begin_pass` 首尾语义。本实现为
// 自研 Rust（`Duration` 粒度、无 egui 依赖），只复用三条语义：
// ① ZERO 延迟请求记两遍（给迟到一帧的布局一次沉降机会）；
// ② 非 ZERO 只记一遍（tooltip 式延迟只唤醒一次）；
// ③ `begin_pass` 把本轮 causes 交给 prev 并清零，新 delay 按 outstanding 决定。
// 许可：egui 为 MIT OR Apache-2.0（`api.github.com/repos/emilk/egui` 实测
// `license.spdx_id=Apache-2.0`，README 另声明 MIT），本段为设计吸收+自研实现。

/// 一次重绘请求的成因：谁、在哪一行、为什么。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NtRepaintCause {
    /// 调用点文件。
    pub file: &'static str,
    /// 调用点行号。
    pub line: u32,
    /// 人可读原因（如 `"subtask-start"`）。
    pub reason: String,
}

impl NtRepaintCause {
    /// 捕获调用点文件+行号（无原因）。
    #[track_caller]
    pub fn new() -> Self {
        let loc = std::panic::Location::caller();
        Self {
            file: loc.file(),
            line: loc.line(),
            reason: String::new(),
        }
    }

    /// 捕获调用点文件+行号，并附人可读原因。
    #[track_caller]
    pub fn with_reason(reason: impl Into<String>) -> Self {
        let loc = std::panic::Location::caller();
        Self {
            file: loc.file(),
            line: loc.line(),
            reason: reason.into(),
        }
    }
}

impl Default for NtRepaintCause {
    fn default() -> Self {
        Self::new()
    }
}

/// 重绘调度器：合并高频唤醒，空闲时跳过绘制省 CPU。
#[derive(Debug)]
pub struct NtRepaintScheduler {
    outstanding: u8,
    delay: Duration,
    causes: Vec<NtRepaintCause>,
    prev_causes: Vec<NtRepaintCause>,
}

impl Default for NtRepaintScheduler {
    fn default() -> Self {
        Self::new()
    }
}

impl NtRepaintScheduler {
    /// 初始 `outstanding=1`：启动先跑两帧（与 egui 同），首屏不丢布局。
    pub fn new() -> Self {
        Self {
            outstanding: 1,
            delay: Duration::MAX,
            causes: Vec::new(),
            prev_causes: Vec::new(),
        }
    }

    /// 立即重绘（给沉降留一遍）。
    pub fn request_repaint(&mut self, cause: NtRepaintCause) {
        self.request_repaint_after(Duration::ZERO, cause);
    }

    /// 延迟后重绘一次（如 tooltip 悬停）。
    pub fn request_repaint_after(&mut self, delay: Duration, cause: NtRepaintCause) {
        if delay == Duration::ZERO {
            self.outstanding = 1;
        }
        self.causes.push(cause);
        if delay < self.delay {
            self.delay = delay;
        }
    }

    /// 一轮开始：本轮 causes 移交 prev 并清零，delay 按 outstanding 重算。
    pub fn begin_pass(&mut self) {
        std::mem::swap(&mut self.prev_causes, &mut self.causes);
        self.causes.clear();
        if self.outstanding == 0 {
            self.delay = Duration::MAX;
        } else {
            self.delay = Duration::ZERO;
            self.outstanding -= 1;
        }
    }

    /// 是否仍需绘制。
    pub fn has_requested_repaint(&self) -> bool {
        self.outstanding > 0 || self.delay < Duration::MAX
    }

    /// 当前待处理的 delay（调用方决定 poll 超时）。
    pub fn pending_delay(&self) -> Duration {
        self.delay
    }

    /// 取走本轮累积的成因（消费型，供诊断/日志）。
    pub fn take_causes(&mut self) -> Vec<NtRepaintCause> {
        std::mem::take(&mut self.causes)
    }

    /// 本轮成因数（不消费）。
    pub fn cause_count(&self) -> usize {
        self.causes.len()
    }

    /// 上一轮成因（`begin_pass` 交接后可读：解释“这一帧为什么画”）。
    pub fn prev_causes(&self) -> &[NtRepaintCause] {
        &self.prev_causes
    }
}

/// T4：跨线程「生效主 agent」门（DESIGN-NEOCODE-T4-AGENTS-2026-10-18 §T4-3）。
///
/// 值＝`builtin_profiles()` 表下标：UI 线程在 Tab 后幂等写（`builtin_index`），
/// 工作线程 prompt 时读（需求单准入门）。越界读 ⇒ `None` ⇒ 调用方取最严
/// （`Preset::Plan`，fail-closed）。
pub struct NtAgentGate {
    idx: AtomicU8,
    /// 权限上限（裁决 N3，2026-10-20）：子会话**只许收窄、不许提权**。
    ///
    /// `Some(parent_preset)` ⇒ 本门下画像的 preset 不得宽于它（`profile()` 只做收窄，
    /// 不会把子画像放宽）。`None`＝无上限（主会话路径，行为不变）。
    cap: Option<Preset>,
}

impl NtAgentGate {
    /// 建门（u8＝表下标；`builtin_index` 产出）。
    pub fn new(idx: u8) -> Self {
        Self {
            idx: AtomicU8::new(idx),
            cap: None,
        }
    }

    /// 建门并带**权限上限**（子会话继承父会话档位时用；见结构体注）。
    pub fn with_cap(idx: u8, cap: Preset) -> Self {
        Self {
            idx: AtomicU8::new(idx),
            cap: Some(cap),
        }
    }

    /// 写下标（UI 线程）。
    pub fn set(&self, idx: u8) {
        self.idx.store(idx, Ordering::SeqCst);
    }

    /// 读下标（工作线程）。
    pub fn get(&self) -> u8 {
        self.idx.load(Ordering::SeqCst)
    }

    /// 读生效画像；越界 ⇒ `None`（调用方 fail-closed）。
    ///
    /// 带上限时**只收窄不放宽**（`narrowed_to`）：子画像本来更宽 ⇒ 被压到上限档。
    pub fn profile(&self) -> Option<AgentProfile> {
        let mut p = builtin_at(self.get())?;
        if let Some(cap) = self.cap {
            p.preset = p.preset.narrowed_to(cap);
        }
        Some(p)
    }
}

/// 通道式人类通道：prompt 把需求单发给 UI 线程，阻塞等回复。
/// UI 消亡（对端挂）→ 返回空（Stalled 语义，不断轮）。
pub struct NtChannelHuman {
    tx: mpsc::Sender<UiEvent>,
    rx: Mutex<mpsc::Receiver<Vec<NtHumanReply>>>,
    /// T4：生效画像门（None＝未接线，零变更——legacy/测试路径原行为）。
    agent_gate: Option<Arc<NtAgentGate>>,
}

impl NtChannelHuman {
    pub fn new(
        tx: mpsc::Sender<UiEvent>,
        rx: mpsc::Receiver<Vec<NtHumanReply>>,
    ) -> Self {
        Self {
            tx,
            rx: Mutex::new(rx),
            agent_gate: None,
        }
    }

    /// T4：装生效画像门（需求单准入；构造期注入——DESIGN §T4-3）。
    pub fn with_agent_gate(mut self, gate: Arc<NtAgentGate>) -> Self {
        self.agent_gate = Some(gate);
        self
    }
}

/// T4：需求单过「生效 preset」门（纯函数，可测；DESIGN §T4-3）。
///
/// 判据：`Ask`（执行审批）∧ `!can_act(Risk::Execute, preset)` ⇒ 不进人面，
/// 直接生成驳回回复（变更全拒画像不得经人放行执行）。其余种类/画像原样可见。
/// 返回（可见需求单，自动驳回回复——`demand_id` 带 id 供 drive 归位）。
fn gate_demands(preset: Preset, demands: &[NtDemand]) -> (Vec<NtDemand>, Vec<NtHumanReply>) {
    let mut visible = Vec::new();
    let mut auto = Vec::new();
    for d in demands {
        if d.kind == NtDemandKind::Ask && !can_act(Risk::Execute, preset) {
            auto.push(NtHumanReply {
                demand_id: Some(d.id.clone()),
                text: format!(
                    "生效画像（{}）执行审批自动驳回：变更全拒画像不得放行执行（门拦截，非人决定）",
                    preset.key()
                ),
                approved: false,
            });
        } else {
            visible.push(d.clone());
        }
    }
    (visible, auto)
}

/// 需求单 → L6 审批动作映射（R1 纯映射层，可单测）。
/// 需求单是“请人看一眼”的审查项，无文件/命令语义 ⇒ 一律 `Other`，
/// 工具名带 kind 标签以便审计检索，原文进 args（审计侧脱敏由引擎负责）。
fn demand_to_action(demand: &NtDemand) -> nt_approval::ActionType {
    nt_approval::ActionType::Other {
        tool: std::format!("demand:{}", demand.kind.tag()),
        args: demand.text.clone(),
    }
}

impl NtHumanChannel for NtChannelHuman {
    fn prompt(&self, window: &str, demands: &[NtDemand]) -> Vec<NtHumanReply> {
        // T4：生效画像门（未装门＝原行为零变更；DESIGN-NEOCODE-T4-AGENTS-2026-10-18
        // §T4-3）。被拦的 Ask 单不进人面、也不进账本——账本语义＝「人审了
        // 什么」；自动驳回留痕走 Note＋drive 侧实录，不冒充人的决定。
        let mut auto: Vec<NtHumanReply> = Vec::new();
        let visible: Vec<NtDemand> = match &self.agent_gate {
            Some(g) => {
                // 越界读 fail-closed 取最严（Preset::Plan）。
                let preset = g.profile().map(|p| p.preset).unwrap_or(Preset::Plan);
                let (v, a) = gate_demands(preset, demands);
                if !a.is_empty() {
                    let _ = self.tx.send(UiEvent::Note {
                        text: format!(
                            "┊ 生效门（预设 {}）：{} 项执行审批自动驳回",
                            preset.key(),
                            a.len()
                        ),
                    });
                }
                auto = a;
                v
            }
            None => demands.to_vec(),
        };
        // 全被拦：不阻塞等人、不发空 Demands（驳回直接回给 drive，驱动其
        // 轮进）。未装门时空窗仍走原路径（零变更）。
        if !auto.is_empty() && visible.is_empty() {
            return auto;
        }
        if self
            .tx
            .send(UiEvent::Demands {
                window: window.to_string(),
                demands: visible.clone(),
            })
            .is_err()
        {
            return Vec::new();
        }
        // R1：需求单同步进 L6 审批引擎账本（经本层 facade 合法通道）。
        // 两段式加锁：提交段与决策段各持锁一次，中间阻塞等回复时不持锁。
        // UI 消亡（空回复）→ 保持 pending，不做静默决策（Stalled 语义不变）。
        let mut submitted: Vec<(String, String)> = Vec::new();
        if let Ok(mut engine) = nt_approval::global_approval().lock() {
            for d in &visible {
                let pa = engine.submit(demand_to_action(d));
                submitted.push((d.id.clone(), pa.id));
            }
            let _ = engine.persist_snapshot();
        } else {
            log::warn!("approval ledger locked-poisoned; demands not recorded");
        }
        let replies = match self.rx.lock() {
            Ok(rx) => rx.recv().unwrap_or_default(),
            Err(_) => Vec::new(),
        };
        if let Ok(mut engine) = nt_approval::global_approval().lock() {
            record_ledger_replies(&mut engine, &submitted, &replies);
            let _ = engine.persist_snapshot();
        } else {
            log::warn!("approval ledger locked-poisoned; decisions not recorded");
        }
        // 自动驳回回复排在人的回复之后（drive 侧按 demand_id 归位，序无关）。
        auto.extend(replies);
        auto
    }
}

/// 批复记账（R1 可测缝：纯引擎逻辑，不碰全局，单测传隔离引擎）。
/// 全局路径（`prompt`）与单测共用此函数——行为 single-source。
fn record_ledger_replies(
    engine: &mut nt_approval::ApprovalEngine,
    submitted: &[(String, String)],
    replies: &[NtHumanReply],
) {
    for r in replies {
        let pending_id = match &r.demand_id {
            Some(did) => submitted.iter().find(|(id, _)| id == did).map(|(_, pid)| pid),
            None => None,
        };
        if let Some(pid) = pending_id {
            let outcome = if r.approved {
                engine.approve(pid)
            } else {
                engine.deny(pid)
            };
            if let Err(e) = outcome {
                log::warn!("approval ledger decision failed: {e}");
            }
        }
    }
}

// ============================================================================
// 斜杠命令（纯函数）
// ============================================================================

/// 斜杠命令。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NtSlash {
    Help,
    Pool,
    Model,
    Quit,
    Clear,
    /// E7 旁问：只记录到显示实录，不进任何会话历史（arm 无 store 句柄，
    /// 结构上不可能污染）。模型旁路待接线。
    Btw,
    Checkpoint,
    Resume,
    /// T5 技能清单：`/skills` 列出可注入技能（`user_invocable` 面）。
    Skills,
    /// 会话用量：`/usage` 显示最近一次完成 run 的轮次/token/耗时。
    Usage,
    /// I4 图片预览：`/img <png 路径>` 开模态预览卡（Kitty 发射／文本回退）。
    Img,
    /// I6 会话图廊：`/gallery` 开卡并停在首项（←/→ 走全文提及与打开史）。
    Gallery,
    /// L9 vim 会话级开关（v1 门共用；Esc 归 NORMAL、NORMAL 下 dd/Ctrl+C 清稿）。
    Vim,
    Unknown,
}

/// 斜杠命令表（T5：手势判定与命令分发的**单一事实源**）。
///
/// `is_skill_gesture` 以「不在本表 ⇒ `/名` 即技能手势」判定，故本表与
/// [`dispatch_slash`] 的 arm **必须同步**——`test_slash_commands_table_sync`
/// 逐项锁定（漏一即红）；help 文案同步见 `test_help_covers_all_slash_variants`。
///
///  2026-10-21：表体**迁到** `nt_neocode_rules::UI_COMMANDS`（规则 crate 持有），
/// 本处只做**引用** ⇒ 与 `nt_neocode_gate` 的分类器共用同一份表 ⇒
/// 此前「TUI 一份 ＋ 规则侧测试夹具一份（且已陈旧，含 TUI 没有的 `/new` `/compact`）」
/// 的**两份表漂移**结构上消失（依赖方向：`neotrix-core` → `nt-neocode-rules`，正确）。
pub const SLASH_COMMANDS: &[&str] = nt_neocode_rules::UI_COMMANDS;

/// 纯函数：`/` 行分发（未知命令回 Unknown，App 层提示）。
pub fn dispatch_slash(line: &str) -> NtSlash {
    let t = line.trim();
    if !t.starts_with('/') {
        return NtSlash::Unknown;
    }
    match t.split_whitespace().next().unwrap_or("") {
        "/help" => NtSlash::Help,
        "/pool" => NtSlash::Pool,
        "/model" => NtSlash::Model,
        "/quit" | "/exit" => NtSlash::Quit,
        "/clear" => NtSlash::Clear,
        "/btw" => NtSlash::Btw,
        "/checkpoint" => NtSlash::Checkpoint,
        "/resume" => NtSlash::Resume,
        "/skills" => NtSlash::Skills,
        "/usage" => NtSlash::Usage,
        "/img" => NtSlash::Img,
        "/gallery" => NtSlash::Gallery,
        "/vim" => NtSlash::Vim,
        _ => NtSlash::Unknown,
    }
}

/// spinner 帧（Claude 式忙指示；纯函数可测）。
pub fn spinner_frame(elapsed_ms: u64) -> char {
    const FRAMES: [char; 8] = ['⠋', '⠙', '⠹', '⠸', '⠼', '⠴', '⠦', '⠧'];
    FRAMES[(elapsed_ms as usize / 120) % FRAMES.len()]
}

// ============================================================================
// 应用
// ============================================================================

/// 工作相视图（当前子任务流式状态）。
struct WorkingView {
    subtask_id: String,
    title: String,
    stream: String,
    started: Instant,
    done_note: Option<String>,
    /// 完成时间（用于延迟清除）。
    done_at: Option<Instant>,
}

// ============================================================================
// 计量头（ctx 条 + TPS 行，只消费既有 sink/UiEvent 数据）
// ============================================================================
//
// 数据来源声明（NTS-B10 强化，不新建渲染器）：
// · TPS：`UiEvent::Chunk` 的到达间隔 + delta 字符数 → 瞬时吞吐样本。
//   真实 sink 数据，非伪造；首块无前序时刻，只记时不采样。
// · ctx：`UiEvent::Finished` 携 `NtRunUsage` ⇒ 完成时 `set_context(tokens_in+out,
//   轮预算帽)` 点亮；未完成时 `ctx=None` 渲染留空位（dim 占位行），不编数字。
// 渲染：`nt_neocode_rules::{context_bar, tps_line}`（底层走 nt-term-viz），
// 像素仍经本文件既有 ratatui Paragraph 路径 + `nt_tui_theme`。
// 行内/窄端降级：`meter_density` 纯函数（列数→显隐）：宽全显 → 中藏火花线
// → 窄藏条（单行浓缩），行为单测钉住。

/// TPS 历史上限（火花线宽 12 的数倍，够看趋势又不囤内存）。
const TPS_HISTORY_CAP: usize = 64;

/// 列数→显隐档位（`meter_density` 产出，单测钉住边界）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MeterDensity {
    /// ≥80 列：ctx 条 + 完整 TPS 行（含火花线）。
    Full,
    /// ≥50 列：ctx 条 + TPS 数字行（藏火花线）。
    NoSpark,
    /// <50 列：单行浓缩（藏条，ctx/tps 各一词）。
    Minimal,
}

/// 列数→显隐（边界 50/80，两侧单测钉死，`>=` 改 `>` 即红）。
fn meter_density(width: u16) -> MeterDensity {
    if width >= 80 {
        MeterDensity::Full
    } else if width >= 50 {
        MeterDensity::NoSpark
    } else {
        MeterDensity::Minimal
    }
}

/// 一行计量：`live` 为 true 才是真实数据，false 为留空占位（dim 渲染）。
struct MeterLine {
    text: String,
    live: bool,
}

/// 计量头状态（UI 线程拥有，随 `on_event` 喂 chunk，不开新线程）。
#[derive(Debug, Default)]
struct NtMeterState {
    ctx: Option<(u64, u64)>,
    tps_history: Vec<f64>,
    last_chunk_at: Option<Instant>,
}

impl NtMeterState {
    fn new() -> Self {
        Self::default()
    }

    /// 点亮 ctx 条（`UiEvent::Finished` 携 `NtRunUsage` 时由 `on_event` 调用）。
    /// 行为由单测覆盖。
    pub fn set_context(&mut self, used: u64, limit: u64) {
        self.ctx = Some((used, limit));
    }

    /// 当前瞬时 TPS（最后一样本；无样本 None）。
    fn tps_current(&self) -> Option<f64> {
        self.tps_history.last().copied()
    }

    /// 消费一个 chunk 到达事件（`on_event` 唯一调用方）。
    /// 首块无前序时刻只记时不采样；零间隔不采样（防除零，不伪造 spike）。
    fn observe_chunk(&mut self, chars: usize, now: Instant) {
        if let Some(prev) = self.last_chunk_at {
            let dt = now.saturating_duration_since(prev);
            if dt > Duration::ZERO {
                let sample = chars as f64 / dt.as_secs_f64();
                if self.tps_history.len() >= TPS_HISTORY_CAP {
                    self.tps_history.remove(0);
                }
                self.tps_history.push(sample);
            }
        }
        self.last_chunk_at = Some(now);
    }

    /// 组装计量行（纯输入组装，无 ratatui 依赖，可单测）：
    /// 有数据画条/行，无数据留空位（`live=false`），永不编数字。
    fn meter_lines(&self, width: u16) -> Vec<MeterLine> {
        match meter_density(width) {
            MeterDensity::Minimal => vec![self.compact_line()],
            MeterDensity::NoSpark => vec![self.ctx_line(width), self.tps_numbers_line()],
            MeterDensity::Full => vec![self.ctx_line(width), self.tps_full_line()],
        }
    }

    /// ctx 行：条体宽 = 行宽 − 浓缩读数 − 1 空格，上限 32；
    /// 不足 8 列画条则退化为纯读数（行不爆出终端）。
    fn ctx_line(&self, width: u16) -> MeterLine {
        match self.ctx {
            Some((used, limit)) => {
                let readout = nt_neocode_rules::ContextReadout::new(used, limit).condensed();
                let bar_w = (width as usize)
                    .saturating_sub(readout.chars().count() + 1)
                    .min(32);
                if bar_w >= 8 {
                    MeterLine {
                        text: format!(
                            "{} {readout}",
                            nt_neocode_rules::context_bar(used, limit, bar_w)
                        ),
                        live: true,
                    }
                } else {
                    MeterLine {
                        text: readout,
                        live: true,
                    }
                }
            }
            None => MeterLine {
                text: "ctx (等待用量数据)".to_string(),
                live: false,
            },
        }
    }

    /// TPS 完整行（火花线宽 12；无样本留空位）。
    fn tps_full_line(&self) -> MeterLine {
        match self.tps_current() {
            Some(cur) => MeterLine {
                text: nt_neocode_rules::tps_line(cur, &self.tps_history, 12),
                live: true,
            },
            None => MeterLine {
                text: "tps (等待流式数据)".to_string(),
                live: false,
            },
        }
    }

    /// TPS 数字行（藏火花线，min/max 保留；无样本留空位）。
    fn tps_numbers_line(&self) -> MeterLine {
        match self.tps_current() {
            Some(cur) => {
                let level = nt_neocode_rules::TpsLevel::of(cur);
                let text = match nt_neocode_rules::TpsRange::of(&self.tps_history) {
                    Some(r) => format!(
                        "tps {:.1} ({}) · min {:.0} / max {:.0}",
                        cur,
                        level.label(),
                        r.min,
                        r.max
                    ),
                    None => format!("tps {:.1} ({})", cur, level.label()),
                };
                MeterLine { text, live: true }
            }
            None => MeterLine {
                text: "tps (等待流式数据)".to_string(),
                live: false,
            },
        }
    }

    /// 窄端单行浓缩（无条无火花线；无数据各项留"—"，行位保留）。
    fn compact_line(&self) -> MeterLine {
        let ctx_part = match self.ctx {
            Some((used, limit)) => {
                let ro = nt_neocode_rules::ContextReadout::new(used, limit);
                format!("ctx {}%", (ro.fraction * 100.0).round() as u64)
            }
            None => "ctx —".to_string(),
        };
        let tps_part = match self.tps_current() {
            Some(cur) => format!("tps {:.0}", cur),
            None => "tps —".to_string(),
        };
        let live = self.ctx.is_some() || self.tps_current().is_some();
        MeterLine {
            text: format!("{ctx_part} · {tps_part}"),
            live,
        }
    }
}

/// 最近一次完成 run 的用量快照（来源 `NtInnerLoopOutcome::usage`）。
///
/// 只存 `/usage` 与 ctx 计量要用的字段；该数据源没有 cost 字段 ⇒ 不显示成本
/// （不编数字；上游提供成本时再加）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct NtUsageSnapshot {
    rounds: usize,
    prompts: usize,
    tokens_in: u64,
    tokens_out: u64,
    duration_ms: u64,
}

/// `/usage` 单行（纯函数，可单测）。
fn usage_summary(usage: Option<&NtUsageSnapshot>, max_rounds: usize) -> String {
    let Some(u) = usage else {
        return "usage: no completed run yet".to_string();
    };
    let rounds = if max_rounds == 0 {
        format!("rounds={}", u.rounds)
    } else {
        format!("rounds={}/max={max_rounds}", u.rounds)
    };
    format!(
        "usage: {rounds} prompts={} tokens_in={} tokens_out={} duration_ms={}ms",
        u.prompts, u.tokens_in, u.tokens_out, u.duration_ms
    )
}

/// v2 会话应用（UI 线程拥有）。
/// T5 技能简报：TUI 只消费这份数据（不引 `skill_loader` 类型——层界）。
///
/// 由 bin 侧从 `skill_loader::menu_skills()` 转换（`scope` 走
/// `skill_loader::skill_source_label`；取不到即 `None`，不猜）。
#[derive(Debug, Clone)]
pub struct NtSkillBrief {
    pub name: String,
    pub description: String,
    pub path: std::path::PathBuf,
    /// 来源标签：`project`/`personal`/`synced`（可缺席）。
    pub scope: Option<String>,
}

/// T4：子会话任务句柄（`@` 唤起产出；DESIGN-NEOCODE-T4-AGENTS-2026-10-18 §T4-4）。
pub struct NtAgentTask {
    /// 子 agent 名。
    pub name: String,
    /// 目标原文（回显用）。
    pub goal: String,
    /// 生效步数上限（`effective_steps` 产出，回显用）。
    pub steps_cap: usize,
    /// 子会话的人应答口（活跃期间 UI 输入路由到这）。
    pub rep_tx: mpsc::Sender<Vec<NtHumanReply>>,
    /// 子会话终态（drive 完成后单发；线程亡无终态 ⇒ 通道断＝失联）。
    pub done_rx: mpsc::Receiver<NtAgentDone>,
}

/// T4：子会话终态。
#[derive(Debug, Clone)]
pub struct NtAgentDone {
    /// 子 agent 名。
    pub name: String,
    /// 终态名（`NtLoopStatus` 的 Debug 形；免引枚举保解耦）。
    pub status: String,
    /// 已用轮数。
    pub rounds: usize,
    /// `verified_reply()` 原文（未完成态＝显式未完成声明）。
    pub answer: String,
}

/// T4：子会话启动器（宿主 `run_tui_session` 构造期装配——持有 ask/config/
/// 步数上限/事件口；测试可注入假件）。
pub type NtAgentSpawner = Box<dyn Fn(&AgentProfile, &str) -> NtAgentTask>;

/// I4 预览缩放档（循环：Fit→100→200→400→800→Fit）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum NtPreviewZoom {
    /// 等比收进卡内（不上采样——小图保持原生大小）。
    Fit,
    /// 原生 cell 数的百分比。
    Pct(u16),
}

impl NtPreviewZoom {
    fn next(self) -> Self {
        match self {
            Self::Fit => Self::Pct(100),
            Self::Pct(100) => Self::Pct(200),
            Self::Pct(200) => Self::Pct(400),
            Self::Pct(400) => Self::Pct(800),
            _ => Self::Fit,
        }
    }

    fn prev(self) -> Self {
        match self {
            Self::Fit => Self::Pct(800),
            Self::Pct(800) => Self::Pct(400),
            Self::Pct(400) => Self::Pct(200),
            Self::Pct(200) => Self::Pct(100),
            _ => Self::Fit,
        }
    }

    fn pct(self) -> Option<u16> {
        match self {
            Self::Fit => None,
            Self::Pct(p) => Some(p),
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Fit => "Fit",
            Self::Pct(100) => "100%",
            Self::Pct(200) => "200%",
            Self::Pct(400) => "400%",
            Self::Pct(800) => "800%",
            Self::Pct(_) => "?%",
        }
    }
}

/// I4 预览卡状态（单图 v1；图源解码后在手——重发射要重编码）。
struct NtImagePreview {
    /// 源路径原文（底部行显示）。
    path: String,
    /// 文件名（标题显示）。
    name: String,
    /// PNG 源字节。
    png: Vec<u8>,
    /// 图像像素尺寸（IHDR）。
    dims: (u32, u32),
    /// 缩放档。
    zoom: NtPreviewZoom,
    /// kitty 图像 id（打开时取自 `preview_seq`，唯一防串图）。
    id: u32,
    /// 上次发射的 (x, y, c, r)——emit-once 键，变更（缩放/几何/移位）才重发。
    emit_key: Option<(u16, u16, u16, u16)>,
    /// I6 画廊（单图也建——计数恒在；`len() > 1` 才提示 ←/→）。
    gallery: nt_gallery::Gallery,
    /// 画廊内加载失败项下标（跳过记忆；本会话不重试）。
    gal_failed: Vec<usize>,
}

/// I6 caret-peek 浮层状态（非模态；图源解码后在手——升级/重发射要重编码）。
struct NtPeek {
    /// 源路径原文（引用原文＝可能相对路径）。
    path: String,
    /// 文件名（标题显示）。
    name: String,
    /// PNG 源字节。
    png: Vec<u8>,
    /// 图像像素尺寸（IHDR）。
    dims: (u32, u32),
    /// kitty 图像 id（唯一防串图）。
    id: u32,
    /// emit-once 键；未发射过 ⇒ None（未发射者不排队删除——stale 守卫）。
    emit_key: Option<(u16, u16, u16, u16)>,
}

pub struct NtTuiApp {
    state: NtTuiState,
    pool: Arc<NtFreePoolAsk>,
    pool_lines: Vec<String>,
    /// T5 技能清单（`/skills` 菜单与 `/名` 手势注入用；bin 侧
    /// `skill_loader::menu_skills()` 构造注入——构造期 fresh，与池模型同律；
    /// 瞬态，不进 checkpoint）。
    skills: Vec<NtSkillBrief>,
    /// 并行执行中的子任务（可能多个同时活跃）。
    active_tasks: Vec<WorkingView>,
    /// 计量头（ctx 条 + TPS 行，只消费 sink/UiEvent 数据）。
    meter: NtMeterState,
    /// 最近一次完成 run 的用量（`UiEvent::Finished` 覆盖；`/usage` 读取）。
    usage: Option<NtUsageSnapshot>,
    /// 轮预算帽（`run_tui_session` 注入；`/usage` 的 `max=` 与 ctx 计量上限）。
    max_rounds: usize,
    /// doom 检测器（W3-B3：同工具＋完全相同输入连 3 次即触发；纯观测，禁自带阻断）。
    #[allow(dead_code)]
    doom: nt_neocode_rules::DoomWatch,
    /// T2 回合镜像（瞬态；DESIGN-NEOCODE-T2-REWIND-2026-10-17 §T2-3）：已呈递
    /// 用户消息（raw `collected` 行，`ok/no` 前缀原文可无损重发）＋各回合首条
    /// 消息下标（`UiEvent::Demands` 窗＝轮边界）。回合真身仍归 drive——T3 §T3-8，
    /// 此处只镜像不篡；不进 checkpoint（恢复即重建为空）。
    messages: Vec<String>,
    turn_starts: Vec<usize>,
    /// 呈递批次栈（撤一步＝`undo()`；cap `UNDO_CAP`）。
    undo: UndoStack<Vec<String>>,
    /// 双击 Esc 时钟（monotonic ms；None＝从未按过）。
    last_esc_ms: Option<u64>,
    // 2026-10-18 回访完成（B11 DESIGN §B1 触发器命中：首个 TUI 内查询发送点已建）：
    // 证据门重组器按契约为**查询窗局部实例**（`nt_term_query::probe_term_caps`），
    // 结论落 `term_caps`/`cell_px`（arm/note_query/clear_query/feed 契约见
    // DESIGN-NEOCODE-B11-INPUT-2026-10-16.md）；窗后 tty 读权交还 crossterm。
    quit: bool,
    repaint: NtRepaintScheduler,
    /// T4：生效主 agent 门（None＝未接线；Tab 后由 `app_key` 幂等同步。
    /// 不进检查点——`state.active_agent` 才是持久真源，门是它的跨线程镜像）。
    agent_gate: Option<Arc<NtAgentGate>>,
    /// T4：子会话启动器（None＝未接线；`@` 唤起时用——DESIGN §T4-4）。
    agent_spawner: Option<NtAgentSpawner>,
    /// T4：活跃子会话语境（输入路由＋终态回灌；瞬态不进档）。
    agent_tasks: Vec<NtAgentTask>,
    /// T9：命令板模态（`Alt+L` 开；瞬态不进档——DESIGN-NEOCODE-T9-LAYOUT-2026-10-18 §T9-3）。
    launchpad: Option<NtLaunchpad>,
    /// B11 回访已兑现（2026-10-18）：缝建于 `l1_action::nt_term_query`（启动期
    /// 查询发送点＋mio 就绪门控读窗）；证据门契约见
    /// DESIGN-NEOCODE-B11-INPUT-2026-10-16.md §B1。此处只存结论（能力证据）。
    term_caps: nt_neocode_rules::nt_neocode_img_probe::TermCaps,
    /// 单 cell 物理像素（查询窗取到才 `Some`；发射缩放用，缺省 8×16 保守）。
    cell_px: Option<(u32, u32)>,
    /// I4 预览卡（模态；瞬态不进档）。
    preview: Option<NtImagePreview>,
    /// 关闭后待删的 kitty 图像 id（绘制后由发射器清理——删在画后防先删后画闪）。
    preview_delete: Option<u32>,
    /// kitty 图像 id 计数器（打开一次一取；单调唯一防串图）。
    preview_seq: u32,
    /// I6 会话图史（`/img`/升级成功打开处压入；源内序＝打开序；cap `SESSION_CAP`）。
    gallery_session: Vec<nt_gallery::GalleryItem>,
    /// 图史序号（单调；压入用）。
    gallery_ord: u32,
    /// I6 caret-peek 浮层（非模态；瞬态不进档）。
    peek: Option<NtPeek>,
    /// peek 待删 kitty id（绘制后清理；只对已发射过的 id 排队）。
    peek_delete: Option<u32>,
    /// Esc/升级关掉后对当前引用「拒按」（离开引用即清——自开自关语义）。
    peek_dismissed: Option<String>,
    /// 加载失败引用记忆（不逐键重试同一引用）。
    peek_failed_ref: Option<String>,
    /// P0-1 v2：hooks 装载（全事件 spec；发射点按事件过滤——`hook_handlers_in`；
    /// 宿主 bin `load_hooks_from_config` 构造期注入；瞬态不进档）。
    hooks: Vec<nt_neocode_rules::HookHandlerSpec>,
    /// P0-1 v2：managed-only 生效值（托管令下非托管源不跑；与 bin 门同值语义）。
    hooks_managed_only: bool,
}

/// T9：命令板（launchpad）模态状态（瞬态；DESIGN §T9-3）。
///
/// 槽位（焦点环 5 槽）：模型／effort／模式／权限／提示——上游 7 槽的两处
/// 偏离（不设「输入框」槽：模态外输入即输入；不设「quick actions」槽：`/`
/// 命令面在册，不造平行入口）。
struct NtLaunchpad {
    /// 焦点环（循环行走；`FocusRing` 保环语义）。
    ring: FocusRing,
    /// tips 手动步进基数（手动转重置计时）。
    tips_idx: usize,
    /// tips 计时基准（monotonic ms；手动转重置）。
    tips_base_ms: u64,
    /// 当前呈现的 tips 下标（tick 变更检测用）。
    tip_shown: usize,
    /// 一次性提示（激活 effort/权限时；环行走即清）。
    note: Option<String>,
}

impl NtLaunchpad {
    /// 环槽位名（顺序即行走序）。
    const SLOTS: [&'static str; 5] = ["模型", "effort", "模式", "权限", "提示"];
    /// tips 轮转间隔（吸收律「~10s」）。
    const TIP_ROTATE_MS: u64 = 10_000;

    fn new(now_ms: u64) -> Self {
        Self {
            ring: FocusRing::from_names(&Self::SLOTS),
            tips_idx: 0,
            tips_base_ms: now_ms,
            tip_shown: 0,
            note: None,
        }
    }

    /// 派生 tips 下标（~10s 自动轮转；手动转重置计时）。
    fn tip_index(&self, now_ms: u64) -> usize {
        self.tips_idx
            + ((now_ms.saturating_sub(self.tips_base_ms) / Self::TIP_ROTATE_MS) as usize)
    }

    /// 手动转（Enter on 提示槽）：显示下一条＋重置计时。
    fn rotate_manual(&mut self, now_ms: u64) {
        self.tips_idx = self.tip_index(now_ms) + 1;
        self.tips_base_ms = now_ms;
        self.tip_shown = self.tips_idx;
    }
}

/// doom 键：`id|title|kind`，冒号归一化空格（防 `a:b` 与 `a : b` 撞键）。
fn tool_key(id: &str, title: &str, kind: &str) -> String {
    format!("{}|{}|{}", id.replace(':', " "), title.replace(':', " "), kind)
}

/// 鼠标事件→scroll 偏移纯函数（T2-1/T2-2 契约）。
/// 滚轮：上滚 +3，下滚 -3 到底箍零；点按/拖拽/移动/抬起一律不动
/// （选择与点按归终端，TUI 不二次消费 —— T2-2 的代码证据）。
/// 生产循环与单测共用同一函数（传真 `MouseEvent`），改步长/改箍零/多动任一分支即红。
fn nt_apply_mouse_event(scroll: usize, ev: &MouseEvent) -> usize {
    match ev.kind {
        MouseEventKind::ScrollUp => scroll.saturating_add(3),
        MouseEventKind::ScrollDown => scroll.saturating_sub(3),
        _ => scroll,
    }
}

impl NtTuiApp {
    pub fn new(
        goal: String,
        pool: Arc<NtFreePoolAsk>,
        pool_lines: Vec<String>,
        history: Vec<String>,
    ) -> Self {
        let models = pool.model_ids().to_vec();
        let mut state = NtTuiState::new("", &[], String::new(), 1, history);
        state.goal = goal;
        state.pool_models = models;
        state = state.with_model_entries(pool.model_entries().to_vec());
        Self {
            state,
            pool,
            pool_lines,
            skills: Vec::new(),
            active_tasks: Vec::new(),
            meter: NtMeterState::new(),
            usage: None,
            max_rounds: 0,
            doom: nt_neocode_rules::DoomWatch::new(),
            messages: Vec::new(),
            turn_starts: Vec::new(),
            undo: UndoStack::default(),
            last_esc_ms: None,
            quit: false,
            repaint: NtRepaintScheduler::new(),
            agent_gate: None,
            agent_spawner: None,
            agent_tasks: Vec::new(),
            launchpad: None,
            term_caps: nt_neocode_rules::nt_neocode_img_probe::TermCaps::fallback(),
            cell_px: None,
            preview: None,
            preview_delete: None,
            preview_seq: 0,
            gallery_session: Vec::new(),
            gallery_ord: 0,
            peek: None,
            peek_delete: None,
            peek_dismissed: None,
            peek_failed_ref: None,
            hooks: Vec::new(),
            hooks_managed_only: false,
        }
    }

    /// T5：注入技能清单（`/skills` 菜单与 `/名` 手势注入用）。
    /// 与池模型注入同律：构造期 fresh 注入；不入 checkpoint（瞬态）。
    pub fn with_skills(mut self, skills: Vec<NtSkillBrief>) -> Self {
        self.skills = skills;
        self
    }

    /// 装轮预算帽（`run_tui_session` 注入；`/usage` 的 `max=` 与 ctx 计量上限）。
    pub fn with_max_rounds(mut self, max_rounds: usize) -> Self {
        self.max_rounds = max_rounds;
        self
    }

    /// T4：装生效主 agent 门（Tab 切主后工作线程可见——协同 `app_key` 幂等
    /// 同步；DESIGN-NEOCODE-T4-AGENTS-2026-10-18 §T4-2/§T4-3）。
    pub fn with_agent_gate(mut self, gate: Arc<NtAgentGate>) -> Self {
        self.agent_gate = Some(gate);
        self
    }

    /// T4：装子会话启动器（`@` 唤子用；DESIGN §T4-4）。
    pub fn with_agent_spawner(mut self, spawner: NtAgentSpawner) -> Self {
        self.agent_spawner = Some(spawner);
        self
    }

    /// B-4：装改键表（`run_tui_session` 由 bin 装载配置文件后注入；默认表即
    /// 默认行为——T5 先例：`NtTuiApp::new` 签名不动）。
    ///
    /// 派发在 `nt_dialogue_tui::apply_key_inner` vim 门后的 typed 查表；help
    /// 一览行同源派生。探针：清空本臂体 ⇒ `test_tui_app_keymap_feed_*` 红。
    pub fn with_keymap(mut self, keymap: Keymap) -> Self {
        self.state.keymap = keymap;
        self
    }

    /// P0-1 v2：装 hooks 表与托管令生效值（`run_tui_session` 由宿主 bin 装载
    /// 配置后注入；T5/T4 先例——`NtTuiApp::new` 签名不动）。瞬态不进档。
    pub fn with_hooks(
        mut self,
        hooks: Vec<nt_neocode_rules::HookHandlerSpec>,
        managed_only: bool,
    ) -> Self {
        self.hooks = hooks;
        self.hooks_managed_only = managed_only;
        self
    }

    /// P0-1 v2：TUI 事件发射核（四会话事件共用；§D8.2 矩阵/§D8.6 触发表）。
    ///
    /// 返回（实录行，deny 文案）：行＝notes＋已执行行（`row_visible` 同 lib
    /// 政策）；deny 只**回报**不在此拦——阻断语义在调用点按矩阵裁（本层不猜）。
    /// TUI 占屏 ⇒ 一律不打 stderr（bin 侧呈现在 `nt_neocode::fire_event_hooks`）。
    fn fire_tui_hooks(
        &self,
        event: nt_neocode_rules::HookEvent,
        key: &str,
        event_json: &str,
    ) -> (Vec<String>, Option<String>) {
        use crate::l1_action::nt_hook_exec::{
            default_mcp_data_dir, fire_hooks, now_unix_millis, row_line, row_visible, HookFireEnv,
        };
        let mut lines = Vec::new();
        let (specs, skipped) = nt_neocode_rules::hook_handlers_in(&self.hooks, event, key);
        if skipped > 0 {
            lines.push(format!(
                "⋯ hook：{skipped} 个正则 matcher 跳过（v1 无正则引擎）"
            ));
        }
        if specs.is_empty() {
            return (lines, None);
        }
        let dir = default_mcp_data_dir();
        let env = HookFireEnv {
            mcp_data_dir: &dir,
            now_ms: now_unix_millis(),
        };
        let out = fire_hooks(&specs, event, self.hooks_managed_only, None, event_json, &env);
        for n in &out.notes {
            lines.push(n.clone());
        }
        for row in &out.rows {
            if row_visible(row.verdict) {
                lines.push(row_line(row));
            }
        }
        let denied = out.denied.map(|d| {
            format!(
                "⛔ {} 被 hook 拒绝：{}（{}）",
                event.name(),
                d.handler_id,
                d.reason
            )
        });
        (lines, denied)
    }

    /// P0-1 v2：SessionStart 发射（`run_tui_session` 入口、worker spawn 前调用；
    /// payload `{"event","source":"startup","cwd"}`，§D8.6；deny 不阻断——note 已留痕）。
    pub fn fire_session_start(&mut self) {
        let cwd = std::env::current_dir()
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let event_json = serde_json::json!({
            "event": "SessionStart",
            "source": "startup",
            "cwd": cwd,
        })
        .to_string();
        let (lines, denied) = self.fire_tui_hooks(
            nt_neocode_rules::HookEvent::SessionStart,
            "startup",
            &event_json,
        );
        for l in lines {
            self.state.transcript.push(fold_long_line(&l));
        }
        if let Some(note) = denied {
            self.state.transcript.push(fold_long_line(&note));
        }
        self.repaint
            .request_repaint(NtRepaintCause::with_reason("hook-session-start"));
    }

    /// P0-1 v2：SessionEnd 发射（`run_tui_session` 出口，drive 返程后调用；
    /// 共享 1.5s 预算在 lib 摊余）。行**返回**给调用方——此刻 TUI 将撤屏，
    /// 落屏归调用方的 `eprintln`；deny 仅留痕（advisory）。
    pub fn fire_session_end(&mut self) -> Vec<String> {
        let (mut lines, denied) = self.fire_tui_hooks(
            nt_neocode_rules::HookEvent::SessionEnd,
            "quit",
            r#"{"event":"SessionEnd"}"#,
        );
        if let Some(note) = denied {
            lines.push(note);
        }
        lines
    }

    /// 是否仍需绘制（主循环空闲跳帧用）。
    pub fn repaint_pending(&self) -> bool {
        self.repaint.has_requested_repaint()
    }

    /// 取走本轮累积的重绘成因（诊断用）。
    pub fn take_repaint_causes(&mut self) -> Vec<NtRepaintCause> {
        self.repaint.take_causes()
    }

    /// 上一轮“为什么画”（`begin_pass` 交接后可读）。
    pub fn prev_repaint_causes(&self) -> &[NtRepaintCause] {
        self.repaint.prev_causes()
    }

    /// 当前定点模型（状态栏用；无则轮转中）。
    pub fn pinned_label(&self) -> String {
        match self.pool.pinned() {
            Some(m) => format!("定点 {m}"),
            None => "轮转中".to_string(),
        }
    }

    fn on_event(&mut self, ev: UiEvent) {
        match ev {
            UiEvent::SubtaskStart { id, title } => {
                self.repaint
                    .request_repaint(NtRepaintCause::with_reason("subtask-start"));
                self.active_tasks.push(WorkingView {
                    subtask_id: id.clone(),
                    title: title.clone(),
                    stream: String::new(),
                    started: Instant::now(),
                    done_note: None,
                    done_at: None,
                });
                // DoomWatch（探针靶：删本行即 test_app_doom_watch 红）
                let doom_trip = self.doom
                    .observe(&tool_key(&id, &title, "start"), "start");
                // 长行**入档即折**（replay::fold_long_line：>1000 字符截 1000 +
                // `… N chars folded`；全链只折这一层，渲染层不重复折防二次折叠）。
                self.state.transcript.push(fold_long_line(&format!("▶ {id} {title}")));
                // P2 doom 促触发：连击达限只提示不阻断（纯观测纪律；删分支即下测红）。
                if doom_trip {
                    self.state.transcript.push(fold_long_line(&format!(
                        "⚠ 同一调用×{}（doom）：{id} {title} 疑似重复执行，请确认是否继续",
                        self.doom.streak()
                    )));
                }
            }
            UiEvent::Chunk { id, delta } => {
                self.repaint
                    .request_repaint(NtRepaintCause::with_reason("chunk"));
                // 计量头接线：chunk 到达间隔 + 字符数 → TPS 样本（真实 sink 数据）。
                self.meter.observe_chunk(delta.chars().count(), Instant::now());
                if let Some(w) = self.active_tasks.iter_mut().find(|w| w.subtask_id == id) {
                    w.stream.push_str(&delta);
                }
            }
            UiEvent::SubtaskDone { id, ok } => {
                self.repaint
                    .request_repaint(NtRepaintCause::with_reason("subtask-done"));
                if let Some(w) = self.active_tasks.iter_mut().find(|w| w.subtask_id == id) {
                    w.done_note = Some(if ok { "✓".to_string() } else { "✗".to_string() });
                    w.done_at = Some(Instant::now());
                    let tail: String = w
                        .stream
                        .chars()
                        .rev()
                        .take(60)
                        .collect::<Vec<_>>()
                        .into_iter()
                        .rev()
                        .collect();
                    self.state.transcript.push(format!(
                        "■ {id} {} {}",
                        if ok { "完成" } else { "失败" },
                        tail.replace('\n', " ")
                    ));
                    // DoomWatch：完成态登记（同 start 键+同第二参数 ⇒ 形成 1+1；
                    // 真重复需调用方提供，本层只做"观测"）
                    let _ = self.doom.observe(
                        &tool_key(&id, tail.trim_matches(['✓', '✗']), "done"),
                        "done",
                    );                }
                // 不立即清除——保留完成态供 UI 展示，在 tick 中延迟清除
            }
            UiEvent::Demands { window, demands } => {
                self.repaint
                    .request_repaint(NtRepaintCause::with_reason("demands"));
                self.active_tasks.clear();
                // T2 回合镜像：新窗＝新轮起点（drive 每轮呈一窗；只镜像不篡，
                // DESIGN-NEOCODE-T2-REWIND-2026-10-17 §T2-3）。
                self.turn_starts.push(self.messages.len());
                // F9 并行修复（2026-10-19）：围栏体是**数据**不是散文——入档折叠会把
                // >FOLD_LIMIT 的行截断加 `… N chars folded` 标记，毁掉围栏源（模型
                // 单行长 JSON ⇒ 必解析失败只能回退原文）。围栏态用与渲染侧同源的
                // MdStream；围栏外行照旧折（replay 契约不变）。边界：跨窗未闭合围栏
                // 按窗新起态（模型整轮成对输出是常态；渲染侧全量重扫兜底）。
                // F9 并行修复（2026-10-19）：围栏体是**数据**不是散文——入档折叠会把
                // >FOLD_LIMIT 的行截断加 `… N chars folded` 标记，毁掉围栏源（模型
                // 单行长 JSON ⇒ 必解析失败只能回退原文）。围栏态用与渲染侧同源的
                // MdStream；围栏外行照旧折（replay 契约不变）。边界：跨窗未闭合围栏
                // 按窗新起态（模型整轮成对输出是常态；渲染侧全量重扫兜底）。
                let mut md = MdStream::new();
                for line in window.lines() {
                    let in_fence = md.in_fence();
                    let _ = md.feed_line(line);
                    if in_fence {
                        self.state.transcript.push(line.to_string());
                    } else {
                        self.state.transcript.push(fold_long_line(line));
                    }
                }
                self.state.demands = demands;
                self.state.scroll = 0;
                // P0-1 v2：Stop 发射（段终＝呈递等输入；advisory——deny 仅留痕，
                // §D8.2 矩阵/§D8.6 触发表）。
                let (lines, denied) = self.fire_tui_hooks(
                    nt_neocode_rules::HookEvent::Stop,
                    "",
                    r#"{"event":"Stop"}"#,
                );
                for l in lines {
                    self.state.transcript.push(fold_long_line(&l));
                }
                if let Some(note) = denied {
                    self.state.transcript.push(fold_long_line(&note));
                }
            }
            UiEvent::Note { text } => {
                // T4：人面留痕（生效门拦截等）——只入实录，永不触发退出。
                self.repaint
                    .request_repaint(NtRepaintCause::with_reason("note"));
                self.state.transcript.push(fold_long_line(&text));
            }
            UiEvent::Finished { outcome } => {
                // 用量落地（保留最近一次）：`/usage` 读取；ctx 计量同时点亮
                // （此前只在 bin 退出时打印 ⇒ TUI 内不可见）。
                let u = &outcome.usage;
                self.usage = Some(NtUsageSnapshot {
                    rounds: u.rounds,
                    prompts: u.prompts,
                    tokens_in: u.tokens_in,
                    tokens_out: u.tokens_out,
                    duration_ms: u.duration_ms,
                });
                self.meter.set_context(
                    u.tokens_in.saturating_add(u.tokens_out),
                    self.max_rounds as u64,
                );
                self.repaint
                    .request_repaint(NtRepaintCause::with_reason("usage"));
            }
        }
    }

    /// 清理已完成超过3秒的子任务（每次 tick 调用）。
    fn tick_cleanup(&mut self) {
        let _now = Instant::now();
        self.active_tasks.retain(|w| {
            w.done_at
                .map(|t| t.elapsed() < Duration::from_secs(3))
                .unwrap_or(true)
        });
    }

    /// T9：命令板 tips 轮转 tick（主环每 pass；仅下标变化才请求重绘——
    /// 空闲跳帧纪律不破，§T9-3/探针靶：摘变化检测 ⇒ 重绘测试红）。
    fn tick_launchpad(&mut self, now_ms: u64) {
        if let Some(lp) = self.launchpad.as_mut() {
            let idx = lp.tip_index(now_ms);
            if idx != lp.tip_shown {
                lp.tip_shown = idx;
                self.repaint
                    .request_repaint(NtRepaintCause::with_reason("launchpad-tips"));
            }
        }
    }

    /// 当前活跃（执行中）子任务数。
    pub fn active_count(&self) -> usize {
        self.active_tasks
            .iter()
            .filter(|w| w.done_note.is_none())
            .count()
    }

    fn clear_input(&mut self) {
        self.state.input.clear();
        self.state.cursor = 0;
        self.state.hist_idx = None;
        // T9：提交/消费路径防陈旧补全菜单（DESIGN §T9-4 缓存纪律）。
        self.state.completion = None;
    }

    /// 结束本轮输入：解析已收集行发回工作线程。
    /// T2：非空呈递同时入回合镜像（raw 行保真——`ok/no` 前缀原文可无损重发；
    /// 空回＝Stalled 语义不入镜像。DESIGN-NEOCODE-T2-REWIND-2026-10-17 §T2-3）。
    fn finish_input(&mut self, rep_tx: &mpsc::Sender<Vec<NtHumanReply>>) -> bool {
        let raw = std::mem::take(&mut self.state.collected);
        // P0-1 v2：UserPromptSubmit（send 前；§D8.6）。deny 语义＝拒发送＋输入
        // 复原（可改重提）——空提交不判（nothing to gate）。
        if !raw.iter().all(|l| l.trim().is_empty()) {
            let prompt = raw.join("\n");
            let event_json = serde_json::json!({
                "event": "UserPromptSubmit",
                "prompt": prompt,
            })
            .to_string();
            let (lines, denied) = self.fire_tui_hooks(
                nt_neocode_rules::HookEvent::UserPromptSubmit,
                "",
                &event_json,
            );
            for l in lines {
                self.state.transcript.push(fold_long_line(&l));
            }
            if let Some(note) = denied {
                self.state.transcript.push(fold_long_line(&note));
                // 输入复原：原文回填 collected（可改重提）；本次不发送。
                self.state.collected = raw;
                self.repaint
                    .request_repaint(NtRepaintCause::with_reason("hook-deny"));
                return true;
            }
        }
        let replies = NtStdinHuman::parse_lines(&raw);
        if !raw.is_empty() {
            self.messages.extend(raw.clone());
            self.undo.push(raw);
        }
        self.state.cursor = 0;
        self.state.hist_idx = None;
        // T4：子会话活跃 ⇒ 人应答优先走子会话口（焦点＝子会话；§T4-4 路由）。
        let _ = self.reply_target(rep_tx).send(replies);
        false
    }

    /// T4：人应答路由口——活跃子会话优先，否则父（DESIGN §T4-4「路由」）。
    fn reply_target<'a>(
        &'a self,
        parent: &'a mpsc::Sender<Vec<NtHumanReply>>,
    ) -> &'a mpsc::Sender<Vec<NtHumanReply>> {
        match self.agent_tasks.first() {
            Some(t) => &t.rep_tx,
            None => parent,
        }
    }

    /// T4：唤起子会话（DESIGN §T4-4）。spawner 未接线 ⇒ 如实提示，不静默。
    fn spawn_agent_session(&mut self, profile: &AgentProfile, goal: &str) {
        let Some(spawner) = &self.agent_spawner else {
            self.state
                .transcript
                .push("…@子会话未接线（本会话未装配 spawner）…".to_string());
            return;
        };
        let task = spawner(profile, goal);
        self.repaint
            .request_repaint(NtRepaintCause::with_reason("agent-spawn"));
        self.state.transcript.push(fold_long_line(&format!(
            "…@{} 子会话启动（预设 {}·步骤上限 {}）：{}",
            task.name,
            profile.preset.key(),
            task.steps_cap,
            task.goal
        )));
        self.agent_tasks.push(task);
    }

    /// T4：轮询子会话终态（主环每拍调用；DESIGN §T4-4「结果回灌」）：
    /// 终态经父 `rep_tx` 回灌为「总体意见」形态回复（`demand_id:None`＋
    /// `approved:true`——纯文字语义：0.95 权重参与重熔，零新造通道）；
    /// 线程亡无终态（通道断）⇒ 如实回灌「失联，勿当完成」。结果**不进** T2
    /// 镜像（`messages` 只镜像人手呈递——撤一步不许撤子会话）。
    fn poll_agent_tasks(&mut self, parent_rep_tx: &mpsc::Sender<Vec<NtHumanReply>>) {
        let mut done: Vec<(usize, NtAgentDone)> = Vec::new();
        for (i, t) in self.agent_tasks.iter().enumerate() {
            match t.done_rx.try_recv() {
                Ok(d) => done.push((i, d)),
                Err(mpsc::TryRecvError::Disconnected) => done.push((
                    i,
                    NtAgentDone {
                        name: t.name.clone(),
                        status: "ChannelLost".to_string(),
                        rounds: 0,
                        answer: "子会话失联（线程亡未留终态，勿当完成答复使用）".to_string(),
                    },
                )),
                Err(mpsc::TryRecvError::Empty) => {}
            }
        }
        for (i, d) in done.into_iter().rev() {
            // 任务移除＝路由回父（rep_tx 随句柄析构）。
            self.agent_tasks.remove(i);
            self.state.transcript.push(fold_long_line(&format!(
                "…@{} 子会话 {}（{} 轮）：{}",
                d.name, d.status, d.rounds, d.answer
            )));
            let text = format!(
                "[@{} 子会话 {}｜{} 轮] {}",
                d.name, d.status, d.rounds, d.answer
            );
            let _ = parent_rep_tx.send(vec![NtHumanReply {
                demand_id: None,
                text,
                approved: true,
            }]);
        }
    }

    /// T2 双击回退：撤销最近一次呈递（批次回填输入区）。
    /// true＝已消费（含提示行）；false＝无声落回原臂（未呈递过）。
    /// 探针靶：摘 `app_key` 内本函数调用块 ⇒ `test_double_esc_rewinds_last_send` 红。
    fn try_rewind(&mut self) -> bool {
        if self.messages.is_empty() {
            return false;
        }
        let idx = self.messages.len() - 1;
        let Some(p) = preview_rewind(idx, &self.turn_starts) else {
            // CC 同款硬限制：不能回退到首条消息之前（首轮不可撤）。
            self.state
                .transcript
                .push("⋯ 已到最早一轮，不能继续回退（不能回退到首条消息之前）".to_string());
            return true;
        };
        let Some(batch) = self.undo.undo() else {
            // 镜像超上限（UNDO_CAP）后仍推进边界，但文本不可回填——如实报。
            self.state
                .transcript
                .push("⋯ 回退记录超上限，消息文本未回填".to_string());
            return true;
        };
        let keep = self.messages.len().saturating_sub(batch.len());
        self.messages.truncate(keep);
        self.turn_starts.retain(|&s| s < self.messages.len());
        self.state.input = batch.join("\n");
        self.state.cursor = self.state.input.chars().count();
        self.state.hist_idx = None;
        self.state.transcript.push(format!(
            "⋯ 已回退：重放 {} 条历史、丢弃 {} 回合（{} 条消息已回填输入区）",
            p.replayed,
            p.dropped_turns,
            batch.len()
        ));
        true
    }

    fn apply_pick(&mut self, model: String) {
        self.pool.set_pinned(Some(model.clone()));
        self.state
            .transcript
            .push(format!("已定点模型：{model}"));
    }
}

/// v2 入口：UI 线程跑应用，工作线程跑 drive；返回（终态，晶体）。
/// 终端建失败返回 Err（含原样晶体），调用方回退行式（NtTuiHuman）。
/// 退出语义：终态到达或 `/quit` 后 join 工作线程（Esc 取消保证流式问答快速
/// kill；非流式实现至多阻塞到提供方超时，如实声明）。
pub fn run_tui_session(
    goal: String,
    core: CrystalCore,
    ask: Arc<dyn NtLlmAsk>,
    pool: Arc<NtFreePoolAsk>,
    pool_lines: Vec<String>,
    history: Vec<String>,
    config: NtTaskLoopConfig,
    max_rounds: usize,
    skills: Vec<NtSkillBrief>,
    keymap: Keymap,
    hooks: Vec<nt_neocode_rules::HookHandlerSpec>,
    hooks_managed_only: bool,
) -> Result<(NtInnerLoopOutcome, CrystalCore), Box<(String, CrystalCore)>> {
    let (ev_tx, ev_rx) = mpsc::channel::<UiEvent>();
    let (rep_tx, rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
    let cancel = Arc::new(AtomicBool::new(false));

    // T4：生效门（UI 写 / 工作线程读——DESIGN-NEOCODE-T4-AGENTS-2026-10-18
    // §T4-2/§T4-3；0＝表首 build，与 `active_agent` 空串缺省一致）。
    let agent_gate = Arc::new(NtAgentGate::new(0));
    // T4：子会话启动器（持有 ask/config/轮上限/事件口；子会话独立
    // `NtInnerLoop`＋自己的通道与画像门；无 sink＝流式不并网，见 §T4-7-1）。
    let spawner_ask = ask.clone();
    let spawner_ev = ev_tx.clone();
    // N3（2026-10-20）：子会话**只许收窄、不许提权** —— 此前子门直接用**子画像自己的
    // 下标**（`builtin_index(profile.name)`）⇒ 父=plan ＋ 子=general(FullAccess) 时
    // **子比父宽**（真实提权路径）。现把**父会话当前生效档位**作为子门的上限。
    let spawner_parent_gate = agent_gate.clone();
    let agent_spawner: NtAgentSpawner =
        Box::new(move |profile: &AgentProfile, goal_text: &str| {
            let (child_rep_tx, child_rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
            let (done_tx, done_rx) = mpsc::channel::<NtAgentDone>();
            let name = profile.name.to_string();
            let goal_owned = goal_text.to_string();
            let steps_cap = effective_steps(profile, max_rounds);
            let child_idx = builtin_index(profile.name).unwrap_or(0);
            // 父门读不到画像（越界/未接线）⇒ **不设上限**（保持旧行为，不引入新阻塞）。
            let child_gate = Arc::new(match spawner_parent_gate.profile() {
                Some(parent) => NtAgentGate::with_cap(child_idx, parent.preset),
                None => NtAgentGate::new(child_idx),
            });
            let child_ask = spawner_ask.clone();
            let child_ev = spawner_ev.clone();
            let child_name = name.clone();
            let child_goal = goal_owned.clone();
            std::thread::spawn(move || {
                let mut core = CrystalCore::new(format!("nt-agent-{child_name}"));
                let human =
                    NtChannelHuman::new(child_ev, child_rep_rx).with_agent_gate(child_gate);
                let engine = NtInnerLoop::new(config, steps_cap);
                let outcome = engine.drive(&child_goal, &mut core, &*child_ask, &human);
                let _ = done_tx.send(NtAgentDone {
                    name: child_name.clone(),
                    status: format!("{:?}", outcome.status),
                    rounds: outcome.rounds,
                    answer: outcome.verified_reply(),
                });
            });
            NtAgentTask {
                name,
                goal: goal_owned,
                steps_cap,
                rep_tx: child_rep_tx,
                done_rx,
            }
        });

    // 先建终端：失败则晶体原样奉还，调用方回退行式（工作线程尚未启动）。
    // T5：技能清单构造期注入（`/skills` 菜单与 `/名` 手势注入用）。
    // T4：门与启动器同批注入（`NtTuiApp::new` 签名不动——T5 先例）。
    let mut app = NtTuiApp::new(goal.clone(), pool, pool_lines, history)
        .with_skills(skills)
        .with_max_rounds(max_rounds)
        .with_agent_gate(agent_gate.clone())
        .with_agent_spawner(agent_spawner)
        .with_keymap(keymap)
        .with_hooks(hooks, hooks_managed_only);
    let term = build_terminal();
    let mut terminal = match term {
        Ok(t) => t,
        Err(e) => return Err(Box::new((e, core))),
    };
    let _guard = TuiTerminalGuard::new();
    // P0-1 v2：SessionStart 发射（入口、worker spawn 前；§D8.6）。行入实录
    // （此刻已在 alt-screen——呈现只走实录，勿打 stderr）。
    app.fire_session_start();

    // B11：首个 TUI 内查询发送点（发查询 ⇒ 开证据门 ⇒ 收证据 ⇒ 剩余字节
    // 交付；窗后 tty 读权交还 crossterm——纪律见 nt_term_query 模块头）。
    wire_startup_term_query(&mut app, &rep_tx, &cancel);

    // 工作线程：drive 全程（含 prompt 阻塞等 UI 回复）。
    let worker_ev = ev_tx.clone();
    let worker_cancel = cancel.clone();
    let worker_gate = agent_gate.clone(); // T4：工作线程读同一生效门。
    let goal_worker = goal.clone();
    let worker = std::thread::spawn(move || {
        let mut core = core;
        let human = NtChannelHuman::new(worker_ev.clone(), rep_rx).with_agent_gate(worker_gate);
        let sink = NtUiSink::new(worker_ev.clone(), worker_cancel);
        let engine = NtInnerLoop::new(config, max_rounds);
        let outcome =
            engine.drive_with_sink(&goal_worker, &mut core, &*ask, &human, Some(&sink));
        let _ = worker_ev.send(UiEvent::Finished { outcome: Box::new(outcome.clone()) });
        (outcome, core)
    });

    app_main_loop(&mut app, &mut terminal, ev_rx, rep_tx, &cancel);
    // 工作线程收尾（join 有界，见上）。
    let joined = worker.join().map_err(|_| {
        Box::new((
            "worker 线程崩溃".to_string(),
            CrystalCore::new("ntcode-recovered"),
        ))
    });
    // P0-1 v2：SessionEnd 发射（出口，drive 返程后；共享 1.5s 预算，lib 摊余）。
    // 先撤 alt-screen 再落屏——占屏期打 stderr 会毁画面（行只在此处落屏）。
    let end_lines = app.fire_session_end();
    drop(_guard);
    for l in &end_lines {
        eprintln!("hook: {l}");
    }
    joined
}

struct TuiTerminalGuard;

impl TuiTerminalGuard {
    fn new() -> Self {
        Self
    }
}

impl Drop for TuiTerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(std::io::stdout(), LeaveAlternateScreen, DisableMouseCapture);
    }
}

fn build_terminal(
) -> Result<Terminal<CrosstermBackend<std::io::Stdout>>, String> {
    enable_raw_mode().map_err(|e| format!("raw mode failed: {e}"))?;
    let mut stdout = std::io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)
        .map_err(|e| format!("alt screen failed: {e}"))?;
    Terminal::new(CrosstermBackend::new(stdout))
        .map_err(|e| format!("terminal build failed: {e}"))
}

#[allow(clippy::too_many_lines)]
fn app_main_loop(
    app: &mut NtTuiApp,
    terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
    ev_rx: mpsc::Receiver<UiEvent>,
    rep_tx: mpsc::Sender<Vec<NtHumanReply>>,
    cancel: &Arc<AtomicBool>,
) {
    // T2：双击时钟基准（monotonic，跨 loop 单调）。
    let t0 = Instant::now();
    loop {
        // 0. 重绘轮转：上一轮 causes → prev，本轮按 outstanding 重算 delay。
        app.repaint.begin_pass();
        // 1. 收工作线程事件（非阻塞 draining）
        while let Ok(ev) = ev_rx.try_recv() {
            match ev {
                UiEvent::Finished { outcome } => {
                    // 终态到达：先落用量快照（`/usage` 与 ctx 计量可见），再收尾退出。
                    app.on_event(UiEvent::Finished { outcome });
                    draw_app(terminal, app);
                    return;
                }
                _ => app.on_event(ev),
            }
        }
        // 1b. 清理超时完成态
        app.tick_cleanup();
        // 1c. T4：子会话终态轮询（回灌父应答口＋实录；DESIGN §T4-4）。
        app.poll_agent_tasks(&rep_tx);
        // 1d. T9：命令板 tips 轮转（下标变才请求重绘——空闲跳帧不破，§T9-3）。
        app.tick_launchpad(t0.elapsed().as_millis() as u64);
        if app.quit {
            cancel.store(true, Ordering::SeqCst);
            return;
        }
        // 2. 读键/鼠标（100ms 节拍，spinner 动画需要重绘）
        let mut input_event = false;
        if event::poll(Duration::from_millis(100)).unwrap_or(false) {
            input_event = true;
            match event::read() {
                Ok(Event::Key(k)) => {
                    let now_ms = t0.elapsed().as_millis() as u64;
                    if app_key(app, &rep_tx, cancel, k.code, k.modifiers, now_ms) {
                        cancel.store(true, Ordering::SeqCst);
                        return;
                    }
                }
                Ok(Event::Mouse(m)) => {
                    app.state.scroll = nt_apply_mouse_event(app.state.scroll, &m);
                }
                Ok(_) => {}
                Err(_) => return,
            }
        }
        // 3. 合并绘制：有重绘请求 / 有输入 / 有活跃流式任务才画，空闲跳帧省 CPU。
        if app.repaint_pending() || input_event || app.active_count() > 0 {
            draw_app(terminal, app);
        }
    }
}

/// 单按键分发（返回 true = 要求退出进程循环）。
/// 顺序：双击回退（仅双击消费）> 工作相中断 > 选择器/斜杠 > 通用状态机。
fn app_key(
    app: &mut NtTuiApp,
    rep_tx: &mpsc::Sender<Vec<NtHumanReply>>,
    cancel: &Arc<AtomicBool>,
    code: KeyCode,
    mods: KeyModifiers,
    now_ms: u64,
) -> bool {
    // Ctrl+Q 退出（Claude 无此键，取 tmux/通用习惯；文档声明）
    if code == KeyCode::Char('q') && mods.contains(KeyModifiers::CONTROL) {
        app.quit = true;
        return true;
    }
    // I4 预览卡（模态，最上层接管）：Esc/Ctrl+C/Enter 关；+/- 缩放；其余键吞
    // （不透传——预览开着时的键入不进提示行，防误触）。本臂在命令板之前
    // （单模态律：预览开着时命令板不可达）。探针靶：缩放的 next/prev 换向
    // ⇒ test_preview_zoom_cycles 红。
    if app.preview.is_some() {
        match (code, mods) {
            (KeyCode::Esc, _) | (KeyCode::Enter, _) => close_image_preview(app),
            (KeyCode::Char('c'), m) if m.contains(KeyModifiers::CONTROL) => {
                close_image_preview(app);
            }
            (KeyCode::Char('+') | KeyCode::Char('='), _) => {
                if let Some(p) = app.preview.as_mut() {
                    p.zoom = p.zoom.next();
                }
            }
            (KeyCode::Char('-'), _) => {
                if let Some(p) = app.preview.as_mut() {
                    p.zoom = p.zoom.prev();
                }
            }
            // I6 画廊：←/→ 切图（不回绕；跳过坏项）。探针靶：回绕 ⇒
            // test_gallery_nav_no_wrap_loads_target 红。
            (KeyCode::Left, _) => nav_gallery(app, -1),
            (KeyCode::Right, _) => nav_gallery(app, 1),
            _ => {}
        }
        app.repaint
            .request_repaint(NtRepaintCause::with_reason("preview-key"));
        return false;
    }
    // I6 caret-peek（非模态浮层；在模态臂之后、命令板之前）：Enter 升级为
    // 模态卡（不改稿——零 input/cursor 写入）；Esc 拒按关闭；其余键落回编辑
    // （←/→ 光标导航照走 ⇒ 移到别处引用自然换 peek）。拒按不喂双击回退钟。
    if app.peek.is_some() {
        match code {
            KeyCode::Enter if !mods.contains(KeyModifiers::CONTROL) => {
                upgrade_peek(app);
                app.repaint
                    .request_repaint(NtRepaintCause::with_reason("peek-upgrade"));
                return false;
            }
            KeyCode::Esc => {
                dismiss_peek(app);
                app.repaint
                    .request_repaint(NtRepaintCause::with_reason("peek-dismiss"));
                return false;
            }
            _ => {}
        }
    }
    // T9：命令板模态（Alt+L）——开时全权接管键（对齐选择器先例）；Esc 关
    // （不喂双击回退钟——本臂在钟之前；DESIGN-NEOCODE-T9-LAYOUT-2026-10-18 §T9-3）。
    // 探针靶：摘环行走的 `ring.next/prev`（改不动）⇒ test_launchpad_key_ring_walk 红。
    if app.launchpad.is_some() {
        match code {
            KeyCode::Esc => {
                app.launchpad = None;
            }
            KeyCode::Up | KeyCode::BackTab => {
                if let Some(lp) = app.launchpad.as_mut() {
                    lp.ring.prev();
                    lp.note = None;
                }
            }
            KeyCode::Down | KeyCode::Tab => {
                if let Some(lp) = app.launchpad.as_mut() {
                    lp.ring.next();
                    lp.note = None;
                }
            }
            KeyCode::Enter if !mods.contains(KeyModifiers::CONTROL) => {
                launchpad_activate(app, now_ms);
            }
            _ => {}
        }
        app.repaint
            .request_repaint(NtRepaintCause::with_reason("launchpad-key"));
        return false;
    }
    // L9-A：vim 门前置——vim 开着时可翻译键直达状态机（对齐 v1
    // `apply_key_inner`：vim 门在 Esc 阶梯之前）。无此门即结构性断层：
    // Esc 被双击回退钟/工作相中断臂抢先（新 app `working_phase`＝true），
    // Enter 被斜杠截获抢先。前置门与正常键流共用尾逻辑（`app_key_tail`）；
    // 不可翻译键（Ctrl+O、Alt+P、方向键等）回落下方各臂。
    // 探针靶：`vim_key_reachable` 恒 false ⇒
    // test_slash_vim_keys_reach_machine_and_close_writes_back 红。
    if app.state.vim.is_some() && vim_key_reachable(code, mods) {
        return app_key_tail(app, rep_tx, code, mods);
    }
    // T2 双击 Esc＝回退（DESIGN-NEOCODE-T2-REWIND-2026-10-17 §T2-2）：
    // 仅「双击 ∧ 输入为空 ∧ 可回退」时消费；否则逐字节落回原臂（单击零变更＝
    // 不互吞）。第一击须为非终态臂（清稿/关选择器/取消）才可达；空输入直接
    // 双击结构性不可达（首击＝既有 Finish 终态）——矩阵与改判条件见设计。
    // 探针靶：摘本块 ⇒ test_double_esc_rewinds_last_send 红。
    if code == KeyCode::Esc {
        let dbl = app
            .last_esc_ms
            .is_some_and(|prev| now_ms.saturating_sub(prev) < DOUBLE_ESC_MS);
        app.last_esc_ms = Some(now_ms);
        if dbl && app.state.input.trim().is_empty() && app.try_rewind() {
            return false;
        }
    }
    // 工作相中断：无内需（等 drive 回包）时的 Esc/空回 = 取消当前问答，
    // 不是结束整轮（结束整轮走 Stalled 语义，留给 Input 相）。
    let working_phase =
        app.state.demands.is_empty() && app.state.picker.is_none();
    if working_phase {
        match code {
            KeyCode::Esc => {
                cancel.store(true, Ordering::SeqCst);
                app.state.transcript.push("…已请求中断当前问答…".to_string());
                return false;
            }
            KeyCode::Enter if app.state.input.trim().is_empty() => {
                cancel.store(true, Ordering::SeqCst);
                app.state.transcript.push("…已请求中断当前问答…".to_string());
                return false;
            }
            _ => {}
        }
    }
    // 选择器开时：全权交状态机（Pick 回模型名）
    if app.state.picker.is_some() {
        if let TuiKeyOutcome::Pick(m) = apply_key(&mut app.state, code, mods) { app.apply_pick(m) }
        return false;
    }
    // T9：Alt+L 开命令板（picker 臂在更前——picker 开时不抢键；§T9-3）。
    if code == KeyCode::Char('l') && mods.contains(KeyModifiers::ALT) {
        app.launchpad = Some(NtLaunchpad::new(now_ms));
        return false;
    }
    // T4：`@` 唤子会话（DESIGN-NEOCODE-T4-AGENTS-2026-10-18 §T4-4）——
    // `@@` 转义臂（`//` 同律：字面 @ 去一穿透，不吞文本）；`@…` 尝唤起，
    // 未消费（未知名/空名）逐字节落回通用收集，行为零变更。
    if code == KeyCode::Enter && app.state.input.trim_start().starts_with("@@") {
        if let Some(byte_pos) = app.state.input.find("@@") {
            let char_pos = app.state.input[..byte_pos].chars().count();
            app.state.input.remove(byte_pos);
            if app.state.cursor > char_pos {
                app.state.cursor = app.state.cursor.saturating_sub(1);
            }
            app.state.hist_idx = None;
        }
    } else if code == KeyCode::Enter && app.state.input.trim_start().starts_with('@') {
        if app_agent_invoke(app) {
            return false;
        }
    } else if code == KeyCode::Enter && app.state.input.trim_start().starts_with("//") {
        // 双斜杠转义（claude-code#101927 类问题：以 `/命令名` 开头的提示词
        // 即使关闭斜杠命令也会被吞）。行首 `//` 表示字面文本：去掉一个 `/`
        // 后穿透走正常提交流程，原文可达模型。单斜杠行为不变。
        // （T4 的 `@@` 转义臂与本臂同律；上方序：`@@` > `@` > `//` > `/`。）
        if let Some(byte_pos) = app.state.input.find("//") {
            let char_pos = app.state.input[..byte_pos].chars().count();
            app.state.input.remove(byte_pos);
            if app.state.cursor > char_pos {
                app.state.cursor = app.state.cursor.saturating_sub(1);
            }
            app.state.hist_idx = None;
        }
    } else if code == KeyCode::Enter && app.state.input.trim_start().starts_with('/') {
        // 斜杠命令（Enter 且行首 `/`）：App 层截获，不进通用收集。
        // T5：先过技能手势（非命令表的 `/名`）——注入或未命中提示；
        // 命令表成员/非法形逐字节落回 app_slash（既有臂零变更）。
        if app_slash_skill(app, rep_tx) {
            return false;
        }
        return app_slash(app);
    }
    app_key_tail(app, rep_tx, code, mods)
}

/// L9-A：v2 键尾——`apply_key` 委派＋生效门同步（正常键流与 vim 前置门
/// 共用同一实现，防两处尾逻辑漂移）。返回恒 false（v2 键处理不回传退出）。
fn app_key_tail(
    app: &mut NtTuiApp,
    rep_tx: &mpsc::Sender<Vec<NtHumanReply>>,
    code: KeyCode,
    mods: KeyModifiers,
) -> bool {
    match apply_key(&mut app.state, code, mods) {
        TuiKeyOutcome::Pick(m) => app.apply_pick(m),
        TuiKeyOutcome::Finish => {
            app.finish_input(rep_tx);
        }
        TuiKeyOutcome::Continue => {}
    }
    // T4：Tab 循环后幂等同步生效门（每键一次，值变才写；空名不写——缺省
    // build 由门初值承担；DESIGN §T4-2/§T4-3）。探针靶：摘本块 ⇒ 门测试
    // 仍绿（门由显式 set 测），本块由「Tab→门」端到端测试锁定。
    // T9：提为 `sync_agent_gate`——命令板「模式」激活共用（§T9-3）。
    sync_agent_gate(app);
    false
}

/// L9-A：v1 vim 门（`nt_dialogue_tui::apply_key_vim`）键位映射的镜像——
/// vim 开着时哪些键交给状态机。两处映射须同步（改一处的 match 臂必须
/// 同时改另一处；漂移会让 v2 侧键被上方模态臂抢先吞掉）。
fn vim_key_reachable(code: KeyCode, mods: KeyModifiers) -> bool {
    let ctrl = mods.contains(KeyModifiers::CONTROL);
    let alt = mods.contains(KeyModifiers::ALT);
    matches!(
        (code, ctrl, alt),
        (KeyCode::Esc, _, _)
            | (KeyCode::Enter, _, _)
            | (KeyCode::Backspace, _, _)
            | (KeyCode::Char('c'), true, _)
            | (KeyCode::Char(_), false, false)
    )
}

/// T4/T9：主 agent 生效门幂等同步（值变才写；空名不写——缺省 build 由门
/// 初值承担）。Tab 循环（`app_key` 尾）与命令板「模式」激活共用。
fn sync_agent_gate(app: &mut NtTuiApp) {
    if let Some(gate) = &app.agent_gate {
        if let Some(idx) = builtin_index(&app.state.active_agent) {
            if gate.get() != idx {
                gate.set(idx);
            }
        }
    }
}

/// T9：主 agent 有效名（空串 ⇒ 表首 `build`——fail-closed 同律；§T9-3 值源）。
fn effective_agent_name(state: &NtTuiState) -> String {
    if state.active_agent.trim().is_empty() {
        primary_next("")
            .map(|p| p.name.to_string())
            .unwrap_or_default()
    } else {
        state.active_agent.clone()
    }
}

/// T9：命令板激活（Enter on 焦点槽；DESIGN-NEOCODE-T9-LAYOUT-2026-10-18 §T9-3 激活表）。
///
/// - 模型 ⇒ 关模态＋开选择器（复用 Alt+P 路径；池空 ⇒ note 不静默）；
/// - 模式 ⇒ 留模态＋`primary_next` 循环＋实录留痕＋生效门幂等同步；
/// - effort ⇒ note（E10 在册：无执行面——不假承诺）；
/// - 权限 ⇒ note（随主 agent 派生；不设第二真源）；
/// - 提示 ⇒ 手动转＋计时重置（吸收律）。
fn launchpad_activate(app: &mut NtTuiApp, now_ms: u64) {
    let slot = app
        .launchpad
        .as_ref()
        .and_then(|lp| lp.ring.current_name())
        .map(str::to_string)
        .unwrap_or_default();
    match slot.as_str() {
        "模型" => {
            if app.state.pool_models.is_empty() {
                if let Some(lp) = app.launchpad.as_mut() {
                    lp.note = Some("模型池为空（无候选；等待池装配）".to_string());
                }
                return;
            }
            let entries = app.state.model_entries.clone();
            app.state.picker = Some(NtPicker::new().with_entries(&entries));
            app.launchpad = None;
        }
        "effort" => {
            if let Some(lp) = app.launchpad.as_mut() {
                lp.note =
                    Some("effort 档为模型元数据；无选择位（E10 在册：待存档槽位）".to_string());
            }
        }
        "模式" => {
            if let Some(next) = primary_next(&app.state.active_agent) {
                if next.name != app.state.active_agent {
                    app.state.active_agent = next.name.to_string();
                    app.state.transcript.push(format!(
                        "…主 agent → {}（预设 {}）…",
                        next.name,
                        next.preset.key()
                    ));
                    if let Some(lp) = app.launchpad.as_mut() {
                        lp.note =
                            Some(format!("主 agent → {}（预设 {}）", next.name, next.preset.key()));
                    }
                }
            }
            sync_agent_gate(app);
        }
        "权限" => {
            let agent = effective_agent_name(&app.state);
            let preset = profile_named(&agent)
                .map(|p| p.preset.key().to_string())
                .unwrap_or_else(|| "?".to_string());
            if let Some(lp) = app.launchpad.as_mut() {
                lp.note = Some(format!("权限随主 agent：{agent} → {preset}（Tab 切主）"));
            }
        }
        "提示" => {
            if let Some(lp) = app.launchpad.as_mut() {
                lp.rotate_manual(now_ms);
            }
        }
        _ => {}
    }
}

/// T4 `@` 唤起子会话（App 层 Enter 截获；DESIGN-NEOCODE-T4-AGENTS-2026-10-18 §T4-4）。
///
/// 消费纪律（消费 ≠ 吞文本）：
/// - `@<可唤起名> <目标>`（非空）⇒ 消费：起子会话；
/// - `@<可唤起名>`（空目标）/`@<已知名·不可唤起>` ⇒ 消费＋用法提示（意图已明）；
/// - `@<未知名>`/空名 ⇒ **false 逐字节落回**（不吞用户文本——`//` 纪律同律）。
///
/// 探针靶：摘 `invocable_agent` 校验（改恒消费）⇒ 未知名穿透测试红。
fn app_agent_invoke(app: &mut NtTuiApp) -> bool {
    let line = app.state.input.clone();
    let Some((name, goal)) = parse_agent_invocation(&line) else {
        return false; // 空名（`@` / `@ x`）：不是唤起形。
    };
    let Some(profile) = invocable_agent(name) else {
        if profile_named(name).is_some() {
            // 已知但不可唤起（主画像/隐藏系）：意图明确 ⇒ 消费＋提示防误发。
            app.state.transcript.push(format!(
                "@{name} 不是可唤起的子 agent（可用：{}；主 agent 用 Tab 切）",
                invocable_names()
            ));
            app.clear_input();
            return true;
        }
        return false; // 未知名：落回提交流程（错拼也让模型消化）。
    };
    if goal.is_empty() {
        app.state
            .transcript
            .push(format!("@{name} 需要目标文本：@{name} <你的问题>"));
        app.clear_input();
        return true;
    }
    app.spawn_agent_session(&profile, goal);
    app.clear_input();
    true
}

/// 可唤起子 agent 名列表（提示行用；表驱动＝单一事实源）。
fn invocable_names() -> String {
    invocable_profiles()
        .iter()
        .map(|p| p.name)
        .collect::<Vec<_>>()
        .join(" ")
}

/// 检查点默认路径（`~/.neotrix/tui_checkpoint.json`；家目录不可用回退 temp）。
/// 路径选择 itself 是产品决策（C1）：固定家目录子路径，不读环境变量
/// （进程级 env 在多线程测试下竞态；调用方要换路径请调 `*_at` 变体）。
fn default_checkpoint_path() -> std::path::PathBuf {
    let base = dirs::home_dir().unwrap_or_else(std::env::temp_dir);
    base.join(".neotrix").join("tui_checkpoint.json")
}

/// 存检查点：父目录自动建；失败返回 Err（调用方如实报实录，不吞错）。
fn save_checkpoint_to(state: &NtTuiState, path: &std::path::Path) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent).map_err(|e| format!("建检查点目录失败: {e}"))?;
        }
    }
    let text =
        serde_json::to_string_pretty(state).map_err(|e| format!("序列化检查点失败: {e}"))?;
    std::fs::write(path, text).map_err(|e| format!("写检查点失败: {e}"))?;
    Ok(())
}

/// 读检查点：文件缺席/损坏一律 Err（调用方提示，不崩溃）。
fn load_checkpoint_from(path: &std::path::Path) -> Result<NtTuiState, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("读检查点失败: {e}"))?;
    serde_json::from_str(&text).map_err(|e| format!("解析检查点失败: {e}"))
}

/// 斜杠分发（返回 true = 退出）。未知命令记实录一行，不打断。
fn app_slash(app: &mut NtTuiApp) -> bool {
    app_slash_at(app, &default_checkpoint_path())
}

/// 同上，检查点路径可注入（单测用 temp 路径，不碰家目录）。
fn app_slash_at(app: &mut NtTuiApp, path: &std::path::Path) -> bool {
    let line = app.state.input.trim().to_string();
    app.state.input.clear();
    app.state.cursor = 0;
    app.state.hist_idx = None;
    match dispatch_slash(&line) {
        NtSlash::Help => {
            app.state.show_help = true;
            false
        }
        NtSlash::Pool => {
            for l in app.pool_lines.clone() {
                app.state.transcript.push(l);
            }
            false
        }
        NtSlash::Model => {
            if app.state.pool_models.is_empty() {
                app.state.transcript.push("池中无模型可切换。".to_string());
            } else {
                app.state.picker =
                    Some(NtPicker::new().with_entries(&app.state.model_entries));
            }
            false
        }
        NtSlash::Quit => {
            app.quit = true;
            true
        }
        NtSlash::Clear => {
            app.state.transcript.clear();
            app.state.scroll = 0;
            false
        }
        NtSlash::Btw => {
            // E7：旁问只进显示实录。本 arm 可触达的只有 `app.state.transcript`
            //（显示缓冲，非会话存储），结构上不可能污染历史。
            // 模型旁路待接线——答案部分显式缺席，不伪造。
            let q = line.strip_prefix("/btw").unwrap_or("").trim();
            if q.is_empty() {
                app.state.transcript.push("用法：/btw <问题>".to_string());
            } else {
                app.state.transcript.push(fold_long_line(&format!("[旁问] {q}")));
            }
            false
        }
        NtSlash::Checkpoint => {
            match save_checkpoint_to(&app.state, path) {
                Ok(()) => app
                    .state
                    .transcript
                    .push(format!("检查点已存：{}", path.display())),
                Err(e) => app.state.transcript.push(format!("存检查点失败：{e}")),
            }
            false
        }
        NtSlash::Resume => {
            // REPLACE 语义（C1 裁决）：当前状态整体换成检查点，但池模型候选用
            // fresh 注入（模型集合会变，陈旧候选不如不要）。如实记实录一行。
            match load_checkpoint_from(path) {
                Ok(restored) => {
                    let pool_models = std::mem::take(&mut app.state.pool_models);
                    app.state = restored;
                    app.state.pool_models = pool_models;
                    app.state
                        .transcript
                        .push("已从检查点恢复（当前状态已替换；工作区以实际现状为准）".to_string());
                }
                Err(e) => app.state.transcript.push(format!("恢复检查点失败：{e}")),
            }
            false
        }
        NtSlash::Skills => {
            for l in skills_menu_lines(&app.skills) {
                app.state.transcript.push(l);
            }
            false
        }
        NtSlash::Usage => {
            let line = usage_summary(app.usage.as_ref(), app.max_rounds);
            app.state.transcript.push(line);
            false
        }
        NtSlash::Img => {
            let path = line
                .strip_prefix("/img")
                .map(str::trim)
                .unwrap_or_default()
                .to_string();
            open_image_preview(app, &path);
            false
        }
        NtSlash::Gallery => {
            open_gallery(app);
            false
        }
        NtSlash::Vim => {
            // L9-A：v2 路由（与 v1 门共用 `toggle_vim`）。开＝INSERT 空缓冲，
            // 关＝回写缓冲内容；INSERT/NORMAL 徽由 status_line 随渲染显示。
            toggle_vim(&mut app.state);
            false
        }
        NtSlash::Unknown => {
            app.state
                .transcript
                .push(format!("未知命令：{line}（/help 查看）"));
            false
        }
    }
}

/// T5 `/skills` 菜单行（纯函数，可单测）。
fn skills_menu_lines(skills: &[NtSkillBrief]) -> Vec<String> {
    if skills.is_empty() {
        return vec![
            "（未发现技能：plugins/skills 或 ~/.neotrix/skills 下无 SKILL.md）".to_string(),
        ];
    }
    let mut out = vec![format!(
        "可用技能（{}）：输入 `/技能名 [补充]` 注入为本轮回复。",
        skills.len()
    )];
    for s in skills {
        let desc = if s.description.is_empty() {
            "（无描述）"
        } else {
            s.description.as_str()
        };
        let scope = s
            .scope
            .as_deref()
            .map(|l| format!("（{l}）"))
            .unwrap_or_default();
        out.push(fold_long_line(&format!("  /{} — {desc}{scope}", s.name)));
    }
    out
}

/// T5 技能手势（`DESIGN-NEOCODE-T5-SKILL-2026-10-17.md` §T5-2/§T5-4）：
/// `/名 [补充]`（非命令表成员）→ 按名消解（归一匹配注入清单）→ 读 SKILL.md
/// → 组文（正文＋补充）注入回复通道（drive 侧＝最高权重文本选民，重熔可见）。
///
/// true＝已按手势消费（含未命中/读失败提示行）；false＝非手势，交 [`app_slash`]
/// （命令表成员与非法形逐字节落回既有臂，行为零变更）。
fn app_slash_skill(app: &mut NtTuiApp, rep_tx: &mpsc::Sender<Vec<NtHumanReply>>) -> bool {
    let line = app.state.input.trim().to_string();
    if !nt_neocode_rules::is_skill_gesture(&line, SLASH_COMMANDS) {
        return false;
    }
    // Enter 已消费该行（与 app_slash 同律：截获即清输入）。
    app.state.input.clear();
    app.state.cursor = 0;
    app.state.hist_idx = None;
    let first = line.split_whitespace().next().unwrap_or("");
    let name = first.trim_start_matches('/');
    let args = line[first.len()..].trim();
    let want = nt_neocode_rules::normalize_skill_name(name);
    let hit = app
        .skills
        .iter()
        .find(|s| nt_neocode_rules::normalize_skill_name(&s.name) == want)
        .cloned();
    let Some(skill) = hit else {
        app.state.transcript.push(format!(
            "未找到技能「{name}」——/skills 查看可用技能，/help 查看命令"
        ));
        return true;
    };
    let content = match std::fs::read_to_string(&skill.path) {
        Ok(c) => c,
        Err(e) => {
            app.state
                .transcript
                .push(format!("读取技能失败「{}」：{e}", skill.name));
            return true;
        }
    };
    let text = if args.is_empty() {
        content
    } else {
        format!("{content}\n\n{args}")
    };
    // 语义注记（DESIGN §T5-5）：`approved: true` ＝「总体意见」形态——通道无
    // 「中性注入」变体；投 false 会误记驳回票污染熔断计数（整轮零批准连 3 熔断）。
    // T4：路由口同 finish_input（子会话活跃 ⇒ 注入落子会话焦点）。
    let _ = app.reply_target(rep_tx).send(vec![NtHumanReply {
        demand_id: None,
        text,
        approved: true,
    }]);
    let scope = skill
        .scope
        .as_deref()
        .map(|l| format!("（{l}）"))
        .unwrap_or_default();
    // 实录行只报事实（注入已送达通道）；正文不在实录复读（用户刚输入过）。
    app.state.transcript.push(fold_long_line(&format!(
        "已注入技能「{}」{scope}：随本轮回复送达引擎",
        skill.name
    )));
    true
}

// ============================================================================
// I4 预览卡（B11 接线的首个消费点：查询结论 ⇒ 后端选择 ⇒ 发射/回退）
// ============================================================================

/// 启动期终端能力接线（B11 DESIGN §B1）：env 直断不足者进查询窗；结论落
/// `app.term_caps`/`app.cell_px`；窗内剩余字节按「只延迟不丢弃」解码交付
/// （`now_ms = 0`——防误触双击回退钟，对齐主环起点）。
fn wire_startup_term_query(
    app: &mut NtTuiApp,
    rep_tx: &mpsc::Sender<Vec<NtHumanReply>>,
    cancel: &Arc<AtomicBool>,
) {
    use std::io::IsTerminal as _;

    use nt_neocode_rules::nt_neocode_img_probe::{caps_from_env, EnvEvidence};
    let term = std::env::var("TERM").unwrap_or_default();
    let tmux = std::env::var("TMUX").is_ok_and(|v| !v.is_empty());
    let (mut caps, needs_query) = caps_from_env(&EnvEvidence {
        term: &term,
        tmux,
    });
    if needs_query && std::io::stdin().is_terminal() && std::io::stdout().is_terminal() {
        let probe = crate::l1_action::nt_term_query::probe_term_caps(
            crate::l1_action::nt_term_query::QUERY_WINDOW_MS,
        );
        if let Some(out) = probe {
            caps.kitty_ok = out.kitty_ok;
            caps.sixel_ok = out.sixel_ok;
            app.cell_px = out.cell_px;
            // 只延迟不丢弃：解得出的按键按到达序交付（t≈0）；解不出的真协议
            // 残差由解码器计数（可诊断，见 nt_term_query 单测）。
            let (keys, _undecoded) =
                crate::l1_action::nt_term_query::decode_leftover_keys(&out.leftovers);
            for (code, mods) in keys {
                let _ = app_key(app, rep_tx, cancel, code, mods, 0);
            }
        }
    }
    app.term_caps = caps;
}

/// 预览图源字节上限（I4 预算：单图 ≤64MiB——超限拒开，不把内存交给图片）。
const PREVIEW_MAX_BYTES: u64 = 64 * 1024 * 1024;

/// 打开预览（`/img <path>`）：读→PNG 判→建卡；失败转录一行（不崩溃）。
fn open_image_preview(app: &mut NtTuiApp, path: &str) {
    let clean = path.trim();
    if clean.is_empty() {
        app.state
            .transcript
            .push("用法：/img <png 路径>（模态预览；Esc 关，+/- 缩放，←/→ 切图）".to_string());
        return;
    }
    match load_preview_payload(clean) {
        Ok((name, data, dims)) => {
            // 换图先记旧图清理（绘制后删——防旧图叠影；只删自己 id）。
            if let Some(old) = app.preview.take() {
                app.preview_delete = Some(old.id);
            }
            app.preview_seq = app.preview_seq.wrapping_add(1).max(1);
            let id = app.preview_seq;
            // I6：并入会话图史（首现胜）＋建廊（草稿 token 序＋实录行序＋打开序）。
            push_session_item(app, clean);
            let mut gallery = nt_gallery::Gallery::new(gallery_items_for(app));
            gallery.select_path(clean);
            app.preview = Some(NtImagePreview {
                path: clean.to_string(),
                name,
                png: data,
                dims,
                zoom: NtPreviewZoom::Fit,
                id,
                emit_key: None,
                gallery,
                gal_failed: Vec::new(),
            });
        }
        Err(e) => app.state.transcript.push(e),
    }
}

/// I6：读 PNG 到预览载荷（有界读＋IHDR＋文件名；错误串已是完整提示）。
fn load_preview_payload(path: &str) -> Result<(String, Vec<u8>, (u32, u32)), String> {
    let data = read_bounded(std::path::Path::new(path), PREVIEW_MAX_BYTES)
        .map_err(|e| format!("读图失败：{path}（{e}）"))?;
    let dims = nt_neocode_rules::nt_neocode_img_probe::png_dims(&data)
        .ok_or_else(|| format!("不是 PNG（预览仅支持 PNG）：{path}"))?;
    let name = std::path::Path::new(path)
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string());
    Ok((name, data, dims))
}

/// I6：图源合并（草稿 token 序＋实录行序＋会话打开序；去重首现胜）。
fn gallery_items_for(app: &NtTuiApp) -> Vec<nt_gallery::GalleryItem> {
    let draft: Vec<nt_gallery::GalleryItem> = nt_gallery::refs_in_text(&app.state.input)
        .into_iter()
        .enumerate()
        .map(|(i, r)| nt_gallery::GalleryItem {
            source: nt_gallery::GallerySource::Draft,
            ord: i.min(u32::MAX as usize) as u32,
            path: nt_gallery::ref_text(&app.state.input, r),
        })
        .collect();
    let transcript = nt_gallery::collect_line_items(&app.state.transcript);
    nt_gallery::merge_items(&draft, &transcript, &app.gallery_session)
}

/// I6：会话图史压入（`/img`／升级成功打开处调用；序号单调）。
fn push_session_item(app: &mut NtTuiApp, path: &str) {
    nt_gallery::push_session(
        &mut app.gallery_session,
        path,
        app.gallery_ord,
        nt_gallery::SESSION_CAP,
    );
    app.gallery_ord = app.gallery_ord.saturating_add(1);
}

/// I6：开画廊（`/gallery`）——建廊、沿正向加载第一张可读图、打开预览卡。
///
/// 永不预取：循环里每次只读「当前选中项」；坏项（读失败/非 PNG）标入
/// `gal_failed` 跳过。全坏 ⇒ 提示不开卡。
fn open_gallery(app: &mut NtTuiApp) {
    let mut gallery = nt_gallery::Gallery::new(gallery_items_for(app));
    if gallery.is_empty() {
        app.state.transcript.push(
            "画廊为空：先 `/img <png>` 看图，或在输入/实录出现图片路径后再 /gallery".to_string(),
        );
        return;
    }
    let mut failed: Vec<usize> = Vec::new();
    loop {
        let Some(path) = gallery.current().map(|it| it.path.clone()) else {
            app.state
                .transcript
                .push("画廊无可读图（该项已跳过，且无后继）".to_string());
            return;
        };
        match load_preview_payload(&path) {
            Ok((name, data, dims)) => {
                if let Some(old) = app.preview.take() {
                    app.preview_delete = Some(old.id);
                }
                app.preview_seq = app.preview_seq.wrapping_add(1).max(1);
                let id = app.preview_seq;
                push_session_item(app, &path);
                app.preview = Some(NtImagePreview {
                    path,
                    name,
                    png: data,
                    dims,
                    zoom: NtPreviewZoom::Fit,
                    id,
                    emit_key: None,
                    gallery,
                    gal_failed: failed,
                });
                return;
            }
            Err(e) => {
                app.state.transcript.push(e);
                if let Some(i) = gallery.sel() {
                    if !failed.contains(&i) {
                        failed.push(i);
                    }
                }
                let f = failed.clone();
                if !gallery.nav(1, |i| f.contains(&i)) {
                    app.state
                        .transcript
                        .push("画廊无可读图（全部失败）".to_string());
                    return;
                }
            }
        }
    }
}

/// I6：画廊导航（模态卡 ←/→）——不回绕；跳过已知坏项；切换＝先删旧
/// （**仅旧图发射过才排队删除**——未发射无叠影可删，防删除话暴）再发新。
fn nav_gallery(app: &mut NtTuiApp, dir: isize) {
    // 1) 推进选中（跳已知坏项；动不了＝边界/全坏即返）。
    let mut path = {
        let Some(p) = app.preview.as_mut() else {
            return;
        };
        let failed = p.gal_failed.clone();
        if !p.gallery.nav(dir, |i| failed.contains(&i)) {
            return;
        }
        match p.gallery.current() {
            Some(it) => it.path.clone(),
            None => return,
        }
    };
    // 2) 加载循环（失败 ⇒ 记坏项并同向续扫）。
    loop {
        match load_preview_payload(&path) {
            Ok((name, data, dims)) => {
                let old_emitted = app
                    .preview
                    .as_ref()
                    .map(|p| p.emit_key.is_some())
                    .unwrap_or(false);
                let old_id = app.preview.as_ref().map(|p| p.id);
                if old_emitted {
                    app.preview_delete = old_id;
                }
                app.preview_seq = app.preview_seq.wrapping_add(1).max(1);
                let id = app.preview_seq;
                push_session_item(app, &path);
                if let Some(p) = app.preview.as_mut() {
                    p.path = path;
                    p.name = name;
                    p.png = data;
                    p.dims = dims;
                    p.zoom = NtPreviewZoom::Fit;
                    p.id = id;
                    p.emit_key = None;
                }
                return;
            }
            Err(e) => {
                app.state.transcript.push(e);
                let next = {
                    let Some(p) = app.preview.as_mut() else {
                        return;
                    };
                    if let Some(i) = p.gallery.sel() {
                        if !p.gal_failed.contains(&i) {
                            p.gal_failed.push(i);
                        }
                    }
                    let failed = p.gal_failed.clone();
                    if p.gallery.nav(dir, |i| failed.contains(&i)) {
                        p.gallery.current().map(|it| it.path.clone())
                    } else {
                        None
                    }
                };
                match next {
                    Some(pth) => path = pth,
                    None => return,
                }
            }
        }
    }
}

/// I6 caret-peek：输入光标停在图像路径引用上 ⇒ 非模态浮层预览（自开自关）。
///
/// 纪律：**零 `input`/`cursor` 写入**（不改稿——升级/关闭都不动正文）；
/// 模态开合不算「离开引用」（拒按记忆按引用真值清理）；失败引用不逐键重试。
fn sync_peek(app: &mut NtTuiApp) {
    let modal_open =
        app.preview.is_some() || app.launchpad.is_some() || app.state.picker.is_some();
    // 引用真值（无论模态）：只认路径形——`[Image #N]` 无附件表 ⇒ 文本
    // （I4 关键反例同律：形状像＋表里无＝普通文本，不给 peek）。
    let ref_target: Option<String> =
        nt_neocode_rules::nt_neocode_gallery::ref_at(&app.state.input, app.state.cursor)
            .map(|r| nt_neocode_rules::nt_neocode_gallery::ref_text(&app.state.input, r))
            .filter(|t| nt_neocode_rules::nt_neocode_gallery::is_image_path_token(t));
    // 记忆清理：仅当引用真值变了（离开引用即清——Esc 拒按/失败记忆同律）。
    if app.peek_dismissed.as_deref() != ref_target.as_deref() {
        app.peek_dismissed = None;
    }
    if app.peek_failed_ref.as_deref() != ref_target.as_deref() {
        app.peek_failed_ref = None;
    }
    if modal_open {
        // 模态优先：只收不记（模态关后引用仍在 ⇒ 自然复现；拒按者不复现）。
        close_peek(app);
        return;
    }
    match ref_target {
        Some(t) => {
            if app.peek_dismissed.is_some() || app.peek_failed_ref.is_some() {
                return;
            }
            if app.peek.as_ref().map(|p| p.path == t).unwrap_or(false) {
                return; // 已在显示
            }
            match load_preview_payload(&t) {
                Ok((name, data, dims)) => {
                    close_peek(app);
                    app.preview_seq = app.preview_seq.wrapping_add(1).max(1);
                    app.peek = Some(NtPeek {
                        path: t,
                        name,
                        png: data,
                        dims,
                        id: app.preview_seq,
                        emit_key: None,
                    });
                }
                Err(_) => {
                    // 静默略过（迷茫路径不打断输入流）；记失败引用防逐键重试。
                    close_peek(app);
                    app.peek_failed_ref = Some(t);
                }
            }
        }
        None => close_peek(app),
    }
}

/// 收掉 peek（已发射过才排队删除——未发射无叠影可说）。
fn close_peek(app: &mut NtTuiApp) {
    if let Some(p) = app.peek.take() {
        if p.emit_key.is_some() {
            app.peek_delete = Some(p.id);
        }
    }
}

/// Esc：关 peek 并记拒按（离开引用前不再自开）。
fn dismiss_peek(app: &mut NtTuiApp) {
    if let Some(p) = app.peek.take() {
        app.peek_dismissed = Some(p.path);
        if p.emit_key.is_some() {
            app.peek_delete = Some(p.id);
        }
    }
}

/// Enter：peek 升级为模态卡（**不改稿**——零 `input`/`cursor` 写入）。
fn upgrade_peek(app: &mut NtTuiApp) {
    let Some(p) = app.peek.take() else {
        return;
    };
    app.peek_dismissed = Some(p.path.clone());
    if p.emit_key.is_some() {
        app.peek_delete = Some(p.id);
    }
    open_image_preview(app, &p.path);
}

/// peek 浮层几何（纯函数，可单测）：中部居中；窄/矮窗箍回原区防溢出。
fn peek_card_rect(area: ratatui::layout::Rect) -> ratatui::layout::Rect {
    let w = (area.width * 6 / 10).clamp(12, 44).min(area.width);
    let h = (area.height / 3).clamp(6, 14).min(area.height);
    ratatui::layout::Rect {
        x: area.x + (area.width - w) / 2,
        y: area.y + (area.height.saturating_sub(h)) / 2,
        width: w,
        height: h,
    }
}

/// peek 渲染（非模态浮层）：Clear＋边框＋标题；Kitty 路图像区留空（像素由
/// 绘制后 [`emit_peek_overlay`] 填充），其余后端在图像区渲文本回退卡。
fn render_peek(
    f: &mut ratatui::Frame,
    area: ratatui::layout::Rect,
    app: &NtTuiApp,
    p: &NtPeek,
) {
    let card = peek_card_rect(area);
    f.render_widget(ratatui::widgets::Clear, card);
    let title = format!(
        " 掠影 · {} · {}×{} ── Enter 升级 · Esc 关 ",
        p.name, p.dims.0, p.dims.1
    );
    let block = Block::default().borders(Borders::ALL).title(title);
    f.render_widget(block, card);
    let img = preview_image_area(card);
    if img.width == 0 || img.height == 0 {
        return;
    }
    use nt_neocode_rules::nt_neocode_img_probe::{
        img_preview_sized, select_backend, GraphicsBackend, ImgPreview,
    };
    let backend = select_backend(&app.term_caps);
    if backend != GraphicsBackend::Kitty {
        if let ImgPreview::TextCard(text) = img_preview_sized(backend, &p.name, &p.png, p.id, None)
        {
            f.render_widget(Paragraph::new(text), img);
        }
    }
}

/// 绘制后发射（peek 浮层，Kitty 路；与预览卡同律：删除清理＋emit-once）。
fn emit_peek_overlay(
    terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
    app: &mut NtTuiApp,
) {
    use std::io::Write as _;

    let kitty = nt_neocode_rules::nt_neocode_img_probe::select_backend(&app.term_caps)
        == nt_neocode_rules::nt_neocode_img_probe::GraphicsBackend::Kitty;

    if let Some(id) = app.peek_delete.take() {
        if kitty {
            let seq = format!("\x1b_Ga=d,d=i,i={id}\x1b\\");
            let out = terminal.backend_mut();
            let _ = out.write_all(seq.as_bytes());
            let _ = out.flush();
        }
    }

    let Some(p) = app.peek.as_mut() else {
        return;
    };
    if !kitty {
        return;
    }
    let Ok(size) = terminal.size() else {
        return;
    };
    let area = ratatui::layout::Rect {
        x: 0,
        y: 0,
        width: size.width,
        height: size.height,
    };
    let img = preview_image_area(peek_card_rect(area));
    if img.width == 0 || img.height == 0 {
        return;
    }
    let cell = app.cell_px.unwrap_or((8, 16));
    let cells = nt_neocode_rules::nt_neocode_img_probe::preview_cells(
        p.dims,
        cell,
        (img.width, img.height),
        None,
    );
    let key = (img.x, img.y, cells.0, cells.1);
    if p.emit_key == Some(key) {
        return;
    }
    let frames = nt_neocode_rules::nt_neocode_kitty::nt_kitty_transmit_png_sized(
        &p.png,
        p.id,
        Some(cells),
    );
    let mut buf: Vec<u8> = Vec::new();
    if p.emit_key.is_some() {
        // 几何变了：先删同 id 旧图，防叠影。
        buf.extend_from_slice(format!("\x1b_Ga=d,d=i,i={}\x1b\\", p.id).as_bytes());
    }
    let _ = crossterm::queue!(
        buf,
        crossterm::cursor::SavePosition,
        crossterm::cursor::MoveTo(img.x, img.y)
    );
    for fr in &frames {
        buf.extend_from_slice(fr.as_bytes());
    }
    let _ = crossterm::queue!(buf, crossterm::cursor::RestorePosition);
    let out = terminal.backend_mut();
    if out.write_all(&buf).is_ok() {
        let _ = out.flush();
        p.emit_key = Some(key);
    }
}

/// 有界读文件（≤`limit`；超限判错——不静默截断半张图）。
fn read_bounded(path: &std::path::Path, limit: u64) -> Result<Vec<u8>, String> {
    use std::io::Read as _;
    let f = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let mut data = Vec::new();
    f.take(limit + 1)
        .read_to_end(&mut data)
        .map_err(|e| e.to_string())?;
    if data.len() as u64 > limit {
        return Err(format!("超过 {}MiB 上限", limit / (1024 * 1024)));
    }
    Ok(data)
}

/// 关闭预览：取出卡并把 id 交给绘制后清理（Kitty 才需要真删）。
fn close_image_preview(app: &mut NtTuiApp) {
    if let Some(p) = app.preview.take() {
        app.preview_delete = Some(p.id);
    }
}

/// 卡片几何（纯函数，可单测）：四边各留 2 格（80 列 ≈ 95%）居中；带下限
/// 防小窗塌缩，再箍回原区域防溢出。
fn preview_card_rect(area: ratatui::layout::Rect) -> ratatui::layout::Rect {
    let w = area.width.saturating_sub(4).max(12).min(area.width);
    let h = area.height.saturating_sub(4).max(6).min(area.height);
    ratatui::layout::Rect {
        x: area.x + (area.width - w) / 2,
        y: area.y + (area.height - h) / 2,
        width: w,
        height: h,
    }
}

/// 图像区（卡内：减边框 1 圈、减底部 1 行源路径）。
fn preview_image_area(card: ratatui::layout::Rect) -> ratatui::layout::Rect {
    let inner = ratatui::layout::Rect {
        x: card.x + 1,
        y: card.y + 1,
        width: card.width.saturating_sub(2),
        height: card.height.saturating_sub(2),
    };
    ratatui::layout::Rect {
        x: inner.x,
        y: inner.y,
        width: inner.width,
        height: inner.height.saturating_sub(1),
    }
}

/// 中省截断（路径友好）：超宽 ⇒ `头…尾`。按字符数近似（CJK 按宽度 2 会
/// 略窄——Paragraph 自身裁尾，越界不崩；不为此引宽度表）。
fn fit_middle(s: &str, max: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max || max < 5 {
        return s.to_string();
    }
    let tail = max / 3;
    let head = max - tail - 1;
    let mut out: String = chars[..head].iter().collect();
    out.push('…');
    out.extend(&chars[chars.len() - tail..]);
    out
}

/// 预览卡渲染（模态，最上层）：Clear＋边框＋标题（名·尺寸·缩放档·键位）；
/// Kitty 路图像区留空（像素由绘制后 [`emit_preview_overlay`] 填充），其余
/// 后端在图像区渲文本回退卡；底部一行源路径（中省）。
fn render_preview_card(
    f: &mut ratatui::Frame,
    area: ratatui::layout::Rect,
    app: &NtTuiApp,
    p: &NtImagePreview,
) {
    let card = preview_card_rect(area);
    f.render_widget(ratatui::widgets::Clear, card);
    // I6：计数恒在（单图 1/1）；多图补 ←/→ 提示。
    let counter = match p.gallery.counter() {
        Some((i, n)) if n > 1 => format!(" · {i}/{n}"),
        _ => String::new(),
    };
    let nav_hint = if p.gallery.len() > 1 { " · ←/→ 切图" } else { "" };
    let title = format!(
        " 预览 · {} · {}×{} · {}{}{} ── Esc 关 · +/- 缩放 ",
        p.name,
        p.dims.0,
        p.dims.1,
        p.zoom.label(),
        counter,
        nav_hint
    );
    let block = Block::default().borders(Borders::ALL).title(title);
    f.render_widget(block, card);

    let img = preview_image_area(card);
    if img.width == 0 || img.height == 0 {
        return;
    }
    use nt_neocode_rules::nt_neocode_img_probe::{
        img_preview_sized, select_backend, GraphicsBackend, ImgPreview,
    };
    let backend = select_backend(&app.term_caps);
    if backend != GraphicsBackend::Kitty {
        if let ImgPreview::TextCard(text) = img_preview_sized(backend, &p.name, &p.png, p.id, None)
        {
            f.render_widget(Paragraph::new(text), img);
        }
    }

    // 底部源路径（中省；窄卡不渲染——防盖边框）。
    let inner = ratatui::layout::Rect {
        x: card.x + 1,
        y: card.y + 1,
        width: card.width.saturating_sub(2),
        height: card.height.saturating_sub(2),
    };
    if inner.height >= 1 && inner.width > 0 {
        let foot = ratatui::layout::Rect {
            x: inner.x,
            y: inner.y + inner.height - 1,
            width: inner.width,
            height: 1,
        };
        let line = fit_middle(&p.path, foot.width as usize);
        f.render_widget(Paragraph::new(line).style(theme::dim()), foot);
    }
}

/// 绘制后发射（Kitty 路）：关闭清理（只删自己 id）＋打开/变更发射
/// （emit-once 键 = 锚点＋尺寸；没变不重发——防每帧重传大图）。
/// 必须在 `terminal.draw` 之后——先画文本层再叠像素。
fn emit_preview_overlay(
    terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>,
    app: &mut NtTuiApp,
) {
    use std::io::Write as _;

    let kitty = nt_neocode_rules::nt_neocode_img_probe::select_backend(&app.term_caps)
        == nt_neocode_rules::nt_neocode_img_probe::GraphicsBackend::Kitty;

    // 关闭清理（非 Kitty 路什么都没发过）。
    if let Some(id) = app.preview_delete.take() {
        if kitty {
            let seq = format!("\x1b_Ga=d,d=i,i={id}\x1b\\");
            let out = terminal.backend_mut();
            let _ = out.write_all(seq.as_bytes());
            let _ = out.flush();
        }
    }

    let Some(p) = app.preview.as_mut() else {
        return;
    };
    if !kitty {
        return;
    }
    let Ok(size) = terminal.size() else {
        return;
    };
    let area = ratatui::layout::Rect {
        x: 0,
        y: 0,
        width: size.width,
        height: size.height,
    };
    let img = preview_image_area(preview_card_rect(area));
    if img.width == 0 || img.height == 0 {
        return;
    }
    let cell = app.cell_px.unwrap_or((8, 16));
    let cells = nt_neocode_rules::nt_neocode_img_probe::preview_cells(
        p.dims,
        cell,
        (img.width, img.height),
        p.zoom.pct(),
    );
    let key = (img.x, img.y, cells.0, cells.1);
    if p.emit_key == Some(key) {
        return;
    }
    let frames = nt_neocode_rules::nt_neocode_kitty::nt_kitty_transmit_png_sized(
        &p.png,
        p.id,
        Some(cells),
    );
    let mut buf: Vec<u8> = Vec::new();
    if p.emit_key.is_some() {
        // 几何/缩放变了：先删同 id 旧图，防叠影。
        buf.extend_from_slice(format!("\x1b_Ga=d,d=i,i={}\x1b\\", p.id).as_bytes());
    }
    let _ = crossterm::queue!(
        buf,
        crossterm::cursor::SavePosition,
        crossterm::cursor::MoveTo(img.x, img.y)
    );
    for fr in &frames {
        buf.extend_from_slice(fr.as_bytes());
    }
    let _ = crossterm::queue!(buf, crossterm::cursor::RestorePosition);
    let out = terminal.backend_mut();
    if out.write_all(&buf).is_ok() {
        let _ = out.flush();
        p.emit_key = Some(key);
    }
}

fn draw_app(terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>, app: &mut NtTuiApp) {
    // I6：peek 状态在画前同步（引用真值＝当前 input/cursor；模态开合不算
    // 离开引用）——同步点放绘制入口，斜杠/命令全路径自然覆盖。
    sync_peek(app);
    draw_app_core(terminal, app);
    emit_preview_overlay(terminal, app);
    emit_peek_overlay(terminal, app);
}

fn draw_app_core(terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>, app: &NtTuiApp) {
    let _ = terminal.draw(|f| {
        let area = f.area();
        let active_count = app.active_tasks.len();
        let mut constraints = vec![Constraint::Min(3)];
        if active_count > 0 {
            // 每个活跃子任务一行 + 边框上下各一行
            let work_height = (active_count as u16 + 2).min(8);
            constraints.push(Constraint::Length(work_height));
        }
        constraints.push(Constraint::Length(3));
        // 状态区 = 1 行状态 + 计量行（宽/中 2 行，窄 1 行；无数据留空位不断行）。
        let meter = app.meter.meter_lines(area.width);
        constraints.push(Constraint::Length(1 + meter.len() as u16));
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints(constraints)
            .split(area);

        // T9：侧栏几何走纯部 `split()`（<93 列不分栏；Alt+Z 缩放保 chat 最小宽；
        // DESIGN-NEOCODE-T9-LAYOUT-2026-10-18 §T9-2。探针靶：摘 split 调用
        // （硬编码回宽屏畅开）⇒ test_sidebar_geom_gates 红）。
        let mut row_idx = 0;
        if let Some(geom) = sidebar_geom(&app.state, area.width) {
            let cols = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([
                    Constraint::Length(geom.chat_cols as u16),
                    Constraint::Length(geom.panel_cols as u16),
                ])
                .split(rows[0]);
            render_transcript_app(f, cols[0], app);
            render_sidebar_app(f, cols[1], app);
        } else {
            render_transcript_app(f, rows[0], app);
        }
        row_idx += 1;
        if active_count > 0 {
            render_working(f, rows[row_idx], app);
            row_idx += 1;
        }
        render_input_app(f, rows[row_idx], app);
        let input_rect = rows[row_idx];
        row_idx += 1;
        render_status_app(f, rows[row_idx], app, &meter);

        if app.state.show_help {
            render_help_app(f, area);
        }
        if let Some(completion) = app.state.completion.as_ref() {
            render_completion_app(f, area, input_rect, completion);
        }
        if app.state.picker.is_some() {
            render_picker_app(f, area, app);
        }
        if app.launchpad.is_some() {
            render_launchpad_app(f, area, app);
        }
        // I6：peek 浮层在模态之下（模态开着时 sync_peek 已收掉，本判只是防御）。
        if let Some(p) = app.peek.as_ref() {
            if app.preview.is_none() && app.launchpad.is_none() && app.state.picker.is_none() {
                render_peek(f, area, app, p);
            }
        }
        // I4：预览卡在最上层（后画即上层；Kitty 像素由绘制后发射器叠加）。
        if let Some(p) = app.preview.as_ref() {
            render_preview_card(f, area, app, p);
        }
    });
}

/// T9：侧栏几何（纯函数，可单测）：`split()` 为唯一判据。
///
/// `divider`＝默认期望宽（32%；无拖拽 UI——defer §T9-7）；缩放与 clamp 归纯部。
fn sidebar_geom(state: &NtTuiState, total_cols: u16) -> Option<SidePanelGeom> {
    if !state.show_sidebar {
        return None;
    }
    let total = total_cols as u32;
    let divider = (total * 32 / 100).max(PANEL_MIN_COLS);
    sidepanel_split(total, divider, state.sidebar_zoomed)
}

/// T9：命令板 param 行值源（全真，零假造；§T9-3 值源表）。
///
/// - model＝`pool.pinned()`（None ⇒「轮转中」）；
/// - effort＝pin 条目 `efforts` 连接（无/空 ⇒ `-`；**展示用，无选择位**——E10 在册）；
/// - mode＝主 agent 有效名（空 ⇒ 表首 build）；
/// - permission＝该画像 `preset.key()`（派生显示；不设第二真源）。
fn launchpad_param_row(app: &NtTuiApp) -> ParamRow {
    let model = app
        .pool
        .pinned()
        .unwrap_or_else(|| "轮转中".to_string());
    let effort = {
        let pinned = app.pool.pinned();
        let entry = pinned
            .and_then(|id| {
                app.state
                    .model_entries
                    .iter()
                    .find(|e| e.id == id)
                    .cloned()
            });
        match entry {
            Some(e) if !e.efforts.is_empty() => e.efforts.join("/"),
            _ => "-".to_string(),
        }
    };
    let mode = effective_agent_name(&app.state);
    let permission = profile_named(&mode)
        .map(|p| p.preset.key().to_string())
        .unwrap_or_else(|| "?".to_string());
    ParamRow {
        model,
        effort,
        mode,
        permission,
    }
}

/// T9：命令板段布局（纯函数，可单测）：`layout_row` 为唯一判据（截断律归纯部）。
///
/// 探针靶：摘 `layout_row`（裸拼接）⇒ `test_launchpad_segments_budget` 红。
fn launchpad_segments(app: &NtTuiApp, budget_cols: usize) -> RowOut {
    layout_row(&launchpad_param_row(app), budget_cols)
}

/// T9：命令板浮层（模态，对齐 picker 先例：Clear＋Block＋内容行）。
///
/// 行序：param 行（`layout_row` 结果，`·` 连接，整段丢即不画）→ 导航提示行
/// → note 行（有才画）→ tips 行（~10s 轮转；Enter on 提示手动转）。
fn render_launchpad_app(f: &mut ratatui::Frame, area: ratatui::layout::Rect, app: &NtTuiApp) {
    let width = area.width.saturating_sub(4).max(20) as usize;
    let out = launchpad_segments(app, width.saturating_sub(2));
    let focus = app.launchpad.as_ref().map(|lp| lp.ring.focus()).unwrap_or(0);
    let sel = theme::selected();

    // param 行：Kept 段用 ` · ` 连接；聚焦段高亮（截断不改槽数——上游律）。
    let mut spans: Vec<Span> = Vec::new();
    let mut first = true;
    for (i, seg) in out.iter().enumerate() {
        if let SegOut::Kept(text) = seg {
            if !first {
                spans.push(Span::raw(" · "));
            }
            first = false;
            let span = if focus == i {
                Span::styled(text.clone(), sel)
            } else {
                Span::raw(text.clone())
            };
            spans.push(span);
        }
    }
    let mut lines: Vec<Line> = vec![Line::from(spans)];
    lines.push(Line::from(Span::styled(
        "↑↓/Tab 走焦点环 · Enter 激活 · Esc 关闭",
        theme::dim(),
    )));
    if let Some(note) = app.launchpad.as_ref().and_then(|lp| lp.note.as_ref()) {
        lines.push(Line::from(Span::styled(format!("※ {note}"), theme::meta())));
    }
    let tips = help_lines();
    let tip_idx = app
        .launchpad
        .as_ref()
        .map(|lp| lp.tip_shown)
        .unwrap_or(0)
        % tips.len();
    let tip_line = format!("提示：{}", tips[tip_idx]);
    let tip_span = if focus == 4 {
        Span::styled(tip_line, sel)
    } else {
        Span::styled(tip_line, theme::dim())
    };
    lines.push(Line::from(tip_span));

    let height = (lines.len() as u16 + 2).min(area.height);
    let rect = ratatui::layout::Rect {
        x: area.x + area.width.saturating_sub(width as u16 + 2) / 2,
        y: area.y + area.height.saturating_sub(height) / 2,
        width: (width as u16 + 2).min(area.width),
        height,
    };
    f.render_widget(ratatui::widgets::Clear, rect);
    let block = Block::default()
        .borders(Borders::ALL)
        .title("命令板（Alt+L）");
    let inner = block.inner(rect);
    f.render_widget(block, rect);
    f.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), inner);
}

/// T9：`@` 补全浮层（输入区上方；窗口化复用 `picker_window`，对齐选择器先例）。
fn render_completion_app(
    f: &mut ratatui::Frame,
    area: ratatui::layout::Rect,
    input_rect: ratatui::layout::Rect,
    completion: &crate::l1_action::nt_dialogue_tui::NtCompletion,
) {
    const VISIBLE: usize = 6;
    let (offset, shown) = picker_window(completion.items.len(), completion.sel, VISIBLE);
    let items: Vec<ListItem> = completion
        .items
        .iter()
        .enumerate()
        .skip(offset)
        .take(shown)
        .map(|(i, name)| {
            let selected = i == completion.sel;
            let marker = if selected { "▶ " } else { "  " };
            ListItem::new(Line::from(vec![
                Span::raw(marker),
                Span::styled(
                    name.clone(),
                    if selected {
                        theme::selected()
                    } else {
                        theme::normal()
                    },
                ),
            ]))
        })
        .collect();
    let width = completion
        .items
        .iter()
        .map(|s| s.chars().count() + 6)
        .max()
        .unwrap_or(10)
        .min(area.width.saturating_sub(2) as usize)
        .max(8) as u16;
    let height = (shown as u16 + 2).min(input_rect.y.saturating_sub(area.y));
    if height < 3 {
        return;
    }
    let rect = ratatui::layout::Rect {
        x: input_rect.x,
        y: input_rect.y.saturating_sub(height),
        width: width.min(area.width),
        height,
    };
    f.render_widget(ratatui::widgets::Clear, rect);
    let block = Block::default().borders(Borders::ALL).title("补全（@）");
    let inner = block.inner(rect);
    f.render_widget(block, rect);
    f.render_widget(List::new(items), inner);
}

/// 实录行投影（纯函数，可单测）：md 围栏态**从第 0 行全量推进**，仅样式化
/// 可见段（`scroll..`）。
///
/// 为什么全量喂：围栏态跨行（[`MdStream`] 是状态机）。只喂可见段会让
/// 可见段里以代码正身开头的行被当成散文（样式错位）—— 该行为由
/// `test_transcript_lines_fence_state_spans_skipped_prefix` 钉住。
///
/// 形状 → 样式映射（F6 接线）：围栏线 `dim`（框线弱化）、围栏内代码行与
/// 行内码 `meta`（机器内容色系）、其余散文原样。
///
/// F7/F8/F9 文本 tier（2026-10-19）：渲染围栏（mermaid / latex / openui）内容先缓冲，
/// 闭合时尝试真渲染（`render_mermaid_ascii` / `render_latex_ascii` /
/// `render_openui_ascii`）——成功＝围栏块整体替换为渲染体（开栏 dim ＋ 体行
/// meta ＋ 收栏 dim）；失败＝**原文回退**（与替换前逐行同律，不谎画）。块锚定
/// 在**开栏行索引**上（scroll 单位＝转录行号，不随替换变形；块内滚动为原子
/// 跳过）。行内 `$…$`/`$$…$$` 由 [`MdStream`] 划为 `InlinePart::Math`，
/// `render_latex_inline` 成功＝转换文（meta），失败＝原样（最大诚实）。
/// 未闭合围栏（转录截断）flush 原文，不替换、不吞行。
///
/// `width`＝实录区真宽（F9 起透传；mermaid/latex 不消费，为统一签名）。
///
/// shortcut: 每帧 O(全文) 重扫；若长会话重绘成瓶颈，改为按
/// `transcript.len()` 增量缓存围栏态。回访点：长会话 perf 预算项出现时。
fn transcript_lines(transcript: &[String], scroll: usize, width: usize) -> Vec<Line<'static>> {
    let mut md = MdStream::new();
    let mut out = Vec::with_capacity(transcript.len().saturating_sub(scroll));
    // F7/F8：渲染围栏缓冲 —— (语言, 开栏行索引, 开栏行原文, 内容行)。
    let mut fenced: Option<(FenceKind, usize, String, Vec<String>)> = None;
    for (i, l) in transcript.iter().enumerate() {
        let seg = md.feed_line(l);
        let in_fence = md.in_fence();
        match &seg {
            MdSeg::Fence { open: true, lang } if fenced.is_none() => {
                // 只有可渲染语言进缓冲；其余围栏走正常路径（dim 原样）。
                if let Some(kind) = FenceKind::of(lang) {
                    fenced = Some((kind, i, l.clone(), Vec::new()));
                    continue;
                }
            }
            _ if fenced.is_some() => {
                match &seg {
                    // 缓冲中遇围栏线＝收栏（MdStream 语义：in_fence 翻面）。
                    MdSeg::Fence { .. } => {
                        if let Some((kind, oi, open, buf)) = fenced.take() {
                            if oi >= scroll {
                                out.extend(fenced_block_lines(kind, &open, &buf, l, width));
                            }
                        }
                    }
                    MdSeg::Prose(_) => {
                        if let Some((_, _, _, buf)) = fenced.as_mut() {
                            buf.push(l.clone());
                        }
                    }
                }
                continue;
            }
            _ => {}
        }
        if i < scroll {
            continue;
        }
        out.push(md_line(l, &seg, in_fence));
    }
    // 未闭合渲染围栏（转录截断）：flush 原文回退，不替换、不吞行。
    if let Some((_, oi, open, buf)) = fenced {
        if oi >= scroll {
            out.push(Line::from(Span::styled(open, theme::dim())));
            out.extend(
                buf.into_iter()
                    .map(|s| Line::from(Span::styled(s, theme::meta()))),
            );
        }
    }
    out
}

/// 可渲染围栏语言（F7 mermaid / F8 latex / F9 openui）；其余语言不进缓冲。
#[derive(Clone, Copy)]
enum FenceKind {
    Mermaid,
    Latex,
    OpenUi,
}

impl FenceKind {
    /// 开栏语言 → 渲染种类；`None`＝不缓冲（原样 dim 展示）。
    fn of(lang: &FenceLang) -> Option<Self> {
        match lang {
            FenceLang::Mermaid => Some(Self::Mermaid),
            FenceLang::Latex => Some(Self::Latex),
            FenceLang::OpenUi => Some(Self::OpenUi),
            _ => None,
        }
    }
}

/// F7/F8/F9：渲染围栏块 → 实录行。成功＝开栏 dim ＋ 渲染体（meta）＋收栏 dim；
/// 失败＝原文回退（开/收栏 dim、内容 meta —— 与替换前逐行同律，不谎画）。
fn fenced_block_lines(
    kind: FenceKind,
    open: &str,
    body: &[String],
    close: &str,
    width: usize,
) -> Vec<Line<'static>> {
    let mut lines = vec![Line::from(Span::styled(open.to_string(), theme::dim()))];
    let rendered = match kind {
        FenceKind::Mermaid => render_mermaid_ascii(&body.join("\n")),
        FenceKind::Latex => render_latex_ascii(&body.join("\n")),
        FenceKind::OpenUi => render_openui_ascii(&body.join("\n"), width),
    };
    match rendered {
        Some(ascii) => lines.extend(
            ascii
                .lines()
                .map(|s| Line::from(Span::styled(s.to_string(), theme::meta()))),
        ),
        None => lines.extend(
            body.iter()
                .map(|s| Line::from(Span::styled(s.clone(), theme::meta()))),
        ),
    }
    lines.push(Line::from(Span::styled(close.to_string(), theme::dim())));
    lines
}

/// F9：OpenUI 围栏体（tagged JSON 组件树）→ 定宽文本；不可解析 ⇒ `None`
/// （调用方原文回退 —— 不谎画；与 F7/F8 同律）。
///
/// 宽度来自实录区真宽（`transcript_lines` 透传）：Row 列分配/折行/条长
/// 都按它算（nsh/nanoui 的「布局答于父容器宽」同律）。
fn render_openui_ascii(source: &str, width: usize) -> Option<String> {
    let component = parse_openui(source).ok()?;
    Some(TerminalUiRenderer.render_at_width(&component, width))
}

/// md 段 → ratatui 行（纯函数；配色取 `nt_tui_theme` 语义色）。
fn md_line(raw: &str, seg: &MdSeg, in_fence: bool) -> Line<'static> {
    match seg {
        MdSeg::Fence { .. } => Line::from(Span::styled(raw.to_string(), theme::dim())),
        // 围栏内整行是代码正身：不按行内码切分（切了反而错）。
        MdSeg::Prose(_) if in_fence => Line::from(Span::styled(raw.to_string(), theme::meta())),
        MdSeg::Prose(parts) => Line::from(
            parts
                .iter()
                .map(|p| match p {
                    InlinePart::Text(t) => Span::raw(t.clone()),
                    InlinePart::Code(c) => Span::styled(c.clone(), theme::meta()),
                    // F8：$…$ 转换成功＝转换文（meta）；失败＝原样（最大诚实）。
                    InlinePart::Math(raw) => match render_latex_inline(raw) {
                        Some(t) => Span::styled(t, theme::meta()),
                        None => Span::raw(raw.clone()),
                    },
                })
                .collect::<Vec<Span<'static>>>(),
        ),
    }
}

/// 实录块标题（纯函数）：目标串过宽时**中部**截断 —— 上游「标题过宽先缩
/// 中部」契约（[`truncate_middle`]；只保头会让结尾信息不可见）。
///
/// 预算按**字符**近似列宽（标题是元信息区）；正文行级截断另有
/// `fold_long_line` 在**入档处**执行（此处不重复折叠，防二次折叠改变内容）。
fn transcript_title(goal: &str, scroll: usize, width: u16) -> String {
    let suffix = if scroll > 0 {
        format!("（上滚{scroll}） ")
    } else {
        " ".to_string()
    };
    let fixed = " 实录 · ";
    // 固定文案 + 滚动后缀 + 边框角 2 列。
    let reserved = fixed.chars().count() + suffix.chars().count() + 2;
    let budget = (width as usize).saturating_sub(reserved);
    format!("{fixed}{}{suffix}", truncate_middle(goal, budget))
}

fn render_transcript_app(
    f: &mut ratatui::Frame,
    area: ratatui::layout::Rect,
    app: &NtTuiApp,
) {
    let title = transcript_title(&app.state.goal, app.state.scroll, area.width);
    let block = Block::default().borders(Borders::ALL).title(title);
    // F9 并行修复（2026-10-19）：条目拿**内区宽**（扣边框，`block.inner` 仓内正典）
    // ——此前直传 `area.width`，OpenUI 卡片按外宽渲染、右边框被内区裁掉 2 列。
    let inner = block.inner(area);
    let items: Vec<ListItem> = transcript_lines(
        &app.state.transcript,
        app.state.scroll,
        inner.width as usize,
    )
    .into_iter()
    .map(ListItem::new)
    .collect();
    let list = List::new(items).block(block);
    f.render_widget(list, area);
}

fn render_sidebar_app(
    f: &mut ratatui::Frame,
    area: ratatui::layout::Rect,
    app: &NtTuiApp,
) {
    let mut items: Vec<ListItem> = Vec::new();
    // 2026-10-05 接线 nt_term_viz（此前侧栏三行全是裸 format!，零原语）。
    //
    // 标签列宽取三行标签的**可见宽**最大值，再 `pad_to_visible` 补齐 ⇒ 值列自动对齐。
    // 不能用 `chars().count()` 或 `s.len()`：本仓中文为主，「融合」2 字符占 4 列，
    // 按字符数算会把值列推歪。与 entry/status.rs 2026-10-05 首版
    // 「每行补空格数不同」的坑同源，故此处按最长标签算一次，而非每行手算。
    const L_FUSE: &str = "融合";
    const L_DEMAND: &str = "内需";
    const L_POOL: &str = "池";
    let label_w = [L_FUSE, L_DEMAND, L_POOL]
        .iter()
        .map(|s| nt_term_viz::table::visible_width(s))
        .max()
        .unwrap_or(4);
    let lf = || nt_term_viz::table::pad_to_visible(L_FUSE, label_w, nt_term_viz::Align::Left);
    let ld = || nt_term_viz::table::pad_to_visible(L_DEMAND, label_w, nt_term_viz::Align::Left);
    let lp = || nt_term_viz::table::pad_to_visible(L_POOL, label_w, nt_term_viz::Align::Left);

    let fused = if app.state.fused_line.is_empty() {
        "（暂无）".to_string()
    } else {
        app.state.fused_line.clone()
    };
    items.push(ListItem::new(Line::from(format!("{}：{}", lf(), fused))));
    items.push(ListItem::new(Line::from(format!(
        "{}（{}）：",
        ld(),
        app.state.demands.len()
    ))));
    for d in &app.state.demands {
        items.push(ListItem::new(Line::from(vec![Span::styled(
            demand_row_text(d, app.state.show_details),
            demand_style(d.kind),
        )])));
    }
    items.push(ListItem::new(Line::from(format!(
        "{}：{} · {}",
        lp(),
        app.pinned_label(),
        app.state.pool_line
    ))));
    let list = List::new(items).block(
        Block::default()
            .borders(Borders::ALL)
            .title(" 内需/结论/池 "),
    );
    f.render_widget(list, area);
}

fn render_working(f: &mut ratatui::Frame, area: ratatui::layout::Rect, app: &NtTuiApp) {
    if app.active_tasks.is_empty() {
        let p = Paragraph::new(Line::from("")).block(
            Block::default()
                .borders(Borders::ALL)
                .title(" 工作中 ")
                .style(theme::active()),
        );
        f.render_widget(p, area);
        return;
    }

    // 并行度指示 + 各子任务状态
    let parallelism = app.active_tasks.len();
    let header = if parallelism > 1 {
        format!(" 并行×{parallelism} ")
    } else {
        " 工作中 ".to_string()
    };

    let mut lines: Vec<Line> = Vec::new();
    // bar 的归一基准 = 本批并行任务里最慢者（秒）。先算一次，供所有行共用。
    let slowest_s = app
        .active_tasks
        .iter()
        .map(|w| w.started.elapsed().as_secs_f64())
        .fold(0.0_f64, f64::max);
    for w in &app.active_tasks {
        let elapsed = w.started.elapsed().as_millis() as u64;
        let spin = spinner_frame(elapsed);
        // 2026-10-05 接线 nt_term_viz::bar_row + 补真实缺陷。
        //
        // 本文件 doc（`:18`）声称工作相含「已用时间」，但旧版 `elapsed` **只**喂
        // `spinner_frame`，一个绝对秒数都没显示 ⇒ 声明与实现不符。
        // 状态区的 sparkline 是**相对分布**（按 min/max 归一），也读不出绝对值。
        // `bar_row` 标签列自动对齐（手写补空格会重犯 status.rs 的错），
        // 条长按当前并行批里最长任务归一 ⇒ 一眼看出谁最慢。
        let elapsed_s = w.started.elapsed().as_secs_f64();
        let bar = nt_term_viz::bar_row(
            &w.subtask_id,
            elapsed_s,
            slowest_s.max(elapsed_s),
            8,
            10,
        );
        let tail: String = w
            .stream
            .chars()
            .rev()
            .take(80)
            .collect::<Vec<_>>()
            .into_iter()
            .rev()
            .collect();
        let tail = tail.replace('\n', " ");
        let status_icon = match &w.done_note {
            Some(s) => s.as_str(),
            None => "",
        };
        lines.push(Line::from(vec![
            Span::styled(
                format!(" {spin} "),
                theme::active(),
            ),
            Span::styled(
                format!("{} ", w.subtask_id),
                theme::meta(),
            ),
            Span::raw(format!("{} ", w.title)),
            Span::raw(format!("{} ", status_icon)),
            // 绝对耗时条（2026-10-05 接线 nt_term_viz::bar_row，见上方注释）。
            Span::styled(bar, theme::meta()),
            Span::raw(format!(" {:.1}s", elapsed_s)),
            Span::styled(tail, theme::dim()),
        ]));
    }

    let p = Paragraph::new(lines).block(
        Block::default()
            .borders(Borders::ALL)
            .title(header)
            .style(theme::active()),
    );
    f.render_widget(p, area);
}

fn render_input_app(
    f: &mut ratatui::Frame,
    area: ratatui::layout::Rect,
    app: &NtTuiApp,
) {
    let state = &app.state;
    let mut spans = vec![Span::raw("> ")];
    if state.input.is_empty() {
        spans.push(Span::styled(
            "<id>: 文字批准 · <id>! 文字驳回 · ok/no <id> · /命令 · 空回结束",
            theme::dim(),
        ));
    } else {
        let chars: Vec<char> = state.input.chars().collect();
        let pos = state.cursor.min(chars.len());
        let before: String = chars[..pos].iter().collect();
        let at = chars
            .get(pos)
            .map(|c| c.to_string())
            .unwrap_or_else(|| " ".to_string());
        let after: String = chars[pos + usize::from(chars.get(pos).is_some())..]
            .iter()
            .collect();
        spans.push(Span::raw(before));
        spans.push(Span::styled(
            at,
            theme::cursor(),
        ));
        spans.push(Span::raw(after));
    }
    let p = Paragraph::new(Line::from(spans)).block(
        Block::default()
            .borders(Borders::ALL)
            .title(format!(" 回复（已收集{}） ", state.collected.len())),
    );
    f.render_widget(p, area);
    let (row, col) = state.cursor_row_col();
    f.set_cursor_position((area.x + 2 + col as u16, area.y + 1 + row as u16));
}

fn render_status_app(
    f: &mut ratatui::Frame,
    area: ratatui::layout::Rect,
    app: &NtTuiApp,
    meter: &[MeterLine],
) {
    let active = app.active_count();
    let parallel_info = if active > 1 {
        format!(" · 并行×{active}")
    } else {
        String::new()
    };
    // 2026-10-05 接线 nt_term_viz::sparkline：并行各子任务的已用秒数分布。
    //
    // 数据来自真实 `WorkingView.started`（非假数据）；无并行任务时不画。
    // `sparkline` 内部按 max 归一（见 sparkline.rs），故只需传原始秒数。
    let elapsed_spark = if active > 1 {
        let now = Instant::now();
        let secs: Vec<f64> = app
            .active_tasks
            .iter()
            .map(|w| now.saturating_duration_since(w.started).as_secs_f64())
            .collect();
        format!(" {}", nt_term_viz::sparkline(&secs, 8))
    } else {
        String::new()
    };

    let p = Paragraph::new({
        let mut lines = vec![Line::from(format!(
            "{} · {}{}{}",
            app.state.status_line(),
            app.pinned_label(),
            parallel_info,
            elapsed_spark,
        ))];
        // 计量行：真实数据正常渲染，占位行 dim（行位保留，不伪造数字）。
        for ml in meter {
            if ml.live {
                lines.push(Line::from(ml.text.clone()));
            } else {
                lines.push(Line::from(Span::styled(ml.text.clone(), theme::dim())));
            }
        }
        lines
    })
    .style(theme::status());
    f.render_widget(p, area);
}

/// 帮助文案（纯函数；`render_help_app` 只做渲染，文案契约见
/// `test_help_covers_all_slash_variants`）。
/// 抽离原因与 `picker_window` 同：`ratatui::Frame` 不好构造，文案必须可单测
/// （codex#53839 类 UI 漂移：文案漏了，命令却活着）。
fn help_lines() -> [&'static str; 8] {
    [
        "键位（v2 事件驱动）：",
        "  Enter 提交 · 空回/Esc 结束本轮 · 工作中Esc=中断问答 · Ctrl+C/D 结束",
        "  ←/→/Home/End 光标 · Ctrl+J 换行 · Up/Down 历史/行移 · @名补全",
        "  Ctrl+S 暂存 · Ctrl+O 详情 · F2/Ctrl+B 侧栏 · Alt+Z 缩放 · Alt+P 选模型",
        "  Alt+L 命令板 · Ctrl+Q 退出 · /help /pool /model /quit /exit /clear /btw /skills /usage /img /gallery /vim",
        "  /btw 旁问只进实录 · /技能名 [补充] 技能注入回复 · /img <png> 预览卡 · /gallery 会话图廊（←/→ 切图）",
        "  /checkpoint 存检查点 · /resume 恢复（替换当前状态） · /usage 本轮用量（轮次/token/耗时） · /vim 开 vim 模式（Esc 归 NORMAL）",
        "  行首 `//` 为转义：`//help me` 按原文提交，不作命令",
    ]
}

fn render_help_app(f: &mut ratatui::Frame, area: ratatui::layout::Rect) {
    // 2026-10-05 教训：`dispatch_slash` 早把 `/exit` 当活别名，
    // 但 help 文案漏了 ⇒ 用户能猜到却无从查证。文案正文在 `help_lines`，
    // 本函数只做渲染（`Frame` 不好构造，契约由纯函数测试钉住）。
    let text: Vec<Line> = help_lines().iter().map(|s| Line::from(*s)).collect();
    let p = Paragraph::new(text)
        .block(Block::default().borders(Borders::ALL).title(" 帮助 "))
        .wrap(Wrap { trim: true });
    f.render_widget(p, area);
}

/// picker 可视窗：返回 `(offset, shown)`，保证 `sel` 必落在窗内。
///
/// 抽成纯函数是为了能单测（`render_picker_app` 本身要 ratatui::Frame，不好构造）。
/// 2026-10-05 引入 —— 此前 `.take(10)` 无视口偏移，候选 >10 时
/// 选中项不可见却仍会被 Enter 选中。
fn picker_window(total: usize, sel: usize, visible: usize) -> (usize, usize) {
    if visible == 0 || total == 0 {
        return (0, 0);
    }
    let offset = sel.min(total - 1).saturating_sub(visible - 1);
    let shown = total.saturating_sub(offset).min(visible);
    (offset, shown)
}

fn render_picker_app(
    f: &mut ratatui::Frame,
    area: ratatui::layout::Rect,
    app: &NtTuiApp,
) {
    let picker = match &app.state.picker {
        Some(p) => p,
        None => return,
    };
    let items_all = picker.items_scoped(&app.state.pool_models, &app.state.model_entries);
    let sel = picker.selected.min(items_all.len().saturating_sub(1));
    // 2026-10-05 修功能缺陷：候选 >10 时选中项**不可见但可被 Enter 选中**。
    //
    // 旧版 `.iter().enumerate().take(10)` 从下标 0 起取、无视口偏移，而
    // `apply_key_picker` 的 Down 会把 `selected` 推到 `items.len()-1`
    // ⇒ 选中第 11 项以后时屏幕上无任何高亮，Enter 却会选中看不见的那一项。
    // 修法：`offset` 让 `sel` 始终落在可视窗内（末项时窗口贴着底部），
    // 纯呈现层改动，不动 `NtPicker` 状态与按键状态机。
    const VISIBLE: usize = 10;
    let (offset, shown) = picker_window(items_all.len(), sel, VISIBLE);
    let show: Vec<ListItem> = items_all
        .iter()
        .enumerate()
        .skip(offset)
        .take(shown)
        .map(|(i, m)| {
            let marker = if i == sel { "▶ " } else { "  " };
            ListItem::new(Line::from(vec![
                Span::raw(marker),
                Span::styled(
                    m.clone(),
                    if i == sel {
                        theme::selected()
                    } else {
                        theme::normal()
                    },
                ),
            ]))
        })
        .collect();
    let w = area.width.saturating_sub(20).max(40);
    let h = (shown + 4)
        .min(area.height.saturating_sub(4).max(6) as usize)
        .max(6) as u16;
    let x = (area.width.saturating_sub(w)) / 2;
    let y = (area.height.saturating_sub(h)) / 2;
    let popup = ratatui::layout::Rect::new(x, y, w, h);
    f.render_widget(ratatui::widgets::Clear, popup);
    // 位置指示：>VISIBLE 时才显示，避免单屏时噪声。
    let pos = if items_all.len() > VISIBLE {
        format!(" · {}-{}", offset + 1, offset + shown)
    } else {
        String::new()
    };
    // E10：有 tabs 时标题带 provider 行（与 dialogue 渲染同律，即时可见）。
    let tabs_part = if picker.providers.is_empty() {
        String::new()
    } else {
        let tabs: Vec<String> = picker
            .providers
            .iter()
            .enumerate()
            .map(|(i, p)| {
                if i == picker.provider_idx {
                    format!("[{p}]")
                } else {
                    p.clone()
                }
            })
            .collect();
        format!(" · Tab切 {}", tabs.join(" "))
    };
    let list = List::new(show).block(Block::default().borders(Borders::ALL).title(format!(
        " 模型（{}）{pos}{tabs_part} · 输入过滤 · Enter定点 · Esc关闭 ",
        picker.filter
    )));
    f.render_widget(list, popup);
}

#[cfg(test)]
mod tests {
    use super::*;
    use nt_neocode_rules::CHAT_MIN_COLS;

    #[test]
    fn test_dispatch_slash() {
        assert_eq!(dispatch_slash("/help"), NtSlash::Help);
        assert_eq!(dispatch_slash("/pool  "), NtSlash::Pool);
        assert_eq!(dispatch_slash("/model x"), NtSlash::Model);
        assert_eq!(dispatch_slash("/quit"), NtSlash::Quit);
        assert_eq!(dispatch_slash("/exit"), NtSlash::Quit);
        assert_eq!(dispatch_slash("/clear"), NtSlash::Clear);
        // E7：/btw 识别；/btwfoo 不得误判（前缀碰撞）
        assert_eq!(dispatch_slash("/btw 旁问什么"), NtSlash::Btw);
        assert_eq!(dispatch_slash("/btw"), NtSlash::Btw);
        assert_eq!(dispatch_slash("/checkpoint"), NtSlash::Checkpoint);
        assert_eq!(dispatch_slash("/resume"), NtSlash::Resume);
        assert_eq!(dispatch_slash("/usage"), NtSlash::Usage, "/usage 用量命令");
        assert_eq!(dispatch_slash("/usage now"), NtSlash::Usage);
        assert_eq!(dispatch_slash("/img a.png"), NtSlash::Img, "I4 预览命令");
        assert_eq!(dispatch_slash("/img"), NtSlash::Img);
        assert_eq!(
            dispatch_slash("/gallery"),
            NtSlash::Gallery,
            "I6 画廊命令"
        );
        assert_eq!(dispatch_slash("/btwfoo"), NtSlash::Unknown);
        assert_eq!(dispatch_slash("/nope"), NtSlash::Unknown);
        assert_eq!(dispatch_slash("plain"), NtSlash::Unknown);
        assert_eq!(dispatch_slash(""), NtSlash::Unknown);
    }

    #[test]
    fn test_usage_summary_empty_and_seeded() {
        // 空态：未跑完任何 run 时如实说，不编零。
        assert_eq!(usage_summary(None, 8), "usage: no completed run yet");
        let u = NtUsageSnapshot {
            rounds: 2,
            prompts: 5,
            tokens_in: 123,
            tokens_out: 45,
            duration_ms: 678,
        };
        let line = usage_summary(Some(&u), 8);
        assert!(line.contains("rounds=2/max=8"), "{line}");
        assert!(line.contains("tokens_in=123"), "{line}");
        assert!(line.contains("tokens_out=45"), "{line}");
        assert!(line.contains("prompts=5"), "{line}");
        assert!(line.contains("duration_ms=678ms"), "{line}");
        // 未注入预算帽（单测/旧调用方）时省略 max，不显示 0。
        assert!(!usage_summary(Some(&u), 0).contains("max="));
    }

    #[test]
    fn test_slash_usage_renders_latest_run() {
        // `/usage` 接线：app_slash 读 app.usage（不依赖终端）。
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![]).with_max_rounds(8);
        app.state.input = "/usage".to_string();
        assert!(!app_slash(&mut app));
        let first = app.state.transcript.last().cloned().unwrap_or_default();
        assert_eq!(first, "usage: no completed run yet");
        app.usage = Some(NtUsageSnapshot {
            rounds: 3,
            prompts: 4,
            tokens_in: 100,
            tokens_out: 20,
            duration_ms: 1500,
        });
        app.state.input = "/usage".to_string();
        assert!(!app_slash(&mut app));
        let last = app.state.transcript.last().cloned().unwrap_or_default();
        assert!(last.contains("rounds=3/max=8"), "{last}");
        assert!(last.contains("tokens_in=100"), "{last}");
    }

    #[test]
    fn test_help_covers_all_slash_variants() {
        // codex#53839 类 UI 漂移：命令活着，文案漏了。`NtSlash` 每个真实变体
        // 必须在 help 出现；`Unknown` 不是命令，明确豁免。行数钉死：加行改文案
        // 必须同步改本测试（有意识更新，而非静默漂移）。
        let text = help_lines().join("\n");
        for token in ["/help", "/pool", "/model", "/quit", "/exit", "/clear", "/btw", "//", "/checkpoint", "/resume", "/skills", "/usage", "/img", "/gallery", "/vim"] {
            assert!(text.contains(token), "help 漏了 {token}");
        }
        assert_eq!(help_lines().len(), 8);
    }

    #[test]
    fn test_slash_commands_table_sync() {
        // T5：命令表与 dispatch_slash 实现同步（漏一即红）。
        assert_eq!(dispatch_slash("/skills"), NtSlash::Skills);
        assert_eq!(dispatch_slash("/usage"), NtSlash::Usage);
        for c in SLASH_COMMANDS {
            assert_ne!(
                dispatch_slash(c),
                NtSlash::Unknown,
                "表含 {c} 但 dispatch 未实现"
            );
        }
    }

    #[test]
    fn test_skill_gesture_excludes_command_table() {
        // 手势判定边界：命令表成员一律非手势；非法形非手势（规则单主）。
        for c in SLASH_COMMANDS {
            assert!(
                !nt_neocode_rules::is_skill_gesture(c, SLASH_COMMANDS),
                "{c} 不应是手势"
            );
        }
        assert!(nt_neocode_rules::is_skill_gesture(
            "/demo 补充",
            SLASH_COMMANDS
        ));
        assert!(nt_neocode_rules::is_skill_gesture("/a-b_c", SLASH_COMMANDS));
        assert!(!nt_neocode_rules::is_skill_gesture("/", SLASH_COMMANDS));
        assert!(!nt_neocode_rules::is_skill_gesture("/demo!", SLASH_COMMANDS));
        assert!(!nt_neocode_rules::is_skill_gesture("demo", SLASH_COMMANDS));
    }

    #[test]
    fn test_slash_vim_opens_gate_in_v2() {
        // L9-A 接线证明：v2 `/vim` 路由开门（此前 v2 结构性不可达，
        // audit P1-2「/vim 全键可达」不成立）。摘掉 `NtSlash::Vim` 臂
        //（落 Unknown）即红（门不开＋「未知命令」提示）。
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![]);
        let (rep_tx, _rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let cancel = Arc::new(AtomicBool::new(false));
        app.state.input = "/vim".to_string();
        let quit = app_key(
            &mut app,
            &rep_tx,
            &cancel,
            KeyCode::Enter,
            KeyModifiers::empty(),
            0,
        );
        assert!(!quit);
        assert!(app.state.vim.is_some(), "/vim 必须开门（v2 路由）");
        assert!(
            app.state.status_line().contains("VIM:INSERT"),
            "INSERT 徽，got: {}",
            app.state.status_line()
        );
        assert!(
            app.state.transcript.iter().all(|l| !l.contains("未知命令")),
            "不得落 Unknown 臂"
        );
    }

    #[test]
    fn test_slash_vim_keys_reach_machine_and_close_writes_back() {
        // L9-A 行为级：开门后按键真进 vim 机（打字→Esc→h/x 删字），
        // 缓冲内打 `/vim`＋Enter 关＝回写缓冲内容（与 v1 门同构语义）。
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![]);
        let (rep_tx, _rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let cancel = Arc::new(AtomicBool::new(false));
        let key = |app: &mut NtTuiApp, code: KeyCode| {
            app_key(app, &rep_tx, &cancel, code, KeyModifiers::empty(), 0)
        };
        app.state.input = "/vim".to_string();
        key(&mut app, KeyCode::Enter);
        assert!(app.state.vim.is_some());
        for c in ['a', 'b', 'c'] {
            key(&mut app, KeyCode::Char(c));
        }
        assert_eq!(app.state.input, "abc", "INSERT 打字回写");
        key(&mut app, KeyCode::Esc);
        assert!(app.state.status_line().contains("VIM:NORMAL"));
        key(&mut app, KeyCode::Char('h'));
        key(&mut app, KeyCode::Char('x'));
        assert_eq!(app.state.input, "ac", "NORMAL h/x 删字（机可达）");
        // 关：dd 清缓冲 → i 回 INSERT → 打 `/vim` → Enter（v2 路由→toggle 关）
        key(&mut app, KeyCode::Char('d'));
        key(&mut app, KeyCode::Char('d'));
        assert_eq!(app.state.input, "", "dd 清稿");
        key(&mut app, KeyCode::Char('i'));
        for c in ['/', 'v', 'i', 'm'] {
            key(&mut app, KeyCode::Char(c));
        }
        key(&mut app, KeyCode::Enter);
        assert!(app.state.vim.is_none(), "/vim 关（v2 路由）");
        assert_eq!(app.state.input, "/vim", "关＝回写缓冲内容");
    }

    /// T5 测试夹具：造一个可注入 brief（真文件在临时目录；测试自清）。
    fn t5_brief(dir: &std::path::Path, name: &str, body: &str) -> NtSkillBrief {
        let d = dir.join(name);
        std::fs::create_dir_all(&d).expect("mkdir");
        let path = d.join("SKILL.md");
        std::fs::write(&path, body).expect("write");
        NtSkillBrief {
            name: name.to_string(),
            description: "演示技能".to_string(),
            path,
            scope: Some("project".to_string()),
        }
    }

    #[test]
    fn test_tui_app_keymap_feed_dispatches_typed_map() {
        // B-4 主 TUI 注入缝：`.with_keymap` 进 state；派发经 apply_key 查表。
        // 探针：清空 `with_keymap` 臂体 ⇒ 本条红。
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![]).with_keymap({
            let mut m = Keymap::defaults();
            m.remap("ctrl+y", nt_neocode_rules::Action::Details)
                .expect("remap");
            m
        });
        assert_eq!(
            app.state.keymap.lookup("ctrl+y"),
            Some(nt_neocode_rules::Action::Details),
            "with_keymap 应把表注入 state"
        );
        apply_key(&mut app.state, KeyCode::Char('y'), KeyModifiers::CONTROL);
        assert!(app.state.show_details, "注入的表应经 apply_key 生效");
    }

    /// P0-1 v2 测试助手：UserPromptSubmit deny 型 hook（/bin/echo 吐裁决行）。
    #[cfg(unix)]
    fn deny_spec(reason: &str) -> nt_neocode_rules::HookHandlerSpec {
        nt_neocode_rules::HookHandlerSpec {
            event: nt_neocode_rules::HookEvent::UserPromptSubmit,
            matcher: "*".to_string(),
            if_rule: None,
            delivery: nt_neocode_rules::HookDelivery::Command(vec![
                "/bin/echo".to_string(),
                format!("{{\"decision\":\"deny\",\"reason\":\"{reason}\"}}"),
            ]),
            timeout_ms: Some(5000),
            async_mode: nt_neocode_rules::AsyncMode::Sync,
        }
    }

    #[test]
    #[cfg(unix)]
    fn hook_user_prompt_submit_deny_blocks_and_restores() {
        // D8.8-6：deny 阻断发送＋输入复原（删阻断 ⇒ 本测红——rep_rx 收到呈递）。
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let (rep_tx, rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![])
            .with_hooks(vec![deny_spec("no-way")], false);
        app.state.collected = vec!["危险指令".to_string()];
        let consumed = app.finish_input(&rep_tx);
        assert!(consumed, "deny＝已消费（不发送）");
        assert!(rep_rx.try_recv().is_err(), "deny 不得发送");
        assert_eq!(
            app.state.collected,
            vec!["危险指令".to_string()],
            "输入复原（可改重提）"
        );
        assert!(
            app.state.transcript.iter().any(|l| l.contains("no-way")),
            "拒绝原因须留痕：{:?}",
            app.state.transcript
        );
    }

    #[test]
    #[cfg(unix)]
    fn hook_user_prompt_submit_allow_passes_through() {
        // 对照臂：非 deny 正常发送（门只拦 deny，不拦 allow／silent）。
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let (rep_tx, rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let allow = nt_neocode_rules::HookHandlerSpec {
            event: nt_neocode_rules::HookEvent::UserPromptSubmit,
            matcher: "*".to_string(),
            if_rule: None,
            delivery: nt_neocode_rules::HookDelivery::Command(vec![
                "/bin/echo".to_string(),
                r#"{"decision":"allow"}"#.to_string(),
            ]),
            timeout_ms: Some(5000),
            async_mode: nt_neocode_rules::AsyncMode::Sync,
        };
        let mut app =
            NtTuiApp::new("g".to_string(), pool, vec![], vec![]).with_hooks(vec![allow], false);
        app.state.collected = vec!["正常指令".to_string()];
        app.finish_input(&rep_tx);
        assert!(rep_rx.try_recv().is_ok(), "allow 须正常发送");
        assert!(app.state.collected.is_empty(), "已消费输入");
    }

    #[test]
    #[cfg(unix)]
    fn hook_session_and_stop_points_fire() {
        // D8.8-7：发射点（摘任一发射 ⇒ 对应标记文件不出现而红）。
        let dir = std::env::temp_dir().join(format!("nt_tui_hook_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mark = |n: &str| dir.join(format!("{n}.txt"));
        let touch = |event: nt_neocode_rules::HookEvent, file: &std::path::Path| {
            nt_neocode_rules::HookHandlerSpec {
                event,
                matcher: "*".to_string(),
                if_rule: None,
                delivery: nt_neocode_rules::HookDelivery::Command(vec![
                    "/bin/sh".to_string(),
                    "-c".to_string(),
                    format!("printf fired >> {}", file.display()),
                ]),
                timeout_ms: Some(5000),
                async_mode: nt_neocode_rules::AsyncMode::Sync,
            }
        };
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![]).with_hooks(
            vec![
                touch(nt_neocode_rules::HookEvent::SessionStart, &mark("start")),
                touch(nt_neocode_rules::HookEvent::Stop, &mark("stop")),
                touch(nt_neocode_rules::HookEvent::SessionEnd, &mark("end")),
            ],
            false,
        );
        app.fire_session_start();
        assert!(mark("start").is_file(), "SessionStart 须发射");
        app.on_event(UiEvent::Demands {
            window: "w".to_string(),
            demands: vec![],
        });
        assert!(mark("stop").is_file(), "Stop 须在 Demands 消费点发射");
        let end_lines = app.fire_session_end();
        assert!(mark("end").is_file(), "SessionEnd 须发射");
        assert!(!end_lines.is_empty(), "SessionEnd 行返回（落屏归调用方）");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_app_slash_skill_injects_content() {
        // T5 探针②：摘 rep_tx.send ⇒ 通道空 ⇒ 本测试红。
        let base = std::env::temp_dir().join(format!("nt_t5_tui_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let brief = t5_brief(&base, "demo", "SKILL-DEMO-正文");
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app =
            NtTuiApp::new("g".to_string(), pool, vec![], vec![]).with_skills(vec![brief]);
        app.state.input = "/demo 追加要求".to_string();
        let (rep_tx, rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let cancel = Arc::new(AtomicBool::new(false));
        let quit = app_key(
            &mut app,
            &rep_tx,
            &cancel,
            KeyCode::Enter,
            KeyModifiers::empty(),
            0,
        );
        assert!(!quit);
        let batch = rep_rx.try_recv().expect("注入回复已送达通道");
        assert_eq!(batch.len(), 1);
        assert_eq!(batch[0].demand_id, None);
        assert!(batch[0].approved);
        assert!(
            batch[0].text.contains("SKILL-DEMO-正文"),
            "技能正文在注入文本内"
        );
        assert!(batch[0].text.contains("追加要求"), "补充在注入文本内");
        assert!(app.state.input.is_empty(), "手势已消费输入");
        assert!(
            app.state.transcript.iter().any(|l| l.contains("已注入技能")),
            "实录报事实"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn test_app_slash_skill_miss_hints_without_send() {
        // 未命中：提示 + 通道零发送；不得落成「未知命令」。
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![]);
        app.state.input = "/nosuch".to_string();
        let (rep_tx, rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let cancel = Arc::new(AtomicBool::new(false));
        let _ = app_key(
            &mut app,
            &rep_tx,
            &cancel,
            KeyCode::Enter,
            KeyModifiers::empty(),
            0,
        );
        assert!(rep_rx.try_recv().is_err(), "未命中不发送");
        assert!(app.state.transcript.iter().any(|l| l.contains("未找到技能")));
        assert!(!app.state.transcript.iter().any(|l| l.contains("未知命令")));
    }

    #[test]
    fn test_app_slash_skill_normalized_match() {
        // 归一：brief "De Mo" ← `/demo` 命中（rules 归一名单主）。
        let base = std::env::temp_dir().join(format!("nt_t5_norm_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let brief = t5_brief(&base, "De Mo", "归一正文");
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app =
            NtTuiApp::new("g".to_string(), pool, vec![], vec![]).with_skills(vec![brief]);
        app.state.input = "/demo".to_string();
        let (rep_tx, rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let cancel = Arc::new(AtomicBool::new(false));
        let _ = app_key(
            &mut app,
            &rep_tx,
            &cancel,
            KeyCode::Enter,
            KeyModifiers::empty(),
            0,
        );
        let batch = rep_rx.try_recv().expect("归一命中");
        assert!(batch[0].text.contains("归一正文"));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn test_skills_menu_lines() {
        // 空菜单＝引导行；非空＝头＋逐条（含 scope 标签）。
        let empty = skills_menu_lines(&[]);
        assert_eq!(empty.len(), 1);
        assert!(empty[0].contains("未发现技能"));
        let briefs = vec![NtSkillBrief {
            name: "demo".to_string(),
            description: "演示技能".to_string(),
            path: std::path::PathBuf::from("/nonexistent/SKILL.md"),
            scope: Some("personal".to_string()),
        }];
        let lines = skills_menu_lines(&briefs);
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("可用技能（1）"));
        assert!(lines[1].contains("/demo"));
        assert!(lines[1].contains("演示技能"));
        assert!(lines[1].contains("personal"));
    }

    #[test]
    fn test_app_slash_skills_lists_menu() {
        let base = std::env::temp_dir().join(format!("nt_t5_menu_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let brief = t5_brief(&base, "demo", "x");
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app =
            NtTuiApp::new("g".to_string(), pool, vec![], vec![]).with_skills(vec![brief]);
        app.state.input = "/skills".to_string();
        let (rep_tx, rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let cancel = Arc::new(AtomicBool::new(false));
        let _ = app_key(
            &mut app,
            &rep_tx,
            &cancel,
            KeyCode::Enter,
            KeyModifiers::empty(),
            0,
        );
        assert!(rep_rx.try_recv().is_err(), "清单不注入");
        assert!(app.state.transcript.iter().any(|l| l.contains("可用技能")));
        assert!(app.state.transcript.iter().any(|l| l.contains("/demo")));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn test_app_slash_known_command_still_works() {
        // 回归：命令表成员走既有臂（/help ⇒ show_help；零注入）。
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![]);
        app.state.input = "/help".to_string();
        let (rep_tx, rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let cancel = Arc::new(AtomicBool::new(false));
        let _ = app_key(
            &mut app,
            &rep_tx,
            &cancel,
            KeyCode::Enter,
            KeyModifiers::empty(),
            0,
        );
        assert!(app.state.show_help, "既有臂零变更");
        assert!(rep_rx.try_recv().is_err());
    }

    #[test]
    fn test_picker_window_keeps_selection_visible() {
        // 回归锁：候选 >visible 时，选中项必须落在可视窗内。
        // 旧实现（无 offset）会让 sel=12 不可见，但 Enter 仍选中它。
        const V: usize = 10;
        // 单屏：无需偏移
        assert_eq!(picker_window(5, 3, V), (0, 5));
        // 恰好满窗
        assert_eq!(picker_window(10, 9, V), (0, 10));
        // 缺陷场景：选第 12 项（0-based），窗口须右移到把它纳入
        let (off, shown) = picker_window(25, 12, V);
        assert!(off > 0, "选中项越过窗口末位时必须偏移");
        assert!(12 >= off && 12 < off + shown, "选中项必须落在 [off, off+shown)");
        // 末项：窗口贴底
        let (off, shown) = picker_window(25, 24, V);
        assert!(24 >= off && 24 < off + shown, "末项也必须可见");
        assert_eq!(off + shown, 25);
        // 边界：空/零窗不得 panic（生产代码禁 panic）
        assert_eq!(picker_window(0, 0, V), (0, 0));
        assert_eq!(picker_window(5, 0, 0), (0, 0));
    }

    #[test]
    fn test_spinner_cycles() {
        let a = spinner_frame(0);
        let b = spinner_frame(120);
        assert_ne!(a, b);
        assert_eq!(spinner_frame(0), spinner_frame(8 * 120));
    }

    #[test]
    fn test_channel_human_roundtrip() {
        let (ev_tx, ev_rx) = mpsc::channel::<UiEvent>();
        let (rep_tx, rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let human = NtChannelHuman::new(ev_tx, rep_rx);
        let handle = std::thread::spawn(move || {
            human.prompt(
                "目标：G",
                &[NtDemand {
                    id: "d1".to_string(),
                    kind: crate::l1_action::nt_action_facade::NtDemandKind::ReviewFusion,
                    text: "复核".to_string(),
                }],
            )
        });
        // UI 侧：收到需求单 → 回一条批准
        let ev = ev_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        match ev {
            UiEvent::Demands { demands, .. } => assert_eq!(demands.len(), 1),
            _ => panic!("expected Demands"),
        }
        rep_tx
            .send(vec![NtHumanReply {
                demand_id: Some("d1".to_string()),
                text: String::new(),
                approved: true,
            }])
            .unwrap();
        let replies = handle.join().unwrap();
        assert_eq!(replies.len(), 1);
        assert!(replies[0].approved);
    }

    #[test]
    fn test_channel_human_dead_ui_returns_empty() {
        let (ev_tx, _ev_rx) = mpsc::channel::<UiEvent>();
        drop(_ev_rx);
        let (_rep_tx, rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let human = NtChannelHuman::new(ev_tx, rep_rx);
        // UI 端已丢：prompt 不阻塞，直接空（Stalled 语义）
        assert!(human.prompt("w", &[]).is_empty());
    }

    #[test]
    fn test_demand_to_action_maps_all_kinds() {
        // R1 纯映射层：7 种内需全进 Other，工具名带 kind 标签，原文进 args。
        let kinds = [
            NtDemandKind::ReviewFusion,
            NtDemandKind::RecheckLowConf,
            NtDemandKind::RecheckMinority,
            NtDemandKind::Adjudicate,
            NtDemandKind::RetryFailed,
            NtDemandKind::ConfirmSkipped,
            NtDemandKind::Other,
        ];
        for k in kinds {
            let d = NtDemand {
                id: "d".to_string(),
                kind: k,
                text: "看一眼".to_string(),
            };
            match demand_to_action(&d) {
                nt_approval::ActionType::Other { tool, args } => {
                    assert!(tool.starts_with("demand:"), "{tool}");
                    assert_eq!(args, "看一眼");
                }
                _ => panic!("内需必须映射为 Other"),
            }
        }
    }

    #[test]
    fn test_prompt_records_ledger_decisions() {
        // R1 接线证明：人批复 deny 必须同步进 L6 账本（marker 跨测隔离）。
        let (ev_tx, ev_rx) = mpsc::channel::<UiEvent>();
        let (rep_tx, rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let human = NtChannelHuman::new(ev_tx, rep_rx);
        let marker = format!("ledger-probe-{}", std::process::id());
        let demands = vec![NtDemand {
            id: "dd-1".to_string(),
            kind: NtDemandKind::Adjudicate,
            text: marker.clone(),
        }];
        let handle = std::thread::spawn(move || human.prompt("目标：G", &demands));
        let ev = ev_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        assert!(matches!(ev, UiEvent::Demands { .. }));
        rep_tx
            .send(vec![NtHumanReply {
                demand_id: Some("dd-1".to_string()),
                text: String::new(),
                approved: false,
            }])
            .unwrap();
        let replies = handle.join().unwrap();
        assert_eq!(replies.len(), 1);
        let found = nt_approval::global_approval()
            .lock()
            .unwrap()
            .decisions()
            .iter()
            .any(|e| {
                e.decision == nt_approval::ApprovalDecision::Denied
                    && e.description.contains(&marker)
            });
        assert!(found, "deny 必须进 L6 账本");
    }

    #[test]
    fn test_record_ledger_replies_uses_isolated_engine() {
        // P1 缝：记账逻辑不再依赖全局引擎（全局审计污染曾是埋雷向量）。
        let mut engine =
            nt_approval::ApprovalEngine::new(nt_approval::ApprovalMode::Suggest);
        let pa = engine.submit(nt_approval::ActionType::Other {
            tool: "demand:adjudicate".to_string(),
            args: "看一眼".to_string(),
        });
        let submitted = vec![("dd-9".to_string(), pa.id.clone())];
        let replies = vec![NtHumanReply {
            demand_id: Some("dd-9".to_string()),
            text: String::new(),
            approved: true,
        }];
        record_ledger_replies(&mut engine, &submitted, &replies);
        assert_eq!(
            engine.decision_for(&pa.id),
            Some(nt_approval::ApprovalDecision::Approved)
        );
        // 未知 demand_id 的回复静默跳过（不断轮、不记账）。
        let stray = vec![NtHumanReply {
            demand_id: Some("ghost".to_string()),
            text: String::new(),
            approved: true,
        }];
        record_ledger_replies(&mut engine, &submitted, &stray);
        assert_eq!(engine.pending_count(), 0);
    }

    #[test]
    fn test_sink_forwards_and_cancel() {
        let (tx, rx) = mpsc::channel::<UiEvent>();
        let cancel = Arc::new(AtomicBool::new(false));
        let sink = NtUiSink::new(tx, cancel.clone());
        sink.on_subtask_start("st-1", "标题");
        sink.on_answer_chunk("st-1", "abc");
        sink.on_subtask_done("st-1", true);
        assert!(!sink.cancelled());
        cancel.store(true, Ordering::SeqCst);
        assert!(sink.cancelled());
        let mut kinds = Vec::new();
        for _ in 0..3 {
            match rx.recv_timeout(Duration::from_secs(2)).unwrap() {
                UiEvent::SubtaskStart { .. } => kinds.push("start"),
                UiEvent::Chunk { .. } => kinds.push("chunk"),
                UiEvent::SubtaskDone { .. } => kinds.push("done"),
                _ => kinds.push("other"),
            }
        }
        assert_eq!(kinds, vec!["start", "chunk", "done"]);
    }

    #[test]
    fn test_repaint_zero_delay_sets_outstanding() {
        let mut s = NtRepaintScheduler::new();
        s.begin_pass();
        s.begin_pass();
        assert!(!s.has_requested_repaint());
        s.request_repaint(NtRepaintCause::with_reason("chunk"));
        assert!(s.has_requested_repaint());
        assert_eq!(s.cause_count(), 1);
        s.begin_pass();
        assert_eq!(s.prev_causes().len(), 1);
        assert_eq!(s.prev_causes()[0].reason, "chunk");
    }

    #[test]
    fn test_repaint_delayed_does_not_set_outstanding() {
        let mut s = NtRepaintScheduler::new();
        s.begin_pass();
        s.begin_pass();
        assert!(!s.has_requested_repaint());
        s.request_repaint_after(Duration::from_millis(500), NtRepaintCause::with_reason("tip"));
        assert!(s.has_requested_repaint());
        assert_eq!(s.pending_delay(), Duration::from_millis(500));
        // 非 ZERO 不置 outstanding：begin_pass 后 delay 回 MAX 即空闲。
        s.begin_pass();
        s.begin_pass();
        assert!(!s.has_requested_repaint());
    }

    #[test]
    fn test_repaint_cause_carries_caller() {
        let c = NtRepaintCause::with_reason("x");
        assert!(!c.file.is_empty());
        assert!(c.line > 0);
        assert_eq!(c.reason, "x");
    }

    #[test]
    fn test_app_on_event_records_repaint_cause() {
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![]);
        app.repaint.begin_pass();
        app.repaint.begin_pass();
        assert!(!app.repaint_pending());
        app.on_event(UiEvent::Chunk {
            id: "s".to_string(),
            delta: "d".to_string(),
        });
        assert!(app.repaint_pending());
        let causes = app.take_repaint_causes();
        assert_eq!(causes.len(), 1);
        assert_eq!(causes[0].reason, "chunk");
    }

    /// F6 接线证明：实录 md 投影（围栏线 dim / 围栏内代码行 meta /
    /// 行内码 meta）。把 `transcript_lines` 换回裸 `Line::from(l.clone())` 即红。
    #[test]
    fn test_transcript_lines_md_shapes() {
        let t: Vec<String> = vec![
            "开场".to_string(),
            "```rust".to_string(),
            "let x = 1;".to_string(),
            "```".to_string(),
            "含 `code` 的散文".to_string(),
        ];
        let lines = transcript_lines(&t, 0, 80);
        assert_eq!(lines.len(), 5);
        assert_eq!(lines[0].spans[0].style, theme::normal());
        assert_eq!(lines[1].spans[0].style, theme::dim()); // 开栏线
        assert_eq!(lines[2].spans[0].style, theme::meta()); // 围栏内代码正身
        assert_eq!(lines[3].spans[0].style, theme::dim()); // 收栏线
        // 行内码切成 Text/Code/Text 三段，Code 段 meta。
        assert_eq!(lines[4].spans.len(), 3);
        assert_eq!(lines[4].spans[1].content.as_ref(), "code");
        assert_eq!(lines[4].spans[1].style, theme::meta());
    }

    /// 探针靶：围栏态必须从第 0 行全量推进。把 `transcript_lines` 的
    /// feed 改成只喂可见段（`.skip(scroll)`）本测必红：可见的 "b" 会按
    /// 散文渲染（normal）而非代码（meta）。
    #[test]
    fn test_transcript_lines_fence_state_spans_skipped_prefix() {
        let t: Vec<String> = vec!["```".to_string(), "a".to_string(), "b".to_string()];
        let lines = transcript_lines(&t, 2, 80);
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].spans[0].style, theme::meta());
    }

    fn flat_text(lines: &[Line<'static>]) -> String {
        lines
            .iter()
            .map(|l| l.spans.iter().map(|s| s.content.as_ref()).collect::<String>())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// F7 接线证明：mermaid 围栏真渲染（ASCII 图上屏、源语法被替换）。
    /// 把 `fenced_block_lines` 的 Mermaid 臂摘成恒 `None` 即红（回退原文，无图）。
    #[test]
    fn test_mermaid_fence_renders_ascii_replacing_source() {
        let t: Vec<String> = vec![
            "前".to_string(),
            "```mermaid".to_string(),
            "flowchart TD".to_string(),
            "A[开始] --> B{判断}".to_string(),
            "B -->|是| C(结束)".to_string(),
            "```".to_string(),
            "后".to_string(),
        ];
        let lines = transcript_lines(&t, 0, 80);
        let text = flat_text(&lines);
        assert!(text.contains("```mermaid"), "开栏行保留：{text}");
        assert!(!text.contains("flowchart TD"), "源语法被替换：{text}");
        assert!(
            text.contains("开始") && text.contains("判断") && text.contains("结束"),
            "节点标签上屏：{text}"
        );
        assert!(text.contains('▶'), "边行上屏：{text}");
        // 样式形状：开栏 dim、图行 meta、收栏 dim（收栏后还有「后」行）。
        assert_eq!(lines[1].spans[0].style, theme::dim());
        assert_eq!(lines[2].spans[0].style, theme::meta());
        assert_eq!(lines[lines.len() - 2].spans[0].style, theme::dim());
    }

    /// F7 回退证明：不可解析 mermaid ⇒ 原文回退（不吞行、不上假图）。
    /// 把 `parse_mermaid` 的头部/形态校验放开（如头行不校验）即红
    /// ——`sequenceDiagram` 会被当裸节点画出假图。
    #[test]
    fn test_mermaid_fence_fallback_keeps_raw() {
        let t: Vec<String> = vec![
            "```mermaid".to_string(),
            "sequenceDiagram".to_string(),
            "A->>B: hi".to_string(),
            "```".to_string(),
        ];
        let lines = transcript_lines(&t, 0, 80);
        let text = flat_text(&lines);
        assert!(text.contains("sequenceDiagram"), "原文保留：{text}");
        assert!(text.contains("A->>B: hi"), "原文保留：{text}");
        assert!(!text.contains('▶'), "不得上假图：{text}");
        assert_eq!(lines.len(), 4);
    }

    /// F7 滚动锚：块挂开栏行索引 —— scroll 含开栏则整块保留，越过即原子跳过；
    /// 未闭合围栏 flush 原文（不替换、不吞行）。
    #[test]
    fn test_mermaid_fence_scroll_anchor_and_unclosed_flush() {
        let t: Vec<String> = vec![
            "前".to_string(),
            "```mermaid".to_string(),
            "flowchart TD".to_string(),
            "A --> B".to_string(),
            "```".to_string(),
        ];
        let text = flat_text(&transcript_lines(&t, 1, 80));
        assert!(text.contains('▶'), "scroll=1（含开栏）→ 图保留：{text}");
        let text = flat_text(&transcript_lines(&t, 2, 80));
        assert!(
            !text.contains('▶') && !text.contains("flowchart"),
            "scroll 越过开栏 → 整块跳过：{text}"
        );
        let t2: Vec<String> = vec![
            "```mermaid".to_string(),
            "flowchart TD".to_string(),
            "A --> B".to_string(),
        ];
        let text2 = flat_text(&transcript_lines(&t2, 0, 80));
        assert!(text2.contains("flowchart TD"), "未闭合 flush 原文：{text2}");
    }

    /// F8 接线证明：latex 围栏真渲染（Unicode 转换文上屏、源语法被替换）。
    /// 把 `fenced_block_lines` 的 `FenceKind::Latex` 臂摘成恒 `None` 即红
    /// （回退原文，无转换）。
    #[test]
    fn test_latex_fence_renders_unicode_text() {
        let t: Vec<String> = vec![
            "前".to_string(),
            "```latex".to_string(),
            "\\alpha^2 + \\beta_i = \\gamma".to_string(),
            "```".to_string(),
            "后".to_string(),
        ];
        let lines = transcript_lines(&t, 0, 80);
        let text = flat_text(&lines);
        assert!(text.contains("```latex"), "开栏行保留：{text}");
        assert!(text.contains("α² + βᵢ = γ"), "转换文上屏：{text}");
        assert!(!text.contains("\\alpha"), "源语法被替换：{text}");
        // 样式形状：开栏 dim、转换行 meta、收栏 dim。
        assert_eq!(lines[1].spans[0].style, theme::dim());
        assert_eq!(lines[2].spans[0].style, theme::meta());
        assert_eq!(lines[3].spans[0].style, theme::dim());
    }

    /// F8 回退证明：子集外 latex ⇒ 原文回退（不吞行、不谎画）。
    /// 放开扫描器的未知命令拦截（如未知命令原样吐回）即红。
    #[test]
    fn test_latex_fence_fallback_keeps_raw() {
        let t: Vec<String> = vec![
            "```latex".to_string(),
            "\\begin{align}x\\end{align}".to_string(),
            "```".to_string(),
        ];
        let lines = transcript_lines(&t, 0, 80);
        let text = flat_text(&lines);
        assert!(text.contains("\\begin{align}"), "原文保留：{text}");
        assert_eq!(lines.len(), 3, "不吞行：{text}");
    }

    /// F8 滚动锚（latex 分支）：块挂开栏行索引 —— scroll 含开栏则整块保留，
    /// 越过即原子跳过；未闭合围栏 flush 原文（不转换、不吞行）。
    #[test]
    fn test_latex_fence_scroll_anchor_and_unclosed_flush() {
        let t: Vec<String> = vec![
            "前".to_string(),
            "```latex".to_string(),
            "x^2".to_string(),
            "```".to_string(),
        ];
        let text = flat_text(&transcript_lines(&t, 1, 80));
        assert!(text.contains("x²"), "scroll=1（含开栏）→ 转换保留：{text}");
        let text = flat_text(&transcript_lines(&t, 2, 80));
        assert!(
            !text.contains("x²") && !text.contains("x^2"),
            "整块跳过：{text}"
        );
        let t2: Vec<String> = vec!["```latex".to_string(), "x^2".to_string()];
        let text2 = flat_text(&transcript_lines(&t2, 0, 80));
        assert!(text2.contains("x^2"), "未闭合 flush 原文：{text2}");
        assert!(!text2.contains("x²"), "未闭合不转换：{text2}");
    }

    /// F8 行内公式：`MdStream` 划出的 `InlinePart::Math` 经 md_line 转
    /// Unicode（meta）；子集外 ⇒ 原样 Span（normal，最大诚实）。
    #[test]
    fn test_inline_math_renders_and_falls_back() {
        let src = "补 $x^2$ 章";
        let mut md = MdStream::new();
        let seg = md.feed_line(src);
        let line = md_line(src, &seg, false);
        assert_eq!(line.spans.len(), 3, "Text/Math/Text 三段");
        assert_eq!(line.spans[1].content.as_ref(), "x²");
        assert_eq!(line.spans[1].style, theme::meta());
        let bad = "补 $\\unknowncmd$ 章";
        let mut md = MdStream::new();
        let seg = md.feed_line(bad);
        let line = md_line(bad, &seg, false);
        assert_eq!(line.spans.len(), 3, "Math 段仍独立成段");
        assert_eq!(line.spans[1].content.as_ref(), "$\\unknowncmd$");
        assert_eq!(line.spans[1].style, theme::normal(), "回退原样");
    }

    /// F9 接线证明：openui 围栏真渲染（组件上屏、源 JSON 被替换）。
    /// 把 `fenced_block_lines` 的 `FenceKind::OpenUi` 臂摘成恒 `None` 即红
    /// （回退原文，无组件）。
    #[test]
    fn test_openui_fence_renders_components_replacing_source() {
        let t: Vec<String> = vec![
            "前".to_string(),
            "```openui".to_string(),
            r#"{"type":"card","title":"Deals","children":[{"type":"text","content":"hello"}]}"#
                .to_string(),
            "```".to_string(),
            "后".to_string(),
        ];
        let lines = transcript_lines(&t, 0, 40);
        let text = flat_text(&lines);
        assert!(text.contains("```openui"), "开栏行保留：{text}");
        assert!(!text.contains("\"type\""), "源 JSON 被替换：{text}");
        assert!(
            text.contains("Deals") && text.contains("hello"),
            "组件上屏：{text}"
        );
        // 样式形状：开栏 dim、组件行 meta、收栏 dim。
        assert_eq!(lines[1].spans[0].style, theme::dim());
        assert_eq!(lines[2].spans[0].style, theme::meta());
        assert_eq!(lines[lines.len() - 2].spans[0].style, theme::dim());
    }

    /// F9 回退证明：不可解析 openui ⇒ 原文回退（不吞行、不上假组件）。
    #[test]
    fn test_openui_fence_fallback_keeps_raw_on_bad_json() {
        let t: Vec<String> = vec![
            "```openui".to_string(),
            "not json at all".to_string(),
            "```".to_string(),
        ];
        let lines = transcript_lines(&t, 0, 40);
        let text = flat_text(&lines);
        assert!(text.contains("not json at all"), "原文保留：{text}");
        assert_eq!(lines.len(), 3, "不吞行：{text}");
    }

    /// F9 宽度感知：围栏渲染吃实录区真宽（同 JSON 窄/宽两帧换行数不同）。
    /// 把 `transcript_lines` 的 width 透传摘掉（不往下传）即红。
    #[test]
    fn test_openui_fence_honors_transcript_width() {
        let t: Vec<String> = vec![
            "```openui".to_string(),
            r#"{"type":"text","content":"alpha beta gamma delta epsilon zeta eta theta"}"#
                .to_string(),
            "```".to_string(),
        ];
        let narrow = flat_text(&transcript_lines(&t, 0, 24));
        let wide = flat_text(&transcript_lines(&t, 0, 120));
        assert!(
            narrow.lines().count() > wide.lines().count(),
            "窄帧多行：narrow={narrow:?} wide={wide:?}"
        );
    }

    /// F9 冒烟（2026-10-19 真实模型输出批次）：多组件 pretty JSON 走生产摄入
    /// （Demands 窗镜像）→ 生产渲染全链；组件上屏、源 JSON 与围栏线形状正确。
    #[test]
    fn test_openui_smoke_realistic_model_output_dashboard() {
        let json = "{\n  \"type\": \"card\",\n  \"title\": \"交接状态面板\",\n  \"children\": [\n    {\"type\": \"text\", \"content\": \"F9 OpenUI 围栏已接线。\"},\n    {\"type\": \"row\", \"children\": [\n      {\"type\": \"text\", \"content\": \"测试全绿\"},\n      {\"type\": \"text\", \"content\": \"审计 0 可疑\"}\n    ]},\n    {\"type\": \"chart\", \"chart_type\": \"bar\", \"data\": [\n      {\"label\": \"openui\", \"value\": 16},\n      {\"label\": \"tui\", \"value\": 101}\n    ]}\n  ]\n}";
        let window = format!("```openui\n{json}\n```");
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![]);
        app.on_event(UiEvent::Demands { window, demands: vec![] });
        let text = flat_text(&transcript_lines(&app.state.transcript, 0, 72));
        assert!(!text.contains("\"type\""), "源 JSON 不上屏：{text}");
        assert!(text.contains("交接状态面板"), "{text}");
        assert!(
            text.contains("测试全绿") && text.contains("审计 0 可疑"),
            "row 列上屏：{text}"
        );
        assert!(text.contains('█'), "chart 条上屏：{text}");
    }

    /// F9 冒烟：模型输出截断/写坏（真实失败态）⇒ 原文回退，不吞行、不谎画。
    /// 两种真实形态：坏 JSON 带收栏；未完 JSON 无收栏（转录截断 flush）。
    #[test]
    fn test_openui_smoke_truncated_model_output_falls_back_raw() {
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        // (a) 半截 JSON + 收栏：解析必败 ⇒ 原文逐行保留（不上假组件）。
        let mut app = NtTuiApp::new("g".to_string(), Arc::clone(&pool), vec![], vec![]);
        app.on_event(UiEvent::Demands {
            window: "```openui\n{\"type\":\"card\",\"title\":\"半截输出\",\n```".to_string(),
            demands: vec![],
        });
        let text = flat_text(&transcript_lines(&app.state.transcript, 0, 72));
        assert!(text.contains("\"type\":\"card\""), "原文回退：{text}");
        assert!(text.contains("```openui"), "开栏线保留：{text}");
        // (b) 未完 JSON 无收栏（模型被截断）：flush 原文，不替换不吞行。
        let mut app2 = NtTuiApp::new("g".to_string(), pool, vec![], vec![]);
        app2.on_event(UiEvent::Demands {
            window: "```openui\n{\"type\":\"text\",\"content\":\"未完".to_string(),
            demands: vec![],
        });
        let text2 = flat_text(&transcript_lines(&app2.state.transcript, 0, 72));
        assert!(text2.contains("\"type\":\"text\""), "截断围栏原文保留：{text2}");
        assert_eq!(app2.state.transcript.len(), 2, "不吞行：{text2}");
    }

    /// F9 冒烟×入档交互证明（并行修复 2026-10-19）：模型单行长 JSON
    /// （>FOLD_LIMIT）不得在入档折叠中毁掉——围栏内行原样入档，端到端仍渲染。
    /// 变异：把 Demands 的围栏感知摘掉（恒 fold_long_line）即红（解析败→回退）。
    #[test]
    fn test_openui_smoke_long_single_line_survives_ingest_fold() {
        use crate::l1_action::nt_openui::{ChartType, DataPoint, OpenUiComponent};
        let data: Vec<DataPoint> = (0..42)
            .map(|i| DataPoint {
                label: format!("p{i:02}"),
                value: (i + 1) as f64,
            })
            .collect();
        let tree = OpenUiComponent::Card {
            title: "大面板".to_string(),
            children: vec![OpenUiComponent::Chart {
                chart_type: ChartType::Bar,
                data,
            }],
        };
        let json = serde_json::to_string(&tree).expect("序列化");
        assert!(
            json.chars().count() > nt_neocode_rules::FOLD_LIMIT,
            "夹具必须超过折叠阈值：{} chars",
            json.chars().count()
        );
        let window = format!("```openui\n{json}\n```");
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![]);
        app.on_event(UiEvent::Demands { window, demands: vec![] });
        assert!(
            !app.state
                .transcript
                .iter()
                .any(|l| l.contains("chars folded")),
            "围栏内不得折叠"
        );
        let text = flat_text(&transcript_lines(&app.state.transcript, 0, 72));
        assert!(
            !text.contains("\"label\""),
            "源 JSON 不上屏（折叠毁体即红）：{text}"
        );
        assert!(text.contains("大面板") && text.contains('█'), "{text}");
    }

    /// F9 端到端冒烟（帧级，TestBackend）：真实窗口文本（对话窗头 + 结论 +
    /// openui 围栏 + 内需行）入档 → 帧渲染；卡片**右边框恰好贴内区末列**
    /// （F9 内区宽修复证明：回退直传 `area.width` 即右边框被裁 2 列 ⇒ 红）。
    #[test]
    fn test_openui_smoke_transcript_frame_right_border_fits() {
        use ratatui::backend::TestBackend;
        use ratatui::Terminal;
        let json = "{\"type\":\"card\",\"title\":\"Panel\",\"children\":[{\"type\":\"text\",\"content\":\"ok\"},{\"type\":\"chart\",\"chart_type\":\"bar\",\"data\":[{\"label\":\"a\",\"value\":2},{\"label\":\"b\",\"value\":1}]}]}";
        let window = format!(
            "══ 对话窗口 · 晶体任务闭环 ══\n目标：面板\n融合结论（置信 0.80）：见 panel。\n```openui\n{json}\n```\n内需：无，本轮可关闭。"
        );
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![]);
        app.on_event(UiEvent::Demands { window, demands: vec![] });
        let mut term = Terminal::new(TestBackend::new(44, 18)).expect("test backend");
        term.draw(|f| render_transcript_app(f, f.area(), &app))
            .expect("draw");
        let buf = term.backend().buffer().clone();
        let w = 44usize;
        let cell = |x: usize, y: usize| buf.content()[y * w + x].symbol();
        // 外区 44 ⇒ 内区 42（扣边框）：卡片顶框 ┌ 应在 x=1、右边框 ┐ 在 x=42。
        let top_of_card = (0..18).find(|&y| cell(1, y) == "┌" && cell(42, y) == "┐");
        assert!(
            top_of_card.is_some(),
            "卡片右边框必须可见（传外宽被裁 2 列即红）"
        );
        let text: String = buf.content().iter().map(|c| c.symbol()).collect();
        assert!(text.contains("Panel"), "组件上屏：{text}");
        assert!(!text.contains("type"), "源 JSON 不上屏：{text}");
        assert!(text.contains("```openui"), "开栏线保留（dim）：{text}");
    }

    /// replay 接线证明：长窗口行入档即折（删 Demands 处的 fold_long_line 即红）。
    #[test]
    fn test_transcript_fold_long_window_line() {
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![]);
        let long = format!("{}END", "x".repeat(1500));
        app.on_event(UiEvent::Demands {
            window: long.clone(),
            demands: vec![],
        });
        assert!(app
            .state
            .transcript
            .iter()
            .any(|l| l.contains("chars folded")));
        assert!(!app
            .state
            .transcript
            .iter()
            .any(|l| l.chars().count() == long.chars().count()));
        // 短行原样（fold 无副作用）。
        app.on_event(UiEvent::Demands {
            window: "短行".to_string(),
            demands: vec![],
        });
        assert!(app.state.transcript.iter().any(|l| l == "短行"));
    }

    /// 探针靶：标题中部截断（删 `transcript_title` 里的 truncate_middle 即红）。
    #[test]
    fn test_transcript_title_middle_truncates() {
        let g = "很长的目标".repeat(40); // 200 字符
        let t = transcript_title(&g, 0, 40);
        assert!(t.chars().count() <= 40);
        assert!(t.contains('…'));
        assert!(t.contains("实录"));
        // 短目标原文保留 + 上滚后缀。
        let t2 = transcript_title("短目标", 3, 80);
        assert!(t2.contains("短目标"));
        assert!(t2.contains("（上滚3）"));
        // 零预算不 panic、不吐目标内容（只留固定文案）。
        let t3 = transcript_title(&g, 0, 0);
        assert!(t3.chars().count() <= 8);
    }

    #[test]
    fn test_app_pick_pins_pool() {
        let pool = Arc::new(NtFreePoolAsk::new(vec!["m1".to_string()]));
        let mut app = NtTuiApp::new("g".to_string(), pool.clone(), vec![], vec![]);
        assert!(pool.pinned().is_none());
        app.apply_pick("m1".to_string());
        assert_eq!(pool.pinned().as_deref(), Some("m1"));
        assert!(app.state.transcript.iter().any(|l| l.contains("m1")));
    }

    #[test]
    fn test_app_state_carries_model_entries() {
        // E10 接线证明：NtTuiApp::new 把 pool 条目注入 state（删注入行即红）。
        use nt_neocode_rules::NtModelEntry;
        let entries = vec![NtModelEntry::from_id("m1")];
        let pool = Arc::new(
            NtFreePoolAsk::new(vec!["m1".to_string()]).with_entries(entries.clone()),
        );
        let app = NtTuiApp::new("g".to_string(), pool, vec![], vec![]);
        assert_eq!(app.state.model_entries, entries);
        // 裸池 ⇒ 空（退化单列契约）。
        let bare = Arc::new(NtFreePoolAsk::new(vec!["m2".to_string()]));
        let app2 = NtTuiApp::new("g".to_string(), bare, vec![], vec![]);
        assert!(app2.state.model_entries.is_empty());
    }

    #[test]
    fn test_app_slash_btw_records_without_history() {
        // E7：/btw 只进显示实录。断言两点：
        // ① 问题以 [旁问] 落进 transcript；② 不返回 true（不打断、不退出）。
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![]);
        app.state.input = "/btw 旁问什么".to_string();
        let done = app_slash(&mut app);
        assert!(!done);
        assert!(app.state.transcript.iter().any(|l| l.contains("[旁问]")));
        assert!(app.state.transcript.iter().any(|l| l.contains("旁问什么")));
    }

    #[test]
    fn test_app_slash_btw_empty_shows_usage() {
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![]);
        app.state.input = "/btw".to_string();
        let done = app_slash(&mut app);
        assert!(!done);
        assert!(app.state.transcript.iter().any(|l| l.contains("用法")));
    }

    #[test]
    fn test_double_slash_escapes_to_prompt() {
        // claude-code#101927 类：`//help me` 是提示词原文，必须可达模型，
        // 不能被命令层吞成“未知命令”。提交分两步：首回收集，次空回发出
        // （空回提交要求工作相已结束，此处补一条需求单模拟）。
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![]);
        app.state.input = "//help me".to_string();
        app.state.cursor = 8;
        let (rep_tx, rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let cancel = Arc::new(AtomicBool::new(false));
        let quit = app_key(&mut app, &rep_tx, &cancel, KeyCode::Enter, KeyModifiers::empty(), 0);
        assert!(!quit);
        assert!(
            !app.state.transcript.iter().any(|l| l.contains("未知命令")),
            "转义文本不得进未知命令分支"
        );
        assert!(
            app.state.collected.iter().any(|l| l == "/help me"),
            "转义后原文应进收集管线，实得 {:?}",
            app.state.collected
        );
        app.state.demands = vec![NtDemand {
            id: "d1".to_string(),
            kind: crate::l1_action::nt_action_facade::NtDemandKind::ReviewFusion,
            text: "复核".to_string(),
        }];
        let quit2 = app_key(&mut app, &rep_tx, &cancel, KeyCode::Enter, KeyModifiers::empty(), 0);
        assert!(!quit2);
        rep_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("原文应可达提交通道");
    }

    #[test]
    fn test_single_slash_unknown_still_hints() {
        // 反向契约：单斜杠未知行保持「截获提示、不提交」原行为（vs `//` 转义提交）。
        // T5 细化（有意识更新，DESIGN-NEOCODE-T5-SKILL-2026-10-17 §T5-5）：手势形
        // `/名` 走技能提示（未命中＝未找到技能）；非手势形落原「未知命令」。
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![]);
        let (rep_tx, rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let cancel = Arc::new(AtomicBool::new(false));

        app.state.input = "/nope".to_string();
        let quit = app_key(
            &mut app,
            &rep_tx,
            &cancel,
            KeyCode::Enter,
            KeyModifiers::empty(),
            0,
        );
        assert!(!quit);
        assert!(
            app.state.transcript.iter().any(|l| l.contains("未找到技能")),
            "手势形未命中 ⇒ 技能提示（T5 契约）"
        );

        app.state.input = "/n!ope".to_string();
        let quit = app_key(
            &mut app,
            &rep_tx,
            &cancel,
            KeyCode::Enter,
            KeyModifiers::empty(),
            0,
        );
        assert!(!quit);
        assert!(
            app.state.transcript.iter().any(|l| l.contains("未知命令")),
            "非手势形未知 ⇒ 原「未知命令」提示"
        );
        assert!(rep_rx.try_recv().is_err(), "两条都只提示不提交");
    }

    fn demand1(id: &str) -> NtDemand {
        NtDemand {
            id: id.to_string(),
            kind: crate::l1_action::nt_action_facade::NtDemandKind::ReviewFusion,
            text: "复核".to_string(),
        }
    }

    /// T2 用例公共：一窗一呈递（Demands 开轮 → 键入 → Enter 收集 → 空回提交）。
    fn submit_line(
        app: &mut NtTuiApp,
        rep_tx: &mpsc::Sender<Vec<NtHumanReply>>,
        cancel: &Arc<AtomicBool>,
        window: &str,
        line: &str,
        t: u64,
    ) {
        app.on_event(UiEvent::Demands {
            window: window.to_string(),
            demands: vec![demand1(window)],
        });
        app.state.input = line.to_string();
        app.state.cursor = line.chars().count();
        app_key(app, rep_tx, cancel, KeyCode::Enter, KeyModifiers::empty(), t);
        app_key(app, rep_tx, cancel, KeyCode::Enter, KeyModifiers::empty(), t + 1);
    }

    #[test]
    fn test_double_esc_rewinds_last_send() {
        // T2 接线证明（探针靶）：摘 app_key 双击臂 ⇒ 本测红。
        // 真实流形态：两轮各呈递一窗 → 起稿 → 首击清稿（非终态）→
        // 快速第二击 ⇒ 回退第二批次（回填输入区、实录出回退行）。
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![]);
        let (rep_tx, _rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let cancel = Arc::new(AtomicBool::new(false));
        submit_line(&mut app, &rep_tx, &cancel, "w1", "第一条", 0);
        submit_line(&mut app, &rep_tx, &cancel, "w2", "第二条", 2);
        assert_eq!(app.messages, vec!["第一条".to_string(), "第二条".to_string()]);
        assert_eq!(app.turn_starts, vec![0, 1]);
        assert_eq!(app.undo.len(), 2);
        app.state.input = "草稿".to_string();
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Esc, KeyModifiers::empty(), 10);
        assert_eq!(app.state.input, "", "首击＝清稿（既有非终态臂）");
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Esc, KeyModifiers::empty(), 100);
        assert_eq!(app.state.input, "第二条", "批次应回填输入区");
        assert_eq!(app.messages, vec!["第一条".to_string()]);
        assert_eq!(app.turn_starts, vec![0]);
        assert_eq!(app.undo.len(), 1);
        assert!(
            app.state.transcript.iter().any(|l| l.contains("已回退")),
            "实录应有回退行，实得 {:?}",
            app.state.transcript
        );
    }

    #[test]
    fn test_double_esc_at_boundary_refuses() {
        // 撤到边界：首轮不可回退（CC 硬限制）——拒绝提示且镜像/输入不动。
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![]);
        let (rep_tx, _rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let cancel = Arc::new(AtomicBool::new(false));
        submit_line(&mut app, &rep_tx, &cancel, "w1", "唯一一条", 0);
        app.state.input = "草稿".to_string();
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Esc, KeyModifiers::empty(), 10);
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Esc, KeyModifiers::empty(), 100);
        assert_eq!(app.state.input, "", "边界拒绝不得回填");
        assert_eq!(app.messages, vec!["唯一一条".to_string()], "镜像不得被裁");
        assert_eq!(app.undo.len(), 1, "栈不得弹出");
        assert!(
            app.state.transcript.iter().any(|l| l.contains("不能继续回退")),
            "应有边界拒绝提示，实得 {:?}",
            app.state.transcript
        );
    }

    #[test]
    fn test_esc_single_press_arms_unchanged() {
        // 不互吞：单击臂全数原样。① 窗口外第二击≠回退；② 有窗空输入单击＝
        // Finish 空回（既有终态语义原样）。
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![]);
        let (rep_tx, _rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let cancel = Arc::new(AtomicBool::new(false));
        submit_line(&mut app, &rep_tx, &cancel, "w1", "m1", 0);
        app.state.input = "草稿".to_string();
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Esc, KeyModifiers::empty(), 10);
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Esc, KeyModifiers::empty(), 510);
        assert!(
            !app.state.transcript.iter().any(|l| l.contains("已回退")),
            "窗口外不得触发回退，实得 {:?}",
            app.state.transcript
        );
        assert_eq!(app.messages, vec!["m1".to_string()], "窗口外镜像不动");
        // ② 另起一例：有窗 + 空输入单击 = Finish（空回发出）
        let mut app2 = NtTuiApp::new(
            "g".to_string(),
            Arc::new(NtFreePoolAsk::new(vec![])),
            vec![],
            vec![],
        );
        let (rep_tx2, rep_rx2) = mpsc::channel::<Vec<NtHumanReply>>();
        let cancel2 = Arc::new(AtomicBool::new(false));
        app2.on_event(UiEvent::Demands {
            window: "w1".to_string(),
            demands: vec![demand1("w1")],
        });
        let quit = app_key(&mut app2, &rep_tx2, &cancel2, KeyCode::Esc, KeyModifiers::empty(), 0);
        assert!(!quit);
        let empty = rep_rx2.try_recv().expect("空回应发出（Finish 语义原样）");
        assert!(empty.is_empty(), "空回应为空 Vec，实得 {:?}", empty);
    }

    fn ckpt_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("nt_tui_ckpt_{}_{}", std::process::id(), tag));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn test_checkpoint_resume_roundtrip() {
        // C1：存→改→恢复，原文回来；池模型用 fresh（当前值保留，不取文件里旧的）。
        let pool = Arc::new(NtFreePoolAsk::new(vec!["m1".to_string()]));
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![]);
        app.state.transcript.push("t1".to_string());
        let dir = ckpt_dir("roundtrip");
        let path = dir.join("ckpt.json");
        app.state.input = "/checkpoint".to_string();
        assert!(!app_slash_at(&mut app, &path));
        assert!(path.exists());
        app.state.transcript.clear();
        app.state.pool_models = Vec::new();
        app.state.input = "/resume".to_string();
        assert!(!app_slash_at(&mut app, &path));
        assert!(app.state.transcript.iter().any(|l| l.contains("t1")));
        assert!(
            app.state.transcript.iter().any(|l| l.contains("实际现状")),
            "恢复确认必须声明 transcript 非磁盘权威（Codex resume 教训）"
        );
        assert!(
            app.state.pool_models.is_empty(),
            "恢复不得用文件里陈旧的池模型"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_resume_missing_file_hints_not_crash() {
        // 缺席文件如实提示，不崩溃，不断轮。
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![]);
        let path = ckpt_dir("missing").join("nope.json");
        app.state.input = "/resume".to_string();
        assert!(!app_slash_at(&mut app, &path));
        assert!(app.state.transcript.iter().any(|l| l.contains("恢复检查点失败")));
    }

    /// 脚本问答桩：成功时按块流式吐出，回调 false 即取消错。
    struct ScriptAsk {
        chunks: Vec<String>,
        fail: bool,
    }

    impl crate::l1_action::nt_action_facade::NtLlmAsk for ScriptAsk {
        fn ask(
            &self,
            _prompt: &str,
        ) -> Result<crate::l1_action::nt_action_facade::NtLlmReply, crate::l1_action::nt_action_facade::NtTaskFusionError>
        {
            if self.fail {
                return Err(crate::l1_action::nt_action_facade::NtTaskFusionError::Llm(
                    "boom".to_string(),
                ));
            }
            Ok(crate::l1_action::nt_action_facade::NtLlmReply {
                text: self.chunks.concat(),
                confidence: 0.8,
                model: "script".to_string(),
            })
        }

        fn ask_stream(
            &self,
            prompt: &str,
            on_chunk: &dyn Fn(&str) -> bool,
        ) -> Result<crate::l1_action::nt_action_facade::NtLlmReply, crate::l1_action::nt_action_facade::NtTaskFusionError>
        {
            if self.fail {
                return Err(crate::l1_action::nt_action_facade::NtTaskFusionError::Llm(
                    "boom".to_string(),
                ));
            }
            let mut full = String::new();
            for c in &self.chunks {
                full.push_str(c);
                if !on_chunk(c) {
                    return Err(crate::l1_action::nt_action_facade::NtTaskFusionError::Llm(
                        "cancelled".to_string(),
                    ));
                }
            }
            let _ = prompt;
            Ok(crate::l1_action::nt_action_facade::NtLlmReply {
                text: full,
                confidence: 0.8,
                model: "script".to_string(),
            })
        }
    }

    /// 记录型进度接收器（断言事件序列用）。
    struct RecSink {
        events: Mutex<Vec<String>>,
    }

    impl crate::l1_action::nt_action_facade::NtProgressSink for RecSink {
        fn on_subtask_start(&self, id: &str, _title: &str) {
            self.events.lock().unwrap().push(format!("start:{id}"));
        }
        fn on_answer_chunk(&self, _id: &str, delta: &str) {
            self.events.lock().unwrap().push(format!("chunk:{delta}"));
        }
        fn on_subtask_done(&self, id: &str, ok: bool) {
            self.events.lock().unwrap().push(format!("done:{id}:{ok}"));
        }
    }

    #[test]
    fn test_threaded_drive_streams_and_converges() {
        use crate::l5_cognition::nt_crystal_core::{NtCrystalTaskLoop, NtTaskLoopConfig}; // ALLOW: 裁决：本行在 #[test] 内，属集成测试固有跨层引用（同 S-3 对 nt_file_ability/tests.rs 的判据）
        // 成功路径：chunks 流式到达 sink，单答案共识收敛，无需人类介入
        let ask = ScriptAsk {
            chunks: vec!["甲乙丙丁戊己庚辛".to_string(), "壬癸子丑".to_string()],
            fail: false,
        };
        let sink = RecSink {
            events: Mutex::new(Vec::new()),
        };
        let engine = NtCrystalTaskLoop::new(NtTaskLoopConfig::default());
        let core = CrystalCore::new("t");
        let report = engine.run_with_sink("足够长的目标描述文本内容", &core, &ask, Some(&sink));
        let ev = sink.events.lock().unwrap().clone();
        assert!(ev.iter().any(|e| e.starts_with("start:")));
        assert!(ev.contains(&"chunk:甲乙丙丁戊己庚辛".to_string()));
        assert!(ev.contains(&"chunk:壬癸子丑".to_string()));
        assert!(ev.iter().any(|e| e.starts_with("done:") && e.ends_with(":true")));
        assert!(!report.fused.text.is_empty());
    }

    #[test]
    fn test_threaded_channel_human_full_loop() {
        use crate::l5_cognition::nt_crystal_core::{ // ALLOW: 裁决：本行在 #[test] 内，属集成测试固有跨层引用（同 S-3）
            NtDemandKind, NtInnerLoop, NtLoopStatus, NtTaskLoopConfig,
        };
        // 失败路径：retry 需求单经通道发给"UI"，人带 id 批准后关闭需求单，
        // 下轮无内需 → Converged（完整往返，不断轮不挂起）
        let ask = ScriptAsk { chunks: vec![], fail: true };
        let (ev_tx, ev_rx) = mpsc::channel::<UiEvent>();
        let (rep_tx, rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let human = NtChannelHuman::new(ev_tx, rep_rx);
        let sink = RecSink { events: Mutex::new(Vec::new()) };
        let handle = std::thread::spawn(move || {
            let engine = NtInnerLoop::new(NtTaskLoopConfig::default(), 3);
            let mut core = CrystalCore::new("t2");
            let outcome =
                engine.drive_with_sink("一定会炸的问题", &mut core, &ask, &human, Some(&sink));
            (outcome, core)
        });
        // UI 侧：收需求单 → 取 retry id → 带 id 批准
        let mut retry_id = None;
        for _ in 0..60 {
            match ev_rx.recv_timeout(Duration::from_secs(5)) {
                Ok(UiEvent::Demands { demands, .. }) => {
                    retry_id = demands
                        .iter()
                        .find(|d| d.kind == NtDemandKind::RetryFailed)
                        .map(|d| d.id.clone());
                    break;
                }
                Ok(_) => continue,
                Err(_) => break,
            }
        }
        let retry_id = retry_id.unwrap();
        rep_tx
            .send(vec![NtHumanReply {
                demand_id: Some(retry_id),
                text: "人工已手动执行完毕结果符合预期".to_string(),
                approved: true,
            }])
            .unwrap();
        let (outcome, core) = handle.join().unwrap();
        assert_eq!(outcome.status, NtLoopStatus::Converged);
        assert!(!core.experience.episodes.is_empty());
    }

    // ── 计量头（ctx 条 + TPS 行，只消费 sink/UiEvent 数据）─────────────────

    #[test]
    fn test_meter_density_boundaries() {
        // 列数→显隐：`>=` 改 `>` 即红（两侧钉死）。
        assert_eq!(meter_density(0), MeterDensity::Minimal);
        assert_eq!(meter_density(49), MeterDensity::Minimal);
        assert_eq!(meter_density(50), MeterDensity::NoSpark);
        assert_eq!(meter_density(79), MeterDensity::NoSpark);
        assert_eq!(meter_density(80), MeterDensity::Full);
        assert_eq!(meter_density(200), MeterDensity::Full);
    }

    #[test]
    fn test_meter_empty_keeps_slot_not_fake() {
        // 变异探针：空数据必须留占位行（删占位即红），且不得编数字。
        let m = NtMeterState::new();
        let wide = m.meter_lines(100);
        assert_eq!(wide.len(), 2);
        assert!(wide.iter().all(|l| !l.live));
        assert!(wide[0].text.contains("ctx"));
        assert!(wide[1].text.contains("tps"));
        let narrow = m.meter_lines(40);
        assert_eq!(narrow.len(), 1);
        assert!(!narrow[0].live);
        assert!(narrow[0].text.contains("ctx"));
        assert!(narrow[0].text.contains("tps"));
    }

    #[test]
    fn test_meter_first_chunk_marks_time_only() {
        // 首块只记时不采样（去保护即红：首块若采样会凭空多一个样本）。
        let mut m = NtMeterState::new();
        let t0 = Instant::now();
        m.observe_chunk(100, t0);
        assert_eq!(m.tps_current(), None);
        m.observe_chunk(200, t0 + Duration::from_secs(2));
        assert_eq!(m.tps_current(), Some(100.0));
    }

    #[test]
    fn test_meter_zero_dt_does_not_sample() {
        // 同一时刻两块：零间隔不采样（防除零，不伪造 spike）。
        let mut m = NtMeterState::new();
        let t0 = Instant::now();
        m.observe_chunk(10, t0);
        m.observe_chunk(10, t0);
        assert_eq!(m.tps_current(), None);
        assert!(m.tps_history.is_empty());
    }

    #[test]
    fn test_meter_ctx_bar_shows_when_set() {
        let mut m = NtMeterState::new();
        m.set_context(12_400, 20_000);
        let wide = m.meter_lines(100);
        assert!(wide[0].live);
        assert!(wide[0].text.contains("62%"), "got {}", wide[0].text);
        // 窄端藏条：单行浓缩仍带读数。
        let narrow = m.meter_lines(40);
        assert_eq!(narrow.len(), 1);
        assert!(narrow[0].live);
        assert!(narrow[0].text.contains("ctx"), "got {}", narrow[0].text);
    }

    #[test]
    fn test_meter_tps_line_and_degradation() {
        let mut m = NtMeterState::new();
        let t0 = Instant::now();
        m.observe_chunk(0, t0);
        m.observe_chunk(200, t0 + Duration::from_secs(2));
        m.observe_chunk(40, t0 + Duration::from_secs(3));
        // Full：tps_line 含 min/max + 火花线。
        let full = m.meter_lines(100);
        assert!(full[1].live);
        assert!(
            full[1].text.contains("min 40 / max 100"),
            "got {}",
            full[1].text
        );
        // NoSpark：数字保留，火花线藏。
        let nospark = m.meter_lines(60);
        assert!(nospark[1].live);
        assert!(
            nospark[1].text.contains("min 40 / max 100"),
            "got {}",
            nospark[1].text
        );
        let spark = nt_neocode_rules::tps_sparkline(&[100.0, 40.0], 12);
        assert!(!spark.is_empty());
        assert!(
            !nospark[1].text.contains(&spark),
            "藏火花线档不得带火花线，got {}",
            nospark[1].text
        );
    }

    #[test]
    fn test_meter_history_capped() {
        let mut m = NtMeterState::new();
        let t0 = Instant::now();
        m.observe_chunk(0, t0);
        for i in 1..=80u32 {
            m.observe_chunk(10, t0 + Duration::from_secs(u64::from(i)));
        }
        assert_eq!(m.tps_history.len(), TPS_HISTORY_CAP);
    }

    #[test]
    fn test_app_chunk_feeds_meter() {
        // 接线证明：Chunk 事件必须喂进 meter（删接线即红）。
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![]);
        assert_eq!(app.meter.tps_current(), None);
        app.on_event(UiEvent::SubtaskStart {
            id: "s".to_string(),
            title: "t".to_string(),
        });
        app.on_event(UiEvent::Chunk {
            id: "s".to_string(),
            delta: "abc".to_string(),
        });
        assert_eq!(app.meter.tps_current(), None);
        std::thread::sleep(Duration::from_millis(2));
        app.on_event(UiEvent::Chunk {
            id: "s".to_string(),
            delta: "defghi".to_string(),
        });
        assert!(app.meter.tps_current().is_some());
    }

    #[test]
    fn test_app_doom_watch_triples_same_call() {
        // doom 接线：同 id|title 连 3 次 SubtaskStart ⇒ streak 达 3（触发）。
        // 删 doom 字段或 observe 调用即红（探针见下）。
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![]);
        for _ in 0..2 {
            app.on_event(UiEvent::SubtaskStart {
                id: "T1".to_string(),
                title: "deploy".to_string(),
            });
        }
        assert!(app.doom.streak() < 3, "两次未达阈值");
        app.on_event(UiEvent::SubtaskStart {
            id: "T1".to_string(),
            title: "deploy".to_string(),
        });
        assert!(app.doom.streak() >= 3, "三次同键应触发 doom");
        // 换标题 ⇒ 重置
        app.on_event(UiEvent::SubtaskStart {
            id: "T1".to_string(),
            title: "rollback".to_string(),
        });
        assert_eq!(app.doom.streak(), 1, "换 title 即重置");
    }

    #[test]
    fn test_app_doom_trip_warns_in_transcript() {
        // P2 doom 促触发：第三次同键 SubtaskStart 后实录出现 提示行；
        // 两次则无（删提示分支即红；阻断不在此——纯观测纪律）。
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![]);
        for _ in 0..2 {
            app.on_event(UiEvent::SubtaskStart {
                id: "T1".to_string(),
                title: "deploy".to_string(),
            });
        }
        assert!(
            !app.state.transcript.iter().any(|t| t.contains("doom")),
            "两次不提示"
        );
        app.on_event(UiEvent::SubtaskStart {
            id: "T1".to_string(),
            title: "deploy".to_string(),
        });
        assert!(
            app.state.transcript.iter().any(|t| t.contains("doom") && t.contains("T1")),
            "三次须提示"
        );
    }

    #[test]
    fn test_mouse_scroll_updates_scroll_offset() {
        // T2-1 接线证明：滚轮契约走生产同函数，传真 MouseEvent
        // （改步长/改箍零即红；变异证据见交接）。
        use crossterm::event::{KeyModifiers, MouseEvent, MouseEventKind};
        fn mev(kind: MouseEventKind) -> MouseEvent {
            MouseEvent { kind, column: 30, row: 12, modifiers: KeyModifiers::NONE }
        }
        assert_eq!(nt_apply_mouse_event(0, &mev(MouseEventKind::ScrollUp)), 3);
        assert_eq!(nt_apply_mouse_event(3, &mev(MouseEventKind::ScrollDown)), 0);
        // 到底箍零，不变负
        assert_eq!(nt_apply_mouse_event(0, &mev(MouseEventKind::ScrollDown)), 0);
        assert_eq!(nt_apply_mouse_event(1, &mev(MouseEventKind::ScrollDown)), 0);
        // 修饰键不改变滚轮语义（坐标/修饰只管命中，不改步长）
        let mut with_shift = mev(MouseEventKind::ScrollDown);
        with_shift.modifiers = KeyModifiers::SHIFT;
        assert_eq!(nt_apply_mouse_event(5, &with_shift), 2);
    }

    #[test]
    fn test_mouse_event_kind_matching() {
        // T2-1/T2-2 接线证明：真 MouseEvent 直达生产函数。
        // 按下/拖拽/抬起/移动一律不动 scroll（选择归终端的代码证据；
        // 另见 grep：鼠标臂无剪贴板写路径）。
        use crossterm::event::{KeyModifiers, MouseButton, MouseEvent, MouseEventKind};
        let scroll_up = MouseEventKind::ScrollUp;
        let scroll_down = MouseEventKind::ScrollDown;
        // 滚轮向上必须匹配
        assert!(matches!(scroll_up, MouseEventKind::ScrollUp));
        // 滚轮向下必须匹配
        assert!(matches!(scroll_down, MouseEventKind::ScrollDown));
        // 滚轮事件不是按键事件
        assert!(!matches!(scroll_up, MouseEventKind::Down(_)));
        // T2-2：左键按下/拖拽/抬起/移动不动 scroll（坐标任取两组）
        for (col, row) in [(10, 5), (100, 40)] {
            for kind in [
                MouseEventKind::Down(MouseButton::Left),
                MouseEventKind::Drag(MouseButton::Left),
                MouseEventKind::Up(MouseButton::Left),
                MouseEventKind::Moved,
            ] {
                let ev = MouseEvent { kind, column: col, row, modifiers: KeyModifiers::NONE };
                assert_eq!(nt_apply_mouse_event(5, &ev), 5, "kind={kind:?}");
            }
        }
    }

    // ── T4：agent 运行时（DESIGN-NEOCODE-T4-AGENTS-2026-10-18）────────────

    fn t4_demand(id: &str, kind: NtDemandKind) -> NtDemand {
        NtDemand {
            id: id.to_string(),
            kind,
            text: format!("{id} 正文"),
        }
    }

    struct T4FakeSpawn {
        log: mpsc::Receiver<(String, String, usize)>,
        child_rx: mpsc::Receiver<mpsc::Receiver<Vec<NtHumanReply>>>,
        done_tx_rx: mpsc::Receiver<mpsc::Sender<NtAgentDone>>,
    }

    /// 假启动器：不拉真线程；把「参数日志/子口收端/终态发端」全数交出供测。
    fn t4_fake_spawner() -> (NtAgentSpawner, T4FakeSpawn) {
        let (log_tx, log) = mpsc::channel::<(String, String, usize)>();
        let (crx_tx, child_rx) = mpsc::channel::<mpsc::Receiver<Vec<NtHumanReply>>>();
        let (dtx_tx, done_tx_rx) = mpsc::channel::<mpsc::Sender<NtAgentDone>>();
        let spawner: NtAgentSpawner = Box::new(move |p: &AgentProfile, goal: &str| {
            let (rep_tx, rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
            let (done_tx, done_rx) = mpsc::channel::<NtAgentDone>();
            let _ = log_tx.send((p.name.to_string(), goal.to_string(), 7));
            let _ = crx_tx.send(rep_rx);
            let _ = dtx_tx.send(done_tx);
            NtAgentTask {
                name: p.name.to_string(),
                goal: goal.to_string(),
                steps_cap: 7,
                rep_tx,
                done_rx,
            }
        });
        (
            spawner,
            T4FakeSpawn {
                log,
                child_rx,
                done_tx_rx,
            },
        )
    }

    fn t4_app(spawner: NtAgentSpawner) -> NtTuiApp {
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        NtTuiApp::new("g".to_string(), pool, vec![], vec![]).with_agent_spawner(spawner)
    }

    #[test]
    fn test_gate_demands_plan_rejects_ask_only() {
        // T4 探针 P1（纯函数面）：摘 !can_act 判据（改恒放行）⇒ 本测试红。
        let demands = vec![
            t4_demand("a1", NtDemandKind::Ask),
            t4_demand("r1", NtDemandKind::ReviewFusion),
        ];
        let (visible, auto) = gate_demands(Preset::Plan, &demands);
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].id, "r1", "审查项照常上人面");
        assert_eq!(auto.len(), 1);
        assert_eq!(auto[0].demand_id.as_deref(), Some("a1"));
        assert!(!auto[0].approved, "执行审批被门驳回");
        assert!(auto[0].text.contains("plan"), "理由含 preset 键");
        // FullAccess：原样可见，零拦截。
        let (visible, auto) = gate_demands(Preset::FullAccess, &demands);
        assert_eq!(visible.len(), 2);
        assert!(auto.is_empty());
    }

    #[test]
    fn test_channel_gate_shortcircuits_plan_ask() {
        // T4 探针 P1（通道面）：摘 prompt 门分支 ⇒ 本测试阻塞或红。
        let (tx, rx_ev) = mpsc::channel::<UiEvent>();
        let (_rep_tx, rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let plan_idx = builtin_index("plan").expect("plan 在表内");
        let ch = NtChannelHuman::new(tx, rep_rx)
            .with_agent_gate(Arc::new(NtAgentGate::new(plan_idx)));
        let replies = ch.prompt("窗", &[t4_demand("a1", NtDemandKind::Ask)]);
        assert_eq!(replies.len(), 1);
        assert_eq!(replies[0].demand_id.as_deref(), Some("a1"));
        assert!(!replies[0].approved, "plan 门驳回执行审批");
        match rx_ev.try_recv() {
            Ok(UiEvent::Note { text }) => assert!(text.contains("自动驳回"), "Note 留痕"),
            _ => panic!("应发 Note 留痕（不静默）"),
        }
        assert!(rx_ev.try_recv().is_err(), "不得发空 Demands（防清屏）");
    }

    #[test]
    fn test_channel_gate_fullaccess_still_asks_human() {
        // 非最严画像半段：照常上人面、由人决定（零变更）。
        let (tx, rx_ev) = mpsc::channel::<UiEvent>();
        let (rep_tx, rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let build_idx = builtin_index("build").expect("build 在表内");
        let ch = NtChannelHuman::new(tx, rep_rx)
            .with_agent_gate(Arc::new(NtAgentGate::new(build_idx)));
        rep_tx
            .send(vec![NtHumanReply {
                demand_id: Some("a1".to_string()),
                text: "准".to_string(),
                approved: true,
            }])
            .expect("预投回复");
        let replies = ch.prompt("窗", &[t4_demand("a1", NtDemandKind::Ask)]);
        assert_eq!(replies.len(), 1);
        assert!(replies[0].approved, "build 门照常由人批准");
        match rx_ev.try_recv() {
            Ok(UiEvent::Demands { demands, .. }) => {
                assert_eq!(demands.len(), 1, "单未被人面门拦")
            }
            _ => panic!("应发 Demands"),
        }
    }

    #[test]
    fn test_agent_invocation_spawns_and_routes() {
        // T4：`@explore 目标` ⇒ 消费＋起子会话＋实录；子会话活跃期呈递路由子口。
        let (spawner, fake) = t4_fake_spawner();
        let mut app = t4_app(spawner);
        app.state.input = "@explore 查 A".to_string();
        let (rep_tx, rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let cancel = Arc::new(AtomicBool::new(false));
        let quit = app_key(&mut app, &rep_tx, &cancel, KeyCode::Enter, KeyModifiers::empty(), 0);
        assert!(!quit);
        assert_eq!(app.agent_tasks.len(), 1);
        assert!(app.state.input.is_empty(), "唤起即清输入");
        let (name, goal, cap) = fake.log.try_recv().expect("启动器被调用");
        assert_eq!((name.as_str(), goal.as_str(), cap), ("explore", "查 A", 7));
        assert!(
            app.state
                .transcript
                .iter()
                .any(|l| l.contains("@explore 子会话启动")),
            "实录留痕"
        );
        // 路由：子会话活跃 ⇒ 人手呈递走子口，父口零串扰。
        app.state.collected = vec!["子会话的答复".to_string()];
        app.finish_input(&rep_tx);
        let child_rep_rx = fake.child_rx.try_recv().expect("子口收端已交出");
        let batch = child_rep_rx.try_recv().expect("子口收到呈递");
        assert_eq!(batch.len(), 1);
        assert_eq!(batch[0].text, "子会话的答复");
        assert!(rep_rx.try_recv().is_err(), "父口未被串扰");
    }

    #[test]
    fn test_agent_invocation_unknown_passes_through() {
        // T4 探针 P4：摘 invocable_agent 校验（改恒消费）⇒ 本测试红。
        let (spawner, fake) = t4_fake_spawner();
        let mut app = t4_app(spawner);
        app.state.input = "@nope 查 B".to_string();
        let (rep_tx, _rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let cancel = Arc::new(AtomicBool::new(false));
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Enter, KeyModifiers::empty(), 0);
        assert!(app.agent_tasks.is_empty(), "未知名不起会话");
        assert_eq!(
            app.state.collected,
            vec!["@nope 查 B".to_string()],
            "逐字节落回提交流程（不吞文本）"
        );
        assert!(fake.log.try_recv().is_err());
    }

    #[test]
    fn test_agent_escape_and_known_noninvocable_and_empty_goal() {
        let (spawner, fake) = t4_fake_spawner();
        let mut app = t4_app(spawner);
        let (rep_tx, _rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let cancel = Arc::new(AtomicBool::new(false));
        // `@@` 转义：字面 @ 去一穿透（`//` 同律）。
        app.state.input = "@@hi".to_string();
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Enter, KeyModifiers::empty(), 0);
        assert_eq!(app.state.collected, vec!["@hi".to_string()]);
        app.state.collected.clear(); // 相位隔离（前一相位已入收集）。
        // 已知但不可唤起（主 agent）：消费＋提示防误发。
        app.state.input = "@build 干活".to_string();
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Enter, KeyModifiers::empty(), 1);
        assert!(app.state.collected.is_empty(), "已知名不落回");
        assert!(app.agent_tasks.is_empty());
        assert!(
            app.state
                .transcript
                .iter()
                .any(|l| l.contains("不是可唤起的子 agent"))
        );
        // 空目标：消费＋用法提示。
        app.state.input = "@explore".to_string();
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Enter, KeyModifiers::empty(), 2);
        assert!(app.state.transcript.iter().any(|l| l.contains("需要目标文本")));
        assert!(fake.log.try_recv().is_err(), "三次皆未起会话");
    }

    #[test]
    fn test_agent_task_done_feeds_parent_reply() {
        // T4：终态回灌父应答口（总体意见形态）；任务移除＝路由回父。
        let (spawner, fake) = t4_fake_spawner();
        let mut app = t4_app(spawner);
        app.state.input = "@explore 查 C".to_string();
        let (rep_tx, rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let cancel = Arc::new(AtomicBool::new(false));
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Enter, KeyModifiers::empty(), 0);
        let _child_rep_rx = fake.child_rx.try_recv().expect("子口");
        let done_tx = fake.done_tx_rx.try_recv().expect("终态发端");
        // 未发终态：poll 不动。
        app.poll_agent_tasks(&rep_tx);
        assert_eq!(app.agent_tasks.len(), 1, "空轮询不误判");
        assert!(rep_rx.try_recv().is_err(), "未终态不回灌");
        done_tx
            .send(NtAgentDone {
                name: "explore".to_string(),
                status: "Converged".to_string(),
                rounds: 2,
                answer: "结论 X".to_string(),
            })
            .expect("发终态");
        app.poll_agent_tasks(&rep_tx);
        assert!(app.agent_tasks.is_empty(), "终态后任务移除（路由回父）");
        let batch = rep_rx.try_recv().expect("父口收到回灌");
        assert_eq!(batch.len(), 1);
        assert_eq!(batch[0].demand_id, None);
        assert!(batch[0].approved, "总体意见形态");
        assert!(batch[0].text.contains("[@explore 子会话 Converged｜2 轮]"));
        assert!(batch[0].text.contains("结论 X"));
        assert!(
            app.state.transcript.iter().any(|l| l.contains("子会话 Converged")),
            "实录留痕"
        );
    }

    #[test]
    fn test_agent_gate_syncs_from_tab_and_reads_preset() {
        // T4：Tab 循环 → 门同步（端到端半段）；越界 fail-closed＝None。
        let (spawner, _fake) = t4_fake_spawner();
        let gate = Arc::new(NtAgentGate::new(0));
        let pool = Arc::new(NtFreePoolAsk::new(vec![]));
        let mut app = NtTuiApp::new("g".to_string(), pool, vec![], vec![])
            .with_agent_spawner(spawner)
            .with_agent_gate(gate.clone());
        let (rep_tx, _rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let cancel = Arc::new(AtomicBool::new(false));
        assert_eq!(gate.get(), 0);
        // 第一 Tab：空名 → build（缺省物化）；门保持 0。
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Tab, KeyModifiers::empty(), 0);
        assert_eq!(app.state.active_agent, "build");
        assert_eq!(gate.get(), 0);
        // 第二 Tab：→ plan；门同步 1（工作线程将读到 Plan 画像）。
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Tab, KeyModifiers::empty(), 1);
        assert_eq!(app.state.active_agent, "plan");
        assert_eq!(gate.get(), 1);
        assert_eq!(
            gate.profile().expect("plan 在表内").name,
            "plan",
            "门读到 plan 画像"
        );
        // 越界 fail-closed：None（prompt 门处取最严 Preset::Plan）。
        assert!(NtAgentGate::new(200).profile().is_none());
    }

    /// N3（2026-10-20）：子会话门**只许收窄、不许提权**。
    /// 回归钉：父=plan（Plan）＋ 子=general（FullAccess）⇒ 子门读出的 preset 必须是 Plan。
    #[test]
    fn child_gate_cannot_widen_beyond_parent_preset() {
        let parent_idx = builtin_index("plan").expect("builtin plan");
        let child_idx = builtin_index("general").expect("builtin general");
        // 子画像本身是 FullAccess
        assert_eq!(
            NtAgentGate::new(child_idx).profile().map(|p| p.preset),
            Some(Preset::FullAccess)
        );
        // 带父上限（Plan）⇒ 子门被压到 Plan（**提权被拒**）
        assert_eq!(
            NtAgentGate::with_cap(child_idx, Preset::Plan)
                .profile()
                .map(|p| p.preset),
            Some(Preset::Plan)
        );
        // 上限更窄（Standard < FullAccess）⇒ 子被压到 Standard。
        // 2026-10-20 修正：本断言初版写的是「仍是 FullAccess」，**期望写错** ——
        // 档序是 `Plan < Standard < FullAccess`（窄 → 宽）⇒ Standard 比 FullAccess **更窄**，
        // 故「只许收窄」规则下必须压到 Standard。该用例此前是**死用例**（被插进另一个
        // 测试函数内部 ⇒ Rust 允许嵌套 fn ⇒ 编译过但**从不注册进测试清单**），
        // 复活后立刻变红 ⇒ 红的是断言，不是实现。
        assert_eq!(
            NtAgentGate::with_cap(child_idx, Preset::Standard)
                .profile()
                .map(|p| p.preset),
            Some(Preset::Standard)
        );
        // 上限比子宽（FullAccess > 子自身 Plan）⇒ **不放宽**，维持子自身档位。
        let explore_idx = builtin_index("explore").expect("builtin explore");
        assert_eq!(
            NtAgentGate::new(explore_idx).profile().map(|p| p.preset),
            Some(Preset::Plan)
        );
        assert_eq!(
            NtAgentGate::with_cap(explore_idx, Preset::FullAccess)
                .profile()
                .map(|p| p.preset),
            Some(Preset::Plan)
        );
        let _ = parent_idx;
    }

    // --- T9：布局与补全四件（DESIGN-NEOCODE-T9-LAYOUT-2026-10-18） ------------

    fn t9_app(pool_models: Vec<String>) -> NtTuiApp {
        let pool = Arc::new(NtFreePoolAsk::new(pool_models));
        NtTuiApp::new("g".to_string(), pool, vec![], vec![])
    }

    #[test]
    fn test_sidebar_geom_gates() {
        // T9 探针 P3：摘 split() 调用（硬编码回宽屏畅开）⇒ 92 列断言红。
        let mut s = NtTuiState::new("", &[], String::new(), 1, vec![]);
        s.show_sidebar = true;
        assert!(sidebar_geom(&s, 92).is_none(), "92 列不分栏（split 阈值 93）");
        let g = sidebar_geom(&s, 93).expect("93 列应分栏");
        assert_eq!(g.chat_cols + g.panel_cols, 93);
        assert!(g.panel_cols >= PANEL_MIN_COLS, "面板不低于最小宽");
        // 缩放：忽略 divider，保 chat 最小宽。
        s.sidebar_zoomed = true;
        let g = sidebar_geom(&s, 120).expect("缩放态分栏");
        assert_eq!(g.chat_cols, CHAT_MIN_COLS, "缩放保 chat 最小宽");
        assert_eq!(g.panel_cols, 120 - CHAT_MIN_COLS);
        // 关侧栏：无几何（即使超宽）。
        s.show_sidebar = false;
        assert!(sidebar_geom(&s, 200).is_none(), "关侧栏无几何");
    }

    #[test]
    fn test_launchpad_param_row_values() {
        // T9：值源全真（§T9-3 值源表）：model=pin/轮转中；mode=有效名；
        // permission=preset.key()；effort=展示（E10 无选择位）。
        let mut app = t9_app(vec!["m1".to_string()]);
        let row = launchpad_param_row(&app);
        assert_eq!(row.model, "轮转中", "未 pin ⇒ 轮转中");
        assert_eq!(row.mode, "build", "空 active_agent ⇒ 表首 build（fail-closed）");
        assert_eq!(row.permission, "full-access", "build preset 键");
        assert_eq!(row.effort, "-", "无条目 ⇒ -");
        // efforts 展示源＝pin 条目（无 pin 时仍 -，展示不假造）。
        app.state.active_agent = "plan".to_string();
        let row = launchpad_param_row(&app);
        assert_eq!(row.mode, "plan");
        assert_eq!(row.permission, "plan", "plan preset 键");
        // 无画像名落 "?"（不猜）。
        app.state.active_agent = "nosuch".to_string();
        assert_eq!(launchpad_param_row(&app).permission, "?");
    }

    #[test]
    fn test_launchpad_segments_budget() {
        // T9 探针 P4：摘 layout_row（裸拼接）⇒ 窄预算丢弃序断言红。
        let app = t9_app(vec!["m1".to_string()]);
        let wide = launchpad_segments(&app, 80);
        assert!(
            wide.iter().all(|s| matches!(s, SegOut::Kept(_))),
            "宽预算全留"
        );
        let narrow = launchpad_segments(&app, 10);
        assert!(matches!(narrow[0], SegOut::Kept(_)), "model 留最长");
        assert!(matches!(narrow[3], SegOut::Dropped), "窄预算先丢 permission");
    }

    #[test]
    fn test_launchpad_open_ring_walk_esc() {
        // T9 探针 P5：摘模态臂的 ring.next/prev（改不动）⇒ 环行走断言红。
        let mut app = t9_app(vec![]);
        let (rep_tx, _rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let cancel = Arc::new(AtomicBool::new(false));
        assert!(!app_key(
            &mut app,
            &rep_tx,
            &cancel,
            KeyCode::Char('l'),
            KeyModifiers::ALT,
            1_000
        ));
        assert!(app.launchpad.is_some(), "Alt+L 开命令板");
        assert_eq!(app.launchpad.as_ref().map(|lp| lp.ring.focus()), Some(0));
        // 5 槽环：↓×5 回绕回 0；↑ 回绕到 4；Tab=next 回 0。
        for _ in 0..5 {
            app_key(&mut app, &rep_tx, &cancel, KeyCode::Down, KeyModifiers::empty(), 1_000);
        }
        assert_eq!(
            app.launchpad.as_ref().map(|lp| lp.ring.focus()),
            Some(0),
            "5 槽环回绕"
        );
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Up, KeyModifiers::empty(), 1_000);
        assert_eq!(
            app.launchpad.as_ref().map(|lp| lp.ring.focus()),
            Some(4),
            "↑ 回绕到提示槽"
        );
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Tab, KeyModifiers::empty(), 1_000);
        assert_eq!(
            app.launchpad.as_ref().map(|lp| lp.ring.focus()),
            Some(0),
            "Tab=next 回模型槽"
        );
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Esc, KeyModifiers::empty(), 1_000);
        assert!(app.launchpad.is_none(), "Esc 关命令板");
    }

    #[test]
    fn test_launchpad_mode_activation_cycles_and_syncs_gate() {
        // T9：激活「模式」⇒ primary_next 循环＋生效门幂等同步＋留模态（活预演）。
        let gate = Arc::new(NtAgentGate::new(1));
        let mut app = t9_app(vec![]).with_agent_gate(gate.clone());
        let (rep_tx, _rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let cancel = Arc::new(AtomicBool::new(false));
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Char('l'), KeyModifiers::ALT, 1_000);
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Down, KeyModifiers::empty(), 1_000);
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Down, KeyModifiers::empty(), 1_000);
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Enter, KeyModifiers::empty(), 1_000);
        assert_eq!(app.state.active_agent, "build", "空 ⇒ 表首 build（与 T4 Tab 同律）");
        assert_eq!(gate.get(), builtin_index("build").expect("build"), "门同步 build");
        assert!(app.launchpad.is_some(), "模式激活留模态");
        assert!(
            app.launchpad.as_ref().and_then(|lp| lp.note.as_ref()).is_some(),
            "note 留痕"
        );
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Enter, KeyModifiers::empty(), 1_000);
        assert_eq!(app.state.active_agent, "plan", "再激活 ⇒ 循环到 plan");
        assert_eq!(gate.get(), builtin_index("plan").expect("plan"), "门同步 plan");
        assert!(
            app.state.transcript.iter().any(|l| l.contains("主 agent → plan")),
            "实录留痕"
        );
    }

    #[test]
    fn test_launchpad_model_activation_opens_picker() {
        let mut app = t9_app(vec!["m1".to_string(), "m2".to_string()]);
        let (rep_tx, _rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let cancel = Arc::new(AtomicBool::new(false));
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Char('l'), KeyModifiers::ALT, 1_000);
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Enter, KeyModifiers::empty(), 1_000);
        assert!(app.launchpad.is_none(), "模型激活关模态");
        assert!(app.state.picker.is_some(), "开选择器（复用 Alt+P 路径）");
    }

    #[test]
    fn test_launchpad_empty_pool_note_not_silent() {
        // 池空 ⇒ note 如实提示（不静默、不假开）。
        let mut app = t9_app(vec![]);
        let (rep_tx, _rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let cancel = Arc::new(AtomicBool::new(false));
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Char('l'), KeyModifiers::ALT, 1_000);
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Enter, KeyModifiers::empty(), 1_000);
        assert!(app.launchpad.is_some(), "池空不开选择器");
        assert!(app.state.picker.is_none());
        assert!(
            app.launchpad
                .as_ref()
                .and_then(|lp| lp.note.as_deref())
                .is_some_and(|n| n.contains("池为空")),
            "池空 note"
        );
    }

    #[test]
    fn test_launchpad_effort_permission_notes() {
        // effort/权限激活＝note（effort 引 E10 在册；权限派生自主 agent）。
        let mut app = t9_app(vec![]);
        let (rep_tx, _rep_rx) = mpsc::channel::<Vec<NtHumanReply>>();
        let cancel = Arc::new(AtomicBool::new(false));
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Char('l'), KeyModifiers::ALT, 1_000);
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Down, KeyModifiers::empty(), 1_000);
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Enter, KeyModifiers::empty(), 1_000);
        assert!(
            app.launchpad
                .as_ref()
                .and_then(|lp| lp.note.as_deref())
                .is_some_and(|n| n.contains("E10")),
            "effort note 引 E10 在册（无执行面）"
        );
        // 行走清 note；到权限槽激活 ⇒ 派生 note。
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Down, KeyModifiers::empty(), 1_000);
        assert!(
            app.launchpad.as_ref().and_then(|lp| lp.note.as_ref()).is_none(),
            "环行走清 note"
        );
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Down, KeyModifiers::empty(), 1_000);
        app_key(&mut app, &rep_tx, &cancel, KeyCode::Enter, KeyModifiers::empty(), 1_000);
        assert!(
            app.launchpad
                .as_ref()
                .and_then(|lp| lp.note.as_deref())
                .is_some_and(|n| n.contains("权限随主 agent") && n.contains("build")),
            "权限 note 派生"
        );
    }

    #[test]
    fn test_launchpad_tips_rotation_and_repaint() {
        // tips：~10s 自动轮转；手动转重置计时；仅下标变化才请求重绘（跳帧纪律）。
        let mut lp = NtLaunchpad::new(0);
        assert_eq!(lp.tip_index(0), 0);
        assert_eq!(lp.tip_index(NtLaunchpad::TIP_ROTATE_MS - 1), 0);
        assert_eq!(lp.tip_index(NtLaunchpad::TIP_ROTATE_MS), 1, "10s 自动加一");
        lp.rotate_manual(5_000);
        assert_eq!(lp.tip_index(5_000), 1, "手动转显示下一条");
        assert_eq!(
            lp.tip_index(5_000 + NtLaunchpad::TIP_ROTATE_MS),
            2,
            "手动转重置计时"
        );
        // 主环 tick：下标变化才请求重绘。
        let mut app = t9_app(vec![]);
        app.launchpad = Some(NtLaunchpad::new(0));
        // 沉淀调度器初始两帧（`new()` 初始 outstanding=1：启动先跑两帧）。
        app.repaint.begin_pass();
        app.repaint.begin_pass();
        assert!(!app.repaint_pending(), "沉淀后无待重绘");
        app.tick_launchpad(0);
        assert!(!app.repaint_pending(), "未到轮转点不请求重绘");
        app.tick_launchpad(NtLaunchpad::TIP_ROTATE_MS);
        assert!(app.repaint_pending(), "轮转点请求重绘");
        // 关闭后 tick 零动作。
        app.launchpad = None;
        app.repaint.begin_pass();
        app.repaint.begin_pass();
        app.tick_launchpad(NtLaunchpad::TIP_ROTATE_MS * 2);
        assert!(!app.repaint_pending(), "关模态后 tick 零动作");
    }

    // ── I4 预览卡（B11 接线消费点）────────────────────────────────────

    /// 测试夹具：极简合法 PNG（IHDR 足够 `png_dims` 判；不解码像素）。
    fn tiny_png(w: u32, h: u32) -> Vec<u8> {
        let mut v = vec![0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A];
        v.extend_from_slice(&13u32.to_be_bytes());
        v.extend_from_slice(b"IHDR");
        v.extend_from_slice(&w.to_be_bytes());
        v.extend_from_slice(&h.to_be_bytes());
        v.extend_from_slice(&[8, 6, 0, 0, 0]);
        v
    }

    #[test]
    fn test_preview_open_close_gates() {
        let mut app = t9_app(vec![]);
        // 空路径 ⇒ 提示行，不开卡。
        open_image_preview(&mut app, "  ");
        assert!(app.preview.is_none());
        assert!(
            app.state.transcript.iter().any(|l| l.contains("用法：/img")),
            "缺用法提示"
        );
        // 非 PNG ⇒ 拒开 + 明确提示（不崩溃）。
        let dir = std::env::temp_dir().join(format!("nt_tui_preview_t1_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        let bad = dir.join("bad.txt");
        std::fs::write(&bad, b"not a png").expect("write");
        open_image_preview(&mut app, bad.to_str().expect("path"));
        assert!(app.preview.is_none());
        assert!(
            app.state.transcript.iter().any(|l| l.contains("不是 PNG")),
            "缺拒开提示"
        );
        // 合法 PNG ⇒ 开卡（id 唯一、初始 Fit、尺寸来自 IHDR）。
        let png = dir.join("ok.png");
        std::fs::write(&png, tiny_png(4, 6)).expect("write");
        open_image_preview(&mut app, png.to_str().expect("path"));
        let p = app.preview.as_ref().expect("应开卡");
        assert_eq!(p.dims, (4, 6));
        assert_eq!(p.zoom, NtPreviewZoom::Fit);
        assert_eq!(p.id, 1);
        assert_eq!(p.name, "ok.png");
        // 关闭 ⇒ 卡移除且 id 进待删队列（绘制后清理）。
        close_image_preview(&mut app);
        assert!(app.preview.is_none());
        assert_eq!(app.preview_delete, Some(1));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_preview_reopen_queues_old_id_for_cleanup() {
        let mut app = t9_app(vec![]);
        let dir = std::env::temp_dir().join(format!("nt_tui_preview_t2_{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        let a = dir.join("a.png");
        std::fs::write(&a, tiny_png(2, 2)).expect("write");
        open_image_preview(&mut app, a.to_str().expect("path"));
        assert_eq!(app.preview.as_ref().map(|p| p.id), Some(1));
        // 直接换图（不经关闭）⇒ 旧 id 必须进清理队列（防叠影）。
        open_image_preview(&mut app, a.to_str().expect("path"));
        assert_eq!(app.preview.as_ref().map(|p| p.id), Some(2));
        assert_eq!(app.preview_delete, Some(1), "换图先记旧图清理");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_preview_keys_modal_takeover() {
        let mut app = t9_app(vec![]);
        app.preview = Some(NtImagePreview {
            path: "x.png".into(),
            name: "x.png".into(),
            png: tiny_png(2, 2),
            dims: (2, 2),
            zoom: NtPreviewZoom::Fit,
            id: 7,
            emit_key: None,
            gallery: nt_gallery::Gallery::new(vec![]),
            gal_failed: Vec::new(),
        });
        let (tx, _rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        // 普通键入被吞（不透传：不落输入行）。
        app.state.input.clear();
        let quit = app_key(
            &mut app,
            &tx,
            &cancel,
            KeyCode::Char('x'),
            KeyModifiers::NONE,
            100,
        );
        assert!(!quit);
        assert!(app.state.input.is_empty(), "预览开着时键入不得透传");
        // + / - 走缩放环（Fit→100%→Fit）。
        let _ = app_key(
            &mut app,
            &tx,
            &cancel,
            KeyCode::Char('+'),
            KeyModifiers::NONE,
            200,
        );
        assert_eq!(
            app.preview.as_ref().map(|p| p.zoom),
            Some(NtPreviewZoom::Pct(100))
        );
        let _ = app_key(
            &mut app,
            &tx,
            &cancel,
            KeyCode::Char('-'),
            KeyModifiers::NONE,
            300,
        );
        assert_eq!(app.preview.as_ref().map(|p| p.zoom), Some(NtPreviewZoom::Fit));
        // Esc 关（模态臂在双击回退钟之前——单击只关预览）。
        let _ = app_key(
            &mut app,
            &tx,
            &cancel,
            KeyCode::Esc,
            KeyModifiers::NONE,
            400,
        );
        assert!(app.preview.is_none());
        assert_eq!(app.preview_delete, Some(7));
    }

    // ── I6 画廊／caret-peek ─────────────────────────────────────────────

    #[test]
    fn test_gallery_open_lists_sources_and_counts() {
        let dir = std::env::temp_dir().join(format!("nt_gallery_open_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        let a = dir.join("a.png");
        let b = dir.join("b.png");
        std::fs::write(&a, tiny_png(2, 2)).expect("write a");
        std::fs::write(&b, tiny_png(3, 3)).expect("write b");
        let mut app = t9_app(vec![]);
        // 草稿引用（token 序）＋实录引用（行序）。
        app.state.input = format!("看看 {} 这张", a.to_str().expect("p"));
        app.state
            .transcript
            .push(format!("已写入 {}", b.to_str().expect("p")));
        open_gallery(&mut app);
        let p = app.preview.as_ref().expect("开卡");
        assert_eq!(p.gallery.len(), 2, "草稿＋实录两项");
        assert_eq!(p.gallery.counter(), Some((1, 2)));
        assert_eq!(p.path, a.to_str().expect("p"), "停首项（草稿序先）");
        // 永不预取：只有首项字节在手（＝a 的尺寸）。
        assert_eq!(p.dims, (2, 2));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_gallery_empty_notes() {
        let mut app = t9_app(vec![]);
        open_gallery(&mut app);
        assert!(app.preview.is_none());
        assert!(
            app.state
                .transcript
                .last()
                .map(|l| l.contains("画廊为空"))
                .unwrap_or(false),
            "空廊给用法行"
        );
    }

    #[test]
    fn test_gallery_nav_no_wrap_loads_target() {
        // 探针靶：改回绕 ⇒ 本测试两端断言红。
        let dir = std::env::temp_dir().join(format!("nt_gallery_nav_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        let files: Vec<std::path::PathBuf> = ["a.png", "b.png", "c.png"]
            .iter()
            .enumerate()
            .map(|(i, n)| {
                let f = dir.join(n);
                std::fs::write(&f, tiny_png(i as u32 + 2, 2)).expect("write");
                f
            })
            .collect();
        let strs: Vec<&str> = files.iter().map(|f| f.to_str().expect("p")).collect();
        let mut app = t9_app(vec![]);
        app.state.input = strs.join(" ");
        open_gallery(&mut app);
        assert_eq!(app.preview.as_ref().map(|p| p.path.as_str()), Some(strs[0]));
        nav_gallery(&mut app, 1);
        {
            let p = app.preview.as_ref().expect("b 在");
            assert_eq!(p.path, strs[1]);
            assert_eq!(p.dims, (3, 2), "切图加载目标字节（只读目标）");
            assert_eq!(p.emit_key, None, "新图发射键复位");
        }
        nav_gallery(&mut app, 1);
        assert_eq!(app.preview.as_ref().map(|p| p.path.as_str()), Some(strs[2]));
        nav_gallery(&mut app, 1);
        assert_eq!(
            app.preview.as_ref().map(|p| p.path.as_str()),
            Some(strs[2]),
            "末端不进（不回绕）"
        );
        nav_gallery(&mut app, -1);
        nav_gallery(&mut app, -1);
        assert_eq!(app.preview.as_ref().map(|p| p.path.as_str()), Some(strs[0]));
        nav_gallery(&mut app, -1);
        assert_eq!(
            app.preview.as_ref().map(|p| p.path.as_str()),
            Some(strs[0]),
            "首端不前"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_gallery_nav_skips_failed_items() {
        let dir = std::env::temp_dir().join(format!("nt_gallery_skip_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        let files: Vec<std::path::PathBuf> = ["a.png", "b.png", "c.png"]
            .iter()
            .map(|n| {
                let f = dir.join(n);
                std::fs::write(&f, tiny_png(2, 2)).expect("write");
                f
            })
            .collect();
        let strs: Vec<&str> = files.iter().map(|f| f.to_str().expect("p")).collect();
        let mut app = t9_app(vec![]);
        app.state.input = strs.join(" ");
        open_gallery(&mut app);
        // 目标文件消失（读失败）⇒ 跳过并记忆。
        std::fs::remove_file(&files[1]).expect("rm b");
        nav_gallery(&mut app, 1);
        let p = app.preview.as_ref().expect("卡仍在");
        assert_eq!(p.path, strs[2], "跳坏项直达 c");
        assert_eq!(p.gal_failed, vec![1], "坏项记忆");
        assert!(
            app.state.transcript.iter().any(|l| l.contains("读图失败")),
            "失败如实入实录"
        );
        // 回程也跳坏项。
        nav_gallery(&mut app, -1);
        assert_eq!(app.preview.as_ref().map(|p| p.path.as_str()), Some(strs[0]));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_gallery_known_failed_item_not_reloaded() {
        // 已知坏项不重试：跳过时不得再尝试加载（实录失败行恰一条）。
        // 探针靶：首跳闭包失效（|_| false）⇒ 回程重载 b ⇒ 失败行 2 条红。
        let dir = std::env::temp_dir().join(format!("nt_gallery_noreload_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        let files: Vec<std::path::PathBuf> = ["a.png", "b.png", "c.png"]
            .iter()
            .map(|n| {
                let f = dir.join(n);
                std::fs::write(&f, tiny_png(2, 2)).expect("write");
                f
            })
            .collect();
        let strs: Vec<&str> = files.iter().map(|f| f.to_str().expect("p")).collect();
        let mut app = t9_app(vec![]);
        app.state.input = strs.join(" ");
        open_gallery(&mut app);
        std::fs::remove_file(&files[1]).expect("rm b");
        nav_gallery(&mut app, 1); // b 失败 ⇒ 落在 c（失败行 1 条）
        nav_gallery(&mut app, -1); // 回程：b 是已知坏项 ⇒ 跳过不重试
        assert_eq!(
            app.preview.as_ref().map(|p| p.path.as_str()),
            Some(strs[0]),
            "回程应落 a"
        );
        let failures = app
            .state
            .transcript
            .iter()
            .filter(|l| l.contains("读图失败"))
            .count();
        assert_eq!(failures, 1, "已知坏项不得再尝试加载（不重试）");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_gallery_switch_delete_only_if_emitted() {
        // stale 守卫：未发射过的旧图不排队删除（无叠影可删——防删除话暴）。
        let dir = std::env::temp_dir().join(format!("nt_gallery_del_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        let a = dir.join("a.png");
        let b = dir.join("b.png");
        std::fs::write(&a, tiny_png(2, 2)).expect("write");
        std::fs::write(&b, tiny_png(2, 2)).expect("write");
        let mut app = t9_app(vec![]);
        app.state.input = format!(
            "{} {}",
            a.to_str().expect("p"),
            b.to_str().expect("p")
        );
        open_gallery(&mut app);
        nav_gallery(&mut app, 1);
        assert_eq!(app.preview_delete, None, "旧图未发射 ⇒ 不排队删除");
        // 模拟已发射：emit_key 落位后切图 ⇒ 旧 id 入删除队列。
        let old_id = app.preview.as_ref().map(|p| p.id).expect("在");
        if let Some(p) = app.preview.as_mut() {
            p.emit_key = Some((1, 1, 2, 2));
        }
        nav_gallery(&mut app, -1);
        assert_eq!(app.preview_delete, Some(old_id), "已发射 ⇒ 删旧防叠影");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_peek_opens_on_path_ref_and_closes_on_leave() {
        let dir = std::env::temp_dir().join(format!("nt_peek_open_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        let a = dir.join("p.png");
        std::fs::write(&a, tiny_png(2, 2)).expect("write");
        let path = a.to_str().expect("p").to_string();
        let mut app = t9_app(vec![]);
        app.state.input = format!("看 {path} 好");
        app.state.cursor = 3; // 路径内（"看 "＝2 字符）
        sync_peek(&mut app);
        let pk = app.peek.as_ref().expect("peek 开");
        assert_eq!(pk.path, path);
        assert_eq!(pk.emit_key, None);
        assert_eq!(app.peek_delete, None, "未发射不排队删除");
        // 光标移开 ⇒ 自关。
        app.state.cursor = 0;
        sync_peek(&mut app);
        assert!(app.peek.is_none(), "离开引用自关");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_peek_lookalike_token_without_attachment_is_text() {
        // 关键反例（I4 同律）：`[Image #3]` 无附件表 ⇒ 普通文本，不给 peek。
        let mut app = t9_app(vec![]);
        app.state.input = "看 [Image #3] 好".to_string();
        app.state.cursor = 5;
        sync_peek(&mut app);
        assert!(app.peek.is_none(), "形状像＋表里无＝文本");
    }

    #[test]
    fn test_peek_dismiss_upgrade_and_draft_untouched() {
        let dir = std::env::temp_dir().join(format!("nt_peek_up_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::create_dir_all(&dir);
        let a = dir.join("p.png");
        std::fs::write(&a, tiny_png(2, 2)).expect("write");
        let path = a.to_str().expect("p").to_string();
        let mut app = t9_app(vec![]);
        app.state.input = format!("看 {path} 好");
        app.state.cursor = 3;
        sync_peek(&mut app);
        assert!(app.peek.is_some());
        let input_before = app.state.input.clone();
        let cursor_before = app.state.cursor;
        let (tx, _rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        // Enter ⇒ 升级为模态卡（不改稿）。
        let _ = app_key(&mut app, &tx, &cancel, KeyCode::Enter, KeyModifiers::NONE, 100);
        assert!(app.preview.is_some(), "升级模态");
        assert!(app.peek.is_none(), "peek 收");
        assert_eq!(app.preview.as_ref().map(|p| p.path.as_str()), Some(path.as_str()));
        assert_eq!(app.state.input, input_before, "不改稿：正文不动");
        assert_eq!(app.state.cursor, cursor_before, "不改稿：光标不动");
        // 关模态：升级后拒按——引用未变不复现。
        let _ = app_key(&mut app, &tx, &cancel, KeyCode::Esc, KeyModifiers::NONE, 200);
        assert!(app.preview.is_none());
        sync_peek(&mut app);
        assert!(app.peek.is_none(), "升级后拒按：引用未变不复现");
        // 离开引用再回来 ⇒ 拒按清除 ⇒ 自开。
        app.state.cursor = 0;
        sync_peek(&mut app);
        app.state.cursor = 3;
        sync_peek(&mut app);
        assert!(app.peek.is_some(), "离开引用后自开恢复");
        // Esc 拒按关闭；未发射 ⇒ 无删除排队。
        let _ = app_key(&mut app, &tx, &cancel, KeyCode::Esc, KeyModifiers::NONE, 300);
        assert!(app.peek.is_none());
        assert_eq!(app.peek_delete, None, "未发射不排队删除");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_peek_card_geometry_clamps() {
        use ratatui::layout::Rect;
        let r = peek_card_rect(Rect {
            x: 0,
            y: 0,
            width: 100,
            height: 40,
        });
        assert!(r.width <= 44 && r.height <= 14);
        assert!(r.x + r.width <= 100 && r.y + r.height <= 40);
        // 极小窗：箍回原区、不 panic。
        let r = peek_card_rect(Rect {
            x: 0,
            y: 0,
            width: 10,
            height: 5,
        });
        assert!(r.x + r.width <= 10 && r.y + r.height <= 5, "{r:?}");
        let r = peek_card_rect(Rect {
            x: 3,
            y: 7,
            width: 20,
            height: 6,
        });
        assert!(r.x >= 3 && r.y >= 7 && r.x + r.width <= 23 && r.y + r.height <= 13);
    }

    #[test]
    fn test_gallery_slash_dispatch() {
        assert_eq!(dispatch_slash("/gallery"), NtSlash::Gallery);
        assert_eq!(dispatch_slash("/gallery x"), NtSlash::Gallery);
        assert_eq!(dispatch_slash("/galleryx"), NtSlash::Unknown, "前缀碰撞防误判");
    }

    #[test]
    fn test_preview_zoom_cycles() {
        let mut z = NtPreviewZoom::Fit;
        for expect in [
            NtPreviewZoom::Pct(100),
            NtPreviewZoom::Pct(200),
            NtPreviewZoom::Pct(400),
            NtPreviewZoom::Pct(800),
            NtPreviewZoom::Fit,
        ] {
            z = z.next();
            assert_eq!(z, expect, "next 环序");
        }
        let mut z = NtPreviewZoom::Fit;
        for expect in [
            NtPreviewZoom::Pct(800),
            NtPreviewZoom::Pct(400),
            NtPreviewZoom::Pct(200),
            NtPreviewZoom::Pct(100),
            NtPreviewZoom::Fit,
        ] {
            z = z.prev();
            assert_eq!(z, expect, "prev 逆环序");
        }
        assert_eq!(NtPreviewZoom::Fit.pct(), None);
        assert_eq!(NtPreviewZoom::Pct(200).pct(), Some(200));
        assert_eq!(NtPreviewZoom::Fit.label(), "Fit");
        assert_eq!(NtPreviewZoom::Pct(800).label(), "800%");
    }

    #[test]
    fn test_preview_card_geometry_centered_margins() {
        use ratatui::layout::Rect;
        let area = Rect {
            x: 0,
            y: 0,
            width: 80,
            height: 24,
        };
        let card = preview_card_rect(area);
        assert_eq!((card.width, card.height), (76, 20), "~95% 保边");
        assert_eq!((card.x, card.y), (2, 2), "居中");
        let img = preview_image_area(card);
        assert_eq!((img.x, img.y), (3, 3));
        assert_eq!((img.width, img.height), (74, 17), "减边框与底行");
        // 小窗不塌缩（下限 12×6，再箍回区域）。
        let small = Rect {
            x: 0,
            y: 0,
            width: 10,
            height: 5,
        };
        let card = preview_card_rect(small);
        assert_eq!((card.width, card.height), (10, 5));
        assert_eq!(preview_image_area(card).height, 2);
    }

    #[test]
    fn test_fit_middle_truncation() {
        assert_eq!(fit_middle("abc", 10), "abc", "不超宽原样");
        let out = fit_middle("/very/long/path/to/file.png", 12);
        assert!(out.chars().count() <= 12, "{out}");
        assert!(out.contains('…'), "{out}");
        assert!(out.ends_with(".png") || out.ends_with("png"), "保尾: {out}");
        assert_eq!(fit_middle("abcdef", 3), "abcdef", "预算过小不截（保安全）");
    }
}

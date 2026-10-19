//! # nt_dialogue_tui — 对话终端的 TUI 形态
//!
//! 借鉴映射（Claude Code + opencode，2026）：
//!
//! | 来源 | 模式 | 本终端映射 |
//! |---|---|---|
//! | Claude | 底栏 status line（模型/上下文%/花费） | 底栏：轮次·内需数·置信·模型·键位 |
//! | Claude | Ctrl+O 详情显隐 | Ctrl+O 切换需求详情窗 |
//! | Claude | Esc 结束/中断；空回行为 | Esc/空回/Ctrl+C/D = 结束本轮输入（对齐 Stalled 语义） |
//! | Claude | Ctrl+S 暂存，Up/Down 历史 | 同样：输入暂存 + 跨轮历史 |
//! | Claude | `?` 空输入帮助，`/` 命令 | `?` 覆盖层 + `/help` 行命令 |
//! | Claude | Enter 提交 / Ctrl+J 换行 | 同样（v1 单行输入，Ctrl+J 预留） |
//! | opencode | 右侧 sidebar（>120 列自动开，折叠区） | 右栏：融合结论/内需单/池状态，窄屏自动收 |
//! | opencode | PermissionPrompt 行内确认 | ok/no 行协议即确认框的文本形态 |
//! | opencode | tool 行 pending/complete/failed | 需求单行 kind 标签 + 计数 |
//!
//! ## v1 边界（诚实声明）
//! - `NtHumanChannel::prompt` 的阻塞语义不变：TUI 只替换"打印+读行"，
//!   循环/融合/池子一行不用动；终端建不起（管道/CI）自动回退 stdin 行式。
//! - 真事件驱动（流式答案、执行中 Esc 中断、模型切换面板）要拆消息通道，
//!   列入 v2，不在本文件撒谎。
//!
//! # Safety
//! - ratatui + crossterm 标准全屏流程，`Drop` 守卫必还终端，无 unsafe (R-P1)。
//! - 生产代码无 `unwrap/expect/panic`。

use crate::l1_action::nt_action_facade::{NtDemand, NtDemandKind, NtHumanChannel, NtHumanReply};
use crate::l1_action::nt_stdin_human::NtStdinHuman;
use crate::l1_action::nt_tui_theme as theme;
use nt_neocode_rules::nt_neocode_agent::{invocable_profiles, primary_next};
use nt_neocode_rules::nt_neocode_complete::{classify_query, rank as complete_rank, QueryKind};
use nt_neocode_rules::nt_neocode_esc::EscContext;
use nt_neocode_rules::nt_neocode_gate::{self as gate, Delivery, Key as GateKey};
use nt_neocode_rules::nt_neocode_vim::{VimBuffer, VimKey, VimOutcome};
use nt_neocode_rules::nt_neocode_keymap::Action;
use nt_neocode_rules::{keymap_help_line, Keymap};
use std::collections::{HashMap, HashSet};
use std::io::{IsTerminal, Write};
use std::sync::Mutex;

use crossterm::{
    event::{self, Event, KeyCode, KeyModifiers},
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
// 状态（纯数据 + 纯状态机，可测）
// ============================================================================

/// TUI 会话状态。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct NtTuiState {
    pub goal: String,
    pub fused_line: String,
    pub transcript: Vec<String>,
    pub demands: Vec<NtDemand>,
    pub pool_line: String,
    pub round_no: usize,
    pub input: String,
    /// 光标（字符下标，CJK 安全；v2 编辑器）。
    pub cursor: usize,
    /// 实录滚动偏移（鼠标滚轮/PageUpDown；0 = 底部跟随）。
    pub scroll: usize,
    pub history: Vec<String>,
    pub hist_idx: Option<usize>,
    pub stash: Option<String>,
    pub show_sidebar: bool,
    pub show_details: bool,
    pub show_help: bool,
    /// 模型选择器（F2/Alt+P/`/model` 开；None = 关闭）。
    pub picker: Option<NtPicker>,
    /// 选择器候选（TUI App 注入池模型；空 = 选择器打不开）。
    pub pool_models: Vec<String>,
    /// E10 条目（provider/effort 元数据）；空 ⇒ 退化单列（无 tabs）。
    /// `#[serde(default)]`：旧检查点无此键仍可读。
    #[serde(default)]
    pub model_entries: Vec<nt_neocode_rules::NtModelEntry>,
    /// 本轮已收集的回复行（`parse_lines` 的输入）。
    pub collected: Vec<String>,
    /// L11 保持队列（Esc 中断后驻留，不自动重发；空回恰好一次发出）。
    ///
    /// 语义镜像 `nt_neocode_rules::HeldQueue`（`take_all` 排空恰好一次 /
    /// `send_draft` 永不打包 / `take_all_with_draft` 先 held 后草稿），但存
    /// `Vec<String>` 而非 `HeldQueue`：本状态要进检查点 serde，而 `HeldQueue`
    /// 无 serde 派生。漂移由 `tests::held_queue_conformance` 锁死。
    /// `#[serde(default)]`：旧检查点无此键仍可读。
    #[serde(default)]
    pub held: Vec<String>,
    /// L11：当前 turn 是否运行中（运行中 Enter=steer / Tab=排队 / Ctrl+Enter=打断）。
    ///
    /// v1 `NtTuiHuman::prompt` 回路恒为 false（阻塞单轮，无并发 turn）；
    /// 由引擎/App 层经 `set_turn_running` 置位。`#[serde(default)]` 理由同上。
    #[serde(default)]
    pub turn_running: bool,
    /// T4：生效主 agent 名（Tab 空闲循环切换；空串＝回表首的缺省态）。
    ///
    /// 由 App 层经 `primary_next` 置位；跨线程「生效门」镜像见
    /// `nt_tui_app::NtAgentGate`（工作线程读它做需求单准入）。
    /// `#[serde(default)]`：旧检查点无此键仍可读（空串＝缺省）。
    #[serde(default)]
    pub active_agent: String,
    /// B-4 改键表（启动期由配置文件注入；默认表即默认行为）。
    ///
    /// 2026-10-18 改造：Wave A 首版存「一览行字符串」（逐键解析＋单绑定
    /// 表达力——多绑定/解绑在字符串里丢失），现改持 `Keymap` 本体，
    /// remap/unbind 全语义直达派发面。
    /// `#[serde(default)]`：旧检查点无此键 ⇒ 回默认表（Keymap 已 serde）。
    #[serde(default)]
    pub keymap: Keymap,
    /// L9 vim 缓冲（`/vim` 会话级开关；None＝关）。
    /// `#[serde(skip)]`：vim 态是会话瞬态，检查点不持久化（恢复即 INSERT 关态）。
    #[serde(skip)]
    pub vim: Option<VimBuffer>,
    /// T9：侧栏缩放态（Alt+Z；几何模型＝`nt_neocode_sidepanel::split`）。
    /// `#[serde(default)]`：旧检查点无此键仍可读。
    #[serde(default)]
    pub sidebar_zoomed: bool,
    /// T9：`@` 补全菜单（重算/接受/关闭由 `apply_key` 收口，DESIGN-NEOCODE-T9-LAYOUT-2026-10-18 §T9-4）。
    /// `#[serde(skip)]`：菜单是会话瞬态，检查点不持久化（恢复即关）。
    #[serde(skip)]
    pub completion: Option<NtCompletion>,
    /// T9：Esc 关过的 token 起点（字符下标；「Esc 只关当前 token」的静默令牌：
    /// 同 token 续打不重开，换 token/无 token 即清）。
    /// `#[serde(skip)]`：瞬态同 `completion`。
    #[serde(skip)]
    pub completion_muted: Option<usize>,
}

/// T9：`@` 补全菜单状态（纯数据；`refresh_completion` 单点维护）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NtCompletion {
    /// token 起点（字符下标；含 `@`）。
    pub start: usize,
    /// token 终点（字符下标；不含；到下一个空白或行尾）。
    pub end: usize,
    /// 候选（`rank` 排序后）。
    pub items: Vec<String>,
    /// 选中下标（clamp 语义，对齐 picker）。
    pub sel: usize,
}

impl NtTuiState {
    /// 检查点文件名后缀（P1-1a：调用方拼会话目录＋本后缀；读老文件靠 `#[serde(default)]` 前向兼容）。
    pub const CHECKPOINT_SUFFIX: &str = ".tui-checkpoint.json";

    /// 落检查点（JSON pretty；`/` 触发点与恢复命令归 W3-B11 输入环，本函数只管字节）。
    pub fn save_checkpoint(&self, path: &std::path::Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| format!("检查点序列化失败：{e}"))?;
        std::fs::write(path, json).map_err(|e| format!("检查点落盘失败：{e}"))?;
        Ok(())
    }

    /// 读检查点（缺文件／坏 JSON 即 Err，不 panic；vim 态恢复为关）。
    pub fn load_checkpoint(path: &std::path::Path) -> Result<Self, String> {
        let raw =
            std::fs::read_to_string(path).map_err(|e| format!("检查点读取失败：{e}"))?;
        serde_json::from_str(&raw).map_err(|e| format!("检查点解析失败：{e}"))
    }
}

/// 模型选择器状态（opencode F2 式模糊单；E10 加 provider 维）。
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct NtPicker {
    pub filter: String,
    pub cursor: usize,
    pub selected: usize,
    /// E10 provider tabs（空＝无维，直列模型——扁平契约不变）。
    /// `#[serde(default)]`：旧检查点无此键仍可读。
    #[serde(default)]
    pub providers: Vec<String>,
    /// 当前 provider tab 下标（`providers` 非空时才消费）。
    #[serde(default)]
    pub provider_idx: usize,
}

impl NtPicker {
    pub fn new() -> Self {
        Self {
            filter: String::new(),
            cursor: 0,
            selected: 0,
            providers: Vec::new(),
            provider_idx: 0,
        }
    }

    /// E10：开选择器时按条目装配 tabs（provider 数 ≤1 或全 local ⇒ 无 tabs）。
    pub fn with_entries(mut self, entries: &[nt_neocode_rules::NtModelEntry]) -> Self {
        let mut providers: Vec<String> = Vec::new();
        for e in entries {
            let known_local = e.provider == "local";
            if !known_local && !providers.contains(&e.provider) {
                providers.push(e.provider.clone());
            }
        }
        self.providers = providers;
        self
    }

    /// 当前 tab 的 provider 名（无 tabs ⇒ `None`）。
    pub fn active_provider(&self) -> Option<&str> {
        self.providers.get(self.provider_idx).map(String::as_str)
    }

    /// 下一/上一 tab（回绕；无 tabs 空操作）。
    pub fn next_provider(&mut self) {
        if !self.providers.is_empty() {
            self.provider_idx = (self.provider_idx + 1) % self.providers.len();
        }
    }

    pub fn prev_provider(&mut self) {
        if !self.providers.is_empty() {
            self.provider_idx =
                (self.provider_idx + self.providers.len() - 1) % self.providers.len();
        }
    }

    /// 过滤后候选（空 query 全量；大小写不敏感子串；保序）。
    /// 无 tabs ⇒ 与旧扁平行为逐字一致（契约冻结）。
    pub fn items(&self, models: &[String]) -> Vec<String> {
        picker_filter(models, &self.filter)
    }

    /// E10 带维候选：先按当前 provider tab 圈定 id，再走模糊过滤。
    /// 无 tabs ⇒ 退化为 `items`（同一次 query 过滤）。
    pub fn items_scoped(
        &self,
        models: &[String],
        entries: &[nt_neocode_rules::NtModelEntry],
    ) -> Vec<String> {
        let Some(prov) = self.active_provider() else {
            return self.items(models);
        };
        let scoped: Vec<String> = entries
            .iter()
            .filter(|e| e.provider == prov)
            .map(|e| e.id.clone())
            .filter(|id| models.contains(id))
            .collect();
        picker_filter(&scoped, &self.filter)
    }
}

impl Default for NtPicker {
    fn default() -> Self {
        Self::new()
    }
}

/// 纯函数：模糊过滤（子串即中）。
pub fn picker_filter(models: &[String], query: &str) -> Vec<String> {
    if query.trim().is_empty() {
        return models.to_vec();
    }
    let q = query.to_lowercase();
    models
        .iter()
        .filter(|m| m.to_lowercase().contains(&q))
        .cloned()
        .collect()
}

impl NtTuiState {
    pub fn new(
        window: &str,
        demands: &[NtDemand],
        pool_line: String,
        round_no: usize,
        history: Vec<String>,
    ) -> Self {
        let lines: Vec<String> = window.lines().map(|l| l.to_string()).collect();
        Self {
            goal: extract_line(window, "目标："),
            fused_line: extract_line(window, "融合结论"),
            transcript: lines,
            demands: demands.to_vec(),
            pool_line,
            round_no,
            input: String::new(),
            cursor: 0,
            scroll: 0,
            history,
            hist_idx: None,
            stash: None,
            show_sidebar: true,
            show_details: false,
            show_help: false,
            picker: None,
            pool_models: Vec::new(),
            model_entries: Vec::new(),
            collected: Vec::new(),
            held: Vec::new(),
            turn_running: false,
            active_agent: String::new(),
            keymap: Keymap::defaults(),
            vim: None,
            sidebar_zoomed: false,
            completion: None,
            completion_muted: None,
        }
    }

    /// B-4 改键表注入（派发面查表＋help 一览行同源；默认表即默认行为）。
    pub fn with_keymap(mut self, keymap: Keymap) -> Self {
        self.keymap = keymap;
        self
    }

    /// 注入池模型（选择器/`/pool` 数据源；App 层调用）。
    pub fn with_pool_models(mut self, models: Vec<String>) -> Self {
        self.pool_models = models;
        self
    }

    /// E10：注入条目（provider/effort 元数据）；空 ⇒ 退化单列。
    pub fn with_model_entries(mut self, entries: Vec<nt_neocode_rules::NtModelEntry>) -> Self {
        self.model_entries = entries;
        self
    }

    // -- L11 投递语义（纯状态操作，可测；渲染/引擎只读） --------------------

    /// 保持队列长度（状态行「还有 N 条保持消息」用）。
    pub fn held_count(&self) -> usize {
        self.held.len()
    }

    /// 输入区上方驻留视图（渲染链消费；本文件只给数据，不画）。
    pub fn held_view(&self) -> &[String] {
        &self.held
    }

    /// 运行开关（引擎/App 层在 turn 起停时调用；v1 prompt 回路恒为 false）。
    pub fn set_turn_running(&mut self, running: bool) {
        self.turn_running = running;
    }

    /// 空回取走全部保持消息（按序，队列排空 ⇒ 恰好一次）。
    /// 镜像 `HeldQueue::take_all`。
    pub fn drain_held(&mut self) -> Vec<String> {
        std::mem::take(&mut self.held)
    }

    /// 输入字符数（光标运算统一走字符下标）。
    pub fn input_len_chars(&self) -> usize {
        self.input.chars().count()
    }

    /// 光标所在（行，行内列），字符级。
    pub fn cursor_row_col(&self) -> (usize, usize) {
        let mut row = 0;
        let mut col = 0;
        for (i, c) in self.input.chars().enumerate() {
            if i >= self.cursor {
                break;
            }
            if c == '\n' {
                row += 1;
                col = 0;
            } else {
                col += 1;
            }
        }
        (row, col)
    }

    /// 底栏 status line（Claude 式）：轮次·内需·置信·模型·已收集·键位。
    /// L9：vim 开时尾缀模式徽（INSERT/NORMAL）。
    pub fn status_line(&self) -> String {
        let mut s = format!(
            "第{}轮 · 内需{} · 已收集{} · {} · {} · Enter提交 空回结束 Esc结束 Ctrl+O详情 F2/Ctrl+B侧栏 Alt+L命令板 ?帮助",
            self.round_no,
            self.demands.len(),
            self.collected.len(),
            if self.fused_line.is_empty() {
                "暂无结论".to_string()
            } else {
                self.fused_line.clone()
            },
            if self.pool_line.is_empty() {
                "模型：未指定".to_string()
            } else {
                self.pool_line.clone()
            }
        );
        if let Some(v) = self.vim.as_ref() {
            s.push_str(match v.mode() {
                nt_neocode_rules::nt_neocode_vim::VimMode::Insert => " · VIM:INSERT",
                nt_neocode_rules::nt_neocode_vim::VimMode::Normal => " · VIM:NORMAL",
            });
            if let Some(d) = v.search_draft() {
                s.push_str(&format!(" · /{d}"));
            }
        }
        s
    }

    /// 侧栏行（opencode 式折叠区 meanings）：结论 / 内需单 / 池。
    /// 需求单行走 `demand_row_text`（渲染侧再套 `demand_style` 配色）。
    pub fn sidebar_lines(&self) -> Vec<String> {
        let mut out = vec![format!(
            "融合：{}",
            if self.fused_line.is_empty() {
                "（暂无）".to_string()
            } else {
                self.fused_line.clone()
            }
        )];
        out.push(format!("内需（{}）：", self.demands.len()));
        for d in &self.demands {
            out.push(demand_row_text(d, self.show_details));
        }
        out.push(format!("池：{}", self.pool_line));
        out
    }
}

/// 需求单行文本（纯函数，侧栏与测试共用）。
pub fn demand_row_text(d: &NtDemand, detailed: bool) -> String {
    if detailed {
        format!("[{}] {}：{}", d.id, d.kind.label(), d.text)
    } else {
        format!("[{}] {}", d.id, d.kind.label())
    }
}

/// 需求单配色 —— 已平移至 [`crate::l1_action::nt_tui_theme::demand`]。
///
/// ⛔ 2026-10-05：本函数原为唯一定义，现改为**纯转出**（不是第二份定义）。
/// 理由：配色真源必须唯一，否则 v1/v2 会各自漂移。
/// 保留旧名 `demand_style` 是为了不动 2 个渲染调用点与 4 条测试断言；
/// 若直接删名，测试里钉死调色板的断言会一并失效（那是覆盖率的倒退）。
pub use crate::l1_action::nt_tui_theme::demand as demand_style;

/// 从窗口文本按前缀取行（render() 格式的逆操作）。
pub fn extract_line(window: &str, prefix: &str) -> String {
    window
        .lines()
        .find(|l| l.trim_start().starts_with(prefix))
        .map(|l| l.trim().to_string())
        .unwrap_or_default()
}

/// 按键处理结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TuiKeyOutcome {
    Continue,
    /// 结束本轮输入（Esc/空回/Ctrl+C/D/`.` 行）。
    Finish,
    /// 选择器选中模型（v2：App 层接池定点）。
    Pick(String),
}

// ============================================================================
// L11 投递语义（纯函数，可测；`apply_key` 只做薄接线）
// ============================================================================

/// v1 回路的 `/` 命令表（`delivery_for` 的判定依据）。
///
/// v1 只有 `?`（非斜杠）与 `/help`（见 `help_lines_v1` 契约）；其余 `/x` 行在
/// v1 是普通收集行。运行中按上游规则（`gate::decide` 经命令表区分）：表内 ⇒
/// `RunCommand`（命令永远是命令），表外 `/word` 形 ⇒ skill 手势 steer。
pub const DIALOGUE_CMD_TABLE: &[&str] = &["/help", "/vim", "/checkpoint", "/resume"];

/// L11 投递分类（纯函数）：`gate::decide` 的 v1 薄封装。
///
/// `is_running` 取自 `state.turn_running`；按键映射：Enter→`Key::Enter`、
/// Tab→`Key::Tab`、Ctrl+Enter→`Key::CtrlEnter`，其余→`Key::Other`。
/// 不变量：表内 `/` 命令行永远 `RunCommand`，不 steer。
pub fn delivery_for(is_running: bool, key: GateKey, input: &str) -> Delivery {
    gate::decide(is_running, key, input, DIALOGUE_CMD_TABLE)
}

/// Esc 上下文投影（纯函数）：v1 状态 → `esc_step` 输入。
///
/// 无对应层级的一律 false（v1 无图片预览/`/`命令菜单/`@`文件菜单/鼠标选区/
/// 输入框选区）；`last_esc_ms: None`（双击 rewind 要时钟，`apply_key` 无时钟 ⇒
/// 该臂 v1 不可达，由调用方经 `esc_step` 另行处理；见 `Rewind` 文档）。
/// 选择器开时 `queue_selector_open=true`，但该分支由 `apply_key_picker` 先行
/// 消费（`apply_key` 主臂到不了），此处只做投影真值。
pub fn esc_context_for(state: &NtTuiState) -> EscContext {
    EscContext {
        help_open: state.show_help,
        image_preview_open: false,
        command_menu_open: false,
        file_menu_open: false,
        input_selection: false,
        mouse_selection_active: false,
        queue_selector_open: state.picker.is_some(),
        turn_running: state.turn_running,
        input_non_empty: !state.input.trim().is_empty(),
        last_esc_ms: None,
    }
}

/// 纯状态机：按键 → 变异 state，返回是否结束本轮。
/// 键位（Claude/opencode 对齐）：Enter 提交行；空回结束；Esc 清空→再按结束；
/// Up/Down 历史；Ctrl+S 暂存；Ctrl+O 详情；F2/Ctrl+B 侧栏；`?` 空输入帮助。
///
/// T9 收口：落状态机后单点重算 `@` 补全菜单（所有编辑/移动路径零散落；
/// DESIGN-NEOCODE-T9-LAYOUT-2026-10-18 §T9-4）。
pub fn apply_key(state: &mut NtTuiState, code: KeyCode, mods: KeyModifiers) -> TuiKeyOutcome {
    let out = apply_key_inner(state, code, mods);
    refresh_completion(state);
    out
}

fn apply_key_inner(state: &mut NtTuiState, code: KeyCode, mods: KeyModifiers) -> TuiKeyOutcome {
    let ctrl = mods.contains(KeyModifiers::CONTROL);
    let alt = mods.contains(KeyModifiers::ALT);

    // 选择器开时：按键只喂选择器，不漏进输入框
    if state.picker.is_some() {
        return apply_key_picker(state, code, ctrl);
    }

    // T9：补全菜单开时 scope 键（↑/↓/Tab/Enter/Esc——其余穿透继续打字；
    // 对齐 picker「开时全权」先例。DESIGN-NEOCODE-T9-LAYOUT-2026-10-18 §T9-4）。
    if state.completion.is_some() {
        match code {
            KeyCode::Up | KeyCode::Down | KeyCode::Tab | KeyCode::Esc => {
                return apply_key_completion(state, code);
            }
            KeyCode::Enter if !ctrl && !alt => {
                return apply_key_completion(state, code);
            }
            _ => {}
        }
    }

    // L9 vim 门：开时可翻译键走 vim 机；修饰组合键回落正常臂
    // （Ctrl+O 详情等在 vim 下照常用）；未翻译键同样回落。
    if state.vim.is_some() {
        if let Some(out) = apply_key_vim(state, code, ctrl, alt) {
            return out;
        }
    }

    // B-4：改键表（typed）——选择器/补全/vim 门之后、内置臂之前。
    // 2026-10-18 修正：Wave A 首版字符串查表在 picker 之前，与设计注释
    // 矛盾（字符改键会抢选择器输入）；且一览行只能表达单键位，多绑定/解绑
    // 在字符串里丢失。现查 `Keymap` 本体（零逐键解析、全语义），可改动作的
    // 内置臂已摘除（表即权威：unbind 即刻失效）。Help 空输入守卫在
    // `apply_keymap_action` 内——拒绝时按键落回下方插入臂。
    if let Some(action) = combo_from_key(code, mods).and_then(|c| state.keymap.lookup(&c)) {
        if let Some(out) = apply_keymap_action(state, action) {
            return out;
        }
    }

    match (code, ctrl, alt) {
        (KeyCode::Esc, _, _) => {
            // L11 Esc 阶梯（与 `esc_step` 可达臂对齐；鼠标/选区/菜单层 v1 不存在，
            // 双击 rewind 要时钟故 v1 不可达）：
            // help 开 → 先关 help（草稿不动）；运行中 → 打断并保持（不自动重发）；
            // 非空 → 清空进历史；空 → 结束。
            if state.show_help {
                state.show_help = false;
                return TuiKeyOutcome::Continue;
            }
            if state.turn_running {
                // InterruptAndHold：只有"撤回"的草稿才保持（`HeldQueue::hold`
                // 的调用方前置条件）；v1 无后端确认通道，Esc 中断即视为撤回信号。
                // held 驻留输入区上方（`held_view`），此处绝不自动重发。
                state.turn_running = false;
                if !state.input.trim().is_empty() {
                    state.history.push(state.input.clone());
                    state.held.push(state.input.clone());
                    state.input.clear();
                    state.cursor = 0;
                    state.hist_idx = None;
                }
                return TuiKeyOutcome::Continue;
            }
            if state.input.trim().is_empty() {
                return TuiKeyOutcome::Finish;
            }
            // 有草稿：进历史后清空（Claude 双 Esc 语义的一半）
            state.history.push(state.input.clone());
            state.input.clear();
            state.cursor = 0;
            state.hist_idx = None;
            TuiKeyOutcome::Continue
        }
        // L11：Ctrl+C/D 结束本轮，但保留队列（上游：「Ctrl+C keeps the queue」）⇒ 不碰 held。
        (KeyCode::Char('c'), true, _) | (KeyCode::Char('d'), true, _) => TuiKeyOutcome::Finish,
        (KeyCode::Char('s'), true, _) => {
            if state.input.trim().is_empty() {
                if let Some(stashed) = state.stash.take() {
                    state.input = stashed;
                    state.cursor = state.input_len_chars();
                }
            } else {
                state.stash = Some(state.input.clone());
                state.input.clear();
                state.cursor = 0;
            }
            state.hist_idx = None;
            TuiKeyOutcome::Continue
        }
        // 2026-10-18：`Ctrl+O`／`Alt+P`／`Ctrl+B`／`Alt+Z` 内置臂已摘除——
        // 四者均为可改动作（Details／ModelPicker／SidePanel／ZoomPanel），
        // 由上方改键表（默认表含同键位）唯一派发；摘臂使 unbind 即刻失效。
        // `F2` 是 SidePanel 的固定别名（不在改键表——DESIGN §T9-2），保留。
        (KeyCode::F(2), _, _) => {
            state.show_sidebar = !state.show_sidebar;
            TuiKeyOutcome::Continue
        }
        (KeyCode::Up, _, _) => {
            if move_cursor_row(state, true) {
                return TuiKeyOutcome::Continue;
            }
            if !state.history.is_empty() {
                let next = match state.hist_idx {
                    None => state.history.len() - 1,
                    Some(0) => 0,
                    Some(i) => i - 1,
                };
                state.hist_idx = Some(next);
                state.input = state.history[next].clone();
                state.cursor = state.input_len_chars();
            }
            TuiKeyOutcome::Continue
        }
        (KeyCode::Down, _, _) => {
            if move_cursor_row(state, false) {
                return TuiKeyOutcome::Continue;
            }
            match state.hist_idx {
                None => {}
                Some(i) if i + 1 >= state.history.len() => {
                    state.hist_idx = None;
                    state.input.clear();
                    state.cursor = 0;
                }
                Some(i) => {
                    state.hist_idx = Some(i + 1);
                    state.input = state.history[i + 1].clone();
                    state.cursor = state.input_len_chars();
                }
            }
            TuiKeyOutcome::Continue
        }
        (KeyCode::Left, _, _) => {
            state.cursor = state.cursor.saturating_sub(1);
            TuiKeyOutcome::Continue
        }
        (KeyCode::Right, _, _) => {
            state.cursor = (state.cursor + 1).min(state.input_len_chars());
            TuiKeyOutcome::Continue
        }
        (KeyCode::Home, _, _) => {
            state.cursor = line_start(state);
            TuiKeyOutcome::Continue
        }
        (KeyCode::End, _, _) => {
            state.cursor = line_end(state);
            TuiKeyOutcome::Continue
        }
        (KeyCode::Char('j'), true, _) => {
            // Ctrl+J 换行（Claude 式；Enter 永远提交）
            insert_at_cursor(state, '\n');
            TuiKeyOutcome::Continue
        }
        (KeyCode::Tab, _, _) => {
            // L11：运行中 Tab＝排队（QueueFollowUp）：草稿进 held，输入清空，
            // 本轮不结束。
            if state.turn_running && !state.input.trim().is_empty() {
                state.history.push(state.input.clone());
                state.held.push(state.input.clone());
                state.input.clear();
                state.cursor = 0;
                state.hist_idx = None;
            } else {
                // T4：其余（v2 实际＝空闲）Tab＝「切主 agent」（OpenCode Tab 切主；
                // DESIGN-NEOCODE-T4-AGENTS-2026-10-18 §T4-2——旧「空闲 Ignore」
                // 由此有意识改判）。只写 active_agent，永不碰草稿；
                // 未知/空当前名回表首（fail-closed）。探针靶：摘 primary_next
                // 调用 ⇒ test_tab_idle_cycles_primary_agent 红。
                if let Some(next) = primary_next(&state.active_agent) {
                    if next.name != state.active_agent {
                        state.active_agent = next.name.to_string();
                        state.transcript.push(format!(
                            "…主 agent → {}（预设 {}）…",
                            next.name,
                            next.preset.key()
                        ));
                    }
                }
            }
            TuiKeyOutcome::Continue
        }
        (KeyCode::Enter, true, _) => {
            // L11：运行中 Ctrl+Enter＝打断即发（held 按序＋草稿一起发，队列排空，
            // 镜像 `HeldQueue::take_all_with_draft`；turn 停但本轮不结束）。
            // 空闲时 v1 无 turn 可打断 ⇒ 沿用 Enter 提交（单行终端习惯；
            // 与 `gate` 的 idle-Ignore 有意偏离，见单测）。
            if state.turn_running {
                state.turn_running = false;
                let mut out = std::mem::take(&mut state.held);
                if !state.input.trim().is_empty() {
                    state.history.push(state.input.clone());
                    out.push(state.input.clone());
                    state.collected.extend(out);
                    state.input.clear();
                    state.cursor = 0;
                    state.hist_idx = None;
                } else if !out.is_empty() {
                    state.collected.extend(out);
                }
                return TuiKeyOutcome::Continue;
            }
            apply_enter_line(state)
        }
        (KeyCode::Enter, _, _) => apply_enter_line(state),
        (KeyCode::Backspace, _, _) => {
            if state.cursor > 0 && state.cursor <= state.input_len_chars() {
                let mut chars: Vec<char> = state.input.chars().collect();
                chars.remove(state.cursor - 1);
                state.input = chars.into_iter().collect();
                state.cursor -= 1;
            }
            TuiKeyOutcome::Continue
        }
        (KeyCode::Delete, _, _) => {
            let len = state.input_len_chars();
            if state.cursor < len {
                let mut chars: Vec<char> = state.input.chars().collect();
                chars.remove(state.cursor);
                state.input = chars.into_iter().collect();
            }
            TuiKeyOutcome::Continue
        }
        // 2026-10-18：`?`（空输入帮助）内置臂已摘除——`?` 是改键表默认绑定
        // （help 动作在非空输入时拒绝消费、落回下方插入臂；unbind `?` 即关闭）。
        (KeyCode::Char(c), false, false) => {
            insert_at_cursor(state, c);
            state.hist_idx = None;
            TuiKeyOutcome::Continue
        }
        _ => TuiKeyOutcome::Continue,
    }
}

/// T9：补全菜单 scope 键（菜单开时；DESIGN-NEOCODE-T9-LAYOUT-2026-10-18 §T9-4）。
///
/// - ↑/↓ 移选（clamp，与 picker 同律）；Tab/Enter 接受（**保留 `@`**）；
/// - Esc 只关菜单（不落 Esc 阶梯——吸收律「Esc 只关当前 token」）。
///
/// 探针靶：摘接受臂的 `@` 保留（改纯插入）⇒ `test_completion_accept_keeps_at` 红；
/// 摘 Esc 分支 ⇒ `test_completion_esc_closes_only` 红。
fn apply_key_completion(state: &mut NtTuiState, code: KeyCode) -> TuiKeyOutcome {
    let Some((start, end, sel, len)) = state
        .completion
        .as_ref()
        .map(|c| (c.start, c.end, c.sel, c.items.len()))
    else {
        return TuiKeyOutcome::Continue;
    };
    match code {
        KeyCode::Up => {
            if let Some(c) = state.completion.as_mut() {
                c.sel = sel.saturating_sub(1);
            }
        }
        KeyCode::Down => {
            if let Some(c) = state.completion.as_mut() {
                c.sel = (sel + 1).min(len.saturating_sub(1));
            }
        }
        KeyCode::Tab | KeyCode::Enter => {
            // 接受律：保留 `@`，替换 [start+1, end) 为选中名（不吞 `@`＝
            // T4 行首唤起语义不破；替换整个 token 而非仅光标前段）。
            let name = state
                .completion
                .as_ref()
                .and_then(|c| c.items.get(sel))
                .cloned();
            if let Some(name) = name {
                let mut chars: Vec<char> = state.input.chars().collect();
                let end = end.min(chars.len());
                let start = start.min(end);
                if start < chars.len() && start < end {
                    let name_len = name.chars().count();
                    let _removed: Vec<char> =
                        chars.splice(start + 1..end, name.chars()).collect();
                    state.input = chars.into_iter().collect();
                    state.cursor = start + 1 + name_len;
                    state.hist_idx = None;
                }
            }
            state.completion = None;
        }
        KeyCode::Esc => {
            // 「Esc 只关当前 token」：记静默令牌起点（同 token 续打不重开）。
            if let Some(c) = state.completion.as_ref() {
                state.completion_muted = Some(c.start);
            }
            state.completion = None;
        }
        _ => {}
    }
    TuiKeyOutcome::Continue
}

/// T9：重算 `@` 补全菜单（DESIGN §T9-4）。
///
/// 扫描光标前最近 `@` token（词首 ∧ 非 `@@` 转义）；`classify_query` 判路径形
/// ⇒ 不弹（文件源 defer——§T9-7）；候选＝`invocable_profiles()` 名（`@` 真
/// 消费面同源）＋`rank` 排序；空结果即关。「保选中」＝同 token 起点保留 sel。
///
/// 探针靶：摘 PathScoped 门 ⇒ `test_completion_path_scoped_no_menu` 红。
fn refresh_completion(state: &mut NtTuiState) {
    // 选择器/vim 开时补全一律关（防叠加模态）。
    if state.picker.is_some() || state.vim.is_some() {
        state.completion = None;
        state.completion_muted = None;
        return;
    }
    let chars: Vec<char> = state.input.chars().collect();
    let cur = state.cursor.min(chars.len());
    // 光标前最近 `@`（词首 ∧ 非 `@@` 转义）。
    let mut start = None;
    let mut i = cur;
    while i > 0 {
        let c = chars[i - 1];
        if c.is_whitespace() {
            break;
        }
        if c == '@' {
            let boundary = i == 1 || chars[i - 2].is_whitespace();
            let escaped = chars.get(i) == Some(&'@');
            if boundary && !escaped {
                start = Some(i - 1);
            }
            break; // 只取最近一个 `@`
        }
        i -= 1;
    }
    let Some(start) = start else {
        state.completion = None;
        state.completion_muted = None;
        return;
    };
    // 「Esc 只关当前 token」：同 token 续打不重开；换 token 即清静默。
    if state.completion_muted == Some(start) {
        state.completion = None;
        return;
    }
    state.completion_muted = None;
    // token 终点：到下一个空白（或行尾）。
    let mut end = start + 1;
    while end < chars.len() && !chars[end].is_whitespace() {
        end += 1;
    }
    let frag_end = cur.min(end);
    let fragment: String = chars[start + 1..frag_end].iter().collect();
    if classify_query(&fragment) == QueryKind::PathScoped {
        state.completion = None;
        return;
    }
    let profiles = invocable_profiles();
    let names: Vec<&str> = profiles.iter().map(|p| p.name).collect();
    let ranked = complete_rank(&names, &fragment);
    // 完整名恰配 ⇒ 不再弹（接受后/手打完整名：无更多可滤；Enter 直落提交/唤起
    // ——防「接受后菜单重开 ⇒ Enter 永远被接受臂吃掉」死锁）。
    if ranked.is_empty() || ranked[0].eq_ignore_ascii_case(&fragment) {
        state.completion = None;
        return;
    }
    // 「保选中」：同 token 起点保留 sel（钳制）。
    let keep = state
        .completion
        .as_ref()
        .filter(|c| c.start == start)
        .map(|c| c.sel)
        .unwrap_or(0);
    let sel = keep.min(ranked.len() - 1);
    state.completion = Some(NtCompletion {
        start,
        end,
        items: ranked.into_iter().map(str::to_string).collect(),
        sel,
    });
}

/// B-4：从按键构造规范化 combo 串（如 `ctrl+y`、`alt+y`、`y`、`enter`）。
/// 只做形状转换，不做语义判断（固定键/冲突由 keymap 表与调用方保证）。
fn combo_from_key(code: KeyCode, mods: KeyModifiers) -> Option<String> {
    let mut prefix = String::new();
    if mods.contains(KeyModifiers::CONTROL) {
        prefix.push_str("ctrl+");
    }
    if mods.contains(KeyModifiers::ALT) {
        prefix.push_str("alt+");
    }
    // SHIFT：字母保留（`'A'` 与 `'a'` 是可区分的两个契约）；符号字符的
    // SHIFT 已体现在字形本身（kitty 协议下 `?` 报 `shift+?`，与配置面写法
    // `?` 脱钩——2026-10-18 归一：非字母字符不带 `shift+` 前缀）。
    if mods.contains(KeyModifiers::SHIFT)
        && match code {
            KeyCode::Char(c) => c.is_ascii_alphabetic(),
            _ => true,
        }
    {
        prefix.push_str("shift+");
    }
    let body = match code {
        KeyCode::Char(c) => c.to_ascii_lowercase().to_string(),
        KeyCode::Esc => "esc".to_string(),
        KeyCode::Enter => "enter".to_string(),
        KeyCode::Tab => "tab".to_string(),
        KeyCode::Up => "up".to_string(),
        KeyCode::Down => "down".to_string(),
        KeyCode::Left => "left".to_string(),
        KeyCode::Right => "right".to_string(),
        KeyCode::Home => "home".to_string(),
        KeyCode::End => "end".to_string(),
        KeyCode::Backspace => "backspace".to_string(),
        KeyCode::Delete => "delete".to_string(),
        KeyCode::Insert => "insert".to_string(),
        KeyCode::PageUp => "pageup".to_string(),
        KeyCode::PageDown => "pagedown".to_string(),
        KeyCode::F(n) => format!("f{n}"),
        _ => return None,
    };
    Some(format!("{prefix}{body}"))
}

/// B-4：根据 Action 变异 TUI 状态（纯状态机，与 `apply_key` 同层可测）。
///
/// 返回 `None`＝本动作在当前上下文**拒绝消费**（键落回内置臂——现仅
/// Help 用：非空输入时 `?` 是普通字符）。`Some(outcome)`＝已消费。
///
/// 2026-10-18 修正两处与内置臂的错位（Wave A 首版）：
/// - `ZoomPanel`：首版此臂是 no-op，而映射先命中 ⇒ alt+z 在 ask 路径
///   被静默打断；现与摘除的内置臂同臂体（`sidebar_zoomed` 翻转）；
/// - `Help`：首版无空输入守卫（`?` 会吞掉打字）——守卫现落在此处。
fn apply_keymap_action(state: &mut NtTuiState, action: Action) -> Option<TuiKeyOutcome> {
    Some(match action {
        Action::Paste => {
            // paste：剪贴板粘贴（终端无法直接读剪贴板，v1 记为占位：
            // 输入 "[paste]" 占位，上游可替换为真剪贴板读取）。
            for c in "[paste]".chars() {
                insert_at_cursor(state, c);
            }
            state.hist_idx = None;
            TuiKeyOutcome::Continue
        }
        Action::HistorySearch => {
            // history-search：沿用 Up/Down 历史翻页的已有入口（v1 无独立面板）。
            TuiKeyOutcome::Continue
        }
        Action::ExternalEditor => {
            // external-editor：v1 无外部编辑器集成，占位不变。
            TuiKeyOutcome::Continue
        }
        Action::Details => {
            state.show_details = !state.show_details;
            TuiKeyOutcome::Continue
        }
        Action::Trajectory => {
            // trajectory：v1 无轨迹面板，占位不变。
            TuiKeyOutcome::Continue
        }
        Action::SidePanel => {
            state.show_sidebar = !state.show_sidebar;
            TuiKeyOutcome::Continue
        }
        Action::ZoomPanel => {
            // T9：侧栏缩放（与摘除的内置臂同臂体——几何＝nt_neocode_sidepanel::split）。
            state.sidebar_zoomed = !state.sidebar_zoomed;
            TuiKeyOutcome::Continue
        }
        Action::Help => {
            if !state.input.trim().is_empty() {
                return None; // 非空输入：`?` 是普通字符，落回插入臂
            }
            state.show_help = !state.show_help;
            TuiKeyOutcome::Continue
        }
        Action::CommandPalette => {
            // command-palette：v1 无命令面板，占位不变。
            TuiKeyOutcome::Continue
        }
        Action::ModelPicker => {
            if state.pool_models.is_empty() {
                return Some(TuiKeyOutcome::Continue);
            }
            let entries = state.model_entries.clone();
            state.picker = Some(NtPicker::new().with_entries(&entries));
            TuiKeyOutcome::Continue
        }
        Action::SessionDown | Action::SessionUp | Action::SessionLeft | Action::SessionRight => {
            // session 导航：v1 无父子会话，占位不变。
            TuiKeyOutcome::Continue
        }
    })
}

/// Enter 提交行（`apply_key` 的 Enter/Ctrl+Enter-空闲共用体；纯状态机可测）。
///
/// - 空回：先按序发出全部 held（`drain_held` ⇒ 恰好一次），再结束本轮；
///   无 held 时与旧行为完全一致（直接结束）。
/// - `?`/`/help`：切换帮助（命令走命令表，不 steer；运行中亦然）。
/// - `.`：结束（held 不动：`.` 是结束本轮，不是空回发送）。
///   slash 路径参数（P1-1b 纯部）：`/cmd <path>` 取 path；
///   裸 `/cmd` 取 `None`（调用方走默认／报用法）。
fn checkpoint_arg_path(line: &str) -> Option<std::path::PathBuf> {
    let (_, rest) = line.trim().split_once(char::is_whitespace)?;
    let p = rest.trim();
    if p.is_empty() {
        None
    } else {
        Some(std::path::PathBuf::from(p))
    }
}

/// - 有草稿：只发草稿，held 原样留下（永不打包；镜像 `HeldQueue::send_draft`）。
///   运行/空闲在此同宿（v1 的 steer 宿即收集管线；分类差异由 `delivery_for` 锁）。
fn apply_enter_line(state: &mut NtTuiState) -> TuiKeyOutcome {
    let line = state.input.clone();
    if line.trim().is_empty() {
        let held = state.drain_held();
        if !held.is_empty() {
            state.collected.extend(held);
        }
        return TuiKeyOutcome::Finish;
    }
    if line.trim() == "?" || line.trim() == "/help" {
        state.show_help = !state.show_help;
        state.input.clear();
        state.cursor = 0;
        state.hist_idx = None;
        return TuiKeyOutcome::Continue;
    }
    // L9 `/vim` 会话级开关（与 v2 `app_slash` 共用 [`toggle_vim`]）：开＝空
    // 缓冲（INSERT 态；命令文本本身不进缓冲）；关＝回写输入。命令走命令表
    //（永不 steer）。
    if line.trim() == "/vim" {
        toggle_vim(state);
        return TuiKeyOutcome::Continue;
    }
    // P1-1b `/checkpoint [path]` 存档：缺省写当前目录默认名；成功／失败皆实录留痕。
    if line.trim() == "/checkpoint" || line.trim().starts_with("/checkpoint ") {
        let path = checkpoint_arg_path(&line)
            .unwrap_or_else(|| std::path::PathBuf::from(format!("neocode-tui{}", NtTuiState::CHECKPOINT_SUFFIX)));
        let note = match state.save_checkpoint(&path) {
            Ok(()) => format!("检查点已存 {}", path.display()),
            Err(e) => format!("检查点存档失败：{e}"),
        };
        state.transcript.push(note);
        state.input.clear();
        state.cursor = 0;
        state.hist_idx = None;
        return TuiKeyOutcome::Continue;
    }
    // P1-1b `/resume <path>` 恢复：整体替换状态（vim 回关态）；失败保旧态＋留痕。
    if line.trim() == "/resume" || line.trim().starts_with("/resume ") {
        match checkpoint_arg_path(&line) {
            None => {
                state.transcript.push("用法：/resume <path>".to_string());
            }
            Some(path) => match NtTuiState::load_checkpoint(&path) {
                Ok(mut loaded) => {
                    loaded.input.clear();
                    loaded.cursor = 0;
                    loaded.hist_idx = None;
                    loaded.transcript.push(format!("已从 {} 恢复", path.display()));
                    *state = loaded;
                }
                Err(e) => {
                    state.transcript.push(format!("检查点恢复失败：{e}"));
                }
            },
        }
        state.input.clear();
        state.cursor = 0;
        state.hist_idx = None;
        return TuiKeyOutcome::Continue;
    }
    if line.trim() == "." {
        return TuiKeyOutcome::Finish;
    }
    state.history.push(line.clone());
    state.collected.push(line);
    state.input.clear();
    state.cursor = 0;
    state.hist_idx = None;
    TuiKeyOutcome::Continue
}

/// 光标处插入字符（字符下标，CJK 安全）。
fn insert_at_cursor(state: &mut NtTuiState, c: char) {
    let mut chars: Vec<char> = state.input.chars().collect();
    let pos = state.cursor.min(chars.len());
    chars.insert(pos, c);
    state.input = chars.into_iter().collect();
    state.cursor = pos + 1;
}

/// 当前行首/行尾（字符下标）。
fn line_start(state: &NtTuiState) -> usize {
    let chars: Vec<char> = state.input.chars().collect();
    let mut start = 0;
    for (i, c) in chars.iter().enumerate() {
        if i >= state.cursor {
            break;
        }
        if *c == '\n' {
            start = i + 1;
        }
    }
    start
}

fn line_end(state: &NtTuiState) -> usize {
    let chars: Vec<char> = state.input.chars().collect();
    let mut end = chars.len();
    for (i, c) in chars.iter().enumerate() {
        if i >= state.cursor && *c == '\n' {
            end = i;
            break;
        }
    }
    end
}

/// 上下行移动：多行且光标不在首/末行才吃掉按键（同列 clamp），否则返回 false 走历史。
fn move_cursor_row(state: &mut NtTuiState, up: bool) -> bool {
    let rows: Vec<&str> = state.input.split('\n').collect();
    if rows.len() < 2 {
        return false;
    }
    let (row, col) = state.cursor_row_col();
    if up && row == 0 {
        return false;
    }
    if !up && row + 1 >= rows.len() {
        return false;
    }
    let target = if up { row - 1 } else { row + 1 };
    let target_len = rows[target].chars().count();
    let new_col = col.min(target_len);
    let mut pos = 0;
    for r in 0..target {
        pos += rows[r].chars().count() + 1;
    }
    state.cursor = pos + new_col;
    state.hist_idx = None;
    true
}

/// L9 vim 接线（`apply_key` 的 vim 门调用；纯状态操作，可测）。
///
/// 翻译：Esc/Enter/Backspace 直通；`Ctrl+C` 直通；无修饰字符直通；
/// 其余（Ctrl/Alt 组合、功能键、方向键）⇒ `None` 回落正常臂。
/// 结果映射：`Continue`→回写输入；`NeedSearch`→回写（`/` 搜索子态已在机内，
/// 提示条由 `status_line` 尾缀渲染）；`ClearDraft`→清稿（vim 保持开）；
/// `Submit`→走既有 `apply_enter_line`（与正常 Enter 同宿）。
fn apply_key_vim(
    state: &mut NtTuiState,
    code: KeyCode,
    ctrl: bool,
    alt: bool,
) -> Option<TuiKeyOutcome> {
    let vk = match (code, ctrl, alt) {
        (KeyCode::Esc, _, _) => VimKey::Esc,
        (KeyCode::Enter, _, _) => VimKey::Enter,
        (KeyCode::Backspace, _, _) => VimKey::Backspace,
        (KeyCode::Char('c'), true, _) => VimKey::CtrlC,
        (KeyCode::Char(c), false, false) => VimKey::Char(c),
        _ => return None,
    };
    let vim = state.vim.as_mut()?;
    match vim.feed(vk) {
        VimOutcome::Continue | VimOutcome::NeedSearch => {
            sync_vim_to_input(state);
            Some(TuiKeyOutcome::Continue)
        }
        VimOutcome::ClearDraft => {
            state.input.clear();
            state.cursor = 0;
            state.hist_idx = None;
            Some(TuiKeyOutcome::Continue)
        }
        VimOutcome::Submit => Some(apply_enter_line(state)),
    }
}

/// vim 缓冲→输入框回写（行 join＋字符光标换算，CJK 安全）。
fn sync_vim_to_input(state: &mut NtTuiState) {
    let (lines, row, col) = match state.vim.as_ref() {
        Some(v) => {
            let (r, c) = v.cursor();
            (v.lines().to_vec(), r, c)
        }
        None => return,
    };
    let mut off = 0;
    for (i, l) in lines.iter().enumerate() {
        if i == row {
            off += col.min(l.chars().count());
            break;
        }
        off += l.chars().count() + 1;
    }
    state.input = lines.join("\n");
    state.cursor = off.min(state.input.chars().count());
    state.hist_idx = None;
}

/// L9 `/vim` 会话级开关（v1 `apply_enter_line` 与 v2 `app_slash` 共用）：
/// 开＝空缓冲（INSERT 态；命令文本本身不进缓冲）；关＝回写输入。
pub fn toggle_vim(state: &mut NtTuiState) {
    if state.vim.is_some() {
        sync_vim_to_input(state);
        state.vim = None;
    } else {
        state.vim = Some(VimBuffer::from_text(""));
        state.input.clear();
        state.cursor = 0;
    }
    state.hist_idx = None;
}

/// 选择器按键（打开时独占）：过滤/移动/确认/关闭。
fn apply_key_picker(state: &mut NtTuiState, code: KeyCode, ctrl: bool) -> TuiKeyOutcome {
    let picker = match state.picker.as_mut() {
        Some(p) => p,
        None => return TuiKeyOutcome::Continue,
    };
    let items = picker.items_scoped(&state.pool_models, &state.model_entries);
    match (code, ctrl) {
        (KeyCode::Esc, _) => {
            state.picker = None;
            TuiKeyOutcome::Continue
        }
        (KeyCode::Tab, _) => {
            picker.next_provider();
            picker.selected = 0;
            TuiKeyOutcome::Continue
        }
        (KeyCode::BackTab, _) => {
            picker.prev_provider();
            picker.selected = 0;
            TuiKeyOutcome::Continue
        }
        (KeyCode::Enter, _) => {
            let pick = items
                .get(picker.selected)
                .cloned()
                .unwrap_or_default();
            state.picker = None;
            if pick.is_empty() {
                TuiKeyOutcome::Continue
            } else {
                TuiKeyOutcome::Pick(pick)
            }
        }
        (KeyCode::Up, _) => {
            if picker.selected > 0 {
                picker.selected -= 1;
            }
            TuiKeyOutcome::Continue
        }
        (KeyCode::Down, _) => {
            if !items.is_empty() {
                picker.selected = (picker.selected + 1).min(items.len() - 1);
            }
            TuiKeyOutcome::Continue
        }
        (KeyCode::Backspace, _) => {
            picker.filter.pop();
            picker.cursor = picker.cursor.saturating_sub(1);
            picker.selected = 0;
            TuiKeyOutcome::Continue
        }
        (KeyCode::Char(c), false) => {
            picker.filter.push(c);
            picker.cursor += 1;
            picker.selected = 0;
            TuiKeyOutcome::Continue
        }
        _ => TuiKeyOutcome::Continue,
    }
}

// ============================================================================
// 终端人类通道（TUI 形态）
// ============================================================================

/// 会话级 always 过滤：已批准的 demand id 不再上窗。
fn filter_approved(demands: &[NtDemand], approved: &HashSet<String>) -> Vec<NtDemand> {
    demands
        .iter()
        .filter(|d| !approved.contains(&d.id))
        .cloned()
        .collect()
}

/// TUI 人类通道：与 stdin 行式同协议（`NtStdinHuman::parse_lines`），只换皮肤。
///
/// 会话级 always 批准 TTL（E9 同律：单次批准 15 分钟有效，过期重问）。
/// 宿主两态：进程内内存 ＋ 可选跨进程档案（[`NtTuiHuman::with_approval_file`]；
/// 档案与 P1-1a 检查点同律——调用方给路径、serde_json、缺键前向兼容）。
/// 时间口径 `SystemTime`（跨进程要墙钟；15min TTL 内容忍轻微时钟漂移）。
pub const APPROVAL_TTL: std::time::Duration = std::time::Duration::from_secs(15 * 60);

/// 批准档案文件名后缀（调用方拼目录＋本后缀；与 `CHECKPOINT_SUFFIX` 同族）。
pub const APPROVAL_FILE_SUFFIX: &str = ".approvals.json";

/// 批准档案磁盘形态（私有）：id → Unix 秒。
#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
struct ApprovalFile {
    /// `#[serde(default)]`：缺键/空文件仍可读（前向兼容）。
    #[serde(default)]
    approved: std::collections::BTreeMap<String, u64>,
}

/// 读批准档案（fail-closed）：缺文件/坏 JSON ⇒ 空集（宁可重问，不放行来路不明批准）。
fn load_approval_file(path: &std::path::Path) -> HashMap<String, std::time::SystemTime> {
    let Ok(raw) = std::fs::read_to_string(path) else {
        return HashMap::new();
    };
    let Ok(parsed) = serde_json::from_str::<ApprovalFile>(&raw) else {
        return HashMap::new();
    };
    parsed
        .approved
        .into_iter()
        .map(|(id, secs)| {
            (
                id,
                std::time::UNIX_EPOCH + std::time::Duration::from_secs(secs),
            )
        })
        .collect()
}

/// 写批准档案（原子：临时件＋rename 同目录替换）。
///
/// 并档再写：先读回磁盘现有（含他进程新批）再并入内存——防两进程互吞；
/// 并发窗口仍在：末写胜，丢批准＝重问＝fail-closed 方向（如实，不假称加锁）。
/// 写前清过期：TTL 外条目不落档（防旧批复活）。
fn save_approval_file(
    path: &std::path::Path,
    memory: &HashMap<String, std::time::SystemTime>,
) -> std::io::Result<()> {
    let now = std::time::SystemTime::now();
    let mut merged = load_approval_file(path);
    for (id, t) in memory {
        merged
            .entry(id.clone())
            .and_modify(|cur| {
                if *t > *cur {
                    *cur = *t;
                }
            })
            .or_insert(*t);
    }
    let approved: std::collections::BTreeMap<String, u64> = merged
        .into_iter()
        .filter(|(_, t)| matches!(now.duration_since(*t), Ok(d) if d < APPROVAL_TTL))
        .filter_map(|(id, t)| {
            t.duration_since(std::time::UNIX_EPOCH)
                .ok()
                .map(|d| (id, d.as_secs()))
        })
        .collect();
    let json = serde_json::to_string_pretty(&ApprovalFile { approved })
        .map_err(std::io::Error::other)?;
    let mut tmp = path.as_os_str().to_os_string();
    tmp.push(".tmp");
    let tmp = std::path::PathBuf::from(tmp);
    std::fs::write(&tmp, json)?;
    std::fs::rename(&tmp, path)
}

/// 批准集合清扫（纯函数）：剔除 `now - TTL` 之前的批准，返回存活 id。
/// 单测喂合成时间（时间可注入，不碰真实时钟）。
/// 未来戳（时钟回拨/错档）按过期处理——重问＝fail-closed 方向。
pub fn sweep_approved(
    approved_at: &std::collections::HashMap<String, std::time::SystemTime>,
    now: std::time::SystemTime,
) -> std::collections::HashSet<String> {
    approved_at
        .iter()
        .filter(|(_, t)| matches!(now.duration_since(**t), Ok(d) if d < APPROVAL_TTL))
        .map(|(id, _)| id.clone())
        .collect()
}

/// 会话级 always（`AskScope::Session`）：`approved_at` 跨轮记忆已批准的 demand id
/// （带批准时刻，TTL 过期重问），同 id 未过期不再上窗 —— UI 侧的会话级放行，
/// 执行面仍以 gate 为准。
pub struct NtTuiHuman {
    pool_line: String,
    history: Mutex<Vec<String>>,
    calls: Mutex<usize>,
    approved_at: Mutex<HashMap<String, std::time::SystemTime>>,
    /// 跨进程批准档案路径（None＝纯进程内，v1 行为不变）。
    approval_file: Option<std::path::PathBuf>,
    /// B11 改键表（配置文件应用后注入；默认表即默认行为）。
    keymap: Keymap,
}

/// B-1：Ask 浮层核心判定（纯函数，可测试）。
/// `y`/`yes`（大小写不敏感，前后空白容忍）→ true（批准一次）；其余一切 → false（默认拒绝，fail-closed）。
fn ask_float_decide(input: &str) -> bool {
    nt_neocode_rules::decide_ask_answer(input)
}

impl NtTuiHuman {
    pub fn new(pool_line: impl Into<String>) -> Self {
        Self {
            pool_line: pool_line.into(),
            history: Mutex::new(Vec::new()),
            calls: Mutex::new(0),
            approved_at: Mutex::new(HashMap::new()),
            approval_file: None,
            keymap: Keymap::defaults(),
        }
    }

    /// B11：注入改键表（`apply_keymap` 产物；help 一览行即时跟随）。
    pub fn with_keymap(mut self, keymap: Keymap) -> Self {
        self.keymap = keymap;
        self
    }

    /// 挂跨进程批准档案（P0-2b 余项）：带路径 ⇒ 批准跨进程存活（TTL 内），
    /// None ⇒ 纯进程内（v1 行为）。路径由调用方给——`APPROVAL_FILE_SUFFIX`
    /// 拼目录，不发明位置、不碰家目录 env（P1-1a 检查点同律）。
    pub fn with_approval_file(mut self, path: Option<impl Into<std::path::PathBuf>>) -> Self {
        self.approval_file = path.map(Into::into);
        self
    }

    /// 存活批准集（TTL 清扫后；`prompt` 上窗前调用 —— 删清扫/并档即下测红）。
    /// 进程内存 ∪ 跨进程档案（含他进程新批；并回内存以随下一次落档）。
    fn live_approved(&self) -> HashSet<String> {
        let Ok(mut a) = self.approved_at.lock() else {
            return HashSet::new();
        };
        if let Some(path) = &self.approval_file {
            for (id, t) in load_approval_file(path) {
                a.entry(id).or_insert(t);
            }
        }
        sweep_approved(&a, std::time::SystemTime::now())
    }

    /// 记录批准时刻（TTL 起算；`prompt` 回灌调用 —— 删记录即批准永不上窗而红）。
    /// 挂了档案即落档（并档＋清过期；写失败不阻塞——进程内仍有效）。
    fn record_approvals(&self, replies: &[NtHumanReply]) {
        let Ok(mut a) = self.approved_at.lock() else {
            return;
        };
        let now = std::time::SystemTime::now();
        let mut recorded = false;
        for r in replies {
            if r.approved {
                if let Some(id) = &r.demand_id {
                    a.insert(id.clone(), now);
                    recorded = true;
                }
            }
        }
        if recorded {
            if let Some(path) = &self.approval_file {
                let _ = save_approval_file(path, &a);
            }
        }
    }

    /// B-1：Ask 浮层。对单条 Ask 需求单弹出 y/n 确认，返回是否批准。
    /// 非 TTY 环境直接按拒（CX-X2）。
    fn ask_float(&self, demand: &NtDemand) -> bool {
        if !std::io::stdin().is_terminal() || !std::io::stdout().is_terminal() {
            return false;
        }
        println!();
        println!("══ Ask 浮层 · 执行审批 ══════════════════════════════════════════════════════");
        println!("需求单：{}", demand.id);
        println!("类型：{}", demand.kind.label());
        println!("内容：{}", demand.text);
        print!("批准执行一次？[y/N] ");
        let _ = std::io::stdout().flush();
        let mut line = String::new();
        match std::io::stdin().read_line(&mut line) {
            Ok(_) => {
                let trimmed = line.trim();
                nt_neocode_rules::decide_ask_answer(trimmed)
            }
            Err(_) => false,
        }
    }
}

impl Default for NtTuiHuman {
    fn default() -> Self {
        Self::new(String::new())
    }
}

/// 终端守卫：Drop 时必还终端（raw mode + 主屏）。
struct TerminalGuard;

impl Drop for TerminalGuard {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(std::io::stdout(), LeaveAlternateScreen);
    }
}

impl NtHumanChannel for NtTuiHuman {
    fn prompt(&self, window: &str, demands: &[NtDemand]) -> Vec<NtHumanReply> {
        let round_no = match self.calls.lock() {
            Ok(mut c) => {
                *c += 1;
                *c
            }
            Err(_) => 1,
        };
        let history = match self.history.lock() {
            Ok(h) => h.clone(),
            Err(_) => Vec::new(),
        };
        // 会话级 always＋TTL：过期批准先清扫，未过期 id 不再上窗。
        let approved_now = self.live_approved();
        let visible = filter_approved(demands, &approved_now);

        // B-1：Ask 浮层（D10 TTL 宿主）。对 Ask 类型的 demand，若未批准则先弹浮层
        // 等待用户 y/n；批准后记录 approved_at（TTL 起算），后续轮先清扫再上窗。
        let mut replies = Vec::new();
        for d in &visible {
            if d.kind == NtDemandKind::Ask && !approved_now.contains(&d.id) {
                let approved = self.ask_float(d);
                if approved {
                    if let Ok(mut a) = self.approved_at.lock() {
                        a.insert(d.id.clone(), std::time::SystemTime::now());
                        if let Some(path) = &self.approval_file {
                            let _ = save_approval_file(path, &a);
                        }
                    }
                    replies.push(NtHumanReply {
                        demand_id: Some(d.id.clone()),
                        text: String::new(),
                        approved: true,
                    });
                } else {
                    replies.push(NtHumanReply {
                        demand_id: Some(d.id.clone()),
                        text: String::new(),
                        approved: false,
                    });
                }
            }
        }

        let mut state = NtTuiState::new(window, &visible, self.pool_line.clone(), round_no, history);
        // B-4：改键表进状态（派发查表＋help 一览行同源；配置文件改键即时可见）。
        state.keymap = self.keymap.clone();

        // 建终端；任何一步失败 → 回退 stdin 行式（管道/CI 安全）。
        let build: std::io::Result<Terminal<CrosstermBackend<std::io::Stdout>>> = (|| {
            enable_raw_mode()?;
            let mut stdout = std::io::stdout();
            execute!(stdout, EnterAlternateScreen)?;
            Terminal::new(CrosstermBackend::new(stdout))
        })();
        let mut terminal = match build {
            Ok(t) => t,
            Err(_) => {
                let _ = disable_raw_mode();
                return NtStdinHuman::new().prompt(window, demands);
            }
        };
        let _guard = TerminalGuard;

        loop {
            draw(&mut terminal, &state);
            let ev = match event::read() {
                Ok(e) => e,
                Err(_) => break,
            };
            if let Event::Key(k) = ev {
                if apply_key(&mut state, k.code, k.modifiers) == TuiKeyOutcome::Finish {
                    break;
                }
            }
        }

        if let Ok(mut h) = self.history.lock() {
            *h = state.history.clone();
        }
        let tui_replies = NtStdinHuman::parse_lines(&state.collected);
        // 会话级 always：批准记时刻（TTL 起算），后续轮先清扫再上窗。
        self.record_approvals(&tui_replies);
        replies.extend(tui_replies);
        replies
    }
}

fn draw(terminal: &mut Terminal<CrosstermBackend<std::io::Stdout>>, state: &NtTuiState) {
    let _ = terminal.draw(|f| {
        let area = f.area();
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Min(3),
                Constraint::Length(3),
                Constraint::Length(1),
            ])
            .split(area);

        let wide = area.width >= 100;
        if state.show_sidebar && wide {
            let cols = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(68), Constraint::Percentage(32)])
                .split(rows[0]);
            render_transcript(f, cols[0], state);
            render_sidebar(f, cols[1], state);
        } else {
            render_transcript(f, rows[0], state);
        }
        render_input(f, rows[1], state);
        render_status(f, rows[2], state);

        if state.show_help {
            render_help(f, area, state);
        }
        if state.picker.is_some() {
            render_picker(f, area, state);
        }
    });
}

fn render_transcript(
    f: &mut ratatui::Frame,
    area: ratatui::layout::Rect,
    state: &NtTuiState,
) {
    // 滚动：跳过前 scroll 行（鼠标滚轮/PageUpDown；0 = 底部跟随）
    let items: Vec<ListItem> = state
        .transcript
        .iter()
        .skip(state.scroll)
        .map(|l| ListItem::new(Line::from(l.clone())))
        .collect();
    let title = if state.scroll > 0 {
        format!(" 实录 · {}（上滚{}） ", state.goal, state.scroll)
    } else {
        format!(" 实录 · {}", state.goal)
    };
    let list = List::new(items).block(Block::default().borders(Borders::ALL).title(title));
    f.render_widget(list, area);
}

fn render_sidebar(f: &mut ratatui::Frame, area: ratatui::layout::Rect, state: &NtTuiState) {
    let mut items: Vec<ListItem> = Vec::new();
    items.push(ListItem::new(Line::from(format!(
        "融合：{}",
        if state.fused_line.is_empty() {
            "（暂无）".to_string()
        } else {
            state.fused_line.clone()
        }
    ))));
    items.push(ListItem::new(Line::from(format!(
        "内需（{}）：",
        state.demands.len()
    ))));
    for d in &state.demands {
        items.push(ListItem::new(Line::from(vec![Span::styled(
            demand_row_text(d, state.show_details),
            demand_style(d.kind),
        )])));
    }
    items.push(ListItem::new(Line::from(format!("池：{}", state.pool_line))));
    let list = List::new(items).block(
        Block::default()
            .borders(Borders::ALL)
            .title(" 内需/结论/池 "),
    );
    f.render_widget(list, area);
}

fn render_input(f: &mut ratatui::Frame, area: ratatui::layout::Rect, state: &NtTuiState) {
    // 光标：输入字符中插入反白块（终端原生 cursor 另由 ratatui 定位）
    let mut spans = vec![Span::raw("> ")];
    if state.input.is_empty() {
        spans.push(Span::styled(
            "<id>: 文字批准 · <id>! 文字驳回 · ok/no <id> · 空回结束",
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
        let after: String = chars[pos + (chars.get(pos).map(|_| 1).unwrap_or(0))..]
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
    // 原生光标跟随（多行时按行列定位）
    let (row, col) = state.cursor_row_col();
    f.set_cursor_position((area.x + 2 + col as u16, area.y + 1 + row as u16));
}

fn render_status(f: &mut ratatui::Frame, area: ratatui::layout::Rect, state: &NtTuiState) {
    let p = Paragraph::new(state.status_line()).style(theme::status());
    f.render_widget(p, area);
}

fn render_picker(f: &mut ratatui::Frame, area: ratatui::layout::Rect, state: &NtTuiState) {
    let picker = match &state.picker {
        Some(p) => p,
        None => return,
    };
    let items_all = picker.items_scoped(&state.pool_models, &state.model_entries);
    let show: Vec<ListItem> = items_all
        .iter()
        .enumerate()
        .take(10)
        .map(|(i, m)| {
            let marker = if i == picker.selected.min(items_all.len().saturating_sub(1)) {
                "▶ "
            } else {
                "  "
            };
            ListItem::new(Line::from(vec![
                Span::raw(marker),
                Span::styled(
                    m.clone(),
                    if i == picker.selected {
                        theme::selected()
                    } else {
                        theme::normal()
                    },
                ),
            ]))
        })
        .collect();
    let w = area.width.saturating_sub(20).max(40);
    // E10：有 tabs 时标题带 provider 行（Tab/BackTab 切换，即时可见）。
    let title = if picker.providers.is_empty() {
        format!(" 模型（{}）· 输入过滤 · Enter定点 · Esc关闭 ", picker.filter)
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
        format!(
            " 模型（{}）· Tab切 {} · Enter定点 · Esc关闭 ",
            picker.filter,
            tabs.join(" ")
        )
    };
    let h = (items_all.len().min(10) + 4)
        .min(area.height.saturating_sub(4).max(6) as usize)
        .max(6) as u16;
    let x = (area.width.saturating_sub(w)) / 2;
    let y = (area.height.saturating_sub(h)) / 2;
    let popup = ratatui::layout::Rect::new(x, y, w, h);
    f.render_widget(ratatui::widgets::Clear, popup);
    let list = List::new(show).block(
        Block::default()
            .borders(Borders::ALL)
            .title(title),
    );
    f.render_widget(list, popup);
}

/// v1 帮助文案（纯函数；`render_help` 只做渲染）。
/// v1 回路（`NtTuiHuman::prompt`）**没有斜杠层**：输入只进 `apply_key` 状态机
/// 与行协议解析。此表只许出现 v1 真实现的东西（`?`、`/help`、`.` 与行协议），`/pool /model /quit` 等 v2 命令在此无效，
/// 写进来就是假广告（2026-10-14 实测：v1 help 曾宣称它们）。
/// 契约见 `test_help_v1_matches_implemented_set`。
fn help_lines_v1() -> [&'static str; 8] {
    [
        "键位（借鉴 Claude Code / opencode）：",
        "  Enter 提交行 · 空回/Esc 结束本轮 · Ctrl+C/D 结束",
        "  Up/Down 历史（多行时行内移动）· ←/→/Home/End 光标 · Ctrl+J 换行",
        "  Ctrl+S 暂存/取回 · Ctrl+O 详情 · F2 侧栏 · Alt+P/F2选模型",
        "  ? 空输入帮助 · /help 切换本层 · . 结束",
        "  /vim 会话 vim 开关",
        "  /checkpoint [path] 存档 · /resume <path> 恢复",
        "行协议：<id>: 文字批准 · <id>! 文字驳回 · ok/no <id>",
    ]
}

fn render_help(f: &mut ratatui::Frame, area: ratatui::layout::Rect, state: &NtTuiState) {
    let mut text: Vec<Line> = help_lines_v1().iter().map(|s| Line::from(*s)).collect();
    // B11：改键一览行（从键表即时派生——单源，防同步字段漂移；改键即时可见）。
    let km = keymap_help_line(&state.keymap);
    if !km.trim().is_empty() {
        text.push(Line::from(format!("改键：{km}")));
    }
    let p = Paragraph::new(text)
        .block(Block::default().borders(Borders::ALL).title(" 帮助 "))
        .wrap(Wrap { trim: true });
    f.render_widget(p, area);
}

#[cfg(test)]
mod tests {
    use super::*;
    // 2026-10-03 跨域错位收敛（函数内 use，与顶部 import 同一根因）
    use crate::l1_action::nt_action_facade::NtDemandKind;

    #[test]
    fn test_help_v1_matches_implemented_set() {
        // v1 回路无斜杠层：文案只许出现 v1 真实现的东西；
        // `/pool /model /quit /clear /btw` 在此无效，出现即假广告（2026-10-14 实测抓回）。
        // `/checkpoint /resume` 自 P1-1b 起真实现，文案必须出现（缺即假缺席）。
        let text = help_lines_v1().join("\n");
        for token in ["?", "/help", ".", "ok/no", "/vim", "/checkpoint", "/resume"] {
            assert!(text.contains(token), "v1 help 漏了 {token}");
        }
        for bad in ["/pool", "/model", "/quit", "/clear", "/btw"] {
            assert!(
                !text.contains(bad),
                "v1 help 不得宣称未实现的 {bad}"
            );
        }
    }

    fn demand(id: &str) -> NtDemand {
        NtDemand {
            id: id.to_string(),
            kind: NtDemandKind::RetryFailed,
            text: "重试子任务 st-1".to_string(),
        }
    }

    fn state() -> NtTuiState {
        NtTuiState::new(
            "目标：G\n融合结论（置信 0.62）：答案文本\n内需：1 项",
            &[demand("retry-1")],
            "cli-free×2".to_string(),
            2,
            vec![],
        )
    }

    fn key(code: KeyCode) -> (KeyCode, KeyModifiers) {
        (code, KeyModifiers::NONE)
    }

    fn ctrl(code: KeyCode) -> (KeyCode, KeyModifiers) {
        (code, KeyModifiers::CONTROL)
    }

    #[test]
    fn test_extract_and_status() {
        let s = state();
        assert_eq!(s.goal, "目标：G");
        assert!(s.fused_line.contains("0.62"));
        let status = s.status_line();
        assert!(status.contains("第2轮"));
        assert!(status.contains("内需1"));
        assert!(status.contains("cli-free×2"));
    }

    #[test]
    fn test_type_submit_collects() {
        let mut s = state();
        for c in "ok retry-1".chars() {
            let (code, mods) = (KeyCode::Char(c), KeyModifiers::NONE);
            assert_eq!(apply_key(&mut s, code, mods), TuiKeyOutcome::Continue);
        }
        let (code, mods) = key(KeyCode::Enter);
        assert_eq!(apply_key(&mut s, code, mods), TuiKeyOutcome::Continue);
        assert_eq!(s.collected, vec!["ok retry-1".to_string()]);
        assert_eq!(s.history, vec!["ok retry-1".to_string()]);
    }

    #[test]
    fn test_empty_enter_and_esc_finish() {
        let mut s = state();
        let (code, mods) = key(KeyCode::Enter);
        assert_eq!(apply_key(&mut s, code, mods), TuiKeyOutcome::Finish);
        let mut s = state();
        let (code, mods) = key(KeyCode::Esc);
        assert_eq!(apply_key(&mut s, code, mods), TuiKeyOutcome::Finish);
    }

    #[test]
    fn test_esc_with_draft_clears_to_history() {
        let mut s = state();
        let (code, mods) = (KeyCode::Char('a'), KeyModifiers::NONE);
        apply_key(&mut s, code, mods);
        let (code, mods) = key(KeyCode::Esc);
        assert_eq!(apply_key(&mut s, code, mods), TuiKeyOutcome::Continue);
        assert!(s.input.is_empty());
        assert_eq!(s.history, vec!["a".to_string()]);
    }

    #[test]
    fn test_history_nav_and_stash() {
        let mut s = state();
        s.history = vec!["first".to_string(), "second".to_string()];
        let (code, mods) = key(KeyCode::Up);
        apply_key(&mut s, code, mods);
        assert_eq!(s.input, "second");
        apply_key(&mut s, code, mods);
        assert_eq!(s.input, "first");
        let (code, mods) = key(KeyCode::Down);
        apply_key(&mut s, code, mods);
        assert_eq!(s.input, "second");
        // stash
        let (code, mods) = ctrl(KeyCode::Char('s'));
        apply_key(&mut s, code, mods);
        assert!(s.input.is_empty());
        apply_key(&mut s, code, mods);
        assert_eq!(s.input, "second");
    }

    #[test]
    fn test_toggles_and_help() {
        let mut s = state();
        let (code, mods) = ctrl(KeyCode::Char('o'));
        apply_key(&mut s, code, mods);
        assert!(s.show_details);
        let (code, mods) = (KeyCode::F(2), KeyModifiers::NONE);
        apply_key(&mut s, code, mods);
        assert!(!s.show_sidebar);
        let (code, mods) = (KeyCode::Char('?'), KeyModifiers::NONE);
        apply_key(&mut s, code, mods);
        assert!(s.show_help);
        // sidebar compact vs detailed rows
        s.show_details = false;
        assert!(s.sidebar_lines().iter().any(|l| l.contains("内需（1）")));
        s.show_details = true;
        assert!(s.sidebar_lines().iter().any(|l| l.contains("重试子任务")));
    }

    #[test]
    fn test_dot_finishes_and_slash_help() {
        let mut s = state();
        for c in ".".chars() {
            apply_key(&mut s, KeyCode::Char(c), KeyModifiers::NONE);
        }
        assert_eq!(
            apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE),
            TuiKeyOutcome::Finish
        );
        assert!(s.collected.is_empty());
        let mut s = state();
        for c in "/help".chars() {
            apply_key(&mut s, KeyCode::Char(c), KeyModifiers::NONE);
        }
        assert_eq!(
            apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE),
            TuiKeyOutcome::Continue
        );
        assert!(s.show_help);
    }

    #[test]
    fn test_demand_row_and_style() {
        let d = demand("retry-1");
        assert_eq!(
            demand_row_text(&d, false),
            "[retry-1] 失败重试".to_string()
        );
        assert!(demand_row_text(&d, true).contains("重试子任务"));
        // ⚠️ 2026-10-05 移走 4 条调色板断言到 `nt_tui_theme::tests`。
        //
        // 理由：`demand_style` 已改为从 `nt_tui_theme::demand` **纯转出**，
        // 配色真源唯一。若断言留在这里，会让人以为本文件是配色真源；
        // 留在真源模块里才能保证「改配色必改测试」。
        //
        // ⛔ 覆盖面**未减少**：新位置的 `demand_palette_is_stable` 逐字覆盖
        // 全部 **7 个**变体（旧处只断言 4 个），另新增
        // `same_color_different_semantics` 钉住「一色一名」不变量。
        //
        // 行为侧仍有断言在本测试里：`demand_row_text` 的两种形态。
        assert!(demand_style(NtDemandKind::RetryFailed).fg.is_some());
    }

    #[test]
    fn test_status_shows_collected() {
        let mut s = state();
        assert!(s.status_line().contains("已收集0"));
        s.collected.push("ok retry-1".to_string());
        assert!(s.status_line().contains("已收集1"));
    }

    fn type_text(s: &mut NtTuiState, text: &str) {
        for c in text.chars() {
            apply_key(s, KeyCode::Char(c), KeyModifiers::NONE);
        }
    }

    #[test]
    fn test_vim_toggle_type_esc_x() {
        // ★ L9 接线证明：`/vim` 开→打字进 vim 缓冲→Esc 切 NORMAL→x 删字→回写输入
        let mut s = state();
        type_text(&mut s, "/vim");
        apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE);
        assert!(s.vim.is_some(), "/vim 开");
        assert!(s.status_line().contains("VIM:INSERT"), "徽跟随，got: {}", s.status_line());
        type_text(&mut s, "abc");
        assert_eq!(s.input, "abc");
        // Esc → NORMAL（vim 门消费，不走 Esc 阶梯清空）
        apply_key(&mut s, KeyCode::Esc, KeyModifiers::NONE);
        assert!(s.status_line().contains("VIM:NORMAL"));
        assert_eq!(s.input, "abc", "Esc 不清空草稿");
        // h 回一格，x 删字
        apply_key(&mut s, KeyCode::Char('h'), KeyModifiers::NONE);
        apply_key(&mut s, KeyCode::Char('x'), KeyModifiers::NONE);
        assert_eq!(s.input, "ac", "got: {}", s.input);
        // 修饰组合键回落正常臂（Ctrl+O 详情在 vim 下照常用）
        apply_key(&mut s, KeyCode::Char('o'), KeyModifiers::CONTROL);
        assert!(s.vim.is_some(), "回落不关 vim");
    }

    #[test]
    fn test_vim_toggle_off_writes_back() {
        // 关：空缓冲开→打字→`/vim` 行→Enter→Submit 命中命令臂→回写＋关
        let mut s = state();
        type_text(&mut s, "/vim");
        apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE);
        assert!(s.vim.is_some());
        type_text(&mut s, "hi");
        // 清空缓冲再输命令：dd 删整行（单行即清）
        apply_key(&mut s, KeyCode::Esc, KeyModifiers::NONE);
        apply_key(&mut s, KeyCode::Char('d'), KeyModifiers::NONE);
        apply_key(&mut s, KeyCode::Char('d'), KeyModifiers::NONE);
        assert_eq!(s.input, "", "dd 清稿，got: {}", s.input);
        // NORMAL 下打字不进缓冲：先 i 回 INSERT 再输命令
        apply_key(&mut s, KeyCode::Char('i'), KeyModifiers::NONE);
        type_text(&mut s, "/vim");
        apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE);
        assert!(s.vim.is_none(), "/vim 关");
        assert_eq!(s.input, "/vim", "命令臂消费前回写内容，got: {}", s.input);
    }

    // ── L9：vim TUI 门 30 测联动（经 apply_key，门臂可达臂全部钉死） ──
    // 门短路探针：去掉 `if state.vim.is_some() { apply_key_vim … }` 即相应测红。

    #[test]
    fn test_vim_insert_typing_updates_input() {
        let mut s = state();
        type_text(&mut s, "/vim");
        apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE);
        assert!(s.vim.is_some());
        assert!(s.status_line().contains("VIM:INSERT"));
        type_text(&mut s, "hello");
        assert_eq!(s.input, "hello");
    }

    #[test]
    fn test_vim_esc_to_normal_keeps_input() {
        let mut s = state();
        type_text(&mut s, "/vim");
        apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE);
        type_text(&mut s, "abc");
        apply_key(&mut s, KeyCode::Esc, KeyModifiers::NONE);
        assert!(s.status_line().contains("VIM:NORMAL"));
        assert_eq!(s.input, "abc", "Esc 不清空草稿");
    }

    #[test]
    fn test_vim_normal_h_l_move_cursor_input_unchanged() {
        let mut s = state();
        type_text(&mut s, "/vim");
        apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE);
        type_text(&mut s, "abc");
        apply_key(&mut s, KeyCode::Esc, KeyModifiers::NONE);
        apply_key(&mut s, KeyCode::Char('l'), KeyModifiers::NONE);
        apply_key(&mut s, KeyCode::Char('l'), KeyModifiers::NONE);
        apply_key(&mut s, KeyCode::Char('h'), KeyModifiers::NONE);
        assert_eq!(s.input, "abc", "移动不改文本");
        assert!(s.status_line().contains("VIM:NORMAL"));
    }

    #[test]
    fn test_vim_normal_x_deletes_char() {
        let mut s = state();
        type_text(&mut s, "/vim");
        apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE);
        type_text(&mut s, "abc");
        apply_key(&mut s, KeyCode::Esc, KeyModifiers::NONE);
        apply_key(&mut s, KeyCode::Char('h'), KeyModifiers::NONE);
        apply_key(&mut s, KeyCode::Char('x'), KeyModifiers::NONE);
        assert_eq!(s.input, "ac", "x 删光标后字符");
    }


    #[test]
    fn test_vim_normal_dd_deletes_line() {
        let mut s = state();
        type_text(&mut s, "/vim");
        apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE);
        type_text(&mut s, "line1");
        apply_key(&mut s, KeyCode::Esc, KeyModifiers::NONE);
        apply_key(&mut s, KeyCode::Char('d'), KeyModifiers::NONE);
        apply_key(&mut s, KeyCode::Char('d'), KeyModifiers::NONE);
        assert_eq!(s.input, "", "dd 删整行");
    }


    #[test]
    fn test_vim_normal_u_undo_restore() {
        let mut s = state();
        type_text(&mut s, "/vim");
        apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE);
        type_text(&mut s, "abc");
        apply_key(&mut s, KeyCode::Esc, KeyModifiers::NONE);
        apply_key(&mut s, KeyCode::Char('h'), KeyModifiers::NONE);
        apply_key(&mut s, KeyCode::Char('x'), KeyModifiers::NONE);
        assert_eq!(s.input, "ac");
        apply_key(&mut s, KeyCode::Char('u'), KeyModifiers::NONE);
        assert_eq!(s.input, "abc", "u 撤销恢复");
    }


    #[test]
    fn test_vim_normal_i_back_to_insert() {
        let mut s = state();
        type_text(&mut s, "/vim");
        apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE);
        type_text(&mut s, "abc");
        apply_key(&mut s, KeyCode::Esc, KeyModifiers::NONE);
        apply_key(&mut s, KeyCode::Char('i'), KeyModifiers::NONE);
        assert!(s.status_line().contains("VIM:INSERT"));
        type_text(&mut s, "d");
        assert_eq!(s.input, "abdc", "i 在光标前插入（vim 语义，光标位于末尾字符前）");
    }


    #[test]
    fn test_vim_ctrl_c_clears_draft() {
        let mut s = state();
        type_text(&mut s, "/vim");
        apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE);
        type_text(&mut s, "abc");
        apply_key(&mut s, KeyCode::Esc, KeyModifiers::NONE);
        apply_key(&mut s, KeyCode::Char('c'), KeyModifiers::CONTROL);
        assert_eq!(s.input, "", "Ctrl+C 清稿");
    }

    #[test]
    fn test_vim_slash_opens_search_bar() {
        // ★ v2.1：`/` 开搜索子态——提示条入 status_line 尾缀，搜索键不入正文
        // （不改写输入）；Esc 取消。
        let mut s = state();
        type_text(&mut s, "/vim");
        apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE);
        type_text(&mut s, "abc");
        apply_key(&mut s, KeyCode::Esc, KeyModifiers::NONE);
        apply_key(&mut s, KeyCode::Char('/'), KeyModifiers::NONE);
        assert!(
            s.status_line().contains(" · /"),
            "提示条须现身：{}",
            s.status_line()
        );
        type_text(&mut s, "bc");
        assert!(
            s.status_line().contains(" · /bc"),
            "草稿实时渲染：{}",
            s.status_line()
        );
        assert_eq!(s.input, "abc", "搜索键不入正文");
        apply_key(&mut s, KeyCode::Esc, KeyModifiers::NONE);
        assert!(
            !s.status_line().contains(" · /"),
            "Esc 取消：{}",
            s.status_line()
        );
        assert_eq!(s.input, "abc", "取消不碰输入");
    }

    #[test]
    fn test_vim_search_confirm_jumps_and_n_n_cycles() {
        // ★ v2.1：Enter 确认跳首命中；n/N 环形巡靶；正文不被搜索改写。
        let mut s = state();
        type_text(&mut s, "/vim");
        apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE);
        type_text(&mut s, "abc xbc");
        apply_key(&mut s, KeyCode::Esc, KeyModifiers::NONE);
        apply_key(&mut s, KeyCode::Char('/'), KeyModifiers::NONE);
        type_text(&mut s, "bc");
        apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE);
        assert_eq!(s.input, "abc xbc", "搜索不写正文");
        assert_eq!(s.cursor, 1, "跳首命中（abc 的 bc）");
        apply_key(&mut s, KeyCode::Char('n'), KeyModifiers::NONE);
        assert_eq!(s.cursor, 5, "n 下一命中（xbc 的 bc）");
        apply_key(&mut s, KeyCode::Char('n'), KeyModifiers::NONE);
        assert_eq!(s.cursor, 1, "n 环形绕回");
        apply_key(&mut s, KeyCode::Char('N'), KeyModifiers::NONE);
        assert_eq!(s.cursor, 5, "N 反向");
        assert_eq!(s.input, "abc xbc");
    }


    #[test]
    fn test_vim_enter_submits_line() {
        let mut s = state();
        type_text(&mut s, "/vim");
        apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE);
        type_text(&mut s, "ok retry-1");
        apply_key(&mut s, KeyCode::Esc, KeyModifiers::NONE);
        assert_eq!(
            apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE),
            TuiKeyOutcome::Continue
        );
        assert_eq!(s.collected, vec!["ok retry-1".to_string()]);
    }

    #[test]
    fn test_vim_off_char_types_normally() {
        // vim 未开时 Char 走普通输入臂，不被 vim 门误吞
        let mut s = state();
        apply_key(&mut s, KeyCode::Char('x'), KeyModifiers::NONE);
        assert_eq!(s.input, "x");
        assert!(s.vim.is_none());
    }

    #[test]
    fn test_vim_normal_a_appends_after_cursor() {
        let mut s = state();
        type_text(&mut s, "/vim");
        apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE);
        type_text(&mut s, "ab");
        apply_key(&mut s, KeyCode::Esc, KeyModifiers::NONE);
        apply_key(&mut s, KeyCode::Char('a'), KeyModifiers::NONE);
        type_text(&mut s, "d");
        assert_eq!(s.input, "abd", "a 在当前字符后插入");
    }

    // ── E10 picker provider 维 ─────────────────────────────────────────

    #[test]
    fn picker_tabs_scope_and_wrap() {
        // ★ provider 维：Tab 圈定当前家模型；BackTab 回绕；无 tabs 逐字扁平（探针红色）。
        use nt_neocode_rules::NtModelEntry;
        let models = vec![
            "ds-v3".to_string(),
            "ds-r1".to_string(),
            "mi-free".to_string(),
        ];
        let entries = vec![
            NtModelEntry {
                id: "ds-v3".into(),
                provider: "deepseek".into(),
                efforts: vec![],
            },
            NtModelEntry {
                id: "ds-r1".into(),
                provider: "deepseek".into(),
                efforts: vec![],
            },
            NtModelEntry {
                id: "mi-free".into(),
                provider: "mimo".into(),
                efforts: vec![],
            },
        ];
        let mut p = NtPicker::new().with_entries(&entries);
        assert_eq!(p.providers, vec!["deepseek".to_string(), "mimo".to_string()]);
        assert_eq!(p.active_provider(), Some("deepseek"));
        assert_eq!(p.items_scoped(&models, &entries), vec![
            "ds-v3".to_string(),
            "ds-r1".to_string()
        ]);
        p.next_provider();
        assert_eq!(p.active_provider(), Some("mimo"));
        assert_eq!(p.items_scoped(&models, &entries), vec!["mi-free".to_string()]);
        p.next_provider(); // 回绕
        assert_eq!(p.active_provider(), Some("deepseek"));
        p.prev_provider();
        assert_eq!(p.active_provider(), Some("mimo"), "BackTab 回绕");
        // 模糊过滤叠加在 tab 圈定之上（切回 deepseek 再滤）。
        p.next_provider();
        p.filter = "r1".into();
        assert_eq!(p.items_scoped(&models, &entries), vec!["ds-r1".to_string()]);
        // 无 tabs ⇒ 扁平契约不变。
        let flat = NtPicker::new();
        assert_eq!(flat.items_scoped(&models, &entries), flat.items(&models));
    }

    #[test]
    fn picker_local_only_entries_have_no_tabs() {
        // ★ 全 local / 无条目 ⇒ providers 空（旧池零行为变化；合成 tabs 即红）。
        use nt_neocode_rules::NtModelEntry;
        let entries = vec![
            NtModelEntry::from_id("m1"),
            NtModelEntry {
                id: "m2".into(),
                provider: "local".into(),
                efforts: vec![],
            },
        ];
        let p = NtPicker::new().with_entries(&entries);
        assert!(p.providers.is_empty());
        assert_eq!(p.active_provider(), None);
    }

    #[test]
    fn picker_serde_roundtrip_with_tabs() {
        // ★ 检查点前向兼容：新键（providers/provider_idx）进出逐字一致。
        let mut p = NtPicker::new();
        p.providers = vec!["a".to_string(), "b".to_string()];
        p.provider_idx = 1;
        let json = serde_json::to_string(&p).expect("ser");
        let back: NtPicker = serde_json::from_str(&json).expect("de");
        assert_eq!(back, p);
        // 旧形状（无新键）仍可读。
        let old: NtPicker = serde_json::from_str(r#"{"filter":"","cursor":0,"selected":0}"#)
            .expect("old shape");
        assert!(old.providers.is_empty() && old.provider_idx == 0);
    }

    #[test]
    fn test_cursor_edit() {        let mut s = state();
        type_text(&mut s, "abc");
        assert_eq!(s.cursor, 3);
        apply_key(&mut s, KeyCode::Left, KeyModifiers::NONE);
        apply_key(&mut s, KeyCode::Left, KeyModifiers::NONE);
        assert_eq!(s.cursor, 1);
        apply_key(&mut s, KeyCode::Char('X'), KeyModifiers::NONE);
        assert_eq!(s.input, "aXbc");
        apply_key(&mut s, KeyCode::Backspace, KeyModifiers::NONE);
        assert_eq!(s.input, "abc");
        // CJK 安全
        let mut s = state();
        type_text(&mut s, "支付好");
        apply_key(&mut s, KeyCode::Left, KeyModifiers::NONE);
        apply_key(&mut s, KeyCode::Backspace, KeyModifiers::NONE);
        assert_eq!(s.input, "支好");
    }

    #[test]
    fn test_multiline_and_row_move() {
        let mut s = state();
        type_text(&mut s, "ab");
        apply_key(&mut s, KeyCode::Char('j'), KeyModifiers::CONTROL);
        type_text(&mut s, "cd");
        assert_eq!(s.input, "ab\ncd");
        // 光标在末行：Up 行内上移，不进历史
        s.history = vec!["h".to_string()];
        apply_key(&mut s, KeyCode::Up, KeyModifiers::NONE);
        assert_eq!(s.input, "ab\ncd");
        let (row, _) = s.cursor_row_col();
        assert_eq!(row, 0);
        // 首行再 Up：进历史
        apply_key(&mut s, KeyCode::Up, KeyModifiers::NONE);
        assert_eq!(s.input, "h");
    }

    #[test]
    fn test_picker_flow() {
        let mut s = state();
        // 池空：打不开
        apply_key(&mut s, KeyCode::F(2), KeyModifiers::NONE);
        assert!(s.picker.is_none());
        s.pool_models = vec!["mimo-free".to_string(), "spark-free".to_string()];
        // Alt+P 打开
        apply_key(&mut s, KeyCode::Char('p'), KeyModifiers::ALT);
        assert!(s.picker.is_some());
        // 过滤
        type_text(&mut s, "spark");
        assert!(s.input.is_empty());
        // Enter 选中
        let r = apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE);
        assert_eq!(r, TuiKeyOutcome::Pick("spark-free".to_string()));
        assert!(s.picker.is_none());
    }

    #[test]
    fn test_picker_filter_fn() {
        let models = vec!["a-free".to_string(), "b-pro".to_string()];
        assert_eq!(picker_filter(&models, "").len(), 2);
        assert_eq!(picker_filter(&models, "FREE"), vec!["a-free".to_string()]);
        assert!(picker_filter(&models, "zzz").is_empty());
    }

    #[test]
    fn test_picker_esc_closes() {
        let mut s = state();
        s.pool_models = vec!["m".to_string()];
        apply_key(&mut s, KeyCode::Char('p'), KeyModifiers::ALT);
        assert!(s.picker.is_some());
        type_text(&mut s, "zzz");
        // 空结果 Enter：关闭不选中
        let r = apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE);
        assert_eq!(r, TuiKeyOutcome::Continue);
        assert!(s.picker.is_none());
    }

    // -- L11 投递语义 ---------------------------------------------------------

    use nt_neocode_rules::HeldQueue;
    use nt_neocode_rules::nt_neocode_esc::{esc_step, EscAction};
    use nt_neocode_rules::nt_neocode_gate::SteerKind;

    fn running_state() -> NtTuiState {
        let mut s = state();
        s.set_turn_running(true);
        s
    }

    #[test]
    fn test_with_keymap_feeds_help_line() {
        // ★ B11 接线证明：with_keymap 的表决定 help 一览行（删注入即红）
        use nt_neocode_rules::Keymap;
        let human = NtTuiHuman::new("pool").with_keymap({
            let mut m = Keymap::defaults();
            // 区分性注入：解绑默认 paste 键＋另绑（默认表无 ctrl+y，
            // 探针回默认表即红）
            m.unbind("ctrl+v");
            m.remap("ctrl+y", nt_neocode_rules::Action::Paste).expect("remap");
            m
        });
        let line = keymap_help_line(&human.keymap);
        assert!(line.contains("paste=ctrl+y"), "注入表生效，got: {line}");
        assert!(!line.contains("ctrl+v"), "默认键已解绑，got: {line}");
        // 默认态：默认表决定一览行（含 paste=ctrl+v）
        let s = state();
        assert!(keymap_help_line(&s.keymap).contains("paste=ctrl+v"));
        let s2 = state().with_keymap(human.keymap.clone());
        assert!(keymap_help_line(&s2.keymap).contains("paste=ctrl+y"));
    }

    #[test]
    fn test_filter_approved_session_always() {        // 会话级 always：同 id 批准后不再上窗。
        let d1 = NtDemand {
            id: "k-0000aaaa".to_string(),
            kind: crate::l1_action::nt_action_facade::NtDemandKind::ReviewFusion,
            text: "复核".to_string(),
        };
        let d2 = NtDemand {
            id: "k-1111bbbb".to_string(),
            kind: crate::l1_action::nt_action_facade::NtDemandKind::ReviewFusion,
            text: "复核2".to_string(),
        };
        let approved: HashSet<String> = ["k-0000aaaa".to_string()].into_iter().collect();
        let visible = filter_approved(&[d1.clone(), d2.clone()], &approved);
        assert_eq!(visible.len(), 1);
        assert_eq!(visible[0].id, "k-1111bbbb");
        // 空 approved ⇒ 全量
        let all = filter_approved(&[d1, d2], &HashSet::new());
        assert_eq!(all.len(), 2);
    }

    #[test]
    fn sweep_approved_prunes_expired() {
        // ★ TTL 接线证明：15min 外批准被清扫（删清扫调用即过期 id 仍藏身而红）。
        use std::time::{Duration, SystemTime};
        let t0 = SystemTime::now();
        let mut m = HashMap::new();
        m.insert("fresh".to_string(), t0 + Duration::from_secs(13 * 60));
        m.insert("old".to_string(), t0);
        // now = t0+16min：fresh 3 分钟活，old 16 分钟死。
        let now = t0 + Duration::from_secs(16 * 60);
        let live = sweep_approved(&m, now);
        assert!(live.contains("fresh"), "3 分钟批准须活");
        assert!(!live.contains("old"), "16 分钟批准须过期重问");
        // 边界内全活；未来戳（时钟回拨）按过期处理（fail-closed，不再 panic）。
        let live2 = sweep_approved(&m, t0 + Duration::from_secs(14 * 60));
        assert!(live2.contains("fresh") && live2.contains("old"));
    }

    #[test]
    fn live_approved_wires_sweep_into_prompt_path() {
        // ★ 接线证明：`prompt` 上窗前走 `live_approved`（删清扫调用即过期 id 藏身而红）。
        use std::time::{Duration, SystemTime};
        let human = NtTuiHuman::new("pool");
        let now = SystemTime::now();
        let stale = now
            .checked_sub(APPROVAL_TTL + Duration::from_secs(60))
            .expect("墙钟距 epoch 不足 16 分钟测不了过期");
        if let Ok(mut a) = human.approved_at.lock() {
            a.insert("fresh-id".to_string(), now);
            a.insert("stale-id".to_string(), stale);
        }
        let live = human.live_approved();
        assert!(live.contains("fresh-id"));
        assert!(!live.contains("stale-id"), "过期批准须重上窗");
    }

    #[test]
    fn record_approvals_feeds_live_set() {
        // ★ 接线证明：`prompt` 回灌走 `record_approvals`（删记录即批准永不上窗而红）。
        let human = NtTuiHuman::new("pool");
        human.record_approvals(&[NtHumanReply {
            demand_id: Some("k-1".to_string()),
            text: String::new(),
            approved: true,
        }]);
        assert!(human.live_approved().contains("k-1"));
        // 未批准不入集。
        human.record_approvals(&[NtHumanReply {
            demand_id: Some("k-2".to_string()),
            text: "驳回".to_string(),
            approved: false,
        }]);
        assert!(!human.live_approved().contains("k-2"));
    }

    // ── C：跨进程批准档案（P0-2b 余项） ────────────────────────────────

    /// 档案跨进程：A 进程落批 → B 进程（新 human、同路径、空内存）上窗前即感知。
    #[test]
    fn approval_file_spans_processes() {
        let dir = std::env::temp_dir().join(format!("nt_ttl_a_{}", std::process::id()));
        let path = dir.join(format!("neocode-tui{}", APPROVAL_FILE_SUFFIX));
        std::fs::create_dir_all(&dir).expect("建临时目录");
        let id = "k-xprocess".to_string();
        // 模拟 A 进程：落一条批准（record 即落档）。
        NtTuiHuman::new("pool")
            .with_approval_file(Some(&path))
            .record_approvals(&[NtHumanReply {
                demand_id: Some(id.clone()),
                text: String::new(),
                approved: true,
            }]);
        // 模拟 B 进程：全新 human、空内存、同档案。
        let b = NtTuiHuman::new("pool").with_approval_file(Some(&path));
        assert!(
            b.live_approved().contains(&id),
            "跨进程档案须被上窗前清扫感知（删并档即红）"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 档案 fail-closed：坏 JSON ⇒ 空集（不 panic、不放行）。
    #[test]
    fn approval_file_corrupt_reads_empty() {
        let path = std::env::temp_dir().join(format!("nt_ttl_bad_{}.json", std::process::id()));
        std::fs::write(&path, "{ 坏档").expect("写坏档");
        assert!(load_approval_file(&path).is_empty());
        let _ = std::fs::remove_file(&path);
    }

    /// 档内过期条目：写前清（TTL 外不落档、不复活）。
    #[test]
    fn approval_file_ttl_prunes_on_write() {
        let dir = std::env::temp_dir().join(format!("nt_ttl_c_{}", std::process::id()));
        let path = dir.join(format!("neocode-tui{}", APPROVAL_FILE_SUFFIX));
        std::fs::create_dir_all(&dir).expect("建临时目录");
        let mut m = HashMap::new();
        m.insert(
            "旧批".to_string(),
            std::time::SystemTime::now() - APPROVAL_TTL - std::time::Duration::from_secs(60),
        );
        save_approval_file(&path, &m).expect("落档");
        assert!(load_approval_file(&path).is_empty(), "写前清过期：旧批不得落档");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 并档：写前读回磁盘现有，不吞他进程条目（内存 {我批} ＋ 档内 {他批} ⇒ 档含二者）。
    #[test]
    fn approval_file_merge_keeps_foreign_entries() {
        let dir = std::env::temp_dir().join(format!("nt_ttl_d_{}", std::process::id()));
        let path = dir.join(format!("neocode-tui{}", APPROVAL_FILE_SUFFIX));
        std::fs::create_dir_all(&dir).expect("建临时目录");
        let now = std::time::SystemTime::now();
        let mut foreign = HashMap::new();
        foreign.insert("他批".to_string(), now);
        save_approval_file(&path, &foreign).expect("他进程先落档");
        let mut mine = HashMap::new();
        mine.insert("我批".to_string(), now);
        save_approval_file(&path, &mine).expect("本进程落档");
        let back = load_approval_file(&path);
        assert!(
            back.contains_key("我批") && back.contains_key("他批"),
            "并档不吞他方：{back:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ── B-1：Ask 浮层核心判定 ──────────────────────────────────────────

    #[test]
    fn ask_float_decide_yes_means_approve() {
        // ★ B-1 接线证明：y/yes 各种形式均放行（删 decide_ask_answer 调用即红）。
        assert!(ask_float_decide("y"), "小写 y 应批准");
        assert!(ask_float_decide("Y"), "大写 Y 应批准");
        assert!(ask_float_decide("yes"), "小写 yes 应批准");
        assert!(ask_float_decide("Yes"), "大写 Yes 应批准");
        assert!(ask_float_decide("  YES  "), "前后空白容忍应批准");
    }

    #[test]
    fn ask_float_decide_non_yes_means_reject() {
        // ★ B-1 接线证明：非 yes 均拒绝（fail-closed）。
        assert!(!ask_float_decide("n"), "n 应拒绝");
        assert!(!ask_float_decide("no"), "no 应拒绝");
        assert!(!ask_float_decide(""), "空行应拒绝");
        assert!(!ask_float_decide("maybe"), "maybe 应拒绝");
        assert!(!ask_float_decide("1"), "数字应拒绝");
    }

    // ── P1-1a：检查点存取 ─────────────────────────────────────────────

    fn ckpt_path(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "nt_tui_ckpt_{}_{tag}.json",
            std::process::id()
        ))
    }

    #[test]
    fn checkpoint_round_trip_preserves_state() {
        // ★ P1-1a 接线证明：存→读恒等（删任一字段持久化即红；vim 恢复为关）。
        let mut s = state();
        s.history = vec!["h1".to_string()];
        s.collected = vec!["c1".to_string()];
        s.transcript = vec!["t1".to_string()];
        s.scroll = 7;
        s.held = vec!["held-1".to_string()];
        s.keymap.remap("ctrl+y", Action::Details).expect("remap");
        let p = ckpt_path("roundtrip");
        s.save_checkpoint(&p).expect("save");
        let back = NtTuiState::load_checkpoint(&p).expect("load");
        assert_eq!(back.goal, s.goal);
        assert_eq!(back.history, vec!["h1".to_string()]);
        assert_eq!(back.collected, vec!["c1".to_string()]);
        assert_eq!(back.transcript, vec!["t1".to_string()]);
        assert_eq!(back.scroll, 7);
        assert_eq!(back.held, vec!["held-1".to_string()]);
        assert_eq!(
            back.keymap.lookup("ctrl+y"),
            Some(Action::Details),
            "改键表随检查点持久化"
        );
        assert!(back.vim.is_none(), "vim 态不持久化");
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn checkpoint_missing_file_is_err_not_panic() {
        // ★ 缺文件即 Err（本函数永不 panic；调用方按失败提示）。
        let p = ckpt_path("missing");
        let _ = std::fs::remove_file(&p);
        assert!(NtTuiState::load_checkpoint(&p).is_err());
    }

    #[test]
    fn checkpoint_old_file_without_new_keys_still_loads() {
        // ★ 前向兼容：老检查点无 held/keymap/turn_running 键仍可读（serde default）。
        let p = ckpt_path("oldkeys");
        std::fs::write(&p, r#"{"goal":"G","fused_line":"","transcript":[],"demands":[],"pool_line":"","round_no":1,"input":"","cursor":0,"scroll":0,"history":[],"hist_idx":null,"stash":null,"show_sidebar":false,"show_details":false,"show_help":false,"picker":null,"pool_models":[],"collected":[]}"#)
            .expect("fixture");
        let back = NtTuiState::load_checkpoint(&p).expect("old keys load");
        assert_eq!(back.goal, "G");
        assert!(back.held.is_empty() && !back.turn_running);
        assert_eq!(
            back.keymap.lookup("ctrl+o"),
            Some(Action::Details),
            "旧检查点无 keymap 键 ⇒ serde(default) 回默认表"
        );
        assert!(back.model_entries.is_empty(), "旧文件无 entries 键 => 默认空 (serde default)");
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn checkpoint_roundtrip_model_entries() {
        // * E10 接线证明：entries 进出检查点逐字一致；删字段即红。
        use nt_neocode_rules::NtModelEntry;
        let mut s = state();
        s.model_entries = vec![
            NtModelEntry {
                id: "mimo-free".to_string(),
                provider: "mimo".to_string(),
                efforts: vec!["low".to_string(), "high".to_string()],
            },
            NtModelEntry::from_id("spark-free".to_string()),
        ];
        let p = ckpt_path("entries");
        s.save_checkpoint(&p).expect("save");
        let back = NtTuiState::load_checkpoint(&p).expect("load");
        assert_eq!(back.model_entries, s.model_entries);
        let _ = std::fs::remove_file(&p);
    }

    // ── P1-1b：slash 存取 ─────────────────────────────────────────────

    #[test]
    fn checkpoint_arg_path_parses() {
        // ★ 纯部：裸命令取 None（调用方走默认／报用法），带参取 path。
        assert_eq!(checkpoint_arg_path("/checkpoint"), None);
        assert_eq!(checkpoint_arg_path("/resume"), None);
        assert_eq!(checkpoint_arg_path("/resume   "), None);
        assert_eq!(
            checkpoint_arg_path("/checkpoint /tmp/a.json"),
            Some(std::path::PathBuf::from("/tmp/a.json"))
        );
        assert_eq!(
            checkpoint_arg_path("/resume  spaced name.json "),
            Some(std::path::PathBuf::from("spaced name.json"))
        );
    }

    #[test]
    fn slash_checkpoint_saves_and_notes() {
        // ★ `/checkpoint <path>` 存档＋实录留痕，不进收集。
        let mut s = state();
        s.history = vec!["hh".to_string()];
        let p = ckpt_path("slash");
        type_text(&mut s, &format!("/checkpoint {}", p.display()));
        assert_eq!(
            apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE),
            TuiKeyOutcome::Continue
        );
        assert!(s.collected.is_empty(), "命令不进收集");
        assert!(s.transcript.iter().any(|t| t.contains("检查点已存")));
        let back = NtTuiState::load_checkpoint(&p).expect("load");
        assert_eq!(back.history, vec!["hh".to_string()]);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn slash_resume_restores_state() {
        // ★ `/resume <path>` 整体替换（含 goal/history），输入清空，留恢复痕。
        let mut s1 = state();
        s1.history = vec!["keep-me".to_string()];
        let p = ckpt_path("resumefrom");
        s1.save_checkpoint(&p).expect("save");
        let mut s2 = state();
        type_text(&mut s2, &format!("/resume {}", p.display()));
        assert_eq!(
            apply_key(&mut s2, KeyCode::Enter, KeyModifiers::NONE),
            TuiKeyOutcome::Continue
        );
        assert_eq!(s2.history, vec!["keep-me".to_string()]);
        assert!(s2.input.is_empty());
        assert!(s2.transcript.iter().any(|t| t.contains("已从") && t.contains("恢复")));
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn slash_resume_missing_keeps_state_and_notes() {
        // ★ 缺文件／缺参：保旧态＋留痕，不炸。
        let mut s = state();
        type_text(&mut s, "/resume /nonexistent-xyz.json");
        assert_eq!(
            apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE),
            TuiKeyOutcome::Continue
        );
        assert!(s.transcript.iter().any(|t| t.contains("恢复失败")));
        let mut s2 = state();
        type_text(&mut s2, "/resume");
        assert_eq!(
            apply_key(&mut s2, KeyCode::Enter, KeyModifiers::NONE),
            TuiKeyOutcome::Continue
        );
        assert!(s2.transcript.iter().any(|t| t.contains("用法")));
    }

    #[test]
    fn test_delivery_for_cmd_always_command() {
        // 命令永远是命令：运行/空闲的表内 `/help` 都走 RunCommand，不 steer。
        assert_eq!(
            delivery_for(true, GateKey::Enter, "/help"),
            Delivery::RunCommand
        );
        assert_eq!(
            delivery_for(false, GateKey::Enter, "/help"),
            Delivery::RunCommand
        );
        // 运行中：普通文本 steer（PlainText），表外 `/word` 形 steer（SkillGesture）。
        assert_eq!(
            delivery_for(true, GateKey::Enter, "plain text"),
            Delivery::Steer {
                kind: SteerKind::PlainText
            }
        );
        assert_eq!(
            delivery_for(true, GateKey::Enter, "/mystery arg"),
            Delivery::Steer {
                kind: SteerKind::SkillGesture
            }
        );
        // 空闲 Enter 非命令直发。
        assert_eq!(
            delivery_for(false, GateKey::Enter, "hi"),
            Delivery::SendNow
        );
    }

    #[test]
    fn test_delivery_for_keys_both_modes() {
        assert_eq!(
            delivery_for(true, GateKey::Tab, "x"),
            Delivery::QueueFollowUp
        );
        assert_eq!(
            delivery_for(true, GateKey::CtrlEnter, "x"),
            Delivery::InterruptAndDeliver
        );
        // 空闲 Tab/CtrlEnter 无投递语义（补全层的事，v1 无补全）。
        assert_eq!(delivery_for(false, GateKey::Tab, "x"), Delivery::Ignore);
        assert_eq!(
            delivery_for(false, GateKey::CtrlEnter, "x"),
            Delivery::Ignore
        );
        assert_eq!(delivery_for(false, GateKey::Other, "x"), Delivery::Ignore);
    }

    #[test]
    fn test_running_enter_slash_help_still_command() {
        // 运行中 Enter `/help`：切换帮助，不进收集（命令永远是命令）。
        let mut s = running_state();
        type_text(&mut s, "/help");
        assert_eq!(
            apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE),
            TuiKeyOutcome::Continue
        );
        assert!(s.show_help);
        assert!(s.collected.is_empty());
    }

    #[test]
    fn test_running_enter_plain_steers_to_collect_without_bundling() {
        // 运行中 Enter 普通文本：steer，宿即收集管线；held 原样留下（永不打包）。
        let mut s = running_state();
        s.held = vec!["h1".to_string()];
        type_text(&mut s, "steer me");
        assert_eq!(
            delivery_for(true, GateKey::Enter, "steer me"),
            Delivery::Steer {
                kind: SteerKind::PlainText
            }
        );
        assert_eq!(
            apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE),
            TuiKeyOutcome::Continue
        );
        assert_eq!(s.collected, vec!["steer me".to_string()]);
        assert_eq!(s.held, vec!["h1".to_string()]);
    }

    #[test]
    fn test_enter_draft_never_bundles_held() {
        let mut s = state();
        s.held = vec!["h1".to_string(), "h2".to_string()];
        type_text(&mut s, "draft");
        assert_eq!(
            apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE),
            TuiKeyOutcome::Continue
        );
        assert_eq!(s.collected, vec!["draft".to_string()]);
        assert_eq!(s.held.len(), 2, "held must stay (never bundled)");
    }

    #[test]
    fn test_empty_enter_drains_held_exactly_once() {
        let mut s = state();
        s.held = vec!["m1".to_string(), "m2".to_string()];
        assert_eq!(
            apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE),
            TuiKeyOutcome::Finish
        );
        assert_eq!(s.collected, vec!["m1".to_string(), "m2".to_string()]);
        assert!(s.held.is_empty(), "queue must be drained");
        // 第二次空回：队列已空，不再重发（恰好一次）。
        assert_eq!(
            apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE),
            TuiKeyOutcome::Finish
        );
        assert_eq!(s.collected.len(), 2);
    }

    #[test]
    fn test_tab_queues_when_running_idle_cycles_agent() {
        let mut s = running_state();
        type_text(&mut s, "follow-up");
        assert_eq!(
            apply_key(&mut s, KeyCode::Tab, KeyModifiers::NONE),
            TuiKeyOutcome::Continue
        );
        assert!(s.input.is_empty());
        assert_eq!(s.held, vec!["follow-up".to_string()]);
        assert!(s.collected.is_empty(), "queued, not delivered");
        // 空闲 Tab（2026-10-18 T4 改判：旧「原样不动（Ignore）」→ 切主 agent；
        // 见 DESIGN-NEOCODE-T4-AGENTS-2026-10-18 §T4-2/§T4-6-1）。
        let mut s = state();
        type_text(&mut s, "abc");
        assert_eq!(
            apply_key(&mut s, KeyCode::Tab, KeyModifiers::NONE),
            TuiKeyOutcome::Continue
        );
        assert_eq!(s.input, "abc", "切 agent 不碰草稿");
        assert!(s.held.is_empty());
        assert_eq!(s.active_agent, "build", "空名回表首（缺省物化）");
    }

    #[test]
    fn test_tab_idle_cycles_primary_agent() {
        // ★ T4 探针 P2：摘空闲臂 primary_next 调用 ⇒ 本测试红。
        let mut s = state();
        assert!(s.active_agent.is_empty(), "缺省＝空（有效值由表回退）");
        assert_eq!(
            apply_key(&mut s, KeyCode::Tab, KeyModifiers::NONE),
            TuiKeyOutcome::Continue
        );
        assert_eq!(s.active_agent, "build");
        assert_eq!(
            apply_key(&mut s, KeyCode::Tab, KeyModifiers::NONE),
            TuiKeyOutcome::Continue
        );
        assert_eq!(s.active_agent, "plan");
        assert_eq!(
            apply_key(&mut s, KeyCode::Tab, KeyModifiers::NONE),
            TuiKeyOutcome::Continue
        );
        assert_eq!(s.active_agent, "build", "环回");
        // 只写 active_agent：草稿/收集/held 零接触。
        assert!(s.input.is_empty() && s.collected.is_empty() && s.held.is_empty());
        assert!(
            s.transcript.iter().any(|l| l.contains("主 agent → plan")),
            "切换留痕实录"
        );
    }

    #[test]
    fn test_ctrl_enter_interrupt_delivers_when_running() {
        // held 按序＋草稿一起发，队列排空，turn 停，本轮不结束。
        let mut s = running_state();
        s.held = vec!["h".to_string()];
        type_text(&mut s, "d");
        assert_eq!(
            apply_key(&mut s, KeyCode::Enter, KeyModifiers::CONTROL),
            TuiKeyOutcome::Continue
        );
        assert!(!s.turn_running);
        assert_eq!(s.collected, vec!["h".to_string(), "d".to_string()]);
        assert!(s.held.is_empty());
        assert!(s.input.is_empty());
        // 空输入 Ctrl+Enter：只发 held，不塞空串。
        let mut s = running_state();
        s.held = vec!["h".to_string()];
        assert_eq!(
            apply_key(&mut s, KeyCode::Enter, KeyModifiers::CONTROL),
            TuiKeyOutcome::Continue
        );
        assert_eq!(s.collected, vec!["h".to_string()]);
    }

    #[test]
    fn test_ctrl_enter_idle_behaves_as_enter() {
        // 与 `gate` 的 idle-Ignore 有意偏离：v1 单行终端无 turn 可打断，
        // Ctrl+Enter 沿用 Enter 提交（见 `apply_key` 注释）。
        let mut s = state();
        type_text(&mut s, "x");
        assert_eq!(
            delivery_for(false, GateKey::CtrlEnter, "x"),
            Delivery::Ignore
        );
        assert_eq!(
            apply_key(&mut s, KeyCode::Enter, KeyModifiers::CONTROL),
            TuiKeyOutcome::Continue
        );
        assert_eq!(s.collected, vec!["x".to_string()]);
    }

    #[test]
    fn test_esc_interrupt_holds_no_resend() {
        // 中断：turn 停，草稿进 held，collected 为空（不自动重发）。
        let mut s = running_state();
        type_text(&mut s, "oops");
        assert_eq!(
            apply_key(&mut s, KeyCode::Esc, KeyModifiers::NONE),
            TuiKeyOutcome::Continue
        );
        assert!(!s.turn_running);
        assert!(s.input.is_empty());
        assert_eq!(s.held_view(), &["oops".to_string()][..]);
        assert!(s.collected.is_empty());
        // 空回：held 按序发出（恰好一次），再结束本轮。
        assert_eq!(
            apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE),
            TuiKeyOutcome::Finish
        );
        assert_eq!(s.collected, vec!["oops".to_string()]);
        assert!(s.held.is_empty());
    }

    #[test]
    fn test_esc_closes_help_first_keeps_draft() {
        // help 开时 Esc 先关 help，草稿不动（阶梯第一级）。
        let mut s = state();
        type_text(&mut s, "draft");
        s.show_help = true;
        assert_eq!(
            apply_key(&mut s, KeyCode::Esc, KeyModifiers::NONE),
            TuiKeyOutcome::Continue
        );
        assert!(!s.show_help);
        assert_eq!(s.input, "draft");
    }

    #[test]
    fn test_ctrl_c_keeps_held() {
        // Ctrl+C 结束本轮，但保留队列（上游：「Ctrl+C keeps the queue」）。
        let mut s = state();
        s.held = vec!["h".to_string()];
        assert_eq!(
            apply_key(
                &mut s,
                KeyCode::Char('c'),
                KeyModifiers::CONTROL
            ),
            TuiKeyOutcome::Finish
        );
        assert_eq!(s.held, vec!["h".to_string()]);
    }

    #[test]
    fn test_esc_ladder_matches_rules_crate() {
        // 投影真值：v1 状态 → `esc_step` 的可达臂与 `apply_key` 一致。
        let mut s = state();
        type_text(&mut s, "draft");
        s.show_help = true;
        assert_eq!(esc_step(&esc_context_for(&s), 0), EscAction::CloseHelp);

        let s = running_state();
        assert_eq!(
            esc_step(&esc_context_for(&s), 0),
            EscAction::InterruptAndHold
        );

        let mut s = state();
        type_text(&mut s, "x");
        assert_eq!(esc_step(&esc_context_for(&s), 0), EscAction::ClearInput);

        let s = state();
        // 空输入＋无时钟 ⇒ Noop；v1 把"阶梯走完仍无动作"映射为结束本轮。
        assert_eq!(esc_step(&esc_context_for(&s), 0), EscAction::Noop);
        let mut s = state();
        assert_eq!(
            apply_key(&mut s, KeyCode::Esc, KeyModifiers::NONE),
            TuiKeyOutcome::Finish
        );

        // 选择器开 ⇒ LeaveQueueSelector（投影真值；消费方是 `apply_key_picker`）。
        let mut s = state();
        s.pool_models = vec!["m".to_string()];
        apply_key(&mut s, KeyCode::Char('p'), KeyModifiers::ALT);
        assert!(esc_context_for(&s).queue_selector_open);
        assert_eq!(
            esc_step(&esc_context_for(&s), 0),
            EscAction::LeaveQueueSelector
        );
    }

    #[test]
    fn test_held_queue_conformance() {
        // 本文件 `held: Vec<String>` 与 `HeldQueue` 同语义（防第二定义漂移）：
        // take_all 按序＋恰好一次 / send_draft 永不打包 / take_all_with_draft 先 held 后草稿。
        let mut q = HeldQueue::new();
        q.hold(vec!["m1".to_string(), "m2".to_string()]);
        let mut s = state();
        s.held = vec!["m1".to_string(), "m2".to_string()];
        assert_eq!(q.take_all(), s.drain_held());
        assert_eq!(q.take_all(), s.drain_held());
        assert!(q.is_empty() && s.held.is_empty());

        let q = {
            let mut q = HeldQueue::new();
            q.hold(vec!["h1".to_string(), "h2".to_string()]);
            q
        };
        let (sent, held_n) = q.send_draft("d");
        let mut s = state();
        s.held = vec!["h1".to_string(), "h2".to_string()];
        type_text(&mut s, "d");
        apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE);
        assert_eq!(s.collected, vec![sent]);
        assert_eq!(s.held.len(), held_n);

        let mut q = HeldQueue::new();
        q.hold(vec!["h".to_string()]);
        let mut s = running_state();
        s.held = vec!["h".to_string()];
        type_text(&mut s, "d");
        apply_key(&mut s, KeyCode::Enter, KeyModifiers::CONTROL);
        assert_eq!(s.collected, q.take_all_with_draft("d"));
        assert!(s.held.is_empty());
    }

    #[test]
    fn test_checkpoint_without_new_keys_loads_defaults() {
        // 旧检查点（无 held/turn_running 键）仍可读 ⇒ 默认空/ false。
        let s = state();
        let mut map = match serde_json::to_value(&s) {
            Ok(serde_json::Value::Object(m)) => m,
            _ => {
                assert!(false, "state must serialize to object");
                return;
            }
        };
        let _ = map.remove("held");
        let _ = map.remove("turn_running");
        let back: NtTuiState = match serde_json::from_value(serde_json::Value::Object(map)) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "old checkpoint must load: {e}");
                return;
            }
        };
        assert!(back.held.is_empty());
        assert!(!back.turn_running);
        // 新状态 roundtrip：held 跟着走（v2 检查点天然持久化驻留消息）。
        let mut s = state();
        s.held = vec!["h".to_string()];
        let val = match serde_json::to_value(&s) {
            Ok(v) => v,
            Err(_) => {
                assert!(false, "serialize must succeed");
                return;
            }
        };
        let back: NtTuiState = match serde_json::from_value(val) {
            Ok(v) => v,
            Err(_) => {
                assert!(false, "roundtrip must load");
                return;
            }
        };
        assert_eq!(back.held, vec!["h".to_string()]);
    }

    #[test]
    fn test_keymap_remap_fires_typed() {
        // ★ B-4 typed 查表：remap 后 Ctrl+Y ⇒ Details（默认表无 ctrl+y；
        // 探针：摘 vim 门后的查表块 ⇒ 本测红）。
        let mut s = state();
        s.keymap.remap("ctrl+y", Action::Details).expect("remap");
        apply_key(&mut s, KeyCode::Char('y'), KeyModifiers::CONTROL);
        assert!(s.show_details, "remap 的 ctrl+y 应触发 Details");
    }

    #[test]
    fn test_keymap_unbind_disables_default_arm() {
        // ★ 表即权威：unbind 默认键后，旧内置臂不得复活该动作
        // （探针：恢复内置 ctrl+o 臂 ⇒ 本测红）。
        let mut s = state();
        assert!(s.keymap.unbind("ctrl+o"), "默认表应有 ctrl+o");
        apply_key(&mut s, KeyCode::Char('o'), KeyModifiers::CONTROL);
        assert!(!s.show_details, "unbind 后 ctrl+o 不得再触发 Details");
        // 对照：默认态仍触发（防"两边都坏"的假绿）
        let mut s2 = state();
        apply_key(&mut s2, KeyCode::Char('o'), KeyModifiers::CONTROL);
        assert!(s2.show_details, "默认表 ctrl+o 应触发 Details");
    }

    #[test]
    fn test_keymap_help_guard_nonempty_input() {
        // ★ Help 守卫：非空输入时 `?` 是普通字符（插入），空输入才切帮助
        // （探针：摘 apply_keymap_action 的守卫 ⇒ 本测第一步红）。
        let mut s = state();
        type_chars(&mut s, "hi");
        apply_key(&mut s, KeyCode::Char('?'), KeyModifiers::NONE);
        assert_eq!(s.input, "hi?", "非空输入的 ? 应插入");
        assert!(!s.show_help, "非空输入不得触发帮助");
        // 清空后 `?` 切帮助
        s.input.clear();
        s.cursor = 0;
        apply_key(&mut s, KeyCode::Char('?'), KeyModifiers::NONE);
        assert!(s.show_help, "空输入的 ? 应切帮助");
        // unbind 后空输入 `?` 也插入（表即权威——旧内置臂已摘）
        let mut s3 = state();
        assert!(s3.keymap.unbind("?"));
        apply_key(&mut s3, KeyCode::Char('?'), KeyModifiers::NONE);
        assert_eq!(s3.input, "?", "unbind ? 后应插入字符");
    }

    #[test]
    fn test_keymap_zoom_action_toggles_sidebar() {
        // ★ ZoomPanel 臂体：alt+z（默认绑定）翻转 sidebar_zoomed
        // （探针：回 Wave A 首版 no-op 臂 ⇒ 本测红）。
        let mut s = state();
        assert!(!s.sidebar_zoomed);
        apply_key(&mut s, KeyCode::Char('z'), KeyModifiers::ALT);
        assert!(s.sidebar_zoomed, "alt+z 应翻转侧栏缩放");
    }

    #[test]
    fn test_keymap_below_picker_gate() {
        // ★ 门序：字符改键不得抢选择器输入（查表必须在 picker 门之后；
        // 探针：把查表块移回 picker 之前 ⇒ 本测红）。
        let mut s = state();
        s.keymap.remap("q", Action::Details).expect("remap");
        s.picker = Some(NtPicker::new());
        apply_key(&mut s, KeyCode::Char('q'), KeyModifiers::NONE);
        assert!(!s.show_details, "选择器开时 q 不得触发 Details（门序）");
    }

    #[test]
    fn test_keymap_default_unbound_combo_no_op() {
        // 默认表无 ctrl+y ⇒ 不触发任何动作、不插字符（对照 remap 测试）。
        let mut s = state();
        apply_key(&mut s, KeyCode::Char('y'), KeyModifiers::CONTROL);
        assert!(s.input.is_empty(), "默认表 Ctrl+Y 不应插入字符");
    }

    #[test]
    fn test_keymap_shifted_symbol_matches_bare_combo() {
        // ★ SHIFT 归一：kitty 协议下 `?` 报 shift 修饰，仍须匹配配置面 "?"
        // （探针：去掉 combo_from_key 的 SHIFT 归一 ⇒ 本测红）。
        let mut s = state();
        apply_key(&mut s, KeyCode::Char('?'), KeyModifiers::SHIFT);
        assert!(s.show_help, "shift+? 应命默认 help 绑定");
    }

    // --- T9：侧栏快捷键与 `@` 补全（DESIGN-NEOCODE-T9-LAYOUT-2026-10-18） ------

    fn type_chars(s: &mut NtTuiState, text: &str) {
        for c in text.chars() {
            apply_key(s, KeyCode::Char(c), KeyModifiers::NONE);
        }
    }

    #[test]
    fn test_ctrl_b_toggles_sidebar() {
        // T9：Ctrl+B 侧栏开关（dsh 同名键；F2 保留为别名）。
        let mut s = state();
        let before = s.show_sidebar;
        apply_key(&mut s, KeyCode::Char('b'), KeyModifiers::CONTROL);
        assert_ne!(s.show_sidebar, before, "Ctrl+B 切侧栏");
        apply_key(&mut s, KeyCode::Char('b'), KeyModifiers::CONTROL);
        assert_eq!(s.show_sidebar, before, "再按回原态");
        // F2 别名仍在（零回归）。
        apply_key(&mut s, KeyCode::F(2), KeyModifiers::NONE);
        assert_ne!(s.show_sidebar, before, "F2 仍切侧栏");
    }

    #[test]
    fn test_alt_z_toggles_zoom() {
        // T9：Alt+Z 侧栏缩放开关（几何消费在 App 层 sidebar_geom）。
        let mut s = state();
        assert!(!s.sidebar_zoomed);
        apply_key(&mut s, KeyCode::Char('z'), KeyModifiers::ALT);
        assert!(s.sidebar_zoomed, "Alt+Z 开缩放");
        apply_key(&mut s, KeyCode::Char('z'), KeyModifiers::ALT);
        assert!(!s.sidebar_zoomed, "再按回原态");
    }

    #[test]
    fn test_completion_opens_on_at_and_ranks() {
        // T9：`@` 词首触发；候选＝invocable profiles，rank 排序（前缀命中在前）。
        // ★ T9 探针 P1（反向变异：`==` 改 `!=`）⇒ 本测试红（证明分类门被消费）。
        let mut s = state();
        type_chars(&mut s, "@exp");
        let comp = s.completion.as_ref().expect("补全菜单应开");
        assert_eq!(s.input, "@exp");
        assert_eq!(comp.start, 0);
        assert_eq!(comp.end, 4);
        assert_eq!(comp.items.first().map(String::as_str), Some("explore"));
    }

    #[test]
    fn test_completion_accept_keeps_at() {
        // ★ T9 探针 P2：摘接受臂的 `@` 保留（改纯插入）⇒ 本测试红。
        // 接受律：替换 [start+1, end) 为选中名，`@` 保留（T4 行首唤起语义不破）。
        let mut s = state();
        type_chars(&mut s, "@expl");
        apply_key(&mut s, KeyCode::Enter, KeyModifiers::NONE);
        assert_eq!(s.input, "@explore", "接受后保留 `@`");
        assert_eq!(s.cursor, 8, "光标在插入名后");
        assert!(s.completion.is_none(), "接受后菜单关（恰配不再弹）");
        assert!(s.collected.is_empty(), "菜单开时 Enter 不提交");
        // 恰配抑制：光标停在完整名上不再弹（防 Enter 陷阱）。
        apply_key(&mut s, KeyCode::Left, KeyModifiers::NONE);
        apply_key(&mut s, KeyCode::Right, KeyModifiers::NONE);
        assert!(s.completion.is_none(), "完整名恰配不重开");
    }

    #[test]
    fn test_completion_esc_closes_only() {
        // T9：Esc 只关当前 token（不落 Esc 阶梯——草稿不吞）；同 token 续打不重开。
        // ★ T9 探针 P6：摘 `completion_muted` 检查（Esc 后任由重算）⇒ 本测试红。
        let mut s = state();
        type_chars(&mut s, "@gen");
        assert!(s.completion.is_some(), "先开");
        apply_key(&mut s, KeyCode::Esc, KeyModifiers::NONE);
        assert!(s.completion.is_none(), "Esc 关菜单");
        assert_eq!(s.input, "@gen", "草稿不被吞");
        type_chars(&mut s, "e");
        assert!(s.completion.is_none(), "同 token 续打不重开（静默令牌）");
        // 换 token（提交后重打）⇒ 静默清除，菜单可再开。
        let (code, mods) = key(KeyCode::Enter);
        apply_key(&mut s, code, mods);
        assert_eq!(s.collected, vec!["@gene".to_string()], "菜单关时 Enter 直落提交");
        type_chars(&mut s, "@ex");
        assert!(s.completion.is_some(), "新 token 重开（静默令牌已清）");
    }

    #[test]
    fn test_completion_path_scoped_no_menu() {
        // T9 行为锁：路径形不弹（文件源 defer——§T9-7）。
        // ⚠️ 诚实注记：当前候选集（agent 名）不含 `/`，路径形 fragment 的
        // rank 必然为空 ⇒ 本测试与「无门」在当前候选集下**观察等价**；门对
        // 文件源未来候选生效。证明「分类门被消费」的探针＝P1 反向变异
        // （`==` 改 `!=`）配 `test_completion_opens_on_at_and_ranks`。
        let mut s = state();
        type_chars(&mut s, "@src/");
        assert!(s.completion.is_none(), "路径形不弹（文件源 defer）");
        let mut s2 = state();
        type_chars(&mut s2, "@./");
        assert!(s2.completion.is_none(), "`.` 前缀同样抑制");
    }

    #[test]
    fn test_completion_escape_at_no_menu() {
        // `@@` 转义（词首双 @）不弹菜单。
        let mut s = state();
        type_chars(&mut s, "@@");
        assert!(s.completion.is_none(), "`@@` 不弹");
    }

    #[test]
    fn test_completion_down_clamps_tab_accepts() {
        // T9：↓ 移选 clamp（picker 同律）；Tab 接受选中项。
        // rank 序：explore（前缀 −10）居首，general 次（无前缀加成）⇒ clamp 落 general。
        let mut s = state();
        type_chars(&mut s, "@e");
        let n = s.completion.as_ref().map(|c| c.items.len()).unwrap_or(0);
        assert!(n >= 2, "至少 explore/general 两候选");
        assert_eq!(
            s.completion.as_ref().and_then(|c| c.items.first()).map(String::as_str),
            Some("explore"),
            "前缀命中居首（rank 加权）"
        );
        for _ in 0..(n + 3) {
            apply_key(&mut s, KeyCode::Down, KeyModifiers::NONE);
        }
        assert_eq!(
            s.completion.as_ref().map(|c| c.sel),
            Some(n - 1),
            "clamp 于末位"
        );
        apply_key(&mut s, KeyCode::Tab, KeyModifiers::NONE);
        assert_eq!(s.input, "@general", "末位 general 后 Tab 接受");
        assert!(s.completion.is_none());
    }

    #[test]
    fn test_completion_picker_gate_closes() {
        // 选择器开时补全一律关（防叠加模态）；关闭后同 token 不自动重开。
        let mut s = state();
        type_chars(&mut s, "@ge");
        assert!(s.completion.is_some());
        s.picker = Some(NtPicker::new());
        apply_key(&mut s, KeyCode::Char('n'), KeyModifiers::NONE);
        assert!(s.completion.is_none(), "picker 开时补全关");
    }
}

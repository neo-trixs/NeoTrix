//! # nt_neocode_esc — Esc 阶梯（分层关闭状态机，纯规则）
//!
//! ## 吸收来源（零克隆取源，2026-10-12）
//!
//! 上游 `ccch1mneyyy/dsh-TUI`（MIT，4.3k★）`docs/interaction.en.md`
//! 「Input and global shortcuts」`Esc` 一行（CODE-ENFORCED）：
//!
//! > `Esc` — Ladder: close help → close the image preview → close the command
//! > menu → close the file menu (only the current `@` token) → with a selection
//! > in the prompt input: only clear it (text untouched) → with the held-queue
//! > selector open: only leave the selector → interrupt the turn and hold the
//! > queued messages (no automatic re-send) → clear non-empty input → double-tap
//! > on empty input = rewind; in fullscreen, an active mouse selection is cleared
//! > first (not copied).
//!
//! ## 为什么值得单独成文件
//!
//! 这是**分层优先级状态机**：一次 Esc 只做一件事，按固定顺序逐级下探。
//! 极易写成「一个大 match 把能关的都关了」——而那会破坏分层语义
//! （例如 selection 未清时先关了 menu，selection 就清不掉了）。
//! 上游特意标注 "only clear it (text untouched)" 这类**副作用边界**，
//! 正是本仓 `RUST-STANDARDS.md §17.11` 说的「判据只能靠合成夹具缴获」那一类。
//!
//! ## 与既有代码的关系
//!
//! 我方 `nt_dialogue_tui::apply_key`（`neotrix-core/src/l1_action/nt_dialogue_tui.rs:256`）
//! 是**编辑器状态机**，不管这层 UI 阶梯。本模块补的是**阶梯**那一层，不重复。
//!
//! ## Safety
//!
//! 纯状态机：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

// ============================================================================
// 常量
// ============================================================================

/// 双击 Esc 的时间窗（毫秒）。
///
/// ⚠️ **UNVERIFIED**：上游只写 "double-tap on empty input = rewind"，
/// **未给具体阈值**。此处取 300ms（终端双击手势的常见值）。
/// 改这个值等于改 rewind 的触发灵敏度，故显式常量化而非内联魔数。
pub const DOUBLE_ESC_MS: u64 = 300;

// ============================================================================
// 类型
// ============================================================================

/// 一次 Esc 的动作。**每级只产出一个**（分层的核心性质）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EscAction {
    /// 关闭帮助页。
    CloseHelp,
    /// 关闭图片预览。
    CloseImagePreview,
    /// 关闭 `/` 命令菜单。
    CloseCommandMenu,
    /// 关闭 `@` 文件菜单（仅当前 token）。
    CloseFileMenu,
    /// 清空鼠标选区（fullscreen，不复制）。
    ClearMouseSelection,
    /// 清空输入框选区（**文本不动**）。
    ClearInputSelection,
    /// 离开保持消息选择器。
    LeaveQueueSelector,
    /// 打断当前 turn 并保持排队消息（不自动重发）。
    InterruptAndHold,
    /// 清空非空输入。
    ClearInput,
    /// 双击 ⇒ rewind。
    Rewind,
    /// 阶梯走完仍无动作。
    Noop,
}

/// Esc 阶梯的上下文（当前屏幕状态）。
///
/// 每个字段对应上游阶梯的一级。`turn_running` 决定「打断」是否可达。
#[derive(Clone, Debug)]
pub struct EscContext {
    pub help_open: bool,
    pub image_preview_open: bool,
    pub command_menu_open: bool,
    pub file_menu_open: bool,
    /// 输入框是否有选区。
    pub input_selection: bool,
    /// fullscreen 下是否有活动鼠标选区。
    pub mouse_selection_active: bool,
    /// 保持消息选择器是否打开。
    pub queue_selector_open: bool,
    /// 当前 turn 是否正在运行。
    pub turn_running: bool,
    /// 输入框是否非空。
    pub input_non_empty: bool,
    /// 上一次 Esc 的时刻（`None` = 从未按过）。
    pub last_esc_ms: Option<u64>,
}

impl Default for EscContext {
    fn default() -> Self {
        Self {
            help_open: false,
            image_preview_open: false,
            command_menu_open: false,
            file_menu_open: false,
            input_selection: false,
            mouse_selection_active: false,
            queue_selector_open: false,
            turn_running: false,
            input_non_empty: false,
            last_esc_ms: None,
        }
    }
}

impl EscContext {
    pub fn new() -> Self {
        Self::default()
    }
}

/// 执行一步 Esc。**只产出一个动作**，并推进内部状态（记录本次时刻）。
///
/// # 优先级（严格自上而下，命中即停）
///
/// 1. `help_open` ⇒ `CloseHelp`
/// 2. `image_preview_open` ⇒ `CloseImagePreview`
/// 3. `command_menu_open` ⇒ `CloseCommandMenu`
/// 4. `file_menu_open` ⇒ `CloseFileMenu`
/// 5. `mouse_selection_active` ⇒ `ClearMouseSelection`（先于输入选区）
/// 6. `input_selection` ⇒ `ClearInputSelection`（**文本不动**）
/// 7. `queue_selector_open` ⇒ `LeaveQueueSelector`
/// 8. `turn_running` ⇒ `InterruptAndHold`
/// 9. `input_non_empty` ⇒ `ClearInput`
/// 10. 双击（距上次 < [`DOUBLE_ESC_MS`]）⇒ `Rewind`
/// 11. 否则 ⇒ `Noop`
///
/// ⚠️ 调用方负责在返回 `Close*` / `Clear*` 后把对应字段置 false ——
/// 本模块**只读上下文 + 记录时刻**，不改字段（避免把 UI 状态搬进纯函数）。
pub fn esc_step(ctx: &EscContext, now_ms: u64) -> EscAction {
    if ctx.help_open {
        return EscAction::CloseHelp;
    }
    if ctx.image_preview_open {
        return EscAction::CloseImagePreview;
    }
    if ctx.command_menu_open {
        return EscAction::CloseCommandMenu;
    }
    if ctx.file_menu_open {
        return EscAction::CloseFileMenu;
    }
    if ctx.mouse_selection_active {
        return EscAction::ClearMouseSelection;
    }
    if ctx.input_selection {
        // 上游：「only clear it (text untouched)」
        return EscAction::ClearInputSelection;
    }
    if ctx.queue_selector_open {
        return EscAction::LeaveQueueSelector;
    }
    if ctx.turn_running {
        return EscAction::InterruptAndHold;
    }
    if ctx.input_non_empty {
        return EscAction::ClearInput;
    }
    // 双击 ⇒ rewind（仅在输入为空时可达，因为非空已被上一级收掉）
    if let Some(prev) = ctx.last_esc_ms {
        if now_ms.saturating_sub(prev) < DOUBLE_ESC_MS {
            return EscAction::Rewind;
        }
    }
    EscAction::Noop
}

/// 记录一次 Esc 时刻（调用方在 `esc_step` 后调用）。
pub fn record_esc(ctx: &mut EscContext, now_ms: u64) {
    ctx.last_esc_ms = Some(now_ms);
}

/// 一键「执行并记录」：返回动作 + 是否应被调用方视为已消费。
pub fn esc(ctx: &mut EscContext, now_ms: u64) -> EscAction {
    let a = esc_step(ctx, now_ms);
    record_esc(ctx, now_ms);
    a
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx() -> EscContext {
        EscContext::new()
    }

    /// 构造「全部打开」的上下文，逐级验证优先级。
    fn all_open() -> EscContext {
        EscContext {
            help_open: true,
            image_preview_open: true,
            command_menu_open: true,
            file_menu_open: true,
            input_selection: true,
            mouse_selection_active: true,
            queue_selector_open: true,
            turn_running: true,
            input_non_empty: true,
            last_esc_ms: None,
        }
    }

    #[test]
    fn help_closes_first() {
        assert_eq!(esc_step(&all_open(), 0), EscAction::CloseHelp);
    }

    #[test]
    fn image_preview_beats_command_menu() {
        let mut c = all_open();
        c.help_open = false;
        assert_eq!(esc_step(&c, 0), EscAction::CloseImagePreview);
    }

    #[test]
    fn file_menu_beats_selection() {
        let mut c = all_open();
        c.help_open = false;
        c.image_preview_open = false;
        c.command_menu_open = false;
        assert_eq!(esc_step(&c, 0), EscAction::CloseFileMenu);
    }

    #[test]
    fn mouse_selection_cleared_before_input_selection() {
        let mut c = all_open();
        c.help_open = false;
        c.image_preview_open = false;
        c.command_menu_open = false;
        c.file_menu_open = false;
        // 两个选区都在 ⇒ 先清鼠标选区（上游：cleared first, not copied）
        assert_eq!(esc_step(&c, 0), EscAction::ClearMouseSelection);
    }

    #[test]
    fn input_selection_cleared_before_queue_selector() {
        let mut c = all_open();
        c.help_open = false;
        c.image_preview_open = false;
        c.command_menu_open = false;
        c.file_menu_open = false;
        c.mouse_selection_active = false;
        assert_eq!(esc_step(&c, 0), EscAction::ClearInputSelection);
    }

    #[test]
    fn queue_selector_before_interrupt() {
        let mut c = all_open();
        c.help_open = false;
        c.image_preview_open = false;
        c.command_menu_open = false;
        c.file_menu_open = false;
        c.mouse_selection_active = false;
        c.input_selection = false;
        assert_eq!(esc_step(&c, 0), EscAction::LeaveQueueSelector);
    }

    #[test]
    fn interrupt_before_clearing_input() {
        let mut c = all_open();
        c.help_open = false;
        c.image_preview_open = false;
        c.command_menu_open = false;
        c.file_menu_open = false;
        c.mouse_selection_active = false;
        c.input_selection = false;
        c.queue_selector_open = false;
        assert_eq!(esc_step(&c, 0), EscAction::InterruptAndHold);
    }

    #[test]
    fn clear_input_before_rewind() {
        let mut c = all_open();
        c.help_open = false;
        c.image_preview_open = false;
        c.command_menu_open = false;
        c.file_menu_open = false;
        c.mouse_selection_active = false;
        c.input_selection = false;
        c.queue_selector_open = false;
        c.turn_running = false;
        assert_eq!(esc_step(&c, 0), EscAction::ClearInput);
    }

    #[test]
    fn double_tap_on_empty_input_rewinds() {
        // 输入为空、无更高优先级 ⇒ 第一次 Esc 是 Noop 并记录时刻
        let mut c = ctx();
        assert_eq!(esc(&mut c, 0), EscAction::Noop);
        assert_eq!(c.last_esc_ms, Some(0));
        // 300ms 内再按 ⇒ Rewind
        assert_eq!(esc(&mut c, 200), EscAction::Rewind);
    }

    #[test]
    fn single_tap_far_apart_is_not_rewind() {
        let mut c = ctx();
        assert_eq!(esc(&mut c, 0), EscAction::Noop);
        // 超过阈值 ⇒ 不再是双击
        assert_eq!(esc(&mut c, 500), EscAction::Noop);
    }

    #[test]
    fn exactly_at_threshold_is_not_double_tap() {
        // 判据是 `< DOUBLE_ESC_MS`，等于阈值不算
        let mut c = ctx();
        esc(&mut c, 0);
        assert_eq!(esc(&mut c, DOUBLE_ESC_MS), EscAction::Noop);
    }

    #[test]
    fn idle_context_is_noop() {
        assert_eq!(esc_step(&ctx(), 0), EscAction::Noop);
    }

    #[test]
    fn not_idle_when_something_open() {
        let mut c = ctx();
        c.command_menu_open = true;
        assert_eq!(esc_step(&c, 0), EscAction::CloseCommandMenu);
    }

    #[test]
    fn threshold_is_explicit_and_documented() {
        // 上游未给值（UNVERIFIED），这里锁死我方取值以便日后对照
        assert_eq!(DOUBLE_ESC_MS, 300);
    }
}

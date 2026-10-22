//! # nt_neocode_gate — 消息投递门控 + rewind 边界（纯规则）
//!
//! ## 吸收来源（零克隆取源，2026-10-12）
//!
//! 上游 `ccch1mneyyy/dsh-TUI`（MIT，4.3k）`docs/interaction.en.md`
//! 「Message delivery semantics」「Rewind」两节（CODE-ENFORCED）。
//!
//! | 上游机制 | 上游原文锚点 | 本模块对应符号 |
//! |---|---|---|
//! | 运行中**命令永远是命令**；只有两类输入能 steer | 「While a turn is running, a command is always a command; only two kinds of input steer: plain text that is not a command, and a direct skill gesture (`/skill-name …`)」 | [`DeliveryGate::decide`] |
//! | Enter 的两种去向：run command / steer | 「Enter — known `/` command → run it; anything else → steer: deliver to the running turn at its next step boundary」 | 同上 |
//! | Tab 排队为后续、Ctrl+Enter 打断即发 | 「Tab — Follow-up: wait until the current turn finishes」「Ctrl+Enter — Interrupt: stop the turn and deliver immediately」 | 同上 |
//! | rewind 边界取**包含该消息的 turn 之前**，且不能越过首条 | 「The boundary is taken **before** the turn that contained the message; you **cannot rewind past the first message**」 | [`rewind_boundary`] |
//!
//! ## 为什么这条门控值得单独成文件
//!
//! 它是**纯分类器**，但极易写错成「运行中 Enter 一律 steer」——而那正是
//! 上游明确否定的旧形态（*"with or without arguments — while a turn runs its
//! own gate decides"*）。本模块把它做成零 I/O 纯函数，用合成夹具锁死。
//!
//! ## Safety
//!
//! 纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

// ============================================================================
// 输入形状判定（纯谓词）
// ============================================================================

/// 本进程 UI 的 `/` 命令表（**单一事实源**）。
///
///  2026-10-21 迁入本模块：此前**两份**命令表并存 ——
/// `neotrix-core/src/l1_action/nt_tui_app.rs::SLASH_COMMANDS`（当时 13 条，TUI 真实实现）
/// 与本模块**测试夹具**里的 `UI`（5 条，含 TUI 并不存在的 `/new` `/compact`）⇒ 夹具陈旧。
/// ⇒ 现由本常量定义，TUI 直接引用（`neotrix-core` 依赖 `nt-neocode-rules` ⇒ 依赖方向正确），
/// 漂移**结构上不可能**再发生。
///
/// 语义：`is_skill_gesture` 以「不在本表 ⇒ `/名` 即技能手势」判定 ⇒ 本表必须与
/// TUI 的 `dispatch_slash` 分支**逐项一致**（TUI 侧 `test_slash_commands_table_sync` 钉住）。
///
///  TUI 尚未实现 `/new` `/compact` ⇒ **不在本表**（不在表 ⇒ 按技能手势处理，与其它未知 `/名` 一致）。
pub const UI_COMMANDS: &[&str] = &[
    "/help",
    "/pool",
    "/model",
    "/quit",
    "/exit",
    "/clear",
    "/btw",
    "/checkpoint",
    "/resume",
    "/skills",
    "/usage",
    "/img",
    "/gallery",
    "/vim",
];

/// 是否为 `/` 命令。
///
/// 前导空白容忍（编辑器里用户可能缩进），但**空 `/` 不算命令**
/// （单独的 `/` 是「打开补全面板」的手势，不是命令）。
pub fn is_command(input: &str) -> bool {
    let t = input.trim_start();
    t.starts_with('/') && t.chars().nth(1).is_some()
}

/// 是否为**直接的 skill 手势**（`/skill-name …`）。
///
/// **必须配命令表**：上游把运行中能 steer 的输入明确分为两类
/// （plain text 与 skill 手势），而 `/help` 与 `/skill-name` 在纯文本层面
/// **无法区分**——两者都以 `/` 开头、都是单个 token。区分只能靠命令表：
/// 在表内 ⇒ UI 命令（`RunCommand`）；不在表内但形如 `/word` ⇒ skill 手势。
///
/// 首 token 以 `/` 开头、长度 > 1、其余字符为字母数字/`-`/`_`。
/// 单独的 `/` 是「打开补全面板」的手势，不算。
pub fn is_skill_gesture(input: &str, cmd_table: &[&str]) -> bool {
    let t = input.trim_start();
    if !is_command(t) {
        return false;
    }
    let first = t.split_whitespace().next().unwrap_or("");
    // 命令表里的不算 skill 手势
    if cmd_table.contains(&first) {
        return false;
    }
    first.len() > 1 && first[1..].chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_')
}

// ============================================================================
// 投递门控
// ============================================================================

/// 按键。只建模上游明文记载的三种 + 「其它」。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Enter,
    Tab,
    CtrlEnter,
    /// 本模块不建模的按键（不猜其语义）。
    Other,
}

/// steer 输入的两类（上游明文列举）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SteerKind {
    /// 非命令的普通文本。
    PlainText,
    /// 直接的 skill 手势。
    SkillGesture,
}

/// 投递裁决。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Delivery {
    /// 执行 `/` 命令（命令表自己决定后续）。
    RunCommand,
    /// 注入到**正在运行的** turn 的下一个 step 边界。
    Steer { kind: SteerKind },
    /// 排队为后续（等当前 turn 结束）。
    QueueFollowUp,
    /// 打断当前 turn 并立即投递。
    InterruptAndDeliver,
    /// 空闲时直接发送（不入队、不打断）。
    SendNow,
    /// 本模块不建模 ⇒ 交回调用方，不猜。
    Ignore,
}

/// 投递门控。**纯函数**：同样的输入 ⇒ 同样的裁决。
///
/// `cmd_table` 是本进程的 `/` 命令表（UI 命令，如 `/help` `/model`）。
/// 运行中区分 `RunCommand` 与 `Steer{SkillGesture}` 必须靠它——见
/// [`is_skill_gesture`] 的说明。
///
/// # 判据表
///
/// | 运行中 | 按键 | 输入 | 裁决 |
/// |---|---|---|---|
/// | 否 | Enter | 在命令表 | `RunCommand` |
/// | 否 | Enter | 不在命令表 | `SendNow` |
/// | 否 | 其它 | * | `Ignore`（补全等，非投递语义） |
/// | 是 | Enter | 在命令表 | `RunCommand` ← **命令永远是命令** |
/// | 是 | Enter | skill 手势 | `Steer{SkillGesture}` |
/// | 是 | Enter | 其它非命令 | `Steer{PlainText}` |
/// | 是 | Tab | * | `QueueFollowUp` |
/// | 是 | CtrlEnter | * | `InterruptAndDeliver` |
/// | * | 其它 | * | `Ignore`（交回调用方） |
pub fn decide(is_running: bool, key: Key, input: &str, cmd_table: &[&str]) -> Delivery {
    let cmd = is_command(input) && cmd_table.contains(&input.split_whitespace().next().unwrap_or(""));
    let skill = !cmd && is_skill_gesture(input, cmd_table);

    if !is_running {
        // 空闲时只有 Enter 有投递语义；Tab 是补全、不是投递
        return match key {
            Key::Enter => {
                if cmd {
                    Delivery::RunCommand
                } else {
                    Delivery::SendNow
                }
            }
            _ => Delivery::Ignore,
        };
    }
    match key {
        // 运行中的关键一条：命令仍然是命令，不得静默变成 steer。
        Key::Enter => {
            if cmd {
                Delivery::RunCommand
            } else if skill {
                Delivery::Steer {
                    kind: SteerKind::SkillGesture,
                }
            } else {
                Delivery::Steer {
                    kind: SteerKind::PlainText,
                }
            }
        }
        Key::Tab => Delivery::QueueFollowUp,
        Key::CtrlEnter => Delivery::InterruptAndDeliver,
        Key::Other => Delivery::Ignore,
    }
}

/// 门控的简短人类可读标签（供状态行/帮助展示）。
pub fn describe(d: &Delivery) -> &'static str {
    match d {
        Delivery::RunCommand => "run-command",
        Delivery::Steer { .. } => "steer",
        Delivery::QueueFollowUp => "queue-follow-up",
        Delivery::InterruptAndDeliver => "interrupt-and-deliver",
        Delivery::SendNow => "send-now",
        Delivery::Ignore => "unhandled",
    }
}

// ============================================================================
// rewind 边界
// ============================================================================

/// 计算 rewind 边界。
///
/// `turn_starts` 是各 turn 的起始下标（升序）。返回 `Some(boundary)` 表示
/// 「replay `boundary` 之前的历史」；返回 `None` 表示**不能 rewind**
/// —— 命中上游那条硬限制：*you cannot rewind past the first message*。
///
/// # 判据
///
/// 1. 找到**包含 `message_index` 的 turn**：最大的 `s ∈ turn_starts` 满足
///    `s <= message_index`；
/// 2. 边界 = 该 turn 的起始 `s`（replay 到该 turn **之前**）；
/// 3. 若该 turn 是**第一个** turn（`s == turn_starts[0]`）⇒ `None`。
///
/// 空 `turn_starts` 或 `message_index` 落在所有 turn 之前 ⇒ `None`（无可 rewind）。
pub fn rewind_boundary(message_index: usize, turn_starts: &[usize]) -> Option<usize> {
    if turn_starts.is_empty() {
        return None;
    }
    // 找到包含 message_index 的 turn 的起始下标
    let mut containing: Option<usize> = None;
    for &s in turn_starts {
        if s <= message_index {
            containing = Some(s);
        } else {
            break;
        }
    }
    let start = containing?;
    // 首条消息之前没有历史可 replay ⇒ 不能 rewind
    if start == turn_starts[0] {
        return None;
    }
    Some(start)
}

/// 给定边界，算出「将被 replay 的历史长度」与「被丢弃的 turn 数」。
///
/// 供 rewind 前的预览（「这将 replay N 条历史、丢弃 M 个 turn」）。
pub struct RewindPreview {
    /// 将被 replay 的历史条数（= boundary）。
    pub replayed: usize,
    /// 被丢弃的 turn 数。
    pub dropped_turns: usize,
}

pub fn preview_rewind(message_index: usize, turn_starts: &[usize]) -> Option<RewindPreview> {
    let boundary = rewind_boundary(message_index, turn_starts)?;
    let dropped = turn_starts.iter().filter(|&&s| s >= boundary).count();
    Some(RewindPreview {
        replayed: boundary,
        dropped_turns: dropped,
    })
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    /// 本进程的 UI 命令表（真正的 `/` 命令，非 skill 手势）。
    ///
    ///  2026-10-21：不再在测试里**另写一份**（旧夹具含 TUI 并不存在的
    /// `/new` `/compact` ⇒ 与真实表漂移）⇒ 直接用模块级单一事实源。
    use super::UI_COMMANDS as UI;

    /// 命令表自身的不变量：每条形如 `/名`（首字符 `/`、长度 > 1、其余为字母数字/`-`/`_`）
    /// 且**无重复**（重复会让「命令 vs 技能手势」判定出现歧义）。
    #[test]
    fn ui_commands_shape_and_uniqueness() {
        for c in UI_COMMANDS {
            assert!(c.starts_with('/'), "命令须以 `/` 开头: {c}");
            assert!(c.len() > 1, "命令须有名字: {c}");
            assert!(
                c[1..].chars().all(|ch| ch.is_alphanumeric() || ch == '-' || ch == '_'),
                "命令名只许字母数字/`-`/`_`: {c}"
            );
        }
        let mut seen = UI_COMMANDS.to_vec();
        seen.sort_unstable();
        let total = seen.len();
        seen.dedup();
        assert_eq!(seen.len(), total, "命令表不得有重复项: {UI_COMMANDS:?}");
    }

    // ── 输入形状 ───────────────────────────────────────────────────────

    #[test]
    fn command_detection_tolerates_leading_space() {
        assert!(is_command("/help"));
        assert!(is_command("  /help"));
        assert!(is_command("/skill-name do the thing"));
        assert!(!is_command("just text"));
        assert!(!is_command(""), "empty is not a command");
    }

    #[test]
    fn bare_slash_is_not_a_command() {
        // 单独的 `/` 是「打开补全面板」的手势，不是命令
        assert!(!is_command("/"));
        assert!(!is_command("  /"));
    }

    #[test]
    fn skill_gesture_requires_the_command_table() {
        // 这条是本会话修正的核心：`/help` 与 `/skill-name` 纯文本同形，
        //   只有命令表能分开它们。
        assert!(is_skill_gesture("/skill-name", UI));
        assert!(is_skill_gesture("/skill-name arg1 arg2", UI));
        assert!(is_skill_gesture("  /my_skill x", UI));
        // 命令表里的不算 skill 手势
        assert!(!is_skill_gesture("/help", UI));
        assert!(!is_skill_gesture("/model", UI));
        assert!(!is_skill_gesture("/vim", UI));
        assert!(!is_skill_gesture("plain text", UI));
        assert!(!is_skill_gesture("", UI));
    }

    #[test]
    fn skill_gesture_rejects_odd_first_token() {
        // 首 token 含非 [A-Za-z0-9_-] ⇒ 不是 skill 手势
        assert!(!is_skill_gesture("/foo.bar", UI));
        assert!(!is_skill_gesture("/foo/bar", UI));
        assert!(!is_skill_gesture("/", UI));
    }

    // ── 投递门控：空闲 ─────────────────────────────────────────────────

    #[test]
    fn idle_enter_runs_command_or_sends() {
        assert_eq!(decide(false, Key::Enter, "/help", UI), Delivery::RunCommand);
        assert_eq!(decide(false, Key::Enter, "hello", UI), Delivery::SendNow);
        assert_eq!(
            decide(false, Key::Enter, "/skill-name x", UI),
            Delivery::SendNow,
            "idle: a leading-/ line goes to the chat page, not the model"
        );
    }

    #[test]
    fn idle_non_enter_keys_are_not_delivery() {
        // 空闲时 Tab 是补全、不是投递 ⇒ 交回调用方
        assert_eq!(decide(false, Key::Tab, "hi", UI), Delivery::Ignore);
        assert_eq!(decide(false, Key::CtrlEnter, "hi", UI), Delivery::Ignore);
        assert_eq!(decide(false, Key::Other, "hi", UI), Delivery::Ignore);
    }

    // ── 投递门控：运行中 ───────────────────────────────────────────────

    #[test]
    fn running_enter_treats_command_as_command() {
        // 本模块最硬的一条：运行中命令不得静默变成 steer
        assert_eq!(decide(true, Key::Enter, "/model", UI), Delivery::RunCommand);
        assert_eq!(decide(true, Key::Enter, "/help", UI), Delivery::RunCommand);
    }

    #[test]
    fn running_enter_steers_skill_gesture_not_command() {
        // skill 手势不在命令表 ⇒ steer（不是 RunCommand）
        match decide(true, Key::Enter, "/skill-name x", UI) {
            Delivery::Steer {
                kind: SteerKind::SkillGesture,
            } => {}
            other => panic!("expected Steer(SkillGesture), got {other:?}"),
        }
    }

    #[test]
    fn running_enter_steers_plain_text() {
        match decide(true, Key::Enter, "please also check X", UI) {
            Delivery::Steer {
                kind: SteerKind::PlainText,
            } => {}
            other => panic!("expected Steer(PlainText), got {other:?}"),
        }
    }

    #[test]
    fn running_tab_queues_follow_up() {
        assert_eq!(decide(true, Key::Tab, "more", UI), Delivery::QueueFollowUp);
        assert_eq!(decide(true, Key::Tab, "/help", UI), Delivery::QueueFollowUp);
    }

    #[test]
    fn running_ctrl_enter_interrupts_and_delivers() {
        assert_eq!(
            decide(true, Key::CtrlEnter, "stop", UI),
            Delivery::InterruptAndDeliver
        );
        assert_eq!(
            decide(true, Key::CtrlEnter, "/help", UI),
            Delivery::InterruptAndDeliver
        );
    }

    #[test]
    fn running_other_keys_are_not_modelled() {
        assert_eq!(decide(true, Key::Other, "hi", UI), Delivery::Ignore);
    }

    #[test]
    fn describe_labels_are_stable() {
        assert_eq!(describe(&Delivery::RunCommand), "run-command");
        assert_eq!(describe(&Delivery::Ignore), "unhandled");
    }

    // ── rewind 边界 ─────────────────────────────────────────────────────

    #[test]
    fn rewind_before_the_containing_turn() {
        // turn 从 0 与 3 开始；消息 4 落在第二个 turn ⇒ 边界 = 3
        assert_eq!(rewind_boundary(4, &[0, 3, 7]), Some(3));
        assert_eq!(rewind_boundary(3, &[0, 3, 7]), Some(3));
    }

    #[test]
    fn rewind_cannot_pass_the_first_message() {
        // 消息落在第一个 turn 内 ⇒ 无历史可 replay
        assert_eq!(rewind_boundary(0, &[0, 3]), None);
        assert_eq!(rewind_boundary(1, &[0, 3]), None);
        assert_eq!(rewind_boundary(2, &[0, 3]), None);
    }

    #[test]
    fn rewind_rejects_empty_or_out_of_range() {
        assert_eq!(rewind_boundary(5, &[]), None);
        assert_eq!(rewind_boundary(0, &[2, 4]), None, "before any turn");
    }

    #[test]
    fn rewind_single_turn_history_is_rewindable() {
        // 只有一个 turn 起始 5 ⇒ 消息 8 落在该 turn 内，但它不是首个 ⇒ 边界 5
        assert_eq!(rewind_boundary(8, &[0, 5]), Some(5));
    }

    #[test]
    fn preview_counts_replayed_and_dropped() {
        let p = preview_rewind(5, &[0, 3, 6]).expect("rewindable");
        assert_eq!(p.replayed, 3);
        assert_eq!(p.dropped_turns, 2, "turns starting at 3 and 6 are dropped");
    }

    #[test]
    fn preview_is_none_when_not_rewindable() {
        assert!(preview_rewind(1, &[0, 3]).is_none());
    }
}

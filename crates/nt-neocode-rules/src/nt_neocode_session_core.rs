//! # nt_neocode_session_core — 会话核心事件纯规则（opencode Session Core 吸收）
//!
//! ## 吸收来源
//!
//! <https://github.com/anomalyco/opencode/blob/dev/AGENTS.md>「Session Core」
//! （MIT，2026-10-25 实取）三条判据：
//!
//! 1. **耐久事件最小化**：「record irreducible new facts and do not repeat
//!    state derivable by folding the ordered aggregate history」
//!    ⇒ 只追加不可推导的新事实，其余状态由有序历史折叠得出。
//! 2. **prompt 准入与模型执行分离**：`Session.prompt(...)` 先发布
//!    `session.inbox.enqueued`（投影插入一行 `session_inbox`），再唤醒执行；
//!    `session.inbox.delivered` 投影消费 inbox 行并在同一事务插入可见消息。
//!    `session_inbox` 只存**未消费**的工作。
//! 3. **每步一次 llm.stream，不建内存工具循环**：「Each step is one explicit
//!    `llm.stream` call that continues from reloaded history. Do not add an
//!    in-memory tool loop.」
//!
//! ## 熔炼判断
//!
//! 本模块只建模**事件形状与状态折叠**（纯数据 + 纯函数），不碰：
//! 存储（neobot store / JSONL）、执行调度（`SessionExecution`）、
//! 模型调用（引擎适配）。理由同 neocode 其余模块：执行面各归其主，
//! 这里只保证「哪些事件该落、哪些状态该推、哪些必须拒绝」的判据唯一。
//!
//! ## 三条不变量（可被单测钉死）
//!
//! - **I1 最小化**：[`is_redundant`] 对「可由历史折叠得出」的事件返回 true
//!   ⇒ 调用方拒绝追加，不落重复状态。
//! - **I2 准入/执行分离**：[`admit_prompt`] 只产生 `Enqueued`；执行层必须
//!   [`deliver_inbox`] 才产出可见消息。未 deliver 的 inbox 项**不可见**。
//! - **I3 每步一次调用**：[`next_step`] 对同一会话最多给出一步；没有
//!   「同一轮里连着跑工具」的隐式循环。
//!
//! ## Safety
//!
//! 纯数据 + 纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

use std::collections::{BTreeMap, BTreeSet};

/// 会话事件（耐久记录的最小单元）。
///
/// 字段刻意窄：只存**不可从有序历史推导**的事实。标题、最后活跃时间等
/// 投影态一律不进事件，由 [`fold`] 从事件序列推出。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SessionEvent {
    /// 会话已创建（携带唯一 id；重复 id 视为 adopt，不再落新事件）。
    Created { session_id: String },
    /// 用户提示已准入（耐久 inbox 行；尚未对模型可见）。
    PromptEnqueued {
        session_id: String,
        inbox_id: String,
        prompt: String,
    },
    /// inbox 项已投递（同一事务里应同时产生可见消息；本枚举只记事实）。
    PromptDelivered {
        session_id: String,
        inbox_id: String,
    },
    /// 一轮 assistant 输出已完成（一步一次模型调用）。
    AssistantCompleted {
        session_id: String,
        step: u32,
        text: String,
    },
    /// 一轮工具调用完成（agent 每步可能调用 0..n 个工具；用于 dup_call_limit）。
    /// 只记工具名（不含参数），因为「连续相同工具名」是多样性判据的关注点。
    ToolCalled {
        session_id: String,
        /// 第几步（与 `AssistantCompleted.step` 对齐）的工具调用。
        step: u32,
        /// 工具名（如 `search` / `read_file`）。
        tool: String,
    },
    /// 用户中断（sticky：之后到达的完成事件不得覆盖它）。
    Interrupted { session_id: String },
}

impl SessionEvent {
    /// 事件所属会话 id。
    pub fn session_id(&self) -> &str {
        match self {
            SessionEvent::Created { session_id }
            | SessionEvent::PromptEnqueued { session_id, .. }
            | SessionEvent::PromptDelivered { session_id, .. }
            | SessionEvent::AssistantCompleted { session_id, .. }
            | SessionEvent::ToolCalled { session_id, .. }
            | SessionEvent::Interrupted { session_id } => session_id,
        }
    }

    /// 事件类型名（日志/审计用；不含内容）。
    pub fn kind(&self) -> &'static str {
        match self {
            SessionEvent::Created { .. } => "created",
            SessionEvent::PromptEnqueued { .. } => "prompt_enqueued",
            SessionEvent::PromptDelivered { .. } => "prompt_delivered",
            SessionEvent::AssistantCompleted { .. } => "assistant_completed",
            SessionEvent::ToolCalled { .. } => "tool_called",
            SessionEvent::Interrupted { .. } => "interrupted",
        }
    }
}

/// 会话投影（由事件序列折叠出的只读视图；不单独持久化）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SessionView {
    /// 已存在（Created 事件出现过）。
    pub exists: bool,
    /// 未消费的 inbox 项（inbox_id → prompt，保持准入顺序）。
    pub pending: Vec<(String, String)>,
    /// 已投递的可见消息（按投递顺序）。
    pub delivered: Vec<String>,
    /// 已完成的 assistant 步数。
    pub steps: u32,
    /// 是否已被中断（sticky）。
    pub interrupted: bool,
    /// 最近一次记录的工具调用（step, tool），供 `dup_call_limit` 判定连续重复工具。
    pub last_tool: Option<(u32, String)>,
}

/// 折叠**单个会话**的事件序列 ⇒ 会话投影。
///
/// 语义与 opencode Session Core 对齐：
/// - `PromptEnqueued` 只进 pending；`PromptDelivered` 从 pending 移除并进
///   delivered（同事务语义由调用方保证，本函数只按序折叠）。
/// - `AssistantCompleted` 累加步数；`Interrupted` 置 sticky 位。
/// - 未知/重复的 deliver（找不到 pending）**不 panic**，按幂等忽略。
/// - 同一 `inbox_id` 的重复 enqueue 只保留第一次（耐久事件最小化；调用方
///   仍应先用 [`redundant_reason`] 拒绝重复写入，本处是折叠侧的第二道保险）。
///
/// 若事件来自多个会话，请改用 [`fold_session`]；把多会话事件混在一起折叠
/// 会把不同会话的 inbox 拼进同一个投影。
pub fn fold(events: &[SessionEvent]) -> SessionView {
    fold_events(events.iter())
}

/// 折叠指定会话的事件（跨会话事件自动忽略）。
///
/// 这是 `redundant_reason` / `deliver_inbox_for` / `next_step_for` 的共用
/// 作用域入口：会话边界先于状态折叠，避免同名的 `inbox_id` 跨会话串扰。
pub fn fold_session(events: &[SessionEvent], session_id: &str) -> SessionView {
    fold_events(
        events
            .iter()
            .filter(|event| event.session_id() == session_id),
    )
}

fn fold_events<'a, I>(events: I) -> SessionView
where
    I: IntoIterator<Item = &'a SessionEvent>,
{
    let mut view = SessionView::default();
    let mut seen_inbox = BTreeSet::new();
    for event in events {
        match event {
            SessionEvent::Created { .. } => view.exists = true,
            SessionEvent::PromptEnqueued {
                inbox_id, prompt, ..
            } => {
                // 同一会话内 inbox_id 是稳定键：重复准入不得在 pending 里出现两次。
                if seen_inbox.insert(inbox_id.clone()) {
                    view.pending.push((inbox_id.clone(), prompt.clone()));
                }
            }
            SessionEvent::PromptDelivered { inbox_id, .. } => {
                if let Some(pos) = view.pending.iter().position(|(id, _)| id == inbox_id) {
                    let (_, prompt) = view.pending.remove(pos);
                    view.delivered.push(prompt);
                }
            }
            SessionEvent::AssistantCompleted { step, .. } => {
                view.steps = view.steps.max(*step);
            }
            SessionEvent::ToolCalled { step, tool, .. } => {
                // 只记「最近一次工具名」用于 dup_call_limit 的连续相同判定；
                // 不参与其它投影态（结构化折叠保持最小）。
                view.last_tool = Some(((*step, tool.clone())));
            }
            SessionEvent::Interrupted { .. } => view.interrupted = true,
        }
    }
    view
}

/// 连续相同工具调用限制（I5：强制多样化，避免工具循环卡死）。
///
/// 连续调用同一个工具 `dup_limit` 次以上视为冗余，应拒绝追加或切换工具。
/// 返回 `Some(reason)` 表示当前 `next_tool` 与上一次工具相同且已达上限；
/// `None` 表示可继续调用（或第一次调用）。
pub fn dup_call_limit(
    history: &[SessionEvent],
    session_id: &str,
    next_tool: &str,
    dup_limit: usize,
) -> Option<&'static str> {
    let view = fold_session(history, session_id);
    if let Some((_, last)) = &view.last_tool {
        if last == next_tool {
            // 统计最近连续相同工具的次数
            let mut consecutive = 1;
            for event in history.iter().rev() {
                if let SessionEvent::ToolCalled { tool, .. } = event {
                    if tool == next_tool {
                        consecutive += 1;
                        if consecutive > dup_limit {
                            return Some("dup_call_limit reached");
                        }
                    } else {
                        break;
                    }
                }
            }
        }
    }
    None
}

/// 事件是否**冗余**（I1 最小化判据）：已存在的事实不重复落。
///
/// 返回 `Some(reason)` 表示应拒绝追加；`None` 表示可追加。
/// 判据全部基于「折叠后的历史」，不引入第二套状态机。
pub fn redundant_reason(history: &[SessionEvent], next: &SessionEvent) -> Option<&'static str> {
    let session_id = next.session_id();
    let view = fold_session(history, session_id);
    match next {
        SessionEvent::Created { .. } if view.exists => Some("session already created"),
        SessionEvent::PromptEnqueued { inbox_id, .. }
            if inbox_seen(history, session_id, inbox_id) =>
        {
            Some("inbox item already recorded")
        }
        SessionEvent::PromptDelivered { inbox_id, .. }
            if !view.pending.iter().any(|(id, _)| id == inbox_id) =>
        {
            Some("inbox item is not pending")
        }
        SessionEvent::AssistantCompleted { step, .. } if *step <= view.steps => {
            Some("step already recorded")
        }
        SessionEvent::Interrupted { .. } if view.interrupted => Some("already interrupted"),
        _ => None,
    }
}

/// 该会话里是否已经记录过这个 inbox 键（pending 或已投递都算）。
fn inbox_seen(history: &[SessionEvent], session_id: &str, inbox_id: &str) -> bool {
    history.iter().any(|event| {
        event.session_id() == session_id
            && match event {
                SessionEvent::PromptEnqueued {
                    inbox_id: id, ..
                }
                | SessionEvent::PromptDelivered {
                    inbox_id: id, ..
                } => id == inbox_id,
                _ => false,
            }
    })
}

/// 准入一条 prompt（I2：只入 inbox，不产生可见消息）。
///
/// 返回 `Enqueued` 事件；调用方必须先把它落盘/落库，再唤醒执行层。
/// `resume == false`（opencode 的 admit-only）时执行层不得自动 drain，
/// 该语义由调用方持有，本函数只保证事件形状。
pub fn admit_prompt(session_id: &str, inbox_id: &str, prompt: &str) -> SessionEvent {
    SessionEvent::PromptEnqueued {
        session_id: session_id.to_owned(),
        inbox_id: inbox_id.to_owned(),
        prompt: prompt.to_owned(),
    }
}

/// 带历史校验的准入：重复的 `inbox_id` 直接拒绝，不产出第二个 Enqueued。
///
/// 这是生产调用方应优先使用的入口；[`admit_prompt`] 保留为纯构造器
/// （无历史时只能生成事件，无法判断是否重复）。
pub fn try_admit_prompt(
    history: &[SessionEvent],
    session_id: &str,
    inbox_id: &str,
    prompt: &str,
) -> Result<SessionEvent, &'static str> {
    let event = admit_prompt(session_id, inbox_id, prompt);
    match redundant_reason(history, &event) {
        Some(reason) => Err(reason),
        None => Ok(event),
    }
}

/// 投递一条 inbox 项（I2：inbox 行消费 + 可见消息同事务）。
///
/// 返回 `None` 表示该项不在 pending（幂等重试：首投生效，重投忽略）。
///
/// 兼容入口：若同一个 `inbox_id` 在多个会话中都处于 pending，本函数
/// **fail-closed 返回 `None`**（无法安全猜属于哪个会话）；调用方已知会话时
/// 应使用 [`deliver_inbox_for`]。
pub fn deliver_inbox(history: &[SessionEvent], inbox_id: &str) -> Option<SessionEvent> {
    // 显式收集匹配会话并断言唯一，不靠迭代器 `next()` 取巧：
    // 取巧写法隐式依赖「BTreeMap 的字典序 + 恰好取两个」这一容器语义，
    // 一旦底层容器换成 HashMap（或过滤条件被后续改动扩充），
    // 「只取两个」会悄悄退化成「有歧义也返回第一个」。
    let matches: Vec<String> = group_by_session(history)
        .into_iter()
        .filter(|(_, view)| view.pending.iter().any(|(id, _)| id == inbox_id))
        .map(|(session_id, _)| session_id)
        .collect();
    let [session_id] = matches.as_slice() else {
        return None;
    };
    deliver_inbox_for(history, session_id, inbox_id)
}

/// 投递指定会话的一条 inbox 项（推荐入口）。
///
/// 返回 `None` 表示该项不在该会话的 pending（幂等重试：首投生效，重投忽略）。
pub fn deliver_inbox_for(
    history: &[SessionEvent],
    session_id: &str,
    inbox_id: &str,
) -> Option<SessionEvent> {
    let view = fold_session(history, session_id);
    if !view.pending.iter().any(|(id, _)| id == inbox_id) {
        return None;
    }
    Some(SessionEvent::PromptDelivered {
        session_id: session_id.to_owned(),
        inbox_id: inbox_id.to_owned(),
    })
}

/// 下一步是否允许发起一次模型调用（I3：每步一次，不建内存工具循环）。
///
/// 返回 `Some(step)` 表示可以发起第 `step` 步；`None` 表示当前没有可执行
/// 的 pending prompt（调用方不得空转）。
pub fn next_step(history: &[SessionEvent]) -> Option<u32> {
    next_step_scoped(history, None)
}

/// 指定会话的下一步（多会话事件流必须用本入口）。
///
/// `None` 表示会话不存在/无 pending/已中断；否则返回下一步步号。
pub fn next_step_for(history: &[SessionEvent], session_id: &str) -> Option<u32> {
    next_step_scoped(history, Some(session_id))
}

fn next_step_scoped(history: &[SessionEvent], session_id: Option<&str>) -> Option<u32> {
    let view = match session_id {
        Some(id) => fold_session(history, id),
        None => fold(history),
    };
    if view.interrupted {
        return None;
    }
    if view.pending.is_empty() {
        return None;
    }
    Some(view.steps.saturating_add(1))
}

/// 预算压力下的最终回答决策（I4：强制最终通知，防止叙事继续）。
///
/// agentloop 的核心机制：当预算（step 预算 / token 预算）即将耗尽时，插入
/// 一次性 `FORCED_FINAL` 指令，强制模型**直接给出最终答案**，而不是继续
/// 展开计划/循环工具调用（避免预算耗尽后还停在半成品叙事里）。
///
/// 判定逻辑：
/// - `budget_steps` 为 `Some(n)` 且 `view.steps >= n` ⇒ 已达步数上限 ⇒ 注入最终通知
///   （下一轮只许答、不许再起工具）；
/// - `budget_tokens` 为 `Some(t)` 且 `tokens_used >= t` ⇒ 已达 token 上限 ⇒ 注入；
/// - 两者都 `None` ⇒ 不注入（无预算约束）；
/// - 已 `Interrupted` / 无 pending ⇒ 返回 `None`（与 [`next_step`] 一致，不重复发令）。
///
/// 返回 `Some(ForcedFinal)` 时，调用方应在下一轮把 `FORCED_FINAL` 提示词
/// 拼到消息里，并禁止工具调用（执行面 `nt_agent` / `nt_neocode.rs` 负责封锁）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ForcedFinalReason {
    /// 步数预算耗尽：已完成步数达到上限。
    StepBudgetExhausted,
    /// token 预算耗尽：已用 token 达到上限。
    TokenBudgetExhausted,
}

/// 预算压力下的强制最终通知判定。
///
/// `budget_steps` / `budget_tokens` 为 `None` 表示该项不限制。
/// 返回 `Some(reason)` 表示**下一轮必须注入 `FORCED_FINAL`**；`None` 表示正常继续。
pub fn forced_final_notice(
    history: &[SessionEvent],
    session_id: &str,
    budget_steps: Option<u32>,
    budget_tokens: Option<u64>,
    tokens_used: u64,
) -> Option<ForcedFinalReason> {
    let view = fold_session(history, session_id);
    if view.interrupted {
        return None;
    }
    if view.pending.is_empty() {
        return None;
    }
    if let Some(max_steps) = budget_steps {
        if view.steps >= max_steps {
            return Some(ForcedFinalReason::StepBudgetExhausted);
        }
    }
    if let Some(max_tokens) = budget_tokens {
        if tokens_used >= max_tokens {
            return Some(ForcedFinalReason::TokenBudgetExhausted);
        }
    }
    None
}

/// 多会话索引：把事件按 session_id 分组（只读投影）。
pub fn group_by_session(events: &[SessionEvent]) -> BTreeMap<String, SessionView> {
    let mut grouped: BTreeMap<String, Vec<SessionEvent>> = BTreeMap::new();
    for event in events {
        grouped
            .entry(event.session_id().to_owned())
            .or_default()
            .push(event.clone());
    }
    grouped
        .into_iter()
        .map(|(id, evs)| {
            let view = fold_session(&evs, &id);
            (id, view)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn created(id: &str) -> SessionEvent {
        SessionEvent::Created {
            session_id: id.to_owned(),
        }
    }

    #[test]
    fn fold_enqueue_then_deliver_moves_to_visible() {
        let events = vec![
            created("s1"),
            admit_prompt("s1", "i1", "hello"),
            deliver_inbox(&[created("s1"), admit_prompt("s1", "i1", "hello")], "i1")
                .expect("pending item must deliver"),
        ];
        let view = fold(&events);
        assert!(view.exists);
        assert!(view.pending.is_empty(), "delivered item leaves inbox");
        assert_eq!(view.delivered, vec!["hello"]);
    }

    #[test]
    fn admit_only_keeps_prompt_invisible() {
        // I2：只准入不投递 ⇒ pending 有、delivered 空（不可见）
        let events = vec![created("s1"), admit_prompt("s1", "i1", "hello")];
        let view = fold(&events);
        assert_eq!(view.pending.len(), 1);
        assert!(view.delivered.is_empty());
    }

    #[test]
    fn deliver_unknown_inbox_is_idempotent_none() {
        let history = vec![created("s1")];
        assert!(deliver_inbox(&history, "nope").is_none());
    }

    #[test]
    fn duplicate_created_is_redundant() {
        let history = vec![created("s1")];
        assert_eq!(
            redundant_reason(&history, &created("s1")),
            Some("session already created")
        );
    }

    #[test]
    fn duplicate_step_is_redundant() {
        let history = vec![
            created("s1"),
            SessionEvent::AssistantCompleted {
                session_id: "s1".into(),
                step: 2,
                text: "a".into(),
            },
        ];
        let dup = SessionEvent::AssistantCompleted {
            session_id: "s1".into(),
            step: 2,
            text: "a".into(),
        };
        assert_eq!(
            redundant_reason(&history, &dup),
            Some("step already recorded")
        );
    }

    #[test]
    fn interrupted_is_sticky_and_blocks_next_step() {
        let history = vec![
            created("s1"),
            admit_prompt("s1", "i1", "hello"),
            SessionEvent::Interrupted {
                session_id: "s1".into(),
            },
        ];
        assert!(fold(&history).interrupted);
        assert_eq!(
            next_step(&history),
            None,
            "interrupted session must not step"
        );
        let dup = SessionEvent::Interrupted {
            session_id: "s1".into(),
        };
        assert_eq!(
            redundant_reason(&history, &dup),
            Some("already interrupted")
        );
    }

    #[test]
    fn next_step_requires_pending_prompt() {
        let history = vec![created("s1")];
        assert_eq!(next_step(&history), None, "no pending ⇒ no model call");
        let history = vec![created("s1"), admit_prompt("s1", "i1", "hi")];
        assert_eq!(next_step(&history), Some(1));
    }

    #[test]
    fn steps_fold_to_max_not_sum() {
        // 重复/乱序 step 不累加（折叠是 max，防止重试把步数吹大）
        let history = vec![
            created("s1"),
            SessionEvent::AssistantCompleted {
                session_id: "s1".into(),
                step: 3,
                text: "c".into(),
            },
            SessionEvent::AssistantCompleted {
                session_id: "s1".into(),
                step: 1,
                text: "a".into(),
            },
        ];
        assert_eq!(fold(&history).steps, 3);
    }

    #[test]
    fn group_by_session_isolates_state() {
        let events = vec![
            created("s1"),
            created("s2"),
            admit_prompt("s1", "i1", "one"),
            admit_prompt("s2", "i2", "two"),
        ];
        let grouped = group_by_session(&events);
        assert_eq!(grouped.len(), 2);
        assert_eq!(grouped["s1"].pending.len(), 1);
        assert_eq!(grouped["s2"].pending.len(), 1);
    }

    #[test]
    fn fold_session_ignores_other_sessions() {
        let events = vec![
            created("s1"),
            created("s2"),
            admit_prompt("s1", "i1", "one"),
            admit_prompt("s2", "i2", "two"),
        ];
        let s1 = fold_session(&events, "s1");
        assert!(s1.exists);
        assert_eq!(s1.pending, vec![("i1".to_owned(), "one".to_owned())]);
        assert!(!fold_session(&events, "missing").exists);
    }

    #[test]
    fn same_inbox_id_in_different_sessions_does_not_cross_talk() {
        let history = vec![
            created("s1"),
            created("s2"),
            admit_prompt("s1", "shared", "one"),
            admit_prompt("s2", "shared", "two"),
        ];
        // 不指定会话的兼容入口：歧义 ⇒ fail-closed（不得猜）。
        assert!(deliver_inbox(&history, "shared").is_none());
        // 指定会话：各投各的，互不消费。
        let d1 = deliver_inbox_for(&history, "s1", "shared").expect("s1 pending");
        assert_eq!(d1.session_id(), "s1");
        let mut after = history.clone();
        after.push(d1);
        let s2 = fold_session(&after, "s2");
        assert_eq!(s2.pending.len(), 1, "s1 投递不得消费 s2 的同名 inbox");
        assert!(deliver_inbox_for(&after, "s1", "shared").is_none(), "重投幂等");
    }

    #[test]
    fn duplicate_inbox_admission_is_rejected_and_folded_once() {
        let history = vec![created("s1"), admit_prompt("s1", "i1", "one")];
        let dup = admit_prompt("s1", "i1", "one");
        assert_eq!(
            redundant_reason(&history, &dup),
            Some("inbox item already recorded")
        );
        assert_eq!(
            try_admit_prompt(&history, "s1", "i1", "one"),
            Err("inbox item already recorded")
        );
        // 折叠侧第二道保险：即使坏数据里已有重复事件，pending 也只出现一次。
        let dirty = vec![
            created("s1"),
            admit_prompt("s1", "i1", "one"),
            admit_prompt("s1", "i1", "one"),
        ];
        assert_eq!(fold(&dirty).pending.len(), 1);
    }

    #[test]
    fn delivered_inbox_key_cannot_be_reused() {
        let history = vec![
            created("s1"),
            admit_prompt("s1", "i1", "one"),
            deliver_inbox_for(&[created("s1"), admit_prompt("s1", "i1", "one")], "s1", "i1")
                .expect("first delivery"),
        ];
        assert_eq!(
            redundant_reason(&history, &admit_prompt("s1", "i1", "reused")),
            Some("inbox item already recorded"),
            "已投递的 inbox 键不得被复用（否则投递记录无法唯一寻址）"
        );
        assert!(next_step_for(&history, "s1").is_none(), "投递后无 pending");
    }

    #[test]
    fn next_step_is_scoped_per_session() {
        let history = vec![
            created("s1"),
            created("s2"),
            admit_prompt("s1", "i1", "one"),
            SessionEvent::AssistantCompleted {
                session_id: "s1".into(),
                step: 1,
                text: "done".into(),
            },
            SessionEvent::Interrupted {
                session_id: "s2".into(),
            },
            admit_prompt("s2", "i2", "two"),
        ];
        assert_eq!(next_step_for(&history, "s1"), Some(2));
        assert_eq!(next_step_for(&history, "s2"), None, "s2 中断不得影响 s1");
        assert_eq!(next_step_for(&history, "missing"), None);
    }

    #[test]
    fn forced_final_notice_on_step_budget() {
        // 步数预算 = 3；已完成 3 步 ⇒ 下一轮必须注入 FORCED_FINAL
        let history = vec![
            created("s1"),
            admit_prompt("s1", "i1", "go"),
            SessionEvent::AssistantCompleted {
                session_id: "s1".into(),
                step: 3,
                text: "done".into(),
            },
        ];
        assert_eq!(
            forced_final_notice(&history, "s1", Some(3), None, 100),
            Some(ForcedFinalReason::StepBudgetExhausted)
        );
        // 步数未到上限 ⇒ 不注入
        assert_eq!(
            forced_final_notice(&history, "s1", Some(5), None, 100),
            None
        );
    }

    #[test]
    fn forced_final_notice_on_token_budget() {
        let history = vec![created("s1"), admit_prompt("s1", "i1", "go")];
        // token 已用尽 ⇒ 注入
        assert_eq!(
            forced_final_notice(&history, "s1", None, Some(1000), 1000),
            Some(ForcedFinalReason::TokenBudgetExhausted)
        );
        // token 还有余量 ⇒ 不注入
        assert_eq!(
            forced_final_notice(&history, "s1", None, Some(1000), 500),
            None
        );
    }

    #[test]
    fn forced_final_notice_respects_interrupted_and_empty() {
        // 中断会话：即便预算耗尽也不注入（I4 与 I2/I3 一致，fail-closed）
        let history = vec![
            created("s1"),
            admit_prompt("s1", "i1", "go"),
            SessionEvent::Interrupted { session_id: "s1".into() },
            SessionEvent::AssistantCompleted {
                session_id: "s1".into(),
                step: 3,
                text: "done".into(),
            },
        ];
        assert_eq!(
            forced_final_notice(&history, "s1", Some(3), None, 100),
            None,
            "中断会话不得注入任何指令"
        );
        // 无 pending ⇒ 不注入（与 next_step 一致）
        let empty = vec![created("s2")];
        assert_eq!(forced_final_notice(&empty, "s2", Some(1), None, 100), None);
    }

    #[test]
    fn dup_call_limit_prevents_repeated_tool() {
        let history = vec![
            created("s1"),
            admit_prompt("s1", "i1", "go"),
            SessionEvent::ToolCalled {
                session_id: "s1".into(),
                step: 1,
                tool: "search".to_string(),
            },
            SessionEvent::ToolCalled {
                session_id: "s1".into(),
                step: 2,
                tool: "search".to_string(),
            },
        ];
        assert_eq!(
            dup_call_limit(&history, "s1", "search", 2),
            Some("dup_call_limit reached")
        );
        assert_eq!(dup_call_limit(&history, "s1", "read_file", 2), None);
    }
}

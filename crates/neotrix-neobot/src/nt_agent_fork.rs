//! `nt_agent_fork` — 继承父级上下文的 fork 子 agent（单层、有界、可审计）。
//!
//! # 吸收边界
//!
//! 机制来自 claude-code `packages/builtin-tools/src/tools/AgentTool/forkSubagent.ts`
//! 与 `src/utils/forkedAgent.ts`：子 agent 复用父级上下文、工具面与模型，
//! 只把每个子任务不同的 directive 放在尾部；fork 子级不得再 fork。
//!
//! 本仓**不复制上游源码**，也不声称「保证 prompt cache 命中」。neobot 的
//! 引擎由 trait 适配，system prompt / tools / thinking config 不都能由调用方
//! 逐字节指定，故这里只保证：父历史顺序不变、同一个子任务前缀稳定、末尾
//! directive 是唯一变化项。缓存是否命中由具体引擎决定。
//!
//! # 诚实边界
//!
//! `messages` 表只保存 user/assistant 文本，不保存跨轮 `tool_calls` /
//! `tool_call_id`。因此从 SQLite 读出的 fork 种子不包含完整工具链；硬编
//! Tool 行会制造孤儿 tool 消息（OpenAI 兼容端点直接 400）。本模块接受
//! 调用方给的 `TranscriptItem`，不凭库表猜造工具链。

use crate::nt_agent::RunContext;
use crate::nt_config::NeobotConfig;
use crate::nt_engine::EngineAdapter;
use crate::nt_error::NtBotError;
use crate::nt_policy::Actor;
use crate::nt_store::NeobotStore;
use crate::nt_types::{TaskStatus, TranscriptItem, TranscriptRole, TurnStatus};

/// fork 子 agent 的固定标记。递归判定只认这个标记，不靠自由文本猜。
pub const FORK_MARKER: &str = "<neobot-fork>";
/// 与 agent 内环同一预算：超过后父历史会被裁掉（裁掉的条数必须回报）。
pub const FORK_HISTORY_MAX_ITEMS: usize = 200;
pub const FORK_HISTORY_MAX_BYTES: usize = 256 * 1024;
/// 子任务指令上限（防止把一整份需求文档塞进尾部，挤掉父历史）。
pub const MAX_DIRECTIVE_CHARS: usize = 16_000;

/// fork 准备结果。
#[derive(Debug, Clone)]
pub struct ForkPlan {
    /// 父历史（已按预算裁剪，保持原顺序）。
    pub history: Vec<TranscriptItem>,
    /// 本轮 user 消息：固定标记 + directive。
    pub directive: String,
    /// 被预算裁掉的父历史条数（>0 必须在 CLI 明示）。
    pub dropped_history_items: usize,
    /// 被裁掉历史里包含的 tool 条数（用于说明工具链是否完整）。
    pub dropped_tool_items: usize,
}

/// 一次已完成的 fork：子会话 + 子任务 + 裁剪信息。
#[derive(Debug, Clone)]
pub struct ForkOutcome {
    pub status: TurnStatus,
    pub child_convo_id: String,
    pub plan: ForkPlan,
}

/// fork 入参：显式传父历史，避免库层猜造工具链。
#[derive(Debug, Clone)]
pub struct ForkRequest<'a> {
    pub parent_history: &'a [TranscriptItem],
    pub directive: &'a str,
    /// 父 agent 是否已经处于 fork 子级（递归防护）。
    pub parent_is_fork_child: bool,
}

/// 准备一次 fork。
///
/// 失败条件全部显式：
/// - 父级已是 fork 子级 ⇒ 拒绝（fork 不得再 fork）；
/// - directive 为空/超长 ⇒ 拒绝；
/// - 历史里已有 fork 标记（调用方传入的父历史本身就是子级）⇒ 拒绝。
pub fn prepare_fork(request: ForkRequest<'_>) -> Result<ForkPlan, NtBotError> {
    let directive = request.directive.trim();
    if directive.is_empty() {
        return Err(NtBotError::Invalid(
            "fork directive is empty (a fork without a task has no reason to exist)".to_owned(),
        ));
    }
    if directive.chars().count() > MAX_DIRECTIVE_CHARS {
        return Err(NtBotError::Invalid(format!(
            "fork directive exceeds {MAX_DIRECTIVE_CHARS} chars"
        )));
    }
    if request.parent_is_fork_child || history_has_fork_marker(request.parent_history) {
        return Err(NtBotError::Invalid(
            "fork recursion refused: the parent is already a fork child".to_owned(),
        ));
    }

    let (history, dropped_history_items) = trim_history(
        request.parent_history,
        FORK_HISTORY_MAX_ITEMS,
        FORK_HISTORY_MAX_BYTES,
    );
    let dropped_tool_items = count_dropped_tools(request.parent_history, &history);

    Ok(ForkPlan {
        history,
        directive: format!("{FORK_MARKER}\n{directive}"),
        dropped_history_items,
        dropped_tool_items,
    })
}

/// 父历史是否含 fork 标记（只扫 user 文本，与上游 `isInForkChild` 同判据）。
pub fn history_has_fork_marker(history: &[TranscriptItem]) -> bool {
    history
        .iter()
        .any(|item| item.role == TranscriptRole::User && item.content.contains(FORK_MARKER))
}

/// 从会话的**已完成任务账**恢复父历史（`messages` 为空时的 fallback）。
///
/// 为什么需要：`neobot run --convo` 目前只写 `tasks` / `steps`，不写
/// `messages`；直接 `history_seed` 会得到空历史。fork 若因此拒绝，用户会
/// 看到“父会话明明跑过却没有上下文”。这里从该会话最近完成任务的 `reply`
/// 步骤恢复 user 文本（任务标题不够，`steps` 里没有原始 user prompt）。
///
/// **诚实边界**：`steps` 只存最终 reply，不存原始 user prompt，也不存
/// 跨轮 tool_calls。故恢复出的 assistant 文本可靠，user 段只能用一条
/// 明确标注的占位；不伪造工具链。调用方应在输出里说明 `source=task-ledger`。
pub fn history_from_task_ledger(
    store: &NeobotStore,
    convo_id: &str,
    max_tasks: i64,
) -> Result<Vec<TranscriptItem>, NtBotError> {
    let tasks = store.list_convo_tasks(convo_id, max_tasks.clamp(1, 50))?;
    let mut out = Vec::new();
    for task in tasks.into_iter().rev() {
        if task.status != TaskStatus::Done {
            continue;
        }
        let Some(reply) = store.last_step(&task.id, "reply")? else {
            continue;
        };
        if !reply.ok || reply.output.trim().is_empty() {
            continue;
        }
        let user_text = if task.title.contains(FORK_MARKER) {
            format!("{FORK_MARKER}\n[从任务账恢复：{}]", task.title)
        } else {
            format!("[从任务账恢复：{}]（原始 user 文本未持久化）", task.title)
        };
        out.push(TranscriptItem {
            role: TranscriptRole::User,
            content: user_text,
            tool_calls: Vec::new(),
            tool_call_id: None,
            image: None,
        });
        out.push(TranscriptItem {
            role: TranscriptRole::Assistant,
            content: reply.output,
            tool_calls: Vec::new(),
            tool_call_id: None,
            image: None,
        });
    }
    Ok(out)
}

/// 从尾部保留预算内的历史，返回 `(裁剪后的历史, 被裁条数)`。
///
/// 为什么从尾部保留：父级最近的决定/结论比远古聊天更影响子任务；且与
/// `history_seed` 的「近段优先」同口径。裁剪后必须保持 tool call/result
/// 配对：保留一个「有 tool_calls 但结果被裁掉」的 assistant 会让端点 400，
/// 保留一个没有前置调用的 Tool 行同样会 400。故从预算起点向右寻找第一个
/// **结构完整**的后缀；找不到就退化为空历史（并如实回报裁掉条数）。
fn trim_history(
    history: &[TranscriptItem],
    max_items: usize,
    max_bytes: usize,
) -> (Vec<TranscriptItem>, usize) {
    if history.is_empty() {
        return (Vec::new(), 0);
    }
    if max_items == 0 || max_bytes == 0 {
        return (Vec::new(), history.len());
    }

    // 先修掉历史两端的结构残缺：末尾悬空的 tool_call 没有结果，
    // 或开头是上一段历史被截断后留下的孤儿 Tool 行。这里必须在预算
    // 裁剪**之前**做，否则「有效前缀 + 悬空尾部」会被误判成整段不可用。
    let normalized = normalize_history(history.to_vec());
    if normalized.is_empty() {
        return (Vec::new(), history.len());
    }

    // 先求预算允许的最早起点，再从该点向前搜索最长合法后缀。
    // `budget_start` 只负责给出上界；下面的循环会重新计算候选的真实
    // 权重，因为结构修复可能删掉候选里的某些行。
    let budget_start = budget_window_start(&normalized, max_items, max_bytes);
    let mut chosen = Vec::new();
    for start in 0..=budget_start {
        let candidate = normalize_history(normalized[start..].to_vec());
        if candidate.is_empty() {
            continue;
        }
        if candidate.len() > max_items
            || transcript_bytes(&candidate) > max_bytes
            || !history_suffix_is_paired(&candidate)
        {
            continue;
        }
        // `start` 从小到大 = 候选从长到短，第一个合法候选就是最长。
        chosen = candidate;
        break;
    }
    let dropped = history.len().saturating_sub(chosen.len());
    (chosen, dropped)
}

/// 从尾部向前取预算窗口，返回窗口起点。
///
/// 这里只回答「按条数/字节最多能装到哪」，不判断 tool 配对；结构问题由
/// [`normalize_history`] 和调用方的候选校验负责。
fn budget_window_start(history: &[TranscriptItem], max_items: usize, max_bytes: usize) -> usize {
    let mut start = history.len();
    let mut bytes = 0usize;
    while start > 0 {
        let next = start - 1;
        let Some(item) = history.get(next) else {
            break;
        };
        let weight = transcript_weight(item);
        let next_count = history.len().saturating_sub(next);
        if next_count > max_items || bytes.saturating_add(weight) > max_bytes {
            break;
        }
        bytes = bytes.saturating_add(weight);
        start = next;
    }
    start
}

/// 删除历史中无法与 tool_call/result 配对的行，保留仍然有效的顺序。
///
/// 只做结构修复，不按预算删减；调用方随后再做预算裁剪。循环直到没有可删
/// 项，覆盖三种残缺：
/// - 末尾 assistant 发出 tool_call，但结果不在历史里；
/// - Tool 行找不到本历史内更早的 assistant tool_call；
/// - 某个 assistant 的 tool_call 永远没有对应结果。
fn normalize_history(mut history: Vec<TranscriptItem>) -> Vec<TranscriptItem> {
    loop {
        let before = history.len();

        // 尾部悬空 assistant tool_call（没有后续结果）。
        while history
            .last()
            .map(|item| item.role == TranscriptRole::Assistant && !item.tool_calls.is_empty())
            .unwrap_or(false)
        {
            history.pop();
        }

        // 尾部孤儿 Tool 行（它引用的 call 已被裁掉）。
        while history
            .last()
            .map(|item| {
                item.role == TranscriptRole::Tool
                    && !tool_has_prior_call(&history[..history.len().saturating_sub(1)], item)
            })
            .unwrap_or(false)
        {
            history.pop();
        }

        // 开头孤儿 Tool 行：从预算窗口中间开始截取时最常见。
        while history
            .first()
            .map(|item| item.role == TranscriptRole::Tool)
            .unwrap_or(false)
        {
            history.remove(0);
        }

        let mut seen_calls = std::collections::HashSet::new();
        let mut seen_results = std::collections::HashSet::new();
        let mut orphan_tool = None;
        for (index, item) in history.iter().enumerate() {
            match item.role {
                TranscriptRole::Assistant => {
                    for call in &item.tool_calls {
                        seen_calls.insert(call.id.as_str());
                    }
                }
                TranscriptRole::Tool => {
                    let Some(id) = item.tool_call_id.as_deref() else {
                        orphan_tool = Some(index);
                        break;
                    };
                    if !seen_calls.contains(id) {
                        orphan_tool = Some(index);
                        break;
                    }
                    seen_results.insert(id);
                }
                TranscriptRole::User => {}
            }
        }
        if let Some(index) = orphan_tool {
            history.remove(index);
            continue;
        }

        let missing_result = history.iter().position(|item| {
            item.role == TranscriptRole::Assistant
                && item
                    .tool_calls
                    .iter()
                    .any(|call| !seen_results.contains(call.id.as_str()))
        });
        if let Some(index) = missing_result {
            history.remove(index);
            continue;
        }

        if history.len() == before {
            return history;
        }
    }
}

fn tool_has_prior_call(history: &[TranscriptItem], tool: &TranscriptItem) -> bool {
    let Some(id) = tool.tool_call_id.as_deref() else {
        return false;
    };
    history.iter().any(|item| {
        item.role == TranscriptRole::Assistant && item.tool_calls.iter().any(|call| call.id == id)
    })
}

fn transcript_bytes(history: &[TranscriptItem]) -> usize {
    history.iter().fold(0usize, |total, item| {
        total.saturating_add(transcript_weight(item))
    })
}

/// 历史后缀是否满足 tool call/result 双向配对。
///
/// - Tool 行必须引用本后缀内**更早**的 assistant tool_call；
/// - assistant 的每个 tool_call 必须在本后缀内出现结果。
fn history_suffix_is_paired(history: &[TranscriptItem]) -> bool {
    use std::collections::HashSet;

    let mut seen_calls: HashSet<&str> = HashSet::new();
    let mut seen_results: HashSet<&str> = HashSet::new();
    for item in history {
        match item.role {
            TranscriptRole::Assistant => {
                for call in &item.tool_calls {
                    seen_calls.insert(call.id.as_str());
                }
            }
            TranscriptRole::Tool => {
                let Some(id) = item.tool_call_id.as_deref() else {
                    return false;
                };
                if !seen_calls.contains(id) {
                    return false;
                }
                seen_results.insert(id);
            }
            TranscriptRole::User => {}
        }
    }
    seen_calls.is_subset(&seen_results)
}

fn count_dropped_tools(before: &[TranscriptItem], after: &[TranscriptItem]) -> usize {
    let kept = after
        .iter()
        .filter(|item| item.role == TranscriptRole::Tool)
        .count();
    before
        .iter()
        .filter(|item| item.role == TranscriptRole::Tool)
        .count()
        .saturating_sub(kept)
}

fn transcript_weight(item: &TranscriptItem) -> usize {
    item.content.len()
        + item
            .tool_calls
            .iter()
            .map(|call| call.id.len() + call.wire_arguments().len() + call.name.wire_name().len())
            .sum::<usize>()
        + item.tool_call_id.as_deref().map(str::len).unwrap_or(0)
        + item
            .image
            .as_ref()
            .map(|image| image.base64.len())
            .unwrap_or(0)
}

/// 跑一次 fork。调用方必须已完成插件/MCP 装载（与 `nt_agent` 同一条装载契约）。
///
/// 子级使用**独立 side-thread 会话**，标题带 [`FORK_MARKER`]。递归防护由本
/// 函数查父会话标题，不再依赖调用方传入的 `parent_is_fork_child`：
/// CLI 从 task-ledger 恢复的 user 占位可能不含 marker，只扫历史会漏掉。
/// 父会话本身保持可继续 fork；只有子会话被标记为 fork child。
///
/// 父历史由调用方在本轮 user 写入之前读好；本函数不再读库补历史，避免重复
/// 当前输入。
pub fn run_fork(
    store: &NeobotStore,
    config: &NeobotConfig,
    engine: &dyn EngineAdapter,
    parent_convo: Option<&str>,
    parent_history: &[TranscriptItem],
    directive: &str,
    title: &str,
) -> Result<ForkOutcome, NtBotError> {
    if let Some(parent) = parent_convo {
        if conversation_is_fork_child(store, parent)? {
            return Err(NtBotError::Invalid(
                "fork recursion refused: the parent is already a fork child".to_owned(),
            ));
        }
    }
    let plan = prepare_fork(ForkRequest {
        parent_history,
        directive,
        parent_is_fork_child: false,
    })?;
    let child_title = fork_child_title(title);
    let child_convo_id = match parent_convo {
        Some(parent) => store.insert_side_thread(parent, &child_title)?,
        None => store.create_conversation("group", &child_title, &[])?,
    };
    let task_title = fork_child_task_title(title);
    let ctx = RunContext::new(
        store,
        config,
        engine,
        Actor::Bot,
        "fork",
        &task_title,
        &plan.directive,
        Some(&child_convo_id),
    );
    let status =
        crate::nt_agent::run_local_turn_cancellable_seeded(&ctx, &plan.history, None, None, None)?;
    Ok(ForkOutcome {
        status,
        child_convo_id,
        plan,
    })
}

/// 父会话是否已是 fork 子级（会话标题是唯一稳定判据）。
pub fn conversation_is_fork_child(
    store: &NeobotStore,
    convo_id: &str,
) -> Result<bool, NtBotError> {
    if store
        .get_convo_title(convo_id)?
        .map(|title| title.contains(FORK_MARKER))
        .unwrap_or(false)
    {
        return Ok(true);
    }
    // 会话标题可被用户重命名；任务标题里的 marker 是第二证据。
    Ok(store
        .list_convo_tasks(convo_id, 50)?
        .iter()
        .any(|task| task.title.contains(FORK_MARKER)))
}

/// side-thread 标题上限 80 字；保留 marker 与用户标题，超长时截断正文。
fn fork_child_title(title: &str) -> String {
    let title = title.trim();
    let prefix = format!("{FORK_MARKER} ");
    let room = 80usize.saturating_sub(prefix.chars().count());
    let body: String = if title.is_empty() {
        "fork".chars().take(room).collect()
    } else {
        title.chars().take(room).collect()
    };
    format!("{prefix}{body}")
}

/// 任务标题同样带 marker，作为 task-ledger fallback 的第二证据。
fn fork_child_task_title(title: &str) -> String {
    let title = title.trim();
    let body = if title.is_empty() { "fork" } else { title };
    format!("{FORK_MARKER} {body}")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nt_types::{ToolCall, ToolName};

    fn item(role: TranscriptRole, text: &str) -> TranscriptItem {
        TranscriptItem {
            role,
            content: text.to_owned(),
            tool_calls: Vec::new(),
            tool_call_id: None,
            image: None,
        }
    }

    fn assistant_call(id: &str) -> TranscriptItem {
        TranscriptItem {
            role: TranscriptRole::Assistant,
            content: String::new(),
            tool_calls: vec![ToolCall {
                id: id.to_owned(),
                name: ToolName::Bash,
                args: serde_json::json!({"command": "true"}),
            }],
            tool_call_id: None,
            image: None,
        }
    }

    #[test]
    fn inherits_parent_history_in_order_and_only_changes_tail() {
        let parent = vec![
            item(TranscriptRole::User, "u1"),
            item(TranscriptRole::Assistant, "a1"),
        ];
        let plan = prepare_fork(ForkRequest {
            parent_history: &parent,
            directive: "do the thing",
            parent_is_fork_child: false,
        })
        .expect("fork");
        assert_eq!(plan.history.len(), 2);
        assert_eq!(plan.history[0].content, "u1");
        assert_eq!(plan.history[1].content, "a1");
        assert!(plan.directive.starts_with(FORK_MARKER));
        assert!(plan.directive.ends_with("do the thing"));
        assert_eq!(plan.dropped_history_items, 0);
    }

    #[test]
    fn child_cannot_fork_again() {
        let parent = vec![item(TranscriptRole::User, &format!("{FORK_MARKER}\nchild"))];
        let err = prepare_fork(ForkRequest {
            parent_history: &parent,
            directive: "nested",
            parent_is_fork_child: false,
        })
        .expect_err("nested fork must be refused");
        assert!(err.to_string().contains("recursion"));
    }

    #[test]
    fn explicit_parent_child_flag_is_refused() {
        let parent = vec![item(TranscriptRole::User, "u")];
        let err = prepare_fork(ForkRequest {
            parent_history: &parent,
            directive: "nested",
            parent_is_fork_child: true,
        })
        .expect_err("parent flag must refuse");
        assert!(err.to_string().contains("recursion"));
    }

    #[test]
    fn empty_directive_is_refused() {
        let err = prepare_fork(ForkRequest {
            parent_history: &[],
            directive: "   ",
            parent_is_fork_child: false,
        })
        .expect_err("empty directive");
        assert!(err.to_string().contains("empty"));
    }

    #[test]
    fn different_directives_share_history_prefix() {
        let parent = vec![item(TranscriptRole::User, "same")];
        let a = prepare_fork(ForkRequest {
            parent_history: &parent,
            directive: "A",
            parent_is_fork_child: false,
        })
        .expect("A");
        let b = prepare_fork(ForkRequest {
            parent_history: &parent,
            directive: "B",
            parent_is_fork_child: false,
        })
        .expect("B");
        assert_eq!(
            a.history
                .iter()
                .map(|i| (i.role, i.content.as_str()))
                .collect::<Vec<_>>(),
            b.history
                .iter()
                .map(|i| (i.role, i.content.as_str()))
                .collect::<Vec<_>>()
        );
        assert_ne!(a.directive, b.directive);
    }

    #[test]
    fn trimming_reports_dropped_items_and_never_leaves_orphan_tool_rows() {
        let mut parent = Vec::new();
        parent.push(item(TranscriptRole::User, "old"));
        parent.push(assistant_call("call-1"));
        parent.push(TranscriptItem {
            role: TranscriptRole::Tool,
            content: "result".to_owned(),
            tool_calls: Vec::new(),
            tool_call_id: Some("call-1".to_owned()),
            image: None,
        });
        let plan = prepare_fork(ForkRequest {
            parent_history: &parent,
            directive: "x",
            parent_is_fork_child: false,
        })
        .expect("fork");
        assert_eq!(plan.dropped_history_items, 0);
        assert!(plan
            .history
            .iter()
            .filter(|i| i.role == TranscriptRole::Tool)
            .all(|i| i.tool_call_id.is_some()));
    }

    #[test]
    fn dangling_tail_does_not_discard_valid_prefix() {
        let parent = vec![
            item(TranscriptRole::User, "valid parent"),
            item(TranscriptRole::Assistant, "valid answer"),
            assistant_call("unfinished-call"),
        ];
        let plan = prepare_fork(ForkRequest {
            parent_history: &parent,
            directive: "child task",
            parent_is_fork_child: false,
        })
        .expect("fork");
        assert_eq!(plan.history.len(), 2);
        assert_eq!(plan.history[0].content, "valid parent");
        assert_eq!(plan.history[1].content, "valid answer");
        assert_eq!(plan.dropped_history_items, 1);
    }

    #[test]
    fn budget_cut_removes_orphan_tool_rows_without_using_them_as_the_whole_history() {
        let parent = vec![
            item(TranscriptRole::User, "u"),
            assistant_call("call-1"),
            TranscriptItem {
                role: TranscriptRole::Tool,
                content: "result".to_owned(),
                tool_calls: Vec::new(),
                tool_call_id: Some("call-1".to_owned()),
                image: None,
            },
        ];
        let (trimmed, dropped) = trim_history(&parent, 1, usize::MAX);
        assert!(
            trimmed.is_empty(),
            "one item cannot contain a paired call/result"
        );
        assert_eq!(dropped, parent.len());
    }

    #[test]
    fn seeded_history_reaches_engine_before_current_directive() {
        use crate::nt_config::{default_write_budget, EngineKind, PolicyMode, UIMode};
        use crate::nt_engine::EngineTurn;
        use std::sync::{Arc, Mutex};

        struct Probe {
            seen: Arc<Mutex<Vec<TranscriptItem>>>,
            prompts: Arc<Mutex<Vec<String>>>,
        }
        impl EngineAdapter for Probe {
            fn engine_id(&self) -> &str {
                "probe"
            }
            fn probe(&self) -> Result<String, NtBotError> {
                Ok("ok".to_owned())
            }
            fn run_turn(&self, _prompt: &str, _inbox: &[String]) -> Result<EngineTurn, NtBotError> {
                Ok(EngineTurn {
                    assistant_text: String::new(),
                    status: TurnStatus::Done,
                    tool_calls: Vec::new(),
                    usage: None,
                    side_effects: Vec::new(),
                })
            }
            fn run_turn_with_history(
                &self,
                prompt: &str,
                history: &[TranscriptItem],
            ) -> Result<EngineTurn, NtBotError> {
                self.seen
                    .lock()
                    .map_err(|_| NtBotError::Store("probe poisoned".to_owned()))?
                    .extend_from_slice(history);
                self.prompts
                    .lock()
                    .map_err(|_| NtBotError::Store("probe poisoned".to_owned()))?
                    .push(prompt.to_owned());
                Ok(EngineTurn {
                    assistant_text: String::new(),
                    status: TurnStatus::Done,
                    tool_calls: Vec::new(),
                    usage: None,
                    side_effects: Vec::new(),
                })
            }
        }

        let store = NeobotStore::open(":memory:").expect("store");
        let dir = crate::nt_testutil::temp_dir("fork-seed");
        let _ = std::fs::remove_dir_all(&dir);
        let cfg = NeobotConfig {
            data_dir: dir.clone(),
            workspace_dir: dir.join("workspace"),
            policy_mode: PolicyMode::Enforce,
            human_has_control: false,
            max_steps: 1,
            engine: EngineKind::Echo,
            computer_allow: Vec::new(),
            computer_hosts: Vec::new(),
            extra_deny: Vec::new(),
            write_budget: default_write_budget(),
            dsh_api_url: String::new(),
            trade_api_url: String::new(),
            ui_mode: UIMode::default(),
        };
        let seen = Arc::new(Mutex::new(Vec::new()));
        let prompts = Arc::new(Mutex::new(Vec::new()));
        let engine = Probe {
            seen: Arc::clone(&seen),
            prompts: Arc::clone(&prompts),
        };
        let parent = vec![item(TranscriptRole::User, "parent")];
        let outcome =
            run_fork(&store, &cfg, &engine, None, &parent, "child", "fork").expect("run fork");
        let plan = outcome.plan;
        let seen = seen.lock().expect("seen");
        assert_eq!(seen.first().map(|i| i.content.as_str()), Some("parent"));
        let prompts = prompts.lock().expect("prompts");
        assert_eq!(
            prompts.first().map(String::as_str),
            Some(plan.directive.as_str())
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn fork_creates_marked_child_side_thread_and_refuses_grandchild() {
        use crate::nt_config::{default_write_budget, EngineKind, PolicyMode, UIMode};
        use crate::nt_engine::EngineTurn;

        struct Done;
        impl EngineAdapter for Done {
            fn engine_id(&self) -> &str {
                "done"
            }
            fn probe(&self) -> Result<String, NtBotError> {
                Ok("ok".to_owned())
            }
            fn run_turn(&self, _prompt: &str, _inbox: &[String]) -> Result<EngineTurn, NtBotError> {
                Ok(EngineTurn {
                    assistant_text: "done".to_owned(),
                    status: TurnStatus::Done,
                    tool_calls: Vec::new(),
                    usage: None,
                    side_effects: Vec::new(),
                })
            }
        }

        let store = NeobotStore::open(":memory:").expect("store");
        let parent = store
            .create_conversation("group", "parent", &[])
            .expect("parent convo");
        let dir = crate::nt_testutil::temp_dir("fork-child-thread");
        let _ = std::fs::remove_dir_all(&dir);
        let cfg = NeobotConfig {
            data_dir: dir.clone(),
            workspace_dir: dir.join("workspace"),
            policy_mode: PolicyMode::Enforce,
            human_has_control: false,
            max_steps: 1,
            engine: EngineKind::Echo,
            computer_allow: Vec::new(),
            computer_hosts: Vec::new(),
            extra_deny: Vec::new(),
            write_budget: default_write_budget(),
            dsh_api_url: String::new(),
            trade_api_url: String::new(),
            ui_mode: UIMode::default(),
        };
        let history = vec![item(TranscriptRole::User, "parent")];
        let outcome = run_fork(
            &store,
            &cfg,
            &Done,
            Some(&parent),
            &history,
            "child",
            "fork",
        )
        .expect("first fork");
        assert_ne!(outcome.child_convo_id, parent);
        let child = store
            .get_conversation(&outcome.child_convo_id)
            .expect("get child")
            .expect("child row");
        assert_eq!(child.parent_id.as_deref(), Some(parent.as_str()));
        assert!(child.title.contains(FORK_MARKER));
        assert!(conversation_is_fork_child(&store, &outcome.child_convo_id).expect("check"));

        let err = run_fork(
            &store,
            &cfg,
            &Done,
            Some(&outcome.child_convo_id),
            &history,
            "grandchild",
            "fork",
        )
        .expect_err("grandchild fork must be refused");
        assert!(err.to_string().contains("recursion"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn child_task_title_keeps_marker_for_task_ledger_fallback() {
        assert!(fork_child_task_title("work").contains(FORK_MARKER));
        let long = "x".repeat(200);
        let title = fork_child_title(&long);
        assert!(title.contains(FORK_MARKER));
        assert!(title.chars().count() <= 80);
    }

    #[test]
    fn task_ledger_fallback_restores_reply_without_faking_user_prompt() {
        use crate::nt_types::{AgentTask, TaskStatus};

        let store = NeobotStore::open(":memory:").expect("store");
        let convo = store
            .create_conversation("group", "parent", &[])
            .expect("convo");
        let task = AgentTask {
            id: "task-1".to_owned(),
            title: "parent task".to_owned(),
            status: TaskStatus::Done,
            created_at: "2026-10-24T00:00:00Z".to_owned(),
            updated_at: "2026-10-24T00:00:01Z".to_owned(),
            claimed_by: None,
            claimed_at: None,
            visibility: "normal".to_owned(),
            lease_id: None,
            lease_until: None,
            attempts: 1,
            error: None,
            conversation_id: Some(convo.clone()),
        };
        store.save_task(&task).expect("task");
        store
            .add_step("task-1", 0, "reply", true, "final answer")
            .expect("step");
        let history = history_from_task_ledger(&store, &convo, 20).expect("history");
        assert_eq!(history.len(), 2);
        assert!(history[0].content.contains("原始 user 文本未持久化"));
        assert_eq!(history[1].content, "final answer");
        assert!(history.iter().all(|i| i.tool_calls.is_empty()));
    }
}

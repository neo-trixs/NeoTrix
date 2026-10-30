//! `nt_stuck_detect` — 会话级空转检测（转录层 + 步骤层）。
//!
//! # 补的是什么缺口（实测，不是推理）
//!
//! `nt_cockpit` 的 `stall` 只由**已落账的计数**推出：审批连击、任务重试、
//! 转录修剪、配额熔断。它读不到「同一件事被原样做了很多遍」——而那正是
//! 本地小模型与弱工具链最常见的失败形态：模型反复发同一条消息，或反复
//! 用同一组参数撞击同一个错误。计数看不出区别（每次都是「正常一跳」）。
//!
//! # 外部来源（只取机制，不搬代码）
//!
//! OpenHands `software-agent-sdk` 的 `conversation/stuck_detector.py`（MIT）
//! 给出五类模式与默认阈值：
//!
//! | OpenHands 场景 | 默认阈值 | 本模块对应 |
//! |---|---|---|
//! | 1 重复的 action-observation | `action_observation = 4` | [`StuckPattern::ActionObservation`] |
//! | 2 重复的 action-error | `action_error = 3`（判据是「超过」，即 4 次） | [`StuckPattern::ActionError`] |
//! | 3 代理自言自语 | `monologue = 3` | [`StuckPattern::Monologue`] |
//! | 4 action-observation 交替 | `alternating_pattern = 6` | [`StuckPattern::Alternating`] |
//! | 5 上下文窗口错误循环 | 上游自己标了 TODO（`return False`） | 不照搬：本仓用 `nt_cockpit` 已落账的转录修剪 / 工具输出降级计数 |
//!
//! 扫描窗口同样取上游的 20 条事件上限，理由不是「抄数字」，而是：判定
//! 需要「4 次重复 × 2 条事件 + 用户消息缓冲」，20 是上游按这个下界定的，
//! 我们的步骤行也按同一量级取窗口。
//!
//! # 与我们数据形态的差异（诚实边界）
//!
//! OpenHands 的 action 带完整的工具参数，所以它能判「同一动作」。本仓的
//! `steps` 表只存 `tool` 与 `output`（参数未落库）⇒ 用 **工具名 + 输出**
//! 作为「同一动作」的代理。这会更保守（同名工具不同参数但输出恰好相同
//! 才会误报），也不会漏掉「同一错误重复撞」这一主要形态。
//! 输出比较用**精确相等**：错误文本里带 id/时间戳的近重复**不会**被判定，
//! 这是刻意选择（宁可漏报，也不把正常重试判成空转）。
//!
//! 上游按「响应」计一次尝试（并行调用算一次，见其 `llm_response_id` 折叠），
//! 本模块按 `steps.n`（第几跳）折叠：同一跳里的多个调用合成一条记录，
//! 同一跳内工具名/输出/成败不一致就**不参与**重复判定（不是同一动作）。
//!
//! # 诚实边界
//!
//! - 纯函数，无 I/O、无状态：读什么由调用方决定。
//! - 只报「看见的模式」，不推断原因、不改状态、不阻断。
//! - 空结果 = 没发现，**不等于**保证没有。

#![forbid(unsafe_code)]

use crate::nt_store::{ChatMessage, StepRow};

/// 扫描窗口（事件/行数上限）。与上游 `MAX_EVENTS_TO_SCAN_FOR_STUCK_DETECTION` 同量级。
pub const SCAN_WINDOW: usize = 20;
/// 同一组 action-observation 连续重复到这个次数即判空转（上游默认 4）。
pub const ACTION_OBSERVATION_AT: usize = 4;
/// 同一组 action-error 连续重复**超过**这个次数即判空转（上游默认 3 ⇒ 第 4 次触发）。
pub const ACTION_ERROR_AT: usize = 3;
/// 连续代理消息达到这个条数即判自言自语（上游默认 3）。
pub const MONOLOGUE_AT: usize = 3;
/// 交替模式需要的步数（上游默认 6）。
pub const ALTERNATING_AT: usize = 6;

/// 命中的模式种类（闭合枚举；调用方按种类分派，不解析文本）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StuckPattern {
    /// 同一组动作与观察连续重复。
    ActionObservation,
    /// 同一组动作与错误连续重复。
    ActionError,
    /// 连续多条代理消息，中间没有用户消息。
    Monologue,
    /// 两组动作与观察交替出现（A,B,A,B,...）。
    Alternating,
}

impl StuckPattern {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::ActionObservation => "action_observation",
            Self::ActionError => "action_error",
            Self::Monologue => "monologue",
            Self::Alternating => "alternating",
        }
    }
}

/// 一条空转信号。`detail` 是给人看的一句话（含判据数字，便于复核）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StuckSignal {
    pub pattern: StuckPattern,
    pub detail: String,
}

/// 把 `steps` 按跳（`n`）折成「模型看到的第几组结果」。
///
/// 同一跳内工具名、成败、输出三者全一致才 `uniform = true`；
/// 否则这跳不参与重复判定（并行调用了不同工具，不能算「同一动作」）。
struct Attempt<'a> {
    n: i64,
    uniform: bool,
    tool: &'a str,
    ok: bool,
    output: &'a str,
}

fn attempts(steps: &[StepRow]) -> Vec<Attempt<'_>> {
    let mut out: Vec<Attempt<'_>> = Vec::new();
    for step in steps {
        match out.last_mut() {
            Some(last) if last.n == step.n => {
                if last.tool != step.tool || last.ok != step.ok || last.output != step.output {
                    last.uniform = false;
                }
            }
            _ => out.push(Attempt {
                n: step.n,
                uniform: true,
                tool: &step.tool,
                ok: step.ok,
                output: &step.output,
            }),
        }
    }
    out
}

/// 只留扫描窗口内的尾段。
fn tail<T>(items: &[T]) -> &[T] {
    let start = items.len().saturating_sub(SCAN_WINDOW);
    items.get(start..).unwrap_or(&[])
}

/// 从某个起点起是否全部满足条件（用于「最近 k 个都一样」）。
fn all_same(last: &[Attempt<'_>], count: usize) -> bool {
    if last.len() < count {
        return false;
    }
    let window = match last.get(last.len() - count..) {
        Some(w) => w,
        None => return false,
    };
    let Some(head) = window.first() else {
        return false;
    };
    window.iter().all(|attempt| {
        attempt.uniform
            && attempt.ok == head.ok
            && attempt.tool == head.tool
            && attempt.output == head.output
    })
}

/// 步骤层检测：action-observation / action-error / alternating。
///
/// 输入是**单个任务**的步骤（`NeobotStore::list_steps` 的原样输出），
/// 顺序按写入序；内部只取尾段 [`SCAN_WINDOW`] 行。
pub fn detect_steps(steps: &[StepRow]) -> Vec<StuckSignal> {
    let folded = attempts(tail(steps));
    let mut out = Vec::new();

    // 场景 1：同一动作 + 同一观察（成功）连续 ACTION_OBSERVATION_AT 次。
    if all_same(&folded, ACTION_OBSERVATION_AT) {
        if let Some(last) = folded.last() {
            if last.ok {
                out.push(StuckSignal {
                    pattern: StuckPattern::ActionObservation,
                    detail: format!(
                        "空转：工具 {} 连续 {} 次返回同一结果，模型没有新进展",
                        last.tool, ACTION_OBSERVATION_AT
                    ),
                });
            }
        }
    }

    // 场景 2：同一动作 + 同一错误，连续**超过** ACTION_ERROR_AT 次。
    // 上游判据是 `streak > threshold`，即第 4 次才触发（前 3 次还能算纠正尝试）。
    // 连击在**第一个不同的错误**处断开（同上游 `_action_error_streak`）：
    // 「连续失败」不等于「撞同一堵墙」。
    let error_streak = match folded.last() {
        Some(head) if head.uniform && !head.ok => folded
            .iter()
            .rev()
            .take_while(|attempt| {
                attempt.uniform
                    && !attempt.ok
                    && attempt.tool == head.tool
                    && attempt.output == head.output
            })
            .count(),
        _ => 0,
    };
    if error_streak > ACTION_ERROR_AT {
        if let Some(head) = folded.last() {
            out.push(StuckSignal {
                pattern: StuckPattern::ActionError,
                detail: format!(
                    "空转：工具 {} 连续 {error_streak} 次撞同一错误，参数没有变",
                    head.tool
                ),
            });
        }
    }

    // 场景 4：两组动作与观察交替（A,B,A,B,...），需要 ALTERNATING_AT 个连续步。
    if folded.len() >= ALTERNATING_AT {
        let window = match folded.get(folded.len() - ALTERNATING_AT..) {
            Some(w) => w,
            None => return out,
        };
        let uniform = window.iter().all(|attempt| attempt.uniform);
        let alternating = uniform
            && window
                .windows(3)
                .all(|pair| pair[0].tool == pair[2].tool && pair[0].output == pair[2].output);
        if alternating {
            out.push(StuckSignal {
                pattern: StuckPattern::Alternating,
                detail: format!(
                    "空转：{} 步在两组动作之间来回交替，没有收敛",
                    ALTERNATING_AT
                ),
            });
        }
    }

    out
}

/// 转录层检测：代理自言自语。
///
/// 只看「最后一条用户消息之后」的尾段。压缩摘要行（`compaction_head_seq`
/// 有值）按上游做法**跳过**：它是系统插入的，不算代理在说话，也不打断统计。
pub fn detect_messages(messages: &[ChatMessage]) -> Vec<StuckSignal> {
    let window = tail(messages);
    let mut run = 0usize;
    for message in window.iter().rev() {
        if message.compaction_head_seq.is_some() {
            continue;
        }
        match message.role.as_str() {
            "assistant" => run += 1,
            _ => break,
        }
    }
    if run < MONOLOGUE_AT {
        return Vec::new();
    }
    vec![StuckSignal {
        pattern: StuckPattern::Monologue,
        detail: format!("空转：连续 {run} 条代理消息没有用户插话（阈值 {MONOLOGUE_AT}）"),
    }]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn msg(role: &str, text: &str) -> ChatMessage {
        ChatMessage {
            id: format!("m-{text}"),
            convo_id: "c".to_owned(),
            role: role.to_owned(),
            text: text.to_owned(),
            created_at: "2026-10-30T00:00:00Z".to_owned(),
            seq: 1,
            compaction_head_seq: None,
        }
    }

    fn step(n: i64, tool: &str, ok: bool, output: &str) -> StepRow {
        StepRow {
            id: n + 1,
            n,
            tool: tool.to_owned(),
            ok,
            output: output.to_owned(),
            tool_call_id: None,
        }
    }

    #[test]
    fn monologue_needs_three_assistant_rows() {
        let two = vec![
            msg("user", "go"),
            msg("assistant", "a"),
            msg("assistant", "b"),
        ];
        assert!(detect_messages(&two).is_empty());

        let three = vec![
            msg("user", "go"),
            msg("assistant", "a"),
            msg("assistant", "b"),
            msg("assistant", "c"),
        ];
        let out = detect_messages(&three);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].pattern, StuckPattern::Monologue);
        assert!(out[0].detail.contains('3'));
    }

    #[test]
    fn user_message_breaks_monologue() {
        let msgs = vec![
            msg("assistant", "a"),
            msg("assistant", "b"),
            msg("user", "stop"),
            msg("assistant", "c"),
        ];
        assert!(detect_messages(&msgs).is_empty());
    }

    #[test]
    fn compaction_row_neither_counts_nor_breaks() {
        let mut summary = msg("assistant", "summary");
        summary.compaction_head_seq = Some(7);
        let msgs = vec![
            msg("assistant", "a"),
            summary,
            msg("assistant", "b"),
            msg("assistant", "c"),
        ];
        let out = detect_messages(&msgs);
        assert_eq!(out.len(), 1, "3 条真实代理消息应命中");
    }

    #[test]
    fn repeated_successful_step_is_action_observation() {
        let steps: Vec<StepRow> = (0..4).map(|n| step(n, "bash", true, "ok")).collect();
        let out = detect_steps(&steps);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].pattern, StuckPattern::ActionObservation);
    }

    #[test]
    fn three_repeats_is_below_action_observation() {
        let steps: Vec<StepRow> = (0..3).map(|n| step(n, "bash", true, "ok")).collect();
        assert!(detect_steps(&steps).is_empty());
    }

    #[test]
    fn differing_output_is_not_a_loop() {
        let steps: Vec<StepRow> = (0..4)
            .map(|n| step(n, "bash", true, &format!("line {n}")))
            .collect();
        assert!(detect_steps(&steps).is_empty());
    }

    #[test]
    fn action_error_triggers_on_the_fourth_repeat() {
        let three: Vec<StepRow> = (0..3)
            .map(|n| step(n, "edit", false, "permission denied"))
            .collect();
        assert!(
            detect_steps(&three).is_empty(),
            "第 3 次还在纠正尝试范围内（上游判据是超过阈值）"
        );

        let four: Vec<StepRow> = (0..4)
            .map(|n| step(n, "edit", false, "permission denied"))
            .collect();
        let out = detect_steps(&four);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].pattern, StuckPattern::ActionError);
    }

    #[test]
    fn different_errors_are_not_action_error_loop() {
        let steps: Vec<StepRow> = (0..5)
            .map(|n| step(n, "edit", false, &format!("error {n}")))
            .collect();
        assert!(detect_steps(&steps).is_empty());
    }

    #[test]
    fn parallel_calls_in_one_jump_fold_into_one_attempt() {
        // 同一跳 n=0 调了两个不同工具 ⇒ 不 uniform ⇒ 不参与「同一动作」判定。
        let steps = vec![
            step(0, "bash", true, "ok"),
            step(0, "read", true, "ok"),
            step(1, "bash", true, "ok"),
            step(2, "bash", true, "ok"),
            step(3, "bash", true, "ok"),
        ];
        assert!(detect_steps(&steps).is_empty());
    }

    #[test]
    fn uniform_parallel_calls_count_once() {
        // 同一跳里工具/输出/成败全同 ⇒ 折成一次尝试，4 跳才算重复。
        let mut steps = Vec::new();
        for n in 0..4 {
            steps.push(step(n, "bash", true, "ok"));
            steps.push(step(n, "bash", true, "ok"));
        }
        let out = detect_steps(&steps);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].pattern, StuckPattern::ActionObservation);
    }

    #[test]
    fn alternating_pattern_is_detected() {
        let pattern = [
            ("read", "file a"),
            ("edit", "wrote a"),
            ("read", "file a"),
            ("edit", "wrote a"),
            ("read", "file a"),
            ("edit", "wrote a"),
        ];
        let steps: Vec<StepRow> = pattern
            .iter()
            .enumerate()
            .map(|(n, (tool, out))| step(n as i64, tool, true, out))
            .collect();
        let out = detect_steps(&steps);
        assert_eq!(out.len(), 1);
        assert_eq!(out[0].pattern, StuckPattern::Alternating);
    }

    #[test]
    fn shorter_alternation_is_not_reported() {
        let pattern = [
            ("read", "file a"),
            ("edit", "wrote a"),
            ("read", "file a"),
            ("edit", "wrote a"),
        ];
        let steps: Vec<StepRow> = pattern
            .iter()
            .enumerate()
            .map(|(n, (tool, out))| step(n as i64, tool, true, out))
            .collect();
        assert!(detect_steps(&steps).is_empty());
    }

    #[test]
    fn scan_window_ignores_ancient_repeats() {
        // 前面 30 跳各不相同，最后 4 跳是同一错误 ⇒ 尾窗内命中；
        // 反过来，把重复放在最前面（40 行以前）就不该命中。
        let mut steps: Vec<StepRow> = (0..30)
            .map(|n| step(n, "bash", false, &format!("old error {n}")))
            .collect();
        steps.extend((30..34).map(|n| step(n, "edit", false, "boom")));
        let out = detect_steps(&steps);
        assert!(out.iter().any(|s| s.pattern == StuckPattern::ActionError));

        let mut old: Vec<StepRow> = (0..4).map(|n| step(n, "edit", false, "boom")).collect();
        old.extend((4..30).map(|n| step(n, "bash", true, &format!("progress {n}"))));
        let out = detect_steps(&old);
        assert!(out.is_empty());
    }

    #[test]
    fn empty_input_is_silent() {
        assert!(detect_steps(&[]).is_empty());
        assert!(detect_messages(&[]).is_empty());
    }
}

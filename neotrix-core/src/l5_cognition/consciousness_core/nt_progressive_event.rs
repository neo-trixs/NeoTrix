//! 渐进式体验事件契约（P1-9 · 低延迟 05「事件网格与渐进式用户体感」）
//!
//! ## 为什么是"契约"而不是"SSE 实现"
//!
//! 传输层（SSE / AG-UI）已有实现且正由他窗改动（`nt_http_engine.rs` 的 token 级
//! `on_delta` stream）。本文件只定义**与传输解耦的事件词汇表**：
//! 上层产出 `ProgressiveEvent`，任何传输（SSE / WebSocket / stdout）都能直接映射。
//! ⛔ 不碰 `nt_http_engine.rs`（他窗 WIP，且那是 token 流 ≠ 任务事件）。
//!
//! ## 三类事件（渐进式披露的三级台阶）
//!
//! | 事件 | 语义 | 对应"空白死等"的解法 |
//! |---|---|---|
//! | `StepStart` | 一个协作步骤开始 | 看板立刻有格子 |
//! | `PlanUpdated` | 计划/编排被修订 | 用户看到路线在调整 |
//! | `ToolCall` | 工具调用发生（含成败） | 长耗时工具可见，非卡死 |
//!
//! ## 不做流式 JSON 解析（P-2 边界）
//!
//! 「上游输出不必等完整 JSON 闭合」需要**增量解析器**，属传输层能力；
//! 本契约只要求调用方在字段就绪时发事件（**推送侧**语义），
//! 不假装实现拉取侧的 partial parsing。

use serde::{Deserialize, Serialize};

/// 步骤状态（看板格子配色依据）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StepState {
    /// 已开始，未结束。
    Running,
    /// 正常完成。
    Done,
    /// 失败（须在 UI 上区别于 Done，否则用户以为成功了）。
    Failed,
}

/// 渐进式事件（与传输解耦；`data` 用 serde_json::Value 便于各层自定义载荷）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ProgressiveEvent {
    /// 协作步骤开始。`step_id` 须在一次任务内唯一（看板定位用）。
    StepStart {
        step_id: String,
        /// 展示用标题（人类可读，一行）。
        title: String,
        /// 预计后续步骤总数（用于进度条；未知则 None）。
        total_steps: Option<u32>,
    },
    /// 计划被修订（重规划/降级/回退）。
    PlanUpdated {
        /// 本次计划的全量步骤列表（前端整体替换，不做增量 diff）。
        steps: Vec<String>,
        /// 修订原因（便于用户理解为何路线变了）。
        reason: String,
    },
    /// 工具调用发生。**成败必须如实标注**——伪装进行中是最伤信任的假信号。
    ToolCall {
        tool: String,
        /// 人类可读的参数摘要（⛔ 不放密钥/凭证；调用方负责脱敏）。
        summary: String,
        state: StepState,
        /// 实际耗时（毫秒；完成或失败时填）。
        duration_ms: Option<u64>,
    },
}

impl ProgressiveEvent {
    /// SSE `event:` 字段名（前端按名订阅，避免解析 payload 判类型）。
    pub fn sse_event_name(&self) -> &'static str {
        match self {
            Self::StepStart { .. } => "step_start",
            Self::PlanUpdated { .. } => "plan_updated",
            Self::ToolCall { .. } => "tool_call",
        }
    }

    /// 序列化为单条 SSE 帧（`event:` + `data:` 两行 + 空行结尾）。
    ///
    /// ⛔ data 内若含换行须先转义——SSE 以行分隔帧，裸换行会截断帧。
    /// 故此处统一用 serde_json 单行序列化（JSON 字符串内换行已被转义）。
    pub fn to_sse_frame(&self) -> String {
        let data = serde_json::to_string(self).unwrap_or_else(|_| "{\"type\":\"malformed\"}".to_string());
        format!("event: {}\ndata: {}\n\n", self.sse_event_name(), data.replace('\n', " "))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn event_names_are_stable_wire_contract() {
        // 这些字符串是对外契约，改名 = 前端订阅断裂 ⇒ 用测试钉住。
        assert_eq!(
            ProgressiveEvent::StepStart { step_id: "s".into(), title: "t".into(), total_steps: None }
                .sse_event_name(),
            "step_start"
        );
        assert_eq!(
            ProgressiveEvent::PlanUpdated { steps: vec![], reason: "r".into() }.sse_event_name(),
            "plan_updated"
        );
        assert_eq!(
            ProgressiveEvent::ToolCall {
                tool: "bash".into(), summary: "ls".into(),
                state: StepState::Running, duration_ms: None,
            }
            .sse_event_name(),
            "tool_call"
        );
    }

    #[test]
    fn sse_frame_is_single_line_and_well_formed() {
        let ev = ProgressiveEvent::ToolCall {
            tool: "bash".into(),
            // 故意含换行：裸换行会截断 SSE 帧，必须被压平。
            summary: "line1\nline2".into(),
            state: StepState::Failed,
            duration_ms: Some(12),
        };
        let frame = ev.to_sse_frame();
        assert!(frame.starts_with("event: tool_call\ndata: "), "{frame}");
        assert!(frame.ends_with("\n\n"), "帧须以空行结尾：{frame:?}");
        // data 行不得含裸换行（否则 SSE 解析器提前断帧）
        let data_line = frame.lines().find(|l| l.starts_with("data: ")).unwrap();
        assert!(!data_line.contains('\n'));
        // 载荷可反解回原事件（往返无损）
        let back: ProgressiveEvent = serde_json::from_str(&data_line["data: ".len()..]).unwrap();
        match back {
            ProgressiveEvent::ToolCall { summary, state, .. } => {
                assert_eq!(summary, "line1\nline2");
                assert_eq!(state, StepState::Failed);
            }
            other => panic!("类型标签丢失：{other:?}"),
        }
    }

    #[test]
    fn failed_is_distinguishable_from_done() {
        // 防"失败伪装成完成"——最伤用户信任的假信号。
        let done = ProgressiveEvent::ToolCall {
            tool: "t".into(), summary: String::new(),
            state: StepState::Done, duration_ms: Some(1),
        };
        let failed = ProgressiveEvent::ToolCall {
            tool: "t".into(), summary: String::new(),
            state: StepState::Failed, duration_ms: Some(1),
        };
        assert_ne!(done.to_sse_frame(), failed.to_sse_frame());
    }
}
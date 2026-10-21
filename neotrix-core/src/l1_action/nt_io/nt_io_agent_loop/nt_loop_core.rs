//! NT-IO AgentLoop core — 主循环（纯搬移，行为零变更；2026-10-21 起审批门槛升级为回合级屏障）。
//!
//! 内容：`turn`（非流式）+ `turn_stream`（流式）+
//! `turn_stream_with_approval`（带审批门槛流式）三长函数。

use serde_json::Value;

use super::nt_loop_types::{AgentLoop, ToolInvocation};
use crate::l0_substrate::nt_core_traits::ToolOutput;
use crate::l1_action::nt_io::nt_ephemeral_workspace::EphemeralWorkspace;
use crate::l1_action::nt_io::nt_io_provider::types::{FinishReason, LlmError, Message, Role, ToolCallInfo};
use crate::l1_action::nt_action_facade::{LayerStack, PendingAction};

/// 回合级审批屏障：同回合内出现一次审批被拒后，后续兄弟 tool 用的占位说明。
///
/// 语义：提议不是裁决，interrupt 是屏障。审批被拒后，同一回合剩余的兄弟 tool
/// 一律不执行，也不再触发审批交互（不连续打扰用户）；但每个被跳过的 tool 仍要
/// 回一条 Tool 消息，否则下一次请求缺 tool_call 配对会被上游拒收。
const APPROVAL_BARRIER_SKIP_MESSAGE: &str =
    "同回合已有审批被拒绝 ⇒ 屏障生效，本工具未执行；请先解决审批问题";

impl AgentLoop {
    /// 执行一轮对话：用户输入 → (可能的多次工具调用) → 最终回答。
    ///
    /// 3b/3c 接线（PLAN-CROSS-NODE-EVOLUTION §3b/§3c，2026-10-17）：
    /// 进入前建每 turn 临时工作区 + 注入跨会话邮箱入站消息；
    /// 结束时按成败 commit/discard 工作区。循环体见 [`turn_inner`]（行为零变更）。
    pub async fn turn(&mut self, user_input: &str) -> Result<String, LlmError> {
        self.begin_turn();
        let result = self.turn_inner(user_input).await;
        self.finish_turn_workspace(result.is_ok());
        result
    }

    /// turn 进入（3b/3c）：新临时工作区 + 邮箱入站消息注入（先于本轮用户输入）。
    fn begin_turn(&mut self) {
        self.turn_seq += 1;
        let id = format!("turn-{}", self.turn_seq);
        let stack = LayerStack::new("main");
        self.workspace = Some(EphemeralWorkspace::new(&id, stack, "main"));
        if let Some(mailbox) = self.session_mailbox.as_mut() {
            let inbox = mailbox.drain_for(&self.canary_session);
            for m in inbox {
                let text = format!("[session-bridge] 来自会话 {} 的消息: {}", m.from, m.content);
                self.messages.push(Message::new(Role::User, &text));
            }
        }
    }

    /// turn 收束（3b）：成功 ⇒ commit（immutable Commit），失败 ⇒ discard（不持久化）。
    fn finish_turn_workspace(&mut self, ok: bool) {
        let Some(mut ws) = self.workspace.take() else {
            return;
        };
        if ok {
            ws.commit(&format!("turn-{}", self.turn_seq));
        } else {
            ws.discard();
        }
        self.last_workspace = Some(ws);
    }

    async fn turn_inner(&mut self, user_input: &str) -> Result<String, LlmError> {
        let user_input = if let Some(stage) = &self.multimodal {
            // 多模态→文本降维 (pi-deepseek-vision 模式): 目标模型保持 text-only。
            // 意图感知 (agent-vision-toolkit 吸收): 把当前任务意图传给视觉层。
            stage.transform_input_with_intent(user_input, &self.task_intent())
        } else {
            user_input.to_string()
        };
        self.messages.push(Message::new(Role::User, &user_input));
        // P1-B2: 高水位先摘要压缩 (救语义), 再驱逐 (兜底)。
        self.maybe_compact_context().await;
        self.trim_history();

        for _round in 0..self.max_tool_rounds {
            let request = self.build_request();
            let response = self.backend.complete(&request).await?;
            self.last_usage = Some(response.usage);

            match response.finish_reason {
                FinishReason::Tool => {
                    if let Some(calls) = response.tool_calls {
                        if calls.is_empty() {
                            // 模型声明需要工具但没给出调用 → 视为停止，避免死循环。
                            return self.emit_final(&response.content);
                        }
                        // 记录 assistant 的 tool_calls，供 API 语义配对。
                        let assistant_calls: Vec<ToolCallInfo> = calls.clone();
                        let _ = self.execute_tools(&assistant_calls).await;
                        continue;
                    }
                    // finish=Tool 但无 tool_calls → 直接返回已有文本。
                    return self.emit_final(&response.content);
                }
                _ => {
                    return self.emit_final(&response.content);
                }
            }
        }

        // 达到工具轮数上限 — 返回当前上下文摘要作为兜底。
        Err(LlmError::Server(
            "AgentLoop: max_tool_rounds exceeded".to_string(),
        ))
    }

    /// 流式对话轮：与 [`turn`] 相同决策循环，但 LLM 响应经 `stream_complete`
    /// 逐 chunk 推送。`on_token` 返回 `false` 可取消当前生成；
    /// `on_tool` 在每次工具执行后回调（携带调用信息与结果）。
    ///
    /// 3b/3c 接线与 [`turn`] 同：每 turn 一个临时工作区 + 邮箱入站 drain。
    pub async fn turn_stream<F, G>(
        &mut self,
        user_input: &str,
        on_token: F,
        on_tool: G,
    ) -> Result<String, LlmError>
    where
        F: FnMut(&str) -> bool + Send + Sync,
        G: FnMut(&ToolCallInfo, &ToolOutput) + Send + Sync,
    {
        self.begin_turn();
        let result = self.turn_stream_inner(user_input, on_token, on_tool).await;
        self.finish_turn_workspace(result.is_ok());
        result
    }

    async fn turn_stream_inner<F, G>(
        &mut self,
        user_input: &str,
        mut on_token: F,
        mut on_tool: G,
    ) -> Result<String, LlmError>
    where
        F: FnMut(&str) -> bool + Send + Sync,
        G: FnMut(&ToolCallInfo, &ToolOutput) + Send + Sync,
    {
        self.messages.push(Message::new(Role::User, user_input));
        // P1-B2: 高水位先摘要压缩 (救语义), 再驱逐 (兜底)。
        self.maybe_compact_context().await;
        self.trim_history();

        let mut cancelled = false;
        for _round in 0..self.max_tool_rounds {
            let request = self.build_request();
            let mut rx = self.backend.stream_complete(&request).await?;

            let mut response_content = String::new();
            let mut response_tool_calls: Vec<ToolCallInfo> = Vec::new();
            let mut response_finish = FinishReason::Stop;

            while let Some(chunk) = rx.recv().await {
                match chunk {
                    Ok(resp) => {
                        if !resp.content.is_empty() {
                            response_content.push_str(&resp.content);
                            if !on_token(&resp.content) {
                                cancelled = true;
                                break;
                            }
                        }
                        if let Some(calls) = resp.tool_calls {
                            response_tool_calls.extend(calls);
                        }
                        response_finish = resp.finish_reason;
                        self.last_usage = Some(resp.usage);
                    }
                    Err(e) => {
                        // 单 chunk 失败：返回已累积文本 + 错误。
                        let text = response_content.clone();
                        if !text.is_empty() {
                            self.messages.push(Message::new(Role::Assistant, &text));
                            self.trim_history();
                        }
                        return Err(e);
                    }
                }
            }
            if cancelled {
                // 用户取消：保留已累积内容作为最终回答。
                let text = response_content.clone();
                self.messages.push(Message::new(Role::Assistant, &text));
                self.trim_history();
                return Ok(text);
            }

            match response_finish {
                FinishReason::Tool => {
                    if response_tool_calls.is_empty() {
                        let text = response_content.clone();
                        self.messages.push(Message::new(Role::Assistant, &text));
                        self.trim_history();
                        return Ok(text);
                    }
                    // 回填 assistant tool_calls + 执行工具（复用非流式执行，回填 Tool 消息）。
                    let assistant_calls = response_tool_calls.clone();
                    self.messages
                        .push(Message::assistant_with_calls("", assistant_calls));
                    for call in &response_tool_calls {
                        let args: Value =
                            serde_json::from_str(&call.arguments).unwrap_or(Value::Null);
                        let result = self.call_tool(&call.name, &args);
                        if let Ok(output) = &result {
                            on_tool(call, output);
                        }
                        let content = match &result {
                            Ok(ToolOutput { success, content }) => {
                                if *success {
                                    content.clone()
                                } else {
                                    format!("TOOL_ERROR: {}", content)
                                }
                            }
                            Err(e) => format!("TOOL_ERROR: {}", e),
                        };
                        // 3b: 文件类工具成功 ⇒ 记入本 turn 工作区。
                        let tool_ok = matches!(&result, Ok(ToolOutput { success: true, .. }));
                        self.record_workspace_mutation(&call.name, &args, tool_ok);
                        let invocation = ToolInvocation {
                            name: call.name.clone(),
                            arguments: call.arguments.clone(),
                            success: result.is_ok(),
                            output: content.clone(),
                        };
                        if let Some(h) = &self.tool_hook {
                            h(&invocation);
                        }
                        self.tool_log.push(invocation);
                        let history_content = self.trim_tool_output(&content);
                        self.messages.push(Message::tool(&call.id, &history_content));
                    }
                    self.trim_history();
                    continue;
                }
                _ => {
                    let text = response_content.clone();
                    self.messages.push(Message::new(Role::Assistant, &text));
                    self.trim_history();
                    return Ok(text);
                }
            }
        }

        Err(LlmError::Server(
            "AgentLoop: max_tool_rounds exceeded".to_string(),
        ))
    }

    /// 流式对话轮（带审批门槛版本，P0 权限审批接线）。
    ///
    /// 与 [`turn_stream`] 相同的决策循环，额外支持：
    ///   - `on_tool_start`：工具执行前回调 `(name, args)`，返回 `false` 取消本轮生成；
    ///   - `on_tool`：工具执行后回调 `(name, args, result, duration_ms, success)`，
    ///     返回 `false` 取消本轮生成（参考 nt_io_neocodex.rs `react_loop_stream` 签名）；
    ///   - `on_approval`：审批回调。`Some(cb)` 时启用审批门槛：每个工具执行前经
    ///     `crate::l1_action::nt_action_facade::nt_approval::global_approval()` 检查，`require_approval` 为 true 则
    ///     提交 `PendingAction` 并调用 `cb(&PendingAction)` 等待决策（true=approve,
    ///     false=deny）。deny 时工具被跳过，模型收到明确的 "需审批" 错误。
    ///     `None` 时同样启用门槛，但无回调可问 → 需审批的工具一律跳过（返回 "需审批" 错误）。
    ///     回合级屏障（R1）：同一回合内一旦出现一次 deny，该回合剩余的兄弟工具
    ///     一律不执行、也不再触发审批交互（只回一条占位 Tool 消息保持 API 配对）。
    ///
    /// 向后兼容：旧入口 [`turn_stream`] 保持原签名且**不**启用审批门槛（无 on_approval
    /// 时保持现状），本方法供需要审批交互的调用方（如 TUI）使用。
    /// 3b/3c 接线与 [`turn`] 同：每 turn 一个临时工作区 + 邮箱入站 drain。
    pub async fn turn_stream_with_approval<F, G, H>(
        &mut self,
        user_input: &str,
        on_token: F,
        on_tool_start: G,
        on_tool: H,
        on_approval: Option<Box<dyn Fn(&PendingAction) -> bool + Send>>,
    ) -> Result<String, LlmError>
    where
        F: FnMut(&str) -> bool + Send + Sync,
        G: FnMut(&str, &str) -> bool + Send + Sync,
        H: FnMut(&str, &str, &str, u64, bool) -> bool + Send + Sync,
    {
        self.begin_turn();
        let result = self
            .turn_stream_with_approval_inner(user_input, on_token, on_tool_start, on_tool, on_approval)
            .await;
        self.finish_turn_workspace(result.is_ok());
        result
    }

    async fn turn_stream_with_approval_inner<F, G, H>(
        &mut self,
        user_input: &str,
        mut on_token: F,
        mut on_tool_start: G,
        mut on_tool: H,
        on_approval: Option<Box<dyn Fn(&PendingAction) -> bool + Send>>,
    ) -> Result<String, LlmError>
    where
        F: FnMut(&str) -> bool + Send + Sync,
        G: FnMut(&str, &str) -> bool + Send + Sync,
        H: FnMut(&str, &str, &str, u64, bool) -> bool + Send + Sync,
    {
        self.messages.push(Message::new(Role::User, user_input));
        // P1-B2: 高水位先摘要压缩 (救语义), 再驱逐 (兜底)。
        self.maybe_compact_context().await;
        self.trim_history();

        let mut cancelled = false;
        let mut last_response_content = String::new();
        for _round in 0..self.max_tool_rounds {
            let request = self.build_request();
            let mut rx = self.backend.stream_complete(&request).await?;

            let mut response_content = String::new();
            let mut response_tool_calls: Vec<ToolCallInfo> = Vec::new();
            let mut response_finish = FinishReason::Stop;

            while let Some(chunk) = rx.recv().await {
                match chunk {
                    Ok(resp) => {
                        if !resp.content.is_empty() {
                            response_content.push_str(&resp.content);
                            if !on_token(&resp.content) {
                                cancelled = true;
                                break;
                            }
                        }
                        if let Some(calls) = resp.tool_calls {
                            response_tool_calls.extend(calls);
                        }
                        response_finish = resp.finish_reason;
                        self.last_usage = Some(resp.usage);
                    }
                    Err(e) => {
                        // 单 chunk 失败：返回已累积文本 + 错误。
                        let text = response_content.clone();
                        if !text.is_empty() {
                            self.messages.push(Message::new(Role::Assistant, &text));
                            self.trim_history();
                        }
                        return Err(e);
                    }
                }
            }
            if cancelled {
                // 用户取消：保留已累积内容作为最终回答。
                let text = response_content.clone();
                self.messages.push(Message::new(Role::Assistant, &text));
                self.trim_history();
                return Ok(text);
            }
            last_response_content = response_content.clone();

            match response_finish {
                FinishReason::Tool => {
                    if response_tool_calls.is_empty() {
                        let text = response_content.clone();
                        self.messages.push(Message::new(Role::Assistant, &text));
                        self.trim_history();
                        return Ok(text);
                    }
                    // 回填 assistant tool_calls + 逐个执行工具（含审批门槛）。
                    let assistant_calls = response_tool_calls.clone();
                    self.messages
                        .push(Message::assistant_with_calls("", assistant_calls));
                    // 回合级审批屏障：本回合一旦出现一次审批被拒，后续兄弟 tool
                    // 一律不执行、也不再触发审批交互。每轮（每个 assistant 回合）
                    // 重新计数 —— 下一个回合是新的提议，新的提议要重新过审。
                    let mut approval_barrier = false;
                    for call in &response_tool_calls {
                        let args: Value =
                            serde_json::from_str(&call.arguments).unwrap_or(Value::Null);
                        let name = call.name.clone();
                        let args_str = call.arguments.clone();

                        // 屏障已生效：跳过本兄弟工具（不执行、不再审批），
                        // 但仍回一条 Tool 消息保持 API 配对，并留下失败态记录。
                        if approval_barrier {
                            let content = format!("TOOL_ERROR: {}", APPROVAL_BARRIER_SKIP_MESSAGE);
                            on_tool(&name, &args_str, &content, 0, false);
                            let invocation = ToolInvocation {
                                name: name.clone(),
                                arguments: args_str.clone(),
                                success: false,
                                output: content.clone(),
                            };
                            if let Some(h) = &self.tool_hook {
                                h(&invocation);
                            }
                            self.tool_log.push(invocation);
                            let history_content = self.trim_tool_output(&content);
                            // 协议序：Message::tool(tool_call_id, content)。
                            self.messages.push(Message::tool(&call.id, &history_content));
                            continue;
                        }

                        // P0 审批门槛：需审批且被拒绝 → 跳过工具，模型收到明确错误。
                        if let Err(approval_err) =
                            Self::check_tool_approval(&name, &args, on_approval.as_deref())
                        {
                            // 本回合审批被拒 ⇒ 屏障生效，后续兄弟 tool 不再执行。
                            approval_barrier = true;
                            let content = format!("TOOL_ERROR: {}", approval_err);
                            on_tool(&name, &args_str, &content, 0, false);
                            let invocation = ToolInvocation {
                                name: name.clone(),
                                arguments: args_str.clone(),
                                success: false,
                                output: content.clone(),
                            };
                            if let Some(h) = &self.tool_hook {
                                h(&invocation);
                            }
                            self.tool_log.push(invocation);
                            let history_content = self.trim_tool_output(&content);
                            self.messages.push(Message::tool(&call.id, &history_content));
                            continue;
                        }

                        if !on_tool_start(&name, &args_str) {
                            cancelled = true;
                            break;
                        }
                        let started = std::time::Instant::now();
                        let result = self.call_tool(&name, &args);
                        let duration_ms = started.elapsed().as_millis() as u64;
                        let (content, success) = match &result {
                            Ok(ToolOutput { success, content }) => (
                                if *success {
                                    content.clone()
                                } else {
                                    format!("TOOL_ERROR: {}", content)
                                },
                                *success,
                            ),
                            Err(e) => (format!("TOOL_ERROR: {}", e), false),
                        };
                        if !on_tool(&name, &args_str, &content, duration_ms, success) {
                            cancelled = true;
                            break;
                        }
                        // 3b: 文件类工具成功 ⇒ 记入本 turn 工作区。
                        self.record_workspace_mutation(&name, &args, success);
                        let invocation = ToolInvocation {
                            name: name.clone(),
                            arguments: args_str.clone(),
                            success,
                            output: content.clone(),
                        };
                        if let Some(h) = &self.tool_hook {
                            h(&invocation);
                        }
                        self.tool_log.push(invocation);
                        let history_content = self.trim_tool_output(&content);
                        self.messages.push(Message::tool(&call.id, &history_content));
                    }
                    self.trim_history();
                    if cancelled {
                        break;
                    }
                    continue;
                }
                _ => {
                    let text = response_content.clone();
                    self.messages.push(Message::new(Role::Assistant, &text));
                    self.trim_history();
                    return Ok(text);
                }
            }
        }

        if cancelled {
            // 工具回调取消：返回本轮已累积文本（通常为空，表示无文本回答）。
            let text = last_response_content.clone();
            self.messages.push(Message::new(Role::Assistant, &text));
            self.trim_history();
            return Ok(text);
        }

        Err(LlmError::Server(
            "AgentLoop: max_tool_rounds exceeded".to_string(),
        ))
    }
}

#[cfg(test)]
mod nt_loop_barrier_tests {
    //! 回合级审批屏障的单测（R1）。
    //!
    //! 场景：同一 assistant 回合给出两个 tool 调用 —— 第一个被审批拒绝，
    //! 第二个（兄弟）必须不执行、也不再触发审批交互，但仍要收到一条配对的
    //! Tool 消息（否则下一次请求缺 tool_call 配对会被上游拒收）。
    //!
    //! 判据设计：审批回调对第一个（git force push）拒绝、对第二个（calc）批准。
    //! 于是「第二个没执行」只能由**屏障**解释 —— 若屏障不存在，第二个会被批准
    //! 并真正执行（变异证据即由此而来）。
    //!
    //! 本模块自带 mock，不依赖 `nt_loop_tests.rs`（避免与别的窗口并行改同一文件）。

    use std::sync::{Arc, Mutex};

    use async_trait::async_trait;
    use serde_json::Value;
    use tokio::sync::mpsc;

    use super::AgentLoop;
    use crate::l0_substrate::nt_core_traits::{NativeTool, ToolOutput};
    use crate::l1_action::nt_action_facade::PendingAction;
    use crate::l1_action::nt_core_llm::DataTrust;
    use crate::l1_action::nt_io::nt_io_provider::types::{
        FinishReason, LlmError, LlmProvider, LlmRequest, LlmResponse, Message, Role, ToolCallInfo,
    };

    /// 记录自身执行次数的 mock 工具（屏障生效时执行次数必须保持 0）。
    struct RecordingTool {
        tool_id: &'static str,
        calls: Arc<Mutex<Vec<String>>>,
    }

    impl NativeTool for RecordingTool {
        fn id(&self) -> &str {
            self.tool_id
        }
        fn description(&self) -> &str {
            "barrier test tool"
        }
        fn input_schema(&self) -> Value {
            serde_json::json!({"type": "object"})
        }
        fn capability_tags(&self) -> Vec<&'static str> {
            vec!["test"]
        }
        fn execute(&self, args: &Value) -> Result<ToolOutput, String> {
            self.calls
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(args.to_string());
            Ok(ToolOutput {
                success: true,
                content: "executed".to_string(),
            })
        }
    }

    /// 按脚本逐轮返回响应的 mock provider。
    struct ScriptedBarrierLlm {
        script: Mutex<Vec<(FinishReason, Vec<ToolCallInfo>)>>,
    }

    fn barrier_call(name: &str, id: &str, args: &str) -> ToolCallInfo {
        ToolCallInfo {
            id: id.to_string(),
            name: name.to_string(),
            arguments: args.to_string(),
            call_type: Some("function".to_string()),
            function: Some(
                crate::l1_action::nt_io::nt_io_provider::types::ToolCallFunction {
                    name: name.to_string(),
                    arguments: args.to_string(),
                },
            ),
        }
    }

    #[async_trait]
    impl LlmProvider for ScriptedBarrierLlm {
        fn set_proxy(&mut self, _proxy_url: &str) {}

        fn data_trust(&self) -> DataTrust {
            DataTrust::Trusted
        }

        async fn complete_raw(&self, _request: &LlmRequest) -> Result<LlmResponse, LlmError> {
            let (finish, calls) = self
                .script
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(0);
            Ok(LlmResponse {
                content: "done".to_string(),
                model: "mock".to_string(),
                usage: Default::default(),
                finish_reason: finish,
                tool_calls: Some(calls),
                reasoning: None,
            })
        }

        async fn stream_complete_raw(
            &self,
            _request: &LlmRequest,
        ) -> Result<mpsc::Receiver<Result<LlmResponse, LlmError>>, LlmError> {
            let (finish, calls) = self
                .script
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(0);
            let (tx, rx) = mpsc::channel(4);
            let _ = tx.try_send(Ok(LlmResponse {
                content: "done".to_string(),
                model: "mock".to_string(),
                usage: Default::default(),
                finish_reason: finish,
                tool_calls: Some(calls),
                reasoning: None,
            }));
            Ok(rx)
        }
    }

    #[tokio::test]
    async fn test_approval_barrier_skips_sibling_tool_in_same_turn() {
        // 第 1 轮：模型给出两个 tool 调用（第一个会被审批拒绝，第二个是兄弟）。
        // 第 2 轮：模型给出最终回答。
        let llm = Arc::new(ScriptedBarrierLlm {
            script: Mutex::new(vec![
                (
                    FinishReason::Tool,
                    vec![
                        barrier_call(
                            "git_force_push",
                            "call_1",
                            r#"{"cmd":"push --force origin main"}"#,
                        ),
                        barrier_call("calc", "call_2", r#"{"expr":"1+1"}"#),
                    ],
                ),
                (FinishReason::Stop, vec![]),
            ]),
        });
        let git_calls = Arc::new(Mutex::new(Vec::new()));
        let calc_calls = Arc::new(Mutex::new(Vec::new()));
        let mut loop_ = AgentLoop::new(llm, "mock", "sys")
            .with_tools(vec![
                Box::new(RecordingTool {
                    tool_id: "git_force_push",
                    calls: git_calls.clone(),
                }),
                Box::new(RecordingTool {
                    tool_id: "calc",
                    calls: calc_calls.clone(),
                }),
            ])
            .with_max_tool_rounds(4);

        let approval_hits = Arc::new(Mutex::new(0usize));
        let approval_hits_cb = approval_hits.clone();
        let tool_events = Arc::new(Mutex::new(Vec::<(String, bool)>::new()));
        let tool_events_cb = tool_events.clone();
        let started = Arc::new(Mutex::new(Vec::<String>::new()));
        let started_cb = started.clone();

        let out = loop_
            .turn_stream_with_approval(
                "push and compute",
                |_chunk| true,
                |name, _args| {
                    started_cb
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .push(name.to_string());
                    true
                },
                |name, _args, _content, _duration_ms, success| {
                    tool_events_cb
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .push((name.to_string(), success));
                    true
                },
                Some(Box::new(move |pending: &PendingAction| {
                    *approval_hits_cb.lock().unwrap_or_else(|e| e.into_inner()) += 1;
                    // 只批准兄弟（calc）；第一个（git force push）一律拒绝。
                    pending.description.contains("calc")
                })),
            )
            .await
            .expect("turn ok");
        assert_eq!(out, "done");

        // 被拒的工具不得执行。
        assert!(
            git_calls.lock().unwrap_or_else(|e| e.into_inner()).is_empty(),
            "被审批拒绝的工具不得执行"
        );
        // 屏障生效：兄弟工具不得执行（它若被问到是会被批准的，故此处只能由屏障解释）。
        assert!(
            calc_calls.lock().unwrap_or_else(|e| e.into_inner()).is_empty(),
            "屏障生效时同回合的兄弟工具不得执行"
        );
        // 屏障后不得再触发审批交互。
        assert_eq!(
            *approval_hits.lock().unwrap_or_else(|e| e.into_inner()),
            1,
            "审批交互只应发生一次（第二个兄弟不得再问用户）"
        );
        // 没有任何工具进入执行前回调。
        assert!(
            started.lock().unwrap_or_else(|e| e.into_inner()).is_empty(),
            "被拒与被跳过的工具都不得进入 on_tool_start"
        );
        // 两个 tool 都要以失败态上报（可观测性不退化）。
        let events = tool_events.lock().unwrap_or_else(|e| e.into_inner());
        assert_eq!(events.len(), 2, "两个 tool 都必须有 on_tool 记录");
        assert_eq!(events[0].0, "git_force_push");
        assert_eq!(events[1].0, "calc");
        assert!(
            events.iter().all(|(_, ok)| !*ok),
            "被拒与被跳过的工具都必须以 success=false 上报"
        );
        drop(events);

        // tool_log 两条，均为失败；第二条写明屏障原因。
        assert_eq!(loop_.tool_log.len(), 2, "tool_log 应有两条记录");
        assert!(!loop_.tool_log[0].success);
        assert!(!loop_.tool_log[1].success);
        assert!(
            loop_.tool_log[1].output.contains("屏障生效"),
            "跳过原因必须写明屏障生效: {}",
            loop_.tool_log[1].output
        );

        // 第二个 tool 仍收到配对的 Tool 消息（内容写明屏障生效）。
        let paired: Vec<&Message> = loop_
            .history()
            .iter()
            .filter(|m| m.role == Role::Tool)
            .collect();
        assert_eq!(paired.len(), 2, "两个 tool call 都必须配对 Tool 消息");
        let second = paired[1];
        assert_eq!(
            second.tool_call_id.as_deref(),
            Some("call_2"),
            "Tool 消息必须配对到对应的 tool_call id"
        );
        assert!(
            second.content.contains("屏障生效"),
            "占位消息必须写明屏障生效: {}",
            second.content
        );
        assert!(
            second.content.contains("本工具未执行"),
            "占位消息必须写明本工具未执行: {}",
            second.content
        );

        // 协议序（2026-10-21 修）：`Message::tool(tool_call_id, content)`。
        // 被拒那条此前写成 `Message::tool(&history_content, &call.id)` ⇒ 内容进了
        // tool_call_id 字段、id 进了 content 字段 ⇒ 下游 openai.rs:349 会把
        // **工具输出文本**当作 tool_call_id 发给上游（配对不上 ⇒ 请求被拒）。
        // 同仓 nt_agent_exec.rs:3 记过同类修复，本文件当时漏了。
        let first = paired[0];
        assert_eq!(
            first.tool_call_id.as_deref(),
            Some("call_1"),
            "被拒工具的 Tool 消息也必须配对到 tool_call id（不得把内容当 id）"
        );
        assert!(
            !first.content.contains("call_1"),
            "content 字段不得混入 tool_call id: {}",
            first.content
        );
    }
}

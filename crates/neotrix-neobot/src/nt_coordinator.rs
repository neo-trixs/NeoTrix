//! `nt_coordinator` — 编排者模式（Agent / SendMessage / TaskStop 三工具硬白名单）。
//!
//! # 吸收边界
//!
//! 机制来自 claude-code `src/coordinator/coordinatorMode.ts` 与
//! `src/constants/tools.ts`：编排者不直接操作文件，只通过三个工具派发、
//! 续做、停止 worker。这里**不复制上游源码**，只取「工具面收窄 + 并行派发
//! + 真实验证」三条判据。
//!
//! # 与既有持久任务系统的关系
//!
//! **不新建第二套任务表**。一条 worker 就是一个 `handoffs` 行：
//!
//! | coordinator 动作 | 既有 handoff 操作 |
//! |---|---|
//! | `Agent` | `create_handoff` → 子进程 `neobot handoff fire` |
//! | `SendMessage` | 非终态：追加契约；已结束：新建 continuation handoff |
//! | `TaskStop` | `cancel_handoff`（sticky） |
//!
//! 为什么派发走子进程：`NeobotStore` 内含 `rusqlite::Connection`，不保证
//! `Send + Sync`；把同一个 store 引用交给多个线程会直接违背 Rust 的线程
//! 安全约束，也会让 SQLite 连接被并发复用。子进程各自打开连接，是现成
//! `neobot handoff fire` 的生产路径，不造第二套 worker 运行时。

use crate::nt_error::NtBotError;
use crate::nt_handoff::{cancel_handoff, create_handoff, Handoff, HandoffState, MAX_HOP};
use crate::nt_store::NeobotStore;

/// 编排者唯一允许的三个工具名。
pub const AGENT_TOOL: &str = "Agent";
pub const SEND_MESSAGE_TOOL: &str = "SendMessage";
pub const TASK_STOP_TOOL: &str = "TaskStop";

/// 编排者工具白名单（顺序固定，便于测试与文档引用）。
pub const COORDINATOR_TOOLS: [&str; 3] = [AGENT_TOOL, SEND_MESSAGE_TOOL, TASK_STOP_TOOL];

/// 一次 coordinator 动作。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CoordinatorAction {
    /// 派发一个新 worker。
    Agent {
        /// 人读的任务描述（同时作为 handoff 的 expected_output）。
        description: String,
        /// 完整、自包含的 worker 指令（handoff acceptance_criteria）。
        prompt: String,
    },
    /// 继续一个已有 worker（同一契约的新 attempt）。
    SendMessage { task_id: String, message: String },
    /// 停止一个 worker（sticky cancel）。
    TaskStop { task_id: String },
}

impl CoordinatorAction {
    /// 工具名（只可能是白名单三项之一）。
    pub fn tool_name(&self) -> &'static str {
        match self {
            Self::Agent { .. } => AGENT_TOOL,
            Self::SendMessage { .. } => SEND_MESSAGE_TOOL,
            Self::TaskStop { .. } => TASK_STOP_TOOL,
        }
    }
}

/// 解析一次 coordinator 工具调用。任何未知工具一律拒绝（fail-closed）。
///
/// 参数形状刻意保守：
/// - `Agent`：`description` + `prompt` 都非空；
/// - `SendMessage`：`task_id` + `message` 都非空；
/// - `TaskStop`：`task_id` 非空。
///
/// 不接受的键不静默忽略 —— 拼错字段名是常见故障，忽略会让 worker 收到
/// 空 prompt 却看起来“调用成功”。
pub fn parse_action(tool: &str, args: &serde_json::Value) -> Result<CoordinatorAction, NtBotError> {
    if !COORDINATOR_TOOLS.contains(&tool) {
        return Err(NtBotError::Invalid(format!(
            "coordinator tool '{tool}' is outside the hard allowlist [{}]",
            COORDINATOR_TOOLS.join(", ")
        )));
    }
    let object = args.as_object().ok_or_else(|| {
        NtBotError::Invalid("coordinator tool arguments must be a JSON object".to_owned())
    })?;
    let required = |key: &str| -> Result<String, NtBotError> {
        let value = object
            .get(key)
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .unwrap_or("");
        if value.is_empty() {
            return Err(NtBotError::Invalid(format!(
                "coordinator tool '{tool}' requires non-empty '{key}'"
            )));
        }
        Ok(value.to_owned())
    };

    match tool {
        AGENT_TOOL => {
            reject_unknown_keys(object, &["description", "prompt"], tool)?;
            Ok(CoordinatorAction::Agent {
                description: required("description")?,
                prompt: required("prompt")?,
            })
        }
        SEND_MESSAGE_TOOL => {
            reject_unknown_keys(object, &["task_id", "message"], tool)?;
            Ok(CoordinatorAction::SendMessage {
                task_id: required("task_id")?,
                message: required("message")?,
            })
        }
        TASK_STOP_TOOL => {
            reject_unknown_keys(object, &["task_id"], tool)?;
            Ok(CoordinatorAction::TaskStop {
                task_id: required("task_id")?,
            })
        }
        // `COORDINATOR_TOOLS` 是公开常量；未来若有人扩表却漏了分支，
        // 这里必须 fail-closed 返回错误，而不是在生产路径 panic。
        _ => Err(NtBotError::Invalid(format!(
            "coordinator tool '{tool}' is allowlisted but has no parser"
        ))),
    }
}

fn reject_unknown_keys(
    object: &serde_json::Map<String, serde_json::Value>,
    allowed: &[&str],
    tool: &str,
) -> Result<(), NtBotError> {
    let unknown: Vec<&str> = object
        .keys()
        .map(String::as_str)
        .filter(|key| !allowed.contains(key))
        .collect();
    if unknown.is_empty() {
        Ok(())
    } else {
        Err(NtBotError::Invalid(format!(
            "coordinator tool '{tool}' has unknown argument(s): {} (allowed: {})",
            unknown.join(", "),
            allowed.join(", ")
        )))
    }
}

/// 编排者 system prompt。只描述三工具与职责，不暴露文件/网络工具。
pub fn coordinator_system_prompt() -> &'static str {
    "你是 neobot 的编排者（coordinator），不是执行者。\n\
     你只能调用三个工具：Agent（派发 worker）、SendMessage（继续同一 worker）、\
     TaskStop（停止 worker）。不要直接读写文件、运行 shell 或调用其他工具。\n\
     独立任务可并行派发；写同一组文件的任务应串行。worker 的完成声明不等于\
     验证通过：要按验收标准检查真实证据（测试/构建/运行结果）。\n\
     worker 看不到你的对话，prompt 必须自包含；不要写“根据你的发现”这类\
     把理解转包出去的话。"
}

/// 派发结果（交给上层 CLI/UI 展示）。
#[derive(Debug, Clone)]
pub struct DispatchReceipt {
    pub handoff_id: String,
    pub state: HandoffState,
    pub attempt_id: Option<String>,
    /// 从哪个已结束 worker 续做（普通 SendMessage 为 None）。
    pub continued_from: Option<String>,
}

/// 执行 `Agent`：登记 handoff 后**不自动跑**，由调用方启动 fire 子进程。
///
/// 为什么拆成「登记」和「启动」两步：登记是原子的数据库动作，启动是外部
/// 进程动作；把两者揉成一个函数会在启动失败时留下“看起来已派发”的假象。
/// 调用方拿到 receipt 后必须显式启动 worker，失败要如实回报。
pub fn dispatch_agent(
    store: &NeobotStore,
    description: &str,
    prompt: &str,
    requester: &str,
    now_epoch: i64,
) -> Result<Handoff, NtBotError> {
    create_handoff(
        store,
        "coordinator",
        "",
        requester,
        description,
        prompt,
        0,
        now_epoch,
    )
}

/// 执行 `SendMessage`：非终态 handoff 追加契约；已完成/失败/阻塞的 handoff
/// 新建一条 continuation handoff，父 handoff 保持终态。
///
/// `message` 追加到现有 acceptance criteria 之后，而不是替换契约：续做要
/// 保留原验收标准，同时让 worker 看到新指令。**这里不预先 claim attempt**：
/// `handoff fire` 自己会原子 claim；预 claim 会让 fire 看到 `running` 并拒绝，
/// 形成「CLI 说已认领、worker 根本没跑」的假成功。字符上限沿用 handoff 的
/// `MAX_CONTRACT_CHARS`，且必须在任何写操作前校验。
///
/// 终态续做的边界：
/// - 父最后 attempt 为 `completed` / `failed` / `blocked` ⇒ 可续；
/// - `cancelled` ⇒ 拒绝（取消是 sticky，不得用续做绕过）；
/// - 无 attempt 或状态未知 ⇒ 拒绝（没有可续做的真实执行证据）。
pub fn send_message(
    store: &NeobotStore,
    task_id: &str,
    message: &str,
    now_epoch: i64,
) -> Result<(Handoff, DispatchReceipt), NtBotError> {
    let handoff = store
        .get_handoff(task_id)?
        .ok_or_else(|| NtBotError::Store(format!("no such worker '{task_id}'")))?;
    let message = message.trim();
    if message.is_empty() {
        return Err(NtBotError::Invalid(
            "SendMessage requires a non-empty message".to_owned(),
        ));
    }
    if handoff.state.is_terminal() {
        return continue_finished_worker(store, &handoff, message, now_epoch);
    }
    let mut criteria = handoff.acceptance_criteria.clone();
    criteria.push_str("\n\n续做指令：");
    criteria.push_str(message);
    let cap = crate::nt_handoff::MAX_CONTRACT_CHARS;
    if criteria.chars().count() > cap {
        return Err(NtBotError::Invalid(format!(
            "SendMessage would grow acceptance_criteria beyond {cap} chars; \
             split the follow-up or start a new worker"
        )));
    }
    let updated =
        store.update_handoff_contract(task_id, &handoff.expected_output, &criteria, now_epoch)?;
    let receipt = DispatchReceipt {
        handoff_id: task_id.to_owned(),
        state: updated.state,
        // attempt 由随后启动的 `handoff fire` 原子创建；此处不伪造。
        attempt_id: None,
        continued_from: None,
    };
    Ok((updated, receipt))
}

fn continue_finished_worker(
    store: &NeobotStore,
    parent: &Handoff,
    message: &str,
    now_epoch: i64,
) -> Result<(Handoff, DispatchReceipt), NtBotError> {
    let attempts = store.list_attempts(&parent.id)?;
    let last = attempts.last().ok_or_else(|| {
        NtBotError::Store(format!(
            "worker '{}' is finished but has no attempt evidence; refusing continuation",
            parent.id
        ))
    })?;
    if last.finished_at == 0 {
        return Err(NtBotError::Store(format!(
            "worker '{}' has an unfinished attempt; refusing continuation",
            parent.id
        )));
    }
    let report = crate::nt_handoff::HandoffReport::parse(&last.state)?;
    if report == crate::nt_handoff::HandoffReport::Cancelled {
        return Err(NtBotError::Store(format!(
            "worker '{}' was cancelled; cancellation is sticky and cannot be continued",
            parent.id
        )));
    }
    let next_hop = parent.hop.saturating_add(1);
    if !hop_is_bounded(next_hop) {
        return Err(NtBotError::Invalid(format!(
            "worker '{}' continuation would exceed hop {}/{}",
            parent.id, next_hop, MAX_HOP
        )));
    }
    let mut criteria = parent.acceptance_criteria.clone();
    criteria.push_str("\n\n续做指令（承接 ");
    criteria.push_str(&parent.id);
    criteria.push_str("）：");
    criteria.push_str(message);
    let cap = crate::nt_handoff::MAX_CONTRACT_CHARS;
    if criteria.chars().count() > cap {
        return Err(NtBotError::Invalid(format!(
            "SendMessage continuation would exceed {cap} chars; \
             split the follow-up or start a new worker"
        )));
    }
    let continued = create_handoff(
        store,
        &parent.id,
        &parent.task_id,
        &parent.requester,
        &parent.expected_output,
        &criteria,
        next_hop,
        now_epoch,
    )?;
    let receipt = DispatchReceipt {
        handoff_id: continued.id.clone(),
        state: continued.state,
        attempt_id: None,
        continued_from: Some(parent.id.clone()),
    };
    Ok((continued, receipt))
}

/// 执行 `TaskStop`：sticky cancel，赢过并发的完成。
pub fn stop_worker(store: &NeobotStore, task_id: &str, now_epoch: i64) -> Result<(), NtBotError> {
    cancel_handoff(store, task_id, now_epoch)
}

/// 把 coordinator 的 worker 面渲染成简报（复用 `nt_attention`，不另造状态）。
pub fn worker_brief(store: &NeobotStore, now_epoch: i64) -> Result<String, NtBotError> {
    let brief = crate::nt_attention::brief(store, now_epoch)?;
    Ok(crate::nt_attention::render_brief(&brief))
}

/// 校验 worker 是否仍在允许的 hop 范围内（纯函数，供测试与派发前检查）。
pub fn hop_is_bounded(hop: i64) -> bool {
    (0..MAX_HOP).contains(&hop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nt_handoff::claim_handoff;

    fn store() -> NeobotStore {
        NeobotStore::open(":memory:").expect("store")
    }

    #[test]
    fn allowlist_is_exactly_three_tools() {
        assert_eq!(COORDINATOR_TOOLS, ["Agent", "SendMessage", "TaskStop"]);
        let err = parse_action("Bash", &serde_json::json!({"command": "ls"}))
            .expect_err("Bash must be refused");
        assert!(err.to_string().contains("allowlist"));
    }

    #[test]
    fn agent_requires_description_and_prompt() {
        let err = parse_action("Agent", &serde_json::json!({"description": "x"}))
            .expect_err("missing prompt");
        assert!(err.to_string().contains("prompt"));
    }

    #[test]
    fn unknown_argument_is_not_silently_ignored() {
        let err = parse_action(
            "Agent",
            &serde_json::json!({"description": "x", "prompt": "y", "model": "z"}),
        )
        .expect_err("unknown key");
        assert!(err.to_string().contains("unknown argument"));
    }

    #[test]
    fn parse_three_tools_roundtrip() {
        let a = parse_action(
            "Agent",
            &serde_json::json!({"description": "d", "prompt": "p"}),
        )
        .expect("agent");
        assert_eq!(a.tool_name(), AGENT_TOOL);
        let s = parse_action(
            "SendMessage",
            &serde_json::json!({"task_id": "t", "message": "m"}),
        )
        .expect("send");
        assert_eq!(s.tool_name(), SEND_MESSAGE_TOOL);
        let stop = parse_action("TaskStop", &serde_json::json!({"task_id": "t"})).expect("stop");
        assert_eq!(stop.tool_name(), TASK_STOP_TOOL);
    }

    #[test]
    fn dispatch_creates_handoff_and_stop_is_sticky() {
        let s = store();
        let h =
            dispatch_agent(&s, "research", "return facts", "coordinator", 100).expect("dispatch");
        assert_eq!(h.state, HandoffState::QueuedLocal);
        stop_worker(&s, &h.id, 101).expect("stop");
        assert_eq!(
            s.get_handoff(&h.id).expect("get").expect("row").state,
            HandoffState::Finished
        );
        let err = stop_worker(&s, &h.id, 102).expect_err("second stop is no-op error");
        assert!(err.to_string().contains("no-op"));
    }

    #[test]
    fn send_message_appends_contract_without_preclaiming_attempt() {
        let s = store();
        let h = dispatch_agent(&s, "impl", "run tests", "coordinator", 100).expect("dispatch");
        let (updated, receipt) = send_message(&s, &h.id, "also check docs", 101).expect("send");
        assert!(updated.acceptance_criteria.contains("run tests"));
        assert!(updated.acceptance_criteria.contains("also check docs"));
        assert!(receipt.attempt_id.is_none());
        assert_eq!(updated.state, HandoffState::QueuedLocal);
        assert!(s.list_attempts(&h.id).expect("attempts").is_empty());
    }

    #[test]
    fn oversized_follow_up_fails_before_claiming_an_attempt() {
        let s = store();
        let h = dispatch_agent(&s, "impl", "run tests", "coordinator", 100).expect("dispatch");
        let before = s.get_handoff(&h.id).expect("get").expect("row");
        let too_long = "x".repeat(crate::nt_handoff::MAX_CONTRACT_CHARS);
        let err = send_message(&s, &h.id, &too_long, 101).expect_err("must reject");
        assert!(err.to_string().contains("beyond"));
        let after = s.get_handoff(&h.id).expect("get").expect("row");
        assert_eq!(after.acceptance_criteria, before.acceptance_criteria);
        assert_eq!(after.state, before.state);
        assert!(s.list_attempts(&h.id).expect("attempts").is_empty());
    }

    #[test]
    fn send_message_refuses_finished_worker() {
        let s = store();
        let h = dispatch_agent(&s, "impl", "run tests", "coordinator", 100).expect("dispatch");
        stop_worker(&s, &h.id, 101).expect("stop");
        let err = send_message(&s, &h.id, "continue", 102)
            .expect_err("cancelled worker cannot be continued");
        assert!(
            err.to_string().contains("no attempt evidence"),
            "cancel without attempt must be refused before continuation: {err}"
        );
    }

    #[test]
    fn completed_worker_continuation_creates_child_and_keeps_parent_finished() {
        let s = store();
        let h = dispatch_agent(&s, "impl", "run tests", "coordinator", 100).expect("dispatch");
        let attempt = claim_handoff(&s, &h.id, 101).expect("claim");
        s.finish_attempt(
            &attempt.id,
            crate::nt_handoff::HandoffReport::Completed,
            "done",
            "",
            102,
        )
        .expect("finish attempt");
        s.finish_handoff(
            &h.id,
            crate::nt_handoff::HandoffReport::Completed,
            102,
        )
        .expect("finish parent");

        let (child, receipt) = send_message(&s, &h.id, "add docs", 103).expect("continue");
        assert_ne!(child.id, h.id);
        assert_eq!(child.hop, h.hop + 1);
        assert_eq!(child.origin_job_id, h.id);
        assert_eq!(receipt.continued_from.as_deref(), Some(h.id.as_str()));
        assert!(child.acceptance_criteria.contains("add docs"));
        let parent = s.get_handoff(&h.id).expect("get parent").expect("row");
        assert_eq!(parent.state, HandoffState::Finished);
    }

    #[test]
    fn continuation_respects_hop_bound() {
        let s = store();
        let h = create_handoff(
            &s,
            "job",
            "",
            "coordinator",
            "out",
            "done",
            MAX_HOP - 1,
            100,
        )
        .expect("create");
        s.set_handoff_state(&h.id, HandoffState::Finished, 101)
            .expect("finish");
        // 手工落一条 completed attempt，模拟真实执行证据。
        s.insert_attempt(&crate::nt_handoff::HandoffAttempt {
            id: "a1".to_owned(),
            handoff_id: h.id.clone(),
            state: crate::nt_handoff::HandoffReport::Completed.as_str().to_owned(),
            summary: "done".to_owned(),
            evidence_ref: String::new(),
            started_at: 100,
            finished_at: 101,
        })
        .expect("attempt");
        let err = send_message(&s, &h.id, "more", 102).expect_err("hop bound");
        assert!(err.to_string().contains("hop"));
    }

    #[test]
    fn continuation_fire_reuses_parent_handoff_conversation() {
        use crate::nt_config::{default_write_budget, EngineKind, PolicyMode, UIMode};

        let s = store();
        let parent = dispatch_agent(&s, "impl", "run tests", "coordinator", 100).expect("dispatch");
        let attempt = claim_handoff(&s, &parent.id, 101).expect("claim");
        s.finish_attempt(
            &attempt.id,
            crate::nt_handoff::HandoffReport::Completed,
            "done",
            "",
            102,
        )
        .expect("finish attempt");
        s.finish_handoff(
            &parent.id,
            crate::nt_handoff::HandoffReport::Completed,
            102,
        )
        .expect("finish parent");
        let (child, _) = send_message(&s, &parent.id, "continue", 103).expect("continue");

        let dir = crate::nt_testutil::temp_dir("coordinator-continuation");
        let _ = std::fs::remove_dir_all(&dir);
        let cfg = crate::nt_config::NeobotConfig {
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
        let (status, report) = crate::nt_handoff::fire_handoff(
            &s,
            &cfg,
            &crate::nt_engine::LocalEchoEngine,
            &child.id,
            104,
        )
        .expect("fire child");
        assert_eq!(status, crate::nt_types::TurnStatus::Done);
        assert_eq!(report, crate::nt_handoff::HandoffReport::Completed);
        let parent_convo = s
            .list_conversations()
            .expect("convos")
            .into_iter()
            .find(|c| c.title == format!("handoff:{}", parent.id))
            .expect("parent convo");
        let child_convo = s
            .list_conversations()
            .expect("convos")
            .into_iter()
            .find(|c| c.title == format!("handoff:{}", child.id));
        assert!(child_convo.is_none(), "continuation must not create a new convo");
        let tasks = s.list_convo_tasks(&parent_convo.id, 10).expect("tasks");
        assert_eq!(tasks.len(), 1, "continuation task belongs to parent convo");
        assert!(
            tasks[0].title.contains(&child.id),
            "shared convo must hold the continuation task: {}",
            tasks[0].title
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hop_bound_is_explicit() {
        assert!(hop_is_bounded(0));
        assert!(hop_is_bounded(MAX_HOP - 1));
        assert!(!hop_is_bounded(MAX_HOP));
        assert!(!hop_is_bounded(-1));
    }
}

//! `nt_handoff` — 持久委托契约（durable handoff）。
//!
//! # 是什么
//!
//! 一次**持久委托** = 契约 + 多次 attempts + 报告 + 恢复规则。
//! 不是「发条消息让别的 bot 干活」—— 消息丢了就没了；契约丢了能恢复、能查询、
//! 能取消、能续做。
//!
//! # 出处
//!
//! 规格判定取自 lorca `handoffs.md` 的**设计判断**（见
//! `docs/architecture/NEOBOT-RUNTIME-ARCH-2026-10-10.md` §6），**未复制其 Rust 实现**。
//! 运行期监督模式（自有进程守卫 + 事件驱动为主 + 有界兜底轮询）取自 DSH
//! `src-tauri/src/service/scheduler/mod.rs`（MIT）。本仓为本地优先单体，
//! 「对方 Runner」即本机引擎，故投递态落 `queued_local` / `running`。
//!
//! # 三条不可协商的规则（NTH-A4 缺口显式化）
//!
//! 1. **hop 有上限**（默认 8）：A 委托 B、B 委托 A，无上限就死循环烧 token。
//! 2. **取消是 sticky，赢过并发的完成**：同时到达算取消。
//! 3. **重启永不自动重跑**：claimed-但未完成的 attempt 记为失败（「重启时被中断」
//!    + 中断证据），必须**显式**开一次新 follow-up。自动重跑会把「可能已执行
//!    一半」的副作用再执行一遍。

use crate::nt_error::NtBotError;
use crate::nt_store::NeobotStore;
use crate::nt_types::{AgentTask, TurnStatus};
use chrono::Utc;

/// 委托投递状态。描述的是**接纳**，不是「执行中」——
/// 把两者混成一个「发送中」，用户永远不知道卡在哪一截。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandoffState {
    /// 本机排队（已登记，未被认领）。
    QueuedLocal,
    /// 等待对方 Runner（离线）。本地优先下等价于「已登记但引擎不可用」。
    WaitingForRunner,
    /// 已被认领并在跑。
    Running,
    /// 终态（已出报告或已取消）。
    Finished,
}

impl HandoffState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::QueuedLocal => "queued_local",
            Self::WaitingForRunner => "waiting_for_runner",
            Self::Running => "running",
            Self::Finished => "finished",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, NtBotError> {
        Ok(match raw {
            "queued_local" => Self::QueuedLocal,
            "waiting_for_runner" => Self::WaitingForRunner,
            "running" => Self::Running,
            "finished" => Self::Finished,
            other => {
                return Err(NtBotError::Store(format!("unknown handoff state '{other}'")));
            }
        })
    }

    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Finished)
    }
}

/// 报告四态。完成是**接收方的 claim**，请求方要按验收标准**再验一遍**才能结父任务。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandoffReport {
    Completed,
    Failed,
    Blocked,
    Cancelled,
}

impl HandoffReport {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Completed => "completed",
            Self::Failed => "failed",
            Self::Blocked => "blocked",
            Self::Cancelled => "cancelled",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, NtBotError> {
        Ok(match raw {
            "completed" => Self::Completed,
            "failed" => Self::Failed,
            "blocked" => Self::Blocked,
            "cancelled" => Self::Cancelled,
            other => {
                return Err(NtBotError::Store(format!("unknown handoff report '{other}'")));
            }
        })
    }

    /// 取消赢过并发的完成（规则 2）。
    pub fn sticks_over(self, other: Self) -> Self {
        if matches!(self, Self::Cancelled) || matches!(other, Self::Cancelled) {
            Self::Cancelled
        } else {
            self
        }
    }
}

/// 委托上限（规则 1 + NTH-A5 有界一切）。
pub const MAX_HOP: i64 = 8;
/// 单个委托可登记的 attempts 上限。
pub const MAX_ATTEMPTS_PER_HANDOFF: i64 = 16;
/// 未终结委托的总条数上限。
pub const MAX_OPEN_HANDOFFS: i64 = 64;
/// `expected_output` / `acceptance_criteria` 字符上限。
pub const MAX_CONTRACT_CHARS: usize = 4000;
/// 报告摘要字符上限。
pub const MAX_SUMMARY_CHARS: usize = 2000;

/// 重启恢复写入的固定摘要（规则 3 的**可观测证据**，不是静默重跑）。
pub const INTERRUPTED_SUMMARY: &str = "重启时被中断：进程退出前该 attempt 已认领未完成";

/// 委托契约（一条 `handoffs` 行）。
#[derive(Clone, Debug)]
pub struct Handoff {
    pub id: String,
    pub origin_job_id: String,
    pub task_id: String,
    pub requester: String,
    pub expected_output: String,
    pub acceptance_criteria: String,
    pub hop: i64,
    pub hop_max: i64,
    pub state: HandoffState,
    pub created_at: i64,
    pub updated_at: i64,
}

impl Handoff {
    pub fn is_open(&self) -> bool {
        !self.state.is_terminal()
    }
}

/// 一次 attempt（一条 `handoff_attempts` 行）。
#[derive(Clone, Debug)]
pub struct HandoffAttempt {
    pub id: String,
    pub handoff_id: String,
    pub state: String,
    pub summary: String,
    pub evidence_ref: String,
    pub started_at: i64,
    pub finished_at: i64,
}

/// 生成稳定 id：`handoff-<uuid>`（查询/取消/续做全靠它寻址）。
pub fn new_handoff_id() -> String {
    format!("handoff-{}", uuid::Uuid::new_v4())
}

/// 生成 attempt id。
pub fn new_attempt_id() -> String {
    format!("attempt-{}", uuid::Uuid::new_v4())
}

/// 当前 epoch 秒（CLI/循环层用；store 层保持无时钟）。
pub fn now_epoch() -> i64 {
    Utc::now().timestamp()
}

/// firing 帧：把契约三要素声明给执行方，避免裸指令被模型误读。
/// 与 `nt_routine::frame_firing` 同型（同为「本轮干什么 + 不许管什么」两段式）。
pub fn frame_handoff(handoff: &Handoff) -> String {
    format!(
        "你正在执行一次**持久委托**（handoff {}）。\n\
         期望产出：{}\n\
         验收标准：{}\n\
         发起方：{}（hop {}/{}）\n\n\
         本轮只完成这一个委托；不要创建新的委托；完成后按验收标准自检再收尾。",
        handoff.id,
        handoff.expected_output,
        handoff.acceptance_criteria,
        handoff.requester,
        handoff.hop,
        handoff.hop_max,
    )
}

/// 读回 firing 帧中的委托 id（调度层做幂等校验用）。
pub fn read_handoff_id(text: &str) -> Option<&str> {
    let rest = text.strip_prefix("你正在执行一次**持久委托**（handoff ")?;
    rest.split('）').next().filter(|s| !s.is_empty())
}

/// 登记一条委托。`acceptance_criteria` 为空即拒——没有验收标准，
/// 请求方无法判断「做完了没」。
pub fn create_handoff(
    store: &NeobotStore,
    origin_job_id: &str,
    task_id: &str,
    requester: &str,
    expected_output: &str,
    acceptance_criteria: &str,
    hop: i64,
    now_epoch: i64,
) -> Result<Handoff, NtBotError> {
    let acceptance = acceptance_criteria.trim();
    if acceptance.is_empty() {
        return Err(NtBotError::Invalid(
            "acceptance_criteria is empty (a handoff without acceptance criteria cannot be judged done)".to_owned(),
        ));
    }
    let expected = expected_output.trim();
    if expected.is_empty() {
        return Err(NtBotError::Invalid(
            "expected_output is empty (a handoff without an expected output is not a contract)".to_owned(),
        ));
    }
    if expected.chars().count() > MAX_CONTRACT_CHARS
        || acceptance.chars().count() > MAX_CONTRACT_CHARS
    {
        return Err(NtBotError::Invalid(format!(
            "handoff contract exceeds {MAX_CONTRACT_CHARS} chars"
        )));
    }
    if !(0..MAX_HOP).contains(&hop) {
        return Err(NtBotError::Invalid(format!(
            "hop {hop} outside 0..{MAX_HOP} (delegation loop guard)"
        )));
    }
    let open = store.count_open_handoffs()?;
    if open >= MAX_OPEN_HANDOFFS {
        return Err(NtBotError::Invalid(format!(
            "too many open handoffs (max {MAX_OPEN_HANDOFFS})"
        )));
    }
    let handoff = Handoff {
        id: new_handoff_id(),
        origin_job_id: origin_job_id.trim().to_owned(),
        task_id: task_id.trim().to_owned(),
        requester: requester.trim().to_owned(),
        expected_output: expected.to_owned(),
        acceptance_criteria: acceptance.to_owned(),
        hop,
        hop_max: MAX_HOP,
        state: HandoffState::QueuedLocal,
        created_at: now_epoch,
        updated_at: now_epoch,
    };
    store.insert_handoff(&handoff)?;
    Ok(handoff)
}

/// 认领一条排队中的委托并起一个 attempt（`queued_local` → `running`）。
/// 不改终态委托；attempts 上限内才允许再认领（重试有界）。
pub fn claim_handoff(store: &NeobotStore, id: &str, now_epoch: i64) -> Result<HandoffAttempt, NtBotError> {
    let handoff = store
        .get_handoff(id)?
        .ok_or_else(|| NtBotError::Store(format!("no such handoff '{id}'")))?;
    if handoff.state.is_terminal() {
        return Err(NtBotError::Store(format!(
            "handoff '{id}' is already finished (terminal)"
        )));
    }
    if handoff.state == HandoffState::Running {
        return Err(NtBotError::Store(format!(
            "handoff '{id}' is already claimed (running)"
        )));
    }
    let attempts = store.count_attempts(id)?;
    if attempts >= MAX_ATTEMPTS_PER_HANDOFF {
        return Err(NtBotError::Store(format!(
            "handoff '{id}' exhausted attempts (max {MAX_ATTEMPTS_PER_HANDOFF})"
        )));
    }
    store.set_handoff_state(id, HandoffState::Running, now_epoch)?;
    let attempt = HandoffAttempt {
        id: new_attempt_id(),
        handoff_id: id.to_owned(),
        state: HandoffReport::Completed.as_str().to_owned(),
        summary: String::new(),
        evidence_ref: String::new(),
        started_at: now_epoch,
        finished_at: 0,
    };
    store.insert_attempt(&attempt)?;
    Ok(attempt)
}

/// 跑一次委托：认领 → 帧包装 → 一轮本地 turn → 落报告。
/// 返回 `(TurnStatus, 实际报告)`。engine 失败记 `failed`，不吞。
pub fn fire_handoff(
    store: &NeobotStore,
    config: &crate::nt_config::NeobotConfig,
    engine: &dyn crate::nt_engine::EngineAdapter,
    id: &str,
    now_epoch: i64,
) -> Result<(TurnStatus, HandoffReport), NtBotError> {
    let attempt = claim_handoff(store, id, now_epoch)?;
    let handoff = store
        .get_handoff(id)?
        .ok_or_else(|| NtBotError::Store(format!("no such handoff '{id}'")))?;
    let framed = frame_handoff(&handoff);
    // 委托归属稳定会话（按 handoff id 归组，不刷屏）。
    // 续做（child）委托：origin_job_id 指向父委托，复用父的会话而非新建，
    // 否则一次续做就会刷出一条孤立会话（见 nt_coordinator 的
    // continuation_fire_reuses_parent_handoff_conversation 测试）。
    let convo_title = if handoff.origin_job_id != handoff.id {
        format!("handoff:{}", handoff.origin_job_id)
    } else {
        format!("handoff:{}", handoff.id)
    };
    let convo_id = match store
        .list_conversations()?
        .into_iter()
        .find(|c| c.title == convo_title)
    {
        Some(c) => c.id,
        None => store.create_conversation("group", &convo_title, &[])?,
    };
    let turn = crate::nt_agent::run_local_turn_as(
        store,
        config,
        engine,
        crate::nt_policy::Actor::Handoff,
        &handoff_actor(&handoff.id),
        &format!("handoff: {}", handoff.id),
        &framed,
        Some(&convo_id),
    );
    let (status, report, summary) = match turn {
        Ok(status) => {
            let report = match status {
                TurnStatus::Done => HandoffReport::Completed,
                TurnStatus::Blocked | TurnStatus::NeedsClarification => HandoffReport::Blocked,
                TurnStatus::Waiting | TurnStatus::Continue => HandoffReport::Failed,
            };
            let summary = format!("turn ended as {} → {}", status.as_str(), report.as_str());
            (status, report, summary)
        }
        // engine 跑不起来 ⇒ 记 failed 并把错误原文写进摘要（不吞错）。
        Err(err) => {
            let summary = format!("turn error: {err}");
            log::warn!("handoff '{id}' turn failed: {err}");
            (TurnStatus::Blocked, HandoffReport::Failed, summary)
        }
    };
    store.finish_attempt(&attempt.id, report, &summary, "", now_epoch)?;
    store.finish_handoff(id, report, now_epoch)?;
    Ok((status, report))
}

/// 显式续做：开一个新 attempt（沿用同一契约），用于「被中断后人工确认再继续」。
/// 只有非终态委托可续；已完成的不给复活。
pub fn follow_up_handoff(
    store: &NeobotStore,
    id: &str,
    now_epoch: i64,
) -> Result<HandoffAttempt, NtBotError> {
    claim_handoff(store, id, now_epoch)
}

/// 取消（规则 2 的 sticky 落点）。
pub fn cancel_handoff(store: &NeobotStore, id: &str, now_epoch: i64) -> Result<(), NtBotError> {
    let handoff = store
        .get_handoff(id)?
        .ok_or_else(|| NtBotError::Store(format!("no such handoff '{id}'")))?;
    if handoff.state == HandoffState::Finished {
        // 已终结：完成赢不了取消的场合要显式区分——幂等返回，不改历史。
        return Err(NtBotError::Store(format!(
            "handoff '{id}' already finished; cancel is a no-op"
        )));
    }
    store.set_handoff_state(id, HandoffState::Finished, now_epoch)?;
    Ok(())
}

/// **重启恢复（规则 3，NTH-A5 有界一切的最关键一条）**：
/// 上次进程被杀时 claimed-但未完成的 attempt ⇒ 记为失败（固定摘要 + 中断证据），
/// 委托**退回 `queued_local`**，必须显式 `follow-up` 才继续。
/// 永不自动重跑。返回被中断的 attempt 数。
pub fn recover_interrupted_handoffs(
    store: &NeobotStore,
    now_epoch: i64,
) -> Result<usize, NtBotError> {
    let stuck = store.interrupted_attempts()?;
    for attempt in &stuck {
        store.finish_attempt(
            &attempt.id,
            HandoffReport::Failed,
            INTERRUPTED_SUMMARY,
            "evidence: process-exit-interrupt",
            now_epoch,
        )?;
    }
    for attempt in &stuck {
        store.set_handoff_state(&attempt.handoff_id, HandoffState::QueuedLocal, now_epoch)?;
    }
    Ok(stuck.len())
}

/// 审计 actor 名：`handoff:<id>`。
pub fn handoff_actor(id: &str) -> String {
    format!("handoff:{id}")
}

/// 关联父任务（可选）：把终态委托挂到任务证据形状上。
pub fn attach_task(store: &NeobotStore, id: &str, task: &AgentTask) -> Result<(), NtBotError> {
    if task.id.trim().is_empty() {
        return Err(NtBotError::Invalid("task id is empty".to_owned()));
    }
    store.attach_handoff_task(id, &task.id)
}

#[cfg(test)]
mod tests {
    use super::{
        cancel_handoff, claim_handoff, create_handoff, fire_handoff, follow_up_handoff, frame_handoff,
        read_handoff_id, recover_interrupted_handoffs, HandoffReport, HandoffState, INTERRUPTED_SUMMARY,
        MAX_HOP,
    };
    use crate::nt_store::NeobotStore;

    fn store() -> NeobotStore {
        NeobotStore::open(":memory:").expect("open memory db")
    }

    #[test]
    fn contract_requires_acceptance_criteria() {
        let s = store();
        let err = create_handoff(&s, "job-1", "", "bot", "产出报告", "   ", 0, 100)
            .expect_err("empty acceptance must be rejected");
        assert!(err.to_string().contains("acceptance_criteria"));
    }

    #[test]
    fn contract_requires_expected_output() {
        let s = store();
        let err =
            create_handoff(&s, "job-1", "", "bot", "", "跑通并写证据", 0, 100).expect_err("no output");
        assert!(err.to_string().contains("expected_output"));
    }

    #[test]
    fn hop_loop_guard_rejects_out_of_range() {
        let s = store();
        let err = create_handoff(&s, "j", "", "bot", "out", "done", MAX_HOP, 100)
            .expect_err("hop >= max must be rejected");
        assert!(err.to_string().contains("delegation loop guard"));
    }

    #[test]
    fn frame_roundtrip_carries_contract() {
        let s = store();
        let h = create_handoff(&s, "job-9", "task-1", "bot", "产出 diff", "跑 cargo test 全绿", 1, 100)
            .expect("create");
        let text = frame_handoff(&h);
        assert_eq!(read_handoff_id(&text), Some(h.id.as_str()));
        assert!(text.contains("验收标准：跑 cargo test 全绿"));
        assert!(text.contains("hop 1/8"));
    }

    #[test]
    fn claim_then_finish_is_terminal_and_not_reclaimable() {
        let s = store();
        let h = create_handoff(&s, "j", "", "bot", "out", "done", 0, 100).expect("create");
        let a = claim_handoff(&s, &h.id, 101).expect("claim");
        assert!(!a.id.is_empty());
        // 第二次认领：运行中不允许
        let err = claim_handoff(&s, &h.id, 102).expect_err("double claim");
        assert!(err.to_string().contains("already claimed"));
        s.finish_attempt(&a.id, HandoffReport::Completed, "done", "", 103)
            .expect("finish attempt");
        s.finish_handoff(&h.id, HandoffReport::Completed, 103)
            .expect("finish handoff");
        let after = s.get_handoff(&h.id).expect("get").expect("row");
        assert_eq!(after.state, HandoffState::Finished);
        // 终态不可再认领
        let err = claim_handoff(&s, &h.id, 104).expect_err("terminal not reclaimable");
        assert!(err.to_string().contains("already finished"));
    }

    /// 变异钉子：把 `stucks_over` 改成「self 赢」⇒ 本测试必须红。
    #[test]
    fn cancel_wins_over_concurrent_completion() {
        let s = store();
        let h = create_handoff(&s, "j", "", "bot", "out", "done", 0, 100).expect("create");
        let a = claim_handoff(&s, &h.id, 101).expect("claim");
        // 同时到达：取消 vs 完成 ⇒ 取消赢
        cancel_handoff(&s, &h.id, 102).expect("cancel");
        let merged = HandoffReport::Cancelled.sticks_over(HandoffReport::Completed);
        assert_eq!(merged, HandoffReport::Cancelled);
        let merged2 = HandoffReport::Completed.sticks_over(HandoffReport::Cancelled);
        assert_eq!(merged2, HandoffReport::Cancelled);
        s.finish_attempt(&a.id, merged, "cancelled", "", 103).expect("record");
        let after = s.get_handoff(&h.id).expect("get").expect("row");
        assert_eq!(after.state, HandoffState::Finished);
    }

    /// 重启恢复：claimed-未完成 ⇒ 记失败 + 退回排队，不自动重跑。
    #[test]
    fn restart_recovery_marks_failed_and_requeues_never_auto_reruns() {
        let s = store();
        let h = create_handoff(&s, "j", "", "bot", "out", "done", 0, 100).expect("create");
        let _a = claim_handoff(&s, &h.id, 101).expect("claim");
        // 模拟进程被杀：attempt 仍 running，handoff 仍 running
        let recovered = recover_interrupted_handoffs(&s, 200).expect("recover");
        assert_eq!(recovered, 1);
        let after = s.get_handoff(&h.id).expect("get").expect("row");
        assert_eq!(after.state, HandoffState::QueuedLocal, "must requeue, not rerun");
        let attempts = s.list_attempts(&h.id).expect("attempts");
        assert_eq!(attempts.len(), 1);
        assert_eq!(attempts[0].summary, INTERRUPTED_SUMMARY);
        assert_eq!(attempts[0].state, HandoffReport::Failed.as_str());
        // 幂等：再恢复一次不再产生新记录
        assert_eq!(recover_interrupted_handoffs(&s, 201).expect("again"), 0);
    }

    #[test]
    fn follow_up_after_recovery_is_explicit() {
        let s = store();
        let h = create_handoff(&s, "j", "", "bot", "out", "done", 0, 100).expect("create");
        claim_handoff(&s, &h.id, 101).expect("claim");
        recover_interrupted_handoffs(&s, 200).expect("recover");
        // 恢复后不自动跑；显式 follow-up 才认领新 attempt
        let a2 = follow_up_handoff(&s, &h.id, 201).expect("follow-up");
        assert!(!a2.id.is_empty());
        assert_eq!(s.list_attempts(&h.id).expect("attempts").len(), 2);
    }

    /// 变异钉子：把 recover 的「退回排队」删掉（保持 Finished）⇒ 本测试必须红。
    #[test]
    fn recovery_never_silently_completes() {
        let s = store();
        let h = create_handoff(&s, "j", "", "bot", "out", "done", 0, 100).expect("create");
        claim_handoff(&s, &h.id, 101).expect("claim");
        recover_interrupted_handoffs(&s, 200).expect("recover");
        let after = s.get_handoff(&h.id).expect("get").expect("row");
        assert_ne!(
            after.state,
            HandoffState::Finished,
            "recovery must never mark a handoff finished"
        );
    }

    #[test]
    fn cancel_on_finished_is_explicit_noop_error() {
        let s = store();
        let h = create_handoff(&s, "j", "", "bot", "out", "done", 0, 100).expect("create");
        s.set_handoff_state(&h.id, HandoffState::Finished, 101)
            .expect("mark finished");
        let err = cancel_handoff(&s, &h.id, 102).expect_err("cancel finished is no-op error");
        assert!(err.to_string().contains("no-op"));
    }

    #[test]
    fn open_handoff_bound_is_enforced() {
        let s = store();
        // 直接插满上限，不走 create_handoff 的分派路径
        for i in 0..super::MAX_OPEN_HANDOFFS {
            let h = super::Handoff {
                id: format!("h-{i}"),
                origin_job_id: String::new(),
                task_id: String::new(),
                requester: "bot".to_owned(),
                expected_output: "o".to_owned(),
                acceptance_criteria: "a".to_owned(),
                hop: 0,
                hop_max: MAX_HOP,
                state: HandoffState::QueuedLocal,
                created_at: 100,
                updated_at: 100,
            };
            s.insert_handoff(&h).expect("insert");
        }
        let err = create_handoff(&s, "j", "", "bot", "out", "done", 0, 100)
            .expect_err("bound must bite");
        assert!(err.to_string().contains("too many open handoffs"));
    }

    #[test]
    fn fire_handoff_end_to_end_with_echo_engine() {
        let s = store();
        let h = create_handoff(&s, "job-e2e", "", "bot", "产出 ok", "回一句 ok", 0, 100).expect("create");
        let dir = crate::nt_testutil::temp_dir("handoff-test");
        let _ = std::fs::remove_dir_all(&dir);
        let cfg = crate::nt_config::NeobotConfig {
            data_dir: dir.clone(),
            workspace_dir: dir.join("workspace"),
            policy_mode: crate::nt_config::PolicyMode::Enforce,
            human_has_control: false,
            max_steps: 4,
            engine: crate::nt_config::EngineKind::Echo,
            computer_allow: Vec::new(),
            computer_hosts: Vec::new(),
            extra_deny: Vec::new(),
            write_budget: crate::nt_config::default_write_budget(),
            dsh_api_url: String::new(),
            trade_api_url: String::new(),
            ui_mode: crate::nt_config::UIMode::default(),
        };
        let engine = crate::nt_engine::LocalEchoEngine;
        let (status, report) = fire_handoff(&s, &cfg, &engine, &h.id, 101).expect("fire");
        assert_eq!(status, crate::nt_types::TurnStatus::Done);
        assert_eq!(report, HandoffReport::Completed);
        let after = s.get_handoff(&h.id).expect("get").expect("row");
        assert_eq!(after.state, HandoffState::Finished);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

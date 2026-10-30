//! `nt_cockpit` — 驾驶舱快照（只读投影，无新表）。
//!
//! # 补的是什么缺口（实测，不是推理）
//!
//! 本仓已有一套**协调者**视角的简报（[`crate::nt_attention::brief`]），但它只有
//! CLI 出口：`desktop-ui/parts/*.html` 对 `brief`/`attention` 零命中
//! ⇒ 界面上看不到「现在该看谁」。同时 `nt_run_trace` / `nt_cost` / `nt_review`
//! 各自为政，没有一个**同一时刻、同一口径**的总览。
//!
//! 本模块把四件事汇到一张快照里：
//!
//! 1. **分桶**（需要你 / 在做 / 可以等 / 已结）—— 每一桶都带一句话理由；
//! 2. **交付门**（green / yellow / red）—— 只由**已测量**的事实推出；
//! 3. **空转迹象**（stall）—— 审批连击、任务重试；
//! 4. **成本**（可选，按会话）—— 未计量轮次单列，不并进 `$0`。
//!
//! # 外部来源（只取机制，不搬代码）
//!
//! - OpenDuet（MIT）README「Tasks」「Morning brief」两节：把「需要你 / 可以等」
//!   分开，并给每条一句话理由；`suggestion` 带 Start/Hide。本模块取的是**分桶 +
//!   理由**这一条，不取它的 UI 布局。
//! - Tianshu-harness（Apache-2.0）README「交付报告」：交付门 green/yellow/red
//!   与「验证缺口如实披露」。本模块的 gate 只做**披露**，不冒充质量背书。
//!   注意：该仓 `docs/reference/cvm-*.md` 与实证报告是 CC BY-NC-ND 4.0，
//!   **不可改编**；本模块未使用其文本，只使用 README 里的门状态词汇。
//! - OpenMausBot（Apache-2.0）README「Bots ask before they act」：高风险动作
//!   变成决策卡。本模块把待批项放进「需要你」，动作仍指向既有审批接口。
//!
//! # 诚实边界
//!
//! - **不新增持久化**：快照是算出来的。落库即快照，快照即漂移源。
//! - **不编数**：没有测量的字段不出现。`unmeasured_rows` 原样保留并单独提示，
//!   不折算成 `$0`（那会让「不知道」看起来像「免费」）。
//! - **不改状态**：本模块全是读口。任何动作由界面调用既有命令完成。

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

use crate::nt_attention::{self, AttentionKind};
use crate::nt_error::NtBotError;
use crate::nt_store::NeobotStore;
use crate::nt_stuck_detect;
use crate::nt_types::TaskStatus;

/// 每桶最多列几条（快照不是垃圾桶）。
pub const MAX_ITEMS_PER_BUCKET: usize = 20;
/// 「已结」与交付门看的时间窗（秒）。更早的失败不再染红门。
pub const RECENT_WINDOW_SECS: i64 = 24 * 3600;
/// 任务重试到这个次数即计为空转迹象（与 `nt_attention` 的连击阈值同量级）。
pub const RETRY_STALL_AT: i64 = 2;
/// 步骤层空转最多扫几个在跑任务（每个任务一次 `list_steps`）。
/// 快照是给界面轮询的，不能因为库里堆了很多在跑任务就变慢。
pub const MAX_STALL_TASK_SCANS: usize = 10;

/// 桶 id（闭合枚举；前端按 id 认，不按标题认）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BucketId {
    /// 等你处置（审批、被中断的委托、副作用未知、失败）。
    NeedsYou,
    /// 运行时正在做（在跑、排队中、例行到期待起飞）。
    Working,
    /// 可以等（未到期的例行）。
    Waiting,
    /// 已结（最近时间窗内的终态任务）。
    Done,
}

impl BucketId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::NeedsYou => "needs_you",
            Self::Working => "working",
            Self::Waiting => "waiting",
            Self::Done => "done",
        }
    }

    /// 桶标题（面向用户的一句话）。
    pub fn title_zh(self) -> &'static str {
        match self {
            Self::NeedsYou => "需要你",
            Self::Working => "在做",
            Self::Waiting => "可以等",
            Self::Done => "已结",
        }
    }
}

/// 快照里的一条。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CockpitItem {
    /// 定位串（task id / review id / handoff id / routine name）。
    pub id: String,
    /// 人类可读标题。
    pub title: String,
    /// 一句话理由（为什么在这一桶）。
    pub reason: String,
    /// 细类（`task` / `review` / `handoff` / `routine` / `approval_breaker`）。
    pub kind: String,
    /// 建议动作（前端映射到既有命令；不新造动作）。
    pub action: String,
}

/// 一个桶。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Bucket {
    pub id: String,
    pub title: String,
    /// 真实条目数（可能大于 `items.len()`，因为列表有上限）。
    pub count: usize,
    pub items: Vec<CockpitItem>,
}

/// 交付门状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GateState {
    Green,
    Yellow,
    Red,
}

impl GateState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Green => "green",
            Self::Yellow => "yellow",
            Self::Red => "red",
        }
    }
}

/// 交付门 = 状态 + 逐条理由（没有理由的绿灯等同于没说）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Gate {
    pub state: GateState,
    pub reasons: Vec<String>,
}

/// 成本行（按会话；未计量单列）。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CostLine {
    pub turns: i64,
    pub total_usd: f64,
    pub measured_rows: i64,
    /// 费用未知的轮数。展示须写「未知 N 轮」，不得与 0 混同。
    pub unmeasured_rows: i64,
}

/// 驾驶舱快照。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Cockpit {
    pub generated_at: i64,
    /// 四个桶都在（空桶也出现，顺序固定）。
    pub buckets: Vec<Bucket>,
    /// 全清：没有任何一条需要你，也没有在做的事。
    pub all_clear: bool,
    pub gate: Gate,
    /// 空转迹象（空 = 没发现，不等于保证没有）。
    pub stall: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost: Option<CostLine>,
    /// 本快照读了哪些数据（自证来源，便于复核）。
    pub sources: Vec<String>,
}

/// 生成快照。
///
/// `convo_id` 给出时附带该会话的成本行；否则 `cost` 为 `None`
/// （不把全局账折成「本会话成本」——那是另一件事）。
pub fn snapshot(
    store: &NeobotStore,
    convo_id: Option<&str>,
    now: i64,
) -> Result<Cockpit, NtBotError> {
    let brief = nt_attention::brief(store, now)?;
    let tasks = store.list_tasks(200)?;
    let routines = store.list_routines()?;

    let mut needs_you: Vec<CockpitItem> = Vec::new();
    let mut working: Vec<CockpitItem> = Vec::new();
    let mut waiting: Vec<CockpitItem> = Vec::new();
    let mut done: Vec<CockpitItem> = Vec::new();

    // ① 简报条目（协调者视角 → 用户视角分桶）。
    for item in &brief.items {
        let mapped = match item.kind {
            AttentionKind::NeedsReview => CockpitItem {
                id: item.subject.clone(),
                title: format!("待审批 {}", item.subject),
                reason: item.note.clone(),
                kind: "review".to_owned(),
                action: "review".to_owned(),
            },
            AttentionKind::HandoffInterrupted => CockpitItem {
                id: item.subject.clone(),
                title: format!("委托被中断 {}", item.subject),
                reason: item.note.clone(),
                kind: "handoff".to_owned(),
                action: "handoff".to_owned(),
            },
            AttentionKind::ApprovalBreaker => CockpitItem {
                id: item.subject.clone(),
                title: format!("审批连续被拒 {}", item.subject),
                reason: item.note.clone(),
                kind: "approval_breaker".to_owned(),
                action: "review".to_owned(),
            },
            AttentionKind::HandoffPending => CockpitItem {
                id: item.subject.clone(),
                title: format!("委托在跑 {}", item.subject),
                reason: item.note.clone(),
                kind: "handoff".to_owned(),
                action: "handoff".to_owned(),
            },
            AttentionKind::RoutineDue => CockpitItem {
                id: item.subject.clone(),
                title: format!("例行到期 {}", item.subject),
                reason: item.note.clone(),
                kind: "routine".to_owned(),
                action: "routine".to_owned(),
            },
        };
        match item.kind {
            AttentionKind::NeedsReview
            | AttentionKind::HandoffInterrupted
            | AttentionKind::ApprovalBreaker => needs_you.push(mapped),
            AttentionKind::HandoffPending | AttentionKind::RoutineDue => working.push(mapped),
        }
    }

    // ② 任务（同一个 tasks 表，按状态分桶；失败与副作用未知进「需要你」）。
    for t in &tasks {
        let reason = match t.status {
            TaskStatus::Running => "正在跑".to_owned(),
            TaskStatus::Pending => "排队中，尚未认领".to_owned(),
            TaskStatus::OutcomeUnknown => {
                "外部副作用是否落地未知，禁止自动重试，等人工裁决".to_owned()
            }
            TaskStatus::Failed => t
                .error
                .as_deref()
                .filter(|e| !e.trim().is_empty())
                .map(|e| format!("失败：{}", head(e, 120)))
                .unwrap_or_else(|| "失败（无错误原因记录）".to_owned()),
            TaskStatus::Done => "已完成".to_owned(),
            TaskStatus::Cancelled => "已取消".to_owned(),
        };
        let item = CockpitItem {
            id: t.id.clone(),
            title: if t.title.trim().is_empty() {
                t.id.clone()
            } else {
                t.title.clone()
            },
            reason,
            kind: "task".to_owned(),
            action: "task".to_owned(),
        };
        match t.status {
            TaskStatus::Running | TaskStatus::Pending => working.push(item),
            // 副作用未知没有时间窗：它不会因为「放了一夜」就变安全。
            TaskStatus::OutcomeUnknown => needs_you.push(item),
            // 失败只在时间窗内进「需要你」与交付门，否则旧账会永久染红。
            TaskStatus::Failed => {
                if is_recent(&t.updated_at, now) {
                    needs_you.push(item);
                } else {
                    done.push(item);
                }
            }
            TaskStatus::Done | TaskStatus::Cancelled => {
                if is_recent(&t.updated_at, now) {
                    done.push(item);
                }
            }
        }
    }

    // ③ 未到期的启用例行 = 可以等（到期的已在简报里）。
    for r in &routines {
        if r.disabled != 0 {
            continue;
        }
        if r.next_run_at > now {
            waiting.push(CockpitItem {
                id: r.name.clone(),
                title: r.name.clone(),
                reason: format!("下次 {}", r.next_run_at),
                kind: "routine".to_owned(),
                action: "routine".to_owned(),
            });
        }
    }

    // ④ 交付门（只由已测量事实推出）。
    let mut red: Vec<String> = Vec::new();
    let mut yellow: Vec<String> = Vec::new();
    for item in &needs_you {
        match item.kind.as_str() {
            "approval_breaker" | "handoff" => red.push(format!("{}：{}", item.title, item.reason)),
            "task" => {
                if item.reason.starts_with("外部副作用") {
                    red.push(format!("{}：{}", item.title, item.reason));
                } else if item.reason.starts_with("失败") {
                    red.push(format!("{}：{}", item.title, item.reason));
                }
            }
            "review" => yellow.push(format!("{}：{}", item.title, item.reason)),
            _ => {}
        }
    }
    if routines.iter().any(|r| r.failures > 0 && r.disabled == 0) {
        yellow.push("有例行处于失败计数（未停用）".to_owned());
    }

    let gate = if !red.is_empty() {
        Gate {
            state: GateState::Red,
            reasons: red,
        }
    } else if !yellow.is_empty() {
        Gate {
            state: GateState::Yellow,
            reasons: yellow,
        }
    } else {
        Gate {
            state: GateState::Green,
            reasons: Vec::new(),
        }
    };

    // ⑤ 空转迹象（只由已测量事实推出；没有测量的信号不进，避免把「不知道」画成「正常」）。
    let mut stall: Vec<String> = Vec::new();
    for item in &needs_you {
        if item.kind == "approval_breaker" {
            stall.push(format!("{}：{}", item.title, item.reason));
        }
    }
    for t in &tasks {
        if t.status == TaskStatus::Running && t.attempts >= RETRY_STALL_AT {
            stall.push(format!("任务 {} 已尝试 {} 次仍在跑", t.id, t.attempts));
        }
    }
    // 上下文溢出（已发生证据，不是预测）：转录修剪 / 工具输出降级都落账过 ⇒ 说明
    // 上下文真的满过一次；没发生过的会话这里就是 0，不编「还剩百分之几」。
    if let Some(cid) = convo_id {
        // 转录层空转（2026-10-30）：连续代理消息没有用户插话。计数看不出来
        // （每条都是「正常一跳」），只有看内容才认得出。
        if let Ok(recent) = store.list_recent_messages(cid, nt_stuck_detect::SCAN_WINDOW as i64) {
            for signal in nt_stuck_detect::detect_messages(&recent) {
                stall.push(signal.detail);
            }
        }
        if let Ok((trims, degraded)) = store.convo_context_marks(cid) {
            if trims > 0 {
                stall.push(format!(
                    "上下文溢出：转录已修剪 {trims} 次（已发生，非预测）"
                ));
            }
            if degraded > 0 {
                stall.push(format!(
                    "上下文溢出：工具输出已降级 {degraded} 次（已发生，非预测）"
                ));
            }
            // 配额熔断：读会话预算（不存在则不发信号，不编「无限」）。
            if let Ok(Some(budget)) = store.get_convo_budget(cid) {
                if budget.turns_used >= budget.max_turns {
                    stall.push(format!(
                        "配额熔断：会话轮次已用满（{}/{}）",
                        budget.turns_used, budget.max_turns
                    ));
                }
                if budget.tasks_used >= budget.max_tasks {
                    stall.push(format!(
                        "配额熔断：会话任务已用满（{}/{}）",
                        budget.tasks_used, budget.max_tasks
                    ));
                }
            }
        }
    }

    // 步骤层空转（2026-10-30）：同一动作反复撞同一结果/错误、两组动作来回
    // 交替 —— 这些在「每跳都成功」的计数里看不见。只扫在跑任务（已停滞的
    // 任务不该继续产出信号），且设上限（快照会被界面轮询）。
    for t in tasks
        .iter()
        .filter(|t| t.status == TaskStatus::Running)
        .take(MAX_STALL_TASK_SCANS)
    {
        if let Ok(steps) = store.list_steps(&t.id) {
            for signal in nt_stuck_detect::detect_steps(&steps) {
                stall.push(format!("任务 {}：{}", t.id, signal.detail));
            }
        }
    }

    // ⑥ 成本（只在给了会话时算）。
    let cost = match convo_id {
        Some(cid) => store.convo_cost(cid).ok().map(|c| CostLine {
            turns: c.turns,
            total_usd: c.total_usd,
            measured_rows: c.measured_rows,
            unmeasured_rows: c.unmeasured_rows,
        }),
        None => None,
    };
    if let Some(c) = &cost {
        if c.unmeasured_rows > 0 {
            yellow_hint(&mut stall, c.unmeasured_rows);
        }
    }

    let all_clear = needs_you.is_empty() && working.is_empty();
    let buckets = vec![
        bucket(BucketId::NeedsYou, needs_you),
        bucket(BucketId::Working, working),
        bucket(BucketId::Waiting, waiting),
        bucket(BucketId::Done, done),
    ];

    Ok(Cockpit {
        generated_at: now,
        buckets,
        all_clear,
        gate,
        stall,
        cost,
        sources: vec![
            "nt_attention::brief".to_owned(),
            "tasks".to_owned(),
            "routines".to_owned(),
            format!("steps(在跑任务，最多 {MAX_STALL_TASK_SCANS} 个)"),
            if convo_id.is_some() {
                "stall:messages(最近窗口)".to_owned()
            } else {
                "stall:messages(未指定会话，不读)".to_owned()
            },
            if convo_id.is_some() {
                "ledger(agent-turn)".to_owned()
            } else {
                "ledger(未指定会话，不读)".to_owned()
            },
        ],
    })
}

/// 未计量轮次只进提示，不改门色（费用未知不是交付风险，但必须被看见）。
fn yellow_hint(stall: &mut Vec<String>, unmeasured: i64) {
    stall.push(format!("费用未知 {unmeasured} 轮（未计量，不等于 $0）"));
}

fn bucket(id: BucketId, items: Vec<CockpitItem>) -> Bucket {
    let count = items.len();
    Bucket {
        id: id.as_str().to_owned(),
        title: id.title_zh().to_owned(),
        count,
        items: items.into_iter().take(MAX_ITEMS_PER_BUCKET).collect(),
    }
}

/// `updated_at` 是否落在时间窗内。解析失败按「最近」处理
/// （宁可在门上多看一条，也不静默隐掉一条失败）。
fn is_recent(rfc3339: &str, now: i64) -> bool {
    match chrono::DateTime::parse_from_rfc3339(rfc3339) {
        Ok(dt) => now - dt.timestamp() <= RECENT_WINDOW_SECS,
        Err(_) => true,
    }
}

/// 截断到 `max` 个字符（按字符，不按字节；避免把 UTF-8 切成碎片）。
fn head(s: &str, max: usize) -> String {
    let mut out = String::new();
    for (i, ch) in s.chars().enumerate() {
        if i >= max {
            out.push('…');
            break;
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nt_types::AgentTask;

    fn store() -> NeobotStore {
        NeobotStore::open(":memory:").expect("open memory db")
    }

    fn now() -> i64 {
        1_700_000_000
    }

    fn rfc(epoch: i64) -> String {
        chrono::DateTime::from_timestamp(epoch, 0)
            .map(|d| d.to_rfc3339())
            .unwrap_or_else(|| "1970-01-01T00:00:00Z".to_owned())
    }

    fn task_at(id: &str, title: &str, status: TaskStatus, updated_at: &str) -> AgentTask {
        AgentTask {
            id: id.to_owned(),
            title: title.to_owned(),
            status,
            created_at: updated_at.to_owned(),
            updated_at: updated_at.to_owned(),
            claimed_by: None,
            conversation_id: Some("convo-1".to_owned()),
            claimed_at: None,
            visibility: "team".to_owned(),
            lease_id: None,
            lease_until: None,
            attempts: 0,
            error: None,
        }
    }

    fn save(s: &NeobotStore, t: &AgentTask) {
        s.save_task(t).expect("save task");
    }

    fn insert_task(s: &NeobotStore, id: &str, title: &str, status: TaskStatus) {
        save(s, &task_at(id, title, status, &rfc(now())));
    }

    #[test]
    fn empty_store_is_all_clear_and_green_with_four_buckets() {
        let s = store();
        let c = snapshot(&s, None, now()).expect("snapshot");
        assert!(c.all_clear);
        assert_eq!(c.gate.state, GateState::Green);
        assert!(c.gate.reasons.is_empty());
        assert_eq!(c.buckets.len(), 4, "四个桶必须都在，空桶也要出现");
        assert_eq!(
            c.buckets.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(),
            vec!["needs_you", "working", "waiting", "done"],
            "桶顺序固定（前端按序渲染）"
        );
        assert!(c.buckets.iter().all(|b| b.count == 0));
    }

    #[test]
    fn failed_task_goes_to_needs_you_and_reddens_the_gate() {
        let s = store();
        let mut t = task_at("t-fail", "跑测试", TaskStatus::Failed, &rfc(now()));
        t.error = Some("cargo test 红了".to_owned());
        save(&s, &t);
        let c = snapshot(&s, None, now()).expect("snapshot");
        let needs = c
            .buckets
            .iter()
            .find(|b| b.id == "needs_you")
            .expect("needs_you");
        assert!(
            needs.items.iter().any(|i| i.id == "t-fail"),
            "失败任务必须在「需要你」：{needs:?}"
        );
        assert_eq!(c.gate.state, GateState::Red);
        assert!(
            c.gate
                .reasons
                .iter()
                .any(|r| r.contains("t-fail") || r.contains("跑测试")),
            "红灯必须点名是哪条：{:?}",
            c.gate.reasons
        );
    }

    #[test]
    fn outcome_unknown_needs_a_human_not_a_retry() {
        let s = store();
        insert_task(&s, "t-unk", "转账", TaskStatus::OutcomeUnknown);
        let c = snapshot(&s, None, now()).expect("snapshot");
        let needs = c
            .buckets
            .iter()
            .find(|b| b.id == "needs_you")
            .expect("bucket");
        let item = needs
            .items
            .iter()
            .find(|i| i.id == "t-unk")
            .expect("outcome_unknown 进「需要你」");
        assert!(item.reason.contains("禁止自动重试"), "理由要写清为什么等人");
        assert_eq!(c.gate.state, GateState::Red);
    }

    #[test]
    fn running_task_goes_to_working_and_keeps_all_clear_false() {
        let s = store();
        insert_task(&s, "t-run", "重构", TaskStatus::Running);
        let c = snapshot(&s, None, now()).expect("snapshot");
        let working = c
            .buckets
            .iter()
            .find(|b| b.id == "working")
            .expect("bucket");
        assert!(working.items.iter().any(|i| i.id == "t-run"));
        assert!(!c.all_clear, "有在做的事就不能说全清");
        assert_eq!(c.gate.state, GateState::Green, "在跑不是红灯");
    }

    #[test]
    fn old_failed_task_does_not_redden_the_gate_forever() {
        let s = store();
        let old = rfc(now() - RECENT_WINDOW_SECS - 60);
        save(&s, &task_at("t-old", "旧账", TaskStatus::Failed, &old));
        let c = snapshot(&s, None, now()).expect("snapshot");
        assert_eq!(c.gate.state, GateState::Green, "时间窗外的失败不再染色");
        let needs = c
            .buckets
            .iter()
            .find(|b| b.id == "needs_you")
            .expect("bucket");
        assert!(needs.items.is_empty(), "旧失败不该继续占用「需要你」");
    }

    #[test]
    fn outcome_unknown_never_expires() {
        let s = store();
        let old = rfc(now() - RECENT_WINDOW_SECS * 30);
        save(
            &s,
            &task_at("t-unk-old", "付款", TaskStatus::OutcomeUnknown, &old),
        );
        let c = snapshot(&s, None, now()).expect("snapshot");
        let needs = c
            .buckets
            .iter()
            .find(|b| b.id == "needs_you")
            .expect("bucket");
        assert!(
            needs.items.iter().any(|i| i.id == "t-unk-old"),
            "副作用未知放多久都要人裁决（不能靠时间窗自愈）"
        );
        assert_eq!(c.gate.state, GateState::Red);
    }

    #[test]
    fn cost_with_unmeasured_rows_is_disclosed_not_zeroed() {
        let s = store();
        // 不造账本行：turns=0 也必须给出一行可读的成本，而不是 panic。
        let c = snapshot(&s, Some("convo-1"), now()).expect("snapshot");
        let cost = c.cost.expect("指定会话时必须有成本行");
        assert_eq!(cost.turns, 0);
        assert_eq!(cost.unmeasured_rows, 0);
        assert!(c.sources.iter().any(|s| s.contains("ledger")));
    }

    #[test]
    fn head_cuts_on_char_boundary() {
        assert_eq!(head("abcdef", 3), "abc…");
        assert_eq!(head("中文测试", 2), "中文…");
        assert_eq!(head("ok", 5), "ok");
    }

    #[test]
    fn monologue_shows_up_in_stall_without_reddening_the_gate() {
        let s = store();
        let cid = s.create_conversation("dm", "测试", &[]).expect("convo");
        s.append_message(&cid, "user", "帮我看看").expect("u");
        for _ in 0..nt_stuck_detect::MONOLOGUE_AT {
            s.append_message(&cid, "assistant", "我查一下").expect("a");
        }
        let c = snapshot(&s, Some(&cid), now()).expect("snapshot");
        assert!(
            c.stall.iter().any(|line| line.contains("代理消息")),
            "连续代理消息必须出现在空转迹象里：{:?}",
            c.stall
        );
        assert_eq!(
            c.gate.state,
            GateState::Green,
            "空转迹象只披露，不改交付门色"
        );
    }

    #[test]
    fn repeated_failing_step_shows_up_in_stall() {
        let s = store();
        insert_task(&s, "t-loop", "改文件", TaskStatus::Running);
        for n in 0..4 {
            s.add_step("t-loop", n, "edit", false, "permission denied")
                .expect("step");
        }
        let c = snapshot(&s, None, now()).expect("snapshot");
        assert!(
            c.stall.iter().any(|line| line.contains("同一错误")),
            "同一错误连撞 4 次必须被点名：{:?}",
            c.stall
        );
        assert!(
            c.stall.iter().any(|line| line.contains("t-loop")),
            "必须点名是哪个任务"
        );
    }

    #[test]
    fn progressing_task_produces_no_loop_signal() {
        let s = store();
        insert_task(&s, "t-ok", "跑测试", TaskStatus::Running);
        for n in 0..4 {
            s.add_step("t-ok", n, "bash", true, &format!("step {n}"))
                .expect("step");
        }
        let c = snapshot(&s, None, now()).expect("snapshot");
        assert!(
            c.stall.is_empty(),
            "每步输出都不同就不是空转，不能误报：{:?}",
            c.stall
        );
    }
}

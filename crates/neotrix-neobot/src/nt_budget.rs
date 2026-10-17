//! `nt_budget` — 轮次/任务限额（turn & task budget）。
//!
//! # 补的是什么缺口
//!
//! `NEOBOT-RUNTIME-ARCH-2026-10-10.md` §3 第 4 行：「Budgets（轮次/任务限额）⛔ 无 ——
//! 无限额 = 失控的账单」。**实测基线**（2026-10-12）：
//!
//! - `max_steps` 只管**单轮内的步数**（1..=32），且是**配置常量**，不是限额。
//! - `write_budget` 只管**字节**（单次/单轮/单任务）。
//! - `quota_limits` 只管 **provider token/cost**，按 `key_env+provider+window`。
//! - `run_local_turn` 每次都 `Uuid::new_v4()` **新建任务、`attempts: 1`** ⇒
//!   **全仓没有任何跨轮次的累计计数** —— 「一个会话跑 5000 轮」无人拦。
//!
//! ⇒ 本模块补的是**跨轮次、按会话的累计轮次/任务限额**，在**任务创建点**
//! （`nt_agent` 建 task 的唯一收敛点，所有 turn 入口都过它）强制，fail-closed。
//!
//! # 出处
//!
//! 规格判定取自 lorca 的 budgets 语义（`ARCHITECTURE.md` Subjects：预算必须**先于**
//! 工作判定被检查）。⛔ 未复制其实现。限额判据与本仓既有 fail-closed 纪律同型。

use crate::nt_error::NtBotError;
use crate::nt_store::NeobotStore;
use chrono::Utc;

/// 单会话默认轮次上限（0 = 用默认；`None` = 不限，但由入口闸兜住）。
pub const DEFAULT_MAX_TURNS_PER_CONVO: i64 = 200;
/// 单会话默认任务数上限。
pub const DEFAULT_MAX_TASKS_PER_CONVO: i64 = 500;
/// 硬上限：⛔ 任何配置不得超过这个值（NTH-A5 有界一切 —— 「不限」不是合法配置）。
pub const HARD_MAX_TURNS_PER_CONVO: i64 = 10_000;
pub const HARD_MAX_TASKS_PER_CONVO: i64 = 50_000;

/// 会话预算状态（`convo_budgets` 表 1:1）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConvoBudget {
    pub convo_id: String,
    /// 允许的轮次上限（硬上限内）。
    pub max_turns: i64,
    /// 已用轮次。
    pub turns_used: i64,
    /// 允许的任务数上限。
    pub max_tasks: i64,
    /// 已用任务数。
    pub tasks_used: i64,
}

/// 准入判定结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BudgetDecision {
    /// 准入。
    Allow,
    /// 轮次超限：已开始 {used} 轮，上限 {max}。
    TurnsExhausted { used: i64, max: i64 },
    /// 任务数超限。
    TasksExhausted { used: i64, max: i64 },
}

impl BudgetDecision {
    pub fn is_allowed(&self) -> bool {
        matches!(self, Self::Allow)
    }

    /// 面向用户的中文回执（⛔ 不用 panic/unwrap；穷举 match）。
    pub fn reason_zh(&self) -> Option<String> {
        match self {
            Self::Allow => None,
            Self::TurnsExhausted { used, max } => {
                Some(format!("本会话轮次已用满（{used}/{max}），不再开新轮次。"))
            }
            Self::TasksExhausted { used, max } => {
                Some(format!("本会话任务数已用满（{used}/{max}），不再开新任务。"))
            }
        }
    }
}

fn now_epoch() -> i64 {
    Utc::now().timestamp()
}

/// 设置某会话的预算（不存在即插入；⛔ 超硬上限拒）。
pub fn set_convo_budget(
    store: &NeobotStore,
    convo_id: &str,
    max_turns: i64,
    max_tasks: i64,
) -> Result<(), NtBotError> {
    if convo_id.trim().is_empty() {
        return Err(NtBotError::Invalid("convo_id is empty".to_owned()));
    }
    if max_turns <= 0 || max_turns > HARD_MAX_TURNS_PER_CONVO {
        return Err(NtBotError::Invalid(format!(
            "max_turns {max_turns} outside 1..={HARD_MAX_TURNS_PER_CONVO}"
        )));
    }
    if max_tasks <= 0 || max_tasks > HARD_MAX_TASKS_PER_CONVO {
        return Err(NtBotError::Invalid(format!(
            "max_tasks {max_tasks} outside 1..={HARD_MAX_TASKS_PER_CONVO}"
        )));
    }
    let existing: i64 = store.convo_budget_turns_used(convo_id)?;
    if existing == 0 {
        store.insert_convo_budget(convo_id, max_turns, max_tasks, now_epoch())?;
    } else {
        store.update_convo_budget_limits(convo_id, max_turns, max_tasks, now_epoch())?;
    }
    Ok(())
}

/// 读某会话的预算（不存在 ⇒ 返回 None）。
pub fn get_convo_budget(store: &NeobotStore, convo_id: &str) -> Result<Option<ConvoBudget>, NtBotError> {
    store.get_convo_budget(convo_id)
}

/// ⭐ **准入闸**（开新轮次前调）：先判是否还有额度，**再**允许建任务。
/// fail-closed：查不到预算行 ⇒ 用默认上限并补建（永不「查不到就放行」）。
pub fn admit_turn(store: &NeobotStore, convo_id: &str) -> Result<BudgetDecision, NtBotError> {
    // 首次进入 ⇒ 按默认上限补建预算行（幂等）。
    if store.get_convo_budget(convo_id)?.is_none() {
        store.insert_convo_budget(
            convo_id,
            DEFAULT_MAX_TURNS_PER_CONVO,
            DEFAULT_MAX_TASKS_PER_CONVO,
            now_epoch(),
        )?;
    }
    let budget = store
        .get_convo_budget(convo_id)?
        .ok_or_else(|| NtBotError::Store(format!("budget row vanished for '{convo_id}'")))?;
    if budget.turns_used >= budget.max_turns {
        return Ok(BudgetDecision::TurnsExhausted {
            used: budget.turns_used,
            max: budget.max_turns,
        });
    }
    if budget.tasks_used >= budget.max_tasks {
        return Ok(BudgetDecision::TasksExhausted {
            used: budget.tasks_used,
            max: budget.max_tasks,
        });
    }
    store.consume_turn(convo_id, now_epoch())?;
    Ok(BudgetDecision::Allow)
}

/// ⭐ **dry-run 预检**（iFixAi `--dry-run` 报价熔炼，2026-10-15）：与 `admit_turn`
/// 同判定口径，但**不建行、不消费**。无预算行 ⇒ `Ok(None)`（未知不报价：
/// `admit_turn` 为活性自动补建默认行，预检若跟着编造就是在引用不存在的配额）。
pub fn preview_turn(
    store: &NeobotStore,
    convo_id: &str,
) -> Result<Option<BudgetDecision>, NtBotError> {
    let budget = match store.get_convo_budget(convo_id)? {
        Some(b) => b,
        None => return Ok(None),
    };
    if budget.turns_used >= budget.max_turns {
        return Ok(Some(BudgetDecision::TurnsExhausted {
            used: budget.turns_used,
            max: budget.max_turns,
        }));
    }
    if budget.tasks_used >= budget.max_tasks {
        return Ok(Some(BudgetDecision::TasksExhausted {
            used: budget.tasks_used,
            max: budget.max_tasks,
        }));
    }
    Ok(Some(BudgetDecision::Allow))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store() -> NeobotStore {
        NeobotStore::open(":memory:").expect("open memory db")
    }

    #[test]
    fn defaults_bound_every_convo_on_first_turn() {
        let s = store();
        assert_eq!(admit_turn(&s, "c1").expect("admit"), BudgetDecision::Allow);
        let b = get_convo_budget(&s, "c1").expect("get").expect("row");
        assert_eq!(b.max_turns, DEFAULT_MAX_TURNS_PER_CONVO);
        assert_eq!(b.max_tasks, DEFAULT_MAX_TASKS_PER_CONVO);
        assert_eq!(b.turns_used, 1);
    }

    #[test]
    fn turns_exhausted_is_fail_closed() {
        let s = store();
        set_convo_budget(&s, "c1", 3, 500).expect("set");
        for _ in 0..3 {
            assert_eq!(admit_turn(&s, "c1").expect("admit"), BudgetDecision::Allow);
        }
        let d = admit_turn(&s, "c1").expect("admit");
        assert_eq!(d, BudgetDecision::TurnsExhausted { used: 3, max: 3 });
        assert!(!d.is_allowed());
        assert!(d.reason_zh().expect("reason").contains("轮次已用满"));
    }

    #[test]
    fn tasks_exhausted_is_fail_closed() {
        let s = store();
        // 轮次额度充足，任务额度 1
        set_convo_budget(&s, "c1", 100, 1).expect("set");
        assert_eq!(admit_turn(&s, "c1").expect("admit"), BudgetDecision::Allow);
        let d = admit_turn(&s, "c1").expect("admit");
        assert_eq!(d, BudgetDecision::TasksExhausted { used: 1, max: 1 });
        assert!(!d.is_allowed());
    }

    /// ⭐ **变异钉子**：把准入闸改成「先消费再判超限」（越界才拦）⇒ 越限那一次会被放行 ⇒ 红。
    #[test]
    fn admission_blocks_before_consuming_past_limit() {
        let s = store();
        set_convo_budget(&s, "c1", 2, 500).expect("set");
        assert_eq!(admit_turn(&s, "c1").expect("1"), BudgetDecision::Allow);
        assert_eq!(admit_turn(&s, "c1").expect("2"), BudgetDecision::Allow);
        // 第 3 次必须**不放行**，且计数**不再增长**（不能「拦了还长」）。
        let d = admit_turn(&s, "c1").expect("3");
        assert!(!d.is_allowed());
        let b = get_convo_budget(&s, "c1").expect("get").expect("row");
        assert_eq!(b.turns_used, 2, "a blocked turn must not consume budget");
    }

    #[test]
    fn out_of_range_limits_rejected() {
        let s = store();
        assert!(set_convo_budget(&s, "c1", 0, 10).is_err());
        assert!(set_convo_budget(&s, "c1", HARD_MAX_TURNS_PER_CONVO + 1, 10).is_err());
        assert!(set_convo_budget(&s, "c1", 10, 0).is_err());
        assert!(set_convo_budget(&s, "", 10, 10).is_err());
    }

    /// ⭐ 变异钉子：去掉「不存在即补建」（fail-closed）⇒ 查询失败时应报错 ⇒ 红。
    #[test]
    fn unknown_convo_gets_default_row_not_bypass() {
        let s = store();
        // 从未配置过的会话 ⇒ 仍被默认上限约束（不是「查不到就放行」）
        assert_eq!(admit_turn(&s, "fresh").expect("admit"), BudgetDecision::Allow);
        assert!(get_convo_budget(&s, "fresh").expect("get").is_some());
    }

    #[test]
    fn reset_budget_clears_counters() {
        let s = store();
        set_convo_budget(&s, "c1", 5, 5).expect("set");
        for _ in 0..5 {
            let _ = admit_turn(&s, "c1");
        }
        assert!(!admit_turn(&s, "c1").expect("exhausted").is_allowed());
        s.reset_convo_budget("c1").expect("reset");
        let b = get_convo_budget(&s, "c1").expect("get").expect("row");
        assert_eq!(b.turns_used, 0);
        assert_eq!(admit_turn(&s, "c1").expect("after reset"), BudgetDecision::Allow);
    }

    /// ⭐ **生产路径回归**：限额 1 轮时，同会话第 2 轮真被闸拦下（`TurnStatus::Blocked`）。
    /// 单测只证判据函数；这条证的是**接线**（R-P79：闸必须长在 turn 上）。
    #[test]
    fn production_turn_path_is_gated() {
        let s = store();
        let dir = crate::nt_testutil::temp_dir("budget-gate-test");
        let _ = std::fs::remove_dir_all(&dir);
        let config = crate::nt_config::NeobotConfig {
            dsh_api_url: String::new(),
            data_dir: dir.clone(),
            workspace_dir: dir.join("workspace"),
            policy_mode: crate::nt_config::PolicyMode::Enforce,
            human_has_control: false,
            max_steps: 2,
            engine: crate::nt_config::EngineKind::Echo,
            computer_allow: Vec::new(),
            computer_hosts: Vec::new(),
            extra_deny: Vec::new(),
            write_budget: crate::nt_config::default_write_budget(),
            trade_api_url: String::new(),
            ui_mode: crate::nt_config::UIMode::default(),
        };
        let convo = s
            .create_conversation("group", "budget-gate", &[])
            .expect("convo");
        set_convo_budget(&s, &convo, 1, 100).expect("budget = 1 turn");
        let engine = crate::nt_engine::LocalEchoEngine;
        // 第 1 轮：正常放行
        let first = crate::nt_agent::run_local_turn_as(
            &s,
            &config,
            &engine,
            crate::nt_policy::Actor::Person,
            "alice",
            "t1",
            "hi",
            Some(&convo),
        )
        .expect("first turn");
        assert_eq!(first, crate::nt_types::TurnStatus::Done);
        // 第 2 轮：闸拦 ⇒ Blocked，且**不消耗额度**
        let second = crate::nt_agent::run_local_turn_as(
            &s,
            &config,
            &engine,
            crate::nt_policy::Actor::Person,
            "alice",
            "t2",
            "hi again",
            Some(&convo),
        )
        .expect("second turn runs");
        assert_eq!(
            second,
            crate::nt_types::TurnStatus::Blocked,
            "budget gate must block the 2nd turn on a 1-turn budget"
        );
        let b = get_convo_budget(&s, &convo).expect("get").expect("row");
        assert_eq!(b.turns_used, 1, "a blocked turn must not consume budget");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// ⭐ **fail-closed 回归**：预算存储读不出来（此处用「表被删」制造真实错误）
    /// ⇒ turn 必须**被拒**（Blocked），⛔ 绝不因为「查不到预算就放行」。
    #[test]
    fn production_gate_fails_closed_when_budget_store_errors() {
        let s = store();
        let dir = crate::nt_testutil::temp_dir("budget-failclosed-test");
        let _ = std::fs::remove_dir_all(&dir);
        let config = crate::nt_config::NeobotConfig {
            dsh_api_url: String::new(),
            data_dir: dir.clone(),
            workspace_dir: dir.join("workspace"),
            policy_mode: crate::nt_config::PolicyMode::Enforce,
            human_has_control: false,
            max_steps: 2,
            engine: crate::nt_config::EngineKind::Echo,
            computer_allow: Vec::new(),
            computer_hosts: Vec::new(),
            extra_deny: Vec::new(),
            write_budget: crate::nt_config::default_write_budget(),
            trade_api_url: String::new(),
            ui_mode: crate::nt_config::UIMode::default(),
        };
        let convo = s
            .create_conversation("group", "fail-closed", &[])
            .expect("convo");
        // 制造真实存储错误：预算表不存在 ⇒ admit_turn 内部必然 Err。
        s.exec_raw_for_test("DROP TABLE convo_budgets")
            .expect("drop budget table");
        let engine = crate::nt_engine::LocalEchoEngine;
        let status = crate::nt_agent::run_local_turn_as(
            &s,
            &config,
            &engine,
            crate::nt_policy::Actor::Person,
            "alice",
            "t1",
            "hi",
            Some(&convo),
        )
        .expect("turn still returns a status");
        assert_eq!(
            status,
            crate::nt_types::TurnStatus::Blocked,
            "an unreadable budget must NOT let the turn through (fail-closed)"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// dry-run 预检：同口径、不消费、无行不报价。
    #[test]
    fn preview_mirrors_admit_without_consuming() {
        let s = store();
        assert_eq!(preview_turn(&s, "ghost").expect("preview"), None);
        set_convo_budget(&s, "c9", 1, 10).expect("set");
        assert_eq!(
            preview_turn(&s, "c9").expect("preview"),
            Some(BudgetDecision::Allow)
        );
        assert_eq!(
            preview_turn(&s, "c9").expect("preview again"),
            Some(BudgetDecision::Allow),
            "预检不得消费额度"
        );
        assert_eq!(admit_turn(&s, "c9").expect("admit"), BudgetDecision::Allow);
        assert_eq!(
            preview_turn(&s, "c9").expect("exhausted"),
            Some(BudgetDecision::TurnsExhausted { used: 1, max: 1 })
        );
    }
}

//! `nt_review` — 版本绑定的审批队列（review queue）领域面。
//!
//! # 它补的是什么
//!
//! [`crate::nt_panel`] 早就有**版本绑定的作答校验**（`candidate_set_version`，
//! 过期即拒）。但那份逻辑此前**零生产消费方**（`validate_answer` 的调用点全在
//! nt_panel 自己的测试里）⇒ 「有机制、无接线」。本模块补上接线的那一半：
//!
//! 1. **持久化**：待批决策进 `review_queue` 表（进程重启仍在）。
//! 2. **版本绑定进真实路径**：`decide_review` 在落终态前，用与 `validate_answer`
//!    **同一套语义**校验「作答携带的版本 == 入队时快照的版本」；对不上即
//!    `ReviewDecision::Stale`，⛔ 记 `expired` 且**不**接受选择。
//!
//! # 与 nt_panel 的分工（⛔ 不造第二套版本语义）
//!
//! - `nt_panel`：候选集**怎么校验**（含选项存在性、面板合法性）。
//! - 本模块：**队列的生命周期与持久化**（入队 / 收件箱 / 裁决 / 过期）。
//!
//! 两者共用同一条判据：**用户看到的那一版 == 落库的那一版**，否则过期。
//!
//! # 出处
//!
//! 规格判定取自 lorca 的 review queue 语义（见
//! `docs/architecture/NEOBOT-RUNTIME-ARCH-2026-10-10.md` §3 第 2 行 + lorca
//! `ARCHITECTURE.md` Subjects 的「版本绑定审批」判断）：⛔ 未复制其实现。

use crate::nt_error::NtBotError;
use crate::nt_panel::{Answer, AnswerOutcome, Panel, Reject, validate_answer};
use crate::nt_store::NeobotStore;
use crate::nt_store::nt_store_review::{
    ReviewItem, STATE_APPROVED, STATE_EXPIRED, STATE_PENDING, STATE_REJECTED,
};
use chrono::Utc;

/// 裁决结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReviewDecision {
    /// 已接受该选项。
    Accepted,
    /// ⛔ 过期：用户看到的那版已经不是当前版本（候选集已换）。
    Stale { current: u64, answered: u64 },
    /// 选项不在当前候选集里。
    NoSuchOption,
    /// 面板本身不合法（发布方 bug）⇒ 任何作答都不能接受。
    PanelInvalid(String),
    /// 该决策不在队列里（已裁决 / 不存在）。
    NotPending,
}

impl ReviewDecision {
    pub fn is_accepted(&self) -> bool {
        matches!(self, Self::Accepted)
    }
}

/// 生成 review id。
pub fn new_review_id() -> String {
    format!("review-{}", uuid::Uuid::new_v4())
}

fn now_epoch() -> i64 {
    Utc::now().timestamp()
}

/// 把一个面板入队为待批决策（**快照候选集与版本**）。
///
/// `thread_id` 把同一会话/线程的多轮决策串起来；同线程重发面板时，先
/// [`expire_thread_reviews`] 作废旧批 —— 换了一批候选，旧批必然过期。
pub fn enqueue_panel(store: &NeobotStore, panel: &Panel, thread_id: &str) -> Result<ReviewItem, NtBotError> {
    if panel.candidate_set_version == 0 {
        return Err(NtBotError::Invalid(
            "candidate_set_version must be >= 1 (0 means 'not published')".to_owned(),
        ));
    }
    let options_json = serde_json::to_string(&panel.options)
        .map_err(|e| NtBotError::Invalid(format!("options not serializable: {e}")))?;
    let item = ReviewItem {
        id: new_review_id(),
        thread_id: thread_id.to_owned(),
        panel_id: panel.id.clone(),
        kind: format!("{:?}", panel.kind).to_lowercase(),
        title: panel.title.clone(),
        version: panel.candidate_set_version,
        options_json,
        state: STATE_PENDING.to_owned(),
        created_at: now_epoch(),
        answer_option: None,
        answer_version: None,
        decided_at: None,
    };
    store.enqueue_review(&item)?;
    Ok(item)
}

/// 作废某线程的全部待批（内容换批时调用）。
pub fn expire_thread_reviews(store: &NeobotStore, thread_id: &str) -> Result<usize, NtBotError> {
    store.expire_thread_reviews(thread_id)
}

/// 审批收件箱（跨线程全部待批）。
pub fn pending_reviews(store: &NeobotStore) -> Result<Vec<ReviewItem>, NtBotError> {
    store.list_pending_reviews()
}

/// ⭐ 裁决一条待批决策（版本绑定，fail-closed）。
///
/// 流程：载入 item → 重建 `Panel`（从落库的候选 + 版本）→ 用 `validate_answer`
/// 校验 → 接受则记 approved + 选项；过期/选项不存在则记终态（expired/rejected）
/// 且**不**接受选择。⛔ 重复裁决被拒（决策是终态）。
pub fn decide_review(
    store: &NeobotStore,
    review_id: &str,
    option_id: &str,
    answered_version: u64,
    by: &str,
) -> Result<ReviewDecision, NtBotError> {
    let item = store
        .get_review(review_id)?
        .ok_or_else(|| NtBotError::Store(format!("no such review '{review_id}'")))?;
    if item.state != STATE_PENDING {
        return Ok(ReviewDecision::NotPending);
    }
    let options: Vec<crate::nt_panel::PanelOption> = serde_json::from_str(&item.options_json)
        .map_err(|e| NtBotError::Store(format!("stored options unreadable: {e}")))?;
    // 从落库快照重建面板，用**同一套** nt_panel 判据校验作答。
    let panel = Panel {
        id: item.panel_id.clone(),
        thread_id: item.thread_id.clone(),
        turn_id: review_id.to_owned(),
        candidate_set_version: item.version,
        kind: crate::nt_panel::PanelKind::Clarification,
        title: item.title.clone(),
        options,
        mode: crate::nt_panel::Mode::Live,
    };
    let answer = Answer {
        panel_id: panel.id.clone(),
        option_id: option_id.to_owned(),
        candidate_set_version: answered_version,
    };
    let outcome = validate_answer(&panel, &answer);
    let decision = match outcome {
        AnswerOutcome::Accepted => {
            store.decide_review(
                review_id,
                STATE_APPROVED,
                option_id,
                answered_version,
                now_epoch(),
            )?;
            log::info!("review '{review_id}' approved by '{by}' at version {answered_version}");
            ReviewDecision::Accepted
        }
        AnswerOutcome::Rejected(Reject::Stale { current, answered }) => {
            // 过期 ⇒ 记 expired（终态），⛔ 不接受选择。
            store.decide_review(
                review_id,
                STATE_EXPIRED,
                "",
                answered_version,
                now_epoch(),
            )?;
            ReviewDecision::Stale { current, answered }
        }
        AnswerOutcome::Rejected(Reject::NoSuchOption) => {
            store.decide_review(
                review_id,
                STATE_REJECTED,
                "",
                answered_version,
                now_epoch(),
            )?;
            ReviewDecision::NoSuchOption
        }
        AnswerOutcome::Rejected(Reject::PanelInvalid(why)) => {
            return Ok(ReviewDecision::PanelInvalid(why));
        }
        AnswerOutcome::Rejected(Reject::NoSuchPanel) => {
            return Ok(ReviewDecision::NotPending);
        }
    };
    Ok(decision)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nt_panel::{PanelKind, PanelOption};

    fn store() -> NeobotStore {
        NeobotStore::open(":memory:").expect("open memory db")
    }

    fn panel(id: &str, version: u64) -> Panel {
        Panel {
            id: id.to_owned(),
            thread_id: "t1".to_owned(),
            turn_id: "turn-1".to_owned(),
            candidate_set_version: version,
            kind: PanelKind::Clarification,
            title: format!("review {id}"),
            options: vec![
                PanelOption {
                    id: "opt-a".to_owned(),
                    label: "A".to_owned(),
                    details: Vec::new(),
                    sources: Vec::new(),
                },
                PanelOption {
                    id: "opt-b".to_owned(),
                    label: "B".to_owned(),
                    details: Vec::new(),
                    sources: Vec::new(),
                },
            ],
            mode: crate::nt_panel::Mode::Live,
        }
    }

    #[test]
    fn enqueue_then_decide_accepts_matching_version() {
        let s = store();
        let item = enqueue_panel(&s, &panel("p1", 2), "t1").expect("enqueue");
        assert_eq!(item.version, 2);
        assert_eq!(pending_reviews(&s).expect("pending").len(), 1);
        let d = decide_review(&s, &item.id, "opt-a", 2, "alice").expect("decide");
        assert_eq!(d, ReviewDecision::Accepted);
        let got = s.get_review(&item.id).expect("get").expect("row");
        assert_eq!(got.state, STATE_APPROVED);
        assert_eq!(got.answer_option.as_deref(), Some("opt-a"));
    }

    /// ⭐ **核心判据**：版本对不上 ⇒ 过期拒，⛔ 绝不静默接受。
    #[test]
    fn stale_version_is_rejected_and_marked_expired() {
        let s = store();
        let item = enqueue_panel(&s, &panel("p1", 5), "t1").expect("enqueue");
        // 用户看到的是 4，当前是 5 ⇒ 过期
        let d = decide_review(&s, &item.id, "opt-a", 4, "alice").expect("decide");
        assert_eq!(d, ReviewDecision::Stale { current: 5, answered: 4 });
        let got = s.get_review(&item.id).expect("get").expect("row");
        assert_eq!(got.state, STATE_EXPIRED);
        assert!(got.answer_option.is_none(), "stale must not record an accepted choice");
    }

    #[test]
    fn version_zero_panel_rejected() {
        let s = store();
        let err = enqueue_panel(&s, &panel("p1", 0), "t1").expect_err("v0 must be rejected");
        assert!(err.to_string().contains("candidate_set_version"));
    }

    #[test]
    fn unknown_option_rejected() {
        let s = store();
        let item = enqueue_panel(&s, &panel("p1", 1), "t1").expect("enqueue");
        let d = decide_review(&s, &item.id, "opt-zzz", 1, "alice").expect("decide");
        assert_eq!(d, ReviewDecision::NoSuchOption);
    }

    /// ⭐ 变异钉子：去掉版本比对（恒接受）⇒ 本测试必须红。
    #[test]
    fn version_binding_is_load_bearing() {
        let s = store();
        let item = enqueue_panel(&s, &panel("p1", 9), "t1").expect("enqueue");
        // 大幅过期的版本也必须被拒
        let d = decide_review(&s, &item.id, "opt-a", 1, "alice").expect("decide");
        assert!(!d.is_accepted(), "a 8-version-stale answer must not be accepted");
        assert_eq!(d, ReviewDecision::Stale { current: 9, answered: 1 });
    }

    #[test]
    fn second_decide_returns_not_pending() {
        let s = store();
        let item = enqueue_panel(&s, &panel("p1", 1), "t1").expect("enqueue");
        decide_review(&s, &item.id, "opt-a", 1, "alice").expect("first");
        let d = decide_review(&s, &item.id, "opt-b", 1, "alice").expect("second");
        assert_eq!(d, ReviewDecision::NotPending);
    }

    #[test]
    fn republishing_panel_expires_prior_batch() {
        let s = store();
        let first = enqueue_panel(&s, &panel("p1", 1), "t1").expect("enqueue");
        // 换批：作废旧批，再入新批
        let expired = expire_thread_reviews(&s, "t1").expect("expire");
        assert_eq!(expired, 1);
        let second = enqueue_panel(&s, &panel("p2", 2), "t1").expect("enqueue");
        // 旧批不可再裁决
        assert_eq!(
            decide_review(&s, &first.id, "opt-a", 1, "alice").expect("old"),
            ReviewDecision::NotPending
        );
        // 新批可裁决
        assert_eq!(
            decide_review(&s, &second.id, "opt-b", 2, "alice").expect("new"),
            ReviewDecision::Accepted
        );
    }
}
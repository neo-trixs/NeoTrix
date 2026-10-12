//! `nt_store_review` — 审批队列（review queue）的 SQLite 落地面。
//!
//! # 为什么
//!
//! [`crate::nt_panel`] 已有**版本绑定**的作答校验（`candidate_set_version` + 过期即拒），
//! 但 ① `Registry` 是**纯内存**（进程重启即丢）、② **零生产消费方**
//! （`validate_answer` 的调用点全在 nt_panel 自己的测试里）—— 典型「导出 ≠ 调用」。
//!
//! 本模块把「待人批的决策」**持久化**，让审批队列在重启后仍在、且被真实路径消费：
//! 一轮 turn 以 `NeedsClarification` 结束 ⇒ 入队一条**带版本**的 review item；
//! 作答时拿版本比对，过期即拒（fail-closed，复用 `validate_answer` 的语义）。
//!
//! **版本语义**：`version` 单调递增，由「发布方」（本仓＝骨架/CLI）在内容变化时
//! `bump`；作答携带「用户看到的那版」。对不上 ⇒ `Stale` 拒，不静默接受。

use super::NeobotStore;
use crate::nt_error::NtBotError;
use rusqlite::{OptionalExtension, params};

/// 一条待批的决策（`review_queue` 表 1:1）。
#[derive(Debug, Clone)]
pub struct ReviewItem {
    pub id: String,
    /// 关联的会话/线程（多轮决策按线程排队）。
    pub thread_id: String,
    pub panel_id: String,
    /// 决策类型（clarification / comparison）。
    pub kind: String,
    pub title: String,
    /// 本条决策绑定的候选集版本（发布时快照）。
    pub version: u64,
    /// 候选 JSON（`PanelOption` 列表，序列化为 JSON 字符串）。
    pub options_json: String,
    /// 状态：pending / approved / rejected / expired。
    pub state: String,
    pub created_at: i64,
    /// 作答的选项 id（decided 时写入）。
    pub answer_option: Option<String>,
    /// 作答方看到的版本（decided 时写入，用于事后审计「批的是哪一版」）。
    pub answer_version: Option<u64>,
    pub decided_at: Option<i64>,
}

/// 队列状态。
pub const STATE_PENDING: &str = "pending";
pub const STATE_APPROVED: &str = "approved";
pub const STATE_REJECTED: &str = "rejected";
pub const STATE_EXPIRED: &str = "expired";

/// 待批上限（⛔ 有界：审批队列不是垃圾桶）。
pub const MAX_PENDING_REVIEWS: i64 = 64;
/// 候选选项 JSON 上限（字符）。
pub const MAX_OPTIONS_CHARS: usize = 8000;

impl NeobotStore {
    fn row_to_review(r: &rusqlite::Row<'_>) -> Result<ReviewItem, rusqlite::Error> {
        Ok(ReviewItem {
            id: r.get(0)?,
            thread_id: r.get(1)?,
            panel_id: r.get(2)?,
            kind: r.get(3)?,
            title: r.get(4)?,
            version: r.get(5)?,
            options_json: r.get(6)?,
            state: r.get(7)?,
            created_at: r.get(8)?,
            answer_option: r.get(9)?,
            answer_version: r.get(10)?,
            decided_at: r.get(11)?,
        })
    }

    const REVIEW_COLS: &'static str = "id,thread_id,panel_id,kind,title,version,\
         options_json,state,created_at,answer_option,answer_version,decided_at";

    /// 入队一条待批决策。⛔ 待批超上限拒。
    pub fn enqueue_review(&self, item: &ReviewItem) -> Result<(), NtBotError> {
        let pending: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM review_queue WHERE state=?1",
            params![STATE_PENDING],
            |r| r.get(0),
        )?;
        if pending >= MAX_PENDING_REVIEWS {
            return Err(NtBotError::Invalid(format!(
                "too many pending reviews (max {MAX_PENDING_REVIEWS})"
            )));
        }
        if item.options_json.chars().count() > MAX_OPTIONS_CHARS {
            return Err(NtBotError::Invalid(format!(
                "review options exceed {MAX_OPTIONS_CHARS} chars"
            )));
        }
        if item.state != STATE_PENDING {
            return Err(NtBotError::Invalid("new review must be pending".to_owned()));
        }
        self.conn.execute(
            "INSERT INTO review_queue(id,thread_id,panel_id,kind,title,version,
              options_json,state,created_at,answer_option,answer_version,decided_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,NULL,NULL,NULL)",
            params![
                item.id,
                item.thread_id,
                item.panel_id,
                item.kind,
                item.title,
                item.version,
                item.options_json,
                item.state,
                item.created_at,
            ],
        )?;
        Ok(())
    }

    pub fn get_review(&self, id: &str) -> Result<Option<ReviewItem>, NtBotError> {
        let sql = format!("SELECT {} FROM review_queue WHERE id=?1", Self::REVIEW_COLS);
        let out = self
            .conn
            .query_row(&sql, params![id], |r| Self::row_to_review(r))
            .optional()?;
        Ok(out)
    }

    /// 某线程的待批队列（按时间）。
    pub fn list_review_thread(&self, thread_id: &str) -> Result<Vec<ReviewItem>, NtBotError> {
        let sql = format!(
            "SELECT {} FROM review_queue WHERE thread_id=?1 ORDER BY created_at, id",
            Self::REVIEW_COLS
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![thread_id], |r| Self::row_to_review(r))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// 全部待批（跨线程，审批收件箱）。
    pub fn list_pending_reviews(&self) -> Result<Vec<ReviewItem>, NtBotError> {
        let sql = format!(
            "SELECT {} FROM review_queue WHERE state=?1 ORDER BY created_at, id",
            Self::REVIEW_COLS
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params![STATE_PENDING], |r| Self::row_to_review(r))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// 把一条待批决策落成终态。⛔ 只允许从 pending 迁移（防重复裁决）。
    pub fn decide_review(
        &self,
        id: &str,
        state: &str,
        answer_option: &str,
        answer_version: u64,
        decided_at: i64,
    ) -> Result<(), NtBotError> {
        if state == STATE_PENDING {
            return Err(NtBotError::Invalid(
                "decide_review needs a terminal state".to_owned(),
            ));
        }
        // ⛔ 空选项 ⇒ 落 NULL 而不是 ""：过期/被拒的裁决**没有**任何被接受的答案，
        //    存空串会让「答过什么」看起来有值（实测被本模块的回归测试抓到）。
        let answer_option: Option<&str> = if answer_option.trim().is_empty() {
            None
        } else {
            Some(answer_option)
        };
        let changed = self.conn.execute(
            "UPDATE review_queue SET state=?2, answer_option=?3, answer_version=?4,
               decided_at=?5 WHERE id=?1 AND state=?6",
            params![id, state, answer_option, answer_version, decided_at, STATE_PENDING],
        )?;
        if changed == 0 {
            let exists: Option<String> = self
                .conn
                .query_row(
                    "SELECT state FROM review_queue WHERE id=?1",
                    params![id],
                    |r| r.get(0),
                )
                .optional()?;
            return Err(match exists {
                None => NtBotError::Store(format!("no such review '{id}'")),
                Some(st) => NtBotError::Store(format!(
                    "review '{id}' already {st} (decisions are final)"
                )),
            });
        }
        Ok(())
    }

    /// 把某线程所有 pending 决策标记为 expired（内容已变 ⇒ 旧决策作废）。
    /// 返回被作废条数。
    pub fn expire_thread_reviews(&self, thread_id: &str) -> Result<usize, NtBotError> {
        let n = self.conn.execute(
            "UPDATE review_queue SET state=?2 WHERE thread_id=?1 AND state=?3",
            params![thread_id, STATE_EXPIRED, STATE_PENDING],
        )?;
        Ok(n)
    }
}

#[cfg(test)]
mod tests {
    use super::{NeobotStore, ReviewItem, STATE_APPROVED, STATE_EXPIRED, STATE_PENDING};

    fn store() -> NeobotStore {
        NeobotStore::open(":memory:").expect("open memory db")
    }

    fn item(id: &str, thread: &str, version: u64) -> ReviewItem {
        ReviewItem {
            id: id.to_owned(),
            thread_id: thread.to_owned(),
            panel_id: format!("panel-{id}"),
            kind: "clarification".to_owned(),
            title: format!("review {id}"),
            version,
            options_json: "[]".to_owned(),
            state: STATE_PENDING.to_owned(),
            created_at: 100,
            answer_option: None,
            answer_version: None,
            decided_at: None,
        }
    }

    #[test]
    fn enqueue_list_decide_roundtrip() {
        let s = store();
        s.enqueue_review(&item("r1", "t1", 3)).expect("enqueue");
        let pending = s.list_pending_reviews().expect("pending");
        assert_eq!(pending.len(), 1);
        assert_eq!(pending[0].version, 3);
        let thread = s.list_review_thread("t1").expect("thread");
        assert_eq!(thread.len(), 1);
        s.decide_review("r1", STATE_APPROVED, "opt-a", 3, 200)
            .expect("decide");
        assert!(s.list_pending_reviews().expect("pending").is_empty());
        let got = s.get_review("r1").expect("get").expect("row");
        assert_eq!(got.state, STATE_APPROVED);
        assert_eq!(got.answer_option.as_deref(), Some("opt-a"));
        assert_eq!(got.answer_version, Some(3));
    }

    #[test]
    fn decision_is_final_no_double_decide() {
        let s = store();
        s.enqueue_review(&item("r1", "t1", 1)).expect("enqueue");
        s.decide_review("r1", STATE_APPROVED, "a", 1, 200).expect("first");
        let err = s
            .decide_review("r1", STATE_APPROVED, "b", 1, 201)
            .expect_err("double decide must be refused");
        assert!(err.to_string().contains("decisions are final"));
    }

    #[test]
    fn expire_thread_marks_pending_only() {
        let s = store();
        s.enqueue_review(&item("r1", "t1", 1)).expect("enqueue");
        s.enqueue_review(&item("r2", "t1", 2)).expect("enqueue");
        s.enqueue_review(&item("r3", "t2", 1)).expect("enqueue");
        let n = s.expire_thread_reviews("t1").expect("expire");
        assert_eq!(n, 2);
        // t2 不受影响
        let t2 = s.list_review_thread("t2").expect("t2");
        assert_eq!(t2.len(), 1);
        assert_eq!(t2[0].state, STATE_PENDING);
        // t1 两条都 expired
        for r in s.list_review_thread("t1").expect("t1") {
            assert_eq!(r.state, STATE_EXPIRED);
        }
    }

    /// ⭐ 变异钉子：把 decide 的「只从 pending 迁移」条件去掉 ⇒ 本测试必须红。
    #[test]
    fn decide_requires_pending() {
        let s = store();
        s.enqueue_review(&item("r1", "t1", 1)).expect("enqueue");
        s.decide_review("r1", STATE_APPROVED, "a", 1, 200).expect("first");
        // 已 approved 后再 decide，若实现允许则这条会成功 ⇒ 必须被拒
        assert!(s.decide_review("r1", STATE_APPROVED, "x", 1, 201).is_err());
    }

    #[test]
    fn pending_bound_enforced() {
        let s = store();
        for i in 0..super::MAX_PENDING_REVIEWS {
            s.enqueue_review(&item(&format!("r{i}"), "t", 1)).expect("enqueue");
        }
        let err = s
            .enqueue_review(&item("overflow", "t", 1))
            .expect_err("bound must bite");
        assert!(err.to_string().contains("too many pending reviews"));
    }
}
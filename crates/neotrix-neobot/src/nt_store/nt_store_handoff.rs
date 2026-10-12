//! `nt_store_handoff` — 持久委托的 SQLite 落地面（契约 + attempts）。

use super::NeobotStore;
use crate::nt_error::NtBotError;
use crate::nt_handoff::{Handoff, HandoffAttempt, HandoffReport, HandoffState, MAX_ATTEMPTS_PER_HANDOFF};
use rusqlite::params;

impl NeobotStore {
    /// 插入一条委托契约。
    pub fn insert_handoff(&self, handoff: &Handoff) -> Result<(), NtBotError> {
        self.conn.execute(
            "INSERT INTO handoffs(id,origin_job_id,task_id,requester,expected_output,
              acceptance_criteria,hop,hop_max,state,created_at,updated_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11)",
            params![
                handoff.id,
                handoff.origin_job_id,
                handoff.task_id,
                handoff.requester,
                handoff.expected_output,
                handoff.acceptance_criteria,
                handoff.hop,
                handoff.hop_max,
                handoff.state.as_str(),
                handoff.created_at,
                handoff.updated_at,
            ],
        )?;
        Ok(())
    }

    fn row_to_handoff(r: &rusqlite::Row<'_>) -> Result<Handoff, rusqlite::Error> {
        let state_raw: String = r.get(8)?;
        Ok(Handoff {
            id: r.get(0)?,
            origin_job_id: r.get(1)?,
            task_id: r.get(2)?,
            requester: r.get(3)?,
            expected_output: r.get(4)?,
            acceptance_criteria: r.get(5)?,
            hop: r.get(6)?,
            hop_max: r.get(7)?,
            state: HandoffState::parse(&state_raw).unwrap_or(HandoffState::QueuedLocal),
            created_at: r.get(9)?,
            updated_at: r.get(10)?,
        })
    }

    const HANDOFF_COLS: &'static str = "id,origin_job_id,task_id,requester,expected_output,\
         acceptance_criteria,hop,hop_max,state,created_at,updated_at";

    pub fn get_handoff(&self, id: &str) -> Result<Option<Handoff>, NtBotError> {
        let sql = format!("SELECT {} FROM handoffs WHERE id=?1", Self::HANDOFF_COLS);
        let out = self
            .conn
            .query_row(&sql, params![id], |r| Self::row_to_handoff(r))
            .ok();
        Ok(out)
    }

    pub fn list_handoffs(&self, state: Option<HandoffState>) -> Result<Vec<Handoff>, NtBotError> {
        let cols = Self::HANDOFF_COLS;
        match state {
            None => {
                let sql = format!("SELECT {cols} FROM handoffs ORDER BY created_at DESC, id DESC");
                let mut stmt = self.conn.prepare(&sql)?;
                let rows = stmt.query_map([], |r| Self::row_to_handoff(r))?;
                let mut out = Vec::new();
                for row in rows {
                    out.push(row?);
                }
                Ok(out)
            }
            Some(st) => {
                let sql =
                    format!("SELECT {cols} FROM handoffs WHERE state=?1 ORDER BY created_at DESC, id DESC");
                let mut stmt = self.conn.prepare(&sql)?;
                let rows = stmt.query_map(params![st.as_str()], |r| Self::row_to_handoff(r))?;
                let mut out = Vec::new();
                for row in rows {
                    out.push(row?);
                }
                Ok(out)
            }
        }
    }

    /// 未终结委托数（有界判据）。
    pub fn count_open_handoffs(&self) -> Result<i64, NtBotError> {
        let n = self.conn.query_row(
            "SELECT COUNT(*) FROM handoffs WHERE state != ?1",
            params![HandoffState::Finished.as_str()],
            |r| r.get::<_, i64>(0),
        )?;
        Ok(n)
    }

    pub fn count_attempts(&self, handoff_id: &str) -> Result<i64, NtBotError> {
        let n = self.conn.query_row(
            "SELECT COUNT(*) FROM handoff_attempts WHERE handoff_id=?1",
            params![handoff_id],
            |r| r.get::<_, i64>(0),
        )?;
        Ok(n)
    }

    /// 迁移投递状态（非终态才允许改）。
    pub fn set_handoff_state(
        &self,
        id: &str,
        state: HandoffState,
        now_epoch: i64,
    ) -> Result<(), NtBotError> {
        let changed = self.conn.execute(
            "UPDATE handoffs SET state=?2, updated_at=?3 WHERE id=?1 AND state != ?4",
            params![id, state.as_str(), now_epoch, HandoffState::Finished.as_str()],
        )?;
        if changed == 0 {
            // 区分「不存在」与「已终结」两种失败原因（错误文本可操作）。
            let exists: Option<String> = self
                .conn
                .query_row(
                    "SELECT state FROM handoffs WHERE id=?1",
                    params![id],
                    |r| r.get(0),
                )
                .ok();
            return Err(match exists {
                None => NtBotError::Store(format!("no such handoff '{id}'")),
                Some(st) if HandoffState::parse(&st).map(|s| s.is_terminal()).unwrap_or(false) => {
                    NtBotError::Store(format!("handoff '{id}' is terminal; refusing to reopen"))
                }
                Some(st) => NtBotError::Store(format!(
                    "handoff '{id}' state transition refused (from '{st}')"
                )),
            });
        }
        Ok(())
    }

    /// 终结一条委托。
    pub fn finish_handoff(
        &self,
        id: &str,
        _report: HandoffReport,
        now_epoch: i64,
    ) -> Result<(), NtBotError> {
        self.set_handoff_state(id, HandoffState::Finished, now_epoch)
    }

    /// 把委托挂到父任务（报告可进任务证据）。
    pub fn attach_handoff_task(&self, id: &str, task_id: &str) -> Result<(), NtBotError> {
        let changed = self.conn.execute(
            "UPDATE handoffs SET task_id=?2, updated_at=?3 WHERE id=?1",
            params![id, task_id, crate::nt_handoff::now_epoch()],
        )?;
        if changed == 0 {
            return Err(NtBotError::Store(format!("no such handoff '{id}'")));
        }
        Ok(())
    }

    pub fn insert_attempt(&self, attempt: &HandoffAttempt) -> Result<(), NtBotError> {
        self.conn.execute(
            "INSERT INTO handoff_attempts(id,handoff_id,state,summary,evidence_ref,
              started_at,finished_at) VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![
                attempt.id,
                attempt.handoff_id,
                attempt.state,
                attempt.summary,
                attempt.evidence_ref,
                attempt.started_at,
                attempt.finished_at,
            ],
        )?;
        Ok(())
    }

    fn row_to_attempt(r: &rusqlite::Row<'_>) -> Result<HandoffAttempt, rusqlite::Error> {
        Ok(HandoffAttempt {
            id: r.get(0)?,
            handoff_id: r.get(1)?,
            state: r.get(2)?,
            summary: r.get(3)?,
            evidence_ref: r.get(4)?,
            started_at: r.get(5)?,
            finished_at: r.get(6)?,
        })
    }

    /// 该委托的 attempts（按开始时间）。
    pub fn list_attempts(&self, handoff_id: &str) -> Result<Vec<HandoffAttempt>, NtBotError> {
        let mut stmt = self.conn.prepare(
            "SELECT id,handoff_id,state,summary,evidence_ref,started_at,finished_at
             FROM handoff_attempts WHERE handoff_id=?1 ORDER BY started_at, id",
        )?;
        let rows = stmt.query_map(params![handoff_id], |r| Self::row_to_attempt(r))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// ⭐ 重启恢复的取证点：`finished_at=0` 且所属委托非终态 ⇒ 上次进程被杀时卡在这里。
    /// ⛔ 这里**不**改任何状态，只返回证据；改状态由 `nt_handoff::recover_interrupted_handoffs`
    /// 显式执行（保证「恢复」这个动作在审计/日志里可见，而不是查询副作用）。
    pub fn interrupted_attempts(&self) -> Result<Vec<HandoffAttempt>, NtBotError> {
        let mut stmt = self.conn.prepare(
            "SELECT a.id,a.handoff_id,a.state,a.summary,a.evidence_ref,a.started_at,a.finished_at
             FROM handoff_attempts a JOIN handoffs h ON h.id=a.handoff_id
             WHERE a.finished_at=0 AND h.state != ?1
             ORDER BY a.started_at, a.id",
        )?;
        let rows = stmt.query_map(params![HandoffState::Finished.as_str()], |r| Self::row_to_attempt(r))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// 落一次 attempt 的终态报告。
    pub fn finish_attempt(
        &self,
        attempt_id: &str,
        report: HandoffReport,
        summary: &str,
        evidence_ref: &str,
        now_epoch: i64,
    ) -> Result<(), NtBotError> {
        let summary: String = summary.chars().take(crate::nt_handoff::MAX_SUMMARY_CHARS).collect();
        let changed = self.conn.execute(
            "UPDATE handoff_attempts SET state=?2, summary=?3, evidence_ref=?4, finished_at=?5
             WHERE id=?1",
            params![attempt_id, report.as_str(), summary, evidence_ref, now_epoch],
        )?;
        if changed == 0 {
            return Err(NtBotError::Store(format!("no such attempt '{attempt_id}'")));
        }
        Ok(())
    }

    /// 委托的可观测摘要（CLI/循环层用）。
    pub fn handoff_summary(&self, id: &str) -> Result<Option<String>, NtBotError> {
        let handoff = self.get_handoff(id)?;
        let Some(handoff) = handoff else { return Ok(None) };
        let attempts = self.list_attempts(id)?;
        let last = attempts.last().map(|a| format!("{}@{}", a.state, a.summary));
        Ok(Some(format!(
            "{} [{}] hop={}/{} attempts={} last={}",
            handoff.id,
            handoff.state.as_str(),
            handoff.hop,
            handoff.hop_max,
            attempts.len(),
            last.unwrap_or_else(|| "-".to_owned()),
        )))
    }

    /// attempts 上限判据的公开读点（测试/审计用）。
    pub fn attempts_under_cap(&self, handoff_id: &str) -> Result<bool, NtBotError> {
        Ok(self.count_attempts(handoff_id)? < MAX_ATTEMPTS_PER_HANDOFF)
    }
}
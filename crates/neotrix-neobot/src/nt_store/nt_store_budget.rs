//! `nt_store_budget` — 会话级轮次/任务限额的落地面。

use super::NeobotStore;
use crate::nt_error::NtBotError;
use crate::nt_budget::ConvoBudget;
use rusqlite::{OptionalExtension, params};

impl NeobotStore {
    fn row_to_budget(r: &rusqlite::Row<'_>) -> Result<ConvoBudget, rusqlite::Error> {
        Ok(ConvoBudget {
            convo_id: r.get(0)?,
            max_turns: r.get(1)?,
            turns_used: r.get(2)?,
            max_tasks: r.get(3)?,
            tasks_used: r.get(4)?,
        })
    }

    /// 首次插入预算行。
    pub fn insert_convo_budget(
        &self,
        convo_id: &str,
        max_turns: i64,
        max_tasks: i64,
        now_epoch: i64,
    ) -> Result<(), NtBotError> {
        self.conn.execute(
            "INSERT INTO convo_budgets(convo_id,max_turns,turns_used,max_tasks,tasks_used,
              created_at,updated_at) VALUES(?1,?2,0,?3,0,?4,?4)",
            params![convo_id, max_turns, max_tasks, now_epoch],
        )?;
        Ok(())
    }

    pub fn get_convo_budget(&self, convo_id: &str) -> Result<Option<ConvoBudget>, NtBotError> {
        let out = self
            .conn
            .query_row(
                "SELECT convo_id,max_turns,turns_used,max_tasks,tasks_used
                 FROM convo_budgets WHERE convo_id=?1",
                params![convo_id],
                |r| Self::row_to_budget(r),
            )
            .optional()?;
        Ok(out)
    }

    /// 只读「已用轮次」（`set_convo_budget` 用它判存在性）。
    pub fn convo_budget_turns_used(&self, convo_id: &str) -> Result<i64, NtBotError> {
        let n: Option<i64> = self
            .conn
            .query_row(
                "SELECT turns_used FROM convo_budgets WHERE convo_id=?1",
                params![convo_id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(n.unwrap_or(0))
    }

    /// 改限额（不碰计数）。
    pub fn update_convo_budget_limits(
        &self,
        convo_id: &str,
        max_turns: i64,
        max_tasks: i64,
        now_epoch: i64,
    ) -> Result<(), NtBotError> {
        let changed = self.conn.execute(
            "UPDATE convo_budgets SET max_turns=?2, max_tasks=?3, updated_at=?4 WHERE convo_id=?1",
            params![convo_id, max_turns, max_tasks, now_epoch],
        )?;
        if changed == 0 {
            return Err(NtBotError::Store(format!("no budget row for '{convo_id}'")));
        }
        Ok(())
    }

    /// 消费一次轮次 + 一次任务（准入通过后才调）。
    /// ⛔ **不在此处判上限**（那是 `nt_budget::admit_turn` 的事，判据与消费分离，
    ///    避免「先消费再发现超限」把额度吃掉）。
    pub fn consume_turn(&self, convo_id: &str, now_epoch: i64) -> Result<(), NtBotError> {
        let changed = self.conn.execute(
            "UPDATE convo_budgets SET turns_used=turns_used+1, tasks_used=tasks_used+1,
               updated_at=?2 WHERE convo_id=?1",
            params![convo_id, now_epoch],
        )?;
        if changed == 0 {
            return Err(NtBotError::Store(format!("no budget row for '{convo_id}'")));
        }
        Ok(())
    }

    /// 清零计数（人工重置；限额保留）。
    pub fn reset_convo_budget(&self, convo_id: &str) -> Result<(), NtBotError> {
        let changed = self.conn.execute(
            "UPDATE convo_budgets SET turns_used=0, tasks_used=0 WHERE convo_id=?1",
            params![convo_id],
        )?;
        if changed == 0 {
            return Err(NtBotError::Store(format!("no budget row for '{convo_id}'")));
        }
        Ok(())
    }

    /// 所有预算行（CLI 报表）。
    pub fn list_convo_budgets(&self) -> Result<Vec<ConvoBudget>, NtBotError> {
        let mut stmt = self.conn.prepare(
            "SELECT convo_id,max_turns,turns_used,max_tasks,tasks_used
             FROM convo_budgets ORDER BY convo_id",
        )?;
        let rows = stmt.query_map([], |r| Self::row_to_budget(r))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::NeobotStore;

    fn store() -> NeobotStore {
        NeobotStore::open(":memory:").expect("open memory db")
    }

    #[test]
    fn consume_increments_both_counters() {
        let s = store();
        s.insert_convo_budget("c1", 10, 20, 100).expect("insert");
        s.consume_turn("c1", 101).expect("consume");
        s.consume_turn("c1", 102).expect("consume");
        let b = s.get_convo_budget("c1").expect("get").expect("row");
        assert_eq!(b.turns_used, 2);
        assert_eq!(b.tasks_used, 2);
    }

    #[test]
    fn consume_on_missing_row_is_error_not_silent_insert() {
        let s = store();
        let err = s.consume_turn("nope", 100).expect_err("missing row must error");
        assert!(err.to_string().contains("no budget row"));
    }

    #[test]
    fn limits_update_preserves_counters() {
        let s = store();
        s.insert_convo_budget("c1", 10, 20, 100).expect("insert");
        s.consume_turn("c1", 101).expect("consume");
        s.update_convo_budget_limits("c1", 99, 88, 102).expect("update");
        let b = s.get_convo_budget("c1").expect("get").expect("row");
        assert_eq!(b.max_turns, 99);
        assert_eq!(b.turns_used, 1, "limit change must not reset usage");
    }

    #[test]
    fn reset_requires_existing_row() {
        let s = store();
        assert!(s.reset_convo_budget("ghost").is_err());
        s.insert_convo_budget("c1", 5, 5, 100).expect("insert");
        s.reset_convo_budget("c1").expect("reset");
    }
}
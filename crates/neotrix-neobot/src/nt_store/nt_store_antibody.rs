//! `nt_store_antibody` — 认领簿落盘（WIRE-2）：跨进程 fix 可见。
//!
//! 内存 `ClaimBook` 随进程死亡；gateway 与 neocli/ACP worker 同库不同进程时，
//! fix 必须经 SQLite 中转。本文件只做行集整存整取（save 整表 REPLACE，load
//! 全读）；合并语义（last-write-wins？认领冲突？）不在此做 —— 调用方（gateway
//! 启动期）先 load 再 restore，写回整快照。并发写冲突随后再立票。

use super::NeobotStore;
use crate::nt_antibody::{ClaimRow, ClaimRowState};
use crate::nt_error::NtBotError;
use rusqlite::params;

impl NeobotStore {
    /// 整存认领簿快照（幂等：同指纹 REPLACE，不同进程先后写以最后一次为准）。
    pub fn save_claims(&self, rows: &[ClaimRow]) -> Result<(), NtBotError> {
        for row in rows {
            self.conn.execute(
                "INSERT INTO antibody_claims(fingerprint,owner,state,fix,updated_at)
                 VALUES(?1,?2,?3,?4,?5)
                 ON CONFLICT(fingerprint) DO UPDATE SET
                   owner=excluded.owner, state=excluded.state,
                   fix=excluded.fix, updated_at=excluded.updated_at",
                params![
                    row.fingerprint,
                    row.owner,
                    row.state.as_str(),
                    row.fix,
                    chrono::Utc::now().to_rfc3339(),
                ],
            )?;
        }
        Ok(())
    }

    /// 全读认领簿（未知 state 串整批拒收 —— 由 `ClaimBook::restore` 判，
    /// 此处只做字面搬运，不提前解释）。
    pub fn load_claims(&self) -> Result<Vec<ClaimRow>, NtBotError> {
        let mut stmt = self.conn.prepare(
            "SELECT fingerprint,owner,state,fix FROM antibody_claims ORDER BY fingerprint",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, Option<String>>(3)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (fingerprint, owner, state_raw, fix) = row?;
            let state = ClaimRowState::parse(&state_raw).ok_or_else(|| {
                rusqlite::Error::InvalidColumnName(format!(
                    "antibody: unknown claim state {state_raw:?}"
                ))
            })?;
            out.push(ClaimRow {
                fingerprint,
                owner,
                state,
                fix,
            });
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nt_antibody::ClaimBook;

    /// WIRE-2 接线守门：claim → fix → save → load → restore，全链行为不变。
    ///
    /// 变异：save 丢 fix 列（或 load 错位）⇒ restore 后 `fix_for` 为空红；
    /// snapshot 排序去掉 ⇒ 本用例多行时顺序红（此处刻意注两行）。
    #[test]
    fn claims_survive_a_process_restart() {
        let store = NeobotStore::open(":memory:").expect("open");
        let mut book = ClaimBook::new();
        assert_eq!(
            book.claim("fp-b", "peer-1"),
            crate::nt_antibody::ClaimOutcome::Claimed
        );
        assert_eq!(
            book.claim("fp-a", "me"),
            crate::nt_antibody::ClaimOutcome::Claimed
        );
        book.record_fix("fp-a", "me", "重启服务").expect("fix");
        book.mark_wontfix("fp-b", "peer-1").expect("wontfix");

        store.save_claims(&book.snapshot()).expect("save");
        // 模拟重启：内存簿丢掉，只剩库。
        drop(book);
        let rows = store.load_claims().expect("load");
        assert_eq!(rows.len(), 2, "应整存整取两行：{rows:?}");
        assert_eq!(rows[0].fingerprint, "fp-a", "应按指纹排序：{rows:?}");
        let reborn = ClaimBook::restore(&rows).expect("restore");
        assert_eq!(reborn.fix_for("fp-a"), Some("重启服务"));
        assert_eq!(reborn.fix_for("fp-b"), None);
        assert_eq!(reborn.diagnosing_by("fp-a"), None);
        assert_eq!(reborn.diagnosing_by("fp-b"), None);
        // wontfix 占位仍在：后来者认领同一指纹应被指向原主。
        let mut reborn = reborn;
        assert_eq!(
            reborn.claim("fp-b", "late"),
            crate::nt_antibody::ClaimOutcome::PeerOnIt {
                who: "peer-1".to_owned()
            }
        );
    }

    /// 脏行 fail-closed：state 串非三字面 ⇒ load 整批拒收（不静默丢一半）。
    #[test]
    fn unknown_claim_state_is_rejected() {
        let store = NeobotStore::open(":memory:").expect("open");
        store
            .conn
            .execute(
                "INSERT INTO antibody_claims(fingerprint,owner,state,fix,updated_at)
                 VALUES('fp-x','ghost','haunted',NULL,'t')",
                [],
            )
            .expect("inject");
        assert!(store.load_claims().is_err());
    }
}

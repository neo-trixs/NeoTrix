//! `nt_store_antibody` — 认领簿落盘（WIRE-2）：跨进程 fix 可见。
//!
//! 内存 `ClaimBook` 随进程死亡；gateway 与 neocode/ACP worker 同库不同进程时，
//! fix 必须经 SQLite 中转。本文件只做行集整存整取（save 整表 REPLACE，load
//! 全读）。并发语义判死：**后写赢**（同指纹后来居上；认领冲突不合并、不报错 ——
//! 认领是"谁在诊"的软状态，错方向的代价只是一次重复诊断，
//! 为它加锁/版本号的复杂度不值。调用方（gateway 启动期）先 load 再 restore。）

use super::NeobotStore;
use crate::nt_antibody::{ClaimRow, ClaimRowState, GateRow, GateVerdict};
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

    /// 整存门集合快照（幂等 REPLACE；与 claims 同并发语义：后写赢，见模块头）。
    pub fn save_review_gate(&self, rows: &[GateRow]) -> Result<(), NtBotError> {
        for row in rows {
            self.conn.execute(
                "INSERT INTO review_gate(fingerprint,verdict,updated_at)
                 VALUES(?1,?2,?3)
                 ON CONFLICT(fingerprint) DO UPDATE SET
                   verdict=excluded.verdict, updated_at=excluded.updated_at",
                params![
                    row.fingerprint,
                    row.verdict.as_str(),
                    chrono::Utc::now().to_rfc3339(),
                ],
            )?;
        }
        Ok(())
    }

    /// 全读门集合（未知裁决整批拒收）。
    pub fn load_review_gate(&self) -> Result<Vec<GateRow>, NtBotError> {
        let mut stmt = self.conn.prepare(
            "SELECT fingerprint,verdict FROM review_gate ORDER BY fingerprint",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (fingerprint, verdict_raw) = row?;
            let verdict = GateVerdict::parse(&verdict_raw).ok_or_else(|| {
                rusqlite::Error::InvalidColumnName(format!(
                    "antibody: unknown gate verdict {verdict_raw:?}"
                ))
            })?;
            out.push(GateRow { fingerprint, verdict });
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

    /// T6 残留守门：门集合三态 save→load→restore 全链不变 + 未知裁决拒收。
    /// 变异：save 丢一集 ⇒ restore 后可见性翻转红；parse 恒 None ⇒ 全红。
    #[test]
    fn review_gate_survives_restart() {
        use crate::nt_antibody::ReviewGate;
        let store = NeobotStore::open(":memory:").expect("open");
        let mut gate = ReviewGate::new();
        let entry = |fp: &str| crate::nt_antibody::MemoryEntry {
            fingerprint: fp.to_owned(),
            title: fp.to_owned(),
            fix: Some("fix".to_owned()),
            wontfix: false,
            trust: crate::nt_antibody::EntryTrust::Imported,
        };
        gate.import(&entry("fp-held"));
        gate.allow("fp-allowed");
        gate.reject("fp-rejected");
        store.save_review_gate(&gate.snapshot()).expect("save");
        drop(gate);
        let rows = store.load_review_gate().expect("load");
        assert_eq!(rows.len(), 3, "三态各一行：{rows:?}");
        let reborn = ReviewGate::restore(&rows);
        // 允许的可见、待审与拒绝的不可见（外来件）。
        assert!(reborn.visible_fix(&entry("fp-allowed")).is_some());
        assert!(reborn.visible_fix(&entry("fp-held")).is_none());
        assert!(reborn.visible_fix(&entry("fp-rejected")).is_none());
        assert!(!reborn.title_visible(&entry("fp-held")));
        // held 丢行会翻转 exportable（未知件可导，待审件不可导）—— 本断言即其门。
        let all = vec![entry("fp-held"), entry("fp-allowed"), entry("fp-rejected")];
        let picked = crate::nt_antibody::select_exportable(&reborn, &all);
        assert_eq!(picked.len(), 2, "held 不可导，其余可导：{picked:?}");
        assert!(picked.iter().all(|e| e.fingerprint != "fp-held"));
    }

    /// 脏裁决 fail-closed。
    #[test]
    fn unknown_gate_verdict_is_rejected() {
        let store = NeobotStore::open(":memory:").expect("open");
        store
            .conn
            .execute(
                "INSERT INTO review_gate(fingerprint,verdict,updated_at)
                 VALUES('fp-x','maybe','t')",
                [],
            )
            .expect("inject");
        assert!(store.load_review_gate().is_err());
    }
}

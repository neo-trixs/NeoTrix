//! Session Core 执行面桥接（opencode Session Core 吸收的执行面三项）。
//!
//! 规则侧判据（会话作用域 / inbox 唯一键 / 步序）**不在这里**，而在
//! `nt_neocode_rules::nt_neocode_session_core` 的纯函数里。本文件只做两件事：
//!
//! 1. 把纯规则判据接到 `NeobotStore` 的**真实写口**（append-only audit）；
//! 2. 保证「每步一次引擎调用」在**执行面**上也成立（不是只在规则层成立）。
//!
//! ## 为什么三项都必须真落库（R-P79「导出 ≠ 接入」）
//!
//! 2026-10-27 之前这三个方法是 `log::info!` + `Ok(())` 的空壳：单测全绿、
//! 编译全绿，但**库里一行都没有** ⇒ 任何「按 session 查 claim / 查 inbox」
//! 的排障都会得到空结果，而空结果与「真的没发生」不可区分。这正是本仓
//! 反复记录的「报 PASS 却结构上不可能失败」。
//!
//! 现在：
//! - [`SessionCore::claim_before_write`] 写 `audit(tool="session-claim")`；
//! - [`SessionCore::inbox_put`] 走**规则侧唯一键判据**，重复 `inbox_id` 明确拒绝
//!   （不是静默覆盖），首次准入写 `audit(tool="session-inbox")`；
//! - [`SessionCore::next_engine_step`] 每调用一次 ⇒ **恰好一次**引擎调用，
//!   并把跳号写进 `audit(tool="session-step")`，使「每步一次」可取证。
//!
//! ## 为什么三项都走 `audit`，不另立表 / 不走 outbox
//!
//! - **不另立表**：本仓已有 30+ 张表，再加一张 `session_inbox` 会造出第二个
//!   真源；而这三项的用途全是**事后归因**（谁在何时 claim / 准入 / 调了几步）。
//! - **不走 outbox**：`outbox` 是**待投递队列**（`drain_outbox` 会消费并置
//!   `claimed=1`），把「已发生的事实」放进去会被投递语义吃掉；`audit` 是
//!   append-only 且本仓唯一的归因面。
//! - **可回读**：`list_audit` 已存在；inbox 历史由本文件按 detail 回读后折叠成
//!   `SessionEvent`，规则侧判据（唯一键 / 作用域）原样复用。

use crate::nt_audit::{AuditDecision, AuditEvent};
use crate::nt_engine::EngineAdapter;
use crate::nt_error::NtBotError;
use crate::nt_store::NeobotStore;
use nt_neocode_rules::nt_neocode_session_core::SessionEvent;

/// 三项落库用的 tool 名（集中定义，避免调用方各写各的字符串）。
pub const TOOL_CLAIM: &str = "session-claim";
pub const TOOL_INBOX: &str = "session-inbox";
pub const TOOL_STEP: &str = "session-step";

/// inbox detail 的字段分隔符（单元分隔符 U+001F）。
///
/// 不用 `|` / `:` / `\t`：这三者在 prompt 正文里都常见，会让 detail 无法
/// 无歧义回读；U+001F 是人类输入里几乎不可能出现的控制字符。
const INBOX_SEP: char = '\u{1f}';

/// `list_audit` 的回读上限。inbox 历史只用于唯一键判定，不需要全史；
/// 10k 条足够覆盖单会话的准入量，且本函数被拒时不写库（不会无限增长）。
const AUDIT_SCAN_LIMIT: i64 = 10_000;

/// Session Core 执行面桥接。
///
/// 生命周期 = 一次会话执行；内部**不缓存**状态（唯一真源是 store 与规则侧
/// 事件序列），因此 `&self` 方法可任意并发调用而不需要内部可变性。
pub struct SessionCore<'a> {
    store: &'a NeobotStore,
}

impl<'a> std::fmt::Debug for SessionCore<'a> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // 不展开 store：它持有数据库连接，Debug 出来是噪音且无判据价值。
        f.debug_struct("SessionCore").finish_non_exhaustive()
    }
}

impl<'a> SessionCore<'a> {
    pub fn new(store: &'a NeobotStore) -> Self {
        Self { store }
    }

    /// 1. 写前 claim：把「本会话即将写」这件事先落 append-only 审计。
    ///
    /// 为什么是 audit 而不是另立表：claim 的用途是**事后归因**
    /// （「谁在什么时候认领了这次写」），而 audit 表已经是本仓唯一的
    /// append-only 归因面。另立一张 claim 表会造出第二个真源。
    ///
    /// `session_id` 空串 ⇒ 拒绝（空键的 claim 事后无法归因，等于没记）。
    pub fn claim_before_write(&self, session_id: &str) -> Result<(), NtBotError> {
        let sid = session_id.trim();
        if sid.is_empty() {
            return Err(NtBotError::Invalid(
                "session claim requires a non-empty session_id".to_owned(),
            ));
        }
        self.store.record_audit(&AuditEvent::new(
            "session-core",
            TOOL_CLAIM,
            AuditDecision::Allow,
            Some("claim-before-write".to_owned()),
            &format!("claim session={sid}"),
        ))
    }

    /// 2. inbox 落表：按**规则侧唯一键判据**准入，重复键明确拒绝。
    ///
    /// 这里必须复用 `nt_neocode_rules::try_admit_prompt` 而不是自己比字符串：
    /// 唯一键的判据（「同一会话内 `inbox_id` 稳定」）只有一处真源，抄一份
    /// 就等着两边漂移。
    ///
    /// 落库形态：`audit(tool = session-inbox, detail = <session>␟<inbox>␟<prompt>)`。
    /// `AuditEvent::new` 会对 detail 做脱敏（含密钥关键词的整行变 `[redacted]`）——
    /// 这是刻意的：inbox 里可能是用户原文，审计面不该留裸密钥。
    /// 唯一键判据只用前两段（`session_id` / `inbox_id`，都不含用户正文），
    /// 故脱敏不会让判据失真；被脱敏的旧行按「无法回读」跳过（见 [`Self::inbox_history`]）。
    pub fn inbox_put(
        &self,
        session_id: &str,
        inbox_id: &str,
        prompt: &str,
    ) -> Result<(), NtBotError> {
        let sid = session_id.trim();
        let iid = inbox_id.trim();
        if sid.is_empty() || iid.is_empty() {
            return Err(NtBotError::Invalid(
                "inbox admission requires non-empty session_id and inbox_id".to_owned(),
            ));
        }
        // 已有历史从 audit 回读（本表即 inbox 的持久面）。
        let history = self.inbox_history(sid)?;
        nt_neocode_rules::nt_neocode_session_core::try_admit_prompt(
            &history, sid, iid, prompt,
        )
        .map_err(|reason| {
            NtBotError::Invalid(format!("inbox admission rejected: {reason}"))
        })?;
        self.store.record_audit(&AuditEvent::new(
            "session-core",
            TOOL_INBOX,
            AuditDecision::Allow,
            Some("admit-prompt".to_owned()),
            &format!("{sid}{INBOX_SEP}{iid}{INBOX_SEP}{prompt}"),
        ))
    }

    /// 3. 每步一次引擎调用：**恰好一次** `run_turn`，并把跳号落审计。
    ///
    /// 返回值：引擎这一跳的 `assistant_text`（空文本也原样返回 —— 空回复是
    /// 事实，不该被折成 `None`；`None` 只留给「本次没有可执行的步」）。
    ///
    /// 为什么把跳号落库：规则侧 `next_step_for` 算的是「下一跳序号」；若执行面
    /// 不记跳号，规则层算出来的序号与真正调用了几次引擎**无从对账**。
    pub fn next_engine_step(
        &self,
        session_id: &str,
        prompt: &str,
        adapter: &dyn EngineAdapter,
    ) -> Result<Option<String>, NtBotError> {
        let sid = session_id.trim();
        if sid.is_empty() {
            return Err(NtBotError::Invalid(
                "engine step requires a non-empty session_id".to_owned(),
            ));
        }
        // 跳号真源 = 已有 step 审计条数 + 1（1 基，与规则侧 `hop + 1` 同口径）。
        let hop = self.recorded_steps(sid)? + 1;
        let turn = adapter.run_turn(prompt, &[])?;
        self.store.record_audit(&AuditEvent::new(
            "session-core",
            TOOL_STEP,
            AuditDecision::Allow,
            Some(format!("engine-step:{hop}")),
            &format!("step session={sid} hop={hop} engine={}", adapter.engine_id()),
        ))?;
        Ok(Some(turn.assistant_text))
    }

    /// 从 audit 回读本会话已准入的 inbox 事件（供规则侧折叠）。
    ///
    /// 坏行（脱敏 / 旧格式 / 段数不足）**跳过并留 warn**，不 panic 也不当成
    /// 「该 inbox 未准入」以外的结论 —— 折叠侧的 `redundant_reason` 是最终判据。
    fn inbox_history(&self, session_id: &str) -> Result<Vec<SessionEvent>, NtBotError> {
        let mut out = vec![SessionEvent::Created {
            session_id: session_id.to_owned(),
        }];
        let mut malformed = 0usize;
        for event in self.store.list_audit(AUDIT_SCAN_LIMIT)? {
            if event.tool != TOOL_INBOX {
                continue;
            }
            let mut parts = event.detail.split(INBOX_SEP);
            let (Some(sid), Some(iid), Some(prompt)) =
                (parts.next(), parts.next(), parts.next())
            else {
                malformed += 1;
                continue;
            };
            if sid != session_id {
                continue;
            }
            out.push(SessionEvent::PromptEnqueued {
                session_id: sid.to_owned(),
                inbox_id: iid.to_owned(),
                prompt: prompt.to_owned(),
            });
        }
        if malformed > 0 {
            log::warn!(
                "session-inbox: {malformed} 条 detail 无法回读（脱敏或旧格式），已跳过"
            );
        }
        Ok(out)
    }

    /// 本会话已记录的引擎跳数（数 audit 里 `session-step` 的条数）。
    fn recorded_steps(&self, session_id: &str) -> Result<u32, NtBotError> {
        let needle = format!("session={session_id} ");
        let n = self
            .store
            .list_audit(AUDIT_SCAN_LIMIT)?
            .iter()
            .filter(|e| e.tool == TOOL_STEP && e.detail.contains(&needle))
            .count();
        Ok(u32::try_from(n).unwrap_or(u32::MAX))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nt_testutil::temp_dir;

    fn store() -> (std::path::PathBuf, NeobotStore) {
        let dir = temp_dir("session-core");
        let store = NeobotStore::open(dir.to_str().expect("utf8 temp dir")).expect("open");
        (dir, store)
    }

    #[test]
    fn claim_before_write_lands_in_audit() {
        let (dir, store) = store();
        let core = SessionCore::new(&store);
        core.claim_before_write("s1").expect("claim");
        let audits = store.list_audit(20).expect("list");
        assert_eq!(
            audits.iter().filter(|a| a.tool == TOOL_CLAIM).count(),
            1,
            "claim 必须真落 audit（不是只打日志）"
        );
        assert!(audits[0].detail.contains("s1"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn empty_keys_are_rejected_not_silently_ignored() {
        let (dir, store) = store();
        let core = SessionCore::new(&store);
        assert!(core.claim_before_write("  ").is_err(), "空会话键必须拒绝");
        assert!(core.inbox_put("s1", "", "p").is_err(), "空 inbox 键必须拒绝");
        assert!(core.inbox_put("", "i1", "p").is_err(), "空会话键必须拒绝");
        assert!(core
            .next_engine_step("", "p", &crate::nt_engine::LocalEchoEngine)
            .is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn inbox_put_is_unique_by_inbox_id() {
        let (dir, store) = store();
        let core = SessionCore::new(&store);
        core.inbox_put("s1", "i1", "hello").expect("first admit");
        let err = core
            .inbox_put("s1", "i1", "hello again")
            .expect_err("重复 inbox_id 必须拒绝（唯一键判据来自规则层，不是静默覆盖）");
        let msg = err.to_string();
        assert!(msg.contains("inbox"), "错误信息须指明是 inbox 判据：{msg}");
        // 库里仍只有一条准入记录（拒绝不写库）。
        let n = store
            .list_audit(50)
            .expect("list")
            .iter()
            .filter(|a| a.tool == TOOL_INBOX)
            .count();
        assert_eq!(n, 1, "被拒的重复准入不得落库");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn same_inbox_id_in_different_sessions_is_allowed() {
        let (dir, store) = store();
        let core = SessionCore::new(&store);
        core.inbox_put("s1", "i1", "a").expect("s1 admit");
        core.inbox_put("s2", "i1", "b")
            .expect("跨会话同名 inbox_id 必须各自独立（规则层按会话作用域折叠）");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn next_engine_step_calls_engine_exactly_once_per_step() {
        let (dir, store) = store();
        let core = SessionCore::new(&store);
        let echo = crate::nt_engine::LocalEchoEngine;
        let first = core.next_engine_step("s1", "go", &echo).expect("step 1");
        assert!(first.expect("text").contains("go"));
        let second = core.next_engine_step("s1", "go", &echo).expect("step 2");
        assert!(second.is_some());
        // 两次调用 ⇒ 恰好两条 step 审计，且跳号为 1、2。
        let audits = store.list_audit(50).expect("list");
        let steps: Vec<&AuditEvent> = audits.iter().filter(|a| a.tool == TOOL_STEP).collect();
        assert_eq!(steps.len(), 2, "每步一次 ⇒ 两步两条");
        assert!(steps.iter().any(|a| a.detail.contains("hop=1")));
        assert!(steps.iter().any(|a| a.detail.contains("hop=2")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 变异探针：把 `inbox_put` 的 `try_admit_prompt` 换成无条件 `Ok(())`
    /// ⇒ 重复键不再被拒 ⇒ 上一条 `inbox_put_is_unique_by_inbox_id` 红。
    /// 这条额外锁住「**跨会话作用域**」：若有人把判据改成全局唯一，
    /// `same_inbox_id_in_different_sessions_is_allowed` 会红。
    #[test]
    fn inbox_history_scopes_to_the_requested_session() {
        let (dir, store) = store();
        let core = SessionCore::new(&store);
        core.inbox_put("s1", "i1", "a").expect("s1 admit");
        // s2 的折叠历史里不得出现 s1 的条目。
        let h2 = core.inbox_history("s2").expect("history");
        assert!(
            h2.iter().all(|e| e.session_id() == "s2"),
            "折叠历史必须按会话作用域过滤"
        );
        let h1 = core.inbox_history("s1").expect("history");
        assert!(
            h1.iter().any(|e| matches!(
                e,
                SessionEvent::PromptEnqueued { inbox_id, .. } if inbox_id == "i1"
            )),
            "s1 的历史必须含自己的 i1"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}

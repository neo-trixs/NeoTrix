//! `nt_store_grants` — 会话级「窄作用域授权」：一类工具调用以后不再每次问人。
//!
//! # 为什么需要
//!
//! S1 审批闭环（2026-10-20，`nt_agent::gate`）里 `Ask` ⇒ 落 `approval-finding`
//! ⇒ 人批 `allow_once` ⇒ **下一轮同一调用真放行**（进程内消费标记 ⇒ 批一次只
//! 放行一次，刻意不做成永久放行）。
//!
//! 于是有两种不满：
//!
//! 1. **啰嗦**：同一个应用/命令前缀的调用（`bash`、`read_file`…）每轮都要人点一次；
//! 2. **不能批量**：S1 的批准键 = `sha256(convo + 工具名 + 参数)` 前 16 位
//!    （`nt_agent::approval_call_id`）⇒ **参数一变就是新的一条 finding** ⇒
//!    「以后这一类都别问我」这个诉求在 S1 里**无处表达**。
//!
//! # 本表是什么（以及不是什么）
//!
//! **是**：一条 `(会话, 工具名前缀)` 的授权记录，**可撤销、可见、默认关**。
//! **不是**：泛白名单（见 `docs/architecture/adrs/ADR-neobot-scoped-grants-2026-10-20.md`
//! §2 对既往裁决的处理）—— 本表**没有**跨会话、没有「按用户/按主机」、没有
//! 「永久永真」这三档。
//!
//! # 作用域维度（就两个，都是硬的）
//!
//! | 维度 | 取值 | 为什么这么窄 |
//! |---|---|---|
//! | 会话 | `convo_id` | 跨会话即跨上下文 ⇒ 上一轮批过的**参数**在新会话未必等价 |
//! | 工具名 | `tool_prefix` | 只覆盖**名字前缀**，不覆盖参数（参数仍然逐次过策略门） |
//!
//! # 匹配口径
//!
//! `is_granted(convo, name)`：**已存前缀 P 命中查询名 Q ⟺ Q 以 P 开头**
//! （含 Q == P）。空前缀**永假**（空前缀若能命中就等于「全放行」）。
//! ⛔ 方向不可反：存 `bash` 命中 `bash` / `bash_exec`，**不**命中 `web_search`。
//!
//! # 撤销
//!
//! `revoke_grant(id)` 只把 `revoked` 置 1，**不删行** ⇒ 「当初批过什么」仍是事实
//! （与 ledger append-only 同向）。撤销后**不再命中**，但行仍在 `list_grants` 里
//! 带 `revoked=true` 可见 ⇒ 「可见」是授权表的硬属性，不是 UI 的善意。
//!
//! # 审计
//!
//! 本表只回答「**此刻是否生效**」；「谁批的、何时批的」属事件 ⇒ 归
//! `audit` / `ledger`（append-only）。⛔ 本表**刻意不加** `revoked_at` 列：
//! 撤销事件的时间戳属审计面，落两处就会出现两个真相。

use super::NeobotStore;
use crate::nt_error::NtBotError;
use rusqlite::{OptionalExtension, params};

/// 工具名前缀最大长度（**字节**；超长即拒 ⇒ 授权键不得无限长）。
pub const GRANT_PREFIX_MAX: usize = 200;

/// 一条授权行（`convo_grants` 的读视图；只读结构）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GrantRow {
    pub id: String,
    pub convo_id: String,
    /// 工具名前缀（写入时已 trim）。
    pub tool_prefix: String,
    pub created_at: String,
    /// 是否已撤销（撤销不删行 ⇒ 可见）。
    pub revoked: bool,
}

impl NeobotStore {
    /// 会话必须存在（⛔ 不留孤儿行：授权永远挂在真实会话上）。
    ///
    /// 错误走 `NtBotError::Store`（与 `nt_store_tool_facts` 的
    /// 「no such conversation」同口径 ⇒ 调用方按同一分支处理）。
    fn require_convo(&self, convo_id: &str) -> Result<(), NtBotError> {
        if convo_id.trim().is_empty() {
            return Err(NtBotError::Invalid("grant needs a convo_id".to_owned()));
        }
        let exists: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM conversations WHERE id=?1",
                params![convo_id],
                |r| r.get(0),
            )
            .optional()?;
        if exists.is_none() {
            return Err(NtBotError::Store(format!(
                "no such conversation '{convo_id}'"
            )));
        }
        Ok(())
    }

    /// 同会话 + 同前缀的**生效**授权 id（无 ⇒ `None`）。
    fn active_grant_id(&self, convo_id: &str, prefix: &str) -> Result<Option<String>, NtBotError> {
        let id: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM convo_grants
                 WHERE convo_id=?1 AND tool_prefix=?2 AND revoked=0
                 ORDER BY created_at ASC, rowid ASC LIMIT 1",
                params![convo_id, prefix],
                |r| r.get(0),
            )
            .optional()?;
        Ok(id)
    }

    /// 授予「本会话内 `tool_prefix` 这类调用以后不再问人」。
    ///
    /// - 会话不存在 ⇒ `Err`（**不留孤儿行**）。
    /// - 前缀为空（trim 后）⇒ `Err`（空前缀等于「全放行」，必须拒）。
    /// - 同会话 + 同前缀**已有生效授权** ⇒ **幂等**返回原 id（不产生第二条）。
    /// - 已撤销的旧行**不算**幂等命中 ⇒ 重新授予会**新增一行**（撤销与再授权
    ///   是两件事，各留一行事实；旧行仍在，带 `revoked=true`）。
    ///
    /// 返回：授权 id（不透明句柄；撤销用）。
    pub fn grant_tool_prefix(
        &self,
        convo_id: &str,
        tool_prefix: &str,
    ) -> Result<String, NtBotError> {
        self.require_convo(convo_id)?;
        let prefix = tool_prefix.trim();
        if prefix.is_empty() {
            return Err(NtBotError::Invalid(
                "grant needs a non-empty tool_prefix".to_owned(),
            ));
        }
        if prefix.len() > GRANT_PREFIX_MAX {
            return Err(NtBotError::Invalid(format!(
                "tool_prefix too long ({} bytes > {GRANT_PREFIX_MAX})",
                prefix.len()
            )));
        }
        // 幂等：同 convo + 同前缀已有生效授权 ⇒ 原样返回它的 id。
        if let Some(id) = self.active_grant_id(convo_id, prefix)? {
            return Ok(id);
        }
        let id = uuid::Uuid::new_v4().to_string();
        let now = chrono::Utc::now().to_rfc3339();
        // `ON CONFLICT DO NOTHING` + 部分唯一索引 ⇒ 并发下最多一条生效授权；
        // 被索引挡下时（changed=0）回查胜出者的 id，保持幂等语义。
        let changed = self.conn.execute(
            "INSERT INTO convo_grants(id,convo_id,tool_prefix,created_at,revoked)
             VALUES(?1,?2,?3,?4,0) ON CONFLICT DO NOTHING",
            params![id, convo_id, prefix, now],
        )?;
        if changed == 0 {
            if let Some(winner) = self.active_grant_id(convo_id, prefix)? {
                return Ok(winner);
            }
        }
        Ok(id)
    }

    /// 列出某会话的**全部**授权行（含已撤销；`revoked` 字段给出状态）。
    ///
    /// 顺序：创建时间升序（同刻并列时按插入序 `rowid` 兜底 ⇒ 顺序稳定）。
    /// 会话不存在 ⇒ `Err`（与写口同口径：不把「查无此会话」说成「没有授权」）。
    pub fn list_grants(&self, convo_id: &str) -> Result<Vec<GrantRow>, NtBotError> {
        self.require_convo(convo_id)?;
        let mut stmt = self.conn.prepare(
            "SELECT id,convo_id,tool_prefix,created_at,revoked FROM convo_grants
             WHERE convo_id=?1 ORDER BY created_at ASC, rowid ASC",
        )?;
        let rows = stmt.query_map(params![convo_id], |r| {
            Ok(GrantRow {
                id: r.get(0)?,
                convo_id: r.get(1)?,
                tool_prefix: r.get(2)?,
                created_at: r.get(3)?,
                revoked: r.get::<_, i64>(4)? != 0,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// 撤销一条授权（**不删行** ⇒ 「当初批过」仍是事实）。
    ///
    /// 返回 `true` = 本次调用把状态从「生效」改成「已撤销」；
    /// `false` = 该 id 不存在**或**本就处于已撤销状态（重复撤销幂等、不报错）。
    pub fn revoke_grant(&self, grant_id: &str) -> Result<bool, NtBotError> {
        let id = grant_id.trim();
        if id.is_empty() {
            return Err(NtBotError::Invalid(
                "revoke needs a grant_id".to_owned(),
            ));
        }
        let changed = self.conn.execute(
            "UPDATE convo_grants SET revoked=1 WHERE id=?1 AND revoked=0",
            params![id],
        )?;
        Ok(changed > 0)
    }

    /// 该会话内，工具名 `tool_prefix` 是否被授权（**前缀匹配**）。
    ///
    /// 口径：**已存前缀 P 命中查询名 Q ⟺ Q 以 P 开头**（含 Q == P）。
    /// - 查询名前缀为空 ⇒ **恒 `false`**（空前缀若命中就等于「全放行」）。
    /// - 已撤销的授权**不命中**。
    /// - 授权**不跨会话**（只查本会话的生效行）。
    /// - 会话不存在 ⇒ `Err`（⛔ 调用方须把 `Err` 当**未授权**处理 ⇒ fail-closed；
    ///   不得把「查库失败」说成「已授权」）。
    pub fn is_granted(&self, convo_id: &str, tool_prefix: &str) -> Result<bool, NtBotError> {
        // 先校验会话：会话不存在 ⇒ Err（与其它同 convo_id 的口同口径）。
        self.require_convo(convo_id)?;
        let query = tool_prefix.trim();
        if query.is_empty() {
            return Ok(false);
        }
        let mut stmt = self.conn.prepare(
            "SELECT tool_prefix FROM convo_grants WHERE convo_id=?1 AND revoked=0",
        )?;
        let rows = stmt.query_map(params![convo_id], |r| r.get::<_, String>(0))?;
        for row in rows {
            let stored = row?;
            // 防御：库里不该有空前缀行（写口已拒）；真出现了也不让它命中一切。
            if stored.is_empty() {
                continue;
            }
            if query.starts_with(stored.as_str()) {
                return Ok(true);
            }
        }
        Ok(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn store_with_convo(tag: &str) -> (NeobotStore, String) {
        let store = NeobotStore::open(":memory:").expect("open");
        let cid = store
            .create_conversation("dm", tag, &[])
            .expect("create convo");
        (store, cid)
    }

    #[test]
    fn 授予后精确命中且前缀命中() {
        let (store, cid) = store_with_convo("grant");
        store.grant_tool_prefix(&cid, "bash").expect("授予 bash");
        assert!(store.is_granted(&cid, "bash").expect("精确"), "精确命中");
        assert!(
            store.is_granted(&cid, "bash_exec").expect("前缀"),
            "以已存前缀开头即命中"
        );
        assert!(
            !store.is_granted(&cid, "web_search").expect("无关"),
            "方向不可反：bash 授权不得放行 web_search"
        );
    }

    #[test]
    fn 撤销后不再命中但行仍可见() {
        let (store, cid) = store_with_convo("revoke");
        let gid = store.grant_tool_prefix(&cid, "read_file").expect("授予");
        assert!(store.is_granted(&cid, "read_file").expect("先命中"));
        assert!(store.revoke_grant(&gid).expect("撤销"), "首次撤销生效");
        assert!(
            !store.is_granted(&cid, "read_file").expect("后不命中"),
            "撤销后不得再放行"
        );
        let rows = store.list_grants(&cid).expect("列出");
        assert_eq!(rows.len(), 1, "撤销不删行：{rows:?}");
        assert!(rows[0].revoked, "行仍在且带状态：{rows:?}");
        assert!(
            !store.revoke_grant(&gid).expect("重复撤销"),
            "重复撤销幂等（不报错、不改状态）"
        );
        assert!(
            !store.revoke_grant("no-such-grant").expect("撤销不存在"),
            "不存在 ⇒ false"
        );
    }

    #[test]
    fn 重复授予幂等不产生第二条() {
        let (store, cid) = store_with_convo("idem");
        let a = store.grant_tool_prefix(&cid, "web_search").expect("第一次");
        let b = store.grant_tool_prefix(&cid, "web_search").expect("第二次");
        assert_eq!(a, b, "同会话同前缀 ⇒ 原 id");
        let rows = store.list_grants(&cid).expect("列出");
        assert_eq!(rows.len(), 1, "不得产生第二条：{rows:?}");
    }

    #[test]
    fn 撤销后可再次授予且旧行留痕() {
        let (store, cid) = store_with_convo("regrant");
        let first = store.grant_tool_prefix(&cid, "edit_file").expect("授予");
        store.revoke_grant(&first).expect("撤销");
        let second = store.grant_tool_prefix(&cid, "edit_file").expect("再授权");
        assert_ne!(first, second, "再授权是新事实 ⇒ 新行新 id");
        let rows = store.list_grants(&cid).expect("列出");
        assert_eq!(rows.len(), 2, "旧行留痕：{rows:?}");
        assert!(rows.iter().any(|r| r.revoked), "旧行带撤销态：{rows:?}");
        assert!(
            store.is_granted(&cid, "edit_file").expect("命中"),
            "再授权后重新生效"
        );
    }

    #[test]
    fn 空前缀一律拒绝() {
        let (store, cid) = store_with_convo("empty");
        assert!(
            store.grant_tool_prefix(&cid, "").is_err(),
            "空前缀不得成为「全放行」"
        );
        assert!(
            store.grant_tool_prefix(&cid, "   ").is_err(),
            "纯空白同空前缀"
        );
        assert!(
            !store.is_granted(&cid, "").expect("空前缀查询"),
            "空前缀查询恒假"
        );
    }

    #[test]
    fn 会话不存在拒且不留孤儿行() {
        let store = NeobotStore::open(":memory:").expect("open");
        assert!(
            store.grant_tool_prefix("no-such-convo", "bash").is_err(),
            "孤儿授权不得落库"
        );
        let orphans: i64 = store
            .conn
            .query_row("SELECT COUNT(*) FROM convo_grants", [], |r| r.get(0))
            .expect("计数");
        assert_eq!(orphans, 0, "不得留下孤儿行：{orphans}");
    }

    #[test]
    fn 授权不跨会话() {
        let (store, a) = store_with_convo("a");
        let b = store.create_conversation("dm", "b", &[]).expect("b");
        store.grant_tool_prefix(&a, "bash").expect("在 a 授权");
        assert!(
            !store.is_granted(&b, "bash").expect("b 查"),
            "授权不得跨会话生效"
        );
    }
}

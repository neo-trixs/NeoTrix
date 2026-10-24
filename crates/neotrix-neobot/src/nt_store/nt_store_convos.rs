//! `nt_store_convos` — 会话容器 + 成员 + 已读水位（`NeobotStore` 的 impl 片段）。

use super::{Conversation, NeobotStore};
use crate::nt_error::NtBotError;
use rusqlite::{OptionalExtension, params};

/// `conversations` 一行的中间形态（`list_conversations_where` 用）。
///
/// 早先是 10 元组 —— `clippy::type_complexity` 会报，而且十个位置参数在
/// `for (id, kind, title, …) in collected` 里只能靠顺序认，**读 SQL 时无从
/// 对照**。改成具名结构后，选哪一列是自解释的。
struct ConvoRow {
    id: String,
    kind: String,
    title: String,
    created_at: String,
    muted: i64,
    task_count: i64,
    last_active: String,
    unread: i64,
    parent_id: Option<String>,
    origin: String,
    // 追加只能放末尾（`mod.rs` 同律：读行按位置取列，中间插列错位）。
    pinned: i64,
    archived: i64,
}

/// 行 → `ConvoRow`（提成自由函数才能在 `params![p]` / `params![]` 两条分支上
/// 复用同一个映射器）。
fn conversation_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<ConvoRow> {
    Ok(ConvoRow {
        id: r.get::<_, String>(0)?,
        kind: r.get::<_, String>(1)?,
        title: r.get::<_, String>(2)?,
        created_at: r.get::<_, String>(3)?,
        muted: r.get::<_, i64>(4)?,
        task_count: r.get::<_, i64>(5)?,
        last_active: r.get::<_, String>(6)?,
        unread: r.get::<_, i64>(7)?,
        parent_id: r.get::<_, Option<String>>(8)?,
        origin: r.get::<_, String>(9)?,
        pinned: r.get::<_, i64>(10)?,
        archived: r.get::<_, i64>(11)?,
    })
}

impl NeobotStore {
    // ---- conversations（IM 语义：会话是容器，发送即追加） ----

    /// 建会话（kind: dm|group；title 1..=80；成员必须已登记，空成员允许）。
    /// 返回新会话 id。
    pub fn create_conversation(
        &self,
        kind: &str,
        title: &str,
        members: &[String],
    ) -> Result<String, NtBotError> {
        if kind != "dm" && kind != "group" {
            return Err(NtBotError::Invalid(format!("bad conversation kind '{kind}'")));
        }
        let title = title.trim();
        if title.is_empty() {
            return Err(NtBotError::Invalid("conversation title is empty".to_owned()));
        }
        if title.chars().count() > 80 {
            return Err(NtBotError::Invalid("conversation title exceeds 80 chars".to_owned()));
        }
        for member in members {
            if self
                .list_members()?
                .iter()
                .all(|(id, _, _)| id != member)
            {
                return Err(NtBotError::Store(format!("no such member '{member}'")));
            }
        }
        let now = chrono::Utc::now().to_rfc3339();
        let id = uuid::Uuid::new_v4().to_string();
        self.conn.execute(
            "INSERT INTO conversations(id,kind,title,created_at,updated_at)
             VALUES(?1,?2,?3,?4,?4)",
            params![id, kind, title, now],
        )?;
        for member in members {
            self.conn.execute(
                "INSERT OR IGNORE INTO conversation_members(convo_id,member_id) VALUES(?1,?2)",
                params![id, member],
            )?;
        }
        Ok(id)
    }

    /// 顶层会话列表（按最后活跃倒序；含成员、任务数、免打扰、未读数）。
    ///
    /// **只列 `origin='chat'`**：侧聊（`origin='sidebar'`）是侧边栏的私事，
    /// 混进主列表会把对话栏弄得像开了几十个群。侧聊走 `list_side_threads`。
    /// **归档不进主列表**（`archived=0`；归档是“收起来”，不是“删掉”，
    /// 看归档走 `--all`/备份恢复）；**钉选置顶**（`pinned DESC` 在前）。
    pub fn list_conversations(&self) -> Result<Vec<Conversation>, NtBotError> {
        self.list_conversations_where("c.origin='chat' AND c.archived=0", None, None)
    }

    /// 全部会话（不过滤 origin；导入 / 备份恢复 / doctor 用）。
    pub fn list_all_conversations(&self) -> Result<Vec<Conversation>, NtBotError> {
        self.list_conversations_where("1=1", None, None)
    }

    /// 全部会话的**分页**版（`limit` + `offset`），排序与全量版逐位一致
    /// （`pinned DESC, last_active DESC, created_at DESC`）。
    ///
    /// 为什么需要：侧栏此前一次性物化**全部**会话（含归档/侧聊）⇒ 会话多了
    /// 侧栏既慢又长尾。分页后前端按页拉。
    ///
    /// `limit` 夹到 [1, 500]（负数会让 SQLite 的 LIMIT 变「无限制」——
    /// 那会让「我只要 50 条」悄悄变成「全给我」）；`offset` 夹到 [0, …]。
    pub fn list_all_conversations_page(
        &self,
        limit: i64,
        offset: i64,
    ) -> Result<Vec<Conversation>, NtBotError> {
        let limit = limit.clamp(1, 500);
        let offset = offset.clamp(0, i64::MAX);
        self.list_conversations_where("1=1", None, Some((limit, offset)))
    }

    /// 侧聊列表（某母会话下的侧聊；按最后活跃倒序）。
    pub fn list_side_threads(&self, parent_id: &str) -> Result<Vec<Conversation>, NtBotError> {
        self.list_conversations_where("c.parent_id=?1", Some(parent_id), None)
    }

    /// 会话列举的唯一实现。
    ///
    /// `filter` 是**内联的 SQL 片段**（不是绑定参数）—— 三个调用方传的
    /// 都是本文件里的字面量，没有一处来自用户输入，故不存在注入面；
    /// 绑定参数在这条 SQL 里也放不下（子查询里要按位置复用 `?1`）。
    /// 片段里的 `?1` 由 `param` 喂（`None` 表示片段无占位符）。
    fn list_conversations_where(
        &self,
        filter: &str,
        param: Option<&str>,
        page: Option<(i64, i64)>,
    ) -> Result<Vec<Conversation>, NtBotError> {
        let tail = match page {
            Some((limit, offset)) => format!(" LIMIT {limit} OFFSET {offset}"),
            None => String::new(),
        };
        let sql = format!(
            "SELECT c.id,c.kind,c.title,c.created_at,c.muted,
               (SELECT COUNT(*) FROM tasks t WHERE t.conversation_id=c.id),
               COALESCE((SELECT MAX(t.created_at) FROM tasks t WHERE t.conversation_id=c.id), (SELECT MAX(m.created_at) FROM messages m WHERE m.convo_id=c.id), c.created_at),
               (SELECT COUNT(*) FROM tasks t WHERE t.conversation_id=c.id
                 AND t.created_at > COALESCE((SELECT last_read_at FROM read_marks WHERE convo_id=c.id), c.created_at)),
               c.parent_id, c.origin, c.pinned, c.archived
              FROM conversations c WHERE {filter} ORDER BY c.pinned DESC, 7 DESC, c.created_at DESC{tail}"
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let mut out = Vec::new();
        let collected: Vec<ConvoRow> = match param {
            Some(bound) => stmt
                .query_map(params![bound], conversation_row)?
                .collect::<Result<Vec<_>, _>>()?,
            None => stmt
                .query_map(params![], conversation_row)?
                .collect::<Result<Vec<_>, _>>()?,
        };
        for row in collected {
            let ConvoRow {
                id,
                kind,
                title,
                created_at,
                muted,
                task_count,
                last_active,
                unread,
                parent_id,
                origin,
                pinned,
                archived,
            } = row;
            let members = self.conversation_members(&id)?;
            out.push(Conversation {
                id,
                kind,
                title,
                created_at,
                members,
                task_count,
                last_active,
                muted: muted != 0,
                unread,
                parent_id,
                origin,
                pinned: pinned != 0,
                archived: archived != 0,
            });
        }
        Ok(out)
    }

    /// 单个会话（`None` = 不存在）。
    ///
    /// 渠道层要靠它读「绑定会话的 kind」（`/new` 要继承母会话是 dm 还是
    /// group），故不能只有列表接口。
    pub fn get_conversation(&self, id: &str) -> Result<Option<Conversation>, NtBotError> {
        Ok(self
            .list_all_conversations()?
            .into_iter()
            .find(|row| row.id == id))
    }

    /// 单个会话的标题（`None` = 不存在）。
    pub fn get_convo_title(&self, id: &str) -> Result<Option<String>, NtBotError> {
        Ok(self.get_conversation(id)?.map(|row| row.title))
    }

    /// 免打扰开关（免打扰会话不亮未读）。
    pub fn set_conversation_muted(&self, id: &str, muted: bool) -> Result<(), NtBotError> {
        let now = chrono::Utc::now().to_rfc3339();
        let n = self.conn.execute(
            "UPDATE conversations SET muted=?1, updated_at=?2 WHERE id=?3",
            params![i64::from(muted), now, id],
        )?;
        if n == 0 {
            return Err(NtBotError::Store(format!("no such conversation '{id}'")));
        }
        Ok(())
    }

    /// 钉选开关（主列表置顶；与 muted 正交，各管各的）。
    pub fn set_conversation_pinned(&self, id: &str, pinned: bool) -> Result<(), NtBotError> {
        let now = chrono::Utc::now().to_rfc3339();
        let n = self.conn.execute(
            "UPDATE conversations SET pinned=?1, updated_at=?2 WHERE id=?3",
            params![i64::from(pinned), now, id],
        )?;
        if n == 0 {
            return Err(NtBotError::Store(format!("no such conversation '{id}'")));
        }
        Ok(())
    }

    /// 归档开关（主列表隐藏；归档 ≠ 删除，`list_all` 照见）。
    pub fn set_conversation_archived(
        &self,
        id: &str,
        archived: bool,
    ) -> Result<(), NtBotError> {
        let now = chrono::Utc::now().to_rfc3339();
        let n = self.conn.execute(
            "UPDATE conversations SET archived=?1, updated_at=?2 WHERE id=?3",
            params![i64::from(archived), now, id],
        )?;
        if n == 0 {
            return Err(NtBotError::Store(format!("no such conversation '{id}'")));
        }
        Ok(())
    }

    /// 标已读（打开会话/看完本轮后调；水位=现在）。
    pub fn mark_conversation_read(&self, id: &str) -> Result<(), NtBotError> {
        let n: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM conversations WHERE id=?1", params![id], |r| {
                r.get(0)
            })?;
        if n == 0 {
            return Err(NtBotError::Store(format!("no such conversation '{id}'")));
        }
        let now = chrono::Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO read_marks(convo_id,last_read_at) VALUES(?1,?2)
             ON CONFLICT(convo_id) DO UPDATE SET last_read_at=excluded.last_read_at",
            params![id, now],
        )?;
        Ok(())
    }

    pub fn conversation_members(&self, convo_id: &str) -> Result<Vec<String>, NtBotError> {
        let mut stmt = self.conn.prepare(
            "SELECT member_id FROM conversation_members WHERE convo_id=?1 ORDER BY member_id",
        )?;
        let rows = stmt.query_map(params![convo_id], |r| r.get::<_, String>(0))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn rename_conversation(&self, id: &str, title: &str) -> Result<(), NtBotError> {
        let title = title.trim();
        if title.is_empty() {
            return Err(NtBotError::Invalid("conversation title is empty".to_owned()));
        }
        if title.chars().count() > 80 {
            return Err(NtBotError::Invalid("conversation title exceeds 80 chars".to_owned()));
        }
        let now = chrono::Utc::now().to_rfc3339();
        let n = self.conn.execute(
            "UPDATE conversations SET title=?1, updated_at=?2 WHERE id=?3",
            params![title, now, id],
        )?;
        if n == 0 {
            return Err(NtBotError::Store(format!("no such conversation '{id}'")));
        }
        Ok(())
    }

    /// 删会话（级联删其任务 + steps + 成员行；general 也可删，
    /// 删后不再自动复活——回填只在有无归属任务时发生）。
    pub fn delete_conversation(&self, id: &str) -> Result<(), NtBotError> {
        let exists: Option<String> = self
            .conn
            .query_row("SELECT id FROM conversations WHERE id=?1", params![id], |r| {
                r.get(0)
            })
            .optional()?;
        if exists.is_none() {
            return Err(NtBotError::Store(format!("no such conversation '{id}'")));
        }
        self.conn.execute(
            "DELETE FROM steps WHERE task_id IN (SELECT id FROM tasks WHERE conversation_id=?1)",
            params![id],
        )?;
        // 工具调用行（task 维度：task 删了调用行即孤儿；必须在 tasks 行删除前
        // 按 task 圈定 —— 先删 tasks 就再也圈不出来了）。
        self.conn.execute("DELETE FROM tool_calls WHERE task_id IN (SELECT id FROM tasks WHERE conversation_id=?1)", params![id])?;
        self.conn.execute("DELETE FROM tasks WHERE conversation_id=?1", params![id])?;
        // 消息行（2026-10-15 级联：删会话即清转录，不留不可达孤儿行；
        // seq 经 AUTOINCREMENT 永不复用，删后游标仍安全，见 migrate 注记）。
        self.conn.execute("DELETE FROM messages WHERE convo_id=?1", params![id])?;
        // 附件（行 + 本体文件；文件尽力删，行删即达目的 —— 与
        // `remove_attachment` 同律，只是按会话批量）。
        let atts = self.list_attachments(id)?;
        for att in &atts {
            self.remove_attachment(&att.id)?;
        }
        self.conn.execute("DELETE FROM conversation_members WHERE convo_id=?1", params![id])?;
        self.conn.execute("DELETE FROM conversations WHERE id=?1", params![id])?;
        // 侧聊**不随母会话陪葬**：它们是真会话（有自己的历史与任务），
        // 母没了就升为顶层（`origin='chat'`, `parent_id=NULL`），
        // 静默删掉等于替用户销毁他可能想要的东西。
        self.conn.execute(
            "UPDATE conversations SET origin='chat', parent_id=NULL
             WHERE parent_id=?1 AND origin='sidebar'",
            params![id],
        )?;
        Ok(())
    }

    /// 建侧聊（`nt_side_chat` 的落库原语；领域规则见该模块）。
    ///
    /// 母会话必须存在。侧聊 `kind` **随母**（`dm` 的侧聊仍是 `dm`），
    /// 故这里没有 `kind` 参数 —— 传进来反而多一处可能与母不一致的口子。
    /// `origin='sidebar'` 故**不进主会话列表**。
    pub fn insert_side_thread(&self, parent_id: &str, title: &str) -> Result<String, NtBotError> {
        let parent_kind: Option<String> = self
            .conn
            .query_row(
                "SELECT kind FROM conversations WHERE id=?1",
                params![parent_id],
                |r| r.get(0),
            )
            .optional()?;
        let Some(parent_kind) = parent_kind else {
            return Err(NtBotError::Store(format!(
                "no such parent conversation '{parent_id}'"
            )));
        };
        let title = title.trim();
        if title.is_empty() || title.chars().count() > 80 {
            return Err(NtBotError::Invalid(
                "side thread title must be 1..=80 chars".to_owned(),
            ));
        }
        let now = chrono::Utc::now().to_rfc3339();
        let id = uuid::Uuid::new_v4().to_string();
        self.conn.execute(
            "INSERT INTO conversations(id,kind,title,created_at,updated_at,parent_id,origin)
             VALUES(?1,?2,?3,?4,?4,?5,'sidebar')",
            params![id, parent_kind, title, now, parent_id],
        )?;
        Ok(id)
    }

    /// 侧聊升为顶层会话（better-sidebar 的「保存为新会话」）。
    ///
    /// 幂等：已升过的再升一次不报错（用户连点两下不该看到失败）。
    pub fn promote_side_thread(&self, id: &str) -> Result<(), NtBotError> {
        let now = chrono::Utc::now().to_rfc3339();
        let n = self.conn.execute(
            "UPDATE conversations SET origin='chat', parent_id=NULL, updated_at=?1
             WHERE id=?2 AND origin='sidebar'",
            params![now, id],
        )?;
        if n == 0 {
            // 区分「不存在」与「已在顶层」——后者是幂等成功。
            let exists: i64 = self.conn.query_row(
                "SELECT COUNT(*) FROM conversations WHERE id=?1",
                params![id],
                |r| r.get(0),
            )?;
            if exists == 0 {
                return Err(NtBotError::Store(format!("no such conversation '{id}'")));
            }
        }
        Ok(())
    }

    /// 加成员（须已登记；幂等）。
    pub fn add_conversation_member(&self, convo_id: &str, member: &str) -> Result<(), NtBotError> {
        if self
            .list_members()?
            .iter()
            .all(|(id, _, _)| id != member)
        {
            return Err(NtBotError::Store(format!("no such member '{member}'")));
        }
        let n = self.conn.execute(
            "INSERT OR IGNORE INTO conversation_members(convo_id,member_id) VALUES(?1,?2)",
            params![convo_id, member],
        )?;
        if n == 0 {
            // 行已存在或会话不存在：区分之
            let exists: Option<String> = self
                .conn
                .query_row(
                    "SELECT id FROM conversations WHERE id=?1",
                    params![convo_id],
                    |r| r.get(0),
                )
                .optional()?;
            if exists.is_none() {
                return Err(NtBotError::Store(format!("no such conversation '{convo_id}'")));
            }
        }
        self.touch_conversation(convo_id)?;
        Ok(())
    }

    /// 减成员（不许删空到 0 人）。
    pub fn remove_conversation_member(&self, convo_id: &str, member: &str) -> Result<(), NtBotError> {
        self.conn.execute(
            "DELETE FROM conversation_members WHERE convo_id=?1 AND member_id=?2",
            params![convo_id, member],
        )?;
        if self.conversation_members(convo_id)?.is_empty() {
            // 回滚这次删除
            self.conn.execute(
                "INSERT INTO conversation_members(convo_id,member_id) VALUES(?1,?2)",
                params![convo_id, member],
            )?;
            return Err(NtBotError::Store("conversation must keep at least 1 member".to_owned()));
        }
        self.touch_conversation(convo_id)?;
        Ok(())
    }

    pub(crate) fn touch_conversation(&self, convo_id: &str) -> Result<(), NtBotError> {
        let now = chrono::Utc::now().to_rfc3339();
        self.conn.execute(
            "UPDATE conversations SET updated_at=?1 WHERE id=?2",
            params![now, convo_id],
        )?;
        Ok(())
    }

    /// 测试专用：把会话的 `created_at` 设到指定 RFC3339 时刻。
    ///
    /// `list_conversations_where` 的 `last_active` 取 `MAX(task, message, created_at)`，
    /// 无任务/消息时即等于 `created_at`。单测用本方法把「最近活跃」拨到指定时刻，
    /// 以验证活跃窗口判据。仅 `#[cfg(test)]` 编译，生产路径不可见。
    #[cfg(test)]
    pub(crate) fn touch_convo_to(&self, convo_id: &str, at: &str) -> Result<(), NtBotError> {
        // `list_conversations_where` 的 last_active = MAX(task, message, created_at)；
        // 无任务/消息时即等于 created_at，故只拨 created_at 即可控制「最近活跃」。
        self.conn.execute(
            "UPDATE conversations SET created_at=?1 WHERE id=?2",
            params![at, convo_id],
        )?;
        Ok(())
    }

    /// 默认个人对话：含我的 DM 按活跃取首个；没有则建“我的私聊”
    /// （单成员 DM，自己跟自己说话，Telegram 纸飞机思想）。
    pub fn ensure_default_dm(&self, me: &str) -> Result<String, NtBotError> {
        let me = me.trim();
        if me.is_empty() {
            return Err(NtBotError::Invalid("member name is empty".to_owned()));
        }
        self.upsert_member(me, "human")?;
        let mut mine: Vec<Conversation> = self
            .list_conversations()?
            .into_iter()
            .filter(|c| c.kind == "dm" && c.members.iter().any(|m| m == me))
            .collect();
        mine.sort_by(|a, b| b.last_active.cmp(&a.last_active));
        if let Some(first) = mine.first() {
            return Ok(first.id.clone());
        }
        self.create_conversation("dm", "我的私聊", &[me.to_owned()])
    }

    /// 取或建两人 DM（成员集合精确 {me, peer} 即复用；标题取 peer 名）。
    pub fn get_or_create_dm(&self, me: &str, peer: &str) -> Result<String, NtBotError> {
        if me.trim().is_empty() || peer.trim().is_empty() {
            return Err(NtBotError::Invalid("dm members must be non-empty".to_owned()));
        }
        if me == peer {
            return Err(NtBotError::Invalid("cannot dm yourself".to_owned()));
        }
        for convo in self.list_conversations()? {
            if convo.kind != "dm" {
                continue;
            }
            let mut members = convo.members.clone();
            members.sort();
            let mut want = vec![me.to_owned(), peer.to_owned()];
            want.sort();
            if members == want {
                return Ok(convo.id);
            }
        }
        self.create_conversation("dm", peer, &[me.to_owned(), peer.to_owned()])
    }

    /// 任务改属会话（会话须存在）。
    pub fn set_task_conversation(&self, task_id: &str, convo_id: &str) -> Result<(), NtBotError> {
        let exists: Option<String> = self
            .conn
            .query_row("SELECT id FROM conversations WHERE id=?1", params![convo_id], |r| {
                r.get(0)
            })
            .optional()?;
        if exists.is_none() {
            return Err(NtBotError::Store(format!("no such conversation '{convo_id}'")));
        }
        let now = chrono::Utc::now().to_rfc3339();
        let n = self.conn.execute(
            "UPDATE tasks SET conversation_id=?1, updated_at=?2 WHERE id=?3",
            params![convo_id, now, task_id],
        )?;
        if n == 0 {
            return Err(NtBotError::Store(format!("no such task '{task_id}'")));
        }
        Ok(())
    }

    // ---- members（单管理员座位：首成员即 owner） ----

    /// 成员登记（kind: human|agent；幂等 upsert）。
    pub fn upsert_member(&self, id: &str, kind: &str) -> Result<(), NtBotError> {
        if id.trim().is_empty() {
            return Err(NtBotError::Invalid("member id is empty".to_owned()));
        }
        if kind != "human" && kind != "agent" {
            return Err(NtBotError::Invalid(format!("bad member kind '{kind}'")));
        }
        let now = chrono::Utc::now().to_rfc3339();
        self.conn.execute(
            "INSERT INTO members(id,kind,created_at) VALUES(?1,?2,?3)
             ON CONFLICT(id) DO UPDATE SET kind=excluded.kind",
            params![id.trim(), kind, now],
        )?;
        Ok(())
    }

    /// 删成员：owner 本人不可删（先转交——转交面远期，此处直接拒绝）。
    pub fn remove_member(&self, id: &str) -> Result<(), NtBotError> {
        if let Some(owner) = self.owner_name()? {
            if owner == id {
                return Err(NtBotError::Store(format!(
                    "cannot remove owner '{id}' (transfer ownership first)"
                )));
            }
        }
        let n = self
            .conn
            .execute("DELETE FROM members WHERE id=?1", params![id])?;
        if n == 0 {
            return Err(NtBotError::Store(format!("no such member '{id}'")));
        }
        Ok(())
    }

    pub fn list_members(&self) -> Result<Vec<(String, String, String)>, NtBotError> {
        let mut stmt = self
            .conn
            .prepare("SELECT id,kind,created_at FROM members ORDER BY created_at,rowid")?;
        let rows = stmt.query_map([], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// 首成员即 owner（单用户起点：owner 即全员起点）。
    /// `NEOBOT_OWNER` 环境变量优先（不落库，运维直配）。
    pub fn owner_name(&self) -> Result<Option<String>, NtBotError> {
        if let Ok(name) = std::env::var("NEOBOT_OWNER") {
            if !name.trim().is_empty() {
                return Ok(Some(name.trim().to_owned()));
            }
        }
        let owner: Option<String> = self
            .conn
            .query_row(
                "SELECT id FROM members ORDER BY created_at,rowid LIMIT 1",
                [],
                |r| r.get(0),
            )
            .optional()?;
        Ok(owner)
    }
}

#[cfg(test)]
mod tests {
    use crate::nt_store::NeobotStore;
    use crate::nt_types::{AgentTask, TaskStatus};

    /// 会话列表分页：不重不漏 + limit 夹取（负数不得变成「无限制」）。
    #[test]
    fn 会话列表分页不重不漏() {
        let store = NeobotStore::open(":memory:").expect("open memory db");
        for i in 0..7 {
            store
                .create_conversation("dm", &format!("c{i}"), &[])
                .expect("建会话");
        }
        let p1 = store.list_all_conversations_page(3, 0).expect("第一页");
        let p2 = store.list_all_conversations_page(3, 3).expect("第二页");
        assert_eq!(p1.len(), 3, "第一页 3 条：{p1:?}");
        assert_eq!(p2.len(), 3, "第二页 3 条：{p2:?}");
        let ids1: Vec<&str> = p1.iter().map(|c| c.id.as_str()).collect();
        let ids2: Vec<&str> = p2.iter().map(|c| c.id.as_str()).collect();
        for id in &ids2 {
            assert!(!ids1.contains(id), "两页不得重：{id}");
        }
        let all = store.list_all_conversations().expect("全量");
        assert_eq!(all.len(), 7, "全量 7 条：{all:?}");
        // limit 夹取：负数 → 夹到 1（不是无限制）；上限 500。
        assert_eq!(
            store.list_all_conversations_page(-5, 0).expect("负数").len(),
            1,
            "负 limit 必须夹成 1（不是无限制）"
        );
    }

    #[test]
    fn members_owner_and_control_takeover() {
        let store = NeobotStore::open(":memory:").expect("open memory db");
        assert!(store.owner_name().expect("owner").is_none());
        store.upsert_member("alice", "human").expect("add");
        store.upsert_member("bot1", "agent").expect("add");
        assert!(store.upsert_member("x", "weird").is_err());
        assert_eq!(
            store.owner_name().expect("owner").as_deref(),
            Some("alice")
        );
        // owner 不可删
        assert!(store.remove_member("alice").is_err());
        store.remove_member("bot1").expect("remove");
        assert!(store.remove_member("bot1").is_err());
        // take-the-wheel：具名拒绝 + 交接审计
        store.take_control("alice").expect("take");
        assert_eq!(
            store.control_holder().expect("holder").as_deref(),
            Some("alice")
        );
        let err = store.take_control("bob").expect_err("takeover must fail");
        assert!(err.to_string().contains("alice"), "holder named: {err}");
        assert!(store.release_control("bob").is_err());
        store.release_control("alice").expect("release");
        assert!(store.control_holder().expect("holder").is_none());
        let audits = store.list_audit(10).expect("audits");
        assert_eq!(
            audits
                .iter()
                .filter(|e| e.tool == "control" && e.rule.as_deref() == Some("take-the-wheel"))
                .count(),
            2
        );
        // visibility owner 门：无 owner 配置但有成员时，非 owner 转 private 被拒
        store.upsert_member("alice", "human").expect("re-add");
        store.save_task(&AgentTask {
            id: "v1".to_owned(),
            title: "v".to_owned(),
            status: TaskStatus::Pending,
            created_at: "2026-09-24T00:00:00Z".to_owned(),
            updated_at: "2026-09-24T00:00:00Z".to_owned(),
            claimed_by: None,
            claimed_at: None,
            visibility: crate::nt_types::default_visibility(),
            lease_id: None,
            lease_until: None,
            attempts: 0,
            error: None,
            conversation_id: None,
        }).expect("save");
        assert!(store.set_task_visibility_as("v1", "private", "bob").is_err());
        store
            .set_task_visibility_as("v1", "private", "alice")
            .expect("owner private ok");
    }


    #[test]
    fn conversation_lifecycle_and_backfill() {
        let store = NeobotStore::open(":memory:").expect("open memory db");
        // 新库无全体（只在有无归属任务时回填）。
        assert!(store.list_conversations().expect("list").is_empty());
        store.upsert_member("alice", "human").expect("add");
        store.upsert_member("bot1", "agent").expect("add");
        // 建群 + DM 幂等
        let gid = store
            .create_conversation("group", "小队", &["alice".to_owned(), "bot1".to_owned()])
            .expect("create");
        assert!(store.create_conversation("weird", "x", &[]).is_err());
        assert!(store
            .create_conversation("group", "坏成员", &["ghost".to_owned()])
            .is_err());
        let dm1 = store.get_or_create_dm("alice", "bot1").expect("dm");
        let dm2 = store.get_or_create_dm("bot1", "alice").expect("dm again");
        assert_eq!(dm1, dm2);
        assert!(store.get_or_create_dm("alice", "alice").is_err());
        // 任务归属 + 按会话列
        store
            .set_task_conversation("nope", &gid)
            .expect_err("missing task must fail");
        // 改名/成员/删除
        store.rename_conversation(&gid, "小队2").expect("rename");
        assert!(store.rename_conversation(&gid, "  ").is_err());
        store.remove_conversation_member(&gid, "bot1").expect("rm member");
        assert!(store.remove_conversation_member(&gid, "alice").is_err());
        store.add_conversation_member(&gid, "bot1").expect("re-add");
        assert!(store.delete_conversation("nope").is_err());
        store.delete_conversation(&gid).expect("delete");
        assert!(store.list_conversations().expect("list").iter().all(|c| c.id != gid));
        // 全体可删：建一个叫全体的群再删（删后不复活）。
        let g2 = store
            .create_conversation("group", "全体", &[])
            .expect("general-like");
        store.delete_conversation(&g2).expect("delete general-like");
        assert!(store.delete_conversation(&g2).is_err());
        // 默认个人对话：已有含我的 DM 取最近；幂等。
        let d1 = store.ensure_default_dm("alice").expect("default dm");
        let again = store.ensure_default_dm("alice").expect("default dm again");
        assert_eq!(d1, again);
        assert!(store.ensure_default_dm("  ").is_err());
    }


    #[test]
    fn convo_mute_and_read_watermark() {
        let store = NeobotStore::open(":memory:").expect("open memory db");
        let gid = store.create_conversation("group", "小队", &[]).expect("create");
        let mk = |id: &str, at: &str| {
            store
                .save_task(&AgentTask {
                    id: id.to_owned(),
                    title: "t".to_owned(),
                    status: TaskStatus::Done,
                    created_at: at.to_owned(),
                    updated_at: at.to_owned(),
                    claimed_by: None,
                    claimed_at: None,
                    visibility: crate::nt_types::default_visibility(),
                    lease_id: None,
                    lease_until: None,
                    attempts: 0,
                    error: None,
                    conversation_id: Some(gid.clone()),
                })
                .expect("save task")
        };
        // 会话创建前的老任务不算未读（默认水位=会话创建时间）。
        mk("old", "2000-01-01T00:00:00Z");
        let c = store.list_conversations().expect("list");
        assert_eq!(c.len(), 1);
        assert_eq!(c[0].unread, 0);
        assert!(!c[0].muted);
        // 未标已读时水位之后的新任务算未读；标已读后清零；之后的新任务再计。
        let now = || chrono::Utc::now().to_rfc3339();
        mk("t1", &now());
        assert_eq!(store.list_conversations().expect("list")[0].unread, 1);
        store.mark_conversation_read(&gid).expect("mark");
        assert_eq!(store.list_conversations().expect("list")[0].unread, 0);
        mk("t2", &now());
        assert_eq!(store.list_conversations().expect("list")[0].unread, 1);
        store.mark_conversation_read(&gid).expect("mark again");
        assert_eq!(store.list_conversations().expect("list")[0].unread, 0);
        // 免打扰开关 + 不存在的会话报错。
        store.set_conversation_muted(&gid, true).expect("mute");
        assert!(store.list_conversations().expect("list")[0].muted);
        store.set_conversation_muted(&gid, false).expect("unmute");
        assert!(!store.list_conversations().expect("list")[0].muted);
        assert!(store.set_conversation_muted("nope", true).is_err());
        assert!(store.mark_conversation_read("nope").is_err());
    }

    /// 删会话级联（2026-10-15）：messages / tool_calls / tasks / steps /
    /// attachments（行+文件）全清，ledger 审计行保留。裸连直数行，
    /// 不经 API（孤儿行 API 本来就看不见 —— 经 API 查等于没查）。
    #[test]
    fn delete_cascades_everything_belonging_to_convo() {
        use crate::nt_types::{ToolCall, ToolName};
        let dir = crate::nt_testutil::temp_dir("convo-cascade");
        std::fs::create_dir_all(&dir).expect("mkdir");
        let db = dir.join("store.sqlite");
        let att_file = dir.join("att.bin");
        std::fs::write(&att_file, b"attachment body").expect("写附件文件");
        let count = |table: &str, col: &str, id: &str| -> i64 {
            let conn = rusqlite::Connection::open(&db).expect("裸连");
            conn.query_row(
                &format!("SELECT COUNT(*) FROM {table} WHERE {col}=?1"),
                rusqlite::params![id],
                |r| r.get(0),
            )
            .expect("计数")
        };
        let cid = {
            let store = NeobotStore::open(db.to_str().expect("utf8")).expect("open");
            let cid = store
                .create_conversation("dm", "cascade-me", &[])
                .expect("建会话");
            store.append_message(&cid, "user", "m1").expect("消息1");
            store.append_message(&cid, "assistant", "m2").expect("消息2");
            store
                .save_task(&AgentTask {
                    id: "t-cascade".to_owned(),
                    title: "t".to_owned(),
                    status: TaskStatus::Pending,
                    created_at: "2026-10-15T00:00:00Z".to_owned(),
                    updated_at: "2026-10-15T00:00:00Z".to_owned(),
                    claimed_by: None,
                    claimed_at: None,
                    visibility: crate::nt_types::default_visibility(),
                    lease_id: None,
                    lease_until: None,
                    attempts: 0,
                    error: None,
                    conversation_id: None,
                })
                .expect("建任务");
            store.set_task_conversation("t-cascade", &cid).expect("挂会话");
            store
                .record_tool_calls(
                    "t-cascade",
                    0,
                    Some(&cid),
                    &[ToolCall {
                        id: "call-1".to_owned(),
                        name: ToolName::parse("bash"),
                        args: serde_json::json!({}),
                    }],
                )
                .expect("记调用");
            store
                .add_attachment(
                    &cid,
                    "file",
                    "att.bin",
                    att_file.to_str().expect("utf8"),
                    15,
                )
                .expect("加附件");
            assert_eq!(count("messages", "convo_id", &cid), 2);
            assert_eq!(count("tool_calls", "task_id", "t-cascade"), 1);
            store.delete_conversation(&cid).expect("删会话");
            assert!(store.get_conversation(&cid).expect("查").is_none());
            cid
        };
        assert_eq!(count("messages", "convo_id", &cid), 0, "消息行清零");
        assert_eq!(count("tool_calls", "task_id", "t-cascade"), 0, "调用行清零");
        assert_eq!(count("tasks", "id", "t-cascade"), 0, "任务行清零");
        assert_eq!(count("attachments", "convo_id", &cid), 0, "附件行清零");
        assert!(!att_file.exists(), "附件本体文件清掉");
    }

    /// seq 永不回收（AUTOINCREMENT 的判别式证明：删掉最大号再插，
    /// 裸 rowid 会回头吃掉旧号，AUTOINCREMENT 向前走）。
    #[test]
    fn seq_never_reused_after_deleting_max() {
        let store = NeobotStore::open(":memory:").expect("内存库");
        let a = store.create_conversation("dm", "a", &[]).expect("A");
        store.append_message(&a, "user", "a1").expect("a1");
        store.append_message(&a, "user", "a2").expect("a2");
        let b = store.create_conversation("dm", "b", &[]).expect("B");
        let b1 = store.append_message(&b, "user", "b1").expect("b1");
        assert_eq!(b1.seq, 3, "内存库从 1 起发号（前置条件）");
        store.delete_conversation(&b).expect("删掉最大号持有者");
        let a3 = store.append_message(&a, "user", "a3").expect("a3");
        assert_eq!(a3.seq, 4, "AUTOINCREMENT：新号向前，不吃掉已删的 3");
        assert_ne!(a3.seq, b1.seq, "新号不得等于已删行的号");
    }

    /// 存量表升级（无 seq 列的老库 open 即重建：行全留、序照 rowid、之后单调）。
    #[test]
    fn legacy_messages_table_upgrades_preserving_order() {
        let dir = crate::nt_testutil::temp_dir("msgs-legacy");
        std::fs::create_dir_all(&dir).expect("mkdir");
        let db = dir.join("legacy.sqlite");
        {
            let conn = rusqlite::Connection::open(&db).expect("裸建老库");
            conn.execute_batch(
                "CREATE TABLE conversations(
                   id TEXT PRIMARY KEY, kind TEXT NOT NULL,
                   title TEXT NOT NULL, created_at TEXT NOT NULL,
                   updated_at TEXT NOT NULL, muted INTEGER NOT NULL DEFAULT 0);
                 INSERT INTO conversations VALUES('c1','dm','t','2026-01-01T00:00:00Z','2026-01-01T00:00:00Z',0);
                 CREATE TABLE messages(
                   id TEXT PRIMARY KEY, convo_id TEXT NOT NULL, role TEXT NOT NULL,
                   text TEXT NOT NULL, created_at TEXT NOT NULL,
                   platform_msg_id TEXT,
                   delivery_status TEXT NOT NULL DEFAULT 'pending',
                   compaction_head_seq INTEGER);
                 INSERT INTO messages VALUES('m1','c1','user','first','2026-01-01T00:00:00Z',NULL,'pending',NULL);
                 INSERT INTO messages VALUES('m2','c1','assistant','second','2026-01-01T00:00:00Z',NULL,'pending',NULL);",
            )
            .expect("老表+两行");
        }
        let store = NeobotStore::open(db.to_str().expect("utf8")).expect("open 升级");
        let msgs = store.list_messages("c1").expect("读存量");
        assert_eq!(msgs.len(), 2, "存量行全留");
        assert_eq!(msgs[0].text, "first", "序照 rowid");
        assert_eq!(msgs[1].text, "second");
        let m3 = store.append_message("c1", "user", "third").expect("新写");
        assert!(m3.seq > msgs[1].seq, "升级后发号单调");
        let sql: String = rusqlite::Connection::open(&db)
            .expect("裸连2")
            .query_row(
                "SELECT sql FROM sqlite_master WHERE name='messages'",
                [],
                |r| r.get(0),
            )
            .expect("查表结构");
        assert!(sql.contains("AUTOINCREMENT"), "升级后表带 AUTOINCREMENT");
        // 二次 open 幂等（重建不重跑，行不翻倍）。
        drop(store);
        let store2 = NeobotStore::open(db.to_str().expect("utf8")).expect("二次 open");
        assert_eq!(store2.list_messages("c1").expect("读").len(), 3, "行不翻倍");
    }

    /// 钉选/归档往返：pin 置顶主列表、archive 藏主列表见全量、
    /// 恢复回得来、无此会话即错（不静默成功）。
    #[test]
    fn pin_archive_roundtrip_and_visibility() {
        let store = NeobotStore::open(":memory:").expect("open");
        let a = store.create_conversation("dm", "A", &[]).expect("建 A");
        let b = store.create_conversation("dm", "B", &[]).expect("建 B");
        // 缺省全不钉不归。
        for c in store.list_conversations().expect("list") {
            assert!(!c.pinned && !c.archived, "缺省关");
        }
        // 钉 B ⇒ 主列表首位是 B（后建本就靠前？不靠“恰好”，钉 A 再验反转）。
        store.set_conversation_pinned(&b, true).expect("钉 B");
        assert_eq!(store.list_conversations().expect("list")[0].id, b);
        store.set_conversation_pinned(&a, true).expect("钉 A");
        store.set_conversation_pinned(&b, false).expect("解 B");
        assert_eq!(store.list_conversations().expect("list")[0].id, a, "钉 A 置顶");
        // 归档 A ⇒ 主列表无 A，全量有 A。
        store.set_conversation_archived(&a, true).expect("归档 A");
        assert!(store.list_conversations().expect("list").iter().all(|c| c.id != a), "归档藏主列表");
        let all = store.list_all_conversations().expect("all");
        assert!(all.iter().any(|c| c.id == a && c.archived), "归档全量可见且标 archived");
        // 按 id 取不受归档影响（续聊不断）。
        assert_eq!(store.get_conversation(&a).expect("get").map(|c| c.id), Some(a.clone()));
        // 恢复：解归档回主列表。
        store.set_conversation_archived(&a, false).expect("解归档");
        assert!(store.list_conversations().expect("list").iter().any(|c| c.id == a));
        // 无此会话即错。
        assert!(store.set_conversation_pinned("ghost", true).is_err());
        assert!(store.set_conversation_archived("ghost", true).is_err());
    }
}

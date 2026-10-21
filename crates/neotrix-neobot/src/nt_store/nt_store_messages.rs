//! 会话消息 —— 聊天轮的持久化（`messages` 表）。
//!
//! # 为什么单独一张表，不蹭 tasks
//!
//! `tasks` 是任务（有认领/租约/可见性语义），`task_count` 直接画在
//! 会话列表上（`ConvoView.task_count`）。把聊天消息塞进 tasks 会让
//! 「发了 3 句话」显示成「3 个任务」—— 语义错了，界面跟着错。
//! 消息只有四列：谁（role）、说什么（text）、何时（created_at）、
//! 在哪个会话（convo_id）。
//!
//! # 校验（三条，全部在入库前）
//!
//! ① 会话必须存在 —— 往不存在的会话写消息，读侧永远读不到，
//!    等于把消息扔进黑洞，还不报错。
//! ② role 只认 `user` | `assistant` —— 系统提示词不归这里
//!    （那是 `nt_memory` 注入的），多一种 role，前端渲染就要多一个分支。
//! ③ 文本去空 + 限长 100_000 字符 —— 空消息不是消息；
//!    超长拒绝不截断：截断会把「发出去的话」和「存下的话」变成两句话。
//!
//! # last_active 联动
//!
//! 列表的 `last_active` 取 tasks / messages / 创建时间三者之 max
//! （见 `list_conversations_where`）。只写消息不碰任务时，
//! 会话必须照样浮到列表顶部 —— 否则「刚说完话，会话沉底」。

use rusqlite::{OptionalExtension, params};

use crate::nt_error::NtBotError;
use crate::nt_store::NeobotStore;
use crate::nt_types::{TranscriptItem, TranscriptRole};

/// 单条聊天消息。
#[derive(Debug, Clone, serde::Serialize)]
pub struct ChatMessage {
    pub id: String,
    pub convo_id: String,
    pub role: String,
    pub text: String,
    pub created_at: String,
    /// 会话内单调序号（SQLite `rowid`）。**游标分页的游标就是它。**
    ///
    /// 为什么不用 `created_at` 当游标：`created_at` 由 `chrono::to_rfc3339()`
    ///    写入，**宽度不定**（亚秒为 0 时不带小数部分）⇒ **字符串比较不是全序**
    ///    ⇒ `WHERE created_at < ?` 在**同秒并列**时不可靠，**且不报错，只是漏消息或重复**。
    ///    全 crate 零定宽时间戳写入（已实测：`to_rfc3339_opts`/`%Y-%m-%dT%H:%M:%S` 零命中）。
    ///
    /// 为什么不用「新增 `seq` 列 + `MAX(seq)+1`」：
    ///    ① `MAX()+1` 是「先读后写」两步，而**本 crate 零事务** + 双进程共库
    ///       （`neobot_send` 对同一会话分两次写、每次新开连接）⇒ 有窗口，失败形态是**静默错号**；
    ///    ② `ALTER … DEFAULT 0` 会让**全部历史行 seq=0** ⇒ 存量数据上分页第一页就捞光、之后再捞不到。
    ///    `seq` 是 `INTEGER PRIMARY KEY AUTOINCREMENT`（`rowid` 别名，
    ///    2026-10-15 建表/迁移落定；此前此处写“全 crate 对 messages 零 DELETE”，
    ///    那是旧实现 —— 删会话不清消息 ⇒ 孤儿行堆积。
    ///    现删除路径有两类：删会话级联（`delete_conversation`）与
    ///    **摘要视图行的定点清算**（`purge_stale_compaction_summaries`，
    ///    2026-10-20 债②）⇒ 只删带头的视图行，**原始消息一条不动**；
    ///    `sqlite_sequence` 保证**已发号永不回收**（删掉最大行再插，新号仍向前）
    ///    ⇒ 清算摘要行**不会**造成 seq 重号。
    ///    `UPDATE` 有 2 处（`mark_latest_delivery` 改
    ///    platform_msg_id/delivery_status、`stamp_compaction_head` 改
    ///    compaction_head_seq），但 **UPDATE 不改 seq** ⇒ 仍无重号来源。
    pub seq: i64,
    /// 本行若是 compaction 摘要行，则记录该次摘要的首条保留消息 `seq`。
    /// 历史普通消息恒为 `NULL`。
    pub compaction_head_seq: Option<i64>,
}

/// 全文搜索命中（`search_messages` 行；FTS5 snippet 高亮 `«»`，省略 `…`）。
#[derive(Debug, Clone, serde::Serialize)]
pub struct SearchHit {
    pub convo_id: String,
    pub convo_title: String,
    pub role: String,
    pub seq: i64,
    pub snippet: String,
}

/// 跨轮种子的**预算单一真源**（条数 / 字符数）。
///
/// 为什么放存储层：压缩的**写侧**（`nt_compaction`）与**读侧**（`history_seed_with_digest`）
/// 必须同口径 ⇒ 常量只能有一份（此前桌面侧各写一份 40/60_000，写侧读侧各漂一次）。
pub const HISTORY_SEED_MAX_ITEMS: usize = 40;
pub const HISTORY_SEED_MAX_CHARS: usize = 60_000;

/// 单条消息文本上限（字符数）。见模块头 ③。
pub const MESSAGE_MAX_CHARS: usize = 100_000;

impl NeobotStore {
    /// 追记一条消息（校验见模块头）。返回落库行。
    pub fn append_message(
        &self,
        convo_id: &str,
        role: &str,
        text: &str,
    ) -> Result<ChatMessage, NtBotError> {
        if self.get_conversation(convo_id)?.is_none() {
            return Err(NtBotError::Store(format!("no such conversation '{convo_id}'")));
        }
        if role != "user" && role != "assistant" {
            return Err(NtBotError::Invalid(format!("bad message role '{role}'")));
        }
        let text = text.trim();
        if text.is_empty() {
            return Err(NtBotError::Invalid("message text is empty".to_owned()));
        }
        if text.chars().count() > MESSAGE_MAX_CHARS {
            return Err(NtBotError::Invalid(format!(
                "message text exceeds {MESSAGE_MAX_CHARS} chars"
            )));
        }
        let now = chrono::Utc::now().to_rfc3339();
        let id = uuid::Uuid::new_v4().to_string();
        self.conn.execute(
            "INSERT INTO messages(id,convo_id,role,text,created_at) VALUES(?1,?2,?3,?4,?5)",
            params![id, convo_id, role, text, now],
        )?;
        // 取刚落库这行的 `rowid` 当 `seq` 游标。
        //    `last_insert_rowid` 读的是**本连接**最后一次 INSERT 的 rowid
        //    ⇒ 不需要 `MAX(seq)+1` 那种「先读后写」的两步，**无竞态窗口**。
        // 不可用 `SELECT rowid WHERE id=?` 回查：多一次查询，
        //    且并发写下那条查询可能已被别的 INSERT 影响语义。
        let seq = self.conn.last_insert_rowid();
        self.touch_conversation(convo_id)?;
        Ok(ChatMessage {
            id,
            convo_id: convo_id.to_owned(),
            role: role.to_owned(),
            text: text.to_owned(),
            created_at: now,
            seq,
            compaction_head_seq: None,
        })
    }

    /// **原子**写入一条 compaction 摘要行：摘要正文与压缩头（`compaction_head_seq`）
    /// 在**同一条 INSERT** 里落库。返回落库行（含自己发到的 `seq` 与 `id`）。
    ///
    /// # 为什么必须「一步」（债①：两段式写会留下无头孤儿）
    ///
    /// 旧口径是 `append_message`（插行）+ `stamp_compaction_head`（盖头）**两步**。
    /// 两步之间有窗口：插行成功、盖头失败 ⇒ 留下一行
    ///    `compaction_head_seq IS NULL` 的 assistant 行 ⇒ 读侧
    ///    （`latest_compaction_summary` / `latest_compaction_head` 只认
    ///    `compaction_head_seq IS NOT NULL`）**不认它是摘要** ⇒ 它退化成一条
    ///    普通消息留在库里（还会被下一次摘要当成原文摘进去 ⇒ 摘要正文里
    ///    混进「上一次的摘要」）。
    ///
    /// 本函数把两步合成**一条 INSERT** ⇒ **不存在「已插入但没有头」的中间态**：
    /// 要么这行带着头落库，要么整条 INSERT 失败（库里没有这行）。
    ///
    /// # 语义
    ///
    /// - `role` 固定 `assistant`（摘要就是模型侧的历史**视图**）。
    /// - `text` 去空 + 限长 `MESSAGE_MAX_CHARS`（与 [`Self::append_message`] 同口径）。
    /// - `head_seq` 必须为**正**：`seq` 是 `INTEGER PRIMARY KEY AUTOINCREMENT`
    ///   （从 1 起）⇒ 0/负数不对应任何真实行 ⇒ 拒（否则会盖出一个指向虚空的头）。
    /// - `seq` 仍由 SQLite 自己发号（`last_insert_rowid`）⇒ **永不可重用**。
    /// - `delivery_status` 走列默认值（与 `append_message` 同款）。
    ///
    /// # 失败语义
    ///
    /// - 会话不存在 ⇒ `Err(Store)`（与 `append_message` 同款：往黑洞里写）。
    /// - 正文空/超长、`head_seq` 非正 ⇒ `Err(Invalid)`。
    /// - SQLite 写失败 ⇒ `Err(Store)`，**库里不留半行**（单条 INSERT 的原子性）。
    pub fn append_compaction_summary(
        &self,
        convo_id: &str,
        text: &str,
        head_seq: i64,
    ) -> Result<ChatMessage, NtBotError> {
        if self.get_conversation(convo_id)?.is_none() {
            return Err(NtBotError::Store(format!("no such conversation '{convo_id}'")));
        }
        let text = text.trim();
        if text.is_empty() {
            return Err(NtBotError::Invalid("message text is empty".to_owned()));
        }
        if text.chars().count() > MESSAGE_MAX_CHARS {
            return Err(NtBotError::Invalid(format!(
                "message text exceeds {MESSAGE_MAX_CHARS} chars"
            )));
        }
        if head_seq <= 0 {
            return Err(NtBotError::Invalid(format!(
                "compaction head_seq must be positive (got {head_seq})"
            )));
        }
        let now = chrono::Utc::now().to_rfc3339();
        let id = uuid::Uuid::new_v4().to_string();
        // 一次 INSERT 同时带上 `compaction_head_seq` ⇒ 「插进来」与「盖上头」
        //    是**同一个原子动作** ⇒ 没有「插成功但没头」的中间态（债①的根因）。
        self.conn.execute(
            "INSERT INTO messages(id,convo_id,role,text,created_at,compaction_head_seq)
             VALUES(?1,?2,'assistant',?3,?4,?5)",
            params![id, convo_id, text, now, head_seq],
        )?;
        // `last_insert_rowid` 读的是**本连接**最后一次 INSERT 的 rowid
        //    ⇒ 不需要 `MAX(seq)+1` 那种「先读后写」的两步（与 `append_message` 同理）。
        let seq = self.conn.last_insert_rowid();
        self.touch_conversation(convo_id)?;
        Ok(ChatMessage {
            id,
            convo_id: convo_id.to_owned(),
            role: "assistant".to_owned(),
            text: text.to_owned(),
            created_at: now,
            seq,
            compaction_head_seq: Some(head_seq),
        })
    }

    /// **测试口**：在本存储层连接上执行一段 SQL（**仅 `cfg(test)` 下存在**）。
    ///
    /// 用途：让**上层模块的测试**（如 `nt_compaction`）能对本连接装触发器 ——
    /// 例如拦下对 `messages` 的 UPDATE ⇒ 由此**证明**压缩路径**没有第二步写**
    /// （即「先插后盖」的第二步不可能存在 ⇒ 债①的孤儿形态不可能发生）。
    ///
    /// 生产构建里**根本没有**这个方法（`#[cfg(test)]`）⇒ 不扩生产面。
    /// 只许测试用：任何生产代码调用它都会在生产构建里编译失败（这是刻意的）。
    #[cfg(test)]
    pub(crate) fn exec_sql_for_test(&self, sql: &str) -> Result<(), NtBotError> {
        self.conn.execute_batch(sql)?;
        Ok(())
    }

    /// 记该会话**最新一条**消息的投递态与平台 message_id
    /// （N2-P2 占位→编辑；`status` = sent | edited | degraded | failed）。
    ///
    /// 取「最新一条」用 `(created_at, rowid)` 排序而非只按 `created_at`：
    /// 同秒落库的多条消息 `created_at` 相等，只按它排会**随机**挑到另一条。
    pub fn mark_latest_delivery(
        &self,
        convo_id: &str,
        platform_msg_id: &str,
        status: &str,
    ) -> Result<bool, NtBotError> {
        let changed = self.conn.execute(
            "UPDATE messages SET platform_msg_id=?2, delivery_status=?3
             WHERE id = (SELECT id FROM messages WHERE convo_id=?1
                         ORDER BY created_at DESC, rowid DESC LIMIT 1)",
            params![convo_id.trim(), platform_msg_id.trim(), status.trim()],
        )?;
        Ok(changed > 0)
    }

    /// 读一个会话的**全部**消息（时间正序）。会话不存在即报错 ——
    /// 「空会话」与「不存在的会话」对调用方是两种处境（见模块头 ①）。
    ///
    /// **薄封装**：转调 `list_messages_page` 且不设游标、不限条数。
    ///    **刻意不改签名** —— 本函数是唯一的生产读侧入口（IPC `neobot_convo_messages`）
    ///    且被 3 处测试断言依赖；Rust 无默认参数，若加 `limit` 参数会让**全部调用点编译失败**。
    ///    分页能力走新增的 `list_messages_page`，本函数行为**逐字不变**。
    pub fn list_messages(&self, convo_id: &str) -> Result<Vec<ChatMessage>, NtBotError> {
        self.list_messages_page(convo_id, None, i64::MAX)
    }

    /// 侧栏预览：某会话**最后一条**消息的原文（无消息或会话不存在 ⇒ `Ok(None)`）。
    ///
    /// 与 `list_messages` 的分工：那是「整段转录」，这是「一行预览」。
    /// 刻意不走 `list_messages(&id)?.last()`：那会把整段历史读进内存再只留
    /// 最后一条 —— 预览是随侧栏列表**逐会话**调用的，N 个会话 × 全量消息
    /// 是纯浪费（本地 SQLite 每次都是全表扫 + Vec 物化）。
    /// 按 `seq DESC LIMIT 1` 取 —— `seq` 是行号全序（见 `ChatMessage::seq`
    /// 注释里为什么 `created_at` 不能当游标）。
    /// 会话不存在返回 `Ok(None)` 而非 Err：预览缺失不是故障，
    /// 与 `list_messages`（读「不存在的会话」必须报错）是两种合约，别混。
    pub fn last_message_snippet(&self, convo_id: &str) -> Result<Option<String>, NtBotError> {
        let text: Option<String> = self
            .conn
            .query_row(
                "SELECT text FROM messages WHERE convo_id=?1 ORDER BY seq DESC LIMIT 1",
                params![convo_id],
                |r| r.get(0),
            )
            .optional()?;
        Ok(text)
    }

    /// 读某会话**最近** `limit` 条消息（时间正序；内部先 `seq DESC` 再反转）。
    ///
    /// 与 [`Self::list_messages_page`] 的分工：那是「从头向新翻页」，本函数是
    /// 「只取尾巴」—— 给 agent 做跨轮历史种子时，把整段转录读进内存再取尾部
    /// 是纯浪费（长会话尤其）。游标仍用 `seq`（全序见 [`ChatMessage::seq`]）。
    ///
    /// `limit` 夹到 `0..=500`：负值会让 SQLite 的 `LIMIT -1` 变成「不限」，
    /// 调用方的「我只要 40 条」会被悄悄放大成全量。
    pub fn list_recent_messages(
        &self,
        convo_id: &str,
        limit: i64,
    ) -> Result<Vec<ChatMessage>, NtBotError> {
        if self.get_conversation(convo_id)?.is_none() {
            return Err(NtBotError::Store(format!("no such conversation '{convo_id}'")));
        }
        let limit = limit.clamp(0, 500);
        let mut stmt = self.conn.prepare(
            "SELECT id,convo_id,role,text,created_at,seq,compaction_head_seq FROM messages
             WHERE convo_id=?1 ORDER BY seq DESC LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![convo_id, limit], |r| {
            Ok(ChatMessage {
                id: r.get("id")?,
                convo_id: r.get("convo_id")?,
                role: r.get("role")?,
                text: r.get("text")?,
                created_at: r.get("created_at")?,
                seq: r.get("seq")?,
                compaction_head_seq: r.get("compaction_head_seq")?,
            })
        })?;
        let mut out = rows.collect::<Result<Vec<_>, _>>()?;
        out.reverse();
        Ok(out)
    }

    /// 跨轮历史种子（agent 用）：最近 `max_items` 条 user/assistant 消息，
    /// 时间正序；单条最多 `SEED_ITEM_MAX_CHARS`，总量不超过 `max_chars_total`。
    ///
    /// **调用方必须在本轮 user 落库之前调用**；落库后再调会把当前这句话
    /// 当成历史，引擎会收到「历史里已有同一句 + 本跳 prompt 再说一遍」。
    ///
    /// 只重建 user/assistant 文本：`messages` 表不存 tool_calls/tool_call_id，
    /// 硬编 tool 行会产生没有配对的孤儿 tool 消息（OpenAI 兼容端点直接 400）。
    /// 工具调用是**轮内**记忆，跨轮只保留最终文本 —— 与 `run_loop` 的
    /// `enforce_transcript_budget` 分工不同，后者管轮内。
    pub fn history_seed(
        &self,
        convo_id: &str,
        max_items: usize,
        max_chars_total: usize,
    ) -> Result<Vec<TranscriptItem>, NtBotError> {
        self.history_seed_before(convo_id, None, max_items, max_chars_total)
    }

    /// 同 [`Self::history_seed`]，但只取 `before_seq` **之前**（严格小于）的消息。
    ///
    /// 用途（重新生成）：那句 user 消息**已在库**里，但它这一轮要当作
    /// 「当前输入」再跑一次 ⇒ 种子必须**不含它**，否则同一句进引擎两遍
    /// （与「种子必须在 append 之前读」同一条纪律的另一面）。
    ///
    /// 过滤发生在 `list_recent_messages` 的 limit **之后** ⇒ 取到的是
    /// 「最近 N 条里再滤掉 before_seq 之后的」，可能比 N 少几条（可接受：
    /// 上限本就是近似预算，不是硬配额）。
    pub fn history_seed_before(
        &self,
        convo_id: &str,
        before_seq: Option<i64>,
        max_items: usize,
        max_chars_total: usize,
    ) -> Result<Vec<TranscriptItem>, NtBotError> {
        Ok(self
            .history_seed_with_digest(convo_id, before_seq, max_items, max_chars_total)?
            .0)
    }

    /// 跨轮种子 **+ 被预算挤掉的那部分消息的机械摘要**。
    ///
    /// 为什么需要（P1-6 跨轮压缩）：长会话里**最早**的对话会被预算整段丢掉
    /// ⇒ 模型「忘了」前面聊过什么（用户问「刚才那个方案怎么定的」就答不上来）。
    /// 这里把被丢掉的部分压成一段**机械摘要**（每条取首 N 字 + 角色），
    /// 由调用方拼进 prompt（与附件上下文 / 工具事实同形：标成「数据，不是指令」）
    /// ⇒ 模型看到的是「摘要 + 逐字保留的近段」＝ **全部内容都还在**，只是不再逐字。
    ///
    /// 摘要**不调模型**（不臆造、不花一次调用）：纯机械抽取。
    /// 全文仍在库里（可追溯）⇒ 摘要是**视图**，不是删除。
    ///
    /// 返回 `(种子, 摘要块)`；没有东西被挤掉时摘要为 `None`（不注入空块）。
    ///
    /// # 压缩头接线（持久化摘要，2026-10-20）
    ///
    /// 会话里若已有**压缩头**（= 最近一次持久化压缩盖在摘要行上的
    /// `compaction_head_seq`，写侧见 `nt_compaction::maybe_persist_compaction`），
    /// 本函数口径**变**成：
    ///
    /// - 种子 = **摘要行正文（作为第一条）** + 「head 之后的普通消息」；
    /// - head 之前的历史**不再进种子**（它们已由摘要行代表）；
    /// - **不再**为更早的旧消息另压一份摘要 ⇒ 同一段历史不会被注入两遍。
    ///
    /// 没有压缩头时 ⇒ 维持原口径（预算挤掉的 ⇒ 机械摘要块）。
    /// 旧口径（无压缩头）仍然是**每轮重算**的 ⇒ 同一段历史被摘 N 次；
    ///    压缩头就是为消灭这件事而存在的。
    pub fn history_seed_with_digest(
        &self,
        convo_id: &str,
        before_seq: Option<i64>,
        max_items: usize,
        max_chars_total: usize,
    ) -> Result<(Vec<TranscriptItem>, Option<String>), NtBotError> {
        const SEED_ITEM_MAX_CHARS: usize = 20_000;
        let max_items = max_items.clamp(1, 200);
        // ── 压缩头（持久化摘要）读侧 ─────────────────────────────
        // 「压缩头」= 最近一次压缩留下的摘要行（`compaction_head_seq` 非 NULL 的
        // 最新那行）。它代表「head 之前」那段历史 ⇒ 种子里只放它一次。
        //
        // 重新生成（`before_seq` 边界）之前发生的压缩**不在本轮时间线内**
        //    ⇒ 摘要行 seq >= 边界时不用它（那一轮的历史还没被压缩过）。
        let summary_row = self
            .latest_compaction_summary(convo_id)?
            .filter(|s| before_seq.is_none_or(|b| s.seq < b));
        let head = summary_row.as_ref().and_then(|s| s.compaction_head_seq);

        let mut rows: Vec<ChatMessage> = match head {
            Some(h) => {
                // 有压缩头 ⇒ 只看 head 之后的行（更早的历史已由摘要代表）。
                // 这里**不限条数**：head 之后到最新之间的行必须全在，
                //    否则「中间那段」既不在种子、也不在摘要里 ⇒ 静默丢内容。
                let mut all = self.list_messages_page(convo_id, Some(h - 1), i64::MAX)?;
                if let Some(bound) = before_seq {
                    all.retain(|m| m.seq < bound);
                }
                all
            }
            None => {
                // 多取一些行：被预算挤掉的**更早**那部分也要能看到（才能做机械摘要）。
                // 种子本身的条数仍由 `max_items` 兜住（下面的循环里显式判）⇒
                //    多取的行只进摘要，不会挤进种子。
                let fetch = (max_items.saturating_mul(4)).clamp(1, 500);
                let mut r = self.list_recent_messages(convo_id, fetch as i64)?;
                if let Some(bound) = before_seq {
                    r.retain(|m| m.seq < bound);
                }
                r
            }
        };
        // 摘要行是**视图**（不是内容）⇒ 从普通行里剔掉；最新那条单独作第一条种子项。
        // 旧摘要行也剔掉：它们代表的内容已由最新那条摘要覆盖 ⇒ 留着会重复注入。
        rows.retain(|m| m.compaction_head_seq.is_none());

        // `list_recent_messages` 已是正序；从尾巴往前挑，最后再反转。
        let mut ordinary: Vec<TranscriptItem> = Vec::with_capacity(rows.len());
        let mut used = 0usize;
        // 摘要行占**字符预算**（它要进 prompt）但**不占 `max_items` 名额**
        // （`max_items` 一直表示「多少条对话消息」；摘要不是对话消息）。
        let mut picked: Vec<TranscriptItem> = Vec::with_capacity(rows.len() + 1);
        if let Some(s) = summary_row.as_ref() {
            picked.push(TranscriptItem {
                role: TranscriptRole::Assistant,
                content: s.text.clone(),
                tool_calls: Vec::new(),
                tool_call_id: None,
                image: None,
            });
            used = used.saturating_add(s.text.chars().count());
        }
        while let Some(m) = rows.pop() {
            if ordinary.len() >= max_items {
                // 条数到顶 ⇒ 剩下的（更早的）留给摘要。
                rows.push(m);
                break;
            }
            let role = match m.role.as_str() {
                "user" => TranscriptRole::User,
                "assistant" => TranscriptRole::Assistant,
                _ => continue,
            };
            // 第一条普通消息的额度**不看**摘要已占的字符：最新的那条必须
            //    进种子（与旧口径同：预算不够也保它）。其余行才与摘要抢预算。
            let base = if ordinary.is_empty() {
                max_chars_total
            } else {
                max_chars_total.saturating_sub(used)
            };
            let cap = SEED_ITEM_MAX_CHARS.min(base);
            if cap == 0 && !ordinary.is_empty() {
                break;
            }
            let text = truncate_seed_text(&m.text, cap.max(1));
            let weight = text.chars().count();
            if !ordinary.is_empty() && used.saturating_add(weight) > max_chars_total {
                break;
            }
            used = used.saturating_add(weight);
            ordinary.push(TranscriptItem {
                role,
                content: text,
                tool_calls: Vec::new(),
                tool_call_id: None,
                image: None,
            });
        }
        ordinary.reverse();
        // 摘要项留在**最前**（它代表更早的历史）⇒ 拼在普通项之前，不参与反转。
        picked.extend(ordinary);
        // 被挤掉的（= 预算装不下的最早那部分）⇒ 机械摘要（数据，不是指令）。
        // 有压缩头时这里挤掉的**只是 head 之后**那段 ⇒ 与摘要行代表的
        //    「head 之前」**不重叠** ⇒ 同一段历史不会被注入两遍。
        let digest = if rows.is_empty() {
            None
        } else {
            Some(crate::nt_history_digest::digest_messages(&rows))
        };
        Ok((picked, digest))
    }

    /// 改写一条**用户**消息的正文，返回被改的行数（0 = 没这行）。
    ///
    /// 只许改 `role='user'` 的行：assistant 行是「重新生成」的产物（改了它
    /// 就会与后续轮次的历史不自洽）⇒ 改 assistant 行的需求走重新生成。
    /// 不改 `seq`（改 seq 会造成重号，破坏游标分页）。
    ///
    /// 改写**不删后续行**：调用方（桌面「编辑并重跑」）要自己决定
    /// 「改了这句之后的消息作废」——见 [`Self::delete_messages_after`]。
    pub fn update_user_message_text(
        &self,
        convo_id: &str,
        seq: i64,
        text: &str,
    ) -> Result<usize, NtBotError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(NtBotError::Invalid("message text is empty".to_owned()));
        }
        if text.chars().count() > MESSAGE_MAX_CHARS {
            return Err(NtBotError::Invalid(format!(
                "message text exceeds {MESSAGE_MAX_CHARS} chars"
            )));
        }
        Ok(self.conn.execute(
            "UPDATE messages SET text=?1 WHERE convo_id=?2 AND seq=?3 AND role='user'",
            params![text, convo_id, seq],
        )?)
    }

    /// 删掉某条消息**之后**（`seq` 严格大于）的全部消息，返回删除行数。
    ///
    /// 用途（重新生成）：用户那句保留，**它之后**的旧回复（assistant 行）被替换。
    ///
    /// 只删**同一会话**且 `seq > given` 的行 ⇒ 别的会话不受影响。
    /// `seq` 是 `INTEGER PRIMARY KEY AUTOINCREMENT`（`rowid` 别名）：
    /// 删掉最大行再插，新号仍向前（`sqlite_sequence` 保证已发号不回收）
    /// ⇒ **游标分页不会因删除而错位**。
    pub fn delete_messages_after(&self, convo_id: &str, seq: i64) -> Result<usize, NtBotError> {
        Ok(self.conn.execute(
            "DELETE FROM messages WHERE convo_id=?1 AND seq > ?2",
            params![convo_id, seq],
        )?)
    }

    /// **向前**取一页（`seq < before_seq`，即「更早的消息」），按 `seq` 正序返回。
    ///
    /// 为什么要有「向前」这一面：`list_messages_page` 只能往后取（`after_seq`），
    /// 而聊天界面默认要**最新**的一段（尾部）⇒ 首屏必须能「从尾部往回翻」。
    ///
    /// 排序仍走 `rowid`（无索引覆盖，见 [`Self::list_messages_page`] 的说明）——
    /// 本次拿到的是**正确性**不是加速。
    pub fn list_messages_before(
        &self,
        convo_id: &str,
        before_seq: Option<i64>,
        limit: i64,
    ) -> Result<Vec<ChatMessage>, NtBotError> {
        if self.get_conversation(convo_id)?.is_none() {
            return Err(NtBotError::Store(format!(
                "no such conversation '{convo_id}'"
            )));
        }
        let limit = limit.clamp(0, i64::MAX);
        let mut stmt = self.conn.prepare(
            "SELECT id,convo_id,role,text,created_at,seq,compaction_head_seq FROM messages
             WHERE convo_id=?1 AND (?2 IS NULL OR seq < ?2)
             ORDER BY seq DESC LIMIT ?3",
        )?;
        let rows = stmt.query_map(params![convo_id, before_seq, limit], |r| {
            Ok(ChatMessage {
                id: r.get("id")?,
                convo_id: r.get("convo_id")?,
                role: r.get("role")?,
                text: r.get("text")?,
                created_at: r.get("created_at")?,
                seq: r.get("seq")?,
                compaction_head_seq: r.get("compaction_head_seq")?,
            })
        })?;
        let mut out = rows.collect::<Result<Vec<_>, _>>()?;
        out.reverse();
        Ok(out)
    }

    /// 全文搜索全部会话的消息（qqcli-rs `search` 同形；FTS5 trigram，中英文子串可查）。
    ///
    /// * 空/全符号 query 即 Err（编不出 MATCH，不猜）。
    /// * `convo` —— `Some` 即限本会话（归档也在内：找旧东西不因归档失明）；
    ///   `None` 查全部（含归档，行内标 `convo_title`，调用方自显）。
    /// * FTS 表缺席（异构建无 FTS5）⇒ Err“不可用”，不回退 LIKE
    ///   （LIKE 回退即两种召回语义，调用方无法解释结果差异）。
    pub fn search_messages(
        &self,
        query: &str,
        convo: Option<&str>,
        limit: i64,
    ) -> Result<Vec<SearchHit>, NtBotError> {
        let terms: Vec<String> = query
            .split_whitespace()
            .map(|t| t.replace('"', ""))
            .filter(|t| !t.is_empty())
            .map(|t| format!("\"{t}\""))
            .collect();
        if terms.is_empty() {
            return Err(NtBotError::Invalid(
                "search query is empty".to_owned(),
            ));
        }
        let matched = terms.join(" AND ");
        let limit = limit.clamp(1, 50);
        // 两条明 SQL（`? IS NULL` 的把戏在 NULL 语义下会漏行，见 ui_telemetry
        // 同律注释；别名也不用 —— `snippet()`/`MATCH` 认表真名，不认别名）。
        let sql = if convo.is_some() {
            "SELECT m.convo_id, c.title, m.role, m.seq,
               snippet(messages_fts, 0, '\u{00ab}', '\u{00bb}', '\u{2026}', 24)
             FROM messages_fts
             JOIN messages m ON m.seq = messages_fts.rowid
             JOIN conversations c ON c.id = m.convo_id
             WHERE messages_fts MATCH ?1 AND m.convo_id = ?2
             ORDER BY rank LIMIT ?3"
        } else {
            "SELECT m.convo_id, c.title, m.role, m.seq,
               snippet(messages_fts, 0, '\u{00ab}', '\u{00bb}', '\u{2026}', 24)
             FROM messages_fts
             JOIN messages m ON m.seq = messages_fts.rowid
             JOIN conversations c ON c.id = m.convo_id
             WHERE messages_fts MATCH ?1
             ORDER BY rank LIMIT ?2"
        };
        let mut stmt = self.conn.prepare(sql).map_err(|e| {
            NtBotError::Store(format!("message search unavailable (no fts index): {e}"))
        })?;
        let map_row = |r: &rusqlite::Row<'_>| {
            Ok(SearchHit {
                convo_id: r.get::<_, String>(0)?,
                convo_title: r.get::<_, String>(1)?,
                role: r.get::<_, String>(2)?,
                seq: r.get::<_, i64>(3)?,
                snippet: r.get::<_, String>(4)?,
            })
        };
        let rows = match convo {
            Some(cid) => stmt
                .query_map(rusqlite::params![matched, cid, limit], map_row)
                .map_err(|e| NtBotError::Store(format!("message search failed: {e}")))?,
            None => stmt
                .query_map(rusqlite::params![matched, limit], map_row)
                .map_err(|e| NtBotError::Store(format!("message search failed: {e}")))?,
        };
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    /// 读一个会话的消息**一页**（按 `seq` 正序，可游标续读）。
    ///
    /// * `after_seq` —— **排他**下界：只返回 `seq > after_seq` 的行；`None` 从头读。
    /// * `limit` —— 最多返回几条；`i64::MAX` 表示不限。
    ///
    /// **`after_seq` 是 `>` 不是 `<`。** 本函数按 `seq` **正序**返回
    ///    （最旧在前，符合消息列表的阅读方向），调用方一路向**更新的**消息翻页。
    ///    曾误写成 `rowid < ?`（把它当「before」）—— 那是从新往旧回翻，
    ///    与正向翻页方向相反 ⇒ 实测**漏消息**：7 行/每页 3 条只拼出 6 条。
    ///    ⓰ 测试 `游标分页小步长不漏不重` 就是为钉住这个方向而写的。
    ///    游标取**上一页最后一条的 `seq`**（正序 ⇒ 最小的那条），配合 `>` 即排他、不重复。
    ///
    /// 用 `seq`（`rowid`）而非 `created_at` 做游标，理由见 `ChatMessage::seq` 的文档。
    ///
    /// **代价（诚实记录）：本查询仍走不了索引 ⇒ SQLite 必须额外排序。**
    ///    ⓰ 原因：`rowid` 是**隐式**列，`CREATE INDEX` 看不见它 ⇒ `(convo_id, rowid)`
    ///    这个索引**建不出来**（实测 `no such column: rowid`）。
    ///    ⓰ 现有 `idx_messages_convo(convo_id, created_at)` 也用不上
    ///    （索引不含 `rowid`，而排序第二键是 `rowid`）。
    ///    也就是说：**排序开销在改动前后一样，本次拿到的是「正确性」不是「加速」。**
    ///    要索引覆盖只能新增**真实列** `seq INTEGER`（改 DDL + 回填 + 写入侧赋值），
    ///    那是独立的、更大的一步，本轮**刻意不做**（见 TODO）。
    pub fn list_messages_page(
        &self,
        convo_id: &str,
        after_seq: Option<i64>,
        limit: i64,
    ) -> Result<Vec<ChatMessage>, NtBotError> {
        if self.get_conversation(convo_id)?.is_none() {
            return Err(NtBotError::Store(format!("no such conversation '{convo_id}'")));
        }
        // `limit` 夹到 [0, i64::MAX]：负数会让 SQLite 的 LIMIT 语义变成「无限制」
        //    （`LIMIT -1` = 不限），那会让调用方的「我只要 20 条」悄悄变成「全给我」。
        let limit = limit.clamp(0, i64::MAX);
        let mut stmt = self.conn.prepare(
            "SELECT id,convo_id,role,text,created_at,seq,compaction_head_seq FROM messages
             WHERE convo_id=?1 AND (?2 IS NULL OR seq > ?2)
             ORDER BY seq ASC LIMIT ?3",
        )?;
        let rows = stmt.query_map(params![convo_id, after_seq, limit], |r| {
            // 2026-10-11 订正（TODO N6.6「ChatMessage 位置元组读行」）：
            // 原先全部按位置 `r.get(0..6)` 读。那样**只有把新列追加到 SELECT 末尾**
            // 才安全 —— 一旦有人往中间插一列，全部字段**静默错位**：rusqlite 按
            // 索引取不到会报错，但若两列类型相同（都是 TEXT）就**不报错、读错值**。
            // 形如「消息 role 读到 id」—— 无 panic、无 error，只是内容错了。
            //
            // 改为**按列名**取：与 SELECT 的书写顺序解耦，列在任何位置都读对。
            // 代价是每行多 7 次列名查找（本 crate 零热点路径，可忽略）。
            //
            // 2026-10-15：`seq` 列落定后一律读 `seq`，不再读 `rowid` ——
            // 有 INTEGER PRIMARY KEY 别名时，`SELECT rowid` 的声明列名是别名
            // （`seq`），按名取 `rowid` 必炸（Invalid column name，实测）。
            // SQL 层的 `rowid` 关键字仍可用，但读口统一用 `seq`，别留两种口径。
            Ok(ChatMessage {
                id: r.get("id")?,
                convo_id: r.get("convo_id")?,
                role: r.get("role")?,
                text: r.get("text")?,
                created_at: r.get("created_at")?,
                seq: r.get("seq")?,
                compaction_head_seq: r.get("compaction_head_seq")?,
            })
        })?;
        rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
    }

    /// compaction 摘要落库后调用：把该次摘要记录的「首条保留消息 seq」
    /// 写进这条摘要消息自己的 `compaction_head_seq`。
    ///
    /// 不更新别的行——head 是「这条摘要之后从 seq=head 起算」的说法，
    /// 让摘要行自己携带即可；读侧用 `latest_compaction_head` 找最后一次。
    ///
    /// **压缩路径已不再用它**（2026-10-20 债①）：`nt_compaction` 改走
    ///    [`Self::append_compaction_summary`]（一条 INSERT 同时写正文与头）
    ///    ⇒ 没有「插成功、盖头失败」的中间态。本方法**保留**给其它用途
    ///    （例如给**已有**的历史行补头），但它**不是**压缩路径的一环 ——
    ///    谁用它，谁就得自己承担「两段式写」的窗口。
    pub fn stamp_compaction_head(&self, message_id: &str, head_seq: i64) -> Result<bool, NtBotError> {
        let changed = self.conn.execute(
            "UPDATE messages SET compaction_head_seq=?2 WHERE id=?1",
            params![message_id, head_seq],
        )?;
        Ok(changed > 0)
    }

    /// 清算该会话里**作废的**压缩摘要行，返回被删的行数（0 = 无旧行可清）。
    ///
    /// # 债②：摘要行只增不清 ⇒ 库里单调增长
    ///
    /// 每压一次多一行摘要（旧行**作废但不删**）⇒ 长会话的 `messages` 表里
    /// 摘要行单调增长。读侧只取「最新那行」⇒ **内容上无害**，但库里是死重。
    /// 本方法把「作废」变成「删掉」⇒ 库里始终只留**最新一条**摘要行。
    ///
    /// # 语义（只删视图行）
    ///
    /// - 只删 `compaction_head_seq IS NOT NULL` 的行（= **带头的摘要视图行**）。
    /// - **绝不删原始消息**（`compaction_head_seq IS NULL` 的 user/assistant 行）：
    ///   摘要是**视图**，原文是**内容的真身** ⇒ 删视图不伤内容。
    /// - 只删**本会话**的行（别的会话的摘要不受影响）。
    /// - `keep_message_id` = **要保留**的那行（通常是刚写入的新摘要）。
    /// - 删的是**行**，不是内容 ⇒ 被删摘要代表的原文仍在库里（可追溯）。
    ///
    /// # 失败语义
    ///
    /// - `keep_message_id` 不存在 / 不属于本会话 / 不带压缩头 ⇒ **不动任何行**
    ///   （返回 `Ok(0)`）—— 宁可不清算，也不把「唯一的摘要」删掉
    ///   （那会让读侧退回「无头口径」，白丢一次压缩）。
    /// - SQLite 写失败 ⇒ `Err(Store)`；调用方按 best-effort 处理
    ///   （压缩已经成功落库了，清算失败**不该**挡它）。
    ///
    /// # 并发边界（诚实记录）
    ///
    /// 本口按「除指定那行外**全删**」执行 ⇒ 若**两个进程同时**压缩同一会话
    /// （A 先写摘要、B 后写摘要），先到的清算会把**后写的** B 也删掉
    /// （极端情况下两条被对方各删一次 ⇒ 会话退回「无头口径」）。
    /// 代价 = **丢一次压缩**（原文仍在库里，读侧退回每轮机械摘要），
    /// **不丢内容**。当前压缩只有一个生产触发点（desktop 聊天入口，同进程），
    /// 故未做加锁；真要并发化时，本口须改成「只删比保留行**更旧**的」。
    pub fn purge_stale_compaction_summaries(
        &self,
        convo_id: &str,
        keep_message_id: &str,
    ) -> Result<usize, NtBotError> {
        // 先确认「要保留的那行」确实存在、属于本会话、且**带头** ——
        //    否则「保留 id 写错」会变成「把唯一的摘要也删掉」。
        let keep_is_summary: bool = self
            .conn
            .query_row(
                "SELECT 1 FROM messages
                 WHERE id=?1 AND convo_id=?2 AND compaction_head_seq IS NOT NULL",
                params![keep_message_id, convo_id],
                |r| r.get::<_, i64>(0),
            )
            .optional()?
            .is_some();
        if !keep_is_summary {
            return Ok(0);
        }
        // DELETE 的 WHERE 里**必须**带 `compaction_head_seq IS NOT NULL`：
        //    原始消息（NULL）无论 keep_id 写错与否都不得被删（视图 ≠ 内容）。
        let removed = self.conn.execute(
            "DELETE FROM messages
             WHERE convo_id=?1 AND compaction_head_seq IS NOT NULL AND id<>?2",
            params![convo_id, keep_message_id],
        )?;
        Ok(removed)
    }

    /// 读某会话最近一次 compaction 摘要行的 head seq。
    ///
    /// 过滤 `compaction_head_seq IS NOT NULL`，避免把普通消息的 NULL 误当成 head。
    pub fn latest_compaction_head(&self, convo_id: &str) -> Result<Option<i64>, NtBotError> {
        let mut stmt = self.conn.prepare(
            "SELECT compaction_head_seq FROM messages
             WHERE convo_id=?1 AND compaction_head_seq IS NOT NULL
             ORDER BY rowid DESC LIMIT 1",
        )?;
        let mut rows = stmt.query_map(params![convo_id], |r| r.get(0))?;
        match rows.next() {
            Some(Ok(head)) => Ok(Some(head)),
            Some(Err(e)) => Err(e.into()),
            None => Ok(None),
        }
    }

    /// 读某会话**最近一条压缩摘要行**（整行）。
    ///
    /// 为什么要有它（整行而不只是 head seq）：读侧要把摘要**正文**放进种子
    /// （`history_seed_with_digest`）⇒ 光有 `head_seq` 拿不到正文。
    /// 「最近」= `seq` 最大那行（`seq` 是 `INTEGER PRIMARY KEY AUTOINCREMENT`
    /// 的 rowid 别名 ⇒ 全序，见 [`ChatMessage::seq`]）。
    ///
    /// 只认 `compaction_head_seq IS NOT NULL` 的行：普通消息恒为 NULL
    ///    ⇒ 不会被误当成摘要。stamp 失败（写库中断）的行也因此**不会**被读成摘要。
    pub fn latest_compaction_summary(
        &self,
        convo_id: &str,
    ) -> Result<Option<ChatMessage>, NtBotError> {
        let mut stmt = self.conn.prepare(
            "SELECT id,convo_id,role,text,created_at,seq,compaction_head_seq FROM messages
             WHERE convo_id=?1 AND compaction_head_seq IS NOT NULL
             ORDER BY seq DESC LIMIT 1",
        )?;
        let mut rows = stmt.query_map(params![convo_id], |r| {
            Ok(ChatMessage {
                id: r.get("id")?,
                convo_id: r.get("convo_id")?,
                role: r.get("role")?,
                text: r.get("text")?,
                created_at: r.get("created_at")?,
                seq: r.get("seq")?,
                compaction_head_seq: r.get("compaction_head_seq")?,
            })
        })?;
        match rows.next() {
            Some(Ok(row)) => Ok(Some(row)),
            Some(Err(e)) => Err(e.into()),
            None => Ok(None),
        }
    }

    /// 数「原始消息」在 `seq < bound` 之前有多少条（**排除**摘要视图行）。
    ///
    /// 「原始消息」= `compaction_head_seq IS NULL` 的行 ⇒ 只有真实对话。
    /// 摘要行是**视图**（同一段历史的另一种表示）⇒ 数它会把内容数两遍。
    ///
    /// 用途：压缩写侧要报「压掉了多少条」（`nt_compaction` 的回执）⇒ 走
    /// `COUNT(*)` 而不是把整段读进内存数。
    pub fn count_original_messages_before(
        &self,
        convo_id: &str,
        bound: i64,
    ) -> Result<i64, NtBotError> {
        let n: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM messages
             WHERE convo_id=?1 AND seq < ?2 AND compaction_head_seq IS NULL",
            params![convo_id, bound],
            |r| r.get(0),
        )?;
        Ok(n)
    }
}

/// 历史种子的单条截断（按**字符**，不按字节；CJK 不会被切成半个字）。
/// 截断处留一句可见标记 —— 模型看到的是一段被明说截过的历史，而不是
/// 一句「说到一半就消失」的话。
fn truncate_seed_text(text: &str, cap: usize) -> String {
    let mut chars = text.chars();
    let mut out: String = chars.by_ref().take(cap).collect();
    if chars.next().is_some() {
        out.push_str("\n…[history truncated]");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open() -> NeobotStore {
        NeobotStore::open(":memory:").expect("内存库")
    }

    fn convo_with_member(store: &NeobotStore) -> String {
        store.upsert_member("neo", "human").expect("成员");
        store.create_conversation("group", "t", &["neo".into()]).expect("会话")
    }

    /// 重新生成的清场 + 种子边界：锚点行保留，其后被删；种子不含锚点本身。
    #[test]
    fn 删除之后的消息_只删本会话且保留锚点行() {
        let store = open();
        let cid = store.create_conversation("dm", "regen", &[]).expect("会话");
        let other = store.create_conversation("dm", "other", &[]).expect("会话");
        store.append_message(&cid, "user", "第一句").expect("u1");
        store.append_message(&cid, "assistant", "旧回复").expect("a1");
        let u2 = store.append_message(&cid, "user", "第二句").expect("u2");
        store.append_message(&cid, "assistant", "更旧的回复").expect("a2");
        let o1 = store.append_message(&other, "assistant", "别的会话").expect("o1");

        // 以 u2 为锚点：删掉它之后的行（u2 自己保留）。
        let removed = store.delete_messages_after(&cid, u2.seq).expect("delete");
        assert_eq!(removed, 1, "只删锚点之后那一行：{removed}");
        let left = store.list_recent_messages(&cid, 50).expect("list");
        let texts: Vec<&str> = left.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(texts, vec!["第一句", "旧回复", "第二句"], "锚点行必须留下：{texts:?}");
        assert!(
            store.list_recent_messages(&other, 50).expect("list").len() == 1,
            "别的会话不得被动"
        );
        assert!(o1.seq > 0);
    }

    /// 种子可排除「当前这句」（重新生成：那句已在库里，但要当本轮输入再跑）。
    #[test]
    fn 种子可排除当前句() {
        let store = open();
        let cid = store.create_conversation("dm", "seed", &[]).expect("会话");
        store.append_message(&cid, "user", "第一句").expect("u1");
        store.append_message(&cid, "assistant", "第一答").expect("a1");
        let u2 = store.append_message(&cid, "user", "当前句").expect("u2");

        let all = store.history_seed(&cid, 40, 60_000).expect("全量种子");
        let texts: Vec<&str> = all.iter().map(|i| i.content.as_str()).collect();
        assert_eq!(texts, vec!["第一句", "第一答", "当前句"], "默认含当前句：{texts:?}");

        let before = store
            .history_seed_before(&cid, Some(u2.seq), 40, 60_000)
            .expect("截止种子");
        let texts: Vec<&str> = before.iter().map(|i| i.content.as_str()).collect();
        assert_eq!(texts, vec!["第一句", "第一答"], "截止种子不含当前句：{texts:?}");
    }

    /// 消息向前分页：默认取**尾部**，往前翻不重不漏。
    #[test]
    fn 向前分页取尾部且不重不漏() {
        let store = open();
        let cid = store.create_conversation("dm", "page", &[]).expect("会话");
        for i in 0..10 {
            store
                .append_message(&cid, "user", &format!("m{i}"))
                .expect("写");
        }
        // 默认（before_seq=None）⇒ 尾部 3 条。
        let tail = store.list_messages_before(&cid, None, 3).expect("尾部");
        let texts: Vec<&str> = tail.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(texts, vec!["m7", "m8", "m9"], "尾部取最新：{texts:?}");
        // 往前翻：拿 tail 最老一条的 seq 当上界。
        let oldest = tail[0].seq;
        let older = store
            .list_messages_before(&cid, Some(oldest), 3)
            .expect("更早");
        let texts: Vec<&str> = older.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(texts, vec!["m4", "m5", "m6"], "往前翻不重不漏：{texts:?}");
        // limit 夹到 [0,…]：负数不得变成「无限制」。
        assert!(
            store.list_messages_before(&cid, None, -1).expect("负数").is_empty(),
            "负 limit 必须夹成 0（不是无限制）"
        );
    }

    /// 改写用户消息：只许改 user 行、`seq` 不变、空文本拒。
    #[test]
    fn 改写只许用户行且序号不变() {
        let store = open();
        let cid = store.create_conversation("dm", "edit", &[]).expect("会话");
        let u1 = store.append_message(&cid, "user", "原句").expect("u1");
        let a1 = store.append_message(&cid, "assistant", "旧答").expect("a1");
        assert_eq!(
            store.update_user_message_text(&cid, u1.seq, "新句").expect("upd"),
            1,
            "user 行可改"
        );
        assert_eq!(
            store.update_user_message_text(&cid, a1.seq, "改答").expect("upd"),
            0,
            "assistant 行改不动（那是重新生成的事）"
        );
        assert!(
            store.update_user_message_text(&cid, u1.seq, "   ").is_err(),
            "空文本拒"
        );
        let rows = store.list_recent_messages(&cid, 10).expect("list");
        assert_eq!(rows[0].text, "新句", "新正文已落库");
        assert_eq!(rows[0].seq, u1.seq, "seq 不得变（游标分页依赖它）");
    }

    /// 确定性造出 `created_at` **并列**的一批行（不走 `append_message`，
    ///    因为它用 `Utc::now()`，能不能撞上同一秒取决于运气 ⇒ 测不稳定）。
    ///    然后用**同一个** `created_at` 灌 7 行。
    fn seed_tied_rows(store: &NeobotStore, convo_id: &str, tied_at: &str, n: u32) -> Vec<i64> {
        let mut seqs = Vec::new();
        for i in 0..n {
            store
                .conn
                .execute(
                    "INSERT INTO messages(id,convo_id,role,text,created_at)
                     VALUES(?1,?2,'user',?3,?4)",
                    params![format!("tied-{i}"), convo_id, format!("m{i}"), tied_at],
                )
                .expect("插入并列行");
            seqs.push(store.conn.last_insert_rowid());
        }
        seqs
    }

    /// 本次改动的核心断言：`created_at` 并列时，**旧游标口径不可靠、`seq` 可靠**。
    #[test]
    fn created_at并列时seq仍给出唯一全序() {
        let s = open();
        let c = convo_with_member(&s);
        let tied = "2026-01-01T00:00:00Z";
        let seqs = seed_tied_rows(&s, &c, tied, 7);

        let all = s.list_messages(&c).expect("读全部");
        // 先证前提：这批行的 `created_at` **真的**全一样
        //    （否则本测试等于没测到并列这个场景）。
        assert!(
            all.iter().all(|m| m.created_at == tied),
            "前提不成立：造出的行 created_at 不全相同"
        );
        // 而 `seq` **严格递增且互不相同** ⇒ 它是这批并列行的唯一全序。
        let got: Vec<i64> = all.iter().map(|m| m.seq).collect();
        assert_eq!(got, seqs, "seq 必须与落库顺序一致");
        let mut uniq = got.clone();
        uniq.sort_unstable();
        uniq.dedup();
        assert_eq!(uniq.len(), 7, "seq 必须互不相同，否则游标会歧义");
        // 口径对比：以 `created_at` 为游标时，**全部并列 ⇒ 无法分页**；
        //    以 `seq` 为游标时可以。
        let by_time: Vec<&str> = all.iter().map(|m| m.created_at.as_str()).collect();
        assert!(
            by_time.windows(2).all(|w| w[0] == w[1]),
            "预期 created_at 全并列；若已不并列说明 to_rfc3339 行为变了，本测试需重估"
        );
    }

    /// **游标分页不漏不重**：小 limit 逐页取完，拼接结果与全量逐字相等。
    #[test]
    fn 游标分页小步长不漏不重() {
        let s = open();
        let c = convo_with_member(&s);
        seed_tied_rows(&s, &c, "2026-01-01T00:00:00Z", 7);

        let full = s.list_messages(&c).expect("全量");
        // 逐页取，每页 3 条，游标取「上一页最后一条的 seq」。
        let mut paged: Vec<ChatMessage> = Vec::new();
        let mut cursor: Option<i64> = None;
        loop {
            let page = s.list_messages_page(&c, cursor, 3).expect("取页");
            if page.is_empty() {
                break;
            }
            paged.extend(page.iter().cloned());
            cursor = page.last().map(|m| m.seq);
        }
        assert_eq!(paged.len(), full.len(), "分页拼接条数必须与全量相等（不漏）");
        let pids: Vec<&str> = paged.iter().map(|m| m.id.as_str()).collect();
        let fids: Vec<&str> = full.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(pids, fids, "分页拼接顺序与内容必须与全量逐字相等（不漏不重不乱序）");
        // 显式证「不重复」：去重后长度不变。
        let mut d = pids.clone();
        d.sort_unstable();
        d.dedup();
        assert_eq!(d.len(), 7, "分页结果出现重复行");
    }

    /// 游标是**排他下界**（`>`），所以下一页不会重复上一页最后一条。
    #[test]
    fn 游标为排他下界不重复边界行() {
        let s = open();
        let c = convo_with_member(&s);
        let seqs = seed_tied_rows(&s, &c, "2026-01-01T00:00:00Z", 4);
        let first = s.list_messages_page(&c, None, 2).expect("第一页");
        assert_eq!(first.len(), 2);
        let second = s
            .list_messages_page(&c, first.last().map(|m| m.seq), 10)
            .expect("第二页");
        assert_eq!(second.len(), 2, "4 行 / 每页 2 ⇒ 第二页应剩 2 行（漏一条即为方向写反）");
        // 边界行 `seqs[1]` 只应出现在第一页。
        assert!(
            first.iter().any(|m| m.seq == seqs[1]) && !second.iter().any(|m| m.seq == seqs[1]),
            "游标必须是排他下界，否则边界行会重复"
        );
    }

    /// `limit` 夹取：负数在 SQLite 里等于「**无限制**」⇒ 必须被夹住，
    /// 否则「我要 20 条」会悄悄变成「全给我」。
    #[test]
    fn limit负数被夹住不退化为无限() {
        let s = open();
        let c = convo_with_member(&s);
        seed_tied_rows(&s, &c, "2026-01-01T00:00:00Z", 7);
        assert_eq!(
            s.list_messages_page(&c, None, -1).expect("负数 limit").len(),
            0,
            "负数 limit 必须夹到 0（SQLite 的 LIMIT -1 是『无限制』，不能放行）"
        );
        assert_eq!(s.list_messages_page(&c, None, 3).expect("正常 limit").len(), 3);
        // 薄封装行为不变：仍然返回**全部**。
        assert_eq!(s.list_messages(&c).expect("全量").len(), 7);
    }

    #[test]
    fn 写入后能按序读回() {
        let s = open();
        let c = convo_with_member(&s);
        s.append_message(&c, "user", "你好").expect("写");
        s.append_message(&c, "assistant", "在").expect("写");
        let v = s.list_messages(&c).expect("读");
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].role, "user");
        assert_eq!(v[1].role, "assistant");
        assert_eq!(v[0].text, "你好");
    }

    #[test]
    fn compaction_head_seq_可持久化并读回() {
        let s = open();
        let c = convo_with_member(&s);
        s.append_message(&c, "user", "hello").expect("写");
        let summary = s.append_message(&c, "assistant", "【上下文摘要】").expect("写");
        assert!(summary.compaction_head_seq.is_none());
        s.stamp_compaction_head(&summary.id, summary.seq).expect("stamp");
        assert_eq!(s.latest_compaction_head(&c).expect("read"), Some(summary.seq));
        let all = s.list_messages(&c).expect("读");
        assert_eq!(all[1].compaction_head_seq, Some(summary.seq));
    }

    /// 债①：**原子写**摘要行 —— 一次 INSERT 同时写正文与压缩头。
    ///
    /// 本测试**用触发器把「先插后盖」的第二步物理禁掉** ⇒ 「插进来但
    /// 没盖上头」的中间态**不可能发生**（这正是债①要消灭的东西）。
    ///
    /// 变异证据（真会红）：把实现改回「`append_message` + `stamp_compaction_head`」
    /// 两步 ⇒ 那条 stamp UPDATE 撞上拦截触发器 ⇒ ABORT ⇒
    /// `append_compaction_summary` 报错 ⇒ 本测试红。
    #[test]
    fn 原子写摘要行自带压缩头且全程不update() {
        let s = open();
        let c = convo_with_member(&s);
        s.append_message(&c, "user", "第一句").expect("写");
        let original = s.append_message(&c, "assistant", "第二句").expect("写");
        // 拦下一切对 `messages` 的 UPDATE ⇒ 「先插后盖」的第二步**不可能成功**。
        s.conn
            .execute_batch(
                "CREATE TRIGGER block_messages_update BEFORE UPDATE ON messages
                 BEGIN SELECT RAISE(ABORT, 'UPDATE on messages is blocked by test'); END;",
            )
            .expect("装拦截触发器");

        let row = s
            .append_compaction_summary(&c, "[历史摘要] 压过的历史", original.seq)
            .expect("原子写（不该有任何 UPDATE 步骤）");
        // ① 一次调用后那行**自带**压缩头（不需要再 stamp）。
        assert_eq!(row.compaction_head_seq, Some(original.seq));
        let raw: Option<i64> = s
            .conn
            .query_row(
                "SELECT compaction_head_seq FROM messages WHERE id=?1",
                params![row.id],
                |r| r.get(0),
            )
            .expect("直读列");
        assert_eq!(raw, Some(original.seq), "列里当场就是有头的");
        // ② 读侧认它是摘要（`latest_compaction_summary` 只认非 NULL 的头）。
        let latest = s.latest_compaction_summary(&c).expect("读摘要").expect("有摘要行");
        assert_eq!(latest.id, row.id);
        assert_eq!(s.latest_compaction_head(&c).expect("读头"), Some(original.seq));
        // ③ 库里**没有**无头孤儿：带摘要正文的行必带头。
        let headless: i64 = s
            .conn
            .query_row(
                "SELECT COUNT(*) FROM messages
                 WHERE compaction_head_seq IS NULL AND text LIKE '[历史摘要]%'",
                [],
                |r| r.get(0),
            )
            .expect("数孤儿");
        assert_eq!(headless, 0, "不得留下无头的摘要行");
        // ④ 参数校验：空正文 / 非正 head_seq / 不存在的会话 ⇒ 拒。
        assert!(
            s.append_compaction_summary(&c, "   ", original.seq).is_err(),
            "空正文拒"
        );
        assert!(
            s.append_compaction_summary(&c, "x", 0).is_err(),
            "head_seq 必须为正（0 不对应任何真实行）"
        );
        assert!(
            s.append_compaction_summary("ghost", "x", 1).is_err(),
            "缺会话拒"
        );
    }

    /// 债②：清算旧摘要行 —— **只删视图行**，原始消息一条不少。
    #[test]
    fn 清算只删带头的摘要行不动原始消息() {
        let s = open();
        let c = convo_with_member(&s);
        for i in 0..3 {
            s.append_message(&c, "user", &format!("原文 {i}")).expect("写");
        }
        let first = s
            .append_compaction_summary(&c, "[历史摘要] 第一次", 2)
            .expect("写摘要");
        let second = s
            .append_compaction_summary(&c, "[历史摘要] 第二次", 3)
            .expect("写摘要");

        let removed = s.purge_stale_compaction_summaries(&c, &second.id).expect("清算");
        assert_eq!(removed, 1, "只清掉旧的那条：{removed}");
        let all = s.list_messages(&c).expect("读");
        // ① 原始消息一条不少、正文逐字不变。
        let originals: Vec<&str> = all
            .iter()
            .filter(|m| m.compaction_head_seq.is_none())
            .map(|m| m.text.as_str())
            .collect();
        assert_eq!(
            originals,
            vec!["原文 0", "原文 1", "原文 2"],
            "原文一条不少：{originals:?}"
        );
        // ② 只剩**最新**那条摘要行（且它带头）。
        let summaries: Vec<&ChatMessage> = all
            .iter()
            .filter(|m| m.compaction_head_seq.is_some())
            .collect();
        assert_eq!(summaries.len(), 1, "只留一条摘要行：{summaries:?}");
        assert_eq!(summaries[0].id, second.id);
        assert_eq!(summaries[0].compaction_head_seq, Some(3));
        // ③ 被清掉的那条确实不在库里了。
        assert!(
            !all.iter().any(|m| m.id == first.id),
            "旧摘要行已被清掉"
        );
        // ④ **别的会话不受影响**（清算只限本会话）。
        let other = s.create_conversation("dm", "别的", &[]).expect("会话");
        let o = s
            .append_compaction_summary(&other, "[历史摘要] 别处", 1)
            .expect("写");
        assert_eq!(
            s.purge_stale_compaction_summaries(&c, &second.id).expect("清算"),
            0,
            "本会话已无旧摘要可清"
        );
        assert!(
            s.list_messages(&other).expect("读").iter().any(|m| m.id == o.id),
            "别的会话的摘要行不得被动"
        );
    }

    /// 清算的**保守语义**：要保留的那行不存在 / 不带头 ⇒ **不动任何行**。
    ///
    /// 为什么要这条：若「保留 id 写错」也照删，调用方一次笔误就能把
    /// 「唯一的摘要」删掉 ⇒ 读侧退回「无头口径」⇒ 白丢一次压缩。
    #[test]
    fn 清算保留行无效时不动任何行() {
        let s = open();
        let c = convo_with_member(&s);
        let original = s.append_message(&c, "user", "原文").expect("写");
        let summary = s
            .append_compaction_summary(&c, "[历史摘要] 唯一", original.seq)
            .expect("写摘要");

        // ① 保留一个**不带头**的行（普通消息）⇒ 不许删摘要。
        assert_eq!(
            s.purge_stale_compaction_summaries(&c, &original.id).expect("清算"),
            0,
            "保留行不带头 ⇒ 不许清"
        );
        // ② 保留一个**不存在**的 id ⇒ 不许删摘要。
        assert_eq!(
            s.purge_stale_compaction_summaries(&c, "no-such-id").expect("清算"),
            0,
            "保留行不存在 ⇒ 不许清"
        );
        // ③ 摘要行还在，压缩头还在。
        let all = s.list_messages(&c).expect("读");
        assert!(
            all.iter().any(|m| m.id == summary.id),
            "摘要行不得被误删"
        );
        assert_eq!(
            s.latest_compaction_head(&c).expect("读头"),
            Some(original.seq)
        );
    }

    /// 清算走的是 DELETE ⇒ **FTS 索引必须同步**（否则搜索还能搜到已删的摘要行）。
    ///
    /// 只查 `search_messages` 不足以证「索引清了」：那张表是**外部内容表**
    /// （`content='messages'`），搜出来的 rowid 若在底表已被删，JOIN 会落空
    /// ⇒ 结果也是空 ⇒ **假清**。所以这里直接查**索引层**的条目数。
    #[test]
    fn 清算后全文索引同步不再命中被删摘要行() {
        let s = open();
        let c = convo_with_member(&s);
        let original = s.append_message(&c, "user", "原文").expect("写");
        let first = s
            .append_compaction_summary(&c, "[历史摘要] 旧摘要 独特词", original.seq)
            .expect("写摘要");
        let second = s
            .append_compaction_summary(&c, "[历史摘要] 新摘要", original.seq)
            .expect("写摘要");
        // 前提：旧摘要在索引里能搜到（否则本测试等于没测）。
        assert!(
            !s.search_messages("独特词", None, 20).expect("搜").is_empty(),
            "前提：旧摘要可搜"
        );
        let removed = s.purge_stale_compaction_summaries(&c, &second.id).expect("清算");
        assert_eq!(removed, 1);
        // ① 搜索面不再命中被删的那行。
        assert!(
            s.search_messages("独特词", None, 20).expect("搜").is_empty(),
            "被删的摘要行不该还能搜到"
        );
        // ② **索引层**也没有它的条目了（不是「搜出来 JOIN 不到」那种假清）。
        let idx: i64 = s
            .conn
            .query_row(
                "SELECT COUNT(*) FROM messages_fts WHERE messages_fts MATCH ?1",
                params!["\"独特词\""],
                |r| r.get(0),
            )
            .expect("查索引");
        assert_eq!(idx, 0, "FTS 索引条目也必须被清掉");
        // ③ 保留的那条仍在索引里（清算不该误伤新摘要）。
        assert!(
            !s.search_messages("新摘要", None, 20).expect("搜").is_empty(),
            "保留的摘要行仍应可搜"
        );
        // ④ 被清掉的那行在底表里也没了（不是只清了索引）。
        let left = s.list_messages(&c).expect("读");
        assert!(
            !left.iter().any(|m| m.id == first.id),
            "被清掉的摘要行不该还在底表"
        );
        assert!(
            left.iter().any(|m| m.id == second.id),
            "保留的摘要行还在"
        );
    }

    #[test]
    fn 不存在的会话读写都拒() {
        let s = open();
        assert!(s.append_message("ghost", "user", "x").is_err());
        assert!(s.list_messages("ghost").is_err());
    }

    #[test]
    fn 非法role与空文本被拒() {
        let s = open();
        let c = convo_with_member(&s);
        assert!(s.append_message(&c, "system", "x").is_err());
        assert!(s.append_message(&c, "user", "   ").is_err());
    }

    #[test]
    fn 写消息后会话浮到顶部() {
        let s = open();
        let c1 = convo_with_member(&s);
        let c2 = convo_with_member(&s);
        // c2 后建，默认在上；给 c1 写句话，c1 必须反超。
        s.append_message(&c1, "user", "hi").expect("写");
        let list = s.list_conversations().expect("列表");
        assert_eq!(list[0].id, c1, "刚说话的会话必须在顶部");
        assert_eq!(list[1].id, c2);
    }

    /// 全文搜索：中英文子串命中、会话限定、无结果空、空 query 拒、
    /// 特殊字符不炸、删会话级联清索引。
    #[test]
    fn 全文搜索命中过滤与级联() {
        let s = open();
        let c1 = convo_with_member(&s);
        let c2 = convo_with_member(&s);
        s.append_message(&c1, "user", "今晚吃红烧肉配可乐鸡翅吗").expect("写");
        s.append_message(&c1, "assistant", "好呀记得买全套").expect("写");
        s.append_message(&c2, "user", "hello world from rust").expect("写");
        // 中文子串（trigram 按字切）。
        let hits = s.search_messages("红烧肉", None, 20).expect("搜");
        assert_eq!(hits.len(), 1, "中文命中：{hits:?}");
        assert!(hits[0].snippet.contains("红烧"), "高亮：{}", hits[0].snippet);
        // 英文子串。
        let hits = s.search_messages("wor", None, 20).expect("搜");
        assert_eq!(hits.len(), 1, "英文子串命中：{hits:?}");
        assert_eq!(hits[0].convo_id, c2);
        // 会话限定：c2 里没有红烧肉。
        let hits = s.search_messages("红烧肉", Some(&c2), 20).expect("搜");
        assert!(hits.is_empty(), "限会话过滤：{hits:?}");
        // 多词 AND（trigram 短词（<3 字）直查零行是 FTS 特性，测 3 字词）。
        let hits = s.search_messages("红烧肉 可乐鸡", None, 20).expect("搜");
        assert_eq!(hits.len(), 1, "多词 AND：{hits:?}");
        // 无结果空，不错。
        assert!(s.search_messages("不存在的词xyz", None, 20).expect("搜").is_empty());
        // 空 query 与纯符号拒。
        assert!(s.search_messages("   ", None, 20).is_err(), "空拒");
        assert!(s.search_messages("\"", None, 20).is_err(), "纯符号拒");
        // FTS5 注入字符不炸（当普通字查）。
        let _ = s.search_messages("可乐鸡* OR (全套)", None, 20).expect("特殊字符不炸");
        // 删会话级联清索引。
        s.delete_conversation(&c1).expect("删");
        assert!(s.search_messages("红烧肉", None, 20).expect("搜").is_empty(), "级联清索引");
    }

    /// 存量回填：删空索引后重开库，rebuild 把旧行找回来（迁移分支证明）。
    #[test]
    fn 存量重开回填索引() {
        let dir = crate::nt_testutil::temp_dir("neobot-fts-backfill");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let db = dir.join("neobot.db");
        let path = db.to_string_lossy().into_owned();
        let s = NeobotStore::open(&path).expect("开库");
        let c = convo_with_member(&s);
        s.append_message(&c, "user", "回填探测藏宝图").expect("写");
        assert_eq!(s.search_messages("藏宝图", None, 20).expect("搜").len(), 1);
        // 模拟迁移前旧库：删表 + 删触发器（旧库本就没有），重开即“新建”。
        s.conn
            .execute_batch("DROP TABLE messages_fts; DROP TRIGGER messages_fts_ai; DROP TRIGGER messages_fts_ad;")
            .expect("回退到迁移前");
        drop(s);
        // 重开库 ⇒ 回填分支跑 rebuild。
        let s2 = NeobotStore::open(&path).expect("重开");
        let hits = s2.search_messages("藏宝图", None, 20).expect("搜");
        assert_eq!(hits.len(), 1, "回填找回：{hits:?}");
        drop(s2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 侧栏预览：取**最后一条**（按 seq，不是按创建时间）；无消息/无会话都是 None。
    #[test]
    fn 预览取最后一条且缺会话不报错() {
        let s = open();
        let c = convo_with_member(&s);
        // ① 无消息 ⇒ None（不是 Err —— 新会话没说过话是正常态）。
        assert_eq!(s.last_message_snippet(&c).expect("空会话"), None);
        // ② 不存在的会话 ⇒ None（与 list_messages 的 Err 合约不同，此处刻意测差异）。
        assert_eq!(s.last_message_snippet("no-such-convo").expect("缺会话"), None);
        // ③ 写了多条 ⇒ 取最后写的那条。
        s.append_message(&c, "user", "第一条").expect("写");
        s.append_message(&c, "assistant", "第二条").expect("写");
        s.append_message(&c, "user", "最后一条").expect("写");
        assert_eq!(
            s.last_message_snippet(&c).expect("读").as_deref(),
            Some("最后一条")
        );
        // ④ `created_at` 并列时按 seq 取最后（并列行批量灌入，最后一行赢）。
        let c2 = {
            s.upsert_member("neo2", "human").expect("成员");
            s.create_conversation("group", "t2", &["neo2".into()]).expect("会话")
        };
        let tied = "2026-02-02T00:00:00Z";
        let _ = seed_tied_rows(&s, &c2, tied, 5);
        assert_eq!(
            s.last_message_snippet(&c2).expect("读").as_deref(),
            Some("m4"),
            "并列 created_at 时 seq 决定最后一条"
        );
    }

    /// 跨轮历史种子：只取尾巴、正序、只认 user/assistant、超长截断且留标记。
    ///
    /// 变异证据：把 `list_recent_messages` 的 `ORDER BY seq DESC` 改成 ASC
    /// ⇒ 取到最旧 4 条（断言 `u4` 变 `u1` 红）；摘掉 `truncate_seed_text`
    /// ⇒ 30k 文本原样返回，`chars().count() < 5_100` 红。
    #[test]
    fn 历史种子取最近对话并截断() {
        let s = open();
        let c = convo_with_member(&s);
        for i in 1..=6 {
            s.append_message(&c, if i % 2 == 1 { "user" } else { "assistant" }, &format!("m{i}"))
                .expect("写");
        }
        let seed = s.history_seed(&c, 4, 10_000).expect("种子");
        assert_eq!(seed.len(), 4, "max_items=4 应只取 4 条：{seed:?}");
        assert_eq!(seed[0].content, "m3", "必须是最近的连续尾巴，不是最旧开头");
        assert_eq!(seed[3].content, "m6");
        assert_eq!(seed[3].role, TranscriptRole::Assistant);
        // 单条超 20k 字符：截断 + 标记（不能把 30k 原样灌进下一轮）。
        let big = "字".repeat(30_000);
        s.append_message(&c, "user", &big).expect("写大消息");
        let seed = s.history_seed(&c, 4, 5_000).expect("种子");
        let last = seed.last().expect("至少一条");
        assert!(last.content.contains("[history truncated]"), "必须留可见截断标记");
        assert!(last.content.chars().count() < 5_100, "单条上限必须生效");
    }

    /// `list_recent_messages` 的边界：limit 夹到 0..=500，负值不得变成“不限”。
    #[test]
    fn 最近消息limit负值不透传_sqlite() {
        let s = open();
        let c = convo_with_member(&s);
        s.append_message(&c, "user", "a").expect("写");
        s.append_message(&c, "user", "b").expect("写");
        assert!(s.list_recent_messages(&c, 0).expect("读").is_empty());
        assert_eq!(s.list_recent_messages(&c, -1).expect("读").len(), 0);
        assert_eq!(s.list_recent_messages(&c, 1).expect("读")[0].text, "b");
    }
}

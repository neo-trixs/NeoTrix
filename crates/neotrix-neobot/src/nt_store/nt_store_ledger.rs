//! `nt_store_ledger` — 审计 append-only + 调用账本 + outbox。

use super::{LedgerEntry, NeobotStore};
use crate::nt_audit::{AuditDecision, AuditEvent};
use crate::nt_error::NtBotError;
use rusqlite::{OptionalExtension, params};

/// `computer_receipts` 的 7 元原始列（签名处不展开元组）。
type ReceiptRow = (String, String, String, String, bool, String, String);

impl NeobotStore {
    // ---- audit (append-only) ----

    pub fn record_audit(&self, event: &AuditEvent) -> Result<(), NtBotError> {
        self.conn.execute(
            "INSERT INTO audit(id,at,actor,tool,decision,rule,detail)
             VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![
                event.id,
                event.at,
                event.actor,
                event.tool,
                event.decision.as_str(),
                event.rule,
                event.detail
            ],
        )?;
        Ok(())
    }

    pub fn list_audit(&self, limit: i64) -> Result<Vec<AuditEvent>, NtBotError> {
        let mut stmt = self.conn.prepare(
            "SELECT id,at,actor,tool,decision,rule,detail FROM audit
             ORDER BY at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit.max(1)], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, String>(3)?,
                r.get::<_, String>(4)?,
                r.get::<_, Option<String>>(5)?,
                r.get::<_, String>(6)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (id, at, actor, tool, decision_raw, rule, detail) = row?;
            let decision = match decision_raw.as_str() {
                "deny" => AuditDecision::Deny,
                _ => AuditDecision::Allow,
            };
            out.push(AuditEvent {
                id,
                at,
                actor,
                tool,
                decision,
                rule,
                detail,
            });
        }
        Ok(out)
    }

    // ---- ledger（调用账本：purpose + status + measured） ----

    /// 记账一行。`purpose` 为业务用途（默认 agent-turn）；`measured=false`
    /// 表示用量缺失、费用未估（“永不猜测”律：此时 cost_usd 强制为 0）。
    pub fn record_ledger(&self, entry: &LedgerEntry) -> Result<(), NtBotError> {
        let cost = if entry.measured {
            entry.cost_usd.max(0.0)
        } else {
            0.0
        };
        self.conn.execute(
            "INSERT INTO ledger(id,at,engine,model,actor,purpose,in_tokens,out_tokens,
              cost_usd,measured,status,latency_ms,error,session_id,key_env)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14,?15)",
            params![
                entry.id,
                entry.at,
                entry.engine,
                entry.model,
                entry.actor,
                entry.purpose,
                entry.in_tokens.max(0),
                entry.out_tokens.max(0),
                cost,
                i64::from(entry.measured),
                entry.status,
                entry.latency_ms.max(0),
                entry.error,
                entry.session_id,
                entry.key_env
            ],
        )?;
        Ok(())
    }

    // ---- outbox（实时 outbox：attempts + available_at 退避） ----

    /// 按 status 计账本行（最简监控面：crash-recovery ~ outcomes_unknown 行数）。
    pub fn ledger_count_by_status(&self, status: &str) -> Result<i64, NtBotError> {
        let n: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM ledger WHERE status=?1",
            params![status],
            |r| r.get(0),
        )?;
        Ok(n)
    }

    pub fn enqueue_outbox(&self, id: &str, topic: &str, payload: &str) -> Result<(), NtBotError> {
        self.conn.execute(
            "INSERT INTO outbox(id,topic,payload,claimed) VALUES(?1,?2,?3,0)",
            params![id, topic, payload],
        )?;
        Ok(())
    }

    /// 取出到期未领行（available_at<=now），顺手认领、attempts 加一并
    /// 把 available_at 记为 now（认领时刻；`prune_outbox` 凭它删已交付旧行）。
    /// 调用方投递失败时调 `fail_outbox` 推迟重试。
    ///
    /// **「指数退避由调用方算」是一句陈旧声明**（2026-10-01 更正）：
    /// 唯一调用方的 `retry_at` 实际是**定值 +60s**，
    /// 从未按 `attempts` 指数增长。⇒ **别照这句话去推断行为**。
    ///    ⓘ 真正实现指数退避是独立改动，不在本次范围内。
    ///
    /// **本函数本身不是原子的**：「SELECT … WHERE claimed=0 收集到 Vec，
    ///    再 for 循环逐条 UPDATE」且**全程无事务**（本 crate 零事务）
    ///    ⇒ 两个进程可同时通过 SELECT、拿到同一批行、**都发**。
    ///    `pending_deliveries` 侧的**条件 UPDATE + 判 rows_affected**
    ///    才是正确写法（见 `claim_delivery`）。
    pub fn drain_outbox(
        &self,
        limit: i64,
        now: &str,
    ) -> Result<Vec<(String, String, String)>, NtBotError> {
        let mut stmt = self.conn.prepare(
            "SELECT id,topic,payload FROM outbox
             WHERE claimed=0 AND available_at <= ?1 ORDER BY available_at LIMIT ?2",
        )?;
        let rows = stmt.query_map(params![now, limit.max(1)], |r| {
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
        for (id, _, _) in &out {
            self.conn.execute(
                "UPDATE outbox SET claimed=1, attempts=attempts+1, available_at=?1 WHERE id=?2",
                params![now, id],
            )?;
        }
        Ok(out)
    }

    /// 投递失败：放回队列并推迟到 retry_at（RFC3339），attempts 保留供观测。
    pub fn fail_outbox(&self, id: &str, retry_at: &str) -> Result<(), NtBotError> {
        self.conn.execute(
            "UPDATE outbox SET claimed=0, available_at=?1 WHERE id=?2",
            params![retry_at, id],
        )?;
        Ok(())
    }

    /// 丢弃确定性坏行（2026-09-30 新增）。
    ///
    /// payload 一旦写入即不可变（本表只 UPDATE claimed/available_at），
    /// 所以解析失败 / 缺 channel / 无发送方的 topic 的行**永远**不可能变可发。
    /// 重试不是恢复 —— `fail_outbox` 只会让它无限占用 drain 预算
    /// （20 行一批），并污染 sent/failed 计数。
    /// 调用方必须先留痕（eprintln!，本 crate 无 logger 初始化）再调；
    /// 证据在 stderr，不静默吞。任务本体不受影响（agent 侧 `save_task`
    /// 先于通知行落库，通知只是通知）。
    pub fn drop_poison_outbox_row(&self, id: &str) -> Result<(), NtBotError> {
        self.conn.execute("DELETE FROM outbox WHERE id=?1", params![id])?;
        Ok(())
    }

    /// 清理已交付旧行：删 claimed=1 且认领时刻早于 cutoff 的（纯时间水位）。
    pub fn prune_outbox(&self, cutoff: &str) -> Result<usize, NtBotError> {
        let n = self.conn.execute(
            "DELETE FROM outbox WHERE claimed=1 AND available_at <= ?1",
            params![cutoff],
        )?;
        Ok(n)
    }

    /// 审计留存清扫：删早于 cutoff 的行。
    pub fn prune_audit(&self, cutoff: &str) -> Result<usize, NtBotError> {
        let n = self.conn.execute("DELETE FROM audit WHERE at < ?1", params![cutoff])?;
        Ok(n)
    }

    /// 最近的 `computer_act` 回执（倒序）：
    /// `(at, action, status, advice, sent, verify, backend)`。
    ///
    /// `status` ∈ applied/outcome_unknown/failed；`advice` ∈ retry/change_auth/stop/ask_human。
    /// UI 的「这个动作到底发出去没有」看的就是这里；`backend`（`registered`/`noop`，
    /// 缺 ⇒ `""` 不猜）回答「谁执行的」。
    pub fn computer_receipts(
        &self,
        limit: i64,
    ) -> Result<Vec<ReceiptRow>, NtBotError> {
        let mut stmt = self.conn.prepare(
            "SELECT at, status, error FROM ledger
             WHERE purpose='computer-act'
             ORDER BY at DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit.max(1)], |r| {
            let at: String = r.get(0)?;
            let status: String = r.get(1)?;
            let detail: String = r.get::<_, Option<String>>(2)?.unwrap_or_default();
            // error 字段的形状是「action [advice=… sent=…] 详情」，这里如实拆，
            // 拆不出就退化为空串（**不猜**）。
            let action = detail
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .to_owned();
            let advice = detail
                .split("advice=")
                .nth(1)
                .and_then(|s| s.split_whitespace().next())
                .unwrap_or_default()
                .to_owned();
            let sent = detail.contains("sent=true");
            // verify-after 三态（`match`/`drift`/`unavailable`）；没有就空串（**不猜**）。
            let verify = detail
                .split("verify=")
                .nth(1)
                .map(|s| s.trim_end_matches([']', '\n', ' ']).trim().to_owned())
                .unwrap_or_default();
            // 派发后端身份；老行无此键 ⇒ 空串（**不猜**）。
            let backend = detail
                .split("backend=")
                .nth(1)
                .and_then(|s| s.split_whitespace().next())
                .map(|s| s.trim_end_matches([']', '\n', ' ']).trim().to_owned())
                .unwrap_or_default();
            Ok((at, action, status, advice, sent, verify, backend))
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    // ---- approval findings timeline（B4, 2026-10-14）----

    /// 记一条审批 finding 到 ledger（purpose="approval-finding"）。
    /// 与 `record_task_event` 同构，但 purpose 不同 ⇒ 可按目的筛选。
    /// `severity` 直接存 status 列（high/low/critical），`detail` 存 error 列。
    pub fn record_approval_finding(&self, finding_id: &str, severity: &str, detail: &str) -> Result<(), NtBotError> {
        self.record_ledger(&super::LedgerEntry {
            id: uuid::Uuid::new_v4().to_string(),
            at: chrono::Utc::now().to_rfc3339(),
            engine: "approval".to_owned(),
            model: String::new(),
            actor: "system".to_owned(),
            purpose: "approval-finding".to_owned(),
            in_tokens: 0,
            out_tokens: 0,
            cost_usd: 0.0,
            measured: false,
            status: severity.to_owned(),
            latency_ms: 0,
            error: if detail.is_empty() { None } else { Some(detail.to_owned()) },
            session_id: Some(finding_id.to_owned()),
            key_env: None,
        })
    }

    // ---- task activity timeline（multica-ai/multica 吸收 lite 落地）----

    /// 记一条「任务侧事件」到 ledger：purpose 固为 `"task-event"`，
    /// `status=kind`（progress/blocker/comment/review 等语义由调用方担），
    /// 费用/tokens 全 0、`measured=false`——这一行只带语义不带账钱。
    pub fn record_task_event(&self, task_id: &str, kind: &str, detail: &str) -> Result<(), NtBotError> {
        self.record_ledger(&super::LedgerEntry {
            id: uuid::Uuid::new_v4().to_string(),
            at: chrono::Utc::now().to_rfc3339(),
            engine: "agent".to_owned(),
            model: String::new(),
            actor: "system".to_owned(),
            purpose: "task-event".to_owned(),
            in_tokens: 0,
            out_tokens: 0,
            cost_usd: 0.0,
            measured: false,
            status: kind.to_owned(),
            latency_ms: 0,
            error: if detail.is_empty() { None } else { Some(detail.to_owned()) },
            session_id: Some(task_id.to_owned()),
            key_env: None,
        })
    }

    /// 倒序取任务的活动事件流（at, kind, detail）。
    pub fn task_events(&self, task_id: &str) -> Result<Vec<(String, String, String)>, NtBotError> {
        let mut stmt = self.conn.prepare(
            "SELECT at,status,error FROM ledger
             WHERE purpose='task-event' AND session_id=?1
             ORDER BY at DESC",
        )?;
        let rows = stmt.query_map(params![task_id], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, String>(1)?,
                r.get::<_, Option<String>>(2).map(|x| x.unwrap_or_default())?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// 审批 findings 时间线读口（R4c 审批队列 UI 地基，T-R4b-1 回收点）。
    ///
    /// 读 `record_approval_finding` 落的行（`purpose='approval-finding'`）：
    /// severity 存 `status` 列，finding_id 存 `session_id` 列，detail 存 `error` 列。
    /// 排序用 `rowid DESC`（到达序；`at` 字符串同秒并列不可靠，见 messages.rs 同律，
    /// 此处不重蹈 task_events 的 `ORDER BY at DESC` —— 那个是既有语义，不动它，
    /// 新口径用对的）。
    /// `limit` 夹到非负（禁 `LIMIT -1` 陷阱，同律）。
    pub fn approval_findings(&self, limit: i64) -> Result<Vec<ApprovalFinding>, NtBotError> {
        let limit = limit.clamp(0, i64::MAX);
        let mut stmt = self.conn.prepare(
            "SELECT at,session_id,status,error FROM ledger
             WHERE purpose='approval-finding'
             ORDER BY rowid DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], |r| {
            Ok(ApprovalFinding {
                at: r.get::<_, String>(0)?,
                finding_id: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                severity: r.get::<_, String>(2)?,
                detail: r.get::<_, Option<String>>(3)?.unwrap_or_default(),
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    /// 记一条审批决议（open-claude-ui 决策卡熔炼：三态之“决议”环节）。
    ///
    /// append-only：决议是新行（`purpose='approval-decision'`，
    /// `session_id`=finding_id，`status`=verdict），**不改** finding 行 ——
    /// 改写即销毁“当初是什么”的证据。`verdict` 闭合 `allow_once`/`deny`，
    /// 其它值即拒（自由字符串进决议列等于把状态机开成筛子）。
    /// `actor` 非空（谁点的必须留名，eleven 第一定律同源）。
    pub fn record_approval_decision(
        &self,
        finding_id: &str,
        verdict: &str,
        actor: &str,
        note: &str,
    ) -> Result<(), NtBotError> {
        if finding_id.trim().is_empty() {
            return Err(NtBotError::Invalid("approval decision needs a finding_id".to_owned()));
        }
        if verdict != "allow_once" && verdict != "deny" {
            return Err(NtBotError::Invalid(format!(
                "bad approval verdict '{verdict}' (want allow_once|deny)"
            )));
        }
        if actor.trim().is_empty() {
            return Err(NtBotError::Invalid("approval decision needs an actor".to_owned()));
        }
        self.record_ledger(&super::LedgerEntry {
            id: uuid::Uuid::new_v4().to_string(),
            at: chrono::Utc::now().to_rfc3339(),
            engine: "approval".to_owned(),
            model: String::new(),
            actor: actor.trim().to_owned(),
            purpose: "approval-decision".to_owned(),
            in_tokens: 0,
            out_tokens: 0,
            cost_usd: 0.0,
            measured: false,
            status: verdict.to_owned(),
            latency_ms: 0,
            error: if note.is_empty() { None } else { Some(note.to_owned()) },
            session_id: Some(finding_id.trim().to_owned()),
            key_env: None,
        })
    }

    /// 取某 finding 的最新决议（无 ⇒ `None` = 待决；多条 ⇒ 到达序最后一条赢，
    /// 先点的可被后点的覆盖，但旧行留存 —— 覆盖≠删除）。
    pub fn approval_decision_for(
        &self,
        finding_id: &str,
    ) -> Result<Option<ApprovalDecision>, NtBotError> {
        let mut stmt = self.conn.prepare(
            "SELECT at,status,actor,error FROM ledger
             WHERE purpose='approval-decision' AND session_id=?1
             ORDER BY rowid DESC LIMIT 1",
        )?;
        let row: Option<ApprovalDecision> = stmt
            .query_map(params![finding_id], |r| {
                Ok(ApprovalDecision {
                    at: r.get::<_, String>(0)?,
                    finding_id: finding_id.to_owned(),
                    verdict: r.get::<_, String>(1)?,
                    actor: r.get::<_, String>(2)?,
                    note: r.get::<_, Option<String>>(3)?.unwrap_or_default(),
                })
            })?
            .next()
            .transpose()?;
        Ok(row)
    }

    /// 按**到达序**（旧→新）读最近的审批决议序列（finding_id + verdict）。
    ///
    /// 为什么需要它（而不是只用 `approval_decision_for`）：那个读口按
    /// **finding_id** 取「最新一条」，回答的是「这条计划批了没有」；而
    /// 评审熔断（`nt_neocode_rules::NtBreaker`）问的是**另一个问题**——
    /// 「这个会话最近几次呈递，是不是全被拒」。后者要的是**序列**，
    /// 且必须按时间序（连击计数对顺序敏感）。
    ///
    /// 为什么不做成 SQL 聚合：熔断判据是**状态机**（任一批准即清零），
    /// 不是计数 —— 用 `COUNT(verdict='deny')` 会把「拒、批、拒」也数成 2，
    /// 而那不是连击。序列交给纯函数裁决，SQL 只负责取数。
    ///
    /// `limit` 只取最近若干条（熔断窗口是「最近几次」，不是全历史）。
    pub fn approval_decisions_recent(
        &self,
        limit: i64,
    ) -> Result<Vec<(String, String)>, NtBotError> {
        let limit = limit.clamp(0, i64::MAX);
        let mut stmt = self.conn.prepare(
            "SELECT session_id,status FROM ledger
             WHERE purpose='approval-decision'
             ORDER BY rowid DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit], |r| {
            Ok((
                r.get::<_, Option<String>>(0)?.unwrap_or_default(),
                r.get::<_, String>(1)?,
            ))
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        // 取回来的是新→旧；翻成旧→新（连击计数要按发生序）。
        out.reverse();
        Ok(out)
    }

    /// 查一个 finding 属于哪个会话（`convo`；无 ⇒ 空串）。
    ///
    /// 为什么需要它：熔断的聚合键是**会话**而不是 finding —— 同一个会话里
    /// 「计划 A 被拒、计划 B 被拒、计划 C 被拒」就是三连拒（人在反复否决
    /// 同一个会话的呈递），而跨会话的两次拒不是连击（两个不同的人在批
    /// 两件不同的事）。键选错会把无关拒绝累加成假熔断。
    ///
    /// 会话 id 存在 finding detail 的 JSON 里（`nt_agent` 的 Plan 收束写
    /// `"convo": <session>`）。解析失败/无该字段 ⇒ 空串，调用方按「无归属」
    /// 处理（不猜、不摊到别的会话上）。
    pub fn approval_finding_convo(&self, finding_id: &str) -> Result<String, NtBotError> {
        let detail: Option<String> = self
            .conn
            .query_row(
                "SELECT error FROM ledger
                 WHERE purpose='approval-finding' AND session_id=?1
                 ORDER BY rowid DESC LIMIT 1",
                params![finding_id],
                |r| r.get::<_, Option<String>>(0),
            )
            .optional()?
            .flatten();
        let Some(detail) = detail else {
            return Ok(String::new());
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(&detail) else {
            return Ok(String::new());
        };
        Ok(value
            .get("convo")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_owned())
    }

    /// **认领**一次「批一次只放行一次」的批准 —— 原子且持久。
    ///
    /// 返回 `true` = 本调用方赢得了这次认领（这次执行可以放行）；
    /// `false` = 这条批准已经被认领过了（**不**放行）。
    ///
    /// 为什么必须是库里的原子操作（吸收 paperclip 的 heartbeat 执行边界规则，
    /// 2026-10-21）：`Process-local coordination cannot establish authority over
    /// another process` —— 进程内的 `Mutex<HashSet>` 管不了另一个进程，
    /// 也管不了重启之后。同一张批准在两个进程里各花一次，是「双花」；
    /// 重启后内存清空再花一次，是「重放」。两者都是授权被凭空复制。
    ///
    /// 机制：`INSERT OR IGNORE` + `PRIMARY KEY(claim_key)`。
    /// 主键冲突 ⇒ 插入被忽略 ⇒ 0 行变化 ⇒ 输的一方看见 `false`。
    /// SQLite 的单条语句是原子的 ⇒ 并发认领只有一个赢家。
    pub fn claim_approval_once(&self, claim_key: &str, actor: &str) -> Result<bool, NtBotError> {
        if claim_key.trim().is_empty() {
            return Err(NtBotError::Invalid(
                "approval claim needs a non-empty claim_key".to_owned(),
            ));
        }
        if actor.trim().is_empty() {
            return Err(NtBotError::Invalid(
                "approval claim needs a non-empty actor".to_owned(),
            ));
        }
        let changed = self.conn.execute(
            "INSERT OR IGNORE INTO approval_consumptions(claim_key,actor,claimed_at)
             VALUES(?1,?2,?3)",
            params![
                claim_key.trim(),
                actor.trim(),
                chrono::Utc::now().to_rfc3339()
            ],
        )?;
        Ok(changed > 0)
    }

    /// 查一条批准是否已被认领（只读；不认领）。
    pub fn approval_consumed_by(&self, claim_key: &str) -> Result<Option<String>, NtBotError> {
        let mut stmt = self.conn.prepare(
            "SELECT actor FROM approval_consumptions WHERE claim_key=?1",
        )?;
        let row: Option<String> = stmt
            .query_row(params![claim_key], |r| r.get(0))
            .optional()?;
        Ok(row)
    }

    /// 单会话成本聚合（U4 模型成本面：只读，无 schema 变更）。    ///
    /// 归因键是 turn 落账行的 `session_id`（=convo_id，见 nt_agent 落账点；
    /// 无会话的轮（None）不归属任何会话，不摊 —— 摊了就是编数）。
    /// `measured=false` 的行费用恒 0（永不猜测律），只计行数。
    pub fn convo_cost(&self, convo_id: &str) -> Result<ConvoCost, NtBotError> {
        let mut stmt = self.conn.prepare(
            "SELECT COUNT(*),
                    COALESCE(SUM(CASE WHEN measured THEN cost_usd ELSE 0 END),0),
                    COALESCE(SUM(CASE WHEN measured THEN 1 ELSE 0 END),0),
                    COALESCE(SUM(CASE WHEN measured THEN 0 ELSE 1 END),0)
             FROM ledger WHERE purpose='agent-turn' AND session_id=?1",
        )?;
        let row = stmt.query_row(params![convo_id], |r| {
            Ok(ConvoCost {
                turns: r.get::<_, i64>(0)?,
                total_usd: r.get::<_, f64>(1)?,
                measured_rows: r.get::<_, i64>(2)?,
                unmeasured_rows: r.get::<_, i64>(3)?,
            })
        })?;
        Ok(row)
    }

    /// 上下文水位（`convo_cost` 的姊妹读口：转录修剪 + 工具降级行数）。
    ///
    /// 修剪/降级是“上下文满了”的**已发生证据**（`enforce_transcript_budget` /
    /// 降级折叠落账），不是预测 —— “满前指示”诚实版只能给这个：
    /// 没发生过即 0，不编“还剩百分之几”（分母在模型侧，不在本库）。
    pub fn convo_context_marks(
        &self,
        convo_id: &str,
    ) -> Result<(i64, i64), NtBotError> {
        let trims: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM ledger
             WHERE purpose='transcript-budget-trim' AND session_id=?1",
            params![convo_id],
            |r| r.get(0),
        )?;
        let degraded: i64 = self.conn.query_row(
            "SELECT COUNT(*) FROM ledger
             WHERE purpose='tool-output-degrade' AND session_id=?1",
            params![convo_id],
            |r| r.get(0),
        )?;
        Ok((trims, degraded))
    }
}

/// 单会话成本行（`convo_cost` 的读视图；只读结构）。
#[derive(Debug, Clone)]
pub struct ConvoCost {
    /// agent-turn 行数（含未计量）。
    pub turns: i64,
    /// 已计量费用合计（USD；未计量行恒 0，不混入）。
    pub total_usd: f64,
    /// 已计量行数。
    pub measured_rows: i64,
    /// 未计量行数（费用未知，不是 0 —— 展示须写“未知 N 轮”而非“$0”）。
    pub unmeasured_rows: i64,
}

/// 审批 finding 行（`record_approval_finding` 的读视图；只读结构）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovalFinding {
    pub at: String,
    pub finding_id: String,
    pub severity: String,
    pub detail: String,
}

/// 审批决议（`record_approval_decision` 的读视图；只读结构）。
///
/// 决议是**追加**的事件，不是 finding 行的状态改写（ledger append-only；
/// 生命周期由读口折叠：finding + 其最新决议）。
/// verdict 闭合两值：`allow_once`（单次批准）| `deny`（拒绝）。
/// 无 `always_allow`（对方卡片的三阶之三）：本仓无会话白名单语义，
/// 造一个白名单概念去配 UI 等于为按钮发明后端，不干。
/// `deny` ≠ 执行失败：前者是人拒的，后者是跑炸的，审计含义完全不同 ——
/// 对方组件把两者混进同一 `error` 态，此处分立（分立才有据可查）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovalDecision {
    pub at: String,
    pub finding_id: String,
    pub verdict: String,
    pub actor: String,
    pub note: String,
}

#[cfg(test)]
mod tests {
    use crate::nt_audit::{AuditDecision, AuditEvent};
    use crate::nt_store::NeobotStore;

    #[test]
    fn outbox_retry_and_prune() {
        let store = NeobotStore::open(":memory:").expect("open memory db");
        let now = "2026-09-24T00:00:00Z";
        store.enqueue_outbox("o1", "T", "{}").expect("enqueue");
        // 推迟到未来 → drain 为空；到期后可见
        store
            .fail_outbox("o1", "2026-09-24T01:00:00Z")
            .expect("fail");
        assert!(store.drain_outbox(10, now).expect("drain").is_empty());
        assert_eq!(
            store
                .drain_outbox(10, "2026-09-24T02:00:00Z")
                .expect("drain")
                .len(),
            1
        );
        // 已交付（认领时刻 02:00）+ 早于次日水位 → prune 删
        assert_eq!(store.prune_outbox("2026-09-25T00:00:00Z").expect("prune"), 1);
    }


    #[test]
    fn ledger_actor_sums() {
        use super::LedgerEntry;
        let store = NeobotStore::open(":memory:").expect("open memory db");
        let at = "2026-09-24T00:00:00Z";
        for (id, actor, cost) in [("l1", "alice", 0.01), ("l2", "bot", 0.0)] {
            store
                .record_ledger(&LedgerEntry {
                    id: id.to_owned(),
                    at: at.to_owned(),
                    engine: "http".to_owned(),
                    model: "m".to_owned(),
                    actor: actor.to_owned(),
                    purpose: "agent-turn".to_owned(),
                    in_tokens: 10,
                    out_tokens: 5,
                    cost_usd: cost,
                    measured: true,
                    status: "ok".to_owned(),
                    latency_ms: 12,
                    error: None,
                    session_id: None,
                    key_env: None,
                })
                .expect("record");
        }
        // 未计量行费用归零（永不猜测律）
        store
            .record_ledger(&LedgerEntry {
                id: "l3".to_owned(),
                at: at.to_owned(),
                engine: "http".to_owned(),
                model: "m".to_owned(),
                actor: "bot".to_owned(),
                purpose: "agent-turn".to_owned(),
                in_tokens: 10,
                out_tokens: 5,
                cost_usd: 9.99,
                measured: false,
                status: "ok".to_owned(),
                latency_ms: 1,
                error: None,
                session_id: None,
                key_env: None,
            })
            .expect("record");
        let sums = store.ledger_sums().expect("sums");
        assert_eq!(sums.len(), 1);
        let (_, _, _, _, cost) = sums.first().expect("one sum row");
        assert!((cost - 0.01).abs() < 1e-9);
        let by_actor = store.ledger_sums_by_actor().expect("by actor");
        assert_eq!(by_actor.len(), 2);
    }


    #[test]
    fn audit_append_only() {
        let store = NeobotStore::open(":memory:").expect("open memory db");
        let event = AuditEvent::new("bot", "bash", AuditDecision::Deny, Some("workspace-jail".to_owned()), "x");
        store.record_audit(&event).expect("record");
        assert_eq!(store.list_audit(10).expect("list").len(), 1);
    }

    #[test]
    fn computer_receipts_are_readable_with_advice_and_sent_flag() {
        let store = NeobotStore::open(":memory:").expect("open");
        store
            .record_ledger(&super::super::LedgerEntry {
                id: "r1".into(),
                at: "2026-10-08T10:00:00Z".into(),
                engine: "computer".into(),
                model: String::new(),
                actor: "bot".into(),
                purpose: "computer-act".into(),
                in_tokens: 0,
                out_tokens: 0,
                cost_usd: 0.0,
                measured: false,
                status: "failed".into(),
                latency_ms: 0,
                error: Some("click [advice=stop sent=false] backend refused".into()),
                session_id: None,
                key_env: None,
            })
            .expect("record");
        let rows = store.computer_receipts(5).expect("read");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].1, "click");
        assert_eq!(rows[0].2, "failed");
        assert_eq!(rows[0].3, "stop");
        assert!(!rows[0].4, "sent=false 必须如实读出");
        assert_eq!(rows[0].6, "", "老行无 backend 键 ⇒ 空串不猜");
        assert_eq!(store.computer_receipts(5).expect("read2").len(), 1, "别的 purpose 不混进来");
    }

    #[test]
    fn task_activity_events_are_visible_and_costless() {
        let store = NeobotStore::open(":memory:").expect("open memory db");
        store
            .record_task_event("t-1", "progress", "half way done")
            .expect("record");
        store
            .record_task_event("t-1", "blocker", "needs your prod creds")
            .expect("record2");
        // 账本上不能把行当「实调用」：cost=0、measured=false, degenerate accordingly.
        assert_eq!(store.ledger_count_by_status("progress").expect("c1"), 1);
        assert_eq!(store.ledger_count_by_status("blocker").expect("c2"), 1);
        assert_eq!(store.ledger_count_by_status("ok").expect("c3"), 0, " task-event不该伪装正常调用");
        let events = store.task_events("t-1").expect("list");
        assert_eq!(events.len(), 2);
        assert!(events.iter().any(|(_, kind, _)| kind == "blocker"), "含 blocker");
        // 其他任务不许混入
        assert_eq!(store.task_events("other").expect("other").len(), 0);
    }

    /// 审批 findings 读口（R4c 地基）：记→读字段保真，倒序，limit 钳制，
    /// task-event 行不混入（purpose 隔离）。
    #[test]
    fn approval_findings_roundtrip_filtered_ordered() {
        use crate::nt_store::NeobotStore;
        let store = NeobotStore::open(":memory:").expect("内存库");
        store.record_approval_finding("f1", "high", "dangerous rm").expect("记1");
        store.record_approval_finding("f2", "low", "").expect("记2");
        store.record_task_event("t-9", "progress", "unrelated").expect("无关行");
        let got = store.approval_findings(100).expect("读");
        assert_eq!(got.len(), 2, "只收 approval-finding 行");
        assert_eq!(got[0].finding_id, "f2", "倒序（后记先出）");
        assert_eq!(got[0].severity, "low");
        assert_eq!(got[0].detail, "", "空 detail 为空串非 NULL 炸");
        assert_eq!(got[1].finding_id, "f1");
        assert_eq!(got[1].severity, "high");
        assert_eq!(got[1].detail, "dangerous rm");
        assert_eq!(store.approval_findings(1).expect("限1").len(), 1);
        assert!(store.approval_findings(0).expect("0").is_empty(), "limit 0 即空");
        assert!(store.approval_findings(-3).expect("负数").is_empty(), "负数夹到 0");
    }

    /// 审批决议生命周期（open-claude-ui 决策卡熔炼）：append-only 决议行，
    /// 最新赢；非法 verdict/空 actor/空 finding 即拒且零落库；
    /// deny 与执行失败分立（finding 无 error 态，的分立在读口形状里）。
    #[test]
    fn approval_decision_lifecycle_latest_wins() {
        use crate::nt_store::NeobotStore;
        let store = NeobotStore::open(":memory:").expect("内存库");
        assert!(store.approval_decision_for("f1").expect("查").is_none(), "未决为 None");
        assert!(store.record_approval_decision("f1", "maybe", "human", "").is_err(), "非法 verdict 拒");
        assert!(store.record_approval_decision("f1", "deny", "", "").is_err(), "空 actor 拒");
        assert!(store.record_approval_decision("", "deny", "human", "").is_err(), "空 finding 拒");
        assert!(store.approval_decision_for("f1").expect("查2").is_none(), "拒收零落库");
        store.record_approval_decision("f1", "deny", "human", "too risky").expect("否决");
        let d = store.approval_decision_for("f1").expect("读").expect("有决议");
        assert_eq!(d.verdict, "deny");
        assert_eq!(d.actor, "human");
        assert_eq!(d.note, "too risky");
        assert_eq!(d.finding_id, "f1");
        // 改主意：allow_once 覆盖，旧 deny 行留存（覆盖≠删除）。
        store.record_approval_decision("f1", "allow_once", "human", "").expect("改批");
        assert_eq!(store.approval_decision_for("f1").expect("读2").expect("有").verdict, "allow_once");
        // 别串台：f2 不受影响。
        assert!(store.approval_decision_for("f2").expect("查f2").is_none());
    }

    /// 单会话成本聚合（U4）：归因精确（只收本会话 agent-turn）、
    /// 未计量不混入总额、空会话全零（COALESCE，不炸）。
    #[test]
    fn convo_cost_attributes_sums_and_marks_unknown() {
        use super::LedgerEntry;
        use crate::nt_store::NeobotStore;
        let store = NeobotStore::open(":memory:").expect("内存库");
        let turn = |id: &str, convo: Option<&str>, cost: f64, measured: bool| {
            store
                .record_ledger(&LedgerEntry {
                    id: id.to_owned(),
                    at: "2026-10-16T00:00:00Z".to_owned(),
                    engine: "http".to_owned(),
                    model: "m".to_owned(),
                    actor: "bot".to_owned(),
                    purpose: "agent-turn".to_owned(),
                    in_tokens: 10,
                    out_tokens: 5,
                    cost_usd: cost,
                    measured,
                    status: "ok".to_owned(),
                    latency_ms: 1,
                    error: None,
                    session_id: convo.map(str::to_owned),
                    key_env: None,
                })
                .expect("记账")
        };
        turn("t1", Some("cA"), 0.02, true);
        turn("t2", Some("cA"), 0.03, true);
        turn("t3", Some("cA"), 9.99, false);
        turn("t4", Some("cB"), 0.10, true);
        turn("t5", None, 5.00, true);
        let a = store.convo_cost("cA").expect("cA 成本");
        assert_eq!(a.turns, 3);
        assert!((a.total_usd - 0.05).abs() < 1e-9, "只计已计量：{a:?}");
        assert_eq!(a.measured_rows, 2);
        assert_eq!(a.unmeasured_rows, 1, "未计量只计数不混入总额");
        let b = store.convo_cost("cB").expect("cB 成本");
        assert!((b.total_usd - 0.10).abs() < 1e-9);
        assert_eq!(b.turns, 1);
        let none = store.convo_cost("cZ").expect("空会话");
        assert_eq!((none.turns, none.measured_rows, none.unmeasured_rows), (0, 0, 0));
        assert_eq!(none.total_usd, 0.0);
    }

    /// 上下文水位：修剪/降级按会话计数，无关会话不串台，无行即零。
    #[test]
    fn convo_context_marks_counts_trims_and_degrades() {
        use super::LedgerEntry;
        use crate::nt_store::NeobotStore;
        let store = NeobotStore::open(":memory:").expect("内存库");
        let mark = |id: &str, purpose: &str, convo: Option<&str>| {
            store
                .record_ledger(&LedgerEntry {
                    id: id.to_owned(),
                    at: "2026-10-16T00:00:00Z".to_owned(),
                    engine: "agent".to_owned(),
                    model: "m".to_owned(),
                    actor: "bot".to_owned(),
                    purpose: purpose.to_owned(),
                    in_tokens: 0,
                    out_tokens: 0,
                    cost_usd: 0.0,
                    measured: false,
                    status: "ok".to_owned(),
                    latency_ms: 0,
                    error: None,
                    session_id: convo.map(str::to_owned),
                    key_env: None,
                })
                .expect("记账")
        };
        mark("m1", "transcript-budget-trim", Some("cA"));
        mark("m2", "transcript-budget-trim", Some("cA"));
        mark("m3", "tool-output-degrade", Some("cA"));
        mark("m4", "transcript-budget-trim", Some("cB"));
        mark("m5", "transcript-budget-trim", None);
        assert_eq!(store.convo_context_marks("cA").expect("cA"), (2, 1));
        assert_eq!(store.convo_context_marks("cB").expect("cB"), (1, 0));
        assert_eq!(store.convo_context_marks("ghost").expect("无行"), (0, 0));
    }

    /// 审批「一次性」认领：**同一条批准只能被认领一次**。
    ///
    /// 这是 paperclip「Durable state governs competing effects」那条规则的最小
    /// 可执行形态：认领是一次原子插入（PRIMARY KEY），不是进程内的标记。
    #[test]
    fn approval_claim_is_single_shot() {
        let store = NeobotStore::open(":memory:").expect("内存库");
        // 键名带用例语义：一旦实现改成进程全局集合，同名键会让两条用例互相污染
        // （表现为 flaky-red 而非确定性红 ⇒ 靠运气抓，不能当门）。
        assert!(
            store
                .claim_approval_once("k-single-shot", "bot")
                .expect("第一次认领"),
            "第一次必须赢得认领"
        );
        assert!(
            !store
                .claim_approval_once("k-single-shot", "bot")
                .expect("第二次认领"),
            "同一条批准不能被认领第二次"
        );
        assert_eq!(
            store
                .approval_consumed_by("k-single-shot")
                .expect("查")
                .as_deref(),
            Some("bot"),
            "认领人必须留名"
        );
        assert_eq!(
            store
                .approval_consumed_by("k-never-claimed")
                .expect("查未认领"),
            None,
            "没认领过的键查不到"
        );
    }

    /// 认领必须**持久**：重开库后仍认领过，**且认领行确实落在表里**。
    ///
    /// 这条测试的鉴别力**不在**「重开库后仍 hold」—— 进程内的
    /// `static Mutex<HashSet>` 在**同一进程内跨重开依然存活** ⇒ 只断言
    /// 「重开后仍 hold」的话，把实现换回进程内**照样绿**（零鉴别力）。
    /// 决定性的是下面那条**裸 SQL 查行**：进程全局实现**不会**往
    /// `approval_consumptions` 表里写行 ⇒ 立即红。
    ///
    /// （本条 doc 是被自查改写的：初版写着「进程内的 Mutex<HashSet> 在这一条上
    /// 会红」—— 那是**错的**，它把「真实进程重启会清」偷换成了「重开库会清」。）
    #[test]
    fn approval_claim_survives_reopen() {
        let dir = crate::nt_testutil::temp_dir("approval-claim-reopen");
        std::fs::create_dir_all(&dir).expect("建临时目录");
        let path = dir.join("neobot.db");
        let path_str = path.to_str().expect("utf8").to_owned();
        {
            let store = NeobotStore::open(&path_str).expect("开库");
            assert!(store.claim_approval_once("k-reopen", "bot").expect("认领"));
        }
        // 决定性断言：认领**落在表里**（进程内集合不会写这张表 ⇒ 换回进程内即红）。
        {
            let raw = rusqlite::Connection::open(&path_str).expect("裸连接");
            let n: i64 = raw
                .query_row(
                    "SELECT COUNT(*) FROM approval_consumptions WHERE claim_key='k-reopen'",
                    [],
                    |r| r.get(0),
                )
                .expect("查认领行");
            assert_eq!(
                n, 1,
                "认领必须落在 approval_consumptions 表里（进程内集合不算持久）"
            );
        }
        // 重开（= 另一进程 / 重启）
        let store = NeobotStore::open(&path_str).expect("重开");
        assert!(
            !store
                .claim_approval_once("k-reopen", "bot")
                .expect("重开后再认领"),
            "重启后同一条批准不能被再花一次"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 认领键与认领人不得为空（空键会让所有空键撞成一条；空人让台账无名可查）。
    #[test]
    fn approval_claim_rejects_empty_inputs() {
        let store = NeobotStore::open(":memory:").expect("内存库");
        assert!(store.claim_approval_once("  ", "bot").is_err());
        assert!(store.claim_approval_once("k1", " ").is_err());
    }
}

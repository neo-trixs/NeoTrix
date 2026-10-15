//! `nt_store_ui_telemetry` — S2 进化环遥测 substrate（自有 GUI 路线 L3 第一块砖）。
//!
//! 事件进 `ledger`（`purpose="ui-telemetry"`），复用 append-only 账本，
//! **零新表**（与 `record_task_event` 同构：语义行只带语义不带账钱，
//! 费用/耗时全 0、`measured=false`）。
//!
//! ## action 闭合四种（进化环只认这四种，其余不记）
//!
//! `view`（展示）/ `command`（机器等价调用被执行）/ `override`（人/agent 否决）/
//! `undo`（撤销）。`surface_id` 进 `session_id` 列（按表面查），
//! `detail` 进 `error` 列（task-event 同律）。
//!
//! ## 铁律与缺口（诚实版）
//!
//! 1. 遥测行只记“发生了什么”：`actor`/`surface_id` 非空，`detail` 上限
//!    [`DETAIL_MAX_CHARS`]（防日志膨胀；超限即拒，不截断 —— 截断即篡改证据）。
//! 2. **缺口**：`detail` 是自由文本，调用方把密钥/正文全文塞进来本模块看不见。
//!    纪律是“只记 id/动作/计数”， enforcement（落库前脱敏扫描）是 R4c-3 的活，
//!    不在本 substrate 里演戏 —— 门只断言本模块看得见的东西。

use super::{LedgerEntry, NeobotStore};
use crate::nt_error::NtBotError;
use rusqlite::params;

/// ledger 里遥测行的 purpose。
pub const UI_TELEMETRY_PURPOSE: &str = "ui-telemetry";

/// detail 上限（字符数；超限拒收不截断）。
pub const DETAIL_MAX_CHARS: usize = 2000;

/// 遥测动作（闭合；串形即存储形，加 variant 即改存储口径，须同步门）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiAction {
    /// 表面被展示。
    View,
    /// 机器等价调用被执行。
    Command,
    /// 人/agent 否决（覆盖）。
    Override,
    /// 撤销。
    Undo,
}

impl UiAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::View => "view",
            Self::Command => "command",
            Self::Override => "override",
            Self::Undo => "undo",
        }
    }

    fn parse(s: &str) -> Option<Self> {
        match s {
            "view" => Some(Self::View),
            "command" => Some(Self::Command),
            "override" => Some(Self::Override),
            "undo" => Some(Self::Undo),
            _ => None,
        }
    }
}

/// 读回行（`at` RFC3339；`detail` 缺省为 None）。
#[derive(Debug, Clone)]
pub struct UiEventRow {
    pub at: String,
    pub actor: String,
    pub surface_id: String,
    pub action: UiAction,
    pub detail: Option<String>,
}

impl NeobotStore {
    /// 记一条遥测（actor/surface 非空，detail 超限即拒；拒收的行不落库）。
    pub fn log_ui_event(
        &self,
        actor: &str,
        surface_id: &str,
        action: UiAction,
        detail: Option<&str>,
    ) -> Result<(), NtBotError> {
        if actor.trim().is_empty() {
            return Err(NtBotError::Invalid("ui-telemetry actor is empty".to_owned()));
        }
        if surface_id.trim().is_empty() {
            return Err(NtBotError::Invalid(
                "ui-telemetry surface_id is empty".to_owned(),
            ));
        }
        if let Some(d) = detail {
            if d.chars().count() > DETAIL_MAX_CHARS {
                return Err(NtBotError::Invalid(format!(
                    "ui-telemetry detail exceeds {DETAIL_MAX_CHARS} chars (refused, not truncated)"
                )));
            }
        }
        self.record_ledger(&LedgerEntry {
            id: uuid::Uuid::new_v4().to_string(),
            at: chrono::Utc::now().to_rfc3339(),
            engine: "ui".to_owned(),
            model: String::new(),
            actor: actor.trim().to_owned(),
            purpose: UI_TELEMETRY_PURPOSE.to_owned(),
            in_tokens: 0,
            out_tokens: 0,
            cost_usd: 0.0,
            measured: false,
            status: action.as_str().to_owned(),
            latency_ms: 0,
            error: detail.map(str::to_owned),
            session_id: Some(surface_id.trim().to_owned()),
            key_env: None,
        })
    }

    /// 读遥测（倒序；`surface_id` 给了即按表面过滤；`limit` 夹到非负 ——
    /// 负数会让 SQLite `LIMIT` 语义变“不限”，见 list_messages_page 同律）。
    pub fn list_ui_events(
        &self,
        surface_id: Option<&str>,
        limit: i64,
    ) -> Result<Vec<UiEventRow>, NtBotError> {
        let limit = limit.clamp(0, i64::MAX);
        // 手写两条 SQL（`session_id=? OR ? IS NULL` 的把戏在 NULL 语义下会漏行，
        // 宁可两条明 SQL 也不要一条巧 SQL）。
        if let Some(sid) = surface_id {
            let mut stmt = self.conn.prepare(
                "SELECT at,actor,session_id,status,error FROM ledger
                 WHERE purpose='ui-telemetry' AND session_id=?1
                 ORDER BY rowid DESC LIMIT ?2",
            )?;
            let rows = stmt.query_map(params![sid, limit], map_row)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
        } else {
            let mut stmt = self.conn.prepare(
                "SELECT at,actor,session_id,status,error FROM ledger
                 WHERE purpose='ui-telemetry'
                 ORDER BY rowid DESC LIMIT ?1",
            )?;
            let rows = stmt.query_map(params![limit], map_row)?;
            rows.collect::<Result<Vec<_>, _>>().map_err(Into::into)
        }
    }
}

fn map_row(r: &rusqlite::Row<'_>) -> rusqlite::Result<UiEventRow> {
    let status: String = r.get("status")?;
    let action = UiAction::parse(&status).ok_or(rusqlite::Error::InvalidColumnName(format!(
        "unknown ui action '{status}'"
    )))?;
    // session_id 列可空（表结构允许 NULL）；本 purpose 的行恒有值，
    // 手工改库的 NULL 行读成空串而不是炸整批（坏一行不挡其余，错误隔离同律）。
    let surface_id: Option<String> = r.get("session_id")?;
    Ok(UiEventRow {
        at: r.get("at")?,
        actor: r.get("actor")?,
        surface_id: surface_id.unwrap_or_default(),
        action,
        detail: r.get("error")?,
    })
}

#[cfg(test)]
mod tests {
    use super::{UiAction, UI_TELEMETRY_PURPOSE};
    use crate::nt_store::NeobotStore;

    #[test]
    fn roundtrip_fields_intact_reverse_order() {
        let store = NeobotStore::open(":memory:").expect("内存库");
        store.log_ui_event("human", "chat", UiAction::View, None).expect("记1");
        store
            .log_ui_event("agent-7", "chat", UiAction::Command, Some("neobot convo list"))
            .expect("记2");
        store.log_ui_event("human", "trace", UiAction::Override, Some("no")).expect("记3");
        let all = store.list_ui_events(None, 100).expect("读");
        assert_eq!(all.len(), 3, "三行全在");
        assert_eq!(all[0].surface_id, "trace", "倒序（后记先出）");
        assert_eq!(all[0].action, UiAction::Override);
        assert_eq!(all[0].actor, "human");
        assert_eq!(all[2].detail, None, "缺省 detail 为 None");
        assert_eq!(all[1].detail.as_deref(), Some("neobot convo list"));
    }

    #[test]
    fn filter_by_surface() {
        let store = NeobotStore::open(":memory:").expect("内存库");
        store.log_ui_event("human", "chat", UiAction::View, None).expect("记");
        store.log_ui_event("human", "trace", UiAction::View, None).expect("记");
        let chat = store.list_ui_events(Some("chat"), 100).expect("按表面查");
        assert_eq!(chat.len(), 1);
        assert_eq!(chat[0].surface_id, "chat");
        assert!(store.list_ui_events(Some("nope"), 100).expect("查无").is_empty());
    }

    #[test]
    fn invalid_refused_nothing_lands() {
        let store = NeobotStore::open(":memory:").expect("内存库");
        assert!(store.log_ui_event("", "chat", UiAction::View, None).is_err(), "空 actor 拒");
        assert!(store.log_ui_event("human", "  ", UiAction::View, None).is_err(), "空表面拒");
        assert!(
            store
                .log_ui_event("human", "chat", UiAction::View, Some(&"x".repeat(2001)))
                .is_err(),
            "超限 detail 拒（不截断）"
        );
        assert_eq!(store.list_ui_events(None, 100).expect("读").len(), 0, "拒收零落库");
    }

    #[test]
    fn limit_clamped_nonnegative() {
        let store = NeobotStore::open(":memory:").expect("内存库");
        store.log_ui_event("human", "chat", UiAction::View, None).expect("记");
        assert!(store.list_ui_events(None, 0).expect("0").is_empty(), "limit 0 即空");
        assert!(store.list_ui_events(None, -5).expect("负数").is_empty(), "负数夹到 0（禁 LIMIT -1 陷阱）");
        assert_eq!(store.list_ui_events(None, 1).expect("1").len(), 1);
    }

    #[test]
    fn purpose_tag_stable() {
        assert_eq!(UI_TELEMETRY_PURPOSE, "ui-telemetry", "改 purpose 即改存储口径");
    }
}

// ── Wire Format (from Kimi Code: JSONL event stream) ──

use super::provider::NeoCodexMode;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
#[serde(tag = "type")]
pub enum WireEvent {
    UserMessage {
        content: String,
        timestamp: i64,
        #[serde(default)]
        attachments: Option<Vec<NeoCodexAttachment>>,
    },
    AgentMessage {
        content: String,
        timestamp: i64,
    },
    ToolCall {
        name: String,
        args: String,
        result: String,
        duration_ms: u64,
        success: bool,
    },
    SystemEvent {
        kind: String,
        detail: String,
        timestamp: i64,
    },
    GoalUpdate {
        id: String,
        state: String,
        description: String,
    },
    ModeChange {
        from: NeoCodexMode,
        to: NeoCodexMode,
    },
    SessionMeta {
        name: String,
        timestamp: i64,
        #[serde(default)]
        tags: Vec<String>,
    },
    // P1-2: side chat now carries a role so the UI can render a real answer
    // bubble; `role` defaults to "user" so pre-fix wire lines stay compatible.
    SideChatMessage {
        content: String,
        timestamp: i64,
        #[serde(default)]
        role: String,
    },
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct NeoCodexAttachment {
    pub name: String,
    pub size: u64,
    pub mime_type: String,
    #[serde(default)]
    pub data: Option<String>,
}

#[derive(Debug, Clone)]
pub struct WireSession {
    pub session_id: String,
    pub events: Vec<WireEvent>,
    pub path: std::path::PathBuf,
}

/// 会话文件根目录（`WireSession::new` 与 `neocode trace` CLI 共用单一公式）。
pub fn sessions_dir() -> std::path::PathBuf {
    dirs::data_dir()
        .unwrap_or_else(|| std::path::PathBuf::from(".neocodex"))
        .join("neocodex")
        .join("sessions")
}

impl WireSession {
    pub fn new(session_id: &str) -> Self {
        Self {
            session_id: session_id.to_string(),
            events: Vec::new(),
            path: sessions_dir().join(format!("{}.jsonl", session_id)),
        }
    }

    pub fn record(&mut self, event: WireEvent) {
        // Bound in-memory growth: long-running sessions otherwise accumulate
        // every message/tool event in memory forever. The JSONL file below
        // keeps the full history for replay/load, so only the live Vec is
        // capped.
        const MAX_IN_MEMORY_EVENTS: usize = 10_000;
        self.events.push(event.clone());
        if self.events.len() > MAX_IN_MEMORY_EVENTS {
            let drop_to = self.events.len() - MAX_IN_MEMORY_EVENTS;
            self.events.drain(0..drop_to);
        }
        if let Some(parent) = self.path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(line) = serde_json::to_string(&event) {
            // T6 留存语义（`nt_neocode_rules::accept_record`）：≥1MiB 的新记录
            // **拒绝落盘**（上游 zero「new records of that size are rejected」）
            // ⇒ 本文件此后永不含超大行（replay 的超大行跳过只对遗留/外来文件生效）。
            // 内存 `events` 仍保有此事件（上面已 push）——文件与内存的不对称是
            // **有意的**，故告警文本明示「replay 将不含此事件」。
            if !nt_neocode_rules::accept_record(line.len() as u64) {
                log::warn!(
                    "[wire] 事件行 {} 字节 ≥1MiB，按留存语义不落盘（replay 将不含此事件）: {}",
                    line.len(),
                    self.path.display()
                );
            } else {
                // 2026-10-02：原 `let _ =` 丢弃 ⇒ 写失败则「full history for replay」**静默截断**
                //    （本文件 :85-88 自述它就是耐久记录，`load()`/`replay()` 靠它回放）。
                // ⛔ `record()` 返回 `()` ⇒ 没有 `?` 可用 ⇒ 用日志作观察通道
                //    （范式抄 `nt_dispatch_loop.rs:251`，该处注释逐字解释了这个取舍）。
                if let Err(e) = std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&self.path)
                    .and_then(|f| {
                        use std::io::Write;
                        writeln!(&f, "{}", line)
                    })
                {
                    log::warn!(
                        "[wire] 追加事件到 {} 失败 ⇒ replay 历史将不完整: {e}",
                        self.path.display()
                    );
                }
            }
        }
    }

    /// 回放（T6 留存语义）：脏行与 ≥1MiB 遗留行**跳过且计数**。
    ///
    /// 旧实现 `filter_map(from_str.ok())` 把「没看见」与「有意略过」混同；
    /// 跳过是本模块有意的（`nt_neocode_rules::should_skip_line`），
    /// 故计数并 `log::warn` —— 不静默。
    pub fn replay(path: &std::path::Path) -> Vec<WireEvent> {
        let content = std::fs::read_to_string(path).unwrap_or_default();
        let mut out = Vec::new();
        let mut skipped = 0usize;
        for l in content.lines() {
            let parsed = serde_json::from_str::<WireEvent>(l);
            if nt_neocode_rules::should_skip_line(parsed.is_err(), l.len() as u64) {
                skipped += 1;
                continue;
            }
            if let Ok(ev) = parsed {
                out.push(ev);
            }
        }
        if skipped > 0 {
            log::warn!(
                "[wire] replay 略过 {skipped} 行（脏行或 ≥1MiB 遗留行）: {}",
                path.display()
            );
        }
        out
    }

    /// Load all events for this session (empty if none recorded yet).
    pub fn load(&self) -> Vec<WireEvent> {
        if self.path.exists() {
            Self::replay(&self.path)
        } else {
            Vec::new()
        }
    }
}

/// 事件自带时间戳 → 毫秒（生产端 `as_secs() as i64` ⇒ **秒**；负值钳 0，防御式）。
///
/// `None` ＝ 该事件族无时戳字段（ToolCall/GoalUpdate/ModeChange——见 §T6-3 表）。
fn event_timestamp_ms(ev: &WireEvent) -> Option<u64> {
    let secs = match ev {
        WireEvent::UserMessage { timestamp, .. }
        | WireEvent::AgentMessage { timestamp, .. }
        | WireEvent::SystemEvent { timestamp, .. }
        | WireEvent::SessionMeta { timestamp, .. }
        | WireEvent::SideChatMessage { timestamp, .. } => *timestamp,
        WireEvent::ToolCall { .. } | WireEvent::GoalUpdate { .. } | WireEvent::ModeChange { .. } => {
            return None
        }
    };
    Some(secs.max(0) as u64 * 1000)
}

/// T6 轨迹映射：转录事件流 → [`nt_neocode_rules::TraceRow`]（纯函数，供
/// `neocode trace` 消费；口径写死于 `DESIGN-NEOCODE-T6-TRACE-2026-10-18.md` §T6-3）。
///
/// - `t_ms`：带时戳事件用自身值（**秒→毫秒**）；无时戳事件**继承前一条**
///   的时间戳（运行时钟，不插值）；流首无前序 ⇒ 0。
/// - `turn`：`UserMessage` 开轮（0 起）；非用户行归「其前最近一条用户消息」
///   的轮；首条用户消息之前的事件归 `turn 0`。
/// - `duration_ms`：wire 生产端两处硬编码 `0` ＝ **未测占位** ⇒ `0 → None`
///   （模块口径「未知≠0：硬填 0 会让 `>10s` 谓词撒谎」），`>0 → Some`
///   （产线接真实测量后自动生效）。
/// - `failed`：`ToolCall.success == false`，或 `SystemEvent.kind` 以 `error`
///   结尾（生产端 `provider_error`）。
/// - `tokens`：wire 无 token 数据 ⇒ 恒 `None`（`tok>` 谓词永不命中，诚实）。
///
/// **1:1 保序**：输出与输入等长同序（渲染层可按 idx 对齐原事件取 detail）。
pub fn events_to_rows(events: &[WireEvent]) -> Vec<nt_neocode_rules::TraceRow> {
    use nt_neocode_rules::{TraceKind, TraceRow};
    let mut rows: Vec<TraceRow> = Vec::new();
    let mut users_seen = 0usize;
    let mut last_ms: Option<u64> = None;
    for ev in events {
        let (kind, label, failed, duration_ms): (TraceKind, String, bool, Option<u64>) = match ev {
            WireEvent::UserMessage { .. } => (TraceKind::Other, "user".to_string(), false, None),
            WireEvent::AgentMessage { .. } => (TraceKind::Llm, "agent".to_string(), false, None),
            WireEvent::ToolCall {
                name,
                duration_ms,
                success,
                ..
            } => (
                TraceKind::Tool,
                name.clone(),
                !*success,
                if *duration_ms > 0 {
                    Some(*duration_ms)
                } else {
                    None
                },
            ),
            WireEvent::SystemEvent { kind, .. } => {
                let is_err = kind.ends_with("error");
                (
                    if is_err { TraceKind::Error } else { TraceKind::Other },
                    format!("system:{kind}"),
                    is_err,
                    None,
                )
            }
            WireEvent::GoalUpdate { id, .. } => {
                (TraceKind::Decision, format!("goal:{id}"), false, None)
            }
            WireEvent::ModeChange { .. } => (TraceKind::Decision, "mode".to_string(), false, None),
            WireEvent::SessionMeta { .. } => (TraceKind::Other, "session".to_string(), false, None),
            WireEvent::SideChatMessage { role, .. } => {
                (TraceKind::Other, format!("side:{role}"), false, None)
            }
        };
        let own_ms = event_timestamp_ms(ev);
        if let Some(ms) = own_ms {
            last_ms = Some(ms);
        }
        let is_user = matches!(ev, WireEvent::UserMessage { .. });
        let turn = if is_user {
            users_seen
        } else {
            users_seen.saturating_sub(1)
        };
        rows.push(TraceRow {
            t_ms: own_ms.or(last_ms).unwrap_or(0),
            turn,
            kind,
            label,
            failed,
            duration_ms,
            tokens: None,
        });
        if is_user {
            users_seen += 1;
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_wire_format_roundtrip() {
        let mut session = WireSession::new("test-wire");
        session.record(WireEvent::UserMessage {
            content: "hello".into(),
            timestamp: 1000,
            attachments: None,
        });
        assert_eq!(session.events.len(), 1);
    }

    #[test]
    fn test_wire_replay() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("neocodex_test_wire_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("replay_test.jsonl");
        let event = WireEvent::UserMessage {
            content: "replay".into(),
            timestamp: 42,
            attachments: None,
        };
        let line = serde_json::to_string(&event).unwrap();
        let mut f = std::fs::File::create(&path).unwrap();
        writeln!(f, "{}", line).unwrap();
        drop(f);

        let events = WireSession::replay(&path);
        assert_eq!(events.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn t6_replay_skips_malformed_and_huge() {
        // T6 留存（P2 靶）：坏行与 ≥1MiB 遗留行跳过（计数在 log；行为＝不返回）。
        let dir = std::env::temp_dir().join(format!("neocodex_t6_replay_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("s.jsonl");
        let good = serde_json::to_string(&WireEvent::UserMessage {
            content: "ok".into(),
            timestamp: 1,
            attachments: None,
        })
        .unwrap();
        let huge = serde_json::to_string(&WireEvent::UserMessage {
            content: "x".repeat((1 << 20) + 10),
            timestamp: 2,
            attachments: None,
        })
        .unwrap();
        assert!(huge.len() as u64 >= (1 << 20), "夹具行必须 ≥1MiB");
        let mut body = String::new();
        body.push_str(&good);
        body.push('\n');
        body.push_str("{ 这不是 JSON\n");
        body.push_str(&huge);
        body.push('\n');
        body.push_str(&good);
        body.push('\n');
        std::fs::write(&path, body).unwrap();
        let events = WireSession::replay(&path);
        assert_eq!(events.len(), 2, "坏行与超大行都被跳过，两条好行保留");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn t6_record_rejects_huge_event() {
        // T6 留存（P3 靶）：≥1MiB 新事件拒落盘；内存 events 仍持有（有意不对称）。
        let dir = std::env::temp_dir().join(format!("neocodex_t6_record_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("rec.jsonl");
        let mut s = WireSession {
            session_id: "rec".into(),
            events: Vec::new(),
            path: path.clone(),
        };
        s.record(WireEvent::UserMessage {
            content: "small".into(),
            timestamp: 1,
            attachments: None,
        });
        s.record(WireEvent::UserMessage {
            content: "y".repeat((1 << 20) + 10),
            timestamp: 2,
            attachments: None,
        });
        assert_eq!(s.events.len(), 2, "内存仍持有两条");
        let text = std::fs::read_to_string(&path).unwrap();
        assert_eq!(text.lines().count(), 1, "文件只落小行（大行拒写）");
        match serde_json::from_str::<WireEvent>(text.lines().next().unwrap()).unwrap() {
            WireEvent::UserMessage { content, .. } => assert_eq!(content, "small"),
            other => panic!("落盘行应为小 UserMessage，实际: {other:?}"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn t6_events_to_rows_maps_kinds_turns_and_flags() {
        // T6 映射（P1 靶）：kind/failed/duration 0→None/turn/继承时钟 全断言。
        let events = vec![
            WireEvent::SessionMeta {
                name: "s".into(),
                timestamp: 10,
                tags: vec![],
            },
            WireEvent::UserMessage {
                content: "u1".into(),
                timestamp: 100,
                attachments: None,
            },
            WireEvent::AgentMessage {
                content: "a1".into(),
                timestamp: 105,
            },
            WireEvent::ToolCall {
                name: "shell".into(),
                args: "ls".into(),
                result: "boom".into(),
                duration_ms: 0,
                success: false,
            },
            WireEvent::ToolCall {
                name: "shell".into(),
                args: "make".into(),
                result: "ok".into(),
                duration_ms: 1500,
                success: true,
            },
            WireEvent::SystemEvent {
                kind: "provider_error".into(),
                detail: "x".into(),
                timestamp: 160,
            },
            WireEvent::GoalUpdate {
                id: "g1".into(),
                state: "blocked".into(),
                description: "d".into(),
            },
            WireEvent::ModeChange {
                from: NeoCodexMode::Agent,
                to: NeoCodexMode::Plan,
            },
            WireEvent::SideChatMessage {
                content: "q".into(),
                timestamp: 170,
                role: "user".into(),
            },
            WireEvent::UserMessage {
                content: "u2".into(),
                timestamp: 200,
                attachments: None,
            },
            WireEvent::AgentMessage {
                content: "a2".into(),
                timestamp: 205,
            },
        ];
        let rows = events_to_rows(&events);
        assert_eq!(rows.len(), events.len(), "1:1 保序");
        // turn：首条用户消息之前归 0；u1 及其应答归 0；u2 开 1。
        assert_eq!(rows[0].turn, 0);
        assert_eq!(rows[2].turn, 0, "应答归其开启轮的 turn");
        assert_eq!(rows[9].turn, 1);
        assert_eq!(rows[10].turn, 1);
        // t_ms：自身（秒→ms）与继承。
        assert_eq!(rows[0].t_ms, 10_000);
        assert_eq!(rows[3].t_ms, 105_000, "ToolCall 继承前序时戳");
        assert_eq!(rows[5].t_ms, 160_000);
        assert_eq!(rows[7].t_ms, 160_000, "ModeChange 继承");
        assert_eq!(rows[10].t_ms, 205_000);
        // kind/failed/duration。
        assert_eq!(rows[1].kind, nt_neocode_rules::TraceKind::Other);
        assert_eq!(rows[2].kind, nt_neocode_rules::TraceKind::Llm);
        assert_eq!(rows[3].kind, nt_neocode_rules::TraceKind::Tool);
        assert!(rows[3].failed, "success=false ⇒ failed");
        assert_eq!(rows[3].duration_ms, None, "0＝未测占位 ⇒ None（未知≠0）");
        assert_eq!(rows[4].duration_ms, Some(1500));
        assert!(!rows[4].failed);
        assert_eq!(rows[5].kind, nt_neocode_rules::TraceKind::Error);
        assert!(rows[5].failed, "provider_error ⇒ failed");
        assert_eq!(rows[6].kind, nt_neocode_rules::TraceKind::Decision);
        assert_eq!(rows[8].label, "side:user");
        assert!(rows.iter().all(|r| r.tokens.is_none()), "wire 无 token 数据");
        // 与 trajectory 纯部连用（导航口径）。
        assert_eq!(nt_neocode_rules::failed_indices(&rows), vec![3, 5]);
        let blocks = nt_neocode_rules::project(&rows, nt_neocode_rules::ProjectionMode::Equal);
        assert_eq!(blocks.len(), 2, "u1/u2 各开一块");
        assert_eq!(blocks[0].turn, 0);
        assert_eq!(blocks[0].rows.len(), 9);
        assert_eq!(blocks[1].turn, 1);
    }
}
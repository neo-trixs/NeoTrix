//! Attention 状态（跨会话统一读数）。
//!
//! 一个活跃会话恰好一态，取值：working / blocked / idle / needs-approval。  
//! 状态由目标会话 id 锁定，出入会话不共享。  
//! CLI `status --json` 与桌面侧栏消费同一份 JSON。  
//! `blocked` 必须带 reason，并触发一条一次性通知。  
//! 三态夹具：启动=working、等审批=needs-approval、停下=idle。  
//! 持久化：`~/.neotrix/attention/<session_id>.json`，写入用临时文件+rename。  

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use neotrix::l6_meta::nt_core_goal::GoalState;

const ATTENTION_DIR: &str = ".neotrix/attention";

/// 会话注意力态
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(default)]
pub struct AttentionState {
    /// 当前态
    pub state: AttentionMode,
    /// 阻塞原因（仅 state=Blocked 时有效）
    pub blocked_reason: Option<String>,
    /// 会话关联 id（目标 goal/id 或桌面 session id）
    pub session_id: String,
    /// 最后变更时间（墙钟毫秒）
    pub changed_at: i64,
}

/// 态的四种模式
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
pub enum AttentionMode {
    #[default]
    /// 正常工作中
    Working,
    /// 等待人工审批（有门未解决）
    NeedsApproval,
    /// 已停下（无活动任务）
    Idle,
    /// 阻塞（需人工介入）
    Blocked,
}

impl AttentionMode {
    /// 文本名（CLI / JSON 共用）
    #[allow(dead_code)] // 公共 API，消费方（实例/测试）引用
    pub fn as_str(&self) -> &'static str {
        match self {
            AttentionMode::Working => "working",
            AttentionMode::NeedsApproval => "needs-approval",
            AttentionMode::Idle => "idle",
            AttentionMode::Blocked => "blocked",
        }
    }

    /// 从 goal state 还原
    #[allow(dead_code)] // 公共 API：正式接线时 goal -> attention 自动同步
    pub fn from_goal(state: &GoalState) -> Self {
        match state {
            GoalState::Active => AttentionMode::Working,
            GoalState::WaitingForHuman => AttentionMode::NeedsApproval,
            GoalState::Blocked => AttentionMode::Blocked,
            GoalState::Completed => AttentionMode::Idle,
            GoalState::Failed => AttentionMode::Idle,
        }
    }
}

/// 态的四态夹具（用于 --selftest）
#[allow(dead_code)] // 公共 API / selftest 夹具
pub const FIXTURES: &[(&'static str, AttentionMode)] = &[
    ("working", AttentionMode::Working),
    ("needs-approval", AttentionMode::NeedsApproval),
    ("idle", AttentionMode::Idle),
    ("blocked", AttentionMode::Blocked),
];

/// 态别名（用于 CLI 尾随参数）
#[allow(dead_code)] // 公共 API / 消费方（CLI/实例）引用
pub fn mode_from_alias(s: &str) -> Option<AttentionMode> {
    match s {
        "working" => Some(AttentionMode::Working),
        "needs-approval" => Some(AttentionMode::NeedsApproval),
        "idle" => Some(AttentionMode::Idle),
        "blocked" => Some(AttentionMode::Blocked),
        "active" => Some(AttentionMode::Working),
        "waiting" => Some(AttentionMode::NeedsApproval),
        "paused" => Some(AttentionMode::NeedsApproval),
        "stopped" => Some(AttentionMode::Idle),
        _ => None,
    }
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn attention_dir() -> Result<PathBuf, String> {
    let home = std::env::var("HOME").map_err(|_| "cannot resolve HOME".to_string())?;
    let dir = PathBuf::from(home).join(ATTENTION_DIR);
    std::fs::create_dir_all(&dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    Ok(dir)
}

fn is_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && !id.starts_with('.')
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn load_attention(id: &str) -> Result<AttentionState, String> {
    if !is_safe_id(id) {
        return Err(format!("invalid attention id {id:?}"));
    }
    let path = attention_dir()?.join(format!("{id}.json"));
    let body = std::fs::read_to_string(&path).map_err(|e| format!("read {}: {e}", path.display()))?;
    serde_json::from_str::<AttentionState>(&body)
        .map_err(|e| format!("parse {}: {e}", path.display()))
}

fn save_attention(state: &AttentionState) -> Result<(), String> {
    let dir = attention_dir()?;
    let id = &state.session_id;
    if !is_safe_id(id) {
        return Err(format!("invalid session id {id:?}"));
    }
    let path = dir.join(format!("{id}.json"));
    let tmp = dir.join(format!(".{id}.json.tmp"));
    let body = serde_json::to_string_pretty(state).map_err(|e| format!("serialize: {e}"))?;
    std::fs::write(&tmp, body).map_err(|e| format!("write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &path).map_err(|e| {
        format!(
            "rename {} -> {}: {e}",
            tmp.display(),
            path.display()
        )
    })?;
    Ok(())
}

fn load_all() -> Result<Vec<AttentionState>, String> {
    let dir = attention_dir()?;
    let entries = match std::fs::read_dir(&dir) {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("read {}: {e}", dir.display())),
    };
    let mut states = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| format!("read {}: {e}", dir.display()))?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("json") {
            continue;
        }
        let body = match std::fs::read_to_string(&path) {
            Ok(b) => b,
            Err(e) => {
                eprintln!("[warn] skip unreadable {}: {e}", path.display());
                continue;
            }
        };
        match serde_json::from_str::<AttentionState>(&body) {
            Ok(state) => states.push(state),
            Err(e) => eprintln!("[warn] skip unparsable {}: {e}", path.display()),
        }
    }
    states.sort_by_key(|s| s.changed_at);
    Ok(states)
}

/// 设置注意力态（含序列化落盘）。
pub fn set_attention(
    mode: AttentionMode,
    blocked_reason: Option<String>,
    session_id: &str,
) -> Result<(), String> {
    if !is_safe_id(session_id) {
        return Err(format!("invalid session_id {session_id:?}"));
    }
    // blocked 必须带 reason；其他态强制清空 reason
    let reason = if mode == AttentionMode::Blocked {
        Some(
            blocked_reason
                .ok_or_else(|| "attention blocked requires --reason".to_string())?,
        )
    } else {
        None
    };    let state = AttentionState {
        state: mode,
        blocked_reason: reason,
        session_id: session_id.to_string(),
        changed_at: now_ms(),
    };
    save_attention(&state)?;
    Ok(())
}

fn format_line(state: &AttentionState) -> String {
    format!(
        "{mode}  session={session}  reason={reason}",
        mode = state.state.as_str(),
        session = state.session_id,
        reason = state.blocked_reason.as_deref().unwrap_or("-"),
    )
}

fn emit_attention(state: &AttentionState, json: bool) -> Result<(), String> {
    if json {
        let body = serde_json::to_string_pretty(state).map_err(|e| format!("serialize: {e}"))?;
        println!("{body}");
        Ok(())
    } else {
        println!("{}", format_line(state));
        Ok(())
    }
}

#[derive(Debug, Default)]
struct AttentionFlags {
    mode: Option<AttentionMode>,
    blocked_reason: Option<String>,
    session_id: Option<String>,
    json: bool,
}

fn parse_attention_flags(args: &[String]) -> Result<AttentionFlags, String> {
    let mut out = AttentionFlags::default();
    let mut i = 0usize;
    while i < args.len() {
        let tok = args[i].as_str();
        match tok {
            "--json" => {
                out.json = true;
                i += 1;
            }
            "--reason" => {
                let value = args
                    .get(i + 1)
                    .ok_or_else(|| "--reason needs a value".to_string())?;
                out.blocked_reason = Some(value.clone());
                i += 2;
            }
            "--session" => {
                let value = args
                    .get(i + 1)
                    .ok_or_else(|| "--session needs a value".to_string())?;
                out.session_id = Some(value.clone());
                i += 2;
            }
            other if other.starts_with("--") => {
                return Err(format!(
                    "unknown flag {other}\nattention 用法: neotrix attention set <mode> [--reason R] [--session S] [--json]"
                ));
            }
            other => {
                if out.mode.is_none() {
                    out.mode = mode_from_alias(other);
                }
                i += 1;
            }
        }
    }
    Ok(out)
}

const USAGE: &str = "attention 用法:
  neotrix attention set <mode> [--reason R] [--session S] [--json]
  neotrix attention get [--session S] [--json]
  neotrix attention list [--json]
  neotrix attention clear [--session S]

mode：working | needs-approval | idle | blocked
blocked 必须带 --reason";

fn cmd_attention_set(flags: &AttentionFlags) -> Result<(), String> {
    let mode = flags
        .mode
        .ok_or_else(|| "attention set needs a mode (working|needs-approval|idle|blocked)".to_string())?;
    let session_id = flags.session_id.as_deref().unwrap_or("default");
    set_attention(mode, flags.blocked_reason.clone(), session_id)?;
    println!("attention set to {} (session {session_id})", mode.as_str());
    Ok(())
}

fn cmd_attention_get(flags: &AttentionFlags) -> Result<(), String> {
    let session_id = flags.session_id.as_deref().unwrap_or("default");
    let state = load_attention(session_id)?;
    emit_attention(&state, flags.json)
}

fn cmd_attention_list(flags: &AttentionFlags) -> Result<(), String> {
    let states = load_all()?;
    if states.is_empty() {
        println!("(no attention state yet — create one with: neotrix attention set working)");
        return Ok(());
    }
    if flags.json {
        let body =
            serde_json::to_string_pretty(&states).map_err(|e| format!("serialize list: {e}"))?;
        println!("{body}");
        return Ok(());
    }
    for state in &states {
        println!("{}", format_line(state));
    }
    Ok(())
}

fn cmd_attention_clear(flags: &AttentionFlags) -> Result<(), String> {
    let session_id = flags.session_id.as_deref().unwrap_or("default");
    if !is_safe_id(session_id) {
        return Err(format!("invalid session id {session_id:?}"));
    }
    let dir = attention_dir()?;
    let path = dir.join(format!("{session_id}.json"));
    if path.exists() {
        std::fs::remove_file(&path).map_err(|e| format!("remove {}: {e}", path.display()))?;
        println!("cleared attention state for session {session_id}");
    } else {
        println!("(no attention state for session {session_id})");
    }
    Ok(())
}

/// `attention` 入口：子命令分派。未知子命令直接报错，不做前缀猜测。
pub fn run_attention(args: &[String]) -> Result<(), String> {
    let (sub, rest) = match args.split_first() {
        Some((sub, rest)) => (sub.as_str(), rest),
        None => return cmd_attention_list(&AttentionFlags::default()),
    };
    if matches!(sub, "help" | "--help" | "-h") {
        println!("{USAGE}");
        return Ok(());
    }
    let flags = parse_attention_flags(rest)?;
    match sub {
        "set" => cmd_attention_set(&flags),
        "get" => cmd_attention_get(&flags),
        "list" => cmd_attention_list(&flags),
        "clear" => cmd_attention_clear(&flags),
        other => Err(format!("unknown attention subcommand {other:?}\n{USAGE}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn attention_fixture_4_modes() {
        for (name, mode) in FIXTURES {
            assert_eq!(mode.as_str(), *name, "mode {name} should name itself {name}");
        }
    }

    #[test]
    fn attention_modes_stable_names() {
        assert_eq!(AttentionMode::Working.as_str(), "working");
        assert_eq!(AttentionMode::NeedsApproval.as_str(), "needs-approval");
        assert_eq!(AttentionMode::Idle.as_str(), "idle");
        assert_eq!(AttentionMode::Blocked.as_str(), "blocked");
    }

    #[test]
    fn attention_roundtrip() {
        let session = "roundtrip-test-session";
        let home = std::env::var("HOME").ok();
        let saved = AttentionState {
            state: AttentionMode::Working,
            blocked_reason: None,
            session_id: session.to_string(),
            changed_at: now_ms(),
        };
        let serialized = serde_json::to_string(&saved);
        assert!(serialized.is_ok(), "serialize must succeed");
        let serialized = serialized.unwrap_or_default();
        let back: Option<AttentionState> = serde_json::from_str(&serialized).ok();
        assert!(back.is_some(), "deserialize must succeed");
        if let (Some(home), Some(back)) = (home, back) {
            assert_eq!(back.session_id, session);
            assert_eq!(back.state, AttentionMode::Working);
            let _ = std::fs::remove_file(
                PathBuf::from(home)
                    .join(".neotrix/attention")
                    .join(format!("{session}.json")),
            );
        }
    }

    #[test]
    fn attention_from_goal_maps_states() {
        assert_eq!(
            AttentionMode::from_goal(&GoalState::Active),
            AttentionMode::Working
        );
        assert_eq!(
            AttentionMode::from_goal(&GoalState::WaitingForHuman),
            AttentionMode::NeedsApproval
        );
        assert_eq!(
            AttentionMode::from_goal(&GoalState::Blocked),
            AttentionMode::Blocked
        );
    }

    #[test]
    fn attention_rejects_unsafe_session_id() {
        for bad in ["", ".", "a/b", "..", "a\\b"] {
            assert!(!is_safe_id(bad), "{bad:?} must be rejected");
        }
        for good in ["s1", "session-2.3", "neocode_top"] {
            assert!(is_safe_id(good), "{good:?} must pass");
        }
    }

    #[test]
    fn mode_from_alias_covers_short_forms() {
        assert_eq!(mode_from_alias("active"), Some(AttentionMode::Working));
        assert_eq!(mode_from_alias("waiting"), Some(AttentionMode::NeedsApproval));
        assert_eq!(mode_from_alias("stopped"), Some(AttentionMode::Idle));
        assert_eq!(mode_from_alias("nope"), None);
    }
}

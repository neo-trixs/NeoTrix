//! Goal 入口：把 `l6_meta::nt_core_goal` 的状态机接到 CLI 与磁盘。
//!
//! 分工与 `entry/approval.rs` 同律：状态机住 L6，保持无 I/O 的纯数据；
//! 存储与参数解析留在装配层，因为文件布局是消费方的决定，L6 不该知道
//! `~/.neotrix/goals` 存在。
//!
//! 持久化位置：`~/.neotrix/goals/<id>.json`，一个 goal 一个文件，写入用
//! 「临时文件 + rename」保证半截内容不会被下次读到。没有数据库：goal 数量
//! 是十级，单文件足以支撑「进程被 kill 后重启仍读到同一 goal」。
//!
//! 退出码约定与 `entry` 其他命令一致：`Ok` 返回 0，`Err` 由 main 打成
//! `error: ...` 并 exit 1。

use std::path::{Path, PathBuf};

use neotrix::l6_meta::nt_core_goal::{Goal, GoalState};

const USAGE: &str = "goal 用法:
  neotrix goal start <objective> [--scope S] [--max-turns N] [--max-cost F] [--owner WHO] [--json]
  neotrix goal list [--json]
  neotrix goal status <id> [--json]
  neotrix goal turn <id> [--cost F]
  neotrix goal todo add <id> <description>
  neotrix goal todo done <id> <todo-id>
  neotrix goal gate add <id> <description>
  neotrix goal gate resolve <id> <gate-id>
  neotrix goal block <id> <reason>
  neotrix goal complete <id>

存储：~/.neotrix/goals/<id>.json";

/// 参数解析结果。字段只覆盖 state machine 真正需要的旋钮，
/// 未知 flag 一律拒绝（静默忽略会让人以为参数生效了）。
#[derive(Debug, Default)]
struct Flags {
    json: bool,
    scope: Option<String>,
    owner: Option<String>,
    max_turns: Option<u32>,
    max_cost: Option<f64>,
    cost: Option<f64>,
    positional: Vec<String>,
}

fn parse_flags(args: &[String]) -> Result<Flags, String> {
    let mut out = Flags::default();
    let mut i = 0usize;
    while i < args.len() {
        let tok = args[i].as_str();
        match tok {
            "--json" => {
                out.json = true;
                i += 1;
            }
            "--scope" | "--owner" | "--max-turns" | "--max-cost" | "--cost" => {
                let value = args
                    .get(i + 1)
                    .ok_or_else(|| format!("{tok} needs a value\n{USAGE}"))?;
                match tok {
                    "--scope" => out.scope = Some(value.clone()),
                    "--owner" => out.owner = Some(value.clone()),
                    "--max-turns" => {
                        let parsed = value.parse::<u32>().map_err(|_| {
                            format!("--max-turns expects a non-negative integer, got {value:?}")
                        })?;
                        out.max_turns = Some(parsed);
                    }
                    "--max-cost" => out.max_cost = Some(parse_non_negative(tok, value)?),
                    _ => out.cost = Some(parse_non_negative(tok, value)?),
                }
                i += 2;
            }
            other if other.starts_with("--") => {
                return Err(format!("unknown flag {other}\n{USAGE}"));
            }
            other => {
                out.positional.push(other.to_string());
                i += 1;
            }
        }
    }
    Ok(out)
}

fn parse_non_negative(flag: &str, raw: &str) -> Result<f64, String> {
    let parsed = raw
        .parse::<f64>()
        .map_err(|_| format!("{flag} expects a number, got {raw:?}"))?;
    if !parsed.is_finite() || parsed < 0.0 {
        return Err(format!(
            "{flag} must be a finite non-negative number, got {raw:?}"
        ));
    }
    Ok(parsed)
}

fn goals_dir() -> Result<PathBuf, String> {
    let home = dirs::home_dir().ok_or_else(|| "cannot resolve home directory".to_string())?;
    Ok(home.join(".neotrix").join("goals"))
}

/// id 来自命令行，直接拼进路径前必须挡住 `..` 与分隔符。
fn is_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && !id.starts_with('.')
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn allocate_id(dir: &Path) -> Result<String, String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    let base = format!("g-{}", now_ms());
    for attempt in 0..1000u32 {
        let id = if attempt == 0 {
            base.clone()
        } else {
            format!("{base}-{attempt}")
        };
        if !dir.join(format!("{id}.json")).exists() {
            return Ok(id);
        }
    }
    Err("cannot allocate a goal id: 1000 collisions in one millisecond".to_string())
}

fn save_goal(goal: &Goal) -> Result<(), String> {
    let dir = goals_dir()?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("create {}: {e}", dir.display()))?;
    let path = dir.join(format!("{}.json", goal.id));
    let tmp = dir.join(format!(".{}.json.tmp", goal.id));
    let body = serde_json::to_string_pretty(goal)
        .map_err(|e| format!("serialize goal {}: {e}", goal.id))?;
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

fn load_goal(id: &str) -> Result<Goal, String> {
    if !is_safe_id(id) {
        return Err(format!("invalid goal id {id:?}"));
    }
    let path = goals_dir()?.join(format!("{id}.json"));
    let body = std::fs::read_to_string(&path)
        .map_err(|e| format!("read {}: {e}", path.display()))?;
    serde_json::from_str::<Goal>(&body)
        .map_err(|e| format!("parse {}: {e}", path.display()))
}

/// 读取全部 goal。坏文件只告警到 stderr，不阻断其余条目的读取：
/// 一个半截文件不该让整个 `goal list` 变成不可用。
fn load_all() -> Result<Vec<Goal>, String> {
    let dir = goals_dir()?;
    let entries = match std::fs::read_dir(&dir) {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("read {}: {e}", dir.display())),
    };
    let mut goals = Vec::new();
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
        match serde_json::from_str::<Goal>(&body) {
            Ok(goal) => goals.push(goal),
            Err(e) => eprintln!("[warn] skip unparsable {}: {e}", path.display()),
        }
    }
    goals.sort_by_key(|g| g.created_at_ms);
    Ok(goals)
}

fn format_line(goal: &Goal) -> String {
    format!(
        "{id}  {state}  owner={owner}  turns={used}/{max_turns}  cost=${used_cost:.2}/${max_cost:.2}  {objective}",
        id = goal.id,
        state = goal.state.as_str(),
        owner = goal.owner.as_deref().unwrap_or("-"),
        used = goal.quota.used_turns,
        max_turns = goal.quota.max_turns,
        used_cost = goal.quota.used_cost_usd,
        max_cost = goal.quota.max_cost_usd,
        objective = goal.objective,
    )
}

fn print_json(goal: &Goal) -> Result<(), String> {
    let body = serde_json::to_string_pretty(goal).map_err(|e| format!("serialize: {e}"))?;
    println!("{body}");
    Ok(())
}

fn emit(goal: &Goal, json: bool) -> Result<(), String> {
    if json {
        print_json(goal)
    } else {
        println!("{}", format_line(goal));
        Ok(())
    }
}

fn require_id(flags: &Flags) -> Result<&str, String> {
    let id = flags
        .positional
        .first()
        .map(String::as_str)
        .ok_or_else(|| format!("missing goal id\n{USAGE}"))?;
    if !is_safe_id(id) {
        return Err(format!("invalid goal id {id:?}"));
    }
    Ok(id)
}

/// 读-改-写：任何会改状态的动作都走这一条，保证落盘一次。
fn mutate(id: &str, f: impl FnOnce(&mut Goal) -> Result<(), String>) -> Result<Goal, String> {
    let mut goal = load_goal(id)?;
    f(&mut goal)?;
    save_goal(&goal)?;
    Ok(goal)
}

fn cmd_start(flags: &Flags) -> Result<(), String> {
    let objective = flags.positional.join(" ");
    if objective.trim().is_empty() {
        return Err(format!("goal start needs an objective\n{USAGE}"));
    }
    let dir = goals_dir()?;
    let id = allocate_id(&dir)?;
    let scope = flags.scope.clone().unwrap_or_else(|| "default".to_string());
    let mut goal = Goal::new(&id, objective.trim(), scope.trim());
    if let Some(max_turns) = flags.max_turns {
        goal.quota.max_turns = max_turns;
    }
    if let Some(max_cost) = flags.max_cost {
        goal.quota.max_cost_usd = max_cost;
    }
    if let Some(owner) = flags.owner.as_deref() {
        goal.set_owner(owner);
    }
    save_goal(&goal)?;
    emit(&goal, flags.json)
}

fn cmd_list(flags: &Flags) -> Result<(), String> {
    let goals = load_all()?;
    if flags.json {
        let body =
            serde_json::to_string_pretty(&goals).map_err(|e| format!("serialize list: {e}"))?;
        println!("{body}");
        return Ok(());
    }
    if goals.is_empty() {
        println!("(no goals yet — create one with: neotrix goal start \"<objective>\")");
        return Ok(());
    }
    for goal in &goals {
        println!("{}", format_line(goal));
    }
    Ok(())
}

fn cmd_status(flags: &Flags) -> Result<(), String> {
    let id = require_id(flags)?;
    let goal = load_goal(id)?;
    emit(&goal, flags.json)
}

fn cmd_turn(flags: &Flags) -> Result<(), String> {
    let id = require_id(flags)?;
    let cost = flags.cost.unwrap_or(0.0);
    let goal = mutate(id, |goal| {
        if !goal.should_run() {
            return Err(format!(
                "goal {id} is not runnable: state={} turns={}/{} cost=${:.2}/${:.2}",
                goal.state.as_str(),
                goal.quota.used_turns,
                goal.quota.max_turns,
                goal.quota.used_cost_usd,
                goal.quota.max_cost_usd
            ));
        }
        goal.consume_turn(cost);
        Ok(())
    })?;
    emit(&goal, flags.json)
}

fn cmd_todo(flags: &Flags) -> Result<(), String> {
    let action = flags
        .positional
        .first()
        .map(String::as_str)
        .ok_or_else(|| format!("goal todo needs add|done\n{USAGE}"))?;
    match action {
        "add" => {
            let id = flags
                .positional
                .get(1)
                .map(String::as_str)
                .ok_or_else(|| format!("goal todo add needs <id> <description>\n{USAGE}"))?;
            let desc = flags.positional[2..].join(" ");
            if desc.trim().is_empty() {
                return Err(format!("goal todo add needs a description\n{USAGE}"));
            }
            let goal = mutate(id, |goal| {
                goal.add_todo(desc.trim());
                Ok(())
            })?;
            emit(&goal, flags.json)
        }
        "done" => {
            let id = flags
                .positional
                .get(1)
                .map(String::as_str)
                .ok_or_else(|| format!("goal todo done needs <id> <todo-id>\n{USAGE}"))?;
            let todo_id = flags
                .positional
                .get(2)
                .map(String::as_str)
                .ok_or_else(|| format!("goal todo done needs <id> <todo-id>\n{USAGE}"))?;
            let goal = mutate(id, |goal| {
                goal.complete_todo(todo_id)
                    .ok_or_else(|| format!("goal {id} has no todo {todo_id:?}"))
            })?;
            emit(&goal, flags.json)
        }
        other => Err(format!("unknown goal todo action {other:?}; use add|done")),
    }
}

fn cmd_gate(flags: &Flags) -> Result<(), String> {
    let action = flags
        .positional
        .first()
        .map(String::as_str)
        .ok_or_else(|| format!("goal gate needs add|resolve\n{USAGE}"))?;
    match action {
        "add" => {
            let id = flags
                .positional
                .get(1)
                .map(String::as_str)
                .ok_or_else(|| format!("goal gate add needs <id> <description>\n{USAGE}"))?;
            let desc = flags.positional[2..].join(" ");
            if desc.trim().is_empty() {
                return Err(format!("goal gate add needs a description\n{USAGE}"));
            }
            let goal = mutate(id, |goal| {
                goal.add_gate(desc.trim());
                Ok(())
            })?;
            emit(&goal, flags.json)
        }
        "resolve" => {
            let id = flags
                .positional
                .get(1)
                .map(String::as_str)
                .ok_or_else(|| format!("goal gate resolve needs <id> <gate-id>\n{USAGE}"))?;
            let gate_id = flags
                .positional
                .get(2)
                .map(String::as_str)
                .ok_or_else(|| format!("goal gate resolve needs <id> <gate-id>\n{USAGE}"))?;
            let goal = mutate(id, |goal| {
                goal.resolve_gate(gate_id)
                    .ok_or_else(|| format!("goal {id} has no gate {gate_id:?}"))
            })?;
            emit(&goal, flags.json)
        }
        other => Err(format!("unknown goal gate action {other:?}; use add|resolve")),
    }
}

fn cmd_block(flags: &Flags) -> Result<(), String> {
    let id = require_id(flags)?;
    let reason = flags
        .positional
        .get(1)
        .map(|s| s.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if reason.is_empty() {
        return Err(format!("goal block needs a reason\n{USAGE}"));
    }
    let goal = mutate(id, |goal| {
        goal.block(&reason);
        Ok(())
    })?;
    emit(&goal, flags.json)
}

fn cmd_complete(flags: &Flags) -> Result<(), String> {
    let id = require_id(flags)?;
    let goal = mutate(id, |goal| {
        if !goal.all_todos_done() {
            return Err(format!(
                "goal {id} cannot complete: {} of {} todos remain",
                goal.todos.iter().filter(|t| !t.done).count(),
                goal.todos.len()
            ));
        }
        if goal.waiting_for_human() {
            return Err(format!(
                "goal {id} cannot complete: {} gate(s) unresolved",
                goal.gates.iter().filter(|g| !g.resolved).count()
            ));
        }
        goal.complete();
        if goal.state != GoalState::Completed {
            return Err(format!(
                "goal {id} did not reach completed (state={})",
                goal.state.as_str()
            ));
        }
        Ok(())
    })?;
    emit(&goal, flags.json)
}

fn cmd_help() -> Result<(), String> {
    println!("{USAGE}");
    Ok(())
}

/// `goal` 入口：子命令分派。未知子命令直接报错，不做前缀猜测。
pub fn run_goal(args: &[String]) -> Result<(), String> {
    let (sub, rest) = match args.split_first() {
        Some((sub, rest)) => (sub.as_str(), rest),
        None => return cmd_help(),
    };
    if matches!(sub, "help" | "--help" | "-h") {
        return cmd_help();
    }
    let flags = parse_flags(rest)?;
    match sub {
        "start" => cmd_start(&flags),
        "list" => cmd_list(&flags),
        "status" => cmd_status(&flags),
        "turn" => cmd_turn(&flags),
        "todo" => cmd_todo(&flags),
        "gate" => cmd_gate(&flags),
        "block" => cmd_block(&flags),
        "complete" => cmd_complete(&flags),
        other => Err(format!("unknown goal subcommand {other:?}\n{USAGE}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn id_validation_rejects_traversal() {
        assert!(is_safe_id("g-123"));
        assert!(is_safe_id("g-123.4"));
        assert!(!is_safe_id(""));
        assert!(!is_safe_id(".."));
        assert!(!is_safe_id(".hidden"));
        assert!(!is_safe_id("a/b"));
        assert!(!is_safe_id("a\\b"));
    }

    #[test]
    fn flags_reject_unknown_and_bad_numbers() {
        let err = parse_flags(&["--nope".to_string()]).err();
        assert!(err.is_some(), "unknown flag must be rejected");
        let err = parse_flags(&["--max-turns".to_string(), "x".to_string()]).err();
        assert!(err.is_some(), "non-numeric max-turns must be rejected");
        let err = parse_flags(&["--max-cost".to_string(), "-1".to_string()]).err();
        assert!(err.is_some(), "negative cost must be rejected");
    }

    #[test]
    fn flags_keep_positionals_and_values() {
        let flags = match parse_flags(&[
            "build".to_string(),
            "the".to_string(),
            "thing".to_string(),
            "--scope".to_string(),
            "core".to_string(),
            "--json".to_string(),
        ]) {
            Ok(f) => f,
            Err(e) => {
                assert!(false, "parse must succeed: {e}");
                return;
            }
        };
        assert_eq!(flags.positional, vec!["build", "the", "thing"]);
        assert_eq!(flags.scope.as_deref(), Some("core"));
        assert!(flags.json);
    }

    #[test]
    fn format_line_carries_required_fields() {
        let mut goal = Goal::new("g-1", "ship it", "core");
        goal.set_owner("window-a");
        goal.consume_turn(0.5);
        let line = format_line(&goal);
        for needle in ["g-1", "active", "owner=window-a", "turns=1/100", "$0.50"] {
            assert!(line.contains(needle), "missing {needle:?} in {line:?}");
        }
    }
}

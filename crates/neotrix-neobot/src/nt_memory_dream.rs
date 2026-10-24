//! `nt_memory_dream` — auto-dream（后台记忆整理）的**三重门控编排**。
//!
//! 吸收 claude-code `src/services/autoDream/` 的**门控判据**，落到 neobot 已有
//! 组件上。⛔ **本模块不自带任何锁文件 / 租约 / fork / 记忆写入门实现** —— 那些
//! 全部复用仓内已测件（见下）。分界判定（补缺口 vs 造第二套）全文见 `TODO.yml`
//! 的 `neobot-auto-dream` 条目。
//!
//! # 上游四件 ↔ 我方复用件（逐条对码）
//!
//! | 上游（claude-code 2.8.4） | 我方复用件 | 为什么不是新写 |
//! |---|---|---|
//! | PID 锁（lock 文件 mtime = `lastConsolidatedAt`，死 PID 可抢占） | `nt_routine::DaemonGuard` | 已有 pidfile + `process_alive` 死 pid 抢占，且已测 |
//! | 原子租约 / 抢占 | `nt_routine::{read_lease_file, write_lease_file}` | 已有临时文件 + rename 原子写，且已测 |
//! | forked agent 执行整理 | `nt_agent_fork::{run_fork, history_from_task_ledger}` | 已有 seeded turn + 递归防护，且已测 |
//! | 记忆整理目标 | `nt_memory`（MEMORY.md）+ `nt_memory_layers`（三层分类） | 已有唯一记忆写入/分类实现 |
//!
//! # 三重门控（与上游同口径，可配）
//!
//! 1. **全局开关**（`enabled`）：关 ⇒ 一律不触发；
//! 2. **时间地板**（`min_hours`，缺省 24h）：距上次整理不足 ⇒ 不触发；
//! 3. **会话数地板**（`min_sessions`，缺省 5）：活跃会话不足 ⇒ 不触发。
//!
//! 上游另有 GrowthBook 远端开关（`tengu_onyx_plover`）；本仓**无远端配置下发**，
//! 故只保留本地开关（`enabled`）—— 不造一个永远返回默认值的远端桩。
//!
//! # ⛔ 不静默写记忆
//!
//! 整理结果**只出提案**（复用 `nt_memory_layers::review_memory` 的 read-only 口径），
//! 由用户确认后才走 `nt_memory::append_memory`。理由：后台任务静默改 `MEMORY.md`
//! 会让「模型依据什么记忆回答」变得不可追溯 —— 与 `neobot memory review` 的
//! 「只提方案零写」同律。

use std::path::Path;

/// 距上次整理的**最小小时数**（上游 `DEFAULTS.minHours = 24`）。
pub const DEFAULT_MIN_HOURS: i64 = 24;
/// 触发整理所需的**最小会话数**（上游 `DEFAULTS.minSessions = 5`）。
pub const DEFAULT_MIN_SESSIONS: i64 = 5;

/// 三重门控配置（全部可配；缺省与上游同口径）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DreamConfig {
    /// 全局开关（上游 `autoDreamEnabled`；本仓无远端下发，只此一项）。
    pub enabled: bool,
    /// 距上次整理的最小小时数。
    pub min_hours: i64,
    /// 触发所需最小会话数。
    pub min_sessions: i64,
}

impl Default for DreamConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            min_hours: DEFAULT_MIN_HOURS,
            min_sessions: DEFAULT_MIN_SESSIONS,
        }
    }
}

/// 门控判定输入（全部由调用方现取，本模块不碰 IO）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DreamInput {
    /// 距上次整理的**小时数**（调用方按 `last_consolidated_at` 算好传入）。
    pub hours_since_last: i64,
    /// 当前活跃会话数。
    pub active_sessions: i64,
    /// 整理锁是否被占用（调用方问 `DaemonGuard` 后传入）。
    ///
    /// 为什么不在本模块里直接问 `DaemonGuard`：`DaemonGuard::acquire` 会**写**
    /// pidfile（有副作用），而门控判定必须是纯函数才可单测。占用判定由调用方
    /// 用只读方式取得后传入。
    pub lock_held: bool,
}

/// 门控未通过的原因（**显式枚举**，不让调用方去解字符串）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DreamGate {
    /// 全局开关关闭。
    Disabled,
    /// 距上次整理不足 `min_hours`。
    TooSoon,
    /// 活跃会话不足 `min_sessions`。
    NotEnoughSessions,
    /// 整理锁被其他实例持有。
    LockHeld,
}

impl DreamGate {
    pub fn as_str(self) -> &'static str {
        match self {
            DreamGate::Disabled => "disabled",
            DreamGate::TooSoon => "too-soon",
            DreamGate::NotEnoughSessions => "not-enough-sessions",
            DreamGate::LockHeld => "lock-held",
        }
    }
}

/// 三重门控判定（**纯函数**：无 IO、无写盘、无子进程）。
///
/// `force` 跳过时间/会话两道门（手动 `/dream` 语义），但**不跳过**开关与锁 ——
/// 上游 `if (!force && hoursSince < cfg.minHours) return` 同口径：`force` 只放行
/// 频率门，不放行「用户明确关掉了」和「别人正在整理」。
pub fn dream_gate(
    cfg: &DreamConfig,
    input: &DreamInput,
    force: bool,
) -> Result<(), DreamGate> {
    if !cfg.enabled {
        return Err(DreamGate::Disabled);
    }
    if input.lock_held {
        return Err(DreamGate::LockHeld);
    }
    if force {
        return Ok(());
    }
    if input.hours_since_last < cfg.min_hours {
        return Err(DreamGate::TooSoon);
    }
    if input.active_sessions < cfg.min_sessions {
        return Err(DreamGate::NotEnoughSessions);
    }
    Ok(())
}

/// 门控路径与「是否真的触发整理」的一问一答（CLI / daemon 共用）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DreamDecision {
    /// 触发整理。
    Trigger,
    /// 不触发，带原因。
    Skip(DreamGate),
}

/// `dream_gate` 的决策包装（便于 CLI 打印与日志）。
pub fn decide(cfg: &DreamConfig, input: &DreamInput, force: bool) -> DreamDecision {
    match dream_gate(cfg, input, force) {
        Ok(()) => DreamDecision::Trigger,
        Err(gate) => DreamDecision::Skip(gate),
    }
}

/// 整理提示的**指令头**（吸收上游 `consolidationPrompt.ts` 的判据：让整理者
/// 只产出结构化提案，不直接改记忆文件）。
///
/// 本模块只提供指令文本；真实执行由调用方经 `nt_agent_fork::run_fork` 发起。
pub fn consolidation_directive() -> &'static str {
    "<neobot-dream>\n\
     整理本地记忆：只读 MEMORY.md 与近期会话，产出「提权/合并/归档」三类提案，\
     每提案带证据行；⛔ 不得直接修改任何文件。"
}

/// 整理锁路径（与 `nt_routine` 的 daemon pidfile **不同文件**，避免互相抢占）。
///
/// ⚠️ 锁语义本身复用 `nt_routine::DaemonGuard`；此处只定义 dream 自己的路径，
/// 由调用方 `DaemonGuard::new(dream_lock_path(data_dir))` 构造守卫。
pub fn dream_lock_path(data_dir: &Path) -> std::path::PathBuf {
    data_dir.join("dream-consolidate.pid")
}

/// 从配置目录读 `enabled` 覆盖（`config.json` 的 `autoDreamEnabled` 字段）。
///
/// 缺省 `true`（与上游 `setting !== undefined ? setting : gbDefault` 同律，
/// 只是本仓没有远端默认值那一层）。文件缺失/无字段 ⇒ 缺省，**不报错** ——
/// 门控读不到配置时按上游默认行为走，而不是让 dream 结构性失效。
pub fn load_dream_config(data_dir: &Path) -> DreamConfig {
    let path = data_dir.join("config.json");
    let Ok(raw) = std::fs::read_to_string(&path) else {
        return DreamConfig::default();
    };
    let Ok(value) = serde_json::from_str::<serde_json::Value>(&raw) else {
        return DreamConfig::default();
    };
    let mut cfg = DreamConfig::default();
    if let Some(v) = value.get("autoDreamEnabled").and_then(|v| v.as_bool()) {
        cfg.enabled = v;
    }
    if let Some(v) = value.get("autoDreamMinHours").and_then(|v| v.as_i64()) {
        if v > 0 {
            cfg.min_hours = v;
        }
    }
    if let Some(v) = value.get("autoDreamMinSessions").and_then(|v| v.as_i64()) {
        if v > 0 {
            cfg.min_sessions = v;
        }
    }
    cfg
}

/// 距上次整理的小时数（读锁文件 mtime；不存在 ⇒ 视为「从未整理」）。
///
/// 返回 `None` 表示「从未整理过」—— 调用方应把它当成「已过去无限久」，
/// 即时间门必过（首次整理不该被时间门挡住）。
pub fn hours_since_last_consolidation(data_dir: &Path, now_epoch: i64) -> Option<i64> {
    let path = dream_lock_path(data_dir);
    let meta = std::fs::metadata(&path).ok()?;
    let modified = meta.modified().ok()?;
    let last = modified
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_secs() as i64;
    if last > now_epoch {
        // 锁文件 mtime 在未来（时钟回拨/手工 touch）⇒ 不当成「刚整理过」。
        return None;
    }
    Some((now_epoch - last) / 3600)
}

/// PID 存活判定（与 `nt_routine::process_alive` 同口径：POSIX `kill -0`）。
///
/// 为什么不直接调 `nt_routine::process_alive`：它是私有 `fn`。本函数是同一判据的
/// **只读探测版**，供门控在「不写 pidfile」的前提下判断锁是否被活进程持有。
/// 若日后 `process_alive` 公开，应改为调用它并删除本函数（避免两处漂移）。
pub fn pid_is_live(pid: i32) -> bool {
    #[cfg(unix)]
    {
        std::process::Command::new("kill")
            .args(["-0", &pid.to_string()])
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
    }
    #[cfg(not(unix))]
    {
        let _ = pid;
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cfg() -> DreamConfig {
        DreamConfig::default()
    }

    fn input(hours: i64, sessions: i64, lock: bool) -> DreamInput {
        DreamInput {
            hours_since_last: hours,
            active_sessions: sessions,
            lock_held: lock,
        }
    }

    // ── 三重门各自独立生效 ───────────────────────────────────────────

    #[test]
    fn defaults_match_upstream() {
        let c = cfg();
        assert!(c.enabled);
        assert_eq!(c.min_hours, 24);
        assert_eq!(c.min_sessions, 5);
        assert_eq!(c.min_hours, DEFAULT_MIN_HOURS);
        assert_eq!(c.min_sessions, DEFAULT_MIN_SESSIONS);
    }

    #[test]
    fn all_gates_pass_triggers() {
        assert_eq!(
            dream_gate(&cfg(), &input(24, 5, false), false),
            Ok(()),
            "恰好触到两道地板应放行（>= 而非 >）"
        );
    }

    #[test]
    fn global_switch_off_blocks_even_when_forced() {
        let mut c = cfg();
        c.enabled = false;
        assert_eq!(dream_gate(&c, &input(999, 99, false), true), Err(DreamGate::Disabled));
    }

    #[test]
    fn lock_held_blocks_even_when_forced() {
        // force 放行频率门，但不放行「别人正在整理」。
        assert_eq!(dream_gate(&cfg(), &input(999, 99, true), true), Err(DreamGate::LockHeld));
    }

    #[test]
    fn too_soon_blocks_unforced() {
        assert_eq!(dream_gate(&cfg(), &input(23, 99, false), false), Err(DreamGate::TooSoon));
        // force 跳过的正是这一道。
        assert_eq!(dream_gate(&cfg(), &input(0, 99, false), true), Ok(()));
    }

    #[test]
    fn not_enough_sessions_blocks_unforced() {
        assert_eq!(dream_gate(&cfg(), &input(999, 4, false), false), Err(DreamGate::NotEnoughSessions));
        assert_eq!(dream_gate(&cfg(), &input(999, 0, false), true), Ok(()));
    }

    #[test]
    fn boundary_is_inclusive() {
        // 23h59m 仍算 too soon（整数小时向下取整由调用方负责，这里只验边界值）。
        assert_eq!(dream_gate(&cfg(), &input(23, 5, false), false), Err(DreamGate::TooSoon));
        assert_eq!(dream_gate(&cfg(), &input(24, 4, false), false), Err(DreamGate::NotEnoughSessions));
    }

    // ── decide 包装 ─────────────────────────────────────────────────

    #[test]
    fn decide_reports_gate_reason() {
        assert_eq!(decide(&cfg(), &input(24, 5, false), false), DreamDecision::Trigger);
        assert_eq!(
            decide(&cfg(), &input(1, 5, false), false),
            DreamDecision::Skip(DreamGate::TooSoon)
        );
    }

    #[test]
    fn gate_labels_are_stable() {
        assert_eq!(DreamGate::Disabled.as_str(), "disabled");
        assert_eq!(DreamGate::TooSoon.as_str(), "too-soon");
        assert_eq!(DreamGate::NotEnoughSessions.as_str(), "not-enough-sessions");
        assert_eq!(DreamGate::LockHeld.as_str(), "lock-held");
    }

    // ── 配置读取（不因缺配置而失效）─────────────────────────────────

    #[test]
    fn missing_config_falls_back_to_defaults() {
        let dir = std::env::temp_dir().join(format!("nt-dream-nocfg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(load_dream_config(&dir), cfg());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn config_overrides_are_applied() {
        let dir = std::env::temp_dir().join(format!("nt-dream-cfg-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(
            dir.join("config.json"),
            r#"{"autoDreamEnabled":false,"autoDreamMinHours":6,"autoDreamMinSessions":2}"#,
        )
        .expect("write");
        let c = load_dream_config(&dir);
        assert!(!c.enabled);
        assert_eq!(c.min_hours, 6);
        assert_eq!(c.min_sessions, 2);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn corrupt_config_falls_back_to_defaults() {
        let dir = std::env::temp_dir().join(format!("nt-dream-bad-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(dir.join("config.json"), "{not json").expect("write");
        assert_eq!(load_dream_config(&dir), cfg());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn non_positive_overrides_are_ignored() {
        let dir = std::env::temp_dir().join(format!("nt-dream-zero-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(
            dir.join("config.json"),
            r#"{"autoDreamMinHours":0,"autoDreamMinSessions":-3}"#,
        )
        .expect("write");
        assert_eq!(load_dream_config(&dir), cfg());
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ── 距上次整理的小时数 ──────────────────────────────────────────

    #[test]
    fn never_consolidated_returns_none() {
        let dir = std::env::temp_dir().join(format!("nt-dream-never-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        assert_eq!(hours_since_last_consolidation(&dir, 1_000_000), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn future_mtime_is_treated_as_never() {
        let dir = std::env::temp_dir().join(format!("nt-dream-future-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(dir.join("dream-consolidate.pid"), "123").expect("write");
        // now 早于 mtime ⇒ 时钟异常 ⇒ None（不误判成「刚整理过」）。
        assert_eq!(hours_since_last_consolidation(&dir, 1), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ── 指令与路径 ─────────────────────────────────────────────────

    #[test]
    fn directive_is_marked_and_read_only() {
        let d = consolidation_directive();
        assert!(d.contains("<neobot-dream>"));
        assert!(d.contains("不得直接修改"));
    }

    #[test]
    fn own_pid_is_live() {
        // 自证 pid_is_live 的活态判据可用（本进程必然活着）。
        assert!(pid_is_live(std::process::id() as i32));
    }

    #[test]
    fn lock_path_is_distinct_from_daemon_pidfile() {
        let dir = Path::new("/tmp/nt-dream-paths");
        assert_eq!(
            dream_lock_path(dir),
            dir.join("dream-consolidate.pid"),
            "dream 锁必须与 nt_routine daemon pidfile 不同文件，否则互相抢占"
        );
    }
}

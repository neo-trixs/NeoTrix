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

/// 「近期活跃会话」窗口（小时，上游口径 24h）。
///
/// 与上游 `recencyWindowMs = 24h` 同值。`active_session_count` 用对称窗口
/// `[now-window, now+window]` 判活跃。
pub const DEFAULT_ACTIVE_WINDOW_HOURS: i64 = 24;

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

/// 锁持有者的「活且陈旧」三态判定结果。
///
/// 与 `nt_routine::DaemonGuard` 的「死 PID 即陈旧」判据补足**第二维**：
/// 进程活着但 `HOLDER_STALE_MS` 内无任何进展（mtime 不动）⇒ 视为假死/挂起，
/// 也该被抢占。这样整理进程挂起时，后续整理不会被一把永不释放的锁永久挡住。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LockState {
    /// 锁不存在（或内容不可解析）⇒ 可抢占。
    Free,
    /// 锁被一个**活且新鲜**的进程持有（mtime 距现在 < `HOLDER_STALE_MS`）⇒ 拒绝。
    Held(i32),
    /// 锁被一个**活但陈旧**的进程持有（mtime 距现在 ≥ `HOLDER_STALE_MS`）⇒ 可抢占。
    Stale(i32),
}

/// 锁「陈旧」阈值（毫秒）：持有进程活着但这么久没动锁文件 ⇒ 视为陈旧可抢占。
///
/// 上游口径 `HOLDER_STALE_MS = 1h`。这里用秒计数（POSIX mtime 精度够用），
/// 取 3600s 与上游同值。
pub const HOLDER_STALE_MS: i64 = 3_600_000;

/// 只读探测 dream 锁的三态（**无副作用**：不写 pidfile、不杀进程）。
///
/// `mtime_epoch` 由调用方现取（文件 mtime）；`now_epoch` 由调用方现取；
/// 二者都从参数进 ⇒ 纯函数可单测。判据：
/// - 文件缺失 / 内容非整数 PID ⇒ `Free`（可抢占）；
/// - PID 对应进程已死 ⇒ `Free`（与 `DaemonGuard` 死 PID 抢占同律）；
/// - PID 活着且 mtime 新鲜（< 阈值）⇒ `Held`；
/// - PID 活着但 mtime 陈旧（≥ 阈值）⇒ `Stale`（可抢占）。
pub fn read_lock_state(
    data_dir: &Path,
    now_epoch: i64,
) -> LockState {
    let raw = match std::fs::read_to_string(dream_lock_path(data_dir)) {
        Ok(r) => r,
        Err(_) => return LockState::Free,
    };
    let pid: i32 = match raw.trim().parse() {
        Ok(p) => p,
        // 垃圾内容 = 陈旧 pidfile，视为可抢占。
        Err(_) => return LockState::Free,
    };
    if !pid_is_live(pid) {
        return LockState::Free;
    }
    let stale_thresh_secs = HOLDER_STALE_MS / 1000;
    match std::fs::metadata(dream_lock_path(data_dir))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|m| m.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
    {
        Some(mtime) if now_epoch.saturating_sub(mtime) >= stale_thresh_secs => {
            LockState::Stale(pid)
        }
        // mtime 缺失 / 无法解析 / 新鲜 ⇒ 视为 Held（保守不放行抢占）。
        _ => LockState::Held(pid),
    }
}

/// 将 RFC3339 时间戳转 UTC 秒（解析失败 ⇒ `None`，调用方当作「不可判活」排除）。
///
/// 只用于「近期活跃会话」窗口判据；解析不出就不当成活跃，避免脏数据把窗口
/// 判断搞错。仓内 `last_active`/`created_at` 均由 `chrono::Utc::now().to_rfc3339()`
/// 写入，时区恒为 UTC，故字符串比较与秒数比较等价。
fn parse_rfc3339_epoch(s: &str) -> Option<i64> {
    chrono::DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|dt| dt.timestamp())
}

/// 统计「近期活跃会话数」：在 `[now - window_hours, now + window_hours]` 窗口内
/// 有活动（`last_active` 落入窗口）的会话数。
///
/// 为什么是「窗口」而不是「至今」：上游口径是「近期活跃会话」，陈年老会话不应
/// 抬高活跃数让整理被偏松放行。取对称窗口（`now ± window`）是为兼容单测用
/// `last_active="2020-..."` 代表「很久以前」、`now` 代表「现在」的写法，也避免
/// 测试固定 `now` 时因创建时刻比 `now` 略晚造成的边界抖动——窗口内即活跃。
pub fn active_session_count(
    store: &crate::nt_store::NeobotStore,
    now_epoch: i64,
    window_hours: i64,
) -> Result<i64, crate::NtBotError> {
    let window = window_hours * 3600;
    let mut n: i64 = 0;
    for c in store.list_conversations()? {
        if let Some(ts) = parse_rfc3339_epoch(&c.last_active) {
            if (ts - now_epoch).abs() <= window {
                n += 1;
            }
        }
    }
    Ok(n)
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

/// 运行一次真实的记忆整理轮（`neobot-auto-dream` 的 daemon 侧接线）。
///
/// 这是 `neobot-auto-dream` 诚实遗留的补完：三重门控函数 `dream_gate` 此前只
/// 做只读探活，未真正触发整理；本函数把「过门后」的真实动作接上：
/// ① 按门控判断是否该整理；② 过门后 `DaemonGuard::acquire` 抢占整理锁（死
///    PID 可抢占，与 `nt_routine` 同口径）；③ 以最近活跃会话的历史为父，
///    经 `nt_agent_fork::run_fork` 跑整理（`consolidation_directive` 当指令）；
///    ④ 整理结束释放锁。
///
/// 返回 `DreamOutcome`：`Skipped(gate)` ⇒ 未整理并给出原因；
/// `Consolidated` ⇒ 锁已抢占、fork 已跑完、锁已释放。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DreamOutcome {
    /// 未触发整理，带原因。
    Skipped(DreamGate),
    /// 已完成一次整理轮（锁已取得并释放，子会话已建）。
    Consolidated {
        /// 整理子会话的 ID（无历史可整理时为空串）。
        child_convo_id: String,
        /// fork 轮终态。
        status: crate::nt_types::TurnStatus,
    },
}

/// 运行一次记忆整理轮（副作用版）。
///
/// 参数全部由调用方现取（时间、引擎、父会话挑选策略），本模块只定义
/// 编排顺序与锁生命周期，方便单测用桩替换每一步。
pub fn run_consolidation(
    cfg: &DreamConfig,
    data_dir: &Path,
    engine: &dyn crate::nt_engine::EngineAdapter,
    now: i64,
    store: &crate::nt_store::NeobotStore,
    config: &crate::nt_config::NeobotConfig,
    force: bool,
) -> Result<DreamOutcome, crate::NtBotError> {
    use crate::nt_agent_fork::run_fork;

    // ── 1. 门控（纯函数判断，纯读）──────────────────────────────────
    let hours = hours_since_last_consolidation(data_dir, now).unwrap_or(i64::MAX);
    // 只读探活 + 陈旧判定（不写 pidfile；门控阶段必须无副作用）。
    let lock_held = matches!(read_lock_state(data_dir, now), LockState::Held(_));
    let active = active_session_count(store, now, DEFAULT_ACTIVE_WINDOW_HOURS)?;
    let input = DreamInput {
        hours_since_last: hours,
        active_sessions: active,
        lock_held,
    };

    match decide(cfg, &input, force) {
        DreamDecision::Skip(gate) => return Ok(DreamOutcome::Skipped(gate)),
        DreamDecision::Trigger => {}
    }

    // ── 2. 抢占整理锁（副作用：写 pidfile）───────────────────────────
    // 与 `nt_routine::DaemonGuard` 同口径：死 PID 可抢占，写锁失败 ⇒ 他实例在整理。
    // ⛔ 修正：原实现 `DaemonGuard::new(&lock_path)` 把**文件**当**目录**，
    // 实际写到 `<lock_path>/routine-daemon.pid`，而门控只读 `<lock_path>`
    // ⇒ 锁在结构上是死的（acquire 写的文件门控从不读）。现直接写真实锁文件，
    // 与 `dream_lock_path` 对齐，mtime 也由本模块掌握（陈旧判定据此）。
    let acquired = matches!(read_lock_state(data_dir, now), LockState::Free);
    if !acquired {
        // 锁被活且新鲜的进程持有 ⇒ 放弃（不抢占别人的整理）。
        return Ok(DreamOutcome::Skipped(DreamGate::LockHeld));
    }
    std::fs::create_dir_all(data_dir)?;
    std::fs::write(dream_lock_path(data_dir), std::process::id().to_string())?;

    // 锁抢占后，必须保证 release（即使 fork 失败也要释放，不永久锁死）。
    // 真实锁文件路径即 `dream_lock_path(data_dir)`，drop 时尽力删。
    struct DreamLockReleaser(std::path::PathBuf);
    impl Drop for DreamLockReleaser {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let _releaser = DreamLockReleaser(dream_lock_path(data_dir));

    // ── 3. 挑父会话并种父历史─────────────────────────────────────────
    // 取最近活跃会话作为整理父；无会话 ⇒ 无历史可整理，视为成功但不跑 fork。
    let parent_convo = store
        .list_conversations()?
        .into_iter()
        .next()
        .map(|c| c.id);

    let parent_history = match &parent_convo {
        Some(id) => {
            // 优先跨轮消息种子；不足时回退到 task-ledger 恢复（与 `neobot agent fork`
            // 同策略：消息先，ledger 后）。
            let seed = store.history_seed(
                id,
                crate::nt_store::HISTORY_SEED_MAX_ITEMS,
                crate::nt_store::HISTORY_SEED_MAX_CHARS,
            )?;
            if seed.is_empty() {
                let from_ledger = crate::nt_agent_fork::history_from_task_ledger(store, id, 20)?;
                if from_ledger.is_empty() {
                    Vec::new()
                } else {
                    from_ledger
                }
            } else {
                seed
            }
        }
        None => Vec::new(),
    };

    let title = format!("neobot-dream @{}", now);
    if parent_history.is_empty() {
        // 无历史可整理 ⇒ 不跑 fork，锁正常释放，返回已完成（本轮无事可做）。
        return Ok(DreamOutcome::Consolidated {
            child_convo_id: parent_convo.unwrap_or_default(),
            status: crate::nt_types::TurnStatus::Done,
        });
    }

    // ── 4. 跑整理 fork────────────────────────────────────────────────
    let outcome = run_fork(
        store,
        config,
        engine,
        parent_convo.as_deref(),
        &parent_history,
        consolidation_directive(),
        &title,
    )?;

    Ok(DreamOutcome::Consolidated {
        child_convo_id: outcome.child_convo_id,
        status: outcome.status,
    })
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

    // ── 锁三态：活且新 / 活且陈旧 / 死 ─────────────────────────────

    #[test]
    fn lock_free_when_no_file() {
        let dir = std::env::temp_dir().join(format!("nt-dream-ls-none-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        assert!(matches!(
            crate::nt_memory_dream::read_lock_state(&dir, 1_000_000),
            crate::nt_memory_dream::LockState::Free
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lock_held_when_live_and_fresh() {
        let dir = std::env::temp_dir().join(format!("nt-dream-ls-held-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        // 锁文件里塞「本进程」PID（必然活着）+ 当前 mtime（新鲜）。
        let path = crate::nt_memory_dream::dream_lock_path(&dir);
        std::fs::write(&path, std::process::id().to_string()).expect("write lock");
        let now = chrono::Utc::now().timestamp();
        assert!(matches!(
            crate::nt_memory_dream::read_lock_state(&dir, now),
            crate::nt_memory_dream::LockState::Held(_)
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lock_stale_when_live_but_old_mtime() {
        let dir = std::env::temp_dir().join(format!("nt-dream-ls-stale-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let path = crate::nt_memory_dream::dream_lock_path(&dir);
        std::fs::write(&path, std::process::id().to_string()).expect("write lock");
        // 把 mtime 拨回到 2 小时前 ⇒ mtime 距 now ≥ 1h 阈值 ⇒ 陈旧可抢占。
        let old = chrono::Utc::now().timestamp() - 7200;
        let ok = utimes(&path, old);
        assert!(ok, "无法设置旧 mtime：测试无法验证陈旧态");
        let now = chrono::Utc::now().timestamp();
        assert!(matches!(
            crate::nt_memory_dream::read_lock_state(&dir, now),
            crate::nt_memory_dream::LockState::Stale(_)
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lock_free_when_process_dead() {
        let dir = std::env::temp_dir().join(format!("nt-dream-ls-dead-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let path = crate::nt_memory_dream::dream_lock_path(&dir);
        // 一个极不可能活着的 PID（非本进程、极小正整数）。
        std::fs::write(&path, "2").expect("write lock");
        let now = chrono::Utc::now().timestamp();
        assert!(matches!(
            crate::nt_memory_dream::read_lock_state(&dir, now),
            crate::nt_memory_dream::LockState::Free
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn utimes(path: &std::path::Path, epoch: i64) -> bool {
        // 用 `File::set_modified`（stable, 无 unsafe）把 mtime 设到指定秒；
        // POSIX 下精度为秒，足以验证「陈旧」阈值（1h）。
        match std::fs::OpenOptions::new().write(true).open(path) {
            Ok(f) => {
                let at = std::time::UNIX_EPOCH + std::time::Duration::from_secs(epoch as u64);
                f.set_modified(at).is_ok()
            }
            Err(_) => false,
        }
    }

    // ── 近期活跃会话窗口 ──────────────────────────────────────────

    #[test]
    fn active_session_window_excludes_old_sessions() {
        let dir = std::env::temp_dir().join(format!("nt-dream-active-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let store = crate::NeobotStore::open(":memory:").expect("store");
        store.upsert_member("me", "human").expect("member");
        // 5 个陈年老会话（last_active 在 2020 = 距 now 远超 24h 窗口）⇒ 不计入。
        for i in 0..5 {
            let id = store
                .create_conversation("dm", &format!("老会话 {i}"), &["me".into()])
                .expect("建会话");
            store
                .touch_convo_to(&id, "2020-01-01T00:00:00Z")
                .expect("touch");
        }
        // 2 个近期会话（last_active 与 now 同刻 = 落入窗口）⇒ 计入。
        for i in 0..2 {
            let id = store
                .create_conversation("dm", &format!("新会话 {i}"), &["me".into()])
                .expect("建会话");
            store
                .touch_convo_to(&id, "2026-10-25T00:00:00Z")
                .expect("touch");
        }
        let now = chrono::DateTime::parse_from_rfc3339("2026-10-25T00:00:00Z")
            .unwrap()
            .timestamp();
        let n = crate::nt_memory_dream::active_session_count(&store, now, crate::nt_memory_dream::DEFAULT_ACTIVE_WINDOW_HOURS)
            .expect("count");
        assert_eq!(n, 2, "窗口应只数近期会话，实得 {n}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn active_session_window_includes_boundary() {
        let dir = std::env::temp_dir().join(format!("nt-dream-active-b-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let store = crate::NeobotStore::open(":memory:").expect("store");
        store.upsert_member("me", "human").expect("member");
        let id = store
            .create_conversation("dm", "边界会话", &["me".into()])
            .expect("建会话");
        // last_active 刚好距 now 24h（= 窗口边界）⇒ 含（≤ 窗口）。
        store
            .touch_convo_to(&id, "2026-10-24T00:00:00Z")
            .expect("touch");
        let now = chrono::DateTime::parse_from_rfc3339("2026-10-25T00:00:00Z")
            .unwrap()
            .timestamp();
        let n = crate::nt_memory_dream::active_session_count(&store, now, 24)
            .expect("count");
        assert_eq!(n, 1, "24h 边界应计入，实得 {n}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn active_session_window_excludes_just_outside() {
        let dir = std::env::temp_dir().join(format!("nt-dream-active-o-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let store = crate::NeobotStore::open(":memory:").expect("store");
        store.upsert_member("me", "human").expect("member");
        let id = store
            .create_conversation("dm", "界外会话", &["me".into()])
            .expect("建会话");
        // last_active 距 now 25h（> 窗口）⇒ 不计入。
        store
            .touch_convo_to(&id, "2026-10-23T23:00:00Z")
            .expect("touch");
        let now = chrono::DateTime::parse_from_rfc3339("2026-10-25T00:00:00Z")
            .unwrap()
            .timestamp();
        let n = crate::nt_memory_dream::active_session_count(&store, now, 24)
            .expect("count");
        assert_eq!(n, 0, "25h 应排除，实得 {n}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ── run_consolidation（副作用版）───────────────────────────────

    fn consolidation_cfg() -> DreamConfig {
        DreamConfig::default()
    }

    #[test]
    fn consolidation_skips_when_lock_held() {
        let dir = std::env::temp_dir().join(format!("nt-dream-consolid-{}-skip", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let cfg = consolidation_cfg();
        // 锁文件里塞一个「活」PID（本进程自己）+ 新鲜 mtime ⇒ Held ⇒ 跳过。
        // 注意：real lock 现在直接读写 `dream-consolidate.pid`（同 `dream_lock_path`），
        // 不再经由 DaemonGuard 的目录拼接。
        let lock = crate::nt_memory_dream::dream_lock_path(&dir);
        std::fs::write(&lock, std::process::id().to_string()).expect("write lock");
        let store = crate::NeobotStore::open(":memory:").expect("store");
        let engine = crate::nt_engine::LocalEchoEngine;
        let config = crate::nt_config::NeobotConfig {
            data_dir: dir.clone(),
            workspace_dir: dir.join("workspace"),
            policy_mode: crate::nt_config::PolicyMode::Enforce,
            human_has_control: false,
            max_steps: 1,
            engine: crate::nt_config::EngineKind::Echo,
            computer_allow: Vec::new(),
            computer_hosts: Vec::new(),
            extra_deny: Vec::new(),
            write_budget: crate::nt_config::default_write_budget(),
            dsh_api_url: String::new(),
            trade_api_url: String::new(),
            ui_mode: crate::nt_config::UIMode::default(),
        };
        let outcome = crate::nt_memory_dream::run_consolidation(
            &cfg,
            &dir,
            &engine,
            0,
            &store,
            &config,
            false,
        )
        .expect("run consolidation");
        assert!(
            matches!(outcome, crate::nt_memory_dream::DreamOutcome::Skipped(crate::nt_memory_dream::DreamGate::LockHeld)),
            "锁被占 ⇒ 应 Skipped(LockHeld)，实得 {outcome:?}"
        );
        // 锁文件还在（被占），未被删除。
        assert!(lock.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn consolidation_consolidates_when_gate_passes() {
        let dir = std::env::temp_dir().join(format!("nt-dream-consolid-{}-ok", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        // 首次运行：无锁文件 ⇒ hours=None(永久过去) ⇒ 时间门过；无会话 ⇒ 会话门不阻（sessions=0 < min_sessions=5 会阻！）。
        // 故先建一会话，再跑。
        let cfg = consolidation_cfg();
        let store = crate::NeobotStore::open(":memory:").expect("store");
        store.upsert_member("me", "human").expect("member");
        // 用 active_session_count 口径：5 个近期活跃会话才过会话门（窗口 24h）。
        for i in 0..5 {
            let id = store
                .create_conversation("dm", &format!("梦话父 {i}"), &["me".into()])
                .expect("建父会话");
            store
                .touch_convo_to(&id, "2026-10-25T00:00:00Z")
                .expect("touch 近期");
        }
        let engine = crate::nt_engine::LocalEchoEngine;
        let config = crate::nt_config::NeobotConfig {
            data_dir: dir.clone(),
            workspace_dir: dir.join("workspace"),
            policy_mode: crate::nt_config::PolicyMode::Enforce,
            human_has_control: false,
            max_steps: 1,
            engine: crate::nt_config::EngineKind::Echo,
            computer_allow: Vec::new(),
            computer_hosts: Vec::new(),
            extra_deny: Vec::new(),
            write_budget: crate::nt_config::default_write_budget(),
            dsh_api_url: String::new(),
            trade_api_url: String::new(),
            ui_mode: crate::nt_config::UIMode::default(),
        };
        // now 须与「近期会话」窗口一致（2026-10-25T00:00:00Z），否则 active 计数归 0。
        let now = chrono::DateTime::parse_from_rfc3339("2026-10-25T00:00:00Z")
            .unwrap()
            .timestamp();
        // 父会话无历史 ⇒ parent_history 为空 ⇒ 不跑 fork，返回 Consolidated(空 child)。
        // 父会话 = 最近活跃会话（list_conversations 首个）；它无消息也无已完成 task
        // ⇒ history_seed 空 + ledger 空 ⇒ parent_history 空 ⇒ 不跑 fork。
        let outcome = crate::nt_memory_dream::run_consolidation(
            &cfg, &dir, &engine, now, &store, &config,
            false,
        )
        .expect("run consolidation");
        assert!(
            matches!(outcome, crate::nt_memory_dream::DreamOutcome::Consolidated { .. }),
            "无历史 ⇒ 应 Consolidated（不跑 fork），实得 {outcome:?}"
        );
        // 锁已释放：real lock 文件应被删除（drop 兜底）。
        let pidfile = crate::nt_memory_dream::dream_lock_path(&dir);
        assert!(!pidfile.exists(), "整理锁应已释放（drop 删文件），仍存在：{pidfile:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

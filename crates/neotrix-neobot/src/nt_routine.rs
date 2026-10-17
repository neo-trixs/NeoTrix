//! `nt_routine` — 定时例行（单机版）.
//!
//! 设计点（只取可单机落地的部分）：
//! - firing 帧（frame/read 二函数，单声明双读）。
//!   指令原文是 schedule 口吻（“每 15 分钟…”），裸发给模型会被读成
//!   “要不要建 schedule”，帧负责声明三件事：正在 firing、本轮干活、不许管 routines。
//! - 15min 地板（模型哄不住地板）。
//! - 10 连败自停（此处记 error 列 + 审计）。
//! - 最多 20 个启用例行、指令 2000 字上限。
//!
//! 不取：cron 表达式（无 cron 依赖，用 interval_secs）、channel 通知、
//! 多租户 owner（owner 为自由串，单机座位）。

use chrono::Utc;

use crate::nt_config::NeobotConfig;
use crate::nt_engine::EngineAdapter;
use crate::nt_error::NtBotError;
use crate::nt_store::NeobotStore;
use crate::nt_types::TurnStatus;

/// 例行最短间隔秒（15min 地板）。
pub const MIN_INTERVAL_SECS: i64 = 15 * 60;
/// 连败自停上限。
pub const FATIGUE_LIMIT: i64 = 10;
/// 同时启用的例行上限。
pub const MAX_ENABLED_ROUTINES: i64 = 20;
/// 指令上限（字符数）。
pub const MAX_INSTRUCTION_CHARS: usize = 2000;

/// 例行行（`routines` 表 1:1）。
#[derive(Debug, Clone)]
pub struct Routine {
    pub name: String,
    pub interval_secs: i64,
    pub instruction: String,
    pub owner: String,
    pub failures: i64,
    pub disabled: i64,
    pub next_run_at: i64,
    pub last_run_at: i64,
    pub last_error: Option<String>,
}

/// firing 帧（三句中文声明：正在 firing、本轮干活、不许管 routines）。
pub const FIRING_FRAME: [&str; 3] = [
    "你的一个 routine 正在按计划 firing，这就是那次 firing。",
    "在本轮内执行下面的指令：现在就干活，然后说清楚发生了什么。",
    "除非指令本身要求，否则不要创建、列出或修改任何 routine。",
];

/// 拼 firing 提示词（只包新消息；历史回放不再包，防帧叠帧）。
pub fn frame_firing(instruction: &str) -> String {
    format!("{}\n\n{instruction}", FIRING_FRAME.join("\n"))
}

/// 识别 firing 文本并剥帧（展示层/标题器用；非 firing 返回 None）。
/// 空指令的完整帧仍是 firing（返回 Some("")），不撒谎。
/// 整帧前缀匹配：只引用首句的调试文本不算 firing。
pub fn read_firing(text: &str) -> Option<String> {
    let prefix = format!("{}\n\n", FIRING_FRAME.join("\n"));
    text.strip_prefix(&prefix).map(str::to_owned)
}

/// 跑一次到期 firing：取例行 → 帧包装 → 走一轮本地 turn → 落结果。
/// 返回 `(TurnStatus, 是否本次致禁用)`。
pub fn fire_routine(
    store: &NeobotStore,
    config: &NeobotConfig,
    engine: &dyn EngineAdapter,
    name: &str,
    now_epoch: i64,
) -> Result<(TurnStatus, bool), NtBotError> {
    let routine = store
        .list_routines()?
        .into_iter()
        .find(|r| r.name == name)
        .ok_or_else(|| NtBotError::Store(format!("no such routine '{name}'")))?;
    if routine.disabled != 0 {
        return Err(NtBotError::Store(format!("routine '{name}' is switched off")));
    }
    let framed = frame_firing(&routine.instruction);
    let title = format!("routine: {name}");
    // 例行归属稳定会话（同名 routine 共用 `routine:<name>` 群组，不刷屏）。
    let convo_title = format!("routine:{name}");
    let convo_id = match store
        .list_conversations()?
        .into_iter()
        .find(|c| c.title == convo_title)
    {
        Some(c) => c.id,
        None => store.create_conversation("group", &convo_title, &[])?,
    };
    let status = crate::nt_agent::run_local_turn_as(
        store,
        config,
        engine,
        crate::nt_policy::Actor::Routine,
        &routine_actor(name),
        &title,
        &framed,
        Some(&convo_id),
    )?;
    let ok = status == TurnStatus::Done;
    let error = if ok {
        None
    } else {
        Some(format!("turn ended as {}", status.as_str()))
    };
    store.record_routine_run(name, now_epoch, ok, error.as_deref())?;
    let after = store
        .list_routines()?
        .into_iter()
        .find(|r| r.name == name)
        .ok_or_else(|| NtBotError::Store(format!("routine '{name}' vanished")))?;
    Ok((status, after.disabled != 0))
}

/// sweep 一次：取出到期例行逐个 fire，返回 `(fired, disabled_now)` 明细。
/// engine 失败（spawn 不起等）记一次失败，不中断后续例行。
/// ⚠️ **调用方义务**：本函数会跑到 `execute_tool`，但不装载插件 ⇒ 调用方
/// 必须先 `nt_plugins::init_and_audit(&cfg.data_dir)`。装载契约见
/// [`crate::nt_agent::run_local_turn_cancellable`] 文档（含「⛔ 不要逐轮装载」的理由）。
pub fn sweep_routines(
    store: &NeobotStore,
    config: &NeobotConfig,
    engine: &dyn EngineAdapter,
    now_epoch: i64,
) -> Result<Vec<(String, TurnStatus, bool)>, NtBotError> {
    let mut out = Vec::new();
    for routine in store.due_routines(now_epoch)? {
        match fire_routine(store, config, engine, &routine.name, now_epoch) {
            Ok((status, disabled)) => out.push((routine.name, status, disabled)),
            Err(err) => {
                let msg = err.to_string();
                // engine 起不来也记一次失败（疲劳律照转），不中断后续例行。
                let _recorded =
                    store.record_routine_run(&routine.name, now_epoch, false, Some(msg.as_str()));
                out.push((routine.name, TurnStatus::Blocked, false));
            }
        }
    }
    Ok(out)
}

/// 当前 epoch 秒（CLI/桌面层用；store 层保持无时钟）。
pub fn now_epoch() -> i64 {
    Utc::now().timestamp()
}

/// 本轮审计 actor 名（例行身份可查）：`routine:<name>`。
pub fn routine_actor(name: &str) -> String {
    format!("routine:{name}")
}

// ── 守护循环（2026-10-12）─────────────────────────────────────────────────
///
/// 补 `NEOBOT-RUNTIME-ARCH` §3 的 Routines 真缺口：原先 `sweep_routines` **只由
/// CLI 手动触发**（`cmd_routine_sweep`），没有常驻执行面 ⇒ 到期例行在没人手点时
/// 永远不跑。
///
/// 监督模式取自 DSH `src-tauri/src/service/scheduler/mod.rs`（MIT，已读原文）并熔炼：
/// - **自有实例守卫**（DSH `has_owned_process`）：pidfile 锁，防两个 daemon 重复 fire。
/// - **有界兜底轮询**（DSH 5s interval → 我方按 routines 地板取更长）：无 cron 依赖。
/// - **健康对账**（DSH「丢进程即回退 Stopped」）：引擎起不来要**说出来**并连续计数，
///   不是静默空转。
///
/// ⛔ 决策：本仓**不引入 cron 表达式**（无 cron 依赖，`interval_secs` 足够，与既有
/// 「不取 cron」同律）；⛔ 单机单 owner，不做多租户。

/// 守护循环的兜底轮询间隔秒（下限 15min，与例行地板同值；不允许更密）。
pub const DAEMON_MIN_POLL_SECS: i64 = MIN_INTERVAL_SECS;
/// 健康对账的连续失败上限（超过即让守护循环退出并留下最后错误，交给人看）。
pub const DAEMON_FAIL_LIMIT: i64 = 3;
/// pidfile 名（放在 data_dir 下，与库分离）。
pub const DAEMON_PIDFILE: &str = "routine-daemon.pid";

/// 守护循环一次 tick 的结果。
#[derive(Debug, Default)]
pub struct DaemonTick {
    /// 本 tick 实际 fire 的例行名。
    pub fired: Vec<String>,
    /// 本 tick 命中的到期例行数（含 fire 失败的）。
    pub due: usize,
}

/// 守护循环健康状态（对账读口）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DaemonHealth {
    /// 正常（有引擎，sweep 成功）。
    Ok,
    /// 引擎不可用（连续失败未达上限）。
    Degraded,
}

/// 自有实例守卫：pidfile 存在且进程活着 ⇒ 拒绝第二个 daemon。
/// ⛔ 不复用 DSH 的 `has_owned_process`（那是宿主进程树探测），我方只需
/// 「本机是否已有 daemon 在跑」这一个判据。
pub struct DaemonGuard {
    path: std::path::PathBuf,
}

impl DaemonGuard {
    pub fn new(data_dir: &std::path::Path) -> Self {
        Self {
            path: data_dir.join(DAEMON_PIDFILE),
        }
    }

    /// 尝试取得守卫（写 pidfile）。已有活实例 ⇒ `Err`。
    pub fn acquire(&self) -> Result<(), NtBotError> {
        if let Ok(Some(pid)) = self.read_live_pid() {
            return Err(NtBotError::Store(format!(
                "routine daemon already running (pid {pid})"
            )));
        }
        std::fs::create_dir_all(self.path.parent().unwrap_or(std::path::Path::new(".")))?;
        std::fs::write(&self.path, std::process::id().to_string())?;
        Ok(())
    }

    /// 释放守卫（正常退出或 drop 时尽力清）。
    pub fn release(&self) {
        let _ = std::fs::remove_file(&self.path);
    }

    /// 读 pidfile 并判定进程是否仍活（死 pid 视为陈旧，可抢占）。
    fn read_live_pid(&self) -> Result<Option<i32>, NtBotError> {
        let raw = match std::fs::read_to_string(&self.path) {
            Ok(r) => r,
            Err(_) => return Ok(None),
        };
        let pid: i32 = match raw.trim().parse() {
            Ok(p) => p,
            // 垃圾内容 = 陈旧 pidfile，视为可抢占（不算活）。
            Err(_) => return Ok(None),
        };
        if pid == std::process::id() as i32 {
            // 自己（重入测试等）已持有 ⇒ 算活。
            return Ok(Some(pid));
        }
        Ok(process_alive(pid).then_some(pid))
    }
}

impl Drop for DaemonGuard {
    fn drop(&mut self) {
        self.release();
    }
}

/// 进程存活判定（POSIX `kill -0` 语义；非 unix 视为活，保守不误杀）。
fn process_alive(pid: i32) -> bool {
    #[cfg(unix)]
    {
        // `kill -0` 不发信号，只查权限与存在性。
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

/// 守护循环状态（只有健康计数 ⇒ 显式传，不藏进大对象）。
///
/// ⛔ **为什么不做成「带方法的守护循环对象」**：`check_tool_entrypoints.py` 的调用边
/// 正则排除接收者前缀调用（`self.tick(..)` / `daemon.run_forever(..)` 不可见），
/// 于是方法链上的跑轮点**反向链为空** ⇒ 门必报「找不到装载点」。本仓既有跑轮面
/// （`fire_routine` / `sweep_routines`）全是自由函数，正是这条规约的由来。
/// ⇒ **新增跑轮面一律用自由函数**，状态用显式参数传递。
#[derive(Debug, Clone, Copy, Default)]
pub struct DaemonState {
    /// 连续失败计数（健康对账读口）。
    pub fails: i64,
}

/// 跑一轮：到期 sweep + 健康对账。自由函数（见 [`DaemonState`] 上的门规约说明）。
pub fn routine_daemon_tick(
    store: &NeobotStore,
    config: &NeobotConfig,
    engine: &dyn EngineAdapter,
    state: &mut DaemonState,
    now: i64,
) -> Result<DaemonTick, NtBotError> {
    let due = store.due_routines(now)?.len();
    let fired = sweep_routines(store, config, engine, now)?;
    let names: Vec<String> = fired.iter().map(|(n, _, _)| n.clone()).collect();
    // 健康对账：只有「本轮真有到期例行且全部 Done」才算健康 ⇒ 清零。
    // ⛔ 空闲轮（due=0）**不清零** —— 否则「没到期」会把引擎故障永久掩盖成 Ok
    //   （实测踩过：首轮失败后 next_run_at 已推进，后续轮恒空闲 ⇒ fails 恒 0）。
    // ⛔ 失败轮必增：engine 起不来要被说出来，不是静默空转。
    let all_ok = fired
        .iter()
        .all(|(_, status, _)| *status == TurnStatus::Done);
    if due > 0 {
        state.fails = if all_ok { 0 } else { state.fails + 1 };
    }
    Ok(DaemonTick { fired: names, due })
}

/// 当前健康态（连续失败达上限即降级）。
pub fn routine_daemon_health(state: &DaemonState) -> DaemonHealth {
    if state.fails >= DAEMON_FAIL_LIMIT {
        DaemonHealth::Degraded
    } else {
        DaemonHealth::Ok
    }
}

/// 生效的兜底轮询间隔秒（低于地板则抬到地板；模型哄不住地板，同例行）。
pub fn effective_poll_secs(poll_secs: i64) -> i64 {
    poll_secs.max(DAEMON_MIN_POLL_SECS)
}

/// ⭐ 常驻循环入口（自由函数）：取得守卫 → 反复 tick → 超过失败上限退出。
///
/// ⛔ **调用方义务**：本函数会跑到 `sweep_routines` → `execute_tool`，但不装载插件
/// ⇒ 调用方必须先 `nt_plugins::init_and_audit(&cfg.data_dir)`（或 CLI 的
/// `load_plugins_reporting_gaps`）。理由同 `sweep_routines` 的装载契约文档。
/// ⛔ 返回前必释放守卫（Drop 亦兜底）。返回值为已跑轮数（只在降级时返回）。
pub fn run_routine_daemon(
    store: &NeobotStore,
    config: &NeobotConfig,
    engine: &dyn EngineAdapter,
    poll_secs: i64,
) -> Result<u64, NtBotError> {
    let guard = DaemonGuard::new(&config.data_dir);
    guard.acquire()?;
    let poll = effective_poll_secs(poll_secs);
    let mut state = DaemonState::default();
    let mut ticks: u64 = 0;
    loop {
        match routine_daemon_tick(store, config, engine, &mut state, now_epoch()) {
            Ok(tick) => {
                ticks += 1;
                for name in &tick.fired {
                    log::info!("routine daemon fired '{name}'");
                }
            }
            Err(err) => {
                // 单轮错误不杀循环（对位 `sweep_routines` 的例行间隔离），但计入健康对账。
                state.fails += 1;
                log::warn!("routine daemon tick error: {err}");
            }
        }
        if routine_daemon_health(&state) == DaemonHealth::Degraded {
            log::error!(
                "routine daemon degraded after {} consecutive failing ticks; exiting",
                state.fails
            );
            return Ok(ticks);
        }
        std::thread::sleep(std::time::Duration::from_secs(poll as u64));
    }
}

#[cfg(test)]
mod tests {
    use super::{
        effective_poll_secs, frame_firing, read_firing, routine_daemon_health,
        routine_daemon_tick, DaemonGuard, DaemonHealth, DaemonState, DAEMON_FAIL_LIMIT,
        DAEMON_MIN_POLL_SECS,
    };
    use crate::nt_error::NtBotError;

    #[test]
    fn firing_frame_roundtrip() {
        let framed = frame_firing("check inbox");
        assert!(framed.contains("firing"));
        assert_eq!(read_firing(&framed).as_deref(), Some("check inbox"));
        // 非 firing 文本 → None
        assert_eq!(read_firing("check inbox"), None);
        // 只引用首句 → 仍是 None（整帧前缀才算）
        assert_eq!(read_firing("你的一个 routine 正在按计划 firing"), None);
        // 空指令整帧 → Some("")（是 firing，不撒谎）
        assert_eq!(read_firing(&frame_firing("")).as_deref(), Some(""));
    }

    fn cfg_and_store() -> (crate::nt_config::NeobotConfig, crate::nt_store::NeobotStore) {
        let dir = crate::nt_testutil::temp_dir("routine-daemon-test");
        let _ = std::fs::remove_dir_all(&dir);
        let config = crate::nt_config::NeobotConfig {
            data_dir: dir.clone(),
            workspace_dir: dir.join("workspace"),
            policy_mode: crate::nt_config::PolicyMode::Enforce,
            human_has_control: false,
            max_steps: 4,
            engine: crate::nt_config::EngineKind::Echo,
            computer_allow: Vec::new(),
            computer_hosts: Vec::new(),
            extra_deny: Vec::new(),
            write_budget: crate::nt_config::default_write_budget(),
            dsh_api_url: String::new(),
            trade_api_url: String::new(),
            ui_mode: crate::nt_config::UIMode::default(),
        };
        let store = crate::nt_store::NeobotStore::open(":memory:").expect("open");
        let store = crate::nt_store::NeobotStore::open(":memory:").expect("open");
        (config, store)
    }

    /// ⭐ **回归钉子：陈旧 pidfile 必须可抢占**。
///
/// 起因（实测）：daemon 被 `SIGTERM`/`SIGKILL` 杀掉时 Rust 的 `Drop` **不执行**
/// ⇒ pidfile 残留。若「看到 pidfile 就拒」，一个崩溃的守护循环会**永久**挡住
/// 重启（与 Handoff「重启永不自动重跑」同源的可用性陷阱）。
/// 判据：pid 已不存在 ⇒ 视为陈旧 ⇒ 允许接管。
#[test]
    fn stale_pidfile_is_reclaimed() {
        let (config, _store) = cfg_and_store();
        let guard = DaemonGuard::new(&config.data_dir);
        std::fs::create_dir_all(&config.data_dir).expect("mkdir");
        // 一个几乎不可能活着的 pid（上界附近的保留值）。
        std::fs::write(&guard.path, "4194303").expect("seed stale pidfile");
        // 陈旧 ⇒ 可接管
        guard.acquire().expect("stale pidfile must be reclaimable");
        // 接管后写入的是当前 pid
        let now_pid = std::fs::read_to_string(&guard.path).expect("read back");
        assert_eq!(now_pid.trim(), std::process::id().to_string());
        std::mem::forget(guard);
        let _ = std::fs::remove_dir_all(&config.data_dir);
    }

    #[test]
    fn guard_blocks_second_instance_and_releases() {
        let (config, _store) = cfg_and_store();
        let g1 = DaemonGuard::new(&config.data_dir);
        g1.acquire().expect("first acquires");
        // 同进程第二个守卫视为已持有 ⇒ 拒（重入保护）
        let g2 = DaemonGuard::new(&config.data_dir);
        assert!(g2.acquire().is_err());
        drop(g1); // release
        // 释放后可再取
        let g3 = DaemonGuard::new(&config.data_dir);
        g3.acquire().expect("third acquires after release");
        std::mem::forget(g3); // 避免 drop 二次清理（无碍，测试隔离目录）
        let _ = std::fs::remove_dir_all(&config.data_dir);
    }

    #[test]
    fn poll_interval_is_floored() {
        assert_eq!(effective_poll_secs(1), DAEMON_MIN_POLL_SECS);
        assert_eq!(effective_poll_secs(9000), 9000);
    }

    #[test]
    fn idle_tick_reports_healthy_and_fires_nothing() {
        let (config, store) = cfg_and_store();
        let engine = crate::nt_engine::LocalEchoEngine;
        let mut state = DaemonState::default();
        let tick = routine_daemon_tick(&store, &config, &engine, &mut state, 5000).expect("tick");
        assert_eq!(tick.due, 0);
        assert!(tick.fired.is_empty());
        assert_eq!(routine_daemon_health(&state), DaemonHealth::Ok);
        let _ = std::fs::remove_dir_all(&config.data_dir);
    }

    #[test]
    fn due_routine_is_fired_and_counted() {
        let (config, store) = cfg_and_store();
        store
            .register_routine("daily", 900, "check inbox", "alice", 1000)
            .expect("register");
        // next_run_at=1000（已到期；tick 用真 now，故 1000 < now 恒到期）
        let engine = crate::nt_engine::LocalEchoEngine;
        let mut state = DaemonState::default();
        let tick = routine_daemon_tick(&store, &config, &engine, &mut state, 5000).expect("tick");
        assert_eq!(tick.due, 1);
        assert_eq!(tick.fired, vec!["daily".to_owned()]);
        assert_eq!(routine_daemon_health(&state), DaemonHealth::Ok);
        let _ = std::fs::remove_dir_all(&config.data_dir);
    }

    /// ⭐ **回归钉子**：空闲轮（due=0）**不得**清零失败计数。
///
/// 起因（实测踩过）：首版把健康判定写成 `if due == 0 || all_ok { fails = 0 }`，
/// 于是「例行刚失败、next_run_at 已推进」之后所有轮都空闲 ⇒ 引擎故障被永久
/// 掩盖成 `Ok`。本测试钉住「空闲 ≠ 健康」。
#[test]
fn idle_tick_does_not_clear_failure_count() {
    let (config, store) = cfg_and_store();
    store
        .register_routine("boom", 900, "x", "alice", 0)
        .expect("register");
    struct FailingEngine;
    impl crate::nt_engine::EngineAdapter for FailingEngine {
        fn engine_id(&self) -> &str {
            "failing"
        }
        fn probe(&self) -> Result<String, NtBotError> {
            Ok("failing ready".to_owned())
        }
        fn run_turn(
            &self,
            _prompt: &str,
            _inbox: &[String],
        ) -> Result<crate::nt_engine::EngineTurn, NtBotError> {
            Err(NtBotError::Store("engine down".to_owned()))
        }
    }
    let mut state = DaemonState::default();
    // 第 1 轮：有到期例行且失败 ⇒ fails=1
    let t1 = routine_daemon_tick(&store, &config, &FailingEngine, &mut state, 5000).expect("tick");
    assert_eq!(t1.due, 1);
    assert_eq!(state.fails, 1);
    // 第 2 轮：例行已推进 next_run_at ⇒ 空闲；⛔ 空闲不得把 fails 清零
    let t2 = routine_daemon_tick(&store, &config, &FailingEngine, &mut state, 5000).expect("tick");
    assert_eq!(t2.due, 0, "second tick should be idle");
    assert_eq!(state.fails, 1, "idle tick must not clear the failure count");
    assert_eq!(routine_daemon_health(&state), DaemonHealth::Ok, "1 < limit ⇒ still Ok");
    let _ = std::fs::remove_dir_all(&config.data_dir);
}

/// ⭐ 变异钉子：把健康对账的 `all_ok` 恒置 true（去掉降级）⇒ 本测试必须红。
    #[test]
    fn consecutive_failing_ticks_degrade_health() {
        let (config, store) = cfg_and_store();
        store
            .register_routine("boom", 900, "x", "alice", 1000)
            .expect("register");
        // 用一个总是失败的引擎（run_turn 抛错 ⇒ turn 记 Blocked ⇒ 非 Done ⇒ 计 fail）。
        struct FailingEngine;
        impl crate::nt_engine::EngineAdapter for FailingEngine {
            fn engine_id(&self) -> &str {
                "failing"
            }
            fn probe(&self) -> Result<String, NtBotError> {
                Ok("failing ready".to_owned())
            }
            fn run_turn(&self, _prompt: &str, _inbox: &[String]) -> Result<crate::nt_engine::EngineTurn, NtBotError> {
                Err(NtBotError::Store("engine down".to_owned()))
            }
        }
        let mut state = DaemonState::default();
        for _ in 0..DAEMON_FAIL_LIMIT {
            // 每轮把例行重新置为到期（真守护循环里这是「下一个 interval 到期」）。
            // ⛔ 若不重置，首轮失败后 next_run_at 已推进，后续轮恒空闲 ⇒ fails 恒 0。
            store.remove_routine("boom").expect("remove");
            store
                .register_routine("boom", 900, "x", "alice", 0)
                .expect("re-register");
            let _ = routine_daemon_tick(&store, &config, &FailingEngine, &mut state, 5000);
        }
        assert_eq!(routine_daemon_health(&state), DaemonHealth::Degraded);
        let _ = std::fs::remove_dir_all(&config.data_dir);
    }

    /// ⭐ 变异钉子：把 `fails >= DAEMON_FAIL_LIMIT` 改成 `false`（永不降级）⇒ 红。
    #[test]
    fn health_degrades_exactly_at_limit() {
        let state = DaemonState {
            fails: DAEMON_FAIL_LIMIT - 1,
        };
        assert_eq!(routine_daemon_health(&state), DaemonHealth::Ok);
        let state = DaemonState { fails: DAEMON_FAIL_LIMIT };
        assert_eq!(routine_daemon_health(&state), DaemonHealth::Degraded);
    }
}

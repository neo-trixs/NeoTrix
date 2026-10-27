//! `nt_routine` — 定时例行（单机版）.
//!
//! 设计点（只取可单机落地的部分）：
//! - firing 帧（frame/read 二函数，单声明双读）。
//!   指令原文是 schedule 口吻（“每 15 分钟…”），裸发给模型会被读成
//!   “要不要建 schedule”，帧负责声明三件事：正在 firing、本轮干活、不许管 routines。
//! - 15min 地板（模型哄不住地板）。
//! - 10 连败自停（此处记 error 列 + 审计）。
//! - 最多 20 个启用例行、指令 2000 字上限。
//! - 租约式可恢复（2026-10-21）：后台例行带**租约 + 执行记录** ⇒ worker 中途
//!   崩溃后重跑**不重复执行**同一轮；租约到期可接管（不会永久锁死）。
//!
//! 不取：cron 表达式（无 cron 依赖，用 interval_secs）、channel 通知、
//! 多租户 owner（owner 为自由串，单机座位）。
//!
//! 租约这一节的已知缺口（写在这里，免得下一个读代码的人以为它更完备）：
//! - **手动单发不取租约**：[`fire_routine`] 是裸执行（CLI `routine fire` 走它）
//!   ⇒ 人为在 daemon 跑的同时手动 fire，仍可能与 daemon 重复执行同一轮。
//! - **过期接管本身允许重复**：租约到期后的接管会重跑这一轮（否则崩溃就把
//!   它永久锁死）⇒ 「不重复执行」的保证只在租约有效期内成立。
//! - **turn 跑完、标记未写的窗口**：完成标记与排期推进不是原子的 ⇒ 崩在两者
//!   之间时该轮可能再跑一次（记录会留在文件里：已跑完但没标完成）。
//! - **单文件无跨进程锁**：租约文件是「读-改-写」，两个 worker 同时取租约可能
//!   互相覆盖 ⇒ 同机多 worker 仍要靠 [`DaemonGuard`] 的 pidfile 挡住。

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use chrono::Utc;
use serde::{Deserialize, Serialize};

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

/// `/loop` 缺省间隔的**本仓生效值**：上游（claude-code `loop.ts`）默认 10m，
/// 但 neobot routine 有 15min 地板（模型哄不住，见 `MIN_INTERVAL_SECS`）
/// ⇒ 缺省值取地板，否则「无间隔输入」结构性失败（默认路径永远被拒）。
pub const LOOP_EFFECTIVE_DEFAULT_SECS: i64 = MIN_INTERVAL_SECS;

/// `/loop` 间隔解析（吸收 claude-code `/loop` 的三态语法，落到 nt_routine 的
/// interval 机制上 —— 不另建第二套调度）。
///
/// 三态（优先级从上到下）：
/// 1. **首位 token**：`5m /foo` ⇒ 首 token 匹配 `^\d+[smhd]$` 即间隔，其余为 prompt；
/// 2. **尾随 every 从句**：`check the deploy every 20m` ⇒ 结尾 `every <N><unit>`
///    或 `every <N> <unit-word>` 即间隔，从句从 prompt 剥除；
///    ⚠️ 负例：`check every PR` 的 `every` 后**不是时间表达** ⇒ 不产生间隔（默认）；
/// 3. **默认**：不匹配前两条 ⇒ 间隔 10m，整段输入为 prompt。
///
/// 返回 `(间隔秒, 剥除间隔语法后的 prompt)`；prompt 为空 ⇒ `None`（调用方显示用法）。
/// 秒被向上取整到分钟（cron/interval 地板 1 分钟，与上游同口径）。
pub fn parse_loop_interval(input: &str) -> Option<(i64, String)> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    // 规则 1：首位 token。
    let mut parts = trimmed.splitn(2, char::is_whitespace);
    let head = parts.next().unwrap_or("");
    let rest = parts.next().unwrap_or("").trim();
    if let Some(secs) = parse_interval_token(head) {
        return non_empty_prompt(secs, rest);
    }
    // 规则 2：尾随 `every <N><unit>` / `every <N> <unit-word>`。
    let lower = trimmed.to_lowercase();
    if let Some(prompt) = lower.strip_suffix(|c: char| c == '.' || c == '!' || c == '?') {
        let _ = prompt; // 仅用于探测结尾标点，真正剥离在下方按原文长度做。
    }
    if let Some((secs, head_len)) = trailing_every_secs(trimmed) {
        let prompt = trimmed[..head_len].trim();
        return non_empty_prompt(secs, prompt);
    }
    // 规则 3：默认。
    non_empty_prompt(LOOP_EFFECTIVE_DEFAULT_SECS, trimmed)
}

/// prompt 为空 ⇒ None（不产生间隔）。
fn non_empty_prompt(secs: i64, prompt: &str) -> Option<(i64, String)> {
    let prompt = prompt.trim();
    if prompt.is_empty() {
        return None;
    }
    Some((secs, prompt.to_owned()))
}

/// 解析单个间隔 token（`5m` / `2h` / `30s` / `1d`）；非间隔形态 ⇒ None。
/// 秒向上取整到分钟（`59s` ⇒ 60s；`1s` ⇒ 60s）。
fn parse_interval_token(token: &str) -> Option<i64> {
    let lower = token.to_ascii_lowercase();
    let (num, unit) = lower.split_at(lower.len().saturating_sub(1));
    if num.is_empty() || !num.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let n: i64 = num.parse().ok()?;
    let secs = match unit {
        "s" => ceil_div(n, 60) * 60,
        "m" => n * 60,
        "h" => n * 3600,
        "d" => n * 86400,
        _ => return None,
    };
    Some(secs.max(60))
}

/// 尾随 every 从句：返回 `(间隔秒, 从句起点在原串中的字节偏移)`。
/// 从句形态 `every <N><unit>` 或 `every <N> <unit-word>`；`every` 后非时间 ⇒ None。
fn trailing_every_secs(text: &str) -> Option<(i64, usize)> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let pos = words.iter().rposition(|w| w.eq_ignore_ascii_case("every"))?;
    // `every` 后至少要有 1 个词，且不能是最后一个词（否则没有宾语）。
    if pos + 1 >= words.len() {
        return None;
    }
    let after = words[pos + 1].trim_end_matches(['.', '!', '?']);
    // `every <N><unit>`（粘着形态）。
    if let Some(secs) = parse_interval_token(after) {
        let head_len = leading_byte_len(text, pos);
        return Some((secs, head_len));
    }
    // `every <N> <unit-word>`（分写形态：5 minutes / 2 hours）。
    if pos + 2 < words.len() && after.chars().all(|c| c.is_ascii_digit()) {
        let unit_word = words[pos + 2].trim_end_matches(['.', '!', '?']);
        if let Some(secs) = parse_unit_word(after, unit_word) {
            let head_len = leading_byte_len(text, pos);
            return Some((secs, head_len));
        }
    }
    None
}

/// 分写单位词（`minutes` / `minute` / `hours` / `hour` / `days` / `day` / `secs`）。
fn parse_unit_word(num: &str, unit: &str) -> Option<i64> {
    let n: i64 = num.parse().ok()?;
    let lower = unit.to_ascii_lowercase();
    let secs = match lower.as_str() {
        "s" | "sec" | "secs" | "second" | "seconds" => ceil_div(n, 60) * 60,
        "m" | "min" | "mins" | "minute" | "minutes" => n * 60,
        "h" | "hr" | "hrs" | "hour" | "hours" => n * 3600,
        "d" | "day" | "days" => n * 86400,
        _ => return None,
    };
    Some(secs.max(60))
}

/// 前 `pos` 个词的原文字节长度（用于从原串剥离尾随从句）。
fn leading_byte_len(text: &str, pos: usize) -> usize {
    let mut count = 0usize;
    for (i, w) in text.split_whitespace().enumerate() {
        if i >= pos {
            break;
        }
        let idx = text[count..].find(w).map(|o| count + o).unwrap_or(count);
        count = idx + w.len();
    }
    count
}

/// 向上取整除法。
fn ceil_div(a: i64, b: i64) -> i64 {
    (a + b - 1) / b
}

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
///
/// **这是裸执行**（不取租约）：后台 worker 走 [`fire_routine_leased`] /
/// [`sweep_routines`]（那两条带租约）。手动单发（CLI `routine fire`）刻意保持
/// 裸执行 —— 人明确要现在跑一次，不该被「上一轮已完成」的记录挡住；代价是它与
/// daemon 并发时仍可能重复执行（已知缺口，见模块文档末段）。
pub fn fire_routine(
    store: &NeobotStore,
    config: &NeobotConfig,
    engine: &dyn EngineAdapter,
    name: &str,
    now_epoch: i64,
) -> Result<(TurnStatus, bool), NtBotError> {
    let routine = load_routine(store, name)?;
    let status = run_routine_turn(store, config, engine, &routine)?;
    let disabled = record_routine_result(store, &routine.name, now_epoch, status)?;
    Ok((status, disabled))
}

/// 取例行（不存在 / 已禁用 ⇒ Err；错误文案与旧实现逐字一致）。
fn load_routine(store: &NeobotStore, name: &str) -> Result<Routine, NtBotError> {
    let routine = store
        .list_routines()?
        .into_iter()
        .find(|r| r.name == name)
        .ok_or_else(|| NtBotError::Store(format!("no such routine '{name}'")))?;
    if routine.disabled != 0 {
        return Err(NtBotError::Store(format!("routine '{name}' is switched off")));
    }
    Ok(routine)
}

/// 跑一轮本地 turn（帧包装 → 会话 → turn），**不**落结果。
///
/// 落结果的时机由调用方决定（租约版要先写完成标记再推排期，见
/// [`fire_routine_leased`]）。
fn run_routine_turn(
    store: &NeobotStore,
    config: &NeobotConfig,
    engine: &dyn EngineAdapter,
    routine: &Routine,
) -> Result<TurnStatus, NtBotError> {
    let framed = frame_firing(&routine.instruction);
    let title = format!("routine: {}", routine.name);
    // 例行归属稳定会话（同名 routine 共用 `routine:<name>` 群组，不刷屏）。
    let convo_title = format!("routine:{}", routine.name);
    let convo_id = match store
        .list_conversations()?
        .into_iter()
        .find(|c| c.title == convo_title)
    {
        Some(c) => c.id,
        None => store.create_conversation("group", &convo_title, &[])?,
    };
    // ── Session Core 执行面接线（opencode 吸收）─────────────────────────
    //
    // 例行是**真正带 store 的生产路径**，也是「写前 claim」最需要的场合：
    // 一次例行会写 conversation / task / steps / audit，崩溃时最难归因的正是
    // 「它到底开始没开始」。
    //
    // ⚠️ **实际接了两项，不是三项**（R-GRAN：不许把「声明了」写成「接通了」）：
    //   ① **claim**（本处接）—— 在任何业务写之前落 audit；
    //   ② **inbox 准入**（本处接）—— 走规则侧唯一键，同槽位不重复入队；
    //   ③ **每步一次引擎调用** —— 本路径**不**调 `SessionCore::next_engine_step`：
    //      例行走 `run_local_turn_as` 的多跳 agent loop，步记账已由该循环
    //      写进 `steps` 表（实测 `routine fire` 后 `steps` 有 `reply` 行，
    //      `audit` 里 `session-step` 为 0）。再调 `next_engine_step` 会**多跑
    //      一次引擎**（重复计费 + 双份回复），故刻意不接。
    //      `next_engine_step` 服务于「neocode session core 直驱」入口，
    //      不是本函数。⇒ 三项在不同入口各有落点，不是「全接在这里」。
    //
    // 失败语义：claim/inbox 是**前置门**，失败即整轮失败（不带着没落盘的
    // claim 去写业务数据）；但**不吞错**——原样 `?` 传播，调用方按例行失败计数。
    let core = crate::nt_neocode_session_core::SessionCore::new(store);
    let session_key = format!("routine:{}", routine.name);
    core.claim_before_write(&session_key)?;
    // inbox 键 = 本轮排期槽位（与租约版 `fire_routine_leased` 用同一个
    // `routine.next_run_at`，见本文件「let task = routine_slot_id(...)」处）。
    // 用槽位而非裸时间戳：同一槽位重试被唯一键挡住，不同槽位才准新入队。
    let inbox_id = routine_slot_id(&routine.name, routine.next_run_at);
    core.inbox_put(&session_key, &inbox_id, &framed)?;
    crate::nt_agent::run_local_turn_as(
        store,
        config,
        engine,
        crate::nt_policy::Actor::Routine,
        &routine_actor(&routine.name),
        &title,
        &framed,
        Some(&convo_id),
    )
}

/// 落一次 firing 结果：成功清零失败数 / 失败 +1（疲劳律），并推排期。
/// 返回「这次是否因此被禁用」。
fn record_routine_result(
    store: &NeobotStore,
    name: &str,
    now_epoch: i64,
    status: TurnStatus,
) -> Result<bool, NtBotError> {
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
    Ok(after.disabled != 0)
}

/// sweep 一次：取出到期例行逐个 fire，返回 `(fired, disabled_now)` 明细。
/// engine 失败（spawn 不起等）记一次失败，不中断后续例行。
///
/// **租约**：走 [`fire_routine_leased`] ⇒ 崩溃残留的租约会挡住同一轮重跑
/// （不重复执行），被跳过的例行**不进**返回表（它这一轮没执行，也不记失败）。
/// **调用方义务**：本函数会跑到 `execute_tool`，但不装载插件 ⇒ 调用方
/// 必须先 `nt_plugins::init_and_audit(&cfg.data_dir)`。装载契约见
/// [`crate::nt_agent::run_local_turn_cancellable`] 文档（含「不要逐轮装载」的理由）。
pub fn sweep_routines(
    store: &NeobotStore,
    config: &NeobotConfig,
    engine: &dyn EngineAdapter,
    now_epoch: i64,
) -> Result<Vec<(String, TurnStatus, bool)>, NtBotError> {
    let mut out = Vec::new();
    let holder = default_lease_holder();
    for routine in store.due_routines(now_epoch)? {
        match fire_routine_leased(store, config, engine, &routine.name, now_epoch, &holder) {
            Ok(RoutineFireOutcome::Ran { status, disabled }) => {
                out.push((routine.name, status, disabled));
            }
            Ok(RoutineFireOutcome::Skipped { reason }) => {
                // 跳过 = 这一轮**没执行**（别人在跑 / 已完成 / 记录读不出来）
                // ⇒ 不记失败、不进结果表（否则会把「没跑」误报成「跑挂了」）。
                log::info!("routine '{}' skipped this round: {reason:?}", routine.name);
            }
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
//
// 补 `NEOBOT-RUNTIME-ARCH` §3 的 Routines 真缺口：原先 `sweep_routines` **只由
// CLI 手动触发**（`cmd_routine_sweep`），没有常驻执行面 ⇒ 到期例行在没人手点时
// 永远不跑。
//
// 监督模式取自 DSH `src-tauri/src/service/scheduler/mod.rs`（MIT，已读原文）并熔炼：
// - **自有实例守卫**（DSH `has_owned_process`）：pidfile 锁，防两个 daemon 重复 fire。
// - **有界兜底轮询**（DSH 5s interval → 我方按 routines 地板取更长）：无 cron 依赖。
// - **健康对账**（DSH「丢进程即回退 Stopped」）：引擎起不来要**说出来**并连续计数，
//   不是静默空转。
//
// 决策：本仓**不引入 cron 表达式**（无 cron 依赖，`interval_secs` 足够，与既有
// 「不取 cron」同律）；单机单 owner，不做多租户。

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
    /// 本 tick 是否跑了一次记忆整理（auto-dream；过门且成功）。
    pub dreamed: bool,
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
/// 不复用 DSH 的 `has_owned_process`（那是宿主进程树探测），我方只需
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
/// **为什么不做成「带方法的守护循环对象」**：`check_tool_entrypoints.py` 的调用边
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
    // auto-dream：每 tick 顺带评估一次记忆整理门控（2026-10-25 接线）。
    //
    // 为什么放 tick 里而不是独立 loop：门控是**纯函数**（`nt_memory_dream::decide`），
    // 未过门时零成本（读 config + stat 锁文件）；过门才抢整理锁跑 fork。整理失败
    // **不杀 daemon**（与例行间隔离同口径），只记 warn 并计入健康对账。
    let dcfg = crate::nt_memory_dream::load_dream_config(&config.data_dir);
    let dream_ok = match crate::nt_memory_dream::run_consolidation(
        &dcfg,
        &config.data_dir,
        engine,
        now,
        store,
        config,
        false,
    ) {
        Ok(crate::nt_memory_dream::DreamOutcome::Consolidated { .. }) => true,
        // 未过门 = 正常，不算失败（否则恒 Skip 的机器会被判降级）。
        Ok(crate::nt_memory_dream::DreamOutcome::Skipped(_)) => true,
        Err(err) => {
            log::warn!("routine daemon dream tick error: {err}");
            false
        }
    };
    // 健康对账：只有「本轮真有到期例行且全部 Done」才算健康 ⇒ 清零。
    // 空闲轮（due=0）**不清零** —— 否则「没到期」会把引擎故障永久掩盖成 Ok
    //   （实测踩过：首轮失败后 next_run_at 已推进，后续轮恒空闲 ⇒ fails 恒 0）。
    // 失败轮必增：engine 起不来要被说出来，不是静默空转。
    let all_ok = fired
        .iter()
        .all(|(_, status, _)| *status == TurnStatus::Done);
    // dream 失败单独计数（不与例行健康混：恒 Skip 的机器不该被判降级）。
    let tick_ok = all_ok && dream_ok;
    if due > 0 || !dream_ok {
        state.fails = if tick_ok { 0 } else { state.fails + 1 };
    }
    Ok(DaemonTick {
        fired: names,
        due,
        dreamed: dream_ok,
    })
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

/// 常驻循环入口（自由函数）：取得守卫 → 反复 tick → 超过失败上限退出。
///
/// **调用方义务**：本函数会跑到 `sweep_routines` → `execute_tool`，但不装载插件
/// ⇒ 调用方必须先 `nt_plugins::init_and_audit(&cfg.data_dir)`（或 CLI 的
/// `load_plugins_reporting_gaps`）。理由同 `sweep_routines` 的装载契约文档。
/// 返回前必释放守卫（Drop 亦兜底）。返回值为已跑轮数（只在降级时返回）。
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

// ── 租约式可恢复（2026-10-21）────────────────────────────────────────────
//
// 缺口（TODO 条目 `neobot-background-lease-recovery`）：后台例行没有「租约式
// 可恢复」—— worker 中途崩溃后重跑，**同一轮可能被执行两遍**。
// 根因：例行排期（`next_run_at`）只在 `record_routine_run` 里推进，而那一步在
// turn **之后** ⇒ 崩在 turn 与 record 之间时排期没动，重跑必然重做这一轮。
//
// 这里补两件东西（OpenMuse「SQL 租约 + 中断标记」的单机文件版）：
// - **租约**（`<data_dir>/routine-lease.json`）：这一轮归谁跑、跑到什么时候为止。
//   租约**有到期语义** ⇒ worker 崩了不会把这一轮永久锁死（到期后可接管）。
// - **执行记录**（同一文件里的完成标记）：这一轮**确认跑完** ⇒ 绝不重跑。
//
// 两条纪律：
// - **时间一律从参数进**（`now`），判定函数是**纯函数** ⇒ 可单测，不依赖墙上时钟。
// - **保守方向**：记录读不出来（文件损坏）⇒ 这一轮**不跑**（宁可停一轮，
//   也不重复执行）；反过来「读不出来就当没有租约」正是重复执行的来源。

/// 租约文件名（放在 data_dir 下，与 daemon pidfile 同级）。
pub const ROUTINE_LEASE_FILE: &str = "routine-lease.json";

/// 租约窗口秒（30min）。
///
/// 取 30min 的理由：turn 可能跑很久（模型调用 + 工具），窗口太短会**中途**
/// 过期被别人接管 ⇒ 反而制造重复执行。代价：崩溃后最多 30min 内不重跑
/// （到期即可接管 ⇒ 不会永久锁死）。
pub const ROUTINE_LEASE_SECS: i64 = 30 * 60;

/// 租约文件格式版本（改结构时 +1；缺字段按默认读，兼容旧文件）。
pub const ROUTINE_LEASE_VERSION: u32 = 1;

/// 一个任务槽位的租约 + 执行记录（一条 = 一个槽位）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutineLeaseEntry {
    /// 任务标识（槽位 id）：`routine:<name>#<slot_epoch>`。
    #[serde(default)]
    pub task: String,
    /// 租约持有者（`pid:<n>` 或调用方给的 id）；释放后为空。
    #[serde(default)]
    pub holder: Option<String>,
    /// 租约到期时间（epoch 秒）。
    #[serde(default)]
    pub expires_at: i64,
    /// 本次尝试开始时间（epoch 秒）。
    #[serde(default)]
    pub started_at: i64,
    /// 该槽位累计尝试次数（每次取租约 +1；接管算一次新尝试）。
    #[serde(default)]
    pub attempts: i64,
    /// 完成标记（epoch 秒）：有值 = 这一轮**确认跑完** ⇒ 不再重跑。
    #[serde(default)]
    pub completed_at: Option<i64>,
    /// 完成那次是否成功（`completed_at` 为空时无意义）。
    #[serde(default)]
    pub ok: Option<bool>,
    /// 完成那次的错误说明（成功时为空）。
    #[serde(default)]
    pub error: Option<String>,
}

/// 租约文件（一文件多任务；`entries` 按任务 id 索引）。
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RoutineLeaseFile {
    /// 格式版本。
    #[serde(default)]
    pub version: u32,
    /// 任务 id → 租约 / 执行记录。
    #[serde(default)]
    pub entries: BTreeMap<String, RoutineLeaseEntry>,
}

/// 租约判定（纯函数 [`lease_decision`] 的产物）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LeaseDecision {
    /// 没有记录 ⇒ 可以取租约并执行。
    Fresh,
    /// 已有完成标记 ⇒ 这一轮**不重复执行**。
    Completed,
    /// 租约仍有效（别人在跑，或上次崩溃但租约还没到期）⇒ 现在不执行。
    Held,
    /// 租约已到期 ⇒ 可以**接管**重跑（不会永久锁死）。
    Expired,
}

/// 租约是否已到期（**纯函数**：时间从参数进，不取墙上时钟）。
///
/// 边界语义：有效期是 `[started_at, expires_at)` ⇒ `now == expires_at`
/// 判为**已到期**（到期那一刻起租约不再有效）。
pub fn lease_expired(expires_at: i64, now: i64) -> bool {
    now >= expires_at
}

/// 对已有记录做判定（**纯函数**：时间从参数进，不取墙上时钟）。
///
/// 判定顺序（先到先判）：
/// 1. 有完成标记 ⇒ `Completed`（这一轮跑过了 ⇒ 不重复执行）；
/// 2. 租约已到期 ⇒ `Expired`（可接管重跑）；
/// 3. 其余 ⇒ `Held`（现在不执行）。
pub fn lease_decision(entry: Option<&RoutineLeaseEntry>, now: i64) -> LeaseDecision {
    match entry {
        None => LeaseDecision::Fresh,
        Some(entry) => {
            if entry.completed_at.is_some() {
                LeaseDecision::Completed
            } else if lease_expired(entry.expires_at, now) {
                LeaseDecision::Expired
            } else {
                LeaseDecision::Held
            }
        }
    }
}

/// 任务槽位 id：`<name>#<slot_epoch>`（`slot_epoch` = 这一轮的排期时刻）。
///
/// 用「例行名 + 该轮排期时刻」当身份：排期每轮推进 ⇒ 下一轮是新槽位（正常
/// 重复执行），而同一轮的重跑是同一槽位（⇒ 被完成标记/租约挡住）。
pub fn routine_slot_id(name: &str, slot_epoch: i64) -> String {
    format!("routine:{name}#{slot_epoch}")
}

/// 租约文件路径（`<data_dir>/routine-lease.json`）。
pub fn routine_lease_path(data_dir: &Path) -> PathBuf {
    data_dir.join(ROUTINE_LEASE_FILE)
}

/// 默认租约持有者标识（同机多 worker 靠它区分）。
pub fn default_lease_holder() -> String {
    format!("pid:{}", std::process::id())
}

/// 读租约文件。
///
/// 文件不存在 ⇒ 空文件（首次运行）。文件损坏 ⇒ `Err`（**不**当成空）：
/// 记录读不出来时若当「没有租约」，下一次就会重复执行 —— 保守方向是停一轮。
pub fn read_lease_file(path: &Path) -> Result<RoutineLeaseFile, NtBotError> {
    let raw = match std::fs::read_to_string(path) {
        Ok(raw) => raw,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(empty_lease_file()),
        Err(err) => return Err(NtBotError::Io(format!("read lease file: {err}"))),
    };
    if raw.trim().is_empty() {
        return Ok(empty_lease_file());
    }
    let mut file: RoutineLeaseFile = serde_json::from_str(&raw)
        .map_err(|err| NtBotError::Codec(format!("lease file parse: {err}")))?;
    if file.version == 0 {
        file.version = ROUTINE_LEASE_VERSION;
    }
    Ok(file)
}

/// 写租约文件（**原子**：先写同目录临时文件再 rename）。
///
/// 原子写是为了让「worker 崩在写文件中间」不会留下半截 JSON —— 半截 JSON
/// 读出来是损坏，而损坏 ⇒ 保守跳过（可用性受损，但不会重复执行）。
pub fn write_lease_file(path: &Path, file: &RoutineLeaseFile) -> Result<(), NtBotError> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            std::fs::create_dir_all(parent)?;
        }
    }
    let body = serde_json::to_string_pretty(file)?;
    let mut tmp_name = path.as_os_str().to_os_string();
    tmp_name.push(".tmp");
    let tmp = PathBuf::from(tmp_name);
    std::fs::write(&tmp, body.as_bytes())?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

/// 空租约文件（首次运行时的内容）。
fn empty_lease_file() -> RoutineLeaseFile {
    RoutineLeaseFile {
        version: ROUTINE_LEASE_VERSION,
        entries: BTreeMap::new(),
    }
}

/// 取租约（写盘）。
///
/// 判定 `Fresh` / `Expired` ⇒ 记一次尝试（`attempts+1`、写持有者与到期时间）
/// 并落盘，返回该判定。
/// 判定 `Held` / `Completed` ⇒ **不动文件**，返回该判定（调用方据此跳过）。
pub fn lease_acquire(
    path: &Path,
    task: &str,
    holder: &str,
    now: i64,
    ttl_secs: i64,
) -> Result<LeaseDecision, NtBotError> {
    let mut file = read_lease_file(path)?;
    let decision = lease_decision(file.entries.get(task), now);
    match decision {
        LeaseDecision::Held | LeaseDecision::Completed => return Ok(decision),
        LeaseDecision::Fresh | LeaseDecision::Expired => {}
    }
    let ttl = ttl_secs.max(1);
    let entry = file
        .entries
        .entry(task.to_owned())
        .or_insert_with(|| RoutineLeaseEntry {
            task: task.to_owned(),
            holder: None,
            expires_at: 0,
            started_at: now,
            attempts: 0,
            completed_at: None,
            ok: None,
            error: None,
        });
    entry.task = task.to_owned();
    entry.holder = Some(holder.to_owned());
    entry.expires_at = now.saturating_add(ttl);
    entry.started_at = now;
    entry.attempts = entry.attempts.saturating_add(1);
    // 接管 = 新的一次尝试 ⇒ 旧的完成标记不该留着（否则「接管重跑」会被读成
    // 「已完成」）。判定里 `Completed` 优先，正常路径这里本来就是空的。
    entry.completed_at = None;
    entry.ok = None;
    entry.error = None;
    prune_lease_entries(&mut file);
    write_lease_file(path, &file)?;
    Ok(decision)
}

/// 写完成标记 + 释放租约（写盘）。
///
/// 释放的是「持有权」，**不是**「记录」：完成标记留在文件里 ⇒ 这一轮之后任何
/// 重跑都能看到「已跑完」⇒ 不重复执行。
pub fn lease_complete(
    path: &Path,
    task: &str,
    now: i64,
    ok: bool,
    error: Option<&str>,
) -> Result<(), NtBotError> {
    let mut file = read_lease_file(path)?;
    let entry = file
        .entries
        .entry(task.to_owned())
        .or_insert_with(|| RoutineLeaseEntry {
            task: task.to_owned(),
            holder: None,
            expires_at: 0,
            started_at: now,
            attempts: 0,
            completed_at: None,
            ok: None,
            error: None,
        });
    entry.task = task.to_owned();
    entry.completed_at = Some(now);
    entry.ok = Some(ok);
    entry.error = error.map(str::to_owned);
    // 释放：持有者清空 + 租约立即到期（不再挡住别人）。
    entry.holder = None;
    entry.expires_at = now;
    prune_lease_entries(&mut file);
    write_lease_file(path, &file)?;
    Ok(())
}

/// 释放租约但**不**写完成标记（这次尝试没跑成 ⇒ 下一轮可以接管重跑）。
pub fn lease_release(path: &Path, task: &str, now: i64) -> Result<(), NtBotError> {
    let mut file = read_lease_file(path)?;
    let Some(entry) = file.entries.get_mut(task) else {
        return Ok(());
    };
    entry.holder = None;
    entry.expires_at = now;
    prune_lease_entries(&mut file);
    write_lease_file(path, &file)?;
    Ok(())
}

/// 读一条记录（没有 ⇒ None）。
fn read_lease_entry(path: &Path, task: &str) -> Result<Option<RoutineLeaseEntry>, NtBotError> {
    Ok(read_lease_file(path)?.entries.get(task).cloned())
}

/// 任务 id 里的例行名（`routine:<name>#<epoch>` ⇒ `<name>`；不是本格式 ⇒ None）。
fn routine_name_of_task(task: &str) -> Option<&str> {
    let rest = task.strip_prefix("routine:")?;
    let (name, _epoch) = rest.rsplit_once('#')?;
    Some(name)
}

/// 任务 id 里的槽位时刻（解析失败 ⇒ None）。
fn slot_epoch_of_task(task: &str) -> Option<i64> {
    let rest = task.strip_prefix("routine:")?;
    let (_name, epoch) = rest.rsplit_once('#')?;
    epoch.parse::<i64>().ok()
}

/// 修剪记录：每个例行只留**最新**那一槽。
///
/// 为什么只留最新：例行每轮推进排期 ⇒ 旧槽位不会再被问到；而旧槽位一定**跑完
/// 过**（排期只在 `record_routine_run` 里推进，那步在完成标记之后）⇒ 丢掉它不会
/// 丢「这一轮跑过」的证据。不修剪则文件随例行频率无限增长。
fn prune_lease_entries(file: &mut RoutineLeaseFile) {
    let mut newest: BTreeMap<String, i64> = BTreeMap::new();
    for task in file.entries.keys() {
        let (Some(name), Some(epoch)) = (routine_name_of_task(task), slot_epoch_of_task(task)) else {
            continue;
        };
        let best = newest.entry(name.to_owned()).or_insert(epoch);
        if epoch > *best {
            *best = epoch;
        }
    }
    file.entries.retain(|task, _| {
        match (routine_name_of_task(task), slot_epoch_of_task(task)) {
            (Some(name), Some(epoch)) => newest
                .get(name)
                .map(|best| *best == epoch)
                .unwrap_or(false),
            _ => false,
        }
    });
}

/// 一次 firing 的结果（租约口径）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoutineFireOutcome {
    /// 真跑了（这一轮的 turn 状态 + 是否因此被禁用）。
    Ran {
        /// turn 结束状态。
        status: TurnStatus,
        /// 是否因这次结果被禁用（疲劳律）。
        disabled: bool,
    },
    /// 没跑（跳过）：带原因。
    Skipped {
        /// 跳过原因。
        reason: RoutineSkipReason,
    },
}

/// 跳过原因（**不是失败**：这一轮没有执行）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RoutineSkipReason {
    /// 租约仍有效（别的 worker 在跑，或上次崩溃但租约还没到期）。
    LeaseHeld,
    /// 这一轮已完成过（不重复执行）。
    AlreadyCompleted,
    /// 租约记录读不出来（文件损坏等）⇒ 保守跳过（不重复执行优先）。
    LeaseUnreadable,
}

/// 租约口径的一次 firing（后台 worker 走这条）。
///
/// 与 [`fire_routine`] 的差别：
/// - 先取租约：判定「别人在跑」或「这一轮已完成」⇒ **不执行**，给出原因；
/// - 执行完**先写完成标记**、**后推排期**：崩在两者之间时，重跑看到
///   「已完成」⇒ 不重复执行（且会把排期推前，不卡死）。
pub fn fire_routine_leased(
    store: &NeobotStore,
    config: &NeobotConfig,
    engine: &dyn EngineAdapter,
    name: &str,
    now_epoch: i64,
    holder: &str,
) -> Result<RoutineFireOutcome, NtBotError> {
    let routine = load_routine(store, name)?;
    let task = routine_slot_id(&routine.name, routine.next_run_at);
    let path = routine_lease_path(&config.data_dir);
    let decision = match lease_acquire(&path, &task, holder, now_epoch, ROUTINE_LEASE_SECS) {
        Ok(decision) => decision,
        Err(err) => {
            // 记录读不出来 ⇒ 保守不执行（重复执行比停一轮更糟）。
            log::error!("routine lease unreadable for '{name}': {err}; skipping this round");
            return Ok(RoutineFireOutcome::Skipped {
                reason: RoutineSkipReason::LeaseUnreadable,
            });
        }
    };
    match decision {
        LeaseDecision::Held => {
            return Ok(RoutineFireOutcome::Skipped {
                reason: RoutineSkipReason::LeaseHeld,
            });
        }
        LeaseDecision::Completed => {
            // 这一轮确认跑完过 ⇒ 不重复执行。但排期要推前：否则这一轮永远占着
            // 「到期」位，例行再也不跑。落库口径与当初那次一致（成功清零失败数 /
            // 失败 +1），免得疲劳律被绕过。
            let entry = read_lease_entry(&path, &task)?;
            let ok = entry.as_ref().and_then(|e| e.ok).unwrap_or(false);
            let error = entry.as_ref().and_then(|e| e.error.clone());
            store.record_routine_run(&routine.name, now_epoch, ok, error.as_deref())?;
            return Ok(RoutineFireOutcome::Skipped {
                reason: RoutineSkipReason::AlreadyCompleted,
            });
        }
        LeaseDecision::Fresh | LeaseDecision::Expired => {}
    }
    let status = match run_routine_turn(store, config, engine, &routine) {
        Ok(status) => status,
        Err(err) => {
            // 没跑成 ⇒ 释放租约（不写完成标记）⇒ 下一轮可以接管重跑。
            let _ = lease_release(&path, &task, now_epoch);
            return Err(err);
        }
    };
    let ok = status == TurnStatus::Done;
    let error = if ok {
        None
    } else {
        Some(format!("turn ended as {}", status.as_str()))
    };
    // 完成标记**先写**、排期**后推**：崩在两者之间时，重跑看到「已完成」
    // ⇒ 不重复执行（见上面的 Completed 分支：排期会被推前，不卡死）。
    lease_complete(&path, &task, now_epoch, ok, error.as_deref())?;
    let disabled = record_routine_result(store, &routine.name, now_epoch, status)?;
    Ok(RoutineFireOutcome::Ran { status, disabled })
}

#[cfg(test)]
mod tests {
    use super::{
        effective_poll_secs, fire_routine_leased, frame_firing, lease_acquire, lease_complete,
        lease_decision, lease_expired, read_firing, read_lease_file, routine_daemon_health,
        routine_daemon_tick, routine_lease_path, routine_slot_id, sweep_routines, DaemonGuard,
        DaemonHealth, DaemonState, LeaseDecision, RoutineFireOutcome, RoutineLeaseEntry,
        RoutineSkipReason, DAEMON_FAIL_LIMIT, DAEMON_MIN_POLL_SECS, ROUTINE_LEASE_SECS,
    };
    use super::{parse_loop_interval, LOOP_EFFECTIVE_DEFAULT_SECS};
    use crate::nt_error::NtBotError;
    use crate::nt_types::TurnStatus;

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

    /// `/loop` 三态解析（吸收 claude-code loop.ts 的优先级规则）。
    #[test]
    fn loop_interval_three_rules_and_negative_case() {
        // 规则 1：首位 token。
        assert_eq!(parse_loop_interval("5m /babysit-prs"), Some((300, "/babysit-prs".to_owned())));
        assert_eq!(parse_loop_interval("2h check deploy"), Some((7200, "check deploy".to_owned())));
        assert_eq!(parse_loop_interval("1d standup"), Some((86400, "standup".to_owned())));
        // 规则 2：尾随 every 从句。
        assert_eq!(
            parse_loop_interval("check the deploy every 20m"),
            Some((1200, "check the deploy".to_owned()))
        );
        assert_eq!(
            parse_loop_interval("run tests every 5 minutes"),
            Some((300, "run tests".to_owned()))
        );
        // ⚠️ 负例：`every` 后非时间表达 ⇒ 不产生间隔（默认 10m）。
        assert_eq!(
            parse_loop_interval("check every PR"),
            Some((LOOP_EFFECTIVE_DEFAULT_SECS, "check every PR".to_owned()))
        );
        // 规则 3：默认。
        assert_eq!(
            parse_loop_interval("check the deploy"),
            Some((LOOP_EFFECTIVE_DEFAULT_SECS, "check the deploy".to_owned()))
        );
        // 秒向上取整到分钟。
        assert_eq!(parse_loop_interval("59s do it"), Some((60, "do it".to_owned())));
        // 空 prompt ⇒ None（调用方显示用法）。
        assert_eq!(parse_loop_interval("5m"), None);
        assert_eq!(parse_loop_interval(""), None);
        assert_eq!(parse_loop_interval("   "), None);
    }

    /// 首位 token 非间隔 ⇒ 整段当 prompt（不把 `abc` 当间隔）。
    #[test]
    fn loop_interval_non_interval_head_is_prompt() {
        assert_eq!(
            parse_loop_interval("abc do something"),
            Some((LOOP_EFFECTIVE_DEFAULT_SECS, "abc do something".to_owned()))
        );
    }

    fn cfg_and_store() -> (crate::nt_config::NeobotConfig, crate::nt_store::NeobotStore) {
        let dir = crate::nt_testutil::temp_dir("routine-daemon-test");
        let _ = std::fs::remove_dir_all(&dir);
        cfg_and_store_in(dir)
    }

    /// 在给定目录上造夹具（`data_dir` / `workspace_dir` 都在该目录下）。
    fn cfg_and_store_in(
        dir: std::path::PathBuf,
    ) -> (crate::nt_config::NeobotConfig, crate::nt_store::NeobotStore) {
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
        (config, store)
    }

    /// 租约组用例专用夹具：**每个用例一个独立目录**（进程内原子计数器唯一化）。
    ///
    /// 为什么不直接用 `cfg_and_store()`：它靠 `nt_testutil::temp_dir` 的
    /// 「进程号 + 纳秒」唯一化，而实测本机时钟粒度下并行线程会拿到**同一个
    /// 纳秒** ⇒ 两个用例共用一个 `data_dir` ⇒ 租约文件互相污染（实测：一个
    /// 用例写下的 `{ not json` 让另一条用例读到解析错误；一个用例的活租约让
    /// 另一条用例判定成「别人在跑」）。⇒ 目录名里加原子计数器，进程内必不重复。
    fn lease_fixture(
        tag: &str,
    ) -> (crate::nt_config::NeobotConfig, crate::nt_store::NeobotStore) {
        static SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let seq = SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let dir = std::env::temp_dir().join(format!(
            "neobot-routine-lease-test-{}-{seq}-{tag}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        cfg_and_store_in(dir)
    }

    /// **回归钉子：陈旧 pidfile 必须可抢占**。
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

    /// **回归钉子**：空闲轮（due=0）**不得**清零失败计数。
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
    // 第 2 轮：例行已推进 next_run_at ⇒ 空闲；空闲不得把 fails 清零
    let t2 = routine_daemon_tick(&store, &config, &FailingEngine, &mut state, 5000).expect("tick");
    assert_eq!(t2.due, 0, "second tick should be idle");
    assert_eq!(state.fails, 1, "idle tick must not clear the failure count");
    assert_eq!(routine_daemon_health(&state), DaemonHealth::Ok, "1 < limit ⇒ still Ok");
    let _ = std::fs::remove_dir_all(&config.data_dir);
}

/// 变异钉子：把健康对账的 `all_ok` 恒置 true（去掉降级）⇒ 本测试必须红。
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
            // 若不重置，首轮失败后 next_run_at 已推进，后续轮恒空闲 ⇒ fails 恒 0。
            store.remove_routine("boom").expect("remove");
            store
                .register_routine("boom", 900, "x", "alice", 0)
                .expect("re-register");
            let _ = routine_daemon_tick(&store, &config, &FailingEngine, &mut state, 5000);
        }
        assert_eq!(routine_daemon_health(&state), DaemonHealth::Degraded);
        let _ = std::fs::remove_dir_all(&config.data_dir);
    }

    /// 变异钉子：把 `fails >= DAEMON_FAIL_LIMIT` 改成 `false`（永不降级）⇒ 红。
    #[test]
    fn health_degrades_exactly_at_limit() {
        let state = DaemonState {
            fails: DAEMON_FAIL_LIMIT - 1,
        };
        assert_eq!(routine_daemon_health(&state), DaemonHealth::Ok);
        let state = DaemonState { fails: DAEMON_FAIL_LIMIT };
        assert_eq!(routine_daemon_health(&state), DaemonHealth::Degraded);
    }

    // ── 租约式可恢复（2026-10-21）────────────────────────────────────────
    //
    // 验收判据：worker 中途崩溃后重跑 ⇒ 同一轮**不重复执行**（有执行记录可核）。
    // 下面 5 条语义各有钉子，外加「租约记录损坏 ⇒ 保守跳过」这条安全向。

    /// 计数引擎：数「真跑了几轮」（租约语义唯一可信的可观测面 —— 库里的
    /// `last_run_at` 推不动「跑没跑」这件事）。
    struct CountingEngine {
        calls: std::sync::Arc<std::sync::atomic::AtomicUsize>,
    }

    impl CountingEngine {
        fn new() -> Self {
            Self {
                calls: std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0)),
            }
        }

        fn calls(&self) -> usize {
            self.calls.load(std::sync::atomic::Ordering::SeqCst)
        }
    }

    impl crate::nt_engine::EngineAdapter for CountingEngine {
        fn engine_id(&self) -> &str {
            "counting"
        }

        fn probe(&self) -> Result<String, NtBotError> {
            Ok("counting ready".to_owned())
        }

        fn run_turn(
            &self,
            prompt: &str,
            _inbox: &[String],
        ) -> Result<crate::nt_engine::EngineTurn, NtBotError> {
            self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            Ok(crate::nt_engine::EngineTurn {
                assistant_text: format!("neobot(counting): {prompt}"),
                status: TurnStatus::Done,
                tool_calls: Vec::new(),
                usage: None,
                side_effects: Vec::new(),
            })
        }
    }

    /// 语义①：正常执行 ⇒ 写完成标记 + 释放租约。
    #[test]
    fn completed_run_writes_marker_and_releases_lease() {
        let (config, store) = lease_fixture("marker");
        store
            .register_routine("daily", 900, "check inbox", "alice", 1000)
            .expect("register");
        let engine = CountingEngine::new();
        let out = fire_routine_leased(&store, &config, &engine, "daily", 1000, "w1").expect("fire");
        assert_eq!(
            out,
            RoutineFireOutcome::Ran {
                status: TurnStatus::Done,
                disabled: false
            }
        );
        assert_eq!(engine.calls(), 1, "正常执行只跑一轮");
        let path = routine_lease_path(&config.data_dir);
        let file = read_lease_file(&path).expect("read lease file");
        let entry = file
            .entries
            .get(&routine_slot_id("daily", 1000))
            .expect("槽位记录必须在");
        assert_eq!(entry.completed_at, Some(1000), "完成标记必须写盘");
        assert_eq!(entry.ok, Some(true), "完成标记要带成功与否");
        assert!(entry.holder.is_none(), "完成即释放租约（持有者清空）");
        assert!(
            lease_expired(entry.expires_at, 1000),
            "释放后的租约不再有效（不挡下一轮的新槽位）"
        );
        let _ = std::fs::remove_dir_all(&config.data_dir);
    }

    /// Session Core 三项在**例行生产路径**上真的落库（2026-10-27 接线）。
    ///
    /// 为什么这条必须存在：`nt_neocode_session_core` 自己的单测直接调
    /// `SessionCore`，证明不了「例行会走它」。若有人把 `run_routine_turn`
    /// 里那三行删掉，该文件的单测仍全绿 —— 正是「导出 ≠ 接入」的静默形态。
    ///
    /// 变异探针：删 `run_routine_turn` 里任一 `core.*` 调用 ⇒ 本测红。
    #[test]
    fn routine_firing_records_session_core_three_items() {
        let (config, store) = lease_fixture("session-core-wiring");
        store
            .register_routine("daily", 900, "check inbox", "alice", 1000)
            .expect("register");
        let engine = CountingEngine::new();
        let out = fire_routine_leased(&store, &config, &engine, "daily", 1000, "w1")
            .expect("fire");
        assert!(matches!(out, RoutineFireOutcome::Ran { .. }), "例行必须真的跑起来");

        let audits = store.list_audit(200).expect("list audit");
        let claims = audits
            .iter()
            .filter(|a| a.tool == crate::nt_neocode_session_core::TOOL_CLAIM)
            .count();
        let inbox = audits
            .iter()
            .filter(|a| a.tool == crate::nt_neocode_session_core::TOOL_INBOX)
            .count();
        assert_eq!(claims, 1, "① 写前 claim 必须落库（例行路径上恰好一次）");
        assert_eq!(inbox, 1, "② inbox 准入必须落库（同槽位恰好一次）");
        assert!(
            audits.iter().any(|a| a.tool == crate::nt_neocode_session_core::TOOL_CLAIM
                && a.detail.contains("routine:daily")),
            "claim 的 detail 必须带会话键，否则事后无法归因"
        );
        assert!(
            audits.iter().any(|a| a.tool == crate::nt_neocode_session_core::TOOL_INBOX
                && a.detail.contains("routine:daily#1000")),
            "inbox 键必须是排期槽位（routine:daily#1000），否则重试挡不住"
        );
        let _ = std::fs::remove_dir_all(&config.data_dir);
    }

    /// 语义②：worker 崩溃（租约没释放）后重跑 ⇒ 同一轮**不重复执行**。
    ///
    /// 崩溃现场 = 「租约已取、没写完成标记、没释放」；这里用 `lease_acquire`
    /// 直接造出这个状态（它写的正是崩溃后留在盘上的东西）。
    #[test]
    fn crashed_worker_lease_blocks_duplicate_execution() {
        let (config, store) = lease_fixture("crash");
        store
            .register_routine("daily", 900, "check inbox", "alice", 1000)
            .expect("register");
        let path = routine_lease_path(&config.data_dir);
        let task = routine_slot_id("daily", 1000);
        let decision = lease_acquire(&path, &task, "w1", 1000, ROUTINE_LEASE_SECS).expect("acquire");
        assert_eq!(decision, LeaseDecision::Fresh);
        // 崩溃现场：租约仍在（未释放），没有完成标记。
        let engine = CountingEngine::new();
        let out = fire_routine_leased(&store, &config, &engine, "daily", 1100, "w2").expect("fire");
        assert_eq!(
            out,
            RoutineFireOutcome::Skipped {
                reason: RoutineSkipReason::LeaseHeld
            }
        );
        assert_eq!(engine.calls(), 0, "崩溃后重跑不得重复执行同一轮");
        // 后台 sweep（daemon 走的路）同样被挡住。
        let fired = sweep_routines(&store, &config, &engine, 1200).expect("sweep");
        assert!(fired.is_empty(), "sweep 也不该重复执行");
        assert_eq!(engine.calls(), 0);
        let _ = std::fs::remove_dir_all(&config.data_dir);
    }

    /// 语义③：租约到期 ⇒ 允许接管重跑（不会把这一轮永久锁死）。
    #[test]
    fn expired_lease_is_taken_over() {
        let (config, store) = lease_fixture("expired");
        store
            .register_routine("daily", 900, "check inbox", "alice", 1000)
            .expect("register");
        let path = routine_lease_path(&config.data_dir);
        let task = routine_slot_id("daily", 1000);
        // w1 取租约后崩溃，租约只活 60s。
        lease_acquire(&path, &task, "w1", 1000, 60).expect("acquire");
        // 到期后 w2 接管：这一轮**允许**重跑（否则崩溃就永久锁死了）。
        let engine = CountingEngine::new();
        let out = fire_routine_leased(&store, &config, &engine, "daily", 1060, "w2").expect("fire");
        assert_eq!(
            out,
            RoutineFireOutcome::Ran {
                status: TurnStatus::Done,
                disabled: false
            }
        );
        assert_eq!(engine.calls(), 1, "到期后允许接管重跑");
        let file = read_lease_file(&path).expect("read lease file");
        let entry = file.entries.get(&task).expect("槽位记录必须在");
        assert_eq!(entry.attempts, 2, "接管算第二次尝试（可核）");
        assert_eq!(entry.completed_at, Some(1060), "接管者写自己的完成标记");
        assert!(entry.holder.is_none(), "完成后释放租约");
        let _ = std::fs::remove_dir_all(&config.data_dir);
    }

    /// 语义④：过期判定是**纯函数**，边界钉死（未过期 / 恰好到期 / 刚过期）。
    #[test]
    fn lease_expiry_boundary_is_pinned() {
        // 未过期
        assert!(!lease_expired(1000, 999));
        // 恰好到期 ⇒ 判为已到期（有效期是 [started_at, expires_at)）
        assert!(lease_expired(1000, 1000));
        // 刚过期
        assert!(lease_expired(1000, 1001));
        // 判定函数本身（不碰墙上时钟，只吃参数）
        let running = RoutineLeaseEntry {
            task: routine_slot_id("daily", 1000),
            holder: Some("w1".to_owned()),
            expires_at: 1000,
            started_at: 900,
            attempts: 1,
            completed_at: None,
            ok: None,
            error: None,
        };
        assert_eq!(lease_decision(None, 1000), LeaseDecision::Fresh);
        assert_eq!(
            lease_decision(Some(&running), 999),
            LeaseDecision::Held,
            "租约没到期 ⇒ 别人在跑"
        );
        assert_eq!(
            lease_decision(Some(&running), 1000),
            LeaseDecision::Expired,
            "恰好到期 ⇒ 可接管"
        );
        let mut done = running.clone();
        done.completed_at = Some(950);
        done.ok = Some(true);
        assert_eq!(
            lease_decision(Some(&done), 999_999),
            LeaseDecision::Completed,
            "完成标记优先于一切（含租约到期）：这一轮跑过了 ⇒ 不重复执行"
        );
    }

    /// 语义⑤（变异钉子）：这一轮已完成过 ⇒ 重跑**不执行**。
    ///
    /// 变异探针：把 `fire_routine_leased` 里的 `Completed` 分支去掉（让它照跑）
    /// ⇒ 本测试必须红（引擎会被调起来 ⇒ `calls` 不为 0）。
    #[test]
    fn completed_slot_is_not_executed_again() {
        let (config, store) = lease_fixture("completed");
        store
            .register_routine("daily", 900, "check inbox", "alice", 1000)
            .expect("register");
        let path = routine_lease_path(&config.data_dir);
        let task = routine_slot_id("daily", 1000);
        lease_acquire(&path, &task, "w1", 1000, ROUTINE_LEASE_SECS).expect("acquire");
        lease_complete(&path, &task, 1000, true, None).expect("complete");
        let engine = CountingEngine::new();
        let out = fire_routine_leased(&store, &config, &engine, "daily", 1000, "w2").expect("fire");
        assert_eq!(
            out,
            RoutineFireOutcome::Skipped {
                reason: RoutineSkipReason::AlreadyCompleted
            }
        );
        assert_eq!(engine.calls(), 0, "已完成的一轮不得重复执行");
        let _ = std::fs::remove_dir_all(&config.data_dir);
    }

    /// 语义⑥：完成标记已写、排期还没推（崩在两者之间）⇒ 不重复执行，且排期推前。
    ///
    /// 不推前的话，这一轮会永远占着「到期」位 ⇒ 例行再也不跑（可用性坑）。
    #[test]
    fn completed_slot_pushes_schedule_forward() {
        let (config, store) = lease_fixture("schedule");
        store
            .register_routine("daily", 900, "check inbox", "alice", 1000)
            .expect("register");
        let path = routine_lease_path(&config.data_dir);
        let task = routine_slot_id("daily", 1000);
        lease_acquire(&path, &task, "w1", 1000, ROUTINE_LEASE_SECS).expect("acquire");
        lease_complete(&path, &task, 1000, true, None).expect("complete");
        let engine = CountingEngine::new();
        let out = fire_routine_leased(&store, &config, &engine, "daily", 1000, "w2").expect("fire");
        assert_eq!(
            out,
            RoutineFireOutcome::Skipped {
                reason: RoutineSkipReason::AlreadyCompleted
            }
        );
        assert_eq!(engine.calls(), 0);
        let routine = store
            .list_routines()
            .expect("list")
            .into_iter()
            .find(|r| r.name == "daily")
            .expect("routine");
        assert!(
            routine.next_run_at > 1000,
            "排期必须推前（否则这一轮永远占着到期位，例行再也不跑）"
        );
        let _ = std::fs::remove_dir_all(&config.data_dir);
    }

    /// 语义⑦：后台 sweep（daemon 走的生产路）受租约保护。
    #[test]
    fn sweep_after_crash_does_not_repeat_execution() {
        let (config, store) = lease_fixture("sweep");
        store
            .register_routine("daily", 900, "check inbox", "alice", 1000)
            .expect("register");
        let path = routine_lease_path(&config.data_dir);
        let task = routine_slot_id("daily", 1000);
        lease_acquire(&path, &task, "w1", 1000, ROUTINE_LEASE_SECS).expect("acquire");
        let engine = CountingEngine::new();
        // 崩溃残留的租约没到期 ⇒ sweep 不执行。
        let fired = sweep_routines(&store, &config, &engine, 1100).expect("sweep");
        assert!(fired.is_empty(), "崩溃后 sweep 不得重复执行");
        assert_eq!(engine.calls(), 0);
        // 到期后 sweep 接管重跑（不永久锁死）。
        let fired = sweep_routines(&store, &config, &engine, 1000 + ROUTINE_LEASE_SECS)
            .expect("sweep after expiry");
        assert_eq!(fired.len(), 1, "租约到期后 sweep 接管重跑");
        assert_eq!(engine.calls(), 1);
        let _ = std::fs::remove_dir_all(&config.data_dir);
    }

    /// 语义⑧：租约记录读不出来（文件损坏）⇒ 保守跳过（宁可停一轮，不重复执行）。
    #[test]
    fn corrupt_lease_file_skips_instead_of_running() {
        let (config, store) = lease_fixture("corrupt");
        store
            .register_routine("daily", 900, "check inbox", "alice", 1000)
            .expect("register");
        std::fs::create_dir_all(&config.data_dir).expect("mkdir");
        std::fs::write(routine_lease_path(&config.data_dir), "{ not json").expect("seed corrupt");
        let engine = CountingEngine::new();
        let out = fire_routine_leased(&store, &config, &engine, "daily", 1000, "w1").expect("fire");
        assert_eq!(
            out,
            RoutineFireOutcome::Skipped {
                reason: RoutineSkipReason::LeaseUnreadable
            }
        );
        assert_eq!(engine.calls(), 0, "记录读不出来时不许执行（保守方向）");
        let _ = std::fs::remove_dir_all(&config.data_dir);
    }
}

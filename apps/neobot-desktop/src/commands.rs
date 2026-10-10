//! Tauri 命令层 —— **只做接线**。
//!
//! ⛔ 刻意从 `main.rs` 抽出来成独立模块并标 `pub`，原因很实际：
//!    命令函数写在 `main.rs` 里是私有的，**集成测试够不着**
//!    （`tests/` 只能访问 lib 的 pub API）。
//!    于是「从命令名到函数到库」这段接线在发布前**无人能测** ——
//!    而这段接线正是最容易错的地方（参数名、返回形状、库函数选错）。
//!    抽出来之后 `tests/commands.rs` 可以直接逐个调用。

use std::path::PathBuf;

use neotrix_neobot::nt_core::{
    agent_run, capabilities_or_default, CapabilitiesInfo, AgentRunResult, TraceRow,
};
use neotrix_neobot::nt_evidence::{audit, EvidenceReport};
use neotrix_neobot::nt_panel::{Answer, AnswerOutcome, Panel, PublishError, Registry};
use neotrix_neobot::nt_run_trace::{run_list, run_trace, RunListView, RunTraceView};
use neotrix_neobot::nt_store::NeobotStore;
use serde::Serialize;

/// 数据目录。**已与 CLI 对齐**（原 TODO 已闭合）。
///
/// 之前这里硬编码 `~/.neobot`，而 CLI 走 `NeobotConfig::from_env()`，
/// 后者认 `NEOBOT_DATA_DIR` / `NEOBOT_POLICY` / `NEOBOT_ENGINE`。
/// ⇒ 设了 `NEOBOT_DATA_DIR` 时，**CLI 和桌面端会打开两个不同的库**：
///    桌面建了会话、CLI 看不见。这类问题极难查，所以口径必须**单一**。
///
/// 现在两处都问库要，桌面端不再自己拼路径。
pub fn data_dir() -> Result<PathBuf, String> {
    neotrix_neobot::NeobotConfig::from_env()
        .map(|c| c.data_dir)
        .map_err(|e| format!("解析数据目录失败（检查 NEOBOT_DATA_DIR 等环境变量）：{e}"))
}

/// 开库（**桌面端唯一的开库口径**）。
///
/// ⛔ 2026-10-02 提为 `pub`：A1 要在 `main.rs` 的 `.setup` 里启动刷崩溃残留，
///    而**复制**第二份开库代码等于制造第二条 `data_dir` → `neobot.db` 路径 ——
///    两者一旦漂移，桌面端就会与 CLI 打开两个不同的库
///    （`tests/data_dir_env.rs` 记的正是那个事故：「CLI 与桌面端打开两个不同的库」）。
///    ⇒ 复用本函数，而不是新写一份。
pub fn open_store() -> Result<NeobotStore, String> {
    let dir = data_dir()?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建数据目录失败：{e}"))?;
    let db = dir.join("neobot.db");
    NeobotStore::open(db.to_str().ok_or("数据目录不是合法 UTF-8")?).map_err(|e| e.to_string())
}

/// `neobot_computer_lease_status() -> LeaseStatus` —— 当前控制租约（含倒计时）。
#[tauri::command]
pub fn neobot_computer_lease_status() -> neotrix_neobot::nt_computer::LeaseStatus {
    let now_ms = chrono::Utc::now().timestamp_millis();
    neotrix_neobot::nt_computer::lease_status(now_ms)
}

/// `neobot_computer_lease_grant(owner, secs)` —— 签发一次性控制租约（1..=20s）。
#[tauri::command]
pub fn neobot_computer_lease_grant(owner: String, secs: i64) -> Result<neotrix_neobot::nt_computer::LeaseStatus, String> {
    let now_ms = chrono::Utc::now().timestamp_millis();
    neotrix_neobot::nt_computer::register_lease(&owner, now_ms, secs).map_err(|e| e.to_string())
}

/// `neobot_computer_receipts(limit)` —— 最近 computer 动作回执（倒序）。
#[tauri::command]
pub fn neobot_computer_receipts(limit: Option<i64>) -> Result<Vec<ComputerReceiptRow>, String> {
    let store = open_store()?;
    let rows = store
        .computer_receipts(limit.unwrap_or(10))
        .map_err(|e| e.to_string())?;
    Ok(rows
        .into_iter()
        .map(|(at, action, status, advice, sent, verify)| ComputerReceiptRow {
            at,
            action,
            status,
            advice,
            sent,
            verify,
        })
        .collect())
}

/// 回执行线（UI 直接吃这个形状，不暴露 SQLite 行）。
#[derive(Debug, Clone, Serialize)]
pub struct ComputerReceiptRow {
    pub at: String,
    pub action: String,
    /// `applied` / `outcome_unknown` / `failed`。
    pub status: String,
    /// `retry` / `change_auth` / `stop` / `ask_human`。
    pub advice: String,
    /// 动作是否**已派发**（false ⇒ 一定没生效，可放心重来）。
    pub sent: bool,
    /// verify-after 三态：`match` / `drift` / `unavailable`；空 = 未回读。
    pub verify: String,
}

/// `neobot_stop_all() -> usize` —— **全局急停**（kill switch）。
///
/// 吸收 `freeall12/computer-use` P7：急停必须是**协议层**的东西，
/// 提示词层/UI 层的「停一下」只是补充（本命令正是 UI 层的那一半，
/// 真正翻牌子的另一半在 `nt_channel_dispatch::signal_stop_all`）。
///
/// 返回翻掉的轮次数；**0 = 此刻没有可停的轮次**（如实说 0，不假装成功）。
#[tauri::command]
pub fn neobot_stop_all() -> Result<usize, String> {
    Ok(neotrix_neobot::nt_channel_dispatch::signal_stop_all())
}

/// `neobot_agent_run(goal, context?) -> AgentRunResult`
#[tauri::command]
pub async fn neobot_agent_run(goal: String, context: Option<String>) -> Result<AgentRunResult, String> {
    let store = open_store()?;
    // 同步跑轮放在 blocking 里：agent_run 是阻塞 IO，挂在 async 命令上
    // 会占住 Tauri 的异步线程池。
    //
    // ⚠️ context 必须**整个 move 进闭包**：agent_run 收 Option<&str>，
    //    而借用跨不过 spawn_blocking 的 'static 边界（首版就是漏了 move，
    //    编译报 E0597 —— 这次能发现全靠真的编了一遍）。
    tauri::async_runtime::spawn_blocking(move || {
        agent_run(&store, &goal, context.as_deref()).map_err(|e| e.to_string())
    })
        .await
        .map_err(|e| format!("跑轮任务异常：{e}"))?
}

/// `neobot_panel_demo_publish()` —— 演示骨架：登记一块面板并推给界面。
///
/// # 定位要说清楚，否则会被当成「已经有骨架了」
///
/// 这是**接口连通性证明**，不是产品功能。真实下发器在骨架侧
/// （`neotrix-neobot` 的运行进程），本仓 app 只是终端。
/// 它存在的唯一价值：让「publish → 事件 → 界面 → answer → 注册表校验」
/// 这条链在**没有骨架进程**时也能被人点一次。
///
/// ⛔ 它**不**绕过校验：面板照样走 `Registry::publish`，作答照样按 id 查。
///    若有人把它当成「界面可以自己造面板」的后门，那就白做了 ——
///    它在 Rust 侧，走的是和真实骨架完全相同的那条路。
#[tauri::command]
pub async fn neobot_panel_demo_publish(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<u64, String> {
    neobot_panel_publish(app, state, demo_panel()).await
}

/// 演示面板的内容。
///
/// `Mode::Sample` 而非 `Live` —— 它是合成的，标 Live 就是谎报（§2 决定 2）。
fn demo_panel() -> Panel {
    let src = |t: &str| neotrix_neobot::nt_panel::Source {
        title: t.to_owned(),
        url: format!("https://example.com/{t}"),
    };
    Panel {
        id: "p-demo".into(),
        thread_id: "demo".into(),
        turn_id: "demo-1".into(),
        candidate_set_version: 1,
        kind: neotrix_neobot::nt_panel::PanelKind::Comparison,
        title: "接口迁移方案定哪个".into(),
        mode: neotrix_neobot::nt_panel::Mode::Sample,
        options: vec![
            neotrix_neobot::nt_panel::PanelOption {
                id: "inplace".into(),
                label: "原地迁移".into(),
                details: vec!["改动集中，但回滚困难".into()],
                sources: vec![src("inplace")],
            },
            neotrix_neobot::nt_panel::PanelOption {
                id: "strangle".into(),
                label: "绞杀者模式".into(),
                details: vec!["可灰度，回滚容易".into()],
                sources: vec![src("strangle")],
            },
        ],
    }
}

/// `neobot_convo_list() -> Vec<ConvoView>`
///
/// 真列表 —— 读 store，不再是界面的 `MOCK_ITEMS`。
///
/// ⚠️ **为什么这条重要**：上一轮之前，界面上那 7 条会话是**硬编码的**
///    `MOCK_ITEMS`，而 `neobot_convo_group` 真的往 `~/.neobot/neobot.db`
///    里写了会话。两边各说各话 ⇒ 用户建了会话，回到列表**看不到**，
///    而界面看上去一切正常。演示数据与真数据并存时，
///    **演示数据会把真数据的 bug 盖住**。
#[tauri::command]
pub fn neobot_convo_list() -> Result<Vec<ConvoView>, String> {
    let store = open_store()?;
    project_convos(&store)
}

/// 列表投影。命令与测试**共用**这一个函数。
///
/// ⛔ 上一版测试直接 `store.list_conversations()`，于是命令体里被塞一条
///    「空库就报错」或「返回空 vec」的逻辑，测试**照样全绿** ——
///    测的是 store，不是命令。变异验证抓到了这一条。
fn project_convos(store: &NeobotStore) -> Result<Vec<ConvoView>, String> {
    let convos = store.list_conversations().map_err(|e| e.to_string())?;
    Ok(convos
        .into_iter()
        .map(|c| ConvoView {
            id: c.id,
            kind: c.kind,
            title: c.title,
            members: c.members,
            task_count: c.task_count,
            last_active: c.last_active,
            muted: c.muted,
            unread: c.unread,
        })
        .collect())
}

/// `neobot_member_list() -> Vec<MemberView>`
///
/// 成员也来自 store（`list_members` 返回三元组）。界面的 `MOCK_MEMBERS`
/// 同属演示数据，一并换掉。
/// 2026-10-10 display→owner：前端 MemberItem 要 owner 判主人，前端无处用 display。
#[tauri::command]
pub fn neobot_member_list() -> Result<Vec<MemberView>, String> {
    let store = open_store()?;
    let owner = store.owner_name().map_err(|e| e.to_string())?;
    let members = store.list_members().map_err(|e| e.to_string())?;
    Ok(members
        .into_iter()
        .map(|(id, kind, _created)| MemberView {
            owner: owner.as_deref() == Some(id.as_str()),
            id,
            kind,
        })
        .collect())
}

/// 会话的**投影**：只带界面要的字段。
///
/// ⛔ 刻意**不**返回整个 `Conversation`（sqlite row + 一堆内部字段）。
///    直接透传会让 store 的内部结构变成前端的隐式契约 ——
///    之后改一行 SQL 就得同步改 TS 类型，而没有任何门会提醒你。
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub struct ConvoView {
    pub id: String,
    pub kind: String,
    pub title: String,
    pub members: Vec<String>,
    pub task_count: i64,
    pub last_active: String,
    pub muted: bool,
    pub unread: i64,
}

#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub struct MemberView {
    pub id: String,
    pub kind: String,
    pub owner: bool,
}

/// `neobot_member_add(id, kind) -> ()`（`kind` = `human` | `agent`，幂等 upsert）
///
/// ⛔ 存在的理由不是「补个 CRUD」：**会话创建要求成员已登记**
/// （`create_conversation` 会逐个校验），而 GUI 此前只有 `neobot_member_list`
/// —— 也就是「能看不能建」，于是空态只能把人赶去设置面板，而那里也没有。
#[tauri::command]
pub fn neobot_member_add(id: String, kind: String) -> Result<(), String> {
    open_store()?
        .upsert_member(id.trim(), kind.trim())
        .map_err(|e| e.to_string())
}

/// `neobot_settings_window(pane?) -> null`（2026-10-10 改回独立窗，用户指令）。
///
/// pane 直达某页（"bots"/"general"/"providers"/"usage"/"sched"；非法值忽略停默认页）。
/// ⛔ 已开的窗不重建 —— eval 点对应 tab（重建会打断正在做的事）。
/// ⛔ pane 只做白名单匹配后拼进 JS，白名单外一律按 None 处理。
#[tauri::command]
pub async fn neobot_settings_window(app: tauri::AppHandle, pane: Option<String>) -> Result<(), String> {
    use tauri::Manager as _;
    const TABS: [&str; 5] = ["bots", "general", "providers", "usage", "sched"];
    let tab: Option<&str> = pane.as_deref().filter(|p| TABS.contains(p));
    if let Some(w) = app.get_webview_window("settings") {
        if let Some(t) = tab {
            let js = ["document.querySelector('#setnav button[data-tab=\"", t, "\"]')?.click()"].concat();
            w.eval(js.as_str()).map_err(|e| e.to_string())?;
        }
        let _ = w.unminimize();
        let _ = w.show();
        w.set_focus().map_err(|e| e.to_string())?;
        return Ok(());
    }
    let url = match tab {
        Some(t) => format!("settings.html#{t}"),
        None => "settings.html".to_string(),
    };
    tauri::WebviewWindowBuilder::new(&app, "settings", tauri::WebviewUrl::App(url.into()))
        .title("设置 · NeoBot")
        .inner_size(720.0, 540.0)
        .build()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// `neobot_convo_group(title, members) -> convo_id`
#[tauri::command]
pub fn neobot_convo_group(title: String, members: Vec<String>) -> Result<String, String> {
    let store = open_store()?;
    store
        .create_conversation("group", &title, &members)
        .map_err(|e| e.to_string())
}

/// `neobot_convo_mark_read(id) -> null`（未读清零；前端切会话/标已读调它）。
///
/// ⛔ 2026-10-10 前此命令不存在，前端空调（`safe`/catch 吞错，未读数服务端永不清）。
///   IPC 同步门（neobot-check-ipc-sync）抓获。薄 wrapper，零 schema 改动。
#[tauri::command]
pub fn neobot_convo_mark_read(id: String) -> Result<(), String> {
    let store = open_store()?;
    store.mark_conversation_read(id.trim()).map_err(|e| e.to_string())
}

/// `neobot_task_claim(task_id, actor_id) / release / cancel / retry -> null`
///
/// ⛔ 同上：前端任务卡按钮空调。store 方法现成（claim/release/cancel/retry_task），只接线。
#[tauri::command]
pub fn neobot_task_claim(task_id: String, actor_id: String) -> Result<(), String> {
    let store = open_store()?;
    store.claim_task(task_id.trim(), actor_id.trim()).map_err(|e| e.to_string())
}

/// `neobot_task_release(task_id, actor_id) -> null`
#[tauri::command]
pub fn neobot_task_release(task_id: String, actor_id: String) -> Result<(), String> {
    let store = open_store()?;
    store.release_task(task_id.trim(), actor_id.trim()).map_err(|e| e.to_string())
}

/// `neobot_task_cancel(task_id) -> null`
#[tauri::command]
pub fn neobot_task_cancel(task_id: String) -> Result<(), String> {
    let store = open_store()?;
    store.cancel_task(task_id.trim()).map_err(|e| e.to_string())
}

/// `neobot_task_retry(task_id) -> null`
#[tauri::command]
pub fn neobot_task_retry(task_id: String) -> Result<(), String> {
    let store = open_store()?;
    store.retry_task(task_id.trim()).map_err(|e| e.to_string())
}

/// 批量接线（2026-10-10，IPC 同步门抓获 20+ 空调命令）。
/// 判据：store 有现成方法 → 薄 wrapper；无 → 诚实最小实现（roster/control 内存态，
/// doctor 自检串，run 转 agent_run）。附件/llama 无后端子系统，不建（另见门）。
// —— 会话读写 ——
/// `neobot_convo_rename(id, title) -> null`
#[tauri::command]
pub fn neobot_convo_rename(id: String, title: String) -> Result<(), String> {
    let store = open_store()?;
    store.rename_conversation(id.trim(), title.trim()).map_err(|e| e.to_string())
}

/// `neobot_convo_mute(id, muted) -> null`
#[tauri::command]
pub fn neobot_convo_mute(id: String, muted: bool) -> Result<(), String> {
    let store = open_store()?;
    store.set_conversation_muted(id.trim(), muted).map_err(|e| e.to_string())
}

/// `neobot_convo_add_member(id, member) -> null`
#[tauri::command]
pub fn neobot_convo_add_member(id: String, member: String) -> Result<(), String> {
    let store = open_store()?;
    store.add_conversation_member(id.trim(), member.trim()).map_err(|e| e.to_string())
}

/// `neobot_convo_rm_member(id, member) -> null`
#[tauri::command]
pub fn neobot_convo_rm_member(id: String, member: String) -> Result<(), String> {
    let store = open_store()?;
    store.remove_conversation_member(id.trim(), member.trim()).map_err(|e| e.to_string())
}

/// `neobot_member_remove(id) -> null`
#[tauri::command]
pub fn neobot_member_remove(id: String) -> Result<(), String> {
    let store = open_store()?;
    store.remove_member(id.trim()).map_err(|e| e.to_string())
}

// —— 供应商 ——
/// `neobot_providers() -> Provider[]`（`nt_provider::Provider` 自带 Serialize，直接返）。
#[tauri::command]
pub fn neobot_providers() -> Result<Vec<neotrix_neobot::nt_provider::Provider>, String> {
    let store = open_store()?;
    store.list_providers().map_err(|e| e.to_string())
}

/// `neobot_provider_add(name, base_url, key_env, model) -> null`
#[tauri::command]
pub fn neobot_provider_add(
    name: String,
    base_url: String,
    key_env: String,
    model: String,
) -> Result<(), String> {
    let store = open_store()?;
    store
        .upsert_provider(&neotrix_neobot::nt_provider::Provider {
            name: name.trim().to_owned(),
            base_url: base_url.trim().to_owned(),
            key_env: key_env.trim().to_owned(),
            model: model.trim().to_owned(),
            enabled: true,
        })
        .map_err(|e| e.to_string())
}

/// `neobot_provider_toggle(name, enabled) -> null`
#[tauri::command]
pub fn neobot_provider_toggle(name: String, enabled: bool) -> Result<(), String> {
    let store = open_store()?;
    store.set_provider_enabled(name.trim(), enabled).map_err(|e| e.to_string())
}

/// `neobot_provider_remove(name) -> null`
#[tauri::command]
pub fn neobot_provider_remove(name: String) -> Result<(), String> {
    let store = open_store()?;
    store.remove_provider(name.trim()).map_err(|e| e.to_string())
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ModelItem {
    id: String,
    owner: String,
    source: String,
}

/// `neobot_models() -> ModelItem[]`（供应商模型池；晶体默认行前端自拼，不在这里硬编码）。
#[tauri::command]
pub fn neobot_models() -> Result<Vec<ModelItem>, String> {
    let store = open_store()?;
    store.list_providers().map_err(|e| e.to_string()).map(|ps| {
        ps.into_iter()
            .filter(|p| p.enabled && !p.model.trim().is_empty())
            .map(|p| ModelItem { id: p.model, owner: p.name, source: "provider".to_owned() })
            .collect()
    })
}

// —— 任务/例行/账本 ——
/// `neobot_tasks() -> AgentTask[]`（`nt_types::AgentTask` 自带 Serialize，直接返；limit 500）。
#[tauri::command]
pub fn neobot_tasks() -> Result<Vec<neotrix_neobot::nt_types::AgentTask>, String> {
    let store = open_store()?;
    store.list_tasks(500).map_err(|e| e.to_string())
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct RoutineItem {
    name: String,
    interval_secs: i64,
    owner: String,
    failures: i64,
    disabled: i64,
    next_run_at: i64,
    instruction: String,
}

/// `neobot_routine_list() -> RoutineItem[]`
#[tauri::command]
pub fn neobot_routine_list() -> Result<Vec<RoutineItem>, String> {
    let store = open_store()?;
    store.list_routines().map_err(|e| e.to_string()).map(|rs| {
        rs.into_iter()
            .map(|r| RoutineItem {
                name: r.name,
                interval_secs: r.interval_secs,
                owner: r.owner,
                failures: r.failures,
                disabled: r.disabled,
                next_run_at: r.next_run_at,
                instruction: r.instruction,
            })
            .collect()
    })
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct CostActorRow {
    engine: String,
    model: String,
    actor: String,
    in_tokens: i64,
    out_tokens: i64,
    cost_usd: f64,
}

/// `neobot_cost_ledger_by_actor() -> CostActorRow[]`
#[tauri::command]
pub fn neobot_cost_ledger_by_actor() -> Result<Vec<CostActorRow>, String> {
    let store = open_store()?;
    store.ledger_sums_by_actor().map_err(|e| e.to_string()).map(|rows| {
        rows.into_iter()
            .map(|(engine, model, actor, inp, out, cost)| CostActorRow {
                engine,
                model,
                actor,
                in_tokens: inp,
                out_tokens: out,
                cost_usd: cost,
            })
            .collect()
    })
}

// —— 在线态（内存态；重构前无 roster 表，heartbeat 保活 + list 读快照）——
static ROSTER: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, (String, i64)>>> =
    std::sync::OnceLock::new();

fn roster_map() -> &'static std::sync::Mutex<std::collections::HashMap<String, (String, i64)>> {
    ROSTER.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}

fn now_epoch() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct PresenceItem {
    id: String,
    kind: String,
    presence: String,
    last_seen_secs: i64,
}

/// `neobot_roster_heartbeat(member_id, kind) -> null`（120s 内 active，900s 内 idle，否则 offline）。
#[tauri::command]
pub fn neobot_roster_heartbeat(member_id: String, kind: String) -> Result<(), String> {
    let mut m = roster_map().lock().map_err(|e| format!("roster 锁中毒：{e}"))?;
    m.insert(member_id.trim().to_owned(), (kind.trim().to_owned(), now_epoch()));
    Ok(())
}

/// `neobot_roster_list() -> PresenceItem[]`
#[tauri::command]
pub fn neobot_roster_list() -> Result<Vec<PresenceItem>, String> {
    let m = roster_map().lock().map_err(|e| format!("roster 锁中毒：{e}"))?;
    let now = now_epoch();
    Ok(m.iter()
        .map(|(id, (kind, ts))| {
            let age = now.saturating_sub(*ts);
            let presence = if age < 120 { "active" } else if age < 900 { "idle" } else { "offline" };
            PresenceItem { id: id.clone(), kind: kind.clone(), presence: presence.to_owned(), last_seen_secs: age }
        })
        .collect())
}

// —— 控制权（control 表现成；take/release/status 三件套）——
/// `neobot_control_take(holder) -> null`
#[tauri::command]
pub fn neobot_control_take(holder: String) -> Result<(), String> {
    let store = open_store()?;
    store.take_control(holder.trim()).map_err(|e| e.to_string())
}

/// `neobot_control_release(holder) -> null`
#[tauri::command]
pub fn neobot_control_release(holder: String) -> Result<(), String> {
    let store = open_store()?;
    store.release_control(holder.trim()).map_err(|e| e.to_string())
}

/// `neobot_control_status() -> string|null`
#[tauri::command]
pub fn neobot_control_status() -> Result<Option<String>, String> {
    let store = open_store()?;
    store.control_holder().map_err(|e| e.to_string())
}

// —— 跑轮/自检/核心 ——
/// `neobot_run_cancel(convo_id?) -> usize`（调 registry 全停；convoId 暂不做过滤——
/// registry 无 convo 维度，硬按 convo 过滤等于撒谎说停了指定的。返回实际停数。）
#[tauri::command]
pub fn neobot_run_cancel(convo_id: Option<String>) -> Result<usize, String> {
    let _ = convo_id;
    Ok(neotrix_neobot::nt_channel_dispatch::signal_stop_all())
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct RunResultOut {
    status: String,
}

/// `neobot_run(title, text, actor_name, convo_id, model_provider, model_name) -> {status}`
/// 回落路径专用（池子不可达时本地再跑一次）；路由参数暂不消费——如实只跑 agent_run。
#[tauri::command]
pub async fn neobot_run(
    title: String,
    text: String,
    actor_name: String,
    convo_id: Option<String>,
    model_provider: Option<String>,
    model_name: Option<String>,
) -> Result<RunResultOut, String> {
    let _ = (title, actor_name, convo_id, model_provider, model_name);
    let store = open_store()?;
    let out = tauri::async_runtime::spawn_blocking(move || {
        neotrix_neobot::nt_core::agent_run(&store, &text, None).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("跑轮任务异常：{e}"))??;
    Ok(RunResultOut { status: out.status })
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct CoreStatusOut {
    paired: bool,
    online: bool,
    model: String,
    detail: String,
}

/// `neobot_core_status() -> CoreStatus`（pair 表为准；online=paired，本地直连无中间跳）。
#[tauri::command]
pub fn neobot_core_status() -> Result<CoreStatusOut, String> {
    let store = open_store()?;
    let pair = store.get_core_pair().map_err(|e| e.to_string())?;
    Ok(match pair {
        None => CoreStatusOut {
            paired: false,
            online: false,
            model: String::new(),
            detail: "未配对".to_owned(),
        },
        Some(p) => CoreStatusOut {
            paired: true,
            online: true,
            model: p.model.clone(),
            detail: p.base_url.clone(),
        },
    })
}

/// `neobot_doctor() -> string`（`engine=X tasks=N convos=M providers=P` 可解析格式；
/// settings 用 /engine=(\S) tasks=/ 提取展示引擎名）。
#[tauri::command]
pub fn neobot_doctor() -> Result<String, String> {
    let store = open_store()?;
    let tasks = store.list_tasks(100000).map_err(|e| e.to_string())?.len();
    let convos = store.list_all_conversations().map_err(|e| e.to_string())?.len();
    let providers = store.list_providers().map_err(|e| e.to_string())?.len();
    let engine = store
        .get_core_pair()
        .map_err(|e| e.to_string())?
        .map(|p| p.model)
        .unwrap_or_else(|| "local-echo".to_owned());
    Ok(format!("engine={engine} tasks={tasks} convos={convos} providers={providers} db=ok"))
}

// —— 渠道（channel_bots/seen 表 + store 全套；probe 命令本就存在）——
#[derive(Debug, Clone, serde::Serialize)]
pub struct ChannelItem {
    id: String,
    title: String,
    enabled: bool,
    access_mode: String,
    poll_secs: i64,
    /// ⛔ available=enabled（无存活探针；探针是单次动作 imperatively 调，不落库）。
    available: bool,
}

/// `neobot_channels() -> ChannelItem[]`
#[tauri::command]
pub fn neobot_channels() -> Result<Vec<ChannelItem>, String> {
    let store = open_store()?;
    store.list_channels().map_err(|e| e.to_string()).map(|rows| {
        rows.into_iter()
            .map(|c| ChannelItem {
                available: c.enabled,
                id: c.id,
                title: c.title,
                enabled: c.enabled,
                access_mode: c.access_mode,
                poll_secs: c.poll_secs,
            })
            .collect()
    })
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ChannelBotItem {
    channel: String,
    bot_id: String,
    alias: String,
    token_env: String,
    conversation_id: Option<String>,
    model: String,
    allow_list: Vec<String>,
    access_mode: String,
    last_seen: Option<String>,
}

/// `neobot_channel_bots(channel) -> ChannelBotItem[]`
/// （access_mode 取渠道缺省——per-bot 无此列，硬编等于撒谎；allow_list 逗号拆数组。）
#[tauri::command]
pub fn neobot_channel_bots(channel: String) -> Result<Vec<ChannelBotItem>, String> {
    let store = open_store()?;
    let access = store
        .get_channel(channel.trim())
        .map_err(|e| e.to_string())?
        .map(|c| c.access_mode)
        .unwrap_or_else(|| "allow".to_owned());
    store.list_bots(channel.trim()).map_err(|e| e.to_string()).map(|rows| {
        rows.into_iter()
            .map(|b| ChannelBotItem {
                channel: b.channel,
                bot_id: b.bot_id,
                alias: b.alias,
                token_env: b.token_env,
                conversation_id: b.conversation_id,
                model: b.model,
                allow_list: b
                    .allow_list
                    .split(',')
                    .map(|x| x.trim().to_owned())
                    .filter(|x| !x.is_empty())
                    .collect(),
                access_mode: access.clone(),
                last_seen: b.last_seen,
            })
            .collect()
    })
}

/// `neobot_channel_bot_upsert(channel, bot_id, token_env, model, allow_list, conversation_id?) -> null`
#[tauri::command]
#[allow(clippy::too_many_arguments)]
pub fn neobot_channel_bot_upsert(
    channel: String,
    bot_id: String,
    token_env: String,
    model: String,
    allow_list: String,
    conversation_id: Option<String>,
) -> Result<(), String> {
    let store = open_store()?;
    store
        .upsert_bot(&neotrix_neobot::nt_store::BotRow {
            channel: channel.trim().to_owned(),
            bot_id: bot_id.trim().to_owned(),
            alias: String::new(),
            token_env: token_env.trim().to_owned(),
            conversation_id,
            model: model.trim().to_owned(),
            allow_list: allow_list.trim().to_owned(),
            created_at: String::new(),
            last_seen: None,
        })
        .map_err(|e| e.to_string())
}

/// `neobot_channel_toggle(id, enabled) -> null`
#[tauri::command]
pub fn neobot_channel_toggle(id: String, enabled: bool) -> Result<(), String> {
    let store = open_store()?;
    store.set_channel_enabled(id.trim(), enabled).map_err(|e| e.to_string())
}

/// `neobot_channel_bot_alias(channel, bot_id, alias) -> null`
/// （alias 入 BotRow.alias 列；set_bot_alias 语义一致。）
#[tauri::command]
pub fn neobot_channel_bot_alias(
    channel: String,
    bot_id: String,
    alias: String,
) -> Result<(), String> {
    let store = open_store()?;
    store.set_bot_alias(channel.trim(), bot_id.trim(), alias.trim()).map_err(|e| e.to_string())
}

/// `neobot_channel_bot_remove(channel, bot_id) -> null`
#[tauri::command]
pub fn neobot_channel_bot_remove(channel: String, bot_id: String) -> Result<(), String> {
    let store = open_store()?;
    store.remove_bot(channel.trim(), bot_id.trim()).map_err(|e| e.to_string())
}

// —— 附件（attachments 表现成；只登记不复制——复制语义另议，登记先行）——
#[derive(Debug, Clone, serde::Serialize)]
pub struct AttView {
    id: String,
    kind: String,
    name: String,
    path: String,
}

fn att_kind(name: &str) -> &'static str {
    let lower = name.to_lowercase();
    if lower.ends_with(".png") || lower.ends_with(".jpg") || lower.ends_with(".jpeg")
        || lower.ends_with(".gif") || lower.ends_with(".webp") || lower.ends_with(".bmp")
    {
        "image"
    } else if lower.ends_with(".mp4") || lower.ends_with(".mov") || lower.ends_with(".webm") {
        "video"
    } else if lower.ends_with(".mp3") || lower.ends_with(".wav") || lower.ends_with(".ogg") {
        "audio"
    } else {
        "file"
    }
}

/// `neobot_attach_add(convo_id, src_path) -> id`
/// （stat 取 size；源文件不动——复制/沙箱语义另议，登记先行；⛔ 路径不存在直接 Err。）
#[tauri::command]
pub fn neobot_attach_add(convo_id: String, src_path: String) -> Result<String, String> {
    let store = open_store()?;
    let meta = std::fs::metadata(src_path.trim()).map_err(|e| format!("读源文件失败：{e}"))?;
    let name = std::path::Path::new(src_path.trim())
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("附件")
        .to_owned();
    store
        .add_attachment(
            convo_id.trim(),
            att_kind(src_path.trim()),
            &name,
            src_path.trim(),
            meta.len() as i64,
        )
        .map_err(|e| e.to_string())
}

/// `neobot_attachments(convo_id) -> AttView[]`
#[tauri::command]
pub fn neobot_attachments(convo_id: String) -> Result<Vec<AttView>, String> {
    let store = open_store()?;
    store
        .list_attachments(convo_id.trim())
        .map_err(|e| e.to_string())
        .map(|rows| {
            rows.into_iter()
                .map(|a| AttView { id: a.id, kind: a.kind, name: a.name, path: a.path })
                .collect()
        })
}

/// `neobot_attach_remove(id) -> null`（只删登记行，源文件不动）。
#[tauri::command]
pub fn neobot_attach_remove(id: String) -> Result<(), String> {
    let store = open_store()?;
    store.remove_attachment(id.trim()).map_err(|e| e.to_string())
}

// —— 核心配对/重载 ——
/// `neobot_core_pair_free(model_id) -> string`
/// （配对=写 pair 表；base_url 取供应该模型的 provider，无则 crystal 本地空地址；
///  ⛔ 不探活——set_core_pair 要求调用方先探活，这里探活子系统缺席，如实标 latency -1。）
#[tauri::command]
pub fn neobot_core_pair_free(model_id: String) -> Result<String, String> {
    let store = open_store()?;
    let mid = model_id.trim();
    if mid.is_empty() {
        return Err("model_id 为空".to_owned());
    }
    let providers = store.list_providers().map_err(|e| e.to_string())?;
    let base = providers
        .iter()
        .find(|p| p.model == mid)
        .map(|p| (p.base_url.clone(), p.key_env.clone()));
    let (base_url, key_env) = match base {
        Some(v) => v,
        None if mid == neotrix_neobot::nt_provider::NEOTRIX_CORE_MODEL => (String::new(), String::new()),
        None => return Err(format!("没有供应商提供模型 {mid}")),
    };
    let pair = store
        .set_core_pair(&base_url, mid, -1, "manual", &key_env)
        .map_err(|e| e.to_string())?;
    Ok(format!("已配对 {} ← {}", pair.model, if pair.base_url.is_empty() { "本地" } else { pair.base_url.as_str() }))
}

/// `neobot_core_reload() -> string`（后端无状态缓存可 bust；如实返回计数，不谎称重载了什么）。
#[tauri::command]
pub fn neobot_core_reload() -> Result<String, String> {
    let store = open_store()?;
    let providers = store.list_providers().map_err(|e| e.to_string())?.len();
    Ok(format!("池子已重载：{providers} 个供应商（后端无状态缓存）"))
}

/// `neobot_audit() -> AuditEvent[]`（近 200 条；decision 序列化 allow/deny 字符串，前端直消）。
#[tauri::command]
pub fn neobot_audit() -> Result<Vec<neotrix_neobot::nt_audit::AuditEvent>, String> {
    let store = open_store()?;
    store.list_audit(200).map_err(|e| e.to_string())
}

/// `neobot_routine_register(name, interval_secs, instruction, owner) -> null`
#[tauri::command]
pub fn neobot_routine_register(
    name: String,
    interval_secs: i64,
    instruction: String,
    owner: String,
) -> Result<(), String> {
    let store = open_store()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    store
        .register_routine(name.trim(), interval_secs, instruction.trim(), owner.trim(), now)
        .map_err(|e| e.to_string())
}

/// `neobot_routine_remove(name) -> null`
#[tauri::command]
pub fn neobot_routine_remove(name: String) -> Result<(), String> {
    let store = open_store()?;
    store.remove_routine(name.trim()).map_err(|e| e.to_string())
}

/// `neobot_convo_delete(id) -> null`/// `neobot_convo_delete(id) -> null`/// `neobot_convo_delete(id) -> null`
///
/// ⛔ 薄 wrapper：级联逻辑在 store.delete_conversation（steps/tasks/members 清 + 侧聊升顶层）。
///   前端右键"删除会话"调它（此前命令不存在，按钮是死的 —— 2026-10-10 接线）。
///   ⛔ messages/read_marks 不随删（store 行为）—— 孤儿行不可见，无害；要清另开任务不动这里。
#[tauri::command]
pub fn neobot_convo_delete(id: String) -> Result<(), String> {
    let store = open_store()?;
    store.delete_conversation(&id).map_err(|e| e.to_string())
}

/// `neobot_convo_dm(me, peer) -> convo_id`
///
/// 与 group 同一套：前端不该为「私聊/群」各写一条调用路径。
#[tauri::command]
pub fn neobot_convo_dm(me: String, peer: String) -> Result<String, String> {
    let store = open_store()?;
    store.get_or_create_dm(&me, &peer).map_err(|e| e.to_string())
}

/// `neobot_evidence_summary(text) -> EvidenceReport`
///
/// 用户已决定把该能力搬进本仓（原先只在另一仓侧，本仓无 → 界面点了必然失败）。
/// 返回**完整报告**而非只有一句话：前端的证据块要能列出每一条问题，
/// 只回一句「证据不足」等于把「哪一句有问题」藏起来。
#[tauri::command]
pub fn neobot_evidence_summary(text: String) -> EvidenceReport {
    audit(&text)
}

/// 跑轮**生命周期**事件名。前端 `listen` 同一个名字。
///
/// # 为什么只有生命周期、没有 token 增量
///
/// `neobot_send` 走的是**配对核心的 `POST /v1/agents/run`**（服务端 agent
/// loop），本仓**无法验证**那个端点是否支持 SSE —— 它是外部配对端点，
/// 契约不在仓里。按本仓纪律（「不可用就不渲染」「缺席 ≠ 空」），
/// 发一个自己造不出来的 `delta` 流就是**对不存在能力的投机实现**
/// （`neobot-ui/src/ipc.ts` 早先那轮已按这个理由否掉过一次，那次是对的）。
///
/// ⛔ 但那次结论「后端没有可流的东西」**不完全准确**，别照抄：
/// 库里**确实**有真流式（`nt_http_engine::run_turn_stream` 的 SSE 解析 +
/// `nt_agent::run_local_turn_stream_as` 的 `on_delta`/`on_step`），
/// 只是**当前这条发送路径够不着它**（它走服务端，不是本地引擎）。
/// ⇒ 所以这里发的是**能证实的真实信号**：跑前/跑后/失败 + 服务端那一次
/// 返回的 `trace` 摘要。界面因此从「盲脉冲等结果」变成「看得见状态」。
pub const RUN_EVENT: &str = "neobot:run";

/// 跑轮生命周期信号（`RUN_EVENT` 的载荷）。
///
/// ⛔ 字段纪律（每条都对应一类「说谎」的写法）：
///   · **没有 `delta`/`token` 字段** —— 见 `RUN_EVENT` 的注释。
///   · `trace` 缺失即空数组，**界面不得据此断言「这次没有执行痕迹」**：
///     服务端可以只回 `output`（`AgentRunResult.trace` 是 `Vec` 无 `#[serde(default)]`
///     之前的旧解析路径也可能空）。空 = 「没拿到」，不是「没有」。
///   · `error` 只在 `failed` 出现；`None` 不等于成功（只有 `finished` 才算）。
#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub struct RunSignal {
    /// `started` | `finished` | `failed`（三态闭集，界面按它分色）。
    pub phase: String,
    /// 发起时的会话（缺席 = 脱离会话手动跑）。
    pub convo_id: Option<String>,
    /// 从 `started` 算起的毫秒数（`started` 恒为 0）。
    pub elapsed_ms: i64,
    /// 服务端这一次返回的执行痕迹（**仅 `finished`**）。
    pub trace: Vec<TraceRow>,
    /// 失败原因摘要（**仅 `failed`**）。
    pub error: Option<String>,
}

impl RunSignal {
    fn new(phase: &str, convo_id: Option<&str>) -> Self {
        Self {
            phase: phase.to_owned(),
            convo_id: convo_id.map(str::to_owned),
            elapsed_ms: 0,
            trace: Vec::new(),
            error: None,
        }
    }
}

/// 发一条跑轮信号。
///
/// ⛔ **发不出去只记日志，不让整条发送失败** —— 这与
///    `neobot_panel_publish` 的「发不出去就报」**故意相反**：
///    面板推送**就是**那次命令的交付物（收不到 ≡ 没发）；
///    而跑轮信号是**播报**：跑轮本身要么成功要么失败，
///    让「界面没收到播报」反过来把一次真跑完的轮次报成失败，
///    是拿观测手段去污染被观测的事实。
fn emit_run<R: tauri::Runtime>(app: &tauri::AppHandle<R>, signal: &RunSignal) {
    if let Err(e) = tauri::Emitter::emit(app, RUN_EVENT, signal) {
        crate::desktop::emit_log_line(
            "warn",
            "neobot-root",
            &format!("跑轮信号发送失败（不影响本轮结果）：{e}"),
        );
    }
}

/// `neobot_send(convo_id?, text) -> AgentRunResult`
///
/// 会话内的一轮：问落库 → 跑 → 答落库，全进 `messages` 表。
/// `convo_id` 缺席/空白 = 脱离会话手动跑（旧行为保留，不落库）。
///
/// **失败语义（故意不对称，丢数据比报错贵得多）**：
///   · 问落库失败 ⇒ 直接 Err，不跑（跑了也记不住问了什么）。
///   · 跑失败 ⇒ Err，问句已在库里（它确实问过）。
///   · 答落库失败 ⇒ Err，但**把回复内容嵌进错误里** ——
///     回复已经算出来了，吞掉等于白跑一次还拿不到结果。
///
/// 另发 [`RUN_EVENT`] 三段信号（`started` → `finished`/`failed`）。
///
/// ⭐ `app` 收 **泛型 `AppHandle<R>`** 而非 `AppHandle`（后者会把签名钉成
/// `AppHandle<Wry>`）：那会让本命令在 `tests/ipc_roundtrip.rs` 的
/// `MockRuntime` harness 下 **编译期 E0277**，于是这条命令的
/// 「载荷键 ↔ 形参」往返**永远无法被测**。该测试文件 `:86` 早就把这个
/// 形状记下来了，并写下正解就是加泛型 —— 现在第一次用上。
#[tauri::command]
pub async fn neobot_send<R: tauri::Runtime>(
    app: tauri::AppHandle<R>,
    convo_id: Option<String>,
    text: String,
) -> Result<AgentRunResult, String> {
    if text.trim().is_empty() {
        // 空白消息不是「跑了但没输出」，是**请求本身不成立**。给它一个
        // 明确错误，比跑一轮再回一句空强。
        return Err("消息为空".to_owned());
    }
    let convo = normalize_convo_arg(convo_id);
    // ⛔ 三个阶段各开一次库，不共用一个 handle：跑轮在 `spawn_blocking` 里，
    //    handle move 进闭包后外层用不得（E0382）；而文件库 + WAL 下多开一次
    //    是廉价的。共用一个看似省，实则借用跨不过闭包边界。
    if let Some(ref id) = convo {
        let store = open_store()?;
        check_convo_exists(&store, id)?;
        store
            .append_message(id, "user", text.trim())
            .map_err(|e| e.to_string())?;
    }
    // ⭐ 跑前播报：界面据此把「正在想…」从一个**盲脉冲**换成
    //    「确实开始了、属于哪个会话、什么时候开始」。
    let started = std::time::Instant::now();
    emit_run(&app, &RunSignal::new("started", convo.as_deref()));
    // context 必须**整个 move 进闭包**：agent_run 收 Option<&str>，
    // 而借用跨不过 spawn_blocking 的 'static 边界（E0597 的教训）。
    let goal = text.clone();
    let run = tauri::async_runtime::spawn_blocking(move || {
        let store = open_store()?;
        agent_run(&store, &goal, None).map_err(|e| e.to_string())
    })
    .await
    .map_err(|e| format!("发送任务异常：{e}"));
    // ⛔ 跑轮层面的失败（spawn / agent_run / HTTP）在此收口成 `failed` 信号，
    //    再原样返回 Err —— 信号与返回值**同一口径**，不发「信号说成功、
    //    调用方收到失败」这种互相打架的组合。
    let out = match run {
        Ok(Ok(out)) => out,
        Ok(Err(e)) => {
            let mut sig = RunSignal::new("failed", convo.as_deref());
            sig.elapsed_ms = elapsed_ms(started);
            sig.error = Some(e.clone());
            emit_run(&app, &sig);
            return Err(e);
        }
        Err(e) => {
            let mut sig = RunSignal::new("failed", convo.as_deref());
            sig.elapsed_ms = elapsed_ms(started);
            sig.error = Some(e.clone());
            emit_run(&app, &sig);
            return Err(e);
        }
    };
    if let Some(ref id) = convo {
        let store = open_store()?;
        store
            .append_message(id, "assistant", &out.output)
            .map_err(|e| format!("回复落库失败（回复内容：{}）：{e}", out.output))?;
    }
    // 用量记账（best-effort，见 record_send_usage）。
    if let Ok(dir) = data_dir() {
        record_send_usage(&dir, &out);
    }
    // ⭐ 跑完播报：带服务端那一次的 `trace` 摘要（此前它在返回体里，
    //    界面只取 `output` ⇒ **整段被丢掉**，用户看不到这轮用了什么）。
    //    ⛔ 答落库失败那一支（上面的 `?`）**不发** `finished` ——
    //    那一支的整轮结果对用户是「失败」，发 finished 会与返回值打架。
    let mut sig = RunSignal::new("finished", convo.as_deref());
    sig.elapsed_ms = elapsed_ms(started);
    sig.trace = out.trace.clone();
    emit_run(&app, &sig);
    Ok(out)
}

/// 毫秒耗时（`Instant` → `i64`；单调时钟，不受系统改时间影响）。
fn elapsed_ms(started: std::time::Instant) -> i64 {
    // ⛔ `as_millis()` 是 u128，直接 `as i64` 在极端值下会回绕；
    //    先夹到 i64::MAX 再转，保持「要么真值要么饱和、不回绕」。
    i64::try_from(started.elapsed().as_millis()).unwrap_or(i64::MAX)
}

/// 用量账本文件（`<data_dir>/usage.json`，与库 `UsageLedger` 同形）。
fn usage_file(data_dir: &std::path::Path) -> std::path::PathBuf {
    data_dir.join("usage.json")
}

/// 按模型反查 provider 名（`providers.model` 精确命中；否则 `unknown`）。
///
/// ⛔ 命中了还要过账本字符集：provider 名是用户起的（64 字符自由形），
/// 账本键只认 `[a-z0-9_-]{1,32}`。 washed 掉的（如大小写）统一小写归并 ——
/// 这是展示桶，不是身份，不断言它等于库里的原名。
/// ⛔ 宁要 `unknown` 不要猜：把 qwen 的量记到 openai 头上，比「不知道」坏得多。
fn resolve_provider(store: &NeobotStore, model_used: &str) -> String {
    let model = model_used.trim();
    if model.is_empty() {
        return "unknown".to_owned();
    }
    let hit = store
        .list_providers()
        .unwrap_or_default()
        .into_iter()
        .find(|p| p.model.trim() == model)
        .map(|p| p.name.trim().to_ascii_lowercase());
    match hit {
        Some(name)
            if !name.is_empty()
                && name.len() <= 32
                && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_') =>
        {
            name
        }
        _ => "unknown".to_owned(),
    }
}

/// 发送轮的用量落库（best-effort）。
///
/// ⛔ 失败不拦发送：回复已算出、已落库，进了用户界面 ——
///
/// 为账本报错等于把到手的结果又收回去。失败走 `eprintln`
/// （Tauri 日志可见），不吞。
/// ⛔ 引擎没报的（cached/written）按 0 记，不猜 ——
///
/// 猜缓存命中率就是编账本。
/// ⛔ usage 缺席且模型为空 = 无数据，直接跳过（不是 Err）：
///
/// 第一版返回 Err，被上游「缺字段降级」逻辑反杀 ——
///
/// 空是合法状态，不是失败。
fn record_send_usage(data_dir: &std::path::Path, out: &AgentRunResult) {
    use neotrix_neobot::nt_cost::UsageLedger;
    let path = usage_file(data_dir);
    let mut ledger = match UsageLedger::load(&path) {
        Ok(ledger) => ledger,
        Err(e) => {
            eprintln!("[neobot] 用量账本读失败（本次不记）：{e}");
            return;
        }
    };
    let usage = out.usage.as_ref();
    let prompt = usage.map(|u| u.prompt_tokens.max(0) as u64).unwrap_or(0);
    let completion = usage.map(|u| u.completion_tokens.max(0) as u64).unwrap_or(0);
    if prompt == 0 && completion == 0 && out.model_used.trim().is_empty() {
        return;
    }
    let provider = match open_store() {
        Ok(store) => resolve_provider(&store, &out.model_used),
        Err(_) => "unknown".to_owned(),
    };
    // ⛔ 模型名空但用量在 = 服务端报了数没报名。键不能空（账本拒），
    // 用显式的 `(unknown)` 占位，不借别人的名字。
    let model = if out.model_used.trim().is_empty() {
        "(unknown)"
    } else {
        out.model_used.trim()
    };
    if let Err(e) = ledger.record(
        &provider,
        model,
        None,
        prompt,
        0,
        0,
        completion,
    ) {
        eprintln!("[neobot] 用量记账失败（本次不记）：{e}");
        return;
    }
    if let Err(e) = ledger.save(&path) {
        eprintln!("[neobot] 用量账本写失败（本次不记）：{e}");
    }
}

/// 用量汇总行（`provider|model` 粒度）。
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub struct UsageRow {
    pub id: String,
    pub name: Option<String>,
    pub input: u64,
    pub cached: u64,
    pub written: u64,
    pub output: u64,
    pub requests: u64,
}

/// `neobot_usage_summary(days?) -> UsageSummary`
///
/// 日/周/月三档由调用方传 `days`（1/7/30）；缺席/0 = 有史以来。
/// 文件缺席 = 零（还没花过）；文件坏了 = Err（静默归零等于銷账）。
///
/// ⛔ `days` 上限 3650（十年）：账本窗口是逐天回退的循环，
///
/// 传 `u64::MAX` 会原地转到天荒地老 —— 而调用方传多大本是它的自由。
#[tauri::command]
pub fn neobot_usage_summary(days: Option<u64>) -> Result<UsageSummary, String> {
    use neotrix_neobot::nt_cost::UsageLedger;
    let days = days.unwrap_or(0).min(3650);
    let path = data_dir()?.join("usage.json");
    let ledger = UsageLedger::load(&path)?;
    Ok(summarize_usage(&ledger, days))
}

/// 汇总纯函数（命令薄壳，逻辑可测；`days` 已钳制）。
fn summarize_usage(
    ledger: &neotrix_neobot::nt_cost::UsageLedger,
    days: u64,
) -> UsageSummary {
    use std::collections::BTreeMap;
    let cutoff = usage_cutoff(days);
    let mut rows: BTreeMap<String, UsageRow> = BTreeMap::new();
    let mut total = UsageSummary {
        days,
        input: 0,
        cached: 0,
        written: 0,
        output: 0,
        requests: 0,
        tokens: 0,
        rows: Vec::new(),
    };
    for (day, models) in &ledger.days {
        if !cutoff.is_empty() && day.as_str() < cutoff.as_str() {
            continue;
        }
        for (id, row) in models {
            let entry = rows.entry(id.clone()).or_insert(UsageRow {
                id: id.clone(),
                name: ledger.names.get(id).cloned(),
                input: 0,
                cached: 0,
                written: 0,
                output: 0,
                requests: 0,
            });
            entry.input = entry.input.saturating_add(row.input);
            entry.cached = entry.cached.saturating_add(row.cached);
            entry.written = entry.written.saturating_add(row.written);
            entry.output = entry.output.saturating_add(row.output);
            entry.requests = entry.requests.saturating_add(row.requests);
        }
    }
    for row in rows.into_values() {
        total.input = total.input.saturating_add(row.input);
        total.cached = total.cached.saturating_add(row.cached);
        total.written = total.written.saturating_add(row.written);
        total.output = total.output.saturating_add(row.output);
        total.requests = total.requests.saturating_add(row.requests);
        total.rows.push(row);
    }
    total.tokens = total.input.saturating_add(total.output);
    total
}

/// 窗口下界（本地日历；空串 = 不限）。与库 `totals` 同口径 ——
///
/// ⛔ 两处各算各的 cutoff 是分叉之源：将来一边改口径另一边静默错。
/// 抽出来共用本来最干净，但库函数签名已定（`totals(days)` 内算），
/// 这里只做「读侧展示」，重复三行比改库签名便宜且无风险。差异写死在这句注释里。
fn usage_cutoff(days: u64) -> String {
    if days == 0 {
        return String::new();
    }
    let mut date = chrono::Local::now().date_naive();
    for _ in 1..days {
        date = date.pred_opt().unwrap_or(date);
    }
    date.format("%Y-%m-%d").to_string()
}

/// 用量汇总体。
#[derive(Debug, Clone, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub struct UsageSummary {
    pub days: u64,
    pub input: u64,
    pub cached: u64,
    pub written: u64,
    pub output: u64,
    pub requests: u64,
    pub tokens: u64,
    pub rows: Vec<UsageRow>,
}
///
/// ⛔ 空串与 None 必须同义：前端 `sel` 为 null 时有时传缺席有时传 `""`
/// （JSON 里 `undefined` 字段会被整个丢掉），两条路必须同归。
#[cfg(test)]
mod convo_id_canonical_tests {
    use super::normalize_convo_id;

    /// Atlas `acpSessionId` 契约的可执行形态：
    /// **id 只有一个规范化口径**，且 **空 id 必须被拒**。
    #[test]
    fn canonical_form_is_stable_and_whitespace_is_rejected_as_empty() {
        // 规范化后**幂等**：反复调用不再变化（这是「单一真源」的判据）
        assert_eq!(normalize_convo_id(Some("c0")).as_deref(), Some("c0"));
        assert_eq!(
            normalize_convo_id(Some("c0")).as_deref(),
            normalize_convo_id(normalize_convo_id(Some("c0")).as_deref()).as_deref(),
            "⭐⭐ 规范化必须幂等"
        );
        // 带空白 ⇒ 收敛到同一个规范值（与写路径同口径 ⇒ 不再静默丢消息）
        assert_eq!(normalize_convo_id(Some("  c0 ")).as_deref(), Some("c0"));
        assert_eq!(
            normalize_convo_id(Some("  c0 ")).as_deref(),
            normalize_convo_id(Some("c0")).as_deref(),
            "⭐⭐ 带空白与不带空白必须收敛到**同一** id（⭐⭐ 否则读不到写进去的消息）"
        );
        // 空 / 纯空白 / 缺席 ⇒ 一律 None（改前 `.trim()` 会让空串去查库）
        assert_eq!(normalize_convo_id(Some("")), None);
        assert_eq!(normalize_convo_id(Some("   ")), None);
        assert_eq!(normalize_convo_id(None), None);
    }
}

fn normalize_convo_arg(convo_id: Option<String>) -> Option<String> {
    normalize_convo_id(convo_id.as_deref())
}

/// **会话 id 的唯一规范化入口**（2026-10-04）。
///
/// **为什么必须有唯一入口**（对标 Atlas 的 `acpSessionId` 契约）：
/// Atlas 原文：「`acpSessionId` is the single source of truth. It's both
/// the wire session id and the filename stem … **Code that reconstructs
/// or transforms this id is a bug.**」
///
/// 改前本文件有 **3 处各自散写 `convo_id.trim()`**
/// （`:567` 列表、`:622` 分页、`:489` Option 包装），而
/// **写库路径用的是未经规范化的原值** ⇒ **读写两侧规范化不一致**：
/// 一个带首尾空白的 id ⇒ **写入 `c0`，读取 `c0`**
/// ⇒ **消息静默消失，且没有任何报错**。
///
/// 收敛后：**所有读路径都走这一个函数**，与写路径同一口径。
fn normalize_convo_id(raw: Option<&str>) -> Option<String> {
    let t = raw?.trim();
    if t.is_empty() {
        None
    } else {
        Some(t.to_owned())
    }
}

/// 记忆视图（`neobot_memory_list` 返回值）。
///
/// 一并给出 `bytes`/`cap`/`revisions`：只给行列表的话，用户撞上 8KiB 上限时
/// 只会看到「记不进去了」而不知道为什么（不可解释的失败＝没有失败原因）。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "snake_case")]
pub struct MemoryView {
    pub lines: Vec<String>,
    pub bytes: usize,
    pub cap: usize,
    pub revisions: usize,
}

/// `neobot_memory_list() -> MemoryView`
///
/// 读跨会话记忆（`MEMORY.md`，逐轮注入 system prompt 尾部）。
/// 历史损坏 = Err —— 与 `memory undo` 同一口径：坏历史不静默当空。
#[tauri::command]
pub fn neobot_memory_list() -> Result<MemoryView, String> {
    memory_view(&data_dir()?)
}

/// 记忆视图纯函数（逻辑可测，不碰真实 HOME）。
fn memory_view(data_dir: &std::path::Path) -> Result<MemoryView, String> {
    use neotrix_neobot::nt_memory;
    let text = nt_memory::read_memory(data_dir);
    Ok(MemoryView {
        lines: text.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_owned).collect(),
        bytes: text.len(),
        cap: nt_memory::MEMORY_CAP,
        revisions: nt_memory::memory_revisions(data_dir)
            .map(|r| r.len())
            .map_err(|e| format!("读记忆历史失败：{e}"))?,
    })
}

/// `neobot_memory_add(text) -> bool`（`true` = 记下；`false` = 已有这行）
///
/// 秘密律仍在库侧生效（含密钥行拒绝），这里不重复实现一遍。
#[tauri::command]
pub fn neobot_memory_add(text: String) -> Result<bool, String> {
    neotrix_neobot::nt_memory::append_memory(&data_dir()?, &text).map_err(|e| e.to_string())
}

/// `neobot_memory_undo() -> bool`（`true` = 撤了一版；`false` = 无可撤）
#[tauri::command]
pub fn neobot_memory_undo() -> Result<bool, String> {
    neotrix_neobot::nt_memory::memory_undo(&data_dir()?)
        .map(|restored| restored.is_some())
        .map_err(|e| e.to_string())
}

/// 会话存在性校验。`None` 由 `get_conversation` 表达「不存在」——
///
/// ⛔ 不存在必须 Err 而不是「顺手建一个」：自动建会让打错 id 的调用
/// 在库里留下一个永远没人打开的空会话，而调用方以为发出去了。
fn check_convo_exists(store: &NeobotStore, id: &str) -> Result<(), String> {
    let found = store.get_conversation(id).map_err(|e| e.to_string())?;
    if found.is_none() {
        return Err(format!("会话不存在：{id}"));
    }
    Ok(())
}

// 2026-10-04 **删除** `neobot_convo_messages`（**全量**读历史）。
//
// ⛔ **为什么删**（由 `nt_api_contract.py` 的 B 项抓出，非人工排查）：
// ① **零调用方**：自持交付树 `neobot-ui/` 只在**注释**里提到它
//      （`:99`、`:213`），真实调用已全部改走 `_page`。
// ② **与 `neobot_convo_messages_page` 语义重叠** ⇒ 两条路径
//      **必然分叉**（这正是「同一语义两个真源」的病根）。
// ③ 它的存在本身就是 `70a592df`「建成未用」的残留物：
//      库层的分页函数早已存在，而命令层与界面层**三层都缺接线**
//      （该 commit 注释原文），接完之后这条全量命令就该退场。
//
// **留着的代价是可证的**：`nt_api_contract.py` 报「已注册但契约表无条目」
// ⇒ **门会红**；而若把它写进契约表 ⇒ 契约表开始**描述一个没人用的能力**
// ⇒ 「UI 无从得知，文档与现实分叉」（门原文）。
// ⇒ 两个方向都不对 ⇒ **删除是唯一自洽解**。
//
// 保留 `list_messages` 库函数本身（库层测试仍在用，⛔ 不动库 API）。
// 唯一真源：**`neobot_convo_messages_page`**（分页，有界，治长会话）。

/// 分页拉取一页消息（**增量式**，治长会话一次性全量渲染）。
///
/// `neobot_convo_messages_page(convo_id, before_seq, limit) -> MessagePage`
///
/// ## 为什么加这条（2026-10-03 实测的「建成未用」第三实例）
/// `NeobotStore::list_messages_page`（`nt_store_messages.rs:137`）早已存在，
/// 且有 `created_at` 并列/不漏不重测试，但**全仓消费者只有它自己**
/// ⇒ 命令层只有全量的 `neobot_convo_messages`，界面 `:542` 也是一次性全量拉取。
/// ⇒ 三层都缺接线，长会话会把整段历史一次性塞进 DOM。
///
/// ## 为什么用**新命令**而不是改 `neobot_convo_messages` 的签名
/// ⛔ 改既有命令会破坏 UI 的 `invoke<ChatMessage[]>`（返回类型变了）
/// ⇒ **加法式**新增，旧路径保持可用 ⇒ 界面可**渐进**切换。
///
/// ## 游标语义（实测 store 层）
/// `after_seq` 是 `messages.seq`，即 SQLite `rowid`（`a0243425` 起）
/// ⇒ **按 seq 严格递增翻页**，⛔ 不用 `created_at`（同秒消息会并列漏掉）。
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MessagePage {
    /// 本页消息（时间正序，与 `neobot_convo_messages` 一致）
    pub messages: Vec<neotrix_neobot::nt_store::ChatMessage>,
    /// 是否还有更早的消息（用 `limit + 1` 探测，见实现）
    pub has_more: bool,
    /// 下一页游标：把本页**最小** `seq` 回传（继续往更早翻）
    pub next_seq: Option<i64>,
}

/// 分页整形（**生产与测试共用同一份**）。
///
/// 刻意抽成自由函数：否则测试会复制一份逻辑，
/// **测的就不是命令真正跑的那段代码**（本日已在
/// `neobot-check-emergence.mjs` 上踩过「自测重写正则 ⇒ 假通过」的同型坑）。
fn shape_page(
    mut probe: Vec<neotrix_neobot::nt_store::ChatMessage>,
    take: i64,
) -> MessagePage {
    // 多取 1 条 ⇒ 有余量即「还有更早的」
    let has_more = probe.len() as i64 > take;
    probe.truncate(take as usize);
    // 游标 = 本页**最小** seq（消息正序 ⇒ 最后一条 seq 最小）
    let next_seq = probe.last().map(|m| m.seq).filter(|_| has_more);
    MessagePage { messages: probe, has_more, next_seq }
}

#[tauri::command]
pub fn neobot_convo_messages_page(
    convo_id: String,
    before_seq: Option<i64>,
    limit: Option<i64>,
) -> Result<MessagePage, String> {
    let store = open_store()?;
    // 同样走唯一入口 + 拒绝空 id（改前 `.trim()` 会让空串通过）
    let convo = normalize_convo_id(Some(convo_id.as_str()))
        .ok_or_else(|| "会话 id 为空".to_string())?;
    // 夹紧 limit：⛔ 不接受 0/负数（会让 `has_more` 探测失真），
    // ⛔ 也不接受超大值（界面 bug 不该拖垮库）。
    let take = limit.unwrap_or(200).clamp(1, 1000);
    // 多取 1 条用于探测 has_more ⇒ 界面不需要知道「怎么算还有没有」
    let probe = store
        .list_messages_page(&convo, before_seq, take + 1)
        .map_err(|e| e.to_string())?;
    Ok(shape_page(probe, take))
}

/// `neobot_run_list(convo_id?, limit?) -> RunListView`
///
/// 列轨迹（= 跑过哪些轮次）。**`convo_id` 缺席 = 全部会话** ——
/// 与 `neobot_convo_messages_page` 不同：那条**必须**给会话
/// （消息分页需要一个确定的容器），而轨迹页允许「先看全部、再点进某个会话」，
/// 强制给 id 等于让界面必须先选中会话才能查一次账。
///
/// ⛔ 「读不到」是 `Err`，「真的没有」是 `Ok` 且 `runs` 为空 ——
///    界面把两者说成同一句话，用户就会以为「这个功能是空的」。
///
/// ⚠️ **本视图刻意不含费用/token/耗时**：库 `ledger` 表不以 `task_id` 为键
///    （见 `nt_run_trace` 模块头不变量 2），按时间窗摊到某轮是**猜**。
///    界面要数字走 `neobot_usage_summary`（`usage.json` 的按天账）。
#[tauri::command]
pub fn neobot_run_list(
    convo_id: Option<String>,
    limit: Option<i64>,
) -> Result<RunListView, String> {
    // ⛔ 同样走唯一规范化入口：带首尾空白的 id 必须与写路径同一口径
    //    （否则「写了 `c1`、读 ` c1 `」⇒ 轨迹页显示「没有跑过」）。
    let convo = normalize_convo_arg(convo_id);
    let store = open_store()?;
    run_list(&store, convo.as_deref(), limit.unwrap_or(0))
        .map_err(|e| format!("读取轨迹列表失败：{e}"))
}

/// `neobot_run_trace(task_id) -> RunTraceView`
///
/// 取一轮的完整轨迹（每一步 + 改了哪些文件）。
///
/// ⛔ 不存在的 `task_id` 是 **Err**，不是「空轨迹页」—— 空页同时意味着
///    「存在但没记录」，而那说明读口坏了；两种都渲染成空白是本仓最贵的那类假绿。
#[tauri::command]
pub fn neobot_run_trace(task_id: String) -> Result<RunTraceView, String> {
    // 复用库侧的规范化（trim + 空串拒绝），**不**自己 `trim()`：
    // 已有两处规范化入口就是本文件栽过的坑（`normalize_convo_id` 的注释）。
    let store = open_store()?;
    run_trace(&store, task_id.trim())
        .map_err(|e| format!("读取轨迹失败：{e}"))
}

/// 骨架下发给界面的面板事件名。前端 `listen` 同一个名字。
pub const PANEL_EVENT: &str = "neobot:panel";

/// 应用状态：面板注册表。**由骨架持有，界面只能报 id。**
#[derive(Default)]
pub struct AppState {
    pub panels: std::sync::Mutex<Registry>,
}

// ── AppState 的方法：真正的逻辑放这里 ──────────────────────────
//
// 为什么拆开：Tauri 的 `tauri::State<'_, AppState>` 在 Tauri 运行时之外
// **构造不出来**，所以逻辑若写在 command 里就**无法单测** —— 而
// 「作答是否真的查了注册表」正是最该被测的一件事。
// command 退化成薄壳，方法可测。这与本仓既有的「可测命令层」约定一致。

impl AppState {
    /// 登记一块面板。返回候选集版本。
    pub fn publish(&self, panel: &Panel) -> Result<u64, String> {
        let version = panel.candidate_set_version;
        let mut reg = self
            .panels
            .lock()
            .map_err(|_| "面板注册表锁中毒（此前有命令 panic）".to_owned())?;
        reg.publish(panel.clone()).map_err(|e| match e {
            PublishError::Invalid(why) => format!("面板非法：{why}"),
            PublishError::VersionWentBack { current, incoming } => {
                format!("候选集版本倒退（{incoming} < {current}）")
            }
        })?;
        Ok(version)
    }

    /// ⛔ 按 id 校验作答。**只收 answer** —— 基准由注册表持有。
    pub fn answer(&self, a: &Answer) -> Result<AnswerOutcome, String> {
        let reg = self
            .panels
            .lock()
            .map_err(|_| "面板注册表锁中毒（此前有命令 panic）".to_owned())?;
        Ok(reg.answer(a))
    }

    /// 清空。返回清掉了几块。
    pub fn clear(&self) -> Result<usize, String> {
        let mut reg = self
            .panels
            .lock()
            .map_err(|_| "面板注册表锁中毒（此前有命令 panic）".to_owned())?;
        let n = reg.len();
        *reg = Registry::new();
        Ok(n)
    }
}

/// `neobot_api_specs() -> ApiCatalog`
///
/// 契约全量清单。界面据此渲染「后端到底有什么」——
/// **前端是后端的可视化交互**，这句话的字面实现就是这条命令。
#[tauri::command]
pub fn neobot_api_specs() -> crate::api::ApiCatalog {
    crate::api::catalog()
}

/// `neobot_api_call(name, args) -> ApiCallResult`
///
/// 按名字分派。
///
/// ⛔ **未实现的不抛错，返回结构化说明。** 抛错的话，调用方看到的是
///    「这个命令不存在」和「这个命令存在但失败」**同一种东西** ——
///    缺口就永远隐性存在。返回 `{ ok: false, reason, status }` 之后，
///    界面能把「本仓不做」「还没做」「真出错」三态分开显示。
#[tauri::command]
pub fn neobot_api_call(
    name: String,
    args: Option<serde_json::Value>,
) -> Result<crate::api::ApiCallResult, String> {
    let _ = args; // 真正的分派留给各命令自己的实现；这里只做「状态查询」语义
    match crate::api::SPECS.iter().find(|s| s.name == name) {
        None => {
            if crate::api::UPSTREAM_UNLISTED.contains(&name.as_str()) {
                Ok(crate::api::ApiCallResult {
                    ok: false,
                    status: "unlisted".into(),
                    reason: format!(
                        "上游命令，已登记为未逐条展开：{name}。平台保证不漏，理由待补。"
                    ),
                    data: serde_json::Value::Null,
                })
            } else {
                // 真的不在契约里 ⇒ 这才是「不存在」，与上面两种必须可区分
                Err(format!("命令不在契约内：{name}"))
            }
        }
        Some(spec) if spec.status != crate::api::Status::Implemented => Ok(crate::api::ApiCallResult {
            ok: false,
            status: match spec.status {
                crate::api::Status::Stub => "stub".into(),
                crate::api::Status::Planned => "planned".into(),
                // ⛔ `Refused` 在这里也走不通路：它是**已注册**的，直接 invoke 会
                //    得到一句人话（比这里返回理由更好）。这里给同一状态是为了让
                //    「API 面板里点它」也不至于显示成一个不存在的命令。
                crate::api::Status::Refused => "refused".into(),
                crate::api::Status::Implemented => unreachable!("已在上层拦掉"),
            },
            reason: spec.note.to_owned(),
            data: serde_json::Value::Null,
        }),
        Some(spec) => Ok(crate::api::ApiCallResult {
            ok: true,
            status: "implemented".into(),
            reason: String::new(),
            data: serde_json::json!({ "hint": "已实现，请直接 invoke 该命令" , "name": spec.name }),
        }),
    }
}

/// `neobot_panel_publish(panel) -> u64`
///
/// 骨架下发一个决策面板：校验 → 登记 → 推给界面。
///
/// ⛔ 登记失败（面板非法/版本倒退）时**返回错误而不静默丢弃** ——
///    静默丢弃等于骨架以为自己发出了、界面永远等不到，表现为「卡住不动」，
///    而两端都没有报错。
#[tauri::command]
pub async fn neobot_panel_publish(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    panel: Panel,
) -> Result<u64, String> {
    let version = state.publish(&panel)?;
    // 推给界面。发不出去就报 —— 界面收不到与「面板没发」同样表现为无响应。
    tauri::Emitter::emit(&app, PANEL_EVENT, &panel)
        .map_err(|e| format!("推送面板到界面失败：{e}"))?;
    Ok(version)
}

/// `neobot_panel_answer(answer) -> AnswerOutcome`
///
/// ⚠️ **只收 answer，不收 panel。** 基准由 `AppState.panels` 持有。
///    旧签名让调用方一并传 panel，等于「被判定的一方自带基准」——
///    界面伪造一个同 id 的面板就能通过校验。这与 `ActorContext.resolvedBy`
///    是同一条纪律：**基准不能由被判定方提供。**
#[tauri::command]
pub fn neobot_panel_answer(
    state: tauri::State<'_, AppState>,
    answer: Answer,
) -> Result<AnswerOutcome, String> {
    state.answer(&answer)
}

/// `neobot_panel_clear() -> usize` —— 清空注册表。
///
/// 用途：切换会话。换会话不清的话，旧会话的面板仍可被作答 ——
/// 而作答会被记到新会话的流里，属于串台。
#[tauri::command]
pub fn neobot_panel_clear(state: tauri::State<'_, AppState>) -> Result<usize, String> {
    state.clear()
}

/// `neobot_surfaces() -> AssembledSurfaces` —— **宿主装配清单**（前端组件的唯一来源）。
///
/// # 这条命令解决的三处「有能力没接线」（2026-10-09 实测）
///
/// 1. `nt_sidebar::TabRegistry::register()` 生产零调用方 ⇒ 插件加不了页签。
/// 2. `nt_plugins::init()` 生产零调用方 ⇒ `data_dir/plugins/*.json` 从不被读。
/// 3. `neobot:panel` 前端零消费方 ⇒ `nt_panel.rs` 的不变量界面上看不见。
///
/// ⇒ 本命令在**一处**同时给出：可用组件清单 + 被拒组件及原因 + 宿主版本。
/// 界面上「为什么少了某个功能」从此有**单一答案**（与 `neobot_core_capabilities`
/// 同一哲学：真源在库侧，界面不再自己猜）。
///
/// # 为什么不缓存
///
/// 每次现装配。缓存一份清单必然引入「缓存与真源漂移」，而本仓目前没有让这个
/// 缺陷可判的机制（Captain_Who §4「内存 store 只用于降延迟或失效通知」的同律）。
/// 成本是 4 条声明 + 一次目录扫描，可忽略。
#[tauri::command]
pub fn neobot_surfaces() -> Result<neotrix_neobot::nt_surface::AssembledSurfaces, String> {
    let dir = data_dir()?;
    let bound = neotrix_neobot::nt_surface::host_bound_needs();
    Ok(neotrix_neobot::nt_surface::assemble_with_plugins(&dir, bound))
}

/// 能力快照 —— 前端能力矩阵的**真源**。
///
/// 前端 `CapabilityRegistry` 目前先跑一份默认矩阵（`defaultCapabilities`）。
/// 这条命令存在的意义是：等它接上后，前端应改为**以此为准**，
/// 于是「界面为什么没有某个功能」有了单一答案，而不是两处默认值在猜。
#[derive(Serialize)]
pub struct CapabilitySnapshot {
    crystal_version: String,
    tool_count: usize,
    model: String,
    /// 前端要展示的完整路径，便于界面上「查看详情」。
    model_source: String,
}

#[tauri::command]
pub fn neobot_core_capabilities() -> Result<CapabilitySnapshot, String> {
    // base_url / token_env 走与 CLI 相同的解析；此处先走默认（空），
    // 等把 nt_config 的解析函数接进来再改。**已标注，不假装已对齐。**
    let info: CapabilitiesInfo = capabilities_or_default("", "");
    Ok(CapabilitySnapshot {
        crystal_version: info.crystal_version,
        tool_count: info.tool_count,
        model: info.model.clone(),
        model_source: info.model,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn data_dir_is_absolute() {
        // 只断言形状，不碰真实 HOME：CI 里 HOME 可能是别的值。
        let dir = data_dir().expect("data_dir");
        assert!(dir.is_absolute(), "数据目录必须是绝对路径");
        assert!(dir.ends_with(".neobot"), "数据目录名不对：{dir:?}");
    }

    #[test]
    fn group_creation_rejects_empty_title() {
        // 库的 create_conversation 自带这条校验；这里确认错误能变成
        // **可展示的中文**而不是裸的 Err Debug 输出。
        let store = NeobotStore::open(":memory:").expect("内存库");
        let err = store
            .create_conversation("group", "  ", &[])
            .expect_err("空标题必须被拒");
        let msg = err.to_string();
        assert!(!msg.is_empty(), "错误不能是空串");
    }

    #[test]
    fn group_creation_rejects_bad_kind() {
        let store = NeobotStore::open(":memory:").expect("内存库");
        assert!(
            store.create_conversation("party", "x", &[]).is_err(),
            "未知 kind 必须被拒"
        );
    }
}

#[cfg(test)]
mod panel_state_tests {
    use super::*;
    use neotrix_neobot::nt_panel::{
        Answer, AnswerOutcome, Mode, Panel, PanelKind, PanelOption, Reject, Source,
    };

    fn src(t: &str) -> Source {
        Source { title: t.to_owned(), url: format!("https://example.com/{t}") }
    }

    fn panel(version: u64) -> Panel {
        Panel {
            id: "p1".into(),
            thread_id: "t1".into(),
            turn_id: "tu1".into(),
            candidate_set_version: version,
            kind: PanelKind::Comparison,
            title: "选哪个".into(),
            mode: Mode::Live,
            options: vec![
                PanelOption { id: "a".into(), label: "A".into(), details: vec![], sources: vec![src("a")] },
                PanelOption { id: "b".into(), label: "B".into(), details: vec![], sources: vec![src("b")] },
            ],
        }
    }

    fn answer(v: u64) -> Answer {
        Answer { panel_id: "p1".into(), option_id: "a".into(), candidate_set_version: v }
    }

    #[test]
    fn 登记后作答走注册表() {
        let st = AppState::default();
        assert_eq!(st.publish(&panel(1)), Ok(1));
        assert_eq!(st.answer(&answer(1)), Ok(AnswerOutcome::Accepted));
    }

    /// ⛔ 这条是「面板基准改由骨架持有」这个改动的**核心断言**。
    ///    在 command 层（不是库层）再验一次：Tauri 薄壳**没有偷偷**加回
    ///    「接受界面传来的 panel」这条路。
    #[test]
    fn command层也不能接受界面自带的面板() {
        // 状态是空的 ⇒ 无论界面怎么说，都得拒
        let st = AppState::default();
        assert_eq!(
            st.answer(&answer(1)),
            Ok(AnswerOutcome::Rejected(Reject::NoSuchPanel)),
            "注册表为空时必须拒 —— 界面无从提供基准"
        );
    }

    #[test]
    fn 换批后旧版本作答被拒() {
        let st = AppState::default();
        st.publish(&panel(1)).unwrap();
        st.publish(&panel(2)).unwrap();
        assert_eq!(
            st.answer(&answer(1)),
            Ok(AnswerOutcome::Rejected(Reject::Stale { current: 2, answered: 1 }))
        );
        assert_eq!(st.answer(&answer(2)), Ok(AnswerOutcome::Accepted));
    }

    #[test]
    fn 版本倒退不污染注册表() {
        let st = AppState::default();
        st.publish(&panel(2)).unwrap();
        assert!(matches!(
            st.publish(&panel(1)),
            Err(ref e) if e.contains("版本倒退")
        ));
        // 倒退被拒后，v2 仍在
        assert_eq!(st.answer(&answer(2)), Ok(AnswerOutcome::Accepted));
    }

    #[test]
    fn 非法面板不登记() {
        let st = AppState::default();
        let mut p = panel(1);
        p.options[0].sources.clear();
        assert!(st.publish(&p).is_err());
        assert_eq!(
            st.answer(&answer(1)),
            Ok(AnswerOutcome::Rejected(Reject::NoSuchPanel)),
            "被拒的面板不该留下任何可作答的基准"
        );
    }

    #[test]
    fn 换会话清空后旧面板不可答() {
        // 不清的危害：作答会被记到**新**会话的流里（串台）。
        let st = AppState::default();
        st.publish(&panel(1)).unwrap();
        assert_eq!(st.clear(), Ok(1));
        assert_eq!(st.answer(&answer(1)), Ok(AnswerOutcome::Rejected(Reject::NoSuchPanel)));
        assert_eq!(st.clear(), Ok(0), "再清应是 0，不该报错");
    }

    #[test]
    fn 演示面板必须标Sample() {
        // 合成的东西标 Live 就是谎报。
        assert_eq!(demo_panel().mode, Mode::Sample);
        assert!(matches!(demo_panel().mode, Mode::Sample));
    }

    #[test]
    fn 演示面板能被注册表接受() {
        let st = AppState::default();
        // 走与真实骨架完全相同的那条路 —— 它不是后门。
        assert!(st.publish(&demo_panel()).is_ok());
    }

    #[test]
    fn PublishError两个变体都有文案() {
        // 门只抓到「Invalid」；这条确保「版本倒退」也有可读文案，
        // 否则界面上会显示一个裸的枚举名。
        let st = AppState::default();
        st.publish(&panel(2)).unwrap();
        let e = st.publish(&panel(1)).unwrap_err();
        assert!(e.contains("倒退"), "实际文案：{e}");
        let mut bad = panel(1);
        bad.options[0].sources.clear();
        assert!(st.publish(&bad).unwrap_err().contains("非法"));
    }
}

#[cfg(test)]
mod convo_list_tests {
    use super::*;

    /// 真实 store 往返：建会话 → 读列表 → 成员。
    ///
    /// ⛔ 这条测试**必须**用真 `NeobotStore`，不能用 mock。
    ///    上一轮的 `MOCK_ITEMS` 之所以能长期冒充真实列表，正是因为
    ///    **没有任何测试跨越过 store** —— mock 和真数据各自绿，
    ///    而两者对不上这件事，只有真 store 才看得出来。
    fn temp_store() -> (tempdir::TempDir, NeobotStore) {
        let d = tempdir::TempDir::new("nb-convo").expect("临时目录");
        let store = NeobotStore::open(d.path().join("nb.db").to_str().unwrap()).expect("开库");
        (d, store)
    }

    /// store 强制成员外键：`create_conversation` 遇到不存在的成员会报
    /// `no such member`。这是**对的设计**（防止会话里挂着幽灵成员），
    /// 但第一版测试直接塞成员名单就炸了 —— 说明这条约束以前没人测过，
    /// 因为界面用的是 `MOCK_MEMBERS`，根本不经过 store。
    fn store_with_members() -> (tempdir::TempDir, NeobotStore) {
        let (d, store) = temp_store();
        for m in ["neo", "ada", "lin"] {
            // kind 只认 human|agent（store 有校验）。第一版我写 "person"
            // 被拒 —— 这条校验以前也没被测过，同属「界面走 mock 所以没碰到」。
            store.upsert_member(m, "human").expect("登记成员");
        }
        (d, store)
    }

    #[test]
    fn 建的会话能被列表读到() {
        let (_d, store) = store_with_members();
        let id = store.create_conversation("group", "发布值班", &["neo".into(), "ada".into()]).unwrap();
        let list = store.list_conversations().unwrap();
        assert_eq!(list.len(), 1, "刚建的会话必须出现在列表里");
        assert_eq!(list[0].id, id);
        assert_eq!(list[0].title, "发布值班");
        assert_eq!(list[0].kind, "group");
    }

    /// 这条约束以前没被测过（界面用 MOCK_MEMBERS，压根不走 store）。
    /// 补上，免得后人以为「塞名单就行」。
    #[test]
    fn 成员必须先存在() {
        let (_d, store) = temp_store();
        let e = store
            .create_conversation("group", "t", &["幽灵".into()])
            .expect_err("不存在的成员必须被拒");
        assert!(e.to_string().contains("no such member"), "实际：{e}");
    }

    #[test]
    fn 命令体在空库时返回空列表() {
        // 走命令的**同一个**函数。界面据此显示「还没有会话」；
        // 若这里返回 Err，界面显示「读失败」——对用户是两种处境。
        let (_d, store) = temp_store();
        assert!(project_convos(&store).expect("空库不该报错").is_empty());
    }

    #[test]
    fn 命令体不漏掉刚建的会话() {
        // MOCK_ITEMS 那个病的直接反证：建了会话，列表里必须看得到。
        let (_d, store) = store_with_members();
        store.create_conversation("group", "发布值班", &["neo".into()]).unwrap();
        let v = project_convos(&store).expect("读列表");
        assert_eq!(v.len(), 1, "建的会话必须出现在列表里");
        assert_eq!(v[0].title, "发布值班");
    }

    #[test]
    fn 空库时列表为空而不是报错() {
        // 界面据此显示「还没有会话」。若这里报错，界面就会显示「读失败」，
        // 两者对用户是两种完全不同的处境。
        let (_d, store) = temp_store();
        assert!(store.list_conversations().unwrap().is_empty());
    }

    #[test]
    fn 投影不泄漏store内部字段() {
        // ConvoView 刻意不含 created_at / origin / parent_id。
        // 直接透传 Conversation 会让 store 结构变成前端隐式契约 ——
        // 之后改一行 SQL 就要同步改 TS 类型，而没有任何门会提醒。
        let (_d, store) = store_with_members();
        store.create_conversation("dm", "与 ada", &["neo".into()]).unwrap();
        let c = store.list_conversations().unwrap().remove(0);
        let v = ConvoView {
            id: c.id, kind: c.kind, title: c.title, members: c.members,
            task_count: c.task_count, last_active: c.last_active,
            muted: c.muted, unread: c.unread,
        };
        let json = serde_json::to_value(&v).unwrap();
        let keys: Vec<&str> = json.as_object().unwrap().keys().map(|s| s.as_str()).collect();
        for leaked in ["created_at", "origin", "parent_id"] {
            assert!(!keys.contains(&leaked), "投影泄漏了 {leaked}：{keys:?}");
        }
        // 字段名是 snake_case（serde 声明），不是 Rust 的 camelCase
        assert!(keys.contains(&"last_active") && keys.contains(&"task_count"));
    }

    #[test]
    fn 投影可序列化往返() {
        let v = ConvoView {
            id: "c1".into(), kind: "group".into(), title: "t".into(),
            members: vec!["a".into()], task_count: 3, last_active: "2026-09-30T10:00:00Z".into(),
            muted: false, unread: 2,
        };
        let s = serde_json::to_string(&v).unwrap();
        assert!(s.contains("\"last_active\""), "实际：{s}");
        assert!(s.contains("\"task_count\":3"), "实际：{s}");
    }
}

#[cfg(test)]
mod send_tests {
    use super::*;

    fn temp_store() -> (tempdir::TempDir, NeobotStore) {
        let d = tempdir::TempDir::new("nb-send").expect("临时目录");
        let store = NeobotStore::open(d.path().join("nb.db").to_str().unwrap()).expect("开库");
        (d, store)
    }

    #[test]
    fn 空串与缺席同义() {
        assert_eq!(normalize_convo_arg(None), None);
        assert_eq!(normalize_convo_arg(Some("".into())), None);
        assert_eq!(normalize_convo_arg(Some("   ".into())), None);
        assert_eq!(normalize_convo_arg(Some(" c1 ".into())), Some("c1".into()));
    }

    #[test]
    fn 不存在的会话不让发() {
        let (_d, store) = temp_store();
        assert!(check_convo_exists(&store, "ghost").is_err());
    }

    #[test]
    fn 记忆视图给出容量与历史数() {
        use neotrix_neobot::nt_memory;
        let dir = tempdir::TempDir::new("nb-memview").expect("临时目录");
        let d = dir.path();
        // 初始：无行、无历史（bytes 0，因为文件不存在）。
        let v0 = memory_view(d).expect("读");
        assert!(v0.lines.is_empty());
        assert_eq!(v0.bytes, 0);
        assert_eq!(v0.revisions, 0);
        assert_eq!(v0.cap, nt_memory::MEMORY_CAP);
        nt_memory::append_memory(d, "喜欢深色模式").expect("记");
        nt_memory::append_memory(d, "用 pnpm").expect("记");
        let v = memory_view(d).expect("读");
        assert_eq!(v.lines, vec!["喜欢深色模式", "用 pnpm"]);
        assert!(v.bytes > 0);
        // 两次 append = 两条历史（含首次写入前的空版）。
        assert_eq!(v.revisions, 2);
        // 坏历史 = Err（不静默当空）。
        std::fs::write(nt_memory::memory_history_path(d), "{断的\n").expect("造坏行");
        assert!(memory_view(d).is_err());
    }

    #[test]
    fn 记忆视图滤掉空行但容量算原文() {
        use neotrix_neobot::nt_memory;
        let dir = tempdir::TempDir::new("nb-memview2").expect("临时目录");
        let d = dir.path();
        std::fs::write(nt_memory::memory_path(d), "  a  \n\n\n  b\n").expect("造");
        let v = memory_view(d).expect("读");
        // 行是 trim 后的非空行；bytes 是原文长度（容量按原文算，不是按行数）。
        assert_eq!(v.lines, vec!["a", "b"]);
        assert_eq!(v.bytes, "  a  \n\n\n  b\n".len());
    }

    #[test]
    fn 存在的会话放行且问答都能落库() {
        // ⛔ 这条不断言 agent_run（那会真跑一轮）：只验「落库这半边」。
        //    跑轮由库侧测试覆盖；这里守的是「存在性校验 + 消息表往返」。
        let (_d, store) = temp_store();
        store.upsert_member("neo", "human").expect("成员");
        let id = store.create_conversation("group", "t", &["neo".into()]).expect("会话");
        check_convo_exists(&store, &id).expect("存在必须放行");
        store.append_message(&id, "user", "hi").expect("问落库");
        store.append_message(&id, "assistant", "在").expect("答落库");
        let v = store.list_messages(&id).expect("读回");
        assert_eq!(v.len(), 2);
        assert_eq!(v[0].role, "user");
    }

    fn result_with(model: &str, prompt: i64, completion: i64) -> AgentRunResult {
        AgentRunResult {
            status: "ok".into(),
            output: "o".into(),
            trace: Vec::new(),
            model_used: model.into(),
            mode: "passthrough".into(),
            tools: Vec::new(),
            usage: Some(neotrix_neobot::nt_types::TokenUsage {
                prompt_tokens: prompt,
                completion_tokens: completion,
                cost_usd: 0.0,
            }),
        }
    }

    #[test]
    fn provider按模型精确命中否则unknown() {
        let (_d, store) = temp_store();
        // 空库、无模型 —— 都是 unknown，不猜。
        assert_eq!(resolve_provider(&store, ""), "unknown");
        assert_eq!(resolve_provider(&store, "qwen-plus"), "unknown");
        store
            .upsert_provider(&neotrix_neobot::nt_provider::Provider {
                name: "Qwen".into(),
                base_url: "https://x.dev/v1".into(),
                key_env: "QWEN_API_KEY".into(),
                model: "qwen-plus".into(),
                enabled: true,
            })
            .expect("provider");
        // 命中且归并小写；未命中仍 unknown。
        assert_eq!(resolve_provider(&store, "qwen-plus"), "qwen");
        assert_eq!(resolve_provider(&store, "gpt-x"), "unknown");
    }

    #[test]
    fn 用量落库往返与空跳过() {
        use neotrix_neobot::nt_cost::UsageLedger;
        let dir = tempdir::TempDir::new("nb-usage").expect("临时目录");
        let path = usage_file(dir.path());
        assert_eq!(path.file_name().unwrap(), "usage.json");
        // 有数即记。
        record_send_usage(dir.path(), &result_with("qwen-plus", 100, 50));
        let back = UsageLedger::load(&path).expect("读回");
        assert_eq!(back.totals(0).input, 100);
        assert_eq!(back.totals(0).output, 50);
        // 无数无模型即跳过（不报错、不建行）。
        let empty = AgentRunResult {
            status: "ok".into(),
            output: "o".into(),
            trace: Vec::new(),
            model_used: String::new(),
            mode: "passthrough".into(),
            tools: Vec::new(),
            usage: None,
        };
        record_send_usage(dir.path(), &empty);
        let back2 = UsageLedger::load(&path).expect("读回");
        assert_eq!(back2.totals(0).requests, 1);
    }

    fn usage_ledger_two_days() -> neotrix_neobot::nt_cost::UsageLedger {
        use neotrix_neobot::nt_cost::{DayUsage, UsageLedger};
        let mut ledger = UsageLedger::default();
        ledger
            .record("deepseek", "deepseek-chat", Some("DeepSeek"), 100, 10, 0, 50)
            .expect("记今天");
        let yesterday = chrono::Local::now()
            .date_naive()
            .pred_opt()
            .unwrap()
            .format("%Y-%m-%d")
            .to_string();
        ledger.days.entry(yesterday).or_default().insert(
            "qwen|qwen-plus".to_owned(),
            DayUsage { input: 20, cached: 0, written: 0, output: 5, requests: 1 },
        );
        ledger
    }

    #[test]
    fn 汇总窗口与分行正确() {
        let ledger = usage_ledger_two_days();
        // 今天一档只有 deepseek 行。
        let one = summarize_usage(&ledger, 1);
        assert_eq!(one.days, 1);
        assert_eq!(one.rows.len(), 1);
        assert_eq!(one.rows[0].id, "deepseek|deepseek-chat");
        assert_eq!(one.rows[0].name.as_deref(), Some("DeepSeek"));
        assert_eq!((one.input, one.output, one.requests), (100, 50, 1));
        assert_eq!(one.tokens, 150);
        // 两天两行都进。
        let all = summarize_usage(&ledger, 0);
        assert_eq!(all.rows.len(), 2);
        assert_eq!((all.input, all.output, all.requests), (120, 55, 2));
        // days 缺席即 0（有史以来），与显式 0 同义。
        assert_eq!(summarize_usage(&ledger, 0).tokens, all.tokens);
    }

    #[test]
    fn 超大days被钳制不转圈() {
        // ⛔ 窗口是逐天回退循环：u64::MAX 会转到天荒地老。
        // 命令层钳 3650，这里断言钳制后的汇总仍正常（不断言耗时，只断言正确）。
        let ledger = usage_ledger_two_days();
        let s = summarize_usage(&ledger, 3650);
        assert_eq!(s.tokens, 175);
    }
}

#[cfg(test)]
mod data_dir_tests {
    use super::*;

    /// ⚠️ 「设了 NEOBOT_DATA_DIR」那条**不在这里**。
    ///
    /// 上一版把它放在单元测试里，锁只串行了本模块的 3 条测试 ——
    /// 而另外 19 条（`open_store` 会间接调 `data_dir`）**并行跑**，
    /// 于是它们看见了我设的临时目录 ⇒ 3 条失败。
    ///
    /// ⇒ 改环境变量的测试必须**换进程**（`tests/data_dir_env.rs`）。
    ///    锁只能保护**自己那几条**，保护不了别人。
    #[test]
    fn 与库的配置口径一致() {
        // 同一环境下两边必须一致（防止将来有人又自己拼路径）。
        assert_eq!(
            data_dir().expect("桌面端"),
            neotrix_neobot::NeobotConfig::from_env().expect("库侧").data_dir
        );
    }

    #[test]
    fn 未设时落在家目录下的点neobot() {
        if std::env::var("NEOBOT_DATA_DIR").is_ok() {
            eprintln!("跳过：外部已设 NEOBOT_DATA_DIR");
            return;
        }
        let d = data_dir().expect("解析");
        assert!(d.ends_with(".neobot"), "实际：{d:?}");
    }

    // ════════════════════════════════════════════════════════════════
    // 分页命令的**纯逻辑**测试（2026-10-03）
    // 刻意**不**调 `open_store()`（它走全局 HOME）⇒ 测纯函数化后的分页整形。
    // ════════════════════════════════════════════════════════════════

    fn msg(seq: i64) -> neotrix_neobot::nt_store::ChatMessage {
        neotrix_neobot::nt_store::ChatMessage {
            seq,
            id: format!("m{seq}"),
            convo_id: "c1".into(),
            role: "assistant".into(),
            text: format!("body {seq}"),
            created_at: "2026-10-03T00:00:00Z".into(),
            // ⭐ 2026-10-09 补：字段由他窗提交 `93f779d2`（P6 messages.compaction_head_seq）
            //   加入 `ChatMessage`，而**本处未跟** ⇒ `neobot-desktop` **整个 crate 编译不过**
            //   （E0063 missing field）。该提交更新了 nt_store 内的构造点，
            //   ⛔ 漏了这个在 `apps/neobot-desktop` 里的**测试辅助函数**。
            //   取 `None`：本函数造的是**合成分页样本**，与压缩链无任何关联。
            //   ⚠️ 不是我的提交造成的，但**已提交状态**下它让整仓编译失败 ⇒ 谁先撞上谁修。
            //   核实过全仓 `nt_store::ChatMessage` 字面量，**仅此一处**漏。
            compaction_head_seq: None,
        }
    }

    /// `has_more` 探测正确：多取 1 条 ⇒ 有余量即 true
    #[test]
    fn 分页探测出还有更多() {
        let p = shape_page((1..=6).map(msg).collect(), 5);
        assert!(p.has_more, "6 条取 5 条 ⇒ 必须报告还有更多");
        assert_eq!(p.messages.len(), 5, "实际返回条数必须等于 limit");
    }

    /// 最后一页：`has_more=false` 且 **`next_seq` 必须为 None**
    /// （否则界面会拿着陈旧游标反复请求同一页 ⇒ 死循环）
    #[test]
    fn 最后一页无更多且游标为空() {
        let p = shape_page((1..=3).map(msg).collect(), 5);
        assert!(!p.has_more, "3 条取 5 条 ⇒ 没有更多");
        assert_eq!(p.next_seq, None, "无更多时不得回传游标，否则界面会死循环");
    }

    /// 游标 = 本页**最小** seq（正序 ⇒ 最后一条），不是最大
    /// —— 用错方向会让「加载更早」变成「加载更晚」，静默错误。
    #[test]
    fn 游标取本页最小seq() {
        let p = shape_page((1..=6).map(msg).collect(), 5);
        assert_eq!(p.next_seq, Some(5), "本页是 seq 1..5 ⇒ 游标应是 5（最小值）");
    }
}

#[cfg(test)]
mod run_trace_tests {
    use super::*;
    use neotrix_neobot::nt_types::{AgentTask, TaskStatus};

    fn temp_store() -> (tempdir::TempDir, NeobotStore) {
        let d = tempdir::TempDir::new("nb-trace").expect("临时目录");
        let store = NeobotStore::open(d.path().join("nb.db").to_str().unwrap()).expect("开库");
        (d, store)
    }

    fn seed(store: &NeobotStore, id: &str, convo: Option<&str>) {
        store
            .save_task(&AgentTask {
                id: id.to_owned(),
                title: format!("轮次 {id}"),
                status: TaskStatus::Done,
                created_at: "2026-10-07T00:00:00Z".to_owned(),
                updated_at: "2026-10-07T00:00:10Z".to_owned(),
                claimed_by: None,
                conversation_id: convo.map(str::to_owned),
                claimed_at: None,
                visibility: "team".to_owned(),
                lease_id: None,
                lease_until: None,
                attempts: 0,
                error: None,
            })
            .expect("存任务");
    }

    /// 契约门之外再加一道：**返回形状里不许出现费用/token 字段**。
    ///
    /// ⛔ 这是「不把账摊到某一轮」这条不变量的**序列化层**守卫。
    ///    库侧那条守的是结构体定义；这里守的是**真跑一遍后序列化出来的 JSON** ——
    ///    只有后者能抓住「有人给 `RunRow` 加了个 `#[serde(flatten)]` 的用量结构」
    ///    这种定义层看不出来的漂移。
    #[test]
    fn 轨迹列表不含用量字段() {
        let (_d, store) = temp_store();
        seed(&store, "t1", Some("c1"));
        let json = serde_json::to_string(&run_list(&store, Some("c1"), 0).expect("列"))
            .expect("序列化");
        for banned in ["cost", "token", "usd", "latency"] {
            assert!(!json.contains(banned), "轨迹视图泄漏出用量字段 `{banned}`：{json}");
        }
    }

    /// 真的按会话分流：别的会话的轮次不得串进本页。
    #[test]
    fn 轨迹列表按会话分流() {
        let (_d, store) = temp_store();
        seed(&store, "a", Some("c1"));
        seed(&store, "b", Some("c2"));
        let got = run_list(&store, Some("c1"), 0).expect("列").runs;
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].id, "a");
        // 缺席 convo = 全部（界面允许「先看全部」）。
        assert_eq!(run_list(&store, None, 0).expect("列").runs.len(), 2);
    }

    /// 单轮详情把步与文件改动一起取回；不存在的 id 是 Err。
    #[test]
    fn 单轮轨迹含步与改动且不存在时报错() {
        let (_d, store) = temp_store();
        seed(&store, "a", Some("c1"));
        store.add_step("a", 0, "bash", true, "ok").expect("步");
        let got = run_trace(&store, "a").expect("轨迹");
        assert_eq!(got.steps.len(), 1);
        assert_eq!(got.steps[0].tool, "bash");
        let err = run_trace(&store, "ghost").expect_err("不存在必须报错");
        assert!(err.to_string().contains("run not found"), "{err}");
    }

    /// 空范围 = `Ok` + 空，**不是** Err：界面把两者说成同一句话，
    /// 用户就会以为「这个功能是空的」而不是「这一段没跑过」。
    #[test]
    fn 空范围是空列表不是错误() {
        let (_d, store) = temp_store();
        let got = run_list(&store, Some("ghost"), 0).expect("空范围应当 Ok");
        assert!(got.runs.is_empty());
    }

    /// `RunSignal` 的三态字段纪律。
    ///
    /// ⛔ 这些断言看起来琐碎，但它们守的是「界面据此分色/分文案」的口径：
    ///    `started` 必须 `elapsed_ms == 0` 且 `trace` 为空（此刻还没有任何痕迹），
    ///    `failed` 必须**带** `error`。少了任一条，界面就会拿空串去显示
    ///    「失败原因：（空）」。
    #[test]
    fn 跑轮信号三态字段齐备() {
        let s = RunSignal::new("started", Some("c1"));
        assert_eq!(s.phase, "started");
        assert_eq!(s.convo_id.as_deref(), Some("c1"));
        assert_eq!(s.elapsed_ms, 0, "刚开始时耗时必须为 0（不是未知的 -1）");
        assert!(s.trace.is_empty(), "started 阶段不可能有执行痕迹");
        assert!(s.error.is_none());

        let mut f = RunSignal::new("failed", None);
        f.elapsed_ms = 1234;
        f.error = Some("core unpaired (pair first)".to_owned());
        let v = serde_json::to_value(&f).expect("序列化");
        assert_eq!(v["phase"], "failed");
        assert_eq!(v["elapsed_ms"], 1234);
        assert!(v["error"].is_string(), "failed 必须带原因：{v}");
        assert!(v["convo_id"].is_null(), "脱离会话手动跑时 convo 缺席：{v}");
        // ⛔ 载荷里**不许**出现 delta/token 字段 —— 见 RUN_EVENT 的注释
        //    （发一个造不出来的流就是对不存在能力的投机实现）。
        let text = v.to_string();
        for banned in ["delta", "chunk", "token"] {
            assert!(!text.contains(banned), "跑轮信号不许带 `{banned}` 字段：{text}");
        }
    }

    /// 耗时取自 `Instant`，单调且不回绕。
    #[test]
    fn 耗时用单调钟() {
        let t0 = std::time::Instant::now();
        std::thread::sleep(std::time::Duration::from_millis(12));
        let ms = elapsed_ms(t0);
        assert!(ms >= 10, "睡 12ms 后耗时应 >=10，实际 {ms}");
        assert!(i64::try_from(ms).is_ok(), "耗时必须落在 i64 内（不回绕）");
    }
}

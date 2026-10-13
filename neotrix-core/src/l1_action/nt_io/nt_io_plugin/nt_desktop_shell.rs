//! nt_desktop_shell — 桌面壳能力插件（mygo 熔炼，化为已有）
//!
//! 吸收源：`https://github.com/egoist/mygo`（MIT，2026-10-13 经
//! `raw.githubusercontent.com/.../main/LICENSE` 核实：`Copyright (c) 2026 MyGo contributors`）。
//! 取数方式：零克隆 `webfetch`（README + `app.go`/`ipc.go`/`channel.go`/`plugin.go`/
//! `modules.go`/`typescript.go`/`docs/README.md` 全文实读），⛔ 未取逐字代码 ——
//! mygo 是 Go 仓，本仓是 Rust；落地形态是「把它的**闭合纪律**做成 Rust 类型上的
//! 不变量」（与 `ABSORPTION-REA-2026-10-11.md` §5 同一熔炼姿势）。
//!
//! ## 熔炼出的六条纪律 → 本模块落点
//!
//! | mygo 机制（源码出处） | 纪律 | 本模块落点 | NeoTrix 既有挂载 |
//! |---|---|---|
//! | `app.go` `Application.Run/WhenReady/prepareQuit` | 主线程单次运行 + ready 队列 + 两阶段可否决退出 | `NtShellLifecycle` | `nt_io_desktop` 仅有签名器，无生命周期门 |
//! | `ipc.go` `Bind/bind/newMethod/handleCall` | 反射绑定校验（标识符/重名 panic）+ 非受信页拒绝 + panic 恢复 | `NtIpcRegistry::bind/dispatch` | `unified_cmd::tauri_catalog` 是静态清单，无运行时注册校验 |
//! | `ipc.go` `notBound` | 缺失方法必须区分「插件没装」与「方法没绑」 | `DispatchError::UnknownService/UnknownMethod` | 同上 |
//! | `channel.go` `channelWindow/maxClosedEarly` | 1MiB 背压窗 + 半窗 ack + 早关有界 1024 | `NtStreamChannel/NtChannelTable` | SSE 流无字节级背压原语 |
//! | `ipc.go` `NewEvent` | 事件名唯一 + `mygo:` 前缀保留 | `NtEventRegistry::declare`（保留 `nt:`） | `PluginEvent` 是固定枚举，不可声明式扩展 |
//! | `typescript.go` `WriteTypeScript` + `MYGO_GENERATE` | 内容不变不写盘（免 dev-server 重载）+ 生成模式直接退出 | `NtClientGen` + `NT_DESKTOP_GENERATE` | 前端 TS 客户端手写，无生成门 |
//! | `plugin.go` `Plugin/Use/isPluginName` | 双半插件（Go 服务 `plugin:<名>` + JS 包）+ 名规则 + 重复 panic + Setup 失败 panic | `NtDesktopPlugin`（`capability="desktop_shell"`）| `nt_io_plugin::PluginRegistry`（`load_batch` 原子回滚即 Setup 失败的承接语义）|
//!
//! ## 未接线项（REA fail-closed：没挂载点的不硬接）
//!
//! - mygo `ui` 原生 UI 工具包（GPU 绘制/flexbox/虚拟列表/读屏）：本仓无原生渲染域，
//!   硬接只会造零读点平行模块 ⇒ **拒绝**，记 design-only。
//! - OS webview 后端（WKWebView/WebKitGTK/WebView2）与窗口/菜单/托盘/对话框原生绑定：
//!   本仓桌面端已归档（`src-tauri/` 删，`crates/neotrix-neobot` 承接中），无对应工具链 ⇒ **拒绝**。
//! - mygo 官方插件 fetch/websocket/sqlite/updater/terminal/glass/game 的**领域实现**：
//!   我方已有对应物（`nt_io_web`/tokio-tungstenite/rusqlite/`updater_signing`/self-update）
//!   各自独立演进，只取「双半 + 名规则 + Setup」插件形态，不搬实现 ⇒ **降级**到形态层。
//! - 与 Go 侧的行为差异如实记录：`NtStreamChannel::send` 背压时返回
//!   `ChannelError::Backpressure` 而**不阻塞**（Go 侧主线程外阻塞等待；本模块无线程模型，
//!   阻塞等于引入挂起语义，fail-closed 选显式错误）。
//!
//! ## R-P79 生产消费者（同 session 接线）
//!
//! `builtin_desktop_shell_plugins()` 的产出被并入
//! `capability_plugins::builtin_capability_plugins()` ⇒ 经
//! `bin/ntcode.rs:229` 的 `global_registry().load_batch(...)` 进入生产注册表。
//! 消费侧按 `capability == "desktop_shell"` 取回（见 `capabilities_with`）。
#![forbid(unsafe_code)]

use super::{Plugin, PluginEvent};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};

// ─── 插件名规则（mygo `isPluginName` + 保留名，化为已有） ────────────────────

/// 保留名：本仓自有命名空间，他人不得占用（mygo 保留 `"mygo"`）。
pub const RESERVED_PLUGIN_NAME: &str = "neotrix";
/// 事件保留前缀（mygo 保留 `"mygo:"`）。
pub const RESERVED_EVENT_PREFIX: &str = "nt:";
/// 服务保留前缀（mygo 内部服务 `"mygo:window"` 经 `bind(..., internal=true)` 绕行）。
pub const RESERVED_SERVICE_PREFIX: &str = "nt:";

/// 校验桌面插件名：非空、全小写字母开头、余下为小写字母/数字/连字符。
/// mygo `isPluginName` 的 Rust 不变量形态；失败返回原因（供调用方如实上报）。
pub fn validate_plugin_name(name: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err("plugin name must not be empty".to_string());
    }
    let mut chars = name.chars();
    let first = chars.next().unwrap_or('?');
    if !first.is_ascii_lowercase() {
        return Err(format!(
            "plugin name {name:?} must start with a lowercase letter"
        ));
    }
    if !name
        .chars()
        .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    {
        return Err(format!(
            "plugin name {name:?} must be lowercase letters, digits and hyphens"
        ));
    }
    if name == RESERVED_PLUGIN_NAME {
        return Err(format!("plugin name {name:?} is reserved"));
    }
    Ok(())
}

/// 校验 IPC 服务/方法标识符（mygo `tsgen.IsIdentifier` 的对应物）。
pub fn is_identifier(name: &str) -> bool {
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => (),
        _ => return false,
    }
    name.chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '_')
}

// ─── 应用生命周期门（mygo `Application`，无窗口可测） ────────────────────────

/// 生命周期状态（mygo `running/ready/quitting` 三旗的显式状态机形态）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellState {
    Idle,
    Ready,
    Quitting,
    Stopped,
}

/// `request_quit` 的两阶段否决结果（mygo `prepareQuit`：before → 关窗 → will）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QuitOutcome {
    Proceed,
    PreventedBy(&'static str),
}

/// 桌面壳生命周期：单次运行 + ready 队列 + 两阶段可否决退出。
/// 纯状态机，不触线程/窗口（mygo 的主线程约束在本仓无对应物，显式不建模）。
pub struct NtShellLifecycle {
    state: ShellState,
    ready_queue: Vec<Box<dyn FnOnce() + Send>>,
    before_quit: Vec<Box<dyn Fn() -> bool + Send + Sync>>,
    will_quit: Vec<Box<dyn Fn() -> bool + Send + Sync>>,
    open_windows: u32,
    fired_ready: u32,
}

impl NtShellLifecycle {
    pub fn new() -> Self {
        Self {
            state: ShellState::Idle,
            ready_queue: Vec::new(),
            before_quit: Vec::new(),
            will_quit: Vec::new(),
            open_windows: 0,
            fired_ready: 0,
        }
    }

    pub fn state(&self) -> ShellState {
        self.state
    }

    pub fn open_windows(&self) -> u32 {
        self.open_windows
    }

    /// 对应 `App.Run` 的单次性：第二次调用即错（mygo 直接 panic，本模块返回 Err）。
    pub fn run_begin(&mut self) -> Result<(), String> {
        if self.state != ShellState::Idle {
            return Err("shell already running: Run called twice".to_string());
        }
        self.state = ShellState::Ready;
        Ok(())
    }

    /// 对应 `App.WhenReady`：未 ready 排队，已 ready 立即执行。
    pub fn when_ready(&mut self, cb: Box<dyn FnOnce() + Send>) {
        if self.state == ShellState::Ready {
            cb();
            self.fired_ready += 1;
        } else {
            self.ready_queue.push(cb);
        }
    }

    /// 对应 `appHandler.Ready`：排空队列（顺序 FIFO）。
    pub fn mark_ready(&mut self) -> u32 {
        let queued = std::mem::take(&mut self.ready_queue);
        let n = queued.len() as u32;
        for cb in queued {
            cb();
        }
        self.fired_ready += n;
        // mark_ready 本身即进入 Ready（Run 之前排队的回调在此被消费）。
        self.state = ShellState::Ready;
        n
    }

    pub fn fired_ready(&self) -> u32 {
        self.fired_ready
    }

    pub fn on_before_quit(&mut self, cb: Box<dyn Fn() -> bool + Send + Sync>) {
        self.before_quit.push(cb);
    }

    pub fn on_will_quit(&mut self, cb: Box<dyn Fn() -> bool + Send + Sync>) {
        self.will_quit.push(cb);
    }

    pub fn window_opened(&mut self) {
        self.open_windows = self.open_windows.saturating_add(1);
    }

    pub fn window_closed(&mut self) {
        self.open_windows = self.open_windows.saturating_sub(1);
    }

    /// 对应 `prepareQuit`：before 否决 → 关窗（计数清零）→ will 否决 → Quitting。
    /// 任一阶段返回 true（prevent）即停，不推进状态（fail-closed：没走完就不算可退）。
    pub fn request_quit(&mut self) -> QuitOutcome {
        if self.state == ShellState::Quitting || self.state == ShellState::Stopped {
            return QuitOutcome::PreventedBy("already-quitting");
        }
        for cb in &self.before_quit {
            if cb() {
                return QuitOutcome::PreventedBy("before-quit");
            }
        }
        // 关窗阶段：本模块无真实窗口，以计数清零建模（窗口级 OnClose 否决属 OS 域，未建模即未知）。
        self.open_windows = 0;
        for cb in &self.will_quit {
            if cb() {
                return QuitOutcome::PreventedBy("will-quit");
            }
        }
        self.state = ShellState::Quitting;
        QuitOutcome::Proceed
    }

    pub fn finish(&mut self) {
        self.state = ShellState::Stopped;
    }
}

impl Default for NtShellLifecycle {
    fn default() -> Self {
        Self::new()
    }
}

// ─── 类型化 IPC 注册表（mygo `Bind/bind/handleCall/notBound`） ───────────────

/// 方法规约：参数个数 + 是否仅受信页可调（mygo `PageOptions.TrustedOrigins` 门）。
#[derive(Debug, Clone)]
pub struct MethodSpec {
    pub name: String,
    pub param_count: usize,
    pub trusted_only: bool,
}

/// 分发失败：fail-closed，四个变体永不聚合成成功（REA 同源纪律）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DispatchError {
    /// 服务未知：提示先 Bind（mygo `notBound` 的「插件没装」分支）。
    UnknownService { service: String },
    /// 方法未知：附该服务已知方法表（mygo `notBound` 的「方法没绑」分支）。
    UnknownMethod { service: String, method: String, known: Vec<String> },
    /// 非受信调用方（mygo `handleCall` 的 trusted 门）。
    Untrusted { service: String, method: String },
    /// 参数个数不符。
    Arity { expected: usize, got: usize },
}

impl std::fmt::Display for DispatchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DispatchError::UnknownService { service } => write!(
                f,
                "method {service} is not bound: no such service (Bind it before Run)"
            ),
            DispatchError::UnknownMethod { service, method, known } => write!(
                f,
                "method {service}.{method} is not bound (known: {})",
                known.join(", ")
            ),
            DispatchError::Untrusted { service, method } => write!(
                f,
                "page is not allowed to call {service}.{method} (untrusted origin)"
            ),
            DispatchError::Arity { expected, got } => {
                write!(f, "invalid arguments: expected {expected}, got {got}")
            }
        }
    }
}

/// 分发成功回执（mygo `encodeReply` 的 `ok:true` 包络的类型化形态）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DispatchOk {
    pub service: String,
    pub method: String,
}

/// IPC 注册表：`service.method` → 规约。校验规则即 mygo `bind` 的 panic 点，
/// 在此全部改为返回 Err（生产代码禁 panic）。
#[derive(Debug, Default)]
pub struct NtIpcRegistry {
    services: HashMap<String, HashMap<String, MethodSpec>>,
}

impl NtIpcRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册一个方法。`internal=true` 仅用于 `nt:` 保留前缀的内部服务
    ///（mygo `bind("mygo:window", ..., internal=true)` 的对应物）。
    pub fn bind(
        &mut self,
        service: &str,
        method: &str,
        param_count: usize,
        trusted_only: bool,
        internal: bool,
    ) -> Result<(), String> {
        if !internal {
            if !is_identifier(service) {
                return Err(format!("service name {service:?} is not a valid identifier"));
            }
            if service.starts_with(RESERVED_SERVICE_PREFIX) {
                return Err(format!(
                    "service name {service:?}: names starting with {:?} are reserved",
                    RESERVED_SERVICE_PREFIX
                ));
            }
        }
        if !is_identifier(method) {
            return Err(format!("method name {method:?} is not a valid identifier"));
        }
        let methods = self.services.entry(service.to_string()).or_default();
        if methods.contains_key(method) {
            return Err(format!("a method named {service}.{method} is already bound"));
        }
        methods.insert(
            method.to_string(),
            MethodSpec {
                name: method.to_string(),
                param_count,
                trusted_only,
            },
        );
        Ok(())
    }

    pub fn is_bound(&self, service: &str, method: &str) -> bool {
        self.services
            .get(service)
            .map(|m| m.contains_key(method))
            .unwrap_or(false)
    }

    pub fn service_count(&self) -> usize {
        self.services.len()
    }

    pub fn method_names(&self, service: &str) -> Vec<String> {
        self.services
            .get(service)
            .map(|m| {
                let mut v: Vec<String> = m.keys().cloned().collect();
                v.sort();
                v
            })
            .unwrap_or_default()
    }

    /// 分发一次调用：未知服务/未知方法/非受信/参数个数，任一即 Err（⛔ 不设默认放行）。
    pub fn dispatch(
        &self,
        service: &str,
        method: &str,
        trusted: bool,
        arg_count: usize,
    ) -> Result<DispatchOk, DispatchError> {
        let methods = self.services.get(service).ok_or(DispatchError::UnknownService {
            service: service.to_string(),
        })?;
        let spec = methods.get(method).ok_or(DispatchError::UnknownMethod {
            service: service.to_string(),
            method: method.to_string(),
            known: {
                let mut v: Vec<String> = methods.keys().cloned().collect();
                v.sort();
                v
            },
        })?;
        if spec.trusted_only && !trusted {
            return Err(DispatchError::Untrusted {
                service: service.to_string(),
                method: method.to_string(),
            });
        }
        if spec.param_count != arg_count {
            return Err(DispatchError::Arity {
                expected: spec.param_count,
                got: arg_count,
            });
        }
        Ok(DispatchOk {
            service: service.to_string(),
            method: method.to_string(),
        })
    }
}

// ─── 流式通道背压（mygo `channel.go`：1MiB 窗 + 半窗 ack + 早关有界） ─────────

/// 单条流可等待而未被取走的字节上限（mygo `channelWindow = 1 << 20`）。
pub const CHANNEL_WINDOW_BYTES: i64 = 1 << 20;
/// 早关表上限（mygo `maxClosedEarly = 1024`）：页先关、调用后到。
pub const MAX_EARLY_CLOSED: usize = 1024;

/// 谁关的通道（mygo `closedByGo/closedByPage/closedByLoss`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseCause {
    Go,
    Page,
    Loss,
}

/// 发送失败：显式错误，不阻塞（与 Go 侧的差异见模块头，未建模即未知）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChannelError {
    Closed,
    Backpressure { pending_bytes: i64 },
}

impl std::fmt::Display for ChannelError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ChannelError::Closed => write!(f, "channel closed"),
            ChannelError::Backpressure { pending_bytes } => write!(
                f,
                "page is behind ({pending_bytes} bytes pending); back off and retry"
            ),
        }
    }
}

/// 单条流：序号/已发/已取 + 半窗 ack 台账（mygo `seq/sent/taken/asked/asks`）。
#[derive(Debug)]
pub struct NtStreamChannel {
    seq: i64,
    sent: i64,
    taken: i64,
    asked_at: i64,
    asks: Vec<(i64, i64)>,
    closed: Option<CloseCause>,
    cancelled: bool,
}

impl NtStreamChannel {
    pub fn new() -> Self {
        Self {
            seq: 0,
            sent: 0,
            taken: 0,
            asked_at: 0,
            asks: Vec::new(),
            closed: None,
            cancelled: false,
        }
    }

    pub fn is_closed(&self) -> bool {
        self.closed.is_some()
    }

    pub fn pending_bytes(&self) -> i64 {
        self.sent - self.taken
    }

    pub fn cancel(&mut self) {
        self.cancelled = true;
    }

    /// 发送 `len` 字节：已关/已取消即 `Closed`；积压超窗即 `Backpressure`；
    /// 否则入队并在跨过半窗时记一次 ack 台账（mygo `ackHead` 触发点）。
    pub fn send(&mut self, len: i64) -> Result<(), ChannelError> {
        if self.closed.is_some() || self.cancelled {
            return Err(ChannelError::Closed);
        }
        if self.sent - self.taken + len > CHANNEL_WINDOW_BYTES {
            return Err(ChannelError::Backpressure {
                pending_bytes: self.sent - self.taken,
            });
        }
        self.seq += 1;
        self.sent += len;
        if self.sent - self.asked_at >= CHANNEL_WINDOW_BYTES / 2 {
            self.asked_at = self.sent;
            self.asks.push((self.seq, self.sent));
        }
        Ok(())
    }

    /// 页确认收到至 `up_to_seq` 的值（mygo `ack`：按 asks 台账推进 taken）。
    pub fn ack(&mut self, up_to_seq: i64) {
        while !self.asks.is_empty() && self.asks[0].0 <= up_to_seq {
            self.taken = self.asks[0].1;
            self.asks.remove(0);
        }
    }

    pub fn close(&mut self, cause: CloseCause) {
        if self.closed.is_none() {
            self.closed = Some(cause);
        }
    }

    pub fn close_cause(&self) -> Option<CloseCause> {
        self.closed
    }
}

impl Default for NtStreamChannel {
    fn default() -> Self {
        Self::new()
    }
}

/// 通道表：id → 通道 + 有界早关表（页先关、调用后到；满 1024 丢最旧并如实计数）。
#[derive(Debug, Default)]
pub struct NtChannelTable {
    channels: HashMap<i64, NtStreamChannel>,
    early_closed: VecDeque<i64>,
    early_evicted: u64,
}

impl NtChannelTable {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn open(&mut self, id: i64) {
        if self.early_closed.contains(&id) {
            // 页已提前关闭：调用到达即关（mygo `newChannel` 的 early 分支）。
            let mut ch = NtStreamChannel::new();
            ch.close(CloseCause::Page);
            self.channels.insert(id, ch);
            return;
        }
        self.channels.insert(id, NtStreamChannel::new());
    }

    pub fn get_mut(&mut self, id: i64) -> Option<&mut NtStreamChannel> {
        self.channels.get_mut(&id)
    }

    pub fn page_close(&mut self, id: i64) {
        if let Some(ch) = self.channels.get_mut(&id) {
            ch.close(CloseCause::Page);
        } else {
            if self.early_closed.len() >= MAX_EARLY_CLOSED {
                self.early_closed.pop_front();
                self.early_evicted += 1;
            }
            self.early_closed.push_back(id);
        }
    }

    pub fn early_evicted(&self) -> u64 {
        self.early_evicted
    }

    pub fn len(&self) -> usize {
        self.channels.len()
    }

    pub fn is_empty(&self) -> bool {
        self.channels.is_empty()
    }
}

// ─── 类型化事件注册表（mygo `NewEvent`：名唯一 + 前缀保留） ──────────────────

/// 事件注册表：声明式扩展点（`PluginEvent` 固定枚举之外的桌面事件面）。
#[derive(Debug, Default)]
pub struct NtEventRegistry {
    events: Vec<String>,
    windows: Vec<u64>,
    log: Vec<(u64, String)>,
}

impl NtEventRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// 声明事件（mygo `NewEvent` 的两处 panic → 两处 Err）。
    pub fn declare(&mut self, name: &str) -> Result<(), String> {
        if name.is_empty() {
            return Err("event name must not be empty".to_string());
        }
        if name.starts_with(RESERVED_EVENT_PREFIX) {
            return Err(format!(
                "event {name:?}: names starting with {:?} are reserved",
                RESERVED_EVENT_PREFIX
            ));
        }
        if self.events.iter().any(|e| e == name) {
            return Err(format!("event {name:?} is already declared"));
        }
        self.events.push(name.to_string());
        Ok(())
    }

    pub fn attach_window(&mut self, id: u64) {
        if !self.windows.contains(&id) {
            self.windows.push(id);
        }
    }

    pub fn event_names(&self) -> Vec<String> {
        self.events.clone()
    }

    /// 发给单个窗口（未知事件/未知窗口即 Err；早于页面就绪的投递属运行时域，未建模即未知）。
    pub fn emit_to(&mut self, window: u64, name: &str) -> Result<(), String> {
        if !self.events.iter().any(|e| e == name) {
            return Err(format!("event {name:?} is not declared"));
        }
        if !self.windows.contains(&window) {
            return Err(format!("window {window} is not attached"));
        }
        self.log.push((window, name.to_string()));
        Ok(())
    }

    /// 广播给全部已挂载窗口。
    pub fn broadcast(&mut self, name: &str) -> Result<usize, String> {
        if !self.events.iter().any(|e| e == name) {
            return Err(format!("event {name:?} is not declared"));
        }
        let n = self.windows.len();
        for w in self.windows.clone() {
            self.log.push((w, name.to_string()));
        }
        Ok(n)
    }

    pub fn log(&self) -> &[(u64, String)] {
        &self.log
    }
}

// ─── TS 客户端生成（mygo `typescript.go`：不变不写 + 生成模式） ───────────────

/// 生成模式动作（mygo `MYGO_GENERATE`：置位即写客户端并直接返回，不开窗口）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GenerateAction {
    Generated { path: String },
    RunApp,
}

pub struct NtClientGen;

impl NtClientGen {
    /// 由注册表渲染类型化 TS 客户端桩（服务对象 + 事件名表 + 调用约定注释）。
    pub fn generate(ipc: &NtIpcRegistry, events: &NtEventRegistry) -> String {
        let mut out = String::from("// generated by nt_desktop_shell; do not edit\n");
        out.push_str("// call convention: call(\"<Service>.<method>\", ...args)\n");
        let mut services: Vec<String> = ipc.services.keys().cloned().collect();
        services.sort();
        for svc in &services {
            out.push_str(&format!("export const {svc} = {{\n"));
            for m in ipc.method_names(svc) {
                out.push_str(&format!("  {m}: (...args: unknown[]) => call(\"{svc}.{m}\", ...args),\n"));
            }
            out.push_str("};\n");
        }
        out.push_str("export const events = [");
        let names = events.event_names();
        for (i, n) in names.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&format!("{n:?}"));
        }
        out.push_str("] as const;\n");
        out
    }

    /// 内容不变不写盘（mygo `WriteTypeScript` 的免重载语义）；返回是否发生写入。
    pub fn write_if_changed(path: &std::path::Path, content: &str) -> Result<bool, String> {
        if let Ok(old) = std::fs::read_to_string(path) {
            if old == content {
                return Ok(false);
            }
        }
        if let Some(dir) = path.parent() {
            if !dir.as_os_str().is_empty() {
                std::fs::create_dir_all(dir).map_err(|e| format!("mkdir failed: {e}"))?;
            }
        }
        std::fs::write(path, content).map_err(|e| format!("write failed: {e}"))?;
        Ok(true)
    }

    /// 生成模式判定（纯函数，可测）：`Some(path)` 即生成并退出，不开窗口。
    pub fn generate_mode(env_value: Option<String>) -> GenerateAction {
        match env_value {
            Some(path) => GenerateAction::Generated { path },
            None => GenerateAction::RunApp,
        }
    }

    /// 薄封装：读真实环境（`NT_DESKTOP_GENERATE`，对应 mygo 的 `MYGO_GENERATE`）。
    pub fn nt_generate_mode() -> GenerateAction {
        Self::generate_mode(std::env::var("NT_DESKTOP_GENERATE").ok())
    }
}

// ─── 桌面壳插件本体（mygo `Plugin/Use`：双半 + 名规则 + Setup） ───────────────

/// 桌面壳能力插件：`Plugin` trait 的 mygo 形态实现。
/// `name` 构造时一次性内部化（与 `SourcePlugin::new` 同一防泄漏模式）。
pub struct NtDesktopPlugin {
    name: &'static str,
    setup: Option<fn() -> Result<(), String>>,
}

impl NtDesktopPlugin {
    pub fn new(name: &str, setup: Option<fn() -> Result<(), String>>) -> Result<Self, String> {
        validate_plugin_name(name)?;
        let leaked: &'static str = Box::leak(name.to_string().into_boxed_str());
        Ok(Self { name: leaked, setup })
    }

    /// Go 服务侧命名空间（mygo `pluginPrefix = "plugin:"`）。
    pub fn service_namespace(&self) -> String {
        format!("plugin:{}", self.name)
    }
}

impl Plugin for NtDesktopPlugin {
    fn name(&self) -> &'static str {
        self.name
    }

    fn version(&self) -> &'static str {
        env!("CARGO_PKG_VERSION")
    }

    fn capability(&self) -> &'static str {
        "desktop_shell"
    }

    /// mygo `Setup` 的承接语义：失败即 `load_batch` 整批回滚（registry 原子性保证）。
    fn on_load(&self) -> Result<(), String> {
        if let Some(setup) = self.setup {
            setup().map_err(|e| format!("plugin {}: {e}", self.name))?;
        }
        Ok(())
    }

    fn on_unload(&self) -> Result<(), String> {
        Ok(())
    }

    fn on_event(&self, _event: &PluginEvent) -> Result<(), String> {
        Ok(())
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }
}

/// 内建桌面壳插件全集（mygo `plugins/` 官方插件目录的对应物：
///
/// 只登记「壳形态」一个插件；fetch/websocket/sqlite/updater 等领域实现
/// 在我方各有归属（见模块头未接线项），不重复登记。
pub fn builtin_desktop_shell_plugins() -> Vec<Box<dyn Plugin>> {
    let plugin = NtDesktopPlugin::new("desktop-shell", None)
        .unwrap_or_else(|_| NtDesktopPlugin {
            name: "desktop-shell",
            setup: None,
        });
    vec![Box::new(plugin) as Box<dyn Plugin>]
}

// ─── 应用定义模型 desktop.toml（tinyjs.json + mygo.config 对位，化为已有） ───
//
// tinyjs 的 `tinyjs.json` 只用 5 个字段就能闭合一个可构建的应用
// （`template/tinyjs.json` 真值：name/title/size/id/version），
// 全字段表是能力上限。`nt-desktop init` 按**最小闭合集**发射，
// 全字段只做校验与归一（见吸收文档 `ABSORPTION-TINYJSAPP-2026-10-13.md` §6）。
//
// 三条 tinyjs 纪律的 Rust 形态：
// - **三层归一**：`[os.macos/windows/linux]` 与根 merge（plain object 合并，
//   标量/数组替换），再叠 env；env 顶掉文件实值时必须通告（`displaced`）。
// - **命名操作、无泛查询**：`commands` 是显式名表，含 `*` 即错
//  （"Expose named operations rather than a generic query"）。
// - **窗口只有 web 种**：本框架无自绘渲染运行时，`url` 必填；其他种类的窗口
//   属未知，不建模（未知 ≠ 不支持，见 REA 纪律）。

/// 已知的内建桌面插件（manifest `plugins` 里出现别的名字是合法的——那是用户自己的——
/// 只记 note，不判错；fail-closed 只拦已知坏）。
pub const KNOWN_DESKTOP_PLUGINS: &[&str] = &["desktop-shell"];

/// 环境覆盖键（tinyjs `TINYJS_SIGN_IDENTITY` 等的对应物；覆盖文件实值必通告）。
pub const ENV_APP_NAME: &str = "NT_DESKTOP_NAME";
pub const ENV_APP_IDENTIFIER: &str = "NT_DESKTOP_IDENTIFIER";
pub const ENV_APP_VERSION: &str = "NT_DESKTOP_VERSION";
pub const ENV_SIGN_IDENTITY: &str = "NT_DESKTOP_SIGN_IDENTITY";

/// `[app]` 表。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NtAppMeta {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub identifier: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub sign_identity: Option<String>,
}

/// `[frontend]` 表（缺席 = 无前端应用，如纯 service 模板）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NtFrontendSpec {
    #[serde(default)]
    pub dir: Option<String>,
    #[serde(default)]
    pub dev_url: Option<String>,
    #[serde(default)]
    pub dev_command: Option<String>,
    #[serde(default)]
    pub build_command: Option<String>,
    #[serde(default)]
    pub dist: Option<String>,
    #[serde(default)]
    pub bindings: Option<String>,
}

/// `[[window]]` 条目（mygo `WindowOptions` 的可串行化子集；只有 web 种）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NtWindowSpec {
    pub name: String,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub min_width: Option<u32>,
    #[serde(default)]
    pub min_height: Option<u32>,
    #[serde(default)]
    pub hidden: bool,
    #[serde(default)]
    pub maximized: bool,
    #[serde(default)]
    pub fullscreen: bool,
    #[serde(default)]
    pub frameless: bool,
    #[serde(default)]
    pub state_key: Option<String>,
    #[serde(default)]
    pub background_color: Option<String>,
}

/// `[updates]` 表（mygo `updates` 对位：公钥 + github/url 二选一）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NtUpdatesSpec {
    #[serde(default)]
    pub public_key: Option<String>,
    #[serde(default)]
    pub github: Option<String>,
    #[serde(default)]
    pub url: Option<String>,
}

/// 单 OS 覆盖块（`[os.macos]` 等；全 Option，None = 沿用根）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NtOsBlock {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub identifier: Option<String>,
    #[serde(default)]
    pub version: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub sign_identity: Option<String>,
}

/// `[os]` 表。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NtOsOverrides {
    #[serde(default)]
    pub macos: Option<NtOsBlock>,
    #[serde(default)]
    pub windows: Option<NtOsBlock>,
    #[serde(default)]
    pub linux: Option<NtOsBlock>,
}

impl NtOsOverrides {
    fn block_for(&self, os: &str) -> Option<&NtOsBlock> {
        match os {
            "macos" => self.macos.as_ref(),
            "windows" => self.windows.as_ref(),
            "linux" => self.linux.as_ref(),
            _ => None,
        }
    }
}

/// 插件表面种类（闭合三变体）。
///
/// 与 `neotrix-neobot::nt_surface::SurfaceKind`（Sidebar/Conversation/Statusline）同构；
/// 跨 crate 故各守一处定义，映射记在此，校验各做各的：
/// - 本侧：manifest 结构门（本文件 `validate_manifest`）；
/// - 对侧：装配期门（`nt_surface::assemble_with_plugins`）。
/// 加变体须两边同批改，单边加即契约分叉。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NtPluginSurfaceKind {
    /// 侧栏整列。
    Sidebar,
    /// 会话主区页签体。
    Conversation,
    /// 底栏状态行。
    Statusline,
}

/// `[[plugin_surfaces]]` 条目：插件向宿主声明的渲染面。
///
/// `plugins: [name]` 只说“装这个插件”；本表说“它占哪些面、调哪些命令”。
/// 宿主只渲染本表声明过的面（`nt_surface` 闭合枚举同律：未知面静默即洞）。
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NtPluginSurface {
    /// 所属插件（与 `plugins` 表同命名口径）。
    pub plugin: String,
    /// 表面 id（`data-surface` 与 topic 用它；同插件内唯一）。
    pub id: String,
    /// 显示名键（非文案；i18n 表取文案）。
    #[serde(default)]
    pub title_key: String,
    /// 种类（闭合）。
    pub kind: NtPluginSurfaceKind,
    /// 排序（小的在前；同值按 id 定序，装配确定）。
    #[serde(default)]
    pub order: i32,
    /// 该表面调用的命令（显式名，通配即错，同 `commands` 表口径）。
    #[serde(default)]
    pub commands: Vec<String>,
    /// 最低宿主版本（不满足即不装配，绝不尽力渲染）。
    #[serde(default)]
    pub min_host: Option<String>,
}

/// `desktop.toml` 根。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NtDesktopAppManifest {
    #[serde(default)]
    pub app: NtAppMeta,
    #[serde(default)]
    pub frontend: Option<NtFrontendSpec>,
    #[serde(default)]
    pub window: Vec<NtWindowSpec>,
    #[serde(default)]
    pub commands: Vec<String>,
    #[serde(default)]
    pub plugins: Vec<String>,
    /// 插件表面声明（D-b：`plugins` 只装插件，本表才给面；缺席 = 无插件占面）。
    #[serde(default)]
    pub plugin_surfaces: Vec<NtPluginSurface>,
    #[serde(default)]
    pub updates: Option<NtUpdatesSpec>,
    #[serde(default)]
    pub os: NtOsOverrides,
}

/// 归一后的扁平应用定义（三层合并结果）。
#[derive(Debug, Clone)]
pub struct NtResolvedApp {
    pub name: String,
    pub title: String,
    pub identifier: String,
    pub version: String,
    pub icon: Option<String>,
    pub sign_identity: Option<String>,
    pub frontend: Option<NtFrontendSpec>,
    pub windows: Vec<NtWindowSpec>,
    pub commands: Vec<String>,
    pub plugins: Vec<String>,
    pub plugin_surfaces: Vec<NtPluginSurface>,
    pub updates: Option<NtUpdatesSpec>,
}

/// 归一报告：合并结果 + 被 env 顶掉的文件实值（tinyjs "say so when they displace"）。
#[derive(Debug, Clone)]
pub struct NtResolveReport {
    pub merged: NtResolvedApp,
    pub displaced: Vec<String>,
}

/// 三层归一：root → OS 块 → env（纯函数，可测；`os` 取 `macos`/`windows`/`linux`，
/// 未知 os 即不合并任何块——未知不断言）。
pub fn resolve_manifest_with_env(
    m: &NtDesktopAppManifest,
    os: &str,
    env: &HashMap<String, String>,
) -> NtResolveReport {
    let block = m.os.block_for(os);
    let pick = |base: &str, over: Option<&String>| -> String {
        over.map(|s| s.clone()).unwrap_or_else(|| base.to_string())
    };
    let mut merged = NtResolvedApp {
        name: pick(&m.app.name, block.and_then(|b| b.name.as_ref())),
        title: m.app.title.clone(),
        identifier: pick(&m.app.identifier, block.and_then(|b| b.identifier.as_ref())),
        version: pick(&m.app.version, block.and_then(|b| b.version.as_ref())),
        icon: block
            .and_then(|b| b.icon.clone())
            .or_else(|| m.app.icon.clone()),
        sign_identity: block
            .and_then(|b| b.sign_identity.clone())
            .or_else(|| m.app.sign_identity.clone()),
        frontend: m.frontend.clone(),
        windows: m.window.clone(),
        commands: m.commands.clone(),
        plugins: m.plugins.clone(),
        plugin_surfaces: m.plugin_surfaces.clone(),
        updates: m.updates.clone(),
    };
    if merged.title.is_empty() {
        merged.title = merged.name.clone();
    }
    // env 层：只顶四个标量；顶掉"文件里真实存在的值"必通告。
    let mut displaced = Vec::new();
    let mut apply_env = |key: &str, current: &mut String| {
        if let Some(v) = env.get(key) {
            if !current.is_empty() && *current != *v {
                displaced.push(format!("{key} displaced manifest value {current:?}"));
            }
            *current = v.clone();
        }
    };
    apply_env(ENV_APP_NAME, &mut merged.name);
    apply_env(ENV_APP_IDENTIFIER, &mut merged.identifier);
    apply_env(ENV_APP_VERSION, &mut merged.version);
    if let Some(v) = env.get(ENV_SIGN_IDENTITY) {
        if let Some(cur) = merged.sign_identity.as_ref() {
            if cur != v {
                displaced.push(format!("{ENV_SIGN_IDENTITY} displaced manifest value {cur:?}"));
            }
        }
        merged.sign_identity = Some(v.clone());
    }
    NtResolveReport { merged, displaced }
}

/// 薄封装：读真实环境。
pub fn resolve_manifest(m: &NtDesktopAppManifest, os: &str) -> NtResolveReport {
    let env: HashMap<String, String> = std::env::vars().collect();
    resolve_manifest_with_env(m, os, &env)
}

/// manifest 校验报告：硬错与注记分离（fail-closed 只看 errors；notes 是跳过式通告，
/// 即 mygo distribution 的 "skipped with a note"）。
#[derive(Debug, Clone, Default)]
pub struct NtManifestReport {
    pub errors: Vec<String>,
    pub notes: Vec<String>,
}

impl NtManifestReport {
    pub fn is_ok(&self) -> bool {
        self.errors.is_empty()
    }
}

/// 纯结构校验（不碰文件系统；路径存在性见 `validate_manifest_files`）。
pub fn validate_manifest(m: &NtDesktopAppManifest) -> NtManifestReport {
    let mut rep = NtManifestReport::default();
    if m.app.name.is_empty() {
        rep.errors.push("app.name must not be empty".to_string());
    }
    if !m.app.identifier.split('.').all(|seg| is_identifier(seg)) || !m.app.identifier.contains('.') {
        rep.errors.push(format!(
            "app.identifier {:?} must be reverse-DNS (dot-separated identifiers)",
            m.app.identifier
        ));
    }
    if semver::Version::parse(&m.app.version).is_err() {
        rep.errors.push(format!("app.version {:?} must be semver", m.app.version));
    }
    let mut seen_windows = std::collections::HashSet::new();
    for w in &m.window {
        if w.name.is_empty() || !is_identifier(&w.name) {
            rep.errors.push(format!("window name {:?} must be an identifier", w.name));
        } else if !seen_windows.insert(w.name.clone()) {
            rep.errors.push(format!("window {:?} is declared twice", w.name));
        }
        if w.url.is_empty() {
            rep.errors.push(format!("window {:?} needs a url (web-only; no native renderer)", w.name));
        }
        for (label, v) in [("width", w.width), ("height", w.height), ("min_width", w.min_width), ("min_height", w.min_height)] {
            if v == Some(0) {
                rep.errors.push(format!("window {:?}: {label} must not be 0", w.name));
            }
        }
    }
    for c in &m.commands {
        if c.contains('*') {
            // tinyjs "no generic query"：命令必须是显式名，通配即错。
            rep.errors.push(format!("command {c:?} must be an explicit name, not a wildcard"));
        } else if c.is_empty() || !c.split('.').all(|seg| is_identifier(seg)) {
            rep.errors.push(format!("command {c:?} is not a valid identifier path"));
        }
    }
    if m.commands.is_empty() {
        rep.notes.push("no commands: app exposes no callable operations".to_string());
    }
    for p in &m.plugins {
        match validate_plugin_name(p) {
            Err(e) => rep.errors.push(e),
            Ok(()) if !KNOWN_DESKTOP_PLUGINS.contains(&p.as_str()) => {
                rep.notes.push(format!("plugin {p:?} is not a builtin; ensure it is provided"));
            }
            Ok(()) => {}
        }
    }
    let mut seen_surfaces = std::collections::HashSet::new();
    for s in &m.plugin_surfaces {
        if let Err(e) = validate_plugin_name(&s.plugin) {
            rep.errors.push(format!("plugin_surfaces {:?}: {e}", s.id));
        }
        if s.id.is_empty() || !is_identifier(&s.id) {
            rep.errors.push(format!("plugin_surfaces {:?}: id must be an identifier", s.id));
        } else if !seen_surfaces.insert((s.plugin.clone(), s.id.clone())) {
            rep.errors.push(format!(
                "plugin {:?} declares surface {:?} twice",
                s.plugin, s.id
            ));
        }
        if s.title_key.is_empty() {
            rep.errors.push(format!("plugin_surfaces {:?}: title_key must not be empty", s.id));
        }
        for c in &s.commands {
            if c.contains('*') {
                rep.errors.push(format!(
                    "plugin_surfaces {:?}: command {c:?} must be explicit, not a wildcard",
                    s.id
                ));
            } else if c.is_empty() || !c.split('.').all(|seg| is_identifier(seg)) {
                rep.errors.push(format!(
                    "plugin_surfaces {:?}: command {c:?} is not a valid identifier path",
                    s.id
                ));
            }
        }
        if let Some(min) = &s.min_host {
            if semver::Version::parse(min).is_err() {
                rep.errors.push(format!("plugin_surfaces {:?}: min_host {min:?} must be semver", s.id));
            }
        }
    }
    if let Some(u) = &m.updates {
        if u.public_key.as_ref().map(|s| s.is_empty()).unwrap_or(true) {
            rep.errors.push("updates.public_key must not be empty when [updates] is present".to_string());
        }
        match (&u.github, &u.url) {
            (None, None) => rep.errors.push("updates needs one of github / url".to_string()),
            (Some(_), Some(_)) => rep.notes.push("updates has both github and url; github wins".to_string()),
            _ => {}
        }
    }
    rep
}

/// 文件存在性注记（约定优于配置：缺文件只记 note，不断言——构建时再 fail-closed）。
pub fn validate_manifest_files(m: &NtDesktopAppManifest, root: &std::path::Path) -> Vec<String> {
    let mut notes = Vec::new();
    if let Some(icon) = &m.app.icon {
        if !root.join(icon).exists() {
            notes.push(format!("icon {icon:?} not found under {}", root.display()));
        }
    }
    if let Some(f) = &m.frontend {
        if let Some(dir) = &f.dir {
            if !root.join(dir).exists() {
                notes.push(format!("frontend.dir {dir:?} not found under {}", root.display()));
            }
        }
    }
    if !root.join("resources").exists() {
        notes.push("no resources/ dir: app ships no extra files".to_string());
    }
    notes
}

/// 读 `desktop.toml`。
pub fn load_manifest(path: &std::path::Path) -> Result<NtDesktopAppManifest, String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    toml::from_str(&text).map_err(|e| format!("parse {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    // ── 名规则 ──

    #[test]
    fn plugin_name_accepts_hyphenated_lowercase() {
        assert!(validate_plugin_name("desktop-shell").is_ok());
        assert!(validate_plugin_name("fetch").is_ok());
    }

    #[test]
    fn plugin_name_rejects_empty_uppercase_digit_start() {
        assert!(validate_plugin_name("").is_err());
        assert!(validate_plugin_name("Fetch").is_err());
        assert!(validate_plugin_name("1fetch").is_err());
        assert!(validate_plugin_name("my_plugin").is_err());
    }

    #[test]
    fn plugin_name_rejects_reserved() {
        let err = validate_plugin_name("neotrix").unwrap_err();
        assert!(err.contains("reserved"), "{err}");
    }

    #[test]
    fn service_namespace_uses_plugin_prefix() {
        let p = NtDesktopPlugin::new("desktop-shell", None).unwrap();
        assert_eq!(p.service_namespace(), "plugin:desktop-shell");
    }

    // ── 生命周期 ──

    #[test]
    fn run_twice_fails() {
        let mut lc = NtShellLifecycle::new();
        assert!(lc.run_begin().is_ok());
        assert!(lc.run_begin().is_err());
    }

    #[test]
    fn when_ready_queue_drains_on_mark_ready() {
        let mut lc = NtShellLifecycle::new();
        let fired = std::sync::Arc::new(std::sync::atomic::AtomicU32::new(0));
        for _ in 0..2 {
            let f = fired.clone();
            lc.when_ready(Box::new(move || {
                f.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }));
        }
        assert_eq!(fired.load(std::sync::atomic::Ordering::SeqCst), 0);
        assert_eq!(lc.mark_ready(), 2);
        assert_eq!(fired.load(std::sync::atomic::Ordering::SeqCst), 2);
        // 已 ready 后立即执行
        let f = fired.clone();
        lc.when_ready(Box::new(move || {
            f.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        }));
        assert_eq!(fired.load(std::sync::atomic::Ordering::SeqCst), 3);
    }

    #[test]
    fn before_quit_veto_prevents_quit() {
        let mut lc = NtShellLifecycle::new();
        lc.run_begin().unwrap();
        lc.window_opened();
        lc.on_before_quit(Box::new(|| true));
        assert_eq!(lc.request_quit(), QuitOutcome::PreventedBy("before-quit"));
        assert_eq!(lc.state(), ShellState::Ready);
        assert_eq!(lc.open_windows(), 1);
    }

    #[test]
    fn will_quit_veto_prevents_after_windows_close() {
        let mut lc = NtShellLifecycle::new();
        lc.run_begin().unwrap();
        lc.window_opened();
        lc.on_will_quit(Box::new(|| true));
        assert_eq!(lc.request_quit(), QuitOutcome::PreventedBy("will-quit"));
        assert_eq!(lc.open_windows(), 0);
        assert_eq!(lc.state(), ShellState::Ready);
    }

    #[test]
    fn quit_proceeds_without_veto() {
        let mut lc = NtShellLifecycle::new();
        lc.run_begin().unwrap();
        lc.on_before_quit(Box::new(|| false));
        lc.on_will_quit(Box::new(|| false));
        assert_eq!(lc.request_quit(), QuitOutcome::Proceed);
        assert_eq!(lc.state(), ShellState::Quitting);
        lc.finish();
        assert_eq!(lc.state(), ShellState::Stopped);
    }

    // ── IPC 注册表 ──

    #[test]
    fn bind_rejects_bad_identifier_duplicate_and_reserved() {
        let mut reg = NtIpcRegistry::new();
        assert!(reg.bind("9svc", "m", 0, true, false).is_err());
        assert!(reg.bind("svc", "a-b", 0, true, false).is_err());
        assert!(reg.bind("Greeter", "greet", 1, true, false).is_ok());
        assert!(reg.bind("Greeter", "greet", 1, true, false).is_err());
        assert!(reg.bind("nt:window", "close", 0, true, false).is_err());
        assert!(reg.bind("nt:window", "close", 0, true, true).is_ok());
    }

    #[test]
    fn dispatch_distinguishes_unknown_service_from_unknown_method() {
        let mut reg = NtIpcRegistry::new();
        reg.bind("Greeter", "greet", 1, true, false).unwrap();
        let err = reg.dispatch("Nope", "greet", true, 1).unwrap_err();
        assert!(matches!(err, DispatchError::UnknownService { .. }));
        assert!(err.to_string().contains("Bind"));
        let err = reg.dispatch("Greeter", "bye", true, 0).unwrap_err();
        match &err {
            DispatchError::UnknownMethod { known, .. } => assert!(known.contains(&"greet".to_string())),
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn dispatch_rejects_untrusted_and_wrong_arity() {
        let mut reg = NtIpcRegistry::new();
        reg.bind("Greeter", "greet", 1, true, false).unwrap();
        assert!(matches!(
            reg.dispatch("Greeter", "greet", false, 1).unwrap_err(),
            DispatchError::Untrusted { .. }
        ));
        assert!(matches!(
            reg.dispatch("Greeter", "greet", true, 2).unwrap_err(),
            DispatchError::Arity { expected: 1, got: 2 }
        ));
        let ok = reg.dispatch("Greeter", "greet", true, 1).unwrap();
        assert_eq!(ok.service, "Greeter");
    }

    // ── 通道背压 ──

    #[test]
    fn channel_backpressure_trips_at_window_and_ack_releases() {
        let mut ch = NtStreamChannel::new();
        assert!(ch.send(CHANNEL_WINDOW_BYTES).is_ok());
        let err = ch.send(1).unwrap_err();
        assert!(matches!(err, ChannelError::Backpressure { .. }));
        ch.ack(i64::MAX);
        assert!(ch.send(1).is_ok());
    }

    #[test]
    fn channel_send_after_close_or_cancel_fails() {
        let mut ch = NtStreamChannel::new();
        ch.close(CloseCause::Go);
        assert_eq!(ch.send(1).unwrap_err(), ChannelError::Closed);
        let mut ch2 = NtStreamChannel::new();
        ch2.cancel();
        assert_eq!(ch2.send(1).unwrap_err(), ChannelError::Closed);
    }

    #[test]
    fn channel_table_early_close_bounded_and_page_close_cancels() {
        let mut t = NtChannelTable::new();
        for id in 0..(MAX_EARLY_CLOSED as i64 + 5) {
            t.page_close(id);
        }
        assert_eq!(t.early_evicted(), 5);
        // 页先关、调用后到：open 即已关
        t.page_close(9999);
        t.open(9999);
        let ch = t.get_mut(9999).unwrap();
        assert_eq!(ch.close_cause(), Some(CloseCause::Page));
        assert_eq!(ch.send(1).unwrap_err(), ChannelError::Closed);
    }

    // ── 事件 ──

    #[test]
    fn event_declare_rejects_reserved_and_duplicate() {
        let mut ev = NtEventRegistry::new();
        assert!(ev.declare("nt:progress").is_err());
        assert!(ev.declare("progress").is_ok());
        assert!(ev.declare("progress").is_err());
    }

    #[test]
    fn event_emit_and_broadcast_record_per_window() {
        let mut ev = NtEventRegistry::new();
        ev.declare("progress").unwrap();
        ev.attach_window(1);
        ev.attach_window(2);
        assert!(ev.emit_to(9, "progress").is_err());
        assert!(ev.emit_to(1, "nope").is_err());
        ev.emit_to(1, "progress").unwrap();
        assert_eq!(ev.broadcast("progress").unwrap(), 2);
        assert_eq!(ev.log().len(), 3);
    }

    // ── 客户端生成 ──

    #[test]
    fn clientgen_write_if_changed_second_call_is_noop() {
        let dir = std::env::temp_dir().join(format!("nt_dshell_{}", std::process::id()));
        let path = dir.join("mygo.ts");
        let _ = std::fs::remove_file(&path);
        let mut ipc = NtIpcRegistry::new();
        ipc.bind("Greeter", "greet", 1, true, false).unwrap();
        let mut ev = NtEventRegistry::new();
        ev.declare("progress").unwrap();
        let content = NtClientGen::generate(&ipc, &ev);
        assert!(content.contains("Greeter"));
        assert!(content.contains("progress"));
        assert!(NtClientGen::write_if_changed(&path, &content).unwrap());
        assert!(!NtClientGen::write_if_changed(&path, &content).unwrap());
        assert!(NtClientGen::write_if_changed(&path, &(content + "\n")).unwrap());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn generate_mode_some_means_exit_before_window() {
        assert_eq!(
            NtClientGen::generate_mode(Some("/tmp/x.ts".to_string())),
            GenerateAction::Generated { path: "/tmp/x.ts".to_string() }
        );
        assert_eq!(NtClientGen::generate_mode(None), GenerateAction::RunApp);
    }

    // ── 插件本体 + 注册表接线 ──

    #[test]
    fn setup_failure_fails_on_load() {
        fn boom() -> Result<(), String> {
            Err("nope".to_string())
        }
        let p = NtDesktopPlugin::new("desktop-shell", Some(boom)).unwrap();
        assert_eq!(p.capability(), "desktop_shell");
        assert!(p.on_load().is_err());
        let ok = NtDesktopPlugin::new("desktop-shell", None).unwrap();
        assert!(ok.on_load().is_ok());
    }

    #[tokio::test]
    async fn desktop_shell_plugins_load_into_registry() {
        use crate::l1_action::nt_io::nt_io_plugin::registry::PluginRegistry;
        let reg = PluginRegistry::new();
        let loaded = reg.load_batch(builtin_desktop_shell_plugins()).await.unwrap();
        assert_eq!(loaded, vec!["desktop-shell"]);
        let caps: Vec<String> = reg
            .list()
            .await
            .into_iter()
            .filter(|i| i.capability == "desktop_shell")
            .map(|i| i.name.to_string())
            .collect();
        assert_eq!(caps, vec!["desktop-shell".to_string()]);
        // 重复装载整批回滚（注册表原子性即 Setup 失败的承接语义）
        assert!(reg.load_batch(builtin_desktop_shell_plugins()).await.is_err());
    }

    // ── 应用定义模型 ──

    fn sample_manifest() -> NtDesktopAppManifest {
        NtDesktopAppManifest {
            app: NtAppMeta {
                name: "demo".into(),
                title: "".into(),
                identifier: "com.example.demo".into(),
                version: "0.1.0".into(),
                icon: None,
                sign_identity: None,
            },
            frontend: None,
            window: vec![NtWindowSpec {
                name: "main".into(),
                title: None,
                url: "/".into(),
                width: Some(1200),
                height: Some(800),
                ..Default::default()
            }],
            commands: vec!["neocodex_list_sessions".into()],
            plugins: vec!["desktop-shell".into()],
            plugin_surfaces: vec![NtPluginSurface {
                plugin: "desktop-shell".into(),
                id: "sessions".into(),
                title_key: "surface.sessions".into(),
                kind: NtPluginSurfaceKind::Sidebar,
                order: 10,
                commands: vec!["neocodex_list_sessions".into()],
                min_host: None,
            }],
            updates: None,
            os: NtOsOverrides::default(),
        }
    }

    #[test]
    fn manifest_sample_validates_clean() {
        let rep = validate_manifest(&sample_manifest());
        assert!(rep.is_ok(), "{rep:?}");
    }

    #[test]
    fn manifest_rejects_bad_identity_version_windows() {
        let mut m = sample_manifest();
        m.app.identifier = "not-dns".into();
        m.app.version = "yesterday".into();
        m.window.push(NtWindowSpec {
            name: "main".into(),
            url: "".into(),
            width: Some(0),
            ..Default::default()
        });
        let rep = validate_manifest(&m);
        assert!(rep.errors.iter().any(|e| e.contains("reverse-DNS")), "{rep:?}");
        assert!(rep.errors.iter().any(|e| e.contains("semver")), "{rep:?}");
        assert!(rep.errors.iter().any(|e| e.contains("twice")), "{rep:?}");
        assert!(rep.errors.iter().any(|e| e.contains("needs a url")), "{rep:?}");
        assert!(rep.errors.iter().any(|e| e.contains("must not be 0")), "{rep:?}");
    }

    #[test]
    fn manifest_rejects_wildcard_commands_but_notes_unknown_plugins() {
        let mut m = sample_manifest();
        m.commands = vec!["*".into(), "neocodex_*".into()];
        m.plugins = vec!["my-own-plugin".into(), "BadName".into()];
        let rep = validate_manifest(&m);
        assert!(!rep.is_ok());
        assert!(rep.errors.iter().any(|e| e.contains("wildcard")), "{rep:?}");
        assert!(rep.errors.iter().any(|e| e.contains("BadName")), "{rep:?}");
        // 合法但非内建的插件名只记 note（那是用户自己的插件，不断言）。
        assert!(rep.notes.iter().any(|n| n.contains("my-own-plugin")), "{rep:?}");
    }

    #[test]
    fn manifest_updates_needs_key_and_source() {
        let mut m = sample_manifest();
        m.updates = Some(NtUpdatesSpec::default());
        let rep = validate_manifest(&m);
        assert!(rep.errors.iter().any(|e| e.contains("public_key")), "{rep:?}");
        assert!(rep.errors.iter().any(|e| e.contains("github / url")), "{rep:?}");
    }

    fn sample_surface() -> NtPluginSurface {
        NtPluginSurface {
            plugin: "desktop-shell".into(),
            id: "sessions".into(),
            title_key: "surface.sessions".into(),
            kind: NtPluginSurfaceKind::Sidebar,
            order: 10,
            commands: vec!["neocodex_list_sessions".into()],
            min_host: None,
        }
    }

    #[test]
    fn manifest_sample_surfaces_validate_clean_and_resolve_carries() {
        let m = sample_manifest();
        let rep = validate_manifest(&m);
        assert!(rep.is_ok(), "{rep:?}");
        let resolved = resolve_manifest(&m, "macos");
        assert_eq!(resolved.merged.plugin_surfaces.len(), 1);
        assert_eq!(resolved.merged.plugin_surfaces[0].id, "sessions");
    }

    #[test]
    fn manifest_rejects_dup_surfaces_bad_names_and_versions() {
        let mut m = sample_manifest();
        // 同插件同 id 出现两次。
        m.plugin_surfaces.push(sample_surface());
        // 坏插件名 + 空 title + 通配命令 + 非法 min_host。
        m.plugin_surfaces.push(NtPluginSurface {
            plugin: "BadName".into(),
            id: "bad id".into(),
            title_key: "".into(),
            kind: NtPluginSurfaceKind::Conversation,
            order: 0,
            commands: vec!["*".into(), "ok.command".into()],
            min_host: Some("yesterday".into()),
        });
        let rep = validate_manifest(&m);
        assert!(!rep.is_ok());
        assert!(rep.errors.iter().any(|e| e.contains("twice")), "{rep:?}");
        assert!(rep.errors.iter().any(|e| e.contains("BadName")), "{rep:?}");
        assert!(rep.errors.iter().any(|e| e.contains("identifier")), "{rep:?}");
        assert!(rep.errors.iter().any(|e| e.contains("title_key")), "{rep:?}");
        assert!(rep.errors.iter().any(|e| e.contains("wildcard")), "{rep:?}");
        assert!(rep.errors.iter().any(|e| e.contains("min_host")), "{rep:?}");
    }

    #[test]
    fn manifest_resolve_merges_os_block_and_reports_env_displacement() {
        let mut m = sample_manifest();
        m.app.sign_identity = Some("file-ident".into());
        m.os.macos = Some(NtOsBlock {
            version: Some("9.9.9".into()),
            ..Default::default()
        });
        let env: HashMap<String, String> = [
            (ENV_APP_VERSION.to_string(), "1.0.0".into()),
            (ENV_SIGN_IDENTITY.to_string(), "env-ident".into()),
        ]
        .into_iter()
        .collect();
        let report = resolve_manifest_with_env(&m, "macos", &env);
        // 优先级 root → OS 块 → env：OS 块把 0.1.0 换成 9.9.9，env 再换成 1.0.0。
        assert_eq!(report.merged.version, "1.0.0");
        assert!(report.displaced.iter().any(|d| d.contains(ENV_APP_VERSION)), "{report:?}");
        assert!(report.displaced.iter().any(|d| d.contains(ENV_SIGN_IDENTITY)), "{report:?}");
        // 未知 os 不合并任何块，不断言。
        let plain = resolve_manifest_with_env(&m, "plan9", &HashMap::new());
        assert_eq!(plain.merged.version, "0.1.0");
        assert!(plain.displaced.is_empty());
    }

    #[test]
    fn manifest_toml_roundtrip() {
        let dir = std::env::temp_dir().join(format!("nt_dmanifest_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("desktop.toml");
        let text = r#"
commands = ["neocodex_list_sessions"]

[app]
name = "demo"
identifier = "com.example.demo"
version = "0.1.0"

[[window]]
name = "main"
url = "/"
"#;
        std::fs::write(&path, text).unwrap();
        let m = load_manifest(&path).unwrap();
        assert_eq!(m.app.name, "demo");
        assert_eq!(m.window.len(), 1);
        assert!(validate_manifest(&m).is_ok());
        assert!(load_manifest(&dir.join("nope.toml")).is_err());
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn manifest_misplaced_keys_fail_closed() {
        // TOML 陷阱回归：[[window]] 之后的根键会被吞进窗口元素。
        // deny_unknown_fields 让这种错位直接加载失败，而不是静默丢字段。
        let dir = std::env::temp_dir().join(format!("nt_dmisplaced_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("desktop.toml");
        let text = "[app]\nname = \"x\"\nidentifier = \"com.example.x\"\nversion = \"0.1.0\"\n\n[[window]]\nname = \"main\"\nurl = \"/\"\ncommands = [\"a\"]\n";
        std::fs::write(&path, text).unwrap();
        assert!(load_manifest(&path).is_err(), "错位键必须加载失败");
        let _ = std::fs::remove_file(&path);
    }
}

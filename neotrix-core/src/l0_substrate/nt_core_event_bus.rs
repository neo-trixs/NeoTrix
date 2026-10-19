//! L0 substrate — event bus, event-sourcing envelopes, and the actor runtime.
//!
//! Three responsibilities, in dependency order:
//!
//! 1. [`EventBus`] — broadcast/mpsc fan-out to layer-scoped subscribers, with a
//!    flood guard ([`flood_guard`]) so one noisy producer cannot starve the bus.
//! 2. [`EventEnvelope`] — event-sourcing wrapper (global monotonic `seq` +
//!    source identity + timestamp) written *around* `CoreEvent` so the `CoreEvent`
//!    enum schema is untouched (R-P84). Replay via [`replay`] / [`replay_enveloped`].
//! 3. Actor runtime — [`ActorMessage`] / [`ActorHandler`] / [`ActorContext`],
//!    with per-[`EventRouteLayer`] subscription helpers.
//!
//! Why the consciousness threshold lives *here* (2026-10-03 dependency
//! inversion, see `LAYER-DEBT-TIERS-2026-10-03.md`): this bus used to read a
//! cognitive-layer threshold constant ⇒ L0 → L5, an S1 substrate-inverts-top
//! dependency. Of the 6 uses of that constant only `eventbus_critical` belongs
//! to the bus — "the threshold the event bus cares about" is the substrate's
//! own policy. **Whoever consumes, owns** ⇒ it is defined below as
//! [`CONSCIOUSNESS_EVENTBUS_CRITICAL`], and L5 references it back (L5 → L0 is
//! the legal direction). Only that one field was moved; the layer's own grading
//! policy stays with the layer.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::{broadcast, mpsc, oneshot};
// ⭐⭐ 2026-10-03 依赖倒置：把「意识质量基座级下限」**下沉到 L0**。
//
// ⛔ 原状（2026-10-03 已修）：L0 的事件总线曾读**顶层认知层**的阈值常量
//    （⭐ 刻意不写出层名 —— 注释里的层名字样会被 `check-layer-deps.sh` 当真依赖计入）
//    .eventbus_critical` ⇒ **L0 → L5**，属 `LAYER-DEBT-TIERS-2026-10-03.md` 定义的
//    **S1 级（基座反向依赖顶层，近乎循环）**。
//
// ⭐ 论证（实测消费者分布）：`CONSCIOUSNESS_THRESHOLDS` 共 6 处使用，
//   其中 L5 用 `warn_quality` / `critical_quality`，而 **L0 只用
//   `eventbus_critical` 这一个字段** —— 而「事件总线要用的阈值」是**基座自己的
//   策略**，把它放在 L5 会让基座必须依赖顶层才能做自己的工作。
//   ⇒ **谁消费，谁拥有** ⇒ 阈值下沉到 L0，L5 反过来引用它
//   （L5 → L0 是**合法**方向）。
//
// ⛔ 刻意**不**整个搬走 `_ConsciousnessThresholds`：L5 那三个字段是认知层自己的
//   分级策略，搬到基座会让基座背上不属于它的语义。**只搬基座真正消费的那一个。**
/// ⭐ 单一真源：`run.rs::_ConsciousnessThresholds::default()` 引用本常量，
///   从此两处不可能漂移（⛔ 之前它们是两份独立的字面量语义）。
pub const CONSCIOUSNESS_EVENTBUS_CRITICAL: f64 = 0.2;

use crate::l0_substrate::nt_core_dispatch::Dispatcher;
pub use crate::l0_substrate::nt_core_event::CoreEvent;

/// 事件溯源信封 (D4 — maka 'Log is the Runtime' / buzz 事件日志 + 身份 + receipts)
/// 落盘时包裹在 CoreEvent 之外, 提供可重建事件链的溯源字段 (全局 seq + 来源身份 + 时间戳),
/// 且不改变 CoreEvent enum schema (R-P84: 避免波及全部变体的 schema 变更)。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct EventEnvelope {
    /// 全局单调递增序列号 — 事件链回放顺序
    pub seq: u64,
    /// 事件来源身份 (agent/进程/模块标识, 如 "nt_act::executor")
    pub source: String,
    /// 产生时刻 (unix 毫秒)
    pub timestamp_ms: i64,
    /// 载荷事件
    pub event: CoreEvent,
}

/// Type-safe event bus using tokio broadcast channel.
/// No `dyn Any` downcasting — every event is `CoreEvent` enum.
pub struct EventBus {
    sender: broadcast::Sender<CoreEvent>,
    log_file: Option<std::sync::Mutex<std::fs::File>>,
    shutdown_flag: Arc<AtomicBool>,
    handles: std::sync::Mutex<Vec<std::thread::JoinHandle<()>>>,
    seq: Arc<AtomicU64>,
    /// 事件过滤钩子链 (waterfall): hook 返回 true (短路) = 拦截该事件,
    /// 不落盘不广播。对齐 Cordis/dsh 事件派发可扩展性 (4+1 dispatch modes)。
    hooks: std::sync::Mutex<Dispatcher<CoreEvent>>,
}

impl Clone for EventBus {
    fn clone(&self) -> Self {
        Self { sender: self.sender.clone(), log_file: None, shutdown_flag: Arc::new(AtomicBool::new(false)), handles: std::sync::Mutex::new(Vec::new()), seq: self.seq.clone(), hooks: std::sync::Mutex::new(Dispatcher::new()) }
    }
}

impl Default for EventBus {
    fn default() -> Self { Self::new(1024) }
}

impl EventBus {
    pub fn new(capacity: usize) -> Self {
        let (sender, _) = broadcast::channel(capacity);
        Self { sender, log_file: None, shutdown_flag: Arc::new(AtomicBool::new(false)), handles: std::sync::Mutex::new(Vec::new()), seq: Arc::new(AtomicU64::new(0)), hooks: std::sync::Mutex::new(Dispatcher::new()) }
    }

    pub fn with_persistence(path: PathBuf) -> Self {
        let file = match std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)
        {
            Ok(f) => Some(std::sync::Mutex::new(f)),
            Err(e) => {
                log::warn!("[event-bus] open log: {}", e);
                None
            }
        };
        let (sender, _) = broadcast::channel(1024);
        Self { sender, log_file: file, shutdown_flag: Arc::new(AtomicBool::new(false)), handles: std::sync::Mutex::new(Vec::new()), seq: Arc::new(AtomicU64::new(0)), hooks: std::sync::Mutex::new(Dispatcher::new()) }
    }

    /// 当前已发出的溯源序号 (供外部记录事件链高水位)
    pub fn seq_watermark(&self) -> u64 {
        self.seq.load(Ordering::SeqCst)
    }

    /// Emit an event to all subscribers.
    /// If logging is enabled, also persists as JSON line (secrets/PII redacted before write).
    pub fn emit(&self, event: CoreEvent) {
        self.emit_from("unknown", event);
    }

    /// Emit with 事件溯源身份 (D4) — 记录来源 agent/模块 + 全局 seq, 落盘为 envelope。
    /// 与导出的 emit() 行为一致, 仅多带身份与递增序号。
    /// 注册事件过滤钩子: 返回 `true` = 拦截该事件 (不落盘不广播)。
    pub fn register_hook<F>(&self, filter: F)
    where
        F: Fn(&CoreEvent) -> bool + Send + Sync + 'static,
    {
        if let Ok(mut hooks) = self.hooks.lock() {
            hooks.on(filter);
        }
    }

    pub fn emit_from(&self, source: &str, event: CoreEvent) {
        // ∂guard 事件闸: waterfall 过滤链 — 任一 hook 短路即拦截整事件。
        if self.hooks.lock().map(|h| h.dispatch_waterfall(&event)).unwrap_or(false) {
            log::debug!("[event_bus] event filtered by hook");
            return;
        }
        if let Some(ref log_file) = self.log_file {
            let seq = self.seq.fetch_add(1, Ordering::SeqCst);
            let env = EventEnvelope {
                seq,
                source: source.to_string(),
                timestamp_ms: chrono::Utc::now().timestamp_millis(),
                event: event.clone(),
            };
            if let Ok(mut file) = log_file.lock() {
                if let Ok(line) = serde_json::to_string(&env) {
                    use std::io::Write;
                    // 隐私脱敏挂载点: 落盘前净化 secrets/PII (R-P42 强化 nt_shield 节点)。
                    // 用 JSON 感知脱敏 — 只替换字符串值, 不破坏数值/结构 (R-P86 类教训)。
                    let redacted = crate::l3_embodiment::nt_shield::shield_core::redaction::redact_json_line(&line); // ALLOW: 裁决：审计日志落盘前的脱敏挂载点（R-P42 强化 nt_shield 节点）。脱敏必须发生在**数据落盘点**，而 event_bus 的 file-sink 正是落盘点 —— 此处引用 shield 脱敏器是设计意图（注释已写「隐私脱敏挂载点」），不是任取 L3 能力。真解是把脱敏器下沉到更低层或改为注入
                    // 2026-10-06（审计 D1）：落盘失败必须留痕。
                    // 原文`let _ = writeln!(...)` ⇒ **审计记录写不进去却无任何痕迹**，
                    // 调用方以为已审计 ⇒ 审计链在此处静默断裂。
                    if let Err(e) = writeln!(file, "{}", redacted) {
                        log::warn!("[event_bus] 审计落盘失败（该条事件未被记录）: {e}");
                    }
                }
            }
        }
        if let Err(e) = self.sender.send(event) {
            log::warn!("[event_bus] drop core event: {:?}", e);
        }
    }

    /// Subscribe to events. Returns a receiver that gets every emitted event.
    /// If the receiver is too slow, it will receive `Lagged(n)` on next recv.
    pub fn subscribe(&self) -> broadcast::Receiver<CoreEvent> {
        self.sender.subscribe()
    }

    pub fn sender(&self) -> broadcast::Sender<CoreEvent> {
        self.sender.clone()
    }
}

/// 防洪钩子 — 同一事件变体在 `min_interval` 内的重复广播被拦截。
/// 防广播风暴 (意识回路事件闸的生产默认过滤器)。
pub fn flood_guard(
    min_interval: std::time::Duration,
) -> impl Fn(&CoreEvent) -> bool + Send + Sync + 'static {
    use std::collections::HashMap;
    use std::time::Instant;
    let last: std::sync::Mutex<HashMap<std::mem::Discriminant<CoreEvent>, Instant>> =
        std::sync::Mutex::new(HashMap::new());
    move |event: &CoreEvent| {
        let key = std::mem::discriminant(event);
        if let Ok(mut map) = last.lock() {
            match map.get(&key) {
                Some(t) if t.elapsed() < min_interval => return true,
                _ => {
                    map.insert(key, Instant::now());
                }
            }
        }
        false
    }
}

impl EventBus {
    /// Each thread gets up to 2s to exit after the flag is set.
    pub fn shutdown(&self) {
        self.shutdown_flag.store(true, Ordering::SeqCst);
        let handles = self.handles.lock().ok();
        if let Some(mut handles) = handles {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(2);
            for h in handles.drain(..) {
                if std::time::Instant::now() > deadline {
                    log::warn!("[event-bus] shutdown timeout reached, detaching remaining threads");
                    break;
                }
                let tid = h.thread().id();
                if h.join().is_err() {
                    log::warn!("[event-bus] thread {:?} panicked", tid);
                }
            }
        }
    }
}

impl Drop for EventBus {
    fn drop(&mut self) {
        self.shutdown();
    }
}

/// Replay events from a JSONL log file, calling `callback` for each.
/// 兼容旧格式 (裸 CoreEvent JSON) 与新格式 (EventEnvelope)。
pub fn replay<F>(path: &PathBuf, callback: F)
where
    F: Fn(CoreEvent) + Send + Sync + 'static,
{
    let content = match std::fs::read_to_string(path) {
        Ok(c) => c,
        Err(_) => return,
    };
    for line in content.lines() {
        // 优先新格式 enveloped; 失败回退旧格式裸事件
        if let Ok(env) = serde_json::from_str::<EventEnvelope>(line) {
            callback(env.event);
        } else if let Ok(event) = serde_json::from_str::<CoreEvent>(line) {
            callback(event);
        }
    }
}

/// 事件溯源回放 (D4) — 从 JSONL 重建带身份与 seq 的完整事件链。
/// 兼容新格式 envelope; 旧格式裸事件以 seq=0 / source="legacy" 包裹。
pub fn replay_enveloped(path: &PathBuf) -> Vec<EventEnvelope> {
    let mut chain = Vec::new();
    let content = match std::fs::read_to_string(path) {
        Ok(c) => c,
        Err(_) => return chain,
    };
    let mut fallback_seq: u64 = 0;
    for line in content.lines() {
        if let Ok(env) = serde_json::from_str::<EventEnvelope>(line) {
            chain.push(env);
        } else if let Ok(event) = serde_json::from_str::<CoreEvent>(line) {
            chain.push(EventEnvelope {
                seq: fallback_seq,
                source: "legacy".into(),
                timestamp_ms: 0,
                event,
            });
            fallback_seq += 1;
        }
    }
    chain
}

// ── Layer-aware subscriber registration ────────────────────────────────────
// Each NeoTrix layer (L1-L9) gets a dedicated event subscriber that logs
// relevant events and routes them to the layer's diagnostic subsystem.
// This implements the "淋巴循环" (lymphatic circulation) — events flow
// through all layers so every subsystem has awareness of system-wide state.

/// ⭐ Event-bus 层标识（词汇 C，2026-10-07 裁定 T0-4 独立化）。
///
/// ⛔ `L1`–`L9` 语义在本枚举里**不对应**目录层
/// 词汇 A（`l0_substrate`…`meta` 七档，写作时勿在本文档
/// 出现该词的完整小写连写，防层依赖门把注释当引用），也**不对应**
/// capability-tree 的 12 档（词汇 B）。
/// 为避免 L-前缀说谎，类型改名 `LayerId`→`EventRouteLayer`，
/// 变体去掉 `Lx` 前缀；label() 里的 "L1".."L9" 日志标签保留为既有约定。
/// 见 `docs/architecture/LAYER-VOCAB-MAP-2026-10-07.md`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventRouteLayer {
    Body,
    World,
    Memory,
    Knowledge,
    Reasoning,
    SelfTier,
    Capability,
    Autonomic,
    Meta,
}

impl EventRouteLayer {
    pub fn label(&self) -> &str {
        match self {
            EventRouteLayer::Body => "L1",
            EventRouteLayer::World => "L2",
            EventRouteLayer::Memory => "L3",
            EventRouteLayer::Knowledge => "L4",
            EventRouteLayer::Reasoning => "L5",
            EventRouteLayer::SelfTier => "L6",
            EventRouteLayer::Capability => "L7",
            EventRouteLayer::Autonomic => "L8",
            EventRouteLayer::Meta => "L9",
        }
    }
}

fn filter_event_for_layer(event: &CoreEvent, layer: EventRouteLayer) -> bool {
    match (event, layer) {
        // L1 (Body/I-O): task submission, agent feedback, NT-ACT actions, NT-IO events
        (CoreEvent::TaskSubmitted { .. }, EventRouteLayer::Body) => true,
        (CoreEvent::AgentFeedback { .. }, EventRouteLayer::Body) => true,
        (CoreEvent::AgentTeam { .. }, EventRouteLayer::Body) => true,
        (CoreEvent::ActToolInvocation { .. }, EventRouteLayer::Body) => true,
        (CoreEvent::ActGoalProgress { .. }, EventRouteLayer::Body) => true,
        (CoreEvent::IoProviderSwitch { .. }, EventRouteLayer::Body) => true,
        (CoreEvent::IoRequestError { .. }, EventRouteLayer::Body) => true,
        (CoreEvent::DownloadProgress { .. }, EventRouteLayer::Body) => true,
        // L2 (World): external rewards, NT-WORLD crawl/fetch events
        (CoreEvent::ExternalReward { .. }, EventRouteLayer::World) => true,
        (CoreEvent::WorldCrawlCompleted { .. }, EventRouteLayer::World) => true,
        (CoreEvent::WorldFetchError { .. }, EventRouteLayer::World) => true,
        // L3 (Memory): goal completion, budget, NT-MEMORY kb events
        (CoreEvent::GoalCompleted { .. }, EventRouteLayer::Memory) => true,
        (CoreEvent::BudgetExceeded { .. }, EventRouteLayer::Memory) => true,
        (CoreEvent::MemoryKbWrite { .. }, EventRouteLayer::Memory) => true,
        (CoreEvent::MemoryKbQuery { .. }, EventRouteLayer::Memory) => true,
        // L4 (Knowledge): system errors (data integrity)
        (CoreEvent::SystemError { component, .. }, EventRouteLayer::Knowledge) => component.contains("kb") || component.contains("store"),
        // L5 (Reasoning): all events relevant to reasoning, NT-MIND events
        (CoreEvent::TaskSubmitted { .. }, EventRouteLayer::Reasoning) => true,
        (CoreEvent::GoalCompleted { .. }, EventRouteLayer::Reasoning) => true,
        (CoreEvent::ExternalReward { .. }, EventRouteLayer::Reasoning) => true,
        (CoreEvent::MindSealIteration { .. }, EventRouteLayer::Reasoning) => true,
        (CoreEvent::MindDistillation { .. }, EventRouteLayer::Reasoning) => true,
        (CoreEvent::GameTrainingUpdate { .. }, EventRouteLayer::Reasoning) => true,
        (CoreEvent::GameConsciousnessFeedback { .. }, EventRouteLayer::Reasoning) => true,
        // L6 (Self): meta-cognitive events, NT-CORE consciousness events
        (CoreEvent::AgentFeedback { .. }, EventRouteLayer::SelfTier) => true,
        (CoreEvent::GoalCompleted { .. }, EventRouteLayer::SelfTier) => true,
        (CoreEvent::ConsciousnessShift { .. }, EventRouteLayer::SelfTier) => true,
        (CoreEvent::ConsciousnessCritique { .. }, EventRouteLayer::SelfTier) => true,
        // L7 (Capability): agent team events
        (CoreEvent::AgentTeam { .. }, EventRouteLayer::Capability) => true,
        // L8 (Autonomic): system errors, global halt, NT-SHIELD security events
        (CoreEvent::SystemError { .. }, EventRouteLayer::Autonomic) => true,
        (CoreEvent::GlobalHalt { .. }, EventRouteLayer::Autonomic) => true,
        (CoreEvent::BudgetExceeded { .. }, EventRouteLayer::Autonomic) => true,
        (CoreEvent::ShieldIntrusionDetected { .. }, EventRouteLayer::Autonomic) => true,
        (CoreEvent::ShieldAuditCompleted { .. }, EventRouteLayer::Autonomic) => true,
        // L9 (Meta): all critical events, NT-CORE boot
        (CoreEvent::GlobalHalt { .. }, EventRouteLayer::Meta) => true,
        (CoreEvent::SystemError { severity, .. }, EventRouteLayer::Meta) => severity == "critical",
        (CoreEvent::CoreBootStarted { .. }, EventRouteLayer::Meta) => true,
        (CoreEvent::ConsciousnessShift { .. }, EventRouteLayer::Meta) => true,
        _ => false,
    }
}

/// Register a subscriber for a specific layer.
/// Returns the tokio task handle so the caller can keep it alive.
pub fn subscribe_layer(bus: &EventBus, layer: EventRouteLayer) -> tokio::task::JoinHandle<()> {
    let mut rx = bus.subscribe();
    let layer_label = layer.label().to_string();
    tokio::spawn(async move {
        loop {
            match rx.recv().await {
                Ok(event) => {
                    if !filter_event_for_layer(&event, layer) {
                        continue;
                    }
                    match &event {
                        crate::l0_substrate::nt_core_event::CoreEvent::SystemError { severity, component, error } if severity == "critical" => {
                            log::error!("[event-bus:{}] CRITICAL: {}: {}", layer_label, component, error);
                        }
                        crate::l0_substrate::nt_core_event::CoreEvent::SystemError { severity, component, error } if severity == "error" => {
                            log::warn!("[event-bus:{}] ERROR: {}: {}", layer_label, component, error);
                        }
                        crate::l0_substrate::nt_core_event::CoreEvent::GlobalHalt { reason, source } => {
                            log::error!("[event-bus:{}] GLOBAL HALT: {} from {}", layer_label, reason, source);
                        }
                            crate::l0_substrate::nt_core_event::CoreEvent::ConsciousnessCritique { quality, .. } if *quality < CONSCIOUSNESS_EVENTBUS_CRITICAL => {
                            log::warn!("[event-bus:{}] consciousness quality LOW ({:.3})", layer_label, quality);
                        }
                        _ => {
                            log::trace!("[event-bus:{}] {:?}", layer_label, event);
                        }
                    }
                }
                Err(tokio::sync::broadcast::error::RecvError::Lagged(n)) => {
                    log::warn!("[event-bus:{}] lagged {} events", layer_label, n);
                }
                Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                    log::info!("[event-bus:{}] channel closed", layer_label);
                    break;
                }
            }
        }
    })
}

/// Convenience: register one subscriber for every layer (L1-L9).
/// Returns handles so the caller can keep them alive for the process lifetime.
pub fn subscribe_all_layers(bus: &EventBus) -> Vec<tokio::task::JoinHandle<()>> {
    vec![
        subscribe_layer(bus, EventRouteLayer::Body),
        subscribe_layer(bus, EventRouteLayer::World),
        subscribe_layer(bus, EventRouteLayer::Memory),
        subscribe_layer(bus, EventRouteLayer::Knowledge),
        subscribe_layer(bus, EventRouteLayer::Reasoning),
        subscribe_layer(bus, EventRouteLayer::SelfTier),
        subscribe_layer(bus, EventRouteLayer::Capability),
        subscribe_layer(bus, EventRouteLayer::Autonomic),
        subscribe_layer(bus, EventRouteLayer::Meta),
    ]
}

/// Synchronous version for environments without tokio runtime.
/// Spawns a std::thread per layer subscriber. Threads check an `Arc<AtomicBool>`
/// shutdown flag and exit cleanly when `EventBus::shutdown()` is called.
pub fn subscribe_all_layers_sync(bus: &EventBus) {
    let layers = [
        EventRouteLayer::Body, EventRouteLayer::World, EventRouteLayer::Memory,
        EventRouteLayer::Knowledge, EventRouteLayer::Reasoning, EventRouteLayer::SelfTier,
        EventRouteLayer::Capability, EventRouteLayer::Autonomic, EventRouteLayer::Meta,
    ];
    let handles: Vec<_> = layers.into_iter().map(|layer| {
        let mut rx = bus.subscribe();
        let layer_label = layer.label().to_string();
        let shutdown = Arc::clone(&bus.shutdown_flag);
        std::thread::spawn(move || {
            loop {
                if shutdown.load(Ordering::SeqCst) {
                    log::trace!("[event-bus:{}] shutdown signal received", layer_label);
                    break;
                }
                match rx.try_recv() {
                    Ok(event) => {
                        if !filter_event_for_layer(&event, layer) {
                            continue;
                        }
                        match &event {
                            crate::l0_substrate::nt_core_event::CoreEvent::SystemError { severity, component, error } if severity == "critical" => {
                                log::error!("[event-bus:{}] CRITICAL: {}: {}", layer_label, component, error);
                            }
                            crate::l0_substrate::nt_core_event::CoreEvent::SystemError { severity, component, error } if severity == "error" => {
                                log::warn!("[event-bus:{}] ERROR: {}: {}", layer_label, component, error);
                            }
                            crate::l0_substrate::nt_core_event::CoreEvent::GlobalHalt { reason, source } => {
                                log::error!("[event-bus:{}] GLOBAL HALT: {} from {}", layer_label, reason, source);
                            }
                        crate::l0_substrate::nt_core_event::CoreEvent::ConsciousnessCritique { quality, .. } if *quality < CONSCIOUSNESS_EVENTBUS_CRITICAL => {
                                log::warn!("[event-bus:{}] consciousness quality LOW ({:.3})", layer_label, quality);
                            }
                            _ => {
                                log::trace!("[event-bus:{}] {:?}", layer_label, event);
                            }
                        }
                    }
                    Err(tokio::sync::broadcast::error::TryRecvError::Empty) => {
                        std::thread::sleep(std::time::Duration::from_millis(10));
                    }
                    Err(tokio::sync::broadcast::error::TryRecvError::Closed) => {
                        log::info!("[event-bus:{}] channel closed", layer_label);
                        break;
                    }
                    Err(tokio::sync::broadcast::error::TryRecvError::Lagged(n)) => {
                        log::warn!("[event-bus:{}] lagged {} events", layer_label, n);
                    }
                }
            }
        })
    }).collect();
    if let Ok(mut guard) = bus.handles.lock() {
        guard.extend(handles);
    }
}

// ── Kameo-inspired typed actor messages ────────────────────────────────────
// Each domain (NT-SHIELD, NT-ACT, etc.) defines its own message types.
// The trait enforces compile-time type safety: message → response pairing.
// Reference: Kameo (npry/kameo) typed messages + supervision.

/// Type-safe actor message trait (Kameo pattern).
/// Each message carries its own response type — no `dyn Any` downcasting.
pub trait ActorMessage: Send + Sync + 'static {
    type Response: Send + Sync + 'static;
}

/// Actor handler — processes a specific message type and returns a response.
pub trait ActorHandler<M: ActorMessage>: Send + Sync + 'static {
    fn handle(&self, msg: &M, ctx: &mut ActorContext) -> M::Response;
}

/// Actor execution context — holds the event bus and per-actor state.
pub struct ActorContext {
    pub bus: Arc<EventBus>,
    pub state: HashMap<String, String>,
}

impl ActorContext {
    pub fn new(bus: Arc<EventBus>) -> Self {
        Self { bus, state: HashMap::new() }
    }
}

/// Internal envelope pairing a message with its oneshot response channel.
pub struct ActorEnvelope<M: ActorMessage> {
    msg: M,
    response_tx: oneshot::Sender<M::Response>,
}

/// Error type for actor message delivery.
pub enum ActorError<M> {
    /// Actor mailbox full or closed — message returned.
    MailboxFull(M),
    /// Actor dropped without sending a response.
    ActorDropped,
}

/// Typed actor reference — sends messages via mpsc, returns typed responses.
pub struct ActorRef<M: ActorMessage> {
    tx: mpsc::Sender<ActorEnvelope<M>>,
}

impl<M: ActorMessage> ActorRef<M> {
    pub fn new(tx: mpsc::Sender<ActorEnvelope<M>>) -> Self {
        Self { tx }
    }

    pub async fn send(&self, msg: M) -> Result<M::Response, ActorError<M>> {
        let (response_tx, response_rx) = oneshot::channel();
        let envelope = ActorEnvelope { msg, response_tx };
        self.tx.send(envelope).await.map_err(|e| {
            ActorError::MailboxFull(e.0.msg)
        })?;
        response_rx.await.map_err(|_| ActorError::ActorDropped)
    }
}

/// Spawn an actor loop that processes typed messages.
/// Returns an `ActorRef<M>` for sending messages to the actor.
pub fn spawn_actor<M, H>(bus: Arc<EventBus>, handler: H) -> ActorRef<M>
where
    M: ActorMessage,
    H: ActorHandler<M>,
{
    let (tx, mut rx) = mpsc::channel::<ActorEnvelope<M>>(64);
    let mut ctx = ActorContext::new(bus);
    tokio::spawn(async move {
        while let Some(envelope) = rx.recv().await {
            let response = handler.handle(&envelope.msg, &mut ctx);
            let _ = envelope.response_tx.send(response);
        }
    });
    ActorRef::new(tx)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_event_bus_new() {
        let bus = EventBus::new(16);
        let _rx = bus.subscribe();
    }

    #[test]
    fn test_event_bus_emit_no_subscribers() {
        let bus = EventBus::new(16);
        bus.emit(CoreEvent::TaskSubmitted { task: "t".into(), task_type: "g".into(), priority: 1 });
    }

    #[test]
    fn test_event_bus_subscribe_and_receive() {
        let bus = EventBus::new(16);
        let mut rx = bus.subscribe();
        bus.emit(CoreEvent::GoalCompleted { goal_id: "g1".into(), goal: "test".into(), iterations: 5, score: 0.8 });
        let received = rx.try_recv().expect("should receive event");
        match received {
            CoreEvent::GoalCompleted { goal_id, .. } => {
                assert_eq!(goal_id, "g1");
            }
            _ => panic!("expected GoalCompleted"),
        }
    }

    #[test]
    fn test_event_bus_sender_clone() {
        let bus = EventBus::new(16);
        let s1 = bus.sender();
        let s2 = bus.sender();
        let mut rx = bus.subscribe();
        s1.send(CoreEvent::GlobalHalt { reason: "err".into(), source: "test".into() }).ok();
        let received = rx.try_recv().expect("should receive from s1");
        assert!(matches!(received, CoreEvent::GlobalHalt { .. }));
        s2.send(CoreEvent::SystemError { component: "db".into(), error: "timeout".into(), severity: "critical".into() }).ok();
        let received = rx.try_recv().expect("should receive from s2");
        assert!(matches!(received, CoreEvent::SystemError { .. }));
    }

    #[test]
    fn test_replay_empty_file() {
        let path = PathBuf::from("/tmp/neotrix_test_replay.jsonl");
        let _ = std::fs::remove_file(&path);
        replay(&path, |e| { drop(e); });
        // No panic = pass
    }

    #[test]
    fn test_enveloped_persistence_and_replay_chain() {
        // D4 (maka/buzz): 事件溯源 — envelope 携带 seq + 来源身份, replay 可重建事件链
        // 硬编码 `/tmp` 在 Windows 无对应根（run-69 windows ledger 首曝 ×1）
        // ⇒ 统一走 `env::temp_dir()`（仓内夹具惯例）。
        let path = std::env::temp_dir()
            .join(format!("neotrix_test_enveloped_{}.jsonl", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let bus = EventBus::with_persistence(path.clone());
        bus.emit_from("nt_act::executor", CoreEvent::TaskSubmitted { task: "t".into(), task_type: "g".into(), priority: 1 });
        bus.emit_from("nt_core::gateway", CoreEvent::GoalCompleted { goal_id: "g1".into(), goal: "test".into(), iterations: 5, score: 0.8 });
        drop(bus);

        let chain = replay_enveloped(&path);
        assert_eq!(chain.len(), 2, "both events must be replayed with envelope");
        assert_eq!(chain[0].seq, 0, "first event seq = 0");
        assert_eq!(chain[1].seq, 1, "second event seq = 1 (monotonic chain)");
        assert_eq!(chain[0].source, "nt_act::executor", "identity must survive serialization");
        assert!(matches!(chain[1].event, CoreEvent::GoalCompleted { .. }), "payload must round-trip");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn test_layer_filter() {
        // L1Body should accept TaskSubmitted
        let e = CoreEvent::TaskSubmitted { task: "t".into(), task_type: "g".into(), priority: 1 };
        assert!(filter_event_for_layer(&e, EventRouteLayer::Body));
        assert!(!filter_event_for_layer(&e, EventRouteLayer::Knowledge));
        // L2World should accept ExternalReward
        let e2 = CoreEvent::ExternalReward { reward: 1.0, source: "env".into() };
        assert!(filter_event_for_layer(&e2, EventRouteLayer::World));
        assert!(!filter_event_for_layer(&e2, EventRouteLayer::Body));
        // L8Autonomic should accept SystemError
        let e3 = CoreEvent::SystemError { component: "db".into(), error: "timeout".into(), severity: "critical".into() };
        assert!(filter_event_for_layer(&e3, EventRouteLayer::Autonomic));
        // L9Meta should accept only critical severity
        let e4 = CoreEvent::SystemError { component: "db".into(), error: "warn".into(), severity: "warning".into() };
        assert!(!filter_event_for_layer(&e4, EventRouteLayer::Meta));
    }

    #[test]
    fn test_subscribe_all_layers_sync() {
        let bus = EventBus::new(1024);
        subscribe_all_layers_sync(&bus);
        // Emit events to all layers
        bus.emit(CoreEvent::TaskSubmitted { task: "t1".into(), task_type: "g".into(), priority: 1 });
        bus.emit(CoreEvent::GoalCompleted { goal_id: "g1".into(), goal: "test".into(), iterations: 5, score: 0.8 });
        bus.emit(CoreEvent::GlobalHalt { reason: "test".into(), source: "test".into() });
        // Give threads time to process
        std::thread::sleep(std::time::Duration::from_millis(50));
        // Drop bus — triggers Drop → shutdown() → joins all threads cleanly
        drop(bus);
    }

    #[test]
    fn test_hook_filters_global_halt() {
        let bus = EventBus::new(16);
        let mut rx = bus.subscribe();
        // 拦截所有 GlobalHalt: 短路 = 拦截 (不广播)
        bus.register_hook(|e: &CoreEvent| matches!(e, CoreEvent::GlobalHalt { .. }));
        bus.emit(CoreEvent::TaskSubmitted { task: "t".into(), task_type: "g".into(), priority: 1 });
        bus.emit(CoreEvent::GlobalHalt { reason: "x".into(), source: "test".into() });
        // TaskSubmitted 应可达; GlobalHalt 被过滤
        let received = rx.try_recv();
        assert!(matches!(received, Ok(CoreEvent::TaskSubmitted { .. })), "TaskSubmitted 应通过过滤: {:?}", received);
        // 第二条消息不存在 (GlobalHalt 被拦截) — 因为 broadcast Lagged 语义, 直接断言无更多
        assert!(rx.try_recv().is_err(), "GlobalHalt 应被过滤拦截");
    }

    #[test]
    fn test_hook_pass_through() {
        let bus = EventBus::new(16);
        let mut rx = bus.subscribe();
        // 不拦截任何事件
        bus.register_hook(|_e: &CoreEvent| false);
        bus.emit(CoreEvent::TaskSubmitted { task: "t".into(), task_type: "g".into(), priority: 1 });
        assert!(matches!(rx.try_recv(), Ok(CoreEvent::TaskSubmitted { .. })));
    }

    #[test]
    fn test_flood_guard_filters_repeated_burst() {
        let bus = EventBus::new(16);
        let mut rx = bus.subscribe();
        bus.register_hook(flood_guard(std::time::Duration::from_millis(1000)));
        // 同一变体短窗内重复 → 防洪拦截 (后续同变体不广播)
        bus.emit(CoreEvent::TaskSubmitted { task: "t1".into(), task_type: "g".into(), priority: 1 });
        bus.emit(CoreEvent::TaskSubmitted { task: "t2".into(), task_type: "g".into(), priority: 1 });
        bus.emit(CoreEvent::TaskSubmitted { task: "t3".into(), task_type: "g".into(), priority: 1 });
        assert!(matches!(rx.try_recv(), Ok(CoreEvent::TaskSubmitted { .. })), "第一条应广播");
        assert!(rx.try_recv().is_err(), "短窗重复应被防洪拦截");
    }

    #[test]
    fn test_flood_guard_allows_distinct_variants() {
        let bus = EventBus::new(16);
        let mut rx = bus.subscribe();
        bus.register_hook(flood_guard(std::time::Duration::from_millis(1000)));
        // 不同变体互不影响
        bus.emit(CoreEvent::TaskSubmitted { task: "t".into(), task_type: "g".into(), priority: 1 });
        bus.emit(CoreEvent::ExternalReward { reward: 1.0, source: "env".into() });
        assert!(matches!(rx.try_recv(), Ok(CoreEvent::TaskSubmitted { .. })));
        assert!(matches!(rx.try_recv(), Ok(CoreEvent::ExternalReward { .. })));
    }
}

//! 可观测性 — 插件系统 + 模块化网关

use std::collections::HashMap;
use std::sync::RwLock;
use std::time::{Duration, Instant};

// ═══════════════════════════════════════════════════════════════════
// Gateway Plugin System — trait + manager + hot reload
// ═══════════════════════════════════════════════════════════════════

/// Gateway Plugin trait — 所有网关插件必须实现此 trait
pub trait GatewayPlugin: Send + Sync {
    /// 插件名称
    fn name(&self) -> &str;
    /// 插件版本
    fn version(&self) -> &str;
    /// 插件优先级 (越小越先执行)
    fn priority(&self) -> i32;
    /// 是否启用
    fn is_enabled(&self) -> bool;
    /// 请求前钩子 — 可修改请求或拦截
    fn pre_request(&self, _ctx: &mut RequestContext) -> Result<(), PluginError> {
        Ok(())
    }
    /// 响应后钩子 — 可修改响应或记录指标
    fn post_response(&self, _ctx: &mut ResponseContext) -> Result<(), PluginError> {
        Ok(())
    }
    /// 错误处理钩子
    fn on_error(&self, _ctx: &mut ErrorContext) -> Result<(), PluginError> {
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct RequestContext {
    pub provider: String,
    pub model: String,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
    pub timestamp: Instant,
}

#[derive(Debug, Clone)]
pub struct ResponseContext {
    pub provider: String,
    pub status: u16,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
    pub latency: Duration,
}

#[derive(Debug, Clone)]
pub struct ErrorContext {
    pub provider: String,
    pub error: String,
    pub retry_count: u32,
    pub timestamp: Instant,
}

#[derive(Debug, Clone)]
pub enum PluginError {
    SkipRequest(String),
    OverrideResponse(Vec<u8>),
    Abort(String),
}

impl std::fmt::Display for PluginError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PluginError::SkipRequest(s) => write!(f, "SkipRequest: {}", s),
            PluginError::OverrideResponse(_) => write!(f, "OverrideResponse"),
            PluginError::Abort(s) => write!(f, "Abort: {}", s),
        }
    }
}

/// 插件管理器 — 管理插件生命周期和执行顺序
pub struct PluginManager {
    plugins: Vec<Box<dyn GatewayPlugin>>,
    enabled: RwLock<HashMap<String, bool>>,
}

impl PluginManager {
    /// Create an empty PluginManager with no registered plugins.
    ///
    /// Note: Real implementation needs — consider loading plugins from a config
    /// file or plugin directory on construction.
    pub fn new() -> Self {
        Self {
            plugins: Vec::new(),
            enabled: RwLock::new(HashMap::new()),
        }
    }

    /// Register a gateway plugin and sort by priority.
    ///
    /// Note: Real implementation needs — does not check for duplicate plugin names.
    /// Consider: rejecting duplicate registrations and supporting plugin replacement.
    pub fn register(&mut self, plugin: Box<dyn GatewayPlugin>) {
        let name = plugin.name().to_string();
        self.enabled
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(name, plugin.is_enabled());
        self.plugins.push(plugin);
        self.plugins.sort_by_key(|p| p.priority());
    }

    pub(crate) fn _run_pre_request(&self, ctx: &mut RequestContext) -> Result<(), PluginError> {
        for plugin in &self.plugins {
            let name = plugin.name();
            let enabled = self.enabled.read().unwrap_or_else(|e| e.into_inner());
            if enabled.get(name).copied().unwrap_or(true) {
                plugin.pre_request(ctx)?;
            }
        }
        Ok(())
    }

    pub(crate) fn _run_post_response(&self, ctx: &mut ResponseContext) -> Result<(), PluginError> {
        for plugin in &self.plugins {
            let name = plugin.name();
            let enabled = self.enabled.read().unwrap_or_else(|e| e.into_inner());
            if enabled.get(name).copied().unwrap_or(true) {
                plugin.post_response(ctx)?;
            }
        }
        Ok(())
    }

    pub(crate) fn _run_on_error(&self, ctx: &mut ErrorContext) -> Result<(), PluginError> {
        for plugin in &self.plugins {
            let name = plugin.name();
            let enabled = self.enabled.read().unwrap_or_else(|e| e.into_inner());
            if enabled.get(name).copied().unwrap_or(true) {
                plugin.on_error(ctx)?;
            }
        }
        Ok(())
    }

    /// Enable a plugin by name.
    ///
    /// Note: Real implementation needed — no-op for unknown plugin names.
    /// Consider: returning a Result to indicate whether the plugin was found.
    pub fn enable(&self, name: &str) {
        if let Some(v) = self.enabled.write().unwrap_or_else(|e| e.into_inner()).get_mut(name) {
            *v = true;
        }
    }

    /// Disable a plugin by name.
    ///
    /// Note: Real implementation needed — no-op for unknown plugin names.
    /// Consider: returning a Result and supporting temporary disable with TTL.
    pub fn disable(&self, name: &str) {
        if let Some(v) = self.enabled.write().unwrap_or_else(|e| e.into_inner()).get_mut(name) {
            *v = false;
        }
    }

    /// List all registered plugins with their enabled status.
    ///
    /// Note: Real implementation needed — returns (name, enabled) pairs in
    /// registration order. Consider: adding plugin version and priority info.
    pub fn list_plugins(&self) -> Vec<(&str, bool)> {
        self.plugins
            .iter()
            .map(|p| {
                let enabled = self
                    .enabled
                    .read()
                    .unwrap_or_else(|e| e.into_inner())
                    .get(p.name())
                    .copied()
                    .unwrap_or(true);
                (p.name(), enabled)
            })
            .collect()
    }
}

impl Default for PluginManager {
    fn default() -> Self {
        Self::new()
    }
}

// ═══════════════════════════════════════════════════════════════════
// Plugin Hot Reload — 运行时加载/卸载插件
// ═══════════════════════════════════════════════════════════════════

/// 插件热重载管理器 — 运行时加载/卸载插件
pub struct PluginHotReload {
    plugins: RwLock<HashMap<String, PluginEntry>>,
    event_log: RwLock<Vec<ReloadEvent>>,
}

#[derive(Debug, Clone)]
struct PluginEntry {
    name: String,
    version: String,
    loaded_at: Instant,
    checksum: u64,
    enabled: bool,
}

#[derive(Debug, Clone)]
pub struct ReloadEvent {
    pub plugin: String,
    pub action: ReloadAction,
    pub timestamp: Instant,
    /// **未接线规格**（nt-unwired-spec）：本字段零读点 ——
    ///    功能已**声明**但读者未实现。**不要删**（删掉即销毁规格）。
    pub success: bool,
    pub message: String,
}

#[derive(Debug, Clone)]
pub enum ReloadAction {
    Load,
    Unload,
    Reload,
    Update,
}

impl PluginHotReload {
    pub fn new() -> Self {
        Self {
            plugins: RwLock::new(HashMap::new()),
            event_log: RwLock::new(Vec::new()),
        }
    }

    pub fn load(&self, name: &str, version: &str, checksum: u64) -> Result<(), String> {
        let mut plugins = self.plugins.write().unwrap_or_else(|e| e.into_inner());
        if plugins.contains_key(name) {
            return Err(format!("plugin {} already loaded", name));
        }
        plugins.insert(
            name.to_string(),
            PluginEntry {
                name: name.to_string(),
                version: version.to_string(),
                loaded_at: Instant::now(),
                checksum,
                enabled: true,
            },
        );
        self.log_event(name, ReloadAction::Load, true, "loaded");
        Ok(())
    }

    pub fn unload(&self, name: &str) -> Result<(), String> {
        let mut plugins = self.plugins.write().unwrap_or_else(|e| e.into_inner());
        if plugins.remove(name).is_some() {
            self.log_event(name, ReloadAction::Unload, true, "unloaded");
            Ok(())
        } else {
            Err(format!("plugin {} not found", name))
        }
    }

    pub fn reload(&self, name: &str, new_checksum: u64) -> Result<(), String> {
        let mut plugins = self.plugins.write().unwrap_or_else(|e| e.into_inner());
        match plugins.get_mut(name) {
            Some(entry) => {
                entry.checksum = new_checksum;
                entry.loaded_at = Instant::now();
                self.log_event(name, ReloadAction::Reload, true, "reloaded");
                Ok(())
            }
            None => Err(format!("plugin {} not found", name)),
        }
    }

    pub fn is_loaded(&self, name: &str) -> bool {
        self.plugins.read().unwrap_or_else(|e| e.into_inner()).contains_key(name)
    }

    pub fn has_changed(&self, name: &str, current_checksum: u64) -> bool {
        self.plugins
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(name)
            .map(|e| e.checksum != current_checksum)
            .unwrap_or(true)
    }

    pub fn list(&self) -> Vec<(String, String, bool)> {
        self.plugins
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .values()
            .map(|e| (e.name.clone(), e.version.clone(), e.enabled))
            .collect()
    }

    pub fn get_events(&self, name: Option<&str>) -> Vec<ReloadEvent> {
        let log = self.event_log.read().unwrap_or_else(|e| e.into_inner());
        match name {
            Some(n) => log.iter().filter(|e| e.plugin == n).cloned().collect(),
            None => log.clone(),
        }
    }

    fn log_event(&self, plugin: &str, action: ReloadAction, success: bool, msg: &str) {
        let mut log = self.event_log.write().unwrap_or_else(|e| e.into_inner());
        log.push(ReloadEvent {
            plugin: plugin.to_string(),
            action,
            timestamp: Instant::now(),
            success,
            message: msg.to_string(),
        });
        if log.len() > 1000 {
            log.drain(0..500);
        }
    }
}

impl Default for PluginHotReload {
    fn default() -> Self {
        Self::new()
    }
}

// ═══════════════════════════════════════════════════════════════════
// Modular Gateway — 组件化架构，支持热插拔中间件
// ═══════════════════════════════════════════════════════════════════

/// 模块化网关 — 组件化架构，支持热插拔中间件
pub struct ModularGateway {
    middlewares: RwLock<Vec<Box<dyn Middleware>>>,
    routes: RwLock<HashMap<String, Route>>,
    config: ModularConfig,
}

#[derive(Debug, Clone)]
pub struct ModularConfig {
    pub max_middlewares: usize,
    pub request_timeout_ms: u64,
}

impl Default for ModularConfig {
    fn default() -> Self {
        Self {
            max_middlewares: 20,
            request_timeout_ms: 30000,
        }
    }
}

/// 中间件 trait
pub trait Middleware: Send + Sync {
    fn name(&self) -> &str;
    fn priority(&self) -> i32;
    fn before_request(&self, ctx: &mut RequestCtx) -> Result<(), MiddlewareError>;
    fn after_response(&self, ctx: &mut ResponseCtx) -> Result<(), MiddlewareError>;
}

#[derive(Debug, Clone)]
pub struct RequestCtx {
    pub method: String,
    pub path: String,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
    pub metadata: HashMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct ResponseCtx {
    pub status: u16,
    pub headers: HashMap<String, String>,
    pub body: Vec<u8>,
    pub latency_ms: u64,
}

#[derive(Debug)]
pub enum MiddlewareError {
    Abort(String),
    Skip,
}

impl std::fmt::Display for MiddlewareError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MiddlewareError::Abort(s) => write!(f, "Abort: {}", s),
            MiddlewareError::Skip => write!(f, "Skip"),
        }
    }
}

/// 路由定义
#[derive(Debug, Clone)]
pub struct Route {
    pub path: String,
    pub provider: String,
    pub model: String,
    pub middlewares: Vec<String>,
}

impl ModularGateway {
    pub fn new(config: ModularConfig) -> Self {
        Self {
            middlewares: RwLock::new(Vec::new()),
            routes: RwLock::new(HashMap::new()),
            config,
        }
    }

    pub fn add_middleware(&self, mw: Box<dyn Middleware>) -> Result<(), String> {
        let mut mws = self.middlewares.write().unwrap_or_else(|e| e.into_inner());
        if mws.len() >= self.config.max_middlewares {
            return Err("max middlewares reached".into());
        }
        mws.push(mw);
        mws.sort_by_key(|m| m.priority());
        Ok(())
    }

    pub fn remove_middleware(&self, name: &str) -> bool {
        let mut mws = self.middlewares.write().unwrap_or_else(|e| e.into_inner());
        let before = mws.len();
        mws.retain(|m| m.name() != name);
        mws.len() < before
    }

    pub fn add_route(&self, route: Route) {
        self.routes
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(route.path.clone(), route);
    }

    pub fn process_request(&self, ctx: &mut RequestCtx) -> Result<(), MiddlewareError> {
        let mws = self.middlewares.read().unwrap_or_else(|e| e.into_inner());
        for mw in mws.iter() {
            mw.before_request(ctx)?;
        }
        Ok(())
    }

    pub(crate) fn _process_response(&self, ctx: &mut ResponseCtx) -> Result<(), MiddlewareError> {
        let mws = self.middlewares.read().unwrap_or_else(|e| e.into_inner());
        for mw in mws.iter().rev() {
            mw.after_response(ctx)?;
        }
        Ok(())
    }

    pub fn list_middlewares(&self) -> Vec<String> {
        self.middlewares
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .map(|m| m.name().to_string())
            .collect()
    }

    pub fn list_routes(&self) -> Vec<String> {
        self.routes.read().unwrap_or_else(|e| e.into_inner()).keys().cloned().collect()
    }
}

impl Default for ModularGateway {
    fn default() -> Self {
        Self::new(ModularConfig::default())
    }
}

// ═══════════════════════════════════════════════════════════════════
// Egress telemetry — LLM 出口逐调用账（P0，2026-10-19）
// ═══════════════════════════════════════════════════════════════════
//
// 动机：`set_observer` 此前只有定义、无生产安装点（CallObserver 类型已备
// 但零发射落点 ⇒「导出 ≠ 调用」）。出口逐调用账是「必要性闸门 / 引擎分档」
// 的取证来源；配套普查工具 plugins/scripts/ops/nt_llm_census.py。
// 已知盲区：流式路径事件按 fire 时点记账（tokens=0）—— 精确用量以
// meter_stream_usage 的回填账为准（2026-10-19 P1），本账只做出口流量底色。
//
// 2026-10-19 记账真值轮：schema 增 `usage_reported` / `cost_source` /
// `estimated_cost_usd` / `provider_cost_usd`；`cost_usd` = 最优值
// （provider 实报优先 > 牌价估算兜底 > null，绝不把未知记成 $0）。
// 文件轮转：`NEOTRIX_EGRESS_MAX_BYTES`（默认 64 MiB，`0|off` 关），
// 见 `append_line_to` / `rotate_telemetry_at`。

use super::types::{AttemptPhase, CallEvent};
use super::routing::pricing;

/// 出口账路径：`NEOTRIX_EGRESS_LOG` = `0`/`off` 关闭；= 路径则用之；
/// 未设 ⇒ `~/.neotrix/llm_egress.jsonl`。
pub fn egress_log_path() -> Option<std::path::PathBuf> {
    match std::env::var("NEOTRIX_EGRESS_LOG") {
        Ok(v) if v == "0" || v.eq_ignore_ascii_case("off") => None,
        Ok(v) if !v.trim().is_empty() => Some(std::path::PathBuf::from(v)),
        _ => std::env::var_os("HOME")
            .map(|h| std::path::PathBuf::from(h).join(".neotrix").join("llm_egress.jsonl")),
    }
}

/// 单条事件 → JSONL 行（纯函数，供测试与对账）。
pub fn egress_event_line(ev: &CallEvent, ts_ms: u128) -> String {
    // 「未上报 usage」与「真 0 token」必须区分：前者成本记 null，
    // 后者（免费档/本地档）才是 0。混为一谈会让对账把未知成本吞成 $0。
    let usage_reported = ev.usage_reported();
    // 牌价估算 = 兜底口径（未知模型 ⇒ null，不臆造）。
    let estimated_cost_usd = if usage_reported {
        pricing::estimate_cost_usd_with_cache_write(
            &ev.model,
            u64::from(ev.usage.prompt_tokens),
            u64::from(ev.usage.cache_read_tokens),
            u64::from(ev.usage.cache_write_tokens),
            u64::from(ev.usage.completion_tokens),
        )
        .map(|c| c.total_usd())
    } else {
        None
    };
    // provider 实报成本（今日 = OpenRouter `usage.cost`）；`None` = 未实报（≠ 免费）。
    let provider_cost_usd = ev.usage.provider_cost_usd;
    // 记账真值优先序：**实报 > 牌价估算 > 未知**（未知记 null，不记 $0）。
    let (cost_usd, cost_source) = match (provider_cost_usd, estimated_cost_usd) {
        (Some(actual), _) => (Some(actual), "provider_reported"),
        (None, Some(estimate)) => (Some(estimate), "list_price_estimate"),
        (None, None) => (None, "unknown"),
    };
    serde_json::json!({
        "ts": ts_ms as u64,
        "provider": ev.provider_name,
        "model": ev.model,
        "success": ev.success,
        "latency_ms": ev.latency_ms,
        "tokens": ev.tokens,
        "prompt_tokens": ev.usage.prompt_tokens,
        "completion_tokens": ev.usage.completion_tokens,
        "cache_read_tokens": ev.usage.cache_read_tokens,
        "cache_write_tokens": ev.usage.cache_write_tokens,
        // 出口压缩字符账（Unicode 标量数；仅实际被替换的 Role::Tool 消息）。
        // 旧账行没有这些键 ⇒ 报告端必须按「未上报」而非「节省 0」处理。
        "shrink_kind": ev.shrink.kind.as_str(),
        "shrink_messages": ev.shrink.messages,
        "shrink_original_chars": ev.shrink.original_chars,
        "shrink_kept_chars": ev.shrink.kept_chars,
        "shrink_saved_chars": ev.shrink.saved_chars(),
        // 上下文组成账（吸收 dsh-context 的组成分带 + 比例锚定）。
        // `chars` 是各带字符数（tools 带 = 工具 schema）；`tokens` 是按字符占比
        // 锚定到 provider 实报 prompt_tokens 的每带份额（顺序 system/tools/user/
        // assistant/tool，各带之和 = prompt_tokens；余数落最大带）。
        // `tokens` 为 null ⇒ provider 未报 prompt tokens，此时只有字符账。
        // 旧账行没有这个键 ⇒ 报告端必须按「未上报」处理。
        "ctx_composition": {
            "source": ev.composition.source(),
            "anchor_prompt_tokens": ev.composition.anchor,
            "chars": {
                "system": ev.composition.chars.system,
                "tools": ev.composition.chars.tools,
                "user": ev.composition.chars.user,
                "assistant": ev.composition.chars.assistant,
                "tool": ev.composition.chars.tool,
                "total": ev.composition.chars.total,
            },
            "tokens": ev.composition.tokens.map(|t| serde_json::json!([t[0], t[1], t[2], t[3], t[4]])),
        },
        // provider 是否实际上报 usage（false ⇒ cost_usd 必为 null）。
        "usage_reported": usage_reported,
        // P4 记账真值：`cost_usd` = 最优值（实报优先，估算兜底）；`cost_source`
        // 判别口径（provider_reported / list_price_estimate / unknown）。
        // 两个分项保留供审计对账 —— `estimated_cost_usd` 为牌价估算
        // （`prompt_tokens` 已归一为总输入，cache_read / cache_write 是其子集，
        // 估算器先扣读再扣写，同一令牌不会被三项重复计价）。
        "cost_usd": cost_usd,
        "cost_source": cost_source,
        "estimated_cost_usd": estimated_cost_usd,
        "provider_cost_usd": provider_cost_usd,
        "phase": match ev.attempt_phase {
            AttemptPhase::Normal => "normal",
            AttemptPhase::AggressiveRetry => "aggressive_retry",
        },
    })
    .to_string()
}

/// 追写一条出口账到指定路径；任何 IO 失败只降级为 debug 日志，绝不影响调用链。
pub fn append_egress_event_to(path: &std::path::Path, ev: &CallEvent) {
    let line = egress_event_line(ev, now_ms());
    append_line_to(path, &line);
}

/// 当前 UNIX 毫秒（遥测时间戳统一源；时钟异常时回退 0，不 panic）。
pub(crate) fn now_ms() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0)
}

/// 遥测文件轮转阈值（字节）：默认 64 MiB；`NEOTRIX_EGRESS_MAX_BYTES=0|off`
/// 关闭；畸形值回退默认。按单行 ~500B 估约 13 万条后轮转，单文件仍可秒读。
const DEFAULT_TELEMETRY_ROTATE_BYTES: u64 = 64 * 1024 * 1024;

fn telemetry_rotate_threshold_bytes() -> u64 {
    match std::env::var("NEOTRIX_EGRESS_MAX_BYTES") {
        Ok(v) if v == "0" || v.eq_ignore_ascii_case("off") => 0,
        Ok(v) => v.trim().parse().unwrap_or(DEFAULT_TELEMETRY_ROTATE_BYTES),
        Err(_) => DEFAULT_TELEMETRY_ROTATE_BYTES,
    }
}

/// 现役遥测文件超阈值时改名轮转：`<stem>.<ms>.<pid>.<ext>`
/// （毫秒时间戳 + PID ⇒ 多进程并发轮转互不覆盖；改名失败＝他进程抢转，忽略）。
/// 返回轮转后的路径（供测试断言）；任何 IO 失败只降级 debug，不影响调用链。
fn rotate_telemetry_if_needed(path: &std::path::Path) -> Option<std::path::PathBuf> {
    rotate_telemetry_at(path, telemetry_rotate_threshold_bytes())
}

/// 轮转核心（阈值显式入参 ⇒ 可单测，无需 amend 进程级 env）。
fn rotate_telemetry_at(path: &std::path::Path, max: u64) -> Option<std::path::PathBuf> {
    if max == 0 {
        return None;
    }
    let len = std::fs::metadata(path).ok()?.len();
    if len < max {
        return None;
    }
    let file_name = path.file_name()?.to_str()?;
    let (stem, ext) = match file_name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() && !e.is_empty() => (s, Some(e)),
        _ => (file_name, None),
    };
    let ts_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis())
        .unwrap_or(0);
    let rotated_name = match ext {
        Some(e) => format!("{stem}.{ts_ms}.{}.{e}", std::process::id()),
        None => format!("{file_name}.{ts_ms}.{}", std::process::id()),
    };
    let rotated = path.with_file_name(rotated_name);
    match std::fs::rename(path, &rotated) {
        Ok(()) => Some(rotated),
        Err(e) => {
            log::debug!("[telemetry] rotate {} skipped: {}", path.display(), e);
            None
        }
    }
}

/// 追写一行 JSONL 到指定路径；任何 IO 失败只降级为 debug 日志，绝不影响调用链。
/// （出口账 / 必要性影子账等所有遥测行共用此落盘纪律；超 `NEOTRIX_EGRESS_MAX_BYTES`
/// 时先轮转现役文件，避免无限增长 —— 轮转后本行写入新现役文件。）
pub(crate) fn append_line_to(path: &std::path::Path, line: &str) {
    use std::io::Write;
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    rotate_telemetry_if_needed(path);
    match std::fs::OpenOptions::new().create(true).append(true).open(path) {
        Ok(mut f) => {
            if let Err(e) = writeln!(f, "{}", line) {
                log::debug!("[telemetry] write {} failed: {}", path.display(), e);
            }
        }
        Err(e) => log::debug!("[telemetry] open {} failed: {}", path.display(), e),
    }
}

fn append_egress_event(ev: CallEvent) {
    if let Some(path) = egress_log_path() {
        append_egress_event_to(&path, &ev);
    }
}

/// 安装出口账 observer（`create_gateway_async` 与代理守护进程的网关走此口）。
pub fn install_egress_observer(gateway: &super::GatewayV2) {
    gateway.set_observer(std::sync::Arc::new(append_egress_event));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l1_action::nt_io::nt_io_provider::gateway::nt_context_composition::{
        CompositionReport, ContextComposition,
    };
    use crate::l1_action::nt_io::nt_io_provider::gateway::nt_context_shrink::{
        ShrinkKind, ShrinkStats,
    };

    struct TestPlugin {
        name: String,
        priority: i32,
    }

    impl GatewayPlugin for TestPlugin {
        fn name(&self) -> &str {
            &self.name
        }
        fn version(&self) -> &str {
            "0.1.0"
        }
        fn priority(&self) -> i32 {
            self.priority
        }
        fn is_enabled(&self) -> bool {
            true
        }
    }

    #[test]
    fn test_plugin_registration() {
        let mut mgr = PluginManager::new();
        mgr.register(Box::new(TestPlugin {
            name: "a".into(),
            priority: 2,
        }));
        mgr.register(Box::new(TestPlugin {
            name: "b".into(),
            priority: 1,
        }));
        let names: Vec<_> = mgr.list_plugins().iter().map(|(n, _)| n.to_string()).collect();
        assert_eq!(names, vec!["b", "a"]);
    }

    #[test]
    fn test_plugin_enable_disable() {
        let mut mgr = PluginManager::new();
        mgr.register(Box::new(TestPlugin {
            name: "test".into(),
            priority: 0,
        }));
        mgr.disable("test");
        assert!(!mgr.enabled.read().unwrap()["test"]);
        mgr.enable("test");
        assert!(mgr.enabled.read().unwrap()["test"]);
    }

    #[test]
    fn test_load_unload() {
        let mgr = PluginHotReload::new();
        mgr.load("test", "1.0.0", 12345).unwrap();
        assert!(mgr.is_loaded("test"));
        mgr.unload("test").unwrap();
        assert!(!mgr.is_loaded("test"));
    }

    #[test]
    fn test_reload_detection() {
        let mgr = PluginHotReload::new();
        mgr.load("test", "1.0.0", 100).unwrap();
        assert!(!mgr.has_changed("test", 100));
        assert!(mgr.has_changed("test", 200));
    }

    #[test]
    fn test_event_logging() {
        let mgr = PluginHotReload::new();
        mgr.load("p1", "1.0", 1).unwrap();
        mgr.unload("p1").unwrap();
        let events = mgr.get_events(Some("p1"));
        assert_eq!(events.len(), 2);
    }

    // ── ModularGateway tests ─────

    struct LogMiddleware {
        name: String,
    }

    impl Middleware for LogMiddleware {
        fn name(&self) -> &str {
            &self.name
        }
        fn priority(&self) -> i32 {
            0
        }
        fn before_request(&self, _ctx: &mut RequestCtx) -> Result<(), MiddlewareError> {
            Ok(())
        }
        fn after_response(&self, _ctx: &mut ResponseCtx) -> Result<(), MiddlewareError> {
            Ok(())
        }
    }

    #[test]
    fn test_add_remove_middleware() {
        let gw = ModularGateway::default();
        gw.add_middleware(Box::new(LogMiddleware {
            name: "log".into(),
        }))
        .unwrap();
        assert_eq!(gw.list_middlewares(), vec!["log"]);
        assert!(gw.remove_middleware("log"));
        assert!(gw.list_middlewares().is_empty());
    }

    #[test]
    fn test_route_management() {
        let gw = ModularGateway::default();
        gw.add_route(Route {
            path: "/chat".into(),
            provider: "openai".into(),
            model: "gpt-4".into(),
            middlewares: vec![],
        });
        assert_eq!(gw.list_routes(), vec!["/chat"]);
    }

    /// P4 记账：出口账必须带 usage 分解与牌价成本；未知模型 cost=null（不臆造）。
    /// 口径：prompt 是总输入（含 cache_read），估算器内部 clamp 防双计。
    #[test]
    fn test_egress_event_line_carries_usage_and_cost() {
        use crate::l1_action::nt_core_llm::Usage;

        let ev = CallEvent {
            provider_name: "deepseek".into(),
            success: true,
            latency_ms: 12.0,
            tokens: 1_200_000,
            model: "deepseek-chat".into(),
            attempt_phase: AttemptPhase::Normal,
            shrink: ShrinkStats::default(),
            composition: CompositionReport::default(),
            usage: Usage {
                prompt_tokens: 1_000_000,
                completion_tokens: 200_000,
                total_tokens: 1_200_000,
                cache_read_tokens: 400_000,
                cache_write_tokens: 0,
                provider_cost_usd: None,
            },
        };
        let v: serde_json::Value = serde_json::from_str(&egress_event_line(&ev, 42)).unwrap();
        assert_eq!(v["prompt_tokens"], 1_000_000);
        assert_eq!(v["completion_tokens"], 200_000);
        assert_eq!(v["cache_read_tokens"], 400_000);
        // deepseek-chat：fresh 0.6M×$0.15 + cache 0.4M×$0.003 + out 0.2M×$0.60
        assert!(
            (v["cost_usd"].as_f64().unwrap() - 0.2112).abs() < 1e-9,
            "成本估算不符: {:?}",
            v["cost_usd"]
        );
        // 2026-10-19 记账真值轮：未实报 ⇒ 估算兜底并显式标注口径。
        assert_eq!(v["cost_source"], "list_price_estimate");
        assert!(v["provider_cost_usd"].is_null());
        assert!(
            (v["estimated_cost_usd"].as_f64().unwrap() - 0.2112).abs() < 1e-9,
            "估算分项应与 cost_usd 一致: {:?}",
            v["estimated_cost_usd"]
        );

        let unknown = CallEvent {
            model: "unknown-model-xyz".into(),
            ..ev.clone()
        };
        let v2: serde_json::Value = serde_json::from_str(&egress_event_line(&unknown, 42)).unwrap();
        assert!(v2["cost_usd"].is_null(), "未知模型不得臆造成本");
        assert_eq!(v2["usage_reported"], true, "有 usage 时必须标记已上报");
        assert_eq!(v2["cost_source"], "unknown", "无实报且无估算 ⇒ 口径 unknown");
        assert!(v2["estimated_cost_usd"].is_null());

        // 成功但 provider 没报 usage（全 0）⇒ usage_reported=false + cost=null。
        // 「0 token」与「未上报」不能混为一谈，否则出口账把未知成本记成 $0。
        let no_usage = CallEvent {
            success: true,
            tokens: 0,
            usage: Usage::default(),
            ..ev.clone()
        };
        let v3: serde_json::Value = serde_json::from_str(&egress_event_line(&no_usage, 42)).unwrap();
        assert_eq!(v3["usage_reported"], false);
        assert!(
            v3["cost_usd"].is_null(),
            "未上报 usage 不得记 0 成本: {:?}",
            v3["cost_usd"]
        );
        assert_eq!(v3["cost_source"], "unknown");
    }

    /// 2026-10-20：出口压缩字符账必须进 JSONL，且 `saved` 为派生值。
    #[test]
    fn test_egress_event_line_carries_shrink_stats() {
        use crate::l1_action::nt_core_llm::Usage;

        let ev = CallEvent {
            provider_name: "deepseek".into(),
            success: true,
            latency_ms: 12.0,
            tokens: 100,
            model: "deepseek-chat".into(),
            attempt_phase: AttemptPhase::Normal,
            usage: Usage::default(),
            shrink: ShrinkStats {
                kind: ShrinkKind::Json,
                messages: 2,
                original_chars: 1_000,
                kept_chars: 400,
            },
            composition: CompositionReport {
                chars: ContextComposition {
                    system: 100,
                    tools: 200,
                    user: 300,
                    assistant: 400,
                    tool: 500,
                    total: 1_500,
                },
                tokens: Some([100, 200, 300, 400, 500]),
                anchor: Some(1_500),
            },
        };
        let v: serde_json::Value = serde_json::from_str(&egress_event_line(&ev, 42)).unwrap();
        assert_eq!(v["shrink_kind"], "json");
        assert_eq!(v["shrink_messages"], 2);
        assert_eq!(v["shrink_original_chars"], 1_000);
        assert_eq!(v["shrink_kept_chars"], 400);
        assert_eq!(v["shrink_saved_chars"], 600);
    }

    /// 2026-10-21：上下文组成账必须进 JSONL，且带各带 token 锚定与来源标记。
    #[test]
    fn test_egress_event_line_carries_context_composition() {
        use crate::l1_action::nt_core_llm::Usage;

        let ev = CallEvent {
            provider_name: "deepseek".into(),
            success: true,
            latency_ms: 8.0,
            tokens: 100,
            model: "deepseek-chat".into(),
            attempt_phase: AttemptPhase::Normal,
            usage: Usage {
                prompt_tokens: 1_500,
                ..Usage::default()
            },
            shrink: ShrinkStats::default(),
            composition: CompositionReport {
                chars: ContextComposition {
                    system: 100,
                    tools: 200,
                    user: 300,
                    assistant: 400,
                    tool: 500,
                    total: 1_500,
                },
                tokens: Some([100, 200, 300, 400, 500]),
                anchor: Some(1_500),
            },
        };
        let v: serde_json::Value = serde_json::from_str(&egress_event_line(&ev, 43)).unwrap();
        assert_eq!(v["ctx_composition"]["source"], "provider_anchored");
        assert_eq!(v["ctx_composition"]["anchor_prompt_tokens"], 1_500);
        assert_eq!(v["ctx_composition"]["chars"]["system"], 100);
        assert_eq!(v["ctx_composition"]["chars"]["tools"], 200);
        assert_eq!(v["ctx_composition"]["chars"]["total"], 1_500);
        let tokens: Vec<u64> = v["ctx_composition"]["tokens"]
            .as_array()
            .expect("tokens 必须是数组")
            .iter()
            .map(|x| x.as_u64().unwrap_or(0))
            .collect();
        assert_eq!(tokens, vec![100, 200, 300, 400, 500]);
        assert_eq!(tokens.iter().sum::<u64>(), 1_500, "各带之和 = provider prompt tokens");
    }

    /// 2026-10-19 记账真值轮：provider 实报成本（OpenRouter `usage.cost`）
    /// **优先于**牌价估算 —— 即使模型不在牌价表内也必须记实报值。
    #[test]
    fn test_egress_event_line_prefers_provider_reported_cost() {
        use crate::l1_action::nt_core_llm::Usage;

        let ev = CallEvent {
            provider_name: "openrouter".into(),
            success: true,
            latency_ms: 9.0,
            tokens: 150,
            model: "vendor/unpriced-model:free".into(),
            attempt_phase: AttemptPhase::Normal,
            shrink: ShrinkStats::default(),
            composition: CompositionReport::default(),
            usage: Usage {
                prompt_tokens: 100,
                completion_tokens: 50,
                total_tokens: 150,
                cache_read_tokens: 0,
                cache_write_tokens: 0,
                provider_cost_usd: Some(0.000_42),
            },
        };
        let v: serde_json::Value = serde_json::from_str(&egress_event_line(&ev, 7)).unwrap();
        assert_eq!(v["usage_reported"], true, "实报成本也算 usage 已上报");
        assert_eq!(v["cost_source"], "provider_reported");
        assert!(
            (v["provider_cost_usd"].as_f64().unwrap() - 0.000_42).abs() < 1e-15,
            "实报值必须原样落账: {:?}",
            v["provider_cost_usd"]
        );
        assert!(
            (v["cost_usd"].as_f64().unwrap() - 0.000_42).abs() < 1e-15,
            "cost_usd 必须取实报优先: {:?}",
            v["cost_usd"]
        );
        assert!(v["estimated_cost_usd"].is_null(), "未知模型无牌价估算");

        // 免费实报 0.0：显式为 0（免费信号），不得与「未上报 null」混淆。
        let free = CallEvent {
            tokens: 20,
            usage: Usage {
                prompt_tokens: 20,
                total_tokens: 20,
                provider_cost_usd: Some(0.0),
                ..Usage::default()
            },
            ..ev.clone()
        };
        let vf: serde_json::Value = serde_json::from_str(&egress_event_line(&free, 7)).unwrap();
        assert_eq!(vf["cost_source"], "provider_reported");
        assert_eq!(vf["cost_usd"].as_f64(), Some(0.0));
    }

    /// 遥测轮转：未超阈值不动；超阈值改名（带 ms 时间戳 + pid，仍以原扩展名结尾）；
    /// 轮转后下一次 append 重建现役文件且行可达。
    #[test]
    fn test_telemetry_rotation_renames_when_over_threshold() {
        let dir = std::env::temp_dir().join(format!(
            "nt_rot_{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("llm_egress.jsonl");
        std::fs::write(&path, "0123456789").unwrap();

        assert!(
            rotate_telemetry_at(&path, 100).is_none(),
            "未超阈值不得轮转"
        );
        assert!(path.exists());

        let rotated = rotate_telemetry_at(&path, 5).expect("超阈值必须轮转");
        assert!(!path.exists(), "现役文件应已被改名");
        assert!(rotated.exists(), "轮转文件必须存在");
        let name = rotated.file_name().unwrap().to_str().unwrap();
        assert!(name.starts_with("llm_egress."), "命名: {name}");
        assert!(name.ends_with(".jsonl"), "保留扩展名便于归集: {name}");
        assert!(
            name.contains(&std::process::id().to_string()),
            "须含 pid 防并发覆盖: {name}"
        );

        append_line_to(&path, "{\"a\":1}");
        let body = std::fs::read_to_string(&path).unwrap();
        assert!(body.contains("\"a\":1"), "轮转后 append 必须落新现役文件");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

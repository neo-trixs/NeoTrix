//! # nt_neocode_config —— neocode 配置文件读写（E8 配置层，路径注入式 I/O）
//!
//! ## 设计（三件套，见 E8 方案）
//!
//! - **位置**：独立文件（默认 `~/.config/neotrix/neocode.toml`），
//!   **不碰**共享 `config.rs`／`NeoTrixConfig`（共享树争用教训；
//!   且 `save_field` 白名单机制与 keymap 的开放键空间不兼容）。
//! - **格式**：TOML（同目录惯例；`toml 0.8` 已在 Cargo.lock，无新增下载）。
//! - **加载语义**：缺文件 ⇒ `Ok(default)`（首跑无声）；
//!   坏 TOML ⇒ `Err`（调用方打 warning＋回默认，**不明着吞**）；
//!   未知 action／preset ⇒ 跳过＋warning（前向兼容，不猜）。
//!
//! ## 架构位置
//!
//! 本模块是 crate 里**唯一的 I/O 边界**（其余全纯规则）。
//! 路径解析（XDG／HOME）**不在这里** —— 调用方（bin，已有 `dirs`）算好
//! `&Path` 传进来。本模块只认路径，不认环境（可测性：测试喂临时路径）。
//!
//! ```toml
//! [keymap]
//! "ctrl+y" = "paste"
//!
//! [permissions]
//! preset = "plan"
//!
//! [rules]
//! deny = ["Bash(rm *)"]
//! ask = ["Bash(git push *)"]
//! allow = ["Bash(git status *)"]
//!
//! [hooks.PreToolUse]
//! "Exec" = [{ command = ["./hook.sh"] }]
//! ```
//!
//! `[rules]` 是 W3-B2 两级求值的表来源（deny＞ask＞allow，表内末胜；
//! 语义见 `nt_neocode_permission::evaluate`）。缺节 ⇒ 三表全空（回落
//! `can_act`/`needs_approval`，规则层是覆盖层不是替代层）。
//!
//! ## Safety
//!
//! 无 `unsafe`、无 `unwrap/expect/panic`（生产段，含测试外全部代码）。
//! 原子写：同目录 tmp＋rename（与本仓 `atomic_write` 同构，不做跨盘 move）。

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use super::{Action, Keymap, Preset};
use super::nt_neocode_hook_run::{event_has_tool_context, wired_events, AsyncMode, HandlerKind};
use super::nt_neocode_hooks::{HookEvent, IfRule, Matcher};

// ============================================================================
// 错误
// ============================================================================

/// 配置错误（全部可展示给用户，无内部黑话）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConfigError {
    /// TOML 解析失败（含原因行）。
    Parse { detail: String },
    /// 写失败（含路径）。
    Write { path: String },
    /// 读失败（非"不存在"——不存在走默认，不算错）。
    Read { path: String },
}

impl std::fmt::Display for ConfigError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ConfigError::Parse { detail } => write!(f, "配置文件解析失败：{detail}"),
            ConfigError::Write { path } => write!(f, "配置文件写入失败：{path}"),
            ConfigError::Read { path } => write!(f, "配置文件读取失败：{path}"),
        }
    }
}

impl std::error::Error for ConfigError {}

// ============================================================================
// 文件形态
// ============================================================================

/// neocode 配置文件内容。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct NeocodeConfigFile {
    /// combo → action label（如 `"ctrl+y" → "paste"`）。
    pub keymap: HashMap<String, String>,
    /// 预设键（如 `"plan"`），None＝未配置。
    pub preset: Option<String>,
    /// 规则表（三表，W3-B2；空＝未配置，回落 risk×preset 地基）。
    pub rules_deny: Vec<String>,
    pub rules_ask: Vec<String>,
    pub rules_allow: Vec<String>,
    /// hook handler 声明（P0-1 v1：command 种；执行序按事件名＋matcher 排序，
    /// 同 matcher 内数组序保留。HTTP/MCP 种解析期即拒收 —— v1 无执行面，
    /// 收了等于假承诺，见 DESIGN D2）。
    pub hooks: Vec<HookHandlerSpec>,
}

/// hook handler 投递面（P0-1 v2：三型；`prompt`/`agent` 无执行面，解析期拒收）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HookDelivery {
    /// argv 直调（无 shell 层；空即拒收）。
    Command(Vec<String>),
    /// HTTP POST（按键序确定化；发射不跟重定向，见 DESIGN §D8.4）。
    Http {
        url: String,
        /// 头（值支持 `${VAR}` 插值；变量须在 `allowed_env_vars` 声明）。
        headers: Vec<(String, String)>,
        /// v2.1：`${VAR}` 插值白名单（上游 `allowedEnvVars` 同款；空＝无插值面）。
        allowed_env_vars: Vec<String>,
    },
    /// MCP 工具调用（`server` 按名解析 `mcp.json` 注册表；见 §D8.5）。
    McpTool {
        server: String,
        tool: String,
        /// inline JSON 对象字符串（None＝仅注 `hook_event`）。
        input_json: Option<String>,
    },
}

impl HookDelivery {
    /// 超时表用型（`effective_timeout_ms` 第一参）。
    pub fn kind(&self) -> HandlerKind {
        match self {
            HookDelivery::Command(_) => HandlerKind::Command,
            HookDelivery::Http { .. } => HandlerKind::Http,
            HookDelivery::McpTool { .. } => HandlerKind::McpTool,
        }
    }
}

/// 合法环境变量名（`[A-Za-z_][A-Za-z0-9_]*`；`${…}` 里只认这个形状）。
fn is_env_name(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// 扫描 `${NAME}` 占位符（提及序；畸形——未闭合／坏名——即错）。
/// 解析期（白名单校验）与发射期（[`interpolate_env_vars`]）同源扫描。
pub fn env_placeholders(template: &str) -> Result<Vec<String>, String> {
    let mut out = Vec::new();
    let mut rest = template;
    while let Some(at) = rest.find("${") {
        let after = &rest[at + 2..];
        let Some(end) = after.find('}') else {
            return Err(format!("`${{` 未闭合（`{template}`）"));
        };
        let name = &after[..end];
        if !is_env_name(name) {
            return Err(format!("非法环境变量名 `{name}`（`{template}`）"));
        }
        out.push(name.to_string());
        rest = &after[end + 1..];
    }
    Ok(out)
}

/// `${VAR}` 插值（v2.1，DESIGN §D8.4；上游 `allowedEnvVars` 语义）：变量须在
/// `allowed` 声明且环境有值——任一不满足即 **Err**（fail-closed：不留字面量、
/// 不静默空串）。`lookup` 注入（生产用 `std::env::var`；纯函数可测）。
pub fn interpolate_env_vars(
    template: &str,
    allowed: &[String],
    lookup: impl Fn(&str) -> Option<String>,
) -> Result<String, String> {
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(at) = rest.find("${") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 2..];
        let Some(end) = after.find('}') else {
            return Err(format!("`${{` 未闭合（`{template}`）"));
        };
        let name = &after[..end];
        if !is_env_name(name) {
            return Err(format!("非法环境变量名 `{name}`（`{template}`）"));
        }
        if !allowed.iter().any(|a| a == name) {
            return Err(format!("环境变量 `{name}` 未在 allowed_env_vars 声明"));
        }
        let Some(val) = lookup(name) else {
            return Err(format!("环境变量 `{name}` 未设置（或非 Unicode）"));
        };
        out.push_str(&val);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// handler 表 → `allowed_env_vars`（含 header 占位符白名单校验）：任一步坏
/// （非数组／坏名／header 里出现未声明或畸形占位符）⇒ `None`＝拒该 handler。
fn parse_allowed_env_vars(ht: &toml::Table, headers: &[(String, String)]) -> Option<Vec<String>> {
    let mut allowed: Vec<String> = Vec::new();
    if let Some(av) = ht.get("allowed_env_vars") {
        for item in av.as_array()? {
            let name = item.as_str()?;
            if !is_env_name(name) {
                return None;
            }
            allowed.push(name.to_string());
        }
    }
    for (_, v) in headers {
        let names = env_placeholders(v).ok()?;
        if names.iter().any(|n| !allowed.iter().any(|a| a == n)) {
            return None;
        }
    }
    Some(allowed)
}

/// hook handler 声明（`[hooks.<Event>]` 下 `"matcher" = [{…}]`；键在即型）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookHandlerSpec {
    /// 事件（未知事件名解析期拒收，不猜）。
    pub event: HookEvent,
    /// matcher 串（求值走 `Matcher::classify_for_event`；正则分支 v1 跳过见下）。
    pub matcher: String,
    /// `if` 条件（`ToolName(args-glob)`；None＝无条件）。发射期以工具名＋参数求值
    /// （[`IfRule::matches`]）；形状非法者解析期跳过（不入表，fail-closed）。
    /// ⚠️ 仅在**带工具上下文**的事件（Pre/PostToolUse）生效；其余事件配 `if`
    /// ＝该 handler 不跑＋装载期注记（`hook_config_notes`，DESIGN §D8.7）。
    pub if_rule: Option<IfRule>,
    /// 投递面（P0-1 v2 三型；见 [`HookDelivery`]）。
    pub delivery: HookDelivery,
    /// 超时毫秒（None＝走 `effective_timeout_ms` 默认）。
    pub timeout_ms: Option<u64>,
    /// 后台形态（`async = true`；**仅 SessionStart 兑现后台跑**，其余事件按同步
    /// 跑＋装载期注记，DESIGN §D8.3）。
    pub async_mode: AsyncMode,
}

/// 事件 hook 选路（纯函数）：命中事件＋matcher 的 handler 按序返回；
/// 第二项＝因"正则分支 v1 无引擎"跳过的条数（调用方注记，不静默）。
pub fn hook_handlers_for(
    cfg: &NeocodeConfigFile,
    event: HookEvent,
    tool: &str,
) -> (Vec<HookHandlerSpec>, usize) {
    hook_handlers_in(&cfg.hooks, event, tool)
}

/// 裸 spec 表过滤（`hook_handlers_for` 的核；P0-1 v2——TUI 四事件直接喂
/// `hooks` 载体用，单源防双实现漂移）。
///
/// matcher 语义按事件字段表（`matcher_field()`）：
/// - `"none"`（UserPromptSubmit/Stop 等）：matcher **忽略**（上游逐事件表：
///   带了也忽略）⇒ 该事件全收，不判；
/// - 其余：事件感知分类（`classify_for_event`）——`*` 全配／精确串
///   （`|`/`,` 分隔）／正则分支跳过计数。
pub fn hook_handlers_in(
    hooks: &[HookHandlerSpec],
    event: HookEvent,
    key: &str,
) -> (Vec<HookHandlerSpec>, usize) {
    if event.matcher_field() == "none" {
        return (
            hooks.iter().filter(|h| h.event == event).cloned().collect(),
            0,
        );
    }
    let mut out = Vec::new();
    let mut skipped_regex = 0usize;
    for h in hooks {
        if h.event != event {
            continue;
        }
        let m = Matcher::classify_for_event(event, &h.matcher);
        match &m {
            Matcher::MatchAll => out.push(h.clone()),
            Matcher::Exact(_) => {
                if m.matches_exact(key) == Some(true) {
                    out.push(h.clone());
                }
            }
            Matcher::Regex(_) => {
                skipped_regex += 1;
            }
        }
    }
    (out, skipped_regex)
}

/// 装载期注记（P0-1 v2；防「配了以为生效」静默——DESIGN §D8.1/§D8.7）：
/// 1. 未接线事件（`wired_events()` 之外）配 handler ⇒ 不跑，一条注记（按事件聚合计数）；
/// 2. 无工具上下文事件（非 Pre/PostToolUse）配 `if` ⇒ 该 handler 不跑（fail-closed）；
/// 3. 非 SessionStart 配 `async = true` ⇒ 按同步跑（声明被降级）。
///
/// 调用方（bin／ntcode 装载点）原样打印即可；无此类 ⇒ 空表（不打噪声）。
pub fn hook_config_notes(cfg: &NeocodeConfigFile) -> Vec<String> {
    let mut notes = Vec::new();
    let wired = wired_events();
    // 1. 未接线事件（按事件聚合，配置序首见）。
    let mut seen: Vec<HookEvent> = Vec::new();
    for h in &cfg.hooks {
        if wired.contains(&h.event) || seen.contains(&h.event) {
            continue;
        }
        seen.push(h.event);
        let n = cfg.hooks.iter().filter(|x| x.event == h.event).count();
        notes.push(format!(
            "事件 {} 无触发点（v2 未接线）：{n} 个 handler 不会运行；已接线：{}",
            h.event.name(),
            wired
                .iter()
                .map(|e| e.name())
                .collect::<Vec<_>>()
                .join("/"),
        ));
    }
    // 2/3. 逐条：if 无工具上下文／async 非 SessionStart。
    for h in &cfg.hooks {
        if h.if_rule.is_some() && !event_has_tool_context(h.event) {
            notes.push(format!(
                "{} 上的 if 条件不生效（该事件无工具上下文）：handler({}) 不运行",
                h.event.name(),
                h.matcher,
            ));
        }
        if h.async_mode != AsyncMode::Sync && h.event != HookEvent::SessionStart {
            notes.push(format!(
                "{} 不支持 async（仅 SessionStart 后台跑）：handler({}) 按同步跑",
                h.event.name(),
                h.matcher,
            ));
        }
    }
    notes
}

/// 加载。若文件**不存在** ⇒ `Ok(default)`（首跑）；
///
/// 存在但读不出 ⇒ `Err(Read)`；TOML 坏 ⇒ `Err(Parse)`。
/// 调用方对 Err 打 warning＋回默认（fail-soft，但**不明着吞**）。
pub fn load(path: &Path) -> Result<NeocodeConfigFile, ConfigError> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(NeocodeConfigFile::default()),
        Err(_) => {
            return Err(ConfigError::Read {
                path: path.display().to_string(),
            })
        }
    };
    parse(&text)
}

/// 解析 TOML 文本（load 的纯核，可直接测）。
pub fn parse(text: &str) -> Result<NeocodeConfigFile, ConfigError> {
    let v: toml::Value = toml::from_str(text).map_err(|e| ConfigError::Parse {
        detail: e.to_string(),
    })?;
    let mut out = NeocodeConfigFile::default();
    if let Some(table) = v.get("keymap").and_then(|t| t.as_table()) {
        for (k, val) in table {
            if let Some(label) = val.as_str() {
                out.keymap.insert(k.clone(), label.to_string());
            }
            // 非字符串值静默跳过（前向兼容：未来值类型不卡旧 reader）
        }
    }
    if let Some(preset) = v
        .get("permissions")
        .and_then(|t| t.get("preset"))
        .and_then(|p| p.as_str())
    {
        out.preset = Some(preset.to_string());
    }
    if let Some(rules) = v.get("rules").and_then(|t| t.as_table()) {
        for (key, slot) in [
            ("deny", &mut out.rules_deny),
            ("ask", &mut out.rules_ask),
            ("allow", &mut out.rules_allow),
        ] {
            if let Some(arr) = rules.get(key).and_then(|a| a.as_array()) {
                for item in arr {
                    // 非字符串值静默跳过（前向兼容：未来值类型不卡旧 reader）
                    if let Some(s) = item.as_str() {
                        slot.push(s.to_string());
                    }
                }
            }
        }
    }
    if let Some(hooks) = v.get("hooks").and_then(|t| t.as_table()) {
        for (event_name, ev_val) in hooks {
            // 未知事件／非表／坏 handler 即跳过（前向兼容；执行面见 D6.5 注记律）。
            let Some(event) = HookEvent::parse(event_name) else {
                continue;
            };
            let Some(mt) = ev_val.as_table() else {
                continue;
            };
            for (matcher, handlers) in mt {
                let Some(arr) = handlers.as_array() else {
                    continue;
                };
                for h in arr {
                    let Some(ht) = h.as_table() else {
                        continue;
                    };
                    // v2 三型（键在即型）：恰一型合法；歧义／全无即拒（fail-closed）。
                    let command: Vec<String> = ht
                        .get("command")
                        .and_then(|c| c.as_array())
                        .map(|a| {
                            a.iter()
                                .filter_map(|i| i.as_str().map(str::to_string))
                                .collect()
                        })
                        .unwrap_or_default();
                    let url = ht.get("url").and_then(|v| v.as_str());
                    let mcp = ht.get("mcp_tool").and_then(|v| v.as_table());
                    // prompt/agent 无执行面（收了等于假承诺，拒）。
                    if ht.contains_key("prompt") || ht.contains_key("agent") {
                        continue;
                    }
                    let marker_count = (if command.is_empty() { 0 } else { 1 })
                        + (if url.is_some() { 1 } else { 0 })
                        + (if mcp.is_some() { 1 } else { 0 });
                    if marker_count != 1 {
                        continue;
                    }
                    // `allowed_env_vars` 仅 HTTP 投递有插值面；他型声明＝假承诺 ⇒ 拒
                    // （与 prompt/agent 键同律，fail-closed）。
                    if ht.contains_key("allowed_env_vars") && url.is_none() {
                        continue;
                    }
                    let delivery = if !command.is_empty() {
                        HookDelivery::Command(command)
                    } else if let Some(u) = url {
                        if !(u.starts_with("http://") || u.starts_with("https://")) {
                            continue;
                        }
                        let mut headers: Vec<(String, String)> = Vec::new();
                        if let Some(hv) = ht.get("headers") {
                            let Some(htab) = hv.as_table() else {
                                continue;
                            };
                            let mut all_str = true;
                            for (k, v) in htab {
                                match v.as_str() {
                                    Some(s) => headers.push((k.clone(), s.to_string())),
                                    None => {
                                        all_str = false;
                                        break;
                                    }
                                }
                            }
                            if !all_str {
                                continue;
                            }
                            headers.sort();
                        }
                        // v2.1：`${VAR}` 插值白名单解析＋header 占位符校验（坏即拒）。
                        let Some(allowed_env_vars) = parse_allowed_env_vars(ht, &headers) else {
                            continue;
                        };
                        HookDelivery::Http {
                            url: u.to_string(),
                            headers,
                            allowed_env_vars,
                        }
                    } else {
                        // mcp 表（marker_count==1 已保证此处 mcp 为 Some）。
                        let Some(tab) = mcp else {
                            continue;
                        };
                        let (Some(server), Some(tool)) = (
                            tab.get("server").and_then(|v| v.as_str()),
                            tab.get("tool").and_then(|v| v.as_str()),
                        ) else {
                            continue;
                        };
                        let input_json = match tab.get("input_json") {
                            None => None,
                            Some(v) => match v.as_str() {
                                Some(s) => Some(s.to_string()),
                                None => continue,
                            },
                        };
                        HookDelivery::McpTool {
                            server: server.to_string(),
                            tool: tool.to_string(),
                            input_json,
                        }
                    };
                    // `if` 条件（执行面：发射期以工具名＋参数判定，见 [`IfRule::matches`]）。
                    // 形状非法 ⇒ 跳过该 handler（与 v1「有 if 即整条跳过」同向 fail-closed；
                    // 静默跳过与未知事件名同律——解析期无注记通道，不假称已告警）。
                    let if_rule = match ht.get("if") {
                        None => None,
                        Some(v) => match v.as_str().and_then(IfRule::parse) {
                            Some(r) => Some(r),
                            None => continue,
                        },
                    };
                    let timeout_ms = ht
                        .get("timeout_ms")
                        .and_then(|t| t.as_integer())
                        .and_then(|n| u64::try_from(n).ok());
                    let async_mode = match ht.get("async").and_then(|v| v.as_bool()) {
                        Some(true) => AsyncMode::Async,
                        _ => AsyncMode::Sync,
                    };
                    out.hooks.push(HookHandlerSpec {
                        event,
                        matcher: matcher.clone(),
                        if_rule,
                        delivery,
                        timeout_ms,
                        async_mode,
                    });
                }
            }
        }
        // 执行序确定化（事件名＋matcher 排序；同 matcher 数组序保留）。
        out.hooks.sort_by(|a, b| {
            (a.event.name(), &a.matcher).cmp(&(b.event.name(), &b.matcher))
        });
    }
    Ok(out)
}

/// 保存（原子：同目录 tmp＋rename）。
///
/// ⚠️ 必须经 `ConfigDoc`（derive Serialize）序列化，走**文档形态**
/// （`[keymap]` 节头）。直接 `toml::Value::Table(..).to_string()` 吐的是
/// **内联形态**（`{ keymap = {...} }`），`toml::from_str` 拒收 ——
/// roundtrip 测试抓到过此 bug。
pub fn save(path: &Path, cfg: &NeocodeConfigFile) -> Result<(), ConfigError> {
    let mut keymap: Vec<(String, String)> = cfg
        .keymap
        .iter()
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect();
    keymap.sort();
    let doc = ConfigDoc {
        keymap: keymap.into_iter().collect(),
        permissions: cfg.preset.clone().map(|preset| PermSection { preset }),
        rules: rules_section(cfg),
        hooks: hooks_section(cfg),
    };
    let text = toml::to_string(&doc).map_err(|_| ConfigError::Write {
        path: path.display().to_string(),
    })?;
    atomic_write(path, text.as_bytes()).map_err(|_| ConfigError::Write {
        path: path.display().to_string(),
    })
}

/// 序列化专用文档形态（derive Serialize，保证节头式输出）。
#[derive(serde::Serialize)]
struct ConfigDoc {
    keymap: std::collections::BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    permissions: Option<PermSection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    rules: Option<RulesSection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    hooks: Option<BTreeMap<String, BTreeMap<String, Vec<HookHandlerDoc>>>>,
}

/// `[rules]` 节（三表；全空即整节省略，老文件干净）。
#[derive(serde::Serialize)]
struct RulesSection {
    deny: Vec<String>,
    ask: Vec<String>,
    allow: Vec<String>,
}

/// 三表全空 ⇒ `None`（节省略）；任一非空 ⇒ 全带（空表写 `[]`，roundtrip 对齐）。
fn rules_section(cfg: &NeocodeConfigFile) -> Option<RulesSection> {
    if cfg.rules_deny.is_empty() && cfg.rules_ask.is_empty() && cfg.rules_allow.is_empty() {
        return None;
    }
    let mut deny = cfg.rules_deny.clone();
    let mut ask = cfg.rules_ask.clone();
    let mut allow = cfg.rules_allow.clone();
    deny.sort();
    ask.sort();
    allow.sort();
    Some(RulesSection { deny, ask, allow })
}

/// `[permissions]` 节。
#[derive(serde::Serialize)]
struct PermSection {
    preset: String,
}

/// `[hooks.<Event>]` 节：事件 → matcher → handler 数组（数组序即执行序）。
#[derive(serde::Serialize)]
struct HookHandlerDoc {
    /// Command 型（v2 三型键在即型，恰一）。
    #[serde(skip_serializing_if = "Option::is_none")]
    command: Option<Vec<String>>,
    /// Http 型。
    #[serde(skip_serializing_if = "Option::is_none")]
    url: Option<String>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    headers: BTreeMap<String, String>,
    /// `allowed_env_vars` 回写（空省略；仅 Http 型产出）。
    #[serde(skip_serializing_if = "Vec::is_empty")]
    allowed_env_vars: Vec<String>,
    /// McpTool 型（inline 子表）。
    #[serde(skip_serializing_if = "Option::is_none")]
    mcp_tool: Option<McpToolDoc>,
    /// `if` 条件回写（`IfRule::to_string()` 逆式；None 省略键）。
    #[serde(rename = "if", skip_serializing_if = "Option::is_none")]
    if_rule: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    timeout_ms: Option<u64>,
    /// 后台形态回写（仅 `Async` 省略即 Sync；`AsyncRewake` v2.1 前不产出）。
    #[serde(rename = "async", skip_serializing_if = "Option::is_none")]
    async_mode: Option<bool>,
}

/// `HookHandlerDoc.mcp_tool` 的 inline 子表。
#[derive(serde::Serialize)]
struct McpToolDoc {
    server: String,
    tool: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    input_json: Option<String>,
}

/// 全空 ⇒ `None`（节省略）；非空按（事件名，matcher）排序（与解析序一致，roundtrip 稳定）。
fn hooks_section(
    cfg: &NeocodeConfigFile,
) -> Option<BTreeMap<String, BTreeMap<String, Vec<HookHandlerDoc>>>> {
    if cfg.hooks.is_empty() {
        return None;
    }
    let mut out: BTreeMap<String, BTreeMap<String, Vec<HookHandlerDoc>>> = BTreeMap::new();
    for h in &cfg.hooks {
        let (command, url, headers, mcp_tool, allowed_env_vars) = match &h.delivery {
            HookDelivery::Command(argv) => {
                (Some(argv.clone()), None, BTreeMap::new(), None, Vec::new())
            }
            HookDelivery::Http {
                url,
                headers,
                allowed_env_vars,
            } => (
                None,
                Some(url.clone()),
                headers.iter().cloned().collect(),
                None,
                allowed_env_vars.clone(),
            ),
            HookDelivery::McpTool {
                server,
                tool,
                input_json,
            } => (
                None,
                None,
                BTreeMap::new(),
                Some(McpToolDoc {
                    server: server.clone(),
                    tool: tool.clone(),
                    input_json: input_json.clone(),
                }),
                Vec::new(),
            ),
        };
        out.entry(h.event.name().to_string())
            .or_default()
            .entry(h.matcher.clone())
            .or_default()
            .push(HookHandlerDoc {
                command,
                url,
                headers,
                mcp_tool,
                allowed_env_vars,
                if_rule: h.if_rule.as_ref().map(|r| r.to_string()),
                timeout_ms: h.timeout_ms,
                async_mode: match h.async_mode {
                    AsyncMode::Async => Some(true),
                    _ => None,
                },
            });
    }
    Some(out)
}

/// 同目录 tmp＋rename 原子写（与本仓 `atomic_write` 同构）。
fn atomic_write(path: &Path, data: &[u8]) -> std::io::Result<()> {    use std::sync::atomic::{AtomicU64, Ordering};
    static SEQ: AtomicU64 = AtomicU64::new(0);
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(dir)?;
    // tmp 名带 pid＋进程内序号：同进程并发 save 也不撞
    // （并行测试抓到过同 pid 共享 tmp 导致的 rename 竞态）。
    let tmp: PathBuf = dir.join(format!(
        ".neocode.{}-{}.tmp",
        std::process::id(),
        SEQ.fetch_add(1, Ordering::SeqCst)
    ));
    std::fs::write(&tmp, data)?;
    std::fs::rename(&tmp, path)?;
    Ok(())
}

// ============================================================================
// schema 导出（D11：tui.json/`$schema` 对等；TOML 仍是真源）
// ============================================================================

/// 配置 schema（注释模板；TOML 仍是唯一真源，本函数只做文档导出）。
///
/// 漂移律：模板内动作标签由 [`Action::all`] 生成 —— 加动作不改模板
/// 即编译仍过但单测红（`schema_covers_all_action_labels`），改模板才绿。
/// 调用方（`neocode config --schema` 之类）原样打印即可。
pub fn config_schema() -> String {
    let mut actions: Vec<&str> = Action::all().iter().map(|a| a.label()).collect();
    actions.sort();
    let mut s = String::from(
        "# neocode.toml schema（D11 导出；本文件是注释模板，真源仍是 TOML 解析）\n\
         # 全部节可选；未知键/非字符串值静默跳过（前向兼容）。\n\
         \n\
         # [keymap]：combo → action label（可改键见 keymap 规则；固定键不可占）。\n\
         # combo 形如 \"ctrl+y\"；label 取值：\n",
    );
    for label in &actions {
        s.push_str(&format!("#   - \"{label}\"\n"));
    }
    s.push_str(
        "# 例：[keymap]\n\
         #   \"ctrl+y\" = \"paste\"\n\
         \n\
         #\n",
    );
    s.push_str(
        "# [permissions]：preset 取值 standard / plan / full-access。\n\
         # 例：[permissions]\n\
         #   preset = \"plan\"\n\
         \n\
         #\n",
    );
    s.push_str(
        "# [rules]：deny/ask/allow 三表（表内末胜；跨表 deny＞ask＞allow）。\n\
         # 条目形如 \"Exec(ntcode *)\" / \"Run(*)\"（tool 名隔离，不串味）。\n\
         # 例：[rules]\n\
         #   deny = [\"Exec(rm -rf *)\"]\n\
         #   ask = [\"Run(*)\"]\n\
         #   allow = []\n\
         \n\
         # [hooks.<Event>]：事件 → matcher → handler 数组（数组序即执行序）。\n\
         # handler 三型取一（键在即型）：\n\
         #   command = [\"argv...\"]                          —— argv 直调\n\
         #   url = \"http://…\" + headers = { \"K\" = \"V\" }    —— HTTP POST（不跟重定向）\n\
         #   allowed_env_vars = [\"TOKEN\"]                    —— HTTP 头 ${VAR} 插值白名单（未声明即拒）\n\
         #   mcp_tool = { server = \"名字\", tool = \"工具\", input_json = \"{…}\"（可选） } —— MCP 调用\n\
         # 可选键：timeout_ms = N、async = true（仅 SessionStart 后台跑）、\n\
         #         if = \"Exec(git *)\"（仅 Pre/PostToolUse 求值）。\n\
         # matcher 精确串才跑（\"*\" 全配；正则分支 v1 跳过注记）；\n\
         # 已接线事件：PreToolUse/SessionStart/SessionEnd/UserPromptSubmit/Stop/PostToolUse；\n\
         # 其余事件配了即装载期注记（不会运行）。\n\
         # 例：[hooks.PreToolUse]\n\
         #   \"Exec\" = [{ command = [\"./hook.sh\"] }]\n",
    );
    s
}

// ============================================================================
// 应用层：文件形态 → 生效配置（含 warnings）
// ============================================================================

/// 应用文件配置到一份默认 keymap，返回 `(keymap, warnings)`。
///
/// - 未知 action label ⇒ 跳过该条＋一条 warning（前向兼容）；
/// - 撞固定键／重复占用 ⇒ `remap` 本身会拒，拒因进 warnings（不抛错）；
/// - 标签 `"unbind"` ⇒ 显式解绑该组合（覆盖默认表绑定；CLI
///   `config keymap-set ctrl+v=unbind` 的落盘形态，2026-10-18 加）。
pub fn apply_keymap(base: &Keymap, file: &NeocodeConfigFile) -> (Keymap, Vec<String>) {
    let mut map = base.clone();
    let mut warnings = Vec::new();
    let mut combos: Vec<&String> = file.keymap.keys().collect();
    combos.sort();
    for combo in combos {
        let label = match file.keymap.get(combo) {
            Some(l) => l,
            None => continue,
        };
        if label == "unbind" {
            map.unbind(combo);
            continue;
        }
        let action = match Action::from_label(label) {
            Some(a) => a,
            None => {
                warnings.push(format!("未知动作 {label:?}（{combo} 被跳过）"));
                continue;
            }
        };
        if let Err(e) = map.remap(combo, action) {
            warnings.push(format!("{combo} 未生效：{e:?}"));
        }
    }
    (map, warnings)
}

/// 应用预设：`Some` 且可解析 ⇒ 该预设；否则 `None`＋warning（fail-closed：不猜）。
pub fn apply_preset(file: &NeocodeConfigFile) -> (Option<Preset>, Vec<String>) {
    match &file.preset {
        None => (None, vec![]),
        Some(s) => match Preset::parse(s) {
            Some(p) => (Some(p), vec![]),
            None => (
                None,
                vec![format!("未知预设 {s:?}，已忽略（未回落默认）")],
            ),
        },
    }
}

/// 组装求值（W3-B2）：文件三表直接求值（无泄漏版）。
///
/// `Policy` 借用视图装不下 owned 的 `Vec<String>`（借用逃不出函数），
/// 故本函数直调切片版求值核 —— L1/L2 顺序逻辑唯一真身在
/// [`evaluate_slices`]，此处零重复。
pub fn evaluate_file(file: &NeocodeConfigFile, call: &super::ToolCall<'_>) -> Option<super::Decision> {
    super::evaluate_slices(&file.rules_deny, &file.rules_ask, &file.rules_allow, call)
}

// ============================================================================
// 托管熔断生效域（CX-X3，纯谓词）
// ============================================================================

/// `allow_managed_hooks_only` 是否生效（CX-X3）。
///
/// 上游语义（openai/codex `docs/config.md` Lifecycle hooks 实证，2026-10-16）：
/// 管理员在 `requirements.toml` 顶层置 `allow_managed_hooks_only = true`；
/// 放 `config.toml` 里**不生效**。本谓词是纯的：两处"置位了吗"由调用方
/// （读两份文件的执行面）给布尔。
pub fn managed_hooks_only_effective(requirements_set: bool, _config_file_set: bool) -> bool {
    requirements_set
}

/// 解析 requirements 文件中的托管开关（B7 文件形态）。
///
/// 形态（Codex 兼容）：TOML 顶层 `allow_managed_hooks_only = true`。
/// 缺键／非布尔／坏 TOML ⇒ `false`（fail-closed：读不出托管令即当无令，
/// 不猜；坏文件由调用方另行 warning，本函数只答布尔）。
pub fn parse_requirements_flag(text: &str) -> bool {
    let v: toml::Value = match toml::from_str(text) {
        Ok(v) => v,
        Err(_) => return false,
    };
    v.get("allow_managed_hooks_only")
        .and_then(|b| b.as_bool())
        .unwrap_or(false)
}

// ============================================================================
// 测试（临时路径，无新增依赖）
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static COUNTER: AtomicU64 = AtomicU64::new(0);

    fn tmp_path() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        std::env::temp_dir().join(format!("neocode-cfg-test-{}-{n}.toml", std::process::id()))
    }

    // ── 解析 ───────────────────────────────────────────────────────────

    #[test]
    fn parse_full_file() {
        let cfg = parse("[keymap]\n\"ctrl+y\" = \"paste\"\n[permissions]\npreset = \"plan\"\n")
            .expect("parse");
        assert_eq!(cfg.keymap.get("ctrl+y").map(String::as_str), Some("paste"));
        assert_eq!(cfg.preset.as_deref(), Some("plan"));
    }

    #[test]
    fn parse_empty_is_default() {
        let cfg = parse("").expect("empty parses");
        assert!(cfg.keymap.is_empty());
        assert_eq!(cfg.preset, None);
    }

    #[test]
    fn parse_broken_is_err_not_default() {
        // ★ 坏 TOML 必须 Err（调用方打 warning），不得静默回默认
        assert!(parse("[keymap\nbroken!!!").is_err());
    }

    #[test]
    fn parse_ignores_non_string_values() {
        let cfg = parse("[keymap]\n\"ctrl+y\" = 42\n").expect("parse");
        assert!(cfg.keymap.is_empty(), "非字符串值跳过");
    }

    // ── load/save ──────────────────────────────────────────────────────

    #[test]
    fn load_missing_is_default() {
        // ★ 缺文件 ⇒ Ok(default)，不是 Err（首跑无声）
        let p = tmp_path();
        let _ = std::fs::remove_file(&p);
        assert_eq!(load(&p).expect("missing"), NeocodeConfigFile::default());
    }

    #[test]
    fn save_then_load_roundtrip() {
        let p = tmp_path();
        let mut cfg = NeocodeConfigFile::default();
        cfg.keymap.insert("ctrl+y".into(), "paste".into());
        cfg.preset = Some("plan".into());
        save(&p, &cfg).expect("save");
        assert_eq!(load(&p).expect("load"), cfg);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn save_creates_parent_dirs() {
        let dir = std::env::temp_dir().join(format!(
            "neocode-cfg-nest-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::SeqCst)
        ));
        let p = dir.join("sub").join("neocode.toml");
        save(&p, &NeocodeConfigFile::default()).expect("save with mkdir -p");
        assert!(p.is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ── 应用 ───────────────────────────────────────────────────────────

    #[test]
    fn apply_keymap_applies_and_warns() {
        let mut file = NeocodeConfigFile::default();
        file.keymap.insert("ctrl+y".into(), "paste".into());
        file.keymap.insert("ctrl+z".into(), "no-such-action".into());
        file.keymap.insert("enter".into(), "paste".into());
        let (map, warnings) = apply_keymap(&Keymap::defaults(), &file);
        assert_eq!(map.lookup("ctrl+y"), Some(Action::Paste));
        assert_eq!(warnings.len(), 2, "未知动作＋撞固定键各一条：{warnings:?}");
    }

    #[test]
    fn apply_keymap_unbind_label_removes_default() {
        // ★ 2026-10-18：`"unbind"` 是配置面保留标签（CLI set 的落盘形态）。
        // 摘默认绑定＋对未绑定组合幂等，均无告警——「解绑即刻失效」的另一半
        // 在 TUI 派发面（nt_dialogue_tui 的 typed 查表）。
        let mut file = NeocodeConfigFile::default();
        file.keymap.insert("ctrl+v".into(), "unbind".into());
        let (map, warnings) = apply_keymap(&Keymap::defaults(), &file);
        assert_eq!(map.lookup("ctrl+v"), None, "unbind 应摘掉默认绑定");
        assert!(warnings.is_empty(), "unbind 不告警：{warnings:?}");

        file.keymap.insert("f9".into(), "unbind".into());
        let (map2, w2) = apply_keymap(&Keymap::defaults(), &file);
        assert_eq!(map2.lookup("f9"), None);
        assert!(w2.is_empty(), "未绑定组合的 unbind 幂等：{w2:?}");
    }

    #[test]
    fn apply_preset_known_and_unknown() {
        let mut file = NeocodeConfigFile::default();
        file.preset = Some("plan".into());
        assert_eq!(apply_preset(&file).0, Some(Preset::Plan));
        file.preset = Some("ultra".into());
        let (p, w) = apply_preset(&file);
        assert_eq!(p, None, "未知预设不回落");
        assert_eq!(w.len(), 1);
        file.preset = None;
        assert_eq!(apply_preset(&file), (None, vec![]));
    }

    // ── 托管熔断生效域（CX-X3） ────────────────────────────────────────

    #[test]
    fn requirements_flag_top_level_bool_only() {
        // ★ B7 文件形态：顶层 bool 真即置位；缺键/非布尔/坏文件即 false
        assert!(parse_requirements_flag("allow_managed_hooks_only = true\n"));
        assert!(!parse_requirements_flag(""));
        assert!(!parse_requirements_flag("allow_managed_hooks_only = false\n"));
        assert!(!parse_requirements_flag("allow_managed_hooks_only = \"yes\"\n"));
        assert!(!parse_requirements_flag("[hooks]\nallow_managed_hooks_only = true\n"), "须顶层，节内不算");
        assert!(!parse_requirements_flag("not toml [[[\n"));
    }

    #[test]
    fn schema_covers_all_action_labels() {
        // ★ 漂移律：Action 加标签不改模板即红（模板动作行由 Action::all 生成，
        // 本断言钉的是"节结构"，防手写模板漏节）。
        let schema = config_schema();
        for section in ["[keymap]", "[permissions]", "[rules]", "[hooks"] {
            assert!(schema.contains(section), "缺节 {section}");
        }
        for a in Action::all() {
            assert!(
                schema.contains(a.label()),
                "缺动作标签 {}",
                a.label()
            );
        }
        assert!(schema.contains("standard"), "缺 preset 取值");
        assert!(schema.contains("deny"), "缺规则表");
    }

    #[test]
    fn managed_only_follows_requirements_side() {
        // ★ 只认 requirements 侧：放错文件（仅 config 侧置位）即不生效
        assert!(managed_hooks_only_effective(true, false));
        assert!(managed_hooks_only_effective(true, true));
        assert!(
            !managed_hooks_only_effective(false, true),
            "config 侧同名项不算：放错文件即无效"
        );
        assert!(!managed_hooks_only_effective(false, false));
    }

    // ── 规则表（W3-B2a） ──────────────────────────────────────────────

    #[test]
    fn parse_rules_three_lists() {
        let cfg = parse(
            "[rules]\ndeny = [\"Bash(rm *)\"]\nask = [\"Bash(git push *)\"]\nallow = [\"Bash\"]\n",
        )
        .expect("parse");
        assert_eq!(cfg.rules_deny, vec!["Bash(rm *)".to_string()]);
        assert_eq!(cfg.rules_ask, vec!["Bash(git push *)".to_string()]);
        assert_eq!(cfg.rules_allow, vec!["Bash".to_string()]);
    }

    #[test]
    fn parse_rules_missing_is_empty() {
        let cfg = parse("[permissions]\npreset = \"plan\"\n").expect("parse");
        assert!(cfg.rules_deny.is_empty());
        assert!(cfg.rules_ask.is_empty());
        assert!(cfg.rules_allow.is_empty());
    }

    #[test]
    fn parse_rules_skips_non_string() {
        let cfg = parse("[rules]\ndeny = [\"Bash(rm *)\", 42]\n").expect("parse");
        assert_eq!(cfg.rules_deny, vec!["Bash(rm *)".to_string()]);
    }

    // ── hook 表（P0-1 v1） ─────────────────────────────────────────────

    #[test]
    fn parse_hooks_exact_and_timeout() {
        let cfg = parse(
            "[hooks.PreToolUse]\n\"Exec\" = [{ command = [\"./hook.sh\", \"--fast\"], timeout_ms = 5000 }]\n",
        )
        .expect("parse");
        assert_eq!(cfg.hooks.len(), 1);
        let h = &cfg.hooks[0];
        assert_eq!(h.event, HookEvent::PreToolUse);
        assert_eq!(h.matcher, "Exec");
        assert_eq!(
            h.delivery,
            HookDelivery::Command(vec!["./hook.sh".to_string(), "--fast".to_string()])
        );
        assert_eq!(h.timeout_ms, Some(5000));
        assert_eq!(h.async_mode, AsyncMode::Sync, "缺省同步");
    }

    #[test]
    fn parse_hooks_rejects_garbage_shapes() {
        // ★ 未知事件／空命令／坏形状 `if`／坏超时即拒收（收了等于假承诺）；
        // HTTP/MCP 自 v2 接收入表（见 parse_accepts_http_headers_and_rejects_bad_scheme／
        // parse_accepts_mcp_tool_and_rejects_malformed）。
        let cfg = parse(
            "[hooks.NopeEvent]\n\"Exec\" = [{ command = [\"x\"] }]\n\
             [hooks.PreToolUse]\n\"Exec\" = [{ command = [] }, { url = \"http://h\" }, { command = [\"ok\"] }, { command = [\"t\"], timeout_ms = -1 }, { command = [\"i\"], if = \"Bash(git * && ls)\" }]\n",
        )
        .expect("parse");
        assert_eq!(
            cfg.hooks.len(),
            3,
            "url＋ok＋坏超时去值三条（空命令与坏 if 仍拒）"
        );
        assert!(cfg.hooks.iter().any(|h| h.delivery
            == HookDelivery::Http {
                url: "http://h".into(),
                headers: vec![],
                allowed_env_vars: vec![],
            }));
        assert!(cfg
            .hooks
            .iter()
            .any(|h| h.delivery == HookDelivery::Command(vec!["ok".to_string()])));
        let t = cfg
            .hooks
            .iter()
            .find(|h| h.delivery == HookDelivery::Command(vec!["t".to_string()]))
            .expect("t");
        assert_eq!(t.timeout_ms, None, "负超时去值不断整条");
    }

    #[test]
    fn hook_handlers_for_matches_exact_and_skips_regex() {
        // ★ 精确＋全配命中，正则跳过计数（删计数即红；执行面注记靠它）。
        fn cmd0(h: &HookHandlerSpec) -> String {
            match &h.delivery {
                HookDelivery::Command(c) => c[0].clone(),
                other => panic!("命令型期望，实为 {other:?}"),
            }
        }
        let mut cfg = NeocodeConfigFile::default();
        cfg.hooks.push(HookHandlerSpec {
            event: HookEvent::PreToolUse,
            matcher: "Exec".to_string(),
            delivery: HookDelivery::Command(vec!["a".to_string()]),
            if_rule: None,
            timeout_ms: None,
            async_mode: AsyncMode::Sync,
        });
        cfg.hooks.push(HookHandlerSpec {
            event: HookEvent::PreToolUse,
            matcher: "*".to_string(),
            delivery: HookDelivery::Command(vec!["b".to_string()]),
            if_rule: None,
            timeout_ms: None,
            async_mode: AsyncMode::Sync,
        });
        cfg.hooks.push(HookHandlerSpec {
            event: HookEvent::PreToolUse,
            matcher: "Exec.*".to_string(),
            delivery: HookDelivery::Command(vec!["c".to_string()]),
            if_rule: None,
            timeout_ms: None,
            async_mode: AsyncMode::Sync,
        });
        cfg.hooks.push(HookHandlerSpec {
            event: HookEvent::PostToolUse,
            matcher: "Exec".to_string(),
            delivery: HookDelivery::Command(vec!["d".to_string()]),
            if_rule: None,
            timeout_ms: None,
            async_mode: AsyncMode::Sync,
        });
        let (hit, skipped) = hook_handlers_for(&cfg, HookEvent::PreToolUse, "Exec");
        assert_eq!(
            hit.iter().map(cmd0).collect::<Vec<_>>(),
            vec!["a".to_string(), "b".to_string()]
        );
        assert_eq!(skipped, 1, "正则分支须计数");
        let (hit_run, _) = hook_handlers_for(&cfg, HookEvent::PreToolUse, "Run");
        assert_eq!(hit_run.len(), 1, "仅全配命中 Run");
    }

    #[test]
    fn parse_carries_if_rule_and_skips_malformed() {
        // ★ if 执行面解析（v2 缩小）：合法 if 随表入 spec；形状非法跳过（fail-closed，
        // 与 v1「有 if 即整条跳过」同向但更窄）；非字符串 if 同拒。
        let cfg = parse(
            "[hooks.PreToolUse]\n\
             \"Exec\" = [{ command = [\"./a.sh\"], \"if\" = \"Exec(git *)\" }]\n\
             \"Run\" = [{ command = [\"./b.sh\"], \"if\" = \"Run(a && b)\" }]\n\
             \"*\" = [{ command = [\"./c.sh\"], \"if\" = 123 }]\n",
        )
        .expect("parse");
        assert_eq!(cfg.hooks.len(), 1, "仅合法 if 入表");
        let h = &cfg.hooks[0];
        assert_eq!(h.matcher, "Exec");
        let r = h.if_rule.as_ref().expect("if 须随解析入 spec");
        assert_eq!(r.tool, "Exec");
        assert_eq!(r.args_glob.as_deref(), Some("git *"));
    }

    #[test]
    fn parse_accepts_http_headers_and_rejects_bad_scheme() {
        // ★ v2：url 键在即 Http 型；headers 键序确定化；非 http/https 与坏 headers 拒。
        let cfg = parse(
            "[hooks.PostToolUse]\n\
             \"*\" = [{ url = \"https://h/x\", headers = { \"B\" = \"2\", \"A\" = \"1\" } }, \
             { url = \"ftp://nope\" }, { url = 123 }, \
             { url = \"http://h\", headers = { \"A\" = 7 } }]\n",
        )
        .expect("parse");
        assert_eq!(cfg.hooks.len(), 1, "仅 https＋全串 headers 入表");
        assert_eq!(
            cfg.hooks[0].delivery,
            HookDelivery::Http {
                url: "https://h/x".to_string(),
                headers: vec![
                    ("A".to_string(), "1".to_string()),
                    ("B".to_string(), "2".to_string()),
                ],
                allowed_env_vars: vec![],
            },
            "headers 须按键序归一"
        );
        assert_eq!(cfg.hooks[0].delivery.kind(), HandlerKind::Http);
    }

    #[test]
    fn parse_allowed_env_vars_whitelist_gates_headers() {
        // ★ v2.1：`${VAR}` 白名单——声明＋引用配对才入表；未声明／坏名／非数组／
        // 畸形占位符／声明在非 HTTP 型＝拒（fail-closed，不留字面量假承诺）。
        let cfg = parse(
            "[hooks.PostToolUse]\n\
             \"*\" = [{ url = \"https://h/x\", headers = { \"X-Token\" = \"Bearer ${TOKEN}\" }, \
             allowed_env_vars = [\"TOKEN\"] }, \
             { url = \"https://h/x\", headers = { \"A\" = \"${UNDECLARED}\" } }, \
             { url = \"https://h/x\", headers = { \"A\" = \"${BAD-NAME}\" } }, \
             { url = \"https://h/x\", headers = { \"A\" = \"${UNCLOSED\" } }, \
             { url = \"https://h/x\", headers = { \"A\" = \"${TOKEN}\" }, allowed_env_vars = \"TOKEN\" }, \
             { url = \"https://h/x\", headers = { \"A\" = \"x\" }, allowed_env_vars = [7] }, \
             { command = [\"c\"], allowed_env_vars = [\"TOKEN\"] }]\n",
        )
        .expect("parse");
        assert_eq!(cfg.hooks.len(), 1, "仅声明＋引用配对的一条入表");
        assert_eq!(
            cfg.hooks[0].delivery,
            HookDelivery::Http {
                url: "https://h/x".to_string(),
                headers: vec![("X-Token".to_string(), "Bearer ${TOKEN}".to_string())],
                allowed_env_vars: vec!["TOKEN".to_string()],
            }
        );
    }

    #[test]
    fn interpolate_env_vars_substitutes_and_fails_closed() {
        // ★ v2.1 纯函数：声明＋有值才替换；未声明／未设置／畸形一律 Err。
        let allowed = vec!["TOKEN".to_string(), "HOST".to_string()];
        let lookup = |n: &str| match n {
            "TOKEN" => Some("s3".to_string()),
            "HOST" => Some("db1".to_string()),
            _ => None,
        };
        let got = interpolate_env_vars("Bearer ${TOKEN}@${HOST}", &allowed, lookup)
            .expect("声明＋有值须替换成功");
        assert_eq!(got, "Bearer s3@db1");
        assert_eq!(
            interpolate_env_vars("no refs", &[], lookup).expect("无占位符原样"),
            "no refs"
        );
        let e = interpolate_env_vars("${PATH}", &allowed, lookup).expect_err("未声明须拒");
        assert!(e.contains("未在 allowed_env_vars"), "{e}");
        let e = interpolate_env_vars("${TOKEN}", &allowed, |_| None).expect_err("未设置须拒");
        assert!(e.contains("未设置"), "{e}");
        let e = interpolate_env_vars("${oops", &[], lookup).expect_err("未闭合须拒");
        assert!(e.contains("未闭合"), "{e}");
    }

    #[test]
    fn parse_accepts_mcp_tool_and_rejects_malformed() {
        // ★ v2：mcp_tool 子表键在即 McpTool 型；缺 server/tool、坏 input_json、坏表形拒。
        let cfg = parse(
            "[hooks.SessionEnd]\n\
             \"*\" = [{ mcp_tool = { server = \"ops\", tool = \"notify\" } }, \
             { mcp_tool = { server = \"ops\", tool = \"notify\", input_json = \"{}\" } }, \
             { mcp_tool = { server = \"ops\" } }, { mcp_tool = \"flat\" }, \
             { mcp_tool = { server = \"s\", tool = \"t\", input_json = 7 } }]\n",
        )
        .expect("parse");
        assert_eq!(cfg.hooks.len(), 2, "仅合法两条");
        assert_eq!(
            cfg.hooks[0].delivery,
            HookDelivery::McpTool {
                server: "ops".to_string(),
                tool: "notify".to_string(),
                input_json: None,
            }
        );
        assert_eq!(
            cfg.hooks[1].delivery,
            HookDelivery::McpTool {
                server: "ops".to_string(),
                tool: "notify".to_string(),
                input_json: Some("{}".to_string()),
            }
        );
        assert_eq!(cfg.hooks[0].delivery.kind(), HandlerKind::McpTool);
    }

    #[test]
    fn parse_rejects_ambiguous_and_prompt_agent_keys() {
        // ★ v2 fail-closed：恰一型合法——command+url／url+mcp_tool 同现即拒；
        // prompt/agent 无执行面（收了等于假承诺）即拒。
        let cfg = parse(
            "[hooks.PreToolUse]\n\
             \"*\" = [{ command = [\"a\"], url = \"http://h\" }, \
             { url = \"http://h\", mcp_tool = { server = \"s\", tool = \"t\" } }, \
             { prompt = \"判一下\" }, { agent = \"子代理\" }, \
             { command = [\"ok\"] }]\n",
        )
        .expect("parse");
        assert_eq!(cfg.hooks.len(), 1, "仅单型 command 入表");
        assert_eq!(
            cfg.hooks[0].delivery,
            HookDelivery::Command(vec!["ok".to_string()])
        );
    }

    #[test]
    fn parse_carries_async_flag() {
        // ★ v2：async=true ⇒ Async；false／缺／非布尔 ⇒ Sync（不猜）。
        // 按投递名找（不赌事件表序——toml Table 键序，不该成为断言对象）。
        let cfg = parse(
            "[hooks.SessionStart]\n\"*\" = [{ command = [\"a\"], async = true }]\n\
             [hooks.SessionEnd]\n\"*\" = [{ command = [\"b\"], async = false }, { command = [\"c\"], async = 1 }]\n",
        )
        .expect("parse");
        assert_eq!(cfg.hooks.len(), 3);
        let by = |name: &str| {
            cfg.hooks
                .iter()
                .find(|h| h.delivery == HookDelivery::Command(vec![name.to_string()]))
                .expect(name)
                .async_mode
        };
        assert_eq!(by("a"), AsyncMode::Async);
        assert_eq!(by("b"), AsyncMode::Sync);
        assert_eq!(by("c"), AsyncMode::Sync, "非布尔不猜");
    }

    #[test]
    fn hook_handlers_in_none_event_ignores_matcher() {
        // ★ v2：matcher_field()=="none" 的事件（UserPromptSubmit/Stop）matcher
        // 忽略 ⇒ 全收；带 key 的事件（SessionStart=start_kind）按精确串过滤。
        let mut cfg = NeocodeConfigFile::default();
        for (event, matcher, cmd) in [
            (HookEvent::UserPromptSubmit, "随便写", "a"),
            (HookEvent::UserPromptSubmit, "*", "b"),
            (HookEvent::Stop, "xyz", "c"),
            (HookEvent::SessionStart, "startup", "d"),
            (HookEvent::SessionStart, "resume", "e"),
            (HookEvent::SessionStart, "*", "f"),
        ] {
            cfg.hooks.push(HookHandlerSpec {
                event,
                matcher: matcher.to_string(),
                if_rule: None,
                delivery: HookDelivery::Command(vec![cmd.to_string()]),
                timeout_ms: None,
                async_mode: AsyncMode::Sync,
            });
        }
        let (ups, sk) = hook_handlers_in(&cfg.hooks, HookEvent::UserPromptSubmit, "");
        assert_eq!(ups.len(), 2, "none 事件 matcher 忽略全收");
        assert_eq!(sk, 0);
        let (stop, _) = hook_handlers_in(&cfg.hooks, HookEvent::Stop, "");
        assert_eq!(stop.len(), 1, "Stop 亦 none（matcher=xyz 也收）");
        let cmd0s = |hs: &[HookHandlerSpec]| {
            hs.iter()
                .filter_map(|h| match &h.delivery {
                    HookDelivery::Command(c) => c.first().cloned(),
                    _ => None,
                })
                .collect::<Vec<_>>()
        };
        let (start, _) = hook_handlers_in(&cfg.hooks, HookEvent::SessionStart, "startup");
        assert_eq!(
            cmd0s(&start),
            vec!["d".to_string(), "f".to_string()],
            "start_kind 精确命中 startup＋全配"
        );
        let (start_resume, _) = hook_handlers_in(&cfg.hooks, HookEvent::SessionStart, "resume");
        assert_eq!(cmd0s(&start_resume), vec!["e".to_string(), "f".to_string()]);
        let (end_quit, _) = hook_handlers_in(&cfg.hooks, HookEvent::SessionEnd, "quit");
        assert!(end_quit.is_empty(), "SessionEnd（end_reason）无 spec 即空");
    }

    #[test]
    fn hook_config_notes_reports_unwired_if_async() {
        // ★ v2 装载期注记（D8.1/D8.7 落地）：未接线事件聚合计数＋if 无工具上下文＋
        // async 非 SessionStart；三项各一条；全合法时零噪声。
        // 注记序不作断言（cfg.hooks 序＝键序；断言按内容项）。
        let cfg = parse(
            "[hooks.SubagentStart]\n\"*\" = [{ command = [\"a\"] }, { command = [\"b\"] }]\n\
             [hooks.SessionStart]\n\"*\" = [{ command = [\"c\"], \"if\" = \"Exec(ls)\" }, { command = [\"d\"], async = true }]\n\
             [hooks.SessionEnd]\n\"*\" = [{ command = [\"e\"], async = true }]\n\
             [hooks.PreToolUse]\n\"Exec\" = [{ command = [\"f\"], \"if\" = \"Exec(ls)\" }]\n",
        )
        .expect("parse");
        assert_eq!(cfg.hooks.len(), 6);
        let notes = hook_config_notes(&cfg);
        assert_eq!(notes.len(), 3, "注记恰三条：{notes:?}");
        assert!(
            notes
                .iter()
                .any(|n| n.contains("SubagentStart") && n.contains("2 个 handler")),
            "未接线事件聚合计数：{notes:?}"
        );
        assert!(
            notes
                .iter()
                .any(|n| n.contains("SessionStart") && n.contains("if 条件不生效")),
            "SessionStart 的 if 无工具上下文须注记：{notes:?}"
        );
        assert!(
            notes
                .iter()
                .any(|n| n.contains("SessionEnd") && n.contains("async")),
            "SessionEnd 的 async 降同步须注记：{notes:?}"
        );
        // 干净配置零噪声（防"恒打注记"式假信号）。
        let clean = parse("[hooks.PreToolUse]\n\"Exec\" = [{ command = [\"x\"] }]\n").expect("parse");
        assert!(hook_config_notes(&clean).is_empty());
    }

    #[test]
    fn save_roundtrip_with_hooks() {
        // ★ 落盘不丢 hook（三型＋if＋async roundtrip；丢了等于静默吞没，T0-1）。
        // 注意：headers 恒按键序（解析期 sort 归一——构造样本须已是序，否则roundtrip 不等）。
        let p = tmp_path();
        let mut cfg = NeocodeConfigFile::default();
        // 构造序＝事件名字典序（PreToolUse＜SessionEnd＜SessionStart）——
        // 与解析序一致（toml Table 键序），roundtrip 才逐位相等。
        cfg.hooks.push(HookHandlerSpec {
            event: HookEvent::PreToolUse,
            matcher: "Exec".to_string(),
            if_rule: Some(IfRule {
                tool: "Exec".into(),
                args_glob: Some("git *".into()),
            }),
            delivery: HookDelivery::Command(vec!["./hook.sh".to_string()]),
            timeout_ms: Some(1000),
            async_mode: AsyncMode::Sync,
        });
        cfg.hooks.push(HookHandlerSpec {
            event: HookEvent::SessionEnd,
            matcher: "*".to_string(),
            if_rule: None,
            delivery: HookDelivery::McpTool {
                server: "ops".to_string(),
                tool: "notify".to_string(),
                input_json: Some("{\"level\":\"info\"}".to_string()),
            },
            timeout_ms: Some(500),
            async_mode: AsyncMode::Sync,
        });
        cfg.hooks.push(HookHandlerSpec {
            event: HookEvent::SessionStart,
            matcher: "*".to_string(),
            if_rule: None,
            delivery: HookDelivery::Http {
                url: "http://127.0.0.1:8788/hook".to_string(),
                headers: vec![
                    ("A-Key".to_string(), "1".to_string()),
                    ("X-Token".to_string(), "t-${HOOK_TOKEN}".to_string()),
                ],
                allowed_env_vars: vec!["HOOK_TOKEN".to_string()],
            },
            timeout_ms: None,
            async_mode: AsyncMode::Async,
        });
        save(&p, &cfg).expect("save");
        let text = std::fs::read_to_string(&p).expect("read");
        assert!(text.contains("url = "), "HTTP 型须落盘：{text:?}");
        assert!(text.contains("mcp_tool"), "MCP 型须落盘：{text:?}");
        assert!(text.contains("async = true"), "async 须落盘：{text:?}");
        assert!(
            text.contains("allowed_env_vars") && text.contains("${HOOK_TOKEN}"),
            "allowed_env_vars 与占位符须落盘：{text:?}"
        );
        let back = parse(&text).expect("reparse");
        assert_eq!(back.hooks, cfg.hooks, "三型＋if＋async 全 roundtrip");
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn save_roundtrip_with_rules() {
        let p = tmp_path();
        let mut cfg = NeocodeConfigFile::default();
        cfg.rules_deny.push("Bash(rm *)".into());
        cfg.rules_allow.push("Bash".into());
        save(&p, &cfg).expect("save");
        assert_eq!(load(&p).expect("load"), cfg);
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn save_omits_empty_rules_section() {
        // ★ 空表不污染老文件（节省略；变异探针：恒写节即红）
        let p = tmp_path();
        save(&p, &NeocodeConfigFile::default()).expect("save");
        let text = std::fs::read_to_string(&p).expect("read");
        assert!(!text.contains("[rules]"), "空表不得出现 [rules] 节：{text:?}");
        let _ = std::fs::remove_file(&p);
    }

    #[test]
    fn evaluate_file_end_to_end() {
        use super::super::{Decision, ToolCall};
        let mut cfg = NeocodeConfigFile::default();
        cfg.rules_deny.push("Bash(git push *)".into());
        cfg.rules_allow.push("Bash".into());
        let call = ToolCall { tool: "Bash", spec: "git push origin main" };
        assert_eq!(evaluate_file(&cfg, &call), Some(Decision::Deny));
        let ls = ToolCall { tool: "Bash", spec: "ls" };
        assert_eq!(evaluate_file(&cfg, &ls), Some(Decision::Allow));
        let edit = ToolCall { tool: "Edit", spec: "a.ts" };
        assert_eq!(evaluate_file(&cfg, &edit), None, "无命中回落 risk×preset");
    }
}

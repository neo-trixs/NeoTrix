//! # nt_neocode_hooks —— 生命周期钩子事件＋匹配语义（纯规则，N1）
//!
//! ## 吸收来源
//!
//! Claude Code Hooks 文档（2026，`docs.anthropic.com/en/docs/claude-code/hooks`，
//! CODE-ENFORCED —— 机制描述逐条可引。Claude Code 本体 proprietary，
//! **只取文档公开的机制形状**，零逐字复制）：
//!
//! | 上游机制 | 上游原文锚点 | 本模块对应符号 |
//! |---|---|---|
//! | 三节律事件：每会话 / 每轮 / 每次工具调用 | 「per session: `SessionStart`/`SessionEnd` · per turn: `UserPromptSubmit`/`Stop` · on every tool call: `PreToolUse`/`PostToolUse`」 | [`HookEvent::cadence`] |
//! | matcher 三分支：全匹配 / 精确串（含 `\|` 列表）/ 正则 | 「`\"*\"`, `\"\"`, or omitted → Match all」「Only letters… → Exact string」「Contains any other character → regex, unanchored」 | [`Matcher::classify`] |
//! | `if` 权限规则式过滤（工具名＋参数一起判） | 「`if` uses permission rule syntax … `"Bash(git *)"` runs when any subcommand matches」 | [`IfRule::matches`] |
//! | exit 0 无输出＝无裁决（沉默≠批准） | 「Exit code 0 with no output means the hook has no decision … staying silent doesn't approve it」 | [`HookDecision::Silent`] |
//! | 同一 handler 多处定义只跑一次 | 「If you define the same handler in more than one settings file, it runs once」 | [`dedup_handlers`] |
//!
//! ## 为什么值得单独成文件
//!
//! neocode **零生命周期钩子**（开码核实：无 hook/event/matcher 基础设施）。
//! 上游的 matcher 三分支是**纯分类器** —— 极易写成"全按正则判"
//! （误伤精确串里的 `|`），或"全按精确判"（正则永不命中）。
//! 上游文档自己给了判定表，本模块把它逐条锁死。
//!
//! ## 边界（如实声明）
//!
//! 只建模**匹配与裁决语义**（纯规则）。不建模：进程派生、HTTP 投递、
//! 超时、异步唤醒、MCP 传输 —— 那些是执行面，需要 I/O 与运行时。
//!
//! ## Safety
//!
//! 纯函数＋纯数据：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

// ============================================================================
// 事件
// ============================================================================

/// 钩子事件（上游全集 —— 三节律＋独立事件；CC-H2 由 10 扩至 33）。
///
/// 节律归属严格按上游文档：`StopFailure` 明确记为 per-turn；
/// `PermissionRequest/Denied`、`PostToolBatch`、子代理/任务/Elicitation 系
/// 在 agentic loop 内 ⇒ per-tool-call；其余（通知/配置/目录/文件监视/
/// worktree/模型切换/MessageDisplay/TeammateIdle）是独立 async/顺序/展示事件
/// ⇒ [`Cadence::Standalone`]（本模块新增，不在上游三节律内，见该变体文档）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum HookEvent {
    SessionStart,
    SessionEnd,
    Setup,
    UserPromptSubmit,
    UserPromptExpansion,
    Stop,
    StopFailure,
    PreToolUse,
    PostToolUse,
    PostToolUseFailure,
    PermissionRequest,
    PermissionDenied,
    PostToolBatch,
    SubagentStart,
    SubagentStop,
    TaskCreated,
    TaskCompleted,
    Elicitation,
    ElicitationResult,
    PreCompact,
    PostCompact,
    PreModelSwitch,
    PostModelSwitch,
    MessageDisplay,
    Notification,
    TeammateIdle,
    InstructionsLoaded,
    ConfigChange,
    CwdChanged,
    DirectoryAdded,
    FileChanged,
    WorktreeCreate,
    WorktreeRemove,
}

impl HookEvent {
    /// 稳定名（与上游事件名逐字一致，便于对照文档）。
    pub fn name(self) -> &'static str {
        match self {
            HookEvent::SessionStart => "SessionStart",
            HookEvent::SessionEnd => "SessionEnd",
            HookEvent::Setup => "Setup",
            HookEvent::UserPromptSubmit => "UserPromptSubmit",
            HookEvent::UserPromptExpansion => "UserPromptExpansion",
            HookEvent::Stop => "Stop",
            HookEvent::StopFailure => "StopFailure",
            HookEvent::PreToolUse => "PreToolUse",
            HookEvent::PostToolUse => "PostToolUse",
            HookEvent::PostToolUseFailure => "PostToolUseFailure",
            HookEvent::PermissionRequest => "PermissionRequest",
            HookEvent::PermissionDenied => "PermissionDenied",
            HookEvent::PostToolBatch => "PostToolBatch",
            HookEvent::SubagentStart => "SubagentStart",
            HookEvent::SubagentStop => "SubagentStop",
            HookEvent::TaskCreated => "TaskCreated",
            HookEvent::TaskCompleted => "TaskCompleted",
            HookEvent::Elicitation => "Elicitation",
            HookEvent::ElicitationResult => "ElicitationResult",
            HookEvent::PreCompact => "PreCompact",
            HookEvent::PostCompact => "PostCompact",
            HookEvent::PreModelSwitch => "PreModelSwitch",
            HookEvent::PostModelSwitch => "PostModelSwitch",
            HookEvent::MessageDisplay => "MessageDisplay",
            HookEvent::Notification => "Notification",
            HookEvent::TeammateIdle => "TeammateIdle",
            HookEvent::InstructionsLoaded => "InstructionsLoaded",
            HookEvent::ConfigChange => "ConfigChange",
            HookEvent::CwdChanged => "CwdChanged",
            HookEvent::DirectoryAdded => "DirectoryAdded",
            HookEvent::FileChanged => "FileChanged",
            HookEvent::WorktreeCreate => "WorktreeCreate",
            HookEvent::WorktreeRemove => "WorktreeRemove",
        }
    }

    /// 节律（三节律＋独立）。
    pub fn cadence(self) -> Cadence {
        match self {
            HookEvent::SessionStart | HookEvent::SessionEnd | HookEvent::Setup => {
                Cadence::PerSession
            }
            HookEvent::UserPromptSubmit
            | HookEvent::UserPromptExpansion
            | HookEvent::Stop
            | HookEvent::StopFailure => Cadence::PerTurn,
            HookEvent::PreToolUse
            | HookEvent::PostToolUse
            | HookEvent::PostToolUseFailure
            | HookEvent::PermissionRequest
            | HookEvent::PermissionDenied
            | HookEvent::PostToolBatch
            | HookEvent::SubagentStart
            | HookEvent::SubagentStop
            | HookEvent::TaskCreated
            | HookEvent::TaskCompleted
            | HookEvent::Elicitation
            | HookEvent::ElicitationResult
            | HookEvent::PreCompact
            | HookEvent::PostCompact => Cadence::PerToolCall,
            _ => Cadence::Standalone,
        }
    }

    /// matcher 过滤的字段（上游逐事件表；`"none"`＝无 matcher 支持，带了也忽略）。
    pub fn matcher_field(self) -> &'static str {
        match self {
            HookEvent::PreToolUse
            | HookEvent::PostToolUse
            | HookEvent::PostToolUseFailure
            | HookEvent::PermissionRequest
            | HookEvent::PermissionDenied => "tool_name",
            HookEvent::SessionStart => "start_kind",
            HookEvent::Setup => "flag",
            HookEvent::SessionEnd => "end_reason",
            HookEvent::Notification => "notification_type",
            HookEvent::SubagentStart | HookEvent::SubagentStop => "agent_type",
            HookEvent::PreCompact | HookEvent::PostCompact => "trigger",
            HookEvent::PreModelSwitch | HookEvent::PostModelSwitch => "to_model",
            HookEvent::StopFailure => "error_type",
            HookEvent::ConfigChange => "source",
            HookEvent::DirectoryAdded => "add_kind",
            HookEvent::FileChanged => "watch_list",
            HookEvent::InstructionsLoaded => "load_reason",
            HookEvent::UserPromptExpansion => "command",
            HookEvent::Elicitation | HookEvent::ElicitationResult => "server",
            _ => "none",
        }
    }

    /// 解析事件名。未知 ⇒ `None`（调用方 fail-closed，**不猜**）。
    pub fn parse(s: &str) -> Option<Self> {
        match s.trim() {
            "SessionStart" => Some(HookEvent::SessionStart),
            "SessionEnd" => Some(HookEvent::SessionEnd),
            "Setup" => Some(HookEvent::Setup),
            "UserPromptSubmit" => Some(HookEvent::UserPromptSubmit),
            "UserPromptExpansion" => Some(HookEvent::UserPromptExpansion),
            "Stop" => Some(HookEvent::Stop),
            "StopFailure" => Some(HookEvent::StopFailure),
            "PreToolUse" => Some(HookEvent::PreToolUse),
            "PostToolUse" => Some(HookEvent::PostToolUse),
            "PostToolUseFailure" => Some(HookEvent::PostToolUseFailure),
            "PermissionRequest" => Some(HookEvent::PermissionRequest),
            "PermissionDenied" => Some(HookEvent::PermissionDenied),
            "PostToolBatch" => Some(HookEvent::PostToolBatch),
            "SubagentStart" => Some(HookEvent::SubagentStart),
            "SubagentStop" => Some(HookEvent::SubagentStop),
            "TaskCreated" => Some(HookEvent::TaskCreated),
            "TaskCompleted" => Some(HookEvent::TaskCompleted),
            "Elicitation" => Some(HookEvent::Elicitation),
            "ElicitationResult" => Some(HookEvent::ElicitationResult),
            "PreCompact" => Some(HookEvent::PreCompact),
            "PostCompact" => Some(HookEvent::PostCompact),
            "PreModelSwitch" => Some(HookEvent::PreModelSwitch),
            "PostModelSwitch" => Some(HookEvent::PostModelSwitch),
            "MessageDisplay" => Some(HookEvent::MessageDisplay),
            "Notification" => Some(HookEvent::Notification),
            "TeammateIdle" => Some(HookEvent::TeammateIdle),
            "InstructionsLoaded" => Some(HookEvent::InstructionsLoaded),
            "ConfigChange" => Some(HookEvent::ConfigChange),
            "CwdChanged" => Some(HookEvent::CwdChanged),
            "DirectoryAdded" => Some(HookEvent::DirectoryAdded),
            "FileChanged" => Some(HookEvent::FileChanged),
            "WorktreeCreate" => Some(HookEvent::WorktreeCreate),
            "WorktreeRemove" => Some(HookEvent::WorktreeRemove),
            _ => None,
        }
    }
}

/// 节律。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cadence {
    PerSession,
    PerTurn,
    PerToolCall,
    /// 独立事件（async 顺序/展示型，不在上游三节律内）。
    ///
    /// 上游生命周期图把它们画在主循环之外（standalone async／顺序／display-only）。
    /// 超时/唤醒语义归 `nt_neocode_hook_run` 的逐事件表，本变体只回答"节律归属"。
    Standalone,
}

// ============================================================================
// Matcher（三分支分类器）
// ============================================================================

/// Matcher 形状（三分支，上游判定表逐字实现）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Matcher {
    /// `"*"` / `""` / 省略 ⇒ 全匹配。
    MatchAll,
    /// 仅精确字符（字母数字 `_ - 空格 , |`）⇒ 精确串或 `|`/`,` 列表。
    Exact(Vec<String>),
    /// 含其他字符 ⇒ 非锚定正则（本模块只判分支归属，不跑正则引擎 ——
    /// 正则求值是调用方的事，这里只回答"该走哪条路"）。
    Regex(String),
}

impl Matcher {
    /// 分类 matcher 串（三分支，上游表逐条）。
    pub fn classify(pattern: &str) -> Self {
        let t = pattern.trim();
        if t.is_empty() || t == "*" {
            return Matcher::MatchAll;
        }
        // 精确字符集：letters, digits, `_`, `-`, spaces, `,`, `|`
        let exact_chars = t.chars().all(|c| {
            c.is_alphanumeric() || matches!(c, '_' | '-' | ' ' | ',' | '|')
        });
        if exact_chars {
            let alts: Vec<String> = t
                .split(|c| c == '|' || c == ',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            return Matcher::Exact(alts);
        }
        Matcher::Regex(t.to_string())
    }

    /// 精确分支求值（`Exact` 才有意义；其他分支返回 `None` ＝"不归我判"）。
    ///
    /// `value` 为待判字段（如 tool 名）。`|`/`,` 列表任一命中即 true。
    pub fn matches_exact(&self, value: &str) -> Option<bool> {
        match self {
            Matcher::MatchAll => Some(true),
            Matcher::Exact(alts) => Some(alts.iter().any(|a| a == value)),
            Matcher::Regex(_) => None,
        }
    }

    /// 窄集分类（CC-H4）：`FileChanged`/`StopFailure` 的 matcher 只认
    /// 字母数字/`_`/`|`；`-`/空格/`,` 即走正则分支。
    ///
    /// ★ 陷阱：`"Edit, Write"` 在此二事件下是**正则**，不是两选一；
    /// `".env"`（含点）同样进正则分支 —— 调用方须走正则引擎，不得按列表解。
    pub fn classify_narrow(pattern: &str) -> Self {
        let t = pattern.trim();
        if t.is_empty() || t == "*" {
            return Matcher::MatchAll;
        }
        let narrow = t
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '_' | '|'));
        if narrow {
            let alts: Vec<String> = t
                .split('|')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect();
            return Matcher::Exact(alts);
        }
        Matcher::Regex(t.to_string())
    }

    /// 该事件用窄集（上游表：仅 `FileChanged`/`StopFailure`）。
    pub fn narrow_for_event(event: HookEvent) -> bool {
        matches!(event, HookEvent::FileChanged | HookEvent::StopFailure)
    }

    /// 事件感知分类入口（宽/窄二选一）。
    ///
    /// 无 matcher 支持的事件（`matcher_field()=="none"`，如 `CwdChanged`）
    /// 调它也无害，但调用方**应先查字段表并跳过** —— 分类器不替调用方
    /// 做"该不该判"的决定（判了也无处用）。
    pub fn classify_for_event(event: HookEvent, pattern: &str) -> Self {
        if Self::narrow_for_event(event) {
            Self::classify_narrow(pattern)
        } else {
            Self::classify(pattern)
        }
    }
}

/// MCP 工具名模式（CC-H4）：`mcp__<server>__*`。
///
/// ★ 裸前缀永不命中：`"mcp__memory"` 是精确串（不含 `.*` 即无通配），
/// 与任何 `mcp__memory__<tool>` 都不等 —— 必须缀 `.*` 才成集。
pub fn mcp_tool_pattern(server: &str) -> String {
    format!("mcp__{server}__*")
}

/// 插件域工具名模式：`mcp__plugin_<plugin>_<server>__*`。
///
/// 裸 server 键对此类工具永不触发（名空间不同，判据见测试）。
pub fn mcp_plugin_tool_pattern(plugin: &str, server: &str) -> String {
    format!("mcp__plugin_{plugin}_{server}__*")
}

/// 用最小 glob 求值 MCP 模式。
///
/// ⚠️ 与上游正则一处**明示分歧**：本 glob 的 `.` 是字面点，不是"任意字符"。
/// 上游例 `mcp__.*__write.*` 在此求值为 false —— 调用方请写 `mcp__*__write*`。
/// （超集语义是猜测，不做；分歧如实记录在此。）
pub fn match_mcp_tool(pattern: &str, tool_name: &str) -> bool {
    glob_match(pattern, tool_name)
}

// ============================================================================
// `if` 权限规则过滤
// ============================================================================

/// `if` 规则：`ToolName(args-glob)`，如 `Bash(git *)`。
///
/// 上游语义：工具名必须精确命中（`Bash` 只拦 Bash），参数用 glob 判
/// （`*` 通配任意段）。无括号 ⇒ 纯工具名精确匹配。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IfRule {
    pub tool: String,
    pub args_glob: Option<String>,
}

impl IfRule {
    /// 解析 `if` 串。形状非法 ⇒ `None`（调用方 fail-closed）。
    ///
    /// CC-H5：`if` 只持**一条**规则 —— glob 含 `&&`/`||` 即 `None`
    ///（无组合语法；多条件拆 handler。字面 `a || b` 命令请走整串精确，
    /// 不要塞进 `if`）。
    pub fn parse(s: &str) -> Option<Self> {
        let t = s.trim();
        if t.is_empty() {
            return None;
        }
        match t.find('(') {
            None => Some(IfRule {
                tool: t.to_string(),
                args_glob: None,
            }),
            Some(i) => {
                let tool = t[..i].trim().to_string();
                let rest = &t[i + 1..];
                let glob = rest.strip_suffix(')')?.trim().to_string();
                if tool.is_empty() || glob.is_empty() {
                    return None;
                }
                if glob.contains("&&") || glob.contains("||") {
                    return None;
                }
                Some(IfRule {
                    tool,
                    args_glob: Some(glob),
                })
            }
        }
    }

    /// 判定（工具名精确＋参数 glob；Bash 走子命令形态表）。
    pub fn matches(&self, tool_name: &str, args: &str) -> bool {
        if self.tool != tool_name {
            return false;
        }
        match &self.args_glob {
            None => true,
            Some(g) => match_tool_args(&self.tool, g, args),
        }
    }
}

impl std::fmt::Display for IfRule {
    /// 回写形态 `Tool` 或 `Tool(glob)`（config save roundtrip 用；解析逆式见 `parse`）。
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match &self.args_glob {
            None => write!(f, "{}", self.tool),
            Some(g) => write!(f, "{}({g})", self.tool),
        }
    }
}

/// 参数求值：非 Bash 工具沿用整串 glob；Bash 走形态表（CC-H5 上游表逐行）。
fn match_tool_args(tool: &str, glob: &str, args: &str) -> bool {
    if tool != "Bash" {
        return glob_match(glob, args);
    }
    match split_shell(args) {
        // 不可判定 ⇒ 照跑：`if` 是尽力过滤，硬边界归权限系（上游表末行同律）。
        None => true,
        Some(units) => {
            if units.iter().any(|u| glob_match(glob, u)) {
                return true;
            }
            // 上游表末行：pattern 细于"命令名＋*"（如 `git push *`），
            // 且输入含 `$()`/反引号/`$VAR` ⇒ 照跑（无法静态判定）。
            // `rm *`（仅命令名＋通配）不算"细"，`echo $(date)` 仍判 false。
            finer_than_command(glob)
                && (args.contains("$(") || args.contains('`') || args.contains('$'))
        }
    }
}

/// pattern 是否细于"命令名＋*"（含两词以上，或第二词非裸 `*`）。
fn finer_than_command(glob: &str) -> bool {
    let words: Vec<&str> = glob.split_whitespace().collect();
    match words.as_slice() {
        [] => false,
        [_] => false,
        [_, star] => *star != "*",
        _ => true,
    }
}

/// shell 切分子命令（CC-H5 上游 Bash 表）。
///
/// - 首部 `VAR=value` 赋值逐段剥离；
/// - `&&`/`||`/`;`/`|`/`|&`/`&`/换行顶层切分（引号/`$()`/反引号内不切）；
/// - `$()`/反引号内容作为附加单元（单层，不递归）；
/// - 未闭合引号·反引号·括号，或 raw 切分出空段（首尾/连续操作符）⇒ `None`＝不可判定。
fn split_shell(args: &str) -> Option<Vec<String>> {
    let mut segs: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_single = false;
    let mut in_double = false;
    let mut backtick = false;
    let mut paren: usize = 0;
    let chars: Vec<char> = args.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if in_single {
            if c == '\'' {
                in_single = false;
            }
            cur.push(c);
            i += 1;
            continue;
        }
        if backtick {
            if c == '`' {
                backtick = false;
            }
            cur.push(c);
            i += 1;
            continue;
        }
        match c {
            '\'' => {
                in_single = true;
                cur.push(c);
            }
            '"' => {
                in_double = !in_double;
                cur.push(c);
            }
            '`' => {
                backtick = true;
                cur.push(c);
            }
            '$' if chars.get(i + 1) == Some(&'(') => {
                paren += 1;
                cur.push(c);
                cur.push('(');
                i += 1;
            }
            '(' if in_double || paren > 0 => {
                paren += 1;
                cur.push(c);
            }
            ')' => {
                if paren == 0 {
                    return None;
                }
                paren -= 1;
                cur.push(c);
            }
            '&' | ';' | '|' | '\n' if paren == 0 && !in_double => {
                // `&&`/`||`/`|&` 吞双字符，语义同一切分
                if (c == '&' || c == '|') && chars.get(i + 1) == Some(&c) {
                    i += 1;
                } else if c == '|' && chars.get(i + 1) == Some(&'&') {
                    i += 1;
                }
                segs.push(std::mem::take(&mut cur));
                // `&` 背景符单独不成段仍切分（保守：空段即不可判定，见下）
            }
            _ => cur.push(c),
        }
        i += 1;
    }
    if in_single || in_double || backtick || paren > 0 {
        return None;
    }
    segs.push(cur);
    // raw 空段 ⇒ 不可判定（首尾/连续操作符，如 `npm test &&`）
    if segs.iter().any(|s| s.trim().is_empty()) {
        return None;
    }
    let mut units: Vec<String> = Vec::new();
    for seg in &segs {
        let stripped = strip_leading_assignments(seg);
        if !stripped.is_empty() {
            units.push(stripped);
        }
        for inner in extract_subst(seg) {
            if !inner.is_empty() {
                units.push(inner);
            }
        }
    }
    Some(units)
}

/// 剥离首部 `VAR=value` 赋值（逐个，可多个）。
fn strip_leading_assignments(seg: &str) -> String {
    let mut rest = seg.trim_start();
    loop {
        let token_end = rest.find(char::is_whitespace).unwrap_or(rest.len());
        let (head, tail) = rest.split_at(token_end);
        match head.find('=') {
            Some(eq) if eq > 0 && head[..eq].chars().all(|c| c.is_alphanumeric() || c == '_') => {
                rest = tail.trim_start();
            }
            _ => break,
        }
    }
    rest.trim().to_string()
}

/// 提取顶层 `$()`/反引号内容（单层）。
fn extract_subst(seg: &str) -> Vec<String> {
    let mut out = Vec::new();
    let chars: Vec<char> = seg.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '$' && chars.get(i + 1) == Some(&'(') {
            let mut depth = 0;
            let mut j = i + 1;
            while j < chars.len() {
                if chars[j] == '(' {
                    depth += 1;
                } else if chars[j] == ')' {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                j += 1;
            }
            if depth == 0 && j < chars.len() {
                let inner: String = chars[i + 2..j].iter().collect();
                let inner = inner.trim().to_string();
                if !inner.is_empty() {
                    out.push(inner);
                }
                i = j + 1;
                continue;
            }
            break;
        }
        if chars[i] == '`' {
            let mut j = i + 1;
            while j < chars.len() && chars[j] != '`' {
                j += 1;
            }
            if j < chars.len() {
                let inner: String = chars[i + 1..j].iter().collect();
                let inner = inner.trim().to_string();
                if !inner.is_empty() {
                    out.push(inner);
                }
                i = j + 1;
                continue;
            }
            break;
        }
        i += 1;
    }
    out
}

/// 目录 glob 深律（CC-H5）：单段目录形 `X/**` 在 allow 侧（`widen=false`）
/// 仅匹配 cwd 下该目录；在 deny/ask 侧（`widen=true`）匹配任意深度的同名目录。
/// `**/X/**` 恒跨深；其他形状回落最小 glob（字面语义，见 `match_mcp_tool` 注记）。
pub fn dir_glob_matches(pattern: &str, path: &str, widen: bool) -> bool {
    let p = pattern.trim();
    if let Some(dir) = p.strip_suffix("/**") {
        if !dir.is_empty() && !dir.contains('/') && !dir.starts_with("**") && !dir.contains('*') {
            let segs: Vec<&str> = path.split('/').filter(|s| !s.is_empty()).collect();
            if widen {
                return segs.iter().any(|s| *s == dir);
            }
            return segs.first() == Some(&dir);
        }
    }
    glob_match(p, path)
}

/// 最小 glob：只支持 `*`（任意段，含空）＋字面。全 `*` 恒真。
///
/// ⚠️ 刻意不支持 `?`/`[...]` —— 上游 `if` 例全用 `*`，超集语义是猜测。
/// 公开以便调用方复用同一 glob 语义（判据一致性）。
///
/// 上游通配表同律（W3-B2b 补齐）：尾部 `" *"`（空格＋星，且是全文唯一通配）
/// 时，裸命令亦中 —— `"ls *"` 命中 `"ls"`。无此条时用户得写两条规则
/// （`"Exec(ntcode)"`＋`"Exec(ntcode *)"`）才盖得住裸调，必有人漏写。
pub fn glob_match(pattern: &str, text: &str) -> bool {
    if pattern == "*" {
        return true;
    }
    if pattern.matches('*').count() == 1 {
        if let Some(prefix) = pattern.strip_suffix(" *") {
            if prefix == text {
                return true;
            }
        }
    }
    // 切 `*` 为字面段，要求按序出现（首段锚头、尾段锚尾由空段语义自然给出）
    let mut rest = text;
    let mut parts = pattern.split('*').peekable();
    let first = parts.next().unwrap_or("");
    if !first.is_empty() {
        match rest.strip_prefix(first) {
            Some(r) => rest = r,
            None => return false,
        }
    }
    let mut last_pending = false;
    for p in parts {
        if p.is_empty() {
            last_pending = true;
            continue;
        }
        last_pending = false;
        match rest.find(p) {
            Some(i) => rest = &rest[i + p.len()..],
            None => return false,
        }
    }
    // 尾段非空且 pattern 不以 `*` 结尾 ⇒ 必须锚尾
    if !last_pending {
        return rest.is_empty();
    }
    true
}

// ============================================================================
// 裁决
// ============================================================================

/// hook 裁决。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HookDecision {
    /// 放行（显式批准）。
    Allow,
    /// 阻断（含原因，供模型侧展示）。
    Deny { reason: String },
    /// 沉默：exit 0 无输出 ⇒ **无裁决**，走正常流程。
    ///
    /// ★ 上游最硬的一条："staying silent doesn't approve it" ——
    /// 沉默既不是批准也不是拒绝，是"本钩子没意见"。
    Silent,
}

impl HookDecision {
    /// 是否阻断后续流程。
    pub fn blocks(&self) -> bool {
        matches!(self, HookDecision::Deny { .. })
    }
}

/// 同一 handler 多处定义去重（上游："runs once"）。
///
/// 保留首次出现顺序。**按 handler 标识去重**，不是按内容 ——
/// 两个不同 handler 即使行为相同也是两次运行。
pub fn dedup_handlers(ids: &[&str]) -> Vec<String> {
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for id in ids {
        if seen.insert(*id) {
            out.push((*id).to_string());
        }
    }
    out
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    // ── 事件 ───────────────────────────────────────────────────────────

    #[test]
    fn event_names_match_upstream_verbatim() {
        assert_eq!(HookEvent::PreToolUse.name(), "PreToolUse");
        assert_eq!(HookEvent::PostToolUseFailure.name(), "PostToolUseFailure");
        assert_eq!(HookEvent::PreCompact.name(), "PreCompact");
    }

    #[test]
    fn cadence_three_rhythms() {
        assert_eq!(HookEvent::SessionStart.cadence(), Cadence::PerSession);
        assert_eq!(HookEvent::SessionEnd.cadence(), Cadence::PerSession);
        assert_eq!(HookEvent::UserPromptSubmit.cadence(), Cadence::PerTurn);
        assert_eq!(HookEvent::Stop.cadence(), Cadence::PerTurn);
        assert_eq!(HookEvent::PreToolUse.cadence(), Cadence::PerToolCall);
        assert_eq!(HookEvent::PostToolUse.cadence(), Cadence::PerToolCall);
        assert_eq!(HookEvent::PreCompact.cadence(), Cadence::PerToolCall);
    }

    #[test]
    fn parse_unknown_fails_closed() {
        assert_eq!(HookEvent::parse("PreToolUse"), Some(HookEvent::PreToolUse));
        assert_eq!(HookEvent::parse("  Stop  "), Some(HookEvent::Stop));
        assert_eq!(HookEvent::parse("Nope"), None);
        assert_eq!(HookEvent::parse(""), None);
    }

    // ── 全集（CC-H2） ────────────────────────────────────────────────

    #[test]
    fn full_set_names_verbatim_and_parseable() {
        // 33 事件：名逐字＋parse 往返（抽查新集；全数断言见 event_count_is_33）
        for name in [
            "Setup",
            "UserPromptExpansion",
            "StopFailure",
            "PermissionRequest",
            "PermissionDenied",
            "PostToolBatch",
            "SubagentStart",
            "SubagentStop",
            "TaskCreated",
            "TaskCompleted",
            "Elicitation",
            "ElicitationResult",
            "PreModelSwitch",
            "PostModelSwitch",
            "MessageDisplay",
            "TeammateIdle",
            "InstructionsLoaded",
            "ConfigChange",
            "CwdChanged",
            "DirectoryAdded",
            "FileChanged",
            "WorktreeCreate",
            "WorktreeRemove",
        ] {
            let e = HookEvent::parse(name).expect("known event");
            assert_eq!(e.name(), name);
        }
    }

    #[test]
    fn event_count_is_33() {
        // ★ 全数断言：增删变体即红（"28" 是本模块初版数错，2026-10-15 审计校准为 33）
        let all = [
            HookEvent::SessionStart,
            HookEvent::SessionEnd,
            HookEvent::Setup,
            HookEvent::UserPromptSubmit,
            HookEvent::UserPromptExpansion,
            HookEvent::Stop,
            HookEvent::StopFailure,
            HookEvent::PreToolUse,
            HookEvent::PostToolUse,
            HookEvent::PostToolUseFailure,
            HookEvent::PermissionRequest,
            HookEvent::PermissionDenied,
            HookEvent::PostToolBatch,
            HookEvent::SubagentStart,
            HookEvent::SubagentStop,
            HookEvent::TaskCreated,
            HookEvent::TaskCompleted,
            HookEvent::Elicitation,
            HookEvent::ElicitationResult,
            HookEvent::PreCompact,
            HookEvent::PostCompact,
            HookEvent::PreModelSwitch,
            HookEvent::PostModelSwitch,
            HookEvent::MessageDisplay,
            HookEvent::Notification,
            HookEvent::TeammateIdle,
            HookEvent::InstructionsLoaded,
            HookEvent::ConfigChange,
            HookEvent::CwdChanged,
            HookEvent::DirectoryAdded,
            HookEvent::FileChanged,
            HookEvent::WorktreeCreate,
            HookEvent::WorktreeRemove,
        ];
        assert_eq!(all.len(), 33);
        // parse 往返全覆盖（无遗漏变体）
        for e in all {
            assert_eq!(HookEvent::parse(e.name()), Some(e));
        }
    }

    #[test]
    fn cadence_pins_for_new_events() {
        use Cadence as C;
        // 三节律内有明文的归位
        assert_eq!(HookEvent::StopFailure.cadence(), C::PerTurn);
        assert_eq!(HookEvent::Setup.cadence(), C::PerSession);
        assert_eq!(HookEvent::UserPromptExpansion.cadence(), C::PerTurn);
        assert_eq!(HookEvent::PermissionRequest.cadence(), C::PerToolCall);
        assert_eq!(HookEvent::PostToolBatch.cadence(), C::PerToolCall);
        assert_eq!(HookEvent::SubagentStart.cadence(), C::PerToolCall);
        assert_eq!(HookEvent::TaskCompleted.cadence(), C::PerToolCall);
        // 主循环之外的一律 Standalone（含原先误归 PerToolCall 的 Notification）
        for e in [
            HookEvent::Notification,
            HookEvent::MessageDisplay,
            HookEvent::CwdChanged,
            HookEvent::FileChanged,
            HookEvent::ConfigChange,
            HookEvent::PreModelSwitch,
            HookEvent::PostModelSwitch,
            HookEvent::TeammateIdle,
            HookEvent::WorktreeCreate,
            HookEvent::WorktreeRemove,
            HookEvent::InstructionsLoaded,
            HookEvent::DirectoryAdded,
        ] {
            assert_eq!(e.cadence(), C::Standalone, "{}", e.name());
        }
    }

    #[test]
    fn matcher_field_table() {
        assert_eq!(HookEvent::PreToolUse.matcher_field(), "tool_name");
        assert_eq!(HookEvent::PermissionDenied.matcher_field(), "tool_name");
        assert_eq!(HookEvent::SessionStart.matcher_field(), "start_kind");
        assert_eq!(HookEvent::StopFailure.matcher_field(), "error_type");
        assert_eq!(HookEvent::FileChanged.matcher_field(), "watch_list");
        assert_eq!(HookEvent::PreModelSwitch.matcher_field(), "to_model");
        // 无 matcher 支持：带了也忽略
        assert_eq!(HookEvent::CwdChanged.matcher_field(), "none");
        assert_eq!(HookEvent::Stop.matcher_field(), "none");
        assert_eq!(HookEvent::MessageDisplay.matcher_field(), "none");
    }

    // ── 窄集＋MCP（CC-H4） ────────────────────────────────────────────

    #[test]
    fn narrow_set_only_for_two_events() {
        assert!(Matcher::narrow_for_event(HookEvent::FileChanged));
        assert!(Matcher::narrow_for_event(HookEvent::StopFailure));
        assert!(!Matcher::narrow_for_event(HookEvent::PreToolUse));
        assert!(!Matcher::narrow_for_event(HookEvent::Notification));
    }

    #[test]
    fn comma_list_is_regex_under_narrow() {
        // ★ 同一串，事件不同走不同分支
        assert_eq!(
            Matcher::classify_for_event(HookEvent::PreToolUse, "Edit, Write"),
            Matcher::Exact(vec!["Edit".to_string(), "Write".to_string()])
        );
        assert!(matches!(
            Matcher::classify_for_event(HookEvent::FileChanged, "Edit, Write"),
            Matcher::Regex(_)
        ));
        // 含点的 watch 名同样进正则（窄集无点）
        assert!(matches!(
            Matcher::classify_for_event(HookEvent::FileChanged, ".envrc|.env"),
            Matcher::Regex(_)
        ));
        // 管道分隔在窄集内仍是列表
        assert_eq!(
            Matcher::classify_for_event(HookEvent::StopFailure, "rate_limit|overloaded"),
            Matcher::Exact(vec!["rate_limit".to_string(), "overloaded".to_string()])
        );
        // 无空格的逗号同样是正则（探针：窄集收 `,` 即此处见红）
        assert!(matches!(
            Matcher::classify_for_event(HookEvent::FileChanged, "Edit,Write"),
            Matcher::Regex(_)
        ));
    }

    #[test]
    fn bare_mcp_prefix_never_matches() {
        // ★ 精确串无通配：裸前缀与任何工具都不等
        assert!(!match_mcp_tool(
            "mcp__memory",
            "mcp__memory__create_entities"
        ));
        assert!(match_mcp_tool(
            &mcp_tool_pattern("memory"),
            "mcp__memory__create_entities"
        ));
        assert!(!match_mcp_tool(
            &mcp_tool_pattern("memory"),
            "mcp__filesystem__read_file"
        ));
        // 插件域：裸 server 键永不触发
        let scoped = mcp_plugin_tool_pattern("my-plugin", "db");
        assert_eq!(scoped, "mcp__plugin_my-plugin_db__*");
        assert!(match_mcp_tool(&scoped, "mcp__plugin_my-plugin_db__query"));
        assert!(!match_mcp_tool("mcp__db__*", "mcp__plugin_my-plugin_db__query"));
    }

    #[test]
    fn dot_is_literal_in_our_glob() {
        // ★ 与上游正则的明示分歧：`.` 是字面点
        assert!(
            !match_mcp_tool("mcp__.*__write.*", "mcp__fs__write_file"),
            "要是按正则写 pattern，在本 glob 下不中；请写 mcp__*__write*"
        );
        assert!(match_mcp_tool("mcp__*__write*", "mcp__fs__write_file"));
        assert!(!match_mcp_tool(
            "mcp__*__write*",
            "mcp__github__search_repositories"
        ));
    }

    // ── if 单规则＋Bash 形态（CC-H5） ──────────────────────────────────

    #[test]
    fn if_rejects_combinators() {
        // ★ `if` 只持一条规则：组合符直接拒（fail-closed）
        assert_eq!(IfRule::parse("Bash(a && b)"), None);
        assert_eq!(IfRule::parse("Bash(a || b)"), None);
        assert!(IfRule::parse("Bash(git *)").is_some(), "单条照常");
    }

    #[test]
    fn bash_leading_assignments_stripped() {
        // ★ 首部 VAR= 剥离后再判
        let r = IfRule::parse("Bash(git *)").expect("parse");
        assert!(r.matches("Bash", "FOO=bar git push"));
        assert!(r.matches("Bash", "A=1 B=2 git status"));
        assert!(!r.matches("Bash", "FOO=bar npm test"));
    }

    #[test]
    fn bash_compound_checked_per_subcommand() {
        // ★ `&&` 逐段：任一段中即中
        let r = IfRule::parse("Bash(git *)").expect("parse");
        assert!(r.matches("Bash", "npm test && git push"));
        assert!(!r.matches("Bash", "npm test && npm run build"));
        let r2 = IfRule::parse("Bash(npm *)").expect("parse");
        assert!(r2.matches("Bash", "cd /tmp && npm test"));
    }

    #[test]
    fn bash_substitution_contents_checked() {
        // ★ `$()`/反引号内的命令同样受查
        let r = IfRule::parse("Bash(rm *)").expect("parse");
        assert!(r.matches("Bash", "echo $(rm -rf /)"));
        assert!(!r.matches("Bash", "echo $(date)"), "无子命令命中即不中");
        let r2 = IfRule::parse("Bash(rm *)").expect("parse");
        assert!(r2.matches("Bash", "echo `rm -rf /tmp`"));
    }

    #[test]
    fn bash_unparsable_runs_anyway() {
        // ★ 不可判定 ⇒ 照跑（if 是尽力过滤，硬边界归权限系）
        let r = IfRule::parse("Bash(npm *)").expect("parse");
        assert!(r.matches("Bash", "npm test &&"), "尾悬操作符");
        // pattern 细于"命令名＋*"（git push * 两词）＋输入含 $() ⇒ 照跑
        let fine = IfRule::parse("Bash(git push *)").expect("parse");
        assert!(fine.matches("Bash", "echo $(date)"));
        // 反例：`rm *` 仅命令名＋通配，不算"细" ⇒ 同输入判 false
        let coarse = IfRule::parse("Bash(rm *)").expect("parse");
        assert!(!coarse.matches("Bash", "echo $(date)"));
    }

    #[test]
    fn non_bash_keeps_whole_string_glob() {
        // 非 Bash 工具沿用旧语义（整串 glob，不切子命令）
        let r = IfRule::parse("Edit(*.ts)").expect("parse");
        assert!(r.matches("Edit", "src/a.ts"));
        assert!(!r.matches("Edit", "src/a.js"));
    }

    #[test]
    fn dir_depth_allow_vs_deny() {
        // ★ 同一形，allow 仅 cwd，deny/ask 跨深
        assert!(dir_glob_matches("src/**", "src/app.ts", false));
        assert!(!dir_glob_matches("src/**", "vendor/pkg/src/lib.js", false));
        assert!(dir_glob_matches("src/**", "vendor/pkg/src/lib.js", true));
        assert!(dir_glob_matches("src/**", "src/app.ts", true));
        // `**/` 恒跨深（两侧一致）
        assert!(dir_glob_matches("**/src/**", "vendor/pkg/src/lib.js", false));
        // 非目录形回落本 crate 最小 glob：`*` 跨 `/`（与 gitignore 单段语义不同，如实注记）
        assert!(dir_glob_matches("*.env", ".env", false));
        assert!(dir_glob_matches("*.env", "sub/.env", false));
    }

    // ── matcher 三分支 ─────────────────────────────────────────────────

    #[test]
    fn match_all_branch() {
        assert_eq!(Matcher::classify("*"), Matcher::MatchAll);
        assert_eq!(Matcher::classify(""), Matcher::MatchAll);
        assert_eq!(Matcher::classify("   "), Matcher::MatchAll);
    }

    #[test]
    fn exact_branch_with_alternatives() {
        assert_eq!(
            Matcher::classify("Bash"),
            Matcher::Exact(vec!["Bash".to_string()])
        );
        assert_eq!(
            Matcher::classify("Edit|Write"),
            Matcher::Exact(vec!["Edit".to_string(), "Write".to_string()])
        );
        assert_eq!(
            Matcher::classify("Edit, Write"),
            Matcher::Exact(vec!["Edit".to_string(), "Write".to_string()])
        );
        // 连字符/下划线仍在精确集内
        assert!(matches!(
            Matcher::classify("code-reviewer"),
            Matcher::Exact(_)
        ));
    }

    #[test]
    fn regex_branch_on_other_chars() {
        // `^` `.` `(` 触发正则分支
        assert!(matches!(
            Matcher::classify("^Notebook"),
            Matcher::Regex(_)
        ));
        assert!(matches!(
            Matcher::classify("mcp__memory__.*"),
            Matcher::Regex(_)
        ));
    }

    #[test]
    fn exact_evaluates_match_all_true() {
        assert_eq!(Matcher::MatchAll.matches_exact("Anything"), Some(true));
        let m = Matcher::classify("Edit|Write");
        assert_eq!(m.matches_exact("Edit"), Some(true));
        assert_eq!(m.matches_exact("Write"), Some(true));
        assert_eq!(m.matches_exact("Bash"), Some(false));
        // 精确分支不做子串匹配（Edit.* 会进正则分支，此处只保精确语义）
        assert_eq!(m.matches_exact("NotebookEdit"), Some(false));
    }

    #[test]
    fn regex_defers_evaluation() {
        // 正则分支本模块不求值 —— 返回 None = "不归我判"，调用方接管
        assert_eq!(
            Matcher::classify("mcp__.*").matches_exact("mcp__x"),
            None
        );
    }

    // ── if 规则 ────────────────────────────────────────────────────────

    #[test]
    fn if_rule_bash_git() {
        // 上游正例：Bash(git *) 拦 git 子命令
        let r = IfRule::parse("Bash(git *)").expect("parse");
        assert!(r.matches("Bash", "git push"));
        assert!(r.matches("Bash", "git status"));
        assert!(!r.matches("Bash", "npm test"));
        assert!(!r.matches("Edit", "git push"), "工具名必须精确");
    }

    #[test]
    fn if_rule_bare_tool() {
        let r = IfRule::parse("Bash").expect("parse");
        assert_eq!(r.args_glob, None);
        assert!(r.matches("Bash", "anything at all"));
        assert!(!r.matches("Edit", "x"));
    }

    #[test]
    fn if_rule_malformed_fails_closed() {
        assert_eq!(IfRule::parse(""), None);
        assert_eq!(IfRule::parse("Bash("), None, "缺右括号");
        assert_eq!(IfRule::parse("Bash()"), None, "空 glob");
        assert_eq!(IfRule::parse("(git *)"), None, "空工具名");
    }

    #[test]
    fn glob_star_only() {
        assert!(glob_match("*", ""));
        assert!(glob_match("*", "anything here"));
        assert!(glob_match("rm *", "rm -rf /"));
        assert!(!glob_match("rm *", "echo hi"));
        assert!(glob_match("*.ts", "a.ts"));
        assert!(!glob_match("*.ts", "a.js"));
        // 无通配 = 精确
        assert!(glob_match("git", "git"));
        assert!(!glob_match("git", "gitx"));
        // 尾部" *"（唯一通配）命中裸命令（上游通配表同律，W3-B2b）
        assert!(glob_match("ls *", "ls"));
        assert!(glob_match("git *", "git"));
        // 多通配不享此律
        assert!(!glob_match("* --help *", "npm --help"));
    }

    // ── 裁决 ───────────────────────────────────────────────────────────

    #[test]
    fn silent_is_neither_allow_nor_deny() {
        // ★ 上游最硬的一条：沉默 ≠ 批准
        let s = HookDecision::Silent;
        assert!(!s.blocks());
        assert_ne!(s, HookDecision::Allow);
    }

    #[test]
    fn deny_blocks_with_reason() {
        let d = HookDecision::Deny {
            reason: "rm -rf blocked".to_string(),
        };
        assert!(d.blocks());
    }

    #[test]
    fn dedup_keeps_first_order() {
        assert_eq!(
            dedup_handlers(&["a", "b", "a", "c", "b"]),
            vec!["a".to_string(), "b".to_string(), "c".to_string()]
        );
        assert!(dedup_handlers(&[]).is_empty());
    }
}

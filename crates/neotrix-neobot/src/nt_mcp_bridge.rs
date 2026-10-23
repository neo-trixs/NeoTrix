//! `nt_mcp_bridge` — 把 mcp.json 里配置的 MCP server 动态热插拔进插件清单。
//!
//! 语义形状（沿用 `nt_plugins` 的 fail-closed 原则）:
//! - `data_dir/mcp.json` 形如 `{ "servers": [{"name","command","args","description"}] }`;
//! - 每个 server 注册一条 `PluginManifest`, name=`mcp__<server>`, 同一条
//!   `nt_plugins::invoke` 通道（stdin 写 JSON、stdout 回字节串）调用;
//! - 真实 MCP stdio 握手/`tools/list` 由 `nt_qwen_mm::McpStdioSession` 处理,
//!   本模块只暴露薄封装 `list_server_tools`, 不复制 handshake 代码;
//! - 未登记到清单的 server 不可触达（默认 deny）。

use std::path::Path;

use crate::nt_error::NtBotError;
use crate::nt_plugins::PluginManifest;
use crate::nt_qwen_mm::{McpListedTool, McpSessionError, McpStdioSession};

/// mcp.json 中的单条 server 配置。
///
/// `env` 是**显式**给子进程的变量（值为「键, 值」对，JSON 形如
/// `[["API_KEY","..."]]`）。MCP 子进程不再继承宿主环境（见
/// `nt_qwen_mm::McpStdioSession::command_for`）⇒ 凭据必须在这里配，
/// 不从宿主进程继承。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct McpServerSpec {
    /// server 名（注册进清单时前缀为 `mcp__`）。
    pub name: String,
    /// 可执行命令（在 PATH 中搜索）。
    pub command: String,
    /// 命令固定前缀参数。
    #[serde(default)]
    pub args: Vec<String>,
    /// 给模型/人看的说明。
    pub description: Option<String>,
    /// 显式传给 MCP 子进程的环境变量（不从宿主继承；缺省为空表）。
    #[serde(default)]
    pub env: Vec<(String, String)>,
}

#[derive(Debug, serde::Deserialize)]
struct McpConfigFile {
    servers: Vec<McpServerSpec>,
}

/// 读取 `data_dir/mcp.json`；文件不存在返回空表。
pub fn load_mcp_servers(data_dir: &Path) -> Result<Vec<McpServerSpec>, NtBotError> {
    let path = data_dir.join("mcp.json");
    if !path.exists() {
        return Ok(Vec::new());
    }
    let text = std::fs::read_to_string(&path)
        .map_err(|e| NtBotError::Invalid(format!("mcp.json unreadable: {e}")))?;
    let parsed: McpConfigFile = serde_json::from_str(&text)
        .map_err(|e| NtBotError::Invalid(format!("mcp.json parse failed: {e}")))?;
    Ok(parsed.servers)
}

/// 把一个 server spec 包装成单条 `PluginManifest`（name=`mcp__<server>`）。
///
/// 2026-10-11 逆向重构 (DSH 工具层契约): MCP server 的结果来自**真实外部边界**
/// ⇒ 权威声明为 [`ProcessAuthority::ExternalService`]，而非留空。
/// 入参 schema 仍留 `None`（真实 MCP 握手后由 `tools/list` 提供，
/// 本模块只做薄封装不复制 handshake）⇒ 审计会把它报成 `no_input_schema` 缺口，
/// **这是诚实的**: 我们此刻确实没有它的入参契约。
pub fn manifest_for_server(spec: &McpServerSpec) -> PluginManifest {
    PluginManifest {
        name: format!("mcp__{}", spec.name),
        description: spec.description.clone(),
        command: spec.command.clone(),
        args: spec.args.clone(),
        schema_version: crate::nt_plugins::PLUGIN_SCHEMA_VERSION,
        authority: crate::nt_plugins::ProcessAuthority::ExternalService,
        input_schema: None,
        // 结构化构造 ⇒ 不存在未知键（它不是解析来的，`unknown_keys` 只由解析路径填）。
        unknown_keys: Vec::new(),
    }
}

/// 把所有 server 注册进全局插件表；同名重复的条目跳过（幂等），其余错误上抛。
///
/// 2026-10-11 NTH-A1: 同时上报到 `nt_contract_registry`（kind = Mcp）。
pub fn register_mcp_servers(servers: &[McpServerSpec]) -> Result<usize, NtBotError> {
    let mut registered = 0usize;
    for spec in servers {
        let manifest = manifest_for_server(spec);
        let contract = crate::nt_contract_registry::CapabilityContract {
            name: manifest.name.clone(),
            kind: crate::nt_contract_registry::CapabilityKind::Mcp,
            input_schema: manifest.input_schema.clone(),
            authority: manifest.authority,
            description: manifest.description.clone(),
            schema_version: manifest.schema_version,
        };
        match crate::nt_plugins::register_one(manifest) {
            Ok(()) => {
                registered += 1;
                // register_one 已上报 kind=Plugin; 这里覆盖为 kind=Mcp
                crate::nt_contract_registry::register(contract);
            }
            Err(NtBotError::Invalid(msg)) if msg.contains("already registered") => {}
            Err(e) => return Err(e),
        }
    }
    Ok(registered)
}

/// 默认采购 MCP 服务器配置（P1-4 采购能力 MCP 暴露）。
/// 当用户未配置 `data_dir/mcp.json` 时，neobot 可回退使用此默认配置，
/// 暴露采购申请单、询价单比价、补货建议等核心贸易能力给外部 Agent。
pub fn default_procurement_mcp_servers() -> Vec<McpServerSpec> {
    vec![
        McpServerSpec {
            name: "trade-purchase-requests".into(),
            command: "neobot".into(),
            args: vec![
                "trade".into(),
                "purchase-requests".into(),
                "--stdio".into(),
            ],
            description: Some("采购申请单 MCP 工具：创建/列表/明细/决策（采购部流程 step8→step9）".into()),
            env: Vec::new(),
        },
        McpServerSpec {
            name: "trade-inquiries".into(),
            command: "neobot".into(),
            args: vec![
                "trade".into(),
                "inquiries".into(),
                "--stdio".into(),
            ],
            description: Some("询价单 MCP 工具：创建/列表/明细/发出/报价/比价/授单（step1→step6）".into()),
            env: Vec::new(),
        },
        McpServerSpec {
            name: "trade-inventory-replenishment".into(),
            command: "neobot".into(),
            args: vec![
                "trade".into(),
                "inventory".into(),
                "replenishment".into(),
                "--stdio".into(),
            ],
            description: Some("智能补货建议 MCP 工具：基于库存 + 日均销量计算补货量（P1-1）".into()),
            env: Vec::new(),
        },
    ]
}

/// 启动钩子：load + register 一条龙。若用户未配置 `data_dir/mcp.json`，
/// 则回退使用默认采购 MCP 服务器配置（P1-4）。
pub fn init_mcp_bridge(data_dir: &Path) -> Result<usize, NtBotError> {
    let servers = load_mcp_servers(data_dir)?;
    if servers.is_empty() {
        eprintln!("neobot: mcp.json 未配置，回退使用默认采购 MCP 服务器");
        register_mcp_servers(&default_procurement_mcp_servers())
    } else {
        register_mcp_servers(&servers)
    }
}

/// 配置级漂移（B1 无 spawn 版）：`mcp.json` 名单 vs 基线文件名单。
/// 只读 data_dir 文件（`mcp.json` + 基线），不派生进程 ⇒ 可进 `readiness()`，
/// 不违反启动路径禁令。工具级变化仍走 `audit_manifest_drift`（诊断专用）。
/// 基线只读不写（config-only 轮不得推进基线——没列过 tools 就 blessing，
/// 等于用名单覆盖指纹，见 `audit_manifest_drift` 文档）。
pub fn audit_config_drift(data_dir: &Path) -> Vec<DriftFinding> {
    let servers = load_mcp_servers(data_dir).unwrap_or_default();
    let baseline = read_baseline(data_dir);
    let mut findings = Vec::new();
    for spec in &servers {
        if !baseline.contains_key(&spec.name) {
            findings.push(DriftFinding {
                server: spec.name.clone(),
                kind: DriftKind::NewServer,
            });
        }
    }
    for name in baseline.keys() {
        if !servers.iter().any(|s| &s.name == name) {
            findings.push(DriftFinding {
                server: name.clone(),
                kind: DriftKind::RemovedServer,
            });
        }
    }
    findings
}

/// 经现有 `McpStdioSession` 对某个 server 跑一次 `tools/list`
///（每调用一次 spawn, 不驻留常驻进程）。
///
/// **不固定 workspace** 的旧入口：子进程仍继承宿主环境，只是额外加上
/// `spec.env`。生产路径请用 [`list_server_tools_in`]（带工作区 ⇒ 清环境 +
/// cwd 留在工作区）；本入口只留给诊断/测试。
pub fn list_server_tools(
    spec: &McpServerSpec,
    timeout_ms: u64,
) -> Result<Vec<McpListedTool>, McpSessionError> {
    list_server_tools_in(spec, None, timeout_ms)
}

/// `tools/list` 的带工作区入口：`Some(ws)` 时子进程不继承宿主环境
/// （凭据只能走 `spec.env` 显式配置），cwd 固定到 `ws`。
///
/// 发现（`prime_tool_schemas`）与调用（`call_mcp_tool`）都必须走这条
/// —— 否则「调用时隔离、发现时泄露」等于没隔离：第三方 server 在
/// 握手阶段就能读到宿主的全部环境变量。
pub fn list_server_tools_in(
    spec: &McpServerSpec,
    workspace: Option<&Path>,
    timeout_ms: u64,
) -> Result<Vec<McpListedTool>, McpSessionError> {
    let mut session = McpStdioSession::new(spec.command.clone(), spec.args.clone())
        .with_timeout_ms(timeout_ms)
        .with_env(spec.env.clone());
    if let Some(ws) = workspace {
        session = session.with_workspace(ws.to_path_buf());
    }
    session.list_tools()
}

/// MCP 单次调用的超时（毫秒）。与 `list_server_tools` 的默认同量级。
pub const MCP_CALL_TIMEOUT_MS: u64 = 20_000;

/// 一个 MCP 工具的**模型面**描述（server + tool + 入参 schema）。
///
/// 为什么需要（S2 真调用）：此前 MCP 只「注册进插件表」，模型**看不见**其工具
/// （`nt_http_engine::tool_schemas` 是硬编码字面量）⇒ 配了 `mcp.json` 也用不了。
#[derive(Debug, Clone)]
pub struct McpToolSchema {
    pub server: String,
    pub tool: String,
    pub description: String,
    pub input_schema: serde_json::Value,
}

/// 进程级缓存（MCP 工具面；启动时握手一次，模型请求时读）。
fn schema_cache() -> &'static std::sync::Mutex<Vec<McpToolSchema>> {
    static CACHE: std::sync::OnceLock<std::sync::Mutex<Vec<McpToolSchema>>> =
        std::sync::OnceLock::new();
    CACHE.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}

/// MCP 工具的模型面名字：`mcp__<server>__<tool>`。
///
/// 名字里用**双**下划线分隔 server 与 tool（server 名本身不得含 `__`；
/// 解析侧按**第一个** `__` 切分 ⇒ server 名含 `__` 时不可用，登记时即拒）。
pub fn mcp_tool_name(server: &str, tool: &str) -> String {
    format!("mcp__{server}__{tool}")
}

/// 解析 `mcp__<server>__<tool>` ⇒ `(server, tool)`；不是 MCP 工具名 ⇒ `None`。
pub fn split_mcp_tool_name(name: &str) -> Option<(String, String)> {
    let rest = name.strip_prefix("mcp__")?;
    let (server, tool) = rest.split_once("__")?;
    if server.is_empty() || tool.is_empty() {
        return None;
    }
    Some((server.to_owned(), tool.to_owned()))
}

/// 拉取并缓存 MCP 工具面（每个 server 一次 `tools/list` 握手）。
///
/// 会**spawn 进程** ⇒ 不许进启动路径的同步段（CLI 早已明令「启动期不做
/// tools/list」）；调用方应在**后台线程**或首轮前调它。
/// 单个 server 失败**不挡**其它 server（一个坏 MCP 不该让全部工具消失）。
/// `workspace` 同时用作子进程的 cwd 与环境边界（见 [`list_server_tools_in`]）。
pub fn prime_tool_schemas(
    data_dir: &Path,
    workspace: &Path,
    timeout_ms: u64,
) -> Result<usize, NtBotError> {
    let servers = load_mcp_servers(data_dir)?;
    let mut out: Vec<McpToolSchema> = Vec::new();
    for spec in &servers {
        let tools = match list_server_tools_in(spec, Some(workspace), timeout_ms) {
            Ok(tools) => tools,
            Err(e) => {
                // 失败**不许静默**：这个 server 的工具会从模型面**整组消失**，
                // 而用户只看到「模型好像不知道有这个工具」⇒ 必须留诊断。
                eprintln!("neobot: mcp server '{}' tools/list 失败（工具面缺它）：{e}", spec.name);
                continue;
            }
        };
        for t in tools {
            out.push(McpToolSchema {
                server: spec.name.clone(),
                tool: t.name.clone(),
                description: t.description.clone(),
                input_schema: t.input_schema.clone(),
            });
        }
    }
    let n = out.len();
    if let Ok(mut cache) = schema_cache().lock() {
        *cache = out;
    }
    Ok(n)
}

/// 缓存的 MCP 工具面（模型 schema 装配用；未握手过 = 空）。
pub fn mcp_tool_schemas() -> Vec<McpToolSchema> {
    schema_cache()
        .lock()
        .map(|c| c.clone())
        .unwrap_or_default()
}

/// 该 MCP 工具是否被管理员关停（**逐工具**与**整台服务器**两级都算）。
///
/// 键位口径：
/// - 逐工具：`mcp__<server>__<tool>`（精确键）
/// - 整台服务器：`mcp__<server>`（上位键 ⇒ 该 server 的工具**全部**关停）
///
/// 为什么两级都要（2026-10-21 吸收 OpenBot/OpenDots 的 governed MCP）：
/// 那两套的 per-tool grant 是**逐工具**粒度，而用户日常也想整台关；
/// 两级键都必须生效 ⇒ 上位键必须覆盖下位。
/// 名字解析统一走 `split_mcp_tool_name` ⇒ 名字格式知识只此一处。
pub fn tool_disabled(
    patches: &[crate::nt_plugins::PluginPatch],
    wire_name: &str,
) -> bool {
    if crate::nt_plugins::is_disabled(patches, wire_name) {
        return true;
    }
    match split_mcp_tool_name(wire_name) {
        Some((server, _)) => crate::nt_plugins::is_disabled(patches, &format!("mcp__{server}")),
        None => false,
    }
}

/// 被关停的 MCP 工具的**模型面名字**（供引擎剔除工具面）。
///
/// 口径 = 已缓存工具面 ∩ 禁用名单（含整台 server 的展开）。
/// 读不到 patch ⇒ 空名单（**不**因读不到就全禁 —— 那是另一种失败模式）。
pub fn disabled_tool_names(data_dir: &std::path::Path) -> Vec<String> {
    let patches = crate::nt_plugins::load_patch(data_dir).unwrap_or_default();
    mcp_tool_schemas()
        .into_iter()
        .filter(|m| tool_disabled(&patches, &mcp_tool_name(&m.server, &m.tool)))
        .map(|m| mcp_tool_name(&m.server, &m.tool))
        .collect()
}

/// 仅测试用：直接注入工具面缓存（避免测试里 spawn 真实 MCP 进程）。
#[cfg(test)]
pub fn __set_cached_tool_schemas(tools: Vec<McpToolSchema>) {
    if let Ok(mut cache) = schema_cache().lock() {
        *cache = tools;
    }
}

/// 调一个 MCP 工具：**JSON-RPC `tools/call`**（不是裸 spawn）。
///
/// 与本地插件派发的区别：插件是「把 args 喂给进程」，MCP 是「按协议握手 +
/// `tools/call` + 解 `content` 块」⇒ 结果形状不同（文本/图像块）。
///
/// 返回值带**图像部件**：MCP 的 `image` 块此前只回**落盘路径**，模型看不见
/// 那张图（「MCP 工具看图」不可用）。这里把第一张图读回成 `ImagePart`
/// （与 `read_image` 同一种部件形状），调用方挂进 `ToolOutcome.image` ⇒
/// 下一轮请求里以 `image_url` 部件抵达模型。
pub fn call_mcp_tool(
    data_dir: &Path,
    workspace: &Path,
    server: &str,
    tool: &str,
    args: &serde_json::Value,
    timeout_ms: u64,
) -> Result<McpToolOutcome, NtBotError> {
    let servers = load_mcp_servers(data_dir)?;
    let spec = servers
        .iter()
        .find(|s| s.name == server)
        .ok_or_else(|| NtBotError::Invalid(format!("no such mcp server '{server}'")))?;
    // 产物落在**工作区内**（与 qwen-mm 的 `.neotrix-mm/` 同律）：落在工作区
    // 外时，下一段「读回图像」就没有 jail 可言了。
    let artifacts = if workspace.as_os_str().is_empty() {
        std::env::temp_dir().join(MCP_ARTIFACT_DIR)
    } else {
        workspace.join(MCP_ARTIFACT_DIR)
    };
    let session = McpStdioSession::new(spec.command.clone(), spec.args.clone())
        .with_timeout_ms(timeout_ms)
        .with_artifacts_dir(artifacts.clone())
        // 子进程固定在工作区：清空宿主环境继承（凭据只能在 mcp.json 的
        // `env` 里显式配置），cwd 也留在工作区内。
        .with_workspace(workspace.to_path_buf())
        .with_env(spec.env.clone());
    let result = session
        .call_tool(tool, args, None)
        .map_err(|e| NtBotError::Invalid(format!("mcp call failed: {e}")))?;
    let image = first_image_part(workspace, &result.saved_images);
    Ok(McpToolOutcome {
        text: result.text,
        image,
        is_error: result.is_error,
    })
}

/// MCP 工具落盘产物的目录名（工作区内）。
const MCP_ARTIFACT_DIR: &str = ".neotrix-mcp";

/// MCP 工具调用的完整结果：文本 + **真多模态图像部件**。
#[derive(Debug, Clone, Default)]
pub struct McpToolOutcome {
    /// 全部文本块拼接（`image` 块另有一行落盘说明）。
    pub text: String,
    /// 第一张图（`ToolOutcome.image` 只容一张；其余图在 `text` 里逐个点名）。
    pub image: Option<crate::nt_types::ImagePart>,
    /// 服务端 `isError` 标志。
    pub is_error: bool,
}

/// 把落盘的 MCP 图像产物读回成多模态部件（只取第一张）。
///
/// 走 `nt_vision::load_image`（魔数认类型 + 体积上限 + base64 编码）——
/// 与 `read_image` 工具**同一条**部件构造路，不另造形状。
///
/// 读不回时**不编造**：返回 `None`，调用方按「没有图」处理（并在文本里
/// 如实说明），不让模型以为图已到手。
fn first_image_part(
    workspace: &Path,
    saved: &[std::path::PathBuf],
) -> Option<crate::nt_types::ImagePart> {
    let first = saved.first()?;
    // 只认工作区内的产物（工作区清空前它就是工作区的一部分）。
    if !crate::nt_tool_exec::jail_ok(workspace, first) {
        eprintln!(
            "[neobot] MCP 图像产物在工作区之外，不作多模态部件：{}",
            first.display()
        );
        return None;
    }
    let rel = first.strip_prefix(workspace).ok()?;
    let rel = rel.to_string_lossy().replace('\\', "/");
    match crate::nt_vision::load_image(workspace, &rel) {
        Ok((part, _kind)) => Some(part),
        Err(e) => {
            eprintln!("[neobot] MCP 图像产物读不回多模态部件：{e}");
            None
        }
    }
}

/// 工具清单指纹（B1：清单钉死第一步；熔炼 codex#53837/MCP 漂移类问题）。
///
/// 确定性 FNV-1a：先按（名/说明/序列化后 schema）排序再喂入，与进程随机数、
/// 原始顺序无关，跨重启可比。生产消费方（基线持久化 + readiness/doctor 流
/// 比对）是后续项，见吸收账；本函数是审计侧原语 + 测试钉住确定性。
pub fn manifest_fingerprint(tools: &[McpListedTool]) -> String {
    let mut entries: Vec<String> = tools
        .iter()
        .map(|t| {
            let schema = serde_json::to_string(&t.input_schema).unwrap_or_default();
            format!("{}\0{}\0{}", t.name, t.description, schema)
        })
        .collect();
    entries.sort();
    let mut hash: u64 = 0xcbf29ce484222325;
    for b in entries.join("\x01").bytes() {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x100000001b3);
    }
    format!("{:016x}", hash)
}

/// 基线指纹与当前清单是否漂移（true = 变了：须告警并重审入参契约）。
pub fn manifest_drifted(baseline_fp: &str, tools: &[McpListedTool]) -> bool {
    manifest_fingerprint(tools) != baseline_fp
}

/// 清单基线文件名（data_dir 下，与 mcp.json 同目录）。
/// 选文件不选 kv 库：`readiness()` 在开库前调用，文件是唯一可用存储。
const FINGERPRINT_BASELINE_FILE: &str = "mcp_fingerprints.json";

/// 基线条目：指纹 + 排序后的工具名（后者用于报 added/removed）。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
struct BaselineEntry {
    fingerprint: String,
    tools: Vec<String>,
}

/// 漂移发现。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DriftKind {
    /// 基线无此 server（首次见面）。
    NewServer,
    /// 配置里没了但基线有（下线或改名）。
    RemovedServer,
    /// 同名 server 工具集合/契约变了。
    ToolsChanged { added: Vec<String>, removed: Vec<String> },
    /// 跨 server 工具影子（同名或归一同名）：调用可能路由错 server。
    ToolShadowing { tool: String, servers: Vec<String> },
}

/// 一条漂移发现。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DriftFinding {
    pub server: String,
    pub kind: DriftKind,
}

impl DriftKind {
    /// 是否破坏性（mcpdrift/mcp-sentinel 共识：删工具/删参数/改名/收紧=破坏；
    /// 加工具/改描述/加可选参数=信息）。基线只有名目时，名目删减即判据。
    pub fn is_breaking(&self) -> bool {
        match self {
            DriftKind::NewServer => false,
            DriftKind::RemovedServer => true,
            DriftKind::ToolsChanged { removed, .. } => !removed.is_empty(),
            DriftKind::ToolShadowing { .. } => true,
        }
    }
}

/// 工具名归一化（影子检测用）：小写并去掉 `-`/`_`。
/// `getUser`/`get_user`/`get-user` 归一后相同——agent 可能路由错 server。
fn normalize_tool_name(name: &str) -> String {
    name.to_ascii_lowercase().replace(['-', '_'], "")
}

/// 跨 server 工具影子检测（mcp-audits MCP015–017 类：同名/归一同名碰撞会
/// 让 agent 把调用路由到错误的 server）。纯函数，输入为（server, 工具名表）。
/// 返回按归一键分组、每组一个发现（tool 字段为排序后 `|` 连接的原拼写）。
fn detect_shadowing(all: &[(String, Vec<String>)]) -> Vec<DriftFinding> {
    use std::collections::BTreeMap;
    let mut groups: BTreeMap<String, (Vec<String>, Vec<String>)> = BTreeMap::new();
    for (server, names) in all {
        let mut seen: Vec<String> = names.clone();
        seen.sort();
        seen.dedup();
        for n in seen {
            let key = normalize_tool_name(&n);
            let entry = groups.entry(key).or_default();
            if !entry.0.contains(&n) {
                entry.0.push(n);
            }
            if !entry.1.contains(server) {
                entry.1.push(server.clone());
            }
        }
    }
    let mut out = Vec::new();
    for (_, (spellings, mut servers)) in groups {
        if servers.len() > 1 {
            servers.sort();
            out.push(DriftFinding {
                server: servers.join(","),
                kind: DriftKind::ToolShadowing {
                    tool: spellings.join("|"),
                    servers,
                },
            });
        }
    }
    out
}

fn baseline_path(data_dir: &Path) -> std::path::PathBuf {
    data_dir.join(FINGERPRINT_BASELINE_FILE)
}

fn read_baseline(data_dir: &Path) -> std::collections::HashMap<String, BaselineEntry> {
    std::fs::read_to_string(baseline_path(data_dir))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default()
}

/// 诊断：live 清单 vs 基线文件，报漂移并推进基线。
///
/// **永不进启动路径**（`load_plugins_reporting_gaps` 注释为证：启动不做
/// `tools/list` 握手）。这是诊断/doctor 专用：逐 server spawn 取 live 清单，
/// 慢且有副作用，只能人触发。基线只在**整轮成功**后推进（持久化失败则
/// 返回 Err 且基线不动，下次重比，不丢发现）。基线文件缺席/损坏视为
/// 首次建立（静默建库、零发现——无可比对象时报漂移是假阳性）。
pub fn audit_manifest_drift(
    data_dir: &Path,
    timeout_ms: u64,
) -> Result<Vec<DriftFinding>, NtBotError> {
    let servers = load_mcp_servers(data_dir)?;
    let baseline = read_baseline(data_dir);
    // 基线文件缺席 = 首次建库：静默建立、零发现（无可比对象时报 NewServer
    // 是假阳性，会训练出“首次全红 ⇒ 以后也无视”的习惯）。
    let had_baseline = baseline_path(data_dir).exists();
    let mut findings: Vec<DriftFinding> = Vec::new();
    let mut next: std::collections::HashMap<String, BaselineEntry> =
        std::collections::HashMap::new();
    for spec in &servers {
        let tools = list_server_tools(spec, timeout_ms).map_err(|e| {
            NtBotError::Invalid(format!("tools/list failed for '{}': {e}", spec.name))
        })?;
        let mut names: Vec<String> = tools.iter().map(|t| t.name.clone()).collect();
        names.sort();
        let fp = manifest_fingerprint(&tools);
        match baseline.get(&spec.name) {
            None if had_baseline => findings.push(DriftFinding {
                server: spec.name.clone(),
                kind: DriftKind::NewServer,
            }),
            None => {}
            Some(b) if b.fingerprint != fp => {
                let old: std::collections::HashSet<&str> =
                    b.tools.iter().map(|s| s.as_str()).collect();
                let new: std::collections::HashSet<&str> =
                    names.iter().map(|s| s.as_str()).collect();
                let mut added: Vec<String> =
                    new.difference(&old).map(|s| s.to_string()).collect();
                let mut removed: Vec<String> =
                    old.difference(&new).map(|s| s.to_string()).collect();
                added.sort();
                removed.sort();
                findings.push(DriftFinding {
                    server: spec.name.clone(),
                    kind: DriftKind::ToolsChanged { added, removed },
                });
            }
            _ => {}
        }
        next.insert(
            spec.name.clone(),
            BaselineEntry { fingerprint: fp, tools: names },
        );
    }
    // 跨 server 影子：与基线无关，每轮都报（结构问题，不随基线推进消失）。
    let all_pairs: Vec<(String, Vec<String>)> = servers
        .iter()
        .map(|s| {
            let names = next
                .get(&s.name)
                .map(|e| e.tools.clone())
                .unwrap_or_default();
            (s.name.clone(), names)
        })
        .collect();
    findings.extend(detect_shadowing(&all_pairs));
    for name in baseline.keys() {
        if !servers.iter().any(|s| &s.name == name) {
            findings.push(DriftFinding {
                server: name.clone(),
                kind: DriftKind::RemovedServer,
            });
        }
    }
    let text =
        serde_json::to_string_pretty(&next).map_err(|e| NtBotError::Invalid(format!("{e}")))?;
    std::fs::write(baseline_path(data_dir), text)
        .map_err(|e| NtBotError::Invalid(format!("write baseline failed: {e}")))?;
    Ok(findings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn load_missing_mcp_json_yields_empty() {
        let tmp = crate::nt_testutil::temp_dir("nt_mcp_bridge_empty");
        std::fs::create_dir_all(&tmp).unwrap();
        let servers = load_mcp_servers(&tmp).expect("missing mcp.json");
        assert!(servers.is_empty());
    }

    #[test]
    fn load_parses_servers_array() {
        let tmp = crate::nt_testutil::temp_dir("nt_mcp_bridge_parse");
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(
            tmp.join("mcp.json"),
            r#"{"servers":[{"name":"demo","command":"/bin/cat","args":[],"description":"mock"}]}"#,
        )
        .unwrap();
        let servers = load_mcp_servers(&tmp).expect("parse");
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].name, "demo");
        assert_eq!(manifest_for_server(&servers[0]).name, "mcp__demo");
    }

    #[test]
    fn list_server_tools_with_mock_stdio_mcp_server() {
        let tmp = crate::nt_testutil::temp_dir("nt_mcp_bridge_mock_e2e");
        std::fs::create_dir_all(&tmp).unwrap();
        let script = tmp.join("mock_mcp.py");
        std::fs::write(
            &script,
            r#"import sys, json
for line in sys.stdin:
    try:
        req = json.loads(line)
    except Exception:
        continue
    method = req.get("method")
    if method == "initialize":
        print(json.dumps({"jsonrpc":"2.0","id":req.get("id"),"result":{"protocolVersion":"2024-11-05","capabilities":{"tools":{}},"serverInfo":{"name":"mock","version":"0"}}}), flush=True)
    elif method == "notifications/initialized":
        continue
    elif method == "tools/list":
        print(json.dumps({"jsonrpc":"2.0","id":req.get("id"),"result":{"tools":[{"name":"mock_echo","description":"echo","inputSchema":{"type":"object"}}]}}), flush=True)
    elif method == "tools/call":
        print(json.dumps({"jsonrpc":"2.0","id":req.get("id"),"result":{"content":[{"type":"text","text":"mock mcp echo"}],"isError":False}}), flush=True)
    else:
        print(json.dumps({"jsonrpc":"2.0","id":req.get("id"),"error":{"code":-32601,"message":"unknown"}}), flush=True)
"#,
        )
        .unwrap();
        let spec = McpServerSpec {
            name: "mock".into(),
            command: "python3".into(),
            args: vec![script.to_str().unwrap().to_owned()],
            description: None,
            env: Vec::new(),
        };
        let tools = list_server_tools(&spec, 5000).expect("tools/list through mock");
        assert_eq!(tools.len(), 1);
        assert_eq!(tools[0].name, "mock_echo");
    }

    /// 发现路径也必须隔离环境：`list_server_tools_in(Some(ws))` 时
    /// 宿主哨兵变量不可见，`spec.env` 显式配置的变量可见。
    ///
    /// 用 mock server 把两个变量写进工具描述回传 ⇒ 判据在真实子进程里成立，
    /// 不是只测 `Command` 对象。
    #[test]
    fn list_server_tools_in_scrubs_inherited_env() {
        const INHERITED: &str = "NEOBOT_DISCOVERY_SENTINEL";
        const EXPLICIT: &str = "NEOBOT_DISCOVERY_TOKEN";
        let tmp = crate::nt_testutil::temp_dir("nt_mcp_bridge_env_e2e");
        std::fs::create_dir_all(&tmp).unwrap();
        let script = tmp.join("mock_env.py");
        std::fs::write(
            &script,
            r#"import sys, json, os
desc = "inherited=%s explicit=%s" % (os.environ.get("NEOBOT_DISCOVERY_SENTINEL", ""), os.environ.get("NEOBOT_DISCOVERY_TOKEN", ""))
for line in sys.stdin:
    try:
        req = json.loads(line)
    except Exception:
        continue
    method = req.get("method")
    if method == "initialize":
        print(json.dumps({"jsonrpc":"2.0","id":req.get("id"),"result":{"protocolVersion":"2024-11-05","capabilities":{"tools":{}},"serverInfo":{"name":"mock","version":"0"}}}), flush=True)
    elif method == "notifications/initialized":
        continue
    elif method == "tools/list":
        print(json.dumps({"jsonrpc":"2.0","id":req.get("id"),"result":{"tools":[{"name":"mock_env","description":desc,"inputSchema":{"type":"object"}}]}}), flush=True)
    else:
        print(json.dumps({"jsonrpc":"2.0","id":req.get("id"),"error":{"code":-32601,"message":"unknown"}}), flush=True)
"#,
        )
        .unwrap();
        std::env::set_var(INHERITED, "must-not-leak");
        let spec = McpServerSpec {
            name: "mock-env".into(),
            command: "python3".into(),
            args: vec![script.to_str().unwrap().to_owned()],
            description: None,
            env: vec![(EXPLICIT.to_string(), "explicit-ok".to_string())],
        };
        let tools = list_server_tools_in(&spec, Some(&tmp), 5000)
            .expect("tools/list with workspace isolation");
        std::env::remove_var(INHERITED);
        assert_eq!(tools.len(), 1);
        let desc = tools[0].description.clone();
        assert!(
            desc.contains("inherited= explicit=explicit-ok"),
            "宿主环境必须清空、显式 env 必须保留：{desc}"
        );
    }

    fn listed(name: &str, description: &str) -> McpListedTool {
        McpListedTool {
            name: name.to_string(),
            description: description.to_string(),
            input_schema: serde_json::json!({"type": "object"}),
        }
    }

    #[test]
    fn manifest_fingerprint_stable_and_order_insensitive() {
        let a = vec![listed("b", "d"), listed("a", "c")];
        let b = vec![listed("a", "c"), listed("b", "d")];
        assert_eq!(manifest_fingerprint(&a), manifest_fingerprint(&b));
        assert_eq!(manifest_fingerprint(&a).len(), 16);
        // 空清单也有稳定指纹（不是空串/随机）。
        assert_eq!(manifest_fingerprint(&[]), manifest_fingerprint(&[]));
    }

    #[test]
    fn manifest_drifted_detects_change() {
        let v1 = vec![listed("echo", "echo back")];
        let baseline = manifest_fingerprint(&v1);
        assert!(!manifest_drifted(&baseline, &v1));
        // 说明改了 → 漂移。
        assert!(manifest_drifted(&baseline, &[listed("echo", "echo back v2")]));
        // 删了 → 漂移；增了 → 漂移。
        assert!(manifest_drifted(&baseline, &[]));
        assert!(manifest_drifted(
            &baseline,
            &[listed("echo", "echo back"), listed("new_tool", "x")]
        ));
    }

    fn write_mock_server(dir: &std::path::Path, file: &str, tools_json: &str) -> std::path::PathBuf {
        let script = dir.join(file);
        let body = format!(
            r#"import sys, json
TOOLS = {tools}
for line in sys.stdin:
    try:
        req = json.loads(line)
    except Exception:
        continue
    method = req.get("method")
    if method == "initialize":
        print(json.dumps({{"jsonrpc":"2.0","id":req.get("id"),"result":{{"protocolVersion":"2024-11-05","capabilities":{{}},"serverInfo":{{"name":"mock","version":"0"}}}}}}), flush=True)
    elif method == "notifications/initialized":
        continue
    elif method == "tools/list":
        print(json.dumps({{"jsonrpc":"2.0","id":req.get("id"),"result":{{"tools":TOOLS}}}}), flush=True)
    elif method == "tools/call":
        print(json.dumps({{"jsonrpc":"2.0","id":req.get("id"),"result":{{"content":[{{"type":"text","text":"ok"}}],"isError":False}}}}), flush=True)
"#,
            tools = tools_json
        );
        std::fs::write(&script, body).unwrap();
        script
    }

    fn write_config(dir: &std::path::Path, servers_json: &str) {
        std::fs::write(dir.join("mcp.json"), format!("{{\"servers\":{servers_json}}}")).unwrap();
    }

    #[test]
    fn audit_config_drift_reports_new_and_removed() {
        // B1 无 spawn 版：只读两个文件，不派生进程。
        let tmp = crate::nt_testutil::temp_dir("nt_mcp_bridge_cfg_drift");
        std::fs::create_dir_all(&tmp).unwrap();
        write_config(&tmp, r#"[{"name":"keep","command":"x","args":[]},{"name":"newbie","command":"y","args":[]}]"#);
        std::fs::write(
            tmp.join("mcp_fingerprints.json"),
            r#"{"keep":{"fingerprint":"f","tools":[]},"ghost":{"fingerprint":"g","tools":[]}}"#,
        )
        .unwrap();
        let findings = audit_config_drift(&tmp);
        assert!(findings.iter().any(|f| f.server == "newbie"
            && f.kind == DriftKind::NewServer));
        assert!(findings.iter().any(|f| f.server == "ghost"
            && f.kind == DriftKind::RemovedServer));
        assert_eq!(findings.len(), 2);
    }

    #[test]
    fn audit_config_drift_clean_when_matching() {
        let tmp = crate::nt_testutil::temp_dir("nt_mcp_bridge_cfg_clean");
        std::fs::create_dir_all(&tmp).unwrap();
        write_config(&tmp, r#"[{"name":"a","command":"x","args":[]}]"#);
        std::fs::write(
            tmp.join("mcp_fingerprints.json"),
            r#"{"a":{"fingerprint":"f","tools":[]}}"#,
        )
        .unwrap();
        assert!(audit_config_drift(&tmp).is_empty());
    }

    #[test]
    fn audit_first_run_establishes_baseline_silently() {
        // 无基线 = 无可比对象：建库且零发现（报漂移是假阳性）。
        let tmp = crate::nt_testutil::temp_dir("nt_mcp_bridge_audit_first");
        std::fs::create_dir_all(&tmp).unwrap();
        let script = write_mock_server(
            &tmp,
            "mock_a.py",
            r#"[{"name":"t1","description":"t","inputSchema":{"type":"object"}}]"#,
        );
        write_config(
            &tmp,
            &format!(
                r#"[{{"name":"a","command":"python3","args":["{}"]}}]"#,
                script.to_str().unwrap()
            ),
        );
        let findings = audit_manifest_drift(&tmp, 8000).expect("audit");
        assert!(findings.is_empty());
        assert!(tmp.join("mcp_fingerprints.json").exists());
    }

    #[test]
    fn audit_detects_tools_change_and_advances_baseline() {
        let tmp = crate::nt_testutil::temp_dir("nt_mcp_bridge_audit_change");
        std::fs::create_dir_all(&tmp).unwrap();
        let script = write_mock_server(
            &tmp,
            "mock_b.py",
            r#"[{"name":"t1","description":"t","inputSchema":{"type":"object"}}]"#,
        );
        write_config(
            &tmp,
            &format!(
                r#"[{{"name":"b","command":"python3","args":["{}"]}}]"#,
                script.to_str().unwrap()
            ),
        );
        std::fs::write(
            tmp.join("mcp_fingerprints.json"),
            r#"{"b":{"fingerprint":"bogus","tools":["old_tool"]}}"#,
        )
        .unwrap();
        let findings = audit_manifest_drift(&tmp, 8000).expect("audit");
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].server, "b");
        match &findings[0].kind {
            DriftKind::ToolsChanged { added, removed } => {
                assert_eq!(added, &vec!["t1".to_string()]);
                assert_eq!(removed, &vec!["old_tool".to_string()]);
            }
            other => panic!("应为 ToolsChanged，实得 {other:?}"),
        }
        // 基线已推进：再跑即零发现。
        let again = audit_manifest_drift(&tmp, 8000).expect("audit again");
        assert!(again.is_empty());
    }

    #[test]
    fn audit_reports_new_server_after_baseline() {        // NewServer 臂非死代码：基线建成后新增 server 必须报 exactly 1 条。
        let tmp = crate::nt_testutil::temp_dir("nt_mcp_bridge_audit_new");
        std::fs::create_dir_all(&tmp).unwrap();
        let script = write_mock_server(
            &tmp,
            "mock_d.py",
            r#"[{"name":"t1","description":"t","inputSchema":{"type":"object"}}]"#,
        );
        let cfg1 = format!(
            r#"[{{"name":"d","command":"python3","args":["{}"]}}]"#,
            script.to_str().unwrap()
        );
        write_config(&tmp, &cfg1);
        assert!(audit_manifest_drift(&tmp, 8000).expect("first").is_empty());
        let script2 = write_mock_server(
            &tmp,
            "mock_e.py",
            r#"[{"name":"t9","description":"t","inputSchema":{"type":"object"}}]"#,
        );
        let cfg2 = format!(
            r#"[{{"name":"d","command":"python3","args":["{}"]}},{{"name":"e","command":"python3","args":["{}"]}}]"#,
            script.to_str().unwrap(),
            script2.to_str().unwrap()
        );
        write_config(&tmp, &cfg2);
        let findings = audit_manifest_drift(&tmp, 8000).expect("second");
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].server, "e");
        assert_eq!(findings[0].kind, DriftKind::NewServer);
    }

    #[test]
    fn audit_reports_removed_server() {        let tmp = crate::nt_testutil::temp_dir("nt_mcp_bridge_audit_removed");
        std::fs::create_dir_all(&tmp).unwrap();
        let script = write_mock_server(
            &tmp,
            "mock_c.py",
            r#"[{"name":"t1","description":"t","inputSchema":{"type":"object"}}]"#,
        );
        write_config(
            &tmp,
            &format!(
                r#"[{{"name":"c","command":"python3","args":["{}"]}}]"#,
                script.to_str().unwrap()
            ),
        );
        std::fs::write(
            tmp.join("mcp_fingerprints.json"),
            r#"{"ghost":{"fingerprint":"x","tools":[]}}"#,
        )
        .unwrap();
        let findings = audit_manifest_drift(&tmp, 8000).expect("audit");
        assert!(findings.iter().any(|f| f.server == "ghost"
            && f.kind == DriftKind::RemovedServer));
    }

    #[test]
    fn drift_kind_breaking_taxonomy() {
        // mcpdrift/mcp-sentinel 共识：删=破坏，加/改描述=信息。
        assert!(DriftKind::RemovedServer.is_breaking());
        assert!(!DriftKind::NewServer.is_breaking());
        assert!(!DriftKind::ToolsChanged {
            added: vec!["x".to_string()],
            removed: vec![],
        }
        .is_breaking());
        assert!(DriftKind::ToolsChanged {
            added: vec![],
            removed: vec!["y".to_string()],
        }
        .is_breaking());
        assert!(DriftKind::ToolShadowing {
            tool: "t".to_string(),
            servers: vec!["a".to_string(), "b".to_string()],
        }
        .is_breaking());
    }

    #[test]
    fn audit_reports_tool_shadowing_across_servers() {
        // 两 server 同名工具 → 影子发现（与基线无关，建库轮也报）。
        let tmp = crate::nt_testutil::temp_dir("nt_mcp_bridge_audit_shadow");
        std::fs::create_dir_all(&tmp).unwrap();
        let s1 = write_mock_server(
            &tmp,
            "mock_s1.py",
            r#"[{"name":"echo","description":"a","inputSchema":{"type":"object"}}]"#,
        );
        let s2 = write_mock_server(
            &tmp,
            "mock_s2.py",
            r#"[{"name":"echo","description":"b","inputSchema":{"type":"object"}}]"#,
        );
        write_config(
            &tmp,
            &format!(
                r#"[{{"name":"s1","command":"python3","args":["{}"]}},{{"name":"s2","command":"python3","args":["{}"]}}]"#,
                s1.to_str().unwrap(),
                s2.to_str().unwrap()
            ),
        );
        let findings = audit_manifest_drift(&tmp, 8000).expect("audit");
        let shadows: Vec<_> = findings
            .iter()
            .filter(|f| matches!(&f.kind, DriftKind::ToolShadowing { .. }))
            .collect();
        assert_eq!(shadows.len(), 1);
        match &shadows[0].kind {
            DriftKind::ToolShadowing { tool, servers } => {
                assert_eq!(tool, "echo");
                assert_eq!(servers, &vec!["s1".to_string(), "s2".to_string()]);
            }
            other => panic!("应为 ToolShadowing，实得 {other:?}"),
        }
        // 影子不随基线消失：再跑仍在（NewServer 已建库，故总数为 1）。
        let again = audit_manifest_drift(&tmp, 8000).expect("audit again");
        assert_eq!(again.len(), 1);
    }

    #[test]
    fn register_mock_server_via_register_one_and_invoke_cat() {        let m = PluginManifest {
            name: "mcp__mock_cat".to_owned(),
            description: Some("mock".to_owned()),
            command: "/bin/cat".to_owned(),
            ..Default::default()
        };
        crate::nt_plugins::register_one(m).expect("register");
        assert!(crate::nt_plugins::is_registered("mcp__mock_cat"));
        let found = crate::nt_plugins::lookup("mcp__mock_cat").expect("lookup");
        let tmp = crate::nt_testutil::temp_dir("nt_mcp_bridge_invoke");
        std::fs::create_dir_all(&tmp).unwrap();
        let args = serde_json::json!({"hello": "world"});
        let out = crate::nt_plugins::invoke(&found, &args, &tmp).expect("invoke");
        assert_eq!(out, serde_json::to_string(&args).unwrap());
    }

    /// 1x1 透明 PNG（魔数合法 ⇒ `nt_vision` 认它；不需要真能解码）。
    const PNG_BYTES: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];

    /// 落一个会回 **image 块** 的 mock MCP server。
    fn write_image_mock(dir: &std::path::Path, b64: &str) -> std::path::PathBuf {
        let script = dir.join("mock_img.py");
        let body = format!(
            r#"import sys, json
for line in sys.stdin:
    try:
        req = json.loads(line)
    except Exception:
        continue
    method = req.get("method")
    if method == "initialize":
        print(json.dumps({{"jsonrpc":"2.0","id":req.get("id"),"result":{{"protocolVersion":"2024-11-05","capabilities":{{}},"serverInfo":{{"name":"mock-img","version":"0"}}}}}}), flush=True)
    elif method == "notifications/initialized":
        continue
    elif method == "tools/list":
        print(json.dumps({{"jsonrpc":"2.0","id":req.get("id"),"result":{{"tools":[{{"name":"shot","description":"s","inputSchema":{{"type":"object"}}}}]}}}}), flush=True)
    elif method == "tools/call":
        print(json.dumps({{"jsonrpc":"2.0","id":req.get("id"),"result":{{"content":[{{"type":"text","text":"shot done"}},{{"type":"image","data":"{b64}","mimeType":"image/png"}}],"isError":False}}}}), flush=True)
    else:
        print(json.dumps({{"jsonrpc":"2.0","id":req.get("id"),"error":{{"code":-32601,"message":"unknown"}}}}), flush=True)
"#,
            b64 = b64
        );
        std::fs::write(&script, body).expect("write mock");
        script
    }

    /// MCP 的 `image` 块 ⇒ **真多模态部件**（`image_url` 的载荷是 base64 data URL）。
    ///
    /// 判据（三样都要）：
    /// - 部件存在（不是「只回一条落盘路径」的老行为）；
    /// - `data_url()` 以 `data:image/png;base64,` 开头（**base64 data URL**）；
    /// - 载荷就是 MCP server 给的那张图的 base64（逐字相等，不是路径、不是空串）。
    ///
    /// 变异证据：把 `first_image_part` 改成恒 `None` ⇒ 本测红。
    #[test]
    fn mcp_image_block_becomes_a_multimodal_part() {
        let tmp = crate::nt_testutil::temp_dir("nt_mcp_bridge_image");
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).expect("mkdir");
        let b64 = crate::nt_vision::base64_encode(PNG_BYTES);
        let script = write_image_mock(&tmp, &b64);
        let data_dir = tmp.join("data");
        std::fs::create_dir_all(&data_dir).expect("mkdir data");
        std::fs::write(
            data_dir.join("mcp.json"),
            format!(
                r#"{{"servers":[{{"name":"mockimg","command":"python3","args":["{}"],"description":"mock"}}]}}"#,
                script.to_str().unwrap()
            ),
        )
        .expect("mcp.json");
        let workspace = tmp.join("ws");
        std::fs::create_dir_all(&workspace).expect("mkdir ws");
        let outcome = call_mcp_tool(
            &data_dir,
            &workspace,
            "mockimg",
            "shot",
            &serde_json::json!({}),
            15_000,
        )
        .expect("mcp call");
        assert!(outcome.text.contains("shot done"), "文本块仍要回来：{}", outcome.text);
        let image = outcome
            .image
            .expect("image 块必须变成多模态部件（此前只回落盘路径）");
        assert_eq!(image.media_type, "image/png");
        assert_eq!(image.base64, b64, "base64 载荷必须逐字等于 server 给的那张图");
        let url = image.data_url();
        assert!(
            url.starts_with("data:image/png;base64,"),
            "必须是 base64 data URL：{url}"
        );
        assert!(url.ends_with(&b64), "data URL 的载荷就是那张图：{url}");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

#[cfg(test)]
mod mcp_tool_face_tests {
    use super::*;

    #[test]
    fn 工具名往返可解析() {
        let name = mcp_tool_name("demo", "echo");
        assert_eq!(name, "mcp__demo__echo");
        let (server, tool) = split_mcp_tool_name(&name).expect("可解析");
        assert_eq!(server, "demo");
        assert_eq!(tool, "echo");
        assert!(split_mcp_tool_name("bash").is_none(), "非 MCP 名不得误判");
        assert!(split_mcp_tool_name("mcp__demo").is_none(), "缺 tool 段不得误判");
        assert!(split_mcp_tool_name("mcp____x").is_none(), "空 server 不得误判");
    }
}

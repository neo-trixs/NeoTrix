//! `nt_contract_registry` — 统一契约注册表 (NTH-A1 契约先于接线)。
//!
//! 把散落在 `nt_plugins::PluginContract` / `nt_mcp_bridge` 的契约审计
//! 收敛为**一个可审计的全局注册表**，让「能力存在但契约不齐」在启动期
//! 成为一条可观测事实。
//!
//! ## 设计判据 (NTH-A1)
//!
//! 任何能力（builtin / plugin / MCP / channel command）在被接线之前，
//! 必须先声明它的契约：入参 schema + 出参边界（权威）+ 失败语义。
//! 未声明契约的能力**可以加载**（不阻断），但必须被审计为 **gap**。
//!
//! ## fail-closed 语义
//!
//! - 空注册表 ⇒ `complete = false`（「没注册任何能力」≠「全部齐备」）
//! - `complete = total > 0 && complete_count == total`
//! - gap 数量是可观测指标，不是装饰
//!
//! ## 与现有代码的关系
//!
//! - `nt_plugins::PluginContract::audit` 保留，结果**上报到**本注册表
//! - `nt_mcp_bridge::manifest_for_server` 的 `input_schema = None` 变成 registry 里的一个 gap
//! - `nt_surface::assemble_with_plugins` 的 `contract_warnings` 从本注册表读取
//!
//! ## 为什么不用 defineService 动词白名单
//!
//! DSH 的 `defineService` 动词白名单依赖 TypeScript 的静态成员枚举能力。
//! Rust trait 方法无法静态枚举 ⇒ 白名单不可判定。NTH 用**单一派遣脊柱**
//! （`nt_dispatch_spine`）+ **契约注册表**（本模块）替代。

use std::sync::{Mutex, OnceLock};

use crate::nt_plugins::ProcessAuthority;

/// 能力种类 — closed enum (NTH-A4: 开放字符串 = 静默漏洞)。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CapabilityKind {
    /// 内置工具 (bash / read / write / edit / ...)。
    Builtin,
    /// 子进程插件 (`data_dir/plugins/*.json`)。
    Plugin,
    /// MCP server (`data_dir/mcp.json`)。
    Mcp,
    /// 通道斜杠命令 (`/new` `/stop` `/help` `/status`)。
    ChannelCmd,
}

impl CapabilityKind {
    /// 报告用短标签（不得为空）。
    pub fn label(self) -> &'static str {
        match self {
            CapabilityKind::Builtin => "builtin",
            CapabilityKind::Plugin => "plugin",
            CapabilityKind::Mcp => "mcp",
            CapabilityKind::ChannelCmd => "channel-cmd",
        }
    }
}

/// 能力契约 — NTH-A1 的核心类型。
///
/// 每个能力在被接线之前，必须声明它的契约。
/// 未声明的字段是**诚实的 gap**，不是默认值。
#[derive(Debug, Clone)]
pub struct CapabilityContract {
    /// 能力名（唯一标识）。
    pub name: String,
    /// 能力种类。
    pub kind: CapabilityKind,
    /// 入参 JSON Schema。`None` = **未声明**（gap），不是「无参数」。
    pub input_schema: Option<serde_json::Value>,
    /// 取得边界。`Undeclared` = **未声明**（gap）。
    pub authority: ProcessAuthority,
    /// 给模型/人看的说明。`None` = 未声明（非 blocking gap）。
    pub description: Option<String>,
    /// 契约代次。`0` = 未知代次（非 blocking gap）。
    pub schema_version: u32,
}

/// 契约缺口 — 与 `nt_plugins::ContractGap` 同构，但覆盖所有能力种类。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContractGap {
    /// 稳定缺口码（便于门禁与统计聚合，禁自由文本当判据）。
    pub code: &'static str,
    /// 人可读说明。
    pub detail: String,
    /// 是否阻断「契约齐备」判定。
    pub blocking: bool,
}

/// 单条契约的审计结果。
#[derive(Debug, Clone)]
pub struct ContractAudit {
    /// 能力名。
    pub name: String,
    /// 能力种类。
    pub kind: CapabilityKind,
    /// 契约代次。
    pub schema_version: u32,
    /// 取得边界。
    pub authority: ProcessAuthority,
    /// 缺口列表。
    pub gaps: Vec<ContractGap>,
}

impl ContractAudit {
    /// 契约是否齐备（无任何 blocking 缺口）。
    ///
    /// **fail-closed**：未声明 schema 或未声明权威 ⇒ 恒为 `false`。
    pub fn is_complete(&self) -> bool {
        !self.gaps.iter().any(|g| g.blocking)
    }

    /// blocking 缺口码列表（稳定码, 供统计聚合）。
    pub fn blocking_codes(&self) -> Vec<&'static str> {
        self.gaps.iter().filter(|g| g.blocking).map(|g| g.code).collect()
    }

    /// 单行审计摘要（门禁输出用, 不得为空）。
    pub fn summary(&self) -> String {
        format!(
            "{} ({}) v{} auth={} complete={} gaps=[{}]",
            self.name,
            self.kind.label(),
            self.schema_version,
            self.authority.label(),
            self.is_complete(),
            self.gaps
                .iter()
                .map(|g| g.code)
                .collect::<Vec<_>>()
                .join(",")
        )
    }
}

/// 审计单条契约的缺口。
///
/// 判据（逐条对应 NTH-A1 + rea 缺口纪律）：
/// - 无 `description` ⇒ `no_description`（非 blocking: 模型无从判断何时该用它）
/// - `input_schema` 未声明 ⇒ `no_input_schema`（**blocking**: 入参契约缺失）
/// - `authority` 未声明 ⇒ `authority_undeclared`（**blocking**: 结果边界未知）
/// - `schema_version == 0` ⇒ `unknown_schema_version`（非 blocking: 老契约仍可用）
pub fn audit_contract(c: &CapabilityContract) -> ContractAudit {
    let mut gaps = Vec::new();
    if c.description.as_deref().map(str::trim).unwrap_or("").is_empty() {
        gaps.push(ContractGap {
            code: "no_description",
            detail: "能力未声明 description: 模型无法判断何时调用".to_owned(),
            blocking: false,
        });
    }
    if c.input_schema.is_none() {
        gaps.push(ContractGap {
            code: "no_input_schema",
            detail: "能力未声明 input_schema: 入参契约缺失, 模型只能猜".to_owned(),
            blocking: true,
        });
    }
    if !c.authority.is_declared() {
        gaps.push(ContractGap {
            code: "authority_undeclared",
            detail: "能力未声明 authority: 结果的取得边界未知".to_owned(),
            blocking: true,
        });
    }
    if c.schema_version == 0 {
        gaps.push(ContractGap {
            code: "unknown_schema_version",
            detail: "能力未声明 schema_version (当前契约代次 = 1)".to_owned(),
            blocking: false,
        });
    }
    ContractAudit {
        name: c.name.clone(),
        kind: c.kind,
        schema_version: c.schema_version,
        authority: c.authority,
        gaps,
    }
}

/// 全量审计报告 — fail-closed 聚合。
#[derive(Debug, Clone)]
pub struct AuditReport {
    /// 注册总数。
    pub total: usize,
    /// 契约齐备条数。
    pub complete: usize,
    /// 缺口摘要（每条一行）。
    pub gaps: Vec<String>,
    /// fail-closed 完成度: `total > 0 && complete == total`。
    ///
    /// 空注册表 = unknown, **不是** complete。
    pub complete_flag: bool,
}

impl AuditReport {
    /// gap 总数（所有条目的缺口数之和）。
    pub fn gap_count(&self) -> usize {
        self.gaps.len()
    }
}

/// 全局契约注册表。
///
/// 与 `nt_capability_registry` 同律: `OnceLock<Mutex<...>>`，
/// 无外部依赖，fail-closed（锁中毒返回空表）。
pub struct ContractRegistry {
    contracts: Vec<CapabilityContract>,
}

impl ContractRegistry {
    fn new() -> Self {
        ContractRegistry {
            contracts: Vec::new(),
        }
    }

    /// 注册一个能力契约。同名重复的条目**替换**（幂等）。
    pub fn register(&mut self, contract: CapabilityContract) {
        if let Some(existing) = self.contracts.iter_mut().find(|c| c.name == contract.name) {
            *existing = contract;
        } else {
            self.contracts.push(contract);
        }
    }

    /// 查询某个能力的契约。
    pub fn lookup(&self, name: &str) -> Option<&CapabilityContract> {
        self.contracts.iter().find(|c| c.name == name)
    }

    /// 全部已注册契约。
    pub fn all(&self) -> &[CapabilityContract] {
        &self.contracts
    }

    /// 注册总数。
    pub fn len(&self) -> usize {
        self.contracts.len()
    }

    /// 是否为空。
    pub fn is_empty(&self) -> bool {
        self.contracts.is_empty()
    }

    /// 全量审计 (NTH-A1: 启动期产出 gap 报告)。
    pub fn audit_all(&self) -> AuditReport {
        let mut complete = 0usize;
        let mut gaps = Vec::new();
        for c in &self.contracts {
            let a = audit_contract(c);
            if a.is_complete() {
                complete += 1;
            } else {
                gaps.push(a.summary());
            }
        }
        let total = self.contracts.len();
        AuditReport {
            total,
            complete,
            gaps,
            complete_flag: total > 0 && complete == total,
        }
    }
}

static REGISTRY: OnceLock<Mutex<ContractRegistry>> = OnceLock::new();

fn registry() -> &'static Mutex<ContractRegistry> {
    REGISTRY.get_or_init(|| Mutex::new(ContractRegistry::new()))
}

/// 注册一个能力契约（全局入口）。同名重复 ⇒ 替换（幂等）。
pub fn register(contract: CapabilityContract) {
    if let Ok(mut reg) = registry().lock() {
        reg.register(contract);
    }
}

/// 查询某个能力的契约（全局入口）。
pub fn lookup(name: &str) -> Option<CapabilityContract> {
    registry()
        .lock()
        .ok()
        .and_then(|reg| reg.lookup(name).cloned())
}

/// 注册总数（全局入口）。
pub fn len() -> usize {
    registry().lock().map(|reg| reg.len()).unwrap_or(0)
}

/// 是否为空（全局入口）。
pub fn is_empty() -> bool {
    registry().lock().map(|reg| reg.is_empty()).unwrap_or(true)
}

/// 全量审计（全局入口）。
///
/// 供 `nt_surface::assemble_with_plugins` 启动期调用:
/// 把「哪些能力的契约不齐」变成一条可观测的启动期事实。
pub fn audit_all() -> AuditReport {
    registry()
        .lock()
        .map(|reg| reg.audit_all())
        .unwrap_or(AuditReport {
            total: 0,
            complete: 0,
            gaps: Vec::new(),
            complete_flag: false,
        })
}

/// gap 摘要列表（全局入口）— 供 `nt_surface::contract_warnings` 消费。
pub fn gap_summaries() -> Vec<String> {
    audit_all().gaps
}

/// 注册 DSH 能力契约（M4：DSH 能力面）。
///
/// HTTP 引擎实际供给的内置工具契约（OpenUI 吸收 2026-10-16）。
///
/// 动机（OpenUI Lang 机制熔炼）：“规格是唯一的源，提示由规格生成”
/// （`generateSystemPrompt(library)`）。我方现状是**两本账**：
/// `nt_http_engine::tool_schemas()` 手写字面量（实际供给，模型真读）与
/// 本注册表（只审计 DSH 对 + 插件 + MCP，核心 15 工具零登记 ——
/// `CapabilityKind::Builtin` 的文档写着 bash/read/write 却无一条登记）。
/// 本函数把实际供给逐字登记进来（description/input_schema 与字面量逐字一致，
/// authority 统一 `ControlledReplay`：全部在 jail + 策略门约束的 turn 运行时
/// 内执行 —— 见 `nt_policy::evaluate_policy` + 执行层 jail；`set_turn_status` /
/// `sidebar_open` 无世界写但同样只在该运行时内生效，故同律，不单列）。
/// 不含：`dsh_file_read/write`（已有登记，描述不同源，不覆盖）、
/// `capability_invoke`（description 内嵌**实时**市场 id 清单，静态快照即撒谎）。
/// 幂等（同名替换），`ensure_builtin_tool_contracts` 包一次。
pub fn register_builtin_tool_contracts() {
    let builtin = |name: &str, description: &str, schema: serde_json::Value| CapabilityContract {
        name: name.to_owned(),
        kind: CapabilityKind::Builtin,
        input_schema: Some(schema),
        authority: crate::nt_plugins::ProcessAuthority::ControlledReplay,
        description: Some(description.to_owned()),
        schema_version: 1,
    };
    for c in [
        builtin("bash", "在 workspace 内执行 shell(唯一世界动作入口；`neobot task/audit/routine/skill/ledger` 等子命令走这里)",
            serde_json::json!({"type": "object", "properties": {"command": {"type": "string", "description": "shell 命令"}}, "required": ["command"]})),
        builtin("set_turn_status", "终态协议信号, 防沉默即完成误判（status 必填；reason 写清为什么停）",
            serde_json::json!({"type": "object", "properties": {"status": {"type": "string", "enum": ["done", "continue", "needs_clarification", "blocked", "waiting"]}, "reason": {"type": "string"}, "next_step": {"type": "string"}}, "required": ["status"]})),
        builtin("read_file", "读 workspace 内文件(512KiB 上限)",
            serde_json::json!({"type": "object", "properties": {"path": {"type": "string"}}, "required": ["path"]})),
        builtin("write_file", "写 workspace 内文件(2MiB 上限)",
            serde_json::json!({"type": "object", "properties": {"path": {"type": "string"}, "content": {"type": "string"}}, "required": ["path", "content"]})),
        builtin("edit_file", "精确一次匹配编辑(多/零匹配拒绝)",
            serde_json::json!({"type": "object", "properties": {"path": {"type": "string"}, "old": {"type": "string"}, "new": {"type": "string"}}, "required": ["path", "old", "new"]})),
        builtin("computer_act", "受控 computer 动作(网关 allowlist 门控, 无后端时诚实失败)",
            serde_json::json!({"type": "object", "properties": {"action": {"type": "string", "enum": ["navigate", "click", "type", "key", "scroll", "screenshot", "read_file", "write_file", "list_files"]}, "target": {"type": "string"}, "text": {"type": "string"}}, "required": ["action"]})),
        builtin("web_search", "联网搜索（Bing → Wikipedia 回退；证据行返回；count 缺省 5 上限 10）。新闻类直接传中文热点词（如“今日要闻”），勿改写，改写会丢热点直连。",
            serde_json::json!({"type": "object", "properties": {"query": {"type": "string", "description": "搜索关键词（新闻类保留热点词）"}, "count": {"type": "integer", "description": "条数 1-10"}}, "required": ["query"]})),
        builtin("web_fetch", "抓取网页正文（只允许 http/https；4000 字截断）",
            serde_json::json!({"type": "object", "properties": {"url": {"type": "string", "description": "http(s) 地址"}}, "required": ["url"]})),
        builtin("read_image", "真正**看**一张 workspace 内的图片（png/jpeg/gif/webp，按魔数判型，4MiB 上限）。图片会作为多模态部件随下一轮请求抵达你，你能直接描述画面。文本文件用 read_file，别用这个。",
            serde_json::json!({"type": "object", "properties": {"path": {"type": "string", "description": "workspace 内相对路径（如 attachments/shot.png）"}}, "required": ["path"]})),
        builtin("qwen_media_info", "先查媒体/文档元数据（ffprobe 读头，不解码整片，秒回）。视频/音频**先调这个**再看别处：拿 codec/fps/旋转/VFR 标志，否则时间戳算错。NIfTI 会给 shape/dtype/spacing/orientation。",
            serde_json::json!({"type": "object", "properties": {"path": {"type": "string", "description": "workspace 内相对路径"}, "raw": {"type": "boolean", "description": "返回原始 JSON（默认 false=人读摘要）"}}, "required": ["path"]})),
        builtin("qwen_read_video", "抽视频帧（fps=0 按片长自动选采样率；预算 small/normal/large 控分辨率）。抽出的帧会作为图像部件随下一轮抵达你。**先调 qwen_media_info** 再调它。",
            serde_json::json!({"type": "object", "properties": {"video_path": {"type": "string", "description": "workspace 内相对路径"}, "fps": {"type": "number", "description": "采样率；0=自动（默认）"}, "budget": {"type": "string", "enum": ["small", "normal", "large"], "description": "分辨率预算（默认 normal）"}, "start_time": {"type": "number", "description": "窗口起（秒）"}, "end_time": {"type": "number", "description": "窗口止（秒）"}}, "required": ["video_path"]})),
        builtin("qwen_visualize", "把任意文件渲染成图给你看：PDF/SVG 页、CSV/XLSX 表、代码高亮、DrawIO、字幕、NIfTI 体（本地只读，非诊断用途）、GIS、3D、notebook、LaTeX。**看文档/数据/代码用这个**，别只 read_file 读文本。",
            serde_json::json!({"type": "object", "properties": {"file_path": {"type": "string", "description": "workspace 内相对路径"}, "pages": {"type": "string", "description": "页码范围，如 \"1-5\""}, "budget": {"type": "string", "enum": ["small", "normal", "large"], "description": "分辨率预算（默认 large）"}, "max_pages": {"type": "integer", "description": "页数上限（默认 20）"}}, "required": ["file_path"]})),
        builtin("qwen_save_view", "把文档页/视频帧**落盘**成 workspace 内 .neotrix-mm/ 下的图片文件（不直接回显图像）。要随后放大、标注或细看某几页/某几帧时用这个，再用 read_image 读产出的文件。",
            serde_json::json!({"type": "object", "properties": {"file_path": {"type": "string", "description": "workspace 内相对路径（源）"}, "pages": {"type": "string", "description": "页码范围，如 \"1,4,7\""}, "times": {"type": "array", "items": {"type": "number"}, "description": "视频时间点（秒）"}}, "required": ["file_path"]})),
        builtin("pdf_ground_text", "在 **PDF** 里按词/短语定位，返回页码 + 0-1000 归一化坐标框（y 已翻成图像坐标系，可直接换算像素裁剪）。想「指出这句话在第几页哪个位置」「把含某个词的区域裁出来」先用它，别自己猜坐标。**只对有文字层的 PDF 有效**：扫描件/文字转轮廓的 PDF 会明确说没有文字层，那种情况改用 qwen_visualize 看图。",
            serde_json::json!({"type": "object", "properties": {"path": {"type": "string", "description": "workspace 内的 .pdf 相对路径"}, "query": {"type": "string", "description": "要找的词或短语（大小写不敏感，跨 Tj 拆字也能匹配）"}, "max_pages": {"type": "integer", "description": "扫描页数上限（默认 40）"}}, "required": ["path", "query"]})),
        builtin("sidebar_open", "让界面在侧边栏打开文件/页签（只是提议，界面可拒；workspace 外的路径会被网关拒）",
            serde_json::json!({"type": "object", "properties": {"topic": {"type": "string", "enum": ["files", "changes", "tasks", "chat"], "description": "要打开的页签"}, "path": {"type": "string", "description": "workspace 内相对路径（topic=files 时必填）"}}, "required": ["topic"]})),
        // SIM-69 贸易工具（与 tool_schemas 字面量逐字一致，门钉死；跨进程 HTTP
        // 但 authority 同 web_fetch 取 ControlledReplay：调用经 turn 运行时 +
        // 策略门约束，路由表 allowlist 在执行器内）。
        builtin("trade_call", "调用贸易后端（core nt_io_web）的贸易 API：建档/查档/报价/合同评审与批准执行。path 须命中贸易路由表（未知路径直接拒绝）；未设 NEOTRIX_TRADE_API_BASE（或 trade_api_url）时显式失败，不臆造数据。approve 会真实执行（落 Won 商机），调用前须经用户确认。",
            serde_json::json!({"type": "object", "properties": {"method": {"type": "string", "enum": ["GET", "POST"], "description": "HTTP 方法（须与该 path 在路由表中的方法一致）"}, "path": {"type": "string", "description": "贸易 API 路径，如 /v1/trade/customers、/v1/trade/customers/{客户id}/contacts、/v1/trade/contracts/approve（id 填实值）"}, "body": {"type": "object", "description": "POST 请求体（GET 忽略）"}}, "required": ["method", "path"]})),
    ] {
        register(c);
    }
}

/// 内置契约登记包一次（`tool_schemas` 每请求调，登记幂等但 15 次替换是浪费；
/// 进程级一次即够 —— 登记内容是编译期常量，不随请求变）。
pub fn ensure_builtin_tool_contracts() {
    static ONCE: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    ONCE.get_or_init(register_builtin_tool_contracts);
}
/// DSH 暴露的每个能力端点都必须有契约（入参/出参/错误），进本注册表。
/// 缺能力就显式失败，绝不含糊降级。
///
/// 当前注册的 DSH 能力：
/// - `dsh_file_read`：读 DSH 工作区文件
/// - `dsh_file_write`：写 DSH 工作区文件
pub fn register_dsh_capability_contracts() {
    // dsh_file_read: 读文件（描述/入参与 HTTP 供给字面量逐字一致 ——
    // parity 门钉死，改一处另一处即红；authority 保持 ExternalService，
    // 这是对的：DSH 侧是真实外部边界）。
    register(CapabilityContract {
        name: "dsh_file_read".to_owned(),
        kind: CapabilityKind::Builtin,
        input_schema: Some(serde_json::json!({
            "type": "object",
            "properties": {
                "path": {"type": "string"}
            },
            "required": ["path"]
        })),
        authority: ProcessAuthority::ExternalService,
        description: Some("读 DSH 工作区文件（相对路径，jail 到 DSH_HOME；本地直读，需设 NEOBOT_DSH_HOME，未设/越界显式失败，不臆造内容）。workspace 本地文件用 read_file。".to_owned()),
        schema_version: 1,
    });

    // dsh_file_write: 写文件（同上逐字一致律）。
    register(CapabilityContract {
        name: "dsh_file_write".to_owned(),
        kind: CapabilityKind::Builtin,
        input_schema: Some(serde_json::json!({
            "type": "object",
            "properties": {
                "path": {"type": "string"},
                "content": {"type": "string"}
            },
            "required": ["path", "content"]
        })),
        authority: ProcessAuthority::ExternalService,
        description: Some("写 DSH 工作区文件（相对路径，512KiB 上限；本地直写，需设 NEOBOT_DSH_HOME，未设/越界显式失败）。".to_owned()),
        schema_version: 1,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn complete_contract(name: &str) -> CapabilityContract {
        CapabilityContract {
            name: name.to_owned(),
            kind: CapabilityKind::Plugin,
            input_schema: Some(serde_json::json!({"type": "object"})),
            authority: ProcessAuthority::ControlledReplay,
            description: Some("a fully declared capability".to_owned()),
            schema_version: 1,
        }
    }

    fn incomplete_contract(name: &str) -> CapabilityContract {
        CapabilityContract {
            name: name.to_owned(),
            kind: CapabilityKind::Plugin,
            input_schema: None,
            authority: ProcessAuthority::Undeclared,
            description: None,
            schema_version: 0,
        }
    }

    // ========================================================================
    // 契约审计判据 (NTH-A1)
    // ========================================================================

    /// 完整契约 ⇒ is_complete = true。
    #[test]
    fn complete_contract_is_complete() {
        let c = complete_contract("good");
        let a = audit_contract(&c);
        assert!(a.is_complete(), "完整契约必须 complete: {:?}", a.gaps);
        assert!(a.blocking_codes().is_empty());
    }

    /// 缺 input_schema ⇒ blocking gap。
    #[test]
    fn missing_input_schema_is_blocking() {
        let mut c = complete_contract("no_schema");
        c.input_schema = None;
        let a = audit_contract(&c);
        assert!(!a.is_complete());
        assert!(a.blocking_codes().contains(&"no_input_schema"));
    }

    /// 缺 authority ⇒ blocking gap。
    #[test]
    fn missing_authority_is_blocking() {
        let mut c = complete_contract("no_auth");
        c.authority = ProcessAuthority::Undeclared;
        let a = audit_contract(&c);
        assert!(!a.is_complete());
        assert!(a.blocking_codes().contains(&"authority_undeclared"));
    }

    /// 缺 description ⇒ 非 blocking gap（记录但不阻断）。
    #[test]
    fn missing_description_is_non_blocking() {
        let mut c = complete_contract("no_desc");
        c.description = None;
        let a = audit_contract(&c);
        assert!(a.is_complete(), "缺 description 不阻断 complete");
        assert!(a.gaps.iter().any(|g| g.code == "no_description" && !g.blocking));
    }

    /// schema_version = 0 ⇒ 非 blocking gap（老契约仍可用）。
    #[test]
    fn zero_schema_version_is_non_blocking() {
        let mut c = complete_contract("old_schema");
        c.schema_version = 0;
        let a = audit_contract(&c);
        assert!(a.is_complete(), "schema_version=0 不阻断 complete");
        assert!(a.gaps.iter().any(|g| g.code == "unknown_schema_version" && !g.blocking));
    }

    // ========================================================================
    // 注册表行为
    // ========================================================================

    /// 注册 + 查询。
    #[test]
    fn register_and_lookup() {
        let mut reg = ContractRegistry::new();
        reg.register(complete_contract("alpha"));
        reg.register(incomplete_contract("beta"));
        assert_eq!(reg.len(), 2);
        assert!(reg.lookup("alpha").is_some());
        assert!(reg.lookup("gamma").is_none());
    }

    /// 同名注册 ⇒ 替换（幂等）。
    #[test]
    fn duplicate_name_replaces() {
        let mut reg = ContractRegistry::new();
        reg.register(incomplete_contract("alpha"));
        assert_eq!(reg.lookup("alpha").unwrap().input_schema, None);
        reg.register(complete_contract("alpha"));
        assert!(reg.lookup("alpha").unwrap().input_schema.is_some());
        assert_eq!(reg.len(), 1, "同名替换不增加条目数");
    }

    /// 审计报告: 全部齐备 ⇒ complete_flag = true。
    #[test]
    fn audit_all_complete() {
        let mut reg = ContractRegistry::new();
        reg.register(complete_contract("a"));
        reg.register(complete_contract("b"));
        let r = reg.audit_all();
        assert_eq!(r.total, 2);
        assert_eq!(r.complete, 2);
        assert!(r.complete_flag, "全部齐备必须 complete_flag = true");
        assert_eq!(r.gap_count(), 0);
    }

    /// 审计报告: 有缺口 ⇒ complete_flag = false。
    #[test]
    fn audit_all_with_gaps() {
        let mut reg = ContractRegistry::new();
        reg.register(complete_contract("a"));
        reg.register(incomplete_contract("b"));
        let r = reg.audit_all();
        assert_eq!(r.total, 2);
        assert_eq!(r.complete, 1);
        assert!(!r.complete_flag, "有缺口必须 complete_flag = false");
        assert!(r.gap_count() > 0);
    }

    /// 空注册表 ⇒ complete_flag = false（「没注册」≠「全部齐备」）。
    #[test]
    fn empty_registry_is_not_complete() {
        let reg = ContractRegistry::new();
        let r = reg.audit_all();
        assert_eq!(r.total, 0);
        assert!(!r.complete_flag, "空注册表 = unknown, 不是 complete");
    }

    // ========================================================================
    // 全局入口 (OnceLock<Mutex<...>>)
    // ========================================================================

    /// 全局 register + lookup + audit。
    #[test]
    fn global_registry_round_trip() {
        register(complete_contract("global_test_alpha"));
        assert!(lookup("global_test_alpha").is_some());
        let r = audit_all();
        assert!(r.total >= 1, "至少有我们刚注册的那条");
    }

    /// 全局 gap_summaries 非空（有 incomplete 注册时）。
    #[test]
    fn global_gap_summaries_reports_incomplete() {
        register(incomplete_contract("global_test_incomplete"));
        let gaps = gap_summaries();
        assert!(
            gaps.iter().any(|g| g.contains("global_test_incomplete")),
            "incomplete 契约必须出现在 gap_summaries: {:?}",
            gaps
        );
    }

    // ========================================================================
    // 变异测试钉住 (门先证明能红)
    // ========================================================================

    /// 变异: 把 is_complete 改成恒真 ⇒ 本测试须红。
    #[test]
    fn mutation_pinning_is_complete_not_vacuously_true() {
        let c = incomplete_contract("mut");
        let a = audit_contract(&c);
        assert!(
            !a.is_complete(),
            "变异钉住: incomplete 契约必须 is_complete = false"
        );
        // blocking 缺口必须存在
        assert!(
            !a.blocking_codes().is_empty(),
            "变异钉住: incomplete 契约必须有 blocking 缺口"
        );
    }

    /// 变异: 把 complete_flag 改成恒真 ⇒ 本测试须红。
    #[test]
    fn mutation_pinning_complete_flag_not_vacuously_true() {
        let mut reg = ContractRegistry::new();
        reg.register(incomplete_contract("mut2"));
        let r = reg.audit_all();
        assert!(
            !r.complete_flag,
            "变异钉住: 有缺口时 complete_flag 必须 false"
        );
    }
}

#[cfg(test)]
mod m4_tests {
    use super::*;

    #[test]
    fn dsh_capability_contracts_are_registered() {
        register_dsh_capability_contracts();

        let read = lookup("dsh_file_read").expect("dsh_file_read contract must exist");
        assert_eq!(read.name, "dsh_file_read");
        assert_eq!(read.kind, CapabilityKind::Builtin);
        assert_eq!(read.authority, ProcessAuthority::ExternalService);
        assert!(read.input_schema.is_some(), "dsh_file_read must have input_schema");
        assert!(read.description.is_some());

        let write = lookup("dsh_file_write").expect("dsh_file_write contract must exist");
        assert_eq!(write.name, "dsh_file_write");
        assert_eq!(write.kind, CapabilityKind::Builtin);
        assert_eq!(write.authority, ProcessAuthority::ExternalService);
        assert!(write.input_schema.is_some(), "dsh_file_write must have input_schema");
        assert!(write.description.is_some());
    }

    #[test]
    fn dsh_capability_contracts_are_complete() {
        register_dsh_capability_contracts();

        let report = audit_all();
        assert!(report.total >= 2, "at least 2 DSH contracts must be registered");
        
        for c in [lookup("dsh_file_read"), lookup("dsh_file_write")].iter().flatten() {
            let a = audit_contract(c);
            assert!(a.is_complete(), "DSH contract {} must be complete: {:?}", a.name, a.gaps);
        }
    }
}

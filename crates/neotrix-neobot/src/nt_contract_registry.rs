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
/// DSH 暴露的每个能力端点都必须有契约（入参/出参/错误），进本注册表。
/// 缺能力就显式失败，绝不含糊降级。
///
/// 当前注册的 DSH 能力：
/// - `dsh_file_read`：读 DSH 工作区文件
/// - `dsh_file_write`：写 DSH 工作区文件
pub fn register_dsh_capability_contracts() {
    // dsh_file_read: 读文件
    register(CapabilityContract {
        name: "dsh_file_read".to_owned(),
        kind: CapabilityKind::Builtin,
        input_schema: Some(serde_json::json!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "文件路径（相对 DSH 工作区）"
                }
            },
            "required": ["path"]
        })),
        authority: ProcessAuthority::ExternalService,
        description: Some("Read a file from DSH workspace via /api/capability/file.read".to_owned()),
        schema_version: 1,
    });

    // dsh_file_write: 写文件
    register(CapabilityContract {
        name: "dsh_file_write".to_owned(),
        kind: CapabilityKind::Builtin,
        input_schema: Some(serde_json::json!({
            "type": "object",
            "properties": {
                "path": {
                    "type": "string",
                    "description": "文件路径（相对 DSH 工作区）"
                },
                "content": {
                    "type": "string",
                    "description": "文件内容"
                }
            },
            "required": ["path", "content"]
        })),
        authority: ProcessAuthority::ExternalService,
        description: Some("Write a file to DSH workspace via /api/capability/file.write".to_owned()),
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

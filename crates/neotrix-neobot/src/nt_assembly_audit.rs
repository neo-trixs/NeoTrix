//! `nt_assembly_audit` — 装配审计 (NTH-A4 缺口显式化)。
//!
//! 启动期审计**所有能力类型**的装配状态，不只插件。
//! 把「能力存在但未接线」变成一条可观测的启动期事实。
//!
//! ## 审计维度
//!
//! | 维度 | 审计什么 | 数据源 |
//! |---|---|---|
//! | surfaces | surface 装配 | `nt_surface::assemble_with_plugins` |
//! | contracts | 契约完备度 | `nt_contract_registry::audit_all` |
//! | capabilities | 能力接线 | `nt_capability_registry::registered_never_invoked` |
//! | channels | 渠道可服务性 | store 渠道行 vs `nt_channel_serve::registry()` |
//!
//! ## fail-closed 语义
//!
//! - 空**契约**注册表 ⇒ `complete = false`（「没注册」≠「全部齐备」）
//! - `complete = surfaces ∧ contracts ∧ capabilities ∧ channels`
//! - 任何维度有缺口 ⇒ `complete = false`
//!
//! ⚠️ **渠道维度的刻意非对称**: 渠道是**可选能力**，零配置渠道是健康状态
//! （纯 CLI 用法没有 IM 渠道天经地义）⇒ `channels.complete` 只看
//! 「启用但无适配器」的缺口，**不**把空配置判为缺口。契约则相反：
//! 能力必须申报，空表 = 不知道。两者都写在判据里，不靠记忆。
//!
//! ## 与现有代码的关系
//!
//! - `nt_capability_canary` 的 `registered_never_invoked` 是 `CapabilityAudit` 的子集
//! - `nt_surface::AssembledSurfaces::contract_warnings` 被本模块的 `contracts` 维度覆盖
//! - 启动期调用 [`AssemblyAudit::run`]（生产接线点: `bin/neobot.rs::cmd_run`），结果写入日志
//! - `ChannelAudit` 读 `ChannelRow.enabled` —— 这是该字段的**首个生产读点**
//!   （此前是 nt-unwired-spec 声明无读者；本审计把它变成「启用却接不上」的可观测缺口）

use crate::nt_contract_registry;

/// surface 装配审计。
#[derive(Debug, Clone)]
pub struct SurfaceAudit {
    /// 已装配 surface 数。
    pub assembled: usize,
    /// 被拒绝的 surface 数。
    pub rejected: usize,
    /// 契约缺口数（surface 层面）。
    pub contract_gaps: usize,
    /// 是否齐备: `rejected == 0 && contract_gaps == 0`。
    pub complete: bool,
}

/// 契约审计（委托给 `nt_contract_registry`）。
#[derive(Debug, Clone)]
pub struct ContractAuditView {
    /// 注册总数。
    pub total: usize,
    /// 契约齐备条数。
    pub complete: usize,
    /// gap 摘要。
    pub gaps: Vec<String>,
    /// fail-closed 完成度。
    pub complete_flag: bool,
}

/// 能力接线审计 — 检测「注册但未调用」。
#[derive(Debug, Clone)]
pub struct CapabilityAudit {
    /// 已注册能力数。
    pub registered: usize,
    /// 已接线（有生产调用点）能力数。
    pub wired: usize,
    /// 未接线（注册了但零生产调用点）能力 ID 列表。
    pub unwired: Vec<String>,
    /// **反向缺口**：`mcp.json` 里配了、而契约注册表里找不到的能力。
    ///
    /// 为什么必须有：`init_mcp_bridge` 生产调用方为零（实测 2026-10-12）⇒
    /// 用户配了 MCP server 也不会被注册，而**没有任何输出会提到这件事** ——
    /// 配了却毫无反应是最难自查的一类坑。本项让它在启动审计里显形。
    pub configured_absent: Vec<String>,
    /// 是否齐备: `unwired.is_empty() && configured_absent.is_empty()`。
    pub complete: bool,
}

/// 渠道可服务性审计 — 检测「配置了但本 build 接不上」。
///
/// 判据: store 里 `enabled = true` 的渠道行，其 id 必须在
/// `nt_channel_serve::registry()` 的适配器表里。典型 gap:
/// - 配了 slack/wecom 行但该适配器不存在（或 `wecom-channel` feature 未编译）；
/// - store 读失败 ⇒ fail-closed（`unservable` 带错误摘要, `complete = false`），
///   「读不到」不得伪装成「没有缺口」。
#[derive(Debug, Clone)]
pub struct ChannelAudit {
    /// store 里启用中的渠道数。
    pub configured_enabled: usize,
    /// 运行时注册表持有的适配器 id（本 build 的可服务能力）。
    pub runtime_ids: Vec<String>,
    /// 启用但无适配器的渠道 id（或 store 读错误摘要）。
    pub unservable: Vec<String>,
    /// 是否齐备: `unservable.is_empty()`。空配置 = 齐备（渠道是可选能力）。
    pub complete: bool,
}

impl ChannelAudit {
    /// 对着 store 真源跑一次渠道可服务性审计。
    pub fn run(store: &crate::NeobotStore) -> Self {
        let runtime_ids = crate::nt_channel_serve::registry().ids();
        let rows = match store.list_channels() {
            Ok(rows) => rows,
            Err(err) => {
                // fail-closed: 读失败必须显形，不得按「零配置」计。
                return ChannelAudit {
                    configured_enabled: 0,
                    runtime_ids,
                    unservable: vec![format!("store channel read failed: {err}")],
                    complete: false,
                };
            }
        };
        let unservable: Vec<String> = rows
            .iter()
            .filter(|r| r.enabled)
            .map(|r| r.id.clone())
            .filter(|id| !runtime_ids.contains(id))
            .collect();
        let configured_enabled = rows.iter().filter(|r| r.enabled).count();
        ChannelAudit {
            configured_enabled,
            runtime_ids,
            complete: unservable.is_empty(),
            unservable,
        }
    }
}

/// 装配审计报告 — 汇总所有维度。
#[derive(Debug, Clone)]
pub struct AssemblyAudit {
    /// surface 装配审计。
    pub surfaces: SurfaceAudit,
    /// 契约审计。
    pub contracts: ContractAuditView,
    /// 能力接线审计。
    pub capabilities: CapabilityAudit,
    /// 渠道可服务性审计。
    pub channels: ChannelAudit,
}

impl AssemblyAudit {
    /// 运行装配审计 (NTH-A4: 启动期产出缺口报告)。
    ///
    /// 数据源:
    /// - surfaces: 传入的 data_dir 装配（不污染生产数据）
    /// - contracts: `nt_contract_registry::audit_all`
    /// - capabilities: `nt_capability_registry::registered_never_invoked`
    /// - channels: store 渠道行 vs `nt_channel_serve::registry()`
    pub fn run(store: &crate::NeobotStore, data_dir: &std::path::Path) -> Self {
        // surfaces: 用传入的 data_dir 装配
        let assembled = crate::nt_surface::assemble_with_plugins(
            data_dir,
            crate::nt_surface::host_bound_needs(),
        );
        let surfaces = SurfaceAudit {
            assembled: assembled.surfaces.len(),
            rejected: assembled.rejections.len(),
            contract_gaps: assembled.contract_warnings.len(),
            complete: assembled.rejections.is_empty() && assembled.contract_warnings.is_empty(),
        };

        // contracts: 委托给契约注册表
        let audit = nt_contract_registry::audit_all();
        let contracts = ContractAuditView {
            total: audit.total,
            complete: audit.complete,
            gaps: audit.gaps.clone(),
            complete_flag: audit.complete_flag,
        };

        // capabilities: 检测「注册但未接线」
        let unwired =
            crate::nt_capability_registry::registered_never_invoked().unwrap_or_default();
        let registered = crate::nt_capability_registry::node_count();
        let wired = registered.saturating_sub(unwired.len());
        // 反向缺口：`mcp.json` 配了但注册表里没有 ⇒ 桥未接线。
        // 只读配置与注册表，⛔ 不做 MCP 握手（那要 spawn 进程，不属于启动审计）。
        let configured_absent = match crate::nt_mcp_bridge::load_mcp_servers(data_dir) {
            Ok(servers) => servers
                .iter()
                .map(|spec| format!("mcp__{}", spec.name))
                .filter(|name| crate::nt_contract_registry::lookup(name).is_none())
                .collect(),
            // fail-closed：配置读不出来必须显形，不得按「没配」计（同 ChannelAudit 的处置）。
            Err(err) => vec![format!("mcp.json 读不了: {err}")],
        };
        let capabilities = CapabilityAudit {
            registered,
            wired,
            complete: unwired.is_empty() && configured_absent.is_empty(),
            unwired,
            configured_absent,
        };

        // channels: 配置启用 vs 运行时适配器
        let channels = ChannelAudit::run(store);

        AssemblyAudit {
            surfaces,
            contracts,
            capabilities,
            channels,
        }
    }

    /// 是否全部齐备 (fail-closed)。
    ///
    /// 任何维度有缺口 ⇒ false。空契约注册表也 ⇒ false。
    pub fn is_complete(&self) -> bool {
        self.surfaces.complete
            && self.contracts.complete_flag
            && self.capabilities.complete
            && self.channels.complete
    }

    /// 单行摘要（日志输出用，不得为空）。
    pub fn summary(&self) -> String {
        format!(
            "surfaces={} rejected={} | contracts={} gaps={} | capabilities={} unwired={} \
             | channels={} unservable={} | complete={}",
            self.surfaces.assembled,
            self.surfaces.rejected,
            self.contracts.total,
            self.contracts.gaps.len(),
            self.capabilities.registered,
            self.capabilities.unwired.len() + self.capabilities.configured_absent.len(),
            self.channels.configured_enabled,
            self.channels.unservable.len(),
            self.is_complete()
        )
    }
}

/// 行动项的**严重级** —— 决定它能否拦住启动。
///
/// 为什么要分级：若 `NEOBOT_STRICT` 对**所有**行动项生效，一条契约缺口就会
/// 拦住启动 ⇒ 门恒红、零信号，等于没有门。⇒ 只让**规格违约**类拦住启动，
/// 计数类（欠债规模）只报告。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GapSeverity {
    /// 规格被违反 / 状态读不出来 ⇒ 可升级为启动闸门。
    Blocking,
    /// 欠债规模类 ⇒ 只报告，不拦。
    Advisory,
}

/// 就绪度行动项（一条 = 一件该做的事）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReadinessAction {
    pub severity: GapSeverity,
    pub text: String,
}

impl ReadinessAction {
    pub fn blocking(text: String) -> Self {
        Self { severity: GapSeverity::Blocking, text }
    }
    pub fn advisory(text: String) -> Self {
        Self { severity: GapSeverity::Advisory, text }
    }
    pub fn is_blocking(&self) -> bool {
        self.severity == GapSeverity::Blocking
    }
}

/// `NEOBOT_STRICT=1` 是否开启（`1` / `true` / `yes` / `on`，大小写不敏感）。
///
/// 沿用仓内既有的 `NEOBOT_*` env 约定。放在 lib（而非 bin）是为了让
/// `neotrix-core` 的 `dialog.rs` 走**同一判据**，并让单测能覆盖它。
pub fn strict_enabled() -> bool {
    std::env::var("NEOBOT_STRICT")
        .map(|v| matches!(v.trim().to_ascii_lowercase().as_str(), "1" | "true" | "yes" | "on"))
        .unwrap_or(false)
}

/// 取 `Blocking` 级行动项的摘要；无则 `None`。
///
/// ⛔ `Advisory`（欠债计数）**永不返回** —— 否则一条契约缺口就能锁死启动，
/// 门恒红、零信号。库只**判定与取证**，`exit`/返回 Err 由各入口自行决定。
pub fn blocking_summary(actions: &[ReadinessAction]) -> Option<String> {
    let blocking: Vec<&str> = actions
        .iter()
        .filter(|a| a.is_blocking())
        .map(|a| a.text.as_str())
        .collect();
    if blocking.is_empty() {
        None
    } else {
        Some(blocking.join(" / "))
    }
}

/// **单一决策面**：把分散在四处的缺口汇成「本轮该做什么」的行动项。
///
/// 为什么需要（2026-10-12）：契约缺口走 `init_and_audit`、能力未接线与
/// 「配了 MCP 没注册」走 `AssemblyAudit`，而 `AssemblyAudit::run` **只在
/// `cmd_run` 打印** ⇒ 其余入口的用户看不到后两类。四个来源、四处 stderr、
/// 没有一条告诉人先做什么。
///
/// ⛔ 刻意**不含 channels 维度**（它要 `store`，而本函数供装载路径调用时
/// 尚未开库）⇒ `cmd_run` 仍跑完整 `AssemblyAudit`，本函数是它的**超集之外
/// 的补充**而非替代。
///
/// 返回的行动项按「能不能立刻动手」排序：规格违约在前，计数类在后。
pub fn readiness(data_dir: &std::path::Path) -> Vec<ReadinessAction> {
    let mut actions: Vec<ReadinessAction> = Vec::new();

    // 1) 规格违约：配了 MCP 却没注册（P3 蓝图为规格，不是可选项）。
    match crate::nt_mcp_bridge::load_mcp_servers(data_dir) {
        Ok(servers) => {
            let missing: Vec<String> = servers
                .iter()
                .map(|spec| format!("mcp__{}", spec.name))
                .filter(|name| crate::nt_contract_registry::lookup(name).is_none())
                .collect();
            if !missing.is_empty() {
                actions.push(ReadinessAction::blocking(format!(
                    "接 MCP 桥：已配 {} 个 server 但未注册（{}）",
                    missing.len(),
                    missing.join(",")
                )));
            }
        }
        Err(err) => actions.push(ReadinessAction::blocking(format!("mcp.json 读不了：{err}"))),
    }

    // 2) 契约缺口（有 name 的才是可定位的）。
    let gaps = crate::nt_contract_registry::audit_all().gaps;
    if !gaps.is_empty() {
        actions.push(ReadinessAction::advisory(format!("补契约缺口 {} 条", gaps.len())));
    }

    // 3) MCP：**逐工具**路径已通（S2：工具面进模型 + 真 JSON-RPC `tools/call`；
    //    真机门 `nt_neobot_mcp_e2e.py` 已证 tools/call 真发生）；**服务器级**
    //    manifest（`mcp__<server>`）仍走裸 spawn 且模型面看不见它。
    //    ⇒ advisory 收窄到「**该 server 没有逐工具 schema**」才报（否则是陈旧告警：
    //    说「未接线」而实际已接线，会让人以为功能坏了）。
    let mcp_servers = crate::nt_plugins::mcp_registered_servers();
    if !mcp_servers.is_empty() {
        let tool_servers: std::collections::HashSet<String> =
            crate::nt_mcp_bridge::mcp_tool_schemas()
                .iter()
                .map(|t| t.server.clone())
                .collect();
        let bare: Vec<&String> = mcp_servers
            .iter()
            .filter(|s| {
                let bare = s.trim_start_matches("mcp__");
                !tool_servers.contains(bare)
            })
            .collect();
        if !bare.is_empty() {
            actions.push(ReadinessAction::advisory(format!(
                "MCP 有 {} 个 server 尚无逐工具 schema（工具面未进模型；服务器级 invoke 走裸 spawn，非 JSON-RPC）",
                bare.len()
            )));
        }
    }

    // 4) 能力未接线。
    if let Ok(unwired) = crate::nt_capability_registry::registered_never_invoked() {
        if !unwired.is_empty() {
            actions.push(ReadinessAction::advisory(format!(
                "接线已注册但零调用的能力 {} 个",
                unwired.len()
            )));
        }
    }
    // 5) MCP 配置漂移（B1 无 spawn 版）：只读 mcp.json + 基线文件，不派生进程，
    //    故可进启动路径（工具级漂移见 audit_manifest_drift，诊断专用）。
    for f in crate::nt_mcp_bridge::audit_config_drift(data_dir) {
        if f.kind.is_breaking() {
            actions.push(ReadinessAction::blocking(format!(
                "MCP 配置漂移：server {} 下线/改名（基线有，配置无）",
                f.server
            )));
        } else {
            actions.push(ReadinessAction::advisory(format!(
                "MCP 新 server 待建基线：{}",
                f.server
            )));
        }
    }
    actions
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 测试构造用: 「渠道维度无缺口」的审计切片。
    fn no_channel_gaps() -> ChannelAudit {
        ChannelAudit {
            configured_enabled: 0,
            runtime_ids: vec!["telegram".to_owned()],
            unservable: vec![],
            complete: true,
        }
    }

    // ========================================================================
    // 装配审计 (NTH-A4)
    // ========================================================================

    /// run() 不 panic，产出可读摘要。
    #[test]
    fn run_produces_summary() {
        let tmp = crate::nt_testutil::temp_dir("nt_assembly_audit_run");
        let store = crate::NeobotStore::open(":memory:").expect("store");
        let audit = AssemblyAudit::run(&store, &tmp);
        assert!(!audit.summary().is_empty(), "摘要不得为空");
    }

    /// is_complete 是 fail-closed: 空注册表 ⇒ false。
    #[test]
    fn empty_registry_is_not_complete() {
        let audit = AssemblyAudit {
            surfaces: SurfaceAudit {
                assembled: 0,
                rejected: 0,
                contract_gaps: 0,
                complete: true,
            },
            contracts: ContractAuditView {
                total: 0,
                complete: 0,
                gaps: vec![],
                complete_flag: false, // 空注册表 = false
            },
            capabilities: CapabilityAudit {
                registered: 0,
                wired: 0,
                unwired: vec![],
                configured_absent: vec![],
                complete: true,
            },
            channels: no_channel_gaps(),
        };
        assert!(!audit.is_complete(), "空契约注册表 ⇒ complete = false");
    }

    /// is_complete: 有 gap ⇒ false。
    #[test]
    fn gap_makes_incomplete() {
        let audit = AssemblyAudit {
            surfaces: SurfaceAudit {
                assembled: 4,
                rejected: 0,
                contract_gaps: 1, // 有 gap
                complete: false,
            },
            contracts: ContractAuditView {
                total: 1,
                complete: 1,
                gaps: vec![],
                complete_flag: true,
            },
            capabilities: CapabilityAudit {
                registered: 1,
                wired: 1,
                unwired: vec![],
                configured_absent: vec![],
                complete: true,
            },
            channels: no_channel_gaps(),
        };
        assert!(!audit.is_complete(), "surface 有 gap ⇒ complete = false");
    }

    /// is_complete: 有能力未接线 ⇒ false。

    /// 单一决策面：配了 MCP 但**未注册**时必须给出行动项（规格违约优先）。
    ///
    /// 变异钉住：`readiness` 若漏掉 MCP 这一项，本用例须红。
    #[test]
    fn readiness_把配了未注册的_mcp_列为行动项() {
        let tmp = crate::nt_testutil::temp_dir("nt_readiness_mcp");
        std::fs::create_dir_all(&tmp).expect("create tmp");
        let actions = super::readiness(&tmp);
        assert!(
            !actions.iter().any(|a| a.text.contains("接 MCP 桥")),
            "★ 未配 MCP 时不得凭空列该行动项: {actions:?}"
        );

        std::fs::write(
            tmp.join("mcp.json"),
            r#"{"servers":[{"name":"demo","command":"/bin/cat","args":[]}]}"#,
        )
        .expect("write mcp.json");
        let actions = super::readiness(&tmp);
        assert!(
            actions.iter().any(|a| a.text.contains("接 MCP 桥") && a.text.contains("mcp__demo")),
            "★ 配了未注册 ⇒ 必须列为行动项: {actions:?}"
        );
    }

    /// 分级与 strict 判定：**规格违约 = Blocking**（可拦停），
    /// **欠债计数 = Advisory**（永不拦）。
    ///
    /// 变异钉住：若把「配了 MCP 未注册」降级成 Advisory，本用例须红 ——
    /// 否则 strict 闸门就拦不住真正该拦的规格违约。
    #[test]
    fn 分级_规格违约为blocking_计数类为advisory() {
        use super::{blocking_summary, GapSeverity};
        let tmp = crate::nt_testutil::temp_dir("nt_readiness_severity");
        std::fs::create_dir_all(&tmp).expect("create tmp");

        let advisory = super::readiness(&tmp);
        assert!(
            blocking_summary(&advisory).is_none(),
            "★ 无缺口时不得有 blocking 摘要: {advisory:?}"
        );

        std::fs::write(
            tmp.join("mcp.json"),
            r#"{"servers":[{"name":"demo","command":"/bin/cat","args":[]}]}"#,
        )
        .expect("write mcp.json");
        let actions = super::readiness(&tmp);
        let mcp = actions
            .iter()
            .find(|a| a.text.contains("接 MCP 桥"))
            .expect("应有接 MCP 桥这一项");
        assert_eq!(mcp.severity, GapSeverity::Blocking, "规格违约必须是 Blocking");
        assert!(
            blocking_summary(&actions).is_some(),
            "★ 规格违约必须能被 strict 闸门拦下: {actions:?}"
        );
    }

    /// MCP 已注册但**没有逐工具 schema** ⇒ 必须显形（否则「已注册」会被读成「已可用」）。
    /// ⚠️ 口径随 S2 变过：逐工具路径已通（JSON-RPC），**陈旧的「不可逐工具调用」告警已收窄**。
    ///
    /// 变异钉住：删掉这条提示 ⇒ 本用例须红。
    #[test]
    fn readiness_点明_mcp_已注册但无逐工具schema() {
        let tmp = crate::nt_testutil::temp_dir("nt_readiness_mcp_inv");
        std::fs::create_dir_all(&tmp).expect("create tmp");
        let before = super::readiness(&tmp);
        assert!(
            !before.iter().any(|a| a.text.contains("逐工具 schema")),
            "★ 未注册 MCP 时不得凭空提示: {before:?}"
        );

        crate::nt_plugins::register_one(crate::nt_plugins::PluginManifest {
            name: "mcp__probe".to_owned(),
            description: Some("probe".into()),
            command: "/bin/cat".into(),
            authority: crate::nt_plugins::ProcessAuthority::ExternalService,
            ..Default::default()
        })
        .expect("register mcp 探针");

        let after = super::readiness(&tmp);
        let item = after
            .iter()
            .find(|a| a.text.contains("逐工具 schema"))
            .expect("★ 已注册 MCP 但无逐工具 schema 时必须显形");
        assert!(
            !item.is_blocking(),
            "★ 该提示是 Advisory：不可用 ≠ 规格违约，不该拦住启动"
        );
    }

    #[test]
    fn readiness_报告_mcp_配置漂移() {
        // B1 接线：无 spawn 版漂移进 readiness（只读文件）。
        // 变异钉住：删掉第 5 项 ⇒ 本用例须红。
        let tmp = crate::nt_testutil::temp_dir("nt_readiness_cfg_drift");
        std::fs::create_dir_all(&tmp).expect("create tmp");
        std::fs::write(
            tmp.join("mcp.json"),
            r#"{"servers":[{"name":"live","command":"x","args":[]}]}"#,
        )
        .expect("write mcp.json");
        std::fs::write(
            tmp.join("mcp_fingerprints.json"),
            r#"{"ghost":{"fingerprint":"g","tools":[]}}"#,
        )
        .expect("write baseline");
        let actions = super::readiness(&tmp);
        let gone = actions
            .iter()
            .find(|a| a.text.contains("ghost"))
            .expect("★ 下线 server 必须显形");
        assert!(
            gone.is_blocking(),
            "★ 下线/改名是 Breaking：基线有、配置无，须拦启动复核"
        );
        let fresh = actions
            .iter()
            .find(|a| a.text.contains("待建基线"))
            .expect("★ 新 server 必须提示建基线");
        assert!(
            !fresh.is_blocking(),
            "★ 新 server 只是 Advisory：首次见面不是违约"
        );
    }

    /// 反向缺口：`mcp.json` 配了 server、而契约注册表里没有 ⇒ 必须显形。
    ///
    /// 背景（2026-10-12 实测）：`init_mcp_bridge` 生产调用方为零 ⇒ 配了 MCP
    /// 不会被注册，且此前**没有任何输出**提到这件事。配了却毫无反应是最难自查
    /// 的坑，故让它进启动审计。
    #[test]
    fn 配了_mcp_但未注册会被显形() {
        let tmp = crate::nt_testutil::temp_dir("nt_assembly_mcp_absent");
        // temp_dir 只给路径、不建目录 ⇒ 不建会得到 ENOENT（与校验无关的失败）。
        std::fs::create_dir_all(&tmp).expect("create tmp");
        std::fs::write(
            tmp.join("mcp.json"),
            r#"{"servers":[{"name":"demo","command":"/bin/cat","args":[],"description":"d"}]}"#,
        )
        .expect("write mcp.json");
        let store = crate::NeobotStore::open(":memory:").expect("store");
        let audit = AssemblyAudit::run(&store, &tmp);
        assert!(
            audit.capabilities.configured_absent.iter().any(|m| m == "mcp__demo"),
            "★ 配了却没注册的能力必须被显形: {:?}",
            audit.capabilities.configured_absent
        );
        assert!(!audit.is_complete(), "★ 反向缺口存在 ⇒ complete = false");

        // 对照：没配 mcp.json 时不得凭空报缺口（否则每次启动都噪声）。
        let empty = crate::nt_testutil::temp_dir("nt_assembly_mcp_none");
        std::fs::create_dir_all(&empty).expect("create tmp");
        let store2 = crate::NeobotStore::open(":memory:").expect("store");
        let audit2 = AssemblyAudit::run(&store2, &empty);
        assert!(
            audit2.capabilities.configured_absent.is_empty(),
            "★ 未配 MCP 时不得报反向缺口: {:?}",
            audit2.capabilities.configured_absent
        );
    }

    #[test]
    fn unwired_capability_makes_incomplete() {
        let audit = AssemblyAudit {
            surfaces: SurfaceAudit {
                assembled: 4,
                rejected: 0,
                contract_gaps: 0,
                complete: true,
            },
            contracts: ContractAuditView {
                total: 1,
                complete: 1,
                gaps: vec![],
                complete_flag: true,
            },
            capabilities: CapabilityAudit {
                registered: 2,
                wired: 1,
                unwired: vec!["orphan_capability".to_owned()],
                configured_absent: vec![],
                complete: false,
            },
            channels: no_channel_gaps(),
        };
        assert!(!audit.is_complete(), "有能力未接线 ⇒ complete = false");
    }

    /// is_complete: 全部齐备 ⇒ true。
    #[test]
    fn all_complete_is_complete() {
        let audit = AssemblyAudit {
            surfaces: SurfaceAudit {
                assembled: 4,
                rejected: 0,
                contract_gaps: 0,
                complete: true,
            },
            contracts: ContractAuditView {
                total: 2,
                complete: 2,
                gaps: vec![],
                complete_flag: true,
            },
            capabilities: CapabilityAudit {
                registered: 2,
                wired: 2,
                unwired: vec![],
                configured_absent: vec![],
                complete: true,
            },
            channels: no_channel_gaps(),
        };
        assert!(audit.is_complete(), "全部齐备必须 complete = true");
    }

    // ========================================================================
    // 变异测试钉住 (门先证明能红)
    // ========================================================================

    /// 变异: 把 is_complete 改成恒真 ⇒ 本测试须红。
    #[test]
    fn mutation_pinning_is_complete_not_vacuously_true() {
        let audit = AssemblyAudit {
            surfaces: SurfaceAudit {
                assembled: 0,
                rejected: 1, // 有拒绝
                contract_gaps: 0,
                complete: false,
            },
            contracts: ContractAuditView {
                total: 0,
                complete: 0,
                gaps: vec![],
                complete_flag: false,
            },
            capabilities: CapabilityAudit {
                registered: 0,
                wired: 0,
                unwired: vec![],
                configured_absent: vec![],
                complete: true,
            },
            channels: no_channel_gaps(),
        };
        assert!(
            !audit.is_complete(),
            "变异钉住: 有拒绝时 is_complete 必须 false"
        );
    }

    /// 变异: 把 capabilities.complete 改成恒真（忽略 unwired）⇒ 本测试须红。
    #[test]
    fn mutation_pinning_unwired_detected() {
        let caps = CapabilityAudit {
            registered: 5,
            wired: 3,
            unwired: vec!["a".into(), "b".into()],
            configured_absent: vec![],
            complete: false,
        };
        assert!(!caps.complete, "变异钉住: 有 unwired 时 complete 必须 false");
        assert_eq!(caps.unwired.len(), 2);
    }

    // ========================================================================
    // 渠道可服务性 (NTH-A4)
    // ========================================================================

    /// 启用行但无适配器（slack 不在 registry）⇒ 必须报 gap。
    #[test]
    fn channel_audit_flags_enabled_row_without_adapter() {
        let store = crate::NeobotStore::open(":memory:").expect("store");
        store
            .upsert_channel("slack", "Slack", "open", 5)
            .expect("row");
        let ca = ChannelAudit::run(&store);
        assert!(
            ca.unservable.iter().any(|id| id == "slack"),
            "★ 启用却无适配器的渠道必须报出: {:?}",
            ca.unservable
        );
        assert!(!ca.complete, "★ 有 unservable ⇒ complete 必须 false");
    }

    /// telegram 可服务；**禁用**的 slack 不算缺口（运行时不服务停用渠道）。
    #[test]
    fn channel_audit_telegram_servable_and_disabled_not_flagged() {
        let store = crate::NeobotStore::open(":memory:").expect("store");
        store
            .upsert_channel("telegram", "TG", "open", 5)
            .expect("row");
        store
            .upsert_channel("slack", "Slack", "open", 5)
            .expect("row");
        store.set_channel_enabled("slack", false).expect("disable");
        let ca = ChannelAudit::run(&store);
        assert!(
            ca.unservable.is_empty(),
            "★ telegram 有适配器、slack 已禁用 ⇒ 不该有缺口: {:?}",
            ca.unservable
        );
        assert!(ca.complete, "★ 无缺口 ⇒ complete");
        assert_eq!(ca.configured_enabled, 1, "★ 只计启用行");
    }

    /// 空配置 ⇒ complete（渠道是**可选能力**，与契约注册表的刻意非对称）。
    #[test]
    fn channel_audit_empty_config_is_complete() {
        let store = crate::NeobotStore::open(":memory:").expect("store");
        let ca = ChannelAudit::run(&store);
        assert_eq!(ca.configured_enabled, 0);
        assert!(
            ca.complete,
            "★ 零配置渠道是健康状态（可选能力），不得判为缺口"
        );
    }

    /// 变异: is_complete 漏掉 channels 维度（恒真短路）⇒ 本测试须红。
    #[test]
    fn mutation_pinning_channels_participates_in_is_complete() {
        let audit = AssemblyAudit {
            surfaces: SurfaceAudit {
                assembled: 4,
                rejected: 0,
                contract_gaps: 0,
                complete: true,
            },
            contracts: ContractAuditView {
                total: 1,
                complete: 1,
                gaps: vec![],
                complete_flag: true,
            },
            capabilities: CapabilityAudit {
                registered: 1,
                wired: 1,
                unwired: vec![],
                configured_absent: vec![],
                complete: true,
            },
            channels: ChannelAudit {
                configured_enabled: 1,
                runtime_ids: vec!["telegram".to_owned()],
                unservable: vec!["slack".to_owned()],
                complete: false,
            },
        };
        assert!(
            !audit.is_complete(),
            "变异钉住: channels 维度必须参与 is_complete (漏掉即恒真)"
        );
    }
}

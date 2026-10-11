//! `nt_dispatch_spine` — 单一派遣脊柱 (NTH-A2)。
//!
//! 把散落在 `nt_agent::execute_tool` 的派遣逻辑收敛为**一个可审计的入口**，
//! 并为每个结果标注**取得边界**（`EvidenceAuthority`，NTH-A3）。
//!
//! ## 设计判据 (NTH-A2)
//!
//! 所有能力调用（builtin / plugin / MCP）必须流经 [`DispatchSpine::dispatch`]，
//! 不允许旁路。派遣路径唯一 ⇒ 可审计、可测试、可替换。
//!
//! ## strangler-fig 策略
//!
//! 本模块**不替换** `nt_agent::TOOL_ROUTES`，而是**包装**它：
//! - 契约检查（NTH-A1）在派遣前执行
//! - 权威标注（NTH-A3）在派遣后附加
//! - 执行语义不变（零行为变化）
//!
//! ## 权威标注表
//!
//! | 工具 | 权威 | 理由 |
//! |---|---|---|
//! | `bash` | `ControlledReplay` | 在受控环境执行命令 |
//! | `read_file` / `write_file` / `edit_file` | `ShippedArtifact` | 只读/写本地文件 |
//! | `read_image` | `ShippedArtifact` | 只读本地图像 |
//! | `web_search` / `web_fetch` | `ExternalService` | 触达真实外部网络 |
//! | `computer_act` | `ControlledReplay` | 在受控环境执行计算机操作 |
//! | `pdf_ground_text` | `ShippedArtifact` | 只读本地 PDF |
//! | `qwen_mm_*` | `ExternalService` | MCP server 结果来自外部边界 |
//! | `capability_invoke` | `ControlledReplay` | 在受控环境调用能力树 |
//! | `sidebar_open` | `ShippedArtifact` | 只读 UI 操作 |
//! | `set_turn_status` | `ShippedArtifact` | 只写本地状态 |
//! | plugin (子进程) | `manifest.authority` | 由插件清单声明 |
//! | 未知工具 | `Undeclared` | 不知道 = 不声明 |

use crate::nt_error::NtBotError;
use crate::nt_plugins::ProcessAuthority;
use crate::nt_types::{ToolCall, ToolResult};

/// 派遣请求 — 封装一次工具调用的全部输入。
pub struct DispatchRequest<'a> {
    /// 工具调用（名字 + 参数）。
    pub call: &'a ToolCall,
}

/// 派遣结果 — 携带权威边界 (NTH-A3)。
///
/// 泛型 `T`: 执行结果类型。可以是 `ToolResult`（纯文本工具）
/// 或调用方自己的包装类型（如含 image 的 `ToolOutcome`）。
#[derive(Debug)]
pub struct DispatchOutcome<T> {
    /// 工具执行结果。
    pub result: T,
    /// 结果的取得边界。
    pub authority: ProcessAuthority,
    /// 契约缺口（如果有）— 诚实记录，不阻断调用。
    pub contract_gap: Option<String>,
}

/// 为 builtin 工具标注取得边界 (NTH-A3)。
///
/// ⚠️ 这张表是**权威声明**，不是装饰。改任何一行都必须同步改
/// 上方模块文档的权威标注表，且必须有对应的测试钉住。
pub fn authority_for_builtin(tool_name: &str) -> ProcessAuthority {
    match tool_name {
        "bash" => ProcessAuthority::ControlledReplay,
        "read_file" | "write_file" | "edit_file" | "read_image" => {
            ProcessAuthority::ShippedArtifact
        }
        "web_search" | "web_fetch" => ProcessAuthority::ExternalService,
        "computer_act" => ProcessAuthority::ControlledReplay,
        "pdf_ground_text" => ProcessAuthority::ShippedArtifact,
        "qwen_mm_info" | "qwen_mm_video" | "qwen_mm_visualize" | "qwen_mm_save_view" => {
            ProcessAuthority::ExternalService
        }
        "capability_invoke" => ProcessAuthority::ControlledReplay,
        "sidebar_open" => ProcessAuthority::ShippedArtifact,
        "set_turn_status" => ProcessAuthority::ShippedArtifact,
        // 未知 builtin ⇒ 诚实标 Undeclared（「不知道」不冒充「知道」）
        _ => ProcessAuthority::Undeclared,
    }
}

/// 为一次工具调用查询契约缺口 (NTH-A1)。
///
/// 返回 `Some(gap_summary)` 如果该能力在契约注册表里有 blocking 缺口。
/// 返回 `None` 如果: 未注册（= 尚未申报契约）或 已注册且契约齐备。
///
/// ⚠️ 未注册 ≠ 契约齐备。未注册是「还没申报」，齐备是「申报了且无缺口」。
/// 两者都不阻断调用（NTH-A1: 契约缺口不阻断加载），但 gap 必须被记录。
pub fn contract_gap_for(tool_name: &str) -> Option<String> {
    let audit = crate::nt_contract_registry::audit_all();
    audit
        .gaps
        .iter()
        .find(|g| g.starts_with(tool_name) || g.contains(&format!("{} ", tool_name)))
        .cloned()
}

/// 单一派遣脊柱 — 所有能力调用的唯一入口。
///
/// ## 用法
///
/// ```ignore
/// let outcome = DispatchSpine::dispatch(&call, |call| {
///     // 实际执行逻辑 (现有 TOOL_ROUTES + plugin fallback)
///     execute_via_routes(call)
/// })?;
/// // outcome.authority 是结果的取得边界
/// // outcome.contract_gap 是契约缺口 (如果有)
/// ```
pub struct DispatchSpine;

impl DispatchSpine {
    /// 唯一派遣入口 (NTH-A2)。
    ///
    /// 流程:
    /// ① 契约检查: 查询契约注册表，记录 gap（不阻断）
    /// ② 执行: 调用传入的 `execute` 闭包（现有路由逻辑）
    /// ③ 权威标注: 为结果附加取得边界 (NTH-A3)
    /// ④ 返回: `DispatchOutcome`（结果 + 权威 + 契约缺口）
    ///
    /// 泛型 `T`: 执行闭包的返回类型。可以是 `ToolResult`（纯文本工具）
    /// 或调用方自己的包装类型（如含 image 的 `ToolOutcome`）。
    pub fn dispatch<F, T>(call: &ToolCall, execute: F) -> Result<DispatchOutcome<T>, NtBotError>
    where
        F: FnOnce(&ToolCall) -> Result<T, NtBotError>,
    {
        // ① 契约检查 (NTH-A1): 记录 gap，不阻断
        let gap = contract_gap_for(call.name.as_str());

        // ② 执行: 调用传入的闭包（现有路由逻辑）
        let result = execute(call)?;

        // ③ 权威标注 (NTH-A3)
        let authority = if crate::nt_plugins::is_registered(call.name.as_str()) {
            // 插件: 权威由清单声明
            crate::nt_plugins::lookup(call.name.as_str())
                .map(|m| m.authority)
                .unwrap_or(ProcessAuthority::Undeclared)
        } else {
            // builtin: 权威由标注表声明
            authority_for_builtin(call.name.as_str())
        };

        // ④ 返回
        Ok(DispatchOutcome {
            result,
            authority,
            contract_gap: gap,
        })
    }

    /// 无闭包版本 — 只做契约检查 + 权威标注，不执行。
    ///
    /// 供测试与审计使用。
    pub fn annotate_only(call: &ToolCall) -> (ProcessAuthority, Option<String>) {
        let gap = contract_gap_for(call.name.as_str());
        let authority = if crate::nt_plugins::is_registered(call.name.as_str()) {
            crate::nt_plugins::lookup(call.name.as_str())
                .map(|m| m.authority)
                .unwrap_or(ProcessAuthority::Undeclared)
        } else {
            authority_for_builtin(call.name.as_str())
        };
        (authority, gap)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nt_types::ToolCall;

    fn call(name: &str) -> ToolCall {
        ToolCall {
            id: "test".to_owned(),
            name: crate::nt_types::ToolName::parse(name),
            args: serde_json::json!({}),
        }
    }

    // ========================================================================
    // 权威标注表 (NTH-A3)
    // ========================================================================

    /// bash ⇒ ControlledReplay。
    #[test]
    fn bash_is_controlled_replay() {
        assert_eq!(
            authority_for_builtin("bash"),
            ProcessAuthority::ControlledReplay
        );
    }

    /// read_file / write_file / edit_file / read_image ⇒ ShippedArtifact。
    #[test]
    fn fs_tools_are_shipped_artifact() {
        for t in ["read_file", "write_file", "edit_file", "read_image"] {
            assert_eq!(
                authority_for_builtin(t),
                ProcessAuthority::ShippedArtifact,
                "{t} 必须是 ShippedArtifact"
            );
        }
    }

    /// web_search / web_fetch ⇒ ExternalService。
    #[test]
    fn web_tools_are_external_service() {
        for t in ["web_search", "web_fetch"] {
            assert_eq!(
                authority_for_builtin(t),
                ProcessAuthority::ExternalService,
                "{t} 必须是 ExternalService"
            );
        }
    }

    /// 未知 builtin ⇒ Undeclared（诚实标注）。
    #[test]
    fn unknown_builtin_is_undeclared() {
        assert_eq!(
            authority_for_builtin("totally_unknown_tool"),
            ProcessAuthority::Undeclared
        );
    }

    // ========================================================================
    // 派遣脊柱 (NTH-A2)
    // ========================================================================

    /// dispatch 正确标注权威 + 透传结果。
    #[test]
    fn dispatch_annotates_authority() {
        let c = call("bash");
        let outcome = DispatchSpine::dispatch(&c, |_| {
            Ok(ToolResult {
                ok: true,
                output: "ok".to_owned(),
                truncated: false,
            })
        })
        .expect("dispatch");
        assert_eq!(outcome.authority, ProcessAuthority::ControlledReplay);
        assert!(outcome.result.ok);
        assert_eq!(outcome.result.output, "ok");
    }

    /// dispatch 透传执行错误（不吞错误）。
    #[test]
    fn dispatch_propagates_error() {
        let c = call("bash");
        let result: Result<DispatchOutcome<ToolResult>, _> =
            DispatchSpine::dispatch(&c, |_| Err(NtBotError::Invalid("boom".to_owned())));
        assert!(result.is_err());
    }

    /// dispatch 泛型: 透传自定义返回类型。
    #[test]
    fn dispatch_generic_passthrough() {
        #[derive(Debug)]
        struct CustomOutcome {
            value: i32,
        }
        let c = call("bash");
        let outcome = DispatchSpine::dispatch(&c, |_| {
            Ok(CustomOutcome { value: 42 })
        })
        .expect("dispatch");
        assert_eq!(outcome.result.value, 42);
        assert_eq!(outcome.authority, ProcessAuthority::ControlledReplay);
    }

    /// annotate_only 不执行，只返回权威 + gap。
    #[test]
    fn annotate_only_no_execution() {
        let (auth, gap) = DispatchSpine::annotate_only(&call("read_file"));
        assert_eq!(auth, ProcessAuthority::ShippedArtifact);
        // gap 可能是 Some 或 None（取决于注册表状态），但不 panic
        let _ = gap;
    }

    // ========================================================================
    // 变异测试钉住 (门先证明能红)
    // ========================================================================

    /// 变异: 把 bash 权威改成 Undeclared ⇒ 本测试须红。
    #[test]
    fn mutation_pinning_authority_table() {
        // 这张表是权威声明，每一行都必须被钉住
        assert_ne!(
            authority_for_builtin("bash"),
            ProcessAuthority::Undeclared,
            "变异钉住: bash 不得是 Undeclared"
        );
        assert_ne!(
            authority_for_builtin("web_fetch"),
            ProcessAuthority::Undeclared,
            "变异钉住: web_fetch 不得是 Undeclared"
        );
        assert_ne!(
            authority_for_builtin("read_file"),
            ProcessAuthority::Undeclared,
            "变异钉住: read_file 不得是 Undeclared"
        );
    }

    /// 变异: dispatch 不透传结果 ⇒ 本测试须红。
    #[test]
    fn mutation_pinning_dispatch_passthrough() {
        let c = call("bash");
        let outcome = DispatchSpine::dispatch(&c, |_| {
            Ok(ToolResult {
                ok: false,
                output: "failed".to_owned(),
                truncated: true,
            })
        })
        .expect("dispatch");
        assert!(!outcome.result.ok, "变异钉住: dispatch 必须透传 ok=false");
        assert_eq!(outcome.result.output, "failed");
        assert!(outcome.result.truncated);
    }
}

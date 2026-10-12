//! # office 插件能力 —— 唯一的 office 能力面（单后端）
//!
//! 本模块是 `nt_file_ability` 里 **office 文档能力的唯一门面**：一个
//! [`OfficePluginCapability`]（唯一的 `UnifiedCapability`），后端是
//! [`super::nt_genoffice`]（genOffice 文档引擎）。
//!
//! # 为什么只有 genoffice 一个后端（2026-10-12 收口）
//!
//! 本会话曾评估过 `storytold/wordcraft` 作为第二个渲染后端，并短暂实现了
//! 「后端链」。经实测对照，**换用/保留 wordcraft 是错的**，理由是格式覆盖：
//!
//! | 引擎 | docx | xlsx | pptx | 结论 |
//! |---|---|---|---|---|
//! | genoffice | ✓ | ✓ | ✓ | **覆盖 Office 六格式** |
//! | wordcraft | ✓ | ✗ | ✗ | **只有文稿类，无表格/幻灯引擎** |
//!
//! `nt_file_ability` 的 `excel/`（`MergeSchema`/`PRICE_TABLE_SCHEMA`）、
//! `merge/`（pptx 拼接）、`visual/`（Slide 提示）都依赖 xlsx/pptx ⇒
//! 换 wordcraft 会**丢掉两个格式域**。⇒ 保留 genoffice，删除 wordcraft 后端。
//!
//! # 已知的上游渲染缺陷（不靠加后端掩盖，留档）
//!
//! 实测 genOffice `render` **忽略强制分页**且静默报绿：含 N 个
//! `<w:br w:type="page"/>` 的 docx（N=2/5/10），它都只出 **1** 张 PNG 并返回
//! `status: ok`；同一批文档 wordcraft 判对 2/5/10 页，13 页长文档 wordcraft 出 13
//! 张而 genoffice 出 11 张。
//!
//! ⛔ 这是**上游缺陷**，正确的处理是**记录并向上游反馈**，而**不是**为此在本仓引入
//! 第二个引擎 —— 那会让「一套 office 能力」变成两套并排能力面（同名 op 载荷不同形、
//! 覆盖不同格式），正是本仓明令避免的冗余。本仓的处理：能力面只有一个后端，
//! 缺陷如实记在此处，供需要精确分页的场景另选工具。

use std::collections::HashMap;

use super::nt_genoffice;
use crate::l0_substrate::nt_core_capability_types as core_cap;

/// office 插件能力（**唯一**的 office `UnifiedCapability`，后端 = genOffice）。
///
/// 输入 `CapabilityInput::Kv`，键：
/// - `op`：见 [`office_ops`]（覆盖 genOffice 全部 18 个本地文档 op）；
/// - 其余键按 genoffice 的 CLI 键名（`path`/`input`/`to`/`out`/`type`/`from`/
///   `ops`/`spec`/`outline`/`sheet`/`range`/`page`/`scale`/`dry_run`/`cells`/
///   `formats`/`units`/`slide`/`template`/`data`/`strict`/`domain`/`group`）。
///
/// 输出 `CapabilityOutput::Kv`：`{"stdout": <genoffice JSON 字符串>, "backend": "genoffice"}`。
pub struct OfficePluginCapability;

impl OfficePluginCapability {
    pub fn new() -> Self {
        Self
    }
}

impl Default for OfficePluginCapability {
    fn default() -> Self {
        Self::new()
    }
}

/// 全部可派发 op 名（= genOffice 的本地文档能力面，唯一真源在 `nt_genoffice`）。
pub fn office_ops() -> Vec<&'static str> {
    nt_genoffice::genoffice_ops()
}

impl core_cap::UnifiedCapability for OfficePluginCapability {
    fn meta(&self) -> core_cap::CapabilityMeta {
        core_cap::CapabilityMeta {
            id: "nt-file-office".to_string(),
            name: "Office Document Plugin (genoffice)".to_string(),
            layer: core_cap::Layer::L1Action,
            domain: core_cap::Domain::NtFileAbility,
            version: "3.0.0".to_string(),
            description: "office 文档能力（docx/xlsx/pptx/pdf/markdown/html 读写转渲染），genOffice 引擎，外部二进制适配，AI 已移除、由 NeoTrix 核心编排"
                .to_string(),
            tags: vec![
                "office".to_string(),
                "docx".to_string(),
                "xlsx".to_string(),
                "pptx".to_string(),
                "pdf".to_string(),
                "markdown".to_string(),
                "html".to_string(),
            ],
            // ⛔ 状态必须说真话：genoffice 二进制没装 ⇒ 报 Healthy 就是「报 PASS 却不可能通过」
            status: if nt_genoffice::genoffice_available() {
                core_cap::CapabilityStatus::Healthy
            } else {
                core_cap::CapabilityStatus::Degraded
            },
            metrics: core_cap::CapabilityMetrics::default(),
            cost_weight: 0.0,
            priority: 1.0,
        }
    }

    fn health(&self) -> core_cap::CapabilityHealth {
        core_cap::CapabilityHealth {
            state: if nt_genoffice::genoffice_available() {
                core_cap::CapabilityState::Healthy
            } else {
                core_cap::CapabilityState::Disabled
            },
            success_rate: 1.0,
            avg_latency_ms: 0.0,
            last_called: None,
            call_count: 0,
        }
    }

    fn execute(
        &self,
        input: core_cap::CapabilityInput,
    ) -> Result<core_cap::CapabilityOutput, core_cap::CapabilityError> {
        use core_cap::UnifiedCapability as _;
        let map = match input {
            core_cap::CapabilityInput::Kv(m) => m,
            other => {
                return Err(core_cap::CapabilityError::UnsupportedInput(format!(
                    "expected Kv input, got {other:?}"
                )))
            }
        };
        let op = map.get("op").cloned().unwrap_or_default();
        // 单后端 ⇒ 直接走 genoffice 派发（无链、无回落、无额外抽象层）。
        // 未知 op / 缺必需 key 一律在此 fail-closed（不进 subprocess）。
        let args = nt_genoffice::genoffice_build_args(&op, &map)
            .map_err(|e| core_cap::CapabilityError::UnsupportedInput(e.to_string()))?;
        let borrowed: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
        let value = nt_genoffice::run_genoffice_json(&borrowed)
            .map_err(|e| core_cap::CapabilityError::ExecutionFailed(e.to_string()))?;

        let mut m: HashMap<String, String> = HashMap::new();
        m.insert("stdout".to_string(), value.to_string());
        m.insert("backend".to_string(), "genoffice".to_string());
        Ok(core_cap::CapabilityOutput::Kv(m))
    }

    fn supports(&self, input: &core_cap::CapabilityInput) -> bool {
        matches!(input, core_cap::CapabilityInput::Kv(m) if m.contains_key("op"))
    }
}

// ─── 测试 ────────────────────────────────────────────────────────────────

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn office_ops与genoffice能力面一致() {
        // 唯一真源在 genoffice ⇒ 本门面不得另立一份名单
        assert_eq!(office_ops(), nt_genoffice::genoffice_ops());
        assert_eq!(office_ops().len(), 18, "genoffice 本地能力面应为 18 op");
    }

    #[test]
    fn 能力元数据自洽且说真话() {
        use core_cap::UnifiedCapability as _;
        let cap = OfficePluginCapability::new();
        let m = cap.meta();
        assert_eq!(m.id, "nt-file-office");
        assert_eq!(m.domain, core_cap::Domain::NtFileAbility);
        assert!(m.tags.iter().any(|t| t == "office"));
        // ⛔ 状态必须与实际可用性一致，不能恒为 Healthy
        let healthy = matches!(m.status, core_cap::CapabilityStatus::Healthy);
        assert_eq!(
            healthy,
            nt_genoffice::genoffice_available(),
            "meta.status 必须说真话"
        );
    }

    #[test]
    fn health随二进制可用性() {
        use core_cap::UnifiedCapability as _;
        let cap = OfficePluginCapability::new();
        let state = cap.health().state;
        assert_eq!(
            matches!(state, core_cap::CapabilityState::Healthy),
            nt_genoffice::genoffice_available(),
            "health 必须与实际可用性一致"
        );
    }

    #[test]
    fn supports_requires_op_key() {
        use core_cap::UnifiedCapability as _;
        let cap = OfficePluginCapability::new();
        let mut kv = HashMap::new();
        kv.insert("op".to_string(), "info".to_string());
        assert!(cap.supports(&core_cap::CapabilityInput::Kv(kv)));
        assert!(!cap.supports(&core_cap::CapabilityInput::Kv(HashMap::new())));
        assert!(!cap.supports(&core_cap::CapabilityInput::Text("x".into())));
    }

    #[test]
    fn execute拒绝非Kv输入() {
        use core_cap::UnifiedCapability as _;
        let cap = OfficePluginCapability::new();
        assert!(cap
            .execute(core_cap::CapabilityInput::Text("hi".into()))
            .is_err());
    }

    #[test]
    fn execute未知op被拒() {
        use core_cap::UnifiedCapability as _;
        let cap = OfficePluginCapability::new();
        let mut kv = HashMap::new();
        kv.insert("op".to_string(), "does_not_exist".to_string());
        assert!(cap.execute(core_cap::CapabilityInput::Kv(kv)).is_err());
    }

    #[test]
    fn 平行实现面不得进能力表() {
        // wordcraft 的 `run`（460 条编辑命令）已随第二后端一并移除；
        // 断言它们**不**出现在能力面里（棘轮，防回归引入）。
        for forbidden in ["run", "run_commands", "commands", "inspect", "text", "mcp"] {
            assert!(
                !office_ops().contains(&forbidden),
                "`{forbidden}` 不属于本能力面（第二后端已移除）"
            );
        }
    }
}

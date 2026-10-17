//! # 跨节点适配器层 (Evolution Node Adapter)
//!
//! 定义 `EvolutionNodeAdapter` trait，让 core / neobot / 前端 / MCP / 外部吸收等
//! 各节点能够将本地信号转换为 `UnifiedEvolutionProposal`，并执行分配给该节点的
//! 进化建议。所有节点通过此统一接口接入跨节点进化建议系统。

use crate::l6_meta::nt_core_self::nt_unified_evolution::{
    ExecutionResult, ExecutionResultStatus, ProposalSource, ProposalType, UnifiedEvolutionProposal,
};
use crate::l6_meta::nt_core_self::nt_unified_evolution::now_ts;

/// 跨节点适配器 trait
///
/// 每个节点实现此 trait 即可接入统一进化建议系统：
/// - `collect_signals()`：把本节点的本地信号转换为建议，提交到建议池
/// - `execute_proposal()`：执行调度器分发给该节点的建议
/// - `verify_result()`：验证执行结果，决定是否算成功
pub trait EvolutionNodeAdapter: Send + Sync {
    /// 节点唯一标识（用于审计与 evidence 追踪）
    fn node_id(&self) -> &str;

    /// 收集本节点的本地信号，转换为进化建议
    /// 诚实空态：无信号时返回空 Vec，不编造伪需求
    fn collect_signals(&self) -> Vec<UnifiedEvolutionProposal>;

    /// 执行一条分配给本节点的进化建议
    fn execute_proposal(&self, proposal: &UnifiedEvolutionProposal) -> ExecutionResult;

    /// 验证执行结果，返回是否通过验证
    fn verify_result(&self, result: &ExecutionResult) -> bool;
}

/// 执行结果构造器的快捷帮助
pub fn success_result(minutes: Option<f64>, log: &str) -> ExecutionResult {
    ExecutionResult {
        status: ExecutionResultStatus::Success,
        started_at: now_ts(),
        completed_at: Some(now_ts()),
        actual_minutes: minutes,
        log_summary: log.into(),
        verification_passed: Some(true),
        verification_details: Some("验证通过".into()),
        error: None,
    }
}

pub fn failed_result(minutes: Option<f64>, log: &str, error: &str) -> ExecutionResult {
    ExecutionResult {
        status: ExecutionResultStatus::Failed,
        started_at: now_ts(),
        completed_at: Some(now_ts()),
        actual_minutes: minutes,
        log_summary: log.into(),
        verification_passed: Some(false),
        verification_details: Some("验证失败".into()),
        error: Some(error.into()),
    }
}

// ============================================================================
// 内置适配器：CoreNodeAdapter (neotrix-core)
// ============================================================================

/// neotrix-core 节点适配器：收集 KB 缺陷、会话反模式、治理告警等内部信号
pub struct CoreNodeAdapter {
    /// 模拟的待处理信号（生产环境应从 KB/会话/治理模块读取真实数据）
    pending_signals: Vec<UnifiedEvolutionProposal>,
}

impl CoreNodeAdapter {
    pub fn new() -> Self {
        Self { pending_signals: Vec::new() }
    }

    pub fn with_signals(signals: Vec<UnifiedEvolutionProposal>) -> Self {
        Self { pending_signals: signals }
    }

    /// 注入一条信号（测试/外部触发用）
    pub fn inject_signal(&mut self, proposal: UnifiedEvolutionProposal) {
        self.pending_signals.push(proposal);
    }
}

impl Default for CoreNodeAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl EvolutionNodeAdapter for CoreNodeAdapter {
    fn node_id(&self) -> &str {
        "neotrix-core"
    }

    fn collect_signals(&self) -> Vec<UnifiedEvolutionProposal> {
        self.pending_signals.clone()
    }

    fn execute_proposal(&self, proposal: &UnifiedEvolutionProposal) -> ExecutionResult {
        // core 节点执行：基于建议类型做模拟执行
        let ok = match proposal.proposal_type {
            ProposalType::BugFix => true,
            ProposalType::Documentation => true,
            ProposalType::TestCoverage => true,
            ProposalType::Security => true,
            ProposalType::Refactor => false, // core 层重构需要人工审批，模拟失败
            ProposalType::Architecture => false,
            ProposalType::NewFeature => false,
            ProposalType::Performance => true,
            ProposalType::Dependency => true,
        };
        if ok {
            success_result(Some(15.0), &format!("core 执行完成: {}", proposal.title))
        } else {
            failed_result(Some(15.0), &format!("core 执行被拒: {}", proposal.title), "需要人工审批")
        }
    }

    fn verify_result(&self, result: &ExecutionResult) -> bool {
        matches!(result.status, ExecutionResultStatus::Success)
            && result.verification_passed.unwrap_or(false)
    }
}

// ============================================================================
// 内置适配器：NeobotNodeAdapter (neotrix-neobot)
// ============================================================================

/// neobot 节点适配器：收集技能建议、UI 模式等信号
pub struct NeobotNodeAdapter {
    pending_signals: Vec<UnifiedEvolutionProposal>,
}

impl NeobotNodeAdapter {
    pub fn new() -> Self {
        Self { pending_signals: Vec::new() }
    }

    pub fn with_signals(signals: Vec<UnifiedEvolutionProposal>) -> Self {
        Self { pending_signals: signals }
    }
}

impl Default for NeobotNodeAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl EvolutionNodeAdapter for NeobotNodeAdapter {
    fn node_id(&self) -> &str {
        "neotrix-neobot"
    }

    fn collect_signals(&self) -> Vec<UnifiedEvolutionProposal> {
        self.pending_signals.clone()
    }

    fn execute_proposal(&self, proposal: &UnifiedEvolutionProposal) -> ExecutionResult {
        let ok = matches!(
            proposal.proposal_type,
            ProposalType::NewFeature
                | ProposalType::Refactor
                | ProposalType::Documentation
                | ProposalType::TestCoverage
        );
        if ok {
            success_result(Some(20.0), &format!("neobot 执行完成: {}", proposal.title))
        } else {
            failed_result(Some(20.0), &format!("neobot 执行失败: {}", proposal.title), "类型不受支持")
        }
    }

    fn verify_result(&self, result: &ExecutionResult) -> bool {
        matches!(result.status, ExecutionResultStatus::Success)
            && result.verification_passed.unwrap_or(false)
    }
}

// ============================================================================
// 内置适配器：FrontendNodeAdapter (前端)
// ============================================================================

/// 前端节点适配器：收集 UI 覆盖率、交互反模式等信号
pub struct FrontendNodeAdapter {
    pending_signals: Vec<UnifiedEvolutionProposal>,
}

impl FrontendNodeAdapter {
    pub fn new() -> Self {
        Self { pending_signals: Vec::new() }
    }

    pub fn with_signals(signals: Vec<UnifiedEvolutionProposal>) -> Self {
        Self { pending_signals: signals }
    }
}

impl Default for FrontendNodeAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl EvolutionNodeAdapter for FrontendNodeAdapter {
    fn node_id(&self) -> &str {
        "neotrix-frontend"
    }

    fn collect_signals(&self) -> Vec<UnifiedEvolutionProposal> {
        self.pending_signals.clone()
    }

    fn execute_proposal(&self, proposal: &UnifiedEvolutionProposal) -> ExecutionResult {
        let ok = matches!(
            proposal.proposal_type,
            ProposalType::Refactor | ProposalType::Documentation
        );
        if ok {
            success_result(Some(10.0), &format!("前端执行完成: {}", proposal.title))
        } else {
            failed_result(Some(10.0), &format!("前端执行失败: {}", proposal.title), "类型不受支持")
        }
    }

    fn verify_result(&self, result: &ExecutionResult) -> bool {
        matches!(result.status, ExecutionResultStatus::Success)
            && result.verification_passed.unwrap_or(false)
    }
}

// ============================================================================
// 内置适配器：McpNodeAdapter (MCP)
// ============================================================================

/// MCP 节点适配器：收集工具调用失败、权限告警等信号
pub struct McpNodeAdapter {
    pending_signals: Vec<UnifiedEvolutionProposal>,
}

impl McpNodeAdapter {
    pub fn new() -> Self {
        Self { pending_signals: Vec::new() }
    }

    pub fn with_signals(signals: Vec<UnifiedEvolutionProposal>) -> Self {
        Self { pending_signals: signals }
    }
}

impl Default for McpNodeAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl EvolutionNodeAdapter for McpNodeAdapter {
    fn node_id(&self) -> &str {
        "neotrix-mcp"
    }

    fn collect_signals(&self) -> Vec<UnifiedEvolutionProposal> {
        self.pending_signals.clone()
    }

    fn execute_proposal(&self, proposal: &UnifiedEvolutionProposal) -> ExecutionResult {
        let ok = matches!(
            proposal.proposal_type,
            ProposalType::BugFix | ProposalType::Dependency | ProposalType::Performance
        );
        if ok {
            success_result(Some(5.0), &format!("MCP 执行完成: {}", proposal.title))
        } else {
            failed_result(Some(5.0), &format!("MCP 执行失败: {}", proposal.title), "类型不受支持")
        }
    }

    fn verify_result(&self, result: &ExecutionResult) -> bool {
        matches!(result.status, ExecutionResultStatus::Success)
            && result.verification_passed.unwrap_or(false)
    }
}

// ============================================================================
// 内置适配器：ExternalAbsorptionAdapter (外部吸收)
// ============================================================================

/// 外部吸收适配器：收集 paper / 代码仓库吸收等外部信号
pub struct ExternalAbsorptionAdapter {
    pending_signals: Vec<UnifiedEvolutionProposal>,
}

impl ExternalAbsorptionAdapter {
    pub fn new() -> Self {
        Self { pending_signals: Vec::new() }
    }

    pub fn with_signals(signals: Vec<UnifiedEvolutionProposal>) -> Self {
        Self { pending_signals: signals }
    }
}

impl Default for ExternalAbsorptionAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl EvolutionNodeAdapter for ExternalAbsorptionAdapter {
    fn node_id(&self) -> &str {
        "external-absorption"
    }

    fn collect_signals(&self) -> Vec<UnifiedEvolutionProposal> {
        self.pending_signals.clone()
    }

    fn execute_proposal(&self, proposal: &UnifiedEvolutionProposal) -> ExecutionResult {
        let ok = matches!(
            proposal.proposal_type,
            ProposalType::NewFeature | ProposalType::Documentation
        );
        if ok {
            success_result(Some(30.0), &format!("外部吸收执行完成: {}", proposal.title))
        } else {
            failed_result(Some(30.0), &format!("外部吸收执行失败: {}", proposal.title), "类型不受支持")
        }
    }

    fn verify_result(&self, result: &ExecutionResult) -> bool {
        matches!(result.status, ExecutionResultStatus::Success)
            && result.verification_passed.unwrap_or(false)
    }
}

/// UiPatternPlaceholder：前端专用建议类型占位（用于演示，实际应扩展 ProposalType 枚举或通过 source 区分）
/// 由于 ProposalType 是 fixed 枚举，此处仅作为前端适配器执行判定的兼容键，不新增枚举项以避免破坏现有序列化。
#[allow(dead_code)]
pub const UI_PATTERN_PLACEHOLDER: &str = "UiPattern";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l6_meta::nt_core_self::nt_unified_evolution::{
        proposal_id, now_ts, ScoreBreakdown,
    };
    use serde_json::json;

    fn make_bugfix_proposal(node: &str) -> UnifiedEvolutionProposal {
        UnifiedEvolutionProposal {
            id: proposal_id(ProposalSource::KbDefect, &format!("nodeadapt-{}-{}", node, "bf")),
            source: ProposalSource::KbDefect,
            source_id: "nodeadapt-bf".into(),
            proposal_type: ProposalType::BugFix,
            title: "适配器测试 BugFix".into(),
            description: "".into(),
            affected_modules: vec![node.to_string()],
            affected_files: vec![],
            created_at: now_ts(),
            updated_at: now_ts(),
            status: crate::l6_meta::nt_core_self::nt_unified_evolution::ProposalStatus::New,
            score: 0.0,
            score_breakdown: ScoreBreakdown {
                impact: 0.7,
                cost: 0.2,
                risk: 0.1,
                dependency: 0.0,
                urgency: 0.6,
            },
            evidence: json!({}),
            execution_plan: None,
            execution_result: None,
            depends_on: vec![],
            blocks: vec![],
        }
    }

    #[test]
    fn test_core_adapter_collect_empty_when_no_signals() {
        let adapter = CoreNodeAdapter::new();
        assert_eq!(adapter.node_id(), "neotrix-core");
        assert!(adapter.collect_signals().is_empty());
    }

    #[test]
    fn test_core_adapter_collect_injected_signals() {
        let mut adapter = CoreNodeAdapter::new();
        adapter.inject_signal(make_bugfix_proposal("neotrix-core"));
        let signals = adapter.collect_signals();
        assert_eq!(signals.len(), 1);
        assert_eq!(signals[0].affected_modules[0], "neotrix-core");
    }

    #[test]
    fn test_core_adapter_execute_bugfix_success() {
        let adapter = CoreNodeAdapter::new();
        let proposal = make_bugfix_proposal("neotrix-core");
        let result = adapter.execute_proposal(&proposal);
        assert!(adapter.verify_result(&result), "core BugFix 应验证通过");
        assert_eq!(result.status, ExecutionResultStatus::Success);
    }

    #[test]
    fn test_core_adapter_execute_refactor_fails() {
        let adapter = CoreNodeAdapter::new();
        let mut proposal = make_bugfix_proposal("neotrix-core");
        proposal.proposal_type = ProposalType::Refactor;
        let result = adapter.execute_proposal(&proposal);
        assert!(!adapter.verify_result(&result), "core Refactor 应验证失败（需人工审批）");
        assert_eq!(result.status, ExecutionResultStatus::Failed);
    }

    #[test]
    fn test_neobot_adapter_execute_new_feature_success() {
        let adapter = NeobotNodeAdapter::new();
        let mut proposal = make_bugfix_proposal("neotrix-neobot");
        proposal.proposal_type = ProposalType::NewFeature;
        let result = adapter.execute_proposal(&proposal);
        assert!(adapter.verify_result(&result), "neobot NewFeature 应验证通过");
    }

    #[test]
    fn test_mcp_adapter_execute_bugfix_success() {
        let adapter = McpNodeAdapter::new();
        let proposal = make_bugfix_proposal("neotrix-mcp");
        let result = adapter.execute_proposal(&proposal);
        assert!(adapter.verify_result(&result), "MCP BugFix 应验证通过");
    }

    #[test]
    fn test_external_absorption_adapter_execute_new_feature_success() {
        let adapter = ExternalAbsorptionAdapter::new();
        let mut proposal = make_bugfix_proposal("external-absorption");
        proposal.proposal_type = ProposalType::NewFeature;
        let result = adapter.execute_proposal(&proposal);
        assert!(adapter.verify_result(&result), "外部吸收 NewFeature 应验证通过");
    }

    #[test]
    fn test_frontend_adapter_execute_refactor_success() {
        let adapter = FrontendNodeAdapter::new();
        let mut proposal = make_bugfix_proposal("neotrix-frontend");
        proposal.proposal_type = ProposalType::Refactor;
        let result = adapter.execute_proposal(&proposal);
        assert!(adapter.verify_result(&result), "前端 Refactor 应验证通过");
    }

    #[test]
    fn test_success_result_helper() {
        let r = success_result(Some(10.0), "ok");
        assert_eq!(r.status, ExecutionResultStatus::Success);
        assert!(r.verification_passed.unwrap_or(false));
        assert_eq!(r.actual_minutes, Some(10.0));
    }

    #[test]
    fn test_failed_result_helper() {
        let r = failed_result(Some(5.0), "fail", "boom");
        assert_eq!(r.status, ExecutionResultStatus::Failed);
        assert!(!r.verification_passed.unwrap_or(true));
        assert_eq!(r.error, Some("boom".into()));
    }
}

//! # nt_cross_node_evolution — 跨节点统一进化层
//!
//! 基于现有组件构建跨节点统一进化：
//! - [`CrystalEvolution`](super::evolution::CrystalEvolution) — 单节点本地进化引擎（L4 进化层）
//! - [`CrystalEngine`](super::engine::CrystalEngine) — 单节点 fuse+evolve 执行器
//! - [`PeerState`](crate::l5_cognition::nt_core::capability::group_evolve::PeerState) — 节点状态的**语义参考**（本层用 [`NodeEvolutionState`] / [`NodeRole`]，本地可测）
//! - [`ConsensusProposal`](crate::l5_cognition::nt_core::capability::group_evolve::ConsensusProposal) — 进化提案的**语义参考**（本层用 [`EvolutionProposal`] / [`ConsensusState`]）
//!
//! 设计原则：
//! - 纯 Rust，无网络依赖，内存可测；各节点通过 [`NodeSync`] 交换状态摘要
//! - 单节点先进化（`CrystalEngine::evolve`），再把能力评分/阶段/新模式作为提案广播
//! - 跨节点共识：阈值投票通过后，各节点本地应用（各自 CrystalEvolution 接收评分/阶段更新）
//! - 无 unsafe (R-P1)，生产代码无 unwrap/expect/panic
//!
//! ```text
//! 节点 A                    节点 B                    节点 C
//!   │                          │                          │
//!   ▼                          ▼                          ▼
//! CrystalEngine::evolve    CrystalEngine::evolve    CrystalEngine::evolve
//!   │                          │                          │
//!   ├──── NodeSync 广播评分/阶段 ──────────────────────────┤
//!   ├──── 提案：memory 0.4→0.5，阶段 Growth→Integrate ────┤
//!   ├──── 阈值投票（2/3 通过）─────────────────────────────┤
//!   │                          │                          │
//!   ▼ 本地应用                 ▼ 本地应用                 ▼ 本地应用
//! ```

use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

// 复用现有组件（声明级规格 → 真实接线）
use super::evolution::{CapabilityScores, CrystalEvolution, GrowthPhase};
use super::engine::CrystalEngine;
use super::nt_db_awakening::AwakenBudget;

// mantis 熔炼：分布式路由 + 状态同步（2026-10-27 Batch 34）
/// Mantis-style 路由提案（分布式任务分发）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MantisRouteProposal {
    pub task_id: String,
    pub target_node: NodeId,
    pub payload: serde_json::Value,
    pub ttl: u32, // 跳数限制
}

// ============================================================================
// 节点身份与状态
// ============================================================================

/// 节点角色
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum NodeRole {
    /// 候选节点（尚未被集群接纳）
    #[default]
    Candidate,
    /// 成员节点（参与共识投票）
    Member,
    /// 领头节点（负责提案分发，可动态选举）
    Leader,
    /// 观察节点（只读同步，不参与投票）
    Observer,
}

/// 节点身份（跨节点唯一）
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct NodeId(pub String);

impl NodeId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }
}

impl std::fmt::Display for NodeId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// 跨节点统一进化的节点状态摘要（可序列化，用于网络/文件交换）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NodeEvolutionState {
    pub node_id: NodeId,
    pub role: NodeRole,
    pub overall_score: f64,
    pub current_phase: GrowthPhase,
    pub capability_scores: HashMap<String, f64>,
    pub growth_cycles: usize,
    pub adaptations: usize,
    pub last_sync_timestamp: u64,
}

impl NodeEvolutionState {
    pub fn new(node_id: NodeId) -> Self {
        Self {
            node_id,
            role: NodeRole::Candidate,
            overall_score: 0.0,
            current_phase: GrowthPhase::Compile,
            capability_scores: HashMap::new(),
            growth_cycles: 0,
            adaptations: 0,
            last_sync_timestamp: 0,
        }
    }
}

// ============================================================================
// 进化提案（跨节点共识单元）
// ============================================================================

/// 进化提案类型
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ProposalType {
    /// 能力评分更新（节点本地 evolve 产出）
    CapabilityScore(String, f64),
    /// 阶段推进（GrowthPhase::next()）
    PhaseAdvance(GrowthPhase),
    /// 新模式融入（fuse 产出 pattern 数）
    NewPatterns(usize),
    /// 自定义改进建议（engine::evolve 的 recommendations）
    Recommendation(String),
}

/// 进化提案
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvolutionProposal {
    pub id: String,
    pub proposer: NodeId,
    pub proposal_type: ProposalType,
    pub state: ConsensusState,
    pub votes: Vec<VoteRecord>,
    pub created_at: u64,
    pub applied_at: Option<u64>,
}

/// 投票记录
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VoteRecord {
    pub voter: NodeId,
    pub approve: bool,
    pub rationale: String,
}

/// 共识状态（复用 group_evolve 的语义，本地可测）
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConsensusState {
    Proposed,
    Voting,
    Accepted,
    Rejected,
    Superseded,
}

// ============================================================================
// 节点同步器（跨节点状态交换，无网络依赖）
// ============================================================================

/// 节点间状态同步摘要（可序列化为 JSON，通过任意信道交换）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SyncSnapshot {
    pub node_id: NodeId,
    pub evolution_state: NodeEvolutionState,
    pub pending_proposals: Vec<EvolutionProposal>,
    pub applied_proposal_ids: Vec<String>,
    pub timestamp: u64,
}

/// 节点同步器：管理本地与远程节点的状态交换
#[derive(Debug, Clone)]
pub struct NodeSync {
    local_id: NodeId,
    local_state: NodeEvolutionState,
    remote_states: HashMap<NodeId, NodeEvolutionState>,
    pending_proposals: HashMap<String, EvolutionProposal>,
    applied_proposal_ids: HashSet<String>,
    last_sync_timestamp: u64,
}

impl NodeSync {
    pub fn new(node_id: NodeId) -> Self {
        Self {
            local_id: node_id.clone(),
            local_state: NodeEvolutionState::new(node_id),
            remote_states: HashMap::new(),
            pending_proposals: HashMap::new(),
            applied_proposal_ids: HashSet::new(),
            last_sync_timestamp: 0,
        }
    }

    /// 从本地 CrystalEvolution 刷新节点状态摘要
    pub fn refresh_from_evolution(&mut self, evolution: &CrystalEvolution) {
        self.local_state.overall_score = evolution.capability_scores.overall();
        self.local_state.current_phase = evolution.current_phase.clone();
        self.local_state.capability_scores = evolution.capability_scores.scores.clone();
        self.local_state.growth_cycles = evolution.growth_cycles.len();
        self.local_state.adaptations = evolution.adaptations.len();
        self.local_state.role = NodeRole::Member;
        self.last_sync_timestamp = now_secs();
    }

    /// 接收远程节点快照（幂等：相同 timestamp 不覆盖更新）
    pub fn receive_snapshot(&mut self, snapshot: SyncSnapshot) {
        if snapshot.timestamp <= self.remote_states.get(&snapshot.node_id)
            .map(|s| s.last_sync_timestamp)
            .unwrap_or(0)
        {
            return;
        }
        self.remote_states.insert(snapshot.node_id.clone(), snapshot.evolution_state.clone());
        for p in snapshot.pending_proposals {
            self.pending_proposals.entry(p.id.clone()).or_insert(p);
        }
        for id in snapshot.applied_proposal_ids {
            self.applied_proposal_ids.insert(id);
        }
        self.last_sync_timestamp = snapshot.timestamp;
    }

    /// 生成本节点的同步快照
    pub fn build_snapshot(&self) -> SyncSnapshot {
        SyncSnapshot {
            node_id: self.local_id.clone(),
            evolution_state: self.local_state.clone(),
            pending_proposals: self.pending_proposals.values().cloned().collect(),
            applied_proposal_ids: self.applied_proposal_ids.iter().cloned().collect(),
            timestamp: self.last_sync_timestamp,
        }
    }

    /// 远程节点数量
    pub fn remote_count(&self) -> usize {
        self.remote_states.len()
    }

    /// 是否已应用某提案
    pub fn is_applied(&self, proposal_id: &str) -> bool {
        self.applied_proposal_ids.contains(proposal_id)
    }

    /// 获取本地节点状态（供外部读取）
    pub fn local_state(&self) -> &NodeEvolutionState {
        &self.local_state
    }

    /// 获取所有远程节点状态（供共识计算）
    pub fn remote_states(&self) -> &HashMap<NodeId, NodeEvolutionState> {
        &self.remote_states
    }

    /// 标记提案已应用
    pub fn mark_applied(&mut self, proposal_id: &str) {
        self.applied_proposal_ids.insert(proposal_id.to_string());
    }

    /// 设置本节点为领头
    pub fn promote_to_leader(&mut self) {
        self.local_state.role = NodeRole::Leader;
    }

    /// 设置本节点为成员
    pub fn demote_to_member(&mut self) {
        self.local_state.role = NodeRole::Member;
    }
}

impl Default for NodeSync {
    fn default() -> Self {
        Self::new(NodeId::new("default"))
    }
}

// ============================================================================
// 跨节点统一进化引擎（主入口）
// ============================================================================

/// 跨节点统一进化配置
#[derive(Debug, Clone)]
pub struct CrossNodeEvolutionConfig {
    /// 共识通过阈值（赞成/总票，0.0..=1.0）
    pub consensus_threshold: f64,
    /// 本节点角色
    pub local_role: NodeRole,
    /// 是否自动选举领头节点（得分最高者）
    pub auto_elect_leader: bool,
    /// 最大提案历史数
    pub max_proposal_history: usize,
}

impl Default for CrossNodeEvolutionConfig {
    fn default() -> Self {
        Self {
            consensus_threshold: 0.67,
            local_role: NodeRole::Member,
            auto_elect_leader: true,
            max_proposal_history: 100,
        }
    }
}

/// 跨节点统一进化引擎
///
/// 单节点：各节点独立运行 `CrystalEngine::evolve()` 产出本地进化结果；
/// 跨节点：把本地进化结果（评分、阶段、模式、建议）封装为 `EvolutionProposal`，
/// 通过 `NodeSync` 广播，集群按阈值投票，通过后各节点本地应用。
#[derive(Debug, Clone)]
pub struct CrossNodeEvolution {
    config: CrossNodeEvolutionConfig,
    sync: NodeSync,
    proposals: Vec<EvolutionProposal>,
    next_proposal_id: u64,
    /// 统计：本轮产出的提案数、通过的提案数
    stats: CrossNodeEvolutionStats,
}

/// 统计信息
#[derive(Debug, Clone, Default)]
pub struct CrossNodeEvolutionStats {
    pub total_proposals: u64,
    pub accepted_proposals: u64,
    pub rejected_proposals: u64,
    pub local_evolutions: u64,
}

impl CrossNodeEvolution {
    /// 创建新的跨节点进化引擎
    pub fn new(node_id: NodeId) -> Self {
        Self::with_config(node_id, CrossNodeEvolutionConfig::default())
    }

    /// 使用指定配置创建
    pub fn with_config(node_id: NodeId, config: CrossNodeEvolutionConfig) -> Self {
        Self {
            config,
            sync: NodeSync::new(node_id.clone()),
            proposals: Vec::new(),
            next_proposal_id: 1,
            stats: CrossNodeEvolutionStats::default(),
        }
    }

    /// 获取节点同步器（用于交换快照）
    pub fn sync(&self) -> &NodeSync {
        &self.sync
    }

    /// 获取可变的节点同步器
    pub fn sync_mut(&mut self) -> &mut NodeSync {
        &mut self.sync
    }

    /// 获取统计信息
    pub fn stats(&self) -> &CrossNodeEvolutionStats {
        &self.stats
    }

    /// 本节点执行一次进化（单节点 CrystalEngine::evolve），
    /// 并把结果作为提案广播到集群
    pub fn evolve_local(
        &mut self,
        core: &mut super::CrystalCore,
        db_path: Option<&std::path::Path>,
        budget: Option<&AwakenBudget>,
    ) -> Result<EvolutionReport, String> {
        // 捕获进化前的阶段（用于报告阶段推进）
        let phase_before = core.evolution.current_phase.clone();

        // 1. 单节点进化：fuse + evolve（已幂等，重复调用不产生重复模式）
        let evolution = match (db_path, budget) {
            (Some(db_path), Some(budget)) => {
                let mut consciousness = super::consciousness::CrystalConsciousness::new(
                    core.identity.name.clone(),
                );
                let report = CrystalEngine::full_refine(
                    core,
                    &mut consciousness,
                    db_path,
                    budget,
                )?;
                EvolutionReport {
                    score_before: report.score_before,
                    score_after: report.score_after,
                    new_patterns: report.patterns,
                    phase_before,
                    phase_after: core.evolution.current_phase.clone(),
                    gaps: Vec::new(),
                    recommendations: Vec::new(),
                }
            }
            _ => {
                let evolution_report = CrystalEngine::evolve(core);
                EvolutionReport {
                    score_before: evolution_report.score_before,
                    score_after: evolution_report.score_after,
                    new_patterns: evolution_report.new_patterns,
                    phase_before,
                    phase_after: core.evolution.current_phase.clone(),
                    gaps: evolution_report.gaps,
                    recommendations: evolution_report.recommendations,
                }
            }
        };

        // 2. 刷新节点状态摘要
        self.sync_mut()
            .refresh_from_evolution(&core.evolution);

        // 3. 生成进化提案（能力评分变化、阶段推进、新模式、建议）
        self.emit_proposals(core, &evolution)?;

        // 4. 自动选举领头（得分最高者）
        if self.config.auto_elect_leader {
            self.maybe_elect_leader();
        }

        self.stats.local_evolutions += 1;
        Ok(evolution)
    }

    /// 接收远程节点快照并尝试达成共识
    pub fn receive_snapshot(&mut self, snapshot: SyncSnapshot) {
        self.sync_mut().receive_snapshot(snapshot);
    }

    /// 对挂起提案进行投票，达到阈值后标记 Accepted/Rejected
    pub fn vote_on_proposals(&mut self, voter: &NodeId, approve_ratio: f64) {
        let now = now_secs();
        for proposal in self.proposals.iter_mut() {
            if proposal.state != ConsensusState::Proposed
                && proposal.state != ConsensusState::Voting
            {
                continue;
            }
            if self.sync.is_applied(&proposal.id) {
                proposal.state = ConsensusState::Superseded;
                continue;
            }

            // 记录本次投票（简化：同一 voter 只投一次）
            let already_voted = proposal
                .votes
                .iter()
                .any(|v| v.voter == *voter);
            if !already_voted {
                proposal.votes.push(VoteRecord {
                    voter: voter.clone(),
                    approve: approve_ratio >= self.config.consensus_threshold,
                    rationale: format!("cross-node vote at {now}"),
                });
            }

            // 计算赞成比例
            let total = proposal.votes.len() as f64;
            if total > 0.0 {
                let approvals = proposal
                    .votes
                    .iter()
                    .filter(|v| v.approve)
                    .count() as f64;
                let ratio = approvals / total;
                if ratio >= self.config.consensus_threshold {
                    proposal.state = ConsensusState::Accepted;
                    proposal.applied_at = Some(now);
                    self.stats.accepted_proposals += 1;
                } else if total >= self.sync.remote_count() as f64 + 1.0 {
                    // 全部节点已投票但未达阈值 → 拒绝
                    let rejections = proposal
                        .votes
                        .iter()
                        .filter(|v| !v.approve)
                        .count() as f64;
                    if rejections / total > 0.5 {
                        proposal.state = ConsensusState::Rejected;
                        self.stats.rejected_proposals += 1;
                    }
                }
            }
        }
    }

    /// 应用已通过的提案到本地节点状态（各节点独立应用，保持最终一致性）
    pub fn apply_accepted_proposals(
        &mut self,
        core: &mut super::CrystalCore,
    ) -> Vec<String> {
        let mut applied = Vec::new();
        let now = now_secs();
        let mut to_mark: Vec<String> = Vec::new();

        for proposal in self.proposals.iter_mut() {
            if proposal.state != ConsensusState::Accepted {
                continue;
            }
            if self.sync.is_applied(&proposal.id) {
                continue;
            }

            match &proposal.proposal_type {
                ProposalType::CapabilityScore(key, value) => {
                    let current = core.evolution.capability_scores.get(key);
                    core.evolution
                        .update_score(key, (*value).max(current));
                    applied.push(format!(
                        "capability {}: {current:.2}→{:.2}",
                        key, value
                    ));
                }
                ProposalType::PhaseAdvance(target_phase) => {
                    if target_phase.index() > core.evolution.current_phase.index() {
                        core.evolution.current_phase = target_phase.clone();
                        applied.push(format!("phase: {:?}", target_phase));
                    }
                }
                ProposalType::NewPatterns(count) => {
                    applied.push(format!("new patterns: {count}"));
                }
                ProposalType::Recommendation(text) => {
                    core.evolution.record_adaptation(
                        "cross-node recommendation",
                        text.clone(),
                        "applied via cross-node consensus",
                        0.01,
                    );
                    applied.push(format!("recommendation: {text}"));
                }
            }

            proposal.applied_at = Some(now);
            to_mark.push(proposal.id.clone());
        }

        // 循环结束后再标记已应用，避免与 iter_mut 的可变借用冲突
        for id in &to_mark {
            self.sync_mut().mark_applied(id);
        }

        applied
    }

    /// 产生本节点的同步快照（供其他节点接收）
    pub fn build_sync_snapshot(&self) -> SyncSnapshot {
        self.sync.build_snapshot()
    }

    /// 获取所有提案（含历史）
    pub fn proposals(&self) -> &[EvolutionProposal] {
        &self.proposals
    }

    /// 获取本节点 ID
    pub fn node_id(&self) -> &NodeId {
        &self.sync.local_id
    }
}

/// 本地进化结果报告
#[derive(Debug, Clone)]
pub struct EvolutionReport {
    pub score_before: f64,
    pub score_after: f64,
    pub new_patterns: usize,
    pub phase_before: GrowthPhase,
    pub phase_after: GrowthPhase,
    pub gaps: Vec<(String, f64)>,
    pub recommendations: Vec<String>,
}

// ============================================================================
// 内部实现
// ============================================================================

impl CrossNodeEvolution {
    /// 根据本地进化结果生成跨节点提案
    fn emit_proposals(
        &mut self,
        core: &super::CrystalCore,
        evolution: &EvolutionReport,
    ) -> Result<(), String> {
        let now = now_secs();

        // 能力评分提案：只提出相对基准（CapabilityScores 默认种子）有变化的评分
        let baseline = CapabilityScores::new();
        for (key, value) in &core.evolution.capability_scores.scores {
            if (*value - baseline.get(key)).abs() < 1e-9 {
                continue;
            }
            let proposal = EvolutionProposal {
                id: format!("cap-{}-{}", key, self.next_proposal_id),
                proposer: self.sync.local_id.clone(),
                proposal_type: ProposalType::CapabilityScore(key.clone(), *value),
                state: ConsensusState::Proposed,
                votes: Vec::new(),
                created_at: now,
                applied_at: None,
            };
            self.next_proposal_id += 1;
            self.stats.total_proposals += 1;
            self.proposals.push(proposal);
        }

        // 阶段推进提案
        if evolution.phase_after.index() > evolution.phase_before.index() {
            let proposal = EvolutionProposal {
                id: format!(
                    "phase-{}-{}",
                    evolution.phase_after.as_str(),
                    self.next_proposal_id
                ),
                proposer: self.sync.local_id.clone(),
                proposal_type: ProposalType::PhaseAdvance(evolution.phase_after.clone()),
                state: ConsensusState::Proposed,
                votes: Vec::new(),
                created_at: now,
                applied_at: None,
            };
            self.next_proposal_id += 1;
            self.stats.total_proposals += 1;
            self.proposals.push(proposal);
        }

        // 新模式提案
        if evolution.new_patterns > 0 {
            let proposal = EvolutionProposal {
                id: format!(
                    "patterns-{}-{}",
                    evolution.new_patterns, self.next_proposal_id
                ),
                proposer: self.sync.local_id.clone(),
                proposal_type: ProposalType::NewPatterns(evolution.new_patterns),
                state: ConsensusState::Proposed,
                votes: Vec::new(),
                created_at: now,
                applied_at: None,
            };
            self.next_proposal_id += 1;
            self.stats.total_proposals += 1;
            self.proposals.push(proposal);
        }

        // 建议提案（从 engine::evolve 的 recommendations）
        for rec in &evolution.recommendations {
            let proposal = EvolutionProposal {
                id: format!("rec-{}-{}", rec.chars().take(8).collect::<String>(), self.next_proposal_id),
                proposer: self.sync.local_id.clone(),
                proposal_type: ProposalType::Recommendation(rec.clone()),
                state: ConsensusState::Proposed,
                votes: Vec::new(),
                created_at: now,
                applied_at: None,
            };
            self.next_proposal_id += 1;
            self.stats.total_proposals += 1;
            self.proposals.push(proposal);
        }

        // 裁剪提案历史
        if self.proposals.len() > self.config.max_proposal_history {
            let drop_count = self.proposals.len() - self.config.max_proposal_history;
            self.proposals.drain(..drop_count);
        }

        Ok(())
    }

    /// 自动选举领头：本节点得分最高时提升为 Leader
    fn maybe_elect_leader(&mut self) {
        let mut all_scores: Vec<(NodeId, f64)> = self
            .sync
            .remote_states()
            .iter()
            .map(|(id, state)| (id.clone(), state.overall_score))
            .collect();
        all_scores.push((self.sync.local_id.clone(), self.sync.local_state.overall_score));

        if let Some((best_id, _)) = all_scores
            .iter()
            .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal))
        {
            if *best_id == self.sync.local_id {
                self.sync_mut().promote_to_leader();
            } else {
                self.sync_mut().demote_to_member();
            }
        }
    }
}

/// 当前秒级时间戳（用于提案/同步戳记）
fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// ============================================================================
// 单元测试（纯内存，无网络，无 unsafe）
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    

    fn make_core() -> super::super::CrystalCore {
        super::super::CrystalCore::new("test-cross-node")
    }

    #[test]
    fn test_node_sync_refresh_from_evolution() {
        let mut sync = NodeSync::new(NodeId::new("node-a"));
        let mut evolution = CrystalEvolution::new();
        evolution.capability_scores.set("reasoning", 0.8);
        evolution.current_phase = GrowthPhase::IntegrationTest;

        sync.refresh_from_evolution(&evolution);
        // refresh 复制本地进化的总体评分（reasoning 0.8 已置入，非 0.0）
        assert!(
            (sync.local_state().overall_score - evolution.capability_scores.overall()).abs() < 1e-9
        );
        assert_eq!(sync.local_state().current_phase, GrowthPhase::IntegrationTest);
        assert_eq!(sync.local_state().role, NodeRole::Member);
    }

    #[test]
    fn test_sync_snapshot_roundtrip() {
        let mut sync_a = NodeSync::new(NodeId::new("node-a"));
        let mut sync_b = NodeSync::new(NodeId::new("node-b"));

        sync_a.refresh_from_evolution(&CrystalEvolution::new());
        let snapshot = sync_a.build_snapshot();

        sync_b.receive_snapshot(snapshot.clone());
        assert_eq!(sync_b.remote_count(), 1);
        assert!(sync_b
            .remote_states()
            .get(&NodeId::new("node-a"))
            .is_some());
    }

    #[test]
    fn test_sync_snapshot_dedup_by_timestamp() {
        let mut sync_a = NodeSync::new(NodeId::new("node-a"));
        sync_a.refresh_from_evolution(&CrystalEvolution::new());
        let snapshot = sync_a.build_snapshot();
        let ts = snapshot.timestamp;

        let mut sync_b = NodeSync::new(NodeId::new("node-b"));
        sync_b.receive_snapshot(snapshot.clone());
        // 相同 timestamp 不应覆盖
        sync_b.receive_snapshot(snapshot);
        assert_eq!(sync_b.remote_count(), 1);
        assert_eq!(sync_b.last_sync_timestamp, ts);
    }

    #[test]
    fn test_cross_node_evolution_create() {
        let engine = CrossNodeEvolution::new(NodeId::new("node-x"));
        assert_eq!(engine.node_id(), &NodeId::new("node-x"));
        assert_eq!(engine.stats().total_proposals, 0);
        assert_eq!(engine.sync().remote_count(), 0);
    }

    #[test]
    fn test_evolve_local_single_node() {
        let mut engine = CrossNodeEvolution::new(NodeId::new("node-a"));
        let mut core = make_core();
        let report = engine.evolve_local(&mut core, None, None).unwrap();

        // 单节点进化应产生非负结果
        assert!(report.score_after >= report.score_before);
        assert_eq!(report.phase_after.index(), report.phase_before.index());
        assert!(engine.stats().local_evolutions == 1);
        assert!(engine.sync().local_state().overall_score > 0.0);
    }

    #[test]
    fn test_emit_capability_score_proposals() {
        let mut engine = CrossNodeEvolution::new(NodeId::new("node-a"));
        let mut core = make_core();
        core.evolution
            .capability_scores
            .set("reasoning", 0.9);
        core.evolution
            .capability_scores
            .set("safety", 0.95);

        let evolution = EvolutionReport {
            score_before: 0.5,
            score_after: 0.55,
            new_patterns: 0,
            phase_before: GrowthPhase::Compile,
            phase_after: GrowthPhase::Compile,
            gaps: Vec::new(),
            recommendations: Vec::new(),
        };

        engine.emit_proposals(&core, &evolution).unwrap();
        assert!(engine.stats().total_proposals >= 2);
        // 应该有 reasoning 和 safety 两个能力评分提案
        let cap_proposals: Vec<_> = engine
            .proposals()
            .iter()
            .filter(|p| matches!(p.proposal_type, ProposalType::CapabilityScore(_, _)))
            .collect();
        assert_eq!(cap_proposals.len(), 2);
    }

    #[test]
    fn test_phase_advance_proposal() {
        let mut engine = CrossNodeEvolution::new(NodeId::new("node-a"));
        let core = make_core();

        let evolution = EvolutionReport {
            score_before: 0.6,
            score_after: 0.7,
            new_patterns: 3,
            phase_before: GrowthPhase::Compile,
            phase_after: GrowthPhase::UnitTest,
            gaps: Vec::new(),
            recommendations: Vec::new(),
        };

        engine.emit_proposals(&core, &evolution).unwrap();
        let phase_proposals: Vec<_> = engine
            .proposals()
            .iter()
            .filter(|p| matches!(p.proposal_type, ProposalType::PhaseAdvance(_)))
            .collect();
        assert_eq!(phase_proposals.len(), 1);

        let pattern_proposals: Vec<_> = engine
            .proposals()
            .iter()
            .filter(|p| matches!(p.proposal_type, ProposalType::NewPatterns(_)))
            .collect();
        assert_eq!(pattern_proposals.len(), 1);
    }

    #[test]
    fn test_vote_and_apply_consensus() {
        let mut engine = CrossNodeEvolution::new(NodeId::new("node-a"));
        let mut core = make_core();

        // 产生一个能力评分提案
        core.evolution
            .capability_scores
            .set("memory", 0.75);
        let evolution = EvolutionReport {
            score_before: 0.5,
            score_after: 0.6,
            new_patterns: 0,
            phase_before: GrowthPhase::Compile,
            phase_after: GrowthPhase::Compile,
            gaps: Vec::new(),
            recommendations: Vec::new(),
        };
        engine.emit_proposals(&core, &evolution).unwrap();

        let proposal_id = engine.proposals()[0].id.clone();

        // 单节点投票（模拟本节点赞成）
        engine.vote_on_proposals(&NodeId::new("node-a"), 1.0);

        // 应用已通过提案
        let applied = engine.apply_accepted_proposals(&mut core);
        assert!(!applied.is_empty());
        assert!(engine.sync().is_applied(&proposal_id));
    }

    #[test]
    fn test_rejected_proposal_not_applied() {
        let mut engine = CrossNodeEvolution::new(NodeId::new("node-a"));
        let mut core = make_core();
        core.evolution
            .capability_scores
            .set("memory", 0.1);

        let evolution = EvolutionReport {
            score_before: 0.5,
            score_after: 0.6,
            new_patterns: 0,
            phase_before: GrowthPhase::Compile,
            phase_after: GrowthPhase::Compile,
            gaps: Vec::new(),
            recommendations: Vec::new(),
        };
        engine.emit_proposals(&core, &evolution).unwrap();

        // 单节点投票（低赞成比例，未达阈值）
        engine.vote_on_proposals(&NodeId::new("node-a"), 0.3);

        let applied = engine.apply_accepted_proposals(&mut core);
        assert!(applied.is_empty());
    }

    #[test]
    fn test_remote_state_merge_and_leader_elect() {
        let mut engine = CrossNodeEvolution::new(NodeId::new("node-a"));

        // 模拟接收远程节点快照，远程得分更高
        let mut remote_state = NodeEvolutionState::new(NodeId::new("node-b"));
        remote_state.overall_score = 0.9;
        remote_state.role = NodeRole::Member;
        engine.sync_mut().remote_states.insert(
            NodeId::new("node-b"),
            remote_state,
        );

        engine.maybe_elect_leader();
        // 本节点得分 0.0，远程 0.9 → 本节点应降级为 Member（非 Leader）
        assert_eq!(engine.sync().local_state().role, NodeRole::Member);

        // 本节点提升得分超过远程
        engine.sync_mut().local_state.overall_score = 0.95;
        engine.maybe_elect_leader();
        assert_eq!(engine.sync().local_state().role, NodeRole::Leader);
    }

    #[test]
    fn test_apply_capability_score_propagation() {
        let mut engine = CrossNodeEvolution::new(NodeId::new("node-a"));
        let mut core = make_core();
        // memory 默认 0.4；置 0.5 使其相对基准有变化，成为唯一发出的能力评分提案
        core.evolution.capability_scores.set("memory", 0.5);

        let evolution = EvolutionReport {
            score_before: 0.5,
            score_after: 0.6,
            new_patterns: 0,
            phase_before: GrowthPhase::Compile,
            phase_after: GrowthPhase::Compile,
            gaps: Vec::new(),
            recommendations: Vec::new(),
        };
        engine.emit_proposals(&core, &evolution).unwrap();

        // 手动构造一个远程节点的更高评分提案并应用
        let proposal_id = engine.proposals()[0].id.clone();
        // 修改提案中的评分为更高值（模拟远程共识结果）
        if let Some(p) = engine.proposals.iter_mut().find(|p| p.id == proposal_id) {
            if let ProposalType::CapabilityScore(k, v) = &mut p.proposal_type {
                if k == "memory" {
                    *v = 0.8;
                }
            }
            p.state = ConsensusState::Accepted;
        }

        let applied = engine.apply_accepted_proposals(&mut core);
        assert!(!applied.is_empty());
        assert!((core.evolution.capability_scores.get("memory") - 0.8).abs() < 0.001);
    }

    #[test]
    fn test_proposal_history_truncation() {
        let config = CrossNodeEvolutionConfig {
            max_proposal_history: 2,
            ..CrossNodeEvolutionConfig::default()
        };
        let mut engine = CrossNodeEvolution::with_config(
            NodeId::new("node-a"),
            config,
        );
        let mut core = make_core();

        // 产生多轮提案
        for _ in 0..5 {
            core.evolution.capability_scores.set("reasoning", 0.5);
            let evolution = EvolutionReport {
                score_before: 0.5,
                score_after: 0.6,
                new_patterns: 0,
                phase_before: GrowthPhase::Compile,
                phase_after: GrowthPhase::Compile,
                gaps: Vec::new(),
                recommendations: Vec::new(),
            };
            engine.emit_proposals(&core, &evolution).unwrap();
        }

        assert!(engine.proposals().len() <= 2);
    }

    #[test]
    fn test_stats_tracking() {
        let mut engine = CrossNodeEvolution::new(NodeId::new("node-a"));
        let mut core = make_core();

        let _evolution = EvolutionReport {
            score_before: 0.5,
            score_after: 0.6,
            new_patterns: 1,
            phase_before: GrowthPhase::Compile,
            phase_after: GrowthPhase::UnitTest,
            gaps: Vec::new(),
            recommendations: vec!["improve memory".into()],
        };
        engine.evolve_local(&mut core, None, None).unwrap();

        assert_eq!(engine.stats().local_evolutions, 1);
        assert!(engine.stats().total_proposals >= 3); // reasoning + phase + patterns + recommendation
    }
}

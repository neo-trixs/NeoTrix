//! 演化引擎: 规划与执行 Budding/Grafting/Pruning/CrossPollination/Maturation

use crate::node::{
    CapabilityNode, ConstellationLevel, Domain, EvolutionLogEntry, EvolutionOp, NodeLayer,
};
use crate::registry::{CapabilityTreeRegistry, RegistryError};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EvolutionAction {
    Budding {
        new_node_id: String,
        domain: Domain,
        provides: Vec<String>,
        layer: NodeLayer,
        note: String,
    },
    Graft {
        target_node_id: String,
        folded_nodes: Vec<String>,
        note: String,
    },
    Prune {
        node_id: String,
        reason: String,
    },
    CrossPollinate {
        shared_node_id: String,
        domain_a: Domain,
        domain_b: Domain,
        note: String,
    },
    Mature {
        node_id: String,
    },
    Strengthen {
        node_id: String,
        note: String,
    },
    /// JIT harness 合成: 为特定任务签名即时合成 agent harness (吸收 arXiv:2608.25593 JIT-Agent)。
    /// 强化既有进化闭环 — 将"任务自适应 harness"作为可复利归档的能力信号。
    HarnessSynthesize {
        node_id: String,
        task_signature: String,
        note: String,
    },
    /// 修复稳执行: 对不稳定/失败的 harness 执行修复, 提升可靠执行率 (JIT-Agent repair-for-stable)。
    RepairStable {
        node_id: String,
        note: String,
    },
    /// 性能档案复利: 将本次 harness 性能信号归档到节点 metadata, 复利驱动自进化。
    CompoundArchive {
        node_id: String,
        perf: serde_json::Value,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvolutionPlan {
    pub cycle: String,
    pub actions: Vec<EvolutionAction>,
    pub rationale: String,
}

pub struct EvolutionEngine<'a> {
    registry: &'a mut CapabilityTreeRegistry,
}

/// 晋升候选扫描的返回：`(eligible: [(id, from, to)], blocked: [(id, 门拒绝理由)])`。
///
/// 单独立名只为让签名可读（clippy 的 type_complexity）；**语义与原来的元组完全相同**
/// —— 同一对元组，只是给了名字 ⇒ 调用方的解构写法不变。
pub type MatureScanResult = (Vec<(String, String, String)>, Vec<(String, String)>);

impl<'a> EvolutionEngine<'a> {
    pub fn new(registry: &'a mut CapabilityTreeRegistry) -> Self {
        Self { registry }
    }

    /// 规划萌芽: 创建新 Primitive
    pub fn plan_bud(
        &self,
        new_node_id: String,
        domain: Domain,
        provides: Vec<String>,
        layer: NodeLayer,
        note: String,
    ) -> EvolutionPlan {
        let rationale = format!("Bud new capability: {}", note);
        EvolutionPlan {
            cycle: "pending".into(),
            actions: vec![EvolutionAction::Budding {
                new_node_id,
                domain,
                provides,
                layer,
                note,
            }],
            rationale,
        }
    }

    /// 规划嫁接: 将分散实现折叠到目标节点
    pub fn plan_graft(
        &self,
        target_node_id: String,
        folded_nodes: Vec<String>,
        note: String,
    ) -> EvolutionPlan {
        let rationale = format!("Graft scattered implementations into {}", target_node_id);
        EvolutionPlan {
            cycle: "pending".into(),
            actions: vec![EvolutionAction::Graft {
                target_node_id,
                folded_nodes,
                note,
            }],
            rationale,
        }
    }

    /// 规划修剪: 标记废弃/删除
    pub fn plan_prune(&self, node_id: String, reason: String) -> EvolutionPlan {
        EvolutionPlan {
            cycle: "pending".into(),
            actions: vec![EvolutionAction::Prune {
                node_id: node_id.clone(),
                reason: reason.clone(),
            }],
            rationale: format!("Prune: {}", reason),
        }
    }

    /// 规划异花授粉: 跨域抽象共享 Primitive
    pub fn plan_cross_pollinate(
        &self,
        shared_node_id: String,
        domain_a: Domain,
        domain_b: Domain,
        note: String,
    ) -> EvolutionPlan {
        let rationale = format!(
            "Cross-pollinate {} between {} and {}",
            shared_node_id, domain_a, domain_b
        );
        EvolutionPlan {
            cycle: "pending".into(),
            actions: vec![EvolutionAction::CrossPollinate {
                shared_node_id,
                domain_a,
                domain_b,
                note,
            }],
            rationale,
        }
    }

    /// 规划成熟晋升
    pub fn plan_mature(&self, node_id: String) -> EvolutionPlan {
        let rationale = format!("Promote {} to next constellation level", node_id);
        EvolutionPlan {
            cycle: "pending".into(),
            actions: vec![EvolutionAction::Mature {
                node_id: node_id.clone(),
            }],
            rationale,
        }
    }

    /// 晋升主张的证据立场 (QuorumForge 熔炼: verdict 输入)。
    /// claim = "node 从当前升到 target"。支持项按证据种类, 反对项按风险因子。
    /// 权重是判断非测量, 逐条记 note 供审计 (与其 "weights are exogenous" 一致)。
    /// Maturation 只给弱权重 (批量晋升可刷, 119 个 C5 人人有 —— 实测结论);
    ///    Strengthen 给强权重 (进化循环的写操作, 仅 37/119 有)。
    /// 空 log 不判 dormant (无记录≠无活动, 与其 unknowns-ledger 分离哲学一致);
    ///    有记录但 90 天无动静才判 (对齐 stale_nodes)。
    pub fn promotion_positions(
        node: &CapabilityNode,
        target: ConstellationLevel,
    ) -> Vec<crate::nt_verdict::Position> {
        use crate::nt_verdict::{Position, Stance};
        let mut out = Vec::new();
        for t in &node.provides {
            out.push(Position {
                stance: Stance::Support,
                weight: 0.5,
                confidence: 0.9,
                note: format!("provides:{t}"),
            });
        }
        let has_wiring = node
            .metadata
            .get("wiring_evidence")
            .map(|v| v.is_string() && !v.as_str().unwrap_or("").is_empty())
            .unwrap_or(false);
        if has_wiring {
            out.push(Position {
                stance: Stance::Support,
                weight: 1.5,
                confidence: 0.9,
                note: "wiring_evidence".to_string(),
            });
        }
        let gated = node
            .metadata
            .get("evidence_gated")
            .map(|v| v == "passed")
            .unwrap_or(false);
        if gated {
            out.push(Position {
                stance: Stance::Support,
                weight: 1.5,
                confidence: 0.95,
                note: "evidence_gated=passed".to_string(),
            });
        }
        let now = chrono::Utc::now();
        for e in node.evolution_log.iter() {
            match e.op {
                // 注意：守卫不命中时**落到后面的 `_ => {}` 臂**（该臂什么都不做）
                // ⇒ 与原「if 不成立就不 push」完全等价。
                EvolutionOp::Strengthen
                    if now.signed_duration_since(e.timestamp).num_days() <= 90 =>
                {
                    out.push(Position {
                        stance: Stance::Support,
                        weight: 1.0,
                        confidence: 0.9,
                        note: "recent-strengthen".to_string(),
                    });
                }
                EvolutionOp::Maturation => {
                    out.push(Position {
                        stance: Stance::Support,
                        weight: 0.3,
                        confidence: 0.8,
                        note: "promotion-history(weak: bulk-promotable)".to_string(),
                    });
                }
                _ => {}
            }
        }
        // 反对: 有历史但 90 天无动静 (dormant)。
        if let Some(latest) = node.evolution_log.iter().map(|e| e.timestamp).max() {
            if now.signed_duration_since(latest).num_days() > 90 {
                out.push(Position {
                    stance: Stance::Contradict,
                    weight: 1.0,
                    confidence: 0.7,
                    note: "dormant-90d".to_string(),
                });
            }
        }
        // 反对: C2+ 无 dependents (未被集成)。"dependents 是设计依赖非运行接线"
        // (D16) —— 此处仅作"无人用"弱信号, 非接线证明。
        if node.dependents.is_empty() && target as u8 >= 2 {
            out.push(Position {
                stance: Stance::Contradict,
                weight: 1.0,
                confidence: 0.6,
                note: "unintegrated(no-dependents)".to_string(),
            });
        }
        out
    }

    /// 晋升候选扫描: 对每个可晋升节点在**内存副本**上试执行 Mature, 门本身做裁判。
    /// 返回 (eligible: [(id, from, to)], blocked: [(id, gate拒绝理由)])。
    /// 只读: 不修改 self.registry。调用方 --apply 时再对存活 registry 逐个 execute
    /// (门会二次校验, 证据若在扫描后消失则该节点失败, 见 cmd_mature_candidates 全有全无语义)。
    pub fn mature_candidates(&mut self) -> MatureScanResult {
        let ids: Vec<(String, String)> = self
            .registry
            .promotable_nodes()
            .iter()
            .map(|n| (n.id.clone(), n.constellation.as_str().to_string()))
            .collect();
        let mut eligible = Vec::new();
        let mut blocked = Vec::new();
        for (id, from) in ids {
            let mut scratch: crate::registry::CapabilityTreeRegistry = (*self.registry).clone();
            let mut probe = EvolutionEngine::new(&mut scratch);
            let plan = probe.plan_mature(id.clone());
            match probe.execute(plan) {
                Ok(()) => {
                    let to = scratch
                        .nodes
                        .get(&id)
                        .map(|n| n.constellation.as_str().to_string())
                        .unwrap_or_default();
                    eligible.push((id, from, to));
                }
                Err(e) => blocked.push((id, format!("{e}"))),
            }
        }
        // 确定性输出: nodes 是 HashMap, 迭代随机 ⇒ 不排序则每次扫描的
        // "前20未展开" 藏的是不同节点, 跨轮 diff 不可用。
        eligible.sort();
        blocked.sort();
        (eligible, blocked)
    }

    /// 规划强化: 吸收经验强化既有节点 (R-P42 吸收强化现有节点, 不新建)
    pub fn plan_strengthen(&self, node_id: String, note: String) -> EvolutionPlan {
        let rationale = format!("Strengthen {} with absorbed experience: {}", node_id, note);
        EvolutionPlan {
            cycle: "pending".into(),
            actions: vec![EvolutionAction::Strengthen {
                node_id: node_id.clone(),
                note,
            }],
            rationale,
        }
    }

    /// JIT harness 合成规划 (吸收 arXiv:2608.25593 JIT-Agent)。
    /// 为给定节点规划一次"任务自适应 harness 即时合成", 强化既有进化闭环而非新建模块。
    pub fn plan_harness_synthesize(
        &self,
        node_id: String,
        task_signature: String,
        note: String,
    ) -> EvolutionPlan {
        let rationale = format!("JIT harness synthesis for {}: {}", node_id, note);
        EvolutionPlan {
            cycle: "pending".into(),
            actions: vec![EvolutionAction::HarnessSynthesize {
                node_id,
                task_signature,
                note,
            }],
            rationale,
        }
    }

    /// JIT harness 修复稳执行规划 (JIT-Agent repair-for-stable-execution)。
    pub fn plan_harness_repair(&self, node_id: String, note: String) -> EvolutionPlan {
        let rationale = format!("JIT harness repair-stable for {}: {}", node_id, note);
        EvolutionPlan {
            cycle: "pending".into(),
            actions: vec![EvolutionAction::RepairStable { node_id, note }],
            rationale,
        }
    }

    /// 性能档案复利归档规划 — 将 harness 性能信号写入节点 metadata 复利驱动自进化。
    pub fn plan_compound_archive(&self, node_id: String, perf: serde_json::Value) -> EvolutionPlan {
        let rationale = format!("Compound performance archive for {}", node_id);
        EvolutionPlan {
            cycle: "pending".into(),
            actions: vec![EvolutionAction::CompoundArchive { node_id, perf }],
            rationale,
        }
    }

    /// 执行计划
    pub fn execute(&mut self, mut plan: EvolutionPlan) -> Result<(), RegistryError> {
        for action in plan.actions.drain(..) {
            match action {
                EvolutionAction::Budding {
                    new_node_id,
                    domain,
                    provides,
                    layer,
                    note,
                } => {
                    let mut node = match layer {
                        NodeLayer::Primitive => {
                            CapabilityNode::new_primitive(new_node_id.clone(), domain, provides)
                        }
                        NodeLayer::Composite | NodeLayer::Orchestrator => {
                            CapabilityNode::new_composite(
                                new_node_id.clone(),
                                domain,
                                layer,
                                provides,
                                vec![],
                            )
                        }
                        NodeLayer::DomainService | NodeLayer::Application => {
                            CapabilityNode::new_constellation(
                                new_node_id.clone(),
                                domain,
                                layer,
                                provides,
                                vec![],
                            )
                        }
                        _ => {
                            // L5-L8 (transcendent/autonomic) 仍作为 composite 注册, 行为同 L3/L4 域服务
                            CapabilityNode::new_constellation(
                                new_node_id.clone(),
                                domain,
                                layer,
                                provides,
                                vec![],
                            )
                        }
                    };
                    // P1 契约写门: bud 未声明契约 (input_schema/output_schema/fallback_chain)
                    // 时标记 contract_deferred — 允许注册 (R-P42 不强制改写既有路径),
                    // 但契约合规率如实区分 deferred, 供 consciousness_status/审查暴露缺口。
                    if !node.metadata.iter().any(|(k, _)| {
                        k == "input_schema" || k == "output_schema" || k == "fallback_chain"
                    }) {
                        node.metadata
                            .insert("contract_deferred".into(), serde_json::Value::Bool(true));
                    }
                    node.record_evolution(EvolutionLogEntry {
                        cycle: plan.cycle.clone(),
                        op: EvolutionOp::Budding,
                        from_nodes: vec![],
                        to_node: Some(new_node_id.clone()),
                        note,
                        timestamp: chrono::Utc::now(),
                        runeword_change: None,
                    });
                    self.registry.register(node)?;
                }
                EvolutionAction::Graft {
                    target_node_id,
                    folded_nodes,
                    note,
                } => {
                    // 记录到目标节点
                    if let Some(target) = self.registry.get_mut(&target_node_id) {
                        target.record_evolution(EvolutionLogEntry {
                            cycle: plan.cycle.clone(),
                            op: EvolutionOp::Grafting,
                            from_nodes: folded_nodes.clone(),
                            to_node: Some(target_node_id.clone()),
                            note,
                            timestamp: chrono::Utc::now(),
                            runeword_change: None,
                        });
                        // 标记 folded 为废弃
                        for folded in &folded_nodes {
                            if let Some(n) = self.registry.get_mut(folded) {
                                n.deprecate(format!("Folded into {}", target_node_id));
                            }
                        }
                    }
                }
                EvolutionAction::Prune { node_id, reason } => {
                    if let Some(node) = self.registry.get_mut(&node_id) {
                        node.deprecate(reason.clone());
                    }
                    // 如果无 dependents，可直接删除
                    if let Some(node) = self.registry.get(&node_id) {
                        if node.dependents.is_empty() {
                            self.registry.remove(&node_id)?;
                        }
                    }
                }
                EvolutionAction::CrossPollinate {
                    shared_node_id,
                    domain_a,
                    domain_b,
                    note,
                } => {
                    // 将共享节点注册为两个域的依赖
                    if let Some(node) = self.registry.get_mut(&shared_node_id) {
                        node.record_evolution(EvolutionLogEntry {
                            cycle: plan.cycle.clone(),
                            op: EvolutionOp::CrossPollination,
                            from_nodes: vec![],
                            to_node: Some(shared_node_id.clone()),
                            note: format!(
                                "Cross-pollinated between {} and {}: {}",
                                domain_a, domain_b, note
                            ),
                            timestamp: chrono::Utc::now(),
                            runeword_change: None,
                        });
                    }
                }
                EvolutionAction::Mature { node_id } => {
                    if let Some(node) = self.registry.get_mut(&node_id) {
                        node.promote_constellation().map_err(|reason| {
                            RegistryError::Validation(format!(
                                "mature {} rejected by evidence gate: {}",
                                node_id, reason
                            ))
                        })?;
                    }
                }
                EvolutionAction::Strengthen { node_id, note } => {
                    if let Some(node) = self.registry.get_mut(&node_id) {
                        node.record_evolution(EvolutionLogEntry {
                            cycle: plan.cycle.clone(),
                            op: EvolutionOp::Strengthen,
                            from_nodes: vec![],
                            to_node: Some(node_id.clone()),
                            note,
                            timestamp: chrono::Utc::now(),
                            runeword_change: None,
                        });
                    }
                }
                EvolutionAction::HarnessSynthesize {
                    node_id,
                    task_signature,
                    note,
                } => {
                    if let Some(node) = self.registry.get_mut(&node_id) {
                        node.record_evolution(EvolutionLogEntry {
                            cycle: plan.cycle.clone(),
                            op: EvolutionOp::Strengthen,
                            from_nodes: vec![],
                            to_node: Some(node_id.clone()),
                            note: format!("jit_harness_synthesize({}): {}", task_signature, note),
                            timestamp: chrono::Utc::now(),
                            runeword_change: None,
                        });
                        let entry =
                            serde_json::json!({ "task_signature": task_signature, "note": note });
                        let mut sig = serde_json::json!([entry]);
                        if let Some(existing) = node.metadata.get("harness_syntheses") {
                            if let Some(arr) = existing.as_array() {
                                let mut v = arr.clone();
                                v.push(entry);
                                sig = serde_json::Value::Array(v);
                            }
                        }
                        node.metadata.insert("harness_syntheses".into(), sig);
                    }
                }
                EvolutionAction::RepairStable { node_id, note } => {
                    if let Some(node) = self.registry.get_mut(&node_id) {
                        node.record_evolution(EvolutionLogEntry {
                            cycle: plan.cycle.clone(),
                            op: EvolutionOp::Strengthen,
                            from_nodes: vec![],
                            to_node: Some(node_id.clone()),
                            note: format!("jit_harness_repair: {}", note),
                            timestamp: chrono::Utc::now(),
                            runeword_change: None,
                        });
                        node.metadata
                            .insert("harness_repaired".into(), serde_json::Value::Bool(true));
                    }
                }
                EvolutionAction::CompoundArchive { node_id, perf } => {
                    if let Some(node) = self.registry.get_mut(&node_id) {
                        node.record_evolution(EvolutionLogEntry {
                            cycle: plan.cycle.clone(),
                            op: EvolutionOp::Strengthen,
                            from_nodes: vec![],
                            to_node: Some(node_id.clone()),
                            note: "compounding_archive: record harness performance signal".into(),
                            timestamp: chrono::Utc::now(),
                            runeword_change: None,
                        });
                        let mut archive = serde_json::json!([&perf]);
                        if let Some(existing) = node.metadata.get("compounding_archive") {
                            if let Some(arr) = existing.as_array() {
                                let mut v = arr.clone();
                                v.push(perf);
                                archive = serde_json::Value::Array(v);
                            }
                        }
                        node.metadata.insert("compounding_archive".into(), archive);
                    }
                }
            }
        }
        Ok(())
    }

    /// 自动扫描并建议演化计划
    pub fn auto_scan(&self, _current_cycle: &str) -> Vec<EvolutionPlan> {
        let mut plans = vec![];

        // 1. 发现孤儿 Primitive (无 dependents 且非入口)
        for node in self.registry.orphan_nodes() {
            if node.is_primitive() && node.constellation as u8 >= 2 {
                plans.push(self.plan_prune(
                    node.id.clone(),
                    format!(
                        "Orphan primitive at {}, no dependents",
                        node.constellation.as_str()
                    ),
                ));
            }
        }

        // 2. 发现过期节点 (C0/C1 超阈值) — 但跳过经验驱动新节点 (exp:: 前缀):
        //    刚被经验提升创建的 C0 节点, log 少会被误判 stale, 避免"建了又删"循环
        for node in self.registry.stale_nodes(3) {
            if node.id.starts_with("exp::") {
                continue;
            }
            plans.push(self.plan_prune(
                node.id.clone(),
                format!("Stale at {} for 3+ cycles", node.constellation.as_str()),
            ));
        }

        // 2.5 老化 exp:: 虚拟节点回收 (断链 #3: exp:: 节点只增不灭 → 90 天无演化活动即回收)
        // 经验虚拟节点是经验蒸馏的临时载体; 90 天无新演化活动 (Strengthen/Budding) 说明
        // 该经验已不再被强化, 标记 deprecated 进入回收候选 (真实模块节点不受影响)。
        for node_id in self.registry.aged_exp_nodes(90) {
            plans.push(self.plan_prune(
                node_id.clone(),
                "Aged exp:: virtual node, no evolution activity for 90+ days".to_string(),
            ));
        }

        // 3. 发现可晋升节点 — 仅自动晋升 C0→C1 (编译→单元测试, 拓扑/测试证据足够)。
        //    C1→C2 (生产接线) 及以上必须人工 cmd_mature 提供 wiring_evidence / evidence_gated
        //    (D16 自欺防线: dependents 是设计依赖非运行接线, 自动晋升会虚标 C2)。
        for node in self.registry.promotable_nodes() {
            if node.constellation as u8 >= 1 {
                continue;
            }
            plans.push(self.plan_mature(node.id.clone()));
        }

        // 4. 发现分散重复能力 (同 provides 标签下有多个同层节点)
        let mut provides_map: HashMap<String, Vec<&CapabilityNode>> = HashMap::new();
        for node in self.registry.nodes.values() {
            if node.deprecated {
                continue;
            }
            for tag in &node.provides {
                provides_map.entry(tag.clone()).or_default().push(node);
            }
        }
        for (tag, nodes) in provides_map {
            if nodes.len() > 1 {
                // 同层同域多个提供相同能力 -> 建议嫁接
                let by_domain_layer: HashMap<(Domain, NodeLayer), Vec<_>> =
                    nodes.into_iter().fold(HashMap::new(), |mut acc, n| {
                        acc.entry((n.domain, n.layer)).or_default().push(n);
                        acc
                    });
                for ((domain, layer), group) in by_domain_layer {
                    if group.len() > 1 && layer <= NodeLayer::Orchestrator {
                        // 选择 constellation 最高的作为目标（group.len()>1 保证非空）。
                        let target = group
                            .iter()
                            .max_by_key(|n| n.constellation as u8)
                            .expect("group.len() > 1 guarded above");
                        let folded: Vec<String> = group
                            .iter()
                            .filter(|n| n.id != target.id)
                            .map(|n| n.id.clone())
                            .collect();
                        if !folded.is_empty() {
                            plans.push(self.plan_graft(
                                target.id.clone(),
                                folded,
                                format!(
                                    "Consolidate {} providers in {}/{}",
                                    tag,
                                    domain,
                                    layer.as_str()
                                ),
                            ));
                        }
                    }
                }
            }
        }

        plans
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::registry::CapabilityTreeRegistry;
    use crate::ConstellationLevel;

    fn seeded_registry() -> (CapabilityTreeRegistry, String) {
        let mut reg = CapabilityTreeRegistry::new();
        let id = "mind::harness::synthesizer".to_string();
        let node =
            CapabilityNode::new_primitive(id.clone(), Domain::Mind, vec!["agent_harness".into()]);
        reg.register(node).unwrap();
        (reg, id)
    }

    #[test]
    fn plan_harness_synthesize_carries_task_signature() {
        let mut reg = CapabilityTreeRegistry::new();
        let engine = EvolutionEngine::new(&mut reg);
        let plan = engine.plan_harness_synthesize(
            "mind::harness::s".into(),
            "web_audit".into(),
            "task-adaptive harness".into(),
        );
        assert!(matches!(
            plan.actions[0],
            EvolutionAction::HarnessSynthesize { .. }
        ));
        if let EvolutionAction::HarnessSynthesize { task_signature, .. } = &plan.actions[0] {
            assert_eq!(task_signature, "web_audit");
        }
    }

    #[test]
    fn mature_c0_to_c1_passes_with_provides() {
        // C0→C1 门只需 provides 非空 ⇒ Mature 应把 constellation 从 c0 升到 c1。
        let mut reg = CapabilityTreeRegistry::new();
        let id = "nt_mind::rsi_exam_test".to_string();
        let node = CapabilityNode::new_primitive(
            id.clone(),
            Domain::Mind,
            vec!["rsi_benchmark".into(), "self_improvement_eval".into()],
        );
        reg.register(node).unwrap();
        let mut engine = EvolutionEngine::new(&mut reg);
        let plan = engine.plan_mature(id.clone());
        engine.execute(plan).expect("C0→C1 应通过");
        let n = reg.nodes.get(&id).expect("node 存在");
        assert_eq!(
            n.constellation,
            ConstellationLevel::C1UnitTest,
            "C0→C1 晋升后应为 c1unittest, 实得 {:?}",
            n.constellation
        );
    }

    #[test]
    fn mature_c1_to_c2_rejected_without_wiring_evidence() {
        // C1→C2 门需 metadata.wiring_evidence; 缺失 ⇒ Mature 应被证据门拒绝。
        let mut reg = CapabilityTreeRegistry::new();
        let id = "nt_mind::rsi_exam_gate2".to_string();
        let node =
            CapabilityNode::new_primitive(id.clone(), Domain::Mind, vec!["rsi_benchmark".into()]);
        reg.register(node).unwrap();
        let mut engine = EvolutionEngine::new(&mut reg);
        engine.plan_mature(id.clone());
        // 先升到 C1
        engine
            .execute(engine.plan_mature(id.clone()))
            .expect("C0→C1 通过");
        let plan = engine.plan_mature(id.clone());
        let err = engine
            .execute(plan)
            .expect_err("C1→C2 无 wiring_evidence 应被拒");
        let msg = format!("{err}");
        assert!(
            msg.contains("wiring_evidence") || msg.contains("gate"),
            "拒绝理由应提及证据门, 实得: {msg}"
        );
        let n = reg.nodes.get(&id).expect("node 存在");
        assert_eq!(
            n.constellation,
            ConstellationLevel::C1UnitTest,
            "被拒后 constellation 不应变化, 实得 {:?}",
            n.constellation
        );
    }

    #[test]
    fn mature_c1_to_c2_passes_with_wiring_evidence() {
        // 写入 wiring_evidence 后 C1→C2 应通过。
        let mut reg = CapabilityTreeRegistry::new();
        let id = "nt_mind::rsi_exam_gate3".to_string();
        let node =
            CapabilityNode::new_primitive(id.clone(), Domain::Mind, vec!["rsi_benchmark".into()]);
        reg.register(node).unwrap();
        // 阶段 1: C0→C1。engine 持有 &mut reg, 故须在独立作用域内完成,
        // 释放后才能改 metadata (否则 E0499 双重可变借用)。
        {
            let mut engine = EvolutionEngine::new(&mut reg);
            engine
                .execute(engine.plan_mature(id.clone()))
                .expect("C0→C1 通过");
        }
        reg.nodes.get_mut(&id).unwrap().metadata.insert(
            "wiring_evidence".into(),
            serde_json::json!("handlers_maintenance.rs:260 (RSI↔REA 3.6)"),
        );
        {
            let mut engine = EvolutionEngine::new(&mut reg);
            engine
                .execute(engine.plan_mature(id.clone()))
                .expect("有 wiring_evidence 时 C1→C2 应通过");
        }
        let n = reg.nodes.get(&id).unwrap();
        assert_eq!(
            n.constellation,
            ConstellationLevel::C2IntegrationTest,
            "C1→C2 晋升后应为 c2integrationtest, 实得 {:?}",
            n.constellation
        );
    }

    #[test]
    fn execute_synthesize_appends_to_harness_syntheses() {
        let (mut reg, id) = seeded_registry();
        {
            let mut engine = EvolutionEngine::new(&mut reg);
            let plan = engine.plan_harness_synthesize(
                id.clone(),
                "dark_web_osint".into(),
                "modular search/scrape/llm".into(),
            );
            engine.execute(plan).unwrap();
        }
        let node = reg.get(&id).unwrap();
        let arr = node
            .metadata
            .get("harness_syntheses")
            .unwrap()
            .as_array()
            .unwrap();
        assert_eq!(arr.len(), 1);
        assert_eq!(arr[0]["task_signature"].as_str().unwrap(), "dark_web_osint");
    }

    #[test]
    fn execute_compound_archive_aggregates_perf_signals() {
        let (mut reg, id) = seeded_registry();
        {
            let mut engine = EvolutionEngine::new(&mut reg);
            let p1 = serde_json::json!({ "reliability": 0.82 });
            let p2 = serde_json::json!({ "reliability": 0.91 });
            let plan1 = engine.plan_compound_archive(id.clone(), p1);
            engine.execute(plan1).unwrap();
            let plan2 = engine.plan_compound_archive(id.clone(), p2);
            engine.execute(plan2).unwrap();
        }
        let node = reg.get(&id).unwrap();
        let arr = node
            .metadata
            .get("compounding_archive")
            .unwrap()
            .as_array()
            .unwrap();
        assert_eq!(
            arr.len(),
            2,
            "compounding archive should aggregate perf signals"
        );
    }

    #[test]
    fn execute_repair_marks_node_repaired() {
        let (mut reg, id) = seeded_registry();
        {
            let mut engine = EvolutionEngine::new(&mut reg);
            let plan = engine.plan_harness_repair(id.clone(), "stabilize deauth loop".into());
            engine.execute(plan).unwrap();
        }
        let node = reg.get(&id).unwrap();
        assert_eq!(
            node.metadata.get("harness_repaired"),
            Some(&serde_json::Value::Bool(true))
        );
    }

    #[test]
    fn mature_c0_rejected_when_provides_empty() {
        // C0→C1 门的另一半: provides 为空 ⇒ 必须拒绝。
        // (2026-10-12 变异实测: 只测「通过」路径时, 把门改成永远通过也能
        //  让测试全绿 —— 即「报 PASS 却结构上不可能失败」的假门。)
        let mut reg = CapabilityTreeRegistry::new();
        let id = "nt_mind::rsi_exam_noprov".to_string();
        let node = CapabilityNode::new_primitive(id.clone(), Domain::Mind, vec![]);
        reg.register(node).unwrap();
        let mut engine = EvolutionEngine::new(&mut reg);
        let plan = engine.plan_mature(id.clone());
        let err = engine
            .execute(plan)
            .expect_err("provides 为空时 C0→C1 必须拒绝");
        let msg = format!("{err}");
        assert!(
            msg.contains("provides"),
            "拒绝理由应提及 provides, 实得: {msg}"
        );
        let n = reg.nodes.get(&id).unwrap();
        assert_eq!(
            n.constellation,
            ConstellationLevel::C0Compile,
            "被拒后 constellation 不得变化, 实得 {:?}",
            n.constellation
        );
    }

    #[test]
    fn mature_candidates_lists_c0_with_provides_as_eligible() {
        // C0 + provides 非空 ⇒ 候选扫描应列为 eligible, 且扫描本身不得改动 registry。
        let mut reg = CapabilityTreeRegistry::new();
        let id = "nt_mind::cand_ok".to_string();
        let node = CapabilityNode::new_primitive(id.clone(), Domain::Mind, vec!["tag_a".into()]);
        reg.register(node).unwrap();
        let mut engine = EvolutionEngine::new(&mut reg);
        let (eligible, blocked) = engine.mature_candidates();
        assert_eq!(eligible.len(), 1, "应有 1 个 eligible, 实得 {eligible:?}");
        assert_eq!(eligible[0].0, id);
        assert_eq!(eligible[0].1, "c0compile");
        assert_eq!(eligible[0].2, "c1unittest");
        assert!(blocked.is_empty(), "不应有 blocked, 实得 {blocked:?}");
        // 只读契约: 扫描后节点仍在 C0。
        let n = reg.nodes.get(&id).unwrap();
        assert_eq!(n.constellation, ConstellationLevel::C0Compile);
    }

    #[test]
    fn mature_candidates_marks_c1_without_wiring_as_blocked() {
        // C1 无 wiring_evidence ⇒ 候选扫描应列为 blocked 且理由提及证据门。
        let mut reg = CapabilityTreeRegistry::new();
        let id = "nt_mind::cand_blocked".to_string();
        let node = CapabilityNode::new_primitive(id.clone(), Domain::Mind, vec!["tag_b".into()]);
        reg.register(node).unwrap();
        let mut engine = EvolutionEngine::new(&mut reg);
        engine
            .execute(engine.plan_mature(id.clone()))
            .expect("C0→C1 通过");
        let (eligible, blocked) = engine.mature_candidates();
        assert!(eligible.is_empty(), "不应有 eligible, 实得 {eligible:?}");
        assert_eq!(blocked.len(), 1, "应有 1 个 blocked, 实得 {blocked:?}");
        assert_eq!(blocked[0].0, id);
        assert!(
            blocked[0].1.contains("wiring_evidence") || blocked[0].1.contains("gate"),
            "拒绝理由应提及证据门, 实得: {}",
            blocked[0].1
        );
    }
}

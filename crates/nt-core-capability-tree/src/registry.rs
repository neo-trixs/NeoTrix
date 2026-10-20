//! 能力注册表

use crate::epistemic::Epistemic;
use crate::evolution::{EvolutionAction, EvolutionPlan};
use crate::node::{ConstellationLevel, Domain, EvolutionOp, NodeLayer};
pub use crate::node::CapabilityNode;
use indexmap::IndexMap;
use petgraph::visit::EdgeRef;
use petgraph::Direction;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, VecDeque};
use thiserror::Error;

/// 成熟度审计发现 (E2 虚标治理)
#[derive(Debug, Clone)]
pub struct MaturityFinding {
    pub id: String,
    pub claimed: ConstellationLevel,    // 声称的 ConstellationLevel
    pub supported: ConstellationLevel,  // 证据链实际支撑的最高等级
    pub domain: Domain,
    /// 「未解析」一等状态 (TODO 4.2, 2026-09-28): `supported` 这个数字究竟
    /// 是**真实上限**, 还是**我们目前能证明的地板**。
    ///
    /// 证据缺失时二者不可区分(见 `epistemic` 模块), 故显式携带此轴,
    /// 避免 CI 门禁把「没登记证据」印成「已查清不够格」。
    pub epistemic: Epistemic,
}

/// 最短路径结果 (意识能力网最优解路由)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShortestPath {
    /// 从起点到终点的节点 id 序列 (含两端)
    pub path: Vec<String>,
    /// 跳数 (边数)
    pub hops: usize,
    /// 加权成本 (成熟度折扣后; 越低越优)
    pub cost: f64,
}

#[derive(Debug, Error)]
pub enum RegistryError {
    #[error("节点已存在: {0}")]
    AlreadyExists(String),
    #[error("节点不存在: {0}")]
    NotFound(String),
    #[error("依赖循环: {0} -> {1}")]
    CircularDependency(String, String),
    #[error("非法层级跨度: {0} (L{1}) 依赖 {2} (L{3})")]
    InvalidLayerSpan(String, u8, String, u8),
    #[error("序列化错误: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("IO 错误: {0}")]
    Io(#[from] std::io::Error),
    #[error("验证失败: {0}")]
    Validation(String),
}

/// 注册表核心
#[derive(Debug, Clone)]
pub struct CapabilityTreeRegistry {
    pub nodes: IndexMap<String, CapabilityNode>,  // id -> node
    domain_index: HashMap<Domain, Vec<String>>,
    layer_index: HashMap<NodeLayer, Vec<String>>,
    constellation_index: HashMap<u8, Vec<String>>,  // C0-C6 -> node ids
    provides_index: HashMap<String, Vec<String>>,   // capability tag -> node ids
    dag: petgraph::Graph<String, ()>,               // 依赖图
    node_indices: HashMap<String, petgraph::graph::NodeIndex>,
    /// 经验驱动迭代目标 (distill 蒸馏写入, scan --apply 消费)
    /// 值结构: {domain, capability, action, rationale, signal, promoted_at}
    pub experience_targets: Vec<serde_json::Value>,
    /// 两阶段加载: 加载期间延迟依赖警告, 全部注册后统一校验 —
    /// 消除 JSON 数组加载顺序造成的前向声明误报 (requires 可引用后注册节点)。
    defer_dep_warnings: bool,
    pending_dep_warnings: Vec<(String, String)>,  // (dependency, consumer)
}

impl Default for CapabilityTreeRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl CapabilityTreeRegistry {
    /// **按「能力标签」反查节点 id**（2026-10-04 新增）。
    ///
    /// **为什么这是缺失的那座桥**（实测得来的结构事实）：
    /// 能力树与能力路由**用两个不同的 id 空间**：
    /// - 能力树节点 id：`NT-MEMORY::trade::trade_product_spec`
    /// - 路由表标签（`nt_capability_bridge::ROUTE_TABLE` 第三列）：
    ///  `hybrid_retrieval` / `vector_storage` / `consciousness_tree` …
    /// ⇒ **两者之间没有任何通路**，所以「路由决策」永远变不成
    /// 「一个可派发的能力」⇒ **这正是「注册了但没调用」的结构性根因**。
    ///
    /// 而 `provides` **本来就是这两者的连接键**：
    /// `CapabilityNode::new_primitive(id, domain, vec![provides…])` 的第三参
    /// 就是「本节点提供哪些能力标签」，索引 `provides_index` 已在维护它 ——
    /// **索引一直存在，只是没有任何 API 暴露它** ⇒ **死索引**。
    ///
    /// 返回全部命中的 id（一个标签可能由多个节点提供，
    /// 不擅自挑一个 —— 挑谁是**策略问题**，不该藏在取数函数里）。
    pub fn nodes_providing(&self, capability_tag: &str) -> Vec<String> {
        let mut v = self.provides_index.get(capability_tag).cloned().unwrap_or_default();
        // 排序 ⇒ 输出确定（本 crate 一贯的确定性纪律）
        v.sort();
        v.dedup();
        v
    }

    pub fn new() -> Self {
        Self {
            nodes: IndexMap::new(),
            domain_index: HashMap::new(),
            layer_index: HashMap::new(),
            constellation_index: HashMap::new(),
            provides_index: HashMap::new(),
            dag: petgraph::Graph::new(),
            node_indices: HashMap::new(),
            experience_targets: Vec::new(),
            defer_dep_warnings: false,
            pending_dep_warnings: Vec::new(),
        }
    }

    /// 两阶段加载模式开关 (cli.rs load_registry 调用)。
    pub fn set_defer_dep_warnings(&mut self, defer: bool) {
        self.defer_dep_warnings = defer;
    }

    /// 全部节点注册后统一校验依赖 — 仅报告真实无法解析的 requires。
    /// 前向声明 (后续节点已注册) 自动消解, 不产生警告。
    pub fn validate_dependencies(&self) -> Vec<(String, String)> {

        let mut unresolved = Vec::new();
        for node in self.nodes.values() {
            for req in &node.requires {
                let resolved = self.nodes.contains_key(req) || self.provides_index.contains_key(req);
                if !resolved {
                    unresolved.push((req.clone(), node.id.clone()));
                }
            }
        }
        for (dep, node) in &unresolved {
            eprintln!(
                "[capability_tree] WARNING: dependency '{}' not yet registered for node '{}'",
                dep, node
            );
        }
        unresolved
    }

    /// 注册新节点
    /// 生成节点契约审计报告 (P1 推广: 能力网节点强制 input/output_schema + fallback 链契约)。
    /// 契约通过 metadata 承载: metadata["input_schema"], metadata["output_schema"],
    /// metadata["fallback_chain"] (字符串数组)。缺失即违规 (true)。
    /// 审计为只读, 不阻塞注册 — 保持对既有 100+ 节点的向后兼容 (R-P42 强化现有节点, 非强制改写)。
    /// `contract_deferred` 标记: 由 P1 写门注入的占位, 表明节点尚无真实契约 (计入违规缺口,
    /// 但可由自动补全流程后续补齐 — 审计报告据此区分 deferred vs 缺项)。
    pub fn contract_violations(&self) -> Vec<(String, Vec<String>)> {
        self.nodes
            .iter()
            .filter_map(|(id, node)| {
                let mut missing = Vec::new();
                for key in ["input_schema", "output_schema"] {
                    if !node.metadata.contains_key(key) {
                        missing.push(format!("missing {key}"));
                    }
                }
                if !node.metadata.contains_key("fallback_chain") {
                    missing.push("missing fallback_chain".to_string());
                }
                if node.metadata.get("contract_deferred").and_then(|v| v.as_bool()) == Some(true) {
                    missing.push("contract_deferred".to_string());
                }
                if missing.is_empty() {
                    None
                } else {
                    Some((id.clone(), missing))
                }
            })
            .collect()
    }

    /// 契约履约率 (0.0-1.0) — 供 consciousness_status / 审查报告引用
    pub fn contract_compliance(&self) -> f64 {
        let total = self.nodes.len();
        if total == 0 {
            return 1.0;
        }
        let compliant = total - self.contract_violations().len();
        compliant as f64 / total as f64
    }

    /// 注册节点
    pub fn register(&mut self, node: CapabilityNode) -> Result<(), RegistryError> {
        if self.nodes.contains_key(&node.id) {
            return Err(RegistryError::AlreadyExists(node.id));
        }

        // 验证依赖存在: requires 可引用节点 ID 或 provides tag (双命名空间)。
        // 修复: 仅查 provides_index 会误报所有节点 ID 引用 (requires 语义是 ID)。
        for req in &node.requires {
            let resolved = self.nodes.contains_key(req) || self.provides_index.contains_key(req);
            if !resolved {
                // 允许前向声明，但发出警告 (两阶段加载模式: 延迟到 validate_dependencies)
                if self.defer_dep_warnings {
                    self.pending_dep_warnings.push((req.clone(), node.id.clone()));
                } else {
                    eprintln!("[capability_tree] WARNING: dependency '{}' not yet registered for node '{}'", req, node.id);
                }
            }
        }

        // 添加到 DAG
        let idx = self.dag.add_node(node.id.clone());
        self.node_indices.insert(node.id.clone(), idx);

        // 建立依赖边 (幂等: requires 中重复或已存在的边跳过, 防平行边)
        for req in &node.requires {
            if let Some(&req_idx) = self.node_indices.get(req) {
                if self.dag.find_edge(idx, req_idx).is_none() {
                    self.dag.add_edge(idx, req_idx, ());
                }
            }
        }

        // 检查循环依赖
        if petgraph::algo::is_cyclic_directed(&self.dag) {
            // 回滚
            self.dag.remove_node(idx);
            self.node_indices.remove(&node.id);
            return Err(RegistryError::CircularDependency(node.id, "circular".into()));
        }

        // 更新索引
        let id = node.id.clone();
        let domain = node.domain;
        let layer = node.layer;
        let constellation = node.constellation as u8;
        let provides = node.provides.clone();

        self.domain_index.entry(domain).or_default().push(id.clone());
        self.layer_index.entry(layer).or_default().push(id.clone());
        self.constellation_index.entry(constellation).or_default().push(id.clone());
        for tag in provides {
            self.provides_index.entry(tag).or_default().push(id.clone());
        }

        self.nodes.insert(id, node);
        Ok(())
    }

    /// 获取节点
    pub fn get(&self, id: &str) -> Option<&CapabilityNode> {
        self.nodes.get(id)
    }

    /// 可变获取
    pub fn get_mut(&mut self, id: &str) -> Option<&mut CapabilityNode> {
        self.nodes.get_mut(id)
    }

    /// 删除节点 (仅允许无依赖者时)
    pub fn remove(&mut self, id: &str) -> Result<CapabilityNode, RegistryError> {
        // **先校验、后改动**（2026-10-08 修状态损坏）。
        //
        // 原实现先 `self.nodes.shift_remove(id)` 再因 `dependents` 非空早退
        // `Err(CircularDependency)` ⇒ **失败后节点已从 `nodes` 消失**，
        // 而 `node_indices` / `dag` / `domain_index` / `layer_index` /
        // `constellation_index` / `provides_index` 的清理都在早退**之后**
        // ⇒ 返回 Err 之后注册表处于**不一致状态**：节点查不到，但索引与
        // DAG 仍指向它。任何基于 `remove` 的热拔插都会踩到它。
        let node = self
            .nodes
            .get(id)
            .cloned()
            .ok_or_else(|| RegistryError::NotFound(id.to_string()))?;

        if !node.dependents.is_empty() {
            return Err(RegistryError::CircularDependency(
                id.to_string(),
                format!("has dependents: {:?}", node.dependents),
            ));
        }

        // 校验通过 ⇒ 现在才真正移除（此时不会失败）
        let node = self
            .nodes
            .shift_remove(id)
            .ok_or(RegistryError::NotFound(id.to_string()))?;

        // 从 DAG 移除
        if let Some(&idx) = self.node_indices.get(id) {
            self.dag.remove_node(idx);
            self.node_indices.remove(id);
        }

        // 更新索引
        if let Some(v) = self.domain_index.get_mut(&node.domain) {
            v.retain(|x| x != id);
        }
        if let Some(v) = self.layer_index.get_mut(&node.layer) {
            v.retain(|x| x != id);
        }
        if let Some(v) = self.constellation_index.get_mut(&(node.constellation as u8)) {
            v.retain(|x| x != id);
        }
        for tag in &node.provides {
            if let Some(v) = self.provides_index.get_mut(tag) {
                v.retain(|x| x != id);
            }
        }

        // 从依赖者的 dependents 移除
        for req in &node.requires {
            if let Some(dep_node) = self.nodes.get_mut(req) {
                dep_node.remove_dependent(id);
            }
        }

        Ok(node)
    }

    /// 添加依赖关系
    pub fn add_dependency(&mut self, from: &str, to: &str) -> Result<(), RegistryError> {
        let from_idx = *self.node_indices.get(from).ok_or_else(|| RegistryError::NotFound(from.into()))?;
        let to_idx = *self.node_indices.get(to).ok_or_else(|| RegistryError::NotFound(to.into()))?;

        // 检查层级跨度 (L0 只能被 L1+ 依赖，不能依赖 L3+ 等)
        let from_node = &self.nodes[from];
        let to_node = &self.nodes[to];
        let from_layer = from_node.layer as u8;
        let to_layer = to_node.layer as u8;
        
        // 允许向下依赖 (高层依赖低层)，禁止向上依赖超过 1 层
        if to_layer > from_layer + 1 {
            // 加载期容忍: 历史注册表可能含 L2->L4 等跨层依赖, CLI 必须能加载自身注册表
            // (R-P42 兼容性)。运行时显式 add_dependency 仍严格拒绝 (defer_dep_warnings=false)。
            if self.defer_dep_warnings {
                eprintln!(
                    "[capability_tree] WARNING: 层级跨度 (加载期容忍) {} (L{}) -> {} (L{})",
                    from, from_layer, to, to_layer
                );
                return Ok(());
            }
            return Err(RegistryError::InvalidLayerSpan(
                from.into(), from_layer, to.into(), to_layer
            ));
        }

        // 幂等守卫: 边已存在则跳过 (petgraph Graph 是 multigraph, 允许平行边;
        // load→save 循环会累加重复边, 污染能力网统计与最优解路由)。
        if self.dag.find_edge(from_idx, to_idx).is_some() {
            self.sync_dependency_fields(from, to);
            return Ok(());
        }

        self.dag.add_edge(from_idx, to_idx, ());
        
        if petgraph::algo::is_cyclic_directed(&self.dag) {
            // 回滚刚加的边；边必然存在（add_edge 刚成功），但防御性处理避免 panic。
            if let Some(edge) = self.dag.find_edge(from_idx, to_idx) {
                self.dag.remove_edge(edge);
            }
            return Err(RegistryError::CircularDependency(from.into(), to.into()));
        }

        self.sync_dependency_fields(from, to);
        Ok(())
    }

    /// 同步双向依赖字段 (dependents + requires)。
    ///
    /// 语义: 保证 DAG 边与节点字段一致 — dependents 记录"谁依赖我",
    /// requires 记录"我依赖谁" (与 DAG node_indices 一致)。add_dependency
    /// 新建边与幂等命中 (边已存在) 两条路径都调用, 确保字段同步。
    fn sync_dependency_fields(&mut self, from: &str, to: &str) {
        if let Some(node) = self.nodes.get_mut(to) {
            node.add_dependent(from.into());
        }
        if let Some(node) = self.nodes.get_mut(from) {
            if !node.requires.iter().any(|r| r == to) {
                node.requires.push(to.to_string());
            }
        }
    }

    /// 查询: 按领域
    pub fn by_domain(&self, domain: Domain) -> Vec<&CapabilityNode> {
        self.domain_index.get(&domain)
            .map(|ids| ids.iter().filter_map(|id| self.nodes.get(id)).collect())
            .unwrap_or_default()
    }

    /// 查询: 按层级
    pub fn by_layer(&self, layer: NodeLayer) -> Vec<&CapabilityNode> {
        self.layer_index.get(&layer)
            .map(|ids| ids.iter().filter_map(|id| self.nodes.get(id)).collect())
            .unwrap_or_default()
    }

    /// 查询: 按星座等级
    pub fn by_constellation(&self, level: u8) -> Vec<&CapabilityNode> {
        self.constellation_index.get(&level)
            .map(|ids| ids.iter().filter_map(|id| self.nodes.get(id)).collect())
            .unwrap_or_default()
    }

    /// 查询: 按提供能力标签
    pub fn by_provides(&self, tag: &str) -> Vec<&CapabilityNode> {
        self.provides_index.get(tag)
            .map(|ids| ids.iter().filter_map(|id| self.nodes.get(id)).collect())
            .unwrap_or_default()
    }

    /// 查询: 所有 L0 Primitive
    pub fn all_primitives(&self) -> Vec<&CapabilityNode> {
        self.by_layer(NodeLayer::L0Primitive)
    }

    /// 查询: 所有待晋升节点 (Cn 全绿 + 无阻塞)
    pub fn promotable_nodes(&self) -> Vec<&CapabilityNode> {
        self.nodes.values()
            .filter(|n| !n.deprecated && n.constellation.next().is_some())
            .collect()
    }

    /// 查询: 孤儿节点 (无 dependents 且非入口点)
    /// 排除有 wiring_evidence 的节点: wiring_evidence 是 T3 生产接线证明
    /// (被生产代码直接调用, 消费链超出能力树 dependents 边), 不属孤儿。
    pub fn orphan_nodes(&self) -> Vec<&CapabilityNode> {
        self.nodes.values()
            .filter(|n| n.dependents.is_empty() && !n.is_constellation())
            .filter(|n| {
                !n.metadata
                    .get("wiring_evidence")
                    .and_then(|v| v.as_str())
                    .map(|s| !s.is_empty())
                    .unwrap_or(false)
            })
            .collect()
    }

    /// 查询: 过期节点 (C0/C1 超 3 周期无更新)
    pub fn stale_nodes(&self, cycles_threshold: u32) -> Vec<&CapabilityNode> {
        // 简化: 基于 evolution_log 的最后 cycle 判断
        // 缺陷修复 (R-P42 吸收): 新注册节点 (evolution_log 为空或仅 1 条吸收记录)
        // 不应被误判为 stale — stale 只针对"已存在多 cycle 但无新演化"的节点。
        // 判定: 有 >=2 条演化记录 (非吸收期) 且记录数 < 阈值 → stale。
        // 缺陷修复 (R-P42 吸收): 末条演化为 Maturation/Budding (近期刚晋升/刚创建)
        // 的节点不判 stale — 刚晋升到 C1 的节点 log 恰好 2 条会被误判"建了又删"。
        self.nodes.values()
            .filter(|n| {
                n.constellation as u8 <= 1 &&
                n.evolution_log.len() >= 2 &&
                n.evolution_log.len() < cycles_threshold as usize &&
                // 末条演化若为 Maturation/Budding → 近期有演化活动, 跳过 stale 判定
                !matches!(
                    n.evolution_log.last().map(|e| &e.op),
                    Some(EvolutionOp::Maturation) | Some(EvolutionOp::Budding)
                )
            })
            .collect()
    }

    /// 获取依赖拓扑序 (用于构建顺序)
    pub fn topological_order(&self) -> Result<Vec<String>, RegistryError> {
        use petgraph::algo::toposort;
        let order = toposort(&self.dag, None)
            .map_err(|_| RegistryError::CircularDependency("graph".into(), "has cycles".into()))?;
        Ok(order.into_iter().map(|idx| self.dag[idx].clone()).collect())
    }

    /// 获取反向依赖 (谁依赖我)
    pub fn reverse_dependencies(&self, id: &str) -> Vec<String> {
        self.nodes.get(id).map(|n| n.dependents.clone()).unwrap_or_default()
    }

    /// 获取直接依赖 (我依赖谁)
    pub fn direct_dependencies(&self, id: &str) -> Vec<String> {
        self.nodes.get(id).map(|n| n.requires.clone()).unwrap_or_default()
    }

    /// 统计信息
    pub fn stats(&self) -> RegistryStats {
        let mut by_domain = HashMap::new();
        let mut by_layer = HashMap::new();
        let mut by_constellation = HashMap::new();

        for node in self.nodes.values() {
            *by_domain.entry(node.domain.as_str().to_string()).or_insert(0) += 1;
            *by_layer.entry(node.layer.as_str().to_string()).or_insert(0) += 1;
            *by_constellation.entry(node.constellation.as_str().to_string()).or_insert(0) += 1;
        }

        RegistryStats {
            total_nodes: self.nodes.len(),
            by_domain,
            by_layer,
            by_constellation,
            deprecated_count: self.nodes.values().filter(|n| n.deprecated).count(),
            primitive_count: self.all_primitives().len(),
        }
    }

    /// 成熟度真相反查 (只读): 返回所有"声称成熟度 > 证据支撑成熟度"的虚标节点。
    ///
    /// 历史存量节点直接写 JSON 绕过 D16 `promotion_evidence_gate`, 导致声称值虚高。
    /// 本方法用 `evidence_supported_constellation` 复算真实支撑等级, 与 registry 中声称值比对。
    pub fn maturity_audit(&self) -> Vec<MaturityFinding> {
        self.nodes
            .values()
            .filter(|n| !n.deprecated)
            .map(|n| {
                let supported = n.evidence_supported_constellation();
                (n, supported)
            })
            .filter(|(n, supported)| n.constellation > *supported)
            .map(|(n, supported)| MaturityFinding {
                id: n.id.clone(),
                claimed: n.constellation,
                supported,
                domain: n.domain,
                epistemic: Epistemic::of(&n.metadata),
            })
            .collect()
    }

    /// 降标虚标节点到证据支撑等级 (E2 写回, 可逆转: 后续补 evidence 可 re-mature)。
    /// 每个降标节点追加 EvolutionLogEntry (op=Maturation, note 标注 audit 来源)。
    pub fn demote_mislabeled(&mut self, cycle: &str) -> usize {
        let findings = self.maturity_audit();
        let mut count = 0;
        for f in findings {
            if let Some(node) = self.nodes.get_mut(&f.id) {
                if node.constellation > f.supported {
                    node.constellation = f.supported;
                    node.record_evolution(crate::node::EvolutionLogEntry {
                        cycle: cycle.to_string(),
                        op: crate::node::EvolutionOp::Maturation,
                        from_nodes: vec![],
                        to_node: Some(node.id.clone()),
                        note: format!(
                            "E2 maturity audit: demoted {}->{} (no evidence, D16 gate)",
                            f.claimed.as_str(), f.supported.as_str()
                        ),
                        timestamp: chrono::Utc::now(),
                                        runeword_change: None,
                    });
                    count += 1;
                }
            }
        }
        count
    }

    /// 检查是否存在循环依赖
    pub fn has_cycles(&self) -> bool {
        petgraph::algo::is_cyclic_directed(&self.dag)
    }

    /// 导出为可序列化结构 (边去重: petgraph multigraph 可能含平行边,
    /// 历史遗留 load→save 循环产生的重复边不再写出)。
    pub fn export(&self) -> RegistryExport {
        let mut edges = Vec::new();
        let mut seen: std::collections::HashSet<(String, String)> = std::collections::HashSet::new();
        for edge in self.dag.edge_references() {
            let a_idx = edge.source();
            let b_idx = edge.target();
            let a = &self.dag[a_idx];
            let b = &self.dag[b_idx];
            if seen.insert((a.clone(), b.clone())) {
                edges.push((a.clone(), b.clone()));
            }
        }
        RegistryExport {
            nodes: self.nodes.values().cloned().collect(),
            edges,
            experience_targets: self.experience_targets.clone(),
        }
    }

    /// 持久化覆盖层合并 — 把提交的 overlay (`.neotrix/capability_overrides.json`)
    /// 合并到内存注册表之上, 使手动 durable 写入 (bud/strengthen/graft/mature/link)
    /// 在任何"从基础重新生成"之后仍生效。overlay 节点在冲突时优先 (win)。
    ///
    /// 合并语义 (安全/可加, 不破坏基础 DAG):
    /// - 新节点 (overlay 有, 基础无) → 直接注册 (bud 新建)。
    /// - 既有节点 → 覆盖 durable 字段 (constellation/layer/provides/requires/
    ///   rune_sockets/metadata/deprecated), 保留基础图的 dependents/created_at。
    /// - overlay 边 → 两端存在且不存在时补加依赖 (link/graft 的边)。
    /// - 注意: 不合并 experience_targets — 该区由 distill/auto-evolve 生成,
    ///   不属于手动 durable 写入, 合并会随 load→save 循环无限累积重复。
    ///
    /// 本函数**不认识墓碑**：`RegistryExport` 的形状被 `neotrix-core` 的
    /// struct literal 锁定 (`skill_tree.rs` 直接 `RegistryExport { nodes, edges,
    /// experience_targets }`) ⇒ **不能给它加字段** ⇒ 旧签名里没有删除位。
    ///   带删除语义的新路径见 `merge_overlay_with_tombstones`。
    ///   本函数保留旧签名是**兼容性义务**（`neotrix-core` 两处读点依赖它），
    ///   行为与 2026-10-20 之前**逐字一致**（回归锁见测试
    ///   `无删除标记的overlay_合并结果与旧行为逐字一致`）。
    pub fn merge_overlay(&mut self, o: &RegistryExport) {
        let overlay = RegistryOverlay {
            nodes: o.nodes.clone(),
            edges: o.edges.clone(),
            deleted_nodes: Vec::new(),
            deleted_edges: Vec::new(),
        };
        self.merge_overlay_with_tombstones(&overlay);
    }

    /// 覆盖层合并（**含删除语义**）。
    ///
    /// ## 删除标记格式（2026-10-20 定案）
    ///
    /// overlay 文件顶层的两个列表：
    ///
    /// ```json
    /// { "nodes": [...], "edges": [...],
    ///   "deleted_nodes": ["some::node::id"],
    ///   "deleted_edges": [["from::id", "to::id"]] }
    /// ```
    ///
    /// **为什么用顶层列表，而不是给元素加 `"deleted": true` 标记**：
    /// - `RegistryExport` 加不了字段（见 `merge_overlay` 的兼容性说明），
    ///   而**边是 `(String, String)` 元组 —— 元素级标记在边上无处安放**；
    /// - 顶层列表对节点/边**对称**，且人工 review 时
    ///   「加了什么 / 改了什么 / 删了什么」三段一眼可分；
    /// - 墓碑只携带 id / 端点，不需要伪造节点内容 ⇒ 与节点本体解耦。
    ///
    /// ## 挂边处理：删节点 ⇒ **级联删除它的所有关联边（双向）**
    ///
    /// 理由：注册表的自洽不变式要求 `requires` 全部可解析；留着指向已删节点的边
    /// 会造出**永远解析不了**的悬空依赖（每次加载刷警告、拓扑排序失真、
    /// `validate_dependencies` 的告警从此变成噪音）。
    /// 另一条路是「有 dependents 就报错」—— 但那让删除语义对**最常见的节点**
    /// （有下游依赖者）直接不可用，等于没有删除。
    /// ⇒ 选级联删除，并把悬空引用一并清理（消费者的 `requires`、
    ///   被依赖者的 `dependents`、各索引）。
    ///
    /// ## 顺序（幂等性依赖它）
    ///
    /// 节点 → 边 → 删边 → 删节点。删除阶段在后 ⇒ 同一 id 同时出现在
    /// `nodes` 与 `deleted_nodes` 时**墓碑优先**（不会「删了又复活」）。
    pub fn merge_overlay_with_tombstones(&mut self, o: &RegistryOverlay) {
        // 墓碑过滤集：**逐字**用 overlay 的 deleted_nodes（不看它当前是否存在）。
        //
        // 为什么不能用「当前存在的那些」：过滤集若随注册表状态变化，
        // 同一份 overlay 合并两次就会得到**不同的 requires** ⇒ 幂等性破。
        // 逐字搬运 ⇒ 合并结果只取决于 overlay 本身。
        let tombstones: Vec<String> = o.deleted_nodes.clone();
        // ① 节点：同名节点覆盖基础的 durable 字段；新节点直接注册。
        for node in &o.nodes {
            if let Some(existing) = self.nodes.get_mut(&node.id) {
                apply_overlay_fields(existing, node, &tombstones);
            } else {
                let _ = self.register(node.clone());
            }
        }
        // ② 边：两端都在且该依赖尚未存在时补加（link/graft 的边）。
        for (from, to) in &o.edges {
            if self.nodes.contains_key(from) && self.nodes.contains_key(to) {
                // 判据用 `requires`（不是 DAG 边）—— 与 2026-10-20 之前的旧实现
                // 逐字一致（历史上存在「requires 里有、DAG 里没有」的节点）。
                let already = self
                    .nodes
                    .get(from)
                    .map(|n| n.requires.contains(to))
                    .unwrap_or(false);
                if !already {
                    let _ = self.add_dependency(from, to);
                }
            }
        }
        // ③ 墓碑：删边。
        for (from, to) in &o.deleted_edges {
            self.remove_all_edges_between(from, to);
        }
        // ④ 墓碑：删节点（连带其所有关联边）。
        for id in &o.deleted_nodes {
            self.remove_node_cascade(id);
        }
    }

    /// 读取 overlay 文件 (`.neotrix/capability_overrides.json`)。
    /// 缺失/解析失败 → None (容忍: overlay 是可选的持久化层)。
    ///
    /// 本函数**不认识墓碑**：它按 `RegistryExport` 解析 ⇒ 文件里的
    ///   `deleted_nodes` / `deleted_edges` 会被 serde 静默丢弃。
    ///   要尊重删除语义请用 `load_overlay_strict`。
    ///   （保留旧签名是 `neotrix-core` 两处读点的兼容性义务。）
    pub fn load_overlay_file(path: &std::path::Path) -> Option<RegistryExport> {
        let json = std::fs::read_to_string(path).ok()?;
        serde_json::from_str(&json).ok()
    }

    /// 读取 overlay 文件（**含墓碑**）—— 严格：缺文件 / 坏 JSON ⇒ Err（不静默）。
    ///
    /// 与 `load_overlay_file` 的差别只有一处：**不丢墓碑 + 不吞错误**。
    ///
    /// 额外守卫：文件必须至少含一个已知键（`nodes` / `edges` / 墓碑之一）
    /// ⇒ 空/截断的文件**不被静默当成「没有手动改动」** ——
    /// 那会让 durable 写入无声消失（比报错更坏）。
    pub fn load_overlay_strict(path: &std::path::Path) -> Result<RegistryOverlay, String> {
        let json = std::fs::read_to_string(path)
            .map_err(|e| format!("读 overlay 失败 {}: {e}", path.display()))?;
        let value: serde_json::Value = serde_json::from_str(&json)
            .map_err(|e| format!("overlay 解析失败 {}: {e}", path.display()))?;
        let known = ["nodes", "edges", "deleted_nodes", "deleted_edges"];
        let has_known = value
            .as_object()
            .map(|o| known.iter().any(|k| o.contains_key(*k)))
            .unwrap_or(false);
        if !has_known {
            return Err(format!(
                "overlay 文件 {} 既无 nodes/edges 也无墓碑 ⇒ 疑似空/损坏，拒绝静默当空",
                path.display()
            ));
        }
        serde_json::from_value::<RegistryOverlay>(value)
            .map_err(|e| format!("overlay 解析失败 {}: {e}", path.display()))
    }

    /// 边是否存在（DAG 判据）。
    pub fn has_edge(&self, from: &str, to: &str) -> bool {
        match (self.node_indices.get(from), self.node_indices.get(to)) {
            (Some(&f), Some(&t)) => self.dag.find_edge(f, t).is_some(),
            _ => false,
        }
    }

    /// 删除一条边（from → to），并同步清理两端的 `requires` / `dependents`。
    /// 返回被删掉的边数（0 = 该边不存在 ⇒ 空操作）。
    ///
    /// **为什么要返回计数**：真 delta 只该记录**真正生效**的墓碑 ——
    /// 对不存在的边写墓碑是空操作，进 delta 只会让它虚胖。
    pub fn remove_all_edges_between(&mut self, from: &str, to: &str) -> usize {
        let (Some(&f), Some(&t)) = (self.node_indices.get(from), self.node_indices.get(to)) else {
            return 0;
        };
        // 先收集再删（petgraph 的边迭代借用 self.dag）。
        let edge_ids: Vec<petgraph::graph::EdgeIndex> = self
            .dag
            .edges_directed(f, Direction::Outgoing)
            .filter(|e| e.target() == t)
            .map(|e| e.id())
            .collect();
        for e in &edge_ids {
            self.dag.remove_edge(*e);
        }
        if let Some(node) = self.nodes.get_mut(from) {
            node.requires.retain(|r| r != to);
        }
        if let Some(node) = self.nodes.get_mut(to) {
            node.dependents.retain(|d| d != from);
        }
        edge_ids.len()
    }

    /// 删除节点并**级联删除它的所有关联边（双向）**。
    /// 返回 true = 节点确实存在并被删除（false = 空操作，保证幂等）。
    ///
    /// 与既有 `remove` 的差别：`remove` 遇到有 dependents 的节点会**报错**
    /// （保护「不能删还有人依赖的节点」）；本方法是 overlay 墓碑的执行器，
    /// 语义是「人工明确要删」⇒ 级联清理，不报错。
    pub fn remove_node_cascade(&mut self, id: &str) -> bool {
        let Some(idx) = self.node_indices.get(id).copied() else {
            return false;
        };
        // 先摘边（收集时避免与后续可变借用冲突）。
        let mut outgoing: Vec<String> = Vec::new();
        let mut incoming: Vec<String> = Vec::new();
        for e in self.dag.edges_directed(idx, Direction::Outgoing) {
            outgoing.push(self.dag[e.target()].clone());
        }
        for e in self.dag.edges_directed(idx, Direction::Incoming) {
            incoming.push(self.dag[e.source()].clone());
        }
        for to in &outgoing {
            self.remove_all_edges_between(id, to);
        }
        for from in &incoming {
            self.remove_all_edges_between(from, id);
        }

        let Some(node) = self.nodes.shift_remove(id) else {
            return false;
        };
        self.dag.remove_node(idx);
        self.node_indices.remove(id);

        // 索引清理（与 `remove` 同口径 ⇒ 删干净，不留幽灵）。
        if let Some(v) = self.domain_index.get_mut(&node.domain) {
            v.retain(|x| x != id);
        }
        if let Some(v) = self.layer_index.get_mut(&node.layer) {
            v.retain(|x| x != id);
        }
        if let Some(v) = self.constellation_index.get_mut(&(node.constellation as u8)) {
            v.retain(|x| x != id);
        }
        for tag in &node.provides {
            if let Some(v) = self.provides_index.get_mut(tag) {
                v.retain(|x| x != id);
            }
        }
        // 依赖者的 dependents 清理（历史遗留的「requires 有、DAG 无」也要清）。
        for req in &node.requires {
            if let Some(dep) = self.nodes.get_mut(req) {
                dep.dependents.retain(|d| d != id);
            }
        }
        true
    }

    /// 经验目标 → 演化计划 (断链 #2 修复: 后台自动消费 experience_targets)。
    ///
    /// 消费 distill 蒸馏写入的 experience_targets (capability_registry.json),
    /// 每个 target 映射为 Strengthen (已有节点提供该标签) 或 Budding (新 exp:: 节点)。
    /// 与 CLI `scan --apply` 的 experience_target_plans 逻辑一致, 抽为注册表公共 API
    /// 供后台自动进化 (handle_capability_auto_evolve) 复用 — 消除"仅 CLI 手动消费"断链。
    ///
    /// 注意: 本方法只生成计划, 不修改 experience_targets; 消费方执行后自行 clear()。
    pub fn plan_experience_targets(&self, cycle: &str) -> Vec<EvolutionPlan> {
        let mut plans = Vec::new();
        let targets = &self.experience_targets;
        if targets.is_empty() {
            return plans;
        }
        // 去重: 同域同标签只生成一个计划 (防重复 id 注册失败)
        let mut already_planned: std::collections::HashSet<String> = std::collections::HashSet::new();
        for t in targets {
            let Some(domain_s) = t.get("domain").and_then(|d| d.as_str()) else { continue };
            let Some(signal) = t.get("signal").and_then(|s| s.as_f64()) else { continue };
            let Some(rationale) = t.get("rationale").and_then(|r| r.as_str()) else { continue };
            let Some(domain) = Domain::parse(domain_s) else { continue };
            let capability_tag = t.get("capability").and_then(|c| c.as_str()).unwrap_or("").to_string();
            if capability_tag.is_empty() {
                continue;
            }
            // 意识体觉醒目标: 不映射能力节点, 仅记录 (消费在 NT-META 层)
            if capability_tag.starts_with("consciousness::") {
                continue;
            }
            if !already_planned.insert(format!("{}::{}", domain_s, capability_tag)) {
                continue;
            }
            // 找域内提供该标签的现有节点 → Strengthen; 缺失 → Bud
            let candidates: Vec<&CapabilityNode> = self
                .by_domain(domain)
                .into_iter()
                .filter(|n| n.provides.iter().any(|p| p == &capability_tag) && !n.deprecated)
                .collect();
            if let Some(target) = candidates.first() {
                plans.push(EvolutionPlan {
                    cycle: cycle.to_string(),
                    actions: vec![EvolutionAction::Strengthen {
                        node_id: target.id.clone(),
                        note: format!("{} | signal={:.2}", rationale, signal),
                    }],
                    rationale: format!("经验驱动: 强化 {} | {}", capability_tag, rationale),
                });
            } else {
                let new_id = format!("exp::nt-{}::{}", domain.as_str(), capability_tag);
                // 同名 exp:: 节点已存在 (含 deprecated): 不重复 Bud。
                // 该能力已沉淀为真实模块节点时由经验蒸馏切换目标, deprecated 占位不应复活。
                if self.nodes.contains_key(&new_id) {
                    continue;
                }
                plans.push(EvolutionPlan {
                    cycle: cycle.to_string(),
                    actions: vec![EvolutionAction::Budding {
                        new_node_id: new_id,
                        domain,
                        provides: vec![capability_tag.clone()],
                        layer: NodeLayer::L0Primitive,
                        note: format!("经验驱动新节点: {}", rationale),
                    }],
                    rationale: format!("经验驱动: 新建 {} | {}", capability_tag, rationale),
                });
            }
        }
        plans
    }

    /// exp:: 虚拟节点老化回收 (断链 #3 修复: exp:: 节点只增不灭)。
    ///
    /// 经验蒸馏 Bud 的 exp:: 虚拟节点是临时载体; 超过 `days` 天无任何演化活动
    /// (evolution_log 最新时间戳距今超过阈值) 说明该经验已不再被强化,
    /// 返回其 id 列表供 auto_scan 标记 deprecated / prune。
    /// 真实模块节点 (非 exp:: 前缀) 永不回收 — 回收只针对经验虚拟节点。
    pub fn aged_exp_nodes(&self, days: u64) -> Vec<String> {
        let cutoff = chrono::Utc::now() - chrono::Duration::days(days as i64);
        self.nodes
            .values()
            .filter(|n| n.id.starts_with("exp::"))
            .filter(|n| {
                // 无演化日志 → 视为从未活动, 直接老化
                let last = n.evolution_log.iter().map(|e| e.timestamp).max();
                match last {
                    Some(ts) => ts < cutoff,
                    None => true,
                }
            })
            .map(|n| n.id.clone())
            .collect()
    }

    // ─────────────────────────────────────────────────────────────
    // 最短路径智能算法 (意识能力网最优解路由)
    // ─────────────────────────────────────────────────────────────

    /// 节点成熟度权重: C0=1.0, C1=0.85, C2=0.7, C3=0.55, C4=0.4, C5=0.3, C6=0.2
    /// 越成熟 (高 C) 成本越低 → 算法倾向走已验证路径。
    fn maturity_weight(constellation: u8) -> f64 {
        match constellation {
            0 => 1.0,
            1 => 0.85,
            2 => 0.70,
            3 => 0.55,
            4 => 0.40,
            5 => 0.30,
            _ => 0.20,
        }
    }

    /// 多维最优解成本 (LoopX 吸收: maturity + evidence + gates)。
    ///
    /// 成本 = 成熟度权重 + evidence 修正 + deprecated 门禁惩罚。
    /// - maturity: 越成熟成本越低 (已验证路径)
    /// - evidence: evolution_log 条数 ≥3 → 有充分证据, −0.1; =0 → 无证据, +0.1
    /// - gates: deprecated 节点 → +5.0 (几乎不可选, 但允许兜底而非硬排除)
    fn node_cost(&self, node: &CapabilityNode) -> f64 {
        let mut cost = Self::maturity_weight(node.constellation as u8);
        let evidence = node.evolution_log.len();
        if evidence >= 3 {
            cost -= 0.1;
        } else if evidence == 0 {
            cost += 0.1;
        }
        if node.deprecated {
            cost += 5.0;
        }
        cost.max(0.05)
    }

    /// 路径总成本: 路径上所有节点 cost 之和。
    fn path_cost(&self, path: &[String]) -> f64 {
        path.iter()
            .map(|id| self.nodes.get(id).map(|n| self.node_cost(n)).unwrap_or(1.0))
            .sum()
    }

    /// BFS 最短依赖链: 从目标节点沿依赖边走到最近的 primitive (L0)。
    /// 返回跳数最少的路径 (无权最短路径)。
    pub fn shortest_path_to_primitive(&self, target: &str) -> Option<ShortestPath> {
        let target_idx = *self.node_indices.get(target)?;
        let mut prev: HashMap<petgraph::graph::NodeIndex, petgraph::graph::NodeIndex> = HashMap::new();
        let mut dist: HashMap<petgraph::graph::NodeIndex, usize> = HashMap::new();
        let mut queue: VecDeque<petgraph::graph::NodeIndex> = VecDeque::new();
        dist.insert(target_idx, 0);
        queue.push_back(target_idx);

        let mut found: Option<petgraph::graph::NodeIndex> = None;
        while let Some(cur) = queue.pop_front() {
            let cur_dist = dist[&cur];
            // 到达 primitive (无 requires) → 最短路径终点
            if self.nodes.get(&self.dag[cur]).map(|n| n.requires.is_empty()).unwrap_or(false) {
                found = Some(cur);
                break;
            }
            // 沿依赖边 (cur -> requires) 扩展
            for edge in self.dag.edges_directed(cur, Direction::Outgoing) {
                let next = edge.target();
                dist.entry(next).or_insert_with(|| {
                    prev.insert(next, cur);
                    queue.push_back(next);
                    cur_dist + 1
                });
            }
        }

        let end = found?;
        // 回溯路径
        let mut path = vec![self.dag[end].clone()];
        let mut cur = end;
        while let Some(&p) = prev.get(&cur) {
            path.push(self.dag[p].clone());
            cur = p;
        }
        path.reverse();
        let hops = path.len().saturating_sub(1);
        let cost = self.path_cost(&path);
        Some(ShortestPath { path, hops, cost })
    }

    /// 加权最优路径: 从 `from` 到 `to` 的 Dijkstra 最短路径。
    /// cost 语义: 路径上所有节点成本之和 (含两端, 与 BFS path_cost 一致)。
    /// 返回 None 表示不可达。
    pub fn optimal_path_between(&self, from: &str, to: &str) -> Option<ShortestPath> {
        let from_idx = *self.node_indices.get(from)?;
        let to_idx = *self.node_indices.get(to)?;
        if from_idx == to_idx {
            let cost = self.nodes.get(from).map(|n| self.node_cost(n)).unwrap_or(0.0);
            return Some(ShortestPath { path: vec![from.to_string()], hops: 0, cost });
        }

        // Dijkstra (手动维护距离表); dist[from] 含起点成本 (统一 cost 语义)
        let start_cost = self.nodes.get(from).map(|n| self.node_cost(n)).unwrap_or(0.0);
        let mut dist: HashMap<petgraph::graph::NodeIndex, f64> = HashMap::new();
        let mut prev: HashMap<petgraph::graph::NodeIndex, petgraph::graph::NodeIndex> = HashMap::new();
        let mut visited: std::collections::HashSet<petgraph::graph::NodeIndex> = std::collections::HashSet::new();
        dist.insert(from_idx, start_cost);

        loop {
            // 选未访问最小距离节点
            let cur = dist.iter()
                .filter(|(k, _)| !visited.contains(k))
                .min_by(|a, b| a.1.total_cmp(b.1))
                .map(|(k, _)| *k);
            let Some(cur) = cur else { break };
            if cur == to_idx { break; }
            visited.insert(cur);
            let cur_dist = dist[&cur];

            // 沿依赖边扩展 (cur -> requires)
            for edge in self.dag.edges_directed(cur, Direction::Outgoing) {
                let next = edge.target();
                if visited.contains(&next) { continue; }
                let w = self.nodes.get(&self.dag[next])
                    .map(|n| self.node_cost(n))
                    .unwrap_or(1.0);
                let nd = cur_dist + w;
                if nd < *dist.get(&next).unwrap_or(&f64::INFINITY) {
                    dist.insert(next, nd);
                    prev.insert(next, cur);
                }
            }
        }

        if !prev.contains_key(&to_idx) {
            return None;
        }
        // 回溯
        let mut path = vec![self.dag[to_idx].clone()];
        let mut cur = to_idx;
        while let Some(&p) = prev.get(&cur) {
            path.push(self.dag[p].clone());
            cur = p;
        }
        path.reverse();
        let hops = path.len().saturating_sub(1);
        let cost = dist.get(&to_idx).copied().unwrap_or(0.0);
        Some(ShortestPath { path, hops, cost })
    }

    /// 最优解路由: 给定目标能力 tag, 返回所有提供该能力的节点中
    /// 加权成本最低者 (LoopX 吸收: 多维最优解, 非单纯最短跳数)。
    pub fn optimal_provider(&self, capability_tag: &str) -> Option<ShortestPath> {
        let providers = self.by_provides(capability_tag);
        providers.iter()
            // 对每个 provider 计算"最优依赖链" (Dijkstra 加权),
            // 而非 BFS 最短跳数 — 成熟度 + evidence + gates 全部参与选优。
            .filter_map(|n| self.optimal_path_to_primitive(&n.id))
            .min_by(|a, b| a.cost.total_cmp(&b.cost))
    }

    /// 最优依赖链 (Dijkstra 加权): 从目标节点到最近 primitive 的
    /// 加权成本最低路径。与 BFS `shortest_path_to_primitive` 的区别:
    /// 使用多维 cost (成熟度 + evidence + deprecated 门禁) 而非跳数。
    pub fn optimal_path_to_primitive(&self, target: &str) -> Option<ShortestPath> {
        let target_idx = *self.node_indices.get(target)?;
        let mut dist: HashMap<petgraph::graph::NodeIndex, f64> = HashMap::new();
        let mut prev: HashMap<petgraph::graph::NodeIndex, petgraph::graph::NodeIndex> = HashMap::new();
        let mut visited: std::collections::HashSet<petgraph::graph::NodeIndex> = std::collections::HashSet::new();
        dist.insert(target_idx, 0.0);

        let mut found: Option<petgraph::graph::NodeIndex> = None;
        loop {
            let cur = dist.iter()
                .filter(|(k, _)| !visited.contains(k))
                .min_by(|a, b| a.1.total_cmp(b.1))
                .map(|(k, _)| *k);
            let Some(cur) = cur else { break };
            visited.insert(cur);
            let cur_dist = dist[&cur];
            // 到达 primitive (无 requires) → 最优路径终点 (贪心: 首个弹出的必为最优)
            if self.nodes.get(&self.dag[cur]).map(|n| n.requires.is_empty()).unwrap_or(false) {
                found = Some(cur);
                break;
            }
            for edge in self.dag.edges_directed(cur, Direction::Outgoing) {
                let next = edge.target();
                if visited.contains(&next) { continue; }
                let w = self.nodes.get(&self.dag[next])
                    .map(|n| self.node_cost(n))
                    .unwrap_or(1.0);
                let nd = cur_dist + w;
                if nd < *dist.get(&next).unwrap_or(&f64::INFINITY) {
                    dist.insert(next, nd);
                    prev.insert(next, cur);
                }
            }
        }

        let end = found?;
        // 回溯路径
        let mut path = vec![self.dag[end].clone()];
        let mut cur = end;
        while let Some(&p) = prev.get(&cur) {
            path.push(self.dag[p].clone());
            cur = p;
        }
        path.reverse();
        let hops = path.len().saturating_sub(1);
        let cost = dist.get(&end).copied().unwrap_or(0.0);
        Some(ShortestPath { path, hops, cost })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistryExport {
    pub nodes: Vec<CapabilityNode>,
    pub edges: Vec<(String, String)>,
    /// 经验驱动迭代目标 (distill 蒸馏写入, scan --apply 消费)。
    /// 默认空: 旧文件无此字段时兼容反序列化。
    #[serde(default)]
    pub experience_targets: Vec<serde_json::Value>,
}

// ============================================================================
// overlay / delta —— 「只存差异」的载体 (2026-10-20, ADR P0 动作 6)
// ============================================================================

/// overlay 文件的完整形态：注册表项 + **删除墓碑**。
///
/// ## 为什么不把墓碑塞进 `RegistryExport`
///
/// `RegistryExport` 的字段集被**跨 crate 锁定**：`neotrix-core` 的
/// `skill_tree.rs` 用 struct literal 直接构造它
/// （`RegistryExport { nodes, edges, experience_targets }`）⇒ **加字段即打断
/// 跨 crate 编译** ⇒ 墓碑只能落在**新类型**上。
///
/// ## 形状
///
/// ```json
/// { "nodes": [...], "edges": [...],
///   "deleted_nodes": ["id"], "deleted_edges": [["from", "to"]] }
/// ```
///
/// `nodes` / `edges` 允许省略（默认空）⇒ 纯墓碑文件也合法；
/// 老 overlay 文件（无墓碑键）**原样可读**（向后兼容）。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct RegistryOverlay {
    /// overlay 里的节点（相对基础可能是新增或覆盖）。
    #[serde(default)]
    pub nodes: Vec<CapabilityNode>,
    /// overlay 里的边。
    #[serde(default)]
    pub edges: Vec<(String, String)>,
    /// 墓碑：待删除的节点 id。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deleted_nodes: Vec<String>,
    /// 墓碑：待删除的边 (from, to)。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deleted_edges: Vec<(String, String)>,
}

/// **真 delta** —— 只存「相对**无 overlay 的基础注册表**」的差异。
///
/// ## 与 overlay 的区别只是「装了什么」，不是「什么格式」
///
/// - overlay：装着人工改动的**全量**（今天的 `.neotrix/capability_overrides.json`）；
/// - delta：只装**差异**（新增/变更的节点与边 + 删除墓碑），
///   **未改动的项一律不进** ⇒ 文件小、可 review、可手改。
///
/// 两者字段同构 ⇒ delta 可以直接当作 overlay 喂给
/// `merge_overlay_with_tombstones`（见 `apply_delta`）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegistryDelta {
    /// 格式标识：人工 review 时一眼看出「这是差异集，不是全量快照」。
    #[serde(default = "RegistryDelta::default_schema")]
    pub schema: String,
    /// 新增或**变更**的节点（未改动的节点一律不进）。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub nodes: Vec<CapabilityNode>,
    /// 新增的边（已存在的边不进）。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub edges: Vec<(String, String)>,
    /// 墓碑：被删除的节点 id。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deleted_nodes: Vec<String>,
    /// 墓碑：被删除的边 (from, to)。
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub deleted_edges: Vec<(String, String)>,
}

impl RegistryDelta {
    /// delta 文件的 schema 标识。
    pub fn default_schema() -> String {
        "nt.capability.delta/v1".to_string()
    }

    /// 该 delta 是否为空（无任何差异）—— 空 delta 是「合法但无信息」，
    /// 调用方据此决定「不必写盘」。
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
            && self.edges.is_empty()
            && self.deleted_nodes.is_empty()
            && self.deleted_edges.is_empty()
    }
}

impl Default for RegistryDelta {
    fn default() -> Self {
        Self {
            schema: Self::default_schema(),
            nodes: Vec::new(),
            edges: Vec::new(),
            deleted_nodes: Vec::new(),
            deleted_edges: Vec::new(),
        }
    }
}

impl From<&RegistryDelta> for RegistryOverlay {
    fn from(d: &RegistryDelta) -> Self {
        Self {
            nodes: d.nodes.clone(),
            edges: d.edges.clone(),
            deleted_nodes: d.deleted_nodes.clone(),
            deleted_edges: d.deleted_edges.clone(),
        }
    }
}

impl From<&RegistryOverlay> for RegistryDelta {
    /// **形状转换，不是 diff**：把一份 overlay 原样装进 delta 容器。
    /// 真正的 diff 请用 `compute_delta`。
    fn from(o: &RegistryOverlay) -> Self {
        Self {
            schema: Self::default_schema(),
            nodes: o.nodes.clone(),
            edges: o.edges.clone(),
            deleted_nodes: o.deleted_nodes.clone(),
            deleted_edges: o.deleted_edges.clone(),
        }
    }
}

/// overlay 覆盖既有节点时会被改写的字段集合（= `merge_overlay` 的语义边界）。
///
/// **单一事实源**：合并与 diff 共用这一份清单 ⇒ 「什么算改动」只有一个答案，
/// 不会出现「合并改了 A、diff 却按 B 判」这种说不清的漂移。
///
/// ## `tombstones` 为什么参与 `requires` 的覆盖
///
/// overlay 的节点条目带的是「写 overlay 那一刻」的 requires 快照。若同一份
/// overlay 还说「删掉 X」，那 X 就**不该**再出现在 requires 里 —— 否则合并后
/// 会留下**永远解析不了**的悬空依赖（注册表的自洽不变式要求 requires 全解析）。
///
/// 只过滤「overlay 明确说要删的 id」，**不动**其它引用：
///   注册表里有 30 条指向树外的 requires（外部组件名），它们不是节点，删不得。
fn apply_overlay_fields(
    existing: &mut CapabilityNode,
    incoming: &CapabilityNode,
    tombstones: &[String],
) {
    existing.constellation = incoming.constellation;
    existing.layer = incoming.layer;
    existing.provides = incoming.provides.clone();
    existing.requires = filtered_requires(incoming, tombstones);
    existing.rune_sockets = incoming.rune_sockets.clone();
    existing.metadata = incoming.metadata.clone();
    existing.deprecated = incoming.deprecated;
    existing.deprecated_reason = incoming.deprecated_reason.clone();
    existing.updated_at = incoming.updated_at;
}

/// 过滤掉「本次被删」的节点引用（墓碑过滤集）。
fn filtered_requires(incoming: &CapabilityNode, tombstones: &[String]) -> Vec<String> {
    if tombstones.is_empty() {
        return incoming.requires.clone();
    }
    incoming
        .requires
        .iter()
        .filter(|r| !tombstones.contains(r))
        .cloned()
        .collect()
}

/// 判断 overlay 的节点相对基础节点**是否有语义改动**。
///
/// **`updated_at` 被排除在判据之外**（易变时间戳，不是语义）。
/// 理由有二：
/// ① base 与 overlay 是两个文件，各自写入的时刻不同 ⇒ 同一节点的
///    `updated_at` 天然不同。若把它算进差异，delta 会退化成全量
///    （每个节点都「变了」）⇒ 真 delta 的意义当场归零；
/// ② 更硬的证据：`add_dependent`（合并时补依赖边会调用它）**自己盖时间戳**
///    （`node.rs`: `self.updated_at = chrono::Utc::now()`）
///    ⇒ **同一份输入合并两次，输出必然差一个 `updated_at`**
///    ⇒ 它在构造上就不是合并语义的一部分。
/// ⇒ 等价判定（`semantically_equal`）用**同一条边界**，否则不变式会说谎。
fn overlay_fields_differ(
    existing: &CapabilityNode,
    incoming: &CapabilityNode,
    tombstones: &[String],
) -> bool {
    existing.constellation != incoming.constellation
        || existing.layer != incoming.layer
        || existing.provides != incoming.provides
        || existing.requires != filtered_requires(incoming, tombstones)
        || existing.rune_sockets != incoming.rune_sockets
        || existing.metadata != incoming.metadata
        || existing.deprecated != incoming.deprecated
        || existing.deprecated_reason != incoming.deprecated_reason
}

/// 计算**真 delta**：给定「无 overlay 的基础注册表」与「人工改动 overlay」，
/// 算出只含差异的 delta。
///
/// ## 语义
///
/// - 新增/变更的节点与边（相对 base）→ 进 `nodes` / `edges`；
/// - 被删除的节点与边 → 进 `deleted_nodes` / `deleted_edges`（墓碑）；
/// - **未改动的项一律不进**（这是「真 delta」的全部意义）。
///
/// ## 实现要点：算 delta 的过程**就是**一次合并的模拟
///
/// 本函数在 base 的克隆上**按合并的同一顺序**跑一遍（节点 → 边 → 删边 → 删节点），
/// 只把**真正生效**的操作记进 delta。于是
/// `apply_delta(base, compute_delta(base, overlay))` 与
/// `merge_overlay_with_tombstones(base, overlay)` **逐操作同序** ⇒ 结果等价。
///
/// ## 已知的边界差异：`updated_at`
///
/// 未改动的节点不进 delta ⇒ 合并后它的 `updated_at` 取 overlay 的值，
/// 而 `apply_delta` 后取 base 的值 ⇒ 两者仅在 `updated_at` 上不同。
/// 这是**有意为之**（见 `overlay_fields_differ` 的说明），
/// 语义等价判定 `semantically_equal` 同样忽略该字段。
pub fn compute_delta(
    base: &CapabilityTreeRegistry,
    overlay: &RegistryOverlay,
) -> RegistryDelta {
    let mut delta = RegistryDelta::default();
    let mut sim = base.clone();
    // 墓碑过滤集：与合并**逐字一致**（见 `merge_overlay_with_tombstones`）。
    let tombstones: Vec<String> = overlay.deleted_nodes.clone();

    // ① 节点：变更的（字段真不同）与新增的才进 delta。
    for node in &overlay.nodes {
        let differs = sim
            .nodes
            .get(&node.id)
            .map(|existing| overlay_fields_differ(existing, node, &tombstones))
            .unwrap_or(false);
        if differs {
            if let Some(existing) = sim.nodes.get_mut(&node.id) {
                apply_overlay_fields(existing, node, &tombstones);
            }
            delta.nodes.push(node.clone());
        } else if !sim.nodes.contains_key(&node.id) {
            // 新节点：注册成功才算生效（注册失败 = 合并里也没有它）。
            if sim.register(node.clone()).is_ok() {
                delta.nodes.push(node.clone());
            }
        }
    }

    // ② 边：只有真正补上的依赖才进 delta。
    for (from, to) in &overlay.edges {
        if sim.nodes.contains_key(from) && sim.nodes.contains_key(to) {
            let already = sim
                .nodes
                .get(from)
                .map(|n| n.requires.contains(to))
                .unwrap_or(false);
            if !already && sim.add_dependency(from, to).is_ok() {
                delta.edges.push((from.clone(), to.clone()));
            }
        }
    }

    // ③ 墓碑：删边（只有真的存在过的边才进 delta —— 边的墓碑没有第二重语义）。
    for (from, to) in &overlay.deleted_edges {
        if sim.remove_all_edges_between(from, to) > 0 {
            delta.deleted_edges.push((from.clone(), to.clone()));
        }
    }

    // ④ 墓碑：删节点。
    for id in &overlay.deleted_nodes {
        sim.remove_node_cascade(id);
    }
    // ⑤ 节点墓碑**逐字**进 delta（哪怕它当前不存在）。
    //
    // 为什么不全量记「真生效的」：节点墓碑在合并里**兼职 requires 过滤集**
    // （见 `apply_overlay_fields`）⇒ 过滤集必须逐字一致，否则
    // 「合并」与「应用 delta」算出的 requires 会分叉 ⇒ 核心不变式破。
    // 代价：delta 里可能带一个当前不存在的墓碑（空操作）—— 这是**有意的**，
    // 因为它携带的是「过滤集」这份信息。
    delta.deleted_nodes = overlay.deleted_nodes.clone();

    delta
}

/// 应用 delta：base + delta ⇒ 合并后的注册表。
///
/// **不变式**：`apply_delta(base, compute_delta(base, overlay))`
/// 与 `merge_overlay_with_tombstones(base, overlay)` **语义等价**
/// （见 `semantically_equal`；差异只在未改动节点的 `updated_at`）。
///
/// 实现上 delta 与 overlay **同构** ⇒ 应用 delta 就是「把 delta 当 overlay 合并」。
pub fn apply_delta(
    base: &CapabilityTreeRegistry,
    delta: &RegistryDelta,
) -> CapabilityTreeRegistry {
    let overlay = RegistryOverlay::from(delta);
    let mut merged = base.clone();
    merged.merge_overlay_with_tombstones(&overlay);
    merged
}

/// 语义等价判定：**忽略 `updated_at`**（易变时间戳，不是语义）。
///
/// 为什么需要它：base 与 overlay 是两个文件，写入时刻不同 ⇒ 同一节点的
/// `updated_at` 天然不同。把它算进等价判定会让「合并 vs 应用 delta」
/// 永远不等 ⇒ 不变式形同虚设。
pub fn semantically_equal(a: &CapabilityTreeRegistry, b: &CapabilityTreeRegistry) -> bool {
    semantic_snapshot(a) == semantic_snapshot(b)
}

/// 语义快照：节点按 id 归一（去 `updated_at`）+ 边排序。
///
/// 归一化的原因：两个注册表的**插入顺序**可以不同（节点集合相同但顺序不同）
/// ⇒ 直接比数组会误判为不等。
fn semantic_snapshot(reg: &CapabilityTreeRegistry) -> serde_json::Value {
    let export = reg.export();
    let mut nodes = serde_json::Map::new();
    for node in &export.nodes {
        let mut value = serde_json::to_value(node).unwrap_or(serde_json::Value::Null);
        if let Some(obj) = value.as_object_mut() {
            obj.remove("updated_at");
        }
        nodes.insert(node.id.clone(), value);
    }
    let mut edges: Vec<String> = export
        .edges
        .iter()
        .map(|(from, to)| format!("{from}\u{1f}{to}"))
        .collect();
    edges.sort();
    serde_json::json!({ "nodes": nodes, "edges": edges })
}

// ============================================================================
// 老 schema 迁移（v1.0.0 domains 形 → nodes 形）。
// 背景：CLI 写路径要求 RegistryExport（含 nodes），但落盘的
// .neotrix/capability_registry.json 仍是老形
// {version, last_updated, domains: {key: {capabilities: [...] }}, experience_targets}，
// bud 等写命令直接 `missing field nodes` 拒绝。本迁移使老文件可读，
// 下一次写命令 save 时自然转正；迁移前先落 `.bak-legacy` 保险（cli 侧）。
// ============================================================================

/// 老形单能力（缺字段一律默认，坏条目调用方跳过）。
#[derive(Debug, Deserialize)]
struct LegacyCapability {
    id: String,
    #[serde(default)]
    level: String,
    #[serde(default)]
    provides: Vec<String>,
    #[serde(default)]
    constellation: String,
}

/// 老形单域。
#[derive(Debug, Deserialize)]
struct LegacyDomain {
    #[serde(default)]
    capabilities: Vec<LegacyCapability>,
}

/// 老形注册表文件。
#[derive(Debug, Deserialize)]
struct LegacyRegistryFile {
    #[serde(default)]
    domains: HashMap<String, LegacyDomain>,
    #[serde(default)]
    experience_targets: Vec<serde_json::Value>,
}

fn legacy_domain_of(key: &str) -> Option<Domain> {
    let k = key.to_lowercase();
    if k.contains("memory") {
        Some(Domain::Memory)
    } else if k.contains("mind") {
        Some(Domain::Mind)
    } else if k.contains("world") {
        Some(Domain::World)
    } else if k.contains("shield") {
        Some(Domain::Shield)
    } else if k.contains("browse") || k.contains("_io") || k == "io" {
        Some(Domain::Io)
    } else if k.contains("meta") {
        Some(Domain::Meta)
    } else if k.contains("nexus") {
        Some(Domain::Nexus)
    } else if k.contains("govern") {
        Some(Domain::Governance)
    } else if k.contains("repair") {
        Some(Domain::Repair)
    } else if k.contains("act") || k.contains("file") || k.contains("media") {
        Some(Domain::Act)
    } else if k.contains("core") {
        Some(Domain::Core)
    } else {
        None
    }
}

fn legacy_layer_of(level: &str) -> Option<NodeLayer> {
    let l = level.to_uppercase();
    if l.starts_with("L0") {
        Some(NodeLayer::L0Primitive)
    } else if l.starts_with("L1") {
        Some(NodeLayer::L1Composite)
    } else if l.starts_with("L2") {
        Some(NodeLayer::L2Orchestrator)
    } else if l.starts_with("L3") {
        Some(NodeLayer::L3DomainService)
    } else if l.starts_with("L4") {
        Some(NodeLayer::L4Application)
    } else if l.starts_with("L5") {
        Some(NodeLayer::L5Conscious)
    } else if l.starts_with("L6") {
        Some(NodeLayer::L6Self)
    } else {
        None
    }
}

fn legacy_constellation_of(c: &str) -> Option<ConstellationLevel> {
    match c.trim().to_lowercase().as_str() {
        "c0" | "c0compile" => Some(ConstellationLevel::C0Compile),
        "c1" | "c1unittest" => Some(ConstellationLevel::C1UnitTest),
        "c2" | "c2integration" | "c2integrationtest" => Some(ConstellationLevel::C2IntegrationTest),
        "c3" | "c3benchmark" => Some(ConstellationLevel::C3Benchmark),
        "c4" | "c4mainpipeline" => Some(ConstellationLevel::C4MainPipeline),
        "c5" | "c5selfhealing" => Some(ConstellationLevel::C5SelfHealing),
        "c6" | "c6evolutionloop" => Some(ConstellationLevel::C6EvolutionLoop),
        _ => None,
    }
}

impl CapabilityTreeRegistry {
    /// 老文件迁移：domains 形文本 → 内存注册表。experience_targets 原样保留。
    /// 坏条目（空 id、未知 domain/level/constellation）跳过单条，不炸整批；重复 id 后写优先（register 幂等忽略）。
    pub fn migrate_legacy(text: &str) -> Result<Self, String> {
        let old: LegacyRegistryFile =
            serde_json::from_str(text).map_err(|e| format!("legacy parse: {e}"))?;
        let mut reg = Self::new();
        for (dkey, dom) in &old.domains {
            let domain = match legacy_domain_of(dkey) {
                Some(d) => d,
                None => continue,
            };
            for cap in &dom.capabilities {
                if cap.id.trim().is_empty() {
                    continue;
                }
                let layer = if cap.level.trim().is_empty() {
                    NodeLayer::L0Primitive
                } else {
                    match legacy_layer_of(&cap.level) {
                        Some(l) => l,
                        None => continue,
                    }
                };
                let constellation = if cap.constellation.trim().is_empty() {
                    ConstellationLevel::default()
                } else {
                    match legacy_constellation_of(&cap.constellation) {
                        Some(c) => c,
                        None => continue,
                    }
                };
                let mut node = CapabilityNode::new_composite(
                    cap.id.clone(),
                    domain,
                    layer,
                    cap.provides.clone(),
                    Vec::new(),
                );
                node.constellation = constellation;
                node.metadata.insert(
                    "migrated_from".to_string(),
                    serde_json::Value::String("legacy-domains-v1".to_string()),
                );
                node.metadata.insert(
                    "legacy_domain".to_string(),
                    serde_json::Value::String(dkey.clone()),
                );
                let _ = reg.register(node);
            }
        }
        reg.experience_targets = old.experience_targets;
        Ok(reg)
    }
}

#[derive(Debug, Serialize)]
pub struct RegistryStats {
    pub total_nodes: usize,
    pub by_domain: HashMap<String, usize>,
    pub by_layer: HashMap<String, usize>,
    pub by_constellation: HashMap<String, usize>,
    pub deprecated_count: usize,
    pub primitive_count: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::node::CapabilityNode;

    /// **回归锁**：`remove` 被拒（节点有 dependents）时，注册表必须**保持一致**
    /// —— 节点仍在 `nodes` 里，且各索引仍能查得到。
    ///
    /// 2026-10-08：原实现先 `shift_remove` 再早退 `Err` ⇒ 返回 Err 后
    /// 节点已消失而索引/DAG 仍指向它（状态损坏）。任何基于 remove 的
    /// 热拔插都会踩到它。此用例是那条 bug 的可证伪判据。
    #[test]
    fn remove被拒时注册表保持一致() {
        let mut reg = build_test_registry();
        let id = "p1";
        // 必须走 `add_dependency`：它才做**双向同步**（`dependents` + `requires`）。
        // 直接写 `node.requires` 不会回填 `dependents`（build_test_registry 就是
        // 这么写的），那样 `p1.dependents` 为空、删除根本不会被拒 ⇒ 测不到本 bug。
        reg.add_dependency("c1", id)
            .expect("建立 c1→p1 依赖");
        assert!(
            !reg.nodes[id].dependents.is_empty(),
            "前置：p1 必须有 dependents，否则 remove 不会被拒"
        );
        let before_nodes = reg.nodes.len();
        let before_provides = reg.nodes_providing("read").len();
        assert!(before_provides > 0, "前置：provides 索引必须能查到它");

        let err = reg.remove(id).expect_err("有 dependents 不得删除成功");
        assert!(matches!(err, RegistryError::CircularDependency(..)), "实得 {err:?}");

        // 失败后必须仍是删除前的样子
        assert_eq!(reg.nodes.len(), before_nodes, "失败后节点数不得变化");
        assert!(
            reg.nodes.get(id).is_some(),
            "失败后节点必须仍在 nodes 里（原实现会把它弄丢）"
        );
        assert_eq!(
            reg.nodes_providing("read").len(),
            before_provides,
            "失败后 provides 索引不得变化"
        );
        assert!(
            reg.node_indices.contains_key(id),
            "失败后 DAG 索引不得变化"
        );

        // 对照：真正无 dependents 的节点可以删干净，且索引同步清理
        let leaf = reg.nodes.keys().find(|k| {
            reg.nodes[*k].dependents.is_empty() && **k != id
        }).cloned();
        if let Some(leaf) = leaf {
            let tag = reg.nodes[&leaf].provides.first().cloned();
            let _ = reg.remove(&leaf);
            assert!(reg.nodes.get(&leaf).is_none(), "成功删除后不得残留");
            if let Some(tag) = tag {
                assert!(
                    !reg.nodes_providing(&tag).contains(&leaf),
                    "成功删除后索引必须同步清理"
                );
            }
            assert!(!reg.node_indices.contains_key(&leaf));
        }
    }

    fn build_test_registry() -> CapabilityTreeRegistry {
        let mut reg = CapabilityTreeRegistry::new();
        // L0 primitives
        reg.register(CapabilityNode::new_primitive("p1".into(), Domain::Core, vec!["read".into()])).unwrap();
        reg.register(CapabilityNode::new_primitive("p2".into(), Domain::Core, vec!["bash".into()])).unwrap();
        // L1 composite: c1 requires p1
        let mut c1 = CapabilityNode::new_primitive("c1".into(), Domain::Core, vec!["grep".into()]);
        c1.requires = vec!["p1".into()];
        reg.register(c1).unwrap();
        // L2 composite: c2 requires c1 + p2
        let mut c2 = CapabilityNode::new_primitive("c2".into(), Domain::Core, vec!["websearch".into()]);
        c2.requires = vec!["c1".into(), "p2".into()];
        reg.register(c2).unwrap();
        // L3 composite: c3 requires c2 (longer path)
        let mut c3 = CapabilityNode::new_primitive("c3".into(), Domain::Core, vec!["websearch".into()]);
        c3.requires = vec!["c2".into()];
        reg.register(c3).unwrap();
        reg
    }

    #[test]
    fn test_migrate_legacy_domains_shape() {
        // 老 schema（v1.0.0：domains 映射，无 nodes）必须可读：bud 拒绝写入即此门。
        let old = serde_json::json!({
            "version": "1.0.0",
            "last_updated": "2026-09-01",
            "domains": {
                "nt_file_ability": {
                    "name": "统一文件能力",
                    "layer": "L1_Action",
                    "capabilities": [
                        {"id": "nt_file_ability::xlsx_fast::read", "name": "快速读",
                         "level": "L0_Primitive", "provides": ["xlsx_read"], "constellation": "C2"},
                        {"id": "nt_file_ability::merge::merge_tables", "name": "合并",
                         "level": "L1_Composite", "provides": ["xlsx_merge"], "constellation": "C3"},
                        {"id": "", "level": "L0_Primitive"}
                    ]
                }
            },
            "experience_targets": [{"action": "strengthen_or_bud"}]
        });
        let reg = CapabilityTreeRegistry::migrate_legacy(&old.to_string()).unwrap();
        assert_eq!(reg.nodes.len(), 2, "空 id 条目应跳过");
        let n0 = reg.get("nt_file_ability::xlsx_fast::read").unwrap();
        assert_eq!(n0.domain, Domain::Act);
        assert_eq!(n0.layer, NodeLayer::L0Primitive);
        assert_eq!(n0.constellation, ConstellationLevel::C2IntegrationTest);
        let n1 = reg.get("nt_file_ability::merge::merge_tables").unwrap();
        assert_eq!(n1.layer, NodeLayer::L1Composite);
        assert_eq!(n1.constellation, ConstellationLevel::C3Benchmark);
        assert_eq!(reg.experience_targets.len(), 1, "经验目标须保留");
        // 往返：迁移后 export 即新 schema，可被 load 路径解析
        let exp = reg.export();
        assert_eq!(exp.nodes.len(), 2);
    }

    #[test]
    fn test_orphan_nodes_excludes_wired() {
        let mut reg = CapabilityTreeRegistry::new();
        // 无 dependents、无 wiring_evidence → 孤儿
        reg.register(CapabilityNode::new_primitive("orphan_a".into(), Domain::Core, vec!["x".into()])).unwrap();
        // 无 dependents 但有 wiring_evidence (T3 生产接线) → 非孤儿
        let mut wired = CapabilityNode::new_primitive("wired_b".into(), Domain::Nexus, vec!["y".into()]);
        wired.metadata.insert("wiring_evidence".into(), serde_json::Value::String("handlers_consciousness.rs weave_once".into()));
        reg.register(wired).unwrap();
        let orphans: Vec<String> = reg.orphan_nodes().iter().map(|n| n.id.clone()).collect();
        assert!(orphans.contains(&"orphan_a".to_string()));
        assert!(!orphans.contains(&"wired_b".to_string()), "wired node must not be orphan: {orphans:?}");
    }

    #[test]
    fn test_shortest_path_to_primitive() {
        let reg = build_test_registry();
        let sp = reg.shortest_path_to_primitive("c2").expect("c2 reachable");
        // c2 -> c1 -> p1 (2 hops) 或 c2 -> p2 (1 hop); BFS 应选最短: c2 -> p2
        assert_eq!(sp.hops, 1, "BFS must pick shortest: {:?}", sp.path);
        assert_eq!(sp.path, vec!["c2".to_string(), "p2".to_string()]);
    }

    #[test]
    fn test_optimal_path_between() {
        let reg = build_test_registry();
        let sp = reg.optimal_path_between("c2", "p1").expect("reachable");
        assert_eq!(sp.path, vec!["c2".to_string(), "c1".to_string(), "p1".to_string()]);
        assert_eq!(sp.hops, 2);
    }

    #[test]
    fn test_optimal_provider_picks_cheapest() {
        let reg = build_test_registry();
        // websearch 由 c2 (2 依赖) 和 c3 (3 依赖) 提供 → 应选 c2
        let sp = reg.optimal_provider("websearch").expect("provider exists");
        assert_eq!(sp.path[0], "c2", "must pick cheapest provider: {:?}", sp.path);
    }

    #[test]
    fn test_unreachable_returns_none() {
        let reg = build_test_registry();
        assert!(reg.shortest_path_to_primitive("ghost").is_none());
        assert!(reg.optimal_path_between("c2", "ghost").is_none());
    }

    /// requires 语义: 引用节点 ID (非 provides tag)。注册校验需同时接受
    /// 节点 ID 与 tag 双命名空间 — 仅查 provides_index 会误报节点 ID 引用。
    #[test]
    fn test_requires_node_id_resolves_without_false_warning() {
        let mut reg = CapabilityTreeRegistry::new();
        // 依赖先注册 (全路径 ID, 提供 tag 'mode_routing')
        let dep = CapabilityNode::new_primitive(
            "nt_core_gwt::mode_router".into(), Domain::Core, vec!["mode_routing".into()],
        );
        reg.register(dep).unwrap();

        // 消费者 requires 引用节点 ID (非 tag) → 应无警告、DAG 边成立
        let mut consumer = CapabilityNode::new_primitive(
            "nt_core_parallel::atomic_decomposition".into(), Domain::Core, vec!["atomic".into()],
        );
        consumer.requires = vec!["nt_core_gwt::mode_router".into()];
        reg.register(consumer).unwrap();

        // requires 字段被保留 (字段级, 与 DAG 边互补)
        let c = reg.get("nt_core_parallel::atomic_decomposition").unwrap();
        assert_eq!(c.requires, vec!["nt_core_gwt::mode_router".to_string()]);
        // DAG 边建立: 消费者 → 依赖
        let from = reg.node_indices.get("nt_core_parallel::atomic_decomposition").unwrap();
        let to = reg.node_indices.get("nt_core_gwt::mode_router").unwrap();
        assert!(reg.dag.find_edge(*from, *to).is_some(), "ID 引用应建 DAG 边");
        // 依赖节点可被 ID 解析 (not yet registered 误报根源)
        assert!(reg.get("nt_core_gwt::mode_router").is_some());
    }

    /// 两阶段加载 (cli.rs load_registry): defer 模式下前向声明不误报,
    /// 全部注册后 validate_dependencies 仅报告真实缺失。
    #[test]
    fn test_two_phase_load_forward_declaration_no_false_warning() {
        let mut reg = CapabilityTreeRegistry::new();
        reg.set_defer_dep_warnings(true);
        // 消费者先注册 (前向声明依赖后注册节点)
        let mut consumer = CapabilityNode::new_primitive(
            "consumer_a".into(), Domain::Core, vec!["a".into()],
        );
        consumer.requires = vec!["dep_b".into()];
        reg.register(consumer).unwrap();
        // 后注册依赖
        let dep = CapabilityNode::new_primitive(
            "dep_b".into(), Domain::Core, vec!["b".into()],
        );
        reg.register(dep).unwrap();
        reg.set_defer_dep_warnings(false);
        // 前向声明已消解 → 无真实缺失
        let unresolved = reg.validate_dependencies();
        assert!(unresolved.is_empty(), "forward-declared dep must resolve: {:?}", unresolved);

        // 真实缺失仍报告
        let mut reg2 = CapabilityTreeRegistry::new();
        reg2.set_defer_dep_warnings(true);
        let mut c2 = CapabilityNode::new_primitive(
            "consumer_x".into(), Domain::Core, vec!["x".into()],
        );
        c2.requires = vec!["never_exists".into()];
        reg2.register(c2).unwrap();
        reg2.set_defer_dep_warnings(false);
        let unresolved2 = reg2.validate_dependencies();
        assert_eq!(unresolved2.len(), 1, "genuinely missing dep must be reported");
        assert_eq!(unresolved2[0].0, "never_exists");
    }

    /// 多维最优解: deprecated 节点 (gates) 应被避开 — Dijkstra 加权路由。
    #[test]
    fn test_optimal_avoids_deprecated() {
        let mut reg = build_test_registry();
        // 把 p2 标记 deprecated → optimal_path_to_primitive("c2") 应走 c2->c1->p1
        let p2 = reg.get_mut("p2").unwrap();
        p2.deprecated = true;
        p2.deprecated_reason = Some("test".into());
        let sp = reg.optimal_path_to_primitive("c2").expect("c2 reachable");
        assert_eq!(sp.path[1], "c1", "must avoid deprecated p2: {:?}", sp.path);
        assert_eq!(sp.hops, 2);
    }

    /// 多维最优解: evidence (evolution_log ≥3) 降低成本。
    #[test]
    fn test_evidence_reduces_cost() {
        let reg = build_test_registry();
        // p1 无证据 (+0.1), p2 无证据 (+0.1) → 两 primitive 同成本
        let sp_p1 = reg.shortest_path_to_primitive("c1").unwrap();
        // c1 -> p1: cost(c1) + cost(p1)
        let cost_before = sp_p1.cost;

        // 给 p1 加 3 条 evolution_log → 证据充分 −0.1
        let mut reg2 = build_test_registry();
        let entry = crate::node::EvolutionLogEntry {
            cycle: "c1".into(),
            op: crate::node::EvolutionOp::Strengthen,
            from_nodes: vec![],
            to_node: None,
            note: "evidence".into(),
            timestamp: chrono::Utc::now(),
                        runeword_change: None,
            };
        // 直接构造带证据的 p1
        reg2.get_mut("p1").unwrap().evolution_log = vec![entry.clone(), entry.clone(), entry];
        let sp_p1_ev = reg2.shortest_path_to_primitive("c1").unwrap();
        assert!(sp_p1_ev.cost < cost_before, "evidence must reduce cost: {} < {}", sp_p1_ev.cost, cost_before);
    }

    /// 幂等守卫: add_dependency 对已存在的边必须跳过 (petgraph multigraph
    /// 允许平行边, 无条件 add_edge 会让 load→save 循环累加重复边)。
    #[test]
    fn test_add_dependency_is_idempotent() {
        let mut reg = build_test_registry();
        // build_test_registry 有 4 条唯一边: c1->p1, c2->c1, c2->p2, c3->c2
        let before = reg.export().edges.len();
        reg.add_dependency("c1", "p1").unwrap();
        reg.add_dependency("c1", "p1").unwrap();
        reg.add_dependency("c1", "p1").unwrap();
        let export = reg.export();
        let dup = export.edges.iter().filter(|(a, b)| a == "c1" && b == "p1").count();
        assert_eq!(dup, 1, "重复边必须被去重, 得到 {}", dup);
        assert_eq!(export.edges.len(), before, "幂等命中不得新增边");
    }

    /// export 去重: 即使 DAG 内已混入平行边, 导出也必须去重。
    #[test]
    fn test_export_dedupes_parallel_edges() {
        let mut reg = build_test_registry();
        // 模拟历史遗留: 直接向 DAG 塞入平行边 (绕过 add_dependency 幂等)
        let from_idx = *reg.node_indices.get("c2").unwrap();
        let to_idx = *reg.node_indices.get("p2").unwrap();
        reg.dag.add_edge(from_idx, to_idx, ());
        reg.dag.add_edge(from_idx, to_idx, ());
        let export = reg.export();
        let dup = export.edges.iter().filter(|(a, b)| a == "c2" && b == "p2").count();
        assert_eq!(dup, 1, "export 必须去重平行边, 得到 {}", dup);
    }

    /// E2 回归门禁 (R-P39 单调性): maturity_audit 必须精确命中虚标, demote 后归零。
    /// 锁定 evidence_supported_constellation 与 D16 promotion_evidence_gate 的逐步对齐,
    /// 防止后续改动把审计误判回"119 虚标"或漏报真实虚标。
    #[test]
    fn test_maturity_audit_demote_regression() {
        let mut reg = CapabilityTreeRegistry::new();
        // 声称 C2 但无 provides/wiring_evidence → 实际支撑 C0
        let mut ghost = CapabilityNode::new_primitive("mind::ghost".into(), Domain::Mind, vec![]);
        ghost.constellation = ConstellationLevel::C2IntegrationTest;
        reg.register(ghost).unwrap();
        // 声称 C2 且有 provides → 实际支撑 C1
        let mut half = CapabilityNode::new_primitive("mind::half".into(), Domain::Mind, vec!["cap".into()]);
        half.constellation = ConstellationLevel::C2IntegrationTest;
        reg.register(half).unwrap();
        // 合法节点: 声称 C2 且有 wiring_evidence → 支撑 C2, 不应命中
        let mut ok = CapabilityNode::new_primitive("mind::ok".into(), Domain::Mind, vec!["cap".into()]);
        ok.constellation = ConstellationLevel::C2IntegrationTest;
        ok.metadata.insert("wiring_evidence".into(), serde_json::Value::String("src:line".into()));
        reg.register(ok).unwrap();

        let findings = reg.maturity_audit();
        assert_eq!(findings.len(), 2, "应精确命中 2 个虚标, 得到 {}", findings.len());

        let demoted = reg.demote_mislabeled("cycle-test");
        assert_eq!(demoted, 2);
        assert_eq!(reg.nodes["mind::ghost"].constellation, ConstellationLevel::C0Compile);
        assert_eq!(reg.nodes["mind::half"].constellation, ConstellationLevel::C1UnitTest);
        assert!(reg.maturity_audit().is_empty(), "demote 后必须 0 虚标");
        // 合法节点未被降级
        assert_eq!(reg.nodes["mind::ok"].constellation, ConstellationLevel::C2IntegrationTest);
    }
}

// ============================================================================
// 真 delta / 墓碑语义 —— ADR P0 动作 6 的代码侧 (2026-10-20)
// ============================================================================

#[cfg(test)]
mod delta_tests {
    use super::*;
    use crate::node::CapabilityNode;

    /// 基础注册表夹具：4 节点 / 2 边，`dependents` 已同步。
    ///
    /// 为什么显式 `add_dependency`：`register` 只建 DAG 边、**不**回填
    /// `dependents` ⇒ 不显式补一次，`dependents` 就是空的 ⇒ 级联删除的
    /// 「消费者 references 清理」测不到。
    fn 基础注册表() -> CapabilityTreeRegistry {
        let mut reg = CapabilityTreeRegistry::new();
        reg.register(CapabilityNode::new_primitive(
            "p1".into(),
            Domain::Core,
            vec!["read".into()],
        ))
        .unwrap();
        reg.register(CapabilityNode::new_primitive(
            "p2".into(),
            Domain::Core,
            vec!["bash".into()],
        ))
        .unwrap();
        let mut c1 = CapabilityNode::new_primitive("c1".into(), Domain::Core, vec!["grep".into()]);
        c1.requires = vec!["p1".into()];
        reg.register(c1).unwrap();
        reg.add_dependency("c1", "p1").unwrap();
        let mut c2 = CapabilityNode::new_primitive("c2".into(), Domain::Core, vec!["web".into()]);
        c2.requires = vec!["c1".into()];
        reg.register(c2).unwrap();
        reg.add_dependency("c2", "c1").unwrap();
        reg
    }

    /// 人工改动夹具：改 1 个既有节点 + 加 1 个新节点 + 加 1 条边
    /// + 删 1 个节点 + 删 1 条边。
    fn 人工改动() -> RegistryOverlay {
        let base = 基础注册表();
        let mut changed = base.get("c1").cloned().unwrap();
        changed.constellation = ConstellationLevel::C2IntegrationTest;
        changed.metadata.insert("manual".into(), serde_json::json!("yes"));
        RegistryOverlay {
            nodes: vec![
                changed,
                CapabilityNode::new_primitive("n_new".into(), Domain::Core, vec!["fresh".into()]),
            ],
            edges: vec![("c2".into(), "p2".into())],
            deleted_nodes: vec!["p1".into()],
            deleted_edges: vec![("c2".into(), "c1".into())],
        }
    }

    /// 2026-10-20 之前的 `merge_overlay` 实现（**逐字复刻**）—— 回归锁的对照物。
    ///
    /// 为什么在测试里复刻而不是只断言「新旧相等」：只断言相等无法区分
    /// 「新实现正确」与「两边一起错」；有了独立复刻的对照物，
    /// 任何对合并语义的意外改动都会让本测见红。
    fn 旧式合并(reg: &mut CapabilityTreeRegistry, o: &RegistryExport) {
        for node in &o.nodes {
            if let Some(existing) = reg.nodes.get_mut(&node.id) {
                existing.constellation = node.constellation;
                existing.layer = node.layer;
                existing.provides = node.provides.clone();
                existing.requires = node.requires.clone();
                existing.rune_sockets = node.rune_sockets.clone();
                existing.metadata = node.metadata.clone();
                existing.deprecated = node.deprecated;
                existing.deprecated_reason = node.deprecated_reason.clone();
                existing.updated_at = node.updated_at;
            } else {
                let _ = reg.register(node.clone());
            }
        }
        for (from, to) in &o.edges {
            if reg.nodes.contains_key(from) && reg.nodes.contains_key(to) {
                let already = reg
                    .nodes
                    .get(from)
                    .map(|n| n.requires.contains(to))
                    .unwrap_or(false);
                if !already {
                    let _ = reg.add_dependency(from, to);
                }
            }
        }
    }

    /// 比较两个注册表：**除 `updated_at` 外逐字一致**（节点按 id 对齐、边按集合对齐）。
    ///
    /// 走 JSON 值比较而不是逐字段 `==`：`EvolutionLogEntry` / `RunewordConfig`
    /// 没有 `PartialEq`，而 JSON 值比较天然覆盖全部字段，且对象 key 序无关。
    ///
    /// ## 为什么必须排除 `updated_at`（实测证据，不是偏好）
    ///
    /// `add_dependent`（合并时补依赖边会调用它）在 `node.rs` 里写着
    /// `self.updated_at = chrono::Utc::now()` ⇒ **同一份输入合并两次，
    /// 被依赖节点的 `updated_at` 必然不同**（实测相差 ~30µs）。
    /// ⇒ `updated_at` 在构造上就**不是合并语义的一部分**，
    ///   拿它做「逐字一致」的判据 = 拿噪声当判据。
    fn 除时间戳外逐字相同(a: &CapabilityTreeRegistry, b: &CapabilityTreeRegistry) -> bool {
        let ea = a.export();
        let eb = b.export();
        if ea.nodes.len() != eb.nodes.len() {
            return false;
        }
        // 节点按 id 对齐（插入顺序可以不同）。
        for na in &ea.nodes {
            let Some(nb) = eb.nodes.iter().find(|n| n.id == na.id) else {
                return false;
            };
            let mut va = serde_json::to_value(na).unwrap();
            let mut vb = serde_json::to_value(nb).unwrap();
            if let Some(obj) = va.as_object_mut() {
                obj.remove("updated_at");
            }
            if let Some(obj) = vb.as_object_mut() {
                obj.remove("updated_at");
            }
            if va != vb {
                return false;
            }
        }
        let mut ea_edges = ea.edges.clone();
        let mut eb_edges = eb.edges.clone();
        ea_edges.sort();
        eb_edges.sort();
        ea_edges == eb_edges
    }

    /// **回归锁**：不带删除标记的 overlay ⇒ 合并结果与旧行为**一致**
    /// （除 `updated_at` 外逐字一致 —— 理由见 `除时间戳外逐字相同` 的说明）。
    ///
    /// 这是「向后兼容」的硬判据：老 overlay 文件继续可用，且合并结果
    /// 除时间戳外一个字节都不许变（否则历史 durable 写入的语义会漂移）。
    #[test]
    fn 无删除标记的overlay_合并结果与旧行为逐字一致() {
        let base = 基础注册表();
        let mut changed = base.get("c1").cloned().unwrap();
        changed.constellation = ConstellationLevel::C2IntegrationTest;
        changed.metadata.insert("manual".into(), serde_json::json!("yes"));
        changed.provides = vec!["grep".into(), "ripgrep".into()];
        changed.deprecated_reason = Some("手工标注".into());
        let overlay = RegistryExport {
            nodes: vec![
                changed,
                CapabilityNode::new_primitive("n_new".into(), Domain::Core, vec!["fresh".into()]),
            ],
            edges: vec![("c2".into(), "p2".into())],
            experience_targets: vec![],
        };

        let mut 旧 = base.clone();
        旧式合并(&mut 旧, &overlay);
        let mut 新 = base.clone();
        新.merge_overlay(&overlay);

        assert!(
            除时间戳外逐字相同(&旧, &新),
            "★ 无删除标记的 overlay 合并结果必须与 2026-10-20 之前的实现一致（除 updated_at）"
        );
        // 顺带钉住「合并确实干了事」（避免两版都没干活而相等）。
        assert_eq!(
            新.get("c1").unwrap().constellation,
            ConstellationLevel::C2IntegrationTest
        );
        assert!(新.get("n_new").is_some(), "新节点应被注册");
        assert!(新.has_edge("c2", "p2"), "新边应被补上");
    }

    /// 删除节点 ⇒ 合并结果里**确实不在**，且**挂边被级联清理**。
    #[test]
    fn 删除节点_合并后确实不在且关联边被级联清理() {
        let base = 基础注册表();
        let mut merged = base.clone();
        merged.merge_overlay_with_tombstones(&RegistryOverlay {
            nodes: vec![],
            edges: vec![],
            deleted_nodes: vec!["c1".into()],
            deleted_edges: vec![],
        });

        assert!(merged.get("c1").is_none(), "★ 被删节点必须真的不在");
        // 挂边：c1→p1 与 c2→c1 都没了（级联）。
        assert!(!merged.has_edge("c1", "p1"), "★ 被删节点的出边必须级联删除");
        assert!(!merged.has_edge("c2", "c1"), "★ 被删节点的入边必须级联删除");
        // 悬空引用清理：消费者的 requires 里不能再有被删节点。
        let c2 = merged.get("c2").unwrap();
        assert!(
            !c2.requires.iter().any(|r| r == "c1"),
            "★ 消费者 requires 里的悬空引用必须清掉: {:?}",
            c2.requires
        );
        // 索引同步清理。
        assert!(
            !merged.nodes_providing("grep").iter().any(|id| id == "c1"),
            "★ provides 索引必须同步清理"
        );
        assert!(!merged.node_indices.contains_key("c1"), "★ DAG 索引必须清理");
        // 被依赖者仍在（删的是 c1，不是 p1）。
        assert!(merged.get("p1").is_some());
    }

    /// 删除边 ⇒ 合并结果里**确实不在**（且两端的字段同步清理）。
    #[test]
    fn 删除边_合并后确实不在() {
        let base = 基础注册表();
        let mut merged = base.clone();
        merged.merge_overlay_with_tombstones(&RegistryOverlay {
            nodes: vec![],
            edges: vec![],
            deleted_nodes: vec![],
            deleted_edges: vec![("c2".into(), "c1".into())],
        });

        assert!(!merged.has_edge("c2", "c1"), "★ 被删边必须真的不在");
        assert!(merged.get("c1").is_some(), "删边不得连带删节点");
        assert!(
            !merged.get("c2").unwrap().requires.iter().any(|r| r == "c1"),
            "★ 消费者的 requires 必须同步清理"
        );
        assert!(
            !merged.get("c1").unwrap().dependents.iter().any(|d| d == "c2"),
            "★ 被依赖者的 dependents 必须同步清理"
        );
    }

    /// **核心不变式**：`apply_delta(base, delta(base, overlay))` 与
    /// `merge(base, overlay)` **语义等价**。
    #[test]
    fn 真delta_应用后与合并等价() {
        let base = 基础注册表();
        let overlay = 人工改动();

        let mut merged = base.clone();
        merged.merge_overlay_with_tombstones(&overlay);

        let delta = compute_delta(&base, &overlay);
        let applied = apply_delta(&base, &delta);

        assert!(
            semantically_equal(&merged, &applied),
            "★ apply_delta(base, compute_delta(base, overlay)) 必须与 merge(base, overlay) 等价"
        );
        // 顺带确认合并真的产生了差异（否则「都相等」是空转）。
        assert!(merged.get("p1").is_none(), "合并后 p1 应已被删");
        assert!(merged.get("n_new").is_some(), "合并后新节点应存在");
        assert!(!merged.has_edge("c2", "c1"), "合并后被删边应不在");
    }

    /// **最小性**：未改动的项**一律不进 delta**。
    #[test]
    fn 真delta_未改动项不进delta() {
        let base = 基础注册表();
        let overlay = 人工改动();
        let delta = compute_delta(&base, &overlay);

        assert_eq!(
            delta.nodes.len(),
            2,
            "★ delta 只该含「变更的 c1」+「新增的 n_new」，实得 {:?}",
            delta.nodes.iter().map(|n| &n.id).collect::<Vec<_>>()
        );
        assert_eq!(delta.edges.len(), 1, "★ 只该含新增的那条边");
        assert_eq!(delta.deleted_nodes.len(), 1, "★ 只该含被删的那个节点");
        assert_eq!(delta.deleted_edges.len(), 1, "★ 只该含被删的那条边");
        // 未改动的节点（p2 / c2）不得进 delta。
        let ids: Vec<&str> = delta.nodes.iter().map(|n| n.id.as_str()).collect();
        assert!(!ids.contains(&"p2"), "未改动节点不得进 delta: {ids:?}");
        assert!(!ids.contains(&"c2"), "未改动节点不得进 delta: {ids:?}");
        // 被删节点 p1 的**连带边**（c1→p1）不进 delta —— 级联是删节点的
        // 派生效果，apply 时会重新级联 ⇒ 记它就是让 delta 虚胖。
        assert!(
            !delta
                .deleted_edges
                .iter()
                .any(|(f, t)| f == "c1" && t == "p1"),
            "★ 级联删除的派生边不得进 delta"
        );
    }

    /// **幂等**：重复应用同一 overlay / 同一 delta，结果不变。
    #[test]
    fn 合并幂等_重复应用同一overlay结果不变() {
        let base = 基础注册表();
        let overlay = 人工改动();

        let mut 一次 = base.clone();
        一次.merge_overlay_with_tombstones(&overlay);
        let mut 两次 = 一次.clone();
        两次.merge_overlay_with_tombstones(&overlay);
        assert!(
            semantically_equal(&一次, &两次),
            "★ merge(base, merge(base, overlay)) 必须等于 merge(base, overlay)"
        );

        // 再叠一次同一份 delta 也必须不变（delta 可重复应用）。
        let delta = compute_delta(&base, &overlay);
        let mut 三次 = 一次.clone();
        三次.merge_overlay_with_tombstones(&RegistryOverlay::from(&delta));
        assert!(
            semantically_equal(&一次, &三次),
            "★ 重复应用同一 delta 结果必须不变"
        );
    }

    /// delta 必须能**序列化/反序列化**，且往返后仍可应用出同一结果。
    #[test]
    fn 真delta_序列化往返后可再应用() {
        let base = 基础注册表();
        let overlay = 人工改动();
        let delta = compute_delta(&base, &overlay);

        let text = serde_json::to_string_pretty(&delta).unwrap();
        let 往返: RegistryDelta = serde_json::from_str(&text).unwrap();
        assert_eq!(往返.schema, delta.schema, "schema 必须往返保持");
        assert_eq!(往返.nodes.len(), delta.nodes.len());
        assert_eq!(往返.edges.len(), delta.edges.len());
        assert_eq!(往返.deleted_nodes, delta.deleted_nodes);
        assert_eq!(往返.deleted_edges, delta.deleted_edges);

        let mut 合并 = base.clone();
        合并.merge_overlay_with_tombstones(&overlay);
        let 应用 = apply_delta(&base, &往返);
        assert!(
            semantically_equal(&合并, &应用),
            "★ 往返后的 delta 必须能应用出同一结果"
        );
    }

    /// 墓碑与 overlay 里的旧 `requires` 冲突时 ⇒ **墓碑赢**（不留悬空引用）。
    ///
    /// 这条不是洁癖：注册表的自洽不变式要求 `requires` 全部可解析；
    /// 留一条指向已删节点的 `requires` ⇒ 每次加载刷永久警告、拓扑排序失真。
    #[test]
    fn 墓碑优先于overlay里的旧requires() {
        let base = 基础注册表();
        let mut changed = base.get("c1").cloned().unwrap();
        // overlay 写于删除之前 ⇒ 它的 requires 快照里还有 p1。
        changed.requires = vec!["p1".into()];
        let overlay = RegistryOverlay {
            nodes: vec![changed],
            edges: vec![],
            deleted_nodes: vec!["p1".into()],
            deleted_edges: vec![],
        };
        let mut merged = base.clone();
        merged.merge_overlay_with_tombstones(&overlay);

        assert!(merged.get("p1").is_none(), "p1 应被删");
        assert!(
            !merged.get("c1").unwrap().requires.iter().any(|r| r == "p1"),
            "★ 被删节点的引用不得留在 requires 里（悬空依赖）"
        );
        // 幂等：再合并同一份 overlay，结果不变。
        let mut 二次 = merged.clone();
        二次.merge_overlay_with_tombstones(&overlay);
        assert!(
            semantically_equal(&merged, &二次),
            "★ 重复合并同一份 overlay 结果必须不变"
        );
    }

    /// 节点墓碑**逐字**搬运、边墓碑**只记真生效的** —— 两者的差别有理由。
    #[test]
    fn 真delta_节点墓碑逐字搬运_边墓碑只记真生效的() {
        let base = 基础注册表();
        let overlay = RegistryOverlay {
            nodes: vec![],
            edges: vec![],
            // 这个节点当前不存在（墓碑是空操作）
            deleted_nodes: vec!["不存在的节点".into()],
            // 这条边当前也不存在
            deleted_edges: vec![("c2".into(), "p2".into())],
        };
        let delta = compute_delta(&base, &overlay);
        assert_eq!(
            delta.deleted_nodes,
            vec!["不存在的节点".to_string()],
            "★ 节点墓碑必须逐字搬运（它兼任 requires 过滤集，漏一个就分叉）"
        );
        assert!(
            delta.deleted_edges.is_empty(),
            "★ 不存在的边的墓碑不必进 delta（空操作）"
        );
    }

    /// **向后兼容**：老 overlay 文件（`RegistryExport` 形、无墓碑键）仍可读。
    #[test]
    fn 老overlay文件_无墓碑键仍可解析并合并() {
        let base = 基础注册表();
        let 老文件 = serde_json::json!({
            "nodes": [{
                "id": "p1", "domain": "core", "layer": "l0primitive",
                "constellation": "c0compile", "provides": ["read"], "requires": []
            }],
            "edges": [],
            "experience_targets": []
        });
        let overlay: RegistryOverlay = serde_json::from_value(老文件).unwrap();
        assert!(overlay.deleted_nodes.is_empty(), "老文件不该有墓碑");
        assert_eq!(overlay.nodes.len(), 1);

        let mut merged = base.clone();
        merged.merge_overlay_with_tombstones(&overlay);
        assert_eq!(merged.get("p1").unwrap().provides, vec!["read".to_string()]);
    }
}
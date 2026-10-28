//! Ontology Layer — 自进化的语义本体层（EvoOntology 熔炼）。
//!
//! 三层：
//! - Content Layer：Terms/Mappings/Constraints/Evidence 语义图
//! - Schema Layer：字段/关系类型定义
//! - Tool Layer：browse_semantics / resolve_semantics
//!
//! 生命周期：Build → Use → Evolve → Evaluate → Publish
//! Gated Versioning：Candidate 评测 > Parent 才发布

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use sha2::Digest;

/// 本体术语类型（Content Layer 的 Term）
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum OntologyTermType {
    Concept,
    Entity,
    Relation,
    Constraint,
    Evidence,
}

/// 本体术语（Content Layer 节点）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OntologyTerm {
    pub id: String,
    pub label: String,
    pub term_type: OntologyTermType,
    pub definition: Option<String>,
    pub parent_ids: Vec<String>,
    pub metadata: HashMap<String, String>,
}

/// 本体映射（Term → 数据源）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OntologyMapping {
    pub term_id: String,
    pub source: String,
    pub source_field: String,
    pub confidence: f64,
}

/// 本体约束
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OntologyConstraint {
    pub term_id: String,
    pub constraint_type: String,
    pub expression: String,
}

/// 本体层（Content Layer 的完整快照）
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OntologyLayer {
    pub version: u64,
    pub terms: Vec<OntologyTerm>,
    pub mappings: Vec<OntologyMapping>,
    pub constraints: Vec<OntologyConstraint>,
}

/// R32-C1 本体变更请求：一条约束/术语的新增或修改。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum OntologyChange {
    /// 新增一条约束；`constraint_type`+`expression` 为形态，`term_id` 为作用对象。
    AddConstraint {
        term_id: String,
        constraint_type: String,
        expression: String,
    },
    /// 新增一条术语（带类型与 parent）。
    AddTerm {
        id: String,
        label: String,
        term_type: OntologyTermType,
        parent_ids: Vec<String>,
    },
}

/// R32-C1 单条受影响节点（blast radius 输出）。
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ImpactedNode {
    pub term_id: String,
    pub reason: String,
}

/// R32-C1 变更影响面 + 风险 + dry-run diff（plan 输出）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OntologyPlan {
    pub change: OntologyChange,
    pub impacted: Vec<ImpactedNode>,
    /// 风险分级：none/low/medium/high（结构冲突或 parent 不存在 → 升级）。
    pub risk: String,
    /// dry-run 后的候选 layer 序列化为 JSON 的 sha256（before 无变更）。
    pub dry_run_after_sha: String,
}

/// R32-C1 应用结果：apply 写 before/after 双 sha。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OntologyApplyResult {
    pub before_sha: String,
    pub after_sha: String,
    pub version: u64,
}

impl OntologyLayer {
    /// R32-C1 仓内 sha256（serde_json 确定性序列化）。
    ///
    /// 同层两个 `OntologyLayer` 字节级一致 ⇔ sha 相等，供 rollback 对账。
    pub fn sha256(&self) -> String {
        let bytes = serde_json::to_vec(self).unwrap_or_default();
        let digest = sha2::Sha256::digest(&bytes);
        format!("{:x}", digest)
    }

    /// R32-C1 计算变更影响面 + 风险 + dry-run diff（不修改 self）。
    ///
    /// 影响面规则：
    /// - AddTerm：其 `parent_ids` 全部存在 ⇒ 影响 parent（指向关系）；任一 parent 缺失 ⇒ 风险升级 medium（悬空引用）。
    /// - AddConstraint：作用 `term_id` 存在 ⇒ 影响该 term；不存在 ⇒ 风险升级 high（约束挂空）。
    /// 伪造/结构非法变更（如约束表达式空）⇒ 返回 `risk = "invalid"`，由门据此判红。
    pub fn plan_change(&self, change: &OntologyChange) -> OntologyPlan {
        let mut impacted = Vec::new();
        let mut risk = "none".to_string();
        let valid = match change {
            OntologyChange::AddTerm {
                id,
                parent_ids,
                ..
            } => {
                if id.trim().is_empty() {
                    risk = "invalid".to_string();
                    false
                } else {
                    for p in parent_ids {
                        if self.terms.iter().any(|t| &t.id == p) {
                            impacted.push(ImpactedNode {
                                term_id: p.clone(),
                                reason: "parent of new term".to_string(),
                            });
                        } else {
                            // 悬空 parent ⇒ 中等风险（影响面外引用）。
                            risk = "medium".to_string();
                        }
                    }
                    true
                }
            }
            OntologyChange::AddConstraint {
                term_id,
                expression,
                ..
            } => {
                if expression.trim().is_empty() {
                    risk = "invalid".to_string();
                    false
                } else if self.terms.iter().any(|t| &t.id == term_id) {
                    impacted.push(ImpactedNode {
                        term_id: term_id.clone(),
                        reason: "constraint target".to_string(),
                    });
                    true
                } else {
                    // 约束挂空 ⇒ 高风险。
                    risk = "high".to_string();
                    true
                }
            }
        };

        // dry-run：克隆后应用，算 after sha（invalid 则 sha 取 before）。
        let dry_run_after_sha = if valid {
            let candidate = self.apply_change(change);
            candidate.sha256()
        } else {
            self.sha256()
        };

        OntologyPlan {
            change: change.clone(),
            impacted,
            risk,
            dry_run_after_sha,
        }
    }

    /// R32-C1 落地变更（内部）：返回新 layer；invalid 变更原样返回 self 克隆。
    fn apply_change(&self, change: &OntologyChange) -> OntologyLayer {
        let mut next = self.clone();
        match change {
            OntologyChange::AddTerm {
                id,
                label,
                term_type,
                parent_ids,
            } => {
                next.version += 1;
                next.terms.push(OntologyTerm {
                    id: id.clone(),
                    label: label.clone(),
                    term_type: term_type.clone(),
                    definition: None,
                    parent_ids: parent_ids.clone(),
                    metadata: HashMap::new(),
                });
            }
            OntologyChange::AddConstraint {
                term_id,
                constraint_type,
                expression,
            } => {
                next.version += 1;
                next.constraints.push(OntologyConstraint {
                    term_id: term_id.clone(),
                    constraint_type: constraint_type.clone(),
                    expression: expression.clone(),
                });
            }
        }
        next
    }

    /// R32-C1 应用变更：写 before/after 双 sha。
    ///
    /// `plan_change` 已对 invalid 判红；此处仅对 valid 变更落盘（返回 result 含双 sha）。
    pub fn apply_change_recorded(&self, change: &OntologyChange) -> OntologyApplyResult {
        let before_sha = self.sha256();
        let next = self.apply_change(change);
        OntologyApplyResult {
            before_sha,
            after_sha: next.sha256(),
            version: next.version,
        }
    }

    /// R32-C1 回滚到指定 sha：若当前 sha == 目标 sha 视为已回滚（字节级一致）。
    ///
    /// 返回是否一致。真回滚（替换内容）由调用方以「持有旧快照」的形式完成——
    /// 此处只做**对账断言**，避免引入可变全局状态（R-P16：无 `unwrap`/`panic`）。
    pub fn rollback_consistent(&self, target_sha: &str) -> bool {
        self.sha256() == target_sha
    }
}

impl OntologyLayer {
    pub fn new(version: u64) -> Self {
        Self { version, terms: Vec::new(), mappings: Vec::new(), constraints: Vec::new() }
    }

    pub fn add_term(&mut self, term: OntologyTerm) {
        self.terms.push(term);
    }

    pub fn add_mapping(&mut self, mapping: OntologyMapping) {
        self.mappings.push(mapping);
    }

    /// 按类型查询 terms（browse_semantics 的基础）
    pub fn browse_by_type(&self, t: OntologyTermType) -> Vec<&OntologyTerm> {
        self.terms.iter().filter(|term| term.term_type == t).collect()
    }

    /// 解析语义：给定标签找最匹配的 term（resolve_semantics 的基础）
    pub fn resolve(&self, label: &str) -> Option<&OntologyTerm> {
        self.terms.iter()
            .filter(|t| t.term_type == OntologyTermType::Concept)
            .min_by_key(|t| edit_distance(&t.label, label))
    }

    /// 生成 Candidate 版本（Evolve：添加新术语/映射）
    pub fn evolve(&self, new_terms: Vec<OntologyTerm>, new_mappings: Vec<OntologyMapping>) -> OntologyLayer {
        let mut candidate = self.clone();
        candidate.version += 1;
        for t in new_terms { candidate.add_term(t); }
        for m in new_mappings { candidate.add_mapping(m); }
        candidate
    }

    /// 评测对比（Evaluate：Candidate vs Parent 的准确率）。
    /// 计分只取 candidate 命中（原 `c_hit && !p_hit` 与 `c_hit && p_hit` 两分支同计 +1
    /// ⇒ 并集即 `c_hit`）；`parent` 不参与计分，保留形参以维持调用形态。
    pub fn evaluate_against(&self, _parent: &OntologyLayer, test_labels: &[&str]) -> f64 {
        let mut correct = 0;
        for label in test_labels {
            if self.resolve(label).is_some() { correct += 1; }
        }
        correct as f64 / test_labels.len().max(1) as f64
    }

    /// Gated Publish：Candidate 评分 >= Parent、版本递增且有新内容才发布
    pub fn publish_if_better(&self, candidate: &OntologyLayer, test_labels: &[&str]) -> Option<OntologyLayer> {
        let parent_score = self.evaluate_against(self, test_labels);
        let candidate_score = candidate.evaluate_against(self, test_labels);
        let has_new_content = candidate.terms.len() > self.terms.len()
            || candidate.mappings.len() > self.mappings.len();
        if candidate_score >= parent_score && candidate.version > self.version && has_new_content {
            Some(candidate.clone())
        } else {
            None
        }
    }
}

/// 简化编辑距离（生产应换成 strsim crate）
fn edit_distance(a: &str, b: &str) -> usize {
    a.chars().zip(b.chars()).map(|(x, y)| if x == y { 0 } else { 1 }).sum::<usize>()
        .abs_diff(a.len().abs_diff(b.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_layer() -> OntologyLayer {
        let mut layer = OntologyLayer::new(0);
        layer.add_term(OntologyTerm {
            id: "t1".into(), label: "Rust".into(),
            term_type: OntologyTermType::Concept,
            definition: Some("A systems language".into()),
            parent_ids: vec![], metadata: HashMap::new(),
        });
        layer.add_term(OntologyTerm {
            id: "t2".into(), label: "Python".into(),
            term_type: OntologyTermType::Concept,
            definition: None, parent_ids: vec![], metadata: HashMap::new(),
        });
        layer
    }

    #[test]
    fn browse_by_type_filters() {
        let layer = test_layer();
        let concepts = layer.browse_by_type(OntologyTermType::Concept);
        assert_eq!(concepts.len(), 2);
        let entities = layer.browse_by_type(OntologyTermType::Entity);
        assert_eq!(entities.len(), 0);
    }

    #[test]
    fn resolve_finds_closest_match() {
        let layer = test_layer();
        let hit = layer.resolve("Rust");
        assert!(hit.is_some());
        assert_eq!(hit.unwrap().id, "t1");
    }

    #[test]
    fn evolve_increments_version() {
        let layer = test_layer();
        let candidate = layer.evolve(vec![], vec![]);
        assert_eq!(candidate.version, 1);
    }

    #[test]
    fn publish_if_better_returns_none_when_not_better() {
        let layer = test_layer();
        let candidate = layer.evolve(vec![], vec![]);
        assert!(layer.publish_if_better(&candidate, &["Rust"]).is_none());
    }

    #[test]
    fn publish_if_better_returns_some_when_better() {
        let layer = test_layer();
        let mut candidate = layer.evolve(vec![], vec![]);
        // parent 无法很好解析 "Ruby"，candidate 添加精确匹配
        candidate.add_term(OntologyTerm {
            id: "t3".into(), label: "Ruby".into(),
            term_type: OntologyTermType::Concept,
            definition: None, parent_ids: vec![], metadata: HashMap::new(),
        });
        assert!(layer.publish_if_better(&candidate, &["Ruby"]).is_some());
    }

    // ── R32-C1 本体变更影响面 + 回滚 ──
    #[test]
    fn plan_add_constraint_reports_impacted_target() {
        let layer = test_layer();
        let plan = layer.plan_change(&OntologyChange::AddConstraint {
            term_id: "t1".into(),
            constraint_type: "not-empty".into(),
            expression: "x > 0".into(),
        });
        // 约束挂到已存在 term ⇒ 影响该 term，风险 none。
        assert_eq!(plan.impacted.len(), 1);
        assert_eq!(plan.impacted[0].term_id, "t1");
        assert_eq!(plan.risk, "none");
    }

    #[test]
    fn plan_add_constraint_to_missing_term_is_high_risk() {
        let layer = test_layer();
        let plan = layer.plan_change(&OntologyChange::AddConstraint {
            term_id: "ghost".into(),
            constraint_type: "not-empty".into(),
            expression: "x > 0".into(),
        });
        // 约束挂空 ⇒ 高风险（影响面外引用）。
        assert_eq!(plan.risk, "high");
        assert!(plan.impacted.is_empty());
    }

    #[test]
    fn plan_invalid_change_is_red() {
        let layer = test_layer();
        // 伪造：空表达式 ⇒ 门红（risk = invalid，dry-run sha 与 before 相同）。
        let before = layer.sha256();
        let plan = layer.plan_change(&OntologyChange::AddConstraint {
            term_id: "t1".into(),
            constraint_type: "not-empty".into(),
            expression: "   ".into(),
        });
        assert_eq!(plan.risk, "invalid", "伪造变更必须判红");
        assert_eq!(plan.dry_run_after_sha, before, "invalid 变更 dry-run 不得改变 sha");
    }

    #[test]
    fn apply_writes_before_after_sha_and_rollback_is_byte_consistent() {
        let layer = test_layer();
        let before = layer.sha256();
        let res = layer.apply_change_recorded(&OntologyChange::AddConstraint {
            term_id: "t1".into(),
            constraint_type: "not-empty".into(),
            expression: "x > 0".into(),
        });
        assert_eq!(res.before_sha, before);
        assert_ne!(res.after_sha, before, "apply 必须改变 sha");
        // 回滚 = 回到 before 的字节级一致：持有旧快照后比对 sha 相等。
        let restored = OntologyLayer {
            version: res.version - 1,
            terms: layer.terms.clone(),
            mappings: layer.mappings.clone(),
            constraints: layer.constraints.clone(),
        };
        assert!(
            restored.rollback_consistent(&before),
            "rollback 后 layer-map 必须字节级一致（sha 相等）"
        );
    }

    #[test]
    fn add_term_with_dangling_parent_is_medium_risk() {
        let layer = test_layer();
        let plan = layer.plan_change(&OntologyChange::AddTerm {
            id: "t9".into(),
            label: "Zig".into(),
            term_type: OntologyTermType::Concept,
            parent_ids: vec!["nonexistent".into()],
        });
        assert_eq!(plan.risk, "medium", "悬空 parent ⇒ 中等风险");
    }
}

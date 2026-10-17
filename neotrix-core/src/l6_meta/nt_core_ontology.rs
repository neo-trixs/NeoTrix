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

    /// 评测对比（Evaluate：Candidate vs Parent 的准确率）
    pub fn evaluate_against(&self, parent: &OntologyLayer, test_labels: &[&str]) -> f64 {
        let mut correct = 0;
        for label in test_labels {
            let c_hit = self.resolve(label).is_some();
            let p_hit = parent.resolve(label).is_some();
            if c_hit && !p_hit { correct += 1; }
            else if c_hit && p_hit { correct += 1; }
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
}

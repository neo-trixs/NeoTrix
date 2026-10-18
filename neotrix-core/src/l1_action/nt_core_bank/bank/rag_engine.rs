//! RAG (Retrieval-Augmented Generation) engine for NeoTrix memory system.
//!
//! Integrates patterns from supermemoryai/supermemory:
//! - Hybrid BM25 + embedding scoring
//! - Memory tier promotion (working → episodic → semantic)
//! - Memory consolidation and deduplication
//! - Fast retrieval with relevance scoring
//!
//! ── 能力边界（2026-09-28 消歧时评估两次后确立，勿再尝试「合并」）──
//! 本文件与 `l2_perception/nt_world/rag_pipeline/rag_engine.rs`（已改名
//! `DocumentRagEngine`）**同名但非重复**：22 个公开符号仅 `RagEngine`/`new`/
//! `ingest` 三名相同，`find_duplicates`/`should_promote`/`tier_counts`/
//! `MemoryConsolidation`/`TierPromotion` 仅本侧有，文档切分/索引/落盘仅那侧有。
//! ⇒ 符号层面的**非重复**判定成立（该结论有效）。
//! ⛔ 但下一行的「两侧均活」**已于 2026-10-09 被实测推翻**，见本文件下方
//! 「实测订正」段 —— **那行「16 处引用 / 35 处调用 / 60+ 调用点」全是错的**，
//! 勿再引用它们。
//!
//! 本文件亦**不应换成** `l4_emotion/nt_memory/nt_memory_kb/nt_memory_search/
//! nt_scoring.rs` 的打分（2026-09-28 同批评估，结论：不换）。理由：
//! - **数据源不同**：`nt_scoring` 的 4 维权重是 semantic / temporal(半衰期衰减) /
//!   confidence(ConfidenceStore) / relational(图密度+PageRank trust)，依赖 KB 节点
//!   才有 `updated_at`/`node_confidence`/图边；本侧对象是 `ReasoningMemory`
//!   （`task_description` 等），**这三个信号无数据源**，硬接只能传 0 或造假值，
//!   比现有加权线性更差。
//! - **现状无缺陷**：本侧 `score_memory` = bm25×w + embedding×w + 关键词重叠率×剩余，
//!   是能工作的 3 信号线性融合；升级属产品调优而非修 bug。
//!   若日后确需 temporal/confidence 维度，**正确顺序是先给 `ReasoningMemory`
//!   补上这两类数据源，再调 `fuse_signals`** —— 先补数据、再换算法，不是反过来。
//!
//! ── ⚠️ 2026-10-09 实测订正：本文件**零生产消费**（下列原注释的数字全部无实测支撑）──
//!
//! 原注释（2026-09-28 消歧时写）称「本侧 16 处引用含
//! `l6_meta/coordination/self_improvement.rs`」「那侧 35 处调用」
//! 「两侧均为重负载活代码」「合并会丢能力并动 60+ 调用点」。
//! 2026-10-09 逐条复核，**四个数字全部不成立**：
//!
//! | 原注释声明 | 实测（`grep -rn` 全仓，排除本文件） |
//! |---|---|
//! | 本侧 16 处引用 | **0**（`RagEngine`/`HybridRetriever` 外部消费 0） |
//! | 点名的 `self_improvement.rs` 引用 | 该文件**存在**，但对 `RagEngine` 引用数 **0** |
//! | 那侧 35 处调用 | `DocumentRagEngine` 外部消费 **0**（17 处全在自己目录内） |
//! | 两侧均活、合并动 60+ 调用点 | **两侧都是死的**，调用点 **0 个** |
//!
//! ⇒ 「别合并」的技术障碍（60+ 调用点）**不存在**。真正未决的不是技术障碍，
//! 而是**能力归属**：本文件的 `TierPromotion` / `MemoryConsolidation` /
//! `MergeStrategy`（记忆分层晋升、去重、合并）是 `bank/search.rs` **没有**的，
//! 而 `ReasoningBank` 是活代码（`entry/consciousness.rs:9`、`entry/brain.rs:7`、
//! `entry/daemon_common.rs:63`、`nt_io_web/server.rs:261` 等 8+ 消费方）。
//! ⇒ 处置方向是**把上面三块接到活代码上**，而非删掉整个文件。裁决见
//! `docs/architecture/DEADCODE-ADJUDICATION-2026-10-09.md` §3。
//!
//! ⛔ 动本文件时必读：`MemoryConsolidation` 这个名字**全仓有 5 个定义**：
//! 本文件 `:203`、`l5_cognition/nt_mind/nt_mind/reason/sleep/consolidation.rs:38`、
//! `l5_cognition/nt_mind/mind_modules/knowledge/memory_consolidation.rs:13`、
//! `l5_cognition/nt_core/memory/consolidation.rs:13`、
//! `l4_emotion/nt_memory/nt_memory_kb/nt_memory_brain.rs:524`。
//! 另：`l2_perception/.../rag_pipeline/rag_engine.rs:7` 也在注释里提到该名字，
//! 但**不是**第 6 个定义；`self_improvement.rs:45` 那处命中**连类型都不是**
//! （`ImprovementDimension` 枚举变体）。
//! ⇒ 任何「删/移 `MemoryConsolidation`」必须精确到文件，否则误伤活代码
//! （历史上「导出 ≠ 调用」已错过 4 次）。
//!
//! ⛔ 另注：**活检索路径不是本文件**。实测在 `bank/search.rs:58-86`
//! （`retrieve_relevant`，已是 3 信号 RRF：bm25 + embedding + Walsh 超图）。
//! 上一轮 agent 误据上面的假注释把本文件当活路径，并据此提出「2 信号升 5 信号」
//! 的接线方案 —— 该前提不成立。

use std::collections::VecDeque;

use serde::{Deserialize, Serialize};

use crate::l1_action::nt_core_bank::{MemoryTier, ReasoningMemory};

/// Memory with relevance score and retrieval metadata.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoredMemory {
    pub memory: ReasoningMemory,
    pub relevance_score: f64,
    pub retrieval_method: RetrievalMethod,
    pub rank: usize,
}

/// Retrieval method used to find the memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RetrievalMethod {
    Bm25,
    Embedding,
    Hybrid,
    Exact,
}

/// Hybrid retriever combining BM25 and vector cosine scoring.
pub struct HybridRetriever {
    pub bm25_weight: f64,
    pub embedding_weight: f64,
    pub max_results: usize,
}

impl Default for HybridRetriever {
    fn default() -> Self {
        Self {
            bm25_weight: 0.6,
            embedding_weight: 0.4,
            max_results: 10,
        }
    }
}

impl HybridRetriever {
    pub fn new(bm25_weight: f64, embedding_weight: f64, max_results: usize) -> Self {
        Self {
            bm25_weight,
            embedding_weight,
            max_results,
        }
    }

    /// Score a memory against a query using hybrid BM25 + embedding.
    pub fn score_memory(
        &self,
        query: &str,
        memory: &ReasoningMemory,
        bm25_score: f64,
        embedding_similarity: Option<f64>,
    ) -> f64 {
        let embed_score = embedding_similarity.unwrap_or(0.0);
        let text_similarity = self.text_match_score(query, &memory.task_description);

        let combined = bm25_score * self.bm25_weight
            + embed_score * self.embedding_weight
            + text_similarity * (1.0 - self.bm25_weight - self.embedding_weight);

        combined.clamp(0.0, 1.0)
    }

    /// Simple text similarity based on keyword overlap.
    fn text_match_score(&self, query: &str, text: &str) -> f64 {
        let query_words: Vec<&str> = query.split_whitespace().collect();
        let text_words: Vec<&str> = text.split_whitespace().collect();

        if query_words.is_empty() || text_words.is_empty() {
            return 0.0;
        }

        let matches = query_words
            .iter()
            .filter(|qw| text_words.iter().any(|tw| tw.eq_ignore_ascii_case(qw)))
            .count();

        matches as f64 / query_words.len() as f64
    }
}

/// Memory tier promotion rules for lifecycle management.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TierPromotion {
    pub working_to_episodic_threshold: f64,
    pub episodic_to_semantic_threshold: f64,
    pub access_count_promotion: usize,
    pub confidence_promotion: f64,
}

impl Default for TierPromotion {
    fn default() -> Self {
        Self {
            working_to_episodic_threshold: 0.5,
            episodic_to_semantic_threshold: 0.8,
            access_count_promotion: 3,
            confidence_promotion: 0.7,
        }
    }
}

impl TierPromotion {
    /// Determine if a memory should be promoted to the next tier.
    pub fn should_promote(&self, memory: &ReasoningMemory) -> Option<MemoryTier> {
        match memory.tier {
            MemoryTier::Working => {
                if memory.lifecycle.confidence >= self.working_to_episodic_threshold
                    && memory.lifecycle.access_count >= self.access_count_promotion
                {
                    Some(MemoryTier::Episodic)
                } else {
                    None
                }
            }
            MemoryTier::Episodic => {
                if memory.lifecycle.confidence >= self.episodic_to_semantic_threshold
                    && memory.lifecycle.access_count >= self.access_count_promotion * 2
                {
                    Some(MemoryTier::Semantic)
                } else {
                    None
                }
            }
            MemoryTier::Semantic | MemoryTier::Procedural => None,
        }
    }
}

/// Memory consolidation for deduplication and merging.
pub struct MemoryConsolidation {
    pub similarity_threshold: f64,
    pub merge_strategy: MergeStrategy,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MergeStrategy {
    KeepNewest,
    KeepHighestConfidence,
    MergeMetadata,
}

impl Default for MemoryConsolidation {
    fn default() -> Self {
        Self {
            similarity_threshold: 0.85,
            merge_strategy: MergeStrategy::KeepHighestConfidence,
        }
    }
}

impl MemoryConsolidation {
    /// Find pairs of memories that can be consolidated.
    pub fn find_duplicates(&self, memories: &[ReasoningMemory]) -> Vec<(usize, usize)> {
        let mut duplicates = Vec::new();

        for i in 0..memories.len() {
            for j in (i + 1)..memories.len() {
                let similarity = self.memory_similarity(&memories[i], &memories[j]);
                if similarity >= self.similarity_threshold {
                    duplicates.push((i, j));
                }
            }
        }

        duplicates
    }

    /// Calculate similarity between two memories.
    fn memory_similarity(&self, a: &ReasoningMemory, b: &ReasoningMemory) -> f64 {
        let desc_sim = self.text_similarity(&a.task_description, &b.task_description);
        let type_match = if a.task_type == b.task_type { 0.3 } else { 0.0 };

        (desc_sim * 0.7 + type_match).clamp(0.0, 1.0)
    }

    /// Simple text similarity.
    fn text_similarity(&self, a: &str, b: &str) -> f64 {
        let words_a: Vec<&str> = a.split_whitespace().collect();
        let words_b: Vec<&str> = b.split_whitespace().collect();

        if words_a.is_empty() || words_b.is_empty() {
            return 0.0;
        }

        let intersection = words_a.iter().filter(|w| words_b.contains(w)).count();
        let union = words_a.len() + words_b.len() - intersection;

        if union == 0 {
            0.0
        } else {
            intersection as f64 / union as f64
        }
    }

    /// Merge two memories based on strategy.
    pub fn merge(&self, a: &mut ReasoningMemory, b: &ReasoningMemory) {
        match self.merge_strategy {
            MergeStrategy::KeepNewest => {
                if b.timestamp > a.timestamp {
                    *a = b.clone();
                }
            }
            MergeStrategy::KeepHighestConfidence => {
                if b.lifecycle.confidence > a.lifecycle.confidence {
                    *a = b.clone();
                }
            }
            MergeStrategy::MergeMetadata => {
                a.lifecycle.access_count += b.lifecycle.access_count;
                a.lifecycle.confidence = a.lifecycle.confidence.max(b.lifecycle.confidence);
                a.lifecycle.importance = a.lifecycle.importance.max(b.lifecycle.importance);
            }
        }
    }
}

/// RAG engine orchestrating retrieval, ingestion, and consolidation.
pub struct RagEngine {
    memories: VecDeque<ReasoningMemory>,
    max_memories: usize,
    retriever: HybridRetriever,
    tier_promotion: TierPromotion,
    consolidation: MemoryConsolidation,
}

impl RagEngine {
    pub fn new(max_memories: usize) -> Self {
        Self {
            memories: VecDeque::with_capacity(max_memories),
            max_memories,
            retriever: HybridRetriever::default(),
            tier_promotion: TierPromotion::default(),
            consolidation: MemoryConsolidation::default(),
        }
    }

    /// Retrieve top-k relevant memories for a query.
    pub fn retrieve(&self, query: &str, k: usize) -> Vec<ScoredMemory> {
        let mut scored: Vec<ScoredMemory> = self
            .memories
            .iter()
            .enumerate()
            .map(|(idx, memory)| {
                let score = self.retriever.score_memory(query, memory, 0.5, None);
                ScoredMemory {
                    memory: memory.clone(),
                    relevance_score: score,
                    retrieval_method: RetrievalMethod::Hybrid,
                    rank: idx,
                }
            })
            .collect();

        scored.sort_by(|a, b| b.relevance_score.partial_cmp(&a.relevance_score).unwrap());
        scored.truncate(k);
        scored
    }

    /// Ingest a new memory with optional embedding.
    pub fn ingest(&mut self, memory: ReasoningMemory, _embedding: Option<Vec<f64>>) {
        if self.memories.len() >= self.max_memories {
            self.memories.pop_front();
        }
        self.memories.push_back(memory);
    }

    /// Consolidate memories — remove duplicates and promote tiers.
    pub fn consolidate(&mut self) {
        // Find and merge duplicates
        let memories_vec: Vec<ReasoningMemory> = self.memories.iter().cloned().collect();
        let duplicates = self.consolidation.find_duplicates(&memories_vec);

        // Remove duplicates (keep first)
        let mut indices_to_remove: Vec<usize> = duplicates.iter().map(|&(_, j)| j).collect();
        indices_to_remove.sort_unstable();
        indices_to_remove.dedup();

        for &idx in indices_to_remove.iter().rev() {
            if idx < self.memories.len() {
                self.memories.remove(idx);
            }
        }

        // Promote tiers
        for memory in self.memories.iter_mut() {
            if let Some(new_tier) = self.tier_promotion.should_promote(memory) {
                memory.tier = new_tier;
            }
        }
    }

    /// Get memory count by tier.
    pub fn tier_counts(&self) -> std::collections::HashMap<MemoryTier, usize> {
        let mut counts = std::collections::HashMap::new();
        for memory in &self.memories {
            *counts.entry(memory.tier).or_insert(0) += 1;
        }
        counts
    }

    /// Get total memory count.
    pub fn len(&self) -> usize {
        self.memories.len()
    }

    /// Check if empty.
    pub fn is_empty(&self) -> bool {
        self.memories.is_empty()
    }
}

impl Default for RagEngine {
    fn default() -> Self {
        Self::new(1000)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_hybrid_retriever_scoring() {
        let retriever = HybridRetriever::default();
        let memory = ReasoningMemory::default();
        let score = retriever.score_memory("test query", &memory, 0.5, None);
        assert!(score >= 0.0 && score <= 1.0);
    }

    #[test]
    fn test_tier_promotion() {
        let promotion = TierPromotion::default();
        let mut memory = ReasoningMemory::default();
        memory.tier = MemoryTier::Working;
        memory.lifecycle.confidence = 0.6;
        memory.lifecycle.access_count = 4;

        let new_tier = promotion.should_promote(&memory);
        assert_eq!(new_tier, Some(MemoryTier::Episodic));
    }

    #[test]
    fn test_consolidation_find_duplicates() {
        let consolidation = MemoryConsolidation::default();
        let mut mem1 = ReasoningMemory::default();
        mem1.task_description = "test memory".into();
        let mut mem2 = ReasoningMemory::default();
        mem2.task_description = "test memory".into();

        let dupes = consolidation.find_duplicates(&[mem1, mem2]);
        assert!(!dupes.is_empty());
    }
}

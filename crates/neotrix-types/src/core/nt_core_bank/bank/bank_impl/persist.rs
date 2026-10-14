use std::collections::HashMap;
use std::sync::atomic::AtomicBool;
use std::sync::RwLock;

use serde::{Deserialize, Serialize};

use super::ReasoningBank;
use crate::core::fs_util::{atomic_write_signed, verify_sig};
use crate::core::nt_core_knowledge::TaskType;
use crate::core::nt_core_bank::iteration::Bm25Index;
use crate::core::nt_core_bank::ReasoningMemory;

#[derive(Serialize, Deserialize)]
struct ReasoningBankSnapshot {
    memories: Vec<ReasoningMemory>,
    max_memories: usize,
    task_type_index: HashMap<TaskType, Vec<usize>>,
    hypergraph: Option<crate::core::nt_core_graph::HyperGraph>,
    wraps_layered_memory: bool,
}

/// rkyv 快照帧（2026-10-14，EVOLUTION-ARCH H3 Task 6；与 core 侧
/// neotrix-core/src/l1_action/nt_core_bank/bank/store.rs 逐行同步，
/// 保持镜像零漂移。设计说明见 core 侧注释）。
#[cfg(feature = "rkyv-storage")]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Debug, PartialEq)]
struct BankSnapshot {
    count: u32,
    payload: Vec<u8>,
}

impl ReasoningBank {
    pub fn save_to(&self, path: &std::path::Path) -> Result<(), String> {
        let snapshot = ReasoningBankSnapshot {
            memories: self.memories.iter().cloned().collect(),
            max_memories: self.max_memories,
            task_type_index: self.task_type_index.clone(),
            hypergraph: self.hypergraph.clone(),
            wraps_layered_memory: self.wraps_layered_memory,
        };
        // Use versioned envelope for future migration support
        let enveloped = crate::core::persist_envelope::write_envelope(&snapshot)
            .map_err(|e| format!("envelope bank: {}", e))?;
        atomic_write_signed(path, &enveloped)
            .map_err(|e| format!("atomic write bank: {}", e))?;
        Ok(())
    }

    pub fn load_from(path: &std::path::Path) -> Result<Self, String> {
        if !path.exists() {
            return Ok(Self {
                memories: std::collections::VecDeque::new(),
                max_memories: 100,
                task_type_index: HashMap::new(),
                bm25: RwLock::new(Bm25Index::empty()),
                bm25_dirty: AtomicBool::new(false),
                hypergraph: None,
                #[cfg(feature = "e8-theory")]
                wh_index: None,
                wraps_layered_memory: false,
                layered: None,
            });
        }
        let json_bytes = std::fs::read_to_string(path).map_err(|e| format!("read bank: {}", e))?;
        if let Err(e) = verify_sig(path, json_bytes.as_bytes()) {
            log::warn!("[bank] integrity check skipped (pre-existing file): {}", e);
        }
        // Read through versioned envelope (handles backward compat with plain JSON)
        let snapshot: ReasoningBankSnapshot = crate::core::persist_envelope::read_envelope(path, json_bytes.as_bytes())
            .map_err(|e| format!("deserialize bank: {}", e))?;

        let mut task_type_index: HashMap<TaskType, Vec<usize>> = HashMap::new();
        for (i, mem) in snapshot.memories.iter().enumerate() {
            task_type_index.entry(mem.task_type).or_default().push(i);
        }

        Ok(Self {
            memories: snapshot.memories.into(),
            max_memories: snapshot.max_memories,
            task_type_index,
            bm25: RwLock::new(Bm25Index::empty()),
            bm25_dirty: AtomicBool::new(true),
            hypergraph: snapshot.hypergraph,
            #[cfg(feature = "e8-theory")]
            wh_index: None,
            wraps_layered_memory: snapshot.wraps_layered_memory,
            layered: None,
        })
    }

    pub fn enable_hypergraph(&mut self, initial_capacity: usize) {
        let graph = crate::core::nt_core_graph::HyperGraph::with_capacity(initial_capacity);
        self.hypergraph = Some(graph);
    }

    pub fn index_memory(&mut self, memory_id: &str) -> Result<(), String> {
        let graph = self.hypergraph.as_mut().ok_or_else(|| "hypergraph not enabled".to_string())?;
        let mem = self.memories.iter().find(|m| m.id == memory_id).cloned()
            .ok_or_else(|| format!("memory not found: {}", memory_id))?;

        let node_type = match mem.task_type {
            TaskType::Learning | TaskType::Research | TaskType::Reflection | TaskType::MetaCognition => crate::core::nt_core_graph::HyperNodeType::Concept,
            TaskType::CodeAnalysis | TaskType::CodeReview | TaskType::CodeGeneration => crate::core::nt_core_graph::HyperNodeType::Pattern,
            TaskType::UIDesign | TaskType::Security => crate::core::nt_core_graph::HyperNodeType::Skill,
            TaskType::Planning => crate::core::nt_core_graph::HyperNodeType::Goal,
            _ => crate::core::nt_core_graph::HyperNodeType::Memory,
        };

        let mut node = crate::core::nt_core_graph::HyperNode::new(&mem.id, node_type, &mem.task_description, mem.reward);
        if let Some(ref emb) = mem.embedding { node.embedding = emb.clone(); }
        graph.add_node(node);

        let existing_ids: Vec<String> = graph.nodes.keys().cloned().collect();
        for other_id in &existing_ids {
            if other_id == memory_id { continue; }
            if let Some(other_node) = graph.nodes.get(other_id) {
                let mut strength = 0.0;
                if let Some(ref emb) = mem.embedding {
                    if !other_node.embedding.is_empty() {
                        strength = crate::core::nt_core_graph::HyperGraph::cosine_similarity(emb, &other_node.embedding);
                    }
                }
                if strength == 0.0 {
                    if let Some(other_mem) = self.memories.iter().find(|m| m.id == *other_id) {
                        if other_mem.task_type == mem.task_type { strength = 0.5; }
                    }
                }
                if strength > 0.3 {
                    graph.add_edge(memory_id, other_id, crate::core::nt_core_graph::EdgeRelation::SimilarTo, strength);
                }
            }
        }
        Ok(())
    }

    pub fn hypergraph_traverse(&self, start_memory_id: &str, depth: usize) -> Vec<String> {
        let graph = match self.hypergraph { Some(ref g) => g, None => return Vec::new() };
        let nodes = graph.traverse(start_memory_id, depth);
        nodes.iter().map(|n| n.id.clone()).collect()
    }

    #[cfg(feature = "rkyv-storage")]
    pub fn store_to_rkyv(&self, subdir: &str) -> Result<(), String> {
        use std::path::PathBuf;
        let dir = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."))
            .join("neotrix").join("rkyv").join(subdir);
        std::fs::create_dir_all(&dir).map_err(|e| format!("create rkyv dir: {}", e))?;
        let memories: Vec<&ReasoningMemory> = self.memories.iter().collect();
        let json = serde_json::to_vec(&memories)
            .map_err(|e| format!("serialize bank: {}", e))?;
        let snap = BankSnapshot { count: memories.len() as u32, payload: json };
        let bytes = rkyv::to_bytes::<rkyv::rancor::Error>(&snap)
            .map_err(|e| format!("rkyv archive bank: {e}"))?;
        let path = dir.join("bank.rkyv");
        std::fs::write(&path, &bytes[..]).map_err(|e| format!("write bank: {}", e))?;
        log::info!("[rkyv] stored {} memories to {:?}", memories.len(), path);
        Ok(())
    }

    #[cfg(feature = "rkyv-storage")]
    pub fn load_from_rkyv(&mut self, subdir: &str) -> Result<usize, String> {
        use std::path::PathBuf;
        let base = dirs::data_dir().unwrap_or_else(|| PathBuf::from("."))
            .join("neotrix").join("rkyv").join(subdir);
        // 新帧优先，旧 bank.json 只读兼容（已部署节点的迁移路径）。
        let json: Vec<u8> = {
            let framed = base.join("bank.rkyv");
            if framed.exists() {
                // 注：memmap2 的文件映射构造全是 `unsafe fn`（0.9.11 源码实证），
                // 与本仓 R-P1 `#![forbid(unsafe_code)]` 结构互斥，故读路径用
                // fs::read + rkyv 校验帧。memmap2 出路是 OUT-OF-LAYER 独立
                // crate（neotrix-sysctl 先例），不在本批做。设计详见 core 侧。
                let bytes =
                    std::fs::read(&framed).map_err(|e| format!("read bank: {}", e))?;
                let snap: BankSnapshot =
                    rkyv::from_bytes::<BankSnapshot, rkyv::rancor::Error>(&bytes[..])
                        .map_err(|e| format!("rkyv verify bank: {e}"))?;
                snap.payload
            } else {
                let legacy = base.join("bank.json");
                if !legacy.exists() {
                    return Ok(0);
                }
                std::fs::read(&legacy).map_err(|e| format!("read bank: {}", e))?
            }
        };
        let memories: Vec<ReasoningMemory> = serde_json::from_slice(&json)
            .map_err(|e| format!("deserialize bank: {}", e))?;
        let count = memories.len();
        for mem in memories {
            self.store(mem);
        }
        log::info!("[rkyv] loaded {} memories", count);
        Ok(count)
    }
}

#[cfg(test)]
mod mirror_gate_tests {
    /// R4 镜像差分门（2026-10-14）：本文件 `BankSnapshot` 必须与 core 侧
    /// `neotrix-core/src/l1_action/nt_core_bank/bank/store.rs` 的同名定义
    /// 逐行一致（属性 + 字段；doc 注释互指、合法差异故剔除）。
    ///
    /// 为什么是文本门：两处 struct 皆私有，跨 crate 行为测试不可达；
    /// rkyv 帧是跨节点线格式，一处加字段另一处不加 = 已部署节点的
    /// 读帧静默错位（`from_bytes` 校验失败或错位解析），故分叉必须红。
    /// 路径按 workspace 布局解析；core 侧读不到即 Err（fail-closed，不静默过）。
    ///
    /// 变异：在任一侧加/改/删一个字段或 derive ⇒ 本测试红。
    #[test]
    fn bank_snapshot_mirror_matches_core_side() {
        let here = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let mine = here.join("src/core/nt_core_bank/bank/bank_impl/persist.rs");
        let core = here.join("../../neotrix-core/src/l1_action/nt_core_bank/bank/store.rs");
        let mine_src = std::fs::read_to_string(&mine)
            .expect("mirror gate: own source unreadable");
        let core_src = std::fs::read_to_string(&core)
            .expect("mirror gate: core side source unreadable (workspace layout required)");
        let mine_block = snapshot_block(&mine_src).expect("own BankSnapshot block");
        let core_block = snapshot_block(&core_src).expect("core BankSnapshot block");
        assert_eq!(
            mine_block, core_block,
            "BankSnapshot 镜像分叉：types 侧与 core 侧须同步改（MIRROR-FORK §5）"
        );
    }

    /// 抽取 `struct BankSnapshot` 定义块：上溯连续 `#[...]` 属性行，
    /// 下探花括号配平的 `}`。doc 注释（`///`）天然落在属性区之外，被剔除。
    fn snapshot_block(src: &str) -> Option<String> {
        let lines: Vec<&str> = src.lines().collect();
        let struct_at = lines.iter().position(|l| {
            let t = l.trim_start();
            t.starts_with("struct BankSnapshot")
                && !t.starts_with("struct BankSnapshots")
        })?;
        let mut attr_at = struct_at;
        while attr_at > 0 && lines[attr_at - 1].trim_start().starts_with("#[") {
            attr_at -= 1;
        }
        let mut depth: i32 = 0;
        let mut started = false;
        let mut end = struct_at;
        for (i, l) in lines.iter().enumerate().skip(struct_at) {
            for c in l.chars() {
                if c == '{' {
                    depth += 1;
                    started = true;
                } else if c == '}' {
                    depth -= 1;
                }
            }
            if started && depth == 0 {
                end = i;
                break;
            }
        }
        if !started || depth != 0 {
            return None;
        }
        Some(lines[attr_at..=end].join("\n"))
    }
}

use std::path::Path;
use std::sync::atomic::Ordering;

use crate::l1_action::nt_core_bank::{
    L1Memory, MemoryTier, OffloadManager, PipelineConfig, PipelineState, ReasoningBank,
    ReasoningMemory,
};

// E4（2026-10-14）：rkyv 存储路径（store_to_rkyv/load_from_rkyv/BankSnapshot）
// 全仓调用点 = 0，属死代码。已删除。rkyv-storage feature 保留占位（CI 矩阵
// 在列），待有真实消费者时再接线。判据：grep -rn "store_to_rkyv" = 0。

impl ReasoningBank {
    pub fn store_with_pipeline(
        &mut self,
        memory: ReasoningMemory,
        offload: &mut OffloadManager,
        state: &mut PipelineState,
        config: &PipelineConfig,
    ) {
        let _ = offload.offload_memory(&memory);
        self.store(memory);
        state.record_memory();
        if state.should_trigger_l1(config) {
            let memories: Vec<ReasoningMemory> = self.memories().iter().cloned().collect();
            let l1_results: Vec<L1Memory> = memories
                .iter()
                .filter_map(|m| {
                    let content = m
                        .t3_views
                        .semantic_view
                        .as_ref()
                        .or(m.t3_views.struct_view.as_ref())?;
                    let mem_type = if m.task_description.contains("security")
                        || m.task_description.contains("safety")
                    {
                        "instruction"
                    } else if m.reward > 0.7 {
                        "episodic"
                    } else {
                        "persona"
                    };
                    Some(L1Memory {
                        id: uuid::Uuid::new_v4().to_string(),
                        content: content.clone(),
                        mem_type: mem_type.to_string(),
                        priority: m.reward,
                        source_memory_id: m.id.clone(),
                        created_at: chrono::Utc::now().timestamp(),
                    })
                })
                .collect();
            if !l1_results.is_empty() {
                let _ = offload.save_l1_extraction(&l1_results);
                state.l1_count += 1;
                state.pending_memories = 0;
                state.last_l1_time = chrono::Utc::now().timestamp();
            }
        }
    }

    pub fn save_pipeline_checkpoint(state: &PipelineState, path: &Path) -> Result<(), String> {
        let json = serde_json::to_string_pretty(state)
            .map_err(|e| format!("Checkpoint serialize: {}", e))?;
        std::fs::write(path, &json).map_err(|e| format!("Checkpoint write: {}", e))
    }

    pub fn load_pipeline_checkpoint(path: &Path) -> PipelineState {
        let content = match std::fs::read_to_string(path) {
            Ok(c) => c,
            Err(e) => {
                log::warn!("[checkpoint] read failed: {}", e);
                return PipelineState::new();
            }
        };
        match serde_json::from_str::<PipelineState>(&content) {
            Ok(state) => state,
            Err(e) => {
                log::warn!("[checkpoint] parse failed: {}", e);
                PipelineState::new()
            }
        }
    }

    pub fn split_context(memories: &[ReasoningMemory]) -> (Vec<String>, Vec<String>) {
        let mut stable = Vec::new();
        let mut dynamic = Vec::new();
        for m in memories {
            let entry = format!(
                "[{}] {} (reward={:.2})",
                if m.success { "OK" } else { "FAIL" },
                m.task_description,
                m.reward
            );
            if m.reward > 0.7 || m.tier == MemoryTier::Procedural {
                stable.push(entry);
            } else {
                dynamic.push(entry);
            }
        }
        (stable, dynamic)
    }

    pub fn store_deferred(&mut self, memory: ReasoningMemory) {
        self.memories.push_back(memory);
        self.bm25_dirty.store(true, Ordering::Relaxed);
    }
}

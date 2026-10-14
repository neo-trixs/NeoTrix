use std::path::Path;
use std::sync::atomic::Ordering;

use crate::l1_action::nt_core_bank::{
    L1Memory, MemoryTier, OffloadManager, PipelineConfig, PipelineState, ReasoningBank,
    ReasoningMemory,
};

/// rkyv 快照帧（2026-10-14，EVOLUTION-ARCH H3 Task 6）。
/// 为什么是 JSON-in-rkyv 而非 ReasoningMemory 零拷贝归档：
/// ReasoningMemory 的 TaskType/RewardSource 来自 neotrix-types 外部类型，
/// 全量 Archive 派生会被外部类型卡住。快照只归档 std 类型
/// （count + JSON payload），rkyv 提供校验帧（from_bytes 做 CheckBytes）。
/// memmap2 不在本批接线：其文件映射构造全是 `unsafe fn`（0.9.11 实证），
/// 与 R-P1 互斥，出路是 OUT-OF-LAYER 独立 crate（neotrix-sysctl 先例）。
/// types 单点真身落地后可再下沉为真正的零拷贝行。
/// types 侧镜像（crates/neotrix-types/.../bank_impl/persist.rs）须同步改，
/// 保持镜像零漂移（MIRROR-FORK-2026-09-30 §5）。
#[cfg(feature = "rkyv-storage")]
#[derive(rkyv::Archive, rkyv::Serialize, rkyv::Deserialize, Debug, PartialEq)]
struct BankSnapshot {
    count: u32,
    payload: Vec<u8>,
}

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

    #[cfg(feature = "rkyv-storage")]
    pub fn store_to_rkyv(&self, subdir: &str) -> Result<(), String> {
        use std::path::PathBuf;
        let dir = dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("neotrix")
            .join("rkyv")
            .join(subdir);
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
        let base = dirs::data_dir()
            .unwrap_or_else(|| PathBuf::from("."))
            .join("neotrix")
            .join("rkyv")
            .join(subdir);
        // 新帧优先，旧 bank.json 只读兼容（已部署节点的迁移路径）。
        let json: Vec<u8> = {
            let framed = base.join("bank.rkyv");
            if framed.exists() {
                // 注：memmap2 的文件映射构造全是 `unsafe fn`（0.9.11 源码实证），
                // 与本仓 R-P1 `#![forbid(unsafe_code)]` 结构互斥，故读路径用
                // fs::read + rkyv 校验帧（from_bytes 做 CheckBytes）。
                // memmap2 真正的出路是 OUT-OF-LAYER 独立 crate（neotrix-sysctl
                // 先例：crate 级 allow + 书面理由），不在本批做。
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
        let memories: Vec<ReasoningMemory> =
            serde_json::from_slice(&json).map_err(|e| format!("deserialize bank: {}", e))?;
        let count = memories.len();
        for mem in memories {
            self.store(mem);
        }
        log::info!("[rkyv] loaded {} memories", count);
        Ok(count)
    }
}

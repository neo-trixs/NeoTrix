use super::brain_impl::{ReasoningBrain, BrainMetadata, DefaultSealStrategy};
use crate::l2_perception::nt_core_knowledge::SourceAccessTracker;
use crate::l0_substrate::nt_core_error::{NeoTrixError, NeoTrixResult};

impl ReasoningBrain {
    /// 保存ReasoningBrain状态 (KB 直写, 双 key: brain=capability, brain_metadata=元数据)
    pub fn save(&self) -> NeoTrixResult<()> {
        self.save_to_dir(None)
    }

    /// 保存ReasoningBrain状态到指定目录（用于测试 / 显式目录）
    /// 写入 brain.json + brain_metadata.json (含 HMAC 完整性语义)。
    /// 生产路径 (None) → KB kv_store state.brain + state.brain_metadata (Phase 2c 迁移),
    ///   dual-write 保留 legacy 文件形状供旧 reader (entry/server/doctor) 兼容。
    pub fn save_to_dir(&self, base_dir: Option<&std::path::Path>) -> NeoTrixResult<()> {
        let brain_data = serde_json::to_string_pretty(&self.capability)
            .map_err(|e| NeoTrixError::Serde(format!("序列化失败: {}", e)))?;
        let metadata = BrainMetadata {
            capability: self.capability.clone(),
            task_affinity: self.task_affinity.clone(),
            absorption_history: self.absorption_history.clone(),
            learning_rate: self.learning_rate,
              total_absorb_count: self.total_absorb_count,
              custom_sources: self.custom_sources.clone(),
              evaluation_history: self.evaluation_history.clone(),
          };
        let metadata_json = serde_json::to_string_pretty(&metadata)
            .map_err(|e| NeoTrixError::Serde(format!("元数据序列化失败: {}", e)))?;

        match base_dir {
            Some(dir) => {
                // 2026-10-19（run-67 windows 编译实证）：权限位是 unix 专属。
                #[cfg(unix)]
                use std::os::unix::fs::PermissionsExt;
                let brain_path = dir.join("brain.json");
                let metadata_path = dir.join("brain_metadata.json");
                if let Some(parent) = brain_path.parent() {
                    std::fs::create_dir_all(parent)?;
                }
                // 原子写：crash 中途不截断原文件 (R-P16 对应代码侧)
                neotrix_types::fs_util::atomic_write(&brain_path, brain_data.as_bytes())?;
                #[cfg(unix)]
                let _ = std::fs::set_permissions(&brain_path, std::fs::Permissions::from_mode(0o600));
                neotrix_types::fs_util::atomic_write(&metadata_path, metadata_json.as_bytes())?;
                #[cfg(unix)]
                let _ = std::fs::set_permissions(&metadata_path, std::fs::Permissions::from_mode(0o600));
                Ok(())
            }
            None => {
                crate::l5_cognition::nt_core_state::save("brain", &brain_data)
                    .map_err(NeoTrixError::Io)?;
                crate::l5_cognition::nt_core_state::save("brain_metadata", &metadata_json)
                    .map_err(NeoTrixError::Io)?;
                Ok(())
            }
        }
    }

    /// 从 KB 加载ReasoningBrain状态 (legacy brain_metadata.json 作 fallback)
    pub fn load() -> NeoTrixResult<Self> {
        Self::load_from_dir(None)
    }

    pub fn load_from_dir(base_dir: Option<&std::path::Path>) -> NeoTrixResult<Self> {
        let metadata_json = match base_dir {
            Some(dir) => {
                let metadata_path = dir.join("brain_metadata.json");
                match std::fs::read_to_string(&metadata_path) {
                    Ok(json) => json,
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                        return Err(NeoTrixError::Memory("未找到保存的brain状态".to_string()));
                    }
                    Err(e) => return Err(NeoTrixError::Io(e.to_string())),
                }
            }
            None => match crate::l5_cognition::nt_core_state::load("brain_metadata") {
                Some(json) => json,
                None => return Err(NeoTrixError::Memory("未找到保存的brain状态".to_string())),
            },
        };

        let metadata: BrainMetadata = serde_json::from_str(&metadata_json)
            .map_err(|e| NeoTrixError::Serde(format!("解析元数据失败: {}", e)))?;

        Ok(Self {
            capability: metadata.capability,
            task_affinity: metadata.task_affinity,
            absorption_history: metadata.absorption_history,
            learning_rate: metadata.learning_rate,
              total_absorb_count: metadata.total_absorb_count,
              custom_sources: metadata.custom_sources,
              evaluation_history: metadata.evaluation_history,
              source_access_tracker: SourceAccessTracker::default(),
            harness_history: Vec::new(),
            harness_current: None,
            weight_history: Vec::new(),
            learning_rate_budget: 5.0,
            max_budget: 10.0,
            strategy: Box::new(DefaultSealStrategy),
            fisher: None,
            ewc_lambda: 0.5,
        })
    }

    /// 检查是否存在已保存的状态
    pub fn has_saved_state() -> bool {
        crate::l5_cognition::nt_core_state::load("brain_metadata").is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    
    use crate::l5_cognition::nt_mind::nt_mind::seal_core::core::CapabilityVector;
    use crate::l5_cognition::nt_mind::nt_mind::seal_core::self_iterating::brain_ewc::EvaluationRecord;
    use crate::l2_perception::nt_world::nt_world_model::TaskType;

    /// P2.2 变异证据：evaluation_history 落盘后跨重启存活。
    /// 修前 `brain_metadata.json` 不含该字段 ⇒ `RewardLedger` 每次重启都从空重来，
    /// 于是「跨迭代累积的真实测量」这条设计前提失效。
    #[test]
    fn evaluation_history_survives_save_load_roundtrip() {
        let dir = std::env::temp_dir().join(format!("nt_brain_eval_hist_roundtrip_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");

        let mut brain = ReasoningBrain::new();
        brain.evaluation_history.push(EvaluationRecord {
            iteration: 7,
            task_type: TaskType::General,
            score_before: 0.10,
            score_after: 0.85,
            improved: true,
        });

        brain.save_to_dir(Some(dir.as_path())).expect("save_to_dir");
        let loaded = ReasoningBrain::load_from_dir(Some(dir.as_path())).expect("load_from_dir");

        assert_eq!(
            loaded.evaluation_history.len(),
            1,
            "evaluation_history 未跨重启存活 ⇒ RewardLedger 会退化成每轮从零重推"
        );
        let rec = &loaded.evaluation_history[0];
        assert_eq!(rec.iteration, 7);
        assert_eq!(rec.score_after, 0.85);
        assert!(rec.improved);

        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 旧档兼容：没有 evaluation_history 字段的历史 brain_metadata.json 仍须可读。
    /// 这是 `#[serde(default)]` 的存在理由 —— 否则加字段会把所有既有存档变成硬失败。
    #[test]
    fn legacy_metadata_without_evaluation_history_still_loads() {
        let dir = std::env::temp_dir().join(format!("nt_brain_eval_hist_legacy_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp dir");

        let meta = BrainMetadata {
            capability: CapabilityVector::default(),
            task_affinity: std::collections::HashMap::new(),
            absorption_history: Vec::new(),
            learning_rate: 0.05,
            total_absorb_count: 0,
            custom_sources: std::collections::HashMap::new(),
            evaluation_history: Vec::new(),
        };
        let mut as_json = serde_json::to_value(&meta).expect("to_value");
        as_json
            .as_object_mut()
            .expect("metadata is object")
            .remove("evaluation_history");
        std::fs::write(
            dir.join("brain_metadata.json"),
            serde_json::to_string(&as_json).expect("to_string"),
        )
        .expect("write legacy metadata");

        let loaded = ReasoningBrain::load_from_dir(Some(dir.as_path())).expect("load legacy");
        assert!(loaded.evaluation_history.is_empty(), "缺字段须回落为空而非报错");

        let _ = std::fs::remove_dir_all(&dir);
    }
}

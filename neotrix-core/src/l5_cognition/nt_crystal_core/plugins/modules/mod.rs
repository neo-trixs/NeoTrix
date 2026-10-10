pub mod nt_memory_module;
pub mod nt_perception_module;
pub mod nt_action_module;
pub mod nt_emotion_module;
pub mod nt_safety_module;
pub mod nt_meta_module;

pub use nt_memory_module::NtMemoryModule;
pub use nt_perception_module::NtPerceptionModule;
pub use nt_action_module::NtActionModule;
pub use nt_emotion_module::NtEmotionModule;
pub use nt_safety_module::NtSafetyModule;
pub use nt_meta_module::NtMetaModule;

use super::nt_ctm::CTMModule;
use super::super::consciousness::CrystalConsciousness;
use std::sync::{Arc, Mutex};

/// 创建所有 CTM 模块
pub fn create_all_modules(consciousness: Arc<Mutex<CrystalConsciousness>>) -> Vec<Box<dyn CTMModule>> {
    vec![
        Box::new(NtMemoryModule::new(consciousness)),
        Box::new(NtPerceptionModule::new()),
        Box::new(NtActionModule::new()),
        Box::new(NtEmotionModule::new()),
        Box::new(NtSafetyModule::new()),
        Box::new(NtMetaModule::new()),
    ]
}

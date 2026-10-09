pub mod nt_feel;
pub mod nt_feel_facade;
pub mod nt_memory;
// 成本计量模块体在 L0；L4 仅 re-export 旧路径，不再把模块体编两遍。
pub use crate::l0_substrate::nt_cost_tracker;

// ============================================================================
// Absorbed — 从 neotrix-sim 吸收
// ============================================================================
/// Emotion-to-Reasoning Bridge — absorbed from neotrix-sim (PAD → GWT/E8/CT)
pub mod nt_emotion_reasoning_bridge;
/// EVO-10 RL＋仿真评估器（场景/风格化事实/可验证reward纯逻辑）
pub mod nt_sim_eval;

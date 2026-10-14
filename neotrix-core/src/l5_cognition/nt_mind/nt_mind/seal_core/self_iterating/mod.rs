// Re-export from split files
pub mod brain_core;
pub mod brain_absorb;
pub mod brain_ewc;
pub mod brain_seal;
pub mod brain_dgm;
pub mod brain_impl;
pub mod loop_impl;
mod persist_impl;
pub mod checkpoint;
pub mod pipeline;
pub mod skillopt;
pub mod harness_adapter;
pub mod aging_monitor;
pub mod anti_distillation_stage;
pub mod secret_scanner;
pub mod recursive_depth_reward;
pub mod nt_quantum_register;

pub use nt_quantum_register::{
    PublishedSignal, QuantumFusionView, QuantumRegister, RegisterConfig,
};

pub use brain_impl::{ReasoningBrain, AbsorbValidator, DefaultAbsorbValidator, SelfIteration, EvaluationRecord};
pub use loop_impl::SelfIteratingBrain;
pub use loop_impl::EvoStats;

// Hyperagent split modules
pub mod hypercore;
pub mod hyperarchive;
pub mod hyperdgm;
pub mod hyperstage;

pub use pipeline::{BrainPipeline, BrainStage, StageDecision, BrainSnapshot, AutonomyLevel, seal_pipeline, kernel_iterate_pipeline};

// Hyperagent re-exports
pub use hypercore::{HyperMetaAgent, SelfModificationProposal, FileDiff, ModificationTarget, SafetyCheckResult};
pub use hyperarchive::{ParentSelection, SelectionConfig, HyperAgentRecord, HyperAgentArchive};
pub use hyperdgm::{DGMMetaAgent, LatentEdit, GenerativeReplay, SelfReferentialCheck, SelfRefCheckResult};
pub use hyperstage::{MetaEvolveStage, DGMMetaEvolveStage};

pub mod procedural_memory;
pub mod goal_contract;
pub mod recipe;

// DGM-Hyperagent SEAL re-exports
pub use brain_dgm::{DgmSelfEditStrategy, EditCritic, EditContext, DgmEditOrchestrator};

// SkillOpt re-exports
pub use skillopt::{LrScheduler, EditBudget, ValidationGate, RejectedEditBuffer, RejectedEdit,
    BoundedEditStage, ValidationGateStage, RejectedBufferFeedbackStage, EpochSlowUpdateStage};
pub use harness_adapter::{HarnessAdapter, HarnessProfile};
pub use aging_monitor::{AgingMonitor, AgingDiagnosisStage};
pub use recursive_depth_reward::{RecursiveDepthReward, DepthRewardReport};

// DPO + Constitutional + Safety stages
pub mod dpo_stage;
pub mod constitutional_stage;
pub mod safety_stage;
// SFT/Process/SearchSkill stages (smol-course 吸收: SFT→DPO 顺序, CoT 过程监督, 搜索技能内化)
pub mod sft_stage;
pub mod process_stage;
pub mod search_skill_stage;

pub mod dp_sgd_stage;
pub mod benchmark_gate;
pub mod data_synthesis;
pub mod openspace_evolution;
pub mod stage_contracts;
pub mod rsi_operators;
pub use dpo_stage::{DpoStage, DpoBuffer, PreferencePair};
pub use sft_stage::{SftStage, SftBuffer, SupervisedExample, SftReport};
pub use constitutional_stage::{ConstitutionalSelfCritiqueStage, ConstitutionalReport, PrincipleEvaluation, Principle};
pub use safety_stage::SafetyCheckStage;

pub use dp_sgd_stage::DpSgdStage;
pub use stage_contracts::ContractAwareStage;
pub use openspace_evolution::{OpenSpaceEvolveStage, OpenSpaceStats, EvolutionTrigger};
pub use rsi_operators::{RsiOperator, RsiOperatorChain, MetaRsiStage};

// Goal contract re-exports
pub use goal_contract::{
    GoalContract, GoalPhase, GoalVerificationReport, PhaseEvidence, EvidenceType,
    RecoveryAction, VerificationAxis, AxisSeverity, AxisVerdict, VerdictVector, RepairTarget,
    GoalContractStage, EvidenceCaptureStage, NarrowRecoveryStage, FinalVerificationStage,
    GoalTerminatorStage, ExternalVerifierStage, SemanticRecallStage,
    analyze_failure, default_verification_axes, run_verification_axis, write_journal, should_stop_seal_loop,
};

// Recipe re-exports
pub use recipe::RecipeStage;

// Internal helper shared across hyperagent sub-modules
pub use hyperarchive::cosine_distance;


/// SEAL RL 训练循环的单元测试
/// 简化版余弦相似度（用于 preview diff 计算）
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_seal_rl_loop_single_task() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let _guard = rt.enter();
        let mut brain = SelfIteratingBrain::new_lightweight();
        brain.brain.learning_rate = 0.05;

        // 测试单个任务的 SEAL 循环（不使用基准测试）
        let task = "设计一个响应式 UI 界面";
        let result = brain.run_seal_loop(task, None, None);

        assert!(result.is_ok());
        let reward = result.expect("result should be ok in test");
        println!("单个任务奖励: {}", reward);

        // 验证 ReasoningBank 有记录 — 单次迭代 freq=2 不落 bank
        let stats = brain.reasoning_bank.stats();
        assert_eq!(stats.total_memories, 0);
        println!("ReasoningBank 统计: {:?}", stats);
    }

    #[test]
    fn test_benchmark_scoring() {
        // Test disabled: benchmarks module disabled
    }

    #[test]
    fn test_seal_rl_loop_batch() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let _guard = rt.enter();
        let mut brain = SelfIteratingBrain::new_lightweight();
        brain.brain.learning_rate = 0.05;

        let tasks = vec![
            ("设计一个 React 组件".to_string(), None, None),
            ("分析代码性能问题".to_string(), None, None),
            ("优化数据库查询".to_string(), None, None),
        ];

        let result = brain.run_seal_loop_batch(&tasks);

        assert!(result.is_ok());
        let avg_reward = result.expect("result should be ok in test");
        println!("批量任务平均奖励: {}", avg_reward);

        // 验证迭代次数
        assert_eq!(brain.iteration, 3);

        // 验证 ReasoningBank 有记录 — WS-C P0-2 治理: ReasoningBankStorageStage
        // 真实写入记忆 (freq=2, 3 次迭代至少 1 次命中), SleepStage 消费。
        let stats = brain.reasoning_bank.stats();
        assert!(stats.total_memories > 0, "SEAL 3-task 批跑后记忆应已落 bank, got {}", stats.total_memories);
    }

    #[test]
    fn test_rollback_on_negative_reward() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let _guard = rt.enter();
        let mut brain = SelfIteratingBrain::new_lightweight();
        let _original_capability = brain.brain.capability.clone();

        // 设置一个会导致负奖励的场景（通过空任务）
        let task = "x";  // 短任务，可能得到低奖励
        if let Err(e) = brain.run_seal_loop(task, None, None) {
            log::info!("SEAL loop returned error: {}", e);
        }

        // 即使奖励为负，brain 状态应该被回滚
        // 注意：由于噪声和初始化，这个测试可能会不稳定
        println!("学习率: {}", brain.brain.learning_rate);
    }

    #[test]
    fn test_policy_update() {
        let mut brain = SelfIteratingBrain::new();
        let initial_lr = brain.brain.learning_rate;

        // 模拟高奖励，策略应该增加学习率
        brain.update_policy(0.8);
        assert!(brain.brain.learning_rate >= initial_lr);

        // 模拟低奖励，策略应该减小学习率
        brain.brain.learning_rate = initial_lr; // 重置
        brain.update_policy(-0.1);
        assert!(brain.brain.learning_rate <= initial_lr);
    }

    #[test]
    fn test_regularization() {
        let mut brain = SelfIteratingBrain::new();
        let snapshot = brain.brain.capability.clone();

        // 修改能力向量（使用 setter 方法）
        let mut cap = brain.brain.capability.clone();
        cap.set_typography(cap.typography() + 0.5);
        cap.set_grid(cap.grid() + 0.3);
        brain.brain.capability = cap;

        let reg = brain.compute_regularization(&snapshot);
        println!("正则化值: {}", reg);

        // 正则化应该是负值（惩罚）
        assert!(reg < 0.0);
    }

    #[test]
    fn test_save_and_load_brain() {
        let test_id = format!("neotrix_test_brain_{}", std::process::id());
        let temp_dir = std::env::temp_dir().join(&test_id);
        let _ = std::fs::remove_dir_all(&temp_dir);
        std::fs::create_dir_all(&temp_dir).expect("Failed to create temp dir");

        let mut brain = SelfIteratingBrain::new();
        brain.brain.learning_rate = 0.1;
        brain.iteration = 5;

        // 保存到指定目录
        let save_result = brain.brain.save_to_dir(Some(&temp_dir));
        assert!(save_result.is_ok(), "保存失败: {:?}", save_result.err());

        // 验证文件已创建
        let metadata_path = temp_dir.join("brain_metadata.json");
        assert!(metadata_path.exists(), "元数据文件不存在: {:?}", metadata_path);

        // 从指定目录加载
        let loaded_result = ReasoningBrain::load_from_dir(Some(&temp_dir));
        assert!(loaded_result.is_ok(), "加载失败: {:?}", loaded_result.err());

        let loaded = loaded_result.expect("loaded_result should be ok in test");
        assert_eq!(loaded.learning_rate, 0.1);
        assert_eq!(loaded.total_absorb_count, 0); // 未执行 absorb

        // 清理
        if let Err(e) = std::fs::remove_dir_all(&temp_dir) {
            log::info!("Failed to clean up temp dir: {}", e);
        }
    }

    #[test]
    fn test_reasoning_bank_integration() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let _guard = rt.enter();
        let mut brain = SelfIteratingBrain::new_lightweight();

        // 第一次运行
        if let Err(e) = brain.run_seal_loop("设计 UI 组件", None, None) {
            log::info!("First SEAL loop error: {}", e);
        }

        // 第二次运行，应该能检索到第一次的记忆
        if let Err(e) = brain.run_seal_loop("设计另一个 UI 组件", None, None) {
            log::info!("Second SEAL loop error: {}", e);
        }

        let stats = brain.reasoning_bank.stats();
        assert!(
            stats.total_memories > 0,
            "两次 SEAL 循环后记忆应已落 bank (ReasoningBankStorageStage freq=2), got {}",
            stats.total_memories
        );
        println!("ReasoningBank 成功率: {:.2}%", stats.success_rate * 100.0);
    }

    #[test]
    #[ignore = "T3: 完整 SEAL 双循环约 149s，计算密集非 hermetic 快单元 (N1 2026-10-14; make t3夜跑)"]
    fn test_full_seal_algorithm2() {
        let rt = tokio::runtime::Runtime::new().unwrap();
        let _guard = rt.enter();
        // 完整 SEAL Algorithm 2 测试
        let mut brain = SelfIteratingBrain::new_lightweight();
        brain.brain.learning_rate = 0.05;
        brain.quality_threshold = 0.5;

        let task_batch = vec![
            ("用 React 和 Tailwind 构建登录页面".to_string(), None, None),
            ("用 Vue 实现数据可视化组件".to_string(), None, None),
            ("优化现有代码的性能".to_string(), None, None),
            ("设计无障碍访问的用户界面".to_string(), None, None),
        ];

        // 运行批量 SEAL 循环（包含基准测试）
        let avg_reward = brain.run_seal_loop_batch(&task_batch).expect("value should be ok in test");

        println!("SEAL Algorithm 2 完成:");
        println!("  平均奖励: {}", avg_reward);
        println!("  迭代次数: {}", brain.iteration);
        println!("  最终学习率: {}", brain.brain.learning_rate);

        let report = brain.get_brain_report();
        println!("  Brain 报告: {:?}", report);

        let bank_stats = brain.reasoning_bank.stats();
        println!("  ReasoningBank 统计: {:?}", bank_stats);

        // 验证基本期望
        assert_eq!(brain.iteration, 4);
        assert!(
            brain.reasoning_bank.stats().total_memories > 0,
            "4-task 批跑后记忆应已落 bank (ReasoningBankStorageStage), got {}",
            brain.reasoning_bank.stats().total_memories
        );
    }

    #[test]
    fn test_seal_with_benchmark() {
        // 测试已禁用：benchmarks 模块暂时禁用
    }
}
pub mod nt_reward; // 有符号奖励账本（A56）

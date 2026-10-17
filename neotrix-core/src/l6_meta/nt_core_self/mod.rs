pub mod archive;
pub mod attention_head;
pub mod behavior_fsm;
pub mod context_window;
pub mod cuda_agent;
pub mod dynamic_params;
pub mod emotion_state;
pub mod evolution_analysis;
pub mod hyperframes;
pub mod intrinsic_motivation;
pub mod metacognitive_evaluator;
pub mod nt_background_loop_manager;
pub mod nt_capability_constellation;
pub mod nt_decider;
pub mod nt_evolution_engine;
pub mod nt_evolution_feedback;
pub mod nt_human_approval;
pub mod nt_node_adapter;
pub mod nt_observer;
pub mod nt_orient;
pub mod nt_unified_evolution;
// ⚠️ `evolution_loop/`、`nt_evaluation_engine.rs`、`nt_evolution_scheduler.rs` 是
// 「跨节点统一进化系统」的**未接线**实现（2026-10-17 17:27 实测：接线后有 12 处编译错误，
// 缺 `EvolutionProposalPool::submit/update_execution_result` 等）。接线前保持 parked，
// 不要在未修复前声明为 `pub mod`。诊断清单见 docs/sessions/2026-10/handoff-evolution-loop-wiring-20261017.md。
pub mod pilot_steering;
pub mod reasoning_strategy;
pub mod seal;
pub mod self_audit;
pub mod self_model;
pub mod self_referential;
pub mod session_log_antipattern;
pub mod silicon_self;
pub mod skill_crystal;
pub mod system_identity;
pub mod thinking_trace;
pub mod trace_evaluation;
pub mod wiki_skill;

// Backward-compat: module-level re-export for files using `nt_core_self::affective_interface::XxxType`
pub mod affective_interface {
    pub use crate::l4_emotion::nt_feel::affective_interface::*;
}

pub use crate::l4_emotion::nt_feel::affective_interface::{
    au_to_emotion, AffectiveInterface, AffectiveReadout, EmpathyConfig, EmpathyStrategy, GuideMode,
    RelationshipConfig, RelationshipStage, RelationshipState, ResponseIntent, RhythmProfile,
    UserAffectConfig, UserAffectModel, UserAffectSnapshot, UserEmotion, VisualAffect,
    VisualAffectSource,
};
pub use archive::{AttentionSnapshot, SiliconArchive, SiliconSnapshot};
pub use attention_head::{AttentionDomain, AttentionHead, AttentionManager, AttentionProfile};
pub use behavior_fsm::{
    BehaviorFsmAnalyzer, FsmAnalysis, FsmBuilder, FsmModel, FsmState, FsmTransition, FailurePredictor,
    NextStepPredictor, TraceEntry, TraceResult,
};
pub use context_window::{CognitiveUnit, CognitiveUnitKind, ContextWindow};
pub use cuda_agent::{
    CudaAgentEnvironment, OptimizationConstraint, OptimizationResult, OptimizationStrategy,
    OptimizationTask, ConstraintType, PerformanceAnalyzer, RewardCalculator, StrategyManager,
    TaskStatus,
};
pub use emotion_state::{
    EmotionConfig, EmotionDimension, EmotionEngine, EmotionLabel, EmotionObservation, EmotionReport,
    EmotionState,
};
pub use evolution_analysis::{
    analyze_kb_health, print_report, record_meta_cognition_defect, store_report_to_kb, KbDefect,
    KbHealthReport,
};
pub use crate::l3_embodiment::nt_shield::nt_shield_approval::human_approval::{
    ApprovalDecision, ApprovalManager, ApprovalPolicy, ApprovalRequestBuilder,
};
pub use hyperframes::{
    OutputFormat, ProjectStatus, RenderConfig, RenderEngine, RenderQuality, RenderResult,
    RenderStatus, TemplateCategory, TemplateSystem, VideoCodec, VideoProject, VideoScene,
    VideoTemplate,
};
pub use intrinsic_motivation::{IntrinsicMotivation, MotivationState};
pub use metacognitive_evaluator::{
    CognitiveEvaluator, CognitiveFlag, CognitiveHealthReport, FlagCategory, FlagSeverity,
    RepairSuggestion, RepairTarget,
};
pub use pilot_steering::{
    FailurePattern, PilotSnapshot, PilotSupervisor, PilotSystem, PilotWorker, SharedMemory,
    SupervisorConfig, SupervisorDecision, TracePoint, WorkerState,
};
pub use reasoning_strategy::{ReasoningStrategy, ReasoningStrategyRegistry, StrategyKind};
pub use self_model::{SelfModel, SelfState};
pub use self_referential::{PlanRecord, SelfReferentialMonitor, ThresholdAdjustment};
pub use session_log_antipattern::{Antipattern, AntipatternMatch, ContextHealth, SessionLogScanner};
pub use silicon_self::{SiliconSelfModel, SiliconSelfState};
pub use skill_crystal::{CrystalRegistry, SkillCrystal};
pub use system_identity::{CognitiveCapability, SystemIdentity, ValueConstraint};
pub use thinking_trace::{ReflectionGrade, ThinkingStep, ThinkingTrace};
pub use trace_evaluation::{
    AgentTrace, BenchmarkCase, BenchmarkResult, BenchmarkRunner, EvaluationDimension, EvaluationGrade,
    EvaluationReport, EvaluationResult, TraceEvaluator, TraceStep,
};
pub use wiki_skill::{
    AccumulatedKnowledge, CoEvolutionEvent, CoEvolutionRecord, ExecutableSkill, KnowledgeSkillLink,
    LinkType, RawExperience, SkillOutput, SkillParameter, WikiSkillConfig, WikiSkillKB,
};
pub use nt_background_loop_manager::{
    BackgroundLoop, BackgroundLoopManager, LoopConfig, LoopStatus, LoopType, LoopStats,
    ResourceUsage,
};
pub use nt_capability_constellation::{
    Constellation, ConstellationState, Demotion, EvolutionPlan, ModuleInfo, ModuleMaturity,
    Promotion, SelfEvolver,
};
pub use nt_decider::{DecideResult, Decider};
// `EvaluationResult` 不在扁平重导出里：与 `trace_evaluation::EvaluationResult`（上方 92 行）
// 同名冲突；两个类型都可经各自模块路径访问（`nt_core_self::nt_evolution_engine::EvaluationResult`）。
pub use nt_evolution_engine::{EvaluationAction, EvaluationEngine};
pub use nt_evolution_feedback::{apply_execution_result, ExecutionFeedback, FeedbackLoop, FeedbackSummary};
pub use nt_human_approval::{
    ApprovalConfig, ApprovalRequest, ApprovalResult, ApprovalStats, ApprovalStatus,
    HumanApprovalWorkflow, OperationType, RiskLevel,
};
pub use nt_node_adapter::{
    CoreNodeAdapter, ExternalAbsorptionAdapter, EvolutionNodeAdapter, FrontendNodeAdapter,
    McpNodeAdapter, NeobotNodeAdapter, failed_result, success_result,
};
pub use nt_observer::{Observer, OrientResult};
pub use nt_orient::Orienter;
pub use nt_unified_evolution::{
    compute_score, now_ts, proposal_id, EvolutionProposalPool, ProposalSource, ProposalStatus,
    ProposalType, ScoreBreakdown, ScoreWeights, UnifiedEvolutionProposal,
};

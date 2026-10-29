#![recursion_limit = "256"]
#![forbid(unsafe_code)]
#![deny(unsafe_op_in_unsafe_fn)]
#![allow(unexpected_cfgs)]
#![deny(warnings)]
#![deny(dead_code)]
// r32-f1 差异表例外（根 Cargo.toml 同日注释）：本 crate deny(warnings)，
// 三条新规则的存量（doc_markdown ~120 + needless_pass_by_value / redundant_closure
// ~18）收敛前显式放行；每收敛一类摘一行 allow（届时 cargo clippy 即成回归证据）。
#![allow(clippy::doc_markdown)]
#![allow(clippy::needless_pass_by_value)]
#![allow(clippy::redundant_closure_for_method_calls)]

pub mod core;
pub mod nt_cost_policy;
pub mod knowledge_access;
pub mod l1_error;
pub mod llm_types;
pub mod nt_error;
pub mod nt_registry;
pub mod nt_skill_frontmatter;
pub mod nt_text_util;
pub mod search_backend;
pub mod write_guard_types;
pub mod evolution;
pub use core::self_measure;
pub use nt_cost_policy::CostPolicy;
pub use core::self_model;

// Re-export sub-modules so external code can use neotrix_types::nt_core_bank::X etc.
pub use core::nt_core_bank as memory;
pub use core::nt_core_knowledge;
pub use core::nt_core_edit;
pub use core::nt_core_event as event;
pub use core::context;
pub use core::nt_core_gwt as consciousness;
pub use core::nt_core_hcube as hypercube;
// 2026-09-30: nt_core_meta 冻结镜像已删，`metacognition` 别名随之移除（外部消费者 0）
pub use core::fs_util;
pub use core::nt_core_cap as capability;
pub use core::nt_core_e8 as e8;
pub use core::nt_core_hex as e8_reasoning;
pub use core::nt_core_observer as e8_observer;
pub use core::nt_core_graph as hypergraph;
pub use core::nt_core_accessor as accessor;
pub use core::nt_core_absorb as absorb;
pub use core::nt_core_self_org as self_org;
pub use core::nt_core_traits as traits;

pub use core::nt_core_self_org::{AgentMetadata, AgentStatus, DeadEndRecord, DeadEndRegistry, Heartbeat, SharedState, SelfOrgProtocol};

pub use core::{
    AbsorbValidator, Accessor, AccessionReport, SourceType, UrlAccessor,
    CapabilityVector,
    SelfEdit, MicroEdit, ToolCall,
    KnowledgeSource, KnowledgeProvider, TaskType, RewardSource, SourceAccessTracker, SourceAccessRecord,
    ReasoningBank, ReasoningMemory, TemporalContext, MemoryTier, MemoryLifecycle, ReasoningBankStats,
    SelfIteration,
    MemoryProvider, RichMemoryProvider, AgentExecutor, ToolProvider, ToolDef, ToolOutput, SessionProvider, BrainProvider, EngineProvider, SealResult,
    HyperGraph, HyperNode, HyperEdge, HyperNodeType, EdgeRelation,
    SessionStore, SessionRecord, SessionMessage, TruncationStrategy, HookRegistry, LifecycleEvent,
    ConsciousnessState, ConsciousnessLoop, RecurrentCell, CellDecision, LoopExit, TickMetrics, PanoramaCell,
    PanoramicInventory, ModuleEntry, CodeLocation, SymbolKind,
    ResonanceMatrix, ResonanceReport, MODULE_COUNT,
    resonate_and_select, resonate_cycle, default_specialist_states,
    RESONANCE_THRESHOLD,
    ReasoningHexagram, MetaState, FullReasoningState, ModeFit, ReasoningPath,
    ReasoningApproach, ProblemDomain,
    all_reasoning_states, optimal_starting_mode, rank_modes_for_task, strategy_matrix,
    evolve_strategy_entry,
    MODE_NAMES, MODE_DESCRIPTIONS, MODE_TASKS,
    E8HexagramHomology, Hexagram, FermionState, E8Weight,
    verify_e8_dimension, verify_three_generations, verify_total_fermions,
    verify_all_identities, verify_dayan_identity, verify_lo_shu, verify_he_tu_sum,
    shao_yong_sequence, king_wen_sequence, hexagram_matrix,
    e8_root_system, fermion_states_for_generation, all_sm_fermions,
    hadamard_matrix, hexagram_hadamard,
    E8_DIM, E8_RANK, E8_ROOTS, HEXAGRAM_COUNT, LINES_PER_HEXAGRAM, TOTAL_LINES,
    FERMION_GENERATIONS, FERMIONS_PER_GENERATION, TOTAL_SM_FERMIONS, REMAINING_E8_GENERATORS,
    TRIGRAM_COUNT, DAYAN_NUMBER, OBSERVABLE_DOF, OBSERVER_DOF, LO_SHU_CONSTANT, HE_TU_SUM,
    TRIGRAM_NAMES, WEN_SEQUENCE,
    OneObserver, ObserverReport, TrajectoryPattern, StepQuality,
    WalshMemoryIndex,
    // 2026-09-30: nt_core_self 冻结镜像的类型随镜像一并移除（真身在 neotrix-core l6_meta）
    // 2026-09-30: nt_core_meta 冻结镜像整簇的类型随之移除（真身在 neotrix-core l6_meta/nt_meta）。
    // 其中 RiskLevel 与 core l3_embodiment/nt_shield_approval 的 RiskLevel **同名不同源**
    //   （两边各自 pub enum 定义）—— core 用的是 shield 那个，删此处不影响 core。
};
pub use core::shared_types as shared;

// Re-export unified error type
pub use nt_error::{NtError, NtResult, NeoTrixResult};

// Re-export unified evolution types
pub use evolution::{
    compute_score, ExecutionResult, ExecutionResultStatus, ExecutionPlan,
    ProposalSource, ProposalStatus, ProposalType, ScoreBreakdown, ScoreWeights,
    UnifiedEvolutionProposal, proposal_id, now_ts,
};

// Re-export unified consciousness types
pub use core::nt_core_gwt::unified_consciousness::{
    ConsciousnessPhase, ConsciousnessObserverState, ConsciousnessSnapshot,
    EmotionalState, VadEmotionalState, BranchState, Alert,
    CapabilityConsciousnessState, LayerDescriptor,
    LegacyConsciousnessPhase, CrystalConsciousnessState, EvolutionPhase,
};

// 2026-09-30: unified_self_model 随 nt_core_meta 整簇移除（外部消费者 0）

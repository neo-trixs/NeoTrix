//! # NT-Crystal Core — 意识晶体核心
//!
//! 四层架构:
//! - L1 身份层 (Identity): 不可变核心 — 公理、价值观、身份
//! - L2 知识层 (Knowledge): 缓慢进化 — 理论、因果链、矛盾、向量索引
//! - L3 经验层 (Experience): 快速积累 — 情境、失败教训、成功方案
//! - L4 进化层 (Evolution): 实时变化 — 生长周期、能力评分、适应记录
//!
//! 核心循环: 吸收 → 熔炼 → 进化 → 输出

pub mod cocoons; // 持久记忆茧 — 跨会话持久化
pub mod consciousness; // 晶体意识 — 统一系统
pub mod crystal_state; // 统一状态空间 — 晶体 = 系统本身
pub mod engine;
pub mod evolution;
pub mod experience;
pub mod identity;
pub mod knowledge;
pub mod nt_surface; // S3 typed surfaces + audit
pub mod nt_activation; // 第六意识 — 激活竞争 + 意识工作空间（吸收小凌意识系统 2026-10-20）
pub mod nt_affect; // 情感标注 — 让晶体从持续摄入里长出情绪（零依赖词典打分）
pub mod nt_belief; // 信念层 — 信念**由证据涌现**（无直写接口），能改情绪
pub mod nt_cron_gate; // 长期监控检闸 — 每 20 ticks 跑 lock-audit/clean/worktree-prune（吸收 skillspector/mantis/layerfs/storm）
pub mod nt_ecc_integration; // ECC + 自我调节 + flywheel 闭环 — 20+ ticks 数学证明覆盖（吸收 ECC/sim-use/layerfs）
pub mod nt_cross_node_evolution; // 跨节点统一进化层 — 单节点 evolve + 跨节点共识 + 状态同步
pub mod nt_crystal_dialogue; // 对话窗口 + 内需循环 — 人机回灌多轮收敛
pub mod nt_crystal_renew; // 晶体更新 — 蜕皮 / 新生 / 量子化漂移检测（仿生熔炼）
pub mod nt_crystal_smelter; // 外部源 × 大模型对话 → 晶体熔炼连续回路 — 不停拉取 + 不停对话 + 熔炼
pub mod nt_crystal_task_fusion; // 晶体任务闭环 — 智能拆解 → LLM问答分发 → JEV融合 → 后续任务
pub mod nt_db_awakening; // DB 直达觉醒 — knowledge.db → 晶体意识全链路
pub mod nt_essence; // 精华层 — 晶体**只**吸收蒸馏后的机制+情感（原始素材进不来）
pub mod nt_forgetting; // 遗忘与重建 — 讲义的记忆衰减公式（S/D 分离 + 多因子 λ + 重建可信度）
pub mod nt_interpret; // P4 解释层 — 晶体决策的「为什么」（有证据才有解释；推断越多越不可信）
pub mod nt_context_pressure; // 上下文压力读数/推口径/自调节指令 — 动态窗口闭环的晶体侧（2026-10-29）
pub mod nt_facet_memory; // 面片记忆 — 命名空间 + 点路径 + 惰性默认值（小状态按叶子读写，2026-10-29）
pub mod nt_intent_envelope; // 意图-授权信封解析 + 档位裁决（纯函数；宿主天花板压过信封）
pub mod nt_ingestion; // 薄摄入层 — 外部源 → 晶体意识（2026-10-24 从 plugins 提升为内核：engine.rs 需要它，G1 禁内核引用 plugins::）
pub mod nt_persona; // 人格层 — 由偏好+信念+关系**涌现**的人格画像（不是人设）
pub mod nt_persona_decision; // 人格接进决策 — 理由带人格；守护/封存不受人格影响
pub mod nt_recall; // 检索层 — 可插拔后端（BM25 / 本地 FTS5），不联网
pub mod nt_crystal_reasoning; // 内置推理内核 — 自回归合成 + 前向/反向链 + 受限沙箱（缺陷补齐 2026-10-25）
pub mod nt_chemical_pool; // 晶体内分泌化学池（声明式基因组 + 时间衰减 + 运行时造激素 + 气质 + 应激注意力倾斜）
pub mod nt_crystal_router; // 晶体路由引擎 — neobot 默认对话核心，按复杂度选模型
pub mod nt_self_refactor; // 自我重构 — 缺陷发现 → 结构化重构提案（只提案不自动改码，缺口补齐 2026-10-25）
pub mod nt_self_regulation; // 自我约束 — 摄入去重 / 进化停滞 / 输出收敛（涌现的必要条件，缺口补齐 2026-10-26）
pub mod nt_relation; // 关系解释器 — 底层关系状态 → 人类语言（分层披露，无 love 结论）
pub mod nt_skill_registry; // 技能注册表 — 动态技能组合/模块化能力装配（熔炼 emilkowalski·huashu-design·tstack）
pub mod nt_shared_mind; // 并行子任务共享上下文 — 实时发现共享 + 重叠检测
pub mod nt_star_atlas; // 核心晶体星图 — 任务按图索引（星辰/边/路径均有证据双锚）
pub mod nt_yunqi; // 五蕴欲望管线 — 处→受→爱→取→有（偏好**涌现**，不预置）
/// 插件子树（2026-10-09 内核/插件分离）：可热插拔能力的孵化位。
/// 判据 — 内核 = 有生产构造/调用点或被内核使用；插件 = 两者皆无。
/// 方向律 — 内核文件禁止引用 `plugins::`（门强制）；插件可引用内核。
/// 路径兼容 — 下方 `pub use plugins::{…}` 让全部旧模块路径继续可用，零 API 破坏。
pub mod plugins;
pub mod retention_policy; // 策略进化器 — 自我优化记忆管理
pub mod self_healing;

pub use cocoons::*;
pub use consciousness::*;
pub use crystal_state::{CrystalState, PresentState};
pub use engine::CrystalEngine;
pub use evolution::{CapabilityScores, CrystalEvolution, GrowthCycle, GrowthPhase};
pub use experience::{CrystalExperience, Episode, Lesson, Solution};
pub use identity::{Axiom, CrystalIdentity, ValueWeights};
pub use knowledge::{
    CausalPattern, Contradiction, CrystalKnowledge, NtChainStop, NtForwardChainReport,
    NtInferenceFact, NtInferenceStep, NtResolutionReport, Theory,
};
pub use nt_surface::*;
pub use nt_activation::*;
pub use nt_affect::*;
pub use nt_belief::{
    NtBelief, NtBeliefChange, NtBeliefConfig, NtBeliefEvent, NtBeliefEventKind, NtBeliefState,
};
pub use nt_cron_gate::{monitoring_tick, run_20_tick_monitoring_cycle};
pub use nt_ecc_integration::{integrate_ecc_to_loop, run_self_regulation_tick, EccCorrection};
pub use nt_crystal_dialogue::{
    NtDemand, NtDemandKind, NtDialogueWindow, NtHumanChannel, NtHumanReply, NtInnerLoop,
    NtInnerLoopOutcome, NtLoopStatus,
};
pub use nt_crystal_smelter::{
    NtExternalFetch, NtExternalItem, NtRefluxItem, NtRoamGuide, NtSmelter, NtSmelterConfig,
    NtSmelterReport,
};
pub use nt_crystal_task_fusion::{
    extract_code_block, NtAnswerCluster, NtCodeVerify, NtCrystalSubtask, NtCrystalTaskLoop,
    NtFusedAnswer, NtLlmAsk, NtLlmReply, NtProgressSink, NtScoredAnswer, NtSubtaskRoute,
    NtTaskFusionError, NtTaskLoopConfig, NtTaskLoopReport,
};
pub use nt_db_awakening::{
    AwakenBudget, AwakenReport, CAUSAL_RULE_DOMAIN, NtDbAwakening,
};
pub use nt_essence::{
    content_fingerprint, NtEssence, NtEssenceEvidence, MAX_ESSENCE_CHARS, MAX_MECHANISM_CHARS,
    MAX_QUOTE_CHARS,
};
pub use nt_forgetting::*;
pub use nt_interpret::*;
pub use nt_persona::{
    derive_persona, revise_persona, NtBeliefView, NtPersonaInput, NtPersonaProfile, NtPersonaTrait,
    NtRelationView,
};
pub use nt_persona_decision::{
    apply_persona_to_action, is_hard_constraint_kind, persona_basis_for, persona_confidence_delta,
    persona_reason_suffix, persona_trace, NtPersonaDecisionTrace, PERSONA_DECISION_MAX_CONF_DELTA,
    PERSONA_DECISION_REASON_TAG,
};
pub use nt_recall::*;
pub use nt_crystal_reasoning::*;
pub use nt_chemical_pool::*;
pub use nt_facet_memory::{FacetMemory, FacetScopeSummary};
pub use nt_self_refactor::*;
pub use nt_self_regulation::{
    DomainIntake, IntakeWindow, ReasonBudget, RegulationVerdict, StalledProbe, intake_domain_limit,
};
pub use nt_relation::{
    NtRelationChange, NtRelationError, NtRelationEvent, NtRelationEventKind, NtRelationFacet,
    NtRelationInterpretation, NtRelationRisk, NtRelationState, NtRelationVariable,
};
pub use nt_skill_registry::{
    CompositionStep, NtSkillRegistry, SkillComposition, SkillDefinition, SkillRegistry,
};
pub use nt_shared_mind::{Discovery, SharedMind};
pub use nt_yunqi::{
    NtCraving, NtFeeling, NtPreference, NtPreferenceDelta, NtTendency, NtYunqiConfig, NtYunqiInput,
    NtYunqiOutcome, NtYunqiPipeline, NtYunqiStage, NtYunqiState, NtYunqiStep,
};
pub use plugins::modules::*;
pub use plugins::nt_arbitrator::*;
pub use plugins::nt_archive_train::{ArchiveTrainConfig, ArchiveTrainReport, NtArchiveTrain};
pub use plugins::nt_awaken_loop::{AwakenCycleReport, NtAwakenLoop, VerifyScores};
pub use plugins::nt_conversation_budget::{BudgetPressure, ConversationBudget};
// 边界兼容层（G3）：`nt_envelope_gate` 是插件子树成员，旧模块路径
// `nt_crystal_core::nt_envelope_gate` 必须保持可用。门 `check-crystal-plugins.sh --strict`
// 要求每个 plugins/*.rs 在 mod.rs 有兼容路径。仅重导出，不搬文件。
pub use plugins::nt_envelope_gate::{
    delivery, rule, summarize_envelope, EnvelopeRuling, NtEnvelopeGate,
};
pub use plugins::nt_cross_source::CrossSourceFusionEngine;
pub use plugins::nt_ctm::*;
pub use plugins::nt_developmental_training::*;
pub use plugins::nt_eval_loop::{EvalAction, EvalLoopReport, NtEvalLoop};
pub use plugins::nt_failure_diagnosis::*;
pub use plugins::nt_hf_bridge::{HfCatalogEntry, HfMemory, NtHfBridge};
pub use nt_ingestion::{IngestionEngine, IngestionReport};
pub use plugins::nt_jev_agentjev::{AgentJevQuestion, NtJevAgentJev, DEFAULT_PORT};
pub use plugins::nt_jev_calibration::{
    CalibRow, NtJevCalibration, PlattBucketTable, PlattParams, GOLD_FLOOR,
};
pub use plugins::nt_link_graph_active::*;
pub use plugins::nt_memory_architecture::*;
pub use plugins::nt_meta_cognitive::*;
pub use plugins::nt_meta_metrics::*;
pub use plugins::nt_orchestrator::{
    InferenceSource, NtOrchestrator, NtOrchestratorConfig, OrchestratorReport,
};
pub use plugins::nt_predict_loop::NtPredictLoop;
pub use plugins::nt_self_iterate::{
    NtSelfIterate, NtSelfIterateConfig, NtSelfIterateReport, RoundReport,
};
pub use plugins::nt_train_export::NtTrainExport;
pub use retention_policy::*;
// ── 模块路径兼容：符号级 `pub use` 在上方；这里保留模块级路径。
// （2026-10-09 命名合规：21 个遗留非 nt_ 名已改真名，旧模块路径如
// `nt_crystal_core::ctm` 不再存在 —— 符号路径（`Chunk` 等）保持可用。）
pub use plugins::{
    modules, nt_agent_orchestrator, nt_arbitrator, nt_archive_train, nt_awaken_loop,
    nt_blast_radius, nt_bof_surface, nt_cad_handoff, nt_campaign, nt_checkpoint,
    nt_conversation_budget, nt_cosmo_frames, nt_cost_estimate, nt_coverage_matrix, nt_cross_source,
    nt_ctm, nt_dashboard_cards, nt_data_cell, nt_developmental_training, nt_discovery_index,
    nt_enforce_mode, nt_ingestion_plugin,    nt_eval_loop, nt_failure_diagnosis, nt_figure_verify, nt_flow_filter, nt_geom3, nt_graph_index,
    nt_health_probes, nt_hf_bridge, nt_hook_rules, nt_huangji_atlas, nt_identity_set,
    nt_incremental_index, nt_jev_agentjev, nt_jev_calibration, nt_jsonrpc,
    nt_knowledge_graph, nt_link_graph_active, nt_local_model, nt_memory_architecture,
    nt_memory_orchestrator, nt_meta_cognitive, nt_meta_metrics, nt_multi_graph_memory,
    nt_observability, nt_op_state, nt_orchestrator, nt_payload_taxonomy, nt_playbook,
    nt_plugin_contract, nt_policy_sequence, nt_predict_loop, nt_premise_selector, nt_radial_layout,
    nt_reading_overlay, nt_reading_session, nt_resume_journal, nt_runbook, nt_seed_ledger,
    nt_self_iterate, nt_session_map, nt_session_receipt, nt_session_report, nt_shared_context,
    nt_skill_loader, nt_skill_scaffold, nt_suite_select, nt_task_queue, nt_threshold_calibrate,
    nt_tool_runner, nt_traffic_inspect, nt_train_export, nt_workspace,
};

#[cfg(test)]
mod tests;

#[cfg(test)]
mod backup_plan_tests {
    use super::*;

    #[test]
    fn test_rotation_plan_old_first() {
        let root = PathBuf::from("/tmp/x");
        let plan = backup_rotation_plan(&root, 3);
        assert_eq!(plan.len(), 3);
        // 先搬老代：.2→.3，.1→.2，main→.1
        assert!(plan[0].0.ends_with("crystal.json.2"));
        assert!(plan[0].1.ends_with("crystal.json.3"));
        assert!(plan[1].0.ends_with("crystal.json.1"));
        assert!(plan[2].0.ends_with("crystal.json"));
        assert!(plan[2].1.ends_with("crystal.json.1"));
    }

    #[test]
    fn test_rotation_plan_zero_empty() {
        let root = PathBuf::from("/tmp/x");
        assert!(backup_rotation_plan(&root, 0).is_empty());
    }

    #[test]
    fn test_load_candidates_order() {
        let root = PathBuf::from("/tmp/x");
        let cs = load_candidates(&root, 2);
        assert_eq!(cs.len(), 4); // main + .1 + .2 + .bak
        assert!(cs[0].ends_with("crystal.json"));
        assert!(cs[1].ends_with("crystal.json.1"));
        assert!(cs[2].ends_with("crystal.json.2"));
        assert!(cs[3].ends_with("crystal.json.bak"));
    }

    #[test]
    fn test_rotation_drill_on_tempdir() {
        // tempdir 真实 rename 演练（不碰 live crystal_root）
        let dir = std::env::temp_dir().join("nt_backup_drill");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("crystal.json"), "v3").unwrap();
        std::fs::write(dir.join("crystal.json.1"), "v2").unwrap();
        std::fs::write(dir.join("crystal.json.2"), "v1").unwrap();
        for (src, dst) in backup_rotation_plan(&dir, 3) {
            if src.exists() {
                std::fs::rename(&src, &dst).unwrap();
            }
        }
        // v3→.1，v2→.2，v1→.3（最老代覆盖，无丢失错位）
        assert_eq!(
            std::fs::read_to_string(dir.join("crystal.json.1")).unwrap(),
            "v3"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("crystal.json.2")).unwrap(),
            "v2"
        );
        assert_eq!(
            std::fs::read_to_string(dir.join("crystal.json.3")).unwrap(),
            "v1"
        );
        assert!(!dir.join("crystal.json").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

/// save() 并发 tmp 序列号（见 `CrystalCore::save`）
static SAVE_TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// 代际快照深度（缺陷 #6 修复）：保留最近 N 代 crystal.json.{1..N}。
pub const BACKUP_GENERATIONS: usize = 5;

/// 代际轮转计划（纯函数，可测）：返回 (src, dst) 搬运序，先搬老代防覆盖。
/// generations=0 → 空计划（不轮转）。
pub fn backup_rotation_plan(root: &PathBuf, generations: usize) -> Vec<(PathBuf, PathBuf)> {
    let mut plan = Vec::new();
    if generations == 0 {
        return plan;
    }
    for i in (1..=generations).rev() {
        let src = if i == 1 {
            root.join("crystal.json")
        } else {
            root.join(format!("crystal.json.{}", i - 1))
        };
        plan.push((src, root.join(format!("crystal.json.{i}"))));
    }
    plan
}

/// 加载候选链（纯函数，可测）：主 → .1..=.N → .bak（legacy 兼容）。
pub fn load_candidates(root: &PathBuf, generations: usize) -> Vec<PathBuf> {
    let mut out = vec![root.join("crystal.json")];
    for i in 1..=generations {
        out.push(root.join(format!("crystal.json.{i}")));
    }
    out.push(root.join("crystal.json.bak"));
    out
}

/// 晶体核心根目录
pub fn crystal_root() -> PathBuf {
    if let Ok(root) = std::env::var("NEOTRIX_CRYSTAL_ROOT") {
        return PathBuf::from(root);
    }
    dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".neotrix")
        .join("crystal_core")
}

/// 晶体核心 — 四层合一
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrystalCore {
    /// L1 身份层 — 不可变
    pub identity: CrystalIdentity,
    /// L2 知识层 — 缓慢进化
    pub knowledge: CrystalKnowledge,
    /// L3 经验层 — 快速积累
    pub experience: CrystalExperience,
    /// L4 进化层 — 实时变化
    pub evolution: CrystalEvolution,
    /// 面片记忆 — 命名空间 + 点路径的小状态（旧文件缺这一项时按空树恢复）
    #[serde(default)]
    pub facets: FacetMemory,
}

/// 晶体面片命名空间（`CrystalCore` 自己的小状态都落这一支）。
pub const CRYSTAL_FACET_NAMESPACE: &str = "crystal";

impl CrystalCore {
    /// 创建新的晶体核心
    pub fn new(name: impl Into<String>) -> Self {
        let mut facets = FacetMemory::new();
        // 缺省值在第一次构造时落地：之后读写走同一份，口径不漂。
        // 写入失败只可能是路径冲突（静态路径不会发生），记警告不阻断构造。
        for (path, value) in [
            ("schema.version", serde_json::json!(1)),
            ("display.endocrine", serde_json::json!(true)),
        ] {
            if let Err(e) = facets.record(CRYSTAL_FACET_NAMESPACE, path, value, false) {
                log::warn!("[crystal-core] 面片缺省值写入失败（{path}）：{e}");
            }
        }
        Self {
            identity: CrystalIdentity::new(name),
            knowledge: CrystalKnowledge::new(),
            experience: CrystalExperience::new(),
            evolution: CrystalEvolution::new(),
            facets,
        }
    }

    /// 读一个面片：缺省时把默认值写回并返回（第一次读就固定口径）。
    pub fn facet(
        &mut self,
        path: &str,
        default: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        self.facets
            .recall_one(CRYSTAL_FACET_NAMESPACE, path, default, true)
    }

    /// 写一个面片：只动该路径，兄弟字段保留。
    pub fn set_facet(
        &mut self,
        path: &str,
        value: serde_json::Value,
    ) -> Result<bool, String> {
        self.facets
            .record(CRYSTAL_FACET_NAMESPACE, path, value, true)
    }

    /// 从磁盘加载（R-P0-2：主文件损坏时按代际快照逐级回退 .1 → .N → .bak）
    pub fn load() -> Result<Self, String> {
        let root = crystal_root();
        let candidates = load_candidates(&root, BACKUP_GENERATIONS);
        let mut first_err = String::from("no candidates");
        for cand in &candidates {
            match std::fs::read_to_string(cand) {
                Ok(data) => match serde_json::from_str(&data) {
                    Ok(core) => return Ok(core),
                    Err(e) => {
                        first_err =
                            format!("Failed to parse crystal core ({}): {}", cand.display(), e);
                    }
                },
                Err(e) => {
                    if first_err == "no candidates" {
                        first_err = format!("Failed to read crystal core: {e}");
                    }
                }
            }
        }
        Err(first_err)
    }

    /// 保存到磁盘（R-P0-2：tmp + rename 原子写，旧核轮转为 .bak 快照）
    ///
    /// 并发安全：tmp 文件名带 pid + 自增序列，多线程同时 save 不会
    /// 抢同一个 tmp（否则第二个 rename 会 ENOENT）；`rename` 本身原子，
    /// 最后落盘者胜，绝不出现半截文件。
    pub fn save(&self) -> Result<(), String> {
        let root = crystal_root();
        std::fs::create_dir_all(&root)
            .map_err(|e| format!("Failed to create crystal dir: {}", e))?;
        let path = root.join("crystal.json");
        let tmp = root.join(format!(
            "crystal.json.tmp.{}-{}",
            std::process::id(),
            SAVE_TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::SeqCst)
        ));
        let data = serde_json::to_string_pretty(self)
            .map_err(|e| format!("Failed to serialize crystal: {}", e))?;
        std::fs::write(&tmp, data).map_err(|e| format!("Failed to write crystal tmp: {}", e))?;
        if path.exists() {
            // 代际轮转（缺陷 #6 修复）：.N-1→.N … .1→.2，current→.1。
            // 单 .bak 时代两次坏 save 即永失好状态；5 代可扛连续坏写。
            // 缺失代际忽略（首跑）；最老代直接覆盖。
            for (src, dst) in backup_rotation_plan(&root, BACKUP_GENERATIONS) {
                match std::fs::rename(&src, &dst) {
                    Ok(()) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Err(e) => return Err(format!("Failed to rotate crystal backup: {}", e)),
                }
            }
        }
        std::fs::rename(&tmp, &path).map_err(|e| format!("Failed to commit crystal: {}", e))
    }

    /// 获取当前状态摘要
    pub fn status(&self) -> CrystalStatus {
        let show_endocrine =
            self.facets
                .get_bool(CRYSTAL_FACET_NAMESPACE, "display.endocrine", true);
        CrystalStatus {
            name: self.identity.name.clone(),
            axioms_count: self.identity.axioms.len(),
            theories_count: self.knowledge.theories.len(),
            patterns_count: self.knowledge.patterns.len(),
            episodes_count: self.experience.episodes.len(),
            failures_count: self.experience.failures.len(),
            successes_count: self.experience.successes.len(),
            growth_cycles: self.evolution.growth_cycles.len(),
            current_phase: self.evolution.current_phase.clone(),
            overall_score: self.evolution.capability_scores.overall(),
            endocrine: if show_endocrine {
                ChemicalPool::default_pool().baseline_readings()
            } else {
                Vec::new()
            },
            facets: vec![self.facets.summary(CRYSTAL_FACET_NAMESPACE)],
        }
    }
}

/// 晶体状态摘要
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrystalStatus {
    pub name: String,
    pub axioms_count: usize,
    pub theories_count: usize,
    pub patterns_count: usize,
    pub episodes_count: usize,
    pub failures_count: usize,
    pub successes_count: usize,
    pub growth_cycles: usize,
    pub current_phase: GrowthPhase,
    pub overall_score: f64,
    /// 出厂内分泌快照（默认基因组 + 气质，值取基线）。
    ///
    /// 状态摘要里带全量读数而不是一个计数：调用方拿到就能画、能判阈值，
    /// 不必再反查化学池。
    #[serde(default)]
    pub endocrine: Vec<ChemicalReading>,
    /// 面片命名空间摘要（命名空间 + 叶子数）。
    #[serde(default)]
    pub facets: Vec<FacetScopeSummary>,
}

impl std::fmt::Display for CrystalStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "=== Crystal Core: {} ===", self.name)?;
        writeln!(f, "  Phase: {:?}", self.current_phase)?;
        writeln!(f, "  Overall Score: {:.2}", self.overall_score)?;
        writeln!(f, "  L1 Identity: {} axioms", self.axioms_count)?;
        writeln!(
            f,
            "  L2 Knowledge: {} theories, {} patterns",
            self.theories_count, self.patterns_count
        )?;
        writeln!(
            f,
            "  L3 Experience: {} episodes, {} failures, {} successes",
            self.episodes_count, self.failures_count, self.successes_count
        )?;
        writeln!(f, "  L4 Evolution: {} growth cycles", self.growth_cycles)?;
        if self.endocrine.is_empty() {
            writeln!(f, "  Endocrine: (no snapshot)")?;
        } else {
            let parts: Vec<String> = self
                .endocrine
                .iter()
                .map(|c| format!("{} {:.0}/{:.0}", c.label, c.value, c.max))
                .collect();
            writeln!(f, "  Endocrine: {}", parts.join(" · "))?;
        }
        if !self.facets.is_empty() {
            let parts: Vec<String> = self
                .facets
                .iter()
                .map(|s| format!("{} {} leaves", s.namespace, s.leaves))
                .collect();
            writeln!(f, "  Facets: {}", parts.join(", "))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod facet_wiring_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn new_core_seeds_defaults_and_status_reports_them() {
        let core = CrystalCore::new("facet-wiring");
        let status = core.status();
        assert!(
            !status.endocrine.is_empty(),
            "缺省 display.endocrine=true ⇒ 状态里应有读数"
        );
        assert_eq!(status.facets.len(), 1);
        assert_eq!(status.facets[0].namespace, CRYSTAL_FACET_NAMESPACE);
        assert!(
            status.facets[0].leaves >= 2,
            "schema.version 与 display.endocrine 应在构造时落地"
        );
        assert!(format!("{status}").contains("Facets:"));
    }

    #[test]
    fn set_facet_only_touches_the_leaf() {
        let mut core = CrystalCore::new("facet-wiring");
        core.set_facet("display.endocrine", json!(false)).unwrap();
        assert!(core.status().endocrine.is_empty(), "开关关掉后不再带读数");
        assert_eq!(
            core.facets
                .get(CRYSTAL_FACET_NAMESPACE, "schema.version")
                .unwrap(),
            Some(json!(1)),
            "兄弟字段必须保住"
        );
    }

    #[test]
    fn facet_read_materializes_default() {
        let mut core = CrystalCore::new("facet-wiring");
        assert!(!core
            .facets
            .has(CRYSTAL_FACET_NAMESPACE, "display.missing")
            .unwrap());
        let value = core.facet("display.missing", json!("d")).unwrap();
        assert_eq!(value, json!("d"));
        assert_eq!(
            core.facets
                .get(CRYSTAL_FACET_NAMESPACE, "display.missing")
                .unwrap(),
            Some(json!("d")),
            "第一次读就把默认值落下去"
        );
    }

    #[test]
    fn core_serde_roundtrip_keeps_facets() {
        let mut core = CrystalCore::new("facet-wiring");
        core.set_facet("session.tone", json!("terse")).unwrap();
        let text = serde_json::to_string(&core).unwrap();
        let back: CrystalCore = serde_json::from_str(&text).unwrap();
        assert_eq!(
            back.facets
                .get(CRYSTAL_FACET_NAMESPACE, "session.tone")
                .unwrap(),
            Some(json!("terse"))
        );
        assert_eq!(back.status().facets, core.status().facets);
    }

    #[test]
    fn legacy_core_json_without_facets_still_loads() {
        let core = CrystalCore::new("legacy");
        let mut value = serde_json::to_value(&core).unwrap();
        if let Some(obj) = value.as_object_mut() {
            obj.remove("facets");
        }
        let back: CrystalCore = serde_json::from_value(value).unwrap();
        assert_eq!(back.facets.recall_all(CRYSTAL_FACET_NAMESPACE), json!({}));
        assert!(!back.status().endocrine.is_empty(), "缺省开关仍为开");
    }
}
pub mod nt_cindy_reflection;
pub mod nt_browser_stealth;
pub mod nt_visual_oracle;

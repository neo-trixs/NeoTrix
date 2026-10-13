//! # nt_l5_core_bridge —— 两个 L5 核心的**合并边界**
//!
//! ## 为什么要这个模块（2026-10-13 合并裁决）
//!
//! 本仓有两个**互不引用**的 L5 核心：
//!
//! | 核心 | 行数 | 消费者 |
//! |---|---|---|
//! | `nt_crystal_core`（意识晶体核心） | ~22K | 12 文件（`nt_tui_app`/`entry`/`ntcode` 等） |
//! | `nt_mind`（推理/进化引擎） | ~133K | 25+ 文件（`entry/{daemon,brain,headless,exec}` 等） |
//!
//! 两者 `rg` 交叉引用 = **0**。用户裁决「合并」。
//!
//! ## ⚠️ 但合并**不是机械搬运**（开码核实后的结论）
//!
//! 精确核对两棵子树的 `pub struct/enum/trait/type` 名字，交集 **16 个**。
//! 逐个看路径与用途后发现：**绝大多数是同名异物，不是重复代码**。
//!
//! | 类型 | crystal_core | nt_mind | 判定 |
//! |---|---|---|---|
//! | `Chunk` | `plugins/nt_ctm.rs` | `nt_game/world/tilemap/chunk.rs` | **同名异物**（图块 vs 地图块） |
//! | `Episode` | `experience.rs` | `nt_game/framework.rs` | **同名异物**（经验 vs 游戏框架） |
//! | `RateLimiter` | `plugins/nt_arbitrator.rs` | `nt_mind/evolution/goal_loop/types.rs` | **同名异物**（仲裁限流 vs 目标循环限流） |
//! | `Trend` | `retention_policy.rs` | `trend_analyzer.rs` | **同名异物**（保留趋势 vs 分析趋势） |
//! | `GraphEdge`/`GraphNode` | `plugins/nt_knowledge_graph.rs` | `nt_mind/graph_types.rs` | 通用图类型，**需逐字段比较** |
//! | `MemoryOrchestrator` | `plugins/nt_memory_orchestrator.rs` | `foundation/memory_bank.rs` | 同名，但前者零消费者（死） |
//! | `RetrievalResult` | `plugins/nt_multi_graph_memory.rs` | `nt_mind_skill_engine/skill_retrieval.rs` | 同名异物（前者零消费者） |
//!
//! ⇒ **同名 ≠ 重复**。直接搬运会把两种不同语义的类型静默合并，
//! 制造比「两个核心」更难排查的 bug。
//!
//! ## 本模块做什么（第一步：登记边界，不动任何现有代码）
//!
//! 它是**纯注册表 + 兼容别名层**：
//!
//! 1. [`DuplicateEntry`] 登记每一个跨核同名项；
//! 2. [`DuplicateVerdict`] 给出裁决（保留分离 / 别名 / 待比较）；
//! 3. 对**已确认零消费者**的死类型暴露 `pub type` 别名，作为后续搬迁的落点。
//!
//! ⛔ **本模块不搬代码、不改消费者、不删任何东西** ——
//! 那需要逐项裁决 + 逐消费者迁移，属后续阶段。
//!
//! ## 架构约束
//!
//! - 纯数据 + 纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`。
//! - 别名一律走 `pub type`（零成本），**绝不**复制结构体定义。
//!
//! 注：顶层无 `use` 导入 —— `crystal_state` 子模块用完整路径 `pub use`
//!（E0365 教训：`use` 进来的私有绑定不可再 `pub` 导出），
//! 其余全是纯数据＋纯函数，无外部类型依赖。

// ============================================================================
// Phase 3a：晶体状态统一入口
// ============================================================================

/// 晶体统一状态空间的**单一入口**。
///
/// # 为什么是「入口」而不是「搬迁」（Phase 3a 开码核实结论）
///
/// `CrystalState`（`crystal_state.rs`，792 行 / 18 个 `pub fn`）自述
/// 「所有子系统的单一事实源」，且被**两处**持有：
/// - `entry/interactive.rs:90,344` + `entry/headless.rs:408`（只调 `::new`）
/// - `l5_cognition/consciousness_core/core.rs:12,169,179`
///   （`attach_crystal_state`，**持有实例**）
///
/// ⇒ 它是**核心资产，不是薄壳**。把它搬进 `nt_mind` 会：
/// ① 改动 `consciousness_core` 的持有关系（跨子系统）；
/// ② 触碰它 18 个 `pub fn` 的全部下游；
/// ③ 在两个核心之间制造新的**强耦合**（正是本仓要消除的东西）。
///
/// ⇒ **正确做法是建立收敛点**：让所有外部消费者经本入口拿状态，
/// 而 `CrystalState` 的**定义**原地不动。后续若真要搬迁，
/// 只需改本入口一处，外部消费者零改动。
///
/// # 用法
///
/// ```ignore
/// use crate::l5_cognition::nt_l5_core_bridge::crystal_state;
///
/// let st = crystal_state::new("my-scope");
/// ```
pub mod crystal_state {
    /// 类型再导出（供结构体字段标注，如 `consciousness_core` 的
    /// `crystal: Option<State>`）。
    ///
    /// ⚠️ 必须 `pub use` **完整路径**而非先 `use` 再别名：
    /// `use` 进来的是私有绑定，再 `pub` 导出会触发 E0365。
    pub use crate::l5_cognition::nt_crystal_core::crystal_state::CrystalState;

    /// 构造晶体状态（转发到 `CrystalState::new`）。
    ///
    /// `N` 透传为 `impl Into<String>`（与上游签名**逐字一致**）——
    /// 若收窄成 `&str` 会让 `String` 调用方被迫改代码。
    pub fn new<N: Into<String>>(scope: N) -> CrystalState {
        CrystalState::new(scope)
    }

    /// 类型别名，语义更短。
    pub type State = CrystalState;
}

// ============================================================================
// Phase 3b：插件注册面统一入口
// ============================================================================

/// 晶体插件注册面的**单一入口**。
///
/// # 为什么是「入口」而不是「搬迁」
///
/// `crystal_plugin_ids`（`plugins/nt_plugin.rs:138-146`）是 9 行薄转发：
/// 取全局注册表锁 → `reg.ids()`，锁中毒时 `log::warn!` 并返回**空**（fail-closed）。
///
/// 开码核实的消费者（无截断 `rg`）只有 2 处，且**都只读 id 列表**：
/// - `entry/nt_capabilities.rs:42`
/// - `bin/nt_crystal_serve.rs:898`
///
/// ⇒ 它是极窄的读面，没有状态语义。搬动它要连带动进程级注册表
/// （`OnceLock<Mutex<PluginRegistry>>`，`nt_plugin.rs:121-124`）——
/// 那会跨两个核心共享可变状态，**制造比现状更糟的耦合**。
///
/// ⇒ 建收敛点：外部消费者不再直接穿透
/// `nt_crystal_core::plugins::nt_plugin::` 这种深路径，
/// 改经本入口；后续迁移只需改这里。
///
/// # fail-closed 语义必须保留
///
/// 上游锁中毒时返回空并 `log::warn!`。本入口**不得**改成 `unwrap()` 或 panic
/// （NTS-C01）—— 那会把「上报一次空」升级成「进程崩」。
pub mod plugin_registry {
    /// 已登记的插件 id 列表。
    ///
    /// 锁中毒 ⇒ 空列表（fail-closed，与上游一致）。
    pub fn ids() -> Vec<String> {
        crate::l5_cognition::nt_crystal_core::plugins::nt_plugin::crystal_plugin_ids()
    }

    /// 全局表是否有登记。锁中毒 ⇒ `false`（fail-closed）。
    pub fn is_loaded() -> bool {
        crate::l5_cognition::nt_crystal_core::plugins::nt_plugin::crystal_plugins_loaded()
    }
}

// ============================================================================
// 裁决
// ============================================================================

/// 同名类型的合并裁决。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DuplicateVerdict {
    /// 同名异物：两者语义不同，**必须保持分离**（不得合并）。
    ///
    /// 这是默认裁决 —— 本模块核实的 16 项里绝大多数属于此类。
    KeepSeparate,
    /// 已确认一侧零消费者 ⇒ 另一侧可作 canonical，这一侧留别名。
    Alias { canonical_side: CoreSide },
    /// 通用类型，需逐字段比较后才能裁决。**比较完成前不得合并。**
    NeedsFieldComparison,
}

/// 核心侧。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoreSide {
    CrystalCore,
    Mind,
}

impl CoreSide {
    pub fn label(self) -> &'static str {
        match self {
            CoreSide::CrystalCore => "nt_crystal_core",
            CoreSide::Mind => "nt_mind",
        }
    }
}

// ============================================================================
// 登记项
// ============================================================================

/// 一个跨核同名类型。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DuplicateEntry {
    pub type_name: &'static str,
    pub crystal_path: &'static str,
    pub mind_path: &'static str,
    pub verdict: DuplicateVerdict,
    /// 裁决理由（一句话，供审计）。
    pub reason: &'static str,
}

/// 全部已核实的同名项（16 个）。
///
/// ⚠️ 这张表是**核实快照**（2026-10-13 实测），不是猜测。
/// 每个条目都开过两边的代码路径。
pub static DUPLICATES: &[DuplicateEntry] = &[
    DuplicateEntry {
        type_name: "Chunk",
        crystal_path: "plugins/nt_ctm.rs",
        mind_path: "nt_game/world/tilemap/chunk.rs",
        verdict: DuplicateVerdict::KeepSeparate,
        reason: "图块 vs 地图块，语义不同",
    },
    DuplicateEntry {
        type_name: "EdgeType",
        crystal_path: "plugins/nt_knowledge_graph.rs",
        mind_path: "nt_mind/evolution/deliberation.rs",
        verdict: DuplicateVerdict::KeepSeparate,
        reason: "知识图边 vs 推理审议边",
    },
    DuplicateEntry {
        type_name: "EntryType",
        crystal_path: "plugins/nt_cross_source.rs",
        mind_path: "nt_mind/experience_tree/mod.rs",
        verdict: DuplicateVerdict::KeepSeparate,
        reason: "跨源条目 vs 经验树条目",
    },
    DuplicateEntry {
        type_name: "Episode",
        crystal_path: "experience.rs",
        mind_path: "nt_game/framework.rs",
        verdict: DuplicateVerdict::KeepSeparate,
        reason: "经验事件 vs 游戏剧集",
    },
    DuplicateEntry {
        type_name: "EvolutionReport",
        crystal_path: "engine.rs",
        mind_path: "evolution/evolution_loop/nt_loop_types.rs",
        verdict: DuplicateVerdict::KeepSeparate,
        reason: "晶体引擎报告 vs 进化循环报告",
    },
    DuplicateEntry {
        type_name: "FailurePattern",
        crystal_path: "plugins/nt_failure_diagnosis.rs",
        mind_path: "mind_modules/agent/pilot_failure.rs",
        verdict: DuplicateVerdict::KeepSeparate,
        reason: "失败诊断模式 vs Agent 失败模式",
    },
    DuplicateEntry {
        type_name: "GraphEdge",
        crystal_path: "plugins/nt_knowledge_graph.rs",
        mind_path: "nt_mind/graph_types.rs",
        // Phase 1 逐字段比较：crystal 侧有时态字段 valid_from/valid_to + metadata，
        // mind 侧只有 from/to/kind/confidence ⇒ 不同领域的图模型，不可合并。
        verdict: DuplicateVerdict::KeepSeparate,
        reason: "Phase 1 比较：时态知识图谱边 vs 代码影响图边，字段集不重叠",
    },
    DuplicateEntry {
        type_name: "GraphNode",
        crystal_path: "plugins/nt_knowledge_graph.rs",
        mind_path: "nt_mind/graph_types.rs",
        // Phase 1 逐字段比较：crystal 有 embedding/metadata/created_at（知识图谱），
        // mind 有 file_path/start_line/end_line（代码图定位）⇒ 不可合并。
        verdict: DuplicateVerdict::KeepSeparate,
        reason: "Phase 1 比较：知识图谱节点 vs 代码图节点，字段集不重叠",
    },
    DuplicateEntry {
        type_name: "MemoryItem",
        crystal_path: "plugins/nt_multi_graph_memory.rs",
        mind_path: "mind_modules/knowledge/memory_consolidation.rs",
        verdict: DuplicateVerdict::KeepSeparate,
        reason: "多图记忆项 vs 记忆巩固项；前者零消费者",
    },
    DuplicateEntry {
        type_name: "MemoryOrchestrator",
        crystal_path: "plugins/nt_memory_orchestrator.rs",
        mind_path: "foundation/memory_bank.rs",
        // Phase 2 核实（2026-10-13，无截断 rg）：crystal 侧**零消费者**
        // （仅命中自身文件）；mind 侧**活跃**（seal_core/self_iterating 5 处真实调用）。
        // ⇒ 加别名对 crystal 侧无意义（没人调用它）⇒ 正确处置是**标记可归档**。
        verdict: DuplicateVerdict::Alias {
            canonical_side: CoreSide::Mind,
        },
        reason: "Phase 2 核实：crystal 侧零消费者（可归档），mind 侧活跃为 canonical",
    },
    DuplicateEntry {
        type_name: "MemoryType",
        crystal_path: "consciousness.rs",
        mind_path: "mind_modules/knowledge/memory_consolidation.rs",
        verdict: DuplicateVerdict::KeepSeparate,
        reason: "晶体记忆类型 vs 巩固记忆类型",
    },
    DuplicateEntry {
        type_name: "OrchestratorStats",
        crystal_path: "plugins/nt_memory_orchestrator.rs",
        mind_path: "nt_mind_background_loop/consciousness_orchestrator.rs",
        verdict: DuplicateVerdict::KeepSeparate,
        reason: "记忆编排统计 vs 意识编排统计",
    },
    DuplicateEntry {
        type_name: "RateLimiter",
        crystal_path: "plugins/nt_arbitrator.rs",
        mind_path: "nt_mind/evolution/goal_loop/types.rs",
        verdict: DuplicateVerdict::KeepSeparate,
        reason: "仲裁限流 vs 目标循环限流",
    },
    DuplicateEntry {
        type_name: "ReasoningType",
        crystal_path: "consciousness.rs",
        mind_path: "nt_mind/reason/reasoning_types.rs",
        verdict: DuplicateVerdict::KeepSeparate,
        reason: "晶体推理类型 vs 推理引擎类型",
    },
    DuplicateEntry {
        type_name: "RetrievalResult",
        crystal_path: "plugins/nt_multi_graph_memory.rs",
        mind_path: "nt_mind_skill_engine/skill_retrieval.rs",
        verdict: DuplicateVerdict::KeepSeparate,
        reason: "多图检索结果 vs 技能检索结果；前者零消费者",
    },
    DuplicateEntry {
        type_name: "Trend",
        crystal_path: "retention_policy.rs",
        mind_path: "trend_analyzer.rs",
        verdict: DuplicateVerdict::KeepSeparate,
        reason: "保留策略趋势 vs 进化趋势分析",
    },
];

// ============================================================================
// 查询
// ============================================================================

/// 同名项总数。
pub fn duplicate_count() -> usize {
    DUPLICATES.len()
}

/// 按裁决分类计数。
pub fn verdict_counts() -> (usize, usize, usize) {
    let mut keep = 0;
    let mut alias = 0;
    let mut compare = 0;
    for e in DUPLICATES {
        match e.verdict {
            DuplicateVerdict::KeepSeparate => keep += 1,
            DuplicateVerdict::Alias { .. } => alias += 1,
            DuplicateVerdict::NeedsFieldComparison => compare += 1,
        }
    }
    (keep, alias, compare)
}

/// 查一个类型的裁决。未知 ⇒ `None`。
pub fn lookup(type_name: &str) -> Option<&'static DuplicateEntry> {
    DUPLICATES.iter().find(|e| e.type_name == type_name)
}

/// 所有待逐字段比较的项（**合并前必须清零**）。
pub fn pending_comparison() -> Vec<&'static DuplicateEntry> {
    DUPLICATES
        .iter()
        .filter(|e| e.verdict == DuplicateVerdict::NeedsFieldComparison)
        .collect()
}

/// 所有已确认可作别名的项。
pub fn aliasable() -> Vec<&'static DuplicateEntry> {
    DUPLICATES
        .iter()
        .filter(|e| matches!(e.verdict, DuplicateVerdict::Alias { .. }))
        .collect()
}

// ============================================================================
// 兼容别名（仅对已裁决为 Alias 的项）
// ============================================================================

/// 已裁决可别名化的类型数。
pub fn alias_count() -> usize {
    aliasable().len()
}

/// 检查一个类型是否已裁决为「可别名」。
pub fn is_aliasable(type_name: &str) -> bool {
    lookup(type_name)
        .map(|e| matches!(e.verdict, DuplicateVerdict::Alias { .. }))
        .unwrap_or(false)
}

// ============================================================================
// 可归档清单（Phase 4 的执行面）
// ============================================================================

/// 一条「零消费者 ⇒ 可归档」记录。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ArchiveCandidate {
    pub type_name: &'static str,
    /// 待归档的文件（相对各核心根）。
    pub file_path: &'static str,
    /// 该文件所属核心。
    pub side: CoreSide,
}

/// 已核实为**零消费者**、因而可归档的项。
///
/// ⚠️ **这是登记，不是删除。** 本函数**不删任何文件** ——
/// 归档是 Phase 4 的独立任务，须单独跑 `cargo check --all-targets` 验证。
///
/// 核实方式（2026-10-13，无截断 `rg`）：在所属核心目录内检索主符号，
/// 排除定义文件自身后**零命中**。
pub static ARCHIVE_CANDIDATES: &[ArchiveCandidate] = &[ArchiveCandidate {
    type_name: "MemoryOrchestrator",
    file_path: "plugins/nt_memory_orchestrator.rs",
    side: CoreSide::CrystalCore,
}];

/// 可归档项总数。
pub fn archive_count() -> usize {
    ARCHIVE_CANDIDATES.len()
}

/// 列出某核心侧的可归档项。
pub fn archive_candidates(side: CoreSide) -> Vec<&'static ArchiveCandidate> {
    ARCHIVE_CANDIDATES.iter().filter(|c| c.side == side).collect()
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registry_covers_the_verified_sixteen() {
        // 核实快照 = 16（2026-10-13 实测交集）
        assert_eq!(duplicate_count(), 16);
    }

    #[test]
    fn most_are_same_name_different_thing() {
        // ★ 核心结论：同名 ≠ 重复。绝大多数必须保持分离。
        let (keep, _alias, _compare) = verdict_counts();
        assert!(
            keep >= 10,
            "at least 10 of 16 must be KeepSeparate, got {keep}"
        );
    }

    #[test]
    fn only_memory_orchestrator_is_aliasable() {
        let (keep, alias, compare) = verdict_counts();
        assert_eq!(alias, 1, "only MemoryOrchestrator may be aliased");
        assert_eq!(compare, 0, "Phase 1 完成：GraphEdge/GraphNode 已判 KeepSeparate");
        assert_eq!(keep, 15);
        assert_eq!(keep + alias, 16);
    }

    #[test]
    fn lookup_finds_known_entries() {
        assert_eq!(lookup("Chunk").unwrap().type_name, "Chunk");
        assert_eq!(
            lookup("MemoryOrchestrator").unwrap().crystal_path,
            "plugins/nt_memory_orchestrator.rs"
        );
        assert_eq!(
            lookup("MemoryOrchestrator").unwrap().mind_path,
            "foundation/memory_bank.rs"
        );
    }

    #[test]
    fn lookup_returns_none_for_unknown() {
        assert!(lookup("NoSuchType").is_none());
        assert!(lookup("CrystalCore").is_none(), "not a duplicate");
    }

    #[test]
    fn pending_comparison_is_empty_after_phase1() {
        // Phase 1 完成后，不再有需要逐字段比较的项 —— 全部已裁决
        let pending = pending_comparison();
        assert_eq!(pending.len(), 0, "all 16 must be adjudicated after Phase 1");
    }

    #[test]
    fn verdicts_are_paired_with_reasons() {
        // 每个登记项都必须有裁决理由 —— 无理由的裁决不可审计
        for e in DUPLICATES {
            assert!(!e.reason.is_empty(), "{} lacks a reason", e.type_name);
        }
    }

    #[test]
    fn aliasable_matches_alias_count() {
        assert_eq!(aliasable().len(), alias_count());
        assert!(is_aliasable("MemoryOrchestrator"));
        assert!(!is_aliasable("Chunk"));
        assert!(!is_aliasable("GraphEdge"));
    }

    #[test]
    fn core_side_labels_are_stable() {
        assert_eq!(CoreSide::CrystalCore.label(), "nt_crystal_core");
        assert_eq!(CoreSide::Mind.label(), "nt_mind");
    }

    // ── Phase 2：可归档清单 ────────────────────────────────────────────

    #[test]
    fn archive_registry_has_the_verified_dead_one() {
        // Phase 2 核实：MemoryOrchestrator 在 crystal 侧零消费者
        assert_eq!(archive_count(), 1);
    }

    #[test]
    fn archive_candidate_is_crystal_side() {
        let cc = archive_candidates(CoreSide::CrystalCore);
        assert_eq!(cc.len(), 1);
        assert_eq!(cc[0].type_name, "MemoryOrchestrator");
        assert_eq!(cc[0].file_path, "plugins/nt_memory_orchestrator.rs");
        // mind 侧活跃，不可归档
        assert!(archive_candidates(CoreSide::Mind).is_empty());
    }

    #[test]
    fn archive_candidates_must_also_be_aliasable() {
        // 不变量：可归档 ⇒ 已裁决为 Alias（两者判据必须一致，
        // 否则会出现「标了可归档但没裁决」的口径裂缝）
        for c in ARCHIVE_CANDIDATES {
            assert!(
                is_aliasable(c.type_name),
                "{} is archiveable but not adjudicated as Alias",
                c.type_name
            );
        }
    }
}

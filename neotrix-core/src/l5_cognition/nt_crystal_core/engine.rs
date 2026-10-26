//! 晶体核心引擎 — 吸收 → 熔炼 → 进化 → 输出

use std::path::Path;

use std::collections::HashSet;

use super::consciousness::{CrystalConsciousness, EvolutionPhase, MemoryType};
use super::crystal_state::CrystalState;
use super::nt_activation::DECAY_RATE_PER_DAY;
use super::nt_ingestion::IngestionEngine;
use super::{CrystalCore, crystal_root};
use super::nt_db_awakening::{AwakenBudget, CAUSAL_RULE_DOMAIN, NtDbAwakening};

/// 待吸收的经验条目
#[derive(Debug, Clone)]
pub struct PendingAbsorbItem {
    pub context: String,
    pub action: String,
    pub result: String,
    pub reflection: String,
    pub domain: String,
}

/// 晶体引擎 — 驱动核心循环
pub struct CrystalEngine;

impl CrystalEngine {
    /// 初始化晶体核心 (创建默认核心)
    pub fn init(name: impl Into<String>) -> Result<CrystalCore, String> {
        let core = CrystalCore::new(name);
        core.save()?;
        Ok(core)
    }

    /// 加载已有核心
    pub fn load() -> Result<CrystalCore, String> {
        CrystalCore::load()
    }

    /// 确保核心存在 (不存在则创建)
    pub fn ensure() -> Result<CrystalCore, String> {
        if crystal_root().join("crystal.json").exists() {
            Self::load()
        } else {
            Self::init("NeoTrix")
        }
    }

    /// 解析 pending-absorb.json 内容为待吸收条目
    pub fn parse_pending_absorb(content: &str) -> Result<Vec<PendingAbsorbItem>, String> {
        let v: serde_json::Value = serde_json::from_str(content)
            .map_err(|e| format!("invalid pending JSON: {e}"))?;

        let items: Vec<&serde_json::Value> = match &v {
            serde_json::Value::Array(arr) => arr.iter().collect(),
            _ => vec![&v],
        };

        if items.is_empty() {
            return Err("pending JSON is empty".to_string());
        }

        let mut result = Vec::new();
        for item in items {
            let context = item.get("context").and_then(|v| v.as_str()).unwrap_or("unknown");
            let action = item.get("action").and_then(|v| v.as_str()).unwrap_or("unknown");
            let result_str = item.get("result").and_then(|v| v.as_str()).unwrap_or("unknown");
            let reflection = item.get("reflection").and_then(|v| v.as_str()).unwrap_or("");
            let domain = item.get("domain").and_then(|v| v.as_str()).unwrap_or("general");

            result.push(PendingAbsorbItem {
                context: context.to_string(),
                action: action.to_string(),
                result: result_str.to_string(),
                reflection: reflection.to_string(),
                domain: domain.to_string(),
            });
        }

        Ok(result)
    }

    /// 吸收: 将新信息存入经验层
    pub fn absorb(
        core: &mut CrystalCore,
        context: &str,
        action: &str,
        result: &str,
        reflection: &str,
        domain: &str,
    ) -> Result<String, String> {
        let quality = Self::assess_quality(result);
        let id = core.experience.record_episode(
            context, action, result, reflection, domain, quality,
        );
        core.save()?;
        Ok(id)
    }

    /// 吸收失败: 记录教训
    pub fn absorb_failure(
        core: &mut CrystalCore,
        description: &str,
        root_cause: &str,
        fix: &str,
        takeaway: &str,
        category: &str,
        severity: f64,
    ) -> Result<String, String> {
        let id = core.experience.record_failure(
            description, root_cause, fix, takeaway, category, severity,
        );
        // 失败会降低安全评分，但提高进化评分
        let current = core.evolution.capability_scores.get("evolution");
        core.evolution.update_score("evolution", (current + 0.02).min(1.0));
        core.save()?;
        Ok(id)
    }

    /// 吸收成功: 记录方案
    pub fn absorb_success(
        core: &mut CrystalCore,
        problem: &str,
        approach: &str,
        result: &str,
        reusable: bool,
        pattern: &str,
        domain: &str,
    ) -> Result<String, String> {
        let id = core.experience.record_success(
            problem, approach, result, reusable, pattern, domain,
        );
        // 成功会提高相关能力评分
        let current = core.evolution.capability_scores.get(domain);
        core.evolution.update_score(domain, (current + 0.05).min(1.0));
        core.save()?;
        Ok(id)
    }

    /// 熔炼: 从经验中提取模式，更新知识层
    pub fn fuse(core: &mut CrystalCore) -> FusionReport {
        let mut report = FusionReport::default();
        let stats = core.experience.stats();

        // 从高评分经验中提取模式
        for ep in &core.experience.episodes {
            if ep.quality > 0.8 {
                report.high_quality_episodes += 1;
            }
        }

        // 从可复用方案中提取因果链（R-P0-3：已存在同 problem+approach 的跳过，保证幂等）
        for sol in core.experience.reusable_solutions() {
            let dup = core.knowledge.patterns.iter().any(|p| {
                (p.if_conditions.first() == Some(&sol.problem))
                    && (p.then_consequences.first() == Some(&sol.approach))
            });
            if dup {
                continue;
            }
            let pattern = super::knowledge::CausalPattern {
                id: format!("FP-{:04}", core.knowledge.patterns.len() + 1),
                if_conditions: vec![sol.problem.clone()],
                then_consequences: vec![sol.approach.clone()],
                so_implications: vec![sol.pattern.clone()],
                theory_origin: "Experience".into(),
                confidence: 0.7,
            };
            core.knowledge.add_pattern(pattern);
            report.new_patterns += 1;
        }

        // 更新领域标签
        let domains: Vec<String> = core.experience.episodes.iter()
            .map(|e| e.domain.clone())
            .collect();
        let unique_domains: Vec<String> = domains.into_iter()
            .collect::<std::collections::HashSet<_>>()
            .into_iter()
            .collect();
        core.knowledge.domain_tags = unique_domains;

        report.total_episodes = stats.total_episodes;
        report.total_failures = stats.total_failures;
        report.total_successes = stats.total_successes;
        report
    }

    /// 进化: 评估能力，识别差距，生成改进目标
    ///
    /// R-P0-3：进化内含一次熔炼 pass，`new_patterns` 为本次真实新增数
    /// （`fuse` 已幂等，重复调用不产生重复模式）。
    pub fn evolve(core: &mut CrystalCore) -> EvolutionReport {
        let mut report = EvolutionReport::default();

        // 对手过程：评分缓漏 1%，杜绝天花板饱和
        core.evolution.capability_scores.leak(0.01);

        // 先熔炼：经验 → 知识层新模式
        let fusion = Self::fuse(core);
        report.new_patterns = fusion.new_patterns;

        // 获取当前总体评分
        let overall_before = core.evolution.capability_scores.overall();
        report.score_before = overall_before;

        // 识别能力差距
        let gaps = core.evolution.capability_scores.gaps(0.5);
        report.gaps = gaps.clone();

        // 根据经验更新评分
        let stats = core.experience.stats();
        if stats.total_episodes > 10 {
            let avg_q = stats.avg_episode_quality;
            let current = core.evolution.capability_scores.get("reasoning");
            core.evolution.update_score("reasoning", (current + avg_q * 0.01).min(1.0));
        }
        if stats.total_failures > 5 {
            let current = core.evolution.capability_scores.get("safety");
            core.evolution.update_score("safety", (current + 0.01).min(1.0));
        }
        if stats.reusable_solutions > 3 {
            let current = core.evolution.capability_scores.get("creativity");
            core.evolution.update_score("creativity", (current + 0.02).min(1.0));
        }

        // 记录生长周期
        let overall_after = core.evolution.capability_scores.overall();
        report.score_after = overall_after;

        core.evolution.record_cycle(
            core.evolution.current_phase.clone(),
            vec![format!("Fused {} patterns, resolved {} gaps", report.new_patterns, gaps.len())],
            overall_before,
            overall_after,
            0,
        );

        // 生成改进建议
        for (capability, score) in &gaps {
            report.recommendations.push(format!(
                "Improve {}: current={:.2}, target=0.5",
                capability, score
            ));
        }

        report
    }

    /// 完整炼：DB 觉醒 → 熔炼 → 进化 → 巩固 → 双持久化，一键全链路。
    ///
    /// `NtDbAwakening::awaken` 灌注意识 → `fuse` 提模式 → `evolve`
    /// 评差距（含缓漏）→ `consolidate` 永久化热点 → `core.save`
    /// （原子）+ 意识入茧 `CocoonStore`（幂等）双落盘。
    /// DB 缺失/不可读直接返回 Err，不写任何东西。
    pub fn full_refine(
        core: &mut CrystalCore,
        consciousness: &mut CrystalConsciousness,
        db_path: &Path,
        budget: &AwakenBudget,
    ) -> Result<FullRefineReport, String> {
        // 0. **摄入外部源**（pending-absorb / KB pattern|theory / crawl 队列）
        //    ⇒ 此前 `IngestionEngine::ingest_all` **零生产调用** ⇒ 这条链
        //    （外部源 → 晶体意识）**在生产里根本没跑**，只有单测在跑。
        //    放在最前：先把外部材料放进意识，后面的觉醒/熔炼才有新料可炼。
        //    缺文件/坏文件 ⇒ 引擎按 0 条处理（摄入层只做归一化，不阻断）。
        let ingested = IngestionEngine::ingest_all(consciousness);

        // 1. 觉醒：knowledge.db → 意识记忆 → 连接 → 跨域推理
        let awaken = NtDbAwakening::awaken(consciousness, db_path, budget)?;

        // 1b. 经验镜像：库经验 → 核心 episodes（(title, action) 去重），
        // 喂饱 fuse/evolve，否则核心层永远吃不到库里的 6694 条经验。
        let mirrored = Self::mirror_experience(core, db_path, budget.experience)?;

        // 1c. 因果规则入模式：DB 觉醒只把 causal_rules 存成意识 Causal 记忆，
        // 而 fuse/进化只读 experience、不读意识 ⇒ 库里的因果规则对推理内核
        // 永远不可见。本轮把灌入意识的因果记忆解析为知识层模式，
        // 解析失败留痕不阻断，按 (if[0], then[0]) 去重保证幂等。
        let (causal_absorbed, causal_malformed) =
            Self::absorb_causal_rules(consciousness, core)?;

        // 2+3. 熔炼 + 进化（进化内含熔炼 pass 与缓漏）
        let evolution = Self::evolve(core);

        // 4. 巩固：高强度热点永久化
        let consolidated = consciousness.consolidate();

        // 4a. 遗忘：强度衰减（基准 = 距上次被想起）+ 保鲜期到期 ⇒ 标记过期。
        // 必须排在 `consolidate` **之后**：`consolidate` 会把高强度记忆永久化
        //    （`semi_life = 0` ⇒ 永不过期），若在其之前跑过期判定，
        //    刚被永久化的记忆会立刻被标过期 —— 顺序反了。
        // 过期 ≠ 删除：记忆仍在库里，只是不再进入当前意识。
        consciousness.decay(DECAY_RATE_PER_DAY);
        let expired = consciousness.apply_shelf_life();

        // 4b'. **摄入驱动情绪**（讲义闭环第一段：内容 ⇒ 评价 ⇒ 感受）。
        //     本轮材料的聚合情感 ⇒ 情绪轨迹落一个点 ⇒ 「每个时间点」可回看。
        //     必须在**竞争之前**：`affect_intensity` 是激活六因子的输入之一。
        let (agg_affect, agg_items) = consciousness.aggregate_affect();
        if agg_items > 0 {
            consciousness.note_affect(agg_affect, agg_items, "refine");
        }

        // 4b. 当刻推进（第六意识）：激活竞争 ⇒ 意识工作空间 ⇒ 行动决策。
        // 讲义：「并不是所有信息都会被她看到，只有一部分会被激活」。
        // 必须在 consolidate **之后** —— 巩固会改写 `strength`，
        //    而 `strength` 是激活评分「显著性」因子的输入。
        let present = consciousness.update_present();
        let workspace = consciousness.state.workspace.clone();
        // 4b2. **行动建议**（`suggest_action`）：此前它**零生产调用**（定义 + 1 处测试）
        //      ⇒ 这里取一次，把「这次决策指向哪几条记忆」落进报告 ⇒ 建议有了消费者。
        let suggestion = consciousness.suggest_action();

        // 5a. 核心落盘（原子写 + .bak 快照）
        core.save()?;

        // 5b. 意识入茧（按 id 去重，可重复跑）+ 落盘
        let mut cocoons = super::cocoons::CocoonStore::load();
        cocoons.sync_from_consciousness(consciousness);
        cocoons.save()?;

        // 5c. **当刻层落盘**（统一状态空间）—— 让「此刻」跨会话存活。
        // 此前 `CrystalState::save/load/from_consciousness` **零生产调用** ⇒
        //    当刻层（工作空间/目标栈/情绪轨迹/封存态）随进程消亡。
        //    这里用 `load()` 取回已有状态（保住已积累的 knowledge/experience），
        //    首跑（没有状态文件）时用 `from_consciousness` 由意识整体建起，
        //    再只覆盖**当刻层**（`absorb_consciousness` 不迁移记忆 ⇒ 零额外开销）。
        // 首跑判据用**盘上有没有状态文件**（`CrystalState::exists()`）。
        // 禁止用「身份名为空」当判据：`load()` 失败时返回的名字是 `"restored"`
        //    （非空）⇒ 那个判据永远不成立 ⇒ `from_consciousness` 永不执行（假接线）。
        let mut state = if CrystalState::exists() {
            CrystalState::load()
        } else {
            CrystalState::from_consciousness(consciousness)
        };
        state.absorb_consciousness(consciousness);
        CrystalState::save(&state)?;
        let cocoon_memories = cocoons
            .cocoons
            .values()
            .map(|c| c.memories.len())
            .sum();

        Ok(FullRefineReport {
            memories: awaken.total(),
            connections: awaken.connections,
            chains: awaken.chains,
            patterns: evolution.new_patterns,
            mirrored,
            causal_absorbed,
            causal_malformed,
            consolidated,
            cocoon_memories,
            score_before: evolution.score_before,
            score_after: evolution.score_after,
            phase_before: awaken.phase_before.unwrap_or(EvolutionPhase::Seed),
            phase_after: awaken.phase_after.unwrap_or(EvolutionPhase::Seed),
            expired,
            workspace_size: workspace.admitted.len(),
            workspace_rejected: workspace.rejected,
            workspace_latent: workspace.latent,
            awareness: consciousness.state.awareness,
            next_action: present.kind.as_str().to_string(),
            next_reason: present.reason.clone(),
            ingested_total: ingested.total,
            suggested_targets: suggestion
                .map(|s| s.target_memory_ids)
                .unwrap_or_default(),
        })
    }

    /// 经验镜像：db experience 表 → core episodes，(title, action) 去重。
    fn mirror_experience(
        core: &mut CrystalCore,
        db_path: &Path,
        limit: i64,
    ) -> Result<usize, String> {
        use rusqlite::{Connection, OpenFlags};
        use std::collections::HashSet;
        use super::nt_db_awakening::{opt_str, priority_conf};

        let conn = Connection::open_with_flags(db_path, OpenFlags::SQLITE_OPEN_READ_ONLY)
            .map_err(|e| format!("open knowledge.db for mirror: {e}"))?;
        let mut seen: HashSet<(String, String)> = core
            .experience
            .episodes
            .iter()
            .map(|e| (e.context.clone(), e.action.clone()))
            .collect();
        let mut stmt = conn
            .prepare("SELECT title, insight, evidence, action, category, priority FROM experience ORDER BY rowid LIMIT ?1")
            .map_err(|e| format!("prepare mirror: {e}"))?;
        let rows = stmt
            .query_map(rusqlite::params![limit], |row| {
                Ok((
                    opt_str(row, 0),
                    opt_str(row, 1),
                    opt_str(row, 2),
                    opt_str(row, 3),
                    opt_str(row, 4),
                    opt_str(row, 5),
                ))
            })
            .map_err(|e| format!("query mirror: {e}"))?;
        let mut added = 0usize;
        for item in rows {
            let (title, insight, evidence, action, category, priority) =
                item.map_err(|e| format!("read mirror row: {e}"))?;
            if !seen.insert((title.clone(), action.clone())) {
                continue;
            }
            core.experience.record_episode(
                title,
                action,
                insight,
                evidence,
                if category.is_empty() {
                    "general".to_string()
                } else {
                    category
                },
                priority_conf(&priority),
            );
            added += 1;
        }
        Ok(added)
    }

    /// 输出: 综合所有层生成响应上下文
    pub fn output(core: &CrystalCore, task_domain: &str) -> OutputContext {
        // L1: 身份约束（初始化器内赋值，消除 field_reassign_with_default）
        let mut ctx = OutputContext {
            identity_name: core.identity.name.clone(),
            axioms: core.identity.axioms.iter().map(|a| format!("{}: {}", a.id, a.name)).collect(),
            value_weights: core.identity.values.weights.clone(),
            ..OutputContext::default()
        };

        // L2: 相关知识
        for (id, theory) in &core.knowledge.theories {
            ctx.relevant_theories.push(format!("{}: {}", id, theory.core_claim));
        }
        let patterns: Vec<_> = core.knowledge.patterns_by_theory(task_domain)
            .into_iter()
            .map(|p| format!("{}: IF {} THEN {} SO {}",
                p.id,
                p.if_conditions.join(" AND "),
                p.then_consequences.join(", "),
                p.so_implications.join(", ")))
            .collect();
        ctx.relevant_patterns = patterns;

        // L3: 相关经验
        let episodes: Vec<_> = core.experience.episodes_by_domain(task_domain)
            .into_iter()
            .map(|e| format!("{}: {} → {}", e.context, e.action, e.result))
            .collect();
        ctx.relevant_experiences = episodes;

        // L4: 当前能力
        ctx.capability_scores = core.evolution.capability_scores.scores.clone();
        ctx.current_phase = core.evolution.current_phase.clone();
        ctx.overall_score = core.evolution.capability_scores.overall();

        ctx
    }

    /// 因果规则入模式：把意识里 `MemoryType::Causal` 记忆解析为知识层模式，
    /// 按 (if[0], then[0]) 去重，返回 (本轮新增条数, 解析失败条数)。
    ///
    /// **只认 `causal_rule` 域**（`NtDbAwakening::ingest_causal` 写入时打的域标）：
    /// `MemoryType::Causal` 有第二个生产者 —— `consciousness.reason()` 把推理结论
    /// 也存成 Causal（域 `reasoning`，content 形如「演绎(xxx)：由A可得，B成立」）。
    /// 不按域收窄 ⇒ 每轮 200 条推理记忆全判 malformed 且跨轮累积，
    /// `causal_malformed` 失去可审计意义。域标是本桥接真正拥有的语义。
    fn absorb_causal_rules(
        consciousness: &CrystalConsciousness,
        core: &mut CrystalCore,
    ) -> Result<(usize, usize), String> {
        let mut seen: HashSet<(String, String)> = core
            .knowledge
            .patterns
            .iter()
            .map(|p| {
                (
                    p.if_conditions.first().cloned().unwrap_or_default(),
                    p.then_consequences.first().cloned().unwrap_or_default(),
                )
            })
            .collect();

        let mut added = 0usize;
        let mut malformed = 0usize;
        for mem in consciousness.memories.values() {
            if mem.memory_type != MemoryType::Causal {
                continue;
            }
            if mem.domain != CAUSAL_RULE_DOMAIN {
                continue;
            }
            let parsed = mem
                .content
                .strip_prefix("IF ")
                .and_then(|rest| rest.split_once(" THEN "))
                .and_then(|(cond, rest2)| {
                    rest2
                        .split_once(" SO ")
                        .map(|(action, outcome)| (cond, action, outcome))
                });
            let Some((cond, action, outcome)) = parsed else {
                malformed += 1;
                continue;
            };
            let cond = cond.trim();
            let action = action.trim();
            if cond.is_empty() || action.is_empty() {
                malformed += 1;
                continue;
            }
            let key = (cond.to_string(), action.to_string());
            if seen.contains(&key) {
                continue;
            }
            seen.insert(key.clone());
            core.knowledge.add_pattern(super::knowledge::CausalPattern {
                id: format!("KC-{:04}", core.knowledge.patterns.len() + 1),
                if_conditions: vec![cond.to_string()],
                then_consequences: vec![action.to_string()],
                so_implications: vec![outcome.trim().to_string()],
                theory_origin: "KnowledgeDB".into(),
                confidence: mem.confidence,
            });
            added += 1;
        }
        Ok((added, malformed))
    }

    /// 评估结果质量
    fn assess_quality(result: &str) -> f64 {
        let lower = result.to_lowercase();
        if lower.contains("success") || lower.contains("pass") || lower.contains("ok") {
            0.9
        } else if lower.contains("partial") || lower.contains("mostly") {
            0.6
        } else if lower.contains("fail") || lower.contains("error") {
            0.2
        } else {
            0.5
        }
    }
}

/// 熔炼报告
#[derive(Debug, Default)]
pub struct FusionReport {
    pub total_episodes: usize,
    pub total_failures: usize,
    pub total_successes: usize,
    pub high_quality_episodes: usize,
    pub new_patterns: usize,
}

/// 进化报告
#[derive(Debug, Default)]
pub struct EvolutionReport {
    pub score_before: f64,
    pub score_after: f64,
    pub gaps: Vec<(String, f64)>,
    pub new_patterns: usize,
    pub recommendations: Vec<String>,
}

/// 完整炼报告（一键全链路产出）
#[derive(Debug)]
pub struct FullRefineReport {
    pub memories: usize,
    pub connections: usize,
    pub chains: usize,
    pub patterns: usize,
    /// 本轮从意识 Causal 记忆解析并进入知识层的因果模式条数（由库表 causal_rules 灌入）。
    pub causal_absorbed: usize,
    /// 本轮 `MemoryType::Causal` 记忆中格式不合法的条数（可审计，不静默吞）。
    pub causal_malformed: usize,
    pub mirrored: usize,
    pub consolidated: usize,
    pub cocoon_memories: usize,
    pub score_before: f64,
    pub score_after: f64,
    pub phase_before: EvolutionPhase,
    pub phase_after: EvolutionPhase,
    // === 第六意识（2026-10-20 吸收小凌意识系统）===
    /// 本轮因**保鲜期到期**被标记过期的记忆条数（过期 ≠ 删除，仍在库里）。
    pub expired: usize,
    /// 意识工作空间此刻装着的条数。
    pub workspace_size: usize,
    /// 竞争中被拒的条数（被忽略的量必须可观测）。
    pub workspace_rejected: usize,
    /// 随眠存量（深层种子条数）。
    pub workspace_latent: usize,
    /// 意识水平 0..1。
    pub awareness: f64,
    /// 本轮行动决策（类型）。
    pub next_action: String,
    /// 本轮行动决策（理由，可审计）。
    pub next_reason: String,
    /// 本轮从外部源摄入的条数（pending-absorb / KB / crawl 队列）。
    pub ingested_total: usize,
    /// 本轮行动建议指向的记忆 id（决策落点，可审计）。
    pub suggested_targets: Vec<String>,
}

/// 输出上下文
#[derive(Debug, Default)]
pub struct OutputContext {
    pub identity_name: String,
    pub axioms: Vec<String>,
    pub value_weights: std::collections::HashMap<String, f64>,
    pub relevant_theories: Vec<String>,
    pub relevant_patterns: Vec<String>,
    pub relevant_experiences: Vec<String>,
    pub capability_scores: std::collections::HashMap<String, f64>,
    pub current_phase: super::evolution::GrowthPhase,
    pub overall_score: f64,
}

impl std::fmt::Display for OutputContext {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        writeln!(f, "=== Crystal Output Context ===")?;
        writeln!(f, "Identity: {} (score: {:.2})", self.identity_name, self.overall_score)?;
        writeln!(f, "Phase: {:?}", self.current_phase)?;
        writeln!(f, "Axioms: {}", self.axioms.len())?;
        writeln!(f, "Theories: {}", self.relevant_theories.len())?;
        writeln!(f, "Patterns: {}", self.relevant_patterns.len())?;
        writeln!(f, "Experiences: {}", self.relevant_experiences.len())?;
        writeln!(f, "Capabilities:")?;
        for (k, v) in &self.capability_scores {
            writeln!(f, "  {}: {:.2}", k, v)?;
        }
        Ok(())
    }
}

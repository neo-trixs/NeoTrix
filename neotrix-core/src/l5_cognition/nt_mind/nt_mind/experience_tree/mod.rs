#![forbid(unsafe_code)]

//! Experience Tree — 五阶段吸收协议 (五阶段吸收引擎)
//!
//! 会话结束时自动执行:
//!   1. 快照 (Snapshot) — 当前状态快照
//!   2. 蒸馏 (Distill) — 提取模式
//!   3. 分类 (Classify) — 归类到领域
//!   4. 落盘 (Persist) — 写入 KB experience hub
//!   5. 反馈 (Feedback) — 回灌到意识流
//!
//! 统一写入 `~/.neotrix/knowledge.db` 的 `kv_store` `experience` 命名空间。
//! 遵循指针守恒: 经验正文只落 KB hub, AGENTS.md 不内联。
//!
//! 挂载点: `nt_mind_background_loop::handlers_absorption` (60s tick) + HookEvent::SessionEnd

use std::collections::HashMap;
use std::sync::Arc;
use serde::{Deserialize, Serialize};
use crate::l5_cognition::l1_facade::KnowledgeBase;
use crate::l2_perception::nt_core_knowledge::{AbsorptionRecord, KnowledgeSource};

// ============================================================================
// 数据结构
// ============================================================================

/// 统一 Schema — 每个吸收条目 (branch) 的固定字段。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExperienceEntry {
    pub schema_version: u32,
    pub entry_type: EntryType,
    pub session_id: String,
    pub cycle: String,
    pub ts: u64,
    pub domain: ExperienceDomain,
    pub content: String,
    pub evidence: String,
    pub source: Source,
    /// 蒸馏出的模式/规则/缺陷/洞察 (Distill 阶段产出)
    pub patterns: Vec<String>,
    /// 分类置信度
    pub confidence: f64,
    /// 证据等级 (2026-09-27 新增, 与上面的 `source` **正交**)
    #[serde(default)]
    pub provenance: Provenance,
}

/// 证据等级 —— 「这条断言有多可信」, 与 `Source`(从哪个渠道来) **正交**。
///
/// 2026-09-27 引入。**不要用 `Source` 承载它**：`Source` 的 4 变体
/// (Dialogue/Audit/Research/Absorption) 是**渠道**语义, 而这里是**证据等级**,
/// 两者构成 4×4 的正交矩阵。合并即把两个轴焊死, 且破坏 `Source::default()`。
///
/// 借 `learn-from-materials`(MIT) 的四分法, 该仓端到端强制:
/// 进数据模型、进 UI(hover **与键盘焦点**)、进账本。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Provenance {
    /// 材料支持的事实 —— 有出处
    MaterialBacked,
    /// 材料未覆盖 —— 明说"这里没依据", 不许用断言语气
    Uncovered,
    /// 模型添加 —— 推断/外推, 非材料原文
    ModelAdded,
    /// 外部已验证 —— 经独立渠道核实
    ExternallyVerified,
}

impl Default for Provenance {
    /// 默认 `ModelAdded`: 现有条目都是分析产出而非材料原文, 这是**如实**默认。
    /// 反直觉(多数系统默认"有依据"), 但默认值必须说真话 —— 见 R-SCAN-1。
    fn default() -> Self { Provenance::ModelAdded }
}

impl Provenance {
    /// 是否可作为断言使用。`Uncovered` 明说无依据, **结构上不能携带断言**。
    pub fn is_assertable(&self) -> bool {
        !matches!(self, Provenance::Uncovered)
    }

    /// 展示用短标签 (UI badge / 账本)。
    pub fn label(&self) -> &'static str {
        match self {
            Provenance::MaterialBacked => "材料支持",
            Provenance::Uncovered => "未覆盖",
            Provenance::ModelAdded => "模型添加",
            Provenance::ExternallyVerified => "外部已验证",
        }
    }
}

/// 条目类型: pattern | rule | defect | insight | cycle | artifact
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[derive(Default)]
pub enum EntryType {
    Pattern,
    Rule,
    Defect,
    #[default]
    Insight,
    Cycle,
    Artifact,
}


/// 7 域 + 扩展域
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[derive(Default)]
pub enum ExperienceDomain {
    #[default]
    Core,
    Mind,
    Memory,
    World,
    Act,
    Io,
    Shield,
    Meta,
    Repair,
    Governance,
    Nexus,
}


impl std::fmt::Display for ExperienceDomain {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            ExperienceDomain::Core => "NT-CORE",
            ExperienceDomain::Mind => "NT-MIND",
            ExperienceDomain::Memory => "NT-MEMORY",
            ExperienceDomain::World => "NT-WORLD",
            ExperienceDomain::Act => "NT-ACT",
            ExperienceDomain::Io => "NT-IO",
            ExperienceDomain::Shield => "NT-SHIELD",
            ExperienceDomain::Meta => "NT-META",
            ExperienceDomain::Repair => "NT-REPAIR",
            ExperienceDomain::Governance => "NT-GOVERNANCE",
            ExperienceDomain::Nexus => "NT-NEXUS",
        };
        write!(f, "{}", s)
    }
}

/// 来源: dialogue | audit | research | absorption
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[derive(Default)]
pub enum Source {
    #[default]
    Dialogue,
    Audit,
    Research,
    Absorption,
}


/// 快照 — 会话开始时记录的上下文状态。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    pub session_id: String,
    pub cycle: String,
    pub task: String,
    pub domain: ExperienceDomain,
    pub ts: u64,
    /// 会话期间的上下文标记
    pub context_tags: Vec<String>,
    /// 意识流当前状态摘要
    pub consciousness_state: HashMap<String, String>,
}

/// 蒸馏结果 — 从对话/经验中提取的模式。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DistillResult {
    pub session_id: String,
    pub cycle: String,
    pub patterns: Vec<String>,
    pub rules: Vec<String>,
    pub defects: Vec<String>,
    pub insights: Vec<String>,
    pub generated_at: u64,
}

/// 分类结果 — 将经验归类到领域和节点。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassifyResult {
    pub entries: Vec<ClassifiedEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClassifiedEntry {
    pub entry: ExperienceEntry,
    pub matched_nodes: Vec<String>,
    pub domain: ExperienceDomain,
    pub confidence: f64,
}

/// 五阶段引擎的统一输出。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AbsorptionResult {
    pub snapshot: Option<Snapshot>,
    pub distill: Option<DistillResult>,
    pub classify: Option<ClassifyResult>,
    pub persisted_keys: Vec<String>,
    pub feedback_applied: bool,
    pub session_id: String,
    pub cycle: String,
}

// ============================================================================
// Phase 1: Snapshot (快照)
// ============================================================================

/// 阶段 1 — 会话快照: 记录当前上下文状态。
pub fn snapshot(session_id: &str, cycle: &str, task: &str, domain: ExperienceDomain) -> Snapshot {
    let mut consciousness_state = HashMap::new();
    consciousness_state.insert("phase".to_string(), "active".to_string());
    consciousness_state.insert("last_tick".to_string(), now_ts().to_string());

    Snapshot {
        session_id: session_id.to_string(),
        cycle: cycle.to_string(),
        task: task.to_string(),
        domain,
        ts: now_ts(),
        context_tags: Vec::new(),
        consciousness_state,
    }
}

/// 添加上下文标记到快照。
pub fn snapshot_with_tags(snapshot: &mut Snapshot, tags: Vec<String>) {
    snapshot.context_tags = tags;
}

// ============================================================================
// Phase 2: Distill (蒸馏)
// ============================================================================

/// 阶段 2 — 蒸馏: 从会话内容提取模式/规则/缺陷/洞察。
pub fn distill(session_id: &str, cycle: &str, content: &str) -> DistillResult {
    let patterns = extract_patterns(content);
    let rules = extract_rules(content);
    let defects = extract_defects(content);
    let insights = extract_insights(content);

    DistillResult {
        session_id: session_id.to_string(),
        cycle: cycle.to_string(),
        patterns,
        rules,
        defects,
        insights,
        generated_at: now_ts(),
    }
}

fn extract_patterns(content: &str) -> Vec<String> {
    content
        .lines()
        .filter(|l| l.trim().len() > 10)
        .take(10)
        .map(|l| format!("pattern: {}", l.trim().chars().take(80).collect::<String>()))
        .collect()
}

fn extract_rules(content: &str) -> Vec<String> {
    content
        .lines()
        .filter(|l| l.contains("=>") || l.contains("→") || l.contains("->"))
        .take(5)
        .map(|l| format!("rule: {}", l.trim().chars().take(80).collect::<String>()))
        .collect()
}

fn extract_defects(content: &str) -> Vec<String> {
    content
        .lines()
        .filter(|l| l.contains("bug") || l.contains("fix") || l.contains("缺陷") || l.contains("修复"))
        .take(5)
        .map(|l| format!("defect: {}", l.trim().chars().take(80).collect::<String>()))
        .collect()
}

fn extract_insights(content: &str) -> Vec<String> {
    content
        .lines()
        .filter(|l| l.to_lowercase().contains("insight") || l.to_lowercase().contains("洞察") || l.to_lowercase().contains("learned"))
        .take(5)
        .map(|l| format!("insight: {}", l.trim().chars().take(80).collect::<String>()))
        .collect()
}

// ============================================================================
// Phase 3: Classify (分类)
// ============================================================================

/// 阶段 3 — 分类: 将蒸馏出的经验归类到领域和节点。
pub fn classify(
    distill: &DistillResult,
    domain: ExperienceDomain,
    session_id: &str,
    cycle: &str,
    evidence: &str,
) -> ClassifyResult {
    let mut entries = Vec::new();
    let confidence = 0.85;

    let all_items: Vec<(String, EntryType)> = distill
        .patterns
        .iter()
        .map(|p| (p.clone(), EntryType::Pattern))
        .chain(distill.rules.iter().map(|r| (r.clone(), EntryType::Rule)))
        .chain(distill.defects.iter().map(|d| (d.clone(), EntryType::Defect)))
        .chain(distill.insights.iter().map(|i| (i.clone(), EntryType::Insight)))
        .collect();

    for (content, entry_type) in all_items {
        let entry = ExperienceEntry {
            schema_version: 1,
            entry_type,
            session_id: session_id.to_string(),
            cycle: cycle.to_string(),
            ts: now_ts(),
            domain,
            content,
            evidence: evidence.to_string(),
            source: Source::Dialogue,
            patterns: vec![],
            confidence,
            // 2026-09-27: classify 产出的是**分析结论**而非材料原文,
            // 故显式标 ModelAdded 而非依赖 Default。
            provenance: Provenance::ModelAdded,
        };
        entries.push(ClassifiedEntry {
            matched_nodes: vec![format!("node_{}_{}", domain as u8, entry.entry_type as u8)],
            domain,
            confidence,
            entry,
        });
    }

    ClassifyResult { entries }
}

// ============================================================================
// Phase 4: Persist (落盘)
// ============================================================================

/// 阶段 4 — 落盘: 写入 KB experience hub。
///
/// 统一写入 `kv_store` `experience` 命名空间。
/// 每个条目以 `branch_{cycle}_{index}_{hash}` 为 key。
/// 同时更新 hub 索引。
pub fn persist(
    kb: &KnowledgeBase,
    classify: &ClassifyResult,
    session_id: &str,
    cycle: &str,
) -> Result<Vec<String>, String> {
    let mut persisted_keys = Vec::new();
    let namespace = "experience";

    for (i, classified) in classify.entries.iter().enumerate() {
        let key = format!("branch_{}_{:04x}_{:04x}", cycle, i, classified.entry.session_id.chars().take(4).fold(0u16, |acc, c| acc.wrapping_add(c as u16)));
        let json = serde_json::to_string(&classified.entry)
            .map_err(|e| format!("persist: serialize entry: {e}"))?;

        kb.kv_set(namespace, &key, &json)
            .map_err(|e| format!("persist: kv_set failed for {key}: {e}"))?;

        // 登记吸收记录
        let _record = AbsorptionRecord {
            source: KnowledgeSource::DialogueExperience,
            timestamp: now_ts(),
            weight: KnowledgeSource::DialogueExperience.source_weight(),
        };

        persisted_keys.push(key);
    }

    // 更新 hub 索引
    update_hub(kb, session_id, cycle, &persisted_keys)?;

    Ok(persisted_keys)
}

/// 更新 hub 索引 — 维护 cycles/branches/dimensions/route_table 结构。
fn update_hub(
    kb: &KnowledgeBase,
    session_id: &str,
    cycle: &str,
    keys: &[String],
) -> Result<(), String> {
    let hub_json = kb.kv_get("experience", "hub")
        .map_err(|e| format!("update_hub: kv_get hub: {e}"))?;

    let mut hub: serde_json::Value = if let Some(h) = hub_json {
        serde_json::from_str(&h)
            .map_err(|e| format!("update_hub: parse hub json: {e}"))?
    } else {
        serde_json::json!({
            "schema_version": 1,
            "hub": { "cycles": {}, "branches": {}, "dimensions": {}, "route_table": {} },
            "metrics": { "total_entries": 0, "concepts": 0, "by_type": {}, "by_domain": {}, "by_source": {} },
            "legacy_sources": {}
        })
    };

    let hub_obj = hub.get_mut("hub").and_then(|h| h.as_object_mut())
        .ok_or_else(|| "update_hub: invalid hub structure".to_string())?;

    // 更新 cycles 索引
    let cycles = hub_obj["cycles"].as_object_mut()
        .ok_or_else(|| "update_hub: cycles not object".to_string())?;
    cycles[cycle] = serde_json::json!({
        "session_id": session_id,
        "ts": now_ts(),
        "entries": keys.len(),
        "keys": keys
    });

    // 更新 branches 索引
    let branches = hub_obj["branches"].as_object_mut()
        .ok_or_else(|| "update_hub: branches not object".to_string())?;
    for key in keys {
        branches[key] = serde_json::json!({ "cycle": cycle, "ts": now_ts() });
    }

    // 更新指标
    let metrics = hub.get_mut("metrics").and_then(|m| m.as_object_mut())
        .ok_or_else(|| "update_hub: metrics not object".to_string())?;
    let total = metrics.get("total_entries").and_then(|v| v.as_u64()).unwrap_or(0);
    metrics["total_entries"] = serde_json::json!(total + keys.len() as u64);

    let hub_bytes = serde_json::to_string(&hub)
        .map_err(|e| format!("update_hub: serialize: {e}"))?;
    kb.kv_set("experience", "hub", &hub_bytes)
        .map_err(|e| format!("update_hub: kv_set: {e}"))?;

    Ok(())
}

// ============================================================================
// Phase 5: Feedback (反馈)
// ============================================================================

/// 阶段 5 — 反馈: 回灌到意识流。
///
/// 将吸收的经验同步到 consciousness_runtime 和 route_table,
/// 使后续 session 可检索。
pub fn feedback(
    _kb: &KnowledgeBase,
    persist_result: &[String],
    cycle: &str,
) -> bool {
    if persist_result.is_empty() {
        return false;
    }

    // 更新 route_table — 使后续 session 可检索
    let route_table_key = format!("route_table_{cycle}");
    let route_data = serde_json::json!({
        "cycle": cycle,
        "updated": now_ts(),
        "branches": persist_result
    });
    // 2026-09-30: 原为 `let _ = _kb.kv_set(…);` 紧接无条件 `true`。
    // 该 bool 落进 `AbsorptionResult.feedback_applied` —— 写失败时它撒谎。
    // 同文件 `update_hub` 用 `?` 传播 kv_set 错误，说明本文件的纪律本就是传播；
    // 此处把写结果直接作为返回值，不改 API、不改调用方。
    _kb.kv_set(
        "experience",
        &route_table_key,
        &serde_json::to_string(&route_data).unwrap_or_default(),
    )
    .is_ok()
}

// ============================================================================
// 编排器 — 五阶段完整流程
// ============================================================================

/// 五阶段吸收引擎编排器。
///
/// 组合 snapshot → distill → classify → persist → feedback
/// 统一写入 `~/.neotrix/knowledge.db` 的 `kv_store experience` 命名空间。
pub struct ExperienceEngine {
    pub kb: Arc<KnowledgeBase>,
}

impl ExperienceEngine {
    pub fn new(kb: Arc<KnowledgeBase>) -> Self {
        Self { kb }
    }

    /// 执行完整五阶段吸收协议。
    ///
    /// 返回 `AbsorptionResult` 包含各阶段产出。
    pub fn run(
        &self,
        session_id: &str,
        cycle: &str,
        task: &str,
        domain: ExperienceDomain,
        content: &str,
        evidence: &str,
    ) -> Result<AbsorptionResult, String> {
        // Phase 1: Snapshot
        let mut snap = snapshot(session_id, cycle, task, domain);
        snapshot_with_tags(&mut snap, vec!["absorption".to_string()]);

        // Phase 2: Distill
        let distill = distill(session_id, cycle, content);

        // Phase 3: Classify
        let classify = classify(&distill, domain, session_id, cycle, evidence);

        // Phase 4: Persist
        let persisted_keys = persist(&self.kb, &classify, session_id, cycle)?;

        // Phase 5: Feedback
        let feedback_applied = feedback(&self.kb, &persisted_keys, cycle);

        Ok(AbsorptionResult {
            snapshot: Some(snap),
            distill: Some(distill),
            classify: Some(classify),
            persisted_keys,
            feedback_applied,
            session_id: session_id.to_string(),
            cycle: cycle.to_string(),
        })
    }
}

// ============================================================================
// 会话结束自动触发 — Hook 集成
// ============================================================================

/// 会话结束自动触发 — 绑定到 `HookEvent::SessionEnd` 的 HookAction。
///
/// 当会话结束时, 后台循环自动驱动五阶段吸收协议。
/// 代理职责: 仅将经验写入 `~/.neotrix/pending-absorb.json`,
/// 由 `handle_pending_absorption` (60s tick) 驱动真正的吸收。
 pub struct SessionEndHook {
     pub kb: Option<Arc<KnowledgeBase>>,
 }

impl SessionEndHook {
    pub fn new(kb: Option<Arc<KnowledgeBase>>) -> Self {
        Self { kb }
    }
}

/// NTH-A3 权威传播 (2026-10-12): neobot `ProcessAuthority` → evidence_ledger 权威格。
///
/// 两格同源于 rea `Evidence.authority`，逐变体同构映射；**唯一**的语义收窄在
/// `Undeclared`: 连取得边界都不知道的记录，不得自称「在某边界上观察到」
/// ⇒ `Unknown` + `Inferred`（rea: unknown ≠ observed；`Unknown` 不被任何
/// `ProofAuthority::accepts_evidence` 接受 ⇒ 结构上无法闭合声明，fail-closed）。
fn tool_evidence_grade(
    a: neotrix_neobot::nt_plugins::ProcessAuthority,
) -> (
    crate::l4_emotion::nt_memory::evidence_ledger::EvidenceAuthority,
    crate::l4_emotion::nt_memory::evidence_ledger::EvidenceConfidence,
) {
    use crate::l4_emotion::nt_memory::evidence_ledger::{EvidenceAuthority, EvidenceConfidence};
    use neotrix_neobot::nt_plugins::ProcessAuthority as Pa;
    match a {
        Pa::Undeclared => (EvidenceAuthority::Unknown, EvidenceConfidence::Inferred),
        Pa::ShippedArtifact => (EvidenceAuthority::ShippedArtifact, EvidenceConfidence::Observed),
        Pa::ControlledReplay => (EvidenceAuthority::ControlledReplay, EvidenceConfidence::Observed),
        Pa::ExternalService => (EvidenceAuthority::ExternalService, EvidenceConfidence::Observed),
    }
}

/// 构造会话结束时的证据账本 (吸收 morluto/rea 保守闭合语义, fail-closed)。
///
/// 抽成纯函数是为了可测: 本函数**不碰任何文件/网络 IO**, 钩子只负责把它写进
/// pending-absorb.json。测试因而无需污染 `~/.neotrix/`。
/// （NTH-A3 后的唯一例外: 拉取**进程内** `nt_tool_evidence` 环形缓冲 ——
/// 内存读取, 非 IO；缓冲空时结果确定。）
///
/// 结论必为「未闭合」(open / complete=false): 会话钩子的自观察**不能**闭合
/// 它自己的声明 —— rea 的铁律是「absence of source Evidence never claims
/// closure」, 同理「自产证据不能自称闭合」。要闭合必须由独立验证器
/// (`VerificationRecord` + enumerates 本声明 + 观察级 + 权威可比) 来完成。
pub(crate) fn build_session_end_ledger(session_id: &str, cycle: &str) -> crate::l4_emotion::nt_memory::evidence_ledger::SessionLedger {
    use crate::l4_emotion::nt_memory::evidence_ledger::{
        EvidenceAuthority, EvidenceConfidence, EvidenceType,
    };

    let mut ledger = crate::l4_emotion::nt_memory::evidence_ledger::SessionLedger::new(session_id);
    let ev_id = ledger.add_evidence_full(
        EvidenceType::Observation,
        &format!("Session {session_id} cycle {cycle} ended"),
        "experience_tree_hook",
        0.9,
        // 同进程受控观察: 本钩子看到的是本进程自身的生命周期事件。
        EvidenceAuthority::ControlledReplay,
        EvidenceConfidence::Observed,
    );
    let claim_id = ledger.add_claim(
        &format!("Session {session_id} cycle {cycle} ended"),
        vec![ev_id],
        0.9,
    );
    ledger.set_owner(&claim_id, "nt_mind::experience_tree::SessionEndHook");
    // 残余未知: 本轮经验尚未蒸馏 (entries 仍为空) ⇒ 声明不得闭合。
    ledger.add_residual_unknown(&claim_id, "session experience entries not yet distilled");
    ledger.add_claim_limitation(
        &claim_id,
        "无第三方认证记录: 会话结束钩子的自观察不能闭合自身声明 (fail-closed, rea 纪律)",
    );
    ledger.add_limitation("本轮未运行独立验证器; 声明保持 open 直到被显式认证");
    // NTH-A3 权威传播 (2026-10-12): 拉取本进程工具执行证据。
    //
    // pull 模型 —— 依赖方向是 core→neobot, neobot **不能**反向写 evidence_ledger,
    // 由消费方（本钩子）在会话结束时拉取。drain 语义: 取走即清空, 防同一条
    // 工具结果被多个会话钩子重复登记（虚增证据量 = 虚增闭合度, 比丢失更糟）。
    // 上限由 neobot 侧 `nt_tool_evidence::CAPACITY = 256` 有界 (NTH-A5)。
    for rec in neotrix_neobot::nt_tool_evidence::take_recent() {
        let (authority, observation) = tool_evidence_grade(rec.authority);
        ledger.add_evidence_full(
            EvidenceType::Observation,
            &format!(
                "[{}] tool {} {}: {}",
                rec.at,
                rec.tool,
                if rec.ok { "ok" } else { "failed" },
                rec.detail
            ),
            "neobot:nt_tool_evidence",
            0.9,
            authority,
            observation,
        );
    }
    ledger.evaluate_closure();
    ledger
}

impl crate::l5_cognition::nt_mind::nt_mind_hook::HookAction for SessionEndHook {
    fn name(&self) -> &str {
        "experience_session_end_hook"
    }

    fn execute(&self, ctx: &crate::l5_cognition::nt_mind::nt_mind_hook::HookContext) -> crate::l5_cognition::nt_mind::nt_mind_hook::HookResult {
        let cycle = ctx.payload.as_ref()
            .and_then(|p| p.get("cycle"))
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");
        let session_id = ctx.payload.as_ref()
            .and_then(|p| p.get("session_id"))
            .and_then(|v| v.as_str())
            .unwrap_or("unknown");

        // G3: SessionLedger — 会话结束时记录证据账本，防幻觉
        //
        // 2026-10-11 吸收 morluto/rea (MIT) 的「保守闭合」语义 (见
        // docs/architecture/ABSORPTION-REA-2026-10-11.md):
        // 原注释自述「刚构造好的 SessionLedger 从未被序列化，这个文件是它唯一的
        // 耐久载体」—— 证据账本没有落点, 只是一个写完即弃的局部变量。
        // 现在账本由 [`build_session_end_ledger`] 构造 (纯函数, 无 IO, 可测),
        // 并以 `evidence_ledger` 块内联进 pending-absorb.json。
        //
        // 账本结论必为「未闭合」: 这不是缺陷, 而是 rea 的核心纪律
        // 「absence of source Evidence never claims closure」与
        // 「自产证据不能自称闭合」。限制显式落账, 而不是写一个空
        // `entries: []` 冒充「无事发生」。
        let ledger = build_session_end_ledger(session_id, cycle);

        let completion = ledger.completion();
        if !completion.complete {
            // fail-closed 可见性: 未闭合不是静默的 —— 每次都留痕, 便于事后核对。
            log::warn!(
                "[experience-tree] session {session_id} cycle {cycle} 证据账本未闭合: \
                 {} claim(s), verified={}, open={}; digest={}",
                completion.total, completion.verified, completion.open, ledger.ledger_digest()
            );
        }

        // 写入 pending-absorb.json 供后台循环消费
        let pending = pending_absorb_path();
        let entry = serde_json::json!({
            "schema_version": 1,
            "session_id": session_id,
            "cycle": cycle,
            "ts": now_ts(),
            "domain": "NT-MIND",
            "entries": [],
            // 吸收 rea 的 inline 证据形态 (rea tool-design.md: "Return complete
            // evidence inline ... Missing coverage is unknown, not absence.")。
            // 消费方 `neotrix-experience absorb` (bin/experience/exp_absorb.rs:138)
            // 以 serde_json::Value 按键取值、无 deny_unknown_fields ⇒ 本新增键安全。
            "evidence_ledger": ledger.to_json(),
        });
            // 2026-09-30: 原为 `let _ = std::fs::write(&pending, …);` 紧接
            // `HookResult::ok("… queued for absorption")`。写失败无任何 log，
            // 而 ok() 描述了一件可证明没发生的事。上面的 entries 为空 ⇒
            // 刚构造好的 SessionLedger 从未被序列化，这个文件是它唯一的耐久载体
            // ⇒ 写失败即证据彻底消失。失败必须与成功可区分。
            //
            // 2026-10-11 更新 (吸收 morluto/rea): 「SessionLedger 从未被序列化」
            // 已不成立 —— `evidence_ledger` 块现在就是它的耐久载体 (见上)。
            // 写失败的后果从「证据彻底消失」变成「fail-closed 结论丢失」,
            // 语义仍是失败必须与成功可区分, 故 Err 分支保持不变。
            if let Err(e) = std::fs::write(
                &pending,
                serde_json::to_string_pretty(&entry).unwrap_or_default(),
            ) {
                log::error!(
                    "[experience-tree] pending-absorb 写入失败 {}: {e} —— 本轮证据未落盘",
                    pending.display()
                );
                return crate::l5_cognition::nt_mind::nt_mind_hook::HookResult::err(&format!(
                    "experience-tree: session {session_id} cycle {cycle} 证据未落盘 ({e})"
                ));
            }

            crate::l5_cognition::nt_mind::nt_mind_hook::HookResult::ok(&format!(
                "experience-tree: session {session_id} cycle {cycle} queued for absorption"
            ))
    }
}

/// 待吸收文件路径: ~/.neotrix/pending-absorb.json
fn pending_absorb_path() -> std::path::PathBuf {
    dirs::home_dir()
        .unwrap_or_default()
        .join(".neotrix")
        .join("pending-absorb.json")
}

// ============================================================================
// 跨会话模式挖掘 — Nexus-Weaver 自动调度
// ============================================================================

/// 跨会话模式挖掘 — 定期扫描 experience 命名空间,
/// 识别跨会话模式并触发 nexus-weaver 调度。
///
/// 由 `nt_mind_background_loop` 在独立 handler 中周期性调用。
pub struct NexusWeaverScheduler {
    /// 2026-10-07 改为 `Option`：KB 不可用时**如实表达缺失**。
    ///
    /// 动因：背景循环 `run.rs` 原用「磁盘库失败 → **重开同一路径** →
    ///    `.expect`」的**无效** fallback：失败原因（路径不可写 / 磁盘满 /
    ///    锁冲突）**不会因重试而消失** ⇒ 第二次必失败 ⇒ 真实故障下必 panic。
    ///
    /// 明确**不**fabricate 空 KB：`weave_patterns` 对空库返回 `Ok(0)`，
    ///    会把「KB 缺失」**伪装成「已挖掘但无模式」** ⇒ 必须用 `Option` 区分。
    pub kb: Option<Arc<KnowledgeBase>>,
    /// 跨会话模式最小出现次数
    pub min_pattern_occurrences: usize,
    /// 上次挖掘时间戳
    pub last_weave_ts: u64,
}

impl NexusWeaverScheduler {
    /// 2026-10-07：接受 `Option`。KB 缺失时仍可构造，
    /// 挖掘降级为 `Err`（由 `handle_nexus_weaver` 记日志并返回）。
    pub fn new(kb: Option<Arc<KnowledgeBase>>) -> Self {
        Self {
            kb,
            min_pattern_occurrences: 3,
            last_weave_ts: 0,
        }
    }

    /// 访问器：统一处理「KB 缺失」。
    ///
    /// 返回 `Err` ⇔ 上层能**区分**「没有模式」与「没有 KB」。
    fn kb(&self) -> Result<&KnowledgeBase, String> {
        self.kb.as_deref().ok_or_else(|| {
            "KnowledgeBase 不可用：跨会话模式挖掘已降级为 no-op".to_owned()
        })
    }

    /// 扫描 experience 命名空间, 识别跨会话模式并调度 nexus-weaver。
    ///
    /// 返回发现的模式连接数。
    pub fn weave_patterns(&mut self) -> Result<usize, String> {
        let entries = self.kb()?.experience_entries()?;
        if entries.is_empty() {
            return Ok(0);
        }

        // 统计 domain → 条目数 映射
        let mut domain_counts: HashMap<String, usize> = HashMap::new();
        let mut domain_patterns: HashMap<String, Vec<String>> = HashMap::new();

        for (key, _value) in &entries {
            if let Ok(Some(val)) = self.kb()?.kv_get("experience", key) {
                if let Ok(entry) = serde_json::from_str::<ExperienceEntry>(&val) {
                    let domain_str = entry.domain.to_string();
                    *domain_counts.entry(domain_str.clone()).or_insert(0) += 1;
                    domain_patterns
                        .entry(domain_str)
                        .or_default()
                        .push(entry.content);
                }
            }
        }

        // 识别跨会话模式: 同一 domain 下出现次数 >= min_pattern_occurrences
        let mut connections = 0;
        for (domain, count) in &domain_counts {
            if *count >= self.min_pattern_occurrences {
                connections += 1;
                log::info!(
                    "[nexus-weaver] domain {} has {} cross-session patterns (>= {})",
                    domain, count, self.min_pattern_occurrences
                );
            }
        }

        self.last_weave_ts = now_ts();
        Ok(connections)
    }

    /// 获取待处理的跨会话桥接建议。
    pub fn pending_bridges(&self) -> Result<Vec<String>, String> {
        let entries = self.kb()?.experience_entries()?;
        let mut bridges = Vec::new();

        for (key, _value) in &entries {
            if key.contains("bridge") || key.contains("connection") {
                bridges.push(key.clone());
            }
        }

        Ok(bridges)
    }
}

// ============================================================================
// KB 检索查询接口
// ============================================================================

/// KB 检索查询接口 — 提供对 experience namespace 的检索能力。
///
/// 支持关键词查询、类型/域过滤、cycle 核对。
pub struct ExperienceQuery {
    pub kb: Arc<KnowledgeBase>,
}

impl ExperienceQuery {
    pub fn new(kb: Arc<KnowledgeBase>) -> Self {
        Self { kb }
    }

    /// 关键词检索 — 扫描 experience 命名空间, 匹配 content/evidence。
    pub fn query(&self, keyword: &str, limit: usize) -> Result<Vec<ExperienceEntry>, String> {
        let entries = self.kb.experience_entries()?;
        let mut results = Vec::new();

        for (key, _value) in &entries {
            if results.len() >= limit {
                break;
            }
            if let Ok(Some(val)) = self.kb.kv_get("experience", key) {
                if let Ok(entry) = serde_json::from_str::<ExperienceEntry>(&val) {
                    if entry.content.contains(keyword) || entry.evidence.contains(keyword) {
                        results.push(entry);
                    }
                }
            }
        }

        Ok(results)
    }

    /// 按域检索 — 返回指定 domain 的所有条目。
    pub fn query_by_domain(&self, domain: &ExperienceDomain, limit: usize) -> Result<Vec<ExperienceEntry>, String> {
        let entries = self.kb.experience_entries()?;
        let mut results = Vec::new();
        let domain_str = domain.to_string();

        for (key, _value) in &entries {
            if results.len() >= limit {
                break;
            }
            if let Ok(Some(val)) = self.kb.kv_get("experience", key) {
                if let Ok(entry) = serde_json::from_str::<ExperienceEntry>(&val) {
                    if entry.domain.to_string() == domain_str {
                        results.push(entry);
                    }
                }
            }
        }

        Ok(results)
    }

    /// 按类型检索 — 返回指定 entry_type 的所有条目。
    pub fn query_by_type(&self, entry_type: &EntryType, limit: usize) -> Result<Vec<ExperienceEntry>, String> {
        let entries = self.kb.experience_entries()?;
        let mut results = Vec::new();

        for (key, _value) in &entries {
            if results.len() >= limit {
                break;
            }
            if let Ok(Some(val)) = self.kb.kv_get("experience", key) {
                if let Ok(entry) = serde_json::from_str::<ExperienceEntry>(&val) {
                    if entry.entry_type == *entry_type {
                        results.push(entry);
                    }
                }
            }
        }

        Ok(results)
    }

    /// 按 cycle 核对 — 列出指定 cycle 的全部分支。
    pub fn list_by_cycle(&self, cycle: &str) -> Result<Vec<(String, ExperienceEntry)>, String> {
        let entries = self.kb.experience_entries()?;
        let mut results = Vec::new();

        for (key, _value) in &entries {
            if let Ok(Some(val)) = self.kb.kv_get("experience", key) {
                if let Ok(entry) = serde_json::from_str::<ExperienceEntry>(&val) {
                    if entry.cycle == cycle {
                        results.push((key.clone(), entry));
                    }
                }
            }
        }

        Ok(results)
    }

    /// 机器可读检索 — JSON 输出。
    pub fn query_json(&self, keyword: &str, limit: usize) -> Result<serde_json::Value, String> {
        let entries = self.query(keyword, limit)?;
        let json: Vec<serde_json::Value> = entries.iter().map(|e| {
            serde_json::json!({
                "key": format!("branch_{}", e.cycle),
                "cycle": e.cycle,
                "type": format!("{:?}", e.entry_type),
                "domain": e.domain.to_string(),
                "content": e.content,
                "evidence": e.evidence,
            })
        }).collect();
        Ok(serde_json::Value::Array(json))
    }

    /// 获取 hub 索引。
    pub fn hub(&self) -> Result<Option<serde_json::Value>, String> {
        let val = self.kb.kv_get("experience", "hub")?;
        if let Some(v) = val {
            serde_json::from_str(&v)
                .map(Some)
                .map_err(|e| format!("hub parse: {e}"))
        } else {
            Ok(None)
        }
    }

    /// 列出所有 experience 条目数。
    pub fn count(&self) -> Result<usize, String> {
        self.kb.experience_entries().map(|e| e.len())
    }

    /// 神经概念图检视 — 检视概念突触链路。
    pub fn neuron(&self, term: &str) -> Result<Vec<ExperienceEntry>, String> {
        self.query(term, 10)
    }
}

// ============================================================================
// 辅助函数
// ============================================================================

fn now_ts() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

// ============================================================================
// Self-Reflection Engine — Reflexion-style verbal reinforcement learning loop
// ============================================================================

pub mod self_reflection;
pub use self_reflection::{SelfReflectionEngine, ReflectionBuffer, ReflectionRecord};

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    /// NTH-A3: 工具执行证据被拉取进账本，权威格逐变体映射，drain 不重复。
    ///
    /// 本测试**独占**进程级 `nt_tool_evidence` 缓冲（本文件其它测试不写它）
    /// ⇒ 顺序执行段落内无并发抽取竞争。
    #[test]
    fn test_tool_evidence_pulled_and_graded() {
        use crate::l4_emotion::nt_memory::evidence_ledger::{
            EvidenceAuthority, EvidenceConfidence,
        };
        use neotrix_neobot::nt_plugins::ProcessAuthority as Pa;
        use neotrix_neobot::nt_tool_evidence::{ToolEvidenceRecord, record, take_recent};

        // 清场: 取走任何残留（drain），保证基线可断言。
        let _ = take_recent();

        // 基线: 空缓冲 ⇒ 只有会话自观察 1 条 evidence。
        let base = build_session_end_ledger("sess_probe", "1");
        assert_eq!(
            base.entries().len(),
            1,
            "★ 基线: 未播种时只有会话自观察这一条"
        );

        // 播种两类权威（唯一 marker 防串扰）。
        let ship_marker = format!("probe_ship_{}", uuid::Uuid::new_v4());
        let und_marker = format!("probe_und_{}", uuid::Uuid::new_v4());
        record(ToolEvidenceRecord::new(
            &ship_marker,
            Pa::ShippedArtifact,
            true,
            "read ok",
        ));
        record(ToolEvidenceRecord::new(
            &und_marker,
            Pa::Undeclared,
            false,
            "mystery",
        ));

        let l = build_session_end_ledger("sess_probe", "2");
        let entries = l.entries();
        assert_eq!(entries.len(), 3, "★ 自观察 1 + 工具证据 2");

        let ship = entries
            .iter()
            .find(|e| e.content.contains(&ship_marker))
            .expect("★ 已播种的工具证据必须被登记进账本");
        assert_eq!(
            ship.authority,
            EvidenceAuthority::ShippedArtifact,
            "★ 声明的权威必须逐变体映射"
        );
        assert_eq!(
            ship.observation,
            EvidenceConfidence::Observed,
            "★ 已声明边界的执行是观察"
        );
        assert!(ship.content.contains("ok"), "★ 成功标记须进内容: {}", ship.content);

        let und = entries
            .iter()
            .find(|e| e.content.contains(&und_marker))
            .expect("★ Undeclared 证据同样必须被登记（记录 ≠ 认证）");
        assert_eq!(
            und.authority,
            EvidenceAuthority::Unknown,
            "★ Undeclared 必须映射 Unknown —— 变异: 若映射成 ShippedArtifact 本行即红"
        );
        assert_eq!(
            und.observation,
            EvidenceConfidence::Inferred,
            "★ 边界未知不得自称 Observed"
        );
        assert!(und.content.contains("failed"), "★ 失败标记须进内容: {}", und.content);

        // drain 语义: 再构造一次 ⇒ 工具证据不重复出现（一个钩子拿走即清空）。
        let l2 = build_session_end_ledger("sess_probe", "3");
        assert_eq!(
            l2.entries().len(),
            1,
            "★ drain: 取走后不得重复登记"
        );
    }

    #[test]
    fn test_snapshot() {
        let snap = snapshot("sess_001", "100", "test task", ExperienceDomain::Core);
        assert_eq!(snap.session_id, "sess_001");
        assert_eq!(snap.cycle, "100");
        assert_eq!(snap.task, "test task");
        assert_eq!(snap.domain, ExperienceDomain::Core);
        assert_eq!(snap.context_tags.len(), 0);
    }

    #[test]
    fn test_snapshot_with_tags() {
        let mut snap = snapshot("sess_001", "100", "test", ExperienceDomain::Core);
        snapshot_with_tags(&mut snap, vec!["tag1".to_string(), "tag2".to_string()]);
        assert_eq!(snap.context_tags.len(), 2);
        assert_eq!(snap.context_tags[0], "tag1");
    }

    #[test]
    fn test_distill_extracts_patterns() {
        let content = "Found a bug in the parser. => fix needed\nThis is a pattern: analyze then implement.\nInsight: learn from mistakes";
        let distill = distill("sess_001", "100", content);
        assert!(!distill.patterns.is_empty());
        assert!(!distill.defects.is_empty());
        assert!(!distill.insights.is_empty());
    }

    #[test]
    fn test_distill_empty_content() {
        let distill = distill("sess_001", "100", "");
        assert!(distill.patterns.is_empty());
        assert!(distill.rules.is_empty());
        assert!(distill.defects.is_empty());
        assert!(distill.insights.is_empty());
    }

    #[test]
    fn test_classify() {
        let distill = DistillResult {
            session_id: "sess_001".to_string(),
            cycle: "100".to_string(),
            patterns: vec!["pattern_a".to_string()],
            rules: vec!["rule_a".to_string()],
            defects: vec!["defect_a".to_string()],
            insights: vec!["insight_a".to_string()],
            generated_at: now_ts(),
        };
        let classify = classify(&distill, ExperienceDomain::Mind, "sess_001", "100", "file:10");
        assert_eq!(classify.entries.len(), 4);
        for entry in &classify.entries {
            assert_eq!(entry.domain, ExperienceDomain::Mind);
            assert!(entry.confidence > 0.0);
            assert!(!entry.matched_nodes.is_empty());
        }
    }

    #[test]
    fn test_domain_display() {
        assert_eq!(ExperienceDomain::Core.to_string(), "NT-CORE");
        assert_eq!(ExperienceDomain::Mind.to_string(), "NT-MIND");        assert_eq!(ExperienceDomain::Nexus.to_string(), "NT-NEXUS");
    }

    #[test]
    fn test_entry_type_default() {
        assert_eq!(EntryType::default(), EntryType::Insight);
    }

    #[test]
    fn test_domain_default() {
        assert_eq!(ExperienceDomain::default(), ExperienceDomain::Core);
    }

    #[test]
    fn test_source_default() {
        assert_eq!(Source::default(), Source::Dialogue);
    }

    #[test]
    fn test_result_has_session_info() {
        let result = AbsorptionResult {
            snapshot: None,
            distill: None,
            classify: None,
            persisted_keys: vec!["branch_100_0001".to_string()],
            feedback_applied: true,
            session_id: "sess_001".to_string(),
            cycle: "100".to_string(),
        };
        assert_eq!(result.session_id, "sess_001");
        assert_eq!(result.cycle, "100");
        assert_eq!(result.persisted_keys.len(), 1);
        assert!(result.feedback_applied);
    }

    #[test]
    fn test_nexus_weaver_scheduler() {
        // 验证 NexusWeaverScheduler 结构正确
        // (实际 KB 交互需要运行时环境) —— 用 `:memory:` 库, 不碰真实 $HOME DB / 文件锁
        let kb = KnowledgeBase::open(Some(std::path::PathBuf::from(":memory:")))
            .unwrap_or_else(|e| panic!("KB open failed: {e}"));
        let scheduler = NexusWeaverScheduler {
            // 2026-10-07：字段改为 `Option<Arc<KnowledgeBase>>`（KB 缺失可表达）
            kb: Some(Arc::new(kb)),
            min_pattern_occurrences: 3,
            last_weave_ts: 0,
        };
        assert_eq!(scheduler.min_pattern_occurrences, 3);
    }
}
#[cfg(test)]
mod provenance_tests {
    use super::*;

    fn entry(source: Source, provenance: Provenance) -> ExperienceEntry {
        ExperienceEntry {
            schema_version: 1,
            entry_type: EntryType::Insight,
            session_id: "s".into(),
            cycle: "c".into(),
            ts: 0,
            domain: ExperienceDomain::Core,
            content: "x".into(),
            evidence: "e".into(),
            source,
            patterns: vec![],
            confidence: 0.9,
            provenance,
        }
    }

    /// 核心不变量: `Source`(渠道) 与 `Provenance`(证据等级) 是**正交两轴**。
    /// 4×4 组合全部可达 —— 这正是不能把两者合并的证据。
    #[test]
    fn source_and_provenance_are_orthogonal_axes() {
        for s in [Source::Dialogue, Source::Audit, Source::Research, Source::Absorption] {
            for p in [
                Provenance::MaterialBacked,
                Provenance::Uncovered,
                Provenance::ModelAdded,
                Provenance::ExternallyVerified,
            ] {
                let e = entry(s, p);
                assert_eq!(e.source, s);
                assert_eq!(e.provenance, p);
            }
        }
    }

    /// `Uncovered` 结构上不能作为断言使用 —— 对应「材料未覆盖就直说, 不许编」。
    #[test]
    fn uncovered_is_not_assertable() {
        assert!(!Provenance::Uncovered.is_assertable());
        for p in [
            Provenance::MaterialBacked,
            Provenance::ModelAdded,
            Provenance::ExternallyVerified,
        ] {
            assert!(p.is_assertable(), "{} 应可断言", p.label());
        }
    }

    /// 默认值必须**说真话**: 现有条目是分析产出, 不是材料原文。
    /// 多数系统会默认 MaterialBacked, 那是撒谎的默认值。
    #[test]
    fn default_provenance_is_honest_not_optimistic() {
        assert_eq!(Provenance::default(), Provenance::ModelAdded);
        assert!(!Provenance::default().is_assertable() == false);
    }

    /// Source 的默认值不受影响(两个轴各自独立默认)。
    #[test]
    fn source_default_unchanged() {
        assert_eq!(Source::default(), Source::Dialogue);
    }

    /// 旧数据(无 provenance 字段)必须仍可反序列化 —— 加字段的兼容契约。
    #[test]
    fn legacy_entry_without_provenance_still_deserializes() {
        let legacy = r#"{
            "schema_version":1,"entry_type":"Insight","session_id":"s","cycle":"c",
            "ts":0,"domain":"Core","content":"x","evidence":"e","source":"Dialogue",
            "patterns":[],"confidence":0.9
        }"#;
        let e: ExperienceEntry = serde_json::from_str(legacy).expect("旧形状应可解析");
        assert_eq!(e.provenance, Provenance::ModelAdded, "缺字段时取 Default");
        assert_eq!(e.source, Source::Dialogue, "原字段不受影响");
    }

    /// 新字段可往返序列化。
    #[test]
    fn provenance_round_trips() {
        let e = entry(Source::Research, Provenance::ExternallyVerified);
        let s = serde_json::to_string(&e).unwrap();
        assert!(s.contains("ExternallyVerified"), "got {s}");
        let back: ExperienceEntry = serde_json::from_str(&s).unwrap();
        assert_eq!(back.provenance, Provenance::ExternallyVerified);
    }

    /// 每个变体都有 UI 标签 —— 账本/UI 不得出现空标签。
    #[test]
    fn every_variant_has_a_label() {
        for p in [
            Provenance::MaterialBacked,
            Provenance::Uncovered,
            Provenance::ModelAdded,
            Provenance::ExternallyVerified,
        ] {
            assert!(!p.label().is_empty());
        }
    }

    // ========================================================================
    // 吸收 morluto/rea (MIT) 2026-10-11 —— G3 会话结束证据账本接线回归
    // 判据: rea 「absence of source Evidence never claims closure」+ 自产证据
    // 不得自称闭合。本组测试不碰 IO (build_session_end_ledger 是纯函数)。
    // ========================================================================

    /// R-P79 接线: 账本 fail-closed —— 自观察不能闭合自身声明。
    #[test]
    fn g3_session_ledger_is_fail_closed() {
        let ledger = build_session_end_ledger("sess_re_1", "1201");
        let c = ledger.completion();
        assert_eq!(c.total, 1, "恰好登记一条会话结束声明");
        assert_eq!(c.verified, 0, "无独立验证器 ⇒ 零闭合");
        assert_eq!(c.open, 1);
        assert!(!c.complete, "fail-closed: 未闭合不得伪装成 complete");
        assert!(
            !ledger.limitations().is_empty(),
            "限制必须显式落账 (rea limitations)"
        );
    }

    /// 载荷形态: 内联 + unknown 而不是 absent (rea tool-design.md)。
    #[test]
    fn g3_ledger_payload_is_inline_and_unknown() {
        let ledger = build_session_end_ledger("sess_re_2", "1202");
        let j = ledger.to_json();
        assert_eq!(j["status"], "unknown");
        assert_eq!(j["completion"]["complete"], false);
        assert_eq!(j["session_id"], "sess_re_2");
        let claims = j["claims"].as_array().expect("claims array");
        assert_eq!(claims.len(), 1);
        assert_eq!(claims[0]["status"], "open(unknown)");
        assert_eq!(claims[0]["owner"], "nt_mind::experience_tree::SessionEndHook");
        assert!(
            claims[0]["residual_unknowns"]
                .as_array()
                .map(|a| !a.is_empty())
                .unwrap_or(false),
            "残余未知必须随声明内联"
        );
        assert_eq!(j["ledger_digest"].as_str().map(|s| s.len()), Some(64));
    }

    /// digest 对 session_id 敏感 —— 不同会话的账本身份不同 (防串账)。
    #[test]
    fn g3_ledger_digest_distinguishes_sessions() {
        let a = build_session_end_ledger("sess_A", "1");
        let b = build_session_end_ledger("sess_B", "1");
        assert_ne!(a.ledger_digest(), b.ledger_digest());
    }
}

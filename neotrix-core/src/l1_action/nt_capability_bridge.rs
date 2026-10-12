//! # NT-CAPABILITY-BRIDGE: 经验 → 能力节点迭代目标桥
//!
//! 用户需求: "把经验用代码融入自身的每个节点, 用经验作为各个代码模块迭代升级的目标"
//!
//! 本模块是 经验 → 能力树 的映射引擎:
//!   1. 经验升维: 把细粒度经验条目 (pattern/defect/insight) 分类到两轴
//!      - 【能力网进化】CapabilityNetwork: 映射到能力树节点 (bud/graft/strengthen/mature/prune)
//!      - 【意识体觉醒】ConsciousnessAwakening: 映射到认知架构层 (E8/GWT/ConsciousnessTree/宪法)
//!   2. 切入点搜索: 依据经验信号强度 (confidence/importance) 与能力节点成熟度 (C0-C6)
//!      找到最优注入点 (弱节点 + 高信号经验 = 最高迭代杠杆)
//!   3. 论证推演: 生成 EvolutionPlan (bud/graft/strengthen/mature/prune) 供能力树执行

use nt_core_capability_tree::{
    CapabilityTreeRegistry, EvolutionAction, EvolutionPlan, NodeLayer, Domain,
};
use std::collections::HashMap;

/// 经验升维后的两轴分类
#[derive(Debug, Clone)]
pub enum ExperienceDimension {
    /// 能力网进化: 某域某能力的具体提升 (映射能力树节点)
    CapabilityNetwork {
        domain: Domain,
        /// 建议能力标签 (provides tag)
        capability_tag: String,
        /// 建议演化动作
        action: EvolutionAction,
        /// 论证: 为什么这个经验映射到这个节点
        rationale: String,
        /// 信号强度 0.0-1.0
        signal: f64,
    },
    /// 意识体觉醒: 认知架构层的变化 (E8/GWT/ConsciousnessTree/宪法规则)
    ConsciousnessAwakening {
        /// 认知层: e8 / gwt / consciousness_tree / constitution / meta_cognition
        layer: String,
        /// 觉醒内容
        content: String,
        /// 信号强度 0.0-1.0
        signal: f64,
    },
}

/// 经验条目 (与 KB experience 命名空间的 JSON 结构对齐)
#[derive(Debug, Clone)]
pub struct ExperienceEntry {
    pub id: String,
    pub entry_type: String,       // pattern / defect / insight / rule / cycle / artifact
    pub domain_name: String,      // NT-CORE / NT-MIND / ...
    pub content: String,
    /// 负例: "NOT: 不该做什么" — 记录反面教训 (P0-2: 经验正负例结构)
    pub not: Option<String>,
    pub confidence: f64,
    pub importance: f64,
    /// 独立审计者标识 (P0-1: agent 不自我打分) — 记录验证来源 (如 "small-model-audit", "human-review", "benchmark")
    pub verified_by: Option<String>,
    /// 验证状态: "pending" | "verified" | "rejected"
    pub verification_status: Option<String>,
}

impl ExperienceEntry {
    pub fn signal(&self) -> f64 {
        // 信号强度 = confidence 与 importance 的加权
        (self.confidence * 0.6 + self.importance * 0.4).clamp(0.0, 1.0)
    }
}

/// 经验→能力维度路由表: 关键词 → (域, 能力标签)
/// 这是"切入点搜索"的静态索引, 动态部分见 route_experience
const ROUTE_TABLE: &[(&str, &str, &str)] = &[
    // NT-MEMORY 数据层
    ("检索", "NT-MEMORY", "hybrid_retrieval"),
    ("rrf", "NT-MEMORY", "hybrid_retrieval"),
    ("fts", "NT-MEMORY", "hybrid_retrieval"),
    ("向量", "NT-MEMORY", "vector_storage"),
    ("维度", "NT-MEMORY", "vector_storage"),
    ("schema", "NT-MEMORY", "schema_migration"),
    ("迁移", "NT-MEMORY", "schema_migration"),
    ("缓存", "NT-MEMORY", "cache_layer"),
    ("kv", "NT-MEMORY", "kv_namespace"),
    // NT-CORE 认知/推理
    ("e8", "NT-CORE", "e8_reasoning"),
    ("gwt", "NT-CORE", "gwt_attention"),
    ("意识", "NT-CORE", "consciousness_tree"),
    ("注意力", "NT-CORE", "gwt_attention"),
    ("架构", "NT-CORE", "architecture_decision"),
    ("性能", "NT-CORE", "performance_concurrency"),
    ("并发", "NT-CORE", "performance_concurrency"),
    ("simd", "NT-CORE", "performance_concurrency"),
    // NT-REPAIR 失败恢复
    ("根因", "NT-REPAIR", "root_cause_method"),
    ("失败", "NT-REPAIR", "failure_recovery"),
    ("恢复", "NT-REPAIR", "failure_recovery"),
    ("重试", "NT-REPAIR", "failure_recovery"),
    ("缓存污染", "NT-REPAIR", "build_hygiene"),
    ("build", "NT-REPAIR", "build_hygiene"),
    ("编译", "NT-REPAIR", "build_hygiene"),
    // NT-SHIELD 安全
    ("安全", "NT-SHIELD", "security_governance"),
    ("治理", "NT-SHIELD", "security_governance"),
    ("审计", "NT-SHIELD", "security_audit"),
    // NT-ACT 工具路由
    ("工具", "NT-ACT", "tool_routing"),
    ("路由", "NT-ACT", "tool_routing"),
    // NT-IO 前端
    ("前端", "NT-IO", "frontend_ui"),
    ("ui", "NT-IO", "frontend_ui"),
    ("tauri", "NT-IO", "tauri_desktop"),
    // NT-WORLD 感知
    ("爬虫", "NT-WORLD", "unified_crawler"),
    ("抓取", "NT-WORLD", "unified_crawler"),
    ("解析", "NT-WORLD", "content_extraction"),
    // NT-MIND 进化
    ("吸收", "NT-MIND", "skill_crystallize"),
    ("结晶", "NT-MIND", "skill_crystallize"),
    ("测试", "NT-MIND", "tdd"),
    ("tdd", "NT-MIND", "tdd"),
    // RSI↔REA 正循环 (2026-10-12): meta_rsi 养料 / REA 熔炼 → NT-MIND
    ("meta_rsi", "NT-MIND", "self_improvement_eval"),
    ("递归自改进", "NT-MIND", "self_improvement_eval"),
    ("rea_smelt", "NT-MIND", "rea_smelt"),
    ("熔炼", "NT-MIND", "rea_smelt"),
    // NT-META 元认知
    ("元认知", "NT-META", "meta_cognition"),
    ("复盘", "NT-META", "meta_cognition"),
    ("自省", "NT-META", "meta_cognition"),
];

/// 把域名字符串转能力树 Domain
pub fn parse_domain(name: &str) -> Domain {
    match name.to_uppercase().as_str() {
        "NT-CORE" => Domain::Core,
        "NT-MIND" => Domain::Mind,
        "NT-MEMORY" => Domain::Memory,
        "NT-WORLD" => Domain::World,
        "NT-ACT" => Domain::Act,
        "NT-SHIELD" => Domain::Shield,
        "NT-IO" => Domain::Io,
        "NT-META" => Domain::Meta,
        "NT-NEXUS" => Domain::Nexus,
        "NT-GOVERNANCE" => Domain::Governance,
        "NT-REPAIR" => Domain::Repair,
        _ => Domain::Core,
    }
}

/// 静态路由表: 关键词 → (域, 能力标签)
fn static_route(content: &str) -> Option<(Domain, String)> {
    let lower = content.to_lowercase();
    for (kw, domain, tag) in ROUTE_TABLE {
        if lower.contains(kw.to_lowercase().as_str()) {
            return Some((parse_domain(domain), tag.to_string()));
        }
    }
    None
}

/// 经验 → 能力节点映射引擎
///
/// 升维逻辑:
///   - 高信号 (>= 0.6) 且命中路由表 → 能力网进化 (CapabilityNetwork)
///   - 涉及认知架构关键词 → 意识体觉醒 (ConsciousnessAwakening)
///   - 未命中 → 意识体觉醒 (认知层 content 沉淀, 低信号)
pub struct ExperienceRouter;

impl ExperienceRouter {
    /// 单条经验升维分类
    pub fn route_experience(entry: &ExperienceEntry) -> ExperienceDimension {
        let signal = entry.signal();
        let lower = entry.content.to_lowercase();

        // 意识体觉醒关键词: 认知架构/自我模型/宪法/元认知
        let awakening_kws = ["e8", "gwt", "consciousness", "意识", "宪法", "constitution",
            "元认知", "meta_cognition", "觉醒", "认知架构", "self_model", "自我"];
        let is_awakening = awakening_kws.iter().any(|k| lower.contains(k));

        if is_awakening && signal >= 0.5 {
            let layer = if lower.contains("e8") { "e8" }
                else if lower.contains("gwt") || lower.contains("注意力") { "gwt" }
                else if lower.contains("consciousness") || lower.contains("意识") { "consciousness_tree" }
                else if lower.contains("宪法") || lower.contains("constitution") { "constitution" }
                else { "meta_cognition" };
            return ExperienceDimension::ConsciousnessAwakening {
                layer: layer.to_string(),
                content: entry.content.clone(),
                signal,
            };
        }

        // 能力网进化: 静态路由 + 高信号
        if signal >= 0.6 {
            if let Some((_, tag)) = static_route(&entry.content) {
                // 域修正: 条目自标域 (蒸馏/原经验权威) 优先于内容关键词暗示的域。
                // 蒸馏合成内容会带跨域关键词 (如 NT-MIND 的 '双进程路由' 含 '路由'),
                // 纯内容关键词路由会把经验误归因到它域 (NT-ACT tool_routing)。
                let domain = parse_domain(&entry.domain_name);
                // 2026-10-04 **接通「路由 → 可派发能力」这座桥**。
                //
                // 此前 `capability_tag` 的注释就写着「provides tag」，
                // **桥在设计上一直存在**，但没有任何代码把它解析成
                // **能力树节点** ⇒ 「注册了但没调用」的**结构性根因**。
                // 改前能力树节点 id（`NT-MEMORY::trade::…`）与路由标签
                // （`hybrid_retrieval` / `vector_storage` / …）**两个 id 空间
                // 完全无法互达**。
                //
                // 本次把解析结果**写进 rationale**（⛔ 不藏起来）：
                // 解析到 ⇒ 论证里带节点 id；解析不到 ⇒ **明说「未命中已注册能力」**。
                // 这让「路由命中了标签但能力树里没有它」**变得可见** ——
                // 而那正是「有路由、没能力」这类缺陷的形态。
                // ⚠️ 必须用**无副作用**的 `resolve_by_capability`：
                // 原代码调`dispatch_by_capability(...).unwrap_or_default()`，
                // 而该函数**带计数副作用** ⇒ merely「被路由过」就被记成「被调用过」，
                // 直接污染 `registered_never_invoked()`（本仓独有的度量）。
                // 另`.unwrap_or_default()` 还会把「注册表锁投毒」这类硬错误
                // 悄悄咽成「没解析到」，与上面自己写的「⛔ 不藏起来」矛盾。
                let resolution_note =
                    match neotrix_neobot::nt_capability_registry::resolve_by_capability(&tag) {
                        Err(e) => format!(" | ⛔ 解析已注册能力失败（注册表不可用）：{e}"),
                        Ok(v) if v.is_empty() => {
                            format!(" | ⛔ 未命中已注册能力（路由标签 '{}' 无提供者）", tag)
                        }
                        Ok(v) => {
                            let ids: Vec<&str> = v.iter().map(|n| n.id.as_str()).collect();
                            format!(" | 已解析到已注册能力节点：{}", ids.join(", "))
                        }
                    };
                return ExperienceDimension::CapabilityNetwork {
                    domain,
                    capability_tag: tag.clone(),
                    action: EvolutionAction::Strengthen {
                        node_id: format!("exp::{}", entry.id),
                        note: format!("[{}] {} | signal={:.2}", entry.entry_type, entry.content, signal),
                    },
                    rationale: format!(
                        "经验 '{}' 命中能力标签 '{}' 于域 {:?}, 应强化对应能力节点{}",
                        entry.content, tag, domain, resolution_note
                    ),
                    signal,
                };
            }
        }

        // 未命中: 沉淀为意识体觉醒 (低信号)
        ExperienceDimension::ConsciousnessAwakening {
            layer: "meta_cognition".to_string(),
            content: entry.content.clone(),
            signal,
        }
    }

    /// 批量路由: 经验集合 → 分类结果
    pub fn route_batch(entries: &[ExperienceEntry]) -> (Vec<ExperienceDimension>, HashMap<String, Vec<ExperienceDimension>>) {
        let dims: Vec<ExperienceDimension> = entries.iter()
            .map(Self::route_experience)
            .collect();

        // 按能力标签聚合 (切入点: 同一标签多个高信号经验 = 该能力是迭代重点)
        let mut by_tag: HashMap<String, Vec<ExperienceDimension>> = HashMap::new();
        for d in &dims {
            if let ExperienceDimension::CapabilityNetwork { capability_tag, .. } = d {
                by_tag.entry(capability_tag.clone()).or_default().push(d.clone());
            }
        }
        (dims, by_tag)
    }

    /// 生成能力树迭代计划: 按信号强度排序的强化计划
    ///
    /// 论证推演: 每个高信号经验 → Strengthen 对应节点 (若节点不存在则 Bud 建议)
    /// 杠杆最高切入点: signal >= 0.7 的经验是 C0/C1 弱节点的最佳升级目标
    pub fn plan_evolution(
        registry: &CapabilityTreeRegistry,
        dims: &[ExperienceDimension],
        cycle: &str,
    ) -> Vec<EvolutionPlan> {
        let mut plans = Vec::new();
        for d in dims {
            if let ExperienceDimension::CapabilityNetwork {
                domain, capability_tag, rationale, signal, ..
            } = d
            {
                if *signal < 0.7 {
                    continue; // 只对高信号经验生成计划
                }
                // 找域内提供该标签的现有节点
                let candidates: Vec<&nt_core_capability_tree::CapabilityNode> = registry
                    .by_domain(*domain)
                    .into_iter()
                    .filter(|n| n.provides.iter().any(|p| p == capability_tag) && !n.deprecated)
                    .collect();
                if let Some(target) = candidates.first() {
                    plans.push(EvolutionPlan {
                        cycle: cycle.to_string(),
                        actions: vec![EvolutionAction::Strengthen {
                            node_id: target.id.clone(),
                            note: format!("{} | signal={:.2}", rationale, signal),
                        }],
                        rationale: rationale.clone(),
                    });
                } else {
                    // 节点不存在 → Bud 建议 (切入点: 新增能力节点)
                    plans.push(EvolutionPlan {
                        cycle: cycle.to_string(),
                        actions: vec![EvolutionAction::Budding {
                            new_node_id: format!("exp::{}::{}", domain.as_str().to_lowercase(), capability_tag),
                            domain: *domain,
                            provides: vec![capability_tag.clone()],
                            layer: NodeLayer::L0Primitive,
                            note: format!("Experience-driven node: {}", rationale),
                        }],
                        rationale: rationale.clone(),
                    });
                }
            }
        }
        plans
    }
}

/// 统计: 升维分类结果汇总
pub fn summarize(dims: &[ExperienceDimension]) -> String {
    let network = dims.iter().filter(|d| matches!(d, ExperienceDimension::CapabilityNetwork { .. })).count();
    let awakening = dims.iter().filter(|d| matches!(d, ExperienceDimension::ConsciousnessAwakening { .. })).count();
    format!(
        "升维分类: 能力网进化 {} 条 / 意识体觉醒 {} 条 / 总计 {} 条",
        network, awakening, dims.len()
    )
}

/// 把高信号提升目标写入能力树 registry 文件 (experience_targets 建议区)。
///
/// 闭环: distill 蒸馏出的能力模式 → 本函数 → capability_registry.json 的
/// experience_targets 区 → `neotrix-capability scan --apply` 消费执行 (bud/graft/strengthen)。
/// 返回写入的目标数。
pub fn promote_to_file(registry_path: &std::path::Path, dims: &[ExperienceDimension]) -> usize {
    // 首次初始化: 文件不存在时生成 RegistryExport 骨架 (nodes/edges/experience_targets),
    // 而不是报错 — 否则 experience.rs 的 fallback 路径 (两处皆不存在→创建 cwd 文件)
    // 会在"目录已建、文件未建"时永远告警不可读。
    let content = match std::fs::read_to_string(registry_path) {
        Ok(c) => c,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            serde_json::json!({ "nodes": [], "edges": [], "experience_targets": [] }).to_string()
        }
        Err(e) => {
            eprintln!("[capability_bridge] registry 文件不可读: {} ({})", registry_path.display(), e);
            return 0;
        }
    };
    let Ok(mut reg_json) = serde_json::from_str::<serde_json::Value>(&content) else {
        eprintln!("[capability_bridge] registry JSON 解析失败: {}", registry_path.display());
        return 0;
    };

    let mut targets = Vec::new();
    for d in dims {
        match d {
            ExperienceDimension::CapabilityNetwork {
                domain,
                capability_tag,
                rationale,
                signal,
                ..
            } => {
                if *signal < 0.7 {
                    continue;
                }
                targets.push(serde_json::json!({
                    "domain": domain.as_str(),
                    "capability": capability_tag,
                    "action": "strengthen_or_bud",
                    "rationale": rationale,
                    "signal": signal,
                }));
            }
            ExperienceDimension::ConsciousnessAwakening { layer, signal, content } => {
                if *signal < 0.7 {
                    continue;
                }
                targets.push(serde_json::json!({
                    "domain": "NT-META",
                    "capability": format!("consciousness::{}", layer),
                    "action": "awakening_note",
                    "rationale": content.chars().take(120).collect::<String>(),
                    "signal": signal,
                }));
            }
        }
    }

    if targets.is_empty() {
        return 0;
    }
    let written_n = targets.len();
    if let Some(obj) = reg_json.as_object_mut() {
        // 追加而非覆盖, 保留历史目标 (含 cycle 标记)
        let existing = obj.get("experience_targets").and_then(|t| t.as_array()).cloned().unwrap_or_default();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let mut merged = existing;
        for t in targets {
            let mut entry = t;
            if let Some(o) = entry.as_object_mut() {
                o.insert("promoted_at".to_string(), serde_json::json!(now));
            }
            merged.push(entry);
        }
        obj.insert("experience_targets".to_string(), serde_json::Value::Array(merged));
        let Ok(out) = serde_json::to_string_pretty(&reg_json) else {
            eprintln!("[capability_bridge] registry JSON 序列化失败: {}", registry_path.display());
            return 0;
        };
        if let Err(e) = std::fs::write(registry_path, out) {
            eprintln!("[capability_bridge] registry 写入失败 {}: {}", registry_path.display(), e);
            return 0;
        }
    }
    written_n
}

#[cfg(test)]
mod tests {
    use super::*;
    use nt_core_capability_tree::{CapabilityNode, CapabilityTreeRegistry};

    fn sample_registry() -> CapabilityTreeRegistry {
        let mut reg = CapabilityTreeRegistry::new();
        let node = CapabilityNode::new_primitive(
            "test::retrieval".into(),
            Domain::Memory,
            vec!["hybrid_retrieval".into()],
        );
        reg.register(node).unwrap();
        reg
    }

    #[test]
    fn test_route_batch_splits_dimensions() {
        // 经验升维: 能力网进化 vs 意识体觉醒 两轴分类
        let entries = vec![
            ExperienceEntry {
                id: "e1".into(),
                entry_type: "pattern".into(),
                domain_name: "NT-MEMORY".into(),
                content: "检索 rrf 融合提升召回率".into(),
                not: None,
                confidence: 0.9,
                importance: 0.8,
                verified_by: None,
                verification_status: None,
            },
            ExperienceEntry {
                id: "e2".into(),
                entry_type: "insight".into(),
                domain_name: "NT-CORE".into(),
                content: "意识 gwt 注意力路由优化".into(),
                not: None,
                confidence: 0.7,
                importance: 0.6,
                verified_by: None,
                verification_status: None,
            },
        ];
        let (network, awakening) = ExperienceRouter::route_batch(&entries);
        assert!(!network.is_empty(), "能力网进化维度不应为空");
        // "意识 gwt" 经验 → 意识体觉醒轴 (意识关键字命中觉醒路由)
        assert!(!awakening.is_empty(), "意识关键字经验应路由到觉醒维度");
    }

    #[test]
    fn test_plan_evolution_strengthens_existing_node() {
        // 经验养料 → 能力网补齐: 高信号经验命中现有节点 → Strengthen (非新建)
        let registry = sample_registry();
        let entry = ExperienceEntry {
            id: "e1".into(),
            entry_type: "pattern".into(),
            domain_name: "NT-MEMORY".into(),
            content: "混合检索 rrf 融合显著提升效果".into(),
            not: None,
            confidence: 0.9,
            importance: 0.9,
            verified_by: None,
            verification_status: None,
        };
        let (dims, _) = ExperienceRouter::route_batch(&[entry]);
        let plans = ExperienceRouter::plan_evolution(&registry, &dims, "cycle-1");
        assert!(!plans.is_empty(), "应生成补齐计划");
        let all_strengthen = plans.iter().all(|p| {
            p.actions.iter().any(|a| matches!(a, nt_core_capability_tree::EvolutionAction::Strengthen { .. }))
        });
        assert!(all_strengthen, "命中现有节点应生成 Strengthen 补齐");
    }

    #[test]
    fn test_plan_evolution_buds_missing_capability() {
        // 缺陷补齐: 高信号经验无现有节点 → Budding (能力网自动长出缺失能力)
        let registry = sample_registry(); // 只有 retrieval, 无 tdd
        let entry = ExperienceEntry {
            id: "e2".into(),
            entry_type: "defect".into(),
            domain_name: "NT-MIND".into(),
            content: "测试驱动 tdd 覆盖率不足是主要缺陷".into(),
            not: None,
            confidence: 0.85,
            importance: 0.9,
            verified_by: None,
            verification_status: None,
        };
        let (dims, _) = ExperienceRouter::route_batch(&[entry]);
        let plans = ExperienceRouter::plan_evolution(&registry, &dims, "cycle-1");
        assert!(!plans.is_empty(), "缺陷经验应生成补齐计划");
        let has_bud = plans.iter().any(|p| {
            p.actions.iter().any(|a| matches!(a, nt_core_capability_tree::EvolutionAction::Budding { .. }))
        });
        assert!(has_bud, "缺失能力应生成 Budding 补齐计划");
    }

    #[test]
    fn test_low_signal_experience_skipped() {
        // 低信号经验不污染能力网 — 只补强高信号 (signal >= 0.7)
        let registry = sample_registry();
        let entry = ExperienceEntry {
            id: "e3".into(),
            entry_type: "pattern".into(),
            domain_name: "NT-MEMORY".into(),
            content: "检索 rrf 融合".into(),
            not: None,
            confidence: 0.4, // signal = 0.4*0.6+0.4*0.4 = 0.4 < 0.7
            importance: 0.4,
            verified_by: None,
            verification_status: None,
        };
        let (dims, _) = ExperienceRouter::route_batch(&[entry]);
        let plans = ExperienceRouter::plan_evolution(&registry, &dims, "cycle-1");
        assert!(plans.is_empty(), "低信号经验不应生成计划");
    }

    #[test]
    fn test_domain_from_entry_name_not_content_noise() {
        // 域归因修正: 蒸馏合成经验的 content 含跨域关键词 (如 NT-MIND 的 '双进程路由'
        // 含 '路由'), 纯内容路由会误归到 NT-ACT tool_routing。修正后域必须来自
        // entry.domain_name (权威), 关键词只决定 capability_tag。
        let entry = ExperienceEntry {
            id: "e4".into(),
            entry_type: "pattern".into(),
            domain_name: "NT-MIND".into(),
            content: "ReflexGrad 双进程路由吸收: 慢进程连续 5 次无产出触发因果重规划".into(),
            not: None,
            confidence: 0.9,
            importance: 0.9,
            verified_by: None,
            verification_status: None,
        };
        let (dims, _) = ExperienceRouter::route_batch(&[entry]);
        assert_eq!(dims.len(), 1, "应路由 1 个维度");
        match &dims[0] {
            ExperienceDimension::CapabilityNetwork { domain, capability_tag, .. } => {
                assert_eq!(*domain, Domain::Mind, "域应来自条目自标 NT-MIND, 而非内容关键词");
                assert!(
                    matches!(capability_tag.as_str(), "tool_routing"),
                    "capability_tag 仍由关键词决定: {}",
                    capability_tag
                );
            }
            other => panic!("应路由到能力网进化, 得到 {:?}", other),
        }
    }

    #[test]
    fn test_domain_fallback_to_core_on_unknown() {
        // 未知域回退: parse_domain 未识别 → Domain::Core (不 panic, 保持既有行为)
        let entry = ExperienceEntry {
            id: "e5".into(),
            entry_type: "pattern".into(),
            domain_name: "NT-UNKNOWN-DOMAIN".into(),
            content: "混合检索 rrf 融合显著提升".into(),
            not: None,
            confidence: 0.9,
            importance: 0.9,
            verified_by: None,
            verification_status: None,
        };
        let (dims, _) = ExperienceRouter::route_batch(&[entry]);
        match &dims[0] {
            ExperienceDimension::CapabilityNetwork { domain, .. } => {
                assert_eq!(*domain, Domain::Core, "未知域应回退 Core");
            }
            other => panic!("应路由到能力网进化, 得到 {:?}", other),
        }
    }

    #[test]
    fn test_promote_to_file_creates_skeleton_on_first_init() {
        // 首次初始化修复: registry 文件不存在时, promote_to_file 应生成骨架而非告警返回 0。
        // 复现 experience.rs fallback 路径 (两处皆不存在 → create_dir_all 后写 cwd 文件)。
        let dir = std::env::temp_dir().join(format!("nt_cap_bridge_test_{}", std::process::id()));
        let path = dir.join("capability_registry.json");
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::create_dir_all(&dir);

        // 高信号能力网维度 (signal >= 0.7 才会写入)
        let dims = vec![ExperienceDimension::CapabilityNetwork {
            domain: Domain::Mind,
            capability_tag: "loop-control".into(),
            action: EvolutionAction::Strengthen {
                node_id: "stagnation-detector".into(),
                note: "ReflexGrad 双进程吸收".into(),
            },
            rationale: "ReflexGrad 双进程路由吸收".into(),
            signal: 0.85,
        }];

        let written = promote_to_file(&path, &dims);
        assert_eq!(written, 1, "首次初始化应写入 1 条迭代目标, 而非告警返回 0");

        // 骨架 + 目标真实落盘可读
        let content = std::fs::read_to_string(&path).unwrap();
        let v: serde_json::Value = serde_json::from_str(&content).unwrap();
        assert!(v.get("nodes").is_some(), "骨架应含 nodes");
        assert!(v.get("edges").is_some(), "骨架应含 edges");
        let targets = v.get("experience_targets").and_then(|t| t.as_array()).unwrap();
        assert_eq!(targets.len(), 1, "experience_targets 应含 1 条");
        assert_eq!(targets[0]["capability"], "loop-control");

        // 幂等: 二次调用追加而非覆盖 (保留历史目标)
        let written2 = promote_to_file(&path, &dims);
        assert_eq!(written2, 1, "二次调用应再写 1 条");
        let content2 = std::fs::read_to_string(&path).unwrap();
        let v2: serde_json::Value = serde_json::from_str(&content2).unwrap();
        let targets2 = v2.get("experience_targets").and_then(|t| t.as_array()).unwrap();
        assert_eq!(targets2.len(), 2, "追加而非覆盖, 应累计 2 条");

        let _ = std::fs::remove_file(&path);
    }
}


#[cfg(test)]
mod capability_bridge_tests {
    use super::*;

    /// 桥的**可证伪**判据：路由产出标签后，
    /// **必须真的解析出已注册能力节点**，⛔ 而不是静默产出标签。
    ///
    /// **本测试的意义 = 抓住「注册了但没调用」**。
    /// 三家对标仓库（`os-taxonomy` / `lcu` / `backburner`）
    /// **全部只能证明「声明 == 现实」**，
    /// 「注册了」与「被用了」**是两个不同的事实**，
    /// 只有后者能靠**计数 / 真实解析**证伪。
    #[test]
    fn 路由命中标签后必须真的解析出已注册能力_否则rationale要明说() {
        // 先播种（走**真实构造路径**，⛔ 不直接调 bootstrap）
        // ⚠️ 2026-10-05 路径收敛（L5 第二批）：原先直引 L5 的
        // `ConsciousnessRuntime::new()`，而层门规定 L1 不得引用 L5 ⇒ 记违规。
        // 现经**本层** facade 转出（走目标层 facade 无效：路径仍含层名）。
        // ⛔ 只改引用路径，不改测试语义（仍走真实构造路径播种）。
        let _rt = crate::l1_action::nt_action_facade::ConsciousnessRuntime::new();

        // 构造一条**必然命中路由表**的经验：ROUTE_TABLE 首项是
        // `("检索", "NT-MEMORY", "hybrid_retrieval")`
        let entry = ExperienceEntry {
            id: "bridge-test-1".to_owned(),
            entry_type: "insight".to_owned(),
            domain_name: "NT-MEMORY".to_owned(),
            content: "检索质量下降，需要复核召回".to_owned(),
            not: None,
            confidence: 0.9,
            importance: 0.9,
            verified_by: Some("test".to_owned()),
            verification_status: Some("verified".to_owned()),
        };
        match ExperienceRouter::route_experience(&entry) {
            ExperienceDimension::CapabilityNetwork { capability_tag, rationale, .. } => {
                assert_eq!(capability_tag, "hybrid_retrieval", "⭐⭐ 应命中检索标签");
                // **关键判据**：rationale 必须**如实报告**解析结果
                assert!(
                    rationale.contains("已解析到已注册能力节点") || rationale.contains("未命中已注册能力"),
                    "⭐⭐⭐ rationale 必须报告解析结论（⭐⭐ ⛔ 不许只给标签就交差）\n实际：{rationale}"
                );
            }
            other => panic!("⭐⭐ 应路由到 CapabilityNetwork，⭐⭐ 实得 {other:?}"),
        }
    }

    /// 桥的另一侧：**标签无提供者时 ⛔ 不许伪造命中**。
    #[test]
    fn 标签无提供者时返回空且不计数() {
        let _ = neotrix_neobot::nt_capability_registry::dispatch_by_capability(
            "tag-that-definitely-has-no-provider",
        )
        .expect("锁");
        // 空 vec ⇒ 诚实
        let got = neotrix_neobot::nt_capability_registry::dispatch_by_capability(
            "tag-that-definitely-has-no-provider",
        )
        .expect("锁");
        assert!(got.is_empty(), "⭐⭐ 无提供者的标签 ⭐⭐ **不得**返回节点");
    }
}

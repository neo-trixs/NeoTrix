//! SkillRegistry — Layer-3 路由门面（T27a，E3 新建）。
//!
//! 委托 `skill_loader::SkillLoader`；路由场景不抛错（空 Vec 代替）。
//! 纯发现层：评分/进化归 `SkillCandidate`（见 skill_evolution），本模块不碰。
//!
//! 与 `neotrix-gateway::skill_registry` 的分工（2026-10-10 定，勿合并）：
//! 本门面管**代码 skill**（仓库内 skill/ 目录，触发匹配供 consciousness tick 消费）；
//! gateway 管 **markdown agent skill**（SKILL.md 指令包，供 serve 扫描、agent 按需取用）。
//! 两者机制（触发匹配 vs 发现激活）与消费者都不同，合并即制造错层调用。

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::l1_action::nt_infra::nt_agent_card::AgentCardRegistry;
use crate::skill_loader::{ResolvedSkill, SkillFilter, SkillLoader};

/// Skill 注册门面：发现＋触发匹配。
pub struct SkillRegistry {
    loader: SkillLoader,
}

impl SkillRegistry {
    /// 触发匹配的默认注入预算 (ECC 机制吸收)。
    ///
    /// 3 条 = 足够覆盖「同一触发词命中多个技能」的真实场景, 又不至于让
    /// 模型在几十条技能描述里迷路。需求方可用
    /// [`Self::match_trigger_bounded`] 覆盖。
    pub const DEFAULT_TRIGGER_BUDGET: Option<usize> = Some(3);

    pub fn new() -> Self {
        Self {
            loader: SkillLoader::new(),
        }
    }

    /// 指定目录构造（测试/隔离用）。
    pub fn with_dirs(dirs: Vec<PathBuf>) -> Self {
        Self {
            loader: SkillLoader::with_dirs(dirs),
        }
    }

    /// 触发匹配（E3 Layer-3 入口）：子串语义与 loader 一致；空 keyword 返空。
    ///
    /// 注入预算 (ECC 机制吸收): 命中面一大, 模型要在几十条技能描述里挑真正相关的,
    /// 等于没注入。这里给**注入预算**, 让「取前 N 条相关的」在检索层完成 ——
    /// 排序与截断同处一地, 不会截到不相关的那些 (排序前截断会)。
    pub fn match_trigger(&mut self, keyword: &str) -> Vec<ResolvedSkill> {
        self.match_trigger_bounded(keyword, Self::DEFAULT_TRIGGER_BUDGET)
    }

    /// 触发匹配 + 显式注入预算 (`None` = 不限)。
    ///
    /// 预算缺省见 [`Self::DEFAULT_TRIGGER_BUDGET`]。
    pub fn match_trigger_bounded(
        &mut self,
        keyword: &str,
        max_results: Option<usize>,
    ) -> Vec<ResolvedSkill> {
        if keyword.trim().is_empty() {
            return Vec::new();
        }
        let filter = SkillFilter {
            triggers: vec![keyword.to_string()],
            max_results,
            ..Default::default()
        };
        self.loader.search_skills(&filter).map_or_else(
            |_| Vec::new(),
            |results| results.into_iter().map(|r| r.skill).collect(),
        )
    }

    /// 全量发现（透传）。
    pub fn discover(&mut self) -> Vec<ResolvedSkill> {
        self.loader.list_skills().unwrap_or_default()
    }

    /// 按名加载（透传）。
    pub fn get_skill(&mut self, name: &str) -> Option<ResolvedSkill> {
        self.loader.load_skill(name).ok()
    }
}

impl Default for SkillRegistry {
    fn default() -> Self {
        Self::new()
    }
}

// ─── E3 三层路由决议（T27c，由死目录 dispatch.rs 迁入活文件） ───────────────
// 死目录 `l5_cognition/consciousness_core/` 未声明编译，原实现永不链接；
// 本实现只依赖活模块（SkillLoader＋AgentCardRegistry），语义等价、字段兼容。

/// 路由决议：Skill＞Agent＞Static＞DirectLlm（优先级降序）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum EntityRouteDecision {
    Skill {
        skill_id: String,
        agent_id: Option<String>,
    },
    Agent {
        agent_id: String,
    },
    /// 静态表兜底位：静态表本体在死目录，复活前由调用方（orchestrator）填充；
    /// 本函数暂不产生此变体（直落 DirectLlm），见注记。
    Static {
        capability: String,
        layer: String,
        role: String,
    },
    DirectLlm,
}

/// 单次执行上下文（E3）：工具只存名，避免跨层类型。
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ExecutionContext {
    pub workspace_id: String,
    pub agent_id: String,
    pub task_id: Option<String>,
    pub skill_id: Option<String>,
    #[serde(default)]
    pub shared_memory: serde_json::Value,
    #[serde(default)]
    pub available_tools: Vec<String>,
}

/// D1 弱匹配弃权门（JEV7 intake 落地）。
///
/// 分制 grounding（`nt_route_features::score_by_features`）：动词命中 +30，
/// 域命中 +20。40 以下 = 单特征命中而已，绑定即“错名”风险。
///
/// - 最高分 < `ROUTE_MIN_SCORE`（40.0）→ 弃权；
/// - 最高分 < 60 且 首尾分差 < `ROUTE_MIN_MARGIN`（20.0）→ 同档硬币 → 弃权。
///   弃权 ≠ 静默：下层（触发→Agent→DirectLlm）继续，只是不把弱 skill 绑上
///   （fail-open：错名贵过无名）。
///
/// 外部依据：modiqo use_skill/bypass/ambiguous 三态；router.py gate .30 /
/// fits .40 / margin .15（50 样本 tfl 实测）；hussi9 置信 <0.8 沉默。
/// 阈值入码：改数必附重跑证据（本函数单测即证据位）。
pub fn route_d1_admit(top_score: f64, second_score: f64) -> bool {
    const ROUTE_MIN_SCORE: f64 = 40.0;
    const ROUTE_STRONG_SCORE: f64 = 60.0;
    const ROUTE_MIN_MARGIN: f64 = 20.0;
    if top_score < ROUTE_MIN_SCORE {
        return false;
    }
    if top_score < ROUTE_STRONG_SCORE && top_score - second_score < ROUTE_MIN_MARGIN {
        return false;
    }
    true
}
/// 三层路由（活路径版）：Layer-3 Skill 触发 → Layer-2 Agent 能力 → DirectLlm。
/// Layer-1 静态兜底暂由 orchestrator 侧处理（静态表在死目录，待模块归属裁决）。
/// D1 深特征预遍：特征非空时先按特征匹配排序取首（替代整句 contains），
/// 空特征回退原字面逻辑（fail-open，不降级）。
pub fn route_entity_aware(
    input: &str,
    workspace_id: &str,
    skill_registry: &mut SkillRegistry,
    agent_registry: &AgentCardRegistry,
) -> EntityRouteDecision {
    use crate::nt_route_features::{extract_deep_features, score_by_features};
    let query = input.trim();
    if query.is_empty() {
        return EntityRouteDecision::DirectLlm;
    }
    // D1 预遍：深特征排序（tags+name 作候选面）。
    let feats = extract_deep_features(query);
    if !feats.is_empty() {
        let mut scored: Vec<(f64, ResolvedSkill)> = skill_registry
            .discover()
            .into_iter()
            .map(|s| {
                let mut tags = s.tags.clone();
                tags.push(s.name.clone());
                let sc = score_by_features(&tags, &feats);
                (sc, s)
            })
            .filter(|(sc, _)| *sc > 0.0)
            .collect();
        scored.sort_by(|a, b| {
            b.0.partial_cmp(&a.0)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        // D1 弃权门：弱匹配不绑 skill（下层继续）。首尾分差取排序后前二。
        let mut picked: Option<ResolvedSkill> = None;
        if scored.len() >= 2 {
            let (top, second) = (scored[0].0, scored[1].0);
            if route_d1_admit(top, second) {
                picked = scored.into_iter().next().map(|(_, s)| s);
            }
        } else if let Some((top, _)) = scored.first() {
            if route_d1_admit(*top, 0.0) {
                picked = scored.into_iter().next().map(|(_, s)| s);
            }
        }
        if let Some(skill) = picked {
            let mut wanted = skill.tags.clone();
            wanted.push(skill.name.clone());
            wanted.extend(feats.domains.clone());
            let agent_id = agent_registry
                .find_best_agent_for(&wanted)
                .map(|c| c.id.clone());
            return EntityRouteDecision::Skill {
                skill_id: skill.name,
                agent_id,
            };
        }
    }
    // Layer-3：首个触发命中的 skill；agent 绑定取其 tags＋name 作能力愿望单。
    if let Some(skill) = skill_registry.match_trigger(query).into_iter().next() {
        let mut wanted = skill.tags.clone();
        wanted.push(skill.name.clone());
        // D1：wanted 追加特征域词（替代全文单串，Layer-2 精确比对才有命中）。
        wanted.extend(feats.domains.clone());
        let agent_id = agent_registry
            .find_best_agent_for(&wanted)
            .map(|c| c.id.clone());
        return EntityRouteDecision::Skill {
            skill_id: skill.name,
            agent_id,
        };
    }
    // Layer-2：全文作能力查询。
    if let Some(agent) = agent_registry.find_best_agent_for(&[query.to_string()]) {
        return EntityRouteDecision::Agent {
            agent_id: agent.id.clone(),
        };
    }
    // Layer-0：直接 LLM（Layer-1 静态表待死目录裁决后接入）。
    let _ = workspace_id;
    EntityRouteDecision::DirectLlm
}

// ─── 插件市场索引（grok-bots index.json 格式对位）─────────────────────────

/// 插件市场索引（grok-bots index.json 格式对位）
#[derive(Debug, Clone, serde::Deserialize)]
pub struct PluginMarketIndex {
    pub format: u32,
    pub title: String,
    pub description: String,
    #[serde(default)]
    pub metadata: MarketMetadata,
    #[serde(default)]
    pub plugins: Vec<MarketPlugin>,
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct MarketMetadata {
    #[serde(default)]
    pub categories: std::collections::HashMap<String, CategoryMeta>,
    #[serde(default)]
    pub labels: std::collections::HashMap<String, LabelMeta>,
    #[serde(default)]
    pub sort_keys: std::collections::HashMap<String, SortKeyMeta>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct CategoryMeta { pub title: String }
#[derive(Debug, Clone, serde::Deserialize)]
pub struct LabelMeta { pub title: String }
#[derive(Debug, Clone, serde::Deserialize)]
pub struct SortKeyMeta { pub title: String, #[serde(default)] pub order: String }

#[derive(Debug, Clone, serde::Deserialize)]
pub struct MarketPlugin {
    pub name: String,
    pub title: String,
    pub description: String,
    pub author: String,
    #[serde(default)]
    pub homepage: Option<String>,
    #[serde(default)]
    pub repository: Option<RepositoryMeta>,
    #[serde(default)]
    pub metadata: std::collections::HashMap<String, serde_json::Value>,
    #[serde(default)]
    pub dist_tags: DistTags,
    #[serde(default)]
    pub versions: Vec<PluginVersion>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct RepositoryMeta {
    pub url: String,
    pub directory: Option<String>,
}

#[derive(Debug, Clone, Default, serde::Deserialize)]
pub struct DistTags { #[serde(default)] pub latest: Option<String> }

#[derive(Debug, Clone, serde::Deserialize)]
pub struct PluginVersion {
    pub version: String,
    #[serde(default)]
    pub engines: Option<Engines>,
}

#[derive(Debug, Clone, serde::Deserialize)]
pub struct Engines {
    #[serde(default)]
    pub dsh: Option<String>,
}

/// 从 JSON 字符串解析市场索引
pub fn parse_market_index(json: &str) -> Result<PluginMarketIndex, serde_json::Error> {
    serde_json::from_str(json)
}

/// 按分类过滤插件
pub fn filter_by_category<'a>(idx: &'a PluginMarketIndex, cat: &str) -> Vec<&'a MarketPlugin> {
    idx.plugins.iter()
        .filter(|p| p.metadata.get("category")
            .and_then(|v| v.as_str()) == Some(cat))
        .collect()
}

#[cfg(test)]
mod market_tests {
    use super::*;

    const MOCK_INDEX: &str = r#"{
        "format": 1,
        "title": "Test Market",
        "description": "test",
        "metadata": {
            "categories": {"engineering": {"title": "Engineering"}},
            "labels": {},
            "sort_keys": {"skills": {"title": "Skills", "order": "desc"}}
        },
        "plugins": [{
            "name": "test-plugin",
            "title": "Test Plugin",
            "description": "A test",
            "author": "tester",
            "repository": {"url": "https://example.com", "directory": "bots/test"},
            "metadata": {"category": "engineering", "labels": ["grok-bot"]},
            "dist-tags": {"latest": "0.1.0"},
            "versions": [{"version": "0.1.0", "engines": {"dsh": "*"}}]
        }]
    }"#;

    #[test]
    fn parse_valid_index() {
        let idx = parse_market_index(MOCK_INDEX).unwrap();
        assert_eq!(idx.format, 1);
        assert_eq!(idx.plugins.len(), 1);
        assert_eq!(idx.plugins[0].name, "test-plugin");
    }

    #[test]
    fn filter_by_category_works() {
        let idx = parse_market_index(MOCK_INDEX).unwrap();
        let eng = filter_by_category(&idx, "engineering");
        assert_eq!(eng.len(), 1);
        let empty = filter_by_category(&idx, "nonexistent");
        assert_eq!(empty.len(), 0);
    }

    #[test]
    fn invalid_json_returns_err() {
        assert!(parse_market_index("not json").is_err());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_route_d1_admit_gate() {
        // 单特征命中（20/30）→ 弃权；双特征（≥40）→ 过；同档硬币 → 弃权。
        assert!(!route_d1_admit(20.0, 0.0));
        assert!(!route_d1_admit(30.0, 0.0));
        assert!(route_d1_admit(40.0, 0.0));
        assert!(route_d1_admit(50.0, 20.0));
        assert!(!route_d1_admit(50.0, 40.0), "分差 10 < 20 且 top < 60：硬币");
        assert!(route_d1_admit(60.0, 40.0), "分差恰 20：放行");
        assert!(route_d1_admit(80.0, 70.0), "top ≥ 60 确定：放行");
        assert!(!route_d1_admit(0.0, 0.0));
    }

    #[test]
    fn test_match_trigger_empty() {
        let mut reg = SkillRegistry::with_dirs(vec![PathBuf::from("/nonexistent-nt-dir")]);
        assert!(reg.match_trigger("").is_empty());
        assert!(reg.match_trigger("   ").is_empty());
    }

    #[test]
    fn test_discover_error_path_no_panic() {
        let mut reg = SkillRegistry::with_dirs(vec![PathBuf::from("/nonexistent-nt-dir")]);
        assert!(reg.discover().is_empty());
        assert!(reg.get_skill("ghost").is_none());
    }

    #[test]
    fn test_route_empty_input_goes_direct() {
        let mut skills = SkillRegistry::with_dirs(vec![PathBuf::from("/nonexistent-nt-dir")]);
        let agents = AgentCardRegistry::new();
        assert_eq!(
            route_entity_aware("", "ws-1", &mut skills, &agents),
            EntityRouteDecision::DirectLlm
        );
        // 空注册表＋未知输入 → DirectLlm（Layer-1 静态表待接入）
        assert_eq!(
            route_entity_aware("zxqw kjrblp vapour", "ws-1", &mut skills, &agents),
            EntityRouteDecision::DirectLlm
        );
    }

    #[test]
    fn test_execution_context_roundtrip() {
        let ctx = ExecutionContext {
            workspace_id: "ws-1".into(),
            agent_id: "a-1".into(),
            task_id: Some("t-1".into()),
            skill_id: None,
            shared_memory: serde_json::json!({"k": 1}),
            available_tools: vec!["tool-a".into()],
        };
        let back: ExecutionContext =
            serde_json::from_value(serde_json::to_value(&ctx).expect("ser")).expect("de");
        assert_eq!(back.workspace_id, "ws-1");
        assert_eq!(back.available_tools, vec!["tool-a".to_string()]);
    }
}

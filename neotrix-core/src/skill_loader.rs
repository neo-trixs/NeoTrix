//! Enhanced skill discovery and loading system.
//!
//! Provides index-based skill lookup with categories, tags, dependency tracking,
//! and fast search capabilities. Replaces the legacy filesystem-only scan with
//! a pre-built index that supports rich metadata queries.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde::{Deserialize, Serialize};

/// 工作区 skills 目录名（core 侧单点收敛）。
///
/// 依据 `PLUGIN-MIGRATION-2026-10-13.md` §二：`skills/` 字面量散落是搬迁断链
/// 的根因。本常量是 H1–H3 的唯一收敛点（C6 门锁定新增字面量）。
/// 与 neobot 侧 `nt_skills::skills_dir(data_dir)` 正交：那边拼 data_dir，
/// 这里是工作区 CWD 相对名。搬迁时只改这里。
pub const WORKSPACE_SKILLS_DIR: &str = "plugins/skills";

/// Metadata for a single skill entry in the index.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillEntry {
    /// Human-readable description.
    pub description: String,
    /// Searchable tags for filtering.
    pub tags: Vec<String>,
    /// Trigger words/phrases that activate this skill.
    #[serde(default)]
    pub triggers: Vec<String>,
    /// Skill names this skill depends on.
    #[serde(default)]
    pub dependencies: Vec<String>,
    /// Explicit exclusions: cases this skill must NOT be used for (P0-2 三段式之二).
    #[serde(default)]
    pub exclusions: Vec<String>,
    /// Output contract: promised result shape (P0-2 三段式之三).
    #[serde(default)]
    pub output_contract: Option<String>,
    // ── 调用策略（2026-09-28 吸收，见 SkillInvocationPolicy）──
    // 对齐官方 Agent Skills 的 `disable-model-invocation` / `user-invocable`：
    // 「存在」与「对模型暴露」是**正交两维**，不是一件事。
    /// 禁止模型自动加载本技能。缺省 false = 允许按 description 触发。
    #[serde(default)]
    pub disable_model_invocation: bool,
    /// 不在用户 `/` 菜单展示，只供程序化调用。缺省 true。
    #[serde(default = "default_true")]
    pub user_invocable: bool,
    /// License identifier (T35 E轨；S7.1 install 侧已有 license，此处候选本体侧对齐）.
    #[serde(default)]
    pub license: String,
    /// **机器可读前置条件**（2026-10-09 吸收自 aipoch/open-science 的
    /// `resources/skills/*/SKILL.md` frontmatter `requirements: [gpu]`）。
    ///
    /// 与 `triggers` 正交：`triggers` 答「**何时**用我」，
    ///    `requirements` 答「**能不能**用我」。二者不可互相替代。
    /// 缺省**空 vec** = **未声明**要求，**不等于「已满足」** ——
    ///    判断可用性必须走 [`unsatisfied_requirements`]，不可直接读本字段。
    #[serde(default)]
    pub requirements: Vec<String>,
}

/// Category grouping multiple skills.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillCategory {
    pub description: String,
    pub tags: Vec<String>,
    pub skills: HashMap<String, SkillEntry>,
}

/// Index file location mapping.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillIndexEntry {
    pub category: String,
    pub file: String,
}

fn default_true() -> bool {
    true
}

/// Root structure of `skills/index.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SkillIndex {
    pub version: String,
    pub generated: String,
    pub categories: HashMap<String, SkillCategory>,
    pub skill_index: HashMap<String, SkillIndexEntry>,
}

/// Resolved skill with full path and metadata.
#[derive(Debug, Clone)]
pub struct ResolvedSkill {
    pub name: String,
    pub description: String,
    pub path: PathBuf,
    pub category: String,
    pub tags: Vec<String>,
    pub triggers: Vec<String>,
    pub dependencies: Vec<String>,
    /// Whether the SKILL.md file actually exists on disk.
    pub exists: bool,
    /// Explicit exclusions (P0-2 三段式之二).
    pub exclusions: Vec<String>,
    /// Output contract (P0-2 三段式之三).
    pub output_contract: Option<String>,
    /// License identifier (T35 E轨；index 透传／legacy 空串）.
    pub license: String,
    /// Intake gate verdict (P0-2 门禁).
    pub admission: SkillAdmission,
    /// 调用策略（2026-09-28 吸收）：与「是否存在」「是否准入」正交的第三维。
    pub invocation: SkillInvocationPolicy,
    /// Provenance stack (layer/source/active/hidden/sourcePath) — r33-b1.
    pub stack: Vec<SkillSource>,
}


#[derive(Debug, Clone)]
pub struct SkillSource {
    pub layer: String,
    pub source_path: PathBuf,
    pub active: bool,
    pub hidden: bool,
}

#[derive(Debug, Clone)]
pub struct SkillProvenance {
    pub stack: Vec<SkillSource>,
    pub active_layer: String,
}

/// 把目录归类到「层」名：workspace / user(~/.neotrix) / system(~/.agents) / absolute。
///
/// 判据只看路径里是否含该层的标志目录，不依赖 HOME 变量（测试目录也能归类）。
fn layer_of(path: &Path) -> String {
    let lossy = path.to_string_lossy();
    if lossy.contains("/.agents/") {
        "system".to_string()
    } else if lossy.contains("/.neotrix/") {
        "user".to_string()
    } else if lossy.starts_with(WORKSPACE_SKILLS_DIR) {
        "workspace".to_string()
    } else {
        "absolute".to_string()
    }
}

/// 构建来源清单：按 `skill_dirs` 顺序逐层记录候选，第一个存在的层标 active，
/// 其余同名层标为被覆盖（active=false）。空 `skill_dirs` 时退回相对路径单条。
fn build_provenance_stack(skill_dirs: &[PathBuf], rel_file: &str) -> (PathBuf, Vec<SkillSource>) {
    if skill_dirs.is_empty() {
        let fallback = PathBuf::from(rel_file);
        let active = fallback.exists();
        let stack = vec![SkillSource {
            layer: layer_of(&fallback),
            source_path: fallback.clone(),
            active,
            hidden: false,
        }];
        return (fallback, stack);
    }
    let mut stack = Vec::new();
    let mut active_path: Option<PathBuf> = None;
    for d in skill_dirs {
        let candidate = d.join(rel_file);
        let is_active = active_path.is_none() && candidate.exists();
        if is_active {
            active_path = Some(candidate.clone());
        }
        stack.push(SkillSource {
            layer: layer_of(&candidate),
            source_path: candidate,
            active: is_active,
            hidden: false,
        });
    }
    // 没有任何层存在：退回第一个目录（保持旧行为的 exists=false 语义）。
    let resolved = active_path.unwrap_or_else(|| skill_dirs[0].join(rel_file));
    (resolved, stack)
}

/// 非索引上下文（依赖收集 / legacy 目录扫描）的单条来源：
/// 只有一个已知路径，layer 由该路径归类，active 取其 exists。
fn single_source_stack(path: &Path) -> Vec<SkillSource> {
    vec![SkillSource {
        layer: layer_of(path),
        source_path: path.to_path_buf(),
        active: path.exists(),
        hidden: false,
    }]
}
/// 调用策略：技能**存在**与**对模型暴露**是两件独立的事。
///
/// 吸收源：官方 Agent Skills 规范的 `disable-model-invocation` 与
/// `user-invocable` 两个独立字段。四种组合全部合法，**包括两者皆假**
/// ——那种技能仍可被受信调用方按名字取用，只是不出现在任何自动发现面里。
///
/// NeoTrix 的具体动机：`skills/self-health/`、`skills/self-iteration-agent/`
/// 这类自检/自迭代技能**必须能被模型自动触发**（它们的价值就在于被触发），
/// 而 `external-absorption` 这类会**修改 KB 的技能**不应被模型随手唤起
/// ——此前两种诉求挤在同一个 `description` 里，无法分别表达。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SkillInvocationPolicy {
    /// 允许模型按 description/triggers 自动加载（`!disable_model_invocation`）。
    pub model_invocable: bool,
    /// 在用户 `/` 菜单中展示（`user_invocable`）。
    pub user_invocable: bool,
}

impl SkillInvocationPolicy {
    /// 是否应出现在**面向模型的目录**里（官方规范：目录只含
    /// name + description，且对不可调用的技能不可见）。
    pub fn visible_to_model(&self) -> bool {
        self.model_invocable
    }

    /// 是否应出现在**用户 `/` 菜单**里。
    pub fn visible_to_user(&self) -> bool {
        self.user_invocable
    }

    /// 是否仅供受信调用方按名取用（两个维度皆不暴露）。
    pub fn is_trusted_only(&self) -> bool {
        !self.model_invocable && !self.user_invocable
    }
}

impl Default for SkillInvocationPolicy {
    fn default() -> Self {
        // 缺省=最宽松：允许模型自动触发 + 出现在用户菜单。
        // 与 `SkillEntry` 的 serde default 一致，既有 index.json 行为不变。
        Self {
            model_invocable: true,
            user_invocable: true,
        }
    }
}

/// Intake gate verdict for the three-part description rule (P0-2).
///
/// A skill is `Admitted` only when all three parts are present:
/// triggers + exclusions + output contract. Anything else is `NeedsWork`
/// and enters the maturity pipeline at Candidate (never Trusted).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SkillAdmission {
    Admitted,
    NeedsWork {
        missing_trigger: bool,
        missing_exclusion: bool,
        missing_contract: bool,
    },
}

impl SkillAdmission {
    /// Whether the skill passed the intake gate.
    pub fn is_admitted(&self) -> bool {
        *self == SkillAdmission::Admitted
    }
}

/// Run the three-part intake gate over an index entry (P0-2).
///
/// Pure function so the gate is testable without filesystem access.
pub fn gate_skill(
    triggers: &[String],
    exclusions: &[String],
    output_contract: &Option<String>,
) -> SkillAdmission {
    let missing_trigger = triggers.is_empty();
    let missing_exclusion = exclusions.is_empty();
    let missing_contract = output_contract
        .as_ref()
        .map(|c| c.trim().is_empty())
        .unwrap_or(true);
    if !missing_trigger && !missing_exclusion && !missing_contract {
        SkillAdmission::Admitted
    } else {
        SkillAdmission::NeedsWork {
            missing_trigger,
            missing_exclusion,
            missing_contract,
        }
    }
}

/// 技能**前置条件**求值（2026-10-09 吸收自 aipoch/open-science）。
///
/// 纯函数、无 IO ⇒ 可直接测。返回**未满足**的要求列表：
/// 空 vec ⇒ 可用。
///
/// 调用方**不得**用 `requirements.is_empty()` 当「已满足」——
///    空 vec 的正确读法是「**未声明任何要求**」，二者只在语义上不同、
///    在本函数返回值上恰好都是空 vec，故本函数是唯一正确的读法入口。
pub fn unsatisfied_requirements(required: &[String], available: &[String]) -> Vec<String> {
    required
        .iter()
        .filter(|r| {
            let want = r.trim();
            // **空白要求项判「未满足」**，不是「没要求」。
            //    若模板/序列化把 `requirements: ["gpu"]` 写成 `[""]`，
            //    静默当成「无要求」会让 GPU-only 技能在 CPU 上跑起来
            //    —— 那正是「报告状态 ≠ 状态为真」。声明坏了就该被报出来。
            if want.is_empty() {
                return true;
            }
            !available.iter().any(|a| a.trim().eq_ignore_ascii_case(want))
        })
        .cloned()
        .collect()
}

/// 技能在当前环境下**是否可用**（前置条件全满足）。
///
/// 与 [`gate_skill`]（准入门：内容是否合格）**正交**：
///   `gate_skill`   答「这个技能**写得**够不够格」
///   `meets_requirements` 答「这台机器**跑得动**吗」
pub fn meets_requirements(required: &[String], available: &[String]) -> bool {
    unsatisfied_requirements(required, available).is_empty()
}

/// 官方认证去重门禁占位（T35 E轨；蓝图桌面清单 P2-8＋R-P100）。
///
/// 同名（大小写不敏感）且已有官方认证条目存在即 true。
/// `certified` 是 SkillCandidate（L6）侧概念；本文件 ResolvedSkill 有 `tags` 字段，
/// 故以 `tags` 含 `"official"` 近似（精确小写匹配）。P 轨接入真实 certified 透传后再收敛。
/// 纯函数，无 IO。
pub fn is_official_converged(name: &str, existing: &[ResolvedSkill]) -> bool {
    existing
        .iter()
        .any(|s| s.name.eq_ignore_ascii_case(name) && s.tags.iter().any(|t| t == "official"))
}

/// 命名消解优先级（N2）：同名多条时谁赢。
///
/// 背景：`load_skill` 原来用 `.find` —— `list_skills` 源自 HashMap 迭代，
/// 同名跨类时赢家随机。今天排定：official 认证 > 已准入 > 类别/全序兜底。
/// 输家不丢（调用方可继续扫 `candidates`，静默吞输家等于丢线索）。
/// 未命中返回 `None`（大小写沿用 `load_skill` 的精确相等，不扩 scope）。
pub fn resolve_skill_name<'a>(name: &str, skills: &'a [ResolvedSkill]) -> Option<&'a ResolvedSkill> {
    // B4 宿主：名归一走 rules 单主（Claude 律：大小写/空白不敏感），
    // 质量序（official/admission/category）留本地 —— 两表各管一维，不重复。
    let want = nt_neocode_rules::normalize_skill_name(name);
    let mut candidates: Vec<&'a ResolvedSkill> = skills
        .iter()
        .filter(|s| nt_neocode_rules::normalize_skill_name(&s.name) == want)
        .collect();
    if candidates.is_empty() {
        return None;
    }
    candidates.sort_by(|a, b| {
        let official = |s: &&ResolvedSkill| s.tags.iter().any(|t| t == "official");
        official(b)
            .cmp(&official(a))
            .then_with(|| a.admission.is_admitted().cmp(&b.admission.is_admitted()).reverse())
            .then_with(|| a.category.cmp(&b.category))
    });
    candidates.into_iter().next()
}

/// 谁在看这份技能列表 —— 决定 `SkillInvocationPolicy` 哪一维生效（A5 接线）。
///
/// 「存在」与「对谁可见」正交：同一批技能对**受信调用方**按名取用永远可用，
/// 但**自动面**（模型自动触发、用户 `/` 菜单）必须按策略裁掉。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SkillAudience {
    /// 面向模型的**自动触发 / 广告面**（默认，见 [`SkillFilter::audience`]）。
    #[default]
    Model,
    /// 用户 `/` 菜单 / `user_invocable` 面。
    User,
    /// 受信调用方（按名 `load_skill`、依赖图、发现面）：不隐藏。
    Trusted,
}

impl SkillAudience {
    /// 该受众是否应看到此技能。
    ///
    /// 纯函数、单点裁决：`SkillInvocationPolicy` 的两个 `visible_to_*`
    /// 由此**首次获得生产消费者**（此前只有测试引用，等于策略未被强制）。
    pub fn admits(self, policy: &SkillInvocationPolicy) -> bool {
        match self {
            SkillAudience::Model => policy.visible_to_model(),
            SkillAudience::User => policy.visible_to_user(),
            SkillAudience::Trusted => true,
        }
    }
}

/// Search filter for querying skills.
#[derive(Debug, Clone, Default)]
pub struct SkillFilter {
    /// Filter by category name.
    pub category: Option<String>,
    /// Filter by tag (any match).
    pub tags: Vec<String>,
    /// Filter by trigger word (any match).
    pub triggers: Vec<String>,
    /// Text substring match on name or description.
    pub query: Option<String>,
    /// If true, only return skills whose SKILL.md exists on disk.
    pub require_exists: bool,
    /// If true, only return skills admitted by the three-part gate (P0-2).
    pub require_admitted: bool,
    /// 谁在看这份结果；缺省 [`SkillAudience::Model`]。
    ///
    /// 选 Model 为缺省，是因为 `search_skills` 的**唯一生产消费者**就是
    /// `skill_registry::SkillRegistry::match_trigger`（`skill_registry.rs:41`）
    /// —— 触发词自动选技能，即「模型按 description/triggers 自动加载」。
    /// 要按名取用走 `load_skill`（Trusted，不隐藏），要浏览用户菜单走
    /// `list_visible_to_user`。
    pub audience: SkillAudience,
    /// 注入预算：最多返回几条 (ECC 机制吸收)。
    ///
    /// 缺省 = 不限（保持既有行为）。`None` 与 `Some(0)` 不同：
    /// `Some(0)` 表示「本轮不注入任何技能」，是合法的空注入决策。
    ///
    /// 为什么要它：`search_skills` 按相关度排序后一次性返回**全部**命中，
    /// 调用方 (dispatch 的 `match_trigger`) 再自行取用；命中面一大，
    /// 「注入面越大越等于没注入」—— 模型要在几十条技能描述里挑真正相关的那条。
    /// 预算把「取前 N 条」这件事从调用方搬进检索层，**排序与截断同处一地**，
    /// 避免调用方按错误的顺序截断 (截到不相关的那些)。
    pub max_results: Option<usize>,
}

/// Search results with relevance ranking.
#[derive(Debug, Clone)]
pub struct SearchResult {
    pub skill: ResolvedSkill,
    /// Relevance score: higher = more relevant.
    pub score: f64,
}

/// 进程级 `index.json` 解析缓存（A5, 2026-10-05）。
///
/// **为什么需要进程级**：`SkillLoader` 的调用方每次都新建实例
/// （`consciousness_core::core::tick` 每 tick 一个、`SkillRegistry::new` 一个），
/// 所以 loader 内的 memo 字段永远命中不了 ⇒ 每 tick 重读 + 重解析 27KB JSON。
/// 代价落在 per-tick 热路径上，且 `consciousness_core/core.rs:265` 已有对应 TODO。
///
/// **失效判据**：`(绝对路径, mtime, len)`。三者任一变化即重解析 ⇒ 开发期
/// 重生成 index.json 立刻可见；len 一并纳入是为了在 mtime 粒度较粗的
/// 文件系统上不误判（mtime 相同但长度不同 ⇒ 内容必不同）。
///
/// **测试隔离**：按**绝对路径**分键。临时目录测试各自持有不同路径 ⇒ 天然
/// 不共享；`SkillLoader::with_dirs` 指向的目录亦同。已由
/// `test_index_cache_does_not_leak_between_dirs` /
/// `test_index_cache_invalidates_on_rewrite` 证明。
static INDEX_CACHE: std::sync::OnceLock<
    std::sync::Mutex<HashMap<PathBuf, (Option<std::time::SystemTime>, u64, Arc<SkillIndex>)>>,
> = std::sync::OnceLock::new();

fn index_cache() -> &'static std::sync::Mutex<
    HashMap<PathBuf, (Option<std::time::SystemTime>, u64, Arc<SkillIndex>)>,
> {
    INDEX_CACHE.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

/// Enhanced skill loader with index-based discovery.
pub struct SkillLoader {
    /// `Arc` 而非 `SkillIndex`：多个 loader 共享同一份解析结果，克隆 O(1)。
    index: Option<Arc<SkillIndex>>,
    skill_dirs: Vec<PathBuf>,
}

impl SkillLoader {
    /// Create a new loader that searches the given directories for `index.json`
    /// and SKILL.md files.
    pub fn new() -> Self {
        let mut dirs = Vec::new();

        // Workspace skills/（收敛点：WORKSPACE_SKILLS_DIR）
        let ws = PathBuf::from(WORKSPACE_SKILLS_DIR);
        if ws.exists() {
            dirs.push(ws);
        }

        // ~/.neotrix/skills/
        if let Ok(home) = std::env::var("HOME") {
            let home_dir = PathBuf::from(&home).join(".neotrix").join("skills");
            if home_dir.exists() {
                dirs.push(home_dir);
            }
        }

        // ~/.agents/skills/
        if let Ok(home) = std::env::var("HOME") {
            let agents_dir = PathBuf::from(&home).join(".agents").join("skills");
            if agents_dir.exists() {
                dirs.push(agents_dir);
            }
        }

        Self {
            index: None,
            skill_dirs: dirs,
        }
    }

    /// Create a loader with explicit directories.
    pub fn with_dirs(dirs: Vec<PathBuf>) -> Self {
        Self {
            index: None,
            skill_dirs: dirs,
        }
    }

    /// Load the skill index from `skills/index.json` (first found directory).
    ///
    /// 读取走进程级缓存（见 [`INDEX_CACHE`]），故同一进程内重复调用不再读盘。
    pub fn load_index(&mut self) -> Result<&SkillIndex, String> {
        self.ensure_index()?;
        // `Arc<SkillIndex>` → `&SkillIndex`：deref 借用 self.index，生命周期与 &self 一致。
        let idx: &SkillIndex = self
            .index
            .as_deref()
            .ok_or_else(|| "skill index unavailable after load".to_string())?;
        Ok(idx)
    }

    /// 幂等：确保 `self.index` 已就位。已有则直接返回。
    ///
    /// 解析过一次后 `self.index` 命中，无需再 stat；未命中才按目录顺序找
    /// `index.json`，并经 [`INDEX_CACHE`] 复用其它 loader 的解析结果。
    fn ensure_index(&mut self) -> Result<(), String> {
        if self.index.is_some() {
            return Ok(());
        }

        for dir in &self.skill_dirs {
            let index_path = dir.join("index.json");
            if !index_path.exists() {
                continue;
            }
            // 绝对路径做键 ⇒ 相对 CWD 与临时目录互不串味。
            let key = std::fs::canonicalize(&index_path).unwrap_or_else(|_| index_path.clone());
            let meta = std::fs::metadata(&index_path).ok();
            let stamp = meta
                .as_ref()
                .map(|m| (m.modified().ok(), m.len()));

            if let Some((mtime, len)) = stamp {
                if let Ok(cache) = index_cache().lock() {
                    if let Some((hit_mtime, hit_len, idx)) = cache.get(&key) {
                        if *hit_mtime == mtime && *hit_len == len {
                            self.index = Some(idx.clone());
                            return Ok(());
                        }
                    }
                }
                // 锁被 poison 时 `if let Ok(..)` 落空 ⇒ 退化为直读，不 panic。
            }

            let content = std::fs::read_to_string(&index_path)
                .map_err(|e| format!("Failed to read {}: {}", index_path.display(), e))?;
            let parsed: SkillIndex = serde_json::from_str(&content)
                .map_err(|e| format!("Failed to parse {}: {}", index_path.display(), e))?;
            let shared = Arc::new(parsed);
            if let Some((mtime, len)) = stamp {
                if let Ok(mut cache) = index_cache().lock() {
                    cache.insert(key, (mtime, len, shared.clone()));
                }
            }
            self.index = Some(shared);
            return Ok(());
        }

        Err("No index.json found in any skill directory".to_string())
    }

    /// List all known skills from the index, optionally resolving paths.
    ///
    /// **不做发现过滤**（A5, 2026-10-05）：本函数是**发现面**，被
    /// `consciousness_core::core::tick`（workspace_context.active_skills）与
    /// `agent::skills::SkillsEngine::init` 消费；调用策略（`visible_to_*`）在
    /// **投放面**强制（[`SkillLoader::list_visible_to`] 与
    /// [`SkillFilter::audience`]`search_skills`），不在这里丢条目 ——
    /// 隐藏项仍须可被发现、可按名取用，只是不被自动选中/不被列出。
    pub fn list_skills(&mut self) -> Result<Vec<ResolvedSkill>, String> {
        self.ensure_index()?;
        // `Arc::clone` 而非深克隆整棵 index：旧写法 `let index = index.clone()`
        // 为绕开 `load_index(&mut self)` 与 `resolve_from_index(&self, ..)` 的
        // 借用重叠而复制全部 categories/skill_index/Vec<String>，且**每 tick
        // 一次**（consciousness_core tick 路径）。现在 memo 里已是 `Arc`，
        // 克隆是引用计数加一。
        let index: Arc<SkillIndex> = self
            .index
            .clone()
            .ok_or_else(|| "skill index unavailable after load".to_string())?;
        Ok(self.resolve_from_index(&index))
    }

    /// **投放面**：可向某受众展示的技能清单。
    ///
    /// A5 的接线点在此处而非 `list_skills` —— `list_skills` 是**发现面**
    /// （`consciousness_core` 每 tick 取全量名字写 `active_skills`、
    /// `SkillsEngine::init` 靠它计数），在那里丢条目会改掉「有哪些技能存在」
    /// 这一发现语义；本函数只回答「**谁能看到哪些**」，发现面保持完整。
    pub fn list_visible_to(&mut self, audience: SkillAudience) -> Result<Vec<ResolvedSkill>, String> {
        Ok(self
            .list_skills()?
            .into_iter()
            .filter(|s| audience.admits(&s.invocation))
            .collect())
    }

    /// 面向模型的目录：`disable_model_invocation` 的技能不出现在这里。
    pub fn list_visible_to_model(&mut self) -> Result<Vec<ResolvedSkill>, String> {
        self.list_visible_to(SkillAudience::Model)
    }

    /// 用户 `/` 菜单：`user_invocable == false` 的技能不出现在这里。
    pub fn list_visible_to_user(&mut self) -> Result<Vec<ResolvedSkill>, String> {
        self.list_visible_to(SkillAudience::User)
    }

    /// Resolve every category entry into a `ResolvedSkill` with a real on-disk path.
    ///
    /// Pure w.r.t. disk reads (only `Path::exists` touches the FS) so tests can
    /// inject a synthetic [`SkillIndex`] without touching `skills/index.json`.
    pub fn resolve_from_index(&self, index: &SkillIndex) -> Vec<ResolvedSkill> {
        let skill_dirs = &self.skill_dirs;
        // Build path lookup from skill_index
        let mut path_map: HashMap<&str, &SkillIndexEntry> = HashMap::new();
        for (name, entry) in &index.skill_index {
            path_map.insert(name.as_str(), entry);
        }

        let mut skills = Vec::new();

        for (cat_name, category) in &index.categories {
            for (skill_name, entry) in &category.skills {
                // Resolve the full path from skill_index.
                //
                // 2026-09-28 bug fix: `skill_index` 的 key 是**路径式**
                // （`architecture-auditor/diagnose`），而 `categories.<cat>.skills`
                // 的 key 是**裸名**（`diagnose`）。旧代码只用裸名查 ⇒ 嵌套技能全部
                // 落空，退化成 `skills/<裸名>` 这种不存在的路径（实测 45/58 失败，
                // `ResolvedSkill.exists=false`）。正确查法：**先试 `<cat>/<skill>`
                // 路径式 key，再退回裸名**（顶层技能的 key 恰好等于裸名）。
                let qualified = format!("{}/{}", cat_name, skill_name);
                // r33-b1：来源清单（artifact stack）。
                //
                // 此前只取「第一个存在的目录」并丢掉其余候选 ⇒ 无法回答
                // 「这条技能到底由哪一层赢、被谁覆盖、还有几层没生效」。
                // 现在把**全部**候选目录逐层记下来：先出现的层优先（active），
                // 后面同名的层标为被覆盖（active=false）。
                let (file_path, stack) = match path_map
                    .get(qualified.as_str())
                    .or_else(|| path_map.get(skill_name.as_str()))
                {
                    Some(idx) => build_provenance_stack(skill_dirs, &idx.file),
                    // 索引里查不到：退到 workspace 约定路径，仍记一条 stack 便于溯源。
                    None => {
                        let fallback =
                            PathBuf::from(format!("{WORKSPACE_SKILLS_DIR}/{skill_name}"));
                        let layer = layer_of(&fallback);
                        let active = fallback.exists();
                        let stack = vec![SkillSource {
                            layer: layer.clone(),
                            source_path: fallback.clone(),
                            active,
                            hidden: false,
                        }];
                        (fallback, stack)
                    }
                };

                let exists = file_path.exists();

                skills.push(ResolvedSkill {
                    name: skill_name.clone(),
                    description: entry.description.clone(),
                    path: file_path,
                    category: cat_name.clone(),
                    tags: entry.tags.clone(),
                    triggers: entry.triggers.clone(),
                    dependencies: entry.dependencies.clone(),
                    exists,
                    exclusions: entry.exclusions.clone(),
                    output_contract: entry.output_contract.clone(),
                    license: entry.license.clone(),
                    admission: gate_skill(
                        &entry.triggers,
                        &entry.exclusions,
                        &entry.output_contract,
                    ),
                    invocation: SkillInvocationPolicy {
                        model_invocable: !entry.disable_model_invocation,
                        user_invocable: entry.user_invocable,
                    },
                    stack,
                });
            }
        }

        skills
    }

    /// Load a specific skill by name.
    ///
    /// **受信面**（等价 [`SkillAudience::Trusted`]）：按名取用不受
    /// `disable_model_invocation` / `user_invocable` 限制 —— 这正是策略文档里
    /// 「仍可被受信调用方按名字取用」那一维。
    pub fn load_skill(&mut self, name: &str) -> Result<ResolvedSkill, String> {
        let skills = self.list_skills()?;
        // N2：同名跨类时按消解优先级取赢家（此前 `.find` 撞 HashMap 随机序）。
        resolve_skill_name(name, &skills)
            .cloned()
            .ok_or_else(|| format!("Skill '{}' not found", name))
    }

    /// r33-b1：技能/命令**来源清单**（artifact stack）。
    ///
    /// 此前只取第一个存在的路径，不记录「哪一层赢、被谁覆盖、还有几层没生效」，
    /// 于是 `skills/index.json` 声明与磁盘实况漂移时无从排查。
    /// 本方法返回完整 stack（layer / source_path / active / hidden）+ 赢家层名。
    ///
    /// **纯本地**：只读 index + `Path::exists`，0 网络调用。
    pub fn which(&mut self, name: &str) -> Result<SkillProvenance, String> {
        let resolved = self.load_skill(name)?;
        let active_layer = resolved
            .stack
            .iter()
            .find(|s| s.active)
            .map(|s| s.layer.clone())
            .unwrap_or_else(|| "none".to_string());
        Ok(SkillProvenance {
            stack: resolved.stack,
            active_layer,
        })
    }

    /// Search skills using a filter. Returns results sorted by relevance score.
    ///
    /// 受众裁剪由 `filter.audience` 决定（缺省 [`SkillAudience::Model`]），
    /// 见 [`SkillFilter::audience`]。
    pub fn search_skills(&mut self, filter: &SkillFilter) -> Result<Vec<SearchResult>, String> {
        let skills = self.list_skills()?;
        let mut results: Vec<SearchResult> = skills
            .into_iter()
            .filter(|skill| self.matches_filter(skill, filter))
            .map(|skill| {
                let score = self.compute_score(&skill, filter);
                SearchResult { skill, score }
            })
            .collect();

        results.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        // 注入预算 (ECC 机制): 截断必须在**排序之后**, 否则留下的是排序前的任意前缀。
        // 相同分数时按名字定序, 保证同一输入的输出稳定 (否则预算的「前 N 条」不稳定)。
        if filter.max_results.is_some() {
            results.sort_by(|a, b| {
                b.score
                    .partial_cmp(&a.score)
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then_with(|| a.skill.name.cmp(&b.skill.name))
            });
        }
        if let Some(max) = filter.max_results {
            results.truncate(max);
        }
        Ok(results)
    }

    /// Get all skills that the given skill depends on (recursive).
    pub fn get_dependencies(&mut self, name: &str) -> Result<Vec<ResolvedSkill>, String> {
        let index = self.load_index()?.clone(); // Arc clone：O(1)，非深克隆
        let mut visited = HashSet::new();
        let mut result = Vec::new();

        self.collect_deps(name, &index, &mut visited, &mut result)?;
        Ok(result)
    }

    /// Get all skills that depend on the given skill (reverse dependencies).
    pub fn get_dependents(&mut self, name: &str) -> Result<Vec<ResolvedSkill>, String> {
        let skills = self.list_skills()?;
        let dependents: Vec<ResolvedSkill> = skills
            .into_iter()
            .filter(|s| s.dependencies.contains(&name.to_string()))
            .collect();
        Ok(dependents)
    }

    /// Get all skills in a category.
    ///
    /// 与 `list_skills` 同为**发现面**（不做受众裁剪）：它是「按类目查全部」的
    /// 检索原语，调用方（`agent::skills::get_category`）自行决定投放给谁。
    pub fn get_category(&mut self, category: &str) -> Result<Vec<ResolvedSkill>, String> {
        let skills = self.list_skills()?;
        Ok(skills
            .into_iter()
            .filter(|s| s.category == category)
            .collect())
    }

    /// Fallback: scan filesystem without index (legacy compatibility).
    ///
    /// T5（`DESIGN-NEOCODE-T5-SKILL-2026-10-17.md` §T5-2）：跨源同名按
    /// [`nt_neocode_rules::SkillScope`] 消解（`resolve_primary` 单主——
    /// Personal＞Project＞Synced），不再「首见即胜」；同 rank 取先扫者
    /// （与纯表语义一致）。工作区源用 `WORKSPACE_SKILLS_DIR` 收敛点
    /// （旧字面量 `"skills"` 是搬迁后的断链，零命中；2026-10-17 修）。
    pub fn scan_legacy() -> Vec<ResolvedSkill> {
        let mut sources: Vec<(nt_neocode_rules::SkillScope, PathBuf)> = Vec::new();

        // Workspace skills/（收敛点：WORKSPACE_SKILLS_DIR）→ Project
        let ws = PathBuf::from(WORKSPACE_SKILLS_DIR);
        if ws.exists() {
            sources.push((nt_neocode_rules::SkillScope::Project, ws));
        }

        // ~/.neotrix/skills/ → Personal
        if let Ok(home) = std::env::var("HOME") {
            let personal = PathBuf::from(&home).join(".neotrix").join("skills");
            if personal.exists() {
                sources.push((nt_neocode_rules::SkillScope::Personal, personal));
            }
            // ~/.agents/skills/ → Synced
            let agents = PathBuf::from(&home).join(".agents").join("skills");
            if agents.exists() {
                sources.push((nt_neocode_rules::SkillScope::Synced, agents));
            }
        }

        Self::scan_legacy_from(&sources)
    }

    /// `scan_legacy` 的可注入核：调用方给显式源（测试用临时目录）。
    ///
    /// 源内首见即胜（`scan_dir_legacy` 内去重不变）；跨源同名走
    /// `resolve_primary` 消解（rank 小者胜；同 rank 先扫者胜）；输出保持
    /// 扫描序（确定性）。rank=None（Plugin）在 legacy 三源中不出现，防御性
    /// 保底＝该候选自己。
    pub fn scan_legacy_from(
        sources: &[(nt_neocode_rules::SkillScope, PathBuf)],
    ) -> Vec<ResolvedSkill> {
        let mut all: Vec<(nt_neocode_rules::SkillScope, ResolvedSkill)> = Vec::new();
        for (scope, dir) in sources {
            let mut seen = HashSet::new();
            let mut skills = Vec::new();
            Self::scan_dir_legacy(dir, &mut seen, &mut skills);
            all.extend(skills.into_iter().map(|s| (*scope, s)));
        }
        let cands: Vec<nt_neocode_rules::SkillCandidate<'_>> = all
            .iter()
            .map(|(scope, s)| nt_neocode_rules::SkillCandidate {
                scope: *scope,
                name: &s.name,
            })
            .collect();
        let mut winners: Vec<usize> = Vec::new();
        let mut decided: HashSet<String> = HashSet::new();
        for (i, (_, s)) in all.iter().enumerate() {
            let norm = nt_neocode_rules::normalize_skill_name(&s.name);
            if decided.contains(&norm) {
                continue;
            }
            decided.insert(norm);
            match nt_neocode_rules::resolve_primary(&cands, &s.name) {
                Some(w) => winners.push(w),
                None => winners.push(i),
            }
        }
        winners.sort_unstable();
        winners.into_iter().map(|i| all[i].1.clone()).collect()
    }

    // -- Private helpers --

    fn matches_filter(&self, skill: &ResolvedSkill, filter: &SkillFilter) -> bool {
        // A5 接线：受众裁剪放**第一道** —— 策略是「能不能被看见」，
        // 先过策略再判内容匹配，省掉对不可见技能的无谓打分。
        if !filter.audience.admits(&skill.invocation) {
            return false;
        }

        if let Some(ref cat) = filter.category {
            if &skill.category != cat {
                return false;
            }
        }

        if !filter.tags.is_empty() {
            let has_tag = filter.tags.iter().any(|t| skill.tags.contains(t));
            if !has_tag {
                return false;
            }
        }

        if !filter.triggers.is_empty() {
            let has_trigger = filter
                .triggers
                .iter()
                .any(|t| skill.triggers.iter().any(|st| st.contains(t)));
            if !has_trigger {
                return false;
            }
        }

        if let Some(ref query) = filter.query {
            let q = query.to_lowercase();
            let name_match = skill.name.to_lowercase().contains(&q);
            let desc_match = skill.description.to_lowercase().contains(&q);
            let tag_match = skill.tags.iter().any(|t| t.to_lowercase().contains(&q));
            if !name_match && !desc_match && !tag_match {
                return false;
            }
        }

        if filter.require_exists && !skill.exists {
            return false;
        }

        if filter.require_admitted && !skill.admission.is_admitted() {
            return false;
        }

        true
    }

    fn compute_score(&self, skill: &ResolvedSkill, filter: &SkillFilter) -> f64 {
        let mut score = 0.0;

        // Exact name match gets highest score
        if let Some(ref query) = filter.query {
            let q = query.to_lowercase();
            if skill.name.to_lowercase() == q {
                score += 100.0;
            } else if skill.name.to_lowercase().contains(&q) {
                score += 50.0;
            }
            if skill.description.to_lowercase().contains(&q) {
                score += 20.0;
            }
        }

        // Tag matches
        if !filter.tags.is_empty() {
            let tag_hits = filter
                .tags
                .iter()
                .filter(|t| skill.tags.contains(*t))
                .count();
            score += (tag_hits as f64) * 10.0;
        }

        // Trigger matches
        if !filter.triggers.is_empty() {
            let trigger_hits = filter
                .triggers
                .iter()
                .filter(|t| skill.triggers.iter().any(|st| st.contains(*t)))
                .count();
            score += (trigger_hits as f64) * 15.0;
        }

        // Bonus for existing on disk
        if skill.exists {
            score += 5.0;
        }

        // Bonus for passing the three-part intake gate (P0-2)
        if skill.admission.is_admitted() {
            score += 8.0;
        }

        // Bonus for fewer dependencies (simpler = more likely standalone)
        score += (10.0 - skill.dependencies.len() as f64).max(0.0);

        score
    }

    fn collect_deps(
        &self,
        name: &str,
        index: &SkillIndex,
        visited: &mut HashSet<String>,
        result: &mut Vec<ResolvedSkill>,
    ) -> Result<(), String> {
        if visited.contains(name) {
            return Ok(());
        }
        visited.insert(name.to_string());

        // Find the skill in the index
        for (cat_name, category) in &index.categories {
            if let Some(entry) = category.skills.get(name) {
                let file_path = index
                    .skill_index
                    .get(name)
                    .map(|idx| PathBuf::from(format!("{WORKSPACE_SKILLS_DIR}/{}", idx.file)))
                    .unwrap_or_else(|| PathBuf::from(format!("{WORKSPACE_SKILLS_DIR}/{name}")));

                let stack = single_source_stack(&file_path);
                result.push(ResolvedSkill {
                    name: name.to_string(),
                    description: entry.description.clone(),
                    path: file_path,
                    category: cat_name.clone(),
                    tags: entry.tags.clone(),
                    triggers: entry.triggers.clone(),
                    dependencies: entry.dependencies.clone(),
                    exists: false, // Not resolving in this context
                    exclusions: entry.exclusions.clone(),
                    output_contract: entry.output_contract.clone(),
                    license: entry.license.clone(),
                    admission: gate_skill(
                        &entry.triggers,
                        &entry.exclusions,
                        &entry.output_contract,
                    ),
                    invocation: SkillInvocationPolicy {
                        model_invocable: !entry.disable_model_invocation,
                        user_invocable: entry.user_invocable,
                    },
                    stack,
                });

                // Recurse into dependencies
                for dep in &entry.dependencies {
                    self.collect_deps(dep, index, visited, result)?;
                }
                break;
            }
        }

        Ok(())
    }

    fn scan_dir_legacy(dir: &Path, seen: &mut HashSet<String>, skills: &mut Vec<ResolvedSkill>) {
        if let Ok(entries) = std::fs::read_dir(dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_dir() {
                    let name = path
                        .file_name()
                        .map(|n| n.to_string_lossy().to_string())
                        .unwrap_or_default();

                    if seen.contains(&name) {
                        continue;
                    }

                    let skill_md = path.join("SKILL.md");
                    if skill_md.exists() {
                        let content = std::fs::read_to_string(&skill_md).unwrap_or_default();
                        let description = Self::extract_description_legacy(&content);
                        seen.insert(name.clone());

                        let stack = single_source_stack(&skill_md);
                        skills.push(ResolvedSkill {
                            name,
                            description,
                            path: skill_md,
                            category: String::new(),
                            tags: Vec::new(),
                            triggers: Vec::new(),
                            dependencies: Vec::new(),
                            exists: true,
                            exclusions: Vec::new(),
                            output_contract: None,
                            license: String::new(),
                            admission: SkillAdmission::NeedsWork {
                                missing_trigger: true,
                                missing_exclusion: true,
                                missing_contract: true,
                            },
                            invocation: SkillInvocationPolicy::default(),
                            stack,
                        });
                    }
                } else if let Some(ext) = path.extension() {
                    if ext == "json" {
                        if let Some(name) = path.file_stem().and_then(|s| s.to_str()) {
                            let name_owned = name.to_string();
                            if seen.contains(&name_owned) {
                                continue;
                            }
                            seen.insert(name_owned.clone());
                            let stack = single_source_stack(&path);
                            skills.push(ResolvedSkill {
                                name: name_owned,
                                description: format!(".skill.json: {}", path.display()),
                                path,
                                category: String::new(),
                                tags: Vec::new(),
                                triggers: Vec::new(),
                                dependencies: Vec::new(),
                                exists: true,
                                exclusions: Vec::new(),
                                output_contract: None,
                                license: String::new(),
                                admission: SkillAdmission::NeedsWork {
                                    missing_trigger: true,
                                    missing_exclusion: true,
                                    missing_contract: true,
                                },
                                invocation: SkillInvocationPolicy::default(),
                                stack,
                            });
                        }
                    }
                }
            }
        }
    }

    /// 2026-10-10: 解析逻辑收至 `neotrix_types::nt_skill_frontmatter`
    /// （与 gateway registry 共用唯一实现）；此处仅保留调用形状。
    fn extract_description_legacy(content: &str) -> String {
        neotrix_types::nt_skill_frontmatter::extract_skill_description(content)
    }
}

impl Default for SkillLoader {
    fn default() -> Self {
        Self::new()
    }
}

/// Convenience function: load skill by name using default loader.
pub fn load_skill(name: &str) -> Result<ResolvedSkill, String> {
    SkillLoader::new().load_skill(name)
}

/// Convenience function: list all skills using default loader.
///
/// **发现面**：不做受众裁剪（见 [`SkillLoader::list_skills`]）。
pub fn list_skills() -> Result<Vec<ResolvedSkill>, String> {
    SkillLoader::new().list_skills()
}

/// Convenience function: **投放面** —— 可向 `audience` 展示的技能。
pub fn list_visible_to(audience: SkillAudience) -> Result<Vec<ResolvedSkill>, String> {
    SkillLoader::new().list_visible_to(audience)
}

/// Convenience function: 面向模型的技能目录。
pub fn list_visible_to_model() -> Result<Vec<ResolvedSkill>, String> {
    SkillLoader::new().list_visible_to_model()
}

/// Convenience function: 用户 `/` 菜单的技能清单。
pub fn list_visible_to_user() -> Result<Vec<ResolvedSkill>, String> {
    SkillLoader::new().list_visible_to_user()
}

/// T5 菜单清单（`DESIGN-NEOCODE-T5-SKILL-2026-10-17.md` §T5-2）：索引路径优先
/// （`user_invocable` 面）；索引缺席或空 ⇒ legacy 扫描回退（与
/// `agent::skills::discover_all` 同律），仍按 `user_invocable` 过滤（legacy 默认
/// true，语义一致）。返回 `Vec` 不返回 `Result`：菜单是展示面，取不到＝空菜单
/// （调用方展示引导行），不是错误。
pub fn menu_skills() -> Vec<ResolvedSkill> {
    match SkillLoader::new().list_visible_to_user() {
        Ok(v) if !v.is_empty() => v,
        _ => SkillLoader::scan_legacy()
            .into_iter()
            .filter(|s| s.invocation.visible_to_user())
            .collect(),
    }
}

/// 技能来源标签（T5 §T5-3）：路径 → `project`/`personal`/`synced`（三历史源）。
/// 其余来源（临时目录、`with_dirs` 自定义）⇒ `None`（不猜，不谎标）。
pub fn skill_source_label(path: &Path) -> Option<&'static str> {
    let s = path.to_string_lossy();
    if s.starts_with(WORKSPACE_SKILLS_DIR) {
        return Some("project");
    }
    if s.contains(".neotrix/skills") {
        return Some("personal");
    }
    if s.contains(".agents/skills") {
        return Some("synced");
    }
    None
}

/// Convenience function: search skills using default loader.
pub fn search_skills(filter: &SkillFilter) -> Result<Vec<SearchResult>, String> {
    SkillLoader::new().search_skills(filter)
}

/// Convenience function: get dependencies of a skill.
pub fn get_dependencies(name: &str) -> Result<Vec<ResolvedSkill>, String> {
    SkillLoader::new().get_dependencies(name)
}

/// Convenience function: get skills in a category.
pub fn get_category(category: &str) -> Result<Vec<ResolvedSkill>, String> {
    SkillLoader::new().get_category(category)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_skill_loader_new() {
        let loader = SkillLoader::new();
        // 原断言 `!skill_dirs.is_empty()` 依赖**运行机器**: SkillLoader::new() 只收录
        // 存在的目录($HOME/.neotrix/skills 等), 于是在没装 skill 的机器/CI 上必然失败,
        // 也会被并发改 HOME 的其它测试(全仓 6 处 set_var("HOME"))打中 —— 这不是本测试
        // 该关心的事。改为断言真正的不变量: **收录进来的目录都真实存在**。
        // 机器无关, 且仍能抓住「收录了不存在的路径」这种真 bug。
        for d in &loader.skill_dirs {
            assert!(d.is_dir(), "收录了不存在的目录: {}", d.display());
        }
        // 显式目录构造仍应原样保留
        let explicit = SkillLoader::with_dirs(vec![PathBuf::from("/tmp/x")]);
        assert_eq!(explicit.skill_dirs.len(), 1);
    }

    #[test]
    fn test_scan_legacy() {
        let skills = SkillLoader::scan_legacy();
        // 机器无关不变量：返回的每条路径真实存在（源目录缺席 ⇒ 空表，不炸）。
        for s in &skills {
            assert!(s.path.exists(), "返回了不存在的路径: {}", s.path.display());
        }
        // 本仓语境（plugins/skills 在）：工作区技能应可被发现。
        // （旧断言 `!exists("skills")` vacuous；stale 字面量回归时本断言红。）
        if Path::new(WORKSPACE_SKILLS_DIR).exists() {
            assert!(!skills.is_empty(), "有工作区技能目录却零发现＝断链");
        }
    }

    /// T5 测试夹具：造一个具名技能目录，返回 SKILL.md 路径。
    fn t5_mk_skill(dir: &Path, name: &str, body: &str) -> PathBuf {
        let d = dir.join(name);
        std::fs::create_dir_all(&d).expect("mkdir skill");
        let md = d.join("SKILL.md");
        std::fs::write(&md, body).expect("write SKILL.md");
        md
    }

    #[test]
    fn test_scan_legacy_from_shadow_personal_beats_project() {
        // T5 §T5-7 探针①：摘 scope 消解（回退首见即胜）⇒ 本断言红。
        use nt_neocode_rules::SkillScope;
        let base = std::env::temp_dir().join(format!("nt_t5_shadow_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let proj = base.join("proj");
        let personal = base.join("personal");
        let agents = base.join("agents");
        let proj_md = t5_mk_skill(&proj, "demo", "# demo\nproject 版");
        let pers_md = t5_mk_skill(&personal, "demo", "# demo\npersonal 版");
        let synced_md = t5_mk_skill(&agents, "demo", "# demo\nsynced 版");
        let sources = vec![
            (SkillScope::Project, proj),
            (SkillScope::Personal, personal),
            (SkillScope::Synced, agents),
        ];
        let skills = SkillLoader::scan_legacy_from(&sources);
        assert_eq!(skills.len(), 1, "三个同名源只留胜者");
        assert_eq!(
            skills[0].path, pers_md,
            "Personal(rank 1) 压 Project(2)/Synced(4)"
        );
        assert_ne!(skills[0].path, proj_md);
        assert_ne!(skills[0].path, synced_md);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn test_scan_legacy_from_same_rank_first_wins_after_normalize() {
        // 同 rank：首见胜；名归一后同名（"De Mo" vs "demo"）只留一。
        use nt_neocode_rules::SkillScope;
        let base = std::env::temp_dir().join(format!("nt_t5_rank_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let a = t5_mk_skill(&base.join("a"), "De Mo", "# De Mo\nA 版");
        let b = t5_mk_skill(&base.join("b"), "demo", "# demo\nB 版");
        let sources = vec![
            (SkillScope::Project, base.join("a")),
            (SkillScope::Project, base.join("b")),
        ];
        let skills = SkillLoader::scan_legacy_from(&sources);
        assert_eq!(skills.len(), 1, "归一等同名只留一（同 rank 先见胜）");
        assert_eq!(skills[0].path, a);
        assert_ne!(skills[0].path, b);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn test_scan_legacy_from_distinct_names_kept() {
        use nt_neocode_rules::SkillScope;
        let base = std::env::temp_dir().join(format!("nt_t5_keep_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let x = t5_mk_skill(&base.join("p"), "alpha", "# alpha\n");
        let y = t5_mk_skill(&base.join("q"), "beta", "# beta\n");
        let sources = vec![
            (SkillScope::Project, base.join("p")),
            (SkillScope::Synced, base.join("q")),
        ];
        let skills = SkillLoader::scan_legacy_from(&sources);
        let paths: Vec<PathBuf> = skills.iter().map(|s| s.path.clone()).collect();
        assert_eq!(skills.len(), 2, "异名不互吞");
        assert!(paths.contains(&x) && paths.contains(&y));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn test_skill_source_label() {
        assert_eq!(
            skill_source_label(Path::new("plugins/skills/demo/SKILL.md")),
            Some("project")
        );
        assert_eq!(
            skill_source_label(Path::new("/home/u/.neotrix/skills/demo/SKILL.md")),
            Some("personal")
        );
        assert_eq!(
            skill_source_label(Path::new("/home/u/.agents/skills/demo/SKILL.md")),
            Some("synced")
        );
        assert_eq!(skill_source_label(Path::new("/tmp/other/SKILL.md")), None);
    }

    #[test]
    fn test_extract_description_legacy() {
        let content = "---\nname: test\ndescription: A test skill\n---\n# Title";
        assert_eq!(
            SkillLoader::extract_description_legacy(content),
            "A test skill"
        );
    }

    #[test]
    fn test_extract_description_fallback() {
        let content = "# Title\ndescription: Fallback description";
        assert_eq!(
            SkillLoader::extract_description_legacy(content),
            "Fallback description"
        );
    }

    // ── skill_index 路径式 key 解析（2026-09-28 bug fix 固化）──
    //
    // 现场：`skill_index` 的 key 是路径式（`architecture-auditor/diagnose`），
    // `categories.<cat>.skills` 的 key 是裸名（`diagnose`）。旧代码只用裸名查
    // ⇒ 嵌套技能全部落空，退化成 `skills/<裸名>` 这种不存在的路径。
    // 实测 45/58 解析失败，`ResolvedSkill.exists=false`。

    fn index_with_path_keys() -> SkillIndex {
        let mut skill_index = HashMap::new();
        for (key, file) in [
            ("architecture-auditor", "architecture-auditor/SKILL.md"),
            (
                "architecture-auditor/diagnose",
                "architecture-auditor/diagnose/SKILL.md",
            ),
        ] {
            skill_index.insert(
                key.to_string(),
                SkillIndexEntry {
                    category: "architecture-auditor".into(),
                    file: file.into(),
                },
            );
        }
        let mut skills = HashMap::new();
        for name in ["architecture-auditor", "diagnose"] {
            skills.insert(
                name.to_string(),
                SkillEntry {
                    description: "d".into(),
                    tags: vec![],
                    triggers: vec![],
                    dependencies: vec![],
                    exclusions: vec![],
                    output_contract: None,
                    license: String::new(),
                    requirements: Vec::new(),
                    disable_model_invocation: false,
                    user_invocable: true,
                },
            );
        }
        let mut categories = HashMap::new();
        categories.insert(
            "architecture-auditor".to_string(),
            SkillCategory {
                description: "c".into(),
                tags: vec![],
                skills,
            },
        );
        SkillIndex {
            version: "1.0.0".into(),
            generated: "2026-09-28".into(),
            categories,
            skill_index,
        }
    }

    #[test]
    fn test_skill_index_path_key_resolution() {
        // 用真实临时目录当 skill 根，让 exists 判定有意义。
        let tmp = std::env::temp_dir().join(format!("nt_skill_loader_pathkey_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("architecture-auditor/diagnose"))
            .expect("create nested skill dir");
        std::fs::write(tmp.join("architecture-auditor/SKILL.md"), "top").expect("write top");
        std::fs::write(
            tmp.join("architecture-auditor/diagnose/SKILL.md"),
            "nested",
        )
        .expect("write nested");

        let loader = SkillLoader::with_dirs(vec![tmp.clone()]);
        let resolved = loader.resolve_from_index(&index_with_path_keys());
        assert_eq!(resolved.len(), 2);

        // 关键断言：嵌套技能必须落在真实路径上，而不是 `skills/diagnose`。
        let diag = resolved
            .iter()
            .find(|s| s.name == "diagnose")
            .expect("diagnose 应被解析出来");
        assert_eq!(
            diag.path,
            tmp.join("architecture-auditor/diagnose/SKILL.md"),
            "路径式 key 未被解析 —— 回退到了裸名路径"
        );
        assert!(diag.exists, "嵌套技能应存在");

        // 顶层技能（key 恰好等于裸名）也必须正确
        let top = resolved
            .iter()
            .find(|s| s.name == "architecture-auditor")
            .expect("顶层技能应被解析出来");
        assert_eq!(top.path, tmp.join("architecture-auditor/SKILL.md"));
        assert!(top.exists, "顶层技能应存在");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    // ── 调用策略（2026-09-28 吸收）──

    #[test]
    fn test_invocation_policy_four_combinations() {
        // 四个组合全部合法，包括「两者皆不暴露」（仅受信调用方可取用）。
        // 语义恒等式，故期望值直接由输入推导 —— 手写第三四列反而容易把
        // `model_invocable` 与 `disable_model_invocation` 的极性写反（本轮就翻过一次）。
        for (disable_model, user_invocable) in
            [(false, true), (true, true), (true, false), (false, false)]
        {
            let p = SkillInvocationPolicy {
                model_invocable: !disable_model,
                user_invocable,
            };
            assert_eq!(p.visible_to_model(), !disable_model, "disable_model={disable_model}");
            assert_eq!(p.visible_to_user(), user_invocable);
            assert_eq!(
                p.is_trusted_only(),
                disable_model && !user_invocable,
                "is_trusted_only == (禁止模型 且 不对用户暴露)"
            );
        }
    }

    #[test]
    fn test_invocation_policy_default_is_permissive() {
        // 既有 index.json 无这两个 key ⇒ 行为必须与吸收前一致（最宽松）。
        let d = SkillInvocationPolicy::default();
        assert!(d.visible_to_model() && d.visible_to_user());
        assert!(!d.is_trusted_only());
    }

    #[test]
    fn test_entry_invocation_derives_from_serde_fields() {
        // serde 缺省：disable_model_invocation=false / user_invocable=true
        let e: SkillEntry =
            serde_json::from_str(r#"{"description":"d","tags":[]}"#).expect("parse");
        assert!(!e.disable_model_invocation);
        assert!(e.user_invocable, "user_invocable 缺省必须是 true");
    }

    #[test]
    fn test_entry_invocation_honors_explicit_false() {
        // 显式 false 必须被解析成 false（不能被 default 覆盖）——
        // 这是「对模型隐藏但用户可调」这一组合的表达力所在。
        let e: SkillEntry = serde_json::from_str(
            r#"{"description":"d","tags":[],"user_invocable":false}"#,
        )
        .expect("parse");
        assert!(!e.user_invocable);
    }

    // -- P0-2 三段式门禁 --

    fn gated_entry() -> SkillEntry {
        SkillEntry {
            description: "d".into(),
            tags: vec![],
            triggers: vec!["合并".into()],
            dependencies: vec![],
            exclusions: vec!["不用于删除".into()],
            output_contract: Some("JSON".into()),
            license: String::new(),
            requirements: Vec::new(),
            disable_model_invocation: false,
            user_invocable: true,
        }
    }

    #[test]
    fn test_gate_admitted() {
        let e = gated_entry();
        assert_eq!(
            gate_skill(&e.triggers, &e.exclusions, &e.output_contract),
            SkillAdmission::Admitted
        );
    }

    #[test]
    fn test_gate_missing_parts() {
        assert_eq!(
            gate_skill(&[], &["x".into()], &Some("y".into())),
            SkillAdmission::NeedsWork {
                missing_trigger: true,
                missing_exclusion: false,
                missing_contract: false,
            }
        );
        assert_eq!(
            gate_skill(&["x".into()], &[], &None),
            SkillAdmission::NeedsWork {
                missing_trigger: false,
                missing_exclusion: true,
                missing_contract: true,
            }
        );
        // 空白契约视同缺失
        assert!(
            gate_skill(&["x".into()], &["y".into()], &Some("  ".into()))
                == SkillAdmission::NeedsWork {
                    missing_trigger: false,
                    missing_exclusion: false,
                    missing_contract: true,
                }
        );
    }

    #[test]
    fn test_admission_scoring_bonus() {
        let loader = SkillLoader::new();
        let admitted = ResolvedSkill {
            name: "a".into(),
            description: String::new(),
            path: PathBuf::new(),
            category: String::new(),
            tags: Vec::new(),
            triggers: Vec::new(),
            dependencies: Vec::new(),
            exists: false,
            exclusions: Vec::new(),
            output_contract: None,
            license: String::new(),
            admission: SkillAdmission::Admitted,
        
            invocation: SkillInvocationPolicy::default(),
            stack: Vec::new(),
};
        let needs_work = ResolvedSkill {
            admission: SkillAdmission::NeedsWork {
                missing_trigger: true,
                missing_exclusion: true,
                missing_contract: true,
            },
            invocation: SkillInvocationPolicy::default(),
            stack: Vec::new(),
            ..admitted.clone()
        };
        let filter = SkillFilter::default();
        let admitted_score = loader.compute_score(&admitted, &filter);
        let needs_work_score = loader.compute_score(&needs_work, &filter);
        assert!(admitted_score - needs_work_score >= 8.0);
    }

    // -- T35 E轨：license 透传＋官方去重占位 --

    fn official_skill(name: &str) -> ResolvedSkill {
        ResolvedSkill {
            name: name.to_string(),
            description: String::new(),
            path: PathBuf::new(),
            category: String::new(),
            tags: vec!["official".to_string()],
            triggers: Vec::new(),
            dependencies: Vec::new(),
            exists: true,
            exclusions: Vec::new(),
            output_contract: None,
            license: "MIT".to_string(),
            admission: SkillAdmission::NeedsWork {
                missing_trigger: true,
                missing_exclusion: true,
                missing_contract: true,
            },
            invocation: SkillInvocationPolicy::default(),
            stack: Vec::new(),
        }
    }

    #[test]
    fn test_is_official_converged() {
        let existing = vec![official_skill("DataSync")];
        // 同名大小写不敏感＋official 近似即 true
        assert!(is_official_converged("datasync", &existing));
        assert!(is_official_converged("DATASYNC", &existing));
        // 不同名即 false
        assert!(!is_official_converged("other", &existing));
        // 同名但无 official tag 即 false
        let mut plain = official_skill("DataSync");
        plain.tags = Vec::new();
        assert!(!is_official_converged("datasync", &[plain]));
        // 空表即 false
        let empty: Vec<ResolvedSkill> = Vec::new();
        assert!(!is_official_converged("datasync", &empty));
    }

    #[test]
    fn test_resolve_skill_name_priority() {
        // N2：同名跨类时 official > 已准入 > 类别字典序（全确定，无随机）。
        let mut official = official_skill("dup");
        official.category = "zzz".to_string();
        let mut admitted = official_skill("dup");
        admitted.tags = Vec::new();
        admitted.category = "aaa".to_string();
        admitted.admission = SkillAdmission::Admitted;
        let mut plain = official_skill("dup");
        plain.tags = Vec::new();
        plain.category = "mmm".to_string();
        // 顺序故意打乱：赢家必须与输入序无关。
        let skills = vec![plain.clone(), admitted.clone(), official.clone()];
        let winner = resolve_skill_name("dup", &skills).expect("winner");
        assert_eq!(winner.category, "zzz");
        // 去掉 official：已准入赢，哪怕类别靠后。
        let skills = vec![plain.clone(), admitted.clone()];
        let winner = resolve_skill_name("dup", &skills).expect("winner");
        assert_eq!(winner.category, "aaa");
        // 全不达标：类别字典序兜底。
        let mut b = plain.clone();
        b.category = "b".to_string();
        let mut a = plain.clone();
        a.category = "a".to_string();
        let pool = vec![b, a];
        let winner = resolve_skill_name("dup", &pool).expect("winner");
        assert_eq!(winner.category, "a");
        // 名归一走 rules 单主（B4：Claude 律大小写/空白不敏感；旧精确相等已退役）。
        assert!(resolve_skill_name("DUP", &skills).is_some(), "大小写归一命中");
        assert!(resolve_skill_name("  dup ", &skills).is_some(), "空白归一命中");
        assert!(resolve_skill_name("dup", &[]).is_none());
    }

    #[test]
    fn test_skill_entry_t35_license_serde() {
        // 旧快照（无 license）兼容且落默认空串
        let old_json = r#"{"description":"d","tags":[],"triggers":["t"],"dependencies":[],"exclusions":["e"],"output_contract":"JSON"}"#;
        let parsed: SkillEntry = match serde_json::from_str(old_json) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "old snapshot must parse: {e}");
                return;
            }
        };
        assert!(parsed.license.is_empty());
        // 非默认往返
        let mut full = parsed;
        full.license = "Apache-2.0".to_string();
        let value = match serde_json::to_value(&full) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "serialize must succeed: {e}");
                return;
            }
        };
        let back: SkillEntry = match serde_json::from_value(value) {
            Ok(v) => v,
            Err(e) => {
                assert!(false, "round-trip must parse: {e}");
                return;
            }
        };
        assert_eq!(back.license, "Apache-2.0");
    }

    // ── A5：调用策略接线（投放面强制，发现面保持完整）──

    /// 一条 index，含四个调用策略组合各一，外加各自独立的触发词。
    fn policy_index() -> SkillIndex {
        let mk = |desc: &str, disable_model: bool, user_invocable: bool| SkillEntry {
            description: desc.into(),
            tags: vec![],
            triggers: vec![format!("trig-{}", desc)],
            dependencies: vec![],
            exclusions: vec!["不用于删除".into()],
            output_contract: Some("JSON".into()),
            license: String::new(),
            requirements: Vec::new(),
            disable_model_invocation: disable_model,
            user_invocable,
        };
        // name 即 desc，四组极性齐全
        let mut skills = HashMap::new();
        for (name, dm, ui) in [
            ("both", false, true),   // 两面都可见
            ("no-model", true, true), // 只对用户可见
            ("no-user", false, false), // 只对模型可见
            ("neither", true, false), // 仅受信调用方
        ] {
            skills.insert(name.to_string(), mk(name, dm, ui));
        }
        let mut skill_index = HashMap::new();
        for name in ["both", "no-model", "no-user", "neither"] {
            skill_index.insert(
                name.to_string(),
                SkillIndexEntry {
                    category: "pol".into(),
                    file: format!("{}/SKILL.md", name),
                },
            );
        }
        let mut categories = HashMap::new();
        categories.insert(
            "pol".to_string(),
            SkillCategory {
                description: "c".into(),
                tags: vec![],
                skills,
            },
        );
        SkillIndex {
            version: "1.0.0".into(),
            generated: "2026-10-05".into(),
            categories,
            skill_index,
        }
    }

    fn names(skills: &[ResolvedSkill]) -> Vec<String> {
        let mut v: Vec<String> = skills.iter().map(|s| s.name.clone()).collect();
        v.sort();
        v
    }

    #[test]
    fn test_discovery_surface_keeps_all_four_combinations() {
        // 发现面不得丢条目：隐藏项仍「存在」，否则 conscious tick 的
        // active_skills 与 SkillsEngine::init 的计数都会失真。
        let loader = SkillLoader::with_dirs(vec![PathBuf::from("/nonexistent-nt-dir")]);
        let all = loader.resolve_from_index(&policy_index());
        assert_eq!(
            names(&all),
            vec!["both", "neither", "no-model", "no-user"],
            "发现面必须返回全部四条"
        );
    }

    #[test]
    fn test_model_surface_excludes_disable_model_invocation() {
        let loader = SkillLoader::with_dirs(vec![PathBuf::from("/nonexistent-nt-dir")]);
        let model: Vec<ResolvedSkill> = loader
            .resolve_from_index(&policy_index())
            .into_iter()
            .filter(|s| s.invocation.visible_to_model())
            .collect();
        assert_eq!(
            names(&model),
            vec!["both", "no-user"],
            "disable_model_invocation 的技能不得对模型可见"
        );
    }

    #[test]
    fn test_user_surface_excludes_non_user_invocable() {
        let loader = SkillLoader::with_dirs(vec![PathBuf::from("/nonexistent-nt-dir")]);
        let user: Vec<ResolvedSkill> = loader
            .resolve_from_index(&policy_index())
            .into_iter()
            .filter(|s| s.invocation.visible_to_user())
            .collect();
        assert_eq!(
            names(&user),
            vec!["both", "no-model"],
            "user_invocable=false 的技能不得作为用户命令出现"
        );
    }

    #[test]
    fn test_trusted_surface_sees_everything() {
        let loader = SkillLoader::with_dirs(vec![PathBuf::from("/nonexistent-nt-dir")]);
        let trusted: Vec<ResolvedSkill> = loader
            .resolve_from_index(&policy_index())
            .into_iter()
            .filter(|s| SkillAudience::Trusted.admits(&s.invocation))
            .collect();
        assert_eq!(names(&trusted).len(), 4, "受信面按名取用不受策略限制");
    }

    #[test]
    fn test_audience_admits_is_the_single_verdict_point() {
        // 四组合 × 三受众的完整真值表（期望值按语义手推，与实现独立）。
        // (disable_model, user_invocable) -> (Model, User, Trusted)
        let cases = [
            (false, true, true, true, true),
            (true, true, false, true, true),
            (false, false, true, false, true),
            (true, false, false, false, true),
        ];
        for (dm, ui, want_model, want_user, want_trusted) in cases {
            let p = SkillInvocationPolicy {
                model_invocable: !dm,
                user_invocable: ui,
            };
            assert_eq!(
                SkillAudience::Model.admits(&p),
                want_model,
                "disable_model={dm}"
            );
            assert_eq!(SkillAudience::User.admits(&p), want_user, "user_invocable={ui}");
            assert_eq!(SkillAudience::Trusted.admits(&p), want_trusted);
        }
    }

    #[test]
    fn test_search_default_audience_hides_disable_model_skill() {
        // 端到端过 search_skills（唯一生产消费者是 SkillRegistry::match_trigger）。
        // 用真实临时目录 + 真实 index.json，避免依赖 resolve_from_index 的
        // 内部路径而漏掉「策略真的落到 search 上」这一层。
        let dir = std::env::temp_dir().join(format!("nt_skill_loader_policy_search_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        let json = serde_json::to_string(&policy_index()).expect("ser");
        std::fs::write(dir.join("index.json"), json).expect("write index");

        let mut loader = SkillLoader::with_dirs(vec![dir.clone()]);

        // 触发词命中全部四条；默认受众 = Model ⇒ 只能看到两条。
        let filter = SkillFilter {
            triggers: vec!["trig-".to_string()],
            ..Default::default()
        };
        let default_audience: Vec<String> = match loader.search_skills(&filter) {
            Ok(results) => results.into_iter().map(|r| r.skill.name).collect(),
            Err(e) => {
                assert!(false, "search must succeed: {e}");
                return;
            }
        };
        let mut sorted = default_audience.clone();
        sorted.sort();
        assert_eq!(sorted, vec!["both", "no-user"], "默认受众应裁掉 disable_model");

        // 显式 Trusted ⇒ 全部可见（同一批 index，只差受众参数）。
        let trusted = SkillFilter {
            triggers: vec!["trig-".to_string()],
            audience: SkillAudience::Trusted,
            ..Default::default()
        };
        let trusted_names: Vec<String> = match loader.search_skills(&trusted) {
            Ok(results) => results.into_iter().map(|r| r.skill.name).collect(),
            Err(e) => {
                assert!(false, "search must succeed: {e}");
                return;
            }
        };
        let mut sorted_trusted = trusted_names.clone();
        sorted_trusted.sort();
        assert_eq!(sorted_trusted.len(), 4, "受信受众应看到全部");

        // 发现面仍然完整（不受 search 的裁剪影响）。
        let discovered = match loader.list_skills() {
            Ok(v) => names(&v),
            Err(e) => {
                assert!(false, "list must succeed: {e}");
                return;
            }
        };
        assert_eq!(discovered.len(), 4, "list_skills 是发现面，不得裁剪");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_list_visible_to_applies_policy_end_to_end() {
        let dir = std::env::temp_dir().join(format!("nt_skill_loader_policy_visible_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(
            dir.join("index.json"),
            serde_json::to_string(&policy_index()).expect("ser"),
        )
        .expect("write index");

        let mut loader = SkillLoader::with_dirs(vec![dir.clone()]);
        assert_eq!(
            names(&loader.list_visible_to_model().expect("model")),
            vec!["both", "no-user"]
        );
        assert_eq!(
            names(&loader.list_visible_to_user().expect("user")),
            vec!["both", "no-model"]
        );
        assert_eq!(
            names(&loader.list_visible_to(SkillAudience::Trusted).expect("trusted")),
            vec!["both", "neither", "no-model", "no-user"]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_load_skill_by_name_reaches_hidden_skill() {
        // 「两面都不暴露」的技能仍须能被受信调用方按名取到 —— 这是策略
        // 文档里明确的第三种合法状态（is_trusted_only）。
        let dir = std::env::temp_dir().join(format!("nt_skill_loader_policy_byname_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(
            dir.join("index.json"),
            serde_json::to_string(&policy_index()).expect("ser"),
        )
        .expect("write index");

        let mut loader = SkillLoader::with_dirs(vec![dir.clone()]);
        let got = loader.load_skill("neither");
        assert!(
            got.as_ref().map(|s| s.invocation.is_trusted_only()) == Ok(true),
            "按名取用必须成功且标记为 trusted_only，实际 {:?}",
            got.as_ref().map(|s| &s.invocation)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ── A5：进程级 index 缓存的隔离与失效 ──

    fn write_min_index(dir: &Path, name: &str) {
        let mut skills = HashMap::new();
        skills.insert(
            name.to_string(),
            SkillEntry {
                description: "d".into(),
                tags: vec![],
                triggers: vec![],
                dependencies: vec![],
                exclusions: vec![],
                output_contract: None,
                license: String::new(),
                requirements: Vec::new(),
                disable_model_invocation: false,
                user_invocable: true,
            },
        );
        let mut skill_index = HashMap::new();
        skill_index.insert(
            name.to_string(),
            SkillIndexEntry {
                category: "c".into(),
                file: format!("{}/SKILL.md", name),
            },
        );
        let mut categories = HashMap::new();
        categories.insert(
            "c".to_string(),
            SkillCategory {
                description: "c".into(),
                tags: vec![],
                skills,
            },
        );
        let idx = SkillIndex {
            version: "1.0.0".into(),
            generated: "2026-10-05".into(),
            categories,
            skill_index,
        };
        std::fs::write(
            dir.join("index.json"),
            serde_json::to_string(&idx).expect("ser"),
        )
        .expect("write index");
    }

    #[test]
    fn test_index_cache_does_not_leak_between_dirs() {
        // 两个不同绝对路径 ⇒ 两条独立缓存条目。证明缓存键是路径而非内容/单例。
        let a = std::env::temp_dir().join(format!("nt_skill_cache_iso_a_{}", std::process::id()));
        let b = std::env::temp_dir().join(format!("nt_skill_cache_iso_b_{}", std::process::id()));
        for d in [&a, &b] {
            let _ = std::fs::remove_dir_all(d);
            std::fs::create_dir_all(d).expect("mkdir");
        }
        write_min_index(&a, "skill-a");
        write_min_index(&b, "skill-b");

        // 交替构造 loader，模拟「每次调用新建 SkillLoader」的真实用法。
        for _ in 0..3 {
            assert_eq!(
                names(&SkillLoader::with_dirs(vec![a.clone()]).list_skills().expect("a")),
                vec!["skill-a"]
            );
            assert_eq!(
                names(&SkillLoader::with_dirs(vec![b.clone()]).list_skills().expect("b")),
                vec!["skill-b"]
            );
        }
        let _ = std::fs::remove_dir_all(&a);
        let _ = std::fs::remove_dir_all(&b);
    }

    #[test]
    fn test_index_cache_invalidates_on_rewrite() {
        // 同路径重写 index.json ⇒ 新内容必须可见（缓存不得变成陈旧真相）。
        let dir = std::env::temp_dir().join(format!("nt_skill_cache_invalidate_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        write_min_index(&dir, "v1");
        assert_eq!(
            names(&SkillLoader::with_dirs(vec![dir.clone()]).list_skills().expect("first")),
            vec!["v1"]
        );

        write_min_index(&dir, "v2-longer-name-to-change-len");
        assert_eq!(
            names(&SkillLoader::with_dirs(vec![dir.clone()]).list_skills().expect("second")),
            vec!["v2-longer-name-to-change-len"],
            "重写后必须读到新 index（len 变化 ⇒ 缓存失效）"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_missing_index_still_errors() {
        // 缓存不得把「找不到」也缓存住：目录不存在必须照旧报错。
        let mut loader = SkillLoader::with_dirs(vec![PathBuf::from("/nonexistent-nt-dir-xyz")]);
        assert!(loader.load_index().is_err());
        assert!(loader.list_skills().is_err());
    }

    #[test]
    fn test_resolve_from_index_with_empty_dirs_does_not_panic() {
        // `with_dirs(vec![])` + 外部注入 index：旧代码在此处索引 skill_dirs[0]
        // ⇒ panic。resolve_from_index 是 pub，属可达路径。
        let loader = SkillLoader::with_dirs(Vec::new());
        let resolved = loader.resolve_from_index(&policy_index());
        assert_eq!(resolved.len(), 4, "空目录列表下仍应解析出全部条目");
    }

    /// 注入预算 (ECC 机制): 截断必须发生在**排序之后** ⇒ 留下最相关的 N 条。
    ///
    /// 变异证据: 把 `search_skills` 里的 truncate 挪到排序之前 (或删掉排序)
    /// ⇒ 本测试红。
    #[test]
    fn test_search_skills_max_results_keeps_top_scored() {
        let dir = std::env::temp_dir().join(format!(
            "nt_skill_loader_budget_{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");

        // 两条描述都含查询词 "zzz" ⇒ 两条都过 query 过滤 (否则只有 zzz 能过,
        // 截断无差别, 断言就成恒真)。分数差异来自「名字命中」vs「仅描述命中」。
        let mk = |name: &str| SkillEntry {
            description: format!("{name} mentions zzz"),
            tags: vec![],
            triggers: vec!["trig".into()],
            dependencies: vec![],
            exclusions: vec![],
            output_contract: Some("JSON".into()),
            license: String::new(),
            requirements: Vec::new(),
            disable_model_invocation: false,
            user_invocable: true,
        };
        let mut skills = HashMap::new();
        skills.insert("aaa".to_string(), mk("aaa"));
        skills.insert("zzz".to_string(), mk("zzz"));
        let mut skill_index = HashMap::new();
        for name in ["aaa", "zzz"] {
            skill_index.insert(
                name.to_string(),
                SkillIndexEntry {
                    category: "c".into(),
                    file: format!("{name}/SKILL.md"),
                },
            );
        }
        let mut categories = HashMap::new();
        categories.insert(
            "c".to_string(),
            SkillCategory {
                description: "c".into(),
                tags: vec![],
                skills,
            },
        );
        let index = SkillIndex {
            version: "1.0.0".into(),
            generated: "2026-10-05".into(),
            categories,
            skill_index,
        };
        std::fs::write(
            dir.join("index.json"),
            serde_json::to_string(&index).expect("ser"),
        )
        .expect("write index");

        let mut loader = SkillLoader::with_dirs(vec![dir.clone()]);

        // 两条都命中触发词 (+15); 只有 zzz 的名字命中查询词 (+50) ⇒ zzz 更相关。
        let filter = SkillFilter {
            query: Some("zzz".to_string()),
            triggers: vec!["trig".to_string()],
            max_results: Some(1),
            ..Default::default()
        };
        let results = match loader.search_skills(&filter) {
            Ok(r) => r,
            Err(e) => {
                assert!(false, "search must succeed: {e}");
                return;
            }
        };
        assert_eq!(results.len(), 1, "max_results=1 只能留一条");
        assert_eq!(
            results[0].skill.name, "zzz",
            "必须留下最相关的那条 (名字命中查询词), 实得 {}",
            results[0].skill.name
        );

        // 预算缺省 = 不限 (保持既有行为)。
        let no_budget = SkillFilter {
            query: Some("zzz".to_string()),
            triggers: vec!["trig".to_string()],
            ..Default::default()
        };
        let all = match loader.search_skills(&no_budget) {
            Ok(r) => r,
            Err(e) => {
                assert!(false, "search must succeed: {e}");
                return;
            }
        };
        assert_eq!(all.len(), 2, "无预算时不得截断");

        // 预算 0 ⇒ 零注入 (合法的空注入决策, 不退化成返回全部)。
        let zero = SkillFilter {
            query: Some("zzz".to_string()),
            triggers: vec!["trig".to_string()],
            max_results: Some(0),
            ..Default::default()
        };
        let none = match loader.search_skills(&zero) {
            Ok(r) => r,
            Err(e) => {
                assert!(false, "search must succeed: {e}");
                return;
            }
        };
        assert!(none.is_empty(), "max_results=0 必须零注入");

        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod skill_requirements_tests {
    use super::{meets_requirements, unsatisfied_requirements};

    fn v(items: &[&str]) -> Vec<String> { items.iter().map(|s| (*s).to_owned()).collect() }

    /// 主路径：声明的 gpu 缺失 ⇒ 报出且**不可用**。
    #[test]
    fn 缺前置条件判不可用() {
        assert_eq!(unsatisfied_requirements(&v(&["gpu"]), &v(&["cpu"])), v(&["gpu"]));
        assert!(!meets_requirements(&v(&["gpu"]), &v(&["cpu"])));
    }

    /// 全部满足 ⇒ 可用（空 vec 的**正确**读法在此）。
    #[test]
    fn 满足前置条件判可用() {
        assert!(meets_requirements(&v(&["gpu", "net"]), &v(&["net", "gpu"])));
        assert!(meets_requirements(&v(&[]), &v(&[])), "未声明要求 ⇒ 可用");
    }

    /// 大小写/空白**不得**造成误判 —— 声明写歪不该让技能被误杀。
    #[test]
    fn 大小写与空白不误判() {
        assert!(meets_requirements(&v(&[" GPU "]), &v(&["gpu"])));
    }

    /// **空白要求项不算已满足** —— 声明写坏了要报出来，
    ///    不能当「没要求」静默放行（本仓一路在治的静默降级）。
    #[test]
    fn 空白要求项被报出而非静默放行() {
        assert_eq!(unsatisfied_requirements(&v(&["   "]), &v(&["gpu"])), v(&["   "]));
        assert!(!meets_requirements(&v(&[""]), &v(&["gpu"])));
    }

    /// 门必须能返 false —— 若恒真则本门结构上不可能失败。
    #[test]
    fn 门双向可失败() {
        assert!(!meets_requirements(&v(&["gpu"]), &v(&[])));
        assert!(meets_requirements(&v(&[]), &v(&[])));
    }

}

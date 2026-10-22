//! Skill Registry — SKILL.md Discovery and Activation
//!
//! Implements the Cursor/Copilot/Windsurf pattern: domain-specific instruction
//! bundles that agents can discover and apply. Stored as markdown files.
//!
//! # Architecture
//! ```text
//! ┌─────────────────────────────────────────────┐
//! │            Skill Registry                    │
//! │  ┌──────────┐  ┌──────────┐  ┌──────────┐  │
//! │  │ Discovery│  │  Loader  │  │ Activator│  │
//! │  │  Engine  │  │  Engine  │  │  Engine  │  │
//! │  └──────────┘  └──────────┘  └──────────┘  │
//! │       ↓              ↓              ↓        │
//! │  ┌──────────────────────────────────────┐   │
//! │  │        SKILL.md Parser               │   │
//! │  └──────────────────────────────────────┘   │
//! └─────────────────────────────────────────────┘
//! ```
//!
//! # Skill Locations (Priority Order)
//! 1. `.neotrix/skills/` — Project-level skills
//! 2. `~/.neotrix/skills/` — User-level skills
//! 3. Built-in skills — System-provided skills
//!
//! # Safety
//! - All file operations are safe
//! - No unsafe code (R-P1)

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
// 2026-10-10: frontmatter 解析唯一实现收至 neotrix-types（与 core skill_loader 共用）。
// 本地查询/激活语义保留（机制不同，不合）。
pub use neotrix_types::nt_skill_frontmatter::{SkillFrontmatter, parse_skill_md};
use tokio::sync::RwLock;

// ============================================================================
// Core Types
// ============================================================================

/// Skill scope (where the skill is defined)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum SkillScope {
    /// Built-in system skills
    BuiltIn,
    /// User-level skills (~/.neotrix/skills/)
    User,
    /// Project-level skills (.neotrix/skills/)
    Project,
    /// Team-level skills (shared via VCS)
    Team,
}

/// Skill activation trigger
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum SkillTrigger {
    /// Manual activation (user explicitly invokes)
    Manual,
    /// Auto-activation based on task type
    Auto { task_patterns: Vec<String> },
    /// File-based activation (when specific files are modified)
    FileBased { file_patterns: Vec<String> },
    /// Keyword activation (when specific keywords are used)
    Keyword { keywords: Vec<String> },
}

/// A discovered skill
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Skill {
    /// Unique skill identifier (derived from path)
    pub id: String,
    /// Human-readable name
    pub name: String,
    /// Skill description
    pub description: String,
    /// Skill scope
    pub scope: SkillScope,
    /// Path to SKILL.md file
    pub skill_path: PathBuf,
    /// Directory containing the skill
    pub skill_dir: PathBuf,
    /// Activation trigger
    pub trigger: SkillTrigger,
    /// Skill content (markdown)
    pub content: String,
    /// Parsed frontmatter
    pub frontmatter: SkillFrontmatter,
    /// Supporting files in the skill directory
    pub supporting_files: Vec<PathBuf>,
    /// When the skill was last modified
    pub last_modified: String,
    /// Whether the skill is currently active
    pub active: bool,
}

/// Skill activation result
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SkillActivation {
    /// Whether activation succeeded
    pub success: bool,
    /// Skill ID
    pub skill_id: String,
    /// Human-readable message
    pub message: String,
    /// Activated skill content
    pub content: String,
    /// Supporting files loaded
    pub supporting_files: Vec<PathBuf>,
}

/// Skill search query
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SkillQuery {
    /// Search text
    pub text: Option<String>,
    /// Filter by scope
    pub scope: Option<SkillScope>,
    /// Filter by tags
    pub tags: Vec<String>,
    /// Filter by trigger type
    pub trigger: Option<SkillTrigger>,
    /// Maximum results
    pub limit: Option<usize>,
}

/// Registry statistics
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct SkillStats {
    pub total: usize,
    pub by_scope: HashMap<String, usize>,
    pub active: usize,
    pub last_scan: Option<String>,
}

// ============================================================================
// Skill Registry
// ============================================================================

/// SKILL.md discovery and activation engine
pub struct SkillRegistry {
    /// Discovered skills
    skills: Arc<RwLock<HashMap<String, Skill>>>,
    /// Skill search paths (in priority order)
    search_paths: Vec<PathBuf>,
    /// Currently active skills
    active_skills: Arc<RwLock<Vec<String>>>,
}

impl SkillRegistry {
    /// Create a new skill registry
    pub fn new(search_paths: Vec<PathBuf>) -> Self {
        Self {
            skills: Arc::new(RwLock::new(HashMap::new())),
            search_paths,
            active_skills: Arc::new(RwLock::new(Vec::new())),
        }
    }

    /// Create with default search paths
    pub fn with_defaults() -> Self {
        let mut search_paths = Vec::new();

        // Project-level
        if let Ok(cwd) = std::env::current_dir() {
            search_paths.push(cwd.join(".neotrix").join("skills"));
        }

        // User-level
        if let Ok(home) = std::env::var("HOME") {
            search_paths.push(PathBuf::from(home).join(".neotrix").join("skills"));
        }

        Self::new(search_paths)
    }

    /// Scan all search paths for SKILL.md files
    pub async fn scan(&self) -> Result<usize, SkillError> {
        let mut total_found = 0;

        for search_path in &self.search_paths {
            if !search_path.exists() {
                continue;
            }

            let found = self.scan_directory(search_path).await?;
            total_found += found;
        }

        Ok(total_found)
    }

    /// Scan a directory for SKILL.md files
    fn scan_directory<'a>(
        &'a self,
        dir: &'a Path,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<usize, SkillError>> + Send + 'a>>
    {
        Box::pin(async move {
            let mut count = 0;
            let mut entries = tokio::fs::read_dir(dir)
                .await
                .map_err(|e| SkillError::Io(e.to_string()))?;

            while let Some(entry) = entries
                .next_entry()
                .await
                .map_err(|e| SkillError::Io(e.to_string()))?
            {
                let path = entry.path();

                if path.is_dir() {
                    // Check for SKILL.md in this directory
                    let skill_md = path.join("SKILL.md");
                    if skill_md.exists() {
                        if let Ok(skill) = self.load_skill(&skill_md).await {
                            let mut skills = self.skills.write().await;
                            skills.insert(skill.id.clone(), skill);
                            count += 1;
                        }
                    }

                    // Recurse into subdirectories
                    let sub_count = self.scan_directory(&path).await?;
                    count += sub_count;
                }
            }

            Ok(count)
        })
    }

    /// Load a skill from a SKILL.md file
    async fn load_skill(&self, skill_md_path: &Path) -> Result<Skill, SkillError> {
        let content = tokio::fs::read_to_string(skill_md_path)
            .await
            .map_err(|e| SkillError::Io(e.to_string()))?;

        let (frontmatter, body) = parse_skill_md(&content);

        let skill_dir = skill_md_path
            .parent()
            .unwrap_or(Path::new("."))
            .to_path_buf();

        let name = frontmatter.name.clone().unwrap_or_else(|| {
            skill_dir
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string()
        });

        // Determine scope based on path
        let scope = if skill_dir.to_string_lossy().contains(".neotrix/skills") {
            SkillScope::Project
        } else if skill_dir.to_string_lossy().contains("~/.neotrix/skills") {
            SkillScope::User
        } else {
            SkillScope::BuiltIn
        };

        // Generate ID from path
        let id = format!(
            "skill-{}",
            skill_dir
                .to_string_lossy()
                .replace(['/', '\\'], "-")
                .to_lowercase()
        );

        // Find supporting files
        let supporting_files = self.find_supporting_files(&skill_dir).await;

        // Get last modified time
        let last_modified = tokio::fs::metadata(skill_md_path)
            .await
            .and_then(|m| m.modified())
            .map(|t| {
                let datetime: chrono::DateTime<chrono::Utc> = t.into();
                datetime.to_rfc3339()
            })
            .unwrap_or_default();

        Ok(Skill {
            id,
            name,
            description: frontmatter.description.clone().unwrap_or_default(),
            scope,
            skill_path: skill_md_path.to_path_buf(),
            skill_dir,
            trigger: SkillTrigger::Manual, // Default trigger
            content: body,
            frontmatter,
            supporting_files,
            last_modified,
            active: false,
        })
    }

    /// Find supporting files in a skill directory (excluding SKILL.md itself)
    async fn find_supporting_files(&self, dir: &Path) -> Vec<PathBuf> {
        let mut files = Vec::new();

        if let Ok(mut entries) = tokio::fs::read_dir(dir).await {
            while let Ok(Some(entry)) = entries.next_entry().await {
                let path = entry.path();
                if path.is_file()
                    && path.file_name() != Some(std::ffi::OsStr::new("SKILL.md"))
                {
                    files.push(path);
                }
            }
        }

        files
    }

    /// Search skills by query
    pub async fn search(&self, query: &SkillQuery) -> Vec<Skill> {
        let skills = self.skills.read().await;
        let mut results: Vec<Skill> = skills
            .values()
            .filter(|skill| {
                // Filter by scope
                if let Some(scope) = query.scope {
                    if skill.scope != scope {
                        return false;
                    }
                }

                // Filter by tags
                if !query.tags.is_empty() {
                    let has_tag = query.tags.iter().any(|t| skill.frontmatter.tags.contains(t));
                    if !has_tag {
                        return false;
                    }
                }

                // Filter by text
                if let Some(ref text) = query.text {
                    let text_lower = text.to_lowercase();
                    let name_match = skill.name.to_lowercase().contains(&text_lower);
                    let desc_match = skill.description.to_lowercase().contains(&text_lower);
                    let content_match = skill.content.to_lowercase().contains(&text_lower);
                    if !name_match && !desc_match && !content_match {
                        return false;
                    }
                }

                true
            })
            .cloned()
            .collect();

        // 相关度排序 (ECC 机制吸收: 注入预算必须给「最相关的」那几条)。
        //
        // 修复前的缺陷: 结果取自 `HashMap::values()` ⇒ **无序**; 随后的
        // `truncate(limit)` 截掉的是**任意子集** —— limit=1 时留下的可能
        // 是最不相关的那条。排序后截断, 预算才真的表达「前 N 条相关的」。
        //
        // 同分时按 id 定序, 保证同一输入输出稳定 (否则「前 N 条」不稳定)。
        results.sort_by(|a, b| {
            let sa = relevance_score(a, query);
            let sb = relevance_score(b, query);
            sb.partial_cmp(&sa)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.id.cmp(&b.id))
        });

        // Apply limit (排序之后 ⇒ 留下的是最相关的 N 条)
        if let Some(limit) = query.limit {
            results.truncate(limit);
        }

        results
    }

    /// Get a skill by ID
    pub async fn get_skill(&self, skill_id: &str) -> Option<Skill> {
        let skills = self.skills.read().await;
        skills.get(skill_id).cloned()
    }

    /// Activate a skill
    pub async fn activate(&self, skill_id: &str) -> Result<SkillActivation, SkillError> {
        let skill = self
            .get_skill(skill_id)
            .await
            .ok_or(SkillError::NotFound(skill_id.to_string()))?;

        // Load supporting files content
        let mut supporting_files_content = Vec::new();
        for file in &skill.supporting_files {
            if let Ok(_content) = tokio::fs::read_to_string(file).await {
                supporting_files_content.push(file.clone());
            }
        }

        // Mark as active
        {
            let mut active = self.active_skills.write().await;
            if !active.contains(&skill_id.to_string()) {
                active.push(skill_id.to_string());
            }
        }

        // Update skill active state
        {
            let mut skills = self.skills.write().await;
            if let Some(s) = skills.get_mut(skill_id) {
                s.active = true;
            }
        }

        Ok(SkillActivation {
            success: true,
            skill_id: skill_id.to_string(),
            message: format!("Skill '{}' activated", skill.name),
            content: skill.content,
            supporting_files: supporting_files_content,
        })
    }

    /// Deactivate a skill
    pub async fn deactivate(&self, skill_id: &str) -> Result<(), SkillError> {
        {
            let mut active = self.active_skills.write().await;
            active.retain(|id| id != skill_id);
        }

        {
            let mut skills = self.skills.write().await;
            if let Some(s) = skills.get_mut(skill_id) {
                s.active = false;
            }
        }

        Ok(())
    }

    /// Get all active skills
    pub async fn active_skills(&self) -> Vec<Skill> {
        let active = self.active_skills.read().await;
        let skills = self.skills.read().await;

        active
            .iter()
            .filter_map(|id| skills.get(id).cloned())
            .collect()
    }

    /// Get registry statistics
    pub async fn stats(&self) -> SkillStats {
        let skills = self.skills.read().await;
        let active = self.active_skills.read().await;

        let mut by_scope = HashMap::new();
        for skill in skills.values() {
            let scope_key = format!("{:?}", skill.scope);
            *by_scope.entry(scope_key).or_insert(0) += 1;
        }

        SkillStats {
            total: skills.len(),
            by_scope,
            active: active.len(),
            last_scan: Some(chrono::Utc::now().to_rfc3339()),
        }
    }

    /// Add a custom search path
    pub fn add_search_path(&mut self, path: PathBuf) {
        if !self.search_paths.contains(&path) {
            self.search_paths.push(path);
        }
    }
}

// ============================================================================
// 相关度评分 (ECC 机制吸收: 注入预算要留给最相关的)
// ============================================================================

/// 触发类型是否与查询要求的触发类型「同类」。
///
/// `SkillTrigger` 是带数据的枚举 (`Auto { task_patterns }` /
/// `FileBased { file_patterns }` / `Keyword { keywords }`)，不能直接 `==`，
/// 故按**变体**判定 (data 差异不影响「会不会因这类触发而命中」这个判断)。
fn same_trigger_kind(a: &SkillTrigger, b: &SkillTrigger) -> bool {
    matches!(
        (a, b),
        (SkillTrigger::Manual, SkillTrigger::Manual)
            | (SkillTrigger::Auto { .. }, SkillTrigger::Auto { .. })
            | (SkillTrigger::FileBased { .. }, SkillTrigger::FileBased { .. })
            | (SkillTrigger::Keyword { .. }, SkillTrigger::Keyword { .. })
    )
}

/// 技能相对查询的相关度分 (越高越相关)。
///
/// 判据 (确定性, 无随机/无时间因子):
/// - 名字精确命中查询词: 100 (最强信号 —— 名字就是给检索用的)
/// - 名字包含查询词: 50
/// - 描述包含查询词: 20
/// - 正文包含查询词: 5 (弱信号: 全文里出现不代表它是为此而写)
/// - 触发类型与查询要求同类: 15 (把 `query.trigger` 从死字段变成活信号)
/// - `Keyword` 触发词命中查询词: 30 (显式声明「这个词就该触发我」)
/// - `Auto` 任务模式命中查询词: 25
///
/// 权重次序 = 「声明的强度」次序：显式声明 (名字/触发词) > 描述 > 正文。
fn relevance_score(skill: &Skill, query: &SkillQuery) -> f64 {
    let mut score = 0.0;
    if let Some(ref text) = query.text {
        let q = text.to_lowercase();
        let name = skill.name.to_lowercase();
        let desc = skill.description.to_lowercase();
        if name == q {
            score += 100.0;
        } else if name.contains(&q) {
            score += 50.0;
        }
        if desc.contains(&q) {
            score += 20.0;
        }
        if skill.content.to_lowercase().contains(&q) {
            score += 5.0;
        }
        match &skill.trigger {
            SkillTrigger::Keyword { keywords } => {
                if keywords.iter().any(|k| k.to_lowercase().contains(&q) || q.contains(&k.to_lowercase())) {
                    score += 30.0;
                }
            }
            SkillTrigger::Auto { task_patterns } => {
                if task_patterns.iter().any(|p| p.to_lowercase().contains(&q)) {
                    score += 25.0;
                }
            }
            _ => {}
        }
    }
    if let Some(ref want) = query.trigger {
        if same_trigger_kind(&skill.trigger, want) {
            score += 15.0;
        }
    }
    if !query.tags.is_empty() {
        let hits = query
            .tags
            .iter()
            .filter(|t| skill.frontmatter.tags.contains(t))
            .count();
        score += (hits as f64) * 10.0;
    }
    score
}

// ============================================================================
// Errors
// ============================================================================

/// Skill registry errors
#[derive(Debug, Clone, thiserror::Error)]
pub enum SkillError {
    #[error("skill not found: {0}")]
    NotFound(String),

    #[error("io error: {0}")]
    Io(String),

    #[error("parse error: {0}")]
    Parse(String),

    #[error("activation failed: {0}")]
    ActivationFailed(String),
}

// ============================================================================
// Tests
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    // 解析测试已随实现迁至 neotrix-types::nt_skill_frontmatter（唯一实现处）。
    #[test]
    fn test_skill_scope_determination() {
        let project_path = PathBuf::from("/project/.neotrix/skills/my-skill");
        let user_path = PathBuf::from("/home/user/.neotrix/skills/my-skill");

        assert!(project_path.to_string_lossy().contains(".neotrix/skills"));
        assert!(user_path.to_string_lossy().contains(".neotrix/skills"));
    }

    #[tokio::test]
    async fn test_skill_registry_creation() {
        let registry = SkillRegistry::with_defaults();
        let stats = registry.stats().await;
        assert_eq!(stats.total, 0);
        assert_eq!(stats.active, 0);
    }

    // ── 注入预算 + 相关度排序 (ECC 机制吸收) ──────────────────────────
    //
    // 这些是**变异证据**测试: 把 `search()` 里的排序去掉 (或把 truncate 挪到
    // 排序之前), 本组测试必须见红 —— 否则它们只是恒真断言。

    /// 造一个带给定名字/描述/触发类型的技能 (测试夹具)。
    fn mk_skill(id: &str, name: &str, desc: &str, trigger: SkillTrigger) -> Skill {
        Skill {
            id: id.to_string(),
            name: name.to_string(),
            description: desc.to_string(),
            scope: SkillScope::Project,
            skill_path: PathBuf::from("/tmp").join(format!("{id}/SKILL.md")),
            skill_dir: PathBuf::from("/tmp").join(id),
            trigger,
            content: String::new(),
            frontmatter: neotrix_types::nt_skill_frontmatter::SkillFrontmatter::default(),
            supporting_files: Vec::new(),
            last_modified: String::new(),
            active: false,
        }
    }

    /// 取结果 id 列表 (断言消息用)。
    fn ids(results: &[Skill]) -> Vec<&str> {
        results.iter().map(|s| s.id.as_str()).collect()
    }

    /// 注入预算必须给「最相关的」那几条, 而不是任意子集。
    ///
    /// 夹具要点: **多条都命中文本过滤**。若只有一条命中, 截断无论有无排序都只剩它
    /// ⇒ 断言恒真 (变异探针下仍 PASS)。这里 8 条全部含查询词, 相关度各不相同
    /// (名字命中 > 描述命中 > 正文命中), 排序缺失时截断结果几乎必然错。
    ///
    /// 变异证据: 去掉 `search()` 里的排序 ⇒ 本测试红。
    #[tokio::test]
    async fn test_search_limit_keeps_most_relevant() {
        let registry = SkillRegistry::new(vec![]);
        {
            let mut skills = registry.skills.write().await;
            // 名字命中 (相关度最高)
            skills.insert(
                "s-name".to_string(),
                mk_skill("s-name", "alpha", "unrelated text", SkillTrigger::Manual),
            );
            // 描述命中 (次之)
            skills.insert(
                "s-desc".to_string(),
                mk_skill("s-desc", "other", "mentions alpha here", SkillTrigger::Manual),
            );
            // 其余仅正文命中 (最弱), 数量足以让「任意截断」几乎必错
            for i in 0..6 {
                let id = format!("s-body-{i}");
                let mut s = mk_skill(&id, "other", "unrelated", SkillTrigger::Manual);
                s.content = "body mentions alpha".to_string();
                skills.insert(id, s);
            }
        }
        let query = SkillQuery {
            text: Some("alpha".to_string()),
            scope: None,
            tags: vec![],
            trigger: None,
            limit: Some(1),
        };
        let results = registry.search(&query).await;
        assert_eq!(results.len(), 1, "limit=1 只能留一条");
        assert_eq!(
            results[0].id, "s-name",
            "limit=1 必须留下最相关的那条 (名字命中查询词), 实得 {}",
            results[0].id
        );
    }

    /// 结果必须按相关度**非递增**排列 (不限条数时)。
    ///
    /// 这是排序存在的**可判死**判据: 夹具里 8 条相关度互不相同, 若排序缺失,
    /// 它们的顺序就是 HashMap 迭代序 ⇒ 几乎必然不是非递增 ⇒ 必红。
    #[tokio::test]
    async fn test_search_results_sorted_by_relevance() {
        let registry = SkillRegistry::new(vec![]);
        {
            let mut skills = registry.skills.write().await;
            skills.insert(
                "s-name".to_string(),
                mk_skill("s-name", "alpha", "unrelated text", SkillTrigger::Manual),
            );
            skills.insert(
                "s-desc".to_string(),
                mk_skill("s-desc", "other", "mentions alpha here", SkillTrigger::Manual),
            );
            for i in 0..6 {
                let id = format!("s-body-{i}");
                let mut s = mk_skill(&id, "other", "unrelated", SkillTrigger::Manual);
                s.content = "body mentions alpha".to_string();
                skills.insert(id, s);
            }
        }
        let query = SkillQuery {
            text: Some("alpha".to_string()),
            scope: None,
            tags: vec![],
            trigger: None,
            limit: None,
        };
        let results = registry.search(&query).await;
        assert_eq!(results.len(), 8, "夹具: 8 条都应命中文本过滤");
        // 第一条必须是名字命中的那条
        assert_eq!(results[0].id, "s-name", "最相关的应排第一: {:?}", ids(&results));
        // 整体非递增
        let mut prev = f64::INFINITY;
        for r in &results {
            let s = relevance_score(r, &query);
            assert!(
                s <= prev + 1e-9,
                "相关度须非递增, 实得 {} > {} (序: {:?})",
                s,
                prev,
                ids(&results)
            );
            prev = s;
        }
    }

    /// 排序的确定性: 同分时按 id 定序, 同一输入的「前 N 条」稳定。
    #[tokio::test]
    async fn test_search_order_is_deterministic_for_equal_scores() {
        let registry = SkillRegistry::new(vec![]);
        {
            let mut skills = registry.skills.write().await;
            for id in ["s-c", "s-a", "s-b"] {
                skills.insert(
                    id.to_string(),
                    mk_skill(id, "same", "same description", SkillTrigger::Manual),
                );
            }
        }
        let query = SkillQuery {
            text: Some("same".to_string()),
            scope: None,
            tags: vec![],
            trigger: None,
            limit: Some(2),
        };
        let first = registry.search(&query).await;
        let second = registry.search(&query).await;
        let names_a: Vec<&str> = first.iter().map(|s| s.id.as_str()).collect();
        let names_b: Vec<&str> = second.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(names_a, names_b, "同分排序必须稳定: {names_a:?} vs {names_b:?}");
        assert_eq!(names_a, vec!["s-a", "s-b"], "同分按 id 定序: {names_a:?}");
    }

    /// `query.trigger` 从死字段变成活信号: 触发类型匹配的技能排在前面。
    ///
    /// 夹具要点: 两条**完全同分的基础特征** (名字都命中查询词、描述相同、
    /// 正文都空), 唯一差异 = 触发类型。`z-keyword` 的触发词故意**不含**查询词,
    /// 于是它多出来的分**只可能**来自 `query.trigger` 的类型同类加权;
    /// 且它的 id 排在 `a-manual` 之后 ⇒ 若该加权失效, 同分退化为 id 定序,
    /// 结果会变成 `a-manual` ⇒ 本测试必红 (不会靠 id 侥幸通过)。
    #[tokio::test]
    async fn test_search_trigger_boosts_matching_kind() {
        let registry = SkillRegistry::new(vec![]);
        {
            let mut skills = registry.skills.write().await;
            skills.insert(
                "a-manual".to_string(),
                mk_skill("a-manual", "alpha", "same description", SkillTrigger::Manual),
            );
            skills.insert(
                "z-keyword".to_string(),
                mk_skill(
                    "z-keyword",
                    "alpha",
                    "same description",
                    SkillTrigger::Keyword {
                        keywords: vec!["beta".to_string()],
                    },
                ),
            );
        }
        let query = SkillQuery {
            text: Some("alpha".to_string()),
            scope: None,
            tags: vec![],
            trigger: Some(SkillTrigger::Keyword {
                keywords: vec!["beta".to_string()],
            }),
            limit: Some(1),
        };
        let results = registry.search(&query).await;
        assert_eq!(results.len(), 1);
        assert_eq!(
            results[0].id, "z-keyword",
            "触发类型匹配的那条应排前 (id 更大 ⇒ 不是 id 定序侥幸)"
        );
    }

    /// 相关度评分判据: 名字 > 描述 > 正文 (声明强度次序)。
    #[test]
    fn test_relevance_score_orders_name_over_description_over_content() {
        let query = SkillQuery {
            text: Some("target".to_string()),
            scope: None,
            tags: vec![],
            trigger: None,
            limit: None,
        };
        let by_name = mk_skill("a", "target", "unrelated", SkillTrigger::Manual);
        let by_desc = mk_skill("b", "other", "mentions target once", SkillTrigger::Manual);
        let mut by_content = mk_skill("c", "other", "unrelated", SkillTrigger::Manual);
        by_content.content = "body mentions target".to_string();
        let s_name = relevance_score(&by_name, &query);
        let s_desc = relevance_score(&by_desc, &query);
        let s_content = relevance_score(&by_content, &query);
        assert!(s_name > s_desc, "名字命中应强于描述: {s_name} vs {s_desc}");
        assert!(s_desc > s_content, "描述命中应强于正文: {s_desc} vs {s_content}");
    }

    /// `limit = None` 保持既有行为 (不限), 不因新增排序而改变条数。
    #[tokio::test]
    async fn test_search_without_limit_returns_all() {
        let registry = SkillRegistry::new(vec![]);
        {
            let mut skills = registry.skills.write().await;
            for id in ["s-a", "s-b", "s-c"] {
                skills.insert(
                    id.to_string(),
                    mk_skill(id, "alpha", "x", SkillTrigger::Manual),
                );
            }
        }
        let query = SkillQuery {
            text: Some("alpha".to_string()),
            scope: None,
            tags: vec![],
            trigger: None,
            limit: None,
        };
        let results = registry.search(&query).await;
        assert_eq!(results.len(), 3, "无 limit 时不得截断");
    }
}

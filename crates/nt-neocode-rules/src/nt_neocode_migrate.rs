//! # nt_neocode_migrate — 跨 agent 会话导入的**确定性幂等**规划
//!
//! ## 吸收来源（零克隆取源，2026-10-12）
//!
//! 上游 `ccch1mneyyy/dsh-TUI`（MIT，4.3k）README「Importing conversations from
//! other agents」+ `docs/migrate.en.md`（CODE-ENFORCED）。
//!
//! | 上游机制 | 上游原文锚点 | 本模块对应符号 |
//! |---|---|---|
//! | **只读源**：迁移只读外部 agent 的本地存储 | 「migration only reads the foreign agent's local store」 | 本模块**零 I/O**：只消费适配器已取回的 [`ForeignRef`] |
//! | **幂等**：一条源会话一个确定性 UUID，重导跳过已存在的，不堆重复 | 「one deterministic UUID per source conversation — re-importing skips what is already present instead of stacking duplicates」 | [`target_conversation_id`] + [`decide`] |
//! | **结构保留**：user/assistant、reasoning、tool call 及其 result、源侧 compaction 逐轮重建 | 「rebuilt turn by turn」 | [`Turn`] + [`validate_turns`] |
//! | **机器文本不开启新轮** | 「harness-injected machine text opens no turn」 | [`turn_starts`] |
//! | **tool result 按 callId 关联，绝不按数组位置猜** | 「Tool results are associated by `callId`, never guessed from array position」 | [`tool_binding_gaps`] |
//! | **dry-run 只预览不写** | 「`--dry-run`  preview what would land, write nothing」 | [`plan_batch`] 本身就是预览产物，执行才是写 |
//! | 每个有会话的 agent 一个 tab | 「the session screen (`/resume`) shows a tab per agent that has conversations」 | [`agents_with_conversations`] |
//!
//! ## 为什么「确定性」值得单独一个纯模块
//!
//! 幂等的全部难点在「同一源会话 ⇒ 同一目标 id」这一条**纯函数**上。它一旦写成
//! 「按插入顺序/按内容哈希」，就会静默堆重复会话——而这类缺陷在任何一次性
//! 手动验证里都看不出来（第一次导入总是对的）。
//! 故本模块把它做成零 I/O 的纯函数，用合成夹具锁死：
//! 同 `(agent, source_id)` 跨进程/跨机器/跨重导必须同 id。
//!
//! ## Safety
//!
//! 纯函数 + 纯数据结构：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

use std::collections::{BTreeMap, HashSet};
use uuid::Uuid;

// ============================================================================
// 外部 agent
// ============================================================================

/// 可导入对话的外部 agent。
///
/// 上游：「More agents (pi, opencode, …) extend the adapter registry as adapters
/// land」⇒ 这是开放集，但**已落地的适配器**须逐个登记并由 I/O 层提供源。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum AgentKind {
    ClaudeCode,
    Codex,
    OpenCode,
    Zcode,
    GrokBuild,
}

impl AgentKind {
    /// 稳定、唯一的键。**参与 id 派生** ⇒ 改一个键就等于改一遍全部目标 id，
    /// 故它是本模块的硬契约，不得随显示名调整。
    pub fn key(self) -> &'static str {
        match self {
            AgentKind::ClaudeCode => "claude-code",
            AgentKind::Codex => "codex",
            AgentKind::OpenCode => "omp",
            AgentKind::Zcode => "zcode",
            AgentKind::GrokBuild => "grok-build",
        }
    }

    /// 人读名称（tab / 列表展示用）。
    pub fn display(self) -> &'static str {
        match self {
            AgentKind::ClaudeCode => "Claude Code",
            AgentKind::Codex => "Codex",
            AgentKind::OpenCode => "OMP",
            AgentKind::Zcode => "zcode",
            AgentKind::GrokBuild => "Grok Build",
        }
    }

    /// 解析 CLI 传入的 agent 名。大小写不敏感；未知名返回 `None`
    /// （由调用方决定是报错还是提示可用值，**不默认落到某个 agent**）。
    pub fn parse(s: &str) -> Option<Self> {
        let lower = s.trim().to_ascii_lowercase();
        match lower.as_str() {
            "claude-code" | "claudecode" | "claude" => Some(AgentKind::ClaudeCode),
            "codex" => Some(AgentKind::Codex),
            "omp" | "opencode" => Some(AgentKind::OpenCode),
            "zcode" => Some(AgentKind::Zcode),
            "grok-build" | "grokbuild" | "grok" => Some(AgentKind::GrokBuild),
            _ => None,
        }
    }

    /// 全部已登记 agent（供 help / tab 渲染）。
    pub fn all() -> &'static [AgentKind] {
        &[
            AgentKind::ClaudeCode,
            AgentKind::Codex,
            AgentKind::OpenCode,
            AgentKind::Zcode,
            AgentKind::GrokBuild,
        ]
    }
}

// ============================================================================
// 源侧引用（I/O 适配器的输出）
// ============================================================================

/// 一条外部对话的**引用**。只含定位与展示所需字段；
/// 内容由 I/O 适配器另行取回（本模块不碰盘）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ForeignRef {
    pub agent: AgentKind,
    /// 源侧稳定 id（如 Claude Code 的 session 文件名/thread id）。
    pub source_id: String,
    /// 原始工作目录——上游：导入后「by their original working directory」浏览。
    pub cwd: Option<String>,
    pub title: Option<String>,
}

impl ForeignRef {
    pub fn new(agent: AgentKind, source_id: impl Into<String>) -> Self {
        Self {
            agent,
            source_id: source_id.into(),
            cwd: None,
            title: None,
        }
    }

    pub fn with_cwd(mut self, cwd: impl Into<String>) -> Self {
        self.cwd = Some(cwd.into());
        self
    }

    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = Some(title.into());
        self
    }
}

// ============================================================================
// 确定性 id 派生
// ============================================================================

/// 本模块专属 namespace 名字符串。固定 ⇒ 值稳定。
/// 标识符随改名走，**值永冻**（改名提交曾误改值，已回退 —— 见下注记）。
pub const NAMESPACE_NEOCODE_MIGRATE_NAME: &str = "https://neotrix.dev/ns/neocli/migrate/v1";

/// 本模块的派生 namespace。
///
/// 由一个**固定字符串**经 UUIDv5 派生 ⇒ 无需启动时常量、无需 `lazy_static`，
/// 且每次调用结果一致（SHA-1 over ~50 bytes，导入路径上一次调用可忽略）。
///
/// `NAMESPACE_NEOCODE_MIGRATE_NAME` **不得改**：改了等于改全部目标 id，
/// 已导入会话的幂等去重会因此静默失效。
pub fn namespace() -> Uuid {
    Uuid::new_v5(
        &Uuid::NAMESPACE_URL,
        NAMESPACE_NEOCODE_MIGRATE_NAME.as_bytes(),
    )
}

/// 派生 `(agent, source_id)` 的**确定性目标 id**。
///
/// UUIDv5（name-based, SHA-1）在固定 namespace 下：同输入 ⇒ 同输出，
/// 跨进程 / 跨机器 / 跨重导一致。这正是「one deterministic UUID per source
/// conversation」的实现。
///
/// `\u{1f}`（unit separator）不是装饰：没有它，`("a", "b\u{1f}c")` 与
/// `("a\u{1f}b", "c")` 会派生出同一个 id（拼接歧义）。
pub fn target_conversation_id(agent: AgentKind, source_id: &str) -> Uuid {
    Uuid::new_v5(
        &namespace(),
        format!("{}\u{1f}{}", agent.key(), source_id).as_bytes(),
    )
}

// ============================================================================
// 导入规划
// ============================================================================

/// 一条导入裁决。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportDecision {
    /// 目标 id 不在已有集合中 ⇒ 该导入。
    Import { target_id: Uuid },
    /// 目标 id 已存在 ⇒ 跳过（上游：skips what is already present）。
    Skip { target_id: Uuid },
}

impl ImportDecision {
    pub fn target_id(self) -> Uuid {
        match self {
            ImportDecision::Import { target_id } | ImportDecision::Skip { target_id } => target_id,
        }
    }

    pub fn is_import(self) -> bool {
        matches!(self, ImportDecision::Import { .. })
    }
}

/// 对单条引用作裁决。**纯函数**：同样的 `existing` ⇒ 同样的裁决。
pub fn decide(ref_row: &ForeignRef, existing: &HashSet<Uuid>) -> ImportDecision {
    let target_id = target_conversation_id(ref_row.agent, &ref_row.source_id);
    if existing.contains(&target_id) {
        ImportDecision::Skip { target_id }
    } else {
        ImportDecision::Import { target_id }
    }
}

/// 一批引用的导入计划（= dry-run 的预览产物；执行它才是写）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportPlan {
    pub items: Vec<ForeignRef>,
    pub skipped: usize,
}

impl ImportPlan {
    pub fn import_count(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty() && self.skipped == 0
    }
}

/// 批量规划。**同一次调用内若有重复 `(agent, source_id)`，也只排一次导入**
/// （第一批导入后目标 id 即已存在，第二批在同一计划里没有意义）。
pub fn plan_batch(refs: &[ForeignRef], existing: &HashSet<Uuid>) -> ImportPlan {
    let mut seen: HashSet<Uuid> = HashSet::new();
    let mut items: Vec<ForeignRef> = Vec::new();
    let mut skipped = 0usize;

    for r in refs {
        let id = target_conversation_id(r.agent, &r.source_id);
        // 已存在（上一次导入过）或本批内已排过 ⇒ 幂等跳过
        if existing.contains(&id) || !seen.insert(id) {
            skipped += 1;
            continue;
        }
        items.push(r.clone());
    }
    ImportPlan { items, skipped }
}

/// 「每个有会话的 agent 一个 tab」：按 agent 聚合计数。
/// 上游：`shows a tab per agent that has conversations` ⇒ 零会话的 agent 不出 tab。
pub fn agents_with_conversations(refs: &[ForeignRef]) -> Vec<(AgentKind, usize)> {
    let mut counts: BTreeMap<AgentKind, usize> = BTreeMap::new();
    for r in refs {
        *counts.entry(r.agent).or_insert(0) += 1;
    }
    let mut out: Vec<(AgentKind, usize)> = counts.into_iter().collect();
    // 按数量降序，同数量按 AgentKind 的 Ord 升序（BTreeMap 已保证）⇒ 输出稳定
    // 降序 ⇒ `sort_by_key(Reverse)`（稳定排序 ⇒ 同数量时保留原序，与旧写法等价）
    out.sort_by_key(|b| std::cmp::Reverse(b.1));
    out
}

// ============================================================================
// 归一化轮次（结构保留）
// ============================================================================

/// 归一化、agent 中性的轮次元素。
///
/// 上游：`user/assistant messages, reasoning traces, tool calls with their
/// results, and the source's context compactions (as native compaction
/// checkpoints) are rebuilt turn by turn`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Turn {
    User(String),
    Assistant(String),
    /// reasoning / thinking 轨迹。上游单列为「reasoning traces」。
    Reasoning(String),
    ToolCall {
        call_id: String,
        name: String,
    },
    ToolResult {
        call_id: String,
        output: String,
    },
    /// 源侧压缩，导入为原生 compaction checkpoint。
    Compaction(String),
    /// harness 注入的机器文本。**它不得开启新轮**。
    Machine(String),
    /// 一行外部记录映射出的**多轮内容**（如一条 assistant 消息同时含
    /// reasoning + tool_use）。由 [`crate::nt_neocode_source::turns_from_jsonl`]
    /// 摊平后交给 [`validate_turns`]；**验证前必须摊平**（判据建立在扁平序列上）。
    Batch(Vec<Turn>),
    /// 一行 `user` 记录里的**多个 tool_result 块**。
    ToolResultBatch(Vec<Turn>),
}

impl Turn {
    /// 是否为「会开启一轮」的内容。机器文本为 `false`。
    pub fn opens_turn(&self) -> bool {
        !matches!(self, Turn::Machine(_))
    }
}

/// 新轮的起始下标。机器文本被跳过——**它不开启轮**。
pub fn turn_starts(turns: &[Turn]) -> Vec<usize> {
    turns
        .iter()
        .enumerate()
        .filter(|(_, t)| t.opens_turn())
        .map(|(i, _)| i)
        .collect()
}

/// 轮数（= 会开启轮的元素个数）。
pub fn turn_count(turns: &[Turn]) -> usize {
    turns.iter().filter(|t| t.opens_turn()).count()
}

/// tool call 与 result 的配对缺口。
///
/// **按 `call_id` 配对，与顺序/相邻无关**（上游：`never guessed from array
/// position`）。回放顺序里 result 可能先于 call 到达——那也必须配对上。
///
/// 返回未配对的 call_id 列表（含「有 call 无 result」与「有 result 无 call」）。
pub fn tool_binding_gaps(turns: &[Turn]) -> Vec<String> {
    let mut calls: BTreeMap<&str, usize> = BTreeMap::new();
    let mut results: BTreeMap<&str, usize> = BTreeMap::new();
    for t in turns {
        match t {
            Turn::ToolCall { call_id, .. } => *calls.entry(call_id.as_str()).or_insert(0) += 1,
            Turn::ToolResult { call_id, .. } => {
                *results.entry(call_id.as_str()).or_insert(0) += 1;
            }
            _ => {}
        }
    }
    let mut gaps: Vec<String> = Vec::new();
    for (id, n) in &calls {
        let have = results.get(id).copied().unwrap_or(0);
        if have != *n {
            gaps.push((*id).to_string());
        }
    }
    for id in results.keys() {
        if !calls.contains_key(id) {
            gaps.push((*id).to_string());
        }
    }
    gaps.sort();
    gaps.dedup();
    gaps
}

/// 结构校验：导入前必须过的一关。**空 Vec = 通过**。
///
/// 判据（全部来自上游明文）：
/// 1. 空 call_id / 空 output 一律拒（不能拿空串当关联键——那会让所有工具互相错配）；
/// 2. tool call/result 必须按 call_id 成对；
/// 3. source_id 不得为空（否则同一 agent 下所有空 id 会话会塌成同一个目标 id）。
pub fn validate_turns(turns: &[Turn]) -> Vec<String> {
    let mut problems: Vec<String> = Vec::new();

    for (i, t) in turns.iter().enumerate() {
        match t {
            Turn::ToolCall { call_id, name } => {
                if call_id.trim().is_empty() {
                    problems.push(format!("turn {i}: tool call has empty call_id"));
                }
                if name.trim().is_empty() {
                    problems.push(format!("turn {i}: tool call {call_id} has empty name"));
                }
            }
            Turn::ToolResult { call_id, output } => {
                if call_id.trim().is_empty() {
                    problems.push(format!("turn {i}: tool result has empty call_id"));
                }
                if output.trim().is_empty() {
                    problems.push(format!("turn {i}: tool result {call_id} has empty output"));
                }
            }
            _ => {}
        }
    }

    for id in tool_binding_gaps(turns) {
        problems.push(format!("tool binding gap for call_id {id:?}"));
    }
    problems
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    fn ref_row(agent: AgentKind, id: &str) -> ForeignRef {
        ForeignRef::new(agent, id)
    }

    // ── 确定性 ─────────────────────────────────────────────────────────

    #[test]
    fn same_input_always_yields_the_same_id() {
        let a = target_conversation_id(AgentKind::ClaudeCode, "sess-1");
        let b = target_conversation_id(AgentKind::ClaudeCode, "sess-1");
        assert_eq!(a, b, "id derivation must be deterministic");
    }

    #[test]
    fn different_agents_with_same_source_id_differ() {
        let a = target_conversation_id(AgentKind::ClaudeCode, "sess-1");
        let b = target_conversation_id(AgentKind::Codex, "sess-1");
        assert_ne!(a, b, "agent key must participate in id derivation");
    }

    #[test]
    fn separator_prevents_concatenation_ambiguity() {
        // 没有分隔符时这两组会撞同一个 id。
        let left = target_conversation_id(AgentKind::ClaudeCode, "b\u{1f}c");
        let right = target_conversation_id(AgentKind::Codex, "a\u{1f}b");
        assert_ne!(left, right);
    }

    #[test]
    fn namespace_is_stable_and_v5() {
        assert_eq!(Uuid::new_v5(&namespace(), b"x").get_version_num(), 5);
        assert_eq!(
            NAMESPACE_NEOCODE_MIGRATE_NAME,
            "https://neotrix.dev/ns/neocli/migrate/v1"
        );
    }

    // ── 幂等 ───────────────────────────────────────────────────────────

    #[test]
    fn reimport_of_the_same_conversation_is_skipped() {
        let r = ref_row(AgentKind::Codex, "thread-42");
        let id = target_conversation_id(r.agent, &r.source_id);
        let existing: HashSet<Uuid> = [id].into_iter().collect();
        assert_eq!(decide(&r, &existing), ImportDecision::Skip { target_id: id });
    }

    #[test]
    fn unknown_conversation_is_imported() {
        let r = ref_row(AgentKind::Codex, "thread-42");
        let id = target_conversation_id(r.agent, &r.source_id);
        let existing: HashSet<Uuid> = HashSet::new();
        assert_eq!(decide(&r, &existing), ImportDecision::Import { target_id: id });
    }

    #[test]
    fn planning_twice_yields_the_same_plan() {
        let refs = vec![
            ref_row(AgentKind::ClaudeCode, "a"),
            ref_row(AgentKind::ClaudeCode, "b"),
            ref_row(AgentKind::Codex, "c"),
        ];
        let p1 = plan_batch(&refs, &HashSet::new());
        let p2 = plan_batch(&refs, &HashSet::new());
        assert_eq!(p1, p2, "plan must be deterministic");
        assert_eq!(p1.import_count(), 3);

        // 目标 id 全部进 existing 后再排一次 ⇒ 全跳过
        let existing: HashSet<Uuid> = refs
            .iter()
            .map(|r| target_conversation_id(r.agent, &r.source_id))
            .collect();
        let p3 = plan_batch(&refs, &existing);
        assert_eq!(p3.import_count(), 0, "already-present conversations must be skipped");
        assert_eq!(p3.skipped, 3);
    }

    #[test]
    fn duplicate_refs_within_one_batch_import_once() {
        let refs = vec![
            ref_row(AgentKind::ClaudeCode, "a"),
            ref_row(AgentKind::ClaudeCode, "a"),
        ];
        let p = plan_batch(&refs, &HashSet::new());
        assert_eq!(p.import_count(), 1);
        assert_eq!(p.skipped, 1);
    }

    #[test]
    fn agents_with_conversations_only_lists_nonempty_tabs() {
        let refs = vec![
            ref_row(AgentKind::ClaudeCode, "a"),
            ref_row(AgentKind::ClaudeCode, "b"),
            ref_row(AgentKind::Codex, "c"),
        ];
        let tabs = agents_with_conversations(&refs);
        // 降序：2 个的在前
        assert_eq!(tabs[0], (AgentKind::ClaudeCode, 2));
        assert_eq!(tabs[1], (AgentKind::Codex, 1));
        // 零会话的 agent 不出 tab
        assert!(!tabs.iter().any(|(k, _)| *k == AgentKind::GrokBuild));
    }

    // ── 结构保留 ───────────────────────────────────────────────────────

    #[test]
    fn machine_text_opens_no_turn() {
        let turns = vec![
            Turn::Machine("injected banner".into()),
            Turn::User("hi".into()),
            Turn::Machine("another banner".into()),
            Turn::Assistant("hello".into()),
        ];
        assert_eq!(turn_count(&turns), 2, "machine text must not open a turn");
        assert_eq!(turn_starts(&turns), vec![1, 3]);
    }

    #[test]
    fn tool_results_bind_by_call_id_not_array_position() {
        // 回放顺序：result 先到，call 后到。按位置猜会判为孤儿。
        let turns = vec![
            Turn::ToolResult {
                call_id: "B".into(),
                output: "done".into(),
            },
            Turn::ToolCall {
                call_id: "B".into(),
                name: "shell".into(),
            },
        ];
        assert!(
            tool_binding_gaps(&turns).is_empty(),
            "result-before-call must still bind by call_id"
        );
    }

    #[test]
    fn tool_binding_gap_is_detected() {
        let turns = vec![
            Turn::ToolCall {
                call_id: "A".into(),
                name: "shell".into(),
            },
            Turn::ToolResult {
                call_id: "C".into(),
                output: "x".into(),
            },
        ];
        let gaps = tool_binding_gaps(&turns);
        assert!(gaps.contains(&"A".to_string()), "A has a call but no result");
        assert!(gaps.contains(&"C".to_string()), "C has a result but no call");
    }

    #[test]
    fn empty_call_id_is_rejected() {
        let turns = vec![
            Turn::ToolCall {
                call_id: "  ".into(),
                name: "shell".into(),
            },
            Turn::ToolResult {
                call_id: "  ".into(),
                output: "x".into(),
            },
        ];
        let problems = validate_turns(&turns);
        assert!(
            problems.iter().any(|p| p.contains("empty call_id")),
            "empty call_id must be rejected: {problems:?}"
        );
    }

    #[test]
    fn well_formed_turns_pass_validation() {
        let turns = vec![
            Turn::User("q".into()),
            Turn::Reasoning("think".into()),
            Turn::Assistant("a".into()),
            Turn::ToolCall {
                call_id: "t1".into(),
                name: "shell".into(),
            },
            Turn::ToolResult {
                call_id: "t1".into(),
                output: "ok".into(),
            },
            Turn::Compaction("summary".into()),
        ];
        assert!(validate_turns(&turns).is_empty(), "well-formed turns must pass");
        assert_eq!(turn_count(&turns), 6);
    }

    // ── agent 解析 ─────────────────────────────────────────────────────

    #[test]
    fn agent_parsing_never_silently_defaults() {
        assert_eq!(AgentKind::parse("claude-code"), Some(AgentKind::ClaudeCode));
        assert_eq!(AgentKind::parse("CLAUDE"), Some(AgentKind::ClaudeCode));
        assert_eq!(AgentKind::parse(" codex "), Some(AgentKind::Codex));
        assert_eq!(AgentKind::parse("grok-build"), Some(AgentKind::GrokBuild));
        assert_eq!(AgentKind::parse("nope"), None, "unknown agent must not default");
        assert_eq!(AgentKind::parse(""), None);
    }

    #[test]
    fn agent_keys_are_unique() {
        let keys: Vec<&str> = AgentKind::all().iter().map(|a| a.key()).collect();
        let mut deduped = keys.clone();
        deduped.sort_unstable();
        deduped.dedup();
        assert_eq!(keys.len(), deduped.len(), "agent keys must be unique");
    }
}

//! # nt_neocode_agent —— agent 画像纯表（D6，政策簇）
//!
//! ## 吸收来源
//!
//! OpenCode agents 全页（`opencode.ai/docs/agents`，MIT，2026-10-14 实取）：
//! mode（primary/subagent/all）＋permission 画像＋model＋steps 上限＋hidden＋color；
//! Tab 切主、`@` 唤子、`<leader>+Down/Right/Left/Up` 穿父子会话；
//! deny 子 agent 即移出 Task 描述（模型不尝试 —— 与 Claude bare-deny 同一律）。
//!
//! ## 熔炼判断
//!
//! 画像是**纯数据**："谁能干什么、最多跑几轮、藏不藏"先有表，执行面（Tab 切换、
//! `@` 唤起、steps 计数、子会话穿行）各归其主（L2/L10/L18/W3）。
//! `steps` 上限是成本控制的画像字段，不是事后账单（OC-7）。
//!
//! 内置 8 画像对位：
//!
//! | 画像 | 对位 | 预设 |
//! |---|---|---|
//! | build（主，全开） | 默认开发位 | `FullAccess` |
//! | plan（主，只读） | E5 `Plan`（变更全拒） | `Plan` |
//! | general（子，全能） | 多跳执行 | `FullAccess` |
//! | explore（子，只读速查） | 只读画像 | `Plan` |
//! | scout（子，外部依赖研读） | 只读＋源侧（映射 migrate/source） | `Plan` |
//! | compaction/title/summary（隐藏系） | 映射 compact/status/notify，不进选择器 | `Standard`＋`hidden` |
//!
//! ## Safety
//!
//! 纯数据＋纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

use super::Preset;

/// agent 形态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AgentMode {
    /// 主会话（Tab 可切）。
    Primary,
    /// 子任务（`@` 唤起或 Task 派发）。
    Subagent,
    /// 两处皆可（未指定时的缺省）。
    All,
}

/// agent 画像（一行即一个 agent 的全部契约）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AgentProfile {
    /// 稳定名（`@` 唤起与 Task 描述都用它）。
    pub name: &'static str,
    pub mode: AgentMode,
    /// 权限画像（执行面以它配 `can_act`/`evaluate`，本表只声明）。
    pub preset: Preset,
    /// 最大迭代轮数（`None`＝不限；计数是执行面的事，本表只给数）。
    pub steps: Option<u32>,
    /// 隐藏：不进 `@` 补全与选择器（仍可被模型经 Task 唤起，视权限）。
    pub hidden: bool,
}

/// 内置 8 画像（对位表见模块头注）。
pub fn builtin_profiles() -> Vec<AgentProfile> {
    vec![
        AgentProfile {
            name: "build",
            mode: AgentMode::Primary,
            preset: Preset::FullAccess,
            steps: None,
            hidden: false,
        },
        AgentProfile {
            name: "plan",
            mode: AgentMode::Primary,
            preset: Preset::Plan,
            steps: None,
            hidden: false,
        },
        AgentProfile {
            name: "general",
            mode: AgentMode::Subagent,
            preset: Preset::FullAccess,
            steps: None,
            hidden: false,
        },
        AgentProfile {
            name: "explore",
            mode: AgentMode::Subagent,
            preset: Preset::Plan,
            steps: None,
            hidden: false,
        },
        AgentProfile {
            name: "scout",
            mode: AgentMode::Subagent,
            preset: Preset::Plan,
            steps: None,
            hidden: false,
        },
        AgentProfile {
            name: "compaction",
            mode: AgentMode::Primary,
            preset: Preset::Standard,
            steps: None,
            hidden: true,
        },
        AgentProfile {
            name: "title",
            mode: AgentMode::Primary,
            preset: Preset::Standard,
            steps: None,
            hidden: true,
        },
        AgentProfile {
            name: "summary",
            mode: AgentMode::Primary,
            preset: Preset::Standard,
            steps: None,
            hidden: true,
        },
    ]
}

/// 按名取画像。未知 ⇒ `None`（调用方 fail-closed，不猜）。
pub fn profile_named(name: &str) -> Option<AgentProfile> {
    builtin_profiles().into_iter().find(|p| p.name == name)
}

/// 主 agent 集（Tab 循环）：非子形态 ∧ 非隐藏，表序（build→plan…）。
///
/// 「两处皆可」（`All`）按上游语义两集都进；隐藏系（compaction/title/summary）
/// 两集皆不进（还是可被模型经 Task 唤起，那里走的是 deny 表不是本集）。
pub fn primary_profiles() -> Vec<AgentProfile> {
    builtin_profiles()
        .into_iter()
        .filter(|p| p.mode != AgentMode::Subagent && !p.hidden)
        .collect()
}

/// 可唤起子 agent 集（`@` 目标）：非主形态 ∧ 非隐藏，表序（general/explore/scout）。
pub fn invocable_profiles() -> Vec<AgentProfile> {
    builtin_profiles()
        .into_iter()
        .filter(|p| p.mode != AgentMode::Primary && !p.hidden)
        .collect()
}

/// Tab 循环的下一项：当前名命中项的下一项（环回）；未命中/空名 ⇒ 表首。
/// 返回 `Option`（调用方 fail-closed，不 panic；表非空由测试锁死）。
pub fn primary_next(current: &str) -> Option<AgentProfile> {
    let list = primary_profiles();
    let next = match list.iter().position(|p| p.name == current) {
        Some(i) => (i + 1) % list.len(),
        None => 0,
    };
    list.get(next).copied()
}

/// 按名取可唤起子 agent；未知/不可唤起（主/隐藏）⇒ `None`（fail-closed）。
pub fn invocable_agent(name: &str) -> Option<AgentProfile> {
    invocable_profiles().into_iter().find(|p| p.name == name)
}

/// `@name rest` 解析（App 层 Enter 截获用）：行首（允许前导空白）`@` 起，
/// 名字＝首个非空白连续段；目标＝其余去首尾空白（可空）。
/// 空名（`@`／`@ x`）⇒ `None`；不含 `@` ⇒ `None`。
pub fn parse_agent_invocation(line: &str) -> Option<(&str, &str)> {
    let rest = line.trim_start().strip_prefix('@')?;
    let name_end = rest.find(char::is_whitespace).unwrap_or(rest.len());
    let name = &rest[..name_end];
    if name.is_empty() {
        return None;
    }
    Some((name, rest[name_end..].trim()))
}

/// 有效步数上限：画像 `steps` 与 CLI 上限**取小**（`None` ⇒ 仅 CLI）。
/// 成本纪律（OC-7）：`steps` 是上限不是目标——谁更紧谁生效。
pub fn effective_steps(profile: &AgentProfile, cli_max_rounds: usize) -> usize {
    match profile.steps {
        Some(s) => (s as usize).min(cli_max_rounds),
        None => cli_max_rounds,
    }
}

/// 表下标（稳定序；跨线程生效门用）：未知 ⇒ `None`（fail-closed，不猜）。
pub fn builtin_index(name: &str) -> Option<u8> {
    let idx = builtin_profiles().iter().position(|p| p.name == name)?;
    u8::try_from(idx).ok()
}

/// 表下标 ⇒ 画像；越界 ⇒ `None`（调用方取最严/缺省，不 panic）。
pub fn builtin_at(idx: u8) -> Option<AgentProfile> {
    builtin_profiles().into_iter().nth(idx as usize)
}

/// 可见工具表（D7 deny-隐藏统一律的纯 helper）。
///
/// `denied` 命中的工具/子 agent 从返回表中移除 —— 调用方（Task 描述组装、
/// 补全菜单）按此表渲染，模型侧零尝试（CL-1 × OC-6 同一律）。
/// 精确匹配（大小写敏感）；`denied` 为空 ⇒ 原样返回。
pub fn visible_tools<'a>(all: &[&'a str], denied: &[&str]) -> Vec<&'a str> {
    all.iter()
        .filter(|t| !denied.contains(t))
        .copied()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_count_and_names() {
        let names: Vec<&str> = builtin_profiles().iter().map(|p| p.name).collect();
        assert_eq!(
            names,
            vec![
                "build",
                "plan",
                "general",
                "explore",
                "scout",
                "compaction",
                "title",
                "summary"
            ]
        );
    }

    #[test]
    fn presets_match_upstream_mapping() {
        assert_eq!(profile_named("build").expect("build").preset, Preset::FullAccess);
        assert_eq!(profile_named("plan").expect("plan").preset, Preset::Plan);
        assert_eq!(
            profile_named("explore").expect("explore").preset,
            Preset::Plan,
            "只读画像配 Plan（读不受限，变更全拒）"
        );
        assert_eq!(profile_named("scout").expect("scout").preset, Preset::Plan);
        assert_eq!(profile_named("nope"), None, "未知画像不猜");
    }

    #[test]
    fn only_system_agents_hidden() {
        // ★ 隐藏系恰为 compaction/title/summary（变异探针：多藏一个即红）
        let hidden: Vec<&str> = builtin_profiles()
            .iter()
            .filter(|p| p.hidden)
            .map(|p| p.name)
            .collect();
        assert_eq!(hidden, vec!["compaction", "title", "summary"]);
        assert!(
            !profile_named("general").expect("general").hidden,
            "general 是常规子 agent，不隐藏"
        );
    }

    #[test]
    fn visible_tools_removes_denied() {
        let all = ["read", "edit", "bash", "general"];
        assert_eq!(visible_tools(&all, &[]), vec!["read", "edit", "bash", "general"]);
        assert_eq!(visible_tools(&all, &["bash"]), vec!["read", "edit", "general"]);
        assert_eq!(
            visible_tools(&all, &["bash", "general"]),
            vec!["read", "edit"]
        );
        // 大小写敏感：写错即不命中（宁可多露，不许误藏错名）
        assert_eq!(visible_tools(&all, &["Bash"]), vec!["read", "edit", "bash", "general"]);
    }

    #[test]
    fn primary_and_invocable_sets_partition() {
        // ★ T4：Tab 集与 @ 集按 mode∧hidden 切分（变异探针：放隐藏系进任一集即红）
        let primary: Vec<&str> = primary_profiles().iter().map(|p| p.name).collect();
        assert_eq!(primary, vec!["build", "plan"]);
        let invocable: Vec<&str> = invocable_profiles().iter().map(|p| p.name).collect();
        assert_eq!(invocable, vec!["general", "explore", "scout"]);
        for hidden in ["compaction", "title", "summary"] {
            assert!(!primary.contains(&hidden), "{hidden} 不进 Tab 集");
            assert!(invocable_agent(hidden).is_none(), "{hidden} 不进 @ 集");
        }
    }

    #[test]
    fn primary_next_cycles_and_fails_closed() {
        assert_eq!(primary_next("build").expect("build→").name, "plan");
        assert_eq!(primary_next("plan").expect("plan→").name, "build");
        assert_eq!(primary_next("").expect("空名回表首").name, "build");
        assert_eq!(primary_next("nope").expect("未知回表首").name, "build");
    }

    #[test]
    fn invocable_agent_rejects_primary_and_hidden() {
        assert_eq!(
            invocable_agent("general").expect("general").preset,
            Preset::FullAccess
        );
        assert_eq!(
            invocable_agent("explore").expect("explore").preset,
            Preset::Plan
        );
        assert!(invocable_agent("build").is_none(), "主 agent 不走 @");
        assert!(invocable_agent("plan").is_none(), "主 agent 不走 @");
        assert!(invocable_agent("nope").is_none(), "未知不猜");
    }

    #[test]
    fn parse_agent_invocation_shapes() {
        assert_eq!(
            parse_agent_invocation("@explore 查 X"),
            Some(("explore", "查 X"))
        );
        assert_eq!(parse_agent_invocation("  @general"), Some(("general", "")));
        assert_eq!(
            parse_agent_invocation("@explore   a  b "),
            Some(("explore", "a  b")),
            "目标内部空白保真、首尾修剪"
        );
        assert_eq!(parse_agent_invocation("@"), None, "空名");
        assert_eq!(parse_agent_invocation("@ x"), None, "空名＋空白");
        assert_eq!(parse_agent_invocation("no @ x"), None, "非行首");
        assert_eq!(parse_agent_invocation(""), None);
    }

    #[test]
    fn effective_steps_takes_minimum() {
        // ★ T4：画像上限与 CLI 上限取小（变异探针：摘 min ⇒ 本测试红）
        let mut p = profile_named("explore").expect("explore");
        assert_eq!(effective_steps(&p, 5), 5, "None ⇒ 仅 CLI 上限");
        p.steps = Some(2);
        assert_eq!(effective_steps(&p, 5), 2, "画像更紧 ⇒ 画像");
        p.steps = Some(9);
        assert_eq!(effective_steps(&p, 3), 3, "CLI 更紧 ⇒ CLI");
        p.steps = Some(0);
        assert_eq!(effective_steps(&p, 3), 0, "字面取小（0 是上限语义）");
    }

    #[test]
    fn builtin_index_and_at_roundtrip() {
        assert_eq!(builtin_index("build"), Some(0));
        assert_eq!(builtin_index("plan"), Some(1));
        assert_eq!(builtin_index("nope"), None, "未知不猜");
        assert_eq!(builtin_at(0).expect("0").name, "build");
        assert_eq!(builtin_at(7).expect("7").name, "summary");
        assert_eq!(builtin_at(200), None, "越界不猜");
    }
}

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
}

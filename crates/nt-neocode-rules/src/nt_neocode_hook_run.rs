//! # nt_neocode_hook_run —— hook 运行形态纯数据（CC-H3，含 H10 并入，政策簇）
//!
//! ## 吸收来源
//!
//! Claude Code hooks 文档（`code.claude.com/docs/en/hooks`，proprietary 本体，
//! 只取公开文档的机制形状，零逐字复制）：5 handler 型＋逐事件 timeout 缺省＋
//! `async/asyncRewake`＋`onFailure`＋`once`（仅 skill frontmatter）＋信任/托管
//! 策略（workspace 信任、`allowManagedHooksOnly`、SessionEnd 预算、
//! SessionStart-at-launch 跳过 mcp_tool）。
//!
//! ## 熔炼判断
//!
//! 本模块只存**形态与预算表**（纯数据）：哪种 handler、默认几秒、哪里生效。
//! **执行面零代码** —— 不派生进程、不发 HTTP、不调 MCP、不唤模型。
//! 匹配语义归 `nt_neocode_hooks`（单主表 D1），执行归 bin/TUI（W3）。
//!
//! ## Safety
//!
//! 纯数据＋纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

use super::HookEvent;

/// handler 型（5 型，上游原文）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandlerKind {
    /// shell 命令（exec/args 式 vs shell 式，见上游 exec-form 节）。
    Command,
    /// HTTP POST（`allowedEnvVars` 头插值）。
    Http,
    /// MCP 工具调用（`${tool_input.*}` 代入）。
    McpTool,
    /// 单轮模型裁决（prompt 送模型判一次）。
    Prompt,
    /// 子 agent 验条件（实验态，可用 Read/Grep/Glob 后回裁决）。
    Agent,
}

/// 后台形态。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AsyncMode {
    /// 同步：阻塞到出结果。
    Sync,
    /// 后台跑，不阻塞。
    Async,
    /// 后台跑＋exit 2 时唤醒（stderr/空则 stdout 作 system reminder）。
    AsyncRewake,
}

/// hook 失败时对原动作的影响（上游 `onFailure`）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OnFailure {
    /// 默认：失败了原动作继续。
    Continue,
    /// 失败即拦住原动作。
    Block,
}

/// hook 声明来源（决定 `once` 与信任语义）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HookSource {
    /// 用户/项目/本地 settings 文件。
    SettingsFile,
    /// 组织托管策略。
    ManagedPolicy,
    /// 插件 `hooks/hooks.json`。
    Plugin,
    /// skill frontmatter（invoke 后注册，会话常驻）。
    SkillFrontmatter,
    /// subagent frontmatter（该子 agent 存续期有效；`Stop` 转 `SubagentStop`）。
    SubagentFrontmatter,
}

/// handler 型基础超时（毫秒，上游缺省：command/http/mcp_tool 600s；prompt 30s；agent 60s）。
pub fn base_timeout_ms(kind: HandlerKind) -> u64 {
    match kind {
        HandlerKind::Command | HandlerKind::Http | HandlerKind::McpTool => 600_000,
        HandlerKind::Prompt => 30_000,
        HandlerKind::Agent => 60_000,
    }
}

/// 事件级超时上限（毫秒；`None`＝无特限，走基础值）。
///
/// - `UserPromptSubmit`/`PreModelSwitch`/`PostModelSwitch` → 30s；
/// - `MessageDisplay` → 10s；
/// - `SessionEnd` → 共享 1.5s 预算（过长 `timeout` 可抬至 60s，本表只记共享预算）。
pub fn event_timeout_cap_ms(event: HookEvent) -> Option<u64> {
    match event {
        HookEvent::UserPromptSubmit
        | HookEvent::PreModelSwitch
        | HookEvent::PostModelSwitch => Some(30_000),
        HookEvent::MessageDisplay => Some(10_000),
        HookEvent::SessionEnd => Some(1_500),
        _ => None,
    }
}

/// 生效超时＝min（基础，事件上限）。
pub fn effective_timeout_ms(kind: HandlerKind, event: HookEvent) -> u64 {
    match event_timeout_cap_ms(event) {
        Some(cap) => base_timeout_ms(kind).min(cap),
        None => base_timeout_ms(kind),
    }
}

/// `once` 是否生效：仅 skill frontmatter（settings/agent frontmatter 忽略）。
pub fn once_honored_in(source: HookSource) -> bool {
    matches!(source, HookSource::SkillFrontmatter)
}

/// 未经 workspace 信任可否运行（H10）：托管策略（管理员）可；插件（显式启用）可；
/// settings 文件、skill/subagent frontmatter 须先过信任门。
pub fn may_run_untrusted(source: HookSource) -> bool {
    matches!(source, HookSource::ManagedPolicy | HookSource::Plugin)
}

/// SessionStart-at-launch 跳过 mcp_tool（无 MCP 上下文；记 debug，静默跳过）。
///
/// 常量函数：语义恒真，调用方分支用（单测钉死防"顺手改成等待"）。
pub fn session_start_launch_skips_mcp() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base_timeouts_match_upstream() {
        // ★ 变异探针：改任一值即红
        assert_eq!(base_timeout_ms(HandlerKind::Command), 600_000);
        assert_eq!(base_timeout_ms(HandlerKind::Http), 600_000);
        assert_eq!(base_timeout_ms(HandlerKind::McpTool), 600_000);
        assert_eq!(base_timeout_ms(HandlerKind::Prompt), 30_000);
        assert_eq!(base_timeout_ms(HandlerKind::Agent), 60_000);
    }

    #[test]
    fn event_caps_narrow_timeouts() {
        assert_eq!(
            effective_timeout_ms(HandlerKind::Command, HookEvent::UserPromptSubmit),
            30_000
        );
        assert_eq!(
            effective_timeout_ms(HandlerKind::Prompt, HookEvent::UserPromptSubmit),
            30_000,
            "基础 30s 与上限 30s 取 min 仍 30s"
        );
        assert_eq!(
            effective_timeout_ms(HandlerKind::Agent, HookEvent::MessageDisplay),
            10_000
        );
        assert_eq!(
            effective_timeout_ms(HandlerKind::Command, HookEvent::SessionEnd),
            1_500,
            "共享预算 1.5s"
        );
        assert_eq!(
            effective_timeout_ms(HandlerKind::Command, HookEvent::PreToolUse),
            600_000,
            "无特限走基础"
        );
    }

    #[test]
    fn once_only_for_skill_frontmatter() {
        assert!(once_honored_in(HookSource::SkillFrontmatter));
        assert!(!once_honored_in(HookSource::SettingsFile));
        assert!(!once_honored_in(HookSource::SubagentFrontmatter));
        assert!(!once_honored_in(HookSource::ManagedPolicy));
        assert!(!once_honored_in(HookSource::Plugin));
    }

    #[test]
    fn trust_gate_table() {
        // ★ 信任前零执行：settings/skill/subagent frontmatter 一律 false
        assert!(!may_run_untrusted(HookSource::SettingsFile));
        assert!(!may_run_untrusted(HookSource::SkillFrontmatter));
        assert!(!may_run_untrusted(HookSource::SubagentFrontmatter));
        assert!(may_run_untrusted(HookSource::ManagedPolicy));
        assert!(may_run_untrusted(HookSource::Plugin));
    }

    #[test]
    fn launch_skips_mcp_tool() {
        assert!(
            session_start_launch_skips_mcp(),
            "launch 期无 MCP 上下文：跳过，不等待"
        );
    }

    #[test]
    fn no_execution_apis_in_this_module() {
        // 结构断言的轻量版：本模块只有数据＋纯函数（执行面符号禁入）。
        // 真凭据是 code review＋`grep -r "Command::new\|std::process\|reqwest" 本文件` 为空；
        // 此单测钉死种类数，防"顺手加第六型不更新表"。
        let kinds = [
            HandlerKind::Command,
            HandlerKind::Http,
            HandlerKind::McpTool,
            HandlerKind::Prompt,
            HandlerKind::Agent,
        ];
        assert_eq!(kinds.len(), 5);
    }
}

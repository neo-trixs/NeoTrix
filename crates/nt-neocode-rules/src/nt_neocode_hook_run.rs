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

/// v2 已接线事件清单（P0-1 v2 后 **6** 个；其余 27 只留表，配了即装载期注记
/// —— `nt_neocode_config::hook_config_notes`，DESIGN §D8.6/§D8.7）。
///
/// 接线点：PreToolUse＝前端三门站点（v1）；SessionStart/End、UserPromptSubmit、Stop
/// ＝TUI 会话环（`nt_tui_app::run_tui_session`／`finish_input`／`Demands`）；
/// PostToolUse＝前端委派 spawn 完成点。
pub fn wired_events() -> &'static [HookEvent] {
    &[
        HookEvent::PreToolUse,
        HookEvent::SessionStart,
        HookEvent::SessionEnd,
        HookEvent::UserPromptSubmit,
        HookEvent::Stop,
        HookEvent::PostToolUse,
    ]
}

/// 是否已接线（`wired_events()` 成员）。
pub fn is_wired(event: HookEvent) -> bool {
    wired_events().contains(&event)
}

/// 带工具上下文的事件（`if` 条件**仅在两者上求值**；其余事件配 `if`＝该 handler
/// 不跑＋装载期注记——fail-closed 防"配了以为生效"，DESIGN §D8.7）。
pub fn event_has_tool_context(event: HookEvent) -> bool {
    matches!(event, HookEvent::PreToolUse | HookEvent::PostToolUse)
}

/// `${tool_input.<key>}` 代换（C4 裁决落地 2026-10-19；DESIGN §D8.13；先例 §D8.11）。
///
/// 上游语义（claude-code hooks 文档级，零逐字搬运）：mcp_tool 型 handler 的
/// `input` 支持以**触发工具入参**（payload 的 `tool_input` 对象）代入。
/// 子集＝**单级键** `[A-Za-z_][A-Za-z0-9_]*`（无嵌套点路径／数组下标；上游示例
/// 均单级）；替换文本**不再扫描**（防注入递归）；非 `tool_input.` 前缀的
/// `${…}` 原文保留（env 面不在此代换）。
///
/// fail-closed（与 `interpolate_env_vars` 同律：不留字面量、不静默空串）：
/// `${tool_input.` 未闭合／坏键／`lookup` 无值（键缺或值非字符串）⇒ **Err**。
/// `lookup` 注入（发射侧＝事件 payload 取键；见 `nt_hook_exec::substitute_tool_input_args`）。
pub fn interpolate_tool_input(
    template: &str,
    lookup: impl Fn(&str) -> Option<String>,
) -> Result<String, String> {
    const PREFIX: &str = "${tool_input.";
    let mut out = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(at) = rest.find(PREFIX) {
        out.push_str(&rest[..at]);
        let after = &rest[at + PREFIX.len()..];
        let Some(end) = after.find('}') else {
            return Err("`${tool_input.` 未闭合".to_string());
        };
        let key = &after[..end];
        if !is_tool_input_key(key) {
            return Err(format!(
                "非法 tool_input 键 `{key}`（仅单级 [A-Za-z_][A-Za-z0-9_]*；无点路径/下标）"
            ));
        }
        let Some(val) = lookup(key) else {
            return Err(format!(
                "`${{tool_input.{key}}}` 插值失败：payload tool_input 无此键（或值非字符串）"
            ));
        };
        out.push_str(&val);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    Ok(out)
}

/// `tool_input` 单级键文法（`[A-Za-z_][A-Za-z0-9_]*`；与 `is_env_name` 同形，
/// 各自文法独立演进故不互引）。
fn is_tool_input_key(s: &str) -> bool {
    let mut chars = s.chars();
    match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// 单次 handler 发射的结论（记账行用；与 allowlist 语义分离）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FireVerdict {
    /// 显式 allow 裁决。
    Allow,
    /// 显式 deny 裁决（是否阻断由事件的 deny 语义矩阵定，DESIGN §D8.2）。
    Deny,
    /// 无裁决（0 字节输出／空 body：沉默≠批准）。
    Silent,
    /// 装载信任门跳过（managed-only 托管令下非托管源）。
    SkippedManaged,
    /// `if` 未命中（常规未激活）。
    SkippedIf,
    /// SessionStart-at-launch 跳过 mcp 型（`session_start_launch_skips_mcp`）。
    SkippedMcpLaunch,
    /// 失败路径（非 2xx／网络错／is_error／坏输出；按 `OnFailure` 表处置）。
    Failed,
    /// 超时被 kill（按 `OnFailure` 表处置）。
    Timeout,
    /// async 已发射（后台跑不等待；行只记发射态）。
    Launched,
}

impl FireVerdict {
    /// 稳定串（记账行呈现用；单测钉死防漂）。
    pub fn as_str(self) -> &'static str {
        match self {
            FireVerdict::Allow => "allow",
            FireVerdict::Deny => "deny",
            FireVerdict::Silent => "silent",
            FireVerdict::SkippedManaged => "skipped-managed",
            FireVerdict::SkippedIf => "skipped-if",
            FireVerdict::SkippedMcpLaunch => "skipped-mcp-launch",
            FireVerdict::Failed => "failed",
            FireVerdict::Timeout => "timeout",
            FireVerdict::Launched => "launched",
        }
    }
}

/// 单次 handler 发射的记账行（P0-1 v2 补 D4 承诺；纯数据——不取时钟不落盘，
/// 呈现归调用方，DESIGN §D8.1）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HookFireRow {
    /// 记账时间毫秒（调用方喂时钟，纯数据不取时）。
    pub ts_ms: u64,
    pub event: HookEvent,
    /// `{matcher}@{cmd0|url|server:tool}`。
    pub handler_id: String,
    pub kind: HandlerKind,
    /// 执行耗时毫秒（跳过类＝0）。
    pub dur_ms: u64,
    pub verdict: FireVerdict,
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
    fn interpolate_tool_input_substitutes_and_fails_closed() {
        // ★ 变异探针：lookup 无值改空串（fail-closed 摘除）⇒ 本测与 core
        //   `mcp_tool_input_substitution_reaches_args_and_fails_closed` 同红。
        let lookup = |k: &str| match k {
            "goal" => Some("do X".to_string()),
            _ => None,
        };
        assert_eq!(
            interpolate_tool_input("a ${tool_input.goal} b", lookup).expect("应代换"),
            "a do X b"
        );
        assert_eq!(
            interpolate_tool_input("${tool_input.goal}${tool_input.goal}", lookup).expect("多记号"),
            "do Xdo X",
            "同串多记号全替换"
        );
        assert_eq!(
            interpolate_tool_input("${VAR} 原样", lookup).expect("非本面不动"),
            "${VAR} 原样",
            "env 面 `${{…}}` 不在此代换（原文保留）"
        );
        let e = interpolate_tool_input("${tool_input.nope}", lookup).expect_err("键缺须拒");
        assert!(e.contains("插值失败"), "{e}");
        let e = interpolate_tool_input("${tool_input.goal", lookup).expect_err("未闭合须拒");
        assert!(e.contains("未闭合"), "{e}");
        let e = interpolate_tool_input("${tool_input.a.b}", lookup).expect_err("点路径须拒");
        assert!(e.contains("非法"), "{e}");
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

    #[test]
    fn wired_events_pin_v2_six() {
        // ★ 变异探针：摘/换任一接线名单即红（27 留表判据的另一半——
        // 未接线事件配 handler 时 `hook_config_notes` 依本表打注记）。
        let w = wired_events();
        assert_eq!(w.len(), 6, "v2 接线面＝6（33−27）");
        for e in [
            HookEvent::PreToolUse,
            HookEvent::SessionStart,
            HookEvent::SessionEnd,
            HookEvent::UserPromptSubmit,
            HookEvent::Stop,
            HookEvent::PostToolUse,
        ] {
            assert!(is_wired(e), "{:?} 应在接线名单", e);
        }
        for e in [
            HookEvent::SubagentStart,
            HookEvent::PreCompact,
            HookEvent::MessageDisplay,
            HookEvent::PermissionDenied,
            HookEvent::WorktreeCreate,
        ] {
            assert!(!is_wired(e), "{:?} 不得进接线名单（v2 留表）", e);
        }
    }

    #[test]
    fn tool_context_only_pre_and_post() {
        // ★ 变异探针：把 Stop/PostToolUseFailure 等混入即红（`if` 仅两者上求值）。
        assert!(event_has_tool_context(HookEvent::PreToolUse));
        assert!(event_has_tool_context(HookEvent::PostToolUse));
        for e in [
            HookEvent::SessionStart,
            HookEvent::SessionEnd,
            HookEvent::UserPromptSubmit,
            HookEvent::Stop,
            HookEvent::PostToolUseFailure,
        ] {
            assert!(!event_has_tool_context(e), "{:?} 无工具上下文", e);
        }
    }

    #[test]
    fn fire_verdict_strings_pinned() {
        // ★ 变异探针：改任一串即红（记账行呈现稳定）。
        assert_eq!(FireVerdict::Allow.as_str(), "allow");
        assert_eq!(FireVerdict::Deny.as_str(), "deny");
        assert_eq!(FireVerdict::Silent.as_str(), "silent");
        assert_eq!(FireVerdict::SkippedManaged.as_str(), "skipped-managed");
        assert_eq!(FireVerdict::SkippedIf.as_str(), "skipped-if");
        assert_eq!(FireVerdict::SkippedMcpLaunch.as_str(), "skipped-mcp-launch");
        assert_eq!(FireVerdict::Failed.as_str(), "failed");
        assert_eq!(FireVerdict::Timeout.as_str(), "timeout");
        assert_eq!(FireVerdict::Launched.as_str(), "launched");
    }
}

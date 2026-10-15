//! `nt_hooks` — 声明式 hook 前检（TORCH 四钩子 + hookify 规则熔炼，防御视角）。
//!
//! 事件域 + 子串条件 → Warn / Block（`nt_hook_rules` 交换格式在 neotrix-core 侧，
//! 跨 crate 不可直引 —— 本模块是 neobot 侧的执行形态，规则表由调用方供给，
//! 零硬编码规则）。Warn → `PolicyDecision::Ask`（需人看一眼，headless 按拒）；
//! Block → `PolicyDecision::Deny`。无命中 ⇒ `None`（走既有 gate，不旁路）。
//! 纯函数（审计落盘是调用方的事）。无 unwrap / expect / panic。

use crate::nt_policy::PolicyDecision;

/// hook 事件（TORCH 四钩子对位）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NtHookEvent {
    /// 用户消息进入（≈ UserPromptSubmit）。
    MessageIngress,
    /// 工具调用前（≈ PreToolUse）。
    ToolInvoke,
    /// 工具结果回（≈ PostToolUse）。
    ToolResult,
    /// 轮次结束（≈ Stop）。
    TurnEnd,
}

impl NtHookEvent {
    pub fn as_str(self) -> &'static str {
        match self {
            NtHookEvent::MessageIngress => "MessageIngress",
            NtHookEvent::ToolInvoke => "ToolInvoke",
            NtHookEvent::ToolResult => "ToolResult",
            NtHookEvent::TurnEnd => "TurnEnd",
        }
    }
}

/// hook 动作。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NtHookAction {
    Warn,
    Block,
}

/// 单条 hook 规则（调用方供给的声明式表）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NtHookRule {
    pub event: NtHookEvent,
    pub action: NtHookAction,
    /// 子串条件（空 ⇒ 全命中该事件）。
    pub pattern: String,
}

/// hook 求值：同事件首个条件命中；无命中 ⇒ `None`（走既有 gate）。
pub fn nt_hook_eval(
    rules: &[NtHookRule],
    event: NtHookEvent,
    text: &str,
) -> Option<(NtHookAction, String)> {
    rules
        .iter()
        .filter(|r| r.event == event)
        .filter(|r| r.pattern.is_empty() || text.contains(r.pattern.as_str()))
        .map(|r| (r.action, format!("hook:{}:{}", r.event.as_str(), r.pattern)))
        .next()
}

/// 动作转门决策（Warn→Ask，Block→Deny；调用方审计记 rule 原样透出）。
pub fn nt_hook_decision(action: NtHookAction, rule: &str, reason: &str) -> PolicyDecision {
    match action {
        NtHookAction::Warn => PolicyDecision::Ask {
            rule: rule.to_string(),
            reason: reason.to_string(),
        },
        NtHookAction::Block => PolicyDecision::Deny {
            rule: rule.to_string(),
            reason: reason.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nt_rule(event: NtHookEvent, action: NtHookAction, pattern: &str) -> NtHookRule {
        NtHookRule {
            event,
            action,
            pattern: pattern.to_string(),
        }
    }

    #[test]
    fn test_hook_eval_scopes_and_maps() {
        let rules = vec![
            nt_rule(NtHookEvent::ToolInvoke, NtHookAction::Block, "rm -rf"),
            nt_rule(NtHookEvent::ToolInvoke, NtHookAction::Warn, "curl"),
        ];
        let (a, rule) = nt_hook_eval(&rules, NtHookEvent::ToolInvoke, "rm -rf /").expect("命中");
        assert_eq!(a, NtHookAction::Block);
        assert!(rule.contains("ToolInvoke"));
        let (w, _) = nt_hook_eval(&rules, NtHookEvent::ToolInvoke, "curl x").expect("命中");
        assert_eq!(w, NtHookAction::Warn);
        assert!(nt_hook_eval(&rules, NtHookEvent::ToolInvoke, "ls").is_none());
        assert!(
            nt_hook_eval(&rules, NtHookEvent::TurnEnd, "rm -rf /").is_none(),
            "事件域隔离"
        );
    }

    #[test]
    fn test_decision_warn_is_ask_block_is_deny() {
        match nt_hook_decision(NtHookAction::Warn, "r", "why") {
            PolicyDecision::Ask { rule, .. } => assert_eq!(rule, "r"),
            other => panic!("Warn 必须转 Ask，得到 {other:?}"),
        }
        match nt_hook_decision(NtHookAction::Block, "r", "why") {
            PolicyDecision::Deny { rule, .. } => assert_eq!(rule, "r"),
            other => panic!("Block 必须转 Deny，得到 {other:?}"),
        }
    }
}

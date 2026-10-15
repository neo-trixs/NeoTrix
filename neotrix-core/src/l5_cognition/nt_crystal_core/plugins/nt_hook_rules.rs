//! NT-HOOK-RULES — hook 规则求值（hookify md+YAML + TORCH 四钩子熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯规则求值（交换格式 + 判定器）：事件匹配 + 子串条件 → Warn / Block / Allow。
//! 执行权仍归 shield guard（本模块是可移植的规则表达，不平行重造执行引擎）。
//! 无 unwrap / expect / panic。

/// hook 动作（hookify `warn` / `block` 对应面）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NtHookAction {
    Warn,
    Block,
}

/// 单条 hook 规则。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NtHookRule {
    /// 事件：如 `PreToolUse` / `PostToolUse` / `UserPromptSubmit` / `Stop`。
    pub event: String,
    pub action: NtHookAction,
    /// 子串条件（空 ⇒ 全命中该事件）。
    pub pattern: String,
}

/// hook 事件词汇表（TORCH 四钩子 + hookify 事件面：闭集，防事件名漂移）。
pub const NT_HOOK_EVENTS: &[&str] =
    &["UserPromptSubmit", "PreToolUse", "PostToolUse", "Stop"];

/// 事件名是否在词汇表内。
pub fn nt_event_known(event: &str) -> bool {
    NT_HOOK_EVENTS.contains(&event)
}

/// hook 求值：同事件规则中首个条件命中的动作；无命中 ⇒ `None`（= Allow，调用方解释）。
pub fn nt_hook_eval(rules: &[NtHookRule], event: &str, text: &str) -> Option<NtHookAction> {
    rules
        .iter()
        .filter(|r| r.event == event)
        .filter(|r| r.pattern.is_empty() || text.contains(r.pattern.as_str()))
        .map(|r| r.action)
        .next()
}

/// 热插拔标记：hook 规则。
pub struct NtHookRulesPlugin;

impl super::nt_plugin::CrystalPlugin for NtHookRulesPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_hook_rules"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "integration"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["hook_eval"]
    }
    fn speculation_safe(&self) -> bool {
        true
    }
    fn fan_out_safe(&self) -> bool {
        true
    }
    fn tool_quota(&self) -> u32 {
        20
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn nt_rule(event: &str, action: NtHookAction, pattern: &str) -> NtHookRule {
        NtHookRule {
            event: event.into(),
            action,
            pattern: pattern.into(),
        }
    }

    #[test]
    fn test_hook_eval_warn_block_allow() {
        let rules = vec![
            nt_rule("PreToolUse", NtHookAction::Warn, "curl"),
            nt_rule("PreToolUse", NtHookAction::Block, "rm -rf"),
        ];
        assert_eq!(
            nt_hook_eval(&rules, "PreToolUse", "curl https://x"),
            Some(NtHookAction::Warn)
        );
        assert_eq!(
            nt_hook_eval(&rules, "PreToolUse", "rm -rf /"),
            Some(NtHookAction::Block)
        );
        assert_eq!(nt_hook_eval(&rules, "PreToolUse", "ls"), None);
        assert_eq!(nt_hook_eval(&rules, "Stop", "rm -rf /"), None, "事件域隔离");
    }

    #[test]
    fn test_empty_pattern_matches_event() {
        let rules = vec![nt_rule("Stop", NtHookAction::Warn, "")];
        assert_eq!(
            nt_hook_eval(&rules, "Stop", "anything"),
            Some(NtHookAction::Warn)
        );
        assert!(nt_hook_eval(&[], "Stop", "anything").is_none());
    }

    #[test]
    fn test_event_vocabulary_is_closed() {
        assert_eq!(NT_HOOK_EVENTS.len(), 4);
        assert!(nt_event_known("PreToolUse"));
        assert!(!nt_event_known("PreExec"), "词汇表外事件必须判红");
    }
}

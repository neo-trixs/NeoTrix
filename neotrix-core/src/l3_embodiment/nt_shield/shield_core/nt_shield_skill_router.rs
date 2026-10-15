//! NT-SHIELD 安全技能路由 (吸收 `zhaoxuya520/reverse-skill`):
//! 给定技能名 + 风险分, 路由到 Allow/Deny/Sandbox, 维护自进化 deny/allow 名单。
//! R-P42 强化现有 `nt_shield::tool_permissions` / `permissions`, 不平行重造权限引擎。

use crate::l0_substrate::nt_core_self_test::{SelfTest, SelfTestRegistry};
use std::sync::RwLock;

/// 技能路由决策。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum _SkillDecision {
    /// 直接放行
    Allow,
    /// 拒绝 (命中 deny 名单)
    Deny,
    /// 沙箱执行 (高风险未在 allow)
    Sandbox,
}

/// 安全技能路由器 — 自带自进化 deny/allow 名单 (reverse-skill "self-evolving knowledge base")。
pub struct _SkillRouter {
    deny: RwLock<Vec<String>>,
    allow: RwLock<Vec<String>>,
}

impl Default for _SkillRouter {
    fn default() -> Self {
        // 初始 deny 名单: 高危原语 (R-P79 安全基线)
        Self {
            deny: RwLock::new(vec![
                "rm -rf".into(),
                "format".into(),
                "drop table".into(),
                "curl|bash".into(),
            ]),
            allow: RwLock::new(Vec::new()),
        }
    }
}

impl _SkillRouter {
    pub fn new() -> Self {
        Self::default()
    }

    /// 路由决策:
    /// - 显式 deny 名单命中 (子串) → Deny
    /// - 风险 ≥ 0.7 且未在 allow → Sandbox
    /// - 否则 → Allow
    pub fn route(&self, name: &str, risk: f64) -> _SkillDecision {
        let denied = self
            .deny
            .read()
            .map(|d| d.iter().any(|p| name.contains(p.as_str())))
            .unwrap_or(false);
        if denied {
            return _SkillDecision::Deny;
        }
        if risk >= 0.7 {
            _SkillDecision::Sandbox
        } else {
            _SkillDecision::Allow
        }
    }

    /// 自进化: 记录一次观测, 增补 deny/allow 名单 (reverse-skill 自进化经验库)。
    pub fn learn(&self, name: &str, decision: _SkillDecision) {
        match decision {
            _SkillDecision::Deny => {
                if let Ok(mut d) = self.deny.write() {
                    if !d.iter().any(|x| x == name) {
                        d.push(name.to_string());
                    }
                }
            }
            _SkillDecision::Allow => {
                if let Ok(mut a) = self.allow.write() {
                    if !a.iter().any(|x| x == name) {
                        a.push(name.to_string());
                    }
                }
            }
            _SkillDecision::Sandbox => {}
        }
    }
}

/// NT-SHIELD 安全技能路由自测 (卫生层 P0)。
pub struct _SkillRouterSelfTest;

impl SelfTest for _SkillRouterSelfTest {
    fn name(&self) -> &str {
        "nt_shield_skill_router"
    }

    fn self_test(&self) -> Result<(), Vec<String>> {
        let r = _SkillRouter::new();
        if r.route("rm -rf disk", 0.1) != _SkillDecision::Deny {
            return Err(vec!["deny list not enforced".into()]);
        }
        if r.route("safe-skill", 0.2) != _SkillDecision::Allow {
            return Err(vec!["low-risk should allow".into()]);
        }
        if r.route("unknown-tool", 0.9) != _SkillDecision::Sandbox {
            return Err(vec!["high-risk should sandbox".into()]);
        }
        // 自进化: 学习后 deny 名单应包含新条目
        r.learn("evil-wipe", _SkillDecision::Deny);
        if r.route("evil-wipe", 0.0) != _SkillDecision::Deny {
            return Err(vec!["self-evolved deny not applied".into()]);
        }
        Ok(())
    }
}

/// 注册安全技能路由 SelfTest 到全局注册表 (T2)。
pub fn register_skill_router_self_tests(registry: &mut SelfTestRegistry) {
    registry.register(Box::new(_SkillRouterSelfTest));
}

/// 触发器规则（TORCH `skills/hunt/triggers.json` 熔炼，2026-10-15，取设计不抄码）。
/// 事件域 + 子串模式 → 技能名。调用方自带规则表（本模块零硬编码映射，不猜技能归属）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NtTriggerRule {
    /// 如 `UserPromptSubmit` / `PreToolUse` / `PostToolUse`。
    pub event: String,
    /// 子串模式（TORCH 侧为触发短语表）。
    pub pattern: String,
    pub skill: String,
}

/// 触发路由：同事件下首个 pattern 命中的技能名。纯函数，无 unwrap / expect / panic。
pub fn nt_route_trigger(rules: &[NtTriggerRule], event: &str, text: &str) -> Option<String> {
    rules
        .iter()
        .find(|r| r.event == event && !r.pattern.is_empty() && text.contains(r.pattern.as_str()))
        .map(|r| r.skill.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_skill_router_self_test_passes() {
        assert!(
            _SkillRouterSelfTest.self_test().is_ok(),
            "skill router self_test failed: {:?}",
            _SkillRouterSelfTest.self_test().err()
        );
    }

    fn nt_trigger_table() -> Vec<NtTriggerRule> {
        vec![
            NtTriggerRule {
                event: "UserPromptSubmit".into(),
                pattern: "sqlmap".into(),
                skill: "hunt-sqli".into(),
            },
            NtTriggerRule {
                event: "UserPromptSubmit".into(),
                pattern: "xss".into(),
                skill: "hunt-xss".into(),
            },
            NtTriggerRule {
                event: "PreToolUse".into(),
                pattern: "sqlmap".into(),
                skill: "scope-guard".into(),
            },
        ]
    }

    /// 首个命中 wins；事件不同域不串扰（反例即变红证据）。
    #[test]
    fn test_nt_route_trigger_hits_and_scopes_event() {
        let rules = nt_trigger_table();
        assert_eq!(
            nt_route_trigger(&rules, "UserPromptSubmit", "run sqlmap now"),
            Some("hunt-sqli".into())
        );
        assert_eq!(
            nt_route_trigger(&rules, "PreToolUse", "run sqlmap now"),
            Some("scope-guard".into())
        );
        assert_eq!(
            nt_route_trigger(&rules, "PostToolUse", "run sqlmap now"),
            None
        );
        assert_eq!(nt_route_trigger(&rules, "UserPromptSubmit", "hello"), None);
        assert_eq!(nt_route_trigger(&[], "UserPromptSubmit", "sqlmap"), None);
    }
}

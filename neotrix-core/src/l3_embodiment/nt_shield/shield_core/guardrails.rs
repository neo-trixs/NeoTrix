/// Guardrails system — Task and Agent-level validation.
/// Pre-execution checks, post-execution validation, and output screening.
use serde::{Deserialize, Serialize};
use crate::l3_embodiment::nt_shield::shield_core::tool_permissions::ToolPermission;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GuardrailConfig {
    pub max_tool_calls: usize,         // max tool calls per task
    pub max_input_length: usize,       // max input length for any tool
    pub max_output_length: usize,      // max output length (truncation)
    pub allowed_paths: Vec<String>,    // allowed filesystem prefixes
    pub blocked_paths: Vec<String>,    // blocked filesystem prefixes
    pub allowed_domains: Vec<String>,  // allowed network domains
    pub blocked_domains: Vec<String>,  // blocked network domains
    pub require_confirmation: Vec<ToolPermission>, // permissions needing user ok
    /// P1-9 三层策略预算 (吸收 omnigent server/agent/session 三层叠加策略引擎):
    /// server 层全局上限 / agent 层每 agent 上限 / session 层每会话上限。
    /// 三层叠加: 任一层的 cap 被突破即拦截 (最严格者生效)。
    /// omnigent 原文: "three-layer stacked policy engine (server/agent/session)
    /// with approve/cap/budget"。
    pub server_tool_cap: usize,
    pub agent_tool_cap: usize,
    pub session_tool_cap: usize,
    /// P0-1/P0-2 敏感工具独立网关校验（陷阱 06：权限穿透与越权委派）。
    /// 列表内工具（如 rm/drop/send）必须经独立网关校验，禁止直接执行。
    /// 缺省空 = 无敏感工具（向后兼容）。
    pub sensitive_tools: Vec<String>,
}

impl Default for GuardrailConfig {
    fn default() -> Self {
        Self {
            max_tool_calls: 200,
            max_input_length: 100_000,
            max_output_length: 500_000,
            allowed_paths: vec!["/tmp".into(), ".".into()],
            blocked_paths: vec!["/etc".into(), "/sys".into()],
            allowed_domains: vec![],
            blocked_domains: vec!["localhost".into(), "127.0.0.1".into()],
            require_confirmation: vec![ToolPermission::Shell, ToolPermission::SystemConfig],
            server_tool_cap: 10_000,
            agent_tool_cap: 2_000,
            session_tool_cap: 500,
            // P0-1 最小权限原则：破坏性工具默认入网关清单（缺省空 = 机制永不触发，
            // 那不是「默认安全」而是「默认失守」——check-privilege.sh G1 守此条）。
            sensitive_tools: vec![
                "rm".into(),
                "delete".into(),
                "drop".into(),
                "send".into(),
                "exec".into(),
            ],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct _GuardrailResult {
    pub passed: bool,
    pub violations: Vec<_GuardrailViolation>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct _GuardrailViolation {
    pub rule: String,
    pub detail: String,
    pub severity: ViolationSeverity,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum ViolationSeverity {
    Warning,
    Blocked,
    Critical,
}

/// Pre-execution guard: checks if a tool call should be allowed
pub struct _InputGuardrail {
    config: GuardrailConfig,
}

impl _InputGuardrail {
    pub fn new(config: GuardrailConfig) -> Self {
        Self { config }
    }

    /// Validate a tool call before execution
    pub fn validate(&self, tool_id: &str, input: &str, permission: Option<&ToolPermission>) -> _GuardrailResult {
        let mut violations = Vec::new();

        // Check input length
        if input.len() > self.config.max_input_length {
            violations.push(_GuardrailViolation {
                rule: "max_input_length".into(),
                detail: format!("Input length {} exceeds max {}", input.len(), self.config.max_input_length),
                severity: ViolationSeverity::Blocked,
            });
        }

        // Check permission
        if let Some(perm) = permission {
            if self.config.require_confirmation.contains(perm) {
                violations.push(_GuardrailViolation {
                    rule: "require_confirmation".into(),
                    detail: format!("Tool '{}' requires confirmation for {:?}", tool_id, perm),
                    severity: ViolationSeverity::Warning,
                });
            }
        }

        // P0-1/P0-2 敏感工具独立网关校验（陷阱 06）：列表内工具禁止直接执行，
        // 必须经独立网关校验。fail-closed：命中即 Blocked。
        if self.config.sensitive_tools.iter().any(|t| tool_id.contains(t)) {
            violations.push(_GuardrailViolation {
                rule: "sensitive_tool_gateway".into(),
                detail: format!(
                    "Tool '{}' is in sensitive_tools list; must go through independent gateway",
                    tool_id
                ),
                severity: ViolationSeverity::Blocked,
            });
        }

        // Check paths (if input looks like a path)
        if input.contains('/') || input.contains('\\') {
            for blocked in &self.config.blocked_paths {
                if input.contains(blocked.as_str()) {
                    violations.push(_GuardrailViolation {
                        rule: "blocked_path".into(),
                        detail: format!("Input references blocked path '{}'", blocked),
                        severity: ViolationSeverity::Blocked,
                    });
                }
            }
        }

        _GuardrailResult {
            passed: violations.iter().all(|v| v.severity != ViolationSeverity::Blocked),
            violations,
        }
    }

    /// Check if a tool call count exceeds the limit
    pub fn _check_tool_limit(&self, call_count: usize) -> _GuardrailResult {
        if call_count > self.config.max_tool_calls {
            _GuardrailResult {
                passed: false,
                violations: vec![_GuardrailViolation {
                    rule: "max_tool_calls".into(),
                    detail: format!("Tool call count {} exceeds max {}", call_count, self.config.max_tool_calls),
                    severity: ViolationSeverity::Critical,
                }],
            }
        } else {
            _GuardrailResult {
                passed: true,
                violations: vec![],
            }
        }
    }

    /// P1-9 三层预算检查 (omnigent 模式): server/agent/session 三层叠加,
    /// 任一 cap 突破即拦截 (最严格者生效)。
    /// 返回 (passed, 违规列表)。
    pub fn _check_three_layer_budget(
        &self,
        server_calls: usize,
        agent_calls: usize,
        session_calls: usize,
    ) -> _GuardrailResult {
        let mut violations = Vec::new();
        if server_calls > self.config.server_tool_cap {
            violations.push(_GuardrailViolation {
                rule: "server_tool_cap".into(),
                detail: format!("Server tool calls {} exceed cap {}", server_calls, self.config.server_tool_cap),
                severity: ViolationSeverity::Critical,
            });
        }
        if agent_calls > self.config.agent_tool_cap {
            violations.push(_GuardrailViolation {
                rule: "agent_tool_cap".into(),
                detail: format!("Agent tool calls {} exceed cap {}", agent_calls, self.config.agent_tool_cap),
                severity: ViolationSeverity::Critical,
            });
        }
        if session_calls > self.config.session_tool_cap {
            violations.push(_GuardrailViolation {
                rule: "session_tool_cap".into(),
                detail: format!("Session tool calls {} exceed cap {}", session_calls, self.config.session_tool_cap),
                severity: ViolationSeverity::Critical,
            });
        }
        _GuardrailResult {
            passed: violations.is_empty(),
            violations,
        }
    }
}

/// Post-execution guard: validates tool output
pub struct _OutputGuardrail {
    config: GuardrailConfig,
}

impl _OutputGuardrail {
    pub fn new(config: GuardrailConfig) -> Self {
        Self { config }
    }

    /// Validate tool output before returning to LLM
    pub fn validate(&self, output: &str) -> _GuardrailResult {
        let mut violations = Vec::new();

        // Check output length (only warn, don't block)
        if output.len() > self.config.max_output_length {
            violations.push(_GuardrailViolation {
                rule: "max_output_length".into(),
                detail: format!("Output {} exceeds max {}", output.len(), self.config.max_output_length),
                severity: ViolationSeverity::Warning,
            });
        }

        _GuardrailResult {
            passed: violations.iter().all(|v| v.severity == ViolationSeverity::Warning),
            violations,
        }
    }
}

/// Combined guardrail system
pub struct GuardrailSystem {
    pub input: _InputGuardrail,
    pub output: _OutputGuardrail,
    pub config: GuardrailConfig,
    tool_call_count: std::sync::atomic::AtomicUsize,
}

impl GuardrailSystem {
    pub fn new(config: GuardrailConfig) -> Self {
        Self {
            input: _InputGuardrail::new(config.clone()),
            output: _OutputGuardrail::new(config.clone()),
            tool_call_count: std::sync::atomic::AtomicUsize::new(0),
            config,
        }
    }

    pub fn check_tool_call(&self, tool_id: &str, input: &str, permission: Option<&ToolPermission>) -> _GuardrailResult {
        let prev_count = self.tool_call_count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let call_count = prev_count + 1; // post-increment — actual call number
        let mut violations = Vec::new();

        // Tool call limit
        let limit_result = self.input._check_tool_limit(call_count);
        violations.extend(limit_result.violations);

        // Input validation
        let input_result = self.input.validate(tool_id, input, permission);
        violations.extend(input_result.violations);

        _GuardrailResult {
            passed: violations.iter().all(|v| v.severity != ViolationSeverity::Blocked),
            violations,
        }
    }

    pub fn _check_output(&self, output: &str) -> _GuardrailResult {
        self.output.validate(output)
    }

    pub fn _reset_call_count(&self) {
        self.tool_call_count.store(0, std::sync::atomic::Ordering::SeqCst);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_default_config() {
        let config = GuardrailConfig::default();
        assert_eq!(config.max_tool_calls, 200);
    }

    #[test]
    fn test_input_guardrail_blocks_long_input() {
        let config = GuardrailConfig {
            max_input_length: 10,
            ..Default::default()
        };
        let guard = _InputGuardrail::new(config);
        let result = guard.validate("test", "this is a very long input that exceeds the limit", None);
        assert!(!result.passed);
        assert!(result.violations.iter().any(|v| v.rule == "max_input_length"));
    }

    #[test]
    fn test_input_guardrail_allows_short_input() {
        let config = GuardrailConfig::default();
        let guard = _InputGuardrail::new(config);
        let result = guard.validate("test", "short", None);
        assert!(result.passed);
    }

    #[test]
    fn test_input_guardrail_blocks_path_traversal() {
        let config = GuardrailConfig::default();
        let guard = _InputGuardrail::new(config);
        let result = guard.validate("read_file", "../../etc/passwd", None);
        assert!(!result.passed);
    }

    #[test]
    fn test_tool_call_limit() {
        let config = GuardrailConfig {
            max_tool_calls: 1,
            ..Default::default()
        };
        let guard = _InputGuardrail::new(config);
        // 0 calls → ok
        assert!(guard._check_tool_limit(0).passed);
        // 1 call → exactly at limit
        assert!(guard._check_tool_limit(1).passed);
        // 2 calls → exceeds
        assert!(!guard._check_tool_limit(2).passed);
    }

    #[test]
    fn test_guardrail_system() {
        let system = GuardrailSystem::new(GuardrailConfig::default());
        let result = system.check_tool_call("web_scrape", "https://example.com", Some(&ToolPermission::Network));
        // Should pass (no blocking violations for a normal URL)
        assert!(result.passed);
    }

    #[test]
    fn test_output_guardrail_warns_on_long() {
        let config = GuardrailConfig {
            max_output_length: 5,
            ..Default::default()
        };
        let guard = _OutputGuardrail::new(config);
        let result = guard.validate("very long output");
        assert!(result.passed); // Warnings don't block
        assert!(result.violations.iter().any(|v| v.rule == "max_output_length"));
    }
}

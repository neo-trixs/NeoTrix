//! Magpie-style LLM Gateway — unified OpenAI-compatible endpoint with complexity-aware routing
//!
//! ## 为什么需要它 (magpie yetone/magpie 4.4k★ 核心洞见)
//!
//! - **凭据不自持**：agent 永不持有厂商 key/URL，key 只在网关
//! - **协议兼容优先**：一个 base_url 暴露 OpenAI/Anthropic/Gemini 多协议 ⇒ agent 零改动
//! - **单一收口点**：所有第三方调用走统一网关，网关做路由、key注入、复杂度决策
//!
//! ## 设计原则
//!
//! 1. **Agent 零感知**：agent 只填一个 base_url (`http://127.0.0.1:3000/v1`)
//! 2. **key 隔离**：所有厂商 key 只存在网关内部，不出进程
//! 3. **复杂度路由**：根据任务复杂度 → 智能选择模型
//! 4. **向后兼容**：支持 OpenAI `/v1/chat/completions` + Anthropic Messages + Gemini
//!
//! ## 与现有架构的关系
//!
//! - 当前 `neobot channel serve` 是长轮询渠道，**不是** `/v1` 网关
//! - 本网关独立运行，作为 `neobot` 的默认对外意识体核心
//! - 晶体核心 (`nt_crystal_core`) 将决定路由策略（后续融合）

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::sync::{Arc, RwLock};
use std::fmt;

#[derive(Debug, Clone)]
pub struct TaskComplexity {
    /// 任务类型 (简单问答/复杂推理/代码生成/调试/创意写作等)
    pub task_type: TaskType,
    /// 上下文长度 token
    pub context_tokens: u32,
    /// 是否需要工具使用
    pub requires_tools: bool,
    /// 是否要求确定性输出 (无幻觉)
    pub requires_deterministic: bool,
    /// 延迟预算 ms
    pub latency_budget_ms: u32,
    /// 费用预算 USD
    pub cost_budget_usd: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TaskType {
    SimpleQuestion,         // 简单问答 (<100 tokens, 事实性)
    Reasoning,              // 复杂推理 (>500 tokens, 多步骤)
    CodeGeneration,         // 代码生成 (需要沙箱验证)
    Debugging,              // 调试 (需要历史理解)
    CreativeWriting,        // 创意写作 (高自由度)
    DataAnalysis,           // 数据分析 (需要结构化输出)
    SystemDesign,           // 系统设计 (跨领域知识)
    EmotionalSupport,       // 情感支持 (需要同理心)
    Educational,            // 教育辅导 (循序渐进)
    Research,               // 研究综述 (多源整合)
}

/// Magpie 风格统一网关
#[derive(Debug)]
pub struct MagpieGateway {
    /// 网关配置
    config: Arc<RwLock<GatewayConfig>>,
    /// 注册的所有 provider (key 由网关管理)
    providers: Arc<RwLock<HashMap<String, Provider>>>,
    /// 复杂度 → 模型映射表
    complexity_router: Arc<RwLock<ComplexityRouter>>,
    /// 内置的本地模型池 (llama.cpp/Ollama)
    local_models: Arc<RwLock<Vec<ModelProfile>>>,
}

#[derive(Debug, Clone)]
pub struct GatewayConfig {
    /// 监听地址
    pub bind_addr: String,
    /// 认证密钥 (用于 internal calls)
    pub auth_token: Option<String>,
    /// 日志级别
    pub log_level: String,
    /// 最大并发请求数
    pub max_concurrent: u32,
}

#[derive(Debug, Clone)]
pub struct Provider {
    /// 提供商名称 (openai/anthropic/google/etc.)
    pub name: String,
    /// API key (仅存于网关内)
    pub api_key: SecretHandle,
    /// base_url
    pub base_url: String,
    /// 支持的协议列表
    pub supported_protocols: Vec<ProtocolType>,
    /// 健康状态
    pub healthy: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProtocolType {
    OpenAIChat,           // /v1/chat/completions
    OpenAIResponses,      // /v1/responses
    AnthropicMessages,    // /v1/messages
    GeminiGenerateContent, // /v1beta/models/{m}:generateContent
}

#[derive(Debug, Default)]
pub struct ComplexityRouter {
    /// 简单任务 → 轻量模型
    simple_task: ModelSelector,
    /// 复杂推理 → 大模型
    reasoning: ModelSelector,
    /// 代码生成 → 代码优化模型
    code_generation: ModelSelector,
    /// 情感支持 → 同理心模型
    emotional_support: ModelSelector,
    /// 教育辅导 → 循序渐进模型
    educational: ModelSelector,
    /// 默认兜底
    fallback: ModelSelector,
}

#[derive(Debug, Clone, Default)]
pub struct ModelSelector {
    /// 首选模型 ID
    pub primary: String,
    /// 备选模型 ID (failover)
    pub backup: Option<String>,
    /// 启用条件 (函数)
    pub condition: Option<String>,
}

#[derive(Debug, Clone)]
pub struct ModelProfile {
    pub name: String,
    pub path: String,
    pub size_gb: f64,
    pub params: u32,
    pub is_local: bool,
}

/// 脱敏句柄 (SecretHandle 复用 nt_provider.rs 逻辑)
#[derive(Clone, Debug)]
pub struct SecretHandle {
    secret_env: String,
}

impl SecretHandle {
    pub fn new(env_name: String) -> Self {
        Self { secret_env: env_name }
    }

    pub fn with_secret<T>(&self, f: impl FnOnce(&str) -> T) -> T {
        let secret = std::env::var(&self.secret_env).unwrap_or_default();
        f(&secret)
    }

    pub fn expose_secret(&self) -> String {
        std::env::var(&self.secret_env).unwrap_or_default()
    }

    pub fn is_empty(&self) -> bool {
        self.expose_secret().is_empty()
    }
}

impl fmt::Display for SecretHandle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "***** (env:{})", self.secret_env)
    }
}

impl MagpieGateway {
    /// 创建新的网关实例
    pub fn new(config: GatewayConfig) -> Self {
        Self {
            config: Arc::new(RwLock::new(config)),
            providers: Arc::new(RwLock::new(HashMap::new())),
            complexity_router: Arc::new(RwLock::new(ComplexityRouter {
                simple_task: ModelSelector {
                    primary: "gpt-4o-mini".to_string(),
                    backup: Some("deepseek-chat".to_string()),
                    condition: None,
                },
                reasoning: ModelSelector {
                    primary: "gpt-4o".to_string(),
                    backup: Some("claude-3-5-sonnet".to_string()),
                    condition: None,
                },
                code_generation: ModelSelector {
                    primary: "gpt-4o".to_string(),
                    backup: Some("deepseek-coder".to_string()),
                    condition: None,
                },
                emotional_support: ModelSelector {
                    primary: "claude-3-5-sonnet".to_string(),
                    backup: Some("gpt-4o-mini".to_string()),
                    condition: None,
                },
                educational: ModelSelector {
                    primary: "gpt-4o-mini".to_string(),
                    backup: Some("claude-3-5-sonnet".to_string()),
                    condition: None,
                },
                fallback: ModelSelector {
                    primary: "gpt-4o-mini".to_string(),
                    backup: Some("deepseek-chat".to_string()),
                    condition: None,
                },
            })),
            local_models: Arc::new(RwLock::new(Vec::new())),
        }
    }

    /// 注册一个新的 provider (key 由网关管理)
    pub fn register_provider(
        &self,
        name: String,
        base_url: String,
        key_env: String,
        protocols: Vec<ProtocolType>,
    ) -> Result<(), String> {
        let mut providers = self.providers.write().map_err(|e| e.to_string())?;
        
        if providers.contains_key(&name) {
            return Err(format!("Provider {} already registered", name));
        }

        // 验证 provider 名称是否符合规范
        if !Self::is_valid_provider_name(&name) {
            return Err(format!("Invalid provider name: {}", name));
        }

        providers.insert(
            name.clone(),
            Provider {
                name: name.clone(),
                api_key: SecretHandle::new(key_env),
                base_url,
                supported_protocols: protocols,
                healthy: true,
            },
        );

        Ok(())
    }

    /// 检查 provider 名称是否有效 (小写字母、数字、连字符)
    fn is_valid_provider_name(name: &str) -> bool {
        name.chars().all(|c| c.is_lowercase() || c.is_ascii_digit() || c == '-')
            && !name.starts_with('-')
            && !name.ends_with('-')
            && name.len() >= 2
            && name.len() <= 64
    }

    /// 根据任务复杂度选择模型 (核心路由逻辑)
    pub fn route_by_complexity(&self, task: &TaskComplexity) -> Result<(String, String), String> {
        let router = self.complexity_router.read().map_err(|e| e.to_string())?;
        
        // 获取对应的路由策略
        let selector = match task.task_type {
            TaskType::SimpleQuestion => &router.simple_task,
            TaskType::Reasoning => &router.reasoning,
            TaskType::CodeGeneration => &router.code_generation,
            TaskType::Debugging => &router.fallback,
            TaskType::CreativeWriting => &router.fallback,
            TaskType::DataAnalysis => &router.fallback,
            TaskType::SystemDesign => &router.reasoning,
            TaskType::EmotionalSupport => &router.emotional_support,
            TaskType::Educational => &router.educational,
            TaskType::Research => &router.reasoning,
        };

        // 检查条件 (如果定义了的话)
        if let Some(_condition) = selector.condition.as_ref() {
            // TODO: 实现条件评估逻辑
            // 这里应该是一个可执行的表达式评估器
        }

        // 返回首选模型
        Ok((selector.primary.clone(), "primary".to_string()))
    }

    /// 获取所有已注册的 provider 名称
    pub fn list_providers(&self) -> Vec<String> {
        self.providers
            .read()
            .ok()
            .map(|p| p.keys().cloned().collect())
            .unwrap_or_default()
    }

    /// 获取某个 provider 的详细信息
    pub fn get_provider(&self, name: &str) -> Option<Provider> {
        self.providers
            .read()
            .ok()
            .and_then(|p| p.get(name).cloned())
    }

    /// 设置本地模型路径
    pub fn add_local_model(&self, profile: ModelProfile) -> Result<(), String> {
        let mut models = self.local_models.write().map_err(|e| e.to_string())?;
        models.push(profile);
        Ok(())
    }

    /// 获取所有可用的本地模型
    pub fn list_local_models(&self) -> Vec<ModelProfile> {
        self.local_models
            .read()
            .ok()
            .map(|m| m.clone())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_provider_names() {
        assert!(MagpieGateway::is_valid_provider_name("openai"));
        assert!(MagpieGateway::is_valid_provider_name("anthropic"));
        assert!(MagpieGateway::is_valid_provider_name("google-gemini"));
        
        assert!(!MagpieGateway::is_valid_provider_name("OpenAI")); // 大写
        assert!(!MagpieGateway::is_valid_provider_name("-invalid")); // 前导连字符
        assert!(!MagpieGateway::is_valid_provider_name("invalid-")); // 尾随连字符
        assert!(!MagpieGateway::is_valid_provider_name("a")); // 太短
        assert!(!MagpieGateway::is_valid_provider_name(&"x".repeat(65))); // 太长
    }

    #[test]
    fn test_register_provider() {
        let gateway = MagpieGateway::new(GatewayConfig {
            bind_addr: "127.0.0.1:3000".to_string(),
            auth_token: None,
            log_level: "info".to_string(),
            max_concurrent: 100,
        });

        std::env::set_var("NT_OPENAI_KEY", "sk-test123");
        
        let result = gateway.register_provider(
            "openai".to_string(),
            "https://api.openai.com/v1".to_string(),
            "NT_OPENAI_KEY".to_string(),
            vec![ProtocolType::OpenAIChat],
        );

        assert!(result.is_ok());
        assert_eq!(gateway.list_providers().len(), 1);
    }

    #[test]
    fn test_route_simple_task() {
        let gateway = MagpieGateway::new(GatewayConfig {
            bind_addr: "127.0.0.1:3000".to_string(),
            auth_token: None,
            log_level: "info".to_string(),
            max_concurrent: 100,
        });

        let task = TaskComplexity {
            task_type: TaskType::SimpleQuestion,
            context_tokens: 100,
            requires_tools: false,
            requires_deterministic: false,
            latency_budget_ms: 5000,
            cost_budget_usd: 0.01,
        };

        // 默认路由应该返回一个合理的轻量模型
        let (model, _reason) = gateway.route_by_complexity(&task).unwrap();
        assert!(!model.is_empty());
    }
}

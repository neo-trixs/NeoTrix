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

use serde::Deserialize;
use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, RwLock};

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
    SimpleQuestion,   // 简单问答 (<100 tokens, 事实性)
    Reasoning,        // 复杂推理 (>500 tokens, 多步骤)
    CodeGeneration,   // 代码生成 (需要沙箱验证)
    Debugging,        // 调试 (需要历史理解)
    CreativeWriting,  // 创意写作 (高自由度)
    DataAnalysis,     // 数据分析 (需要结构化输出)
    SystemDesign,     // 系统设计 (跨领域知识)
    EmotionalSupport, // 情感支持 (需要同理心)
    Educational,      // 教育辅导 (循序渐进)
    Research,         // 研究综述 (多源整合)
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
    /// 实时配额（magpie /v1/magpie/quotas）— 决定智能选模时的余额感知
    quota: Arc<RwLock<MagpieQuota>>,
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
    OpenAIChat,            // /v1/chat/completions
    OpenAIResponses,       // /v1/responses
    AnthropicMessages,     // /v1/messages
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

/// 单一窗口的配额窗口（magpie /v1/magpie/quotas 返回结构的一个最小投影）。
///
/// 只保留路由需要的事实：剩余量、重置时间、是否耗尽、上次服务时间。
/// 其余字段（used/display/amount/limit）按 R-P79（导出≠接入）原则不持有，
/// 因为路由不消费它们。
#[derive(Debug, Clone, Deserialize)]
pub struct MagpieQuotaWindow {
    pub name: String,
    #[serde(default)]
    pub remaining: f64,
    #[serde(default)]
    pub resets_at: Option<String>,
    #[serde(default)]
    pub last_served_at: Option<String>,
    #[serde(default)]
    pub runs_out: Option<f64>,
}

/// 单个 provider 的配额快照。
#[derive(Debug, Clone, Deserialize)]
pub struct MagpieQuotaProvider {
    pub provider: String,
    pub name: String,
    #[serde(default)]
    pub windows: Vec<MagpieQuotaWindow>,
}

/// 实时配额状态：镜像 magpie /v1/magpie/quotas 的 `data` 数组。
#[derive(Debug, Clone, Default)]
pub struct MagpieQuota {
    /// magpie 网关地址（默认本地 3425，可在构造后改）。
    pub base_url: String,
    /// provider -> 该 provider 是否仍有任意窗口有余额。
    available: Vec<MagpieQuotaProvider>,
    /// 最近一次成功拉取时间戳（用于 stale 判定）。
    last_ok_at: Option<std::time::SystemTime>,
}

impl MagpieQuota {
    pub fn new(base_url: String) -> Self {
        Self {
            base_url,
            available: Vec::new(),
            last_ok_at: None,
        }
    }

    /// 某个 provider 当前是否可用（任意配额窗口剩余 > 0）。
    ///
    /// 拉取失败或尚未拉取时返回 `true`（乐观：不让网络抖动饿死路由），
    /// 但 `refresh` 应优先在请求前调用以拿到真实余额。
    pub fn provider_has_budget(&self, provider: &str) -> bool {
        let Some(entry) = self.available.iter().find(|p| p.provider == provider) else {
            return true;
        };
        entry.windows.iter().any(|w| w.remaining > 0.0)
    }

    /// 从 magpie 实时端点拉取配额，更新内部快照。
    ///
    /// 网络/解析失败时保留旧快照（stale 仍可用），不 panic、不抛错。
    pub fn refresh(&mut self) {
        let url = format!("{}/v1/magpie/quotas", self.base_url.trim_end_matches('/'));
        let resp = match reqwest::blocking::Client::new()
            .get(&url)
            .timeout(std::time::Duration::from_secs(3))
            .send()
        {
            Ok(r) => r,
            Err(_) => return,
        };
        let parsed: serde_json::Value = match resp.json() {
            Ok(v) => v,
            Err(_) => return,
        };
        let Some(data) = parsed.get("data").and_then(|d| d.as_array()) else {
            return;
        };
        let mut providers = Vec::new();
        for item in data {
            if let Ok(p) = serde_json::from_value::<MagpieQuotaProvider>(item.clone()) {
                providers.push(p);
            }
        }
        if !providers.is_empty() {
            self.available = providers;
            self.last_ok_at = Some(std::time::SystemTime::now());
        }
    }
}

/// 脱敏句柄 (SecretHandle 复用 nt_provider.rs 逻辑)
#[derive(Clone, Debug)]
pub struct SecretHandle {
    secret_env: String,
}

impl SecretHandle {
    pub fn new(env_name: String) -> Self {
        Self {
            secret_env: env_name,
        }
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
            quota: Arc::new(RwLock::new(MagpieQuota::new(
                "http://127.0.0.1:3425".to_string(),
            ))),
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
        name.chars()
            .all(|c| c.is_lowercase() || c.is_ascii_digit() || c == '-')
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

        // 余额感知选模：先取实时配额（网络失败保留旧快照，乐观放行），
        // 首选 provider 没余额就降级到 backup，backup 也没余额就走兜底。
        {
            let mut quota = self.quota.write().map_err(|e| e.to_string())?;
            quota.refresh();
        }
        let quota = self.quota.read().map_err(|e| e.to_string())?;

        let primary_provider = Self::provider_of(&selector.primary);
        if quota.provider_has_budget(&primary_provider) {
            return Ok((selector.primary.clone(), "primary".to_string()));
        }
        if let Some(backup) = selector.backup.as_ref() {
            let backup_provider = Self::provider_of(backup);
            if quota.provider_has_budget(&backup_provider) {
                return Ok((backup.clone(), "backup:budget".to_string()));
            }
        }
        return Ok((
            router.fallback.primary.clone(),
            "fallback:budget".to_string(),
        ));
    }

    /// 从模型 id 推断其归属 provider（用于配额感知路由的预算判定）。
    ///
    /// 判据按模型名关键字前缀，命中即返回对应 provider 名；未命中回退 `unknown`。
    /// 这是路由层的轻量投影，不依赖厂商 SDK 配置（配置在网关 provider 注册处）。
    fn provider_of(model: &str) -> String {
        let m = model.to_ascii_lowercase();
        if m.contains("gpt") || m.contains("o1") || m.contains("o3") || m.contains("o4") {
            "openai".to_string()
        } else if m.contains("claude") {
            "anthropic".to_string()
        } else if m.contains("deepseek") {
            "deepseek".to_string()
        } else if m.contains("gemini") {
            "google".to_string()
        } else if m.contains("qwen") {
            "qwen".to_string()
        } else if m.contains("llama") {
            "meta".to_string()
        } else {
            "unknown".to_string()
        }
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

    /// 暴露实时配额快照（供 CLI / 调试查看余额感知状态）。
    pub fn quota_snapshot(&self) -> Vec<MagpieQuotaProvider> {
        self.quota
            .read()
            .ok()
            .map(|q| q.available.clone())
            .unwrap_or_default()
    }

    /// 设置 magpie 网关地址（默认 127.0.0.1:3425）。
    pub fn set_quota_base_url(&self, base_url: String) {
        if let Ok(mut q) = self.quota.write() {
            q.base_url = base_url;
        }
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

    #[test]
    fn test_provider_of_infers_provider_from_model_id() {
        assert_eq!(MagpieGateway::provider_of("gpt-4o-mini"), "openai");
        assert_eq!(MagpieGateway::provider_of("o3-mini"), "openai");
        assert_eq!(MagpieGateway::provider_of("claude-3-5-sonnet"), "anthropic");
        assert_eq!(MagpieGateway::provider_of("deepseek-chat"), "deepseek");
        assert_eq!(MagpieGateway::provider_of("gemini-2.5-pro"), "google");
        assert_eq!(MagpieGateway::provider_of("qwen-coder"), "qwen");
        assert_eq!(MagpieGateway::provider_of("llama-3.1"), "meta");
        assert_eq!(MagpieGateway::provider_of("some-unknown-model"), "unknown");
    }

    #[test]
    fn test_quota_budget_gating() {
        // 构造一个默认（空）配额：未拉取时乐观放行。
        let mut quota = MagpieQuota::new("http://127.0.0.1:1".to_string());
        assert!(quota.provider_has_budget("openai"));

        // 注入一个有余额的 provider 快照。
        quota.available = vec![MagpieQuotaProvider {
            provider: "openai".to_string(),
            name: "OpenAI".to_string(),
            windows: vec![MagpieQuotaWindow {
                name: "Chat requests".to_string(),
                remaining: 99.5,
                resets_at: Some("2026-11-01T00:00:00Z".to_string()),
                last_served_at: None,
                runs_out: None,
            }],
        }];
        assert!(quota.provider_has_budget("openai"));

        // 余额耗尽 -> 不可用。
        quota.available[0].windows[0].remaining = 0.0;
        assert!(!quota.provider_has_budget("openai"));
    }
}

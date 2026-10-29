use std::collections::HashMap;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// 数据信任分级
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DataTrust {
    Trusted,
    Contracted,
    Untrusted,
}

/// LLM 请求
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmRequest {
    pub model: String,
    pub messages: Vec<Message>,
    pub temperature: Option<f32>,
    pub max_tokens: u32,
    pub tools: Vec<Tool>,
    pub image_data: Option<String>,
    pub thinking_budget: Option<u32>,
    pub provider_params: HashMap<String, Value>,
    pub constraint_json: Option<Value>,
    pub structured_output: Option<StructuredOutputConfig>,
    pub cacheable_prefix_tokens: Option<usize>,
}

impl LlmRequest {
    /// Backward-compatible constructor: accepts model name and prompt string
    pub fn new(model: impl Into<String>, prompt: impl Into<String>) -> Self {
        Self {
            model: model.into(),
            messages: vec![Message::user(prompt)],
            temperature: None,
            max_tokens: 4096,
            tools: Vec::new(),
            image_data: None,
            thinking_budget: None,
            provider_params: HashMap::new(),
            constraint_json: None,
            structured_output: None,
            cacheable_prefix_tokens: None,
        }
    }

    /// Backward-compatible: get cleaned temperature (None if not set)
    pub fn temperature_clean(&self) -> Option<f32> {
        self.temperature
    }

    /// Backward-compatible: set max tokens
    pub fn with_max_tokens(mut self, max_tokens: u32) -> Self {
        self.max_tokens = max_tokens;
        self
    }

    /// Backward-compatible: set temperature
    pub fn with_temperature(mut self, temperature: Option<f32>) -> Self {
        self.temperature = temperature;
        self
    }

    /// Backward-compatible: set image data (upgrades raw base64 into a `data:` URI)
    pub fn with_image_b64(mut self, b64: String) -> Self {
        self.image_data = Some(if b64.starts_with("data:") {
            b64
        } else {
            format!("data:image/png;base64,{}", b64)
        });
        self
    }

    /// Builder: set structured output
    pub fn with_structured_output(mut self, config: StructuredOutputConfig) -> Self {
        self.structured_output = Some(config);
        self
    }
}

/// Provider-native structured output configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum StructuredOutputConfig {
    JsonObject,
    JsonSchema(Value),
}

/// LLM 响应
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LlmResponse {
    pub content: String,
    pub model: String,
    pub usage: Usage,
    pub finish_reason: FinishReason,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCallInfo>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reasoning: Option<String>,
}

/// Token 用量
///
/// 2026-09-27 新增 `cache_read/cache_write`：`anthropic.rs:92` 在打
/// `cache_control` 断点（P0-4 prefix caching），但此前 Usage 无任何 cache 字段 ——
/// **项目在享受 prompt 缓存却对命中/写入零计量**。按 `AIBrix` 结论，工具集身份是
/// 缓存身份的一部分；本仓 120 skill + 28 plugin，skill 集变更即击穿前缀缓存。
/// 两字段均为加性且 `#[serde(default)]`，旧数据照常解析。
///
/// **归一化口径（2026-10-19 补）**：上文「加性」指结构演进上不破坏旧数据解析；
/// token 算术上 `cache_read_tokens`/`cache_write_tokens` 是 `prompt_tokens` 的
/// **明细子集**（breakdown，非额外加项），且 `total_tokens = prompt_tokens +
/// completion_tokens`（两者均含缓存）。provider 解析层负责归一化：Anthropic 原生
/// `input_tokens` 不含缓存（官方 FAQ：`total = input_tokens + cache_read_input_tokens +
/// cache_creation_input_tokens`），由 `anthropic.rs::parse_usage` 合并后落本结构；
/// OpenAI/Gemini 原生即子集语义，直接透传。外部对照：LiteLLM `归一化（prompt_tokens`
/// 含命中+未命中）· langfuse#12306（cache 字段是 input 的明细而非加项）·
/// opencode 会话账本（total 含 cache.read）。消费方按 `total_tokens` / `prompt_tokens`
/// 记账即自动含缓存，不再漏计。
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
pub struct Usage {
    pub prompt_tokens: u32,
    pub completion_tokens: u32,
    pub total_tokens: u32,
    /// 命中 prompt cache 的输入 token（Anthropic `cache_read_input_tokens`）。
    #[serde(default)]
    pub cache_read_tokens: u32,
    /// 重新写入 cache 的输入 token（Anthropic `cache_creation_input_tokens`）。
    #[serde(default)]
    pub cache_write_tokens: u32,
    /// **provider 实报成本（USD）**，仅当端点自己在响应里给出成本时填充
    /// （今日 = `OpenRouter` `usage.cost`）。`None` ⇒ 未实报，**≠ 免费**：
    /// 0.0 才是免费/本地的显式信号（口径同出口账 `usage_reported`）。
    /// 出口账优先用实报值（`cost_source=provider_reported`），无则退回牌价估算。
    /// 加性 + `#[serde(default)]` + 缺省不序列化 ⇒ 旧数据/旧消费方零影响。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider_cost_usd: Option<f64>,
}

/// 完成原因
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FinishReason {
    Stop,
    Length,
    Tool,
    ContentFilter,
    Unknown,
}

/// 消息角色
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Role {
    System,
    User,
    Assistant,
    Tool,
}

/// 消息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Message {
    pub role: Role,
    pub content: String,
    pub tool_calls: Option<Vec<ToolCallInfo>>,
    pub tool_call_id: Option<String>,
}

impl Message {
    /// Backward-compatible constructor
    pub fn new(role: Role, content: impl Into<String>) -> Self {
        Self {
            role,
            content: content.into(),
            tool_calls: None,
            tool_call_id: None,
        }
    }

    /// System message shorthand
    pub fn system(content: impl Into<String>) -> Self {
        Self::new(Role::System, content)
    }

    /// User message shorthand
    pub fn user(content: impl Into<String>) -> Self {
        Self::new(Role::User, content)
    }

    /// Tool message shorthand
    pub fn tool(tool_call_id: impl Into<String>, content: impl Into<String>) -> Self {
        Self {
            role: Role::Tool,
            content: content.into(),
            tool_calls: None,
            tool_call_id: Some(tool_call_id.into()),
        }
    }

    /// Assistant message with tool calls
    pub fn assistant_with_calls(content: impl Into<String>, calls: Vec<ToolCallInfo>) -> Self {
        Self {
            role: Role::Assistant,
            content: content.into(),
            tool_calls: Some(calls),
            tool_call_id: None,
        }
    }
}

/// 工具定义
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tool {
    pub name: String,
    pub description: String,
    pub input_schema: Value,
}

/// 工具调用信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallInfo {
    pub id: String,
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub arguments: String,
    /// Backward-compatible: nested function info
    #[serde(default)]
    pub function: Option<ToolCallFunction>,
    /// Backward-compatible: call type identifier
    #[serde(default)]
    pub call_type: Option<String>,
}

/// Backward-compatible: `ToolCallFunction` (nested in `ToolCallInfo`)
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ToolCallFunction {
    pub name: String,
    pub arguments: String,
}

/// LLM 错误
#[derive(Debug, Clone)]
pub enum LlmError {
    Network(String),
    Authentication(String),
    RateLimit(String),
    InvalidRequest(String),
    Server(String),
    Unknown(String),
    UnsupportedOperation(String),
    ProviderNotFound(String),
}

impl std::fmt::Display for LlmError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            LlmError::Network(msg) => write!(f, "Network error: {}", msg),
            LlmError::Authentication(msg) => write!(f, "Authentication error: {}", msg),
            LlmError::RateLimit(msg) => write!(f, "Rate limited: {}", msg),
            LlmError::InvalidRequest(msg) => write!(f, "Invalid request: {}", msg),
            LlmError::Server(msg) => write!(f, "Server error: {}", msg),
            LlmError::Unknown(msg) => write!(f, "Unknown: {}", msg),
            LlmError::UnsupportedOperation(msg) => write!(f, "Unsupported: {}", msg),
            LlmError::ProviderNotFound(msg) => write!(f, "Provider not found: {}", msg),
        }
    }
}

impl std::error::Error for LlmError {}

impl LlmError {
    /// Whether this error is retryable (transient failures)
    pub fn is_retryable(&self) -> bool {
        matches!(
            self,
            Self::Network(_) | Self::RateLimit(_) | Self::Server(_)
        )
    }

    /// Whether this error should trigger provider fallback
    pub fn should_fallback(&self) -> bool {
        matches!(
            self,
            Self::Network(_) | Self::RateLimit(_) | Self::Server(_) | Self::Unknown(_)
        )
    }

    /// Whether this error indicates quota exhaustion
    pub fn is_quota_exhaustion(&self) -> bool {
        matches!(self, Self::RateLimit(_))
    }
}

/// Gateway 门面 trait — L3 通过此 trait 抽象访问 L1 `GatewayV2`，
/// 避免 L3 直接依赖 L1 具体实现。
#[cfg_attr(target_arch = "wasm32", async_trait::async_trait(?Send))]
#[cfg_attr(not(target_arch = "wasm32"), async_trait::async_trait)]
pub trait GatewayFacade: Send + Sync {
    /// 非流式补全
    async fn complete_with_selection(&self, request: &LlmRequest) -> Result<LlmResponse, LlmError>;
    /// 流式补全
    async fn stream_complete_with_selection(
        &self,
        request: &LlmRequest,
    ) -> Result<tokio::sync::mpsc::Receiver<Result<LlmResponse, LlmError>>, LlmError>;
}

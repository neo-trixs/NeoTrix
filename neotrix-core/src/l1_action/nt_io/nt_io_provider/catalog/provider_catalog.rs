//! Provider Catalog — 自我(主体) vs 代理(客体) vs 云(客体) 分类管理
//!
//! 设计原则:
//! - **Self (主体)**: 本地推理 (Ollama, LM Studio, llama.cpp) — 数据不出设备, 默认零成本
//! - **Proxy (代理)**: OpenAI 兼容中转站 (One API / New API / LiteLLM) — 由用户自定义, 无隐私泄露
//! - **Cloud (云)**: 主流第三方 API (OpenAI, Anthropic, Google, Groq 等) — 需 API key, 数据发送至第三方
//!
//! 所有 provider 的基本信息集中于此, 无需分散在各处硬编码。

/// Provider 分类: 自我主体 vs 外部客体
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum ProviderCategory {
    /// 本地推理 (Ollama, LM Studio, llama.cpp, vLLM local) — 数据不出设备
    Local,
    /// OpenAI 兼容代理 (One API, New API, LiteLLM, 自定义中转) — 用户自定义端点
    Proxy,
    /// 主流云端 API (OpenAI, Anthropic, Google, Groq 等) — 需 API key, 数据送第三方
    Cloud,
}

impl ProviderCategory {
    pub fn label(&self) -> &str {
        match self {
            ProviderCategory::Local => "本地推理 (主体)",
            ProviderCategory::Proxy => "自定义代理 (客体)",
            ProviderCategory::Cloud => "云端 API (客体)",
        }
    }

    /// 路由优先级: Local > Proxy > Cloud
    pub fn route_priority(&self) -> u8 {
        match self {
            ProviderCategory::Local => 0,
            ProviderCategory::Proxy => 1,
            ProviderCategory::Cloud => 2,
        }
    }
}

/// Communication security profile for sub-grid composition (子母阵通信安全画像)
/// 定义子网格的安全姿态，用于动态组合已有节点能力实现隐匿通信
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
pub enum CommunicationProfile {
    /// 标准 HTTPS，直连，数据对提供方可见
    Open,
    /// 经用户定义代理路由，元数据隐匿
    Proxied,
    /// 经 Tor SOCKS 代理路由，身份匿名
    Tor,
    /// 多跳混淆 + 随机化 UA + 指纹伪装，最大隐匿
    Anonymous,
}

impl CommunicationProfile {
    /// 返回是否满足或超过目标安全级别
    pub fn meets(&self, required: CommunicationProfile) -> bool {
        // 安全级别排序: Open < Proxied < Tor < Anonymous
        let self_level = match self {
            CommunicationProfile::Open => 0,
            CommunicationProfile::Proxied => 1,
            CommunicationProfile::Tor => 2,
            CommunicationProfile::Anonymous => 3,
        };
        let req_level = match required {
            CommunicationProfile::Open => 0,
            CommunicationProfile::Proxied => 1,
            CommunicationProfile::Tor => 2,
            CommunicationProfile::Anonymous => 3,
        };
        self_level >= req_level
    }
}

impl ProviderCategory {
    /// 基于分类推断的默认通信安全画像
    pub fn default_security_profile(&self) -> CommunicationProfile {
        match self {
            // Local 主体：数据不出设备，天然 Anonymous
            ProviderCategory::Local => CommunicationProfile::Anonymous,
            // Proxy 客体：用户自定义代理，天然 Proxied
            ProviderCategory::Proxy => CommunicationProfile::Proxied,
            // Cloud 客体：标准 HTTPS，可升级到 Proxied/Tor
            ProviderCategory::Cloud => CommunicationProfile::Open,
        }
    }
}

/// Provider 能力画像 — 描述该 provider 默认支持的能力集
///
/// 用于路由决策：按能力需求筛选 provider，无需逐个硬编码 if-else。
/// 采用 `&'static` 字段以兼容 `static PROVIDER_CATALOG`。
#[derive(Debug, Clone, Copy)]
pub struct ProviderCapabilities {
    /// 支持文本生成
    pub text: bool,
    /// 支持图像输入 (多模态视觉)
    pub vision: bool,
    /// 支持音频输入 (多模态)
    pub audio: bool,
    /// 支持函数调用 / 工具调用
    pub function_calling: bool,
    /// 支持流式输出 (SSE)
    pub streaming: bool,
    /// 最大上下文窗口 (tokens)
    pub context_window: u32,
    /// 每千 token 成本 (美元, 0.0 = 免费)
    pub cost_per_1k_tokens: f64,
}

impl ProviderCapabilities {
    pub const fn text_only(max_context: u32) -> Self {
        Self {
            text: true,
            vision: false,
            audio: false,
            function_calling: false,
            streaming: true,
            context_window: max_context,
            cost_per_1k_tokens: 0.0,
        }
    }

    pub const fn full(max_context: u32, cost: f64) -> Self {
        Self {
            text: true,
            vision: true,
            audio: false,
            function_calling: true,
            streaming: true,
            context_window: max_context,
            cost_per_1k_tokens: cost,
        }
    }

    pub const fn with_vision(max_context: u32, cost: f64) -> Self {
        Self {
            text: true,
            vision: true,
            audio: false,
            function_calling: true,
            streaming: true,
            context_window: max_context,
            cost_per_1k_tokens: cost,
        }
    }

    /// 检查 self 是否满足 required 能力集
    pub const fn satisfies(&self, required: &ProviderCapabilities) -> bool {
        if required.text && !self.text { return false; }
        if required.vision && !self.vision { return false; }
        if required.audio && !self.audio { return false; }
        if required.function_calling && !self.function_calling { return false; }
        if required.streaming && !self.streaming { return false; }
        if required.context_window > self.context_window { return false; }
        true
    }
}

/// Provider 基本信息
#[derive(Debug, Clone)]
pub struct ProviderInfo {
    /// 内部标识名 (如 "openai", "ollama")
    pub name: &'static str,
    /// 显示名称 (如 "OpenAI", "Anthropic Claude")
    pub display_name: &'static str,
    /// 分类
    pub category: ProviderCategory,
    /// 默认 Base URL
    pub base_url: &'static str,
    /// 默认模型 (fallback)
    pub default_model: &'static str,
    /// API key 环境变量 (None = keyless)
    pub api_key_env: Option<&'static str>,
    /// 是否免费 (keyless 或 free tier)
    /// ⛔ **未接线规格**（nt-unwired-spec）：本字段零读点 ——
    ///    功能已**声明**但读者未实现。⛔ **不要删**（删掉即销毁规格）。
    pub is_free: bool,
    /// 支持的模型列表
    pub models: &'static [&'static str],
    /// 通信安全画像：决定该 provider 可组合进哪些安全级别的子网格
    pub security_profile: CommunicationProfile,
    /// 模型能力画像
    pub capabilities: ProviderCapabilities,
}

/// 所有主流 Provider 目录
pub static PROVIDER_CATALOG: &[ProviderInfo] = &[
    // ── Local (主体): 本地推理 — 数据不出设备 ──
    ProviderInfo {
        name: "ollama",
        display_name: "Ollama (本地)",
        category: ProviderCategory::Local,
        base_url: "http://localhost:11434/v1",
        default_model: "llama3.2",
        api_key_env: None,
        is_free: true,
        models: &["llama3.2", "llama3.1", "qwen2.5", "mistral", "codellama", "phi-4", "deepseek-coder"],
        security_profile: CommunicationProfile::Anonymous,
        capabilities: ProviderCapabilities::text_only(128_000),
    },
    ProviderInfo {
        name: "lm-studio",
        display_name: "LM Studio (本地)",
        category: ProviderCategory::Local,
        base_url: "http://localhost:1234/v1",
        default_model: "local-model",
        api_key_env: None,
        is_free: true,
        models: &["local-model"],
        security_profile: CommunicationProfile::Anonymous,
        capabilities: ProviderCapabilities::text_only(32_000),
    },
    ProviderInfo {
        name: "llamacpp",
        display_name: "llama.cpp (本地)",
        category: ProviderCategory::Local,
        base_url: "http://localhost:8080/v1",
        default_model: "Agents-A1-4B-kimi-Preview-heretic-IQ4_NL",
        api_key_env: None,
        is_free: true,
        models: &["Agents-A1-4B-kimi-Preview-heretic-IQ4_NL", "qwen3.5-9b-fable", "local-model"],
        security_profile: CommunicationProfile::Anonymous,
        capabilities: ProviderCapabilities::text_only(32_000),
    },
    ProviderInfo {
        name: "vllm-local",
        display_name: "vLLM (本地)",
        category: ProviderCategory::Local,
        base_url: "http://localhost:8000/v1",
        default_model: "local-model",
        api_key_env: None,
        is_free: true,
        models: &["local-model"],
        security_profile: CommunicationProfile::Anonymous,
        capabilities: ProviderCapabilities::text_only(32_000),
    },
    ProviderInfo {
        name: "sglang-local",
        display_name: "SGLang (本地)",
        category: ProviderCategory::Local,
        base_url: "http://localhost:30000/v1",
        default_model: "local-model",
        api_key_env: None,
        is_free: true,
        models: &["local-model"],
        security_profile: CommunicationProfile::Anonymous,
        capabilities: ProviderCapabilities::text_only(32_000),
    },

    // ── Proxy (客体): 自定义 OpenAI 兼容代理 ──
    ProviderInfo {
        name: "custom-proxy",
        display_name: "自定义代理 (OpenAI兼容)",
        category: ProviderCategory::Proxy,
        base_url: "",
        default_model: "gpt-4o-mini",
        api_key_env: Some("NEOTRIX_PROXY_API_KEY"),
        is_free: false,
        models: &["gpt-4o-mini", "gpt-4o", "claude-sonnet-4", "custom"],
        security_profile: CommunicationProfile::Proxied,
        capabilities: ProviderCapabilities::full(128_000, 0.0),
    },

    // ── Cloud (客体): 主流云端 API ──
    ProviderInfo {
        name: "openai",
        display_name: "OpenAI",
        category: ProviderCategory::Cloud,
        base_url: "https://api.openai.com/v1",
        default_model: "gpt-4o-mini",
        api_key_env: Some("OPENAI_API_KEY"),
        is_free: false,
        models: &["gpt-4o", "gpt-4o-mini", "gpt-4-turbo", "gpt-3.5-turbo", "o1", "o1-mini", "o3-mini"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::full(128_000, 0.005),
    },
    ProviderInfo {
        name: "anthropic",
        display_name: "Anthropic Claude",
        category: ProviderCategory::Cloud,
        base_url: "https://api.anthropic.com/v1",
        default_model: "claude-sonnet-4",
        api_key_env: Some("ANTHROPIC_API_KEY"),
        is_free: false,
        models: &["claude-sonnet-4", "claude-haiku-3.5", "claude-3-opus", "claude-3.5-sonnet"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::with_vision(200_000, 0.003),
    },
    ProviderInfo {
        name: "xai",
        display_name: "xAI Grok",
        category: ProviderCategory::Cloud,
        base_url: "https://api.x.ai/v1",
        default_model: "grok-4",
        api_key_env: Some("XAI_API_KEY"),
        is_free: false,
        models: &["grok-4", "grok-4-fast", "grok-3", "grok-3-mini", "grok-2-vision"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::with_vision(128_000, 0.003),
    },
    ProviderInfo {
        name: "moonshot",
        display_name: "Moonshot Kimi",
        category: ProviderCategory::Cloud,
        base_url: "https://api.moonshot.cn/v1",
        default_model: "kimi-k2-0905-preview",
        api_key_env: Some("MOONSHOT_API_KEY"),
        is_free: false,
        models: &["kimi-k2-0905-preview", "kimi-k2-turbo-preview", "moonshot-v1-128k", "moonshot-v1-32k"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::with_vision(128_000, 0.001),
    },
    ProviderInfo {
        name: "qwen",
        display_name: "Alibaba Qwen",
        category: ProviderCategory::Cloud,
        base_url: "https://dashscope.aliyuncs.com/compatible-mode/v1",
        default_model: "qwen-max",
        api_key_env: Some("QWEN_API_KEY"),
        is_free: false,
        models: &["qwen-max", "qwen-plus", "qwen-turbo", "qwen3-coder-plus", "qwen2.5-coder-32b-instruct"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::with_vision(131_072, 0.002),
    },
    ProviderInfo {
        name: "doubao",
        display_name: "ByteDance Doubao",
        category: ProviderCategory::Cloud,
        base_url: "https://ark.cn-beijing.volces.com/api/v3",
        default_model: "doubao-seed-1.6",
        api_key_env: Some("DOUBAO_API_KEY"),
        is_free: false,
        models: &["doubao-seed-1.6", "doubao-1.5-pro", "doubao-pro-32k"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::with_vision(128_000, 0.001),
    },
    ProviderInfo {
        name: "minimax",
        display_name: "MiniMax",
        category: ProviderCategory::Cloud,
        base_url: "https://api.minimax.chat/v1",
        default_model: "MiniMax-M2",
        api_key_env: Some("MINIMAX_API_KEY"),
        is_free: false,
        models: &["MiniMax-M2", "abab6.5s-chat", "abab6-chat"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::with_vision(128_000, 0.002),
    },
    ProviderInfo {
        name: "perplexity",
        display_name: "Perplexity",
        category: ProviderCategory::Cloud,
        base_url: "https://api.perplexity.ai",
        default_model: "sonar-pro",
        api_key_env: Some("PERPLEXITY_API_KEY"),
        is_free: false,
        models: &["sonar-pro", "sonar-reasoning-pro", "sonar-deep-research"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::text_only(128_000),
    },
    ProviderInfo {
        name: "gemini",
        display_name: "Google Gemini",
        category: ProviderCategory::Cloud,
        base_url: "https://generativelanguage.googleapis.com/v1beta",
        default_model: "gemini-2.0-flash",
        api_key_env: Some("GOOGLE_API_KEY"),
        is_free: true,
        models: &["gemini-2.0-flash", "gemini-2.0-flash-lite", "gemini-2.0-pro", "gemini-1.5-pro"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::full(1_048_576, 0.0),
    },
    ProviderInfo {
        name: "groq",
        display_name: "Groq",
        category: ProviderCategory::Cloud,
        base_url: "https://api.groq.com/openai/v1",
        default_model: "llama-3.3-70b-versatile",
        api_key_env: Some("GROQ_API_KEY"),
        is_free: true,
        models: &["llama-3.3-70b-versatile", "llama-3.1-8b-instant", "mixtral-8x7b-32768"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::with_vision(128_000, 0.0),
    },
    ProviderInfo {
        name: "openrouter",
        display_name: "OpenRouter",
        category: ProviderCategory::Cloud,
        base_url: "https://openrouter.ai/api/v1",
        default_model: "auto",
        api_key_env: Some("OPENROUTER_API_KEY"),
        is_free: false,
        models: &["auto"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::full(128_000, 0.0),
    },
    ProviderInfo {
        name: "cerebras",
        display_name: "Cerebras",
        category: ProviderCategory::Cloud,
        base_url: "https://api.cerebras.ai/v1",
        default_model: "llama-3.3-70b",
        api_key_env: Some("CEREBRAS_API_KEY"),
        is_free: true,
        models: &["llama-3.3-70b", "llama-3.1-8b"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::text_only(128_000),
    },
    ProviderInfo {
        name: "sambanova",
        display_name: "SambaNova",
        category: ProviderCategory::Cloud,
        base_url: "https://api.sambanova.ai/v1",
        default_model: "Meta-Llama-3.1-70B-Instruct",
        api_key_env: Some("SAMBANOVA_API_KEY"),
        is_free: true,
        models: &["Meta-Llama-3.1-70B-Instruct", "Meta-Llama-3.1-8B-Instruct"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::text_only(128_000),
    },
    ProviderInfo {
        name: "bazaarlink",
        display_name: "BazaarLink",
        category: ProviderCategory::Cloud,
        base_url: "https://api.bazaarlink.ai/v1",
        default_model: "auto:free",
        api_key_env: Some("BAZAARLINK_API_KEY"),
        is_free: true,
        models: &["auto:free", "gpt-4o-mini", "claude-sonnet-4"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::full(128_000, 0.0),
    },
    ProviderInfo {
        name: "freetheai",
        display_name: "FreeTheAi",
        category: ProviderCategory::Cloud,
        base_url: "https://api.freetheai.com/v1",
        default_model: "auto",
        api_key_env: None,
        is_free: true,
        models: &["auto", "gpt-4o", "gpt-4o-mini", "claude-3.5-sonnet"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::full(128_000, 0.0),
    },
    ProviderInfo {
        name: "zerolimit",
        display_name: "ZeroLimitAI",
        category: ProviderCategory::Cloud,
        base_url: "https://api.zerolimit.ai/v1",
        default_model: "auto",
        api_key_env: Some("ZEROLIMIT_API_KEY"),
        is_free: true,
        models: &["auto"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::full(128_000, 0.0),
    },
    ProviderInfo {
        name: "pollinations",
        display_name: "Pollinations.ai",
        category: ProviderCategory::Cloud,
        base_url: "https://text.pollinations.ai/openai",
        default_model: "openai",
        api_key_env: None,
        is_free: true,
        models: &["openai", "mistral", "llama"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::text_only(128_000),
    },
    ProviderInfo {
        name: "deepseek",
        display_name: "DeepSeek",
        category: ProviderCategory::Cloud,
        base_url: "https://api.deepseek.com/v1",
        default_model: "deepseek-chat",
        api_key_env: Some("DEEPSEEK_API_KEY"),
        is_free: false,
        models: &["deepseek-chat", "deepseek-reasoner"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::with_vision(65_536, 0.001),
    },
    ProviderInfo {
        name: "together",
        display_name: "Together AI",
        category: ProviderCategory::Cloud,
        base_url: "https://api.together.xyz/v1",
        default_model: "meta-llama/Llama-3.3-70B-Instruct-Turbo",
        api_key_env: Some("TOGETHER_API_KEY"),
        is_free: false,
        models: &["meta-llama/Llama-3.3-70B-Instruct-Turbo"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::text_only(128_000),
    },
    ProviderInfo {
        name: "mistral",
        display_name: "Mistral AI",
        category: ProviderCategory::Cloud,
        base_url: "https://api.mistral.ai/v1",
        default_model: "mistral-large-latest",
        api_key_env: Some("MISTRAL_API_KEY"),
        is_free: false,
        models: &["mistral-large-latest", "mistral-small-latest", "codestral-latest"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::with_vision(128_000, 0.002),
    },

    // ── Free Cloud (客体): 免费/免费层云端 API ──
    ProviderInfo {
        name: "cloudflare",
        display_name: "Cloudflare Workers AI",
        category: ProviderCategory::Cloud,
        base_url: "https://api.cloudflare.com/client/v4/ai",
        default_model: "@cf/meta/llama-3.3-70b-instruct-fp8-fast",
        api_key_env: Some("CLOUDFLARE_API_TOKEN"),
        is_free: true,
        models: &["@cf/meta/llama-3.3-70b-instruct-fp8-fast", "@cf/meta/llama-3.1-8b-instruct", "@hf/deepseek-r1-distill-qwen-32b"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::text_only(128_000),
    },
    ProviderInfo {
        name: "nvidia",
        display_name: "NVIDIA NIM",
        category: ProviderCategory::Cloud,
        base_url: "https://integrate.api.nvidia.com/v1",
        default_model: "meta/llama-3.3-70b-instruct",
        api_key_env: Some("NVIDIA_API_KEY"),
        is_free: true,
        models: &["meta/llama-3.3-70b-instruct", "meta/llama-3.1-405b-instruct", "nvidia/llama-3.1-nemotron-70b-instruct", "deepseek-ai/deepseek-r1"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::text_only(128_000),
    },
    ProviderInfo {
        name: "github-models",
        display_name: "GitHub Models",
        category: ProviderCategory::Cloud,
        base_url: "https://models.inference.ai.azure.com/v1",
        default_model: "gpt-4o-mini",
        api_key_env: Some("GITHUB_TOKEN"),
        is_free: true,
        models: &["gpt-4o-mini", "gpt-4o", "gpt-4.1-mini", "meta-llama-3.3-70b-instruct", "mistral-large-2407", "Phi-4", "cohere-command-r+"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::full(128_000, 0.0),
    },
    ProviderInfo {
        name: "huggingface",
        display_name: "HuggingFace Inference",
        category: ProviderCategory::Cloud,
        base_url: "https://api-inference.huggingface.co/v1",
        default_model: "meta-llama/Llama-3.3-70B-Instruct",
        api_key_env: Some("HF_API_KEY"),
        is_free: true,
        models: &["meta-llama/Llama-3.3-70B-Instruct", "mistralai/Mistral-7B-Instruct-v0.3", "HuggingFaceH4/zephyr-7b-beta"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::text_only(128_000),
    },
    ProviderInfo {
        name: "cohere",
        display_name: "Cohere",
        category: ProviderCategory::Cloud,
        base_url: "https://api.cohere.ai/v1",
        default_model: "command-a",
        api_key_env: Some("COHERE_API_KEY"),
        is_free: false,
        models: &["command-a", "command-r", "command-r-plus"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::with_vision(128_000, 0.002),
    },
    ProviderInfo {
        name: "together-free",
        display_name: "Together AI (Free)",
        category: ProviderCategory::Cloud,
        base_url: "https://api.together.xyz/v1",
        default_model: "meta-llama/Llama-3.3-70B-Instruct-Turbo-Free",
        api_key_env: Some("TOGETHER_API_KEY"),
        is_free: true,
        models: &["meta-llama/Llama-3.3-70B-Instruct-Turbo-Free", "mistralai/Mixtral-8x7B-Instruct-v0.1-Free", "Qwen/Qwen2.5-72B-Instruct-Free"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::text_only(128_000),
    },
    ProviderInfo {
        name: "llm7",
        display_name: "LLM7 (Keyless)",
        category: ProviderCategory::Cloud,
        base_url: "https://api.llm7.io/v1",
        default_model: "codestral-latest",
        api_key_env: None,
        is_free: true,
        models: &["codestral-latest", "deepseek-v4-flash:0731", "claude-opus-5", "gpt-oss-20b", "glm-4-flash"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::full(128_000, 0.0),
    },
    ProviderInfo {
        name: "kilo",
        display_name: "KiloCode (Keyless, 端点已死 2026-08)",
        category: ProviderCategory::Cloud,
        base_url: "https://api.kilocode.ai/v1",
        default_model: "nemotron-70b",
        api_key_env: None,
        is_free: true,
        models: &["nemotron-70b", "stepfun-32k", "deepseek-v4-flash"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::text_only(32_768),
    },
    ProviderInfo {
        name: "siliconflow",
        display_name: "SiliconFlow",
        category: ProviderCategory::Cloud,
        base_url: "https://api.siliconflow.cn/v1",
        default_model: "deepseek-ai/DeepSeek-V3",
        api_key_env: Some("SILICONFLOW_API_KEY"),
        is_free: true,
        models: &["deepseek-ai/DeepSeek-V3", "Qwen/Qwen3-235B-A22B", "meta-llama/Llama-3.3-70B-Instruct"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::text_only(128_000),
    },
    ProviderInfo {
        name: "zai",
        display_name: "Z.AI (GLM)",
        category: ProviderCategory::Cloud,
        base_url: "https://open.bigmodel.cn/api/paas/v4",
        default_model: "glm-4-flash",
        api_key_env: Some("ZAI_API_KEY"),
        is_free: true,
        models: &["glm-4-flash", "glm-4", "glm-4v"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::with_vision(128_000, 0.0),
    },
    ProviderInfo {
        name: "opencode-zen",
        display_name: "OpenCode Zen",
        category: ProviderCategory::Cloud,
        base_url: "https://opencode.ai/zen/v1",
        // 2026-10-20 实测现役免费档（`opencode models` + 匿名 GET /zen/v1/models，HTTP 200）：
        //   beam-free / big-pickle / deepseek-v4.1-flash-free / glm-5.3-flash-free /
        //   jev-1.13-free / longcat-2.5-preview-free / mimo-v2.6-flash-free /
        //   minimax-m3.1-flash-free / nemotron-3.5-lightning-free / nemotron-3.5-super-vl-free
        // 旧默认 `deepseek-v4-flash-free` **已下架**（不在现役免费档内）⇒ 默认改取窗口最大的
        // minimax-m3.1-flash-free（1M ctx；DS V4.1 Flash Free 只有 200K，实测其上下文墙把
        // 本机会话压缩率顶到 2.37 次/100 调用，见 handoff-2026-10-minimax-vs-deepseek-2026-10-20.md）。
        default_model: "minimax-m3.1-flash-free",
        api_key_env: None,
        is_free: true,
        models: &[
            "minimax-m3.1-flash-free",
            "deepseek-v4.1-flash-free",
            "glm-5.3-flash-free",
            "mimo-v2.6-flash-free",
            "longcat-2.5-preview-free",
            "nemotron-3.5-lightning-free",
            "nemotron-3.5-super-vl-free",
            "jev-1.13-free",
            "beam-free",
            "big-pickle",
        ],
        security_profile: CommunicationProfile::Open,
        // 默认模型能力画像：minimax-m3.1-flash-free = 1M ctx + 图像/视频输入 + 工具调用。
        // 旧值 text_only(128_000) 窗口与模态**双错**（免费档普遍 200K–1M，且默认模型支持视觉）。
        capabilities: ProviderCapabilities::with_vision(1_000_000, 0.0),
    },
    ProviderInfo {
        name: "ovh",
        display_name: "OVH AI Endpoints",
        category: ProviderCategory::Cloud,
        base_url: "https://ai-endpoints.ovh.net/v1",
        default_model: "Qwen3.5-397B-A22B",
        api_key_env: None,
        is_free: true,
        models: &["Qwen3.5-397B-A22B", "meta-llama/Llama-3.3-70B-Instruct", "gpt-oss-120b"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::text_only(128_000),
    },
    ProviderInfo {
        name: "deepseek-free",
        display_name: "DeepSeek (Free Tier)",
        category: ProviderCategory::Cloud,
        base_url: "https://api.deepseek.com/v1",
        default_model: "deepseek-chat",
        api_key_env: Some("DEEPSEEK_API_KEY"),
        is_free: true,
        models: &["deepseek-chat", "deepseek-reasoner"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::with_vision(65_536, 0.0),
    },
    ProviderInfo {
        name: "modelscope",
        display_name: "ModelScope",
        category: ProviderCategory::Cloud,
        base_url: "https://api.modelscope.cn/v1",
        default_model: "Qwen/Qwen3-235B-A22B",
        api_key_env: None,
        is_free: true,
        models: &["Qwen/Qwen3-235B-A22B", "iic/LLM"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::text_only(128_000),
    },
    ProviderInfo {
        name: "aihub",
        display_name: "Aihub (aihub.humorously.cn)",
        category: ProviderCategory::Cloud,
        base_url: "https://aihub.humorously.cn/v1",
        default_model: "glm-5.2",
        api_key_env: Some("NEOTRIX_AIHUB_API_KEY"),
        is_free: false,
        models: &["glm-5.2", "Qwen/Qwen3.6-35B-A3B-FP8"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::with_vision(128_000, 0.001),
    },
    ProviderInfo {
        name: "empero",
        display_name: "Empero (free.empero.org)",
        category: ProviderCategory::Cloud,
        base_url: "https://free.empero.org/v1",
        default_model: "glm-5.3-flash",
        api_key_env: None,
        is_free: true,
        models: &["glm-5.3-flash", "qwen3.8-flash"],
        security_profile: CommunicationProfile::Open,
        capabilities: ProviderCapabilities::text_only(128_000),
    },
];

/// 按名称查找 ProviderInfo
pub fn lookup_provider(name: &str) -> Option<&'static ProviderInfo> {
    PROVIDER_CATALOG.iter().find(|p| p.name == name)
}

/// 查找支持特定能力需求的 providers (按能力过滤)
pub fn find_by_capabilities(required: &ProviderCapabilities) -> Vec<&'static ProviderInfo> {
    PROVIDER_CATALOG.iter()
        .filter(|p| p.capabilities.satisfies(required))
        .collect()
}

/// 查找支持特定能力需求的 providers，同时按分类过滤
pub fn find_by_capabilities_in_category(
    required: &ProviderCapabilities,
    category: ProviderCategory,
) -> Vec<&'static ProviderInfo> {
    PROVIDER_CATALOG.iter()
        .filter(|p| p.category == category && p.capabilities.satisfies(required))
        .collect()
}

/// 按分类列出 providers
pub fn providers_by_category(category: ProviderCategory) -> Vec<&'static ProviderInfo> {
    PROVIDER_CATALOG.iter().filter(|p| p.category == category).collect()
}

/// 列出所有有可用 API key 的 provider
pub fn providers_with_key() -> Vec<&'static ProviderInfo> {
    PROVIDER_CATALOG.iter().filter(|p| {
        p.api_key_env.is_some_and(|env| {
            std::env::var(env).is_ok_and(|k| !k.is_empty())
        })
    }).collect()
}

/// 列出所有 keyless provider (本地端点 + 免费 API)
pub fn keyless_providers() -> Vec<&'static ProviderInfo> {
    PROVIDER_CATALOG.iter().filter(|p| p.api_key_env.is_none()).collect()
}

/// 获取模型能力分数 (0.0-1.0)，越新/越强的模型分数越高
/// 基于 provider catalog 中 models 数组的顺序：第一个为最新/最强 (1.0)，递减
pub fn model_capability_score(provider_name: &str, model_id: &str) -> f64 {
    if let Some(info) = lookup_provider(provider_name) {
        if let Some(idx) = info.models.iter().position(|m| *m == model_id) {
            // 线性递减: 第一个 1.0, 最后一个 0.1
            let n = info.models.len() as f64;
            return 1.0 - (idx as f64 / n) * 0.9;
        }
        // 未知模型但已知 provider: 给默认中等分
        return 0.5;
    }
    // 未知 provider: 保守估计
    0.3
}

/// 查询 provider 的成本信息 (每千 token 美元)
pub fn lookup_provider_cost(provider_name: &str) -> Option<f64> {
    PROVIDER_CATALOG.iter()
        .find(|p| p.name == provider_name)
        .map(|p| p.capabilities.cost_per_1k_tokens)
}

/// 查询 model 的成本信息 (每千 token 美元)
pub fn lookup_model_cost(provider_name: &str, model_name: &str) -> Option<f64> {
    PROVIDER_CATALOG.iter()
        .find(|p| p.name == provider_name && p.models.contains(&model_name))
        .map(|p| p.capabilities.cost_per_1k_tokens)
}

/// 从注册名 (如 "aihub/glm-5.2" 或 "llm7") 提取 provider 名和模型名
pub fn parse_provider_model(registered_name: &str) -> (String, String) {
    if let Some((prov, model)) = registered_name.split_once('/') {
        (prov.to_string(), model.to_string())
    } else {
        // 裸 provider 名: 尝试用 default_model
        let model = lookup_provider(registered_name)
            .map(|p| p.default_model.to_string())
            .unwrap_or_else(|| registered_name.to_string());
        (registered_name.to_string(), model)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_catalog_has_all_categories() {
        assert!(!providers_by_category(ProviderCategory::Local).is_empty());
        assert!(!providers_by_category(ProviderCategory::Cloud).is_empty());
        // Proxy may be empty if not configured — that's fine
    }

    #[test]
    fn test_lookup_existing() {
        let p = lookup_provider("openai").expect("openai should be in catalog");
        assert_eq!(p.category, ProviderCategory::Cloud);
        assert!(p.models.contains(&"gpt-4o"));
    }

    #[test]
    fn test_lookup_missing() {
        assert!(lookup_provider("nonexistent").is_none());
    }

    #[test]
    fn test_route_priority_order() {
        assert!(ProviderCategory::Local.route_priority() < ProviderCategory::Proxy.route_priority());
        assert!(ProviderCategory::Proxy.route_priority() < ProviderCategory::Cloud.route_priority());
    }

    #[test]
    fn test_all_providers_have_unique_names() {
        let mut names = std::collections::HashSet::new();
        for p in PROVIDER_CATALOG {
            assert!(names.insert(p.name), "duplicate provider name: {}", p.name);
        }
    }

    #[test]
    fn test_keyless_providers_include_local() {
        let kl = keyless_providers();
        assert!(kl.iter().any(|p| p.name == "ollama"));
        assert!(kl.iter().any(|p| p.name == "pollinations"));
    }

    #[test]
    fn test_capabilities_satisfies() {
        let full = ProviderCapabilities::full(128_000, 0.005);
        let text_only = ProviderCapabilities::text_only(32_000);

        // full satisfies text-only requirement
        assert!(full.satisfies(&text_only));
        // text-only does NOT satisfy vision requirement
        let vision_req = ProviderCapabilities {
            text: true,
            vision: true,
            audio: false,
            function_calling: false,
            streaming: false,
            context_window: 0,
            cost_per_1k_tokens: 0.0,
        };
        assert!(!text_only.satisfies(&vision_req));
        // full satisfies vision requirement
        assert!(full.satisfies(&vision_req));
    }

    #[test]
    fn test_find_by_capabilities() {
        // Find providers that support vision
        let vision_req = ProviderCapabilities {
            text: true,
            vision: true,
            audio: false,
            function_calling: false,
            streaming: false,
            context_window: 0,
            cost_per_1k_tokens: 0.0,
        };
        let vision_providers = find_by_capabilities(&vision_req);
        assert!(vision_providers.iter().any(|p| p.name == "openai"));
        assert!(vision_providers.iter().any(|p| p.name == "gemini"));
        assert!(vision_providers.iter().any(|p| p.name == "anthropic"));
        // Local providers should NOT support vision
        assert!(!vision_providers.iter().any(|p| p.name == "ollama"));
    }

    #[test]
    fn test_find_by_capabilities_in_category() {
        let vision_req = ProviderCapabilities {
            text: true,
            vision: true,
            audio: false,
            function_calling: false,
            streaming: false,
            context_window: 0,
            cost_per_1k_tokens: 0.0,
        };
        let local_vision = find_by_capabilities_in_category(&vision_req, ProviderCategory::Local);
        assert!(local_vision.is_empty());
        let cloud_vision = find_by_capabilities_in_category(&vision_req, ProviderCategory::Cloud);
        assert!(!cloud_vision.is_empty());
    }

    #[test]
    fn test_all_providers_have_capabilities() {
        for p in PROVIDER_CATALOG {
            // Every provider must have text capability
            assert!(p.capabilities.text, "provider {} missing text capability", p.name);
            // Every provider must have streaming
            assert!(p.capabilities.streaming, "provider {} missing streaming capability", p.name);
        }
    }

    /// opencode-zen 目录漂移棘轮（2026-10-20 实测现役免费档）。
    ///
    /// 旧默认 `deepseek-v4-flash-free` 已下架 ⇒ 静默指向一个不存在的模型 = 运行时才发现的错。
    /// 本测试把「默认模型必须属于现役免费档」钉住；免费档变动时先改本测试再改目录。
    #[test]
    fn test_opencode_zen_default_model_is_current_free_model() {
        let zen = PROVIDER_CATALOG
            .iter()
            .find(|p| p.name == "opencode-zen")
            .expect("opencode-zen 必须存在于 PROVIDER_CATALOG");
        // 2026-10-20 实测 `opencode models` + 匿名 GET /zen/v1/models 的免费档集合
        const CURRENT_FREE: &[&str] = &[
            "beam-free",
            "big-pickle",
            "deepseek-v4.1-flash-free",
            "glm-5.3-flash-free",
            "jev-1.13-free",
            "longcat-2.5-preview-free",
            "mimo-v2.6-flash-free",
            "minimax-m3.1-flash-free",
            "nemotron-3.5-lightning-free",
            "nemotron-3.5-super-vl-free",
        ];
        assert!(
            CURRENT_FREE.contains(&zen.default_model),
            "opencode-zen 默认模型 `{}` 不在 2026-10-20 实测的现役免费档内（可能已下架）",
            zen.default_model
        );
        // 目录里的模型清单不得含已下架的旧免费档
        assert!(
            !zen.models.contains(&"deepseek-v4-flash-free"),
            "deepseek-v4-flash-free 已下架，不得留在 opencode-zen 模型清单里"
        );
        assert!(
            !zen.models.contains(&"mimo-v2.5-free"),
            "mimo-v2.5-free 已下架（见 ntcode.rs 2026-10-08 记录），不得留在清单里"
        );
        // 默认模型能力画像必须与实测一致：1M 窗口 + 视觉
        assert!(
            zen.capabilities.context_window >= 1_000_000,
            "opencode-zen 默认模型窗口应为 1M，实测旧值 128K 会把长上下文任务误判为不满足"
        );
        assert!(zen.capabilities.vision, "默认模型 minimax-m3.1-flash-free 支持图像/视频输入");
    }
}

// ============================================================================
// 认证账本（NTS-F11 skills-lock 吸收，R7'）：endpoint  catalog 已有（base_url），
// 本节补 version + eval + expiry。42 条种子行不动（改结构体 = 42 点位爆破 +
// 他窗高频改此表）：sidecar 按 name join；未收录 = "unrecorded"（F11 原话），
// 与 expired/uncertified 三态区分。数据填充是数据任务（逐 provider 考证），
// 此处只落机制 + fixture 单测，不编造 43 行。
// ============================================================================

/// 认证状态（F11 三态：已认证 / 未评估 / 已过期由 `certified_until` + 今天算出）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CertStatus {
    /// 已认证至该日期（含当日有效），`YYYY-MM-DD`。
    CertifiedUntil(&'static str),
    /// 未评估（有条目但尚无结论）。
    Unevaluated,
}

/// 单 provider 认证行（sidecar，`name` 与 `PROVIDER_CATALOG` join）。
#[derive(Debug, Clone, Copy)]
pub struct ProviderCertification {
    /// 对应 `ProviderInfo.name`。
    pub name: &'static str,
    /// API 版本标识（如 "v1"；取自默认 base_url 路径，逐条可考）。
    pub api_version: &'static str,
    /// 评估快照（一句话结论；空 = 未评估）。
    pub eval_note: &'static str,
    /// 认证状态。
    pub status: CertStatus,
}

/// 认证表（种子；逐 provider 考证后追加，禁止批量猜）。
/// 首批 3 条：版本号均可从同文件 `base_url` 逐字核对（见注）。
pub static PROVIDER_CERTIFICATIONS: &[ProviderCertification] = &[
    ProviderCertification {
        name: "ollama",
        api_version: "v1", // base_url ".../v1" 同文件可验
        eval_note: "",
        status: CertStatus::Unevaluated,
    },
];

/// 查认证行；无行 = "unrecorded"（F11：未登记即红线，与过期区分）。
pub fn certification_for(name: &str) -> Option<&'static ProviderCertification> {
    PROVIDER_CERTIFICATIONS.iter().find(|c| c.name == name)
}

/// ISO 日期比较（`YYYY-MM-DD` 字典序 = 时间序，无 chrono 依赖）。
fn date_le(a: &str, b: &str) -> bool {
    a <= b
}

/// 已过期认证名（`today` 传 `YYYY-MM-DD`；调用方给今天，测试给固定值）。
pub fn expired_certifications(today_ymd: &str) -> Vec<&'static str> {
    expired_in_table(PROVIDER_CERTIFICATIONS, today_ymd)
}

/// 表参数化过期检查（生产表与 fixture 共用同一实现；单测测此函数）。
pub fn expired_in_table(
    table: &'static [ProviderCertification],
    today_ymd: &str,
) -> Vec<&'static str> {
    table
        .iter()
        .filter(|c| match c.status {
            CertStatus::CertifiedUntil(until) => !date_le(today_ymd, until),
            CertStatus::Unevaluated => false,
        })
        .map(|c| c.name)
        .collect()
}

/// 在目录中但无认证行 = 未登记（F11 红线类）。
pub fn uncertified_providers() -> Vec<&'static str> {
    PROVIDER_CATALOG
        .iter()
        .filter(|p| certification_for(p.name).is_none())
        .map(|p| p.name)
        .collect()
}

#[cfg(test)]
mod cert_tests {
    use super::*;

    const FIXT_CERTS: &[ProviderCertification] = &[
        ProviderCertification {
            name: "fix-a",
            api_version: "v1",
            eval_note: "smoke passed",
            status: CertStatus::CertifiedUntil("2027-01-01"),
        },
        ProviderCertification {
            name: "fix-b",
            api_version: "v2",
            eval_note: "",
            status: CertStatus::Unevaluated,
        },
        ProviderCertification {
            name: "fix-c",
            api_version: "v1",
            eval_note: "latency regression",
            status: CertStatus::CertifiedUntil("2020-01-01"),
        },
    ];

    #[test]
    fn test_expired_detection_with_fixed_today() {
        // 2030 年：2027 到期的 fix-a 也过期；2026 年：仅 2020 的 fix-c 过期。
        // unevaluated 永不进过期表。测生产实现 `expired_in_table` 本体（非副本）。
        let out = expired_in_table(FIXT_CERTS, "2030-06-01");
        assert_eq!(out, vec!["fix-a", "fix-c"]);
        let out = expired_in_table(FIXT_CERTS, "2026-06-01");
        assert_eq!(out, vec!["fix-c"]);
    }

    #[test]
    fn test_certification_for_seed_and_missing() {
        let ollama = certification_for("ollama").expect("seeded");
        assert_eq!(ollama.api_version, "v1");
        assert!(certification_for("no-such-provider-xyz").is_none());
    }

    #[test]
    fn test_uncertified_lists_unrecorded() {
        // 目录 42 条远多于认证表：未登记可枚举（F11 的另一红线类）。
        let u = uncertified_providers();
        assert!(!u.is_empty());
        assert!(!u.contains(&"ollama"));
    }
}

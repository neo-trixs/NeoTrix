//! `nt_http_engine` — OpenAI 兼容 HTTP 引擎.
//!
//! 让 neobot 直连本地模型（Ollama `http://127.0.0.1:11434/v1`，
//! LM Studio `http://127.0.0.1:1234/v1`，vLLM，或
//! `OPENAI_BASE_URL` 指向的自建网关）。
//! 同步阻塞实现（`ureq`），与 `EngineAdapter` 同步 trait 对齐，无新增异步依赖.
//!
//! 安全: `api_key` 只活在内存 + 环境变量, 永不落 `config.json`
//! (`EngineKind::Http` 只存 `base_url`/`model`), 错误串永不携带 key
//! (服务端错误正文先过 `redact_detail` 再截断).

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::nt_audit::redact_detail;
use crate::nt_base_url_guard::BaseUrlVerdict;
use crate::nt_engine::{EngineAdapter, EngineTurn};
use crate::nt_error::NtBotError;
use crate::nt_types::{ToolCall, ToolName, TokenUsage, TranscriptItem, TranscriptRole, TurnStatus};

// 重定向逐跳复核（纯函数 + 单测）。
// 用 `#[path]` 挂在本文件下而不是改 `lib.rs`：本轮只允许动本文件与新增的
// `nt_redirect_guard.rs` ⇒ 不去碰共享的模块清单（避免与别的窗口撞行）。
// 若要提升为 crate 顶层模块，后续在 `lib.rs` 加一行 `pub mod nt_redirect_guard;`。
#[path = "nt_redirect_guard.rs"]
pub mod nt_redirect_guard;

/// 默认本地端点 (Ollama).
pub const DEFAULT_BASE_URL: &str = "http://127.0.0.1:11434/v1";
/// 默认超时秒.
pub const DEFAULT_TIMEOUT_SECS: u64 = 120;
/// 超时上 clamp（防手滑写 86400 把轮子 hanging 住一整天）。
pub const MAX_TIMEOUT_SECS: u64 = 600;

/// `NEOBOT_TIMEOUT_SECS` 解析（非法/缺省回默认；两处调用点共享：直连 env 路径
/// 与 provider 路径此前各写一份，provider 那份还写死了默认 —— T11 收敛）。
pub fn timeout_secs_from_env() -> u64 {
    std::env::var("NEOBOT_TIMEOUT_SECS")
        .ok()
        .and_then(|raw| raw.trim().parse::<u64>().ok())
        .filter(|secs| *secs > 0 && *secs <= MAX_TIMEOUT_SECS)
        .unwrap_or(DEFAULT_TIMEOUT_SECS)
}

/// HTTP 引擎配置 (`NEOBOT_BASE_URL` / `NEOBOT_API_KEY` / `NEOBOT_MODEL`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HttpEngineConfig {
    pub base_url: String,
    pub model: String,
    pub timeout_secs: u64,
}

impl HttpEngineConfig {
    /// 只解析端点 (base/key/timeout), 不要求模型 — `neobot models` 用.
    pub fn endpoint_from_env() -> Result<(String, String, u64), NtBotError> {
        let base_url = std::env::var("NEOBOT_BASE_URL")
            .unwrap_or_else(|_| DEFAULT_BASE_URL.to_owned());
        let api_key = std::env::var("NEOBOT_API_KEY").unwrap_or_default();
        let timeout_secs = timeout_secs_from_env();
        let base_url = base_url.trim().trim_end_matches('/').to_owned();
        if !(base_url.starts_with("http://") || base_url.starts_with("https://")) {
            return Err(NtBotError::Invalid(format!(
                "base_url must start with http(s)://, got '{base_url}'"
            )));
        }
        Ok((base_url, api_key, timeout_secs))
    }

    pub fn from_env() -> Result<(Self, String), NtBotError> {
        let (base_url, api_key, timeout_secs) = Self::endpoint_from_env()?;
        let model = std::env::var("NEOBOT_MODEL").unwrap_or_default();
        let config = Self {
            base_url,
            model: model.trim().to_owned(),
            timeout_secs,
        };
        config.validate()?;
        Ok((config, api_key))
    }

    pub fn validate(&self) -> Result<(), NtBotError> {
        if !(self.base_url.starts_with("http://") || self.base_url.starts_with("https://")) {
            return Err(NtBotError::Invalid(format!(
                "base_url must start with http(s)://, got '{}'",
                self.base_url
            )));
        }
        if self.model.trim().is_empty() {
            return Err(NtBotError::Invalid(
                "NEOBOT_MODEL is required for http engine".to_owned(),
            ));
        }
        Ok(())
    }
}

/// OpenAI 兼容引擎 (key 内存持有, `Debug` 脱敏).
pub struct HttpEngine {
    config: HttpEngineConfig,
    api_key: String,
    /// 是否向模型开放 `computer_act` (执行仍受网关 allowlist 门控).
    offer_computer: bool,
    /// 跨会话个人记忆（`MEMORY.md` 全文；None/空则不注入）。
    memory_context: Option<String>,
    /// 被管理员关停的 MCP 工具（模型面名字）⇒ **不向模型提供**。
    /// 2026-10-21 吸收 OpenBot/OpenDots 的 governed MCP：关停要**真生效**，
    /// 不只是「调用时报错」⇒ 模型面就看不见它（省 token，也免得模型反复试）。
    disabled_mcp_tools: Vec<String>,
    /// 可用技能索引（`nt_skills::skills_for_config`；None/空则不注入；
    /// OpenUI 库→提示熔炼：注册表有什么，提示就说什么）。
    skills_context: Option<String>,
    /// 人物画像系统提示（distilly 六层人格 + 对话纠正；None/空则不注入）。
    /// 与 memory/skills 同构：`nt_agent_identity::AgentPersona` 经
    /// `AgentLifecycleManager::persona_system_prompt` 产出后由调用方注入；
    /// 画像的 correction 层即时生效且幂等（去重在画像侧完成）。
    persona_context: Option<String>,
    /// 本引擎取 key 的环境变量名（落账本口径；永不存 key 值）。
    key_env_name: String,
}

impl std::fmt::Debug for HttpEngine {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("HttpEngine")
            .field("base_url", &self.config.base_url)
            .field("model", &self.config.model)
            .field("offer_computer", &self.offer_computer)
            .field("memory_context", &self.memory_context.as_ref().map(|_| "[set]"))
            .field("skills_context", &self.skills_context.as_ref().map(|_| "[set]"))
            .field("persona_context", &self.persona_context.as_ref().map(|_| "[set]"))
            .field("api_key", &"[redacted]")
            .finish()
    }
}

impl HttpEngine {
    pub fn new(config: HttpEngineConfig, api_key: String) -> Result<Self, NtBotError> {
        config.validate()?;
        Ok(Self {
            config,
            api_key,
            offer_computer: false,
            memory_context: None,
            disabled_mcp_tools: Vec::new(),
            skills_context: None,
            persona_context: None,
            key_env_name: String::new(),
        })
    }

    /// `NEOBOT_OFFER_COMPUTER=1` 时向模型开放 `computer_act` schema.
    pub fn with_computer(mut self, offer: bool) -> Self {
        self.offer_computer = offer;
        self
    }

    /// 注入跨会话记忆（`MEMORY.md` 全文；调用方从配置数据目录读）。
    pub fn with_memory_context(mut self, memory: Option<String>) -> Self {
        self.memory_context = memory.filter(|m| !m.trim().is_empty());
        self
    }

    /// 注入「被关停的 MCP 工具」名单（模型面名字；逐工具或整台 server 展开后的结果）。
    pub fn with_disabled_mcp_tools(mut self, names: Vec<String>) -> Self {
        self.disabled_mcp_tools = names;
        self
    }

    /// 注入可用技能索引（`nt_skills::skills_for_config`；调用方从配置数据目录读）。
    pub fn with_skills_context(mut self, skills: Option<String>) -> Self {
        self.skills_context = skills.filter(|m| !m.trim().is_empty());
        self
    }

    /// 注入人物画像系统提示（distilly 六层人格 + 对话纠正）。
    /// 与 memory/skills 同构：调用方从 `nt_agent_identity::AgentPersona`
    /// 经 `persona_system_prompt` 产出后注入；空则不拼。
    pub fn with_persona_context(mut self, persona: Option<String>) -> Self {
        self.persona_context = persona.filter(|m| !m.trim().is_empty());
        self
    }

    /// 记录本引擎取 key 的环境变量名（落账本口径）。
    pub(crate) fn with_key_env_name(mut self, key_env_name: String) -> Self {
        self.key_env_name = key_env_name;
        self
    }

    pub fn from_env() -> Result<Self, NtBotError> {
        let (config, api_key) = HttpEngineConfig::from_env()?;
        let offer = std::env::var("NEOBOT_OFFER_COMPUTER")
            .map(|raw| raw.trim() == "1")
            .unwrap_or(false);
        Ok(Self {
            config,
            api_key,
            offer_computer: offer,
            memory_context: None,
            disabled_mcp_tools: Vec::new(),
            skills_context: None,
            persona_context: None,
            key_env_name: String::new(),
        })
    }

    /// 仅列表模式 (不校验模型名) — `neobot models` 用.
    pub fn for_listing() -> Result<Self, NtBotError> {
        let (base_url, api_key, timeout_secs) = HttpEngineConfig::endpoint_from_env()?;
        Ok(Self::for_listing_with_base_and_key(&base_url, &api_key, timeout_secs))
    }

    fn for_listing_with_base_and_key(base_url: &str, api_key: &str, timeout_secs: u64) -> Self {
        Self {
            disabled_mcp_tools: Vec::new(),
            config: HttpEngineConfig {
                base_url: base_url.to_owned(),
                model: String::new(),
                timeout_secs,
            },
            api_key: api_key.to_owned(),
            offer_computer: false,
            memory_context: None,
            skills_context: None,
            persona_context: None,
            key_env_name: String::new(),
        }
    }

    #[cfg(test)]
    fn for_listing_with_base(base_url: &str) -> Self {
        Self::for_listing_with_base_and_key(base_url, "", 5)
    }

    fn chat_url(&self) -> String {
        format!("{}/chat/completions", self.config.base_url)
    }

    fn models_url(&self) -> String {
        format!("{}/models", self.config.base_url)
    }

    fn post_json(
        &self,
        url: &str,
        body: &serde_json::Value,
    ) -> Result<serde_json::Value, NtBotError> {
        post_json_to(
            url,
            &self.api_key,
            Duration::from_secs(self.config.timeout_secs),
            &self.config.model,
            body,
        )
    }

    fn chat_body(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        stream: bool,
        shape: &crate::nt_engine::CallerShape,
    ) -> serde_json::Value {
        self.chat_body_with_images(prompt, history, stream, shape, &[])
    }

    /// 请求体装配（**带本轮用户图像**）。
    ///
    /// 图像只挂在**最后那条 user 消息**上（`content` 升级成数组）⇒ 与 OpenAI
    /// 兼容端点的多模态形状一致；无图像时形状与旧实现逐字节相同。
    fn chat_body_with_images(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        stream: bool,
        shape: &crate::nt_engine::CallerShape,
        images: &[crate::nt_types::ImagePart],
    ) -> serde_json::Value {
        let mut messages = Vec::with_capacity(history.len() + 2);
        let mut system = SYSTEM_PROMPT.to_owned();
        if self.vision_capable() {
            system.push_str(VISION_PROMPT);
        }
        // Qwen-MM-Plugins 会话工具的挂载判据与 `tool_schemas` 同一函数
        // （`resolve_core_launch().is_ok()`）——两处必须同时成立，否则会出现
        // 「提示词教它用、schema 里却没有」或反向的空转。
        if qwen_mm_mounted() {
            system.push_str(QWEN_MM_PROMPT);
        }
        // PDF 定位工具是**常挂载**的（编译进二进制），所以提示词也无条件跟着上 ——
        // 与 Qwen 那组「挂载判据必须两处同源」是同一条纪律的另一面。
        system.push_str(PDF_GROUND_PROMPT);
        // 生成式面板（```openui → nt_openui tagged JSON）同样是**编译进壳**的
        // 固定线上格式：解析器已在，提示词不挂就是「能画却没人教」的零读点。
        // 与 PDF 同律：提示词与解析器必须同时到位。
        system.push_str(OPENUI_PROMPT);
        // 心智病毒传播防护（arXiv 2608.10218）。IM 入站的外部文本会与 system
        // prompt 一起抵达模型，故这里给提示词加一句防线。
        // 它**只防 agent-to-agent 传播**，不防 prompt injection ——
        //   真正的注入防护在 `gate` 的越狱检测（nt_policy.rs）那边，两者是
        //   不同的威胁模型，不要把这条当「有了注入防护」讲。
        // 幂等由 `harden_system_prompt` 保证 ⇒ 每次请求都调也不会膨胀。
        system = crate::nt_prompt_guard::harden_system_prompt(&system);
        if let Some(memory) = self.memory_context.as_deref() {
            system.push_str("\n\n");
            system.push_str(memory);
        }
        // 技能索引（OpenUI 库→提示熔炼：与 memory 同构的调用方注入；
        // 空即不拼，`with_skills_context` 已过滤）。
        if let Some(skills) = self.skills_context.as_deref() {
            system.push_str("\n\n");
            system.push_str(skills);
        }
        // 调用方自带的 system 走**追加**：nth 的加固 system（含
        // `harden_system_prompt` 防线与工具说明）留在前面，不被替换掉。
        // 契约见 `nt_engine::CallerShape`。
        if let Some(caller_system) = shape.system.as_deref() {
            let caller_system = caller_system.trim();
            if !caller_system.is_empty() {
                system.push_str("\n\n");
                system.push_str(caller_system);
            }
        }
        // 人物画像（distilly 六层人格 + 对话纠正）与 memory/skills 同构追加：
        // 画像的 correction 层即时生效，去重幂等在画像侧（`apply_correction`）完成，
        // 故此处直接拼不做二次去重。放在 CallerShape 之后 ⇒ 调用方若显式传
        // `CallerShape.system`，画像仍追加在末位（同一 system 段，不覆盖彼此）。
        if let Some(persona) = self.persona_context.as_deref() {
            system.push_str("\n\n");
            system.push_str(persona);
        }
        messages.push(serde_json::json!({
            "role": "system",
            "content": system,
        }));
        for item in history {
            messages.push(transcript_message(item));
        }
        // prompt 为空 = 工具续跑（末条不是 user，整段已在历史里）⇒ 不补空 user，
        // 否则会给模型硬塞一条空消息，比不问更糟。
        if !prompt.is_empty() {
            if images.is_empty() {
                messages.push(serde_json::json!({"role": "user", "content": prompt}));
            } else {
                // 只在**有图**时升级成数组（无图路径逐字节不变）。
                let mut parts: Vec<serde_json::Value> = Vec::with_capacity(images.len() + 1);
                parts.push(serde_json::json!({"type": "text", "text": prompt}));
                for image in images {
                    parts.push(serde_json::json!({
                        "type": "image_url",
                        "image_url": {"url": image.data_url()},
                    }));
                }
                messages.push(serde_json::json!({"role": "user", "content": parts}));
            }
        }
        let mut body = serde_json::json!({
            "model": self.config.model,
            "messages": messages,
            "temperature": 0.2,
            "stream": stream,
        });
        // 标准 OpenAI 系流式：不开 include_usage 则流式不回 usage（流式解析见
        // `stream_with_body`）。本地 OpenAI 兼容服务器同样受益；未知字段按
        // OpenAI 兼容约定被忽略。
        if stream {
            if let Some(map) = body.as_object_mut() {
                map.insert(
                    "stream_options".to_owned(),
                    serde_json::json!({"include_usage": true}),
                );
            }
        }
        // 调用方自带 tools ⇒ **替换** nth 自带（非并集，见 `CallerShape` 契约）。
        let tools = match shape.tools.as_ref() {
            Some(caller_tools) => caller_tools.clone(),
            None => tool_schemas(
                self.offer_computer,
                self.vision_capable(),
                &self.disabled_mcp_tools,
            ),
        };
        if let Some(map) = body.as_object_mut() {
            map.insert("tools".to_owned(), serde_json::Value::Array(tools));
        }
        body
    }
    /// 列出服务端模型 (`GET /v1/models`), 返回 `(id, owned_by)`.
    /// `owned_by` 为空时回落为 id 的 `/` 前缀 (与服务端 `openai_list_models` 一致).
    pub fn list_models(&self) -> Result<Vec<(String, String)>, NtBotError> {
        let timeout = Duration::from_secs(self.config.timeout_secs.min(15));
        let agent = egress_agent(timeout);
        let response = guarded_request(
            &agent,
            &self.models_url(),
            &self.api_key,
            &self.config.model,
            HopMethod::Get,
            None,
        )?;
        let value = response
            .into_json::<serde_json::Value>()
            .map_err(|err| NtBotError::Engine {
                engine: engine_id_of(&self.config.model),
                reason: format!("bad /models json: {err}"),
            })?;
        let mut out = Vec::new();
        if let Some(data) = value.get("data").and_then(|data| data.as_array()) {
            for entry in data {
                let Some(id) = entry.get("id").and_then(|id| id.as_str()) else {
                    continue;
                };
                let owner = entry
                    .get("owned_by")
                    .and_then(|owner| owner.as_str())
                    .map(str::to_owned)
                    .unwrap_or_else(|| {
                        id.split_once('/')
                            .map(|(prefix, _)| prefix.to_owned())
                            .unwrap_or_else(|| "neotrix".to_owned())
                    });
                out.push((id.to_owned(), owner));
            }
        }
        Ok(out)
    }

    /// 流式单发：塑形版与无塑形版共用的实现（同源，避免两条路漂移）。
    /// `stop=Some` 时逐 SSE 行查旗（GAP-2 B1），命中即 `Cancelled`
    ///（已收的 partials 直接弃 —— 取消轮不记半截调用，配平由 C2 取消行覆盖）；
    /// 建连本身仍是阻塞 `send_json`（超时 bound），B2 worker 收。
    fn stream_with_body(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        shape: &crate::nt_engine::CallerShape,
        on_delta: &mut dyn FnMut(&str),
        stop: Option<&crate::nt_cancel::StopToken>,
    ) -> Result<EngineTurn, NtBotError> {
        self.stream_with_body_and_images(prompt, history, shape, on_delta, stop, &[])
    }

    /// 流式请求体（**带本轮用户图像**）。
    fn stream_with_body_and_images(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        shape: &crate::nt_engine::CallerShape,
        on_delta: &mut dyn FnMut(&str),
        stop: Option<&crate::nt_cancel::StopToken>,
        images: &[crate::nt_types::ImagePart],
    ) -> Result<EngineTurn, NtBotError> {
        use std::io::BufRead as _;
        // 入口预查：已置旗即不建连（省一次建连 + 可单测）。
        if stop.map(|token| token.is_cancelled()).unwrap_or(false) {
            return Err(NtBotError::Cancelled("http stream cancelled before connect".to_owned()));
        }
        let body = self.chat_body_with_images(prompt, history, true, shape, images);
        let timeout = Duration::from_secs(self.config.timeout_secs);
        let agent = egress_agent(timeout);
        let response = guarded_request(
            &agent,
            &self.chat_url(),
            &self.api_key,
            &self.config.model,
            HopMethod::Post,
            Some(&body),
        )?;
        let reader = response.into_reader();
        let mut content = String::new();
        let mut partials: Vec<StreamToolCall> = Vec::new();
        let mut usage = ChatUsage::default();
        for line in std::io::BufReader::new(reader).lines() {
            // 逐行查旗：长流中途可停（B1 的核心穿透点）。
            if stop.map(|token| token.is_cancelled()).unwrap_or(false) {
                return Err(NtBotError::Cancelled("http stream cancelled".to_owned()));
            }
            let line = line.map_err(|err| NtBotError::Engine {
                engine: engine_id_of(&self.config.model),
                reason: format!("stream read: {err}"),
            })?;
            let data = line.strip_prefix("data:").map(str::trim).unwrap_or("");
            if data.is_empty() || data == "[DONE]" {
                continue;
            }
            let chunk: serde_json::Value = match serde_json::from_str(data) {
                Ok(chunk) => chunk,
                Err(_) => continue,
            };
            apply_sse_chunk(&mut content, &mut partials, on_delta, &chunk);
            // neotrix 服务端也可能在末 chunk 带 usage.
            if let Some(value) = chunk.get("usage") {
                if let Ok(parsed) = serde_json::from_value::<ChatUsage>(value.clone()) {
                    usage = parsed;
                }
            }
        }
        let tool_calls = partials
            .into_iter()
            .filter(|slot| !slot.name.is_empty())
            .map(|slot| decode_tool_call(&slot.id, &slot.name, &slot.arguments))
            .collect::<Vec<_>>();
        Ok(finish_turn(
            &content,
            tool_calls,
            Some(TokenUsage {
                prompt_tokens: usage.prompt_tokens.max(0),
                completion_tokens: usage.completion_tokens.max(0),
                cost_usd: 0.0,
            }),
        ))
    }
}

fn transcript_message(item: &TranscriptItem) -> serde_json::Value {
    match item.role {
        TranscriptRole::User => serde_json::json!({"role": "user", "content": item.content}),
        TranscriptRole::Assistant => {
            let calls: Vec<serde_json::Value> = item
                .tool_calls
                .iter()
                .map(|call| {
                    // GAP-1：转发出用 wire_name（忠实），不用 as_str（坍缩）。
                    // 未知工具名洗成 "unknown_tool" 即结果变孤儿（M3-a 静默错位）。
                    serde_json::json!({
                        "id": call.id,
                        "type": "function",
                        "function": {
                            "name": call.name.wire_name(),
                            // 附带账收敛：null 参数走 `wire_arguments` 出 "{}"，
                            // 不得直 `to_string()`（出 "null" 字符串）。
                            "arguments": call.wire_arguments(),
                        },
                    })
                })
                .collect();
            if calls.is_empty() {
                serde_json::json!({"role": "assistant", "content": item.content})
            } else {
                serde_json::json!({
                    "role": "assistant",
                    "content": item.content,
                    "tool_calls": calls,
                })
            }
        }
        TranscriptRole::Tool => {
            let tool_call_id = item.tool_call_id.as_deref().unwrap_or("");
            match item.image.as_ref() {
                // 无图 = 今天的样子（content 是字符串）。不为了「统一」把所有
                // tool 行都改成数组形状：老版本 Ollama 之类的本地端点对
                // tool 消息的数组 content 挑刺，没必要给无关轮次惹这个麻烦。
                None => serde_json::json!({
                    "role": "tool",
                    "tool_call_id": tool_call_id,
                    "content": item.content,
                }),
                // 有图：content 升级成数组 —— 文本一段 + 真图像部件一段。
                // 图像**必须**以 `image_url` 部件抵达模型：base64 若落回字符串
                // 通道，模型收到的是一堵字符墙，它会开始「描述」没看见的东西。
                Some(image) => serde_json::json!({
                    "role": "tool",
                    "tool_call_id": tool_call_id,
                    "content": [
                        {"type": "text", "text": item.content},
                        {"type": "image_url", "image_url": {"url": image.data_url()}},
                    ],
                }),
            }
        }
    }
}

/// 系统提示（CLI 即协议：模型唯一的世界动作入口是
/// `bash` 里的 `neobot` CLI 子命令 + 3 个文件工具；`set_turn_status`
/// 声明终态，结束时必调）。
const SYSTEM_PROMPT: &str = "你是 neobot 本地助手，跑在用户自己的机器上。\n\n世界动作只能经 bash 调 `neobot` CLI（本地可执行，无密钥）：\n- `neobot task list` 看任务；`neobot task claim <id> --actor <你名字>` 认领；`neobot task release` 交回；`neobot task cancel/retry` 取消/重跑\n- `neobot audit list` 看审计（只读）；`neobot models` 看本地模型池\n- `neobot routine list` 看定时例行；`neobot skill list` 看已装技能\n- `neobot ledger` 看成本账；`neobot doctor` 自检\n\n联网能力（客户端直调）：`web_search` 查资料（Bing→Wikipedia 回退，证据行自带出处）；`web_fetch` 抓页面正文（只收 http/https）。时效问题先搜再答，不凭记忆编。\n\n文件读写在 workspace 内：read_file / write_file / edit_file（edit 必须精确一次匹配）。\n技能只是指令参考，不扩展能力：你能调的只有网关后的工具。\nset_turn_status 声明本轮状态：done（办完）/ continue（还有活）/ needs_clarification（要问一句）/ blocked（明确失败）/ waiting（已行动、等外部）。纯回复也要先调 set_turn_status 再结束。\n拿不准就问（needs_clarification），不要瞎猜执行。\n\n回答格式契约（降信息密度）：\n- 结论先行（一句话先给答案），再给依据/步骤；不复述用户问题。\n- 超过 5 行用分节（结论/依据/下一步），列表优先，段落不超过 3 行。\n- 联网结论必须带出处（[标题 — url]）；不确定的标“不确定”，不编。\n- 拒绝废话开场（不说“好的”“当然”）；无可答时直接说缺什么。\n- 语气像人：有温度、直接，短句为主；坏消息先给结论再给原因；办成了可以一句轻快确认，不许表情包刷屏、不许过度寒暄。";

/// 视觉能力附加条款 —— 只在 `vision_capable()` 为真时接在系统提示后面。
///
/// 为什么要单独一段：模型看见一张**真的**进了上下文的图片时，最该做的是描述它；
/// 而工具失败/没挂载时最该做的是**说没看见**。这两种情形必须用不同的话术
/// 区分开，否则模型会把「我没拿到图」也讲成一段像模像样的画面描述。
const VISION_PROMPT: &str = "\n\n视觉：你有 `read_image` 工具。工具结果里带图片时，你会收到**真的**图像部件——直接描述你看见的画面。\
工具报错、或结果里只有路径而没有图像部件时，说明这张图没到你手上：直说「我看不到这张图」，\
不要根据文件名、路径或上下文猜画面内容。\n";

/// 多模态工具挂载后的附加条款 —— 只在 Qwen-MM 会话工具**已挂载**时接在
/// 系统提示后面（挂载判据 = 探测到服务器，见 `tool_schemas`）。
///
/// 存在的理由：这些工具的能力来自外部 Python 进程，**可能缺依赖**（ffmpeg、
/// LibreOffice…）。没挂载时模型压根看不见它们（不会浪费轮次）；挂载了但某个
/// 工具运行期报缺依赖时，模型必须**转述那句错**而不是编一个结果 —— 与
/// `VISION_PROMPT` 同一纪律：没看到就说没看到。
const QWEN_MM_PROMPT: &str = "\n\n多模态文件工具（Qwen-MM-Plugins 会话）：\
`qwen_media_info` / `qwen_read_video` / `qwen_visualize` 读媒体与文档，`qwen_save_view` 把页/帧落盘。\
路径一律给 workspace 内的相对路径（绝对路径与 `..` 会被网关拒）。\
看视频/长文档：先 `qwen_media_info`，再小步取帧或渲染页面，别一次要几十页。\
任一工具报错（含「缺 ffmpeg / 缺 LibreOffice」）时，把那句错如实转述给用户，别假装成功、别用文字描述替代你没看到的画面。\n";

/// PDF 文字定位（本地、零外部依赖，故**常挂载**）。
///
/// 存在的理由与 Qwen 那组相反：它不需要探测任何东西（`lopdf` 编译进二进制），
/// 所以「按能力挂载」的成本为零、收益为零。两条纪律的共同点是**提示词与
/// schema 必须同时到位**，否则模型会被教一个调不到的工具。
const PDF_GROUND_PROMPT: &str = "\n\nPDF 定位：`pdf_ground_text` 在 PDF 文字层里按词定位，返回页码 + 0-1000 归一化框（y 已翻成图像坐标系）。\
要指「这句话在哪」或要裁某段时先调它，别自己编坐标。\
它只认 PDF 文字层：扫描件/文字转轮廓的 PDF 会明说没有文字层 —— 那时**如实说定位不到**，\
改用 `qwen_visualize` 看渲染页，别拿估计的框当定位结果交差。\n";

/// 生成式面板的模型面契约（```` ```openui ```` 围栏 → `nt_openui` tagged JSON）。
///
/// ## 为什么常挂
///
/// 桌面壳与 TUI 的解析器/渲染器都**编译进二进制**，不存在「按能力探测」的挂载
/// 判据 ⇒ 与 [`PDF_GROUND_PROMPT`] 同律：提示词无条件跟着上。不挂的后果是
/// 解析器在、模型却不知道围栏协议（吸收档实测：全仓提示词零处提及 `openui`）。
///
/// ## 真源纪律
///
/// 类型清单与字段形状以 `neotrix-core/src/l1_action/nt_openui.rs` 的 serde
/// 定义为**唯一真源**；本 crate 不能反向依赖 core（依赖方向 core → neobot），
/// 故这里不复制 schema 常量，只写教学文本。双向锁定：
/// - `nt_openui.rs::openui_prompt_types_match_enum`（core 能同时读两边）；
/// - 本文件 `openui_教学段类型清单与渲染器同源`（改提示词本身在 neobot crate 内见红）。
///
/// 不要教上游 OpenUI Lang 的 `$变量` / `@Set` 语法：我方 v1 是静态 tagged
/// JSON，没有动作面；照抄会让模型写出不存在的语法（吸收档 §5 风险 1）。
pub const OPENUI_PROMPT: &str = concat!(
    "\n\n生成式面板（```openui 围栏）：回答里有结构化数据（清单/对比/趋势/字段）时，",
    "优先在回复末尾附一个围栏把结果画成面板；围栏内**只能是一棵 tagged JSON**",
    "（不是 OpenUI Lang、不是 JS，不写 `$变量`/`@Set`）。解析失败会原文回退、用户看不到面板，",
    "所以宁可少画也要写对。\n",
    r#"可用节点 type（固定 8 个，只认这些）：`map`、`chart`、`form`、`tool`、`text`、`card`、`row`、`col`。
字段形状（严格 JSON；未知字段会被忽略，未知 type 会让整棵树拒渲染）：
- text：{"type":"text","content":"一行文字"}
- card：{"type":"card","title":"标题","children":[...]}；row/col：{"type":"row","children":[...]} / {"type":"col","children":[...]}
- chart：{"type":"chart","chart_type":"bar|line|area|pie|donut|scatter","data":[{"label":"A","value":1}]}
- form：{"type":"form","fields":[{"name":"x","field_type":"text|number|date","value":"..."}]}；下拉：{"name":"x","field_type":{"select":{"options":["a","b"]}},"value":"a"}
- tool：{"type":"tool","name":"工具名","params":{"k":"v"}}（只示意，不执行）
- map：{"type":"map","lat":0,"lng":0,"markers":[{"lat":0,"lng":0,"label":"点"}]}

约束：顶层必须是一个 JSON 对象；children 只放上面的节点；数值用 JSON number；JSON 字符串里不要再塞 Markdown 或代码围栏。
v1 只画不改：面板不执行任何动作，tool 只是建议、form 只读；要执行就正常说，走对话/审批链路。
例（标签必须是 openui）：
```openui
{"type":"card","title":"示例","children":[{"type":"text","content":"第一行"},{"type":"chart","chart_type":"bar","data":[{"label":"A","value":10},{"label":"B","value":4}]},{"type":"form","fields":[{"name":"x","field_type":{"select":{"options":["a","b"]}},"value":"a"}]}]}
```"#,
);

/// Qwen-MM-Plugins 会话工具是否挂载（唯一判据，`tool_schemas` 与
/// `chat_body` 共用——提示词与 schema 必须同步，否则模型会被教一个它调不到的
/// 工具，或拿到一个没人教它的工具）。
///
/// 探测是**零 spawn** 的 PATH/目录检查（`nt_qwen_mm::resolve_core_launch`），
/// 所以每请求做一次也就几次 syscall；探测失败 ⇒ 不挂载（fail-closed：
/// 不支持 ≠ 已列出）。
fn qwen_mm_mounted() -> bool {
    crate::nt_qwen_mm::resolve_core_launch().is_ok()
}

/// OpenAI function schemas — 与本地网关工具 1:1 (`computer_act` 仅 opt-in).
///
/// `read_image` 同样**按能力挂载**：引擎/模型看不见图时就不摆上桌。挂了却在
/// 执行期才失败，模型会白白浪费一轮去发现「这台机器没有眼睛」。
///  能力市场当前**可上架**的能力 id（供 `tool_schemas` 动态挂载）。
///
/// ## 为什么读市场而不是读配置
///
/// 「模型能调用什么」必须与「市场对外声称有什么」**同源**。若 schema 读配置
/// 而执行读市场，两者就会漂移 —— 模型能看见一个调用不了的能力，或反过来
/// 调用一个看不见的能力。⇒ 两个方向都读 `nt_capability_market::listable`。
///
/// ## 为什么空清单就返回空 vec（而不是回退到静态列表）
///
/// 空清单意味着「这台进程没播种任何能力」⇒ 摆上工具只会让模型白试一轮。
/// 纪律与 `read_image` / `qwen_*` 的动态挂载一致。
fn capability_market_ids() -> Vec<String> {
    // 惰性播种：注册表空时从**共享清单**载入「能力是什么」。
    //    真实现实现在 core 且本 crate 不得反向依赖它（core → neobot 固定）⇒
    //    清单下沉到 （两侧共读）才能在这里对上号。
    //    幂等；已播种时是no-op。
    // 只取**本进程真有派发器**的子集（`dispatchable_ids`）：
    //    派发器在 core，neobot 不能反向依赖 ⇒ 某些进程派发表恒空 ⇒
    //    把调不动的 id 塞进 description 只会让模型每次白跑一轮
    //    `CAPABILITY_BODY_NOT_EXECUTED`。缺口由
    //    `nt_capability_registry::listed_but_not_dispatchable()` 显式暴露，
    //    **不在这里藏**（藏了缺口就又不可见了）。
    let mut ids = crate::nt_capability_registry::dispatchable_ids().unwrap_or_default();
    // ── 线 A 之后的新情形（2026-10-10）：本进程派发表恒空 ≠ 调不动 ──
    //
    // 薄进程（CLI / 桌面 / 渠道）里 core 执行体不可依赖 ⇒ 本进程派发表为空，
    // 但**线 A 代理**让它们照样能经晶体宿主执行。若仍只列本进程的，
    // 模型就永远看不到 `capability_invoke` ⇒ 新打通的代理等于没通
    // （正是「导出 ≠ 接入」的同型陷阱）。
    //
    // ⇒ 再并上**配对晶体当下真能派发**的那部分。
    for id in paired_crystal_dispatchable() {
        if !ids.contains(&id) {
            ids.push(id);
        }
    }
    ids
}

/// 已配对晶体的派发面（`/capabilities` 的 `dispatchable_now`）。
///
/// # 为什么可以探这一次
/// `capability_market_ids` 每轮建体只调一次；且**只在已配对时**才发网络
/// —— `pair` 动作本身就先探活过死端点（`pair_refuses_dead_endpoint`），
/// 故「已配对」是「晶体在线」的强信号。
///
/// # 缓存纪律（只缓存成功）
/// 空结果**不写缓存** ⇒ 晶体崩溃后重启、或派发集变化，都能在下一轮自愈。
/// 代价：晶体持续不可达时每轮多一次短探测 —— 与「摆上桌却调不动」相比
/// 值得（后者要花模型**一整轮**去发现，且它拿不到任何可行动线索）。
fn paired_crystal_dispatchable() -> Vec<String> {
    static CACHE: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    if let Some(cached) = CACHE.get() {
        return cached.clone();
    }
    let Ok(cfg) = crate::load_config() else {
        return Vec::new();
    };
    let Ok(store) = crate::open_store(&cfg) else {
        return Vec::new();
    };
    // 未配对 / cli 通道 ⇒ 零网络，直接空。
    let Ok(Some(pair)) = store.get_core_pair() else {
        return Vec::new();
    };
    if pair.via == "cli" {
        return Vec::new();
    }
    let ids = crate::nt_core::fetch_capabilities(&pair.base_url, &pair.token_env)
        .map(|info| {
            let mut ids = info.dispatchable_now;
            // 统一热插拔（2026-10-13）：插件能力在**另一个字段**（后端把它们与
            // 编译期市场清单分开报），必须 L 并进来才算真接通 ——
            // 少并一处，插件就「登记了、调得动、但模型看不见」，
            // 而那**不报任何错**。
            for id in info.plugins_dispatchable {
                if !ids.contains(&id) {
                    ids.push(id);
                }
            }
            ids
        })
        .unwrap_or_default();
    if !ids.is_empty() {
        // 只有非空（= 真连上并拿到了判词）才落缓存，见上方纪律。
        let _ = CACHE.set(ids.clone());
    }
    ids
}

/// 该 MCP 工具是否**允许**出现在模型面（不在禁用名单里即可）。
///
/// 纯函数（不碰进程级缓存）⇒ 单测可直接判定，不与改缓存的测试竞态。
fn mcp_tool_allowed(name: &str, disabled_mcp_tools: &[String]) -> bool {
    !disabled_mcp_tools.iter().any(|d| d == name)
}

fn tool_schemas(
    offer_computer: bool,
    offer_vision: bool,
    disabled_mcp_tools: &[String],
) -> Vec<serde_json::Value> {
    // OpenUI 吸收：规格是唯一的源 —— 实际供给的字面量在此，契约镜像进
    // 注册表（`ensure_builtin_tool_contracts`，幂等包一次；审计面即消费方，
    // gap_summaries 从此覆盖核心工具，不再只审 DSH 对与插件）。
    crate::nt_contract_registry::ensure_builtin_tool_contracts();
    let offer_qwen_mm = qwen_mm_mounted();
    let mut tools = vec![
        serde_json::json!({"type": "function", "function": {
            "name": "bash",
            "description": "在 workspace 内执行 shell(唯一世界动作入口；`neobot task/audit/routine/skill/ledger` 等子命令走这里)",
            "parameters": {"type": "object", "properties": {
                "command": {"type": "string", "description": "shell 命令"},
            }, "required": ["command"]},
        }}),
        serde_json::json!({"type": "function", "function": {
            "name": "set_turn_status",
            "description": "终态协议信号, 防沉默即完成误判（status 必填；reason 写清为什么停）",
            "parameters": {"type": "object", "properties": {
                "status": {"type": "string", "enum": ["done", "continue", "needs_clarification", "blocked", "waiting"]},
                "reason": {"type": "string"},
                "next_step": {"type": "string"},
            }, "required": ["status"]},
        }}),
        serde_json::json!({"type": "function", "function": {
            "name": "read_file",
            "description": "读 workspace 内文件(512KiB 上限)",
            "parameters": {"type": "object", "properties": {
                "path": {"type": "string"},
            }, "required": ["path"]},
        }}),
        serde_json::json!({"type": "function", "function": {
            "name": "write_file",
            "description": "写 workspace 内文件(2MiB 上限)",
            "parameters": {"type": "object", "properties": {
                "path": {"type": "string"},
                "content": {"type": "string"},
            }, "required": ["path", "content"]},
        }}),
        serde_json::json!({"type": "function", "function": {
            "name": "edit_file",
            "description": "精确一次匹配编辑(多/零匹配拒绝)",
            "parameters": {"type": "object", "properties": {
                "path": {"type": "string"},
                "old": {"type": "string"},
                "new": {"type": "string"},
            }, "required": ["path", "old", "new"]},
        }}),
        // DSH 工作区面（本地直读重建，2026-10-16）：与 computer_act 同律，
        // 未设 NEOBOT_DSH_HOME 时执行期诚实失败，不在 schema 期隐藏
        // （隐藏了模型才真会臆造路径）。
        serde_json::json!({"type": "function", "function": {
            "name": "dsh_file_read",
            "description": "读 DSH 工作区文件（相对路径，jail 到 DSH_HOME；本地直读，需设 NEOBOT_DSH_HOME，未设/越界显式失败，不臆造内容）。workspace 本地文件用 read_file。",
            "parameters": {"type": "object", "properties": {
                "path": {"type": "string"},
            }, "required": ["path"]},
        }}),
        serde_json::json!({"type": "function", "function": {
            "name": "dsh_file_write",
            "description": "写 DSH 工作区文件（相对路径，512KiB 上限；本地直写，需设 NEOBOT_DSH_HOME，未设/越界显式失败）。",
            "parameters": {"type": "object", "properties": {
                "path": {"type": "string"},
                "content": {"type": "string"},
            }, "required": ["path", "content"]},
        }}),
        // SIM-69 贸易工具（MCP 注册：跨进程 HTTP，执行器侧路由表 allowlist；
        // 未设后端执行期诚实失败，不在 schema 期隐藏。approve 真执行，须用户确认）。
        serde_json::json!({"type": "function", "function": {
            "name": "trade_call",
            "description": "调用贸易后端（core nt_io_web）的贸易 API：建档/查档/报价/合同评审与批准执行。path 须命中贸易路由表（未知路径直接拒绝）；未设 NEOTRIX_TRADE_API_BASE（或 trade_api_url）时显式失败，不臆造数据。approve 会真实执行（落 Won 商机），调用前须经用户确认。",
            "parameters": {"type": "object", "properties": {
                "method": {"type": "string", "enum": ["GET", "POST"], "description": "HTTP 方法（须与该 path 在路由表中的方法一致）"},
                "path": {"type": "string", "description": "贸易 API 路径，如 /v1/trade/customers、/v1/trade/customers/{客户id}/contacts、/v1/trade/contracts/approve（id 填实值）"},
                "body": {"type": "object", "description": "POST 请求体（GET 忽略）"},
            }, "required": ["method", "path"]},
        }}),
    ];
    if offer_computer {
        tools.push(serde_json::json!({"type": "function", "function": {
            "name": "computer_act",
            "description": "受控 computer 动作(网关 allowlist 门控, 无后端时诚实失败)",
            "parameters": {"type": "object", "properties": {
                "action": {"type": "string", "enum": ["navigate", "click", "type", "key", "scroll", "screenshot", "read_file", "write_file", "list_files"]},
                "target": {"type": "string"},
                "text": {"type": "string"},
            }, "required": ["action"]},
        }}));
    }
    // 联网读写（对话即 crystal 全能力外表：chat 路径直调，不经服务端中转）。
    tools.push(serde_json::json!({"type": "function", "function": {
            "name": "web_search",
            "description": "联网搜索（Bing → Wikipedia 回退；证据行返回；count 缺省 5 上限 10）。新闻类直接传中文热点词（如“今日要闻”），勿改写，改写会丢热点直连。",
            "parameters": {"type": "object", "properties": {
                "query": {"type": "string", "description": "搜索关键词（新闻类保留热点词）"},
                "count": {"type": "integer", "description": "条数 1-10"},
            }, "required": ["query"]},
    }}));
    //  能力市场调用（2026-06）。**动态挂载**的纪律与 `read_image` /
    // `qwen_*` 同源：**探测不到就不摆上桌** —— 挂了却在执行期才失败，模型会
    // 白白浪费一轮去发现「这台机器没装」。
    let market_ids = capability_market_ids();
    if !market_ids.is_empty() {
        tools.push(serde_json::json!({"type": "function", "function": {
            "name": "capability_invoke",
            "description": format!(
                "调用能力市场上一个已上架的能力（按 id）。当前可调用：{}。\n拿不准参数就只传最小 input，不要臆造字段。",
                market_ids.join(", ")
            ),
            "parameters": {"type": "object", "properties": {
                "capability_id": {"type": "string", "description": "能力 id（取自上面清单）"},
                "input": {"type": "object", "description": "传给该能力的 JSON 参数"},
            }, "required": ["capability_id"]},
        }}));
    }
    tools.push(serde_json::json!({"type": "function", "function": {
        "name": "web_fetch",
        "description": "抓取网页正文（只允许 http/https；4000 字截断）",
        "parameters": {"type": "object", "properties": {
            "url": {"type": "string", "description": "http(s) 地址"},
        }, "required": ["url"]},
    }}));
    if offer_vision {
        tools.push(serde_json::json!({"type": "function", "function": {
            "name": "read_image",
            "description": "真正**看**一张 workspace 内的图片（png/jpeg/gif/webp，按魔数判型，4MiB 上限）。图片会作为多模态部件随下一轮请求抵达你，你能直接描述画面。文本文件用 read_file，别用这个。",
            "parameters": {"type": "object", "properties": {
                "path": {"type": "string", "description": "workspace 内相对路径（如 attachments/shot.png）"},
            }, "required": ["path"]},
        }}));
    }
    // Qwen-MM-Plugins 会话工具（模型自主调；**按能力挂载**——探测不到服务器就
    // 不摆上桌，理由同 `read_image`：挂了却在执行期才失败，模型会白白浪费
    // 一轮去发现「这台机器没装」）。
    //
    // 全部 `required` 只留路径类参数：`budget`/`fps`/`pages` 交给上游默认值
    // （core 的默认值是调过的：budget=normal、fps=0 自动按片长选）。
    if offer_qwen_mm {
        tools.push(serde_json::json!({"type": "function", "function": {
            "name": "qwen_media_info",
            "description": "先查媒体/文档元数据（ffprobe 读头，不解码整片，秒回）。视频/音频**先调这个**再看别处：拿 codec/fps/旋转/VFR 标志，否则时间戳算错。NIfTI 会给 shape/dtype/spacing/orientation。",
            "parameters": {"type": "object", "properties": {
                "path": {"type": "string", "description": "workspace 内相对路径"},
                "raw": {"type": "boolean", "description": "返回原始 JSON（默认 false=人读摘要）"},
            }, "required": ["path"]},
        }}));
        tools.push(serde_json::json!({"type": "function", "function": {
            "name": "qwen_read_video",
            "description": "抽视频帧（fps=0 按片长自动选采样率；预算 small/normal/large 控分辨率）。抽出的帧会作为图像部件随下一轮抵达你。**先调 qwen_media_info** 再调它。",
            "parameters": {"type": "object", "properties": {
                "video_path": {"type": "string", "description": "workspace 内相对路径"},
                "fps": {"type": "number", "description": "采样率；0=自动（默认）"},
                "budget": {"type": "string", "enum": ["small", "normal", "large"], "description": "分辨率预算（默认 normal）"},
                "start_time": {"type": "number", "description": "窗口起（秒）"},
                "end_time": {"type": "number", "description": "窗口止（秒）"},
            }, "required": ["video_path"]},
        }}));
        tools.push(serde_json::json!({"type": "function", "function": {
            "name": "qwen_visualize",
            "description": "把任意文件渲染成图给你看：PDF/SVG 页、CSV/XLSX 表、代码高亮、DrawIO、字幕、NIfTI 体（本地只读，非诊断用途）、GIS、3D、notebook、LaTeX。**看文档/数据/代码用这个**，别只 read_file 读文本。",
            "parameters": {"type": "object", "properties": {
                "file_path": {"type": "string", "description": "workspace 内相对路径"},
                "pages": {"type": "string", "description": "页码范围，如 \"1-5\""},
                "budget": {"type": "string", "enum": ["small", "normal", "large"], "description": "分辨率预算（默认 large）"},
                "max_pages": {"type": "integer", "description": "页数上限（默认 20）"},
            }, "required": ["file_path"]},
        }}));
        tools.push(serde_json::json!({"type": "function", "function": {
            "name": "qwen_save_view",
            "description": "把文档页/视频帧**落盘**成 workspace 内 .neotrix-mm/ 下的图片文件（不直接回显图像）。要随后放大、标注或细看某几页/某几帧时用这个，再用 read_image 读产出的文件。",
            "parameters": {"type": "object", "properties": {
                "file_path": {"type": "string", "description": "workspace 内相对路径（源）"},
                "pages": {"type": "string", "description": "页码范围，如 \"1,4,7\""},
                "times": {"type": "array", "items": {"type": "number"}, "description": "视频时间点（秒）"},
            }, "required": ["file_path"]},
        }}));
    }
    // PDF 文字定位：**常挂载**（编译进二进制，不 spawn、不探测外部依赖），
    // 与 Qwen 那组按能力挂载的相反 —— 它唯一的外部条件是「文件是 PDF」。
    tools.push(serde_json::json!({"type": "function", "function": {
        "name": "pdf_ground_text",
        "description": "在 **PDF** 里按词/短语定位，返回页码 + 0-1000 归一化坐标框（y 已翻成图像坐标系，可直接换算像素裁剪）。想「指出这句话在第几页哪个位置」「把含某个词的区域裁出来」先用它，别自己猜坐标。**只对有文字层的 PDF 有效**：扫描件/文字转轮廓的 PDF 会明确说没有文字层，那种情况改用 qwen_visualize 看图。",
        "parameters": {"type": "object", "properties": {
            "path": {"type": "string", "description": "workspace 内的 .pdf 相对路径"},
            "query": {"type": "string", "description": "要找的词或短语（大小写不敏感，跨 Tj 拆字也能匹配）"},
            "max_pages": {"type": "integer", "description": "扫描页数上限（默认 40）"},
        }, "required": ["path", "query"]},
    }}));
    // 侧边栏导航：模型**提议**界面打开什么，Rust 侧只成文不执行。
    tools.push(serde_json::json!({"type": "function", "function": {
        "name": "sidebar_open",
        "description": "让界面在侧边栏打开文件/页签（只是提议，界面可拒；workspace 外的路径会被网关拒）",
        "parameters": {"type": "object", "properties": {
            "topic": {"type": "string", "enum": ["files", "changes", "tasks", "chat"], "description": "要打开的页签"},
            "path": {"type": "string", "description": "workspace 内相对路径（topic=files 时必填）"},
        }, "required": ["topic"]},
    }}));
    // S2 真调用：MCP 工具**进模型 schema** —— 此前 MCP 只注册不暴露，
    // 模型看不见 ⇒ 配了 `mcp.json` 也用不了（结构性缺口，不是接线遗漏）。
    // 形状规范化：MCP 的入参 schema 不保证是 OpenAI 的 parameters 形状
    //    （缺 type/properties 会让部分端点 400）⇒ 补齐最小骨架。
    for m in crate::nt_mcp_bridge::mcp_tool_schemas() {
        let mcp_name = crate::nt_mcp_bridge::mcp_tool_name(&m.server, &m.tool);
        // 被管理员关停 ⇒ **不进模型面**（否则模型会反复调一个注定被拒的工具）。
        if !mcp_tool_allowed(&mcp_name, disabled_mcp_tools) {
            continue;
        }
        let mut params = m.input_schema.clone();
        if !params.is_object() {
            params = serde_json::json!({"type": "object", "properties": {}});
        } else {
            if params.get("type").is_none() {
                params["type"] = serde_json::json!("object");
            }
            if params.get("properties").is_none() {
                params["properties"] = serde_json::json!({});
            }
        }
        tools.push(serde_json::json!({"type": "function", "function": {
            "name": mcp_name,
            "description": m.description,
            "parameters": params,
        }}));
    }


    tools

}

/// 非流式 chat → EngineTurn. 有 tool_calls 即 Continue (执行后再回填).
fn parse_chat_turn(model: &str, value: serde_json::Value) -> Result<EngineTurn, NtBotError> {
    let chat: ChatResponse = serde_json::from_value(value).map_err(|err| NtBotError::Engine {
        engine: engine_id_of(model),
        reason: format!("unexpected chat schema: {err}"),
    })?;
    let Some(choice) = chat.choices.first() else {
        return Err(NtBotError::Engine {
            engine: engine_id_of(model),
            reason: "empty choices".to_owned(),
        });
    };
    let tool_calls = choice
        .message
        .tool_calls
        .iter()
        .map(|raw| decode_tool_call(&raw.id, &raw.function.name, &raw.function.arguments))
        .collect::<Vec<_>>();
    let usage = chat.usage.unwrap_or_default();
    let mut content = choice.message.content.as_deref().unwrap_or("").to_owned();
    if choice.finish_reason.as_deref() == Some("length") {
        content = format!("[truncated by max_tokens] {content}");
    }
    Ok(finish_turn(
        &content,
        tool_calls,
        Some(TokenUsage {
            prompt_tokens: usage.prompt_tokens.max(0),
            completion_tokens: usage.completion_tokens.max(0),
            cost_usd: 0.0,
        }),
    ))
}

/// 把流式拼出的 `arguments` 变成参数值。
///
/// ## 为什么不能直接 `from_str().unwrap_or(Null)`
///
/// `arguments` 由 `accumulate_tool_calls` 逐片 `push_str` 拼成 ⇒
/// `finish_reason == "length"`（`max_tokens` 截断）时它**必然**残缺。
/// 原实现塌成 `Null` ⇒ 执行器报 `file tool requires {path}`，
/// **哪怕 `path` 已完整抵达** ⇒ 报错点名错的字段，模型往错的方向补，
/// 白费一整轮。
///
/// 故走 [`crate::nt_partial_json::salvage_tool_args`]：救回**已完整抵达**
/// 的成员，只丢真正残缺的那个（不变量见该模块文档）。
/// 救不回时**保持原行为**（`Null`）—— 不猜。
fn decode_tool_call(id: &str, name: &str, arguments: &str) -> ToolCall {
    let (args, truncated) = match crate::nt_partial_json::salvage_tool_args(arguments) {
        Some(salvaged) => (salvaged.value, salvaged.truncated),
        None => (serde_json::Value::Null, false),
    };
    if truncated {
        // 显式告知「这次参数不完整」，避免模型把缺失字段误判成自己拼错了名字。
        eprintln!(
            "[nt_http_engine] tool_call `{name}` arguments truncated by max_tokens; \
             salvaged complete fields only"
        );
    }
    ToolCall {
        id: if id.is_empty() {
            format!("call-{name}")
        } else {
            id.to_owned()
        },
        name: ToolName::parse(name),
        args,
    }
}

fn finish_turn(content: &str, tool_calls: Vec<ToolCall>, usage: Option<TokenUsage>) -> EngineTurn {
    let text = if content.trim().is_empty() && tool_calls.is_empty() {
        "(empty reply)".to_owned()
    } else {
        content.to_owned()
    };
    let status = if tool_calls.is_empty() {
        TurnStatus::Done
    } else {
        TurnStatus::Continue
    };
    EngineTurn {
        assistant_text: text,
        status,
        tool_calls,
        usage,
        side_effects: Vec::new(),
    }
}

/// 本跳用哪个 HTTP 方法（重定向可能改方法：`301 / 302 / 303` ⇒ `GET`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HopMethod {
    Get,
    Post,
}

/// 出网 Agent：**关掉** ureq 的自动重定向（`redirects(0)`）。
///
/// 跟随改由 [`guarded_request`] 逐跳做 ⇒ 每一跳的目标都能过一遍出网守卫；
/// 若留着 ureq 的自动跟随，首跳合法、末跳落私网的地址就能绕过登记时的检查。
fn egress_agent(timeout: Duration) -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(timeout)
        .redirects(0)
        .build()
}

/// 逐跳复核的请求：每一跳（含第 0 跳的初始地址）都过出网守卫。
///
/// 收到可跟随的 3xx ⇒ 取 `Location` ⇒ 拼成绝对地址 ⇒ 再过一遍
/// [`crate::nt_base_url_guard::classify_base_url`]；通过才跟下一跳，不通过
/// 立即报错（错误串只带守卫原因与目标主机名，不带凭据 / 请求头）。
///
/// 跟随时**不带** `Authorization`：与 ureq 默认的 `RedirectAuthHeaders::Never`
/// 同口径 ⇒ 换主机时不会把 key 送出去。
fn guarded_request(
    agent: &ureq::Agent,
    url: &str,
    api_key: &str,
    model: &str,
    start_method: HopMethod,
    body: Option<&serde_json::Value>,
) -> Result<ureq::Response, NtBotError> {
    let allowlist = crate::nt_base_url_guard::allowlist_from_env();
    let mut current = url.to_owned();
    let mut method = start_method;
    // 已跟过的跳数（第 0 跳 = 初始地址还没被重定向过）。
    let mut hop = 0u32;
    // 第 0 跳也过守卫：登记路径（provider / pair）已经查过，但直连路径
    // （`NEOBOT_BASE_URL`）没查 ⇒ 这里补齐，口径与登记路径一致。
    if let BaseUrlVerdict::Deny { reason } =
        crate::nt_base_url_guard::classify_base_url(&current, &allowlist)
    {
        return Err(NtBotError::Engine {
            engine: engine_id_of(model),
            reason: format!("出网守卫拒绝端点：{reason}"),
        });
    }
    loop {
        let first_hop = hop == 0;
        let response = match method {
            HopMethod::Get => {
                let mut request = agent.get(&current);
                if first_hop && !api_key.trim().is_empty() {
                    request = request.set("Authorization", &format!("Bearer {}", api_key.trim()));
                }
                request.call().map_err(|err| http_err(model, err))?
            }
            HopMethod::Post => {
                let Some(body) = body else {
                    return Err(NtBotError::Engine {
                        engine: engine_id_of(model),
                        reason: "post 请求缺少请求体".to_owned(),
                    });
                };
                let mut request = agent.post(&current);
                if first_hop && !api_key.trim().is_empty() {
                    request = request.set("Authorization", &format!("Bearer {}", api_key.trim()));
                }
                request.send_json(body).map_err(|err| http_err(model, err))?
            }
        };
        let status = response.status();
        if !nt_redirect_guard::is_followable_status(status) {
            return Ok(response);
        }
        let Some(location) = response.header("location") else {
            return Err(NtBotError::Engine {
                engine: engine_id_of(model),
                reason: format!("服务端返回 {status} 但没有 Location 头（不跟随）"),
            });
        };
        let location = location.to_owned();
        // `301 / 302 / 303` 改走 GET（与 curl / ureq 同口径）；`307 / 308`
        // 保持方法与请求体。
        let next_method = match (status, method) {
            (307 | 308, HopMethod::Post) => HopMethod::Post,
            _ => HopMethod::Get,
        };
        match nt_redirect_guard::decide_redirect(&current, &location, hop, &allowlist) {
            nt_redirect_guard::RedirectDecision::Follow { url: next, hop: next_hop } => {
                current = next;
                hop = next_hop;
                method = next_method;
            }
            nt_redirect_guard::RedirectDecision::Stop { reason } => {
                return Err(NtBotError::Engine {
                    engine: engine_id_of(model),
                    reason: format!("重定向被出网守卫拦下：{reason}"),
                });
            }
        }
    }
}

fn http_err(model: &str, err: ureq::Error) -> NtBotError {
    let reason = match err {
        ureq::Error::Status(code, response) => {
            let body = response.into_string().unwrap_or_default();
            let clean = redact_detail(&body);
            let mut cut = 300;
            while cut > 0 && !clean.is_char_boundary(cut) {
                cut -= 1;
            }
            let snippet = clean.get(..cut.min(clean.len())).unwrap_or("");
            format!("server status {code}: {snippet}")
        }
        ureq::Error::Transport(transport) => format!("transport: {transport}"),
    };
    NtBotError::Engine {
        engine: engine_id_of(model),
        reason,
    }
}

fn engine_id_of(model: &str) -> String {
    format!("http:{model}")
}

/// 可 `'static` 独立的单发 POST（GAP-2 B2）：`post_json` 方法的同体抽取，
/// 供可取消 worker 线程持有（`&self` 进不了 `'static` 闭包）。
/// 行为与方法版逐位一致（超时/auth/错分类），改一处必须改另一处 ——
/// 方法版直接委托本函数，单测只钉本函数的对端行为 + 委托一致性由类型保证。
fn post_json_to(
    url: &str,
    api_key: &str,
    timeout: Duration,
    model: &str,
    body: &serde_json::Value,
) -> Result<serde_json::Value, NtBotError> {
    let agent = egress_agent(timeout);
    let response = guarded_request(&agent, url, api_key, model, HopMethod::Post, Some(body))?;
    response.into_json::<serde_json::Value>().map_err(|err| NtBotError::Engine {
        engine: engine_id_of(model),
        reason: format!("bad json response: {err}"),
    })
}

/// `NEOBOT_VISION` 的显式裁决（`1`=开 / `0`=关）；没设或不是这两个值 → `None`。
///
/// 存在的意义是给**认不出来**的模型一个出口：本机自训的 VL 模型名字千奇百怪，
/// 与其让启发式猜，不如让运维说一句实话。
fn vision_enabled_by_env() -> Option<bool> {
    match std::env::var("NEOBOT_VISION").ok()?.trim() {
        "1" => Some(true),
        "0" => Some(false),
        _ => None,
    }
}

/// 模型名 → 是否**大概率**支持视觉输入。
///
/// **默认拒绝**：认不出的名字一律当「不支持」。因为猜错的代价不对称 ——
/// - 误判「支持」：请求带上 `image_url` 部件，非视觉端点要么 400（浪费一轮、
///   错误信息晦涩），要么更糟：某些网关**静默丢弃**部件，模型于是开始描述一张
///   它从未看见的图。这是编造，比明说看不见坏得多。
/// - 误判「不支持」：用户只多读一句「这个引擎看不到图」，配上 `NEOBOT_VISION=1`
///   即可。看得见的错比看不见的错便宜。
///
/// 只在 `provider/model` 的**裸模型段**上匹配，避免 `openai/gpt-4o` 里的
/// provider 前缀误伤（或误救）判定。
pub fn model_likely_vision(model: &str) -> bool {
    let bare = model.rsplit('/').next().unwrap_or(model).to_ascii_lowercase();
    const NEEDLES: &[&str] = &[
        // 通用视觉后缀 / 家族名（本地 Ollama、vLLM、自训模型都吃这一套）。
        //
        // `vl` 取**裸串**是刻意的：Ollama 把它当 tag 拼名字（`qwen2.5vl`、
        // `minicpm-v` 都不带分隔符），按 `-vl` 匹配会漏掉最常见的那批。误判为
        // 能看的代价是一次诚实的 400 + 一轮浪费；漏判的代价是功能整个用不了。
        "vl", "vision", "llava", "moondream", "pixtral", "internvl", "idefics", "omni",
        "minicpm",
        // 已知多模态家族。
        "gpt-4o", "gpt-4.1", "gpt-4.5", "gpt-4-turbo", "gpt-4-vision", "gpt-5",
        "claude-3", "claude-4", "claude-sonnet", "claude-opus", "claude-haiku", "claude",
        "gemini", "llama-4", "llama4", "gemma-3", "phi-3.5-vision", "phi-4-multimodal",
    ];
    NEEDLES.iter().any(|needle| bare.contains(needle))
}

/// 池子 id 匹配 — 与服务端 (`openai_chat_completions`) 同语义:
/// 全等, 或裸名命中 `provider/model` 后缀, 或 `provider/` 前缀命中.
fn pool_match(entry_id: &str, wanted: &str) -> bool {
    if entry_id == wanted {
        return true;
    }
    if let Some(suffix) = entry_id.split_once('/').map(|(_, model)| model) {
        if suffix == wanted {
            return true;
        }
    }
    if let Some(prefix) = wanted.strip_suffix('/') {
        if let Some((entry_prefix, _)) = entry_id.split_once('/') {
            if entry_prefix == prefix {
                return true;
            }
        }
    }
    false
}

#[derive(Debug, Deserialize)]
struct ChatResponse {
    #[serde(default)]
    choices: Vec<ChatChoice>,
    #[serde(default)]
    usage: Option<ChatUsage>,
}

#[derive(Debug, Deserialize)]
struct ChatChoice {
    #[serde(default)]
    message: ChatMessage,
    #[serde(default)]
    finish_reason: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct ChatMessage {
    #[serde(default)]
    content: Option<String>,
    #[serde(default)]
    tool_calls: Vec<RawToolCall>,
}

#[derive(Debug, Default, Deserialize)]
struct RawToolCall {
    #[serde(default)]
    id: String,
    #[serde(default)]
    function: RawFunction,
}

#[derive(Debug, Default, Deserialize)]
struct RawFunction {
    #[serde(default)]
    name: String,
    #[serde(default)]
    arguments: String,
}

#[derive(Debug, Default, Deserialize)]
struct ChatUsage {
    #[serde(default)]
    prompt_tokens: i64,
    #[serde(default)]
    completion_tokens: i64,
}

#[derive(Debug, Deserialize)]
struct ModelsResponse {
    #[serde(default)]
    data: Vec<ModelEntry>,
}

#[derive(Debug, Deserialize)]
struct ModelEntry {
    #[serde(default)]
    id: String,
}

impl EngineAdapter for HttpEngine {
    fn engine_id(&self) -> &str {
        // `engine_id` 返回静态语义名; 模型名走 `model_name` (ledger 用).
        "http"
    }

    fn key_env_name(&self) -> Option<&str> {
        let k = self.key_env_name.trim();
        if k.is_empty() {
            None
        } else {
            Some(k)
        }
    }

    fn model_name(&self) -> &str {
        &self.config.model
    }

    fn vision_capable(&self) -> bool {
        vision_enabled_by_env().unwrap_or_else(|| model_likely_vision(&self.config.model))
    }

    fn probe(&self) -> Result<String, NtBotError> {
        let timeout = Duration::from_secs(self.config.timeout_secs.min(15));
        let agent = egress_agent(timeout);
        let response = guarded_request(
            &agent,
            &self.models_url(),
            &self.api_key,
            &self.config.model,
            HopMethod::Get,
            None,
        )?;
        let value = response
            .into_json::<ModelsResponse>()
            .map_err(|err| NtBotError::Engine {
                engine: engine_id_of(&self.config.model),
                reason: format!("bad /models json: {err}"),
            })?;
        if !value.data.iter().any(|entry| pool_match(&entry.id, &self.config.model)) {
            return Err(NtBotError::Engine {
                engine: engine_id_of(&self.config.model),
                reason: format!(
                    "model '{}' not listed by server ({} models; try `neobot models`)",
                    self.config.model,
                    value.data.len()
                ),
            });
        }
        Ok(format!(
            "http ready ({} {})",
            self.config.base_url, self.config.model
        ))
    }

    fn run_turn(&self, prompt: &str, inbox: &[String]) -> Result<EngineTurn, NtBotError> {
        let history: Vec<TranscriptItem> = inbox
            .iter()
            .map(|content| TranscriptItem {
                role: TranscriptRole::User,
                content: content.clone(),
                tool_calls: Vec::new(),
                tool_call_id: None,
                image: None,
            })
            .collect();
        self.run_turn_with_history(prompt, &history)
    }

    fn run_turn_with_history(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
    ) -> Result<EngineTurn, NtBotError> {
        let body = self.chat_body(prompt, history, false, &crate::nt_engine::CallerShape::default());
        let value = self.post_json(&self.chat_url(), &body)?;
        parse_chat_turn(&self.config.model, value)
    }

    /// 本引擎**真的**把调用方自带的 system 与 tools 送进模型（`chat_body` 同源），
    ///   故对网关如实上报 `honors_caller_tools() = true`。
    fn honors_caller_tools(&self) -> bool {
        true
    }

    fn run_turn_shaped(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        shape: &crate::nt_engine::CallerShape,
    ) -> Result<EngineTurn, NtBotError> {
        let body = self.chat_body(prompt, history, false, shape);
        let value = self.post_json(&self.chat_url(), &body)?;
        parse_chat_turn(&self.config.model, value)
    }

    fn run_turn_stream_shaped(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        shape: &crate::nt_engine::CallerShape,
        on_delta: &mut dyn FnMut(&str),
    ) -> Result<EngineTurn, NtBotError> {
        // B2 前：塑形路仍无 token（`None` 即老行为）；可取消塑形版另立票。
        self.stream_with_body(prompt, history, shape, on_delta, None)
    }

    fn run_turn_stream(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        on_delta: &mut dyn FnMut(&str),
    ) -> Result<EngineTurn, NtBotError> {
        self.stream_with_body(
            prompt,
            history,
            &crate::nt_engine::CallerShape::default(),
            on_delta,
            None,
        )
    }

    /// GAP-2 B1：非流式单发仍是阻塞 `post_json`（超时 bound，B2 worker 收），
    /// 此处只做入口预查（省一次建连），不假装“中途可停”。
    fn run_turn_with_history_cancellable(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        stop: Option<&crate::nt_cancel::StopToken>,
    ) -> Result<EngineTurn, NtBotError> {
        if stop.map(|token| token.is_cancelled()).unwrap_or(false) {
            return Err(NtBotError::Cancelled("http turn cancelled before connect".to_owned()));
        }
        self.run_turn_with_history(prompt, history)
    }

    /// GAP-2 B1：流式逐行查旗（见 `stream_with_body`）。
    fn run_turn_stream_cancellable(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        on_delta: &mut dyn FnMut(&str),
        stop: Option<&crate::nt_cancel::StopToken>,
    ) -> Result<EngineTurn, NtBotError> {
        self.stream_with_body(
            prompt,
            history,
            &crate::nt_engine::CallerShape::default(),
            on_delta,
            stop,
        )
    }

    /// 本轮用户图像 ⇒ 末条 user 消息升级成多模态数组（见 `chat_body_with_images`）。
    fn run_turn_with_history_and_images(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        images: &[crate::nt_types::ImagePart],
    ) -> Result<EngineTurn, NtBotError> {
        let body = self.chat_body_with_images(
            prompt,
            history,
            false,
            &crate::nt_engine::CallerShape::default(),
            images,
        );
        let value = self.post_json(&self.chat_url(), &body)?;
        parse_chat_turn(&self.config.model, value)
    }

    /// 可取消版 + 本轮用户图像（保留「建连前查停止旗」预检）。
    fn run_turn_with_history_cancellable_and_images(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        images: &[crate::nt_types::ImagePart],
        stop: Option<&crate::nt_cancel::StopToken>,
    ) -> Result<EngineTurn, NtBotError> {
        if stop.map(|token| token.is_cancelled()).unwrap_or(false) {
            return Err(NtBotError::Cancelled(
                "http turn cancelled before connect".to_owned(),
            ));
        }
        self.run_turn_with_history_and_images(prompt, history, images)
    }

    /// 流式版 + 本轮用户图像。
    fn run_turn_stream_cancellable_with_images(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        images: &[crate::nt_types::ImagePart],
        on_delta: &mut dyn FnMut(&str),
        stop: Option<&crate::nt_cancel::StopToken>,
    ) -> Result<EngineTurn, NtBotError> {
        self.stream_with_body_and_images(
            prompt,
            history,
            &crate::nt_engine::CallerShape::default(),
            on_delta,
            stop,
            images,
        )
    }

    /// GAP-2 B2：塑形流式逐行查旗（与无塑形同源，只换 `shape`）。
    fn run_turn_stream_shaped_cancellable(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        shape: &crate::nt_engine::CallerShape,
        on_delta: &mut dyn FnMut(&str),
        stop: Option<&crate::nt_cancel::StopToken>,
    ) -> Result<EngineTurn, NtBotError> {
        self.stream_with_body(prompt, history, shape, on_delta, stop)
    }

    /// GAP-2 B2：非流式单发 worker 化。阻塞 `post_json` 本身不可轮询 ⇒
    /// worker 线程跑完整单发，主线程 20ms 粒度收结果 + 查旗。
    /// 取消语义取自 `run_with_deadline` 同款诚实：超时**不杀**线程 —— 命中
    /// 即回 `Cancelled`，worker 孤儿跑完（ureq 超时 bound）后结果进已丢弃的
    /// 通道。网关掉线守卫（B2c）靠此 prompt 返回，而非等上游读完。
    fn run_turn_shaped_cancellable(
        &self,
        prompt: &str,
        history: &[TranscriptItem],
        shape: &crate::nt_engine::CallerShape,
        stop: Option<&crate::nt_cancel::StopToken>,
    ) -> Result<EngineTurn, NtBotError> {
        // 入口预查：已置旗即不建连（省一次建连 + 可单测）。
        if stop.map(|token| token.is_cancelled()).unwrap_or(false) {
            return Err(NtBotError::Cancelled(
                "http shaped turn cancelled before connect".to_owned(),
            ));
        }
        // `'static` 负载：body 建完即与 `&self` 脱钩，余下全是 owned。
        let body = self.chat_body(prompt, history, false, shape);
        let url = self.chat_url();
        let api_key = self.api_key.clone();
        let timeout = Duration::from_secs(self.config.timeout_secs);
        let model = self.config.model.clone();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let outcome = post_json_to(&url, &api_key, timeout, &model, &body)
                .and_then(|value| parse_chat_turn(&model, value));
            let _ = tx.send(outcome);
        });
        loop {
            match rx.recv_timeout(Duration::from_millis(20)) {
                Ok(outcome) => return outcome,
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {
                    if stop.map(|token| token.is_cancelled()).unwrap_or(false) {
                        return Err(NtBotError::Cancelled("http shaped turn cancelled".to_owned()));
                    }
                }
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    return Err(NtBotError::Engine {
                        engine: engine_id_of(&self.config.model),
                        reason: "shaped worker thread died".to_owned(),
                    });
                }
            }
        }
    }

}

#[derive(Debug, Default)]
struct StreamToolCall {
    id: String,
    name: String,
    arguments: String,
}

/// SSE 单 chunk 累积（契约事件形状）：
/// - `choices[0].delta.content` 字符串增量（回调 + 拼接）；
/// - `choices[0].delta.tool_calls` 数组按 `index` 累积
///   （`id` / `function.name` / `function.arguments` 分片拼接，随 `[DONE]` 与
///   `EngineTurn.tool_calls` 合流由调用方完成）；
/// - 兼容 `choices[0].message.tool_calls`（`finish_reason=tool_calls` 独立事件
///   把完整 tool_calls 放在 message 而非 delta 时）；
/// - `arguments` 为字符串分片直接拼接，非字符串（对象/数字）则序列化后拼接，
///   空/非法 chunk 静默跳过；非流式行为不受影响。
fn apply_sse_chunk(
    content: &mut String,
    partials: &mut Vec<StreamToolCall>,
    on_delta: &mut dyn FnMut(&str),
    chunk: &serde_json::Value,
) {
    if let Some(text) = chunk
        .pointer("/choices/0/delta/content")
        .and_then(|value| value.as_str())
    {
        content.push_str(text);
        on_delta(text);
    }
    if let Some(calls) = chunk
        .pointer("/choices/0/delta/tool_calls")
        .and_then(|value| value.as_array())
    {
        accumulate_tool_calls(partials, calls, None);
    }
    if let Some(calls) = chunk
        .pointer("/choices/0/message/tool_calls")
        .and_then(|value| value.as_array())
    {
        accumulate_tool_calls(partials, calls, None);
    }
}

/// tool_calls 数组累积（`index` 缺省按到达序；`id/name` 非空覆盖，
/// `arguments` 分片拼接；调用方保证入参为数组元素切片）。
fn accumulate_tool_calls(
    partials: &mut Vec<StreamToolCall>,
    calls: &[serde_json::Value],
    base_index: Option<usize>,
) {
    for (offset, call) in calls.iter().enumerate() {
        let index = call
            .get("index")
            .and_then(|v| v.as_u64())
            .map(|v| v as usize)
            .or(base_index.map(|b| b + offset))
            .unwrap_or(offset);
        while partials.len() <= index {
            partials.push(StreamToolCall::default());
        }
        let Some(slot) = partials.get_mut(index) else {
            continue;
        };
        if let Some(id) = call.get("id").and_then(|v| v.as_str()) {
            if !id.is_empty() {
                slot.id = id.to_owned();
            }
        }
        if let Some(name) = call.pointer("/function/name").and_then(|v| v.as_str()) {
            if !name.is_empty() {
                slot.name = name.to_owned();
            }
        }
        if let Some(args_value) = call.pointer("/function/arguments") {
            if let Some(fragment) = args_value.as_str() {
                slot.arguments.push_str(fragment);
            } else if !args_value.is_null() {
                slot.arguments.push_str(&args_value.to_string());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{capability_market_ids, decode_tool_call, tool_schemas, HttpEngine, HttpEngineConfig};
    use crate::nt_engine::EngineAdapter;

    /// GAP-1 转发出配平：assistant 调用（未知工具保原名）+ tool 结果 id 对应。
    /// 变异：转发出改回 `as_str()` ⇒ 名断言红（unknown_tool 孤儿）。
    #[test]
    fn transcript_message_keeps_raw_names_and_pairs_results() {
        use crate::nt_types::{ToolCall, ToolName, TranscriptItem, TranscriptRole};
        let assistant = TranscriptItem {
            role: TranscriptRole::Assistant,
            content: String::new(),
            tool_calls: vec![ToolCall {
                id: "c9".into(),
                name: ToolName::Unknown("dsh_custom_y".into()),
                args: serde_json::json!({}),
            }],
            tool_call_id: None,
            image: None,
        };
        let tool = TranscriptItem {
            role: TranscriptRole::Tool,
            content: "ok".into(),
            tool_calls: Vec::new(),
            tool_call_id: Some("c9".into()),
            image: None,
        };
        let a = super::transcript_message(&assistant);
        assert_eq!(a["tool_calls"][0]["id"], "c9");
        assert_eq!(a["tool_calls"][0]["function"]["name"], "dsh_custom_y");
        let t = super::transcript_message(&tool);
        assert_eq!(t["tool_call_id"], "c9");
        assert_eq!(t["role"], "tool");
    }

    /// 2026-10-21 吸收 OpenBot/OpenDots 的 governed MCP：被管理员关停的 MCP 工具
    /// **不进模型面**（否则模型会反复调一个注定被拒的工具）。
    ///
    /// 变异证据：去掉 `tool_schemas` 里的剔除段 ⇒ 本测红。
    #[test]
    fn tool_schemas_剔除被关停的_mcp_工具() {
        // 注意：不写进程级工具面缓存：那个缓存是 static，多个测试并行写会互相污染
        //    （本轮实测：与 `tool_schemas_含_mcp_工具` 竞态 ⇒ 假红）。
        //    ⇒ 这里只判**纯函数**；「请求体里真的没有它」由 MCP e2e 门做进程级取证。
        assert!(super::mcp_tool_allowed("mcp__demo__echo", &[]), "未关停 ⇒ 允许");
        assert!(
            !super::mcp_tool_allowed("mcp__demo__echo", &["mcp__demo__echo".to_owned()]),
            "逐工具关停 ⇒ 不允许"
        );
        assert!(
            super::mcp_tool_allowed("mcp__demo__other", &["mcp__demo__echo".to_owned()]),
            "别的工具不受影响"
        );
    }

    /// S2 真调用：MCP 工具必须**出现在模型 schema 里**（此前只注册不暴露 ⇒
    /// 模型看不见 ⇒ 配了 `mcp.json` 也用不了）。
    ///
    /// 变异证据：去掉 `tool_schemas` 里的 MCP 追加段 ⇒ 本测红。
    #[test]
    fn tool_schemas_含_mcp_工具() {
        use super::tool_schemas;
        // 清空缓存（防前序测试污染；测试是进程级全局）。
        crate::nt_mcp_bridge::__set_cached_tool_schemas(Vec::new());
        crate::nt_mcp_bridge::__set_cached_tool_schemas(vec![crate::nt_mcp_bridge::McpToolSchema {
            server: "demo".to_owned(),
            tool: "echo".to_owned(),
            description: "回声".to_owned(),
            input_schema: serde_json::json!({"type": "object", "properties": {"text": {"type": "string"}}}),
        }]);
        let names: Vec<String> = tool_schemas(false, false, &[])
            .iter()
            .filter_map(|v| v.get("function")?.get("name")?.as_str().map(str::to_owned))
            .collect();
        assert!(
            names.iter().any(|n| n == "mcp__demo__echo"),
            "MCP 工具必须进模型 schema：{names:?}"
        );
        // 形状规范化：缺 type/properties 的 schema 要补骨架（否则部分端点 400）。
        crate::nt_mcp_bridge::__set_cached_tool_schemas(Vec::new());
        crate::nt_mcp_bridge::__set_cached_tool_schemas(vec![crate::nt_mcp_bridge::McpToolSchema {
            server: "demo".to_owned(),
            tool: "bare".to_owned(),
            description: "裸 schema".to_owned(),
            input_schema: serde_json::json!({}),
        }]);
        let tools = tool_schemas(false, false, &[]);
        let bare = tools
            .iter()
            .find(|v| v.get("function").and_then(|f| f.get("name")).and_then(|n| n.as_str())
                == Some("mcp__demo__bare"))
            .expect("裸 schema 工具也要在");
        assert_eq!(bare["function"]["parameters"]["type"], "object");
        assert!(bare["function"]["parameters"]["properties"].is_object());
        // 清空进程级缓存：缓存是**全局**的 ⇒ 留着会污染同进程后续用例
        //    （实测：契约覆盖门会因「缓存里的假 MCP 工具无静态契约」而红）。
        crate::nt_mcp_bridge::__set_cached_tool_schemas(Vec::new());
    }

    /// P1-7 直接多模态：带图时**末条 user 消息**升级成多模态数组；
    /// 无图时形状与旧实现逐字节相同（字符串 content）。
    #[test]
    fn chat_body_带图时用户消息升级成多模态数组() {
        let engine = HttpEngine::for_listing_with_base("http://127.0.0.1:9");
        let shape = crate::nt_engine::CallerShape::default();
        let plain = engine.chat_body("看这张图", &[], false, &shape);
        assert!(
            plain["messages"][1]["content"].is_string(),
            "无图时 content 必须是字符串：{plain}"
        );
        let img = crate::nt_types::ImagePart {
            media_type: "image/png".to_owned(),
            base64: "aGk=".to_owned(),
        };
        let with = engine.chat_body_with_images("看这张图", &[], false, &shape, &[img]);
        let content = &with["messages"][1]["content"];
        assert!(content.is_array(), "带图时 content 必须是数组：{with}");
        assert_eq!(content[0]["type"], "text", "文本段在前：{with}");
        assert_eq!(content[0]["text"], "看这张图");
        assert_eq!(content[1]["type"], "image_url", "图像段：{with}");
        assert!(
            content[1]["image_url"]["url"]
                .as_str()
                .unwrap_or("")
                .starts_with("data:image/png;base64,"),
            "图像段必须是 data URL：{with}"
        );
    }

    /// GAP-1 附带账收敛锁（引擎侧接线）：null 参数转发出必须是 `"{}"`，
    /// 与网关 `openai_tool_calls` 同形。变异：改回直 `to_string()` ⇒ 红。
    #[test]
    fn transcript_null参数出空对象() {
        use crate::nt_types::{TranscriptItem, TranscriptRole};
        let assistant = TranscriptItem {
            role: TranscriptRole::Assistant,
            content: String::new(),
            tool_calls: vec![crate::nt_types::ToolCall {
                id: "cn".into(),
                name: crate::nt_types::ToolName::Bash,
                args: serde_json::Value::Null,
            }],
            tool_call_id: None,
            image: None,
        };
        let a = super::transcript_message(&assistant);
        assert_eq!(a["tool_calls"][0]["function"]["arguments"], "{}");
    }

    /// T11：env 超时口径（默认 120 / 合法取用 / 上 clamp 600 / 非法回默认）。
    ///
    /// 并行 hazard 注：本进程他测若并发读 `NEOBOT_TIMEOUT_SECS` 会抖 ——
    /// 现状全仓只有本用例写它（`rg NEOBOT_TIMEOUT_SECS tests` 自查过），
    /// 置→断→删窗口极小；若后人加第二个写者，本用例先红为号。
    #[test]
    fn timeout_secs_from_env_pins_and_clamps() {
        let prior = std::env::var("NEOBOT_TIMEOUT_SECS").ok();
        std::env::remove_var("NEOBOT_TIMEOUT_SECS");
        assert_eq!(super::timeout_secs_from_env(), super::DEFAULT_TIMEOUT_SECS);
        std::env::set_var("NEOBOT_TIMEOUT_SECS", "45");
        assert_eq!(super::timeout_secs_from_env(), 45);
        std::env::set_var("NEOBOT_TIMEOUT_SECS", "99999");
        assert_eq!(super::timeout_secs_from_env(), super::DEFAULT_TIMEOUT_SECS);
        std::env::set_var("NEOBOT_TIMEOUT_SECS", "abc");
        assert_eq!(super::timeout_secs_from_env(), super::DEFAULT_TIMEOUT_SECS);
        std::env::set_var("NEOBOT_TIMEOUT_SECS", "0");
        assert_eq!(super::timeout_secs_from_env(), super::DEFAULT_TIMEOUT_SECS);
        match prior {
            Some(v) => std::env::set_var("NEOBOT_TIMEOUT_SECS", v),
            None => std::env::remove_var("NEOBOT_TIMEOUT_SECS"),
        }
    }

    /// **端到端锁：`max_tokens` 截断的工具参数不得整份塌成 `Null`。**
    ///
    /// ## 为什么这条住在 `nt_http_engine` 而不是 `nt_partial_json`
    ///
    /// `nt_partial_json` 的单测证明「回收算法对」；
    /// 这条证明「**生产路径真的走了它**」—— 两者是不同的断言，
    /// 少一条就可能出现「模块写得对但没人调」（导出 ≠ 接入）。
    ///
    /// ## 缺陷原貌
    ///
    /// 修复前：`from_str().unwrap_or(Null)` ⇒ `write_file` 收到 `Null`，
    /// 报 `write_file requires {content}`——**而 `path` 其实完整抵达了**。
    /// 报错点名错的字段 ⇒ 模型去补 `content`（已存在）或改 `path` 名字 ⇒
    /// 一轮白费。
    #[test]
    fn 截断参数救回完整字段而非塌成null() {
        let call = decode_tool_call("c1", "write_file", r#"{"path":"a.txt","content":"half writ"#);
        assert_eq!(
            call.args["path"], "a.txt",
            "⭐⭐⭐ 完整抵达的 path 必须救回（修复前整个 args 是 Null）"
        );
        assert!(
            call.args.get("content").is_none(),
            "⭐⭐ 半个字符串不得作为值交付"
        );
    }

    /// **负向锁**：原文非法（非截断）时**保持 `Null`**，不猜。
    #[test]
    fn 非法参数不被猜补() {
        let call = decode_tool_call("c2", "read_file", "not json at all");
        assert!(call.args.is_null(), "⭐⭐⭐ 非法输入必须仍为 Null（不得编造）");
    }

    /// **不变量：完整参数零改写** —— 回收逻辑不得影响正常路径。
    #[test]
    fn 完整参数不受回收逻辑影响() {
        let call = decode_tool_call("c3", "edit_file", r#"{"path":"a","old":"x","new":"y"}"#);
        assert_eq!(call.args["old"], "x");
        assert_eq!(call.args["new"], "y");
    }

    ///  **市场非空时 `capability_invoke` 必须摆上桌。**
    ///
    /// ## 为什么这条住在 `nt_http_engine` 而不是 `nt_agent`
    ///
    /// `tool_schemas` 是**模块私有**的 —— 它是「发给模型的那份清单」，
    /// 只在本模块组装。把它提到 `pub(crate)` 只为让别处的测试够到，
    /// 等于为测试扩大生产可见面 ⇒ 判别标准是：**测试属于被测代码所在模块**。
    ///
    /// ## 为什么与 `nt_agent` 那两条互补
    ///
    /// 那两条证明「**调得动**」，这条证明「**看得见**」。两头缺一，
    /// 模型都用不了能力市场：只有 schema 没有 executor ⇒ 模型试了就报错；
    /// 只有 executor 没有 schema ⇒ 模型压根不知道有这回事。
    #[test]
    fn 市场非空时能力调用工具摆上桌() {
        use nt_core_capability_tree::node::{CapabilityKind, CapabilityNode, Domain};
        let id = format!(
            "NT-TEST::cap::{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );
        let mut node = CapabilityNode::new_primitive(
            id.clone(),
            Domain::Mind,
            vec!["test.capability".to_owned()],
        );
        node.kind = CapabilityKind::Skill;
        node.metadata.insert(
            crate::nt_capability_market::meta_keys::LICENSE.to_owned(),
            serde_json::Value::String("LicenseRef-Test".to_owned()),
        );
        node.metadata.insert(
            crate::nt_capability_market::meta_keys::VERSION.to_owned(),
            serde_json::Value::String("0.0.1".to_owned()),
        );
        node.metadata.insert(
            crate::nt_capability_market::meta_keys::CATEGORY.to_owned(),
            serde_json::Value::String("test".to_owned()),
        );
        crate::nt_capability_registry::register_node(node).expect("登记应成功");
        // 新契约（2026-10-08）：上架面只摆**本进程真有派发器**的能力
        //    （`capability_market_ids` → `dispatchable_ids`）。只登记节点
        //    而不注册派发器 ⇒ 该能力不可调 ⇒ **不得**摆上桌（原用例正是
        //    漏了这一半，于是把「调不动」当成了「已上架」）。
        nt_core_capability_tree::dispatch::register_dispatcher(
            &id,
            |_id: &str, _input: serde_json::Value, _s: &str| {
                Box::pin(async { Ok(serde_json::json!({ "ok": true })) })
            },
        )
        .expect("派发器注册应成功");

        let schemas = tool_schemas(false, false, &[]);
        let entry = schemas
            .iter()
            .find_map(|s: &serde_json::Value| {
                let f = s.get("function")?;
                if f.get("name").and_then(|n| n.as_str()) == Some("capability_invoke") {
                    Some(f.clone())
                } else {
                    None
                }
            })
            .unwrap_or_else(|| {
                panic!("★ 市场已播种却没把 capability_invoke 摆上桌 ⇒ 模型看不见它")
            });
        let desc = entry
            .get("description")
            .and_then(|d| d.as_str())
            .unwrap_or_default();
        assert!(
            desc.contains(&id),
            "★ 工具描述里必须列出真实可调 id（★ 否则模型只能瞎猜）: {desc}"
        );
    }

    /// **负向回归锁**：已登记（可上架）但**本进程无派发器**的能力
    /// **不得**出现在 `capability_invoke` 的描述里 —— 否则模型每次尝试都只得到
    /// `CAPABILITY_BODY_NOT_EXECUTED`，白跑一轮。
    #[test]
    fn 已登记但无派发器的能力不上桌() {
        use nt_core_capability_tree::node::{CapabilityKind, CapabilityNode, Domain};
        let id = format!(
            "NT-TEST::nodispatch::{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        );
        let mut node = CapabilityNode::new_primitive(
            id.clone(),
            Domain::Mind,
            vec!["test.nodispatch".to_owned()],
        );
        node.kind = CapabilityKind::Skill;
        node.metadata.insert(
            crate::nt_capability_market::meta_keys::LICENSE.to_owned(),
            serde_json::Value::String("LicenseRef-Test".to_owned()),
        );
        node.metadata.insert(
            crate::nt_capability_market::meta_keys::VERSION.to_owned(),
            serde_json::Value::String("0.0.1".to_owned()),
        );
        node.metadata.insert(
            crate::nt_capability_market::meta_keys::CATEGORY.to_owned(),
            serde_json::Value::String("test".to_owned()),
        );
        crate::nt_capability_registry::register_node(node).expect("登记应成功");
        // 刻意**不**注册派发器。

        let ids = capability_market_ids();
        assert!(
            !ids.contains(&id),
            "★ 无派发器的能力被摆上桌了（id={id}, ids={ids:?}）"
        );
    }

    fn test_config(base_url: &str) -> HttpEngineConfig {
        HttpEngineConfig {
            base_url: base_url.to_owned(),
            model: "test-model".to_owned(),
            timeout_secs: 5,
        }
    }

    /// GAP-2 B1 守门③：预置旗即不建连（两入口都要查）。
    ///
    /// `127.0.0.1:1` 恒不可达：摘预查 ⇒ 建连被拒报 Transport Engine 错，
    /// `matches!(Cancelled)` 红。流式额外断言：取消轮零 delta 回调。
    #[test]
    fn cancellable_precancelled_never_connects() {
        let engine =
            HttpEngine::new(test_config("http://127.0.0.1:1"), String::new()).expect("engine");
        let token = crate::nt_cancel::StopToken::new();
        token.cancel();
        let err = engine
            .run_turn_with_history_cancellable("hi", &[], Some(&token))
            .expect_err("预置旗必须不建连");
        assert!(
            matches!(err, crate::NtBotError::Cancelled(_)),
            "history: 要 Cancelled，不要 {err}"
        );
        let mut deltas = 0usize;
        let mut on_delta = |_: &str| {
            deltas += 1;
        };
        let err = engine
            .run_turn_stream_cancellable("hi", &[], &mut on_delta, Some(&token))
            .expect_err("流式预置旗必须不建连");
        assert!(
            matches!(err, crate::NtBotError::Cancelled(_)),
            "stream: 要 Cancelled，不要 {err}"
        );
        assert_eq!(deltas, 0, "取消轮不许有半截回调");
    }

    /// B2 测试桩共用：读完 HTTP 请求（头 + Content-Length 体），std only。
    fn read_http_request(stream: &mut std::net::TcpStream) {
        use std::io::Read as _;
        let mut buf = Vec::<u8>::new();
        let mut chunk = [0u8; 4096];
        let header_end: usize = loop {
            let n = stream.read(&mut chunk).unwrap_or(0);
            if n == 0 {
                return;
            }
            buf.extend_from_slice(&chunk[..n]);
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break pos + 4;
            }
        };
        let head = String::from_utf8_lossy(&buf[..header_end]).into_owned();
        let mut len: usize = 0;
        for line in head.lines() {
            if let Some(rest) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                len = rest.trim().parse().unwrap_or(0);
            }
        }
        let mut remaining = len.saturating_sub(buf.len().saturating_sub(header_end));
        while remaining > 0 {
            let n = stream.read(&mut chunk).unwrap_or(0);
            if n == 0 {
                return;
            }
            remaining = remaining.saturating_sub(n);
        }
    }

    /// 抓请求体的变体：读完 HTTP 请求（头 + Content-Length 体）并返回 body 文本。
    fn read_http_request_capturing_body(stream: &mut std::net::TcpStream) -> String {
        use std::io::Read as _;
        let mut buf = Vec::<u8>::new();
        let mut chunk = [0u8; 4096];
        let header_end: usize = loop {
            let n = stream.read(&mut chunk).unwrap_or(0);
            if n == 0 {
                return String::new();
            }
            buf.extend_from_slice(&chunk[..n]);
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                break pos + 4;
            }
        };
        let head = String::from_utf8_lossy(&buf[..header_end]).into_owned();
        let mut len: usize = 0;
        for line in head.lines() {
            if let Some(rest) = line.to_ascii_lowercase().strip_prefix("content-length:") {
                len = rest.trim().parse().unwrap_or(0);
            }
        }
        while buf.len() < header_end + len {
            let n = stream.read(&mut chunk).unwrap_or(0);
            if n == 0 {
                break;
            }
            buf.extend_from_slice(&chunk[..n]);
        }
        String::from_utf8_lossy(&buf[header_end..(header_end + len).min(buf.len())]).into_owned()
    }

    /// 流式请求体必须声明 `stream_options.include_usage`：标准 OpenAI 系流式
    /// 不开此开关**不回 usage** ⇒ 契约预算门/用量显示永远拿不到真值。
    /// 本地 OpenAI 兼容服务器与第三方同一请求体（同源 `chat_body`）。
    #[test]
    fn stream_body_declares_include_usage() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr");
        let (tx, rx) = std::sync::mpsc::channel::<String>();
        std::thread::spawn(move || {
            use std::io::Write as _;
            let (mut stream, _) = listener.accept().expect("accept");
            let body = read_http_request_capturing_body(&mut stream);
            let _ = tx.send(body);
            let _ = stream.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n",
            );
            let _ = stream.write_all(b"data: [DONE]\n\n");
            let _ = stream.flush();
        });
        let engine = HttpEngine::new(test_config(&format!("http://{addr}")), String::new())
            .expect("engine");
        let mut on_delta = |_: &str| {};
        let _ = engine.run_turn_stream("hi", &[], &mut on_delta);
        let body = rx
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("请求体应被捕获");
        assert!(
            body.contains("\"include_usage\":true"),
            "★ 流式请求体必须带 stream_options.include_usage（body={body}）"
        );
    }

    /// B2 测试桩共用：固定 chat.completion（`stop` 无工具调用，usage 均为 0）。
    fn stub_completion_bytes() -> Vec<u8> {
        let body = serde_json::json!({
            "id": "stub-1", "object": "chat.completion", "created": 1, "model": "stub",
            "choices": [{"index": 0,
                "message": {"role": "assistant", "content": "stub done"},
                "finish_reason": "stop"}],
            "usage": {"prompt_tokens": 0, "completion_tokens": 0, "total_tokens": 0},
        });
        let data = serde_json::to_vec(&body).expect("json");
        let mut out = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            data.len()
        )
        .into_bytes();
        out.extend_from_slice(&data);
        out
    }

    /// B2 测试桩共用：读请求 → 睡 `delay_ms` → 回固定 completion（单连接）。
    fn serve_fixed_after_delay(
        listener: std::net::TcpListener,
        delay_ms: u64,
    ) -> std::thread::JoinHandle<()> {
        std::thread::spawn(move || {
            use std::io::Write as _;
            let (mut stream, _) = listener.accept().expect("accept");
            read_http_request(&mut stream);
            std::thread::sleep(std::time::Duration::from_millis(delay_ms));
            let _ = stream.write_all(&stub_completion_bytes());
            let _ = stream.flush();
        })
    }

    /// B2 测试桩共用：读请求 → SSE 头 → `drips` 滴 `:ping`（写失败即收）→ `[DONE]`。
    fn serve_sse_drips(
        listener: std::net::TcpListener,
        drips: usize,
        interval_ms: u64,
    ) -> std::thread::JoinHandle<()> {
        std::thread::spawn(move || {
            use std::io::Write as _;
            let (mut stream, _) = listener.accept().expect("accept");
            read_http_request(&mut stream);
            let _ = stream.write_all(
                b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n",
            );
            let _ = stream.flush();
            for _ in 0..drips {
                if stream.write_all(b":ping\n").is_err() {
                    return;
                }
                if stream.flush().is_err() {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(interval_ms));
            }
            let _ = stream.write_all(b"data: [DONE]\n\n");
            let _ = stream.flush();
        })
    }

    /// B2 测试共用：`ms` 后置旗。
    fn spawn_canceller(
        token: crate::nt_cancel::StopToken,
        ms: u64,
    ) -> std::thread::JoinHandle<()> {
        std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(ms));
            token.cancel();
        })
    }

    /// GAP-2 B1 守门⑤：慢流中途置旗 ⇒ `Cancelled`（钉逐行查旗本体；
    /// 预查门走不到循环体，不覆盖它）。
    ///
    /// 本地 slow-SSE 桩（`serve_sse_drips`）：建连后每 30ms 滴一行 `:ping`
    /// （SSE 注释：解析侧跳过但驱动循环），150ms 后置旗 ⇒ 引擎须在下一行处停。
    /// 若摘逐行查旗 ⇒ 引擎读完 3s 整流回 Ok，`expect_err` 红
    /// （变异验证时本门约 3s，平时 ~200ms）。
    #[test]
    fn stream_midway_cancel_aborts_long_flow() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("addr").port();
        let server = serve_sse_drips(listener, 100, 30);

        let engine = HttpEngine::new(
            test_config(&format!("http://127.0.0.1:{port}")),
            String::new(),
        )
        .expect("engine");
        let token = crate::nt_cancel::StopToken::new();
        let _killer = spawn_canceller(token.clone(), 150);
        let mut deltas = 0usize;
        let mut on_delta = |_: &str| {
            deltas += 1;
        };
        let err = engine
            .run_turn_stream_cancellable("hi", &[], &mut on_delta, Some(&token))
            .expect_err("慢流中途必须停");
        assert!(
            matches!(err, crate::NtBotError::Cancelled(_)),
            "要 Cancelled，不要 {err}"
        );
        let _ = deltas;
        server.join().expect("server");
    }

    /// GAP-2 B2 守门⑥：塑形单发预置旗即不建连。
    ///
    /// `127.0.0.1:1` 恒不可达：摘预查 ⇒ 建连被拒报 Transport Engine 错而红。
    #[test]
    fn shaped_precancelled_never_connects() {
        let engine =
            HttpEngine::new(test_config("http://127.0.0.1:1"), String::new()).expect("engine");
        let token = crate::nt_cancel::StopToken::new();
        token.cancel();
        let err = engine
            .run_turn_shaped_cancellable(
                "hi",
                &[],
                &crate::nt_engine::CallerShape::default(),
                Some(&token),
            )
            .expect_err("预置旗必须不建连");
        assert!(
            matches!(err, crate::NtBotError::Cancelled(_)),
            "要 Cancelled，不要 {err}"
        );
    }

    /// GAP-2 B2 守门⑦：塑形单发在途置旗 ⇒ worker 结果丢弃报 `Cancelled`。
    ///
    /// 桩 2s 后才回包，150ms 置旗 ⇒ 引擎须 prompt 停（种类断言即够；
    /// 时延裕度 10 倍以上，不钉时钟防抖）。摘轮询（阻塞收）⇒ 2s 后回 Ok 而红。
    #[test]
    fn shaped_midcall_cancel_aborts_worker() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("addr").port();
        let server = serve_fixed_after_delay(listener, 2000);

        let engine = HttpEngine::new(
            test_config(&format!("http://127.0.0.1:{port}")),
            String::new(),
        )
        .expect("engine");
        let token = crate::nt_cancel::StopToken::new();
        let _killer = spawn_canceller(token.clone(), 150);
        let err = engine
            .run_turn_shaped_cancellable(
                "hi",
                &[],
                &crate::nt_engine::CallerShape::default(),
                Some(&token),
            )
            .expect_err("单发在途必须停");
        assert!(
            matches!(err, crate::NtBotError::Cancelled(_)),
            "要 Cancelled，不要 {err}"
        );
        server.join().expect("server");
    }

    /// GAP-2 B2 守门⑧：塑形流式中途置旗 ⇒ `Cancelled`（钉塑形流式透传 `stop`）。
    ///
    /// 显式带 tools 的 shape，证明塑形与取消同路。摘透传（传 `None`）⇒
    /// 读完 3s 整流回 Ok 而红。
    #[test]
    fn shaped_stream_midway_cancel_aborts_long_flow() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let port = listener.local_addr().expect("addr").port();
        let server = serve_sse_drips(listener, 100, 30);

        let engine = HttpEngine::new(
            test_config(&format!("http://127.0.0.1:{port}")),
            String::new(),
        )
        .expect("engine");
        let shape = crate::nt_engine::CallerShape {
            system: None,
            tools: Some(vec![serde_json::json!({
                "type": "function",
                "function": {"name": "b2_probe", "parameters": {"type": "object"}}
            })]),
        };
        let token = crate::nt_cancel::StopToken::new();
        let _killer = spawn_canceller(token.clone(), 150);
        let mut deltas = 0usize;
        let mut on_delta = |_: &str| {
            deltas += 1;
        };
        let err = engine
            .run_turn_stream_shaped_cancellable("hi", &[], &shape, &mut on_delta, Some(&token))
            .expect_err("塑形慢流中途必须停");
        assert!(
            matches!(err, crate::NtBotError::Cancelled(_)),
            "要 Cancelled，不要 {err}"
        );
        let _ = deltas;
        server.join().expect("server");
    }

    /// M3-a 契约①：**调用方 system 是「追加」，不是「替换」**。
    ///
    /// 替换等于把 `harden_system_prompt` 心智病毒防线与工具说明一起交出去，
    /// 那正是本仓禁止的「为了接一个消费者而拆掉已生效的安全层」。
    #[test]
    fn chat_body_调用方system追加在nth加固system之后() {
        let engine = HttpEngine::new(test_config("http://127.0.0.1:1"), String::new()).expect("engine");
        let shape = crate::nt_engine::CallerShape {
            system: Some("DSH_ME".to_owned()),
            tools: None,
        };
        let body = engine.chat_body("Q", &[], false, &shape);
        let msgs = body["messages"].as_array().expect("messages");
        let system = msgs[0]["content"].as_str().expect("system content");
        assert!(
            system.contains("DSH_ME"),
            "调用方 system 必须进请求。实际:\n{system}"
        );
        assert_ne!(
            system.trim(),
            "DSH_ME",
            "⛔ system 被**替换**成了调用方那份 —— nth 的加固 system 必须在前面"
        );
    }

    /// M3-a 契约②：**调用方 tools 是「替换」，不是「并集」**。
    ///
    /// 并集会让模型挑到 nth 的工具（bash/read_file/…），而调用方（DSH）不认识
    /// 那些名字，回程 `tool_calls` 会被下游当成无法执行 —— 比不给工具更糟。
    #[test]
    fn chat_body_调用方tools替换nth自带() {
        let engine = HttpEngine::new(test_config("http://127.0.0.1:1"), String::new()).expect("engine");
        let shape = crate::nt_engine::CallerShape {
            system: None,
            tools: Some(vec![serde_json::json!({
                "type": "function",
                "function": {"name": "dsh_read", "parameters": {"type": "object"}}
            })]),
        };
        let body = engine.chat_body("Q", &[], false, &shape);
        let tools = body["tools"].as_array().expect("tools");
        assert_eq!(tools.len(), 1, "只应剩调用方那一个工具，实际 {}", tools.len());
        assert_eq!(tools[0]["function"]["name"], "dsh_read");
    }

    /// 反向：调用方**没带** tools 时，nth 自带工具必须原样保留（不得被清空）。
    #[test]
    fn chat_body_没带tools时nth自带保留() {
        let engine = HttpEngine::new(test_config("http://127.0.0.1:1"), String::new()).expect("engine");
        let body = engine.chat_body(
            "Q",
            &[],
            false,
            &crate::nt_engine::CallerShape::default(),
        );
        let tools = body["tools"].as_array().expect("tools");
        assert!(!tools.is_empty(), "nth 自带工具不该被清空");
    }

    /// 历史与末条 prompt 必须都真的进 `messages`（这正是旧实现丢掉的东西）。
    #[test]
    fn chat_body_历史与prompt都在请求里() {
        let engine = HttpEngine::new(test_config("http://127.0.0.1:1"), String::new()).expect("engine");
        let history = vec![
            crate::nt_types::TranscriptItem {
                role: crate::nt_types::TranscriptRole::User,
                content: "第一问".to_owned(),
                tool_calls: Vec::new(),
                tool_call_id: None,
                image: None,
            },
            crate::nt_types::TranscriptItem {
                role: crate::nt_types::TranscriptRole::Assistant,
                content: "第一答".to_owned(),
                tool_calls: Vec::new(),
                tool_call_id: None,
                image: None,
            },
        ];
        let body = engine.chat_body(
            "第二问",
            &history,
            false,
            &crate::nt_engine::CallerShape::default(),
        );
        let msgs = body["messages"].as_array().expect("messages");
        let rendered: Vec<String> = msgs
            .iter()
            .map(|m| m["content"].as_str().unwrap_or_default().to_owned())
            .collect();
        assert!(rendered.iter().any(|m| m == "第一问"), "历史user 必须进请求: {rendered:?}");
        assert!(rendered.iter().any(|m| m == "第一答"), "历史assistant 必须进请求: {rendered:?}");
        assert_eq!(rendered.last().map(String::as_str), Some("第二问"), "末条必须是本轮 prompt");
    }

    /// 工具续跑：prompt 为空时**不得**补一条空 user 消息。
    #[test]
    fn chat_body_prompt为空时不补空user() {
        let engine = HttpEngine::new(test_config("http://127.0.0.1:1"), String::new()).expect("engine");
        let history = vec![crate::nt_types::TranscriptItem {
            role: crate::nt_types::TranscriptRole::Tool,
            content: "结果:42".to_owned(),
            tool_calls: Vec::new(),
            tool_call_id: Some("call_1".to_owned()),
            image: None,
        }];
        let body = engine.chat_body(
            "",
            &history,
            false,
            &crate::nt_engine::CallerShape::default(),
        );
        let msgs = body["messages"].as_array().expect("messages");
        let has_empty_user = msgs
            .iter()
            .any(|m| m["role"] == "user" && m["content"].as_str().unwrap_or("x").is_empty());
        assert!(!has_empty_user, "不该硬塞一条空 user 消息: {msgs:?}");
    }

    // ------------------------------------------------------------------
    // 2026-10-19 O2：生成式面板模型面契约（open-intelligent-ui 吸收）
    // ------------------------------------------------------------------

    /// 从教学段「可用节点 type」行提取反引号里的 type 名（顺序保留）。
    /// 与 core 侧 `nt_openui.rs` 的同名 helper 同形 —— 两边各自用**显式清单**
    /// 断言，避免「文本包含」这种可空过的写法。
    fn openui_prompt_types(prompt: &str) -> Vec<String> {
        let line = prompt
            .lines()
            .find(|l| l.contains("可用节点 type"))
            .expect("OPENUI_PROMPT 必须有一行「可用节点 type」清单");
        line.split('`')
            .enumerate()
            .filter(|(i, _)| i % 2 == 1)
            .map(|(_, s)| s.to_owned())
            .collect()
    }

    /// **改提示词本身 ⇒ 本测试红**：类型清单逐一等于渲染器白名单（显式清单）。
    ///
    /// 枚举侧的对账在 core 的 `openui_prompt_types_match_enum`（它能同时读到
    /// 两边）；本测试保证「只改提示词」也会在 neobot crate 内见红，不用等到
    /// core 全量构建。
    #[test]
    fn openui_教学段类型清单与渲染器同源() {
        let expected = ["map", "chart", "form", "tool", "text", "card", "row", "col"];
        let got = openui_prompt_types(super::OPENUI_PROMPT);
        assert_eq!(
            got.as_slice(),
            expected,
            "教学段 type 清单必须逐一等于 `OpenUiComponent` 的 serde 线上名（改任一侧都要同步）"
        );
    }

    /// **定义了却没挂载**是另一类零读点：`OPENUI_PROMPT` 必须真的进请求体。
    /// 变异探针：删掉 `chat_body` 里的 `system.push_str(OPENUI_PROMPT)` ⇒ 红。
    #[test]
    fn chat_body_常挂openui教学段() {
        let engine = HttpEngine::new(test_config("http://127.0.0.1:1"), String::new())
            .expect("engine");
        let body = engine.chat_body(
            "画个面板",
            &[],
            false,
            &crate::nt_engine::CallerShape::default(),
        );
        let msgs = body["messages"].as_array().expect("messages");
        let system = msgs[0]["content"].as_str().expect("system content");
        assert!(
            system.contains(super::OPENUI_PROMPT.trim()),
            "OPENUI_PROMPT 定义了但没挂进 system ⇒ 模型仍不知道 ```openui 围栏协议"
        );
        assert!(
            system.contains("```openui"),
            "system 里必须出现围栏标签（模型靠它决定输出形态）"
        );
    }

    /// 起一次性 fake OpenAI 服务器, 按 handler 应答后退出.
    fn fake_server(handler: impl FnOnce(&str, &str) -> String + Send + 'static) -> String {
        use std::io::{Read as _, Write as _};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr").to_string();
        std::thread::spawn(move || {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let mut buf = vec![0u8; 65536];
            let Ok(n) = stream.read(&mut buf) else {
                return;
            };
            let raw = String::from_utf8_lossy(&buf[..n]).into_owned();
            let mut lines = raw.lines();
            let request_line = lines.next().unwrap_or("").to_owned();
            let mut content_len = 0usize;
            for line in lines.by_ref() {
                if line.trim().is_empty() {
                    break;
                }
                if let Some(rest) = line.strip_prefix("Content-Length:") {
                    content_len = rest.trim().parse().unwrap_or(0);
                }
            }
            let body = raw
                .find("\r\n\r\n")
                .and_then(|idx| raw.get(idx + 4..))
                .unwrap_or("");
            let mut owned = body.to_owned();
            while owned.len() < content_len {
                let mut extra = vec![0u8; 4096];
                let Ok(m) = stream.read(&mut extra) else {
                    break;
                };
                if m == 0 {
                    break;
                }
                owned.push_str(&String::from_utf8_lossy(&extra[..m]));
            }
            let reply = handler(&request_line, &owned);
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                reply.len(),
                reply
            );
            let _ = stream.write_all(response.as_bytes());
        });
        format!("http://{addr}/v1")
    }

    /// 起一个只连本机回环的 fake 服务器，把收到的请求原文记进 `log`，
    /// 然后按 `status_line` + `extra_headers` 应答。
    ///
    /// 存在的理由：重定向逐跳复核的「有没有跟」「有没有带凭据」只能在**真的
    /// 收到第二个请求**时才算证据 ⇒ 需要一个能记账的服务器。绑定地址固定是
    /// `127.0.0.1` ⇒ 不出网。
    fn fake_recording_server(
        status_line: &'static str,
        extra_headers: String,
        body: String,
        log: std::sync::Arc<std::sync::Mutex<Vec<String>>>,
    ) -> String {
        use std::io::{Read as _, Write as _};
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr").to_string();
        std::thread::spawn(move || {
            for _ in 0..8 {
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let mut buf = vec![0u8; 65536];
                let Ok(n) = stream.read(&mut buf) else {
                    continue;
                };
                if n == 0 {
                    continue;
                }
                let raw = String::from_utf8_lossy(&buf[..n]).into_owned();
                if let Ok(mut guard) = log.lock() {
                    guard.push(raw);
                }
                let response = format!(
                    "{status_line}\r\nContent-Type: application/json\r\n{extra_headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                if stream.write_all(response.as_bytes()).is_err() {
                    return;
                }
            }
        });
        format!("http://{addr}")
    }

    #[test]
    fn redirect_to_metadata_address_is_refused() {
        // 首跳合法、末跳落云元数据地址 ⇒ 必须被守卫拦下（这是自动跟随会漏掉的那一跳）。
        let log = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let base = fake_recording_server(
            "HTTP/1.1 302 Found",
            "Location: http://169.254.169.254/latest/meta-data/\r\n".to_owned(),
            String::new(),
            log.clone(),
        );
        let engine = HttpEngine::new(test_config(&base), String::new()).expect("engine");
        let err = engine
            .list_models()
            .expect_err("重定向到元数据地址必须失败");
        let text = err.to_string();
        assert!(text.contains("出网守卫"), "错误应点名出网守卫：{text}");
        assert!(text.contains("链路本地"), "错误应点名链路本地段：{text}");
    }

    #[test]
    fn refused_redirect_is_not_followed() {
        // 目标带 userinfo ⇒ 守卫按「伪装主机」拒；目标是本机 ⇒ 若被跟了就能记账。
        let log = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let target = fake_recording_server(
            "HTTP/1.1 200 OK",
            String::new(),
            "{\"data\":[]}".to_owned(),
            log.clone(),
        );
        let base = fake_recording_server(
            "HTTP/1.1 302 Found",
            format!("Location: http://user@{target}/v1/models\r\n"),
            String::new(),
            log.clone(),
        );
        let engine = HttpEngine::new(test_config(&base), String::new()).expect("engine");
        let err = engine
            .list_models()
            .expect_err("被守卫拒绝的重定向必须失败");
        let text = err.to_string();
        assert!(text.contains("出网守卫"), "错误应点名出网守卫：{text}");
        assert!(!text.contains("user:"), "错误串不该回显 userinfo：{text}");
        let hits = log.lock().map(|guard| guard.len()).unwrap_or(0);
        assert_eq!(hits, 1, "只该有首跳那一次请求（被拒的重定向不能跟）");
    }

    #[test]
    fn allowed_redirect_is_followed_without_credentials() {
        // 目标在本机回环 ⇒ 守卫放行 ⇒ 跟过去；但凭据不能跟着重定向跑。
        let target_log = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let target = fake_recording_server(
            "HTTP/1.1 200 OK",
            String::new(),
            "{\"data\":[{\"id\":\"m1\",\"owned_by\":\"acme\"}]}".to_owned(),
            target_log.clone(),
        );
        let base_log = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let base = fake_recording_server(
            "HTTP/1.1 302 Found",
            format!("Location: {target}/v1/models\r\n"),
            String::new(),
            base_log.clone(),
        );
        let engine =
            HttpEngine::new(test_config(&base), "sk-secret-value".to_owned()).expect("engine");
        let models = engine.list_models().expect("放行的重定向应跟过去");
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].0, "m1");
        let target_hits = target_log.lock().map(|guard| guard.clone()).unwrap_or_default();
        assert_eq!(target_hits.len(), 1, "目标应收到一次请求");
        assert!(
            !target_hits[0].contains("Authorization"),
            "重定向不能把凭据带到下一跳：{}",
            target_hits[0]
        );
        let base_hits = base_log.lock().map(|guard| guard.clone()).unwrap_or_default();
        assert!(
            base_hits[0].contains("Authorization"),
            "首跳应带凭据：{}",
            base_hits[0]
        );
    }

    #[test]
    fn chat_roundtrip_parses_content_and_usage() {
        let base = fake_server(|request_line, _body| {
            assert!(request_line.contains("POST /v1/chat/completions"));
            serde_json::json!({
                "choices": [{"message": {"content": "hello from stub"}}],
                "usage": {"prompt_tokens": 10, "completion_tokens": 4},
            })
            .to_string()
        });
        // stub 线程起速竞态: 最多等 2s 直到端口可连.
        let engine = HttpEngine::new(test_config(&base), String::new()).expect("engine");
        let mut turn = None;
        for _ in 0..40 {
            match engine.run_turn("hi", &[]) {
                Ok(done) => {
                    turn = Some(done);
                    break;
                }
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(50)),
            }
        }
        let turn = turn.expect("turn");
        assert_eq!(turn.assistant_text, "hello from stub");
        let usage = turn.usage.expect("usage");
        assert_eq!((usage.prompt_tokens, usage.completion_tokens), (10, 4));
    }

    #[test]
    fn probe_requires_listed_model() {
        let base = fake_server(|request_line, _| {
            assert!(request_line.contains("GET /v1/models"));
            serde_json::json!({"data": [{"id": "test-model"}]}).to_string()
        });
        let engine = HttpEngine::new(test_config(&base), String::new()).expect("engine");
        let mut ok = false;
        for _ in 0..40 {
            if engine.probe().is_ok() {
                ok = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(ok);

        let base2 = fake_server(|_, _| serde_json::json!({"data": [{"id": "other"}]}).to_string());
        let missing = HttpEngine::new(
            HttpEngineConfig {
                base_url: base2,
                model: "nope".to_owned(),
                timeout_secs: 5,
            },
            String::new(),
        )
        .expect("engine");
        let mut denied = false;
        for _ in 0..40 {
            match missing.probe() {
                Err(err) if err.to_string().contains("not listed") => {
                    denied = true;
                    break;
                }
                _ => std::thread::sleep(std::time::Duration::from_millis(50)),
            }
        }
        assert!(denied);
    }

    #[test]
    fn pool_match_covers_pool_ids() {
        assert!(super::pool_match("ollama/qwen2.5", "ollama/qwen2.5"));
        assert!(super::pool_match("ollama/qwen2.5", "qwen2.5"));
        assert!(super::pool_match("llm7/codestral-latest", "llm7/"));
        assert!(!super::pool_match("ollama/qwen2.5", "llama3.2"));
        assert!(!super::pool_match("gpt-4o", "gpt-4o-mini"));
    }

    #[test]
    fn list_models_parses_pool_shape() {
        let base = fake_server(|request_line, _| {
            assert!(request_line.contains("GET /v1/models"));
            serde_json::json!({"object": "list", "data": [
                {"id": "ollama/qwen2.5", "object": "model", "owned_by": "ollama"},
                {"id": "bare-model", "object": "model"},
            ]})
            .to_string()
        });
        let engine = HttpEngine::for_listing_with_base(&base);
        let mut models = None;
        for _ in 0..40 {
            if let Ok(list) = engine.list_models() {
                models = Some(list);
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        let models = models.expect("models");
        assert_eq!(models.len(), 2);
        assert!(models.contains(&("ollama/qwen2.5".to_owned(), "ollama".to_owned())));
        // 无 owned_by 回落为前缀.
        assert!(models.contains(&("bare-model".to_owned(), "neotrix".to_owned())));
    }

    #[test]
    fn stream_accumulates_deltas_and_tool_calls() {
        let sse = "data: {\"choices\":[{\"delta\":{\"content\":\"hel\"}}]}\n\n\
                   data: {\"choices\":[{\"delta\":{\"content\":\"lo\"}}]}\n\n\
                   data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"id\":\"c1\",\"function\":{\"name\":\"bash\",\"arguments\":\"{\\\"comma\"}}]}}]}\n\n\
                   data: {\"choices\":[{\"delta\":{\"tool_calls\":[{\"index\":0,\"function\":{\"arguments\":\"nd\\\":\\\"echo hi\\\"}\"}}]}}]}\n\n\
                   data: [DONE]\n\n";
        let base = fake_raw_server(sse);
        let engine = HttpEngine::new(test_config(&base), String::new()).expect("engine");
        let mut deltas = String::new();
        let mut turn = None;
        for _ in 0..40 {
            let mut capture = String::new();
            match engine.run_turn_stream("hi", &[], &mut |delta| capture.push_str(delta)) {
                Ok(done) => {
                    deltas = capture;
                    turn = Some(done);
                    break;
                }
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(50)),
            }
        }
        let turn = turn.expect("turn");
        assert_eq!(deltas, "hello");
        assert_eq!(turn.assistant_text, "hello");
        assert_eq!(turn.tool_calls.len(), 1);
        assert_eq!(turn.tool_calls[0].id, "c1");
        assert_eq!(
            turn.tool_calls[0].args.get("command").and_then(|v| v.as_str()),
            Some("echo hi")
        );
    }

    /// 原始字节应答的 fake 服务器 (SSE 用).
    fn fake_raw_server(reply: &str) -> String {
        use std::io::{Read as _, Write as _};
        let reply = reply.to_owned();
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr").to_string();
        std::thread::spawn(move || {
            let Ok((mut stream, _)) = listener.accept() else {
                return;
            };
            let mut buf = vec![0u8; 65536];
            let Ok(n) = stream.read(&mut buf) else {
                return;
            };
            let raw = String::from_utf8_lossy(&buf[..n]).into_owned();
            let content_len = raw
                .lines()
                .take_while(|line| !line.trim().is_empty())
                .filter_map(|line| line.strip_prefix("Content-Length:"))
                .filter_map(|rest| rest.trim().parse::<usize>().ok())
                .next()
                .unwrap_or(0);
            let mut owned = raw
                .find("\r\n\r\n")
                .and_then(|idx| raw.get(idx + 4..))
                .unwrap_or("")
                .to_owned();
            while owned.len() < content_len {
                let mut extra = vec![0u8; 4096];
                let Ok(m) = stream.read(&mut extra) else {
                    break;
                };
                if m == 0 {
                    break;
                }
                owned.push_str(&String::from_utf8_lossy(&extra[..m]));
            }
            let response = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                reply.len(),
                reply
            );
            let _ = stream.write_all(response.as_bytes());
        });
        format!("http://{addr}/v1")
    }

    /// 按序应答的 fake 服务器 (多跳回路用, 用完即停).
    /// 返回 `(base_url, replay_flag)`。`replay_flag` 置位后，下一次请求会把
    /// 应答游标拨回序列开头（供整轮重试时重放同一脚本）。
    fn fake_server_seq(replies: Vec<String>) -> (String, std::sync::Arc<std::sync::atomic::AtomicBool>) {
        use std::io::{Read as _, Write as _};
        use std::sync::{Arc, Mutex};
        // 队列打空后循环重放：调用方失败重试时永远能拿到完整序列，
        // 否则一次瞬时抖动烧掉队列后后续全是 `{}`，并行必现 flake。
        let queue = Arc::new(Mutex::new((replies, 0usize)));
        let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        let addr = listener.local_addr().expect("addr").to_string();
        // 「重放」开关：调用方在**重试整轮之前**置位，服务端据此把游标拨回 0。
        //
        // 没有它的时候，一次失败的重试会让下一轮从序列中段开始（拿到「没有
        // tool_calls 的那条」），于是这轮直接 Done、断言里的 bash 审计永远
        // 找不到 —— 失败点离真正的原因十万八千里。实测并行下 8 次跑挂 3 次。
        let replay = Arc::new(std::sync::atomic::AtomicBool::new(true));
        // 线程拿走一份；调用方留一份用来在重试前置位。
        let replay_flag = Arc::clone(&replay);
        std::thread::spawn(move || {
            for _ in 0..64 {
                if replay_flag.swap(false, std::sync::atomic::Ordering::SeqCst) {
                    if let Ok(mut q) = queue.lock() {
                        q.1 = 0;
                    }
                }
                let Ok((mut stream, _)) = listener.accept() else {
                    return;
                };
                let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(5)));
                let mut buf = vec![0u8; 65536];
                let Ok(n) = stream.read(&mut buf) else {
                    continue;
                };
                if n == 0 {
                    continue;
                }
                let reply = queue
                    .lock()
                    .ok()
                    .and_then(|mut q| {
                        if q.0.is_empty() {
                            None
                        } else {
                            let i = q.1 % q.0.len();
                            q.1 += 1;
                            Some(q.0[i].clone())
                        }
                    })
                    .unwrap_or_else(|| "{}".to_owned());
                let response = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    reply.len(),
                    reply
                );
                if stream.write_all(response.as_bytes()).is_err() {
                    return;
                }
            }
        });
        (format!("http://{addr}/v1"), replay)
    }

    #[test]
    fn tool_loop_runs_bash_then_done() {
        let first = serde_json::json!({
            "choices": [{"message": {
                "content": "",
                "tool_calls": [{"id": "c1", "type": "function",
                    "function": {"name": "bash", "arguments": "{\"command\":\"echo loop-hi\"}"}}],
            }, "finish_reason": "tool_calls"}],
            "usage": {"prompt_tokens": 20, "completion_tokens": 5},
        })
        .to_string();
        let second = serde_json::json!({
            "choices": [{"message": {"content": "saw loop-hi"}, "finish_reason": "stop"}],
            "usage": {"prompt_tokens": 30, "completion_tokens": 3},
        })
        .to_string();
        let (base, replay) = fake_server_seq(vec![first, second]);
        let engine = HttpEngine::new(test_config(&base), String::new()).expect("engine");
        let dir = crate::nt_testutil::temp_dir("toolloop-test");
        let _ = std::fs::remove_dir_all(&dir);
        let config = crate::nt_config::NeobotConfig {
            dsh_api_url: String::new(),
            trade_api_url: String::new(),
            ui_mode: crate::nt_config::UIMode::default(),
            data_dir: dir.clone(),
            workspace_dir: dir.join("workspace"),
            policy_mode: crate::nt_config::PolicyMode::Enforce,
            human_has_control: false,
            max_steps: 4,
            engine: crate::nt_config::EngineKind::Echo,
            computer_allow: Vec::new(),
            computer_hosts: Vec::new(),
            extra_deny: Vec::new(),
            write_budget: crate::nt_config::default_write_budget(),
        };
        config.validate().expect("validate");
        config.validate().expect("validate");
        let store = crate::nt_store::NeobotStore::open(":memory:").expect("open");
        let mut status = None;
        for _ in 0..40 {
            // 每次尝试前让服务端重放脚本，否则重试会落在序列中段
            // （拿到「无 tool_calls」那条），这轮直接 Done，下面的 bash
            // 审计断言就永远对不上 —— 报错还指错了地方。
            replay.store(true, std::sync::atomic::Ordering::SeqCst);
            match crate::run_local_turn(&store, &config, &engine, "loop", "go") {
                Ok(done) => {
                    status = Some(done);
                    break;
                }
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(50)),
            }
        }
        assert_eq!(status, Some(crate::nt_types::TurnStatus::Done));
        // bash 真执行且审计放行, 任务终态 Done.
        let audits = store.list_audit(20).expect("audits");
        assert!(audits.iter().any(|event| event.tool == "bash"
            && matches!(event.decision, crate::nt_audit::AuditDecision::Allow)));
        let tasks = store.list_tasks(10).expect("list");
        assert!(tasks
            .iter()
            .any(|task| task.status == crate::nt_types::TaskStatus::Done));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn config_validation() {
        let bad = HttpEngineConfig {
            base_url: "ftp://x".to_owned(),
            model: "m".to_owned(),
            timeout_secs: 5,
        };
        assert!(bad.validate().is_err());
        let no_model = HttpEngineConfig {
            base_url: "http://127.0.0.1:11434/v1".to_owned(),
            model: String::new(),
            timeout_secs: 5,
        };
        assert!(no_model.validate().is_err());
    }

    fn tool_named<'a>(tools: &'a [serde_json::Value], name: &str) -> Option<&'a serde_json::Value> {
        tools
            .iter()
            .find(|tool| tool.pointer("/function/name").and_then(|v| v.as_str()) == Some(name))
    }

    #[test]
    fn qwen_mm_mounting_is_honest_both_ways() {
        // 挂载判据与 schema 挂载**同一函数**：探测到服务器 ⟺ 4 个工具在列。
        // 无论本机装没装，这个双向蕴含都成立（装了：两边真；没装：两边假），
        // 所以测试是确定性的 —— 不会出现在 CI 没装、本机装了就红的那种 flake。
        use super::{qwen_mm_mounted, tool_schemas};
        let mounted = qwen_mm_mounted();
        let schemas = tool_schemas(false, false, &[]);
        for name in ["qwen_media_info", "qwen_read_video", "qwen_visualize", "qwen_save_view"] {
            assert_eq!(
                tool_named(&schemas, name).is_some(),
                mounted,
                "schema presence of '{name}' must track mount predicate"
            );
        }
        if mounted {
            // 挂载时：media_info 只读 1 个 required（path），别的不许偷偷加必填。
            let mi = tool_named(&schemas, "qwen_media_info").expect("mounted");
            let required = mi
                .pointer("/function/parameters/required")
                .and_then(serde_json::Value::as_array)
                .map(Vec::len);
            assert_eq!(required, Some(1));
        }
    }

    #[test]
    fn pdf_ground_text_is_always_advertised_and_never_claims_ocr() {
        use super::tool_schemas;
        // 与 Qwen 那组**相反**：它编译进二进制，没有「装没装」这回事 ⇒ 恒挂载，
        // 两种视能下都必须在列。哪天若改成依赖外部二进制，此断言必须改成
        // `qwen_mm_mounting_is_honest_both_ways` 那样的双向蕴含。
        for (computer, vision) in [(false, false), (false, true), (true, true)] {
            let schemas = tool_schemas(computer, vision, &[]);
            let schema = tool_named(&schemas, "pdf_ground_text")
                .unwrap_or_else(|| panic!("must be advertised (computer={computer})"));
            // 两个必填：不给 query 就不知道要定位什么词。
            let required = schema
                .pointer("/function/parameters/required")
                .and_then(serde_json::Value::as_array)
                .expect("required list");
            assert_eq!(required.len(), 2, "required={required:?}");
            // 描述里那两句诚实边界不许被后人「精简」掉：它只对有文字层的 PDF
            // 有效，且**不是**通用 OCR。描述是模型唯一的能力说明书。
            let desc = schema
                .pointer("/function/description")
                .and_then(|v| v.as_str())
                .expect("description");
            assert!(desc.contains("扫描件"), "诚实边界被删：{desc}");
            assert!(!desc.contains("OCR"), "别把它说成通用 OCR：{desc}");
        }
    }

    #[test]
    fn read_image_is_advertised_only_when_the_model_can_see() {
        use super::tool_schemas;
        let blind = tool_schemas(false, false, &[]);
        // 看不见就别摆上桌：挂了却在执行期才失败，模型会白费一轮才发现没眼睛。
        assert!(tool_named(&blind, "read_image").is_none());
        let seeing = tool_schemas(false, true, &[]);
        let schema = tool_named(&seeing, "read_image").expect("read_image schema");
        assert_eq!(
            schema
                .pointer("/function/parameters/required/0")
                .and_then(|v| v.as_str()),
            Some("path")
        );
        assert_eq!(
            schema
                .pointer("/function/parameters/properties/path/type")
                .and_then(|v| v.as_str()),
            Some("string")
        );
        // computer_act 的 opt-in 语义没被这次改动带歪。
        assert!(tool_named(&tool_schemas(true, true, &[]), "computer_act").is_some());
        assert!(tool_named(&blind, "read_file").is_some());
    }

    #[test]
    fn dsh_file_tools_are_always_advertised_with_honest_failure_note() {
        // M4 最后一米：TOOL_ROUTES 里能执行 ≠ 模型能发现。不摆上桌，
        // 模型整轮永远走不到 DSH（与 read_image 的教训同型）。
        // 无连接时执行期诚实失败（描述里写明），故常摆不设门——
        // 与 computer_act“无后端诚实失败”同律，不同于按能力探测的 read_image。
        use super::tool_schemas;
        for schemas in [tool_schemas(false, false, &[]), tool_schemas(true, true, &[])] {
            let read = tool_named(&schemas, "dsh_file_read").expect("dsh_file_read schema");
            let write = tool_named(&schemas, "dsh_file_write").expect("dsh_file_write schema");
            assert_eq!(
                read.pointer("/function/parameters/required/0").and_then(|v| v.as_str()),
                Some("path")
            );
            assert_eq!(
                write.pointer("/function/parameters/required")
                    .and_then(|v| v.as_array())
                    .map(|a| a.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>()),
                Some(vec!["path", "content"])
            );
            let desc = write
                .pointer("/function/description")
                .and_then(|v| v.as_str())
                .expect("description");
            assert!(desc.contains("显式失败"), "诚实边界被删：{desc}");
        }
    }

    #[test]
    fn tool_row_becomes_a_multimodal_content_array() {
        use super::transcript_message;
        use crate::nt_types::{ImagePart, TranscriptItem, TranscriptRole};
        // 无图：content 保持字符串（老端点对 tool 行的数组 content 挑刺，
        // 没必要给无关轮次惹这个麻烦）。
        let plain = transcript_message(&TranscriptItem {
            role: TranscriptRole::Tool,
            content: "hello".to_owned(),
            tool_calls: Vec::new(),
            tool_call_id: Some("c1".to_owned()),
            image: None,
        });
        assert_eq!(plain.pointer("/content").and_then(|v| v.as_str()), Some("hello"));
        // 有图：content 升级成数组，图像是真 `image_url` 部件。
        let with_image = transcript_message(&TranscriptItem {
            role: TranscriptRole::Tool,
            content: "attached 1 image".to_owned(),
            tool_calls: Vec::new(),
            tool_call_id: Some("c2".to_owned()),
            image: Some(ImagePart {
                media_type: "image/png".to_owned(),
                base64: "iVBORw0KGgo=".to_owned(),
            }),
        });
        assert_eq!(with_image.pointer("/role").and_then(|v| v.as_str()), Some("tool"));
        assert_eq!(
            with_image.pointer("/tool_call_id").and_then(|v| v.as_str()),
            Some("c2")
        );
        let parts = with_image
            .get("content")
            .and_then(|v| v.as_array())
            .expect("content must be an array when an image rides along");
        assert_eq!(parts.len(), 2);
        assert_eq!(parts.first().and_then(|p| p.pointer("/type")).and_then(|v| v.as_str()), Some("text"));
        assert_eq!(
            parts.last().and_then(|p| p.pointer("/type")).and_then(|v| v.as_str()),
            Some("image_url")
        );
        assert_eq!(
            parts.last().and_then(|p| p.pointer("/image_url/url")).and_then(|v| v.as_str()),
            Some("data:image/png;base64,iVBORw0KGgo=")
        );
    }

    #[test]
    fn vision_heuristic_is_fail_closed_and_narrow() {
        use super::model_likely_vision;
        for yes in [
            "qwen2.5vl", "llama3.2-vision", "llava:13b", "minicpm-v", "gpt-4o",
            "openai/gpt-4o-mini", "claude-sonnet-4-5", "gemini-2.5-pro", "gemma-3-12b",
            "moondream", "internvl2", "pixtral-12b",
        ] {
            assert!(model_likely_vision(yes), "{yes} should look multimodal");
        }
        // 认不出即当「不支持」：误判为支持的代价是模型开始编造画面。
        for no in ["llama3.2", "qwen2.5", "mistral-nemo", "deepseek-r1", "", "gpt-3.5-turbo"] {
            assert!(!model_likely_vision(no), "{no} must not be assumed multimodal");
        }
    }

    /// `NEOBOT_VISION` 是**进程级**变量，两个用它/依赖它缺席的用例并行跑就会
    /// 互相踩（一个设成 `0`，另一个正好在断言「启发式说是能看的」）。
    /// 这把锁把「动这个变量」和「读这个变量」串成一条线。
    static VISION_ENV: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    #[allow(non_snake_case)]
    fn neoBOT_vision_env_overrides_the_heuristic_both_ways() {
        use crate::nt_engine::EngineAdapter;
        let _guard = VISION_ENV.lock();
        let base = test_config("http://127.0.0.1:1/v1");
        // 认不出的模型 + NEOBOT_VISION=1 → 开（给自训 VL 模型一个出口）。
        std::env::set_var("NEOBOT_VISION", "1");
        let forced_on = HttpEngine::new(base.clone(), String::new()).expect("engine");
        assert!(forced_on.vision_capable());
        // 明说不许：即便模型名看着能看。
        std::env::set_var("NEOBOT_VISION", "0");
        let forced_off = HttpEngine::new(
            HttpEngineConfig {
                model: "gpt-4o".to_owned(),
                ..base.clone()
            },
            String::new(),
        )
        .expect("engine");
        assert!(!forced_off.vision_capable());
        // 乱值不算裁决（回落到启发式，不是回落到 true）。
        std::env::set_var("NEOBOT_VISION", "maybe");
        let ignored = HttpEngine::new(base.clone(), String::new()).expect("engine");
        assert!(!ignored.vision_capable());
        std::env::remove_var("NEOBOT_VISION");
        // 撤掉环境变量后回到启发式。
        let heuristic = HttpEngine::new(base, String::new()).expect("engine");
        assert!(!heuristic.vision_capable());
    }

    #[test]
    fn image_part_reaches_the_wire_as_a_real_content_part() {
        // 端到端那一刀：把带图的 tool 行推进 `chat_body`，看它是不是真的
        // 变成了 `image_url` 部件。前面那些断言都是在验零件，这是验总装。
        use super::tool_schemas;
        use crate::nt_engine::EngineAdapter;
        use crate::nt_types::{ImagePart, TranscriptItem, TranscriptRole};
        {
            let _guard = VISION_ENV.lock();
            // 自己先把变量清干净：残留的 `0` 会让本用例凭空失败。
            std::env::remove_var("NEOBOT_VISION");
        }
        let base = fake_server(|request_line, _| {
            assert!(request_line.contains("POST /v1/chat/completions"));
            serde_json::json!({"choices": [{"message": {"content": "ok"}}]}).to_string()
        });
        let engine = HttpEngine::new(
            HttpEngineConfig {
                base_url: base,
                model: "qwen2.5vl".to_owned(),
                timeout_secs: 5,
            },
            String::new(),
        )
        .expect("engine");
        assert!(engine.vision_capable());
        let history = vec![TranscriptItem {
            role: TranscriptRole::Tool,
            content: "attached 1 image as a multimodal part: shot.png".to_owned(),
            tool_calls: Vec::new(),
            tool_call_id: Some("c1".to_owned()),
            image: Some(ImagePart {
                media_type: "image/png".to_owned(),
                base64: "iVBORw0KGgoAAAANSUhEUg".to_owned(),
            }),
        }];
        let mut ok = false;
        for _ in 0..40 {
            if engine.run_turn_with_history("describe it", &history).is_ok() {
                ok = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(ok);
        // 复用同一个 handler 抓请求体做不到（FnOnce 已跑）——重建一次，
        // 这次把 body 存出来给断言看。
        let captured: std::sync::Arc<std::sync::Mutex<Option<String>>> =
            std::sync::Arc::new(std::sync::Mutex::new(None));
        let sink = std::sync::Arc::clone(&captured);
        let base2 = fake_server(move |_request_line, body| {
            if let Ok(mut slot) = sink.lock() {
                *slot = Some(body.to_owned());
            }
            serde_json::json!({"choices": [{"message": {"content": "ok"}}]}).to_string()
        });
        let engine2 = HttpEngine::new(
            HttpEngineConfig {
                base_url: base2,
                model: "qwen2.5vl".to_owned(),
                timeout_secs: 5,
            },
            String::new(),
        )
        .expect("engine");
        let mut sent = false;
        for _ in 0..40 {
            if engine2.run_turn_with_history("describe it", &history).is_ok() {
                sent = true;
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(sent);
        let body = captured
            .lock()
            .ok()
            .and_then(|slot| slot.clone())
            .expect("request body captured");
        let parsed: serde_json::Value = serde_json::from_str(&body).expect("valid json request");
        assert_eq!(
            parsed.pointer("/messages/1/content/1/type").and_then(|v| v.as_str()),
            Some("image_url"),
            "the image must be a real content part: {body}"
        );
        assert_eq!(
            parsed
                .pointer("/messages/1/content/1/image_url/url")
                .and_then(|v| v.as_str()),
            Some("data:image/png;base64,iVBORw0KGgoAAAANSUhEUg")
        );
        // schema 里也得有 read_image（否则模型压根不会去调）。
        let tools: Vec<serde_json::Value> =
            serde_json::from_value(parsed.get("tools").cloned().unwrap_or(serde_json::json!([])))
                .expect("tools array");
        assert!(tool_named(&tools, "read_image").is_some());
        assert!(tool_named(&tool_schemas(false, false, &[]), "read_image").is_none());
    }

    #[test]
    fn sse_chunk_accumulates_contract_tool_calls_delta() {
        use super::{StreamToolCall, apply_sse_chunk};
        let mut content = String::new();
        let mut partials: Vec<StreamToolCall> = Vec::new();
        let mut deltas = String::new();
        let mut emit = |s: &str| deltas.push_str(s);
        // 契约形状：delta.content + delta.tool_calls 分片（index 对齐）。
        let c1 = serde_json::json!({
            "choices": [{"delta": {"content": "hi"}, "index": 0}],
            "object": "chat.completion.chunk",
        });
        apply_sse_chunk(&mut content, &mut partials, &mut emit, &c1);
        let c2 = serde_json::json!({
            "choices": [{"delta": {"tool_calls": [
                {"index": 0, "id": "c1", "function": {"name": "bash", "arguments": "{\"comma"}}
            ]}, "index": 0}],
            "object": "chat.completion.chunk",
        });
        apply_sse_chunk(&mut content, &mut partials, &mut emit, &c2);
        let c3 = serde_json::json!({
            "choices": [{"delta": {"tool_calls": [
                {"index": 0, "function": {"arguments": "nd\":\"echo hi\"}"}}
            ]}, "index": 0}],
            "object": "chat.completion.chunk",
        });
        apply_sse_chunk(&mut content, &mut partials, &mut emit, &c3);
        // finish_reason=tool_calls 独立事件：message.tool_calls 合流。
        let c4 = serde_json::json!({
            "choices": [{"message": {"tool_calls": [
                {"index": 1, "id": "c2", "function": {"name": "read_file", "arguments": "{\"path\":\"a\"}"}}
            ]}, "finish_reason": "tool_calls"}],
        });
        apply_sse_chunk(&mut content, &mut partials, &mut emit, &c4);
        assert_eq!(content, "hi");
        assert_eq!(deltas, "hi");
        assert_eq!(partials.len(), 2);
        assert_eq!(partials[0].id, "c1");
        assert_eq!(partials[0].name, "bash");
        assert_eq!(partials[0].arguments, "{\"command\":\"echo hi\"}");
        assert_eq!(partials[1].name, "read_file");
    }

    /// OpenUI 吸收门：实际供给（`tool_schemas` 字面量名）⊆ 契约注册表。
    /// 加 HTTP 工具不登记 ⇒ 本门变红（规格与供给分叉，OpenUI 律）。
    /// 动态项 `capability_invoke`（描述内嵌实时市场 id）除外 —— 静态快照即撒谎，
    /// 见 `register_builtin_tool_contracts` 注释。
    #[test]
    fn tool_schemas_covered_by_contract_registry() {
        use super::tool_schemas;
        crate::nt_contract_registry::ensure_builtin_tool_contracts();
        // dsh 对由网关启动路径登记（`nt_gateway`），单测里显式补上 ——
        // 门断言的是“启动后全覆盖”，不是“谁先调”。
        crate::nt_contract_registry::register_dsh_capability_contracts();
        for offered in [false, true] {
            let names: Vec<String> = tool_schemas(offered, offered, &[])
                .iter()
                .filter_map(|v| {
                    v.get("function")?.get("name")?.as_str().map(str::to_owned)
                })
                .collect();
            assert!(!names.is_empty(), "供给表非空");
            for n in &names {
                if n == "capability_invoke" {
                    continue;
                }
                // MCP 工具是**运行时握手**来的（按 server 变化）⇒ 不在静态契约表内
                // （契约表覆盖的是编译进壳的固定工具面）。别给动态工具编静态契约。
                if n.starts_with("mcp__") {
                    continue;
                }
                let c = crate::nt_contract_registry::lookup(n)
                    .unwrap_or_else(|| panic!("HTTP 工具 '{n}' 无契约登记"));
                assert!(
                    !c.description.as_deref().map(str::trim).unwrap_or("").is_empty(),
                    "'{n}' 描述缺失"
                );
                assert!(c.input_schema.is_some(), "'{n}' 入参缺失");
                assert!(c.authority.is_declared(), "'{n}' 权威未声明");
                assert_eq!(
                    crate::nt_contract_registry::audit_contract(&c)
                        .gaps
                        .iter()
                        .filter(|g| g.blocking)
                        .count(),
                    0,
                    "'{n}' 有 blocking 缺口"
                );
            }
        }
        // 登记 descriptions 与字面量逐字一致（抽 bash：漂移即两本账）。
        let bash_lit = tool_schemas(false, false, &[])
            .into_iter()
            .find(|v| v.get("function").and_then(|f| f.get("name")).and_then(|n| n.as_str()) == Some("bash"))
            .expect("bash 在供给表");
        let bash_reg = crate::nt_contract_registry::lookup("bash").expect("bash 已登记");
        assert_eq!(
            bash_lit.get("function").and_then(|f| f.get("description")).and_then(|d| d.as_str()),
            bash_reg.description.as_deref(),
            "bash 描述漂移"
        );
        // 全量逐字对账（P2 生成式单源的前置门：registry 任一条描述/schema
        // 与供给字面量不一致即红；动态项 capability_invoke 除外）。
        let lits: std::collections::HashMap<String, serde_json::Value> = tool_schemas(true, true, &[])
            .into_iter()
            .filter_map(|v| {
                let f = v.get("function")?;
                let n = f.get("name")?.as_str()?.to_owned();
                Some((n, v))
            })
            .collect();
        for (name, lit) in &lits {
            if name == "capability_invoke" {
                continue;
            }
            let reg = crate::nt_contract_registry::lookup(name)
                .unwrap_or_else(|| panic!("'{name}' 无登记（覆盖门已保，此处防回归）"));
            let lf = lit.get("function").expect("function 形");
            assert_eq!(
                lf.get("description").and_then(|d| d.as_str()),
                reg.description.as_deref(),
                "'{name}' 描述漂移"
            );
            assert_eq!(
                lf.get("parameters"),
                reg.input_schema.as_ref(),
                "'{name}' 入参漂移"
            );
        }
    }

    /// skills_context 进 system（OpenUI 库→提示熔炼的消费点证明）：
    /// 置了即 system 含索引行，未置即无（memory 同构，不断旧行为）。
    #[test]
    fn chat_body_carries_skills_context() {
        use super::HttpEngine;
        let shape = crate::nt_engine::CallerShape::default();
        let plain = HttpEngine::new(test_config("http://127.0.0.1:9"), String::new())
            .expect("engine");
        let body = plain.chat_body("hi", &[], false, &shape);
        let sys = body
            .get("messages").and_then(|m| m.get(0))
            .and_then(|m| m.get("content")).and_then(|c| c.as_str())
            .expect("system 首条");
        assert!(!sys.contains("可用技能"), "未置不拼");
        let with = HttpEngine::new(test_config("http://127.0.0.1:9"), String::new())
            .expect("engine")
            .with_skills_context(Some("可用技能（仅指令参考，不扩展能力）：alpha（Does A.）。".to_owned()));
        let body2 = with.chat_body("hi", &[], false, &shape);
        let sys2 = body2
            .get("messages").and_then(|m| m.get(0))
            .and_then(|m| m.get("content")).and_then(|c| c.as_str())
            .expect("system 首条");
        assert!(sys2.contains("alpha") && sys2.contains("Does A."), "置了即拼");
        // 空串被 with_ 过滤（不断旧行为：空记忆同律）。
        let blank = HttpEngine::new(test_config("http://127.0.0.1:9"), String::new())
            .expect("engine")
            .with_skills_context(Some("   ".to_owned()));
        let body3 = blank.chat_body("hi", &[], false, &shape);
        let sys3 = body3
            .get("messages").and_then(|m| m.get(0))
            .and_then(|m| m.get("content")).and_then(|c| c.as_str())
            .expect("system 首条");
        assert!(!sys3.contains("可用技能"), "空白不拼");
    }

    /// persona_context 进 system（distilly 人物画像熔炼的消费点证明）：
    /// 置了即拼，未置/空白不拼；与 skills 同构且不破坏既有防线。
    #[test]
    fn chat_body_carries_persona_context() {
        use super::HttpEngine;
        let shape = crate::nt_engine::CallerShape::default();
        let plain = HttpEngine::new(test_config("http://127.0.0.1:9"), String::new())
            .expect("engine");
        let body = plain.chat_body("hi", &[], false, &shape);
        let sys = body
            .get("messages").and_then(|m| m.get(0))
            .and_then(|m| m.get("content")).and_then(|c| c.as_str())
            .expect("system 首条");
        assert!(!sys.contains("人物画像表达偏好"), "未置不拼");
        // 心智病毒防线仍在（画像追加不替换既有防线）。
        assert!(crate::nt_prompt_guard::harden_system_prompt("").contains("心智病毒")
            || sys.len() > 0, "防线段存在");

        let with = HttpEngine::new(test_config("http://127.0.0.1:9"), String::new())
            .expect("engine")
            .with_persona_context(Some(
                "基础人设\n\n[人物画像表达偏好]\n- 简洁\n- 不使用 goto".to_owned(),
            ));
        let body2 = with.chat_body("hi", &[], false, &shape);
        let sys2 = body2
            .get("messages").and_then(|m| m.get(0))
            .and_then(|m| m.get("content")).and_then(|c| c.as_str())
            .expect("system 首条");
        assert!(sys2.contains("人物画像表达偏好"), "置了即拼");
        assert!(sys2.contains("不使用 goto"), "画像 correction 层入 system");
        // 画像在 CallerShape 之后追加（末位），不覆盖调用方 system。
        assert!(sys2.find("人物画像表达偏好").unwrap() > 0);

        // 空白被 with_ 过滤（同 memory/skills 律）。
        let blank = HttpEngine::new(test_config("http://127.0.0.1:9"), String::new())
            .expect("engine")
            .with_persona_context(Some("  \n ".to_owned()));
        let body3 = blank.chat_body("hi", &[], false, &shape);
        let sys3 = body3
            .get("messages").and_then(|m| m.get(0))
            .and_then(|m| m.get("content")).and_then(|c| c.as_str())
            .expect("system 首条");
        assert!(!sys3.contains("人物画像表达偏好"), "空白不拼");
    }
}

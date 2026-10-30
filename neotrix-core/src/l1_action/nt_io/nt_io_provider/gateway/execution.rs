//! 执行 — 协调器、请求执行、Keyless、统一推理、通用适配器

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::l0_substrate::nt_core_error::recovery::{ErrorContext, ErrorType, RecoveryAction};
use crate::l0_substrate::nt_core_cache::text_to_embedding;
use crate::l1_action::nt_core_llm::{LlmError, LlmRequest, LlmResponse, Usage};
use crate::l0_substrate::nt_core_span::{SpanKind, Tracer};
use crate::l1_action::nt_io::nt_io_provider::pool::nt_account_pool::{AccountPoolError};
use crate::l1_action::nt_io::nt_io_provider::gateway::routing::agent_routing::ModelTier;
use crate::l1_action::nt_io::nt_io_provider::health::circuit_breaker::BreakerState;
use crate::l1_action::nt_io::nt_io_provider::health::context_budget::estimate_tokens;
use crate::l1_action::nt_io::nt_io_provider::pool::nt_free_pool::global_free_pool;
use crate::l1_action::nt_io::nt_io_provider::health::rate_limiter::BrainTier;
use crate::l1_action::nt_io::nt_io_provider::common::privacy_guard::{egress_privacy_guard, ingress_privacy_guard, trust_from_name};
use crate::l1_action::nt_io::nt_io_provider::common::nt_privacy_mask::StreamRestorer;
use crate::l1_action::nt_io::nt_io_provider::gateway::types::{AttemptPhase, ProviderState};
use crate::l1_action::nt_io::nt_io_provider::gateway::resilience::ResponseCache;
use crate::l1_action::nt_io::nt_io_provider::gateway::CallEvent;
use crate::l1_action::nt_io::nt_io_provider::gateway::nt_context_composition::{
    composition_of, CallContext, CompositionReport,
};
use crate::l1_action::nt_io::nt_io_provider::common::factory::LlmProviderType;
use crate::l1_action::nt_io::nt_io_provider::routing::provider_swap::ProviderSwapManager;
use crate::l1_action::nt_io::nt_io_provider::catalog::provider_catalog::{CommunicationProfile, ProviderCategory};
use crate::l1_action::nt_io::nt_io_provider::catalog::provider_catalog::{
    lookup_provider_cost, parse_provider_model,
};
use super::routing::agent_routing::AgentRoutingTable;
use super::routing::pricing;
use super::GatewayV2;

// ═══════════════════════════════════════════════════════════════════
// 流式还原泵 — 把回复里的占位符换回真值
// ═══════════════════════════════════════════════════════════════════

/// 包装流式响应：逐 chunk 还原占位符，跨 chunk 的半个占位符先扣住。
///
/// 延迟策略：只有 `StreamRestorer` 扣着半个占位符时才把当前 chunk 压后，
/// 正常流（绝大多数 chunk）零额外延迟。流结束时把剩余字节附在最后一个 chunk。
fn restore_stream(
    mut rx: tokio::sync::mpsc::Receiver<Result<LlmResponse, LlmError>>,
) -> tokio::sync::mpsc::Receiver<Result<LlmResponse, LlmError>> {
    let (tx, out) = tokio::sync::mpsc::channel(32);
    tokio::spawn(async move {
        let mut restorer = StreamRestorer::new();
        let mut held: Option<Result<LlmResponse, LlmError>> = None;
        while let Some(mut item) = rx.recv().await {
            if let Ok(response) = item.as_mut() {
                response.content = restorer.push(&response.content);
            }
            if !restorer.has_pending() {
                if let Some(previous) = held.take() {
                    if tx.send(previous).await.is_err() {
                        return;
                    }
                }
                if tx.send(item).await.is_err() {
                    return;
                }
                continue;
            }
            match held.take() {
                Some(Ok(mut pending)) => match item {
                    Ok(response) => {
                        pending.content.push_str(&response.content);
                        held = Some(Ok(pending));
                    }
                    Err(err) => {
                        // 先放掉已扣住的正常内容，错误单独透传，不吞。
                        held = Some(Ok(pending));
                        if tx.send(Err(err)).await.is_err() {
                            return;
                        }
                    }
                },
                Some(other) => {
                    if tx.send(other).await.is_err() {
                        return;
                    }
                    held = Some(item);
                }
                None => held = Some(item),
            }
        }
        if let Some(mut last) = held {
            if let Ok(response) = last.as_mut() {
                response.content.push_str(&restorer.finish());
            }
            let _ = tx.send(last).await;
        }
    });
    out
}

// ═══════════════════════════════════════════════════════════════════
// Capability Coordinator — 能力自主协调层
// ═══════════════════════════════════════════════════════════════════

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum CapabilityIntent {
    LocalReasoning,
    GeneralReasoning,
    KnowledgeRetrieval,
    SensitiveWrite,
    AnonymousCommunication,
    DeepAnalysis,
}

impl CapabilityIntent {
    /// Map this intent to the required CommunicationProfile for provider selection.
    ///
    /// Note: Determines the network trust boundary for routing — Anonymous uses Tor,
    /// Proxied uses fixed SOCKS5, Open allows direct cloud connections.
    pub fn required_profile(&self) -> CommunicationProfile {
        match self {
            Self::LocalReasoning => CommunicationProfile::Anonymous,
            Self::GeneralReasoning => CommunicationProfile::Open,
            Self::KnowledgeRetrieval => CommunicationProfile::Open,
            Self::SensitiveWrite => CommunicationProfile::Proxied,
            Self::AnonymousCommunication => CommunicationProfile::Tor,
            Self::DeepAnalysis => CommunicationProfile::Open,
        }
    }

    /// Get the preferred provider category for this intent, if any.
    ///
    /// Note: Used by CapabilityCoordinator to narrow the provider pool before
    /// falling back to profile-based selection.
    pub fn preferred_category(&self) -> Option<ProviderCategory> {
        match self {
            Self::LocalReasoning => Some(ProviderCategory::Local),
            Self::DeepAnalysis => Some(ProviderCategory::Cloud),
            _ => None,
        }
    }

    /// Parse a string into a CapabilityIntent.
    ///
    /// Note: Accepts both snake_case and lowercase forms (e.g., "local_reasoning",
    /// "general-reasoning"). Returns None for unrecognized strings.
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s.trim().to_ascii_lowercase().as_str() {
            "local" | "local_reasoning" | "local-reasoning" => Self::LocalReasoning,
            "general" | "general_reasoning" | "general-reasoning" | "reason" => Self::GeneralReasoning,
            "retrieve" | "retrieval" | "knowledge" | "knowledge_retrieval" | "knowledge-retrieval" => Self::KnowledgeRetrieval,
            "write" | "sensitive" | "sensitive_write" | "sensitive-write" => Self::SensitiveWrite,
            "anonymous" | "anon" | "anonymous_communication" | "anonymous-communication" | "tor" => Self::AnonymousCommunication,
            "deep" | "deep_analysis" | "deep-analysis" | "analysis" => Self::DeepAnalysis,
            _ => return None,
        })
    }

    /// Return all possible CapabilityIntent variants.
    ///
    /// Note: Useful for iterating over intents during capability planning or UI generation.
    pub fn all() -> [CapabilityIntent; 6] {
        [Self::LocalReasoning, Self::GeneralReasoning, Self::KnowledgeRetrieval, Self::SensitiveWrite, Self::AnonymousCommunication, Self::DeepAnalysis]
    }
}

impl std::fmt::Display for CapabilityIntent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            Self::LocalReasoning => "local_reasoning",
            Self::GeneralReasoning => "general_reasoning",
            Self::KnowledgeRetrieval => "knowledge_retrieval",
            Self::SensitiveWrite => "sensitive_write",
            Self::AnonymousCommunication => "anonymous_communication",
            Self::DeepAnalysis => "deep_analysis",
        };
        write!(f, "{}", s)
    }
}

#[derive(Debug, Clone)]
pub struct CoordinationRequest {
    pub intent: CapabilityIntent,
    pub prompt: String,
    pub model: Option<String>,
}

impl CoordinationRequest {
    pub fn new(intent: CapabilityIntent, prompt: &str) -> Self {
        Self { intent, prompt: prompt.to_string(), model: None }
    }
}

#[derive(Debug)]
pub struct CoordinationOutcome {
    pub response: LlmResponse,
    pub used_profile: CommunicationProfile,
    /// **未接线规格**（nt-unwired-spec）：本字段零读点 ——
    ///    功能已**声明**但读者未实现。**不要删**（删掉即销毁规格）。
    pub degraded: bool,
    pub provider_name: String,
}

pub struct CapabilityCoordinator {
    pub gateway: GatewayV2,
    pub routing: AgentRoutingTable,
    pub swap: ProviderSwapManager,
}

impl CapabilityCoordinator {
    /// Create a new CapabilityCoordinator with the given gateway, routing table, and swap manager.
    ///
    /// Note: The routing table and swap manager should be pre-configured with the
    /// provider pool this coordinator will manage.
    pub fn new(gateway: GatewayV2, routing: AgentRoutingTable, swap: ProviderSwapManager) -> Self {
        Self { gateway, routing, swap }
    }

    /// Ensure default sub-grids exist for profile-based routing.
    ///
    /// Note: Creates anonymous-local, proxied-cloud, and open-all sub-grids if none
    /// are registered. Idempotent — safe to call multiple times.
    pub fn ensure_default_sub_grids(&self) {
        let grids = self.gateway.list_sub_grids();
        if grids.is_empty() {
            self.gateway.compose_sub_grid("anonymous-local", CommunicationProfile::Anonymous, false);
            self.gateway.compose_sub_grid("proxied-cloud", CommunicationProfile::Proxied, false);
            self.gateway.compose_sub_grid("open-all", CommunicationProfile::Open, false);
        }
    }

    /// Get the capability plan (ordered tool/stage names) for a given intent.
    ///
    /// Note: The plan defines which capability stages should be executed in order.
    /// Used by the execution pipeline to sequence operations for each intent type.
    pub fn capability_plan(intent: CapabilityIntent) -> Vec<&'static str> {
        match intent {
            CapabilityIntent::LocalReasoning => vec!["local_reasoning", "reason", "generate"],
            CapabilityIntent::GeneralReasoning => vec!["reason", "generate", "coordinate"],
            CapabilityIntent::KnowledgeRetrieval => vec!["retrieve", "search", "reason"],
            CapabilityIntent::SensitiveWrite => vec!["mutate", "send", "verify"],
            CapabilityIntent::AnonymousCommunication => vec!["send", "communicate", "shield"],
            CapabilityIntent::DeepAnalysis => vec!["plan", "decompose", "critique", "simulate"],
        }
    }

    /// Coordinate an LLM request through the capability pipeline.
    ///
    /// Note: Real implementation needs — routes request to best provider for intent,
    /// executes via `complete_for_profile_detailed`, and records success/failure for
    /// provider swap decisions. Consider: adding request timeout enforcement,
    /// response validation, and provider-specific header injection.
    pub async fn coordinate(&mut self, req: &CoordinationRequest) -> Result<CoordinationOutcome, LlmError> {
        self.ensure_default_sub_grids();
        let profile = req.intent.required_profile();
        let preferred = req.intent.preferred_category();
        let routed_provider = preferred.and_then(|cat| self.find_provider_by_category(cat));
        let provider_name = if let Some(name) = routed_provider {
            name
        } else {
            match self.gateway.select_best_for_profile(profile).await {
                Some(name) => name,
                None => self.gateway.default_provider_name(),
            }
        };
        let llm_req = LlmRequest {
            model: req.model.clone().unwrap_or_else(|| {
                let (_, model) = self.routing.route_for(provider_name.as_str());
                model.clone()
            }),
            ..LlmRequest::new(provider_name.as_str(), &req.prompt)
        };
        let result = self.gateway.complete_for_profile_detailed(profile, &llm_req).await;
        match result {
            Ok((resp, actual_profile, actual_provider)) => {
                let degraded = actual_profile != profile;
                if !degraded {
                    self.swap.record_success(
                        LlmProviderType::from_name(provider_name.as_str()).unwrap_or(LlmProviderType::OpenAI),
                        0.0,
                    );
                }
                Ok(CoordinationOutcome { response: resp, used_profile: actual_profile, degraded, provider_name: actual_provider })
            }
            Err(e) => {
                self.swap.record_error(
                    LlmProviderType::from_name(provider_name.as_str()).unwrap_or(LlmProviderType::OpenAI),
                    &e,
                );
                Err(e)
            }
        }
    }

    /// Find the first registered provider matching the given category.
    ///
    /// Note: Real implementation needs — linear scan of providers. Consider:
    /// maintaining a category→provider index for O(1) lookup, and handling
    /// providers with multiple category mappings.
    fn find_provider_by_category(&self, category: ProviderCategory) -> Option<String> {
        self.gateway.providers().into_iter().find(|name| {
            self.gateway.category_of(name).map(|c| c == category).unwrap_or(false)
        })
    }
}

impl Default for CapabilityCoordinator {
    fn default() -> Self {
        Self::new(GatewayV2::new(), AgentRoutingTable::new("default", "default"), ProviderSwapManager::new(vec![]))
    }
}

// ═══════════════════════════════════════════════════════════════════
// Execution — 请求执行与重试
// ═══════════════════════════════════════════════════════════════════

/// Check if an error message indicates a maintenance window.
///
/// Note: Real implementation needs — string matching is fragile. Consider using
/// structured error codes from provider APIs instead of parsing error messages.
fn is_maintenance_window(msg: &str) -> bool {
    let m = msg.to_ascii_lowercase();
    m.contains("switching to new models")
        || m.contains("retrying in")
        || (m.contains("maintenance") && m.contains("window"))
        || m.contains("temporarily unavailable for maintenance")
}

/// Calculate exponential backoff delay with jitter.
///
/// Note: Real implementation needs — the jitter is uniform random [0, delay]. Consider
/// decorrelated jitter (AWS-style) for better spread, and per-provider backoff state
/// to avoid thundering herd when multiple requests retry simultaneously.
fn exponential_backoff(attempt: u32, base_ms: u64, cap_ms: u64) -> u64 {
    let exp = 2u64.saturating_pow(attempt);
    let delay = base_ms.saturating_mul(exp).min(cap_ms);
    let jitter = (rand::random::<f64>() * delay as f64) as u64;
    delay.saturating_add(jitter)
}

/// Check if an error message indicates the model is unavailable (not found, deprecated, etc.).
///
/// Note: Real implementation needs — string matching covers common patterns but may miss
/// provider-specific error formats. Consider: maintaining a per-provider error code mapping,
/// and distinguishing between temporary unavailability vs permanent model removal.
fn is_model_unavailable(msg: &str) -> bool {
    let m = msg.to_ascii_lowercase();
    m.contains("model not found")
        || m.contains("model does not exist")
        || m.contains("model_unavailable")
        || m.contains("model unavailable")
        || m.contains("unknown model")
        || m.contains("model is not available")
        || m.contains("no model named")
        || m.contains("model not supported")
        || m.contains("model '") && (m.contains("not found") || m.contains("does not exist"))
        || (m.contains("the model") && (m.contains("does not exist") || m.contains("not exist")))
        || (m.contains("currently not available") && m.contains("model"))
        || m.contains("decommissioned")
        || m.contains("no longer available")
        || m.contains("invalid model")
        || (m.contains("404") && m.contains("model"))
}

impl GatewayV2 {
    /// Execute a single LLM call to a named provider with full middleware stack.
    ///
    /// Note: Real implementation needs — this is the core call path. It handles:
    /// - Model name stripping (removes provider prefix)
    /// - Tiered semaphore acquisition (Big vs Triage concurrency)
    /// - Adaptive pacing (rate limiting based on success/failure)
    /// - Egress privacy guard (scrub secrets and internal fingerprints)
    /// - Plugin pre/post hooks
    /// - Telemetry recording
    ///   Consider adding: request timeout enforcement, response validation,
    ///   and provider-specific header injection.
    pub(crate) async fn call_provider(&self, name: &str, request: &LlmRequest) -> Result<LlmResponse, LlmError> {
        self.call_provider_traced(name, request).await.0
    }

    /// 同 `call_provider`，但同时返回本次出口的上下文账（压缩账 + 组成账，
    /// 供 `fire_event` 写入出口账）。
    ///
    /// 早退路径（provider 不存在 / 隐私闸 / 插件中止）返回 `CallContext::default()`；
    /// provider 调用失败但压缩/组成已发生时仍保留该账（可由 `success=false` 区分）。
    async fn call_provider_traced(
        &self,
        name: &str,
        request: &LlmRequest,
    ) -> (Result<LlmResponse, LlmError>, CallContext) {
        let provider = {
            let guard = self.providers.read().unwrap_or_else(|e| e.into_inner());
            guard.get(name).cloned().or_else(|| {
                name.split('/').next().and_then(|p| guard.get(p).cloned())
            })
        };
        let Some(provider) = provider else {
            return (
                Err(LlmError::Unknown(format!("Provider '{}' not found", name))),
                CallContext::default(),
            );
        };

        let stripped = request.model.strip_prefix(&format!("{}/", name)).map(|m| m.to_string()).or_else(|| {
            if name.contains('/') && request.model.starts_with(&format!("{}/", name)) {
                request.model.strip_prefix(&format!("{}/", name)).map(|m| m.to_string())
            } else {
                None
            }
        });
        let mut req = request.clone();
        if req.model == name {
            req.model.clear();
        }
        let final_model = if let Some(m) = stripped {
            if m.is_empty() {
                crate::l1_action::nt_io::nt_io_provider::provider_catalog::lookup_provider(name.split('/').next().unwrap_or(name))
                    .map(|info| info.default_model.to_string())
                    .unwrap_or_else(|| req.model.clone())
            } else {
                m
            }
        } else if req.model.is_empty() {
            if name.contains('/') {
                name.split('/').skip(1).collect::<Vec<_>>().join("/")
            } else {
                crate::l1_action::nt_io::nt_io_provider::provider_catalog::lookup_provider(name)
                    .map(|info| info.default_model.to_string())
                    .unwrap_or_else(|| "auto".to_string())
            }
        } else {
            req.model.clone()
        };
        req.model = final_model;

        let tier = if ModelTier::parse(&req.model) >= ModelTier::Capable {
            BrainTier::Big
        } else {
            BrainTier::Triage
        };
        let gate_wait = {
            loop {
                let acquired = self.tiered_semaphore.lock().unwrap_or_else(|e| e.into_inner()).try_acquire(tier);
                if acquired { break; }
                tokio::time::sleep(std::time::Duration::from_millis(20)).await;
            }
            self.adaptive_pacer.lock().unwrap_or_else(|e| e.into_inner()).gate()
        };
        if gate_wait > 0 {
            tokio::time::sleep(std::time::Duration::from_millis(gate_wait)).await;
        }
        if let Err(reason) = egress_privacy_guard(&mut req, trust_from_name(name), name) {
            return (Err(LlmError::InvalidRequest(reason)), CallContext::default());
        }
        if let Ok(plugins) = self.plugin_manager.read() {
            let mut ctx = super::observability::RequestContext {
                provider: name.to_string(),
                model: req.model.clone(),
                headers: std::collections::HashMap::new(),
                body: serde_json::to_vec(&req).unwrap_or_else(|e| {
                    log::warn!("[gateway] failed to serialize request for plugin hook: {}", e);
                    Vec::new()
                }),
                timestamp: std::time::Instant::now(),
            };
            if let Err(e) = plugins._run_pre_request(&mut ctx) {
                return (
                    Err(LlmError::Unknown(format!("Plugin pre_request aborted: {:?}", e))),
                    CallContext::default(),
                );
            }
        }
        let (shrunk, shrink) = super::nt_context_shrink::shrink_request_with_stats(&req);
        // 组成账按**实际发出**的请求统计（压缩之后），不是压缩前的原始请求。
        let composition = composition_of(shrunk.as_ref());
        let result = provider.complete(shrunk.as_ref()).await;
        // 入站还原：出站时换成的占位符在这里换回真值（未开启掩码时是恒等变换）。
        let result = result.map(|mut response| {
            response.content = ingress_privacy_guard(&response.content);
            response
        });
        match &result {
            Ok(response) => {
                if let Ok(plugins) = self.plugin_manager.read() {
                    let mut ctx = super::observability::ResponseContext {
                        provider: name.to_string(),
                        status: 200,
                        headers: std::collections::HashMap::new(),
                        body: serde_json::to_vec(response).unwrap_or_else(|e| {
                            log::warn!("[gateway] failed to serialize response for plugin hook: {}", e);
                            Vec::new()
                        }),
                        latency: std::time::Duration::from_millis(0),
                    };
                    if let Err(e) = plugins._run_post_response(&mut ctx) {
                        log::warn!("[gateway] post_response plugin hook failed: {:?}", e);
                    }
                }
            }
            Err(e) => {
                if let Ok(plugins) = self.plugin_manager.read() {
                    let mut ctx = super::observability::ErrorContext {
                        provider: name.to_string(),
                        error: e.to_string(),
                        retry_count: 0,
                        timestamp: std::time::Instant::now(),
                    };
                    if let Err(e) = plugins._run_on_error(&mut ctx) {
                        log::warn!("[gateway] on_error plugin hook failed: {:?}", e);
                    }
                }
            }
        }
        if let Ok(response) = result.as_ref() {
            crate::l0_substrate::nt_core_telemetry::global_provider_usage_ledger()
                .record_provider_usage(name, &response.usage);
        }
        {
            self.tiered_semaphore.lock().unwrap_or_else(|e| e.into_inner()).release(tier);
            let mut pacer = self.adaptive_pacer.lock().unwrap_or_else(|e| e.into_inner());
            match &result {
                Ok(_) => pacer.on_ok(),
                Err(e) => {
                    let msg = e.to_string();
                    if crate::l1_action::nt_io::nt_io_provider::gateway::is_quota_exhaustion(&msg) || msg.contains("rate limit") || msg.contains("429") {
                        pacer.on_rate_limited();
                    } else {
                        pacer.on_ok();
                    }
                }
            }
        }
        let _ = gate_wait;
        (result, CallContext::new(shrink, composition))
    }

    /// Execute a single LLM call to a named provider with full middleware stack.
    ///
    /// Note: Real implementation needs — this is a thin wrapper around `call_provider`.
    /// Consider: adding request/response logging, timeout enforcement, and metrics
    /// collection for single-provider calls (without fallback).
    pub async fn complete_single(&self, provider_name: &str, request: &LlmRequest) -> Result<LlmResponse, LlmError> {
        self.call_provider(provider_name, request).await
    }

    /// Complete a request using account pool rotation (for providers with multiple API keys).
    ///
    /// Note: Real implementation needs — this method leases an account from the pool,
    /// executes the call, and records success/failure for the lease. Rate-limited
    /// accounts are quarantined. Consider adding: account-level cost tracking,
    /// concurrent lease limits per account, and account health scoring.
    pub async fn complete_with_account_pool(&self, provider: &str, request: &LlmRequest) -> Result<LlmResponse, LlmError> {
        let scope = if provider.is_empty() {
            request.model.split('/').next().map(|s| s.to_string()).unwrap_or_default()
        } else {
            provider.to_string()
        };
        if scope.is_empty() {
            return Err(LlmError::Unknown("account_pool: cannot infer provider scope from empty model".to_string()));
        }
        let lease = {
            let pool = self.account_pool.lock().unwrap_or_else(|e| { log::warn!("[gateway] account_pool Mutex poisoned: {}", e); e.into_inner() });
            match pool.select(&scope) {
                Ok(lease) => lease,
                Err(AccountPoolError::NoAccounts(_)) => return Err(LlmError::Unknown(format!("account_pool: no accounts registered for provider '{scope}'"))),
                Err(AccountPoolError::NoHealthyAccount(_)) => return Err(LlmError::RateLimit(format!("account_pool: all accounts for '{scope}' are quarantined/unavailable"))),
                Err(AccountPoolError::Saturated(_)) => return Err(LlmError::RateLimit(format!("account_pool: account concurrency cap reached for '{scope}'"))),
            }
        };
        let account_name = lease.account_name().to_string();
        let result = self.call_provider(&account_name, request).await;
        let pool = self.account_pool.lock().unwrap_or_else(|e| { log::warn!("[gateway] account_pool Mutex poisoned: {}", e); e.into_inner() });
        match &result {
            Ok(_) => { pool.record_success(&account_name); }
            Err(LlmError::RateLimit(_)) => {
                log::warn!("[gateway] account '{}' rate-limited → quarantine ({}s cooldown)", account_name, pool.config().quarantine_cooldown.as_secs());
                pool.quarantine(&account_name);
            }
            Err(_) => { pool.record_failure(&account_name); }
        }
        let _ = lease;
        result
    }

    /// Complete a request with automatic provider selection and fallback chain.
    ///
    /// Note: Real implementation needs — this is the primary entry point for LLM calls.
    /// It checks exact cache, semantic cache, response cache, then falls back to
    /// provider selection with quota-aware fallback. Consider: adding request
    /// deduplication for concurrent identical requests, and streaming support.
    pub async fn complete_with_selection(&self, request: &LlmRequest) -> Result<SelectionResult, LlmError> {
        self.ensure_pool_sufficient(3, 60).await;
        let prompt_key: String = self.prompt_cache_key(request);
        if let Ok(cache) = self.cache.lock() {
            if let Some(cached) = cache.get_exact(&request.model, &prompt_key) {
                if let Ok(response) = serde_json::from_str::<LlmResponse>(&cached) {
                    return Ok(SelectionResult { response, provider: "cache".to_string() });
                }
            }
        }
        if self.semantic_cache_enabled {
            // F1 止血（2026-10-19, D 审计）：默认不进语义层 —— 字符直方图 0.98
            // 阈值在共享大系统提示下跨问题误命中（30/30 实测）。
            let embedding = text_to_embedding(&self.prompt_text(request));
            if let Ok(mut cache) = self.cache.lock() {
                if let Some(cached) = cache.get_semantic(&embedding) {
                    if let Ok(response) = serde_json::from_str::<LlmResponse>(cached) {
                        return Ok(SelectionResult { response, provider: "cache".to_string() });
                    }
                }
            }
        }
        if self.response_cache_enabled {
            let rc_key = ResponseCache::key_for_request(&request.model, &self.prompt_cache_key(request));
            if let Ok(mut rc) = self.response_cache.lock() {
                if let Some(cached) = rc.cache(&rc_key) {
                    rc.pin(&rc_key);
                    if let Ok(response) = serde_json::from_str::<LlmResponse>(&cached) {
                        return Ok(SelectionResult { response, provider: "cache".to_string() });
                    }
                }
            }
        }
        let mut telemetry_span = match self.tracer.read() {
            Ok(guard) => guard.as_ref().map(|t| {
                let span = t.start_span("llm.complete", SpanKind::Llm);
                span.set_gen_ai_request_model(&request.model);
                span.set_gen_ai_system("neotrix-gateway");
                span
            }),
            _ => None,
        };
        {
            if self.cost_budget_per_query > 0.0 {
                // P4-B 2026-10-19: 价源统一到模型级牌价 `routing::pricing`
                // （此前用 provider 级目录价默认 0.002，与出口账口径不一致）。
                // 口径 = 输入侧（与既有语义一致）：预算闸是**请求前哨**；
                // 输出侧由 CostTracker/出口账事后记账。若把 `max_tokens`
                // 上限（默认 4096）一并估算，会把正常请求全部误判超预算。
                let budget_model = if request.model.is_empty()
                    || request.model.eq_ignore_ascii_case("auto")
                {
                    self.resolve_default_model_sync()
                } else {
                    request.model.clone()
                };
                let estimated_cost = self.estimated_query_cost_usd(&budget_model, request);
                if estimated_cost > self.cost_budget_per_query {
                    return Err(LlmError::Unknown(format!("Cost budget exceeded: ${:.4} > ${:.4}", estimated_cost, self.cost_budget_per_query)));
                }
            }
        }
        let mut used_names: Vec<String> = Vec::new();
        let chain = self.quota_aware_fallback_chain(&request.model, &used_names, 3);
        let mut fatal_error: Option<LlmError> = None;
        // 溢出反应产物（窗口/请求侧）：一旦某 provider 报 context_length_exceeded，
        // 本链后续一律改用「装得下」的版本 —— 目标是让对话不断，而不是让每个候选
        // 各自撞一次墙。None = 未发生过溢出 ⇒ 与改动前逐字节一致。
        let mut overflow_request: Option<LlmRequest> = None;

        for name in chain {
            if used_names.contains(&name) { continue; }
            used_names.push(name.clone());
            let start = Instant::now();
            {
                let mut states = self.states.write().unwrap_or_else(|e| { log::warn!("[gateway] states RwLock poisoned: {}", e); e.into_inner() });
                if let Some(state) = states.get_mut(&name) {
                    if !state.rate_limiter.allow_request(20.0) { continue; }
                }
            }
            let (result, callctx) = self
                .call_provider_traced(&name, overflow_request.as_ref().unwrap_or(request))
                .await;
            let elapsed = start.elapsed().as_millis() as f64;
            match result {
                Ok(response) => {
                    let token_count = response.usage.total_tokens;
                    {
                        let mut states = self.states.write().unwrap_or_else(|e| { log::warn!("[gateway] states RwLock poisoned: {}", e); e.into_inner() });
                        if let Some(state) = states.get_mut(&name) {
                            state.record_success(elapsed, token_count);
                            state.rate_limiter.record_usage(token_count as f64);
                        }
                    }
                    self.fire_event(&name, true, elapsed, token_count, &request.model, AttemptPhase::Normal, response.usage, callctx);
                    if let Ok(guard) = self.tracer.read() {
                        if let Some(tracer) = guard.as_ref() {
                            if let Some(span) = telemetry_span.take() { tracer.end_span(span); }
                        }
                    }
                    {
                        let states = self.states.read().unwrap_or_else(|e| { log::warn!("[gateway] states RwLock poisoned: {}", e); e.into_inner() });
                        if let Some(state) = states.get(&name) {
                            if state.is_free {
                                if let Err(e) = global_free_pool().record_usage(&name, token_count as u64) {
                                    log::warn!("[gateway] free pool usage recording failed: {}", e);
                                }
                            }
                        }
                    }
                    if let Ok(mut ct) = self.cost_tracker.write() {
                        if let Some(ref mut tracker) = *ct { tracker.record(&request.model, response.usage.prompt_tokens.into(), response.usage.completion_tokens.into()); }
                    }
                    let response = self.heal_and_cache_response(request, response);
                    // P2 影子必要性闸门：成功补全后打标（纯观测，绝不改响应）。
                    super::necessity::note_necessity_shadow(request, &response, &name);
                    self.tag_generation(request, &response, &name, elapsed, token_count, true);
                    if let Ok(mut cache) = self.cache.lock() {
                        if let Ok(serialized) = serde_json::to_string(&response) {
                            if self.semantic_cache_enabled {
                                cache.set_with_embedding(&request.model, &prompt_key, serialized, text_to_embedding(&self.prompt_text(request)));
                            } else {
                                // F1 止血：只写 exact 层；不向语义索引投毒（同一索引 subgrid 在读）。
                                cache.set_exact(&request.model, &prompt_key, serialized);
                            }
                        }
                    }
                    return Ok(SelectionResult { response, provider: name });
                }
                Err(err) => {
                    let error_msg = err.to_string();
                    let is_quota_exhausted = crate::l1_action::nt_io::nt_io_provider::gateway::is_quota_exhaustion(&error_msg);
                    {
                        let mut states = self.states.write().unwrap_or_else(|e| { log::warn!("[gateway] states RwLock poisoned: {}", e); e.into_inner() });
                        if let Some(state) = states.get_mut(&name) {
                            if is_quota_exhausted {
                                state.mark_quota_exhausted();
                            } else if is_maintenance_window(&error_msg) {
                                state.circuit_breaker.force_open_secs(1800);
                            } else if is_model_unavailable(&error_msg) {
                                state.lock_model(&request.model, 1800);
                                state.record_failure(elapsed);
                            } else {
                                state.record_failure(elapsed);
                            }
                        }
                    }
                    self.fire_event(&name, false, elapsed, 0, &request.model, AttemptPhase::Normal, Usage::default(), callctx);
                    // ── 溢出反应（窗口/请求侧，2026-10-29）──
                    // 目标是「对话不因 context_length_exceeded 中断」：先压请求，压不进
                    // 就动本地窗口（扩/缩一档），然后本链改用装得下的版本继续试。
                    // 非溢出错误 ⇒ recover 直接返回 None，路径与改动前一致。
                    if let Some(adjusted) = super::nt_ctx_overflow::recover(&name, request, &err).await {
                        log::info!(
                            "[gateway] overflow recovered on '{}' — chain continues with fitted request",
                            name
                        );
                        overflow_request = Some(adjusted);
                        continue;
                    }
                    if matches!(err, LlmError::Authentication(_) | LlmError::InvalidRequest(_)) {
                        fatal_error = Some(err);
                        break;
                    }
                    let error_type = if is_quota_exhausted {
                        ErrorType::Unknown("quota exhausted — provider tripped, skip retry".to_string())
                    } else if error_msg.contains("rate limit") || error_msg.contains("429") {
                        ErrorType::RateLimit { retry_after: None }
                    } else if error_msg.contains("timeout") || error_msg.contains("timed out") {
                        ErrorType::Timeout { elapsed_ms: elapsed as u64 }
                    } else if error_msg.contains("50") || error_msg.contains("server error") {
                        ErrorType::ServerError { code: 500 }
                    } else {
                        ErrorType::Unknown(error_msg.clone())
                    };
                    let ctx = ErrorContext {
                        error_type, attempt: used_names.len(), max_retries: 3, model: request.model.clone(),
                        available_models: self.providers.read().unwrap_or_else(|e| e.into_inner()).keys().cloned().collect(),
                        prompt: request.messages.iter().map(|m| m.content.clone()).collect::<Vec<_>>().join("\n"),
                        prompt_variants: Vec::new(), state_snapshot: None, token_budget_remaining: 0,
                        elapsed_ms: elapsed as u64, metadata: HashMap::new(),
                    };
                    let action = self.recovery.write().unwrap_or_else(|e| { log::warn!("[gateway] recovery RwLock poisoned: {}", e); e.into_inner() }).handle(&ctx);
                    if let RecoveryAction::Retry { delay_ms, .. } = action {
                        if delay_ms > 0 { tokio::time::sleep(Duration::from_millis(delay_ms)).await; }
                        continue;
                    }
                }
            }
        }

        let result = match fatal_error {
            Some(f) => Err(f),
            // 最后一搏也用「装得下」的版本：链上只有本地一个 provider 时（桌面单机
            // 的常态），若不带上反应层的产物，原请求会在 aggressive retry 里**再撞
            // 一次同一个墙** —— 那就等于没修。
            None => {
                self.attempt_aggressive_retry(overflow_request.as_ref().unwrap_or(request))
                    .await
            }
        };
        if let Ok(guard) = self.tracer.read() {
            if let Some(tracer) = guard.as_ref() {
                if let Some(span) = telemetry_span.take() { tracer.end_span(span); }
            }
        }
        if let Ok(ref selection) = result {
            if let Ok(mut ct) = self.cost_tracker.write() {
                if let Some(ref mut tracker) = *ct { tracker.record(&request.model, selection.response.usage.prompt_tokens.into(), selection.response.usage.completion_tokens.into()); }
            }
        }
        result
    }

    async fn attempt_aggressive_retry(&self, request: &LlmRequest) -> Result<SelectionResult, LlmError> {
        let provider_names: Vec<String> = {
            let states = self.states.read().unwrap_or_else(|e| { log::warn!("[gateway] states RwLock poisoned: {}", e); e.into_inner() });
            states.keys().cloned().collect()
        };
        if provider_names.is_empty() {
            return Err(LlmError::Unknown("No providers available for aggressive retry".to_string()));
        }
        let set_aggressive: Vec<(String, u64)> = {
            let states = self.states.read().unwrap_or_else(|e| { log::warn!("[gateway] states RwLock poisoned: {}", e); e.into_inner() });
            provider_names.iter().filter_map(|name| {
                states.get(name).and_then(|s| {
                    if matches!(s.circuit_breaker.state(), BreakerState::Open) {
                        let saved = s.circuit_breaker.half_open_max_probes();
                        Some((name.clone(), saved))
                    } else { None }
                })
            }).collect()
        };
        {
            let mut states = self.states.write().unwrap_or_else(|e| { log::warn!("[gateway] states RwLock poisoned: {}", e); e.into_inner() });
            for (name, _) in &set_aggressive {
                if let Some(state) = states.get_mut(name) {
                    state.circuit_breaker.set_half_open_max_probes(5);
                    state.circuit_breaker.cooldown_reset();
                }
            }
        }
        for name in &provider_names {
            {
                let mut states = self.states.write().unwrap_or_else(|e| { log::warn!("[gateway] states RwLock poisoned: {}", e); e.into_inner() });
                if let Some(state) = states.get_mut(name) {
                    if !state.rate_limiter.allow_request(10.0) { continue; }
                }
            }
            let start = Instant::now();
            let (result, callctx) = self.call_provider_traced(name, request).await;
            let elapsed = start.elapsed().as_millis() as f64;
            match result {
                Ok(response) => {
                    let token_count = response.usage.total_tokens;
                    {
                        let mut states = self.states.write().unwrap_or_else(|e| { log::warn!("[gateway] states RwLock poisoned: {}", e); e.into_inner() });
                        if let Some(state) = states.get_mut(name) {
                            state.record_success(elapsed, token_count);
                            let saved = set_aggressive.iter().find(|(n, _)| n == name).map(|(_, s)| *s);
                            state.circuit_breaker.set_half_open_max_probes(saved.unwrap_or(3));
                        }
                    }
                    self.fire_event(name, true, elapsed, token_count, &request.model, AttemptPhase::AggressiveRetry, response.usage, callctx);
                    {
                        let states = self.states.read().unwrap_or_else(|e| { log::warn!("[gateway] states RwLock poisoned: {}", e); e.into_inner() });
                        if let Some(state) = states.get(name) {
                            if state.is_free {
                                if let Err(e) = global_free_pool().record_usage(name, token_count as u64) {
                                    log::warn!("[gateway] free pool usage recording failed: {}", e);
                                }
                            }
                        }
                    }
                    let response = self.heal_and_cache_response(request, response);
                    // P2 影子必要性闸门：成功补全后打标（纯观测，绝不改响应）。
                    super::necessity::note_necessity_shadow(request, &response, name);
                    self.tag_generation(request, &response, name, elapsed, token_count, true);
                    if let Ok(mut cache) = self.cache.lock() {
                        if let Ok(serialized) = serde_json::to_string(&response) {
                            if self.semantic_cache_enabled {
                                cache.set_with_embedding(&request.model, &self.prompt_cache_key(request), serialized, text_to_embedding(&self.prompt_text(request)));
                            } else {
                                // F1 止血：只写 exact 层（同 normal 出口口径）。
                                cache.set_exact(&request.model, &self.prompt_cache_key(request), serialized);
                            }
                        }
                    }
                    return Ok(SelectionResult { response, provider: name.clone() });
                }
                Err(err) => {
                    log::warn!("[gateway] Aggressive retry failed for '{}': {}", name, err);
                    {
                        let mut states = self.states.write().unwrap_or_else(|e| { log::warn!("[gateway] states RwLock poisoned: {}", e); e.into_inner() });
                        if let Some(state) = states.get_mut(name) {
                            state.record_failure(elapsed);
                            state.circuit_breaker.set_half_open_max_probes(3);
                        }
                    }
                    self.fire_event(name, false, elapsed, 0, &request.model, AttemptPhase::AggressiveRetry, Usage::default(), callctx);
                }
            }
        }
        {
            let mut states = self.states.write().unwrap_or_else(|e| { log::warn!("[gateway] states RwLock poisoned: {}", e); e.into_inner() });
            for (name, saved) in &set_aggressive {
                if let Some(state) = states.get_mut(name) {
                    state.circuit_breaker.set_half_open_max_probes(*saved);
                }
            }
        }
        Err(LlmError::Unknown("Aggressive retry exhausted — all providers failed".to_string()))
    }

    /// Execute a streaming LLM call with automatic provider selection and fallback.
    ///
    /// 记账（2026-10-19 流式记账回填）：返回的 receiver 经 `meter_stream_usage` 泵透传 ——
    /// 流终了时按非流式同一口径补账（ProviderState 健康/速率、免费池、cost_tracker）。
    ///
    /// Note: Real implementation needs — Consider: timeout per chunk,
    /// stream error recovery (reconnect on dropped chunks), and backpressure handling
    /// when the receiver is slow to consume.
    pub async fn stream_complete_with_selection(&self, request: &LlmRequest) -> Result<tokio::sync::mpsc::Receiver<Result<LlmResponse, LlmError>>, LlmError> {
        self.ensure_pool_sufficient(3, 60).await;
        if self.cost_budget_per_query > 0.0 {
            let prompt_tokens = estimate_tokens(&self.prompt_text(request));
            let cost_estimate = (prompt_tokens as f64 / 1000.0) * 0.002;
            if cost_estimate > self.cost_budget_per_query {
                log::warn!("[gateway] stream cost estimate ${:.4} exceeds budget ${:.4}", cost_estimate, self.cost_budget_per_query);
            }
        }
        let mut used_names: Vec<String> = Vec::new();
        let chain = self.quota_aware_fallback_chain(&request.model, &used_names, 3);
        for name in chain {
            if used_names.contains(&name) { continue; }
            used_names.push(name.clone());
            {
                let mut states = self.states.write().unwrap_or_else(|e| { log::warn!("[gateway] states RwLock poisoned: {}", e); e.into_inner() });
                if let Some(state) = states.get_mut(&name) {
                    if !state.rate_limiter.allow_request(20.0) { continue; }
                }
            }
            let (result, callctx) = self.call_provider_stream(&name, request).await;
            match result {
                Ok(result) => {
                    // 流式事件不在受理时 fire：此刻 success/tokens 均未知（旧实现
                    // 恒报 success=true、tokens=0，流后来失败也不改）。改由
                    // `meter_stream_usage` 在流终了按真值 fire 一次。
                    // 2026-10-19 流式记账回填：透传不改消费者，泵任务在流终了时补账。
                    // P2 影子闸门：受理时快照（env 只读一次），流终了由泵落账。
                    return Ok(self.meter_stream_usage(
                        result,
                        &name,
                        &request.model,
                        super::necessity::shadow_capture(request, true),
                        AttemptPhase::Normal,
                        callctx,
                    ));
                }
                Err(LlmError::RateLimit(_)) => {
                    { let mut states = self.states.write().unwrap_or_else(|e| { log::warn!("[gateway] states RwLock poisoned: {}", e); e.into_inner() }); if let Some(state) = states.get_mut(&name) { state.record_failure(0.0); } }
                    self.fire_event(&name, false, 0.0, 0, &request.model, AttemptPhase::Normal, Usage::default(), callctx);
                    continue;
                }
                Err(err @ (LlmError::Authentication(_) | LlmError::InvalidRequest(_))) => {
                    { let mut states = self.states.write().unwrap_or_else(|e| { log::warn!("[gateway] states RwLock poisoned: {}", e); e.into_inner() }); if let Some(state) = states.get_mut(&name) { state.record_failure(0.0); } }
                    self.fire_event(&name, false, 0.0, 0, &request.model, AttemptPhase::Normal, Usage::default(), callctx);
                    return Err(err);
                }
                Err(err) => {
                    let err_msg = err.to_string();
                    if err.is_quota_exhaustion() {
                        self.states_write(|states: &mut HashMap<String, ProviderState>| {
                            if let Some(state) = states.get_mut(&name) { state.circuit_breaker.force_open(); }
                        });
                    }
                    { let mut states = self.states.write().unwrap_or_else(|e| { log::warn!("[gateway] states RwLock poisoned: {}", e); e.into_inner() }); if let Some(state) = states.get_mut(&name) { if is_model_unavailable(&err_msg) { state.lock_model(&request.model, 1800); } state.record_failure(0.0); } }
                    self.fire_event(&name, false, 0.0, 0, &request.model, AttemptPhase::Normal, Usage::default(), callctx);
                    if used_names.len() >= 3 { break; }
                }
            }
        }
        self.attempt_aggressive_retry_stream(request).await
    }

    /// 流式记账回填泵（2026-10-19）。
    ///
    /// 背景：非流式路径在 `complete_with_selection` 的 Ok/Err 两臂内同步记四账
    /// （ProviderState 健康/速率限流、免费池、cost_tracker）；流式路径此前直接返回
    /// provider 的 channel，调用结束后零记账 ⇒ 经 gateway 的流式调用对四账不可见
    /// （token 记账黑洞）。本方法不改 provider 契约、不改消费者：把 provider 流包一层
    /// 透传泵，流终了时按非流式同一口径补账。
    ///
    /// 口径（与非流式两臂对齐）：
    /// - 观测到 Err 块 ⇒ 按非流式 Err 口径仅 `record_failure(elapsed)`，不记 usage 账；
    /// - 否则 ⇒ `record_success(elapsed, tokens)` + 速率限流记录真实 tokens；
    ///   `is_free` 源 ⇒ 免费池 `record_usage(name, tokens)`；cost_tracker 配置了才记；
    /// - usage 取**最后一个 `total_tokens > 0` 的块**（流式契约：终块携带累计 usage）；
    ///   观测不到 usage 时 tokens=0，不臆造（记账诚实化）。
    /// - 消费者提前弃流（send 失败）⇒ 仍按已观测 usage 补账：token 消耗是既成事实。
    /// - observer 事件：受理时不 fire（success/tokens 此刻未知）；本泵在流终了按
    ///   真值 fire 一次（含 usage 分解）。旧实现受理即报 success=true、tokens=0，
    ///   流后来失败也不改 —— 出口账无法用于成功率/成本对账。
    /// - P2 影子闸门：流终了按块聚合落一条 `necessity_shadow` 账（仅开关开启时；
    ///   `shadow_capture` 已在受理时快照，泵内不再读 env）。
    pub(crate) fn meter_stream_usage(
        &self,
        inner: tokio::sync::mpsc::Receiver<Result<LlmResponse, LlmError>>,
        provider_name: &str,
        model: &str,
        necessity: Option<(super::necessity::NecessityFeatures, std::path::PathBuf)>,
        phase: AttemptPhase,
        ctx: CallContext,
    ) -> tokio::sync::mpsc::Receiver<Result<LlmResponse, LlmError>> {
        let states = std::sync::Arc::clone(&self.states);
        let cost_tracker = std::sync::Arc::clone(&self.cost_tracker);
        let name = provider_name.to_string();
        let model = model.to_string();
        let started = Instant::now();
        // 泵任务不持 &self：受理时把 observer 快照移入任务（终了才 fire）。
        let observer = self.observer.read().ok().and_then(|g| g.as_ref().cloned());
        let (tx, rx) = tokio::sync::mpsc::channel(64);
        tokio::spawn(async move {
            let mut inner = inner;
            let mut last_usage = Usage::default();
            let mut saw_error = false;
            // P2 影子闸门聚合（流式按块观测，不重组分片；细节见 necessity.rs）。
            let mut saw_text = false;
            let mut saw_tools = false;
            let mut max_tool_calls = 0usize;
            let mut stream_content_chars = 0usize;
            while let Some(item) = inner.recv().await {
                match &item {
                    Ok(resp) => {
                        // 流式契约：终块携带累计 usage（Anthropic 已由
                        // StreamUsageAccum 归一为含 cache 的完整值）。
                        if resp.usage.total_tokens > 0 {
                            last_usage = resp.usage;
                        } else if resp.usage.provider_cost_usd.is_some() {
                            // OpenRouter 可能在只报 `usage.cost` 的尾块里不带 token：
                            // 合并成本但**不得**把已累计的 token 覆盖回 0。
                            last_usage.provider_cost_usd = resp.usage.provider_cost_usd;
                        }
                        // P2 影子聚合（块级 O(chunk) 更新）。
                        if !resp.content.trim().is_empty() {
                            saw_text = true;
                        }
                        stream_content_chars += resp.content.chars().count();
                        if let Some(tc) = resp.tool_calls.as_ref() {
                            if !tc.is_empty() {
                                saw_tools = true;
                            }
                            if tc.len() > max_tool_calls {
                                max_tool_calls = tc.len();
                            }
                        }
                    }
                    Err(_) => saw_error = true,
                }
                if tx.send(item).await.is_err() {
                    // 消费者已弃流：不透传剩余块，但继续走尾部补账（见口径）。
                    break;
                }
            }
            let elapsed = started.elapsed().as_millis() as f64;
            let usage = last_usage;
            let tokens = usage.total_tokens;
            let prompt_tokens = usage.prompt_tokens;
            let completion_tokens = usage.completion_tokens;
            let mut is_free = false;
            {
                let mut states = states.write().unwrap_or_else(|e| {
                    log::warn!("[gateway] states RwLock poisoned: {}", e);
                    e.into_inner()
                });
                if let Some(state) = states.get_mut(&name) {
                    if saw_error {
                        state.record_failure(elapsed);
                    } else {
                        state.record_success(elapsed, tokens);
                        state.rate_limiter.record_usage(tokens as f64);
                        is_free = state.is_free;
                    }
                }
            }
            if !saw_error {
                if is_free {
                    if let Err(e) = global_free_pool().record_usage(&name, tokens as u64) {
                        log::warn!("[gateway] stream free pool usage recording failed: {}", e);
                    }
                }
                if let Ok(mut ct) = cost_tracker.write() {
                    if let Some(ref mut tracker) = *ct {
                        tracker.record(&model, prompt_tokens.into(), completion_tokens.into());
                    }
                }
                // P2 影子闸门：流终了按聚合口径落一条影子账（IO 失败静默降级）。
                if let Some((features, path)) = necessity {
                    super::necessity::note_necessity_shadow_stream(
                        &path,
                        &features,
                        &name,
                        saw_text,
                        saw_tools,
                        max_tool_calls,
                        stream_content_chars,
                    );
                }
            }
            // 出口账：流终了按真值 fire 一次（success + 完整 usage）。
            if let Some(obs) = observer {
                obs(CallEvent {
                    provider_name: name,
                    success: !saw_error,
                    latency_ms: elapsed,
                    tokens,
                    model,
                    attempt_phase: phase,
                    usage,
                    shrink: ctx.shrink,
                    composition: CompositionReport::build(ctx.composition, usage.prompt_tokens),
                });
            }
        });
        rx
    }

    /// Execute a single streaming LLM call to a named provider.
    ///
    /// 记账（2026-10-19）：chunk-level telemetry 已接线 —— 调用方
    /// `stream_complete_with_selection` / `attempt_aggressive_retry_stream` 的出口
    /// 统一经 `meter_stream_usage` 按块抄表补账。
    ///
    /// Note: Real implementation needs — strips provider prefix from model name,
    /// applies egress privacy guard, then delegates to provider's `stream_complete`.
    /// Consider: streaming-specific middleware hooks and stream cancellation support.
    async fn call_provider_stream(
        &self,
        name: &str,
        request: &LlmRequest,
    ) -> (
        Result<tokio::sync::mpsc::Receiver<Result<LlmResponse, LlmError>>, LlmError>,
        CallContext,
    ) {
        let provider = self
            .providers
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .get(name)
            .cloned();
        let Some(provider) = provider else {
            return (
                Err(LlmError::Unknown(format!("Provider '{}' not found", name))),
                CallContext::default(),
            );
        };
        let stripped = request.model.strip_prefix(&format!("{}/", name)).map(|m| m.to_string()).or_else(|| {
            if name.contains('/') { request.model.split_once('/').map(|(_, rest)| rest.to_string()) } else { None }
        });
        let mut req = request.clone();
        if req.model == name {
            req.model = crate::l1_action::nt_io::nt_io_provider::provider_catalog::lookup_provider(name.split('/').next().unwrap_or(name))
                .map(|info| info.default_model.to_string())
                .unwrap_or_else(|| {
                    log::warn!("[gateway] provider catalog lookup failed for '{}', using raw name", name);
                    name.to_string()
                });
        } else if let Some(m) = stripped { req.model = m; }
        if let Err(reason) = egress_privacy_guard(&mut req, trust_from_name(name), name) {
            return (Err(LlmError::InvalidRequest(reason)), CallContext::default());
        }
        // 同 `call_provider`：隐私闸之后再做出口压缩。
        let (shrunk, shrink) = super::nt_context_shrink::shrink_request_with_stats(&req);
        // 组成账按实际发出的请求统计（压缩之后）。
        let composition = composition_of(shrunk.as_ref());
        (
            provider
                .stream_complete(shrunk.as_ref())
                .await
                .map(restore_stream),
            CallContext::new(shrink, composition),
        )
    }

    /// Describe an image using a vision-capable LLM provider.
    ///
    /// Note: Real implementation needs — selects first vision-capable provider,
    /// falls back to best available. Consider: adding image preprocessing (resize,
    /// format conversion), multi-provider voting for description quality, and
    /// caching descriptions for identical images.
    pub async fn describe_image(&self, image_b64: &str, question: &str) -> Result<String, LlmError> {
        let mut used: Vec<String> = Vec::new();
        let vision_candidates: Vec<String> = {
            let states = self.states.read().unwrap_or_else(|e| { log::warn!("[gateway] states RwLock poisoned: {}", e); e.into_inner() });
            let mut names: Vec<String> = states.keys().cloned().collect();
            names.sort_by_key(|n| (!crate::l1_action::nt_action_facade::model_supports_vision(n), n.clone()));
            names
        };
        let mut target: Option<String> = None;
        for name in vision_candidates {
            if crate::l1_action::nt_action_facade::model_supports_vision(&name) { target = Some(name); break; }
        }
        let name = match target {
            Some(n) => { used.push(n.clone()); n }
            None => match self.select_best().await {
                Some(n) => { used.push(n.clone()); n }
                None => return Err(LlmError::Unknown("no provider available for image description".into())),
            },
        };
        let request = LlmRequest::new(&name, question).with_image_b64(image_b64.to_string()).with_max_tokens(1024).with_temperature(Some(0.2));
        let response = self.call_provider(&name, &request).await?;
        Ok(response.content)
    }

    async fn attempt_aggressive_retry_stream(&self, request: &LlmRequest) -> Result<tokio::sync::mpsc::Receiver<Result<LlmResponse, LlmError>>, LlmError> {
        let provider_names: Vec<String> = { let states = self.states.read().unwrap_or_else(|e| { log::warn!("[gateway] states RwLock poisoned: {}", e); e.into_inner() }); states.keys().cloned().collect() };
        if provider_names.is_empty() { return Err(LlmError::Unknown("No providers available for aggressive retry".to_string())); }
        let set_aggressive: Vec<(String, u64)> = { let states = self.states.read().unwrap_or_else(|e| { log::warn!("[gateway] states RwLock poisoned: {}", e); e.into_inner() }); provider_names.iter().filter_map(|name| { states.get(name).and_then(|s| { if matches!(s.circuit_breaker.state(), BreakerState::Open) { let saved = s.circuit_breaker.half_open_max_probes(); Some((name.clone(), saved)) } else { None } }) }).collect() };
        { let mut states = self.states.write().unwrap_or_else(|e| { log::warn!("[gateway] states RwLock poisoned: {}", e); e.into_inner() }); for (name, _) in &set_aggressive { if let Some(state) = states.get_mut(name) { state.circuit_breaker.set_half_open_max_probes(5); state.circuit_breaker.cooldown_reset(); } } }
        for name in &provider_names {
            { let mut states = self.states.write().unwrap_or_else(|e| { log::warn!("[gateway] states RwLock poisoned: {}", e); e.into_inner() }); if let Some(state) = states.get_mut(name) { if !state.rate_limiter.allow_request(10.0) { continue; } } }
            let (result, callctx) = self.call_provider_stream(name, request).await;
            match result {
                Ok(result) => {
                    { let mut states = self.states.write().unwrap_or_else(|e| { log::warn!("[gateway] states RwLock poisoned: {}", e); e.into_inner() }); if let Some(state) = states.get_mut(name) { let saved = set_aggressive.iter().find(|(n, _)| n == name).map(|(_, s)| *s); state.circuit_breaker.set_half_open_max_probes(saved.unwrap_or(3)); } }
                    // 流式事件不在受理时 fire（见正常出口同款注释）：终了按真值补。
                    // 2026-10-19 流式记账回填（激进重试出口同样覆盖，防记账盲区）。
                    // P2 影子闸门：同上（受理时快照）。
                    return Ok(self.meter_stream_usage(
                        result,
                        name,
                        &request.model,
                        super::necessity::shadow_capture(request, true),
                        AttemptPhase::AggressiveRetry,
                        callctx,
                    ));
                }
                Err(_) => { { let mut states = self.states.write().unwrap_or_else(|e| { log::warn!("[gateway] states RwLock poisoned: {}", e); e.into_inner() }); if let Some(state) = states.get_mut(name) { state.record_failure(0.0); state.circuit_breaker.set_half_open_max_probes(3); } } self.fire_event(name, false, 0.0, 0, &request.model, AttemptPhase::AggressiveRetry, Usage::default(), callctx); }
            }
        }
        { let mut states = self.states.write().unwrap_or_else(|e| { log::warn!("[gateway] states RwLock poisoned: {}", e); e.into_inner() }); for (name, saved) in &set_aggressive { if let Some(state) = states.get_mut(name) { state.circuit_breaker.set_half_open_max_probes(*saved); } } }
        Err(LlmError::Unknown("Aggressive streaming retry exhausted — all providers failed".to_string()))
    }

    /// 预算闸用模型级成本估算（US$，仅输入侧）。
    ///
    /// 已知模型走 `routing::pricing::estimate_cost_usd`（与出口账同源）；
    /// 未收录模型先按 `provider/model` 拆出模型名再查，最后回退
    /// provider 级目录价（每 1K tokens），兜底 0.002。
    fn estimated_query_cost_usd(&self, model: &str, request: &LlmRequest) -> f64 {
        let est_input = estimate_tokens(&self.prompt_text(request)) as u64;
        let (provider_name, resolved_model) = parse_provider_model(model);
        if let Some(est) = pricing::estimate_cost_usd(model, est_input, 0, 0).or_else(|| {
            if resolved_model.is_empty() || resolved_model == model {
                None
            } else {
                pricing::estimate_cost_usd(&resolved_model, est_input, 0, 0)
            }
        }) {
            return est.total_usd();
        }
        let cost_per_1k = lookup_provider_cost(&provider_name).unwrap_or(0.002);
        (est_input as f64 / 1000.0) * cost_per_1k
    }

    /// Record a call event to the observer for telemetry/logging.
    ///
    /// Note: Real implementation needs — fires to observer if registered. Consider:
    /// adding structured event logging, EventBus integration, and batched event
    /// flushing for high-throughput scenarios.
    fn fire_event(
        &self,
        provider_name: &str,
        success: bool,
        latency_ms: f64,
        tokens: u32,
        model: &str,
        phase: AttemptPhase,
        usage: Usage,
        ctx: CallContext,
    ) {
        // 窗口压力台账（与出口账同点收敛）：成功/失败都记一笔，供 `pressure_ratio`
        // 的分母用。放在 observer 之外 —— 没装 observer 时账也得是真的。
        if success {
            neotrix_neobot::nt_ctx_gauge::record_success();
        }
        if let Ok(guard) = self.observer.read() {
            if let Some(ref obs) = *guard {
                let composition = CompositionReport::build(ctx.composition, usage.prompt_tokens);
                obs(CallEvent {
                    provider_name: provider_name.to_string(),
                    success,
                    latency_ms,
                    tokens,
                    model: model.to_string(),
                    attempt_phase: phase,
                    usage,
                    shrink: ctx.shrink,
                    composition,
                });
            }
        }
    }
}

// ═══════════════════════════════════════════════════════════════════
// Keyless — 匿名免费端点路由
// ═══════════════════════════════════════════════════════════════════

impl GatewayV2 {
    /// List candidate providers for keyless (no API key) routing.
    ///
    /// Note: Real implementation needs — the hardcoded fallback list may become stale.
    /// Consider: dynamic discovery from FreeModelCatalog, health-check filtering
    /// (skip providers with open circuit breakers), and cost-aware selection.
    pub fn keyless_candidates(&self) -> Vec<String> {
        if let Ok(guard) = self.providers.read() {
            let mut v: Vec<String> = guard.keys().filter(|k| k.starts_with("opencode-zen/") || k.starts_with("llm7/")).cloned().collect();
            if !v.is_empty() { v.sort(); return v; }
        }
        vec!["opencode-zen/big-pickle".into(), "opencode-zen/mimo-v2.5-free".into(), "llm7/codestral-latest".into()]
    }

    /// Execute a single provider call with retry-on-rate-limit and exponential backoff.
    ///
    /// Note: Real implementation needs — retries up to 5 times on rate limit errors,
    /// parsing `retry_after` from error JSON. Consider: adding jitter to prevent
    /// thundering herd, per-provider retry state, and distinguishing transient vs
    /// permanent rate limits.
    pub(crate) async fn call_provider_backoff(&self, name: &str, request: &LlmRequest) -> Result<LlmResponse, LlmError> {
        const MAX_ATTEMPTS: u32 = 5;
        let mut attempt = 0u32;
        loop {
            match self.call_provider(name, request).await {
                Ok(resp) => return Ok(resp),
                Err(LlmError::RateLimit(msg)) => {
                    if attempt >= MAX_ATTEMPTS { return Err(LlmError::RateLimit(msg)); }
                    let backoff = parse_retry_after(&msg).unwrap_or(1.0);
                    tokio::time::sleep(Duration::from_secs_f32(backoff)).await;
                    attempt += 1;
                    continue;
                }
                Err(e) => return Err(e),
            }
        }
    }

    /// Route a request through keyless candidates with exponential backoff on rate limits.
    ///
    /// Note: Real implementation needs — this tries each candidate sequentially with
    /// retry-after parsing. Consider: parallel candidate probing with first-success-wins,
    /// circuit breaker integration per candidate, and candidate health caching to
    /// avoid probing known-dead endpoints.
    pub async fn route_keyless(&self, request: &LlmRequest) -> Result<LlmResponse, LlmError> {
        let candidates = self.keyless_candidates();
        let mut last_err = LlmError::Unknown("no keyless candidates configured".into());
        for cand in candidates {
            match self.call_provider_backoff(&cand, request).await {
                Ok(resp) => return Ok(resp),
                Err(e) => { last_err = e; continue; }
            }
        }
        Err(last_err)
    }
}

/// Parse `retry_after` from an error message JSON response.
///
/// Note: Real implementation needs — only handles JSON error format. Consider:
/// supporting HTTP header retry-after (seconds or HTTP-date), and handling
/// non-JSON error formats from different providers.
fn parse_retry_after(msg: &str) -> Option<f32> {
    let v: serde_json::Value = serde_json::from_str(msg).ok()?;
    v.get("error")?.get("retry_after")?.as_f64().map(|x| x as f32)
}

// ═══════════════════════════════════════════════════════════════════
// Unified Inference Layer — 所有 LLM 调用的统一入口
// ═══════════════════════════════════════════════════════════════════

use async_trait::async_trait;
use crate::l1_action::nt_io::nt_io_provider::catalog::provider_catalog::{ProviderCapabilities as CatalogCapabilities};
use crate::l1_action::nt_io::nt_io_provider::common::types::*;

#[derive(Debug, Clone, Default)]
pub struct InferenceRequest {
    pub model: Option<String>,
    pub messages: Vec<Message>,
    pub temperature: Option<f32>,
    pub max_tokens: Option<u32>,
    pub tools: Vec<Tool>,
    pub image_data: Option<String>,
    pub thinking_budget: Option<u32>,
    pub structured_output: Option<StructuredOutputConfig>,
    pub metadata: RequestMetadata,
}

#[derive(Debug, Clone, Default)]
pub struct RequestMetadata {
    pub task_type: Option<String>,
    pub priority: Priority,
    pub cost_budget: Option<f64>,
    pub latency_budget: Option<u64>,
    pub tags: HashMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Default)]
pub enum Priority {
    Low,
    #[default]
    Normal,
    High,
    Critical,
}

#[derive(Debug, Clone)]
pub struct InferenceResponse {
    pub content: String,
    pub model: String,
    pub provider: String,
    pub usage: Usage,
    pub finish_reason: FinishReason,
    pub tool_calls: Option<Vec<ToolCallInfo>>,
    pub reasoning: Option<String>,
    pub metadata: ResponseMetadata,
}

#[derive(Debug, Clone, Default)]
pub struct ResponseMetadata {
    pub provider_selected: String,
    pub fallback_count: u32,
    pub latency_ms: u64,
    pub cost_estimate: CostEstimate,
    pub from_cache: bool,
}

#[derive(Debug, Clone)]
pub struct SelectionResult {
    pub response: LlmResponse,
    pub provider: String,
}

#[derive(Debug, Clone, Default)]
pub struct InferenceCapabilities {
    pub providers: Vec<InferenceProviderInfo>,
    pub total_free: usize,
    pub total_paid: usize,
    pub total_local: usize,
    pub supports_vision: bool,
    pub supports_tools: bool,
    pub supports_streaming: bool,
}

#[derive(Debug, Clone)]
pub struct InferenceProviderInfo {
    pub name: String,
    pub category: ProviderCategory,
    pub is_free: bool,
    pub health: InferenceHealthStatus,
    pub capabilities: CatalogCapabilities,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InferenceHealthStatus {
    Healthy,
    Degraded,
    CircuitOpen,
    Unknown,
}

#[derive(Debug, Clone)]
pub struct RouterHealth {
    pub total_providers: usize,
    pub healthy: usize,
    pub degraded: usize,
    pub circuit_open: usize,
    pub pool_sufficient: bool,
}

#[derive(Debug, Clone, Default)]
pub struct CostEstimate {
    pub prompt_tokens: usize,
    pub completion_tokens: usize,
    pub estimated_cost_usd: f64,
    pub provider_name: String,
}

#[derive(Debug, Clone)]
pub enum InferenceError {
    ProviderError { provider: String, message: String },
    RateLimitError { provider: String, retry_after: Option<u64> },
    AuthenticationError { provider: String, message: String },
    ValidationError(String),
    NetworkError { provider: String, message: String },
    TimeoutError { provider: String, elapsed_ms: u64 },
    BudgetExceeded { estimated: f64, budget: f64 },
    AllProvidersFailed { errors: Vec<InferenceError> },
    NoProvidersAvailable,
}

impl InferenceError {
    pub fn is_retryable(&self) -> bool {
        matches!(self, InferenceError::RateLimitError { .. } | InferenceError::NetworkError { .. } | InferenceError::TimeoutError { .. })
    }
    pub fn should_fallback(&self) -> bool {
        !matches!(self, InferenceError::AuthenticationError { .. } | InferenceError::ValidationError(_) | InferenceError::BudgetExceeded { .. })
    }
    pub fn provider_name(&self) -> Option<&str> {
        match self {
            InferenceError::ProviderError { provider, .. } | InferenceError::RateLimitError { provider, .. }
            | InferenceError::AuthenticationError { provider, .. } | InferenceError::NetworkError { provider, .. }
            | InferenceError::TimeoutError { provider, .. } => Some(provider),
            _ => None,
        }
    }
    pub fn is_quota_exhaustion(&self) -> bool {
        match self {
            InferenceError::ProviderError { message, .. } => {
                let m = message.to_lowercase();
                m.contains("quota exceeded") || m.contains("out of quota") || m.contains("insufficient quota") || m.contains("credit limit") || m.contains("out of credits") || m.contains("billing")
            }
            InferenceError::AuthenticationError { message, .. } => { let m = message.to_lowercase(); m.contains("quota") || m.contains("billing") }
            _ => false,
        }
    }
}

impl std::fmt::Display for InferenceError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InferenceError::ProviderError { provider, message } => write!(f, "[{provider}] Provider error: {message}"),
            InferenceError::RateLimitError { provider, retry_after } => write!(f, "[{provider}] Rate limited, retry after {retry_after:?}s"),
            InferenceError::AuthenticationError { provider, message } => write!(f, "[{provider}] Auth error: {message}"),
            InferenceError::ValidationError(msg) => write!(f, "Validation: {msg}"),
            InferenceError::NetworkError { provider, message } => write!(f, "[{provider}] Network: {message}"),
            InferenceError::TimeoutError { provider, elapsed_ms } => write!(f, "[{provider}] Timeout after {elapsed_ms}ms"),
            InferenceError::BudgetExceeded { estimated, budget } => write!(f, "Budget exceeded: ${estimated:.4} > ${budget:.4}"),
            InferenceError::AllProvidersFailed { errors } => write!(f, "All {} providers failed: {}", errors.len(), errors.first().map(|e| e.to_string()).unwrap_or_default()),
            InferenceError::NoProvidersAvailable => write!(f, "No providers available"),
        }
    }
}

impl std::error::Error for InferenceError {}

impl From<LlmError> for InferenceError {
    fn from(e: LlmError) -> Self {
        match e {
            LlmError::Network(s) => InferenceError::NetworkError { provider: String::new(), message: s },
            LlmError::Authentication(s) => InferenceError::AuthenticationError { provider: String::new(), message: s },
            LlmError::RateLimit(_s) => InferenceError::RateLimitError { provider: String::new(), retry_after: None },
            LlmError::InvalidRequest(s) => InferenceError::ValidationError(s),
            LlmError::Server(s) => InferenceError::ProviderError { provider: String::new(), message: s },
            LlmError::Unknown(s) => InferenceError::ProviderError { provider: String::new(), message: s },
            LlmError::UnsupportedOperation(s) => InferenceError::ProviderError { provider: String::new(), message: s },
            LlmError::ProviderNotFound(s) => InferenceError::ProviderError { provider: String::new(), message: s },
        }
    }
}

pub struct StreamHandle {
    pub rx: tokio::sync::mpsc::Receiver<Result<InferenceResponse, InferenceError>>,
    pub provider: String,
}

#[async_trait]
pub trait UnifiedInference: Send + Sync {
    async fn complete(&self, request: &InferenceRequest) -> Result<InferenceResponse, InferenceError>;
    async fn stream(&self, request: &InferenceRequest) -> Result<StreamHandle, InferenceError>;
    fn capabilities(&self) -> InferenceCapabilities;
    async fn health(&self) -> RouterHealth;
    fn estimate_cost(&self, request: &InferenceRequest) -> CostEstimate;
}

impl InferenceRequest {
    pub fn to_llm_request(&self) -> LlmRequest {
        LlmRequest {
            model: self.model.clone().unwrap_or_default(),
            messages: self.messages.clone(),
            temperature: self.temperature,
            max_tokens: self.max_tokens.unwrap_or(4096),
            tools: self.tools.clone(),
            image_data: self.image_data.clone(),
            thinking_budget: self.thinking_budget,
            provider_params: HashMap::new(),
            constraint_json: None,
            structured_output: self.structured_output.clone(),
            cacheable_prefix_tokens: None,
        }
    }
}

impl InferenceResponse {
    pub fn from_llm_response(resp: LlmResponse, provider: &str, latency_ms: u64, fallback_count: u32) -> Self {
        Self {
            content: resp.content, model: resp.model, provider: provider.to_string(),
            usage: resp.usage, finish_reason: resp.finish_reason, tool_calls: resp.tool_calls,
            reasoning: resp.reasoning, metadata: ResponseMetadata { provider_selected: provider.to_string(), fallback_count, latency_ms, cost_estimate: CostEstimate::default(), from_cache: false },
        }
    }
}

// ═══════════════════════════════════════════════════════════════════
// Universal Adapter — 通用模型适配器
// ═══════════════════════════════════════════════════════════════════

pub struct ModelCapabilities {
    pub supports_tools: bool,
    pub supports_streaming: bool,
    /// **未接线规格**（nt-unwired-spec）：本字段零读点 ——
    ///    功能已**声明**但读者未实现。**不要删**（删掉即销毁规格）。
    pub supports_structured_output: bool,
    pub max_context_tokens: u32,
    pub supports_images: bool,
    /// **未接线规格**（nt-unwired-spec）：本字段零读点 ——
    ///    功能已**声明**但读者未实现。**不要删**（删掉即销毁规格）。
    pub supports_audio: bool,
    pub cost_per_1k_tokens: f64,
}

pub struct AdapterModelConfig {
    pub model_id: String,
    pub provider: String,
    pub capabilities: ModelCapabilities,
    pub endpoint: String,
    pub api_key_env: String,
}

pub struct UnifiedRequest {
    pub messages: Vec<Message>,
    pub tools: Vec<Tool>,
    pub temperature: f32,
    pub max_tokens: u32,
    pub stream: bool,
}

pub struct Message2 {
    pub role: String,
    pub content: String,
}

pub struct Tool2 {
    pub name: String,
    pub description: String,
    pub parameters: String,
}

pub struct UnifiedResponse {
    pub content: String,
    pub tool_calls: Vec<ToolCall2>,
    pub tokens_used: u32,
    pub model: String,
}

pub struct ToolCall2 {
    pub id: String,
    pub name: String,
    pub arguments: String,
}

pub trait FormatConverter {
    fn to_provider_format(&self, request: &UnifiedRequest, model: &AdapterModelConfig) -> String;
    fn parse_provider_response(&self, raw: &str, model: &AdapterModelConfig) -> Option<UnifiedResponse>;
}

pub struct OpenAiConverter;
fn role_to_str(role: &Role) -> &str {
    match role {
        Role::System => "system",
        Role::User => "user",
        Role::Assistant => "assistant",
        Role::Tool => "tool",
    }
}
impl FormatConverter for OpenAiConverter {
    fn to_provider_format(&self, request: &UnifiedRequest, model: &AdapterModelConfig) -> String {
        let messages: Vec<String> = request.messages.iter().map(|m| format!("{{\"role\":\"{}\",\"content\":\"{}\"}}", escape_json(role_to_str(&m.role)), escape_json(&m.content))).collect();
        let tools: Vec<String> = request.tools.iter().map(|t| format!("{{\"type\":\"function\",\"function\":{{\"name\":\"{}\",\"description\":\"{}\",\"parameters\":{}}}}}", escape_json(&t.name), escape_json(&t.description), t.input_schema)).collect();
        format!("{{\"model\":\"{}\",\"messages\":[{}],\"tools\":[{}],\"temperature\":{},\"max_tokens\":{},\"stream\":{}}}", escape_json(&model.model_id), messages.join(","), tools.join(","), request.temperature, request.max_tokens, request.stream)
    }
    fn parse_provider_response(&self, raw: &str, model: &AdapterModelConfig) -> Option<UnifiedResponse> {
        let content = extract_json_string(raw, "content").unwrap_or_default();
        let tokens_used = extract_json_number(raw, "total_tokens").unwrap_or(0.0) as u32;
        Some(UnifiedResponse { content, tool_calls: Vec::new(), tokens_used, model: model.model_id.clone() })
    }
}

pub struct AnthropicConverter;
impl FormatConverter for AnthropicConverter {
    fn to_provider_format(&self, request: &UnifiedRequest, model: &AdapterModelConfig) -> String {
        let messages: Vec<String> = request.messages.iter().filter(|m| m.role != Role::System).map(|m| format!("{{\"role\":\"{}\",\"content\":\"{}\"}}", escape_json(role_to_str(&m.role)), escape_json(&m.content))).collect();
        let system_msg = request.messages.iter().find(|m| m.role == Role::System).map(|m| format!(",\"system\":\"{}\"", escape_json(&m.content))).unwrap_or_default();
        format!("{{\"model\":\"{}\",\"messages\":[{}]{},\"max_tokens\":{}}}", escape_json(&model.model_id), messages.join(","), system_msg, request.max_tokens)
    }
    fn parse_provider_response(&self, raw: &str, model: &AdapterModelConfig) -> Option<UnifiedResponse> {
        let content = extract_json_string(raw, "text").unwrap_or_default();
        let tokens_used = extract_json_number(raw, "input_tokens").zip(extract_json_number(raw, "output_tokens")).map(|(i, o)| (i + o) as u32).unwrap_or(0);
        Some(UnifiedResponse { content, tool_calls: Vec::new(), tokens_used, model: model.model_id.clone() })
    }
}

pub struct GeminiConverter;
impl FormatConverter for GeminiConverter {
    fn to_provider_format(&self, request: &UnifiedRequest, _model: &AdapterModelConfig) -> String {
        let contents: Vec<String> = request.messages.iter().map(|m| format!("{{\"role\":\"{}\",\"parts\":[{{\"text\":\"{}\"}}]}}", if m.role == Role::Assistant { "model" } else { "user" }, escape_json(&m.content))).collect();
        format!("{{\"contents\":[{}],\"generationConfig\":{{\"temperature\":{},\"maxOutputTokens\":{}}}}}", contents.join(","), request.temperature, request.max_tokens)
    }
    fn parse_provider_response(&self, raw: &str, model: &AdapterModelConfig) -> Option<UnifiedResponse> {
        let content = extract_json_string(raw, "text").unwrap_or_default();
        let tokens_used = extract_json_number(raw, "totalTokenCount").unwrap_or(0.0) as u32;
        Some(UnifiedResponse { content, tool_calls: Vec::new(), tokens_used, model: model.model_id.clone() })
    }
}

pub struct UniversalAdapter {
    models: Vec<AdapterModelConfig>,
    active_model: Option<String>,
    converters: HashMap<String, Box<dyn FormatConverter>>,
}

impl Default for UniversalAdapter {
    fn default() -> Self {
        Self::new()
    }
}

impl UniversalAdapter {
    pub fn new() -> Self {
        let mut converters: HashMap<String, Box<dyn FormatConverter>> = HashMap::new();
        converters.insert("openai".to_string(), Box::new(OpenAiConverter));
        converters.insert("anthropic".to_string(), Box::new(AnthropicConverter));
        converters.insert("gemini".to_string(), Box::new(GeminiConverter));
        Self { models: Vec::new(), active_model: None, converters }
    }
    pub fn register_model(&mut self, config: AdapterModelConfig) { self.models.push(config); }
    pub fn set_active(&mut self, model_id: &str) -> bool {
        if self.models.iter().any(|m| m.model_id == model_id) { self.active_model = Some(model_id.to_string()); true } else { false }
    }
    pub fn active_model(&self) -> Option<&AdapterModelConfig> { self.active_model.as_ref().and_then(|id| self.models.iter().find(|m| m.model_id == *id)) }
    pub fn find_model(&self, model_id: &str) -> Option<&AdapterModelConfig> { self.models.iter().find(|m| m.model_id == model_id) }
    pub fn select_best(&self, needs_tools: bool, needs_streaming: bool, needs_images: bool, min_context_tokens: u32) -> Option<&AdapterModelConfig> {
        let mut candidates: Vec<&AdapterModelConfig> = self.models.iter().filter(|m| (!needs_tools || m.capabilities.supports_tools) && (!needs_streaming || m.capabilities.supports_streaming) && (!needs_images || m.capabilities.supports_images) && m.capabilities.max_context_tokens >= min_context_tokens).collect();
        candidates.sort_by(|a, b| a.capabilities.cost_per_1k_tokens.partial_cmp(&b.capabilities.cost_per_1k_tokens).unwrap_or(std::cmp::Ordering::Equal));
        candidates.into_iter().next()
    }
    pub fn models_by_provider(&self, provider: &str) -> Vec<&AdapterModelConfig> { self.models.iter().filter(|m| m.provider == provider).collect() }
    pub fn converter(&self, provider: &str) -> Option<&dyn FormatConverter> { self.converters.get(provider).map(|c| c.as_ref()) }
    pub fn to_provider_format(&self, request: &UnifiedRequest, model: &AdapterModelConfig) -> Option<String> { self.converter(&model.provider).map(|c| c.to_provider_format(request, model)) }
    pub fn parse_provider_response(&self, raw: &str, model: &AdapterModelConfig) -> Option<UnifiedResponse> { self.converter(&model.provider).and_then(|c| c.parse_provider_response(raw, model)) }
    pub fn models(&self) -> &[AdapterModelConfig] { &self.models }
    pub fn stats(&self) -> (usize, usize, usize) {
        let with_tools = self.models.iter().filter(|m| m.capabilities.supports_tools).count();
        let with_streaming = self.models.iter().filter(|m| m.capabilities.supports_streaming).count();
        (self.models.len(), with_tools, with_streaming)
    }
}

fn escape_json(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n").replace('\r', "\\r").replace('\t', "\\t")
}

fn extract_json_string(json: &str, key: &str) -> Option<String> {
    let pattern = format!("\"{}\":", key);
    let start = json.find(&pattern)? + pattern.len();
    let rest = json[start..].trim_start();
    if rest.starts_with('"') { let end = rest[1..].find('"')? + 1; Some(rest[1..end].to_string()) } else { None }
}

fn extract_json_number(json: &str, key: &str) -> Option<f64> {
    let pattern = format!("\"{}\":", key);
    let start = json.find(&pattern)? + pattern.len();
    let rest = json[start..].trim_start();
    let end = rest.find(|c: char| !c.is_ascii_digit() && c != '.').unwrap_or(rest.len());
    rest[..end].parse::<f64>().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use crate::l1_action::nt_core_llm::{FinishReason, LlmProvider, Usage};

    #[test]
    fn test_is_maintenance_window_detects_empero() {
        assert!(is_maintenance_window("We are switching the free endpoint to new models. retrying in 29m 57s"));
        assert!(!is_maintenance_window("503 Service Unavailable"));
        assert!(!is_maintenance_window("rate limit exceeded"));
    }

    /// P4-B：预算闸价源 = 模型级牌价（与出口账同源），不再是 provider 级默认 0.002。
    /// 探针：把 `estimated_query_cost_usd` 的模型级分支去掉（回退到 provider 级
    /// 兜底）⇒ gpt-4o 期望 $0.0025 会变 $0.002 ⇒ 本测试红。
    #[test]
    fn test_budget_estimate_uses_model_level_price() {
        let gw = GatewayV2::new();
        // 4000 ASCII chars ≈ 1000 tokens。
        let req = LlmRequest::new("openai/gpt-4o", "x".repeat(4000));
        let cost = gw.estimated_query_cost_usd("openai/gpt-4o", &req);
        // gpt-4o 输入 $2.5/1M ⇒ 1000 输入 tokens = $0.0025。
        assert!(
            (cost - 0.0025).abs() < 1e-4,
            "gpt-4o 1000 输入 token 应为 $0.0025, 实得 {cost}"
        );

        // 本地档必须是 0（真信号），不得被中性默认吞掉。
        let local = gw.estimated_query_cost_usd("ollama/llama3.2", &req);
        assert_eq!(local, 0.0, "本地 provider 输入成本必须为 0");

        // 未收录模型回退 provider 级目录价，最终兜底 0.002/1K。
        let unknown = gw.estimated_query_cost_usd("totally-unknown-xyz", &req);
        assert!(
            (unknown - 0.002).abs() < 1e-9,
            "未知模型兜底 0.002, 实得 {unknown}"
        );
    }

    /// 剧本式假 provider：把预设块序列打进 channel（流式记账测试夹具）。
    struct ScriptedStreamProvider {
        script: Vec<Result<LlmResponse, LlmError>>,
    }

    #[async_trait::async_trait]
    impl LlmProvider for ScriptedStreamProvider {
        fn set_proxy(&mut self, _proxy_url: &str) {}

        fn data_trust(&self) -> crate::l1_action::nt_core_llm::DataTrust {
            crate::l1_action::nt_core_llm::DataTrust::Trusted
        }

        async fn complete_raw(&self, _request: &LlmRequest) -> Result<LlmResponse, LlmError> {
            Err(LlmError::Server("stream-only fixture".to_string()))
        }

        async fn stream_complete_raw(
            &self,
            _request: &LlmRequest,
        ) -> Result<tokio::sync::mpsc::Receiver<Result<LlmResponse, LlmError>>, LlmError> {
            let script = self.script.clone();
            let (tx, rx) = tokio::sync::mpsc::channel(64);
            tokio::spawn(async move {
                for item in script {
                    if tx.send(item).await.is_err() { return; }
                }
            });
            Ok(rx)
        }
    }

    fn usage_chunk(content: &str, total_tokens: u32) -> LlmResponse {
        LlmResponse {
            content: content.to_string(),
            model: "test".to_string(),
            usage: Usage {
                prompt_tokens: total_tokens,
                completion_tokens: 0,
                total_tokens,
                cache_read_tokens: 0,
                cache_write_tokens: 0,
                provider_cost_usd: None,
            },
            finish_reason: FinishReason::Stop,
            tool_calls: None,
            reasoning: None,
        }
    }

    /// 流终块的累计 usage 必须补进 ProviderState 账（total_calls / total_tokens）。
    /// 排空 receiver 后断言：`recv()` 返回 None 即泵任务已走完尾部补账（tx 析构同步点）。
    #[tokio::test]
    async fn test_gateway_stream_usage_recorded_at_stream_end() {
        let gw = GatewayV2::new();
        gw.register_provider(
            "meter-ok",
            Arc::new(ScriptedStreamProvider {
                script: vec![Ok(usage_chunk("a", 0)), Ok(usage_chunk("b", 15))],
            }),
            false,
        );
        let req = LlmRequest::new("test", "stream please");
        let mut rx = gw
            .stream_complete_with_selection(&req)
            .await
            .expect("stream should start");
        let mut contents = Vec::new();
        while let Some(chunk) = rx.recv().await {
            contents.push(chunk.expect("chunk should be Ok").content);
        }
        assert_eq!(contents, vec!["a".to_string(), "b".to_string()], "泵必须原样透传全部块");
        let states = gw.states.read().unwrap_or_else(|e| e.into_inner());
        let st = states.get("meter-ok").expect("provider state must exist");
        assert_eq!(st.total_calls, 1, "流终了记恰一次调用");
        assert_eq!(st.total_tokens, 15, "记最后一个非零 usage 块的累计值");
        assert_eq!(st.total_errors, 0);
    }

    /// 观测不到 usage ⇒ tokens 记 0，不臆造（记账诚实化）。
    #[tokio::test]
    async fn test_gateway_stream_without_usage_records_zero_tokens() {
        let gw = GatewayV2::new();
        gw.register_provider(
            "meter-nousage",
            Arc::new(ScriptedStreamProvider { script: vec![Ok(usage_chunk("a", 0))] }),
            false,
        );
        let req = LlmRequest::new("test", "no usage stream");
        let mut rx = gw
            .stream_complete_with_selection(&req)
            .await
            .expect("stream should start");
        while let Some(_chunk) = rx.recv().await {}
        let states = gw.states.read().unwrap_or_else(|e| e.into_inner());
        let st = states.get("meter-nousage").expect("provider state must exist");
        assert_eq!(st.total_calls, 1);
        assert_eq!(st.total_tokens, 0, "无 usage 不得臆造 token");
    }

    /// 流中途 Err 块 ⇒ 按非流式 Err 口径记失败，不记 usage 账。
    #[tokio::test]
    async fn test_gateway_stream_mid_stream_error_records_failure() {
        let gw = GatewayV2::new();
        gw.register_provider(
            "meter-err",
            Arc::new(ScriptedStreamProvider {
                script: vec![
                    Ok(usage_chunk("a", 0)),
                    Err(LlmError::Server("mid-stream boom".to_string())),
                ],
            }),
            false,
        );
        let req = LlmRequest::new("test", "broken stream");
        let mut rx = gw
            .stream_complete_with_selection(&req)
            .await
            .expect("stream should start");
        let mut received = 0usize;
        while let Some(_item) = rx.recv().await {
            received += 1;
        }
        assert_eq!(received, 2, "错误块也必须透传给消费者");
        let states = gw.states.read().unwrap_or_else(|e| e.into_inner());
        let st = states.get("meter-err").expect("provider state must exist");
        assert_eq!(st.total_errors, 1, "流中途 Err 必须记失败");
        assert_eq!(st.total_tokens, 0, "错误路径不记 usage 账");
    }
}

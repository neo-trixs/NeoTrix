use crate::l1_action::nt_io::nt_io_http_factory::proxy_from_env;
use std::sync::Arc;
use std::time::Instant;

use crate::l1_action::nt_io::nt_io_provider::LlmProvider;
use crate::l1_action::nt_io::nt_io_provider::common::factory::{create_provider, ProviderConfig};
use crate::l1_action::nt_io::nt_io_provider::catalog::free_catalog::{FreeModelCatalog, FreeModelEntry};
use crate::l1_action::nt_io::nt_io_provider::catalog::provider_catalog::{
    lookup_provider_cost, parse_provider_model,
};
use crate::l1_action::nt_io::nt_io_provider::health::rate_limiter::RateLimiter;
use crate::l1_action::nt_io::nt_io_provider::health::rate_profiles::get_rate_profile;
use super::pricing;
use super::super::*;

/// 成本感知路由开关 — 默认开；`NEOTRIX_COST_AWARE_ROUTING=0|off|false` 回退旧排序。
///
/// 每次调用读取（不缓存）：测试/运维需要运行时切换；env 读取开销远小于一次 LLM 调用。
fn cost_aware_routing_enabled() -> bool {
    match std::env::var("NEOTRIX_COST_AWARE_ROUTING") {
        Ok(v) => !matches!(
            v.trim().to_ascii_lowercase().as_str(),
            "0" | "off" | "false"
        ),
        Err(_) => true,
    }
}

/// 注册名 → 路由单价（US$/1K，混合口径）。
///
/// 优先级：模型级牌价（`routing::pricing`）→ provider 级目录价 →
/// 中性默认 0.01（**未知付费不得当 0**，0 是免费/本地的明确信号）。
fn routing_unit_price_for(name: &str, is_free: bool) -> f64 {
    if is_free {
        return 0.0;
    }
    let (_, model) = parse_provider_model(name);
    if let Some(price) = pricing::routing_unit_price_per_1k(&model) {
        return price;
    }
    let base = name.split('/').next().unwrap_or(name);
    lookup_provider_cost(base)
        .filter(|c| *c > 0.0)
        .unwrap_or(0.01)
}

impl GatewayV2 {
    // ── Safe RwLock helpers (poison-resistant) ──

    /// Execute a closure with mutable access to provider states, recovering from RwLock poison.
    ///
    /// Note: Real implementation needs — if the RwLock is poisoned (panicked writer),
    /// this method recovers by unwrapping the inner guard. This is safe because
    /// provider states are self-healing (circuit breakers reset on next call).
    /// However, partial writes from a panicking thread may leave inconsistent state.
    /// A production implementation should log the poison event and consider
    /// resetting affected provider states to a known-good default.
    pub(crate) fn states_write<F, R>(&self, f: F) -> R
    where
        F: FnOnce(&mut HashMap<String, ProviderState>) -> R,
    {
        match self.states.write() {
            Ok(mut guard) => f(&mut guard),
            Err(e) => {
                log::warn!("[gateway] states RwLock poisoned (write): {}", e);
                let mut recovered = e.into_inner();
                f(&mut recovered)
            }
        }
    }

    /// Execute a closure with mutable access to the default provider name, recovering from poison.
    ///
    /// Note: Real implementation needs — the default name is set on first provider registration.
    /// If the RwLock is poisoned, the recovered inner value may be stale. Consider
    /// re-validating the default name against registered providers after recovery.
    fn default_name_write<F, R>(&self, f: F) -> R
    where
        F: FnOnce(&mut String) -> R,
    {
        match self.default_name.write() {
            Ok(mut guard) => f(&mut guard),
            Err(e) => {
                log::warn!("[gateway] default_name RwLock poisoned: {}", e);
                let mut recovered = e.into_inner();
                f(&mut recovered)
            }
        }
    }

    /// Register a provider with default Cloud category.
    ///
    /// Note: Real implementation needs — this is a convenience wrapper. For providers
    /// with specific trust boundaries (Local, Proxy), use `register_provider_with_category`
    /// directly to ensure correct egress routing and privacy guard behavior.
    pub fn register_provider(&self, name: &str, provider: Arc<dyn LlmProvider>, is_free: bool) {
        self.register_provider_with_category(name, provider, is_free, ProviderCategory::Cloud)
    }

    /// Register a provider with explicit category and rate limit profile.
    ///
    /// Note: Real implementation needs — rate profiles are looked up from `rate_profiles.rs`
    /// by provider name. If no profile exists, default limits apply. Consider adding
    /// a provider health check on registration (e.g., ping the endpoint) to avoid
    /// registering dead providers. The first registered provider becomes the default.
    pub fn register_provider_with_category(
        &self,
        name: &str,
        provider: Arc<dyn LlmProvider>,
        is_free: bool,
        category: ProviderCategory,
    ) {
        {
            let mut providers = self.providers.write().unwrap_or_else(|e| {
                log::warn!("[gateway] providers RwLock poisoned: {}", e);
                e.into_inner()
            });
            providers.insert(name.to_string(), provider);
        }
        self.states_write(|states| {
            let mut state = ProviderState::new(is_free, category);
            // 价格真源回填（P4-B 2026-10-19）：此前 cost_per_1k_tokens 只由
            // `ProviderState::new` 写死 0.01 ⇒ 所有付费 provider 同价 ⇒
            // 选路/评分对成本盲。此处按注册名的模型级牌价回填。
            state.cost_per_1k_tokens = routing_unit_price_for(name, is_free);
            // Apply provider-specific rate limits
            let profile = get_rate_profile(name);
            state.rate_limiter = RateLimiter::new(profile.rpm, profile.tpm, 3);
            states.insert(name.to_string(), state);
            if states.len() == 1 {
                self.default_name_write(|n| *n = name.to_string());
            }
        });
    }

    /// Select the best available provider using a 3-tier strategy.
    ///
    /// Note: Real implementation needs — composite_score() combines EMA success rate,
    /// latency, and cost. The total_calls ascending tiebreak ensures even distribution.
    /// Consider adding:
    /// - Staleness check: skip providers not called recently (EMA may be outdated)
    /// - Capability matching: filter by required capabilities before scoring
    /// - Load-awareness: factor in current concurrent request count
    //
    // ── 窗口维（2026-10-29 动态上下文）─────────────────────────
    // 上面那条 “Consider adding: Capability matching” 里最贵的一维就是窗口：
    // `provider_context_window` + `order_chain_by_context` 把它补进选路判据。
    // 用**稳定重排**而不是剔除：目录里窗口未知（0）的条目该沉底，不该被判死
    // —— 把「我们不知道」写成「它不行」会收窄回退面。

    /// 某 provider 此刻能给的窗口（token）。0 = 未知。
    ///
    /// 本地 `llamacpp`/`local` 用**实时生效档**（`nt_llama::live_ctx_tokens`）而非
    /// 目录常数：OOM 阶梯/运行时收缩会把生效档压到天花板之下，按天花板选会立刻
    /// 再撞 `context_length_exceeded`。
    pub fn provider_context_window(name: &str) -> u32 {
        let base = name.split('/').next().unwrap_or(name);
        if base.eq_ignore_ascii_case("llamacpp") || base.eq_ignore_ascii_case("local") {
            let live = neotrix_neobot::nt_llama::live_ctx_tokens();
            if live > 0 {
                return live;
            }
        }
        crate::l1_action::nt_io::nt_io_provider::catalog::provider_catalog::lookup_provider(base)
            .map(|p| p.capabilities.context_window)
            .unwrap_or(0)
    }

    /// 把「装得下 `required_tokens`」的候选排到前面（稳定：同档保持原序）。
    /// `required_tokens == 0` ⇒ 原序返回（与改动前逐字节一致）。
    pub fn order_chain_by_context(chain: Vec<String>, required_tokens: u32) -> Vec<String> {
        if required_tokens == 0 {
            return chain;
        }
        let mut scored: Vec<(u8, usize, String)> = chain
            .into_iter()
            .enumerate()
            .map(|(i, name)| {
                let win = Self::provider_context_window(&name);
                let tier: u8 = if win >= required_tokens {
                    2
                } else if win > 0 {
                    1
                } else {
                    0
                };
                (tier, i, name)
            })
            .collect();
        scored.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
        scored.into_iter().map(|(_, _, name)| name).collect()
    }

    pub async fn select_best(&self) -> Option<String> {
        let states = self.states.read().unwrap_or_else(|e| {
            log::warn!("[gateway] states RwLock poisoned: {}", e);
            e.into_inner()
        });
        let cost_aware = cost_aware_routing_enabled();

        // Tier 1: Available free providers (preferred)
        let free_best = states
            .iter()
            .filter(|(_, s)| s.is_available() && s.is_free)
            .max_by(|(na, a), (nb, b)| {
                // 同分按 total_calls 升序轮询 (CONTEXT.md: 低 total_calls 优先均衡),
                // 名字兜底消除 HashMap 遍历序偶发 (D13 确定性)。
                a.effective_score(cost_aware)
                    .partial_cmp(&b.effective_score(cost_aware))
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(a.total_calls.cmp(&b.total_calls).reverse())
                    .then(na.cmp(nb))
            })
            .map(|(name, _)| name.clone());

        if free_best.is_some() {
            return free_best;
        }

        // Tier 2: Available paid providers if free-first is off OR all free exhausted
        if !self.prefer_free {
            return states
                .iter()
                .filter(|(_, s)| s.is_available())
                .max_by(|(na, a), (nb, b)| {
                    a.effective_score(cost_aware)
                        .partial_cmp(&b.effective_score(cost_aware))
                        .unwrap_or(std::cmp::Ordering::Equal)
                        .then(a.total_calls.cmp(&b.total_calls).reverse())
                        .then(na.cmp(nb))
                })
                .map(|(name, _)| name.clone());
        }

        // Tier 3: Any available provider (free-first exhausted all free, allow paid)
        states
            .iter()
            .filter(|(_, s)| s.is_available())
            .max_by(|(na, a), (nb, b)| {
                a.effective_score(cost_aware)
                    .partial_cmp(&b.effective_score(cost_aware))
                    .unwrap_or(std::cmp::Ordering::Equal)
                    .then(a.total_calls.cmp(&b.total_calls).reverse())
                    .then(na.cmp(nb))
            })
            .map(|(name, _)| name.clone())
    }

    /// Build candidate chain — dynamically sorted from actually registered provider names.
    ///
    /// Rules (by priority):
    /// 1. Request model has `{provider}/` prefix and that provider is registered → prefix provider is first candidate
    /// 2. Remaining sorted by: is_available + free优先 + 有调用记录 + `effective_score`（价格感知 composite）descending
    /// 3. Deduplicated; all candidates from self.states actual registered names, capped at `limit`
    ///
    /// Note: Real implementation needs — model_locks check uses `is_model_locked` but does
    /// not distinguish between temporary (rate-limit) and permanent (deprecated) locks.
    /// Consider: adding lock reason to skip logic, and supporting wildcard model patterns.
    pub fn build_candidate_chain(&self, model: &str, limit: usize) -> Vec<String> {
        let states = self.states.read().unwrap_or_else(|e| {
            log::warn!("[gateway] states RwLock poisoned: {}", e);
            e.into_inner()
        });
        let mut chain: Vec<String> = Vec::new();
        let cost_aware = cost_aware_routing_enabled();

        // 1. 前缀 provider 优先 (完整注册名匹配优先, 再退化到裸 provider 名)
        if let Some(prefix) = model.split('/').next().filter(|p| !p.is_empty()) {
            // 完整注册名: `llm7/codestral-latest` 恰好是 catalog 注册名时直接用
            // (该模型被锁定则跳过, 路由到其它 provider)
            if states.contains_key(model)
                && !chain.contains(&model.to_string())
                && !states.get(model).is_some_and(|s| s.is_model_locked(model))
            {
                chain.push(model.to_string());
            }
            // 裸 provider 名: `llm7` keyless 注册名
            if states.contains_key(prefix)
                && !chain.contains(&prefix.to_string())
                && !states.get(prefix).is_some_and(|s| s.is_model_locked(model))
            {
                chain.push(prefix.to_string());
            }
        }

        // 2. 池子其余注册名按 available + free + 有调用记录 + score 排序
        //    (有实际调用记录的 provider 优先于从未尝试的 — 后者默认 EMA 0.8 会虚高)
        //    score 用 `effective_score`：价格惩罚只在健康/延迟/成功率之后生效
        //    （2026-10-19 P4-B，此前付费 provider 单价全 0.01 ⇒ 成本盲）。
        let mut rest: Vec<(&String, f64, bool, bool, u64)> = states
            .iter()
            .map(|(name, s)| {
                (
                    name,
                    s.effective_score(cost_aware),
                    s.is_free,
                    s.is_available(),
                    s.total_calls,
                )
            })
            .collect();
        rest.sort_by(|a, b| {
            // available 优先
            b.3.cmp(&a.3)
                // free 优先
                .then(b.2.cmp(&a.2))
                // 有调用记录优先 (避免未尝试 provider 默认 EMA 0.8 会虚高)
                .then((b.4 > 0).cmp(&(a.4 > 0)))
                // score 降序
                .then(b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal))
                // ⚠️ 2026-10-05 修正：原先**没有**名字兜底。`rest` 由
                // `states.iter()`（`HashMap<String, ProviderState>`）物化而来，
                // `sort_by` 虽稳定，但**输入序是哈希序** ⇒ 四项判据全并列时
                // 链的相对顺序跨进程不确定。
                // 危害已到顶层：`resolve_default_model_sync` 取 `chain.first()`
                // ⇒ **默认模型本身**会漂移。
                // ⇒ 补齐 `.then_with(名字升序)`，与同文件 `select_best` 的
                //   `.then(na.cmp(nb))` 同一范式（那里已注明「D13 确定性」）。
                .then_with(|| a.0.cmp(b.0))
        });
        for (name, _, _, _, _) in rest {
            if chain.len() >= limit {
                break;
            }
            if chain.contains(name) {
                continue;
            }
            // 请求了具体模型且该 provider 上此模型被锁定 → 跳过, 路由到其它 provider
            if !model.is_empty() && states.get(name).is_some_and(|s| s.is_model_locked(model)) {
                continue;
            }
            chain.push(name.clone());
        }

        chain
    }

    /// quota-aware 回退链 — 吸收 `diegosouzapw/OmniRoute`: 当某 provider 触发配额/限流,
    /// 返回**排除已耗尽 provider** 的候选链, 交由执行器自动降级到下一流 (R-P42 强化现有
    /// `build_candidate_chain` 排序逻辑, 仅叠加 exclude 过滤, 不新建平行路由)。
    ///
    /// 等价于 OmniRoute 的 "quota-aware auto-fallback": 主选耗尽 → 自动跳到次优可用 provider。
    pub fn quota_aware_fallback_chain(
        &self,
        model: &str,
        exhausted: &[String],
        limit: usize,
    ) -> Vec<String> {
        let chain = self.build_candidate_chain(model, limit + exhausted.len());
        let filtered: Vec<String> = chain
            .into_iter()
            .filter(|name| !exhausted.iter().any(|e| e == name))
            .collect();
        // 窗口维（2026-10-29）：需求由晶体路由推下（`nt_ctx_gauge::required_ctx`）。
        // 先按「装得下」重排再 take(limit) —— 顺序反了会把装得下的候选挤到 limit
        // 之外，等于让长任务只会碰到短窗口 provider。
        // 用 `take_`（读后归零）：提示只作用于**这一次**链构建。留着会让之后所有
        // 短任务的选路都被一次长任务的需求带偏 —— 提示不是台账。
        let ordered = Self::order_chain_by_context(filtered, neotrix_neobot::nt_ctx_gauge::take_required_ctx());
        ordered
            .into_iter()
            .take(limit)
            .collect()
    }

    /// Register providers from FreeModelCatalog discovered entries.
    /// For each entry where the required API key env var is set (or keyless),
    /// create a provider and register it.
    ///
    /// Note: Real implementation needs — skips entries with missing API keys silently.
    /// Consider: logging skipped entries, supporting lazy key resolution (key loaded
    /// on first use rather than registration), and deduplication by model_id+base_url
    /// (not just name).
    pub fn register_from_catalog(&self, entries: &[FreeModelEntry]) {
        for entry in entries {
            let name = format!("{}/{}", entry.provider, entry.model_id);
            if self.providers.read().unwrap_or_else(|e| e.into_inner()).contains_key(&name) {
                continue; // already registered
            }
            // Check if we have the required API key
            let api_key = if entry.requires_api_key {
                if let Some(ref env_var) = entry.api_key_env {
                    match std::env::var(env_var) {
                        Ok(key) if !key.is_empty() => Some(key),
                        _ => continue, // skip — no key for this entry
                    }
                } else {
                    continue; // requires key but no env var specified
                }
            } else {
                None
            };
            let provider = create_provider(ProviderConfig {
                provider_type: entry.provider_type,
                api_key,
                base_url: Some(entry.base_url.clone()),
                model: Some(entry.model_id.clone()),
                timeout_secs: 60,
                proxy: proxy_from_env(),
            });
            self.register_provider_with_category(
                &name,
                provider,
                entry.is_free,
                ProviderCategory::Cloud,
            );
            log::info!(
                "[gateway] Registered from catalog: {} ({})",
                name,
                entry.display_name
            );
        }
    }

    /// Register all models from UnifiedModelPool — unified local GGUF + cloud free APIs.
    ///
    /// Note: Real implementation needs — same API key check pattern as register_from_catalog.
    /// Consider: extracting common registration logic, and supporting provider hot-reload
    /// (re-register with updated config without restarting).
    pub fn register_from_unified_pool(&self, pool: &crate::l1_action::nt_io::nt_io_provider::catalog::model_pool::UnifiedModelPool) {
        // ⚠️ 读缓存 (list) 而非 pool.refresh()：refresh() 会经 LocalEndpointSource
        // probe 构建 reqwest::blocking::Client —— 在 async 上下文内必 panic
        // (reqwest debug 期上下文检测；实测根因见 factory.rs §4 注释与 2026-10-19 交接 §15)；
        // 且唯一调用方 (factory.rs create_gateway_async) 刚刚已 refresh 过，重刷 = 双重探测。
        let models = pool.list();
        let mut registered = 0;
        for entry in &models {
            let name = entry.id.clone();
            if self.providers.read().unwrap_or_else(|e| e.into_inner()).contains_key(&name) {
                continue;
            }
            // API key check
            let api_key = if entry.requires_api_key {
                if let Some(ref env_var) = entry.api_key_env {
                    match std::env::var(env_var) {
                        Ok(key) if !key.is_empty() => Some(key),
                        _ => continue,
                    }
                } else {
                    continue;
                }
            } else {
                None
            };
            let provider = create_provider(ProviderConfig {
                provider_type: entry.provider_type,
                api_key,
                base_url: Some(entry.base_url.clone()),
                model: Some(entry.model_id.clone()),
                timeout_secs: 60,
                proxy: proxy_from_env(),
            });
            self.register_provider_with_category(
                &name,
                provider,
                entry.is_free,
                entry.category,
            );
            registered += 1;
            log::info!(
                "[gateway] Unified pool registered: {} ({}, {:?})",
                name, entry.display_name, entry.category
            );
        }
        log::info!("[gateway] UnifiedModelPool: {} models registered", registered);
    }

    /// Return JSON status of all registered providers (for CLI/telemetry).
    ///
    /// Note: Real implementation needs — this returns raw state without aggregation.
    /// Consider adding: per-provider latency percentiles, cost tracking,
    /// and circuit breaker history for observability dashboards.
    pub fn provider_status(&self) -> Vec<serde_json::Value> {        let states = self.states.read().unwrap_or_else(|e| {
            log::warn!("[gateway] states RwLock poisoned: {}", e);
            e.into_inner()
        });
        states
            .iter()
            .map(|(name, state)| {
                serde_json::json!({
                    "name": name,
                    "available": state.is_available(),
                    "circuit_state": format!("{:?}", state.circuit_breaker.state()),
                    "success_rate": format!("{:.2}", state.success_ema),
                    "total_calls": state.total_calls,
                    "total_errors": state.total_errors,
                    "is_free": state.is_free,
                    "composite_score": format!("{:.4}", state.composite_score()),
                })
            })
            .collect()
    }

    /// 当前可用 (circuit 未开) 的免费 provider 名称列表 — 用于池子充足度自检。
    pub fn available_free_providers(&self) -> Vec<String> {
        let states = self.states.read().unwrap_or_else(|e| {
            log::warn!("[gateway] states RwLock poisoned: {}", e);
            e.into_inner()
        });
        states
            .iter()
            .filter(|(_, s)| s.is_free && s.is_available())
            .map(|(n, _)| n.clone())
            .collect()
    }

    /// 池子充足度自检: 可用免费 provider 数 >= `min` 即视为充足。
    /// 目标 "自有 LLM 池子里保持充足的模型" 的量化门槛 — 低于该数应触发 catalog 补充。
    pub fn is_pool_sufficient(&self, min: usize) -> bool {
        self.available_free_providers().len() >= min
    }

    /// 池子充足度报告 (JSON) — 供 telemetry / CLI 观测当前自有池健康度。
    pub fn pool_sufficiency_report(&self, min: usize) -> serde_json::Value {
        let states = self.states.read().unwrap_or_else(|e| {
            log::warn!("[gateway] states RwLock poisoned: {}", e);
            e.into_inner()
        });
        let total = states.len();
        let free_total = states.values().filter(|s| s.is_free).count();
        let free_available = states
            .values()
            .filter(|s| s.is_free && s.is_available())
            .count();
        let locked_models: usize = states
            .values()
            .map(|s| s.model_locks.iter().filter(|(_, &until)| Instant::now() < until).count())
            .sum();
        serde_json::json!({
            "total_providers": total,
            "free_total": free_total,
            "free_available": free_available,
            "model_locks_active": locked_models,
            "min_required": min,
            "sufficient": free_available >= min,
        })
    }

    /// 从 FreeModelCatalog 重新发现并补充可用 keyless 源 (对齐 OmniRoute Radar 刷新)。
    /// 幂等: 已注册名跳过。`&self` 即可调用 (providers 内部可变性) — 故可由
    /// `complete_with_selection` 在池子偏薄时按需自愈 (T3 生产接线), 或由后台循环周期调用,
    /// 使自有 LLM 池始终维持充足模型, 而非启动一次性注册后静止。
    /// `cooldown_secs` 防止单次请求链内重复全量刷新 (刷新本身有 I/O 成本)。
    pub async fn reconcile_pool_from_catalog(&self, cooldown_secs: u64) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        {
            let mut last = self.last_reconcile_ts.lock().unwrap_or_else(|e| e.into_inner());
            if now.saturating_sub(*last) < cooldown_secs {
                return;
            }
            *last = now;
        }
        // catalog.refresh() 为阻塞网络 I/O, 必须在 spawn_blocking 中执行,
        // 否则在 async 运行时内直接调用会触发 tokio 1.52+ 的 "blocking in async" panic。
        let mut catalog = FreeModelCatalog::new();
        let discovered = match tokio::task::spawn_blocking(move || catalog.refresh()).await {
            Ok(d) => d,
            Err(e) => {
                log::warn!("[gateway] catalog refresh task failed: {}", e);
                Vec::new()
            }
        };
        let before = self.providers().len();
        self.register_from_catalog(&discovered);
        let after = self.providers().len();
        if after > before {
            log::info!(
                "[gateway] reconcile_pool_from_catalog: +{} new providers ({}→{})",
                after - before,
                before,
                after
            );
        }
    }

    /// 池子偏薄时按需补充 (需求驱动自愈): 仅当可用免费 provider 低于 `min_free` 时触发,
    /// 且受 `reconcile_pool_from_catalog` 内置 cooldown 节流。T3 生产接线点 — 每次请求入口调用。
    ///
    /// 必须经 `self_heal_reconcile` 开关门禁: 默认 (单测) 关, 避免每个请求入口触发阻塞式
    /// catalog 网络刷新 (破坏测试确定性 + 生产误触发); 仅 `create_gateway_async` 置 true。
    pub async fn ensure_pool_sufficient(&self, min_free: usize, cooldown_secs: u64) {
        if !self
            .self_heal_reconcile
            .load(std::sync::atomic::Ordering::Relaxed)
        {
            return;
        }
        if !self.is_pool_sufficient(min_free) {
            log::warn!(
                "[gateway] pool insufficient (min_free={}): triggering reconcile_pool_from_catalog",
                min_free
            );
            self.reconcile_pool_from_catalog(cooldown_secs).await;
            log::info!(
                "[gateway] {}",
                super::super::LlmPoolHealth::summarize(self, min_free)
            );
        }
    }
    /// 当前被 L3 模型级熔断锁定的 (provider, model) 数量 — 池健康度指标。
    pub fn model_locked_count(&self) -> usize {
        self.states
            .read()
            .unwrap_or_else(|e| {
                log::warn!("[gateway] states RwLock poisoned: {}", e);
                e.into_inner()
            })
            .values()
            .map(|s| {
                s.model_locks
                    .iter()
                    .filter(|(_, &until)| Instant::now() < until)
                    .count()
            })
            .sum()
    }

    /// 已注册 provider 名称列表
    pub fn providers(&self) -> Vec<String> {
        self.states
            .read()
            .unwrap_or_else(|e| {
                log::warn!("[gateway] states RwLock poisoned: {}", e);
                e.into_inner()
            })
            .keys()
            .cloned()
            .collect()
    }

    /// 查询 provider 的安全分类
    pub fn category_of(&self, name: &str) -> Option<ProviderCategory> {
        self.states
            .read()
            .unwrap_or_else(|e| {
                log::warn!("[gateway] states RwLock poisoned: {}", e);
                e.into_inner()
            })
            .get(name)
            .map(|s| s.category)
    }

    /// 默认 provider 名称 (注册的第一个, 无则空串)
    pub fn default_provider_name(&self) -> String {
        self.default_name
            .read()
            .unwrap_or_else(|e| {
                log::warn!("[gateway] default_name RwLock poisoned: {}", e);
                e.into_inner()
            })
            .clone()
    }

    /// Resolve default model — picks best available from actually registered names.
    ///
    /// When caller doesn't specify a model (e.g., `default`), uses the first available
    /// registered name from the candidate chain as the complete model name (in
    /// `{provider}/{model_id}` or bare `{provider}` format).
    /// Sync version (async version: `resolve_default_model`, prefers llm7/codestral-latest).
    ///
    /// Resolve the default model from the provider pool.
    ///
    /// Returns the first candidate from the pool, or an error string if the pool
    /// is empty. Callers should check for the empty-pool case rather than
    /// treating "default" as a valid model identifier.
    pub fn resolve_default_model_sync(&self) -> String {
        let chain = self.build_candidate_chain("", 3);
        chain
            .first()
            .cloned()
            .unwrap_or_else(|| {
                tracing::warn!("No providers registered in pool — returning empty default model");
                String::new()
            })
    }
}

#[cfg(test)]
mod context_ordering_tests {
    use super::*;

    // 夹具窗口（本窗从 `PROVIDER_CATALOG` 实读，非编造）：
    //   openai 128_000 · anthropic 200_000 · lm-studio 32_000 · 未知名 0
    // 刻意不用 llamacpp：它会被**实时生效档**覆盖（本机若有服务在跑就不是 32_000），
    // 那属于「断言这台机器现在的状态」——换台机器即漂移（见 8 档 LESSONS 元教训）。

    #[test]
    fn catalog_windows_are_what_the_fixtures_claim() {
        // 夹具前置自证：数字变了就让这里红，而不是让排序测试莫名其妙地红
        assert_eq!(GatewayV2::provider_context_window("openai"), 128_000);
        assert_eq!(GatewayV2::provider_context_window("anthropic"), 200_000);
        assert_eq!(GatewayV2::provider_context_window("lm-studio"), 32_000);
        assert_eq!(GatewayV2::provider_context_window("no-such-provider"), 0);
    }

    #[test]
    fn zero_requirement_is_identity() {
        // 回归锁：required=0 ⇒ 与改动前逐字节一致（不得重排）
        let chain = vec!["a".to_string(), "b".to_string(), "c".to_string()];
        assert_eq!(GatewayV2::order_chain_by_context(chain.clone(), 0), chain);
    }

    #[test]
    fn providers_that_can_hold_the_window_go_first() {
        // 要求 100K：lm-studio(32K) 装不下 ⇒ 必须排到 openai(128K) 之后
        let chain = vec!["lm-studio".to_string(), "openai".to_string()];
        let ordered = GatewayV2::order_chain_by_context(chain, 100_000);
        assert_eq!(ordered.first().map(String::as_str), Some("openai"), "实得 {ordered:?}");
        // 探针：把 tier 判据去掉（直接返回 chain）⇒ 本测试红。
    }

    #[test]
    fn unknown_window_sinks_but_is_not_removed() {
        // 「我们不知道」≠「它不行」：未知(0)排最后但仍留在链里（回退面不收窄）
        let chain = vec!["no-such-provider".to_string(), "openai".to_string()];
        let ordered = GatewayV2::order_chain_by_context(chain, 50_000);
        assert_eq!(ordered.len(), 2, "不得剔除候选");
        assert_eq!(ordered.last().map(String::as_str), Some("no-such-provider"), "实得 {ordered:?}");
    }

    #[test]
    fn stable_within_tier() {
        // openai(128K) 与 anthropic(200K) 都容得下 100K ⇒ 同档，须保持原相对次序
        let chain = vec!["openai".to_string(), "anthropic".to_string(), "lm-studio".to_string()];
        let ordered = GatewayV2::order_chain_by_context(chain, 100_000);
        let pos = |n: &str| ordered.iter().position(|x| x == n).unwrap();
        assert!(pos("openai") < pos("anthropic"), "同档必须稳定：{ordered:?}");
        assert!(pos("lm-studio") > pos("anthropic"), "装不下的必须沉底：{ordered:?}");
    }

    #[test]
    fn model_qualified_names_resolve_by_provider_base() {
        // "openai/gpt-4o" 必须按 provider 基名取窗口（链里常见的是带模型后缀的名字）
        assert_eq!(GatewayV2::provider_context_window("openai/gpt-4o"), 128_000);
    }
}

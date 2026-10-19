//! 策略组装 — 响应缓存 / 质量评估 / 响应修复 / 池健康 + GatewayV2 韧性接线。
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::time::{Duration, Instant};

use crate::l1_action::nt_core_llm::{LlmRequest, LlmResponse};
use crate::l1_action::nt_io::nt_io_provider::common::generation_classifier::{GenerationRecord, LlmPurpose, TaskType};
use crate::l1_action::nt_core_llm::Message;
use super::super::types::ProviderState;
use super::super::GatewayV2;
use super::nt_resilience_types::{PoolHealthReport, ResponseQualityScore};

// ═══════════════════════════════════════════════════════════════════
// Response Cache — LRU 响应缓存
// ═══════════════════════════════════════════════════════════════════
#[derive(Debug)]
pub struct ResponseCache {
    /// (response, last_used tick, inserted_at) — `inserted_at` 只服务 TTL（F4）。
    entries: HashMap<u64, (String, u64, Instant)>,
    capacity: usize,
    tick: u64,
    hit_count: u64,
    miss_count: u64,
    pinned: HashSet<u64>,
    prefetch_hits: u64,
    /// 条目存活时长。默认 5 分钟；`with_ttl` 可覆盖（F4）。
    ttl: Duration,
}
impl ResponseCache {
    pub const DEFAULT_CAPACITY: usize = 256;
    pub const MAX_PINNED: usize = 32;
    /// 默认 TTL：5 分钟。旧行为是「条目永生」，这里取一个明显短于
    /// 会话生命周期的保守值；命中即 pin 的永生问题由 TTL 一并封顶。
    pub const DEFAULT_TTL: Duration = Duration::from_secs(300);

    /// Create a ResponseCache with the given capacity.
    ///
    /// Note: Real implementation needs — hash-based keying uses DefaultHasher which
    /// is not cryptographically stable across platforms. Consider: using a stable
    /// hash (e.g., xxHash) for cross-session cache persistence.
    pub fn new(capacity: usize) -> Self {
        Self {
            entries: HashMap::with_capacity(capacity),
            capacity: capacity.max(1),
            tick: 0,
            hit_count: 0,
            miss_count: 0,
            pinned: HashSet::new(),
            prefetch_hits: 0,
            ttl: Self::DEFAULT_TTL,
        }
    }

    /// Override the entry TTL (default [`Self::DEFAULT_TTL`]).
    pub fn with_ttl(mut self, ttl: Duration) -> Self {
        self.ttl = ttl;
        self
    }

    fn is_expired(&self, inserted_at: Instant) -> bool {
        inserted_at.elapsed() >= self.ttl
    }

    /// Remove an entry and any pin attached to it.
    ///
    /// F7：pin 是独立 HashSet，条目被清/过期后若不同步摘除，该 hash 会永久
    /// 占用 `MAX_PINNED` 预算并把 `pinned_count()` 报成受保护条目。
    fn remove_entry(&mut self, hash: u64) {
        self.entries.remove(&hash);
        self.pinned.remove(&hash);
    }

    /// Build a cache key from model ID and message content.
    ///
    /// Note: Real implementation needs — concatenates all message content which may
    /// produce long keys. Consider: using a content hash for shorter, fixed-size keys.
    ///
    /// F2：role 与消息内 `tool_calls` / `tool_call_id` 都是请求身份的一部分 ——
    /// 同 content 不同 role（system/user）或不同工具调用会产出不同响应，
    /// 只按 content 建键必然撞键。
    pub fn key_for(model_id: &str, messages: &[Message]) -> String {
        let body = messages
            .iter()
            .map(|m| {
                let calls = m
                    .tool_calls
                    .as_ref()
                    .map(|cs| {
                        cs.iter()
                            .map(|c| format!("{}:{}:{}", c.id, c.name, c.arguments))
                            .collect::<Vec<_>>()
                            .join(";")
                    })
                    .unwrap_or_default();
                format!(
                    "{:?}:{}|calls=[{}]|call_id={}",
                    m.role,
                    m.content,
                    calls,
                    m.tool_call_id.as_deref().unwrap_or("")
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        format!("{}|{}", model_id, body)
    }

    /// Build a cache key from model ID and a pre-computed fingerprint.
    ///
    /// Note: Real implementation needs — fingerprint should be deterministic for
    /// the same request. Consider: adding cache versioning to invalidate stale entries.
    pub fn key_for_request(model_id: &str, fingerprint: &str) -> String {
        format!("{}|fp={}", model_id, fingerprint)
    }

    fn hash_key(key: &str) -> u64 {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        key.hash(&mut hasher);
        hasher.finish()
    }

    /// Look up a cached response by key, updating LRU timestamp on hit.
    ///
    /// Note: Real implementation needs — O(1) HashMap lookup. Consider: TTL-based
    /// expiration for time-sensitive responses and size-based eviction pressure.
    pub fn cache(&mut self, key: &str) -> Option<String> {
        let hash = Self::hash_key(key);
        // F4：过期条目视同不存在 —— 先摘除（连 pin 一起）再计 miss，
        // 不得让一个已过期的条目贡献 hit。
        if let Some(inserted_at) = self.entries.get(&hash).map(|e| e.2) {
            if self.is_expired(inserted_at) {
                self.remove_entry(hash);
                self.miss_count += 1;
                return None;
            }
            self.tick += 1;
            self.hit_count += 1;
            if let Some((resp, last_used, _)) = self.entries.get_mut(&hash) {
                *last_used = self.tick;
                return Some(resp.clone());
            }
        }
        self.miss_count += 1;
        None
    }

    /// Insert a response into the cache, evicting LRU entry if at capacity.
    ///
    /// **F5 修复（2026-10-19，D 审计）**：旧实现在容量打满且**全部条目都被 pin**
    /// 时 `lru_key == None` —— 它跳过淘汰却**仍然执行 `entries.insert`**，容量不变式
    /// 被击穿（entries 无界增长，`len()` 可超 `capacity()`）。
    /// 现语义：无合格牺牲者时**拒绝写入**（返回 false），容量恒 `<= capacity`。
    ///
    /// 返回 `true` = 已写入（新增或覆盖）；`false` = 容量满且全部 pinned，未写入。
    pub fn insert(&mut self, key: &str, response: String) -> bool {
        let hash = Self::hash_key(key);
        self.tick += 1;
        if let Some(entry) = self.entries.get_mut(&hash) {
            // 覆盖写 = 新响应，TTL 从此刻重新计时。
            *entry = (response, self.tick, Instant::now());
            return true;
        }
        if self.entries.len() >= self.capacity {
            let lru_key = self
                .entries
                .iter()
                .filter(|(k, _)| !self.pinned.contains(k))
                .min_by_key(|(_, (_, t, _))| *t)
                .map(|(k, _)| *k);
            match lru_key {
                Some(k) => {
                    // F7：淘汰必须同步摘 pin —— 否则死 hash 永久占用 pin 预算。
                    self.remove_entry(k);
                }
                // 全部 pinned：无合格牺牲者 ⇒ 不写入（保容量不变式）。
                None => return false,
            }
        }
        self.entries.insert(hash, (response, self.tick, Instant::now()));
        true
    }

    /// Pin a cache entry to prevent eviction. Returns false if at MAX_PINNED limit.
    ///
    /// Note: Real implementation needed — pinned entries consume capacity but are
    /// never evicted. Consider: adding TTL to pins and auto-unpin on staleness.
    pub fn pin(&mut self, key: &str) -> bool {
        let hash = Self::hash_key(key);
        // F7：条目不存在时 pin 必然是幽灵（该 hash 永不命中，却占用
        // MAX_PINNED 预算，最终让真条目的 pin 静默失败）。
        if !self.entries.contains_key(&hash) {
            return false;
        }
        if self.pinned.len() >= Self::MAX_PINNED {
            return false;
        }
        self.pinned.insert(hash)
    }

    /// Unpin a previously pinned cache entry, making it eligible for eviction.
    ///
    /// Note: Real implementation needed — no-op if key is not pinned. Consider:
    /// logging unpin events for cache behavior analysis.
    pub fn unpin(&mut self, key: &str) {
        self.pinned.remove(&Self::hash_key(key));
    }

    /// Return the number of currently pinned cache entries.
    ///
    /// Note: Real implementation needed — useful for cache health monitoring.
    /// Consider: adding pinned percentage as a cache health metric.
    pub fn pinned_count(&self) -> usize {
        self.pinned.len()
    }

    /// Prefetch a cache entry, updating its LRU timestamp without returning it.
    ///
    /// Note: Real implementation needed — useful for warming cache before expected
    /// access. Consider: batch prefetch with parallel lookup for multi-key warming.
    pub fn prefetch(&mut self, key: &str) -> Option<String> {
        let hash = Self::hash_key(key);
        match self.entries.get(&hash).map(|e| e.2) {
            Some(inserted_at) if !self.is_expired(inserted_at) => {}
            // F4：过期的预取同样是 miss —— 摘除后返回 None，不计 prefetch_hit。
            Some(_) => {
                self.remove_entry(hash);
                return None;
            }
            None => return None,
        }
        self.tick += 1;
        if let Some((_, t, _)) = self.entries.get_mut(&hash) {
            *t = self.tick;
        }
        self.prefetch_hits += 1;
        self.entries.get(&hash).map(|(resp, _, _)| resp.clone())
    }

    pub fn prefetch_hit_count(&self) -> u64 {
        self.prefetch_hits
    }

    /// Batch prefetch: look up multiple hint keys, returning hit count and missing keys.
    ///
    /// Note: Real implementation needed — sequential lookup. Consider: parallel lookup
    /// for large hint sets and selective prefetch based on access pattern prediction.
    pub fn prefetch_lookahead(&mut self, hints: &[String]) -> (usize, Vec<String>) {
        let mut hits = 0;
        let mut missing = Vec::new();
        for hint in hints {
            let hash = Self::hash_key(hint);
            // F4：过期条目不计预取命中（连 pin 一并摘除）。
            let expired = self
                .entries
                .get(&hash)
                .map(|e| self.is_expired(e.2))
                .unwrap_or(false);
            if expired {
                self.remove_entry(hash);
            }
            if self.entries.contains_key(&hash) {
                self.tick += 1;
                if let Some((_, t, _)) = self.entries.get_mut(&hash) {
                    *t = self.tick;
                }
                self.prefetch_hits += 1;
                hits += 1;
            } else {
                missing.push(hint.clone());
            }
        }
        (hits, missing)
    }

    /// Generate lookahead hint keys based on a base cache key.
    ///
    /// Note: Real implementation needed — generates fixed pattern hints
    /// (`fp=lookahead:1`, `fp=lookahead:2`). Consider: learning actual access
    /// patterns from history to generate smarter hints.
    pub fn lookahead_hints(&self, key: &str) -> Vec<String> {
        let mut hints = Vec::new();
        if let Some((model, _)) = key.split_once('|') {
            hints.push(format!("{}|fp=lookahead:1", model));
            hints.push(format!("{}|fp=lookahead:2", model));
        }
        hints
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Non-mutating membership test.
    ///
    /// Deliberately does **not** refresh the LRU timestamp, unlike [`Self::cache`]:
    /// asking "is it cached?" must not change what gets evicted next. Added for the
    /// behavioural parity harness (`.neotrix/parity/response-cache.vectors.json`),
    /// whose `contains` step needs to observe presence without perturbing order —
    /// the reference implementation's `contains` is likewise non-promoting.
    pub fn contains(&self, key: &str) -> bool {
        // F4：非变异查询也必须把过期条目视同不存在（否则调用方会基于
        // 「存在」做决策，却在后续 cache() 拿到 None）。
        self.entries
            .get(&Self::hash_key(key))
            .map(|e| !self.is_expired(e.2))
            .unwrap_or(false)
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn capacity(&self) -> usize {
        self.capacity
    }

    pub fn hit_count(&self) -> u64 {
        self.hit_count
    }

    pub fn miss_count(&self) -> u64 {
        self.miss_count
    }
}
// ═══════════════════════════════════════════════════════════════════
// Response Quality — 响应质量评估
// ═══════════════════════════════════════════════════════════════════
impl ResponseQualityScore {
    pub fn new(coherence: f64, relevance: f64, completeness: f64) -> Self {
        Self { coherence, relevance, completeness }
    }

    pub fn composite(&self) -> f64 {
        (self.coherence + self.relevance + self.completeness) / 3.0
    }
}
pub fn evaluate_response_quality(content: &str) -> ResponseQualityScore {
    let coherence = if content.is_empty() {
        0.0
    } else {
        let len = content.len() as f64;
        (1.0 - (len / 10000.0).min(1.0)) * 0.8
    };
    let relevance = 0.7;
    let completeness = if content.contains('.') || content.contains('。') {
        0.9
    } else {
        0.5
    };
    ResponseQualityScore::new(coherence, relevance, completeness)
}
// ═══════════════════════════════════════════════════════════════════
// Response Healer — 畸形 JSON 修复
// ═══════════════════════════════════════════════════════════════════
#[derive(Debug, Default)]
pub struct ResponseHealer {
    heal_count: u64,
    unrepairable_count: u64,
}
impl ResponseHealer {
    pub fn new() -> Self {
        Self::default()
    }

    /// Heal malformed JSON response (extract, trim trailing commas, close unclosed brackets).
    ///
    /// Note: Real implementation needs — the healing pipeline is extract → trim → close.
    /// Consider adding: Unicode normalization, escape sequence repair, and schema
    /// validation after healing. Also track which providers commonly return malformed
    /// JSON for targeted improvement.
    pub fn heal(&mut self, raw: &str) -> String {
        if serde_json::from_str::<serde_json::Value>(raw).is_ok() {
            return raw.to_string();
        }
        let extracted = self.extract_json(raw);
        let trimmed = self.trim_trailing_commas(&extracted);
        let closed = self.close_unclosed(&trimmed);
        if serde_json::from_str::<serde_json::Value>(&closed).is_ok() {
            self.heal_count += 1;
            return closed;
        }
        self.unrepairable_count += 1;
        raw.to_string()
    }

    fn extract_json(&self, raw: &str) -> String {
        let trimmed = raw.trim();
        if let Some(fence) = trimmed.find("```json") {
            let after = &trimmed[fence + "```json".len()..];
            let content = match after.find("```") {
                Some(end) => &after[..end],
                None => after,
            };
            let c = content.trim();
            return if c.is_empty() {
                raw.to_string()
            } else {
                c.to_string()
            };
        }
        let chars: Vec<char> = trimmed.chars().collect();
        let mut start = None;
        for (i, c) in chars.iter().enumerate() {
            if *c == '{' || *c == '[' {
                start = Some(i);
                break;
            }
        }
        let start = match start {
            Some(s) => s,
            None => return raw.to_string(),
        };
        let mut depth = 0i32;
        let mut in_string = false;
        let mut escaped = false;
        let mut end = chars.len();
        for (i, c) in chars.iter().enumerate().skip(start) {
            if in_string {
                if escaped {
                    escaped = false;
                } else if *c == '\\' {
                    escaped = true;
                } else if *c == '"' {
                    in_string = false;
                }
                continue;
            }
            match *c {
                '"' => in_string = true,
                '{' | '[' => depth += 1,
                '}' | ']' => {
                    depth -= 1;
                    if depth == 0 {
                        end = i + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
        chars[start..end].iter().collect::<String>().trim().to_string()
    }

    fn trim_trailing_commas(&self, s: &str) -> String {
        let chars: Vec<char> = s.chars().collect();
        let n = chars.len();
        let mut out = String::with_capacity(s.len());
        let mut i = 0;
        let mut in_string = false;
        let mut escaped = false;
        while i < n {
            let c = chars[i];
            if in_string {
                out.push(c);
                if escaped {
                    escaped = false;
                } else if c == '\\' {
                    escaped = true;
                } else if c == '"' {
                    in_string = false;
                }
                i += 1;
                continue;
            }
            if c == '"' {
                in_string = true;
                out.push('"');
                i += 1;
                continue;
            }
            if c == ',' {
                let mut j = i + 1;
                while j < n && chars[j].is_whitespace() {
                    j += 1;
                }
                if j < n && (chars[j] == '}' || chars[j] == ']') {
                    i += 1;
                    continue;
                }
            }
            out.push(c);
            i += 1;
        }
        out
    }

    fn close_unclosed(&self, s: &str) -> String {
        let mut out = String::with_capacity(s.len() + 4);
        let mut stack: Vec<char> = Vec::new();
        let mut in_string = false;
        let mut escaped = false;
        for c in s.chars() {
            if in_string {
                out.push(c);
                if escaped {
                    escaped = false;
                } else if c == '\\' {
                    escaped = true;
                } else if c == '"' {
                    in_string = false;
                }
                continue;
            }
            match c {
                '"' => {
                    in_string = true;
                    out.push('"');
                }
                '{' => {
                    stack.push('{');
                    out.push('{');
                }
                '[' => {
                    stack.push('[');
                    out.push('[');
                }
                '}' => {
                    if stack.last() == Some(&'{') {
                        stack.pop();
                        out.push('}');
                    } else if stack.last() == Some(&'[') {
                        stack.pop();
                        out.push(']');
                        stack.pop();
                        out.push('}');
                    }
                }
                ']' => {
                    if stack.last() == Some(&'[') {
                        stack.pop();
                        out.push(']');
                    } else if stack.last() == Some(&'{') {
                        stack.pop();
                        out.push('}');
                        stack.pop();
                        out.push(']');
                    }
                }
                _ => out.push(c),
            }
        }
        while let Some(open) = stack.pop() {
            out.push(match open {
                '{' => '}',
                _ => ']',
            });
        }
        out
    }

    pub fn heal_count(&self) -> u64 {
        self.heal_count
    }

    pub fn unrepairable_count(&self) -> u64 {
        self.unrepairable_count
    }
}
// ═══════════════════════════════════════════════════════════════════
// Pool Health — LLM 池健康探测器
// ═══════════════════════════════════════════════════════════════════
pub struct LlmPoolHealth;
impl LlmPoolHealth {
    /// Evaluate the health of the LLM provider pool.
    ///
    /// Note: Real implementation needs — returns a snapshot of pool metrics.
    /// Consider: adding time-windowed health tracking, provider-specific
    /// health scores, and trend analysis for pool degradation detection.
    pub fn evaluate(gw: &GatewayV2, min_free: usize) -> PoolHealthReport {
        let providers = gw.providers();
        let total = providers.len();
        let free = gw.available_free_providers().len();
        let model_locked = gw.model_locked_count();
        let sufficient = gw.is_pool_sufficient(min_free);
        let local = providers
            .iter()
            .filter(|n| n.contains("ollama") || n.contains("vllm") || n.contains("llama"))
            .count();
        PoolHealthReport {
            total,
            free,
            paid: total.saturating_sub(free),
            local,
            model_locked,
            sufficient,
            min_free,
        }
    }

    /// Generate a human-readable summary of pool health.
    ///
    /// Note: Real implementation needs — simple format string. Consider:
    /// structured logging integration and telemetry export.
    pub fn summarize(gw: &GatewayV2, min_free: usize) -> String {
        let r = Self::evaluate(gw, min_free);
        format!(
            "LLM pool health: total={} free={} paid={} local={} model_locked={} sufficient={} (min_free={})",
            r.total, r.free, r.paid, r.local, r.model_locked, r.sufficient, r.min_free
        )
    }
}
// ═══════════════════════════════════════════════════════════════════
// GatewayV2 Resilience Extensions — 韧性接线
// ═══════════════════════════════════════════════════════════════════
impl GatewayV2 {
    /// Enable or disable the response cache.
    ///
    /// Note: Real implementation needs — simple toggle. Consider: adding
    /// cache warming on enable, and cache flush on disable.
    pub fn enable_response_cache(&mut self, enabled: bool) {
        self.response_cache_enabled = enabled;
    }

    /// Check if response cache is enabled.
    ///
    /// Note: Real implementation needs — returns current toggle state.
    pub fn response_cache_enabled(&self) -> bool {
        self.response_cache_enabled
    }

    /// Enable or disable the semantic cache tier of the chat completion path.
    ///
    /// ⛔ F1 止血（2026-10-19, D 审计）：**默认关**。该层判据是 64 维字符直方图
    /// 余弦 ≥0.98，共享大系统提示下不同问题即越过阈值（跨会话/跨模型误命中，
    /// 实测 30/30，`/tmp/nt_emb_sweep.py` 可复跑）⇒ 只有确认语义层适配当前工作负载
    /// 才可开启（真语义向量 + model 过滤落地前，开启即为已知风险）。
    pub fn enable_semantic_cache(&mut self, enabled: bool) {
        self.semantic_cache_enabled = enabled;
    }

    /// Check if the semantic cache tier is enabled (default: false).
    pub fn semantic_cache_enabled(&self) -> bool {
        self.semantic_cache_enabled
    }

    /// Get the total number of response cache hits.
    ///
    /// Note: Real implementation needs — returns counter from cache.
    /// Consider: adding hit rate calculation and time-windowed stats.
    pub fn response_cache_hits(&self) -> u64 {
        self.response_cache.lock().map(|c| c.hit_count()).unwrap_or(0)
    }

    /// Get the current number of entries in the response cache.
    ///
    /// Note: Real implementation needs — returns cache entry count.
    pub fn response_cache_len(&self) -> usize {
        self.response_cache.lock().map(|c| c.len()).unwrap_or(0)
    }

    /// Get the total number of response cache prefetch operations.
    ///
    /// Note: Real implementation needs — returns atomic counter.
    pub fn response_cache_prefetches(&self) -> u64 {
        self.response_cache_prefetches
            .load(std::sync::atomic::Ordering::Relaxed)
    }

    /// Enable or disable the response healer (malformed JSON repair).
    ///
    /// Note: Real implementation needs — simple toggle. Consider: adding
    /// healer statistics reset on disable.
    pub fn set_response_healer(&mut self, enabled: bool) {
        self.response_healer_enabled = enabled;
    }

    /// Check if response healer is enabled.
    ///
    /// Note: Real implementation needs — returns current toggle state.
    pub fn response_healer_enabled(&self) -> bool {
        self.response_healer_enabled
    }

    /// Get the (healed, unrepairable) counters from the response healer.
    ///
    /// Note: Real implementation needs — returns tuple of heal counts.
    /// Consider: adding per-provider breakdown and time-windowed stats.
    pub fn response_healer_counters(&self) -> (u64, u64) {
        match self.response_healer.lock() {
            Ok(h) => (h.heal_count(), h.unrepairable_count()),
            Err(_) => (0, 0),
        }
    }

    /// Enable or disable generation classification for analytics.
    ///
    /// Note: Real implementation needs — simple toggle. Consider: adding
    /// classification model hot-swap and statistics reset on toggle.
    pub(crate) fn _set_generation_classification(&mut self, enabled: bool) {
        self.generation_classification_enabled = enabled;
    }

    /// Check if generation classification is enabled.
    ///
    /// Note: Real implementation needs — returns current toggle state.
    pub fn generation_classification_enabled(&self) -> bool {
        self.generation_classification_enabled
    }

    /// Classify and record a generation event for analytics.
    ///
    /// Note: Real implementation needs — classifies prompt+response into task type,
    /// complexity, and domain. Records to GenerationAnalytics. Consider: adding
    /// sampling rate control, async batch recording, and classification model
    /// hot-swap without downtime.
    pub(crate) fn tag_generation(
        &self,
        request: &LlmRequest,
        response: &LlmResponse,
        provider_name: &str,
        latency_ms: f64,
        tokens: u32,
        success: bool,
    ) {
        if !self.generation_classification_enabled {
            return;
        }
        let prompt = request
            .messages
            .iter()
            .map(|m| m.content.clone())
            .collect::<Vec<_>>()
            .join("\n");
        let classification = match self.generation_classifier.lock() {
            Ok(c) => c.classify(&prompt, &response.content),
            Err(e) => {
                log::warn!("[gateway] generation_classifier poisoned: {}", e);
                return;
            }
        };
        let purpose = match classification.task_type {
            TaskType::ToolUse => LlmPurpose::ToolUse,
            TaskType::Summarization => LlmPurpose::Summarization,
            TaskType::Extraction => LlmPurpose::ToolUse,
            _ => LlmPurpose::AgentTurn,
        };
        let record = GenerationRecord {
            model: format!("{}/{}", provider_name, request.model),
            classification,
            prompt_len: prompt.len(),
            response_len: response.content.len(),
            latency_ms: latency_ms as u64,
            tokens,
            success,
            purpose,
        };
        if let Ok(mut analytics) = self.generation_analytics.lock() {
            analytics.record(&record);
        }
    }

    /// Take a snapshot of generation analytics: total count and distributions.
    ///
    /// Note: Real implementation needs — returns (total, task_type_dist, complexity_dist, domain_dist).
    /// Consider: adding time-windowed snapshots and per-provider breakdowns.
    pub(crate) fn _generation_analytics_snapshot(&self) -> (u64, HashMap<String, u64>, HashMap<String, u64>, HashMap<String, u64>) {
        match self.generation_analytics.lock() {
            Ok(a) => (
                a.total,
                a.distribution("task_type"),
                a.distribution("complexity"),
                a.distribution("domain"),
            ),
            Err(_) => (0, HashMap::new(), HashMap::new(), HashMap::new()),
        }
    }

    /// Trigger market router re-evaluation if the re-evaluation interval has elapsed.
    ///
    /// Note: Real implementation needs — delegates to MarketRouter::re_evaluate.
    /// Consider: adding event notification on weight changes and configurable
    /// re-evaluation intervals.
    pub fn maybe_re_evaluate(&self) -> bool {
        let states = self.states.read().unwrap_or_else(|e| {
            log::warn!("[gateway] states RwLock poisoned: {}", e);
            e.into_inner()
        });
        let refs: Vec<&ProviderState> = states.values().collect();
        match self.market_router.lock() {
            Ok(mut router) => router.re_evaluate(&refs),
            Err(e) => {
                log::warn!("[gateway] market_router Mutex poisoned: {}", e);
                false
            }
        }
    }

    /// Heal malformed JSON in response and cache the result.
    ///
    /// Note: Real implementation needs — applies ResponseHealer if enabled, then
    /// caches in ResponseCache if enabled. Consider: adding response validation
    /// after healing, cache key deduplication, and heal statistics reporting.
    pub(crate) fn heal_and_cache_response(&self, request: &LlmRequest, response: LlmResponse) -> LlmResponse {
        let mut response = response;
        if self.response_healer_enabled {
            if let Ok(mut healer) = self.response_healer.lock() {
                if response.content.contains('{') || response.content.contains('[') {
                    response.content = healer.heal(&response.content);
                }
            }
        }
        if self.response_cache_enabled {
            let rc_key = ResponseCache::key_for_request(&request.model, &self.prompt_cache_key(request));
            if let Ok(mut rc) = self.response_cache.lock() {
                // F5：无合格牺牲者（全 pinned）时 insert 拒绝写入 —— 此处不区分，
                // 缓存未写入不影响响应返回。
                let _ = match serde_json::to_string(&response) {
                    Ok(serialized) => rc.insert(&rc_key, serialized),
                    Err(_) => rc.insert(&rc_key, response.content.clone()),
                };
                let hints = rc.lookahead_hints(&rc_key);
                if !hints.is_empty() {
                    // P0-7 lookahead：只累计**真实命中**。旧实现每次插入都 +1，
                    // 而 hint 键（`{model}|fp=lookahead:N`）当前无生产者 ⇒ 生产中
                    // 恒 miss，那个计数是「尝试次数」不是「命中」，属于不可失败的假遥测。
                    let (hits, _) = rc.prefetch_lookahead(&hints);
                    if hits > 0 {
                        self.response_cache_prefetches
                            .fetch_add(hits as u64, std::sync::atomic::Ordering::Relaxed);
                    }
                }
            }
        }
        response
    }

    /// Extract concatenated text content from all messages in a request.
    ///
    /// Note: Real implementation needs — joins all message content with newlines.
    /// Consider: adding role-aware extraction, tool call content handling, and
    /// content truncation for very long requests.
    pub(crate) fn prompt_text(&self, request: &LlmRequest) -> String {
        request
            .messages
            .iter()
            .map(|m| m.content.clone())
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// Build a deterministic cache key from request parameters.
    ///
    /// **F2 硬化（2026-10-19，D 审计）**：旧键只含 `content + max_tokens +
    /// thinking_budget + tools[名字] + structured_output + prefix` —— **不含
    /// temperature / role / 消息内 tool_calls** ⇒ 同 prompt 不同采样参数或不同角色
    /// 会撞键读到对方响应（`response_cache` 命中后直接返回，等于用错误参数的结果）。
    ///
    /// 现覆盖的维度（任一不同 ⇒ 键不同）：
    /// - `role:content` 逐消息（role 进键，防 user/assistant 同文本撞键）；
    /// - 消息内 `tool_calls` 的 `id/name/arguments`（多轮工具对话的身份面）；
    /// - `tool_call_id`（工具回执归属）；
    /// - `temperature`（采样参数；`f32` 用 `{:?}` 保确定位串，NaN 也不 panic）；
    /// - **工具全量身份**：`name + description + input_schema`（排序归一顺序）；
    /// - **`provider_params`**（排序归一迭代序；值不同 ⇒ 键不同）；
    /// - **`image_data` 的 64 位指纹**（视觉输入是请求身份面；原始 base64 不入键）；
    /// - 既有：`max_tokens` / `thinking_budget` / `structured_output` /
    ///   `cacheable_prefix_tokens`。
    ///
    /// ⛔ `constraint_json` 刻意不入键（不进入 provider 请求体，入键只会假 miss）。
    ///
    /// ⛔ 键里**不放** provider 名（`key_for_request` 首段已含 model；本仓约定
    /// `{provider}/{model}`，provider 前缀在 model 字符串内）。
    pub(crate) fn prompt_cache_key(&self, request: &LlmRequest) -> String {
        let content = self.prompt_text(request);
        // 工具身份面：name + description + input_schema 全量。同 name 不同 schema
        // 对 provider 是两个不同请求（旧键只看 name ⇒ 撞键）。
        let mut tools: Vec<String> = request
            .tools
            .iter()
            .map(|t| format!("{}|{}|{}", t.name, t.description, t.input_schema))
            .collect::<Vec<_>>();
        tools.sort_unstable();
        let tools_fp = tools.join(";");
        let structured_fp = match &request.structured_output {
            Some(s) => serde_json::to_string(s).unwrap_or_else(|e| {
                log::warn!("[gateway] structured_output serialization failed for cache key: {}", e);
                String::new()
            }),
            None => String::new(),
        };
        // provider 专用参数：HashMap 迭代序不稳定，排序后全量入键。
        let mut params: Vec<String> = request
            .provider_params
            .iter()
            .map(|(k, v)| format!("{}={}", k, v))
            .collect::<Vec<_>>();
        params.sort_unstable();
        let params_fp = params.join(";");
        // 图像：data-URI/base64 可能上 MB —— 只入 64 位指纹（键不膨胀）；
        // 同文本不同图像必须是不同键（视觉输入是请求身份的一部分）。
        let image_fp = request
            .image_data
            .as_deref()
            .map(|img| {
                let mut h = std::collections::hash_map::DefaultHasher::new();
                img.hash(&mut h);
                format!("{:016x}", h.finish())
            })
            .unwrap_or_default();
        // 逐消息身份面：role 参与；tool_calls / tool_call_id 参与。
        let msgs_fp = request
            .messages
            .iter()
            .map(|m| {
                let calls_fp = m
                    .tool_calls
                    .as_ref()
                    .map(|cs| {
                        cs.iter()
                            .map(|c| format!("{}:{}:{}", c.id, c.name, c.arguments))
                            .collect::<Vec<_>>()
                            .join(";")
                    })
                    .unwrap_or_default();
                let call_id_fp = m.tool_call_id.as_deref().unwrap_or("");
                format!(
                    "{:?}|{}|calls=[{}]|call_id={}",
                    m.role, m.content, calls_fp, call_id_fp
                )
            })
            .collect::<Vec<_>>()
            .join("\n");
        // ⛔ `constraint_json` 不入键：全仓无 provider 转换器消费（2026-10-19 复核），
        // 它若入键只会制造假 miss。
        format!(
            "{}|msgs=[{}]|temp={:?}|max={}|think={:?}|tools=[{}]|params=[{}]|img={}|struct={}|prefix={:?}",
            content,
            msgs_fp,
            request.temperature,
            request.max_tokens,
            request.thinking_budget,
            tools_fp,
            params_fp,
            image_fp,
            structured_fp,
            request.cacheable_prefix_tokens
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_pool_health_empty() {
        let gw = GatewayV2::new();
        let r = LlmPoolHealth::evaluate(&gw, 3);
        assert_eq!(r.total, 0);
        assert_eq!(r.free, 0);
        assert!(!r.sufficient);
        assert_eq!(r.min_free, 3);
    }

    #[test]
    fn test_pool_health_summary() {
        let gw = GatewayV2::new();
        let s = LlmPoolHealth::summarize(&gw, 3);
        assert!(s.contains("LLM pool health"));
        assert!(s.contains("total=0"));
    }

    // ── ResponseCache 缓存正确性硬化（2026-10-19，F2/F5/F7/F4）───────────

    /// F2（红→绿）：缓存键不含 temperature / role / tool_calls ⇒ 同 prompt 的
    /// 不同请求撞键，读到对方的响应。
    #[test]
    fn test_response_cache_key_covers_temperature_role_tool_calls() {
        use crate::l1_action::nt_core_llm::{Role, ToolCallInfo};

        let gw = GatewayV2::new();

        // temperature 维：仅参数不同，prompt 完全相同。
        let mut cold = LlmRequest::new("llm7/m", "hello");
        cold.temperature = Some(0.0);
        let mut hot = LlmRequest::new("llm7/m", "hello");
        hot.temperature = Some(1.0);
        let k_cold = ResponseCache::key_for_request(&cold.model, &gw.prompt_cache_key(&cold));
        let k_hot = ResponseCache::key_for_request(&hot.model, &gw.prompt_cache_key(&hot));
        assert_ne!(k_cold, k_hot, "temperature 不同不得共用缓存键");
        let mut cache = ResponseCache::new(4);
        cache.insert(&k_cold, "temp=0 的响应".to_string());
        assert_eq!(
            cache.cache(&k_hot),
            None,
            "不同 temperature 的请求不得读到对方的缓存响应（撞键）"
        );

        // role 维：同 content、不同 role。
        let mut as_user = LlmRequest::new("llm7/m", "hello");
        as_user.messages = vec![Message::new(Role::User, "hello")];
        let mut as_system = LlmRequest::new("llm7/m", "hello");
        as_system.messages = vec![Message::new(Role::System, "hello")];
        assert_ne!(
            gw.prompt_cache_key(&as_user),
            gw.prompt_cache_key(&as_system),
            "role 不同不得共用缓存键"
        );

        // 消息内 tool_calls 维：同 role/content，一个带工具调用、一个不带。
        let mut with_calls = LlmRequest::new("llm7/m", "");
        with_calls.messages = vec![Message::assistant_with_calls(
            "",
            vec![ToolCallInfo {
                id: "call-1".into(),
                name: "lookup".into(),
                arguments: "{\"q\":1}".into(),
                function: None,
                call_type: None,
            }],
        )];
        let mut without_calls = LlmRequest::new("llm7/m", "");
        without_calls.messages = vec![Message::new(Role::Assistant, "")];
        assert_ne!(
            gw.prompt_cache_key(&with_calls),
            gw.prompt_cache_key(&without_calls),
            "消息内 tool_calls 不同不得共用缓存键"
        );

        // provider/model 维：已在键里 —— rc 键首段即 model（本仓约定
        // `{provider}/{model}`，provider 前缀在 model 字符串中）；
        // exact 层则把 model 作为 namespace 传入 `get_exact`。
        assert_ne!(
            ResponseCache::key_for_request("prov-a/m", "fp"),
            ResponseCache::key_for_request("prov-b/m", "fp"),
            "provider/model 维必须参与缓存键"
        );
    }

    /// F2 补强（2026-10-19）：旧键只看工具**名字**，且完全忽略 `provider_params`
    /// 与 `image_data` —— 三者都是 provider 请求身份面，任一不同都会拿到错误响应。
    /// 反证：`constraint_json` 不进 provider 请求体，**刻意不入键**（防假 miss）。
    #[test]
    fn test_response_cache_key_covers_image_params_tool_schema() {
        use crate::l1_action::nt_core_llm::Tool;

        let gw = GatewayV2::new();
        let base = LlmRequest::new("llm7/m", "describe");

        // image_data：同文本不同图 ⇒ 不同键；无图 vs 有图也必须是不同键。
        let mut img_a = base.clone();
        img_a.image_data = Some("data:image/png;base64,AAAA".into());
        let mut img_b = base.clone();
        img_b.image_data = Some("data:image/png;base64,BBBB".into());
        assert_ne!(
            gw.prompt_cache_key(&img_a),
            gw.prompt_cache_key(&img_b),
            "不同图像不得共用缓存键"
        );
        assert_ne!(
            gw.prompt_cache_key(&base),
            gw.prompt_cache_key(&img_a),
            "无图 vs 有图不得共用缓存键"
        );

        // provider_params：值不同 ⇒ 键不同；插入顺序不同 ⇒ 键相同（排序归一）。
        let mut p_low = base.clone();
        p_low
            .provider_params
            .insert("top_p".into(), serde_json::json!(0.1));
        let mut p_high = base.clone();
        p_high
            .provider_params
            .insert("top_p".into(), serde_json::json!(0.9));
        assert_ne!(
            gw.prompt_cache_key(&p_low),
            gw.prompt_cache_key(&p_high),
            "provider_params 值不同不得共用缓存键"
        );
        let mut p_order_a = base.clone();
        p_order_a
            .provider_params
            .insert("a".into(), serde_json::json!(1));
        p_order_a
            .provider_params
            .insert("z".into(), serde_json::json!(2));
        let mut p_order_b = base.clone();
        p_order_b
            .provider_params
            .insert("z".into(), serde_json::json!(2));
        p_order_b
            .provider_params
            .insert("a".into(), serde_json::json!(1));
        assert_eq!(
            gw.prompt_cache_key(&p_order_a),
            gw.prompt_cache_key(&p_order_b),
            "同参数不同插入序必须同键（否则假 miss）"
        );

        // 工具身份：同 name 不同 input_schema / description ⇒ 不同键。
        let tool = |schema: serde_json::Value, desc: &str| Tool {
            name: "lookup".into(),
            description: desc.into(),
            input_schema: schema,
        };
        let mut t1 = base.clone();
        t1.tools = vec![tool(serde_json::json!({"type": "object"}), "d")];
        let mut t2 = base.clone();
        t2.tools = vec![tool(
            serde_json::json!({"type": "object", "required": ["q"]}),
            "d",
        )];
        let mut t3 = base.clone();
        t3.tools = vec![tool(serde_json::json!({"type": "object"}), "other")];
        assert_ne!(
            gw.prompt_cache_key(&t1),
            gw.prompt_cache_key(&t2),
            "同 name 不同 input_schema 不得共用缓存键"
        );
        assert_ne!(
            gw.prompt_cache_key(&t1),
            gw.prompt_cache_key(&t3),
            "同 name 不同 description 不得共用缓存键"
        );

        // 反证：constraint_json 无 provider 消费者 ⇒ 不入键。
        let mut constrained = base.clone();
        constrained.constraint_json = Some(serde_json::json!({"max_cost": 1}));
        assert_eq!(
            gw.prompt_cache_key(&base),
            gw.prompt_cache_key(&constrained),
            "constraint_json 不入键（无 provider 消费，入键只会假 miss）"
        );
    }

    /// F5（红→绿）：容量打满且条目全部 pinned 时 `lru_key == None`，旧代码
    /// 跳过淘汰却仍执行 `entries.insert` ⇒ 容量不变式被击穿、entries 无界增长。
    #[test]
    fn test_response_cache_all_pinned_at_capacity_keeps_capacity_bound() {
        let mut cache = ResponseCache::new(2);
        cache.insert("k1", "v1".to_string());
        cache.insert("k2", "v2".to_string());
        assert!(cache.pin("k1"));
        assert!(cache.pin("k2"));

        cache.insert("k3", "v3".to_string());
        assert_eq!(cache.len(), 2, "全部 pinned 时不得越界写入");
        assert!(!cache.contains("k3"), "无合格牺牲者时新条目不应被缓存");

        // 解开一个 pin 后必须恢复淘汰能力（k1 是最久未用）。
        cache.unpin("k1");
        cache.insert("k3", "v3".to_string());
        assert_eq!(cache.len(), 2);
        assert!(!cache.contains("k1"), "被 unpin 的 LRU 条目成为牺牲者");
        assert_eq!(cache.cache("k1"), None, "被淘汰的条目不得命中");
        assert_eq!(cache.cache("k2"), Some("v2".to_string()));
        assert_eq!(cache.cache("k3"), Some("v3".to_string()));
        assert_eq!(
            cache.miss_count(),
            1,
            "被清（淘汰）条目的查询计入 miss，不得计 hit"
        );
    }

    /// F7（红→绿）：`pin()` 不校验条目存在 ⇒ 幽灵 pin 占满 `MAX_PINNED` 预算后，
    /// 真条目的 pin 全部返回 false（execution.rs 的「命中即 pin」静默失效），
    /// 且 `pinned_count()` 把死条目计成受保护条目。
    #[test]
    fn test_response_cache_pin_rejects_absent_entry() {
        let mut cache = ResponseCache::new(8);
        assert!(!cache.pin("ghost"), "未缓存的键不得 pin 成功");
        assert_eq!(cache.pinned_count(), 0, "死 pin 不得占用 pin 预算");

        // 预算未被幽灵占满：真条目仍可 pin。
        cache.insert("real", "v".to_string());
        assert!(cache.pin("real"), "真条目必须可 pin");
        assert_eq!(cache.pinned_count(), 1);
    }

    /// F4（红→绿）：旧实现无 TTL、命中即 pin ⇒ 条目永生（32 条 pin 上限内
    /// 永不过期，响应内容被永久复用）。现 TTL 默认 300s、`with_ttl` 可覆盖；
    /// 过期条目视同不存在：查询计 miss 不计 hit，并同步摘除 pin。
    #[test]
    fn test_response_cache_ttl_expiry_clears_entry_and_pin() {
        let mut cache = ResponseCache::new(8).with_ttl(Duration::from_millis(1));
        cache.insert("k", "v".to_string());
        assert!(cache.pin("k"));
        std::thread::sleep(Duration::from_millis(5));

        assert!(!cache.contains("k"), "TTL 过期后 contains 必须为 false");
        assert_eq!(cache.cache("k"), None, "TTL 过期后查询必须 miss");
        assert_eq!(cache.miss_count(), 1, "过期查询计 miss 不计 hit");
        assert_eq!(cache.hit_count(), 0);
        assert_eq!(cache.len(), 0, "过期条目应被摘除");
        assert_eq!(cache.pinned_count(), 0, "过期条目的 pin 必须同步摘除");
    }
}

#![allow(dead_code)]

use std::collections::{HashMap, VecDeque};
use std::sync::RwLock;
use std::time::{Duration, Instant};

use super::pricing;
use crate::l1_action::nt_io::nt_io_provider::catalog::provider_catalog::lookup_provider;

// ═══════════════════════════════════════════════════════════════════
// ML Predictor — 预测请求延迟和成功率
// ═══════════════════════════════════════════════════════════════════

/// ML 预测模型 — 预测请求延迟和成功率
pub struct MLPredictor {
    /// 历史数据: provider -> (latencies, successes)
    data: RwLock<HashMap<String, ProviderStats>>,
}

#[derive(Debug, Clone)]
struct ProviderStats {
    latencies: Vec<(Duration, bool)>,
    last_update: Instant,
}

#[derive(Debug, Clone)]
pub struct LatencyPrediction {
    pub p50: Duration,
    pub p95: Duration,
    pub p99: Duration,
    pub confidence: f64,
}

impl MLPredictor {
    /// Create an empty MLPredictor with no historical data.
    ///
    /// Note: Real implementation needs — consider loading historical provider stats
    /// from KB on construction to avoid cold-start prediction bias.
    pub fn new() -> Self {
        Self {
            data: RwLock::new(HashMap::new()),
        }
    }

    /// Record a latency observation for a provider.
    ///
    /// Note: Real implementation needs — the sliding window caps at 1000 entries per provider.
    /// Consider adding: decay-weighted recording (recent observations weighted higher),
    /// outlier rejection before recording, and correlation with error rate.
    pub fn record(&self, provider: &str, latency: Duration, success: bool) {
        let mut data = self.data.write().unwrap_or_else(|e| e.into_inner());
        let stats = data
            .entry(provider.to_string())
            .or_insert_with(|| ProviderStats {
                latencies: Vec::new(),
                last_update: Instant::now(),
            });
        stats.latencies.push((latency, success));
        if stats.latencies.len() > 1000 {
            stats.latencies.drain(0..500);
        }
        stats.last_update = Instant::now();
    }

    /// Predict latency percentiles for a provider based on historical data.
    ///
    /// Note: Real implementation needs — p95/p99 calculation uses simple indexing which
    /// may be inaccurate for small sample sizes. Consider:
    /// - Linear interpolation for percentile estimation
    /// - Confidence intervals based on sample size
    /// - Time-decay weighting (recent observations more relevant)
    /// - Distribution fitting (log-normal is common for latency data)
    pub fn predict_latency(&self, provider: &str) -> Option<LatencyPrediction> {
        let data = self.data.read().unwrap_or_else(|e| e.into_inner());
        let stats = data.get(provider)?;

        let mut sorted: Vec<Duration> = stats.latencies.iter().map(|(d, _)| *d).collect();
        sorted.sort();

        if sorted.is_empty() {
            return None;
        }

        let len = sorted.len();
        let p50 = sorted[len / 2];
        let p95 = sorted[(len as f64 * 0.95) as usize];
        let p99 = sorted[((len as f64 * 0.99) as usize).min(len - 1)];

        let success_count = stats.latencies.iter().filter(|(_, s)| *s).count();
        let confidence = success_count as f64 / len as f64;

        Some(LatencyPrediction {
            p50,
            p95,
            p99,
            confidence,
        })
    }

    /// Predict success rate for a provider based on historical observations.
    ///
    /// Note: Real implementation needs — returns 0.5 (neutral prior) for unknown providers.
    /// Consider adding: Bayesian updating with beta prior, time-decay for old observations,
    /// and distinction between different error types (transient vs permanent).
    pub fn predict_success_rate(&self, provider: &str) -> f64 {
        let data = self.data.read().unwrap_or_else(|e| e.into_inner());
        match data.get(provider) {
            Some(stats) if !stats.latencies.is_empty() => {
                stats.latencies.iter().filter(|(_, s)| *s).count() as f64
                    / stats.latencies.len() as f64
            }
            _ => 0.5,
        }
    }

    /// Return names of all providers with recorded observations.
    ///
    /// Note: Real implementation needs — returns all providers ever recorded, including
    /// those with stale data. Consider: filtering by last_update timestamp to return
    /// only recently active providers.
    pub fn get_providers(&self) -> Vec<String> {
        self.data
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .keys()
            .cloned()
            .collect()
    }
}

impl Default for MLPredictor {
    fn default() -> Self {
        Self::new()
    }
}

// ═══════════════════════════════════════════════════════════════════
// Intelligent Router — 基于请求特征选择最优 provider
// ═══════════════════════════════════════════════════════════════════

/// 请求特征 — 用于智能路由决策
#[derive(Debug, Clone)]
pub struct RequestProfile {
    pub complexity: f64,
    pub token_estimate: u32,
    pub latency_sla: Duration,
    /// ⛔ **未接线规格**（nt-unwired-spec）：本字段零读点 ——
    ///    功能已**声明**但读者未实现。⛔ **不要删**（删掉即销毁规格）。
    pub requires_streaming: bool,
    pub cost_budget: Option<f64>,
}

/// Provider 路由权重
#[derive(Debug, Clone)]
pub struct ProviderWeight {
    pub provider: String,
    pub weight: f64,
    pub avg_latency: Duration,
    pub error_rate: f64,
    pub cost_per_1k: f64,
}

/// 智能路由器 — 基于请求特征选择最优 provider
pub struct IntelligentRouter {
    weights: RwLock<HashMap<String, ProviderWeight>>,
    history: RwLock<VecDeque<RouteDecision>>,
    max_history: usize,
}

#[derive(Debug, Clone)]
pub struct RouteDecision {
    pub provider: String,
    pub complexity: f64,
    pub latency: Duration,
    pub success: bool,
    pub timestamp: Instant,
}

impl IntelligentRouter {
    /// Create an empty IntelligentRouter with no registered providers.
    ///
    /// Note: Real implementation needs — `route()` returns None until providers are
    /// registered. Consider: auto-registering from provider catalog on construction.
    pub fn new() -> Self {
        Self {
            weights: RwLock::new(HashMap::new()),
            history: RwLock::new(VecDeque::new()),
            max_history: 1000,
        }
    }

    /// Register a provider with its routing weight profile.
    ///
    /// Note: Real implementation needs — overwrites existing registration without
    /// merging historical data. Consider: preserving historical latency/error stats
    /// when re-registering a provider.
    pub fn register_provider(&self, weight: ProviderWeight) {
        self.weights
            .write()
            .unwrap_or_else(|e| e.into_inner())
            .insert(weight.provider.clone(), weight);
    }

    /// Route a request to the best provider based on request profile and provider weights.
    ///
    /// Note: Real implementation needs — the scoring heuristic is simplistic (linear combination
    /// of latency, cost, success rate, error rate). Consider:
    /// - Multi-armed bandit approach (Thompson sampling or UCB)
    /// - Context-aware scoring (different weights for different task types)
    /// - Latency SLA enforcement (reject providers that can't meet the SLA)
    /// - Cost optimization under budget constraints
    pub fn route(&self, profile: &RequestProfile) -> Option<String> {
        let weights = self.weights.read().unwrap_or_else(|e| e.into_inner());
        let history = self.history.read().unwrap_or_else(|e| e.into_inner());

        let mut best: Option<(&str, f64)> = None;

        for (name, pw) in weights.iter() {
            let mut score = 100.0;

            // 复杂度匹配: 高复杂度 → 高性能 provider
            if profile.complexity > 0.8 {
                score -= pw.avg_latency.as_millis() as f64 * 0.1;
            }

            // 成本约束 — 已知模型走「价格真源」估算; 未知模型中性回退到调用方
            // 登记的 `cost_per_1k`（不臆造价格, 恒 0 注册时即旧行为）。
            // 路由期只有输入侧 token 量: 缓存读=0、输出=0 —— 不臆造输出比例;
            // 调用方若要含输出/缓存的精确估算, 走 pricing::estimate_cost_usd 全参。
            if let Some(budget) = profile.cost_budget {
                // 2026-10-19 修复：本表只登记 provider 名，旧实现直接把它当模型 id
                // 查价（付费档恒 MISS ⇒ 成本项恒 0）。改用 catalog 默认模型换算；
                // catalog 未收录时回退 provider 名（保持中性，不臆造）。
                let priced_model = lookup_provider(&pw.provider)
                    .map(|info| info.default_model)
                    .unwrap_or(pw.provider.as_str());
                let est_cost = match pricing::estimate_cost_usd(
                    priced_model,
                    u64::from(profile.token_estimate),
                    0,
                    0,
                ) {
                    // 已知模型: 牌价估算（免费/本地档为真 0 价, 非未知中性）。
                    Some(est) => est.total_usd(),
                    // 未知模型: 沿用调用方成本字段（保持既有评分结构）。
                    None => (profile.token_estimate as f64 / 1000.0) * pw.cost_per_1k,
                };
                if est_cost > budget {
                    // 超预算惩罚, 上限 4× 预算（沿用旧口径, 保证有限罚分）。
                    score -= 50.0 * (est_cost / budget).min(4.0);
                }
            }

            // 历史成功率
            let recent: Vec<_> = history
                .iter()
                .filter(|d| d.provider == *name)
                .rev()
                .take(10)
                .collect();
            if !recent.is_empty() {
                let success_rate =
                    recent.iter().filter(|d| d.success).count() as f64 / recent.len() as f64;
                score += success_rate * 20.0;
            }

            // 错误率惩罚
            score -= pw.error_rate * 30.0;

            match best {
                None => best = Some((name, score)),
                Some((_, best_score)) if score > best_score => {
                    best = Some((name, score));
                }
                _ => {}
            }
        }

        best.map(|(name, _)| name.to_string())
    }

    /// Record a routing decision outcome for historical analysis.
    ///
    /// Note: Real implementation needs — history is capped at 1000 entries (FIFO eviction).
    /// Consider: importance-weighted eviction (keep high-impact decisions), and temporal
    /// decay for older decisions in route() scoring.
    pub fn record_decision(&self, decision: RouteDecision) {
        let mut history = self.history.write().unwrap_or_else(|e| e.into_inner());
        if history.len() >= self.max_history {
            history.pop_front();
        }
        history.push_back(decision);
    }

    /// Update provider weight based on observed outcome (EMA smoothing).
    ///
    /// Note: Real implementation needs — the alpha=0.1 smoothing factor is hardcoded.
    /// Consider: adaptive alpha based on observation count (more data → lower alpha),
    /// separate tracking of latency vs error rate EMA, and weight decay for providers
    /// not recently observed.
    pub fn update_weight(&self, provider: &str, success: bool, latency: Duration) {
        let mut weights = self.weights.write().unwrap_or_else(|e| e.into_inner());
        if let Some(pw) = weights.get_mut(provider) {
            let alpha = 0.1;
            let lat_ms = latency.as_millis() as f64;
            pw.avg_latency = Duration::from_millis(
                (alpha * lat_ms + (1.0 - alpha) * pw.avg_latency.as_millis() as f64) as u64,
            );
            if success {
                pw.error_rate *= 0.95;
            } else {
                pw.error_rate = (pw.error_rate + 0.1).min(1.0);
            }
        }
    }
}

impl Default for IntelligentRouter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_prediction() {
        // HONESTY: Tests MLPredictor mechanics with synthetic data. The fabricated
        // latencies (100+i ms) and success flags are test inputs, NOT real observations.
        // This verifies the predictor computes p50/p95/confidence from recorded data,
        // NOT that predictions are accurate for real traffic.
        // Wire real latency telemetry from EventBus to validate prediction
        // accuracy against actual provider performance.
        let predictor = MLPredictor::new();
        for i in 0..100 {
            predictor.record("fast", Duration::from_millis(100 + i), true);
        }
        let pred = predictor.predict_latency("fast").unwrap();
        assert!(
            pred.p50 > Duration::from_millis(100),
            "p50 should exceed minimum recorded latency"
        );
        assert!(pred.p95 > pred.p50, "p95 should exceed p50");
        // Confidence is derived from sample count (100 samples), not from real accuracy.
        // A low confidence with 100 samples would indicate a bug in the predictor.
        assert!(
            pred.confidence > 0.0,
            "confidence should be positive for 100 samples, got {}",
            pred.confidence
        );
    }

    #[test]
    fn test_success_rate() {
        // HONESTY: Tests that success_rate reflects the ratio of success flags in
        // synthetic data (80/100 = 0.8). This verifies rate calculation plumbing,
        // NOT that real providers have this reliability.
        // Wire real provider success/failure events to compute actual
        // success rates from production traffic.
        let predictor = MLPredictor::new();
        for _ in 0..80 {
            predictor.record("reliable", Duration::from_millis(100), true);
        }
        for _ in 0..20 {
            predictor.record("reliable", Duration::from_millis(200), false);
        }
        let rate = predictor.predict_success_rate("reliable");
        // Assert ratio matches input proportions, not a "good" success rate
        assert!(
            (rate - 0.8).abs() < 0.01,
            "success rate should match input ratio 80/100, got {}",
            rate
        );
    }

    #[test]
    fn test_route_by_complexity() {
        let router = IntelligentRouter::new();
        router.register_provider(ProviderWeight {
            provider: "fast".into(),
            weight: 1.0,
            avg_latency: Duration::from_millis(100),
            error_rate: 0.01,
            cost_per_1k: 0.01,
        });
        router.register_provider(ProviderWeight {
            provider: "slow".into(),
            weight: 1.0,
            avg_latency: Duration::from_millis(500),
            error_rate: 0.05,
            cost_per_1k: 0.005,
        });

        let profile = RequestProfile {
            complexity: 0.9,
            token_estimate: 500,
            latency_sla: Duration::from_secs(5),
            requires_streaming: false,
            cost_budget: None,
        };

        let result = router.route(&profile).unwrap();
        assert_eq!(result, "fast");
    }

    #[test]
    fn test_route_cost_constraint() {
        let router = IntelligentRouter::new();
        router.register_provider(ProviderWeight {
            provider: "expensive".into(),
            weight: 1.0,
            avg_latency: Duration::from_millis(100),
            error_rate: 0.01,
            cost_per_1k: 0.1,
        });
        router.register_provider(ProviderWeight {
            provider: "cheap".into(),
            weight: 1.0,
            avg_latency: Duration::from_millis(200),
            error_rate: 0.01,
            cost_per_1k: 0.005,
        });

        let profile = RequestProfile {
            complexity: 0.5,
            token_estimate: 1000,
            latency_sla: Duration::from_secs(10),
            requires_streaming: false,
            cost_budget: Some(0.003),
        };

        let result = router.route(&profile).unwrap();
        assert_eq!(result, "cheap");
    }

    #[test]
    fn test_route_cost_monotone_for_known_models() {
        // HONESTY: 验证「价格真源」接线后的成本项单调性 —— 同预算下更贵的已知
        // 模型罚分更重 ⇒ 更便宜者胜。两个成本字段故意反设（opus=0.0,
        // deepseek=10.0）: 若评分器仍偷懒只吃调用方字段, 胜负会反转 ⇒
        // 该测试能证伪「真源未接线」。
        let router = IntelligentRouter::new();
        router.register_provider(ProviderWeight {
            provider: "claude-opus-5".into(),
            weight: 1.0,
            avg_latency: Duration::from_millis(100),
            error_rate: 0.0,
            cost_per_1k: 0.0, // 过时字段 — 已知模型不应采纳
        });
        router.register_provider(ProviderWeight {
            provider: "deepseek-v4-flash".into(),
            weight: 1.0,
            avg_latency: Duration::from_millis(100),
            error_rate: 0.0,
            cost_per_1k: 10.0, // 虚高字段 — 亦不应采纳
        });

        let profile = RequestProfile {
            complexity: 0.5, // 不触发延迟项, 隔离成本项
            token_estimate: 1_000_000,
            latency_sla: Duration::from_secs(10),
            requires_streaming: false,
            cost_budget: Some(0.05), // 两者都超预算: opus $5.00 vs flash $0.15
        };

        let result = router.route(&profile).expect("应选出 provider");
        assert_eq!(result, "deepseek-v4-flash", "更便宜的已知模型应胜出");
    }

    #[test]
    fn test_route_known_free_tier_beats_over_budget_paid() {
        // HONESTY: 验证免费档是「真 0 价」而非未知中性 —— 即便 groq 延迟高
        // （1000ms, 吃复杂度罚分）且成本字段被误设为 1.0, 0 价真源也应让它在
        // 极小预算（$0.01）下胜过贵价 opus。若免费档未接线（走 1.0 回退, 罚满
        // -200), groq 将反输 ⇒ 可证伪。
        let router = IntelligentRouter::new();
        router.register_provider(ProviderWeight {
            provider: "groq/llama-3.3-70b-versatile".into(),
            weight: 1.0,
            avg_latency: Duration::from_millis(1000),
            error_rate: 0.0,
            cost_per_1k: 1.0, // 误设字段 — 免费档应无视它
        });
        router.register_provider(ProviderWeight {
            provider: "claude-opus-5".into(),
            weight: 1.0,
            avg_latency: Duration::from_millis(100),
            error_rate: 0.0,
            cost_per_1k: 0.0,
        });

        let profile = RequestProfile {
            complexity: 0.9, // 高复杂度: groq 吃延迟罚分（-100）, opus 仅 -10
            token_estimate: 1_000_000,
            latency_sla: Duration::from_secs(10),
            requires_streaming: false,
            cost_budget: Some(0.01),
        };

        let result = router.route(&profile).expect("应选出 provider");
        assert_eq!(
            result, "groq/llama-3.3-70b-versatile",
            "0 价免费档应胜过超预算贵价档"
        );
    }
}

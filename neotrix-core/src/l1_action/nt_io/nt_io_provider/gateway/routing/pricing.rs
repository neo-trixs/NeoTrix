//! 价格真源 (P4-A) — 模型名 → 公开牌价估算。
//!
//! 背景: 路由评分的成本项此前只吃调用方手填的 `ProviderWeight.cost_per_1k`
//! （生产上该表零注册 ⇒ 实际是恒 0 存根 ⇒ 成本项零权重）。本模块先建
//! 「价格真源」: 已知模型给出可分解的估算成本；未知模型返回 `None`
//! （中性回退 — 不臆造价格，由调用方决定回退口径）。
//!
//! ⛔ 边界声明: 这是**估算**表, 不是账单真值。折扣/峰谷/批量/区域加价一律
//! 不建模；目录价漂移时**必须回访更新**本表（见 `PRICING_TABLE` 注释）。
//!
//! 匹配语义: 归一化（trim + 小写）后对 `{provider}/{model_id}` 或裸名做
//! **包含匹配, 最长模式优先**（防 `gpt-4o-mini` 被 `gpt-4o` 吞并 ~16.7× 高估）。

/// 单条价目 — 每 1M tokens 的美元单价。
struct PriceEntry {
    /// 匹配模式（全小写）— 对归一化模型名做包含匹配, 最长模式优先。
    patterns: &'static [&'static str],
    /// 输入（缓存未命中）US$ / 1M tokens。
    input_per_m: f64,
    /// 输出 US$ / 1M tokens。
    output_per_m: f64,
    /// 缓存读取（命中）US$ / 1M tokens。
    cache_read_per_m: f64,
}

/// 静态价目表 — 2026-10 公开牌价（估算；目录价会漂移，需定期回访）。
///
/// 来源（2026-10 回访快照）:
/// - Anthropic: platform.claude.com/docs/en/about-claude/pricing
/// - OpenAI:    developers.openai.com/api/docs/pricing
/// - DeepSeek:  api-docs.deepseek.com/quick_start/pricing
///   （峰谷计价: 取**谷价** — 覆盖 154/168 小时/周; 峰价为 2×）
///   （官方口径: `deepseek-chat`/`deepseek-reasoner` 为 v4-flash 的非思考/思考模式）
/// - Google:    ai.google.dev/gemini-api/docs/pricing（≤200K 上下文档）
/// - 免费/本地档: groq / cerebras 免费层为 $0; 本地推理无 API 账。
///
/// 收录口径: 免费/本地 3 条 + 付费代表型号 8 条（claude/gpt/deepseek/gemini
/// 各 2 条; gpt-4o-mini 单列防被 gpt-4o 前缀吞并）。
static PRICING_TABLE: &[PriceEntry] = &[
    // ── 免费 / 本地档 = 0.0 ──────────────────────────────────
    PriceEntry {
        patterns: &["groq"],
        input_per_m: 0.0,
        output_per_m: 0.0,
        cache_read_per_m: 0.0,
    },
    PriceEntry {
        patterns: &["cerebras"],
        input_per_m: 0.0,
        output_per_m: 0.0,
        cache_read_per_m: 0.0,
    },
    PriceEntry {
        // 本地推理（无 API 牌价账）: 注册名惯例 `ollama/...` / `llama.cpp/...` /
        // `local/...` 或裸名。
        patterns: &["ollama", "llama.cpp", "llamacpp", "local"],
        input_per_m: 0.0,
        output_per_m: 0.0,
        cache_read_per_m: 0.0,
    },
    // ── 付费档（代表型号）────────────────────────────────────
    PriceEntry {
        // Claude Sonnet 5: cache hit = 0.1× 输入价。
        patterns: &["claude-sonnet-5", "claude-5-sonnet"],
        input_per_m: 2.0,
        output_per_m: 10.0,
        cache_read_per_m: 0.20,
    },
    PriceEntry {
        // Claude Opus 5: cache hit = 0.1× 输入价。
        patterns: &["claude-opus-5", "claude-5-opus"],
        input_per_m: 5.0,
        output_per_m: 25.0,
        cache_read_per_m: 0.50,
    },
    PriceEntry {
        // gpt-4o-mini 必须单列: 若省略, 会被 `gpt-4o` 包含匹配吞并（~16.7× 高估）。
        patterns: &["gpt-4o-mini"],
        input_per_m: 0.15,
        output_per_m: 0.60,
        cache_read_per_m: 0.075,
    },
    PriceEntry {
        patterns: &["gpt-4o"],
        input_per_m: 2.50,
        output_per_m: 10.0,
        cache_read_per_m: 1.25,
    },
    PriceEntry {
        // deepseek-chat / deepseek-reasoner = v4-flash 非思考/思考模式（官方兼容名）。
        patterns: &["deepseek-v4-flash", "deepseek-flash", "deepseek-chat", "deepseek-reasoner"],
        input_per_m: 0.15,
        output_per_m: 0.60,
        cache_read_per_m: 0.003,
    },
    PriceEntry {
        patterns: &["deepseek-v4-pro"],
        input_per_m: 0.66,
        output_per_m: 1.98,
        cache_read_per_m: 0.022,
    },
    PriceEntry {
        // Gemini 2.5 Pro ≤200K 档（>200K 为 2×, 本表不建模长上下文加价）。
        patterns: &["gemini-2.5-pro"],
        input_per_m: 1.25,
        output_per_m: 10.0,
        cache_read_per_m: 0.125,
    },
    PriceEntry {
        patterns: &["gemini-2.5-flash"],
        input_per_m: 0.30,
        output_per_m: 2.50,
        cache_read_per_m: 0.03,
    },
];

/// 归一化 + 查找: 命中返回价目；未收录返回 `None`（中性，不臆造价格）。
///
/// 多个模式同时命中时取**最长模式**（确定性: 等长取表序靠前者）。
fn lookup_price(model: &str) -> Option<&'static PriceEntry> {
    let normalized = model.trim().to_lowercase();
    if normalized.is_empty() {
        return None;
    }
    let mut best: Option<(&'static PriceEntry, usize)> = None;
    for entry in PRICING_TABLE {
        for pattern in entry.patterns {
            if normalized.contains(pattern) {
                let hit_len = pattern.len();
                if best.map(|(_, len)| hit_len > len).unwrap_or(true) {
                    best = Some((entry, hit_len));
                }
            }
        }
    }
    best.map(|(entry, _)| entry)
}

/// 成本估算结果（USD, 三项可分解）。
///
/// ⛔ 只描述「按公开牌价估算」, 不等于账单真值（折扣/峰谷/批量/区域加价
/// 等在出口账侧另计）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CostEstimate {
    /// 输入（缓存未命中部分）成本。
    pub input_usd: f64,
    /// 缓存读取（命中）部分成本。
    pub cache_read_usd: f64,
    /// 输出成本。
    pub output_usd: f64,
}

impl CostEstimate {
    /// 三项之和（USD）。
    pub fn total_usd(&self) -> f64 {
        self.input_usd + self.cache_read_usd + self.output_usd
    }
}

/// 估算一次 LLM 调用的公开牌价成本（USD）。
///
/// `None` = 模型未收录（**未知模型中性回退** — 本函数不臆造价格;
/// 调用方自行决定回退口径, 如沿用既有成本字段）。
///
/// 计费口径: `cached_read_tokens` 视为 `input_tokens` 的**子集**
/// （OpenAI 兼容面 `prompt_tokens_details.cached_tokens` 语义）——
/// 命中部分按 cache_read 单价、未命中部分按 input 单价计; 缓存读数
/// clamp 到 input 防双计。Anthropic 风格（input 与 cache_read 分开计数）
/// 调用方请将两者之和作为 `input_tokens` 传入。
pub fn estimate_cost_usd(
    model: &str,
    input_tokens: u64,
    cached_read_tokens: u64,
    output_tokens: u64,
) -> Option<CostEstimate> {
    let price = lookup_price(model)?;
    const PER_MILLION: f64 = 1_000_000.0;
    let cached = cached_read_tokens.min(input_tokens);
    let fresh = input_tokens - cached;
    Some(CostEstimate {
        input_usd: (fresh as f64 / PER_MILLION) * price.input_per_m,
        cache_read_usd: (cached as f64 / PER_MILLION) * price.cache_read_per_m,
        output_usd: (output_tokens as f64 / PER_MILLION) * price.output_per_m,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const EPS: f64 = 1e-9;

    /// 表命中 + 归一化: 大小写、`{provider}/{model_id}` 前缀、
    /// openrouter 风格的嵌套前缀都应命中已知档。
    #[test]
    fn known_models_hit_after_normalization() {
        let free = estimate_cost_usd("GROQ/llama-3.3-70b-versatile", 1_000_000, 500_000, 200_000)
            .expect("groq 免费档应命中");
        assert_eq!(free.total_usd(), 0.0, "免费档应为 0 价");

        let sonnet = estimate_cost_usd("openrouter/anthropic/Claude-Sonnet-5", 1_000_000, 0, 0)
            .expect("claude-sonnet-5 应命中");
        assert!(
            (sonnet.input_usd - 2.0).abs() < EPS,
            "sonnet-5 输入价 $2/1M, 实得 {}",
            sonnet.input_usd
        );
    }

    /// 最长模式优先: `gpt-4o-mini` 必须吃 mini 档, 不能被子串 `gpt-4o` 吞并。
    #[test]
    fn longest_pattern_wins_for_overlapping_ids() {
        let mini = estimate_cost_usd("openai/gpt-4o-mini", 1_000_000, 0, 0).expect("mini 应命中");
        let full = estimate_cost_usd("openai/gpt-4o", 1_000_000, 0, 0).expect("4o 应命中");
        assert!((mini.input_usd - 0.15).abs() < EPS, "mini 输入价");
        assert!((full.input_usd - 2.50).abs() < EPS, "4o 输入价");
        assert!(mini.total_usd() < full.total_usd());
    }

    /// 成本数学: 缓存命中部分按 cache_read 折扣计价, 未命中按 input 计价,
    /// 缓存口径总价必须低于全未命中口径。
    #[test]
    fn cost_math_applies_cache_read_discount() {
        // deepseek-chat (= v4-flash 兼容名, 谷价): miss $0.15 / hit $0.003 / out $0.60 per 1M。
        let est = estimate_cost_usd("deepseek-chat", 1_000_000, 400_000, 200_000)
            .expect("deepseek-chat 应命中");
        assert!((est.input_usd - 0.6 * 0.15).abs() < EPS, "60 万未命中输入");
        assert!((est.cache_read_usd - 0.4 * 0.003).abs() < EPS, "40 万缓存读");
        assert!((est.output_usd - 0.2 * 0.60).abs() < EPS, "20 万输出");
        // 反事实: 全 miss 口径 = 1M×$0.15 + 0.2M×$0.60 = $0.27 > 含缓存口径。
        assert!(
            est.total_usd() < 0.27,
            "缓存折扣应降低总价: {}",
            est.total_usd()
        );
    }

    /// 免费 / 本地档: 已知 0 价（真信号, 不是未知中性）。
    #[test]
    fn free_and_local_tiers_are_exactly_zero() {
        for model in [
            "groq/llama-3.3-70b",
            "cerebras/llama3.1-8b",
            "ollama/qwen3",
            "llama.cpp/qwen",
            "local/gguf-model",
        ] {
            let est = estimate_cost_usd(model, 1_000_000, 500_000, 1_000_000)
                .unwrap_or_else(|| panic!("{model} 应命中免费/本地档"));
            assert_eq!(est.total_usd(), 0.0, "{model} 应为 0 价");
        }
    }

    /// 未知模型 ⇒ None（中性回退, 不臆造价格）。
    #[test]
    fn unknown_model_is_none_not_zero() {
        assert!(estimate_cost_usd("totally-unknown-model-xyz", 1000, 0, 500).is_none());
        assert!(estimate_cost_usd("mystery-engine-9", 0, 0, 0).is_none());
        assert!(estimate_cost_usd("", 0, 0, 0).is_none());
        assert!(estimate_cost_usd("   ", 0, 0, 0).is_none());
    }

    /// 脏数据守卫: 缓存读数 > 输入时 clamp 到 input, 不得双计。
    #[test]
    fn cached_read_clamped_to_input() {
        let est = estimate_cost_usd("deepseek-chat", 100_000, 999_999, 0).expect("应命中");
        assert_eq!(est.input_usd, 0.0, "全部输入都被缓存覆盖");
        assert!((est.cache_read_usd - 0.1 * 0.003).abs() < EPS);
    }
}

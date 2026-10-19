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
    /// 缓存写入 US$ / 1M tokens。
    ///
    /// 仅 Anthropic 显式缓存有独立写入价（5m TTL = 1.25× input）；
    /// OpenAI/Gemini/DeepSeek 无「写入」附加费 ⇒ 等于 input 价
    /// （写入令牌本就算普通输入令牌）。usage 不上报写入时该项不参与计算。
    cache_write_per_m: f64,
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
/// - 跨厂商交叉核对: LiteLLM `model_prices_and_context_window.json`（2026-10 拉取）
/// - 免费/本地档: groq / cerebras 免费层为 $0; 本地推理无 API 账。
///
/// 收录口径: 免费/本地 4 条 + 付费代表型号 19 条（claude 5 / gpt 5 /
/// deepseek 2 / gemini 3 / catalog 默认 4）。子档（mini/nano/lite）必须单列，
/// 防被基础档包含匹配吞并；长尾异构变体仍可能落基础档估算，新增型号须回访补表。
static PRICING_TABLE: &[PriceEntry] = &[
    // ── 免费 / 本地档 = 0.0 ──────────────────────────────────
    PriceEntry {
        patterns: &["groq"],
        input_per_m: 0.0,
        output_per_m: 0.0,
        cache_read_per_m: 0.0,
        cache_write_per_m: 0.0,
    },
    PriceEntry {
        patterns: &["cerebras"],
        input_per_m: 0.0,
        output_per_m: 0.0,
        cache_read_per_m: 0.0,
        cache_write_per_m: 0.0,
    },
    PriceEntry {
        // 本地推理（无 API 牌价账）: 注册名惯例 `ollama/...` / `llama.cpp/...` /
        // `local/...` 或裸名。
        // `lm-studio` / `mlx` 是 catalog 里的本地 provider，名字不含 "local"
        // ⇒ 必须单列，否则会落 unknown 中性档（成本项把它们当付费）。
        patterns: &[
            "ollama",
            "llama.cpp",
            "llamacpp",
            "llama-cpp",
            "lm-studio",
            "lmstudio",
            "mlx",
            "vllm",
            "sglang",
            "local",
        ],
        input_per_m: 0.0,
        output_per_m: 0.0,
        cache_read_per_m: 0.0,
        cache_write_per_m: 0.0,
    },
    PriceEntry {
        // opencode 免费档命名约定 `<vendor>[-…]-free`。census 实测前 10 名全是此形态:
        // space-bunny-free / muse-spark-…-free / nemotron-…-free /
        // deepseek-v4.1-flash-free / longcat-…-free / step-5-…-free 等。
        // 显式 0 价 = 真信号；缺此条会落 unknown 中性档 ⇒ 成本项静默消失。
        patterns: &["-free"],
        input_per_m: 0.0,
        output_per_m: 0.0,
        cache_read_per_m: 0.0,
        cache_write_per_m: 0.0,
    },
    // ── 付费档（代表型号；LiteLLM 价库 2026-10 核对）──────────
    PriceEntry {
        // Claude Sonnet 5: cache hit = 0.1× 输入价, 5m 写入 = 1.25×。
        patterns: &["claude-sonnet-5", "claude-5-sonnet"],
        input_per_m: 2.0,
        output_per_m: 10.0,
        cache_read_per_m: 0.20,
        cache_write_per_m: 2.50,
    },
    PriceEntry {
        // Claude Opus 5: cache hit = 0.1× 输入价, 5m 写入 = 1.25×。
        patterns: &["claude-opus-5", "claude-5-opus"],
        input_per_m: 5.0,
        output_per_m: 25.0,
        cache_read_per_m: 0.50,
        cache_write_per_m: 6.25,
    },
    PriceEntry {
        // 上代 Claude（census 审计点名、仍在渠道目录中）。
        patterns: &["claude-sonnet-4-6"],
        input_per_m: 3.0,
        output_per_m: 15.0,
        cache_read_per_m: 0.30,
        cache_write_per_m: 3.75,
    },
    PriceEntry {
        patterns: &["claude-opus-4-7"],
        input_per_m: 5.0,
        output_per_m: 25.0,
        cache_read_per_m: 0.50,
        cache_write_per_m: 6.25,
    },
    PriceEntry {
        patterns: &["claude-haiku-4-5"],
        input_per_m: 1.0,
        output_per_m: 5.0,
        cache_read_per_m: 0.10,
        cache_write_per_m: 1.25,
    },
    PriceEntry {
        // gpt-4o-mini 必须单列: 若省略, 会被 `gpt-4o` 包含匹配吞并（~16.7× 高估）。
        patterns: &["gpt-4o-mini"],
        input_per_m: 0.15,
        output_per_m: 0.60,
        cache_read_per_m: 0.075,
        cache_write_per_m: 0.15,
    },
    PriceEntry {
        patterns: &["gpt-4o"],
        input_per_m: 2.50,
        output_per_m: 10.0,
        cache_read_per_m: 1.25,
        cache_write_per_m: 2.50,
    },
    PriceEntry {
        // GPT-5 系：nano/mini 必须单列，否则被 `gpt-5` 吞并。
        patterns: &["gpt-5-nano"],
        input_per_m: 0.05,
        output_per_m: 0.40,
        cache_read_per_m: 0.005,
        cache_write_per_m: 0.05,
    },
    PriceEntry {
        patterns: &["gpt-5-mini"],
        input_per_m: 0.25,
        output_per_m: 2.0,
        cache_read_per_m: 0.025,
        cache_write_per_m: 0.25,
    },
    PriceEntry {
        // 基础档（含 5.1 兼容名；长尾异构变体不在本表，见模块头「估算」边界）。
        patterns: &["gpt-5"],
        input_per_m: 1.25,
        output_per_m: 10.0,
        cache_read_per_m: 0.125,
        cache_write_per_m: 1.25,
    },
    PriceEntry {
        // deepseek-chat / deepseek-reasoner = v4-flash 非思考/思考模式（官方兼容名）。
        patterns: &["deepseek-v4-flash", "deepseek-flash", "deepseek-chat", "deepseek-reasoner"],
        input_per_m: 0.15,
        output_per_m: 0.60,
        cache_read_per_m: 0.003,
        cache_write_per_m: 0.15,
    },
    PriceEntry {
        patterns: &["deepseek-v4-pro"],
        input_per_m: 0.66,
        output_per_m: 1.98,
        cache_read_per_m: 0.022,
        cache_write_per_m: 0.66,
    },
    PriceEntry {
        // Gemini 2.5 Pro ≤200K 档（>200K 为 2×, 本表不建模长上下文加价）。
        patterns: &["gemini-2.5-pro"],
        input_per_m: 1.25,
        output_per_m: 10.0,
        cache_read_per_m: 0.125,
        cache_write_per_m: 1.25,
    },
    PriceEntry {
        patterns: &["gemini-2.5-flash"],
        input_per_m: 0.30,
        output_per_m: 2.50,
        cache_read_per_m: 0.03,
        cache_write_per_m: 0.30,
    },
    PriceEntry {
        // Gemini 2.0 是 provider catalog 的默认模型。LiteLLM 无独立缓存牌价
        // ⇒ 保守按输入价计（有缓存折扣时本档会高估，不低估计）。
        patterns: &["gemini-2.0-flash"],
        input_per_m: 0.15,
        output_per_m: 0.60,
        cache_read_per_m: 0.15,
        cache_write_per_m: 0.15,
    },
    PriceEntry {
        // 以下为 provider catalog 默认模型的公开牌价（LiteLLM 2026-10 快照）；
        // 无独立缓存牌价的厂商按输入价计（保守）。
        patterns: &["qwen-max"],
        input_per_m: 1.60,
        output_per_m: 6.40,
        cache_read_per_m: 1.60,
        cache_write_per_m: 1.60,
    },
    PriceEntry {
        patterns: &["minimax-m2"],
        input_per_m: 0.30,
        output_per_m: 1.20,
        cache_read_per_m: 0.03,
        cache_write_per_m: 0.375,
    },
    PriceEntry {
        patterns: &["sonar-pro"],
        input_per_m: 3.0,
        output_per_m: 15.0,
        cache_read_per_m: 3.0,
        cache_write_per_m: 3.0,
    },
    PriceEntry {
        patterns: &["grok-4.3"],
        input_per_m: 1.25,
        output_per_m: 2.50,
        cache_read_per_m: 0.20,
        cache_write_per_m: 1.25,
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

/// 路由排序用单价（US$ / 1K tokens，输入:输出 = 1:1 混合）。
///
/// ⛔ 这不是账单口径，只用于**同层候选的相对排序**；真实成本一律走
/// [`estimate_cost_usd_with_cache_write`]（出口账/预算闸）。
///
/// `None` = 模型未收录 ⇒ 调用方用 provider 级回退或中性默认，
/// **不得把它当 0**（0 是免费/本地的明确信号）。
pub(crate) fn routing_unit_price_per_1k(model: &str) -> Option<f64> {
    // per_m 是 US$/1M；1K 混合 = 0.5K 输入 + 0.5K 输出
    // = (input_per_m + output_per_m) / 2 / 1000。
    lookup_price(model).map(|p| (p.input_per_m + p.output_per_m) / 2_000.0)
}

/// 成本估算结果（USD, 四项可分解）。
///
/// ⛔ 只描述「按公开牌价估算」, 不等于账单真值（折扣/峰谷/批量/区域加价
/// 等在出口账侧另计）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CostEstimate {
    /// 输入（缓存未命中且非写入部分）成本。
    pub input_usd: f64,
    /// 缓存读取（命中）部分成本。
    pub cache_read_usd: f64,
    /// 缓存写入部分成本。
    pub cache_write_usd: f64,
    /// 输出成本。
    pub output_usd: f64,
}

impl CostEstimate {
    /// 四项之和（USD）。
    pub fn total_usd(&self) -> f64 {
        self.input_usd + self.cache_read_usd + self.cache_write_usd + self.output_usd
    }
}

/// 估算一次 LLM 调用的公开牌价成本（USD；不区分缓存写入）。
///
/// 保留 4 参数签名兼容既有调用方；带缓存写入计费的路径请用
/// [`estimate_cost_usd_with_cache_write`]。
pub fn estimate_cost_usd(
    model: &str,
    input_tokens: u64,
    cached_read_tokens: u64,
    output_tokens: u64,
) -> Option<CostEstimate> {
    estimate_cost_usd_with_cache_write(model, input_tokens, cached_read_tokens, 0, output_tokens)
}

/// 估算一次 LLM 调用的公开牌价成本（USD，含缓存读写分解）。
///
/// `None` = 模型未收录（**未知模型中性回退** — 本函数不臆造价格;
/// 调用方自行决定回退口径, 如沿用既有成本字段）。
///
/// 计费口径: `cached_read_tokens` / `cache_write_tokens` 都视为
/// `input_tokens` 的**子集**（本仓 `Usage.prompt_tokens` 已归一为总输入，
/// Anthropic 的 input+cache_read+cache_write 由解析层求和）——
/// 命中按 cache_read 单价、写入按 cache_write 单价、其余按 input 单价计。
/// 读/写分别 clamp 到剩余输入，防同一令牌被两项重复计价。
pub fn estimate_cost_usd_with_cache_write(
    model: &str,
    input_tokens: u64,
    cached_read_tokens: u64,
    cache_write_tokens: u64,
    output_tokens: u64,
) -> Option<CostEstimate> {
    let price = lookup_price(model)?;
    const PER_MILLION: f64 = 1_000_000.0;
    let cached = cached_read_tokens.min(input_tokens);
    let written = cache_write_tokens.min(input_tokens - cached);
    let fresh = input_tokens - cached - written;
    Some(CostEstimate {
        input_usd: (fresh as f64 / PER_MILLION) * price.input_per_m,
        cache_read_usd: (cached as f64 / PER_MILLION) * price.cache_read_per_m,
        cache_write_usd: (written as f64 / PER_MILLION) * price.cache_write_per_m,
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
            "lm-studio/local-model",
            "vllm-local/local-model",
            "sglang-local/local-model",
            "mlx-community/Qwen3-8B",
            // 真实 census 模型名（opencode 免费档）：`-free` 后缀必须显式命中 0 价，
            // 否则回退 unknown 中性档（成本项消失）。2026-10-19 实测前 6 名。
            "opencode/space-bunny-free",
            "opencode/muse-spark-1.3-contributor-free",
            "opencode/nemotron-3.5-super-vl-free",
            "opencode/deepseek-v4.1-flash-free",
            "opencode/longcat-2.5-preview-free",
            "opencode/step-5-preview-free",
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

    /// 路由单价：1:1 混合、排除输出吞并、免费为 0、未知为 None。
    #[test]
    fn routing_unit_price_is_mixed_and_ordered() {
        let opus = routing_unit_price_per_1k("claude-opus-5").expect("opus 应命中");
        let deepseek = routing_unit_price_per_1k("deepseek-chat").expect("deepseek 应命中");
        // opus: (5 + 25) / 2000 = 0.015 US$/1K；deepseek: (0.15 + 0.60) / 2000。
        assert!((opus - 0.015).abs() < EPS, "opus 混合价: {opus}");
        assert!((deepseek - 0.000375).abs() < EPS, "deepseek 混合价: {deepseek}");
        assert!(deepseek < opus, "便宜档必须排在贵档前");
        assert_eq!(
            routing_unit_price_per_1k("ollama/qwen3"),
            Some(0.0),
            "本地档必须是明确的 0"
        );
        assert_eq!(routing_unit_price_per_1k("unknown-xyz"), None, "未知必须中性");
    }

    /// 脏数据守卫: 缓存读数 > 输入时 clamp 到 input, 不得双计。
    #[test]
    fn cached_read_clamped_to_input() {
        let est = estimate_cost_usd("deepseek-chat", 100_000, 999_999, 0).expect("应命中");
        assert_eq!(est.input_usd, 0.0, "全部输入都被缓存覆盖");
        assert!((est.cache_read_usd - 0.1 * 0.003).abs() < EPS);
    }

    /// 缓存写入有独立单价（Anthropic 5m = 1.25× input），
    /// 且读/写都从总输入中扣除后不得把同一令牌计两次。
    #[test]
    fn cache_write_is_priced_separately_from_fresh_input() {
        // claude-sonnet-4-6: input $3 / write $3.75 / read $0.30 / out $15 per 1M。
        let est = estimate_cost_usd_with_cache_write(
            "anthropic/claude-sonnet-4-6",
            1_000_000,
            200_000,
            100_000,
            100_000,
        )
        .expect("claude-sonnet-4-6 应命中");
        assert!((est.input_usd - 0.7 * 3.0).abs() < EPS, "70 万未命中输入");
        assert!((est.cache_read_usd - 0.2 * 0.30).abs() < EPS, "20 万缓存读");
        assert!((est.cache_write_usd - 0.1 * 3.75).abs() < EPS, "10 万缓存写");
        assert!((est.output_usd - 0.1 * 15.0).abs() < EPS, "10 万输出");
        assert_eq!(
            est.total_usd(),
            est.input_usd + est.cache_read_usd + est.cache_write_usd + est.output_usd
        );

        // 脏数据：写 + 读 > 输入 ⇒ 写 clamp 到剩余输入，input=fresh=0。
        let clamped = estimate_cost_usd_with_cache_write("claude-sonnet-4-6", 100_000, 60_000, 90_000, 0)
            .expect("应命中");
        assert_eq!(clamped.input_usd, 0.0);
        assert!((clamped.cache_write_usd - 0.04 * 3.75).abs() < EPS);
    }

    /// 本轮新增的公开牌价档必须真的命中（防「加了 pattern 但被更长前缀吞掉」）。
    #[test]
    fn added_verified_models_hit_with_expected_input_price() {
        for (model, expected_input_per_m) in [
            ("claude-haiku-4-5", 1.0),
            ("claude-opus-4-7", 5.0),
            ("gpt-5", 1.25),
            ("gpt-5-mini", 0.25),
            ("gpt-5-nano", 0.05),
            ("gemini-2.0-flash", 0.15),
            ("qwen-max", 1.60),
            ("MiniMax-M2", 0.30),
            ("sonar-pro", 3.0),
            ("grok-4.3", 1.25),
        ] {
            let est = estimate_cost_usd(model, 1_000_000, 0, 0)
                .unwrap_or_else(|| panic!("{model} 应命中价目表"));
            assert!(
                (est.input_usd - expected_input_per_m).abs() < EPS,
                "{model} 输入价应为 ${expected_input_per_m}/1M, 实得 {}",
                est.input_usd
            );
        }
    }
}

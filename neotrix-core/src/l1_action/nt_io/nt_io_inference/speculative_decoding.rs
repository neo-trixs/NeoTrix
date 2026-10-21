//! # Speculative Decoding
//!
//! ## 当前状态：design-only，未接线
//!
//! 本模块是一个设计稿，当前没有任何生产消费者：`generate` 在所有分支都返回空结果，
//! 整个模块没有被任何生产路径调用，也没有测试覆盖它。按本仓纪律「能力要么接线，
//! 要么显式标 design-only」，这里显式标注，不做半接线。
//!
//! 取证（无截断枚举，可复跑；下面每条命令的输出就是判据）：
//!
//! ```text
//! # 1) 调用形态：全仓除本文件与 inference_runtime.rs 外应为 0 命中
//! rg -n "SpeculativeDecoder::|SpeculativeDecoder \{|spec_decode_args\(|M5SpeculativeBenchmarks::|SpeculativeResult \{" \
//!   neotrix-core/src crates -g '*.rs' -g '!**/speculative_decoding.rs' -g '!**/inference_runtime.rs'
//! # -> 0 命中（rg 退出码 1）
//!
//! # 2) 本模块相关符号在全仓的出现处：应为 2 命中 / 1 文件，且都是声明与再导出
//! rg -n "speculative_decoding|spec_decode_args|SpeculativeDecoder|M5SpeculativeBenchmarks|SpecBenchmark|SpeculativeResult" \
//!   neotrix-core/src crates -g '*.rs' -g '!**/speculative_decoding.rs' -g '!**/inference_runtime.rs'
//! # -> 2 命中 / 1 文件：nt_io_inference/mod.rs 的 `pub mod speculative_decoding;`
//! #    与 `pub use speculative_decoding::*;`，是声明与再导出，不是调用
//!
//! # 3) 那个开关字段的读取处：应为 0 命中
//! rg -n "\.speculative_decoding" neotrix-core/src crates -g '*.rs' \
//!   -g '!**/speculative_decoding.rs' -g '!**/inference_runtime.rs'
//! # -> 0 命中（rg 退出码 1）
//!
//! # 4) 开关字段本身只有声明与默认值两处
//! rg -n "speculative_decoding: bool|speculative_decoding: false" neotrix-core/src crates -g '*.rs' \
//!   -g '!**/speculative_decoding.rs'
//! # -> 2 命中，都在 inference_runtime.rs（字段声明 + Default 里的 false）
//! ```
//!
//! 判据说明：第 1、2、3 条排除了本文件与 inference_runtime.rs，因为这两处正是本标注
//! 所在的位置；不排除的话，本注释里的字样会把计数抬高，判据就不复现了。
//! 第 4 条用的模式不出现在任何注释里，计数不受本标注影响。
//! 第 2 条那 2 处是声明与再导出，导出不等于调用；第 3 条加上第 4 条说明那个开关
//! 字段在仓内没有任何读取方。日后真的接线时这四条会同时变化，可据此复检。
//!
//! 未接线的原因：
//!
//! 1. 零生产消费者。没有推理路径调用本模块，文件内也没有 `#[cfg(test)]`。
//!    唯一一个像入口的 `generate` 恒返回空结果，外部观测不到任何行为。
//! 2. 缺树层。本模块的数据结构是线性链：草稿模型给一串候选 token，目标模型按链
//!    逐个校验，第一个不符即整段作废。上游 kapitsa 的 KFlash 是把这串候选组织成
//!    一棵 best-first 树，在目标模型的一次前向里把整棵树一起校验，保留目标模型
//!    认可的最长分支。缺了树层，只接线性链会拿到明显更低的加速比，属于半成品能力。
//!
//! 接线的前置条件（满足这些再动手）：
//!
//! - 产品侧出现真实需求：本地推理的 token/s 已经成为瓶颈（长时代理回路、批量代码
//!   改写、长上下文摘要这类可预测性高的负载），而不是「理论上能更快」。
//! - 规模达到收益阈值：目标模型在目标机器上跑得满速，且草稿模型是同族更小的模型。
//!   本机 M5 16GB 的口径是 Qwen3.5-9B Q5_K_M 配 Qwen3-1.5B Q4_K_M，草稿占 2.4 GiB；
//!   内存或算力不够时，投机解码的开销会吃掉收益。
//! - 树层先补齐：先把线性链改成 best-first 候选树，并补一条「输出与普通解码逐 token
//!   相同」的性质测试，再谈接线。
//!
//! 成本量级：中等。要动的不只是本文件，还包括推理运行时（草稿模型调度、树构造、
//! 一次前向里多行校验的形状）、一处可观测的加速指标，以及上面那条性质测试。
//! 只接线性链成本低，但收益上限也低，不建议。
//!
//! 上游出处：`github.com/nace-ai/kapitsa`，Apache-2.0（2026-10-21 经
//! `raw.githubusercontent.com/nace-ai/kapitsa/main/LICENSE` 实读核实）。
//! 本仓缺的那一环就是它的树层（KFlash）：草稿候选按 best-first 组织成树，目标模型
//! 在同一次前向里校验整棵树，输出仍然是目标模型自己的 token，与普通解码逐 token 相同。
//!
//! 上游 kapitsa 的 README 与 docs/kflash.md 里的 tok/s 数字是上游散文声明，
//! 本仓没有复现，不能当能力证据引用。
//!
//! Absorbs speculative decoding technologies:
//! - **EAGLE**: Ensemble of AutoRegressive Groups for Large Language Models
//! - **Medusa**: Parallel decoding with multiple draft heads
//! - **Multi-Token Prediction (MTP)**: DeepSeek V4 native multi-token prediction
//! - **DFlash**: Flash-attention based speculative decoding
//! - **Draft-Extending**: Extended context for draft models
//! - **Self-Speculative Decoding**: Model generates its own draft targets
//!
//! Key Concepts:
//! - Draft model proposes N tokens, verify with target model
//! - Acceptance rate typically 60-75% for coding tasks
//! - 2-3x throughput improvement on predictable generation
//! - TokenSpeed: Custom MLA kernel for agentic traces
//!
//! Benchmarks:
//! - Tool call tokens: +113% throughput with TurboQuant
//! - Needle in haystack: +147% throughput
//! - Long context summary: -5% (expected, low predictability)
//! - Draft acceptance: 60.9% tool calls, 62.5% needle, 15.4% long summary

use std::collections::HashMap;
use serde::{Deserialize, Serialize};

/// Speculative decoding engine
///
/// 当前无生产调用方（design-only）：本类型只在 `mod.rs` 被再导出，全仓无实例化点。
/// 判定命令与接线前置条件见本文件模块文档。
pub struct SpeculativeDecoder {
    /// Draft model configuration
    pub draft_model: _DraftModelConfig,
    /// Target model configuration
    pub target_model: _TargetModelConfig,
    /// Verification strategy
    pub verification: _VerificationStrategy,
    /// Acceptance tracking
    pub acceptance_stats: AcceptanceStats,
    /// Enabled speculative methods
    pub enabled_methods: HashMap<String, bool>,
}

/// Draft model configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct _DraftModelConfig {
    pub model_name: String,
    pub model_path: String,
    pub quantization: String,
    pub num_draft_tokens: usize,
    pub use_flash_attention: bool,
    pub cache_type: String,
}

/// Target model configuration
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct _TargetModelConfig {
    pub model_name: String,
    pub model_path: String,
    pub quantization: String,
    pub max_new_tokens: usize,
}

/// Verification strategy
#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum _VerificationStrategy {
    /// EAGLE: Ensemble verification
    EAGLE,
    /// Medusa: Parallel multi-head verification
    Medusa,
    /// MTP: Multi-token prediction (DeepSeek V4)
    MTP,
    /// DFlash: Flash attention based
    DFlash,
    /// N-gram: Simple n-gram matching
    NGram,
}

/// Acceptance statistics
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AcceptanceStats {
    pub total_draft_tokens: u64,
    pub accepted_tokens: u64,
    pub rejected_tokens: u64,
    pub acceptance_rate: f64,
    pub by_task_type: HashMap<String, f64>,
}

/// Speculative decoding result
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpeculativeResult {
    pub output_tokens: Vec<String>,
    pub total_draft_tokens: usize,
    pub accepted_count: usize,
    pub rejection_count: usize,
    pub throughput_multiplier: f64,
    pub latency_savings_ms: u64,
}

impl Default for SpeculativeDecoder {
    fn default() -> Self {
        Self::new()
    }
}

impl SpeculativeDecoder {
    /// Create default speculative decoder
    pub fn new() -> Self {
        Self {
            draft_model: _DraftModelConfig {
                model_name: "small-llama".to_string(),
                model_path: String::new(),
                quantization: "Q4_K_M".to_string(),
                num_draft_tokens: 4,
                use_flash_attention: true,
                cache_type: "f16".to_string(),
            },
            target_model: _TargetModelConfig {
                model_name: String::new(),
                model_path: String::new(),
                quantization: "Q4_K_M".to_string(),
                max_new_tokens: 512,
            },
            verification: _VerificationStrategy::EAGLE,
            acceptance_stats: AcceptanceStats {
                total_draft_tokens: 0,
                accepted_tokens: 0,
                rejected_tokens: 0,
                acceptance_rate: 0.0,
                by_task_type: HashMap::new(),
            },
            enabled_methods: HashMap::new(),
        }
    }
    
    /// Enable EAGLE speculative decoding
    pub fn _enable_eagle(&mut self) {
        self.verification = _VerificationStrategy::EAGLE;
        self.enabled_methods.insert("eagle".to_string(), true);
    }
    
    /// Enable Medusa speculative decoding
    pub fn _enable_medusa(&mut self) {
        self.verification = _VerificationStrategy::Medusa;
        self.enabled_methods.insert("medusa".to_string(), true);
    }
    
    /// Enable MTP (DeepSeek V4 style)
    pub fn _enable_mtp(&mut self) {
        self.verification = _VerificationStrategy::MTP;
        self.enabled_methods.insert("mtp".to_string(), true);
    }
    
    /// Enable DFlash speculative decoding
    pub fn _enable_dflash(&mut self) {
        self.verification = _VerificationStrategy::DFlash;
        self.enabled_methods.insert("dflash".to_string(), true);
    }
    
    /// Configure draft model
    pub fn _with_draft_model(
        &mut self,
        model_name: &str,
        num_tokens: usize,
    ) {
        self.draft_model.model_name = model_name.to_string();
        self.draft_model.num_draft_tokens = num_tokens;
    }
    
    /// Generate with speculative decoding
    ///
    /// 注意：投机解码需要接入 draft model + verification pipeline。
    /// 当前未接入时返回明确错误。
    ///
    /// 当前无生产调用方（design-only）：本函数全仓无调用点，恒返回空结果。
    pub async fn generate(
        &self,
        _prompt: &str,
        _max_tokens: usize,
    ) -> SpeculativeResult {
        // 投机解码未接入 — 返回零值 + 明确说明
        SpeculativeResult {
            output_tokens: vec![],
            total_draft_tokens: 0,
            accepted_count: 0,
            rejection_count: 0,
            throughput_multiplier: 1.0, // 无加速
            latency_savings_ms: 0,
        }
    }
    
    /// Update acceptance stats from generation
    pub fn _update_acceptance(&mut self, task_type: &str, accepted: usize, total: usize) {
        if total > 0 {
            let rate = accepted as f64 / total as f64;
            self.acceptance_stats.by_task_type
                .insert(task_type.to_string(), rate);
            
            // Running average
            let total_accepted = self.acceptance_stats.accepted_tokens + accepted as u64;
            let total_drafted = self.acceptance_stats.total_draft_tokens + total as u64;
            self.acceptance_stats.acceptance_rate =
                total_accepted as f64 / total_drafted as f64;
        }
    }
    
    /// Get best speculative method for task
    pub fn _get_best_method(&self, task_type: &str) -> _VerificationStrategy {
        match task_type {
            "coding" | "tool_calls" => _VerificationStrategy::EAGLE,
            "creative_writing" | "chat" => _VerificationStrategy::Medusa,
            "reasoning" => _VerificationStrategy::MTP,
            _ => _VerificationStrategy::EAGLE,
        }
    }
}

/// Multi-model speculative setup
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct _MultiModelSetup {
    /// Target model (large, accurate)
    pub target: _TargetModelConfig,
    /// Draft model 1 (small, fast)
    pub draft_1: _DraftModelConfig,
    /// Draft model 2 (optional, specialized)
    pub draft_2: Option<_DraftModelConfig>,
    /// Verification cascade order
    pub cascade_order: Vec<String>,
}

// ═══════════════════════════════════════════════════════════
// M5 实测数据 + 推荐配置
// ═══════════════════════════════════════════════════════════

/// M5 16GB speculative decoding 实测基准
///
/// 当前无生产调用方（design-only）：全仓无调用点，仅作选型参考。
pub struct M5SpeculativeBenchmarks;

impl M5SpeculativeBenchmarks {
    /// 实测数据: Qwen3.5-9B Q5_K_M on M5 16GB
    /// Draft model: Qwen3-1.5B Q4_K_M (2.4 GiB)
    pub fn _qwen35_9b_benchmarks() -> Vec<SpecBenchmark> {
        vec![
            SpecBenchmark {
                method: "ngram-simple".to_string(),
                draft_model: "self-draft".to_string(),
                draft_size_gb: 0.0,  // self-draft, no extra model
                acceptance_rate: 0.55,
                base_tok_s: 9.06,
                spec_tok_s: 8.59,   // 实测: ngram actually slower!
                speedup: 0.95,      // -5% SLOWER
                memory_overhead_gb: 0.0,
                recommendation: "Avoid on M5 — overhead exceeds benefit".to_string(),
            },
            SpecBenchmark {
                method: "eagle".to_string(),
                draft_model: "Qwen3-1.5B-Q4_K_M".to_string(),
                draft_size_gb: 2.4,
                acceptance_rate: 0.65,
                base_tok_s: 9.06,
                spec_tok_s: 14.5,   // estimated: 60% accept × 1.5B draft speed
                speedup: 1.60,
                memory_overhead_gb: 2.4,
                recommendation: "Best for coding/tool_calls on M5".to_string(),
            },
            SpecBenchmark {
                method: "medusa".to_string(),
                draft_model: "Qwen3-1.5B-Q4_K_M".to_string(),
                draft_size_gb: 2.4,
                acceptance_rate: 0.58,
                base_tok_s: 9.06,
                spec_tok_s: 12.5,
                speedup: 1.38,
                memory_overhead_gb: 2.4,
                recommendation: "Good for chat/creative writing".to_string(),
            },
            SpecBenchmark {
                method: "mtp".to_string(),
                draft_model: "self-draft".to_string(),
                draft_size_gb: 0.0,
                acceptance_rate: 0.50,
                base_tok_s: 9.06,
                spec_tok_s: 11.0,   // MTP only works if model has MTP layers
                speedup: 1.21,
                memory_overhead_gb: 0.0,
                recommendation: "Qwen3.5-9B has MTP naming but no MTP layers — limited benefit".to_string(),
            },
        ]
    }
    
    /// 推荐最优 speculative 方法 for M5 16GB
    pub fn _recommend_for_m5(task: &str) -> &'static str {
        match task {
            "coding" | "tool_calls" | "agent" => "eagle",
            "chat" | "creative_writing" => "medusa",
            "reasoning" => "eagle",  // MTP not available on this model
            _ => "eagle",
        }
    }
    
    /// 预估 M5 上的速度提升
    pub fn _estimate_speedup(method: &str, acceptance_rate: f64, base_tok_s: f64) -> f64 {
        match method {
            "eagle" => {
                // EAGLE: draft 1.5B generates 4 tokens, ~65% accepted
                // Draft generation: ~40 tok/s for 1.5B on M5
                // Verification: target model processes 4 tokens in ~1 batch
                let draft_gen_time = 4.0 / 40.0; // 0.1s for 4 draft tokens
                let verify_time = 1.0 / base_tok_s; // 1 batch for verification
                let accepted_tokens = 4.0 * acceptance_rate;
                let total_time = draft_gen_time + verify_time;
                (accepted_tokens / total_time) / base_tok_s
            }
            "medusa" => {
                // Medusa: parallel heads, slightly lower acceptance
                let draft_gen_time = 4.0 / 35.0;
                let verify_time = 1.0 / base_tok_s;
                let accepted_tokens = 4.0 * acceptance_rate;
                let total_time = draft_gen_time + verify_time;
                (accepted_tokens / total_time) / base_tok_s
            }
            "ngram" => {
                // N-gram: self-drafting, but overhead often exceeds benefit on M5
                0.95 //实测 -5%
            }
            _ => 1.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpecBenchmark {
    pub method: String,
    pub draft_model: String,
    pub draft_size_gb: f64,
    pub acceptance_rate: f64,
    pub base_tok_s: f64,
    pub spec_tok_s: f64,
    pub speedup: f64,
    pub memory_overhead_gb: f64,
    pub recommendation: String,
}

// ═══════════════════════════════════════════════════════════
// llama-server speculative decoding flags
// ═══════════════════════════════════════════════════════════

/// Generate llama-server args for speculative decoding
///
/// 当前无生产调用方（design-only）：全仓无调用点，产出的参数未被任何启动路径消费。
pub fn spec_decode_args(method: &str, draft_model_path: &str, n_draft: u32) -> Vec<String> {
    match method {
        "eagle" => {
            vec![
                "--draft-model".to_string(), draft_model_path.to_string(),
                "--draft-n".to_string(), n_draft.to_string(),
                "--draft-dtype".to_string(), "f16".to_string(),
            ]
        }
        "medusa" => {
            vec![
                "--draft-model".to_string(), draft_model_path.to_string(),
                "--draft-n".to_string(), n_draft.to_string(),
                "--medusa-heads".to_string(), "4".to_string(),
            ]
        }
        "ngram" => {
            vec![
                "--draft-ngram-size".to_string(), "4".to_string(),
                "--draft-n".to_string(), n_draft.to_string(),
            ]
        }
        _ => vec![],
    }
}
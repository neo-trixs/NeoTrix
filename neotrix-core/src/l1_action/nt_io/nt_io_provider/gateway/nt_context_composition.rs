//! 出口上下文组成账 —— 吸收 `bowenliang123/dsh-context` 的组成分类与锚定算法。
//!
//! 判据（2026-10-21，`docs/architecture/absorption/ABSORPTION-TRENDSHIFT-2026-10-21.md`）：
//! - 上游是 DeepSeek Harness 的 TypeScript 插件（Apache-2.0，raw 实测），**不是**压缩器，
//!   是「上下文组成/趋势/事件」的可视化账本。本模块只取其中三个**可验证**机制：
//!   1. **组成分带**（上游 `src/shared/types.ts` 的 `Category` + `system`/`tools` 两带）：
//!      消息分成 user / inject / skill / assistant / tool 五类，外加 system 与 tools 两带。
//!      我方没有 inject/skill 的独立消息类型（注入上下文混在 system 里）⇒ 只实现
//!      五带 + system/tools 共 7 类中的 5 类可算部分，并在账上标注口径。
//!   2. **比例 + 锚定**（上游 `src/client/categories.ts` 的 `officialParts` / `anchoredParts`）：
//!      启发式只给**比例**，provider 实报给**总量**，各带按比例取整后把余数落回最大类。
//!   3. **字符密度估算**（上游 `src/shared/estimate.ts`：4 字符 ≈ 1 token）：
//!      只在 provider 未报 prompt tokens 时作兜底口径，**永远标注为估算**。
//!
//! 化为已有：不新建平行能力树。本模块与 `nt_context_shrink` 同属一个能力节点
//! `nt_io_provider::context_shrink`（`provides` 增加 `context_composition` 面），
//! 消费方是既有出口账（`CallEvent` → JSONL → `nt_egress_report.py`）。
//!
//! 诚实边界（记录不撒谎）：
//! - 锚定用的 `usage.prompt_tokens` 在我方已**归一为总输入**（Anthropic 由
//!   `usage_from_parts` 求和含 cache 读写，OpenAI 原生 prompt 本就含缓存命中，
//!   见 `gateway/types.rs::CallEvent::usage` 口径），故同一 provider 内各带份额
//!   可比；跨 provider 的绝对值仍受各家 system prompt 与工具序列化差异影响。
//! - 组成账描述的是**实际发出**的请求（隐私闸与压缩之后），不是模型窗口里的全量历史。

use crate::l1_action::nt_core_llm::{LlmRequest, Role};
use crate::l1_action::nt_io::nt_io_provider::gateway::nt_context_shrink::ShrinkStats;

/// 组成带数量：system / tools / user / assistant / tool。
pub const BAND_COUNT: usize = 5;

/// 带名（顺序即 `ContextComposition` 字段顺序，也是 JSONL 里的数组下标顺序）。
pub const BANDS: [&str; BAND_COUNT] = ["system", "tools", "user", "assistant", "tool"];

/// 字符 → token 的估算密度（对齐上游 `src/shared/estimate.ts` 的 4 字符 ≈ 1 token）。
const CHARS_PER_TOKEN: u64 = 4;

/// 各带的字符数（未压缩前的请求口径）。`tools` 带是工具 schema 的描述字符。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ContextComposition {
    pub system: u64,
    pub tools: u64,
    pub user: u64,
    pub assistant: u64,
    pub tool: u64,
    pub total: u64,
}

impl ContextComposition {
    /// 按带顺序取字符数。
    pub fn as_array(&self) -> [u64; BAND_COUNT] {
        [
            self.system,
            self.tools,
            self.user,
            self.assistant,
            self.tool,
        ]
    }

    /// 各带占比（0.0–1.0）；无字符时全 0。
    pub fn shares(&self) -> [f64; BAND_COUNT] {
        if self.total == 0 {
            return [0.0; BAND_COUNT];
        }
        let mut out = [0.0f64; BAND_COUNT];
        for (i, v) in self.as_array().iter().enumerate() {
            out[i] = *v as f64 / self.total as f64;
        }
        out
    }
}

/// 组成账报告：字符账恒有，token 账只在 provider 报了 prompt tokens 时才有。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CompositionReport {
    pub chars: ContextComposition,
    /// provider 锚定后各带 token（顺序同 `BANDS`）；`None` = 未锚定。
    pub tokens: Option<[u32; BAND_COUNT]>,
    /// 锚定所用的 provider prompt tokens；`None` = 未锚定。
    pub anchor: Option<u32>,
}

impl CompositionReport {
    /// 账本来源标记：`provider_anchored`（有 provider 总量）/ `chars_only`（只有字符）。
    pub fn source(&self) -> &'static str {
        if self.tokens.is_some() {
            "provider_anchored"
        } else {
            "chars_only"
        }
    }

    /// 用字符账 + provider prompt tokens 组装报告。
    pub fn build(chars: ContextComposition, prompt_tokens: u32) -> Self {
        let tokens = anchored_tokens(&chars, prompt_tokens);
        Self {
            chars,
            tokens,
            anchor: if tokens.is_some() { Some(prompt_tokens) } else { None },
        }
    }
}

/// 一次出口调用的上下文侧账：压缩账 + 组成账。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CallContext {
    pub shrink: ShrinkStats,
    pub composition: ContextComposition,
}

impl CallContext {
    pub fn new(shrink: ShrinkStats, composition: ContextComposition) -> Self {
        Self {
            shrink,
            composition,
        }
    }
}

/// 统计一个请求的上下文组成（按消息角色分带 + 工具 schema 单独成带）。
///
/// `assistant` 带额外计入 `tool_calls` 的参数与函数名（它们也是真实 prompt 字节）。
pub fn composition_of(request: &LlmRequest) -> ContextComposition {
    let mut c = ContextComposition::default();
    for msg in &request.messages {
        let len = msg.content.chars().count() as u64;
        match msg.role {
            Role::System => c.system += len,
            Role::User => c.user += len,
            Role::Assistant => {
                c.assistant += len;
                if let Some(calls) = &msg.tool_calls {
                    for call in calls {
                        c.assistant += call.arguments.chars().count() as u64;
                        c.assistant += call.name.chars().count() as u64;
                    }
                }
            }
            Role::Tool => c.tool += len,
        }
    }
    for tool in &request.tools {
        c.tools += tool.name.chars().count() as u64;
        c.tools += tool.description.chars().count() as u64;
        if let Ok(json) = serde_json::to_string(&tool.input_schema) {
            c.tools += json.chars().count() as u64;
        }
    }
    c.total = c.system + c.tools + c.user + c.assistant + c.tool;
    c
}

/// 字符数 → token 估算（4 字符 ≈ 1 token，向上取整）。
///
/// **这是估算**，只用于 provider 未报 prompt tokens 时的兜底展示；账上以
/// `chars_only` 标注，不与 provider 实报值混用。
pub fn estimate_tokens(chars: u64) -> u32 {
    let est = chars.div_ceil(CHARS_PER_TOKEN);
    u32::try_from(est).unwrap_or(u32::MAX)
}

/// 比例锚定：启发式字符数给比例，provider 实报 prompt tokens 给总量。
///
/// 规则（对齐上游 `anchoredParts` + `officialParts` 的余数处理）：
/// 1. 每带按字符占比乘总量后四舍五入；
/// 2. 余数落回**最大**的一带（并列取靠前的一带），保证各带之和恰等于总量；
/// 3. 每带不得为负（余数落回时可能把某带压到 0 下）。
///
/// provider 未报 prompt tokens（0）或请求无字符时返回 `None`（只有字符账）。
pub fn anchored_tokens(chars: &ContextComposition, prompt_tokens: u32) -> Option<[u32; BAND_COUNT]> {
    if prompt_tokens == 0 || chars.total == 0 {
        return None;
    }
    let total = prompt_tokens as u64;
    let bands = chars.as_array();
    let mut out = [0u64; BAND_COUNT];
    let mut assigned: u64 = 0;
    let mut largest = 0usize;
    for (i, v) in bands.iter().enumerate() {
        // 四舍五入：round(v * total / total_chars)；用 u128 防溢出。
        let scaled = ((*v as u128 * total as u128 * 2 + chars.total as u128)
            / (chars.total as u128 * 2)) as u64;
        out[i] = scaled;
        assigned += scaled;
        if *v > bands[largest] {
            largest = i;
        }
    }
    // 余数（**有符号**：四舍五入可能使 assigned > total）落回最大的一带。
    // ⛔ 不可用 saturating_sub：assigned > total 时它会吞成 0 ⇒ 各带之和 > total。
    let residue = total as i64 - assigned as i64;
    if residue != 0 {
        out[largest] = (out[largest] as i64 + residue).max(0) as u64;
    }
    // 兜底：若最大带被压到 0 后总和仍不足，把差额摊到还有余量的带。
    let sum: u64 = out.iter().sum();
    if sum != total {
        let mut diff = total as i64 - sum as i64;
        for v in out.iter_mut() {
            if diff == 0 {
                break;
            }
            let add = diff.min(*v as i64);
            *v += add as u64;
            diff -= add;
        }
    }
    Some(out.map(|v| v as u32))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l1_action::nt_core_llm::{Message, Tool};

    fn request() -> LlmRequest {
        let mut req = LlmRequest::new("gpt-test", "hello");
        req.messages = vec![
            Message::system("sys-prompt"),
            Message::user("user-msg"),
            Message::new(Role::Assistant, "assistant-reply"),
            Message::new(Role::Tool, "tool-result"),
        ];
        req.tools = vec![Tool {
            name: "t".into(),
            description: "d".into(),
            input_schema: serde_json::json!({"type":"object"}),
        }];
        req
    }

    #[test]
    fn composition_splits_bands_by_role() {
        let c = composition_of(&request());
        assert_eq!(c.system, "sys-prompt".chars().count() as u64);
        assert_eq!(c.user, "user-msg".chars().count() as u64);
        assert_eq!(c.assistant, "assistant-reply".chars().count() as u64);
        assert_eq!(c.tool, "tool-result".chars().count() as u64);
        assert!(c.tools > 0, "工具 schema 必须单独成带");
        assert_eq!(
            c.total,
            c.system + c.tools + c.user + c.assistant + c.tool,
            "total 必须是各带之和"
        );
    }

    #[test]
    fn anchored_tokens_sum_to_provider_total() {
        let c = composition_of(&request());
        let t = anchored_tokens(&c, 1000).expect("有 prompt tokens 就要锚定");
        let sum: u32 = t.iter().sum();
        assert_eq!(sum, 1000, "各带之和必须等于 provider 总量");
        assert!(t.iter().all(|v| *v > 0), "每带都应分到份额");
    }

    #[test]
    fn anchored_residue_lands_on_largest_band() {
        // 100 字符里 97 是 user ⇒ user 是最大带；总量 7 时四舍五入误差必然出现。
        let c = ContextComposition {
            system: 1,
            tools: 1,
            user: 97,
            assistant: 1,
            tool: 0,
            total: 100,
        };
        let t = anchored_tokens(&c, 7).expect("锚定");
        assert_eq!(t.iter().sum::<u32>(), 7, "余数必须被吸收，总和仍等于总量");
        assert!(t[2] >= t[0], "最大带（user）不得少于其他带");
        assert!(t.iter().all(|v| *v <= 7), "不得为负或超发");
    }

    #[test]
    fn no_anchor_without_provider_tokens() {
        let c = composition_of(&request());
        assert!(anchored_tokens(&c, 0).is_none(), "provider 未报 ⇒ 不锚定");
        let empty = ContextComposition::default();
        assert!(anchored_tokens(&empty, 500).is_none(), "无字符 ⇒ 不锚定");
        let r = CompositionReport::build(c, 0);
        assert_eq!(r.source(), "chars_only");
        assert!(r.anchor.is_none());
    }

    #[test]
    fn estimate_tokens_rounds_up() {
        assert_eq!(estimate_tokens(0), 0);
        assert_eq!(estimate_tokens(1), 1);
        assert_eq!(estimate_tokens(4), 1);
        assert_eq!(estimate_tokens(5), 2);
    }

    /// 2026-10-21 回归：四舍五入可能让各带之和**超过** provider 总量
    /// （初版用 `saturating_sub` 算余数 ⇒ 负余数被吞成 0 ⇒ 和为 1001）。
    /// 判据：任意总量下各带之和必须恰等于 provider 实报值，且无负数。
    #[test]
    fn anchored_sum_always_equals_provider_total() {
        let c = composition_of(&request());
        for total in [1u32, 7, 13, 99, 100, 333, 1000, 1001, 4096, 65537] {
            let t = anchored_tokens(&c, total).expect("有 prompt tokens 就要锚定");
            let sum: u32 = t.iter().sum();
            assert_eq!(sum, total, "total={} 时各带之和必须等于 provider 总量", total);
            assert!(t.iter().all(|v| *v <= total), "total={} 时不得有带超发", total);
        }
    }
}

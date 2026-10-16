//! 契约空转预算守卫（EfficientThink I1-redirect，2026-10-15 intake）。
//!
//! `SYSTEM_PROMPT` 要求每轮先调 `set_turn_status`（纯回复也不例外），但发射端
//! 对"长文本零工具调用"无任何守卫 —— 超长纯文本轮会以 `Done` 静默结束，
//! 这正是本循环的"空转"形态（NLP 重推签名在生产模式下不存在，见 spike 结论）。
//!
//! 本模块是**纯函数**（无线程、无 I/O）：按服务端计数的 completion tokens 判分，
//! 循环侧（`nt_agent` 空调用分支）消费判分结果推收束消息。usage 缺失时放行
//! （fail-open：本地端点不带 usage 时不得误杀；现有 mock 引擎测试零行为变化）。
//!
//! 误杀对照（锁在单测里）：短无调用过、有调用过、usage 缺失/≤0 过；
//! 只拦"长文本零调用" —— 按契约它本身即违规（应调未调），不是误伤。

#![forbid(unsafe_code)]

/// 默认预算（completion tokens）。工具调用轮通常很短；无调用纯文本超此数
/// 且从未调 `set_turn_status`，按契约即病态（应调未调），值得一次收束。
pub const DEFAULT_CONTRACT_BUDGET_TOKENS: i64 = 4096;

/// 每轮最多收束次数（防 nudge↔空转乒乓烧穿 `max_steps`；耗尽后走原 break 路）。
pub const MAX_CONTRACT_NUDGES_PER_ROUND: u8 = 2;

/// 预算 env 名。
pub const CONTRACT_BUDGET_ENV: &str = "NEOBOT_CONTRACT_BUDGET_TOKENS";

/// env 解析上下钳（防手滑 0/天文数字；0 会让任何输出都触发）。
pub const MIN_CONTRACT_BUDGET_TOKENS: i64 = 256;
pub const MAX_CONTRACT_BUDGET_TOKENS: i64 = 65536;

/// 判分结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContractBudgetVerdict {
    /// 预算内 / 有调用 / 数据缺失 → 原样放行。
    WithinBudget,
    /// 超预算且零工具调用 → 推收束。
    OverBudgetNoCall,
}

/// 预算取值（非法/缺省回默认；两侧钳住）。
pub fn contract_budget_tokens_from_env() -> i64 {
    std::env::var(CONTRACT_BUDGET_ENV)
        .ok()
        .and_then(|raw| raw.trim().parse::<i64>().ok())
        .filter(|v| *v > 0)
        .map(|v| v.clamp(MIN_CONTRACT_BUDGET_TOKENS, MAX_CONTRACT_BUDGET_TOKENS))
        .unwrap_or(DEFAULT_CONTRACT_BUDGET_TOKENS)
}

/// 纯判分。`completion_tokens: None`（服务端未带 usage）或 `<= 0` 时放行。
/// `budget_tokens <= 0` 视为配置错误 → 同样放行（宁漏判不误杀；线上预算
/// 经 `contract_budget_tokens_from_env` 钳制，本分支只防手调误传）。
pub fn contract_budget_verdict(
    completion_tokens: Option<i64>,
    has_tool_calls: bool,
    budget_tokens: i64,
) -> ContractBudgetVerdict {
    if has_tool_calls || budget_tokens <= 0 {
        return ContractBudgetVerdict::WithinBudget;
    }
    match completion_tokens {
        Some(n) if n > budget_tokens => ContractBudgetVerdict::OverBudgetNoCall,
        _ => ContractBudgetVerdict::WithinBudget,
    }
}

/// 收束文案（照 H-C"提醒收尾"口吻：点名 `set_turn_status`，不编新指令）。
pub fn contract_nudge_message(completion_tokens: i64, budget_tokens: i64) -> String {
    format!(
        "提醒: 本轮已输出 {completion_tokens} tokens，超过预算 {budget_tokens}，\
         且未调用任何工具。请立即调用 set_turn_status 收束本轮 \
         (done/continue/needs_clarification/blocked/waiting 选一并写清 reason)，\
         不要再输出正文。"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn over_budget_no_call_trips() {
        assert_eq!(
            contract_budget_verdict(Some(5000), false, 4096),
            ContractBudgetVerdict::OverBudgetNoCall,
            "超预算零调用必须触发"
        );
    }

    #[test]
    fn boundary_is_strictly_greater() {
        assert_eq!(
            contract_budget_verdict(Some(4096), false, 4096),
            ContractBudgetVerdict::WithinBudget,
            "恰等于预算不触发（严格大于）"
        );
    }

    /// 误杀对照 a：短无调用轮原样放行。
    #[test]
    fn short_no_call_passes() {
        assert_eq!(
            contract_budget_verdict(Some(120), false, 4096),
            ContractBudgetVerdict::WithinBudget
        );
    }

    /// 误杀对照 b：再长、有调用就过（工具调用轮不受预算约束）。
    #[test]
    fn long_with_calls_passes() {
        assert_eq!(
            contract_budget_verdict(Some(60000), true, 4096),
            ContractBudgetVerdict::WithinBudget
        );
    }

    /// 误杀对照 c：usage 缺失/零/负 → 放行（fail-open；保现有 mock 测试零行为变化）。
    #[test]
    fn missing_or_nonpositive_usage_passes() {
        for completion in [None, Some(0), Some(-5)] {
            assert_eq!(
                contract_budget_verdict(completion, false, 4096),
                ContractBudgetVerdict::WithinBudget,
                "usage 缺失/非正不得触发：{completion:?}"
            );
        }
    }

    /// 非法预算（<=0）视为配置错误 → 放行不误杀。
    #[test]
    fn nonpositive_budget_passes() {
        assert_eq!(
            contract_budget_verdict(Some(99999), false, 0),
            ContractBudgetVerdict::WithinBudget
        );
    }

    #[test]
    fn nudge_message_names_status_tool_and_numbers() {
        let msg = contract_nudge_message(5000, 4096);
        assert!(msg.contains("set_turn_status"), "必须点名收束工具：{msg}");
        assert!(msg.contains("5000") && msg.contains("4096"), "必须带数：{msg}");
    }

    #[test]
    fn env_parse_defaults_clamps_and_bounds() {
        let prev = std::env::var(CONTRACT_BUDGET_ENV).ok();
        let restore = || match prev.clone() {
            Some(v) => std::env::set_var(CONTRACT_BUDGET_ENV, v),
            None => std::env::remove_var(CONTRACT_BUDGET_ENV),
        };
        std::env::remove_var(CONTRACT_BUDGET_ENV);
        assert_eq!(contract_budget_tokens_from_env(), 4096);
        std::env::set_var(CONTRACT_BUDGET_ENV, "8192");
        assert_eq!(contract_budget_tokens_from_env(), 8192);
        std::env::set_var(CONTRACT_BUDGET_ENV, "junk");
        assert_eq!(contract_budget_tokens_from_env(), 4096);
        std::env::set_var(CONTRACT_BUDGET_ENV, "0");
        assert_eq!(contract_budget_tokens_from_env(), 4096, "0 视为误配回默认");
        std::env::set_var(CONTRACT_BUDGET_ENV, "-5");
        assert_eq!(contract_budget_tokens_from_env(), 4096, "负数回默认");
        std::env::set_var(CONTRACT_BUDGET_ENV, "1");
        assert_eq!(contract_budget_tokens_from_env(), 256, "下钳 256");
        std::env::set_var(CONTRACT_BUDGET_ENV, "99999999");
        assert_eq!(contract_budget_tokens_from_env(), 65536);
        restore();
    }
}

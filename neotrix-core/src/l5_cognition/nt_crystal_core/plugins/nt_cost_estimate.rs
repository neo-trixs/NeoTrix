//! NT-COST-ESTIMATE — 运行费用预估（iFixAi `--dry-run` 报价熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯整数运算：调用方供给单价表（每百万 token 微美元），输入输出 token 数
//! → 分项与合计。价格表是调用方的（本模块零硬编码费率）。无 unwrap / expect / panic.

/// 单价表（单位：微美元 / 百万 token）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NtPriceTable {
    pub input_per_mtok_ud: u64,
    pub output_per_mtok_ud: u64,
}

/// 费用明细（单位：微美元，整数）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NtCostEstimate {
    pub input_ud: u64,
    pub output_ud: u64,
    pub total_ud: u64,
}

/// 预估（saturating，永不溢出回绕）。
pub fn nt_estimate_cost(prices: &NtPriceTable, input_tok: u64, output_tok: u64) -> NtCostEstimate {
    let input_ud = (input_tok as u128 * prices.input_per_mtok_ud as u128 / 1_000_000) as u64;
    let output_ud = (output_tok as u128 * prices.output_per_mtok_ud as u128 / 1_000_000) as u64;
    NtCostEstimate {
        input_ud,
        output_ud,
        total_ud: input_ud.saturating_add(output_ud),
    }
}

/// 热插拔标记：费用预估。
pub struct NtCostEstimatePlugin;

impl super::nt_plugin::CrystalPlugin for NtCostEstimatePlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_cost_estimate"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "observability"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["cost_estimate"]
    }
    fn speculation_safe(&self) -> bool {
        true
    }
    fn fan_out_safe(&self) -> bool {
        true
    }
    fn tool_quota(&self) -> u32 {
        20
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_estimate_splits_input_output() {
        let p = NtPriceTable {
            input_per_mtok_ud: 1_000_000,
            output_per_mtok_ud: 3_000_000,
        };
        let e = nt_estimate_cost(&p, 500_000, 500_000);
        assert_eq!(e.input_ud, 500_000);
        assert_eq!(e.output_ud, 1_500_000);
        assert_eq!(e.total_ud, 2_000_000);
    }

    #[test]
    fn test_zero_and_saturating() {
        let p = NtPriceTable {
            input_per_mtok_ud: 1,
            output_per_mtok_ud: 1,
        };
        let e = nt_estimate_cost(&p, 0, 0);
        assert_eq!(e.total_ud, 0);
        let big = nt_estimate_cost(
            &NtPriceTable {
                input_per_mtok_ud: u64::MAX,
                output_per_mtok_ud: u64::MAX,
            },
            u64::MAX,
            u64::MAX,
        );
        assert_eq!(big.total_ud, u64::MAX, "溢出必须钳制不回绕");
    }
}

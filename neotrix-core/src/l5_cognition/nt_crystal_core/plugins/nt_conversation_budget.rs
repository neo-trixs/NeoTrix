#![forbid(unsafe_code)]
//! 对话链预算（T2 pentagi Chain Summarization 熔炼）：字节阈值 + 摘要触发器。
//!
//! pentagi 用 ChainAST + 双档字节阈值（global/assistant）管对话膨胀；我方
//! `pruned_toolset` 只裁**工具集**，对话链膨胀是另一层，本模块补该层。
//!
//! ⛔ 本模块只做**预算判定**（要不要摘要、摘要哪段），不执行摘要本身
//!    （摘要是模型侧行为，属调度层；与 `speculate_gate` 只判准入同构）。
//! ⛔ 阈值是 pentagi 实测缺省的直接映射（`SUMMARIZER_*`），不是本仓调参结果；
//!    改阈值前先跑门 `--selftest` 确认判据仍有效。

/// 对话链预算：三段字节上限 + 保留段数（pentagi `SUMMARIZER_*` 双档映射）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ConversationBudget {
    /// 末段上限（global 51200 / assistant 76800）。
    pub last_section_bytes: usize,
    /// 单 body-pair 上限（双档皆 16384）。
    pub max_pair_bytes: usize,
    /// QA 区总上限（global 65536 / assistant 76800）。
    pub max_qa_bytes: usize,
    /// 免摘要保留的最近 QA 段数（global 1 / assistant 3）。
    pub keep_qa_sections: usize,
}

impl ConversationBudget {
    /// global 档（pentagi 缺省）：末段 50KB / pair 16KB / QA 64KB / 保 1 段。
    pub fn global() -> Self {
        Self {
            last_section_bytes: 51200,
            max_pair_bytes: 16384,
            max_qa_bytes: 65536,
            keep_qa_sections: 1,
        }
    }

    /// assistant 档（保更多近史）：末段 75KB / pair 16KB / QA 75KB / 保 3 段。
    pub fn assistant() -> Self {
        Self {
            last_section_bytes: 76800,
            max_pair_bytes: 16384,
            max_qa_bytes: 76800,
            keep_qa_sections: 3,
        }
    }
}

/// 预算压力三态（≈ `QuotaPressure` 的对话版）：调用方据此决定直发 /
/// 摘要后发 / 必须先摘要。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BudgetPressure {
    /// 三段全在限内：直发。
    Normal,
    /// 任一段超限但不足 2×：摘要后发（ Tight 载荷为超限段名）。
    Tight(&'static str),
    /// 任一段超 2× 或两段以上超限：必须先摘要再发。
    Over,
}

impl ConversationBudget {
    /// 判定压力：`last` = 末段字节，`pair` = 最大单 pair 字节，`qa` = QA 区总字节。
    pub fn pressure(&self, last: usize, pair: usize, qa: usize) -> BudgetPressure {
        let over = [
            ("last", last, self.last_section_bytes),
            ("pair", pair, self.max_pair_bytes),
            ("qa", qa, self.max_qa_bytes),
        ];
        let mut tight: Option<&'static str> = None;
        let mut over_count = 0;
        for (name, used, limit) in over {
            if used > limit {
                if used > limit * 2 {
                    return BudgetPressure::Over;
                }
                over_count += 1;
                if tight.is_none() {
                    tight = Some(name);
                }
            }
        }
        if over_count >= 2 {
            return BudgetPressure::Over;
        }
        match tight {
            Some(name) => BudgetPressure::Tight(name),
            None => BudgetPressure::Normal,
        }
    }

    /// 是否必须摘要（`Over` 即真；`Tight` 由调用方决定，缺省假）。
    pub fn should_summarize(&self, last: usize, pair: usize, qa: usize) -> bool {
        self.pressure(last, pair, qa) == BudgetPressure::Over
    }
}

#[cfg(test)]
mod conversation_budget_tests {
    use super::{BudgetPressure, ConversationBudget};

    #[test]
    fn tiers_match_pentagi_defaults() {
        let g = ConversationBudget::global();
        assert_eq!(
            (g.last_section_bytes, g.max_pair_bytes, g.max_qa_bytes, g.keep_qa_sections),
            (51200, 16384, 65536, 1)
        );
        let a = ConversationBudget::assistant();
        assert_eq!(
            (a.last_section_bytes, a.max_pair_bytes, a.max_qa_bytes, a.keep_qa_sections),
            (76800, 16384, 76800, 3)
        );
    }

    #[test]
    fn pressure_normal_when_within_limits() {
        let g = ConversationBudget::global();
        assert_eq!(g.pressure(1000, 500, 2000), BudgetPressure::Normal);
        assert!(!g.should_summarize(1000, 500, 2000));
    }

    #[test]
    fn pressure_tight_names_offending_section() {
        let g = ConversationBudget::global();
        // pair 超 16KB 但不足 32KB ⇒ Tight("pair")
        assert_eq!(g.pressure(1000, 20000, 2000), BudgetPressure::Tight("pair"));
        assert!(!g.should_summarize(1000, 20000, 2000));
    }

    #[test]
    fn pressure_over_on_double_or_two_sections() {
        let g = ConversationBudget::global();
        // 单段超 2× ⇒ Over
        assert_eq!(g.pressure(1000, 40000, 2000), BudgetPressure::Over);
        // 两段各超（不足 2×）⇒ Over
        assert_eq!(g.pressure(60000, 20000, 2000), BudgetPressure::Over);
        assert!(g.should_summarize(60000, 20000, 2000));
    }
}

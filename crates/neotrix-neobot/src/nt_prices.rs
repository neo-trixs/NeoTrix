//! `nt_prices` —— 模型价格登记表（H-E 价表部分）。
//!
//! ## ⛔ 为什么表里没有预置价格
//!
//! 厂商改价不打招呼；写死 2026-10 的数字，三个月后就是**错账本** ——
//! 错账本比没账本坏（没账本 openly 不知道，错账本自信地错）。
//! ⇒ 价格全由运营方登记（`register`），查无即 `None`（调用方按“未知”处理，
//! 不是按“免费”处理 —— 未知当免费等于开无限额）。
//!
//! ## 与预算的关系
//!
//! 本表只答“多少钱”，不管“让不让花”（那是 `nt_budget` / CostGate 的事）。
//! 接线点（待）：turn 记账处按模型查表，无价即记 `measured=false`。

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// 每 1M token 的美元价（输入/输出分开；价格时点由运营方保证新鲜）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModelPrice {
    pub per_m_in_usd: f64,
    pub per_m_out_usd: f64,
}

/// 价格登记表（进程内；运营方启动期登记）。
#[derive(Debug, Clone, Default)]
pub struct PriceRegistry {
    inner: Arc<Mutex<HashMap<String, ModelPrice>>>,
}

impl PriceRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// 登记（同名覆盖并返回旧值 —— 覆盖是改价的正常操作，静默覆盖才危险，
    /// 故返回旧值供调用方审计）。
    /// 非法价格（非正/非有限）拒绝。
    pub fn register(&self, model: &str, price: ModelPrice) -> Result<Option<ModelPrice>, String> {
        if !(price.per_m_in_usd > 0.0)
            || !(price.per_m_out_usd > 0.0)
            || !price.per_m_in_usd.is_finite()
            || !price.per_m_out_usd.is_finite()
        {
            return Err(format!("invalid price for {model:?}"));
        }
        let mut inner = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        Ok(inner.insert(model.to_owned(), price))
    }

    /// 查询（无即 `None` —— 调用方按未知处理，禁止当免费）。
    pub fn lookup(&self, model: &str) -> Option<ModelPrice> {
        self.inner
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(model)
            .copied()
    }

    /// 估算一次调用费用（token 数来自引擎上报；无价即 `None`）。
    pub fn estimate(&self, model: &str, in_tokens: u64, out_tokens: u64) -> Option<f64> {
        self.lookup(model).map(|price| {
            in_tokens as f64 / 1_000_000.0 * price.per_m_in_usd
                + out_tokens as f64 / 1_000_000.0 * price.per_m_out_usd
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn register_lookup_estimate_roundtrip() {
        let registry = PriceRegistry::new();
        assert_eq!(registry.lookup("m"), None);
        assert_eq!(registry.estimate("m", 1000, 1000), None);
        let old = registry
            .register("m", ModelPrice { per_m_in_usd: 1.0, per_m_out_usd: 3.0 })
            .expect("register");
        assert_eq!(old, None);
        assert_eq!(
            registry.estimate("m", 1_000_000, 1_000_000),
            Some(4.0)
        );
        // 改价返回旧值（审计链不断）。
        let old = registry
            .register("m", ModelPrice { per_m_in_usd: 2.0, per_m_out_usd: 3.0 })
            .expect("re-register");
        assert!(old.is_some());
    }

    #[test]
    fn invalid_prices_rejected() {
        let registry = PriceRegistry::new();
        for bad in [
            ModelPrice { per_m_in_usd: 0.0, per_m_out_usd: 1.0 },
            ModelPrice { per_m_in_usd: -1.0, per_m_out_usd: 1.0 },
            ModelPrice { per_m_in_usd: f64::NAN, per_m_out_usd: 1.0 },
            ModelPrice { per_m_in_usd: f64::INFINITY, per_m_out_usd: 1.0 },
        ] {
            assert!(registry.register("m", bad).is_err());
        }
        assert_eq!(registry.lookup("m"), None);
    }
}

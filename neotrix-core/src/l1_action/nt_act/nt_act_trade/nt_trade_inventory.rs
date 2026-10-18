//! 库存台账（Inventory）— 采购部流程 step12 跟进生产/入库的真源，也是 P1-1 智能补货建议的数据基础。
//!
//! 对标 CrossBorder-ERP-Lite / XeFlow-ERP 的库存管理：多仓库库存水位、低库存预警、补货点计算。
//!
//! 字段：current_stock（现有库存）、safety_stock（安全库存）、reorder_point（补货触发点）、
//! avg_daily_sales（日均销量，基于历史订单滚动计算）、lead_time_days（供应商交期天数）。
//!
//! 补货建议逻辑（P1-1）：
//!   - 若 current_stock <= reorder_point → 需补货
//!   - 建议采购量 = max(reorder_point + safety_stock - current_stock, EOQ)
//!   - EOQ = sqrt(2 * 年需求量 * 订购成本 / 年持有成本率)；简化版采用 (日均销量 * 交期天数 + 安全库存) - 现有库存

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::time::SystemTime;

/// 库存记录。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Inventory {
    /// 产品 ID（引用 Product.code / OrderItem.product_id）
    pub product_id: String,
    /// 产品名称
    pub product_name: String,
    /// 规格/型号（可选）
    pub spec: Option<String>,
    /// 单位（可选）
    pub unit: Option<String>,
    /// 现有库存数量
    pub current_stock: f64,
    /// 安全库存数量（缓冲，防止缺货）
    pub safety_stock: f64,
    /// 补货触发点（当 current_stock <= 此值时触发采购）
    pub reorder_point: f64,
    /// 日均销量（基于历史订单滚动计算，单位/天）
    pub avg_daily_sales: f64,
    /// 供应商交期天数
    pub lead_time_days: u32,
    /// 最后更新时间（Unix 秒）
    pub last_updated: u64,
}

/// 补货建议（P1-1 智能补货建议的输出）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReplenishmentRecommendation {
    /// 产品 ID
    pub product_id: String,
    /// 产品名称
    pub product_name: String,
    /// 规格
    pub spec: Option<String>,
    /// 现有库存
    pub current_stock: f64,
    /// 安全库存
    pub safety_stock: f64,
    /// 日均销量
    pub avg_daily_sales: f64,
    /// 交期天数
    pub lead_time_days: u32,
    /// 预计缺货日期（Unix 秒，None 表示短期无风险）
    pub stockout_date: Option<u64>,
    /// 建议采购数量
    pub recommended_qty: f64,
    /// 建议采购原因
    pub reason: String,
    /// 紧急程度（"low"/"medium"/"high"/"critical"）
    pub urgency: String,
}

/// 库存引擎（内存台账）。
pub struct InventoryEngine {
    items: Vec<Inventory>,
}

impl Default for InventoryEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl InventoryEngine {
    pub fn new() -> Self {
        Self { items: Vec::new() }
    }

    fn current_timestamp(&self) -> u64 {
        SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }

    /// 批量写入库存（按 product_id 幂等覆盖）。
    pub fn upsert_inventory(&mut self, items: &[Inventory]) {
        for item in items {
            if let Some(existing) = self.items.iter_mut().find(|i| i.product_id == item.product_id) {
                *existing = item.clone();
            } else {
                self.items.push(item.clone());
            }
        }
    }

    /// 取单。
    pub fn get_inventory(&self, product_id: &str) -> Option<&Inventory> {
        self.items.iter().find(|i| i.product_id == product_id)
    }

    /// 列表（可按低库存过滤）。
    pub fn list_inventory(&self, low_stock_only: bool) -> Vec<&Inventory> {
        if low_stock_only {
            self.items
                .iter()
                .filter(|i| i.current_stock <= i.reorder_point)
                .collect()
        } else {
            self.items.iter().collect()
        }
    }

    /// 计算智能补货建议（P1-1 核心）。
    pub fn calculate_replenishment(&self, now_ts: u64) -> Vec<ReplenishmentRecommendation> {
        let mut recommendations = Vec::new();

        for inv in &self.items {
            // 预计缺货日期：当前库存 / 日均销量
            let stockout_date = if inv.avg_daily_sales > 0.0 {
                let days_until_stockout = inv.current_stock / inv.avg_daily_sales;
                Some(now_ts + (days_until_stockout as u64) * 86_400)
            } else {
                None
            };

            // 是否需要补货：现有库存 <= 补货触发点
            let needs_reorder = inv.current_stock <= inv.reorder_point;

            if !needs_reorder {
                continue;
            }

            // 建议采购量 = (日均销量 * 交期天数 + 安全库存) - 现有库存，底限 0
            let coverage_qty = inv.avg_daily_sales * inv.lead_time_days as f64;
            let target_stock = coverage_qty + inv.safety_stock;
            let recommended_qty = (target_stock - inv.current_stock).max(0.0);

            // 紧急程度判定
            let urgency = if inv.current_stock <= 0.0 {
                "critical"
            } else if inv.current_stock <= inv.safety_stock {
                "high"
            } else if inv.current_stock <= inv.reorder_point {
                "medium"
            } else {
                "low"
            };

            let reason = if inv.current_stock <= 0.0 {
                "库存已耗尽，立即补货".to_string()
            } else if inv.current_stock <= inv.safety_stock {
                format!(
                    "库存 {} 已低于安全库存 {}，预计 {} 天缺货",
                    inv.current_stock, inv.safety_stock, inv.lead_time_days
                )
            } else {
                format!(
                    "库存 {} 已达补货触发点 {}，建议补充至目标库存 {}",
                    inv.current_stock, inv.reorder_point, target_stock
                )
            };

            recommendations.push(ReplenishmentRecommendation {
                product_id: inv.product_id.clone(),
                product_name: inv.product_name.clone(),
                spec: inv.spec.clone(),
                current_stock: inv.current_stock,
                safety_stock: inv.safety_stock,
                avg_daily_sales: inv.avg_daily_sales,
                lead_time_days: inv.lead_time_days,
                stockout_date,
                recommended_qty,
                reason,
                urgency: urgency.to_string(),
            });
        }

        // 按紧急程度排序：critical > high > medium > low
        recommendations.sort_by(|a, b| {
            let urgency_order = |u: &str| match u {
                "critical" => 0,
                "high" => 1,
                "medium" => 2,
                _ => 3,
            };
            urgency_order(a.urgency.as_str()).cmp(&urgency_order(b.urgency.as_str()))
        });

        recommendations
    }
}

// ============================================================
// 补货→自动采购计划（库存→PR 闭环，纯函数便于单测）
// ============================================================

/// 紧急程度排序权重（critical=0 … low=3；未知视同 low）。
pub fn urgency_rank(urgency: &str) -> u8 {
    match urgency {
        "critical" => 0,
        "high" => 1,
        "medium" => 2,
        _ => 3,
    }
}

/// 被跳过的补货建议（product_id + 原因），供 API 诚实报出。
pub type AutoPrSkip = (String, String);

/// 自动 PR 规划（纯函数）：按紧急度排序 → 过滤低于阈值/已有未结 PR/超出 top_n。
///
/// - `open_product_ids`：已在未结 PR（Submitted/Confirmed）中的产品 ⇒ 去重跳过；
/// - `min_urgency`：最低处理紧急度（low/medium/high/critical；空或未知视同 low）；
/// - `top_n`：最多采纳条数（None = 不限），超出的记 `over_top_n`。
///
/// 返回 `(采纳列表, 跳过列表)`；采纳序为紧急度优先、其次建议量降序、末按 product_id 定序。
pub fn plan_auto_prs(
    recommendations: &[ReplenishmentRecommendation],
    open_product_ids: &std::collections::HashSet<String>,
    min_urgency: &str,
    top_n: Option<usize>,
) -> (Vec<ReplenishmentRecommendation>, Vec<AutoPrSkip>) {
    let threshold = urgency_rank(min_urgency);
    let mut ordered: Vec<&ReplenishmentRecommendation> = recommendations.iter().collect();
    ordered.sort_by(|a, b| {
        urgency_rank(&a.urgency)
            .cmp(&urgency_rank(&b.urgency))
            .then(
                b.recommended_qty
                    .partial_cmp(&a.recommended_qty)
                    .unwrap_or(std::cmp::Ordering::Equal),
            )
            .then(a.product_id.cmp(&b.product_id))
    });

    let mut accepted: Vec<ReplenishmentRecommendation> = Vec::new();
    let mut skipped: Vec<AutoPrSkip> = Vec::new();
    for rec in ordered {
        if urgency_rank(&rec.urgency) > threshold {
            skipped.push((rec.product_id.clone(), "below_min_urgency".to_string()));
            continue;
        }
        if rec.recommended_qty <= 0.0 {
            skipped.push((rec.product_id.clone(), "no_shortage_quantity".to_string()));
            continue;
        }
        if open_product_ids.contains(&rec.product_id) {
            skipped.push((rec.product_id.clone(), "open_pr_exists".to_string()));
            continue;
        }
        if let Some(n) = top_n {
            if accepted.len() >= n {
                skipped.push((rec.product_id.clone(), "over_top_n".to_string()));
                continue;
            }
        }
        accepted.push(rec.clone());
    }
    (accepted, skipped)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inv(product_id: &str, current_stock: f64, safety_stock: f64, reorder_point: f64, avg_daily_sales: f64, lead_time_days: u32) -> Inventory {
        Inventory {
            product_id: product_id.into(),
            product_name: format!("Product {}", product_id),
            spec: None,
            unit: Some("台".into()),
            current_stock,
            safety_stock,
            reorder_point,
            avg_daily_sales,
            lead_time_days,
            last_updated: 0,
        }
    }

    #[test]
    fn critical_stock_recommendation() {
        let mut engine = InventoryEngine::new();
        engine.upsert_inventory(&[inv("P-001", 0.0, 10.0, 20.0, 5.0, 5)]);
        let now = 1_760_000_000u64;
        let recs = engine.calculate_replenishment(now);
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].urgency, "critical");
        assert_eq!(recs[0].recommended_qty, 5.0 * 5.0 + 10.0 - 0.0); // 35.0
        assert!(recs[0].reason.contains("已耗尽"));
    }

    #[test]
    fn high_stock_recommendation() {
        let mut engine = InventoryEngine::new();
        engine.upsert_inventory(&[inv("P-002", 5.0, 10.0, 20.0, 5.0, 5)]);
        let now = 1_760_000_000u64;
        let recs = engine.calculate_replenishment(now);
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].urgency, "high");
    }

    #[test]
    fn medium_stock_recommendation() {
        let mut engine = InventoryEngine::new();
        engine.upsert_inventory(&[inv("P-003", 15.0, 10.0, 20.0, 5.0, 5)]);
        let now = 1_760_000_000u64;
        let recs = engine.calculate_replenishment(now);
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].urgency, "medium");
    }

    #[test]
    fn no_recommendation_when_above_reorder_point() {
        let mut engine = InventoryEngine::new();
        engine.upsert_inventory(&[inv("P-004", 50.0, 10.0, 20.0, 5.0, 5)]);
        let now = 1_760_000_000u64;
        let recs = engine.calculate_replenishment(now);
        assert_eq!(recs.len(), 0);
    }

    #[test]
    fn upsert_and_list() {
        let mut engine = InventoryEngine::new();
        engine.upsert_inventory(&[inv("P-001", 5.0, 10.0, 20.0, 5.0, 5)]);
        assert_eq!(engine.list_inventory(false).len(), 1);
        assert_eq!(engine.list_inventory(true).len(), 1); // 5 <= 20，低库存
        assert!(engine.get_inventory("P-001").is_some());
        assert!(engine.get_inventory("P-999").is_none());
    }

    /// 自动 PR 规划：紧急度优先排序 + top_n 截断（超出记 over_top_n）。
    #[test]
    fn plan_auto_prs_orders_and_caps() {
        let mut engine = InventoryEngine::new();
        engine.upsert_inventory(&[
            inv("P-MED", 15.0, 10.0, 20.0, 5.0, 5),  // medium
            inv("P-HIGH", 8.0, 10.0, 20.0, 5.0, 5),  // high（≤ 安全库存）
            inv("P-CRIT", 0.0, 10.0, 20.0, 5.0, 5),  // critical（耗尽）
        ]);
        let recs = engine.calculate_replenishment(1_760_000_000);
        assert_eq!(recs.len(), 3);
        let open = std::collections::HashSet::new();
        let (accepted, skipped) = plan_auto_prs(&recs, &open, "low", Some(1));
        assert_eq!(accepted.len(), 1);
        assert_eq!(accepted[0].product_id, "P-CRIT");
        assert_eq!(
            skipped,
            vec![
                ("P-HIGH".to_string(), "over_top_n".to_string()),
                ("P-MED".to_string(), "over_top_n".to_string()),
            ]
        );
    }

    /// 自动 PR 规划：已有未结 PR 去重 + 低于阈值过滤（两者都不生成）。
    #[test]
    fn plan_auto_prs_skips_open_pr_and_below_threshold() {
        let mut engine = InventoryEngine::new();
        engine.upsert_inventory(&[
            inv("P-CRIT", 0.0, 10.0, 20.0, 5.0, 5),
            inv("P-LOW", 19.0, 10.0, 20.0, 5.0, 5), // 19 <= 20 触发补货；19 > 安全库存 10 ⇒ medium
        ]);
        let recs = engine.calculate_replenishment(1_760_000_000);
        let mut open = std::collections::HashSet::new();
        open.insert("P-CRIT".to_string());
        let (accepted, skipped) = plan_auto_prs(&recs, &open, "high", None);
        assert!(accepted.is_empty(), "critical 已有未结 PR、low/medium 未达阈值");
        assert!(skipped.contains(&("P-CRIT".to_string(), "open_pr_exists".to_string())));
        assert!(skipped.contains(&("P-LOW".to_string(), "below_min_urgency".to_string())));
    }

    /// 自动 PR 规划：建议量为 0（无缺口）不生成。
    #[test]
    fn plan_auto_prs_skips_zero_shortage() {
        let mut engine = InventoryEngine::new();
        // reorder_point 触发但目标库存 ≤ 现有（无销量无交期 ⇒ 目标 = 安全库存 0）
        engine.upsert_inventory(&[inv("P-ZERO", 0.0, 0.0, 10.0, 0.0, 0)]);
        let recs = engine.calculate_replenishment(1_760_000_000);
        assert_eq!(recs.len(), 1);
        assert_eq!(recs[0].recommended_qty, 0.0);
        let open = std::collections::HashSet::new();
        let (accepted, skipped) = plan_auto_prs(&recs, &open, "low", None);
        assert!(accepted.is_empty());
        assert_eq!(
            skipped,
            vec![("P-ZERO".to_string(), "no_shortage_quantity".to_string())]
        );
    }
}

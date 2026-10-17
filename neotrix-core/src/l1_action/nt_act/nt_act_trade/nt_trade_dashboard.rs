//! Trade Dashboard — 外贸数据看板/分析报表模块
//!
//! 对标 TMS 平台的数据分析能力：
//! - 销售漏斗统计
//! - 订单/收入统计 (日/周/月/年)
//! - 客户分析 (地区/等级/来源分布)
//! - 产品分析 (热销/利润率)
//! - 物流时效分析
//! - 团队业绩排行

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::collections::HashMap;

use super::nt_trade_pipeline::DealStage;
use super::nt_trade_purchase::{ApprovalTier, PurchaseRequest, PurchaseRequestStatus};
use super::nt_trade_store::{CustomerListFilter, TradeStore};
use super::production_logistics::{ShipmentEventType, ShipmentRecord};

/// 天秒数（MTD/活跃窗口口径）。
const DAY_SECS: u64 = 86_400;
/// 月窗口 30 天（MTD 近似；无财务月结数据源，注释见 `calculate_kpi`）。
const MONTH_SECS: u64 = 30 * DAY_SECS;
/// 活跃窗口 90 天（有单或 90 天内联系过即活跃）。
const ACTIVE_SECS: u64 = 90 * DAY_SECS;

/// 枚举转展示名（序列化字符串；失败记 Unknown，不编造）。
fn json_name<T: Serialize>(v: &T) -> String {
    serde_json::to_value(v)
        .ok()
        .and_then(|j| j.as_str().map(|s| s.to_owned()))
        .unwrap_or_else(|| "Unknown".to_string())
}

// ============================================================
// 1. 销售漏斗
// ============================================================

/// 漏斗阶段统计
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FunnelStage {
    pub stage: String,
    pub count: u32,
    pub amount: f64,
    pub conversion_rate: f64, // 到下一阶段的转化率
}

/// 销售漏斗
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SalesFunnel {
    pub stages: Vec<FunnelStage>,
    pub total_inquiries: u32,
    pub total_converted: u32,
    pub overall_conversion_rate: f64,
}

// ============================================================
// 2. 收入统计
// ============================================================

/// 时间粒度
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum TimeGranularity {
    Daily,
    Weekly,
    Monthly,
    Quarterly,
    Yearly,
}

/// 收入数据点
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RevenueDataPoint {
    pub period: String,
    pub revenue_usd: f64,
    pub order_count: u32,
    pub avg_order_value: f64,
}

/// 收入趋势
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RevenueTrend {
    pub granularity: TimeGranularity,
    pub data_points: Vec<RevenueDataPoint>,
    pub total_revenue: f64,
    pub total_orders: u32,
    pub growth_rate: f64, // 环比增长率
}

// ============================================================
// 3. 客户分析
// ============================================================

/// 地区分布
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegionDistribution {
    pub region: String,
    pub customer_count: u32,
    pub revenue_usd: f64,
    pub percentage: f64,
}

/// 客户分析
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomerAnalytics {
    pub total_customers: u64,
    pub active_customers: u64,
    pub new_customers_this_month: u32,
    pub churned_customers: u32,
    pub avg_lifetime_value: f64,
    pub region_distribution: Vec<RegionDistribution>,
    pub grade_distribution: HashMap<String, u32>,
    pub source_distribution: HashMap<String, u32>,
}

// ============================================================
// 4. 产品分析
// ============================================================

/// 产品销售排行
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductRanking {
    pub product_id: String,
    pub product_name: String,
    pub total_sold: u64,
    pub revenue_usd: f64,
    pub avg_margin: f64,
    pub rank: u32,
}

/// 产品分析
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductAnalytics {
    pub total_products: u32,
    pub active_products: u32,
    pub top_products: Vec<ProductRanking>,
    pub avg_margin: f64,
}

// ============================================================
// 5. 物流分析
// ============================================================

/// 物流时效
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogisticsMetrics {
    pub avg_lead_time_days: f64,
    pub on_time_delivery_rate: f64,
    pub avg_customs_clearance_days: f64,
    pub total_shipments: u32,
    pub delayed_shipments: u32,
}

// ============================================================
// 6. 综合看板
// ============================================================

/// 外贸综合数据看板
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeDashboard {
    pub generated_at: u64,
    pub sales_funnel: SalesFunnel,
    pub revenue_trend: RevenueTrend,
    pub customer_analytics: CustomerAnalytics,
    pub product_analytics: ProductAnalytics,
    pub logistics_metrics: LogisticsMetrics,
    /// 关键指标摘要
    pub kpi_summary: KpiSummary,
    /// 采购申请单指标（采购部流程 step9 待办视角）
    pub procurement: PurchaseRequestMetrics,
}

/// KPI 摘要
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KpiSummary {
    pub mtd_revenue_usd: f64,
    pub mtd_orders: u32,
    pub mtd_new_customers: u32,
    pub pipeline_value_usd: f64,
    pub overdue_tasks: u32,
    pub pending_quotes: u32,
    pub pending_shipments: u32,
}

/// 采购申请单指标（采购部流程 step8→step9 视角；计数型 KPI 空库即 0，是事实非伪数）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PurchaseRequestMetrics {
    /// step9 待决策单数（status=Submitted）
    pub pending_decisions: u32,
    /// 待决策中需总经理级审批者（≥6W 或新供应商）
    pub pending_gm_approval: u32,
    /// 已确认（通知跟单制作合同）
    pub confirmed: u32,
    /// 已退回
    pub rejected: u32,
    /// 已制作合同（下游回填）
    pub contracted: u32,
}

// ============================================================
// 7. 看板引擎
// ============================================================

/// 数据看板引擎
pub struct TradeDashboardEngine {
    /// 订单数据 (简化: 实际应从 KB/DB 查询)
    orders: Vec<DashboardOrder>,
    /// 客户数据
    customers: Vec<DashboardCustomer>,
    /// 货运数据（SIM-71：事件溯源真源，物流指标不再恒零）。
    shipments: Vec<ShipmentRecord>,
    /// 采购申请单（采购部流程；step9 待办指标真源）。
    purchase_requests: Vec<PurchaseRequest>,
}

#[derive(Debug, Clone)]
pub struct DashboardOrder {
    order_id: String,
    customer_id: String,
    amount_usd: f64,
    status: String,
    /// 商机阶段（`DealStage` JSON 名，如 `"Won"`；漏斗/KPI 按此分组）。
    stage: String,
    created_at: u64,
}

#[derive(Debug, Clone)]
pub struct DashboardCustomer {
    customer_id: String,
    country: String,
    grade: String,
    source: String,
    total_revenue: f64,
    created_at: u64,
    order_count: u32,
    last_contact_at: Option<u64>,
    status: String,
}

impl Default for TradeDashboardEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl TradeDashboardEngine {
    pub fn new() -> Self {
        Self {
            orders: Vec::new(),
            customers: Vec::new(),
            shipments: Vec::new(),
            purchase_requests: Vec::new(),
        }
    }

    /// 加载订单数据
    pub fn load_orders(&mut self, orders: Vec<DashboardOrder>) {
        self.orders = orders;
    }

    /// 加载客户数据
    pub fn load_customers(&mut self, customers: Vec<DashboardCustomer>) {
        self.customers = customers;
    }

    /// 从 `TradeStore` 载入真数据（看板 store 反射，SIM-69）。
    /// 客户全量（分页上限 100，超限看板只反映前 100——诚实截断见测试）；
    /// 商机全量，`Won` 记 Completed（`actual_amount` 缺失回落 expected）。
    pub fn load_from_store(&mut self, store: &mut TradeStore) -> Result<(), String> {
        let profiles = store.query_customers(&CustomerListFilter {
            limit: 100,
            ..Default::default()
        })?;
        self.customers = profiles
            .into_iter()
            .map(|p| DashboardCustomer {
                customer_id: p.id,
                country: p.company.country,
                grade: json_name(&p.grade),
                source: json_name(&p.source),
                total_revenue: p.total_revenue,
                created_at: p.created_at,
                order_count: p.order_count,
                last_contact_at: p.last_contact_at,
                status: json_name(&p.status),
            })
            .collect();
        let deals = store.list_deals(None)?;
        self.orders = deals
            .into_iter()
            .map(|d| {
                let status = match d.stage {
                    DealStage::Won => "Completed",
                    DealStage::Lost => "Lost",
                    _ => "Open",
                }
                .to_string();
                DashboardOrder {
                    order_id: d.id,
                    customer_id: d.customer_id,
                    amount_usd: d.actual_amount.unwrap_or(d.expected_amount),
                    status,
                    stage: json_name(&d.stage),
                    created_at: d.created_at,
                }
            })
            .collect();
        self.shipments = store.list_shipments(None)?;
        self.purchase_requests = store.list_purchase_requests(None)?;
        Ok(())
    }

    /// 生成看板
    pub fn generate_dashboard(&self) -> TradeDashboard {
        let now = self.current_timestamp();
        let sales_funnel = self.calculate_funnel();
        let revenue_trend = self.calculate_revenue_trend();
        let customer_analytics = self.calculate_customer_analytics();
        let product_analytics = self.calculate_product_analytics();
        let logistics_metrics = self.calculate_logistics_metrics();
        let kpi_summary = self.calculate_kpi();
        let procurement = self.calculate_purchase_request_metrics();
        TradeDashboard {
            generated_at: now,
            sales_funnel,
            revenue_trend,
            customer_analytics,
            product_analytics,
            logistics_metrics,
            kpi_summary,
            procurement,
        }
    }

    /// 采购申请单指标：step9 待办 + 总经理级分流（≥6W 或新供应商）。
    fn calculate_purchase_request_metrics(&self) -> PurchaseRequestMetrics {
        let mut metrics = PurchaseRequestMetrics {
            pending_decisions: 0,
            pending_gm_approval: 0,
            confirmed: 0,
            rejected: 0,
            contracted: 0,
        };
        for pr in &self.purchase_requests {
            match pr.status {
                PurchaseRequestStatus::Submitted => {
                    metrics.pending_decisions += 1;
                    if pr.required_tier() == ApprovalTier::GeneralManager {
                        metrics.pending_gm_approval += 1;
                    }
                }
                PurchaseRequestStatus::Confirmed => metrics.confirmed += 1,
                PurchaseRequestStatus::Rejected => metrics.rejected += 1,
                PurchaseRequestStatus::Contracted => metrics.contracted += 1,
            }
        }
        metrics
    }

    /// 漏斗按商机真实阶段分组计数（无 `×3`/`×2` 伪数；转化率 = 次段/本段）。
    fn calculate_funnel(&self) -> SalesFunnel {
        let count = |stages: &[&str]| {
            self.orders
                .iter()
                .filter(|o| stages.contains(&o.stage.as_str()))
                .count() as u32
        };
        let sum = |stages: &[&str]| {
            self.orders
                .iter()
                .filter(|o| stages.contains(&o.stage.as_str()))
                .map(|o| o.amount_usd)
                .sum::<f64>()
        };
        let inquiry = count(&["NewLead", "Contacted"]);
        let quoted = count(&["RequirementConfirmed", "Quoted", "Negotiating"]);
        let contracting = count(&["Contracting"]);
        let won = count(&["Won"]);
        let lost = count(&["Lost"]);
        let conv = |from: u32, to: u32| {
            if from > 0 {
                to as f64 / from as f64
            } else {
                0.0
            }
        };
        SalesFunnel {
            stages: vec![
                FunnelStage {
                    stage: "询盘".into(),
                    count: inquiry,
                    amount: sum(&["NewLead", "Contacted"]),
                    conversion_rate: conv(inquiry, quoted),
                },
                FunnelStage {
                    stage: "报价".into(),
                    count: quoted,
                    amount: sum(&["RequirementConfirmed", "Quoted", "Negotiating"]),
                    conversion_rate: conv(quoted, contracting),
                },
                FunnelStage {
                    stage: "合同".into(),
                    count: contracting,
                    amount: sum(&["Contracting"]),
                    conversion_rate: conv(contracting, won),
                },
                FunnelStage {
                    stage: "成交".into(),
                    count: won,
                    amount: sum(&["Won"]),
                    conversion_rate: 1.0,
                },
                FunnelStage {
                    stage: "流失".into(),
                    count: lost,
                    amount: 0.0,
                    conversion_rate: 0.0,
                },
            ],
            total_inquiries: inquiry,
            total_converted: won,
            overall_conversion_rate: conv(inquiry, won),
        }
    }

    fn calculate_revenue_trend(&self) -> RevenueTrend {
        let total: f64 = self.orders.iter().map(|o| o.amount_usd).sum();
        let count = self.orders.len() as u32;
        let avg = if count > 0 { total / count as f64 } else { 0.0 };
        RevenueTrend {
            granularity: TimeGranularity::Monthly,
            data_points: vec![RevenueDataPoint {
                period: "current".into(),
                revenue_usd: total,
                order_count: count,
                avg_order_value: avg,
            }],
            total_revenue: total,
            total_orders: count,
            growth_rate: 0.0,
        }
    }

    fn calculate_customer_analytics(&self) -> CustomerAnalytics {        let mut region_map: HashMap<String, (u32, f64)> = HashMap::new();
        let mut grade_map: HashMap<String, u32> = HashMap::new();
        let mut source_map: HashMap<String, u32> = HashMap::new();
        for c in &self.customers {
            let entry = region_map.entry(c.country.clone()).or_insert((0, 0.0));
            entry.0 += 1;
            entry.1 += c.total_revenue;
            *grade_map.entry(c.grade.clone()).or_insert(0) += 1;
            *source_map.entry(c.source.clone()).or_insert(0) += 1;
        }
        let total = self.customers.len() as f64;
        let now = self.current_timestamp();
        // 活跃 = 有单，或 90 天内联系过；流失 = 状态 Lost；本月新增按 created_at。
        let active = self
            .customers
            .iter()
            .filter(|c| {
                c.order_count > 0
                    || c.last_contact_at
                        .map(|t| now.saturating_sub(t) <= ACTIVE_SECS)
                        .unwrap_or(false)
            })
            .count() as u64;
        let new_month = self
            .customers
            .iter()
            .filter(|c| now.saturating_sub(c.created_at) <= MONTH_SECS)
            .count() as u32;
        let churned = self
            .customers
            .iter()
            .filter(|c| c.status == "Lost")
            .count() as u32;
        let regions: Vec<RegionDistribution> = region_map
            .into_iter()
            .map(|(region, (count, revenue))| RegionDistribution {
                region,
                customer_count: count,
                revenue_usd: revenue,
                percentage: if total > 0.0 { count as f64 / total * 100.0 } else { 0.0 },
            })
            .collect();
        CustomerAnalytics {
            total_customers: self.customers.len() as u64,
            active_customers: active,
            new_customers_this_month: new_month,
            churned_customers: churned,
            avg_lifetime_value: if total > 0.0 {
                self.customers.iter().map(|c| c.total_revenue).sum::<f64>() / total
            } else {
                0.0
            },
            region_distribution: regions,
            grade_distribution: grade_map,
            source_distribution: source_map,
        }
    }

    /// 产品分析（SIM-73）：从商机真实数据聚合——按客户（product 代理）汇总，
    /// 无商机即全零（诚实空态）。
    fn calculate_product_analytics(&self) -> ProductAnalytics {
        // 按客户聚合：每个客户视为一个“产品线”
        let mut product_map: std::collections::HashMap<String, (u64, f64)> =
            std::collections::HashMap::new();
        for order in &self.orders {
            if order.stage == "Won" {
                let entry = product_map.entry(order.customer_id.clone()).or_insert((0, 0.0));
                entry.0 += 1;
                entry.1 += order.amount_usd;
            }
        }
        let mut rankings: Vec<ProductRanking> = product_map
            .into_iter()
            .enumerate()
            .map(|(rank, (customer_id, (total_sold, revenue_usd)))| ProductRanking {
                product_id: customer_id.clone(),
                product_name: format!("客户 {}", customer_id),
                total_sold,
                revenue_usd,
                avg_margin: 0.0, // 成本数据未建模，保持 0（诚实空态）
                rank: (rank + 1) as u32,
            })
            .collect();
        rankings.sort_by(|a, b| b.revenue_usd.partial_cmp(&a.revenue_usd).unwrap_or(std::cmp::Ordering::Equal));
        for (i, r) in rankings.iter_mut().enumerate() {
            r.rank = (i + 1) as u32;
        }
        let total_products = rankings.len() as u32;
        let active_products = rankings.iter().filter(|r| r.total_sold > 0).count() as u32;
        ProductAnalytics {
            total_products,
            active_products,
            top_products: rankings,
            avg_margin: 0.0,
        }
    }

    /// 物流指标（SIM-71 事件溯源真算）：总量/延误/准时率/平均时效来自货运事件；
    /// 无事件即全零（诚实空态）；清关耗时只计“有到港且有放行”的单。
    fn calculate_logistics_metrics(&self) -> LogisticsMetrics {
        let now = self.current_timestamp();
        let total = self.shipments.len() as u32;
        let is_open = |s: &ShipmentRecord| {
            !matches!(
                s.status,
                super::production_logistics::ShipmentStatus::Delivered
                    | super::production_logistics::ShipmentStatus::Cancelled
            )
        };
        let delayed = self
            .shipments
            .iter()
            .filter(|s| s.eta > 0 && now > s.eta && is_open(s))
            .count() as u32;
        let delivered: Vec<&ShipmentRecord> = self
            .shipments
            .iter()
            .filter(|s| {
                s.status == super::production_logistics::ShipmentStatus::Delivered
            })
            .collect();
        let lead_days: Vec<f64> = delivered
            .iter()
            .filter_map(|s| {
                s.events
                    .iter()
                    .filter(|e| e.event_type == ShipmentEventType::Delivered)
                    .map(|e| e.timestamp)
                    .max()
                    .map(|t| t.saturating_sub(s.created_at) as f64 / DAY_SECS as f64)
            })
            .collect();
        let with_eta: Vec<&&ShipmentRecord> =
            delivered.iter().filter(|s| s.eta > 0).collect();
        let on_time = with_eta
            .iter()
            .filter(|s| {
                s.events
                    .iter()
                    .filter(|e| e.event_type == ShipmentEventType::Delivered)
                    .map(|e| e.timestamp)
                    .max()
                    .map(|t| t <= s.eta)
                    .unwrap_or(false)
            })
            .count() as u32;
        // 清关：同单内“放行 − 其前最近到港”，缺任一端即跳过该单。
        let mut clearance_days = Vec::new();
        for s in &self.shipments {
            let mut arrived: Option<u64> = None;
            for e in &s.events {
                match e.event_type {
                    ShipmentEventType::Arrived => arrived = Some(e.timestamp),
                    ShipmentEventType::Cleared => {
                        if let Some(a) = arrived {
                            clearance_days.push(e.timestamp.saturating_sub(a) as f64 / DAY_SECS as f64);
                        }
                        arrived = None;
                    }
                    _ => {}
                }
            }
        }
        let avg = |v: &[f64]| {
            if v.is_empty() {
                0.0
            } else {
                v.iter().sum::<f64>() / v.len() as f64
            }
        };
        LogisticsMetrics {
            avg_lead_time_days: avg(&lead_days),
            on_time_delivery_rate: if with_eta.is_empty() {
                0.0
            } else {
                on_time as f64 / with_eta.len() as f64
            },
            avg_customs_clearance_days: avg(&clearance_days),
            total_shipments: total,
            delayed_shipments: delayed,
        }
    }

    /// KPI：MTD 取近 30 天窗口（无财务月结源，注释口径）；
    /// `pending_shipments`/`overdue_tasks` 恒 0——无发货/任务数据源，
    /// 有数才印数（表 v2 任务编排已下架，见 `nt_trade_routes`）。
    fn calculate_kpi(&self) -> KpiSummary {
        let now = self.current_timestamp();
        let recent = |ts: u64| now.saturating_sub(ts) <= MONTH_SECS;
        let won_recent: Vec<&DashboardOrder> = self
            .orders
            .iter()
            .filter(|o| o.stage == "Won" && recent(o.created_at))
            .collect();
        KpiSummary {
            mtd_revenue_usd: won_recent.iter().map(|o| o.amount_usd).sum(),
            mtd_orders: won_recent.len() as u32,
            mtd_new_customers: self
                .customers
                .iter()
                .filter(|c| recent(c.created_at))
                .count() as u32,
            pipeline_value_usd: self
                .orders
                .iter()
                .filter(|o| o.stage != "Won" && o.stage != "Lost")
                .map(|o| o.amount_usd)
                .sum(),
            overdue_tasks: 0,
            pending_quotes: self
                .orders
                .iter()
                .filter(|o| o.stage == "Quoted" || o.stage == "Negotiating")
                .count() as u32,
            pending_shipments: 0,
        }
    }

    fn current_timestamp(&self) -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }
}

// ============================================================
// 8. 测试
// ============================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_generate_dashboard() {
        let mut engine = TradeDashboardEngine::new();
        engine.load_customers(vec![
            DashboardCustomer {
                customer_id: "C1".into(),
                country: "US".into(),
                grade: "A".into(),
                source: "Alibaba".into(),
                total_revenue: 50_000.0,
                created_at: 0,
                order_count: 2,
                last_contact_at: None,
                status: "Won".into(),
            },
            DashboardCustomer {
                customer_id: "C2".into(),
                country: "DE".into(),
                grade: "B".into(),
                source: "LinkedIn".into(),
                total_revenue: 20_000.0,
                created_at: 0,
                order_count: 0,
                last_contact_at: None,
                status: "Lead".into(),
            },
        ]);
        let dashboard = engine.generate_dashboard();
        assert_eq!(dashboard.customer_analytics.total_customers, 2);
        // 有单者活跃、无单无联系者不活跃（诚实活跃口径）。
        assert_eq!(dashboard.customer_analytics.active_customers, 1);
        assert!(dashboard.kpi_summary.mtd_revenue_usd >= 0.0);
    }

    /// SIM-69：store 反射——客户/商机真数据进看板，漏斗无伪数。
    #[test]
    fn test_load_from_store_reflects_deals() {
        use super::super::nt_trade_crm::{Company, CustomerSource, TradeCrmEngine};
        use super::super::nt_trade_pipeline::TradePipelineEngine;
        use super::super::nt_trade_store::TradeStore;
        let mut store = TradeStore::open_memory().expect("内存库");
        let mut crm = TradeCrmEngine::new();
        let mut company = Company::default();
        company.id = "COMP-9".into();
        company.name = "Board Corp".into();
        company.country = "US".into();
        let profile = crm.create_customer(company, CustomerSource::Website, "s9");
        store.upsert_customer(&profile).expect("落库");
        let mut pipe = TradePipelineEngine::new();
        let won = {
            let mut d = pipe.create_deal("Won deal", &profile.id, "COMP-9", 10_000.0, "USD", "s9");
            d.stage = super::super::nt_trade_pipeline::DealStage::Won;
            d.actual_amount = Some(9_500.0);
            d
        };
        store.upsert_deal(&won).expect("落库");
        let open = pipe.create_deal("Open deal", &profile.id, "COMP-9", 4_000.0, "USD", "s9");
        store.upsert_deal(&open).expect("落库");

        let mut engine = TradeDashboardEngine::new();
        engine.load_from_store(&mut store).expect("反射");
        let dashboard = engine.generate_dashboard();
        assert_eq!(dashboard.customer_analytics.total_customers, 1);
        // 漏斗：询盘 1（NewLead）、成交 1（Won 9_500），无 ×3 伪数。
        assert_eq!(dashboard.sales_funnel.total_inquiries, 1);
        assert_eq!(dashboard.sales_funnel.total_converted, 1);
        let done = dashboard
            .sales_funnel
            .stages
            .iter()
            .find(|s| s.stage == "成交")
            .expect("成交段");
        assert_eq!(done.count, 1);
        assert!((done.amount - 9_500.0).abs() < 1e-6);
        // 未成交商机进管道值。
        assert!((dashboard.kpi_summary.pipeline_value_usd - 4_000.0).abs() < 1e-6);
    }

    /// v6 采购申请单：step9 待办指标来自 store 真数据（含总经理级分流）。
    #[test]
    fn test_procurement_metrics_from_store() {
        use super::super::nt_trade_purchase::{PurchaseRequest, PurchaseRequestStatus};
        use super::super::nt_trade_store::TradeStore;
        let mut store = TradeStore::open_memory().expect("内存库");
        let now = 1_760_000_000u64;
        let mk = |id: &str, amount: f64, new_supplier: bool, status: PurchaseRequestStatus| {
            PurchaseRequest {
                id: id.into(),
                pi_ref: format!("PI-{id}"),
                inquiry_id: None,
                supplier_id: None,
                is_new_supplier: new_supplier,
                items: Vec::new(),
                total_amount: amount,
                currency: "CNY".into(),
                status,
                decisions: Vec::new(),
                created_at: now,
                updated_at: now,
            }
        };
        store
            .upsert_purchase_request(&mk("PR-A", 70_000.0, false, PurchaseRequestStatus::Submitted))
            .expect("落库");
        store
            .upsert_purchase_request(&mk("PR-B", 5_000.0, false, PurchaseRequestStatus::Submitted))
            .expect("落库");
        store
            .upsert_purchase_request(&mk("PR-C", 5_000.0, true, PurchaseRequestStatus::Submitted))
            .expect("落库");
        store
            .upsert_purchase_request(&mk("PR-D", 5_000.0, false, PurchaseRequestStatus::Confirmed))
            .expect("落库");
        store
            .upsert_purchase_request(&mk("PR-E", 5_000.0, false, PurchaseRequestStatus::Rejected))
            .expect("落库");

        let mut engine = TradeDashboardEngine::new();
        engine.load_from_store(&mut store).expect("反射");
        let dashboard = engine.generate_dashboard();
        assert_eq!(dashboard.procurement.pending_decisions, 3);
        // ≥6W 一单（PR-A）+ 新供应商一单（PR-C）⇒ 总经理级待办 2。
        assert_eq!(dashboard.procurement.pending_gm_approval, 2);
        assert_eq!(dashboard.procurement.confirmed, 1);
        assert_eq!(dashboard.procurement.rejected, 1);
        assert_eq!(dashboard.procurement.contracted, 0);
    }

    /// SIM-71：物流指标真算——准时交付率/平均时效/延误数来自货运事件。
    #[test]
    fn test_logistics_metrics_from_shipment_events() {
        use super::super::production_logistics::{
            ShipmentEvent, ShipmentEventType, ShipmentRecord, ShipmentStatus,
        };
        use super::super::nt_trade_store::TradeStore;
        let mut store = TradeStore::open_memory().expect("内存库");
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("time")
            .as_secs();
        // 单 A：10 天前建，ETA 明天，已交付（准时）。
        let a = ShipmentRecord {
            id: "SHP-A".into(),
            deal_id: "d1".into(),
            bl_number: "BL-A".into(),
            origin: "CNSHA".into(),
            destination: "DEHAM".into(),
            carrier: "MSC".into(),
            hs_code: "8481".into(),
            weight_kg: 100.0,
            eta: now + DAY_SECS,
            status: ShipmentStatus::Created,
            events: Vec::new(),
            created_at: now - 10 * DAY_SECS,
            updated_at: now - 10 * DAY_SECS,
            purchase_order_id: None,
        };
        store.upsert_shipment(&a).expect("建单");
        for (t, ts) in [
            (ShipmentEventType::Departed, now - 9 * DAY_SECS),
            (ShipmentEventType::Arrived, now - 2 * DAY_SECS),
            (ShipmentEventType::Cleared, now - 2 * DAY_SECS + 3600),
            (ShipmentEventType::Delivered, now - DAY_SECS),
        ] {
            store
                .add_shipment_event(
                    "SHP-A",
                    ShipmentEvent {
                        event_type: t,
                        location: "port".into(),
                        timestamp: ts,
                        note: None,
                    },
                )
                .expect("事件");
        }
        // 单 B：ETA 已过仍在途（延误）。
        let b = ShipmentRecord {
            id: "SHP-B".into(),
            eta: now - DAY_SECS,
            status: ShipmentStatus::Created,
            events: Vec::new(),
            created_at: now - 5 * DAY_SECS,
            updated_at: now - 5 * DAY_SECS,
            ..a.clone()
        };
        store.upsert_shipment(&b).expect("建单");
        store
            .add_shipment_event(
                "SHP-B",
                ShipmentEvent {
                    event_type: ShipmentEventType::Departed,
                    location: "Shanghai".into(),
                    timestamp: now - 4 * DAY_SECS,
                    note: None,
                },
            )
            .expect("事件");

        let mut engine = TradeDashboardEngine::new();
        engine.load_from_store(&mut store).expect("反射");
        let m = engine.calculate_logistics_metrics();
        assert_eq!(m.total_shipments, 2);
        assert_eq!(m.delayed_shipments, 1, "B 已过 ETA 且未交付");
        assert!((m.on_time_delivery_rate - 1.0).abs() < 1e-6, "A 准时");
        assert!((m.avg_lead_time_days - 9.0).abs() < 1e-6, "A 建单→交付 9 天");
        assert!(
            (m.avg_customs_clearance_days - 3600.0 / 86_400.0).abs() < 1e-9,
            "A 到港→放行 1 小时"
        );
    }
}

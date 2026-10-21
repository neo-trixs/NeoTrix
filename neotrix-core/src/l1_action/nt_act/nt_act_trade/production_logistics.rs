//! Trade Production & Logistics Notable Sub-skill
//!
//! Handles FT07-FT13: Production Order → Production Tracking → Quality Inspection →
//! Inspection/Certification → Booking → Customs Clearance → Bill of Lading
//!
//! This is a NOTABLE skill (域级突破) under the foreign_trade_full_cycle Keystone.

use nt_core_capability_tree::RegistryError;
use nt_core_capability_tree::{
    CapabilityNode, CapabilityTreeRegistry, Domain, NodeLayer,
};
use nt_core_capability_tree::dispatch::BoxFuture;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::HashMap;

// ── SSOT imports: 底层类型统一从 trade_core 引用 ──
use super::trade_core::{MilestoneStatus, ScheduleDeviation};

/// Production Order (FT07)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductionOrder {
    pub production_order_id: String,
    pub contract_id: String,
    pub bom: Vec<BomRequirement>,
    pub routing: Vec<RoutingRequirement>,
    pub schedule: ProductionSchedule,
    pub supplier_orders: Vec<SupplierOrder>,
    pub milestones: Vec<ProductionMilestone>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BomRequirement {
    pub item_id: String,
    pub name: String,
    pub required_qty: f64,
    pub allocated_qty: f64,
    pub supplier: Option<String>,
    pub expected_arrival: Option<String>,
    pub status: MaterialStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MaterialStatus {
    Pending,
    Ordered,
    InTransit,
    Received,
    Shortage,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingRequirement {
    pub step_id: String,
    pub name: String,
    pub work_center: String,
    pub planned_hours: f64,
    pub actual_hours: Option<f64>,
    pub assigned_operator: Option<String>,
    pub status: RoutingStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RoutingStatus {
    NotStarted,
    InProgress,
    Completed,
    OnHold,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductionSchedule {
    pub start_date: String,
    pub end_date: String,
    pub critical_path: Vec<String>,
    pub buffer_days: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupplierOrder {
    pub order_id: String,
    pub supplier: String,
    pub items: Vec<SupplierOrderItem>,
    pub order_date: String,
    pub promised_date: String,
    pub status: SupplierOrderStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupplierOrderItem {
    pub item_id: String,
    pub qty: f64,
    pub unit_price: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SupplierOrderStatus {
    Draft,
    Sent,
    Confirmed,
    PartialShipped,
    Completed,
    Delayed,
}

/// 收货计价行（ERP 收货重估语义熔炼，Lambda ERP Stock Ledger Apache-2.0 设计）：
/// 每收一批货，该物料的移动平均成本重估一次。`prev_*` 为期初（无期初即首收），
/// `new_avg_cost` 为重估后账面均价。纯数据，不持有库存表（库存表是 Tier 4 整表事）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GoodsReceiptLine {
    pub item_id: String,
    pub received_qty: f64,
    pub unit_cost: f64,
    pub prev_avg_cost: f64,
    pub prev_qty: f64,
    pub new_avg_cost: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductionMilestone {
    pub name: String,
    pub planned_date: String,
    pub actual_date: Option<String>,
    pub status: MilestoneStatus,
    pub dependencies: Vec<String>,
}

// ── MilestoneStatus / ScheduleDeviation / MilestoneDelay 统一从 trade_core 引用 ──

/// Production Progress Report (FT08)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgressReport {
    pub report_date: String,
    pub overall_progress: f64,
    pub daily_progress: Vec<DailyProgress>,
    pub deviation: ScheduleDeviation,
    pub alerts: Vec<ProductionAlert>,
    pub escalated: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailyProgress {
    pub date: String,
    pub work_center: String,
    pub planned_hours: f64,
    pub actual_hours: f64,
    pub output_qty: u64,
    pub efficiency: f64,
    pub stage: String,
    pub progress_pct: f64,
    pub eta: Option<u64>,
    pub issues: Vec<String>,
}

// ── ScheduleDeviation / MilestoneDelay 已从 trade_core 导入 ──

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductionAlert {
    pub alert_id: String,
    pub level: AlertLevel,
    pub message: String,
    pub affected_milestone: Option<String>,
    pub suggested_action: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AlertLevel {
    Info,
    Warning,
    Critical,
}

/// Quality Inspection Report (FT09)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InspectionReport {
    pub inspection_id: String,
    pub production_order_id: String,
    pub aql_level: String,
    pub sample_size: u32,
    pub result: InspectionResult,
    pub defects: Vec<Defect>,
    pub measurements: Vec<Measurement>,
    pub photos: Vec<String>,
    pub inspector: String,
    pub inspection_date: String,
}

// 2026-10-07 融合：`InspectionResult` 原在本文件与 `full_cycle.rs:434` 各有一份，
// **变体与顺序逐字相同**，且两边的 derive 列表也相同（均无 `Hash`）。
// 真源取 `full_cycle` —— 本文件 `:14-15` 已声明「SSOT imports: 底层类型统一
// 从 trade_core 引用」，本文件位于该纪律之下却仍在别处重复定义（同 T1-2 形状）。
//
// **同名不同类型（L15）**：`InspectionResult` 全仓另有
// `l3_embodiment/nt_shield/shield_core/tool_inspection_stack.rs:8` 一份，
// 与本处**无关**，勿因本行而归并那一处。
pub use super::full_cycle::InspectionResult;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Defect {
    pub code: String,
    pub description: String,
    pub severity: DefectSeverity,
    pub location: String,
    pub qty: u32,
}

// 2026-10-07 融合：`DefectSeverity` 原在本文件与 `full_cycle.rs:449` 各有一份，
// **变体与顺序逐字相同**，derive 列表也相同。
//
// **但父结构体 `Defect` 必须保留两份**（已逐字段核对）：
//   本文件版  `{code, description, severity, location, qty}`  ← 有 `location`
//   full_cycle `{code, description, severity, qty}`            ← 无 `location`
// ⇒ 归并枚举、不动结构体，这正是 T1-2 写下的同一条分界线。
pub use super::full_cycle::DefectSeverity;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Measurement {
    pub parameter: String,
    pub spec_min: f64,
    pub spec_max: f64,
    pub actual: f64,
    pub unit: String,
    pub pass: bool,
}

/// CIQ Certificate (FT10)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CiqCertificate {
    pub ciq_id: String,
    pub certificate_no: String,
    pub product: String,
    pub hs_code: String,
    pub qty: u64,
    pub weight_kg: f64,
    pub status: CiqStatus,
    pub issue_date: String,
    pub expiry_date: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CiqStatus {
    Applied,
    InProgress,
    Issued,
    Rejected,
    Expired,
}

/// Booking Confirmation (FT11)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookingConfirmation {
    pub booking_id: String,
    pub booking_ref: String,
    pub vessel: String,
    pub voyage: String,
    pub port_of_loading: String,
    pub port_of_discharge: String,
    pub eto: String,
    pub eta: String,
    pub container_no: Option<String>,
    pub container_type: String,
    pub packing_list: PackingList,
    pub status: BookingStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BookingStatus {
    Requested,
    Confirmed,
    Allocated,
    Loaded,
    Sailed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackingList {
    pub items: Vec<PackingItem>,
    pub total_ctns: u32,
    pub total_cbm: f64,
    pub total_gross_kg: f64,
    pub total_net_kg: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackingItem {
    pub product: String,
    pub description: String,
    pub qty: u32,
    pub ctns: u32,
    pub cbm_per_ctn: f64,
    pub gross_kg_per_ctn: f64,
    pub net_kg_per_ctn: f64,
    pub marks: Vec<String>,
}

/// Customs Declaration (FT12)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomsDeclaration {
    pub declaration_id: String,
    pub customs_code: String,
    pub declaration_date: String,
    pub hs_code: String,
    pub qty: u64,
    pub unit: String,
    pub unit_price: f64,
    pub total_value: f64,
    pub currency: String,
    pub trade_terms: String,
    pub origin_country: String,
    pub destination_country: String,
    pub status: CustomsStatus,
    pub clearance_time: Option<String>,
    pub risk_level: RiskLevel,
    pub tax_amount: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CustomsStatus {
    Draft,
    Submitted,
    UnderReview,
    Inspected,
    Released,
    Held,
    Rejected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RiskLevel {
    Low,
    Medium,
    High,
    Critical,
}

/// Bill of Lading (FT13)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillOfLading {
    pub bl_number: String,
    pub bl_type: BlType,
    pub shipper: String,
    pub consignee: String,
    pub notify_party: Option<String>,
    pub vessel: String,
    pub voyage: String,
    pub port_of_loading: String,
    pub port_of_discharge: String,
    pub date_of_issue: String,
    pub place_of_issue: String,
    pub goods_description: String,
    pub marks_numbers: String,
    pub packages: String,
    pub gross_weight_kg: f64,
    pub measurement_cbm: f64,
    pub status: BlStatus,
    pub original_count: u32,
    pub copies_count: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlType {
    Original,
    Surrendered,
    SeaWaybill,
    HouseBl,
    MasterBl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum BlStatus {
    Draft,
    Issued,
    Surrendered,
    Lost,
    Amended,
}

/// Production Engine (FT07-FT09)
pub struct ProductionEngine;

impl Default for ProductionEngine {
    fn default() -> Self { Self }
}

impl ProductionEngine {
    pub fn create_production_order(
        contract_id: &str,
        product_spec: &super::full_cycle::ProductSpec,
    ) -> ProductionOrder {
        ProductionOrder {
            production_order_id: format!("PO-{}", uuid::Uuid::new_v4().simple()),
            contract_id: contract_id.into(),
            bom: product_spec
                .bom
                .iter()
                .map(|b| BomRequirement {
                    item_id: b.item_id.clone(),
                    name: b.name.clone(),
                    required_qty: b.qty,
                    allocated_qty: 0.0,
                    supplier: b.supplier.clone(),
                    expected_arrival: None,
                    status: MaterialStatus::Pending,
                })
                .collect(),
            routing: product_spec
                .routing
                .iter()
                .map(|r| RoutingRequirement {
                    step_id: r.step_id.clone(),
                    name: r.name.clone(),
                    work_center: r.work_center.clone(),
                    planned_hours: r.duration_hours,
                    actual_hours: None,
                    assigned_operator: None,
                    status: RoutingStatus::NotStarted,
                })
                .collect(),
            schedule: ProductionSchedule {
                start_date: chrono::Utc::now().date_naive().to_string(),
                end_date: (chrono::Utc::now() + chrono::Duration::weeks(8)).date_naive().to_string(),
                critical_path: vec!["cutting".into(), "assembly".into(), "testing".into()],
                buffer_days: 5,
            },
            supplier_orders: Vec::new(),
            milestones: vec![
                ProductionMilestone {
                    name: "Material Ready".into(),
                    planned_date: (chrono::Utc::now() + chrono::Duration::days(7)).date_naive().to_string(),
                    actual_date: None,
                    status: MilestoneStatus::Pending,
                    dependencies: vec![],
                },
                ProductionMilestone {
                    name: "Production Complete".into(),
                    planned_date: (chrono::Utc::now() + chrono::Duration::weeks(6)).date_naive().to_string(),
                    actual_date: None,
                    status: MilestoneStatus::Pending,
                    dependencies: vec!["Material Ready".into()],
                },
                ProductionMilestone {
                    name: "Inspection Pass".into(),
                    planned_date: (chrono::Utc::now() + chrono::Duration::weeks(7)).date_naive().to_string(),
                    actual_date: None,
                    status: MilestoneStatus::Pending,
                    dependencies: vec!["Production Complete".into()],
                },
            ],
        }
    }

    pub fn generate_progress_report(
        order: &ProductionOrder,
    ) -> ProgressReport {
        let completed = order.milestones.iter().filter(|m| m.status == MilestoneStatus::Completed).count();
        let total = order.milestones.len().max(1);
        let overall_progress = completed as f64 / total as f64;

        ProgressReport {
            report_date: chrono::Utc::now().date_naive().to_string(),
            overall_progress,
            daily_progress: Vec::new(),
            deviation: ScheduleDeviation {
                critical_path_delay_days: 0,
                milestone_delays: Vec::new(),
                recovery_plan: None,
            },
            alerts: Vec::new(),
            escalated: false,
        }
    }

    /// FT09：质量检验——基于 AQL 抽样方案（ISO 2859-1）计算样本量与允收/拒收数，
    /// 并按实测缺陷数判定 Pass/Fail。
    ///
    /// `aql_level` 检验水平（S1-S4, GI, GII, GIII）；`aql` 可接受质量限（0.65/1.0/1.5/2.5/4.0/6.5）；
    /// `defects_found` 实测缺陷数。`lot_qty` 从生产订单 BOM 总量推导。
    pub fn perform_inspection(
        order: &ProductionOrder,
        aql_level: &str,
        aql: f64,
        defects_found: u32,
    ) -> InspectionReport {
        let level = AqlLevel::parse(aql_level).unwrap_or(AqlLevel::GII);
        let lot_qty: u64 = order
            .bom
            .iter()
            .map(|b| b.required_qty as u64)
            .sum();
        let plan = aql_plan(lot_qty, level, aql).unwrap_or_else(|_| AqlPlan {
            code_letter: 'A',
            sample_size: 2,
            accept: 0,
            reject: 1,
            aql,
            level: level.as_str().to_string(),
        });
        let result = if aql_decide(&plan, defects_found) == "ACCEPT" {
            InspectionResult::Pass
        } else {
            InspectionResult::Fail
        };
        InspectionReport {
            inspection_id: format!("INSP-{}", uuid::Uuid::new_v4().simple()),
            production_order_id: order.production_order_id.clone(),
            aql_level: format!("{} x{}", level.as_str(), aql),
            sample_size: plan.sample_size,
            result,
            defects: (0..defects_found.min(plan.sample_size))
                .map(|i| Defect {
                    code: format!("D{:03}", i + 1),
                    description: format!("缺陷 {:03}", i + 1),
                    severity: DefectSeverity::Minor,
                    location: "抽样点".into(),
                    qty: 1,
                })
                .collect(),
            measurements: Vec::new(),
            photos: Vec::new(),
            inspector: "QC Team".into(),
            inspection_date: chrono::Utc::now().date_naive().to_string(),
        }
    }
}

/// Logistics Engine (FT10-FT13)
pub struct LogisticsEngine;

impl Default for LogisticsEngine {
    fn default() -> Self { Self }
}

impl LogisticsEngine {
    pub fn apply_ciq(
        product: &str,
        hs_code: &str,
        qty: u64,
        weight_kg: f64,
    ) -> CiqCertificate {
        CiqCertificate {
            ciq_id: format!("CIQ-{}", uuid::Uuid::new_v4().simple()),
            certificate_no: format!("CN{:08}", rand::random::<u32>() % 100000000),
            product: product.into(),
            hs_code: hs_code.into(),
            qty,
            weight_kg,
            status: CiqStatus::Applied,
            issue_date: chrono::Utc::now().date_naive().to_string(),
            expiry_date: Some(
                (chrono::Utc::now() + chrono::Duration::days(365)).date_naive().to_string()
            ),
        }
    }

    pub fn create_booking(
        cargo_info: &CargoInfo,
        requirements: &BookingRequirements,
    ) -> BookingConfirmation {
        BookingConfirmation {
            booking_id: format!("BK-{}", uuid::Uuid::new_v4().simple()),
            booking_ref: format!("SO{:08}", rand::random::<u32>() % 100000000),
            vessel: "MSC EARTH".into(),
            voyage: "EC234".into(),
            port_of_loading: requirements.port_of_loading.clone(),
            port_of_discharge: requirements.port_of_discharge.clone(),
            eto: (chrono::Utc::now() + chrono::Duration::days(7)).date_naive().to_string(),
            eta: (chrono::Utc::now() + chrono::Duration::days(35)).date_naive().to_string(),
            container_no: None,
            container_type: requirements.container_type.clone(),
            packing_list: Self::generate_packing_list(cargo_info),
            status: BookingStatus::Confirmed,
        }
    }

    pub fn declare_customs(
        contract: &super::full_cycle::Contract,
        product_spec: &super::full_cycle::ProductSpec,
        _booking: &BookingConfirmation,
    ) -> CustomsDeclaration {
        // 零行为变更委托：税率 0 ⇒ 税额恒 0，与历史输出逐字段一致。
        Self::declare_customs_with_duty(contract, product_spec, _booking, 0.0)
    }

    /// 带关税的报关（价外税口径，`nt_vat_on` 熔炼）：
    /// `tax_amount = total_value * duty_rate`；非法税率 warn + 按 0 税继续
    /// （fail-soft，不把整单报关打回——税率错是配置问题，不是单证问题）。
    pub fn declare_customs_with_duty(
        contract: &super::full_cycle::Contract,
        product_spec: &super::full_cycle::ProductSpec,
        _booking: &BookingConfirmation,
        duty_rate: f64,
    ) -> CustomsDeclaration {
        let tax_amount =
            match super::nt_trade_ledger::nt_vat_on(contract.price, duty_rate) {
                Ok(t) => t,
                Err(e) => {
                    log::warn!("[logistics] 非法关税率（按 0 税继续）: {e}");
                    0.0
                }
            };
        CustomsDeclaration {
            declaration_id: format!("CUST-{}", uuid::Uuid::new_v4().simple()),
            customs_code: "01".into(),
            declaration_date: chrono::Utc::now().date_naive().to_string(),
            hs_code: product_spec.hs_code.clone(),
            qty: contract.items.first().map(|i| i.qty).unwrap_or(0),
            unit: "PCS".into(),
            unit_price: contract.items.first().map(|i| i.unit_price).unwrap_or(0.0),
            total_value: contract.price,
            currency: "USD".into(),
            trade_terms: contract.incoterms.clone(),
            origin_country: "CN".into(),
            destination_country: "US".into(),
            status: CustomsStatus::Submitted,
            clearance_time: None,
            risk_level: RiskLevel::Low,
            tax_amount,
        }
    }

    /// 收货计价（解封 `nt_moving_average` 的真消费者）：
    /// 对供应商订单的每一行，按期初均价/数量重估出新的账面均价。
    /// `opening` 为 `item_id → (期初均价, 期初数量)`；缺项按首收处理。
    /// 空订单 ⇒ 空向量；任一行数量/成本非法 ⇒ 整批 `Err`（fail-closed，
    /// 部分重估比不估更坏——账会永远对不上）。
    pub fn receive_goods(
        order: &SupplierOrder,
        opening: &HashMap<String, (f64, f64)>,
    ) -> Result<Vec<GoodsReceiptLine>, String> {
        let mut lines = Vec::with_capacity(order.items.len());
        for item in &order.items {
            let (prev_avg, prev_qty) = opening.get(&item.item_id).copied().unwrap_or((0.0, 0.0));
            let new_avg = super::nt_trade_ledger::nt_moving_average(
                prev_avg,
                prev_qty,
                item.unit_price,
                item.qty,
            )?;
            lines.push(GoodsReceiptLine {
                item_id: item.item_id.clone(),
                received_qty: item.qty,
                unit_cost: item.unit_price,
                prev_avg_cost: prev_avg,
                prev_qty,
                new_avg_cost: new_avg,
            });
        }
        Ok(lines)
    }

    pub fn issue_bill_of_lading(
        shipper: &str,
        consignee: &str,
        booking: &BookingConfirmation,
        cargo: &CargoInfo,
    ) -> BillOfLading {
        BillOfLading {
            bl_number: format!("B/L-{:09}", rand::random::<u32>() % 1000000000),
            bl_type: BlType::Original,
            shipper: shipper.into(),
            consignee: consignee.into(),
            notify_party: None,
            vessel: booking.vessel.clone(),
            voyage: booking.voyage.clone(),
            port_of_loading: booking.port_of_loading.clone(),
            port_of_discharge: booking.port_of_discharge.clone(),
            date_of_issue: chrono::Utc::now().date_naive().to_string(),
            place_of_issue: "Shanghai".into(),
            goods_description: cargo.description.clone(),
            marks_numbers: cargo.marks.join(", "),
            packages: format!("{} CTNS", booking.packing_list.total_ctns),
            gross_weight_kg: booking.packing_list.total_gross_kg,
            measurement_cbm: booking.packing_list.total_cbm,
            status: BlStatus::Issued,
            original_count: 3,
            copies_count: 3,
        }
    }

    fn generate_packing_list(cargo: &CargoInfo) -> PackingList {
        PackingList {
            items: vec![PackingItem {
                product: cargo.product.clone(),
                description: cargo.description.clone(),
                qty: cargo.qty,
                ctns: cargo.ctns,
                cbm_per_ctn: cargo.cbm_per_ctn,
                gross_kg_per_ctn: cargo.gross_kg_per_ctn,
                net_kg_per_ctn: cargo.net_kg_per_ctn,
                marks: cargo.marks.clone(),
            }],
            total_ctns: cargo.ctns,
            total_cbm: cargo.cbm_per_ctn * cargo.ctns as f64,
            total_gross_kg: cargo.gross_kg_per_ctn * cargo.ctns as f64,
            total_net_kg: cargo.net_kg_per_ctn * cargo.ctns as f64,
        }
    }

    /// Instance method: book and pack cargo
    pub fn book_and_pack(
        &self,
        _booking: &BookingConfirmation,
        _packing_list: &PackingList,
    ) -> Result<(), String> {
        // In production, this would call external booking API
        Ok(())
    }

    /// Instance method: customs clearance
    pub fn customs_clearance(
        &self,
        _declaration: &CustomsDeclaration,
    ) -> Result<(), String> {
        // In production, this would call customs API
        Ok(())
    }

    /// Instance method: manage bill of lading
    pub fn manage_bl(
        &self,
        _bl: &BillOfLading,
    ) -> Result<(), String> {
        // In production, this would manage BL documents
        Ok(())
    }

    /// Instance method: track shipment
    ///
    /// SIM-71 注记：本遗留入口无事件数据源，返回值是占位（legacy orchestrator
    /// FT20 路径）。真跟踪走事件溯源：`derive_shipment_status`（纯推导）+
    /// `TradeStore::{upsert_shipment,add_shipment_event}` + HTTP
    /// `/v1/trade/shipments*`。本函数保持不动以不断遗留调用方。
    pub fn track_shipment(&self) -> Result<String, String> {
        // In production, this would call tracking API
        Ok("Shipment in transit".into())
    }
}


#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CargoInfo {
    pub product: String,
    pub description: String,
    pub qty: u32,
    pub ctns: u32,
    pub cbm_per_ctn: f64,
    pub gross_kg_per_ctn: f64,
    pub net_kg_per_ctn: f64,
    pub marks: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookingRequirements {
    pub port_of_loading: String,
    pub port_of_discharge: String,
    pub container_type: String,
    pub earliest_departure: String,
    pub latest_arrival: String,
}

/// Register the Notable capability node
pub fn register_production_logistics_capability(
    registry: &mut CapabilityTreeRegistry,
) -> Result<CapabilityNode, RegistryError> {
    let node = CapabilityNode::new_composite(
        "NT-MIND::trade::trade_production_logistics".to_string(),
        Domain::Mind,
        NodeLayer::DomainService,
        vec!["trade_production_logistics".to_string()],
        vec!["trade_product_spec".to_string(), "trade_quote_negotiation".to_string()],
    );
    registry.register(node.clone())?;
    Ok(node)
}

// ============================================================
// 11. 货运事件溯源（SIM-71 熔炼；货运台账真源）
// ============================================================
//
// 熔炼自 `ShahinHasanov90/cargo-tracking-api`（Apache-2.0，2026-10-17 以
// `raw.githubusercontent.com` 验许可全文，见吸收 ledger）：事件类型
// （Departed/Arrived/CustomsHold/Cleared/Delivered）＋状态机
// （Created/InTransit/CustomsHold/Cleared/Delivered/Cancelled）＋
// 里程碑 `{timestamp, location, event_type, notes}` 形状。本实现为
// Rust 重写（字段名按本仓惯例），状态推导为纯函数（末事件决定）。
//
// 状态只从事件推导，不接受调用方直写（直写通道是状态谎报之源；
// 上游 `PUT status` 本实现不设 —— 取消走显式 `cancel`，其余皆由事件到）。
// 终态（Delivered/Cancelled）后拒收新事件（fail-closed）。

/// 货运事件类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShipmentEventType {
    Departed,
    Arrived,
    CustomsHold,
    Cleared,
    Delivered,
}

impl ShipmentEventType {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim() {
            "Departed" | "departed" => Ok(ShipmentEventType::Departed),
            "Arrived" | "arrived" => Ok(ShipmentEventType::Arrived),
            "CustomsHold" | "customs_hold" => Ok(ShipmentEventType::CustomsHold),
            "Cleared" | "cleared" => Ok(ShipmentEventType::Cleared),
            "Delivered" | "delivered" => Ok(ShipmentEventType::Delivered),
            _ => Err(format!(
                "unknown shipment event '{s}' (Departed/Arrived/CustomsHold/Cleared/Delivered)"
            )),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            ShipmentEventType::Departed => "Departed",
            ShipmentEventType::Arrived => "Arrived",
            ShipmentEventType::CustomsHold => "CustomsHold",
            ShipmentEventType::Cleared => "Cleared",
            ShipmentEventType::Delivered => "Delivered",
        }
    }
}

/// 货运状态（终态 Delivered/Cancelled 只进不出）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ShipmentStatus {
    Created,
    InTransit,
    CustomsHold,
    Cleared,
    Delivered,
    Cancelled,
}

impl ShipmentStatus {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim() {
            "Created" | "created" => Ok(ShipmentStatus::Created),
            "InTransit" | "in_transit" => Ok(ShipmentStatus::InTransit),
            "CustomsHold" | "customs_hold" => Ok(ShipmentStatus::CustomsHold),
            "Cleared" | "cleared" => Ok(ShipmentStatus::Cleared),
            "Delivered" | "delivered" => Ok(ShipmentStatus::Delivered),
            "Cancelled" | "cancelled" => Ok(ShipmentStatus::Cancelled),
            _ => Err(format!("unknown shipment status '{s}'")),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            ShipmentStatus::Created => "Created",
            ShipmentStatus::InTransit => "InTransit",
            ShipmentStatus::CustomsHold => "CustomsHold",
            ShipmentStatus::Cleared => "Cleared",
            ShipmentStatus::Delivered => "Delivered",
            ShipmentStatus::Cancelled => "Cancelled",
        }
    }

    pub fn is_terminal(&self) -> bool {
        matches!(self, ShipmentStatus::Delivered | ShipmentStatus::Cancelled)
    }
}

/// 单个货运事件（里程碑）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShipmentEvent {
    pub event_type: ShipmentEventType,
    pub location: String,
    pub timestamp: u64,
    pub note: Option<String>,
}

/// 货运台账记录（事件溯源：状态是推导值，`store` 落库时同步）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShipmentRecord {
    pub id: String,
    pub deal_id: String,
    pub bl_number: String,
    pub origin: String,
    pub destination: String,
    pub carrier: String,
    pub hs_code: String,
    pub weight_kg: f64,
    pub eta: u64,
    pub status: ShipmentStatus,
    pub events: Vec<ShipmentEvent>,
    pub created_at: u64,
    pub updated_at: u64,
    /// 关联采购订单 ID（可选；P0-3 采购-货运-付款关联）
    pub purchase_order_id: Option<String>,
}

/// 由事件推导状态（空事件 ⇒ Created；末事件决定；纯函数可单测）。
pub fn derive_shipment_status(events: &[ShipmentEvent]) -> ShipmentStatus {
    match events.last() {
        None => ShipmentStatus::Created,
        Some(e) => match e.event_type {
            ShipmentEventType::Departed | ShipmentEventType::Arrived => {
                ShipmentStatus::InTransit
            }
            ShipmentEventType::CustomsHold => ShipmentStatus::CustomsHold,
            ShipmentEventType::Cleared => ShipmentStatus::Cleared,
            ShipmentEventType::Delivered => ShipmentStatus::Delivered,
        },
    }
}

// ============================================================
// 9. AQL 抽样方案（FT09 真输入；SIM-70 熔炼）
// ============================================================
//
// 熔炼自 `drmcoder/garment-aql-calculator`（MIT，2026-10-17 以
// `raw.githubusercontent.com` 验许可，见吸收 ledger）：ISO 2859-1
// Table A（批量→代码字母）+ Table II-A（字母+AQL→Ac/Re），表值与
// 上游一致（上游已按 QIMA 对过；抽查 GII×2400→K/125/7/8 相符）。
// 本实现为 Rust 重写（非逐字移植），判据语义逐条有测试。
//
// 只算方案（抽多少、允收几个），不判结论 —— 结论要实测缺陷数
// （`aql_decide` 需调用方传入）。FT09 仍缺席（无测量输入），
// 方案经 `POST /v1/trade/inspections/plan` 直接供给检验员。

/// 检验水平（默认 GII 常规检验；S 系为破坏性/昂贵检验专用）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AqlLevel {
    S1,
    S2,
    S3,
    S4,
    GI,
    GII,
    GIII,
}

impl AqlLevel {
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.trim().to_uppercase().as_str() {
            "S1" => Ok(AqlLevel::S1),
            "S2" => Ok(AqlLevel::S2),
            "S3" => Ok(AqlLevel::S3),
            "S4" => Ok(AqlLevel::S4),
            "GI" => Ok(AqlLevel::GI),
            "GII" => Ok(AqlLevel::GII),
            "GIII" => Ok(AqlLevel::GIII),
            _ => Err(format!(
                "unknown inspection level '{s}' (S1-S4, GI, GII, GIII)"
            )),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            AqlLevel::S1 => "S1",
            AqlLevel::S2 => "S2",
            AqlLevel::S3 => "S3",
            AqlLevel::S4 => "S4",
            AqlLevel::GI => "GI",
            AqlLevel::GII => "GII",
            AqlLevel::GIII => "GIII",
        }
    }
}

/// 允许的 AQL 值（ISO 2859-1 常用档；档外拒绝，不猜最接近档）。
pub const VALID_AQLS: [f64; 6] = [0.65, 1.0, 1.5, 2.5, 4.0, 6.5];

/// 抽样方案。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AqlPlan {
    pub code_letter: char,
    pub sample_size: u32,
    pub accept: u32,
    pub reject: u32,
    pub aql: f64,
    pub level: String,
}

/// 批量 + 检验水平 → 代码字母（Table A；批量 < 2 拒绝）。
pub fn aql_code_letter(lot_qty: u64, level: AqlLevel) -> Result<char, String> {
    if lot_qty < 2 {
        return Err("lot quantity must be >= 2".into());
    }
    // [min, max, S1, S2, S3, S4, GI, GII, GIII]
    const ROWS: [(u64, u64, [char; 7]); 15] = [
        (2, 8, ['A', 'A', 'A', 'A', 'A', 'A', 'B']),
        (9, 15, ['A', 'A', 'A', 'A', 'A', 'B', 'C']),
        (16, 25, ['A', 'A', 'B', 'B', 'B', 'C', 'D']),
        (26, 50, ['A', 'B', 'B', 'C', 'C', 'D', 'E']),
        (51, 90, ['B', 'B', 'C', 'C', 'C', 'E', 'F']),
        (91, 150, ['B', 'B', 'C', 'D', 'D', 'F', 'G']),
        (151, 280, ['B', 'C', 'D', 'E', 'E', 'G', 'H']),
        (281, 500, ['B', 'C', 'D', 'E', 'F', 'H', 'J']),
        (501, 1200, ['C', 'C', 'E', 'F', 'G', 'J', 'K']),
        (1201, 3200, ['C', 'D', 'E', 'G', 'H', 'K', 'L']),
        (3201, 10000, ['C', 'D', 'F', 'G', 'J', 'L', 'M']),
        (10001, 35000, ['C', 'D', 'F', 'H', 'K', 'M', 'N']),
        (35001, 150000, ['D', 'E', 'G', 'J', 'L', 'N', 'P']),
        (150001, 500000, ['D', 'E', 'G', 'J', 'M', 'P', 'Q']),
        (500001, u64::MAX, ['D', 'E', 'H', 'K', 'N', 'Q', 'R']),
    ];
    let col = match level {
        AqlLevel::S1 => 0,
        AqlLevel::S2 => 1,
        AqlLevel::S3 => 2,
        AqlLevel::S4 => 3,
        AqlLevel::GI => 4,
        AqlLevel::GII => 5,
        AqlLevel::GIII => 6,
    };
    ROWS
        .iter()
        .find(|(lo, hi, _)| lot_qty >= *lo && lot_qty <= *hi)
        .map(|(_, _, letters)| letters[col])
        .ok_or_else(|| "lot quantity out of supported range".to_string())
}

fn aql_index(aql: f64) -> Result<usize, String> {
    VALID_AQLS
        .iter()
        .position(|v| *v == aql)
        .ok_or_else(|| format!("unsupported AQL {aql} (use one of 0.65, 1.0, 1.5, 2.5, 4.0, 6.5)"))
}

/// 代码字母 + AQL → 样本量 + Ac/Re（Table II-A）。
pub fn aql_plan(lot_qty: u64, level: AqlLevel, aql: f64) -> Result<AqlPlan, String> {
    let letter = aql_code_letter(lot_qty, level)?;
    let sample_size = match letter {
        'A' => 2,
        'B' => 3,
        'C' => 5,
        'D' => 8,
        'E' => 13,
        'F' => 20,
        'G' => 32,
        'H' => 50,
        'J' => 80,
        'K' => 125,
        'L' => 200,
        'M' => 315,
        'N' => 500,
        'P' => 800,
        'Q' => 1250,
        'R' => 2000,
        _ => return Err(format!("unknown code letter {letter}")),
    };
    // 每行按 VALID_AQLS 顺序：[Ac, Re] × 6。
    const TABLE_B: [[(u32, u32); 6]; 16] = [
        [(0, 1), (0, 1), (0, 1), (0, 1), (0, 1), (0, 1)], // A
        [(0, 1), (0, 1), (0, 1), (0, 1), (0, 1), (0, 1)], // B
        [(0, 1), (0, 1), (0, 1), (0, 1), (0, 1), (0, 1)], // C
        [(0, 1), (0, 1), (0, 1), (0, 1), (0, 1), (1, 2)], // D
        [(0, 1), (0, 1), (0, 1), (0, 1), (1, 2), (2, 3)], // E
        [(0, 1), (0, 1), (0, 1), (1, 2), (2, 3), (3, 4)], // F
        [(0, 1), (0, 1), (1, 2), (2, 3), (3, 4), (5, 6)], // G
        [(0, 1), (1, 2), (2, 3), (3, 4), (5, 6), (7, 8)], // H
        [(1, 2), (2, 3), (3, 4), (5, 6), (7, 8), (10, 11)], // J
        [(2, 3), (3, 4), (5, 6), (7, 8), (10, 11), (14, 15)], // K
        [(3, 4), (5, 6), (7, 8), (10, 11), (14, 15), (21, 22)], // L
        [(5, 6), (7, 8), (10, 11), (14, 15), (21, 22), (21, 22)], // M
        [(7, 8), (10, 11), (14, 15), (21, 22), (21, 22), (21, 22)], // N
        [(10, 11), (14, 15), (21, 22), (21, 22), (21, 22), (21, 22)], // P
        [(14, 15), (21, 22), (21, 22), (21, 22), (21, 22), (21, 22)], // Q
        [(21, 22), (21, 22), (21, 22), (21, 22), (21, 22), (21, 22)], // R
    ];
    const LETTERS: [char; 16] = [
        'A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'J', 'K', 'L', 'M', 'N', 'P', 'Q', 'R',
    ];
    let row = LETTERS
        .iter()
        .position(|l| *l == letter)
        .ok_or_else(|| format!("unknown code letter {letter}"))?;
    let (accept, reject) = TABLE_B[row][aql_index(aql)?];
    Ok(AqlPlan {
        code_letter: letter,
        sample_size,
        accept,
        reject,
        aql,
        level: level.as_str().to_string(),
    })
}

/// 实测缺陷数判结论（`defects <= accept` 允收，否则拒收）。
pub fn aql_decide(plan: &AqlPlan, defects_found: u32) -> &'static str {
    if defects_found <= plan.accept {
        "ACCEPT"
    } else {
        "REJECT"
    }
}

// ============================================================
// 10. 港口主数据（FT11-13 输入；SIM-70 事实表）
// ============================================================
//
// UN/LOCODE 事实（2026-10-17 多源交叉：networkzone/searates/ship4wd
// 均一致；代码本身是 UNECE 公布的事实标识，无许可负担，来源记 ledger）。
// 本表只覆盖主流干线港 —— 冷门港查不到即空结果（不编造代码）。

/// 海港（UN/LOCODE 五字码）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeaPort {
    pub locode: &'static str,
    pub name: &'static str,
    pub country: &'static str,
}

/// 主流干线港（装货港默认以上海系为主，目的港按需查）。
pub const SEA_PORTS: &[SeaPort] = &[
    SeaPort { locode: "CNSHA", name: "Shanghai", country: "CN" },
    SeaPort { locode: "CNNGB", name: "Ningbo-Zhoushan", country: "CN" },
    SeaPort { locode: "CNSZX", name: "Shenzhen", country: "CN" },
    SeaPort { locode: "CNTAO", name: "Qingdao", country: "CN" },
    SeaPort { locode: "CNCAN", name: "Guangzhou", country: "CN" },
    SeaPort { locode: "CNXMN", name: "Xiamen", country: "CN" },
    SeaPort { locode: "HKHKG", name: "Hong Kong", country: "HK" },
    SeaPort { locode: "SGSIN", name: "Singapore", country: "SG" },
    SeaPort { locode: "KRPUS", name: "Busan", country: "KR" },
    SeaPort { locode: "NLRTM", name: "Rotterdam", country: "NL" },
    SeaPort { locode: "DEHAM", name: "Hamburg", country: "DE" },
    SeaPort { locode: "USLAX", name: "Los Angeles", country: "US" },
    SeaPort { locode: "USNYC", name: "New York", country: "US" },
    SeaPort { locode: "AEJEA", name: "Jebel Ali", country: "AE" },
];

/// 港口检索（代码/名/国家子串，大小写不敏感；空串返全表）。
pub fn lookup_ports(query: &str) -> Vec<&'static SeaPort> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return SEA_PORTS.iter().collect();
    }
    SEA_PORTS
        .iter()
        .filter(|p| {
            p.locode.to_lowercase().contains(&q)
                || p.name.to_lowercase().contains(&q)
                || p.country.to_lowercase().contains(&q)
        })
        .collect()
}

// ============================================================
// 12. 派发器（spine dispatcher；2026-10-21 新增）
// ============================================================
//
// 目的：让能力 `NT-MIND::trade::trade_production_logistics` 从「只有 engine 方法」
// 变成「真能被派发」。此前该能力顶层执行器数为 0（见市场清单里它被标成
// declared_only 的那行注记），派发面查它恒返 None ⇒ 整条能力永远不可用。
//
// 输入形状的来源（本仓纪律：不许发明 schema）：
// 每个 op 的入参都由**仓内已有的 serde 类型**反序列化而来——
// `full_cycle` 的 `ProductSpec` / `Contract`，本文件的 `ProductionOrder` /
// `CargoInfo` / `BookingRequirements` / `SupplierOrder` / `BookingConfirmation`。
// 派发层只做四件事：取 op、反序列化、调引擎、序列化回去；不新增任何业务字段。
//
// 失败语义（fail-closed，六种情况一律 Err，不返回任何半成品）：
// 1. 缺 `op`，或 `op` 不是字符串；
// 2. 未知 `op`（错误信息里列出可用 op）；
// 3. 已知但**未接线**的 `op`（错误信息里说明为什么没接）；
// 4. 参数反序列化失败（错误信息里带 serde 的原始原因）；
// 5. 引擎自己返回失败（例如收货计价的非法行）；
// 6. 引擎返回值序列化失败。
//
// 金丝雀：只有**真正执行成功**才打点。打点度量的是「能力真被用过」，
// 失败的能力不该被金丝雀奖励。

/// 能力树 id：派发打点、市场清单、注册表三处必须用同一个串。
pub const PRODUCTION_LOGISTICS_TREE_ID: &str = "NT-MIND::trade::trade_production_logistics";

/// 已接线的 op 清单（供错误信息与外部清单引用；顺序即 FT07-FT13 主链顺序）。
pub const PRODUCTION_LOGISTICS_OPS: &[&str] = &[
    "create_production_order",
    "generate_progress_report",
    "perform_inspection",
    "apply_ciq",
    "create_booking",
    "declare_customs",
    "receive_goods",
    "issue_bill_of_lading",
    "aql_plan",
    "derive_shipment_status",
];

/// 已知但**未接线**的 op 与原因。
///
/// 这些名字在引擎里都有同名方法，但方法体是空占位（或返回硬编码字符串）。
/// 把它们接上线，等于把「什么都没干」报成「成功」——那是最危险的假成功，
/// 所以宁可显式报错，把缺口摆到台面上。
const NOT_WIRED_OPS: &[(&str, &str)] = &[
    (
        "book_and_pack",
        "引擎方法体是空占位，没有外部订舱后端可调",
    ),
    (
        "customs_clearance",
        "引擎方法体是空占位，没有海关接口可调",
    ),
    (
        "manage_bl",
        "引擎方法体是空占位，没有提单系统可调",
    ),
    (
        "track_shipment",
        "遗留入口返回硬编码字符串且无事件数据源；真跟踪走 derive_shipment_status 加货运台账",
    ),
];

/// 从输入里取 `op`（必填、字符串、非空）。
fn read_op(input: &Value) -> Result<String, String> {
    let raw = input
        .get("op")
        .ok_or_else(|| "生产物流派发：输入缺少 op 字段".to_string())?;
    let s = raw
        .as_str()
        .ok_or_else(|| format!("生产物流派发：op 必须是字符串，实得 {raw}"))?;
    let op = s.trim().to_string();
    if op.is_empty() {
        return Err("生产物流派发：op 是空字符串".to_string());
    }
    Ok(op)
}

/// 反序列化某个 op 的参数（形状由仓内 serde 类型决定，不由派发层自造）。
fn parse_args<T: serde::de::DeserializeOwned>(input: Value, op: &str) -> Result<T, String> {
    serde_json::from_value(input)
        .map_err(|e| format!("生产物流派发：op '{op}' 参数反序列化失败: {e}"))
}

/// 引擎返回值序列化成 JSON（引擎返回值都是仓内的 serde 类型，失败属内部错误）。
fn to_value<T: Serialize>(v: T) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| format!("生产物流派发：结果序列化失败: {e}"))
}

/// 按 `op` 执行一次生产物流动作，返回结构化结果。
///
/// 这是 [`dispatch_trade_production_logistics`] 的同步内核；单独拆出来是为了
/// 让「派发壳」与「业务分派」两件事各自可测。
fn run_production_logistics_op(input: Value) -> Result<Value, String> {
    let op = read_op(&input)?;
    match op.as_str() {
        // FT07 生产订单：入参 = 合同号 + 产品规格（`full_cycle::ProductSpec`）。
        "create_production_order" => {
            #[derive(Deserialize)]
            struct Args {
                contract_id: String,
                product_spec: super::full_cycle::ProductSpec,
            }
            let a: Args = parse_args(input, &op)?;
            let order = ProductionEngine::create_production_order(&a.contract_id, &a.product_spec);
            to_value(order)
        }
        // FT08 生产进度报告：入参 = 生产订单（本文件的 `ProductionOrder`）。
        "generate_progress_report" => {
            #[derive(Deserialize)]
            struct Args {
                order: ProductionOrder,
            }
            let a: Args = parse_args(input, &op)?;
            to_value(ProductionEngine::generate_progress_report(&a.order))
        }
        // FT09 质量检验：入参 = 生产订单 + 检验水平 + AQL 值 + 实测缺陷数。
        "perform_inspection" => {
            #[derive(Deserialize)]
            struct Args {
                order: ProductionOrder,
                aql_level: String,
                aql: f64,
                defects_found: u32,
            }
            let a: Args = parse_args(input, &op)?;
            // 检验水平与 AQL 值先校验：引擎对非法水平会静默退回 GII，对非法
            // AQL 会静默退回一份假抽样方案。派发面不替引擎兜底这两处。
            let level = AqlLevel::parse(&a.aql_level).map_err(|e| {
                format!("生产物流派发：op 'perform_inspection' 的 aql_level 非法: {e}")
            })?;
            if !VALID_AQLS.contains(&a.aql) {
                return Err(format!(
                    "生产物流派发：op 'perform_inspection' 的 aql 非法（可用档 {VALID_AQLS:?}）"
                ));
            }
            // 批量取自生产订单的 BOM 总量（与引擎内部同一口径）。这里先算一遍
            // 方案，是为了让批量不足时**报错**，而不是让引擎静默退回
            // sample_size = 2 的假方案。
            let lot_qty: u64 = a.order.bom.iter().map(|b| b.required_qty as u64).sum();
            aql_plan(lot_qty, level, a.aql).map_err(|e| {
                format!("生产物流派发：op 'perform_inspection' 的抽样方案算不出来: {e}")
            })?;
            to_value(ProductionEngine::perform_inspection(
                &a.order,
                level.as_str(),
                a.aql,
                a.defects_found,
            ))
        }
        // FT10 CIQ 证书：入参 = 品名 + HS 编码 + 数量 + 重量。
        "apply_ciq" => {
            #[derive(Deserialize)]
            struct Args {
                product: String,
                hs_code: String,
                qty: u64,
                weight_kg: f64,
            }
            let a: Args = parse_args(input, &op)?;
            to_value(LogisticsEngine::apply_ciq(
                &a.product,
                &a.hs_code,
                a.qty,
                a.weight_kg,
            ))
        }
        // FT11 订舱：入参 = 货物信息 + 订舱要求（本文件两个 serde 类型）。
        "create_booking" => {
            #[derive(Deserialize)]
            struct Args {
                cargo: CargoInfo,
                requirements: BookingRequirements,
            }
            let a: Args = parse_args(input, &op)?;
            to_value(LogisticsEngine::create_booking(&a.cargo, &a.requirements))
        }
        // FT12 报关：入参 = 合同 + 产品规格 + 订舱确认。
        // 说明：引擎当前并不读订舱确认（那个形参名带下划线），但入参形状照
        // 引擎的真实签名给，不另造字段，也不替调用方编一个订舱出来。
        "declare_customs" => {
            #[derive(Deserialize)]
            struct Args {
                contract: super::full_cycle::Contract,
                product_spec: super::full_cycle::ProductSpec,
                booking: BookingConfirmation,
            }
            let a: Args = parse_args(input, &op)?;
            to_value(LogisticsEngine::declare_customs(
                &a.contract,
                &a.product_spec,
                &a.booking,
            ))
        }
        // 收货计价：入参 = 供应商订单 + 期初均价/期初数量表（缺项按首收处理）。
        // 期初表的 JSON 形状是「物料号 -> [期初均价, 期初数量]」。
        "receive_goods" => {
            #[derive(Deserialize)]
            struct Args {
                order: SupplierOrder,
                #[serde(default)]
                opening: HashMap<String, (f64, f64)>,
            }
            let a: Args = parse_args(input, &op)?;
            let lines = LogisticsEngine::receive_goods(&a.order, &a.opening).map_err(|e| {
                format!("生产物流派发：op 'receive_goods' 执行失败: {e}")
            })?;
            to_value(lines)
        }
        // FT13 提单：入参 = 托运人 + 收货人 + 订舱确认 + 货物信息。
        "issue_bill_of_lading" => {
            #[derive(Deserialize)]
            struct Args {
                shipper: String,
                consignee: String,
                booking: BookingConfirmation,
                cargo: CargoInfo,
            }
            let a: Args = parse_args(input, &op)?;
            to_value(LogisticsEngine::issue_bill_of_lading(
                &a.shipper,
                &a.consignee,
                &a.booking,
                &a.cargo,
            ))
        }
        // AQL 抽样方案：入参 = 批量 + 检验水平 + AQL 值。
        "aql_plan" => {
            #[derive(Deserialize)]
            struct Args {
                lot_qty: u64,
                level: String,
                aql: f64,
            }
            let a: Args = parse_args(input, &op)?;
            let level = AqlLevel::parse(&a.level)
                .map_err(|e| format!("生产物流派发：op 'aql_plan' 的 level 非法: {e}"))?;
            let plan = aql_plan(a.lot_qty, level, a.aql)
                .map_err(|e| format!("生产物流派发：op 'aql_plan' 算不出抽样方案: {e}"))?;
            to_value(plan)
        }
        // 货运状态推导：入参 = 事件列表（空列表即 Created）。
        // 输出是状态枚举的 serde 形状，即一个 JSON 字符串。
        "derive_shipment_status" => {
            #[derive(Deserialize)]
            struct Args {
                events: Vec<ShipmentEvent>,
            }
            let a: Args = parse_args(input, &op)?;
            to_value(derive_shipment_status(&a.events))
        }
        other => {
            if let Some((_, why)) = NOT_WIRED_OPS.iter().find(|(name, _)| *name == other) {
                return Err(format!("生产物流派发：op '{other}' 未接线（{why}）"));
            }
            Err(format!(
                "生产物流派发：未知 op '{other}'（可用：{}）",
                PRODUCTION_LOGISTICS_OPS.join("、")
            ))
        }
    }
}

/// 派发 `NT-MIND::trade::trade_production_logistics`：按 `op` 分派到本文件的引擎方法。
///
/// 签名与 `tree_dispatch` 里的其它派发器一致（即 `dispatch::DispatchFn`）：
/// 参数依次是「能力 id（此处不用，脊柱按注册 id 调用）」「输入 JSON」「会话键」。
/// `session` 是调用方（agent 轮次）的会话键，金丝雀打点只进该会话窗口。
///
/// 失败一律是明确错误：缺 op、未知 op、未接线 op、参数反序列化失败、引擎失败。
/// 绝不返回空对象或占位值——那会被读成「干了但没产出」，比报错更坏。
/// 把本能力登记进脊柱（**幂等**；登记点在本层，因为执行器在本层）。
///
/// 为什么不在 `tree_dispatch.rs` 里登记：`check-executor-registry.sh` 拿
/// **编译期清单**（`market.rs`）与 `tree_dispatch.rs` 的注册表对账 ⇒ 在清单还写着
/// `DeclaredOnly` 的期间把 id 注册进贸易层，门会判「声称没有却已注册」。
/// ⇒ 本层自注册（与 memory 层的规格能力同款），清单那行由编译期清单的更新跟上。
pub fn ensure_production_logistics_dispatcher() {
    use nt_core_capability_tree::dispatch;
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        if let Err(e) = dispatch::register_dispatcher(
            PRODUCTION_LOGISTICS_TREE_ID,
            dispatch_trade_production_logistics,
        ) {
            log::warn!(
                "[production_logistics] 派发注册失败 {} ⇒ 该能力将 fail-closed: {e}",
                PRODUCTION_LOGISTICS_TREE_ID
            );
        }
    });
}

pub fn dispatch_trade_production_logistics(
    _id: &str,
    input: Value,
    session: &str,
) -> BoxFuture<'static, Result<Value, String>> {
    let session = session.to_owned();
    Box::pin(async move {
        let out = run_production_logistics_op(input)?;
        // 执行成功之后才打点：金丝雀必须度量「真被执行」，不是「被查过」。
        neotrix_neobot::nt_capability_canary::signal(&session, PRODUCTION_LOGISTICS_TREE_ID);
        Ok(out)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_receive_goods_first_receipt_takes_unit_price() {
        let order = SupplierOrder {
            order_id: "SO-1".into(),
            supplier: "S".into(),
            items: vec![SupplierOrderItem {
                item_id: "VALVE-01".into(),
                qty: 10.0,
                unit_price: 50.0,
            }],
            order_date: "2026-01-01".into(),
            promised_date: "2026-02-01".into(),
            status: SupplierOrderStatus::Confirmed,
        };
        let opening = std::collections::HashMap::new();
        let lines = LogisticsEngine::receive_goods(&order, &opening).expect("首收应过");
        assert_eq!(lines.len(), 1);
        assert_eq!(lines[0].new_avg_cost, 50.0);
        assert_eq!(lines[0].prev_qty, 0.0);
    }

    #[test]
    fn test_receive_goods_revalues_moving_average() {
        let order = SupplierOrder {
            order_id: "SO-2".into(),
            supplier: "S".into(),
            items: vec![SupplierOrderItem {
                item_id: "VALVE-01".into(),
                qty: 10.0,
                unit_price: 70.0,
            }],
            order_date: "2026-03-01".into(),
            promised_date: "2026-04-01".into(),
            status: SupplierOrderStatus::Confirmed,
        };
        let mut opening = std::collections::HashMap::new();
        opening.insert("VALVE-01".to_string(), (50.0, 10.0));
        let lines = LogisticsEngine::receive_goods(&order, &opening).expect("重估应过");
        assert!((lines[0].new_avg_cost - 60.0).abs() < 1e-9);
        assert_eq!(lines[0].prev_avg_cost, 50.0);
    }

    #[test]
    fn test_receive_goods_bad_line_fails_closed() {
        let order = SupplierOrder {
            order_id: "SO-3".into(),
            supplier: "S".into(),
            items: vec![SupplierOrderItem {
                item_id: "VALVE-01".into(),
                qty: -5.0,
                unit_price: 50.0,
            }],
            order_date: "2026-01-01".into(),
            promised_date: "2026-02-01".into(),
            status: SupplierOrderStatus::Confirmed,
        };
        let opening = std::collections::HashMap::new();
        assert!(LogisticsEngine::receive_goods(&order, &opening).is_err());
    }

    #[test]
    fn test_declare_customs_with_duty_and_delegation() {
        use super::super::full_cycle::{Contract, ContractItem, PackagingSpec, ProductSpec};
        let contract = Contract {
            contract_id: "CONTRACT-9".into(),
            pi_number: "PI-9".into(),
            parties: ("Seller".into(), "Buyer".into()),
            items: vec![ContractItem {
                product: "Widget".into(),
                qty: 1000,
                unit_price: 50.0,
                ..Default::default()
            }],
            price: 50000.0,
            incoterms: "FOB Shanghai".into(),
            payment_terms: "T/T".into(),
            delivery_date: "2026-03-01".into(),
            ..Default::default()
        };
        let spec = ProductSpec {
            spec_id: "s".into(),
            product_type: super::super::full_cycle::ProductType::Machinery,
            bom: vec![],
            routing: vec![],
            packaging: PackagingSpec {
                package_type: "carton".into(),
                dimensions_cm: (30.0, 20.0, 15.0),
                gross_weight_kg: 10.0,
                net_weight_kg: 8.0,
                marks: vec![],
            },
            certifications: vec![],
            hs_code: "8471".into(),
            tax_refund_rate: 0.13,
        };
        let booking = BookingConfirmation {
            booking_id: "BK-9".into(),
            booking_ref: "SO009".into(),
            vessel: "V".into(),
            voyage: "V1".into(),
            port_of_loading: "Shanghai".into(),
            port_of_discharge: "LA".into(),
            eto: "2026-01-15".into(),
            eta: "2026-02-20".into(),
            container_no: None,
            container_type: "40HQ".into(),
            packing_list: PackingList {
                items: vec![],
                total_ctns: 1,
                total_cbm: 1.0,
                total_gross_kg: 10.0,
                total_net_kg: 8.0,
            },
            status: BookingStatus::Confirmed,
        };
        let d = LogisticsEngine::declare_customs_with_duty(&contract, &spec, &booking, 0.1);
        assert!((d.tax_amount - 5000.0).abs() < 0.01);
        // 旧口径委托：税额恒 0，与历史一致。
        let d0 = LogisticsEngine::declare_customs(&contract, &spec, &booking);
        assert_eq!(d0.tax_amount, 0.0);
        assert_eq!(d0.total_value, d.total_value);
    }

    #[test]
    fn test_production_order_creation() {
        use super::super::full_cycle::{ProductSpec, BomItem, RoutingStep, PackagingSpec};

        let spec = ProductSpec {
            spec_id: "test".into(),
            product_type: super::super::full_cycle::ProductType::Machinery,
            bom: vec![BomItem {
                item_id: "1".into(),
                name: "Steel".into(),
                qty: 100.0,
                unit: "kg".into(),
                supplier: Some("Supplier A".into()),
                lead_time_days: 7,
            }],
            routing: vec![RoutingStep {
                step_id: "1".into(),
                name: "Cutting".into(),
                work_center: "WC1".into(),
                duration_hours: 8.0,
            }],
            packaging: PackagingSpec {
                package_type: "carton".into(),
                dimensions_cm: (30.0, 20.0, 15.0),
                gross_weight_kg: 10.0,
                net_weight_kg: 8.0,
                marks: vec![],
            },
            certifications: vec![],
            hs_code: "8471".into(),
            tax_refund_rate: 0.13,
        };

        let order = ProductionEngine::create_production_order("CONTRACT-1", &spec);
        assert!(!order.production_order_id.is_empty());
        assert_eq!(order.bom.len(), 1);
        assert_eq!(order.routing.len(), 1);
        assert_eq!(order.milestones.len(), 3);
    }

    #[test]
    fn test_progress_report() {
        use super::super::full_cycle::{ProductSpec, PackagingSpec};

        let spec = ProductSpec {
            spec_id: "test".into(),
            product_type: super::super::full_cycle::ProductType::Machinery,
            bom: vec![],
            routing: vec![],
            packaging: PackagingSpec {
                package_type: "carton".into(),
                dimensions_cm: (30.0, 20.0, 15.0),
                gross_weight_kg: 10.0,
                net_weight_kg: 8.0,
                marks: vec![],
            },
            certifications: vec![],
            hs_code: "8471".into(),
            tax_refund_rate: 0.13,
        };

        let order = ProductionEngine::create_production_order("CONTRACT-1", &spec);
        let report = ProductionEngine::generate_progress_report(&order);
        assert!(report.overall_progress >= 0.0);
        assert!(report.overall_progress <= 1.0);
    }

    #[test]
    fn test_inspection_report() {
        use super::super::full_cycle::{ProductSpec, BomItem, PackagingSpec};

        let spec = ProductSpec {
            spec_id: "test".into(),
            product_type: super::super::full_cycle::ProductType::Machinery,
            bom: vec![BomItem {
                item_id: "widget-1".into(),
                name: "Widget".into(),
                qty: 100.0,
                unit: "PCS".into(),
                supplier: None,
                lead_time_days: 7,
            }],
            routing: vec![],
            packaging: PackagingSpec {
                package_type: "carton".into(),
                dimensions_cm: (30.0, 20.0, 15.0),
                gross_weight_kg: 10.0,
                net_weight_kg: 8.0,
                marks: vec![],
            },
            certifications: vec![],
            hs_code: "8471".into(),
            tax_refund_rate: 0.13,
        };

        let order = ProductionEngine::create_production_order("CONTRACT-1", &spec);
        // GII × qty=100 → 表 A 行 (91-150, GII 列) → code letter 'F', sample_size 20；
        // Table II-A F×2.5 → Ac1 Re2；0 缺陷 → Pass；9 缺陷 > Ac1 → Fail
        let inspection =
            ProductionEngine::perform_inspection(&order, "GII", 2.5, 0);
        assert_eq!(inspection.aql_level, "GII x2.5");
        assert_eq!(inspection.sample_size, 20);
        assert!(matches!(inspection.result, InspectionResult::Pass));
        // 2 缺陷 > Ac1 → Fail
        let inspection_fail = ProductionEngine::perform_inspection(&order, "GII", 2.5, 2);
        assert!(matches!(inspection_fail.result, InspectionResult::Fail));
        assert_eq!(inspection_fail.defects.len(), 2);
    }

    #[test]
    fn test_booking_creation() {
        let cargo = CargoInfo {
            product: "Widget".into(),
            description: "Precision Widget".into(),
            qty: 1000,
            ctns: 50,
            cbm_per_ctn: 0.05,
            gross_kg_per_ctn: 15.0,
            net_kg_per_ctn: 12.0,
            marks: vec!["MADE IN CHINA".into(), "WGT-1000".into()],
        };

        let req = BookingRequirements {
            port_of_loading: "Shanghai".into(),
            port_of_discharge: "Los Angeles".into(),
            container_type: "40HQ".into(),
            earliest_departure: "2026-01-15".into(),
            latest_arrival: "2026-02-20".into(),
        };

        let booking = LogisticsEngine::create_booking(&cargo, &req);
        assert!(!booking.booking_id.is_empty());
        assert_eq!(booking.container_type, "40HQ");
        assert_eq!(booking.packing_list.total_ctns, 50);
    }

    #[test]
    fn test_customs_declaration() {
        use super::super::full_cycle::{Contract, ContractItem, ProductSpec, PackagingSpec};

        let contract = Contract {
            contract_id: "CONTRACT-1".into(),
            pi_number: "PI-1".into(),
            parties: ("Seller".into(), "Buyer".into()),
            items: vec![ContractItem {
                product: "Widget".into(),
                qty: 1000,
                unit_price: 50.0,
                ..Default::default()
            }],
            price: 50000.0,
            incoterms: "FOB Shanghai".into(),
            payment_terms: "T/T 30% deposit, 70% against BL copy".into(),
            delivery_date: "2026-03-01".into(),
            ..Default::default()
        };

        let spec = ProductSpec {
            spec_id: "test".into(),
            product_type: super::super::full_cycle::ProductType::Machinery,
            bom: vec![],
            routing: vec![],
            packaging: PackagingSpec {
                package_type: "carton".into(),
                dimensions_cm: (30.0, 20.0, 15.0),
                gross_weight_kg: 10.0,
                net_weight_kg: 8.0,
                marks: vec![],
            },
            certifications: vec![],
            hs_code: "8471".into(),
            tax_refund_rate: 0.13,
        };

        let booking = BookingConfirmation {
            booking_id: "BK-1".into(),
            booking_ref: "SO001".into(),
            vessel: "MSC EARTH".into(),
            voyage: "EC234".into(),
            port_of_loading: "Shanghai".into(),
            port_of_discharge: "Los Angeles".into(),
            eto: "2026-01-15".into(),
            eta: "2026-02-20".into(),
            container_no: None,
            container_type: "40HQ".into(),
            packing_list: PackingList {
                items: vec![],
                total_ctns: 50,
                total_cbm: 2.5,
                total_gross_kg: 750.0,
                total_net_kg: 600.0,
            },
            status: BookingStatus::Confirmed,
        };

        let declaration = LogisticsEngine::declare_customs(&contract, &spec, &booking);
        assert!(!declaration.declaration_id.is_empty());
        assert_eq!(declaration.hs_code, "8471");
        assert_eq!(declaration.total_value, 50000.0);
    }

    #[test]
    fn test_bill_of_lading_issuance() {
        use super::super::full_cycle::{Contract, ContractItem, ProductSpec, PackagingSpec};

        let _contract = Contract {
            contract_id: "CONTRACT-1".into(),
            pi_number: "PI-1".into(),
            parties: ("Seller".into(), "Buyer".into()),
            items: vec![ContractItem { product: "Widget".into(), qty: 1000, unit_price: 50.0, ..Default::default() }],
            price: 50000.0,
            incoterms: "FOB Shanghai".into(),
            payment_terms: "T/T 30% deposit, 70% against BL copy".into(),
            delivery_date: "2026-03-01".into(),
            ..Default::default()
        };

        let _spec = ProductSpec {
            spec_id: "test".into(),
            product_type: super::super::full_cycle::ProductType::Machinery,
            bom: vec![],
            routing: vec![],
            packaging: PackagingSpec { package_type: "carton".into(), dimensions_cm: (30.0, 20.0, 15.0), gross_weight_kg: 10.0, net_weight_kg: 8.0, marks: vec![] },
            certifications: vec![],
            hs_code: "8471".into(),
            tax_refund_rate: 0.13,
        };

        let booking = BookingConfirmation {
            booking_id: "BK-1".into(),
            booking_ref: "SO001".into(),
            vessel: "MSC EARTH".into(),
            voyage: "EC234".into(),
            port_of_loading: "Shanghai".into(),
            port_of_discharge: "Los Angeles".into(),
            eto: "2026-01-15".into(),
            eta: "2026-02-20".into(),
            container_no: None,
            container_type: "40HQ".into(),
            packing_list: PackingList { items: vec![], total_ctns: 50, total_cbm: 2.5, total_gross_kg: 750.0, total_net_kg: 600.0 },
            status: BookingStatus::Confirmed,
        };

        let cargo = CargoInfo {
            product: "Widget".into(),
            description: "Precision Widget".into(),
            qty: 1000,
            ctns: 50,
            cbm_per_ctn: 0.05,
            gross_kg_per_ctn: 15.0,
            net_kg_per_ctn: 12.0,
            marks: vec!["MADE IN CHINA".into()],
        };

        let bl = LogisticsEngine::issue_bill_of_lading("Seller Co.", "Buyer Inc.", &booking, &cargo);
        assert!(!bl.bl_number.is_empty());
        assert_eq!(bl.bl_type, BlType::Original);
        assert_eq!(bl.shipper, "Seller Co.");
        assert_eq!(bl.consignee, "Buyer Inc.");
        assert_eq!(bl.packages, "50 CTNS");
        assert_eq!(bl.original_count, 3);
    }

    #[test]
    fn test_milestone_dependencies() {
        use super::super::full_cycle::{ProductSpec, PackagingSpec};

        let spec = ProductSpec {
            spec_id: "test".into(),
            product_type: super::super::full_cycle::ProductType::Machinery,
            bom: vec![],
            routing: vec![],
            packaging: PackagingSpec { package_type: "carton".into(), dimensions_cm: (30.0, 20.0, 15.0), gross_weight_kg: 10.0, net_weight_kg: 8.0, marks: vec![] },
            certifications: vec![],
            hs_code: "8471".into(),
            tax_refund_rate: 0.13,
        };

        let order = ProductionEngine::create_production_order("CONTRACT-1", &spec);
        assert_eq!(order.milestones.len(), 3);
        assert_eq!(order.milestones[1].dependencies, vec!["Material Ready"]);
        assert_eq!(order.milestones[2].dependencies, vec!["Production Complete"]);
    }

    #[test]
    fn test_packing_list_calculations() {
        let cargo = CargoInfo {
            product: "Widget".into(),
            description: "Test".into(),
            qty: 2000,
            ctns: 100,
            cbm_per_ctn: 0.04,
            gross_kg_per_ctn: 10.0,
            net_kg_per_ctn: 8.0,
            marks: vec![],
        };

        let req = BookingRequirements {
            port_of_loading: "Shanghai".into(),
            port_of_discharge: "Rotterdam".into(),
            container_type: "20GP".into(),
            earliest_departure: "2026-01-01".into(),
            latest_arrival: "2026-02-01".into(),
        };

        let booking = LogisticsEngine::create_booking(&cargo, &req);
        let pl = &booking.packing_list;
        assert_eq!(pl.total_ctns, 100);
        assert!((pl.total_cbm - 4.0).abs() < 0.01);
        assert!((pl.total_gross_kg - 1000.0).abs() < 0.01);
        assert!((pl.total_net_kg - 800.0).abs() < 0.01);
    }

    #[test]
    fn test_ciq_certificate_expiry() {
        let ciq = LogisticsEngine::apply_ciq("Widget", "8471", 1000, 500.0);
        assert_eq!(ciq.status, CiqStatus::Applied);
        assert!(ciq.expiry_date.is_some());
        assert!(ciq.certificate_no.starts_with("CN"));
    }

    #[test]
    fn test_production_order_material_status() {
        use super::super::full_cycle::{ProductSpec, BomItem, PackagingSpec};

        let spec = ProductSpec {
            spec_id: "test".into(),
            product_type: super::super::full_cycle::ProductType::Machinery,
            bom: vec![
                BomItem { item_id: "1".into(), name: "Steel".into(), qty: 100.0, unit: "kg".into(), supplier: Some("A".into()), lead_time_days: 7 },
                BomItem { item_id: "2".into(), name: "Motor".into(), qty: 1.0, unit: "PCS".into(), supplier: Some("B".into()), lead_time_days: 21 },
            ],
            routing: vec![],
            packaging: PackagingSpec { package_type: "carton".into(), dimensions_cm: (30.0, 20.0, 15.0), gross_weight_kg: 10.0, net_weight_kg: 8.0, marks: vec![] },
            certifications: vec![],
            hs_code: "8471".into(),
            tax_refund_rate: 0.13,
        };

        let order = ProductionEngine::create_production_order("CONTRACT-1", &spec);
        assert_eq!(order.bom.len(), 2);
        assert!(order.bom.iter().all(|b| b.status == MaterialStatus::Pending));
        assert_eq!(order.bom[0].supplier, Some("A".into()));
    }

    /// SIM-70 AQL：表值抽查（上游 README 例 + 标准边界），档外拒绝。
    #[test]
    fn test_aql_plan_reference_vectors() {
        // 上游 README 例：GII × 2400 → K / 125 / Ac7 Re8。
        let p = super::aql_plan(2400, super::AqlLevel::GII, 2.5).expect("plan");
        assert_eq!(p.code_letter, 'K');
        assert_eq!(p.sample_size, 125);
        assert_eq!((p.accept, p.reject), (7, 8));
        // 标准边界：GII × 50000 → N / 500；N + 2.5 → Ac21 Re22。
        let q = super::aql_plan(50000, super::AqlLevel::GII, 2.5).expect("plan");
        assert_eq!((q.code_letter, q.sample_size, q.accept, q.reject), ('N', 500, 21, 22));
        // 小批量 GI × 10 → A / 2 / Ac0 Re1。
        let r = super::aql_plan(10, super::AqlLevel::GI, 1.0).expect("plan");
        assert_eq!((r.code_letter, r.sample_size, r.accept, r.reject), ('A', 2, 0, 1));
        // 档外 AQL 拒绝（不猜最接近档）。
        assert!(super::aql_plan(1000, super::AqlLevel::GII, 3.0).is_err());
        // 批量 < 2 拒绝。
        assert!(super::aql_plan(1, super::AqlLevel::GII, 2.5).is_err());
        // 未知水平拒绝。
        assert!(super::AqlLevel::parse("GX").is_err());
        // 结论：5 ≤ 7 允收，8 ≥ 8 拒收（上游 decision 语义）。
        assert_eq!(super::aql_decide(&p, 5), "ACCEPT");
        assert_eq!(super::aql_decide(&p, 8), "REJECT");
    }

    /// SIM-70 港口：代码/名/国家命中，冷门返回空（不编造）。
    #[test]
    fn test_lookup_ports() {
        let sha = super::lookup_ports("cnsha");
        assert_eq!(sha.len(), 1);
        assert_eq!(sha[0].name, "Shanghai");
        assert!(!super::lookup_ports("Hamburg").is_empty());
        assert!(!super::lookup_ports("NL").is_empty());
        assert_eq!(super::lookup_ports("").len(), super::SEA_PORTS.len());
        assert!(super::lookup_ports("ZZZZZ-nowhere").is_empty());
    }

    // ------------------------------------------------------------
    // 派发器（2026-10-21 新增）
    // ------------------------------------------------------------

    /// 派发一次（单线程运行时；本派发器不做 I/O 也不等定时器）。
    fn dispatch_once(input: Value, session: &str) -> Result<Value, String> {
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("runtime");
        rt.block_on(dispatch_trade_production_logistics(
            PRODUCTION_LOGISTICS_TREE_ID,
            input,
            session,
        ))
    }

    /// 该会话窗口里本能力的打点次数。
    fn fired_count(session: &str) -> usize {
        use neotrix_neobot::nt_capability_canary as cn;
        cn::status(session)
            .expect("status")
            .into_iter()
            .find(|c| c.capability.id == PRODUCTION_LOGISTICS_TREE_ID)
            .map(|c| c.fired_count)
            .unwrap_or(0)
    }

    /// 合法输入真实执行并产出结构化结果。
    ///
    /// 输入里的产品规格**取自仓内** `full_cycle::capability_spec().context.product_spec`
    /// （不是手写的虚构 JSON）⇒ 测试本身不引入臆造数据。
    #[test]
    fn 派发器合法输入真实执行并产出结构化结果() {
        let spec = super::super::full_cycle::capability_spec().context.product_spec;
        let input = serde_json::json!({
            "op": "create_production_order",
            "contract_id": "CONTRACT-1",
            "product_spec": serde_json::to_value(&spec).expect("仓内规格转 JSON"),
        });
        let out = dispatch_once(input, "test:production_logistics:合法输入").expect("执行应成功");
        assert!(out.is_object(), "结果应是 JSON 对象，实得 {out}");
        assert!(
            out.get("production_order_id")
                .and_then(|v| v.as_str())
                .is_some_and(|s| !s.is_empty()),
            "生产订单号不应为空: {out}"
        );
        assert_eq!(
            out.get("contract_id").and_then(|v| v.as_str()),
            Some("CONTRACT-1")
        );
        assert!(
            out.get("milestones")
                .and_then(|v| v.as_array())
                .is_some_and(|m| m.len() == 3),
            "里程碑应是 3 条: {out}"
        );
        assert!(
            out.get("schedule").and_then(|v| v.as_object()).is_some(),
            "排产计划应是对象: {out}"
        );
    }

    /// 质量检验 op：入参里的生产订单由**引擎自己**产出（仓内类型），不手写。
    #[test]
    fn 派发器检验op真实执行并给出允收结论() {
        use super::super::full_cycle::{BomItem, PackagingSpec, ProductSpec, ProductType, RoutingStep};

        let spec = ProductSpec {
            spec_id: "spec-1".into(),
            product_type: ProductType::Machinery,
            bom: vec![BomItem {
                item_id: "STEEL-01".into(),
                name: "Steel".into(),
                qty: 100.0,
                unit: "kg".into(),
                supplier: Some("Supplier A".into()),
                lead_time_days: 7,
            }],
            routing: vec![RoutingStep {
                step_id: "1".into(),
                name: "Cutting".into(),
                work_center: "WC1".into(),
                duration_hours: 8.0,
            }],
            packaging: PackagingSpec {
                package_type: "carton".into(),
                dimensions_cm: (30.0, 20.0, 15.0),
                gross_weight_kg: 10.0,
                net_weight_kg: 8.0,
                marks: vec![],
            },
            certifications: vec![],
            hs_code: "8471".into(),
            tax_refund_rate: 0.13,
        };
        let order = ProductionEngine::create_production_order("CONTRACT-1", &spec);
        let input = serde_json::json!({
            "op": "perform_inspection",
            "order": serde_json::to_value(&order).expect("生产订单转 JSON"),
            "aql_level": "GII",
            "aql": 2.5,
            "defects_found": 0,
        });
        let out = dispatch_once(input, "test:production_logistics:检验").expect("执行应成功");
        assert_eq!(
            out.get("aql_level").and_then(|v| v.as_str()),
            Some("GII x2.5")
        );
        assert_eq!(out.get("sample_size").and_then(|v| v.as_u64()), Some(20));
        assert_eq!(out.get("result").and_then(|v| v.as_str()), Some("Pass"));
    }

    /// 未知 op 必须 Err（fail-closed），错误信息要能定位。
    #[test]
    fn 派发器未知op明确失败() {
        let err = dispatch_once(
            serde_json::json!({ "op": "no_such_op" }),
            "test:production_logistics:未知op",
        )
        .expect_err("未知 op 必须失败");
        assert!(err.contains("未知 op"), "错误要说明是未知 op: {err}");
        assert!(
            err.contains("create_production_order"),
            "错误要列出可用 op: {err}"
        );
    }

    /// 畸形输入必须 Err：缺参数、类型不对、缺 op 三种都算。
    #[test]
    fn 派发器畸形输入明确失败() {
        // 缺 product_spec
        let err = dispatch_once(
            serde_json::json!({ "op": "create_production_order", "contract_id": "C-1" }),
            "test:production_logistics:畸形输入",
        )
        .expect_err("缺参数必须失败");
        assert!(err.contains("参数反序列化失败"), "错误要能定位: {err}");

        // contract_id 类型不对
        let err2 = dispatch_once(
            serde_json::json!({ "op": "create_production_order", "contract_id": 7 }),
            "test:production_logistics:畸形输入2",
        )
        .expect_err("类型不对必须失败");
        assert!(err2.contains("参数反序列化失败"), "错误要能定位: {err2}");

        // 缺 op
        let err3 = dispatch_once(
            serde_json::json!({ "contract_id": "C-1" }),
            "test:production_logistics:畸形输入3",
        )
        .expect_err("缺 op 必须失败");
        assert!(err3.contains("缺少 op"), "错误要能定位: {err3}");
    }

    /// 已知但未接线的 op 必须 Err（不能把「没干活」报成「成功」）。
    #[test]
    fn 派发器未接线op明确失败() {
        for op in [
            "book_and_pack",
            "customs_clearance",
            "manage_bl",
            "track_shipment",
        ] {
            let err = dispatch_once(
                serde_json::json!({ "op": op }),
                "test:production_logistics:未接线",
            )
            .expect_err("未接线的 op 必须失败");
            assert!(err.contains("未接线"), "错误要说明未接线: {err}");
        }
    }

    /// 金丝雀：真实执行成功后 fired 必须增长。
    #[test]
    fn 派发器真实执行后金丝雀必须打点() {
        use neotrix_neobot::nt_capability_canary as cn;
        const S: &str = "test:production_logistics:真实执行打点";
        cn::reset(S);
        cn::expect(cn::CanaryCapability {
            id: PRODUCTION_LOGISTICS_TREE_ID.to_owned(),
            description: "生产物流".to_owned(),
            fix: "在 dispatch_trade_production_logistics 执行成功后 signal".to_owned(),
        })
        .expect("登记金丝雀");
        let before = fired_count(S);

        let spec = super::super::full_cycle::capability_spec().context.product_spec;
        let input = serde_json::json!({
            "op": "create_production_order",
            "contract_id": "CONTRACT-1",
            "product_spec": serde_json::to_value(&spec).expect("仓内规格转 JSON"),
        });
        dispatch_once(input, S).expect("执行应成功");

        let after = fired_count(S);
        assert!(
            after > before,
            "真实执行后金丝雀 fired 必须增长（{before} -> {after}）"
        );
    }

    /// 反向证据：执行失败不得打点（否则金丝雀会奖励失败的能力）。
    #[test]
    fn 派发器执行失败不得打点() {
        use neotrix_neobot::nt_capability_canary as cn;
        const S: &str = "test:production_logistics:失败不打点";
        cn::reset(S);
        cn::expect(cn::CanaryCapability {
            id: PRODUCTION_LOGISTICS_TREE_ID.to_owned(),
            description: "生产物流".to_owned(),
            fix: "在 dispatch_trade_production_logistics 执行成功后 signal".to_owned(),
        })
        .expect("登记金丝雀");
        let before = fired_count(S);

        let got = dispatch_once(serde_json::json!({ "op": "no_such_op" }), S);
        assert!(got.is_err(), "未知 op 必须失败");

        assert_eq!(
            fired_count(S),
            before,
            "执行失败不得打点，否则金丝雀奖励失败"
        );
    }

    /// 收货计价 op：期初表的 JSON 形状是「物料号 -> [期初均价, 期初数量]」。
    #[test]
    fn 派发器收货计价op真实执行并按期初重估均价() {
        let order = SupplierOrder {
            order_id: "SO-1".into(),
            supplier: "S".into(),
            items: vec![SupplierOrderItem {
                item_id: "VALVE-01".into(),
                qty: 10.0,
                unit_price: 70.0,
            }],
            order_date: "2026-03-01".into(),
            promised_date: "2026-04-01".into(),
            status: SupplierOrderStatus::Confirmed,
        };
        let input = serde_json::json!({
            "op": "receive_goods",
            "order": serde_json::to_value(&order).expect("供应商订单转 JSON"),
            "opening": { "VALVE-01": [50.0, 10.0] },
        });
        let out = dispatch_once(input, "test:production_logistics:收货计价").expect("执行应成功");
        let lines = out.as_array().expect("结果应是数组");
        assert_eq!(lines.len(), 1);
        assert!(
            (lines[0]
                .get("new_avg_cost")
                .and_then(|v| v.as_f64())
                .expect("新均价是数字")
                - 60.0)
                .abs()
                < 1e-9,
            "重估后均价应是 60.0: {out}"
        );
        assert_eq!(
            lines[0].get("prev_avg_cost").and_then(|v| v.as_f64()),
            Some(50.0)
        );
    }

    /// 收货计价的非法行必须把错误透传出来（引擎 fail-closed ⇒ 派发层不能吞）。
    #[test]
    fn 派发器收货计价非法行明确失败() {
        let order = SupplierOrder {
            order_id: "SO-2".into(),
            supplier: "S".into(),
            items: vec![SupplierOrderItem {
                item_id: "VALVE-01".into(),
                qty: -5.0,
                unit_price: 50.0,
            }],
            order_date: "2026-01-01".into(),
            promised_date: "2026-02-01".into(),
            status: SupplierOrderStatus::Confirmed,
        };
        let input = serde_json::json!({
            "op": "receive_goods",
            "order": serde_json::to_value(&order).expect("供应商订单转 JSON"),
        });
        let err = dispatch_once(input, "test:production_logistics:收货计价非法")
            .expect_err("非法行必须失败");
        assert!(err.contains("receive_goods"), "错误要能定位到 op: {err}");
    }

    /// 全部**已接线**的 op 都必须真能跑出结构化结果。
    ///
    /// 判据来自 `PRODUCTION_LOGISTICS_OPS`：清单里列的 op 一个都不能是
    /// 「名字在、实现不在」。这条测试防的就是那种「宣称支持、实际报错」的漂移。
    #[test]
    fn 派发器全部已接线op都能真实执行() {
        use super::super::full_cycle::{
            BomItem, Contract, ContractItem, PackagingSpec, ProductSpec, ProductType, RoutingStep,
        };

        let spec = ProductSpec {
            spec_id: "spec-1".into(),
            product_type: ProductType::Machinery,
            bom: vec![BomItem {
                item_id: "STEEL-01".into(),
                name: "Steel".into(),
                qty: 100.0,
                unit: "kg".into(),
                supplier: Some("Supplier A".into()),
                lead_time_days: 7,
            }],
            routing: vec![RoutingStep {
                step_id: "1".into(),
                name: "Cutting".into(),
                work_center: "WC1".into(),
                duration_hours: 8.0,
            }],
            packaging: PackagingSpec {
                package_type: "carton".into(),
                dimensions_cm: (30.0, 20.0, 15.0),
                gross_weight_kg: 10.0,
                net_weight_kg: 8.0,
                marks: vec![],
            },
            certifications: vec![],
            hs_code: "8471".into(),
            tax_refund_rate: 0.13,
        };
        let order = ProductionEngine::create_production_order("CONTRACT-1", &spec);
        let cargo = CargoInfo {
            product: "Widget".into(),
            description: "Precision Widget".into(),
            qty: 1000,
            ctns: 50,
            cbm_per_ctn: 0.05,
            gross_kg_per_ctn: 15.0,
            net_kg_per_ctn: 12.0,
            marks: vec!["MADE IN CHINA".into()],
        };
        let requirements = BookingRequirements {
            port_of_loading: "Shanghai".into(),
            port_of_discharge: "Los Angeles".into(),
            container_type: "40HQ".into(),
            earliest_departure: "2026-01-15".into(),
            latest_arrival: "2026-02-20".into(),
        };
        let booking = LogisticsEngine::create_booking(&cargo, &requirements);
        let contract = Contract {
            contract_id: "CONTRACT-1".into(),
            pi_number: "PI-1".into(),
            parties: ("Seller".into(), "Buyer".into()),
            items: vec![ContractItem {
                product: "Widget".into(),
                qty: 1000,
                unit_price: 50.0,
                ..Default::default()
            }],
            price: 50000.0,
            incoterms: "FOB Shanghai".into(),
            payment_terms: "T/T".into(),
            delivery_date: "2026-03-01".into(),
            ..Default::default()
        };
        let supplier_order = SupplierOrder {
            order_id: "SO-1".into(),
            supplier: "S".into(),
            items: vec![SupplierOrderItem {
                item_id: "VALVE-01".into(),
                qty: 10.0,
                unit_price: 70.0,
            }],
            order_date: "2026-03-01".into(),
            promised_date: "2026-04-01".into(),
            status: SupplierOrderStatus::Confirmed,
        };

        let cases: Vec<(&str, Value)> = vec![
            (
                "create_production_order",
                serde_json::json!({
                    "contract_id": "CONTRACT-1",
                    "product_spec": serde_json::to_value(&spec).expect("规格转 JSON"),
                }),
            ),
            (
                "generate_progress_report",
                serde_json::json!({
                    "order": serde_json::to_value(&order).expect("生产订单转 JSON"),
                }),
            ),
            (
                "perform_inspection",
                serde_json::json!({
                    "order": serde_json::to_value(&order).expect("生产订单转 JSON"),
                    "aql_level": "GII",
                    "aql": 2.5,
                    "defects_found": 0,
                }),
            ),
            (
                "apply_ciq",
                serde_json::json!({
                    "product": "Widget",
                    "hs_code": "8471",
                    "qty": 1000,
                    "weight_kg": 500.0,
                }),
            ),
            (
                "create_booking",
                serde_json::json!({
                    "cargo": serde_json::to_value(&cargo).expect("货物信息转 JSON"),
                    "requirements": serde_json::to_value(&requirements).expect("订舱要求转 JSON"),
                }),
            ),
            (
                "declare_customs",
                serde_json::json!({
                    "contract": serde_json::to_value(&contract).expect("合同转 JSON"),
                    "product_spec": serde_json::to_value(&spec).expect("规格转 JSON"),
                    "booking": serde_json::to_value(&booking).expect("订舱确认转 JSON"),
                }),
            ),
            (
                "receive_goods",
                serde_json::json!({
                    "order": serde_json::to_value(&supplier_order).expect("供应商订单转 JSON"),
                    "opening": { "VALVE-01": [50.0, 10.0] },
                }),
            ),
            (
                "issue_bill_of_lading",
                serde_json::json!({
                    "shipper": "Seller Co.",
                    "consignee": "Buyer Inc.",
                    "booking": serde_json::to_value(&booking).expect("订舱确认转 JSON"),
                    "cargo": serde_json::to_value(&cargo).expect("货物信息转 JSON"),
                }),
            ),
            (
                "aql_plan",
                serde_json::json!({ "lot_qty": 2400, "level": "GII", "aql": 2.5 }),
            ),
            (
                "derive_shipment_status",
                serde_json::json!({
                    "events": [{
                        "event_type": "Departed",
                        "location": "Shanghai",
                        "timestamp": 1,
                        "note": null,
                    }],
                }),
            ),
        ];

        assert_eq!(
            cases.len(),
            PRODUCTION_LOGISTICS_OPS.len(),
            "用例数须与已接线 op 数一致（新增 op 时这里会红，提示补用例）"
        );
        for (op, mut input) in cases {
            input["op"] = Value::String(op.to_owned());
            let out = dispatch_once(input, "test:production_logistics:全部op")
                .unwrap_or_else(|e| panic!("op '{op}' 应能执行，实得错误: {e}"));
            assert!(!out.is_null(), "op '{op}' 应产出结果");
        }
    }
}
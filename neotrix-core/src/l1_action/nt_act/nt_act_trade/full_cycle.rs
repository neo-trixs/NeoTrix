//! Foreign Trade Full-Cycle Keystone Skill Orchestrator
//!
//! 17-step standard process covering the complete export trade lifecycle:
//! Customer Acquisition → Quotation → Negotiation → Contract → Payment →
//! Production → Inspection → Logistics → Customs → Settlement → Tax Refund → Review
//!
//! # 本模块现在是**阶段骨架**，不是贸易引擎
//!
//! 上面这三行描述的是**意图**，不是现状。实测（2026-10-21，逐段读码）：
//! 17 个阶段的业务逻辑**全是注释占位** —— `execute_trade_full_cycle`
//! （本文件 `execute_trade_full_cycle_with_registry`）每段只做三件事：
//! 设 `current_phase`、查一次处理器注册表（`run_phase`）、调 `advance`；
//! 默认空注册表下返回值恒为空的 `TradeResult::default()`。
//! ⇒ 「能派发、能返回 200」**不等于**「该能力在做事」（金丝雀会把这记成「真被用过」）。
//!
//! | 阶段 | 本该由谁做 | 现状 |
//! |---|---|---|
//! | FT01 客户开发 / FT02 需求确认 / FT03 详细报价 | 报价谈判（trade_quote_negotiation） | 占位（注释里写了「uses …」，代码没调） |
//! | FT04 异议处理 | 报价谈判 | 占位 |
//! | FT05 合同评审签订 / FT06 收款 | 财务合规（trade_finance_compliance） | 占位（只有引擎方法，无顶层入口） |
//! | FT07 生产备料 / FT08 生产跟踪预警 | 生产物流（trade_production_logistics） | 占位 |
//! | FT09 质检放行 / FT10 检验认证 | 生产物流 | 占位 |
//! | FT11 订舱装箱单 / FT12 报关清关 / FT13 提单管理 | 生产物流 | 占位 ⇒ 引擎里那三个方法本身是**空占位**（无外部订舱/海关/提单系统）⇒ 即使接线也只会「什么都没干」 |
//! | FT14 尾款收款 / FT15 结算核销 / FT16 出口退税申报 | 财务合规 | 占位 |
//! | FT17 复盘经验吸收 | 本模块自身 | 占位 |
//!
//! **接线机制**：17 个阶段**每段都查一次处理器注册表**（`run_phase`）。
//! 2026-10-22 之前只查了 7 段（FT01/FT03/FT05/FT07/FT10/FT14/FT17），
//! 其余 **10 段根本不查处理器注册表** ⇒ 将来即便注册了处理器，那 10 段也永远不会执行。
//! 这 10 处已补齐（FT02/FT04/FT06/FT08/FT09/FT11/FT12/FT13/FT15/FT16），
//! 查询轨迹记在 `PhaseRegistry::queried_phases`（可数、可断言）。
//!
//! **但这只补了接线，没补业务逻辑**：上面那张「现状」表依旧成立 ——
//! 17 段的实逻辑仍全是注释占位；默认空注册表下各段只推进状态机，什么都不做。
//!
//! 补实现的顺序（每一步都可独立验证）：
//! ① 补齐那 10 处 `run_phase`（否则注册了也不执行）—— **已做（2026-10-22）**；
//! ② 再把已经有**真执行器**的能力接上：报价谈判（已接线）、生产物流（10 个 op 已接线）、
//!    财务合规（待接线）；
//! ③ 最后才是引擎侧本就要外部系统的那几段（FT11/FT12/FT13）—— 它们要么等外部系统，
//!    要么明确保持「诚实缺席」。
//!
//! 上架清单里这条的 `executability` 标 **`scaffold`**（= 有入口但是脚手架）是**准确的**，
//! 不要改成 `executable`：改了就是把上面这张表擦掉。
//!
//! 本文件是 KEYSTONE skill（跨域变革级），意图编排 3 个 Notable 子技能：
//! 1. trade_quote_negotiation — 报价谈判闭环 (FT01-FT04)
//! 2. trade_production_logistics — 生产物流闭环 (FT07-FT13)
//! 3. trade_finance_compliance — 财务合规闭环 (FT05-FT06, FT14-FT16)
//!
//! **这三个目前只在本文件的注释里被提到，代码里一次都没调用**（见上表）。

use nt_core_capability_tree::RegistryError;
use nt_core_capability_tree::{
    CapabilityNode, CapabilityTreeRegistry, Domain, NodeLayer,
};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

/// Foreign Trade Phase (FT01-FT17)
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TradePhase {
    // Phase 1: Customer Acquisition
    Ft01CustomerDevelopment,
    Ft02RequirementConfirmation,
    // Phase 2: Quotation & Negotiation
    Ft03DetailedQuotation,
    Ft04NegotiationObjectionHandling,
    // Phase 3: Contract & Payment
    Ft05ContractReviewSigning,
    Ft06PaymentCollection,
    // Phase 4: Production
    Ft07ProductionOrderMaterialPrep,
    Ft08ProductionTrackingAlerting,
    Ft09QualityInspectionRelease,
    // Phase 5: Logistics
    Ft10InspectionCertification,
    Ft11BookingPackingList,
    Ft12CustomsClearance,
    Ft13BillOfLadingManagement,
    // Phase 6: Settlement
    Ft14FinalPaymentCollection,
    Ft15SettlementVerification,
    Ft16TaxRefundDeclaration,
    // Phase 7: Review
    Ft17OrderReviewExperienceAbsorption,
}

impl TradePhase {
    pub fn all() -> Vec<TradePhase> {
        vec![
            TradePhase::Ft01CustomerDevelopment,
            TradePhase::Ft02RequirementConfirmation,
            TradePhase::Ft03DetailedQuotation,
            TradePhase::Ft04NegotiationObjectionHandling,
            TradePhase::Ft05ContractReviewSigning,
            TradePhase::Ft06PaymentCollection,
            TradePhase::Ft07ProductionOrderMaterialPrep,
            TradePhase::Ft08ProductionTrackingAlerting,
            TradePhase::Ft09QualityInspectionRelease,
            TradePhase::Ft10InspectionCertification,
            TradePhase::Ft11BookingPackingList,
            TradePhase::Ft12CustomsClearance,
            TradePhase::Ft13BillOfLadingManagement,
            TradePhase::Ft14FinalPaymentCollection,
            TradePhase::Ft15SettlementVerification,
            TradePhase::Ft16TaxRefundDeclaration,
            TradePhase::Ft17OrderReviewExperienceAbsorption,
        ]
    }

    pub fn phase_group(&self) -> TradePhaseGroup {
        match self {
            TradePhase::Ft01CustomerDevelopment | TradePhase::Ft02RequirementConfirmation => {
                TradePhaseGroup::CustomerAcquisition
            }
            TradePhase::Ft03DetailedQuotation | TradePhase::Ft04NegotiationObjectionHandling => {
                TradePhaseGroup::QuotationNegotiation
            }
            TradePhase::Ft05ContractReviewSigning | TradePhase::Ft06PaymentCollection => {
                TradePhaseGroup::ContractPayment
            }
            TradePhase::Ft07ProductionOrderMaterialPrep
            | TradePhase::Ft08ProductionTrackingAlerting
            | TradePhase::Ft09QualityInspectionRelease => TradePhaseGroup::Production,
            TradePhase::Ft10InspectionCertification
            | TradePhase::Ft11BookingPackingList
            | TradePhase::Ft12CustomsClearance
            | TradePhase::Ft13BillOfLadingManagement => TradePhaseGroup::Logistics,
            TradePhase::Ft14FinalPaymentCollection
            | TradePhase::Ft15SettlementVerification
            | TradePhase::Ft16TaxRefundDeclaration => TradePhaseGroup::Settlement,
            TradePhase::Ft17OrderReviewExperienceAbsorption => TradePhaseGroup::Review,
        }
    }

    pub fn to_str(&self) -> &'static str {
        match self {
            TradePhase::Ft01CustomerDevelopment => "FT01",
            TradePhase::Ft02RequirementConfirmation => "FT02",
            TradePhase::Ft03DetailedQuotation => "FT03",
            TradePhase::Ft04NegotiationObjectionHandling => "FT04",
            TradePhase::Ft05ContractReviewSigning => "FT05",
            TradePhase::Ft06PaymentCollection => "FT06",
            TradePhase::Ft07ProductionOrderMaterialPrep => "FT07",
            TradePhase::Ft08ProductionTrackingAlerting => "FT08",
            TradePhase::Ft09QualityInspectionRelease => "FT09",
            TradePhase::Ft10InspectionCertification => "FT10",
            TradePhase::Ft11BookingPackingList => "FT11",
            TradePhase::Ft12CustomsClearance => "FT12",
            TradePhase::Ft13BillOfLadingManagement => "FT13",
            TradePhase::Ft14FinalPaymentCollection => "FT14",
            TradePhase::Ft15SettlementVerification => "FT15",
            TradePhase::Ft16TaxRefundDeclaration => "FT16",
            TradePhase::Ft17OrderReviewExperienceAbsorption => "FT17",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TradePhaseGroup {
    CustomerAcquisition,
    QuotationNegotiation,
    ContractPayment,
    Production,
    Logistics,
    Settlement,
    Review,
}

/// Trade Context - Input to the capability
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeContext {
    pub buyer_profile: BuyerProfile,
    pub inquiry: InquiryDetail,
    pub product_spec: ProductSpec,
    pub company_policy: CompanyPolicy,
    pub market_env: MarketEnvironment,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BuyerProfile {
    pub buyer_id: String,
    pub company: String,
    pub country: String,
    pub industry: String,
    pub scale: String,
    pub decision_maker: Option<String>,
    pub contact: Option<String>,
    pub credit_score: Option<f64>,
    pub history_orders: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InquiryDetail {
    pub inquiry_id: String,
    pub product: String,
    pub specs: HashMap<String, String>,
    pub qty: u64,
    pub deadline: String,
    pub destination: String,
    pub intent_level: IntentLevel,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum IntentLevel {
    Low,
    Medium,
    High,
    Confirmed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProductSpec {
    pub spec_id: String,
    pub product_type: ProductType,
    pub bom: Vec<BomItem>,
    pub routing: Vec<RoutingStep>,
    pub packaging: PackagingSpec,
    pub certifications: Vec<String>,
    pub hs_code: String,
    pub tax_refund_rate: f64,
}

impl Default for ProductSpec {
    fn default() -> Self {
        Self {
            spec_id: String::new(),
            product_type: ProductType::Machinery,
            bom: Vec::new(),
            routing: Vec::new(),
            packaging: PackagingSpec::default(),
            certifications: Vec::new(),
            hs_code: String::new(),
            tax_refund_rate: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum ProductType {
    #[default]
    Machinery,
    Textile,
    Food,
    Chemical,
    Electronics,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BomItem {
    pub item_id: String,
    pub name: String,
    pub qty: f64,
    pub unit: String,
    pub supplier: Option<String>,
    pub lead_time_days: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RoutingStep {
    pub step_id: String,
    pub name: String,
    pub work_center: String,
    pub duration_hours: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct PackagingSpec {
    pub package_type: String,
    pub dimensions_cm: (f64, f64, f64),
    pub gross_weight_kg: f64,
    pub net_weight_kg: f64,
    pub marks: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompanyPolicy {
    pub payment_terms: Vec<String>,
    pub risk_control: RiskControl,
    pub authorization_matrix: HashMap<String, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskControl {
    pub max_credit_days: u32,
    pub min_deposit_ratio: f64,
    pub forbidden_countries: Vec<String>,
    pub forbidden_products: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MarketEnvironment {
    pub fx_rates: HashMap<String, f64>,
    pub freight_rates: HashMap<String, f64>,
    pub regulations: Vec<String>,
    pub shipping_lines: Vec<String>,
}

/// Trade Result - Output from the capability
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeResult {
    pub quotes: Vec<QuoteSheet>,
    pub negotiation_records: Vec<NegotiationRecord>,
    pub contracts: Vec<Contract>,
    pub production_schedule: Schedule,
    pub inspection_reports: Vec<InspectionReport>,
    pub logistics_docs: LogisticsDocSet,
    pub finance_docs: FinanceDocSet,
    pub risk_alerts: Vec<RiskAlert>,
    pub recommendations: Vec<ActionRecommendation>,
    pub lessons_learned: Vec<Lesson>,
    pub knowledge_updates: Vec<KnowledgeDelta>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QuoteSheet {
    pub quote_id: String,
    pub version: u32,
    pub incoterms: String,
    pub unit_price: f64,
    pub total: f64,
    pub currency: String,
    pub validity_days: u32,
    pub risk_flag: Option<String>,
}

/// 产品配置 (从逗号分隔的 key:value 解析)
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ProductConfig {
    pub exec_std: Option<String>,     // 执行标准
    pub pressure: Option<String>,     // 压力
    pub valve_body: Option<String>,   // 阀体
    pub valve_stem: Option<String>,   // 阀杆
    pub valve_plate: Option<String>,  // 阀板
    pub valve_seat: Option<String>,   // 阀座
    pub connection: Option<String>,   // 连接方式
    pub drive: Option<String>,        // 驱动方式
    pub color: Option<String>,        // 颜色
    pub material: Option<String>,     // 材质
    pub temperature: Option<String>,  // 温度
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Contract {
    pub contract_id: String,
    pub pi_number: String,
    pub parties: (String, String),
    pub items: Vec<ContractItem>,
    pub price: f64,
    pub incoterms: String,
    pub payment_terms: String,
    pub delivery_date: String,
    pub salesperson: Option<String>,      // 业务员
    pub country: Option<String>,          // 国家
    pub customer: Option<String>,         // 客户
    pub order_folder: Option<String>,     // 订单文件夹
    pub order_no: Option<String>,         // 订单号
    pub contract_date: Option<String>,    // 签订时间
    pub seller_name: Option<String>,      // 供方
    pub buyer_name: Option<String>,       // 需方
    pub shipping: Option<f64>,            // 运费
    pub has_packing: Option<String>,      // 包装费 √/X
    pub has_shipping: Option<String>,     // 运费 √/X
    pub has_tax: Option<String>,          // 税金 √/X
    pub exec_std: Option<String>,         // 执行标准
    pub packing_req: Option<String>,      // 包装要求
    pub other_req: Option<String>,        // 其它要求
    pub remarks: Option<String>,          // 备注
    pub template_type: Option<String>,    // 模板类型: "采购申请单" | "采购清单"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContractItem {
    pub product: String,
    pub qty: u64,
    pub unit_price: f64,
    pub serial: Option<String>,           // 序号
    pub model: Option<String>,            // 规格型号
    pub diameter: Option<String>,         // 口径
    pub config_raw: Option<String>,       // 配置原始文本 (逗号分隔)
    pub unit: Option<String>,             // 单位
    pub total_price: Option<f64>,         // 总价
    pub unit_weight: Option<f64>,         // 单重kg
    pub total_weight: Option<f64>,        // 总重kg
    pub config: Option<ProductConfig>,    // 解析后的配置
}

impl Default for ContractItem {
    fn default() -> Self {
        Self {
            product: String::new(),
            qty: 0,
            unit_price: 0.0,
            serial: None,
            model: None,
            diameter: None,
            config_raw: None,
            unit: None,
            total_price: None,
            unit_weight: None,
            total_weight: None,
            config: None,
        }
    }
}

impl Default for Contract {
    fn default() -> Self {
        Self {
            contract_id: String::new(),
            pi_number: String::new(),
            parties: (String::new(), String::new()),
            items: Vec::new(),
            price: 0.0,
            incoterms: String::new(),
            payment_terms: String::new(),
            delivery_date: String::new(),
            salesperson: None,
            country: None,
            customer: None,
            order_folder: None,
            order_no: None,
            contract_date: None,
            seller_name: None,
            buyer_name: None,
            shipping: None,
            has_packing: None,
            has_shipping: None,
            has_tax: None,
            exec_std: None,
            packing_req: None,
            other_req: None,
            remarks: None,
            template_type: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Schedule {
    pub milestones: Vec<Milestone>,
    pub critical_path: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Milestone {
    pub name: String,
    pub planned_date: String,
    pub actual_date: Option<String>,
    pub status: MilestoneStatus,
}

// 2026-10-07 融合（承接 T1-2 手法）：`MilestoneStatus` 原在本文件与
// `trade_core.rs:539` 各有一份，**变体与顺序逐字相同**。
// 真源是 `trade_core` —— 依据是同目录 `production_logistics.rs:14-15` 已声明
// 「SSOT imports: 底层类型统一从 trade_core 引用」并 `use super::trade_core::MilestoneStatus`。
//
// 唯一的真实差异：trade_core 版**多一个 `Hash` 派生**，本文件版没有。
// ⇒ 归并取 `trade_core` 版（`Hash` 是自动派生的超集），
// 本文件内的用法只需 `PartialEq`（`:435` 的 `m.status == MilestoneStatus::Completed`），
// 不受加 `Hash` 影响。
//
// **不归并父结构体**：`trade_core::Milestone`(:548) 带 `dependencies: Vec<String>`
// 与 `Milestone::new`，本文件的用法不需要它 ⇒ 属不同设计，保留两份。
pub use super::trade_core::MilestoneStatus;
pub use super::quote_negotiation::NegotiationRecord;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InspectionReport {
    pub inspection_id: String,
    pub result: InspectionResult,
    pub defects: Vec<Defect>,
    pub aql_level: String,
    pub pass: bool,
    pub photos: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InspectionResult {
    Pass,
    ConditionalPass,
    Fail,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Defect {
    pub code: String,
    pub description: String,
    pub severity: DefectSeverity,
    pub qty: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DefectSeverity {
    Critical,
    Major,
    Minor,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogisticsDocSet {
    pub ciq_certificates: Vec<CiqCertificate>,
    pub booking_confirmation: Option<BookingConfirmation>,
    pub customs_declaration: Option<CustomsDeclaration>,
    pub bill_of_lading: Option<BillOfLading>,
    pub packing_list: Option<PackingList>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CiqCertificate {
    pub ciq_id: String,
    pub certificate_no: String,
    pub product: String,
    pub qty: u64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BookingConfirmation {
    pub booking_id: String,
    pub vessel: String,
    pub voyage: String,
    pub container_no: String,
    pub packing_list: PackingList,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CustomsDeclaration {
    pub declaration_id: String,
    pub customs_status: String,
    pub clearance_time: Option<String>,
    pub risk_level: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BillOfLading {
    pub bl_number: String,
    pub bl_draft: String,
    pub bl_original: String,
    pub status: String,
    pub confirmed: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackingList {
    pub items: Vec<PackingItem>,
    pub total_ctns: u32,
    pub total_cbm: f64,
    pub total_gross_kg: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PackingItem {
    pub product: String,
    pub qty: u32,
    pub ctns: u32,
    pub cbm: f64,
    pub gross_kg: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FinanceDocSet {
    pub payment_proofs: Vec<PaymentProof>,
    pub lc_review: Option<LcReview>,
    pub collection_records: Vec<CollectionRecord>,
    pub settlement_records: Vec<SettlementRecord>,
    pub tax_refund_claims: Vec<TaxRefundClaim>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentProof {
    pub payment_id: String,
    pub method: String,
    pub amount: f64,
    pub status: String,
    pub bank_slip: Option<String>,
    pub lc_text: Option<String>,
    pub risk_flags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LcReview {
    pub lc_number: String,
    pub soft_clauses: Vec<String>,
    pub discrepancies: Vec<String>,
    pub risk_score: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollectionRecord {
    pub collection_id: String,
    pub bl_sent: bool,
    pub payment_received: bool,
    pub documents_released: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettlementRecord {
    pub settlement_id: String,
    pub bank_receipt: String,
    pub verification_status: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaxRefundClaim {
    pub refund_id: String,
    pub amount: f64,
    pub status: String,
    pub timeline: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskAlert {
    pub alert_id: String,
    pub phase: TradePhase,
    pub level: RiskLevel,
    pub message: String,
    pub suggested_action: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RiskLevel {
    Info,
    Warning,
    Critical,
    Blocker,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ActionRecommendation {
    pub action_id: String,
    pub phase: TradePhase,
    pub description: String,
    pub priority: u8,
    pub automation_possible: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Lesson {
    pub lesson_id: String,
    pub phase: TradePhase,
    pub title: String,
    pub content: String,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnowledgeDelta {
    pub entity_type: String,
    pub entity_id: String,
    pub operation: KnowledgeOperation,
    pub payload: serde_json::Value,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum KnowledgeOperation {
    Create,
    Update,
    Delete,
}

/// Capability Spec - the interface contract for this Keystone skill
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeCapabilitySpec {
    pub context: TradeContext,
    pub result: TradeResult,
}

/// State Machine for the 17-phase process
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TradeStateMachine {
    pub current_phase: TradePhase,
    pub completed_phases: Vec<TradePhase>,
    pub context: TradeContext,
    pub partial_result: TradeResult,
    pub risk_flags: Vec<RiskAlert>,
}

impl TradeStateMachine {
    pub fn new(context: TradeContext) -> Self {
        Self {
            current_phase: TradePhase::Ft01CustomerDevelopment,
            completed_phases: Vec::new(),
            context,
            partial_result: TradeResult::default(),
            risk_flags: Vec::new(),
        }
    }

    pub fn advance(&mut self, next_phase: TradePhase) -> Result<(), String> {
        if self.can_advance_to(next_phase) {
            self.completed_phases.push(self.current_phase);
            self.current_phase = next_phase;
            Ok(())
        } else {
            Err(format!(
                "Cannot advance from {:?} to {:?}",
                self.current_phase, next_phase
            ))
        }
    }

    fn can_advance_to(&self, next: TradePhase) -> bool {
        // Simple linear progression for now
        let all = TradePhase::all();
        let current_idx = all.iter().position(|p| *p == self.current_phase).unwrap_or(0);
        let next_idx = all.iter().position(|p| *p == next).unwrap_or(0);
        next_idx == current_idx + 1
    }

    pub(crate) fn _add_risk(&mut self, alert: RiskAlert) {
        self.risk_flags.push(alert);
    }
}

impl Default for TradeResult {
    fn default() -> Self {
        Self {
            quotes: Vec::new(),
            negotiation_records: Vec::new(),
            contracts: Vec::new(),
            production_schedule: Schedule {
                milestones: Vec::new(),
                critical_path: Vec::new(),
            },
            inspection_reports: Vec::new(),
            logistics_docs: LogisticsDocSet {
                ciq_certificates: Vec::new(),
                booking_confirmation: None,
                customs_declaration: None,
                bill_of_lading: None,
                packing_list: None,
            },
            finance_docs: FinanceDocSet {
                payment_proofs: Vec::new(),
                lc_review: None,
                collection_records: Vec::new(),
                settlement_records: Vec::new(),
                tax_refund_claims: Vec::new(),
            },
            risk_alerts: Vec::new(),
            recommendations: Vec::new(),
            lessons_learned: Vec::new(),
            knowledge_updates: Vec::new(),
        }
    }
}

/// 阶段处理器注册表（SIM-66 框架）：`TradePhase → 处理函数`。
///
/// 设计（Solidus 可替换状态机熔炼，BSD）：注册表是整机的**唯一扩展点**；
/// 默认空表 = 现状（各段无逻辑，只推进状态机）；后续每段实逻辑以独立
/// micro-SIM 落子注册，`execute_trade_full_cycle` 本体不再膨胀。
/// `run` 返 `None` = 该段未实现（调用方维持现状推进，禁静默谎报已执行）。
pub type PhaseFn = fn(&mut TradeStateMachine) -> Result<(), String>;

#[derive(Default)]
pub struct PhaseRegistry {
    handlers: HashMap<TradePhase, PhaseFn>,
    /// 本次编排**查询过**注册表的阶段序列（按查询顺序）。
    queried: Vec<TradePhase>,
}

impl PhaseRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// 注册一段实逻辑（同段覆盖；micro-SIM 落子点）。
    pub fn register(&mut self, phase: TradePhase, handler: PhaseFn) {
        self.handlers.insert(phase, handler);
    }

    /// 已注册段数（空表 = 全脚手架，诚实可数）。
    pub fn len(&self) -> usize {
        self.handlers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.handlers.is_empty()
    }

    /// 执行已注册段；`None` = 未实现，调用方按现状推进。
    ///
    /// 每次查询（无论该段有没有注册处理器）都把该段记进 `queried`
    /// ⇒ 「17 段都查过注册表」是可数的、可断言的（见 `queried_phases`）。
    pub fn run(
        &mut self,
        machine: &mut TradeStateMachine,
        phase: TradePhase,
    ) -> Option<Result<(), String>> {
        self.queried.push(phase);
        self.handlers.get(&phase).map(|f| f(machine))
    }

    /// 查询过的阶段序列（按查询顺序）。
    pub fn queried_phases(&self) -> &[TradePhase] {
        &self.queried
    }
}

/// Entry point for the Keystone capability
pub fn execute_trade_full_cycle(context: TradeContext) -> TradeResult {
    // SIM-66：默认空注册表 ⇒ 行为与现状一致（各段只推进状态机）。
    let mut registry = PhaseRegistry::new();
    execute_trade_full_cycle_with_registry(context, &mut registry)
}

/// Entry point with an explicit phase-handler registry.
///
/// 与 `execute_trade_full_cycle` 的唯一区别：注册表由调用方提供 ⇒ 可以注册处理器
/// （默认入口用空表 ⇒ 17 段永远只推进状态机，什么都不做）。
/// 查询轨迹留在 `registry.queried_phases()` 里 ⇒ 「17 段都查过注册表」可断言。
pub fn execute_trade_full_cycle_with_registry(
    context: TradeContext,
    registry: &mut PhaseRegistry,
) -> TradeResult {
    let mut machine = TradeStateMachine::new(context);
    let mut run_phase = |machine: &mut TradeStateMachine, phase: TradePhase| {
        if let Some(Err(e)) = registry.run(machine, phase) {
            log::warn!("[full_cycle] 阶段 {phase:?} 处理失败: {e}");
        }
    };

    // **本函数当前是阶段脚手架，不是贸易引擎**（2026-10-06 实测）。
    //
    // 17 个阶段的业务逻辑**全是注释**（`// ... execute FTXX logic`），
    // 本函数只设置 `current_phase`、查一次处理器注册表、推进状态机。
    // ⇒ 它能被派发、能计数、能打金丝雀，**但没有真正做任何贸易逻辑**。
    //
    // 不要把「执行成功」当作「该能力在工作」的证据。
    //    真实缺口见 `docs/architecture/FOLLOWUP-TASKS-2026-10-06.md` P0.4。
    //
    // 阶段推进失败原先是 `.ok()` **静默丢弃**（10 处）⇒ 现改为 warn：
    // 推进失败意味着状态机与预期阶段序**已经不一致**，那是需要看见的。
    //
    // 2026-10-22：补齐原先缺的 10 处 `run_phase`（FT02/FT04/FT06/FT08/FT09/
    // FT11/FT12/FT13/FT15/FT16）⇒ 现在 17 段每段都查一次注册表。
    // `advance` 会把 `current_phase` 置成下一段 ⇒ 这 10 处不需要再显式赋值。

    // Phase 1: Customer Acquisition
    machine.current_phase = TradePhase::Ft01CustomerDevelopment;
    run_phase(&mut machine, TradePhase::Ft01CustomerDevelopment);
    // ... execute FT01 logic
    if let Err(e) = machine.advance(TradePhase::Ft02RequirementConfirmation) {
        log::warn!("[full_cycle] 阶段推进失败: {e}");
    }
    run_phase(&mut machine, TradePhase::Ft02RequirementConfirmation);
    // ... execute FT02 logic

    // Phase 2: Quotation & Negotiation (delegates to sub-skill)
    machine.current_phase = TradePhase::Ft03DetailedQuotation;
    run_phase(&mut machine, TradePhase::Ft03DetailedQuotation);
    // ... execute FT03 logic (uses trade_quote_negotiation)
    if let Err(e) = machine.advance(TradePhase::Ft04NegotiationObjectionHandling) {
        log::warn!("[full_cycle] 阶段推进失败: {e}");
    }
    run_phase(&mut machine, TradePhase::Ft04NegotiationObjectionHandling);
    // ... execute FT04 logic

    // Phase 3: Contract & Payment (delegates to sub-skill)
    machine.current_phase = TradePhase::Ft05ContractReviewSigning;
    run_phase(&mut machine, TradePhase::Ft05ContractReviewSigning);
    // ... execute FT05 logic (uses trade_finance_compliance)
    if let Err(e) = machine.advance(TradePhase::Ft06PaymentCollection) {
        log::warn!("[full_cycle] 阶段推进失败: {e}");
    }
    run_phase(&mut machine, TradePhase::Ft06PaymentCollection);
    // ... execute FT06 logic

    // Phase 4: Production (delegates to sub-skill)
    machine.current_phase = TradePhase::Ft07ProductionOrderMaterialPrep;
    run_phase(&mut machine, TradePhase::Ft07ProductionOrderMaterialPrep);
    // ... execute FT07 logic (uses trade_production_logistics)
    if let Err(e) = machine.advance(TradePhase::Ft08ProductionTrackingAlerting) {
        log::warn!("[full_cycle] 阶段推进失败: {e}");
    }
    run_phase(&mut machine, TradePhase::Ft08ProductionTrackingAlerting);
    // ... execute FT08 logic
    if let Err(e) = machine.advance(TradePhase::Ft09QualityInspectionRelease) {
        log::warn!("[full_cycle] 阶段推进失败: {e}");
    }
    run_phase(&mut machine, TradePhase::Ft09QualityInspectionRelease);
    // ... execute FT09 logic

    // Phase 5: Logistics (delegates to sub-skill)
    machine.current_phase = TradePhase::Ft10InspectionCertification;
    run_phase(&mut machine, TradePhase::Ft10InspectionCertification);
    // ... execute FT10 logic (uses trade_production_logistics)
    if let Err(e) = machine.advance(TradePhase::Ft11BookingPackingList) {
        log::warn!("[full_cycle] 阶段推进失败: {e}");
    }
    run_phase(&mut machine, TradePhase::Ft11BookingPackingList);
    // ... execute FT11 logic
    if let Err(e) = machine.advance(TradePhase::Ft12CustomsClearance) {
        log::warn!("[full_cycle] 阶段推进失败: {e}");
    }
    run_phase(&mut machine, TradePhase::Ft12CustomsClearance);
    // ... execute FT12 logic
    if let Err(e) = machine.advance(TradePhase::Ft13BillOfLadingManagement) {
        log::warn!("[full_cycle] 阶段推进失败: {e}");
    }
    run_phase(&mut machine, TradePhase::Ft13BillOfLadingManagement);
    // ... execute FT13 logic

    // Phase 6: Settlement (delegates to sub-skill)
    machine.current_phase = TradePhase::Ft14FinalPaymentCollection;
    run_phase(&mut machine, TradePhase::Ft14FinalPaymentCollection);
    // ... execute FT14 logic (uses trade_finance_compliance)
    if let Err(e) = machine.advance(TradePhase::Ft15SettlementVerification) {
        log::warn!("[full_cycle] 阶段推进失败: {e}");
    }
    run_phase(&mut machine, TradePhase::Ft15SettlementVerification);
    // ... execute FT15 logic
    if let Err(e) = machine.advance(TradePhase::Ft16TaxRefundDeclaration) {
        log::warn!("[full_cycle] 阶段推进失败: {e}");
    }
    run_phase(&mut machine, TradePhase::Ft16TaxRefundDeclaration);
    // ... execute FT16 logic

    // Phase 7: Review
    machine.current_phase = TradePhase::Ft17OrderReviewExperienceAbsorption;
    run_phase(
        &mut machine,
        TradePhase::Ft17OrderReviewExperienceAbsorption,
    );
    // ... execute FT17 logic

    machine.partial_result
}

/// Register the Keystone capability node in the CapabilityTreeRegistry
pub fn register_trade_full_cycle_capability(
    registry: &mut CapabilityTreeRegistry,
) -> Result<CapabilityNode, RegistryError> {
    let node = CapabilityNode::new_constellation(
        "NT-MIND::trade::foreign_trade_full_cycle".to_string(),
        Domain::Mind,
        NodeLayer::Cognition,
        vec!["foreign_trade_full_cycle".to_string()],
        vec![
            "trade_quote_negotiation".to_string(),
            "trade_production_logistics".to_string(),
            "trade_finance_compliance".to_string(),
            "trade_product_spec".to_string(),
        ],
    );
    registry.register(node.clone())?;
    Ok(node)
}

/// Get the capability specification for external consumers
pub fn capability_spec() -> TradeCapabilitySpec {
    TradeCapabilitySpec {
        context: TradeContext {
            buyer_profile: BuyerProfile {
                buyer_id: String::new(),
                company: String::new(),
                country: String::new(),
                industry: String::new(),
                scale: String::new(),
                decision_maker: None,
                contact: None,
                credit_score: None,
                history_orders: Vec::new(),
            },
            inquiry: InquiryDetail {
                inquiry_id: String::new(),
                product: String::new(),
                specs: HashMap::new(),
                qty: 0,
                deadline: String::new(),
                destination: String::new(),
                intent_level: IntentLevel::Low,
            },
            product_spec: ProductSpec {
                spec_id: String::new(),
                product_type: ProductType::Other,
                bom: Vec::new(),
                routing: Vec::new(),
                packaging: PackagingSpec {
                    package_type: String::new(),
                    dimensions_cm: (0.0, 0.0, 0.0),
                    gross_weight_kg: 0.0,
                    net_weight_kg: 0.0,
                    marks: Vec::new(),
                },
                certifications: Vec::new(),
                hs_code: String::new(),
                tax_refund_rate: 0.0,
            },
            company_policy: CompanyPolicy {
                payment_terms: Vec::new(),
                risk_control: RiskControl {
                    max_credit_days: 0,
                    min_deposit_ratio: 0.0,
                    forbidden_countries: Vec::new(),
                    forbidden_products: Vec::new(),
                },
                authorization_matrix: HashMap::new(),
            },
            market_env: MarketEnvironment {
                fx_rates: HashMap::new(),
                freight_rates: HashMap::new(),
                regulations: Vec::new(),
                shipping_lines: Vec::new(),
            },
        },
        result: TradeResult::default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_trade_phase_all() {
        let phases = TradePhase::all();
        assert_eq!(phases.len(), 17);
    }

    #[test]
    fn test_trade_phase_groups() {
        assert_eq!(
            TradePhase::Ft01CustomerDevelopment.phase_group(),
            TradePhaseGroup::CustomerAcquisition
        );
        assert_eq!(
            TradePhase::Ft03DetailedQuotation.phase_group(),
            TradePhaseGroup::QuotationNegotiation
        );
        assert_eq!(
            TradePhase::Ft07ProductionOrderMaterialPrep.phase_group(),
            TradePhaseGroup::Production
        );
        assert_eq!(
            TradePhase::Ft13BillOfLadingManagement.phase_group(),
            TradePhaseGroup::Logistics
        );
        assert_eq!(
            TradePhase::Ft16TaxRefundDeclaration.phase_group(),
            TradePhaseGroup::Settlement
        );
        assert_eq!(
            TradePhase::Ft17OrderReviewExperienceAbsorption.phase_group(),
            TradePhaseGroup::Review
        );
    }

    #[test]
    fn test_state_machine_linear_advance() {
        let ctx = TradeContext {
            buyer_profile: BuyerProfile {
                buyer_id: "test".into(),
                company: "test".into(),
                country: "US".into(),
                industry: "test".into(),
                scale: "SME".into(),
                decision_maker: None,
                contact: None,
                credit_score: None,
                history_orders: vec![],
            },
            inquiry: InquiryDetail {
                inquiry_id: "inq-1".into(),
                product: "widget".into(),
                specs: HashMap::new(),
                qty: 100,
                deadline: "2026-12-31".into(),
                destination: "US".into(),
                intent_level: IntentLevel::High,
            },
            product_spec: ProductSpec {
                spec_id: "spec-1".into(),
                product_type: ProductType::Machinery,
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
            },
            company_policy: CompanyPolicy {
                payment_terms: vec!["T/T 30% deposit".into()],
                risk_control: RiskControl {
                    max_credit_days: 60,
                    min_deposit_ratio: 0.3,
                    forbidden_countries: vec![],
                    forbidden_products: vec![],
                },
                authorization_matrix: HashMap::new(),
            },
            market_env: MarketEnvironment {
                fx_rates: HashMap::new(),
                freight_rates: HashMap::new(),
                regulations: vec![],
                shipping_lines: vec![],
            },
        };

        let mut machine = TradeStateMachine::new(ctx);
        assert_eq!(machine.current_phase, TradePhase::Ft01CustomerDevelopment);

        machine.advance(TradePhase::Ft02RequirementConfirmation).unwrap();
        assert_eq!(machine.current_phase, TradePhase::Ft02RequirementConfirmation);
        assert_eq!(machine.completed_phases.len(), 1);

        machine.advance(TradePhase::Ft03DetailedQuotation).unwrap();
        assert_eq!(machine.current_phase, TradePhase::Ft03DetailedQuotation);

        // Cannot skip phases
        assert!(machine.advance(TradePhase::Ft05ContractReviewSigning).is_err());
    }

    #[test]
    fn test_capability_spec_structure() {
        let spec = capability_spec();
        assert!(spec.context.buyer_profile.buyer_id.is_empty());
        assert!(spec.context.inquiry.intent_level == IntentLevel::Low);
        assert!(spec.result.quotes.is_empty());
    }

    #[test]
    fn test_trade_phase_to_str() {
        assert_eq!(TradePhase::Ft01CustomerDevelopment.to_str(), "FT01");
        assert_eq!(TradePhase::Ft17OrderReviewExperienceAbsorption.to_str(), "FT17");
    }

    fn registry_test_ctx() -> TradeContext {
        TradeContext {
            buyer_profile: BuyerProfile {
                buyer_id: "b".into(),
                company: "c".into(),
                country: "US".into(),
                industry: "t".into(),
                scale: "SME".into(),
                decision_maker: None,
                contact: None,
                credit_score: None,
                history_orders: vec![],
            },
            inquiry: InquiryDetail {
                inquiry_id: "i".into(),
                product: "w".into(),
                specs: HashMap::new(),
                qty: 1,
                deadline: "2026-12-31".into(),
                destination: "US".into(),
                intent_level: IntentLevel::Low,
            },
            product_spec: ProductSpec::default(),
            company_policy: CompanyPolicy {
                payment_terms: vec![],
                risk_control: RiskControl {
                    max_credit_days: 0,
                    min_deposit_ratio: 0.0,
                    forbidden_countries: vec![],
                    forbidden_products: vec![],
                },
                authorization_matrix: HashMap::new(),
            },
            market_env: MarketEnvironment {
                fx_rates: HashMap::new(),
                freight_rates: HashMap::new(),
                regulations: vec![],
                shipping_lines: vec![],
            },
        }
    }

    /// SIM-66：默认空表 17 段全 `None`（未实现段诚实可数，不静默谎报）。
    #[test]
    fn test_phase_registry_empty_means_unimplemented() {
        let mut reg = PhaseRegistry::new();
        assert!(reg.is_empty());
        assert_eq!(reg.len(), 0);
        let mut machine = TradeStateMachine::new(registry_test_ctx());
        for phase in TradePhase::all() {
            assert!(
                reg.run(&mut machine, phase).is_none(),
                "{phase:?} 空表应返 None"
            );
        }
    }

    /// SIM-66：注册段生效且错误透传（调用方 warn 路径的契约：Some 即执行过）。
    #[test]
    fn test_phase_registry_handler_effect_and_error() {
        fn flag_ft01(machine: &mut TradeStateMachine) -> Result<(), String> {
            machine._add_risk(RiskAlert {
                alert_id: "r1".into(),
                phase: TradePhase::Ft01CustomerDevelopment,
                level: RiskLevel::Info,
                message: "m".into(),
                suggested_action: "a".into(),
            });
            Ok(())
        }
        fn fail_ft02(_machine: &mut TradeStateMachine) -> Result<(), String> {
            Err("boom".into())
        }
        let mut reg = PhaseRegistry::new();
        reg.register(TradePhase::Ft01CustomerDevelopment, flag_ft01);
        reg.register(TradePhase::Ft02RequirementConfirmation, fail_ft02);
        assert_eq!(reg.len(), 2);
        let mut machine = TradeStateMachine::new(registry_test_ctx());
        assert!(reg
            .run(&mut machine, TradePhase::Ft01CustomerDevelopment)
            .expect("已注册段应执行")
            .is_ok());
        assert_eq!(machine.risk_flags.len(), 1);
        let err = reg
            .run(&mut machine, TradePhase::Ft02RequirementConfirmation)
            .expect("已注册段应执行");
        assert!(err.is_err());
        assert!(reg.run(&mut machine, TradePhase::Ft03DetailedQuotation).is_none());
    }

    /// 处理器把「本段被调用过」记进结果（连同它看到的 `current_phase`）。
    fn record_phase_run(machine: &mut TradeStateMachine) -> Result<(), String> {
        let phase = machine.current_phase;
        machine.partial_result.risk_alerts.push(RiskAlert {
            alert_id: format!("ran-{phase:?}"),
            phase,
            level: RiskLevel::Info,
            message: String::new(),
            suggested_action: String::new(),
        });
        Ok(())
    }

    /// 17 段**每段都查一次注册表**（FT02/FT04/FT06/FT08/FT09/FT11/FT12/FT13/
    /// FT15/FT16 那 10 段原先根本不查）。
    #[test]
    fn test_full_cycle_queries_registry_for_every_phase() {
        let mut reg = PhaseRegistry::new();
        let result = execute_trade_full_cycle_with_registry(registry_test_ctx(), &mut reg);
        let queried = reg.queried_phases();
        assert_eq!(queried.len(), TradePhase::all().len());
        assert_eq!(queried, TradePhase::all().as_slice());
        // 空注册表 ⇒ 没有处理器可执行 ⇒ 结果恒为空（诚实缺席仍在）。
        assert!(result.risk_alerts.is_empty());
    }

    /// 注册了处理器的段**确实被调到**（FT02 与 FT16 属于原先不查注册表的那 10 段）。
    #[test]
    fn test_full_cycle_runs_registered_handler_on_previously_unwired_phase() {
        fn mark(machine: &mut TradeStateMachine) -> Result<(), String> {
            let phase = machine.current_phase;
            machine.partial_result.risk_alerts.push(RiskAlert {
                alert_id: "marked".into(),
                phase,
                level: RiskLevel::Info,
                message: String::new(),
                suggested_action: String::new(),
            });
            Ok(())
        }
        let mut reg = PhaseRegistry::new();
        reg.register(TradePhase::Ft02RequirementConfirmation, mark);
        reg.register(TradePhase::Ft16TaxRefundDeclaration, mark);
        let result = execute_trade_full_cycle_with_registry(registry_test_ctx(), &mut reg);
        let seen: Vec<TradePhase> = result.risk_alerts.iter().map(|a| a.phase).collect();
        assert_eq!(
            seen,
            vec![
                TradePhase::Ft02RequirementConfirmation,
                TradePhase::Ft16TaxRefundDeclaration
            ]
        );
    }

    /// 每段的处理器都拿到与该段相符的 `current_phase`，顺序 FT01..FT17；
    /// 且注册表**被问到的阶段**与处理器**看到的阶段**逐位相同。
    #[test]
    fn test_every_phase_handler_receives_matching_current_phase() {
        let mut reg = PhaseRegistry::new();
        for phase in TradePhase::all() {
            reg.register(phase, record_phase_run);
        }
        let result = execute_trade_full_cycle_with_registry(registry_test_ctx(), &mut reg);
        let seen: Vec<TradePhase> = result.risk_alerts.iter().map(|a| a.phase).collect();
        assert_eq!(seen, TradePhase::all());
        assert_eq!(reg.queried_phases(), seen.as_slice());
    }
}
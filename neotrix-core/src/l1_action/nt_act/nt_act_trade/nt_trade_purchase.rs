//! 采购申请单（Purchase Request）— 采购部流程 step8→step9→step10 领域模型。
//!
//! 来源：《采购部日常工作流程图-2026》（工作表「采购部日常工作流程图」，
//! 22 步主流程含并行节点 12b/15b；原表步骤编号有重复，页面已分别标注）。
//!
//! 本模块只承载流程图里与「申请单」直接相关的约束：
//! - step8 接单提交申请单：提交《采购申请单》+ PI，当日 12:00 前给采购；
//!   《采购申请单》内容必须与 PI 保持一致（`pi_ref` + 行项目即该约束的载体）。
//! - step9 确认申请单：采购确认信息，通知跟单制作合同；
//!   新进供应商需签核《供应商准入资格审批单》至总经理（`is_new_supplier` 门）。
//! - step10 制作合同：>6W 总经理审批，<6W 采购经理审批，新厂商总经理。
//!   阈值见 `GM_APPROVAL_THRESHOLD`；决策时以 `required_tier()` 复算，不信任客户端传值。
//!
//! 时间窗口（当日 12:00 / 12:00 后次日 12:00 前）属排程语境，由调用方（UI/任务）把关；
//! 本模块不做时钟判定，只做状态机与审批级别推导。

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

/// 总经理审批金额阈值（流程图 step10「6W」= 6 万，按申报币种计）。
pub const GM_APPROVAL_THRESHOLD: f64 = 60_000.0;

/// 审批级别（由金额 + 新供应商推导，见 `PurchaseRequest::required_tier`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ApprovalTier {
    /// <6W 且非新厂商 → 采购经理
    ProcurementManager,
    /// ≥6W 或新进供应商 → 总经理
    GeneralManager,
}

/// 申请单状态机：Submitted（step8 已提交）→ Confirmed/Rejected（step9 采购决策）
/// → Contracted（step10 合同已制作，下游回填）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PurchaseRequestStatus {
    /// step8：已提交（当日 12:00 前给采购）
    Submitted,
    /// step9：采购已确认，通知跟单制作合同
    Confirmed,
    /// step9：退回（信息不完整/与 PI 不一致等）
    Rejected,
    /// step10：合同已制作（由合同流回填）
    Contracted,
}

impl PurchaseRequestStatus {
    /// 索引列与 API 面用的稳定字符串。
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Submitted => "Submitted",
            Self::Confirmed => "Confirmed",
            Self::Rejected => "Rejected",
            Self::Contracted => "Contracted",
        }
    }

    /// 解析（`?status=` 查询参数与 JSON 输入均走此口）。
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "Submitted" => Ok(Self::Submitted),
            "Confirmed" => Ok(Self::Confirmed),
            "Rejected" => Ok(Self::Rejected),
            "Contracted" => Ok(Self::Contracted),
            other => Err(format!("unknown purchase request status: {other}")),
        }
    }

    /// 未结状态（Submitted/Confirmed）——补货自动 PR 去重口径：
    /// 产品已有未结 PR 则不重复生成；Rejected/Contracted 视为已结。
    pub fn is_open(&self) -> bool {
        matches!(self, Self::Submitted | Self::Confirmed)
    }
}

/// 决策结果（step9 确认/退回）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PrDecisionOutcome {
    /// 确认申请单，通知跟单制作合同
    Confirmed,
    /// 退回
    Rejected,
}

impl PrDecisionOutcome {
    /// 稳定字符串（API 输入输出用）。
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Confirmed => "Confirmed",
            Self::Rejected => "Rejected",
        }
    }

    /// 解析（决策端点入参）。
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "Confirmed" => Ok(Self::Confirmed),
            "Rejected" => Ok(Self::Rejected),
            other => Err(format!("unknown decision outcome: {other}")),
        }
    }
}

/// 申请行项目（step8：内容必须与 PI 一致，故以行为粒度承载品名/规格/数量）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PurchaseRequestItem {
    /// 品名
    pub name: String,
    /// 规格/型号（可选）
    pub spec: Option<String>,
    /// 产品 ID（可选；关联库存台账 `Inventory.product_id`，供「补货建议→自动 PR」去重与追溯）。
    /// `serde(default)`：旧落库 JSON 无此字段仍可解析。
    #[serde(default)]
    pub product_id: Option<String>,
    /// 数量
    pub quantity: f64,
    /// 单位（可选）
    pub unit: Option<String>,
}

/// 决策留痕（谁、何时、何果 —— step9 与 step17 的审计需要）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PrDecision {
    /// 决策结果
    pub outcome: PrDecisionOutcome,
    /// 决策人（采购/经理/总经理）
    pub decided_by: String,
    /// 决策时间（Unix 秒）
    pub decided_at: u64,
    /// 备注（退回原因等）
    pub note: Option<String>,
}

/// 采购申请单。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PurchaseRequest {
    /// 申请单 ID
    pub id: String,
    /// 客户 PI 号 —— 内容必须与 PI 保持一致（step8 硬约束）
    pub pi_ref: String,
    /// 关联询盘/商机 ID（step1→step8 链路，可选）
    pub inquiry_id: Option<String>,
    /// 匹配厂商 ID（step3 匹配厂商报价后填入，可选）
    pub supplier_id: Option<String>,
    /// 新进供应商标记（step9：需《供应商准入资格审批单》至总经理）
    pub is_new_supplier: bool,
    /// 行项目（与 PI 一致）
    pub items: Vec<PurchaseRequestItem>,
    /// 申报总金额
    pub total_amount: f64,
    /// 币种
    pub currency: String,
    /// 当前状态
    pub status: PurchaseRequestStatus,
    /// 决策历史
    pub decisions: Vec<PrDecision>,
    /// 创建时间（Unix 秒）
    pub created_at: u64,
    /// 更新时间（Unix 秒）
    pub updated_at: u64,
}

impl PurchaseRequest {
    /// 所需审批级别（step10 推导：新厂商或 ≥6W → 总经理；否则采购经理）。
    pub fn required_tier(&self) -> ApprovalTier {
        if self.is_new_supplier || self.total_amount >= GM_APPROVAL_THRESHOLD {
            ApprovalTier::GeneralManager
        } else {
            ApprovalTier::ProcurementManager
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pr(amount: f64, new_supplier: bool) -> PurchaseRequest {
        PurchaseRequest {
            id: "PR-1".into(),
            pi_ref: "PI-2026-001".into(),
            inquiry_id: None,
            supplier_id: None,
            is_new_supplier: new_supplier,
            items: vec![PurchaseRequestItem {
                name: "阀门".into(),
                spec: Some("DN50".into()),
                product_id: Some("P-VALVE-50".into()),
                quantity: 10.0,
                unit: Some("台".into()),
            }],
            total_amount: amount,
            currency: "CNY".into(),
            status: PurchaseRequestStatus::Submitted,
            decisions: Vec::new(),
            created_at: 0,
            updated_at: 0,
        }
    }

    #[test]
    fn tier_small_amount_existing_supplier_is_manager() {
        assert_eq!(pr(59_999.99, false).required_tier(), ApprovalTier::ProcurementManager);
    }

    #[test]
    fn tier_threshold_boundary_is_gm() {
        // 「>6W 总经理」按流程落地为 >= 阈值（6W 即 60_000）走总经理，边界钉死。
        assert_eq!(pr(60_000.0, false).required_tier(), ApprovalTier::GeneralManager);
    }

    #[test]
    fn tier_new_supplier_always_gm() {
        assert_eq!(pr(1.0, true).required_tier(), ApprovalTier::GeneralManager);
    }

    #[test]
    fn status_and_outcome_parse_roundtrip() {
        for s in [
            PurchaseRequestStatus::Submitted,
            PurchaseRequestStatus::Confirmed,
            PurchaseRequestStatus::Rejected,
            PurchaseRequestStatus::Contracted,
        ] {
            assert_eq!(PurchaseRequestStatus::parse(s.as_str()).expect("parse"), s);
        }
        assert!(PurchaseRequestStatus::parse("Nope").is_err());
        for o in [PrDecisionOutcome::Confirmed, PrDecisionOutcome::Rejected] {
            assert_eq!(PrDecisionOutcome::parse(o.as_str()).expect("parse"), o);
        }
        assert!(PrDecisionOutcome::parse("Nope").is_err());
    }

    /// 未结口径（自动 PR 去重）：Submitted/Confirmed 未结；Rejected/Contracted 已结。
    #[test]
    fn status_is_open_semantics() {
        assert!(PurchaseRequestStatus::Submitted.is_open());
        assert!(PurchaseRequestStatus::Confirmed.is_open());
        assert!(!PurchaseRequestStatus::Rejected.is_open());
        assert!(!PurchaseRequestStatus::Contracted.is_open());
    }

    /// 旧落库 JSON 无 `product_id` 仍可解析（serde default 兼容）。
    #[test]
    fn item_product_id_serde_backward_compatible() {
        let legacy = r#"{"name":"密封圈","spec":null,"quantity":5.0,"unit":"件"}"#;
        let item: PurchaseRequestItem =
            serde_json::from_str(legacy).expect("旧 JSON 可解析");
        assert_eq!(item.product_id, None);
        assert_eq!(item.quantity, 5.0);
        let full = PurchaseRequestItem {
            name: "密封圈".into(),
            spec: None,
            product_id: Some("P-SEAL-50".into()),
            quantity: 5.0,
            unit: None,
        };
        let roundtrip: PurchaseRequestItem =
            serde_json::from_str(&serde_json::to_string(&full).expect("序列化")).expect("反序列化");
        assert_eq!(roundtrip.product_id.as_deref(), Some("P-SEAL-50"));
    }
}

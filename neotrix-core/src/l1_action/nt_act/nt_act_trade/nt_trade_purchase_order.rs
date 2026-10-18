//! 采购订单（Purchase Order）— 采购部流程 step8 确认后 → PO 发出 → 供应商确认 → 分批/全部收货 → 入库。
//!
//! 对标《采购部日常工作流程图-2026》step9（采购确认，通知跟单制作合同）/step10（制作合同）与
//! XeFlow-ERP / CrossBorder-ERP-Lite 的 PO 生命周期（draft→sent→confirmed→shipped→received）。
//!
//! 状态机：Draft（草稿）→ Sent（已发出）→ Confirmed（供应商已确认）→
//! PartiallyReceived（部分收货）→ Received（全部收货）→ Cancelled（已取消，终态）。
//!
//! 状态机守卫：仅 Confirmed 可进入 Sent；仅 Sent 可进入 Confirmed；
//! Confirmed/PartiallyReceived 可部分收货；PartiallyReceived 可全部收货；
//! Cancelled 为终态，不可再任何操作。

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

/// 采购订单状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PurchaseOrderStatus {
    /// 草稿，未发出
    Draft,
    /// 已发出给供应商，等待确认
    Sent,
    /// 供应商已确认，等待收货
    Confirmed,
    /// 部分收货，剩余待收
    PartiallyReceived,
    /// 全部收货，入库
    Received,
    /// 已取消（终态）
    Cancelled,
}

impl PurchaseOrderStatus {
    /// 稳定字符串（API 输入输出、索引列）。
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Draft => "Draft",
            Self::Sent => "Sent",
            Self::Confirmed => "Confirmed",
            Self::PartiallyReceived => "PartiallyReceived",
            Self::Received => "Received",
            Self::Cancelled => "Cancelled",
        }
    }

    /// 解析（`?status=` 查询参数与 JSON 输入均走此口）。
    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "Draft" => Ok(Self::Draft),
            "Sent" => Ok(Self::Sent),
            "Confirmed" => Ok(Self::Confirmed),
            "PartiallyReceived" => Ok(Self::PartiallyReceived),
            "Received" => Ok(Self::Received),
            "Cancelled" => Ok(Self::Cancelled),
            other => Err(format!("unknown purchase order status: {other}")),
        }
    }

    /// 是否为终态（Received / Cancelled，不可再变更）。
    pub fn is_terminal(&self) -> bool {
        matches!(self, Self::Received | Self::Cancelled)
    }
}

/// 采购订单行项目。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PurchaseOrderItem {
    /// 品名
    pub name: String,
    /// 规格/型号（可选）
    pub spec: Option<String>,
    /// 产品 ID（可选；关联库存台账 `Inventory.product_id`，收货时自动入库 P2-3）。
    /// `serde(default)`：旧落库 JSON 无此字段仍可解析。
    #[serde(default)]
    pub product_id: Option<String>,
    /// 订购数量
    pub quantity: f64,
    /// 已收货数量
    pub received_quantity: f64,
    /// 单位（可选）
    pub unit: Option<String>,
    /// 单价
    pub unit_price: f64,
    /// 币种
    pub currency: String,
}

/// 采购订单。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PurchaseOrder {
    /// 订单 ID
    pub id: String,
    /// 关联采购申请单 ID（可选，step8 申请单 → step10 合同 → PO）
    pub purchase_request_id: Option<String>,
    /// 关联合同 ID（可选）
    pub contract_id: Option<String>,
    /// 供应商 ID
    pub supplier_id: String,
    /// 供应商名称（冗余，便于查询展示）
    pub supplier_name: String,
    /// 行项目
    pub items: Vec<PurchaseOrderItem>,
    /// 订单总金额
    pub total_amount: f64,
    /// 币种
    pub currency: String,
    /// 当前状态
    pub status: PurchaseOrderStatus,
    /// 创建时间（Unix 秒）
    pub created_at: u64,
    /// 更新时间（Unix 秒）
    pub updated_at: u64,
    /// 备注
    pub note: Option<String>,
}

impl PurchaseOrder {
    /// 已收货总数量（所有行之和）。
    pub fn total_received(&self) -> f64 {
        self.items.iter().map(|it| it.received_quantity).sum()
    }

    /// 已订购总数量（所有行之和）。
    pub fn total_ordered(&self) -> f64 {
        self.items.iter().map(|it| it.quantity).sum()
    }

    /// 是否全部收货。
    pub fn is_fully_received(&self) -> bool {
        self.items.iter().all(|it| it.received_quantity >= it.quantity)
            && !self.items.is_empty()
    }

    /// 是否部分收货（至少一行已收，且未全部收）。
    pub fn is_partially_received(&self) -> bool {
        let received = self.total_received();
        received > 0.0 && !self.is_fully_received()
    }

    /// 当前状态是否与实际收货进度一致（用于自动推进状态）。
    pub fn status_matches_progress(&self) -> bool {
        match self.status {
            PurchaseOrderStatus::Received => self.is_fully_received(),
            PurchaseOrderStatus::PartiallyReceived => self.is_partially_received(),
            _ => true, // 其他状态不自动推进，由决策口显式变更
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn po(status: PurchaseOrderStatus) -> PurchaseOrder {
        PurchaseOrder {
            id: "PO-001".into(),
            purchase_request_id: Some("PR-001".into()),
            contract_id: None,
            supplier_id: "SUP-001".into(),
            supplier_name: "Acme Valves".into(),
            items: vec![PurchaseOrderItem {
                name: "阀门 DN50".into(),
                spec: Some("ISO 9001".into()),
                product_id: Some("P-VALVE-50".into()),
                quantity: 10.0,
                received_quantity: 0.0,
                unit: Some("台".into()),
                unit_price: 1200.0,
                currency: "CNY".into(),
            }],
            total_amount: 12_000.0,
            currency: "CNY".into(),
            status,
            created_at: 0,
            updated_at: 0,
            note: None,
        }
    }

    #[test]
    fn status_and_parse_roundtrip() {
        for s in [
            PurchaseOrderStatus::Draft,
            PurchaseOrderStatus::Sent,
            PurchaseOrderStatus::Confirmed,
            PurchaseOrderStatus::PartiallyReceived,
            PurchaseOrderStatus::Received,
            PurchaseOrderStatus::Cancelled,
        ] {
            assert_eq!(PurchaseOrderStatus::parse(s.as_str()).expect("parse"), s);
        }
        assert!(PurchaseOrderStatus::parse("Nope").is_err());
    }

    #[test]
    fn terminal_statuses() {
        assert!(PurchaseOrderStatus::Received.is_terminal());
        assert!(PurchaseOrderStatus::Cancelled.is_terminal());
        assert!(!PurchaseOrderStatus::Draft.is_terminal());
        assert!(!PurchaseOrderStatus::Confirmed.is_terminal());
    }

    #[test]
    fn progress_tracking() {
        let mut p = po(PurchaseOrderStatus::Confirmed);
        assert!(!p.is_fully_received());
        assert!(!p.is_partially_received());
        assert_eq!(p.total_received(), 0.0);
        assert_eq!(p.total_ordered(), 10.0);

        // 部分收货
        p.items[0].received_quantity = 4.0;
        assert!(!p.is_fully_received());
        assert!(p.is_partially_received());
        assert_eq!(p.total_received(), 4.0);

        // 全部收货
        p.items[0].received_quantity = 10.0;
        assert!(p.is_fully_received());
        assert!(!p.is_partially_received());
        assert_eq!(p.total_received(), 10.0);
    }

    #[test]
    fn status_matches_progress() {
        let mut p = po(PurchaseOrderStatus::Received);
        p.items[0].received_quantity = 5.0; // 不是全部收货
        assert!(!p.status_matches_progress()); // Received 但未全部收货 ⇒ 不一致

        p.items[0].received_quantity = 10.0;
        assert!(p.status_matches_progress());
    }
}

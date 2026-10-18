//! 询价单（Purchase Inquiry）与供应商报价（Supplier Quote）— 采购部流程 step1→step6。
//!
//! 对标《采购部日常工作流程图-2026》：
//! - step1 业务询盘：按《询价单》模版发至询价群，备注投标截止时间/要求回复时间
//! - step2 审核询价单：信息不完整退回，按客户等级/询盘数量/产品类别分配采购
//! - step3 匹配厂商报价：金额超过 2 万进行比价议价（`COMPARISON_THRESHOLD`）
//! - step6 整理报价回复：整理报价，核对图纸，计算国内和海运费用
//!
//! 状态机：Draft（草稿）→ Sent（已发出）→ Quoted（已收到报价）→ Compared（已比价）→
//! Awarded（已授单）→ Closed（已关闭）。
//!
//! 比价门槛：`COMPARISON_THRESHOLD = 20_000.0`，总金额 ≥ 2 万时必须比价（≥2 家供应商报价）。

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

/// 询价单状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InquiryStatus {
    /// 草稿，未发出
    Draft,
    /// 已发出给供应商，等待报价
    Sent,
    /// 已收到至少一家供应商报价
    Quoted,
    /// 已完成比价（≥2 家或金额<2 万无需比价）
    Compared,
    /// 已授单，可生成采购申请单
    Awarded,
    /// 已关闭
    Closed,
}

impl InquiryStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Draft => "Draft",
            Self::Sent => "Sent",
            Self::Quoted => "Quoted",
            Self::Compared => "Compared",
            Self::Awarded => "Awarded",
            Self::Closed => "Closed",
        }
    }

    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "Draft" => Ok(Self::Draft),
            "Sent" => Ok(Self::Sent),
            "Quoted" => Ok(Self::Quoted),
            "Compared" => Ok(Self::Compared),
            "Awarded" => Ok(Self::Awarded),
            "Closed" => Ok(Self::Closed),
            other => Err(format!("unknown inquiry status: {other}")),
        }
    }

    pub fn is_terminal(&self) -> bool {
        matches!(self, Self::Awarded | Self::Closed)
    }
}

/// 询价单行项目。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InquiryItem {
    /// 品名
    pub name: String,
    /// 规格/型号（可选）
    pub spec: Option<String>,
    /// 询价数量
    pub quantity: f64,
    /// 单位（可选）
    pub unit: Option<String>,
    /// 目标单价（可选，用于比价参考）
    pub target_price: Option<f64>,
    /// 币种
    pub currency: String,
}

/// 供应商报价。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupplierQuote {
    /// 报价 ID
    pub id: String,
    /// 关联询价单 ID
    pub inquiry_id: String,
    /// 供应商 ID
    pub supplier_id: String,
    /// 供应商名称
    pub supplier_name: String,
    /// 报价轮次（从 1 开始，每轮重新邀请供应商报价）
    pub round: u32,
    /// 行项目报价（与询价单行项目一一对应）
    pub items: Vec<SupplierQuoteItem>,
    /// 报价总金额
    pub total_amount: f64,
    /// 币种
    pub currency: String,
    /// 交期（可选）
    pub lead_time_days: Option<u32>,
    /// 报价有效期（天，可选）
    pub validity_days: Option<u32>,
    /// 备注（可选）
    pub note: Option<String>,
    /// 创建时间（Unix 秒）
    pub created_at: u64,
}

/// 供应商报价行项目。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupplierQuoteItem {
    /// 询价行项目索引
    pub inquiry_item_index: usize,
    /// 报价单价
    pub unit_price: f64,
    /// 报价总价
    pub total_price: f64,
    /// 备注（可选）
    pub note: Option<String>,
}

/// 比价结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ComparisonResult {
    /// 推荐供应商 ID
    pub recommended_supplier_id: String,
    /// 推荐供应商名称
    pub recommended_supplier_name: String,
    /// 推荐总金额
    pub recommended_total_amount: f64,
    /// 参与比价的供应商数量
    pub quote_count: usize,
    /// 是否满足比价门槛（≥2 家）
    pub meets_comparison_threshold: bool,
    /// 比价说明
    pub reason: String,
}

/// 询价单。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PurchaseInquiry {
    /// 询价单 ID
    pub id: String,
    /// 客户询盘号（可选，关联销售侧询盘）
    pub customer_inquiry_no: Option<String>,
    /// 客户名称
    pub customer_name: String,
    /// 行项目
    pub items: Vec<InquiryItem>,
    /// 询价总金额（预估，基于 target_price）
    pub estimated_amount: f64,
    /// 币种
    pub currency: String,
    /// 投标截止时间（Unix 秒，step1 备注）
    pub bid_deadline: Option<u64>,
    /// 要求回复时间（Unix 秒，step1 备注）
    pub reply_deadline: Option<u64>,
    /// 当前状态
    pub status: InquiryStatus,
    /// 已收到的报价
    pub quotes: Vec<SupplierQuote>,
    /// 比价结果（Compared 状态后填入）
    pub comparison: Option<ComparisonResult>,
    /// 关联采购申请单 ID（Awarded 后填入，step8 生成 PR）
    pub purchase_request_id: Option<String>,
    /// 中标供应商 ID（Awarded 后填入）
    pub winning_supplier_id: Option<String>,
    /// 中标报价 ID（Awarded 后填入）
    pub winning_quote_id: Option<String>,
    /// 当前报价轮次（从 1 开始，每轮重新邀请供应商）
    pub round: u32,
    /// 创建时间（Unix 秒）
    pub created_at: u64,
    /// 更新时间（Unix 秒）
    pub updated_at: u64,
    /// 备注
    pub note: Option<String>,
}

/// 比价金额门槛：≥2 万时必须比价（流程图 step3「金额超过 2 万进行比价议价」）。
pub const COMPARISON_THRESHOLD: f64 = 20_000.0;

impl PurchaseInquiry {
    /// 是否需要比价（总金额 ≥ 2 万）。
    pub fn requires_comparison(&self) -> bool {
        self.estimated_amount >= COMPARISON_THRESHOLD
    }

    /// 已收到报价的供应商数量。
    pub fn quote_count(&self) -> usize {
        self.quotes.len()
    }

    /// 是否满足比价门槛（≥2 家供应商报价）。
    pub fn meets_comparison_threshold(&self) -> bool {
        self.quotes.len() >= 2
    }

    /// 计算比价结果（按总金额从低到高推荐）。
    pub fn compute_comparison(&self) -> Option<ComparisonResult> {
        if self.quotes.is_empty() {
            return None;
        }
        // NaN 安全：单价缺失/异常时不 panic；全相等时推荐第一家（Ordering::Equal 稳定）。
        let Some(best) = self.quotes.iter().min_by(|a, b| {
            a.total_amount
                .partial_cmp(&b.total_amount)
                .unwrap_or(std::cmp::Ordering::Equal)
        }) else {
            return None;
        };
        let meets = self.quotes.len() >= 2;
        let reason = if self.estimated_amount >= COMPARISON_THRESHOLD {
            if meets {
                format!(
                    "金额 {} ≥ 比价门槛 {}，已收到 {} 家报价，推荐金额最低的 {}",
                    self.estimated_amount, COMPARISON_THRESHOLD, self.quotes.len(),
                    best.supplier_name
                )
            } else {
                format!(
                    "金额 {} ≥ 比价门槛 {}，但仅收到 {} 家报价，不满足比价门槛（需≥2 家），无法授单",
                    self.estimated_amount, COMPARISON_THRESHOLD, self.quotes.len()
                )
            }
        } else {
            format!(
                "金额 {} < 比价门槛 {}，无需比价，可直接授单给 {}",
                self.estimated_amount, COMPARISON_THRESHOLD, best.supplier_name
            )
        };
        Some(ComparisonResult {
            recommended_supplier_id: best.supplier_id.clone(),
            recommended_supplier_name: best.supplier_name.clone(),
            recommended_total_amount: best.total_amount,
            quote_count: self.quotes.len(),
            meets_comparison_threshold: meets,
            reason,
        })
    }

    /// 是否可授单（Compared 且比价通过，或金额<2 万且已有报价）。
    pub fn can_award(&self) -> bool {
        matches!(self.status, InquiryStatus::Compared)
            && self.comparison.as_ref().is_some_and(|c| c.meets_comparison_threshold)
            || (!self.requires_comparison() && !self.quotes.is_empty())
    }

    /// 开启新一轮报价（将状态重置为 Submitted，递增轮次）。
    pub fn start_new_round(&mut self) {
        self.round += 1;
        self.status = InquiryStatus::Sent;
        self.quotes.clear();
        self.comparison = None;
        self.winning_supplier_id = None;
        self.winning_quote_id = None;
        self.updated_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
    }

    /// 授单给指定供应商（仅在 Compared 状态且该供应商已报价时可操作）。
    pub fn award_to_supplier(&mut self, supplier_id: &str) -> Result<(), String> {
        if self.status != InquiryStatus::Compared {
            return Err(format!(
                "申请单 {} 当前状态为 {:?}，只有 Compared 状态可授单",
                self.id, self.status
            ));
        }
        let quote = self
            .quotes
            .iter()
            .find(|q| q.supplier_id == supplier_id)
            .ok_or_else(|| {
                format!(
                    "供应商 {} 未对申请单 {} 报价，无法授单",
                    supplier_id, self.id
                )
            })?;
        self.status = InquiryStatus::Awarded;
        self.winning_supplier_id = Some(supplier_id.to_string());
        self.winning_quote_id = Some(quote.id.clone());
        self.updated_at = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn inquiry(estimated_amount: f64) -> PurchaseInquiry {
        PurchaseInquiry {
            id: "INQ-001".into(),
            customer_inquiry_no: Some("CUST-INQ-001".into()),
            customer_name: "BuyerCo".into(),
            items: vec![InquiryItem {
                name: "阀门 DN50".into(),
                spec: Some("ISO 9001".into()),
                quantity: 10.0,
                unit: Some("台".into()),
                target_price: Some(1200.0),
                currency: "CNY".into(),
            }],
            estimated_amount,
            currency: "CNY".into(),
            bid_deadline: None,
            reply_deadline: None,
            status: InquiryStatus::Draft,
            quotes: Vec::new(),
            comparison: None,
            purchase_request_id: None,
            winning_supplier_id: None,
            winning_quote_id: None,
            round: 1,
            created_at: 0,
            updated_at: 0,
            note: None,
        }
    }

    fn quote(supplier_id: &str, supplier_name: &str, total_amount: f64) -> SupplierQuote {
        SupplierQuote {
            id: format!("QUOTE-{supplier_id}"),
            inquiry_id: "INQ-001".into(),
            supplier_id: supplier_id.into(),
            supplier_name: supplier_name.into(),
            round: 1,
            items: Vec::new(),
            total_amount,
            currency: "CNY".into(),
            lead_time_days: None,
            validity_days: None,
            note: None,
            created_at: 0,
        }
    }

    #[test]
    fn status_and_parse_roundtrip() {
        for s in [
            InquiryStatus::Draft,
            InquiryStatus::Sent,
            InquiryStatus::Quoted,
            InquiryStatus::Compared,
            InquiryStatus::Awarded,
            InquiryStatus::Closed,
        ] {
            assert_eq!(InquiryStatus::parse(s.as_str()).expect("parse"), s);
        }
        assert!(InquiryStatus::parse("Nope").is_err());
    }

    #[test]
    fn comparison_threshold() {
        assert!(inquiry(19_999.99).requires_comparison() == false);
        assert!(inquiry(20_000.0).requires_comparison());
        assert!(inquiry(50_000.0).requires_comparison());
    }

    #[test]
    fn comparison_recommends_lowest() {
        let mut inv = inquiry(30_000.0);
        inv.quotes.push(quote("S1", "Supplier A", 100.0));
        inv.quotes.push(quote("S2", "Supplier B", 80.0));
        inv.quotes.push(quote("S3", "Supplier C", 120.0));
        let comp = inv.compute_comparison().expect("comparison");
        assert_eq!(comp.recommended_supplier_id, "S2");
        assert_eq!(comp.recommended_total_amount, 80.0);
        assert_eq!(comp.quote_count, 3);
        assert!(comp.meets_comparison_threshold);
    }

    #[test]
    fn comparison_below_threshold_no_need() {
        let mut inv = inquiry(5_000.0);
        inv.quotes.push(quote("S1", "Supplier A", 100.0));
        let comp = inv.compute_comparison().expect("comparison");
        assert!(!comp.meets_comparison_threshold); // 只有1家，但金额<2万，无需比价
        assert!(inv.can_award()); // 金额<2万，有报价即可授单
    }

    #[test]
    fn comparison_above_threshold_insufficient_quotes() {
        let mut inv = inquiry(30_000.0);
        inv.quotes.push(quote("S1", "Supplier A", 100.0)); // 只有1家，金额≥2万
        let comp = inv.compute_comparison().expect("comparison");
        assert!(!comp.meets_comparison_threshold);
        assert!(!inv.can_award()); // 金额≥2万且仅1家报价，不可授单
    }

    #[test]
    fn status_terminal() {
        assert!(InquiryStatus::Awarded.is_terminal());
        assert!(InquiryStatus::Closed.is_terminal());
        assert!(!InquiryStatus::Draft.is_terminal());
    }

    #[test]
    fn start_new_round_resets_quotes_and_bumps_round() {
        let mut inv = inquiry(30_000.0);
        inv.status = InquiryStatus::Compared;
        inv.quotes.push(quote("S1", "Supplier A", 100.0));
        inv.quotes.push(quote("S2", "Supplier B", 80.0));
        inv.comparison = inv.compute_comparison();
        inv.winning_supplier_id = Some("S1".into());
        inv.winning_quote_id = Some("QUOTE-S1".into());
        assert_eq!(inv.round, 1);

        inv.start_new_round();

        assert_eq!(inv.round, 2);
        assert_eq!(inv.status, InquiryStatus::Sent);
        assert!(inv.quotes.is_empty());
        assert!(inv.comparison.is_none());
        assert!(inv.winning_supplier_id.is_none());
        assert!(inv.winning_quote_id.is_none());
    }

    #[test]
    fn award_to_supplier_requires_compared_status() {
        let mut inv = inquiry(30_000.0);
        inv.quotes.push(quote("S1", "Supplier A", 100.0));
        inv.status = InquiryStatus::Quoted;
        assert!(inv.award_to_supplier("S1").is_err());

        inv.status = InquiryStatus::Compared;
        assert!(inv.award_to_supplier("S1").is_ok());
    }

    #[test]
    fn award_to_supplier_requires_existing_quote() {
        let mut inv = inquiry(30_000.0);
        inv.status = InquiryStatus::Compared;
        inv.quotes.push(quote("S1", "Supplier A", 100.0));
        let err = inv.award_to_supplier("S9").expect_err("no quote from S9");
        assert!(err.contains("S9"));
        // 失败不改变状态
        assert_eq!(inv.status, InquiryStatus::Compared);
        assert!(inv.winning_supplier_id.is_none());

        inv.award_to_supplier("S1").expect("award");
        assert_eq!(inv.status, InquiryStatus::Awarded);
        assert_eq!(inv.winning_supplier_id.as_deref(), Some("S1"));
        assert_eq!(inv.winning_quote_id.as_deref(), Some("QUOTE-S1"));
    }
}

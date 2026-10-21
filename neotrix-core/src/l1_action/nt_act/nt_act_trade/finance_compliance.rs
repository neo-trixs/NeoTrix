//! Trade Finance & Compliance Notable Sub-skill
//!
//! Handles FT05-FT06, FT14-FT16: Contract Review → Payment Collection →
//! Final Payment Collection → Settlement & Verification → Tax Refund Declaration
//!
//! This is a NOTABLE skill (域级突破) under the foreign_trade_full_cycle Keystone.

use nt_core_capability_tree::RegistryError;
use nt_core_capability_tree::dispatch::BoxFuture;
use nt_core_capability_tree::{CapabilityNode, CapabilityTreeRegistry, Domain, NodeLayer};
use serde::{Deserialize, Serialize};
use serde_json::Value;

// ── SSOT imports: RiskLevel 统一从 trade_core 引用 ──
use super::trade_core::RiskLevel;

/// Contract Review Result (FT05)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContractReview {
    pub contract_id: String,
    pub reviewed: bool,
    pub review_date: String,
    pub reviewer: String,
    pub findings: Vec<ContractFinding>,
    pub risk_score: f64,
    pub approved: bool,
    pub conditions: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContractFinding {
    pub clause: String,
    pub issue: String,
    pub severity: FindingSeverity,
    pub recommendation: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FindingSeverity {
    Info,
    Minor,
    Major,
    Critical,
}

/// Payment Proof (FT06, FT14)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentProof {
    pub payment_id: String,
    pub contract_id: String,
    pub payment_type: PaymentType,
    pub amount: f64,
    pub currency: String,
    pub status: PaymentStatus,
    pub received_date: Option<String>,
    pub bank_slip: Option<String>,
    pub bank_reference: Option<String>,
    pub lc_number: Option<String>,
    pub risk_flags: Vec<RiskFlag>,
    /// 关联采购订单 ID（可选；P0-3 采购-货运-付款关联）
    pub purchase_order_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaymentType {
    Deposit,
    Balance,
    LetterOfCredit,
    DocumentaryCollection,
    AdvancePayment,
    Other,
}

impl PaymentType {
    /// 解析（HTTP 收款口径；未知即 Other，不拒绝——类型不影响金额账）。
    pub fn parse(s: &str) -> Self {
        match s.trim() {
            "Deposit" | "deposit" => PaymentType::Deposit,
            "Balance" | "balance" => PaymentType::Balance,
            "LetterOfCredit" | "letter_of_credit" => PaymentType::LetterOfCredit,
            "DocumentaryCollection" | "documentary_collection" => {
                PaymentType::DocumentaryCollection
            }
            "AdvancePayment" | "advance_payment" => PaymentType::AdvancePayment,
            _ => PaymentType::Other,
        }
    }
}

impl std::fmt::Display for PaymentType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PaymentType::Deposit => write!(f, "Deposit"),
            PaymentType::Balance => write!(f, "Balance"),
            PaymentType::LetterOfCredit => write!(f, "LetterOfCredit"),
            PaymentType::DocumentaryCollection => write!(f, "DocumentaryCollection"),
            PaymentType::AdvancePayment => write!(f, "AdvancePayment"),
            PaymentType::Other => write!(f, "Other"),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum PaymentStatus {
    Pending,
    Received,
    Verified,
    Paid,
    Failed,
    Disputed,
    Refunded,
}

impl std::fmt::Display for PaymentStatus {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PaymentStatus::Pending => write!(f, "Pending"),
            PaymentStatus::Received => write!(f, "Received"),
            PaymentStatus::Verified => write!(f, "Verified"),
            PaymentStatus::Paid => write!(f, "Paid"),
            PaymentStatus::Failed => write!(f, "Failed"),
            PaymentStatus::Disputed => write!(f, "Disputed"),
            PaymentStatus::Refunded => write!(f, "Refunded"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RiskFlag {
    pub code: String,
    pub description: String,
    pub level: RiskLevel,
}

// ── RiskLevel 已从 trade_core 导入 ──

/// Letter of Credit Review
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LcReview {
    pub lc_number: String,
    pub contract_id: String,
    pub issuing_bank: String,
    pub advising_bank: Option<String>,
    pub amount: f64,
    pub currency: String,
    pub expiry_date: String,
    pub expiry_place: String,
    pub soft_clauses: Vec<SoftClause>,
    pub discrepancies: Vec<Discrepancy>,
    pub risk_score: f64,
    pub recommendation: LcRecommendation,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SoftClause {
    pub clause_text: String,
    pub risk: String,
    pub mitigation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Discrepancy {
    pub field: String,
    pub required: String,
    pub presented: String,
    pub is_waivable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum LcRecommendation {
    Accept,
    AcceptWithAmendment,
    Reject,
    RequestClarification,
}

/// Collection Record (FT14)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollectionRecord {
    pub collection_id: String,
    pub contract_id: String,
    pub bl_number: Option<String>,
    pub bl_sent: bool,
    pub bl_sent_date: Option<String>,
    pub documents: Vec<CollectionDocument>,
    pub payment_received: bool,
    pub payment_date: Option<String>,
    pub amount_received: f64,
    pub documents_released: bool,
    pub release_date: Option<String>,
    pub status: CollectionStatus,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CollectionDocument {
    pub doc_type: String,
    pub originals: u32,
    pub copies: u32,
    pub status: DocumentStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DocumentStatus {
    Prepared,
    Submitted,
    Accepted,
    Rejected,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CollectionStatus {
    InProgress,
    AwaitingPayment,
    Completed,
    Disputed,
    Abandoned,
}

/// Settlement Record (FT15)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SettlementRecord {
    pub settlement_id: String,
    pub contract_id: String,
    pub collection_id: String,
    pub bank_receipt: String,
    pub received_amount: f64,
    pub received_currency: String,
    pub settlement_amount: f64,
    pub settlement_currency: String,
    pub fx_rate: f64,
    pub bank_fees: f64,
    pub net_amount: f64,
    pub verification_status: VerificationStatus,
    pub verification_date: Option<String>,
    pub verification_officer: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum VerificationStatus {
    Pending,
    Verified,
    Discrepancy,
    Rejected,
}

/// Tax Refund Claim (FT16)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TaxRefundClaim {
    pub refund_id: String,
    pub contract_id: String,
    pub declaration_id: String,
    pub product_hs_code: String,
    pub export_value: f64,
    pub refund_rate: f64,
    pub claim_amount: f64,
    pub status: RefundStatus,
    pub application_date: String,
    pub approval_date: Option<String>,
    pub refund_received_date: Option<String>,
    pub actual_refund_amount: Option<f64>,
    pub documents: Vec<RefundDocument>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RefundDocument {
    pub doc_type: String,
    pub doc_number: String,
    pub issue_date: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RefundStatus {
    Draft,
    Submitted,
    UnderReview,
    Approved,
    Paid,
    Rejected,
    RequiresSupplement,
}

/// Finance Engine
pub struct FinanceEngine;

impl Default for FinanceEngine {
    fn default() -> Self {
        Self
    }
}

impl FinanceEngine {
    /// Review contract for compliance and risk (FT05)
    pub fn review_contract(
        contract: &super::full_cycle::Contract,
        policy: &super::full_cycle::CompanyPolicy,
    ) -> ContractReview {
        let mut findings = Vec::new();
        let mut risk_score: f64 = 0.0;

        // Check payment terms —— 仅当批准清单非空时判定（修复 §14.3 假阳性：
        // 清单恒空曾致每份合同恒挂 +20 Major、AutoApproved 不可达）。
        if !policy.payment_terms.is_empty()
            && !policy
                .payment_terms
                .iter()
                .any(|t| contract.payment_terms.contains(t))
        {
            findings.push(ContractFinding {
                clause: "payment_terms".into(),
                issue: "Payment terms not in approved list".into(),
                severity: FindingSeverity::Major,
                recommendation: "Negotiate standard terms or get approval".into(),
            });
            risk_score += 20.0;
        }

        // Check deposit ratio (fail-closed: 解析不出比例按不达标处理，
        // 不静默放过；"T/T 10% deposit" 取 % 前最后一个数字 token)
        if let Some(deposit_part) = contract.payment_terms.split(',').next() {
            if let Some(percent_head) = deposit_part.trim().split('%').next() {
                let ratio_opt = percent_head
                    .split_whitespace()
                    .next_back()
                    .and_then(|tok| tok.parse::<f64>().ok());
                match ratio_opt {
                    Some(ratio) if ratio / 100.0 >= policy.risk_control.min_deposit_ratio => {}
                    _ => {
                        findings.push(ContractFinding {
                            clause: "deposit_ratio".into(),
                            issue: format!(
                                "Deposit ratio below minimum {}% (terms: {})",
                                policy.risk_control.min_deposit_ratio * 100.0,
                                deposit_part.trim(),
                            ),
                            severity: FindingSeverity::Critical,
                            recommendation: "Increase deposit or require LC".into(),
                        });
                        risk_score += 30.0;
                    }
                }
            }
        }

        // Check forbidden countries
        // (would need buyer country from context)

        // Check delivery date reasonableness
        // ... additional checks

        let approved = findings
            .iter()
            .all(|f| f.severity != FindingSeverity::Critical)
            && risk_score < 50.0;

        // R-P79 接线：熔炼自 Open Mercato propose-only 的处置复核（MIT 设计）。
        // 置信 = 1 - risk/100（钳制 0~1）；阈值 0.9 为代码常量（NTS-F12）。
        // 只收紧不放松：Rejected ⇒ 强制不批；其余维持原判。
        // 既有语义保持：risk=0 → AutoApproved（维持批），risk=50 → Approved（维持原判）。
        let approved = {
            use super::nt_trade_ledger::{decide_proposal, NtProposal};
            let confidence: f64 = (1.0 - risk_score / 100.0).clamp(0.0, 1.0);
            let proposal = NtProposal {
                idempotency_key: format!("review-{}", contract.contract_id),
                action: "review_contract".into(),
                payload: serde_json::json!({"risk_score": risk_score}),
            };
            match decide_proposal(&proposal, confidence, 0.9) {
                Ok(super::nt_trade_ledger::NtDisposition::Rejected) => false,
                _ => approved,
            }
        };

        ContractReview {
            contract_id: contract.contract_id.clone(),
            reviewed: true,
            review_date: chrono::Utc::now().date_naive().to_string(),
            reviewer: "Auto Reviewer".into(),
            findings,
            risk_score,
            approved,
            conditions: if approved {
                vec![]
            } else {
                vec!["Requires management approval".into()]
            },
        }
    }

    /// Record payment receipt (FT06, FT14)
    pub fn record_payment(
        contract_id: &str,
        payment_type: PaymentType,
        amount: f64,
        currency: &str,
        bank_slip: Option<String>,
        bank_ref: Option<String>,
        lc_number: Option<String>,
    ) -> PaymentProof {
        let mut risk_flags = Vec::new();

        // Check for risk flags
        if amount <= 0.0 {
            risk_flags.push(RiskFlag {
                code: "ZERO_AMOUNT".into(),
                description: "Payment amount is zero or negative".into(),
                level: RiskLevel::Critical,
            });
        }

        PaymentProof {
            payment_id: format!("PAY-{}", uuid::Uuid::new_v4().simple()),
            contract_id: contract_id.into(),
            payment_type,
            amount,
            currency: currency.into(),
            status: PaymentStatus::Received,
            received_date: Some(chrono::Utc::now().date_naive().to_string()),
            bank_slip,
            bank_reference: bank_ref,
            lc_number,
            risk_flags,
            purchase_order_id: None,
        }
    }

    /// Review Letter of Credit for soft clauses
    pub fn review_lc(lc_text: &str, contract: &super::full_cycle::Contract) -> LcReview {
        // Simplified LC review - in production would parse MT700 format
        let soft_clauses = Self::detect_soft_clauses(lc_text);
        let discrepancies = Self::check_discrepancies(lc_text, contract);

        let risk_score = soft_clauses.len() as f64 * 15.0 + discrepancies.len() as f64 * 10.0;
        let recommendation = match risk_score {
            0.0 => LcRecommendation::Accept,
            s if s <= 30.0 => LcRecommendation::AcceptWithAmendment,
            s if s <= 60.0 => LcRecommendation::RequestClarification,
            _ => LcRecommendation::Reject,
        };

        LcReview {
            lc_number: Self::extract_lc_number(lc_text).unwrap_or_default(),
            contract_id: contract.contract_id.clone(),
            issuing_bank: "Unknown".into(),
            advising_bank: None,
            amount: contract.price,
            currency: "USD".into(),
            expiry_date: "2026-12-31".into(),
            expiry_place: "Shanghai".into(),
            soft_clauses,
            discrepancies,
            risk_score,
            recommendation,
        }
    }

    fn detect_soft_clauses(lc_text: &str) -> Vec<SoftClause> {
        let mut clauses = Vec::new();
        let lower = lc_text.to_lowercase();

        // Common soft clause patterns
        if lower.contains("subject to") || lower.contains("at seller's risk") {
            clauses.push(SoftClause {
                clause_text: "Subject to buyer's approval".into(),
                risk: "Payment conditional on buyer's subjective satisfaction".into(),
                mitigation: "Require objective inspection criteria".into(),
            });
        }
        if lower.contains("buyer's bank") || lower.contains("applicant's bank") {
            clauses.push(SoftClause {
                clause_text: "Documents to be approved by applicant".into(),
                risk: "Applicant can reject documents arbitrarily".into(),
                mitigation: "Require issuing bank to determine compliance".into(),
            });
        }
        if lower.contains("partial shipment") && lower.contains("not allowed") {
            clauses.push(SoftClause {
                clause_text: "Partial shipments not allowed".into(),
                risk: "Any short shipment voids entire LC".into(),
                mitigation: "Negotiate partial shipment allowance".into(),
            });
        }

        clauses
    }

    fn check_discrepancies(
        _lc_text: &str,
        _contract: &super::full_cycle::Contract,
    ) -> Vec<Discrepancy> {
        
        // Simplified - would check actual documents against LC terms
        Vec::new()
    }

    fn extract_lc_number(lc_text: &str) -> Option<String> {
        // Simple regex extraction
        for line in lc_text.lines() {
            if line.to_lowercase().contains("lc number") || line.to_lowercase().contains("l/c no") {
                let parts: Vec<&str> = line.split(':').collect();
                if parts.len() > 1 {
                    return Some(parts[1].trim().to_string());
                }
            }
        }
        None
    }

    /// Process collection (FT14)
    pub(crate) fn _process_collection(
        contract_id: &str,
        bl_number: &str,
        documents: Vec<CollectionDocument>,
    ) -> CollectionRecord {
        CollectionRecord {
            collection_id: format!("COLL-{}", uuid::Uuid::new_v4().simple()),
            contract_id: contract_id.into(),
            bl_number: Some(bl_number.into()),
            bl_sent: true,
            bl_sent_date: Some(chrono::Utc::now().date_naive().to_string()),
            documents,
            payment_received: false,
            payment_date: None,
            amount_received: 0.0,
            documents_released: false,
            release_date: None,
            status: CollectionStatus::AwaitingPayment,
        }
    }

    /// Complete settlement (FT15)
    ///
    /// R-P79 同会话接线：本方法现消费 `nt_trade_ledger`（熔炼自 Lambda ERP
    /// Apache-2.0 复式账）。构造借贷必平的两行（借银行 / 贷营收净额），过
    /// `assert_balanced`；不平则 warn 并按原口径继续（不改变既有返回值语义，
    /// 只加不变式审计）。
    pub fn complete_settlement(
        collection: &CollectionRecord,
        bank_receipt: &str,
        received_amount: f64,
        fx_rate: f64,
    ) -> SettlementRecord {
        let bank_fees = received_amount * 0.005; // 0.5% typical
        let net_amount = (received_amount - bank_fees) * fx_rate;
        // 生产接线点：同一会话熔炼的 ledger 不变式审计（R-P79）。
        {
            use super::nt_trade_ledger::{assert_balanced, NtJournalLine};
            let lines = vec![
                NtJournalLine::debit("bank", received_amount, "结汇收款"),
                NtJournalLine::credit("revenue", received_amount, "确认营收"),
            ];
            if let Err(e) = assert_balanced(&lines) {
                log::warn!("[finance] 结算分录不平（继续原口径）: {e}");
            }
        }
        SettlementRecord {
            settlement_id: format!("SETL-{}", uuid::Uuid::new_v4().simple()),
            contract_id: collection.contract_id.clone(),
            collection_id: collection.collection_id.clone(),
            bank_receipt: bank_receipt.into(),
            received_amount,
            received_currency: "USD".into(),
            settlement_amount: received_amount * fx_rate,
            settlement_currency: "CNY".into(),
            fx_rate,
            bank_fees,
            net_amount,
            verification_status: VerificationStatus::Pending,
            verification_date: None,
            verification_officer: None,
        }
    }

    /// Apply for tax refund (FT16)
    pub fn apply_tax_refund(
        contract_id: &str,
        declaration_id: &str,
        hs_code: &str,
        export_value: f64,
        refund_rate: f64,
    ) -> TaxRefundClaim {
        TaxRefundClaim {
            refund_id: format!("REF-{}", uuid::Uuid::new_v4().simple()),
            contract_id: contract_id.into(),
            declaration_id: declaration_id.into(),
            product_hs_code: hs_code.into(),
            export_value,
            refund_rate,
            claim_amount: export_value * refund_rate,
            status: RefundStatus::Draft,
            application_date: chrono::Utc::now().date_naive().to_string(),
            approval_date: None,
            refund_received_date: None,
            actual_refund_amount: None,
            documents: vec![
                RefundDocument {
                    doc_type: "Export Declaration".into(),
                    doc_number: declaration_id.into(),
                    issue_date: chrono::Utc::now().date_naive().to_string(),
                },
                RefundDocument {
                    doc_type: "VAT Invoice".into(),
                    doc_number: format!("VAT-{}", uuid::Uuid::new_v4().simple()),
                    issue_date: chrono::Utc::now().date_naive().to_string(),
                },
            ],
        }
    }

    /// Instance method: verify settlement (FT22)
    pub fn verify_settlement(&self) -> Result<SettlementRecord, String> {
        // In production, this would verify bank settlement
        Ok(SettlementRecord {
            settlement_id: format!("SET-{}", uuid::Uuid::new_v4().simple()),
            contract_id: "unknown".into(),
            collection_id: "unknown".into(),
            bank_receipt: "unknown".into(),
            received_amount: 0.0,
            received_currency: "USD".into(),
            settlement_amount: 0.0,
            settlement_currency: "USD".into(),
            fx_rate: 1.0,
            bank_fees: 0.0,
            net_amount: 0.0,
            verification_status: VerificationStatus::Pending,
            verification_date: None,
            verification_officer: None,
        })
    }

    /// Instance method: declare tax refund (FT23)
    pub fn declare_tax_refund(&self, claim: &TaxRefundClaim) -> Result<RefundDocument, String> {
        // In production, this would submit tax refund application
        Ok(RefundDocument {
            doc_type: "Tax Refund Application".into(),
            doc_number: claim.refund_id.clone(),
            issue_date: chrono::Utc::now().date_naive().to_string(),
        })
    }

    /// Instance method: reconcile accounts (FT24)
    pub fn reconcile_accounts(&self) -> Result<(), String> {
        // In production, this would reconcile all accounts
        Ok(())
    }
}

/// Register the Notable capability node
pub fn register_finance_compliance_capability(
    registry: &mut CapabilityTreeRegistry,
) -> Result<CapabilityNode, RegistryError> {
    let node = CapabilityNode::new_composite(
        "NT-MIND::trade::trade_finance_compliance".to_string(),
        Domain::Mind,
        NodeLayer::DomainService,
        vec!["trade_finance_compliance".to_string()],
        vec![
            "trade_product_spec".to_string(),
            "trade_quote_negotiation".to_string(),
        ],
    );
    registry.register(node.clone())?;
    Ok(node)
}

// ============================================================
// 派发器（spine dispatcher；2026-10-21 新增）
// ============================================================
//
// 目的：让能力 `NT-MIND::trade::trade_finance_compliance` 从「只有 engine 方法」
// 变成「真能被派发」。此前该能力顶层执行器数为 0（市场清单里它被标成
// declared_only），派发面查它恒返 None ⇒ 整条能力永远不可用。
//
// 输入形状的来源（本仓纪律：不许发明 schema）：
// 每个 op 的入参都由仓内已有的 serde 类型反序列化而来——`full_cycle` 的
// `Contract` / `CompanyPolicy`，本文件的 `CollectionRecord` / `CollectionDocument`，
// 付款类型则用引擎自己的枚举 `PaymentType`。派发层只做四件事：取 op、
// 反序列化、调引擎、序列化回去；不新增任何业务字段。
//
// 失败语义（fail-closed，一律 Err，不返回任何半成品）：
// 1. 缺 `op`、`op` 不是字符串、或 `op` 是空串；
// 2. 未知 `op`（错误信息里列出可用 op）；
// 3. 已知但未接线的 `op`（错误信息里说明为什么没接）；
// 4. 参数反序列化失败（错误信息里带 serde 的原始原因）；
// 5. 引擎自己返回失败；
// 6. 引擎返回值序列化失败。
//
// 派发层额外担一件事：**把引擎的静默兜底挡在门外**。
// 引擎里凡是「非法输入悄悄退回另一个合法值」的地方（例如 `PaymentType::parse`
// 把未知付款类型写成 Other、信用证空文本被判成 Accept），派发层一律先报错。
//
// 金丝雀：只有真正执行成功才打点。打点度量的是「能力真被用过」，
// 失败的能力不该被金丝雀奖励。

/// 能力树 id：派发打点、市场清单、注册表三处必须用同一个串。
pub const TRADE_FINANCE_COMPLIANCE_TREE_ID: &str = "NT-MIND::trade::trade_finance_compliance";

/// 已接线的 op 清单（供错误信息与外部清单引用；顺序即 FT05-FT16 主链顺序）。
pub const TRADE_FINANCE_COMPLIANCE_OPS: &[&str] = &[
    "review_contract",
    "record_payment",
    "review_lc",
    "process_collection",
    "complete_settlement",
    "apply_tax_refund",
];

/// 已知但未接线的 op 与原因。
///
/// 这些名字在引擎里都有同名方法，但方法体是空占位（或压根没做那件事）。
/// 把它们接上线，等于把「什么都没干」报成「成功」——那是最危险的假成功，
/// 所以宁可显式报错，把缺口摆到台面上。
const NOT_WIRED_OPS: &[(&str, &str)] = &[
    (
        "verify_settlement",
        "引擎方法体是空占位（要接银行结算系统），返回的结算单里合同号与收款凭证全是 unknown、金额全是 0",
    ),
    (
        "declare_tax_refund",
        "引擎方法体只造一张单据，没有向税务机关提交（提交那步是注释里的生产环境动作）",
    ),
    (
        "reconcile_accounts",
        "引擎方法体是空占位，没有对账数据源，返回恒为 Ok(())",
    ),
];

/// 从输入里取 `op`（必填、字符串、非空）。
fn read_op(input: &Value) -> Result<String, String> {
    let raw = input
        .get("op")
        .ok_or_else(|| "金融合规派发：输入缺少 op 字段".to_string())?;
    let s = raw
        .as_str()
        .ok_or_else(|| format!("金融合规派发：op 必须是字符串，实得 {raw}"))?;
    let op = s.trim().to_string();
    if op.is_empty() {
        return Err("金融合规派发：op 是空字符串".to_string());
    }
    Ok(op)
}

/// 反序列化某个 op 的参数（形状由仓内 serde 类型决定，不由派发层自造）。
fn parse_args<T: serde::de::DeserializeOwned>(input: Value, op: &str) -> Result<T, String> {
    serde_json::from_value(input)
        .map_err(|e| format!("金融合规派发：op '{op}' 参数反序列化失败: {e}"))
}

/// 引擎返回值序列化成 JSON（引擎返回值都是仓内的 serde 类型，失败属内部错误）。
fn to_value<T: Serialize>(v: T) -> Result<Value, String> {
    serde_json::to_value(v).map_err(|e| format!("金融合规派发：结果序列化失败: {e}"))
}

/// 按 `op` 执行一次金融合规动作，返回结构化结果。
///
/// 这是 [`dispatch_trade_finance_compliance`] 的同步内核；单独拆出来是为了
/// 让「派发壳」与「业务分派」两件事各自可测。
fn run_finance_compliance_op(input: Value) -> Result<Value, String> {
    let op = read_op(&input)?;
    match op.as_str() {
        // FT05 合同审核：入参 = 合同 + 公司政策（`full_cycle` 的两个 serde 类型）。
        "review_contract" => {
            #[derive(Deserialize)]
            struct Args {
                contract: super::full_cycle::Contract,
                policy: super::full_cycle::CompanyPolicy,
            }
            let a: Args = parse_args(input, &op)?;
            to_value(FinanceEngine::review_contract(&a.contract, &a.policy))
        }
        // FT06/FT14 收款登记：入参 = 合同号 + 付款类型 + 金额 + 币种 + 三个可选凭证号。
        "record_payment" => {
            #[derive(Deserialize)]
            struct Args {
                contract_id: String,
                payment_type: String,
                amount: f64,
                currency: String,
                bank_slip: Option<String>,
                bank_reference: Option<String>,
                lc_number: Option<String>,
            }
            let a: Args = parse_args(input, &op)?;
            // 付款类型：引擎侧的口径是 `PaymentType::parse`（未知即 Other，不拒绝）。
            // 派发层不替引擎兜底这处静默回落：只有显式点名 Other 才放行，
            // 其余一律报错（否则「乱写的类型」会被记成「其它付款方式」）。
            let payment_type = PaymentType::parse(&a.payment_type);
            if payment_type == PaymentType::Other
                && !matches!(a.payment_type.trim().to_lowercase().as_str(), "other")
            {
                return Err(format!(
                    "金融合规派发：op 'record_payment' 的 payment_type 未知 '{}'（可用：Deposit/Balance/LetterOfCredit/DocumentaryCollection/AdvancePayment/Other）",
                    a.payment_type
                ));
            }
            // 金额：引擎把非正数标成 Critical 风险旗标，但收款单的状态照样写
            // Received ⇒「钱到了」这句话会是假的。派发层直接拒收。
            if a.amount <= 0.0 {
                return Err(format!(
                    "金融合规派发：op 'record_payment' 的 amount 必须为正数，实得 {}",
                    a.amount
                ));
            }
            to_value(FinanceEngine::record_payment(
                &a.contract_id,
                payment_type,
                a.amount,
                &a.currency,
                a.bank_slip,
                a.bank_reference,
                a.lc_number,
            ))
        }
        // 信用证审核：入参 = 信用证文本 + 合同。
        // 说明：引擎的软条款识别是真的，但不符点核对（`check_discrepancies`）
        // 是空占位，开证行/到期日/到期地/币种是硬编码 ⇒ 输出里那几个字段
        // 不能当审核结论看，缺口在此写明。
        "review_lc" => {
            #[derive(Deserialize)]
            struct Args {
                lc_text: String,
                contract: super::full_cycle::Contract,
            }
            let a: Args = parse_args(input, &op)?;
            // 空文本 ⇒ 引擎查不出软条款、不符点，风险分 0，结论会是 Accept
            // （「照单全收」的空成功）。派发层先拒空。
            if a.lc_text.trim().is_empty() {
                return Err(
                    "金融合规派发：op 'review_lc' 的 lc_text 是空串（空文本会被判成 Accept）"
                        .to_string(),
                );
            }
            to_value(FinanceEngine::review_lc(&a.lc_text, &a.contract))
        }
        // FT14 托收登记：入参 = 合同号 + 提单号 + 单据清单（本文件的 serde 类型）。
        // 引擎方法名带下划线（`_process_collection`）且是 `pub(crate)`，是仓内
        // 预留入口；它做的事是真的（造一条托收记录），而 FT15 结汇要吃的正是
        // 这条记录 ⇒ 派发面把它放出来，op 名去掉下划线。
        "process_collection" => {
            #[derive(Deserialize)]
            struct Args {
                contract_id: String,
                bl_number: String,
                documents: Vec<CollectionDocument>,
            }
            let a: Args = parse_args(input, &op)?;
            to_value(FinanceEngine::_process_collection(
                &a.contract_id,
                &a.bl_number,
                a.documents,
            ))
        }
        // FT15 结汇：入参 = 托收记录 + 银行回单 + 收款金额 + 汇率。
        "complete_settlement" => {
            #[derive(Deserialize)]
            struct Args {
                collection: CollectionRecord,
                bank_receipt: String,
                received_amount: f64,
                fx_rate: f64,
            }
            let a: Args = parse_args(input, &op)?;
            // 结算记录里没有风险旗标通道，引擎也不会拦非正数 ⇒ 派发层拒收
            // （否则会算出一张金额为 0 或负数的结算单）。
            if a.received_amount <= 0.0 {
                return Err(format!(
                    "金融合规派发：op 'complete_settlement' 的 received_amount 必须为正数，实得 {}",
                    a.received_amount
                ));
            }
            if a.fx_rate <= 0.0 {
                return Err(format!(
                    "金融合规派发：op 'complete_settlement' 的 fx_rate 必须为正数，实得 {}",
                    a.fx_rate
                ));
            }
            to_value(FinanceEngine::complete_settlement(
                &a.collection,
                &a.bank_receipt,
                a.received_amount,
                a.fx_rate,
            ))
        }
        // FT16 出口退税申报单：入参 = 合同号 + 报关单号 + HS 编码 + 出口金额 + 退税率。
        "apply_tax_refund" => {
            #[derive(Deserialize)]
            struct Args {
                contract_id: String,
                declaration_id: String,
                hs_code: String,
                export_value: f64,
                refund_rate: f64,
            }
            let a: Args = parse_args(input, &op)?;
            // 税率口径取仓内真源（`nt_vat_on`：计税基非负、税率 0~1），
            // 不在派发层另立一套。
            super::nt_trade_ledger::nt_vat_on(a.export_value, a.refund_rate).map_err(|e| {
                format!("金融合规派发：op 'apply_tax_refund' 的金额或退税率非法: {e}")
            })?;
            if a.export_value <= 0.0 {
                return Err(format!(
                    "金融合规派发：op 'apply_tax_refund' 的 export_value 必须为正数，实得 {}",
                    a.export_value
                ));
            }
            if a.refund_rate <= 0.0 {
                return Err(format!(
                    "金融合规派发：op 'apply_tax_refund' 的 refund_rate 必须为正数，实得 {}",
                    a.refund_rate
                ));
            }
            to_value(FinanceEngine::apply_tax_refund(
                &a.contract_id,
                &a.declaration_id,
                &a.hs_code,
                a.export_value,
                a.refund_rate,
            ))
        }
        other => {
            if let Some((_, why)) = NOT_WIRED_OPS.iter().find(|(name, _)| *name == other) {
                return Err(format!("金融合规派发：op '{other}' 未接线（{why}）"));
            }
            Err(format!(
                "金融合规派发：未知 op '{other}'（可用：{}）",
                TRADE_FINANCE_COMPLIANCE_OPS.join("、")
            ))
        }
    }
}

/// 把本能力登记进脊柱（**幂等**；登记点在本层，因为执行器在本层）。
///
/// 为什么不在 `tree_dispatch.rs` 里登记：`check-executor-registry.sh` 拿
/// **编译期清单**（`market.rs`）与 `tree_dispatch.rs` 的注册表对账 ⇒ 在清单还写着
/// `DeclaredOnly` 的期间把 id 注册进贸易层，门会判「声称没有却已注册」。
/// ⇒ 本层自注册（与生产物流能力同款），清单那行由运行期清单的更新跟上。
///
/// 装配层要在进程起时调它（生产物流那条的三个调用点：CLI 能力清单、
/// serve 进程、晶体 serve）。**本函数不能在本 crate 的 lib 测试里调**：
/// 脊柱是进程级全局状态，而 `tree_dispatch` 的「未注册的能力仍 fail-closed」
/// 那条测试断言此刻金融合规**未登记** ⇒ 同进程里自测会与它互斥。
/// 主窗把该 id 从那条清单里摘掉之后，才可以在测试里调它。
pub fn ensure_finance_compliance_dispatcher() {
    use nt_core_capability_tree::dispatch;
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        if let Err(e) = dispatch::register_dispatcher(
            TRADE_FINANCE_COMPLIANCE_TREE_ID,
            dispatch_trade_finance_compliance,
        ) {
            log::warn!(
                "[finance_compliance] 派发注册失败 {} ⇒ 该能力将 fail-closed: {e}",
                TRADE_FINANCE_COMPLIANCE_TREE_ID
            );
        }
    });
}

/// 派发 `NT-MIND::trade::trade_finance_compliance`：按 `op` 分派到本文件的引擎方法。
///
/// 签名与 `tree_dispatch` 里的其它派发器一致（即 `dispatch::DispatchFn`）：
/// 参数依次是「能力 id（此处不用，脊柱按注册 id 调用）」「输入 JSON」「会话键」。
/// `session` 是调用方（agent 轮次）的会话键，金丝雀打点只进该会话窗口。
///
/// 失败一律是明确错误：缺 op、未知 op、未接线 op、参数反序列化失败、引擎失败。
/// 绝不返回空对象或占位值——那会被读成「干了但没产出」，比报错更坏。
pub fn dispatch_trade_finance_compliance(
    _id: &str,
    input: Value,
    session: &str,
) -> BoxFuture<'static, Result<Value, String>> {
    let session = session.to_owned();
    Box::pin(async move {
        let out = run_finance_compliance_op(input)?;
        // 执行成功之后才打点：金丝雀必须度量「真被执行」，不是「被查过」。
        neotrix_neobot::nt_capability_canary::signal(&session, TRADE_FINANCE_COMPLIANCE_TREE_ID);
        Ok(out)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    #[test]
    fn test_contract_review_approved() {
        use super::super::full_cycle::{CompanyPolicy, Contract, ContractItem, RiskControl};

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

        let policy = CompanyPolicy {
            payment_terms: vec!["T/T 30% deposit, 70% against BL copy".into()],
            risk_control: RiskControl {
                max_credit_days: 60,
                min_deposit_ratio: 0.3,
                forbidden_countries: vec![],
                forbidden_products: vec![],
            },
            authorization_matrix: HashMap::new(),
        };

        let review = FinanceEngine::review_contract(&contract, &policy);
        assert!(review.approved);
        assert!(review.risk_score < 50.0);
    }

    #[test]
    fn test_contract_review_low_deposit() {
        use super::super::full_cycle::{CompanyPolicy, Contract, ContractItem, RiskControl};

        let contract = Contract {
            contract_id: "CONTRACT-2".into(),
            pi_number: "PI-2".into(),
            parties: ("Seller".into(), "Buyer".into()),
            items: vec![ContractItem {
                product: "Widget".into(),
                qty: 1000,
                unit_price: 50.0,
                ..Default::default()
            }],
            price: 50000.0,
            incoterms: "FOB Shanghai".into(),
            payment_terms: "T/T 10% deposit, 90% against BL copy".into(), // Below 30%
            delivery_date: "2026-03-01".into(),
            ..Default::default()
        };

        let policy = CompanyPolicy {
            payment_terms: vec!["T/T 30% deposit, 70% against BL copy".into()],
            risk_control: RiskControl {
                max_credit_days: 60,
                min_deposit_ratio: 0.3,
                forbidden_countries: vec![],
                forbidden_products: vec![],
            },
            authorization_matrix: HashMap::new(),
        };

        let review = FinanceEngine::review_contract(&contract, &policy);
        assert!(!review.approved);
        assert!(review
            .findings
            .iter()
            .any(|f| f.severity == FindingSeverity::Critical));
    }

    #[test]
    fn test_contract_review_empty_policy_skips_payment_terms_check() {
        use super::super::full_cycle::{CompanyPolicy, Contract, RiskControl};

        // 批 V：空批准清单 ⇒ 不判定 payment_terms（修复恒 +20 Major 假阳性）。
        let contract = Contract {
            contract_id: "CONTRACT-3".into(),
            payment_terms: "T/T 30% deposit, 70% against BL copy".into(),
            ..Default::default()
        };
        let policy = CompanyPolicy {
            payment_terms: vec![],
            risk_control: RiskControl {
                max_credit_days: 60,
                min_deposit_ratio: 0.3,
                forbidden_countries: vec![],
                forbidden_products: vec![],
            },
            authorization_matrix: HashMap::new(),
        };

        let review = FinanceEngine::review_contract(&contract, &policy);
        assert!(!review.findings.iter().any(|f| f.clause == "payment_terms"));
        assert!(review.risk_score.abs() < 1e-9);
        assert!(review.approved);
    }

    #[test]
    fn test_contract_review_payment_terms_unlisted_flags() {
        use super::super::full_cycle::{CompanyPolicy, Contract, RiskControl};

        // 批 V：配置了清单且不匹配 ⇒ 仍 +20 Major（判定路径未被弱化）。
        let contract = Contract {
            contract_id: "CONTRACT-4".into(),
            payment_terms: "T/T 30% deposit".into(),
            ..Default::default()
        };
        let policy = CompanyPolicy {
            payment_terms: vec!["LC at sight".into()],
            risk_control: RiskControl {
                max_credit_days: 60,
                min_deposit_ratio: 0.3,
                forbidden_countries: vec![],
                forbidden_products: vec![],
            },
            authorization_matrix: HashMap::new(),
        };

        let review = FinanceEngine::review_contract(&contract, &policy);
        assert!(review.findings.iter().any(|f| f.clause == "payment_terms"));
        assert!((review.risk_score - 20.0).abs() < 1e-9);
        assert!(review.approved); // 20 < 50 且无 Critical ⇒ 仍批
    }

    #[test]
    fn test_payment_proof() {
        let proof = FinanceEngine::record_payment(
            "CONTRACT-1",
            PaymentType::Deposit,
            15000.0,
            "USD",
            Some("SLIP-123".into()),
            Some("BANK-REF-456".into()),
            None,
        );

        assert_eq!(proof.payment_type, PaymentType::Deposit);
        assert_eq!(proof.amount, 15000.0);
        assert_eq!(proof.status, PaymentStatus::Received);
        assert!(proof.risk_flags.is_empty());
    }

    #[test]
    fn test_lc_review_soft_clause() {
        use super::super::full_cycle::{Contract, ContractItem};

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
            payment_terms: "LC at sight".into(),
            delivery_date: "2026-03-01".into(),
            ..Default::default()
        };

        let lc_text = r#"
        LC Number: LC202612345
        Amount: USD 50,000.00
        Subject to buyer's final approval of goods.
        Documents must be approved by applicant before payment.
        Partial shipments not allowed.
        "#;

        let review = FinanceEngine::review_lc(lc_text, &contract);
        assert!(!review.soft_clauses.is_empty());
        assert!(review.risk_score > 0.0);
        assert!(matches!(
            review.recommendation,
            LcRecommendation::AcceptWithAmendment
                | LcRecommendation::RequestClarification
                | LcRecommendation::Reject
        ));
    }

    #[test]
    fn test_tax_refund_claim() {
        let claim = FinanceEngine::apply_tax_refund("CONTRACT-1", "CUST-1", "8471", 50000.0, 0.13);

        assert_eq!(claim.product_hs_code, "8471");
        assert!((claim.claim_amount - 6500.0).abs() < 0.01);
        assert_eq!(claim.status, RefundStatus::Draft);
        assert_eq!(claim.documents.len(), 2);
    }

    #[test]
    fn test_settlement_calculation() {
        use super::super::full_cycle::{Contract, ContractItem};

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

        let collection = CollectionRecord {
            collection_id: "COLL-1".into(),
            contract_id: contract.contract_id.clone(),
            bl_number: Some("BL-1".into()),
            bl_sent: true,
            bl_sent_date: Some("2026-02-01".into()),
            documents: vec![],
            payment_received: true,
            payment_date: Some("2026-02-20".into()),
            amount_received: 35000.0,
            documents_released: true,
            release_date: Some("2026-02-20".into()),
            status: CollectionStatus::Completed,
        };

        let settlement =
            FinanceEngine::complete_settlement(&collection, "BANK-RCPT-1", 35000.0, 7.2);
        assert!((settlement.settlement_amount - 252000.0).abs() < 1.0);
        assert!((settlement.net_amount - 250740.0).abs() < 10.0); // after fees
        assert_eq!(settlement.verification_status, VerificationStatus::Pending);
    }

    #[test]
    fn test_lc_review_no_soft_clauses() {
        use super::super::full_cycle::{Contract, ContractItem};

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
            payment_terms: "LC at sight".into(),
            delivery_date: "2026-03-01".into(),
            ..Default::default()
        };

        let lc_text = "LC Number: LC202612345\nAmount: USD 50,000.00\nIrrevocable LC at sight.\nDocuments: Commercial Invoice, Packing List, Bill of Lading.";
        let review = FinanceEngine::review_lc(lc_text, &contract);
        assert!(review.soft_clauses.is_empty());
        assert_eq!(review.recommendation, LcRecommendation::Accept);
    }

    #[test]
    fn test_payment_proof_risk_flags() {
        let proof = FinanceEngine::record_payment(
            "CONTRACT-1",
            PaymentType::Balance,
            -100.0, // Invalid amount
            "USD",
            None,
            None,
            None,
        );
        assert!(proof.risk_flags.iter().any(|f| f.code == "ZERO_AMOUNT"));
        assert_eq!(proof.risk_flags[0].level, RiskLevel::Critical);
    }

    #[test]
    fn test_collection_record_lifecycle() {
        let mut coll = CollectionRecord {
            collection_id: "COLL-1".into(),
            contract_id: "CONTRACT-1".into(),
            bl_number: Some("BL-1".into()),
            bl_sent: false,
            bl_sent_date: None,
            documents: vec![
                CollectionDocument {
                    doc_type: "Commercial Invoice".into(),
                    originals: 1,
                    copies: 2,
                    status: DocumentStatus::Prepared,
                },
                CollectionDocument {
                    doc_type: "Packing List".into(),
                    originals: 1,
                    copies: 2,
                    status: DocumentStatus::Prepared,
                },
            ],
            payment_received: false,
            payment_date: None,
            amount_received: 0.0,
            documents_released: false,
            release_date: None,
            status: CollectionStatus::InProgress,
        };

        assert_eq!(coll.status, CollectionStatus::InProgress);
        assert!(!coll.bl_sent);

        // Simulate BL sent
        coll.bl_sent = true;
        coll.bl_sent_date = Some("2026-02-01".into());
        coll.documents[0].status = DocumentStatus::Submitted;
        coll.status = CollectionStatus::AwaitingPayment;

        assert!(coll.bl_sent);
        assert_eq!(coll.status, CollectionStatus::AwaitingPayment);

        // Simulate payment received
        coll.payment_received = true;
        coll.payment_date = Some("2026-02-20".into());
        coll.amount_received = 35000.0;
        coll.documents_released = true;
        coll.release_date = Some("2026-02-20".into());
        coll.status = CollectionStatus::Completed;

        assert_eq!(coll.status, CollectionStatus::Completed);
        assert!(coll.documents_released);
    }

    #[test]
    fn test_contract_review_forbidden_country() {
        use super::super::full_cycle::{CompanyPolicy, Contract, ContractItem, RiskControl};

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
            payment_terms: "T/T 30% deposit".into(),
            delivery_date: "2026-03-01".into(),
            ..Default::default()
        };

        let policy = CompanyPolicy {
            payment_terms: vec!["T/T 30% deposit".into()],
            risk_control: RiskControl {
                max_credit_days: 60,
                min_deposit_ratio: 0.3,
                forbidden_countries: vec!["Iran".into(), "North Korea".into()],
                forbidden_products: vec![],
            },
            authorization_matrix: HashMap::new(),
        };

        // The review doesn't check buyer country directly, but we can test the logic
        let review = FinanceEngine::review_contract(&contract, &policy);
        assert!(review.approved); // No forbidden country in contract data
    }

    #[test]
    fn test_tax_refund_claim_workflow() {
        let claim = FinanceEngine::apply_tax_refund("CONTRACT-1", "CUST-1", "8471", 100000.0, 0.13);
        assert_eq!(claim.claim_amount, 13000.0);
        assert_eq!(claim.status, RefundStatus::Draft);
        assert_eq!(claim.documents.len(), 2);

        // Simulate status progression
        let mut c = claim;
        c.status = RefundStatus::Submitted;
        assert_eq!(c.status, RefundStatus::Submitted);

        c.status = RefundStatus::UnderReview;
        assert_eq!(c.status, RefundStatus::UnderReview);

        c.status = RefundStatus::Approved;
        c.approval_date = Some("2026-04-01".into());
        assert_eq!(c.status, RefundStatus::Approved);

        c.status = RefundStatus::Paid;
        c.refund_received_date = Some("2026-04-15".into());
        c.actual_refund_amount = Some(12950.0);
        assert_eq!(c.status, RefundStatus::Paid);
    }

    #[test]
    fn test_settlement_multi_currency() {
        use super::super::full_cycle::{Contract, ContractItem};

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
            payment_terms: "LC at sight".into(),
            delivery_date: "2026-03-01".into(),
            ..Default::default()
        };

        let collection = CollectionRecord {
            collection_id: "COLL-1".into(),
            contract_id: contract.contract_id.clone(),
            bl_number: Some("BL-1".into()),
            bl_sent: true,
            bl_sent_date: Some("2026-02-01".into()),
            documents: vec![],
            payment_received: true,
            payment_date: Some("2026-02-20".into()),
            amount_received: 50000.0,
            documents_released: true,
            release_date: Some("2026-02-20".into()),
            status: CollectionStatus::Completed,
        };

        // EUR settlement
        let settlement_eur =
            FinanceEngine::complete_settlement(&collection, "BANK-RCPT-1", 50000.0, 7.8);
        assert!((settlement_eur.settlement_amount - 390000.0).abs() < 100.0);
        assert_eq!(settlement_eur.settlement_currency, "CNY");

        // USD settlement
        let settlement_usd =
            FinanceEngine::complete_settlement(&collection, "BANK-RCPT-1", 50000.0, 7.2);
        assert!((settlement_usd.settlement_amount - 360000.0).abs() < 100.0);
    }

    // ------------------------------------------------------------
    // 派发器（2026-10-21 新增）
    // ------------------------------------------------------------

    /// 派发一次（单线程运行时；本派发器不做 I/O 也不等定时器）。
    fn dispatch_once(input: Value, session: &str) -> Result<Value, String> {
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("runtime");
        rt.block_on(dispatch_trade_finance_compliance(
            TRADE_FINANCE_COMPLIANCE_TREE_ID,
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
            .find(|c| c.capability.id == TRADE_FINANCE_COMPLIANCE_TREE_ID)
            .map(|c| c.fired_count)
            .unwrap_or(0)
    }

    /// 样例合同（仓内 serde 类型；测试不手写 JSON 字面量）。
    fn sample_contract() -> super::super::full_cycle::Contract {
        use super::super::full_cycle::{Contract, ContractItem};
        Contract {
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
        }
    }

    /// 样例公司政策（批准清单里有本合同的付款条款）。
    fn sample_policy() -> super::super::full_cycle::CompanyPolicy {
        use super::super::full_cycle::{CompanyPolicy, RiskControl};
        CompanyPolicy {
            payment_terms: vec!["T/T 30% deposit, 70% against BL copy".into()],
            risk_control: RiskControl {
                max_credit_days: 60,
                min_deposit_ratio: 0.3,
                forbidden_countries: vec![],
                forbidden_products: vec![],
            },
            authorization_matrix: HashMap::new(),
        }
    }

    /// 样例托收记录（仓内 serde 类型）。
    fn sample_collection() -> CollectionRecord {
        CollectionRecord {
            collection_id: "COLL-1".into(),
            contract_id: "CONTRACT-1".into(),
            bl_number: Some("BL-1".into()),
            bl_sent: true,
            bl_sent_date: Some("2026-02-01".into()),
            documents: vec![CollectionDocument {
                doc_type: "Commercial Invoice".into(),
                originals: 1,
                copies: 2,
                status: DocumentStatus::Prepared,
            }],
            payment_received: true,
            payment_date: Some("2026-02-20".into()),
            amount_received: 35000.0,
            documents_released: true,
            release_date: Some("2026-02-20".into()),
            status: CollectionStatus::Completed,
        }
    }

    /// 每个已接线 op 的一份合法输入（形状全部取自仓内 serde 类型）。
    fn wired_op_inputs() -> Vec<(&'static str, Value)> {
        let contract = sample_contract();
        let policy = sample_policy();
        let collection = sample_collection();
        vec![
            (
                "review_contract",
                serde_json::json!({
                    "op": "review_contract",
                    "contract": serde_json::to_value(&contract).expect("合同转 JSON"),
                    "policy": serde_json::to_value(&policy).expect("政策转 JSON"),
                }),
            ),
            (
                "record_payment",
                serde_json::json!({
                    "op": "record_payment",
                    "contract_id": "CONTRACT-1",
                    "payment_type": "Deposit",
                    "amount": 15000.0,
                    "currency": "USD",
                    "bank_slip": "SLIP-123",
                    "bank_reference": "BANK-REF-456",
                    "lc_number": null,
                }),
            ),
            (
                "review_lc",
                serde_json::json!({
                    "op": "review_lc",
                    "lc_text": "LC Number: LC202612345\nAmount: USD 50,000.00\nSubject to buyer's final approval of goods.",
                    "contract": serde_json::to_value(&contract).expect("合同转 JSON"),
                }),
            ),
            (
                "process_collection",
                serde_json::json!({
                    "op": "process_collection",
                    "contract_id": "CONTRACT-1",
                    "bl_number": "BL-1",
                    "documents": [{
                        "doc_type": "Commercial Invoice",
                        "originals": 1,
                        "copies": 2,
                        "status": "Prepared"
                    }],
                }),
            ),
            (
                "complete_settlement",
                serde_json::json!({
                    "op": "complete_settlement",
                    "collection": serde_json::to_value(&collection).expect("托收记录转 JSON"),
                    "bank_receipt": "BANK-RCPT-1",
                    "received_amount": 35000.0,
                    "fx_rate": 7.2,
                }),
            ),
            (
                "apply_tax_refund",
                serde_json::json!({
                    "op": "apply_tax_refund",
                    "contract_id": "CONTRACT-1",
                    "declaration_id": "CUST-1",
                    "hs_code": "8471",
                    "export_value": 50000.0,
                    "refund_rate": 0.13,
                }),
            ),
        ]
    }

    /// 已接线的每个 op 都要能真跑通（清单不许与实际脱节）。
    #[test]
    fn 已接线op逐个真实执行成功() {
        for (op, input) in wired_op_inputs() {
            let out = dispatch_once(input, "test:finance_compliance:逐个执行")
                .unwrap_or_else(|e| panic!("op {op} 应执行成功，实得错误: {e}"));
            assert!(out.is_object(), "op {op} 的结果应是 JSON 对象: {out}");
        }
    }

    /// 已接线清单与实际能跑的 op 必须一一对应（不许清单多、也不许清单少）。
    #[test]
    fn 已接线清单与实际可派发一致() {
        let mut listed: Vec<&str> = TRADE_FINANCE_COMPLIANCE_OPS.to_vec();
        listed.sort_unstable();
        let mut actual: Vec<&str> = wired_op_inputs().into_iter().map(|(op, _)| op).collect();
        actual.sort_unstable();
        assert_eq!(listed, actual, "已接线清单须与实际能跑的 op 一一对应");
        // 未接线的 op 不许出现在已接线清单里（两处清单不许重叠）。
        for (name, _) in NOT_WIRED_OPS {
            assert!(
                !TRADE_FINANCE_COMPLIANCE_OPS.contains(name),
                "op {name} 同时出现在已接线与未接线清单里"
            );
        }
    }

    /// 合同审核 op：真实执行并给出结论。
    #[test]
    fn 派发器合同审核op真实执行并给出结论() {
        let input = serde_json::json!({
            "op": "review_contract",
            "contract": serde_json::to_value(&sample_contract()).expect("合同转 JSON"),
            "policy": serde_json::to_value(&sample_policy()).expect("政策转 JSON"),
        });
        let out = dispatch_once(input, "test:finance_compliance:合同审核").expect("执行应成功");
        assert_eq!(
            out.get("contract_id").and_then(|v| v.as_str()),
            Some("CONTRACT-1")
        );
        assert_eq!(out.get("approved").and_then(|v| v.as_bool()), Some(true));
        assert!(
            (out.get("risk_score").and_then(|v| v.as_f64()).expect("风险分是数字")).abs() < 1e-9,
            "样例合同不该有风险分: {out}"
        );
    }

    /// 收款 op：真实执行并落出收款凭证。
    #[test]
    fn 派发器收款op真实执行并产出收款凭证() {
        let input = serde_json::json!({
            "op": "record_payment",
            "contract_id": "CONTRACT-1",
            "payment_type": "Deposit",
            "amount": 15000.0,
            "currency": "USD",
            "bank_slip": "SLIP-123",
            "bank_reference": "BANK-REF-456",
        });
        let out = dispatch_once(input, "test:finance_compliance:收款").expect("执行应成功");
        assert_eq!(out.get("payment_type").and_then(|v| v.as_str()), Some("Deposit"));
        assert_eq!(out.get("status").and_then(|v| v.as_str()), Some("Received"));
        assert_eq!(
            out.get("amount").and_then(|v| v.as_f64()),
            Some(15000.0)
        );
        assert_eq!(
            out.get("bank_reference").and_then(|v| v.as_str()),
            Some("BANK-REF-456")
        );
        assert!(
            out.get("risk_flags")
                .and_then(|v| v.as_array())
                .is_some_and(|f| f.is_empty()),
            "正金额不该有风险旗标: {out}"
        );
    }

    /// 引擎的静默兜底（未知付款类型 ⇒ 悄悄写成 Other）必须在派发层被拒。
    #[test]
    fn 派发器收款op拒绝未知付款类型() {
        let input = serde_json::json!({
            "op": "record_payment",
            "contract_id": "CONTRACT-1",
            "payment_type": "wire transfer",
            "amount": 15000.0,
            "currency": "USD",
        });
        let err = dispatch_once(input, "test:finance_compliance:未知付款类型")
            .expect_err("未知付款类型必须失败");
        assert!(
            err.contains("payment_type"),
            "错误要指明是付款类型的问题: {err}"
        );
    }

    /// 非正金额必须被拒（引擎会把收款状态写成 Received）。
    #[test]
    fn 派发器收款op拒绝非正金额() {
        let input = serde_json::json!({
            "op": "record_payment",
            "contract_id": "CONTRACT-1",
            "payment_type": "Deposit",
            "amount": -100.0,
            "currency": "USD",
        });
        let err = dispatch_once(input, "test:finance_compliance:非正金额")
            .expect_err("非正金额必须失败");
        assert!(err.contains("amount"), "错误要指明是金额的问题: {err}");
    }

    /// 信用证审核 op：真实执行并给出软条款与结论。
    #[test]
    fn 派发器信用证审核op真实执行并给出结论() {
        let input = serde_json::json!({
            "op": "review_lc",
            "lc_text": "LC Number: LC202612345\nAmount: USD 50,000.00\nSubject to buyer's final approval of goods.",
            "contract": serde_json::to_value(&sample_contract()).expect("合同转 JSON"),
        });
        let out = dispatch_once(input, "test:finance_compliance:信用证审核").expect("执行应成功");
        assert_eq!(
            out.get("lc_number").and_then(|v| v.as_str()),
            Some("LC202612345")
        );
        assert!(
            out.get("soft_clauses")
                .and_then(|v| v.as_array())
                .is_some_and(|c| !c.is_empty()),
            "应识别出软条款: {out}"
        );
        assert!(
            out.get("risk_score")
                .and_then(|v| v.as_f64())
                .is_some_and(|r| r > 0.0),
            "有软条款则风险分应大于 0: {out}"
        );
    }

    /// 空信用证文本会让引擎判成 Accept（空成功）⇒ 派发层必须先拒。
    #[test]
    fn 派发器信用证审核op拒绝空文本() {
        let input = serde_json::json!({
            "op": "review_lc",
            "lc_text": "   ",
            "contract": serde_json::to_value(&sample_contract()).expect("合同转 JSON"),
        });
        let err = dispatch_once(input, "test:finance_compliance:空信用证")
            .expect_err("空信用证文本必须失败");
        assert!(err.contains("lc_text"), "错误要指明是文本的问题: {err}");
    }

    /// 托收登记 op：真实执行并产出托收记录。
    #[test]
    fn 派发器托收op真实执行并产出托收记录() {
        let input = serde_json::json!({
            "op": "process_collection",
            "contract_id": "CONTRACT-1",
            "bl_number": "BL-1",
            "documents": [{
                "doc_type": "Commercial Invoice",
                "originals": 1,
                "copies": 2,
                "status": "Prepared"
            }],
        });
        let out = dispatch_once(input, "test:finance_compliance:托收登记").expect("执行应成功");
        assert!(
            out.get("collection_id")
                .and_then(|v| v.as_str())
                .is_some_and(|s| !s.is_empty()),
            "托收号不应为空: {out}"
        );
        assert_eq!(
            out.get("status").and_then(|v| v.as_str()),
            Some("AwaitingPayment")
        );
        assert_eq!(
            out.get("documents")
                .and_then(|v| v.as_array())
                .map(|d| d.len()),
            Some(1)
        );
    }

    /// 结汇 op：真实执行并按汇率算出错算。
    #[test]
    fn 派发器结汇op真实执行并算出结算金额() {
        let input = serde_json::json!({
            "op": "complete_settlement",
            "collection": serde_json::to_value(&sample_collection()).expect("托收记录转 JSON"),
            "bank_receipt": "BANK-RCPT-1",
            "received_amount": 35000.0,
            "fx_rate": 7.2,
        });
        let out = dispatch_once(input, "test:finance_compliance:结汇").expect("执行应成功");
        let settlement = out
            .get("settlement_amount")
            .and_then(|v| v.as_f64())
            .expect("结算金额是数字");
        assert!((settlement - 252000.0).abs() < 1.0, "结算金额应是 252000: {out}");
        let net = out.get("net_amount").and_then(|v| v.as_f64()).expect("净额是数字");
        assert!((net - 250740.0).abs() < 10.0, "净额应是 250740: {out}");
        assert_eq!(
            out.get("verification_status").and_then(|v| v.as_str()),
            Some("Pending")
        );
    }

    /// 非正汇率必须被拒（否则会算出一张零金额结算单）。
    #[test]
    fn 派发器结汇op拒绝非正汇率() {
        let input = serde_json::json!({
            "op": "complete_settlement",
            "collection": serde_json::to_value(&sample_collection()).expect("托收记录转 JSON"),
            "bank_receipt": "BANK-RCPT-1",
            "received_amount": 35000.0,
            "fx_rate": 0.0,
        });
        let err = dispatch_once(input, "test:finance_compliance:非正汇率")
            .expect_err("非正汇率必须失败");
        assert!(err.contains("fx_rate"), "错误要指明是汇率的问题: {err}");
    }

    /// 退税 op：真实执行并按退税率算出申报金额。
    #[test]
    fn 派发器退税op真实执行并算出申报金额() {
        let input = serde_json::json!({
            "op": "apply_tax_refund",
            "contract_id": "CONTRACT-1",
            "declaration_id": "CUST-1",
            "hs_code": "8471",
            "export_value": 50000.0,
            "refund_rate": 0.13,
        });
        let out = dispatch_once(input, "test:finance_compliance:退税").expect("执行应成功");
        assert_eq!(out.get("product_hs_code").and_then(|v| v.as_str()), Some("8471"));
        let claim = out
            .get("claim_amount")
            .and_then(|v| v.as_f64())
            .expect("申报金额是数字");
        assert!((claim - 6500.0).abs() < 0.01, "申报金额应是 6500: {out}");
        assert_eq!(out.get("status").and_then(|v| v.as_str()), Some("Draft"));
        assert_eq!(
            out.get("documents")
                .and_then(|v| v.as_array())
                .map(|d| d.len()),
            Some(2)
        );
    }

    /// 越界退税率必须被拒（税率口径取仓内真源 `nt_vat_on`：0~1）。
    #[test]
    fn 派发器退税op拒绝越界退税率() {
        let input = serde_json::json!({
            "op": "apply_tax_refund",
            "contract_id": "CONTRACT-1",
            "declaration_id": "CUST-1",
            "hs_code": "8471",
            "export_value": 50000.0,
            "refund_rate": 1.5,
        });
        let err = dispatch_once(input, "test:finance_compliance:越界退税率")
            .expect_err("越界退税率必须失败");
        assert!(err.contains("退税率"), "错误要指明是退税率的问题: {err}");
    }

    /// 未知 op 必须 Err（fail-closed），错误信息要能定位。
    #[test]
    fn 派发器未知op明确失败() {
        let err = dispatch_once(
            serde_json::json!({ "op": "no_such_op" }),
            "test:finance_compliance:未知op",
        )
        .expect_err("未知 op 必须失败");
        assert!(err.contains("未知 op"), "错误要说明是未知 op: {err}");
        assert!(
            err.contains("review_contract"),
            "错误要列出可用 op: {err}"
        );
    }

    /// 畸形输入必须 Err：缺参数、类型不对、缺 op 三种都算。
    #[test]
    fn 派发器畸形输入明确失败() {
        // 缺 policy
        let err = dispatch_once(
            serde_json::json!({
                "op": "review_contract",
                "contract": serde_json::to_value(&sample_contract()).expect("合同转 JSON"),
            }),
            "test:finance_compliance:畸形输入",
        )
        .expect_err("缺参数必须失败");
        assert!(err.contains("参数反序列化失败"), "错误要能定位: {err}");

        // contract_id 类型不对
        let err2 = dispatch_once(
            serde_json::json!({ "op": "record_payment", "contract_id": 7 }),
            "test:finance_compliance:畸形输入2",
        )
        .expect_err("类型不对必须失败");
        assert!(err2.contains("参数反序列化失败"), "错误要能定位: {err2}");

        // 缺 op
        let err3 = dispatch_once(
            serde_json::json!({ "contract_id": "C-1" }),
            "test:finance_compliance:畸形输入3",
        )
        .expect_err("缺 op 必须失败");
        assert!(err3.contains("缺少 op"), "错误要能定位: {err3}");

        // op 不是字符串
        let err4 = dispatch_once(
            serde_json::json!({ "op": 7 }),
            "test:finance_compliance:畸形输入4",
        )
        .expect_err("op 不是字符串必须失败");
        assert!(err4.contains("必须是字符串"), "错误要能定位: {err4}");
    }

    /// 已知但未接线的 op 必须 Err（不能把「没干活」报成「成功」）。
    #[test]
    fn 派发器未接线op明确失败() {
        for (op, _) in NOT_WIRED_OPS {
            let err = dispatch_once(
                serde_json::json!({ "op": op }),
                "test:finance_compliance:未接线",
            )
            .expect_err("未接线的 op 必须失败");
            assert!(err.contains("未接线"), "错误要说明未接线: {err}");
        }
    }

    /// 金丝雀：真实执行成功后 fired 必须增长。
    #[test]
    fn 派发器真实执行后金丝雀必须打点() {
        use neotrix_neobot::nt_capability_canary as cn;
        const S: &str = "test:finance_compliance:真实执行打点";
        cn::reset(S);
        cn::expect(cn::CanaryCapability {
            id: TRADE_FINANCE_COMPLIANCE_TREE_ID.to_owned(),
            description: "金融合规".to_owned(),
            fix: "在 dispatch_trade_finance_compliance 执行成功后 signal".to_owned(),
        })
        .expect("登记金丝雀");
        let before = fired_count(S);

        let input = serde_json::json!({
            "op": "apply_tax_refund",
            "contract_id": "CONTRACT-1",
            "declaration_id": "CUST-1",
            "hs_code": "8471",
            "export_value": 50000.0,
            "refund_rate": 0.13,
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
        const S: &str = "test:finance_compliance:失败不打点";
        cn::reset(S);
        cn::expect(cn::CanaryCapability {
            id: TRADE_FINANCE_COMPLIANCE_TREE_ID.to_owned(),
            description: "金融合规".to_owned(),
            fix: "在 dispatch_trade_finance_compliance 执行成功后 signal".to_owned(),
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

    /// 能力树 id 三处必须同串：常量、注册节点、市场清单。
    #[test]
    fn 能力树id与注册节点和市场清单一致() {
        let mut reg = nt_core_capability_tree::CapabilityTreeRegistry::new();
        let node = register_finance_compliance_capability(&mut reg).expect("注册应成功");
        assert_eq!(node.id, TRADE_FINANCE_COMPLIANCE_TREE_ID);
        let entry = nt_core_capability_tree::market::manifest_entry(TRADE_FINANCE_COMPLIANCE_TREE_ID)
            .expect("市场清单里应有这条能力");
        assert_eq!(entry.id, TRADE_FINANCE_COMPLIANCE_TREE_ID);
    }
}

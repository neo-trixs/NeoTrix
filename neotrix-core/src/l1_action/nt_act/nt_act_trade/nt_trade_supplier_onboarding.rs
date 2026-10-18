//! 供应商准入审批单 — 采购部流程 step9：新进供应商需签核《供应商准入资格审批单》至总经理。
//!
//! 独立于 `nt_trade_supplier_mgmt` 的 `SupplierMgmtEngine`：准入申请在「总经理签核前」
//! 处于待审批态，仅批准后才可进入合格供应商清单（AVL）。与 `nt_trade_purchase`
//! 的 `PurchaseRequest.is_new_supplier` 互为上下游：采购申请单标记新供应商时，
//! 对应此处的准入审批单。

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::SystemTime;

/// 准入审批状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum OnboardingStatus {
    /// 待总经理签核（step9 节点）
    Pending,
    /// 已批准，可进入 AVL
    Approved,
    /// 已拒绝
    Rejected,
}

impl OnboardingStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Pending => "Pending",
            Self::Approved => "Approved",
            Self::Rejected => "Rejected",
        }
    }

    pub fn parse(s: &str) -> Result<Self, String> {
        match s {
            "Pending" => Ok(Self::Pending),
            "Approved" => Ok(Self::Approved),
            "Rejected" => Ok(Self::Rejected),
            other => Err(format!("unknown onboarding status: {other}")),
        }
    }
}

/// 供应商准入审批单。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SupplierOnboardingRequest {
    /// 申请单 ID
    pub id: String,
    /// 供应商名称
    pub supplier_name: String,
    /// 供应商国家/地区
    pub country: String,
    /// 主要产品
    pub main_products: Vec<String>,
    /// 资质认证
    pub certifications: Vec<String>,
    /// 申请人（采购员）
    pub applied_by: String,
    /// 申请时间（Unix 秒）
    pub applied_at: u64,
    /// 审批状态
    pub status: OnboardingStatus,
    /// 审批人（总经理；仅 Approved/Rejected 时填入）
    pub approver: Option<String>,
    /// 审批时间（Unix 秒；仅 Approved/Rejected 时填入）
    pub decided_at: Option<u64>,
    /// 拒绝原因（仅 Rejected 时填入）
    pub rejection_reason: Option<String>,
    /// 备注
    pub notes: Option<String>,
    /// 关联 SupplierProfile ID（批准后写入供应商档案）
    pub supplier_id: Option<String>,
}

/// 供应商准入引擎（内存台账）。
pub struct SupplierOnboardingEngine {
    requests: HashMap<String, SupplierOnboardingRequest>,
    next_seq: u64,
}

impl Default for SupplierOnboardingEngine {
    fn default() -> Self {
        Self::new()
    }
}

impl SupplierOnboardingEngine {
    pub fn new() -> Self {
        Self {
            requests: HashMap::new(),
            next_seq: 0,
        }
    }

    fn current_timestamp(&self) -> u64 {
        SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
    }

    /// 提交准入申请（step9 入口；新供应商首次合作前必须提交）。
    pub fn submit_onboarding(
        &mut self,
        req: SupplierOnboardingRequest,
    ) -> Result<SupplierOnboardingRequest, String> {
        if req.supplier_name.trim().is_empty() {
            return Err("supplier name required".into());
        }
        if req.country.trim().is_empty() {
            return Err("country required".into());
        }
        let now = self.current_timestamp();
        let mut r = req;
        r.id = format!("ONB-{}", self.next_seq);
        self.next_seq += 1;
        r.status = OnboardingStatus::Pending;
        r.applied_at = now;
        self.requests.insert(r.id.clone(), r.clone());
        Ok(r)
    }

    /// 总经理签核批准（step9 决策点；批准后供应商可进入 AVL）。
    pub fn approve_onboarding(
        &mut self,
        id: &str,
        approver: &str,
    ) -> Result<SupplierOnboardingRequest, String> {
        let now = self.current_timestamp();
        let req = self
            .requests
            .get_mut(id)
            .ok_or_else(|| format!("onboarding request {id} not found"))?;
        if req.status != OnboardingStatus::Pending {
            return Err(format!(
                "onboarding request {id} is not pending (status={})",
                req.status.as_str()
            ));
        }
        req.status = OnboardingStatus::Approved;
        req.approver = Some(approver.to_string());
        req.decided_at = Some(now);
        Ok(req.clone())
    }

    /// 总经理签核拒绝（step9 决策点）。
    pub fn reject_onboarding(
        &mut self,
        id: &str,
        approver: &str,
        reason: &str,
    ) -> Result<SupplierOnboardingRequest, String> {
        let now = self.current_timestamp();
        let req = self
            .requests
            .get_mut(id)
            .ok_or_else(|| format!("onboarding request {id} not found"))?;
        if req.status != OnboardingStatus::Pending {
            return Err(format!(
                "onboarding request {id} is not pending (status={})",
                req.status.as_str()
            ));
        }
        req.status = OnboardingStatus::Rejected;
        req.approver = Some(approver.to_string());
        req.decided_at = Some(now);
        req.rejection_reason = Some(reason.to_string());
        Ok(req.clone())
    }

    /// 列表（可按状态过滤）。
    pub fn list_onboarding(&self, status: Option<OnboardingStatus>) -> Vec<SupplierOnboardingRequest> {
        self.requests
            .values()
            .filter(|r| status.is_none_or(|s| r.status == s))
            .cloned()
            .collect()
    }

    /// 取单。
    pub fn get_onboarding(&self, id: &str) -> Option<SupplierOnboardingRequest> {
        self.requests.get(id).cloned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn new_req(name: &str, country: &str) -> SupplierOnboardingRequest {
        SupplierOnboardingRequest {
            id: String::new(),
            supplier_name: name.into(),
            country: country.into(),
            main_products: vec!["阀门".into()],
            certifications: vec!["ISO 9001".into()],
            applied_by: "buyer-01".into(),
            applied_at: 0,
            status: OnboardingStatus::Pending,
            approver: None,
            decided_at: None,
            rejection_reason: None,
            notes: None,
            supplier_id: None,
        }
    }

    #[test]
    fn onboarding_submit_approve_reject_flow() {
        let mut engine = SupplierOnboardingEngine::new();
        let submitted = engine.submit_onboarding(new_req("Acme Valves", "DE")).expect("提交");
        assert_eq!(submitted.status, OnboardingStatus::Pending);
        assert!(!submitted.id.is_empty());
        assert_eq!(submitted.applied_by, "buyer-01");

        // 批准
        let approved = engine
            .approve_onboarding(&submitted.id, "gm-01")
            .expect("批准");
        assert_eq!(approved.status, OnboardingStatus::Approved);
        assert_eq!(approved.approver.as_deref(), Some("gm-01"));
        assert!(approved.decided_at.is_some());

        // 已批准的单不能再批准（状态机守卫）
        assert!(engine.approve_onboarding(&submitted.id, "gm-01").is_err());
    }

    #[test]
    fn onboarding_list_filter() {
        let mut engine = SupplierOnboardingEngine::new();
        engine.submit_onboarding(new_req("A", "CN")).expect("提交");
        engine.submit_onboarding(new_req("B", "US")).expect("提交");
        let pending = engine.list_onboarding(Some(OnboardingStatus::Pending));
        assert_eq!(pending.len(), 2);
        let all = engine.list_onboarding(None);
        assert_eq!(all.len(), 2);
    }

    #[test]
    fn onboarding_reject_transitions_and_guard() {
        let mut engine = SupplierOnboardingEngine::new();
        let req = engine.submit_onboarding(new_req("C", "US")).expect("提交");
        let rejected = engine
            .reject_onboarding(&req.id, "gm-01", "资质不全")
            .expect("拒绝");
        assert_eq!(rejected.status, OnboardingStatus::Rejected);
        assert_eq!(rejected.rejection_reason.as_deref(), Some("资质不全"));
        assert_eq!(rejected.approver.as_deref(), Some("gm-01"));
        // 再次拒绝应失败（非 Pending）
        assert!(engine.reject_onboarding(&req.id, "gm-01", "dup").is_err());
        // 不存在的单拒绝应失败
        assert!(engine.reject_onboarding("NOPE", "gm-01", "x").is_err());
    }
}

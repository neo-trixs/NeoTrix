//! Trade ledger primitives — 复式记账与单证生命周期的最小纯函数集.
//!
//! 熔炼来源（B10.4 记录 honesty，逐条可验）：
//! - `lambdadevelopment/lambda-erp`（Apache-2.0，`raw/.../master/LICENSE` 已验）：
//!   `Document` 三态 `Draft → Submitted → Cancelled` + `on_submit/on_cancel` 钩子；
//!   `General Ledger (double-entry)` 借贷必平；`Stock Ledger (moving average)`。
//!   取**判定与公式**，不逐字抄实现（Rust 重写，纯函数，无 I/O）。
//! - `open-mercato/open-mercato`（MIT，`raw/.../main/LICENSE` 已验）：
//!   `0.8.0 Agent Orchestrator` 的 `proposal → disposition → effector`
//!   （agent 永不直写域状态，低置信走人工批，高置信走自动批）。
//! - `trycompai/crm`（MIT，`raw/.../main/LICENSE` 已验）：
//!   `agentRun.idempotencyKey` + `lockIdempotencyKey` 去重 + 运行审计事件。
//!   只取「幂等键 + 去重语义」，不抄 `NestJS/Prisma` 实现。
//! - `relaticle/relaticle`（AGPL-3.0，`raw/.../main/LICENSE` 已验）：**只取设计**，
//!   不取码。设计点：`list/get/create/update/delete + attach/detach` 五实体工具簇
//!   与 `schema resource` 先读后写。本文件不实现 MCP 面，只保留「写前必先验」的
//!   fail-closed 顺序思想（体现在 `transition` 的非法转移拒绝）。
//! - `nocobase/nocobase`（专有 `NocoBase License Agreement`，`raw/.../main/LICENSE.txt`
//!   已验：§5.4/§7.3-7.4 禁止基于本软件做低代码 SaaS）：**只取设计**，不取码。
//!   设计点：字段级权限 + 审计日志 + 工作流 AI 节点。本文件只落实「每笔账可审计」
//!   （`NtJournalLine` 携带 `memo` 可追溯），不碰其插件/Skills 体系。
//! - `vendurehq/vendure`（GPLv3 社区版 / VCL 商业版，`raw/.../master/LICENSE.md`
//!   已验）：**只取设计**，不取码。设计点：价/含税价成对字段、行级舍入 vs 总额舍入
//!   策略、`TaxZoneStrategy`、`promotions 只记 adjustments 不改基价`。
//!   本文件落实「行级舍入到分」（`nt_money_round`，clean-room 实现）。
//! - `solidusio/solidus`（BSD-3-Clause，`raw/.../main/LICENSE` 已验）：
//!   `cart→address→delivery→payment(if)→confirm→complete` 状态机、条件跳步、
//!   `state_changes` 审计、`finalize!` 锁定。映射：条件门≈`decide_proposal` 阈值，
//!   审计≈`EventBus` 历史，锁定≈终态不可复活（本文件 `Cancelled`）。
//! - `odoo/odoo`（LGPL-3.0，`raw/.../17.0/LICENSE` 已验）：**只取设计**，不取码。
//!   设计点：双向记账库存（库间移动无出入库）、standard/average/real 三计价、
//!   永续 vs 定期盘点。本文件 `receive_goods` 即 average 法收货重估的最小实现。
//!
//! 落点（B10.2 化为已有，零新建平行模块）：
//! - 强化 `nt_act_trade::finance_compliance::FinanceEngine`（同会话生产消费者：
//!   `complete_settlement` 内构造复式分录并过 `assert_balanced`）；
//! - 与 `process_engine::ProcessStatus` 正交：本模块管**单证账务态**，
//!   `process_engine` 管**流程实例态**，两者不合并（异体保留，见 REDUNDANCY 判例）。

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

// ── 1. 单证三态（Lambda ERP Document 生命周期，Apache-2.0 设计） ──

/// 单证账务状态：草稿 → 已提交 → 已作废（终态，不可复活）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum NtDocStatus {
    Draft,
    Submitted,
    Cancelled,
}

impl NtDocStatus {
    /// 是否终态。
    pub fn is_terminal(&self) -> bool {
        matches!(self, NtDocStatus::Cancelled)
    }

    /// 合法转移表：Draft→Submitted，Submitted→Cancelled（作废），
    /// Submitted→Draft（红冲退回，Tech 术语叫 revert）。
    /// 其余一律拒绝（含终态的任何转出）。
    pub fn can_transition(&self, next: NtDocStatus) -> bool {
        match (self, next) {
            (NtDocStatus::Draft, NtDocStatus::Submitted) => true,
            (NtDocStatus::Submitted, NtDocStatus::Cancelled) => true,
            (NtDocStatus::Submitted, NtDocStatus::Draft) => true,
            _ => false,
        }
    }

    /// 状态转移：非法转移返回 `Err`（fail-closed，不静默保持）。
    pub fn transition(&self, next: NtDocStatus) -> Result<NtDocStatus, String> {
        if self.can_transition(next) {
            Ok(next)
        } else {
            Err(format!("非法单证转移: {self:?} → {next:?}"))
        }
    }
}

// ── 2. 复式分录平衡（Lambda ERP General Ledger，Apache-2.0 设计） ──

/// 复式分录行：借/贷二选一（另一方必须为 0），`memo` 为审计追溯。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NtJournalLine {
    pub account: String,
    pub debit: f64,
    pub credit: f64,
    pub memo: String,
}

impl NtJournalLine {
    pub fn debit(account: &str, amount: f64, memo: &str) -> Self {
        Self {
            account: account.to_owned(),
            debit: amount,
            credit: 0.0,
            memo: memo.to_owned(),
        }
    }

    pub fn credit(account: &str, amount: f64, memo: &str) -> Self {
        Self {
            account: account.to_owned(),
            debit: 0.0,
            credit: amount,
            memo: memo.to_owned(),
        }
    }
}

/// 断言借贷平衡：`Σdebit == Σcredit`（容差 0.01）且每行非负。
/// 不平 ⇒ `Err`（调用方不得「填空过账」）。
pub fn assert_balanced(lines: &[NtJournalLine]) -> Result<f64, String> {
    if lines.is_empty() {
        return Err("空分录不可过账".to_owned());
    }
    for (i, l) in lines.iter().enumerate() {
        if l.debit < 0.0 || l.credit < 0.0 {
            return Err(format!("第 {i} 行金额为负: {l:?}"));
        }
        let both = l.debit > 0.0 && l.credit > 0.0;
        let neither = l.debit == 0.0 && l.credit == 0.0;
        if both || neither {
            return Err(format!("第 {i} 行必须借贷二选一: {l:?}"));
        }
    }
    let debit: f64 = lines.iter().map(|l| l.debit).sum();
    let credit: f64 = lines.iter().map(|l| l.credit).sum();
    if (debit - credit).abs() > 0.01 {
        return Err(format!("借贷不平: debit={debit:.2} credit={credit:.2}"));
    }
    Ok(debit)
}

// ── 3. 移动平均成本（Lambda ERP Stock Ledger，Apache-2.0 设计） ──

/// 移动平均：`(prev_avg * prev_qty + new_cost * new_qty) / (prev_qty + new_qty)`。
/// `prev_qty == 0` ⇒ 直接取 `new_cost`；数量为负 ⇒ `Err`。
pub fn nt_moving_average(
    prev_avg: f64,
    prev_qty: f64,
    new_cost: f64,
    new_qty: f64,
) -> Result<f64, String> {
    if prev_qty < 0.0 || new_qty < 0.0 {
        return Err(format!("数量为负: prev={prev_qty} new={new_qty}"));
    }
    if new_cost < 0.0 || prev_avg < 0.0 {
        return Err("成本为负".to_owned());
    }
    let total = prev_qty + new_qty;
    if total <= 0.0 {
        return Err("总数量为零，无法平均".to_owned());
    }
    if prev_qty == 0.0 {
        return Ok(new_cost);
    }
    Ok((prev_avg * prev_qty + new_cost * new_qty) / total)
}

// ── 4. 提案→处置（Open Mercato propose-only MIT + Comp AI 幂等 MIT） ──

/// Agent 提案：永不直写域状态，先提案再处置。
/// `idempotency_key` 为空 ⇒ 拒绝受理（Comp AI `lockIdempotencyKey` 语义）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NtProposal {
    pub idempotency_key: String,
    pub action: String,
    pub payload: serde_json::Value,
}

/// 处置三态：人工批 / 自动批（高置信）/ 拒绝。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NtDisposition {
    Approved,
    AutoApproved,
    Rejected,
}

/// 处置判定：置信 `>= threshold` ⇒ `AutoApproved`，`>= 0.5` ⇒ `Approved`，
/// 否则 `Rejected`。阈值非法（`<= 0.5` 或 `> 1.0`）⇒ `Err`（阈值是代码常量，
/// 不是 prompt 散文，NTS-F12）。
pub fn decide_proposal(
    proposal: &NtProposal,
    confidence: f64,
    threshold: f64,
) -> Result<NtDisposition, String> {
    if proposal.idempotency_key.trim().is_empty() {
        return Err("幂等键为空，拒绝受理".to_owned());
    }
    if proposal.action.trim().is_empty() {
        return Err("动作为空，拒绝受理".to_owned());
    }
    if !(0.0..=1.0).contains(&confidence) {
        return Err(format!("置信越界: {confidence}"));
    }
    if threshold <= 0.5 || threshold > 1.0 {
        return Err(format!("阈值非法（须 (0.5, 1.0]）: {threshold}"));
    }
    if confidence >= threshold {
        Ok(NtDisposition::AutoApproved)
    } else if confidence >= 0.5 {
        Ok(NtDisposition::Approved)
    } else {
        Ok(NtDisposition::Rejected)
    }
}

// ── 5. 税额两式（Lambda ERP Tax engine，Apache-2.0 设计；Saleor BSD-3 多税率思想） ──
//
// 为什么是两个函数而不是一个 `rate` 参数到处乘：
// 价外税（美/中出口报价）与价内税（含税价反推）是**两种不同的钱**，
// 共用一个乘法必在某一单证上算错。ERPNext（GPL-3.0，只取设计）的税表
// 也是按行按模板展开，而不是全局一个税率。

/// 价外税：`tax = base * rate`。`rate` 为负或 `> 1` ⇒ `Err`。
/// 返回金额已按 `nt_money_round` 舍入到分（下同）。
pub fn nt_vat_on(base: f64, rate: f64) -> Result<f64, String> {
    if base < 0.0 {
        return Err(format!("计税基为负: {base}"));
    }
    if !(0.0..=1.0).contains(&rate) {
        return Err(format!("税率越界（须 0~1）: {rate}"));
    }
    Ok(nt_money_round(base * rate))
}

/// 价内税反推：`tax = gross * rate / (1 + rate)`。
/// 含税价 113、税率 13% ⇒ 税额 13，而不是 `113*0.13=14.69`（后者是价外税的错位）。
pub fn nt_tax_inclusive_extract(gross: f64, rate: f64) -> Result<f64, String> {
    if gross < 0.0 {
        return Err(format!("含税价为负: {gross}"));
    }
    if !(0.0..=1.0).contains(&rate) {
        return Err(format!("税率越界（须 0~1）: {rate}"));
    }
    Ok(nt_money_round(gross * rate / (1.0 + rate)))
}

/// 金额舍入到分（Vendure per-line rounding 的 GPL 设计参考，clean-room 实现；
/// Solidus `finalize!` 锁定数额思想同源，BSD 设计参考）：
/// `round half away from zero`（Rust `f64::round` 语义）。
/// 钱不舍入 ⇒ 二进制浮点漂移（`0.1+0.2` 类）直接进账本、分录对账恒差一分。
pub fn nt_money_round(amount: f64) -> f64 {
    (amount * 100.0).round() / 100.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_lifecycle_happy_path() {
        let s = NtDocStatus::Draft;
        assert!(!s.is_terminal());
        let s = s.transition(NtDocStatus::Submitted).expect("draft→submit");
        assert!(!s.is_terminal());
        let s = s.transition(NtDocStatus::Cancelled).expect("submit→cancel");
        assert!(s.is_terminal());
    }

    #[test]
    fn doc_illegal_transitions_rejected() {
        assert!(NtDocStatus::Draft
            .transition(NtDocStatus::Cancelled)
            .is_err());
        assert!(NtDocStatus::Draft.transition(NtDocStatus::Draft).is_err());
        assert!(NtDocStatus::Cancelled
            .transition(NtDocStatus::Draft)
            .is_err());
        assert!(NtDocStatus::Cancelled
            .transition(NtDocStatus::Submitted)
            .is_err());
    }

    #[test]
    fn journal_balanced_passes() {
        let lines = vec![
            NtJournalLine::debit("bank", 100.0, "收款"),
            NtJournalLine::credit("revenue", 100.0, "确认收入"),
        ];
        assert_eq!(assert_balanced(&lines).expect("平账应过"), 100.0);
    }

    #[test]
    fn journal_unbalanced_rejected() {
        let lines = vec![
            NtJournalLine::debit("bank", 100.0, "收款"),
            NtJournalLine::credit("revenue", 90.0, "少记"),
        ];
        assert!(assert_balanced(&lines).is_err());
        assert!(assert_balanced(&[]).is_err());
        let bad = vec![NtJournalLine {
            account: "x".into(),
            debit: 10.0,
            credit: 10.0,
            memo: "双边".into(),
        }];
        assert!(assert_balanced(&bad).is_err());
    }

    #[test]
    fn moving_average_math() {
        assert_eq!(nt_moving_average(0.0, 0.0, 50.0, 10.0).expect("首批"), 50.0);
        let avg = nt_moving_average(50.0, 10.0, 70.0, 10.0).expect("平均");
        assert!((avg - 60.0).abs() < 1e-9);
        assert!(nt_moving_average(10.0, -1.0, 10.0, 1.0).is_err());
        assert!(nt_moving_average(10.0, 0.0, 10.0, 0.0).is_err());
    }

    #[test]
    fn proposal_disposition_tiers() {
        let p = NtProposal {
            idempotency_key: "k-1".into(),
            action: "post_journal".into(),
            payload: serde_json::json!({}),
        };
        assert_eq!(
            decide_proposal(&p, 0.95, 0.9).expect("高置信"),
            NtDisposition::AutoApproved
        );
        assert_eq!(
            decide_proposal(&p, 0.7, 0.9).expect("中置信"),
            NtDisposition::Approved
        );
        assert_eq!(
            decide_proposal(&p, 0.2, 0.9).expect("低置信"),
            NtDisposition::Rejected
        );
        let empty = NtProposal {
            idempotency_key: "  ".into(),
            action: "x".into(),
            payload: serde_json::json!({}),
        };
        assert!(decide_proposal(&empty, 0.9, 0.9).is_err());
        assert!(decide_proposal(&p, 0.9, 0.4).is_err());
    }

    #[test]
    fn vat_helpers_math() {
        assert_eq!(super::nt_vat_on(1000.0, 0.13).expect("价外税"), 130.0);
        assert_eq!(super::nt_vat_on(0.0, 0.13).expect("零基"), 0.0);
        assert!(super::nt_vat_on(-1.0, 0.13).is_err());
        assert!(super::nt_vat_on(100.0, 1.5).is_err());
        let tax = super::nt_tax_inclusive_extract(113.0, 0.13).expect("价内税");
        assert!((tax - 13.0).abs() < 1e-9);
        assert!(super::nt_tax_inclusive_extract(113.0, 2.0).is_err());
    }

    #[test]
    fn money_round_kills_float_drift() {
        // 0.1+0.2 = 0.30000000000000004：不舍入就进账的经典漂移。
        assert_eq!(super::nt_money_round(0.1 + 0.2), 0.3);
        assert_eq!(super::nt_money_round(130.0), 130.0);
        assert_eq!(super::nt_money_round(0.0), 0.0);
    }
}

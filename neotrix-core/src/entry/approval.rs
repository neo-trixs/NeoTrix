//! `neotrix approval` —— 审批层的人类交互通道（2026-10-20，C6 余项接线）。
//!
//! 背景：`human_approval::ApprovalManager` 此前零生产消费者（C6 判定「待接线」且
//! 不可删）。本命令给那 7 个方法补上「三前提」中的**交互通道**（另两个前提在
//! `entry::approval_store`（同层适配器，见该文件头「层归属」）：
//!
//! - 策略源：KB `kv_store("approval","policy")`（缺失回落默认）
//! - 存储位：KB `kv_store("approval","state")`
//! - 交互通道：**本命令**（人在终端里 submit / list / approve / deny）
//!
//! ⛔ **不是第二套审批权威**：L6 `ApprovalEngine`（经 L1 facade）仍是动作裁决权威；
//! 本命令只承载 L3 `human_approval` 那一套「请求生命周期 + watching/grace」语义。
//!
//! 用法：
//! ```text
//! neotrix approval request <action> [--description <text>] [--risk low|medium|high|critical]
//! neotrix approval list
//! neotrix approval approve <id> [--approver <name>] [--reason <text>]
//! neotrix approval deny    <id> [--approver <name>] [--reason <text>]
//! neotrix approval policy
//! ```

use super::approval_store;
use neotrix::l3_embodiment::nt_shield::nt_shield_approval::human_approval::{
    ApprovalDecision, ApprovalManager, ApprovalRequestBuilder, ApprovalStatus, RiskLevel,
};
use neotrix::l4_emotion::nt_memory::nt_memory_kb::KnowledgeBase;

const USAGE: &str = "用法:
  neotrix approval request <action> [--description <text>] [--risk low|medium|high|critical]
  neotrix approval list
  neotrix approval approve <id> [--approver <name>] [--reason <text>]
  neotrix approval deny    <id> [--approver <name>] [--reason <text>]
  neotrix approval policy";

fn open_kb() -> Result<KnowledgeBase, String> {
    KnowledgeBase::open(None).map_err(|e| format!("KB 打开失败: {e}"))
}

/// 极简 flag 解析（`--key value` / `--key=value`）。
fn flag(args: &[String], name: &str) -> Option<String> {
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if let Some(v) = a.strip_prefix(&format!("--{name}=")) {
            return Some(v.to_string());
        }
        if a == &format!("--{name}") {
            return args.get(i + 1).cloned();
        }
        i += 1;
    }
    None
}

fn positionals(args: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if a.starts_with("--") {
            // `--key value` 形态：跳过其值
            if !a.contains('=') {
                i += 1;
            }
        } else {
            out.push(a.clone());
        }
        i += 1;
    }
    out
}

fn risk_from_arg(s: &str) -> RiskLevel {
    match s {
        "low" => RiskLevel::Low,
        "medium" => RiskLevel::Medium,
        "high" => RiskLevel::High,
        _ => RiskLevel::Critical,
    }
}

/// 入口（`main.rs` 调度）。
pub fn run_approval(args: &[String]) -> Result<(), String> {
    let cmd = args.first().map(|s| s.as_str()).unwrap_or("");
    match cmd {
        "" | "help" | "--help" | "-h" => {
            println!("{USAGE}");
            Ok(())
        }
        "request" => cmd_request(&args[1..]),
        "list" => cmd_list(),
        "approve" => cmd_decide(&args[1..], ApprovalStatus::Approved),
        "deny" => cmd_decide(&args[1..], ApprovalStatus::Rejected),
        "policy" => cmd_policy(),
        other => Err(format!("未知子命令 `{other}`\n{USAGE}")),
    }
}

fn cmd_request(args: &[String]) -> Result<(), String> {
    let pos = positionals(args);
    let action = pos
        .first()
        .cloned()
        .ok_or_else(|| format!("缺 action\n{USAGE}"))?;
    let description = flag(args, "description").unwrap_or_default();
    let risk = risk_from_arg(&flag(args, "risk").unwrap_or_else(|| "medium".to_string()));

    let kb = open_kb()?;
    let policy = approval_store::load_policy(&kb);
    let mut mgr = ApprovalManager::new(policy);
    let mut state = approval_store::load_state(&kb);
    approval_store::restore(&mut mgr, &state);

    let request = ApprovalRequestBuilder::new(&format!("ap-{}", approval_store::timestamp_ms()), &action)
        .description(&description)
        .risk_level(risk.clone())
        .build();
    let id = mgr.submit_request(request).map_err(|e| format!("提交审批请求失败: {e}"))?;

    state = approval_store::state_of(&mgr);
    approval_store::save_state(&kb, &state).map_err(|e| format!("审批状态落盘失败: {e}"))?;
    println!("已提交审批请求: {id}（动作 {action}，风险 {risk:?}）");
    Ok(())
}

fn cmd_list() -> Result<(), String> {
    let kb = open_kb()?;
    let policy = approval_store::load_policy(&kb);
    let mut mgr = ApprovalManager::new(policy);
    let state = approval_store::load_state(&kb);
    approval_store::restore(&mut mgr, &state);

    let pending = mgr.get_pending();
    if pending.is_empty() {
        println!("无待审请求");
    } else {
        println!("待审请求 {} 条：", pending.len());
        for r in pending {
            println!(
                "  {}  [{}]  {}  —  {}",
                r.id,
                match r.risk_level {
                    RiskLevel::Low => "low",
                    RiskLevel::Medium => "medium",
                    RiskLevel::High => "high",
                    RiskLevel::Critical => "critical",
                },
                r.action,
                r.description
            );
        }
    }
    let completed = mgr.get_completed();
    if !completed.is_empty() {
        println!("已完结 {} 条（最近 5 条）：", completed.len());
        for r in completed.iter().rev().take(5) {
            println!("  {}  {}  {:?}", r.id, r.action, r.status);
        }
    }
    Ok(())
}

fn cmd_decide(args: &[String], verdict: ApprovalStatus) -> Result<(), String> {
    let pos = positionals(args);
    let id = pos
        .first()
        .cloned()
        .ok_or_else(|| format!("缺请求 id\n{USAGE}"))?;
    let approver = flag(args, "approver").unwrap_or_else(|| "operator".to_string());
    let reason = flag(args, "reason");

    let kb = open_kb()?;
    let policy = approval_store::load_policy(&kb);
    let mut mgr = ApprovalManager::new(policy);
    let state = approval_store::load_state(&kb);
    approval_store::restore(&mut mgr, &state);

    let verdict_text = match &verdict {
        ApprovalStatus::Approved => "approved".to_string(),
        ApprovalStatus::Rejected => "rejected".to_string(),
        other => format!("{other:?}"),
    };
    mgr.make_decision(ApprovalDecision {
        request_id: id.clone(),
        approver: approver.clone(),
        decision: verdict,
        reason: reason.clone(),
        decided_at: std::time::Instant::now(),
    })
    .map_err(|e| format!("裁决失败: {e}"))?;

    let new_state = approval_store::state_of(&mgr);
    approval_store::save_state(&kb, &new_state).map_err(|e| format!("审批状态落盘失败: {e}"))?;
    println!("已裁决 {id}: {verdict_text}（审批人 {approver}）");
    Ok(())
}

fn cmd_policy() -> Result<(), String> {
    let kb = open_kb()?;
    let policy = approval_store::load_policy(&kb);
    println!("审批策略（来源 KB approval/policy，缺失即默认）：");
    println!("  自动批准阈值: {:?}", policy.auto_approve_below);
    println!("  超时: {} 秒", policy.timeout.as_secs());
    println!("  需要审批人数: {}", policy.required_approvers);
    println!("  可用审批人: {}", policy.available_approvers.join(", "));
    Ok(())
}

/// 供单测复用：构造一个内存 KB（避免真库）。
#[cfg(test)]
pub(crate) fn mem_kb() -> KnowledgeBase {
    KnowledgeBase::open(Some(std::path::PathBuf::from(":memory:"))).expect("mem kb")
}

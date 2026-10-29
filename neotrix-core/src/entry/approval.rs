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
//! **不是第二套审批权威**：L6 `ApprovalEngine`（经 L1 facade）仍是动作裁决权威；
//! 本命令只承载 L3 `human_approval` 那一套「请求生命周期 + watching/grace」语义。
//!
//! 用法：
//! ```text
//! neotrix approval request <action> [--description <text>] [--risk low|medium|high|critical]
//! neotrix approval list
//! neotrix approval approve <id> [--approver <name>] [--reason <text>]
//! neotrix approval deny    <id> [--approver <name>] [--reason <text>]
//! neotrix approval policy
//! neotrix approval policy set [--auto-approve-below low|medium|high|critical]
//!                             [--timeout <秒>] [--required-approvers <n>]
//!                             [--approver <name>]...
//! ```

use super::approval_store;
use neotrix::l6_meta::nt_approval::{ApprovalDecision as EngineDecision, ApprovalEngine};
use neotrix::l3_embodiment::nt_shield::nt_shield_approval::human_approval::{
    ApprovalDecision, ApprovalManager, ApprovalRequestBuilder, ApprovalStatus, RiskLevel,
};
use neotrix::l4_emotion::nt_memory::nt_memory_kb::KnowledgeBase;

const USAGE: &str = "用法:
  neotrix approval request <action> [--description <text>] [--risk low|medium|high|critical]
  neotrix approval list
  neotrix approval approve <id> [--approver <name>] [--reason <text>]
  neotrix approval deny    <id> [--approver <name>] [--reason <text>]
  neotrix approval policy
  neotrix approval policy set [--auto-approve-below low|medium|high|critical]
                              [--timeout <秒>] [--required-approvers <n>]
                              [--approver <name>]...

  neotrix approval engine pending [--json]
  neotrix approval engine approve <id> [--reason <text>]
  neotrix approval engine deny    <id> [--reason <text>]";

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

/// 取**所有**同名 flag 的值（`--approver a --approver b` ⇒ 两个值）。
fn flags_all(args: &[String], name: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = &args[i];
        if let Some(v) = a.strip_prefix(&format!("--{name}=")) {
            out.push(v.to_string());
        } else if a == &format!("--{name}") {
            if let Some(v) = args.get(i + 1) {
                out.push(v.clone());
                i += 1;
            }
        }
        i += 1;
    }
    out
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
        "policy" => cmd_policy(&args[1..]),
        "engine" => cmd_engine(&args[1..]),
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

fn cmd_policy(args: &[String]) -> Result<(), String> {
    if args.first().map(|s| s.as_str()) == Some("set") {
        return cmd_policy_set(&args[1..]);
    }
    let kb = open_kb()?;
    let policy = approval_store::load_policy(&kb);
    println!("审批策略（来源 KB approval/policy，缺失即默认）：");
    println!("  自动批准阈值: {:?}", policy.auto_approve_below);
    println!("  超时: {} 秒", policy.timeout.as_secs());
    println!("  需要审批人数: {}", policy.required_approvers);
    println!("  可用审批人: {}", policy.available_approvers.join(", "));
    Ok(())
}

/// **写**审批策略到 KB `approval/policy`。
///
/// 2026-10-20 补：此前策略**只有读路径**（`load_policy`）⇒ `save_policy` 只被测试调用
/// ⇒ 生产里 KB 的 `approval/policy` **永远写不进去** ⇒ 「策略源」这一前提只落了**一半**
/// （读得到、但读到的永远是默认）⇒ **假接线**。本命令补上写路径，并**回读验证**。
fn cmd_policy_set(args: &[String]) -> Result<(), String> {
    let kb = open_kb()?;
    let mut policy = approval_store::load_policy(&kb);
    let mut touched = false;
    if let Some(v) = flag(args, "auto-approve-below") {
        policy.auto_approve_below = risk_from_arg(&v);
        touched = true;
    }
    if let Some(v) = flag(args, "timeout") {
        let secs: u64 = v
            .trim()
            .parse()
            .map_err(|_| format!("--timeout 须为秒数（整数），实得 `{v}`"))?;
        policy.timeout = std::time::Duration::from_secs(secs);
        touched = true;
    }
    if let Some(v) = flag(args, "required-approvers") {
        let n: usize = v
            .trim()
            .parse()
            .map_err(|_| format!("--required-approvers 须为非负整数，实得 `{v}`"))?;
        policy.required_approvers = n;
        touched = true;
    }
    let approvers = flags_all(args, "approver");
    if !approvers.is_empty() {
        policy.available_approvers = approvers;
        touched = true;
    }
    if !touched {
        return Err(format!(
            "未给出任何要改的字段（--auto-approve-below / --timeout / --required-approvers / --approver）\n{USAGE}"
        ));
    }
    approval_store::save_policy(&kb, &policy)?;
    // 回读验证：写路径必须**真能被读回来** ⇒ 落账闭环（否则又是一条假接线）。
    let back = approval_store::load_policy(&kb);
    println!("已保存审批策略到 KB approval/policy，回读：");
    println!("  自动批准阈值: {:?}", back.auto_approve_below);
    println!("  超时: {} 秒", back.timeout.as_secs());
    println!("  需要审批人数: {}", back.required_approvers);
    println!("  可用审批人: {}", back.available_approvers.join(", "));
    Ok(())
}

/// 供单测复用：构造一个内存 KB（避免真库）。
#[cfg(test)]
pub(crate) fn mem_kb() -> KnowledgeBase {
    KnowledgeBase::open(Some(std::path::PathBuf::from(":memory:"))).expect("mem kb")
}

fn cmd_engine(args: &[String]) -> Result<(), String> {
    match args.first().map(|s| s.as_str()).unwrap_or("") {
        "pending" => cmd_engine_pending(&args[1..]),
        "approve" => cmd_engine_decide(&args[1..], EngineDecision::Approved),
        "deny" => cmd_engine_decide(&args[1..], EngineDecision::Denied),
        other => Err(format!("未知 engine 子命令 `{other}`\n{USAGE}")),
    }
}

fn cmd_engine_pending(args: &[String]) -> Result<(), String> {
    let json = args.iter().any(|a| a == "--json");
    let snapshot = neotrix::l6_meta::nt_approval_durable::load_snapshot()
        .map_err(|e| format!("审批暂停快照读取失败: {e}"))?;
    let engine = ApprovalEngine::restore_from_snapshot(snapshot.mode, snapshot);
    let pending = engine.pending_actions();
    if json {
        let items: Vec<_> = pending.iter().map(|p| serde_json::json!({
            "id": p.id,
            "description": p.description,
        })).collect();
        println!("{}", serde_json::to_string_pretty(&serde_json::json!({
            "pending": items,
            "count": items.len(),
        })).map_err(|e| format!("serialize: {e}"))?);
        return Ok(());
    }
    if pending.is_empty() {
        println!("无待审暂停动作");
    } else {
        println!("待审暂停动作 {} 条：", pending.len());
        for p in pending {
            println!("  {}  {}", p.id, p.description);
        }
    }
    Ok(())
}

fn cmd_engine_decide(args: &[String], verdict: EngineDecision) -> Result<(), String> {
    let pos = positionals(args);
    let id = pos.first().cloned().ok_or_else(|| format!("缺审批 id\n{USAGE}"))?;
    let reason = flag(args, "reason");
    let snapshot = neotrix::l6_meta::nt_approval_durable::load_snapshot()
        .map_err(|e| format!("审批暂停快照读取失败: {e}"))?;
    let mut engine = ApprovalEngine::restore_from_snapshot(snapshot.mode, snapshot);
    let decision = engine.decide_as(&id, verdict, &flag(args, "actor").unwrap_or_else(|| "operator".to_string()), reason)?;
    engine.persist_snapshot()?;
    println!("已决策 {}: {}", id, decision.as_str());
    Ok(())
}

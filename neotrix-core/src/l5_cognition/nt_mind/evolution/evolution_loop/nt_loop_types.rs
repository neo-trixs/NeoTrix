//! 自进化循环 — 共享类型根 (`nt_loop_types`).
//!
//! 常量阈值 + `Issue` / `EvolutionReport` + 独立 Auditor (G8 三角色异模型)
//! + `EvolutionLoop` 结构体与构造器。纯数据类型, 无循环逻辑;
//!   `nt_loop_evaluate` / `nt_loop_select` / `nt_loop_mutate` / `nt_loop_core`
//!   均依赖本模块 (DAG 根)。从 `evolution_loop.rs` 纯搬移, 行为零变更。

// pub use crate::l1_action::nt_act::nt_l1_shared_types::IssueType;
use serde::{Deserialize, Serialize};
use crate::l5_cognition::nt_mind::evolution::evolution_daemon::IssueType;

// ============================================================
// 常量
// ============================================================

/// 大文件阈值 (行数)
pub const LARGE_FILE_THRESHOLD: usize = 800;

/// 无测试模块阈值 (行数)
pub const MISSING_TESTS_THRESHOLD: usize = 300;

/// 最大 unsafe 数量
pub const EXCESS_UNSAFE_THRESHOLD: usize = 5;

/// 最大 unwrap 数量
pub const EXCESS_UNWRAP_THRESHOLD: usize = 20;

/// 最大 TODO 残留数
pub const TODO_LEFTOVERS_THRESHOLD: usize = 3;

/// 停滞检测: 连续无改进次数上限
pub const STAGNATION_LIMIT: u32 = 10;

/// 自愈修复断路器轮次上限 (retry cap, 典型 1-10 次)
/// 防止 autofix 循环空转烧资源 (Claude Code 事故教训: 无上限导致 25 万 API 调用浪费)
pub const REPAIR_MAX_ROUNDS: usize = 10;

// ============================================================
// 问题类型 (re-exported from L1 nt_l1_shared_types via line 20)
// ============================================================

/// 检测到的具体问题
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Issue {
    pub issue_type: IssueType,
    pub severity: u8,          // 1-10
    pub file: Option<String>,
    pub description: String,
    pub suggestion: String,
    pub auto_fixable: bool,
    pub cycle_discovered: u64,
}

pub use crate::l5_cognition::l1_facade::ProjectSnapshot;
// 拆分兼容：卫星件外迁，外部 `evolution_loop::MetaHarnessOptimizer` 路径保留。
pub use super::super::harness_optimizer::MetaHarnessOptimizer;

// ============================================================
// 进化报告
// ============================================================

/// 单次进化周期报告
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EvolutionReport {
    pub cycle: u64,
    pub issues_found: Vec<Issue>,
    pub issues_fixed: u32,
    pub snapshot: ProjectSnapshot,
    pub evolution_score: f64,       // 0-100 综合健康分
    pub free_energy: f64,           // 来自 ActiveInference
    pub phi: f64,                   // 来自 IIT
    pub suggestions: Vec<String>,
    pub new_patterns: Vec<String>,  // 新模式发现 (蒸馏结果)
    pub auto_fixes: u32,            // 自动修复计数
}

/// Delta 行为（humanize BitLesson `## BitLesson Delta` 吸收，SIM-59）。
///
/// 关键重定向记录：SIM 初版目标是 l6 `evolution_loop::CycleResult`，普查证实该类型
/// **零外部消费者**（`grep evolution_loop::CycleResult` 全仓仅定义处），按 2026-10-09
/// 纪律改落到**有活消费者**的本 `EvolutionReport`（`entry/consciousness.rs`
/// `project-evolve` 消费中）。渲染**只用报告已有字段**（issues_fixed/auto_fixes/
/// new_patterns），不编造 lesson——BitLesson 的 `update` 档无依据（报告不知前态），
/// 故只保留 none/add 两档（诚实子集）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DeltaAction {
    /// 本轮无产出。
    None,
    /// 本轮产出修复或新模式。
    Add,
}

impl EvolutionReport {
    /// 由真实字段推导本轮 Delta 档。
    pub fn delta_action(&self) -> DeltaAction {
        if self.issues_fixed == 0 && self.auto_fixes == 0 && self.new_patterns.is_empty() {
            DeltaAction::None
        } else {
            DeltaAction::Add
        }
    }

    /// 渲染 `## Delta` 段（stop-gate 可校验的形状）。
    pub fn delta_section(&self) -> String {
        let mut s = String::from("## Delta\n");
        match self.delta_action() {
            DeltaAction::None => {
                s.push_str("- Action: none\n- Items: NONE\n");
            }
            DeltaAction::Add => {
                s.push_str("- Action: add\n");
                s.push_str(&format!("- issues_fixed: {}\n", self.issues_fixed));
                s.push_str(&format!("- auto_fixes: {}\n", self.auto_fixes));
                for p in &self.new_patterns {
                    s.push_str(&format!("- pattern: {}\n", p));
                }
            }
        }
        s
    }
}

/// 校验 `## Delta` 段（BitLesson 三规则的诚实子集）：
/// none 必须配 NONE 且不得带 pattern 行；add 必须至少带一条内容行。
/// 返回 Ok(()) 或人类可读的拒因（供 stop-gate 直接展示）。
pub fn validate_delta_section(section: &str) -> Result<(), String> {
    if !section.lines().any(|l| l.trim() == "## Delta") {
        return Err("missing '## Delta' header".to_string());
    }
    let action = section
        .lines()
        .find_map(|l| l.trim().strip_prefix("- Action:"))
        .map(str::trim);
    match action {
        Some("none") => {
            if section.lines().any(|l| l.trim().starts_with("- pattern:")) {
                return Err("Action none must not carry '- pattern:' lines".to_string());
            }
            if !section.contains("NONE") {
                return Err("Action none must declare 'NONE'".to_string());
            }
            Ok(())
        }
        Some("add") => {
            let has_content = section.lines().any(|l| {
                let t = l.trim();
                t.starts_with("- pattern:")
                    || t.starts_with("- issues_fixed:")
                    || t.starts_with("- auto_fixes:")
            });
            if !has_content {
                return Err("Action add must carry at least one content line".to_string());
            }
            Ok(())
        }
        other => Err(format!("unknown Action '{}', want none|add", other.unwrap_or(""))),
    }
}

// ============================================================
// 独立 ground-truth Auditor (G8 — LongHorizon-Harness 吸收)
// 三角色异模型: Evidence(地面真值) / Consistency(无副作用) / Governance(治理合规)
// 独立于进化循环自身的裁决: verify→checkpoint→recover
// ============================================================

/// Auditor 三角色 — 三个独立评判视角, 全部通过才接受变更 (异模型共识)
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum _AuditorRole {
    /// 地面真值: 触发问题的指标必须下降或持平
    Evidence,
    /// 一致性: 变更不引入副作用 (unsafe/todo/规模不回归)
    Consistency,
    /// 治理: 不引入新的违规热点文件
    Governance,
}

impl _AuditorRole {
    pub fn label(self) -> &'static str {
        match self {
            _AuditorRole::Evidence => "Evidence",
            _AuditorRole::Consistency => "Consistency",
            _AuditorRole::Governance => "Governance",
        }
    }
}

/// 单角色裁决
#[derive(Debug, Clone)]
pub struct _RoleVerdict {
    pub role: _AuditorRole,
    pub pass: bool,
    pub detail: String,
}

/// 一次完整审计裁决
#[derive(Debug, Clone)]
pub struct AuditVerdict {
    pub passed: bool,
    pub role_verdicts: Vec<_RoleVerdict>,
    pub recovered: bool,
    pub checkpoint_cycle: u64,
}

impl AuditVerdict {
    pub fn summary(&self) -> String {
        let roles: Vec<String> = self
            .role_verdicts
            .iter()
            .map(|v| format!("{}={}", v.role.label(), if v.pass { "PASS" } else { "FAIL" }))
            .collect();
        format!(
            "audit {} (roles: {}) recovered={} checkpoint_cycle={}",
            if self.passed { "PASS" } else { "REJECT" },
            roles.join(","),
            self.recovered,
            self.checkpoint_cycle,
        )
    }
}

/// 独立审计器 — 与进化循环自身裁决解耦, 维护 last-good 检查点
#[derive(Debug, Clone)]
pub struct Auditor {
    pub checkpoint_cycle: u64,
    pub verdict_history: Vec<(u64, bool, String)>,
    last_checkpoint: Option<ProjectSnapshot>,
}

impl Default for Auditor {
    fn default() -> Self {
        Self::new()
    }
}

impl Auditor {
    pub fn new() -> Self {
        Self {
            checkpoint_cycle: 0,
            verdict_history: Vec::new(),
            last_checkpoint: None,
        }
    }

    /// verify→checkpoint: 变更前保存 last-good 快照
    pub fn checkpoint(&mut self, cycle: u64, snap: &ProjectSnapshot) {
        self.last_checkpoint = Some(snap.clone());
        self.checkpoint_cycle = cycle;
    }

    /// 三角色异模型裁决 — 仅当前后快照均满足所有角色才接受; 否则标记 recover
    pub(crate) fn _verify_change(
        &mut self,
        cycle: u64,
        before: &ProjectSnapshot,
        after: &ProjectSnapshot,
    ) -> AuditVerdict {
        let mut verdicts = Vec::new();

        // Evidence: 触发问题指标下降或持平
        let evidence_pass = after.unwrap_count <= before.unwrap_count
            && after.compile_errors <= before.compile_errors
            && after.test_failures <= before.test_failures;
        verdicts.push(_RoleVerdict {
            role: _AuditorRole::Evidence,
            pass: evidence_pass,
            detail: format!(
                "unwrap {}→{} compile_errors {}→{} test_failures {}→{}",
                before.unwrap_count,
                after.unwrap_count,
                before.compile_errors,
                after.compile_errors,
                before.test_failures,
                after.test_failures,
            ),
        });

        // Consistency: 无副作用 — unsafe/todo 不回归 (容忍 ±1 噪声)
        let consistency_pass =
            after.unsafe_count <= before.unsafe_count + 1 && after.todo_count <= before.todo_count + 1;
        verdicts.push(_RoleVerdict {
            role: _AuditorRole::Consistency,
            pass: consistency_pass,
            detail: format!(
                "unsafe {}→{} todo {}→{}",
                before.unsafe_count, after.unsafe_count, before.todo_count, after.todo_count,
            ),
        });

        // Governance: 不引入新的违规热点文件
        let governance_pass = after.file_unsafe_hotspots.len() <= before.file_unsafe_hotspots.len();
        verdicts.push(_RoleVerdict {
            role: _AuditorRole::Governance,
            pass: governance_pass,
            detail: format!(
                "unsafe_hotspots {}→{}",
                before.file_unsafe_hotspots.len(),
                after.file_unsafe_hotspots.len(),
            ),
        });

        let passed = verdicts.iter().all(|v| v.pass);
        let mut recovered = false;
        if passed {
            self.last_checkpoint = Some(after.clone());
            self.checkpoint_cycle = cycle;
        } else if self.last_checkpoint.is_some() {
            // recover: 裁决拒绝 → 回滚到 last-good (last_checkpoint 保持不变)
            recovered = true;
        }

        let summary = format!(
            "{}: {}",
            if passed { "PASS" } else { "REJECT" },
            verdicts
                .iter()
                .map(|v| format!("{}={}", v.role.label(), if v.pass { "PASS" } else { "FAIL" }))
                .collect::<Vec<_>>()
                .join(",")
        );
        self.verdict_history.push((cycle, passed, summary.clone()));

        AuditVerdict {
            passed,
            role_verdicts: verdicts,
            recovered,
            checkpoint_cycle: self.checkpoint_cycle,
        }
    }

    /// 当前 last-good 检查点
    pub fn last_checkpoint(&self) -> Option<&ProjectSnapshot> {
        self.last_checkpoint.as_ref()
    }
}

// ============================================================
// 进化引擎
// ============================================================

// ── G10: RST 递归任务合成飞轮 (seed→extend→_realign→validate→reuse) ──
// 吸收自 RST 2608.05466 (Self-Training with Recursive Task Synthesis):
// 用已验证种子任务迭代合成更难任务, 验证器 (validator) 对齐生成器, 防止
// 分布漂移; 验证通过的任务进 reuse 池, 形成数据飞轮。玩具实现: 任务 =
// 结构化字符串, 验证器 = 启发式 (复杂度单调 + 可解性检查), 无 LLM 依赖,
// 纯确定性可测。接线到 EvolutionLoop 作为"递归任务合成"进化输入源。

/// 自进化循环引擎
#[derive(Debug, Clone)]
pub struct EvolutionLoop {
    pub cycle: u64,
    pub issues: Vec<Issue>,
    pub consecutive_stagnant: u32,
    pub fixed_history: Vec<u32>,
    /// ⛔ **未接线规格**（nt-unwired-spec）：本字段零读点 ——
    ///    功能已**声明**但读者未实现。⛔ **不要删**（删掉即销毁规格）。
    pub enabled: bool,

    /// 被进化的目标项目目录（None = 自身/Cargo 项目根，保持旧行为）
    pub target_dir: Option<std::path::PathBuf>,

    // 上次扫描结果缓存 (跨模块 impl 访问 → pub(crate))
    pub(crate) last_snapshot: Option<ProjectSnapshot>,

    /// 独立 ground-truth Auditor (G8) — verify→checkpoint→recover, 三角色异模型
    pub auditor: Auditor,

    /// 最近一次审计裁决
    pub last_audit: Option<AuditVerdict>,
}

impl Default for EvolutionLoop {
    fn default() -> Self {
        Self::new()
    }
}

impl EvolutionLoop {
    pub fn new() -> Self {
        Self {
            cycle: 0,
            issues: Vec::new(),
            consecutive_stagnant: 0,
            fixed_history: Vec::new(),
            enabled: true,
            target_dir: None,
            last_snapshot: None,
            auditor: Auditor::new(),
            last_audit: None,
        }
    }

    /// 创建针对任意目标项目的进化循环
    pub fn for_target(target_dir: impl Into<std::path::PathBuf>) -> Self {
        let mut el = Self::new();
        el.target_dir = Some(target_dir.into());
        el
    }
}

#[cfg(test)]
mod delta_tests {
    use super::*;

    fn empty_report() -> EvolutionReport {
        EvolutionReport {
            cycle: 1,
            issues_found: vec![],
            issues_fixed: 0,
            snapshot: ProjectSnapshot::default(),
            evolution_score: 0.0,
            free_energy: 0.0,
            phi: 0.0,
            suggestions: vec![],
            new_patterns: vec![],
            auto_fixes: 0,
        }
    }

    #[test]
    fn test_empty_report_renders_none_and_validates() {
        let r = empty_report();
        assert_eq!(r.delta_action(), DeltaAction::None);
        let s = r.delta_section();
        assert!(s.contains("## Delta"));
        assert!(validate_delta_section(&s).is_ok());
    }

    #[test]
    fn test_productive_report_renders_add_and_validates() {
        let mut r = empty_report();
        r.issues_fixed = 2;
        r.new_patterns = vec!["fold-io-errors".to_string()];
        assert_eq!(r.delta_action(), DeltaAction::Add);
        let s = r.delta_section();
        assert!(s.contains("- pattern: fold-io-errors"));
        assert!(validate_delta_section(&s).is_ok());
    }

    #[test]
    fn test_tampered_sections_rejected() {
        // 缺头
        assert!(validate_delta_section("- Action: none\n- Items: NONE\n").is_err());
        // none 带 pattern（自相矛盾）
        assert!(validate_delta_section("## Delta\n- Action: none\n- pattern: x\n").is_err());
        // none 不声明 NONE
        assert!(validate_delta_section("## Delta\n- Action: none\n").is_err());
        // add 无内容行
        assert!(validate_delta_section("## Delta\n- Action: add\n").is_err());
        // 未知档
        assert!(validate_delta_section("## Delta\n- Action: update\n").is_err());
    }
}

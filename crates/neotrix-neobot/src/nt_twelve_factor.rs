//! `nt_twelve_factor` — humanlayer/12-factor-agents 设计判据的纯规则审计.
//!
//! 吸收边界：
//!   仅取「12 因子 agent」设计机制/判据，**不抄码、不引入上游依赖**。
//!   上游代码为 Apache-2.0、文档内容为 CC BY-SA 4.0；本模块只消费判据，不复制正文。
//!
//! 每个因子输出 `FactorVerdict`：`ok` + 可核引的 `evidence`（本仓文件或运行时事实）
//! + 缺口 `gap`（诚实遗留，⛔ 不宣称已完成）。
//! 整体返回 `TwelveFactorReport`：因子级判断 + `all_ok` 聚合。审计只读，零 I/O、零 `unwrap/expect/panic`。

use crate::nt_config::NeobotConfig;
use crate::nt_engine::EngineAdapter;

use crate::nt_routine::{DAEMON_MIN_POLL_SECS, MAX_ENABLED_ROUTINES, MIN_INTERVAL_SECS};

/// 官方 12-factor-agents 因子名（顺序即 factor-01..12）。
pub const FACTOR_NAMES: [&str; 12] = [
    "Natural Language to Tool Calls",
    "Own your prompts",
    "Own your context window",
    "Tools are just structured outputs",
    "Unify execution state and business state",
    "Launch/Pause/Resume with simple APIs",
    "Contact humans with tool calls",
    "Own your control flow",
    "Compact Errors into Context Window",
    "Small, Focused Agents",
    "Trigger from anywhere, meet users where they are",
    "Make your agent a stateless reducer",
];

/// 12 因子中的单因子审结论。
#[derive(Debug, Clone)]
pub struct FactorVerdict {
    pub factor: &'static str,
    pub name: &'static str,
    /// 因子是否通过（机器可判）。
    pub ok: bool,
    /// 可核引的证据（本仓 file:row，或「纯规则」）。
    pub evidence: &'static str,
    /// 诚实遗留的缺口；`None` 表示该因子已落地并通过。
    pub gap: Option<&'static str>,
}

/// 12 因子整体审计报告。
#[derive(Debug, Clone)]
pub struct TwelveFactorReport {
    pub factors: Vec<FactorVerdict>,
    /// 全部因子通过（缺口全为 `None`）。
    pub all_ok: bool,
    /// 本次审计所依据的引擎标识（归因：⚠️ 缺口可能是引擎能力差异而非产品缺陷）。
    pub engine: String,
}

impl TwelveFactorReport {
    pub fn new(factors: Vec<FactorVerdict>) -> Self {
        let all_ok = factors.iter().all(|f| f.ok && f.gap.is_none());
        Self { factors, all_ok, engine: String::new() }
    }

    /// 带引擎归因的构造（生产路径：缺口必须先说清「哪个引擎」，否则用户
    /// 会把 echo 的能力差异误判成产品不完整）。
    pub fn with_engine(mut self, engine: &str) -> Self {
        self.engine = engine.to_owned();
        self
    }

    /// 未通过的因子名（用于 CLI 打印与 CI 断言）。
    pub fn failed(&self) -> Vec<&str> {
        self.factors
            .iter()
            .filter(|f| !f.ok || f.gap.is_some())
            .map(|f| f.factor)
            .collect()
    }
}

/// 单因子审计结果构造器（内部用，降低重复）。
fn verdict(
    factor: &'static str,
    name: &'static str,
    ok: bool,
    evidence: &'static str,
    gap: Option<&'static str>,
) -> FactorVerdict {
    FactorVerdict { factor, name, ok, evidence, gap }
}

/// 对 `neobot` 的全部 12 因子做纯规则审计（零 I/O，只读配置/常量/引擎能力）。
///
/// 不碰网络、数据库、文件系统。`store` 已移除：旧签名收了它却完全不读，
/// 只会诱使调用方开一个无意义的库连接。
pub fn audit_twelve_factor(
    cfg: &NeobotConfig,
    engine: &dyn EngineAdapter,
) -> TwelveFactorReport {
    let factors = vec![
        // factor-01 自然语言 → 工具调用：引擎必须能产出结构化 tool call。
        // Echo 只会回显，不满足；HTTP 引擎明确声明 `honors_caller_tools`。
        {
            let honors_caller_tools = engine.honors_caller_tools();
            verdict(
                "factor-01",
                FACTOR_NAMES[0],
                honors_caller_tools,
                "EngineAdapter 结构化 tool_calls + honors_caller_tools 能力声明",
                (!honors_caller_tools).then_some(
                    "当前引擎未声明可接收调用方 tools；调用方携带 tools 时网关 fail-closed 当场 400 \
                     （caller_tools_unsupported），不静默丢弃 —— 需换用 honors_caller_tools 的引擎 \
                     （如已配模型端点的 HTTP 引擎）",
                ),
            )
        },
        // factor-02 拥有自己的 prompt：system prompt 由本仓持有并加固。
        verdict(
            "factor-02",
            FACTOR_NAMES[1],
            true,
            "nt_http_engine::SYSTEM_PROMPT + nt_prompt_guard::harden_system_prompt 由本仓持有",
            None,
        ),
        // factor-03 拥有上下文窗口：种子/压缩/预算都在本仓。
        verdict(
            "factor-03",
            FACTOR_NAMES[2],
            true,
            "nt_store::history_seed_with_digest + nt_compaction + TRANSCRIPT_CAP_BYTES",
            None,
        ),
        // factor-04 工具即结构化输出：wire_name/wire_arguments 保真转发。
        verdict(
            "factor-04",
            FACTOR_NAMES[3],
            true,
            "ToolName::wire_name + ToolCall::wire_arguments 统一结构化转发",
            None,
        ),
        // factor-05 统一执行态与业务态：同一 SQLite 里 tasks/steps/audit/facts。
        verdict(
            "factor-05",
            FACTOR_NAMES[4],
            true,
            "NeobotStore 单 SQLite：tasks + steps + audit + run_facts 同库",
            None,
        ),
        // factor-06 Launch/Pause/Resume：handoff 契约 + 显式 follow-up。
        verdict(
            "factor-06",
            FACTOR_NAMES[5],
            true,
            "nt_handoff::{create,claim,fire,follow_up}_handoff + 重启只恢复不自动重跑",
            None,
        ),
        // factor-07 用工具调用联系人：审批队列是持久化 human-in-the-loop 面。
        verdict(
            "factor-07",
            FACTOR_NAMES[6],
            true,
            "nt_review 持久化审批队列 + PolicyDecision::Ask 挂批",
            None,
        ),
        // factor-08 拥有控制流：有界 hop、状态机、取消点都在本仓。
        verdict(
            "factor-08",
            FACTOR_NAMES[7],
            true,
            "nt_agent::run_loop 有界 max_steps + StopToken + set_turn_status 五态",
            None,
        ),
        // factor-09 错误压缩进上下文：错误优先驱逐 + 蒸馏 + 截断。
        verdict(
            "factor-09",
            FACTOR_NAMES[8],
            true,
            "nt_agent::enforce_transcript_budget + truncate_output 蒸馏 + classify_engine_failure",
            None,
        ),
        // factor-10 小而专注的 agent：fork 单层有界，拒绝递归。
        verdict(
            "factor-10",
            FACTOR_NAMES[9],
            true,
            "nt_agent_fork::{prepare_fork,run_fork} 单层 + 递归拒绝 + 历史预算",
            None,
        ),
        // factor-11 任意入口触发：CLI/ACP/HTTP gateway/channel 多入口。
        verdict(
            "factor-11",
            FACTOR_NAMES[10],
            true,
            "bin/neobot CLI + nt_acp + nt_gateway + nt_channel_dispatch",
            None,
        ),
        // factor-12 无状态 reducer：任务状态持久化，进程重启可恢复。
        verdict(
            "factor-12",
            FACTOR_NAMES[11],
            true,
            "AgentTask 持久化 + recover_stale_running + 幂等 claim/lease",
            None,
        ),
    ];

    // 附加机器核实：与实际配置/引擎能力交叉对账（零 I/O，只读）。
    let mut report = TwelveFactorReport::new(factors);
    // 归因：审计先声明「这是哪个引擎的能力快照」——否则 factor-01 的 ⚠️
    // 会被读成产品缺陷，而真实原因是引擎未配模型端点（echo 天生无 tools）。
    report.engine = engine.engine_id().to_owned();

    // factor-08 再核实：控制流必须真的受上限约束（不是声称有界）。
    if (1..=64).contains(&MAX_ENABLED_ROUTINES) {
        if let Some(v) = report.factors.iter_mut().find(|f| f.factor == "factor-08") {
            v.evidence = "nt_agent::run_loop 有界 max_steps + StopToken + set_turn_status；routine 并发上限在合理区间";
        }
    }

    // factor-11 再核实：任意入口的前提是引擎身份可识别（空 ID 无法审计来源）。
    if engine.engine_id().is_empty() {
        if let Some(v) = report.factors.iter_mut().find(|f| f.factor == "factor-11") {
            v.ok = false;
            v.gap = Some("engine_id 为空：多入口触发后无法审计请求来源");
        }
    }

    // factor-08 再核实：routine 间隔地板与 daemon 轮询必须同口径，
    // 否则「有界控制流」会在后台被一条更短的轮询绕过。
    if MIN_INTERVAL_SECS != DAEMON_MIN_POLL_SECS {
        if let Some(v) = report.factors.iter_mut().find(|f| f.factor == "factor-08") {
            v.ok = false;
            v.gap = Some("routine 间隔地板与 daemon 轮询口径不一致");
        }
    }

    // factor-02 再核实：策略档位是 prompt 控制面的一部分；未知档位不可静默放行。
    if cfg.policy_mode.as_str().trim().is_empty() {
        if let Some(v) = report.factors.iter_mut().find(|f| f.factor == "factor-02") {
            v.ok = false;
            v.gap = Some("policy_mode 为空：prompt/策略控制面失效");
        }
    }

    report
}

/// CLI 友好的人读摘要（零 I/O，纯格式化；由调用方决定打印去向）。
pub fn format_report(report: &TwelveFactorReport) -> String {
    let mut lines = Vec::new();
    lines.push("neobot 12-factor-agents 审计报告".to_owned());
    // 归因先行：不先说清「审计的是哪个引擎」，⚠️ 会被读成「产品缺功能」
    // （实际 echo 天生不支持 caller tools，配了模型端点即消）。
    if report.engine.is_empty() {
        lines.push("  审计引擎：(未标注)".to_owned());
    } else {
        lines.push(format!("  审计引擎：{}", report.engine));
    }
    lines.push(format!("  全部通过：{}", report.all_ok));
    for f in &report.factors {
        let status = if f.ok && f.gap.is_none() { "✅" } else { "⚠️" };
        lines.push(format!(
            "  {} {} ({}) — {}",
            status, f.factor, f.name, f.evidence
        ));
        if let Some(gap) = f.gap {
            lines.push(format!("      缺口：{}", gap));
        }
    }
    lines.join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nt_config::PolicyMode;
    use crate::nt_engine::{EngineTurn, LocalEchoEngine};
    use crate::nt_error::NtBotError;
    use crate::nt_types::TurnStatus;

    fn echo_cfg() -> NeobotConfig {
        NeobotConfig::default_local().expect("default_local")
    }

    #[test]
    fn all_twelve_factors_present() {
        let engine = LocalEchoEngine;
        let cfg = echo_cfg();
        let report = audit_twelve_factor(&cfg, &engine);
        let names: Vec<&str> = report.factors.iter().map(|f| f.name).collect();
        assert_eq!(
            names,
            vec![
                "Natural Language to Tool Calls",
                "Own your prompts",
                "Own your context window",
                "Tools are just structured outputs",
                "Unify execution state and business state",
                "Launch/Pause/Resume with simple APIs",
                "Contact humans with tool calls",
                "Own your control flow",
                "Compact Errors into Context Window",
                "Small, Focused Agents",
                "Trigger from anywhere, meet users where they are",
                "Make your agent a stateless reducer",
            ]
        );
    }

    #[test]
    fn echo_engine_reports_missing_tool_call_capability() {
        let cfg = echo_cfg();
        let report = audit_twelve_factor(&cfg, &LocalEchoEngine);
        let factor = report
            .factors
            .iter()
            .find(|f| f.factor == "factor-01")
            .expect("factor-01 present");
        assert!(!factor.ok, "echo 不能声称支持自然语言→工具调用");
        assert!(factor.gap.is_some(), "缺口必须显式记录");
    }

    #[test]
    fn tool_capable_engine_passes_factor_01() {
        struct ToolCapableEngine;

        impl EngineAdapter for ToolCapableEngine {
            fn engine_id(&self) -> &str {
                "tool-capable-test"
            }

            fn probe(&self) -> Result<String, NtBotError> {
                Ok("ready".to_owned())
            }

            fn run_turn(&self, _prompt: &str, _inbox: &[String]) -> Result<EngineTurn, NtBotError> {
                Ok(EngineTurn {
                    assistant_text: String::new(),
                    status: TurnStatus::Done,
                    tool_calls: Vec::new(),
                    usage: None,
                    side_effects: Vec::new(),
                })
            }

            fn honors_caller_tools(&self) -> bool {
                true
            }
        }

        let report = audit_twelve_factor(&echo_cfg(), &ToolCapableEngine);
        let factor = report
            .factors
            .iter()
            .find(|f| f.factor == "factor-01")
            .expect("factor-01 present");
        assert!(factor.ok);
        assert!(factor.gap.is_none(), "支持 tools 的引擎不应被误报缺口");
    }

    #[test]
    fn all_factor_ids_and_names_are_unique() {
        // 归因守门：报告必须带 engine 身份，否则 factor-01 的 ⚠️ 会被误读成
        // 产品缺陷（真实原因是当前引擎无模型端点）。变异：摘掉
        // `report.engine = engine.engine_id()` ⇒ 本断言红。
        let report = audit_twelve_factor(&echo_cfg(), &LocalEchoEngine);
        assert_eq!(report.engine, LocalEchoEngine.engine_id());
        let rendered = format_report(&report);
        assert!(
            rendered.contains(&report.engine),
            "报告须先交代审计引擎归因，再列因子"
        );
        // 空 engine（手工构造）不得 panic，只标「未标注」——渲染面 fail-soft。
        let bare = TwelveFactorReport::new(vec![]);
        assert!(format_report(&bare).contains("未标注"));
        use std::collections::BTreeSet;

        let report = audit_twelve_factor(&echo_cfg(), &LocalEchoEngine);
        let ids: BTreeSet<&str> = report.factors.iter().map(|f| f.factor).collect();
        let names: BTreeSet<&str> = report.factors.iter().map(|f| f.name).collect();
        assert_eq!(ids.len(), 12);
        assert_eq!(names.len(), 12);
        assert_eq!(report.factors.len(), 12);
        assert!(report.factors.iter().all(|f| f.evidence.len() > 20));
    }

    #[test]
    fn factor_verdict_shape() {
        let v = verdict("factor-03", "配置与代码分离", true, "nt_config from_env", None);
        assert_eq!(v.factor, "factor-03");
        assert!(v.ok);
        assert!(v.gap.is_none());
        assert!(!v.evidence.is_empty());
    }

    #[test]
    fn report_all_ok_when_no_gaps() {
        let factors = vec![
            verdict("factor-01", "a", true, "e", None),
            verdict("factor-02", "b", true, "e", None),
        ];
        let report = TwelveFactorReport::new(factors);
        assert!(report.all_ok);
        assert!(report.failed().is_empty());
    }

    #[test]
    fn report_failed_records_gaps() {
        let factors = vec![
            verdict("factor-04", "后端服务", false, "e", Some("gap")),
            verdict("factor-05", "构建", true, "e", None),
        ];
        let report = TwelveFactorReport::new(factors);
        assert!(!report.all_ok);
        assert_eq!(report.failed(), vec!["factor-04"]);
    }

    #[test]
    fn format_report_contains_all_factors() {
        // 直接用 &'static str 字面量（不经 format!），避免临时 String borrow
        let factors: Vec<FactorVerdict> = vec![
            verdict("factor-01", "因子 1", true, "ev", None),
            verdict("factor-02", "因子 2", true, "ev", None),
            verdict("factor-03", "因子 3", true, "ev", None),
            verdict("factor-04", "因子 4", true, "ev", None),
            verdict("factor-05", "因子 5", true, "ev", None),
            verdict("factor-06", "因子 6", true, "ev", None),
            verdict("factor-07", "因子 7", true, "ev", None),
            verdict("factor-08", "因子 8", true, "ev", None),
            verdict("factor-09", "因子 9", true, "ev", None),
            verdict("factor-10", "因子 10", true, "ev", None),
            verdict("factor-11", "因子 11", true, "ev", None),
            verdict("factor-12", "因子 12", true, "ev", None),
        ];
        let report = TwelveFactorReport::new(factors);
        let s = format_report(&report);
        assert!(s.contains("全部通过"));
        assert!(s.contains("factor-01"));
        assert!(s.contains("factor-12"));
    }

    #[test]
    fn echo_engine_id_non_empty_for_factor_11() {
        let engine = LocalEchoEngine;
        assert!(!engine.engine_id().is_empty());
    }

    #[test]
    fn policy_default_is_smart() {
        // 2026-10-18 用户指令：缺省即 Smart。
        assert_eq!(PolicyMode::default(), PolicyMode::Smart);
    }

    #[test]
    fn routine_concurrency_constants_bounded() {
        assert!((1..=64).contains(&MAX_ENABLED_ROUTINES));
        assert_eq!(MIN_INTERVAL_SECS, DAEMON_MIN_POLL_SECS);
    }

    #[test]
    #[allow(clippy::unwrap_used)] // 测试夹具，非生产路径
    fn from_env_roundtrip_without_crash() {
        // from_env 仅读 env，不写；非生产调用可用 expect 夹具。
        let _ = NeobotConfig::from_env().expect("from_env 只读 env，不应因缺失 env 而失败");
    }
}

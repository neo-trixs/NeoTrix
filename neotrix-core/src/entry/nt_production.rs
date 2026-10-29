//! `entry::production` — `neotrix produce` 命令.
//!
//! 把生产核（`neotrix_nebot::nt_production_kernel`）接到 CLI：
//! 读一份**目标契约 spec**（JSON），做一次纯验收判定，输出报告。
//!
//! ## 什么是 spec
//!
//! 一份 spec = 目标 + 交付物种类 + 可检查的硬目标 + 设定库 + 测量值 +
//! 可用能力。`plan` 缺省时用生产核的默认计划。
//!
//! ## 纪律
//!
//! - 只做判定：本命令不调用模型、不联网、不写文件；
//! - 未知交付物字符串直接报错，不静默落到 other；
//! - 解析错误带回 serde 的行列信息，不吞掉原因。

use std::collections::BTreeSet;
use std::path::Path;

use serde::Deserialize;

use neotrix_neobot::nt_production_kernel::{
    audit, default_plan, Canon, CostPair, DeliverableKind, Fact, GoalCheck, Measurement,
    ProductionPlan, ProductionReport,
};

/// JSON 报告视图：把 `release_ready` / `blocking_reasons` 这两个计算值
/// 一并序列化，机器消费方无需重新推导。内核保持纯函数，不改报告结构。
#[derive(serde::Serialize)]
struct ReportView<'a> {
    #[serde(flatten)]
    report: &'a ProductionReport,
    release_ready: bool,
    blocking_reasons: Vec<String>,
}

/// 生产核验收的输入 spec。
#[derive(Debug, Deserialize)]
struct ProductionSpec {
    objective: String,
    #[serde(default = "default_deliverable")]
    deliverable: DeliverableKind,
    #[serde(default)]
    checks: Vec<GoalCheck>,
    #[serde(default)]
    facts: Vec<Fact>,
    /// `(subject, predicate)` 二元组列表。
    #[serde(default)]
    single_valued: BTreeSet<(String, String)>,
    #[serde(default)]
    measurements: Vec<Measurement>,
    #[serde(default)]
    capabilities: Vec<String>,
    /// 缺省 = 用生产核的默认计划。
    #[serde(default)]
    plan: Option<ProductionPlan>,
    #[serde(default)]
    cost: Option<CostPair>,
}

fn default_deliverable() -> DeliverableKind {
    DeliverableKind::Other
}

/// 一次纯验收：
/// 1. 读文件与解析交给 serde，错误原样返回；
/// 2. 没给计划就用默认计划（按交付物种类）；
/// 3. 判定并输出报告（human 或 JSON）。
///
/// 返回值 = `release_ready`，供调用方转成退出码；
/// 阻断是**发现**而不是操作错误，所以不走 `Err`。
pub fn run_produce(spec: &str, want_json: bool) -> Result<bool, String> {
    if spec.trim().is_empty() {
        return Err("spec 为空（需要传 spec JSON 文件路径）".to_owned());
    }
    let parsed: ProductionSpec = parse_spec(Path::new(spec))?;
    if parsed.objective.trim().is_empty() {
        return Err("spec.objective 为空（目标必须写清）".to_owned());
    }
    let canon = Canon {
        facts: parsed.facts.clone(),
        single_valued: parsed.single_valued.clone(),
    };
    let plan = parsed
        .plan
        .clone()
        .unwrap_or_else(|| default_plan(parsed.deliverable));
    let report = audit(
        &parsed.objective,
        parsed.deliverable,
        &parsed.checks,
        &parsed.measurements,
        &canon,
        &plan,
        &parsed.capabilities,
        parsed.cost,
    );
    if want_json {
        let view = ReportView {
            report: &report,
            release_ready: report.release_ready(),
            blocking_reasons: report.blocking_reasons(),
        };
        println!("{}", serde_json::to_string_pretty(&view).map_err(json_err)?);
    } else {
        for line in report.summary_lines() {
            println!("{line}");
        }
        for reason in report.blocking_reasons() {
            println!("blocked: {reason}");
        }
    }
    Ok(report.release_ready())
}

fn parse_spec(path: &Path) -> Result<ProductionSpec, String> {
    let raw = std::fs::read_to_string(path).map_err(err_to_string)?;
    serde_json::from_str::<ProductionSpec>(&raw).map_err(format_parse_error)
}

fn format_parse_error(error: serde_json::Error) -> String {
    let line = error.line();
    let col = error.column();
    format!("spec 解析失败 (line {line}, col {col}): {error}")
}

fn err_to_string(error: std::io::Error) -> String {
    format!("读取 spec 失败: {error}")
}

fn json_err(error: serde_json::Error) -> String {
    format!("序列化报告失败: {error}")
}

/// 供单测用的内存解析（不写盘）。
#[cfg(test)]
impl ProductionSpec {
    fn parse_inline(raw: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(raw)
    }
}

/// 单测：spec 解析与判定均走同一条入口。
#[cfg(test)]
mod tests {
    use super::*;
    use neotrix_neobot::nt_production_kernel::{CheckRule, Verdict};

    fn example_spec() -> String {
        r#"{
  "objective": "12 集短剧",
  "deliverable": "video",
  "checks": [
    {"id": "episodes", "statement": "集数达标", "metric": "episodes", "rule": {"at_least": 12.0}, "hard": true}
  ],
  "facts": [
    {"id": "f1", "subject": "林昭", "predicate": "身份", "value": "刑警", "valid_from": 1, "valid_to": 10}
  ],
  "single_valued": [["林昭", "身份"]],
  "measurements": [],
  "capabilities": ["image.generate"],
  "plan": null
}"#
        .to_owned()
    }

    fn audit_example(measurements: &[Measurement]) -> neotrix_neobot::nt_production_kernel::ProductionReport {
        let spec_raw = example_spec();
        let spec = match ProductionSpec::parse_inline(&spec_raw) {
            Ok(s) => s,
            Err(_) => panic!("example spec 必须可解析"),
        };
        let canon = Canon {
            facts: spec.facts.clone(),
            single_valued: spec.single_valued.clone(),
        };
        let plan = spec
            .plan
            .clone()
            .unwrap_or_else(|| default_plan(spec.deliverable));
        audit(
            &spec.objective,
            spec.deliverable,
            &spec.checks,
            measurements,
            &canon,
            &plan,
            &spec.capabilities,
            None,
        )
    }

    #[test]
    fn plan_defaults_to_deliverable() {
        let spec_raw = example_spec();
        let spec = match ProductionSpec::parse_inline(&spec_raw) {
            Ok(s) => s,
            Err(_) => panic!("example spec 必须可解析"),
        };
        let plan = match spec.plan {
            Some(p) => p,
            None => default_plan(spec.deliverable),
        };
        match plan.topo_order() {
            Ok(order) => {
                assert_eq!(order.first().map(|s| s.kind.as_str()), Some("intake"));
                assert!(order.iter().any(|s| s.kind.as_str() == "adapt"));
            }
            Err(_) => panic!("默认计划必须可拓扑排序"),
        }
    }

    #[test]
    fn missing_measurements_block_release() {
        let report = audit_example(&[]);
        assert_eq!(report.outcomes[0].verdict, Verdict::NotMeasured);
        assert!(!report.release_ready());
    }

    #[test]
    fn measured_pass_releases() {
        let report = audit_example(&[Measurement::exact("episodes", 12.0)]);
        assert_eq!(report.outcomes[0].verdict, Verdict::Pass);
        assert!(report.release_ready());
    }

    #[test]
    fn unknown_deliverable_string_fails_parse() {
        let raw = r#"{"objective":"x","deliverable":"hologram"}"#;
        assert!(
            ProductionSpec::parse_inline(raw).is_err(),
            "未知交付物必须报错"
        );
    }

    #[test]
    fn goal_check_rule_round_trip() {
        let c = GoalCheck::hard("g", "s", "m", CheckRule::AtLeast(10.0));
        let json = match serde_json::to_string(&c) {
            Ok(j) => j,
            Err(_) => panic!("GoalCheck 必须可序列化"),
        };
        match serde_json::from_str::<GoalCheck>(&json) {
            Ok(back) => assert_eq!(back, c),
            Err(_) => panic!("GoalCheck 必须可反序列化"),
        }
    }

    #[test]
    fn unknown_metric_is_not_measured() {
        // 指标名对不上：静默通过比报错更危险，必须按未测量处理。
        let checks = vec![GoalCheck::hard("g", "rtp", "rtp", CheckRule::AtMost(0.96))];
        let measurements = vec![Measurement::exact("weltposition", 1.0)];
        let spec_raw = example_spec();
        let spec = match ProductionSpec::parse_inline(&spec_raw) {
            Ok(s) => s,
            Err(_) => panic!("example spec 必须可解析"),
        };
        let canon = Canon {
            facts: spec.facts.clone(),
            single_valued: spec.single_valued.clone(),
        };
        let plan = spec
            .plan
            .clone()
            .unwrap_or_else(|| default_plan(spec.deliverable));
        let report = audit(
            &spec.objective,
            spec.deliverable,
            &checks,
            &measurements,
            &canon,
            &plan,
            &spec.capabilities,
            None,
        );
        assert_eq!(report.outcomes[0].verdict, Verdict::NotMeasured);
    }
}

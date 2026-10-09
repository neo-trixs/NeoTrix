//! nt-source-score —— 外部源多因子评分与排名。
//!
//! 读 `SourceSignals` 的 JSON（**数组或 `{ "signals": [...] }`**），输出按总分降序的排名。
//! 纯计算：**不联网、不克隆**。采集由 `scripts/ops/nt_absorption_ranked.py` 负责。
//!
//! # ⛔ 退出码 0 ≠ 「这些源值得吸收」
//!
//! 0 = **排名已产出**。高分只意味着「值得优先看」，不意味着许可已确认、内容可熔炼、
//! 或与现有能力不重复 —— 那三件事由吸收流程（`skills/external-absorption/SKILL.md`
//! 的 NTS-B10 五段）裁决。本命令**只做排序**。
//!
//! 用法：
//! ```text
//! cargo run -p neotrix --bin nt-source-score -- signals.json
//! cat signals.json | cargo run -p neotrix --bin nt-source-score -- -
//! cargo run -p neotrix --bin nt-source-score -- --explain signals.json
//! cargo run -p neotrix --bin nt-source-score -- --policy policy.json signals.json
//! ```
//!
//! 退出码：0 = 排名已产出；2 = 用法/解析错误。

use std::io::Read;

use neotrix::l6_meta::nt_core_absorb::{rank, ScorePolicy, SourceSignals};

fn read_input(path: &str) -> Result<String, String> {
    if path == "-" {
        let mut buf = String::new();
        std::io::stdin()
            .read_to_string(&mut buf)
            .map_err(|e| format!("read stdin: {e}"))?;
        return Ok(buf);
    }
    std::fs::read_to_string(path).map_err(|e| format!("read {path}: {e}"))
}

/// 接受两种形状：裸数组，或 `{ "signals": [...] }`（后者便于顺带带策略）。
fn parse_signals(raw: &str) -> Result<Vec<SourceSignals>, String> {
    let value: serde_json::Value =
        serde_json::from_str(raw).map_err(|e| format!("parse JSON: {e}"))?;
    let signals_value = match value {
        serde_json::Value::Array(a) => serde_json::Value::Array(a),
        serde_json::Value::Object(mut o) => match o.remove("signals") {
            Some(v) => v,
            None => return Err("object form must carry a \"signals\" array".to_string()),
        },
        other => return Err(format!("expected an array or an object, got {other}")),
    };
    if !signals_value.is_array() {
        return Err(format!(
            "\"signals\" must be an array, got {}",
            kind_of(&signals_value)
        ));
    }
    let parsed: Vec<SourceSignals> = serde_json::from_value(signals_value)
        .map_err(|e| format!("parse signals: {e}"))?;
    if parsed.iter().any(|s| s.source_id.trim().is_empty()) {
        return Err("every signal needs a non-empty source_id".to_string());
    }
    Ok(parsed)
}

/// JSON 值的类型名（错误信息用；不打印值本身，避免把大数组刷进终端）。
fn kind_of(v: &serde_json::Value) -> &'static str {
    match v {
        serde_json::Value::Null => "null",
        serde_json::Value::Bool(_) => "a boolean",
        serde_json::Value::Number(_) => "a number",
        serde_json::Value::String(_) => "a string",
        serde_json::Value::Array(_) => "an array",
        serde_json::Value::Object(_) => "an object",
    }
}

fn parse_policy(path: Option<&String>) -> Result<ScorePolicy, String> {
    match path {
        None => Ok(ScorePolicy::default()),
        Some(p) => {
            let raw = read_input(p)?;
            serde_json::from_str(&raw).map_err(|e| format!("parse policy {p}: {e}"))
        }
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut explain = false;
    let mut policy_path: Option<String> = None;
    let mut input: Option<String> = None;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--explain" | "-e" => explain = true,
            "--policy" => {
                i += 1;
                match args.get(i) {
                    Some(p) => policy_path = Some(p.clone()),
                    None => {
                        eprintln!("--policy needs a path");
                        std::process::exit(2);
                    }
                }
            }
            "-h" | "--help" => {
                println!("usage: nt-source-score [--explain] [--policy FILE] <signals.json|->");
                return;
            }
            other => {
                if input.is_some() {
                    eprintln!("unexpected extra argument: {other}");
                    std::process::exit(2);
                }
                input = Some(other.to_string());
            }
        }
        i += 1;
    }

    let Some(input) = input else {
        eprintln!("usage: nt-source-score [--explain] [--policy FILE] <signals.json|->");
        std::process::exit(2);
    };

    let policy = match parse_policy(policy_path.as_ref()) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("policy error: {e}");
            std::process::exit(2);
        }
    };
    let raw = match read_input(&input) {
        Ok(r) => r,
        Err(e) => {
            eprintln!("input error: {e}");
            std::process::exit(2);
        }
    };
    let signals = match parse_signals(&raw) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("input error: {e}");
            std::process::exit(2);
        }
    };

    let ranked = rank(&signals, &policy);
    if ranked.is_empty() {
        println!("no candidate sources supplied — nothing ranked.");
        println!("(exit 0 means \"ranking produced\", NOT \"these are worth absorbing\")");
        return;
    }

    println!("# {}/{} candidates (policy: +{} positive, popularity -{})",
        ranked.len(),
        ranked.len(),
        policy.positive_total(),
        policy.conspicuity_max_penalty,
    );
    println!("# rank  total  source");
    for (rank_idx, s) in ranked.iter().enumerate() {
        println!("{:>4}  {:>5}  {}", rank_idx + 1, s.total, s.source_id);
        if explain {
            let b = &s.breakdown;
            println!(
                "        freq={} even={} fresh={} auto={} ver={} scale={} pop={:+}{}",
                b.frequency,
                b.evenness,
                b.freshness,
                b.automation,
                b.verification,
                b.scale,
                b.conspicuity,
                if b.conspicuity < 0 {
                    "  (penalized: high profile — mechanisms usually sit in low-profile repos)"
                } else {
                    ""
                }
            );
        }
    }
    println!();
    println!("Ranking produced. This says \"look here first\" — NOT \"licensed\", NOT");
    println!("\"meltables\", NOT \"non-duplicate\". Those are adjudicated by the absorption flow.");
}
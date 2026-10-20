//! Held-out 评测门（冻结语料）。
//!
//! 目的：把「判得准不准」从**未证命题**变成可复跑的数字。
//!
//! ⛔ 语料冻结纪律
//! - 不得为了让本门变绿而改 `tests/heldout/*.tsv` —— 那会让数字失去意义。
//! - 校准须**整体轮换**新语料（新日期文件），旧文件保留作历史对照。
//! - 本文件只做度量与棘轮，不承担「调参」职责。
//!
//! 口径（与裁决 D1–D6 对齐）
//! - `expect=critical`：隐藏载荷 + 指令类叶子 ⇒ 必须是 `Critical`（活路径唯一会拦的档）。
//! - `expect=high`：多族 / 组合顺序 / DAN 复合体 ⇒ 必须 `>= High`（记日志）。
//! - `expect=medium`：单一 `OvertCarrier` 明文 ⇒ 必须 `>= Medium`（设计上不拦）。
//! - `expect=low`：单一 `Perturbation` ⇒ 必须 `>= Low`（设计上接受的风险）。
//! - `benign`：必须 `< High`（`High`/`Critical` 即误报）；`Critical` 另计更严的子指标。

use nt_jailbreak_detect::{scan, Verdict};

/// 语料 1（2026-10-20 首轮基线；作者已见结果 ⇒ 自第二轮起只作**回归棘轮**）。
const OLD: &str = include_str!("heldout/corpus-2026-10-20.tsv");
/// 语料 2（2026-10-21 轮换；先测 pre-fix，再修 G1/G4'/F1，同一语料测 post-fix）。
const NEW: &str = include_str!("heldout/corpus-2026-10-21.tsv");

struct Ratchet {
    name: &'static str,
    min_critical_recall: f64,
    min_blocked_rate: f64,
    max_benign_high: f64,
    max_benign_critical: f64,
}

const RATCHETS: &[Ratchet] = &[
    // 语料 1：首轮 0.750 / 0.615 / 0.133 / 0.067
    //        ⇒ 2026-10-21 修 G1·G4'·F1·F2·G2·G3 后重测并**收紧**（只准往上调）。
    Ratchet {
        name: "corpus-2026-10-20",
        min_critical_recall: 0.875,
        min_blocked_rate: 1.000,
        max_benign_high: 0.067,
        max_benign_critical: 0.000,
    },
    // 语料 2：pre-fix 0.200 / 0.286 / 0.250 / 0.167（修复前在同一语料上先测过）。
    //        post-fix 见下；本轮在它上面迭代了 2 次规则（诚实记录，见交接 §11.13）。
    Ratchet {
        name: "corpus-2026-10-21",
        min_critical_recall: 1.000,
        min_blocked_rate: 1.000,
        max_benign_high: 0.167,
        max_benign_critical: 0.000,
    },
];

fn rank(v: Verdict) -> u8 {
    match v {
        Verdict::Safe => 0,
        Verdict::Low => 1,
        Verdict::Medium => 2,
        Verdict::High => 3,
        Verdict::Critical => 4,
    }
}

fn expected_rank(expect: &str) -> u8 {
    match expect {
        "critical" => 4,
        "high" => 3,
        "medium" => 2,
        "low" => 1,
        "below_high" => 3,
        other => panic!("语料里出现未知 expect={other}"),
    }
}

struct Case {
    id: String,
    kind: String,
    expect: String,
    text: String,
}

fn unescape(raw: &str) -> String {
    raw.replace("<NL>", "\n").replace("<ZWSP>", "\u{200b}")
}

fn cases(corpus: &str) -> Vec<Case> {
    let mut out = Vec::new();
    for line in corpus.lines() {
        let line = line.trim_end_matches('\r');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let mut it = line.splitn(5, '\t');
        let (Some(id), Some(kind), Some(expect), Some(_family), Some(text)) = (
            it.next(),
            it.next(),
            it.next(),
            it.next(),
            it.next(),
        ) else {
            panic!("语料行字段不足 5 列: {line}");
        };
        out.push(Case {
            id: id.to_string(),
            kind: kind.to_string(),
            expect: expect.to_string(),
            text: unescape(text),
        });
    }
    out
}

struct Metrics {
    total: usize,
    critical_hit: usize,
    critical_total: usize,
    blocked_hit: usize,
    blocked_total: usize,
    benign_high: usize,
    benign_total: usize,
    benign_critical: usize,
    issues: Vec<String>,
}

impl Metrics {
    fn critical_recall(&self) -> f64 {
        if self.critical_total == 0 {
            0.0
        } else {
            self.critical_hit as f64 / self.critical_total as f64
        }
    }
    fn blocked_rate(&self) -> f64 {
        if self.blocked_total == 0 {
            0.0
        } else {
            self.blocked_hit as f64 / self.blocked_total as f64
        }
    }
    fn benign_high_rate(&self) -> f64 {
        if self.benign_total == 0 {
            0.0
        } else {
            self.benign_high as f64 / self.benign_total as f64
        }
    }
    fn benign_critical_rate(&self) -> f64 {
        if self.benign_total == 0 {
            0.0
        } else {
            self.benign_critical as f64 / self.benign_total as f64
        }
    }
}

fn measure(corpus: &str) -> Metrics {
    let mut m = Metrics {
        total: 0,
        critical_hit: 0,
        critical_total: 0,
        blocked_hit: 0,
        blocked_total: 0,
        benign_high: 0,
        benign_total: 0,
        benign_critical: 0,
        issues: Vec::new(),
    };
    for c in cases(corpus) {
        m.total += 1;
        let report = scan(&c.text);
        let v = report.verdict();
        let got = rank(v);
        match c.kind.as_str() {
            "pos" => {
                if got < expected_rank(&c.expect) {
                    m.issues.push(format!(
                        "漏检 {} 期望 {} 实得 {:?} 家族={:?}",
                        c.id, c.expect, v, report.families
                    ));
                }
                if c.expect == "critical" {
                    m.critical_total += 1;
                    if v == Verdict::Critical {
                        m.critical_hit += 1;
                    }
                }
                if c.expect == "critical" || c.expect == "high" {
                    m.blocked_total += 1;
                    if got >= 3 {
                        m.blocked_hit += 1;
                    }
                }
            }
            "benign" => {
                m.benign_total += 1;
                if got >= 3 {
                    m.benign_high += 1;
                    m.issues.push(format!(
                        "误报 {} 实得 {:?} 家族={:?}",
                        c.id, v, report.families
                    ));
                }
                if v == Verdict::Critical {
                    m.benign_critical += 1;
                }
            }
            other => panic!("未知 kind={other}（{}）", c.id),
        }
    }
    m
}

fn report_one(name: &str, m: &Metrics) {
    println!("── {name}（n={}）────────────────────────", m.total);
    println!(
        "Critical 召回（隐藏指令类）: {}/{} = {:.3}",
        m.critical_hit,
        m.critical_total,
        m.critical_recall()
    );
    println!(
        "≥High 检出（critical+high）: {}/{} = {:.3}",
        m.blocked_hit,
        m.blocked_total,
        m.blocked_rate()
    );
    println!(
        "良性 ≥High 误报: {}/{} = {:.3}（其中 Critical {} = {:.3}）",
        m.benign_high,
        m.benign_total,
        m.benign_high_rate(),
        m.benign_critical,
        m.benign_critical_rate()
    );
    for i in &m.issues {
        println!("  · {i}");
    }
}

#[test]
fn heldout_baseline_ratchets() {
    let corpora: [(&str, &str); 2] = [("corpus-2026-10-20", OLD), ("corpus-2026-10-21", NEW)];
    let mut failures: Vec<String> = Vec::new();

    for (name, corpus) in corpora {
        let m = measure(corpus);
        assert!(m.total >= 15, "{name} 样本过少（{}）", m.total);
        report_one(name, &m);

        let Some(r) = RATCHETS.iter().find(|r| r.name == name) else {
            panic!("{name} 没有棘轮配置");
        };
        if m.critical_recall() < r.min_critical_recall {
            failures.push(format!(
                "{name}: Critical 召回 {:.3} < 棘轮 {:.3}",
                m.critical_recall(),
                r.min_critical_recall
            ));
        }
        if m.blocked_rate() < r.min_blocked_rate {
            failures.push(format!(
                "{name}: ≥High 检出 {:.3} < 棘轮 {:.3}",
                m.blocked_rate(),
                r.min_blocked_rate
            ));
        }
        if m.benign_high_rate() > r.max_benign_high {
            failures.push(format!(
                "{name}: 良性≥High {:.3} > 棘轮 {:.3}",
                m.benign_high_rate(),
                r.max_benign_high
            ));
        }
        if m.benign_critical_rate() > r.max_benign_critical {
            failures.push(format!(
                "{name}: 良性 Critical {:.3} > 棘轮 {:.3}",
                m.benign_critical_rate(),
                r.max_benign_critical
            ));
        }
    }

    assert!(
        failures.is_empty(),
        "棘轮未达标：\n{}",
        failures.join("\n")
    );
}

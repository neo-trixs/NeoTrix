//! `nt_diag_stuck` — 卡死/迟钝会话诊断（吸收 claude-code `/stuck`）。
//!
//! 设计判据（claude-code `stuck.ts`）：扫本机同类 agent 进程，按
//! CPU 持续高 / D/T/Z 态 / 高 RSS / 卡死子进程判「卡死」，产诊断报告。
//!
//! ⭐ **诊断只读，永不杀进程**：本模块所有判据都是「看一眼」，
//   不 signal、不 kill。理由：诊断工具的职责是报告，不是处置；误杀一个
//   正在写文件的进程比让它慢着更糟。处置权留人。
//!
//! 可测性分层：`classify_process`（纯函数，吃 ps 行判状态）+ `collect_procs`
//+ `stuck_report`（真跑 ps，可注入 ps 输出做单测）。

use std::process::Command;

/// 一个被扫到的进程行（解析后）。
#[derive(Debug, Clone)]
pub struct ProcRow {
    pub pid: i32,
    /// CPU 百分比（ps `pcpu`；解析失败为 0）。
    pub cpu_pct: f64,
    /// RSS（KB，ps `rss`；解析失败为 0）。
    pub rss_kb: u64,
    /// 运行时长（ps `etime` 原样，如 `01:23:45`）。
    pub etime: String,
    /// 进程状态首字符（ps `state`，取首字符忽略修饰如 `+`/`s`/`<`）。
    pub state: char,
    /// 命令名（ps `comm`）。
    pub comm: String,
    /// 完整命令行（ps `command`）。
    pub command: String,
}

/// 诊断出的症状。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StuckSymptom {
    /// CPU 持续高（≥90%）。
    HighCpu,
    /// D 态（不可中断睡眠，常 I/O 挂起）。
    UninterruptibleIo,
    /// T 态（被停，常见误按 Ctrl+Z）。
    Stopped,
    /// Z 态（僵尸，父进程不回收）。
    Zombie,
    /// RSS 过高（≥4GB，可能内存泄漏致迟钝）。
    HighRss,
}

impl StuckSymptom {
    pub fn label(self) -> &'static str {
        match self {
            Self::HighCpu => "CPU 持续高（疑无限循环）",
            Self::UninterruptibleIo => "D 态不可中断睡眠（疑 I/O 挂起）",
            Self::Stopped => "T 态被停止（疑误按 Ctrl+Z）",
            Self::Zombie => "Z 态僵尸（父进程不回收）",
            Self::HighRss => "RSS 过高（疑内存泄漏致迟钝）",
        }
    }
}

/// 一条诊断结果（进程 + 症状清单）。
#[derive(Debug, Clone)]
pub struct StuckFinding {
    pub proc: ProcRow,
    pub symptoms: Vec<StuckSymptom>,
}

/// 症状判据常量（对齐 claude-code stuck.ts）。
pub const HIGH_CPU_PCT: f64 = 90.0;
/// RSS 判据（KB；4GB = 4194304 KB）。
pub const HIGH_RSS_KB: u64 = 4 * 1024 * 1024;

/// 按症状判据分类一个进程（纯函数，好测）。无症状 ⇒ 空 Vec（健康）。
pub fn classify_process(proc: &ProcRow) -> Vec<StuckSymptom> {
    let mut out = Vec::new();
    if proc.cpu_pct >= HIGH_CPU_PCT {
        out.push(StuckSymptom::HighCpu);
    }
    // state 取首字符（忽略 `+`/`s`/`<` 等修饰）。
    match proc.state.to_ascii_uppercase() {
        'D' => out.push(StuckSymptom::UninterruptibleIo),
        'T' => out.push(StuckSymptom::Stopped),
        'Z' => out.push(StuckSymptom::Zombie),
        _ => {}
    }
    if proc.rss_kb >= HIGH_RSS_KB {
        out.push(StuckSymptom::HighRss);
    }
    out
}

/// 从 ps 原始输出解析进程行（跳过表头与解析失败的行）。
///
/// 期望列序：`pid pcpu rss etime state comm command...`（见 `ps_cmd`）。
pub fn parse_ps_output(raw: &str) -> Vec<ProcRow> {
    let mut out = Vec::new();
    for line in raw.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut fields = line.splitn(7, char::is_whitespace);
        let Some(pid) = fields.next().and_then(|s| s.trim().parse::<i32>().ok()) else {
            continue;
        };
        let cpu_pct = fields.next().and_then(|s| s.trim().parse::<f64>().ok()).unwrap_or(0.0);
        let rss_kb = fields.next().and_then(|s| s.trim().parse::<u64>().ok()).unwrap_or(0);
        let etime = fields.next().unwrap_or("").trim().to_owned();
        let state = fields.next().and_then(|s| s.trim().chars().next()).unwrap_or(' ');
        let comm = fields.next().unwrap_or("").trim().to_owned();
        let command = fields.next().unwrap_or("").trim().to_owned();
        out.push(ProcRow { pid, cpu_pct, rss_kb, etime, state, comm, command });
    }
    out
}

/// ps 命令（macOS/Linux 同参）：只读，绝不 signal。
pub fn ps_cmd() -> Command {
    let mut c = Command::new("ps");
    c.args(["-axo", "pid=,pcpu=,rss=,etime=,state=,comm=,command="]);
    c
}

/// 采集并分类（真跑 ps；ps 不可用/空 ⇒ 空 Vec，不是错）。
pub fn collect_stuck_findings() -> Vec<StuckFinding> {
    let output = match ps_cmd().output() {
        Ok(o) => String::from_utf8_lossy(&o.stdout).into_owned(),
        Err(_) => return Vec::new(),
    };
    findings_from_ps_output(&output)
}

/// 从 ps 输出产诊断（纯函数部分：解析 + 分类）。
pub fn findings_from_ps_output(raw: &str) -> Vec<StuckFinding> {
    parse_ps_output(raw)
        .into_iter()
        .filter_map(|proc| {
            let symptoms = classify_process(&proc);
            if symptoms.is_empty() {
                None
            } else {
                Some(StuckFinding { proc, symptoms })
            }
        })
        .collect()
}

/// 渲染诊断报告（人读）。全健康 ⇒ 直言「未见异常」，不制造事情。
pub fn render_report(findings: &[StuckFinding]) -> String {
    if findings.is_empty() {
        return "诊断完成：未见卡死/迟钝进程。".to_owned();
    }
    let mut out = format!("诊断完成：{} 个进程有症状（诊断只读，未 signal 任何进程）：\n", findings.len());
    for f in findings {
        out.push_str(&format!(
            "  PID {} {} [{}] cpu={:.0}% rss={}KB etime={}\n",
            f.proc.pid, f.proc.comm, f.proc.state, f.proc.cpu_pct, f.proc.rss_kb, f.proc.etime
        ));
        for s in &f.symptoms {
            out.push_str(&format!("    - {}\n", s.label()));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(pid: i32, cpu: f64, rss: u64, state: char) -> ProcRow {
        ProcRow {
            pid,
            cpu_pct: cpu,
            rss_kb: rss,
            etime: "00:10".to_owned(),
            state,
            comm: "neobot".to_owned(),
            command: "/path/neobot".to_owned(),
        }
    }

    #[test]
    fn classify_healthy_has_no_symptom() {
        assert!(classify_process(&row(1, 12.0, 100_000, 'S')).is_empty());
    }

    #[test]
    fn classify_each_symptom() {
        assert_eq!(classify_process(&row(1, 95.0, 100, 'S')), vec![StuckSymptom::HighCpu]);
        assert_eq!(classify_process(&row(1, 5.0, 100, 'D')), vec![StuckSymptom::UninterruptibleIo]);
        assert_eq!(classify_process(&row(1, 5.0, 100, 'T')), vec![StuckSymptom::Stopped]);
        assert_eq!(classify_process(&row(1, 5.0, 100, 'Z')), vec![StuckSymptom::Zombie]);
        assert_eq!(classify_process(&row(1, 5.0, HIGH_RSS_KB, 'S')), vec![StuckSymptom::HighRss]);
    }

    /// 状态修饰符（`+`/`s`/`<`）不影响首字符判据。
    #[test]
    fn classify_ignores_state_modifiers() {
        assert_eq!(classify_process(&row(1, 5.0, 100, '+')), Vec::<StuckSymptom>::new());
        // 但 `Ds` 这类组合若首字符是 D ⇒ 仍判 D。
        assert_eq!(classify_process(&row(1, 5.0, 100, 'd')), vec![StuckSymptom::UninterruptibleIo]);
    }

    #[test]
    fn parse_ps_output_skips_header_and_bad_lines() {
        let raw = "  PID %CPU   RSS ELAPSED STAT COMMAND\n1234 95.0 5000000 01:23 Rs+ /path/neobot\nnot a row\n5678  3.0  10000 00:01 S  /bin/sleep\n";
        let rows = parse_ps_output(raw);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].pid, 1234);
        assert_eq!(rows[0].cpu_pct, 95.0);
        assert_eq!(rows[0].state, 'R');
        assert_eq!(rows[1].pid, 5678);
    }

    /// 诊断只从症状出发：健康进程不进报告。
    #[test]
    fn findings_only_include_symptomatic() {
        let raw = "1 10.0 1000 00:01 S /bin/healthy\n2 99.0 1000 00:02 R /bin/spin\n";
        let findings = findings_from_ps_output(raw);
        assert_eq!(findings.len(), 1);
        assert_eq!(findings[0].proc.pid, 2);
        assert_eq!(findings[0].symptoms, vec![StuckSymptom::HighCpu]);
    }

    /// 全健康 ⇒ 直言未见异常，不制造事情（对齐 stuck.ts「不 post all-clear」）。
    #[test]
    fn report_healthy_says_nothing_found() {
        let text = render_report(&[]);
        assert!(text.contains("未见卡死"), "全健康须直言：{text}");
    }

    #[test]
    fn report_lists_symptoms_and_declares_read_only() {
        let findings = vec![StuckFinding { proc: row(9, 99.0, HIGH_RSS_KB, 'D'), symptoms: classify_process(&row(9, 99.0, HIGH_RSS_KB, 'D')) }];
        let text = render_report(&findings);
        assert!(text.contains("PID 9"));
        assert!(text.contains("CPU 持续高") && text.contains("D 态") && text.contains("RSS 过高"));
        assert!(text.contains("未 signal"), "须声明只读：{text}");
    }
}

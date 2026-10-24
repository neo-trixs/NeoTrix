//! `nt_token_budget` — Token 预算自动持续模式（TOKEN_BUDGET，吸收 claude-code-best）。
//!
//! 让用户在输入里指定 output token 目标（如 `+500k`、`spend 2M tokens`），
//! neobot 自动持续工作直到达到目标，无需反复催继续。
//!
//! 三条纪律：
//! 1. 解析是纯函数（三种形态：开头简写 / 结尾简写 / 完整语法），单测锁定；
//! 2. 判据只有「已用 ≥ 目标 × 0.9」才停（90% 阈值，与上游同口径）；
//! 3. 剥除后的正文回给模型 —— 预算语法是给机器看的，不是任务内容。
//!
//! 与 `nt_budget` 的分工：`nt_budget` 管「还能开几轮/几个任务」（准入闸），
//! 本模块管「这一轮要产出多少 token 才收尾」（持续驱动力）。

/// 单位倍率：k/m/b（大小写不敏感）。
fn unit_multiplier(unit: char) -> Option<u64> {
    match unit.to_ascii_lowercase() {
        'k' => Some(1_000),
        'm' => Some(1_000_000),
        'b' => Some(1_000_000_000),
        _ => None,
    }
}

/// 完成阈值比例：已用 ≥ 目标 × 该比例 ⇒ 判「已达成」。
pub const COMPLETION_RATIO: f64 = 0.9;

/// 解析结果：目标 token 数 + 剥除预算语法后的正文。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedBudget {
    /// 目标 output token 数（> 0）。
    pub target: u64,
    /// 剥掉预算语法后的正文（连续空白归一为单空格；可能为空串）。
    pub text: String,
}

/// 解析失败原因（诚实枚举，不做假绿）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParseError {
    /// 输入里没有预算语法。
    NoBudget,
    /// 有预算语法但数值非法（0）。
    BadNumber,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoBudget => write!(f, "no token budget syntax found"),
            Self::BadNumber => write!(f, "invalid token budget number"),
        }
    }
}

/// 从一段文本里解析出第一个预算标记（三种形态都认）：
/// ① 开头简写 `+500k`
/// ② 结尾简写 `帮我重构 +2m`
/// ③ 完整语法 `spend 2M tokens` / `use 1B tokens`
///
/// 返回 `(数值, 单位, 匹配区间)`；无命中返回 `None`。
fn find_budget_span(text: &str) -> Option<(u64, std::ops::Range<usize>)> {
    // ③ 完整语法优先（它最长，先摘掉免得被简写误切）。
    if let Some(hit) = find_verbose(text) {
        return Some(hit);
    }
    // ① 开头简写。
    if let Some(hit) = find_shorthand_start(text) {
        return Some(hit);
    }
    // ② 结尾简写。
    find_shorthand_end(text)
}

/// 完整语法：`(spend|use) <num><unit> tokens?`。
fn find_verbose(text: &str) -> Option<(u64, std::ops::Range<usize>)> {
    let lower = text.to_ascii_lowercase();
    for verb in ["spend ", "use "] {
        let mut from = 0usize;
        while let Some(rel) = lower[from..].find(verb) {
            let start = from + rel;
            let after = &text[start + verb.len()..];
            let Some((num, _unit, len)) = parse_number_unit(after) else {
                from = start + verb.len();
                continue;
            };
            let rest = &after[len..];
            let ws = rest.len() - rest.trim_start().len();
            let rest_trim = rest.trim_start();
            let kw_len = if rest_trim.starts_with("tokens") {
                6
            } else if rest_trim.starts_with("token") {
                5
            } else {
                from = start + verb.len();
                continue;
            };
            let end = start + verb.len() + len + ws + kw_len;
            return Some((num, start..end));
        }
    }
    None
}

/// 开头简写：`+<num><unit>`（允许前导空白）。
fn find_shorthand_start(text: &str) -> Option<(u64, std::ops::Range<usize>)> {
    let lead = text.len() - text.trim_start().len();
    let rest = &text[lead..];
    if !rest.starts_with('+') {
        return None;
    }
    let (num, _unit, len) = parse_number_unit(&rest[1..])?;
    Some((num, lead..lead + 1 + len))
}

/// 结尾简写：` +<num><unit>`（`+` 前须是空白 —— 防 `a+500k` 粘词误判）。
fn find_shorthand_end(text: &str) -> Option<(u64, std::ops::Range<usize>)> {
    let trimmed = text.trim_end();
    let plus = trimmed.rfind('+')?;
    if plus > 0 && !trimmed[..plus].ends_with([' ', '\t', '\n']) {
        return None;
    }
    let (num, _unit, len) = parse_number_unit(&trimmed[plus + 1..])?;
    Some((num, plus..plus + 1 + len))
}

/// 解析「数字 + 单位」前缀，返回 (数值, 单位字符, 消耗字节数)。
fn parse_number_unit(s: &str) -> Option<(u64, char, usize)> {
    let bytes = s.as_bytes();
    let mut i = 0usize;
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        i += 1;
    }
    if i == 0 {
        return None;
    }
    let int_end = i;
    if i < bytes.len() && bytes[i] == b'.' {
        i += 1;
        let frac_start = i;
        while i < bytes.len() && bytes[i].is_ascii_digit() {
            i += 1;
        }
        if i == frac_start {
            return None;
        }
    }
    let num_end = i;
    let unit = *s.as_bytes().get(num_end)? as char;
    if !unit.is_ascii_alphabetic() {
        return None;
    }
    let mult = unit_multiplier(unit)?;
    let raw = &s[..num_end];
    let (int_part, frac_part) = match raw.split_once('.') {
        Some((a, b)) => (a, b),
        None => (raw, ""),
    };
    let base: u64 = int_part.parse().ok()?;
    let scaled = base.checked_mul(mult)?;
    let value = if frac_part.is_empty() {
        scaled
    } else {
        let digits = frac_part.len().min(6) as u32;
        let frac_val: u64 = frac_part[..digits as usize].parse().unwrap_or(0);
        let divisor = 10u64.checked_pow(digits)?;
        let frac_scaled = mult / divisor;
        scaled.checked_add(frac_val.checked_mul(frac_scaled)?)?
    };
    let _ = int_end;
    Some((value, unit, num_end + 1))
}

/// 主入口：解析文本，产出目标 token 与剥除后的正文。
pub fn parse(text: &str) -> Result<ParsedBudget, ParseError> {
    let Some((target, span)) = find_budget_span(text) else {
        return Err(ParseError::NoBudget);
    };
    if target == 0 {
        return Err(ParseError::BadNumber);
    }
    let mut out = String::with_capacity(text.len());
    out.push_str(&text[..span.start]);
    out.push_str(&text[span.end..]);
    let cleaned = out.split_whitespace().collect::<Vec<_>>().join(" ");
    Ok(ParsedBudget {
        target,
        text: cleaned,
    })
}

/// 持续判定：已用 output token 与目标比较，返回「是否继续」。
///
/// 判据只有一条：`used < target * 0.9` ⇒ 继续；否则收尾。
/// `target == 0` 视为「无预算」⇒ 不收尾（由调用方决定下一步）。
pub fn should_continue(used: u64, target: u64) -> bool {
    if target == 0 {
        return false;
    }
    (used as f64) < (target as f64) * COMPLETION_RATIO
}

/// 进度快照（UI/CLI 展示面）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Progress {
    pub used: u64,
    pub target: u64,
    /// 0..=100+（可能超 100，不夹）。
    pub percent: f64,
    pub done: bool,
}

/// 算一帧进度（纯函数，供 `run`/`chat` 与测试共用）。
pub fn progress(used: u64, target: u64) -> Progress {
    let percent = if target == 0 {
        0.0
    } else {
        (used as f64) / (target as f64) * 100.0
    };
    Progress {
        used,
        target,
        percent,
        done: !should_continue(used, target),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_start_shorthand() {
        let p = parse("+500k 帮我重构").expect("start");
        assert_eq!(p.target, 500_000);
        assert_eq!(p.text, "帮我重构");
    }

    #[test]
    fn parses_end_shorthand() {
        let p = parse("帮我重构这个模块 +2m").expect("end");
        assert_eq!(p.target, 2_000_000);
        assert_eq!(p.text, "帮我重构这个模块");
    }

    #[test]
    fn parses_verbose_forms() {
        let p = parse("please spend 2M tokens on this").expect("verbose m");
        assert_eq!(p.target, 2_000_000);
        assert_eq!(p.text, "please on this");
        let p = parse("use 1B tokens now").expect("verbose b");
        assert_eq!(p.target, 1_000_000_000);
    }

    #[test]
    fn unit_case_insensitive() {
        assert_eq!(parse("+1K").expect("k").target, 1_000);
        assert_eq!(parse("+1M").expect("m").target, 1_000_000);
    }

    #[test]
    fn no_budget_is_error_not_zero() {
        assert_eq!(parse("just do it").unwrap_err(), ParseError::NoBudget);
    }

    #[test]
    fn zero_and_bad_numbers_rejected() {
        assert_eq!(parse("+0k").unwrap_err(), ParseError::BadNumber);
        assert_eq!(parse("+k").unwrap_err(), ParseError::NoBudget);
        assert_eq!(parse("+1x").unwrap_err(), ParseError::NoBudget);
    }

    #[test]
    fn glued_plus_not_treated_as_budget() {
        // `a+500k` 粘在词里 ⇒ 不算预算（防把版本号/路径误当目标）。
        assert_eq!(parse("see a+500k here").unwrap_err(), ParseError::NoBudget);
    }

    #[test]
    fn continue_uses_ninety_percent_threshold() {
        assert!(should_continue(0, 1000));
        assert!(should_continue(899, 1000));
        assert!(!should_continue(900, 1000), "90% 即收尾");
        assert!(!should_continue(1000, 1000));
        assert!(!should_continue(0, 0), "无预算不收尾");
    }

    #[test]
    fn progress_reports_percent_and_done() {
        let p = progress(250, 1000);
        assert_eq!(p.percent, 25.0);
        assert!(!p.done);
        let d = progress(950, 1000);
        assert!(d.done);
    }

    #[test]
    fn decimal_budget_supported() {
        let p = parse("+1.5k go").expect("decimal");
        assert_eq!(p.target, 1_500);
    }
}

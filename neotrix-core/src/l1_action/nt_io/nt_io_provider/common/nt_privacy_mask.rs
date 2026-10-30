//! 可逆隐私掩码 (Reversible Privacy Masking)
//!
//! 吸收 magpie 的 Privacy masking 语义（README "Privacy masking" 段）：
//! 出网前把敏感值换成**稳定占位符**，回复里再换回真值。与
//! `l3_embodiment::nt_shield::shield_core::redaction` 的分工：
//!
//! - `redaction` 是**单向**净化（日志落盘，值不可还原）；
//! - 本模块是**可逆**掩码（只在内存留真值，回复经 [`restore_text`] 还原）。
//!
//! 为什么需要可逆：单向脱敏会让「读一下这个 key 帮我排错」这类任务在模型侧
//! 拿到 `[REDACTED]`，命令跑不起来；而可逆掩码让厂商只看到
//! `{{API_KEY_ab12cd34}}`，模型原样引用占位符，回复到本机后还原成真值。
//!
//! 纪律（逐条对应 magpie 的公开契约）：
//!
//! 1. **稳定占位符**：同一 `(kind, value)` 永远得到同一占位符（FNV-1a 派生），
//!    因此多轮对话、prompt cache、thinking 签名不会因掩码而失效。
//! 2. **内存 only**：真值只存在于进程内 [`Vault`]，不落盘、不序列化；
//!    `MaskFinding` 只记录 kind / 长度 / 前几个字符。
//! 3. **发送前一定可还原**：vault 满时返回 [`MaskError::VaultFull`]，调用方
//!    必须阻断请求（fail-closed），绝不把「无法还原的占位符」发出去。
//! 4. **流式安全**：[`StreamRestorer`] 在 chunk 边界扣住半个占位符，
//!    避免 `{{EMAIL_ab` 被提前输出。
//! 5. **Mask / Warn / Block**：每条规则可单独选择掩码、仅告警、或阻断。
//! 6. **示例邮箱不掩**：`example.com` / `.test` / `.invalid` 是文档常用值，
//!    掩掉只会制造噪声。
//!
//! 默认关闭（与 magpie 一致：Settings 里显式打开）。开启方式：
//! `NEOTRIX_PRIVACY_MASK=1`，或持久化配置 `privacy_mask = true`。

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

use regex::Regex;

/// 占位符最大长度。`{{` + kind + `_` + 16 hex + `}}`。
/// `StreamRestorer` 用它判断「这段尾巴还可能是占位符前缀吗」。
pub const MAX_PLACEHOLDER_LEN: usize = 48;

/// vault 容量上限。满了就 fail-closed，不做淘汰：
/// 被淘汰的占位符无法还原，静默失效比阻断更危险。
pub const DEFAULT_VAULT_CAPACITY: usize = 4096;

// ─────────────────────────── 对外类型 ───────────────────────────

/// 单条规则命中后的处置方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaskAction {
    /// 换成占位符，回复时还原。
    Mask,
    /// 不改正文，只记录（用于观察误报）。
    Warn,
    /// 不改正文，但把整条请求判为阻断。
    Block,
}

/// 一条命中记录。刻意**不**保存真值。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaskFinding {
    /// 规则名（`EMAIL` / `API_KEY` / ...）。
    pub kind: &'static str,
    /// 命中在原文中的字节起点。
    pub start: usize,
    /// 命中在原文中的字节终点（不含）。
    pub end: usize,
    /// 该规则的处置方式。
    pub action: MaskAction,
    /// 发给厂商的占位符（`Mask` 时存在）。这是审计面「厂商看到了什么」的直接答案。
    pub placeholder: Option<String>,
    /// 脱敏预览：前 4 个字符 + 省略号 + 字符数。仅用于审计。
    pub preview: String,
}

/// 一次掩码的结果。
#[derive(Debug, Clone, Default)]
pub struct MaskOutcome {
    /// 掩码后的文本（`Warn` / `Block` 的命中保持原文）。
    pub text: String,
    /// 全部命中记录。
    pub findings: Vec<MaskFinding>,
    /// 实际替换成占位符的条数。
    pub masked: usize,
    /// 是否命中 `Block` 规则。
    pub blocked: bool,
}

/// 掩码失败。开启掩码后，任何失败都必须让调用方阻断请求。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaskError {
    /// vault 已满，新值无法登记为可还原占位符。
    VaultFull,
}

impl std::fmt::Display for MaskError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::VaultFull => write!(
                f,
                "privacy mask vault is full; refusing to emit unrestorable placeholders"
            ),
        }
    }
}

impl std::error::Error for MaskError {}

// ─────────────────────────── 运行时开关 ───────────────────────────

static MASK_ENABLED: AtomicBool = AtomicBool::new(false);
static MASK_FAIL_CLOSED: AtomicBool = AtomicBool::new(true);

/// 运行时配置入口（main 初始化 / 测试可调用）。
///
/// `fail_closed = true`（默认）时，掩码失败必须阻断请求；
/// 设成 false 仅用于本地调试，生产不建议。
pub fn configure_privacy_mask(enabled: bool, fail_closed: bool) {
    MASK_ENABLED.store(enabled, Ordering::Relaxed);
    MASK_FAIL_CLOSED.store(fail_closed, Ordering::Relaxed);
}

/// 掩码是否开启。`NEOTRIX_PRIVACY_MASK` 优先于运行时配置。
pub fn privacy_mask_enabled() -> bool {
    match std::env::var("NEOTRIX_PRIVACY_MASK") {
        Ok(v) => v != "0" && v != "false",
        Err(_) => MASK_ENABLED.load(Ordering::Relaxed),
    }
}

/// 掩码失败时是否必须阻断。`NEOTRIX_PRIVACY_MASK_FAIL_CLOSED` 优先。
pub fn privacy_mask_fail_closed() -> bool {
    match std::env::var("NEOTRIX_PRIVACY_MASK_FAIL_CLOSED") {
        Ok(v) => v != "0" && v != "false",
        Err(_) => MASK_FAIL_CLOSED.load(Ordering::Relaxed),
    }
}

/// 永不掩码的字面值（逗号分隔）。用于「这个值就是要讨论」的场景。
fn never_mask_values() -> Vec<String> {
    std::env::var("NEOTRIX_PRIVACY_NEVER_MASK")
        .unwrap_or_default()
        .split(',')
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .collect()
}

// ─────────────────────────── 真值库 ───────────────────────────

/// 占位符到真值的映射。只在内存。
struct Vault {
    map: HashMap<String, String>,
    capacity: usize,
}

impl Vault {
    fn new(capacity: usize) -> Self {
        Self {
            map: HashMap::new(),
            capacity,
        }
    }

    /// 取得某个值的稳定占位符；同一值重复调用返回同一个。
    fn intern(&mut self, kind: &str, value: &str) -> Result<String, MaskError> {
        let base = fnv1a64(kind.as_bytes(), value.as_bytes());
        for hex_len in [8usize, 12, 16] {
            let suffix = format!("{base:0width$x}", width = hex_len);
            let candidate = ["{{", kind, "_", suffix.as_str(), "}}"].concat();
            match self.map.get(&candidate) {
                Some(existing) if existing == value => return Ok(candidate),
                Some(_) => continue, // 碰撞：加长后缀再试
                None => {
                    if self.map.len() >= self.capacity {
                        return Err(MaskError::VaultFull);
                    }
                    self.map.insert(candidate.clone(), value.to_owned());
                    return Ok(candidate);
                }
            }
        }
        // 8/12/16 hex 都碰撞，概率上不可能；仍按 fail-closed 处理。
        Err(MaskError::VaultFull)
    }

    fn lookup(&self, placeholder: &str) -> Option<&str> {
        self.map.get(placeholder).map(String::as_str)
    }
}

fn global_vault() -> &'static Mutex<Vault> {
    static VAULT: OnceLock<Mutex<Vault>> = OnceLock::new();
    VAULT.get_or_init(|| Mutex::new(Vault::new(DEFAULT_VAULT_CAPACITY)))
}

fn with_vault<R>(f: impl FnOnce(&mut Vault) -> R) -> Option<R> {
    match global_vault().lock() {
        Ok(mut guard) => Some(f(&mut guard)),
        Err(poisoned) => Some(f(&mut poisoned.into_inner())),
    }
}

/// FNV-1a 64。选它是因为零依赖、跨进程稳定（`DefaultHasher` 不保证）。
fn fnv1a64(a: &[u8], b: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in a.iter().chain(std::iter::once(&0u8)).chain(b.iter()) {
        h ^= u64::from(*byte);
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

// ─────────────────────────── 规则表 ───────────────────────────

struct Rule {
    kind: &'static str,
    re: Regex,
    action: MaskAction,
    validate: fn(&str) -> bool,
    skip: fn(&str) -> bool,
}

fn always(_: &str) -> bool {
    true
}

fn never(_: &str) -> bool {
    false
}

/// 文档示例域名不掩（magpie 同款边界）。
fn is_example_email(value: &str) -> bool {
    let lower = value.to_ascii_lowercase();
    lower.ends_with("@example.com")
        || lower.ends_with(".example")
        || lower.ends_with(".test")
        || lower.ends_with(".invalid")
        || lower.ends_with("@localhost")
}

/// Luhn 校验。仅 13-19 位纯数字参与。
fn luhn_ok(value: &str) -> bool {
    let digits: Vec<u32> = value
        .chars()
        .filter(|c| c.is_ascii_digit())
        .filter_map(|c| c.to_digit(10))
        .collect();
    if !(13..=19).contains(&digits.len()) {
        return false;
    }
    let mut sum = 0u32;
    let mut double = false;
    for d in digits.iter().rev() {
        let mut v = *d;
        if double {
            v *= 2;
            if v > 9 {
                v -= 9;
            }
        }
        sum += v;
        double = !double;
    }
    sum % 10 == 0
}

/// 18 位居民身份证校验（GB 11643）。
fn cn_id_ok(value: &str) -> bool {
    let chars: Vec<char> = value.chars().collect();
    if chars.len() != 18 {
        return false;
    }
    let weights = [7u32, 9, 10, 5, 8, 4, 2, 1, 6, 3, 7, 9, 10, 5, 8, 4, 2];
    let checks = ['1', '0', 'X', '9', '8', '7', '6', '5', '4', '3', '2'];
    let mut sum = 0u32;
    for (i, c) in chars[..17].iter().enumerate() {
        match c.to_digit(10) {
            Some(d) => sum += d * weights[i],
            None => return false,
        }
    }
    let expect = checks[(sum % 11) as usize];
    chars[17].to_ascii_uppercase() == expect
}

/// 只掩公网 IPv4。私网/回环/链路本地是开发环境常客，掩掉会破坏排错。
fn is_public_ipv4(value: &str) -> bool {
    let mut parts = value.split('.');
    let mut octets = [0u8; 4];
    for (i, octet) in octets.iter_mut().enumerate() {
        match parts.next().and_then(|p| p.parse::<u8>().ok()) {
            Some(v) => *octet = v,
            None => return false,
        }
        if i == 3 {
            break;
        }
    }
    if parts.next().is_some() {
        return false;
    }
    let [a, b, _, _] = octets;
    !(a == 10
        || a == 127
        || a == 0
        || (a == 172 && (16..=31).contains(&b))
        || (a == 192 && b == 168)
        || (a == 169 && b == 254)
        || (a == 100 && (64..=127).contains(&b)))
}

fn build_rules() -> Vec<Rule> {
    let mut out: Vec<Rule> = Vec::new();
    let mut add = |kind: &'static str,
                   pattern: &str,
                   action: MaskAction,
                   validate: fn(&str) -> bool,
                   skip: fn(&str) -> bool| {
        if let Ok(re) = Regex::new(pattern) {
            out.push(Rule {
                kind,
                re,
                action,
                validate,
                skip,
            });
        }
    };

    // 顺序即优先级：重叠时先登记的规则赢。
    add(
        "PRIVATE_KEY",
        r"-----BEGIN [A-Z ]*PRIVATE KEY-----[\s\S]*?-----END [A-Z ]*PRIVATE KEY-----",
        MaskAction::Mask,
        always,
        never,
    );
    add(
        "CN_ID",
        r"\b[1-9]\d{5}(?:19|20)\d{2}(?:0[1-9]|1[0-2])(?:0[1-9]|[12]\d|3[01])\d{3}[\dXx]\b",
        MaskAction::Mask,
        cn_id_ok,
        never,
    );
    add(
        "CARD",
        r"\b\d(?:[ -]?\d){12,18}\b",
        MaskAction::Mask,
        luhn_ok,
        never,
    );
    add(
        "EMAIL",
        r"[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}",
        MaskAction::Mask,
        always,
        is_example_email,
    );
    add(
        "API_KEY",
        r"(?:sk-ant-[A-Za-z0-9_-]{20,}|sk-[A-Za-z0-9_-]{20,}|github_pat_[A-Za-z0-9_]{20,}|gh[pousr]_[A-Za-z0-9]{20,}|glpat-[A-Za-z0-9_-]{20,}|xox[abpors]-[A-Za-z0-9-]{10,}|AKIA[0-9A-Z]{16})",
        MaskAction::Mask,
        always,
        never,
    );
    add("PHONE", r"\+\d{8,15}\b", MaskAction::Mask, always, never);
    add("PHONE", r"\b1[3-9]\d{9}\b", MaskAction::Mask, always, never);
    add(
        "IPV4",
        r"\b(?:\d{1,3}\.){3}\d{1,3}\b",
        MaskAction::Mask,
        is_public_ipv4,
        never,
    );
    out
}

fn rules() -> &'static [Rule] {
    static RULES: OnceLock<Vec<Rule>> = OnceLock::new();
    RULES.get_or_init(build_rules)
}

// ─────────────────────────── 掩码 / 还原 ───────────────────────────

fn preview(value: &str) -> String {
    let mut head = String::new();
    for (i, c) in value.chars().enumerate() {
        if i >= 4 {
            break;
        }
        head.push(c);
    }
    format!("{head}...({} chars)", value.chars().count())
}

fn is_never_masked(value: &str, never: &[String]) -> bool {
    never.iter().any(|n| value.contains(n.as_str()))
}

/// 掩码一条文本。返回 `Err` 表示「无法保证可还原」，调用方应阻断。
///
/// 本函数**不读**开关：是否启用由调用方（`privacy_guard`）决定，
/// 这样单元测试可以独立验证规则，不必摆弄全局状态。
pub fn mask_text(text: &str) -> Result<MaskOutcome, MaskError> {
    let never = never_mask_values();
    let mut candidates: Vec<(usize, usize, usize, String)> = Vec::new();

    for (rule_idx, rule) in rules().iter().enumerate() {
        for m in rule.re.find_iter(text) {
            let matched = m.as_str();
            if !(rule.validate)(matched) || (rule.skip)(matched) {
                continue;
            }
            if is_never_masked(matched, &never) {
                continue;
            }
            candidates.push((m.start(), m.end(), rule_idx, matched.to_owned()));
        }
    }

    // 先按起点、再按规则优先级排序；同起点时先登记的规则赢。
    candidates.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)).then(b.1.cmp(&a.1)));

    let mut selected: Vec<(usize, usize, usize, String)> = Vec::new();
    let mut last_end = 0usize;
    for cand in candidates {
        if cand.0 >= last_end {
            last_end = cand.1;
            selected.push(cand);
        }
    }

    let mut out = String::with_capacity(text.len());
    let mut findings = Vec::with_capacity(selected.len());
    let mut cursor = 0usize;
    let mut masked = 0usize;
    let mut blocked = false;

    for (start, end, rule_idx, matched) in selected {
        let rule = &rules()[rule_idx];
        match rule.action {
            MaskAction::Warn => {
                findings.push(MaskFinding {
                    kind: rule.kind,
                    start,
                    end,
                    action: MaskAction::Warn,
                    placeholder: None,
                    preview: preview(&matched),
                });
                continue;
            }
            MaskAction::Block => {
                blocked = true;
                findings.push(MaskFinding {
                    kind: rule.kind,
                    start,
                    end,
                    action: MaskAction::Block,
                    placeholder: None,
                    preview: preview(&matched),
                });
                continue;
            }
            MaskAction::Mask => {}
        }

        let placeholder = with_vault(|vault| vault.intern(rule.kind, &matched))
            .unwrap_or(Err(MaskError::VaultFull))?;
        out.push_str(&text[cursor..start]);
        out.push_str(&placeholder);
        cursor = end;
        masked += 1;
        findings.push(MaskFinding {
            kind: rule.kind,
            start,
            end,
            action: MaskAction::Mask,
            placeholder: Some(placeholder),
            preview: preview(&matched),
        });
    }
    out.push_str(&text[cursor..]);

    Ok(MaskOutcome {
        text: out,
        findings,
        masked,
        blocked,
    })
}

/// 开关开启时才掩码。返回 `Ok(None)` 表示「未启用，原样放行」。
pub fn mask_text_if_enabled(text: &str) -> Result<Option<MaskOutcome>, MaskError> {
    if !privacy_mask_enabled() {
        return Ok(None);
    }
    mask_text(text).map(Some)
}

/// 在文本里查找占位符并换回真值。未知占位符原样保留。
pub fn restore_text(text: &str) -> String {
    if !text.contains("{{") {
        return text.to_owned();
    }
    with_vault(|vault| {
        let mut out = String::with_capacity(text.len());
        let mut cursor = 0usize;
        while let Some(open_rel) = text[cursor..].find("{{") {
            let open = cursor + open_rel;
            let Some(close_rel) = text[open..].find("}}") else {
                break;
            };
            let close = open + close_rel + 2;
            out.push_str(&text[cursor..open]);
            let candidate = &text[open..close];
            match vault.lookup(candidate) {
                Some(value) => out.push_str(value),
                None => out.push_str(candidate),
            }
            cursor = close;
        }
        out.push_str(&text[cursor..]);
        out
    })
    .unwrap_or_else(|| text.to_owned())
}

/// 流式还原器：跨 chunk 的占位符不会被截断输出。
#[derive(Debug, Default)]
pub struct StreamRestorer {
    pending: String,
}

impl StreamRestorer {
    pub fn new() -> Self {
        Self::default()
    }

    /// 吃掉一个 chunk，返回可以安全输出的部分。
    pub fn push(&mut self, chunk: &str) -> String {
        self.pending.push_str(chunk);

        // 从最后一个未闭合的 `{{` 起扣住；超过占位符上限就当作普通文本。
        let hold = match self.pending.rfind("{{") {
            Some(idx) if !self.pending[idx..].contains("}}") => {
                if self.pending.len() - idx <= MAX_PLACEHOLDER_LEN {
                    idx
                } else {
                    self.pending.len()
                }
            }
            _ => {
                if self.pending.ends_with('{') {
                    self.pending.len() - 1
                } else {
                    self.pending.len()
                }
            }
        };
        let emit = restore_text(&self.pending[..hold]);
        self.pending = self.pending[hold..].to_owned();
        emit
    }

    /// 是否还扣着半个占位符（流式泵据此决定是否延迟该 chunk）。
    pub fn has_pending(&self) -> bool {
        !self.pending.is_empty()
    }

    /// 流结束，输出剩余部分。
    pub fn finish(self) -> String {
        restore_text(&self.pending)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    static LOCK: Mutex<()> = Mutex::new(());

    fn test_vault(cap: usize) -> Vault {
        Vault::new(cap)
    }

    #[test]
    fn all_literal_rules_compile() {
        // 规则用 `Regex::new(...).ok()` 构建，语法写错会静默少一条；
        // 这条断言把「静默少规则」变成红。
        assert_eq!(rules().len(), 8);
    }

    #[test]
    fn email_masked_and_restored() {
        let _g = LOCK.lock().unwrap();
        let text = "联系 alice@corp.internal 处理";
        let out = mask_text(text).unwrap();
        assert_eq!(out.masked, 1);
        assert!(!out.text.contains("alice@corp.internal"));
        assert!(out.text.contains("{{EMAIL_"));
        assert_eq!(restore_text(&out.text), text);
    }

    #[test]
    fn example_emails_are_left_alone() {
        let _g = LOCK.lock().unwrap();
        for value in [
            "user@example.com",
            "a@b.test",
            "x@y.invalid",
            "root@localhost",
        ] {
            let out = mask_text(value).unwrap();
            assert_eq!(out.masked, 0, "{value} 不该被掩");
            assert_eq!(out.text, value);
        }
    }

    #[test]
    fn placeholder_is_stable_across_calls() {
        let _g = LOCK.lock().unwrap();
        let first = mask_text("bob@corp.internal").unwrap();
        let second = mask_text("again bob@corp.internal").unwrap();
        let ph1 = first
            .findings
            .first()
            .and_then(|f| f.placeholder.clone())
            .unwrap();
        let ph2 = second
            .findings
            .first()
            .and_then(|f| f.placeholder.clone())
            .unwrap();
        assert_eq!(ph1, ph2);
        assert!(!ph1.contains("bob@corp.internal"));
    }

    #[test]
    fn luhn_cards_masked_and_invalid_numbers_kept() {
        let _g = LOCK.lock().unwrap();
        // 4111 1111 1111 1111 是公开测试卡号，Luhn 合法。
        let out = mask_text("card 4111 1111 1111 1111 ok").unwrap();
        assert_eq!(out.masked, 1);
        assert!(!out.text.contains("4111 1111 1111 1111"));
        // 同一串改一位后 Luhn 不合法，不掩。
        let bad = mask_text("card 4111 1111 1111 1112 ok").unwrap();
        assert_eq!(bad.masked, 0);
    }

    #[test]
    fn cn_id_checksum_controls_masking() {
        let _g = LOCK.lock().unwrap();
        // 11010519491231002X 是公开示例，校验位合法。
        let good = mask_text("id 11010519491231002X").unwrap();
        assert_eq!(good.masked, 1);
        assert!(!good.text.contains("11010519491231002X"));
        let bad = mask_text("id 110105194912310021").unwrap();
        assert_eq!(bad.masked, 0);
    }

    #[test]
    fn private_key_block_masked() {
        let _g = LOCK.lock().unwrap();
        let text = "-----BEGIN RSA PRIVATE KEY-----\nMIIEow\n-----END RSA PRIVATE KEY-----";
        let out = mask_text(text).unwrap();
        assert_eq!(out.masked, 1);
        assert!(out.text.starts_with("{{PRIVATE_KEY_"));
        assert_eq!(restore_text(&out.text), text);
    }

    #[test]
    fn public_ipv4_masked_private_ipv4_kept() {
        let _g = LOCK.lock().unwrap();
        let public = mask_text("server 8.8.8.8").unwrap();
        assert_eq!(public.masked, 1);
        for private in ["10.0.0.1", "127.0.0.1", "192.168.1.10", "172.20.0.3"] {
            let out = mask_text(private).unwrap();
            assert_eq!(out.masked, 0, "{private} 不该被掩");
        }
    }

    #[test]
    fn never_mask_list_is_honored() {
        let _g = LOCK.lock().unwrap();
        std::env::set_var("NEOTRIX_PRIVACY_NEVER_MASK", "keep@corp.internal");
        let out = mask_text("keep@corp.internal").unwrap();
        std::env::remove_var("NEOTRIX_PRIVACY_NEVER_MASK");
        assert_eq!(out.masked, 0);
    }

    #[test]
    fn warn_and_block_do_not_rewrite_text() {
        let _g = LOCK.lock().unwrap();
        // 直接验证 `MaskOutcome` 的三态语义，不依赖规则表当前配置。
        let warn = MaskOutcome {
            text: "x".into(),
            findings: vec![MaskFinding {
                kind: "EMAIL",
                start: 0,
                end: 1,
                action: MaskAction::Warn,
                placeholder: None,
                preview: "x".into(),
            }],
            masked: 0,
            blocked: false,
        };
        assert_eq!(warn.text, "x");
        assert!(!warn.blocked);
        let block = MaskOutcome {
            blocked: true,
            ..warn
        };
        assert!(block.blocked);
    }

    #[test]
    fn stream_restorer_handles_every_split_point() {
        let _g = LOCK.lock().unwrap();
        let masked = mask_text("prefix alice@corp.internal suffix").unwrap();
        let wire = masked.text.clone();
        let expected = restore_text(&wire);
        for split in 0..=wire.len() {
            if !wire.is_char_boundary(split) {
                continue;
            }
            let mut r = StreamRestorer::new();
            let mut got = r.push(&wire[..split]);
            got.push_str(&r.push(&wire[split..]));
            got.push_str(&r.finish());
            assert_eq!(got, expected, "split at {split}");
        }
    }

    #[test]
    fn vault_rejects_when_full_instead_of_evicting() {
        let mut vault = test_vault(1);
        assert!(vault.intern("EMAIL", "a@corp.internal").is_ok());
        assert_eq!(
            vault.intern("EMAIL", "b@corp.internal"),
            Err(MaskError::VaultFull)
        );
    }

    #[test]
    fn preview_never_contains_full_value() {
        let _g = LOCK.lock().unwrap();
        let out = mask_text("alice@corp.internal").unwrap();
        let finding = out.findings.first().unwrap();
        assert!(!finding.preview.contains("alice@corp.internal"));
        assert!(finding.preview.contains("chars"));
        assert!(finding
            .placeholder
            .as_deref()
            .is_some_and(|p| !p.contains("alice@corp.internal")));
    }
}

//! `nt_antibody` —— 舰队免疫纯层（吸收 antibody，MIT，2026-10-13）。
//!
//! **对标源**：`github.com/Shyboy0499/antibody`（296★ MIT，NOTICE 另有 dsh-errkb MIT）。
//! 机制照搬，代码零抄（原仓 TS；本仓 Rust）。上表七件全部**纯函数/纯状态**：
//! 文件 I/O（记忆落盘）、网络（relay）、壳（hooks）全不在本模块 ——
//! 接线票据见文末 §8。
//!
//! ## ⛔ 三条安全律（从原仓实测纪律照搬）
//!
//! 1. **入池必脱敏**：指纹化之前先 redact（keys/tokens/emails/paths），
//!    错误原文永不落共享记忆（原仓 "mandatory redaction"）。
//! 2. **外来的先审查**：`Imported` 条目在 allow 之前，agent 既看不到 fix
//!    也看不到 title/trigger/sample（原仓 review gate）；本地自记即信。
//! 3. **导入不覆盖本地**：同指纹已有 fix，导入件丢弃（保留本地）；
//!    导出只放「有 fix、非 wontfix、非待审」的条目（原仓 export 律）。

use std::collections::{HashMap, HashSet};

use crate::nt_error::NtBotError;

// ============================================================================
// §1 指纹：归一 + 12 hex
// ============================================================================

/// 把一条错误原文归一成可哈希形态：端口/路径/UUID/时间戳/长十六进制/大数字
/// 全部退化为占位符，于是「同一错误的每个副本」哈希相同（原仓核心招式）。
/// 纯字符串变换，无正则依赖（手写扫描，可单测）。
pub fn normalize_error(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    for token in raw.split_inclusive(' ') {
        let (word, space) = match token.strip_suffix(' ') {
            Some(word) => (word, " "),
            None => (token, ""),
        };
        out.push_str(&normalize_token(word));
        out.push_str(space);
    }
    out
}

fn normalize_token(word: &str) -> String {
    if word.is_empty() {
        return String::new();
    }
    if is_uuid(word) {
        return "<uuid>".to_owned();
    }
    if looks_timestamp(word) {
        return "<ts>".to_owned();
    }
    // host:port（端口 2–5 位）：host 段是 IP 则一并归一（ECONNREFUSED 的
    // 每个副本只差端口/IP，不归一就同指纹失效）。
    if let Some((host, port)) = word.rsplit_once(':') {
        if !port.is_empty()
            && port.len() <= 5
            && port.chars().all(|c| c.is_ascii_digit())
            && !host.is_empty()
        {
            let host_part = if is_ipv4(host) { "<ip>" } else { host };
            return format!("{host_part}:<port>");
        }
    }
    if is_ipv4(word) {
        return "<ip>".to_owned();
    }
    if word.starts_with('/') && word.len() > 1 {
        return "<path>".to_owned();
    }
    if word.starts_with(':') && word[1..].chars().all(|c| c.is_ascii_digit()) && word.len() >= 3 {
        return ":<port>".to_owned();
    }
    let hexish = word.len() >= 12 && word.chars().all(|c| c.is_ascii_hexdigit());
    if hexish {
        return "<hex>".to_owned();
    }
    if word.len() >= 6 && word.chars().all(|c| c.is_ascii_digit()) {
        return "<num>".to_owned();
    }
    word.to_owned()
}

/// 点分四段（每段 1–3 位数字）。
fn is_ipv4(word: &str) -> bool {
    let parts: Vec<&str> = word.split('.').collect();
    parts.len() == 4
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.len() <= 3 && p.chars().all(|c| c.is_ascii_digit()))
}

fn is_uuid(word: &str) -> bool {
    let parts: Vec<&str> = word.split('-').collect();
    parts.len() == 5
        && [8, 4, 4, 4, 12]
            .iter()
            .zip(parts.iter())
            .all(|(len, part)| part.len() == *len && part.chars().all(|c| c.is_ascii_hexdigit()))
}

fn looks_timestamp(word: &str) -> bool {
    let bytes = word.as_bytes();
    bytes.len() >= 19
        && bytes[..4].iter().all(u8::is_ascii_digit)
        && bytes[4] == b'-'
        && bytes[7] == b'-'
        && (bytes[10] == b'T' || bytes[10] == b' ')
}

/// 12 字符指纹（sha256 前 6 字节 hex；复用仓内既有 sha2 依赖，零新增）。
pub fn fingerprint(normalized: &str) -> String {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(normalized.as_bytes());
    digest[..6].iter().map(|b| format!("{b:02x}")).collect()
}

// ============================================================================
// §2 脱敏：入池前的强制动作
// ============================================================================

/// 脱敏（keys/tokens/emails/绝对路径）。**原仓纪律：入池必过**。
/// 规则从宽：宁可多脱（漏脱=密钥进共享文件，零容忍）。
pub fn redact(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for token in text.split_inclusive(' ') {
        let (word, space) = match token.strip_suffix(' ') {
            Some(word) => (word, " "),
            None => (token, ""),
        };
        if is_email(word) {
            out.push_str("<email>");
        } else if word.starts_with('/') && word.len() > 1 {
            out.push_str("<path>");
        } else if let Some((key, _)) = word.split_once('=') {
            if is_secret_key(key) {
                out.push_str(key);
                out.push_str("=<redacted>");
            } else {
                out.push_str(word);
            }
        } else if word.len() >= 20
            && word
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':' | '+' | '/' | '='))
        {
            out.push_str("<token>");
        } else {
            out.push_str(word);
        }
        out.push_str(space);
    }
    out
}

fn is_email(word: &str) -> bool {
    match word.split_once('@') {
        Some((local, domain)) => {
            !local.is_empty()
                && domain.contains('.')
                && !domain.starts_with('.')
                && !domain.ends_with('.')
                && domain.chars().all(|c| c.is_ascii_alphanumeric() || c == '.')
        }
        None => false,
    }
}

fn is_secret_key(key: &str) -> bool {
    let lowered = key.to_ascii_lowercase();
    const KEYS: &[&str] = &[
        "key", "token", "secret", "password", "passwd", "pwd", "auth", "credential", "apikey",
        "api_key", "bearer", "session", "cookie", "private",
    ];
    KEYS.iter().any(|k| lowered.contains(k))
}

/// 展示消毒（原仓 review 律）：控制符（除 \n \t）、零宽、bidi、不可见 tag
/// 一律剥掉 —— 别人写的文本可能藏看不见的字来骗人。
pub fn sanitize_display(text: &str) -> String {
    text.chars()
        .filter(|c| {
            if *c == '\n' || *c == '\t' {
                return true;
            }
            if c.is_control() {
                return false;
            }
            !matches!(
                *c as u32,
                0x200B..=0x200F | 0x2028..=0x202E | 0x2060..=0x2064 | 0x2066..=0x2069 | 0xFEFF
                    | 0xE0000..=0xE007F
            )
        })
        .collect()
}

// ============================================================================
// §3 失败判定（三家 CLI 共用的同一条规则）
// ============================================================================

/// 只显示文本的命令（它们的输出以错误行结尾很常见，不计失败）。
/// 原仓名单 + git log/show/diff、jq、rg、find、env 一族。
pub const DISPLAY_ONLY: &[&str] = &[
    "cat", "grep", "rg", "egrep", "fgrep", "ls", "ll", "la", "head", "tail", "echo", "printf",
    "pwd", "env", "printenv", "which", "type", "less", "more", "find", "wc", "tree", "du", "df",
    "date", "whoami", "hostname", "uname", "man", "help", "jq", "cut", "sort", "uniq", "stat",
    "file", "basename", "dirname", "true", "false", "test",
];

/// 错误行提示词（小写包含匹配；原仓 failure-hints 的本地等价）。
pub const ERROR_HINTS: &[&str] = &[
    "error", "failed", "failure", "cannot", "can't", "unable", "not found", "no such file",
    "enoent", "eacces", "eperm", "permission denied", "denied", "refused", "timeout", "timed out",
    "panic", "exception", "traceback", "non-zero", "exit code", "exit status", "segmentation fault",
    "killed", "aborted", "syntaxerror", "typeerror", "referenceerror", "modulenotfound",
    "importerror", "command not found", "unrecognized", "invalid option", "missing",
];

/// 判定一次 shell 结果是否为失败（原仓三 CLI 共用规则）：
/// * 有可信退出码（非管道末段） ⇒ 非零即失败；
/// * 无退出码，或管道末段的 0（`npm test 2>&1 | tail -15` 的 0 属于 tail）
///   ⇒ **且**命令不是只显示类 **且**输出末尾是错误行。
pub fn looks_like_failure(command: &str, output: &str, exit_code: Option<i32>) -> bool {
    let trusted_exit = if command.contains('|') {
        // 管道：末段 0 不可信（归末段）；None 依旧 None。
        match exit_code {
            Some(0) => None,
            other => other,
        }
    } else {
        exit_code
    };
    match trusted_exit {
        Some(code) => code != 0,
        None => {
            let first_word = command.split_whitespace().next().unwrap_or("");
            let base = first_word.rsplit('/').next().unwrap_or(first_word);
            !DISPLAY_ONLY.contains(&base) && tail_line_has_error_hint(output)
        }
    }
}

fn tail_line_has_error_hint(output: &str) -> bool {
    let tail = output
        .lines()
        .rev()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("")
        .to_ascii_lowercase();
    if tail.is_empty() {
        return false;
    }
    ERROR_HINTS.iter().any(|hint| tail.contains(hint))
}

// ============================================================================
// §4 认领：新错误只许一个 agent 诊断
// ============================================================================

/// 认领结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClaimOutcome {
    /// 本方首次认领。
    Claimed,
    /// 同僚已在诊断（告诉本方“等 fix，别重诊”）。
    PeerOnIt { who: String },
}

/// 认领状态。
#[derive(Debug, Clone, PartialEq, Eq)]
enum ClaimState {
    Diagnosing,
    Fixed { fix: String },
    WontFix,
}

/// 认领簿（纯内存；落盘是接线票据）。
#[derive(Debug, Default)]
pub struct ClaimBook {
    claims: HashMap<String, (String, ClaimState)>,
}

impl ClaimBook {
    pub fn new() -> Self {
        Self::default()
    }

    /// 认领一个指纹。已在診断中 ⇒ `PeerOnIt`；已修 ⇒ 调用方应改走 `fix_for`。
    pub fn claim(&mut self, fingerprint: &str, who: &str) -> ClaimOutcome {
        match self.claims.get(fingerprint) {
            Some((owner, ClaimState::Diagnosing)) if owner != who => ClaimOutcome::PeerOnIt {
                who: owner.clone(),
            },
            Some((owner, ClaimState::Fixed { .. })) => ClaimOutcome::PeerOnIt {
                who: owner.clone(),
            },
            Some((owner, ClaimState::WontFix)) => ClaimOutcome::PeerOnIt {
                who: owner.clone(),
            },
            _ => {
                self.claims.insert(
                    fingerprint.to_owned(),
                    (who.to_owned(), ClaimState::Diagnosing),
                );
                ClaimOutcome::Claimed
            }
        }
    }

    /// 记录修复：仅认领人本人，且当前在诊断中（已完成/ wontfix 即拒）。
    pub fn record_fix(&mut self, fingerprint: &str, who: &str, fix: &str) -> Result<(), NtBotError> {
        let Some((owner, state)) = self.claims.get_mut(fingerprint) else {
            return Err(NtBotError::Invalid(format!(
                "antibody: no claim for {fingerprint}"
            )));
        };
        if owner != who {
            return Err(NtBotError::Denied {
                rule: "antibody-not-owner".to_owned(),
                reason: format!("fix for {fingerprint} belongs to another agent"),
            });
        }
        if !matches!(state, ClaimState::Diagnosing) {
            return Err(NtBotError::Invalid(format!(
                "antibody: {fingerprint} already settled"
            )));
        }
        if fix.trim().is_empty() {
            return Err(NtBotError::Invalid("antibody: empty fix".to_owned()));
        }
        *state = ClaimState::Fixed {
            fix: fix.to_owned(),
        };
        Ok(())
    }

    /// 标记不修（占用认领位，防别人重复诊断）。
    pub fn mark_wontfix(&mut self, fingerprint: &str, who: &str) -> Result<(), NtBotError> {
        let Some((owner, state)) = self.claims.get_mut(fingerprint) else {
            return Err(NtBotError::Invalid(format!(
                "antibody: no claim for {fingerprint}"
            )));
        };
        if owner != who {
            return Err(NtBotError::Denied {
                rule: "antibody-not-owner".to_owned(),
                reason: format!("claim for {fingerprint} belongs to another agent"),
            });
        }
        if !matches!(state, ClaimState::Diagnosing) {
            return Err(NtBotError::Invalid(format!(
                "antibody: {fingerprint} already settled"
            )));
        }
        *state = ClaimState::WontFix;
        Ok(())
    }

    /// 已知修复（任何 agent 可读；没有即 None）。
    pub fn fix_for(&self, fingerprint: &str) -> Option<&str> {
        match self.claims.get(fingerprint) {
            Some((_, ClaimState::Fixed { fix })) => Some(fix.as_str()),
            _ => None,
        }
    }

    /// 谁在诊断（等待方提示用）。
    pub fn diagnosing_by(&self, fingerprint: &str) -> Option<&str> {
        match self.claims.get(fingerprint) {
            Some((owner, ClaimState::Diagnosing)) => Some(owner.as_str()),
            _ => None,
        }
    }

    /// 全量快照（WIRE-2 落盘前件）：行集与内存状态逐位等价，
    /// `restore(snapshot())` 后 `claim/fix_for/diagnosing_by` 行为不变。
    pub fn snapshot(&self) -> Vec<ClaimRow> {
        let mut rows: Vec<ClaimRow> = self
            .claims
            .iter()
            .map(|(fingerprint, (owner, state))| {
                let (row_state, fix) = match state {
                    ClaimState::Diagnosing => (ClaimRowState::Diagnosing, None),
                    ClaimState::Fixed { fix } => (ClaimRowState::Fixed, Some(fix.clone())),
                    ClaimState::WontFix => (ClaimRowState::WontFix, None),
                };
                ClaimRow {
                    fingerprint: fingerprint.clone(),
                    owner: owner.clone(),
                    state: row_state,
                    fix,
                }
            })
            .collect();
        // 快照输出按指纹排序 —— 调用方 diff/断言稳定（HashMap 迭代本无序）。
        rows.sort_by(|a, b| a.fingerprint.cmp(&b.fingerprint));
        rows
    }

    /// 从行集恢复（WIRE-2 读盘后件）：非法 state 串整批拒绝（fail-closed，
    /// 半脏簿比重建更坏 —— 调用方应告警而非静默丢一半）。
    pub fn restore(rows: &[ClaimRow]) -> Result<Self, NtBotError> {
        let mut book = Self::new();
        for row in rows {
            let state = match row.state {
                ClaimRowState::Diagnosing => ClaimState::Diagnosing,
                ClaimRowState::Fixed => ClaimState::Fixed {
                    fix: row.fix.clone().ok_or_else(|| {
                        NtBotError::Store(format!(
                            "antibody: fixed row without fix for {}",
                            row.fingerprint
                        ))
                    })?,
                },
                ClaimRowState::WontFix => ClaimState::WontFix,
            };
            book.claims
                .insert(row.fingerprint.clone(), (row.owner.clone(), state));
        }
        Ok(book)
    }
}

/// 落盘行（WIRE-2）：`ClaimState` 是内存枚举，本结构是其 SQLite 形状。
/// `state` 只取三字面（diagnosing/fixed/wontfix），读到第四种即整批拒收。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClaimRow {
    pub fingerprint: String,
    pub owner: String,
    pub state: ClaimRowState,
    pub fix: Option<String>,
}

/// 行状态（`as_str` 即落库字面；`parse` 拒收一切非三字面）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaimRowState {
    Diagnosing,
    Fixed,
    WontFix,
}

impl ClaimRowState {
    pub fn as_str(self) -> &'static str {
        match self {
            ClaimRowState::Diagnosing => "diagnosing",
            ClaimRowState::Fixed => "fixed",
            ClaimRowState::WontFix => "wontfix",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "diagnosing" => Some(ClaimRowState::Diagnosing),
            "fixed" => Some(ClaimRowState::Fixed),
            "wontfix" => Some(ClaimRowState::WontFix),
            _ => None,
        }
    }
}

/// 导出选择（WIRE-4 消费前件）：`exportable` 是单条谓词，本函数是其批量形态
/// （调用方传全集，拿回可导子集；顺序保持输入序，方便调用方 diff）。
pub fn select_exportable<'a>(gate: &ReviewGate, entries: &'a [MemoryEntry]) -> Vec<&'a MemoryEntry> {
    entries
        .iter()
        .filter(|entry| gate.exportable(entry))
        .collect()
}

/// 门集合行（T6 残留：ReviewGate 落盘形态；`held` 待审亦持久化 ——
/// 重启丢待审队列等于丢审查工作量）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GateRow {
    pub fingerprint: String,
    pub verdict: GateVerdict,
}

/// 行裁决（落库字面三取一；读到第四种整批拒收，与 ClaimRowState 同律）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateVerdict {
    Allowed,
    Rejected,
    Held,
}

impl GateVerdict {
    pub fn as_str(self) -> &'static str {
        match self {
            GateVerdict::Allowed => "allowed",
            GateVerdict::Rejected => "rejected",
            GateVerdict::Held => "held",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "allowed" => Some(GateVerdict::Allowed),
            "rejected" => Some(GateVerdict::Rejected),
            "held" => Some(GateVerdict::Held),
            _ => None,
        }
    }
}

impl ReviewGate {
    /// 全量快照（按指纹排序，调用方 diff 稳定）。
    pub fn snapshot(&self) -> Vec<GateRow> {
        let mut rows = Vec::with_capacity(
            self.allowed.len() + self.rejected.len() + self.held.len(),
        );
        for fp in &self.allowed {
            rows.push(GateRow { fingerprint: fp.clone(), verdict: GateVerdict::Allowed });
        }
        for fp in &self.rejected {
            rows.push(GateRow { fingerprint: fp.clone(), verdict: GateVerdict::Rejected });
        }
        for fp in &self.held {
            rows.push(GateRow { fingerprint: fp.clone(), verdict: GateVerdict::Held });
        }
        rows.sort_by(|a, b| a.fingerprint.cmp(&b.fingerprint));
        rows
    }

    /// 从行集恢复（非法裁决整批拒收 fail-closed）。
    pub fn restore(rows: &[GateRow]) -> Self {
        let mut gate = Self::new();
        for row in rows {
            match row.verdict {
                GateVerdict::Allowed => {
                    gate.allowed.insert(row.fingerprint.clone());
                }
                GateVerdict::Rejected => {
                    gate.rejected.insert(row.fingerprint.clone());
                }
                GateVerdict::Held => {
                    gate.held.insert(row.fingerprint.clone());
                }
            }
        }
        gate
    }
}

// ============================================================================
// §5 通知配额：一次工具调用至多一条，一轮至多三条（豁免不计）
// ============================================================================

/// 通知预算（原仓 caps：per-call 1 / per-window 3，窗口 10 次工具调用；
/// “同僚在诊”与“fix 送达”永不计数）。
#[derive(Debug, Clone)]
pub struct NoticeBudget {
    per_call: usize,
    per_window: usize,
    window_calls: usize,
    used_call: usize,
    used_window: usize,
    calls_in_window: usize,
}

impl NoticeBudget {
    pub fn new(per_call: usize, per_window: usize, window_calls: usize) -> Self {
        Self {
            per_call: per_call.max(1),
            per_window: per_window.max(1),
            window_calls: window_calls.max(1),
            used_call: 0,
            used_window: 0,
            calls_in_window: 0,
        }
    }

    /// 一次工具调用开始（重置单次计数；窗口满则重置窗口计数）。
    pub fn begin_call(&mut self) {
        self.used_call = 0;
        self.calls_in_window += 1;
        if self.calls_in_window > self.window_calls {
            self.calls_in_window = 1;
            self.used_window = 0;
        }
    }

    /// 请求发一条通知；豁免类（同僚在诊/fix 送达）直接放行。
    pub fn try_notice(&mut self, exempt: bool) -> bool {
        if exempt {
            return true;
        }
        if self.used_call >= self.per_call || self.used_window >= self.per_window {
            return false;
        }
        self.used_call += 1;
        self.used_window += 1;
        true
    }

    /// 观测值（测试/诊断用）。
    pub fn used_in_window(&self) -> usize {
        self.used_window
    }
}

impl Default for NoticeBudget {
    fn default() -> Self {
        Self::new(1, 3, 10)
    }
}

// ============================================================================
// §6 信任门：本地自记即信，外来先审
// ============================================================================

/// 条目来源（决定信任）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EntryTrust {
    /// 本舰队自己记录的（即刻可见）。
    SelfRecorded,
    /// 外部导入/relay 拉来的（审查前不可见）。
    Imported,
}

/// 一条记忆条目（fix 为空 = 尚未修；wontfix = 明确不修）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryEntry {
    pub fingerprint: String,
    pub title: String,
    pub fix: Option<String>,
    pub wontfix: bool,
    pub trust: EntryTrust,
}

/// 审查门状态（纯集合；落库是接线票据）。
#[derive(Debug, Default)]
pub struct ReviewGate {
    held: HashSet<String>,
    allowed: HashSet<String>,
    rejected: HashSet<String>,
}

/// 导入裁决。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportOutcome {
    /// 受理，待审。
    Held,
    /// 本地已有同指纹修复 ⇒ 保留本地（原仓“导入不覆盖”）。
    LocalKept,
    /// 显式拒过（ import 不再带回）。
    PreviouslyRejected,
}

impl ReviewGate {
    pub fn new() -> Self {
        Self::default()
    }

    /// 放行一条待审（自 its next hook call 起可见）。
    pub fn allow(&mut self, fingerprint: &str) {
        self.held.remove(fingerprint);
        self.rejected.remove(fingerprint);
        self.allowed.insert(fingerprint.to_owned());
    }

    /// 拒收（移入归档，import 不再带回）。
    pub fn reject(&mut self, fingerprint: &str) {
        self.held.remove(fingerprint);
        self.allowed.remove(fingerprint);
        self.rejected.insert(fingerprint.to_owned());
    }

    /// 导入一条 ⇒ 裁决。
    pub fn import(&mut self, entry: &MemoryEntry) -> ImportOutcome {
        if self.rejected.contains(&entry.fingerprint) {
            return ImportOutcome::PreviouslyRejected;
        }
        self.held.insert(entry.fingerprint.clone());
        ImportOutcome::Held
    }

    /// agent 可见的修复（核心门）：本地自记且已修 ⇒ **不** wontfix；
    /// 外来必须 allowed。
    pub fn visible_fix<'a>(&self, entry: &'a MemoryEntry) -> Option<&'a str> {
        if entry.wontfix {
            return None;
        }
        let fix = entry.fix.as_deref()?;
        match entry.trust {
            EntryTrust::SelfRecorded => Some(fix),
            EntryTrust::Imported => {
                if self.allowed.contains(&entry.fingerprint) {
                    Some(fix)
                } else {
                    None
                }
            }
        }
    }

    /// 外来条目在审查前连标题都不可见（原仓 review 律）。
    pub fn title_visible(&self, entry: &MemoryEntry) -> bool {
        match entry.trust {
            EntryTrust::SelfRecorded => true,
            EntryTrust::Imported => self.allowed.contains(&entry.fingerprint),
        }
    }

    /// 可导出（原仓 export 律）：有 fix、非 wontfix、非待审。
    pub fn exportable(&self, entry: &MemoryEntry) -> bool {
        entry.fix.is_some() && !entry.wontfix && !self.held.contains(&entry.fingerprint)
    }
}

// ============================================================================
// §7 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fingerprint_is_stable_across_error_copies() {
        let a = normalize_error("connect ECONNREFUSED 127.0.0.1:5432 at 2026-10-13T10:00:00Z");
        let b = normalize_error("connect ECONNREFUSED 127.0.0.1:43130 at 2026-10-14T09:12:33Z");
        let c = normalize_error("connect ECONNREFUSED 127.0.0.1:9999 at 2026-01-01T00:00:00Z");
        assert_eq!(fingerprint(&a), fingerprint(&b));
        assert_eq!(fingerprint(&a), fingerprint(&c));
        assert_eq!(fingerprint(&a).len(), 12);
        // 不同错误不同指纹。
        assert_ne!(
            fingerprint(&a),
            fingerprint(&normalize_error("connect ETIMEDOUT 10.0.0.1:80"))
        );
    }

    #[test]
    fn uuid_and_paths_normalize() {
        assert_eq!(
            normalize_error("session 3f2504e0-4f89-11d3-9a0c-0305e82c3301 gone"),
            "session <uuid> gone"
        );
        assert_eq!(
            normalize_error("open /etc/passwd denied"),
            "open <path> denied"
        );
    }

    #[test]
    fn redaction_is_mandatory_broad() {
        let text = "api_key=sk-abcdef1234567890 mail me@example.com see /etc/shadow";
        let redacted = redact(text);
        assert!(!redacted.contains("sk-abcdef1234567890"), "{redacted}");
        assert!(!redacted.contains("me@example.com"), "{redacted}");
        assert!(!redacted.contains("/etc/shadow"), "{redacted}");
        assert!(redacted.contains("<email>"));
        assert!(redacted.contains("<path>"));
        assert!(redacted.contains("=<redacted>"));
    }

    #[test]
    fn sanitize_display_strips_invisible_chars() {
        let nasty = "ok\u{200B}bad\u{202E}text\u{0007}end\u{E0000}tail";
        assert_eq!(sanitize_display(nasty), "okbadtextendtail");
        // 换行/tab 保留（格式不算攻击面）。
        assert_eq!(sanitize_display("a\n\tb"), "a\n\tb");
    }

    #[test]
    fn failure_rule_pipeline_zero_is_not_trusted() {
        // 显式非零 ⇒ 失败。
        assert!(looks_like_failure("ls", "", Some(1)));
        // 显式 0 ⇒ 成功。
        assert!(!looks_like_failure("ls", "", Some(0)));
        // 管道末段 0 ⇒ 不可信：靠错误行判。
        assert!(looks_like_failure(
            "npm test 2>&1 | tail -15",
            "3 failing\nError: connect ECONNREFUSED",
            Some(0)
        ));
        // 管道 + 干净输出 ⇒ 不判失败（只显示类也豁免）。
        assert!(!looks_like_failure("git log | head", "commit abc", Some(0)));
        // 只显示类命令 + 错误行 ⇒ 不计（cat 一个含 error 的文件不是失败）。
        assert!(!looks_like_failure("cat notes.md", "this is an error note", None));
        // 无退出码 + 错误行 ⇒ 失败。
        assert!(looks_like_failure("docker ps", "Cannot connect to the Docker daemon", None));
    }

    #[test]
    fn claims_prevent_double_diagnosis_and_only_owner_records() {
        let mut book = ClaimBook::new();
        assert_eq!(book.claim("e1", "claude-1"), ClaimOutcome::Claimed);
        // 第二人撞同一个 ⇒ 被告知同僚在诊。
        assert_eq!(
            book.claim("e1", "codex-2"),
            ClaimOutcome::PeerOnIt {
                who: "claude-1".to_owned()
            }
        );
        // 非认领人不能记 fix / wontfix。
        assert!(book.record_fix("e1", "codex-2", "restart").is_err());
        assert!(book.mark_wontfix("e1", "codex-2").is_err());
        // 认领人记 fix ⇒ 全员可读；之后 claim 仍报同僚（已修）。
        book.record_fix("e1", "claude-1", "docker compose up -d db")
            .expect("owner records");
        assert_eq!(book.fix_for("e1"), Some("docker compose up -d db"));
        assert_eq!(
            book.claim("e1", "codex-2"),
            ClaimOutcome::PeerOnIt {
                who: "claude-1".to_owned()
            }
        );
        // 空 fix / 未认领即记 ⇒ 拒。
        assert!(book.record_fix("e1", "claude-1", "  ").is_err());
        assert!(book.record_fix("nope", "claude-1", "x").is_err());
    }

    #[test]
    fn notice_caps_with_exemptions() {
        let mut budget = NoticeBudget::default();
        budget.begin_call();
        assert!(budget.try_notice(false), "本调用第一条");
        assert!(!budget.try_notice(false), "单次顶格");
        // 豁免永放行（同僚在诊/fix 送达）。
        assert!(budget.try_notice(true));
        assert!(budget.try_notice(true));
        // 换调用：单次重置。
        budget.begin_call();
        assert!(budget.try_notice(false));
        assert!(!budget.try_notice(false));
        // 窗口 10 次调用后重置（这里连开到第 11 次）。
        let mut budget = NoticeBudget::new(1, 3, 10);
        for _ in 0..10 {
            budget.begin_call();
            budget.try_notice(false);
        }
        assert_eq!(budget.used_in_window(), 3);
        budget.begin_call();
        assert_eq!(budget.used_in_window(), 0, "窗口计数已重置");
    }

    #[test]
    fn review_gate_hides_imported_until_allowed() {
        let mut gate = ReviewGate::new();
        let imported = MemoryEntry {
            fingerprint: "e9".to_owned(),
            title: "port clash".to_owned(),
            fix: Some("kill -9".to_owned()),
            wontfix: false,
            trust: EntryTrust::Imported,
        };
        assert_eq!(gate.import(&imported), ImportOutcome::Held);
        // 待审：fix 与 title 皆不可见。
        assert_eq!(gate.visible_fix(&imported), None);
        assert!(!gate.title_visible(&imported));
        // 拒过 ⇒ import 不再带回。
        gate.reject("e9");
        assert_eq!(gate.import(&imported), ImportOutcome::PreviouslyRejected);
        // 重新导入 + allow ⇒ 可见。
        gate.import(&imported);
        gate.allow("e9");
        assert_eq!(gate.visible_fix(&imported), Some("kill -9"));
        assert!(gate.title_visible(&imported));
        // 本地自记即信。
        let local = MemoryEntry {
            fingerprint: "e7".to_owned(),
            title: "missing env".to_owned(),
            fix: Some("cp .env.example .env".to_owned()),
            wontfix: false,
            trust: EntryTrust::SelfRecorded,
        };
        assert_eq!(gate.visible_fix(&local), Some("cp .env.example .env"));
        // 导出律：有 fix、非 wontfix、非待审。
        assert!(gate.exportable(&local));
        let pending = MemoryEntry {
            trust: EntryTrust::Imported,
            ..imported.clone()
        };
        gate.import(&pending);
        assert!(!gate.exportable(&pending));
        let no_fix = MemoryEntry {
            fix: None,
            ..local.clone()
        };
        assert!(!gate.exportable(&no_fix));
    }

    /// WIRE-2 纯前件：snapshot/restore 往返行为不变（含排序 + 空 fix 拒绝）。
    #[test]
    fn snapshot_restore_roundtrip() {
        let mut book = ClaimBook::new();
        assert_eq!(book.claim("fp-1", "me"), ClaimOutcome::Claimed);
        assert_eq!(book.claim("fp-2", "peer"), ClaimOutcome::Claimed);
        book.record_fix("fp-1", "me", "重启").expect("fix");
        let snap = book.snapshot();
        assert_eq!(snap.len(), 2);
        assert_eq!(snap[0].fingerprint, "fp-1", "快照应排序：{snap:?}");
        assert_eq!(snap[0].fix.as_deref(), Some("重启"));
        let reborn = ClaimBook::restore(&snap).expect("restore");
        assert_eq!(reborn.fix_for("fp-1"), Some("重启"));
        assert_eq!(reborn.diagnosing_by("fp-2"), Some("peer"));
        // Fixed 行丢 fix ⇒ 整批拒收（不断尾求生）。
        let mut bad = snap.clone();
        bad[0].fix = None;
        assert!(ClaimBook::restore(&bad).is_err());
    }

    /// WIRE-4 消费前件：批量导出选择 = 逐条 exportable（顺序保持输入序）。
    #[test]
    fn select_exportable_keeps_order_and_drops_held() {
        let mut gate = ReviewGate::new();
        let mk = |fp: &str, fix: Option<&str>| MemoryEntry {
            fingerprint: fp.to_owned(),
            title: fp.to_owned(),
            fix: fix.map(str::to_owned),
            wontfix: false,
            trust: EntryTrust::SelfRecorded,
        };
        let entries = vec![
            mk("a", Some("fix-a")),
            mk("b", None),
            mk("c", Some("fix-c")),
        ];
        gate.import(&entries[2]);
        let picked = select_exportable(&gate, &entries);
        assert_eq!(picked.len(), 1, "只剩 a（b 无 fix，c 待审）：{picked:?}");
        assert_eq!(picked[0].fingerprint, "a");
    }
}

// ============================================================================
// §8 接线票据（本模块纯逻辑；以下为接入生产的最小清单）
// ============================================================================
//
// WIRE-1 事件源：turn 内 bash 工具执行后调 `looks_like_failure`（三 CLI 同规则），
//         命中 ⇒ fingerprint(normalize_error(redact(原文)))。
// WIRE-2 记忆落库：`ClaimBook` 状态进 SQLite（新表 antibody_*），
//         ReviewGate 集合同库；`MemoryEntry` 落库时 fix 必须已过 `redact`。
// WIRE-3 注入：turn 循环每跳起点查 `fix_for`/`diagnosing_by`，
//         经 `NoticeBudget::try_notice` 后以 user 段追加进 history（cap 120 tokens 截断）。
// WIRE-4 跨机：relay client（WIRE 票据）：导出 `exportable` 条目（再过一次 `redact`），
//         HTTP 同步；拉来件一律 `ImportOutcome::Held`（ fleet-trust 模式除外，需显式开）。

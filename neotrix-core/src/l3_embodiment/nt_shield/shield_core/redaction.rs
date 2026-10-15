//! 隐私脱敏模块 (Redaction) — 复活自 archive_star OutputScreener (R-P42 强化现有节点)
//!
//! 功能:
//!   1. `redact()` — 扫描文本并替换 secrets/PII 为占位符 (可还原污染? 否，单向)。
//!      (注: 非对称地，脱敏不可逆向 — 与 `key_encryption` 的可逆加密互补。)
//!   2. `analyze()` — 风险分级 Safe / Suspicious / Dangerous。
//!   3. `is_safe()` — 快速布尔判定。
//!   4. 秘密规则覆盖 AWS/GitHub/Stripe/OpenAI/私钥/Slack/GitLab/通用 key/password/secret。
//!   5. PII 规则覆盖 email/phone/IPv4/IPv6/私钥块。
//!
//! 挂载点: EventBus 持久化 (`nt_core_event_bus::emit`) — 落盘前净化。
//! CLI: `/redact <text>`。

use regex::Regex;
use serde::Serialize;

/// 风险等级 — 用于隐私脱敏分析
/// 
/// For the unified RiskLevel, see `neotrix_types::RiskLevel`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum RedactionRiskLevel {
    Safe,
    Suspicious,
    Dangerous,
}

/// 脱敏器 (编译期构建正则集)
pub struct Redactor {
    secret_regexes: Vec<(&'static str, Regex)>,
    secret_strs: Vec<&'static str>,
    pii_regexes: Vec<(&'static str, Regex)>,
}

impl Default for Redactor {
    fn default() -> Self {
        Self {
            secret_regexes: vec![
                ("openai", Regex::new(r"sk-[a-zA-Z0-9_-]{20,}").expect("literal regex")),
                ("anthropic", Regex::new(r"sk-ant-[a-zA-Z0-9_-]{20,}").expect("literal regex")),
                ("telegram-bot", Regex::new(r"\d{6,}:[A-Za-z0-9_-]{30,}").expect("literal regex")),
                ("stripe", Regex::new(r"sk-[a-fA-F0-9]{32,}").expect("literal regex")),
                ("github-pat", Regex::new(r"ghp_[a-zA-Z0-9]{36}").expect("literal regex")),
                ("github-pat-fine", Regex::new(r"github_pat_[a-zA-Z0-9]{36}").expect("literal regex")),
                ("github-oauth", Regex::new(r"gho_[a-zA-Z0-9]{36}").expect("literal regex")),
                ("github-app", Regex::new(r"ghu_[a-zA-Z0-9]{36}").expect("literal regex")),
                ("github-user", Regex::new(r"ghs_[a-zA-Z0-9]{36}").expect("literal regex")),
                ("github-refresh", Regex::new(r"ghr_[a-zA-Z0-9]{36}").expect("literal regex")),
                ("aws-key", Regex::new(r"AKIA[0-9A-Z]{16}").expect("literal regex")),
                ("aws-secret", Regex::new(r#"(?i)aws_secret_access_key\s*[:=]\s*['"]?[a-zA-Z0-9/+]{40}"#).expect("literal regex")),
                ("private-key", Regex::new(r"-----BEGIN (RSA |EC )?PRIVATE KEY-----[\s\S]*?-----END [A-Z ]*PRIVATE KEY-----").expect("literal regex")),
                ("slack", Regex::new(r"xox[abpors]-[a-zA-Z0-9]{10,}").expect("literal regex")),
                ("gitlab", Regex::new(r"glpat-[a-zA-Z0-9\-]{20,}").expect("literal regex")),
                ("jwt", Regex::new(r"[A-Za-z0-9_-]{20,}\.[A-Za-z0-9_-]{20,}\.[A-Za-z0-9_-]{20,}").expect("literal regex")),
                ("generic-key", Regex::new(r#"(?i)(?:api[_-]?key|secret)\s*[:=]\s*['"]?[a-zA-Z0-9_\-]{16,}"#).expect("literal regex")),
                ("password", Regex::new(r#"(?i)password\s*[:=]\s*['"]?[^'"\s]{8,}"#).expect("literal regex")),
            ],
            secret_strs: vec!["sk-", "api_key", "api-key", "apikey", "BEGIN PRIVATE KEY"],
            pii_regexes: vec![
                ("email", Regex::new(r"[a-zA-Z0-9._%+-]+@[a-zA-Z0-9.-]+\.[a-zA-Z]{2,}").expect("literal regex")),
                ("phone", Regex::new(r"\b\+?1?\d{10,15}\b").expect("literal regex")),
                ("ipv4", Regex::new(r"\b\d{1,3}\.\d{1,3}\.\d{1,3}\.\d{1,3}\b").expect("literal regex")),
                ("ipv6", Regex::new(r"[a-fA-F0-9]{1,4}:[a-fA-F0-9:]{2,}:").expect("literal regex")),
                ("home-path", Regex::new(r"/home/[a-zA-Z0-9_]+").expect("literal regex")),
            ],
        }
    }
}

impl Redactor {
    pub fn new() -> Self {
        Self::default()
    }

    /// 分析文本风险等级 + 命中的规则描述
    pub fn analyze(&self, text: &str) -> (RedactionRiskLevel, Vec<String>) {
        for &(desc, ref re) in &self.secret_regexes {
            if re.is_match(text) {
                return (RedactionRiskLevel::Dangerous, vec![desc.to_string()]);
            }
        }
        for &p in &self.secret_strs {
            if text.contains(p) {
                return (RedactionRiskLevel::Dangerous, vec![p.to_string()]);
            }
        }
        let mut matches = Vec::new();
        for &(desc, ref re) in &self.pii_regexes {
            if re.is_match(text) {
                matches.push(desc.to_string());
            }
        }
        if !matches.is_empty() {
            return (RedactionRiskLevel::Suspicious, matches);
        }
        (RedactionRiskLevel::Safe, matches)
    }

    /// 是否安全 (无可脱敏内容)
    pub fn is_safe(&self, text: &str) -> bool {
        matches!(self.analyze(text).0, RedactionRiskLevel::Safe)
    }

    /// 将文本中的 secrets 替换为占位符 [REDACTED] (PII 也替换，默认严格脱敏)
    pub fn redact(&self, text: &str) -> String {
        let mut result = text.to_string();
        for (_, re) in &self.secret_regexes {
            result = re.replace_all(&result, "[REDACTED]").to_string();
        }
        for &p in &self.secret_strs {
            result = result.replace(p, "[REDACTED]");
        }
        for (_, re) in &self.pii_regexes {
            result = re.replace_all(&result, "[REDACTED]").to_string();
        }
        result
    }

    /// 仅替换 secrets (保留 PII) — 用于需保留 email 等但屏蔽密钥的场景
    pub fn _redact_secrets_only(&self, text: &str) -> String {
        let mut result = text.to_string();
        for (_, re) in &self.secret_regexes {
            result = re.replace_all(&result, "[REDACTED]").to_string();
        }
        for &p in &self.secret_strs {
            result = result.replace(p, "[REDACTED]");
        }
        result
    }

    /// 查找文本中命中的所有 secret 规则及首次命中位置 (供 Collector 扫描 file:line 定位)
    /// 返回 (规则名, 命中字节偏移)。PII 不计入 (仅 secret)。
    pub fn find_secrets(&self, text: &str) -> Vec<(String, usize)> {
        let mut hits = Vec::new();
        for (desc, re) in &self.secret_regexes {
            if let Some(m) = re.find(text) {
                hits.push((desc.to_string(), m.start()));
            }
        }
        for &p in &self.secret_strs {
            if let Some(pos) = text.find(p) {
                hits.push((p.to_string(), pos));
            }
        }
        hits
    }

    /// 命中跨度 (rule, start, end) —— 供 SecretCollector 构造 hash/脱敏/context。
    /// 不改 find_secrets 签名 (冻结 API)。
    pub fn find_secret_spans(&self, text: &str) -> Vec<(String, usize, usize)> {
        let mut hits = Vec::new();
        for (desc, re) in &self.secret_regexes {
            if let Some(m) = re.find(text) {
                hits.push((desc.to_string(), m.start(), m.end()));
            }
        }
        for &p in &self.secret_strs {
            if let Some(pos) = text.find(p) {
                hits.push((p.to_string(), pos, pos + p.len()));
            }
        }
        hits
    }
}

/// 便捷函数: 全局脱敏 API
pub fn redact(text: &str) -> String {
    Redactor::new().redact(text)
}

/// 便捷函数: 仅 secrets
pub fn redact_secrets(text: &str) -> String {
    Redactor::new()._redact_secrets_only(text)
}

/// 便捷函数: 风险分析
pub fn analyze(text: &str) -> (RedactionRiskLevel, Vec<String>) {
    Redactor::new().analyze(text)
}

/// 便捷函数: 判定安全
pub fn is_safe(text: &str) -> bool {
    Redactor::new().is_safe(text)
}

/// 路径脱敏档（agentplay `path-modes` 熔炼，2026-10-15，取设计不抄码）。
/// 有损单向：仅用于可分享的 session-map 类导出，不用于排障日志。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NtPathMode {
    /// 去用户家目录前缀（`/home/<u>/`、`/Users/<n>/` → `~/`）。
    Relative,
    /// 只留目录：尾段文件名 → `{file}`（已是目录路径则原样）。
    DirsOnly,
    /// 逐段哈希（结构保留，内容不可逆；FNV-1a 手写，零依赖）。
    Hashed,
}

/// 路径脱敏。纯函数，无 unwrap / expect / panic。
pub fn nt_apply_path_mode(path: &str, mode: NtPathMode) -> String {
    match mode {
        NtPathMode::Relative => nt_strip_home(path),
        NtPathMode::DirsOnly => {
            if path.ends_with('/') || path.is_empty() {
                return path.to_string();
            }
            match path.rfind('/') {
                Some(i) => format!("{}/{{file}}", &path[..i]),
                None => "{file}".to_string(),
            }
        }
        NtPathMode::Hashed => {
            let hashed: Vec<String> = path
                .split('/')
                .map(|seg| {
                    if seg.is_empty() {
                        String::new()
                    } else {
                        format!("{:08x}", nt_fnv1a(seg) & 0xffff_ffff)
                    }
                })
                .collect();
            hashed.join("/")
        }
    }
}

/// 去家目录前缀（与 `home-path` 正则同意图，无正则）。
fn nt_strip_home(path: &str) -> String {
    for prefix in ["/home/", "/Users/"] {
        if let Some(rest) = path.strip_prefix(prefix) {
            // 跳过用户名段（首个 `/` 之前）。
            if let Some(i) = rest.find('/') {
                return format!("~{}", &rest[i..]);
            }
            return "~".to_string();
        }
    }
    path.to_string()
}

/// FNV-1a 64（路径哈希用，零依赖）。
fn nt_fnv1a(s: &str) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    h
}

/// Shell 动词保留（agentplay `verb-only` 契约熔炼，2026-10-15）。
/// 只留首 token（动词），剥全部参数。**有损** —— 仅用于可分享导出；
/// 排障日志（`redact_docker_args`，见 `nt_shield_sandbox/docker.rs:206`）
/// 仍用全量命令 + secret 遮蔽，此处不接入（语义不匹配，诚实不硬接）。
/// 纯函数，无 unwrap / expect / panic。
pub fn nt_shell_verb_only(cmd: &str) -> String {
    cmd.split_whitespace().next().unwrap_or("").to_string()
}

/// JSON 感知脱敏 — 递归替换所有字符串字段值中的 secrets/PII, 保留数值与结构。
/// 用于结构化落盘 (事件总线 JSONL): 纯文本级 `redact()` 会把 13 位时间戳等
/// 数字误判为 PII (phone regex \d{10,15}) 替换为 [REDACTED], 破坏 JSON 可解析性。
/// 解析失败时回退文本级脱敏。
pub fn redact_json_line(line: &str) -> String {
    let redactor = Redactor::new();
    match serde_json::from_str::<serde_json::Value>(line) {
        Ok(mut value) => {
            redact_value(&redactor, &mut value);
            serde_json::to_string(&value).unwrap_or_else(|_| line.to_string())
        }
        Err(_) => redactor.redact(line),
    }
}

fn redact_value(redactor: &Redactor, value: &mut serde_json::Value) {
    match value {
        serde_json::Value::String(s) => {
            *s = redactor.redact(s);
        }
        serde_json::Value::Array(arr) => {
            for item in arr.iter_mut() {
                redact_value(redactor, item);
            }
        }
        serde_json::Value::Object(obj) => {
            for item in obj.values_mut() {
                redact_value(redactor, item);
            }
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_redact_api_key() {
        let r = Redactor::new();
        let redacted = r.redact("OpenAI key sk-abcdef1234567890 was used");
        assert!(!redacted.contains("sk-abcdef"));
        assert!(redacted.contains("[REDACTED]"));
    }

    #[test]
    fn test_redact_aws_key() {
        let r = Redactor::new();
        let redacted = r.redact("AKIAIOSFODNN7EXAMPLE123456");
        assert!(!redacted.contains("AKIA"));
    }

    #[test]
    fn test_analyze_dangerous_on_secret() {
        let r = Redactor::new();
        let (level, matched) = r.analyze(&format!("token ghp_{}", "A".repeat(36)));
        assert_eq!(level, RedactionRiskLevel::Dangerous);
        assert!(!matched.is_empty());
    }

    #[test]
    fn test_analyze_suspicious_on_email() {
        let r = Redactor::new();
        let (level, matched) = r.analyze("contact me at user@example.com");
        assert_eq!(level, RedactionRiskLevel::Suspicious);
        assert!(matched.contains(&"email".to_string()));
    }

    #[test]
    fn test_safe_text() {
        let r = Redactor::new();
        assert!(r.is_safe("plain harmless sentence"));
        assert!(!r.is_safe("api_key: abcdef1234567890name"));
    }

    #[test]
    fn test_redact_secrets_only_keeps_email() {
        let r = Redactor::new();
        let out = r._redact_secrets_only("email user@example.com api_key=abcdef1234567890xxx");
        assert!(out.contains("user@example.com"));
        assert!(!out.contains("abcdef1234567890xxx"));
    }

    #[test]
    fn test_redact_private_key_block() {
        let r = Redactor::new();
        let pk = "-----BEGIN RSA PRIVATE KEY-----\nMIICXAIBAAKBgQC\n-----END RSA PRIVATE KEY-----";
        let out = r.redact(pk);
        assert!(!out.contains("PRIVATE KEY"));
    }

    /// agentplay 熔炼正例：三档路径脱敏。
    #[test]
    fn test_nt_path_mode_relative() {
        assert_eq!(
            nt_apply_path_mode("/home/alice/proj/a.rs", NtPathMode::Relative),
            "~/proj/a.rs"
        );
        assert_eq!(
            nt_apply_path_mode("/Users/bob/x", NtPathMode::Relative),
            "~/x"
        );
        assert_eq!(
            nt_apply_path_mode("/etc/hosts", NtPathMode::Relative),
            "/etc/hosts"
        );
    }

    #[test]
    fn test_nt_path_mode_dirs_only() {
        assert_eq!(
            nt_apply_path_mode("/a/b/c.rs", NtPathMode::DirsOnly),
            "/a/b/{file}"
        );
        assert_eq!(nt_apply_path_mode("/a/b/", NtPathMode::DirsOnly), "/a/b/");
        assert_eq!(nt_apply_path_mode("lonely", NtPathMode::DirsOnly), "{file}");
    }

    /// 哈希档：确定性 + 区分性 + 结构保留（变红证据：不同输入必不同输出）。
    #[test]
    fn test_nt_path_mode_hashed() {
        let a = nt_apply_path_mode("/a/b", NtPathMode::Hashed);
        let b = nt_apply_path_mode("/a/b", NtPathMode::Hashed);
        let c = nt_apply_path_mode("/a/c", NtPathMode::Hashed);
        assert_eq!(a, b);
        assert_ne!(a, c);
        assert!(a.starts_with('/'));
        assert_ne!(a, "/a/b");
    }

    /// verb-only：只留动词（反例：空串与纯空白不断言失败，只返回空串）。
    #[test]
    fn test_nt_shell_verb_only() {
        assert_eq!(nt_shell_verb_only("git commit -m 'msg'"), "git");
        assert_eq!(nt_shell_verb_only("  docker   run --rm"), "docker");
        assert_eq!(nt_shell_verb_only("ls"), "ls");
        assert_eq!(nt_shell_verb_only(""), "");
        assert_eq!(nt_shell_verb_only("   "), "");
    }
}

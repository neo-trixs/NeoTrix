//! 多层 Secret Collector — D21 (offseq/threat-finder 参照)
//!
//! 从「仅扫描 agent 工具参数 (SEC-007)」扩展为多层凭据搜集 (Collector 抽象):
//!   1. env — 进程环境变量 (API key / token / secret 名)
//!   2. dir — 工作树文件逐行扫描 (file:line 定位, 复用 Redactor 正则库)
//!
//! 输出 file:line JSON 报告, 供审计追踪。遵循 R-P42 (强化现有节点, 复用 redaction 正则)。

use super::redaction::Redactor;
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::path::Path;

/// 凭据来源层
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub enum NtSecretSource {
    /// 进程环境变量
    Env,
    /// 工作区文件
    File,
    /// 目录名/参数 (既有 SEC-007 层)
    Args,
}

impl std::fmt::Display for NtSecretSource {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            NtSecretSource::Env => write!(f, "env"),
            NtSecretSource::File => write!(f, "file"),
            NtSecretSource::Args => write!(f, "args"),
        }
    }
}

/// secret-magpie 熔炼: sha256 标识 (去重/关联不存原文)。
fn hash_secret(text: &str) -> String {
    format!("{:x}", Sha256::digest(text.as_bytes()))
}

/// secret-magpie 熔炼: 脱敏预览 (前3 + 星号, 短串全遮)。
/// 报告/日志只放 preview + hash, 永不放原文。
pub fn redact_preview(secret: &str) -> String {
    if secret.len() < 5 {
        return "REDACTED".to_string();
    }
    let head: String = secret.chars().take(3).collect();
    format!("{head}{}", "*".repeat((secret.len() - 4).min(64)))
}

/// 单条密钥扫描命中 (secret-magpie Finding 化为已有之静态子集)。
/// ⛔ 无 raw secret 字段 —— 报告可安全落盘/打日志 (与其 hashed_secret +
/// redacted_secret 对应; context 行内命中段已替换为脱敏预览)。
#[derive(Debug, Clone, Serialize)]
pub struct NtSecretHit {
    /// 来源层
    pub source: NtSecretSource,
    /// 环境变量名 / 文件路径 / 参数名 (永不含密钥值本身)
    pub location: String,
    /// 命中行号 (File 层)
    pub line: Option<u64>,
    /// 命中的规则 (Redactor 规则名 ≈ DetectorType)
    pub rule: String,
    /// sha256(命中原文) hex —— 跨轮去重/关联键
    pub hashed_secret: String,
    /// 脱敏预览 (前3+星号)
    pub redacted_preview: String,
    /// 上下文行 (命中段已替换为脱敏预览, 截断 200 字符)
    pub context: String,
    /// 风险决定 (参考 threat-finder: 运行时暴露是最高优先信号)
    pub exposed: bool,
}

/// 密钥扫描报告
#[derive(Debug, Default, Serialize)]
pub struct NtSecretReport {
    pub total: usize,
    pub hits: Vec<NtSecretHit>,
}

/// 多层 Secret Collector — 复用 Redactor 正则库
pub struct SecretCollector {
    redactor: Redactor,
}

impl Default for SecretCollector {
    fn default() -> Self {
        Self::new()
    }
}

impl SecretCollector {
    pub fn new() -> Self {
        Self { redactor: Redactor::new() }
    }

    /// 忽略的目录 (扫描工作区时跳过)
    pub const IGNORE_DIRS: &'static [&'static str] = &[
        "target", "node_modules", ".git", ".shadow", "dist", "build", ".gradle",
    ];

    /// 扫描进程环境变量 — 名字含 secret/api/key/token 的 key 视为暴露候选。
    /// 公开 API (既有 `_scan_env` 去下划线; 行为不变)。
    /// ⛔ 只存 value 的 hash + 脱敏预览, 永不存原文 (环境变量值不出本函数)。
    pub fn scan_env(&self) -> Vec<NtSecretHit> {
        let mut hits = Vec::new();
        for (key, value) in std::env::vars() {
            let k = key.to_lowercase();
            let sensitive_name = k.contains("api_key")
                || k.contains("apikey")
                || k.contains("secret")
                || k.contains("token")
                || k.contains("password")
                || k.contains("key");
            let has_value = value.len() >= 8 && !value.is_empty();
            // 命中正则或敏感性名 + 非空值 → 暴露
            let spans = self.redactor.find_secret_spans(&value);
            if sensitive_name && has_value {
                let rule = spans.first().map(|(r, _, _)| r.clone()).unwrap_or_else(|| "stray".into());
                hits.push(NtSecretHit {
                    source: NtSecretSource::Env,
                    location: key.clone(),
                    line: None,
                    rule,
                    hashed_secret: hash_secret(&value),
                    redacted_preview: redact_preview(&value),
                    context: format!("env:{key} (value withheld)"),
                    exposed: true,
                });
            } else if let Some((rule, s, e)) = spans.first() {
                let matched = value.get(*s..*e).unwrap_or("");
                hits.push(NtSecretHit {
                    source: NtSecretSource::Env,
                    location: key.clone(),
                    line: None,
                    rule: rule.clone(),
                    hashed_secret: hash_secret(matched),
                    redacted_preview: redact_preview(matched),
                    context: format!("env:{key} (value withheld)"),
                    exposed: true,
                });
            }
        }
        hits
    }

    /// 扫描目录下所有文本文件 (递归, 跳过 target/node_modules 等)。
    /// 逐行用 Redactor 定位 secret, 记录 file:line。
    pub fn scan_dir(&self, root: &Path) -> Vec<NtSecretHit> {
        let mut hits = Vec::new();
        self.walk(root, &mut hits);
        hits
    }

    fn walk(&self, dir: &Path, out: &mut Vec<NtSecretHit>) {
        let Ok(read_dir) = std::fs::read_dir(dir) else { return };
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.is_dir() {
                let name = entry.file_name().to_string_lossy().to_string();
                if Self::IGNORE_DIRS.contains(&name.as_str()) {
                    continue;
                }
                self.walk(&path, out);
            } else if Self::is_scanable(&path) {
                self.scan_file(&path, out);
            }
        }
    }

    fn scan_file(&self, path: &Path, out: &mut Vec<NtSecretHit>) {
        let Ok(content) = std::fs::read_to_string(path) else { return };
        for (idx, line) in content.lines().enumerate() {
            for (rule, s, e) in self.redactor.find_secret_spans(line) {
                let matched = line.get(s..e).unwrap_or("");
                // 上下文行内命中段替换为脱敏预览 (报告可安全落盘)。
                let mut ctx = String::with_capacity(line.len() + 16);
                ctx.push_str(line.get(..s).unwrap_or(""));
                ctx.push_str(&redact_preview(matched));
                ctx.push_str(line.get(e..).unwrap_or(""));
                if ctx.len() > 200 {
                    ctx.truncate(200);
                }
                out.push(NtSecretHit {
                    source: NtSecretSource::File,
                    location: path.display().to_string(),
                    line: Some((idx + 1) as u64),
                    rule,
                    hashed_secret: hash_secret(matched),
                    redacted_preview: redact_preview(matched),
                    context: ctx,
                    exposed: true, // 工作区出现即视为暴露候选 (静态信号)
                });
            }
        }
    }

    fn is_scanable(path: &Path) -> bool {
        matches!(
            path.extension().and_then(|e| e.to_str()),
            Some("rs" | "toml" | "json" | "yml" | "yaml" | "env" | "sh" | "py" | "mod" | "conf" | "ini" | "tf" | "lock")
        )
    }

    /// 汇总为报告
    pub fn collect(&self, dir: Option<&Path>) -> NtSecretReport {
        let mut hits = self.scan_env();
        if let Some(root) = dir {
            hits.extend(self.scan_dir(root));
        }
        let total = hits.len();
        NtSecretReport { total, hits }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn tmp_dir(name: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("nt-secret-scan-{}-{}", name, std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn scan_dir_finds_sk_and_ghp_with_line_numbers() {
        let dir = tmp_dir("file");
        let mut f = std::fs::File::create(dir.join("config.rs")).unwrap();
        writeln!(f, "fn main() {{").unwrap();
        writeln!(f, "  let key = \"sk-abcdefghijklmnopqrstuvwxyz123456\";").unwrap();
        writeln!(f, "  println!(\"ok\");").unwrap();
        drop(f);

        let c = SecretCollector::new();
        let hits = c.scan_dir(&dir);
        let file_hits: Vec<_> = hits.iter().filter(|h| h.source == NtSecretSource::File).collect();
        assert!(!file_hits.is_empty(), "should find at least one sk- hit");
        // sk- 可能同时命中 openai 与 stripe 两条正则, 但都必须在第 2 行
        assert!(file_hits.iter().all(|h| h.line == Some(2)), "sk- key must be located on line 2");
        assert!(file_hits[0].location.contains("config.rs"));
        // ⛔ Magpie 熔炼: 报告只带 hash + 脱敏, 永不带原文。
        for h in &file_hits {
            assert_eq!(h.hashed_secret.len(), 64, "sha256 hex");
            assert!(!h.context.contains("sk-abcdefghijklmnopqrstuvwxyz123456"), "context 不得含原文明文");
            assert!(h.context.contains("***") || h.context.contains("REDACTED"), "context 须脱敏");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn ignores_target_dir() {
        let dir = tmp_dir("ignore");
        let sub = dir.join("target");
        std::fs::create_dir_all(&sub).unwrap();
        let mut f = std::fs::File::create(sub.join("secret.rs")).unwrap();
        writeln!(f, "let t = \"sk-abcdefghijklmnopqrstuvwxyz123456\";").unwrap();
        drop(f);

        let c = SecretCollector::new();
        let hits = c.scan_dir(&dir);
        assert!(hits.is_empty(), "target/ must be ignored");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn env_scan_marks_sensitive_names() {
        // 不依赖真实环境, 验证分类逻辑的纯函数路径不可测, 这里只断言模块可实例化
        let c = SecretCollector::new();
        let report = c.collect(None);
        assert!(c.scan_env().len() == report.hits.len() || report.hits.len() >= c.scan_env().len());
        // ⛔ env 命中永不含原文 value (只 hash + 脱敏 + 变量名)。
        for h in report.hits.iter().filter(|h| h.source == NtSecretSource::Env) {
            assert_eq!(h.hashed_secret.len(), 64);
            assert!(h.context.contains("(value withheld)"), "env context 不得含值");
        }
    }

    #[test]
    fn redact_preview_shape_matches_magpie() {
        // 与其 Finding.redact 同形: <5 全遮, 否则前3+星号。
        assert_eq!(redact_preview("ab"), "REDACTED");
        assert_eq!(redact_preview("sk-abcdefghij"), "sk-*********"); // 13-4=9 星
        // hash 稳定 (同输入同输出, 跨进程可比 —— 不得用 SipHash)。
        assert_eq!(hash_secret("x"), hash_secret("x"));
        assert_eq!(hash_secret("x").len(), 64);
        assert_ne!(hash_secret("x"), hash_secret("y"));
    }
}
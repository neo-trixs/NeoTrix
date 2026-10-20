//! `nt_secrets` — 本机密钥存储（macOS 钥匙串，环境变量回退）。
//!
//! # 为什么需要
//!
//! `Provider::key_env` 只存**变量名**，这保证密钥永不落库；但 GUI 用户从
//! Finder 启动 `.app` 时拿不到 shell 的 `export`，于是「填了端点却发不出消息」。
//! 这里补一条应用内写入口：密钥进 macOS 钥匙串，按 provider 名存取；数据库
//! 仍然只有变量名，不出现明文。
//!
//! # 判据
//!
//! - **环境变量优先**：已有 `export` 的 CLI/CI 行为不变，且 headless 不碰钥匙串；
//! - 环境变量缺失（或为空）才查钥匙串；
//! - 读失败一律回空，不把「钥匙串不可用」误报成「密钥正确」；
//! - 写失败返回 `Err`，调用方不得吞掉后宣称已保存。
//!
//! # 实现边界
//!
//! 用 `/usr/bin/security`（绝对路径，避免 PATH 劫持），不引 Security.framework
//! 绑定、不写 `unsafe`。`security add-generic-password -w` 会把 secret 放进
//! 子进程 argv，同用户 `ps` 可见 —— 单人本机可接受；多用户主机应换
//! `keyring`/Security.framework 绑定。
//!
//! shortcut: `security` CLI 用 argv 传 secret；回访时机 = 需要多用户主机或远程登录时。

use crate::nt_error::NtBotError;

/// 钥匙串 service（所有 provider 共用；account = provider 名）。
pub const KEYCHAIN_SERVICE: &str = "ai.neotrix.neobot.provider";

/// 绝对路径，避免 PATH 注入。
const SECURITY_BIN: &str = "/usr/bin/security";

/// 环境变量是否存在且非空（单个空格不算 key）。
fn env_key_present(name: &str) -> bool {
    let name = name.trim();
    !name.is_empty()
        && std::env::var(name)
            .map(|v| !v.trim().is_empty())
            .unwrap_or(false)
}

/// 读钥匙串条目（没有 / 读失败 / 空值 ⇒ `None`）。
#[cfg(target_os = "macos")]
pub fn keychain_get(account: &str) -> Option<String> {
    let account = account.trim();
    if account.is_empty() {
        return None;
    }
    let out = std::process::Command::new(SECURITY_BIN)
        .args(["find-generic-password", "-s", KEYCHAIN_SERVICE, "-a", account, "-w"])
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let raw = String::from_utf8_lossy(&out.stdout);
    let key = raw.trim_end_matches(['\n', '\r']).to_owned();
    (!key.is_empty()).then_some(key)
}

/// 判断钥匙串里是否有该 provider 的条目（不读值 ⇒ 不触发解密提示）。
#[cfg(target_os = "macos")]
pub fn keychain_exists(account: &str) -> bool {
    let account = account.trim();
    if account.is_empty() {
        return false;
    }
    std::process::Command::new(SECURITY_BIN)
        .args(["find-generic-password", "-s", KEYCHAIN_SERVICE, "-a", account])
        .output()
        .map(|out| out.status.success())
        .unwrap_or(false)
}

/// 写入 / 覆盖钥匙串条目。
#[cfg(target_os = "macos")]
pub fn keychain_set(account: &str, secret: &str) -> Result<(), NtBotError> {
    let account = account.trim();
    if account.is_empty() {
        return Err(NtBotError::Invalid("provider name is empty".to_owned()));
    }
    if secret.trim().is_empty() {
        return Err(NtBotError::Invalid("secret is empty".to_owned()));
    }
    let out = std::process::Command::new(SECURITY_BIN)
        .args([
            "add-generic-password",
            "-U",
            "-s",
            KEYCHAIN_SERVICE,
            "-a",
            account,
            "-w",
            secret,
        ])
        .output()
        .map_err(|e| NtBotError::Invalid(format!("keychain exec failed: {e}")))?;
    if out.status.success() {
        return Ok(());
    }
    // 不打印 argv / stderr 里的潜在敏感内容；退出码足以让用户去解锁/授权。
    Err(NtBotError::Invalid(format!(
        "keychain write failed (status {}); 请解锁钥匙串后重试",
        out.status.code().unwrap_or(-1)
    )))
}

/// 删除钥匙串条目（不存在 = 成功，便于“删除端点/清除密钥”幂等）。
#[cfg(target_os = "macos")]
pub fn keychain_delete(account: &str) -> Result<(), NtBotError> {
    let account = account.trim();
    if account.is_empty() {
        return Ok(());
    }
    let out = std::process::Command::new(SECURITY_BIN)
        .args(["delete-generic-password", "-s", KEYCHAIN_SERVICE, "-a", account])
        .output()
        .map_err(|e| NtBotError::Invalid(format!("keychain exec failed: {e}")))?;
    // 44 = errSecItemNotFound；不存在不是错误。
    if out.status.success() || out.status.code() == Some(44) {
        return Ok(());
    }
    Err(NtBotError::Invalid(format!(
        "keychain delete failed (status {}); 请解锁钥匙串后重试",
        out.status.code().unwrap_or(-1)
    )))
}

#[cfg(not(target_os = "macos"))]
pub fn keychain_get(_account: &str) -> Option<String> {
    None
}

#[cfg(not(target_os = "macos"))]
pub fn keychain_exists(_account: &str) -> bool {
    false
}

#[cfg(not(target_os = "macos"))]
pub fn keychain_set(_account: &str, _secret: &str) -> Result<(), NtBotError> {
    Err(NtBotError::Invalid(
        "keychain storage is only available on macOS".to_owned(),
    ))
}

#[cfg(not(target_os = "macos"))]
pub fn keychain_delete(_account: &str) -> Result<(), NtBotError> {
    Ok(())
}

/// 读 provider 的钥匙串密钥（环境变量不在此层处理）。
pub fn provider_key_get(provider_name: &str) -> Option<String> {
    keychain_get(provider_name)
}

/// 写 provider 的钥匙串密钥。
pub fn provider_key_set(provider_name: &str, secret: &str) -> Result<(), NtBotError> {
    keychain_set(provider_name, secret)
}

/// 删 provider 的钥匙串密钥（幂等）。
pub fn provider_key_delete(provider_name: &str) -> Result<(), NtBotError> {
    keychain_delete(provider_name)
}

/// 该 provider 的密钥来源：`env` / `keychain` / 空串。
///
/// 与 [`crate::nt_provider::Provider::read_key`] 同序：环境变量优先。
pub fn provider_key_source(provider_name: &str, key_env: &str) -> &'static str {
    if env_key_present(key_env) {
        "env"
    } else if keychain_exists(provider_name) {
        "keychain"
    } else {
        ""
    }
}

/// 是否已有可用密钥（只看来源，不读值）。
pub fn provider_key_present(provider_name: &str, key_env: &str) -> bool {
    !provider_key_source(provider_name, key_env).is_empty()
}

/// 把文本里**像密钥**的片段涂掉（落库前的最后一道闸）。
///
/// 为什么需要：工具输出可能含口令/令牌（读 `~/.aws/credentials`、`printenv`、
/// 抓到的网页片段里带 `api_key=…`）⇒ 摘要直接落库等于把密钥写进 SQLite。
///
/// 覆盖三类形态（宁可多涂也不漏涂）：
/// - OpenAI 风格 `sk-…`（≥8 位尾巴）；
/// - HTTP `Bearer <token>`；
/// - `key=…` / `token: …` / `password=…` 这类**键值对**。
///
/// ⛔ 这是**启发式**遮蔽，不是密码学 ⇒ 万一漏了一种形态，密钥仍可能落库。
/// shortcut: 靠正则遮蔽而非不落库；回访时机 = 需要「工具输出零落库」的强保证时
/// （届时改成只存「工具名 + 成功与否 + 输出长度」）。
pub fn redact_excerpt(text: &str) -> String {
    use regex::Regex;
    use std::sync::OnceLock;
    /// 三个常量模式（模式常量 ⇒ 编译结果恒定；`redact_excerpt_涂掉密钥形态且不动普通文本`
    /// 这条测试会在「模式装不全」时变红 ⇒ 兜底路径不会被静默走到）。
    const SK: &str = r"(?i)\bsk-[A-Za-z0-9_\-]{8,}";
    const BEARER: &str = r"(?i)\bBearer\s+[A-Za-z0-9._\-]{8,}";
    const KV: &str = r#"(?i)\b(api[_-]?key|access[_-]?key|secret|password|passwd|token)\b\s*[:=]\s*"?[^\s"',;]{4,}"?"#;
    static PATTERNS: OnceLock<Vec<(Regex, &'static str)>> = OnceLock::new();
    let patterns = PATTERNS.get_or_init(|| {
        [
            (SK, "«redacted»"),
            (BEARER, "Bearer «redacted»"),
            (KV, "$1=«redacted»"),
        ]
        .into_iter()
        .filter_map(|(p, repl)| Regex::new(p).ok().map(|re| (re, repl)))
        .collect()
    });
    if patterns.len() < 3 {
        // ⛔ fail-closed：遮蔽规则没装全 ⇒ 整段涂掉（宁可多涂，不漏密钥）。
        //    （生产代码禁 `expect` ⇒ 这里不能「模式编译失败就崩」）
        return "«redacted»".to_owned();
    }
    let mut out = text.to_owned();
    for (re, repl) in patterns.iter() {
        out = re.replace_all(&out, *repl).into_owned();
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unique_name(tag: &str) -> String {
        format!(
            "nt-secrets-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        )
    }

    #[test]
    fn env_source_wins_and_is_reported() {
        let env_name = format!("NT_SECRETS_TEST_{}", std::process::id());
        std::env::set_var(&env_name, "sk-test-value");
        let source = provider_key_source(&unique_name("env"), &env_name);
        assert_eq!(source, "env");
        std::env::remove_var(&env_name);
    }

    #[test]
    fn absent_source_is_empty() {
        let source = provider_key_source(&unique_name("absent"), "");
        assert_eq!(source, "");
    }

    #[test]
    fn redact_excerpt_涂掉密钥形态且不动普通文本() {
        let redacted = redact_excerpt("token=sk-abcdefgh12345678 tail");
        assert!(!redacted.contains("sk-abcdefgh12345678"), "{redacted}");
        assert!(redacted.contains("«redacted»"), "{redacted}");
        let kv = redact_excerpt("api_key: \"SUPERSECRET123\"");
        assert!(!kv.contains("SUPERSECRET123"), "{kv}");
        let bearer = redact_excerpt("Authorization: Bearer abcdefgh12345678");
        assert!(!bearer.contains("abcdefgh12345678"), "{bearer}");
        let plain = redact_excerpt("读取文件 /tmp/a.txt 得到 42 行");
        assert_eq!(plain, "读取文件 /tmp/a.txt 得到 42 行", "普通文本不得被改写");
    }
}

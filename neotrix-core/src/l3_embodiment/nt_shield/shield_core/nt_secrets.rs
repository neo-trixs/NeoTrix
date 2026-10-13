//! NtSecrets — 统一密钥管理门面 (Magpie 熔炼)。
//!
//! 熔炼来源:
//! - punk-security/secret-magpie (MIT ✓): Finding 形状 (hash + 脱敏 + context)
//!   与 detector taxonomy 思想 (本仓规则名即 taxonomy, 见 redaction.rs)。
//! - SouravBeraAkaSpeed/xiryn lib/vault.ts (MIT ✓): key 生命周期纪律
//!   (持久化/0600/损坏响亮失败/存量存在不静默重建)，已落 keyvault.rs + vault.rs。
//! - mcgrew/magpie: CLI 密码管理器，仓库可达但 README 缺席 (main/master 均 404)；
//!   其 CLI 交互面与本仓 library-first 形态不匹配，仅记录评估，不取机制。
//!
//! 归一 (此前分散、无统一入口):
//!   存 (Vault, live: AES-GCM + with_path + inject_env) ·
//!   检 (SecretCollector, env/dir) · 遮 (Redactor)。
//! 说明: KeyVault (keyring 双后端) 暂无生产消费者，保持不动；
//! 门面以后来者居上选 live 的 Vault 为存储后端 (with_path 可测，无 keychain 依赖)。
//! 本门面只做编排，不复述判定 (规则在 redaction.rs，门限在各组件)。

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::l3_embodiment::l1_facade::L1Result;

use super::nt_shield_secret_collector::{NtSecretHit, NtSecretReport, SecretCollector};
use super::redaction::{RedactionRiskLevel, Redactor};
use super::vault::Vault;

/// 统一密钥管理门面。
pub struct NtSecrets {
    vault: Vault,
    collector: SecretCollector,
    redactor: Redactor,
}

impl NtSecrets {
    /// 新建 (默认 vault 路径)。
    pub fn new() -> L1Result<Self> {
        Ok(Self {
            vault: Vault::new()?,
            collector: SecretCollector::new(),
            redactor: Redactor::new(),
        })
    }

    /// 测试/隔离构造 (指定 vault 文件)。
    pub fn with_vault_path(path: PathBuf) -> L1Result<Self> {
        Ok(Self {
            vault: Vault::with_path(path)?,
            collector: SecretCollector::new(),
            redactor: Redactor::new(),
        })
    }

    // ── 存 (Vault 即时落盘语义: set/remove 后 save) ──
    pub fn store(&mut self, key: &str, value: &str) -> L1Result<()> {
        self.vault.set(key, value);
        self.vault.save()
    }
    pub fn retrieve(&self, key: &str) -> L1Result<Option<String>> {
        Ok(self.vault.get(key).map(|s| s.to_string()))
    }
    pub fn revoke(&mut self, key: &str) -> L1Result<()> {
        self.vault.remove(key);
        self.vault.save()
    }
    pub fn inventory(&self) -> Vec<String> {
        self.vault.keys()
    }
    /// 子进程环境注入 (Vault::inject_env, NEOTRIX_VAULT_ 前缀防碰撞)。
    pub fn inject_env(&self, vars: &mut HashMap<String, String>) {
        self.vault.inject_env(vars);
    }

    // ── 检 ──
    pub fn scan_env(&self) -> Vec<NtSecretHit> {
        self.collector.scan_env()
    }
    pub fn scan_workspace(&self, root: &Path) -> Vec<NtSecretHit> {
        self.collector.scan_dir(root)
    }
    pub fn audit(&self, dir: Option<&Path>) -> NtSecretReport {
        self.collector.collect(dir)
    }

    // ── 遮 ──
    pub fn is_safe(&self, text: &str) -> bool {
        self.redactor.is_safe(text)
    }
    pub fn redact(&self, text: &str) -> String {
        self.redactor.redact(text)
    }
    pub fn analyze(&self, text: &str) -> (RedactionRiskLevel, Vec<String>) {
        self.redactor.analyze(text)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn isolated(name: &str) -> (NtSecrets, PathBuf) {
        // 全隔离: temp vault 文件 + 显式 key (with_key 不读 env/keyfile，
        // 避与 vault.rs 自有测试的 env set/remove 竞态，亦不碰真实 key 文件)。
        // ⛔ 此处须 super::super (tests→nt_secrets→shield_core)；
        // 曾误写 super::vault 致 E0432 (2026-10-13 修)。
        use super::super::vault::Vault;
        let dir = std::env::temp_dir().join(format!("nt-secrets-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut key = [0u8; 32];
        for (i, b) in key.iter_mut().enumerate() {
            *b = (i * 7 + 1) as u8;
        }
        let vault = Vault::with_key(dir.join("v.enc"), &key).expect("隔离 vault");
        (
            NtSecrets {
                vault,
                collector: SecretCollector::new(),
                redactor: Redactor::new(),
            },
            dir,
        )
    }

    #[test]
    fn facade_roundtrip_store_retrieve_revoke() {
        // ⛔ 回归: 门面曾是空断言 —— 结构上不可能失败的假门。
        let (mut s, dir) = isolated("roundtrip");
        s.store("api.token", "sk-ant-testvalue1234567890").expect("store");
        assert_eq!(
            s.retrieve("api.token").expect("retrieve").as_deref(),
            Some("sk-ant-testvalue1234567890")
        );
        assert!(s.inventory().contains(&"api.token".to_string()));
        s.revoke("api.token").expect("revoke");
        assert_eq!(s.retrieve("api.token").expect("after revoke"), None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn facade_scan_and_redact_share_rules() {
        // 检与遮同规则库：collector 命中 ⇒ redactor 必判危险 (一致性)。
        let (s, dir) = isolated("scan");
        std::fs::write(dir.join("k.toml"), "token = \"sk-ant-abcdefghij0123456789\"\n").unwrap();
        let hits = s.scan_workspace(&dir);
        assert!(!hits.is_empty(), "anthropic key 须命中");
        assert!(hits.iter().any(|h| h.rule == "anthropic"), "规则名须为 anthropic");
        assert!(!s.is_safe("token = \"sk-ant-abcdefghij0123456789\""));
        let red = s.redact("token = \"sk-ant-abcdefghij0123456789\"");
        assert!(red.contains("[REDACTED]"), "须脱敏占位, 实得 {red}");
        assert!(!red.contains("sk-ant-abcdefghij0123456789"), "原文不得残留");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

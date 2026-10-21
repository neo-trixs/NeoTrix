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

use crate::l3_embodiment::l1_facade::{L1Error, L1Result};

/// `scan_only` 形态下 vault 相关操作的确切错误文案（单一真源，避免多处漂移）。
const SCAN_ONLY_MSG: &str = "NtSecrets: scan-only 形态无密钥库（存/取/撤不可用）";

use super::nt_shield_secret_collector::{NtSecretHit, NtSecretReport, SecretCollector};
use super::redaction::{RedactionRiskLevel, Redactor};
use super::vault::Vault;

/// 统一密钥管理门面。
pub struct NtSecrets {
    /// 密钥库。`scan_only` 形态下为 `None`（只读扫描不需要密钥材料）。
    vault: Option<Vault>,
    collector: SecretCollector,
    redactor: Redactor,
}

impl NtSecrets {
    /// 新建 (默认 vault 路径)。
    pub fn new() -> L1Result<Self> {
        Ok(Self {
            vault: Some(Vault::new()?),
            collector: SecretCollector::new(),
            redactor: Redactor::new(),
        })
    }

    /// 测试/隔离构造 (指定 vault 文件)。
/// 未接线规格（2026-10-21 处置）：全仓零消费者 ⇒ 保留并登记，不删。
    pub fn with_vault_path(path: PathBuf) -> L1Result<Self> {
        Ok(Self {
            vault: Some(Vault::with_path(path)?),
            collector: SecretCollector::new(),
            redactor: Redactor::new(),
        })
    }

    /// **形态 A：scan-only 构造**（2026-10-20）—— 只装配「检 + 遮」两件，**不建 Vault**。
    ///
    /// 为什么需要这一形态（`§10.9` 实测结论「不可机械接线」的正解）：
    /// `new()` 会连带建 Vault（密钥材料 + 文件落盘 + 密钥派生），把只读扫描路径
    /// 拖进密钥主路径；而只读扫描（`scan_secrets` 工具）**只需要检 + 遮**。
    /// 本形态 ⇒ 门面拿到生产消费者，又不产生任何密钥副作用。
    ///
    /// 代价：存/取/撤在此形态下**不可用**，调用即返回明确错误
    /// （不静默降级、不假装成功）。
    pub fn scan_only() -> Self {
        Self {
            vault: None,
            collector: SecretCollector::new(),
            redactor: Redactor::new(),
        }
    }

    /// 是否带密钥库（`scan_only` 形态为 false）。
    pub fn has_vault(&self) -> bool {
        self.vault.is_some()
    }

    /// 取密钥库；`scan_only` 形态 ⇒ 明确错误。
    fn vault(&self) -> L1Result<&Vault> {
        self.vault
            .as_ref()
            .ok_or_else(|| L1Error::Config(SCAN_ONLY_MSG.to_string()))
    }

    // ── 存 (Vault 即时落盘语义: set/remove 后 save) ──
    pub fn store(&mut self, key: &str, value: &str) -> L1Result<()> {
        let vault = self
            .vault
            .as_mut()
            .ok_or_else(|| L1Error::Config(SCAN_ONLY_MSG.to_string()))?;
        vault.set(key, value);
        vault.save()
    }
    pub fn retrieve(&self, key: &str) -> L1Result<Option<String>> {
        Ok(self.vault()?.get(key).map(|s| s.to_string()))
    }
    pub fn revoke(&mut self, key: &str) -> L1Result<()> {
        let vault = self
            .vault
            .as_mut()
            .ok_or_else(|| L1Error::Config(SCAN_ONLY_MSG.to_string()))?;
        vault.remove(key);
        vault.save()
    }
    pub fn inventory(&self) -> Vec<String> {
        self.vault.as_ref().map(|v| v.keys()).unwrap_or_default()
    }
    /// 子进程环境注入 (Vault::inject_env, NEOTRIX_VAULT_ 前缀防碰撞)。
    /// `scan_only` 形态：无可注入内容（注入是「尽力而为」的旁路，故不报错）。
    pub fn inject_env(&self, vars: &mut HashMap<String, String>) {
        if let Some(vault) = self.vault.as_ref() {
            vault.inject_env(vars);
        }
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
        // 此处须 super::super (tests→nt_secrets→shield_core)；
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
                vault: Some(vault),
                collector: SecretCollector::new(),
                redactor: Redactor::new(),
            },
            dir,
        )
    }

    #[test]
    fn facade_roundtrip_store_retrieve_revoke() {
        // 回归: 门面曾是空断言 —— 结构上不可能失败的假门。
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

    /// 形态 A（scan-only）判据（2026-10-20 C6 余项）：
    /// ①无密钥库（不建 Vault ⇒ 无文件/密钥副作用）；②存/取/撤**明确报错**（不静默）；
    /// ③检 + 遮 仍可用（这正是 scan_secrets 工具需要的两件）。
    #[test]
    fn scan_only_form_has_no_vault_but_keeps_scan_and_redact() {
        let mut s = NtSecrets::scan_only();
        assert!(!s.has_vault(), "scan-only 形态不得带密钥库");
        assert!(s.store("k", "v").is_err(), "scan-only 形态存密钥必须报错");
        assert!(s.retrieve("k").is_err(), "scan-only 形态取密钥必须报错");
        assert!(s.revoke("k").is_err(), "scan-only 形态撤密钥必须报错");
        assert!(s.inventory().is_empty(), "scan-only 形态无密钥清单");
        let mut vars = HashMap::new();
        s.inject_env(&mut vars);
        assert!(vars.is_empty(), "scan-only 形态不得注入任何环境变量");
        // 检 + 遮仍可用
        assert!(!s.is_safe("token = \"sk-ant-abcdefghij0123456789\""));
        assert!(s.redact("token = \"sk-ant-abcdefghij0123456789\"").contains("[REDACTED]"));
    }
}

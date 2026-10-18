use std::collections::HashMap;
use std::path::PathBuf;

use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use rand::RngCore;
use sha2::{Digest, Sha256};

use crate::l3_embodiment::l1_facade::{L1Error, L1Result};

const VAULT_PATH: &str = "~/.neotrix/vault.enc";
const NONCE_LEN: usize = 12;

/// AES-256-GCM encrypted credential vault stored on disk.
///
/// Master key is read from `NEOTRIX_VAULT_KEY` env var.
/// If the env var is not set, a random key is generated and printed
/// to stderr (first-run setup).
pub struct Vault {
    path: PathBuf,
    cipher: Aes256Gcm,
    entries: HashMap<String, String>,
    dirty: bool,
}

impl Vault {
    /// Load vault from disk, or create empty if file missing.
    /// The master key comes from `NEOTRIX_VAULT_KEY` (32 bytes hex-encoded).
    pub fn new() -> L1Result<Self> {
        let path = shellexpand::tilde(VAULT_PATH).parse::<PathBuf>()
            .map_err(|_| L1Error::Config("Failed to expand vault path".into()))?;
        Self::with_path(path)
    }

    /// Construct a vault backed by an explicit file path (custom config / tests).
    pub fn with_path(path: PathBuf) -> L1Result<Self> {
        let key_bytes = Self::load_key()?;
        Self::with_key(path, &key_bytes)
    }

    /// 测试隔离构造: 显式路径 + 显式 key, 不读 env/keyfile (避与并行测试的
    /// env set/remove 竞态, 亦不碰操作员真实 key 文件)。
    /// 非 #[cfg(test)] (with_path 在生产构建中调用它)。
    pub(crate) fn with_key(path: PathBuf, key_bytes: &[u8; 32]) -> L1Result<Self> {
        let cipher = Aes256Gcm::new_from_slice(key_bytes)
            .map_err(|e| L1Error::Config(format!("AES key init error: {}", e)))?;

        let entries = if path.exists() {
            let encrypted = std::fs::read(&path)
                .map_err(|e: std::io::Error| L1Error::Io(e.to_string()))?;
            Self::decrypt_entries(&cipher, &encrypted)?
        } else {
            HashMap::new()
        };

        Ok(Self { path, cipher, entries, dirty: false })
    }

    /// Retrieve a credential
    pub fn get(&self, key: &str) -> Option<&str> {
        self.entries.get(key).map(|s| s.as_str())
    }

    /// Store a credential (marks as dirty, call save() to persist)
    pub fn set(&mut self, key: &str, value: &str) {
        self.entries.insert(key.to_string(), value.to_string());
        self.dirty = true;
    }

    /// Remove a credential
    pub fn remove(&mut self, key: &str) -> Option<String> {
        let result = self.entries.remove(key);
        if result.is_some() {
            self.dirty = true;
        }
        result
    }

    /// Persist to disk if dirty
    pub fn save(&mut self) -> L1Result<()> {
        if !self.dirty {
            return Ok(());
        }
        let json = serde_json::to_string(&self.entries)
            .map_err(|e| L1Error::Serde(e.to_string()))?;
        let encrypted = self.encrypt_data(json.as_bytes())?;

        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e: std::io::Error| L1Error::Io(e.to_string()))?;
        }

        // 原子写 + 0o600：凭据密文禁止世界可读 (crash 不截断原文件)
        neotrix_types::fs_util::atomic_write(&self.path, encrypted.as_slice())
            .map_err(|e: String| L1Error::Io(e))?;
        self.dirty = false;
        Ok(())
    }

    /// Inject all credentials as environment variables for a subprocess
    pub fn inject_env(&self, vars: &mut HashMap<String, String>) {
        for (k, v) in &self.entries {
            // Prefix with NEOTRIX_VAULT_ to avoid collisions
            let env_key = format!("NEOTRIX_VAULT_{}", k.to_uppercase());
            vars.insert(env_key, v.clone());
        }
    }

    /// Check if there are unsaved changes
    pub fn _is_dirty(&self) -> bool {
        self.dirty
    }

    /// Number of stored credentials
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Key inventory (names only, never values) —— 供统一门面盘点。
    pub fn keys(&self) -> Vec<String> {
        let mut ks: Vec<String> = self.entries.keys().cloned().collect();
        ks.sort();
        ks
    }

    // ---- Private helpers ----

    /// Master key 加载顺序: env → keyfile(0600) → 生成并持久化。
    /// xiryn 熔炼: 缺省随机 key 只打印不存盘 ⇒ 重启换 key 存量变砖 (与 keyvault.rs 同 bug)。
    /// keyfile 损坏 ⇒ 响亮失败 (不猜不重建)。既有测试全走 env 路径，不受影响。
    fn load_key() -> L1Result<[u8; 32]> {
        Self::load_key_from(Self::keyfile_path())
    }

    fn keyfile_path() -> Option<PathBuf> {
        shellexpand::tilde("~/.neotrix/.vault.key").parse::<PathBuf>().ok()
    }

    fn load_key_from(keyfile: Option<PathBuf>) -> L1Result<[u8; 32]> {
        match std::env::var("NEOTRIX_VAULT_KEY") {
            Ok(key_str) => {
                let key_str = key_str.trim().to_string();
                // Try hex decode first, fallback to SHA-256 hash
                if let Ok(decoded) = hex::decode(&key_str) {
                    if decoded.len() == 32 {
                        let mut key = [0u8; 32];
                        key.copy_from_slice(&decoded);
                        return Ok(key);
                    }
                }
                // Hash the string to produce a 32-byte key
                let hash = Sha256::digest(key_str.as_bytes());
                Ok(hash.into())
            }
            Err(_) => {
                if let Some(ref p) = keyfile {
                    if let Ok(content) = std::fs::read_to_string(p) {
                        let content = content.trim().to_string();
                        if let Ok(decoded) = hex::decode(&content) {
                            if decoded.len() == 32 {
                                let mut key = [0u8; 32];
                                key.copy_from_slice(&decoded);
                                return Ok(key);
                            }
                        }
                        return Err(L1Error::Config(format!(
                            "key file {} 无效 (非 64 hex), 拒绝猜测",
                            p.display()
                        )));
                    }
                }
                let mut key = [0u8; 32];
                rand::rngs::OsRng.fill_bytes(&mut key);
                let hex_key = hex::encode(key);
                if let Some(ref p) = keyfile {
                    if let Some(parent) = p.parent() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                    #[cfg(unix)]
                    {
                        use std::os::unix::fs::PermissionsExt;
                        std::fs::write(p, &hex_key)
                            .and_then(|_| {
                                std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o600))
                            })
                            .map_err(|e| L1Error::Io(format!("持久化 vault key 失败: {e}")))?;
                    }
                    #[cfg(not(unix))]
                    {
                        std::fs::write(p, &hex_key)
                            .map_err(|e| L1Error::Io(format!("持久化 vault key 失败: {e}")))?;
                    }
                }
                eprintln!("[neotrix-vault] NEOTRIX_VAULT_KEY 未设置, 已生成并持久化到 key 文件 (0600)。");
                Ok(key)
            }
        }
    }

    /// 整包域分隔 AAD (v1)。整包无逐 key 上下文可绑 (解密时 key 未知)，
    /// 故只做域分隔 (防跨上下文移植)，行级绑定见 keyvault.rs (逐值 AAD)。
    /// 格式: `NV1:` + nonce(12) + ct。无 magic = legacy (兼容读，不再写)。
    /// 误判概率 2^-32 (legacy 随机 nonce 恰为 magic) ⇒ 响亮解密失败，非静默。
    const VAULT_AAD: &[u8] = b"neotrix-vault/entries-v1";
    const VAULT_MAGIC: &[u8] = b"NV1:";

    fn encrypt_data(&self, plaintext: &[u8]) -> L1Result<Vec<u8>> {
        let mut nonce_bytes = [0u8; NONCE_LEN];
        rand::rngs::OsRng.fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        let ciphertext = self.cipher
            .encrypt(nonce, Payload { msg: plaintext, aad: Self::VAULT_AAD })
            .map_err(|e| L1Error::Crypto(format!("Encryption failed: {}", e)))?;

        // Prepend magic + nonce to ciphertext
        let mut result = Vec::with_capacity(4 + NONCE_LEN + ciphertext.len());
        result.extend_from_slice(Self::VAULT_MAGIC);
        result.extend_from_slice(&nonce_bytes);
        result.extend_from_slice(&ciphertext);
        Ok(result)
    }

    fn decrypt_entries(cipher: &Aes256Gcm, data: &[u8]) -> L1Result<HashMap<String, String>> {
        // v1: magic + AAD；legacy: 直接 nonce+ct (兼容读)。
        let (aad, body): (&[u8], &[u8]) = match data.strip_prefix(Self::VAULT_MAGIC) {
            Some(b) => (Self::VAULT_AAD, b),
            None => (&[], data),
        };
        if body.len() < NONCE_LEN {
            return Err(L1Error::from("Vault file too short"));
        }
        let (nonce_bytes, ciphertext) = body.split_at(NONCE_LEN);
        let nonce = Nonce::from_slice(nonce_bytes);
        let plaintext = cipher
            .decrypt(nonce, Payload { msg: ciphertext, aad })
            .map_err(|e| L1Error::Crypto(format!("Decryption failed: {}", e)))?;

        serde_json::from_slice(&plaintext)
            .map_err(|e| L1Error::Serde(e.to_string()))
    }
}

impl Drop for Vault {
    fn drop(&mut self) {
        if self.dirty {
            if let Err(e) = self.save() {
                log::error!("Failed to auto-save vault: {}", e);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[allow(dead_code)]
    fn with_temp_vault<F>(f: F)
    where
        F: FnOnce(Vault),
    {
        let dir = tempdir().expect("tempdir creation");
        let vault_path = dir.path().join("vault.enc");
        std::env::set_var("NEOTRIX_VAULT_KEY", "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f");
        // Override path via modifying VAULT_PATH won't work, so let's construct manually
        let key_bytes = hex::decode("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f").expect("valid hex key");
        let key_arr: [u8; 32] = key_bytes.as_slice().try_into().expect("32-byte key");
        let cipher = Aes256Gcm::new_from_slice(&key_arr).expect("AES key init");

        let vault = Vault {
            path: vault_path,
            cipher,
            entries: HashMap::new(),
            dirty: false,
        };
        f(vault);
        std::env::remove_var("NEOTRIX_VAULT_KEY");
    }

    #[test]
    fn test_vault_set_get() {
        let dir = tempdir().expect("tempdir creation");
        let vault_path = dir.path().join("vault.enc");
        std::env::set_var("NEOTRIX_VAULT_KEY", "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f");
        let key_bytes = hex::decode("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f").expect("valid hex key");
        let key_arr: [u8; 32] = key_bytes.as_slice().try_into().expect("32-byte key");
        let cipher = Aes256Gcm::new_from_slice(&key_arr).expect("AES key init");

        let mut vault = Vault {
            path: vault_path.clone(),
            cipher,
            entries: HashMap::new(),
            dirty: false,
        };

        vault.set("github_token", "ghp_test123");
        assert_eq!(vault.get("github_token"), Some("ghp_test123"));

        vault.save().expect("vault.save");

        // Reload and verify
        let cipher2 = Aes256Gcm::new_from_slice(&key_arr).expect("AES key init");
        let encrypted = std::fs::read(&vault_path).expect("read vault file");
        let entries = Vault::decrypt_entries(&cipher2, &encrypted).expect("decrypt entries");
        assert_eq!(entries.get("github_token").map(|s| s.as_str()), Some("ghp_test123"));

        std::env::remove_var("NEOTRIX_VAULT_KEY");
    }

    #[test]
    fn test_vault_remove() {
        let mut vault = {
            let dir = tempdir().expect("tempdir creation");
            let vault_path = dir.path().join("vault.enc");
            std::env::set_var("NEOTRIX_VAULT_KEY", "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f");
            let key_bytes = hex::decode("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f").expect("valid hex key");
            let key_arr: [u8; 32] = key_bytes.as_slice().try_into().expect("32-byte key");
            let cipher = Aes256Gcm::new_from_slice(&key_arr).expect("AES key init");
            let mut v = Vault { path: vault_path, cipher, entries: HashMap::new(), dirty: false };
            v.set("a", "1");
            v.set("b", "2");
            v
        };
        assert_eq!(vault.len(), 2);
        let removed = vault.remove("a");
        assert_eq!(removed, Some("1".to_string()));
        assert_eq!(vault.len(), 1);
        assert!(vault.get("a").is_none());
        std::env::remove_var("NEOTRIX_VAULT_KEY");
    }

    #[test]
    fn test_vault_is_empty() {
        let vault = {
            let dir = tempdir().expect("tempdir creation");
            let vault_path = dir.path().join("vault.enc");
            std::env::set_var("NEOTRIX_VAULT_KEY", "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f");
            let key_bytes = hex::decode("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f").expect("valid hex key");
            let key_arr: [u8; 32] = key_bytes.as_slice().try_into().expect("32-byte key");
            let cipher = Aes256Gcm::new_from_slice(&key_arr).expect("AES key init");
            Vault { path: vault_path, cipher, entries: HashMap::new(), dirty: false }
        };
        assert!(vault.is_empty());
        std::env::remove_var("NEOTRIX_VAULT_KEY");
    }

    #[test]
    fn test_inject_env() {
        let dir = tempdir().expect("tempdir creation");
        let vault_path = dir.path().join("vault.enc");
        std::env::set_var("NEOTRIX_VAULT_KEY", "000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f");
        let key_bytes = hex::decode("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f").expect("valid hex key");
        let key_arr: [u8; 32] = key_bytes.as_slice().try_into().expect("32-byte key");
        let cipher = Aes256Gcm::new_from_slice(&key_arr).expect("AES key init");

        let vault = Vault {
            path: vault_path,
            cipher,
            entries: HashMap::from([
                ("api_key".to_string(), "sk-secret".to_string()),
                ("db_url".to_string(), "postgres://localhost".to_string()),
            ]),
            dirty: false,
        };

        let mut env = HashMap::new();
        vault.inject_env(&mut env);
        assert_eq!(env.get("NEOTRIX_VAULT_API_KEY"), Some(&"sk-secret".to_string()));
        assert_eq!(env.get("NEOTRIX_VAULT_DB_URL"), Some(&"postgres://localhost".to_string()));
        std::env::remove_var("NEOTRIX_VAULT_KEY");
    }

    #[test]
    fn test_vault_create_with_missing_key() {
        std::env::remove_var("NEOTRIX_VAULT_KEY");
        let dir = tempdir().expect("tempdir creation");
        let vault_path = dir.path().join("vault.enc");
        let mut key_bytes = [0u8; 32];
        rand::rngs::OsRng.fill_bytes(&mut key_bytes);
        let cipher = Aes256Gcm::new_from_slice(&key_bytes).expect("AES key init");
        let vault = Vault {
            path: vault_path,
            cipher,
            entries: HashMap::new(),
            dirty: false,
        };
        assert!(vault.is_empty());
    }

    #[test]
    fn test_v1_magic_and_legacy_compat() {
        // v1 新写带 magic；legacy 无 magic 可读 (迁移纪律)。
        use aes_gcm::aead::Aead;
        let key = [7u8; 32];
        let cipher = Aes256Gcm::new_from_slice(&key).expect("AES key init");
        let v = Vault {
            path: std::path::PathBuf::from("/tmp/nt-vault-never"),
            cipher: cipher.clone(),
            entries: HashMap::new(),
            dirty: false,
        };
        let enc = v.encrypt_data(b"{\"a\":\"1\"}").expect("enc");
        assert!(enc.starts_with(b"NV1:"), "新写必须带 magic");
        let back = Vault::decrypt_entries(&cipher, &enc).expect("v1 可读");
        assert_eq!(back.get("a").map(|s| s.as_str()), Some("1"));
        // legacy: nonce+ct 无 magic 无 AAD ⇒ 仍可读
        // (nonce 避开 magic 前缀，消 2^-32 误判 flake)
        let mut nonce = [0u8; 12];
        loop {
            rand::rngs::OsRng.fill_bytes(&mut nonce);
            if !nonce.starts_with(b"NV1:") {
                break;
            }
        }
        let ct = cipher
            .encrypt(aes_gcm::Nonce::from_slice(&nonce), b"{\"b\":\"2\"}".as_ref())
            .expect("legacy enc");
        let mut legacy = Vec::new();
        legacy.extend_from_slice(&nonce);
        legacy.extend_from_slice(&ct);
        assert!(!legacy.starts_with(b"NV1:"));
        let back2 = Vault::decrypt_entries(&cipher, &legacy).expect("legacy 可读");
        assert_eq!(back2.get("b").map(|s| s.as_str()), Some("2"));
    }
}

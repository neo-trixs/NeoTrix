use std::cell::RefCell;
use std::collections::HashMap;
use std::path::PathBuf;

use aes_gcm::{
    aead::{Aead, KeyInit, Payload},
    Aes256Gcm, Nonce,
};
use rand::RngCore;
use sha2::{Digest, Sha256};

use base64::Engine;
use crate::l3_embodiment::l1_facade::{L1Error, L1Result};

const STORAGE_PATH: &str = "~/.neotrix/secrets.json";
const NONCE_LEN: usize = 12;
const MASTER_KEY_ENV: &str = "NEOTRIX_KEYVAULT_KEY";
/// 持久化 master key 路径 (0600)。xiryn 熔炼: key 永不与数据同处明文，
/// 但必须可找回 —— 此前缺省生成随机 key 只打印不存盘，重启即换 key ⇒
/// 存量全变砖 (静默丢数据)。现顺序: env → keyfile → 生成并存盘。
/// ⛔ 永不在存量存在时静默重建 (与其 VaultLockedError 同纪律):
/// keyfile 丢失 + 存量存在 ⇒ 后续 decrypt 报 Crypto 错 (响亮失败, 非静默)。
const MASTER_KEY_FILE: &str = "~/.neotrix/.keyvault.key";

fn keyfile_path() -> Option<PathBuf> {
    shellexpand::tilde(MASTER_KEY_FILE).parse::<PathBuf>().ok()
}

fn load_master_key() -> L1Result<[u8; 32]> {
    load_master_key_from(keyfile_path(), EnvSource::Live)
}

/// env 来源 (测试隔离用)：Live 读真实环境变量；Fixed 注入固定值。
/// 背景：本 crate `#![forbid(unsafe_code)]`，且 Rust edition 下
/// `set_var/remove_var` 为 unsafe —— 测试禁止碰进程 env
/// (并行测试 cross-talk)，一律经此注入。
enum EnvSource {
    Live,
    Fixed(Option<String>),
}

/// 可测缝: 指定 key 文件路径 (None ⇒ 默认路径)。生产走 [`load_master_key`]。
fn load_master_key_from(keyfile: Option<PathBuf>, env: EnvSource) -> L1Result<[u8; 32]> {
    // ① 显式 env 优先 (运维/CI 覆盖)。
    let env_val: Option<String> = match env {
        EnvSource::Live => std::env::var(MASTER_KEY_ENV).ok(),
        EnvSource::Fixed(v) => v,
    };
    if let Some(key_str) = env_val {
        let key_str = key_str.trim().to_string();
        if let Ok(decoded) = hex::decode(&key_str) {
            if decoded.len() == 32 {
                let mut key = [0u8; 32];
                key.copy_from_slice(&decoded);
                return Ok(key);
            }
        }
        let hash = Sha256::digest(key_str.as_bytes());
        return Ok(hash.into());
    }
    // ② 持久化 key 文件 (0600)。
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
                "key file {} 无效 (非 64 hex), 拒绝猜测; 备份后删除该文件可重建 (存量将不可读)",
                p.display()
            )));
        }
    }
    // ③ 生成并持久化 (0600)，下次重启可找回。
    let mut key = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut key);
    if let Some(ref p) = keyfile {
        if let Some(parent) = p.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::write(p, &hex::encode(key))
                .and_then(|_| std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o600)))
                .map_err(|e| L1Error::Io(format!("持久化 key 文件失败: {e}")))?;
        }
        #[cfg(not(unix))]
        {
            std::fs::write(p, &hex::encode(key))
                .map_err(|e| L1Error::Io(format!("持久化 key 文件失败: {e}")))?;
        }
    }
    eprintln!("[neotrix-keyvault] {} 未设置, 已生成并持久化到 key 文件 (0600)。", MASTER_KEY_ENV);
    Ok(key)
}

/// 密文版本前缀。v1 起密文绑定 key 名 (AAD)，防条目间剪贴。
/// 无前缀 = legacy (v0, 无 AAD)：读兼容，写不再产生。
const CIPHER_VERSION: &str = "v1:";

fn encrypt_value(cipher: &Aes256Gcm, key_name: &str, plaintext: &str) -> L1Result<String> {
    let mut nonce_bytes = [0u8; NONCE_LEN];
    rand::rngs::OsRng.fill_bytes(&mut nonce_bytes);
    let nonce = Nonce::from_slice(&nonce_bytes);
    let ciphertext = cipher
        .encrypt(
            nonce,
            Payload { msg: plaintext.as_bytes(), aad: key_name.as_bytes() },
        )
        .map_err(|e| L1Error::Crypto(format!("Encryption failed: {}", e)))?;
    let mut combined = Vec::with_capacity(NONCE_LEN + ciphertext.len());
    combined.extend_from_slice(&nonce_bytes);
    combined.extend_from_slice(&ciphertext);
    Ok(format!("{CIPHER_VERSION}{}", base64::engine::general_purpose::STANDARD.encode(&combined)))
}

fn decrypt_value(cipher: &Aes256Gcm, key_name: &str, encoded: &str) -> L1Result<String> {
    // v1: AAD 校验 key 名 (防剪贴)；legacy 无前缀：兼容读，不再写。
    let (aad, body) = match encoded.strip_prefix(CIPHER_VERSION) {
        Some(b) => (key_name.as_bytes(), b),
        None => (&[][..], encoded),
    };
    let data = base64::engine::general_purpose::STANDARD.decode(body)
        .map_err(|e| L1Error::Crypto(format!("Base64 decode failed: {}", e)))?;
    if data.len() < NONCE_LEN {
        return Err(L1Error::Crypto("Encrypted data too short".into()));
    }
    let (nonce_bytes, ciphertext) = data.split_at(NONCE_LEN);
    let nonce = Nonce::from_slice(nonce_bytes);
    let plaintext = cipher
        .decrypt(nonce, Payload { msg: ciphertext, aad })
        .map_err(|e| L1Error::Crypto(format!("Decryption failed: {}", e)))?;
    String::from_utf8(plaintext)
        .map_err(|e| L1Error::Serde(e.to_string()))
}

struct LocalStore {
    path: PathBuf,
    cipher: Aes256Gcm,
    entries: RefCell<HashMap<String, String>>,
    dirty: RefCell<bool>,
}

impl LocalStore {
    fn new() -> L1Result<Self> {
        let path = shellexpand::tilde(STORAGE_PATH).parse::<PathBuf>()
            .map_err(|_| L1Error::Config("Failed to expand keyvault path".into()))?;
        let key_bytes = load_master_key()?;
        let cipher = Aes256Gcm::new_from_slice(&key_bytes)
            .map_err(|e| L1Error::Config(format!("AES key init error: {}", e)))?;
        let entries = if path.exists() {
            let data = std::fs::read_to_string(&path)?;
            serde_json::from_str(&data)
                .map_err(|e| L1Error::Serde(e.to_string()))?
        } else {
            HashMap::new()
        };
        Ok(Self { path, cipher, entries: RefCell::new(entries), dirty: RefCell::new(false) })
    }

    #[cfg(test)]
    fn new_with_path(path: PathBuf, key: &[u8; 32]) -> L1Result<Self> {
        let cipher = Aes256Gcm::new_from_slice(key)
            .map_err(|e| L1Error::Config(format!("AES key init error: {}", e)))?;
        let entries = if path.exists() {
            let data = std::fs::read_to_string(&path)?;
            serde_json::from_str(&data)
                .map_err(|e| L1Error::Serde(e.to_string()))?
        } else {
            HashMap::new()
        };
        Ok(Self { path, cipher, entries: RefCell::new(entries), dirty: RefCell::new(false) })
    }

    fn set(&self, key: &str, value: &str) -> L1Result<()> {
        let encrypted = encrypt_value(&self.cipher, key, value)?;
        let mut entries = self.entries.borrow_mut();
        entries.insert(key.to_string(), encrypted);
        *self.dirty.borrow_mut() = true;
        Ok(())
    }

    fn get(&self, key: &str) -> L1Result<Option<String>> {
        let entries = self.entries.borrow();
        match entries.get(key) {
            Some(encoded) => Ok(Some(decrypt_value(&self.cipher, key, encoded)?)),
            None => Ok(None),
        }
    }

    fn delete(&self, key: &str) -> L1Result<()> {
        let mut entries = self.entries.borrow_mut();
        entries.remove(key);
        *self.dirty.borrow_mut() = true;
        Ok(())
    }

    fn save(&self) -> L1Result<()> {
        if !*self.dirty.borrow() {
            return Ok(());
        }
        let entries = self.entries.borrow();
        let json = serde_json::to_string(&*entries)
            .map_err(|e| L1Error::Serde(e.to_string()))?;
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        // 原子写 + 0o600：密钥文件禁止世界可读
        neotrix_types::fs_util::atomic_write(&self.path, json.as_bytes())?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&self.path, std::fs::Permissions::from_mode(0o600));
        }
        *self.dirty.borrow_mut() = false;
        Ok(())
    }

    fn list(&self) -> Vec<String> {
        self.entries.borrow().keys().cloned().collect()
    }
}

#[cfg(feature = "keyring")]
struct KeyringStore {
    service_name: String,
}

#[cfg(feature = "keyring")]
impl KeyringStore {
    fn new(service_name: &str) -> Self {
        Self { service_name: service_name.to_string() }
    }

    fn set(&self, key: &str, value: &str) -> L1Result<()> {
        let entry = keyring::Entry::new(&self.service_name, key)
            .map_err(|e| L1Error::Keyring(format!("Keyring entry error: {}", e)))?;
        entry.set_password(value)
            .map_err(|e| L1Error::Keyring(format!("Keyring set failed: {}", e)))?;
        Ok(())
    }

    fn get(&self, key: &str) -> L1Result<Option<String>> {
        let entry = match keyring::Entry::new(&self.service_name, key) {
            Ok(e) => e,
            Err(_) => return Ok(None),
        };
        match entry.get_password() {
            Ok(val) => Ok(Some(val)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(L1Error::Keyring(format!("Keyring get failed: {}", e))),
        }
    }

    fn delete(&self, key: &str) -> L1Result<()> {
        let entry = keyring::Entry::new(&self.service_name, key)
            .map_err(|e| L1Error::Keyring(format!("Keyring entry error: {}", e)))?;
        entry.delete_credential()
            .map_err(|e| L1Error::Keyring(format!("Keyring delete failed: {}", e)))?;
        Ok(())
    }
}

pub struct KeyVault {
    local_store: LocalStore,
    #[cfg(feature = "keyring")]
    keyring: KeyringStore,
}

impl KeyVault {
    pub fn new(service_name: &str) -> L1Result<Self> {
        let local_store = LocalStore::new()?;
        Ok(Self {
            local_store,
            #[cfg(feature = "keyring")]
            keyring: KeyringStore::new(service_name),
        })
    }

    pub fn set(&self, key: &str, value: &str) -> L1Result<()> {
        self.local_store.set(key, value)?;
        self.local_store.save()?;
        // ⛔ 测试构建移除 keyring 写 (无操作员 keychain 污染、无沙箱 flake)。
        // 生产构建行为不变。keyring 集成靠 OS 侧手工验证, 非单测域。
        #[cfg(all(feature = "keyring", not(test)))]
        self.keyring.set(key, value)?;
        Ok(())
    }

    pub fn get(&self, key: &str) -> L1Result<Option<String>> {
        #[cfg(all(feature = "keyring", not(test)))]
        {
            if let Some(val) = self.keyring.get(key)? {
                return Ok(Some(val));
            }
        }
        self.local_store.get(key)
    }

    pub fn delete(&self, key: &str) -> L1Result<()> {
        self.local_store.delete(key)?;
        self.local_store.save()?;
        // ⛔ 同上: 测试构建不碰 OS keychain。
        #[cfg(all(feature = "keyring", not(test)))]
        self.keyring.delete(key)?;
        Ok(())
    }

    pub fn list(&self) -> L1Result<Vec<String>> {
        Ok(self.local_store.list())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    fn test_key() -> [u8; 32] {
        let mut key = [0u8; 32];
        key.copy_from_slice(
            &hex::decode("000102030405060708090a0b0c0d0e0f101112131415161718191a1b1c1d1e1f")
                .expect("valid hex test key"),
        );
        key
    }

    #[test]
    fn test_local_store_set_get() {
        let dir = tempdir().expect("tempdir creation");
        let path = dir.path().join("secrets.json");
        let key = test_key();
        let store = LocalStore::new_with_path(path.clone(), &key).expect("new_with_path");

        store.set("api_key", "sk-test123").expect("store.set");
        assert_eq!(store.get("api_key").expect("store.get"), Some("sk-test123".to_string()));

        store.save().expect("store.save");

        let store2 = LocalStore::new_with_path(path, &key).expect("new_with_path");
        assert_eq!(store2.get("api_key").expect("store.get"), Some("sk-test123".to_string()));
    }

    #[test]
    fn test_local_store_get_missing() {
        let dir = tempdir().expect("tempdir creation");
        let path = dir.path().join("secrets.json");
        let key = test_key();
        let store = LocalStore::new_with_path(path, &key).expect("new_with_path");

        assert_eq!(store.get("nonexistent").expect("store.get"), None);
    }

    #[test]
    fn test_local_store_delete() {
        let dir = tempdir().expect("tempdir creation");
        let path = dir.path().join("secrets.json");
        let key = test_key();
        let store = LocalStore::new_with_path(path, &key).expect("new_with_path");

        store.set("a", "1").expect("store.set a");
        store.set("b", "2").expect("store.set b");
        assert_eq!(store.list().len(), 2);

        store.delete("a").expect("store.delete a");
        assert_eq!(store.list().len(), 1);
        assert_eq!(store.get("a").expect("store.get a"), None);
        assert_eq!(store.get("b").expect("store.get b"), Some("2".to_string()));
    }

    #[test]
    fn test_local_store_list() {
        let dir = tempdir().expect("tempdir creation");
        let path = dir.path().join("secrets.json");
        let key = test_key();
        let store = LocalStore::new_with_path(path, &key).expect("new_with_path");

        assert!(store.list().is_empty());

        store.set("alpha", "x").expect("store.set alpha");
        store.set("beta", "y").expect("store.set beta");
        let mut keys = store.list();
        keys.sort();
        assert_eq!(keys, vec!["alpha", "beta"]);
    }

    #[test]
    fn test_local_store_empty() {
        let dir = tempdir().expect("tempdir creation");
        let path = dir.path().join("secrets.json");
        let key = test_key();
        let store = LocalStore::new_with_path(path, &key).expect("new_with_path");

        assert!(store.list().is_empty());
        assert_eq!(store.get("anything").expect("store.get"), None);
    }

    #[test]
    fn test_encrypt_decrypt_roundtrip() {
        let key = test_key();
        let cipher = Aes256Gcm::new_from_slice(&key).expect("AES key init");
        let original = "sensitive-data-42";

        let encrypted = encrypt_value(&cipher, "k", original).expect("encrypt_value");
        assert_ne!(encrypted, original);

        let decrypted = decrypt_value(&cipher, "k", &encrypted).expect("decrypt_value");
        assert_eq!(decrypted, original);
    }

    #[test]
    fn test_v1_ciphertext_bound_to_key_name() {
        // ⛔ xiryn 熔炼 (AAD 行绑定): v1 密文换 key 名解密必须失败 (防条目剪贴)。
        let key = test_key();
        let cipher = Aes256Gcm::new_from_slice(&key).expect("AES key init");
        let enc = encrypt_value(&cipher, "key-a", "secret").expect("enc");
        assert!(enc.starts_with("v1:"), "新写必须带版本前缀");
        assert!(decrypt_value(&cipher, "key-a", &enc).is_ok());
        let err = decrypt_value(&cipher, "key-b", &enc).expect_err("换名须失败");
        assert!(format!("{err}").contains("Decryption failed"), "须为认证失败: {err}");
    }

    #[test]
    fn test_master_key_persists_across_restarts() {
        // ⛔ 回归 (xiryn 熔炼): 缺省曾生成随机 key 只打印不存盘 ⇒ 重启即换 key，
        // 存量全变砖。两次 load (模拟重启) 必须同一 key。
        // env 经 EnvSource::Fixed(None) 注入 (不碰进程 env, 无并行 cross-talk)。
        let dir = std::env::temp_dir().join(format!("nt-kv-key-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let kf = dir.join(".keyvault.key");
        let k1 = load_master_key_from(Some(kf.clone()), EnvSource::Fixed(None)).expect("首次生成");
        let k2 = load_master_key_from(Some(kf.clone()), EnvSource::Fixed(None)).expect("重启后读取");
        assert_eq!(k1, k2, "持久化缺失则重启换 key");
        assert!(kf.exists(), "key 文件必须落盘");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&kf).unwrap().permissions().mode() & 0o777;
            assert_eq!(mode, 0o600, "key 文件须 0600, 实得 {mode:o}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_corrupt_keyfile_fails_loudly() {
        // key 文件损坏 ⇒ 响亮失败, 不猜不重建 (存量变砖必须可见)。
        let dir = std::env::temp_dir().join(format!("nt-kv-bad-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let kf = dir.join(".keyvault.key");
        std::fs::write(&kf, "not-a-key").unwrap();
        let err =
            load_master_key_from(Some(kf), EnvSource::Fixed(None)).expect_err("损坏须拒绝");
        assert!(format!("{err}").contains("无效"), "理由须提及无效: {err}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_legacy_ciphertext_still_readable() {
        // ⛔ 迁移纪律: 无前缀 legacy 条目必须可读 (不静默丢存量); 写只产 v1。
        use aes_gcm::aead::Aead;
        let key = test_key();
        let cipher = Aes256Gcm::new_from_slice(&key).expect("AES key init");
        let mut nonce_bytes = [0u8; NONCE_LEN];
        rand::rngs::OsRng.fill_bytes(&mut nonce_bytes);
        let ct = cipher
            .encrypt(Nonce::from_slice(&nonce_bytes), "old-secret".as_bytes())
            .expect("legacy enc");
        let mut combined = Vec::new();
        combined.extend_from_slice(&nonce_bytes);
        combined.extend_from_slice(&ct);
        let legacy = base64::engine::general_purpose::STANDARD.encode(&combined);
        assert!(!legacy.starts_with("v1:"));
        assert_eq!(decrypt_value(&cipher, "any-key", &legacy).expect("legacy 可读"), "old-secret");
    }
}

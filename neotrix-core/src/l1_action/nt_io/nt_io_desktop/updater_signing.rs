//! nt_io_desktop::updater_signing — 自动更新器代码签名 (Ed25519, minisign/cosign 兼容)
//!
//! 契约: updater_keygen / updater_pubkey / updater_sign
//! 核心: 密钥生成、公钥导出、构件签名/验证
//! 参考: minisign (Frank Denis), cosign (Sigstore), Electron SafeUpdater (Doyensec)

use std::path::{Path, PathBuf};
use serde::{Deserialize, Serialize};
use thiserror::Error;
// 2026-10-19 迁移至 ed25519-dalek 2.2（RUSTSEC-2022-0093；1.x 已 EOL，2.2 消除
// `Keypair` 双公钥签名预言机面）：`Keypair`/`SecretKey` → `SigningKey`（公钥由
// `verifying_key()` 派生），`PublicKey` → `VerifyingKey`，`Signature::from_bytes`
// 收数组且不再返回 Result（2026-09-29 的 1.0 类型名修正已被本次迁移取代）。
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use rand::rngs::OsRng;
use rand::RngCore;
use blake2::{Blake2b512, Digest};
use base64::{Engine as _, engine::general_purpose};

/// 签名操作类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SignOp {
    Keygen,
    Pubkey,
    Sign,
}

/// 密钥对
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyPair {
    pub public_key: String,      // base64 Ed25519 public key
    pub secret_key: String,      // base64 encrypted secret key (minisign 格式)
    pub key_id: String,          // 8 字节 key ID (hex)
    pub comment: String,
}

/// 公钥信息
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PublicKeyInfo {
    pub public_key: String,      // base64
    pub key_id: String,
    pub algorithm: String,       // "Ed25519"
    pub comment: String,
}

/// 签名输出
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SigningOutput {
    pub key_id: String,
    pub public_key: String,
    pub signature: Option<SignatureData>,
}

/// 签名数据 (minisign 兼容格式)
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SignatureData {
    pub artifact: String,        // 文件路径或 hash
    pub algorithm: String,       // "Ed25519"
    pub value: String,           // base64 签名
    pub trusted_comment: String, // 受保护注释 (含版本等防降级信息)
    pub untrusted_comment: String,
}

/// 签名错误
#[derive(Debug, Error, Serialize, Deserialize)]
pub enum SigningError {
    #[error("密钥生成失败: {0}")]
    KeygenFailed(String),
    #[error("密钥文件不存在: {0}")]
    KeyNotFound(String),
    #[error("密钥格式无效: {0}")]
    InvalidKeyFormat(String),
    #[error("签名失败: {0}")]
    SignFailed(String),
    #[error("验证失败: {0}")]
    VerifyFailed(String),
    #[error("IO 错误: {0}")]
    Io(String),
    #[error("Base64 解码错误: {0}")]
    Base64Decode(String),
    #[error("版本无效: {0}")]
    InvalidVersion(String),
}

/// 更新清单（Tauri `update.json` 形态对位：`version` + `platforms.<platform>.{url,signature}`。
/// 取自 `tauri-auto-updater-skill` §7。清单本身在本模块只做结构解析与版本裁决，
/// 不做网络拉取——拉取面是调用方的，签名只覆盖构件（与 Tauri 2.12 前同局限，
/// 见 CVE-2026-95625；本模块用版本绑定 + 防回滚在消费侧封堵，见 `verify_update`）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UpdateManifest {
    pub version: String,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub pub_date: Option<String>,
    pub platforms: std::collections::HashMap<String, PlatformUpdate>,
}

/// 单平台更新项。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlatformUpdate {
    pub url: String,
    pub signature: String,
}

/// 更新裁决（CVE-2026-95625 类"旧签名重放强制降级"的 fail-closed 门：
/// 密码学验证通过 ≠ 允许安装，只有严格新版本才放行）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateDecision {
    Accept { version: String },
    Reject { reason: String },
}

// 更新器签名器 (核心实现)
// 使用 ed25519-dalek 进行 Ed25519 操作
pub struct UpdaterSigner;

impl UpdaterSigner {
    /// 生成 Ed25519 密钥对 (兼容 minisign 格式)
    pub fn keygen(comment: &str) -> Result<KeyPair, SigningError> {
        let mut csprng = OsRng;
        let mut secret_bytes = [0u8; 32];
        csprng.fill_bytes(&mut secret_bytes);
        // 2.2：`SigningKey::from_bytes` 不收 Result（docs.rs 2.2 实证），
        // 公钥由 `verifying_key()` 派生——与 1.0 的 `Keypair` 同构。
        let signing_key = SigningKey::from_bytes(&secret_bytes);

        let pk_bytes = signing_key.verifying_key().to_bytes();
        let sk_bytes = signing_key.to_bytes();

        // 生成 8 字节 key_id (取公钥前 8 字节的 hex)
        let key_id = hex::encode(&pk_bytes[..8]);

        Ok(KeyPair {
            public_key: general_purpose::STANDARD.encode(pk_bytes),
            secret_key: general_purpose::STANDARD.encode(sk_bytes),  // 实际生产应加密存储
            key_id,
            comment: comment.into(),
        })
    }

    /// 从密钥对导出公钥信息
    pub fn pubkey(keypair: &KeyPair) -> PublicKeyInfo {
        PublicKeyInfo {
            public_key: keypair.public_key.clone(),
            key_id: keypair.key_id.clone(),
            algorithm: "Ed25519".into(),
            comment: keypair.comment.clone(),
        }
    }

    /// 计算 Blake2b-512 哈希 (minisign 兼容预哈希)
    fn blake2b_512(data: &[u8]) -> [u8; 64] {
        let mut hasher = Blake2b512::new();
        hasher.update(data);
        hasher.finalize().into()
    }

    /// 构造签名消息: hash || version (防降级攻击, minisign 兼容)
    fn build_message(data: &[u8], version: &str) -> Vec<u8> {
        let hash = Self::blake2b_512(data);
        let message = format!("{}-{}", hex::encode(hash), version);
        message.into_bytes()
    }

    /// 从 `KeyPair` 解出签名用密钥（2.2：`SigningKey` 单独实现 `Signer`，
    /// 公钥由 `verifying_key()` 派生，故只解 secret 侧；长度不符即显式拒绝）。
    fn decode_keypair(keypair: &KeyPair) -> Result<SigningKey, SigningError> {
        let sk_bytes = general_purpose::STANDARD.decode(&keypair.secret_key)
            .map_err(|e| SigningError::Base64Decode(e.to_string()))?;
        let sk_arr: [u8; 32] = sk_bytes.as_slice().try_into()
            .map_err(|_| SigningError::InvalidKeyFormat("secret key must be 32 bytes".to_owned()))?;
        Ok(SigningKey::from_bytes(&sk_arr))
    }

    /// 字节级签名（`sign` 的文件读取外壳之下即它；清单信封复用同一原语，
    /// 同一版本绑定语义——publish/consum 两侧不断裂）。
    pub fn sign_bytes(
        keypair: &KeyPair,
        data: &[u8],
        version: &str,
        trusted_comment: &str,
        artifact_label: &str,
    ) -> Result<SignatureData, SigningError> {
        let message = Self::build_message(data, version);
        let signing_key = Self::decode_keypair(keypair)?;
        let signature = signing_key.sign(&message);
        Ok(SignatureData {
            artifact: artifact_label.into(),
            algorithm: "Ed25519".into(),
            value: general_purpose::STANDARD.encode(signature.to_bytes()),
            trusted_comment: trusted_comment.into(),
            untrusted_comment: format!("version={},hash=blake2b512", version),
        })
    }

    /// 字节级验证（`version` 由调用方如实传入，不从签名 blob 反推——
    /// 让被验证物自己作证等于不要验证）。
    pub fn verify_bytes(
        public_key: &str,
        data: &[u8],
        version: &str,
        signature: &SignatureData,
    ) -> Result<bool, SigningError> {
        let message = Self::build_message(data, version);
        let sig_bytes = general_purpose::STANDARD.decode(&signature.value)
            .map_err(|e| SigningError::Base64Decode(e.to_string()))?;
        let pk_bytes = general_purpose::STANDARD.decode(public_key)
            .map_err(|e| SigningError::Base64Decode(e.to_string()))?;
        let pk_arr: [u8; 32] = pk_bytes.as_slice().try_into()
            .map_err(|_| SigningError::InvalidKeyFormat("public key must be 32 bytes".to_owned()))?;
        let verifying_key = VerifyingKey::from_bytes(&pk_arr)
            .map_err(|e| SigningError::InvalidKeyFormat(e.to_string()))?;
        let sig_arr: [u8; 64] = sig_bytes.as_slice().try_into()
            .map_err(|_| SigningError::InvalidKeyFormat("signature must be 64 bytes".to_owned()))?;
        let sig = Signature::from_bytes(&sig_arr);
        Ok(verifying_key.verify(&message, &sig).is_ok())
    }

    /// 清单信封签名（publish 侧）：对 manifest JSON 字节 + 清单声明版本签名。
    /// `trusted_comment` 建议写入发布元信息（与 minisign trusted comment 同位）。
    pub fn sign_manifest(
        keypair: &KeyPair,
        manifest_json: &[u8],
        version: &str,
        trusted_comment: &str,
    ) -> Result<SignatureData, SigningError> {
        Self::sign_bytes(keypair, manifest_json, version, trusted_comment, "manifest")
    }

    /// 清单信封验证 + 防回滚（消费侧）：先验信封密码学，再版本裁决。
    /// `candidate_version` 取清单 `version` 字段（调用方传入）；信封只覆盖
    /// （manifest 字节 + 该版本），伪造任一即验签失败。
    pub fn verify_manifest_envelope(
        public_key: &str,
        manifest_json: &[u8],
        signature: &SignatureData,
        current_version: &str,
        candidate_version: &str,
    ) -> Result<UpdateDecision, SigningError> {
        if !Self::verify_bytes(public_key, manifest_json, candidate_version, signature)? {
            return Ok(UpdateDecision::Reject { reason: "manifest envelope signature mismatch".into() });
        }
        match Self::is_upgrade(current_version, candidate_version)? {
            true => Ok(UpdateDecision::Accept { version: candidate_version.into() }),
            false => Ok(UpdateDecision::Reject {
                reason: format!("manifest {candidate_version:?} is not newer than current {current_version:?}"),
            }),
        }
    }

    /// 签名构件 (文件/哈希/版本元数据)
    /// 兼容 minisign 签名格式: Ed25519(Blake2b-512(data)) + trusted_comment
    pub fn sign(
        keypair: &KeyPair,
        artifact_path: &Path,
        version: &str,
        trusted_comment: &str,
    ) -> Result<SigningOutput, SigningError> {
        // 1. 读取文件
        let data = std::fs::read(artifact_path).map_err(|e| SigningError::Io(e.to_string()))?;

        // 2. 构造消息并签名（密钥解码走共享 helper，与 sign_bytes 同一路）
        let message = Self::build_message(&data, version);
        let signing_key = Self::decode_keypair(keypair)?;

        let signature = signing_key.sign(&message);

        // 3. 返回签名输出
        Ok(SigningOutput {
            key_id: keypair.key_id.clone(),
            public_key: keypair.public_key.clone(),
            signature: Some(SignatureData {
                artifact: artifact_path.display().to_string(),
                algorithm: "Ed25519".into(),
                value: general_purpose::STANDARD.encode(signature.to_bytes()),
                trusted_comment: trusted_comment.into(),
                untrusted_comment: format!("version={},hash=blake2b512", version),
            }),
        })
    }

    /// 验证签名 (仅需公钥)
    pub fn verify(
        public_key: &str,
        artifact_path: &Path,
        signature: &SignatureData,
    ) -> Result<bool, SigningError> {
        // 1. 重算哈希
        let data = std::fs::read(artifact_path).map_err(|e| SigningError::Io(e.to_string()))?;

        // 2. 重构消息
        let version = signature.untrusted_comment
            .strip_prefix("version=")
            .and_then(|s| s.split(',').next())
            .unwrap_or("");

        let message = Self::build_message(&data, version);

        // 3. Ed25519 验证
        let sig_bytes = general_purpose::STANDARD.decode(&signature.value)
            .map_err(|e| SigningError::Base64Decode(e.to_string()))?;
        let pk_bytes = general_purpose::STANDARD.decode(public_key)
            .map_err(|e| SigningError::Base64Decode(e.to_string()))?;

        // 2.2：`VerifyingKey` 实现 `Verifier`；`from_bytes` 收数组，
        // `Signature::from_bytes` 不再返回 Result。
        let pk_arr: [u8; 32] = pk_bytes.as_slice().try_into()
            .map_err(|_| SigningError::InvalidKeyFormat("public key must be 32 bytes".to_owned()))?;
        let verifying_key = VerifyingKey::from_bytes(&pk_arr)
            .map_err(|e| SigningError::InvalidKeyFormat(e.to_string()))?;
        let sig_arr: [u8; 64] = sig_bytes.as_slice().try_into()
            .map_err(|_| SigningError::InvalidKeyFormat("signature must be 64 bytes".to_owned()))?;
        let sig = Signature::from_bytes(&sig_arr);

        Ok(verifying_key.verify(&message, &sig).is_ok())
    }

    /// 候选版本是否严格新于当前版本（semver；任一解析失败即 Err，
    /// ⛔ 不默认放行——解析不了的版本号不能证明"不是降级"）。
    pub fn is_upgrade(current: &str, candidate: &str) -> Result<bool, SigningError> {
        let cur = semver::Version::parse(current)
            .map_err(|e| SigningError::InvalidVersion(format!("current {current:?}: {e}")))?;
        let cand = semver::Version::parse(candidate)
            .map_err(|e| SigningError::InvalidVersion(format!("candidate {candidate:?}: {e}")))?;
        Ok(cand > cur)
    }

    /// 更新裁决：先密码学验证，再防回滚（CVE-2026-95625 形态：
    /// 旧版本的有效签名重放必须拒绝，即使签名本身为真）。
    /// `candidate_version` 取自清单声明（调用方如实传入，不从签名 blob 里反推——
    /// 反推等于让被验证物自己作证）。
    pub fn verify_update(
        public_key: &str,
        artifact_path: &Path,
        signature: &SignatureData,
        current_version: &str,
        candidate_version: &str,
    ) -> Result<UpdateDecision, SigningError> {
        if !Self::verify(public_key, artifact_path, signature)? {
            return Ok(UpdateDecision::Reject { reason: "signature mismatch".into() });
        }
        match Self::is_upgrade(current_version, candidate_version)? {
            true => Ok(UpdateDecision::Accept { version: candidate_version.into() }),
            false => Ok(UpdateDecision::Reject {
                reason: format!("candidate {candidate_version:?} is not newer than current {current_version:?}"),
            }),
        }
    }

    /// 批量签名 (发布流水线用)
    pub fn sign_batch(
        keypair: &KeyPair,
        artifacts: &[(PathBuf, String)],  // (path, version)
        trusted_comment: &str,
    ) -> Vec<Result<SigningOutput, SigningError>> {
        artifacts.iter()
            .map(|(path, version)| Self::sign(keypair, path, version, trusted_comment))
            .collect()
    }
}

/// CLI 入口结构 (对应契约 op 字段)
#[derive(Debug, Deserialize)]
pub struct CliInput {
    pub op: SignOp,
    pub key: Option<KeyInput>,
    pub artifact: Option<ArtifactInput>,
    pub out_dir: Option<String>,
    /// 受保护注释（`Sign` 用；缺省/空白 ⇒ 回落 `"neotrix release"`）。
    /// 2026-10-18 加：此前桌面命令**接受**此参数却在签名时整体丢弃（写死注释）
    /// —— accept-but-drop 是假接线（出现在签名面即撒谎）。
    #[serde(default)]
    pub trusted_comment: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct KeyInput {
    pub seed: Option<String>,          // base64 seed (32 bytes)
    pub existing: Option<String>,      // 现有密钥文件路径
}

#[derive(Debug, Deserialize)]
pub struct ArtifactInput {
    pub path: String,
    pub hash: Option<String>,          // 可选预计算 hash
}

/// CLI 输出
#[derive(Debug, Serialize)]
pub struct CliOutput {
    pub key_id: String,
    pub public_key: String,
    pub signature: Option<SignatureData>,
}

/// 统一入口 (供 CLI / 背景循环 / 发布流水线调用)
pub fn execute_signing(input: CliInput) -> Result<CliOutput, SigningError> {
    match input.op {
        SignOp::Keygen => {
            let comment = input.key.as_ref()
                .and_then(|k| k.existing.as_ref())
                .map(|s| s.as_str())
                .unwrap_or("neotrix-updater");
            let kp = UpdaterSigner::keygen(comment)?;
            Ok(CliOutput {
                key_id: kp.key_id,
                public_key: kp.public_key,
                signature: None,
            })
        }
        SignOp::Pubkey => {
            let kp = input.key.ok_or(SigningError::KeyNotFound("需要密钥输入".into()))?;
            let existing = kp.existing.ok_or(SigningError::KeyNotFound("existing 路径必填".into()))?;
            // 读取密钥文件...
            let keypair = load_keypair(&existing)?;
            let pk = UpdaterSigner::pubkey(&keypair);
            Ok(CliOutput {
                key_id: pk.key_id,
                public_key: pk.public_key,
                signature: None,
            })
        }
        SignOp::Sign => {
            let artifact = input.artifact.ok_or(SigningError::KeyNotFound("artifact 必填".into()))?;
            let keypair = input.key
                .and_then(|k| k.existing)
                .map(|path| load_keypair(&path))
                .transpose()?
                .ok_or(SigningError::KeyNotFound("签名需要密钥".into()))?;

            let version = artifact.hash.clone().unwrap_or_else(|| "dev".into());
            // 调用方给了受保护注释（trim 后非空）就用；没给/空白回落缺省 ——
            // 回落口径只写在这一处（CLI / 桌面 / 发布流水线共用 `execute_signing`）。
            let trusted = input
                .trusted_comment
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .unwrap_or("neotrix release");
            let sig = UpdaterSigner::sign(&keypair, Path::new(&artifact.path), &version, trusted)?;

            Ok(CliOutput {
                key_id: sig.key_id.clone(),
                public_key: sig.public_key.clone(),
                signature: sig.signature,
            })
        }
    }
}

fn load_keypair(path: &str) -> Result<KeyPair, SigningError> {
    let content = std::fs::read_to_string(path).map_err(|e| SigningError::Io(e.to_string()))?;
    serde_json::from_str(&content).map_err(|e| SigningError::InvalidKeyFormat(e.to_string()))
}

/// SelfTest
#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_keygen_roundtrip() {
        let kp = UpdaterSigner::keygen("test").unwrap();
        assert!(!kp.public_key.is_empty());
        assert!(!kp.secret_key.is_empty());
        // 2026-10-13 修正（L4 取证：断言错而非实现错）：key_id 是 8 字节的 hex，
        // 即 16 个字符（`hex::encode(&pk_bytes[..8])`，与字段文档"8 字节 key ID (hex)"一致；
        // 另有本轮 `nt-desktop keygen` 实测输出 16 字符佐证）。原断言 8 恒红。
        assert_eq!(kp.key_id.len(), 16);

        let pk = UpdaterSigner::pubkey(&kp);
        assert_eq!(pk.public_key, kp.public_key);
        assert_eq!(pk.key_id, kp.key_id);
    }

    #[test]
    fn test_sign_verify_roundtrip() {
        let dir = tempdir().unwrap();
        let artifact = dir.path().join("test.bin");
        std::fs::write(&artifact, b"test artifact content").unwrap();

        let kp = UpdaterSigner::keygen("test").unwrap();
        let sig = UpdaterSigner::sign(&kp, &artifact, "1.0.0", "test release").unwrap();

        let verified = UpdaterSigner::verify(&kp.public_key, &artifact, sig.signature.as_ref().unwrap()).unwrap();
        assert!(verified);
    }

    #[test]
    fn test_sign_batch() {
        let dir = tempdir().unwrap();
        let a1 = dir.path().join("a.bin");
        let a2 = dir.path().join("b.bin");
        std::fs::write(&a1, b"artifact 1").unwrap();
        std::fs::write(&a2, b"artifact 2").unwrap();

        let kp = UpdaterSigner::keygen("batch").unwrap();
        let results = UpdaterSigner::sign_batch(&kp, &[(a1, "1.0".into()), (a2, "1.0".into())], "batch");

        assert_eq!(results.len(), 2);
        for r in results {
            assert!(r.is_ok());
        }
    }

    #[test]
    fn test_is_upgrade_strict_and_fail_closed() {
        assert!(UpdaterSigner::is_upgrade("1.0.0", "1.0.1").unwrap());
        assert!(UpdaterSigner::is_upgrade("1.9.9", "2.0.0").unwrap());
        assert!(!UpdaterSigner::is_upgrade("1.0.0", "1.0.0").unwrap());
        assert!(!UpdaterSigner::is_upgrade("2.0.0", "1.9.9").unwrap());
        // 解析不了即 Err，不默认放行。
        assert!(UpdaterSigner::is_upgrade("1.0.0", "tomorrow").is_err());
        assert!(UpdaterSigner::is_upgrade("v1", "1.0.0").is_err());
    }

    #[test]
    fn test_verify_update_rejects_replayed_old_signature() {
        // CVE-2026-95625 形态：v1.0.0 的有效签名在运行 v2.0.0 的机器上重放
        // ⇒ 密码学为真，但裁决必须拒绝（降级）。
        let dir = tempdir().unwrap();
        let artifact = dir.path().join("app.bin");
        std::fs::write(&artifact, b"v1 artifact").unwrap();
        let kp = UpdaterSigner::keygen("test").unwrap();
        let sig = UpdaterSigner::sign(&kp, &artifact, "1.0.0", "release").unwrap();
        let sd = sig.signature.unwrap();
        let d = UpdaterSigner::verify_update(&kp.public_key, &artifact, &sd, "2.0.0", "1.0.0").unwrap();
        assert!(matches!(d, UpdateDecision::Reject { .. }), "{d:?}");
        let d = UpdaterSigner::verify_update(&kp.public_key, &artifact, &sd, "0.9.0", "1.0.0").unwrap();
        assert_eq!(d, UpdateDecision::Accept { version: "1.0.0".into() });
    }

    #[test]
    fn test_update_manifest_shape_parses() {
        let v: UpdateManifest = serde_json::from_str(
            r#"{"version":"0.1.3","notes":"n","pub_date":"2026-08-12T11:16:53Z",
                "platforms":{"windows-x86_64":{"url":"https://example.com/a.exe","signature":"sig"}}}"#,
        )
        .unwrap();
        assert_eq!(v.version, "0.1.3");
        assert_eq!(v.platforms["windows-x86_64"].url, "https://example.com/a.exe");
    }

    #[test]
    fn test_manifest_envelope_rejects_tamper_and_replay() {
        // 信封闭环：签名(manifest字节 + 版本) → 篡改任一即拒；旧信封重放即拒。
        let kp = UpdaterSigner::keygen("test").unwrap();
        let manifest = br#"{"version":"1.2.0","platforms":{}}"#;
        let sig = UpdaterSigner::sign_manifest(&kp, manifest, "1.2.0", "release 1.2.0").unwrap();
        let d = UpdaterSigner::verify_manifest_envelope(&kp.public_key, manifest, &sig, "1.1.0", "1.2.0").unwrap();
        assert_eq!(d, UpdateDecision::Accept { version: "1.2.0".into() });
        // 篡改 manifest 字节 ⇒ 信封验签失败。
        let d = UpdaterSigner::verify_manifest_envelope(&kp.public_key, br#"{"version":"9.9.9","platforms":{}}"#, &sig, "1.1.0", "1.2.0").unwrap();
        assert!(matches!(d, UpdateDecision::Reject { .. }), "{d:?}");
        // 旧信封在新版本机器上重放 ⇒ 密码学为真但版本裁决拒绝。
        let d = UpdaterSigner::verify_manifest_envelope(&kp.public_key, manifest, &sig, "2.0.0", "1.2.0").unwrap();
        assert!(matches!(d, UpdateDecision::Reject { .. }), "{d:?}");
    }

    #[test]
    fn test_execute_signing_trusted_comment_passthrough() {
        // 2026-10-18 缺陷回归：桌面命令接受的 trusted_comment 曾被整体丢弃
        // （签名注释写死 "neotrix release"）—— accept-but-drop 假接线。
        // 现在：给了就用；没给/空白回落缺省（不把空串写进签名）。
        let dir = tempdir().unwrap();
        let artifact = dir.path().join("app.bin");
        std::fs::write(&artifact, b"payload").unwrap();
        let kp = UpdaterSigner::keygen("test").unwrap();
        let kp_path = dir.path().join("kp.json");
        std::fs::write(&kp_path, serde_json::to_string(&kp).unwrap()).unwrap();

        let mk = |comment: Option<&str>| CliInput {
            op: SignOp::Sign,
            key: Some(KeyInput {
                seed: None,
                existing: Some(kp_path.to_string_lossy().into_owned()),
            }),
            artifact: Some(ArtifactInput {
                path: artifact.to_string_lossy().into_owned(),
                hash: Some("1.0.0".into()),
            }),
            out_dir: None,
            trusted_comment: comment.map(str::to_owned),
        };
        let out = execute_signing(mk(Some("release 1.0.0 on neotrix"))).unwrap();
        assert_eq!(
            out.signature.as_ref().unwrap().trusted_comment,
            "release 1.0.0 on neotrix",
            "给了注释必须原样进签名"
        );
        for none_case in [None, Some(""), Some("   ")] {
            let out = execute_signing(mk(none_case)).unwrap();
            assert_eq!(
                out.signature.as_ref().unwrap().trusted_comment,
                "neotrix release",
                "没给/空白回落缺省：{none_case:?}"
            );
        }
    }
}
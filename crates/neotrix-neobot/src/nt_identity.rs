//! `nt_identity` —— neobot 自身身份编码 + 分发确权 + 中继互认（D-c）。
//!
//! 用户裁定（2026-10-13）：每台 neobot 以**自身编码为唯一身份**，本机身份权限最大；
//! 对外分发：接收方可自主安装，**无主动分发权**；分发自动生成委托凭证；
//! 默认中继互认（质询-应答验身份，中继带环路 guard + 审计）。
//!
//! ## 为什么是 Ed25519 身份对而不是沿用更新签名 key
//!
//! `updater_signing` 的 key 是**发布者**的（签构件）；本模块的 key 是**每台机器**的
//! （签委托 + 应答质询）。两把 key 丢一把只塌一侧 —— 共用一把等于把“能发版”和
//! “能认人”绑成单点故障。算法同选 Ed25519（`ed25519-dalek 1.0`，与 core 同版本，
//! 零新增下载），`key_id` 取公钥前 8 字节 hex（与更新器 `key_id` 同律，不另立口径）。
//!
//! ## ⛔ 安全纪律
//!
//! 1. 私钥不出内存：`NeobotIdentity` 无 `Serialize`，错误串里永不出现密钥材料
//!    （公钥是公开的，但错误只点名**字段**不复述值 —— 与 `nt_dsh_capability` 同律）。
//! 2. 委托深度恒为 1：`verify` 把 `recipient` 绑定到**本机身份**，替他人代持的凭证
//!    在本机验不过 —— “不可转授”不是文档，是 `==`。
//! 3. 未知 scope 一律拒绝（forward-closed 反方向：新 scope 老验证拒，安全侧倒）。
//! 4. 中继去重表有界（默认 1024，与 mygo `maxClosedEarly` 同数，不另立），满则逐出最老，
//!    永不增长；环路包返回“见过”，调用方丢弃。
//! 5. 时间由调用方注入（`now_ms`），测试不碰时钟；`ttl_secs == 0` 即非法（永不过期
//!    的委托不存在）。

use std::collections::VecDeque;

use ed25519_dalek::{Keypair, PublicKey, SecretKey, Signature, Signer, Verifier};
use rand::rngs::OsRng;
use rand::RngCore;

use crate::nt_error::NtBotError;

/// 身份编码前缀；改前缀即换信任域（旧编码全失效，显式不断链）。
pub const IDENTITY_PREFIX: &str = "nb1";
/// 中继去重表默认容量（有界，见纪律 4）。
pub const RELAY_SEEN_CAP: usize = 1024;
/// 委托签名域分隔；改格式即换域（老凭证全失效，显式不断链）。
const DELEGATION_DOMAIN: &str = "v1";

/// 本机身份（私钥持有者）。⛔ 无 `Serialize`（纪律 1）。
pub struct NeobotIdentity {
    keypair: Keypair,
}

impl NeobotIdentity {
    /// 生成新身份（`OsRng` 取 32 字节熵 → `SecretKey::from_bytes`；
    /// 不用 `Keypair::generate`，它绑死 rand_core 0.5，与本仓 rand 0.8 不兼容）。
    pub fn generate() -> Result<Self, NtBotError> {
        let mut secret_bytes = [0u8; 32];
        OsRng.fill_bytes(&mut secret_bytes);
        let secret = SecretKey::from_bytes(&secret_bytes)
            .map_err(|_| NtBotError::Io("neobot identity: OS entropy failure".to_owned()))?;
        Ok(Self {
            keypair: Keypair {
                public: (&secret).into(),
                secret,
            },
        })
    }

    /// 公钥 key-id（前 8 字节 hex）。
    pub fn key_id(&self) -> String {
        key_id_of(&self.keypair.public)
    }

    /// 公开身份编码 `nb1:<base64pub>:<keyid>`（可贴、可传、不可伪造）。
    pub fn public_encoding(&self) -> String {
        encode_identity(&self.keypair.public)
    }

    /// 签名任意字节（质询应答 / 委托签发共用；1.0 里 `Keypair: Signer`，与 core 同路）。
    pub fn sign(&self, message: &[u8]) -> Vec<u8> {
        self.keypair.sign(message).to_bytes().to_vec()
    }
}

fn key_id_of(public: &PublicKey) -> String {
    public
        .as_bytes()
        .iter()
        .take(8)
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn encode_identity(public: &PublicKey) -> String {
    use base64::Engine as _;
    let b64 = base64::engine::general_purpose::STANDARD.encode(public.as_bytes());
    format!("{IDENTITY_PREFIX}:{b64}:{}", key_id_of(public))
}

/// 解析身份编码 → 公钥。形状错、base64 错、长度错、key-id 对不上，一律显式拒绝。
pub fn parse_identity_encoding(raw: &str) -> Result<PublicKey, NtBotError> {
    let mut parts = raw.trim().split(':');
    let prefix = parts.next().unwrap_or("");
    let b64 = parts.next().unwrap_or("");
    let key_id = parts.next().unwrap_or("");
    if parts.next().is_some() || prefix != IDENTITY_PREFIX || b64.is_empty() || key_id.is_empty() {
        return Err(NtBotError::Invalid(
            "neobot identity encoding must be nb1:<base64pub>:<keyid>".to_owned(),
        ));
    }
    use base64::Engine as _;
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(b64)
        .map_err(|_| NtBotError::Invalid("neobot identity public key is not base64".to_owned()))?;
    if bytes.len() != 32 {
        return Err(NtBotError::Invalid(
            "neobot identity public key must be 32 bytes".to_owned(),
        ));
    }
    let mut raw32 = [0u8; 32];
    raw32.copy_from_slice(&bytes);
    let public =
        PublicKey::from_bytes(&raw32).map_err(|_| NtBotError::Invalid("bad ed25519 public key".to_owned()))?;
    if key_id_of(&public) != key_id {
        return Err(NtBotError::Invalid("neobot identity key-id mismatch".to_owned()));
    }
    Ok(public)
}

/// 委托范围。**唯一变体**：可装不可转授（纪律 2）；加变体须同步改 `verify`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DelegationScope {
    InstallOnly,
}

impl DelegationScope {
    fn as_str(self) -> &'static str {
        match self {
            DelegationScope::InstallOnly => "install-only",
        }
    }

    fn parse(raw: &str) -> Result<Self, NtBotError> {
        match raw {
            "install-only" => Ok(DelegationScope::InstallOnly),
            _ => Err(NtBotError::Invalid("unknown delegation scope".to_owned())),
        }
    }
}

/// 分发委托凭证（可序列化传输；**验证绑定本机**，代持无效）。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct Delegation {
    pub plugin: String,
    pub version: String,
    pub recipient: String,
    pub scope: String,
    pub issued_at_ms: u64,
    pub expires_at_ms: u64,
    pub nonce_b64: String,
    pub owner_sig_b64: String,
}

fn delegation_bytes(
    plugin: &str,
    version: &str,
    recipient: &str,
    scope: &str,
    issued_at_ms: u64,
    expires_at_ms: u64,
    nonce_b64: &str,
) -> Vec<u8> {
    format!("{DELEGATION_DOMAIN}|{plugin}|{version}|{recipient}|{scope}|{issued_at_ms}|{expires_at_ms}|{nonce_b64}")
        .into_bytes()
}

/// 分发：owner 为某插件的某版本给某身份签发委托。nonce 自动生成（免手工管 key）。
pub fn issue_delegation(
    owner: &NeobotIdentity,
    plugin: &str,
    version: &str,
    recipient_encoding: &str,
    ttl_secs: u64,
    now_ms: u64,
) -> Result<Delegation, NtBotError> {
    if plugin.trim().is_empty() {
        return Err(NtBotError::Invalid("delegation plugin must not be empty".to_owned()));
    }
    if ttl_secs == 0 {
        return Err(NtBotError::Invalid("delegation ttl must be positive".to_owned()));
    }
    // 接收方形状先验：给非法编码签发凭证等于制造永远验不过的垃圾。
    parse_identity_encoding(recipient_encoding)?;
    let mut nonce = [0u8; 16];
    OsRng.fill_bytes(&mut nonce);
    use base64::Engine as _;
    let nonce_b64 = base64::engine::general_purpose::STANDARD.encode(nonce);
    let scope = DelegationScope::InstallOnly.as_str();
    let expires_at_ms = now_ms.saturating_add(ttl_secs.saturating_mul(1000));
    let bytes = delegation_bytes(plugin, version, recipient_encoding, scope, now_ms, expires_at_ms, &nonce_b64);
    let sig = owner.sign(&bytes);
    let owner_sig_b64 = base64::engine::general_purpose::STANDARD.encode(sig);
    Ok(Delegation {
        plugin: plugin.to_owned(),
        version: version.to_owned(),
        recipient: recipient_encoding.to_owned(),
        scope: scope.to_owned(),
        issued_at_ms: now_ms,
        expires_at_ms,
        nonce_b64,
        owner_sig_b64,
    })
}

/// 验证委托：发行方签名 + 接收方绑定本机 + 未过期 + 已知 scope，四条全过才行。
pub fn verify_delegation(
    delegation: &Delegation,
    publisher_encoding: &str,
    local_encoding: &str,
    now_ms: u64,
) -> Result<(), NtBotError> {
    let publisher = parse_identity_encoding(publisher_encoding)?;
    DelegationScope::parse(&delegation.scope)?;
    if delegation.recipient != local_encoding {
        // 纪律 2：替他人代持的凭证在本机验不过 —— “不可转授”是 `==`，不是文档。
        return Err(NtBotError::Denied {
            rule: "delegation-not-issued-to-self".to_owned(),
            reason: "delegation recipient is not this identity".to_owned(),
        });
    }
    if now_ms > delegation.expires_at_ms {
        return Err(NtBotError::Denied {
            rule: "delegation-expired".to_owned(),
            reason: "delegation is past expiry".to_owned(),
        });
    }
    use base64::Engine as _;
    let sig_bytes = base64::engine::general_purpose::STANDARD
        .decode(&delegation.owner_sig_b64)
        .map_err(|_| NtBotError::Invalid("delegation signature is not base64".to_owned()))?;
    let sig = Signature::from_bytes(&sig_bytes)
        .map_err(|_| NtBotError::Invalid("bad delegation signature".to_owned()))?;
    let bytes = delegation_bytes(
        &delegation.plugin,
        &delegation.version,
        &delegation.recipient,
        &delegation.scope,
        delegation.issued_at_ms,
        delegation.expires_at_ms,
        &delegation.nonce_b64,
    );
    publisher.verify(&bytes, &sig).map_err(|_| NtBotError::Denied {
        rule: "delegation-bad-signature".to_owned(),
        reason: "delegation was not signed by the publisher".to_owned(),
    })
}

/// 中继互认：质询（32 字节随机）→ 对方用身份签名 → 本地用对方编码验签。
pub fn new_challenge() -> [u8; 32] {
    let mut challenge = [0u8; 32];
    OsRng.fill_bytes(&mut challenge);
    challenge
}

pub fn verify_answer(
    claimant_encoding: &str,
    challenge: &[u8; 32],
    answer_sig: &[u8],
) -> Result<(), NtBotError> {
    let public = parse_identity_encoding(claimant_encoding)?;
    let sig = Signature::from_bytes(answer_sig)
        .map_err(|_| NtBotError::Invalid("bad challenge answer".to_owned()))?;
    public.verify(challenge, &sig).map_err(|_| NtBotError::Denied {
        rule: "identity-challenge-failed".to_owned(),
        reason: "claimant does not hold the identity key".to_owned(),
    })
}

/// 中继去重表（有界环路 guard）。`check` 返回 true = 见过（调用方丢弃）。
#[derive(Debug, Default)]
pub struct RelaySeen {
    cap: usize,
    order: VecDeque<[u8; 16]>,
    set: std::collections::HashSet<[u8; 16]>,
}

impl RelaySeen {
    pub fn new() -> Self {
        Self {
            cap: RELAY_SEEN_CAP,
            order: VecDeque::new(),
            set: std::collections::HashSet::new(),
        }
    }

    pub fn check(&mut self, id: [u8; 16]) -> bool {
        if self.set.contains(&id) {
            return true;
        }
        if self.order.len() >= self.cap.max(1) {
            if let Some(old) = self.order.pop_front() {
                self.set.remove(&old);
            }
        }
        self.order.push_back(id);
        self.set.insert(id);
        false
    }

    /// 仅供测试：当前驻留数（永不超过 cap）。
    #[cfg(test)]
    fn len(&self) -> usize {
        self.set.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generated_encoding_roundtrips() {
        let id = NeobotIdentity::generate().expect("test identity");
        let enc = id.public_encoding();
        assert!(enc.starts_with("nb1:"), "{enc}");
        let back = parse_identity_encoding(&enc).expect("自家编码必须合法");
        assert_eq!(back.as_bytes(), id.keypair.public.as_bytes());
    }

    #[test]
    fn malformed_encodings_rejected_without_panic() {
        for bad in [
            "",
            "nb0:abc:def",
            "nb1:only-two",
            "nb1:!!!not-base64!!!:deadbeef",
            "nb1:YWJj:deadbeef",
            "nb1:AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA:0000000000000000",
        ] {
            assert!(parse_identity_encoding(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn issue_verify_roundtrip() {
        let owner = NeobotIdentity::generate().expect("test identity");
        let guest = NeobotIdentity::generate().expect("test identity");
        let del = issue_delegation(&owner, "demo-plugin", "1.2.0", &guest.public_encoding(), 3600, 1_000_000)
            .expect("签发必须成功");
        verify_delegation(&del, &owner.public_encoding(), &guest.public_encoding(), 1_000_001)
            .expect("自发自验必须过");
    }

    #[test]
    fn transfer_attempt_rejected() {
        // 凭证是签发给 guest 的；mallory 拿着它来本机（mallory 身份）验 —— 必须红。
        // 这就是“无主动分发权”的执行形态：代持/转交在 verify 处死。
        let owner = NeobotIdentity::generate().expect("test identity");
        let guest = NeobotIdentity::generate().expect("test identity");
        let mallory = NeobotIdentity::generate().expect("test identity");
        let del = issue_delegation(&owner, "demo-plugin", "1.2.0", &guest.public_encoding(), 3600, 1_000_000)
            .expect("签发必须成功");
        let err = verify_delegation(&del, &owner.public_encoding(), &mallory.public_encoding(), 1_000_001)
            .expect_err("转交他人必须拒绝");
        assert!(err.to_string().contains("not-issued-to-self"), "{err:?}");
    }

    #[test]
    fn expired_and_tampered_rejected() {
        let owner = NeobotIdentity::generate().expect("test identity");
        let guest = NeobotIdentity::generate().expect("test identity");
        let del = issue_delegation(&owner, "demo-plugin", "1.2.0", &guest.public_encoding(), 10, 1_000_000)
            .expect("签发必须成功");
        let err = verify_delegation(&del, &owner.public_encoding(), &guest.public_encoding(), 1_000_000 + 10_001)
            .expect_err("过期必须拒绝");
        assert!(err.to_string().contains("expired"), "{err:?}");
        let mut forged = del.clone();
        forged.plugin = "evil-plugin".to_owned();
        let err = verify_delegation(&forged, &owner.public_encoding(), &guest.public_encoding(), 1_000_001)
            .expect_err("篡改插件名必须签名失效");
        assert!(err.to_string().contains("bad-signature"), "{err:?}");
    }

    #[test]
    fn zero_ttl_and_empty_plugin_rejected() {
        let owner = NeobotIdentity::generate().expect("test identity");
        let guest = NeobotIdentity::generate().expect("test identity");
        assert!(issue_delegation(&owner, "p", "1.0.0", &guest.public_encoding(), 0, 1).is_err());
        assert!(issue_delegation(&owner, "", "1.0.0", &guest.public_encoding(), 10, 1).is_err());
        assert!(issue_delegation(&owner, "p", "1.0.0", "nb1:bad:bad", 10, 1).is_err());
    }

    #[test]
    fn challenge_answer_binds_key() {
        let id = NeobotIdentity::generate().expect("test identity");
        let other = NeobotIdentity::generate().expect("test identity");
        let chal = new_challenge();
        let ans = id.sign(&chal);
        verify_answer(&id.public_encoding(), &chal, &ans).expect("自答必须过");
        let err = verify_answer(&other.public_encoding(), &chal, &ans)
            .expect_err("拿 A 的签名认 B 必须红");
        assert!(err.to_string().contains("challenge-failed"), "{err:?}");
    }

    #[test]
    fn relay_seen_is_bounded_and_detects_loops() {
        let mut seen = RelaySeen::new();
        assert!(!seen.check([1u8; 16]));
        assert!(seen.check([1u8; 16]));
        for i in 0..(RELAY_SEEN_CAP + 50) {
            let mut id = [0u8; 16];
            id[..8].copy_from_slice(&(i as u64).to_be_bytes());
            seen.check(id);
        }
        assert!(seen.len() <= RELAY_SEEN_CAP, "去重表永不超 cap");
    }
}

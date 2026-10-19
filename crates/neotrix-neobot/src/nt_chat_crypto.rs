//! `nt_chat_crypto` — 聊天级真加密信封（P2-4 方案 A，2026-10-13，用户已裁决）。
//!
//! 建在他窗 `nt_identity`（Ed25519 每机身份，已提交 `79f6d5476`）之上：
//! 身份钥**只签名不加密**（他的"两把 key 丢一把只塌一侧"纪律），本模块独立持有
//! 一把 X25519 设备加密钥，身份签名给它做归属背书。委托体系（仅 `InstallOnly`）
//! 不覆盖聊天 —— 信封直接以 recipient 身份编码寻址，不需要委托 scope。
//!
//! ## 依赖（只加图边，零新增下载）
//! - `x25519-dalek 2`（lock 2.0.1）· `aes-gcm 0.10`（lock 0.10.3）·
//!   `hmac 0.12` + `sha2`（HKDF-SHA256 按 RFC 5869 转录，§测试向量钉死；
//!   若未来 `hkdf` 进 lock，换用它并删转录）· `rand 0.8` / `base64 0.21`（已有）。
//!
//! ## 信封（存储转发友好，接收方不需在线）
//! ```text
//! envelope = eph_pub(32) || seq(u64be) || nonce(12) || ciphertext+tag
//! key = HKDF-SHA256(ikm=ECDH(eph, recipient_static), salt=chat_id, info="neotrix-chat-v1")
//! AAD = len(chat_id)(u16be) || chat_id || seq_be || eph_pub
//! ```
//! ## 纪律（与 `nt_identity` 纪律 1 同律）
//! 1. 缺 recipient 公钥 / 任何篡改 ⇒ `Err`，**绝不降级明文**（fail-closed）。
//! 2. 错误串只报字段名，永不复述密钥/密文字节（解密失败只有一种形状：
//!    "authentication failed"，无 padding oracle 侧信道）。
//! 3. 私钥结构无 `Serialize`；`seq` 单调性由传输/app 层强制，密码学只**绑定**
//!    seq（乱序可检出），不替调用方记状态。

use aes_gcm::{Aes256Gcm, KeyInit, Nonce, aead::{Aead, Payload}};
use base64::Engine as _;
use ed25519_dalek::{Signature, Verifier};
use hmac::{Hmac, Mac};
use rand::{RngCore, rngs::OsRng};
use sha2::Sha256;
use x25519_dalek::{EphemeralSecret, PublicKey as X25519PublicKey, StaticSecret};

use crate::nt_error::NtBotError;
use crate::nt_identity::NeobotIdentity;

/// KDF 域分隔（改 info 即换域，老信封全失效，显式不断链）。
const CHAT_INFO: &[u8] = b"neotrix-chat-v1";
/// 归属背书域分隔（身份签 X25519 公钥时的 domain）。
const BIND_DOMAIN: &str = "neobot-chat-bind-v1";

/// 本机聊天加密钥（X25519 静态设备钥）。⛔ 无 `Serialize`（纪律：私钥不出内存）。
pub struct ChatDeviceKey {
    secret: StaticSecret,
}

impl ChatDeviceKey {
    /// 生成新设备钥（OsRng 32 字节熵）。
    pub fn generate() -> Self {
        Self { secret: StaticSecret::random_from_rng(OsRng) }
    }

    /// 设备公钥 32 字节（可公开、可传输）。
    pub fn public_bytes(&self) -> [u8; 32] {
        X25519PublicKey::from(&self.secret).to_bytes()
    }
}

/// HKDF-SHA256（RFC 5869 转录：Extract + Expand，`out_len ≤ 255*32`）。
/// salt 为空时按 RFC 用 32 个 0x00（与"无 salt"不是一回事，行为有向量为证）。
fn hkdf_sha256(ikm: &[u8], salt: &[u8], info: &[u8], out_len: usize) -> Result<Vec<u8>, NtBotError> {
    let salt_eff: Vec<u8> = if salt.is_empty() { vec![0u8; 32] } else { salt.to_vec() };
    // 全限定消歧：`KeyInit`（aes-gcm 用）与 `hmac::Mac` 都有 `new_from_slice`。
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(&salt_eff)
        .map_err(|_| NtBotError::Invalid("hkdf extract hmac key field".to_owned()))?;
    mac.update(ikm);
    let prk = mac.finalize().into_bytes();
    let mut okm = Vec::with_capacity(out_len);
    let mut t_prev: Vec<u8> = Vec::new();
    let mut counter: u8 = 1;
    while okm.len() < out_len {
        let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(&prk)
            .map_err(|_| NtBotError::Invalid("hkdf expand hmac key field".to_owned()))?;
        mac.update(&t_prev);
        mac.update(info);
        mac.update(&[counter]);
        let t = mac.finalize().into_bytes().to_vec();
        let take = (out_len - okm.len()).min(t.len());
        okm.extend_from_slice(&t[..take]);
        t_prev = t;
        counter = counter.wrapping_add(1);
        if counter == 0 {
            break;
        }
    }
    Ok(okm)
}

/// AAD：`len(chat_id)(u16be) || chat_id || seq_be || eph_pub`。
/// 长度前缀防 `chat_id` 拼接歧义（"ab"+"c" vs "a"+"bc" 是同一字节流 ⇒ 必须定界）。
fn aad_bytes(chat_id: &str, seq: u64, eph_pub: &[u8; 32]) -> Vec<u8> {
    let mut v = Vec::with_capacity(2 + chat_id.len() + 8 + 32);
    v.extend_from_slice(&(chat_id.len() as u16).to_be_bytes());
    v.extend_from_slice(chat_id.as_bytes());
    v.extend_from_slice(&seq.to_be_bytes());
    v.extend_from_slice(eph_pub);
    v
}

/// 聊天信封（全公开字段，无秘密 —— 秘密只在两端内存里）。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ChatEnvelope {
    /// 发送方临时公钥（接收方 ECDH 用）。
    pub eph_pub: [u8; 32],
    /// 发送方序号（AAD 绑定；单调性由传输层强制，此处只保证篡改可检出）。
    pub seq: u64,
    /// 随机 nonce（每次加密新生）。
    pub nonce: [u8; 12],
    /// 密文 + 16B tag。
    pub ciphertext: Vec<u8>,
}

/// 解析对端 X25519 公钥（base64 → 32B；形状错即拒，不猜）。
pub fn parse_x_pub_b64(raw: &str) -> Result<[u8; 32], NtBotError> {
    let bytes = base64::engine::general_purpose::STANDARD
        .decode(raw.trim())
        .map_err(|_| NtBotError::Invalid("chat x25519 public key field is not base64".to_owned()))?;
    if bytes.len() != 32 {
        return Err(NtBotError::Invalid(
            "chat x25519 public key field must be 32 bytes".to_owned(),
        ));
    }
    let mut out = [0u8; 32];
    out.copy_from_slice(&bytes);
    Ok(out)
}

/// 归属背书字节：`neobot-chat-bind-v1|<x-pub-b64>`（身份签名的确切输入）。
pub fn binding_bytes(x_pub_b64: &str) -> Vec<u8> {
    format!("{BIND_DOMAIN}|{x_pub_b64}").into_bytes()
}

/// 身份为某 X25519 公钥背书（用身份钥签名；验签方见 [`verify_binding`]）。
pub fn attest_binding(identity: &NeobotIdentity, x_pub_b64: &str) -> Vec<u8> {
    identity.sign(&binding_bytes(x_pub_b64))
}

/// 验归属背书：身份编码形状错 / base64 错 / 签名错，一律显式拒绝。
/// 额外校验 `x_pub_b64` 本身是合法 32B 公钥 —— 垃圾输入在绑定时就死，
/// 不留到 seal 那边才炸。
pub fn verify_binding(
    identity_encoding: &str,
    x_pub_b64: &str,
    sig: &[u8],
) -> Result<(), NtBotError> {
    let public = crate::nt_identity::parse_identity_encoding(identity_encoding)?;
    let _ = parse_x_pub_b64(x_pub_b64)?;
    let sig_arr: [u8; 64] = sig
        .try_into()
        .map_err(|_| NtBotError::Invalid("chat binding signature field invalid".to_owned()))?;
    let s = Signature::from_bytes(&sig_arr);
    public.verify(&binding_bytes(x_pub_b64), &s).map_err(|_| NtBotError::Denied {
        rule: "chat-bind-bad-signature".to_owned(),
        reason: "x25519 key is not bound to this identity".to_owned(),
    })
}

/// 加密一条聊天消息（发送方视角）。
/// - `recipient_x_pub`：对端设备公钥 32B（经 [`parse_x_pub_b64`] 来）；
/// - `chat_id` 为空 ⇒ 拒（salt/AAD 不能是"缺省值"，那等于所有聊天同钥派生输入）；
/// - 临时钥每次新生 ⇒ 同明文两次加密密文不同（前向保密的第一步；设备钥轮换是第二步，另议）。
pub fn seal(
    recipient_x_pub: &[u8; 32],
    chat_id: &str,
    seq: u64,
    plaintext: &[u8],
) -> Result<ChatEnvelope, NtBotError> {
    if chat_id.is_empty() {
        return Err(NtBotError::Invalid("chat id must not be empty".to_owned()));
    }
    let eph = EphemeralSecret::random_from_rng(OsRng);
    let eph_pub = X25519PublicKey::from(&eph).to_bytes();
    let recip = X25519PublicKey::from(*recipient_x_pub);
    let shared = eph.diffie_hellman(&recip);
    let key_bytes = hkdf_sha256(shared.as_bytes(), chat_id.as_bytes(), CHAT_INFO, 32)?;
    let mut nonce = [0u8; 12];
    OsRng.fill_bytes(&mut nonce);
    let cipher = Aes256Gcm::new_from_slice(&key_bytes)
        .map_err(|_| NtBotError::Invalid("chat cipher key field".to_owned()))?;
    let aad = aad_bytes(chat_id, seq, &eph_pub);
    let ciphertext = cipher
        .encrypt(Nonce::from_slice(&nonce), Payload { msg: plaintext, aad: &aad })
        .map_err(|_| NtBotError::Invalid("chat seal failed".to_owned()))?;
    Ok(ChatEnvelope { eph_pub, seq, nonce, ciphertext })
}

/// 解密一条聊天消息（接收方视角）。
/// 任何失败（错钥/篡改/chat 错配）只有一种形状，以防解密侧信道区分。
pub fn open(
    key: &ChatDeviceKey,
    envelope: &ChatEnvelope,
    chat_id: &str,
) -> Result<Vec<u8>, NtBotError> {
    if chat_id.is_empty() {
        return Err(NtBotError::Invalid("chat id must not be empty".to_owned()));
    }
    let eph = X25519PublicKey::from(envelope.eph_pub);
    let shared = key.secret.diffie_hellman(&eph);
    let key_bytes = hkdf_sha256(shared.as_bytes(), chat_id.as_bytes(), CHAT_INFO, 32)?;
    let cipher = Aes256Gcm::new_from_slice(&key_bytes)
        .map_err(|_| NtBotError::Invalid("chat cipher key field".to_owned()))?;
    let aad = aad_bytes(chat_id, envelope.seq, &envelope.eph_pub);
    cipher
        .decrypt(
            Nonce::from_slice(&envelope.nonce),
            Payload { msg: &envelope.ciphertext, aad: &aad },
        )
        .map_err(|_| NtBotError::Invalid("chat envelope failed authentication".to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn b64(bytes: &[u8]) -> String {
        use base64::Engine as _;
        base64::engine::general_purpose::STANDARD.encode(bytes)
    }

    /// RFC 5869 §A.1：IKM=22×0x0b，salt=0x00..0c，info=0xf0..f9，L=42。
    #[test]
    fn hkdf_rfc5869_case1() {
        let ikm = vec![0x0bu8; 22];
        let salt: Vec<u8> = (0x00u8..=0x0cu8).collect();
        let info: Vec<u8> = (0xf0u8..=0xf9u8).collect();
        let okm = hkdf_sha256(&ikm, &salt, &info, 42).expect("hkdf");
        let hex: String = okm.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            hex,
            "3cb25f25faacd57a90434f64d0362f2a2d2d0a90cf1a5a4c5db02d56ecc4c5bf34007208d5b887185865"
        );
    }

    /// RFC 5869 §A.3：salt/info 皆空（空 salt 按 RFC 走 32 个 0x00）。
    #[test]
    fn hkdf_rfc5869_case3_empty_salt_info() {
        let ikm = vec![0x0bu8; 22];
        let okm = hkdf_sha256(&ikm, &[], &[], 42).expect("hkdf");
        let hex: String = okm.iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            hex,
            "8da4e775a563c18f715f802a063c5a31b8a11f5c5ee1879ec3454e5f3c738d2d9d201395faa4b61a96c8"
        );
    }

    /// 往返：A 封给 B，B 能开；信封字段齐。
    #[test]
    fn seal_open_roundtrip() {
        let bob = ChatDeviceKey::generate();
        let env = seal(&bob.public_bytes(), "chat-1", 7, b"hello neobot").expect("seal");
        assert_eq!(env.seq, 7);
        assert!(!env.ciphertext.is_empty());
        let plain = open(&bob, &env, "chat-1").expect("open");
        assert_eq!(plain, b"hello neobot");
    }

    /// fail-closed 钉子：错钥 / 错 chat / 空 chat ⇒ 全是同一种认证失败，
    /// **绝不**吐出任何明文（部分解密不存在：AES-GCM 要么全对要么全错）。
    #[test]
    fn wrong_key_or_chat_never_leaks_plaintext() {
        let bob = ChatDeviceKey::generate();
        let mallory = ChatDeviceKey::generate();
        let env = seal(&bob.public_bytes(), "chat-1", 7, b"secret-msg").expect("seal");
        for (key, chat, why) in [
            (&mallory, "chat-1", "错钥"),
            (&bob, "chat-2", "错 chat"),
            (&bob, "", "空 chat"),
        ] {
            let err = open(key, &env, chat).expect_err(&format!("{why}必须认证失败"));
            assert!(
                err.to_string().contains("authentication") || err.to_string().contains("must not be empty"),
                "{why}: {err:?}"
            );
        }
        // 错误串里不得出现任何密钥材料（公钥 hex 也不行 —— 那是可搜索的标识符）。
        let bob_hex: String = bob.public_bytes().iter().map(|b| format!("{b:02x}")).collect();
        let err = open(&mallory, &env, "chat-1").expect_err("错钥");
        assert!(!err.to_string().contains(&bob_hex), "错误串泄露公钥标识: {err:?}");
    }

    /// 篡改检出：eph_pub / seq / nonce / 密文任改一位 ⇒ 认证失败。
    #[test]
    fn any_tamper_detected() {
        let bob = ChatDeviceKey::generate();
        let env = seal(&bob.public_bytes(), "chat-1", 7, b"tamper-me").expect("seal");
        let mut e1 = env.clone();
        e1.eph_pub[0] ^= 0x01;
        assert!(open(&bob, &e1, "chat-1").is_err(), "eph 篡改必须死");
        let mut e2 = env.clone();
        e2.seq = 8;
        assert!(open(&bob, &e2, "chat-1").is_err(), "seq 篡改必须死（AAD 绑定）");
        let mut e3 = env.clone();
        e3.nonce[0] ^= 0x01;
        assert!(open(&bob, &e3, "chat-1").is_err(), "nonce 篡改必须死");
        let mut e4 = env.clone();
        e4.ciphertext[0] ^= 0x01;
        assert!(open(&bob, &e4, "chat-1").is_err(), "密文篡改必须死");
    }

    /// 临时钥生效：同明文同 recipient 两次加密 ⇒ 密文不同（且等长）。
    #[test]
    fn nonce_and_ephemeral_make_ciphertexts_unique() {
        let bob = ChatDeviceKey::generate();
        let e1 = seal(&bob.public_bytes(), "chat-1", 1, b"same").expect("seal1");
        let e2 = seal(&bob.public_bytes(), "chat-1", 2, b"same").expect("seal2");
        assert_ne!(e1.ciphertext, e2.ciphertext);
        assert_ne!(e1.nonce, e2.nonce);
        assert_ne!(e1.eph_pub, e2.eph_pub);
    }

    /// 归属背书往返 + 伪造拒绝（拿 A 的签名认 B / 背书错钥）。
    #[test]
    fn binding_roundtrip_and_forgery_rejected() {
        let alice = NeobotIdentity::generate().expect("alice");
        let bob = NeobotIdentity::generate().expect("bob");
        let chat_key = ChatDeviceKey::generate();
        let xb64 = b64(&chat_key.public_bytes());
        let sig = attest_binding(&alice, &xb64);
        verify_binding(&alice.public_encoding(), &xb64, &sig).expect("自签自验必须过");
        let err = verify_binding(&bob.public_encoding(), &xb64, &sig)
            .expect_err("拿 A 的签名认 B 必须红");
        assert!(err.to_string().contains("bad-signature"), "{err:?}");
        let other_b64 = b64(&ChatDeviceKey::generate().public_bytes());
        let err = verify_binding(&alice.public_encoding(), &other_b64, &sig)
            .expect_err("背书错钥必须红");
        assert!(err.to_string().contains("bad-signature"), "{err:?}");
        assert!(verify_binding(&alice.public_encoding(), "!!!", &sig).is_err());
    }

    /// 空 chat_id 拒绝（salt/AAD 不能是缺省值）。
    #[test]
    fn empty_chat_id_rejected() {
        let bob = ChatDeviceKey::generate();
        assert!(seal(&bob.public_bytes(), "", 1, b"x").is_err());
    }

    /// 信封 serde 往返（传输要落 JSON，字段一个不能丢）。
    #[test]
    fn envelope_serde_roundtrip() {
        let bob = ChatDeviceKey::generate();
        let env = seal(&bob.public_bytes(), "chat-1", 3, b"json-me").expect("seal");
        let s = serde_json::to_string(&env).expect("serialize");
        let back: ChatEnvelope = serde_json::from_str(&s).expect("deserialize");
        assert_eq!(back.eph_pub, env.eph_pub);
        assert_eq!(back.seq, env.seq);
        assert_eq!(back.nonce, env.nonce);
        assert_eq!(back.ciphertext, env.ciphertext);
        let plain = open(&bob, &back, "chat-1").expect("open after roundtrip");
        assert_eq!(plain, b"json-me");
    }
}

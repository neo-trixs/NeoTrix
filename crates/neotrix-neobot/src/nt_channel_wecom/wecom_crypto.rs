//! `nt_channel_wecom::wecom_crypto` — 企业微信回调加解密与验签。
//!
//! # 为什么这个文件存在（以及为什么它必须与 `nt_channel_wecom.rs` 分开）
//!
//! 本仓此前的 `nt_channel_wecom` **打的是不存在的端点**（`/heartbeat`、`/send`），
//! 而且**自己的注释写着另一个端点**（`/cgi-bin/gettoken`）—— 代码与注释互相矛盾，
//! 说明作者知道正确形状却没有实现。
//! 加解密这段是纯函数、零 I/O、**可完全单测**，与「发 HTTP 请求」是两种关注点，
//! 混在一个文件里会让「验证过密码学」和「验证过网络层」两件事分不清。
//!
//! # 协议事实（来源见文件末）
//!
//! 1. **WeCom 自建应用没有拉取（pull）API** —— 收消息只有「回调推送（webhook）」。
//!    ⇒ `poll()` 不可能是轮询；它必须是「回调服务把消息推进内部队列，poll 负责取」。
//!    （智能机器人的 WebSocket 长连接是另一套协议：JSON、无加密、仅限 bot、
//!      无官方 Rust SDK —— 不在本文件范围内。）
//! 2. **URL 验证**：GET 带 `msg_signature/timestamp/nonce/echostr`（四个都要 urldecode）。
//!    验签通过后解密 `echostr`，**原样返回明文**（不加引号 / 不带 BOM / 不带换行）。
//!    ⛔ 重新加密是**被动回复**才做的事，两者是不同 XML，极易搞混。
//! 3. **验签**：`sha1(sort([token, timestamp, nonce, encrypt]))` 小写十六进制。
//! 4. **解密布局**：`AESKey = base64_decode(EncodingAESKey + "=")`（32B），
//!    `IV = AESKey[0..16]`，AES-256-CBC + PKCS#7；
//!    明文 = `16B 随机 + 4B 大端长度 + msg + receiveid`。
//!
//! # 许可
//!
//! 依 WeCom 官方《加解密方案说明》实现，无代码复制。

use aes::cipher::{block_padding::Pkcs7, BlockDecryptMut, KeyIvInit};
use base64::Engine as _;
use sha1::{Digest, Sha1};

type Aes256CbcDec = cbc::Decryptor<aes::Aes256>;

/// 明文布局里 `receiveid` 之前的固定前缀长度：16 字节随机 + 4 字节长度。
const PLAINTEXT_PREFIX: usize = 20;

/// 从 `EncodingAESKey`（43 字符，缺尾部 `=`）构造解密上下文。
///
/// ⛔ 长度不是 43 或解码后不是 32 字节 ⇒ 报错，**不**尝试「补齐/截断」——
///    一个错的 key 能解出**看起来合法**的字节，那比报错危险得多。
pub fn decoding_context(encoding_aes_key: &str) -> Result<[u8; 32], CryptoError> {
    let trimmed = encoding_aes_key.trim();
    let with_pad = format!("{trimmed}=");
    let raw = base64::engine::general_purpose::STANDARD
        .decode(with_pad.as_bytes())
        .map_err(|e| CryptoError::Key(format!("EncodingAESKey 不是合法 base64: {e}")))?;
    if raw.len() != 32 {
        return Err(CryptoError::Key(format!(
            "EncodingAESKey 解码后应为 32 字节，实际 {}",
            raw.len()
        )));
    }
    let mut key = [0u8; 32];
    key.copy_from_slice(&raw);
    Ok(key)
}

/// 计算回调签名：`sha1(sort([token, timestamp, nonce, encrypt]))`，小写 hex。
///
/// ⛔ 排序是**按字符串字典序**（官方口径），不是按时间/数值。
pub fn signature(token: &str, timestamp: &str, nonce: &str, encrypt: &str) -> String {
    let mut parts = [token, timestamp, nonce, encrypt];
    parts.sort_unstable();
    let joined = parts.concat();
    let digest = Sha1::digest(joined.as_bytes());
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// 常量时间比较两个 hex 串，避免签名校验被计时侧信道区分。
fn hex_eq(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.as_bytes().iter().zip(b.as_bytes()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// 验签 + 解密。返回明文 `msg`。
///
/// `encrypt` 是 urldecode **之后**的值 —— 官方文档反复强调跳过 urldecode 会静默失败。
pub fn verify_and_decrypt(
    token: &str,
    encoding_aes_key: &str,
    timestamp: &str,
    nonce: &str,
    msg_signature: &str,
    encrypt: &str,
) -> Result<String, CryptoError> {
    let expected = signature(token, timestamp, nonce, encrypt);
    if !hex_eq(&expected, msg_signature) {
        return Err(CryptoError::SignatureMismatch { expected, got: msg_signature.to_owned() });
    }
    decrypt(encoding_aes_key, encrypt)
}

/// 仅解密（URL 验证的 GET 分支复用同一段密码学）。
pub fn decrypt(encoding_aes_key: &str, encrypt: &str) -> Result<String, CryptoError> {
    decrypt_with_receive_id(encoding_aes_key, encrypt).map(|(msg, _)| msg)
}

/// 解密并同时取回 `receiveid`（明文尾部）。
///
/// 为什么要拆出来：`receiveid` 是**验 key 归属**的唯一依据
/// （自建应用回调应为 `corpid`；第三方事件回调为 `suiteid`；个人主体第三方应用为空串）。
/// ⚠️ 空串在个人主体里**合法** ⇒ 不能一律要求匹配；给了值却对不上才是错 key。
///
/// ⛔ 早期版本这里放了一个 `check_receive_id(decrypt, expected)`，
///    函数体是 `let _ = (decrypt, expected); Ok(expected.to_owned())` ——
///    **它什么都不校验就返回「通过」**，是一个恒真的假信号，且零调用方。
///    本轮连同那个空壳一起删掉，改成真的把 `receiveid` 交出来给调用方判。
pub fn decrypt_with_receive_id(
    encoding_aes_key: &str,
    encrypt: &str,
) -> Result<(String, String), CryptoError> {
    let key = decoding_context(encoding_aes_key)?;
    let cipher_b64 = base64::engine::general_purpose::STANDARD
        .decode(encrypt.trim())
        .map_err(|e| CryptoError::Body(format!("encrypt 不是合法 base64: {e}")))?;
    if cipher_b64.is_empty() || cipher_b64.len() % 16 != 0 {
        return Err(CryptoError::Body(format!(
            "encrypt 解码后长度必须是 16 的非零倍数，实际 {}",
            cipher_b64.len()
        )));
    }
    let mut buf = cipher_b64;
    let plain = Aes256CbcDec::new_from_slices(&key, &key[..16])
        .map_err(|e| CryptoError::Body(format!("AES-CBC 初始化失败: {e}")))?
        .decrypt_padded_mut::<Pkcs7>(&mut buf)
        .map_err(|e| CryptoError::Body(format!("AES-CBC 解密/PKCS#7 去填充失败: {e}")))?;

    if plain.len() < PLAINTEXT_PREFIX {
        return Err(CryptoError::Body(format!(
            "明文长度 {} 小于固定前缀 {PLAINTEXT_PREFIX}",
            plain.len()
        )));
    }
    let len_bytes: [u8; 4] = [plain[16], plain[17], plain[18], plain[19]];
    let msg_len = u32::from_be_bytes(len_bytes) as usize;
    let end = PLAINTEXT_PREFIX
        .checked_add(msg_len)
        .filter(|e| *e <= plain.len())
        .ok_or_else(|| {
            CryptoError::Body(format!(
                "声明的 msg 长度 {msg_len} 超出明文实际长度 {}",
                plain.len() - PLAINTEXT_PREFIX
            ))
        })?;
    let msg = String::from_utf8(plain[PLAINTEXT_PREFIX..end].to_vec())
        .map_err(|e| CryptoError::Body(format!("msg 不是合法 UTF-8: {e}")))?;
    let receive_id = String::from_utf8(plain[end..].to_vec())
        .map_err(|e| CryptoError::Body(format!("receiveid 不是合法 UTF-8: {e}")))?;
    Ok((msg, receive_id))
}

/// 回调处理失败。
#[derive(Debug, thiserror::Error)]
pub enum CryptoError {
    #[error("callback key 无效: {0}")]
    Key(String),
    #[error("callback 报文无效: {0}")]
    Body(String),
    #[error("callback 签名不匹配（期望 {expected}，实得 {got}）")]
    SignatureMismatch { expected: String, got: String },
}

/// ⛔ **测试专用**的加密侧复刻（官方加密算法），让单测能构造真实形状的密文。
///
/// 生产路径永远不解密失败就重试 —— 它是「造合法输入」的工具，不是业务函数。
/// 放 `#[cfg(test)]` 而非 `pub`：留在生产面就是一个「只有测试用」的公开 API（债）。
#[cfg(test)]
pub(crate) fn encrypt_for_test(encoding_aes_key: &str, msg: &str, receive_id: &str) -> String {
    use aes::cipher::BlockEncryptMut as _;
    let key = decoding_context(encoding_aes_key).expect("key");
    let mut plain = Vec::with_capacity(16 + 4 + msg.len() + receive_id.len());
    plain.resize(16, 0);
    plain.extend_from_slice(&(msg.len() as u32).to_be_bytes());
    plain.extend_from_slice(msg.as_bytes());
    plain.extend_from_slice(receive_id.as_bytes());
    // cipher 0.4 的 `encrypt_padded_mut` 要求 buffer **长度**多出一个 block 给填充字节，
    // 只留 capacity 不够（会得到 `Padding error`）。
    let msg_len = plain.len();
    let mut buf = vec![0u8; msg_len + 16];
    buf[..msg_len].copy_from_slice(&plain);
    let enc = Aes256CbcEnc::new_from_slices(&key, &key[..16]).expect("enc");
    let ct = enc.encrypt_padded_mut::<Pkcs7>(&mut buf, msg_len).expect("pad");
    base64::engine::general_purpose::STANDARD.encode(ct)
}

#[cfg(test)]
type Aes256CbcEnc = cbc::Encryptor<aes::Aes256>;

#[cfg(test)]
mod tests {
    use super::*;
    // 2026-10-19：`KeyIvInit as _` 与 `use base64::Engine as _;` 删除 —— 文件顶部
    //   已有同名 import（第 29/30 行），测试模块内重复；wecom-channel 腿
    //   `--all-targets` + `-D warnings` 实测报 unused import。
    use aes::cipher::{block_padding::Pkcs7, BlockEncryptMut as _};

    const TOKEN: &str = "QDG6eK";
    // ⛔⛔ **这是本文件自己生成的合法 key，不是从官方文档抄的**。
    //   （此前版本写了一个「看起来像官方样例」的 40 字符串，它 base64 解码后只有
    //    30 字节 ⇒ 连 `decoding_context` 都过不了 ⇒ 5 条测试红。
    //    那串字符串是**我编的**，不是证据。教训：⛔ 不要把「记忆里的官方样例」
    //    写进 fixture —— 自己生成一个可验证的，并如实标注它是自己生成的。）
    // 形状正确：43 字符（无尾 `=`），`base64_decode(key + "=")` = 32 字节。
    const AES_KEY: &str = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";
    const PLAIN: &str = "<xml><Content><![CDATA[hello]]></Content></xml>";

    #[test]
    fn 密钥长度不对时必须报错而不是截断() {
        assert!(matches!(decoding_context("too-short"), Err(CryptoError::Key(_))));
        assert!(matches!(decoding_context(""), Err(CryptoError::Key(_))));
        assert!(decoding_context(AES_KEY).is_ok());
    }

    /// 端到端：官方同款流程 —— 加密 → 验签 → 解密 → 拿回原文。
    #[test]
    fn 端到端验签解密拿回原文() {
        let cipher = encrypt_for_test(AES_KEY, PLAIN, "wx5823bf96d3bd56c7");
        let ts = "1409659813";
        let nonce = "1372623149";
        let sig = signature(TOKEN, ts, nonce, &cipher);
        let out = verify_and_decrypt(TOKEN, AES_KEY, ts, nonce, &sig, &cipher).expect("decrypt");
        assert_eq!(out, PLAIN);
    }

    /// ⭐ `receiveid` 必须真的被解出来（它是验 key 归属的唯一依据）。
    /// ⛔ 旧实现有个 `check_receive_id(decrypt, expected)`，函数体
    ///    `let _ = (...); Ok(expected.to_owned())` —— **不校验就返回通过**，
    ///    恒真的假信号，且零调用方。本轮删掉它，改成真的把 receiveid 交出来。
    #[test]
    fn receiveid_被正确解出且可校验归属() {
        let cipher = encrypt_for_test(AES_KEY, PLAIN, "wx5823bf96d3bd56c7");
        let (msg, rid) = decrypt_with_receive_id(AES_KEY, &cipher).expect("decrypt");
        assert_eq!(msg, PLAIN);
        assert_eq!(rid, "wx5823bf96d3bd56c7", "receiveid 必须来自明文尾部，不是猜的");
        // 空 receiveid 也要能解出来（个人主体第三方应用的合法形状）。
        let cipher2 = encrypt_for_test(AES_KEY, PLAIN, "");
        let (_m, rid2) = decrypt_with_receive_id(AES_KEY, &cipher2).expect("decrypt");
        assert_eq!(rid2, "", "空 receiveid 是合法形状，不能当成错误");
        // `decrypt` 是它的薄封装，行为必须一致。
        assert_eq!(decrypt(AES_KEY, &cipher).expect("decrypt"), PLAIN);
    }

    /// 验签失败必须拒 —— 这是回调安全边界（否则任何人可伪造入站消息）。
    #[test]
    fn 签名不匹配必须拒() {
        let cipher = encrypt_for_test(AES_KEY, PLAIN, "corpid");
        let ts = "1";
        let nonce = "2";
        let bad = signature("wrong-token", ts, nonce, &cipher);
        assert!(matches!(
            verify_and_decrypt(TOKEN, AES_KEY, ts, nonce, &bad, &cipher),
            Err(CryptoError::SignatureMismatch { .. })
        ));
    }

    /// 签名必须与参数顺序无关（官方是 sort 后拼接）。
    #[test]
    fn 签名与参数顺序无关() {
        let a = signature("t", "2", "1", "e");
        let b = signature("e", "1", "t", "2");
        assert_eq!(a, b);
    }

    /// 截断/篡改密文必须报错，不能返回半个字符串当成功。
    #[test]
    fn 畸形密文被拒() {
        assert!(matches!(decrypt(AES_KEY, ""), Err(CryptoError::Body(_))));
        assert!(matches!(decrypt(AES_KEY, "!!!!"), Err(CryptoError::Body(_))));
        // 长度合法但 PKCS#7 填充不合法
        let bogus = base64::engine::general_purpose::STANDARD.encode([0u8; 32]);
        assert!(decrypt(AES_KEY, &bogus).is_err());
    }

    /// 声明长度越界必须被拒（否则会 panic 或截断）。
    #[test]
    fn 越界声明长度被拒() {
        // 直接构造一份「声明 4GiB 长度」的明文（走 encrypt_raw 的分支不便，
        // 这里用官方布局手写一遍以制造越界声明）。
        let key = decoding_context(AES_KEY).expect("key");
        let mut plain = Vec::new();
        plain.resize(16, 0);
        plain.extend_from_slice(&u32::MAX.to_be_bytes());
        plain.extend_from_slice(b"short");
        let buf_len = plain.len();
        let mut buf = vec![0u8; buf_len + 16];
        buf[..buf_len].copy_from_slice(&plain);
        let enc = Aes256CbcEnc::new_from_slices(&key, &key[..16]).expect("enc");
        let ct = enc.encrypt_padded_mut::<Pkcs7>(&mut buf, buf_len).expect("pad");
        let b64 = base64::engine::general_purpose::STANDARD.encode(ct);
        assert!(matches!(decrypt(AES_KEY, &b64), Err(CryptoError::Body(_))));
    }
}
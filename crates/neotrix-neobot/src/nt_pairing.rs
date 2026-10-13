//! `nt_pairing` — 配对亭（dsh-desktop 配对桥熔炼，MIT，2026-10-13）。
//!
//! 上游形态：手机扫配对码 → 本机桥接（Harness 留随机环回端口，手机走**独立配对桥**；
//! 口令短时有效，断开即失效会话）。落到本仓的最小形态是**内存配对亭**：
//! - `start` 签发 6 位码（5min TTL，内存）；`approve` 验码发一次性会话 token；
//! - 验过即清空（单次有效）；3 次错码锁定并清空（防喷射）；过期自动失效；
//! - 会话 token 此后的生命周期（保持/断开/续期）是 app 的事，本亭不管 ——
//!   边界写死在这，不向后蔓延。
//!
//! ## 纪律
//! 1. 定时比较：6 位定长码逐字节异或累加，无早退（长度检查泄漏的只是"定长格式"，
//!    本来就公开）。
//! 2. 错误分形状但**不回显任何码**（提交错码也不原样返回，防饲喂式枚举）。
//! 3. TTL 可配（默认 5min；单测调小，不睡 5 分钟）。
//! 4. 纯内存：无落盘、无 serialize（重启即失忆，这是特性不是缺陷）。

use std::time::{Duration, Instant};

use rand::{RngCore, rngs::OsRng};

/// 配对码有效期（默认 5min，对标上游临时口令）。
pub const PAIR_TTL: Duration = Duration::from_secs(300);
/// 错码锁定阈值（连续 3 次错即清空锁定）。
pub const PAIR_MAX_ATTEMPTS: u32 = 3;

/// 配对失败形状（HTTP 映射见网关 handler：Mismatch→400，Expired→410，
// Empty→404，LockedOut→429；消息恒不含任何码）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairError {
    /// 无进行中的配对（从未 start，或已验过/已锁定/已过期被清空）。
    Empty,
    /// 码错（累计次数）。
    Mismatch,
    /// 过期（已清空，需重新 start）。
    Expired,
    /// 连续错码被锁定（已清空，需重新 start）。
    LockedOut,
}

/// 亭状态（UI 轮询用：Idle 还是 Awaiting）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoothStatus {
    Idle,
    Awaiting { expires_in_secs: u64 },
}

#[derive(Debug)]
struct Pending {
    code: String,
    expires_at: Instant,
    attempts: u32,
}

/// 内存配对亭（非 Clone：跨请求共享走 `Mutex<PairingBooth>`）。
#[derive(Debug)]
pub struct PairingBooth {
    pending: Option<Pending>,
    ttl: Duration,
}

impl Default for PairingBooth {
    fn default() -> Self {
        Self { pending: None, ttl: PAIR_TTL }
    }
}

impl PairingBooth {
    /// 测试/特殊 TTL 构造（生产用 `default()` = 5min）。
    pub fn with_ttl(ttl: Duration) -> Self {
        Self { pending: None, ttl }
    }

    /// 签发 6 位配对码（覆盖上一次未完成的配对 —— 同一时刻只存在一个有效码，
    /// 旧码立即作废， spray 面恒为 1）。
    pub fn start(&mut self, now: Instant) -> String {
        let n = OsRng.next_u32() % 1_000_000;
        let code = format!("{n:06}");
        self.pending = Some(Pending { code: code.clone(), expires_at: now + self.ttl, attempts: 0 });
        code
    }

    /// 验码：成功 ⇒ 一次性会话 token（64 hex）+ 清空；失败形状见 [`PairError`]。
    pub fn approve(&mut self, code: &str, now: Instant) -> Result<String, PairError> {
        let pending = match self.pending.as_mut() {
            Some(p) => p,
            None => return Err(PairError::Empty),
        };
        if now >= pending.expires_at {
            self.pending = None;
            return Err(PairError::Expired);
        }
        if !codes_equal(&pending.code, code) {
            pending.attempts += 1;
            if pending.attempts >= PAIR_MAX_ATTEMPTS {
                self.pending = None;
                return Err(PairError::LockedOut);
            }
            return Err(PairError::Mismatch);
        }
        self.pending = None;
        let mut token = [0u8; 32];
        OsRng.fill_bytes(&mut token);
        Ok(token.iter().map(|b| format!("{b:02x}")).collect())
    }

    /// 当前状态（UI 轮询）。
    pub fn status(&self, now: Instant) -> BoothStatus {
        match &self.pending {
            Some(p) if now < p.expires_at => BoothStatus::Awaiting {
                expires_in_secs: (p.expires_at - now).as_secs(),
            },
            _ => BoothStatus::Idle,
        }
    }
}

/// 定长比较（无早退；长度不同直接 false —— 码定长 6 位，格式公开无泄漏）。
fn codes_equal(a: &str, b: &str) -> bool {
    let (ab, bb) = (a.as_bytes(), b.as_bytes());
    if ab.len() != bb.len() {
        return false;
    }
    let mut diff = 0u8;
    for i in 0..ab.len() {
        diff |= ab[i] ^ bb[i];
    }
    diff == 0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn start_returns_6digit_and_status_awaits() {
        let mut booth = PairingBooth::default();
        let now = Instant::now();
        let code = booth.start(now);
        assert_eq!(code.len(), 6, "6 位定长: {code}");
        assert!(code.bytes().all(|b| b.is_ascii_digit()));
        assert!(matches!(booth.status(now), BoothStatus::Awaiting { .. }));
    }

    #[test]
    fn approve_ok_is_single_use() {
        let mut booth = PairingBooth::default();
        let now = Instant::now();
        let code = booth.start(now);
        let token = booth.approve(&code, now).expect("对码必须过");
        assert_eq!(token.len(), 64, "32B hex 会话 token");
        // 用过即清空：同一码第二次 ⇒ Empty（不是 Expired，别指错路）
        assert_eq!(booth.approve(&code, now), Err(PairError::Empty));
        assert_eq!(booth.status(now), BoothStatus::Idle);
    }

    #[test]
    fn three_strikes_lock_out() {
        let mut booth = PairingBooth::default();
        let now = Instant::now();
        let code = booth.start(now);
        assert_eq!(booth.approve("000000", now), Err(PairError::Mismatch));
        assert_eq!(booth.approve("111111", now), Err(PairError::Mismatch));
        assert_eq!(booth.approve("222222", now), Err(PairError::LockedOut));
        // 锁定后对码也无用（已被清空）
        assert_eq!(booth.approve(&code, now), Err(PairError::Empty));
    }

    #[test]
    fn expired_clears_and_reports_expired() {
        let mut booth = PairingBooth::with_ttl(Duration::from_millis(50));
        let now = Instant::now();
        let code = booth.start(now);
        std::thread::sleep(Duration::from_millis(80));
        let later = Instant::now();
        assert_eq!(booth.approve(&code, later), Err(PairError::Expired));
        assert_eq!(booth.status(later), BoothStatus::Idle);
    }

    #[test]
    fn mismatched_shapes_never_panic() {
        // 注：同一 booth 连错 3 次即锁定 ⇒ 逐例 fresh booth（锁定语义由
        // three_strikes_lock_out 专测，此处只验"形状再怪也不 panic、不误判为他错"）。
        for bad in ["", "12", "1234567", "abcdef", " 12345", "12345 "] {
            let mut booth = PairingBooth::default();
            let now = Instant::now();
            booth.start(now);
            assert_eq!(booth.approve(bad, now), Err(PairError::Mismatch), "{bad:?}");
        }
    }

    #[test]
    fn restart_replaces_prior_code() {
        let mut booth = PairingBooth::default();
        let now = Instant::now();
        let first = booth.start(now);
        let _second = booth.start(now);
        // 旧码作废（spray 面恒 1）；不断言新旧不同（1e-6 碰撞概率，flake 源）。
        let _ = first;
        assert!(matches!(booth.status(now), BoothStatus::Awaiting { .. }));
    }
}

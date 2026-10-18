//! 采购/贸易域审计日志（P3-3）— 谁、何时、对哪个实体做了什么，链式哈希不可篡改。
//!
//! 对标 Awesome-Purchase-Order-Management 的审计要求（谁、何时、改了什么）与不可篡改诉求：
//! 每条审计项 `hash = SHA256(prev_hash ‖ ts ‖ actor ‖ action ‖ entity_type ‖ entity_id ‖ detail)`
//! （字段以 `\n` 分隔防拼接歧义），`prev_hash` 取上一条的 `hash`；创世条 `prev_hash` 恒为
//! [`AUDIT_GENESIS_HASH`]（64 个 '0'）。`verify_chain` 重算全链即可检出**篡改/删除/插入**，
//! 并给出首个断裂条目 id。
//!
//! 写入面（handler 层，与 store 写操作一一对应）：PR 创建/决策/回填合同、PO 创建/发送/确认/
//! 收货/取消、供应商准入提交/批准/驳回、收款登记/复核/到账、库存写入。actor 取请求内可用字段；
//! 系统动作（自动 PR、收货联动的入库）如实标记为 `system` / `api`。

#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// 创世前驱哈希（64 个 '0' = SHA-256 十六进制长度）。
pub const AUDIT_GENESIS_HASH: &str = "0000000000000000000000000000000000000000000000000000000000000000";

/// 审计条目。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditEntry {
    /// 自增主键（= 链序，写入后由 SQLite 分配）
    pub id: i64,
    /// 事件时间（Unix 秒）
    pub ts: u64,
    /// 操作者（请求内身份；系统动作记 `system`/`api`）
    pub actor: String,
    /// 动作（稳定字符串，如 `create`/`decide`/`receive`/`verify`/`paid`/`cancel`）
    pub action: String,
    /// 实体类型（`purchase_request`/`purchase_order`/`supplier_onboarding`/`payment`/`inventory`）
    pub entity_type: String,
    /// 实体 ID
    pub entity_id: String,
    /// 详情（JSON 字符串；可选）
    pub detail: Option<String>,
    /// 前驱哈希（创世 = 64 个 '0'）
    pub prev_hash: String,
    /// 本条哈希
    pub hash: String,
}

/// 链校验结果。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AuditChainStatus {
    /// 全链校验通过
    pub ok: bool,
    /// 参与校验的条目数
    pub entries: u32,
    /// 首个异常条目 id（None = 无异常）
    pub first_bad_id: Option<i64>,
    /// 异常原因（None = 无异常）
    pub reason: Option<String>,
}

/// 计算单条审计哈希（纯函数；字段以 `\n` 分隔）。
///
/// 口径：`detail` 为 None 时按空串参与计算（与 `Some("")` 等价——如实记录"无详情"）。
pub fn audit_hash(
    prev_hash: &str,
    ts: u64,
    actor: &str,
    action: &str,
    entity_type: &str,
    entity_id: &str,
    detail: Option<&str>,
) -> String {
    let mut hasher = Sha256::new();
    for part in [
        prev_hash,
        &ts.to_string(),
        actor,
        action,
        entity_type,
        entity_id,
        detail.unwrap_or(""),
    ] {
        hasher.update(part.as_bytes());
        hasher.update(b"\n");
    }
    let digest = hasher.finalize();
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

/// 逐条重算链（纯函数，喂入顺序 = id 升序）。
///
/// 校验三点：① 首条 prev_hash 必须是创世哈希；② 每条 hash 与重算一致；
/// ③ 每条 prev_hash 与前一条 hash 相等（防删除/插入）。
pub fn verify_audit_chain(entries: &[AuditEntry]) -> AuditChainStatus {
    let mut expected_prev = AUDIT_GENESIS_HASH.to_string();
    for (idx, e) in entries.iter().enumerate() {
        if e.prev_hash != expected_prev {
            return AuditChainStatus {
                ok: false,
                entries: entries.len() as u32,
                first_bad_id: Some(e.id),
                reason: Some(format!(
                    "第 {} 条 prev_hash 断裂（期望 {}，实际 {}）——插入/删除或乱序",
                    idx + 1,
                    short(&expected_prev),
                    short(&e.prev_hash)
                )),
            };
        }
        let recalc = audit_hash(
            &e.prev_hash,
            e.ts,
            &e.actor,
            &e.action,
            &e.entity_type,
            &e.entity_id,
            e.detail.as_deref(),
        );
        if recalc != e.hash {
            return AuditChainStatus {
                ok: false,
                entries: entries.len() as u32,
                first_bad_id: Some(e.id),
                reason: Some(format!(
                    "第 {} 条 hash 不匹配（存储 {}，重算 {}）——内容被篡改",
                    idx + 1,
                    short(&e.hash),
                    short(&recalc)
                )),
            };
        }
        expected_prev = e.hash.clone();
    }
    AuditChainStatus {
        ok: true,
        entries: entries.len() as u32,
        first_bad_id: None,
        reason: None,
    }
}

fn short(h: &str) -> String {
    if h.len() > 12 {
        format!("{}…", &h[..12])
    } else {
        h.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(id: i64, prev: &str, ts: u64, detail: Option<&str>) -> AuditEntry {
        let hash = audit_hash(prev, ts, "alice", "create", "purchase_request", &format!("PR-{id}"), detail);
        AuditEntry {
            id,
            ts,
            actor: "alice".into(),
            action: "create".into(),
            entity_type: "purchase_request".into(),
            entity_id: format!("PR-{id}"),
            detail: detail.map(|s| s.to_string()),
            prev_hash: prev.into(),
            hash,
        }
    }

    #[test]
    fn hash_is_deterministic_and_field_sensitive() {
        let h1 = audit_hash(AUDIT_GENESIS_HASH, 1_700_000_000, "alice", "create", "payment", "PAY-1", Some("{}"));
        let h2 = audit_hash(AUDIT_GENESIS_HASH, 1_700_000_000, "alice", "create", "payment", "PAY-1", Some("{}"));
        assert_eq!(h1, h2, "同输入同哈希");
        assert_eq!(h1.len(), 64, "SHA-256 十六进制长度");
        // 任一字段变化 → 哈希变化
        let h3 = audit_hash(AUDIT_GENESIS_HASH, 1_700_000_000, "bob", "create", "payment", "PAY-1", Some("{}"));
        assert_ne!(h1, h3, "actor 参与哈希");
        let h4 = audit_hash(AUDIT_GENESIS_HASH, 1_700_000_001, "alice", "create", "payment", "PAY-1", Some("{}"));
        assert_ne!(h1, h4, "ts 参与哈希");
        let h5 = audit_hash(AUDIT_GENESIS_HASH, 1_700_000_000, "alice", "create", "payment", "PAY-2", Some("{}"));
        assert_ne!(h1, h5, "entity_id 参与哈希");
        // 分隔符防拼接歧义：("ab","c") 与 ("a","bc") 必须不同
        let a = audit_hash("p", 1, "ab", "c", "e", "i", None);
        let b = audit_hash("p", 1, "a", "bc", "e", "i", None);
        assert_ne!(a, b, "字段边界分隔防歧义拼接");
    }

    #[test]
    fn verify_chain_accepts_intact_chain() {
        let e1 = entry(1, AUDIT_GENESIS_HASH, 100, Some(r#"{"status":"Submitted"}"#));
        let e2 = entry(2, &e1.hash, 200, None);
        let e3 = entry(3, &e2.hash, 300, Some(r#"{"outcome":"Confirmed"}"#));
        let status = verify_audit_chain(&[e1, e2, e3]);
        assert!(status.ok);
        assert_eq!(status.entries, 3);
        assert!(status.first_bad_id.is_none());
        assert!(verify_audit_chain(&[]).ok, "空链视为一致（无异常）");
    }

    #[test]
    fn verify_chain_detects_tampering() {
        let e1 = entry(1, AUDIT_GENESIS_HASH, 100, None);
        let mut e2 = entry(2, &e1.hash, 200, None);
        let e3 = entry(3, &e2.hash, 300, None);
        // 篡改 e2 的 actor 而不重算哈希
        e2.actor = "mallory".into();
        let status = verify_audit_chain(&[e1, e2.clone(), e3]);
        assert!(!status.ok);
        assert_eq!(status.first_bad_id, Some(2), "定位到首个断裂条目");
        assert!(status.reason.as_deref().unwrap_or("").contains("篡改"));
    }

    #[test]
    fn verify_chain_detects_deletion() {
        let e1 = entry(1, AUDIT_GENESIS_HASH, 100, None);
        let e2 = entry(2, &e1.hash, 200, None);
        let e3 = entry(3, &e2.hash, 300, None);
        // 删除中间条目：e3.prev_hash 指向 e2.hash，链断
        let status = verify_audit_chain(&[e1, e3]);
        assert!(!status.ok);
        assert_eq!(status.first_bad_id, Some(3));
        assert!(status.reason.as_deref().unwrap_or("").contains("断裂"));
    }

    #[test]
    fn verify_chain_detects_reordering() {
        let e1 = entry(1, AUDIT_GENESIS_HASH, 100, None);
        let e2 = entry(2, &e1.hash, 200, None);
        let status = verify_audit_chain(&[e2, e1]);
        assert!(!status.ok, "乱序必被检出（首条 prev 非创世）");
        assert_eq!(status.first_bad_id, Some(2));
    }
}

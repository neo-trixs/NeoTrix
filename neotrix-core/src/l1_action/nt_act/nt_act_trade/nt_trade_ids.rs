//! 贸易域 ID newtype（R9-P0）——把「同型 ID 互换」缺陷从运行期提到编译期。
//!
//! 设计说明全文：`docs/plans/2026-10-19-r9-id-newtype-deferred-design.md`。
//! P0 只落「定义 + 单测」：零存量改动（无消费者、无签名替换）；
//! P1+（字段/签名/存储边界替换）须按设计文档 §3.2 原子完成，等冻结窗口。
//!
//! 契约：`#[serde(transparent)]` ⇒ JSON/DB 的字节表示与 `String` **完全一致**
//! （无 schema 迁移、无 HTTP 契约变化）——这使 P0 可先行且可随时回退。

use serde::{Deserialize, Serialize};

/// 生成一个贸易域 ID newtype（透明包装 `String`）。
///
/// 每个 newtype 与 `String` 的 serde 表示逐字节一致（`#[serde(transparent)]`），
/// 且**互不可赋值**——这正是 R9 的编译期防互换价值（E0308 拦住动机缺陷类）。
macro_rules! trade_id {
    ($(#[$doc:meta])* $name:ident) => {
        $(#[$doc])*
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
        #[serde(transparent)] // ← 关键：JSON/DB 字节表示零变化
        pub struct $name(String);
        impl $name {
            /// 由任意可转 `String` 的输入构造。
            pub fn new(s: impl Into<String>) -> Self {
                Self(s.into())
            }
            /// 借用为 `&str`（SQL 参数 / 日志 / 比较用）。
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
        impl std::fmt::Display for $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(&self.0)
            }
        }
    };
}

trade_id!(
    /// 采购订单 ID。
    PurchaseOrderId
);
trade_id!(
    /// 采购申请单 ID。
    PurchaseRequestId
);
trade_id!(
    /// 询价单 ID。
    InquiryId
);
trade_id!(
    /// 供应商报价 ID。
    QuoteId
);
trade_id!(
    /// 货运记录 ID。
    ShipmentId
);
trade_id!(
    /// 收款证明 ID。
    PaymentId
);
trade_id!(
    /// 合同 ID。
    ContractId
);
trade_id!(
    /// 供应商 ID。
    SupplierId
);

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::{BTreeSet, HashSet};

    /// 通用往返：断言 serde 表示 = `"<原串>"`（transparent 契约），且往返相等。
    fn 往返<T>(value: T, expect_json: &str)
    where
        T: Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
    {
        let json = serde_json::to_string(&value).expect("serialize");
        assert_eq!(json, expect_json, "transparent 表示须与 String 逐字节一致");
        let back: T = serde_json::from_str(&json).expect("deserialize");
        assert_eq!(back, value, "往返后须相等");
    }

    #[test]
    fn transparent_往返_全八型与_string_逐字节一致() {
        往返(PurchaseOrderId::new("po-1"), "\"po-1\"");
        往返(PurchaseRequestId::new("pr-1"), "\"pr-1\"");
        往返(InquiryId::new("inq-1"), "\"inq-1\"");
        往返(QuoteId::new("q-1"), "\"q-1\"");
        往返(ShipmentId::new("sh-1"), "\"sh-1\"");
        往返(PaymentId::new("pay-1"), "\"pay-1\"");
        往返(ContractId::new("ct-1"), "\"ct-1\"");
        往返(SupplierId::new("sup-1"), "\"sup-1\"");
    }

    #[test]
    fn display_与_as_str_一致() {
        let id = PurchaseOrderId::new("po-42");
        assert_eq!(id.as_str(), "po-42");
        assert_eq!(id.to_string(), "po-42");
        assert_eq!(format!("{id}"), "po-42");
    }

    #[test]
    fn eq_hash_与_排序_可作集合键且序随底层串() {
        let a = ShipmentId::new("sh-1");
        let b = ShipmentId::new("sh-1");
        let c = ShipmentId::new("sh-2");
        assert_eq!(a, b);
        assert_ne!(a, c);
        let mut set = HashSet::new();
        set.insert(a.clone());
        assert!(set.contains(&b), "同值不同实例须命中同一键");
        let mut tree = BTreeSet::new();
        tree.insert(c);
        tree.insert(a);
        assert_eq!(
            tree.iter().next().map(|s| s.as_str()),
            Some("sh-1"),
            "Ord 须按底层串序"
        );
    }

    #[test]
    fn 内嵌结构体_序列化形状不变() {
        #[derive(Debug, PartialEq, Serialize, Deserialize)]
        struct Wrap {
            id: PurchaseOrderId,
            opt: Option<InquiryId>,
        }
        let w: Wrap = serde_json::from_str(r#"{"id":"po-9","opt":"inq-3"}"#).expect("parse");
        assert_eq!(w.id.as_str(), "po-9");
        assert_eq!(w.opt.as_ref().map(|i| i.as_str()), Some("inq-3"));
        assert_eq!(
            serde_json::to_value(&w).expect("to_value"),
            serde_json::json!({"id": "po-9", "opt": "inq-3"}),
            "内嵌时字段形状与裸 String 相同"
        );
    }

    #[test]
    fn null_反序列化为_none() {
        #[derive(Debug, PartialEq, Serialize, Deserialize)]
        struct Wrap {
            opt: Option<QuoteId>,
        }
        let w: Wrap = serde_json::from_str(r#"{"opt":null}"#).expect("parse");
        assert_eq!(w.opt, None);
        assert_eq!(serde_json::to_string(&w).expect("ser"), r#"{"opt":null}"#);
    }
}

//! # nt_neocode_import_map —— 导入幂等映射表（纯规则，E4 地基）
//!
//! ## 为什么需要这张表
//!
//! 两边 ID 体系**不互通**（开码核实）：
//! - 我方规划层派生确定性 `Uuid`（`target_conversation_id`，源会话级稳定）；
//! - `NeobotStore::create_conversation(kind, title, members)` **自生成**
//!   字符串 ID，**不接受**调用方指定 ID。
//!
//! ⇒ 跨 run 的幂等（"重导跳过已存在"）不能靠"ID 相等"实现，
//! 只能靠一张**持久映射**：`source-Uuid → store-ID`。
//! 本模块定义这张表的**纪律**（插入语义、冲突策略、序列化形状），
//! 不碰存储后端（文件放哪、怎么原子写——调用方的事，与 `retention` 同构）。
//!
//! ## 冲突策略（本模块最硬的一条）
//!
//! 同一 source 记第二次、且 store-ID **不同** ⇒ **保留首次**（first-wins），
//! 并如实返回冲突（调用方决定告警还是静默）。理由：
//! 幂等的全部含义是"重导得到同一结果"—— 后写覆盖会让"已存在"的判定
//! 在两次运行间漂移，等于没有幂等。
//!
//! ## Safety
//!
//! 纯数据＋纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

use std::collections::BTreeMap;
use uuid::Uuid;

// ============================================================================
// 映射表
// ============================================================================

/// 源会话 UUID → 会话存储 ID。
///
/// `BTreeMap` 保证序列化**确定性**（按源排序，与调用顺序无关 ——
/// 两次同样的表必须吐出同样的文本，否则"是否变了"没法判）。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ImportMap {
    entries: BTreeMap<String, String>,
}

impl ImportMap {
    pub fn new() -> Self {
        Self::default()
    }

    /// 条目数。
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 查源会话的存储 ID。无 ⇒ `None`（= 还没导入过）。
    pub fn lookup(&self, source: &Uuid) -> Option<&str> {
        self.entries.get(&source.to_string()).map(String::as_str)
    }

    /// 登记。返回裁决（调用方按裁决打日志，不猜）。
    pub fn record(&mut self, source: Uuid, store_id: &str) -> RecordOutcome {
        let key = source.to_string();
        match self.entries.get(&key) {
            None => {
                self.entries.insert(key, store_id.to_string());
                RecordOutcome::Recorded
            }
            Some(existing) if existing == store_id => RecordOutcome::AlreadyMapped,
            Some(existing) => RecordOutcome::ConflictKeptFirst {
                kept: existing.clone(),
            },
        }
    }

    /// 已导入的源集合（供 `plan_batch` 的 `existing` 参数 ——
    /// 把 `Uuid` 集合算出来，不直接暴露内部表）。
    pub fn imported_sources(&self) -> std::collections::HashSet<Uuid> {
        self.entries
            .keys()
            .filter_map(|k| Uuid::parse_str(k).ok())
            .collect()
    }

    /// 序列化（一行一条 `uuid=store-id`，按源排序，**确定性**）。
    pub fn serialize(&self) -> String {
        let mut out = String::new();
        for (k, v) in &self.entries {
            out.push_str(k);
            out.push('=');
            out.push_str(v);
            out.push('\n');
        }
        out
    }

    /// 解析。坏行**跳过并计数**（`filter_lines` 同构：上报数，不静默；
    /// 整档不因一行坏而全废 —— 与 `turns_from_jsonl` 的"整档失败"区分：
    /// 映射表是**运行态缓存**（丢一条最多重导一次），会话文件是**源数据**
    /// （丢一行即结构不全）。两者失败语义不同是故意的。）
    pub fn parse(text: &str) -> (Self, usize) {
        let mut map = ImportMap::new();
        let mut skipped = 0usize;
        for line in text.lines() {
            let t = line.trim();
            if t.is_empty() || t.starts_with('#') {
                continue;
            }
            match t.split_once('=') {
                Some((k, v)) if !k.trim().is_empty() && !v.trim().is_empty() => {
                    // UUID 形状校验：非 UUID 的 key 不进表（防串表污染）。
                    if Uuid::parse_str(k.trim()).is_ok() {
                        map.entries
                            .insert(k.trim().to_string(), v.trim().to_string());
                    } else {
                        skipped += 1;
                    }
                }
                _ => skipped += 1,
            }
        }
        (map, skipped)
    }
}

/// 登记裁决。
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RecordOutcome {
    /// 新登记。
    Recorded,
    /// 已有相同映射（幂等重放，无事发生）。
    AlreadyMapped,
    /// 冲突：保留首次，返回被保留的值。
    ConflictKeptFirst { kept: String },
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;
    use crate::target_conversation_id;
    use crate::AgentKind;

    fn src(id: &str) -> Uuid {
        target_conversation_id(AgentKind::Codex, id)
    }

    // ── 登记 ───────────────────────────────────────────────────────────

    #[test]
    fn record_then_lookup() {
        let mut m = ImportMap::new();
        assert_eq!(m.lookup(&src("a")), None, "未导入过");
        assert_eq!(m.record(src("a"), "store-1"), RecordOutcome::Recorded);
        assert_eq!(m.lookup(&src("a")), Some("store-1"));
    }

    #[test]
    fn reimport_same_is_idempotent() {
        // ★ 幂等重放：同样的登记再来一次，无事发生
        let mut m = ImportMap::new();
        assert_eq!(m.record(src("a"), "store-1"), RecordOutcome::Recorded);
        assert_eq!(m.record(src("a"), "store-1"), RecordOutcome::AlreadyMapped);
        assert_eq!(m.len(), 1);
    }

    #[test]
    fn conflict_keeps_first() {
        // ★ 同一 source 配不同 store-ID ⇒ 保留首次，并如实返回
        let mut m = ImportMap::new();
        assert_eq!(m.record(src("a"), "store-1"), RecordOutcome::Recorded);
        match m.record(src("a"), "store-2") {
            RecordOutcome::ConflictKeptFirst { kept } => assert_eq!(kept, "store-1"),
            other => panic!("expected ConflictKeptFirst, got {other:?}"),
        }
        assert_eq!(m.lookup(&src("a")), Some("store-1"), "首次映射不动");
    }

    // ── 集合导出 ───────────────────────────────────────────────────────

    #[test]
    fn imported_sources_feeds_planner() {
        // 导出的集合可直接喂给 plan_batch 的 existing 参数
        let mut m = ImportMap::new();
        m.record(src("a"), "s1");
        m.record(src("b"), "s2");
        let set = m.imported_sources();
        assert_eq!(set.len(), 2);
        assert!(set.contains(&src("a")));
        assert!(set.contains(&src("b")));
    }

    // ── 序列化 ─────────────────────────────────────────────────────────

    #[test]
    fn serialize_is_deterministic() {
        // 两次同样的表 ⇒ 同样的文本（与插入顺序无关）
        let mut m1 = ImportMap::new();
        m1.record(src("b"), "s2");
        m1.record(src("a"), "s1");
        let mut m2 = ImportMap::new();
        m2.record(src("a"), "s1");
        m2.record(src("b"), "s2");
        assert_eq!(m1.serialize(), m2.serialize());
    }

    #[test]
    fn roundtrip_stable() {
        let mut m = ImportMap::new();
        m.record(src("a"), "s1");
        m.record(src("b"), "s2");
        let (back, skipped) = ImportMap::parse(&m.serialize());
        assert_eq!(skipped, 0);
        assert_eq!(back, m);
    }

    #[test]
    fn parse_skips_bad_lines_and_counts() {
        let text = format!(
            "# 注释行\n\n{}=s1\nnot-a-uuid=s9\nno-equals-here\n=s3\nk4=\n",
            src("a")
        );
        let (m, skipped) = ImportMap::parse(&text);
        assert_eq!(m.len(), 1, "只有合法行进表");
        assert_eq!(m.lookup(&src("a")), Some("s1"));
        // 空行＋注释不计跳过；坏行 4 条（非UUID/无等号/空键/空值）
        assert_eq!(skipped, 4, "跳过数必须上报");
    }

    #[test]
    fn parse_empty_is_empty_map() {
        let (m, skipped) = ImportMap::parse("");
        assert!(m.is_empty());
        assert_eq!(skipped, 0);
    }
}

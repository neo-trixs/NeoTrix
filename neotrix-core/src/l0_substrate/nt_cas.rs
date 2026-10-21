//! Content-Addressed Store — SQLite-backed CAS（layerfs 熔炼，化为已有）。
//!
//! 不变量：
//! - 每个对象由其内容的 SHA-256 唯一标识（content-addressed）
//! - 相同内容只存一份（dedup）
//! - 不可变：写入后不可修改（immutable）
//! - 零拷贝 fork：分支共享未修改的对象

use serde::{Deserialize, Serialize};
use sha2::Digest;
use std::collections::HashMap;

/// 内容哈希（SHA-256 的 hex 前 16 字符，足够去重）
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ContentHash(pub String);

/// 存储条目
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CasEntry {
    pub hash: ContentHash,
    pub size: u64,
    pub ref_count: u32,
}

/// 内存 CAS 实现（生产可换 SQLite 后端）
#[derive(Debug, Clone)]
pub struct ContentAddressedStore {
    objects: HashMap<ContentHash, Vec<u8>>,
    index: HashMap<ContentHash, CasEntry>,
}

impl ContentAddressedStore {
    pub fn new() -> Self {
        Self { objects: HashMap::new(), index: HashMap::new() }
    }

    /// 写入对象（内容寻址；相同内容不重复存储）
    pub fn put(&mut self, content: &[u8]) -> ContentHash {
        let hash = Self::compute_hash(content);
        if !self.objects.contains_key(&hash) {
            self.objects.insert(hash.clone(), content.to_vec());
            self.index.insert(hash.clone(), CasEntry {
                hash: hash.clone(),
                size: content.len() as u64,
                ref_count: 1,
            });
        } else {
            if let Some(entry) = self.index.get_mut(&hash) {
                entry.ref_count += 1;
            }
        }
        hash
    }

    /// 读取对象（零拷贝：返回引用）
    pub fn get(&self, hash: &ContentHash) -> Option<&[u8]> {
        self.objects.get(hash).map(|v| v.as_slice())
    }

    /// 获取条目元数据
    pub fn get_entry(&self, hash: &ContentHash) -> Option<&CasEntry> {
        self.index.get(hash)
    }

    /// 去重率（相同内容合并的比例）
    pub fn dedup_ratio(&self) -> f64 {
        let total: u32 = self.index.values().map(|e| e.ref_count).sum();
        if total == 0 { 0.0 } else {
            1.0 - (self.objects.len() as f64 / total as f64)
        }
    }

    pub fn object_count(&self) -> usize { self.objects.len() }
    pub fn total_logical_size(&self) -> u64 {
        self.index.values().map(|e| e.size * e.ref_count as u64).sum()
    }
    pub fn total_physical_size(&self) -> u64 {
        self.objects.values().map(|v| v.len() as u64).sum()
    }

    fn compute_hash(content: &[u8]) -> ContentHash {
        // 2026-10-21 真修复：此前实现是 **FNV-1a**（64 bit），而本文件头与
        // `ContentHash` 的文档都声称 **SHA-256** ⇒ 记录与实现不一致。
        // 本仓 `sha2` 已是既有依赖（nt_context_shrink 在用）⇒ 不新增依赖。
        // 语义影响：内容寻址的 id 强度从 64 bit 提到 128 bit（取 SHA-256 hex
        // 前 16 字符）；CAS 为**内存态**（`HashMap`，无落盘格式）⇒ 无历史数据
        // 兼容问题。唯一外部消费者 `nt_layer_stack.rs` 只做构造，不依赖具体摘要值。
        let digest = sha2::Sha256::digest(content);
        let hex = format!("{:x}", digest);
        ContentHash(hex[..16].to_string())
    }
}

impl Default for ContentAddressedStore {
    fn default() -> Self { Self::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-10-21 回归：内容摘要必须是**真 SHA-256**（hex 前 16 字符）。
    ///
    /// 钉住已知摘要 ⇒ 若实现退回 FNV-1a（或换别的算法）本测试必红。
    /// SHA-256("hello") = 2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824
    #[test]
    fn content_hash_is_real_sha256_prefix() {
        let mut store = ContentAddressedStore::new();
        let h = store.put(b"hello");
        assert_eq!(
            h.0, "2cf24dba5fb0a30e",
            "内容摘要必须是 SHA-256 的 hex 前 16 字符（文档口径），实际：{}",
            h.0
        );
    }

    #[test]
    fn put_creates_hash() {
        let mut store = ContentAddressedStore::new();
        let h = store.put(b"hello");
        assert_eq!(h.0.len(), 16);
        assert_eq!(store.object_count(), 1);
    }

    #[test]
    fn dedup_identical_content() {
        let mut store = ContentAddressedStore::new();
        let h1 = store.put(b"hello");
        let h2 = store.put(b"hello");
        assert_eq!(h1, h2);
        assert_eq!(store.object_count(), 1);
        assert_eq!(store.get_entry(&h1).unwrap().ref_count, 2);
    }

    #[test]
    fn different_content_different_hash() {
        let mut store = ContentAddressedStore::new();
        let h1 = store.put(b"hello");
        let h2 = store.put(b"world");
        assert_ne!(h1, h2);
        assert_eq!(store.object_count(), 2);
    }

    #[test]
    fn get_returns_content() {
        let mut store = ContentAddressedStore::new();
        let h = store.put(b"hello");
        assert_eq!(store.get(&h), Some(&b"hello"[..]));
    }

    #[test]
    fn dedup_ratio_correct() {
        let mut store = ContentAddressedStore::new();
        store.put(b"a");
        store.put(b"a");
        store.put(b"b");
        // 3 logical, 2 physical → dedup_ratio = 1/3
        assert!((store.dedup_ratio() - 0.333).abs() < 0.01);
    }

    #[test]
    fn physical_size_less_than_logical_with_dedup() {
        let mut store = ContentAddressedStore::new();
        for _ in 0..10 { store.put(b"same content"); }
        assert!(store.total_physical_size() < store.total_logical_size());
    }
}

//! 面片记忆 —— 命名空间 + 点路径 + 惰性默认值（2026-10-29 吸收）
//!
//! ## 补的是哪一格
//!
//! 晶体核心的状态是四层整结构体（`CrystalCore`）：改一个小开关要重写整份 JSON，
//! 也没有「这个值没设过就先落一个缺省值」的机制。本模块补这一格：
//!
//! - **命名空间**：同一棵树上按前缀隔离（`crystal` / `session` / ...）；
//!   `forget_all` 只清自己那一支，不碰别的命名空间；
//! - **点路径**：`display.endocrine` 直达叶子，写入只动叶子、不碰兄弟字段；
//! - **惰性默认值**：`recall_one` 缺省时返回默认值，可选把默认值写回 ——
//!   第一次读就固定口径，后续读者看到同一份；
//! - **按条件保留**：`recall_except` / `forget_except` 按顶层键做差集。
//!
//! ## 与来源实现的语义差异
//!
//! 来源实现（浏览器存储包装）的 `record` 在默认改写模式下用「新对象整体替换
//! 顶层键」，会丢掉兄弟字段；它自己的说明文档却写「只更新该字段」。
//! 本实现按**说明文档的意图**做路径合并，并且：
//!
//! - 中间节点已是标量时返回错误，不静默丢数据；
//! - 删除叶子后向上剪掉变空的父对象（避免留下 `{}` 残壳）。
//!
//! ## 约束
//!
//! 无 unsafe / 无 unwrap / 无 panic：所有失败走 `Result`。
//! 命名空间与路径都做白名单校验（非空段、深度上限），防病态路径把树撑坏。

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;

/// 路径最大段数（防病态深路径）。
const MAX_PATH_DEPTH: usize = 32;

/// 面片记忆 —— 一棵树，所有操作按「命名空间 + 点路径」定位。
///
/// 命名空间用空串表示根；非空时按点分段，等价于在树里加一层前缀。
#[derive(Debug, Clone, Default, Serialize, Deserialize, PartialEq)]
pub struct FacetMemory {
    /// 全树（恒为对象；反序列化后若拿到非对象则归一为空树）。
    #[serde(default, deserialize_with = "deserialize_root")]
    root: Map<String, Value>,
}

/// 命名空间摘要（状态摘要用：命名空间 + 叶子数）。
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FacetScopeSummary {
    /// 命名空间（根命名空间记作 `root`）。
    pub namespace: String,
    /// 该命名空间下的叶子数（对象不算叶子，数组算一个叶子）。
    pub leaves: usize,
}

impl FacetMemory {
    /// 空树。
    pub fn new() -> Self {
        Self::default()
    }

    /// 从 JSON 值恢复（非对象输入记空树，不报错）。
    pub fn from_value(value: Value) -> Self {
        match value {
            Value::Object(map) => Self { root: map },
            _ => Self::default(),
        }
    }

    /// 导出整棵树。
    pub fn to_value(&self) -> Value {
        Value::Object(self.root.clone())
    }

    /// 写入一个路径。
    ///
    /// `rewrite = true`：直接覆盖该叶子（兄弟字段保留）；
    /// `rewrite = false`：仅当路径已存在时写入，否则不动（返回 `false`）。
    ///
    /// 返回是否真的写入。路径非法或中间节点是标量时返回错误。
    pub fn record(
        &mut self,
        namespace: &str,
        path: &str,
        value: Value,
        rewrite: bool,
    ) -> Result<bool, String> {
        let segs = resolve(namespace, path)?;
        if !rewrite && get_in(&self.root, &segs).is_some() {
            return Ok(false);
        }
        set_in(&mut self.root, &segs, value)?;
        Ok(true)
    }

    /// 非破坏性更新：路径已存在才写入（合并语义，兄弟字段保留）；
    /// 路径不存在则不动并返回 `false`。
    ///
    /// 与 `record(.., false)` 的区别：后者是「缺省才写」（惰性默认值），
    /// 本方法是「已存在才写」（不复活已删除的记忆）。
    pub fn update(&mut self, namespace: &str, path: &str, value: Value) -> Result<bool, String> {
        let segs = resolve(namespace, path)?;
        if get_in(&self.root, &segs).is_none() {
            return Ok(false);
        }
        set_in(&mut self.root, &segs, value)?;
        Ok(true)
    }

    /// 读一个路径；缺省时返回默认值。
    ///
    /// `record_default = true` 时把默认值写回该路径 —— 第一次读就固定口径，
    /// 后续读者（包括别的进程）看到的是同一份值。
    pub fn recall_one(
        &mut self,
        namespace: &str,
        path: &str,
        default: Value,
        record_default: bool,
    ) -> Result<Value, String> {
        let segs = resolve(namespace, path)?;
        if let Some(found) = get_in(&self.root, &segs) {
            return Ok(found.clone());
        }
        if record_default {
            self.record(namespace, path, default.clone(), true)?;
        }
        Ok(default)
    }

    /// 批量读取；`defaults` 按路径给默认值，缺项按 `null` 处理。
    pub fn recall(
        &mut self,
        namespace: &str,
        paths: &[&str],
        defaults: &BTreeMap<String, Value>,
        record_defaults: bool,
    ) -> Result<BTreeMap<String, Value>, String> {
        let mut out = BTreeMap::new();
        for path in paths {
            let default = defaults.get(*path).cloned().unwrap_or(Value::Null);
            out.insert(
                (*path).to_string(),
                self.recall_one(namespace, path, default, record_defaults)?,
            );
        }
        Ok(out)
    }

    /// 读一个路径（不改写）。缺省返回 `None`。
    pub fn get(&self, namespace: &str, path: &str) -> Result<Option<Value>, String> {
        let segs = resolve(namespace, path)?;
        Ok(get_in(&self.root, &segs).cloned())
    }

    /// 路径是否存在。
    pub fn has(&self, namespace: &str, path: &str) -> Result<bool, String> {
        Ok(self.get(namespace, path)?.is_some())
    }

    /// 读布尔值；缺失或类型不对时返回默认值。
    pub fn get_bool(&self, namespace: &str, path: &str, default: bool) -> bool {
        match self.get(namespace, path) {
            Ok(Some(Value::Bool(v))) => v,
            _ => default,
        }
    }

    /// 整个命名空间（对象）。命名空间不存在时返回空对象。
    pub fn recall_all(&self, namespace: &str) -> Value {
        match namespace_object(&self.root, namespace) {
            Some(map) => Value::Object(map.clone()),
            None => Value::Object(Map::new()),
        }
    }

    /// 命名空间下除指定顶层键之外的全部内容（对象）。
    pub fn recall_except(&self, namespace: &str, keys: &[&str]) -> Value {
        let mut out = Map::new();
        if let Some(map) = namespace_object(&self.root, namespace) {
            for (key, value) in map {
                if !keys.iter().any(|skip| skip == key) {
                    out.insert(key.clone(), value.clone());
                }
            }
        }
        Value::Object(out)
    }

    /// 删除若干路径；返回实际删除的条数。
    ///
    /// 删掉叶子后向上剪掉变空的父对象，不留下 `{}` 残壳。
    pub fn forget(&mut self, namespace: &str, paths: &[&str]) -> Result<usize, String> {
        let mut removed = 0;
        for path in paths {
            let segs = resolve(namespace, path)?;
            if remove_in(&mut self.root, &segs) {
                removed += 1;
            }
        }
        Ok(removed)
    }

    /// 只保留指定顶层键，其余删除；返回删除的顶层条目数。
    pub fn forget_except(&mut self, namespace: &str, keep: &[&str]) -> Result<usize, String> {
        let mut doomed = Vec::new();
        if let Some(map) = namespace_object(&self.root, namespace) {
            for key in map.keys() {
                if !keep.iter().any(|k| k == key) {
                    doomed.push(key.clone());
                }
            }
        }
        let mut removed = 0;
        for key in doomed {
            let full = join_path(namespace, &key);
            let segs = parse_path(&full)?;
            if remove_in(&mut self.root, &segs) {
                removed += 1;
            }
        }
        Ok(removed)
    }

    /// 清空整个命名空间（`condition = false` 时不动）。返回是否执行。
    pub fn forget_all(&mut self, namespace: &str, condition: bool) -> bool {
        if !condition {
            return false;
        }
        let segs = match parse_namespace(namespace) {
            Ok(segs) => segs,
            Err(_) => return false,
        };
        if segs.is_empty() {
            self.root.clear();
            return true;
        }
        remove_in(&mut self.root, &segs);
        true
    }

    /// 命名空间下的叶子数。
    pub fn facet_count(&self, namespace: &str) -> usize {
        namespace_object(&self.root, namespace)
            .map(count_leaves)
            .unwrap_or(0)
    }

    /// 命名空间摘要（状态摘要直接带这一条）。
    pub fn summary(&self, namespace: &str) -> FacetScopeSummary {
        let name = namespace.trim();
        FacetScopeSummary {
            namespace: if name.is_empty() {
                "root".to_string()
            } else {
                name.to_string()
            },
            leaves: self.facet_count(namespace),
        }
    }
}

// ── 路径与树操作 ────────────────────────────────────────────────────────

/// 解析命名空间（允许空串 = 根）。
fn parse_namespace(raw: &str) -> Result<Vec<String>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(Vec::new());
    }
    parse_path(trimmed)
}

/// 解析点路径：非空、无空段、深度受限。
fn parse_path(raw: &str) -> Result<Vec<String>, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("路径不能为空".to_string());
    }
    let segs: Vec<String> = trimmed
        .split('.')
        .map(|seg| seg.trim().to_string())
        .collect();
    if segs.iter().any(|seg| seg.is_empty()) {
        return Err(format!("路径不能含空段（连续点或首尾点）：{raw}"));
    }
    if segs.len() > MAX_PATH_DEPTH {
        return Err(format!(
            "路径过深（{} 段，上限 {MAX_PATH_DEPTH}）：{raw}",
            segs.len()
        ));
    }
    Ok(segs)
}

/// 命名空间 + 相对路径 = 绝对路径段。
fn resolve(namespace: &str, path: &str) -> Result<Vec<String>, String> {
    let mut segs = parse_namespace(namespace)?;
    segs.extend(parse_path(path)?);
    Ok(segs)
}

fn join_path(namespace: &str, key: &str) -> String {
    let ns = namespace.trim();
    if ns.is_empty() {
        key.to_string()
    } else {
        format!("{ns}.{key}")
    }
}

/// 取命名空间对应的对象。
fn namespace_object<'a>(root: &'a Map<String, Value>, namespace: &str) -> Option<&'a Map<String, Value>> {
    let segs = parse_namespace(namespace).ok()?;
    if segs.is_empty() {
        return Some(root);
    }
    match get_in(root, &segs) {
        Some(Value::Object(map)) => Some(map),
        _ => None,
    }
}

fn get_in<'a>(map: &'a Map<String, Value>, segs: &[String]) -> Option<&'a Value> {
    let (head, rest) = segs.split_first()?;
    let value = map.get(head)?;
    if rest.is_empty() {
        return Some(value);
    }
    match value {
        Value::Object(child) => get_in(child, rest),
        _ => None,
    }
}

fn set_in(map: &mut Map<String, Value>, segs: &[String], value: Value) -> Result<(), String> {
    let (head, rest) = match segs.split_first() {
        Some(parts) => parts,
        None => return Err("路径不能为空".to_string()),
    };
    if rest.is_empty() {
        map.insert(head.clone(), value);
        return Ok(());
    }
    if !map.contains_key(head) {
        map.insert(head.clone(), Value::Object(Map::new()));
    }
    match map.get_mut(head) {
        Some(Value::Object(child)) => set_in(child, rest, value),
        Some(_) => Err(format!("路径冲突：{head} 已是标量，不能写入其子路径")),
        None => Err(format!("路径冲突：{head} 在写入过程中消失")),
    }
}

fn remove_in(map: &mut Map<String, Value>, segs: &[String]) -> bool {
    let (head, rest) = match segs.split_first() {
        Some(parts) => parts,
        None => return false,
    };
    if rest.is_empty() {
        return map.remove(head).is_some();
    }
    let mut prune = false;
    let removed = match map.get_mut(head) {
        Some(Value::Object(child)) => {
            let hit = remove_in(child, rest);
            prune = hit && child.is_empty();
            hit
        }
        _ => false,
    };
    if prune {
        map.remove(head);
    }
    removed
}

fn count_leaves(map: &Map<String, Value>) -> usize {
    map.values()
        .map(|value| match value {
            Value::Object(child) => count_leaves(child),
            _ => 1,
        })
        .sum()
}

/// 反序列化根：只接受对象，其余记空树（旧文件/坏文件不致命）。
fn deserialize_root<'de, D>(deserializer: D) -> Result<Map<String, Value>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let value = Value::deserialize(deserializer)?;
    match value {
        Value::Object(map) => Ok(map),
        _ => Ok(Map::new()),
    }
}

#[cfg(test)]
mod facet_memory_tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn nested_record_merges_and_keeps_siblings() {
        let mut mem = FacetMemory::new();
        assert!(mem.record("", "profile.name", json!("Alice"), true).unwrap());
        assert!(mem.record("", "profile.age", json!(30), true).unwrap());
        assert!(mem.record("", "profile.age", json!(31), true).unwrap());
        assert_eq!(
            mem.recall_all(""),
            json!({"profile": {"name": "Alice", "age": 31}})
        );
    }

    #[test]
    fn non_destructive_update_does_not_resurrect_missing() {
        let mut mem = FacetMemory::new();
        mem.record("", "keep", json!(1), true).unwrap();
        assert!(!mem.update("", "missing", json!(2)).unwrap());
        assert!(!mem.has("", "missing").unwrap());
        assert!(mem.update("", "keep", json!(3)).unwrap());
        assert_eq!(mem.get("", "keep").unwrap(), Some(json!(3)));
    }

    #[test]
    fn recall_one_materializes_default_only_when_asked() {
        let mut mem = FacetMemory::new();
        let value = mem.recall_one("settings", "theme", json!("light"), false).unwrap();
        assert_eq!(value, json!("light"));
        assert!(!mem.has("settings", "theme").unwrap());

        let value = mem.recall_one("settings", "theme", json!("light"), true).unwrap();
        assert_eq!(value, json!("light"));
        assert_eq!(mem.recall_all("settings"), json!({"theme": "light"}));
    }

    #[test]
    fn namespaces_are_isolated_and_forget_all_is_scoped() {
        let mut mem = FacetMemory::new();
        mem.record("app1", "config.theme", json!("light"), true).unwrap();
        mem.record("app2", "config.theme", json!("dark"), true).unwrap();
        assert_eq!(mem.recall_all("app1"), json!({"config": {"theme": "light"}}));
        assert_eq!(mem.recall_all("app2"), json!({"config": {"theme": "dark"}}));

        assert!(mem.forget_all("app1", true));
        assert_eq!(mem.recall_all("app1"), json!({}));
        assert_eq!(mem.recall_all("app2"), json!({"config": {"theme": "dark"}}));
    }

    #[test]
    fn forget_all_condition_false_is_noop() {
        let mut mem = FacetMemory::new();
        mem.record("ns", "k", json!(1), true).unwrap();
        assert!(!mem.forget_all("ns", false));
        assert_eq!(mem.recall_all("ns"), json!({"k": 1}));
    }

    #[test]
    fn recall_except_and_forget_except_work_on_top_level_keys() {
        let mut mem = FacetMemory::new();
        mem.record("", "keep.a", json!(1), true).unwrap();
        mem.record("", "drop.b", json!(2), true).unwrap();
        mem.record("", "drop.c", json!(3), true).unwrap();

        assert_eq!(mem.recall_except("", &["drop"]), json!({"keep": {"a": 1}}));

        let removed = mem.forget_except("", &["keep"]).unwrap();
        assert_eq!(removed, 1, "drop 是一整个顶层键，只算一条");
        assert_eq!(mem.recall_all(""), json!({"keep": {"a": 1}}));
    }

    #[test]
    fn forget_prunes_empty_ancestors_but_keeps_used_ones() {
        let mut mem = FacetMemory::new();
        mem.record("", "a.b.c", json!(1), true).unwrap();
        mem.record("", "a.d", json!(2), true).unwrap();
        assert_eq!(mem.forget("", &["a.b.c"]).unwrap(), 1);
        assert_eq!(mem.recall_all(""), json!({"a": {"d": 2}}), "空的 b 被剪掉");

        assert_eq!(mem.forget("", &["a.d"]).unwrap(), 1);
        assert_eq!(mem.recall_all(""), json!({}), "a 也变空 ⇒ 一起剪掉");
    }

    #[test]
    fn invalid_paths_are_rejected() {
        let mut mem = FacetMemory::new();
        assert!(mem.record("", "", json!(1), true).is_err());
        assert!(mem.record("", "a..b", json!(1), true).is_err());
        assert!(mem.record("", ".a", json!(1), true).is_err());
        assert!(mem.record("", "a.", json!(1), true).is_err());
        let too_deep = (0..=MAX_PATH_DEPTH)
            .map(|i| format!("s{i}"))
            .collect::<Vec<_>>()
            .join(".");
        assert!(mem.record("", &too_deep, json!(1), true).is_err());
    }

    #[test]
    fn scalar_intermediate_is_an_error_not_data_loss() {
        let mut mem = FacetMemory::new();
        mem.record("", "a", json!(1), true).unwrap();
        let err = mem.record("", "a.b", json!(2), true).unwrap_err();
        assert!(err.contains("路径冲突"), "错误应点名冲突：{err}");
        assert_eq!(mem.get("", "a").unwrap(), Some(json!(1)), "原值必须保住");
    }

    #[test]
    fn recall_batch_fills_defaults_and_records_when_asked() {
        let mut mem = FacetMemory::new();
        mem.record("", "language", json!("zh"), true).unwrap();
        let mut defaults = BTreeMap::new();
        defaults.insert("language".to_string(), json!("en"));
        defaults.insert("timezone".to_string(), json!("UTC"));

        let got = mem
            .recall("", &["language", "timezone"], &defaults, true)
            .unwrap();
        assert_eq!(got.get("language"), Some(&json!("zh")));
        assert_eq!(got.get("timezone"), Some(&json!("UTC")));
        assert_eq!(mem.get("", "timezone").unwrap(), Some(json!("UTC")));
    }

    #[test]
    fn serde_roundtrip_keeps_tree_and_summary() {
        let mut mem = FacetMemory::new();
        mem.record("crystal", "display.endocrine", json!(true), true)
            .unwrap();
        mem.record("crystal", "display.facets", json!(true), true)
            .unwrap();
        let text = serde_json::to_string(&mem).unwrap();
        let back: FacetMemory = serde_json::from_str(&text).unwrap();
        assert_eq!(back, mem);
        assert_eq!(
            back.summary("crystal"),
            FacetScopeSummary {
                namespace: "crystal".to_string(),
                leaves: 2
            }
        );
        assert_eq!(back.summary("").namespace, "root");
    }

    #[test]
    fn non_object_payload_is_normalized_to_empty_tree() {
        let mem = FacetMemory::from_value(json!([1, 2, 3]));
        assert_eq!(mem.recall_all(""), json!({}));
        let mem = FacetMemory::from_value(json!({"a": 1}));
        assert_eq!(mem.recall_all(""), json!({"a": 1}));
    }
}

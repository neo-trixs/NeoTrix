//! ScanEngine — 分类扫描 (吸收 PureMac CLI CategoryScanner + GUI ScanEngine)
//!
//! 域: NT-ACT · 层: L1 Action
//! 输出 CleanableItem 列表；每项带 path/size/selected_by_default。
//!
//! 2026-10-21（吸收 tobi/disktree, MIT）：加了两样 ——
//! 1. 每项带**可回收原因**（`ReclaimReason`），从名字与兄弟上下文判
//!    （`target` 需同层有 `Cargo.toml` 才算编译产物）；
//! 2. [`scan_tree`] 能扫**任意根目录**，不必是固定的目标表 —— 固定表只认
//!    已知缓存路径，任意树扫描认的是"这一坨东西是什么、能不能再生"。

use std::path::{Path, PathBuf};

use super::catalog::{targets_for, trash_roots, Target};
use super::classify::{classify_dir, DataKind, ReclaimReason};
use super::exclusions::excludes;
use super::locations::normalize;
use super::safety::{can_remove, has_symlink_component};
use super::shared::{calculate_age_days, calculate_disk_usage, calculate_directory_size};

/// 可清理项 (对齐 CleanableItem / ScanItem)
#[derive(Debug, Clone)]
pub struct CleanableItem {
    pub name: String,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub category: String,
    pub selected: bool,
    pub age_days: u32,
    pub tool: String,
    /// 空间为什么能拿回来 (吸收 disktree 的 `Reclaim`)；判不出时为 `None`。
    pub reclaim: Option<ReclaimReason>,
}

/// 任意根目录扫描出的一条可回收候选。
#[derive(Debug, Clone)]
pub struct TreeCandidate {
    pub path: PathBuf,
    pub name: String,
    /// 这个目录是什么种类。
    pub kind: DataKind,
    /// 空间为什么能拿回来。
    pub reason: ReclaimReason,
    /// 落盘占用 (删掉之后真正回来的空间)。
    pub disk_bytes: u64,
    /// 表观大小 (`ls -l` 看到的)。
    pub apparent_bytes: u64,
    pub age_days: u32,
}

/// 单类别扫描结果
#[derive(Debug, Clone)]
pub struct CategoryResult {
    pub id: String,
    pub title: String,
    pub items: Vec<CleanableItem>,
}

impl CategoryResult {
    pub fn total_bytes(&self) -> u64 {
        self.items.iter().map(|i| i.size_bytes).sum()
    }
    pub fn selected_bytes(&self) -> u64 {
        self.items
            .iter()
            .filter(|i| i.selected)
            .map(|i| i.size_bytes)
            .sum()
    }
}

/// 最小可报告大小 (1 KiB)
pub const MIN_SIZE: u64 = 1024;

/// 扫描一类 (trash 特殊路径)
pub fn scan_category(id: &str, title: &str, home: &Path, excluded: &[PathBuf]) -> CategoryResult {
    if id == "trash" {
        return scan_trash(title, home, excluded);
    }
    let home_buf = home.to_path_buf();
    let targets = targets_for(id, &home_buf);
    let mut items = Vec::new();
    for t in &targets {
        for path in collect_candidate_paths(t) {
            if let Some(item) = measure_item(&path, id, title, t, home, excluded) {
                items.push(item);
            }
        }
    }
    // 去重: 更短路径优先 (父目录先于子项)
    items = dedupe(items);
    CategoryResult {
        id: id.to_string(),
        title: title.to_string(),
        items,
    }
}

fn collect_candidate_paths(t: &Target) -> Vec<PathBuf> {
    if !t.contents {
        return t.paths.clone();
    }
    let mut out = Vec::new();
    for root in &t.paths {
        if has_symlink_component(root) {
            continue;
        }
        if let Ok(rd) = std::fs::read_dir(root) {
            for e in rd.flatten() {
                out.push(e.path());
            }
        }
    }
    out
}

fn measure_item(
    path: &Path,
    id: &str,
    title: &str,
    t: &Target,
    home: &Path,
    excluded: &[PathBuf],
) -> Option<CleanableItem> {
    if has_symlink_component(path) {
        return None;
    }
    let meta = std::fs::symlink_metadata(path).ok()?;
    let age_days = calculate_age_days(&meta);
    // 过滤用表观大小（1 KiB 门槛按逻辑长度判），报告用落盘占用 ——
    // 后者才是删完之后真正回来的空间。
    let apparent = if meta.is_dir() {
        calculate_directory_size(path)
    } else {
        meta.len()
    };
    if apparent < MIN_SIZE {
        return None;
    }
    let size = calculate_disk_usage(path);
    // 预过滤: 排除表 + 凭据 + provider (不强制 allow-list — 清理阶段再过)
    if excludes(path, excluded) {
        return None;
    }
    if let Some(reason) = can_remove(path, home, excluded, false).reason() {
        if matches!(
            reason,
            "symlink"
                | "config/credentials dir"
                | "cloud/provider state"
                | "excluded"
                | "protected root"
                | "protected system path"
                | "another user's files"
        ) {
            return None;
        }
    }
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned());
    Some(CleanableItem {
        name: name.clone(),
        path: path.to_path_buf(),
        size_bytes: size,
        category: id.to_string(),
        selected: t.selected_by_default,
        age_days,
        tool: title.to_string(),
        reclaim: reclaim_for_path(path),
    })
}

/// 从路径本身判它的可回收原因；自己的名字判不出时看父目录的名字。
///
/// 父目录这一层是必要的：`Library/Caches/Homebrew` 的名字认不出，
/// 而它的父目录 `Caches` 认得出。
fn reclaim_for_path(path: &Path) -> Option<ReclaimReason> {
    let own = path.file_name()?.to_string_lossy().into_owned();
    if let Some(reason) = super::classify::reclaim_of(&own, DataKind::Other, |_| false) {
        return Some(reason);
    }
    let parent_name = path.parent()?.file_name()?.to_string_lossy().into_owned();
    super::classify::reclaim_of(&parent_name, DataKind::Other, |_| false)
}

fn scan_trash(title: &str, home: &Path, excluded: &[PathBuf]) -> CategoryResult {
    let home_buf = home.to_path_buf();
    let mut items = Vec::new();
    for root in trash_roots(&home_buf) {
        if has_symlink_component(&root) {
            continue;
        }
        let Ok(rd) = std::fs::read_dir(&root) else {
            continue;
        };
        let mut children: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
        children.sort();
        for path in children {
            if has_symlink_component(&path) || excludes(&path, excluded) {
                continue;
            }
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            let size = if meta.is_dir() {
                calculate_directory_size(&path)
            } else {
                meta.len()
            };
            if size < MIN_SIZE {
                continue;
            }
            // 报告用落盘占用（删掉真正回来的空间），过滤仍按表观大小。
            let disk_bytes = calculate_disk_usage(&path);
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default();
            items.push(CleanableItem {
                name,
                path,
                size_bytes: disk_bytes,
                category: "trash".into(),
                selected: true,
                age_days: calculate_age_days(&meta),
                tool: title.to_string(),
                reclaim: Some(ReclaimReason::Trash),
            });
        }
    }
    items = dedupe(items);
    CategoryResult {
        id: "trash".into(),
        title: title.to_string(),
        items,
    }
}

/// 路径去重: 规范化后，已接受父路径则跳过子路径
fn dedupe(items: Vec<CleanableItem>) -> Vec<CleanableItem> {
    let mut ordered: Vec<CleanableItem> = items;
    ordered.sort_by_key(|i| i.path.as_os_str().len());
    let mut accepted: Vec<PathBuf> = Vec::new();
    let mut seen: Vec<PathBuf> = Vec::new();
    let mut out = Vec::new();
    for item in ordered {
        let canon = normalize(&item.path);
        if seen.contains(&canon) {
            continue;
        }
        if accepted.iter().any(|a| canon.starts_with(a) || *a == canon) {
            // 子路径已被父覆盖
            continue;
        }
        seen.push(canon.clone());
        accepted.push(canon);
        out.push(item);
    }
    out
}

/// 扫描全部有效类别
pub fn scan_all(home: &Path, excluded: &[PathBuf]) -> Vec<CategoryResult> {
    super::catalog::VALID_IDS
        .iter()
        .filter_map(|id| {
            let title = super::catalog::CATEGORY_TITLES
                .iter()
                .find(|(i, _)| i == id)
                .map(|(_, t)| *t)?;
            let r = scan_category(id, title, home, excluded);
            if r.items.is_empty() {
                None
            } else {
                Some(r)
            }
        })
        .collect()
}

/// 任意根目录下的可回收候选，按落盘占用从大到小排。
///
/// 与 [`scan_category`] 的分工：那一张是**已知目标表**（dev/junk/ai/trash），
/// 只认固定路径；这一张认的是**树本身** —— 目录叫什么、旁边有没有清单文件、
/// 里面是不是缓存。任何树都能扫。
///
/// 候选**不嵌套**：认出可回收原因的目录就是一条候选，不再往里走 ——
/// 缓存目录里的东西随缓存一起算，总额才是真的空间。
pub fn scan_tree(root: &Path, min_bytes: u64) -> Vec<TreeCandidate> {
    let mut out = Vec::new();
    let mut seen = std::collections::HashSet::new();
    walk_tree(root, DataKind::Other, None, &mut seen, &mut out, min_bytes);
    // 大的在前：清理工具先让人看最大的那几坨。
    out.sort_by_key(|c| std::cmp::Reverse(c.disk_bytes));
    out
}

/// 递归走树，找可回收的目录。
// `min_bytes` 在叶节点判据（第 342 行）里被读；clippy 的 only_used_in_recursion
// 只看直接函数体、不跟进条件分支 ⇒ 此处按规则豁免。
#[allow(clippy::only_used_in_recursion)]
fn walk_tree(
    dir: &Path,
    parent_kind: DataKind,
    parent_reclaim: Option<ReclaimReason>,
    seen: &mut std::collections::HashSet<(u64, u64)>,
    out: &mut Vec<TreeCandidate>,
    min_bytes: u64,
) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let entries: Vec<_> = entries.flatten().collect();
    // 同层名字 —— 兄弟上下文判据要用（`target` 需要同层有 `Cargo.toml`）。
    let names: Vec<String> = entries
        .iter()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    let has_sibling = |wanted: &str| names.iter().any(|n| n.eq_ignore_ascii_case(wanted));

    for entry in entries {
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            // 链接本身不是候选（它在别处）。
            continue;
        }
        if !meta.is_dir() {
            continue;
        }
        let name = entry.file_name().to_string_lossy().into_owned();
        let classified = classify_dir(&name, parent_kind, has_sibling);
        let kind = if classified.kind == DataKind::Other {
            parent_kind
        } else {
            classified.kind
        };
        let reason = classified.reclaim.or(parent_reclaim);
        if let Some(reason) = reason {
            let disk_bytes = calculate_disk_usage(&path);
            if disk_bytes >= min_bytes {
                out.push(TreeCandidate {
                    path: path.clone(),
                    name,
                    kind,
                    reason,
                    disk_bytes,
                    apparent_bytes: calculate_directory_size(&path),
                    age_days: calculate_age_days(&meta),
                });
            }
            // 候选之下不再走：里面的东西随它一起算。
            continue;
        }
        walk_tree(&path, kind, reason, seen, out, min_bytes);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_scan_dev_finds_npm_cache() {
        let dir = TempDir::new().unwrap();
        let home = dir.path().to_path_buf();
        let npm = home.join(".npm/_cacache");
        std::fs::create_dir_all(&npm).unwrap();
        std::fs::write(npm.join("blob"), vec![0u8; 4096]).unwrap();
        let r = scan_category("dev", "Dev Tools", &home, &[]);
        assert!(r.items.iter().any(|i| i.path.ends_with("_cacache")));
        assert!(r.total_bytes() >= 4096);
    }

    #[test]
    fn test_dedupe_parent_wins() {
        // 2026-10-12 修：原写法硬编码 `/tmp/x` 与 `/tmp/x/y`，而 `dedupe` 内部
        // 会 `normalize()`（= `canonicalize()`，失败才回落原样）。
        // ⇒ 只要 `/tmp/x` 在本机**恰好存在**，它就被解析成 `/private/tmp/x`：
        //   ① 排序按规范化后长度 ⇒ 子路径反而排到前面；
        //   ② 前缀关系断裂 ⇒ 父子都留下，`d.len()` 变 2。
        // 实测本机 `/tmp/x` 存在（14:12 创建）⇒ 该测试是**环境依赖**的，
        // 且它正是 `check-test-baseline.sh --strict` 判红的唯一一条。
        // ⇒ 改用 `TempDir`：两个路径同在一个真实目录下，canonicalize 后前缀关系必然保持。
        let dir = TempDir::new().unwrap();
        let parent = dir.path().join("x");
        let child = parent.join("y");
        std::fs::create_dir_all(&child).unwrap();

        let items = vec![
            CleanableItem {
                name: "a".into(),
                path: parent.clone(),
                size_bytes: 100,
                category: "dev".into(),
                selected: true,
                age_days: 0,
                tool: "t".into(),
                reclaim: None,
            },
            CleanableItem {
                name: "b".into(),
                path: child,
                size_bytes: 50,
                category: "dev".into(),
                selected: true,
                age_days: 0,
                tool: "t".into(),
                reclaim: None,
            },
        ];
        let d = dedupe(items);
        assert_eq!(d.len(), 1);
        assert!(d[0].path.ends_with("x"));
    }

    #[test]
    fn test_skips_small_files() {
        let dir = TempDir::new().unwrap();
        let home = dir.path().to_path_buf();
        let npm = home.join(".npm/_cacache");
        std::fs::create_dir_all(&npm).unwrap();
        std::fs::write(npm.join("tiny"), b"x").unwrap(); // < 1KiB
        let r = scan_category("dev", "Dev Tools", &home, &[]);
        assert!(r.items.is_empty());
    }

    #[test]
    fn test_scan_tree_finds_build_output_beside_cargo_toml() {
        let dir = TempDir::new().unwrap();
        let proj = dir.path().join("proj");
        std::fs::create_dir_all(proj.join("target/debug")).unwrap();
        std::fs::write(proj.join("Cargo.toml"), b"[package]\n").unwrap();
        std::fs::write(proj.join("target/debug/bin"), vec![0u8; 8192]).unwrap();

        let found = scan_tree(dir.path(), 1024);
        let target = found.iter().find(|c| c.name == "target");
        assert!(target.is_some(), "没认出 target: {found:?}");
        assert_eq!(target.expect("target").reason, ReclaimReason::BuildOutput);
    }

    #[test]
    fn test_scan_tree_ignores_target_without_cargo_toml() {
        // 没有 Cargo.toml 同伴 ⇒ `target` 只是普通目录，不判可回收。
        let dir = TempDir::new().unwrap();
        let proj = dir.path().join("proj");
        std::fs::create_dir_all(proj.join("target/debug")).unwrap();
        std::fs::write(proj.join("target/debug/bin"), vec![0u8; 8192]).unwrap();

        let found = scan_tree(dir.path(), 1024);
        assert!(
            !found.iter().any(|c| c.name == "target"),
            "误判: {found:?}"
        );
    }

    #[test]
    fn test_scan_tree_candidates_do_not_nest() {
        // 缓存里的缓存只报外层 —— 总额才是真的空间。
        let dir = TempDir::new().unwrap();
        let outer = dir.path().join(".cache");
        std::fs::create_dir_all(outer.join("inner")).unwrap();
        std::fs::write(outer.join("inner/f"), vec![0u8; 8192]).unwrap();

        let found = scan_tree(dir.path(), 1024);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].name, ".cache");
        assert_eq!(found[0].reason, ReclaimReason::Regenerable);
    }

    #[test]
    fn test_scan_tree_sorts_largest_first() {
        let dir = TempDir::new().unwrap();
        let small = dir.path().join(".cache/small");
        std::fs::create_dir_all(&small).unwrap();
        std::fs::write(small.join("f"), vec![0u8; 4096]).unwrap();
        let big = dir.path().join("target");
        std::fs::create_dir_all(&big).unwrap();
        std::fs::write(dir.path().join("Cargo.toml"), b"[package]\n").unwrap();
        std::fs::write(big.join("f"), vec![0u8; 1024 * 1024]).unwrap();

        let found = scan_tree(dir.path(), 1024);
        assert!(found.len() >= 2, "{found:?}");
        assert!(
            found[0].disk_bytes >= found[1].disk_bytes,
            "没按大小排序: {found:?}"
        );
    }
}

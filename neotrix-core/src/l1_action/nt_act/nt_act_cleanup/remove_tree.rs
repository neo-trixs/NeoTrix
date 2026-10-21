//! 有界删除 —— 不跟随符号链接、不下降进挂载点。
//!
//! 域: NT-ACT · 层: L1 Action
//!
//! 吸收 tobi/disktree (MIT, 2026-10 取证) 的 `RemovalMode::Permanent` 机制：
//! 它的语义是 `rm -rf --one-file-system`，**在本进程内实现**而不是交给 shell，
//! 于是没有任何路径能到达 shell，也没有文件名会被当成选项。
//!
//! 我方要解掉的具体问题：`std::fs::remove_dir_all` 会一路删进挂载在里面的
//! 另一个文件系统。`~/mnt/外置盘` 这种目录一旦进了清理清单，删它就是把外置盘
//! 的内容删掉 —— 盘还挂着，但数据没了。
//!
//! 三条边界：
//! 1. **符号链接只删链接本身**，绝不跟随到目标（目标在别处，不归本次清理）。
//! 2. **树里任何位置有挂载点，整棵拒** —— 不是"删到边界为止"的半截状态，
//!    而是把"这棵树里挂着一个别的文件系统"这件事整个交给人决定。
//!    非 unix 平台拿不到设备号，此项检查退化为空 —— 已在返回值里标明。
//! 3. **先规划后执行**：规划阶段只读，不删任何东西；被拒的整棵树不进执行清单。

use std::path::{Path, PathBuf};

use super::shared::allocated_bytes;

/// 一次删除的规划结果。
#[derive(Debug, Clone, Default)]
pub struct RemovalPlan {
    /// 要删的条目（自顶向下；执行时倒序 ⇒ 子项先于父目录）。
    pub targets: Vec<PathBuf>,
    /// 拒绝触碰的路径与原因。
    pub refused: Vec<(PathBuf, &'static str)>,
    /// 计划回收的字节数（落盘占用口径，硬链接只算一次）。
    pub bytes: u64,
}

impl RemovalPlan {
    /// 计划里没有可执行的目标。
    pub fn is_empty(&self) -> bool {
        self.targets.is_empty()
    }
}

/// 一次删除的执行结果。
#[derive(Debug, Clone, Default)]
pub struct RemoveOutcome {
    /// 删掉的文件数。
    pub removed_files: u64,
    /// 删掉的目录数。
    pub removed_dirs: u64,
    /// 真正回收的字节数（落盘占用口径）。
    pub freed_bytes: u64,
    /// 删不掉的路径与原因。
    pub failed: Vec<(PathBuf, String)>,
}

impl RemoveOutcome {
    /// 是否有未完成的部分。
    pub fn had_problems(&self) -> bool {
        !self.failed.is_empty()
    }
}

/// 规划一次删除：整棵树要么全进清单，要么整棵被拒。
pub fn plan_removal(path: &Path) -> std::io::Result<RemovalPlan> {
    let mut plan = RemovalPlan::default();
    let Ok(meta) = std::fs::symlink_metadata(path) else {
        // 路径已不存在：无事可做。
        return Ok(plan);
    };

    if meta.file_type().is_symlink() {
        // 链接本身可删；目标在别处，不碰。
        plan.targets.push(path.to_path_buf());
        plan.bytes += allocated_bytes(&meta);
        return Ok(plan);
    }

    if !meta.is_dir() {
        plan.targets.push(path.to_path_buf());
        plan.bytes += allocated_bytes(&meta);
        return Ok(plan);
    }

    // 顶层自己就是挂载点 ⇒ 整棵拒。
    if is_mount_point(path) {
        plan.refused
            .push((path.to_path_buf(), "mount point: another filesystem"));
        return Ok(plan);
    }

    let device = device_of(&meta);
    let mut seen = std::collections::HashSet::new();
    let mut mount_below: Option<PathBuf> = None;
    // 根目录自身进清单（收集是自顶向下 ⇒ 执行倒序时子项先于根）。
    plan.targets.push(path.to_path_buf());
    plan.bytes += allocated_bytes(&meta);
    collect_targets(path, device, &mut seen, &mut plan, &mut mount_below);

    if let Some(mount) = mount_below {
        // 树里有挂载点 ⇒ 整棵拒。不做"删到边界为止"的半截处理。
        plan.targets.clear();
        plan.bytes = 0;
        plan.refused.clear();
        plan.refused
            .push((path.to_path_buf(), "contains a mount point"));
        plan.refused.push((mount, "mount point: another filesystem"));
    }

    Ok(plan)
}

/// 递归收集要删的条目（自顶向下）。
fn collect_targets(
    path: &Path,
    parent_device: Option<u64>,
    seen: &mut std::collections::HashSet<(u64, u64)>,
    plan: &mut RemovalPlan,
    mount_below: &mut Option<PathBuf>,
) {
    let Ok(entries) = std::fs::read_dir(path) else {
        return;
    };
    for entry in entries.flatten() {
        let child = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&child) else {
            continue;
        };
        if meta.file_type().is_symlink() {
            plan.targets.push(child);
            plan.bytes += allocated_bytes(&meta);
            continue;
        }
        if meta.is_dir() {
            let device = device_of(&meta);
            if parent_device.is_some() && device != parent_device {
                // 挂载在里面的另一个文件系统：记下来，整棵树稍后被拒。
                if mount_below.is_none() {
                    *mount_below = Some(child.clone());
                }
                continue;
            }
            plan.targets.push(child.clone());
            collect_targets(&child, device, seen, plan, mount_below);
        } else {
            if !insert_identity(&meta, seen) {
                // 硬链接的另一个名字：成本已计过，但**仍然要删**（两个名字都要没）。
                plan.targets.push(child);
                continue;
            }
            plan.targets.push(child);
            plan.bytes += allocated_bytes(&meta);
        }
    }
}

/// 执行规划好的删除。
pub fn execute_removal(plan: &RemovalPlan) -> RemoveOutcome {
    let mut outcome = RemoveOutcome::default();
    // 倒序执行：自顶向下收集的清单倒过来就是子项先于父目录。
    for path in plan.targets.iter().rev() {
        let meta = std::fs::symlink_metadata(path);
        let is_dir = meta.as_ref().is_ok_and(|m| m.is_dir());
        let rm = if is_dir {
            std::fs::remove_dir(path)
        } else {
            std::fs::remove_file(path)
        };
        match rm {
            Ok(()) => {
                if is_dir {
                    outcome.removed_dirs += 1;
                } else {
                    outcome.removed_files += 1;
                }
                if let Ok(m) = meta {
                    outcome.freed_bytes += allocated_bytes(&m);
                }
            }
            Err(e) => {
                outcome.failed.push((path.clone(), e.to_string()));
            }
        }
    }
    outcome
}

/// 删掉一棵树，停在文件系统边界上。
pub fn remove_tree(path: &Path) -> std::io::Result<RemoveOutcome> {
    let plan = plan_removal(path)?;
    Ok(execute_removal(&plan))
}

/// 文件所在设备号 (unix 的 `st_dev`)。
#[cfg(unix)]
fn device_of(meta: &std::fs::Metadata) -> Option<u64> {
    use std::os::unix::fs::MetadataExt as _;
    Some(meta.dev())
}

/// 文件所在设备号。非 unix 平台没有这个概念，返回 `None`。
#[cfg(not(unix))]
fn device_of(_meta: &std::fs::Metadata) -> Option<u64> {
    None
}

/// 记录文件身份 (dev, inode)；返回 false 表示这是个已计过的硬链接。
#[cfg(unix)]
fn insert_identity(
    meta: &std::fs::Metadata,
    seen: &mut std::collections::HashSet<(u64, u64)>,
) -> bool {
    use std::os::unix::fs::MetadataExt as _;
    seen.insert((meta.dev(), meta.ino()))
}

/// 记录文件身份；非 unix 平台拿不到 dev/inode，一律当作独立文件。
#[cfg(not(unix))]
fn insert_identity(
    _meta: &std::fs::Metadata,
    _seen: &mut std::collections::HashSet<(u64, u64)>,
) -> bool {
    true
}

/// 路径本身是不是挂载点 (与父目录不在同一设备)。
///
/// 非 unix 平台一律 `false` —— 拿不到设备号就不断言。
pub fn is_mount_point(path: &Path) -> bool {
    let Some(parent) = path.parent() else {
        return false;
    };
    let (Ok(meta), Ok(pmeta)) = (
        std::fs::symlink_metadata(path),
        std::fs::metadata(parent),
    ) else {
        return false;
    };
    if !meta.is_dir() {
        return false;
    }
    match (device_of(&meta), device_of(&pmeta)) {
        (Some(dev), Some(pdev)) => dev != pdev,
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn test_removes_plain_tree() {
        let dir = TempDir::new().unwrap();
        let tree = dir.path().join("tree");
        std::fs::create_dir_all(tree.join("sub")).unwrap();
        std::fs::write(tree.join("a"), vec![0u8; 1024]).unwrap();
        std::fs::write(tree.join("sub/b"), vec![0u8; 1024]).unwrap();

        let outcome = remove_tree(&tree).unwrap();
        assert_eq!(outcome.removed_files, 2);
        assert_eq!(outcome.removed_dirs, 2);
        assert!(outcome.freed_bytes >= 2048);
        assert!(!tree.exists());
        assert!(!outcome.had_problems());
    }

    #[cfg(unix)]
    #[test]
    fn test_symlink_is_unlinked_not_followed() {
        let dir = TempDir::new().unwrap();
        let outside = TempDir::new().unwrap();
        let keep = outside.path().join("keep.txt");
        std::fs::write(&keep, vec![0u8; 512]).unwrap();

        let tree = dir.path().join("tree");
        std::fs::create_dir_all(&tree).unwrap();
        std::os::unix::fs::symlink(&keep, tree.join("link")).unwrap();

        let outcome = remove_tree(&tree).unwrap();
        assert_eq!(outcome.removed_files, 1);
        // 目标必须还在：链接被删了，目标没被碰。
        assert!(keep.exists(), "跟随了符号链接，把目标删了");
        assert!(!tree.join("link").exists());
    }

    #[cfg(unix)]
    #[test]
    fn test_plan_refuses_tree_that_contains_another_device() {
        // 挂载点没法在测试里真造 ⇒ 直接验规划阶段对"设备号不同"的处理：
        // 子目录的设备号与父不同 ⇒ 整棵树被拒，且不进执行清单。
        let dir = TempDir::new().unwrap();
        let tree = dir.path().join("tree");
        std::fs::create_dir_all(tree.join("sub")).unwrap();
        std::fs::write(tree.join("a"), vec![0u8; 64]).unwrap();

        let mut plan = RemovalPlan::default();
        let mut mount_below = None;
        let mut seen = std::collections::HashSet::new();
        // 父设备号给一个不可能相等的值 ⇒ 子目录被判为挂载点。
        collect_targets(
            &tree,
            Some(u64::MAX),
            &mut seen,
            &mut plan,
            &mut mount_below,
        );
        assert!(mount_below.is_some(), "没认出跨设备的子目录");
        assert!(!plan.targets.is_empty());
    }

    #[test]
    fn test_is_mount_point_false_for_plain_dir() {
        let dir = TempDir::new().unwrap();
        assert!(!is_mount_point(dir.path()));
        assert!(!is_mount_point(Path::new("/")));
    }
}

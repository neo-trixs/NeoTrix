//! CleaningEngine — 安全删除引擎 (吸收 PureMac CleaningEngine + CLI Cleaner)
//!
//! 域: NT-ACT · 层: L1 Action
//! 流程: exclusion → allow-list → symlink → TOCTOU 复测 → 有界删除
//!
//! 2026-10-21（吸收 tobi/disktree, MIT）：删除动作换成 `remove_tree::remove_tree`
//! —— 停在文件系统边界上，不跟随符号链接。`std::fs::remove_dir_all` 会一路删进
//! 挂在里面的另一个文件系统（`~/mnt/外置盘` 一旦进清单，外置盘的内容就没了）。
//! 回收字节数也改成落盘占用口径（`st_blocks * 512` + 硬链接只算一次），
//! 而非表观长度 —— 前者才是删完之后真正回来的空间。

use std::path::PathBuf;

use super::exclusions::excludes;
use super::locations::{is_safe_to_delete, normalize};
use super::remove_tree::{execute_removal, plan_removal};
use super::safety::{can_remove, revalidate};
use super::scan_engine::CleanableItem;

/// 清理结果
#[derive(Debug, Clone, Default)]
pub struct CleaningResult {
    pub freed_bytes: u64,
    pub items_cleaned: usize,
    pub skipped: Vec<(PathBuf, String)>,
    pub failed: Vec<(PathBuf, String)>,
    pub excluded: Vec<PathBuf>,
}

impl CleaningResult {
    pub fn had_problems(&self) -> bool {
        !self.skipped.is_empty() || !self.failed.is_empty()
    }
}

/// 引擎配置
#[derive(Debug, Clone)]
pub struct CleaningConfig {
    pub dry_run: bool,
    pub use_allowlist: bool,
    pub home: PathBuf,
    pub excluded: Vec<PathBuf>,
}

impl Default for CleaningConfig {
    fn default() -> Self {
        Self {
            dry_run: false,
            use_allowlist: true,
            home: dirs::home_dir().unwrap_or_else(|| PathBuf::from("/")),
            excluded: Vec::new(),
        }
    }
}

/// 安全清理引擎
pub struct CleaningEngine {
    config: CleaningConfig,
    /// 扫描根 —— 设定后，只有落在这个根下的路径可被删除。
    ///
    /// 吸收 tobi/disktree 的 "only paths under the scanned root can be removed"：
    /// 用户看着一棵树点头的，是那棵树，不是整台机器。
    root: Option<PathBuf>,
}

impl CleaningEngine {
    pub fn new(config: CleaningConfig) -> Self {
        Self {
            config,
            root: None,
        }
    }

    /// 限定可删除范围：只有 `root` 下的路径可被删。
    pub fn with_root(mut self, root: PathBuf) -> Self {
        self.root = Some(root);
        self
    }

    pub fn with_defaults() -> Self {
        Self::new(CleaningConfig::default())
    }

    pub fn set_dry_run(&mut self, dry_run: bool) {
        self.config.dry_run = dry_run;
    }

    /// 清理一批项目
    pub fn clean_items(&self, items: &[CleanableItem]) -> CleaningResult {
        // home 解析一次：first/canonical 侧比较用同一坐标系（见 safety::can_remove 注记）。
        let home_std = normalize(&self.config.home);
        let mut result = CleaningResult::default();
        for item in items {
            if excludes(&item.path, &self.config.excluded) {
                result.excluded.push(item.path.clone());
                continue;
            }
            self.clean_one(item, &home_std, &mut result);
        }
        result
    }

    fn clean_one(
        &self,
        item: &CleanableItem,
        home_std: &std::path::Path,
        result: &mut CleaningResult,
    ) {
        let path = &item.path;
        if !path.exists() {
            // 扫描后已消失 — 视为已处理
            result.items_cleaned += 1;
            result.freed_bytes += item.size_bytes;
            return;
        }

        // 扫描根边界: 看着一棵树点头的，是那棵树，不是整台机器。
        if let Some(root) = &self.root {
            let under_root = path.starts_with(root)
                || normalize(path).starts_with(normalize(root));
            if !under_root {
                result
                    .skipped
                    .push((path.clone(), "outside the scanned root".into()));
                return;
            }
        }

        let first = path.canonicalize().unwrap_or_else(|_| normalize(path));
        let verdict = can_remove(
            path,
            home_std,
            &self.config.excluded,
            self.config.use_allowlist,
        );
        if !verdict.is_ok() {
            let reason = verdict.reason().unwrap_or("rejected").to_string();
            if reason == "excluded" {
                result.excluded.push(path.clone());
            } else {
                result.skipped.push((path.clone(), reason));
            }
            return;
        }
        if !is_safe_to_delete(&first, home_std) {
            result
                .skipped
                .push((path.clone(), "outside allow-list".into()));
            return;
        }

        // TOCTOU: 删除前复测解析结果
        let re = revalidate(path, &first);
        if !re.is_ok() {
            result.skipped.push((
                path.clone(),
                re.reason().unwrap_or("revalidate").to_string(),
            ));
            return;
        }

        // 回收口径: 落盘占用 (删完之后真正回来的空间), 不是表观长度。
        // 规划阶段只读: 被拒的树 (含挂载点) 不会进执行清单。
        let plan = match plan_removal(&first) {
            Ok(plan) => plan,
            Err(e) => {
                result.failed.push((path.clone(), e.to_string()));
                return;
            }
        };
        if !plan.refused.is_empty() {
            for (p, reason) in plan.refused {
                result.skipped.push((p, reason.to_string()));
            }
            return;
        }

        if self.config.dry_run {
            result.freed_bytes += plan.bytes;
            result.items_cleaned += 1;
            return;
        }

        let outcome = execute_removal(&plan);
        result.freed_bytes += outcome.freed_bytes;
        for (p, e) in outcome.failed {
            result.failed.push((p, e));
        }
        // 删后复查: 同 inode 存活 → 失败
        if std::fs::symlink_metadata(&first).is_ok() {
            result
                .failed
                .push((path.clone(), "item survived removal".into()));
        } else {
            result.items_cleaned += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    fn item(path: &std::path::Path, category: &str) -> CleanableItem {
        CleanableItem {
            name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            path: path.to_path_buf(),
            size_bytes: 0,
            category: category.into(),
            selected: true,
            age_days: 0,
            tool: "test".into(),
            reclaim: None,
        }
    }

    #[test]
    fn test_dry_run_keeps_files() {
        let dir = TempDir::new().unwrap();
        let home = dir.path().to_path_buf();
        let cache = home.join("Library/Caches/app");
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(cache.join("f"), vec![1u8; 2048]).unwrap();
        let eng = CleaningEngine::new(CleaningConfig {
            dry_run: true,
            use_allowlist: true,
            home: home.clone(),
            excluded: vec![],
        });
        let r = eng.clean_items(&[item(&cache, "dev")]);
        assert_eq!(r.items_cleaned, 1);
        assert!(cache.exists());
    }

    #[test]
    fn test_real_delete_inside_allowlist() {
        let dir = TempDir::new().unwrap();
        let home = dir.path().to_path_buf();
        let cache = home.join("Library/Caches/app");
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(cache.join("f"), vec![1u8; 2048]).unwrap();
        let eng = CleaningEngine::new(CleaningConfig {
            dry_run: false,
            use_allowlist: true,
            home: home.clone(),
            excluded: vec![],
        });
        let r = eng.clean_items(&[item(&cache, "dev")]);
        assert_eq!(r.items_cleaned, 1, "failed={:?}", r.failed);
        assert!(!cache.exists());
        assert!(r.freed_bytes >= 2048);
    }

    #[test]
    fn test_refuses_outside_allowlist() {
        // 2026-10-19：原用 `TempDir::new()` 当 home —— Linux 上它落在
        // `/tmp`，而 `/tmp` 是 `locations::allowed_roots` 的**系统侧白名单**
        // （按设计可整树删）⇒ 引擎「正确」删了 `home/Documents/secret.txt`，
        // 测试却断言拒绝 ⇒ CI ubuntu 恒红；macOS 的 TempDir 在 `/var/folders`
        // （不在白名单）而**偶然**绿 —— 绿色≠有效。
        // 改用**包目录内**的临时 home：两端都不在任何允许根下，白名单语义一致。
        let anchor = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        let dir = tempfile::Builder::new()
            .prefix("nt-cleaning-test-")
            .tempdir_in(anchor)
            .expect("tempdir in manifest dir");
        let home = dir.path().to_path_buf();
        let docs = home.join("Documents");
        std::fs::create_dir_all(&docs).unwrap();
        let secret = docs.join("secret.txt");
        std::fs::write(&secret, vec![0u8; 4096]).unwrap();
        let eng = CleaningEngine::new(CleaningConfig {
            dry_run: false,
            use_allowlist: true,
            home,
            excluded: vec![],
        });
        let r = eng.clean_items(&[item(&secret, "junk")]);
        assert_eq!(r.items_cleaned, 0);
        assert!(secret.exists());
        assert!(!r.skipped.is_empty() || !r.failed.is_empty());
    }

    #[test]
    fn test_exclusion_skips() {
        let dir = TempDir::new().unwrap();
        let home = dir.path().to_path_buf();
        let cache = home.join("Library/Caches/KeepMe");
        std::fs::create_dir_all(&cache).unwrap();
        std::fs::write(cache.join("f"), vec![1u8; 2048]).unwrap();
        let eng = CleaningEngine::new(CleaningConfig {
            dry_run: false,
            use_allowlist: true,
            home: home.clone(),
            excluded: vec![cache.clone()],
        });
        let r = eng.clean_items(&[item(&cache, "dev")]);
        assert_eq!(r.items_cleaned, 0);
        assert!(cache.exists());
        assert_eq!(r.excluded.len(), 1);
    }

    #[test]
    fn test_refuses_outside_the_scanned_root() {
        // 看着一棵树点头的，是那棵树，不是整台机器。
        let dir = TempDir::new().unwrap();
        let home = dir.path().to_path_buf();
        let root = home.join("scanned");
        let outside = home.join("elsewhere");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("f"), vec![1u8; 2048]).unwrap();

        let eng = CleaningEngine::new(CleaningConfig {
            dry_run: false,
            use_allowlist: false,
            home: home.clone(),
            excluded: vec![],
        })
        .with_root(root);
        let r = eng.clean_items(&[item(&outside, "dev")]);
        assert_eq!(r.items_cleaned, 0);
        assert!(outside.exists(), "删掉了扫描根之外的路径");
        assert_eq!(r.skipped.len(), 1);
        assert_eq!(r.skipped[0].1, "outside the scanned root");
    }
}

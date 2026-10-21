//! Cache Detector - 缓存检测器
//!
//! 检测各类开发工具、浏览器、应用的缓存
//! 域: NT-WORLD (虚空探索者)
//! 层: L2 Perception

use std::path::{Path, PathBuf};

// 目录大小与文件计数走 L1 清理子系统的单一事实源 (经本层 facade 转出)。
// 口径: 不跟随符号链接, 与清理子系统一致。此处不再保留本地副本。
use super::super::l1_facade::{calculate_directory_size, count_files};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CacheType {
    NodeJs,
    Python,
    Rust,
    Go,
    Xcode,
    Browser,
    Homebrew,
    Docker,
    System,
}

#[derive(Debug, Clone)]
pub struct CacheInfo {
    pub name: String,
    pub cache_type: CacheType,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub file_count: u64,
    pub last_modified: Option<std::time::SystemTime>,
    pub safe_to_clean: bool,
}

fn get_last_modified(path: &Path) -> Option<std::time::SystemTime> {
    std::fs::metadata(path).ok().and_then(|m| m.modified().ok())
}

struct CacheEntry {
    name: String,
    cache_type: CacheType,
    path_resolver: Box<dyn Fn() -> Option<PathBuf>>,
    safe_to_clean: bool,
}

pub struct CacheDetector {
    cache_registry: Vec<CacheEntry>,
}

impl CacheDetector {
    pub fn new() -> Self {
        let mut d = Self { cache_registry: Vec::new() };
        d.init_cache_registry();
        d
    }

    fn init_cache_registry(&mut self) {
        let home = dirs::home_dir().unwrap_or_default();
        let entries: Vec<(&str, CacheType, Box<dyn Fn() -> Option<PathBuf>>, bool)> = vec![
            ("npm", CacheType::NodeJs, Box::new({ let h = home.clone(); move || Some(h.join(".npm")) }), true),
            ("yarn", CacheType::NodeJs, Box::new({ let h = home.clone(); move || Some(h.join(".cache/yarn")) }), true),
            ("pip", CacheType::Python, Box::new({ let h = home.clone(); move || Some(h.join("Library/Caches/pip")) }), true),
            ("cargo-registry", CacheType::Rust, Box::new({ let h = home.clone(); move || Some(h.join(".cargo/registry")) }), true),
            ("go-build", CacheType::Go, Box::new({ let h = home.clone(); move || Some(h.join("Library/Caches/go-build")) }), true),
            ("xcode-derived", CacheType::Xcode, Box::new({ let h = home.clone(); move || Some(h.join("Library/Developer/Xcode/DerivedData")) }), true),
            ("chrome", CacheType::Browser, Box::new({ let h = home.clone(); move || Some(h.join("Library/Caches/Google/Chrome")) }), true),
            ("safari", CacheType::Browser, Box::new({ let h = home.clone(); move || Some(h.join("Library/Caches/com.apple.Safari")) }), true),
            ("firefox", CacheType::Browser, Box::new({ let h = home.clone(); move || Some(h.join("Library/Caches/Firefox")) }), true),
            ("brew-cli", CacheType::Homebrew, Box::new(|| {
                std::process::Command::new("brew").arg("--cache").output().ok()
                    .and_then(|o| String::from_utf8(o.stdout).ok()).map(|s| PathBuf::from(s.trim()))
            }), true),
            ("docker-cli", CacheType::Docker, Box::new(|| {
                std::process::Command::new("docker").args(["system", "info", "--format", "{{.DockerRootDir}}"]).output().ok()
                    .and_then(|o| String::from_utf8(o.stdout).ok()).map(|s| PathBuf::from(s.trim()))
            }), false),
        ];
        for (name, cache_type, resolver, safe) in entries {
            self.cache_registry.push(CacheEntry { name: name.into(), cache_type, path_resolver: resolver, safe_to_clean: safe });
        }
    }

    pub fn detect_all(&self) -> Vec<CacheInfo> {
        let mut caches: Vec<CacheInfo> = self.cache_registry.iter().filter_map(|entry| {
            let path = (entry.path_resolver)()?;
            if !path.exists() { return None; }
            let size = calculate_directory_size(&path);
            let file_count = count_files(&path) as u64;
            Some(CacheInfo {
                name: entry.name.clone(), cache_type: entry.cache_type.clone(),
                path: path.clone(), size_bytes: size, file_count,
                last_modified: get_last_modified(&path), safe_to_clean: entry.safe_to_clean,
            })
        }).collect();
        caches.sort_by_key(|b| std::cmp::Reverse(b.size_bytes));
        caches
    }

    pub fn _detect_by_type(&self, cache_type: &CacheType) -> Vec<CacheInfo> {
        self.detect_all().into_iter().filter(|c| &c.cache_type == cache_type).collect()
    }
}

impl Default for CacheDetector { fn default() -> Self { Self::new() } }

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detector_new() {
        let d = CacheDetector::new();
        assert!(!d.cache_registry.is_empty());
    }

    #[test]
    fn test_detect_all() {
        let d = CacheDetector::new();
        let caches = d.detect_all();
        for c in &caches {
            assert!(!c.name.is_empty());
        }
    }

    #[test]
    fn test_measurement_uses_unified_symlink_policy() {
        // 目录大小与文件计数走 L1 清理子系统的统一口径：不跟随符号链接。
        // 若本文件放回本地副本（跟随链接的旧口径），本测试会红。
        let dir = tempfile::TempDir::new().unwrap();
        let outside = tempfile::TempDir::new().unwrap();
        let big = outside.path().join("big.bin");
        std::fs::write(&big, vec![7u8; 64 * 1024]).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(&big, dir.path().join("link")).unwrap();

        // 链接只算自身（目标路径字符串的长度），不算目标内容。
        assert!(
            calculate_directory_size(dir.path()) < 64 * 1024,
            "跟随了符号链接: size={}",
            calculate_directory_size(dir.path())
        );
        #[cfg(unix)]
        assert_eq!(count_files(dir.path()), 1);
    }
}

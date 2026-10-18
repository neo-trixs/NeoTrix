//! neotrix-memmap — memmap2 OUT-OF-LAYER safe wrapper crate.
//!
//! ## 为什么需要这个 crate
//!
//! R-P1 (`#![forbid(unsafe_code)]`) 门禁下，neotrix-core 不得包含任何 `unsafe` 代码。
//! memmap2 的文件映射构造全是 `unsafe fn`（0.9.11 源码实证），无法在 neotrix-core 内使用。
//!
//! 本 crate 是 memmap2 的专用封装层：
//! - crate 级放行 unsafe：scope 被物理限制在本 crate 内部
//! - 对外只暴露 safe 接口，供 neotrix-core 等上层调用
//! - 上层 crate (neotrix-core) 保持 `#![forbid(unsafe_code)]` 不受影响
//!
//! ## 先例
//!
//! `neotrix-sysctl` 采用同一模式（crate 级 allow + 书面理由）。

#![allow(unsafe_code, reason = "OUT-OF-LAYER crate: memmap2 mmap syscalls require unsafe; confined to this crate, neotrix-core remains forbid(unsafe_code)")]

/// Safe wrapper over memmap2::Mmap.
///
/// 提供只读文件映射的 safe 接口。所有 unsafe 操作封装在本模块内。
#[derive(Debug)]
pub struct SafeMmap {
    inner: memmap2::Mmap,
}

impl SafeMmap {
    /// 创建只读文件映射。
    ///
    /// # Errors
    /// 文件不存在、权限不足或映射失败时返回 Err。
    pub fn map_file(path: &std::path::Path) -> Result<Self, String> {
        let file = std::fs::File::open(path).map_err(|e| format!("open {}: {e}", path.display()))?;
        let mmap = unsafe { memmap2::Mmap::map(&file) }
            .map_err(|e| format!("mmap {}: {e}", path.display()))?;
        Ok(Self { inner: mmap })
    }

    /// 获取映射的字节切片。
    pub fn as_slice(&self) -> &[u8] {
        &self.inner[..]
    }

    /// 获取映射长度。
    pub fn len(&self) -> usize {
        self.inner.len()
    }

    /// 是否为空映射。
    pub fn is_empty(&self) -> bool {
        self.inner.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_map_nonexistent_file_returns_err() {
        let result = SafeMmap::map_file(std::path::Path::new("/nonexistent/file"));
        assert!(result.is_err());
    }

    #[test]
    fn test_map_real_file() {
        let dir = std::env::temp_dir().join(format!("neotrix-memmap-test-{}", std::process::id()));
        let path = dir.join("test.bin");
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(&path, b"hello mmap").unwrap();
        let mmap = SafeMmap::map_file(&path).expect("mmap should succeed");
        assert_eq!(mmap.as_slice(), b"hello mmap");
        assert!(!mmap.is_empty());
        assert_eq!(mmap.len(), 10);
        std::fs::remove_file(&path).ok();
        std::fs::remove_dir(&dir).ok();
    }
}

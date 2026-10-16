//! `nt_store_backend` — 存储后端选择器框架（SIM-65）。
//!
//! URL-scheme 分派（SeaORM `DbBackend::is_prefix_of` 熔炼，设计参考）：
//! `sqlite:` / `file:` / 裸路径 / `:memory:` 收敛为 SQLite（唯一已实现后端）；
//! `postgresql://`（及 `postgres://`）显式拒绝并指路 SIM-65（fail-closed，
//! 不静默当成文件名建库——那会建出一个叫 `postgresql:...` 的 SQLite 文件）。
//!
//! 零新依赖：async 改写（sqlx 引入 + 全 store 异步化）是 SIM-65b 实现阶段事。
//! 本文件是纯分派，`NeobotStore::open` 行为零变更（本轮不改任何调用方）。

#![forbid(unsafe_code)]

use crate::nt_error::NtBotError;

/// 存储后端（现仅 SQLite；Postgres 位是显式缺口，不是沉默）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NtDbBackend {
    /// 文件 SQLite（`open(path)` 即达）。
    SqliteFile(String),
    /// 内存 SQLite（测试/探针）。
    SqliteMemory,
}

impl NtDbBackend {
    /// 由 URL 选后端。`None`/空 ⇒ 默认文件库（调用方传 `data_dir/store.sqlite`
    /// 既有语义不变）。
    pub fn from_url(url: Option<&str>) -> Result<Self, NtBotError> {
        let url = url.map(str::trim).unwrap_or("");
        if url.is_empty() {
            return Err(NtBotError::Invalid(
                "store URL 为空：传 None 或有效 sqlite 路径（SIM-65）".to_owned(),
            ));
        }
        if url == ":memory:" {
            return Ok(Self::SqliteMemory);
        }
        if let Some(rest) = url
            .strip_prefix("sqlite:")
            .or_else(|| url.strip_prefix("file:"))
        {
            let path = rest.trim();
            if path.is_empty() {
                return Err(NtBotError::Invalid("sqlite URL 路径为空".to_owned()));
            }
            if path == ":memory:" {
                return Ok(Self::SqliteMemory);
            }
            return Ok(Self::SqliteFile(path.to_owned()));
        }
        let lower = url.to_ascii_lowercase();
        if lower.starts_with("postgresql://") || lower.starts_with("postgres://") {
            return Err(NtBotError::Invalid(
                "Postgres 后端尚未实现（SIM-65b/c）：先用 SQLite；强行建库会静默错库，故拒绝"
                    .to_owned(),
            ));
        }
        // 裸路径：历史语义（`open(path)` 直达文件）。
        Ok(Self::SqliteFile(url.to_owned()))
    }

    /// 回到 `NeobotStore::open` 要的路径串（`SqliteMemory` → `:memory:`）。
    pub fn open_path(&self) -> String {
        match self {
            Self::SqliteFile(p) => p.clone(),
            Self::SqliteMemory => ":memory:".to_owned(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_收敛到sqlite() {
        assert_eq!(
            NtDbBackend::from_url(Some("sqlite:/data/store.sqlite")).expect("sqlite scheme"),
            NtDbBackend::SqliteFile("/data/store.sqlite".into())
        );
        assert_eq!(
            NtDbBackend::from_url(Some("/data/store.sqlite")).expect("裸路径"),
            NtDbBackend::SqliteFile("/data/store.sqlite".into())
        );
        assert_eq!(
            NtDbBackend::from_url(Some(":memory:")).expect("内存"),
            NtDbBackend::SqliteMemory
        );
        assert_eq!(
            NtDbBackend::from_url(Some("sqlite::memory:")).expect("scheme 内存"),
            NtDbBackend::SqliteMemory
        );
    }

    #[test]
    fn 空与pg被拒且指路() {
        assert!(NtDbBackend::from_url(None).is_err());
        assert!(NtDbBackend::from_url(Some("  ")).is_err());
        let err =
            NtDbBackend::from_url(Some("postgresql://u:p@h:5432/db")).expect_err("PG 必须显式拒绝");
        assert!(err.to_string().contains("SIM-65"), "须指路：{err}");
    }

    #[test]
    fn open_path往返() {
        assert_eq!(
            NtDbBackend::SqliteFile("/x/y.sqlite".into()).open_path(),
            "/x/y.sqlite"
        );
        assert_eq!(NtDbBackend::SqliteMemory.open_path(), ":memory:");
    }
}

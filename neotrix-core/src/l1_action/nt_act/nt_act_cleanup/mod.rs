//! NT-ACT Cleanup - 清理执行层
//!
//! 安全删除、缓存清理、开发工具清理
//! 域: NT-ACT (行动执行者)
//! 层: L1 Action
//!
//! 吸收 PureMac (MIT) 能力:
//! - `locations` — allow-list / 云 provider 拒绝根
//! - `exclusions` — 用户排除表 (持久化)
//! - `safety` — 符号链接 + 凭据 + TOCTOU 复测
//! - `catalog` — dev/junk/ai/trash 分类目标
//! - `scan_engine` — 分类扫描 → CleanableItem
//! - `cleaning_engine` — allow-list 守卫下的安全删除
//!
//! 吸收 tobi/disktree (MIT, 2026-10) 能力:
//! - `classify` — 可回收原因分类 + 兄弟上下文判据
//! - `remove_tree` — 有界删除 (不跟随符号链接 / 不跨文件系统)
//! - `scan_engine::scan_tree` — 任意根目录的树扫描 + 排序
//! - `shared::calculate_disk_usage` — 落盘占用口径 (硬链接只算一次)

pub mod cache_cleaner;
pub mod catalog;
pub mod classify;
pub mod cleaning_engine;
pub mod dev_tool_cleaner;
pub mod exclusions;
pub mod locations;
pub mod remove_tree;
pub mod safe_deleter;
pub mod safety;
pub mod scan_engine;
pub mod shared;

pub use classify::{DataKind, ReclaimReason};
pub use cleaning_engine::{CleaningConfig, CleaningEngine, CleaningResult};
pub use exclusions::CleanupExclusions;
pub use remove_tree::{plan_removal, RemoveOutcome, RemovalPlan};
pub use scan_engine::{
    scan_all, scan_category, scan_tree, CategoryResult, CleanableItem, TreeCandidate,
};
pub use shared::*;

//! 分类 — 目录"是什么" 与 "空间能不能拿回来" (吸收 tobi/disktree classify.rs)
//!
//! 域: NT-ACT · 层: L1 Action
//!
//! 清理工具要回答两个问题："这是什么" 与 "它能不能删"。本模块给这两个问题
//! 一套**从名字与兄弟上下文**出发的判据：
//!
//! - **名字单独不可信时要求兄弟上下文**：`target` 只有在同层有 `Cargo.toml`
//!   时才算编译产物；`node_modules` 只有在同层有 `package.json` 时才算可重装依赖。
//!   没有同伴就不判 —— 宁可漏判，不可误判。
//! - **可回收原因沿目录向下继承**：缓存目录里的东西都随缓存一起可回收，
//!   所以子项不再逐个判。
//!
//! 吸收来源: tobi/disktree (MIT, 2026-10 取证) —— `crates/disktree-core/src/classify.rs`
//! 的 `Category` / `Reclaim` 二分与"兄弟上下文"判据。本文件按我方平台重写，
//! 并补入我方自己的缓存名 (`.sccache` / `target`)。

use serde::{Deserialize, Serialize};

/// 目录是什么种类 —— 供展示与上下文判据用。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DataKind {
    /// 源码与检出。
    Code,
    /// Agent 写入的空间：worktree、沙箱、实验。
    AgentScratch,
    /// 编译器、包管理器及其安装。
    Toolchain,
    /// 同步客户端拥有的目录。
    Synced,
    /// 版本库对象库。
    Git,
    /// 影音与模型。
    Media,
    /// 文档、下载与桌面。
    Documents,
    /// 缓存与可再生的状态。
    Cache,
    /// 认不出来。
    Other,
}

impl DataKind {
    /// 展示名。
    pub const fn label(self) -> &'static str {
        match self {
            Self::Code => "code",
            Self::AgentScratch => "agent scratch",
            Self::Toolchain => "toolchain",
            Self::Synced => "synced",
            Self::Git => "git",
            Self::Media => "media",
            Self::Documents => "documents",
            Self::Cache => "cache",
            Self::Other => "other",
        }
    }
}

/// 空间为什么能拿回来。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ReclaimReason {
    /// 缓存：写它的人还会再写一遍。
    Regenerable,
    /// 同步客户端留下的历史版本。
    SyncHistory,
    /// 包管理器的内容仓库。
    PackageStore,
    /// 源码旁的编译或打包产物。
    BuildOutput,
    /// 装在旁边的依赖，可重装。
    Reinstallable,
    /// 容器或沙箱的镜像层。
    SandboxLayers,
    /// 沙箱或虚拟机快照。
    Snapshots,
    /// 已经删掉、却还在盘上。
    Trash,
    /// 本该丢掉的临时空间。
    Temporary,
}

impl ReclaimReason {
    /// 展示名。
    pub const fn label(self) -> &'static str {
        match self {
            Self::Regenerable => "regenerable",
            Self::SyncHistory => "sync history",
            Self::PackageStore => "package store",
            Self::BuildOutput => "build output",
            Self::Reinstallable => "reinstallable",
            Self::SandboxLayers => "sandbox layers",
            Self::Snapshots => "snapshots",
            Self::Trash => "trash",
            Self::Temporary => "temporary",
        }
    }

    /// 该原因下的空间是否**默认**回收。
    ///
    /// 只有"写它的人还会再写一遍"的那几类默认回收；其余要人看过一眼
    /// (`node_modules` 要重装、快照可能存着状态)。
    pub const fn selected_by_default(self) -> bool {
        matches!(
            self,
            Self::Regenerable | Self::BuildOutput | Self::Temporary | Self::Trash
        )
    }
}

/// 目录名直接说出的种类 (认不出返回 `None`)。
pub fn kind_of_name(name: &str) -> Option<DataKind> {
    let lower = name.to_ascii_lowercase();
    let kind = match lower.as_str() {
        "src" | "code" | "projects" | "repos" | "dev" | "work" | "workspace"
        | "workspaces" | "sites" | "development" => DataKind::Code,
        ".codex" | ".claude" | ".herdr" | ".pi" | ".cursor" | ".aider" | ".gemini"
        | ".continue" | ".windsurf" | ".agents" | ".openai" | "tries" | "worktrees"
        | "experiments" | "scratch" | "playground" | ".worktrees" => DataKind::AgentScratch,
        ".cargo" | ".rustup" | ".local" | ".npm" | ".pnpm-store" | "pnpm" | ".bun"
        | ".deno" | "go" | ".gradle" | ".m2" | "mise" | ".mise" | ".pyenv" | ".nvm"
        | ".gem" | ".rbenv" | ".config" | ".vscode" | ".zig" | ".conda" | ".stack"
        | ".julia" | ".dotnet" | ".android" | ".sdkman" | ".volta" | ".yarn" | ".nuget"
        | "xcode" | "coresimulator" => DataKind::Toolchain,
        "sync" | "dropbox" | "nextcloud" | "google drive" | "onedrive" | "iclouddrive"
        | "mobile documents" | "cloudstorage" => DataKind::Synced,
        ".git" => DataKind::Git,
        "pictures" | "photos" | "music" | "videos" | "movies" | "steam" | "models"
        | ".ollama" | ".lmstudio" | "games" => DataKind::Media,
        "documents" | "desktop" | "downloads" | "books" | "notes" | "public"
        | "templates" => DataKind::Documents,
        ".cache" | "cache" | "caches" | ".ccache" | ".sccache" | "_cacache"
        | "__pycache__" | "node_modules" | "trash" | ".trash" | "tmp" | ".tmp"
        | "temp" | "deriveddata" => DataKind::Cache,
        _ => return None,
    };
    Some(kind)
}

/// 目录名的可回收原因 —— 名字不够判时用兄弟上下文补。
///
/// `has_sibling` 回答"同层有没有这个名字"，用来把太常见的名字钉死：
/// `target` 单独出现只是一堆文件，有 `Cargo.toml` 同伴才是编译产物。
///
/// 认不出来返回 `None` —— 不可回收**不是**判据的结果，而是判据没跑出结果。
pub fn reclaim_of(
    name: &str,
    parent_kind: DataKind,
    has_sibling: impl Fn(&str) -> bool,
) -> Option<ReclaimReason> {
    let lower = name.to_ascii_lowercase();
    let reason = match lower.as_str() {
        // 缓存：写它的人还会再写一遍。
        ".cache" | "cache" | "caches" | ".ccache" | ".sccache" | "_cacache"
        | "npm-cache" | "v3-cache" | "inetcache" | "d3dscache" | "dxcache" | "glcache"
        | "__pycache__" | ".pytest_cache" | ".mypy_cache" | ".ruff_cache" => {
            ReclaimReason::Regenerable
        }
        // 前端构建缓存与产物。
        ".next" | ".turbo" | ".parcel-cache" | "deriveddata" => ReclaimReason::BuildOutput,
        // 同步客户端的历史版本。
        ".stversions" => ReclaimReason::SyncHistory,
        // 包管理器的内容仓库。
        ".pnpm-store" | "pnpm" => ReclaimReason::PackageStore,
        // 太常见的名字：只有同层有清单文件才算。
        "target" if has_sibling("Cargo.toml") => ReclaimReason::BuildOutput,
        "node_modules" if has_sibling("package.json") => ReclaimReason::Reinstallable,
        // 层与快照只有在沙箱状态下才是可丢弃的。
        "layers" if parent_kind == DataKind::AgentScratch => ReclaimReason::SandboxLayers,
        "snapshots" if parent_kind == DataKind::AgentScratch => ReclaimReason::Snapshots,
        // 已经删掉、还在盘上的。
        "trash" | ".trash" | "$recycle.bin" => ReclaimReason::Trash,
        // 本该丢掉的临时空间。
        "tmp" | ".tmp" | "temp" | "crashdumps" => ReclaimReason::Temporary,
        _ => return None,
    };
    Some(reason)
}

/// 一个目录的判定结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Classification {
    /// 种类。
    pub kind: DataKind,
    /// 可回收原因；`None` 表示不可回收（或判据没跑出结果）。
    pub reclaim: Option<ReclaimReason>,
}

impl Classification {
    /// 自己认不出、也没有可回收原因时，继承父目录的判定。
    ///
    /// 继承的两条规则：缓存目录里的东西随缓存一起可回收；
    /// 种类认不出的目录按父目录算（`~/world` 里全是 `.git`，它就是 git）。
    pub fn inherit(self, parent: &Classification) -> Classification {
        Classification {
            kind: if self.kind == DataKind::Other {
                parent.kind
            } else {
                self.kind
            },
            reclaim: self.reclaim.or(parent.reclaim),
        }
    }
}

/// 判定一个目录：用自己的名字判，不够就用兄弟上下文补。
pub fn classify_dir(
    name: &str,
    parent_kind: DataKind,
    has_sibling: impl Fn(&str) -> bool,
) -> Classification {
    let kind = kind_of_name(name).unwrap_or(DataKind::Other);
    let reclaim = reclaim_of(name, parent_kind, has_sibling);
    Classification { kind, reclaim }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_sibling(_: &str) -> bool {
        false
    }

    #[test]
    fn test_target_needs_cargo_toml_sibling() {
        // 没有同伴：只是普通目录，不判。
        assert_eq!(
            reclaim_of("target", DataKind::Other, no_sibling),
            None
        );
        // 有 Cargo.toml 同伴：编译产物。
        assert_eq!(
            reclaim_of("target", DataKind::Other, |s| s == "Cargo.toml"),
            Some(ReclaimReason::BuildOutput)
        );
    }

    #[test]
    fn test_node_modules_needs_package_json_sibling() {
        assert_eq!(
            reclaim_of("node_modules", DataKind::Other, no_sibling),
            None
        );
        assert_eq!(
            reclaim_of("node_modules", DataKind::Other, |s| s == "package.json"),
            Some(ReclaimReason::Reinstallable)
        );
    }

    #[test]
    fn test_sccache_is_regenerable() {
        // 我方自己的构建缓存名。
        assert_eq!(
            reclaim_of(".sccache", DataKind::Other, no_sibling),
            Some(ReclaimReason::Regenerable)
        );
    }

    #[test]
    fn test_layers_only_in_agent_scratch() {
        assert_eq!(
            reclaim_of("layers", DataKind::Other, no_sibling),
            None
        );
        assert_eq!(
            reclaim_of("layers", DataKind::AgentScratch, no_sibling),
            Some(ReclaimReason::SandboxLayers)
        );
    }

    #[test]
    fn test_worktrees_are_agent_scratch_not_reclaimable() {
        // worktree 里可能有没提交的改动 —— 判为 agent scratch，但**不判可回收**。
        let c = classify_dir("worktrees", DataKind::Other, no_sibling);
        assert_eq!(c.kind, DataKind::AgentScratch);
        assert_eq!(c.reclaim, None);
    }

    #[test]
    fn test_inherit_carries_reclaim_down() {
        let parent = Classification {
            kind: DataKind::Cache,
            reclaim: Some(ReclaimReason::Regenerable),
        };
        let child = Classification {
            kind: DataKind::Other,
            reclaim: None,
        };
        let merged = child.inherit(&parent);
        assert_eq!(merged.kind, DataKind::Cache);
        assert_eq!(merged.reclaim, Some(ReclaimReason::Regenerable));
    }

    #[test]
    fn test_default_selection_only_for_regenerable_kinds() {
        assert!(ReclaimReason::Regenerable.selected_by_default());
        assert!(ReclaimReason::BuildOutput.selected_by_default());
        assert!(!ReclaimReason::Reinstallable.selected_by_default());
        assert!(!ReclaimReason::Snapshots.selected_by_default());
    }
}

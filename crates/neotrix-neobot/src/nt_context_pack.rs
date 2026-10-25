//! `nt_context_pack` — 上下文打包（吸收 coderamp-labs/gitingest，MIT License）
//!
//! ## 吸收判据（NTS-B10.4：记录真伪是唯一硬停）
//!
//! gitingest LICENSE 实测 = MIT。取的是**判据**不是码：
//!
//! 1. **上下文打包为 AI 易读单文件**：目录树 + 文件内容一起输出，供模型一次读完。
//!    gitingest `format_node`（`src/gitingest/output_formatter.py:27`）：「Directory structure:」+
//!    每个文件「File: {path}」+ 内容。我方复刻：`pack` 输出一张单文本。
//! 2. **上限守门（防失控打包）**：`src/gitingest/config.py` 的 `MAX_DIRECTORY_DEPTH=20` /
//!    `MAX_FILES=10000` / `MAX_TOTAL_SIZE_BYTES=500MB` / `MAX_FILE_SIZE=10MB`；超限拒绝
//!    或截断（`ingestion.py:276` `limit_exceeded`）。我方复刻：`PackLimits` + `Pack::limit_exceeded`。
//! 3. **按目录过滤**：`utils/ingestion_utils.py:_should_include/_should_exclude`（include/exclude
//!    模式集）。我方复刻：`PackFilter`（前缀/扩展名白名单 + 黑名单）。
//! 4. **token 计数**：`output_formatter.py:181` `_format_token_count(text)` —— 打包后统计 token 数。
//!    我方复刻：`count_tokens`（轻量，按字节近似，不引 tiktoken）。
//!
//! ## 为什么不起真 gitingest
//!
//! gitingest 是 Python + `gitignore` + `tokenizers`，neobot 是 Rust 且本地独立保证
//! （零 Docker/零云端）。gitingest 需要 `gitignore` 解析器和 tokenizer 库 ⇒ 重依赖。
//! 本模块服务 neobot 的**上下文打包面**（`nt_export` 只做备份，不做模型易读打包 ⇒ 真实缺口），
//! 用已有 `std` + `zip`（neobot 已依赖）实现。**不宣称**是 gitingest：忽略 `.gitignore`（
//! `nt_neobot-changes-surface` 已按层边界组织目录 ⇒ 走 `PackFilter` 白名单更稳）。
//!
//! ## 依赖
//!
//! `std` + 本 crate `nt_error::NtBotError`（零新外部依赖；`zip` 已在 neobot 依赖里）。

#![forbid(unsafe_code)]

use std::path::Path;
use std::collections::BTreeSet;

use crate::nt_error::NtBotError;

/// 上下文打包的上限（gitingest `config.py` 的同款判据）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackLimits {
    /// 单文件最大字节（gitingest `MAX_FILE_SIZE` = 10 MB）。
    pub max_file_size: u64,
    /// 目录最大深度（gitingest `MAX_DIRECTORY_DEPTH` = 20）。
    pub max_depth: usize,
    /// 最大文件数（gitingest `MAX_FILES` = 10_000）。
    pub max_files: usize,
    /// 输出总量上限（gitingest `MAX_TOTAL_SIZE_BYTES` = 500 MB）。
    pub max_total_bytes: u64,
}

impl Default for PackLimits {
    fn default() -> Self {
        Self {
            max_file_size: 10 * 1024 * 1024,
            max_depth: 20,
            max_files: 10_000,
            max_total_bytes: 500 * 1024 * 1024,
        }
    }
}

/// 上限检查结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackDecision {
    /// 可以继续打包。
    Ok,
    /// 超过某个上限，停止（与 gitingest `limit_exceeded` 同语义）。
    LimitExceeded { kind: PackLimitKind, threshold: u64 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PackLimitKind {
    FileSize,
    Depth,
    Files,
    TotalBytes,
}

/// 打包过滤器（gitingest `ingestion_utils:_should_include/_should_exclude` 简化版）。
#[derive(Debug, Clone, Default)]
pub struct PackFilter {
    /// 只收录这些前缀的文件（空 = 不限制）。
    pub include_prefixes: Vec<String>,
    /// 排除这些前缀的文件。
    pub exclude_prefixes: Vec<String>,
    /// 收录这些扩展名（空 = 不限制，如 `.rs` / `.py`）。
    pub include_exts: Vec<String>,
}

pub struct Pack {
    limits: PackLimits,
    filter: PackFilter,
    /// 已收录文件数（与 `max_files` 对账）。
    files: usize,
    /// 已写出的总字节（与 `max_total_bytes` 对账）。
    written: u64,
    /// 上次的超限决策（None = 未触顶）。
    decision: Option<PackDecision>,
    /// 结果：成功文件、被跳过/报告的二进制/不可读、触顶原因。
    result: PackResult,
    /// 被跳过的文件相对路径（树构造与正文同口径）。
    skipped_paths: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PackResult {
    /// 成功文件数
    pub success_files: usize,
    /// 被跳过的二进制文件数
    pub skipped_binary: usize,
    /// 被跳过的不可读文件数
    pub skipped_unreadable: usize,
    /// 不可读的目录数
    pub unreadable_dirs: usize,
    /// 触顶原因，None 表示未触顶
    pub limit_exceeded: Option<PackDecision>,
}

impl Pack {
    pub fn new(limits: PackLimits, filter: PackFilter) -> Self {
        Self {
            limits,
            filter,
            files: 0,
            written: 0,
            decision: None,
            result: PackResult {
                success_files: 0,
                skipped_binary: 0,
                skipped_unreadable: 0,
                unreadable_dirs: 0,
                limit_exceeded: None,
            },
            skipped_paths: BTreeSet::new(),
        }
    }

    /// 默认限制 + 不过滤。
    pub fn default() -> Self {
        Self::new(PackLimits::default(), PackFilter::default())
    }

    /// 是否已触顶（进一步调用均应中止）。
    pub fn limit_exceeded(&self) -> bool {
        self.decision.is_some()
    }

    /// 上次触顶的原因。
    pub fn decision(&self) -> Option<PackDecision> {
        self.decision
    }

    /// 结构化打包结果（成功、跳过、触顶）。
    pub fn result(&self) -> PackResult {
        self.result
    }

    /// 收录的文件数。
    pub fn files(&self) -> usize {
        self.files
    }

    /// 已写出的总字节。
    pub fn written(&self) -> u64 {
        self.written
    }

    /// 将单个文件内容写入 `out`（超限时不写、设置决策）。
    pub fn add_file(&mut self, rel: &str, bytes: &[u8], out: &mut String) -> Result<(), NtBotError> {
        let text = match std::str::from_utf8(bytes) {
            Ok(text) if !text.as_bytes().contains(&0) => text,
            _ => {
                self.result.skipped_binary += 1;
                self.skipped_paths.insert(rel.to_owned());
                return Ok(());
            }
        };
        // 单文件大小上限。
        if bytes.len() as u64 > self.limits.max_file_size {
            self.set_limit(PackLimitKind::FileSize, self.limits.max_file_size);
            return Ok(());
        }
        // 文件总数上限。
        if self.files + 1 > self.limits.max_files {
            self.set_limit(PackLimitKind::Files, self.limits.max_files as u64);
            return Ok(());
        }
        // 总量上限。
        let header = format!("=== File: {rel} ===\n");
        let need = header.len() as u64 + bytes.len() as u64;
        if self.written + need > self.limits.max_total_bytes {
            self.set_limit(PackLimitKind::TotalBytes, self.limits.max_total_bytes);
            return Ok(());
        }
        out.push_str(&header);
        out.push_str(text);
        out.push('\n');
        self.written += need;
        self.files += 1;
        self.result.success_files = self.files;
        Ok(())
    }

    /// 从根目录递归打包：先收集文件内容，最后把目录树插到最前。
    ///
    /// 顺序：模型先看结构（目录树）再看内容（逐文件），与 gitingest 的
    /// `format_node`（summary → tree → contents）同序。
    pub fn pack_dir(&mut self, root: &Path, out: &mut String) -> Result<(), NtBotError> {
        self.pack_files_inner(root, root, 0, out)?;
        if self.decision.is_none() {
            let tree = build_tree_text(
                root,
                &self.filter,
                self.limits.max_depth,
                &self.skipped_paths,
            );
            out.insert_str(0, &tree);
            out.insert_str(0, "=== Directory structure ===\n");
        }
        Ok(())
    }

    /// 递归收录文件内容（**只收文件，不写目录名**）。
    fn pack_files_inner(
        &mut self,
        root: &Path,
        dir: &Path,
        depth: usize,
        out: &mut String,
    ) -> Result<(), NtBotError> {
        if self.limit_exceeded() {
            return Ok(());
        }
        if depth > self.limits.max_depth {
            self.set_limit(PackLimitKind::Depth, self.limits.max_depth as u64);
            return Ok(());
        }
        let entries: Vec<std::fs::DirEntry> = match std::fs::read_dir(dir) {
            Ok(rd) => rd.flatten().collect(),
            Err(_) => {
                self.result.unreadable_dirs += 1;
                Vec::new()
            }
        };
        // 先文件、后子目录；同类按名字排序（输出稳定 ⇒ 便于比对/测试）。
        let mut files: Vec<_> = entries.iter().filter(|e| e.path().is_file()).collect();
        files.sort_by_key(|e| e.file_name());
        let mut dirs: Vec<_> = entries.iter().filter(|e| e.path().is_dir()).collect();
        dirs.sort_by_key(|e| e.file_name());

        for entry in files {
            if self.limit_exceeded() {
                return Ok(());
            }
            let rel = rel_of(root, &entry.path());
            if !self.includes(&rel) {
                continue;
            }
            let bytes = match std::fs::read(entry.path()) {
                Ok(b) => b,
                Err(_) => {
                    self.result.skipped_unreadable += 1;
                    self.skipped_paths.insert(rel);
                    continue;
                }
            };
            self.add_file(&rel, &bytes, out)?;
        }
        for entry in dirs {
            if self.limit_exceeded() {
                return Ok(());
            }
            self.pack_files_inner(root, &entry.path(), depth + 1, out)?;
        }
        Ok(())
    }

    fn set_limit(&mut self, kind: PackLimitKind, threshold: u64) {
        let decision = PackDecision::LimitExceeded { kind, threshold };
        self.decision = Some(decision);
        self.result.limit_exceeded = Some(decision);
    }

    /// 是否应收录该文件（filter 白名单优先，黑名单次之）。
    fn includes(&self, rel: &str) -> bool {
        if !self.filter.include_prefixes.is_empty()
            && !self.filter.include_prefixes.iter().any(|p| rel.starts_with(p))
        {
            return false;
        }
        if self.filter.exclude_prefixes.iter().any(|p| rel.starts_with(p)) {
            return false;
        }
        if !self.filter.include_exts.is_empty() {
            let ok = self.filter.include_exts.iter().any(|ext| rel.ends_with(ext));
            if !ok {
                return false;
            }
        }
        true
    }

    /// 统计 `text` 的 token 数（轻量近似：按字节/4，与 gitingest 的近似口径一致）。
    pub fn count_tokens(text: &str) -> usize {
        // gitingest 用 tiktoken（OpenAI 编码器），不引入。本处按字节/4 作为
        // **近似上限**（宁多算不少算），仅用于上下文预算参考，不做严格切分。
        text.len() / 4
    }
}

/// 相对路径（非 UTF-8 路径用 lossy 表示；不在 root 下时回退绝对路径）。
fn rel_of(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .map(|p| p.to_string_lossy().into_owned())
        .unwrap_or_else(|_| path.to_string_lossy().into_owned())
}

/// 构造目录树文本（**纯函数**：不读文件内容、不推进打包计数器）。
///
/// 只列路径；目录以 `/` 收尾，按层级两空格缩进。这是 gitingest
/// `_create_tree_structure` 的同款判据（结构先行、内容后置）。
fn build_tree_text(
    root: &Path,
    filter: &PackFilter,
    max_depth: usize,
    skipped_paths: &BTreeSet<String>,
) -> String {
    let mut out = String::new();
    walk_tree(root, root, 0, max_depth, filter, skipped_paths, &mut out);
    out
}

fn walk_tree(
    root: &Path,
    dir: &Path,
    depth: usize,
    max_depth: usize,
    filter: &PackFilter,
    skipped_paths: &BTreeSet<String>,
    out: &mut String,
) {
    if depth > max_depth {
        return;
    }
    let entries: Vec<std::fs::DirEntry> = match std::fs::read_dir(dir) {
        Ok(rd) => rd.flatten().collect(),
        Err(_) => return,
    };
    let mut files: Vec<_> = entries.iter().filter(|e| e.path().is_file()).collect();
    files.sort_by_key(|e| e.file_name());
    let mut dirs: Vec<_> = entries.iter().filter(|e| e.path().is_dir()).collect();
    dirs.sort_by_key(|e| e.file_name());

    let indent = "  ".repeat(depth);
    for entry in files {
        let rel = rel_of(root, &entry.path());
        if !filter_allows(filter, &rel) {
            continue;
        }
        if skipped_paths.contains(&rel) {
            continue;
        }
        out.push_str(&indent);
        out.push_str(&rel);
        out.push('\n');
    }
    for entry in dirs {
        let rel = rel_of(root, &entry.path());
        // 目录本身也过一遍前缀过滤：整目录被排除时连名字都不列。
        if !filter_allows(filter, &format!("{rel}/")) {
            continue;
        }
        out.push_str(&indent);
        out.push_str(&rel);
        out.push('/');
        out.push('\n');
        walk_tree(
            root,
            &entry.path(),
            depth + 1,
            max_depth,
            filter,
            skipped_paths,
            out,
        );
    }
}

/// 过滤判据的纯函数版（与 `Pack::includes` 同语义，供树构造复用）。
fn filter_allows(filter: &PackFilter, rel: &str) -> bool {
    if !filter.include_prefixes.is_empty()
        && !filter.include_prefixes.iter().any(|p| rel.starts_with(p))
    {
        return false;
    }
    if filter.exclude_prefixes.iter().any(|p| rel.starts_with(p)) {
        return false;
    }
    if !filter.include_exts.is_empty() {
        // 目录（以 `/` 收尾）不受扩展名白名单约束，否则整棵子树都列不出来。
        if !rel.ends_with('/') && !filter.include_exts.iter().any(|ext| rel.ends_with(ext)) {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn root(case: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("neobot-context-pack-{case}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("mkdir");
        dir
    }

    #[test]
    fn pack_flat_files() {
        let d = root("flat");
        fs::write(d.join("a.rs"), "fn a() {}").unwrap();
        fs::write(d.join("b.rs"), "fn b() {}").unwrap();
        let mut p = Pack::default();
        let mut out = String::new();
        p.pack_dir(&d, &mut out).unwrap();
        assert!(out.contains("=== File: a.rs ==="));
        assert!(out.contains("fn a() {}"));
        assert_eq!(p.files(), 2);
        assert_eq!(p.decision(), None);
    }

    #[test]
    fn pack_nested_tree() {
        let d = root("nested");
        fs::create_dir_all(d.join("src/lib")).unwrap();
        fs::write(d.join("src/lib/mod.rs"), "pub mod x;").unwrap();
        fs::write(d.join("Cargo.toml"), "[package]").unwrap();
        let mut p = Pack::default();
        let mut out = String::new();
        p.pack_dir(&d, &mut out).unwrap();
        let tree_start = out.find("src/").unwrap();
        let file_start = out.find("=== File:").unwrap();
        assert!(tree_start < file_start);
        assert!(out.contains("src/lib/mod.rs"));
    }

    #[test]
    fn file_size_limit_stops() {
        let d = root("size");
        fs::write(d.join("big.txt"), "x".repeat(100)).unwrap();
        let limits = PackLimits { max_file_size: 50, ..Default::default() };
        let mut p = Pack::new(limits, PackFilter::default());
        let mut out = String::new();
        p.pack_dir(&d, &mut out).unwrap();
        assert_eq!(
            p.decision(),
            Some(PackDecision::LimitExceeded { kind: PackLimitKind::FileSize, threshold: 50 })
        );
        assert!(!out.contains("big.txt"));
    }

    #[test]
    fn max_files_limit() {
        let d = root("many");
        for i in 0..5u8 {
            fs::write(d.join(format!("f{i}.rs")), "x").unwrap();
        }
        let limits = PackLimits { max_files: 3, ..Default::default() };
        let mut p = Pack::new(limits, PackFilter::default());
        let mut out = String::new();
        p.pack_dir(&d, &mut out).unwrap();
        assert_eq!(
            p.decision(),
            Some(PackDecision::LimitExceeded { kind: PackLimitKind::Files, threshold: 3 })
        );
        assert!(p.files() <= 3);
    }

    #[test]
    fn max_depth_limit() {
        let d = root("deep");
        let mut cur = d.clone();
        for i in 0..25u8 {
            cur = cur.join(format!("d{i}"));
            fs::create_dir_all(&cur).unwrap();
            fs::write(cur.join("f.rs"), "x").unwrap();
        }
        let limits = PackLimits { max_depth: 3, ..Default::default() };
        let mut p = Pack::new(limits, PackFilter::default());
        let mut out = String::new();
        p.pack_dir(&d, &mut out).unwrap();
        assert_eq!(
            p.decision(),
            Some(PackDecision::LimitExceeded { kind: PackLimitKind::Depth, threshold: 3 })
        );
    }

    #[test]
    fn filter_includes_exts_only() {
        let d = root("filter");
        fs::write(d.join("keep.rs"), "x").unwrap();
        fs::write(d.join("drop.txt"), "y").unwrap();
        let mut p = Pack::new(
            PackLimits::default(),
            PackFilter { include_exts: vec!["rs".to_owned()], ..Default::default() },
        );
        let mut out = String::new();
        p.pack_dir(&d, &mut out).unwrap();
        assert!(out.contains("keep.rs"));
        assert!(!out.contains("drop.txt"));
    }

    #[test]
    fn count_tokens_approximates() {
        assert_eq!(Pack::count_tokens("abcd"), 1);
        assert_eq!(Pack::count_tokens(""), 0);
        assert_eq!(Pack::count_tokens("abcdefgh"), 2);
    }

    #[test]
    fn filter_exclude_prefix_wins_over_include() {
        let d = root("exclude");
        fs::create_dir_all(d.join("src")).unwrap();
        fs::create_dir_all(d.join("vendor")).unwrap();
        fs::write(d.join("src/a.rs"), "a").unwrap();
        fs::write(d.join("vendor/b.rs"), "b").unwrap();
        let mut p = Pack::new(
            PackLimits::default(),
            PackFilter {
                exclude_prefixes: vec!["vendor".to_owned()],
                ..Default::default()
            },
        );
        let mut out = String::new();
        p.pack_dir(&d, &mut out).unwrap();
        assert!(out.contains("src/a.rs"));
        assert!(!out.contains("vendor/b.rs"), "excluded prefix must not appear");
        assert!(!out.contains("vendor/"), "excluded dir must not be listed in tree");
    }

    #[test]
    fn total_bytes_limit_stops_packing() {
        let d = root("total");
        for i in 0..6u8 {
            fs::write(d.join(format!("f{i}.rs")), "0123456789").unwrap();
        }
        let limits = PackLimits {
            max_total_bytes: 60,
            ..Default::default()
        };
        let mut p = Pack::new(limits, PackFilter::default());
        let mut out = String::new();
        p.pack_dir(&d, &mut out).unwrap();
        assert_eq!(
            p.decision(),
            Some(PackDecision::LimitExceeded {
                kind: PackLimitKind::TotalBytes,
                threshold: 60
            })
        );
        assert!(p.written() <= 60);
    }

    #[test]
    fn output_is_deterministic_across_runs() {
        let d = root("determinism");
        fs::create_dir_all(d.join("b")).unwrap();
        fs::create_dir_all(d.join("a")).unwrap();
        fs::write(d.join("z.rs"), "z").unwrap();
        fs::write(d.join("a/x.rs"), "x").unwrap();
        fs::write(d.join("b/y.rs"), "y").unwrap();
        let run = || {
            let mut p = Pack::default();
            let mut out = String::new();
            p.pack_dir(&d, &mut out).unwrap();
            out
        };
        assert_eq!(run(), run(), "same tree must pack identically");
    }

    #[test]
    fn count_tokens_matches_packed_output_scale() {
        let d = root("tokens");
        fs::write(d.join("a.rs"), "0123456789abcdef").unwrap();
        let mut p = Pack::default();
        let mut out = String::new();
        p.pack_dir(&d, &mut out).unwrap();
        let approx = Pack::count_tokens(&out);
        assert!(approx > 0, "non-empty pack must report tokens");
        // 近似值应落在「字符数 / 4」附近，不应离谱到 0 或超 10 倍。
        assert!(approx <= out.chars().count(), "approx {approx} > chars");
    }

    #[test]
    fn binary_file_does_not_break_pack() {
        let d = root("binary");
        // 非 UTF-8 字节：必须明确跳过并报告，不能伪装成空正文。
        fs::write(d.join("blob.bin"), [0xff, 0xfe, 0x00, 0x01]).unwrap();
        fs::write(d.join("ok.rs"), "ok").unwrap();
        let mut p = Pack::default();
        let mut out = String::new();
        p.pack_dir(&d, &mut out).unwrap();
        assert!(!out.contains("=== File: blob.bin ==="), "binary must not be packed as empty text");
        assert!(out.contains("ok.rs"), "binary neighbour must still pack");
        assert_eq!(p.result().skipped_binary, 1);
        assert_eq!(p.files(), 1);
    }

    #[test]
    fn nul_byte_file_is_reported_as_binary() {
        let d = root("nul-byte");
        fs::write(d.join("blob.dat"), b"abc\0def").unwrap();
        let mut p = Pack::default();
        let mut out = String::new();
        p.pack_dir(&d, &mut out).unwrap();
        assert!(!out.contains("=== File: blob.dat ==="));
        assert_eq!(p.result().skipped_binary, 1);
    }

    #[test]
    fn dir_headers_do_not_appear_in_file_body() {
        let d = root("no-dir-body");
        fs::create_dir_all(d.join("sub")).unwrap();
        fs::write(d.join("sub/f.rs"), "body").unwrap();
        let mut p = Pack::default();
        let mut out = String::new();
        p.pack_dir(&d, &mut out).unwrap();
        // 目录名只在 tree 段出现；正文段里不应有「sub/\n」这种目录行。
        let body = &out[out.find("=== File:").unwrap()..];
        assert!(!body.contains("sub/\n"), "dir line leaked into body: {body}");
        assert!(body.contains("sub/f.rs"), "file path must be in body");
    }

    #[test]
    fn empty_root_is_ok() {
        let d = root("empty");
        let mut p = Pack::default();
        let mut out = String::new();
        p.pack_dir(&d, &mut out).unwrap();
        assert_eq!(p.decision(), None);
        assert_eq!(p.files(), 0);
    }
}

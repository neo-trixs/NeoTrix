//! # nt_neocode_replay — 回放合并 + 长行折叠（纯规则）
//!
//! ## 吸收来源（零克隆取源，2026-10-12）
//!
//! 上游 `ccch1mneyyy/dsh-TUI`（MIT，4.3k★）`docs/architecture.en.md`
//! 「Rendering and long-session performance」+ `docs/interaction.en.md`
//! 「Editing keys」两节（CODE-ENFORCED）。
//!
//! | 上游机制 | 上游原文锚点 | 本模块对应符号 |
//! |---|---|---|
//! | 回放时合并连续 token chunk，避免长流式消息的重复字符串增长 | 「Replay coalescing: consecutive token chunks are merged during history replay, avoiding repeated string growth for long streamed messages」 | [`coalesce_chunks`] |
//! | 单行超 1000 字符截断到 1000 并加 `… N chars folded` 标记 | 「a single line over 1000 chars is clipped to 1000 with a `… N chars folded` marker」 | [`fold_long_line`] / [`FOLD_LIMIT`] |
//!
//! ## 为什么这两条值得单独成文件
//!
//! 它们都是**纯字符串规则**，零 I/O，但**结构上容易写错**：
//! - 合并若按「相邻即合」而不校验 `subtask_id`，会把两个子任务的输出粘成一段
//!   —— 而 `nt_tui_app` 的 `UiEvent::Chunk { id, delta }` 正是按 `id` 分流的。
//! - 折叠若按**字节**而非**字符**计数，会在多字节字符中间切断，
//!   留下孤立 UTF-8 序列（本仓 `nt-term-viz` 的 `graphemes` 存在理由同源）。
//!
//! ## Safety
//!
//! 纯函数：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

// ============================================================================
// 常量
// ============================================================================

/// 长行折叠阈值。上游：`a single line over 1000 chars`。
pub const FOLD_LIMIT: usize = 1_000;

// ============================================================================
// 回放合并
// ============================================================================

/// 一条流式 chunk 事件。形状对齐 `nt_tui_app::UiEvent::Chunk`。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ChunkEvent {
    pub subtask_id: String,
    pub delta: String,
}

impl ChunkEvent {
    pub fn new(subtask_id: impl Into<String>, delta: impl Into<String>) -> Self {
        Self {
            subtask_id: subtask_id.into(),
            delta: delta.into(),
        }
    }
}

/// 合并**连续且同 `subtask_id`** 的 chunk。
///
/// # 判据（三条，逐条可测）
///
/// 1. **同 id 才合**：`id` 不同 ⇒ 断开，绝不跨子任务拼接；
/// 2. **空 delta 丢弃**：空串无信息量，保留只会让下游多处理一条空事件；
/// 3. **顺序保持**：合并是「相邻压缩」，不重排、不丢非空 chunk。
///
/// # 为什么不是「相邻即合」
///
/// 上游的措辞是 *consecutive token chunks*，但 `nt_tui_app` 的事件流里
/// `Chunk` 带 `id` —— 两个子任务交替输出时，相邻 chunk 的 `id` 不同。
/// 此时若按位置合并，会把 A 的尾和 B 的头粘成一段，**静默污染两个子任务的
/// 实录**。故本模块把「同 id」列为硬判据。
pub fn coalesce_chunks(events: &[ChunkEvent]) -> Vec<ChunkEvent> {
    let mut out: Vec<ChunkEvent> = Vec::new();
    for e in events {
        if e.delta.is_empty() {
            continue;
        }
        match out.last_mut() {
            Some(last) if last.subtask_id == e.subtask_id => last.delta.push_str(&e.delta),
            _ => out.push(e.clone()),
        }
    }
    out
}

/// 合并后的总字符数（用于对账：合并只减事件数，不减内容量）。
pub fn total_delta_len(events: &[ChunkEvent]) -> usize {
    events.iter().map(|e| e.delta.chars().count()).sum()
}

// ============================================================================
// 长行折叠
// ============================================================================

/// 折叠超长行。
///
/// 超过 [`FOLD_LIMIT`] 个**字符**（非字节）⇒ 取前 `FOLD_LIMIT` 字符 +
/// `… N chars folded` 标记。未超限 ⇒ 原样返回。
///
/// # 为什么按字符
///
/// 上游写的是 `chars`。按字节切会在多字节字符中间切断，产生孤立 UTF-8 序列
/// —— 终端渲染成替换字符。本仓 `nt-term-viz::graphemes` 的存在理由同源
/// （`👨‍👩‍👧‍👦` 逐 `char` 累加宽 15 而 `display_width` 只有 9）。
pub fn fold_long_line(s: &str) -> String {
    let count = s.chars().count();
    if count <= FOLD_LIMIT {
        return s.to_string();
    }
    let head: String = s.chars().take(FOLD_LIMIT).collect();
    format!("{head}… {} chars folded", count - FOLD_LIMIT)
}

/// 折叠后的显示宽度（含标记），供布局预留列数。
pub fn folded_width(s: &str) -> usize {
    fold_long_line(s).chars().count()
}

// ============================================================================
// 测试
// ============================================================================

#[cfg(test)]
mod tests {
    use super::*;

    // ── 合并 ───────────────────────────────────────────────────────────

    #[test]
    fn consecutive_same_id_chunks_merge() {
        let events = vec![
            ChunkEvent::new("a", "Hel"),
            ChunkEvent::new("a", "lo"),
            ChunkEvent::new("a", "!"),
        ];
        let merged = coalesce_chunks(&events);
        assert_eq!(merged.len(), 1);
        assert_eq!(merged[0].delta, "Hello!");
    }

    #[test]
    fn different_ids_never_merge() {
        // 两个子任务交替输出：相邻但 id 不同 ⇒ 必须断开
        let events = vec![
            ChunkEvent::new("a", "A1"),
            ChunkEvent::new("b", "B1"),
            ChunkEvent::new("a", "A2"),
            ChunkEvent::new("b", "B2"),
        ];
        let merged = coalesce_chunks(&events);
        assert_eq!(merged.len(), 4, "cross-subtask chunks must never merge");
        assert_eq!(merged[0].delta, "A1");
        assert_eq!(merged[1].delta, "B1");
    }

    #[test]
    fn same_id_after_gap_merges_again() {
        let events = vec![
            ChunkEvent::new("a", "A1"),
            ChunkEvent::new("b", "B1"),
            ChunkEvent::new("a", "A2"),
        ];
        let merged = coalesce_chunks(&events);
        assert_eq!(merged.len(), 3);
        assert_eq!(merged[2].delta, "A2");
    }

    #[test]
    fn empty_delta_is_dropped() {
        let events = vec![
            ChunkEvent::new("a", "x"),
            ChunkEvent::new("a", ""),
            ChunkEvent::new("a", "y"),
        ];
        let merged = coalesce_chunks(&events);
        assert_eq!(merged.len(), 1, "empty delta must be dropped");
        assert_eq!(merged[0].delta, "xy");
    }

    #[test]
    fn merge_preserves_content_volume() {
        let events = vec![
            ChunkEvent::new("a", "abc"),
            ChunkEvent::new("b", "de"),
            ChunkEvent::new("a", "fg"),
        ];
        let before = total_delta_len(&events);
        let merged = coalesce_chunks(&events);
        assert_eq!(
            total_delta_len(&merged),
            before,
            "merge must not lose content"
        );
    }

    #[test]
    fn empty_input_yields_empty() {
        assert!(coalesce_chunks(&[]).is_empty());
    }

    // ── 折叠 ───────────────────────────────────────────────────────────

    #[test]
    fn short_line_is_untouched() {
        assert_eq!(fold_long_line("hello"), "hello");
        let exact = "x".repeat(FOLD_LIMIT);
        assert_eq!(fold_long_line(&exact), exact, "exactly at limit must not fold");
    }

    #[test]
    fn over_limit_folds_with_marker() {
        let s = "y".repeat(FOLD_LIMIT + 50);
        let folded = fold_long_line(&s);
        assert!(folded.starts_with(&"y".repeat(FOLD_LIMIT)));
        assert!(folded.ends_with("… 50 chars folded"), "got {folded:?}");
    }

    #[test]
    fn fold_counts_chars_not_bytes() {
        // 2000 个 'é' = 2000 字符但 4000 字节。按字节切会切断字符。
        let s = "é".repeat(FOLD_LIMIT + 10);
        let folded = fold_long_line(&s);
        // 折叠后必须是合法 UTF-8 且以完整字符结尾
        assert!(folded.is_char_boundary(FOLD_LIMIT));
        assert!(folded.ends_with("… 10 chars folded"), "got tail: {}", &folded[folded.len()-30..]);
    }

    #[test]
    fn multibyte_line_under_limit_is_untouched() {
        let s = "你好世界".repeat(100); // 400 字符，800 字节
        assert_eq!(fold_long_line(&s), s);
    }

    #[test]
    fn folded_width_matches_folded_length() {
        let s = "z".repeat(FOLD_LIMIT + 5);
        assert_eq!(folded_width(&s), fold_long_line(&s).chars().count());
    }
}

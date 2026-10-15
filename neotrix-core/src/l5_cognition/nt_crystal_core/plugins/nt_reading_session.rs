//! NT-READING-SESSION — 阅读会话状态（readest 同步面熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯会话态：位置存取 + 高亮区间 + 已读比（位置/总量）。
//! OPDS/Calibre/WebDAV 同步传输是上层的事。无 unwrap / expect / panic.

/// 高亮区间（半开 `[start, end)`，字符偏移）。
#[derive(Debug, Clone, PartialEq)]
pub struct NtHighlight {
    pub start: usize,
    pub end: usize,
    pub note: String,
}

/// 阅读会话。
#[derive(Debug, Default)]
pub struct NtReadingSession {
    pub book: String,
    pub total_units: u64,
    position: u64,
    highlights: Vec<NtHighlight>,
}

impl NtReadingSession {
    pub fn new(book: &str, total_units: u64) -> Self {
        Self {
            book: book.to_string(),
            total_units,
            ..Default::default()
        }
    }

    /// 存位置（超总量钳制；总量 0 ⇒ 恒 0）。
    pub fn set_position(&mut self, pos: u64) {
        self.position = if self.total_units == 0 {
            0
        } else {
            pos.min(self.total_units)
        };
    }

    pub fn position(&self) -> u64 {
        self.position
    }

    /// 已读比 `[0,1]`。
    pub fn progress(&self) -> f64 {
        if self.total_units == 0 {
            return 0.0;
        }
        self.position as f64 / self.total_units as f64
    }

    /// 加高亮（空区间/逆序拒绝 ⇒ `false`）。
    pub fn add_highlight(&mut self, start: usize, end: usize, note: &str) -> bool {
        if start >= end {
            return false;
        }
        self.highlights.push(NtHighlight {
            start,
            end,
            note: note.to_string(),
        });
        true
    }

    pub fn highlights(&self) -> &[NtHighlight] {
        &self.highlights
    }
}

/// 热插拔标记：阅读会话。
pub struct NtReadingSessionPlugin;

impl super::nt_plugin::CrystalPlugin for NtReadingSessionPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_reading_session"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "memory"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["reading_position", "reading_highlight"]
    }
    fn speculation_safe(&self) -> bool {
        true
    }
    fn fan_out_safe(&self) -> bool {
        true
    }
    fn tool_quota(&self) -> u32 {
        20
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_position_clamps_and_progress() {
        let mut s = NtReadingSession::new("b", 100);
        s.set_position(999);
        assert_eq!(s.position(), 100);
        assert!((s.progress() - 1.0).abs() < 1e-9);
        s.set_position(25);
        assert!((s.progress() - 0.25).abs() < 1e-9);
        let mut z = NtReadingSession::new("z", 0);
        z.set_position(5);
        assert_eq!(z.position(), 0);
        assert_eq!(z.progress(), 0.0);
    }

    #[test]
    fn test_highlight_validation() {
        let mut s = NtReadingSession::new("b", 100);
        assert!(s.add_highlight(10, 20, "n"));
        assert!(!s.add_highlight(20, 20, "n"));
        assert!(!s.add_highlight(30, 10, "n"));
        assert_eq!(s.highlights().len(), 1);
    }
}

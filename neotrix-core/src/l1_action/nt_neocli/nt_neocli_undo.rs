//! # nt_neocli_undo —— 有界撤销栈（纯规则）
//!
//! ## 吸收来源（零克隆取源，2026-10-12）
//!
//! 上游 `ccch1mneyyy/dsh-TUI`（MIT，4.3k★）`docs/interaction.en.md`
//! 「Editing keys」+「vim editing mode」两节（CODE-ENFORCED）：
//!
//! | 上游机制 | 上游原文锚点 | 本模块对应符号 |
//! |---|---|---|
//! | 撤销上次词级编辑，栈**上限 100** | 「Undo the last vim edit (stack capped at 100)」 | [`UNDO_CAP`] / [`UndoStack`] |
//! | 提交 / 历史回话 / 会话切换**结束历史** | 「a submit, a history recall (`Ctrl+R`/`↑`) or a session switch ends the history」 | [`UndoStack::clear`] |
//! | 撤销 ≠ 对话 rewind | 「it is NOT the message/conversation rewind behind `Esc Esc`」 | 与 [`crate::l1_action::nt_neocli::nt_neocli_gate::rewind_boundary`] 分开 |
//!
//! ## 为什么值得单独成文件
//!
//! 它是**有界历史**这个纯规则的最小完整形态，但极易写成无界 `Vec` ——
//! 而上游明写「capped at 100」。无界撤销栈在长会话里是静默的内存增长，
//! 且**没有任何一次性验证能发现**（前 100 次撤销总是对的）。
//!
//! ⇒ 本模块把它做成纯泛型 + 容量显式，用夹具锁死「第 101 次会丢最旧」。
//!
//! ## Safety
//!
//! 纯泛型数据结构：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

/// 撤销栈容量上限。上游：`stack capped at 100`。
pub const UNDO_CAP: usize = 100;

/// 有界撤销栈（LIFO，超容丢最旧）。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndoStack<T> {
    entries: Vec<T>,
    cap: usize,
}

impl<T: Clone> Default for UndoStack<T> {
    fn default() -> Self {
        Self::new(UNDO_CAP)
    }
}

impl<T: Clone> UndoStack<T> {
    /// 用默认容量 [`UNDO_CAP`] 构造。
    pub fn new(cap: usize) -> Self {
        Self {
            entries: Vec::new(),
            cap,
        }
    }

    /// 容量上限。
    pub fn cap(&self) -> usize {
        self.cap
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// 压入一个状态。**超容则丢最旧**（上游的 cap 语义）。
    ///
    /// `cap == 0` ⇒ 不存储任何状态（撤销恒为空）。
    pub fn push(&mut self, state: T) {
        if self.cap == 0 {
            return;
        }
        self.entries.push(state);
        if self.entries.len() > self.cap {
            // 丢最旧：O(n) 但 cap 仅 100，且远少于「每键一次」的调用频率
            self.entries.remove(0);
        }
    }

    /// 撤销：弹出最近一次状态。空栈 ⇒ `None`。
    pub fn undo(&mut self) -> Option<T> {
        self.entries.pop()
    }

    /// **结束历史**：提交 / 历史回话 / 会话切换时清空。
    ///
    /// 上游明文：这三类动作会终结撤销链 —— 跨动作的撤销会让用户撤销掉
    /// 一次他以为已经提交的内容，语义上不可接受。
    pub fn clear(&mut self) {
        self.entries.clear();
    }

    /// 最近一次状态（不弹出）。
    pub fn peek(&self) -> Option<&T> {
        self.entries.last()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_capacity_is_the_upstream_cap() {
        assert_eq!(UndoStack::<i32>::default().cap(), 100);
        assert_eq!(UndoStack::<i32>::new(UNDO_CAP).cap(), 100);
    }

    #[test]
    fn push_then_undo_is_lifo() {
        let mut s = UndoStack::new(4);
        s.push(1);
        s.push(2);
        s.push(3);
        assert_eq!(s.undo(), Some(3));
        assert_eq!(s.undo(), Some(2));
        assert_eq!(s.undo(), Some(1));
        assert_eq!(s.undo(), None);
    }

    #[test]
    fn over_capacity_drops_the_oldest() {
        // ★ 上游明写 capped at 100 —— 第 101 次必须丢最旧
        let mut s = UndoStack::new(3);
        s.push(1);
        s.push(2);
        s.push(3);
        s.push(4);
        assert_eq!(s.len(), 3, "must never exceed cap");
        assert_eq!(s.undo(), Some(4));
        assert_eq!(s.undo(), Some(3));
        assert_eq!(s.undo(), Some(2));
        assert_eq!(s.undo(), None, "the oldest (1) must have been dropped");
    }

    #[test]
    fn capacity_1_keeps_only_latest() {
        let mut s = UndoStack::new(1);
        s.push("a");
        s.push("b");
        assert_eq!(s.len(), 1);
        assert_eq!(s.undo(), Some("b"));
        assert!(s.is_empty());
    }

    #[test]
    fn zero_capacity_stores_nothing() {
        let mut s = UndoStack::new(0);
        s.push("x");
        assert!(s.is_empty(), "cap 0 must not store");
        assert_eq!(s.undo(), None);
    }

    #[test]
    fn clear_ends_the_history() {
        // 上游：提交 / 历史回话 / 会话切换都会终结撤销链
        let mut s = UndoStack::new(10);
        s.push("state-a");
        s.push("state-b");
        s.clear();
        assert!(s.is_empty(), "clear must end the history");
        assert_eq!(s.undo(), None);
    }

    #[test]
    fn clear_then_push_starts_fresh_history() {
        let mut s = UndoStack::new(10);
        s.push("old");
        s.clear();
        s.push("new");
        assert_eq!(s.len(), 1);
        assert_eq!(s.undo(), Some("new"));
    }

    #[test]
    fn peek_does_not_consume() {
        let mut s = UndoStack::new(5);
        s.push("only");
        assert_eq!(s.peek(), Some(&"only"));
        assert_eq!(s.len(), 1, "peek must not consume");
        assert_eq!(s.undo(), Some("only"));
    }

    #[test]
    fn real_cap_boundary_at_100() {
        // 边界正好是上游那个数
        let mut s = UndoStack::new(UNDO_CAP);
        for i in 0..(UNDO_CAP + 50) {
            s.push(i);
        }
        assert_eq!(s.len(), UNDO_CAP);
        // 最旧的 50 个（0..50）必须已被丢弃
        assert_eq!(s.undo(), Some(UNDO_CAP + 49));
    }

    #[test]
    fn works_for_non_copy_types() {
        // 撤销栈实际装的是草稿状态（String / 结构体），故必须支持非 Copy
        let mut s: UndoStack<String> = UndoStack::new(3);
        s.push("draft v1".to_string());
        s.push("draft v2".to_string());
        assert_eq!(s.undo(), Some("draft v2".to_string()));
    }
}

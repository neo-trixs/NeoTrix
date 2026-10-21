//! # nt_neocode_focus —— 焦点环（launchpad 核心导航，纯规则）
//!
//! ## 吸收来源（零克隆取源，2026-10-12）
//!
//! 上游 `ccch1mneyyy/dsh-TUI`（MIT，4.3k）`docs/interaction.en.md`
//! 「Launchpad」节（CODE-ENFORCED）：
//!
//! > `↑`/`↓`/`Tab` walk the focus ring (input box → the four param segments
//! > under the box → the quick actions → the Tips line) and `Enter` activates
//! > the focused one (`Enter` on the Tips line rotates the tip)
//!
//! ## 为什么值得单独成文件
//!
//! 焦点环是**循环遍历**，极易写成「到头就停」—— 但上游是**环**：
//! 从最后一个槽位再 `↓` 回到第一个。写成线性会在最后一格卡住，
//! 而这类缺陷在「只测头尾」的夹具里**看不出来**。
//!
//! 上游还规定「四个段**全部留在行上**，只是超长的才截断」
//! （见 [`crate::nt_neocode_truncate`]），
//! 与焦点环配合：截断**不改变**槽位数。
//!
//! ## Safety
//!
//! 纯状态机：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

/// 焦点环。
///
/// 槽位**固定**（构造时给定），游标循环移动。
/// 上游的环：输入框 → 四个 param 段 → quick actions → Tips 行。
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FocusRing {
    slots: Vec<String>,
    focus: usize,
}

impl FocusRing {
    /// 构造。空环合法（`len()==0`），此时所有移动都是 no-op。
    pub fn new(slots: Vec<String>) -> Self {
        Self {
            slots,
            focus: 0,
        }
    }

    /// 从名字列表构造（便捷）。
    pub fn from_names(names: &[&str]) -> Self {
        Self::new(names.iter().map(|s| s.to_string()).collect())
    }

    /// 当前焦点下标。
    pub fn focus(&self) -> usize {
        self.focus
    }

    /// 当前槽位名。空环 ⇒ `None`。
    pub fn current_name(&self) -> Option<&str> {
        self.slots.get(self.focus).map(|s| s.as_str())
    }

    /// 槽位数。
    pub fn len(&self) -> usize {
        self.slots.len()
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// 向下/下一个（**循环**）。空环 ⇒ 不变。
    // 单点 allow ＋ 理由：本方法返回**环内下标**（`usize`），不是 `Iterator::Item`（`Option<_>`）
    // ⇒ 实现 `Iterator` 会改语义（且要动 core 侧调用点）⇒ 故只豁免命名提示。
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> usize {
        if self.slots.is_empty() {
            return self.focus;
        }
        self.focus = (self.focus + 1) % self.slots.len();
        self.focus
    }

    /// 向上/上一个（**循环**）。空环 ⇒ 不变。
    pub fn prev(&mut self) -> usize {
        if self.slots.is_empty() {
            return self.focus;
        }
        self.focus = (self.focus + self.slots.len() - 1) % self.slots.len();
        self.focus
    }

    /// 跳到指定下标。越界 ⇒ **不变**（不 clamp、不环绕 —— 跳转是显式动作）。
    pub fn jump_to(&mut self, idx: usize) {
        if idx < self.slots.len() {
            self.focus = idx;
        }
    }

    /// 当前槽位是否被焦点命中（供渲染高亮）。
    pub fn is_focused(&self, idx: usize) -> bool {
        idx == self.focus
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ring() -> FocusRing {
        FocusRing::from_names(&["input", "model", "effort", "mode", "permission", "quick", "tips"])
    }

    #[test]
    fn starts_at_first_slot() {
        assert_eq!(ring().focus(), 0);
        assert_eq!(ring().current_name(), Some("input"));
    }

    #[test]
    fn next_walks_forward() {
        let mut r = ring();
        assert_eq!(r.next(), 1);
        assert_eq!(r.next(), 2);
        assert_eq!(r.current_name(), Some("effort"));
    }

    #[test]
    fn next_wraps_around() {
        // 核心性质：到末尾再 next 回到开头（环，不是线性）
        let mut r = ring();
        let n = r.len();
        for _ in 0..n {
            r.next();
        }
        assert_eq!(r.focus(), 0, "a full cycle must return to slot 0");
    }

    #[test]
    fn prev_wraps_to_the_end() {
        let mut r = ring();
        assert_eq!(r.prev(), r.len() - 1, "prev from slot 0 wraps to the last");
        assert_eq!(r.current_name(), Some("tips"));
    }

    #[test]
    fn prev_then_next_is_identity() {
        let mut r = ring();
        let start = r.focus();
        r.prev();
        r.next();
        assert_eq!(r.focus(), start);
    }

    #[test]
    fn single_slot_ring_stays_put() {
        let mut r = FocusRing::from_names(&["only"]);
        assert_eq!(r.next(), 0);
        assert_eq!(r.prev(), 0);
        assert_eq!(r.focus(), 0, "single-slot ring must not move");
    }

    #[test]
    fn empty_ring_is_noop() {
        let mut r = FocusRing::new(vec![]);
        assert!(r.is_empty());
        assert_eq!(r.len(), 0);
        assert_eq!(r.next(), 0, "empty ring: next is a no-op");
        assert_eq!(r.prev(), 0, "empty ring: prev is a no-op");
        assert_eq!(r.current_name(), None);
    }

    #[test]
    fn jump_to_sets_focus() {
        let mut r = ring();
        r.jump_to(4);
        assert_eq!(r.focus(), 4);
        assert_eq!(r.current_name(), Some("permission"));
    }

    #[test]
    fn jump_out_of_range_is_ignored() {
        // 跳转是显式动作 ⇒ 越界不变（不 clamp、不环绕）
        let mut r = ring();
        r.jump_to(99);
        assert_eq!(r.focus(), 0, "out-of-range jump must be ignored");
    }

    #[test]
    fn is_focused_marks_only_current() {
        let mut r = ring();
        r.jump_to(2);
        assert!(r.is_focused(2));
        assert!(!r.is_focused(0));
        assert!(!r.is_focused(3));
    }

    #[test]
    fn upstream_ring_shape_matches() {
        // 上游明文：input box → 四个 param 段 → quick actions → Tips 行
        let r = FocusRing::from_names(&["input", "model", "effort", "mode", "permission", "quick", "tips"]);
        assert_eq!(r.len(), 7);
        assert_eq!(r.current_name(), Some("input"));
    }
}

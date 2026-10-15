//! # nt_neocode_doom —— 重复调用计数器（D5，政策簇）
//!
//! ## 吸收来源
//!
//! OpenCode `doom_loop` 权限（`opencode.ai/docs/permissions`，MIT，2026-10-14 实取）：
//! 同一工具调用连 3 次完全相同输入即触发（默认 ask）。
//!
//! ## 熔炼判断
//!
//! 卡死检测是**权限事件**，不是日志事后看 —— 本仓 `nt_store_run_facts`／
//! `nt_neocode_retention` 只记不拦，缺的正是"数到 3 就举手"这一纯计数器。
//! 本模块只计数（`observe` 返回是否触发），**禁自带阻断**：
//! 触发后问不问、拦不拦，一律由 `nt_neocode_permission` 定（单主表 D1）。
//!
//! ## Safety
//!
//! 纯数据＋纯方法：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。

/// 连击触发数（上游：同一工具调用重复 3 次）。
pub const DOOM_STRIKES: u32 = 3;

/// 重复调用计数器。
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DoomWatch {
    last_tool: String,
    last_input: String,
    count: u32,
}

impl DoomWatch {
    pub fn new() -> Self {
        Self::default()
    }

    /// 观测一次工具调用。连击数达 [`DOOM_STRIKES`] ⇒ `true`（触发）。
    ///
    /// - 工具不同 ⇒ 重置；
    /// - 输入差一字节 ⇒ 重置；
    /// - 触发后继续相同调用 ⇒ 保持 `true`（不是"第 3 次才 true 一次"，
    ///   调用方问过之后仍可凭它保持限流态）。
    pub fn observe(&mut self, tool: &str, input: &str) -> bool {
        if self.count > 0 && self.last_tool == tool && self.last_input == input {
            self.count += 1;
        } else {
            self.last_tool = tool.to_string();
            self.last_input = input.to_string();
            self.count = 1;
        }
        self.count >= DOOM_STRIKES
    }

    /// 当前连击数（0＝无在途连击）。
    pub fn streak(&self) -> u32 {
        self.count
    }

    /// 手动重置（如会话切换、任务完成）。
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_strikes_no_trip() {
        let mut w = DoomWatch::new();
        assert!(!w.observe("Bash", "sleep 60"));
        assert!(!w.observe("Bash", "sleep 60"));
        assert_eq!(w.streak(), 2);
    }

    #[test]
    fn third_identical_trips() {
        let mut w = DoomWatch::new();
        w.observe("Bash", "sleep 60");
        w.observe("Bash", "sleep 60");
        assert!(w.observe("Bash", "sleep 60"));
        assert_eq!(w.streak(), 3);
    }

    #[test]
    fn fourth_still_tripped() {
        // ★ `>=` 不是 `==`：触发后相同调用保持限流态（变异探针即改 >=→==）
        let mut w = DoomWatch::new();
        for _ in 0..3 {
            w.observe("Bash", "sleep 60");
        }
        assert!(w.observe("Bash", "sleep 60"));
        assert_eq!(w.streak(), 4);
    }

    #[test]
    fn one_byte_diff_resets() {
        let mut w = DoomWatch::new();
        w.observe("Bash", "sleep 60");
        w.observe("Bash", "sleep 60");
        assert!(!w.observe("Bash", "sleep 61"), "差一字节即重置");
        assert_eq!(w.streak(), 1);
    }

    #[test]
    fn tool_change_resets() {
        let mut w = DoomWatch::new();
        w.observe("Bash", "x");
        w.observe("Bash", "x");
        assert!(!w.observe("Edit", "x"), "换工具即重置");
        assert_eq!(w.streak(), 1);
    }

    #[test]
    fn manual_reset_clears() {
        let mut w = DoomWatch::new();
        w.observe("Bash", "x");
        w.reset();
        assert_eq!(w.streak(), 0);
        assert!(!w.observe("Bash", "x"));
    }
}

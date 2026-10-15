//! NT-OP-STATE — 操作状态机（ToolDecisionCard 状态熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯状态迁移：Idle → Pending → Running → {Success, Error}，非法跃迁拒绝。
//! 渲染是 TUI 层的事。无 unwrap / expect / panic.

/// 操作状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NtOpState {
    Idle,
    Pending,
    Running,
    Success,
    Error,
}

/// 合法跃迁表（调用方按返回值推进；`false` = 非法跃迁，状态不变）。
pub fn nt_op_advance(state: &mut NtOpState, next: NtOpState) -> bool {
    let ok = matches!(
        (*state, next),
        (NtOpState::Idle, NtOpState::Pending)
            | (NtOpState::Pending, NtOpState::Running)
            | (NtOpState::Running, NtOpState::Success)
            | (NtOpState::Running, NtOpState::Error)
    );
    if ok {
        *state = next;
    }
    ok
}

/// 是否终态（调用方据此回收）。
pub fn nt_op_terminal(state: NtOpState) -> bool {
    matches!(state, NtOpState::Success | NtOpState::Error)
}

/// 热插拔标记：操作状态。
pub struct NtOpStatePlugin;

impl super::nt_plugin::CrystalPlugin for NtOpStatePlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_op_state"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "observability"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["op_advance", "op_terminal"]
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
    fn test_legal_path_and_terminal() {
        let mut s = NtOpState::Idle;
        assert!(nt_op_advance(&mut s, NtOpState::Pending));
        assert!(nt_op_advance(&mut s, NtOpState::Running));
        assert!(!nt_op_terminal(s));
        assert!(nt_op_advance(&mut s, NtOpState::Error));
        assert!(nt_op_terminal(s));
    }

    #[test]
    fn test_illegal_jump_rejected() {
        let mut s = NtOpState::Idle;
        assert!(!nt_op_advance(&mut s, NtOpState::Success), "跳跃必须拒");
        assert_eq!(s, NtOpState::Idle, "拒后状态不变");
        assert!(!nt_op_advance(&mut s, NtOpState::Running));
    }
}

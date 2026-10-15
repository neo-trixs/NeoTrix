//! NT-WORKSPACE — 工作区隔离键（PilotDeck WorkSpace + fastclaw per-chatter 熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯键作用域：`ws/key` 命名 + 跨区读检查（前缀比对）。
//! 多项目隔离的执行语义（配额/回滚）是上层的事，不在本模块。无 unwrap / expect / panic。

/// 作用域键：`ws/key`；任一为空 ⇒ `None`（无归属不命名）。
pub fn nt_scope_key(ws: &str, key: &str) -> Option<String> {
    if ws.is_empty() || key.is_empty() {
        return None;
    }
    Some(format!("{ws}/{key}"))
}

/// 隔离检查：scoped key 的 ws 前缀必须等于当前 ws（跨区读 ⇒ `false`）。
pub fn nt_isolation_ok(scoped_key: &str, current_ws: &str) -> bool {
    if current_ws.is_empty() {
        return false;
    }
    match scoped_key.find('/') {
        Some(i) => &scoped_key[..i] == current_ws,
        None => false,
    }
}

/// 来源白名单（Obsidian 白名单熔炼）：路径命中任一允许前缀（点边界）⇒ `true`。
/// 空表 ⇒ 全拒（默认拒绝，白名单语义）。
pub fn nt_allow_prefix(path: &str, allowed: &[&str]) -> bool {
    allowed
        .iter()
        .any(|p| !p.is_empty() && (path == *p || path.starts_with(&format!("{p}/"))))
}

/// 工作区配额（WorkSpace 配额语义熔炼）：用量记账 + 上限门。
/// 纯计数器（持久化是调用方的事）。
#[derive(Debug, Default)]
pub struct NtWsQuota {
    pub limit: u64,
    pub used: u64,
}

impl NtWsQuota {
    pub fn new(limit: u64) -> Self {
        Self { limit, used: 0 }
    }

    /// 消费 `n`（超限 ⇒ `false` 且不扣；limit 为 0 ⇒ 永假）。
    pub fn try_consume(&mut self, n: u64) -> bool {
        if self.limit == 0 || self.used.saturating_add(n) > self.limit {
            return false;
        }
        self.used += n;
        true
    }

    pub fn remaining(&self) -> u64 {
        self.limit.saturating_sub(self.used)
    }
}

/// 热插拔标记：工作区。
pub struct NtWorkspacePlugin;

impl super::nt_plugin::CrystalPlugin for NtWorkspacePlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_workspace"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "memory"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec![
            "scope_key",
            "isolation_check",
            "allow_prefix",
            "quota_enforce",
        ]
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
    fn test_scope_and_isolation() {
        assert_eq!(nt_scope_key("proj-a", "mem"), Some("proj-a/mem".into()));
        assert_eq!(nt_scope_key("", "mem"), None);
        assert_eq!(nt_scope_key("proj-a", ""), None);
        assert!(nt_isolation_ok("proj-a/mem", "proj-a"));
        assert!(!nt_isolation_ok("proj-b/mem", "proj-a"), "跨区读必须判红");
        assert!(!nt_isolation_ok("bare", "proj-a"));
        assert!(!nt_isolation_ok("proj-a/mem", ""));
    }

    #[test]
    fn test_allow_prefix_boundary() {
        let allowed = ["notes", "proj/docs"];
        assert!(nt_allow_prefix("notes/a.md", &allowed));
        assert!(nt_allow_prefix("notes", &allowed));
        assert!(
            !nt_allow_prefix("notebook/a.md", &allowed),
            "非点边界不命中"
        );
        assert!(!nt_allow_prefix("x", &allowed));
        assert!(!nt_allow_prefix("notes/a.md", &[]), "空表全拒");
    }

    #[test]
    fn test_quota_never_overdraws() {
        let mut q = NtWsQuota::new(10);
        assert!(q.try_consume(7));
        assert!(!q.try_consume(4), "超限不扣");
        assert_eq!(q.remaining(), 3);
        assert!(q.try_consume(3));
        assert_eq!(q.remaining(), 0);
        assert!(!NtWsQuota::new(0).try_consume(1), "零限额永假");
    }
}

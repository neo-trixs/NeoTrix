//! NT-INCREMENTAL-INDEX — 增量序号台账（增量重建 + 20k cap 熔炼，2026-10-15，取设计不抄码）。
//!
//! 只做纯序号账：已应用序号水位 + 上限门（超 cap 拒收，由调用方先截断）。
//! 重建执行是管线层的事，不在本模块。无 unwrap / expect / panic.

/// 增量台账。
#[derive(Debug, Default)]
pub struct NtIncrementalIndex {
    applied_through: u64,
    cap: u64,
}

impl NtIncrementalIndex {
    pub fn new(cap: u64) -> Self {
        Self {
            applied_through: 0,
            cap,
        }
    }

    /// 准入一批序号：全部 ≤ 水位 ⇒ 重放跳过（返回 0）；首个 > 水位者起算；
    /// 會使水位超 cap ⇒ `Err`（调用方先截断到 cap 内再试）。
    pub fn admit(&mut self, seqs: &[u64]) -> Result<usize, String> {
        let mut fresh: Vec<u64> = seqs
            .iter()
            .copied()
            .filter(|s| *s > self.applied_through)
            .collect();
        fresh.sort_unstable();
        fresh.dedup();
        if fresh.is_empty() {
            return Ok(0);
        }
        let top = fresh[fresh.len() - 1];
        if top > self.cap {
            return Err(format!("seq {top} 超 cap {}", self.cap));
        }
        self.applied_through = top;
        Ok(fresh.len())
    }

    pub fn waterline(&self) -> u64 {
        self.applied_through
    }
}

/// 分批区间：总量按 cap 切 `[start, end)` 半开批（`admit` 的"先截断"即按此切）。
/// cap 为 0 ⇒ 空（零上限不产出批次）；waterline 起算。
pub fn nt_batch_ranges(total: u64, cap: u64, waterline: u64) -> Vec<(u64, u64)> {
    if cap == 0 || waterline >= total {
        return Vec::new();
    }
    let mut out = Vec::new();
    let mut cur = waterline;
    while cur < total {
        let end = cur.saturating_add(cap).min(total);
        out.push((cur, end));
        cur = end;
    }
    out
}

/// 热插拔标记：增量索引。
pub struct NtIncrementalIndexPlugin;

impl super::nt_plugin::CrystalPlugin for NtIncrementalIndexPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_incremental_index"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "memory"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["seq_admit", "batch_ranges"]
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
    fn test_admit_advances_waterline() {
        let mut idx = NtIncrementalIndex::new(20_000);
        assert_eq!(idx.admit(&[1, 2, 2, 3]).expect("cap 内必须收"), 3);
        assert_eq!(idx.waterline(), 3);
        assert_eq!(idx.admit(&[1, 2]).expect("重放跳过"), 0);
        assert_eq!(idx.waterline(), 3);
    }

    #[test]
    fn test_over_cap_rejected() {
        let mut idx = NtIncrementalIndex::new(5);
        assert!(idx.admit(&[1, 9]).is_err(), "超 cap 拒收");
        assert_eq!(idx.waterline(), 0, "拒收不推进水位");
    }

    #[test]
    fn test_batch_ranges_cover_exactly() {
        assert_eq!(nt_batch_ranges(10, 4, 0), vec![(0, 4), (4, 8), (8, 10)]);
        assert_eq!(nt_batch_ranges(10, 4, 8), vec![(8, 10)]);
        assert!(nt_batch_ranges(10, 0, 0).is_empty());
        assert!(nt_batch_ranges(5, 4, 5).is_empty());
    }
}

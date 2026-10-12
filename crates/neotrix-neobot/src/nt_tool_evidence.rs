//! `nt_tool_evidence` — 工具执行的权威证据缓冲 (NTH-A3 权威传播的载体)。
//!
//! ## 为什么存在（依赖方向决定的 pull 模型）
//!
//! NTH-A3 要求 `DispatchSpine` 标注的取得边界（`ProcessAuthority`）最终写入
//! `neotrix-core` 的 `evidence_ledger`。但依赖方向是 **core → neobot**
//! （`neotrix-core/Cargo.toml` 依赖本 crate），本 crate **不能**反向调用
//! `evidence_ledger` —— 直接写是结构上不可能的循环依赖。
//!
//! 合法通道因此是 **pull 模型**：
//!
//! ```text
//! DispatchSpine (标注权威)
//!   → nt_agent loop (执行点)  --record()-->  [本模块: 有界环形缓冲]
//!                                                  ↑ take_recent()
//!                              core: build_session_end_ledger (会话结束)
//!                                → evidence_ledger::add_evidence_full
//! ```
//!
//! 消费方在 core 侧（依赖方向的上游），拉取而非推入。
//!
//! ## 刻意的取舍
//!
//! - **drain 语义** (`take_recent`): 拉取即清空。多个会话结束钩子只会有一个
//!   拿到证据 —— 重复登记会让同一条工具结果在账本里出现两次，比丢失更糟
//!   （虚增证据量 = 虚增闭合度）。失败写盘的兜底在 core 侧钩子（已有
//!   Err 必须与成功可区分的先例）。
//! - **有界** (NTH-A5): 上限 [`CAPACITY`] 条，溢出丢**最旧**的。缓冲是
//!   可观测性的载体，不是账本本身 —— 账本（落盘）才是。
//! - **失败不断轮**: 记录失败只 `log::warn`，绝不让证据缓冲把一次成功
//!   的工具执行变成轮次失败。
//!
//! ## 空表语义
//!
//! 空缓冲 = 「这个进程还没执行过工具」，**不是**「工具都执行过但无证据」。
//! core 侧登记时按 NTH-A4 纪律处理：零条不冒充齐备。

use std::collections::VecDeque;
use std::sync::{Mutex, OnceLock};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::nt_plugins::ProcessAuthority;

/// 缓冲上限 (NTH-A5 有界一切)。溢出丢最旧。
pub const CAPACITY: usize = 256;

/// 单条工具执行证据。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolEvidenceRecord {
    /// 执行时刻 (Unix 秒；时钟异常降级为 0，禁 panic)。
    pub at: u64,
    /// 工具名（原样字符串，不区分 builtin/plugin）。
    pub tool: String,
    /// 取得边界 —— `DispatchSpine` 标注的权威。
    pub authority: ProcessAuthority,
    /// 执行是否成功（工具结果的 `ok`；Err 路径为 false）。
    pub ok: bool,
    /// 结果摘要（截断，防止缓冲被整段输出塞满）。
    pub detail: String,
}

impl ToolEvidenceRecord {
    /// 构造一条记录；`detail` 超过 [`DETAIL_CAP`] 字符即截断。
    pub fn new(tool: &str, authority: ProcessAuthority, ok: bool, detail: &str) -> Self {
        let at = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let detail = if detail.chars().count() > DETAIL_CAP {
            let cut: String = detail.chars().take(DETAIL_CAP).collect();
            format!("{cut}…")
        } else {
            detail.to_owned()
        };
        Self {
            at,
            tool: tool.to_owned(),
            authority,
            ok,
            detail,
        }
    }
}

/// 摘要截断上限（与插件账本行的 120 字符同口径）。
const DETAIL_CAP: usize = 120;

/// 有界环形缓冲 —— 可独立构造（测试用全局状态不互相污染）。
#[derive(Debug)]
pub struct ToolEvidenceBuffer {
    inner: Mutex<VecDeque<ToolEvidenceRecord>>,
    cap: usize,
}

impl ToolEvidenceBuffer {
    /// 用给定容量构造（生产用 [`CAPACITY`]，测试可用小容量钉住溢出行为）。
    pub fn with_capacity(cap: usize) -> Self {
        Self {
            inner: Mutex::new(VecDeque::with_capacity(cap.min(CAPACITY))),
            cap: cap.max(1),
        }
    }

    /// 记录一条；满则丢**最旧**。
    ///
    /// 锁中毒（同进程其它线程 panic 过）⇒ `log::warn` 后放弃本条，
    /// 不 panic、不 `unwrap` —— 证据缓冲永远不能把执行变成失败。
    pub fn record(&self, rec: ToolEvidenceRecord) {
        let Ok(mut q) = self.inner.lock() else {
            log::warn!(
                "[nt-tool-evidence] mutex poisoned; dropped evidence for {}",
                rec.tool
            );
            return;
        };
        if q.len() >= self.cap {
            q.pop_front();
        }
        q.push_back(rec);
    }

    /// 取走全部并清空（drain 语义 —— 会话结束钩子的拉取入口）。
    pub fn take_recent(&self) -> Vec<ToolEvidenceRecord> {
        match self.inner.lock() {
            Ok(mut q) => q.drain(..).collect(),
            Err(_) => {
                log::warn!("[nt-tool-evidence] mutex poisoned; take_recent returned empty");
                Vec::new()
            }
        }
    }

    /// 只读快照（不 drain）—— 审计/测试用。
    pub fn snapshot(&self) -> Vec<ToolEvidenceRecord> {
        match self.inner.lock() {
            Ok(q) => q.iter().cloned().collect(),
            Err(_) => {
                log::warn!("[nt-tool-evidence] mutex poisoned; snapshot returned empty");
                Vec::new()
            }
        }
    }

    /// 当前条数。
    pub fn len(&self) -> usize {
        self.inner.lock().map(|q| q.len()).unwrap_or(0)
    }

    /// 是否为空（语义：本进程还没记录过工具 —— 不是「无证据」的判断）。
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
}

impl Default for ToolEvidenceBuffer {
    fn default() -> Self {
        Self::with_capacity(CAPACITY)
    }
}

fn global() -> &'static ToolEvidenceBuffer {
    static GLOBAL: OnceLock<ToolEvidenceBuffer> = OnceLock::new();
    GLOBAL.get_or_init(ToolEvidenceBuffer::default)
}

/// 进程级记录入口 —— `nt_agent` loop 在每次真实执行后调用。
pub fn record(rec: ToolEvidenceRecord) {
    global().record(rec);
}

/// 进程级 drain 拉取 —— core 的会话结束钩子调用。
pub fn take_recent() -> Vec<ToolEvidenceRecord> {
    global().take_recent()
}

/// 进程级只读快照 —— 审计/测试。
pub fn snapshot() -> Vec<ToolEvidenceRecord> {
    global().snapshot()
}

/// 进程级条数。
pub fn len() -> usize {
    global().len()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rec(tool: &str) -> ToolEvidenceRecord {
        ToolEvidenceRecord::new(
            tool,
            ProcessAuthority::ShippedArtifact,
            true,
            "ok",
        )
    }

    // ========================================================================
    // 有界行为 (NTH-A5)
    // ========================================================================

    /// 上限生效: 灌 cap+N 条 ⇒ 恰好 cap 条, 且丢的是最旧。
    #[test]
    fn capacity_bounds_and_drops_oldest() {
        let buf = ToolEvidenceBuffer::with_capacity(4);
        for i in 0..10 {
            buf.record(ToolEvidenceRecord::new(
                &format!("tool_{i}"),
                ProcessAuthority::ShippedArtifact,
                true,
                "x",
            ));
        }
        assert_eq!(buf.len(), 4, "有界: 超限必须丢弃而不是无限增长");
        let snap = buf.snapshot();
        // 丢最旧 ⇒ 留下的是 tool_6..tool_9。
        assert_eq!(snap[0].tool, "tool_6", "溢出必须丢最旧 (FIFO)");
        assert_eq!(snap[3].tool, "tool_9");
    }

    /// take_recent 是 drain: 取走后清空, 再取为空。
    #[test]
    fn take_recent_drains() {
        let buf = ToolEvidenceBuffer::default();
        buf.record(rec("a"));
        buf.record(rec("b"));
        let got = buf.take_recent();
        assert_eq!(got.len(), 2);
        assert_eq!(buf.len(), 0, "drain 语义: 取走必须清空");
        assert!(buf.take_recent().is_empty(), "二次取必须为空");
    }

    /// snapshot 不 drain。
    #[test]
    fn snapshot_keeps_entries() {
        let buf = ToolEvidenceBuffer::default();
        buf.record(rec("a"));
        let _ = buf.snapshot();
        assert_eq!(buf.len(), 1, "snapshot 是只读的");
    }

    /// detail 超长截断 (缓冲不能被整段输出塞满)。
    #[test]
    fn detail_is_truncated() {
        let long = "x".repeat(DETAIL_CAP + 50);
        let r = ToolEvidenceRecord::new("t", ProcessAuthority::Undeclared, false, &long);
        assert!(r.detail.chars().count() <= DETAIL_CAP + 1, "超长摘要必须截断");
        assert!(r.detail.ends_with('…'), "截断必须带省略标记 (不得静默少字)");
    }

    // ========================================================================
    // 进程级入口
    // ========================================================================

    /// 全局 record → snapshot 能取回（用唯一工具名防并发测试串扰）。
    #[test]
    fn global_roundtrip_with_unique_marker() {
        let marker = format!("global_probe_{}", uuid::Uuid::new_v4());
        record(ToolEvidenceRecord::new(
            &marker,
            ProcessAuthority::ExternalService,
            true,
            "probe",
        ));
        let snap = snapshot();
        let hit = snap.iter().find(|r| r.tool == marker);
        assert!(hit.is_some(), "全局 record 后 snapshot 必须能取回本条");
        assert_eq!(hit.expect("上一行已证存在").authority, ProcessAuthority::ExternalService);
        // 不 drain 全局 —— 其它并发测试可能还在用。
    }

    // ========================================================================
    // 变异测试钉住 (门先证明能红)
    // ========================================================================

    /// 变异: 把容量判断改成恒假 (永不丢弃) ⇒ 本测试须红。
    #[test]
    fn mutation_pinning_capacity_enforced() {
        let buf = ToolEvidenceBuffer::with_capacity(2);
        for i in 0..50 {
            buf.record(rec(&format!("t{i}")));
        }
        assert!(
            buf.len() <= 2,
            "变异钉住: 容量判断若失效 (恒假), 49 条溢出会在这里暴露 (len={})",
            buf.len()
        );
    }

    /// 变异: 记录成功/失败标记被抹平 ⇒ 本测试须红。
    #[test]
    fn mutation_pinning_ok_flag_preserved() {
        let buf = ToolEvidenceBuffer::default();
        buf.record(ToolEvidenceRecord::new(
            "fail_tool",
            ProcessAuthority::Undeclared,
            false,
            "boom",
        ));
        let snap = buf.snapshot();
        assert!(!snap[0].ok, "变异钉住: 失败标记不得被抹成成功");
        assert_eq!(snap[0].authority, ProcessAuthority::Undeclared, "权威不得被改写");
    }
}

//! RE 能力面（L2 感知层 · 逆向工程）
//!
//! **立字**：本域回答「这个逆向目标，现在能不能被可信地分析」。
//! 它把「工具在不在」从散落在各处的隐式假设，变成一处**可查询、可测试、
//! fail-closed** 的裁决 —— 没装工具时明确报「不可分析」，绝不静默降级。
//!
//! **能力边界**：
//! - ✅ 工具注册表 / 目标形态适配 / 可用性探测 / 可分析性裁决
//! - ✅ 真实探测器（`nt_re_probe`：按 PATH 找可执行文件 ＋ 读版本号，
//!   超时执行**复用同层** `social_access::probe::run_with_timeout`）
//! - ✅ jadx 适配器（`nt_re_jadx`：解析反编译输出目录 ⇒ 类/包/行数事实；
//!   fake 树可单测，真机 e2e 只在装了 jadx 时跑）
//! - ❌ 不实现反编译算法（那是 Ghidra/jadx/ILSpy 的事）
//! - ❌ 不存领域经验库（已有 `experience` 子树，造第二套即平行机制）
//!
//! **为什么分两个文件**：`nt_re_capability`（契约，零 I/O 可单测）与
//! `nt_re_probe`（真实进程派生）分开 ⇒ 契约层的测试**不需要装任何工具**，
//! CI 上恒绿；真实探测的测试只用 `sh` 这类必然存在的系统工具。
//!
//! 熔炼来源与逐源判定见 `nt_re_capability` 模块头的表格（NTS-B10 URL-only）。

pub mod nt_re_capability;
pub mod nt_re_jadx;
pub mod nt_re_probe;

pub use nt_re_capability::{
    default_capabilities, Analyzability, ReCapability, ReProbe, ReProbeFn, ReRegistry, ReTarget,
    ReToolKind,
};
pub use nt_re_jadx::{run_jadx, summarize_output_dir, JadxError, JadxRunReport, JadxSummary};
pub use nt_re_probe::{analyzability_line, probe_report, system_probe};

//! RE 能力面（L2 感知层 · 逆向工程）
//!
//! **立字**：本域回答「这个逆向目标，现在能不能被可信地分析」。
//! 它把「工具在不在」从散落在各处的隐式假设，变成一处**可查询、可测试、
//! fail-closed** 的裁决 —— 没装工具时明确报「不可分析」，绝不静默降级。
//!
//! **能力边界**：
//! - ✅ 工具注册表 / 目标形态适配 / 可用性探测 / 可分析性裁决
//! - ❌ 不实现反编译算法（那是 Ghidra/jadx/ILSpy 的事）
//! - ❌ 不派生进程（探测器由上层注入，见 `nt_re_capability::ReProbeFn`）
//! - ❌ 不存领域经验库（已有 `experience` 子树，造第二套即平行机制）
//!
//! 熔炼来源与逐源判定见 `nt_re_capability` 模块头的表格（NTS-B10 URL-only）。

pub mod nt_re_capability;

pub use nt_re_capability::{
    default_capabilities, Analyzability, ReCapability, ReProbe, ReProbeFn, ReRegistry, ReTarget,
    ReToolKind,
};

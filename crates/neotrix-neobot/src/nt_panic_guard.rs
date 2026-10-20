//! `nt_panic_guard` — panic 隔离：把 panic 转成**普通失败**，而不是进程死亡。
//!
//! # 为什么需要
//!
//! 工具与引擎的执行链上仍有可达的 panic 面（索引越界、裸切片、`expect`），
//! 而 `run_loop` 之上**没有任何 unwind 边界** ⇒ 一次 panic 带走整个进程
//! （桌面端表现为「窗口突然没了」，用户以为应用崩了）。
//!
//! # 口径：panic = 本次动作失败，不是整轮失败
//!
//! - **工具 panic** ⇒ 转成 `ToolResult{ok:false}` ⇒ 模型看得见失败、可换路
//!   （既有失败路径 `nt_agent` 里 `Err` → `tool error: …` 已经在做这件事）；
//! - **引擎 panic** ⇒ 转成轮级 `Err` ⇒ 桌面显示「失败：…」，轮次照常收尾。
//!
//! # 边界
//!
//! - ⛔ **不用 `unsafe`**（`catch_unwind` 是安全 API；`#![forbid(unsafe_code)]` 不受影响）。
//! - ⚠️ `AssertUnwindSafe` 是**必需**的：闭包要捕获 `&mut` 引用（工具执行要改预算/账本）。
//!   这意味着「panic 后状态可能半改」——但「半改」远好于「整进程死」。
//! - ⚠️ 默认 panic hook 仍会把 panic 打到 stderr（终端可见、UI 不可见）——这是**故意**：
//!   留痕比静默好。
//! - ⚠️ 本模块**不能**修复 panic 的根因（那要逐个改 `expect`/裸下标），
//!   它只保证「一处坏不带走全局」。

use crate::nt_error::NtBotError;

/// 把 panic 载荷转成可读文本（非字符串载荷也要有话可说）。
pub fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    if let Some(s) = payload.downcast_ref::<&'static str>() {
        (*s).to_owned()
    } else if let Some(s) = payload.downcast_ref::<String>() {
        s.clone()
    } else {
        "non-string panic payload".to_owned()
    }
}

/// 执行闭包；**panic** ⇒ `Err`（普通失败），其余原样透传。
///
/// `what` 是动作名（如 `"tool"` / `"engine"`）⇒ 错误文本能说清「谁炸了」。
pub fn guard<T>(
    what: &str,
    f: impl FnOnce() -> Result<T, NtBotError>,
) -> Result<T, NtBotError> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)) {
        Ok(result) => result,
        Err(payload) => Err(NtBotError::Invalid(format!(
            "{what} panicked: {}",
            panic_message(payload.as_ref())
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn 正常结果原样透传() {
        let v = guard("ok", || Ok::<_, NtBotError>(7)).expect("透传");
        assert_eq!(v, 7);
    }

    #[test]
    fn panic_变成普通失败而不是进程死() {
        let err = guard("tool", || -> Result<u8, NtBotError> { panic!("boom-{}", 7) })
            .expect_err("必须转成 Err");
        let text = err.to_string();
        assert!(text.contains("tool panicked"), "{text}");
        assert!(text.contains("boom-7"), "panic 原文要能被看见：{text}");
    }

    #[test]
    fn 非字符串载荷也有话可说() {
        let err = guard("engine", || -> Result<u8, NtBotError> { panic_any(42u32) })
            .expect_err("必须转成 Err");
        let text = err.to_string();
        assert!(text.contains("engine panicked"), "{text}");
        assert!(text.contains("non-string"), "{text}");
    }

    fn panic_any<T: std::any::Any + Send>(v: T) -> ! {
        std::panic::panic_any(v)
    }
}

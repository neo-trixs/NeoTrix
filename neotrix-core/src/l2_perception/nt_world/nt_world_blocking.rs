//! nt_world_blocking — L2 阻塞调用的安全通道（reqwest::blocking 类）。
//!
//! 判据与 l4 `nt_http::run_blocking` 同源（2026-10-19 §15.5 审计后立）：
//! - MultiThread runtime 内 ⇒ `block_in_place`（闭包经 `exit_runtime` 包裹 = NotEntered，
//!   reqwest::blocking 内部临时 runtime 的 drop 检查通过）
//! - 无 runtime（同步 main / 独立线程）⇒ 直执
//! - current_thread runtime ⇒ 直执（⛔ 残余：该上下文内 reqwest::blocking 仍会 panic；
//!   生产链条均为 MultiThread，仅测试辅助场景受影响——同 l4 帮助函数的既有容忍口径）
//!
//! 背景：reqwest 0.12 的 blocking API 在 debug 构建里每次 `wait()` 会建一个临时
//! tokio runtime 并 drop；drop 若发生在 Entered 上下文即 panic
//! (`Cannot drop a runtime in a context where blocking is not allowed...`)。
//! daemon 的 `spawn_handler!` 各 handler 跑在 MultiThread worker（Entered）⇒
//! 任何「async handler → 同步函数 → reqwest::blocking」链必须经本通道。
//!
//! 现场证据（§15.5 审计 2026-10-19，137 行命中 / 61 行必炸）：
//! - 链① `handle_curiosity`（run.rs:1007 tokio::spawn）→ `absorb_research_query`
//!   → `UnifiedSearch::search` → 12 个 data_source 后端 blocking client；
//! - 链② SEAL `ExternalKnowledgeAbsorbStage`（每 20 iteration）→
//!   `ExplorationEngine::run_cycle` → GitHub/arXiv blocking client。

/// 在（可能的）tokio 上下文中安全执行阻塞闭包。
///
/// 与 l4 `nt_http::run_blocking` 同判据；本函数为 L2 面（nt_world）内的同源副本，
/// 避免跨层引用（l2 不应依赖 l4 的 memory-kb 模块）。
pub(crate) fn run_blocking<T>(f: impl FnOnce() -> T) -> T {
    match tokio::runtime::Handle::try_current() {
        Ok(h) if h.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread => {
            tokio::task::block_in_place(f)
        }
        _ => f(),
    }
}

#[cfg(test)]
mod tests {
    use super::run_blocking;

    /// 机制筋骨①（先红证据）：MultiThread worker（Entered）内直调
    /// reqwest::blocking 必 panic —— 这正是 §15.5 判定「必炸」的机制本体。
    /// ⛔ 若本测试意外变绿（不 panic），说明机制判据失效，链路修复须重评。
    #[test]
    fn plain_blocking_request_in_worker_panics() {
        let rt = tokio::runtime::Runtime::new().expect("multi-thread rt");
        let res = rt.block_on(async {
            tokio::spawn(async {
                // 本地拒连即可：panic 发生在 reqwest 临时 runtime 的 drop，
                // 与连接结果无关。
                let _ = reqwest::blocking::get("http://127.0.0.1:1/");
            })
            .await
        });
        let err = res.expect_err("worker 内直调应 panic（机制筋骨，变绿=判据失效）");
        assert!(err.is_panic(), "应为 panic 类 JoinError: {err:?}");
    }

    /// 机制筋骨②（修后绿）：同上下文经 run_blocking 包裹后，请求返回 Err 而非 panic。
    #[test]
    fn wrapped_blocking_request_in_worker_ok() {
        let rt = tokio::runtime::Runtime::new().expect("multi-thread rt");
        let res = rt.block_on(async {
            tokio::spawn(async {
                run_blocking(|| {
                    reqwest::blocking::get("http://127.0.0.1:1/")
                        .map(|_| ())
                        .map_err(|e| e.to_string())
                })
            })
            .await
        });
        let outcome = res.expect("包裹后不应 panic");
        assert!(outcome.is_err(), "127.0.0.1:1 应拒连: {outcome:?}");
    }

    /// 机制筋骨③（修后绿）：client 构建路径（wait::timeout）同样被通道覆盖。
    #[test]
    fn wrapped_blocking_client_build_in_worker_ok() {
        let rt = tokio::runtime::Runtime::new().expect("multi-thread rt");
        let res = rt.block_on(async {
            tokio::spawn(async {
                run_blocking(|| {
                    let _c = reqwest::blocking::Client::new();
                    42u32
                })
            })
            .await
        });
        assert_eq!(res.expect("包裹后不应 panic"), 42);
    }
}

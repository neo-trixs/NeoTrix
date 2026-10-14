/// 内核-插件分离 pilot（2026-10-14，EVOLUTION-ARCH Task 3）。
///
/// 判据：零生产消费者 + 仅 super:: 引用 ⇒ 移动安全。
/// 首个入住者：`provider_abstraction`（589 行 / 6 文件）。
/// 后续推广：`mcp_protocol` 等同型模块。
///
/// ⚠️ 移动不改变语义：旧路径 `nt_act::provider_abstraction::*` 经
///    `pub mod` + `pub use` 重导出保持可达，外部消费者零改动。
pub mod provider_abstraction;
pub mod mcp_protocol;

pub use provider_abstraction::{
    Message, CompletionRequest, CompletionResponse, LlmProvider,
    ProviderConfig, ProviderRegistry, CostAwareRouter,
};

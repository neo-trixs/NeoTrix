//! L0 Substrate Layer - Foundation modules

pub mod nt_core_error;
pub mod nt_core_hot_data;
pub mod nt_core_layer;
/// Shared time utilities (now_secs, now_millis)
pub mod nt_core_time;

/// SelfTest trait — 跨模块共享的自测试接口定义 (下沉自 L6)
pub mod nt_core_self_test;

/// 统一能力接口类型定义 (下沉自 L6 nt_core_capability)
pub mod nt_core_capability_types;

/// Math utilities (cosine similarity, URL normalization, Hamming distance)
pub mod nt_core_math;

/// 离线 ELF 布局解析 —— 零外部依赖的字节级 ELF 头/节/段/符号/重定位解析。
///
/// 纯字节原语，不依赖任何高层模块（方向律：最低共同点落 L0）。
/// 契约细节与上游来源见 `docs/architecture/ABSORPTION-rea-elf-2026-10-10.md`。
pub mod nt_elf_layout;

/// E₈ × 64 state-space reasoning model (hexagram→reasoning mode mapping)
pub mod nt_core_hex;

/// Shared types (Modality, E8VsaEmbedding) — broken from circular deps
pub mod nt_core_shared_types;

/// KB 存储原语 — 消除低层→L6 反向依赖 (re-export from l6_meta)
pub mod nt_core_kb_primitives;

/// 内部状态统一落 KB 构造 (save/load/delete) — 从 l5_cognition 下沉, 消除 L3→L5 违规
pub mod nt_core_state;

/// 成本计量 — 从 L6 提到 L0，消除 L1/L4 对 L6 的直接引用。
///
/// 模块体**物理上就住在这里**（`l0_substrate/nt_cost_tracker.rs`），
/// 不要用 `#[path]` 指回 `l6_meta/` —— 那样会在 `l6_meta/` 留下一个
/// 「没有任何 `mod` 声明」的孤儿 `.rs` 文件，`check-truth-surface.sh`
/// 会判 **UNDECLARED**（本轮真踩过一次：门抓到了我自己引入的这个幻影）。
pub mod nt_cost_tracker;

/// NT-MEMORY 四态记忆资产模型 — 消除低层→L6 反向依赖 (re-export from l6_meta)
pub mod nt_core_memory_asset;

/// Platform initialization, pipeline, agents — migrated from core/
pub mod nt_core_platform;

/// DI container — dependency injection
pub mod nt_core_di;

/// Event system
pub mod nt_core_event;

/// Core traits
pub mod nt_core_traits;

/// L0 Substrate shared types — foundational types moved from L1/L2
pub mod nt_core_substrate_types;

/// Span tracking
pub mod nt_core_span;

/// Telemetry store
pub mod nt_core_telemetry;

/// Schema watchdog
pub mod nt_core_schema_watchdog;

/// Semantic cache
pub mod nt_core_cache;

/// Test selection engine
pub mod nt_core_qtest;

/// Answer engine
pub mod nt_core_answer_engine;

/// Tool contract system — coverage semantics, tool shapes, evidence records.
/// Absorbed from morluto/rea (MIT). See docs/architecture/ABSORPTION-REA-FULL-2026-10-15.md.
pub mod nt_tool_contract;

/// JSON Lines structured streaming output (migrated from cli/jsonl_stream)
pub mod nt_core_jsonl;

/// Awareness monitor + consciousness types (orphan wired T45+1; 3rd CoreSnapshot adjudication pending T39)
pub mod nt_core_consciousness_types;
pub mod proxy_daemon_wrapper;
/// uniffi 绑定（GWT attention / types）—— 第二棵树回流，自 neotrix/ffi 迁入。
/// 保留原 `ios-bridge` 门控：默认 feature 集不编译该目录。
#[cfg(feature = "ios-bridge")]
pub mod ffi;
pub mod nt_core_event_bus;
pub mod nt_core_event_runtime;
pub mod nt_cas;
pub mod nt_platform;
// 2026-10-03 从 `l5_cognition/nt_core_dispatch.rs` **下沉**到基座。
// 依据：该模块**零 use、纯 std、完全自包含**，且它的消费者
// （`nt_core_event_bus` / 原 `nt_io_mcp_bridge`，后者已于 2026-10-10 删除）**都不在 L5**
// ⇒ 原位置是历史偶然；留在 L5 会让基座依赖顶层（近循环倒置）。
// `l5_cognition::nt_core_dispatch` 保留 `pub use` 再导出 ⇒ 调用方路径不变。
pub mod nt_core_dispatch;
// 2026-10-05 吸收 `HKUDS/Vibe-Trading`（MIT）的 `agent/evals/harness/`：
// 确定性、**纯产物**的四值判定层（PASS/FAIL/NOT_EVALUABLE/INVALID_ARTIFACT）。
// 落 L0 的依据：**零 IO、零时钟、零依赖**（只 `use` 已有依赖
// `neotrix_neobot::nt_determinism::Digest`），输入全是自有数据
// ⇒ 每层都能经 L0 facade 取用，不引入任何反向依赖。

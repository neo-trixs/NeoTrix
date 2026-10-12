pub mod traits;
pub mod nt_act;
pub mod nt_io;
pub mod nt_media; // 统一媒体能力 (detect/router/streaming)

/// L1 → L0 error conversions (moved from l0_substrate to respect L0 ← L1 direction)
pub mod error_conversions;
pub mod nt_io_download; // 下载引擎 (自研，无外部依赖)

pub mod nt_memory_spatial; // moved from L2 (no L2 deps, spatial storage belongs in L1)
pub mod nt_action_facade; // L1 行动层唯一门面 (sole facade)
pub mod nt_conn; // migrated from cli/nt_conn
pub mod nt_router; // migrated from cli/nt_router

// 从 core/ 迁移的 L1 模块
pub mod nt_core_bank;
pub mod nt_core_graph;
pub mod nt_core_memory_budget;
pub mod nt_core_resource_pool;
pub mod nt_core_edit;
pub mod nt_core_embed;
pub mod nt_core_llm;
pub mod nt_core_task_dispatcher;
pub mod nt_capability_bridge; // 经验 → 能力节点迭代目标桥（第二棵树回流，自 neotrix/ 迁入）
/// 统一文件能力门面 + 子树（第二棵树回流，自 neotrix/nt_file_ability.rs + nt_file_ability/ 迁入）
pub mod nt_file_ability;
pub mod nt_model_cli; // 模型 CLI 问答桥 → 晶体 NtLlmAsk（外部命令仅为资源）
pub mod nt_free_pool; // 池免费模型智能调用 → 晶体 NtLlmAsk（轮转+故障转移+冷却）
pub mod nt_stdin_human; // 终端里的人 → 晶体 NtHumanChannel（窗口回话）
pub mod nt_dialogue_tui; // 对话终端 TUI 形态 → 晶体 NtHumanChannel（借鉴 Claude/opencode）
pub mod nt_tui_app; // v2 事件驱动会话应用（工作线程 + 实时渲染 + Esc 取消）
pub mod nt_tui_theme; // TUI 配色集中点（v1+v2 共用；走 nt_action_facade 以免新增层违规）
// 2026-10-12 吸收 ccch1mneyyy/dsh-TUI（MIT）：终端输入卫生 / 跨 agent 会话导入的确定性
// 幂等 / ctx+TPS 计量语义。零 I/O 纯规则 ⇒ 与 nt_stdin_human 同属人类接口簇，无新增层违规。
// 落账见 docs/architecture/ABSORPTION-DSH-TUI-2026-10-12.md；消费者见 bin/nt_neocli.rs。
pub mod nt_neocli;
pub mod nt_core_harness;
pub mod nt_core_simulate_engine;

// L1 基础设施层
pub mod nt_infra_tracing;
pub mod nt_infra_breaker;
pub mod nt_infra_semantic_router; // moved from L2 (no L2 deps, pure L1 infrastructure)
pub mod nt_infra_agent_card;
pub mod nt_infra_scatter_gather;
pub mod nt_infra_persistence;
pub mod nt_infra_learning;
pub mod nt_infra_integration;
/// AI Infrastructure: isolated environments, fast boot, OCI runtime (integrated from arcboxlabs/arcbox)
pub mod nt_infra_ai;

// ============================================================================
// Absorbed — 从 neotrix-sim 吸收
// ============================================================================
// Backward-compatible re-export: nt_memory moved to L4 but binaries still reference l1_action::nt_memory
pub use crate::l1_action::nt_action_facade::nt_memory;

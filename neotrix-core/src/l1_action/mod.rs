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
// E6（2026-10-14）：nt_core_graph 片收敛 —— 删 core 侧副本，改从 neotrix_types 重导出。
// 依据：两侧 HyperGraph 实现完全相同（各 216 行，去格式后 0 差异），types 侧是真身。
// core 侧独有的 GraphNode/GraphEdge/KnowledgeGraph/Community 在 graph.rs 外无实际代码使用
// （仅 knowledge_storage.rs:346 一处注释引用），属死代码，随副本一并删除。
pub use neotrix_types::core::nt_core_graph;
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
pub mod nt_crystal_verifier; // 代码校验执行面 → 晶体 NtCodeVerify（白名单编译器 + 隔离目录 + 超时）
pub mod nt_free_pool; // 池免费模型智能调用 → 晶体 NtLlmAsk（轮转+故障转移+冷却）
pub mod nt_stdin_human; // 终端里的人 → 晶体 NtHumanChannel（窗口回话）
pub mod nt_dialogue_tui; // 对话终端 TUI 形态 → 晶体 NtHumanChannel（借鉴 Claude/opencode）
pub mod nt_term_query; // 启动期终端能力查询（B11 首发送点：mio 就绪门控读窗 + 剩余字节解码）
pub mod nt_tui_app; // v2 事件驱动会话应用（工作线程 + 实时渲染 + Esc 取消）
pub mod nt_tui_theme; // TUI 配色集中点（v1+v2 共用；走 nt_action_facade 以免新增层违规）
pub mod nt_hook_exec; // P0-1 hooks 执行器 v2（command/http/mcp 三型投递；bin+TUI 共用，DESIGN §D8）
pub mod nt_openui; // OpenUI 生成式 UI 渲染（open-intelligent-ui 熔炼）
pub mod nt_solid_glass; // Solid Glass 设计系统（solid-glass 熔炼）
// 2026-10-13：nt_neocli 13 纯规则模块已抽成独立 crate `nt-neocli-rules`
//（仿 nt-term-viz 先例；验证永久脱离主树红绿）。消费者见 bin/nt_neocli.rs。
// 2026-10-14 改名：crate → `nt-neocode-rules`，消费者 → bin/nt_neocode.rs。
// 2026-10-18 退役：孤儿遗留 `nt-neocli-rules` 已删（T10 裁决；零消费者；git 历史保留）。
pub mod nt_core_harness;
pub mod nt_core_simulate_engine;

// L1 基础设施层
// 2026-10-14 分域：8 文件 ＋ nt_infra_ai 目录收进 nt_infra/ 子域（内容零改动）。
// 职责一句话见 nt_infra/mod.rs 的「立字」段；旧路径 nt_infra_* 不留兼容别名。
pub mod nt_infra;

// ============================================================================
// Absorbed — 从 neotrix-sim 吸收
// ============================================================================
// Backward-compatible re-export: nt_memory moved to L4 but binaries still reference l1_action::nt_memory
pub use crate::l1_action::nt_action_facade::nt_memory;

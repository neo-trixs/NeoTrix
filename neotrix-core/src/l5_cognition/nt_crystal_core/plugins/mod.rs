//! # 晶体插件子树 — 可热插拔能力与内核的分离位
//!
//! ## 边界判据（机械，无国籍：2026-10-09 实测）
//! - **内核**（`super::` 顶层保留）：有生产构造/调用点
//!   （bin / entry / 层 / facade），或被内核使用。
//! - **插件**（本目录）：两者皆无 —— 只有自身测试与插件间互引。
//!   移入此处 = **孵化位**，不是删除；一旦拿到生产调用点即迁回顶层。
//!
//! ## 方向律（门 `scripts/check-crystal-plugins.sh` 强制）
//! - 内核文件**禁止**引用 `plugins::`（引用即跨层回指，CI 红）。
//! - 插件**可以**引用内核（`super::super::…`）：插件消费内核能力是合法方向。
//! - 插件间互引走 `super::…`（同级），与搬迁前相对结构一致。
//!
//! ## 热插拔机制
//! 统一契约见 [`nt_plugin::CrystalPlugin`]，进程级注册表见
//! [`nt_plugin::global_plugin_registry`]。`nt-crystal-serve` 的
//! `/v1/capabilities` 把注册表状态如实上报
//! （`hot_reload_capabilities` + `crystal_plugins`），
//! 此前该字段恒为 `false`（"尚未实现"，serve bin 内自述）。

pub mod nt_plugin;

pub mod nt_agent_orchestrator;
pub mod nt_arbitrator;
pub mod nt_cross_source;
pub mod nt_ctm;
pub mod nt_developmental_training;
pub mod nt_failure_diagnosis;
// 2026-10-24 边界修复：`nt_ingestion` 已提升为**内核模块**（`super::nt_ingestion`）——
// 内核 `engine.rs` 需要它，而 G1 禁止内核引用 plugins::。此处保留兼容路径
// （旧路径 `plugins::nt_ingestion::*` 必须继续可用）。
pub use super::nt_ingestion;
pub use nt_ingestion_plugin::NtIngestionPlugin;
pub mod nt_knowledge_graph;
pub mod nt_link_graph_active;
pub mod nt_memory_architecture;
pub mod nt_memory_orchestrator;
pub mod nt_meta_cognitive;
pub mod nt_meta_metrics;
pub mod modules;
pub mod nt_multi_graph_memory;
pub mod nt_archive_train;
pub mod nt_awaken_loop;
pub mod nt_cosmo_frames;
pub mod nt_conversation_budget;
pub mod nt_eval_loop;
pub mod nt_graph_index;
pub mod nt_hf_bridge;
pub mod nt_huangji_atlas;
pub mod nt_jev_agentjev;

/// 本机 llama.cpp 模型池的能力登记（`neotrix capabilities` 可见）。
pub mod nt_envelope_gate; // 意图-授权信封裁决接入点 — 档位 + 交付判据
pub mod nt_local_model;
pub mod nt_jev_calibration;
pub mod nt_orchestrator;
pub mod nt_predict_loop;
pub mod nt_premise_selector;
pub mod nt_self_iterate;
pub mod nt_train_export;
pub mod nt_observability;
pub mod nt_traffic_inspect;
pub mod nt_reading_overlay;
pub mod nt_checkpoint;
pub mod nt_campaign;
pub mod nt_health_probes;
pub mod nt_session_receipt;
pub mod nt_session_map;
pub mod nt_figure_verify;
pub mod nt_cad_handoff;
pub mod nt_plugin_contract;
pub mod nt_hook_rules;
pub mod nt_bof_surface;
pub mod nt_workspace;
pub mod nt_enforce_mode;
pub mod nt_playbook;
pub mod nt_payload_taxonomy;
pub mod nt_discovery_index;
pub mod nt_skill_scaffold;
pub mod nt_session_report;
pub mod nt_cost_estimate;
pub mod nt_incremental_index;
pub mod nt_radial_layout;
pub mod nt_blast_radius;
pub mod nt_jsonrpc;
pub mod nt_resume_journal;
pub mod nt_skill_loader;
pub mod nt_flow_filter;
pub mod nt_data_cell;
pub mod nt_ingestion_plugin;
pub mod nt_reading_session;
pub mod nt_identity_set;
pub mod nt_suite_select;
pub mod nt_policy_sequence;
pub mod nt_coverage_matrix;
pub mod nt_op_state;
pub mod nt_dashboard_cards;
pub mod nt_seed_ledger;
pub mod nt_tool_runner;
pub mod nt_task_queue;
pub mod nt_threshold_calibrate;
pub mod nt_runbook;
pub mod nt_geom3;
pub mod nt_shared_context;

//! L1 Action Layer - IO Modules

// ============================================================================
// Provider — 模型提供商与适配层
// ============================================================================
pub mod nt_io_provider;
pub mod universal_model;

// ============================================================================
// ============================================================================
// Agent — Agent 循环与编排
// ============================================================================
pub mod nt_io_agent_loop;
pub mod nt_io_neocodex;
pub mod nt_io_standalone;

// ============================================================================
// Media — 多模态与 LLM 处理
// ============================================================================
pub mod nt_io_media;
/// Unified LLM Module — simplified trait + registry
pub mod nt_io_llm;
pub mod nt_io_multimodal_transform;
pub mod nt_io_digital_human;

// ============================================================================
// System — Web/插件/平台网关
// ============================================================================
pub mod nt_io_web;
pub mod nt_io_plugin;
pub mod nt_io_http_factory;
pub mod universal_browser;
/// 统一认证纳管（auth.toml + 系统钥匙串，密码永不落盘）
pub mod nt_io_auth_store;
/// 自研最小无头浏览器内核（Mock/Http/ChromeHeadless 三后端，真抓取）
pub mod nt_io_browser_engine;
pub mod nt_web_tools;
pub mod nt_io_proxy_server;
#[cfg(feature = "desktop")]
pub mod nt_io_desktop;

// ============================================================================
// Infrastructure — 会话/日志/缓存/推理
// ============================================================================
pub mod nt_io_session_recovery;
/// 每 turn 临时工作区（layerfs 熔炼：fork → mutations → commit/discard）
pub mod nt_ephemeral_workspace;
pub mod nt_io_logging;
pub mod nt_io_inference;

// ============================================================================
// Messaging — 消息通道与通知
// ============================================================================
pub mod nt_io_messaging;
/// 跨会话通信与桥接（dscode 熔炼：卡片 + 持久邮箱 + 去重/预算）
pub mod nt_session_bridge;
pub mod nt_io_mention;
pub mod nt_io_avatar_channel;
pub mod nt_io_user_avatar;
pub mod nt_io_output_style;

// ============================================================================
// Extensions — Hook/沙箱/厂商技能/向导
// ============================================================================
// L3 厂商技能 (read-only capability branches)
pub mod l3_vendor_skills;
pub mod nt_io_hotreload;
pub mod nt_io_agents_md;
pub mod nt_l1_error;

// ============================================================================
// Re-exports
// ============================================================================
pub use nt_io_messaging::{
    MessagingRegistry, MessagingRouter, MessagingBridge,
    MessageTemplate, TemplateVariable, TemplateCategory,
    Channel, MessageDirection, Conversation, ConversationStatus,
    WhatsAppProvider, EmailProvider, ExtendedMessage, Attachment,
    trade_templates,
};

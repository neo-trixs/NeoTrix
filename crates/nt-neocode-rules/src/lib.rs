#![forbid(unsafe_code)]

//! # nt-neocode-rules — neoCLI 终端交互纯规则（独立 crate）
//!
//! ## 为什么独立成 crate（2026-10-13，仿 nt-term-viz 先例）
//!
//! 这些模块只用 std＋serde_json＋uuid＋nt-term-viz，
//! 与 `neotrix-core` 的其余部分零依赖。
//! 寄生在 lib 里时，每次他窗弄红 neobot，全族 100+ 测试陪葬。
//! 独立后 `cargo test -p nt-neocode-rules` 永久可跑（无 neobot 依赖）。
//!
//! ## 吸收来源（dsh-TUI，化为已有）
//!
//! 上游：<https://github.com/ccch1mneyyy/dsh-TUI>（MIT，2026-10-12 零克隆取源）。
//! 本 crate **零逐字复制**，机制均按本仓风格重写并用合成夹具重新取证。
//!
//! 判定 = **强化（Reinforce）**，非新增（NTS-B10「化为已有」）：
//! 上游三条机制的落点在本仓全部已有对应节点——
//!
//! | 上游机制 | 本仓既有节点 | 判定 |
//! |---|---|---|
//! | 碎片输入重组 + 证据门控认领 | [`nt_neocode_input`] | 新增落点（人机输入卫生） |
//! | 跨 agent 会话导入 / 确定性幂等 | [`nt_neocode_migrate`] | 新增落点 |
//! | 外部会话存储的**纯解析**（JSONL → [`Turn`]） | [`nt_neocode_source`] | 新增落点（本仓此前无外部 agent 会话读取器，已开码核实） |
//! | 回放合并 + 长行折叠 | [`nt_neocode_replay`] | 新增落点（`nt_tui_app` 的 chunk 事件流缺合并层） |
//! | 消息投递门控 + rewind 边界 | [`nt_neocode_gate`] | 新增落点（`dispatch_slash` 无运行中门控） |
//! | ctx 条 + TPS 表 | [`nt_neocode_status`] 复用 `nt-term-viz` 原语 | 强化（原语已在 11 处消费） |
//!
//! ## 为什么不是「新建平行 TUI」
//!
//! 本仓已有两个 ratatui 应用（`nt_dialogue_tui` v1 / `nt_tui_app` v2）与
//! 共享配色 `nt_tui_theme`。上游是一个**完整的 React/Ink TUI 主机**，
//! 照搬即制造第三个渲染器 = 上游架构文档自己禁止的事
//! （「Do not duplicate DSH Agent, session, or tool services in a component」）。
//! ⇒ 只取它的**输入卫生 / 导入幂等 / 计量语义**三层，渲染仍归既有 ratatui 路径。
//!
//! ## 消费者（R-P79：同 session 必须接到生产可用）
//!
//! `neotrix-core/src/bin/nt_neocode.rs` —— 新增 `neocode` 二进制，
//! 其中 `migrate` 子命令读档+解析+校验+规划 / `run` 状态行 / 输入重组常驻入口。
//! 见该文件头「消费点」表。
//!
//! ⚠️ **`nt_neocode_session_core` 当前零生产消费者**（2026-10-26 核实：
//! `rg nt_neocode_session_core|admit_prompt|SessionEvent` 在
//! `neotrix-core/src/bin/nt_neocode.rs` 与 `crates/neotrix-neobot/src/` 命中 0）。
//! 它只被本 crate 的单测消费（14 条）——「导出 ≠ 调用」。
//! 执行面接线见 `docs/architecture/absorption/ABSORPTION-OPENCODE-SESSION-CORE-2026-10-25.md` §5。
//!
//! ## Safety
//!
//! 三个子模块均为纯规则 / 纯格式化：无 `unsafe`、无 I/O、无 `unwrap/expect/panic`（生产段）。
//!
//! ## 单主表（D1：聚焦冗余的杀虫剂）
//!
//! 同一能力只许一个主人。新立项先 `grep` 本表：主人已存在即强化，禁立平行模块。
//!
//! | 能力 | 唯一主 | 禁区 |
//! |---|---|---|
//! | 权限纯判定 | [`nt_neocode_permission`] | neobot `nt_policy`/shield-approval 是执行＋TTL 侧（D10 裁决中） |
//! | skill 解析 | neobot `nt_skills` | 消解归 `nt_neocode_skill`（待建，CC-H6），禁第二解析器 |
//! | hook 匹配 | [`nt_neocode_hooks`] | 执行（派生/HTTP/MCP）禁入本 crate（`nt_neocode_hook_run` 只存纯数据，CC-H3） |
//! | 会话真源 | neobot store | TUI 只持投影；`last-used/pins` 归 `nt_neocode_sessions`（待建，L1） |
//! | 计量 | [`nt_neocode_status`]＋L0 `CostTracker` | neobot ledger/quota 在途只读（W7） |
//! | 主题语义 | L1 `nt_tui_theme` | `nt_neocode_theme`（待建，F1）只做 precedence＋校验纯表，禁改行为 |
//! | 图片读 | neobot `nt_vision` | 显示归 `nt_neocode_img_stage`（待建，I2）；prompt 永无 base64 |
//!
//! 立项检查清单：①单主表 `grep` 有无主人 → ②主人可强化否 → ③须新模块则写簇归属行（D2 五簇）→
//! ④配 `--selftest` 双态夹具＋变异证据（G1）。

// ============================================================================
// 五簇（D2：逻辑分组，零搬目录）—— 新增模块必须写簇归属行（见 D1 立项清单③）。
// 搬目录是结构性改动，另行窗口，本轮只重排声明。
// ============================================================================

// ── 输入簇：字节→意图（含布局几何，宿主装配消费） ──────────────────────────
pub mod nt_neocode_input;
pub mod nt_neocode_held;
pub mod nt_neocode_gate;
pub mod nt_neocode_esc;
pub mod nt_neocode_undo;
pub mod nt_neocode_focus;
pub mod nt_neocode_keymap;
pub mod nt_neocode_complete;
pub mod nt_neocode_picker;
pub mod nt_neocode_launchpad;
pub mod nt_neocode_sidepanel;

// ── 政策簇：给定画像＋风险→裁决 ────────────────────────────────────────────
pub mod nt_neocode_permission;
pub mod nt_neocode_hooks;
pub mod nt_neocode_hook_run;
pub mod nt_neocode_skill;
pub mod nt_neocode_agent;
pub mod nt_neocode_doom;
pub mod nt_neocode_config;
pub mod nt_neocode_retention;
pub mod nt_neocode_instructions;
pub mod nt_neocode_theme;

// ── 会话簇：确定性 id＋边界 ────────────────────────────────────────────────
pub mod nt_neocode_source;
/// Codex **rollout**（`response_item` 形状）的纯解析 —— 与 Claude 形状分树，
/// 且**格式漂移不静默**（未知形状留账给呈现层）。吸收源：Ryheff24/agentlog
/// （Apache-2.0，URL-only 实读，机制搬运零代码复制）。
pub mod nt_neocode_rollout;
pub mod nt_neocode_migrate;
pub mod nt_neocode_import_map;
pub mod nt_neocode_compact;
pub mod nt_neocode_trajectory;
pub mod nt_neocode_trace_query;
pub mod nt_neocode_replay;
pub mod nt_neocode_truncate;
pub mod nt_neocode_sessions;
/// 会话核心事件纯规则（opencode Session Core 吸收）：耐久事件最小化 +
/// prompt 准入/执行分离 + 每步一次模型调用。
pub mod nt_neocode_session_core;

// ── 计量簇：只读投影 ──────────────────────────────────────────────────────
pub mod nt_neocode_status;
pub mod nt_neocode_notify;
pub mod nt_neocode_toolcard;
pub mod nt_neocode_markdown;

// ── 图像簇：token＋预算（读归 nt_vision，显示归 TUI） ───────────────────────
pub mod nt_neocode_img_probe;
pub mod nt_neocode_wizard;
pub mod nt_neocode_cursor;
pub mod nt_neocode_vim;
pub mod nt_neocode_kitty;
pub mod nt_neocode_img_stage;
pub mod nt_neocode_gallery;
pub mod nt_neocode_breaker;

// 常用符号再导出，供 bin 与后续消费者少写一层路径（簇序同上）。

// ── 输入簇 ────────────────────────────────────────────────────────────────
pub use nt_neocode_input::{FeedOutcome, InputReassembler, ReplyKind, MAX_HELD_BYTES, RECOVERY_WINDOW};
pub use nt_neocode_held::HeldQueue;
pub use nt_neocode_gate::{
    describe, is_command, is_skill_gesture, preview_rewind, rewind_boundary, Delivery, Key,
    RewindPreview, SteerKind, UI_COMMANDS,
};
pub use nt_neocode_esc::{
    esc, esc_step, record_esc, EscAction, EscContext, DOUBLE_ESC_MS,
};
pub use nt_neocode_undo::{UndoStack, UNDO_CAP};
pub use nt_neocode_focus::FocusRing;
pub use nt_neocode_keymap::{is_fixed, is_valid_combo, keymap_help_line, normalize, Action, Keymap, RemapError, LEADER_TIMEOUT_MS};
pub use nt_neocode_complete::{classify_query, fuzzy_score, rank, QueryKind};
pub use nt_neocode_picker::{ModelPicker, NtModelEntry};
pub use nt_neocode_launchpad::{layout_row, ParamRow, RowOut, SegOut};
pub use nt_neocode_sidepanel::{split, SidePanelGeom, CHAT_MIN_COLS, PANEL_MIN_COLS, SPLIT_MIN_COLS};

// ── 政策簇 ────────────────────────────────────────────────────────────────
pub use nt_neocode_permission::{
    can_act, decide_ask_answer, evaluate, evaluate_slices, gate_exec, gate_exec_auto, gate_run, gate_write, needs_approval, path_in_allowed_roots,
    path_in_workspace, preset_for, resolve_auto, rule_denies_call, rule_denies_tool, Approval, ApprovalPolicy, AskScope, AutoOutcome, Decision, ExecRefusal,
    Filesystem, Policy, Preset, Risk, Sandbox, ToolCall,
};
pub use nt_neocode_hooks::{
    dedup_handlers, dir_glob_matches, glob_match, match_mcp_tool, mcp_plugin_tool_pattern,
    mcp_tool_pattern, Cadence, HookDecision, HookEvent, IfRule, Matcher,
};
pub use nt_neocode_hook_run::{
    base_timeout_ms, effective_timeout_ms, event_has_tool_context, event_timeout_cap_ms,
    interpolate_tool_input, is_wired, may_run_untrusted, once_honored_in,
    session_start_launch_skips_mcp, wired_events, AsyncMode, FireVerdict, HandlerKind, HookFireRow,
    HookSource, OnFailure,
};
pub use nt_neocode_skill::{
    bundled_shadowed, normalize_skill_name, resolve_primary, SkillCandidate, SkillScope,
};
pub use nt_neocode_agent::{builtin_profiles, profile_named, visible_tools, AgentMode, AgentProfile};
pub use nt_neocode_doom::{DoomWatch, DOOM_STRIKES};
pub use nt_neocode_breaker::{split_demands_for_round, NtBreaker, DEMANDS_PER_ROUND_CAP, TRIP_LIMIT};
pub use nt_neocode_config::{
    apply_keymap, apply_preset, config_schema, evaluate_file, hook_config_notes, hook_handlers_for,
    hook_handlers_in, interpolate_env_vars, load as load_config, managed_hooks_only_effective,
    parse as parse_config, parse_requirements_flag, save as save_config, ConfigError, HookDelivery,
    HookHandlerSpec, NeocodeConfigFile,
};
pub use nt_neocode_retention::{
    accept_record, filter_lines, retain_tail, should_skip_line, MAX_RECORD_BYTES, RETAINED_RUNS,
};
pub use nt_neocode_instructions::{
    assemble, assemble_capped, truncate_to_cap, Assembled, PER_FILE_CAP_BYTES, TOTAL_CAP_BYTES,
};
pub use nt_neocode_theme::{
    bucketize, parse_osc11_body, resolve, rgb_is_dark, valid_theme_name, Semantic, ThemeBase,
    ThemeSource,
};

// ── 会话簇 ────────────────────────────────────────────────────────────────
pub use nt_neocode_source::{parse_line, turns_from_jsonl, LineOutcome, SourceError, Transcript};
pub use nt_neocode_rollout::{
    guard_non_empty, pairing_health, parse_rollout_line, turns_from_rollout, Pairing,
    RolloutError, RolloutOutcome, RolloutReport,
};
pub use nt_neocode_migrate::{
    agents_with_conversations, decide, plan_batch, target_conversation_id, validate_turns,
    AgentKind, ForeignRef, ImportDecision, ImportPlan, Turn,
};
pub use nt_neocode_import_map::{ImportMap, RecordOutcome};
pub use nt_neocode_compact::{
    count_rounds, fold_transcript, plan_compact, preview, should_compact, CompactDecision,
    CompactInput, DEFAULT_AUTO_THRESHOLD, DEFAULT_KEEP_RECENT,
};
pub use nt_neocode_trajectory::{
    block_row_count, failed_indices, next_failed, prev_failed, project, turn_bounds,
    ProjectionMode, TimelineBlock, TraceKind, TraceRow,
};
pub use nt_neocode_trace_query::{
    hotspots, sort_hotspots, Hotspot, HotspotSort, Predicate, Query, QueryError,
};
pub use nt_neocode_replay::{
    coalesce_chunks, fold_long_line, total_delta_len, ChunkEvent, FOLD_LIMIT,
};
pub use nt_neocode_truncate::{
    render_segment, truncate_middle, truncate_tail, truncate_tail_cols, SegmentPolicy,
};
pub use nt_neocode_sessions::{enterable, filter_sessions, sort_newest_first, LiveState, SessionRow, UNKNOWN_DIR};
pub use nt_neocode_session_core::{
    admit_prompt, deliver_inbox, deliver_inbox_for, fold as fold_session_events, fold_session,
    group_by_session, next_step, next_step_for, redundant_reason, try_admit_prompt, SessionEvent,
    SessionView,
    // 预算压力收束（2026-10-26 接进 neobot 执行面前先补再导出：此前只被
    // `pub use` 到模块路径，crate 根不可达 ⇒ 生产面零消费者）。
    forced_final_notice, ForcedFinalReason,
};

// ── 计量簇 ────────────────────────────────────────────────────────────────
pub use nt_neocode_status::{
    compact, context_bar, tps_gauge, tps_line, tps_sparkline, ContextLevel, ContextReadout,
    TpsLevel, TpsRange,
};
/// C1 通知路由（CLI/OSC/hooks 三来路的形状 + 路由档位）。
pub use nt_neocode_notify::{
    emit_log_line, osc_sequence, render_line, valid_notice, Notice, NotifyRoute, OscNotifyKind,
    OSC_NOTIFY_BUDGET_BYTES,
};
pub use nt_neocode_toolcard::{ToolCard, ToolKind};
pub use nt_neocode_markdown::{
    classify_fence, is_fence, split_inline, FenceLang, InlinePart, MdSeg, MdStream,
};

// ── 图像簇 ────────────────────────────────────────────────────────────────
pub use nt_neocode_img_probe::{
    caps_from_env, cell_geometry_or_default, image_meta, img_preview, png_dims, select_backend,
    text_fallback_card, EnvEvidence, GraphicsBackend, ImageMeta, ImgPreview, TermCaps,
};
pub use nt_neocode_img_stage::{
    fit_into, is_stale, looks_like_image_token, ZoomLevel, ENCODED_MAX_BYTES, FRAME_MAX_BYTES,
    INPUT_MAX_MEGAPIXELS, PLUGIN_MAX_BYTES, PLUGIN_MAX_EDGE, PREVIEW_MAX_EDGE, PREVIEW_MAX_PIXELS,
    SIXEL_MAX_BYTES, STALE_AFTER_IMAGES, THUMB_DECODE_EDGE,
};
pub use nt_neocode_gallery::{
    collect_line_items, is_image_path_token, merge_items, push_session, ref_at, ref_text,
    refs_in_text, scan_no_wrap, Gallery, GalleryItem, GallerySource, ImageRef, SESSION_CAP,
};

/// 吸收版本标记。落账见
/// `docs/architecture/ABSORPTION-DSH-TUI-2026-10-12.md`。
pub const ABSORPTION_SOURCE_URL: &str = "https://github.com/ccch1mneyyy/dsh-TUI";
pub const ABSORPTION_SOURCE_LICENSE: &str = "MIT";
pub const ABSORBED_AT: &str = "2026-10-12";

#[cfg(test)]
mod tests {
    use super::*;

    /// 门自证：三个子模块的核心不变量各自跑通一条最小夹具。
    /// 若某条机制被回退，这里必须见红。
    #[test]
    fn absorbed_mechanisms_stay_live() {
        // ① 证据门：无查询 ⇒ 不得认领完整 DA1
        let mut r = InputReassembler::new();
        r.arm(true);
        assert!(
            !matches!(r.feed(b"\x1b[?61;4c", 0), FeedOutcome::Claimed { .. }),
            "evidence gate must refuse a claim with no outstanding query"
        );

        // ② 确定性幂等：同 (agent, source_id) ⇒ 同 id
        let id = target_conversation_id(AgentKind::Codex, "t-1");
        assert_eq!(id, target_conversation_id(AgentKind::Codex, "t-1"));

        // ③ 机器文本不开启新轮
        let turns = vec![
            Turn::Machine("banner".into()),
            Turn::User("hi".into()),
            Turn::Assistant("yo".into()),
        ];
        assert_eq!(nt_neocode_migrate::turn_count(&turns), 2);
    }

    /// 落账四元组自证（记录真伪是 NTS-B10.4 的唯一硬停）。
    #[test]
    fn absorption_provenance_is_recorded_honestly() {
        assert_eq!(ABSORPTION_SOURCE_LICENSE, "MIT");
        assert_eq!(ABSORBED_AT, "2026-10-12");
        assert!(ABSORPTION_SOURCE_URL.ends_with("dsh-TUI"));
    }

    /// 常量契约：界值即上游文档值。
    #[test]
    fn bounds_are_the_upstream_documented_values() {
        assert_eq!(RECOVERY_WINDOW.as_millis(), 1_000);
        assert_eq!(MAX_HELD_BYTES, 64);
    }
}

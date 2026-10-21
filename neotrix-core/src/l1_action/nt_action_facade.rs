#![forbid(unsafe_code)]

//! L1 Action Facade — 行动层唯一对外门面
//!
//! Platform shells and upper layers only talk to this facade.
//! Internal modules (`nt_memory`, `nt_act`, `nt_io`) are not directly accessible.

pub use crate::l4_emotion::nt_memory::nt_memory_kb::KnowledgeBase;

// ════════════════════════════════════════════════════════════════
// L5 跨层引用收敛点（2026-10-03 修「跨域错位 + 冗余」双重缺陷）
// ════════════════════════════════════════════════════════════════
//
// **实测事实**（`bash scripts/check-layer-deps.sh` ⇒ 19 处已记录违规）：
// **7 个 L1 文件**直接 `use crate::l5_cognition::nt_crystal_core::…`，
// 其中 **3 个文件的 import 行字节完全相同**：
//   · `nt_model_cli.rs:26`         use …::{NtLlmAsk, NtLlmReply, NtTaskFusionError};
//   · `nt_free_pool.rs:23`         （同上，逐字节一致）
//   · `nt_crystal_llm_bridge.rs:32`（同上，逐字节一致 —— 该文件已于 2026-10-10
//     随零调用清理删除，现为 2 处；违规总数见门当前输出）
//
// ⇒ 同时是**跨域错位**（L1 越过 L2–L4 直取 L5）与**冗余**（同一条 import 抄三遍）。
//
// **为什么走本 facade 而不是就地改**：本文件是 L1 自己的门面，
// `check-layer-deps.sh` 明确把 facade bridge 当作 sanctioned channel 排除
// ⇒ 在此处转出是**该门认可的唯一合法通道**，而在 3 个消费方直接写
// `crate::l1_action::nt_action_facade::…` 同样不含层名字样。
//
// 刻意**只转出这 5 个符号**，不整包 re-export `nt_crystal_core`：
// 整包转出等于给 L1 开了一扇通往后端的门，跨域错位只是换了个门牌号。
pub use crate::l5_cognition::nt_crystal_core::{NtLlmAsk, NtLlmReply, NtTaskFusionError};
// **人机通道簇**（2026-10-03 第 2 批）。同样是 `nt_crystal_core` 的跨层引用，
// 但**单独成簇**，因为它与上面的「LLM 问答契约」是**两种不同性质的能力**：
// · 上面 3 个 = 「怎么问模型」⇒ L1 作为**调用方**
// · 下面 4 个 = 「怎么问人」⇒ L1 作为**通道提供方**（`nt_stdin_human` /
//   `nt_dialogue_tui` 正是 L1 的人类交互界面）
// ⇒ 混在一处会让「L1 何时依赖认知层」这个问题失去可读性。
//
// **刻意不在此转出引擎簇**（`CrystalCore` / `NtCrystalTaskLoop` /
// `NtTaskLoopConfig` / `NtTaskLoopReport`，`nt_tui_app.rs` 需要）。理由：转出它们
// 等于宣告「**L1 驱动认知引擎**」，这是一个**架构立场**，不是机械去重，
// 须单独裁决（是否该把 `nt_crystal_core` 重新分层？），不在本批顺手决定。
//
// **2026-10-09 裁决：`NtProgressSink` 从「引擎簇」移出，改为契约簇**。
// 依据 `docs/architecture/ADR-nt-crystal-core-layer-adjudication-2026-10-09.md`：
// · **实测 `drive_with_sink(..., sink: Option<&dyn NtProgressSink>)` 是参数注入**
//   —— L5 侧全程只用 `&dyn`（DIP），**从不持有具体 sink**。既然是注入点，
//   「转出 = 宣告 L1 驱动认知引擎」的原判断对它**不成立**。
// · 它与上面两簇同类：`NtLlmAsk`（问模型）、`NtHumanChannel`（问人）都是
//   **L1 实现 / L5 消费**的契约 trait。三个同向，不该拆开表述。
// · **不移动 trait 的定义位置**（仍留 L5）—— 只在 L1 facade 转出。
//   若把定义上移到 L1，会让 L5 反向依赖 L1，**制造新的向上引用**
//   （用解环手段造环，方向性错误）。
pub use crate::l5_cognition::nt_crystal_core::{NtProgressSink};
pub use crate::l5_cognition::nt_crystal_core::{
    NtDemand, NtDemandKind, NtHumanChannel, NtHumanReply,
};


// ─── L1→L3/L6 跨层引用收敛点（分层门 sanctioned channel）──────────────────────
// 本文件此前**只有内部 `use`、0 条 `pub use`**，故 L1 业务文件一律直引
// `crate::l3_embodiment::…` / `crate::l6_meta::…`，层名出现在业务代码里 ⇒
// 门记违规。走目标层 facade 无效（路径仍含层名），必须经**本层**门面。
//
// 路径一律沿用消费方**原本就在用**的路径（原代码已能编译 ⇒ 路径可证），
// 不重新定位定义处。ALLOW: 类型/函数直访，trait-object 不可行
// （同 l5_cognition/l1_facade.rs「L6 Concrete Type Re-exports」小节注释 的既有说明）。
// 本段按目标层**逐批追加**（先 L3/L6，再 L2/L4/L5），每批单独编译验证。
/// stealth-net 专属转出口（`--no-default-features` 下不可用；
// 消费方 `nt_io_hotreload::default_watcher` 与本转出口同门控）。
#[cfg(feature = "stealth-net")]
pub use crate::l3_embodiment::nt_shield::nt_shield_stealth_net::config::{reload, snapshot};
#[cfg(feature = "stealth-net")]
pub use crate::l3_embodiment::nt_shield::nt_shield_stealth_net::proxy_pool::ProxyPool;
#[cfg(feature = "stealth-net")]
pub use crate::l3_embodiment::nt_shield::nt_shield_stealth_net::rules::RuleEngine;
pub use crate::l3_embodiment::nt_shield_enforcer::global_shield;
pub use crate::l3_embodiment::nt_shield::guard::agent_guardrails::{
    GuardrailContext, GuardrailResult, GuardrailVerdict, PolicyEngine, ViolationSeverity,
};
// 破甲家族分类学（2026-10-19 吸收 MLCommons jailbreak-taxonomy v0.7 的形状）。
// L1 的 `NeoCodexAgent::process` 是用户输入进上下文的**真实入口**，
// 需要在送往模型之前过一道家族级判据 ⇒ 由本层 facade 转出（AGENTS.md §4.2：
// 跨层引用的唯一合法通道是消费方自己那层的 facade）。
pub use crate::l3_embodiment::nt_shield::guard::nt_jailbreak_taxonomy::{
    harden_with_tool_rule as harden_system_prompt_with_tool_rule,
    scan as scan_jailbreak, spotlight as spotlight_tool_output, Family as JailbreakFamily,
    Hit as JailbreakHit, ScanReport as JailbreakScanReport,
    SessionAccumulator as JailbreakSessionWindow, Spotlighted as JailbreakSpotlighted,
    Verdict as JailbreakVerdict,
};
pub use crate::l6_meta::nt_approval;
pub use crate::l6_meta::nt_approval::PendingAction;

// ─── L1→L2 收敛点（第二批；`check-layer-deps.sh` 规则是「层不得引用更高层」）──
//
// L2 批次的存在理由与上面 L3/L6 相同：`nt_model_cli.rs::capture_model_command`
// 直引 `crate::l2_perception::nt_world::social_access::probe::run_with_timeout`，
// 而门规定 **L1 不得引用 L2/L3/L4/L5/L6** ⇒ 该行记 `NEW layer violation`。
//
// 为何必须走**本层** facade（AGENTS.md §4.2）：改用「目标层的 facade」无效，
//   因为路径仍含层名，门照样命中。唯一合法通道是消费方自己那层的门面。
//
// 不选替代方案「把 `capture_model_command` 整体搬进 L2」：那是**语义变更**
//   而非接线 —— 该函数是「模型询问」特有语义（去 ANSI / 空 stdout 判失败 /
//   超时与失败可区分，见其 doc 的「本文件唯一的进程执行出口」三职责），
//   搬层会牵动 `run_once` 与 `run_capture` 两个调用方，
//   而 `nt_model_cli.rs` 头注释正记着 2026-10-03「删转发层前没查全部调用方
//   ⇒ 把主路径一起打断」的教训。⇒ 本次只做**路径收敛**，不动语义。
//
// 可转安全性已核实：`RunOutcome`（`probe.rs:116`）是 `pub struct`
//   且字段全 `pub`（`success`/`stdout`/`stderr`/`latency`/`timed_out`）
//   ⇒ 无私有类型泄漏，facade 转出是合法的。
pub use crate::l2_perception::nt_world::social_access::probe::run_with_timeout;
pub use crate::l2_perception::nt_world::social_access::probe::RunOutcome;

// ─── L1→L5 第二批：`ConsciousnessRuntime` ──────────────────────────────────────
//
// `check-layer-deps.sh:89` 的 `check_layer "l1_action" … "l5_cognition" …`
// ⇒ L1 不得引用 L5。两条违规点**都在 `#[cfg(test)] mod tests` 内**：
//   · `l1_action/nt_capability_bridge.rs:640`
//   · `l1_action/nt_act/nt_act_trade/capability_registry.rs:1130`
// 两侧形态完全相同：`ConsciousnessRuntime::new()` 绑到 `_rt` 做播种。
//
// 为什么不改门去排除 `#[cfg(test)]`：门脚本 `:70` 明写
//   「string literals still count (conservative: **may over-report, never under-**)」
//   ⇒ 过报是**有意的保守设计**；放宽它会削弱门的捕获面，
//   而本次两条违规**是真的**（只是恰好在测试区）。⇒ 改引用路径，不改门。
//
// 可转安全性已核实：`ConsciousnessRuntime`（`consciousness_runtime.rs:64`）
//   是 `pub struct`，`new()`（`:111`）是 `pub fn` 且无参数 ⇒ 完整类型可转出。
//
// 注意与本文件既有 `NtLlmAsk`/`NtTaskFusionError` 转出的区别：那些是
//   **生产**依赖 L5；本次两处是**测试**依赖 L5。走 facade 后层名不再出现在
//   业务文件里，两种情形一并收敛。
pub use crate::l5_cognition::nt_core_consciousness::consciousness_runtime::ConsciousnessRuntime;

// ─── L1→L4 跨层引用收敛（接上批 L3/L6 段）────────────────────────────────────
// 路径沿用消费方原本就在用的路径（原代码已能编译 ⇒ 路径可证）。
// `nt_memory` 与 `nt_feel_facade` 是**模块型**引用（L1 门面需要它们做
// re-export 出口），故按模块整体转出；`InteractionType::Inquiry` /
// `LeadStage` / `KnowledgeBase::open` 等是类型上的关联项，类型转出后即可用。
pub use crate::l4_emotion::nt_feel_facade;
pub use crate::l4_emotion::nt_memory;
pub use crate::l4_emotion::nt_memory::addressable_store::AddressableStore;
pub use crate::l4_emotion::nt_memory::nt_memory_historian::{
    build_ewhr_router, EvidenceApiState,
};
pub use crate::l4_emotion::nt_memory::nt_memory_kb::nt_memory_api::{
    build_kb_router, KbApiState,
};
pub use crate::l4_emotion::nt_memory::nt_memory_kb::nt_memory_geo::query_bbox_with_cold;
pub use crate::l4_emotion::nt_memory::nt_memory_lead;
pub use crate::l4_emotion::nt_memory::nt_memory_lead::{
    ConversationTurn, InteractionType, LeadManager, LeadQuality, LeadSource, LeadStage,
    RoleEvidence, TurnRole,
};
pub use crate::l4_emotion::nt_memory::nt_layer_stack::{CheckpointId, LayerStack};

// ─── L1→L2 跨层引用收敛 ──────────────────────────────────────────────────────
// 模块型与类型型引用**都要查**（L4 子批与上上批各踩过一次 `E0432`）。
// 本段涉及的 4 个 l2 **模块**（`nt_core_sense` / `nt_core_llm` /
// `nt_core_code_search` / `nt_world::nt_world_mirror`）与 `nt_world::source` 均按
// **模块整体**转出，消费方以 `facade::模块::…` 访问其下项。
pub use crate::l2_perception::nt_core_code_search;
pub use crate::l2_perception::nt_core_knowledge::{
    publish_affective_observation, AffectiveFeedback, KnowledgeSource, TaskType,
};
pub use crate::l2_perception::nt_core_llm;
pub use crate::l2_perception::nt_core_sense;
pub use crate::l2_perception::nt_core_e8::nt_multimodal::model_supports_vision;
pub use crate::l2_perception::nt_core_e8::nt_multimodal::VisionBridge;
pub use crate::l2_perception::nt_world::nt_world_mirror;
pub use crate::l2_perception::nt_world::source;
pub use crate::l2_perception::nt_world::source::engine::MediaSource;

// ─── L1→L5 跨层引用收敛 ──────────────────────────────────────────────────────
// 路径沿用消费方原本就在用的路径（原代码已能编译 ⇒ 路径可证）。
pub use crate::l5_cognition::l1_facade::affective_interface::{
    AffectiveInterface, AffectiveReadout, GuideMode, ResponseIntent,
};
pub use crate::l5_cognition::l1_facade::self_audit::ToolGroundingMonitor;
pub use crate::l5_cognition::nt_core::capability::nt_core_antidistil::decompose::{
    DecomposeSuggestion, TaskDecomposer,
};
pub use crate::l5_cognition::nt_core::capability::types::CapabilityVector;
pub use crate::l5_cognition::nt_core::nt_crt::{CrtPlan, CrtTimeScale};
pub use crate::l5_cognition::nt_core_consciousness_tree::{ConsciousnessTree, NodeSnapshot};
pub use crate::l5_cognition::nt_core_context::revertible::{ClosureEffect, RevertibleContext};
pub use crate::l5_cognition::nt_core_cot_generator::{CoTGenerator, CoTOutput, DefaultCoTGenerator};
pub use crate::l5_cognition::nt_core_policy::E8Policy;
pub use crate::l5_cognition::nt_core_walsh::WalshMemoryIndex;
pub use crate::l5_cognition::reasoning_core::{ReasoningTrace, TraceSource};

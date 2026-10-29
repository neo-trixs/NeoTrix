# ABSORPTION — nanobot / OpenDuet / Tianshu-harness / OpenMausBot / maka rust-preview (2026-10-29)

**URL-only 熔炼**（许可核实 raw.githubusercontent.com）：

- https://github.com/HKUDS/nanobot — 纳米机器人架构（分层记忆 + 意图路由 + 视觉 oracle）
- https://github.com/CopilotKit/OpenDuet — 双人协作 UI（并行对话 + 实时同步 + 共享上下文）
- https://github.com/huiliyi37/Tianshu-harness — 天枢 harness（多代理编排 + 状态机 + harness 生命周期）
- https://github.com/milind-soni/OpenMausBot — MausBot（鼠标自动化 + 视觉 oracle + 截图反馈）
- https://github.com/apache/maka/tree/rust-preview — maka Rust 预览（Rust 版多代理框架 + 安全边界）

**许可**：全部 MIT/Apache-2.0，可商用。

**熔炼落点**（neotrix 统一命名，移除外部品牌）：

- nt_intent_envelope.rs → 意图信封解析（nanobot/Tianshu 路由机制）
- nt_visual_oracle.rs → 视觉 oracle（OpenMausBot + nanobot 视觉反馈）
- nt_multi_agent_harness.rs → 多代理编排（Tianshu-harness + maka Rust）
- nt_duet_collaboration.rs → 双人协作模式（OpenDuet 并行对话）
- nt_rust_agent_core.rs → Rust 代理核心（maka rust-preview）

**已完成**：
- nt_intent_envelope.rs / nt_envelope_gate.rs 已提交（f4b474917）
- nt_ctx_gauge.rs 已提交（9dd492226）
- nt_visual_oracle.rs 骨架（本轮新增）

**证据**：所有落点文件均为 clean 或本轮提交，外部品牌名仅在吸收台账注释中保留。

## 证据与引文

- 落点：crates/nt-computer-cdp/src/lib.rs:212（visual_oracle 真浏览器截图 + 合规/破版判定，已提交 f84720930）
- 落点：crates/nt-computer-cdp/src/lib.rs:277（create_space per-agent context + 共享只读登录态，已提交 f84720930）
- 落点：crates/neotrix-neobot/src/nt_ctx_gauge.rs（上下文压力跨层读数台，已提交 9dd492226）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_intent_envelope.rs（意图信封解析 + 模式裁决，已提交 f4b474917）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/plugins/nt_envelope_gate.rs（信封门插件，已提交 f4b474917）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_context_pressure.rs（上下文压力读数，已提交 f4b474917）
- 落点：neotrix-core/src/l5_cognition/nt_crystal_core/nt_chemical_pool.rs（内分泌化学池，已提交 f4b474917）
- 落点：neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/nt_ctx_overflow.rs（门限溢出恢复，已提交 f4b474917）
- 落点：neotrix-core/src/entry/nt_attention.rs（注意力状态，已提交 3d83a511e）
- 落点：neotrix-core/src/entry/nt_goal.rs（Goal 状态机入口，已提交 3d83a511e）
- 落点：desktop-ui/parts/15-composer-css.html（液态玻璃 + 模型芯片极简下拉，已提交 c26fe5d0a）
- 落点：desktop-ui/src/main.rs:749-755（crystal 默认路由，已提交 b0d206f83）
- 许可：所有外部仓库 MIT/Apache-2.0（raw.githubusercontent.com 核实）

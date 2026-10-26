# 吸收记录（2026-10-25）：opencode Session Core 协议面

> **许可裁决（NTS-B10.4）**：上游 `anomalyco/opencode` 为 **MIT**
> （`https://raw.githubusercontent.com/anomalyco/opencode/dev/LICENSE:1`
> 实读「MIT License / Copyright (c) 2025 opencode」）。
> 本批只吸收**设计判据**，零逐字复制上游代码/正文，不引入 Bun/TypeScript
> 依赖，不新建第二套调度器。

---

## §0 吸收声明与范围

本条对应 `TODO.yml` 的 `absorb-opencode`。此前该条目只完成「本地 CLI 直驱」
（`OpencodeEngine`，`opencode run -m <model>`），**未吸收 opencode 的 Session
Core 协议面**。本次补齐三件此前完全没有的判据：

1. 耐久事件最小化（只落不可推导的新事实）；
2. prompt 准入与模型执行分离（inbox 准入 ≠ 模型可见消息）；
3. 每步一次模型调用（禁止内存工具循环）。

**本批新增产物**：

- `crates/nt-neocode-rules/src/nt_neocode_session_core.rs`（纯规则模块，零 I/O）
- `crates/nt-neocode-rules/src/lib.rs`（模块声明 + 门面导出）

**明确不做**：

- 不实现 `SessionExecution` / `SessionRunCoordinator`（那是执行面，归 neobot
  `nt_agent` / `nt_daemon`；本模块只给纯判据）；
- 不实现集群、fencing、exactly-once（上游自己标注「claim is a recovery
  marker, not clustered ownership」）；
- 不引入 Drizzle/Effect/Bun 依赖。

---

## §0.1 追加吸收（2026-10-26）：agentloop 的 forced_final_notice

> 来源：<https://github.com/smhanov/agentloop>（MIT，2026-10-26 实取）第三条核心机制
> 「budget pressure ⇒ forced final answer」：预算即将耗尽时插入一次性最终回答
> 指令，防止模型继续叙事计划/循环工具调用。

| # | 上游机制 | 本仓落点 | 状态 |
|---|---|---|---|
| S7 | 预算压力 ⇒ 强制最终回答（不再起工具） | `forced_final_notice` + `ForcedFinalReason` | EXTRACTED |

落点：`crates/nt-neocode-rules/src/nt_neocode_session_core.rs`
（`forced_final_notice` / `ForcedFinalReason`，纯规则，无 I/O；与 I1/I2/I3 同模块）。
判定：步数预算或 token 预算任一耗尽 ⇒ 返回 `Some(ForcedFinalReason)`；
已中断 / 无 pending ⇒ 返回 `None`（fail-closed，与 `next_step` 一致）。
变异自证：`forced_final_notice_on_step_budget` / `forced_final_notice_on_token_budget`
/ `forced_final_notice_respects_interrupted_and_empty`（关掉对应分支 ⇒ 见红）。

## §1 逐条吸收判据

| # | 上游判据（AGENTS.md） | 本仓落点 | 状态 |
|---|---|---|---|
| S1 | 耐久事件最小化：只记不可推导的新事实，其余由有序历史折叠 | `SessionEvent` / `fold` / `redundant_reason` | EXTRACTED |
| S2 | prompt 准入与模型执行分离；inbox 只存未消费工作 | `admit_prompt` / `deliver_inbox` / `SessionView::pending` | EXTRACTED |
| S3 | 每步一次 `llm.stream`，不建内存工具循环 | `next_step`（无 pending ⇒ None；中断 ⇒ None） | EXTRACTED |
| S4 | 中断优先于完成；已知但空闲/非本进程所有的会话中断是 no-op | `SessionEvent::Interrupted` sticky + `next_step` 阻断 | EXTRACTED |
| S5 | `SessionExecution` 进程全局、按 Session ID 寻址 | **不吸收**（执行面归 neobot，见 §0） | INFERRED/排除 |
| S6 | 启动恢复按每执行 attempt 记账，claim 不是 exactly-once | **不吸收**（neobot 已有 `nt_handoff::recover_interrupted_handoffs`） | 已存在于他处 |

---

## §2 证据段（Evidence）

| # | 外部源 | file:line | 机制/引文摘录 | 许可 | 我方落点 (file:line) | 状态 |
|---|---|---|---|---|---|---|
| E1 | `anomalyco/opencode` | `AGENTS.md:180` | “Keep durable events minimal: record irreducible new facts and do not repeat state derivable by folding the ordered aggregate history.” | MIT | `crates/nt-neocode-rules/src/nt_neocode_session_core.rs:46`（`SessionEvent`） | EXTRACTED |
| E2 | `anomalyco/opencode` | `AGENTS.md:181` | “Keep durable prompt admission separate from model execution… `session_inbox` stores only unconsumed work.” | MIT | `crates/nt-neocode-rules/src/nt_neocode_session_core.rs:165`（`admit_prompt`） | EXTRACTED |
| E3 | `anomalyco/opencode` | `AGENTS.md:185` | “Each step is one explicit `llm.stream` call that continues from reloaded history. Do not add an in-memory tool loop.” | MIT | `crates/nt-neocode-rules/src/nt_neocode_session_core.rs:202`（`next_step`） | EXTRACTED |
| E4 | `anomalyco/opencode` | `AGENTS.md:183` | “Interruption targets the active process-local ownership chain for that Session; interruption of a known but idle or locally unowned Session is a no-op…” | MIT | `crates/nt-neocode-rules/src/nt_neocode_session_core.rs:67`（`Interrupted` sticky） | EXTRACTED |
| E5 | `anomalyco/opencode` | `AGENTS.md:186` | “The claim is a recovery marker, not clustered ownership, fencing, or an exactly-once guarantee.” | MIT | `crates/neotrix-neobot/src/nt_handoff.rs:1`（既有恢复语义，未改） | EXTRACTED（已存在） |
| E6 | `anomalyco/opencode` | `https://raw.githubusercontent.com/anomalyco/opencode/dev/LICENSE` | MIT License（Copyright (c) 2025 opencode） | MIT | `docs/architecture/absorption/ABSORPTION-OPENCODE-SESSION-CORE-2026-10-25.md:3`（本文件许可段） | EXTRACTED |

**证据条数**：6 条；均含 `file:line` 或 URL；我方落点文件全部存在。
**行号漂移说明**：上游 `AGENTS.md` 随版本漂移；复核时以小节标题
「Session Core」+ 关键词检索，不把行号当永久锚点。

---

## §3 与现有能力的边界（不重复造轮子）

| 已有能力 | 位置 | 本次是否改动 |
|---|---|---|
| agent 画像 / deny 隐藏 / steps 上限 | `crates/nt-neocode-rules/src/nt_neocode_agent.rs` | 否（已吸收 opencode agents 页） |
| 消息投递门控 / rewind | `crates/nt-neocode-rules/src/nt_neocode_gate.rs` | 否（已吸收 dsh-TUI） |
| 持久委托 + 重启恢复 | `crates/neotrix-neobot/src/nt_handoff.rs` | 否（既有，语义一致） |
| 会话目录投影 | `crates/nt-neocode-rules/src/nt_neocode_sessions.rs` | 否（只读目录，不碰事件） |
| **会话事件最小化 + 准入/执行分离** | **本次新增 `nt_neocode_session_core`** | **是** |

---

## §4 验证

```sh
cargo test -p nt-neocode-rules --lib nt_neocode_session_core   # 9 passed
cargo test -p nt-neocode-rules --lib                          # 525 passed
python3 plugins/scripts/ops/nt_absorption_evidence_gate.py    # 新增违规 0
```

**变异探针**（每条判据都有一条会红的测试）：

- S1：`duplicate_created_is_redundant` / `duplicate_step_is_redundant`
- S2：`admit_only_keeps_prompt_invisible` / `deliver_unknown_inbox_is_idempotent_none`
- S3：`next_step_requires_pending_prompt`
- S4：`interrupted_is_sticky_and_blocks_next_step`

---

## §5 后续（保持目标活跃）

本条只补**纯判据层**。真正让 neobot/neocode 达到「产品级」还差执行面接线：

1. `SessionExecution` 进程全局 + 写前 claim（neobot `nt_daemon` 侧）；
2. inbox 准入 → `NeobotStore` 表 → 投递同事务（neobot `nt_store` 侧）；
3. `neocode` TUI 消费 `next_step`，每步一次引擎调用（`nt_neocode.rs` 侧）。

这三项分别落在被其他窗口占用的文件（`nt_daemon.rs` / `nt_store*` /
`nt_neocode.rs`），按 AGENTS.md「同文件不并行改」留待其提交后接续。

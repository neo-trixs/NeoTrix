# Session Core 执行面接线（opencode 吸收 · 2026-10-27）

> 上游：[sst/opencode](https://github.com/sst/opencode) Session Core 的三条执行面语义
> （写前 claim / inbox 准入 / 每步一次引擎调用）。
> 本文件记的是**执行面**落点与**实测取证**；纯规则层见
> `crates/nt-neocode-rules/src/nt_neocode_session_core.rs` 与其 14 条单测。

## §0 许可与来源裁决（NTS-B10.4）

| 上游 | 许可 | 采用形态 |
|---|---|---|
| [sst/opencode](https://github.com/sst/opencode) | MIT | **只取语义判据**，未复制源码。三条语义各自在本仓有独立实现（纯规则 + 执行面桥）。 |

⛔ 未克隆、未引入依赖、未复制代码。本批只做「语义 → 本仓落点」的映射与接线。

## §1 三条语义的落点（逐条对账）

| opencode 语义 | 本仓规则层（纯函数） | 本仓执行面（真写库） | 状态 |
|---|---|---|---|
| **写前 claim**：写业务数据前先留认领痕迹，崩溃后可回答「开始了没」 | —（无对应纯规则，claim 是 I/O 语义） | `SessionCore::claim_before_write` → `audit(tool="session-claim")`；生产调用点 `nt_routine::run_routine_turn` | **已接线**（实测见 §3） |
| **inbox 准入**：prompt 先进 inbox（不可见），drain 后才成可见消息；同 `inbox_id` 不得重复准入 | `try_admit_prompt` / `redundant_reason` / `fold_session`（14 条单测） | `SessionCore::inbox_put` → 复用规则层判据后写 `audit(tool="session-inbox")`；生产调用点同上 | **已接线**（实测见 §3） |
| **每步一次引擎调用**：一次会话步 ⇔ 恰好一次模型调用 | `next_step_for`（纯规则算下一跳序号） | `SessionCore::next_engine_step` → 一次 `run_turn` + `audit(tool="session-step")` | **本批未接到例行路径**（理由见 §2.2） |

## §2 取舍（后人读，勿重犯）

### §2.1 为什么 claim / inbox 都走 `audit`，不另立表也不走 `outbox`

- **不另立表**：本仓已有 30+ 张表。claim 与 inbox 准入的用途都是**事后归因**
  （谁在何时认领 / 准入了什么），而 `audit` 已经是本仓唯一的 append-only 归因面。
  再加一张 `session_inbox` 会造出**第二个真源**，且两处迟早漂移。
- **不走 `outbox`**：`outbox` 是**待投递队列**（`drain_outbox` 会消费并置
  `claimed=1`）。把「已发生的事实」放进待投递队列，会被投递语义吃掉 ——
  实测确认 `outbox_payloads` 这类只读回读接口**不存在**（只有 `drain_outbox`
  这种消费式接口），这就是「用途不匹配」的直接证据。
- **回读**：`inbox_history` 用 `list_audit` 按 `tool="session-inbox"` 取回后，
  按 `U+001F`（单元分隔符）切三段折叠成 `SessionEvent::PromptEnqueued`，
  再喂规则层 `try_admit_prompt`。⇒ 唯一键判据**只有一处真源**（规则层）。

### §2.2 为什么 `next_engine_step` 没接到例行路径（诚实边界）

**这是本批最重要的一条自我纠正。** 初版接线时我在 `run_routine_turn` 里
写了三项，注释也写成「三项都接」。实测推翻了它：

```
$ NEOBOT_DATA_DIR=/tmp/neobot-sc-verify neobot routine fire --name e2e-sc
neobot routine 'e2e-sc' fired: status=done

$ sqlite3 /tmp/neobot-sc-verify/neobot.db \
    "SELECT tool, rule, substr(detail,1,70) FROM audit WHERE tool LIKE 'session-%';"
session-claim|claim-before-write|claim session=routine:e2e-sc
session-inbox|admit-prompt|routine:e2e-sc␟routine:e2e-sc#1793064158␟你的一个 routine ...

$ sqlite3 /tmp/neobot-sc-verify/neobot.db "SELECT COUNT(*) FROM audit WHERE tool='session-step';"
0
```

原因：例行走 `nt_agent::run_local_turn_as` —— 那是**多跳 agent loop**，
步记账由该循环自己写进 `steps` 表（实测 `steps` 有 `reply` / `reply_governance` 行）。
若再调 `SessionCore::next_engine_step`，会**多跑一次引擎**：
重复计费 + 双份回复 + 步号与 `steps` 表对不上。

⇒ `next_engine_step` 服务于「neocode session core 直驱」入口，**不是**例行。
三项在不同入口各有落点，不是「全接在同一个函数里」。
本批的注释已按实测改写（`nt_routine.rs` 的「⚠️ 实际接了两项，不是三项」段）。

**这条纠正的方法论价值**：我最初的「三项全接」是从**代码结构**推出来的
（三个方法都调了 = 三项都接了），而实测只证明了**两项**。
⇒ 「调了方法」≠「语义成立」；语义成立要看**下游账本里有没有对应的行**。

### §2.3 为什么空键必须拒绝而不是静默放行

`claim_before_write("")` / `inbox_put("", ...)` / `next_engine_step("", ...)`
一律 `Err(NtBotError::Invalid)`。空会话键的 claim 事后**无法归因**
（等于没记），而静默放行会让「库里有一行但查不到」与「库里没这行」不可区分 ——
正是本仓反复记的「报 PASS 却结构上不可能失败」。

### §2.4 脱敏与唯一键的相容性

`AuditEvent::new` 会对 `detail` 做关键词脱敏（含 `token`/`secret`/`password` 等
15 个关键词的**整行**变 `[redacted]`）。inbox 的 detail 是
`<session>␟<inbox>␟<prompt>`，其中 prompt 可能命中关键词 ⇒ 整行被脱敏。

- **对唯一键判据无害**：判据只用前两段（`session_id` / `inbox_id`），
  两者都由调用方构造、不含用户正文。
- **对被脱敏的旧行**：`inbox_history` 解析不出三段 ⇒ 跳过并 `log::warn!`
  （不 panic、不静默）。⇒ 极端情况下（prompt 里含 `token` 等词）同一
  `inbox_id` 的第二次准入可能**不再被拒**。这是**已知的诚实边界**，
  不是「已解决」：要根治得给 inbox 单独一张表或让脱敏跳过结构化前缀，
  两者都会引入新的真源/耦合，本批不做。
  **何时回访**：若实测出现「重复准入落了两行」，按此段定位。

## §3 证据/引文/evidence

### §3.1 上游语义引文

- opencode Session Core 的「prompt 先入 inbox、drain 后才可见」：
  <https://github.com/sst/opencode> README「Sessions」段 + `packages/opencode/src/session/`
  目录结构（session / message / prompt 三层）。
- 「同 `inbox_id` 不得重复准入」：opencode `session/prompt.ts` 的
  `admit` 语义（只入队、不产生可见消息）。

### §3.2 本仓落点（file:line，仓内真实文件）

- `crates/nt-neocode-rules/src/nt_neocode_session_core.rs:224` —— `redundant_reason`（唯一键判据真源）
- `crates/nt-neocode-rules/src/nt_neocode_session_core.rs:280` —— `try_admit_prompt`（带历史校验的准入）
- `crates/nt-neocode-rules/src/nt_neocode_session_core.rs:142` —— `fold_session`（会话作用域折叠）
- `crates/nt-neocode-rules/src/nt_neocode_session_core.rs:345` —— `next_step_for`（下一跳序号）
- `crates/neotrix-neobot/src/nt_neocode_session_core.rs` —— 执行面桥（claim / inbox / step 三方法 + 6 条单测）
- `crates/neotrix-neobot/src/nt_routine.rs:278` —— `core.claim_before_write(&session_key)?`（生产调用点）
- `crates/neotrix-neobot/src/nt_routine.rs:283` —— `core.inbox_put(&session_key, &inbox_id, &framed)?`（生产调用点）
- `crates/neotrix-neobot/src/nt_store/nt_store_ledger.rs:14` —— `record_audit`（append-only 写口）
- `crates/neotrix-neobot/src/nt_store/nt_store_ledger.rs:136` —— `drain_outbox`（证明 outbox 是消费式，不可作事实存储）
- `crates/neotrix-neobot/src/nt_audit.rs:62` —— `redact_detail`（脱敏口径，见 §2.4）

### §3.3 测试取证

- `cargo test -p neotrix-neobot --lib nt_neocode_session_core` ⇒ **6 passed**
  （claim 落库 / 空键拒绝 / 唯一键 / 跨会话独立 / 每步一次 / 作用域过滤）
- `cargo test -p neotrix-neobot --lib nt_routine` ⇒ **20 passed**
  （含新增 `routine_firing_records_session_core_three_items` 端到端接线门）
- `cargo test -p neotrix-neobot --lib` ⇒ **1574 passed, 1 ignored, 0 failed**
- `python3 plugins/scripts/ops/nt_lock_audit.py` ⇒ **可疑 0 处**
- `cargo check -p neotrix-neobot --bins` ⇒ **0 errors**

### §3.4 真实 app 路径实测（不是单测）

见 §2.2 的两条 `sqlite3` 查询输出。这是**唯一**能区分「方法被调过」
与「语义真的发生」的证据形态。

## §4 变异实证（新门必须先证明自己会失败）

| 变异 | 期望 | 实测 |
|---|---|---|
| `claim_before_write` 的 tool 名改成不匹配 | `claim_before_write_lands_in_audit` 红 | **红**（left:0 / right:1） |
| 删掉 `try_admit_prompt` 调用（无条件准入） | `inbox_put_is_unique_by_inbox_id` 红 | **红**（重复准入不再被拒） |
| `next_engine_step` 的 tool 名改成不匹配 | `next_engine_step_calls_engine_exactly_once_per_step` 红 | **红** |
| 删 `run_routine_turn` 里 `core.claim_before_write` | `routine_firing_records_session_core_three_items` 红 | **红**（left:0 / right:1） |
| 把 `run_loop` 的 `!history.is_empty()` 改回 `history.iter().any(role==User)` | `forced_final_is_actually_wired_into_run_loop` 红 | **红** |

> 最后一条属同批修的另一处回归（`forced_final_notice` 接线）：
> 重构把旧判据 `!history.is_empty()` 错写成「history 里有 User 角色」，
> 而 `run_loop` 的**首条 prompt 从不进 history**（它作为参数单独传引擎）
> ⇒ 判据恒 false ⇒ 收束提示永不注入。详见
> `crates/neotrix-neobot/src/nt_agent.rs` 的 `forced_final_step` 注释。

## §5 结论

- **已接线（有真实 app 路径取证）**：claim、inbox 准入。
- **未接到例行路径（有明确理由，不是遗漏）**：每步一次引擎调用 ——
  例行已由 agent loop 记账，重复调用会多跑一次引擎。
- **已知边界**：prompt 命中脱敏关键词时，重复准入可能不被拒（§2.4）。
- **无新增依赖、无上游源码复制**。

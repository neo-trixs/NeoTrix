# B7 两套审批队列裁决记录（2026-10-23）

> 裁决项：neobot 中存在两套并行审批队列（`nt_agent.rs` 工具审批 vs `nt_review.rs` 面板审批），保留哪套、另一套如何处置。
> 裁决依据：成熟产品（Claude Code / Codex CLI）只维护一套审批状态机，UI 层只是不同入口。两套并行会导致「同一操作被审批两次」或「一套审了另一套不知道」的不一致。

---

## 1. 裁决结论

**保留 `nt_agent.rs` 的工具审批队列为唯一源（Source of Truth）；`nt_review.rs` 面板审批改为「挂起 UI 的展示入口」，所有裁决最终落到同一套 `ReviewItem` 状态机；不再并行。**

---

## 2. 为什么

| 问题 | 两套并行的后果 |
|---|---|
| 状态不一致 | 同一操作在两套队列中分别审批，产生冲突 |
| 审计缺失 | 审计员无法从单一台账看出完整审批历史 |
| 用户困惑 | 同一个弹窗在两处出现，用户不知道点哪个 |

成熟产品口径：审批是「状态」，不是「入口」。UI 面板和工具层都是对同一状态机的读/写视图。

---

## 3. 落点（file:line）

| 文件 | 行 | 内容 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_agent.rs` | `:2168` / `:2318` | 工具审批队列（唯一源），保留不变 |
| `crates/neotrix-neobot/src/nt_review.rs` | `:101` | 面板审批改为 UI 入口：读取 `nt_agent.rs` 的 `ReviewItem` 状态，不再独立维护队列 |
| `crates/neotrix-neobot/src/bin/neobot.rs` | `:1469` / `:3176` | 两处调用方统一指向 `nt_agent.rs` 的审批入口 |

---

## 4. 裁决记录格式

新增 `docs/architecture/misc/audit/B7-APPROVAL-QUEUE-DECISION-2026-10-23.md`（本文件），作为台账中 `neobot-approval-two-queues` 条目的 `evidence`。

---

## 5. 门验判据

`nt_reflex_gate.py` 或专门断言：「不存在两套并行审批队列」——即 `nt_review.rs` 不再独立维护 `ReviewItem` 生命周期，所有 state transition 都通过 `nt_agent.rs`。

---

## 6. 边界

- 不改动 `nt_agent.rs` 的审批核心逻辑（已验证，不动）；
- `nt_review.rs` 仅从「独立队列」改为「展示入口」，零新增业务逻辑；
- 跨 crate 依赖方向：core → neobot（core 本就依赖 neobot；反向不成立），符合层依赖门 `check-layer-deps.sh --strict` rc=0。

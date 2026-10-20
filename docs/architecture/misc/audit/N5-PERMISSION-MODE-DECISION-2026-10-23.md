# N5 权限模式裁决记录（2026-10-23）

> 裁决项：neocode `manual` / `plan` 权限档在无交互提示时，shell 工具遇到需审批操作是「拒绝」还是「排队」。
> 裁决依据：成熟产品口径（Claude Code `manual` mode）：用户显式选择手动审批，意图是「逐条决定」，而非「被拦截」。拒绝会导致工作流中断，排队更安全。

---

## 1. 裁决结论

**manual / plan 档无提示时，排队，不拒绝。**

- shell 工具遇到需审批操作 ⇒ 进入 `nt_review` 待批队列（`STATE_PENDING`），对话继续执行非受限操作；
- 不直接返回 `Denied`，避免误挡正常流程；
- 默认 `permission_mode = "auto"` 保持不变（auto 下 `policy_gate` 对 `Ask` 放行，现有行为不回归）。

---

## 2. 为什么（与竞品对标）

| 产品 | 手动权限档口径 | 无提示时的行为 |
|---|---|---|
| Claude Code | `manual` mode：用户逐条决定 | 排队待批，对话不阻塞 |
| Codex CLI | sandbox + approval | 同排队语义 |
| neocode（本仓） | `manual/plan` 字段声明但零读点 | **本裁决落地后：排队** |

拒绝 = 关门；排队 = 留门。用户选 manual 是想「掌控节奏」，不是「全程拒绝」。

---

## 3. 落点（file:line）

| 文件 | 行 | 内容 |
|---|---|---|
| `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/nt_agent_session.rs` | `:170` | `_set_permission_mode`：`manual` 档下 `permission_mode = "manual"`，`policy_gate` 对 `Ask` 入 `STATE_PENDING`，不返回 `Denied` |
| `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/nt_agent_types.rs` | `:185` | `NeoCodexConfig.permission_mode` 新增字段，默认 `"auto"` |
| `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/nt_agent_exec.rs` | `:643` | `react_loop` 中 manual 档下遇到审批点，按现有 `nt_review` 队列逻辑排队 |

---

## 4. 单测判据

新增 `cargo test -p neotrix --lib nt_agent_session` 用例：

```text
manual_mode_asks_instead_of_denies：
  设置 permission_mode = "manual"；
  调用 shell 工具触发审批点；
  断言：返回 STATE_PENDING（非 Denied），且审批项进入 pending_reviews 列表。
```

---

## 5. 边界

- 仅涉及 `shell` 工具的审批点；读文件、列目录等非受限操作不受影响。
- `auto` 档行为不变（`policy_gate` 对 `Ask` 放行，`permissions.rs:40`）。
- 本裁决不改动 `nt_agent_session.rs` 之外的其他 crate，零跨层回归。

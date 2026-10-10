# NeoBot UI 交互点 Code Map（2026-10-10 实测，以本文件为准）

> ⛔ 本表由脚本生成（`ntInvoke("...")` 全量提取 + 契约表对照），**不是手写的**。
> 手写清单三天就过期；这份跑一次命令就刷新。

| 命令 | 调用处 | 后端 | 状态说明 |
|---|---|---|---|
| `get_cores` | 1处 | ✅ Implemented | [核心] |
| `neobot_attach_add` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_attach_remove` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_attachments` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_audit` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_channel_bot_alias` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_channel_bot_remove` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_channel_bot_upsert` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_channel_bots` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_channel_probe` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_channel_toggle` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_channels` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_control_release` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_control_status` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_control_take` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_convo_add_member` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_convo_delete` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_convo_dm` | 1处 | ✅ Implemented | [会话] |
| `neobot_convo_ensure_default` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_convo_group` | 1处 | ✅ Implemented | [会话] |
| `neobot_convo_list` | 1处 | ✅ Implemented | [会话] |
| `neobot_convo_mark_read` | 6处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_convo_mute` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_convo_rename` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_convo_rm_member` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_core_pair_free` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_core_reload` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_core_status` | 2处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_cost_ledger_by_actor` | 2处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_doctor` | 2处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_member_add` | 2处 | ✅ Implemented | [会话] |
| `neobot_member_list` | 1处 | ✅ Implemented | [会话] |
| `neobot_member_remove` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_models` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_provider_add` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_provider_remove` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_provider_toggle` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_providers` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_roster_heartbeat` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_roster_list` | 2处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_routine_list` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_run` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_run_cancel` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_settings_window` | 1处 | ✅ Implemented | [桌面] |
| `neobot_skill_list` | 1处 | ✅ Implemented | [其它] |
| `neobot_task_cancel` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_task_claim` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_task_release` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_task_retry` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_tasks` | 3处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |
| `neobot_web_proxy_for` | 1处 | ⛔ 无 | 后端重构中，前端 `safe()` 兜底为空 |

**共 51 个命令 · 有后端 8 · 无后端 43**

## 缺口清单（按 UI 面分组）

后端重构落地时，按此表逐条接。⛔ 不要凭记忆补 —— 漏一条就是一个静默失败的按钮。
## 2026-10-10 适配记录（底版接入当前后端）

### 已映射（前端改调用点，后端不动）
| 底版命令 | 映射到 | 说明 |
|---|---|---|
| `neobot_convos` | `neobot_convo_list` | 逐字段同形，直接透传 |
| `neobot_members` | `neobot_member_list` | `owner` 未知填 false，不猜 |
| `neobot_skills` | `neobot_skill_list` | 包一层，取 `.skills` |
| `neobot_models` | `get_cores` | 只取三字段映射 |
| `neobot_convo_ensure_default` | `neobot_convo_group` | 首条消息兜底建会话 |

### 已并行化
`refreshAll()` 9 路串行改 `Promise.all` —— 总耗时从 9 RTT 之和降到最慢的一次。

### 仍缺后端（`safe()` 兜底为空，等重构落地）
任务×5（tasks/claim/retry/release/cancel）、审计、账本、例行、在线、
频道×7、控制×3、供应×4、附件×3、成员删、会话删改等、core_status、
doctor、run/run_stream/run_cancel、models、providers、roster_list。

### 本轮修的交互 bug
· Enter 发送加 IME 组字守卫（中文选词不再误发）
· 删 `#btn-send` 重复定义 · 置顶标记 9px→10px
· 撤「跑一轮」「证据」两按钮（用户判定无用；后端命令保留）
· 设置/群组/+ 号三按钮点击无效（见提交信息）
· 群组「没成员不开窗」守卫与副标题自相矛盾，已撤
· `+` 号清选中后补 `renderThread()`（否则 thread 留旧会话）

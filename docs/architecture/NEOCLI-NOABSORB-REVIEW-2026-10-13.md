# "为何不吸"复核纪要（2026-10-13，用户质询回复）

> **触发**：用户问"为何不吸，自己有比他更优秀的点么"。
> **方法**：每条"不吸"重开码核实，重点查我可能判错的三处
> （multi-agent 挂载点 / nt_media 图像 / vim 覆盖）。
> **结论**：1 修正 ＋ 1 细化 ＋ 2 确认 ＋ 0 反转。"更优秀"只认三处小的。

---

## 1. 认错修正：mailbox 挂载点存在，我原判据"无"不精确

**原话**（总表 V3 §1）："Agent Teams mailbox … 无 multi-agent 消费点"。
**复核**：错。`AgentMailbox`（inbox＋outbox）存在于**两个** crate：

- `crates/neotrix-multi-agent/src/hive.rs:58`（blackboard＋mailboxes＋event log）
- `crates/neotrix-gateway/src/hive.rs:68`（同名同结构，`:346` 同样 `mailboxes: HashMap`）

跨 crate 消费：零（除各自测试）。即：**infra 存在 ×2，但无生命周期钩子接入，
neocli 单会话 scope 也确实用不上**。

**修正后判据**：不是"无挂载点"，而是三层理由——
(a) 挂载点存在但 neocli 不需要团队语义（单会话前端）；
(b) 真正缺的是"事件→matcher→handler"触发链，不是 mailbox 本体
（N1 建的正是这条链的纯规则半段）；
(c) ⚠️ **附带发现**：两个 `hive.rs`＋`AgentMailbox` 疑似重复实现
（同名同结构跨 crate，MemoryOrchestrator 教训同构）——记为待查项，
不归 neocli 修。

## 2. 细化：nt_media 存在，但不管终端图像

`neotrix-core/src/l1_action/nt_media/`（detect/router/streaming/audio/video/
thumbnail-URL）存在。`thumbnail` 指**网络缩略图 URL**（`yt_extract.rs`），
零 Kitty/Sixel 命中。
**修正后判据**：不是"零媒体能力"，而是"媒体＝网络音视频，
终端图形渲染（dsh-TUI 那套 Kitty/Sixel＋zoom/pan＋像素预算）无对应物"。
不吸结论不变，理由更准。

## 3. 确认：两处成立，且有一处比原话更强

- **OAuth/账号**：`entry/social.rs:141-142` 明写"**不接 OAuth 占位凭据**"，
  `login_x_auto` 全仓零调用方、未配置 fail-fast。
  ⇒ 不止"无挂载点"，是**有意的拒绝**（与 Pi"无内置 permission 即明说"同类诚实）。
- **vim**：`apply_key` 零 `Normal/Insert/mode` 命中 ⇒ 真缺口，E13（P2 待评估）成立。

## 4. "自己更优秀的点"——只认三处小的，如实限界

| 我方相对强的点 | 强在哪 | 限界（不吹的部分） |
|---|---|---|
| 证据门是**纯状态机＋变异探针**（5 红还原） | dsh-TUI 有证据门控思想，我方有"摘掉守卫必红"的机械证明 | 机制同源，不算发明 |
| 独立 crate 可验证性（红树下 173/187/202 绿） | dsh-TUI／Claude Code 的规则没有"脱离主构建验证"这一性质 | 结构红利，非功能领先 |
| `local-first` 记忆 vs cloud sync（KB＋cocoons 落本地） | 与 Pi 的 minimalism 同向；云同步在我方是**有意不做**（见 social.rs 注释） | 功能覆盖面远不如对方 |

**不认的**：hooks  breadth（对方 30+ 事件＋5 handler 类型＋async，我方 10 事件纯匹配）、
配置面（对方 `tui.json` 全套，我方硬编码默认表）、模型质量与生态。
这些条线对方领先是事实，写进路线图 P1/P2 追，不嘴硬。

## 5. 任务表修正（同步到总表 V3）

- N1 行"无 multi-agent 消费点" → 改为"mailbox infra 存在（×2，疑似重复，待查），缺事件触发链"。
- 新增待查项（不归 neocli，归架构）：双 `hive.rs`／`AgentMailbox` 是否重复。
- E13（vim）维持 P2，理由补一条：`apply_key` 已占编辑器状态机，需先评估冲突。

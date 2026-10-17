# `edit_of` 真正生效的设计稿（2026-10-07）

只读调研，未改任何生产代码、未 git commit。依据：
`docs/sessions/2026-10/im-slash-commands-audit-2026-10-07.md` §2、`nt_channel_dispatch.rs`、`nt_store/mod.rs`、`nt_store_messages.rs`、`nt_channel_telegram.rs`。

---

## 1. 现状：三段已通，但值喂错了

管道本身已接通（TODO `~773`），缺的是**喂给 `edit_of` 的那个值**：

1. 出站消息结构带 `OutboundMessage.edit_of: Option<String>`（`nt_channel.rs:133` 区间，文档明写"一个仍未闭合的事实"）；
2. outbox payload 可选键 `edit_of`，缺省键/空串/非字符串都按「无编辑」处理，老队列行向后兼容
   （`nt_channel_dispatch.rs:673-683,837-860`，`payload_edit_of` 测试 `:1485-1507` 钉住）；
3. Telegram 适配器读它走 `editMessageText`，失败如实记账地降级为新消息
   （`nt_channel_telegram.rs:1004-1081`，四态 `EditAttempt` 测试 `:2130-2350` 就位）。

**降级根因**：两个调用点都把用户入站消息 id 当编辑目标——

- `nt_channel_dispatch.rs:891`：`deliver_result` 里 `edit_of: Some(origin_message.to_owned())`；
- `nt_channel_dispatch.rs:964`：`sweep_pending` 里 `edit_of: Some(item.origin_message.clone())`。

用户消息不是本 bot 发的 ⇒ Telegram 回 `message to edit not found` ⇒ 每次都**先失败一次再降级**
（`nt_channel_telegram.rs` 的降级分支 + `is_not_modified`/找不到等错误分类 `:2330-2350`）。
`rg edit_of` 仅命中 `nt_channel*.rs` 三件 ⇒ **`nt_store` 零 schema 痕迹**（审计 §2 实证）。
TODO `~680`「`edit_of` 真正生效」仍有效。

## 2. 目标：占位消息先发，落其 message_id，后续流式更新编辑同一条

```
用户消息 m0 ──► 立即发占位 P（"…"）──► Telegram 返回 P.message_id = p_id
                                          │
                    落库 messages 行（role=assistant, text=占位, 平台 id=p_id, 状态=streaming）
                                          │
        流式 token 到达 ──► edit_of = p_id ──► editMessageText 更新同一条 ──► 完结时状态=final
```

要点：

- `edit_of` 的契约不变（「平台那条要改的消息 id」，`nt_channel_dispatch.rs:816-822`），
  变的是 target：**bot 自己发出的占位消息 id**，而非 `origin_message`。
- 占位 P 与后续编辑**共用同一条本地 messages 行**：流式过程反复 `UPDATE text`，
  前端按 `id` 找到同一行重绘，天然就是"一条消息在长大"。
- 发占位失败 ⇒ 不进入编辑流程，按现有失败记账/pending_deliveries 走补发（行为不变）。

## 3. schema 最小集

`messages` 表现状（`nt_store/mod.rs:435-437`）：`id, convo_id, role, text, created_at` 五列。

新增两列（最小集，不新表）：

| 列 | 类型 | 语义 |
|---|---|---|
| `platform_msg_id` | `TEXT`（可空） | 平台侧消息 id：Telegram = `message_id`。占位发出即回填；用户消息行为 `NULL`（或存入站 id，二选一，见决策点 3） |
| `delivery_status` | `TEXT NOT NULL DEFAULT 'sent'` | `streaming` / `sent` / `failed`。历史行 backfill `'sent'` 语义正确（它们已发完） |

不新增索引：按 `platform_msg_id` 的反查只出现在流式更新路径，量级小；
若后续要按平台 id 扫聊天，再 `CREATE INDEX IF NOT EXISTS idx_messages_platform ON messages(platform_msg_id)`。

迁移策略（照抄既有范式，`nt_store/mod.rs:381-426`）：

1. `messages` 的 `CREATE TABLE IF NOT EXISTS` **不含新列**的部分保持不动——
   存量库 `CREATE` 被静默跳过，新列只能靠 ALTER（410-413 注释原话：`CREATE TABLE IF NOT EXISTS`
   对已有表静默跳过，SQLite 无 `ADD COLUMN IF NOT EXISTS` ⇒ 只有 ALTER 一条路）；
2. 在 `mod.rs` 的 `for alter in […]` 数组尾部追加：
   ```rust
   "ALTER TABLE messages ADD COLUMN platform_msg_id TEXT",
   "ALTER TABLE messages ADD COLUMN delivery_status TEXT NOT NULL DEFAULT 'sent'",
   ```
   重复执行报 duplicate column，由既有 `.ok()` 吞掉 ⇒ 幂等成立；
3. 新列入队尾（`steps.tool_call_id`、`pending_deliveries.available_at/claimed`
   的"追加在末尾"纪律：按位置取列的读口会静默错位，`r.get(0..8)` 形态）。
   ⚠ 本轮 `ChatMessage` 的 `list_messages_page` 用**列名** SELECT
   （`nt_store_messages.rs:149-153`），不受位移影响，但新读口一律按列名写；
4. 不引入 `user_version`/版本表——仓内零先例，既有「ALTER 数组 + `.ok()`」范式已覆盖幂等；
   若未来要做**数据回填**（UPDATE），届时在 `migrate()` 里按「列缺失才回填」的判据
   （如 `orphans` 计数 `mod.rs:519-526` 的范式）单独补，不塞进 ALTER 数组。

`ChatMessage` 结构体加两个字段（`platform_msg_id: Option<String>`、`delivery_status: String`），
`append_message` 增可选参数或新增 `append_message_streaming(...)`（保持 `append_message` 签名，
照 `list_messages_page` 的"薄封装不改签名"先例 `nt_store_messages.rs:104-113`）。

## 4. 分平台兼容

- **Telegram**：占位 → `sendMessage` 得 `message_id` → 流式 `editMessageText`。
  编辑失败分类照搬现有四态降级（找不到/非 Integer/超 4096/`not modified`），降级为新消息并记账，
  不抛进调用方。
- **`editMessageText` 平台限制**：只能换正文（换媒体是 `editMessageMedia`，
  `nt_channel_telegram.rs:491-495` 已拒带附件的编辑）；4096 上限，流式累积超限 ⇒ 切分为多条
  （照发新消息那条路），本设计不把「最后一条超长切条」的切条 id 再编辑，直接新发补条。
- **QQ / 无编辑能力平台**：占位-编辑模型不适用。适配契约加能力位
  （如 `ChannelAdapter::can_edit() -> bool`，默认 `false`，Telegram 覆写 `true`）：
  - `can_edit()==false` ⇒ 不发占位，直接走现状路径（一次发全文或分片）；
  - QQ 分片上传 ⇒ 每片是独立消息，编辑第 1 片不反映在其余片上，**必须降级为逐片新消息**。
  这是「占位策略是平台能力的函数」，不是「edit_of 语义变化」——`OutboundMessage.edit_of`
  仍有值时，无编辑能力平台按现状忽略/降级新发。
- 能力位接入点：dispatch 发占位前查 `reg.get(channel)?.can_edit()`（registry `nt_channel.rs:418-424`
  已有 `ids()/get()`）。

## 5. 分阶段计划

**P0 落库与回填（纯 store，可独立合并）**

- `messages` 加 `platform_msg_id`、`delivery_status` 两列（ALTER 数组范式，§3）；
- `ChatMessage` 加字段、`list_messages_page` SELECT 列名补两个（旧行 `platform_msg_id=NULL`、`delivery_status='sent'`）；
- 测试：存量库（旧 DDL 手工建表）开库后两列出现且旧行 backfill 正确；新库直建亦兼容。

**P1 占位发送与回填（dispatch + telegram）**

- `deliver_result`/`sweep_pending` 的 `origin_message` 不再进 `edit_of`；
- 新流程：`can_edit()` 平台先 `sendMessage(占位)` → 拿 `message_id` 回填
  `messages.platform_msg_id` + 置 `delivery_status='streaming'`；
- 之后每个 chunk `enqueue_outbound` 带 `edit_of = p_id`（走现有队列，不重写）；
- 完结：最后一次编辑 + `delivery_status='sent'`；失败：`'failed'` 并降级新发。
- 测试（现有夹具 `nt_channel_dispatch.rs:1482-1560,2127-2228` 就位）：
  ① 假 channel 记下发送序列，断言第 1 条是占位、后续全是 `edit_of == 占位id`；
  ② 占位发送失败 ⇒ 不进入编辑，pending 补发；
  ③ 编辑找不到 ⇒ 降级新消息且 `delivery_status='failed'` 记账。

**P2 平台能力位与 QQ 降级**

- `ChannelAdapter::can_edit()`（默认 false）；Telegram `true`；
- `can_edit()==false` 全链路回现状（无占位、无 edit_of 注入）；
- QQ 适配器未来接入时零改动继承降级语义。
- 测试：fake adapter `can_edit()=false` 时 dispatch 不注入 edit_of、不发占位。

**P3 清理与文档**

- TODO `~680` 勾销 / 重写；`nt_channel.rs:126-130`「未闭合的事实」段落改写为已闭合；
- audit 报告 §2 的"最小工作量"段落回填为已验证路径。

验收口径：QQ 分片平台上「流式更新」表现为逐片新消息（降级），Telegram 上表现为同一条
消息文本增长；两平台对同一份 outbox 语义一致——编辑是**优化**，不是**正确性依赖**。

---

需主人拍板的决策点：
1. `messages` 新增两列是否接受、列名与默认值（`platform_msg_id`/`delivery_status`/`'sent'`）照 §3 还是改？
2. 能力位命名与位置：`ChannelAdapter::can_edit()` 默认 `false`、Telegram 覆写，是否认可该形态？
3. `platform_msg_id` 是否同时存**用户入站消息 id**（关联回复上下文）？还是只存 bot 出站 id、入站 id 留在现有链路？
4. 流式是否复用现有 outbox 队列（P1 方案），还是绕队列直发编辑（更低延迟、但失补发语义）？
5. 占位文案（"…" / "正在输入…" / 截断版首 chunk）是产品决策，需拍板。

## 拍板（2026-10-08，按长期演化最优解裁决）

- 列名/默认值：`platform_msg_id TEXT`（NULL=未发/失败）、`delivery_status TEXT NOT NULL DEFAULT 'pending'`（pending|sent|edited|degraded|failed）。
- `ChannelAdapter::can_edit()` 默认 `false`，Telegram 覆写为 true；QQ/微信走新消息降级。
- `platform_msg_id` 只存**出站占位**的 message_id；入站 message_id 不混用（语义单一）。
- 流式更新走 **outbox**（durability 与既有投递纪律一致，失败可重试）。
- 占位文案：`⏳ 思考中…`，首版可流式替换。

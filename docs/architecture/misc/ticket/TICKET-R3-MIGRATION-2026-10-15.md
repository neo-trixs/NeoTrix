# 立票：R3 copy-out 迁移工具（2026-10-15，只读调研→执行票，不动实现）

> 范围：DSH `<userData>/harness/{sessions,storages}` → nth SQLite，
> copy-out（永不动原位，原样即回滚）。源清单正典见
> `docs/architecture/DSH-HOME-MAP-2026-10-14.md`（变了先改它）。
> 入口：R2（会话语义已懂 —— 首扇/次扇已落，根治待 hub，不挡只读调研与票据）。

## 源实证（2026-10-15 只读，源文件零触碰，样本拷 /tmp 读）
- 活位：`/Users/neo/Library/Application Support/dsh-desktop-dev/harness/`
  （另有 `neobot-dev/harness`；`sessions`/`storages`/`profiles`/`cache` 并存）。
- 会话实形：`docs/sessions/<workspace-slug>/<session-uuid>/session.v4.jsonl.zstd`
  + `session.lock`（实测样本 467B：头 5 事件，无消息体 —— 新会话形态）。
- 事件流（typed JSONL，`{"type","seq","time","data"}`）：
  `session{id,version,createdAt,cwd,isSeeded,delegationDepth,agentPreset}` /
  `permission/preset` / `sandbox/mode` / `approval/policy` /
  `model/selection{provider,model,reasoningEffort}`（后续应有 message/tool
  事件，大会话待见；解析器必须**未知 type 跳过并计数**，不得炸）。
- settings/credentials（`settings.yaml`/`.credentials.yaml`，HOME_FILES）：
  **显式确认才导入**（map 不变量）；token 永不进日志。

## 映射草表（nth 侧表名以 `nt_store` 现状为准，票据执行时核对）
| DSH 事件 | nth 落点 | 注 |
|---|---|---|
| `session{id,createdAt,cwd,agentPreset}` | `conversations`（新建，title 取首 user 文或 cwd 尾段） | id 另存映射表（DSH uuid ↔ nth id），不复用（防串） |
| user/assistant 文本事件 | `messages`（role/content/seq/time 原样） | 有图/附件只记**引用行**（附件文件本身 R3 不动，见 map） |
| tool 调用/结果事件 | `tool_calls` + `steps`（配平语义同 GAP-1：id 必须成对） | 孤儿结果（DSH 侧有、调用缺）→ 记 `outcome_unknown` 行，不编造调用 |
| `model/selection{provider,model}` | task/ledger 的 model 字段（只读标注） | provider 名映射表（`deepseek-official` 等 → nth provider 名），缺项显式报错 |
| `approval/policy`、`permission/preset` | 审计注记行（policy 快照，不执行） | 不重放审批流 |
| 未知 type | 跳过 + 计数进 dry-run 报告 | **未知即停是错的**（版本向前兼容）；未知即炸更是错的 |

## 切片（按序，每片独立可验）
- **R3-a 会话读取器**：zstd→jsonl→typed 事件迭代器（纯函数 + 真样本夹具；
  坏行/坏压缩显错不静默）。门：样本 5 事件全解析 + 未知 type 跳过计数。
  变异：未知改炸 ⇒ 红。
- **R3-b dry-run 报告器**：给定 harness 根 → 会话清单（id/事件数/消息数/
  未知 type 表/预估行数），**零写库**。门：样本库报告与手工数一致。
- **R3-c 导入器**：dry-run 通过的子集 → conversations/messages/tool 配平落库
  （事务按会话，失败整会话回滚）；settings/credentials 必须 `--confirm`
  显式 flag（缺 flag 即拒）。
- **R3-d 抽样回放**：路线图 §5 三层抽（最近 N + 最长 N + 随机 N）→ 已导入会话
  在 nth 侧重跑首轮 prompt，比字节（assistant 文本归一化后）+ 错误形。
  不一致 ⇒ 报告 diff，不改库。

## 非目标（本票不做）
- storages/ 迁移（格式另查，另立票）；附件二进制搬运（只记引用）；
  desktop 私有文件（agent-presets/desktop-storage/control-ledger，不动）；
  credentials 自动同步（永远要显式确认）；DSH_HOME 任何写操作（红线）。

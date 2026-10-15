# N5 会话压缩后端形状裁决（2026-10-15）

> 状态：已裁决（输入：`nt_command_map.rs:54` Pending 项＋`nt_store` P6 迁移实证＋P1-1b observer-only 先例）。
> 验收：摘要器位置 + 压缩头语义（TODO.md N5 原文要求）。

## 1. 现状（读码实证，非推断）

- 记账端已活：`nt_loop_step.rs:573 maybe_compact_context`（三处 loop 调用点），纯记账不执行。
- 存储列已迁：`messages.compaction_head_seq INTEGER`（`nt_store/mod.rs:572,592,626` 三处 DDL；
  旧行 NULL＝从未压缩，测试锁死 `legacy_msgs[0].compaction_head_seq is None`）。
- 命令位 Pending：`neobot_compact_session → Pending("compaction backend TBD")`（`nt_command_map.rs:54`）。
- 先例：P1-1b observer-only 证明"不要自造重轴，化为已有"（侧聊复用 origin/parent_id）。

## 2. 裁决

| 维度 | 决定 | 理由 |
|---|---|---|
| 摘要器位置 | agent loop 层（`maybe_compact_context` 调用点），LLM 摘要调用归 loop 所有 | 摘要是"一次 LLM 调用"，store 只做持久化；密钥/模型路由在 loop 侧已有 |
| 压缩头语义 | `compaction_head_seg` = 摘要行 seq；`seq <= head` 的行在上下文组装时隐藏、磁盘保留备审计；Legacy NULL = 从未压缩，直通 | 与现有列语义一致；隐藏≠删除（审计链不断） |
| 存储 | 复用 `messages` 表＋`compaction_head_seq` 列，**不建新表、不加轴** | P1-1b 先例；迁移已落地且有测试锁死 |
| 命令 | `neobot_compact_session` 先保持 Pending；loop 内自动路径先行，手动命令后行 | 自动路径有记账+调用点三处，手动命令零消费者（先有执行再翻牌，R-P79） |

## 3. 验收（落地时）

- head-seq 过滤单测（隐藏 ≤head、保留 NULL、摘要行自身可见）。
- 旧存量回放：legacy NULL 行全直通。
- `Pending` 翻牌仅在自动路径接通后。

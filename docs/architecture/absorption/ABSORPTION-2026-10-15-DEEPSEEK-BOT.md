# ABSORPTION — Fei2411/DeepSeek-Bot（DSH 常驻 Bot 团队，2026-10-15 补源）

> URL-only 熔炼（NTS-B10）。零克隆：GitHub HTML + raw（LICENSE、ds-bot/README 全文）
> + README 全文。本源与 neobot 同问题域（个人 agent 运行时），是 rakazo 之后第二个
> 直接命中 neobot 的源，判**强化**。

## §0 信号初筛

`Fei2411/DeepSeek-Bot`｜1.9k★ / 179 forks / 280 commits｜topics: bot/deepseek-harness/dsh-plugin/multi-agent｜
DSH 插件（`ds-bot/` + `web-search.js`），v0.1.6，早 release（数据格式可变）。280 commits 是本批最活跃的仓库之一。

## §1 许可裁决（B10.4）

**Apache-2.0**（raw 全文一致）+ NOTICE 第三方清单。设计+码均可引；衍生须保留归属（此档即记录）；
独立社区项目声明（非 DeepSeek 官方）已转录——引用时不得暗示官方背书。

## §2 四字段矩阵（机制 → neobot/neotrix 落点， evidence = ds-bot/README 全文）

| Pattern（上游机制） | NeoTrix 落点（已验证） | 判定 |
|---|---|---|
| Main Bot（Chief）：首启即建；管群+增删 Bot；你问它，它替你搭（`update_bot/update_group`） | neobot `nt_handoff`/`nt_routine` + `nt_memory`（文件列举已验；rakazo 耐久律已吸收） | 强化（同问题域，机制各自实现） |
| 群聊 admin 默认应答、按需拉成员；`@` 直达；`+` 引用别聊；成员每群独立隐藏 Session（群不读私聊）；无话则 `[PASS]` | neobot `nt_channel_*`（telegram/wecom/serve/dispatch 文件在列）+ `nt_handoff` 帧语义（`nt_policy::Actor::Handoff` 已读） | 强化；`[PASS]` 显式弃权信号可作轮次协议参考（R17） |
| Capabilities 共享库：按 Bot 挂接、下一条消息生效；本地 MCP 命令需审批；使用中仅你/Main Bot 可改删 | neobot `nt_capability_hub/registry/market` + `nt_policy` fail-closed 网关（已读：先写 audit 再执行，deny 优先，R9 三计数器） | 强化；"使用中锁定变更"语义与我方单调收紧同构 |
| Usage：按时间/Bot/模型三维 token（无 log 调用在流时计数；tokens only, no cost） | neobot `nt_budget` + `nt_policy::policy_decision_counts`（R9：零拦截的门即纯成本） | 强化；"无日志调用流时计数"是对账完整性要点（R17） |
| 记忆 Markdown（AgentMemoryRepo 格式，一行一条 + `[source; added]`）；双 scope（Bot + team，主 Bot/群 admin 可写 team）；尺寸硬顶（300/4000/16000/40 topics，超限失败并告知腾挪）；`journal.jsonl` 全变更；删 Bot 进 `archive/`；密钥类拒绝落忆；"记忆是数据不是指令" | neotrix `book_to_skill` + experience-tree；尺寸硬顶思想 ≈ NTS-F03 记忆层纪律（label+limit+overflow playbook） | 强化；尺寸硬顶数字仅作对照（其栈其量级），不照抄 |
| Condense 协议： steward 在 check 线（`checkRatio`×可用窗）做一次小模型判定 → 未完则原地 checkpoint（handoff 摘要 + 用户原文逐字）/ 已完则 handoff note 另起 part；无标记；旧 parts 进 FTS5；`recall`/`read_own_chat`；压缩时机对标（opencode/goose/pi/Gemini CLI 何时 condense、handoff note 放什么——README 致谢节明示出处链） | neotrix `nt_neocode_compact`（nt-neocode-rules）+ `nt_neocode_migrate`（会话导入） | 强化；"压缩时机与 handoff note 内容清单"值得对照 nt_neocode_compact（R17，需开码） |
| Secrets：卡片申请（Bot 不见值）；`DSH_SECRET_<NAME>` 环境注入；保存前/送模型前全量 masking（`[secret:<NAME>]`）；600 模式原子写；精确拷贝才遮（编码/拆分可绕 → 明示不授信）；LAN 明文警告；群聊无卡片 | neotrix `keyvault` + `key_encryption` + NTS-C09/NTS-E07（检索内容永不可信） | 强化；"masking 只防精确拷贝"的诚实边界声明值得引用 |
| 工作区 jail：DSH 数据目录拒绝；越界写需审批；云元数据地址拒绝（`169.254.x`）；本地 MCP 需批 | neotrix shield `workspace-jail` + box 元数据 forbid（本批已吸） | 强化（第三方佐证 jail+元数据拒绝的必要性） |
| 单写锁 `state.lock`（先到者可写，后到只读跟随，主退后接管）；双 DSH 数据分离（不同 `DSH_HOME` 即两团队） | 并发纪律对照（本仓共享工作树/共享 index 教训） | 方法论佐证，无代码缺口 |

## §3 接线裁决

**落账 + 强化记录，0 本会话代码改动。** neobot 该问题域已有活模块（本轮读验：`nt_policy` fail-closed 网关 + R9 计数器；
历史吸收：`nt_effect_key` + 耐久律）；DS-Bot 的增量是同域异实现，强行移植 = 制造第二套 Bot 运行时
（平行适配器，NTS-B10 禁止）。差异点记 R17（`[PASS]` 弃权信号、无日志调用计数、condense 时机对照表），
走后续迭代。

*落账 2026-10-15 UTC。只改 .md。*

## 证据

- 源：`docs/architecture/absorption/ABSORPTION-2026-10-15-DEEPSEEK-BOT.md:17`（许可根据实读判定，独立社区项目非官方）
- 落点：`crates/neotrix-neobot/src/nt_policy.rs:1`（fail-closed 网关，文件存在）
- 落点：`crates/neotrix-neobot/src/nt_budget.rs:1`（三维 token 计数，文件存在）
- 落点：`crates/neotrix-neobot/src/nt_capability_hub.rs:1`（capabilities 共享库，文件存在）
- 参考 https://github.com/NeoTrix/neotrix 仓库 `crates/neotrix-neobot`

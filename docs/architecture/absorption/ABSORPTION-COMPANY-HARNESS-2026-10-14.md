# 吸收台账 — Company Harness（组织级 Agent 基础设施）2026-10-14

> 入参：用户粘贴的技术简报（无 URL）。来源标注：Kylon 等产品落地参考、
> Codila 基于 Karpathy"第三代 LLM UI/UX"观点整理的 PDF、2026 年中共识
> "Agent = Model + Harness"。**只取设计，不取码**（无源仓库可取；许可 N/A）。
> 接地方法：每机制先 `grep` 本仓构造点，有活调用点才判强化（R-P10/D16）。

## 0. 信号初筛

| 字段 | 值 |
|---|---|
| 主张 | 把 Agent 从私人聊天标签升级为组织内持久、异步、可共享队友；模型是推理引擎，可用性由 harness 工程层决定 |
| 六层 | Context / Tools·Connections / Access·Permissions / Memory / Approval / Outputs |
| 机制 | 持久异步、共享房间 Rooms、身份角色@mention、零复制粘贴、模型无关 |
| 共识 | 同一模型不同 harness 可差 70+ 分；目标自动化约 95% 日常流程 |

## 1. 化为已有（机制｜NeoTrix 落点 file:line｜判定＋消费者）

| # | 简报机制 | 本仓落点（实测构造点） | 判定 |
|---|---|---|---|
| 1 | Context 组织共享输入 | `SharedMind`（并行子任务实时发现＋重叠去重，`nt_crystal_smelter` 并行分发在用）＋ serve 工具 `memory_recall/workspace_read`＋KB | 强化。零粘贴已是 serve agent 工具表语义 |
| 2 | Tools 读写业务系统 | `nt_mcp_bridge`（manifest/指纹/漂移审计）＋ `UnifiedModelPool`（registry 登记什么跑什么） | 强化。"3000+ 应用"属对方生态规模，本仓取"清单＋漂移审计"机制 |
| 3 | Access 按 Agent 粒度授权 | `ToolPermissionSet`＋`_PermissionInspector`（`tool_inspection_stack`）＋ `AgentProjection.mcp_permissions` | 强化。"像给员工分权限"与本仓实现同构 |
| 4 | Memory 持久可共享可审计 | `CrystalCore` 落盘（五代轮转）＋ cocoons 跨会话茧＋ `handoff` 委托契约表（含 attempts/验收） | 强化。"非聊天滚动记录"正是 Episode/Solution 结构化形态 |
| 5 | Approval 出站闸门 | `ApprovalEngine`（`l6_meta/nt_approval.rs:272`，消费者 `nt_tui_app`＋`nt_shield_enforcer`＋Bops 审计直出）＋ `NtHumanChannel` 批准语义 | 强化。⚠️ 同名第二套 `l6_meta/evolution/nt_act_human_approval.rs`（pending_approvals）疑似重复——**待裁决，不碰**（他域，需 owner 读两边调用点，R-SCAN） |
| 6 | Outputs 落入日常系统可接力 | `follow_ups`＋本窗 `NtRefluxQueue`（内需清单下轮优先消费，正是"输出→下一棒"机制） | 强化（本窗新建，已有生产消费者 `run_once`） |
| 7 | Rooms 人＋多 Agent 同线程接力 | 部分：`nt_store_convos`（convo＋messages 四列）＋ handoff 契约＋routine daemon。**缺**显式 Room 实体（成员/Agent 身份/@mention 语义） | 缺口→design-only。挂载点已指明（convos 表）；无消费者需求时不硬接（2026-10-09 教训） |
| 8 | 身份与角色（名字/职责/独立记忆与连接） | `AgentProjection`（id/capabilities/status/skills/permissions；**无 display name**，目录以 id 为名） | 缺口（微）→design-only。同上，无消费者不加字段 |
| 9 | 持久异步（后台运行不依赖聊天窗） | `run_routine_daemon`＋`DaemonGuard`（单实例）＋`DaemonState/health`（`nt_routine.rs:180-329`） | 强化 |
| 10 | 模型无关（统一接入异构 Agent） | `UnifiedModelPool::from_registry_sources`＋`model_sources_from_registry`（ntcode 同口径） | 强化。"不选模型选 harness"与本仓 registry 语义一致 |
| 11 | 零复制粘贴（直读邮件文件历史） | 同 #1 工具对＋`pending-absorb` 会话经验直入晶体 | 强化 |

## 2. 落账

- 码改：**零**（11 项中 9 项活机制全覆盖，2 项缺口均无消费者；按 2026-10-09
  "已建成但无消费者宁记 design-only" 纪律，不制造新零读点）。
- 记录真伪：来源为用户粘贴简报（非开库取码），许可 N/A；`#5` 的重复嫌疑与
  `#7/#8` 的缺口均写明位置与复核路径，未谎报覆盖度。
- 后续触发器：Room/display-name 若出现真实消费者（如 neobot 多成员 channel
  需求），以本台账 `#7/#8` 为立案依据，按 R-P79 同会话接线。


## 证据

- 参考 https://raw.githubusercontent.com/neo-trixs/NeoTrix/main/LICENSE
- 参考 https://github.com/neo-trixs/NeoTrix

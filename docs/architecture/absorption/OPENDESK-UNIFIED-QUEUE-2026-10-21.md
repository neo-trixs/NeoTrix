# OPENDESK-UNIFIED-QUEUE-2026-10-21 —— 把「统一待办队列」熔炼进贸易产品

> **来源**：<https://github.com/useopendesk/opendesk>
> **许可**：Apache-2.0。
> 实测路径：`raw.githubusercontent.com/useopendesk/opendesk/main/LICENSE` 返回 Apache License
> Version 2.0 全文；GitHub API 的 `license.spdx_id` 同为 `Apache-2.0`。**两条路径一致**，
> 故按 NTS-B10 B10.4「记录真实性是唯一硬停」记为真。
> **快照**：GitHub API 实取 —— `default_branch=main`、`language=Go`、`stargazers_count=423`、
> `updated_at=2026-10-20T22:48:39Z`。
> **方法**：NTS-B10 URL-only 熔炼模式 —— 零 clone（raw/API 取源，未 clone、未拷贝），
> 先定公理再推演，只熔炼进既有出口节点；逐字代码不取。
> **落点仓**：`nt-trade`（独立仓；产品侧 ADR-0001 把它从本仓切出）⇒ **本次落地在产品仓，
> 不在本仓代码树**；本仓只留记录（本文 + SIM-69 + 蓝图 D-13 一行）。

## 一句话

OpenDesk 是 **Go 写的开源工单台**（FreeDesk 的 Go 实现，不是那个 Laravel 版）：把邮件、
聊天、帮助中心的来件收进**一个共享收件箱**，每张工单带状态、优先级、负责人、团队、
标签与响应时限。

## 三条公理（先立公理，再推演）

| 公理 | 内容 | 落到哪 | 违反后果 |
|---|---|---|---|
| **单队列公理** | 分散在四个列表里的待办，等于没有待办：人只处理他看得见的队列 | 产品的 `GET /v1/queue` | 操作员仍要开四个页面 ⇒ 待办继续积压 |
| **建议与状态机同源公理** | 队列里的「下一步」必须由记录**自己的状态机**导出，不能由界面拼 | 领域层 `next_steps`（`credit_steps` / `shipment_steps` / `contract_steps` / `inquiry_steps`） | 队列建议了记录会拒绝的动作 ⇒ 操作员照做即报错，队列反而变成噪音源 |
| **时限随记录公理** | 时限只能来自记录自带的日期（信用证到期日、合同有效期、出运 ETA），不能是拍脑袋的 SLA | `QueueItem.due_at` | 队列出现假截止日 ⇒ 操作员按假时限排产，比没有时限更坏 |

## 机制 → 落点映射

| 源机制 | 机制要点（实读） | 落点 | 判定 + 消费者（R-P79） |
|---|---|---|---|
| **共享收件箱** | 邮件/聊天/帮助中心的来件合并成一个列表，按状态与优先级排序 | `trade-store::Store::queue()` + `GET /v1/queue` | **强化**：产品原有四类列表（信用证/出运/合同/询盘）合并成一个队列。消费者 = E2E `the_queue_gathers_what_is_waiting`（已跑）+ 演练脚本（已跑）。控制台队列页**本轮未接**（见 §待办） |
| **工单的「下一步」由状态推导** | 工单页显示当前该做什么 | 领域层 `next_steps`（31 测试） | **强化**：该节点本轮之前已存在，OpenDesk 佐证「建议与状态机同源」这条设计（不是新造适配器） |
| **优先级与 SLA 时限** | 每张工单带优先级与响应时限 | `QueueItem.urgency`（沿用既有 `StepUrgency`：now/soon/normal）+ `due_at` | **强化（部分）**：优先级沿用产品既有枚举；**不引入 SLA 数字** —— 记录里存了 `sla_hours` 但读它的地方为零，不发没有依据的数 |
| **每次变更落一条事件** | 工单的每次变更都写一条事件 | 产品的哈希链审计（既有） | **强化**：产品已有更强的篡改可见链（链校验），不需要第二个事件流 |
| **团队/角色/标签** | 工单分派给团队或角色，可打标签 | 产品的「角色 × 能力」矩阵 + 作用域（既有） | **强化**：已有更严的模型（令牌作用域可收窄但不可超角色） |
| **知识库文章 / 聊天挂件 / 模型分诊 / 工单合并** | 自带文档站、web widget、AI 分诊、合并重复工单 | **不取** | 无对应需求；且各自要产品现在拿不到的依赖（crates.io 不可达：无法加新 crate） |

⇒ **判定：强化（6 条中 5 条落在既有节点，1 条不取），零新模块、零平行适配器** ——
符合 NTS-B10 B10.2「熔炼到已有节点」。

## 同会话落地（R-P79：导出不等于接入）

| 文件 | 改动 | 状态 |
|---|---|---|
| `nt-trade/crates/trade-store/src/lib.rs` | `Store::queue()`（四类记录求并集）+ `QueueItem` 类型 | 已提交前工作树，见产品仓提交 |
| `nt-trade/crates/trade-api/src/routes.rs` | `GET /v1/queue`（带 `limit`，默认 50，上限 200） | 同上 |
| `nt-trade/crates/trade-api/assets/openapi.yaml` | `/v1/queue` 契约 + `QueueItem` schema | 同上（`scripts/check-openapi.py` 绿：104 paths 合法 YAML） |
| `nt-trade/crates/trade-api/tests/api_e2e.rs` | `the_queue_gathers_what_is_waiting`：信用证与合同同现队列、每条带下一步、呈递后离开队列 | 通过 |
| 变异探针 AF | 把信用证从队列里摘掉 ⇒ 该 E2E **变红** ⇒ 断言真的咬住了东西 | 探针已还原 |

## 记录真伪（B10.4 唯一硬停）

- 许可：Apache-2.0（raw 与 API 两路一致，见上）⇒ 记录与现实相符。
- 归属：只取**设计**（队列形状、建议来源、时限来源），**未取逐字代码**；实现是按产品既有
  类型重写的 Rust，与源项目无代码对应。
- 源项目身份：FreeDesk 的 Go 实现（README 自称 "The open-source helpdesk"）。

## 待办（如实记录，不假装已做）

- 控制台尚未接 `/v1/queue`（队列只走 API；控制台的实体页仍是各自一张表）。
- 信用证流程定义（`docs/templates/letter-of-credit-flow.json`）**尚未绑定**工作流运行时 ——
  目前只有询盘流会 raise workflow 事件；信用证实例仍靠手工 `POST /v1/workflows/{id}/instances`。
- SLA 数字未发（`sla_hours` 字段存在但无读点）⇒ 不发没有依据的数。

## 边界声明

本仓（NeoTrix）**代码零改动** —— 落点在独立仓 `nt-trade`（产品侧 ADR-0001 切出）。
本仓留三处记录：本文、SIM-69、蓝图 D-13 索引一行。

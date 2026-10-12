# NeoBot 架构补齐：任务状态机 + 停止语义 + 缺失的 subject

> 立于 2026-10-10。来源：lorca（egoist/lorca，Rust AI teammate 桌面应用）
> 取其 `docs/architecture/tasks.md` + `stopping.md` 的**设计判断**，⛔ 不是抄实现。
> 状态：**规格文档** —— 后端正在重构，供重构采纳；⛔ 本轮不写 Rust 代码。

---

## 0. 为什么是 lorca（而不是之前的 10 个）

之前的吸收（OpenGhost/openmuse/openbot/douchat/DSH 系）全是 **UI 层**。
lorca 给的是 **agent 运行时架构** —— 任务、停止、交接、预算、例行，
恰好是 neobot 后端最薄的地方。两批吸收互补，不重叠。

⛔ 许可：本轮只取**设计判断**（状态名、语义规则、文档纪律），
⛔ 不复制其 Rust 实现。判断不受许可限制，实现才受。

---

## 1. 任务状态机：我方缺的三块

### 1.1 现状对照

| lorca | neobot | 差距 |
|---|---|---|
| `queued` | `Pending` | 同形 ✅ |
| `working` | `Running` | 同形 ✅ |
| `blocked`（**必须带 reason**） | `Failed`（reason 可空） | ⛔ 失败可以没理由 —— 复盘时不知道为什么败 |
| `awaiting_review` | **无** | ⛔ 做完直接 `Done`，没有"待验收"一站 |
| `completed`（**必须带 result + 至少一条 evidence**） | `Done`（无强制） | ⛔ 完成可以没产出、没证据 |
| `cancelled`（**必须带 reason**） | `Cancelled`（reason 可空） | 同上 |
| — | `OutcomeUnknown`（外部副作用无法判定，等人工裁决） | ⭐ 我方**多**的一块，lorca 没有 —— **保留** |

### 1.2 规格（供重构采纳，不追旧数据）

1. **新增 `awaiting_review` 状态**：`Done` 之前必须经过它。
   `Done` 的写入条件 = 有 `result` + ≥1 条 `evidence` 引用。
   ⛔ 不迁移旧数据 —— 旧 `Done` 保持 `Done`（迁移会改写历史，不诚实）。
2. **`Failed` / `Cancelled` 写入时必须带 `reason`**（非空）。
   ⛔ 空理由的失败等于没记录 —— 下次同样条件还会再败一次。
3. **保留 `OutcomeUnknown`**：这是 lorca 没有但我们有的诚实状态，
   ⛔ 不得为"对齐 lorca"而删。

### 1.3 证据引用（lal `TaskEvidence` 的简化版）

lorca 的证据是五类 typed 引用（message/file/url/output/review）。
我方最小可用子集（⛔ 不一次上全套）：

| Kind | 引用字段 | 说明 |
|---|---|---|
| `message` | `chat_id` + `message_id` | 聊天里的哪条证明了 |
| `file` | `path` + 说明 | 哪个文件是产出 |

⛔ 证据存**引用**，不存字节 —— 附件走现有文件存储。

---

## 2. 停止语义：我方完全没有文档

### 2.1 现状

我方有 `neobot_stop_all`（全局急停）+ `neobot_run_cancel(convoId)`（按会话），
但**没有任何文档说明「停到底停了什么、没停什么、多久能停完」**。
用户点停止后：模型调用停了吗？工具调用呢？后台起的服务呢？
⛔ 全是未知 —— 未知等于"可能还在跑"，用户只能 kill 进程。

### 2.2 规格（取自 lorca `stopping.md` 的判断）

1. **15 秒 grace**：工具调用收到取消令牌后 15 秒还没返回 ⇒ 切断等待，
   回执写"可能已部分执行且可能还在跑"。
   ⛔ **必须如实说**「可能还在跑」—— 说"已停止"就是撒谎。
2. **后台命令存活**：用户明确起在后台的（server/watcher）**不停**，
   但必须给一条 notice 点名（"还在后台跑：Serve the docs"）。
   ⛔ 停了不该停的和没停该停的一样坏。
3. **Send 打断同律**：用户新消息进来，当前步骤按停止同等处理。
4. **必须文档化「什么还在跑」**：后台命令、已切断但可能存活的调用、
   离线 Runner 的轮次（重连后才读到取消）—— 列出来，而不是让用户猜。

---

## 3. 缺失的 subject（按价值排序，供后续补）

| # | Subject | lorca 有 | 我方 | 说明 |
|---|---|---|---|---|
| 1 | **Handoff**（ durable 委托契约） | ✅ | ✅ **2026-10-12 已实现** | `nt_handoff.rs` + `nt_store_handoff.rs`：契约（`acceptance_criteria` 必填）+ attempts + hop≤8 循环守卫 + sticky 取消 + **重启恢复（claimed-未完成 ⇒ 记失败退回排队，永不自动重跑，接在 `cmd_run` 启动路径）**。规格见下 §6 |
| 2 | **Review queue**（版本绑定的审批） | ✅ | ✅ **2026-10-12 已实现（队列面）** | **实测修正**：原文「有审批面板但无版本绑定」不实 —— `nt_panel` 早有 `candidate_set_version` + 过期即拒。真相是**零生产消费方 + 零持久化**。本轮补 `review_queue` 表 + `nt_review.rs`，`decide_review` **复用 `validate_answer`**（不造第二套版本语义），过期记 expired 且不接受。⛔ agent 侧自动入队触发器未接（候选从哪来无定论，需产品裁决） |
| 3 | **Routines**（定时任务） | ✅ | ✅ **2026-10-12 部分补齐** | **实测修正**：原文「有表无调度器」已陈旧 —— `fire_routine`/`sweep_routines`/`cmd_routine_sweep` 早已存在；本轮补上**常驻守护循环**（`neobot routine daemon`：自有实例守卫 + 15min 兜底轮询 + 连续失败降级退出）。**仍缺**：UI 侧触发/展示（Lorca 侧已有等价面） |
| 4 | **Budgets**（轮次/任务限额） | ✅ | ⛔ 无 | 无限额 = 失控的账单。`write_budget` 有（写字节），`nt_store_quota` 有 token/cost 配额，但**轮次/任务数**无限额 |
| 5 | **Attention**（协调者简报） | ✅ | ⛔ 无 | 多任务时的待办/阻塞/承诺汇总。单人场景优先级低 |

---

## 4. 文档纪律（取自 lorca 最值钱的一条）

lorca 的 `ARCHITECTURE.md` 是**索引**（16 KiB 封顶），每个 subject 一篇
**短文档**（24 KiB 封顶），CI 检查（`bun run check:docs`）：
尺寸超了红、subject 没在索引里红、链接/锚点断了红。

⛔ 对照我方：`docs/architecture/` 有 100+ 文件，无索引、无尺寸约束、
无链接检查 —— **写得越多烂得越快**（已有实证：`3f4b1d25` 删树后
`NEOBOT-UI-ARCHITECTURE` 整段过期没人发现）。

规格（⛔ 先立规矩再补文档，否则越补越烂）：
1. 新建 `docs/architecture/README.md` 作**唯一索引**（先读它）。
2. 新增 subject 文档超过 24 KiB 必须拆。
3. 加一道 `check-doc-links` 门（断链即红）—— 已有 `check-doc-drift`，
   在它旁边加不断链检查即可，⛔ 不另起新门。

---

## 5. 本轮**没做**的（诚实登记）

> ⚠️ **2026-10-12 勘误**：本节理由里的「与我方单体 Tauri 结构不同」**已失效** ——
> 同日 `d006aff7d` 退役 Tauri 前端，产品线切到独立仓 `/Users/neo/neobot`（Lorca）。
> 正确理由应为「与我方 Rust 宿主 + 独立产品线的结构不同」。
> 详见 `NTH-DSH-RECONCILIATION-2026-10-12.md` §3（NTH ↔ Lorca 关系定性）。

| 没做 | 为什么 |
|---|---|
| 改 `TaskStatus` 枚举加 `awaiting_review` | 后端重构中，⛔ 不碰 Rust。规格先行，代码等重构 |
| 实现 handoff / routines 调度 / budgets | 同上，都是后端活。⛔ 规格文档就是交付物 —— **（2026-10-12：handoff 已按本文 §6 规格落地，见 §3 第 1 行）** |
| 抄 lorca 的 Rust 实现 | ⛔ 只取设计判断。且它的三进程模型（App/CLI/Relay）与我方结构不同，**实现抄不过来** |
| 动 UI | 本轮是架构文档轮，⛔ UI 改动零 |

---

## 6. Handoff 规格（取自 lorca `handoffs.md` 的判断）

### 6.1 是什么（一句话）

一次** durable 的委托** = 契约 + 多次 attempts + 报告 + 恢复规则。
⛔ 不是"发条消息让别的 bot 干活" —— 消息丢了就没了，契约丢了能恢复、
能查询、能取消、能续做。

### 6.2 契约字段（最小集，⛔ 不一次上 lorca 全套）

| 字段 | 说明 | 为什么必须 |
|---|---|---|
| `handoff_id` | 稳定 id（`handoff-<UUID>`） | 查询/取消/续做全靠它寻址 |
| `origin_job_id` | 发起轮次的 job | **Stop 要能顺着它找过去**（见 §2） |
| `task_id` | 可选，关联父任务 | 报告可直接进任务证据 |
| `expected_output` + `acceptance_criteria` | 期望产出 + 验收标准 | ⛔ 没有验收标准，请求方无法判断"做完了没" |
| `hop` 计数 + 上限（8） | 防委托循环 | ⛔ A 委托 B、B 委托 A，无上限就死循环烧 token |

### 6.3 投递状态（⛔ 描述的是"接纳"，不是"执行"）

`queued_local`（本机排队）/ `waiting_for_runner`（对方离线）/
`running` / `finished`。⛔ "已接纳" ≠ "在跑" ——
把两者混成一个"发送中"状态，用户永远不知道卡在哪一截。

### 6.4 报告（四态 + 证据）

`completed` / `failed` / `blocked` / `cancelled`，带一两句 summary +
任务证据形状的引用。⛔ 规则：
- 完成是**接收方的 claim**，请求方要按验收标准**再验一遍**才能结父任务
- 取消是 sticky 记录，**赢过并发的完成**（同时到达算取消）
- 续做（follow-up）带上次的 job id 比对 —— **过期检查不能覆盖新进展**

### 6.5 重启恢复（⛔ 最关键的一条）

上次进程被杀时 claimed-but-未完成的 attempt ⇒ 记为失败
（"重启时被中断" + 中断证据），** effects 留给人工检查**，
必须**显式**开一次新的 follow-up 才能继续。
⛔⛔ **永不自动重跑** —— 自动重跑会把"可能已执行一半"的副作用再执行一遍。

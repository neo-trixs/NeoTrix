# 新特性实施计划（lorca 吸收 → 落地）

> 制定于 2026-10-10。输入：`NEOBOT-RUNTIME-ARCH-2026-10-10.md` 的规格。
> ⛔ 前提（用户已确认）：后端正在重构整合 ——
>   **P0/P1 只动文档与前端，所有 Rust 改动排在 P2（重构合并后）**。
>   本计划中凡标 `[Rust]` 的，现在只做规格 + 单测骨架，不合入主干。

---

## 0. 总览与依赖图

```
P0 文档地基（无代码依赖，可立即做）
 └─→ P1 前端就绪（依赖 P0 的契约名冻结）
       └─→ P2 后端实现（等重构合并后；依赖 P0+P1 的接口冻结）
             └─→ P3 联调门（依赖 P2 落地）
```

| 阶段 | 内容 | 产出 | 驗收 |
|---|---|---|---|
| P0 | 文档索引 + 断链门 + 本计划 | `README.md` 索引，`check-doc-links` 绿 | 见 §1 |
| P1 | 前端：停止语义文案、任务 sheet 状态位、handoff/routines/budgets 空态 | UI 就绪，后端缺席时显示诚实空态 | 见 §2 |
| P2 | 后端：状态机 + 停止 grace + handoff + routines 调度 + budgets | Rust 实现 + 单测 | 见 §3 |
| P3 | 联调门：端到端断言 | 新门 3 道 | 见 §4 |

---

## P0 文档地基（本轮做，不依赖任何人）

### P0-1 架构索引 `docs/architecture/README.md`
- 内容：唯一入口，按域列出所有 subject 文档（一行一句）。
- 约束：新增 subject 文档必须先登记到索引（⛔ 未登记的文档视为不存在）。
- 验收：`ls docs/architecture/*.md` 的每个文件都在索引里出现。

### P0-2 断链门 `check-doc-links`
- 在现有 `check-doc-drift` 旁边加不断链检查（⛔ 不另起新门）。
- 验收：故意断一条链接，门红；修好，门绿（两次都实测）。

### P0-3 契约名冻结（供 P1/P2 对齐）
以下名字**冻结**，P1 前端与 P2 后端都按此对，⛔ 不许各起一套：
- 任务状态：`queued/working/blocked/awaiting_review/completed/cancelled`
  （映射到现有 `Pending/Running/Failed/*/Done/Cancelled`，见 §3.1 映射表）
- 停止回执三态：`Signalled/NothingToStop/Stopped`（已存在，对齐命名）
- Handoff 字段：`handoff_id/origin_job_id/task_id/expected_output/acceptance_criteria`
- 证据 kind：`message/file`（最小集，其余后加）

---

## P1 前端就绪（本轮做，只碰 `apps/neobot-desktop/neobot-ui/`）

原则：**后端缺席时显示诚实空态，⛔ 不造假数据、不静默失败**。
每个面板三态：`loading` / `ready` / `failed-or-missing`（缺席与失败**同一句话术**，
因为用户分不清"后端没这个命令"和"命令报错了" —— 分得清的是我们，不是他）。

### P1-1 停止语义文案（对应规格 §2）
- 位置：作曲区停止键 + 轨迹页（已有 `TraceBody` 折叠处）。
- 内容：
  - 停止后回执必须写"**可能已部分执行且可能还在跑**"（⛔ 不许写"已停止"）。
  - 后台命令存活时必须点名（"还在后台跑：Serve the docs"）。
- 文件：`src/main.ts`（停止回执渲染处）、`src/styles.css`（回执样式）。
- 验收：新门 `neobot-check-stop-copy`（P3）：回执文本含"可能"字样；
  无后台命令时**不显示**点名行（⛔ 空点名比没有更坏）。

### P1-2 任务 sheet 状态位（对应规格 §1）
- 现状：任务卡只显示标题/状态（`taskNodeHtml`）。
- 加：`blocked/failed` 显示 reason 行；`done` 显示 result 摘要行；
  `awaiting_review` 显示"待验收"徽（⛔ 后端没这个状态时**不显示**，
  不要前端硬编一个假状态 —— 状态是后端的事实，前端只呈现）。
- 文件：`src/main.ts`（任务卡渲染）。
- 验收：reason/result 为空时**不渲染空行**（⛔ 空行等于撒谎说"有但没显示"）。

### P1-3 Handoff/Routines/Budgets 空态（对应规格 §6/缺失表）
- 位置：侧栏新增三入口（任务/例行/预算），或归入现有面板 ——
  **以不破坏现有布局为准**，入口可以小（一个行项即可）。
- 内容：统一空态句式 —— "**还没有 X**。后端重构落地后在这里管理。"
  ⛔ 不许写"即将上线"（那是承诺）；⛔ 不许画假数据示例。
- 文件：`src/main.ts`（侧栏）、`src/styles.css`。
- 验收：三入口都可点，点开都是诚实空态；后端命令落地后**同一入口**
  自动出现真实内容（⛔ 不另建新入口 —— 入口漂移等于换皮）。

### P1-4 证据引用展示（对应规格 §1.3 最小集）
- 任务卡下加一行证据引用（`message` → "某会话某条"；`file` → 路径）。
  ⛔ 只展示，不做跳转（跳转要解析器，后加）。
- 文件：`src/main.ts`（任务卡）。
- 验收：无证据的任务**不显示**该行（⛔ 不显示"暂无证据" ——
  那会让用户以为"证据功能坏了"，其实是"这条任务没附"）。

---

## P2 后端实现（等重构合并后，按序做）

⛔ 顺序不可乱：P2-1 → P2-2 → P2-3 → P2-4，每步独立可测可合。

### P2-1 任务状态机硬化 `[Rust]`
- 文件：`crates/neotrix-neobot/src/nt_types.rs`（`TaskStatus` 加 `AwaitingReview`），
  `nt_store_tasks.rs`（写入约束）。
- 规则：
  - `Failed/Cancelled` 写入时 `reason` 非空（⛔ 空理由直接 Err，不落库）。
  - `Done` 写入时 `result` 非空 + ≥1 条 evidence（同上）。
  - 新增 `AwaitingReview`；`Done` 只能从它转过去（⛔ 不追旧数据）。
  - **保留 `OutcomeUnknown`**（⛔ 不得为对齐删）。
- 单测：每条规则一个用例（含"空理由被拒""无证据的 Done 被拒"）。
- 验收：`cargo test -p neotrix-neobot --lib task` 全绿。

### P2-2 停止 grace + 语义 `[Rust]`
- 文件：`nt_channel_dispatch.rs`（`signal_stop_all` / `signal_run_cancel` 周边）。
- 规则：
  - 工具调用收取消令牌后 15 秒未返 ⇒ 切断等待，回执写
    "可能已部分执行且可能还在跑"（常量 `STOP_GRACE = 15s`，⛔ 不许散落字面量）。
  - 后台命令（server/watcher 标记的）**不随停**，但回执点名。
  - 新消息打断当前步骤 ⟺ 停止同律。
- 单测：mock 一个 20 秒不返回的工具调用，断言 15 秒左右切断且回执含"可能"。
- 验收：P1-1 的前端文案与此处回执**逐字对齐**（⛔ 两边各写一套必漂）。

### P2-3 Handoff 最小实现 `[Rust]`
- 新表 `handoffs`（字段见规格 §6.2，不多不少）。
- 命令（先只做 4 个，⛔ follow_up/cancel 后加）：`create/get/list/report`。
- 规则：取消 sticky 赢并发完成；重启后 claimed-but-中断记失败**不自动重跑**。
- 单测：并发完成+取消竞态、重启恢复、hop 上限。
- 验收：P1-3 的 handoff 入口自动出现真实内容。

### P2-4 Routines 调度 + Budgets `[Rust]`
- Routines：`nt_store_routines.rs` 有表，补调度器（tick + 错过 runs 补偿）+ 最小 UI（沿用 P1-3 入口）。
- Budgets：轮次/任务计数限额（写字节限额已有，不管）。超限停轮并记 `blocked`（理由=限额名）。
- ⛔ 两者都是"有了表没逻辑"的状态，**先补逻辑再补 UI**（⛔ 反过来会做出空壳面板）。

---

## P3 联调门（P2 每步落地后加，不超前）

| 门 | 断言 | 触发条件 |
|---|---|---|
| `neobot-check-stop-copy` | 停止回执含"可能"；无后台命令时无点名行 | P2-2 合并后 |
| `neobot-check-task-guard` | 空 reason 的 Failed/Cancelled 被拒；无证据的 Done 被拒 | P2-1 合并后 |
| `neobot-check-handoff-roundtrip` | 建→查→报告→取消全链路；重启不自动重跑（mock 杀进程） | P2-3 合并后 |

⛔ P3 的门**不许**在 P2 之前建 —— 对着不存在的后端写门，
只能写出 mock 门（测的是自己的 mock，不是产品）。

---

## 附：不做清单（本计划明确排除）

| 不做 | 为什么 |
|---|---|
| 三进程拆分（App/CLI/Relay） | lorca 的结构，我方是单体 Tauri。⛔ 架构移植比重写还贵，且当前无多设备需求 |
| 加密 relay / 密钥体系 | 无多设备同步需求时就是过度工程 |
| Review queue 版本绑定 | 排在 handoff 之后（依赖 handoff 的 report 机制） |
| Attention 简报 | 单人场景优先级低 |
| 抄 lorca Rust 实现 | 只取设计判断；且数据模型（SQLite 加密 blob vs 我方明文库）根本不同，抄不过来 |
| UI 大改 | 本计划 UI 只做 P1 四项（文案/状态位/空态/证据行），⛔ 不动布局 |

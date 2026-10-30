# 吸收批次：后端代码补齐（2026-10-12 · Handoff 首落地）

> 规则正典：`docs/standards/NEOTRIX-STD-1.0.md` NTS-B10（B10.1 URL-only 入参 / B10.2 熔炼化为已有 /
> B10.3 前置门降级为分流 / **B10.4 记录真伪是唯一硬停**）。操作面：`plugins/skills/external-absorption`。
>
> **本批定位**：用户指令「OpenGhost/openmuse/openbot/douchat/DSH 系 吸收**后端代码**，完善补齐
> neobot 后端最薄的地方」。五个缺口按 `NEOBOT-RUNTIME-ARCH-2026-10-10.md` §3 的价值排序执行，
> **本记录只覆盖第 1 项（Handoff）**，其余四项见 §5。

## §0 许可裁决（B10.4：raw 实读为准，⛔ 匿名 API 分类不作数）

| 仓 | raw `LICENSE` 实读 | 后端代码可否熔炼 |
|---|---|---|
| `dsh-tauri/deepseek-harness-desktop` | **MIT**（含 `src-tauri/` Rust 后端） | ✅ 可 |
| `dataelement/dsh-desktop` / `dsh-market` / `DSH-better-sidebar` | MIT | ✅ 可 |
| `CopilotKit/openmuse` | MIT | ✅ 可 |
| `ANDRETRIPOL/OpenGhost` | **代码 MIT**（agent engine / tools / rendering）；名称·logo·动画·视觉设计**保留所有权利且禁商用** | ✅ 代码可，⛔ 视觉不搬 |
| `nightly-labs/openbot` | **PolyForm Noncommercial 1.0.0** | ⚠️ **仅非商用** —— 用户 2026-10-12 确认本项目为非商用个人项目；⛔ 未来商用前必须移除/替换本批引入的 NC 代码 |
| `thinkany-ai/douchat` | **AGPL-3.0** | ⛔ **不取代码**（copyleft 传染），只取设计判断 |
| `hikariming/dshfind` | `LICENSE` **404 = 无许可** | ⛔ 不取代码 |

> ⭐ **本记录推翻旧记录**：`docs/notes/rea-dogfood-neobot-recon-2026-10-11.md` §0 按匿名 API 把
> `openbot`/`OpenGhost`/`douchat` 记为「无许可」。raw 实读证明三者**各有许可文件**，
> API 的 `NOASSERTION` 只表示「GitHub 无法自动分类」。**API 分类不作数**（AGENTS 早已记此坑）。

## §1 熔炼映射（B10.2：化为已有）

| 缺口 | 来源 | 取什么 | 落到哪 | 状态 |
|---|---|---|---|---|
| **Handoff**（持久委托） | **lorca `handoffs.md` 的设计判断**（已由 `NEOBOT-RUNTIME-ARCH §6` 吸收为规格） | 契约字段 / 投递四态 / 报告四态 / hop 循环守卫 / sticky 取消 / **重启恢复永不自动重跑** | `crates/neotrix-neobot/src/nt_handoff.rs` + `nt_store/nt_store_handoff.rs` | ✅ 已落地 |
| **Handoff 的运行期监督模式** | **DSH `src-tauri/src/service/scheduler/mod.rs`（MIT，已读原文）** | 「自有进程守卫 `has_owned_process()` + 事件驱动为主 + 有界兜底轮询 + 状态对账（丢进程即回退 Stopped）」 | 体现在 Handoff 的「认领 ⇒ running」「恢复 ⇒ 退回 queued」状态对账；⛔ **未**引入 DSH 的轮询循环（我方本地优先，无常驻进程） | ✅ 模式熔炼 |

⛔ **未复制任何外部代码行**（B10.2 熔炼语义，不同构语言/架构直接搬即制造零读点代码）。
本批落地为**本仓原生 Rust 实现**，出处以模块头注释 + 本记录双重标注。

## §2 落地明细（Handoff）

| 面 | 内容 |
|---|---|
| 契约 | `handoffs` 表：`expected_output` 与 `acceptance_criteria` **均必填**（缺验收标准 ⇒ 请求方无法判断「做完了没」）· `hop`/`hop_max=8` 防委托循环 |
| 投递态 | `queued_local` / `waiting_for_runner` / `running` / `finished` —— ⛔ 描述**接纳**不是「发送中」 |
| 报告四态 | `completed` / `failed` / `blocked` / `cancelled` + summary + evidence_ref |
| ⭐ 重启恢复 | `recover_interrupted_handoffs`：`finished_at=0` 且委托非终态 ⇒ 记 `failed`（固定摘要 + 中断证据）并**退回 `queued_local`**；⛔⛔ **永不自动重跑**。**接在 `cmd_run` 启动路径**（不接启动路径的恢复规则等于没有规则） |
| sticky 取消 | `HandoffReport::sticks_over`：取消赢过并发的完成 |
| 有界 | `MAX_OPEN_HANDOFFS=64` / `MAX_ATTEMPTS_PER_HANDOFF=16` / 契约 4000 字 / 摘要 2000 字 |
| 生产接线（R-P79） | CLI `neobot handoff add/list/show/fire/follow-up/cancel`（6 子命令）+ `cmd_run` 启动恢复 + `Actor::Handoff` 审计身份 |
| 测试 | 12 测试，含 **3 处变异钉子**（取消赢完成 / 恢复不静默完成 / 恢复退回排队） |

## §3 验证（实测）

| 项 | 结果 |
|---|---|
| `cargo check -p neotrix-neobot --all-targets` | RC 0 |
| `cargo test -p neotrix-neobot --lib` | **788 passed / 0 failed / 1 ignored**（+12） |
| `nt_lock_audit.py crates/neotrix-neobot/src` | 可疑 **0** |
| `check_tool_entrypoints.py` | ⚠️ FAIL，但**归因他窗**：`nt_gateway/mod.rs::turn_handler`（mtime 09:37、`M` 状态）不在本批文件内；本批新增的 `cmd_handoff_fire` 未出现在失败清单 ⇒ 自带装载点被门认可 |
| `check-doc-claims.sh` | FAIL 4 处，**全为既有**（`FOLLOWUP-TASKS-2026-09-09` 的 trade/genoffice 零消费者断言），与本批无关 |

## §4 连带勘误（本批改代码 ⇒ 陈旧记录必须改，R-SCAN-3）

- `NEOBOT-RUNTIME-ARCH-2026-10-10.md` §3 第 1 行：「Handoff ⛔ 无 / 我方完全没有这个概念」→ **已实现**。
- 同表第 3 行：「Routines ⛔ 无（有表无调度器）」→ **实测修正**：`fire_routine`/`sweep_routines`/`cmd_routine_sweep` 均已存在，真缺口是**无守护循环** + 无 DSH 式健康对账。
- 同文 §5 的「单体 Tauri 结构」前提**失效**（`d006aff7d` 同日退役 Tauri）⇒ 加勘误横幅。

## §5 剩余四缺口（未做，按价值序，供下一窗口）

> ⚠️ **2026-10-12 更新**：第 2 项（Routines 守护循环）本轮已落地，见 §5.1。

| # | 缺口 | 实测基线（2026-10-12） | 建议落点 |
|---|---|---|---|
| 2 | ~~Routines 守护循环~~ | ✅ **本轮完成**（§5.1） | — |
| 3 | ~~Review queue 版本绑定~~ | ✅ **本轮完成**（§5.2） | — |
| 4 | ~~Budgets 轮次/任务限额~~ | ✅ **本轮完成**（§5.3；⛔ CLI 提交暂缓，见该节） | — |
| 5 | ~~Attention 协调者简报~~ | ✅ **本轮完成**（§7；⛔ CLI 同 §5.3 暂缓） | — |

### §5.1 Routines 守护循环（本轮落地）

**为何要做**：`sweep_routines` 此前**只由 CLI 手动触发** ⇒ 到期例行在没人手点时永远不跑。

**熔炼来源**：DSH `src-tauri/src/service/scheduler/mod.rs`（MIT，已读原文）三条模式 ——
自有实例守卫（`has_owned_process`）/ 有界兜底轮询 / 健康对账（丢进程即回退）。

| 面 | 内容 |
|---|---|
| 守卫 | `DaemonGuard` pidfile（`data_dir/routine-daemon.pid`）；活 pid 拒第二实例；**死 pid 视为陈旧可抢占**（SIGTERM/SIGKILL 下 `Drop` 不执行，实测残留 pidfile） |
| 循环 | `run_routine_daemon`（自由函数）→ `routine_daemon_tick` 单轮可测 → 超过连续失败上限退出并留 last_error |
| 健康对账 | 空闲轮（due=0）**不清零**失败计数（首版写成 `due==0 \|\| all_ok ⇒ 0`，实测会把引擎故障永久掩盖成 Ok）；连续失败达 `DAEMON_FAIL_LIMIT=3` 即降级退出 |
| 有界 | 轮询下限 15min（同例行地板）；失败上限 3 |
| 生产接线 | `neobot routine daemon --engine --poll-secs`（自带插件装载点） |
| 测试 | 9 测试；**2 处变异钉子均实测 bite**（空闲清零 ⇒ 1 red；守卫不拒重入 ⇒ 1 red） |

**实测冒烟（非断言）**：`routine add` → `daemon` 跑 8s → 会话出现 `routine:daily`（`tasks=1`）、
任务 `[done] attempts=1` ⇒ **真 fire 过**；第二个 daemon 成功抢占陈旧 pidfile。

**⛔ 踩坑留档（门规约）**：`check_tool_entrypoints.py` 的调用边正则**排除接收者前缀调用**
（`self.tick(..)` / `daemon.run_forever(..)` 不可见）⇒ 方法链上的跑轮点反向链为空 ⇒ 门必报。
⇒ **新增跑轮面一律用自由函数**（与既有 `fire_routine`/`sweep_routines` 同规约），
状态用显式参数（`&mut DaemonState`）传递。

### §5.2 Review queue 版本绑定（本轮落地）
**实测修正**：原文「我方有审批面板但无版本绑定」**不准确** —— `nt_panel` 早有版本绑定
（`candidate_set_version` + `validate_answer` 过期即拒）。真问题有两个，都是本轮修掉的：

1. **导出 ≠ 调用（R-P79 违规）**：`validate_answer` **零生产消费方**，调用点全在 nt_panel
   自己的测试里；`Registry` 还是**纯内存**（进程重启即丢）。
2. **零持久化**：全仓无审批表 ⇒ 队列重启即失。

| 面 | 内容 |
|---|---|
| 持久化 | `review_queue` 表（id/thread/panel/kind/version/options_json/state/answer_*/decided_at） |
| 领域面 | `nt_review.rs`：`enqueue_panel` / `pending_reviews` / `decide_review` / `expire_thread_reviews` |
| ⭐ 版本绑定接线 | `decide_review` 落终态前**复用 `validate_answer`**（⛔ 不造第二套版本语义）：版本对不上 ⇒ 记 `expired` 且**不**接受选择 |
| 决策终态 | approved / rejected / expired；⛔ 重复裁决被拒（`decisions are final`） |
| 有界 | 待批 ≤64 · 候选 JSON ≤8000 字 · `version=0` 拒（0 = 未发布） |
| 生产接线 | `neobot review add/list/decide/expire` |
| 测试 | 12 测试（store 5 + domain 7）；**变异钉子实测 bite**：去掉版本比对 ⇒ 3 red |

**实测冒烟（非断言）**：`review add --version 3` ⇒ pending；`review decide --version 2`
⇒ `STALE — you saw version 2, current is 3 ⇒ rejected (not accepted)`；队列清空。

**✅ 裁决（本轮关闭，不留悬项）**：**agent 侧自动入队触发器 = 不做**。

- 理由：`NeedsClarification` 由**引擎**返回而非本仓产生，「澄清轮的候选从哪来」无定论；
  自动入队等于**发明语义 + 造零读点**（本窗口已用同一理由拒接 DS Bot 的 Chief 编排）。
- 现状不是缺口：审批队列的**生产面**（`neobot review add/list/decide/expire` + 落库 +
  版本绑定强制）已在 `2660941df` 入库；缺的是「谁触发」，那是**产品决策**不是代码缺口。
- **解冻条件**（满足任一即重新开工）：① `TurnStatus::NeedsClarification` 有了**本仓可产出的
  来源**（如工具显式请求澄清）；② 出现「人离开后仍需排队等人批」的实测场景；
  ③ 主人/产品明确「澄清候选由引擎给出」。⛔ 在此之前**不许**自动入队。

### §5.3 Budgets 轮次/任务限额（本轮落地）

**实测基线**（原文「⛔ 无」不准确，但缺口是真的）：

- `max_steps` 只管**单轮内的步数**（1..=32），且是**配置常量**不是限额；
- `write_budget` 只管**字节**；`quota_limits` 只管 **provider token/cost**；
- ⛔ `run_local_turn` 每轮 `Uuid::new_v4()` **新建任务、`attempts: 1`** ⇒
  **全仓无任何跨轮次累计计数** —— 「一个会话跑 5000 轮」无人拦。

| 面 | 内容 |
|---|---|
| 计数点 | `convo_budgets` 表（max_turns/turns_used/max_tasks/tasks_used） |
| 准入闸 | `nt_budget::admit_turn`：**先判后消费** —— 被拦下的轮次**不消耗额度** |
| 接线 | 装在 `nt_agent` **建任务的唯一收敛点**（所有 turn 入口都过它）；超限 ⇒ `TurnStatus::Blocked` + 中文原因 |
| fail-closed | 预算存储读不出来（表被删）⇒ 同样拒；⛔ 绝不「查不到就放行」 |
| 有界 | 默认 200 轮/会话 · 500 任务/会话；硬上限 10000/50000（⛔「不限」不是合法配置） |
| 测试 | 19 测试（store 4 + 领域 15），含 **生产路径**两条：① 限额 1 轮时第 2 轮真被拦 ② 预算表被删时真被拦 |
| ⛔ 变异取证 | 过程中发现**「fail-open 无人钉」**：把「读失败就放行」的分支改掉，18 测试全绿 ⇒ 补了 `production_gate_fails_closed_when_budget_store_errors` 才钉住 |

**⛔ 提交暂缓一项**：`bin/neobot.rs` 的 budget CLI 与他窗**未完成的 `readiness` 接线在同一文件**
（他窗 `nt_assembly_audit.rs` 当时编译红：`E0599 contains` / `E0277 Display`）⇒ 整文件提交会
把**引用未入库符号**的 hunk 一起带进去 = 重演 `f4bfa1444` 断链。故 CLI 暂缓入库，
预算模块本身（`nt_budget`/`nt_store_budget`/闸接线/文档）先提交。

## §6 DS Bot 取源复评（2026-10-12 补上「源码未逐文件读」的欠账）

**仓**：`FeiZhuLulu/DeepSeek-Bot`（DSH 插件，把 DSH 变成多 bot）· **Apache-2.0**（906★，JS，
2026-10-12 push）· ⛔ **有 `NOTICE`** ⇒ 真搬代码须附 NOTICE + 保留版权头。

`ABSORPTION-NEOBOT-ECOSYSTEM-2026-10-08` 把它标为「代码可熔炼（**思想级，源码未逐文件读**）」。
本轮**逐字读了** `src/host/groups.js`（444 行）与 `src/host/permissions.js`（全读）。

### 6.1 三条可吸的判据（→ 缺口 5 的实现依据）

| 判据 | 上游原文/常量 | 对位我方缺口 |
|---|---|---|
| **有序发言，一次一个** | `group_relay`：*"Deliver … to the Bots in this group chat, **one at a time**, and collect their replies"*；`ROOM_TURNS_EACH=2` / `ROOM_ADMIN_TURNS_EACH=4` / `ROOM_ADMIN_EXTRA_TURNS=4` | 缺口 5 Attention 的**发言调度 + 逐人有界次数**（与缺口 4 会话级预算互补：那是总量，这是**每参与者**） |
| **显式沉默退出 `[PASS]`** | `isPass`：*"[PASS] to stay silent when you have nothing new to add or the message is for someone else"*；状态 `passed` | 我方**零** pass 语义 —— 协调者现在只能靠超时猜「谁没事可说」 |
| **参与者状态即简报** | `slotLabel` 六态：`speaking`/`posted`/`passed`/`missed (no answer)`/`failed (could not answer: error)`/`left (left the group)` | 缺口 5 的**简报数据形状**：`missed` 与 `failed` 分开 —— 「没答」与「答错」不可混同 |

### 6.2 对我方已有面无增量（不吸）

- **seq 游标 + `seen[memberId]` 增量可见**（*"arrived since that member last looked"*）：我方
  `read_marks` 表已同型，**机制不缺、缺的是消费语义**。
- **环形日志 `ROOM_LOG_MAX=60` + 首见/增量/更早三档视窗**：我方 `nt_tool_evidence` 同型，**已自足**。

### 6.3 三条明确否定（⛔ 不吸，理由留档）

1. **主 bot / Chief 编排**（*"manages the other bots and the group chats … very high rights"*）：
   neobot 实测**无多 bot、无 participants 概念**（单人单机产品）⇒ 现在吸 = **造零读点**。
   本日已用同一理由拒绝过 review queue 的自动入队触发器。
2. **`memory.js` 76KB**：看着诱人，但我方已有 MEMORY.md + experience_tree，
   **未逐行对比 ⇒ 不下结论**，不凭体量推荐。
3. **`permissions.js` 授权范围判据**（*"Auto review applies to one Session only and cannot be a
   Bot's permission"*）：值得记，但我方 review 是**一次性**裁决，**当前不构成缺口**；
   若将来批准要跨轮次复用，必须补「授权范围」这一维 —— 记为备查。

### 6.4 前四项不返工

DS Bot 在 **handoff / routines / review / budgets** 四项上**没有比我方已落地实现更强的东西**
（`e0bfd132a`/`83517d280`/`cf22edb01f`/`43e129672` 已入库并有门），⛔ 不返工。

## §7 Attention 协调者简报（本轮落地 · 五缺口收官）

**实测基线**：neobot 有 `tasks`/`routines`/`handoffs`/`review_queue` 四张表，
但**没有任何一处把它们汇成「现在该看谁」** —— 每张表各自为政，人得自己轮询四个地方。

**熔炼**（Apache-2.0，只取设计判断，未搬代码行）：DS Bot `groups.js` 三条判据（§6.1）。

| 面 | 内容 |
|---|---|
| 跨任务简报 | `nt_attention::brief`：汇总 review 待批 / handoff 在途 / **被中断** / 例行到期 |
| ⭐ 状态区分 | `missed`（没答）与 `failed`（答错）不可混同 ⇒ 我方 `HandoffInterrupted` 独立成类且**优先级最高**（副作用可能已执行一半） |
| 显式沉默 | `PASS_MARKER="[PASS]"` + `is_pass`：**整段等于**才算（文本里出现不算，防模型随口写被当真） |
| 注意力帧 | `frame_attention` 显式声明「没轮到你时回 [PASS]」+ 每人额度（参与者 2 次 / 协调者 4 次，对齐 `ROOM_TURNS_EACH`/`ROOM_ADMIN_TURNS_EACH`） |
| all-clear | 全空时 `render_brief` **显式写一行** all-clear ⇒ 「空」与「都好了」可分开，不靠省略表达 |
| 有界 | 简报 ≤50 条 |
| 生产接线 | `cmd_run` 启动期打印（有东西才打，不刷屏） |
| 测试 | 10 测试；**2 处变异钉子实测 bite**（pass 放宽 ⇒ 1 red；去 priority 排序 ⇒ 1 red） |

**⛔ 取证留档（本次最重要的一条）**：第二处变异最初**测不出来** —— 排序测试用的 review id 是
`r1`，字母序恰好排在 `handoff-<uuid>` 之后，于是「按 subject 排」与「按 priority 排」
**给出同样的顺序**，测试是**因为运气**绿的。改成 `a-review`（字母序在 handoff 之前）后，
去掉 priority 排序立刻见红。
**⇒ 「变异没 bite」的第一嫌疑永远是：测试用例的输入恰好让错误实现也能对。**

**五缺口收官状态**：handoff `e0bfd132a` · routines 守护 `83517d280` · review queue
`cf22edb01f` · budgets `43e129672` · attention（本批）。⛔ 两处 CLI 子命令
（budget/attention 的命令面）仍暂缓，原因见 §5.3（与他窗未完成 hunk 同文件）。


## 证据

- 落点：docs/standards/NEOTRIX-STD-1.0.md:1
- 落点：docs/notes/rea-dogfood-neobot-recon-2026-10-11.md:1
- 落点：crates/neotrix-neobot/src/nt_handoff.rs:1
- 参考 https://github.com/neo-trixs/NeoTrix

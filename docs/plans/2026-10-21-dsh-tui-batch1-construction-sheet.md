# DSH-TUI 交互能力续取：批次 1 施工单（2026-10-21）

status: plan
date: 2026-10-21
owner: neo（子窗：只读取证 + 施工单；**未改任何 `.rs`、未跑 cargo、未提交**）

> **性质**：施工单（可直接照做的步骤 + 判据 + 变异证据）。
> 上游只读副本：`/private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/dsh/interaction.en.md`（924 行，sha256 `72089b7b…f803fc`）。
> 清单来源：`docs/plans/2026-10-21-dsh-tui-interaction-checklist.md`（§5 批次 1，5 条纯规则）。
> 纪律：AGENTS.md「Always-On Core Rules」（R-P79 导出≠接入、R-P16 编辑后重读、R-SCAN 告警先证伪、否定断言用无截断枚举）。

---

## 问题

批次 1 的 5 条纯规则在清单里都标「判据可覆盖（纯函数 ⇒ 单测自证）」，但清单只写了「落点 + 量级」，**没写生产消费者**。
按仓内硬前置（R-P79 + `NEOCODE-MATURITY-REFRESH-2026-10-20.md` §3.2.1 的 F9 零消费普查口径），纯函数单出会变成**零消费 `pub` 项** ⇒ 不叫接完。
本次只读取证的结论：**5 条里只有 3 条今天就有真实生产臂可接**，另 2 条（#134、#196/199/200/202）**仓内没有对应的交互面**，必须与宿主接线同批做，否则第一段必然产出零消费项。

## 目标

把批次 1 的 5 条写成**逐步可执行、每步带判据命令与变异证据**的施工单，并明确标出：
①每条的生产消费者（哪个文件哪个符号/哪个按键分支，file:line）；②哪些条**今天接不了**、为什么、要等谁；③两段式顺序（rules 纯函数段 → core 接线段）与第一段的零消费风险。

## 影响面

| 面 | 文件 | 本单是否要动 |
|---|---|---|
| 规则 crate | `crates/nt-neocode-rules/src/nt_neocode_held.rs` | 扩（#6） |
| 规则 crate | `crates/nt-neocode-rules/src/nt_neocode_gate.rs` | 扩（#134） |
| 规则 crate | `crates/nt-neocode-rules/src/nt_neocode_trajectory.rs` | 扩（#196/199/200/202，**建议推迟**） |
| 规则 crate | `crates/nt-neocode-rules/src/nt_neocode_sidepanel.rs` | 扩（#20） |
| 规则 crate | `crates/nt-neocode-rules/src/nt_neocode_ctrlc.rs` | **新建**（#16/#17） |
| 规则 crate | `crates/nt-neocode-rules/src/lib.rs` | 扩（登记新模块 + 再导出） |
| core | `neotrix-core/src/l1_action/nt_dialogue_tui.rs` | 扩（#6/#16/#17/#20 的按键臂） |
| core | `neotrix-core/src/l1_action/nt_tui_app.rs` | 扩（#134 的命令段渲染；#196/199/200/202 的轨迹场景，**建议推迟**） |
| core | `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/` | **本单不动**（见 §6.3 该目录当前有他窗未提交 WIP） |

## 约束

- `#![forbid(unsafe_code)]`（全仓）；生产段禁 `unwrap`/`expect`/`panic!`，错误用 `?`。
- 规则 crate 保持**零 I/O**（`nt-neocode-rules` 不依赖 `neotrix-core`）：本单所有新函数都是纯函数/纯状态机。
- ⛔ **不改 `.rs` 直到本单被采纳**；本次交付物只有本文件。
- 改 `.rs` 后必须重跑 `python3 plugins/scripts/ops/nt_lock_audit.py`（门记录不得沿用旧值）。
- 新门/新判据必须先证明自己会失败（变异探针），探针**不得在工作树里停留**。
- ⛔ 共享工作树：**同文件不要两个窗口并行改**；提交前 `find <file> -mmin -10` 确认无他窗在途改动。

## 未决问题

| # | 问题 | 影响 | 建议裁决人 |
|---|---|---|---|
| Q1 | #16 的「有选区 ⇒ 复制」与「清非空输入」**谁优先**？上游原文句序是「clear non-empty idle input; **while idle with a selection …, copy it**」，但选区必然意味着文本非空 ⇒ 按句序实现会吞掉选区 | 决定 `ctrl_c_step` 的优先级表与测试断言 | 执行者（按 §5.2 建议：选区优先，理由＝上游把选区条款加粗且要求「selection kept for editing」） |
| Q2 | #6 Alt+Up 取回时，编辑器**已有草稿**怎么办？上游 L14/L310 只说「pull back into the editor」；上游 #138 只对**点击**路径定义了「互换 + Ctrl+Z 换回」 | 决定 core 侧合并语义（替换 vs 互换） | 执行者（按 §4.2 建议：互换，与 #138 同律；替换会静默丢草稿） |
| Q3 | #16「空输入按两次退出」**有没有时间窗**？上游只写「press twice」，未给阈值（对比上游显式给数值的地方都给了） | 决定规则函数要不要时钟参数 | 执行者（按 §5.2 建议：计数器模型，不用时钟 ⇒ `apply_key` 无需加时间参数） |
| Q4 | `Ctrl+B` 三态化后，仓内自有的 `F2` 别名（`nt_dialogue_tui.rs:615`）是否也走三态？上游**没有 F2** | 决定 `F2` 臂改不改 | 执行者（按 §4.1 建议：同走三态，否则同一动作两套语义） |
| Q5 | #134 的生产消费者选哪个面？仓内**没有 `/` 命令补全覆盖层**（只有 `@` profile 覆盖层），候选是①把 TUI 帮助文案的命令段改成由 `UI_COMMANDS` 分组生成（真实可见面，但与上游「覆盖层」不是同一面）②等 `/` 覆盖层落地（上游同面，但要造 UI） | 决定 #134 是否本批可接 | 执行者（按 §2.3 建议：先落规则 + 闭包断言，消费者选①；②作为后续） |
| Q6 | #196/199/200/202 是否本批做？仓内**没有交互式轨迹场景**（`nt_tui_app.rs` 全文件 `trace`/`trajectory`/`轨迹` 命中数 = 0） | 决定该组是否推迟到批次 3 | 执行者（按 §3.3 建议：**推迟**；理由见该节「零消费实证」） |

---

## 需求与设计

### 0. 批次 1 的总体口径

**今天就能接（3 条）**：#6、#16/#17、#20 —— 它们的按键臂**今天就在仓里**，只是语义不对或缺失。
**今天接不了（2 条）**：#134（无覆盖层）、#196/199/200/202（无交互场景）。

**核心侧接线位置只有一个**：`neotrix-core/src/l1_action/nt_dialogue_tui.rs::apply_key_inner`（`:518`）。
`nt_tui_app.rs::app_key`（`:1773` 起）最终走 `app_key_tail`（`:1961`）→ `apply_key`（`:1967`）⇒ **改 `apply_key_inner` 一处，v1 回路与 v2 App 同时生效**。

---

### 1. #6 Alt+Up 取回最新一条未投递消息

#### 1.1 上游语义

上游 L14（快捷键表）：「`Alt/Option+Up` | Pull the latest undelivered message back into the editor」；
上游 L310（Message delivery semantics）：「`Alt/Option+Up` retrieves the latest one.」（对象＝L309「Undelivered messages appear above the editor」的保持消息）。

一句话：**把保持队列里最新的一条未投递消息取回编辑器**（从队列移除，不是复制）。

#### 1.2 仓内现状

| 项 | 位置 | 状态 |
|---|---|---|
| 保持队列结构 | `crates/nt-neocode-rules/src/nt_neocode_held.rs:34` `HeldQueue` | 已有 `hold`/`take_all`/`send_draft`/`take_all_with_draft`/`clear`（`:48`/`:64`/`:72`/`:77`/`:84`） |
| **缺的腿** | 同上 | **无「取回最新一条」**（`take_latest` 全仓命中数 = 0，见 §9） |
| core 侧队列状态 | `neotrix-core/src/l1_action/nt_dialogue_tui.rs:96` `pub held: Vec<String>` | 已有（用 `Vec<String>` 而非 `HeldQueue`，因为 `NtTuiState` 要进检查点 serde，`HeldQueue` 无 serde 派生 —— 见 `:90-93` 注释） |
| core 侧取队列 | `:339` `held_view()` / `:350` `drain_held()` | 已有（只读视图 / 排空全取） |
| **按键臂** | `:619` `(KeyCode::Up, _, _) =>` | **错位**：`alt` 位被 `_` 忽略 ⇒ **今天 Alt+Up 落进「历史回看」臂**（回上一条历史），不是取回保持消息 |

⇒ 现状 = 「队列语义齐全，缺一条取回动作；且 Alt+Up 键位被历史臂占用」。

#### 1.3 落点与签名草案

**扩现有** `crates/nt-neocode-rules/src/nt_neocode_held.rs`（不新建模块）：

```rust
/// 从队列尾部取走**最新一条**未投递消息（Alt+Up）。
///
/// 队列为空 ⇒ `None`（键无操作，不得凭空造一条）。
/// 取的是**尾部**（最新），不是头部（最旧）—— 上游 L310「retrieves the latest one」。
pub fn take_latest(messages: &mut Vec<String>) -> Option<String>;

impl HeldQueue {
    /// 同上（委托给自由函数，单一事实源）。
    pub fn take_latest(&mut self) -> Option<String>;
}
```

**为什么要有自由函数 + 方法两个入口**：`NtTuiState.held` 是 `Vec<String>`（serde 约束，`nt_dialogue_tui.rs:90-93`），
`HeldQueue` 本身进不了状态 ⇒ 生产代码**拿不到 `HeldQueue` 实例**。
若只加 `HeldQueue::take_latest` 方法，它在生产侧永远调不到（只剩测试引用）⇒ 这正是 R-P79 的坑。
故：**自由函数是实现**（生产可消费），**方法是薄委托**（保持 `HeldQueue` API 对称，与既有 `take_all`/`send_draft` 同形）。

#### 1.4 生产消费者

**唯一生产臂**：`neotrix-core/src/l1_action/nt_dialogue_tui.rs::apply_key_inner`，在 `:619` 的 `(KeyCode::Up, _, _)` 臂**之前**插入：

```rust
// Alt+Up：取回最新一条未投递消息（上游 L14/L310）。
// 必须在 `(KeyCode::Up, _, _)` 臂之前 —— 那条臂忽略 alt 位，
// 否则 Alt+Up 会被「历史回看」吃掉（今天就是这个错位）。
(KeyCode::Up, _, true) => {
    if let Some(m) = nt_neocode_rules::nt_neocode_held::take_latest(&mut state.held) {
        // 合并语义见 Q2（建议：有草稿则互换，见 §4.2）
        state.input = m;
        state.cursor = state.input_len_chars();
        state.hist_idx = None;
    }
    TuiKeyOutcome::Continue
}
```

**调用链**：`nt_tui_app.rs::app_key`（`:1773`）→ `app_key_tail`（`:1961`）→ `apply_key`（`:1967`）⇒ **v1 回路与 v2 App 同时生效**。

**第二消费者（防第二定义漂移）**：`nt_dialogue_tui.rs:3088` `test_held_queue_conformance` —— 现有模式：`HeldQueue` 的每个方法都在这个一致性测试里与 `state.held` 镜像对拍。`take_latest` 必须补进同一测试。

#### 1.5 判据

```bash
cargo test -p nt-neocode-rules nt_neocode_held        # 规则段
cargo test -p neotrix --lib nt_dialogue_tui          # core 接线段（含 Alt+Up 臂与一致性测试）
```

**规则段必测用例**（合成夹具，无外部依赖）：
1. `take_latest_pulls_the_newest`：队列 `["m1","m2","m3"]` ⇒ 返回 `"m3"`，队列剩 `["m1","m2"]`。
2. `take_latest_on_empty_is_none`：空队列 ⇒ `None`。
3. `take_latest_is_exactly_once`：连续两次 ⇒ 第二次 `None`（不复制）。

**core 段必测用例**：
4. `alt_up_takes_latest_held_into_editor`：`state.held = ["h1","h2"]` ⇒ `apply_key(Up, ALT)` 后 `state.input == "h2"` 且 `state.held == ["h1"]`。
5. `plain_up_still_recalls_history`：同状态下 `apply_key(Up, NONE)` ⇒ `state.input` 变成历史条目（**证明没有把普通 Up 语义改坏**）。

#### 1.6 变异证据

| 变异 | 必须见红的用例 |
|---|---|
| `take_latest` 里把 `messages.pop()` 换成 `messages.remove(0)` | `take_latest_pulls_the_newest`（拿最旧而非最新） |
| 去掉 `Option` 空判（空队列时 `unwrap_or_default` 返回 `""`） | `take_latest_on_empty_is_none` |
| 把 `pop` 换成 `clone`（不删） | `take_latest_is_exactly_once` + core 段 `alt_up_takes_latest_held_into_editor` |
| 把 core 的 `(KeyCode::Up, _, true)` 臂删掉 | core 段 `alt_up_takes_latest_held_into_editor` |

#### 1.7 量级与风险

**量级：S**（规则 +30 行；core +12 行）。

**风险 / 键位冲突**：
- ⛔ **Alt+Up 与历史回看冲突**：今天 `(KeyCode::Up, _, _)` 忽略 alt ⇒ Alt+Up = 历史上一条。插入新臂后 **Alt+Up 语义改变**（历史上一条 → 取回保持消息）。这是**上游要的**改变，但属行为变更 ⇒ 必须在 core 段用「普通 Up 不变」的用例兜住。
- ⛔ **vim 门不拦 Up**：`apply_key_vim`（`:1177`）只映射 Esc/Enter/Backspace/Ctrl+C/Char ⇒ `KeyCode::Up` 落 `None` 回落正常臂 ⇒ **vim 模式下 Alt+Up 也会走到新臂**（上游未规定 vim 下的 Alt+Up；按“统一语义”处理，不额外设门）。
- ⛔ **选区/草稿合并语义未定**（Q2）⇒ 先按 §4.2 建议实现，测试钉死。
- ⚠️ `HeldQueue` 方法侧仍只有测试引用（与既有 `take_all`/`send_draft` 同样形态）⇒ **自由函数才是生产真身**，方法侧不得被当成“已接入”的凭据。

---

### 2. #134 命令覆盖层按会话影响分组

#### 2.1 上游语义

上游 L307（Message delivery semantics 段）：「The completion overlay groups commands by their impact on the current conversation: the harmless ones stay on top in their normal style, while gated, interrupting, replacing or steering commands sink to the bottom in the theme's grey (`subtle`, no header row) — where they stay selectable.」
上游 L777（Slash commands 段）同义复述，且限定「**While a turn is running**」。

一句话：**运行中，覆盖层把「无害命令」留在顶部正常样式，把「有门 / 打断 / 替换 / steer」的命令沉到底部 subtle 样式（无标题行），且沉底后仍可选。**

#### 2.2 仓内现状

| 项 | 位置 | 状态 |
|---|---|---|
| 命令表（单一事实源） | `crates/nt-neocode-rules/src/nt_neocode_gate.rs:41` `UI_COMMANDS`（13 条） | 已有；TUI 侧 `nt_tui_app.rs:536` `SLASH_COMMANDS` **直接引用**它（2026-10-21 迁入，漂移已结构性消失） |
| 命令识别 | `:61` `is_command` / `:75` `is_skill_gesture` | 已有 |
| **缺的腿** | 同上 | **无任何「影响分级」概念**（`group_for_overlay`/`CmdImpact`/`impact_of` 全仓命中数 = 0，见 §9） |
| 覆盖层（宿主面） | `nt_dialogue_tui.rs:823` `refresh_completion` → `state.completion`；渲染 `nt_tui_app.rs:3233` `render_completion_app` | **只列 `@` profile**（`nt_dialogue_tui.rs:872` `invocable_profiles()`），**不列 `/` 命令** |
| `/` 命令补全面板 | — | **仓内不存在**（Enter 行首 `/` 直接分发：`nt_tui_app.rs:1947-1954` → `app_slash`） |

⇒ 现状 = 「有命令表、无影响分级；**上游说的那个覆盖层（`/` 命令补全覆盖层）仓内没有**」。

#### 2.3 落点与签名草案

**扩现有** `crates/nt-neocode-rules/src/nt_neocode_gate.rs`：

```rust
/// 命令对当前会话的影响分级（上游 L307 的四个维度 + 一个「无害」基准）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CmdImpact {
    /// 无害：只读/展示，不改当前会话。
    Harmless,
    /// 有门：需要显式确认才执行。
    Gated,
    /// 打断：会中断正在跑的 turn。
    Interrupting,
    /// 替换：会替换当前会话状态。
    Replacing,
    /// steer：改变本会话下一轮的去向。
    Steering,
}

/// 某命令的影响分级。
///
/// **未登记 ⇒ `None`**（fail-closed）：调用方**不得**把未登记命令当无害处理
/// （否则一条新命令默认沉底或默认置顶，都是静默改语义）。
pub fn impact_of(cmd: &str) -> Option<CmdImpact>;

/// 覆盖层排序：无害在前（正常样式），影响类沉底（subtle、无标题行）。
///
/// 组内保持输入序（稳定）；不改变候选集合，只改顺序。
pub fn group_for_overlay<'a>(cmds: &[&'a str]) -> Vec<(CmdImpact, &'a str)>;
```

**数据表**（与 `UI_COMMANDS` 同处一文件、紧邻，防两张表漂移）：

```rust
/// 命令影响登记表（`UI_COMMANDS` 的每一项**必须**在此登记）。
pub const CMD_IMPACTS: &[(&str, CmdImpact)] = &[ ... ];
```

**登记建议**（按上游四维 + 仓内 13 条命令的实际语义；这是**需要人确认的表**，不是可推导的）：
`/help` `/pool` `/skills` `/img` `/gallery` `/vim` `/checkpoint` ⇒ Harmless；
`/quit` `/exit` ⇒ Interrupting；`/clear` ⇒ Replacing；`/resume` ⇒ Replacing（仓内语义＝恢复并**替换**当前状态，见 `nt_tui_app.rs:3731` 帮助文案）；
`/model` ⇒ Steering（改下一轮路由）；`/btw` ⇒ Harmless（上游明写旁问**永不打断**主任务，见清单 #180）。

**闭包断言**（真判据，不靠肉眼）：`UI_COMMANDS` 与 `CMD_IMPACTS` 双向闭包（每条命令都有登记、没有孤儿登记），
否则 `impact_of` 返回 `None` ⇒ 门红。

#### 2.4 生产消费者

⚠️ **上游同面（`/` 命令覆盖层）仓内不存在** ⇒ 严格按 R-P79，**只落规则就是零消费**。
可选消费者（Q5）：

| 候选 | 面 | 真生产符号 | 评价 |
|---|---|---|---|
| ①（推荐） | TUI **帮助文案的命令段** | `nt_tui_app.rs:3723` `help_lines()`（生产函数，被 `:3736` `render_help_app` 消费） | 真实可见面、真实生产函数；把命令段改为**由 `UI_COMMANDS` 按影响分组生成**（无害在前、影响类沉底）⇒ 与上游「沉底」语义同形。**代价**：`help_lines()` 现返回 `[&'static str; 8]`，改为运行时生成需改返回类型，并同步改 `nt_tui_app.rs:3872` `test_help_covers_all_slash_variants` |
| ② | `/` 命令补全面板 | 不存在 | 与上游同面，但要**新造 UI**（补全面板 + 分组样式 + subtle 渲染）⇒ M~L，超出「纯规则」批次 |
| ③ | `dispatch_slash`（`:539`） | 存在但不是覆盖层 | 分组对分发无语义 ⇒ **不算消费者** |

⇒ **建议**：消费者选 ①。选 ① 时，`group_for_overlay` 的生产调用点 = `help_lines()` 内部按 `UI_COMMANDS` 生成命令段。

#### 2.5 判据

```bash
cargo test -p nt-neocode-rules nt_neocode_gate          # 规则段
cargo test -p neotrix --lib nt_tui_app                   # core 接线段（help_lines 段）
```

**规则段必测用例**：
1. `cmd_impact_table_is_closed_over_ui_commands`：`UI_COMMANDS` 每项在 `CMD_IMPACTS` 有登记，反向无孤儿。
2. `harmless_commands_stay_on_top`：混排输入 ⇒ `group_for_overlay` 输出里所有 `Harmless` 在所有影响类之前。
3. `grouping_preserves_input_order_within_group`：同组内顺序 == 输入顺序。
4. `unregistered_command_is_not_harmless`：`impact_of("/nope") == None`（fail-closed）。
5. `grouping_does_not_drop_or_add_candidates`：输出集合 == 输入集合（只重排）。

**core 段必测用例**：
6. `help_command_segment_lists_all_ui_commands`：帮助文案的命令段覆盖 `UI_COMMANDS` 全部 13 条（现有 `nt_tui_app.rs:3872` `test_help_covers_all_slash_variants` 同步改写）。

#### 2.6 变异证据

| 变异 | 必须见红的用例 |
|---|---|
| `group_for_overlay` 去掉「无害在前」分区（直接原样返回） | `harmless_commands_stay_on_top` |
| `group_for_overlay` 用 `sort_by_key(impact)` 破坏组内稳定序 | `grouping_preserves_input_order_within_group` |
| `impact_of` 的 `None` 回落改成 `Some(Harmless)` | `unregistered_command_is_not_harmless` |
| `CMD_IMPACTS` 删掉 `/model` 一行 | `cmd_impact_table_is_closed_over_ui_commands` |
| core：`help_lines()` 改回硬编码字符串 | `help_command_segment_lists_all_ui_commands` |

#### 2.7 量级与风险

**量级：S（规则）＋ M（core，`help_lines()` 改运行时生成 + 测试改写）**。

**风险**：
- ⚠️ **上游语义限定「运行中」**（L777「While a turn is running」），L307 的表述是通用描述。落地时若选 ①（帮助文案是**常驻**的）⇒ 「按影响分组」在帮助里恒定分组，**不是运行中才分组** ⇒ 这是**熔炼**（把「运行中才分组」的动态规则简化成「永远按影响分组」的静态顺序），须在文档里如实注记，**不得**声称与上游逐字等价。
- ⚠️ `CMD_IMPACTS` 是一张**人写的表** ⇒ 表本身会漂移 ⇒ 必须有第 1 条闭包断言（否则新命令默认落在 `None` ⇒ 静默不出现在帮助里）。
- ⚠️ 改 `help_lines()` 返回类型 ⇒ 影响 `render_help_app`（`:3736`）与现有名为 `test_help_covers_all_slash_variants` 的测试 ⇒ 属**用户可见文案变更**，须在交接里写明。

---

### 3. #196 / #199 / #200 / #202 轨迹场景补齐（`{}` / `g`·`G` / `Enter` / `Esc` 分层）

#### 3.1 上游语义

上游 L488-503「Trajectory scene (/trace / Ctrl+T)」键位表：

| 上游行 | 原文 | 对应清单编号 |
|---|---|---|
| L497 | 「`{` / `}` \| Jump to previous / next turn」 | #196 |
| L500 | 「`g` / `G` \| Jump to top / bottom」 | #199 |
| L501 | 「`Enter` \| Expand details; `j`/`k` page inside the details」 | #200 |
| L503 | 「`q` / `Esc` \| Exit; Esc is layered: fold details → clear query → close」 | #202 |

一句话：**轨迹全屏场景里补齐 turn 跳转、顶/底跳转、详情展开态、Esc 分层退出四组键位语义。**

#### 3.2 仓内现状（**零消费实证**）

| 项 | 位置 | 状态 |
|---|---|---|
| 轨迹纯模块 | `crates/nt-neocode-rules/src/nt_neocode_trajectory.rs` | 已有 `project`（`:102`）/ `prev_failed`（`:150`）/ `next_failed`（`:155`）/ `turn_bounds`（`:160`）/ `block_row_count`（`:172`） |
| **缺的腿** | 同上 | 无 `{}` 跳转、无顶/底、无展开态、无 Esc 分层（`prev_turn`/`next_turn`/`focus_step`/`TrajectoryScene`/`scene_key` 全仓命中数 = 0，见 §9） |
| **交互场景面** | `neotrix-core/src/l1_action/nt_tui_app.rs` | **不存在**：全文件 `trace` / `trajectory` / `轨迹` 三词命中数**均为 0**（`rg -c` 逐一实测，rc=1） |
| Ctrl+T 绑定 | `nt_dialogue_tui.rs:972` `Action::Trajectory` | **空占位**（注释原文：「trajectory：v1 无轨迹面板，占位不变」） |
| 唯一真消费面 | `neotrix-core/src/bin/nt_neocode.rs:1950` `trace_report` | **一次性报告渲染**（无光标、无按键交互）；它消费 `project`（`:2019`）/ `failed_indices`（`:2060`）/ `hotspots`/`sort_hotspots`（`:1988`）/`Query::parse`（`:1965`） |

**关键实证（否定断言，无截断枚举）**：`prev_failed` / `next_failed` / `turn_bounds` / `block_row_count` 这 4 个**既有**纯函数，
在 `crates/nt-neocode-rules/src/nt_neocode_trajectory.rs` 之外**只有** `lib.rs:193` 的再导出与 `nt_neocode_trace_query.rs:25` 的一句注释
⇒ **它们今天就没有真实调用点**（F9 口径下被 `lib.rs` 再导出掩盖了）。
⇒ 这是本组「纯规则单出会零消费」的**现成实证**，不是推测。

#### 3.3 结论（建议本组推迟）

⇒ **本组今天接不了**：轨迹场景这个交互面在仓内不存在，
只落 4 个纯函数会**新增 4~6 个零消费 `pub` 项**（F9 普查口径），与既有 4 个零消费项叠加。
⇒ **建议：#196/199/200/202 整条推迟到批次 3**（与「TUI 轨迹场景」同批做），批次 1 只做 #6、#134、#16/#17、#20 四条。

若决定本批做，则**必须**同批落地宿主面（量级升到 M/L）：
- `nt_dialogue_tui.rs:972` `Action::Trajectory` 臂从空占位改为「开轨迹场景」（需要新增场景状态字段，`#[serde(default)]` 兜旧检查点）；
- `nt_tui_app.rs` 新增轨迹场景渲染（全屏 ratatui，**不是第三渲染器**，是既有 App 的新视图）；
- 场景键位映射与 `Esc` 分层消费规则 crate 的纯函数。

#### 3.4 落点与签名草案（**推迟后**再落，此处先留档以便照做）

**扩现有** `crates/nt-neocode-rules/src/nt_neocode_trajectory.rs`：

```rust
/// 上一/下一个 turn 的首个行下标（`{` / `}`）。
/// 当前行所在 turn 之前/之后的**最近** turn；无 ⇒ `None`（不跳）。
pub fn prev_turn_idx(rows: &[TraceRow], idx: usize) -> Option<usize>;
pub fn next_turn_idx(rows: &[TraceRow], idx: usize) -> Option<usize>;

/// 顶行 / 底行下标（`g` / `G`）。
pub fn top_idx(rows: &[TraceRow]) -> Option<usize>;
pub fn bottom_idx(rows: &[TraceRow]) -> Option<usize>;

/// 场景键位 → 语义键（纯映射；不猜未列出的键）。
pub enum SceneKey { SwitchView, MoveUp, MoveDown, PageUp, PageDown,
                    PrevFailed, NextFailed, PrevTurn, NextTurn,
                    Query, CycleMode, Top, Bottom, Expand, PageDetails,
                    SortHotspot, Exit, Quit }
pub fn scene_key(code: KeyChar, ctrl: bool, alt: bool) -> Option<SceneKey>;

/// Esc 分层：折详情 → 清查询 → 关闭（L503）。
pub enum SceneExit { FoldDetails, ClearQuery, Close, None }
pub fn esc_scene_step(details_open: bool, query_active: bool) -> SceneExit;
```

⚠️ **命名冲突提醒**：`prev_turn` / `next_turn` 这两个名字仓内**已被占用**（`neotrix-core/src/l5_cognition/nt_mind/nt_game/world/combat/combat.rs:181` `pub fn next_turn`；`crates/neotrix-neobot/src/nt_agent.rs:6415` 测试名 `..._reaches_next_turn_seed`）。
按 AGENTS.md「同名 ≠ 同一符号」，本组**必须**用 `prev_turn_idx` / `next_turn_idx`（已在上文草案里避开）。

#### 3.5 判据（推迟后）

```bash
cargo test -p nt-neocode-rules nt_neocode_trajectory
cargo test -p neotrix --lib nt_tui_app        # 场景接线
```

**变异证据**：`next_turn_idx` 把「下一个 turn 的首行」误写成 `idx + 1` ⇒ `jump_next_turn_lands_on_turn_start` 红；
`esc_scene_step` 恒返回 `Close` ⇒ `esc_layers_fold_then_clear_then_close` 红；
`top_idx` 返回 `Some(0)` 而空表也返 `Some(0)` ⇒ `top_of_empty_is_none` 红。

#### 3.6 量级与风险

**量级：推迟后 S（规则）＋ M/L（宿主场景）**。
**风险**：**在场景存在之前落规则 ⇒ 零消费 pub 项增加 ⇒ F9 债务增长**（这正是本条被推迟的唯一理由）。

---

### 4. #20 `Ctrl+B` 侧栏三态焦点机

#### 4.1 上游语义

上游 L28：「`Ctrl+B` | Side panel, three states: closed → open and focus the right column; open with the chat focused → focus the right column; panel focused → close and return to the chat. Splits only under `fullscreen` at a content width of ≥93 columns; on narrow terminals and in inline mode the key does nothing」。

一句话：**`Ctrl+B` 在「侧栏关 → 侧栏开且聊天聚焦 → 侧栏开且面板聚焦」三态间推进；只有 fullscreen 且内容宽 ≥93 列才分栏，窄端/行内该键无操作。**

#### 4.2 仓内现状

| 项 | 位置 | 状态 |
|---|---|---|
| 几何（已吸） | `crates/nt-neocode-rules/src/nt_neocode_sidepanel.rs:43` `split`；常量 `SPLIT_MIN_COLS = 93`（`:21`）/ `CHAT_MIN_COLS`（`:24`）/ `PANEL_MIN_COLS`（`:27`） | 已有（93 列阈值 + zoom 几何） |
| **缺的腿** | 同上 | **无三态焦点机**（`focus_step` 全仓命中数 = 0） |
| core 侧状态 | `nt_dialogue_tui.rs:75` `pub show_sidebar: bool` | **只有布尔开关，没有「焦点在哪」的概念** ⇒ 三态无处安放 |
| core 侧动作臂 | `:976` `Action::SidePanel` ⇒ `state.show_sidebar = !state.show_sidebar`（**布尔翻转**）；`:615` `KeyCode::F(2)` ⇒ 同样翻转 | 已有臂，语义是「开关」不是「三态推进」 |
| core 侧几何消费 | `nt_tui_app.rs:3112` `sidebar_geom`（`:3113` 判 `show_sidebar`，`:3118` 调 `sidepanel_split`） | 已有；`split` 内部已含 93 列阈值 ⇒ 窄端自动 `None` |

⇒ 现状 = 「几何已吸、键位已绑，但只有开/关两态；上游的「聚焦右列 / 回聊天」两态没有承载体」。

#### 4.3 落点与签名草案

**扩现有** `crates/nt-neocode-rules/src/nt_neocode_sidepanel.rs`：

```rust
/// 侧栏焦点三态（上游 L28 的三个状态）。
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SideFocus {
    /// 侧栏关。
    #[default]
    Closed,
    /// 侧栏开、**聊天**聚焦。
    Chat,
    /// 侧栏开、**右列面板**聚焦。
    Panel,
}

/// 三态焦点机的一步。
///
/// - `Closed` → `Panel`（开并聚焦右列）
/// - `Chat`   → `Panel`（开且聊天聚焦 ⇒ 聚焦右列）
/// - `Panel`  → `Closed`（面板聚焦 ⇒ 关并回聊天）
///
/// `split_available`＝当前允许分栏（fullscreen 且内容宽 ≥93 列；
/// 判据仍归 `split()`，本函数只消费它的结论）。
/// **不可分栏 ⇒ `None`**（上游：narrow terminals and inline mode the key does nothing）。
pub fn focus_step(cur: SideFocus, split_available: bool) -> Option<SideFocus>;

/// 焦点态 ⇒ 侧栏是否可见（渲染层消费；`Closed` ⇒ 不分栏）。
pub fn is_open(f: SideFocus) -> bool;
```

#### 4.4 生产消费者

**唯一生产臂**：`nt_dialogue_tui.rs:976` `Action::SidePanel`（`Ctrl+B` 的默认绑定在 `nt_neocode_keymap.rs:225` `("ctrl+b", Action::SidePanel)`）。

改法：
1. `NtTuiState` 新增 `#[serde(default)] pub sidebar_focus: SideFocus`（**保留** `show_sidebar: bool` 字段以兼容旧检查点，见 §4.6 风险）。
2. `:976` 臂改为：`focus_step(state.sidebar_focus, split_available)` ⇒ 写回 `sidebar_focus`，并同步 `show_sidebar = is_open(new_focus)`。
3. `split_available` 由宿主给：仓内已有 `nt_tui_app.rs:3112` `sidebar_geom`（含 93 列判定）⇒ **需要一个「当前是否可分栏」的纯判据出口**（`split(total, divider, zoomed).is_some()`），`sidebar_geom` 目前把 `show_sidebar` 检查混在里面 ⇒ 建议把 `split_available` 抽成 `sidebar_geom` 之前的一次独立判定（不新增 I/O）。
4. `:615` `F2` 臂（仓内自有别名）—— 见 Q4：建议**同走三态**（否则同一动作两套语义）。

**渲染侧消费**：`nt_tui_app.rs:3112` `sidebar_geom` 继续消费 `show_sidebar`（⇒ `is_open` 的结果），不受影响。

#### 4.5 判据

```bash
cargo test -p nt-neocode-rules nt_neocode_sidepanel
cargo test -p neotrix --lib nt_dialogue_tui
cargo test -p neotrix --lib nt_tui_app
```

**规则段必测用例**：
1. `focus_cycle_closed_to_panel_to_closed`：`Closed → Panel → Closed`（面板聚焦时关并回聊天）。
2. `focus_from_chat_goes_to_panel`：`Chat → Panel`。
3. `focus_is_noop_when_split_unavailable`：`split_available = false` ⇒ 三态都返 `None`（窄端/行内键无操作）。
4. `focus_step_never_mutates_closed_into_chat`：从 `Closed` 一步**到不了** `Chat`（上游没有「开但焦点留在聊天」这一步）。
5. `is_open_matches_closed_only`：`is_open(Closed) == false`，另两态 `true`。

**core 段必测用例**：
6. `ctrl_b_advances_side_focus`：连按三次 ⇒ 焦点序列 `Panel → Closed → Panel`，且 `show_sidebar` 同步。
7. `ctrl_b_noop_on_narrow_terminal`：窄宽 ⇒ 焦点不变（`sidebar_geom` 返 `None`）。
8. `f2_alias_behaves_same_as_ctrl_b`（若 Q4 裁决为「同走三态」）。

#### 4.6 变异证据

| 变异 | 必须见红的用例 |
|---|---|
| `focus_step` 里 `Panel → Panel`（不关） | `focus_cycle_closed_to_panel_to_closed` |
| `focus_step` 里去掉 `split_available` 守卫 | `focus_is_noop_when_split_unavailable` + core 段 `ctrl_b_noop_on_narrow_terminal` |
| `Chat → Closed`（把「聚焦右列」写成「关闭」） | `focus_from_chat_goes_to_panel` |
| core：`:976` 臂改回 `!state.show_sidebar` | core 段 `ctrl_b_advances_side_focus` |

#### 4.7 量级与风险

**量级：S（规则）＋ M（core：`NtTuiState` 加字段 + 两个臂 + 几何判据出口）**。

**风险 / 语义冲突**：
- ⚠️ **检查点兼容**：`NtTuiState` 持久化在检查点里（`nt_dialogue_tui.rs:59` `#[derive(Serialize, Deserialize)]`；`:2683` 的旧 JSON 里就有 `"show_sidebar":false`）。
  ⇒ 新增 `sidebar_focus` 必须 `#[serde(default)]`；**且 `show_sidebar` 与 `sidebar_focus` 会出现双真源** ⇒ 必须定一个真源（建议：`sidebar_focus` 为真源，`show_sidebar` 降级为 `#[serde(default)]` 的兼容字段并在加载时归一），否则两字段可各自被写 ⇒ 状态机自相矛盾。**这是本条最大的风险。**
- ⚠️ **上游有「fullscreen / 行内模式」开关，本仓没有**（清单 #231 判「不可接」，真机格）⇒ 「仅 fullscreen 才分栏」这条在本仓**只能落地「≥93 列」半条**；行内模式那半条**接不了**（仓内无行内模式概念）⇒ 如实注记，**不得**声称等价。
- ⚠️ `F2` 别名（Q4）与 `Ctrl+B` 语义分叉风险。
- ⚠️ 与 `Alt+Z`（`nt_neocode_keymap.rs:226` `("alt+z", Action::ZoomPanel)` → `nt_dialogue_tui.rs:980` 翻转 `sidebar_zoomed`）**不冲突**（一个管焦点态、一个管缩放态）⇒ 但需确认缩放态在 `Closed` 时无意义（上游「Zoom the **active** side panel」）。

---

### 5. #16 / #17 `Ctrl+C` / `Ctrl+D` 四段阶梯

#### 5.1 上游语义

上游 L24：「`Ctrl+C` | Interrupt while working; press again while the interrupt is still settling to force-exit / clear non-empty idle input; **while idle with a selection in the prompt input, copy it to the clipboard (selection kept for editing)**; press twice on empty input to exit」
上游 L25：「`Ctrl+D` | Same ladder as `Ctrl+C`: interrupt while working (press again to force-exit if the interrupt stalls); press twice while idle to exit」。

一句话：**`Ctrl+C`/`Ctrl+D` 同一条阶梯：工作中打断 → 打断仍在落定时再按强制退出 → 空闲有选区则复制（保留选区）→ 空闲有非空输入则清空 → 空输入按两次退出。**

#### 5.2 仓内现状

| 项 | 位置 | 状态 |
|---|---|---|
| **缺的腿** | — | **四段阶梯整体未建模** |
| core 侧现状 | `nt_dialogue_tui.rs:596` `(KeyCode::Char('c'), true, _) \| (KeyCode::Char('d'), true, _) => TuiKeyOutcome::Finish` | **一刀切「结束本轮」**：不管在不在跑、不管输入空不空、不管有没有选区 ⇒ 与上游四段**全部不对** |
| Esc 阶梯（**同族已吸**） | `crates/nt-neocode-rules/src/nt_neocode_esc.rs:139` `esc_step`（10 级纯优先级，`:50` `EscAction`） | 已有 ⇒ **本条应与 `nt_neocode_esc` 同形同风格**（这也是清单把落点定成「`nt_neocode_esc` 旁新建」的原因） |
| Esc 阶梯的消费面 | `nt_dialogue_tui.rs:562`（Esc 臂，注释明写「与 `esc_step` 可达臂对齐」） | 已有 |
| 模态优先 | `nt_tui_app.rs:1793`（预览卡开时 `Ctrl+C` 关预览，不透传） | 已有 ⇒ 阶梯在模态之下，**天然满足上游「预览优先」** |
| vim 优先 | `nt_dialogue_tui.rs:543` vim 门 → `:1181` `(Char('c'), true, _) => VimKey::CtrlC`（上游 #86：NORMAL 态 Ctrl+C 清稿） | 已有 ⇒ **vim 门在阶梯之前**，新阶梯不得吞掉 vim 的 Ctrl+C |

⇒ 现状 = 「Esc 阶梯已吸（可抄范式），Ctrl+C/D 只有一刀切」。

#### 5.3 落点与签名草案

**新建** `crates/nt-neocode-rules/src/nt_neocode_ctrlc.rs`（输入簇 ⇒ 登记进 `crates/nt-neocode-rules/src/lib.rs:70-81` 的输入簇块 + `:124-140` 的再导出块）：

```rust
//! # nt_neocode_ctrlc —— Ctrl+C / Ctrl+D 四段阶梯（纯规则，输入簇）

/// 阶梯上下文（宿主投喂的当前状态快照）。
#[derive(Clone, Copy, Debug, Default)]
pub struct CtrlCContext {
    /// turn 正在跑。
    pub turn_running: bool,
    /// 打断请求**仍在落定**（尚未确认停稳）⇒ 再按一次 = 强制退出。
    pub interrupt_settling: bool,
    /// 编辑器里有选区（空闲）。
    pub input_selection: bool,
    /// 编辑器输入非空（空闲）。
    pub input_non_empty: bool,
    /// 空输入上连续按下的次数（**计数器模型**，见下方说明）。
    pub empty_presses: u8,
}

/// 一次 Ctrl+C/D **只产出一个**动作（阶梯的核心性质）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CtrlCAction {
    /// 打断正在跑的 turn。
    InterruptTurn,
    /// 打断仍在落定 ⇒ 强制退出。
    ForceExit,
    /// 空闲且有选区 ⇒ 复制选区到剪贴板（**保留选区**供继续编辑）。
    /// 真拷贝属真机（清单 #245 判「不可接」）；本函数只产**意图**。
    CopySelection,
    /// 空闲且输入非空 ⇒ 清输入。
    ClearInput,
    /// 空闲且空输入 ⇒ 第二次按 ⇒ 退出。
    Exit,
    /// 无动作。
    Noop,
}

/// 四段阶梯的一步（纯函数，无 I/O、无时钟）。
///
/// 优先级（自上而下，命中即停）：
/// 1. `turn_running && interrupt_settling` ⇒ `ForceExit`
/// 2. `turn_running` ⇒ `InterruptTurn`
/// 3. `input_selection` ⇒ `CopySelection`
/// 4. `input_non_empty` ⇒ `ClearInput`
/// 5. 空输入连按第二次 ⇒ `Exit`（计数器 ≥2）
/// 6. 否则 ⇒ `Noop`
pub fn ctrl_c_step(ctx: &CtrlCContext) -> CtrlCAction;
```

**为什么用计数器而不是时钟（Q3）**：
上游 L24 只写「press twice on empty input to exit」，**未给时间窗**（上游给了数值的地方都给了，如 93 列、1000 字符）。
⇒ 用**计数器**（`empty_presses`）表达「按两次」，规则函数**不需要时钟** ⇒
`nt_dialogue_tui.rs::apply_key`（`:512`，签名里**没有** `now_ms`）不必加参数 ⇒ core 改动最小、判据最纯。
⚠️ 与 `nt_neocode_esc.rs:42` `DOUBLE_ESC_MS = 300` 的**时钟模型不同** ⇒ 须在模块文档里**如实注记这是有意的模型差异**（Esc 上游明写 "double-tap"，Ctrl+C 只写 "press twice"）。

#### 5.4 生产消费者

**唯一生产臂**：`nt_dialogue_tui.rs:596`（现一刀切 `Finish`）改为阶梯：

```rust
(KeyCode::Char('c'), true, _) | (KeyCode::Char('d'), true, _) => {
    let ctx = ctrl_c_context_for(state);        // 新增：状态 → CtrlCContext 投影
    match ctrl_c_step(&ctx) {
        CtrlCAction::InterruptTurn => { /* 打断：state.turn_running = false；置 interrupt_settling */ }
        CtrlCAction::ForceExit    => { /* 强制退出本轮 */ }
        CtrlCAction::CopySelection => { /* 产意图；真拷贝属真机 ⇒ 暂留意图 + 通知 */ }
        CtrlCAction::ClearInput   => { /* 清输入 + 进历史 */ }
        CtrlCAction::Exit         => TuiKeyOutcome::Finish,
        CtrlCAction::Noop         => { /* 记一次空按计数 */ }
    }
}
```

**需要的 core 侧配套状态**：`NtTuiState` 新增 `#[serde(default)] pub interrupt_settling: bool`（打断落定态；上游「press again while the interrupt is still settling」）
与 `#[serde(default)] pub empty_ctrl_c_presses: u8`（空输入连按计数）。

**第二消费者（防第二定义漂移）**：`nt_dialogue_tui.rs` 现有 `esc_context_for`（`:491`）是同族投影函数 ⇒ 新增 `ctrl_c_context_for(state)` 与之并列（同层可测）。

**优先级链上的既有消费者（不得被抢）**：
- `nt_tui_app.rs:1793`（预览模态 `Ctrl+C` 关预览）—— 在 `app_key` 里，**早于** `apply_key` ⇒ 天然优先。
- `nt_dialogue_tui.rs:543`（vim 门）→ `:1181` `VimKey::CtrlC` —— 在 `apply_key_inner` 里，**早于**本臂 ⇒ 天然优先（上游 #86）。
- `nt_tui_app.rs:1782`（`Ctrl+Q` 退出）—— 与 `Ctrl+C/D` 不同键，无冲突。

#### 5.5 判据

```bash
cargo test -p nt-neocode-rules nt_neocode_ctrlc        # 规则段
cargo test -p neotrix --lib nt_dialogue_tui            # core 接线段
```

**规则段必测用例**：
1. `working_press_interrupts`：工作中 ⇒ `InterruptTurn`。
2. `second_press_while_settling_forces_exit`：`turn_running && interrupt_settling` ⇒ `ForceExit`（**优先于** `InterruptTurn`）。
3. `idle_with_selection_copies_and_keeps_selection`：`input_selection` ⇒ `CopySelection`（**优先于** `ClearInput`，Q1 裁决）。
4. `idle_with_text_clears_input`：非空无选区 ⇒ `ClearInput`。
5. `empty_input_first_press_is_noop`：`empty_presses == 1` ⇒ `Noop`。
6. `empty_input_second_press_exits`：`empty_presses == 2` ⇒ `Exit`。
7. `idle_idle_state_is_noop`：空闲、空输入、首次 ⇒ `Noop`。

**core 段必测用例**：
8. `ctrl_c_on_empty_input_first_press_does_not_finish`：现在的一刀切行为（立即 `Finish`）会被这条打红 ⇒ **证明行为真的被改掉**。
9. `ctrl_c_twice_on_empty_exits`。
10. `ctrl_c_while_running_does_not_finish_round`：工作中 ⇒ 不结束本轮（只打断）。
11. `ctrl_c_in_vim_normal_still_clears_draft`：vim 门优先（既有行为不破）。

#### 5.6 变异证据

| 变异 | 必须见红的用例 |
|---|---|
| 把 `interrupt_settling` 分支删掉（⇒ 永不 `ForceExit`） | `second_press_while_settling_forces_exit` |
| 把 `input_selection` 与 `input_non_empty` 两分支**互换顺序** | `idle_with_selection_copies_and_keeps_selection` |
| 把 `empty_presses >= 2` 改成 `>= 3` | `empty_input_second_press_exits` |
| 把 `turn_running` 分支删掉 | `working_press_interrupts` |
| core：`:596` 臂改回 `TuiKeyOutcome::Finish` 一刀切 | core 段 8/9/10 三条同时红 |

#### 5.7 量级与风险

**量级：S（规则，约 120 行含测试）＋ M（core：新增两个状态字段 + 投影函数 + 改一个臂）**。

**风险 / 语义冲突**：
- ⛔ **最大行为变更**：`Ctrl+C` 今天**立即结束本轮**（`:596`）。改成阶梯后，「工作中按 Ctrl+C」不再结束本轮 ⇒ **会改变现有用户的退出路径**。必须：
  ①保留「连续两次在工作态 ⇒ 强制退出」这条出路（上游同款）；
  ②core 段用第 8/10 条用例钉死；
  ③在交接文档里**显式写明这是行为变更**（不是纯增量）。
- ⚠️ **退出路径变长**：今天 `Ctrl+C` 一次就退；改后空闲空输入要按两次 ⇒ 与 `Ctrl+Q`（`nt_tui_app.rs:1782`）并存，**建议保留 `Ctrl+Q` 作为显式退出键**（不动）。
- ⚠️ **真剪贴板那一腿接不了**：`CopySelection` 只产意图，OSC 52 / `wl-copy` 回落属真机（清单 #245 判「不可接」）⇒ 落地时**不得**声称已复制；建议产意图 + 一条提示（照抄 `nt_neocode_keymap.rs` 现有 `Action::Paste` 的 `[paste]` 占位先例，`nt_dialogue_tui.rs:951-958`）。
- ⚠️ **「打断仍在落定」缺宿主事实**：仓内 `turn_running` 是一次性布尔（`nt_dialogue_tui.rs:102` `pub turn_running: bool`，置位口 `set_turn_running` 在 `:344`），**没有落定态** ⇒ 必须新增 `interrupt_settling` 并由 App 层在「打断已发出、turn 尚未确认停稳」期间置位。**若宿主无法提供该事实，`ForceExit` 分支永远不可达** ⇒ 规则函数可写，但**第二段接线要能置这个位**，否则是死分支。
- ⚠️ **vim 优先**：`nt_dialogue_tui.rs:1181` 的 `VimKey::CtrlC`（NORMAL 态清稿）必须仍然生效 ⇒ 新臂在 `:596`，vim 门在 `:543` ⇒ 顺序天然正确，但**回归测试要钉**（第 11 条）。

---

### 6. 统一接线位置说明

#### 6.1 规则 crate 段（Stage 1）

| 文件 | 动作 |
|---|---|
| `crates/nt-neocode-rules/src/nt_neocode_held.rs` | 扩：`take_latest`（自由函数 + `HeldQueue` 方法） |
| `crates/nt-neocode-rules/src/nt_neocode_gate.rs` | 扩：`CmdImpact` / `CMD_IMPACTS` / `impact_of` / `group_for_overlay` |
| `crates/nt-neocode-rules/src/nt_neocode_sidepanel.rs` | 扩：`SideFocus` / `focus_step` / `is_open` |
| `crates/nt-neocode-rules/src/nt_neocode_ctrlc.rs` | **新建**：`CtrlCContext` / `CtrlCAction` / `ctrl_c_step` |
| `crates/nt-neocode-rules/src/lib.rs` | 扩：输入簇登记新模块（`:70-81`）+ 再导出（`:124-140`） |
| `crates/nt-neocode-rules/src/nt_neocode_trajectory.rs` | **本批不动**（#196/199/200/202 推迟，见 §3.3） |

#### 6.2 core 段（Stage 2）

| 文件 | 动作 | 影响的键 |
|---|---|---|
| `neotrix-core/src/l1_action/nt_dialogue_tui.rs` | `apply_key_inner`（`:518`）：①在 `:619` 前插 `Alt+Up` 臂；②改写 `:596` 的 `Ctrl+C/D` 臂为四段阶梯；③`Action::SidePanel`（`:976`）与 `F2`（`:615`）改走 `focus_step`；④`NtTuiState` 加 `sidebar_focus` / `interrupt_settling` / `empty_ctrl_c_presses`（均 `#[serde(default)]`） | `Alt+Up`、`Ctrl+C`、`Ctrl+D`、`Ctrl+B`、`F2` |
| `neotrix-core/src/l1_action/nt_tui_app.rs` | ①`sidebar_geom`（`:3112`）拆出「是否可分栏」判据出口；②`help_lines`（`:3723`）的命令段改为由 `UI_COMMANDS` 分组生成（#134 消费者候选①） | 渲染层 |

**唯一「接线点」总结**：**键位语义全部落在 `nt_dialogue_tui.rs::apply_key_inner` 一处**（v1 回路与 v2 App 共用），
**渲染/文案落在 `nt_tui_app.rs`**（`sidebar_geom`、`help_lines`）。

#### 6.3 ⛔ 正被别窗改动的文件（`git status --porcelain` 核实）

| 文件 | 状态 | 处置 |
|---|---|---|
| `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/mod.rs` | **M（他窗未提交 WIP）** | ⛔ 本单**不动**该目录 |
| `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/mod.rs` | **M（他窗未提交 WIP）** | ⛔ 本单不动 |
| `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/nt_agent_tests.rs` | **M（他窗未提交 WIP）** | ⛔ 本单不动 |
| `crates/nt-neocode-rules/src/nt_neocode_markdown.rs` | **M（他窗未提交 WIP）** | ⛔ 同 crate 内，但**本单不碰该文件** |
| `neotrix-core/src/l1_action/nt_dialogue_tui.rs` | 未修改（但 mtime = 2026-10-21 12:35:40） | ⚠️ 开工前必跑 `find neotrix-core/src/l1_action/nt_dialogue_tui.rs -mmin -10` 确认 |
| `neotrix-core/src/l1_action/nt_tui_app.rs` | 未修改（但 mtime = 2026-10-21 12:35:40） | ⚠️ 同上 |
| 本单要动的 5 个 rules 文件 + `lib.rs` | 未修改 | ✅ 可动 |

实测（2026-10-21 13:13）：`find neotrix-core/src crates -name '*.rs' -mmin -10` = **0 个**、`-mmin -30` = **0 个** ⇒ 当前无他窗在写 `.rs`。
`git status --porcelain` 全仓 **312** 条改动（含 `crates/nt-neocode-rules/src/nt_neocode_markdown.rs` 与 `nt_io_neocodex/` 三件）。

#### 6.4 两段式顺序

**Stage 1（rules 纯函数段）**
- 做什么：只改 `crates/nt-neocode-rules/` 的 5 个文件（新建 `nt_neocode_ctrlc.rs` + 扩 4 个 + `lib.rs` 登记）。
- 判据：`cargo test -p nt-neocode-rules`（整 crate 全绿）＋ `bash plugins/scripts/check-naming.sh`（advisory）＋ `python3 plugins/scripts/ops/nt_lock_audit.py`（改了 `.rs` 必须重跑）。
- ⚠️ **本段的已知代价（必须先认账）**：
  | 新增 pub 项 | 消费者 | 状态 |
  |---|---|---|
  | `nt_neocode_held::take_latest`（自由函数） | Stage 2 的 `apply_key_inner` | Stage 1 期间**零消费** |
  | `nt_neocode_held::HeldQueue::take_latest` | Stage 2 的一致性测试 | Stage 1 期间**零消费** |
  | `nt_neocode_gate::{CmdImpact, CMD_IMPACTS, impact_of, group_for_overlay}` | Stage 2 的 `help_lines` | Stage 1 期间**零消费** |
  | `nt_neocode_sidepanel::{SideFocus, focus_step, is_open}` | Stage 2 的 `Action::SidePanel` 臂 | Stage 1 期间**零消费** |
  | `nt_neocode_ctrlc::{CtrlCContext, CtrlCAction, ctrl_c_step}` | Stage 2 的 `Ctrl+C/D` 臂 | Stage 1 期间**零消费** |
  ⇒ **Stage 1 单独提交会一次性增加 5 组零消费 `pub` 项**（F9 普查口径）。处置三选一（**必须显式选一个，不能默认**）：
  - **(a) 推荐**：Stage 1 与 Stage 2 **同一个提交**（Stage 1 只是施工顺序上的中间步骤，不单独落 commit）⇒ 提交时零消费项为 0。
  - (b) Stage 1 单独提交 + 按仓内惯例给零消费项标 `nt-unwired-spec` 并登记 `plugins/scripts/unwired-spec-baseline.txt`（基线 195 → 200；**基线是记录不是赦免**，别为了让门绿而删条目）。
  - (c) Stage 1 单独提交**且不登记** ⇒ ⛔ 违反棘轮门（`check_unwired_spec_ratchet.py` 会红），且把「填了没人读」藏起来 ⇒ 不做。

**Stage 2（core 接线段）**
- 做什么：改 `nt_dialogue_tui.rs`（4 个臂 + 3 个状态字段 + 1 个投影函数）与 `nt_tui_app.rs`（`sidebar_geom` 拆判据 + `help_lines` 分组生成）。
- 判据：`cargo test -p neotrix --lib nt_dialogue_tui` ＋ `cargo test -p neotrix --lib nt_tui_app` ＋ `cargo test -p nt-neocode-rules`（回归）＋ `cargo check --all-targets -p neotrix`。
- 收尾门：同 Stage 1，另加 `python3 plugins/scripts/ops/nt_lock_audit.py` 重跑。

---

### 7. 明确不做（⛔ 本批不接）

| 清单编号 | 事项 | 不做的理由（一句话） |
|---|---|---|
| #196 / #199 / #200 / #202 | 轨迹场景的 `{}` / `g`·`G` / `Enter` 展开 / `Esc` 分层 | 仓内**没有交互式轨迹场景**（`nt_tui_app.rs` 三词命中数全 0，`Action::Trajectory` 是空占位）⇒ 只落纯函数必成零消费项；推迟到批次 3 与场景同批做 |
| #10 / #94–#100 | 全屏草稿编辑器（整屏布局 / 边框 / 行号槽 / 真机渲染） | 依赖真机 ratatui 渲染 ⇒ 判据只能落在真机（清单判「不可接」） |
| #24 | `Ctrl+L` 物理重绘 | 终端 I/O ⇒ 代码面只能验「发出了重绘请求」，不能验真重绘 |
| #33–#34 | macOS `⌘` 映射与扩展键盘协议 | 依赖终端是否发扩展键序列 ⇒ 真机格 |
| #40 / #54 / #56 / #58 / #115 / #119 / #120 / #124 / #161 / #187 / #214 | 插件富视图 / 落地页干净切口 / 内核版本板 / 落地页鼠标 / 图片 token 反转 / 粘性头 / 系统查看器 / 图片平移 / 点会话行 / 点旁问消息区 / 模型选择器点选 | 真鼠标 / 真机渲染 / 系统查看器 ⇒ 真机格 |
| #231 / #259 | fullscreen 与行内模式切换 / 鼠标仅 fullscreen 生效 | 仓内**没有** fullscreen/行内模式开关 ⇒ 依赖它的规则（含 #20 的「仅 fullscreen 分栏」半条）只能落地「≥93 列」半条 |
| #245 | `Ctrl+C` 复制选区到剪贴板 | 真剪贴板（OSC 52 / `wl-copy` 回落）⇒ 本单只产**意图**（`CopySelection`），不声称已复制 |
| #245 / #260 | 同上（清单另一处） | 同上 |
| #19 | `Ctrl+P` 切换已载上下文面板 | **语义冲突**：仓内 `ctrl+p` 已绑 `Action::CommandPalette`（`nt_neocode_keymap.rs:228`）⇒ 需先裁决，不在本批 |
| #225 | `/resume` 语义 | **语义冲突**：仓内 `/resume` ＝ 检查点恢复（`nt_tui_app.rs:3731` 帮助文案「`/resume` 恢复（替换当前状态）」、恢复实现 `:5184`–`:5211`），上游 ＝ 会话管理 ⇒ 需先裁决 |
| #294 | Claude 后端权限模式 | 后端专有；仓内 `Shift+Tab` 循环语义（default → plan → full-access）与之不同 |
| #217–#223 | 通道档案（`/channel`） | 后端专有，仓内无 Claude CLI 通道档案面 |
| #284 | Claude 后端批准（「永远允许」+ 理由输入） | 后端专有，仓内无 Claude CLI 批准通道 |
| #299 | `/plugin` 生命周期 | 仓内无插件安装/信任/豁免/注册源面 ⇒ 接它等于造一整套插件供应链判定面 |
| #302 / #303 | npm 更新检查 / `/update` | 后端/平台专有（本仓无 `@deepseek-harness-tui/dsh-tui` 包） |
| #166 / #167 | 上游明示已移除的旧行为（会话右键菜单 / `Ctrl+P` pin / `Ctrl+B` 分支过滤 / `Ctrl+D` 删除 / `Ctrl+X` 清空会话 / 派发后台会话 / `Space` peek / `Shift+Enter` 派发并附着） | 上游**刻意删除**且不再有回归覆盖 ⇒ 接它等于把已删行为接回来 |
| #168 | Windows `resume.txt` | 平台专有，且与仓内 `/resume` 语义不同 |
| #230 / #307 | 无插件时仍可用 / `/connect` `/hooks` 占位 | 无实质规则可接 |
| #231 / #259 / #54 / #96 / #119 / #236 | **上游 React/Ink 渲染器本体**与与渲染强耦合的部分 | **架构冲突**：仓内禁令「不得造第三个渲染器」（`crates/nt-neocode-rules/src/lib.rs:29-35`「为什么不是新建平行 TUI」）⇒ 不得为「像上游」而重写渲染栈 |
| #107 / #159 | 读 provider 自有工作区 / 「在那个目录里启动即附着」 | 执行面 + 宿主启动流程 ⇒ 超出交互规则续取范围 |

---

### 8. 复跑命令清单（本轮实际跑过）

```bash
# 上游副本（只读）
wc -l  /private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/dsh/interaction.en.md   # 924
shasum -a 256 /private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/dsh/interaction.en.md

# 否定断言（全部无截断枚举 + 计数；命中数 0 的项已确认退出码为 1）
rg -n "take_latest"                          --glob '*.rs' crates/ neotrix-core/ | wc -l   # 0
rg -n "group_for_overlay"                    --glob '*.rs' crates/ neotrix-core/ | wc -l   # 0
rg -n "CmdImpact|impact_of|OverlayGroup"     --glob '*.rs' crates/ neotrix-core/ | wc -l   # 0
rg -n "focus_step"                           --glob '*.rs' crates/ neotrix-core/ | wc -l   # 0
rg -n "ctrl_c_step|CtrlCAction"              --glob '*.rs' crates/ neotrix-core/ | wc -l   # 0
rg -n "TrajectoryScene|scene_key"            --glob '*.rs' crates/ neotrix-core/ | wc -l   # 0
rg -n "prev_turn|next_turn"                  --glob '*.rs' crates/ neotrix-core/ | wc -l   # 3（全在无关文件，见 §3.4）
rg -c "trace"       neotrix-core/src/l1_action/nt_tui_app.rs   # rc=1（0 命中）
rg -n "Trajectory"  neotrix-core/src/l1_action/nt_tui_app.rs   # rc=1（0 命中）
rg -n "轨迹"        neotrix-core/src/l1_action/nt_tui_app.rs   # rc=1（0 命中）
rg -n "prev_failed|next_failed|turn_bounds|block_row_count" --glob '*.rs' crates/ neotrix-core/   # 仅 lib.rs:193 再导出 + trace_query.rs:25 注释
rg -n "HeldQueue"   neotrix-core/src/l1_action/nt_dialogue_tui.rs                              # 生产 0 处；仅 :2432/:3090/:3101/:3113（测试内）

# 现状定位
rg -n "KeyCode::Up"   neotrix-core/src/l1_action/nt_dialogue_tui.rs    # :619（历史臂，忽略 alt）
rg -n "Char\('c'\), true" neotrix-core/src/l1_action/nt_dialogue_tui.rs # :596（一刀切 Finish）、:1181（vim CtrlC）
rg -n "Action::SidePanel|KeyCode::F\(2\)" neotrix-core/src/l1_action/nt_dialogue_tui.rs   # :976 / :615
rg -n "UI_COMMANDS|SLASH_COMMANDS" crates/nt-neocode-rules/src/nt_neocode_gate.rs neotrix-core/src/l1_action/nt_tui_app.rs
rg -n "esc_step|EscAction" crates/nt-neocode-rules/src/nt_neocode_esc.rs                   # :139 / :50（同族范式）

# 工作树占用（他窗 WIP）
git status --porcelain | wc -l                                                        # 312
git status --porcelain crates/nt-neocode-rules/ neotrix-core/src/l1_action/nt_io/nt_io_neocodex/
find neotrix-core/src crates -name '*.rs' -mmin -10 | wc -l                            # 0
find neotrix-core/src crates -name '*.rs' -mmin -30 | wc -l                            # 0
```

**施工后（Stage 1 + Stage 2）要跑的判据**：

```bash
cargo test -p nt-neocode-rules                                   # 整 crate 全绿
cargo test -p nt-neocode-rules nt_neocode_held
cargo test -p nt-neocode-rules nt_neocode_gate
cargo test -p nt-neocode-rules nt_neocode_sidepanel
cargo test -p nt-neocode-rules nt_neocode_ctrlc
cargo test -p neotrix --lib nt_dialogue_tui
cargo test -p neotrix --lib nt_tui_app
cargo check --all-targets -p neotrix
bash plugins/scripts/check-naming.sh
python3 plugins/scripts/ops/nt_lock_audit.py
python3 plugins/scripts/ops/check_unwired_spec_ratchet.py
```

---

### 9. 诚实边界（本单没能判定的点）

| 项 | 没能判定的原因 |
|---|---|
| #134 的「运行中才分组」 | 上游 L777 限定运行中，但仓内候选消费者 ①（帮助文案）是**常驻**的 ⇒ 只能做静态分组（熔炼，非等价）⇒ 需 Q5 裁决后才算落地 |
| #6 的草稿合并语义 | 上游 L14/L310 未说「编辑器已有草稿」时怎么办；上游 #138 只对点击路径定义互换 ⇒ Q2 未决前，实现属推断 |
| #16 的「选区 vs 清输入」优先级 | 上游句序与语义冲突（选区必蕴含文本非空）⇒ Q1 未决前，实现属推断 |
| #16 的「按两次」时间窗 | 上游未给阈值 ⇒ 本单采计数器模型（与 `DOUBLE_ESC_MS` 的时钟模型**不同**）⇒ Q3 |
| #16 的「打断仍在落定」 | 仓内 `turn_running` 是一次性布尔，**没有落定态** ⇒ `ForceExit` 分支在宿主补齐 `interrupt_settling` 之前**不可达**（死分支风险） |
| #20 的「仅 fullscreen 才分栏」 | 仓内**无 fullscreen/行内模式**（清单 #231 判不可接）⇒ 只能落地「≥93 列」半条 |
| #20 的 `show_sidebar` 双真源 | 旧检查点含 `"show_sidebar"`（`nt_dialogue_tui.rs:2683`）⇒ 新增 `sidebar_focus` 后必须定真源并写归一逻辑，否则状态机可自相矛盾 |
| 上游 `Ctrl+C` 的剪贴板腿 | 本单只产意图；OSC 52 / `wl-copy` 回落属真机 ⇒ 未取证 |
| 上游轨迹场景的宿主形态 | 仓内不存在 ⇒ 「场景该长什么样」无仓内依据可对 ⇒ 本单只给规则草案，宿主面留批次 3 |
| `nt_io_neocodex/` 内的轨迹/保持相关原语 | 本次只做了入口级检索（`rg` 计数），**未逐文件核对** `nt_io_neocodex/` 下的 agent 侧代码 ⇒ 若那里已有可复用的「撤回确认」或「轨迹行」原语，落点可更小 |
| 全仓 `.rs` 的 mtime 分布 | `find … -mmin -45` 显示约 1759 个文件 mtime 在 45 分钟内（疑似批量 checkout/touch）⇒ **mtime 不等于「有人正在改」**，故以 `git status --porcelain`（有未提交 WIP 的文件）为准 |

---

## 改动文件

**Stage 1（规则 crate）**

- `crates/nt-neocode-rules/src/nt_neocode_held.rs`（扩）
- `crates/nt-neocode-rules/src/nt_neocode_gate.rs`（扩）
- `crates/nt-neocode-rules/src/nt_neocode_sidepanel.rs`（扩）
- `crates/nt-neocode-rules/src/nt_neocode_ctrlc.rs`（新建）
- `crates/nt-neocode-rules/src/lib.rs`（扩：登记 + 再导出）

**Stage 2（core 接线）**

- `neotrix-core/src/l1_action/nt_dialogue_tui.rs`（扩：4 个键位臂 + 3 个状态字段 + 1 个投影函数 + 1 个一致性测试）
- `neotrix-core/src/l1_action/nt_tui_app.rs`（扩：`sidebar_geom` 拆判据 + `help_lines` 命令段分组生成）

**本单明确不动**

- `neotrix-core/src/l1_action/nt_io/nt_io_neocodex/`（他窗有未提交 WIP）
- `crates/nt-neocode-rules/src/nt_neocode_trajectory.rs`（#196/199/200/202 推迟）
- `crates/nt-neocode-rules/src/nt_neocode_markdown.rs`（他窗有未提交 WIP）

## 施工顺序

1. **裁决 Q1–Q6**（Q5/Q6 决定 #134 与轨迹组是否进本批；Q1–Q4 决定实现细节）。
2. **Stage 1**：在 `crates/nt-neocode-rules/` 落 4 条规则的纯函数（#6 / #134 / #20 / #16+#17）+ `lib.rs` 登记；每条先写「红」的用例再写实现（红⇒绿）。
3. **Stage 1 判据**：`cargo test -p nt-neocode-rules` 全绿 ＋ `check-naming.sh` ＋ `nt_lock_audit.py`。
4. **变异探针**（每条至少一处）：按各节「变异证据」表逐条注入 → 见红 → **立刻还原并提交**（探针不得在工作树停留）。
5. **Stage 2**：在 `nt_dialogue_tui.rs` 落 4 个键位臂接线；在 `nt_tui_app.rs` 落渲染/文案接线。
6. **Stage 2 判据**：`cargo test -p neotrix --lib nt_dialogue_tui` ＋ `cargo test -p neotrix --lib nt_tui_app` ＋ `cargo test -p nt-neocode-rules` ＋ `cargo check --all-targets -p neotrix`。
7. **提交口径**：按 §6.4 选定 (a)/(b)/(c) 之一并写进交接；`git commit --only <本单文件...>`，提交后 `git log -S` 自查归属。
8. **收工**：`nt_worktree_gate.sh check` ＋ 写 `docs/sessions/2026-10/handoff-<窗口>.md`（含 §8「收工自查」）＋ `nt_handoff_attest.py stamp`。

## 风险

| 风险 | 兜底 |
|---|---|
| **Stage 1 单独提交 ⇒ 5 组零消费 `pub` 项** | §6.4 三选一，**推荐 (a) 同提交**；(b) 则登记基线 195→200 |
| **`Ctrl+C` 行为变更**（一次退出 → 四段阶梯） | core 段 3 条专用用例钉死 ＋ 保留 `Ctrl+Q` ＋ 交接文档显式声明 |
| **`Alt+Up` 抢走历史回看** | 新臂插在 `:619` **之前**；core 段「普通 Up 不变」用例兜底 |
| **`show_sidebar` 与 `sidebar_focus` 双真源** | 新字段 `#[serde(default)]` + 加载时归一（单一真源写进代码注释） |
| **`ForceExit` 分支不可达**（宿主无落定态） | Stage 2 必须同时落 `interrupt_settling`；否则该分支**删掉**（不留死分支） |
| **`help_lines()` 改运行时生成 ⇒ 用户可见文案变更** | 同批改 `test_help_covers_all_slash_variants`；交接写明文案变更 |
| **他窗 WIP 冲突** | `nt_io_neocodex/` 与 `nt_neocode_markdown.rs` 不碰；`nt_dialogue_tui.rs`/`nt_tui_app.rs` 开工前跑 `find … -mmin -10` |
| **新门自证失效**（报 PASS 却不可能失败） | 每条规则先写红用例；变异证据表逐条执行 |

## 证据

（完工判据，全部可量化）

1. `cargo test -p nt-neocode-rules` —— rc=0，测试数增加且**逐条对应**本单的用例名（#6 ×3、#134 ×5、#20 ×5、#16/17 ×7）。
2. `cargo test -p neotrix --lib nt_dialogue_tui` —— rc=0，新增用例 ≥ 11 条（#6 ×2、#16/17 ×4、#20 ×3、held 一致性 ×1、投影 ×1）。
3. `cargo test -p neotrix --lib nt_tui_app` —— rc=0，`help_lines` 分组用例绿。
4. `cargo check --all-targets -p neotrix` —— rc=0。
5. 变异证据：每条至少一处注入 ⇒ 对应用例见红 ⇒ 还原 ⇒ 复跑转绿（**执行记录写进交接文档**）。
6. `bash plugins/scripts/check-naming.sh` —— 无新增告警。
7. `python3 plugins/scripts/ops/nt_lock_audit.py` —— 记录值带**本次实测时间戳**（不得沿用旧值）。
8. `python3 plugins/scripts/ops/check_unwired_spec_ratchet.py` —— rc=0（若走 (b) 路线，基线 195 → 200 且逐条写明勿删理由）。
9. **零消费普查复跑**（F9 口径）：新加的 5 组 `pub` 项逐个做**全仓引用计数**（同文件自用计 0）⇒ 每项 ≥1 处**非测试**引用，否则本单不成立。
10. 交接文档含：本单 §8 的复跑命令与实测输出、变异探针的红/绿记录、Q1–Q6 的裁决结果。

# DSH-TUI 批次 1：core 侧接线取证（#6 / #16 / #17 / #20）

status: evidence
date: 2026-10-21
owner: neo（子窗：只读取证；未改任何 `.rs`、未跑 cargo、未 `git add`/`commit`）

> 上游只读副本：`/private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/dsh/interaction.en.md`（924 行）。
> 施工单：`docs/plans/2026-10-21-dsh-tui-batch1-construction-sheet.md`（864 行，已入库）。
> 清单：`docs/plans/2026-10-21-dsh-tui-interaction-checklist.md`（308 条）。
> 本文件的**增量**：把「rules crate 纯函数 -> core 侧生产消费者」落到 file:line，并给最小 core diff 描述（不写 Rust 代码）。

---

## 0. 编号对照（⛔ 必须先对齐，否则四条会串）

| 本文件编号 | 任务书语义 | 清单编号 | 施工单章节 | rules 落点 |
|---|---|---|---|---|
| #6 | Alt+Up 取回最新未投递消息 | 清单 #6 | 施工单 §1 | `nt_neocode_held.rs` |
| #16 | 命令覆盖层按会话影响分组 | **清单 #134** | 施工单 §2 | `nt_neocode_gate.rs` |
| #17 | 「按两次」类操作（选区 vs 清非空输入、两次有无时间窗） | **清单 #16/#17**（Ctrl+C/D 阶梯） | 施工单 §5 | 新建 `nt_neocode_ctrlc.rs` |
| #20 | Ctrl+B 侧栏三态焦点机 | 清单 #20 | 施工单 §4 | `nt_neocode_sidepanel.rs` |

⇒ 施工单用清单编号（#134 = 覆盖层分组、#16/#17 = Ctrl+C 阶梯），任务书用**本次四条**的序号（#16 = 覆盖层、#17 = 阶梯）。同一件事，两套号。本文件按**任务书**编号写，括注清单编号。

---

## 1. 复跑命令清单（本轮实际跑过；否定断言均无截断枚举 + 计数 + 退出码）

```bash
# 1) 四条待建符号：全仓命中数必须为 0（逐个独立跑）
rg -n "\btake_latest\b"      --glob '*.rs' crates/ neotrix-core/ ; echo $?   # 0 命中, rc=1
rg -n "\bgroup_for_overlay\b" --glob '*.rs' crates/ neotrix-core/ ; echo $?  # 0 命中, rc=1
rg -n "\bCmdImpact\b|\bimpact_of\b" --glob '*.rs' crates/ neotrix-core/ ; echo $?  # 0 命中, rc=1
rg -n "\bfocus_step\b|\bSideFocus\b" --glob '*.rs' crates/ neotrix-core/ ; echo $?  # 0 命中, rc=1
rg -n "\bctrl_c_step\b|\bCtrlCAction\b" --glob '*.rs' crates/ neotrix-core/ ; echo $?  # 0 命中, rc=1

# 2) 既有同族符号的**生产消费方**（测试模组起点：nt_dialogue_tui.rs:1841 / nt_tui_app.rs:3840）
rg -n "\bHeldQueue\b"   --glob '*.rs' .        # neotrix-core 侧仅注释 + 测试（:2432/:3092/:3101/:3113）=> 生产 0
rg -n "esc_step|EscAction" --glob '*.rs' .     # neotrix-core 侧仅 :2433（测试 import）+ :3056..:3084（测试）=> 生产 0
rg -n "\bdelivery_for\b" --glob '*.rs' .       # neotrix-core 侧仅 :2792..:2988（测试）=> 生产 0
rg -n "\bset_turn_running\b" --glob '*.rs' .   # 仅 :344（定义）+:2438（测试）=> 生产 0
rg -n "\bheld_view\b|\bheld_count\b|\bdrain_held\b" --glob '*.rs' .  # :339/:334/:350 定义 + 测试；生产 0
rg -n "\bheld\b|\bturn_running\b" neotrix-core/src/l1_action/nt_tui_app.rs ; echo $?  # rc=1（0 命中）

# 3) 正例（真正接了线的同族项）
rg -n "\bUndoStack\b" --glob '*.rs' neotrix-core/    # nt_tui_app.rs:78 import + :922 字段 + :1058 构造 => 生产真消费
rg -n "\bpreview_rewind\b" --glob '*.rs' neotrix-core/  # :68 import + :1520 调用 => 生产真消费
rg -n "\bsidepanel_split\b" --glob '*.rs' neotrix-core/  # :75 import + :3118 调用 => 生产真消费
rg -n "\bUI_COMMANDS\b" --glob '*.rs' neotrix-core/      # :536 SLASH_COMMANDS 直接引用 => 生产真消费

# 4) 键位与状态定位（逐条无截断）
rg -n "KeyCode::Up"        neotrix-core/src/l1_action/nt_dialogue_tui.rs   # :619（历史臂，忽略 alt）
rg -n "Char\('c'\), true"  neotrix-core/src/l1_action/nt_dialogue_tui.rs   # :596（一刀切 Finish）、:1181（vim CtrlC）
rg -n "Action::SidePanel|KeyCode::F\(2\)" neotrix-core/src/l1_action/nt_dialogue_tui.rs  # :976 / :615
rg -n "ctrl\+b|alt\+up"    crates/nt-neocode-rules/src/nt_neocode_keymap.rs  # :225 / :134(FIXED_COMBOS)

# 5) 工作树占用（文件归属）
git status --porcelain -- <本单 6 个文件>            # 空 => 全部干净
find neotrix-core/src crates -name '*.rs' -mmin -10 | wc -l   # 3（他窗在写别的文件）
find neotrix-core/src crates -name '*.rs' -mmin -30 | wc -l   # 18（含 nt_neocode_gate.rs 等 3 个规则文件）
```

---

## 2. 共性取证结论（6 个事实，四条都依赖它）

### 2.1 仓内既有的「规则 -> core」接法有两种，一种是真接线，一种是镜像

| 同族项 | 生产消费者 | 判据 |
|---|---|---|
| `nt_neocode_undo::UndoStack` | `nt_tui_app.rs:78` import、`:922` 字段、`:1058` 构造 | **真接线** |
| `nt_neocode_gate::preview_rewind` | `nt_tui_app.rs:68` import、`:1520` 调用 | **真接线** |
| `nt_neocode_sidepanel::split` | `nt_tui_app.rs:75` import、`:3118` 调用（`:3061` 渲染） | **真接线** |
| `nt_neocode_gate::UI_COMMANDS` | `nt_tui_app.rs:536` 直接引用 | **真接线** |
| `nt_neocode_held::HeldQueue` | 无（`:90/:92/:349/:572/:705/:1029` 全是注释；`:2432/:3092/:3101/:3113` 全在测试模组 `:1841` 之后） | **镜像**（core 侧 `Vec<String>` 手写同语义） |
| `nt_neocode_esc::esc_step` | 无（`:484/:488` 注释；`:2433/:3056..:3084` 全在测试模组内） | **镜像**（`:562` 的 Esc 臂手写阶梯，注释说「与 `esc_step` 可达臂对齐」但**从不调用**） |
| `nt_neocode_gate::decide` | 无（`delivery_for` `:480` 是唯一包装，而 `delivery_for` 只有测试调用 `:2792..:2988`） | **镜像** |

⇒ **对本次四条的直接约束**：施工单 §5.2 把 `nt_neocode_esc::esc_step` 当「同族已吸、已有消费面」的范式，**该判断不成立**（Esc 臂是手写镜像，不是调用）。若新写的 `ctrl_c_step` 也按「core 侧手写阶梯、注释说与 `esc_step` 对齐」的方式落，**它会立刻变成第 4 个零消费 `pub` 项**。
⇒ **硬要求**：四条的新函数必须在 core 侧**被真实调用**（`call` 表达式出现在生产函数体里），不能靠注释「语义对齐」冒充。

### 2.2 F9 欠债的记账口径

- `plugins/scripts/ops/check_capability_liveness.py` 只扫 `neotrix-neobot` / `neotrix-core`（脚本 doc 第 31 行），**不扫 `nt-neocode-rules`** ⇒ 规则 crate 的零消费项**没有自动门**，只能人工计数。
- `plugins/scripts/ops/check_unwired_spec_ratchet.py` 按 `text.count("nt-unwired-spec")` 计数，SCAN = `("crates", "neotrix-core")`，基线 `plugins/scripts/unwired-spec-baseline.txt` = **195**（含规则 crate 2 条：`nt_neocode_input.rs:392 is_armed`、`nt_neocode_vim.rs:148 undo_depth`）。
- ⇒ 只落 rules 侧不改 core，等于**净增 4~7 个零消费 `pub` 项**，而门看不见它们（只有人工普查能看见）⇒ 必须与 core 同批提交（见 §8）。

### 2.3 宿主事实缺口（决定三条能不能「真接上」）

| 上游要的事实 | 仓内现状（取证） | 后果 |
|---|---|---|
| turn 是否在跑 | `turn_running: bool`（`nt_dialogue_tui.rs:102`）只有 `set_turn_running`（`:344`）能置位，而**唯一调用点是测试**（`:2438`）⇒ **生产恒为 false** | #17 的 `InterruptTurn` / `ForceExit` 两段**在生产不可达**；**且 `state.held` 的两处 `push`（`:578`/`:680`）都被它守着 ⇒ 生产中 held 恒空 ⇒ #6 取不到东西**（§3.5 风险 ③） |
| 打断是否仍在落定 | 仓内**无此概念** | 同上（`interrupt_settling` 是新事实，须宿主提供） |
| 输入框是否有选区 | 仓内**无选区模型**：`esc_context_for` 硬编码 `input_selection: false`（`nt_dialogue_tui.rs:497`）；`rg -c selection` 在 `nt_dialogue_tui.rs` = 2、`nt_tui_app.rs` = 1，命中全无关（`test_picker_window_keeps_selection_visible` / `fence_scroll_anchor`） | #17 的 `CopySelection` 段**生产不可达**（只剩「产意图」这半条） |
| 终端宽度（按键时刻） | v2 `app_key`（`nt_tui_app.rs:1773`）**拿不到宽度**：`NtTuiApp`（`:900`）无缓存宽度字段；宽度只在 `draw_app_core` 的 `area.width`（`:3040`）与 `terminal.size()`（`:2773`）出现。v1 渲染侧硬编码 `area.width >= 100`（`nt_dialogue_tui.rs:1628`），与规则 crate 的 93（`SPLIT_MIN_COLS`，`nt_neocode_sidepanel.rs:21`）**不一致** | #20 的 `split_available` 在**按键时刻不可判定** ⇒ 需新增宿主事实（缓存宽度字段） |
| 未投递消息是否可见 | `held_view`（`:339`）、`held_count`（`:334`）**生产零调用**；v1 `render_input`（`:1701`）不画 held；v2 全文件 `held` 命中 0 | #6 取回的队列**当前不可见**（功能仍可接，但用户看不到「还有 N 条」） |

### 2.4 键位分派链（v1 与 v2 共用同一状态机）

```
v1: nt_dialogue_tui.rs:1599  apply_key(&mut state, k.code, k.modifiers) == Finish -> break
v2: nt_tui_app.rs:1752 app_key -> :1961 app_key_tail -> :1967 apply_key -> :1969 Finish -> app.finish_input(rep_tx)
```

`apply_key_inner`（`nt_dialogue_tui.rs:518`）内部优先级（**从上到下，先到先得**）：

| 序 | 门 | 位置 | 影响本单四条 |
|---|---|---|---|
| 1 | picker 全权 | `:523` | 无关 |
| 2 | `@` 补全菜单 scope 键（Up/Down/Tab/Enter/Esc） | `:529` | **#6 的 Alt+Up 不在内**（`KeyCode::Up` 命中 `:531` 但 alt 不影响分支判定）⇒ 补全菜单开着时 Alt+Up 会被菜单吃掉 |
| 3 | vim 门 | `:543` -> `:1171` | **#17 的 Ctrl+C 在 vim 下走 `VimKey::CtrlC`（`:1181`）**，新阶梯不得抢 |
| 4 | 改键表派发 | `:555` -> `:949` | **#20 的 Ctrl+B 唯一生产路径**（`combo_from_key` `:899` -> `"ctrl+b"` -> `Action::SidePanel` `:976`）；#6 的 Alt+Up **不进这里**（`"alt+up"` 不在默认表 `keymap.rs:218`，且是固定键 `keymap.rs:134` 不可改键） |
| 5 | 内置 match | `:561` | #6 的 Up 臂 `:619`、#17 的 Ctrl+C/D 臂 `:596`、#20 的 F2 臂 `:615` |

v2 侧还有**更早**的模态臂（在 `app_key` 内，早于 `app_key_tail`）：`Ctrl+Q` 退出（`:1782`）、预览卡 `Ctrl+C` 关预览（`:1793`）、launchpad（`:1839`）、vim 前置门（`:1872`）、双击 Esc（`:1880`）、工作相（`:1891`）。

---

## 3. #6 Alt+Up 取回最新一条未投递消息

### 3.1 rules 侧签名（复核施工单草案与仓内既有类型是否匹配）

落点：**扩现有** `crates/nt-neocode-rules/src/nt_neocode_held.rs`（不新建模块）。

```rust
/// 从队尾取走最新一条未投递消息（Alt+Up）。空队列 => None。
pub fn take_latest(messages: &mut Vec<String>) -> Option<String>;

impl HeldQueue {
    pub fn take_latest(&mut self) -> Option<String>;   // 薄委托
}
```

依赖的既有类型：`Vec<String>`（标准库）、`HeldQueue`（同文件 `:34`，字段 `messages: Vec<String>` 私有 ⇒ 自由函数**不能**直接改 `HeldQueue` 的私有字段，故自由函数只能吃 `&mut Vec<String>`；`HeldQueue` 方法需 `self.messages.pop()` 转发）。
- 复核结论：草案**成立**，但「自由函数是实现、方法是薄委托」在 Rust 里**写不通**（私有字段跨类型不可见）⇒ 二选一：
  - (a) 自由函数 `take_latest(messages: &mut Vec<String>)` 为唯一实现，`HeldQueue::take_latest` 在同文件内实现（可访问私有字段）⇒ 逻辑两处 ⇒ **会漂移**，须加同文件一致性断言；
  - (b) **推荐**：只留自由函数 `take_latest(&mut Vec<String>) -> Option<String>`，**不加 `HeldQueue` 方法**（`HeldQueue` 生产零消费，加方法＝再加一个零消费项，见 §2.1）。
- 与 `take_all`（`:64`）/ `send_draft`（`:72`）/ `take_all_with_draft`（`:77`）同族，语义命名对齐；上游锚点 `interaction.en.md:14`（`Alt/Option+Up`）与 `:310`（`Alt/Option+Up` retrieves the latest one）。

### 3.2 core 侧生产消费者：**有**

| 项 | 位置 | 说明 |
|---|---|---|
| 生产臂 | `neotrix-core/src/l1_action/nt_dialogue_tui.rs:619` `(KeyCode::Up, _, _)` 臂**之前**插入 `(KeyCode::Up, _, true)` | 该臂今天**忽略 alt 位** ⇒ Alt+Up 现在落进「历史回看」（`:620` `move_cursor_row` -> `:623` history） |
| 生产可达性 | v1 `nt_dialogue_tui.rs:1599`；v2 `nt_tui_app.rs:1752 -> :1961 -> :1967` | 同一处改动，v1/v2 同时生效 |
| core 状态 | `state.held: Vec<String>`（`nt_dialogue_tui.rs:96`，`#[serde(default)]`） | 队列真源在 core，不在 `HeldQueue` ⇒ **rules 侧只能吃 `&mut Vec<String>`**（这正是签名取 `Vec` 而非 `HeldQueue` 的原因） |
| 队列写入点 | `:578`（Esc 打断保持）、`:680`（Tab 排队）、`:710`（Ctrl+Enter 打断即发时**排空**） | ⚠ **两处 `push` 都在 `if state.turn_running` 之内**（`:571` / `:678`），而 `turn_running` 生产恒 false（§2.3）⇒ **`state.held` 在生产中永远是空的** ⇒ #6 的 Alt+Up 今天**结构上取不到东西**（详见 §3.5 风险 ③） |
| 第二消费者（防漂移） | `nt_dialogue_tui.rs:3088` `test_held_queue_conformance` | 既有「core 侧 `Vec<String>` 与 `HeldQueue` 对拍」的测试范式；新函数须补进同一测试 |

### 3.3 最小 core diff 描述（3-8 行，不写代码）

1. 在 `nt_dialogue_tui.rs:619` 之前插入一条 `(KeyCode::Up, _, true)` 臂：调 `nt_neocode_held::take_latest(&mut state.held)`。
2. 取到则把该消息写进 `state.input`，光标置 `state.input_len_chars()`，`state.hist_idx = None`；取不到（空队列）⇒ **不改任何状态**（无操作，不是错误）。
3. **草稿合并语义**（施工单 Q2 未决）：建议**互换**（草稿回队列、消息进编辑器），与上游 #138 的点击路径同律；替换会静默丢草稿 ⇒ 若采互换，需在同一条臂里把原 `state.input` 推回 `state.held` 尾部。
4. 该臂须插在 `:619` **之前**（否则被历史臂吃掉），且**不动** `:619` 的普通 Up 行为。
5. 注意 `:529` 的补全菜单 scope 键：菜单开着时 `KeyCode::Up` 已在 `:531` 被消费 ⇒ 若要求「补全开着时 Alt+Up 仍能取回」，需在 `:531` 的匹配里排除 alt 位（**这是本条唯一的额外改动点**）。
6. 行为变更登记：Alt+Up 的语义从「历史上一条」变为「取回未投递消息」⇒ 属**上游要的行为变更**，须在交接里显式写明。

### 3.4 判据命令 + 变异证据

```bash
cargo test -p nt-neocode-rules nt_neocode_held
cargo test -p neotrix --lib nt_dialogue_tui
```

| 变异 | 必须见红 |
|---|---|
| `take_latest` 里 `pop()` 改 `remove(0)` | `take_latest_pulls_the_newest` |
| `take_latest` 空队列回落 `unwrap_or_default()` 返 `""` | `take_latest_on_empty_is_none` |
| `take_latest` 只 clone 不删 | `take_latest_is_exactly_once` ＋ core `alt_up_takes_latest_held_into_editor` |
| 删掉 core 的 `(KeyCode::Up, _, true)` 臂 | core `alt_up_takes_latest_held_into_editor` |
| 把新臂插到 `:619` **之后** | core `alt_up_takes_latest_held_into_editor`（Alt+Up 被历史臂吃掉） |
| 新臂里去掉 `hist_idx = None` | core `alt_up_does_not_leave_history_cursor`（建议新增） |

### 3.5 量级与风险

- 量级：**S**（rules 约 +25 行含 3 条测试；core 约 +12 行 ＋ 1 条 core 测试 ＋ 补进 `:3088` 一致性测试）。
- 风险：①Alt+Up 抢占历史回看（上游要，但属行为变更）；②补全菜单开着时 Alt+Up 被菜单吃掉（见 §3.3 第 5 点）；③⚠ **`state.held` 在生产中恒空** —— 两处 `push`（`:578` Esc 打断保持、`:680` Tab 排队）都被 `if state.turn_running` 守着，而 `turn_running` 生产恒 false（§2.3）⇒ **本条接上后，Alt+Up 在生产里仍取不到任何东西**（`take_latest` 恒返 `None`）⇒ **要么同批把 `turn_running` 的生产置位补上（App 层在 turn 起停时调 `set_turn_running`，`nt_dialogue_tui.rs:344`），要么本条只能算「语义就位、数据源未就位」**（属半落地，须在交接里如实写）；④held 队列**当前不渲染**（`held_view`/`held_count` 生产零调用，§2.3）⇒ 用户看不到「还有 N 条未投递」。

---

## 4. #16 命令覆盖层按会话影响分组

### 4.1 rules 侧签名

落点：**扩现有** `crates/nt-neocode-rules/src/nt_neocode_gate.rs`（与 `UI_COMMANDS` `:41` 同文件，防两张表漂移）。

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CmdImpact { Harmless, Gated, Interrupting, Replacing, Steering }

pub const CMD_IMPACTS: &[(&str, CmdImpact)] = &[ ... ];   // 与 UI_COMMANDS 逐条对应
pub fn impact_of(cmd: &str) -> Option<CmdImpact>;          // 未登记 => None（fail-closed）
pub fn group_for_overlay<'a>(cmds: &[&'a str]) -> Vec<(CmdImpact, &'a str)>;
```

依赖的既有类型：`UI_COMMANDS: &[&str]`（`nt_neocode_gate.rs:41`，13 条，已被 `nt_tui_app.rs:536` `SLASH_COMMANDS` 直接引用 ⇒ 表是真源）。
- 复核结论：草案**成立**。两点必须修：
  - `group_for_overlay` 返回 `Vec<(CmdImpact, &str)>` **无法表达「有影响类的组」内部还要不要再分组**；上游说的是「无害在顶 + 四类影响沉底（subtle、无标题行）」⇒ 至少要能区分「无害组」与「影响组」，当前签名够用（按 `CmdImpact` 判 `== Harmless` 即两段）。
  - `CMD_IMPACTS` 是**人写的表** ⇒ 必须有闭包断言（`UI_COMMANDS` ⇄ `CMD_IMPACTS` 双向）才不漂移。
- 表内容须按 core 的真实语义逐条核对（**不能凭上游名词**）：core 分发表 `nt_tui_app.rs:539` `dispatch_slash`，臂在 `:545-557`：
  `/help`→Help、`:545`；`/pool`→Pool `:546`；`/model`→Model `:547`；`/quit`|`/exit`→Quit `:548`；`/clear`→Clear `:549`；`/btw`→Btw `:550`；`/checkpoint`→Checkpoint `:551`；`/resume`→Resume `:552`；`/skills`→Skills `:553`；`/img`→Img `:554`；`/gallery`→Gallery `:555`；`/vim`→Vim `:556`。
  ⇒ `Replacing` 至少有 `/clear` 与 `/resume`（`/resume` 的实现 `nt_dialogue_tui.rs:1071-1093` 整体 `*state = loaded`，即替换当前状态）；`Interrupting` 至少 `/quit`|`/exit`；`Steering` 至少 `/model`；`Gated`（需显式确认才执行）**仓内无对应命令** ⇒ 该档位**可能整档为空**（若空，`CmdImpact::Gated` 会被判成死变体 ⇒ 要么删档、要么如实注明「本仓暂无非空中命令」）。

### 4.2 core 侧生产消费者：**有，但不是覆盖层**

上游同面（`/` 命令补全覆盖层）**仓内不存在**，证据：
- `rg -n "命令菜单|command_menu|命令覆盖层" crates/ neotrix-core/` ⇒ 命中只在 `nt_neocode_esc.rs:55/:83/:112/:131`（Esc 阶梯的一个**永不置真**的字段）与 `nt_dialogue_tui.rs:486/:495`（`command_menu_open: false` 硬编码）⇒ **无实现**。
- 唯一的覆盖层是 `@` profile 补全面板：`nt_dialogue_tui.rs:823` `refresh_completion` -> 候选来自 `:872` `invocable_profiles()`（`@` 真消费面），渲染在 `nt_tui_app.rs:3233` `render_completion_app`（标题 `"补全（@）"` `:3282`）⇒ **不列 `/` 命令**。
- `/` 命令无补全面板：`nt_tui_app.rs:1947-1954` 行首 `/` 直接进 `app_slash`。

可用的真实生产消费者（**唯一**）：

| 项 | 位置 | 符号 |
|---|---|---|
| 消费者 | `neotrix-core/src/l1_action/nt_tui_app.rs:3723` | `fn help_lines() -> [&'static str; 8]` |
| 其生产消费点 | `:3740` `render_help_app`（帮助窗渲染）、`:3201` `render_launchpad_app`（命令板 tips 轮转） | 两者都进生产渲染路径 |
| 其测试消费点 | `:3876` `test_help_covers_all_slash_variants`、`:3880` `assert_eq!(help_lines().len(), 8)` | 改返回类型必须同改 |
| 与 `UI_COMMANDS` 的关系 | `:536` `SLASH_COMMANDS = nt_neocode_rules::UI_COMMANDS` | 分组时可直接用同一张表 |

⇒ **但这是「帮助文案的命令段」，不是覆盖层**：上游「运行中才分组、沉底用 subtle 样式且仍可选」在帮助文案里**只能熔炼成「永远按影响分组」的静态顺序**（无运行中/空闲态、无样式层、无可选性）。**不得**声称与上游逐字等价（施工单 §2.7 已注记，本文件复核**成立**）。

### 4.3 最小 core diff 描述

1. `nt_tui_app.rs:3723` `help_lines()` 的返回类型从 `[&'static str; 8]` 改为运行时可构造（`Vec<String>` 或 `[String; 8]`）⇒ 改 2 处消费点（`:3740` 渲染、`:3201` tips）与 1 处测试（`:3876`/`:3880`）。
2. 命令段（现 `:3729-3731` 三行硬编码 `/` 列表）改为：**按 `group_for_overlay(UI_COMMANDS)` 的分组顺序**输出——无害组在前、影响组沉底。
3. 失败表现：`impact_of` 返回 `None`（未登记）⇒ **不静默丢命令**，按 `Unknown` 归入影响组（沉底）或直接跳过并留痕；建议选后者 + 测试钉死。
4. 同步改 `help_lines()` 里其它两行对 Ctrl+C 的描述（现 `:3726` 写「Ctrl+C/D 结束」，#17 改阶梯后这句文案会**失真**）⇒ #16 与 #17 的 diff 在同一行上**相撞**，必须同批改文案。
5. 用户可见文案变更 ⇒ 交接里写明。

### 4.4 判据命令 + 变异证据

```bash
cargo test -p nt-neocode-rules nt_neocode_gate
cargo test -p neotrix --lib nt_tui_app
```

| 变异 | 必须见红 |
|---|---|
| `group_for_overlay` 去掉「无害在前」分区 | `harmless_commands_stay_on_top` |
| `group_for_overlay` 用 `sort_by_key` 破坏组内稳定序 | `grouping_preserves_input_order_within_group` |
| `impact_of` 的 `None` 回落成 `Some(Harmless)` | `unregistered_command_is_not_harmless` |
| `CMD_IMPACTS` 删掉 `/model` 一行 | `cmd_impact_table_is_closed_over_ui_commands` |
| core：`help_lines()` 改回硬编码字符串 | `help_command_segment_lists_all_ui_commands` |
| core：`help_lines()` 只按 `UI_COMMANDS` 原序输出、不分组 | `help_lists_harmless_before_impacting` |

### 4.5 量级与风险

- 量级：**S（rules）＋ M（core：改一个函数的返回类型 + 2 处渲染消费 + 1 处测试 + 文案）**。
- 风险：①「运行中才分组」被熔炼成静态分组（须如实注记）；②`CMD_IMPACTS` 是人写表 ⇒ 靠闭包断言兜；③`CmdImpact::Gated` 可能整档为空（死变体）；④改 `help_lines()` 返回类型牵动 4 处；⑤**与 #17 文案相撞**（`:3726`）。

---

## 5. #17 Ctrl+C / Ctrl+D 四段阶梯

### 5.1 rules 侧签名

落点：**新建** `crates/nt-neocode-rules/src/nt_neocode_ctrlc.rs`（输入簇 ⇒ 登记进 `crates/nt-neocode-rules/src/lib.rs:70-81` 的输入簇 `mod` 块，并在 `:125-140` 再导出块补一行）。

```rust
#[derive(Clone, Copy, Debug, Default)]
pub struct CtrlCContext {
    pub turn_running: bool,
    pub interrupt_settling: bool,
    pub input_selection: bool,
    pub input_non_empty: bool,
    pub empty_presses: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CtrlCAction { InterruptTurn, ForceExit, CopySelection, ClearInput, Exit, Noop }

pub fn ctrl_c_step(ctx: &CtrlCContext) -> CtrlCAction;
```

依赖的既有类型：**无**（零依赖的纯函数）⇒ 与 `nt_neocode_esc.rs:50` `EscAction` / `:80` `EscContext` / `:124` `esc_step` 同形（可对照抄结构，但**不可抄「镜像不调用」的做法**，见 §2.1）。

复核与施工单的**两处偏差**：
1. 优先级表（施工单 §5.3）把 `input_selection` 排在 `input_non_empty` 之前 ⇒ 选区优先（Q1 裁决建议）⇒ 与上游句序「clear non-empty idle input; **while idle with a selection …, copy it**」相反。**上游句序自相矛盾**（有选区 ⇒ 文本必非空）⇒ 采「选区优先」是**裁决**，不是推导；须在模块 doc 里写明裁决依据（上游把选区条款加粗并要求 selection kept for editing）。
2. `empty_presses` 计数器模型（Q3）⇒ 与 `nt_neocode_esc.rs:42` `DOUBLE_ESC_MS = 300` 的**时钟模型不同**（上游写 "double-tap" 给 Esc、只写 "press twice" 给 Ctrl+C，且上游给数值的地方都给了）⇒ 必须在模块 doc 里注记这是**有意**的模型差异。
3. 追加一条：`Ctrl+D` 与 `Ctrl+C` **同一条阶梯**（上游 `interaction.en.md:25`）⇒ `ctrl_c_step` 对两者返回同一动作，**不需要第二个函数**（不要造 `ctrl_d_step`，否则是第二定义漂移）。

### 5.2 core 侧生产消费者：**有（但只有两段在生产可达）**

| 项 | 位置 | 说明 |
|---|---|---|
| 待改臂 | `nt_dialogue_tui.rs:596` `(KeyCode::Char('c'), true, _) \| (KeyCode::Char('d'), true, _) => TuiKeyOutcome::Finish` | 今天**一刀切**：不管在不在跑、输入空不空、有没有选区，一律 `Finish` |
| `Finish` 的下游 | v1 `nt_dialogue_tui.rs:1599`（`== Finish` => `break`，结束本轮输入）；v2 `nt_tui_app.rs:1969-1971`（`Finish` => `app.finish_input(rep_tx)`） | 改臂即改两端 |
| 更早的抢占者（不得被抢） | v2 预览卡 `:1793`（`Ctrl+C` 关预览，不透传）；v1/v2 vim 门 `:543` -> `:1181` `VimKey::CtrlC`；v2 vim 前置门 `:1872` -> `:1985` `vim_key_reachable` | vim 下 Ctrl+C 走 vim（上游 #86），新阶梯必须在门**之后** |
| 投影函数范式 | `nt_dialogue_tui.rs:491` `esc_context_for(state) -> EscContext`（纯函数，同层可测） | 新增 `ctrl_c_context_for(state) -> CtrlCContext` 与之并列 |
| **生产可达性审计** | `turn_running` 生产恒 false（`set_turn_running` 唯一调用点是测试 `:2438`）⇒ `InterruptTurn` / `ForceExit` 两段**生产不可达**；`input_selection` 仓内无选区模型（`:497` 硬编码 false）⇒ `CopySelection` **生产不可达** | ⇒ **只有 `ClearInput` / `Exit` 两段生产可达**；`Exit` 还要求「空输入连按两次」计数器先落地 |
| 现有会被打破的测试 | `nt_dialogue_tui.rs:2177` `test_vim_ctrl_c_clears_draft`（vim 优先，必须仍绿）；`nt_tui_app.rs` 无 Ctrl+C 直接测试 | 另需新增「一次 Ctrl+C 不再 Finish」的用例（证明行为真被改掉） |

### 5.3 最小 core diff 描述

1. `nt_dialogue_tui.rs:596` 臂从「一刀切 `Finish`」改为「投影状态 -> `ctrl_c_step` -> 按动作分派」。
2. `ClearInput` 分支：把 `state.input` 推入 `state.history` 后清空 `state.input`/`state.cursor`，`hist_idx = None` ⇒ 与 Esc 臂 `:589-592` 同律（**复用既有语义，别造第二套**）。
3. `Exit` 分支：**空输入连按两次**才 `TuiKeyOutcome::Finish`；第一次按只记计数 ⇒ 计数存 `NtTuiState` 新字段 `empty_ctrl_c_presses: u8`（`#[serde(default)]`，`:96`/`:102` 同款写法）。
4. `InterruptTurn` 分支：清 `state.turn_running`（置 false）+ 置新字段 `interrupt_settling: bool`（`#[serde(default)]`）⇒ **但这两段生产不可达**（§5.2）：要么让 App 层真的去置 `turn_running`，要么**删掉这两段分支**（不留死分支，施工单 §风险表已写这条兜底）。
5. `CopySelection` 分支：**只产意图**（如 `[copy]` 占位或实录一行），**不得**声称已复制（真剪贴板属真机格，清单 #245 判不可接）⇒ 该分支同样因无选区模型而不可达 ⇒ 若不造选区模型，**建议整段删掉**。
6. 行为变更登记：`Ctrl+C` 从「一次退」变「空输入按两次退」⇒ 保留 `Ctrl+Q`（`nt_tui_app.rs:1782`）作显式退出键（不动）；`status_line`（`nt_dialogue_tui.rs:379`）与 `help_lines`（`nt_tui_app.rs:3726`）里「Ctrl+C/D 结束」的文案必须同批改。

### 5.4 判据命令 + 变异证据

```bash
cargo test -p nt-neocode-rules nt_neocode_ctrlc
cargo test -p neotrix --lib nt_dialogue_tui
cargo test -p neotrix --lib nt_tui_app
```

| 变异 | 必须见红 |
|---|---|
| 删掉 `interrupt_settling` 分支 | `second_press_while_settling_forces_exit` |
| `input_selection` 与 `input_non_empty` 两分支互换顺序 | `idle_with_selection_copies_and_keeps_selection` |
| `empty_presses >= 2` 改 `>= 3` | `empty_input_second_press_exits` |
| 删掉 `turn_running` 分支 | `working_press_interrupts` |
| core：`:596` 臂改回一刀切 `Finish` | core 段 3 条（一次不 Finish / 两次才 Exit / 工作中不结束本轮）同时红 |
| core：把新臂插到 vim 门 `:543` **之前** | `ctrl_c_in_vim_normal_still_clears_draft`（现有 `:2177`） |
| core：把 `Ctrl+C` 分派插到 v2 预览臂 `:1793` **之前** | v2 预览卡 Ctrl+C 行为变（需新增用例钉死） |

### 5.5 量级与风险

- 量级：**S（rules，约 120 行含 7 条测试）＋ M（core：1 个臂 + 2 个状态字段 + 1 个投影函数 + 文案 2 处）**。
- 风险：①**最大行为变更**（一次退出 → 两次退出）⇒ 必须在交接显式声明；②`InterruptTurn`/`ForceExit`/`CopySelection` 三段**生产不可达**（宿主无事实）⇒ 建议**同批只接可达的两段**（`ClearInput` + `Exit`），其余留规则侧但**不接线**（或在宿主补齐事实后再接）；③vim 优先（`:1181`）与 v2 预览优先（`:1793`）必须不破；④`empty_presses` 的计数在**任何其它按键**后要不要清零（上游未说）⇒ 裁决点。

---

## 6. #20 Ctrl+B 侧栏三态焦点机

### 6.1 rules 侧签名

落点：**扩现有** `crates/nt-neocode-rules/src/nt_neocode_sidepanel.rs`。

```rust
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum SideFocus { #[default] Closed, Chat, Panel }

pub fn focus_step(cur: SideFocus, split_available: bool) -> Option<SideFocus>;
pub fn is_open(f: SideFocus) -> bool;
```

依赖的既有类型：`SPLIT_MIN_COLS: u32 = 93`（`:21`）、`CHAT_MIN_COLS`（`:24`）、`PANEL_MIN_COLS`（`:27`）、`SidePanelGeom`（`:31`）、`split(total_cols, divider, zoomed) -> Option<SidePanelGeom>`（`:43`）。
- 复核结论：草案**成立**。两条硬约束：
  1. `split_available` **必须是 `split()` 的结论**（`split(...).is_some()`），不要另写阈值判断（否则两处 93 漂移）。
  2. `focus_step` 的输入 `cur` 必须是**真源**（见 §6.2 的双真源问题），不能读 `show_sidebar` 布尔。

### 6.2 core 侧生产消费者：**有**

| 项 | 位置 | 说明 |
|---|---|---|
| Ctrl+B 唯一生产臂 | `nt_dialogue_tui.rs:976` `Action::SidePanel`（`state.show_sidebar = !state.show_sidebar`） | 路径：`:555` 改键表派发 -> `:556` `apply_keymap_action` -> `:976`。默认绑定 `keymap.rs:225` `("ctrl+b", Action::SidePanel)`。⚠ **Ctrl+B 的内置臂已于 2026-10-18 摘除**（注释 `:611-614`）⇒ `:976` 是**唯一**生产路径 |
| F2 别名臂 | `nt_dialogue_tui.rs:615` `(KeyCode::F(2), _, _) => state.show_sidebar = !state.show_sidebar` | F2 不在改键表（DESIGN §T9-2），是**独立内置臂** ⇒ 与 Ctrl+B **两条路径**，语义要同改否则分叉 |
| 几何消费（v2） | `nt_tui_app.rs:3112` `sidebar_geom(state, total_cols)`；`:3113` 判 `show_sidebar`；`:3118` 调 `sidepanel_split(total, divider, state.sidebar_zoomed)`；`:3061` 渲染时调 | `split()` 的 93 阈值在这里生效 ⇒ 窄端自动不分栏 |
| 几何消费（v1） | `nt_dialogue_tui.rs:1628-1633`：`let wide = area.width >= 100;` + `if state.show_sidebar && wide` | ⚠ **v1 用硬编码 100，不走 `split()`** ⇒ 与规则 crate 的 93 **不一致** ⇒ #20 若要求「≥93 列才分栏」，v1 侧也要改（要么 v1 也调 `sidepanel_split`，要么如实注记 v1 仍是 100） |
| 现有测试 | `nt_dialogue_tui.rs:3257` `test_ctrl_b_toggles_sidebar`（断言「再按回原态」）| 三态化后**该测试必红**（Closed->Panel->Closed 两次按回原态其实仍成立，但 `Panel->Closed` 后第三次按会回 `Panel` ⇒ 断言要重写）；另有 `nt_tui_app.rs:5905-5917` 几何测试（`:5906` 断言 92 列不分栏、`:5907` 93 列分栏、`:5917` 关侧栏无几何） |
| 状态真源 | `state.show_sidebar: bool`（`:75`，`#[serde]` 无 default ⇒ 旧检查点必有该键，`:2683` 的老 JSON 里就是 `"show_sidebar":false`）；默认值 `true`（`:295`） | **双真源风险**（见 §6.3 第 4 点） |

### 6.3 最小 core diff 描述

1. `NtTuiState` 新增 `#[serde(default)] pub sidebar_focus: SideFocus`（`SideFocus` 需 `serde` 派生 ⇒ **规则 crate 类型要加 `serde` 派生**，或 core 侧存 `u8` 枚举再投影；`nt-neocode-rules` 已依赖 `serde_json`，`Keymap` 已带 serde 派生（`keymap.rs:196`）⇒ 加派生可行）。
2. `nt_dialogue_tui.rs:976` `Action::SidePanel` 臂改为：算 `split_available` -> `focus_step(state.sidebar_focus, split_available)` -> 写回 `sidebar_focus` -> 同步 `show_sidebar = is_open(new_focus)`。
3. `nt_dialogue_tui.rs:615` F2 臂同改（Q4 裁决：**同走三态**，否则同一动作两套语义）。
4. **真源裁决（必须做，否则状态机自相矛盾）**：`sidebar_focus` 为真源，`show_sidebar` 降级为**兼容字段**（`#[serde(default)]` ＋ 加载时归一：`sidebar_focus` 缺省时由 `show_sidebar` 推出 `Chat`/`Closed`）。⚠ 默认值 `show_sidebar = true`（`:295`）⇒ **新字段缺省不能是 `Closed`**（否则启动态从「开」变「关」＝行为变更）⇒ `SideFocus` 的 `#[default]` 应为 `Chat`（或加载归一时以 `show_sidebar` 为准）。
5. `split_available` 的**按键时刻事实**：v2 `app_key` 拿不到宽度（§2.3）⇒ 需新增宿主事实，二选一：
   - (a) `NtTuiApp` 加缓存宽度字段，在 `draw_app_core`（`:3038`/`:3040` `area.width`）每帧写入，`app_key`（`:1773`）读取；
   - (b) 在 `app_main_loop`（`:1712`）读键前用 `terminal.size()`（仓内已有先例 `:2773`）算一次并传进 `app_key`。
   v1 侧对应：`nt_dialogue_tui.rs:1592-1603` 的事件循环里 `terminal.size()`（v1 已有 `terminal` 变量）。
6. 「仅 fullscreen 才分栏」这半条**接不了**（仓内无 fullscreen/行内模式，清单 #231 判不可接）⇒ 只落「≥93 列」半条，**须如实注记，不得声称等价**。
7. `Alt+Z`（`Action::ZoomPanel` `:980`）不动（一个管焦点态、一个管缩放态），但要确认缩放态在 `Closed` 时无意义（上游说 zoom 的是「active」侧栏）。

### 6.4 判据命令 + 变异证据

```bash
cargo test -p nt-neocode-rules nt_neocode_sidepanel
cargo test -p neotrix --lib nt_dialogue_tui
cargo test -p neotrix --lib nt_tui_app
```

| 变异 | 必须见红 |
|---|---|
| `focus_step` 里 `Panel -> Panel`（不关） | `focus_cycle_closed_to_panel_to_closed` |
| `focus_step` 去掉 `split_available` 守卫 | `focus_is_noop_when_split_unavailable` ＋ core `ctrl_b_noop_on_narrow_terminal` |
| `Chat -> Closed`（把「聚焦右列」写成「关闭」） | `focus_from_chat_goes_to_panel` |
| core `:976` 臂改回 `!state.show_sidebar` | core `ctrl_b_advances_side_focus` |
| core 只改 `:976` 不改 `:615` F2 | core `f2_alias_behaves_same_as_ctrl_b` |
| 去掉 `show_sidebar` ↔ `sidebar_focus` 的归一 | core `sidebar_focus_and_show_sidebar_never_disagree`（建议新增） |
| 加载归一写反（`show_sidebar` 覆盖 `sidebar_focus`） | 同上（**双真源**核心用例） |

### 6.5 量级与风险

- 量级：**S（rules）＋ M（core：1 个状态字段 ＋ 2 个臂 ＋ 1 个宽度事实 ＋ 归一逻辑 ＋ 2 处测试改写）**。
- 风险：①**双真源**（`show_sidebar` 与 `sidebar_focus`）——本条最大风险，必须定真源 + 加载归一；②**默认值冲突**（`show_sidebar` 默认 `true` ⇒ 新枚举 `#[default]` 不能是 `Closed`）；③`split_available` 缺宿主事实 ⇒ 须新增宽度缓存（改动面比施工单设想的大一行）；④**v1 用 100 列、规则用 93 列**（`:1628` vs `nt_neocode_sidepanel.rs:21`）⇒ v1 要么改用 `split()`、要么注记；⑤`F2` 别名语义分叉；⑥「仅 fullscreen」半条接不了。

---

## 7. 文件归属核对（2026-10-21 14:21 复跑）

### 7.1 本单要动的 6 个文件（+ 1 个新建）

| 文件 | `git status --porcelain` | `find -mmin -10` | mtime | 判定 |
|---|---|---|---|---|
| `crates/nt-neocode-rules/src/nt_neocode_held.rs` | 空（干净） | 0 | 10-20 20:52 | **可动** |
| `crates/nt-neocode-rules/src/nt_neocode_gate.rs` | 空（干净） | 0 | **10-21 14:02** | **可动但需声明**：30 分钟内被他窗批量触碰过（同一批次还有 `nt_neocode_complete.rs`、`nt_neocode_vim.rs` 均 14:02），该窗 13:48 刚提交过 `6f4e29cb8`（动了本文件 1 行）⇒ 开工前须再跑 `-mmin -10` 并声明文件归属 |
| `crates/nt-neocode-rules/src/nt_neocode_sidepanel.rs` | 空（干净） | 0 | 10-20 19:32 | **可动** |
| `crates/nt-neocode-rules/src/lib.rs` | 空（干净） | 0 | 10-21 08:24 | **可动** |
| `crates/nt-neocode-rules/src/nt_neocode_ctrlc.rs`（**新建**） | 不存在 | - | - | **可动**（新建不与别窗撞） |
| `neotrix-core/src/l1_action/nt_dialogue_tui.rs` | 空（干净） | 0 | 10-21 12:35 | **可动**（约 1h45m 未被动过） |
| `neotrix-core/src/l1_action/nt_tui_app.rs` | 空（干净） | 0 | 10-21 12:35 | **可动**（同上） |

⇒ **本单 6+1 个文件全部干净**（`git status --porcelain -- <6 文件>` 实测输出为空），**没有他窗未提交 WIP**。

### 7.2 他窗当前确实在写的文件（**本单不碰**）

`find neotrix-core/src crates -name '*.rs' -mmin -10` = **3**：`nt_core_bank`… 实测为
`neotrix-core/src/entry/sysops.rs`（14:11:48）、`neotrix-core/src/l1_action/nt_act/nt_act_trade/tree_dispatch.rs`（14:13:30）、`neotrix-core/src/l5_cognition/nt_crystal_core/nt_persona_decision.rs`（14:10:28）。
`-mmin -30` = **18**（含 `crates/nt-neocode-rules/src/{nt_neocode_complete,nt_neocode_vim,nt_neocode_gate}.rs` 三个 14:02:32）。

`git status --porcelain` 全仓 **310** 条（`crates/nt-neocode-rules/` 下只有 `nt_neocode_markdown.rs` 一条 ` M`；`nt_io_neocodex/` 下 `mod.rs`、`agent/mod.rs`、`agent/nt_agent_tests.rs` 三条 ` M`；其余为 `l1_action` 下大量 `mod.rs` 的 ` M`）。
⇒ **本单不碰**：`nt_io_neocodex/` 三个文件、`nt_neocode_markdown.rs`、以及 `l1_action` 下那批 `mod.rs`（含 `nt_l1_action/mod.rs` 与 `nt_act/**/mod.rs`）。

### 7.3 提交纪律（AGENTS.md）

- 共享工作树：`git commit --only <本单文件...>`，**提交后必须 `git log -S` 自查归属**。
- `--only` 取的是**工作树**内容 ⇒ 同文件里若有他窗 WIP 会被一并带走 ⇒ 本单 6 个文件当前干净，但 `nt_neocode_gate.rs` 14:02 刚被碰过 ⇒ **提交前重跑 `git diff --stat` 看该文件是否出现非本会话改动**。

---

## 8. 顺序建议

### 8.1 只能「rules 侧自测」就落地的：**没有一条**

四条里 **#16 的 rules 侧（`CmdImpact`/`CMD_IMPACTS`/`impact_of`/`group_for_overlay`）与 #20 的 rules 侧（`SideFocus`/`focus_step`/`is_open`）可以纯函数自测**，但它们**都不是「只改 rules crate 就算完」**：

| 条目 | 能否只做 rules 侧 | F9 债 |
|---|---|---|
| #6 `take_latest` | ❌ 必须与 core 同批（否则是**纯零消费** `pub` 项，且是本单唯一一条**连注释镜像都还没有**的项） | 新增 1 个零消费 `pub`（自由函数）+ 1 个（若加 `HeldQueue` 方法）⇒ 建议不加方法（§3.1(b)） |
| #16 `group_for_overlay` 等 4 项 | ⚠ rules 侧可单测，但**必须与 core 的 `help_lines()` 同批**（否则 4 个零消费 `pub`） | 新增 4 个零消费 `pub`（`CmdImpact`、`CMD_IMPACTS`、`impact_of`、`group_for_overlay`） |
| #17 `ctrl_c_step` 等 3 项 | ⚠ 同上，必须与 core 的 `:596` 臂同批 | 新增 3 个零消费 `pub`（`CtrlCContext`、`CtrlCAction`、`ctrl_c_step`） |
| #20 `SideFocus`/`focus_step`/`is_open` | ⚠ 同上，必须与 core 的 `:976`/`:615` 臂同批 | 新增 3 个零消费 `pub` |

⇒ **推荐口径**：**Stage 1（rules）与 Stage 2（core）同一个提交**（施工单 §6.4 路线 a）⇒ 提交时零消费项为 0。
若必须拆（路线 b）：`plugins/scripts/unwired-spec-baseline.txt` 基线 195 -> 约 195+11=206（按上面计数：1+4+3+3 = 11 项），**逐条写明勿删理由**（登记 ≠ 赦免）。
路线 c（拆且不登记）⛔ 违规，且 `check_capability_liveness.py` 虽不扫 rules crate，**人工普查会看见**。

### 8.2 必须与 core 同批的理由（实证）

仓内已有 **3 个同族零消费项**（§2.1）：`HeldQueue`、`esc_step`、`gate::decide` ⇒ 它们都是「规则写好 + core 手写镜像 + 注释说对齐」的产物 ⇒ 若本单再照抄这个形态，**四条会再产 4 组零消费项**，比现状更差。

### 8.3 推荐施工顺序（同一提交内）

1. 先落 rules 四组纯函数 + 每组 3~7 条用例（红 -> 绿）。
2. 立刻落 core 接线（**同一提交内**，不留中间态）：`nt_dialogue_tui.rs` 的 4 处臂（`:619` 前插 Alt+Up、`:596` 阶梯、`:976`/`:615` 三态）+ `nt_tui_app.rs` 的 `help_lines()` 分组 + 宽度事实。
3. 跑判据：`cargo test -p nt-neocode-rules` ＋ `cargo test -p neotrix --lib nt_dialogue_tui` ＋ `cargo test -p neotrix --lib nt_tui_app` ＋ `cargo check --all-targets -p neotrix`。
4. 变异探针逐条注入 -> 见红 -> **立刻还原**（探针不得在工作树停留，AGENTS.md 硬规）。
5. 收尾门：`bash plugins/scripts/check-naming.sh`（advisory）＋ `python3 plugins/scripts/ops/nt_lock_audit.py`（改了 `.rs` 必须重跑，记录带本次时间戳）＋ `python3 plugins/scripts/ops/check_unwired_spec_ratchet.py`。
6. 提交：`git commit --only <7 个文件>` -> `git log -S` 自查归属。

### 8.4 依赖顺序（同一条内的耦合）

- **#16 与 #17 共享一行文案**：`nt_tui_app.rs:3726` 的「Ctrl+C/D 结束」在 #17 改阶梯后失真 ⇒ 两条必须同批改文案，不能分两个提交。
- **#20 依赖新增宽度事实**（§6.3 第 5 点）⇒ 宽度缓存要在 `Action::SidePanel` 臂之前落地。
- **#17 依赖 #16 无关**，可独立。

---

## 9. 未能核实的点（如实说）

| # | 点 | 原因 |
|---|---|---|
| 1 | **#16 的「影响分级」每条命令的真实语义** | `CMD_IMPACTS` 是**产品/语义裁决**，代码里只能读到 `dispatch_slash`（`nt_tui_app.rs:539`）的枚举映射，**读不出「无害 / 有门 / 打断 / 替换 / steer」这五档**；且上游 L307 的四档在仓内**没有一一对应**（仓内无「需确认才执行」的门控命令 ⇒ `Gated` 很可能整档为空） |
| 2 | **上游「运行中才分组」的动态性** | 仓内候选消费者（帮助文案）**常驻** ⇒ 只能落静态分组（熔炼，非等价） |
| 3 | **#17 的「打断仍在落定」在宿主怎么置位** | 仓内 `turn_running` 生产恒 false（`set_turn_running` 唯一调用点是测试 `:2438`）⇒ **没有任何生产代码会去置 `interrupt_settling`** ⇒ `ForceExit` 分支要么死、要么要连带把 `turn_running` 的生产置位一起造（成本超出本批） |
| 4 | **#17 的「选区」在宿主怎么表达** | 仓内**无选区模型**（`:497` 硬编码 false；两文件 `selection` 命中 2/1 且无关）⇒ `CopySelection` 分支不可达，且**优先级裁决（选区优先 vs 清输入优先）无法用代码事实裁决** |
| 5 | **#6 的草稿合并语义（替换 vs 互换）** | 上游 L14/L310 未说；只能按施工单 Q2 建议（互换）**推断** |
| 6 | **#6 的 held 在生产何时非空** | 取证结论：**永远不非空**。`state.held` 的两处 `push`（`nt_dialogue_tui.rs:578`、`:680`）都在 `if state.turn_running` 之内，而 `turn_running` 生产恒 false（`set_turn_running` 唯一调用点是测试 `:2438`）⇒ **生产中 held 队列恒空** ⇒ #6 接线后 Alt+Up 恒无操作 ⇒ 须**同批**把 `turn_running` 的生产置位补上（App 层 turn 起停时调 `set_turn_running` `:344`），否则本条是半落地 |
| 7 | **v1 与 v2 的宽度阈值不一致（100 vs 93）该改哪边** | 是产品裁决，不是取证能定的 |
| 8 | **上游 `Ctrl+C` 的剪贴板腿** | 真剪贴板属真机格（清单 #245 判不可接）⇒ 本单只产意图，**未取证** |
| 9 | **`nt_io_neocodex/` 目录下是否有可复用的「撤回确认」/「未投递」原语** | 上一轮施工单已列为未核实项；本轮**仍未逐文件核对**（该目录有他窗 WIP，只做了入口级检索）⇒ #6 的落点可能更小 |
| 10 | **cargo 判据未实跑** | 本子窗 ⛔ 不跑 cargo ⇒ §3.4/§4.4/§5.4/§6.4 的命令是**待跑**，不是实测输出 |

---

## 10. 结论（最短版）

- **四条的生产消费者全部存在**（不是「仓内暂无生产分支」）：#6 -> `nt_dialogue_tui.rs:619` 前；#16 -> `nt_tui_app.rs:3723` `help_lines()`（**但不是覆盖层，是帮助文案**）；#17 -> `nt_dialogue_tui.rs:596`；#20 -> `nt_dialogue_tui.rs:976` + `:615`。
- **本单 6+1 个文件全部干净**（`git status` 空、`-mmin -10` 为 0）；他窗在写 `sysops.rs` / `tree_dispatch.rs` / `nt_persona_decision.rs`，**本单不碰**。
- **四条都不建议「只做 rules 侧」**：仓内已有 3 个同族零消费项（`HeldQueue`/`esc_step`/`gate::decide`）⇒ 照抄「镜像不调用」的形态会再造 11 个零消费 `pub` 项 ⇒ **rules + core 必须同一提交**。
- **三处施工单未展开的宿主事实缺口**（本文件新增）：`turn_running` 生产恒 false（#17 两段不可达）、仓内无选区模型（#17 一段不可达）、按键时刻拿不到终端宽度（#20 需新增宽度事实）。
- **最硬的一条新增证据**：`nt_neocode_esc::esc_step` **生产零消费**（Esc 臂是手写镜像）⇒ 施工单 §5.2「同族已吸、已有消费面」不成立 ⇒ 新阶梯必须**真调用**。
- **第二条最硬的新增证据**：`turn_running` 生产恒 false ⇒ ①`state.held` **生产恒空**（两处 `push` 都被它守着）⇒ #6 接线后 Alt+Up 恒无操作；②#17 的 `InterruptTurn`/`ForceExit` 恒不可达 ⇒ **两条的「宿主事实」缺口是同一个洞**，须同批补 `set_turn_running` 的生产置位（v2 `app_key`/`app_main_loop` 侧）。

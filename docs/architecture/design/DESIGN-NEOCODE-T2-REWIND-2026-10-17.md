# DESIGN — neocode T2 Rewind/撤销闭环（2026-10-17）

> Tier2（先读后裁 → 本设计 + 接线）；真源 = `NEOCODE-FIRST-TIER-BENCHMARK-2026-10-17.md` T2 段。
> 前置：T3 已裁决「回合（轮）唯一持有者＝drive」（`DESIGN-NEOCODE-T3-COMPACT-2026-10-17.md` §T3-8）
> ⇒ T2 只剩「UI 侧回合索引缺口」+ 三纯部接线，本设计结案之。

## §T2-1 侦察事实（全部实读，file:line 在案）

1. **v2 Esc 处理单点** = `nt_tui_app.rs` `app_key`（:946）：① 工作相拦截（`demands.is_empty() && picker.is_none()`，
   Esc/空 Enter ⇒ `cancel.store(true)` ＋ 实录「…已请求中断当前问答…」；**非终态**——`cancel` 经
   `NtUiSink.cancelled()` 被 `nt_crystal_task_fusion.rs:719/:1033` 消费）→ ② picker 分支 → ③ `apply_key`
   （v1 编辑器机，Esc 臂 :490：help 关 → 中断保持 → 清稿进历史 → 空 ⇒ `Finish`＝空回发出 ⇒ Stalled）。
2. **`esc_step` 阶梯的结构冲突**：第 8 级 `turn_running ⇒ InterruptAndHold` 先于第 10 级
   `双击+空输入 ⇒ Rewind`（`nt_neocode_esc.rs:162-174`）⇒ 上游 rewind 槽位＝「**空闲**+空输入+双击」；
   而 v2 该槽位被「空 Esc ⇒ Finish」占用（首击即终态、双击第二击到不了）⇒ **忠实阶梯接管与既有
   结束语义互斥**，须独立裁决（本设计 §T2-6 记 defer + 改判条件，不硬接）。
3. **零覆盖**：v2 Esc 无任何测试；v2 无 rewind/UndoStack 痕迹；`held` 在 v2 零消费（⛔ 勿接回填，R-P79）。
4. **`rewind_boundary`/`preview_rewind`**（`nt_neocode_gate.rs:187/:218`）：boundary＝包含消息的**轮起点**；
   `None`＝硬限制（*cannot rewind past the first message*）或无可回退。`RewindPreview{replayed, dropped_turns}`。
5. **`UndoStack<T: Clone>`**（cap 100）：vim 先例 `UndoStack<VimSnapshot>`；`Default` ＝ cap 100。
6. **回合边界的数据源**：`UiEvent::Demands`（工作线程 → UI，每轮呈一窗，:755）＝ drive 轮在 UI 的投影；
   `finish_input`（:796）＝ 一次呈递（`collected` raw 行 → `parse_lines` → 发回）。
7. `Instant` 已在 v2 导入（:65）；主循环 100ms tick（:920）可为双击提供时钟。

## §T2-2 裁决一：双击 Rewind 挂「先于各臂的加法臂」

- 位置：`app_key` 顶部（Ctrl+Q 之后、工作相拦截之前）。
- 触发条件（**全部**满足才消费）：`code==Esc` ∧ 距上次 Esc < `DOUBLE_ESC_MS` ∧ `input` 去空白为空 ∧ `try_rewind()` 成功。
- 否则**逐字节落回原臂**（单击全臂零变更）——这就是验收「Esc 阶梯与既有取消语义不互吞」的**形式化**：
  新臂只有在「双击且可回退」时抢先；单击、双击但不可回退 ⇒ 行为与今日完全相同。
- 每次 Esc（任意臂）先记 `last_esc_ms`（monotonic ms，主循环 `t0.elapsed()` 提供；测试注入字面量）。
- **可达性矩阵（实证推演，写死备查）**：成功回退要求双击的**第一击**完成的是**非终态臂**（否则第二击到不了）且镜像满足 ≥2 轮。
  - ① **稿件双击**（主路径）：输入非空 ⇒ 首击＝清稿进历史（`apply_key`，非终态）→ 快速第二击（输入已空）⇒ 回退上一批次 ✓；
  - ② **选择器双击**：首击＝关选择器（非终态）→ 第二击 ⇒ 回退 ✓（镜像条件同）；
  - ③ **首窗前工作相双击**：首击＝取消（非终态）→ 第二击，但首窗前 `messages` 恒空 ⇒ 静默落回原臂（臂保留，零噪声）。
  - ⛔ **空输入（有窗、无稿）直接双击不可达**：首击＝既有 `Finish`（空回发出 ⇒ Stalled，终态），第二击到不了——这是「上游 rewind 槽位被 Finish 占用」的具体形态；**本设计不改该终态臂**（＝「不互吞」），改判条件见 §T2-6。
- 为什么挂这里而不是 `esc_step` 空闲槽位：见 §T2-1.2 + 上表；上游窗口常量 `DOUBLE_ESC_MS` 复用，判据同式（`esc_step` 第 10 级同式）。

## §T2-3 裁决二：UI 侧回合镜像（谁持回合＝drive，此处只镜像，不篡）

`NtTuiApp` 私有瞬态字段（**不进 checkpoint**，`/resume` 后重建为空——如实声明）：

| 字段 | 语义 | 写入点 |
|---|---|---|
| `messages: Vec<String>` | 已呈递用户消息（**raw collected 行**，发送时的原样文本） | `finish_input`（非空时） |
| `turn_starts: Vec<usize>` | 各回合首条消息下标（messages 空间） | `on_event(Demands)`：`push(messages.len())` |
| `undo: UndoStack<Vec<String>>` | 每次呈递批次（撤一步＝`undo()`） | `finish_input`（同 messages，同一批次） |
| `last_esc_ms: Option<u64>` | 双击时钟 | `app_key` 每次 Esc |

- **raw 行而非 `parse_lines` 后的 `NtHumanReply`**：raw 行含 `ok xxx` / `no xxx` / 自由文本的**原文形**，
  回填后可经同一 `parse_lines` 管线无损重发；`reply.text` 会丢 `ok/no` 前缀（实证：`:69-88`）。
- 空呈递（空回＝Stalled 语义）**不入**镜像（空回不是消息）。

## §T2-4 契约伪码

```text
app_key(..., now_ms):
    dbl = last_esc_ms.map_or(false, |p| now_ms - p < DOUBLE_ESC_MS)   // saturating
    if code == Esc: last_esc_ms = now_ms
    if code == Esc && dbl && input.trim().is_empty() && try_rewind(): return false
    …原臂原样（工作相拦截 / picker / apply_key）…

try_rewind() -> bool:                       // true = 已消费（含提示行）；false = 无声落回原臂
    if messages.is_empty(): return false                      // 还没呈递过：不消费不提示
    idx = messages.len() - 1
    match preview_rewind(idx, &turn_starts):
        None -> push("⋯ 已到最早一轮，不能继续回退（不能回退到首条消息之前）"); return true
        Some(p) ->                                            // p.replayed / p.dropped_turns 入提示行
            batch = undo.undo() ?? { push("⋯ 回退记录超上限，文本未回填"); return true }
            messages.truncate(len - batch.len())
            turn_starts.retain(s < messages.len())            // 丢掉起点越尾的轮
            input = batch.join("\n"); cursor = 末尾
            push("⋯ 已回退：重放 {p.replayed} 条历史、丢弃 {p.dropped_turns} 回合（{n} 条消息已回填输入区）")
            return true

finish_input():
    raw = take(collected); replies = parse_lines(&raw)
    if !raw.is_empty(): messages.extend(raw.clone()); undo.push(raw)
    …发回（原样）…
```

## §T2-5 回退语义（如实声明与 CC 的差异）

- **只回退「呈递索引＋输入区」**：drive 层**不可撤回**（一轮一经运行不可 un-run；本架构无会话 fork）⇒ 重发走正常通道。
- **显示实录不回滚**：transcript 是**运行记录**（drive 实际做过什么），回滚它＝用户失现场；索引与显示解耦。
- 多行批次以 `\n` 拼接回填（文本零改；编辑器/渲染多行表现留观——若渲染异常，改 `join` 符为单行等价物，判据＝重发等价性不回退）。

## §T2-6 不做清单与改判条件

| 不做 | 理由 | 改判条件 |
|---|---|---|
| `esc_step` 升为 v2 Esc 统一入口（完整阶梯接管） | 上游 rewind 槽位（空闲+空输入）被「空 Esc ⇒ Finish」占用；接管＝重排既有终态语义，需独立裁决 | 若定裁「空 Esc 改 Noop、结束轮改走 Ctrl+C/D」⇒ 可升级（`esc_context_for` 已有 v1 投影先例） |
| drive 重放 / fork | 无 fork 语义；一轮不可撤回 | 若引入会话 fork 设计 |
| `messages`/`turn_starts` 进 checkpoint | 瞬态镜像；`/resume` 后重建为空（与 vim 态同处理） | 若回退需跨 resume 存活 |
| 回填进 `held` | v2 `held` 零消费（R-P79：导出≠接入） | v2 接入 held 消费面时 |

## §T2-7 验收与探针靶

- 验收（benchmark T2）：**撤一步**（双击 ⇒ 末批次回填）／**撤到边界**（首轮 ⇒ 拒绝提示、状态不动）／
  **不互吞**（单击全臂零变更）。
- 测试（`nt_tui_app.rs` 测试模块）：
  1. `test_double_esc_rewinds_last_send`——Demands＋呈递＋双击(100ms 内) ⇒ 输入回填、`messages`/`undo` 空、实录有回退行；
  2. `test_double_esc_at_boundary_refuses`——两轮各呈一次：回退一次成功 ⇒ 再双击 ⇒ 拒绝提示且状态不动（撤到边界）；
  3. `test_esc_single_press_arms_unchanged`——工作相单击 ⇒ cancel＋中断行，镜像不动（不互吞）；窗口外双击（500ms）⇒ 不触发回退。
- **探针靶**：摘 `app_key` 的 `if code == Esc && dbl && … try_rewind()` 块 ⇒ 测试 1 红。

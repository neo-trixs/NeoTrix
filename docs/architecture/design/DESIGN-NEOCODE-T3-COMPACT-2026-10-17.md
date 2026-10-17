# DESIGN：T3 自动压缩执行器（会话轮记录折叠）

> 状态：DESIGN（未开码）。前置已就位：`nt_neocode_compact` 规划纯部（已绿）／
> `ParkedLoop` 快照（C-2 已落）／T2 侦察记（benchmark 文档 §T2）。
> 本设计回答 T3 定题：**谁折叠、checkpoint 落地、handoff note、失败回退、与 park/resume 的关系**。
> 取证方式：2026-10-17 本窗逐文件只读侦察（行号即实测；引串均在文中给出，可复跑）。

## T3-1 先破误区：本架构没有「模型上下文」可压

- **模型调用无累积消息列表**：drive 每轮 `engine.run_with_sink_parallel(goal, core, llm, sink)`
  重建 report（`nt_crystal_dialogue.rs` run_rounds :649）；模型调用逐 subtask──
  `llm.ask_stream_with_domain(&st.question, &st.domain, …)`（`nt_crystal_task_fusion.rs` dispatch :716），
  `st.question` 由 goal＋理论/图谱现组（如 :509）。**transcript 不喂模型**。
  ⇒ CC/OpenCode 式「压缩会话腾上下文窗」在我们的架构里**无对应物**（照抄即谎）。
- **上下文窗数据通路今日不存在**（防发明默认窗，R-P79 反向；T8 同类死接线教训）：
  - `NtModelCliAsk::with_context_window` 零生产消费（实测：仅单测 ＋
    `nt_loop_handle.rs` 下划线死变体 `_with_context_window`）；生产构造只设 model/timeout/workdir。
  - TUI `NtMeterState::set_context` 自述「未来接线点…（当前无调用方）」（`nt_tui_app.rs:479`）。
  - `cmd_compact` 的 used/limit 是操作员手参 CLI（`nt_neocode.rs:1779`）。

## T3-2 折叠对象＝会话轮记录（唯一真实载体）

- **「轮」＝`run_rounds` 一次循环体**。跨轮状态七元组全在 `ParkedLoop`
  （`nt_crystal_dialogue.rs:392`：`resolved`／`extra`／`transcript`／`rounds_done`／
  `breaker_streak`／`usage`／`carry`；注释原话「park 不冻结世界，只冻结立场」）。
- `transcript: Vec<String>`：轮间日记，行格式 `[round{N}-system]…`／`[round{N}-human]…`
  （:675/:732/:773 等）；环外仅 `[system]` 尾行（超轮 :844／crashed :619）。
  **对逻辑只写不读**（除 `record_outcome` 取**尾 3 行**进 Episode，:877）——
  是 park 快照与 outcome 的交付物。
- ⇒ **折叠对象＝transcript 的旧轮组**。收益口径（诚实）：**会话记录有界化**
  （park 快照／显示／传递），**不是**模型上下文回收（见 T3-1）。

## T3-3 触发源（fraction 口径声明）

- 现有**真值**：`rounds_done`（轮计数）与 `max_rounds`（usage_line 注释原话
  「预算帽（真值）」，`ntcode.rs:669`）。**fraction := rounds_done / max_rounds**
  （会话轮预算占用率）。
- **口径声明（不藏）**：这是**轮预算占用率**，不是模型上下文占用（本架构无后者，
  T3-1）。语义读法：会话将尽（≥85% 预算）时开始滑窗折叠，给记录塑形——
  与「临停止点前给会话收边」同旨（NewPart 的不可达见 T3-6）。
  未来若真实上下文占用接线（`with_context_window` 出现生产调用方），
  **换输入即可**——决策纯部零改动（回访点见 T3-7）。
- 阈值／保留数：直用纯部常量 `DEFAULT_AUTO_THRESHOLD`（0.85）／`DEFAULT_KEEP_RECENT`（10）；
  drive 增 builder `with_compact_keep(usize)`（测试缝＋未来 host 旋钮；默认 10）。

## T3-4 执行点与执行者（谁折叠）

- **位置**：`run_rounds` 循环体**尾**（`nt_crystal_dialogue.rs` :832 `usage.duration_ms` 赋值
  之后、循环 `}` :833 之前）——本轮 replies／熔断／用量全结清、下一轮未开始。
- **执行者＝drive 自身**（不是 host）：host（bin/TUI）进不去轮间——drive 是同步整段
  （`drive_with_sink` :520 起）；`NtProgressSink` 只有 subtask 级钩子
  （start/chunk/done/cancelled，`nt_crystal_task_fusion.rs:181`），**无轮边界事件**。
- **依赖方向零新增**：drive 已 `use nt_neocode_rules::{split_demands_for_round, NtBreaker, DEMANDS_PER_ROUND_CAP}`
  （:43）⇒ 直接调 `plan_compact` 是既有先例内的用法（同文件同 crate）。
- **默认开**：触发需 `present>keep(10)` 且 `fraction≥0.85`。现存驱动测试
  `NtInnerLoop::new(config, n)` 的 n ∈ {1,3,4,5}（实测枚举）⇒ 恒 `nothing-to-fold`，
  **零行为变更**；smelter 轮数 `clamp(1,10)` 同样恒不触发；仅 ntcode/TUI 用户
  `--max-rounds ≥ 11` 的长会话自动得益。不设动态开关（T8 教训：不做无人投喂的开关）。

## T3-5 executor 映射契约（伪码＋不变量）

```text
每轮尾（T3-4 位置）：
  present = transcript 中匹配 [round{N}- 前缀的轮组数
  input = CompactInput { turn_count: round,             // = rounds_done 当前值
                         fraction: round / max_rounds,
                         keep_recent: self.compact_keep,
                         threshold: DEFAULT_AUTO_THRESHOLD,
                         force: false, at_stopping_point: false }
  match plan_compact(input):
    Compact { fold_count, keep_count, checkpoint } =>
        to_remove = present − keep_count     // 本次物理移除量（= fold_count − 已折数）
        if to_remove > 0:
            transcript = fold_transcript(&transcript, to_remove, render(checkpoint))
    NoOp / NewPart => 零变更
```

- **checkpoint 行**：`[compacted] ` + `Turn::Compaction` 文本（planner 直出
  「compacted {fold_count} turns, kept latest {keep}」）。`fold_count` 因
  `turn_count=rounds_done` 而**天然累计**（语义＝「会话应折总数」），替换式更新
  ⇒ head 至多一条、through 计数单调。
- **不变量**：① 不编造被折内容（planner 契约：只记折数/保留数）；② 幂等
  （同输入重复执行结果相同）；③ 只动 `[round` 前缀行，`[system]` 行永不折；
  ④ 纯内存无 I/O。
- **新增面**（不新模块）：`nt_neocode_compact` 内增 1 个纯应用函数
  `fold_transcript(lines: &[String], to_remove: usize, checkpoint_text: &str) -> Vec<String>`
  （轮组解析＋头插/替换 checkpoint 行）＋配套单测；`NtInnerLoop` 增字段
  `compact_keep: usize`（默认 `DEFAULT_KEEP_RECENT`）＋builder。

## T3-6 失败回退 / handoff note / 与 park·resume 的关系

- **失败回退**：折叠是纯内存变换，无可失败的副作用 ⇒ **不建回滚机制**；
  唯一"回退"语义＝决策 `NoOp` 时零变更。若未来 checkpoint 独立落盘，届时才需原子写。
- **handoff note（NewPart）**：需 `at_stopping_point=true`；我们的循环里
  「工作已收敛」即 return（Converged :685），**不存在"到停止点还继续跑"的状态**
  ⇒ NewPart 当前**结构性不可达**。本次**不接线**（无条件传 true＝说谎）。
  回访点：引入「part 制会话」（收敛后原地续跑新 goal 的宿主）时接。
- **park/resume**：折叠在轮间 ⇒ park 快照自动携带折叠后 transcript；
  `drive_parked` 只沿用七元组、**逻辑判据字段（resolved/extra/carry/rounds_done）零接触**
  ⇒ 续跑无损（专测覆盖，T3-7）。

## T3-7 验收与不做

- **单测**：rules 纯部（轮组解析／折叠／幂等／`[system]` 不折／checkpoint 单条替换）；
  drive（跨阈值出 checkpoint 行；阈下零变更；折叠后 park→resume 行为等价；
  resume 后 round 续号、滑窗继续）。
- **探针**：摘 drive 折叠调用 ⇒ 跨阈值测试在精确断言处红（负向验证）。
- **验证脚本**：隔离树全量 `--lib`（主树他窗 WIP 纪律照旧：只信干净检出）；
  改 `.rs` 后 `nt_lock_audit.py` 重跑。
- **不做（回访点登记）**：
  1. 模型上下文压缩——无对象（回访＝若引入消息制会话）；
  2. 真实窗 fraction——回访＝`with_context_window` 有生产调用方时替换输入；
  3. 显式 `/compact` 命令——回访＝用户提出"手动折记录"需求时；缝位置＝v2
     `dispatch_slash`（`nt_tui_app.rs:1045`）＋sink 查询位（`cancelled()` 同款轮询模式），
     **本设计只登记缝，不造**；
  4. TUI 显示实录折叠——对象不同（`state.transcript` 是显示缓冲，已有 `/clear`）；
     显示内存成问题时再裁；
  5. `cmd_compact`（bin）保持规划预览——无会话句柄；实现落地后更新其注释自述。

## T3-8 对 T2 的供给（"谁持回合"裁决）

- **裁决：会话回合（轮）的唯一持有者＝drive（`run_rounds`）**。UI 侧无回合模型
  （v2 `NtTuiState`：transcript 是显示行、history 是已提交输入、round_no 是计数）。
- 给 T2 的供给：回合词表统一（**轮＝对话回合**）＋轮标记事实（drive 行带
  `[roundN-` 前缀，可解析）。
- 缺口（T2 自己的下一步）：显示记录的回合索引仍缺——「谁给 UI 显示行打轮标」
  需 T2 侧小侦察（例如 Demands 事件即 UI 所见轮边界）。本设计不替 UI 定模型。

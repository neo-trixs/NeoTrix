# DESIGN-NEOCODE-T6-TRACE-2026-10-18 — 观测线三件接生产（trajectory＋trace_query＋retention）

> 真源：`docs/architecture/neocode/NEOCODE-FIRST-TIER-BENCHMARK-2026-10-17.md` §4「T6 观测线三件接生产」。
> 验收：长会话可观测（时间线／失败跳转／转录清理）＝`neocode trace` CLI 或 TUI 面板（二选一先裁）。
> 本窗口径：所有「现状」均为 2026-10-17/18 现查实证（命令与计数随文记录）；未验证的断言不写。

## §T6-1 侦察四事实

**F1 数据源三候选——键差别在「有没有真实时间戳」**

| 候选 | 本体 | 时戳 | 失败标志 | 生产活性 |
|---|---|---|---|---|
| (a) **wire 转录** | `nt_io_neocodex/wire.rs`：`<dirs::data_dir()>/neocodex/sessions/<id>.jsonl` 事件流 | 消息类带 `timestamp`（生产端 `as_secs() as i64`＝**秒**）；ToolCall **无**时戳 | `ToolCall.success` **真实**（护栏拒/非零退出记 false） | ✅ `NeoCodexAgent.wire`（`nt_agent_types.rs:103`），`entry/desktop.rs` 驱动；`resume_session()` 经 `load()` 读回 |
| (b) neobot runs 表 | `nt_run_trace`（自述「轨迹页的唯一数据源」）＋`tasks/steps/file_changes` | **无逐步时戳**（steps 仅自增 id）；只有 `tasks.created_at` 级 | `steps.ok` 真实 | 数据真、**读口零消费**（F2） |
| (c) 外族 JSONL | `turns_from_jsonl`／`Turn` | **无时戳字段**（只有形状） | 无 | 面向迁移（migrate），非观测 |

- ⇒ **裁决：trace CLI 数据源＝(a) wire 转录**。观测量子（`>10s`、墙钟间隔、热点时间聚合）**只有 (a) 有真数据**；(b)(c) 硬接＝编造时间。（b) 记 defer：其消费属 neobot 子系统的独立任务，且即使接也没有逐步时戳，不如 (a) 完整。

**F2 三纯部零消费（无截断计数，R-GRAN 合规）**

- `rg -c "nt_neocode_trajectory|nt_neocode_trace_query|nt_neocode_retention" crates neotrix-core` ＝ 各自文件＋`lib.rs`（`mod`＋`re-export`）＋`nt_neocode_doom.rs` 1 处**注释**引用。
- `rg -c "nt_run_trace"` ＝ 自文件＋store 实现＋lib re-export，无 bin/core 消费者。

**F3 wire 的两处留存缺口（retention 接线点）**

- `replay()` 现为 `content.lines().filter_map(from_str.ok())`：**坏行静默丢**（无计数、无告警）＋ **≥1MiB 行照读照解**。
- `record()` 现无大小门：`NeoCodexAttachment.data`（base64）可达 MiB 级，巨型行直接落盘；`MAX_IN_MEMORY_EVENTS` 只管内存 `events` Vec，不管文件。

**F4 口径陷阱：wire 的 `duration_ms` 是未测占位**

- 生产端两处 `ToolCall` 构造（`nt_agent_exec.rs:151` 护栏拒、`:178` shell 执行）**硬编码 `duration_ms: 0`**；`record_tool_call()`（`:253`）仅有定义、无生产调用方。
- `TraceRow.duration_ms` 模块自述：「**未知≠0：0 是『瞬间完成』的真值，无数据硬填 0 会让排序与 `>10s` 谓词撒谎**」 ⇒ 映射必须 `0 → None`（本仓现状 0＝未测，非「瞬间完成」）。

## §T6-2 裁决

1. **产物＝`neocode trace` CLI**（≠ TUI 面板，「二选一先裁」的裁）：
   - CLI 复用 bin 既有命令面（`Session`/`Migrate` 同级），可被 bin 测试直接断言（`cmd_*` 纯函数化＋临时目录注入，沿 `app_slash_at(app, path)` 惯例）；
   - 面板宿主须意识到「会话文件」概念，而现行 v2 TUI（`nt_tui_app`）无——硬接＝给通用 TUI 塞会话文件耦合；
   - 面板记 defer（改判条件＝v2 TUI 支持会话文件浏览/选择时）。
2. **三件接线点**：
   - `trajectory` ＋ `trace_query` → **trace CLI**：`WireEvent`→`TraceRow` 映射为 `wire.rs` 纯函数 `events_to_rows()`（同族同文件）；CLI 只做渲染与 I/O。
   - `retention` → **wire.rs 读/写两条路径**：`replay()` 用 `should_skip_line`（跳过**有计数、不静默**）；`record()` 用 `accept_record`（≥1MiB 新事件**拒落盘**——上游「new records of that size are rejected」）。两件成对：本文件此后**永不含 ≥1MiB 行**，replay 的超大行跳过只对遗留/外来文件生效。
3. **面板的交互键（`{`/`}`/`[`/`]`/`m`）不移植**：CLI 等价物＝失败点行（`failed_indices` 页脚）＋投影开关（`--wallclock`/`--idle-ms`）。`{`/`}` 的 CLI 等价＝块头按轮打印本身。

## §T6-3 映射表（WireEvent→TraceRow，全部口径写死）

| WireEvent | kind | label | failed | duration_ms | t_ms |
|---|---|---|---|---|---|
| UserMessage | `Other` | `user` | false | None | 自身（秒→ms） |
| AgentMessage | `Llm` | `agent` | false | None | 自身 |
| ToolCall | `Tool` | `name` | `!success` | `0→None`；`>0→Some`（F4） | 继承前序 |
| SystemEvent | `kind.ends_with("error")`⇒`Error`，否则 `Other` | `system:{kind}` | error⇒true，否则 false | None | 自身 |
| GoalUpdate | `Decision` | `goal:{id}` | false | None | 继承前序 |
| ModeChange | `Decision` | `mode` | false | None | 继承前序 |
| SessionMeta | `Other` | `session` | false | None | 自身 |
| SideChatMessage | `Other` | `side:{role}` | false | None | 自身 |

- **turn 口径**：`UserMessage` 开轮（0 起）；非用户行归「其前最近一条用户消息」的轮；首条用户消息之前的事件归 `turn 0`。实现：`t = if user { users_seen } else { users_seen.saturating_sub(1) }`（push 行后 user 才 `+1`）。
- **t_ms 继承＝运行时钟**（无时戳事件沿用前一条的时间戳），**不做插值**；流首无前序 ⇒ 0。
- **tokens 恒 `None`**（wire 无 token 数据）——`tok>` 谓词永不命中是本映射的**诚实后果**，不是缺陷（模块口径「未知永不命中」）。
- 负时间戳钳 0（防御式；生产端理论不会负）。
- 映射 **1:1 保序**（输出与输入等长同序——渲染层按 idx 对齐原事件取 detail）。

## §T6-4 CLI 契约

```
neocode trace [id] [--query "<谓词串>"] [--sort <档>] [--wallclock] [--idle-ms <N>]
```

- **无 id**＝列会话：读 `wire::sessions_dir()`，逐 `*.jsonl` 打印 `id　字节数　mtime`（按 mtime 降序）；目录空/不存在 ⇒ 显式一行（含目录路径，不静默成功）。
- **有 id**＝视图：
  - 文件**不存在** ⇒ `Err`（明示寻找路径＋「不带 id 列全部」提示）；文件在但 **replay 0 行** ⇒ 另一句话（「存在但无事件」）——两种处境**不混**（同 `run_list` 的 Err-vs-空契约）。
  - 时间线（默认 `Equal`；`--wallclock`⇒`WallClock`；`--idle-ms N`⇒`CollapsedIdle{N}`，优先于 wallclock）：按轮成块；行＝`序 [kind] label (Nms)? ✗? detail`；detail 取事件细节首行（工具＝args；失败工具追加 result 首行；消息＝content 首行），经 `fold_long_line` 折行。未知耗时**不打印数字**（0/None 纪律）。
  - `--query`：`Query::parse`（token 面：`tool: kind: turn: err: >Ns|>Nms tok>N[k|m]`）；解析错 ⇒ **用法错 exit 2**（打印 `QueryError`）；命中行就地标 `»`＋页脚 `命中 M/N 行`（上游「hits highlight in place」的 CLI 等价）。
  - 页脚**失败点行**：`failed_indices` 打印行号列表（`[`/`]` 跳转的 CLI 等价物）。
  - `--sort <count|span|recency|time|tokens>` ⇒ 热点视图（对 **query 过滤后**的行做 `hotspots`＋`sort_hotspots`）；非法档 ⇒ exit 2。`time`/`tokens` 档在未知数据下会垫底——如实（未知不计入总和，模块口径）。
- **id 字符集门**：仅 `[A-Za-z0-9_-]+`（防路径穿越；生产 id `neotrix-session`/`s-<ms>` 均合规）。
- 退出码：0 成功；1 运行/io/无此会话；2 用法错（query/sort/id 非法）。
- **测试注入**：`cmd_trace` 与渲染函数接 `dir: &Path`（主路径传 `wire::sessions_dir()`；测试传临时目录）。

## §T6-5 语义不变量

1. **跳过≠静默**：replay 跳过坏行/超大行**计数并 `log::warn`**（旧 `.ok()` 把「没看见」与「有意略过」混同）。
2. **0/None 纪律**：duration 未测 ⇒ `None`（绝不 `Some(0)`）；tokens ⇒ `None`；显示层未知＝不显示数字。
3. **record 拒写不崩**：拒落盘只 `log::warn`（I/O 全 fail-open，沿模块既有律）；内存 `events` 仍保有该事件（**文件与内存的不对称是有意的**，告警文本明示「replay 将不含此事件」）。
4. **只读**：本 CLI 不改会话文件（写侧仅 record 的既有路径＋拒写门）。

## §T6-6 defer（如实）

1. `filter_lines`／`retain_tail`／`RETAINED_RUNS` **未接**：宿主形状＝「runs 历史」（写入时留最新 N，原子替换）。近邻＝`nt_memory::push_revision` 的手写裁剪（N=`MEMORY_REV_CAP`=20 ≠ 1000）——**不硬套**（把 20 套成 1000 是改语义不是接线；参数化变体属另一裁决）。改判条件＝出现 runs 历史宿主，或出现第二个 N≠1000 的「最新 N 条」宿主。
2. **附件线外存储**：≥1MiB 附件行自此被拒写＋（遗留文件里）跳过 ⇒ replay 不含附件。改判条件＝「replay 附件」成刚需时出参化阈值或 blob 外置。
3. **neobot runs 轨迹口**（`nt_run_trace` 的消费）＝跨子系统独立任务（F1(b)）。
4. **TUI 面板**（改判条件见 §T6-2.1）。
5. **真实 duration 测量**（F4）：产线接测量后 `>0→Some` 自动生效；**次毫秒测量**仍是 `Some(0)` 与未测不可分（wire 字段类型所限；改 `Option<u64>` 属格式变更，另裁）。

## §T6-7 验收探针

- **P1**：`events_to_rows` 的 `failed: !success` 改成 `false` ⇒ 映射测试红（失败标志）。
- **P2**：`replay()` 摘 `should_skip_line` 分支（还原旧 `filter_map`） ⇒ 留存测试红（≥1MiB 行被读回）。
- **P3**：`record()` 摘 `accept_record` 门 ⇒ 拒写测试红（文件出现 ≥1MiB 行）。
- **P4**：CLI 失败点页脚摘除 ⇒ bin 渲染测试红（失败点行缺失）。

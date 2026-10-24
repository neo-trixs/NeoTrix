# ABSORPTION — claude-code /loop（2026-10-24）

> URL-only 熔炼（NTS-B10）。本地快照 `/Users/neo/Downloads/data/claude-code-2.8.4`
> 的 `src/skills/bundled/loop.ts` 判据摘读。取**机制**不取实现。

## §0 信号初筛

`claude-code-best/claude-code`｜`src/skills/bundled/loop.ts`。
本轮熔炼 **/loop 的间隔解析三态**。判据：neobot 的 nt_routine 已有 interval
+ 15min 地板 + daemon，但**缺人类可读间隔语法**（只能传秒数）。

## §1 许可裁决（B10.4）

**勘误（2026-10-24）**：快照根**没有** `LICENSE` 文件；实际可读许可文本在
`packages/workflow-engine/LICENSE`（MIT，Copyright (c) 2026 claude-code-best）。
快照 `README.md` 只链接远端许可。处置：只取机制与判据，不复制任何源码。

## §2 机制 → neobot 落点（evidence = 本地快照 src/skills/bundled/loop.ts）

| Pattern（上游机制） | NeoTrix 落点（已验证） | 判定 |
|---|---|---|
| 首位 token 间隔（`5m /foo`） | `nt_routine::parse_loop_interval` 规则 1（`^\d+[smhd]$`） | **新增** |
| 尾随 every 从句（`check deploy every 20m`） | 同上 规则 2（`every <N><unit>` + `every <N> <unit-word>`） | **新增** |
| 负例 `check every PR` 不产生间隔 | 同上（`every` 后非时间表达 ⇒ 落到默认） | **新增**（单测锁死） |
| 缺省间隔 10m | 改为 15min 地板（`LOOP_EFFECTIVE_DEFAULT_SECS = MIN_INTERVAL_SECS`）—— 上游默认低于 neobot 地板，若照搬 10m，默认路径结构性失败 | **收窄**（本仓硬约束优先） |
| 秒向上取整到分钟 | `parse_interval_token` 的 `ceil_div(n,60)*60` | **新增** |
| 落 routines 表（不另建调度） | `cmd_routine_loop` 复用 `cmd_routine_add` 与 `register_routine` | **化为已有**（NTS-B10.2） |
| 间隔转 cron 表达式表 | **不取**（neobot 无 cron 依赖，用 interval_secs，见 nt_routine 头注释） | 显式不做 |
| 建后立即执行一次 | **不取**（neobot routine 的 fire/sweep 是显式入口，语义不同） | 显式不做 |

## §2.5 证据 / 引文（逐条可核）

外部源（本地快照，非 URL 抓取）：
- 上游判据：`/Users/neo/Downloads/data/claude-code-2.8.4/src/skills/bundled/loop.ts` 的 `buildPrompt` 三规则（Leading token / Trailing every / Default）+ 负例 `check every PR`
- 上游判据：同上 `DEFAULT_INTERVAL = '10m'` + `USAGE_MESSAGE`（`Ns, Nm, Nh, Nd` 单位表 + `Minimum granularity is 1 minute`）
- 上游判据：同上 `Interval → cron` 表（`Nm≤59 → */N * * * *` 等）——本仓不取 cron，只取单位语义

我方落点（仓内，逐条 file:line 可核）：
- 落点：`crates/neotrix-neobot/src/nt_routine.rs:49` `LOOP_EFFECTIVE_DEFAULT_SECS`（默认取地板，非上游 10m）
- 落点：`crates/neotrix-neobot/src/nt_routine.rs:55` `parse_loop_interval`（三态解析唯一处）
- 落点：`crates/neotrix-neobot/src/nt_routine.rs:97` `parse_interval_token`（单位 + 秒向上取整）
- 落点：`crates/neotrix-neobot/src/nt_routine.rs:124` `trailing_every_secs`（every 从句 + 负例判据）
- 落点：`crates/neotrix-neobot/src/bin/neobot.rs:584` `RoutineCmd::Loop`（CLI 子命令）
- 落点：`crates/neotrix-neobot/src/bin/neobot.rs:3070` `cmd_routine_loop`（解析 + 地板 + 复用 add）

## §3 接线裁决

**1 处新增纯函数 + 1 处 CLI 子命令，已接生产路径（化为已有：复用 register_routine）。**

- `crates/neotrix-neobot/src/nt_routine.rs`：`parse_loop_interval` + 3 个私有辅助 + 2 单测；
- `crates/neotrix-neobot/src/bin/neobot.rs`：`RoutineCmd::Loop` + dispatch + `cmd_routine_loop`。

**生产可用性**（R-P79）：实跑 `neobot routine loop --name pr-watch "5m /babysit-prs"`
⇒ 实测 `every=900s`（5m 被 15min 地板提升，neobot 硬约束优先）；`"check the deploy
every 20m"` ⇒ `every=1200s`；`"check the deploy"`（无间隔）⇒ `every=900s`（默认套地板，
不结构性失败）。instruction 正确剥除间隔语法。

**验证**：`cargo test -p neotrix-neobot --lib` ⇒ **1380 passed / 0 failed / 1 ignored**
（含新 2 条 loop 解析测试：三态 + 负例 + 非间隔首 token）；`nt_lock_audit.py` ⇒ 可疑 0 处。

## §4 与既有模块的分界

- `nt_routine` = **唯一的例行调度**（interval + 15min 地板 + daemon + 租约）—— 本模块
  只给它加「人类可读间隔语法」这一层解析，不另建调度器（造第二套 = 双份地板/
  双份 daemon/双份租约，AGENTS 明令禁止）。
- `nt_routine::add --interval`（秒）路径**逐字不变**：`loop` 是新入口，解析后复用同一
  `register_routine`。

## §5 遗留（R17）

- **cron 表达式不取**：neobot 无 cron 依赖（单机取舍，见 nt_routine 头注释）。
- **建后立即执行不取**：与 neobot routine 的显式 fire/sweep 语义冲突。
- **间隔可低于地板**：`5m` 这类低于 15min 的输入被地板提升（不是拒绝）——
  与上游「最低 1 分钟」不同，这是 neobot「模型哄不住地板」的硬裁决。

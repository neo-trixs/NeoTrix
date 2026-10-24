# ABSORPTION — claude-code StatusLine（2026-10-24）

> URL-only 熔炼（NTS-B10）。本地快照 `/Users/neo/Downloads/data/claude-code-2.8.4`
> 的 `docs/features/status-line.mdx` 判据摘读。取**机制**不取实现。

## §0 信号初筛

`claude-code-best/claude-code`｜`docs/features/status-line.mdx` + `src/components/StatusLine.tsx`。
本轮熔炼 **StatusLine 渲染管线**。判据：neobot 无用户可编程状态栏（UI 面固定）。

## §1 许可裁决（B10.4）

**勘误（2026-10-24）**：快照根**没有** `LICENSE` 文件；实际可读许可文本在
`packages/workflow-engine/LICENSE`（MIT，Copyright (c) 2026 claude-code-best）。
快照 `README.md` 只链接远端许可。处置：只取机制与判据，不复制任何源码。

## §2 机制 → neobot 落点（evidence = 本地快照 docs/features/status-line.mdx）

| Pattern（上游机制） | NeoTrix 落点（已验证） | 判定 |
|---|---|---|
| 语言无关 + 进程隔离 + Unix 管道（JSON stdin → shell → stdout 一行） | `nt_statusline::render_status_line`（`sh -c` + stdin JSON + stdout 读回） | **新增** |
| Input 协议（session_id / model / workspace / cost / context_window） | `StatusLineInput::to_json`（手写序列化，字段对齐上游；缺项给 null/0） | **新增**（收窄：只取 neobot 实际有的字段） |
| Output 协议（trim → 拆行 → 丢空行 → 重拼） | `render_status_line` 的 lines 处理 | **新增** |
| 状态码约定（0+有输出=显示 / 0+空=清空 / 非0=忽略 / 超时=忽略） | `StatusLineOutcome::{Display,Clear,Ignore}` 四态 | **新增**（单测逐态锁死） |
| 三道安全网关（全局 hooks 禁用 / 未信任跳过 / managed 限定） | `hooks_disabled()` + `trust_accepted()` + 配置缺失即拒（三网关；managed 层收窄为本地 `.trust` 标记） | **新增** |
| 超时 5000ms | `Duration::from_millis(5000)` + `try_wait` 轮询 | **新增** |
| 单飞（abort 上一次未完成 shell） | **调用方职责**（本模块是同步单次渲染；CLI 每次调用即单飞） | 收窄（无 Ink 常驻 UI） |
| debounce 300ms | **不取**（neobot CLI 无常驻 REPL；每次命令调用即一次渲染） | 显式不做 |
| ANSI 颜色渲染 / memo 隔离 / fullscreen 占位 | **不取**（无 Ink/React 渲染层；文本直出 stdout） | 显式不做 |
| refreshInterval 定时刷新 | 配置字段保留（`refresh_interval`），**不启定时器**（无常驻进程） | 收窄 |

## §2.5 证据 / 引文（逐条可核）

外部源（本地快照，非 URL 抓取）：
- 上游判据：`/Users/neo/Downloads/data/claude-code-2.8.4/docs/features/status-line.mdx` §渲染管线「语言无关 + 进程隔离 + Unix 管道」+ 配置表（`type`/`command`/`refreshInterval`/`padding`）
- 上游判据：同上 §Output 协议 状态码约定（`exit 0`+stdout → 显示 / `exit 0`+空 → 清空 / 非 0 → 忽略 / 超时 → 忽略）
- 上游判据：同上 §安全网关 三层拦截（`shouldDisableAllHooksIncludingManaged` / `shouldSkipHookDueToTrust` / `shouldAllowManagedHooksOnly`）+ 超时默认 5000ms
- 上游判据：同上 §Input 协议字段表（`session_id` / `model.id` / `workspace.current_dir` / `cost.*` / `context_window.*`）

我方落点（仓内，逐条 file:line 可核）：
- 落点：`crates/neotrix-neobot/src/nt_statusline.rs:1` 模块头（语言无关 + 进程隔离 + 三道网关）
- 落点：`crates/neotrix-neobot/src/nt_statusline.rs:26` `StatusLineConfig`（command/refresh_interval/padding）
- 落点：`crates/neotrix-neobot/src/nt_statusline.rs:44` `StatusLineInput` + `to_json`（Input 协议）
- 落点：`crates/neotrix-neobot/src/nt_statusline.rs:113` `trust_accepted` / `hooks_disabled`（网关 2/3）
- 落点：`crates/neotrix-neobot/src/nt_statusline.rs:137` `StatusLineOutcome`（四态）
- 落点：`crates/neotrix-neobot/src/nt_statusline.rs:151` `render_status_line`（三道网关 + 超时 + 四态裁决）
- 落点：`crates/neotrix-neobot/src/lib.rs:168` `pub mod nt_statusline`（注册）
- 落点：`crates/neotrix-neobot/src/bin/neobot.rs:333` `Cmd::Statusline` / `Cmd::Trust`（CLI 子命令）
- 落点：`crates/neotrix-neobot/src/bin/neobot.rs:3787` `cmd_statusline`（CLI 出口）
- 落点：`crates/neotrix-neobot/src/bin/neobot.rs:3837` `cmd_trust`（信任标记）

## §3 接线裁决

**新增 1 模块 + 2 处小改，已接生产路径。**

- `crates/neotrix-neobot/src/nt_statusline.rs`（新，约 330 行，9 单测全绿）；
- `crates/neotrix-neobot/src/lib.rs:168` 注册；
- `crates/neotrix-neobot/src/bin/neobot.rs`：`Cmd::Statusline` + `Cmd::Trust` + dispatch + 2 个命令函数。

**生产可用性**（R-P79）：实跑四态 + 三网关：
- 无信任 ⇒ `statusline skipped: trust not accepted`（网关生效）；
- `neobot trust` 后 `--command "printf 'neobot | ready'"` ⇒ 输出 `neobot | ready`；
- `--command "true"`（空输出）⇒ 无输出（清空）；
- `--command "exit 7"` ⇒ `statusline skipped: exit 7`（忽略）。

**验证**：`cargo test -p neotrix-neobot --lib` ⇒ **1396 passed / 0 failed / 1 ignored**
（含新 9 条 nt_statusline 测试：JSON 转义 / Input 序列化 / 三网关 / 四态 / 多行拼接）；
`nt_lock_audit.py` ⇒ 可疑 0 处。

## §4 与既有模块的分界

- `nt_hooks` = **事件域规则表求值**（Warn/Ask/Block/Deny）—— 不动；
- `nt_statusline` = **用户 shell 渲染管线**（JSON in / text out，只读展示）—— 本轮新增。

两者正交：hooks 决定「动作能不能做」，statusline 只决定「状态栏显示什么」。
statusline 复用 hooks 的**禁用开关**（`NEOBOT_DISABLE_HOOKS`）作为网关之一，
但不复用其规则求值。

## §5 遗留（R17）

- **debounce / 单飞 / 定时刷新不取**：neobot CLI 无常驻 REPL，每次命令调用即一次渲染
  （无堆积可能）。若将来上常驻 UI，须补这三项。
- **ANSI / memo / fullscreen 占位不取**：无 Ink/React 渲染层。
- **成本/token 聚合暂填 0**：`ledger_totals` 不存在，且**不给假数字**（状态栏显示假成本
  比不显示更坏）—— 后续接真实聚合时补。
- **managed settings 层收窄**：本地单机无企业策略下发，用 `.trust` 标记替代。

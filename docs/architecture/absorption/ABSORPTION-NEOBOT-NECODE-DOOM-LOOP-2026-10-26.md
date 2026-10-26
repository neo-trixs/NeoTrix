# 吸收账：neocode→neobot 融合（OpenCode doom-loop 主执行面接线，2026-10-26）

> 入参：仓内既有吸收 `docs/architecture/absorption/ABSORPTION-OPENCODE-2026-10-14.md`
> （OpenCode `doom_loop` 权限，`opencode.ai/docs/permissions`，MIT）。
> 方法：把 neocode 侧已落地的纯规则 `nt-neocode-rules::DoomWatch` 接进
> neobot 的 agent loop（此前 neobot 对 `nt-neocode-rules` **零引用** ⇒ 这条
> 成熟判定只活在 TUI 侧，`neobot run` 卡死连击白烧 token）。
> 许可：MIT（上游 OpenCode）+ 本仓 `nt-neocode-rules` 既为内部叶子 crate。

## §0 问题（指针守恒，不存快照）

- 融合前：`crates/neotrix-neobot/src/` 全仓 grep `nt_neocode_rules` 命中 **0**（实测）。
- 后果：OpenCode 的 doom-loop（同一工具 + 同一输入连击 3 次举手）在 neobot
  主执行面完全不存在；只有 `neotrix-core` 的 TUI（`nt_tui_app.rs`）与 neocode
  bin 消费它。

## §1 熔炼（化为已有，NTS-B10）

| 对方机制 | 我方落点 | 判定 |
|---|---|---|
| OpenCode `doom_loop`：同工具同输入连 3 次 ⇒ 举手 | `nt_neocode_rules::DoomWatch::observe` 接进 `run_loop` 工具派发口；触发 ⇒ 落 `tool="doom-loop"` 审计行 + 一条 outbox 提示（前端/IM 可见） | ✅ 接线（不重造计数器，复用既有叶子） |
| 连击达限**只提示不阻断**（上游 TUI 纯观测纪律） | 触发分支不改 `decision`、不跳过执行 —— 调用继续走既有 `gate`/`executes` 裁决 | ✅ 逐字对齐上游（见 §5 取舍） |
| `SetTurnStatus` 豁免连击（状态转移须每次落地） | loop 内 `if call.name != SetTurnStatus` 短路（与 T7 去重豁免同口径） | ✅ 复用既有豁免点 |

## §2 落点（file:line 真源）

落点 1：`crates/neotrix-neobot/Cargo.toml:60` — 新增 `nt-neocode-rules = { workspace = true }` 依赖（叶子，只带 `nt-term-viz`，零新增下载）。
落点 2：`crates/neotrix-neobot/src/nt_agent.rs:1051` — `run_loop` 内声明 `let mut doom = nt_neocode_rules::DoomWatch::new();`（轮级窗口，跨轮不累计）。
落点 3：`crates/neotrix-neobot/src/nt_agent.rs:1338` — `doom.observe(call.name.as_str(), &call.args.to_string())` + `SetTurnStatus` 豁免短路；触发分支落 `tool="doom-loop"` 审计 + outbox，**不改决策不阻断**。
落点 4：`crates/neotrix-neobot/src/nt_agent.rs:4124` — 单测 `doom_loop_trips_on_repeated_identical_call`（探针靶：删 `doom.observe` 短路即红）。

## §3 证据（evidence）

- 融合前零引用（grep 实证）：`grep -rn 'nt_neocode_rules' crates/neotrix-neobot/src/` ⇒ 0 命中（2026-10-26 实测）。
- OpenCode 上游机制：`https://opencode.ai/docs/permissions`（doom_loop 连击阈值 3 ⇒ ask）。
- 计数器真源：`crates/nt-neocode-rules/src/nt_neocode_doom.rs:24` — `struct DoomWatch`；`nt_neocode_doom.rs:36` — `observe` 返回 `count >= DOOM_STRIKES`（3）。
- 落点文件存在性：`crates/neotrix-neobot/src/nt_agent.rs`（存在，已写入）。
- 构建实证：`cargo build -p neotrix-neobot --bin neobot` ✅；`cargo test -p neotrix-neobot --lib doom_loop` ✅ 1 passed。
- 落点文件存在性：`crates/neotrix-neobot/src/nt_agent.rs:1051`（声明，已写入）。
- 测试实证：`cargo test -p neotrix-neobot --lib` ⇒ 1548 passed, 1 ignored（含新增 doom 单测）。

## §4 串联依赖（后人读）

本接线不改任何执行路径 ⇒ 无串联依赖。若后续要把 doom-loop 从「提示」升级成
「可交互放行/硬拦」，须先有审批人消费链路（与 G3 `Approval::Ask` 串联，见
`docs/architecture/absorption/ABSORPTION-OPENCODE-2026-10-14.md §5`）——
**且必须先想清楚**：headless 下硬 Ask 会被 `Enforce`/`Auto` 的
`PolicyMode::executes` 当成拒（`nt_config.rs` 真值表），把「疑似重复」升级成
「整轮卡死」，比不检测更糟（本轮第一版就是这么写的，撞红 3 条既有测试）。

## §5 取舍（为什么「只提示」而不是「转 Ask 拦」）

- 上游 TUI 侧（`neotrix-core/src/l1_action/nt_tui_app.rs`）的 `DoomWatch`
  是**纯观测**：「连击达限只提示不阻断」。本接线照此办理，跨进程一致。
- headless 无审批人 ⇒ `Ask` 在 `Enforce`/`Auto` 下等于拒（`executes` 真值表）。
  doom 判的是「疑似重复」而不是「已确认有害」⇒ 拿它拦整轮会误杀
  （实测：`LoopForever` 型引擎立刻撞红 3 条既有测试）。
- 提示仍可见：审计行（`tool="doom-loop"`）+ outbox 一条，前端/IM 能收到。

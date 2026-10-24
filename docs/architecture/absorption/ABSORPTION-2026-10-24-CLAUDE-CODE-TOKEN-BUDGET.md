# ABSORPTION — claude-code-best/claude-code（TOKEN_BUDGET，2026-10-24）

> URL-only 熔炼（NTS-B10）。零克隆：本地快照 `/Users/neo/Downloads/data/claude-code-2.8.4`
> 的 `docs/features/token-budget.md` + `src/utils/tokenBudget.ts` 判据摘读。
> 本源是 Anthropic Claude Code 的逆向复原工程（Bun/TS 栈），与 neobot 同问题域
> （个人 agent CLI），取**机制**不取实现（语言/栈不同，NTS-B10 禁止平行移植码）。

## §0 信号初筛

`claude-code-best/claude-code`｜TypeScript / Bun / Ink｜feature 门 `FEATURE_TOKEN_BUDGET=1`｜
46 份 feature 文档 / 144 个 slash 命令。本轮只熔炼 **TOKEN_BUDGET** 一个特性
（判据：neobot 无对应机制，且边界清晰可最小落地）。

## §1 许可裁决（B10.4）

**勘误（2026-10-24）**：快照根**没有** `LICENSE` 文件；实际可读许可文本在
`packages/workflow-engine/LICENSE`（MIT，Copyright (c) 2026 claude-code-best）。
快照 `README.md` 只链接远端许可。**处置：只取机制与判据，
不复制任何源码**（本仓 Rust 实现是独立写就的）⇒ 不触发衍生传播义务；此档即归属记录。
引用时不得暗示「Anthropic 官方」或「上游作者」背书（README 自述为逆向复原社区工程）。

## §2 四字段矩阵（机制 → neobot 落点，evidence = 本地快照 docs/features/token-budget.md）

| Pattern（上游机制） | NeoTrix 落点（已验证） | 判定 |
|---|---|---|
| 预算语法三态：开头 `+500k` / 结尾 `… +2m` / 完整 `spend 2M tokens`；单位 k/m/b 大小写不敏感 | 新增 `crates/neotrix-neobot/src/nt_token_budget.rs`（`parse` 纯函数，10 单测） | **新增**（neobot 原无） |
| 完成阈值 90%：`used >= target*0.9` ⇒ 收尾；未达 ⇒ 注入 nudge 继续 | `nt_token_budget::should_continue` + `cmd_run` 持续循环 | **新增**（阈值同口径） |
| 预算语法从正文剥除后再进模型（语法是机器指令，不是任务内容） | `cmd_run` 用 `parsed.text` 跑首轮，`target` 单独跟踪 | **新增** |
| 防呆：`+0k` 拒 / `a+500k` 粘词不算预算 / 无预算语法照常单轮 | `parse` 返回 `NoBudget`/`BadNumber` 两态枚举，4 单测 | **新增**（上游未明，本仓补 fail-closed） |
| 进度展示（used/target/percent/done） | `nt_token_budget::progress` + CLI stderr 逐跳打印 | **新增** |
| 跳数硬上限（上游为 turn 内继续，无显式上限） | `TOKEN_BUDGET_MAX_HOPS = 8`（bin 内常量） | **新增**（本仓补；「目标永远差一点」不得变死循环） |
| UI 高亮 / spinner ETA（上游 Ink 层） | **不做**（neobot CLI 无常驻 UI；ETA 需要速率采样，超出最小可用） | 显式不做（R17） |

## §2.5 证据 / 引文（逐条可核）

外部源（本地快照，非 URL 抓取）：
- 上游判据：`/Users/neo/Downloads/data/claude-code-2.8.4/docs/features/token-budget.md` §一「语法」表（`+500k` / `+2m` / `spend 2M tokens`，单位 k/m/b 大小写不敏感）
- 上游判据：同上 §二「数据流」`checkTokenBudget()` 分支注释（未达 90% 注入 nudge 继续 / 已达 90% 或收益递减则正常结束）
- 上游判据：同上 §二「核心模块 1 解析层」三正则（SHORTHAND_START / SHORTHAND_END / VERBOSE）

我方落点（仓内，逐条 file:line 可核）：
- 落点：`crates/neotrix-neobot/src/nt_token_budget.rs:1` 模块头（三态解析 + 90% 阈值 + 剥除纪律）
- 落点：`crates/neotrix-neobot/src/nt_token_budget.rs:196` `should_continue`（90% 判据唯一处）
- 落点：`crates/neotrix-neobot/src/bin/neobot.rs:1988` `cmd_run` 预算解析与持续循环
- 落点：`crates/neotrix-neobot/src/nt_store/nt_store_run_facts.rs:89` `latest_run_facts`（持续判据读侧）
- 落点：`crates/neotrix-neobot/src/lib.rs:173` `pub mod nt_token_budget`（注册）

## §3 接线裁决

**新增 1 模块 + 3 处小改，已接生产路径。**

- `crates/neotrix-neobot/src/nt_token_budget.rs`（新，303 行，10 单测全绿）；
- `crates/neotrix-neobot/src/lib.rs:173` 注册 `pub mod nt_token_budget`；
- `crates/neotrix-neobot/src/bin/neobot.rs`：`Run` 加 `--budget` 旗标（缺省 false）+
  `cmd_run` 解析与持续循环 + `last_turn_output_tokens` 读侧 + 1 条旗标解析单测；
- `crates/neotrix-neobot/src/nt_store/nt_store_run_facts.rs`：新增
  `latest_run_facts()`（`recorded_at DESC, rowid DESC`）+ 1 条读序单测。

**生产可用性**（R-P79：导出 ≠ 接入）：`cargo build -p neotrix-neobot --bin neobot`
后实跑 `./target/debug/neobot run --budget -x "+500k hello world"` —— 实测解析
`target=500000`、逐跳 continuing、命中 `TOKEN_BUDGET_MAX_HOPS` 后收尾
（echo 引擎 `out_tokens=0`，故走满上限；真实 HTTP 引擎按 90% 阈值提前收）。
无旗标路径逐字不变（`neobot run -x "hello world"` 单轮 done）。

**验证**：`cargo test -p neotrix-neobot` 全绿（lib 1368 / bin 16 / integration 8）；
`python3 plugins/scripts/ops/nt_lock_audit.py` ⇒ 可疑 0 处（改 `.rs` 后重跑）。

## §4 与既有模块的分界（防第二套词汇表）

- `nt_budget` = **准入闸**（一个会话还能开几轮/几个任务，跨轮累计）—— 不动；
- `nt_token_guard` = **事前成本门**（estimate_tokens + warn/block 阈值 + 注入节流）—— 不动；
- `nt_token_budget` = **本轮持续驱动力**（这一轮要产出多少 output token 才收尾）—— 本轮新增。

三者正交，不互相读。持续循环复用 `run_local_turn_as`（既有唯一跑轮入口），
不新开第二条 turn 路径。

## §5 遗留（R17）

- ETA（基于 token 速率）未做：需要速率采样窗口，超出最小可用；
- `chat` 入口未接 `--budget`：chat 带流式+取消，接它要先解「持续跳里 Ctrl-C 语义」；
- 目标可配化（env / config）未做：当前仅 CLI 内常量上限。

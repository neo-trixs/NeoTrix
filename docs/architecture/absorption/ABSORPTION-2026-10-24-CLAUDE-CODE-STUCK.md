# ABSORPTION — claude-code /stuck（2026-10-24）

> URL-only 熔炼（NTS-B10）。本地快照 `/Users/neo/Downloads/data/claude-code-2.8.4`
> 的 `src/skills/bundled/stuck.ts` 判据摘读。取**机制**不取实现。

## §0 信号初筛

`claude-code-best/claude-code`｜`src/skills/bundled/stuck.ts`。
本轮熔炼 **卡死会话诊断**。判据：neobot 无进程级诊断工具（只有 doctor 自检目录/DB）。

## §1 许可裁决（B10.4）

**勘误（2026-10-24）**：快照根**没有** `LICENSE` 文件；实际可读许可文本在
`packages/workflow-engine/LICENSE`（MIT，Copyright (c) 2026 claude-code-best）。
快照 `README.md` 只链接远端许可。处置：只取机制与判据，不复制任何源码。

## §2 机制 → neobot 落点（evidence = 本地快照 src/skills/bundled/stuck.ts）

| Pattern（上游机制） | NeoTrix 落点（已验证） | 判定 |
|---|---|---|
| 症状判据：CPU≥90% / D / T / Z / RSS≥4GB | `nt_diag_stuck::classify_process`（`HIGH_CPU_PCT=90` / `HIGH_RSS_KB=4GiB`） | **新增** |
| state 取首字符（忽略 `+`/`s`/`<` 修饰） | `classify_process` 的 `to_ascii_uppercase()` 单字符匹配 | **新增**（单测 `classify_ignores_state_modifiers`） |
| ps 扫进程（macOS/Linux 同参） | `ps_cmd` + `parse_ps_output`（列 `pid=,pcpu=,rss=,etime=,state=,comm=,command=`） | **新增** |
| 全健康直言未见异常，不 post all-clear | `render_report` 空发现分支返回「未见卡死/迟钝进程」 | **新增**（单测锁死） |
| 诊断只读，不 kill/signal | 模块头 + `render_report` 声明「未 signal 任何进程」；无任何 kill 代码路径 | **新增**（本仓硬裁决） |
| 聚焦指定 PID（`/stuck <pid>`） | `cmd_stuck` 的 `--pid` 过滤 | **新增** |
| 栈采样 `sample <pid> 3` | **不取**（macOS 专有 + 大输出；v1 症状已够定位，采样留 R17） | 显式不做 |
| Slack 上报 | **不取**（neobot 无 Slack 概念；报告打 stdout 由人决定去向） | 显式不做 |
| 子进程扫描 `pgrep -lP` | **不取**（症状判据已覆盖主进程；子进程枚举留 R17） | 显式不做 |

## §2.5 证据 / 引文（逐条可核）

外部源（本地快照，非 URL 抓取）：
- 上游判据：`/Users/neo/Downloads/data/claude-code-2.8.4/src/skills/bundled/stuck.ts` 的症状清单（High CPU ≥90% sustained / state D / state T / state Z / Very high RSS ≥4GB / Stuck child process）
- 上游判据：同上 Investigation steps 1 的 ps 命令（`ps -axo pid=,pcpu=,rss=,etime=,state=,comm=,command=`）+ 「first character matters (ignore modifiers like `+`, `s`, `<`)」
- 上游判据：同上 Report 段「Only post to Slack if you actually found something stuck. If every session looks healthy, tell the user that directly」+ Notes「Don't kill or signal any processes — this is diagnostic only」

我方落点（仓内，逐条 file:line 可核）：
- 落点：`crates/neotrix-neobot/src/nt_diag_stuck.rs:1` 模块头（诊断只读永不杀进程）
- 落点：`crates/neotrix-neobot/src/nt_diag_stuck.rs:63` `classify_process`（症状判据唯一处）
- 落点：`crates/neotrix-neobot/src/nt_diag_stuck.rs:82` `parse_ps_output`（ps 行解析）
- 落点：`crates/neotrix-neobot/src/nt_diag_stuck.rs:105` `collect_stuck_findings`（真跑 ps）
- 落点：`crates/neotrix-neobot/src/nt_diag_stuck.rs:140` `render_report`（全健康直言 + 只读声明）
- 落点：`crates/neotrix-neobot/src/lib.rs:166` `pub mod nt_diag_stuck`（注册）
- 落点：`crates/neotrix-neobot/src/bin/neobot.rs:325` `Cmd::Stuck`（CLI 子命令）
- 落点：`crates/neotrix-neobot/src/bin/neobot.rs:3758` `cmd_stuck`（`--pid` 过滤 + 报告）

## §3 接线裁决

**新增 1 模块 + 2 处小改，已接生产路径。**

- `crates/neotrix-neobot/src/nt_diag_stuck.rs`（新，约 200 行，7 单测全绿）；
- `crates/neotrix-neobot/src/lib.rs:166` 注册；
- `crates/neotrix-neobot/src/bin/neobot.rs`：`Cmd::Stuck` + dispatch + `cmd_stuck`。

**生产可用性**（R-P79）：实跑 `./target/debug/neobot stuck` ⇒ 本机健康，
实测输出「诊断完成：未见卡死/迟钝进程。」（全健康直言，不制造事情）。

**验证**：`cargo test -p neotrix-neobot --lib` ⇒ **1387 passed / 0 failed / 1 ignored**
（含新 7 条 nt_diag_stuck 测试：逐症状 / 状态修饰符 / ps 解析 / 只报有症状 /
全健康直言 / 只读声明）；`nt_lock_audit.py` ⇒ 可疑 0 处。

## §4 与既有模块的分界

- `nt_diag_stuck` = **进程级症状诊断**（本机 ps，只读）；
- `neobot doctor` = **自身健康自检**（目录/DB/引擎探活）。

两者不重叠：doctor 看 neobot 自己，stuck 看本机所有同类进程。

## §5 遗留（R17）

- **栈采样不取**：`sample <pid> 3` 是 macOS 专有且输出巨大；v1 症状判据已够定位，
  真要看栈由人手动跑。
- **子进程枚举不取**：`pgrep -lP <pid>` 可定位「卡死的 git 子进程冻住父进程」，
  v1 症状判据已覆盖主进程层，子进程层留后续。
- **不杀进程是硬边界**：本模块永远不会长出一个 `kill` 参数（诊断 ≠ 处置）。

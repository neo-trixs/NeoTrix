# Handoff 2026-10-29：跨域生产核（Production Kernel）

## 1. 会话标识

- 窗口：非交互子会话（`tty` 无；多窗并存工作树，主树同时有他窗 WIP）
- 分支：`feat/multi-agent-absorb-2026-10-08`（本地开发分支，⛔ 不推 GitHub）
- 交接时间：2026-10-29 16:17 CST（`date` 现取）

## 2. 目标（一句话）

用户给出 12 个外部仓库 URL ＋ `https://trendshift.io/` 全榜，要求「挖掘其本质核心的底层技术逻辑，
熔炼为 NeoTrix 自身核心能力；小说/短剧/游戏/讲解只是外在表现形式」——即把跨域生产的**共同失败方式**
做成一个可复用的核，并在同会话接到生产可用（CLI）。

## 3. 已完成

- [x] 生产核库：`crates/neotrix-neobot/src/nt_production_kernel.rs`（1100 行，16 单测）
      —— `Verdict:179`、`evaluate:207`、`Fact:234`、`Canon:301`、`contradictions:329`、
      `invalidated_by:566`、`default_plan:600`、`replay_key:685`、`CostPair:714`、
      `release_ready:775`、`audit:854`。纯判定：不调模型、不读网络、不写文件。
- [x] 模块注册：`crates/neotrix-neobot/src/lib.rs:28`（`pub mod nt_production_kernel;`）
- [x] CLI 入口：`neotrix-core/src/entry/nt_production.rs`（`ReportView:30`、`run_produce:72`，6 单测）
- [x] 命令注册：`neotrix-core/src/main.rs:202`（`Commands::Produce`，`--spec`/`--json`）；
      派发 `neotrix-core/src/main.rs:1176`（`release_ready=false` ⇒ 退出码 1，可当发布门）
- [x] entry 模块接线：`neotrix-core/src/entry/mod.rs:36`（`mod nt_production;`）、`:52`（re-export）
- [x] 吸收文档：`docs/architecture/absorption/ABSORPTION-2026-10-29-PRODUCTION-KERNEL.md`
      （机制表 + 证据/引文 12 条 + 验证记录 + 未落地清单）
- [x] 榜单普查：`docs/architecture/absorption/ABSORPTION-2026-10-29-TRENDSHIFT-CENSUS.md`
      ＋ `docs/architecture/absorption/data/trendshift-2026-10-29.json`（1300 仓库，456K）
- [x] `.gitignore` 定点解除忽略（`:156-158`，与 `!crates/neotrix-abilities/data/` 同范式），
      理由：吸收文档引文依赖该数据，删了无法复核
- [x] 提交：`7c304b809`（`nt_commit_safe.sh` 临时索引；归属门 rc=0，`undeclared=0`）

## 4. 正在改的文件（关键！逐个列）

无。本窗 9 个路径全部进 `7c304b809`，工作树无本窗残留。

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| （无） | — | — |

## 5. 下一步（按优先级排序）

1. **库侧消费方接线**：`nt_core_plan` / `nt_core_simulate_engine` 改为消费
   `ProductionPlan`/`Measurement`，消除两套计划类型（本批只接 CLI，库侧改动未做）。
   起步点：`crates/neotrix-neobot/src/nt_production_kernel.rs:600`（`default_plan`）。
2. **huacnlee/cargo 的 target 目录 LRU 判据并入 worktree 门**：闲置 7 天先清 → LRU 收敛到
   10GiB/两倍上限 → 近一小时使用的按下不删。判据已记录在吸收文档「未落地与后续」，
   ⛔ 不要新写一套 GC 脚本（会形成两处真源），落点应是 `nt_worktree_gate.sh` 的下一次修订。
3. **trendshift 下一批选源**：1300 条数据已在仓内，按家族查询；选源判据是
   「哪一种失败方式它已用工程手段解决过」，不是按 stars 排。
4. 可选补丁：worktree 验证版 `lib.rs` 曾有 3 行模块注释（`/// 跨域生产核：…`），
   提交版只保留了 `pub mod` 行；若要文档一致性可补上（纯注释，无功能差异）。
   备份在 `/private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/verify-prod-kernel-lib.rs.bak`。

## 6. 阻塞点

无。原先主树 bin 编译被他窗未跟踪 WIP `neotrix-core/src/l5_cognition/nt_crystal_core/nt_browser_stealth.rs`
挡住（4 条语法错误），该窗已于 16:1x 修好；本窗收工前实测 `cargo check -p neotrix --bin neotrix` **rc=0**。

## 7. 给接手会话的话

- 恢复命令：先读本文件 → `git status --short` → `git show --stat 7c304b809`。
- 验证口径（实测教训）：entry 模块树**只在 bin 目标编译**（`neotrix-core/src/entry/mod.rs` 头注）。
  ⛔ 用 `cargo test -p neotrix --lib production` 会匹配到 60 个无关测试，是**假信号**；
  正确命令 `cargo test -p neotrix --bin neotrix entry::nt_production`。
- 命名门：**新增 .rs 必须 `nt_` 前缀**（既有债放行，只拦新增）。本窗首版写成
  `entry/production.rs` 被 pre-commit 判红，改名 `nt_production.rs` 后通过。
- 共享工作树：主树现有他窗文件（`docs/architecture/neobot/…` M、`handoff-neobot-*.attest` M、
  `plugins/scripts/ops/nt-test-registration-check.py` D、`nt_crystal_core/mod.rs` M、
  `nt_browser_stealth.rs` ??、`.playwright-mcp/page-*.yml` ??）——**都不是本窗的**，别提交、别删。
- ⛔ 不推 GitHub（源码只在本地；远端只留介绍内容）。

## 8. 收工自查

### 8.1 worktree 去向

`sh plugins/scripts/ops/nt_worktree_gate.sh check`（收工后实测，2026-10-29 16:14 CST）：

```
/private/tmp/nt_final        | dba8a759b | HEAD | 0 | 87M | 0M | no
/private/tmp/nt_head_check   | 2403642a4 | HEAD | 0 | 87M | 0M | no
/private/tmp/nt_verify2      | d5d5ee2e0 | HEAD | 3 | 87M | 0M | no
/private/tmp/nt_verify_head  | 9d8ff3ec0 | HEAD | 4 | 87M | 0M | no
[worktree-gate] worktree=4 个 | 合计 348M | target 占 0M
[worktree-gate] ⛔ 2 个 worktree 的未提交改动不在任何提交里：/private/tmp/nt_verify2、/private/tmp/nt_verify_head
exit=0
```

| worktree | 用途 | 去向 |
|---|---|---|
| `.worktrees/verify-prod-kernel` | 隔离验证本批生产核（HEAD+本批文件，跑 16+6 测试与 3 种 dogfood） | 已 `prune-one --now` 移除；移除前先存 patch 兜底（`$TMP/verify-prod-kernel-wip.patch`），并逐文件核过 md5 与 HEAD 一致（功能内容 0 差异） |
| `/private/tmp/nt_verify2`、`/private/tmp/nt_verify_head` | **非本窗创建**（既有） | 不动，留给创建者 |

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| 本窗 9 个路径（代码 5＋文档 2＋数据 1＋`.gitignore`） | 生产核 + CLI + 吸收文档 + 榜单数据 | ☑ 已提交 `7c304b809` |
| 主树其余 6 项（neobot 计划/attest/脚本删除/crystal_core mod/nt_browser_stealth/playwright 页） | 他窗 WIP | ☑ 明确弃用（非本窗，未触碰） |

### 8.3 门状态

- `nt_worktree_gate.sh check` exit code：`0`
- 提交前跑过：☑ `cargo test -p neotrix-neobot --lib nt_production_kernel`（16 passed）·
  ☑ `cargo test -p neotrix --bin neotrix entry::nt_production`（6 passed，worktree）·
  ☑ `cargo check -p neotrix --bin neotrix`（主树 rc=0）·
  ☑ `nt_absorption_evidence_gate.py`（新增违规 0）· ☑ `nt_lock_audit.py`（可疑 0 处）
- 门红：
  - pre-commit 命名门（首轮）——**本窗引入**，已改名 `nt_production.rs` 修复；
  - 主树 bin 检查（首轮）——**他窗 WIP**（`nt_browser_stealth.rs:56` 语法错误），收工前他窗已修，复测 rc=0。

### 8.4 记录硬核验

- ☑ 关键动作当轮硬验：`git cat-file -t 7c304b809` → `commit`；归属门
  `check-commit-attribution.sh --commit 7c304b809 --declared decl.txt` → `SUMMARY rc=0 … undeclared=0 missing_lines=0 extra_lines=0`；
  `git log -S 'pub enum Verdict'` 与 `-S 'pub fn run_produce'` 均只命中 `7c304b809`。
- ☑ 时间戳实测：`date '+%Y-%m-%d %H:%M %Z'` → `2026-10-29 16:17 CST`。
- ☑ 三载体对账：本窗**未改** `TODO.yml`（避免共享台账冲突，理由与遗留项全记本件 §5）；
  session 工单即本文件；交接状态表与提交内容一致（9 路径 vs `git show --stat` 9 文件）。
- ☑ 重章：本文件写入后 `python3 plugins/scripts/ops/nt_handoff_attest.py stamp <file>`，`verify` 得 rc=0。

### 8.5 非作者读

| 读件人（窗/子代理） | 日期 | 复核条目 | 裁决 | 证据（命令 + 输出摘录） |
|---|---|---|---|---|
| 待接手窗 | — | `7c304b809` 可解析 / 本件 §3 行号 | 未核（未核 ≠ 通过） | — |

### 8.6 破损归属

| 现象 | 判定方法 | 记账去处 |
|---|---|---|
| 主树 `cargo check --bin neotrix` 首轮 4 条语法错误 | 错误全在 `nt_crystal_core/nt_browser_stealth.rs:56`；该文件 `git ls-files` 不匹配（`??` 未跟踪）⇒ 非 HEAD、非本窗 | **他窗未提交 WIP**；已在他窗修复后复测 rc=0，本窗未代改 |
| 本窗首轮 pre-commit 命名红 | 失败信息点名本窗新增 `entry/production.rs` | **本轮引入**，已改名修复（本提交内） |
| 原先观察到的 `nt_visual_oracle.rs` 损坏 | 本轮复测已不存在（他窗已替换为 `nt_browser_stealth.rs`） | 无记录价值，仅备注 |

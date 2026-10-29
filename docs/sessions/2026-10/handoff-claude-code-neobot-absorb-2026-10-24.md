# Handoff — claude-code / opencode 熔炼 neobot（2026-10-24 本窗）

## 1. 会话标识

- 窗口：claude-code-neobot-absorb-2026-10-24
- 分支：主工作树（共享，148 处未提交大多为他窗 WIP）
- 交接时间：2026-10-24

## 2. 目标

用户指令：熔炼 `/Users/neo/Downloads/data/claude-code-2.8.4`（claude-code 逆向快照）、
opencode 架构理念、及一批远端仓，**构建完善 neotrix / neobot / neocode 的进化迭代任务 TODOs**。

## 3. 已完成

### 3.1 TODO.yml 重建（蜕皮制）

`TODO.yml` 从 `total_items: 0`（历史清零态）重建为 **24 条**（claude-code 特性吸收 10 /
远端熔炼 8 / neotrix-neocode-工程 6），每条带可机器判的 `definition`。经本窗实修，
**4 条已退场**，余 **20 条在账**（`nt_molt.py --check` OK，R1-R4 全过）。

### 3.2 实修落地 4 条 claude-code 特性（每条 = 新模块 + CLI + 单测 + 吸收记录 + 退场）

| TODO 条目 | 新增/改动 | 测试 | 吸收记录 |
|---|---|---|---|
| `neobot-skillify` | `crates/neotrix-neobot/src/nt_skillify.rs`（新，4 单测）+ `lib.rs` + `bin/neobot.rs`（`skill capture`） | 1372 lib | `ABSORPTION-2026-10-24-CLAUDE-CODE-SKILLIFY.md` |
| `neobot-remember` | `crates/neotrix-neobot/src/nt_memory_layers.rs`（新，5 单测）+ `bin/neobot.rs`（`memory review`） | 1378 lib | `ABSORPTION-2026-10-24-CLAUDE-CODE-REMEMBER.md` |
| `neobot-loop` | `nt_routine.rs`（`parse_loop_interval` + 2 单测）+ `bin/neobot.rs`（`routine loop`） | 1380 lib | `ABSORPTION-2026-10-24-CLAUDE-CODE-LOOP.md` |
| `neobot-stuck` | `crates/neotrix-neobot/src/nt_diag_stuck.rs`（新，7 单测）+ `bin/neobot.rs`（`stuck`） | 1387 lib | `ABSORPTION-2026-10-24-CLAUDE-CODE-STUCK.md` |

### 3.3 opencode 架构理念吸收（设计判据，非代码）

已读 `.opencode/agent/{nt-core,build,debug,review}.md`，提炼三条判据并在本轮落地中体现：

1. **evidence-first**（nt-core.md「Never assert health numbers you have not observed」）
   ⇒ `neobot stuck` 全健康直言「未见卡死」不虚构；`memory review` 只报实际分层不臆测；
2. **注意力路由**（nt-core.md 按 health×fog 乘积优先）⇒ 判据留待 `neocode-evolve-harness` 条目，
   本窗未动 core；
3. **技能=指令非能力**（build.md 硬规 + nt_skills 头注释）⇒ skillify 守住「模型仍限网关后 6 工具」边界。

### 3.4 核心设计裁决（防造第二套）

- **loop 化为已有**：`/loop` 的间隔解析落到 `nt_routine`（唯一调度），不另建调度器；
  缺省间隔从上游 10m **改为 15min 地板**（`LOOP_EFFECTIVE_DEFAULT_SECS`），否则默认路径结构性失败；
- **remember 三层收窄**：不设团队层（单机无跨仓真实消费方）；**只提方案零写**
  （单测 `review_is_read_only` 锁死 review 前后文件逐字节不变）；
- **stuck 只读不杀**：无任何 kill 代码路径（诊断 ≠ 处置）。

## 4. 正在改的文件

本窗**只动以下文件**（他窗 WIP 一律未碰）：

| 文件 | 改到什么程度 | 可独立提交 |
|---|---|---|
| `TODO.yml` | 重建 24 条 → 退场 4 条 → 20 条在账 | 是 |
| `crates/neotrix-neobot/src/nt_skillify.rs` | 新建完成，4 单测绿 | 是 |
| `crates/neotrix-neobot/src/nt_memory_layers.rs` | 新建完成，5 单测绿 | 是 |
| `crates/neotrix-neobot/src/nt_diag_stuck.rs` | 新建完成，7 单测绿 | 是 |
| `crates/neotrix-neobot/src/nt_routine.rs` | 加 `parse_loop_interval` + 2 单测（既有行为零改） | 是 |
| `crates/neotrix-neobot/src/lib.rs` | 注册 3 个新 `pub mod` | 是 |
| `crates/neotrix-neobot/src/bin/neobot.rs` | 加 `skill capture` / `memory review` / `routine loop` / `stuck` 4 子命令 | 是 |
| `docs/architecture/absorption/ABSORPTION-2026-10-24-CLAUDE-CODE-{SKILLIFY,REMEMBER,LOOP,STUCK}.md` | 4 份吸收记录，均过证据门 | 是 |

## 5. 下一步（按优先级）

1. **继续退场 TODO 剩余 claude-code 条目**（20 条在账里 priority 高的）：
   `neobot-statusline`（JSON stdin + shell 渲染，语言无关）、
   `neobot-fork-subagent`、`neobot-coordinator`、`neobot-workflow-scripts`；
2. **`neobot-auto-dream`**：动手前必须先做「补缺口 vs 造第二套」分界判定
   （与 `nt_memory` + `nt_compaction` 重叠），判定结论写进条目再决定是否落地；
3. **远端熔炼 8 条**：先对 `humanlayer/12-factor-agents` / `SWE-agent/mini-swe-agent` /
   `rasbt/mini-coding-agent` / `huggingface/smolagents` 做 `raw.githubusercontent.com`
   LICENSE 实读裁决（⛔ 匿名 API 403 误判），再决定取机制还是只取设计判断；
4. **`neocode-evolve-harness`**：opencode 的注意力路由判据在此落地。

## 6. 阻塞点

- **无硬阻塞**。唯一注意：共享工作树 148 处未提交大多为他窗 WIP ⇒ 提交只走
  `nt_commit_safe.sh --declared <清单>`，声明清单 = 上面 §4 表格的文件。

## 7. 给接手会话的话

- 先读本文件 + `git status --short` 核对；⛔ 不要碰 §4 表外文件（尤其
  `neotrix-core/src/l3_embodiment/nt_shield/**` 与 `crates/neotrix-neobot/src/nt_llama.rs`
  —— 后者的 diff 标 `(nt-unwired-spec)` 是他窗改动）；
- 本窗新增 4 个 CLI 子命令可实跑验证：`neobot skill capture` / `neobot memory review` /
  `neobot routine loop --name x "5m /foo"` / `neobot stuck`；
- 剩余 20 条 TODO 均带 `definition`（可机器判判据），逐条按「定点→最小改→单测→退场」推进。

## 8. 收工自查（必填）

### 8.1 worktree 去向

```
[worktree-gate] repo=/Users/neo/Downloads/neotrix mode=check
[worktree-gate] **主树**：148 处未提交 | target 17552M（只报告，不影响退出码）
[worktree-gate] worktree=0 个 | 带未提交改动: 0 个 | 近3h有改动: 0 个
```

- 本会话**新建 worktree：0 个**（未创建，无需 prune）。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| §4 表全部 9 个文件 | 4 特性熔炼 + TODO 重建 | 待提交（走 `nt_commit_safe.sh --declared`） |

### 8.3 门状态

- `nt_worktree_gate.sh check` exit code：**0**；
- `cargo test -p neotrix-neobot --lib`：**1387 passed / 1 ignored**（本窗从 1368 → 1387，+19）；
- `nt_lock_audit.py crates/neotrix-neobot/src`：可疑 **0**；
- `nt_molt.py --check`：**20 条在账，无违规**；
- `nt_absorption_evidence_gate.py`：合规 **18**（本窗 +4），剩余 1 条新增违规是他窗
  `SUGGESTION8-SECOND-LAYER-DECISION-2026-10-21.md`（不在本窗范围）；
- clippy：仅剩 `nt_web.rs:111` `splitn` 1 条**他窗在途文件** warning（本窗文件 0）。

### 8.4 记录硬核验

- ☑ 测试计数前后对照：本窗起始 `cargo test -p neotrix-neobot --lib` = **1368 passed**，
  收尾 = **1387 passed**（+19 = 4+5+2+7+1 交叉项，四个新模块各自单测独立可跑）；
- ☑ e2e 实跑（不以单测为证）：`neobot skill capture` 生成 SKILL.md 被 `skill list/show`
  索引；`neobot memory review` 输出三层分组 + 「未改动任何文件」；`neobot routine loop`
  三条输入实测 900/1200/900s；`neobot stuck` 本机健康直言「未见卡死」；
- ☑ 时间戳：本文件日期 2026-10-24 用 `date` 现取（Asia/Shanghai）；
- ☑ 三载体对账：TODO.yml（20 条）/ 本交接件 §3.2（4 条已退场）/ 吸收记录 4 份一致。

### 8.5 非作者读

待接手窗口填写（本件 stamp 后由非作者窗抽 ≥2 条复核，其中 ≥1 条否证式）。

### 8.6 破损归属

本窗引入的编译/测试失败：**0**（全绿）。HEAD 既有破损：本窗未撞见（改动限于
neotrix-neobot crate，未触 neotrix-core）。

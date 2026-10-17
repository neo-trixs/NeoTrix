# Handoff — neobot 后端五缺口补齐 + DS Bot 取源（2026-10-12）

## 1. 会话标识

- 窗口：opencode 主开发代理会话（承接「NTH 四阶段收尾」，转入后端缺口轮）
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 交接时间：2026-10-12 10:50 CST

## 2. 目标（一句话）

用户指令：「OpenGhost/openmuse/openbot/douchat/DSH 系 吸收**后端代码**，完善补齐 neobot 后端
最薄的地方」+ 选定全部五个缺口（+「其他薄弱处」）；随后追加「吸收 DeepSeek-Bot 是否有启发」。

## 3. 已完成（五缺口全部落地并入库）

| # | 缺口 | 提交 | 测试 | 关键判据 |
|---|---|---|---|---|
| 1 | **Handoff 持久委托** | `e0bfd132a` | 12 | `acceptance_criteria` 必填 · hop≤8 循环守卫 · sticky 取消 · **重启永不自动重跑**（接 `cmd_run` 启动路径） |
| 2 | **Routines 守护循环** | `83517d280` | 9 | 自有实例守卫（死 pid 可抢占）· 15min 兜底轮询 · **空闲轮不清零失败计数** |
| 3 | **Review queue 版本绑定** | `cf22edb01f` | 12 | **复用 `validate_answer`**（不造第二套版本语义）· 过期记 expired 且不接受 · 决策终态 |
| 4 | **Budgets 轮次/任务限额** | `43e129672` | 19 | `convo_budgets` 表 · **先判后消费**（被拦不扣额度）· 装在 nt_agent 建任务唯一收敛点 · fail-closed |
| 5 | **Attention 协调者简报** | `350363c53` | 10 | 跨任务「该看谁」· **missed≠failed**（中断优先）· 显式 `[PASS]` · all-clear 显式写 |
| 文档 | DS Bot 取源复评 + 五缺口全记录 | 同上各批 | — | `ABSORPTION-BACKEND-GAP-2026-10-12.md`（§5.1–5.4 各缺口 + §6 DS Bot + §7 attention） |

**许可裁决（B10.4，raw 实读推翻旧记录）**：MIT 可取码（DSH 系/openmuse/dsh-market/OpenGhost 代码部分）·
openbot = **PolyForm Noncommercial**（用户 2026-10-12 确认非商用，商用前须移除）·
⛔ **douchat = AGPL-3.0 不取码** · ⛔ dshfind 无 LICENSE。
旧记录（`notes/…recon`）按匿名 API 记的「无许可×3」**是错的** —— raw 实读证明各有许可文件。

## 4. 未提交改动去向（本会话结束时）

| 文件 | 内容 | 去向 |
|---|---|---|
| `crates/neotrix-neobot/src/bin/neobot.rs` | budget / attention CLI | ☑ **已入库 `2660941df`**（10:58 整文件提交，含他窗 readiness hunk，commit 内已声明归属）—— 曾暂缓，因「用户要求不留任务」改为整文件提交；**核实过无断链**（他窗符号已随 `92247fe87` 在 HEAD，`--all-targets` 0 error） |
| （已清理）`.neotrix/patches/2026-10-12-nth-architecture.patch` | 兜底 patch | ☑ **已删除** —— 覆盖的 9 个文件全部已入库 ⇒ 陈旧 patch 零恢复价值且误导 |
| 其余未提交 | 全部为他窗（`rsi_exam.rs` / `NTH-DSH-INVERSION` / `unwired-spec-baseline` / 外来 clone 目录 / `main.go` 等） | 不动、不代答 |

## 5. 下一步

**本会话无遗留任务。** 三项曾列的「下一步」现状：

| 原列项 | 现状 |
|---|---|
| 补 CLI 提交 | ✅ 已完成 `2660941df`（整文件提交 + 归属声明 + 无断链核实） |
| review queue 的 agent 侧自动入队 | ✅ **已裁决为「不做」**，解冻条件三条写在 `ABSORPTION-BACKEND-GAP §5.2`（不是悬置待办） |
| DS Bot 的 Chief 编排 | ✅ **已裁决为「不吸」**，理由留档（单人单机无多 bot ⇒ 零读点）；将来做多 bot 再议 |

真正留给下一窗口的只有**他窗在做的事**（`/private/tmp/nt_wt2` 那个 worktree 是他的，勿删）。

## 6. 给接手会话的话

- 基线：`cargo test -p neotrix-neobot --lib` **833 passed / 0 failed**（含 CLI 入库后的终态）。
- ⛔ **混合文件提交判据（本窗口新得）**：纯插入 hunk 无法用 `git apply --cached` 精确落位（会静默贴到文件末尾而 `--stat` 看着正常）⇒ 要么整文件提交并**核实可编译 + 确认他窗符号已在 HEAD**，要么不提交。
- ⛔ 锁审计须带路径：`python3 scripts/ops/nt_lock_audit.py crates/neotrix-neobot/src`（默认只扫 core），**且不接管道**（`$?` 是最后一个命令的）。
- ⛔ **新增跑轮面一律用自由函数**：`check_tool_entrypoints.py` 的调用边正则排除接收者前缀调用
  （`self.tick(..)`/`daemon.run_forever(..)` 不可见）⇒ 方法链上的跑轮点反向链为空 ⇒ 门必报。
  状态用显式参数（`&mut DaemonState` / `&mut DaemonState`）传递。
- ⭐ **本轮最贵的教训**（已在各批记录）：**变异「没 bite」的第一嫌疑是「测试输入恰好让错误实现也能对」**。
  实例：attention 排序测试用 review id `r1`，字母序恰在 `handoff-<uuid>` 之后 ⇒ 去掉 priority 排序
  测试仍绿；改成 `a-review` 才立刻见红。同类还有「fail-open 无人钉」（budget 表被删那条）。
  ⇒ 写完变异钉子**必须实测跑一遍**，红了才算钉住。
- 并发：他窗 `nt_assembly_audit.rs` / `bin/neobot.rs` 活跃编辑中（他正在做 readiness STRICT 闸），
  ⛔ 碰那两个文件前先 `git status --porcelain <file>` + `stat -f %Sm` 查归属。

## 7. 收工自查

### 7.1 worktree 去向

- 本会话新建：`.worktrees/nth-verify-1012`（NTH 验证，已 prune）·
  `.worktrees/handoff-verify-1012`（handoff 验证，已 prune）·
  `.worktrees/budget-verify-1012`（budget 验证，被下一条取代）·
  `.worktrees/b4-verify`（budget+attention 验证，**已 prune --force**，`WT_GONE` 实测）
- `b4-verify` 首次 prune 被拦（脏 + 近 3h 有 `.rs` 活动）⇒ **先确认 7 处脏文件全是我复制的**
  （`git status --porcelain` 逐条核对，无他窗内容）→ 丢弃副本 → 再 prune ⇒ 双闸通过、已收掉。
  ⛔ 未手删目录。**这一步是先喊一声再 `checkout --`**（并行公约）。
- 他窗 3 个（evo/merge-b/nt-v2）**未动**（HEAD 未含于分支，prune 正确跳过）。

### 7.2 门状态

| 门 | 结果 |
|---|---|
| `cargo test -p neotrix-neobot --lib`（干净检出 @350363c53） | **832 passed / 0 failed / 1 ignored** |
| `nt_lock_audit.py crates/neotrix-neobot/src` | 可疑 **0** |
| `check_tool_entrypoints.py` | PASS（19 个跑轮点均有装载点） |
| `cargo check -p neotrix-neobot --all-targets` | RC 0（提交前一刻） |
| `nt_worktree_gate.sh check` | exit **0** |
| `nt_mem_gate.sh` | OPEN（起构建前） |
- 已知红（非本会话引入）：`check-doc-claims.sh` FAIL 4 处 —— 全是 `FOLLOWUP-TASKS-2026-09-09` 里
  trade/genoffice 的既有「零消费者」断言，与本会话无关。
- ⚠️ 门记录纪律：本会话所有数字**带时间戳**，且因他窗并行改动，**权威值一律取干净检出**。
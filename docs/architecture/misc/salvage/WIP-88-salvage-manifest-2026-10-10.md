# 主树 88 处未提交改动 —— 保全清单与归属不可判定说明（2026-10-10）

> ✅ **已于同日解决**：其他窗口全部关停后，经整树验证分 7 批落账，
> 工作树现为 **0 脏文件**。本文档保留为**决策依据与教训**——
> 特别是 §2「为什么当时不能代提」，以及落账过程中查出的真实断裂。
> 解决结果见 §5。

> **这不是一次提交，是一次保全。** 目的：把「88 处改动不在任何提交里」这个
> 已知高风险状态，转换成「88 处改动已落盘可恢复 + 归属已查清为何不能代提」。
> 依据：AGENTS.md §1 收工义务 + 2026-09-28 实测事故（22 worktree 占 28G、
> **850 处未提交改动不在任何提交里**，事后大扫除误删，靠 patch 找回）。

## 1. 保全物（位于 gitignore 目录，不污染仓库）

| 文件 | 内容 | 体积 |
|---|---|---|
| `.neotrix/worktree-salvage/2026-10-10/tracked-modified.patch` | 62 处 `M` + 1 处 `D` + 1 处 `RM` 的完整 diff | 520K / 11924 行 |
| `.neotrix/worktree-salvage/2026-10-10/untracked-files.tar.gz` | 23 个未跟踪文件（**已排除** 7.2GB 运行时 `.neotrix/knowledge.db`，那是运行期状态不是源码） | 328K |

**恢复方式**（目标必须是**干净**的 HEAD 树；本 patch 编码的是「当前脏树相对 HEAD 的差异」，
在已含这些改动的树上 apply 必然失败，那是正确的，不是包坏了）：
```bash
# 完整性自检（在当前脏树上反向验证：rc=0 即 patch 精确对应当前 diff）
git apply --reverse --check .neotrix/worktree-salvage/2026-10-10/tracked-modified.patch

# 恢复到干净树后再正向应用
git checkout HEAD -- .   # ⚠️ 会丢弃工作树改动，务必先确认保全包已验证
git apply .neotrix/worktree-salvage/2026-10-10/tracked-modified.patch
tar -xzf .neotrix/worktree-salvage/2026-10-10/untracked-files.tar.gz
```
✅ 本包已实测：`--reverse --check` **rc=0**（patch 与当前 diff 逐字一致）。
⛔ 恢复前先确认目标工作树无同名改动，否则会覆盖后来者的工作。

## 2. 为什么**不能**代提（归属实测，不可判定）

我做了归属取证，结论是**这不是「多窗」，是「无法判定」**：

- 88 个文件被 **94 份** `docs/sessions/handoff-*.md` 提及。
- 下列文件被**几十份** handoff 同时提及 —— 属引用噪声而非认领：

| 文件 | 被几份 handoff 提及 |
|---|---|
| `neotrix-core/src/entry/mod.rs` | 54 |
| `neotrix-core/src/l5_cognition/mod.rs` | 54 |
| `neotrix-core/src/l1_action/nt_act/nt_act_trade/mod.rs` | 54 |
| `plugins/scripts/ops/nt_worktree_gate.sh` | 49 |
| `crates/neotrix-types/Cargo.toml` | 34 |

⇒ 提及数**不能**当归属证据。对这些文件，任何「按 handoff 归类后再提交」的做法
都是**任选赢家**，而代提的后果不可逆：他窗半成品进了我的 commit，
原作者回来时既看不到自己的改动、也已被别人替他做了入库决定。

**另有已确认的双窗共管**（真歧义，非噪声）：
`crates/neotrix-neobot/src/nt_core.rs` 同时被 hotplug 窗（278 行）与本窗（1 行 `&dyn`）改动；
`crates/nt-core-capability-tree/src/dispatch.rs` 被 2 份 handoff 提及。

## 3. 本窗已尽的责任

- 本窗触及的 22 个文件**全部已提交**（9 笔 `--only` 提交，逐笔 `git show --stat` 自查归属）。
- 与当前 88 个脏文件的**交集为 0**（已实测）。
- 他窗暂存区的 `entry/agent.rs` 与 `com.neotrix.todo-sync.plist.in` **未动**。

## 4. 剩下的正确处置（需各窗自行认领）

每个窗口回来时：认领自己那部分 → `git add <显式路径>` → `git commit --only <同一批>`。
⛔ 共享 index 下禁 `-A`；`--only` 也挡不住别人把你扫进他的 commit，
提交后必须 `git log -S` / `git show --stat` 自查归属。

⚠️ 本清单为**取证快照**。文件集合随时变，恢复前务必重跑
`git status --porcelain` 核对，勿凭本文档数字行事。
## 5. ✅ 解决结果（2026-10-10 晚，他窗全部关停后）

关停确认：未提交文件最后写入 17:30，取证时刻 22:16，**4.75h 无活动**；
且整树带这 88 个文件 `cargo check` rc=0 / lib 13160 绿 ⇒ 它们**彼此一致**，
不是破碎半成品。故按主题分 7 批落账（每批 `--only` + 自查归属）：

| 批次 | 内容 |
|---|---|
| A | 能力插件热插拔窗 5 项交付物（按其 handoff §2 表逐项核对） |
| B | trade-kb 库本体 + 2 bin + 接线 |
| C | entry 三命令（doctor/plugins/capabilities）+ 接线 |
| D | capability-tree 四件套 + nt_core_traits |
| E | plugins/scripts/ops 门脚本 + 3 份 baseline + CI workflow + Makefile |
| F | L0/L1/L2/L4/L5 跨层 19 文件（必须整批，拆开有编译不过的中间态） |
| G | 层归属表 / 吸收源台账 / skill 文档 / 依赖元数据 |

**落账中查出两处真实断裂**（若不落账就一直在）：

1. ⛔ **fresh clone 是坏的**：已提交的 `neotrix-core/Cargo.toml` 里 `[[bin]]`
   指向 `trade_kb_{build,query}.rs`，而这两个文件**从未进过任何提交**
   ⇒ 任何新克隆/CI 必然失败（与 `handoff-d2-wave3` 记录的「6 feature 全红」同型）。
   B 批入库即修复。
2. ⛔ **7.2GB 运行期库没被 ignore**：`.neotrix/knowledge.db` 一直以 `??` 躺在
   `git status`，任何一次 `git add -A` 都会拖它进提交。已加 `.gitignore`。

**另处理**：
- 退役 `entry/agent.rs`（17 行 STUB，`run_agent_tui` 全仓零调用、无 `mod` 声明）
- plist 模板改 `.in` 后缀（similarity 100%）
- 10 个 `.neotrix/patches/*.patch` **不入库**（临时兜底件，嵌绝对路径/行号，
  内容已被正式提交覆盖），改为 `.gitignore`

**最终验证**：工作树 0 脏文件 / `check rc=0` / lib **13160 passed 0 failed** /
lock 0 / layer rc=0（PASS 0 new；12 known）/ plugins rc=0。

**遗留**（非本清单范围）：`.worktrees/merge-b` 仍有 3 处未提交改动；
3 个 stash 为各窗**有意封存**（消息里写明何时合），未 pop。
其中 `stash@{2}` 的外部备份 `/tmp/nt-backup-20260928` 已随 /tmp 清空消失，
但 stash 本体仍在 git 中，内容未丢。

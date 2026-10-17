# 遗留物抢救报告 · 2026-10-10

> 范围：`.worktrees/merge-b` 的 3 处未提交改动 + `stash@{2}` 丢失的外部备份。
> 性质：**纯 git / 文件系统取证**。⛔ 全程未运行任何 cargo 命令（遵 AGENTS.md §2 并行公约）。
> 所有数字均附复跑命令；无法证实的一律显式标注「未证实」，不猜。

---

## 一、结论速览

| 项 | 结果 |
|---|---|
| merge-b 3 处改动 | 已备份，**内容有意义**（前 2 处是同一个连贯动作） |
| 双闸 (a) `status --porcelain` | ⛔ **FAIL**（3 条，非空） |
| 双闸 (b) `branch -a --contains HEAD` | ⛔ **FAIL**（0 个真实 ref） |
| ⛔ **额外发现** | `1a48ecd33` **不在任何 ref 中** —— 删 worktree 会让这个提交变成不可达垃圾 |
| stash@{2} 的 untracked | ✅ **确实在 stash 里**，239 个文件，未丢失 |
| 备份路径 | `.neotrix/worktree-salvage/{merge-b-2026-10-10,stash2-preflight-20260928}.patch` |

---

## 二、Task 1：`.worktrees/merge-b`

### 2.1 三处改动分别是什么

⚠️ **取证粒度提示**：其中 1 处是**已暂存（staged）**的。`git diff`（不带 `HEAD`）**看不到它**，
必须用 `git diff HEAD` 或 `git diff --cached`。只看 `git diff` 会得出「只有 2 处改动」的错误结论。

`git status --porcelain`（3 条）：

```
 M Cargo.lock                                 ← 未暂存
 M docs/architecture/CODE-TOPOLOGY.md          ← 未暂存
D  neotrix-core/src/l0_substrate/proxy_daemon_wrapper.rs   ← 已暂存（D 在第一列）
```

| # | 文件 | 状态 | 规模 |
|---|---|---|---|
| 1 | `neotrix-core/src/l0_substrate/proxy_daemon_wrapper.rs` | **已暂存删除** | −22 行 |
| 2 | `docs/architecture/CODE-TOPOLOGY.md` | 未暂存 | ±14 行 |
| 3 | `Cargo.lock` | 未暂存 | +2207 / −79（**170 包增、3 包减**） |

### 2.2 改动 1 + 2 是同一个连贯动作（已证实）

worktree 的 HEAD 提交正是这个模块：

```
1a48ecd33 refactor(l0): 第二棵树第 1/8 模块回流 —— proxy_daemon_wrapper
```

该提交声称用 `git mv` 把文件搬进 L0（"保留历史"），**但它没搬干净**：

```bash
git ls-tree HEAD -r --name-only | grep proxy_daemon_wrapper
# → neotrix-core/src/l0_substrate/proxy_daemon_wrapper.rs   ← 新位置
# → neotrix-core/src/l0_substrate/proxy_daemon_wrapper.rs        ← 旧位置的残留副本
```

而 `neotrix/mod.rs` 里**已经没有**这个模块的声明：

```bash
git show HEAD:neotrix-core/src/neotrix/mod.rs | grep -n proxy_daemon_wrapper
# 无命中（exit=1）⇒ 该文件不被编译，是死孤儿
git show HEAD:neotrix-core/src/l0_substrate/mod.rs | grep -n proxy_daemon_wrapper
# 101:pub mod proxy_daemon_wrapper;   ← 只有 L0 这边是活的
```

⇒ **改动 1 是删掉这个没搬干净的孤儿副本**，属于对该提交的补完，**不是误删、不是垃圾**。
改动 2 正是随之而来的拓扑重算，两组数字严格对应：

| 指标 | 改前 | 改后 | 差 |
|---|---:|---:|---:|
| 第二棵树 文件数 | 130 | 129 | −1 |
| 第二棵树 行数 | 44,908 | 44,885 | −23 |
| `l0_substrate` 文件数 | 48 | 49 | **+1** |
| `l0_substrate` 行数 | 20,261 | 20,284 | **+23** |
| 逃过层门 文件数 | 129 | 128 | −1 |

（−23/+23 而非 ±22，是因为文件末尾换行计入；L0 侧 +1 文件正是新落位的那个副本。）

### 2.3 改动 3（`Cargo.lock`）性质存疑 —— 未证实

**它不属于「1/8 回流」这件事**：一个 22 行、零依赖的模块搬迁，不可能带来 170 个新包。

关键证据：该 lockfile **与仓库里任何一个 ref 都不匹配**（逐 ref 遍历 `git for-each-ref` 比对 blob，无命中），
所以它不是「另一条分支的 lockfile 被直接复制过来」这么简单。

最自洽的解释（**属推断，非证实**）：有人在 `apps/neobot-desktop` 存在（HEAD 树里确实有，
`git ls-tree 1a48ecd33 apps/` 可见）的情况下跑了**工作区级**构建，导致 Cargo 把 Tauri 的
传递依赖解析进 lock：

```bash
git show 1a48ecd33:Cargo.lock | grep -c 'name = "wry"'   # → 0   已提交 lock 里没有
grep -c 'name = "wry"' .worktrees/merge-b/Cargo.lock      # → 1   脏 lock 里有
```

⇒ 建议 owner 裁决时**单独对待**这一条：它是构建副作用而非设计变更，
直接提交会把依赖锁大幅改写。（本次未做任何处理。）

### 2.4 归属证据（非猜测）

| 证据 | 内容 |
|---|---|
| 提交本身 | HEAD `1a48ecd33` 标题即「第二棵树第 1/8 模块回流」，与改动 1/2 同主题 |
| 他窗交接件 | `docs/sessions/2026-09/handoff-secondtree-reflow-20260930.md:172` 记录<br>`.worktrees/merge-b  1a48ecd3  脏3  4784M  近3h: YES  ⛔ 他窗在用` —— **「脏3」与实测 3 条完全吻合** |
| 交接件同页 | 该文件第 83 行：本会话「他窗 3 个 worktree（… `.worktrees/merge-b` …）**未碰**」⇒ 这 3 处改动不是该交接件作者留下的 |
| mtime 时序 | `Cargo.lock` 09-30 13:09:32 → `CODE-TOPOLOGY.md` 13:12:06 → 提交 13:12:36，**同一会话内连续动作** |
| 并发检查 | mtime 距今 10 天（今天 2026-10-10），**不存在「秒级正在写入」** ⇒ 非活跃他窗（AGENTS.md §3） |

⇒ 结论：属于 2026-09-30 那个做「第二棵树回流」的窗口，**该窗口已关闭**（用户告知他窗均已收工）。

### 2.5 双闸结果 —— **两道都不过**

**闸 (a) `git status --porcelain` 为空？**
⛔ **FAIL** —— 3 条记录，非空。

**闸 (b) `git branch -a --contains HEAD` 非空？**
⛔ **FAIL**，且这里有个**字面陷阱**，必须说清：

```bash
git branch -a --contains HEAD
# → * (no branch)          ← 看着"非空"，其实这一行是 detached HEAD 标记，不是分支

git branch -a --contains HEAD --format='%(refname)' | wc -l   # → 1，值是 "(no branch)"
git for-each-ref --contains HEAD --format='%(refname)'        # → 0 个 ref
git for-each-ref --points-at  HEAD --format='%(refname)'      # → 0 个 ref
```

⇒ 严格判定：**没有任何真实分支包含该提交**。闸 (b) 不过。

### 2.6 ⛔ 超出任务范围但必须上报的发现：提交本身是孤儿

> 这一条比「3 处脏文件」严重得多，是本次取证最重要的产出。

```bash
git merge-base HEAD feat/multi-agent-absorb-2026-10-08
# → 5830e5c6f  （正好是 HEAD~1）
git rev-list --count HEAD ^feat/multi-agent-absorb-2026-10-08   # → 1
git merge-base --is-ancestor 1a48ecd33 HEAD; echo $?             # → 1（非祖先）
```

⇒ `1a48ecd33` 是**唯一 1 个只存在于该 worktree、且不被任何 ref 引用**的提交。
**只备份 patch 是不够的**：patch 只保住 3 处脏改动，**保不住这个提交本身**。
一旦 worktree 被 prune，该提交即不可达，`git gc` 随时会把它回收掉。

**建议 owner 动作（二选一，本次均未执行）**：
- 建一个 ref 锚住它，例如 `git branch salvage/merge-b-1a48ecd33 1a48ecd33`；
- 或把它 cherry-pick / 合到正式分支后再清理 worktree。

---

## 三、Task 2：`stash@{2}` 的外部备份

### 3.1 原外部备份已消失（已证实）

```bash
ls -d /tmp/nt-backup-20260928
# → ls: /tmp/nt-backup-20260928: No such file or directory
```

`/tmp` 本就被系统清理，该安全网确实没了。**但 stash 本身完好，内容未丢。**

### 3.2 stash 的 untracked 内容 —— ✅ 在里面，未丢失

这是本次最需要如实回答的问题。**结论：确实捕获了，不存在不可恢复的内容。**

| 判据 | 命令 | 结果 |
|---|---|---|
| stash 是否有 untracked 父提交 | `git rev-list --parents -n1 stash@{2}` | **num_parents=3** ⇒ 有 |
| untracked 提交树里几个文件 | `git ls-tree -r --name-only 'stash@{2}^3' \| wc -l` | **239** |
| 仅 tracked 的文件数 | `git stash show --name-only 'stash@{2}'` | **759** |
| 含 untracked 的文件数 | `git stash show --include-untracked --name-only 'stash@{2}'` | **998** |
| 集合差（= 纯 untracked） | `comm -13 tracked all` | **239**（两种方法互相印证） |

⚠️ **与 message 的数字对不上，如实记录**：message 写「240 untracked」，实测是 **239**，
差 1。定位到具体文件：patch 里有 240 条 `new file mode`，其中
`neotrix-core/src/test_home_lock.rs` **同时**出现在「tracked 列表」和「新建文件列表」里
（该文件既被记为 tracked 改动、又被记为新增）。除此之外 239 两法一致。
**未证实**该文件为何双重记录（疑似 `git rm` 后又产生同名未跟踪副本），不影响其余 239 个的结论。

### 3.3 ⛔ 一处会导致静默丢内容的操作，已避开

```bash
# ⛔ 错误做法：会静默丢掉全部 239 个 untracked 文件
git stash show --binary -p "stash@{2}" > backup.patch

# ✅ 本次采用
git stash show --binary --include-untracked -p "stash@{2}" > backup.patch
```
**少了 `--include-untracked`，patch 里不会有一个未跟踪文件，且命令不报错。**

### 3.4 patch 已生成并通过正确性验证

**验证方式说明（此处踩过一个坑，如实记录）**：
先试了 `git apply --reverse --check`，**大面积失败**。但这**不是 patch 损坏**：
stash 的基线在 `feat/capability-absorb-20260828`，而主工作树早已分叉，
拿主树当前内容去反向套用本来就套不上。（中途还因 `| head` 管道导致 `$?` 取到
`head` 的退出码而非 git 的，是 AGENTS.md 里 L11「管道 `$?` 是最后一个命令的」的同型坑。）

**正确验证**：把 stash 自己的基线读进临时 index 再检查（不碰仓库、不碰真实 index）：

```bash
BASE=$(git rev-parse "stash@{2}^1")          # ecd10d3e…
GIT_INDEX_FILE=/tmp/_idx_salvage git read-tree "$BASE"
GIT_INDEX_FILE=/tmp/_idx_salvage git apply --cached --check <patch>
# → RC=0，0 条 error   ⇒ patch 有效
```

（先前报过的 `corrupt patch at :363010` 是反向套用解析到一半时的误导性位置信息；
该行经查是普通 SVG 内容行，非损坏。）

### 3.5 持久化锚点（即使 stash 被 drop 也还能追回）

| 对象 | SHA |
|---|---|
| stash 提交 | `797fb3b7aa78b9af6dd4f40c277371fb6031e320` |
| 基线 (parent 1) | `ecd10d3e5c1856727e8c6a582d373257babecf8f` |
| 索引态 (parent 2) | `68029de2355b3173787e76107372ffb70a7fe76d` |
| **untracked 态 (parent 3)** | `e698fb41c251e1bf318b41d0c1439710cafc48c4` |

基线 `ecd10d3e` 被 **9 个分支**包含（含当前分支 `feat/multi-agent-absorb-2026-10-08`
与 `feat/capability-absorb-20260828`）⇒ patch 的基线是**稳固可达**的，不会因分支清理而失效。

---

### 3.6 ⛔ 目录里已有前几次抢救的备份 —— 其中一份是**残缺的**

取证时发现 `.neotrix/worktree-salvage/` 里早就有 merge-b 的备份，
必须核对，否则容易误以为「以前已经抢救过了」：

| 文件 | 时间 | 覆盖文件数 | 完整性 |
|---|---|---:|---|
| `merge-b-20261001.patch` | 10-01 20:43 | 3 | ✅ 完整 |
| `merge-b.patch` | 10-09 12:54 | **2** | ⛔ **残缺** |
| `merge-b-2026-10-10.patch` | 本次 | 3 | ✅ 完整 |

⛔ **`merge-b.patch`（10-09）漏掉了「已暂存删除」那一条**（只剩 `Cargo.lock` +
`CODE-TOPOLOGY.md`，无 `proxy_daemon_wrapper.rs`）—— 正是 §2.1 那个
`git diff` vs `git diff HEAD` 的坑。**若当初有人拿这份 patch 当保险、
再把 worktree prune 掉，孤儿文件的删除就会静默丢失。**

另有两个 0 字节的 `*.untracked.txt`（`merge-b.untracked.txt` 等）——
说明历史上用「patch + untracked 清单」这套时，**untracked 侧多次抓取为空**。

### 3.7 merge-b 状态自 10-01 起未变（实测）

10-01 的备份与本次的备份逐行对比，**全部 6 行差异都是 `index` 行的 blob 缩写位数**
（8 位 vs 10 位，属 `--abbrev` 设置差异），**所有 hunk 内容逐字节相同**：

```bash
diff merge-b-20261001.patch merge-b-2026-10-10.patch
# 6 行差异，全部形如：
# < index 66f5c6d0..7477a724 100644
# > index 66f5c6d0a..7477a7241 100644
```

⇒ 佐证 §2.4：merge-b 自 10-01 起**状态静止约 9 天**，不是活跃写入的窗口。

---

## 四、备份产物清单

`.neotrix/worktree-salvage/` 已确认被 gitignore（`.gitignore:329`），不会污染工作区。

| 文件 | 大小 | 行数 | 覆盖 |
|---|---:|---:|---|
| `.neotrix/worktree-salvage/merge-b-2026-10-10.patch` | 82,566 B (~81 KiB) | 3,460 | merge-b 的 3 处改动 |
| `.neotrix/worktree-salvage/stash2-preflight-20260928.patch` | 24,793,584 B (~23.6 MiB) | 408,810 | stash@{2} 全部 998 个文件 |

merge-b patch 的验证：`git -C .worktrees/merge-b apply --reverse --check <patch>` → **RC=0**
（覆盖 3 个文件），即 patch 与当前脏状态完全一致。

⛔ **注意**：两个 patch 都在 `.neotrix/` 下，而 `.neotrix/` 是 **gitignored** ⇒
**这些备份本身不受版本控制保护**。真正的保护仍来自 git 对象本身
（merge-b 的提交 `1a48ecd33`、stash `797fb3b7`）。patch 只是 portable 的第二副本。

---

## 五、我**没有**做的事，以及原因

| 未做 | 原因 |
|---|---|
| ⛔ 删除 / prune `.worktrees/merge-b` | 明确指令禁止；且双闸两道都不过。**且已证实该 worktree 独占 1 个无引用提交**，删除有实质丢失风险 |
| ⛔ pop / drop / 任何修改 stash | 明确指令禁止；stash 是当前最可靠的备份本体 |
| ⛔ 建分支/标签锚住 `1a48ecd33` | 会改变仓库 ref 状态，属 owner 决策，我只上报不动手 |
| ⛔ 处理 `Cargo.lock` | 性质存疑（疑构建副作用），未证实前不改 |
| ⛔ 运行任何 cargo 命令 | 他窗正在构建，AGENTS.md §2 禁止并行全量构建 |
| ⛔ 碰 `apps/`、`deny.toml` 等 stash 内其他文件 | 与本次两个任务无关 |
| — 未提交本次报告之外的任何改动 | 主工作树全程保持 0 脏文件（`git status --porcelain` 起止均为空） |

## 六、留给 owner 的待决项

1. **【高】`1a48ecd33` 无任何 ref 引用** —— 删 worktree 前先建分支锚住，否则提交会被 gc 回收。
2. **【中】`Cargo.lock` 脏改动** —— 建议丢弃（疑工作区级构建副作用），勿随 reflow 一起提交。
3. **【中】第二棵树回流进度** —— 该窗口做到「1/8」即中断；交接件 §⑧ 记录还剩
   `nt_file_ability` / `nt_crystal_core` / `nt_core_error` / `nt_core_event_bus` 4 个模块。
4. **【低】`.neotrix/worktree-salvage/` 是 gitignored** —— 若希望这些 patch 长期留存，
   需另找受版本控制或备份盘的位置。
5. **【中】清理该目录里的历史残件** —— `merge-b.patch`(10-09) 残缺（漏已暂存删除），
   多个 `*.untracked.txt` 为 0 字节。留着会误导下一个 agent「已经抢救过了」。
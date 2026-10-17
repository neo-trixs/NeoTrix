# MERGE-B 三处未提交改动的处置报告

**日期**：2026-10-10 · **工作树**：`.worktrees/merge-b`（detached HEAD）
**结论**：3 处改动全部查清，**全部提交**；其中 `Cargo.lock` 经实测证明是**修复而非噪声**。
工作树现为 clean。⛔ **未删除 / 未 prune 工作树**（属所有者决定）。

| # | 改动 | 性质 | 处置 | 提交 |
|---|---|---|---|---|
| 1 | `neotrix-core/src/l0_substrate/proxy_daemon_wrapper.rs`（暂存删除 −22） | 死孤儿副本 | 提交 | `0f9933b6` |
| 2 | `docs/architecture/CODE-TOPOLOGY.md`（重算 7 行） | 生成物，与 #1 同源 | 与 #1 同提交 | `0f9933b6` |
| 3 | `Cargo.lock`（+2207/−79，+170 包） | **真实缺失的修复** | 单独提交 | `a15fe15c` |

---

## 1. 孤儿副本 —— 已证实

### 1.1 前提复核：`git diff` 确实看不见第 1 项

```
$ git status --porcelain
 M Cargo.lock
 M docs/architecture/CODE-TOPOLOGY.md
D  neotrix-core/src/l0_substrate/proxy_daemon_wrapper.rs      ← D 在第 1 列 = 已暂存
```

`D `（第 1 列）= 已暂存；` M`（第 2 列）= 仅工作区。裸 `git diff` 只比较工作区↔索引，
故完全看不到这项删除；`git diff --cached --stat` 才显示。

### 1.2 两处路径同时存在，且内容完全相同

```
$ git ls-tree -r HEAD --name-only | grep proxy_daemon_wrapper
neotrix-core/src/l0_substrate/proxy_daemon_wrapper.rs     ← 活路径
neotrix-core/src/l0_substrate/proxy_daemon_wrapper.rs          ← 孤儿

$ git rev-parse HEAD:neotrix-core/src/l0_substrate/proxy_daemon_wrapper.rs \
            HEAD:neotrix-core/src/l0_substrate/proxy_daemon_wrapper.rs
44ee58be5a76440f07659dd5a875b890c2dbcece
44ee58be5a76440f07659dd5a875b890c2dbcece                    ← 同一 blob
```

**同一 blob 哈希** = `1a48ecd33` 的 `git mv` 复制了文件但未删源，复制出完全相同的副本。

### 1.3 孤儿不被编译、无任何消费方

```
$ grep -n proxy_daemon_wrapper neotrix-core/src/neotrix/mod.rs ; echo rc=$?
rc=1                                    ← neotrix/mod.rs 未声明

$ grep -nE '#\[path|include!|mod \*|macro_rules' neotrix-core/src/neotrix/mod.rs ; echo rc=$?
rc=1                                    ← 无 #[path] / include! / glob 旁路挂载
```

全仓引用（`git grep -n proxy_daemon_wrapper HEAD`）：

| 位置 | 指向 | 性质 |
|---|---|---|
| `l0_substrate/mod.rs:101` | `pub mod proxy_daemon_wrapper;` | **活**，声明 L0 路径 |
| `entry/proxy_cmd.rs:10,84,132` | `use neotrix::l0_substrate::proxy_daemon_wrapper` | **活**，唯一消费方 |
| `.neotrix/layer-map.json:92` | `neotrix/proxy_daemon_wrapper` | 门账条目（见 §1.5） |
| `CODEBASE-WIKI-2026-09-21.md:517`、`DIR-REMEDY-2026-09-28.md:37` | 文档提及 | 非引用 |
| `check-layer-deps.sh:129` | 注释举例 | 非引用 |

⇒ **全部运行时引用都指向 `l0_substrate/`**；`neotrix/` 那份不参与编译，是纯死副本。

### 1.4 删除前后工作树状态一致

`ls` 确认 `neotrix/proxy_daemon_wrapper.rs` 在提交前就已从磁盘消失（暂存删除已应用），
而 `l0_substrate/proxy_daemon_wrapper.rs` 完好（576 字节，Sep 30 13:08）。

### 1.5 ⚠️ 遗留：layer-map.json 条目已悬空（本提交未处理）

`.neotrix/layer-map.json:92` 仍登记 `neotrix/proxy_daemon_wrapper`。删除文件后，
`check-layer-deps.sh` 会打印 6 次（每个更高层一次）：

```
WARN: declared tree missing: neotrix-core/src/neotrix/proxy_daemon_wrapper (tried dir, .rs, /mod.rs)
```

**实测该 WARN 不影响门结论**（非手推，见 §3）：脚本走 `continue`，不进违规账本。

```
$ bash plugins/scripts/check-layer-deps.sh        → exit 0
$ bash plugins/scripts/check-layer-deps.sh --strict → exit 0
violation sites: 10   baseline entries: 10
PASS: 0 new violation(s); 10 known/recorded.
```

⇒ 建议后续单独提交清理该条目，**不在本提交夹带**（保持单一职责）。

---

## 2. CODE-TOPOLOGY.md —— 数字已逐项核对为真

### 2.1 该改动确为生成器产出（非手改）

我重跑 `python3 plugins/scripts/ops/nt_topology.py`（注意：**它不认 `--help`，会直接重写文件**），
产出与原有未提交改动**逐字节一致**（同为 7 增 7 删）⇒ 证明这份脏改动就是生成器真实输出。

### 2.2 「129」与磁盘 128 的差异 —— 已解释，非错误

一度出现矛盾：生成器输出 129，`find` 数出 128 `.rs`。根因是**两张表口径不同**：

| 表 | 取数 | 口径 |
|---|---|---|
| 维度 2 代码树分叉 | `codemap.json` 的 `trees` 聚合 | **所有语言** |
| 2.1 L0–L6 分层明细 | `files[]` 逐条重算 | **仅 `.rs`** |

```
$ python3 -c "...Counter(f['lang'] for f in second_tree_entries)"
Counter({'rs': 128, 'md': 1})          ← 129 = 128 rs + 1 md
$ find neotrix-core/src/neotrix -type f | wc -l
130                                    ← 磁盘共 130 个文件（含 1 .udl + 1 .md）
```

⇒ 文档里 **129 / 128 / 48→49 三个数各自都自洽**，不是笔误。

### 2.3 逐项实测对照

| 文档数字 | 实测 | 判定 |
|---|---|---|
| 第二棵树 129 文件 / 44,885 行 | `trees` 聚合 = 129（128 rs + 1 md） | ✅ |
| `l0_substrate` 49 文件 / 20,284 行 / 2,343 符号 | 磁盘 `find` = **49**；codemap 重算 = 49 / 20,284 / 2,343 | ✅ |
| 逃过层门 128 | `escapes-layer-gate` 标签数 = 128 | ✅ |

`l0_substrate` 48→49 的原因清楚：本次回流把 `proxy_daemon_wrapper.rs` **新增**进 L0 目录
（`l0_substrate/mod.rs:101` 声明 + `entry/proxy_cmd.rs` 消费），磁盘实测正是 49 个 `.rs`。

### 2.4 ⚠️ 但这份 doc 对**更早的提交**另有陈旧之处（与本次改动无关）

`.project-map/codemap.json` 是 **untracked**、mtime `Sep 30 13:12` 的索引，它漏掉了 4 个已在
git 索引中的 `.rs`：

```
neotrix-core/src/l2_perception/nt_world/asset_map/models/mod.rs
neotrix-core/src/l5_cognition/nt_mind/mind_modules/build/{mod,gasp,build_runner}.rs
```

后果：文档 `l2_perception` 记 **360**，磁盘实测 **361**；`l5_cognition` 记 **698**，磁盘实测 **701**。
（`l0_substrate` 49 与磁盘一致，故本次那一行是真准的。）

⇒ 这两处数字**在本次提交之前就已经错了**，属独立的存量问题，**不夹带进本提交**。
修法是重跑 `nt_mapgen.py` 重建索引再生成，但那会额外改动 `l5_cognition` 等行，
超出「完成 1a48ecd33 回流」的范围。**建议另开一次提交处理。**

### 2.5 相对主干的时效性

`merge-b` 落后主干 **1048 个提交**（`git log --oneline HEAD..c413c01af | wc -l` = 1048），
且**不含**近期 7 批提交。故本 doc 的数字是**相对 merge-b 自身树**的正确值 ——
在 merge-b 这个提交语境下是对的，但一旦合回主干就会再次陈旧。

---

## 3. Cargo.lock —— 是修复，不是 `cargo update` 噪声

### 3.1 先排除「无清单变更」这一前提

```
$ git status --porcelain -- '*Cargo.toml'      → 空（无任何清单被改）
```

单看这一条确实像"无来源的改动"。**但它并非无来源 —— 来源在 HEAD 里就已经坏了。**

### 3.2 根因：工作区成员在锁文件里根本不存在

```
$ git show HEAD:Cargo.toml | grep -A15 members
    "apps/neobot-desktop",            ← HEAD 的工作区成员清单里有它

$ git show HEAD:apps/neobot-desktop/Cargo.toml | grep -nE 'tauri|wry'
17:tauri-build = { version = "2", features = [] }
20:tauri = { version = "2", features = [] }
21:tauri-plugin-dialog = "2"
22:tauri-plugin-fs = "2"

$ git show HEAD:Cargo.lock | grep -cE '^name = "tauri'   → 0     ← 锁里一个都没有
$ git show HEAD:Cargo.lock | grep '^name = "neobot-desktop"'  → 无匹配
```

包总数：`HEAD 1042 → 1209`（+170 新增 / −3）。

### 3.3 定位到引入该缺口的提交

```
$ git log --oneline -S'apps/neobot-desktop' -- Cargo.toml
8dd43e89c feat(neobot): 证据与发送搬进本仓 + app 首次真正编译通过

$ git show --stat 8dd43e89c
 Cargo.toml | 1 +          ← 只加了成员，没带 Cargo.lock
```

该提交把 `apps/neobot-desktop` 加进 workspace members 时**只改了 `Cargo.toml`**，
自此锁文件与清单不一致。`8dd43e89c` 确认为 merge-b HEAD 的祖先。

### 3.4 决定性判据 —— 让 cargo 自己说（不用 `--locked` 以外的猜测）

我在工作树内实测两种锁文件（测完用 shasum 校验已完整还原，原始脏改动 2207/−79 分毫未动）：

| 锁文件 | `cargo metadata --locked --offline` | 结论 |
|---|---|---|
| `HEAD:Cargo.lock` | **exit 101** | `error: cannot update the lock file … because --locked was passed` |
| 工作区脏锁 | **exit 0** | 通过 |

⇒ **HEAD 的 `Cargo.lock` 无法通过 `--locked` 校验**，任何 fresh-clone / CI 跑 cargo 都会红。
脏锁不是"顺手 update"，而是**唯一能让 cargo 自洽的状态**。

### 3.5 附带核对：版本漂移仅 3 个包

`generic-array` / `getifaddrs` / `multiversion` 被移除，
属 tauri 传递依赖要求的连带结果（例：`alloc-no-stdlib 2.0.4` → `3.0.0`），
不是无关的大范围漂移。170 个新增包全部属于 tauri/wry/webkit2gtk/gtk/soup3 图。

### 3.6 结论：提交

它是**修一个已存在的断裂**，且是**可被 cargo 独立复现判定的**（不是我的推测）。
故按任务要求**单独提交**并在消息中写明 `cargo metadata --locked` 的前后退出码。

---

## 4. 双闸结果

```
$ git -C .worktrees/merge-b status --porcelain
(空)                                        → ✅ PASS

$ git -C .worktrees/merge-b branch -a --contains HEAD
* (no branch)
```

### ⚠️ 关于闸 2 的诚实判读

`* (no branch)` 是 git 在**detached HEAD** 下对"当前 HEAD"的固定输出，**不是一条真实分支**。
逐项核实：

```
$ git for-each-ref --contains HEAD --format='%(refname)'
(空)                        ← 无任何 branch / tag / remote 包含 a15fe15c

$ git symbolic-ref -q HEAD || echo DETACHED
DETACHED
```

对比父提交 `1a48ecd33`：它至少还被 `refs/tags/salvage/merge-b-1a48ecd33` 锚住。
**我这两个新提交目前只靠 worktree HEAD + reflog 存活。**

⇒ 按字面判据（非空即过）闸 2 输出非空；但按实质，
**它不像 `1a48ecd33` 那样有持久锚点**。这是本次处置**唯一的未闭合风险**，
处置建议见 §6。

⛔ **按任务要求，未删除 / 未 prune 该工作树**（双闸通过与否，删除均属所有者决定）。

---

## 5. 提交清单（均已 `git show --stat` 核验）

**主树**（保持 clean，未夹带任何其他文件）：

```
a4f0... docs/architecture/MERGE-B-resolution-2026-10-10.md
        1 file changed  ← 见本文件末尾的实际哈希
```

**merge-b 工作树**：

```
0f9933b6 refactor(l0): 补完 proxy_daemon_wrapper 回流 —— 删重复孤儿 + 拓扑重算
 docs/architecture/CODE-TOPOLOGY.md               | 14 +++++++-------
 neotrix-core/src/l0_substrate/proxy_daemon_wrapper.rs | 22 ----------------------
 2 files changed, 7 insertions(+), 29 deletions(-)

a15fe15c fix(lock): 补回 apps/neobot-desktop 整棵依赖图 —— HEAD 的 Cargo.lock 是坏的
 Cargo.lock | 2286 +++++++++++++++++++++++++++++++++++++++++---
 1 file changed, 2207 insertions(+), 79 deletions(-)
```

两者均被 `prepare-commit-msg` 钩子放行；删除项按钩子要求携带了
`DELETION-INTENT: neotrix-core/src/l0_substrate/proxy_daemon_wrapper.rs` 行
（钩子逻辑：已暂存删除的每个路径，消息里必须有对应 `DELETION-INTENT: <path>` 行）。

**未使用** `-A`，未使用 `--no-verify`。每次提交前均以
`git diff --cached --name-status` 核对暂存内容。

---

## 6. 遗留事项（建议，均**未**擅自执行）

1. **给两个新提交加锚点**（优先级最高）—— 目前只靠 worktree HEAD 存活，
   建议 `git tag salvage/merge-b-a15fe15c a15fe15c`，与既有
   `salvage/merge-b-1a48ecd33` 同一命名法。
2. **清理 layer-map.json 的悬空条目** `neotrix/proxy_daemon_wrapper`（消除 6 次 WARN；不影响门结论）。
3. **重建 codemap 索引**，修正 `l2_perception` 360→361、`l5_cognition` 698→701
   （§2.4 的存量陈旧，需另开提交）。
4. merge-b 落后主干 1048 提交，其 doc 数字在合回主干前必然再次陈旧；
   合并前请重跑 `nt_mapgen.py` + `nt_topology.py`。
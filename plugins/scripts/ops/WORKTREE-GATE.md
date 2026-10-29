# nt_worktree_gate.sh —— worktree 门

多窗口并行时的 worktree 约束与磁盘体检。**不代替判断，只强制证据。**

## 为什么存在

2026-09-28 实测事故（`RUST-STANDARDS.md` §17.7 R-DISK-1~7）：

- 22 个 worktree 占 **28G**，其中 **16.6G 是 `target/` 编译产物**，真实工作区每个 < 1M
- 15 个 worktree 合计 **850 处未提交改动**，**不在任何提交里** ——
  `git branch -a --contains` 判不出来，删目录即永久丢失（单个曾有 758 处）
- 因只看"已合入分支"就删，我误删过 `ratchet`（4 处脏文件），靠 patch 兜底才恢复

## 用法

```sh
sh scripts/ops/nt_worktree_gate.sh check              # 体检 + 分类（只读；含兜底 patch 存量/龄报告）
sh scripts/ops/nt_worktree_gate.sh clean              # 清 target（零风险；三守卫：根下/symlink/挂载）
sh scripts/ops/nt_worktree_gate.sh clean --dry-run    # 只报告删什么，不删（T3MP3ST 熔炼）
sh scripts/ops/nt_worktree_gate.sh prune              # 干跑：报告哪些可删
sh scripts/ops/nt_worktree_gate.sh prune --force      # 实删（须双闸 + 兜底）
sh scripts/ops/nt_worktree_gate.sh prune-one <path> [--now]   # 定向回收**单个**（2026-10-18 增；见下节）
sh scripts/ops/nt_worktree_gate.sh selftest           # 合成夹具 12 断言（/tmp，trap 回收）
```

## 定向回收（prune-one，2026-10-18 增）

**背景**：`prune --force` 是**全量**语义（无单目标参数），跨窗并行时容易把别的窗口的活动
worktree 一并收走。`prune-one <path> [--now]` 补齐「只删这一个」的安全路径——委托同目录的
`nt_worktree_prune_one.sh`，闸门按 R-DISK-2/5 收紧：

| 闸 | 判据 | 违反时 |
|---|---|---|
| ① dirty=0 | `git status --porcelain` 非空即拒 | rc=4（先 patch/提交，或走 gate 兜底流程） |
| ② 静默 ≥3h | 180 分钟内有任何文件变动即拒 | rc=5（收工后再来，或显式 `--now`） |

- `--now` **只覆盖闸②**（用于刚建的合成/自窗 worktree），**不覆盖闸①**，也挡不住脏。
- 删除动作只调 `git worktree remove`（**无** `--force`）——git 自带脏树拒删兜底。
- 非本仓注册 worktree / 主树 / 不存在 → rc=3；删除失败 → rc=6。
- 脚本自带 `--selftest` 合成夹具：活跃闸、脏闸、定向性（留旁证 worktree）、不存在目标
  四态断言，活态须删对、死态须拒。

## 退出码

| 码 | 含义 | 该做什么 |
|---|---|---|
| 0 | 无事 | — |
| 2 | 有 cargo 在跑（仅 `clean` 模式） | 让位（`R-DISK-4`） |
| 3 | **仅** target 累计超阈值 | `clean` 零风险回收 |
| 4 | 有 worktree 带未提交改动（**含**体积超阈值时也报此码） | `prune` 会先兜底，**别手删** |

### ⭐ 两条判据**同时**成立时，「脏」优先（2026-10-01 修正）

⛔ 旧实现是「体积 ⇒ `exit 3`」**先命中并 return**，脏判据的 `exit 4`
**永远到不了** ⇒ 退出码**只反映体积**。
实测这不是理论问题：2 个脏 worktree、6 处未提交改动时 rc=3，
而 `.githooks/pre-push` 的 `case` 里 `3)` 只打印建议、`LEAK=0`
⇒ **pre-push 当时正在放行**这些改动。掩盖 bug 是**活的**。

现在：**两条判据都会打印**（体积信息不丢），退出码取**更危险的**那个。
⚠️ **行为变化**：两者同时成立时 rc 由 3 变 4 ⇒ pre-push **开始真正拦截**。
这是修复，但属「突然变严」—— 首次遇到请先读本节。

### 主树**只报告、不阻断**

`check` 会打印**主树**的未提交处数与 target 体积，但**不计入**退出码。
⛔ 刻意不纳入阻断：实测主树长期有十几处未提交与上百 GB target，
纳入后退出码会**永久**非 0 ⇒ `.githooks/pre-push` 会在**几乎每次 push**
上硬失败 ⇒ 把诊断改进变成流程阻断。**那些改动该怎么处理由人决定**，
不该由门替人决定。

### ⚠️ `.githooks/pre-push` 与本表是**强耦合**

`pre-push` 按**具体码值** `case`，且必须保留 `*)` **fail-closed 兜底** ——
否则门一改判据，未知码会**静默落空**，脏 worktree 拦截**无声消失**。
改本表时**必须**同步改 hook。

## 三条硬约束（脚本已内建，人工也必须遵守）

1. **`prune` 双闸**：HEAD 须含于某分支；**近 3h 无 `.rs` 改动**这一条
   **仅在该 worktree 本身有脏文件时才要求**（2026-09-29 修正，代码已如此）。
   ⓘ 本文档此前写的是「**且** 近 3h 无 `.rs` 改动」⇒ **与代码漂移**，已改。
   理由：mtime 判据对**干净** worktree 是误报（别人在主树写 `.rs` 会污染
   它的时间戳直觉），去掉误报让门更准确，不是放松。
   "已合入分支" ≠ "可删" —— 未提交改动不在任何提交里。
2. **`prune` 兜底**：有脏文件时先导出 patch + 未跟踪清单，并用
   `git apply --check --reverse` 校验可回放，**校验不过就拒绝删**。
3. **判据同向**：任一判据指向"有工作"即放弃。R-DISK-7 的教训 ——
  本轮我曾把 `lsof +D` 无输出误读成"无进程占用"，而它对近 3k 文件的目录
  会超时无输出；同时 mtime 判据写死了时间窗。**两者矛盾时不得下结论。**

## 兜底档

`prune` 自动写到 `.neotrix/worktree-salvage/`（可用 `NT_WT_SALVAGE` 改路径）：

```
<name>.patch            git diff（已跟踪文件）
<name>.untracked.txt    status --porcelain | grep '^??'（patch 不含未跟踪内容）
```

回放：`git -C <worktree> apply --3way <name>.patch`

`check` 每次报告存量个数/体积/超 7 天数（TTL-at-creation 熔炼，只报告不自动删 ——
patch 是他窗安全网，自动删即制造 343a346d 类事故；超期由人认领后自行删除）。

## 熔炼来源（2026-10-16）

- `tobi/disktree`（MIT，removal.rs 全文）：只删扫描根下＋symlink 拒绝＋挂载边界停删
  ⇒ `clean_one` 三守卫；执行前重验（此前已补）已有；trash-first≈我方 patch 兜底同构。
- T3MP3ST（AGPL 只取设计）：every-script `--self-test` ⇒ 本门 `selftest`；
  `update --dry-run` ⇒ `clean --dry-run`。
- supervisor idle-TTL ⇒ 兜底 patch 龄报告（只读，不自动删）。
- `huacnlee/cargo`（MIT OR Apache-2.0，README:93-98）：闲置先清 → LRU 收敛 →
  最近使用的按下不删 ⇒ `plan_clean`（2026-10-29 增，见上节）。两处阈值合并为
  本脚本一处真源，未另写 GC 脚本。
- 不熔：跨卷字节归因（prune 无字节投影面，硬加即注水）；cargo-sweep 式
  incremental 快删（本仓 `incremental=false`＋sccache，`target/debug/incremental`
  实测 0M，熔了无物可清）；`clean --dry-run` 有 cargo 在跑时同样让位（单一路
  径，保守）。
- 附带修复（变异探针实锤）：macOS `/bin/sh`（bash 3.2）`set -u` 下 `$var` 紧跟
  全角字符会被解析进变量名而 crash ⇒ 本脚本 `$var` 后凡紧跟非 ASCII 一律
  `${var}` 花括号式（全仓同型扫描仅此文件两处，已修）。

## target 回收策略（2026-10-29 增，huacnlee/cargo 判据）

`clean` 不再「见 target 就删」，先过 `plan_clean` 纯策略（可被 selftest 用合成数据证伪）：

1. **热保护**：target 目录最近 `NT_WT_HOT_MIN` 分钟（默认 60）动过 ⇒ 不碰，可能正有构建在写。
2. **闲置先清**：闲置 ≥ `NT_WT_IDLE_DAYS` 天（默认 7）⇒ 先清，不看容量。
3. **LRU 收敛**：其余按 target 目录 mtime 升序清理，直到保留总量 < `NT_WT_TARGET_CAP_MB`
   （默认 10240）。保留总量 = 热的 + 未被清理的候选；闲置项本就要删，不计入。

- 只对**非主树** worktree 生效（主树 target 只报告，理由见上节「主树只报告」）。
  主树 target 超 `NT_WT_TARGET_CAP_MB` 时 `check` 会多打一行
  `主树 target NM ≥ cap CM（超 XM）` + 人工处理提示 —— **不自动删**，因为清主树
  target 等于让当前窗口全量重建，这个代价只能由人判断。`main_target_advice` 是纯函数，
  `selftest` 用「超/不超」两个夹具覆盖，变异探针（阈值改成永不触发）实测见红。
- `clean --dry-run` 打印每条 `clean/keep` 决策与理由（`hot`／`idle`／`lru`／`under-cap`）。
- 删除动作仍走 `clean_one` 三守卫（根下/symlink/挂载），策略只决定**删哪些**，
  不绕过任何守卫。
- `selftest` 覆盖：热保留、闲置先清、LRU 清最旧、压到上限后保留较新、热目录超限也不清。
  变异探针（把 LRU 阈值提到 999999）实测该组断言见红。

## 环境变量

| 变量 | 默认 | 用途 |
|---|---|---|
| `NT_WT_TARGET_MB` | 1024 | target 累计超此值（MB）即提示可回收 |
| `NT_WT_TARGET_CAP_MB` | 10240 | `clean` 的 LRU 保留上限（MB） |
| `NT_WT_IDLE_DAYS` | 7 | 闲置多少天先清（不看容量） |
| `NT_WT_HOT_MIN` | 60 | target 最近多少分钟动过就不碰 |
| `NT_WT_SALVAGE` | `.neotrix/worktree-salvage` | 兜底 patch 输出目录 |

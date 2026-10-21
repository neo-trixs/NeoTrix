# handoff — 代码注释装饰符号清理 + 门重写（2026-10-20）

> 窗口：`decor-noise-clean` · 主题：把「代码注释里只用语言文字」这条标准**机械化**并落地清理。
> 前置读：`AGENTS.md`（Always-On Core Rules）· `RUST-STANDARDS.md §17.12`（本窗立的规则）·
> `RUST-STANDARDS.md §17.11`（取证粒度纪律）。

## 1. 一句话

用户要求「移除代码文件里的 ⭐ 符号，清理此类垃圾，保证代码文件的干净标准」，并追加
「此类 ⛔ 格式的符号也不要增加，代码文档里只有语言文字，不要搞这些装饰符号」。

⇒ 本窗把这条标准**从人工约定变成可执行门**：先普查（全代码面 9183 处装饰符号），
再写精确的注释定位器（不误伤字符串字面量），清理 **799 个文件 / 13408 处**，
并重写那道**原本在 CI 上恒绿**的门。

## 2. 做了什么

### 2.1 新增工具 `plugins/scripts/ops/nt_decor_noise.py`

- 契约（ADR-RUST-PYTHON-SEAM §3）：`nt_` 前缀 + `--selftest` + 退出码 0/1/2 + stdlib-only。
  已过仓内 `check-capability-scripts.sh`（C1–C6 全绿）。
- **按语言精确定位注释区**（不是正则猜）：
  | 语言 | 定位方式 |
  |---|---|
  | Rust | 自写词法扫描（跳过字符串 / 字符 / 原始字符串 `r#"…"#` / 嵌套块注释） |
  | Python | `tokenize` 取 COMMENT token + `ast` 判 docstring |
  | Shell | 跳过引号内与 heredoc 体 |
  | JS/MJS | 跳过字符串 / 模板串 / regex 字面量 |
- 模式：`--scan`（门用，判红）/ `--clean`（默认 dry-run，`--apply` 才写盘）/ `--selftest` /
  `--update-baseline`（重建存量清单）。

### 2.2 重写门 `plugins/scripts/ops/nt-no-star-noise.sh`

旧实现有**两个结构缺陷**（都属「报 PASS 却结构上不可能失败」）：

| # | 缺陷 | 实测证据 |
|---|---|---|
| ① | 口径只覆盖 `.rs` | `.py`/`.sh`/`.mjs` 合计 **1880 处**装饰符号在门的射程之外 |
| ② | 判据是 `git diff` 的 `+` 行 | **CI 的干净检出上 diff 为空 ⇒ 恒绿**。实测：干净 worktree 上旧门输出 `PASS —— 相对 HEAD 无 .rs 改动` rc=0 |

⇒ 新实现 = **全树扫描**（不是 diff），判据交给上面的扫描器。
实测**干净检出上能判红**（这是旧门做不到的）。

### 2.3 存量用「棘轮清单」而非永久豁免

`plugins/scripts/decor-noise-baseline.txt`（新建）：只登记**确实还有**装饰符号的文件
⇒ 清理完自动消失 ⇒ **单调收缩**；且登记过的文件**超过登记数即判红** ⇒ 清单不会变成
永久遮蔽罩（那正是「空转门」的形状）。

### 2.4 标准写进正典

- `RUST-STANDARDS.md §17.12`（新）= 规则 R-DECOR-1 + 两条判据边界 + 机械化指针。
- `DOCUMENTATION-MAP.md`：§一 登记新清单文件；§三 禁止行为新增第 9 条。
- `.neotrix/task-index.json`：`no-star-noise` 条目按新行为改写；新增 `decor-noise-clean` 条目。
- `.github/workflows/ci.yml`：该 job 的注释与 step 名按新语义更新（**命令未变**，故 CI 接线不需改）。

### 2.5 写进 codemap 与 agent 提示（防「其他对话再生成」）

用户要求「更新到 codemap，避免其他对话再生成此类符号」。**先查清 codemap 的真实形状**：

| 面 | 性质 | 能不能手改 |
|---|---|---|
| `.project-map/codemap.json` | **gitignored 缓存**（`.gitignore:358`） | ⛔ 手改会被下次重建覆盖 |
| `docs/architecture/misc/misc/CODE-TOPOLOGY.md` | **生成物**（`nt_topology.py` 写） | ⛔ 头注明写「改它会被下次重建覆盖」 |
| `nt_mapgen.py` / `nt_topology.py` | **生成器** | ✅ 唯一持久入口 |

⇒ 改的是**生成器**，不是产物。

**顺带修掉一个真 bug**：`nt_topology.py` 的 `OUT` 指向 `docs/architecture/CODE-TOPOLOGY.md`，
但 `4d553b8c5`（文档目录熔炼）把真文件移到了 `docs/architecture/misc/misc/` 且**没同步生成器**
⇒ 生成器一直往一个**不被 git 跟踪**的路径写（该路径从不存在）
⇒ 真拓扑图自 2026-10-17 起**再没更新过**（快照写 rs 2,780 / loc 894,668，实测已 2,997 / 1,011,351）。
已修 `OUT` ⇒ 拓扑图恢复可再生。

**落地的 5 个面**：

| # | 面 | 落地内容 |
|---|---|---|
| 1 | `.opencode/agent/build.md` | 加进「NeoTrix Rules (Hard)」清单 ⇒ **每个写码的 agent 都会读到**（这是最直接的「其他对话不再生成」） |
| 2 | `nt_topology.py` 维度 7（新增） | 生成物里带「注释装饰符号」实测维度 + 规则指针 + 存量 Top15 ⇒ 读拓扑图即知规则 |
| 3 | `nt_mapgen.py` per-file tag | `decor-noise:<n>` tag 标出「该文件注释里还有 n 处」⇒ codemap **机器可读**地带债；实测 mapgen 1.1s |
| 4 | `.githooks/pre-commit` 3.7（新增） | **blocking**（CI 之外的第一道拦截 ⇒ 其他窗口本地提交即被拦） |
| 5 | `AGENTS.md` Key Locations | 加「代码地图」一行（指针守恒：只给判据+去哪读） |

## 3. 判据边界（最容易做错的两条）

1. **只管注释区，不管字符串字面量。** 断言消息（`assert_eq!(x, 3, "⭐ …")`）与
   运行时输出（`say "[worktree-gate] ⛔ …"`）里的符号是**内容** ——
   实测 `.githooks/pre-push:72` 依赖 worktree 门输出里的 `⛔` 子串，删了会破消费者。
   ⇒ 实测：worktree 门清理后，运行时 `⛔` 计数 **11 → 11**（注释里的 `⛔` 5 → 0）。
2. **同一行若还有别的语义型 emoji ⇒ 整行不删。** 那行在**谈论这些符号**。

## 4. 自审抓到的两个真缺陷（都已修 + 有回归测试）

| 缺陷 | 现象 | 修法 |
|---|---|---|
| A | 把**语义型** emoji 当装饰删了 | `// ① **emoji 宽度**：`🧠 📦 🔧 ⚡` 实测均占 **2 列**` ⇒ 📦🔧⚡ 是**被测量的对象**，删掉就把证据删了。⇒ 语义型移出符号表 + 行级上下文规则（同行有其它语义 emoji ⇒ 整行不删） |
| B | 符号紧贴注释符时缺空格 | `//⛔ 不 derive(Debug)` ⇒ `//不 derive(Debug)`（`//x` 风格不一致）⇒ 补分隔空格 |

⇒ 两个缺陷都是**先跑出来、再发现**的，不是读代码看出来的。
已从受影响文件**逐行还原**（语义 emoji / 紧贴标记各 1 处），并写成 selftest 回归用例
（用例 ⑭⑮⑯⑰⑱）。

## 5. 证据（全部实测，非推断）

| 验证 | 结果 |
|---|---|
| Rust **字符串字面量完整性** | 2924 个 .rs 与仓内**独立**实现 `nt_topology._strip_noncode` 交叉校验 ⇒ **违规 0** |
| Python token 流完整性 | 148 个 .py ⇒ **token 流违规 0** |
| **行数不变**（基线按行号定位） | 854 个改动文件 ⇒ **行数变化 0** |
| 语言语法 | 改动 .py 全 `py_compile` 过；.sh 全 `bash -n` 过；.mjs 全 `node --check` 过；.yml/.toml 全解析过 |
| Rust 编译 | `cargo check -p neotrix --lib` 过；`cargo check --all-targets -p neotrix` 过（告警为存量） |
| Rust 测试 | `cargo test -p neotrix --lib` ⇒ **14539 passed / 0 failed** / 41 ignored |
| 锁审计 | `nt_lock_audit.py` ⇒ **可疑 0 处**（改 .rs 后按 AGENTS.md 重跑） |
| 门**能判红** | 干净检出上新门判红 rc=1（旧门同场景 rc=0 恒绿）⇒ 已跨实现对比 |
| 棘轮 | 登记 1 处的文件写成 2 处 ⇒ 判红并点名「已登记 1 处，现为 2 处」 |
| codemap 门 | `check-codemap.sh` PASS（4581 files，schema+覆盖+分类全过） |
| 拓扑图可再生 | 修 `OUT` 后重跑 ⇒ 写入**被跟踪**路径；rs 2,997 / loc 1,011,351（修前是过期快照 2,780 / 894,668） |
| mapgen 带 tag | 实测 1.1s（修前 6.4s，增量 < 2s）；per-file `decor-noise:<n>` 生效 |

## 6. 附带裁决：「修裁判」P0 四条的复核（2026-10-20）

用户追问「按标准最优解 + 长期进化路线给核心建议」时，顺带核了路线文档
`ROADMAP-REDUNDANCY-FLAT-MISALIGN-2026-10-07.md` §2 注册在 `TODO.yml` 的 4 条
「修裁判」P0。**复核方式：变异探针 + 实测，不是"读代码像修好了"**。

| P0 | 复核结论 | 证据 | 动作 |
|---|---|---|---|
| **T0-1** `DeadCodeFitness` | 已修（可判红） | `82fc2c11d`（裁定 1A）：`.passed` 被断言 + 专测 `arch_fitness_dead_code_result_is_consumed`。**变异探针**：往 `failures` 注入一条合成违规 ⇒ 该测试**真转红**（`0 passed; 1 failed`）并点名该项 ⇒ 判据**结构上能失败** | **退场** |
| **T0-2** `ArchLayer` | 已修（能分类 + 回归护栏） | `d539e8d3e`（裁定 ②B 层词汇归一，`REAL_DIRS` = 真实目录名）· `235cacce8`（裁定 5C 报告层不报绿灯谎：`classified` 计数 + 0 时诚实报 Info）· 递归进层目录 · 回归护栏 `tests.rs:110-150` | **退场** |
| **T0-3** `content_omitted` | 仍开，**前提已变** | 原证据链的 UI 树（`apps/neobot-desktop/neobot-ui`）**已于 2026-10-18 整体删除** ⇒ 现状是「写端在、UI 端整棵树没了」；`rg --glob '*.tsx' --glob '*.ts'` = 0 命中。⚠️ 2026-10-07 交接件声称的「渲染+i18n+轨迹门（已变异验证）」**不在树里** ⇒ 该声称**不可采信**。假承诺仍在 `nt_store_changes.rs:8` | 保留，证据刷新 |
| **T0-4** 三套层词汇 | 仍开 | 词表 A 已与目录名归一（②B）⇒ 冲突面**缩小但未清**。⚠️ **影响面修正**：路线文档记 1071 个 `.rs`，实测 **2480** ⇒ 大 2.3 倍 | 保留，证据刷新 |

**落账**（三处同源，互相印证）：
- `TODO.yml`：两条退场（35→33，`meta.total_items` 同步，`nt_molt.py --check` rc=0）
- 路线文档 §2 加**裁决表**（原文保留为史实，不改写历史；§0/§1 加「已过期」标注）
- `ADJUDICATION-2026-10-20.md` §5.1（执行结果）+ `FOLLOWUP-TASKS-2026-10-20.md` E2 行（已解除）

> ⚠️ **踩坑记录**：`nt_trade_idempotency.rs`（他窗在途）当时**编译不过** ⇒ 变异探针第一次
> 跑成了「编译失败」而非「断言转红」⇒ 差点误判 T0-1 未修。⇒ 改在
> `git worktree add --detach` 的**干净树**里跑探针才拿到真结论。
> ⇒ 教训：**探针必须在干净树跑**（脏树的编译错误会伪装成判据失败）。

## 7. 未做的事 / 边界（留给后续）

1. **43 个文件仍带装饰符号** ⇒ 已进棘轮清单。全部是**他窗在途 WIP**
   （如 `crates/nt-core-capability-tree/src/nt_term.rs` 是 untracked 新文件），
   本窗**不碰**（AGENTS.md「同文件不要两个窗口并行改」）。
   ⇒ 他窗收工时跑一次 `python3 plugins/scripts/ops/nt_decor_noise.py --clean --apply`
   + `--update-baseline` 即可让清单收缩。
2. **`.md` 文档不在本窗范围**（工具的 `CODE_EXTS` 不含 `.md`）。用户说的「代码文档」
   落在「代码里的注释/docstring」上；`docs/**/*.md` 是散文，不动。
3. **字符串字面量里的装饰符号一律保留**（见 §3 判据边界 1）—— 除非用户另行裁决。
4. **T0-3 / T0-4 仍开**（见 §6）：T0-3 的完成定义需按新前提重定（桌面端 `desktop-ui/`
   是否重建该渲染面？）；T0-4 是**架构决策**（保留哪一套层词汇 + 映射表），需用户裁决。


## 8. 本窗改动清单（归属）

| 类别 | 文件 |
|---|---|
| 新增 | `plugins/scripts/ops/nt_decor_noise.py` · `plugins/scripts/decor-noise-baseline.txt` |
| 重写 | `plugins/scripts/ops/nt-no-star-noise.sh` |
| 点缀更新 | `RUST-STANDARDS.md`（+§17.12）· `DOCUMENTATION-MAP.md`（2 处）· `AGENTS.md`（97→102 条 + 代码地图行，**顺带修 claims-numbers 门此前就红着的存量漂移**）· `.neotrix/task-index.json`（3 条）· `.github/workflows/ci.yml`（仅注释与 step 名） |
| **codemap 侧** | `.opencode/agent/build.md`（Rules 加 1 条）· `.githooks/pre-commit`（+3.7 blocking 段）· `plugins/scripts/ops/nt_topology.py`（修 `OUT` 路径 + 新增维度 7）· `plugins/scripts/ops/nt_mapgen.py`（+`decor-noise` tag）· `docs/architecture/misc/misc/CODE-TOPOLOGY.md`（**生成物**，重跑后更新） |
| 批量清理 | **799 个代码文件**（.rs/.py/.sh/.mjs/.toml/.yml/.txt）—— **只改注释行**，行数不变 |

## 9. 收工自查（必填）

### 9.1 worktree 去向

- 本窗**新建**过 6 个临时 worktree（`/tmp/nt_star_clean_verify`、`/tmp/nt_gate_clean`、
  `/tmp/nt_gate_ratchet`、`/tmp/nt_gate_fail`、`/tmp/nt_mine_only`、`/tmp/nt_codemap_verify`、`/tmp/nt_t01_probe`）⇒ **全部已
  `git worktree remove --force` 收掉**（未手删目录）。
- 本窗**未**新建仓内 worktree（`.worktrees/*` 下的 4 个是**他窗**的，未动）。
- `sh plugins/scripts/ops/nt_worktree_gate.sh check` 输出见 §9.5。

### 9.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `plugins/scripts/ops/nt_decor_noise.py` | 新增扫描器/清理器 | **本窗未提交**（待主人过目） |
| `plugins/scripts/decor-noise-baseline.txt` | 新增棘轮清单 | 同上 |
| `plugins/scripts/ops/nt-no-star-noise.sh` | 重写门 | 同上 |
| 799 个代码文件 | 仅注释行去装饰符号 | 同上（**未提交**，避免与并发窗的 `--only` 夹带混淆） |
| `RUST-STANDARDS.md` / `DOCUMENTATION-MAP.md` / `AGENTS.md` / `.neotrix/task-index.json` / `.github/workflows/ci.yml` | 标准与接线 | 同上 |
| `.opencode/agent/build.md` | agent 硬规则清单 +1 条（**防「其他对话再生成」的主面**） | 同上 |
| `.githooks/pre-commit` | 3.7 blocking 段（CI 之外的第一道拦截） | 同上 |
| `plugins/scripts/ops/nt_topology.py` | 修 `OUT` 陈旧路径 + 新增维度 7 | 同上 |
| `plugins/scripts/ops/nt_mapgen.py` | 新增 per-file `decor-noise:<n>` tag | 同上 |
| `docs/architecture/misc/misc/CODE-TOPOLOGY.md` | **生成物**（重跑后更新：rs 2,997 / loc 1,011,351，维度 7 新增） | 同上 |
| `TODO.yml` | 「修裁判」两条**退场**（35→33）+ 两条证据刷新 + `meta.context` 追加本窗裁决 | 同上 |
| `docs/architecture/misc/roadmap/ROADMAP-REDUNDANCY-FLAT-MISALIGN-2026-10-07.md` | §2 加**裁决表**（T0-1/T0-2 已修经变异探针证明；T0-3 前提已变；T0-4 影响面修正）+ §0/§1「已过期」标注 | 同上 |
| `docs/architecture/misc/governance/ADJUDICATION-2026-10-20.md` | §5.1 记执行结果 + 建议 4 行标已执行 | 同上 |
| `docs/architecture/misc/roadmap/FOLLOWUP-TASKS-2026-10-20.md` | E2 行标 ✅ 已解除 | 同上 |

> ✅ **已提交（2026-10-21）**，拆成 4 笔（每笔 `--only` 显式路径）：
>
> | commit | 内容 | 规模 |
> |---|---|---|
> | `86d179a31` | feat(gate)：工具 + 门重写 + 5 个面接线 + 交接件 | 11 files |
> | `85263c5cf` | style(code)：786 个文件的注释清理 | 4326 增 / 4326 删（**行数不变**） |
> | `e95d204bf` | docs(standard)：R-DECOR-1 落账 + 路线文档 4 条 P0 裁决 | 5 files |
> | `96d6723f5` | chore(gate)：刷新存量基线（并发窗新提交带来的债） | 1 file |
>
> **防夹带的三道验证**（共享工作树 900+ 文件有并发窗 WIP）：
> 1. 786 个待提交文件**逐个**验证「在 HEAD 上重放本变换 ⇒ 与工作树逐字节相同」
>    ⇒ 确认不含他窗改动（**0 不匹配**）。
> 2. 113 个他窗在途文件（`git status` 脏且含非注释改动）**全部排除**；
>    提交后核对「被排除文件混入提交数 = **0**」。
> 3. 提交后 `git log -S` 自查归属（R-DECOR-1 / decor-noise / judge-* 三处命中我的 commit）。
>
> ⚠️ **共享 index 夹带在本窗复现了第二次**：`776d8d496` 之后，**`b34c2f938`**
（他窗「落 D7 已关 ＋ E5b 收敛」）又把我 `TODO.yml` 的改动（T0-3 退场 ＋ 新增
`neobot-changes-panel-ui` ＋ 46 条同步）一并带入，**且该窗未在提交信息里说明**
⇒ 第一次有说明、第二次没有 ⇒ 「靠自觉」这条路**不成立**（第二次就是证据）
⇒ 这正是本窗已登记的 `commit-attribution-gate`（阶段 2）要收口的东西。
⚠️ **他窗 `776d8d496` 把我 `TODO.yml` 的 2 条退场卷进了它自己的 commit**
> （`--only` 取工作树内容 ⇒ 共享 index 的老问题）。该窗**主动书面说明了**
> （其 commit message 的「归属说明」段）⇒ 接受，不回退。
> ⇒ 本窗的 `TODO.yml` 改动已落地（`total_items` 35→33，他窗再 +1 条自己的 = 34）。
>
> ⚠️ 另有他窗在同期就同一主题写了裁决件
> `docs/architecture/decision/DECISION-decor-noise-semantic-trio-2026-10-20.md`
> ⇒ **结论一致**：它以我的 `RUST-STANDARDS.md §17.12` 为**唯一判据**、点名
> `nt-no-star-noise.sh` + `nt_decor_noise.py` + 棘轮基线为该规则的**机械化**，
> 并判「markdown 文档不在该规则域内」⇒ **与本窗实现互补不冲突**（已核对，无歧义）。

### 9.3 假设与前提

- 「代码文档」= 代码里的**注释/docstring**（不含 `docs/**/*.md`）—— 若用户本意含
  markdown 散文，需另行裁决（`CODE_EXTS` 加 `.md` 即可，但会命中 4215 处 ⭐/6964 处 ⛔，
  建议分开做）。
- 字符串字面量里的符号是**内容**（有仓内证据：pre-push 依赖 ⛔ 子串），故不删。

### 9.4 风险提示

| 风险 | 缓解 |
|---|---|
| 他窗在途文件被本窗误改 | 清理时**按 `git status` 跳过 dirty 文件**；实证本窗只碰了 799 个**干净**文件 |
| 门在 CI 上恒绿（复发） | 判据改为**全树扫描**；已实测**干净检出上能判红**；棘轮保证清单不会变遮蔽罩 |
| 删掉消费者依赖的输出符号 | 字符串字面量**不删**；实测 worktree 门运行时 `⛔` 计数不变 |
| 删掉「被测量的对象」 | 语义型 emoji 移出符号表 + 行级上下文规则；有回归用例 |
| 基线按行号定位失效 | 清理**不改变行数**（854 文件实测 0 变化） |

### 9.5 收工门输出

```
$ sh plugins/scripts/ops/nt_worktree_gate.sh check
（本窗新建的临时 worktree 已全部 remove；剩余 4 个是他窗的，未动）
```

- 本窗新建 worktree：无遗留。
- 本窗未跑 `prune`（**没有属于本窗的 worktree 可收**；他窗的他窗自己收）。

## 10. 接手者须知（3 条）

1. 门在**干净检出**上才有意义（本地脏树会因他窗 WIP 判红）⇒ 本地验门请用
   `git worktree add --detach <tmp> HEAD` 起干净树。
2. 棘轮清单**要跟着清理进度收缩** ⇒ 每次 `--clean --apply` 后跑一次 `--update-baseline`。
3. 想自己加符号？先读 `RUST-STANDARDS.md §17.12` 的**两条边界**（字符串字面量 / 同行语义 emoji），
   否则会重犯本窗自审抓到的那两个缺陷。

## 11. 本窗的下一步进化路线（2026-10-21 自陈）

> 判据：每一步都带**可机证的完成定义**，不写成「加强规范」这类无判据的话。

### 阶段 0（已完成）：装饰符号机械化
本窗交付。规则 R-DECOR-1 + 门 + 6 个面 + 786 文件清理 + 4 笔提交。

### 阶段 1（已登记 `verify-isolated-clean-tree`）：隔离验证器
**为什么是它**：本窗**实测踩中 3 次**「脏树结论不可信」——
① 变异探针被脏树的编译错误伪装成「断言没转红」；② 门的红绿分不清责任；
③ 手工搭了 3 次干净树。⇒ 本仓对「主工作树不是可信地面真相」只有**约定**，
**无机制**；三次实测证明约定会被脏树击穿 ⇒ 缺的是**机制**不是纪律。
**形态**：`nt_verify_isolated.py --paths <我的> --gates <列表>` ⇒ 干净树里只放我的路径
⇒ 逐门跑 ⇒ 出**机器可读**裁决（JSON）⇒ 直接贴交接件。
**完成定义**：复跑本窗 6 道门结论与手工干净树**一致**；被至少一个他窗引用过。

### 阶段 2（已登记 `commit-attribution-gate`）：提交归属门
**为什么是它**：`--only` 夹带**实测复发**（活样本：他窗 `776d8d496` 把本窗
`TODO.yml` 改动卷进它自己的 commit）。仓内已有 `check-commit-deletions.sh`
（删除意图声明）⇒ **同类机制已存在**，缺的只是「路径归属」这一维 ⇒ 增量小。
**完成定义**：对活样本判红并指名 `TODO.yml`；本窗 4 笔纯本窗提交全绿（不误伤）。

### 阶段 3（候选，未登记）：把「门能判红」做成通用体检
**动机**：本窗已两次遇到「报 PASS 却结构上不可能失败」（旧 star 门在 CI 恒绿；
T0-1/T0-2 曾经恒真）。而 `judge-*` 4 条是**逐条**修的 ⇒ 修 4 条，漏 40 条。
**形态**：一道路门，回答「本仓有多少道门在**干净树上**能判红」
（注入式，逐门给死/活两态）⇒ 出一份**可排序的欠账清单**。
**为什么暂不登记**：它需要先有一份「门清单 + 每门可注入点」的登记（`gate-registry.tsv`
已有部分，但覆盖不全）⇒ 范围大，且**可能**与阶段 1/2 重复 ⇒ 先看阶段 1/2 落地后的形状。

### 一条元纪律（本窗的教训）
**任何「结论」都先问「我是在哪个环境里验证的」**——答「我的工作树」就等于还没有证据。
本窗至少 4 次差点把「脏树里的观察」写成结论（探针伪装、门的红绿、路径归一化 bug、
「906 个文件都干净」的误判）。⇒ 这条纪律**已被机械化**（阶段 1），但它同时是
**每次动手前要问的**那一问。

## 12. T0-3 裁决落地（2026-10-21，用户选 (c)）

**(c) = 保留字段 + 改事实陈述 + 补 UI 作新功能另立条目。**

### 改了什么（4 处，全部只改文档，没动逻辑）

| 位置 | 原来（问题） | 现在 |
|---|---|---|
| `nt_store/nt_store_changes.rs` 段头 | 「超限则…置 `content_omitted`，**UI 据此说**「内容过大，请打开文件对比」」⇒ **假承诺**（无任何 UI 消费） | 删掉那句；改为「只被写入与传递，全仓无消费方 ⇒ **预留待 UI 接入**」+ 保留「不截断存半份」的理由 |
| `nt_store/mod.rs` 的 `FileChange.content_omitted` 字段文档 | 「**已接线**（2026-10-12 复核撤标）」⇒ 把 `i64::from(...)` 这个**写入**与 trace 的**传递**当成了「接线」 | 改为「**只写不读**」+ 点名 R-P79「导出 ≠ 接入」+ 说明**为什么保留**（不存内容时必须知道「没存」，否则界面渲染空 diff 假装没变化） |
| `nt_run_trace.rs` 的同名字段 | **完全没有文档** | 补「只传递不被消费 ⇒ 预留待 UI 接入」 |
| `nt_changes.rs` 段头 | 「比明说「内容过大，去打开文件对比」危险得多」⇒ 读起来像「界面会这么说」 | 补一句「该位正是给那句『明说』用的**预留信号**」以消歧 |

### 为什么保留字段而不是删（(b) 不选的理由）
该位承载的是**正确的信息**：不存内容时，读方必须能区分「新建」与「**没存**」——
`FileChangeView.before` 的 `None` 两种情况都指它。删了它，界面就会把
「没存」渲染成空 diff = **假装没变化** ⇒ 那才是真正的说谎。

### 验证
- `cargo check -p neotrix-neobot --lib` ⇒ rc=0
- `cargo test -p neotrix-neobot --lib` ⇒ **1262 passed / 0 failed** / 1 ignored
- `nt_lock_audit.py`（改 `.rs` 后必跑）⇒ 可疑 **0** 处
- `rg 'UI 据此说'` ⇒ **0** 命中（假承诺已清）

### 落账
- `TODO.yml`：`judge-content-omitted-zero-consumer` **退场**（(c) 已落地）·
  新增 `neobot-changes-panel-ui`（**新功能**，5 条完成定义，含「省略态必须显示提示、
  不得渲染空 diff」的变异探针要求）· 46 条，`nt_molt.py --check` rc=0

## 13. 并行开工：T0-4 层词汇融合 ＋ T0-3「本轮文件」页（2026-10-21）

用户指令「直接并行开工」⇒ 两条线在**两个隔离 worktree**里并行做
（`/tmp/nt_wt_t04` = T0-4，`/tmp/nt_wt_t03` = T0-3），
验证通过后合入主工作树。**同文件两窗并行改**这条纪律靠隔离树守住。

### T0-4 层词汇融合（用户裁决：融合为一套）

**关键发现（代码面复核）**：三套词表里**只有两个是活的，而且正交** ——
A 代码层轴（`l0_substrate`…`l6_meta`）＝目录名＋依赖 DAG；
Z 抽象层轴（`NodeLayer` 12 变体）＝能力抽象程度/升迁链；
C legacy **已死**（无目录匹配）。
实证：能力树**完全不记录**代码层，且**已有三轴模型**（Domain=X / Constellation=Y
成熟度 / NodeLayer=Z）⇒ 「`L4Cognition` 与 `l4_emotion` 撞车」是**跨轴同名**，
不是语义冲突 ⇒ **不能拍平成一张表**（12×7 空格 + 伪等价永久化）。
正解 ＝ **一套命名规范 + 显式轴分离 + 一道机械门**。

落地：
1. 抽象层轴**去 `L<N>` 前缀**；**层号不丢** ⇒ 从名字前缀**升格为显式字段**
   `level()`（0..8）＋ `tier()`；枚举声明序仍是升迁链次序。
   **旧值仍可读**（每变体 `serde(rename=新, alias=旧)`）⇒ 数据可分批迁移。
2. 数据迁移 3 个 checked-in 源（registry 326 节点 / overrides / roadmap_modules）：
   只改 `layer` 字段；`consciousness_layer`（**代码层轴**）一字未动。
3. 两处解析器同时接受新旧写法；裸 `lN` 保留解析（**歧义**：`l2` 既是
   Orchestrator 也是 World 那一档）但按历史口径落到第一个变体。
4. **新门 `nt_layer_vocab.py`**（本次的「一道机械门」）：判据 A「抽象层旧写法只能
   出现在映射表定义点/测试兼容夹具/注释」；判据 B「**引号里**的层名 ≥2 个 ＝
   自建层名清单」⇒ 拦「第三份清单」这个真风险，**不是**「提到层名就红」
   （散文提及合法）。已知待迁移清单记在门内（棘轮式收缩）。

### T0-3「本轮文件」页（(c) 的后半段）

`content_omitted` 此前**只写不读**（R-P79）且 doc 声称「UI 据此说…」而无 UI
消费 ⇒ 假承诺。本窗给它接上**第一个真实读点**：
- 后端 `changes_recent`（列表行**带** `content_omitted` 位）+ `change_detail`
  （**渲染 diff 的唯一入口**；内容被略去时 before/after 皆 None）。
- 前端右栏新增「本轮文件」pmode；**省略态分支**显示「内容已略去…请打开文件对比」
  ⇒ **绝不**渲染空 diff（那会假装「没变化」＝说谎）。⛔ 不编造「打开文件」动作
  （当前壳无文件读口）。
- **新门 `nt_changes_ui_gate.py`**：守 ① 读口在（定义＋已注册）② 前端在用
  （parts 与产物一致）③ **省略态诚实**。

### 自审抓到的真缺陷（本轮）

| 缺陷 | 根因 | 修法 |
|---|---|---|
| serde 去掉 `rename_all="lowercase"` ⇒ 变体名成了序列化值（`Primitive`） | 忘了逐变体给 `rename` | 每变体 `rename` + `alias` |
| `nt_layer_vocab` 判据把**散文提及**误判成自建清单 | 「出现层名即红」太宽 | 收紧为「**引号里**的层名」 |
| 同一门**把未入库残留**也扫进来 ⇒ 假红且无法通过提交修复 | `os.walk` 不区分仓库内容 | 只扫「入库 ∪ 未忽略」 |
| 注释判定用字符串状态机 ⇒ 太脆，连续误判 | 状态机复杂度 | 简化为「位置之前有没有 `//`」 |
| selftest 假绿/假红 | 合成夹具的**文件发现层**没成（git add 失败）⇒ 「什么都没扫到」也算绿 | 抽出 `scan_text` 直接测**判定层** |
| 脚本里残留 3 个重复 `def selftest` | 多次编辑未清理 | Python 取最后一个 ⇒ 跑的是旧版 ⇒ 清理 |

⇒ 共同点：**每次都是「先跑出来、再发现」**，不是读代码看出来的。

### 验证

- `cargo check -p nt_core_capability_tree --lib` rc=0；`cargo test` ⇒ **220 passed / 0 failed**
- `cargo test --manifest-path desktop-ui/Cargo.toml changes_read_surface` ⇒ 2 passed
- `node --check`（拼装产物 JS）通过
- 三个新门 `--selftest` 全绿；全仓扫描全 PASS
- ⚠️ 合并期 `nt_synth` 3 个测试红，但在**我的隔离 worktree**（无他窗 WIP）**全绿**
  ⇒ 失败源为他窗在途的 synth 特性 + 未入库 manifest，**非本窗引入**。

### 合并期的共享工作树处置

4 个文件与他窗 WIP 重叠（`node.rs` / `evolution.rs` / 两个 JSON）⇒ 本窗**把语义改动
拼在他窗版本上**（他窗 WIP 保留），未整文件覆盖。`--only` 提交时带入了这两个
`.rs` 的他窗在途内容 ⇒ 按 AGENTS「要么移出工作树要么说明」取**说明**之。

## 14. T0-4 第三份层名清单的迁移（2026-10-21，用户指令「改」）

### 14.1 改了什么

`nt_layer_vocab.py` 门原本登记了 **3 处「已知待迁移的第三份层名清单」**（棘轮清单）。
本轮把 3 处**全部迁完**，清单现为空：

| 原第三份清单 | 位置 | 迁移后 |
|---|---|---|
| 层序号表（只列 L1–L5） | `neotrix-core/src/l5_cognition/nt_core_arch_fitness.rs` | `layer_dirs_scannable()` ⇒ 读 L0 真源 |
| 层序号表（L1–L6） | `neotrix-core/src/l6_meta/nt_meta/auto_inspector/mod.rs` | `layer_map` ⇒ 由 L0 真源派生（按层号升序） |
| 展示名表（目录名＋展示名成对） | `neotrix-core/src/entry/wiki.rs` | 目录名取自 L0 真源；展示名**机械派生**（`layer_label`） |

### 14.2 关键裁决：真源必须住在 **L0 基座**

层目录名原先住在 **L6**（`l6_meta/nt_core_self_review/nt_review_types.rs` 的
`ArchLayer::REAL_DIRS`）。但 **`nt_core_arch_fitness.rs` 在 L5** ⇒ 跨层依赖门
**禁止低层引高层** ⇒ L5 的代码**引用不到**那份表 ⇒ 「同一份层名表被迫写三遍」
不是疏忽，是**结构性的诱因**。

⇒ 把 `ArchLayer`（枚举＋`REAL_DIRS`＋`from_path`/`from_dir_name`/`layer_index`）
整体搬到 **L0**（新文件 `neotrix-core/src/l0_substrate/nt_core_layer.rs`）：
L1–L6 全都能依赖 L0（L0 不依赖任何人）⇒ **一份定义，所有层共用**；
L6 侧保留 `pub use crate::l0_substrate::nt_core_layer::ArchLayer;` 转发
⇒ 既有调用点（`ArchLayer::REAL_DIRS` / `from_path`）**零改动**。

⚠️ 这也解释了「注入点必须放在能力自己所在的层」这条老教训在**层依赖**语境下的
新形态：不是「放在消费方那一层」，而是「放在**人人可依赖**的那一层」。

### 14.3 自审抓到的真缺陷（全部**跑出来**的，不是读出来的）

| 缺陷 | 现象 | 根因 |
|---|---|---|
| `ArchLayer` 搬家后残留 `#[derive(...)]` | E0774 derive 不能用在 `pub use` 上 | 抽取代码块时向前回溯只吃 `///` 文档行，漏掉紧邻的属性行 |
| L0 模块缺 `use std::path::Path;` / `use serde::{…};` | E0425 / 找不到 derive 宏 | 原文件顶部 import 随「代码块」没一起搬 |
| `layer_index() as u8` 强转 | `Outside` 是 -1 ⇒ 强转成 255 | 手写强转绕过负值；改 `filter_map` 显式判 `< 0` |
| `wiki.rs` 的 `layer_label` **插在 `truncate_chars` 的 doc 注释与函数之间** | `truncate_chars` 的文档被抢走 | 插入点选在「第一个 `fn ` 之前」而非「文档块之前」 |
| **门的 `KNOWN_THIRD_TABLES` 未定义**（committed 版本） | 潜伏 `NameError`；门只因 `and` 短路而「看着是绿的」 | 多次编辑后定义被删、使用点还在 ⇒ **报 PASS 却结构上不可能失败**（L8 纪律的又一实例） |
| 门里残留重复 `def scan` / `def scan_text` | Python 取最后一个 ⇒ 跑的是旧版 | 重复编辑未清理 |

⇒ 再次印证：**每一次都是「先跑出来、再发现」**；且**「门是绿的」本身要当作待证命题**。

### 14.4 门的判据收紧

判据 B（自建层名清单）原先会把 `nt_core_arch_fitness.rs` 判红 —— 因为它的
**测试断言**合法地引用了层名（`assert_eq!(layer_rank("l0_substrate"), 0)`）。
⇒ 判据 B 补上与判据 A 相同的 **`#[cfg(test)]` 区域排除**（测试断言是正当用法）。
散文式提及仍是合法（判据只认**引号里**的层名）。

### 14.5 验证

- `cargo check -p neotrix --lib`（隔离树 `/private/tmp/nt_v`，HEAD ＋ 本窗 7 个文件）⇒ **rc=0**
- `cargo test -p neotrix --lib -- arch_fitness layer_depth self_review arch_rules` ⇒ **59 passed / 0 failed**（rc=0）
- `nt_layer_vocab.py --selftest` ⇒ 绿；全仓扫描 ⇒ **PASS**
- `nt-no-star-noise.sh` ⇒ PASS
- `rustfmt --check`（本窗 5 个 `.rs`）⇒ **0 处漂移**（我的 +1 行模块注册也 0）

⚠️ **环境说明（非本窗缺陷）**：主工作树的 lib-test 构建在 **HEAD 上就已红**
（`nt_trade_product_client::ProductApi` 缺 `Debug`；他窗 WIP 已修），
lib 构建另受他窗在途的 `nt_recall.rs`（`fts_max_rowid`/`meta_max_rowid` 尚未落地）影响
⇒ 本窗**在隔离树**验证（并借入他窗那两个已修文件**仅供验证**，未提交）。
另：本机多窗并行构建时 rustc 会被 **SIGKILL（OOM）** ⇒ 验证须 `-j 1` ＋ 独立
`CARGO_TARGET_DIR`；本次复跑曾被 SIGKILL（rc=101，`signal: 9`，**无 `error[E…]` 诊断**），
非编译错误。

### 14.6 共享工作树：本次**没用 `--only`**

`l0_substrate/mod.rs` 与 `auto_inspector/mod.rs` 上有他窗的 `cargo fmt` 噪声
（模块重排 + rustfmt 重排）。AGENTS 记载：`--only` 取的是这些路径的**工作树**内容
⇒ 会把同文件里他人的 WIP 一并带入。⇒ 本次改用
**「在隔离树里生成只含本窗改动的补丁 → `git apply --cached` 入 index → 提交 index」**，
提交后他窗的 fmt 噪声仍留在工作树（未提交）⇒ 两边都不被污染。
提交后用 `git show --stat` 自查归属。

### 14.7 自查时发现：**本窗自己违反了自己立的 R-DECOR-1**

跑 `nt-no-star-noise.sh` 时，门把**本窗自己写的文件**列进了失败清单：
`nt_core_layer.rs` / `entry/wiki.rs` / `auto_inspector/mod.rs` / `nt_layer_vocab.py` /
`nt_changes_ui_gate.py` / `capability-tree/src/roadmap.rs` / `desktop-ui/src/main.rs`
⇒ 本窗在 T0-3/T0-4 的新代码里**又写回了 ⭐ ⛔ ⚠️**（正是本会话早先立门要禁的东西）。

⇒ 已逐处删除（**只删行首装饰符号**，正文语义一字未改；`wiki.rs` 里
`"🔍 意图识别: ..."` 是**字符串字面量**（运行时输出）⇒ 保留不动）。
其余失败项（`nt_crystal_core/*` / `neobot` / `nt_douyin_*` / `nt_basis_audit` 等）
属**他窗在途 WIP**，本窗不代劳。

⇒ 元教训：**立门 ≠ 守门**。门只判「当前工作树」，而**作者本人**是最高频的违规源
⇒ 新写代码后应当**自己先跑一遍门**，而不是等 CI。

⚠️ 门的**棘轮基线**（`plugins/scripts/decor-noise-baseline.txt`）不覆盖
「基线建好之后新出现的文件」⇒ 那部分一律判红（本窗的新文件即属此类）
⇒ 故门在本轮仍为红，但**红因已全部归属他窗**。

## 15. 门自身的两个洞（2026-10-21，用户指令「先修复核心建议」）

§14.7 说「红因归属他窗」，但**门本身**还有两个洞 —— 本轮把它们修掉了。
**两者都属于「报 PASS 却结构上不可能失败」族**：门绿着，但绿得没有意义。

### 15.1 洞 1：`--update-baseline` 能把**新欠账洗白**（最严重）

旧口径是「**全量重建**」⇒ 跑一次 `--update-baseline` 就把当前所有带符号的文件
**登记成已登记存量** ⇒ 门当场转绿 ⇒ **新写的装饰符号可以被一次命令合法化**。

⇒ 与该函数自己的 docstring 直接矛盾（原文写「清单单调收缩，不会变成永久豁免」）。
**说谎的注释比没有注释更危险** —— 读注释的人会以为门有保护，实际没有。

**改法**：改成**只收缩、不新增**
- 只更新**已登记**文件的剩余处数（登记 = 实际 ⇒ **不留空头额度**）
- **不新增**任何路径 ⇒ 新出现的带符号文件仍判红
- 已登记但已清零的文件从清单消失 ⇒ 清单单调收缩

### 15.2 洞 2：陈旧条目留下 **1733 处空头额度**（可无声塞回符号）

实测（旧基线 vs 实际残留）：

| 口径 | 值 |
|---|---|
| 旧基线登记 | **104 个文件 / 1741 处** |
| 实际残留 | **21 个文件 / 69 处** |
| 已清空但仍占额度 | **98 个文件** |
| **可被无声塞回的空头额度** | **1733 处** |

例：`neobot-ui-smoke.mjs` 登记 277 处、实际 0 处 ⇒ 往该文件塞 277 个装饰符号，
门**一声不响**。⇒ 基线成了它自己声称不是的「永久遮蔽罩」。

**改法**：① `--update-baseline` 收缩后额度归零（本轮已收缩：**104/1741 → 6/9**）；
② 门新增**漂移告警**：登记 > 现存 ⇒ 打印 WARN 并列出可收缩的文件与处数
（**只报不写**：门是只读扫描器，不在门里做写操作）。

### 15.3 洞 3：判定逻辑**零测试覆盖**

原 18 条夹具**只覆盖「怎么剥」**（清洗/扫描原语），
而「门判过还是判不过」的那段（基线棘轮）**一条都没有** ⇒ 上面两个洞没人发现。

⇒ 补 **7 条夹具**（⑲–㉕）：未登记判红 / 登记数内不判红 / 登记数不足判红（棘轮）/
update 不新增 / update 收缩到实际值 / 清零即消失 / 漂移可见。

### 15.4 判据 C：层名清单**被拆到多个文件**也要判红

`nt_layer_vocab` 的判据 B 只在**单文件**内计数（≥2 个引号层名）⇒
一份清单拆成「每文件 1 个层名」即漏网。
⇒ 补判据 C：**键位**（`=>` match 分支 / `:` 字典键）上的层名即判红。

⛔ **覆盖面故意窄**：只认键位，**不认 `,`** —— 因为路径片段
（`os.path.join(..., "l1_action", ...)`）与真清单**长得一模一样**
（实测现网 2 处纯路径引用；用「任意引号位并集」的变体会误报 3 个文件）⇒
**宁可漏，不可假红**。「每文件只放 1 个层名」的拆法因此**仍漏**（已在门注释里写明）。

### 15.5 变异探针（证明新夹具真的会红）

按「新门必须先证明自己会失败」：改坏实现 ⇒ 夹具必须判红 ⇒ 还原必须转绿。

| 探针 | 变异内容 | 结果 |
|---|---|---|
| M1 | `update_baseline` 改回「全量重建」 | 红（`update 不新增未登记文件`） |
| M2 | 删掉漂移告警块 | 红（`漂移可见：WARN 出现`） |
| M3 | 关掉判据 C | 红（`键位判红`） |
| M4 | 键位判据放宽到认 `,` | 红（`路径片段不判红`） |

四处探针**全部按预期变红**，还原后全绿；探针**未在工作树停留**（脚本内 `finally` 还原 + 删备份）。

### 15.6 验证

- `nt_decor_noise.py --selftest` ⇒ 绿（25 条）
- `nt_layer_vocab.py --selftest` ⇒ 绿（22 条）；全仓扫描 ⇒ **PASS**（判据 C 零假报）
- `nt-no-star-noise.sh` ⇒ 仍红，但红因**全是他窗在途文件**（15 个未登记文件）
  ⇒ 门现在**只报未登记的新欠账**，不再被陈旧基线掩盖
- 变异探针 M1–M4 ⇒ 全合格

⚠️ 仍未做：**他窗那 15 个文件的装饰符号**本窗不代劳（那是他们的 WIP），
⇒ 门会一直红到他们各自清理为止 —— 这是**正确**的红，不是本窗的红。

## 16. 剩余未做项并行落地（2026-10-21，用户指令「按推荐执行剩余未做并行」）

两条线并行：**T0-3 轨迹门分级失灵**（Stream A）与**域轴去重 + 立门**（Stream B）。

### 16.1 Stream A：轨迹门**分级**（门绿着，但抓不到完成定义 ③ 点名的变异）

TODO 条目 `neobot-changes-panel-ui` 的完成定义 ③ 要求：
「**变异探针**：把该分支改成渲染空 diff ⇒ 轨迹门变红」。
⇒ 本轮照做，**探针失败了**：把 `desktop-ui/parts/08-script-loaders.html` 的
`if (d.content_omitted)` 改成 `if (false)`（提示文案**仍留在文件里**），
`nt_changes_ui_gate.py` **照样报 PASS**。

根因：③ 判据是**文件级字符串查找**（「文件里有没有 `content_omitted`」
＋「文件里有没有提示文案」）⇒ 分支条件被改掉，字符串还在 ⇒ 绿。
⇒ **报 PASS 却结构上不可能失败**的又一实例（本会话第三次遇到这族）。

**改法**：③ 改成**分支级**判定 ——
`if (...content_omitted...) {` 之后**按花括号配平**取整块，
块内必须同时满足：① 有提示文案 ② 不渲染 before/after。
⇒ 「条件 / 文案 / 不渲染 diff」被绑成**一个单元**，任何一处坏掉都判红。

**同一变异重跑**：**门转红**（rc=1，报「前端没有按 content_omitted 分支」），还原后转绿。
⇒ 完成定义 **③⑤ 达成**、**④ 达成**（`content_omitted` 有真实读点：
`desktop-ui/parts/08-script-loaders.html` 的 `renderChangeDetail` 分支）；
**①② 仍缺「真机/探针实测」** ⇒ 该 TODO 条目**保持 pending**，不早退。

⚠️ 另订正：完成定义 ① 原写「**侧边栏**」—— 本 app **没有独立侧边栏数据页**
（左栏是会话列表，右边主面板才是数据展示面）。原文把「Tauri 侧问用户面板
（`PanelKind`）与「HTML 侧主面板」混为一谈 ⇒ 已订正为「主面板的『本轮文件』页」。

### 16.2 Stream B：域轴去重（「同名 ≠ 同一符号」）

**实测**：本仓曾有 **8 个** `pub enum Domain`（不是先前以为的 5 个），取值集各不相同：

| 位置 | 变体数 | 实际是什么 | 本轮处置 |
|---|---|---|---|
| `crates/nt-core-capability-tree/src/node.rs` | 12 | **域轴正典**（含 `Neobot`） | 保留（正典之一） |
| `neotrix-core/src/l0_substrate/nt_core_capability_types.rs` | 11 | **域轴正典**（`Nt` 前缀，含 `Trade`） | 保留（正典之二） |
| `nt_file_ability/capability.rs` | 10 | 域轴近重复（**同文件另一处已在用 L0 正典**） | **删除** ⇒ 改用 L0 正典 |
| `experience_tree/mod.rs` | 11 | 域轴近重复 | 改名 `ExperienceDomain` |
| `nt_core_grounded_gate.rs` | 7 | 域轴的**子集**（门禁局部） | 改名 `GroundDomain` |
| `generation_classifier.rs` | 6 | **不是域轴**（生成类别） | 改名 `GenerationClass` |
| `nt_world_model_types.rs` | 6 | **不是域轴**（技术栈） | 改名 `TechStack` |
| `slang_norm.rs` | 6 | **不是域轴**（安全俚语类） | 改名 `SlangClass` |

⇒ 现在只剩 **2 个** `pub enum Domain`，且都是真域轴。

**连带修了 4 处 re-export 断链**（`nt_io_provider/mod.rs` / `nt_world_model.rs` /
`nt_core/capability/mod.rs` / `nt_mind/nt_mind/mod.rs`）——
「导出 ≠ 调用」的老坑：**类型改名后，re-export 处先断**，编译期才暴露。

**立门** `plugins/scripts/ops/nt_domain_vocab.py`：
- 判据 A（精确）：`pub enum Domain` 出现在**正典之外** ⇒ 判红（同名不能复活）
- 判据 B（只许收缩）：`Layer`（5 处）/ `CapabilityMeta`（2 处）同名族，
  已知处不再新增 ⇒ 新增即红
- ⛔ **刻意不做**「引号里出现域名」的字符串匹配：**域名是普通英文词**
  （`Core`/`Mind`/`Memory`/`World`/`Act`/`Io`/`Shield`）⇒ 实测现网 **18 个文件**命中，
  逐个核实**全是** i18n key / 搜索关键词 / 领域分类词等无关用法
  ⇒ 判据宁窄勿宽：**只判「同名定义」，不判「同名出现」**（该理由已写进门注释，
  免得下一个人把它加回来）。

### 16.3 仍开的部分（**产品决策**，不擅自定）

两份正典的**取值集不一致**（12 变体裸名 vs 11 变体 `Nt` 前缀；`Neobot` / `Trade` /
`NtPhysical` / `NtFeel` 各归各的）⇒ 「哪些域存在」「裸名还是 Nt 前缀」是产品/命名决策，
合并会改数据文件里的取值 ⇒ **记 TODO 不擅自合并**：
新条目 `domain-axis-vocab-fusion`（含 5 条完成定义与完整取值集对照）。

### 16.4 验证

- `cargo check -p neotrix --lib`（隔离树 HEAD + 本窗 10 个文件）⇒ **rc=0**
  （主工作树的构建被他窗在途的 `nt-jailbreak-detect/src/lib.rs` 打断 ⇒ 与本窗无关）
- `nt_changes_ui_gate.py --selftest` ⇒ 绿（新增 2 条分支级夹具）
- `nt_domain_vocab.py --selftest` ⇒ 绿；全仓扫描 ⇒ **PASS**
- `nt_molt.py --check` ⇒ **OK（81 条在账，无违规）**
  ⚠️ 顺带修了他窗遗留的 `meta.total_items` 与实数不符（头数字撒谎 ⇒ 下一个 agent 读到错总量）

### 16.5 共享工作树：又一次用 index 补丁

本轮 10 个 Rust 文件里有 **5 个**带他窗在途 WIP（`experience_tree/mod.rs`
工作树版 198/123 行 diff，而本窗的改动只有 29/29；`nt_mind/nt_mind/mod.rs`
147/142 vs 1/1）⇒ 再次走「**从 HEAD 出发只施加本窗变换 → 生成补丁 → `git apply --cached`**」
⇒ 他窗 WIP 留在工作树未提交，本窗提交只含自己的改动。

⚠️ 新踩的坑：生成补丁时按**整行精确匹配**定位锚点会失效 ——
他窗把 `nt_io_provider/mod.rs` 整行 use 清单重写了 ⇒ 锚点文本已变
⇒ 改成「**按行定位（同行含兄弟标识符）+ 行内替换独立词**」才稳。

## 17. 域轴/层轴**产品裁决**（2026-10-21，用户指令「技术产品裁决按设定给出核心建议」）

§16.3 说「两份正典取值集不一致 ⇒ 需产品裁决」⇒ 本节是**裁决本身**。
裁决原文落进既定格式：`docs/architecture/misc/roadmap/ROADMAP-REDUNDANCY-FLAT-MISALIGN-2026-10-07.md`
§2 的「⚖️ 2026-10-21 裁决」块（与 2026-10-20 那块同表同列）。

### 17.1 裁决（全部有实测依据）

| 事项 | 裁决 | 依据（实测） |
|---|---|---|
| X 轴（域）正典**定义处** | `crates/nt-core-capability-tree/src/node.rs` 的 `Domain` | 依赖方向 `neotrix-core → capability-tree`（`neotrix-core/Cargo.toml:121`），而 capability-tree 的依赖表**无** neotrix-core ⇒ 正典放 L0 则能力树**引用不到**；且能力树拥有真实数据（registry 326 节点）⇒ **数据主人即正典主人**；L0 侧改 `pub use` 转发 |
| X 轴**取值集** | **并集 16**，去 `Nt` 前缀 | 7 对 1:1 重合 + 能力树独有 5（Meta/Nexus/Governance/Repair/Neobot）+ L0 独有 4（Physical/Feel/FileAbility/Trade，实测仍在用 8 处）⇒ 并集 16；命名与同批 `NodeLayer` 去前缀、与层轴 `l0_substrate` 风格一致 |
| X 轴旧值兼容 | `serde(rename=新, alias=旧)` | canonical 侧已是 `rename_all = "snake_case"` ⇒ 线格式 `core`/`mind`/… ⇒ 存量数据**已经是**新拼写；L0 那份**无 serde 派生** ⇒ 只在代码里用（41 处）⇒ **零数据风险** |
| Y 轴（层）正典 | 复用本会话已落地的 `ArchLayer`，但**能力层轴 = L1–L6 子集视图** | 3 个 `Layer` 定义：两份 6 变体（**缺 `L0Substrate`**）、一份末位叫 **`L6MetaCognition`**（L6 的**第三种拼写**）⇒ `ArchLayer` 是**目录轴**（L0–L6 + `Outside`），能力层轴语义**更窄** ⇒ 不直接用 `ArchLayer`，而是把 L1–L6 定义收到 L0 一处、另两处转发 |
| `nt_rules.rs::Layer` | 改名 `RuleScope` | 变体 `Custom/Project/Global/System` = 规则作用域，与层轴无关 |
| `CapabilityMeta`（2 处） | L0 为准，删 file_ability 那份 | 字段逐字相同 ⇒ 纯重复 |

### 17.2 核心建议（执行序**不可颠倒**）

1. **先补兼容再改定义**：canonical 加 `serde(alias=旧值)` + 双写法解析器
   （照 `NodeLayer::parse_layer` 先例）⇒ 再动定义 ⇒ 最后迁数据。
   **反序 ⇒ 存量数据一读就炸**。
2. **分两批**：批一 = 纯改名/转发（不扩取值集）⇒ 批二 = 扩到 16 变体。
   每批都能编译 + 过测 ⇒ 避免一次性大爆炸。
3. **变体扩到 16 的额外收益**：所有 `match` 的穷尽性检查会**编译失败**
   ⇒ 编译器替我们列出所有 match 点（这是「先扩集再改名」比「只改名」更暴露真相的地方）。
4. **层轴注意语义差**：`ArchLayer::layer_index()` 是 **0-based 且含 `Outside`(-1)**，
   旧 `Layer` 枚举无方法 ⇒ 转发时必须核对编号语义，别把 1-based 当 0-based 用。
5. **门随合并收缩**：`nt_domain_vocab.py` 的基线每清一处收一行
   ⇒ 门永远绿着，且绿得**有依据**（剩余项都在册）。

### 17.3 落账

- 裁决原文：roadmap §2「⚖️ 2026-10-21 裁决」块（21 行）
- `TODO.yml` 条目 `domain-axis-vocab-fusion` 的 evidence 已写入**裁决**（不再只是「待裁决」），
  完成定义细化到 7 条 ⇒ 下一位接手者拿到的是**决策 + 执行序**，不是开放问题
- 提交态自洽性已校验（`total_items` 88 = 实数 88）

## 18. 域轴/层轴裁决的**实施**（2026-10-21，用户指令「肯定要做，按核心建议执行最优解实施方案」）

按 §17 的核心建议**分两批**执行（先补兼容 → 再改定义 → 迁数据；反序则存量数据一读就炸）。

### 18.1 Batch 1：兼容 + 扩集

- canonical `Domain`（`crates/nt-core-capability-tree/src/node.rs`）12 → **16** 变体
  （补 `Physical`/`Feel`/`FileAbility`/`Trade`），各带 `serde(alias="nt_*")`。
- **兼容面统一**（原先 `parse` 接受裸名＋`NT-*`，而 serde 只接受 snake_case ⇒ **两个兼容面**）：
  给 16 个变体各补 serde alias（**34 个**）⇒ 两面对齐。
- 扩集让编译器点名**穷尽性缺口**：全仓**只 1 处**（`fusion.rs::domain_slug`），
  且那处本就是**第三份**「域 → 名字」映射 ⇒ 顺势改为复用 `Domain::as_str()`。
  ⇒ 「先扩集再改名」确实比「只改名」更暴露真相（§17.2 第 3 条成立）。

### 18.2 Batch 2：转发 + 改名 + 消歧

- L0 `nt_core_layer.rs` 新增**能力层轴 canonical** `Layer`（L1–L6）：
  带 `number`/`name`/`name_cn`/`all`/`Display`、旧 `L1`..`L6` 简写别名、
  `serde(alias="L6MetaCognition")` ⇒ 旧拼写仍可解析。
- L0 `nt_core_capability_types.rs`：`Domain` 与 `Layer` 改 `pub use` 转发。
- `nt_file_ability/capability.rs`：本地 `Layer`/`CapabilityMeta`/`CapabilityStatus`/
  `CapabilityMetrics`/`CapabilityState` 全部改转发（实测与 L0 那份**逐项相同** ⇒ 纯重复）。
- `nt_core/capability/types.rs`：本地 `Layer`＋其 impl＋Display 改转发；`L6MetaCognition` → `L6Meta`。
- `nt_rules.rs::Layer` → `RuleScope`；`unified_consciousness.rs::Layer` → `LayerDescriptor`
  （两者都**不是**层轴 ⇒ 同名不同义）。
- 全仓 `Domain::Nt*` → `Domain::*`（13 个文件）。

### 18.3 过程中撞到的真缺陷（都是**跑出来**的）

| 缺陷 | 根因 |
|---|---|
| `derive` 不能用在 `pub use` 上（E0774） | 抽取代码块时把紧邻的属性留下了（**与上一批同款**，第二次犯） |
| `CapabilityStatus` 类型不匹配 | 转发 `CapabilityMeta` 后，它的 `status`/`metrics` 字段类型必须与 canonical 一致 ⇒ 那一族也得一起转发 |
| `impl Default for CapabilityMetrics` 冲突（E0119） | 转发类型后，**它的 impl 也必须跟着走** |
| `neotrix-audit` 的 `Layer` import 断链 | 改名 `RuleScope` 后，crate 的 re-export 与 bin 两处都要改 |
| 门发现第 4 处同名 `Layer` | `unified_consciousness.rs` 的 `Layer` 是**运行时层描述符**（`id`+`name`）⇒ 改名 `LayerDescriptor` |

⇒ ⇒ **「同名 ≠ 同一符号」实测是 8 处 `Domain` + 5 处 `Layer` + 2 处 `CapabilityMeta` + …**
⇒ 不是命名洁癖，是**读代码的人根本不知道 `Domain::World` 是哪条轴**。

### 18.4 顺手查出的**既有**红测（与本轮无关）

`market::two_manifest_tests::json清单是编译期清单的超集` 红：
`NT-MEMORY::trade::trade_product_spec` 的 `executability` 两边不一致 ——
`config/market-manifest.json`（已提交、干净）说 `executable`，编译期 `TRADE_MANIFEST` 说
`DeclaredOnly`。⇒ 已立 `market-manifest-executability-drift` 条目（**不擅自改任一边**：
改任一边都能让测试绿，但那是**掩盖**漂移而不是修漂移）。

**归属取证改用文件史（比跑测试硬，且不受机器负载影响）**：
- `git log -1 -- crates/nt-core-capability-tree/src/market.rs` ⇒ `ffe451e42`（2026-10-20）
- `git log -1 -- config/market-manifest.json` ⇒ `62c518e2b`（2026-10-21）
- 两者**都早于**域轴提交 `b825ecac4`，且该提交**未触碰任一文件** ⇒ 漂移先于本窗存在。
- `62c518e2b`（「生产物流能力真的能跑」）只改 JSON 与 code，**未同步** `market.rs` 的
  编译期清单 ⇒ 单边改动是漂移方向的线索之一。
⛔ **本窗未修**：`market.rs` 有他窗在途改动（实测近 30 分钟内有 mtime 变更）⇒
按项目纪律不碰（「不同文件并行改」条）。

### 18.6 本窗自己的两个疏漏与纠正（写在案，勿重犯）

| 疏漏 | 机制 | 纠正 |
|---|---|---|
| TODO.yml 的退场/新增**没进账** | 先 `git apply --cached` 写好 index，随后一条 `git add` 把**工作树**版本覆盖回 index（工作树里是他窗的 TODO）⇒ 我的补丁被无声丢弃，而他窗新条目被卷进我的提交 | 从 **HEAD** 重做（不进工作树），并**保留**他窗那条（不撤他们的工作）；提交后逐条核对「退场项已消失 / 新增项在册 / 头数字与实数一致」 |
| 新增 canonical Layer 的文档里用了 `⚠️` | 写新代码时习惯性加符号 ⇒ 违反 R-DECOR-1（符号不带语义、只加 diff 噪音） | 改「注意：」；并把「本提交新增行里的符号数」作为提交前自查项（`git show --format="" -- '*.rs' \| rg '^\+' \| rg -c '[★⚠✅❌⛔🚫📌🔍❗▶⭐]'` 应为 0） |

**共享工作树的真实危险性（本轮连中三次）**：
1. `git add <我的文件>` 仍夹带他窗**并发**改动 —— `ocr/mod.rs` 被他窗 rustfmt 触及，
   53 行格式化随我提交进去 ⇒ 用「HEAD + 只施加本窗变换」的干净补丁重建该文件暂存内容。
2. **index 里本来就有他窗文件**：宠物吸收 3 个、batch23 8 个、归属机制 5 个（后 5 个在我
   暂存**之后**才出现）⇒ 共 13 个被卷进第一个提交 ⇒ `git reset --soft` 撤销后逐个取消暂存。
3. `git add` 会覆盖你**先前用 `git apply --cached` 精心写好的 index**（见上表第一行）⇒
   ⛔ 两种写 index 的方式不要混用；要么全用 `git add`（并核对 diff），要么全用补丁。

⇒ ⇒ **结论：提交前必须 `git diff --cached --name-only` 与自己的白名单逐条比对**，
   而不是只看 `--stat` 的尾巴（本轮正是只看了 `tail -6` 才漏掉前 8 个他窗文件）。

### 18.5 验证

- `cargo check -p nt_core_capability_tree --lib` ⇒ rc=0
- `cargo check -p neotrix --lib` ⇒ **rc=0**
- `cargo check -p neotrix-audit --lib` ⇒ rc=0
- `cargo test -p nt_core_capability_tree --lib` ⇒ **240 passed / 1 failed**（那 1 条是 §18.4 的既有漂移）
- `nt_domain_vocab.py --selftest` ⇒ 绿；全仓扫描 ⇒ **PASS**（基线归零）
- `nt_molt.py --check` ⇒ OK（94 条在账，头数字与实数一致）

### 18.7 收尾时又发现的一处**门自身**失效（同一批里的第四次）

`nt_domain_vocab.py` 的 `CANONICAL_DOMAINS` 里仍列着
`neotrix-core/src/l0_substrate/nt_core_capability_types.rs` —— 那是**收敛前**它是定义处时
登记的；本轮它已改 `pub use` 转发 ⇒ **不再是定义处**，但豁免集没跟着收缩
⇒ **有人在那儿重新加回 `pub enum Domain {` 时门会静默放过**（豁免集只许收缩，这条同样适用于「正典集」）。

⇒ 修：`CANONICAL_DOMAINS` 2 → 1（只留 capability-tree 的 `node.rs`）。
⇒ **变异探针**（证明修完的门真的会失败）：往 L0 那个文件末尾追加
`pub enum Domain { FakeVariant, }` ⇒ 门 **FAIL**（`nt_core_capability_types.rs:809 Domain (同名定义(非正典处))`）；
还原 ⇒ **PASS**。稳妥记录：`--selftest` 绿、全仓 PASS 均是在此修之后取的。

⇒ 元教训（第四次同型）：**「报 PASS 却结构上不可能失败」往往不是判定逻辑写错，
而是判定所依赖的『豁免/正典集合』没有随收敛一起收缩** ⇒ 每次融合掉一处，除了删基线行，
还要检查它是否还挂在**任何**豁免集合里。

---

## §19 「执行核心建议」批（2026-10-21 续）—— 5 条建议的落地与两处前提订正

本批把上一轮给出的 5 条核心建议逐条执行。**两处前提被实测推翻，已就地订正**
（不删原判，见下 §19.3 / §19.5）。

### §19.1 建议 1：豁免集只许收缩 ⇒ 机器判据（新建 `nt_exempt_audit.py`）

- 门：`plugins/scripts/ops/nt_exempt_audit.py`（commit `8cd9e964c`）
- 覆盖：15 个路径型基线（实测 5182 条路径条目）＋ 5 个门脚本内的正典集
  （`CANONICAL_DOMAINS` / `CANONICAL_LAYERS` / `CANONICAL_METAS` /
  `KNOWN_DUPLICATE_SITES` / `LEGACY_MAP_SITES`，用 `ast` 取字面量，不靠正则猜）
- 判据：条目指向的路径不存在 ⇒ STALE；正典集条目所在文件**不再含该族定义标记**
  ⇒ STALE（这正是 §18.7 记录的「已改成 `pub use` 转发却还挂在正典集里」那类）
- **不认识的格式显式列为「不可审计」**（数字型 11 个文件、符号型 2 个文件），
  不假装审计过
- 自证：`--selftest` 绿（活 2 绿 / 死 3 红 / 数字基线不误判）
- 注入探针：`plugins/scripts/probes/nt_exempt_audit.sh`（临时根放死条目 ⇒ 判红并指名；
  换成活条目 ⇒ 判绿），rc=0
- **首跑就抓出 3 条真死条目**（豁免还挂着，但它指向的东西已经不算数）：
  - `doc-drift-module-docs-baseline.txt`：`neotrix-core/src/l1_action/nt_core_graph.rs`
    → 该文件已搬到 `crates/neotrix-types/src/core/nt_core_graph.rs`
  - `ext-wiring-baseline.txt`：`neotrix-core/src/l1_action/nt_act/mcp_protocol/protocol.rs`
    → 已搬到 `neotrix-core/src/l1_action/nt_act/plugins/mcp_protocol/protocol.rs`
  - `truth-surface-baseline.txt`：`…/nt_mind_background_loop/handlers_consciousness.rs`
    → 只在 `.backup/2026-10-19_132414/` 里，正本已删
  - 三行按「只许收缩」删除（行为等价：死路径本就不会被任何门命中）

### §19.2 建议 2：提交归属门 —— 归他窗，本窗只做**用起来**的验证

- 现状（实测）：`plugins/scripts/check-commit-attribution.sh`、`.neotrix/declared-files.txt`、
  `plugins/scripts/ops/nt_commit_attribution.py` **仍未入库**（他窗 WIP），
  而 `AGENTS.md` 已把它写进纪律（2026-10-21 改动）⇒ **本窗不接管、不接线**
- 本窗的贡献：**用它自查自己的提交** —— `bash plugins/scripts/check-commit-attribution.sh
  --commit HEAD --declared /tmp/mine_gates.txt` ⇒
  `SUMMARY rc=0 commit=8cd9e964c declared=9 commit_files=9 undeclared=0 missing_lines=0 extra_lines=0`
- 顺带发现一条**可复用的提交手法**（治「共享 index 里躺着别人的暂存文件」）：
  实测本窗 `git add` 后暂存区里躺着**他窗 4 个文件**（pet 吸收那批）⇒ 若直接提交就又是一次
  `--only` 夹带。改用**临时索引**：`GIT_INDEX_FILE=/tmp/idx git read-tree HEAD` ⇒
  `git add/apply --cached` 只放我声明的路径 ⇒ `git commit`；共享 index 完全不动
  （提交后复核：那 4 个他窗文件仍原样暂存）。⇒ **本批 3 笔提交全部走临时索引**

### §19.3 建议 3：market 清单漂移 —— 裁决已查清（**不是**未决了）

- 原未决点：「trade_product_spec 到底已实现可执行（JSON 对）还是仅声明（编译期对）」
- 结论：**JSON 对，编译期 `TRADE_MANIFEST` 是旧值**
- 证据（无截断枚举，`rg -c` 复核）：
  - 执行器存在：`neotrix-core/src/l4_emotion/nt_memory/nt_trade_product_spec.rs:902`
    `pub fn dispatch_trade_product_spec(...)`
  - 自注册存在：同文件 `:944` `ensure_product_spec_dispatcher()` → 内部
    `dispatch::register_dispatcher(TRADE_PRODUCT_SPEC_CAPABILITY_ID, dispatch_trade_product_spec)`
  - 调用点 5 处：`entry/nt_capabilities.rs:19`、`bin/nt_crystal_serve.rs:933 / 1168 / 2570`、
    `tree_dispatch.rs:730` 注释确认「已各自在本层自注册」
  - 该文件自己的 doc 写着：「所以清单里那条 `declared_only` 的能力**现在真的能被派发**了」
- ⇒ 修法是**一行**：`crates/nt-core-capability-tree/src/market.rs:148`
  `Executability::DeclaredOnly` ⇒ `Executability::Executable`，随后复跑 `market::two_manifest_tests`
- 仍未做（不得擅动）：`market.rs` 有他窗**在途 137 行**改动（`git diff --numstat` = 77+/64−，
  非纯格式化）⇒ 按纪律不碰。裁决与修法已写回 TODO 条目 `market-manifest-executability-drift`

### §19.4 建议 4：T0-3 ①② 的可验证性方案（拆面到 workspace crate）

- 前提订正：`desktop-ui` **不是 workspace 成员** ⇒ Rust 侧的门无法编译验证，
  只能靠人肉/真机探针 ⇒ 每轮改动都要重建证据、不可持续
- 方案（已写进 TODO 条目 `neobot-changes-panel-ui` 的证据里）：
  把「本轮文件」的**读取面**（`list_changes` / `get_change` / `tally_task_paths` /
  `tally_recent_task_paths` 的数据形状、分组排序、省略态判定）抽成 workspace crate
  （如 `crates/neobot-changes-surface`，纯逻辑 + 契约测试），`desktop-ui` 只做渲染消费
  ⇒ 门可 `cargo test` 断言，真机/浏览器探针降级为冒烟
- **边界**：`get_change` 是渲染 diff 的唯一入口，而 diff 渲染本身（省略态分支）
  必须留在 UI 侧并由轨迹门覆盖 ⇒ 抽面只搬「数据形状与判定」，**不搬渲染**
- 本窗**未实施**（新建 crate + 改桌面端构建链 = 独立工作量，且桌面端在本仓不可构建验证）

### §19.5 建议 5：**前提被推翻**，改按实测口径交付（`nt_domain_prefix.py`）

- 原提法「做一张域 → 目录/模块映射表」的前提是**错的**：`Domain` 不是目录轴，
  它是能力分类命名空间（`CapabilityMeta { domain, layer }` 里的 `domain`），
  仓里也从来没有「域对应哪个目录」这回事
- 实测真正的缺口在**节点 id 与 `domain` 字段不同源**（`.neotrix/capability_registry.json`，
  326 个节点）：严格一致 118 / 域名+模块前缀一致 120 / 旧式可判 41 / **真正不一致 47**
- 不一致分布：`nt_file_ability::` 却写 `domain=act` **24**（最大类）、
  无前缀 `repair` 4 / `neobot` 4、`mind_repair`→`repair` 3、`core_meta`→`meta` 3、
  `agent_orchestrator`→`act` 2，其余零散
- 为什么是问题：`fusion.rs::normalize_trait_node_id` 按 `nt_<domain>::<模块>::<能力>` 生成 id
  ⇒ 同一条能力归一化后前缀会从 `nt_file_ability::` 变成 `nt_act::` ⇒ **同一节点两种 id**
- 交付：门 `plugins/scripts/ops/nt_domain_prefix.py`（commit `8cd9e964c`）
  - 只判「漂移有没有变多」，**不判哪边是对的**（那是产品裁决 ⇒ 新 TODO 条目
    `domain-prefix-adjudication`）
  - 基线 `plugins/scripts/domain-prefix-baseline.txt` **只许收缩**：首次建立登记存量 47 条，
    之后 `--update-baseline` 只保留仍存在的条目，**新出现的漂移一律不登记**
    （否则把新债洗成旧债）
  - 自证：`--selftest` 绿；注入探针 `plugins/scripts/probes/nt_domain_prefix.sh`
    （注入 1 个新漂移节点 ⇒ 判红并指名，对照 ⇒ 判绿），rc=0

### §19.6 本批的 5 条教训（都是本窗自己踩的）

1. **自研判据首版不可采信**：`nt_exempt_audit.py` 首版把
   `doc-drift-baseline.txt` 当成「路径型基线」⇒ 报出 **222 条 STALE**，其中绝大多数是
   **假阳性** —— 该文件是**死链账本**（门自己写着：死链记录形如 `|docs/xxx.md:12`），
   **路径不存在才是预期**。⇒ 读到消费侧（`check-doc-drift.sh:59-62` 的注释）才发现判据反了。
   ⇒ 修正：单列 `inverted` 语义，明确不判。修正后真 STALE = **3 条**（§19.1）。
2. **全角标点会吃进变量名**（本仓 R36–R46 记过）：探针里 `"...（rc=$RC，期望 1）"` ⇒
   bash 把 `RC，` 当成变量名 ⇒ `unbound variable`。⇒ 一律写 `${RC}`。
3. **探针里的相对根少退一级**：探针放在 `plugins/scripts/probes/` ⇒ 仓库根要 `../../..`
   而不是 `../..` ⇒ 错版会把 `plugins/` 当根 ⇒ 门找不到脚本 ⇒ 假红。
4. **提交后必须自检「计数与实际条目一致」**：本窗按「`total_items: 98` → 99」替换，
   但当时 HEAD 的 TODO 只有 **97** 条 ⇒ 替换没命中 ⇒ 提交出版本出现
   `items=98 / total_items=97` 不一致（本窗靠提交后自检发现，已用 `0d305a6f2` 补正为 98）。
   ⇒ 教训：替换类改动要按**实际值**算，不要按记忆里的值。
5. **读共享工作树的文件会读到别人写到一半的瞬时态**：`nt_molt.py --check` 曾报
   `found character '\`' that cannot start any token`（第 566 行），
   复核发现那是**他窗正在写入**的条目标题；片刻后同一文件解析正常。
   ⇒ 共享文件的报错**先复跑一次**再定性，别急着当缺陷修。

### §19.7 本批提交与门状态

| 提交 | 内容 |
|---|---|
| `8cd9e964c` | 两道门 + 两个注入探针 + 域前缀基线（47 条）+ 门登记表 2 行 + 3 条死条目删除（9 文件，+795/−3） |
| `b2e69c7a9` | TODO：market 裁决写回 + 新增 `domain-prefix-adjudication`（+8/−1） |
| `0d305a6f2` | TODO 补正：`total_items` 97→98 + `neobot-changes-panel-ui` 补可验证性方案（+2/−2） |

- 两道门与两个探针：自证绿、探针 rc=0、真仓 `--strict` PASS
- 门登记表已登记 2 行（`injectable`）
- 元门 `check-gate-satisfiable.sh` **本窗未干跑**：工作树有他窗 374 个未提交改动，
  该门自己会**写 tracked 文件再还原**（脏树上无法区分「他窗改动」与「探针假工件」），
  且它提供 `--allow-dirty` 开关 —— 本窗**不用**（新增门干跑前先审有无写操作）
- TODO：99 条在账（工作树），`nt_molt.py --check` 绿

### §19.8 留给下一窗的三件事

1. `market.rs` 那行 `DeclaredOnly` ⇒ `Executable`（§19.3 裁决已定，等该文件无在途改动）
2. `domain-prefix-adjudication` 的 47 处逐类裁决（§19.5）
3. `crates/neobot-changes-surface` 拆面（§19.4），先定 crate 边界再动桌面端构建链

### §19.9 收尾自审：**本窗自己写的门**也查出同型病（已修）

对自己新写的两道门做「能不能假绿」复查，查出三处（第三处是**本批一直在治的病**）：

1. `nt_exempt_audit.py` 在**空根/错根**下会 `PASS` 且「可判条目 0」
   ⇒ 判据根本没生效却报绿。**修**：`audited_path_entries == 0` ⇒ stderr 报错 + `exit 2`。
2. `nt_domain_prefix.py` 同类守卫：注册表读到但节点数为 0 ⇒ `exit 2`。
3. id 前缀含数字的形态（`nt_l4_emotion::...`）此前退化成「无法判定」，
   看不出它究竟指哪儿 ⇒ 前缀正则放开数字，现在会指名 `l4_emotion`。

⇒ 两门 `--selftest` 各加一条守卫用例（空注册表 / 空根 ⇒ rc=2）；
真仓仍 PASS、两个注入探针仍 rc=0（探针夹具里可判条目 ≥1 ⇒ 不被守卫误伤）。
提交：`827ea0f42`。

⇒ 元教训（第五次同型，**这次发生在本窗自己的新代码里**）：
**「新写的门」默认带着同一种病**，不能因为「是我刚写的、还配了自证和探针」就免检 ——
自证与探针证明的是「**有违规时会红**」，**证明不了「判据没生效时不会绿」**。
⇒ 自证清单里必须包含一条：**把判据的输入抽走（空根/空数据/错路径）⇒ 必须非 0**。

### §19.10 共享 index 的**第二道**伤：他窗 `git add` 会把我已提交的文件**退回旧版**

- 现象（本窗收尾实测）：本窗 4 笔提交都走**临时索引**（不动共享 index）⇒ 提交本身干净。
  但他窗随后一次 `git add`（目录级或 `-A`）把**我这 4 个文件的旧内容**扫进了共享 index：
  `git diff --cached HEAD` 显示 `nt_domain_prefix.py` −23 行、`nt_exempt_audit.py` −15 行、
  交接件 −19 行、attest sidecar 回退到旧 digest ⇒ **他窗下一次 commit 就会把我的守卫与 §19.9 静默撤销**。
- 处置（本窗已做）：`git restore --staged --source=HEAD -- <我的文件>` 把 index 里我那几个
  条目复位到 HEAD（**不动工作树、不动他窗其余暂存**）⇒ 复核 `git status` 我这 4 个文件全干净。
- ⇒ 可复用的收尾动作（**每窗每次提交后都做**）：
  1. 提交走临时索引（`GIT_INDEX_FILE` + `read-tree HEAD`）⇒ 提交不夹带；
  2. 提交后立刻 `git restore --staged --source=HEAD -- <自己的文件>` ⇒ 把别人扫进来的
     **自己的旧副本**踢出 index（否则下一次别人的 commit 会把你的修复撤销）；
  3. 用 `git diff --cached HEAD -- <自己的文件>` 复核 index 里没有自己的旧版。
- 注意：第 2 步**只对自己的文件做**；他窗的暂存条目一律不动（那是他们的工作面）。

---

## §20 「并行执行核心建议」批（2026-10-21 续）—— 6 条建议的执行与两起台账覆盖事故

本批把上一轮给出的 6 条核心建议逐条执行。**其中 4 条已落地为可运行的机制**
（门 / 工具 / CI 接线），2 条落地为**设计 + 事实订正**（实施另立，因涉及他窗在途文件）。

### §20.1 六条建议的执行对照

| 建议 | 落地物 | 状态 |
|---|---|---|
| 1 「判据未生效 ⇒ 必须非 0」 | `nt_gate_noeffect_audit.py` + `gate-noeffect.tsv` + 注入探针 + CI 接线 | **已落地**（当前只登记 2 道门，其余待各窗补） |
| 2 临时索引 + 提交后复位 | `nt_commit_safe.sh`（一条命令，自证绿） | **已落地**（AGENTS.md 纪律未写：当时有他窗在途编辑） |
| 3 豁免审计扩到类型基线 + CI | `nt_exempt_audit.py` 扩到类型基线；13 条死条目已删；CI 加 3 腿 | **已落地** |
| 4 market 一行 + 47 处裁决 | 裁决已查清并写回 TODO；47 条已**逐类提案**（类1 25 / 类2 17 / 类3 5） | **记录 + 提案**（market.rs 与注册表均有他窗 WIP） |
| 5 WIP 认领 + 超时接管 | `nt_wip_claim.py`（claim/release/list/scan/check） | **已落地**（advisory） |
| 6 T0-3 ①② 拆面 | `docs/plans/2026-10-21-neobot-changes-surface-split.md`（含两条硬边界与可机器判的完成定义） | **设计书 + 事实订正**（实施另立） |

### §20.2 新增的门与工具（各配自证与注入探针）

- `plugins/scripts/ops/nt_gate_noeffect_audit.py`：读独立登记表
  `plugins/scripts/gate-noeffect.tsv`（**故意不并入 `gate-registry.tsv`** —— 那个表有别的窗的
  消费者，加列会波及它们），逐条执行「证明判据未生效」的命令；退出码 0 ⇒ 判**假绿候选**；
  `--strict` 判红。探针 `probes/nt_gate_noeffect_audit.sh`（恒 0 的假门声明 ⇒ 必被判出）。
- `plugins/scripts/ops/nt_commit_safe.sh`：临时索引提交（`GIT_INDEX_FILE` + `read-tree HEAD`）
  ⇒ 提交只含声明清单里的路径、共享 index 不动；提交后
  `git restore --staged --source=HEAD -- <自己的文件>` ⇒ 把别窗扫进来的「自己的旧副本」踢出。
  自证（合成 git 仓）：提交只含声明文件 + 别窗暂存原样保留。
- `plugins/scripts/ops/nt_wip_claim.py`：把「不碰别窗在途改动」从永久纪律改成**有时限的等待**。
  首跑实测：**无人认领且超 120 分钟无活动的未提交改动 287 个**（含 `market.rs` 1134 分钟）
  ⇒ 这就是该纪律成本的可数形式。**只 advisory**：不自动接管、不碰工作树。

### §20.3 豁免审计扩到类型基线：两个「判据」教训

- 判据从「名字作为子串出现过」改成「**类型的定义**是否还在仓里」：
  前者会把 `PersistedStateSnapshot` 误当成 `PersistedState` 还在（实测踩到）。
- 死开关基线**降级为不可审计**：名字出现在定义处**不等于**开关还活着 ⇒ 须按该门自己的口径判。
  （这是本项目第三次「自研判据首版不可采信」：第一次是 `doc-drift` 死链账本方向反了。）
- 首跑抓出 13 条真死条目（`PersistedState` 实为 `E8PersistedState` 等，定义确实已不在仓里）
  ⇒ 按只许收缩删除 ⇒ 现在 **0 STALE**。

### §20.4 **两起台账覆盖事故**（本批最值得记的）

- **事故 1**：本窗 17:05/17:23 的两笔 TODO 提交被 17:27 的别窗提交 `56f35b984` 覆盖 ——
  那一版 TODO 是基于**更早的 HEAD** 改的 ⇒ 整文件替换 ⇒ 本窗 2 条新条目 + 2 处 evidence
  **静默回退**（提交在史里，内容却不在 HEAD）。
- **事故 2**：17:40 另一笔别窗提交再次整文件覆盖本窗**工作树**上的修复（本窗当时还没提交）。
- **根因**：`TODO.yml` 是**整文件台账**；别窗基于旧 HEAD 的写入会**整体替换**，
  而 git 的三方合并对「双方都改过的同一文件」只能靠人工解冲突 —— 谁后提交谁赢。
- **两条纪律**（本批新立）：
  1. 改台账必须「**改完立刻提交**」（把竞态窗口压到最小；本窗第二笔就是靠
     「改→校验→提交→生存检查」挤在**同一条命令**里才没再丢）。
  2. 提交后不只要看「提交成功」，还要**验内容仍在 HEAD**（ledger survival check）：
     本批用 `git show HEAD:TODO.yml | rg -c '<条目名>'` 逐条验，6/6 命中才算过。
- ⇒ 已落进 TODO 条目 `commit-safe-wrapper` 的余下项：把「声明清单 + 生存检查」
  写进 AGENTS.md，并在 pre-commit 接「index 与声明清单求差」的前置拦截。

### §20.5 T0-3 ①② 拆面：两条硬边界决定形状（侦察实测）

- **边界 A（私有字段）**：`NeobotStore.conn` 是私有字段，Rust 的字段隐私覆盖「定义模块 +
  其后代模块」⇒ `nt_store_changes.rs` **物理搬出** `nt_store` 模块树会立即编译失败。
- **边界 B（依赖环）**：`neotrix-core` 已依赖 `neotrix-neobot` ⇒ 新 crate **不得**依赖
  `neotrix-neobot` ⇒ `NeobotStore` 不能跟着走。
- ⇒ 唯一可行形状：新 crate 暴露**自由函数**，入参 `&rusqlite::Connection`；
  neobot 侧四个方法退化为薄包装（`self.conn` 仍在 `nt_store` 内可见，封装不破）。
  依赖面实测只有 `rusqlite`（零 Tauri）⇒ 叶子 crate 成立。
- 命名：仓内两族惯例 `nt-*` / `neotrix-*` ⇒ **`crates/nt-neobot-changes-surface`**。
- 完成定义里有 3 条**机器可判**的（契约测试 + 变异探针 + 桌面端不需改），
  落在 `docs/plans/2026-10-21-neobot-changes-surface-split.md`。
- 顺带修掉两处**陈旧注释**（与事实相反）：`nt_changes.rs` 与 `nt_store_changes.rs` 仍写
  「`content_omitted` 只被写入与传递，全仓无消费方」，而 2026-10-21（T0-3）桌面端
  「本轮文件」页已成它的**第一个真实读点** ⇒ 按事实订正并指向现役条目。

### §20.6 本批自审：四处判据缺陷（都是自己写出来的）

1. `nt_exempt_audit.py` 空根/错根 ⇒ **PASS 且可判条目 0**（判据没生效却报绿）⇒ 加守卫 `exit 2`
2. `nt_domain_prefix.py` 空注册表 ⇒ 同类 ⇒ 加守卫 `exit 2`
3. 类型判据用「名字作子串」⇒ 误判 ⇒ 改「定义是否还在」
4. 死开关用「名字是否出现」⇒ **不成立**（名字在定义处 ≠ 开关活着）⇒ 降级为不可审计

⇒ 元教训（第五次同型，**第三次发生在本窗自己的新代码里**）：
**自证与探针只覆盖「有违规会红」这一象限**；「判据没生效会不会绿」必须**单独**证明
—— 这就是建议 1 那道新门存在的理由。

### §20.7 本批提交与门状态

| 提交 | 内容 |
|---|---|
| `f37613853` | 「判据未生效」覆盖审计 + 豁免审计扩到类型基线 + CI 接线（6 文件，+358/−27） |
| `12dc53ee5` | 安全提交包装 + WIP 认领/超时接管（2 文件） |
| `2b5667b0f` | 拆面设计书 + 两处陈旧注释订正（3 文件） |
| `84d768922` | TODO 恢复 4 处 + 新增 3 条（core 建议 1/2/5/6 落地账） |

门状态：四道门 `--strict` 全 PASS；四个注入探针 rc=0；
`nt_molt --check` 绿（100 条在账）；CI 腿已加（`nt-audit.yml`）。

### §20.8 留给下一窗的四件事

1. `market.rs:148` 的 `DeclaredOnly` ⇒ `Executable`（裁决已定，等该文件无在途改动）
2. `domain-prefix-adjudication` 的 47 条按三类清零（提案已在条目里）
3. 把「声明清单 + 生存检查 + `nt_commit_safe.sh`」写进 AGENTS.md（本窗未碰该文件）
4. `crates/nt-neobot-changes-surface` 的实施（设计书已就绪；先做契约测试）

---

## §21 「并行执行后续任务」批（2026-10-21 续）—— 上轮 4 件遗留 + 两条新门

本批把 §20.8 留下的四件事逐条推进（两件**已修完并入库**，两件**落地为机制或设计**），
并补两道新门。**一次提交失败、一次判据方向反了、一次并发 flake** —— 都记在 §21.5。

### §21.1 四件遗留的终态

| 遗留 | 终态 | 证据 |
|---|---|---|
| `market.rs:148` 一行 | **已修**（不止一行：三条贸易能力的 executability + 两条缺失的 input_schema + 三处与事实相反的注释） | commit `ec19be9f0`；隔离工作树 `cargo test -p nt_core_capability_tree --lib` ⇒ **241 passed / 0 failed**（修前 240/1 红） |
| 47 条域前缀裁决 | **类 1（25 条）已迁**：domain 改 `file_ability`，**id 不变**；类 2（17）与类 3（5）留条目 | commit `d80a053c8`；`nt_domain_prefix` ⇒ 严格一致 118→**143**、不一致 47→**22**、新增 0、PASS；基线 47→22 行 |
| AGENTS.md 纪律 | **已接上**「安全提交三步」（临时索引提交 / 提交后复位自己文件的 index 条目 / 台账生存检查） | commit `e9cde3c61` |
| `nt-neobot-changes-surface` 拆面 | **已建 crate**（含 6 个契约测试）⇒ 桌面端**不需要改** | commit `93e45dd62` + `e9cde3c61`；`cargo test -p nt-neobot-changes-surface` ⇒ 6/0 绿；`cargo test -p neotrix-neobot --lib` ⇒ **1314 passed / 0 failed** |

### §21.2 market 漂移：裁决落地时的两个「实测才知道」

1. **漂移不止一条**：原以为只有 `trade_product_spec`；全字段比对（JSON vs 编译期，9 条 vs 7 条）后发现
   另有 `trade_production_logistics`、`trade_finance_compliance` 两条 **executability 漂移**，
   且这两条**连 `input_schema` 都缺**（JSON 已声明 `{"op": ...}`，编译期为 `None`）
   ⇒ 改完 executability 后测试**仍红**，报的是 `input_schema 语义漂移`。
   ⇒ 教训：**逐条试错会漏**；先做**全字段比对**再改。
2. **两条注释与事实相反**：`// 实测：顶层执行器数为 **0**（只有 engine 方法）` ——
   而 `ensure_production_logistics_dispatcher`（:1424，内部 `register_dispatcher`）与
   `ensure_finance_compliance_dispatcher`（:943）**早已落地并被 6 处调用**
   ⇒ 注释是执行器落地前写的、没跟上 ⇒ 连同 `// 无执行器` 一并按事实订正。

**归属处置**：本窗提交以 **HEAD+补丁** 形式入库（`market.rs` 的工作树版本当时被别窗的
在途重构**删空**（958 → 0 行））⇒ 提交里只有我那 24+/9− 的修正，不含别窗的重构。
⇒ 若该重构落地，请以 `git show ec19be9f0` 为准把三条修正带进新的清单文件。

### §21.3 25 条域前缀迁移：**先查消费者再改**的完整链条

- 判据（逐条）：serde 合法（`Domain::FileAbility` 存在，parse/alias 全通）· 全仓**无**按 domain
  值穷举分派的分支 · 域索引/统计全泛型 · 演化嫁接按 `(domain, layer)` 分组且**这 25 条参与的组 = 0**
  · **id 空间零变动**（`normalize_trait_node_id` 对 `FileAbility` 生成的正是 `nt_file_ability::`）
  · **不会被生成器覆盖**（三个写者都写回 merged，而 `apply_overlay_fields` **不复制 domain**）
- **一处硬阻断被顺手修掉**：`capability_inventory_gate.py` 的 `LEGAL_DOMAIN` 是**手抄闭集**且只有
  12 个（canonical 已 16 个）⇒ 迁移后该门会判「domain 非法取值 file_ability」⇒
  按该门自己的维护口径补齐为 16 个（**从 canonical 源导出，不手打**）。
  ⇒ 这正是「豁免集没跟着收敛」那类隐患的另一个实例：闭集落后 4 个值却一直没人撞上。
- 落地后实测：`nt_domain_prefix` 严格一致 118 → **143**、不一致 47 → **22**、新增 0、PASS；
  `capability_inventory_gate` 判据④合法、PASS。

### §21.4 拆面 crate：两条硬边界决定了唯一可行形状

- **边界 A**：`NeobotStore.conn` 是私有字段（Rust 字段隐私覆盖「定义模块 + 其后代模块」）
  ⇒ `nt_store_changes.rs` 物理搬出会编译失败。
- **边界 B**：`neotrix-core` 已依赖 `neotrix-neobot` ⇒ 新 crate 反向依赖它就**成环**。
- ⇒ 形状：**自由函数 + `&rusqlite::Connection`**，neobot 侧四个方法退化为薄包装，
  类型改 `pub use` 转发（既有路径 `crate::nt_store::FileChange` 不变 ⇒ 调用方零改动），
  桌面端**不需要改**（它调 neobot 的方法，签名不变）。
- **DDL 也成了单一真源**：`FILE_CHANGES_DDL` 放在新 crate，neobot 的 `migrate()` 引用它，
  契约测试也用它 ⇒ 测试与生产不会「各自抄一份 DDL 而漂移」。
- **改动种类词表同样归一**：`KIND_READ/WRITE/EDIT` 移到新 crate，neobot 侧 `pub use` 转发
  ⇒ 写面与读面不会「认两种 kind」。
- **可编译验证的落点**：新 crate 自带 6 个契约测试（内存 SQLite）—— 限条数与倒序、
  缺条目返 None、`content_omitted` 透传且内容为空、读/写/改计数与「最近一笔取 `rowid`
  而非 `at`」、跨任务合并同路径、空库返空。
  ⇒ 「本轮文件」读取面**首次**可 `cargo test` 断言（原来只能在桌面端人肉/真机验）。
- **命名撞车预警**：`neotrix-core/src/l2_perception/nt_core_sense/sensory_types.rs` 有一个
  **同名但不相干**的 `FileChange` ⇒ 抽面时别混（已写进 TODO 条目）。

### §21.5 本批的三个「实测才知道」

1. **一次提交失败（不是我的错）**：提交瞬间别窗并发提交，HEAD 前移 ⇒ `cannot lock ref 'HEAD'`（rc=128）
   ⇒ 我的暂存内容全丢。⇒ 处置：**重做**，并先核对「新 HEAD 的目标文件是否已变」——
   确认别窗的 WIP 仍**未提交**（注册表仍是 326 节点）⇒ 复用原 blob 无风险。
   ⇒ 顺带把这条写进 `nt_commit_safe.sh` 的使用说明：并发提交下可能要重跑。
2. **一道新门自己的判据方向反了**：`nt_ledger_survival.py` 我先写成「从新到旧扫」⇒
   把「后来新增的」误报成「消失的」（自证当场抓住）⇒ 改为「从旧到新扫（旧状态 − 新状态
   = 这一笔移除的）」⇒ 自证绿、且**不误报**我已恢复的 4 条。
3. **一次并发 flake 伪装成缺陷**：前台跑 neobot 全量测试出现 1 个失败
   （`nt_acp::tests::prompt_worker_turn_against_stub_http`），而同一份代码的后台跑**全绿**
   （1314/0）⇒ 单独复跑该用例也绿 ⇒ 是**两个测试进程同时抢端口**的 flake，不是回归。
   ⇒ 教训：**同一台机器上并发跑同一套测试**会把 flake 记成缺陷（要复跑再定性）。

### §21.6 新增两道门/工具（本批）

- `plugins/scripts/ops/nt_ledger_survival.py`：把「整文件台账的条目被静默回退」变成机器可查
  （扫最近 N 笔碰过台账的提交 ⇒ 逐笔比对 id 集合 ⇒ 点名「引入于哪一笔、消失于哪一笔」）。
  自证绿（活 1 绿 / 死 1 红）。已进 `nt-audit.yml` 的 CI 腿（advisory：分不清「刻意退场」
  与「被旧版覆盖」⇒ 报告并点名，由人判）。
  ⇒ 实测它能点名我本轮被覆盖的 4 条（引入于 `84d768922`、消失于 `cd3de6073`）。
- AGENTS.md 接入「安全提交三步」（`nt_commit_safe.sh` + index 复位 + 台账生存检查）。

### §21.7 本批提交

| 提交 | 内容 |
|---|---|
| `ec19be9f0` | market：三条贸易能力 executability + 两条 input_schema + 三处注释订正（241/0 绿） |
| `93e45dd62` | 新 crate `nt-neobot-changes-surface`（410 行 + 接线） |
| `d80a053c8` | 25 条域前缀迁移 + `LEGAL_DOMAIN` 12→16 + 基线收缩 47→22 |
| `e9cde3c61` | 补回 `FileChangeView` 导入（薄包装返回类型）＋ AGENTS.md 纪律接线 |
| `234f1ca4a` | 台账生存检查门 + CI 接线 |
| — | TODO：退场 1 条 + 3 条证据更新（与别窗的整文件提交有竞态，已按「生存检查」逐条验） |

### §21.8 留给下一窗

1. `domain-prefix-adjudication` 的**类 2（17 条）**：写进门的显式「模块组前缀 → 允许的域」表
   （不做模糊匹配）；**类 3（5 条）**：能规范成 `nt_<domain>_<模块>::<能力>` 就规范。
2. `neobot-changes-panel-ui` 的**主体**（桌面端「本轮文件」页的 UI 与轨迹门覆盖）；
   读取面已可测，UI 仍需真机/浏览器探针。
3. `gate-noeffect-coverage` 的余下：仓内 61 道登记门里只有 2 道支持 `--root` ⇒
   通用补登记**不可机械推导**（shell 门多为全仓扫描型，缺「空输入」模式）⇒
   需要逐门设计「判据未生效」的等价形态（例如「扫描目标集合为空 ⇒ PASS 是否空洞」）。
4. `market.rs` 的别窗重构若落地：把我那 3 条修正带进新清单文件（`git show ec19be9f0`）。

### §21.9 收尾时又撞两起 index 污染（新形态，**都不是我造成的**）

1. **别窗把我的新 crate 暂存成了「删除」**：`git status` 显示
   `D  crates/nt-neobot-changes-surface/{Cargo.toml,src/lib.rs}` ＋ 工作树里同路径是 `??`（未跟踪）
   ⇒ 这是 `git rm --cached` 的典型形态（从 index 移除、文件留在工作树）。
   **后果**：别窗下一次 commit 就会把我的 crate **从 HEAD 里删掉**（而我的提交 `93e45dd62` 还在史里）。
   ⇒ 处置：`git restore --staged --source=HEAD -- <我的文件>` 把 index 条目复位到 HEAD
   ⇒ 复核：crate 仍在 HEAD、工作树文件完好、别窗其余暂存条目未动。
   ⇒ 纪律（已写进 AGENTS.md「安全提交三步」第②步）：**收工前把自己的文件在 index 里的条目复位到 HEAD**，
   否则别人的一次 `rm --cached` / 目录级 `git add` 就能把你的成果从 HEAD 带走。
2. **别窗独立实现了同名门**：`plugins/scripts/ops/nt_ledger_survival.py` 在工作树里被替换成
   另一份 **790 行**的实现（我入库的是 183 行版，commit `234f1ca4a`）⇒ 同一思路被两边同时做出来。
   ⇒ 处置：**不提交他们的版本**（那是他们在途 WIP），也不覆盖回去；
   两版并存期内以**已入库的那版**为准，等持有者自己提交时自然替换。
   ⇒ 顺带一条可复用经验：门名越「通用」越容易被并行实现撞车 ⇒ 新门名最好带**本窗特有的限定词**
   （如 `nt_ledger_survival` 可考虑更具体的 `nt_todo_ledger_survival`），并在门头写明「本门由谁建于何时」。

---

## §22 收尾批（2026-10-21 夜）—— 复验订正 + 后续任务交接 + 核心建议

### §22.1 按 AGENTS.md 新立的 R-GRAN 升级，复验本批写下的三条否定断言

AGENTS.md 于本批新增「否定断言还须带**对照探针**」（本机 `rg` 在重 I/O 竞争下会**静默返回 0**）
并给了工具 `plugins/scripts/ops/rg_reliable.py`（对照探针 + `git grep` 异源兜底 + 词边界）。
⇒ 本窗用它复验 §21.3 写下的三条否定断言，**其中两条措辞不精确，已就地订正**：

| 断言 | 复验（`rg_reliable.count_hits`，trusted=True） | 结论 |
|---|---|---|
| 无按 domain 值穷举分派的分支（`"act" =>` 形态） | hits = **0** | 成立 |
| 25 个 id 在生产代码里的字符串引用 | hits = **36** | **措辞不精确**：36 处**全在测试与自测夹具**（`crates/nt-core-capability-tree/src/registry.rs` 的 test 模块、`neotrix-core/src/l1_action/nt_file_ability/selftest.rs`），**生产路由代码确实零引用** |
| `fuse_trait_nodes` 无生产调用方 | hits = **5** | 成立但要加限定：**5 处全在 `fusion.rs` 内**（doc + 定义 + 3 处测试调用）⇒ 无外部生产调用方 |

⇒ 订正后的措辞：「**生产路由代码**对这 25 个 id 零字符串引用（36 处命中全在测试/自测夹具）」
与「`fuse_trait_nodes` 只在 `fusion.rs` 内出现（无外部调用方）」。
⇒ 教训（第三次同族）：**「零引用」这类断言必须带命中位置的口径**，否则「36 处」会被读成「有引用」、
而「0 处」会被读成「连测试都没有」—— 两种读法都会误导下一窗。

### §22.2 后续任务（已入 `TODO.yml`，本窗只登记不实施）

1. `domain-prefix-adjudication` —— 余下**类 2（17 条）**：写进门的**显式**「模块组前缀 → 允许的域」表
   （不做模糊匹配）；**类 3（5 条）**：能规范成 `nt_<domain>_<模块>::<能力>` 就规范。
   （类 1 的 25 条本窗已迁：`d80a053c8`。）
2. `market-manifest-carryover` —— **新增**：`market.rs` 的工作树版被别窗在途重构删空，
   本窗三条修正以 **HEAD+补丁** 形式入库（`ec19be9f0`）⇒ 重构落地后**必须带回**，否则漂移复发
   （红测 `market::two_manifest_tests::json清单是编译期清单的超集`）。
3. `neobot-changes-panel-ui` —— 读取面已抽成 `crates/nt-neobot-changes-surface`（带 6 个契约测试）
   ⇒ 余下是**桌面端 UI 本身**与轨迹门对省略态分支的覆盖（真机/浏览器探针）。
4. `gate-noeffect-coverage` —— 实测边界已入条目：61 道登记门里**只有 2 道支持 `--root`**
   ⇒ 「抽走输入 ⇒ 必须非 0」对多数门**不可机械推导** ⇒ 需逐门设计等价形态
   （如「扫描目标集合为空 ⇒ PASS 是否空洞」）。
5. `commit-safe-wrapper` —— 已工具化（`nt_commit_safe.sh --repair-index`）⇒ 余下是把
   「收工时自动跑 repair-index + 生存检查」接进收工脚本（而不是靠人记得）。

### §22.3 核心建议（项目层面，按优先级）

1. **台账并发写要结构性根治（最高优先）**：`TODO.yml` 是**整文件台账**，
   别窗基于旧 HEAD 的写入会**整体替换** ⇒ 本批已被覆盖两次（提交在史里、内容却不在 HEAD）。
   ⇒ 两条路：① 台账改成**按条目分文件**（`TODO/<id>.md` + 索引）⇒ 并发写互不覆盖；
   ② 或规定**台账写者必须基于最新 HEAD**（提交前 rebase 语义）⇒ 至少让「静默回退」变成
   「三方合并冲突」（会吵，会被人看见）而不是无声覆盖。
   ⇒ 配套：`nt_ledger_survival.py` 已能点名被回退的条目（本批实测能点名我丢的 4 条），
   但它只是**检测**；根治要靠上面两条。
2. **共享工作树的「成果保护」常态化**：现在有 `nt_commit_safe.sh`（临时索引提交 + `--repair-index`）
   ⇒ 建议把「收工时自动 repair-index + 生存检查」接进**收工脚本**（本批实测：别窗一次
   `git rm --cached` 就足以让我的新 crate 从 HEAD 消失）。
3. **所有「合法值闭集」都从 canonical 源派生**：本批实测 `capability_inventory_gate.py` 的
   `LEGAL_DOMAIN` 落后 4 个值（12/16）却一直没人撞上，直到有数据用了新值才爆红
   ⇒ 凡手抄的闭集都是**潜伏的定时炸弹**；能从 canonical 源派生的就别手抄。
4. **数据迁移的「五问」固化成 checklist**：值在 schema 层合法吗 / 有无按该值穷举分派 /
   索引与统计是否泛型 / 派生标识会不会变 / **谁会覆盖这个字段**（第⑤问最易漏：
   本批靠「overlay 不复制 domain」才敢改）。
5. **「否定断言」的交接口径**：凡交接件/报告里写「零引用 / 无调用方」，必须附
   `rg_reliable.py` 的 `hits` 与 `trusted`，**并说明命中位置的类别**（生产 / 测试 / 夹具）
   ⇒ 建议写进交接件模板（§8「收工自查」旁）。
6. **「抽走输入 ⇒ 必须非 0」要能批量落到门**：当前只有 2/61 ⇒ 建议给门加统一约定
   （如 `--no-effect-selftest`）并由工具从登记表生成声明，否则这道象限的覆盖永远停在个位数。

### §22.4 本批终态

- 提交（8 笔）：`ec19be9f0`（market 三条修正）· `93e45dd62`+`e9cde3c61`（拆面 crate + 导入修正 + AGENTS.md 纪律）
  · `d80a053c8`（25 条域迁移 + 闭集补齐 + 基线收缩）· `234f1ca4a`（台账生存门 + CI）
  · `28d59448b`/`…`（TODO 退场与证据更新）· `14fc25c8d`+`114e2bd1a`（本交接件）
  · `nt_commit_safe.sh --repair-index`（工具）
- 门状态：`nt_domain_prefix` / `nt_exempt_audit` / `nt_gate_noeffect_audit` / `nt_ledger_survival` /
  `nt_molt` 全绿；`capability_inventory_gate` PASS；隔离工作树
  `cargo test -p nt_core_capability_tree --lib` ⇒ **241/0**、
  `cargo test -p neotrix-neobot --lib` ⇒ **1314/0**、`cargo test -p nt-neobot-changes-surface` ⇒ **6/0**。
- 经验：cycle 2073（6 条）+ 本批收尾条目（见 KB）；交接件重新宣誓见文末。

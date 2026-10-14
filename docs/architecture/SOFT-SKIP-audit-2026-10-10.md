# 软跳过审计 —— build/ 与 models/ 的按名启发式（2026-10-10）

> 起因：`668cd15b8` 修了 `nt_mapgen.py` 的一类缺陷 —— `SKIP_DIRS` 把 `build` /
> `models` 当生成物**硬跳**，但本仓存在同名 **Rust 源码目录**，于是**已跟踪**源码被
> 静默丢弃。本档审计 4 个同族脚本，逐一**实测**是否同型。
>
> ⛔ **本档最大的价值在否定结论**：4 个里**只有 1 个真同型**。另外 3 个长得一样，
> 机制不同 —— 「看上去一样」不等于「是同一个 bug」。

---

## 0. 前提事实（先核实，再推理）

```console
$ git ls-files neotrix-core/src/l5_cognition/nt_mind/mind_modules/build/ \
                  neotrix-core/src/l2_perception/nt_world/asset_map/models/
neotrix-core/src/l2_perception/nt_world/asset_map/models/mod.rs
neotrix-core/src/l5_cognition/nt_mind/mind_modules/build/build_runner.rs
neotrix-core/src/l5_cognition/nt_mind/mind_modules/build/gasp.rs
neotrix-core/src/l5_cognition/nt_mind/mind_modules/build/mod.rs

$ git check-ignore -v <上述 4 个文件>
（无输出，rc=1 ⇒ 既已跟踪、也未被 gitignore）
```

4 个探针文件（`gasp.rs` / `build_runner.rs` / `build/mod.rs` / `asset_map/models/mod.rs`）
构成判据集。**每个脚本都用这 4 个探针测一次它自己的文件收集函数**，而不是读代码猜。

---

## 1. 结论表

| 脚本 | 机制（实测，非目测） | 跳过名单含 | **盲？** | 决定性测试 | **改？** |
|---|---|---|---|---|---|
| `nt_dead_flag.py` | `os.walk` + `dirnames[:] = [d for d in dirnames if d not in SKIP_DIRS]` —— **裸目录名剪枝**，3 个阶段（`scan_once` / `locate_read_sites` / `locate_macro_arg_reads`）**共用**同一迭代器，**无兜底** | `models`（**无** `build`） | **是**（仅 models） | `iter_rs_files(REPO)` → 3408 个 .rs，4 探针里 `models/mod.rs` **BLIND** | **否 —— 升级上报**（见 §3） |
| `nt_docclaims.py` | `root.rglob("*")` + `any(part in SKIP_DIRS for part in p.parts)` —— **路径分量精确匹配**，非 os.walk 剪枝，但效果等价 | `build`（**无** `models`） | **是** | 端到端 A/B（§4）：同棵树 `files_scanned` **21 / 24**，`build/` 下 finding **0 / 6**，**两次 rc 都是 0** | **是 —— 已修** |
| `nt_security_wiring.py` | `os.walk`，但 `SKIP_DIRS` 每项**都以 `/` 开头** ⇒ `d not in SKIP_DIRS` 里 `d` 是裸目录名，**结构上不可能相等**；第二道 `any(s in dp …)` 是对整条 dirpath 的子串匹配 | 两者**均无** | **否** | `collect_files(ROOTS, REPO)` → 2730 个 .rs，**4 探针全部 SEEN**；`_GaspIdentity` 进了消费者索引 | 否 |
| `nt_scan_surface.py` | **根本不遍历源码树**。机制是：读「声明文件」→ 正则抽路径字面量 → `os.path.exists()`。名单里的 `models` 只是 `KNOWN_ROOTS` 里的一个**字符串常量** | 不适用 | **否** | `--decl` 指向仓外 fixture，含 3 条 build/models 路径 → `现存 3 / 缺失 0`，rc=0 | 否 |

---

## 2. 两个否定结论（省下两次**不必要**的改动）

### 2.1 `nt_security_wiring.py` —— 「长得一样」但**结构上不可能中招**

它的 `SKIP_DIRS` 长得极像 mapgen：

```python
SKIP_DIRS = ("/target", "/node_modules", "/.git", "/.worktrees", "/target-metadata")
...
dn[:] = [d for d in dn if d not in SKIP_DIRS]
```

但**每一项都以 `/` 开头**，而 `os.walk` 给的 `d` 永远是不带分隔符的裸目录名
⇒ `d not in SKIP_DIRS` **恒为真** ⇒ 这道剪枝对裸名目录**是空操作**。
真正起作用的是下一行 `if any(s in dp for s in SKIP_DIRS)`（整条路径子串匹配）。

它**另有一份**含 `"build"` 的名单 `SKIP_BASENAMES`，但那一份**只用于「该目录
是否有资格被当成孤儿模块上报」，不是文件收集的剪枝** —— 方向恰好相反：它是在
**防误报**（把 `build/` 从 ORPHAN_MODULE 候选里豁免掉），不是在藏文件。
⚠️ 反向的小盲区（**不在本次范围，未改**）：若 `build/` 真成了孤儿模块，它不会被报。

```console
$ # 用它自己的 ROOTS 跑 collect_files
total .rs files indexed: 2730
  SEEN   neotrix-core/src/l5_cognition/nt_mind/mind_modules/build/gasp.rs
  SEEN   neotrix-core/src/l5_cognition/nt_mind/mind_modules/build/build_runner.rs
  SEEN   neotrix-core/src/l2_perception/nt_world/asset_map/models/mod.rs
  '_GaspIdentity' seen in consumer index: True
  '_GaspIdentity' called: False        # 只被自己文件引用 ⇒ 属该门正常的「零生产消费者」
```

### 2.2 `nt_scan_surface.py` —— 根本不做目录遍历

```console
$ python3 -c "... 检查源码里有没有遍历 API ..."
  source contains 'os.walk'   : False
  source contains 'rglob'     : False
  source contains 'glob('     : False
  source contains 'listdir'   : False
  source contains 'scandir'   : False
```

它的 `PROSE_PATHS` / `KNOWN_ROOTS` 管的是「**文本里长得像路径的字符串**」，
与「哪些源码文件要扫」无关。实测把 build/models 的路径塞进 fixture：

```console
$ python3 plugins/scripts/ops/nt_scan_surface.py --decl /tmp/ss_decl.py
scan-surface: 现存  3 / 缺失  0 / 待确认  0  [OK]
    ✅ neotrix-core/src/l2_perception/nt_world/asset_map/models
    ✅ neotrix-core/src/l5_cognition/nt_mind/mind_modules/build
    ✅ neotrix-core/src/l5_cognition/nt_mind/mind_modules/build/gasp.rs
rc=0
```

---

## 3. `nt_dead_flag.py` —— **是盲的，但规定药方实测为负** ⇒ 升级上报，本窗不改

它是**真同型**：`os.walk` 裸名剪枝，三个阶段共用 `iter_rs_files`，**没有兜底**。
`models` 在名单里 ⇒ `asset_map/models/mod.rs` 对它完全隐形。

### 3.1 实测：盲的代价

| 口径 | 剪掉 `models`（现状） | 放开 `models` |
|---|---|---|
| bool 候选字段 | 1532 | 1697（+156） |
| numeric 候选字段 | 1068 | 2040（+854） |
| 落在**已跟踪**仓库根下的新增可见项 | — | **1**（`pub self_signed: bool`） |

而这 1 个字段**本来就是活的**（同名读点 2 处）⇒ **当前漏报为 0**。

### 3.2 ⛔ 实测：照搬 mapgen 的软跳过会**把门弄红**

`nt_dead_flag` 的 `--root` 默认是**仓库根**，于是它会走进
`huggingface-candle/` —— 那是**未跟踪、被 gitignore 的 vendored 依赖树**
（`.gitignore:125:/huggingface-candle/`）：

```console
$ git ls-files huggingface-candle | wc -l        -> 0
$ git check-ignore -v huggingface-candle/.../models/mod.rs
.gitignore:125:/huggingface-candle/…
$ ls huggingface-candle/candle-transformers/src/models/*.rs | wc -l  -> 125
```

`models` 这一项**目前正是在挡这棵树**（顺带也挡住了根目录的 `models/` 权重目录；
后者有 0 个 .rs，对本门无影响）。放开的实测后果：

| 口径 | 数值 |
|---|---|
| 新出现的零读点条目 | bool **+34** / numeric **+182** |
| 其中位于**未跟踪 vendored 根**下 | **34/34** · **180/182** |
| 名字**不在** 677 条 baseline 里 ⇒ `--strict` 会报「新增」并**返回 1** | bool **20** / numeric **78** = **98** |
| 位于**已跟踪**根下的 | **0** / **2**（`max_new_tokens`、`num_heads`，且是三方读点污染出的算术变化，非信号） |

**⇒ 为回收 1 个「本来就活着」的字段，代价是 98 条来自未跟踪依赖的假「新增」，
让 `--strict` 由绿转红。** 药方在本门上是**净负**。

### 3.3 正确的修法（**建议，本窗不做 —— 超出「最小改动」范围，需裁决**）

本门真正的缺陷不是那一个 `models`，而是**它对未跟踪 vendored 根没有任何过滤**：
今天就已经在扫 `huggingface-candle` 的 431 个 .rs 和 `rust-ml-linfa` 的 198 个 .rs
（合计 629 / 3408 ≈ 18%）。先把这 629 个排除，软跳过才变成净正。
⛔ 这一步会大幅缩小清单并使 677 条 baseline 过期 —— **属于「要不要改门口径」的裁决，
不是可以顺手带过的清理**，故本窗只记录、不执行。

---

## 4. `nt_docclaims.py` —— 真同型，**已修**

### 4.1 盲的证据（端到端，非模块探针）

```console
$ find neotrix-core/src/l5_cognition/nt_mind/mind_modules -name '*.rs' | wc -l   -> 24
$ # A) 只给目录（build/ 被剪掉）
$ python3 plugins/scripts/ops/nt_docclaims.py --json --no-call-sites <mind_modules>
    rc=0   files_scanned = 21   doc_blocks = 272   findings under build/ = 0
$ # B) 同一棵树 + 3 个 build/*.rs 当显式文件根
$ #    （iter_source_files 的 is_file() 分支在 SKIP_DIRS 检查**之前**yield）
$ python3 plugins/scripts/ops/nt_docclaims.py --json --no-call-sites <mind_modules> <...>/build/gasp.rs <...>/build/build_runner.rs <...>/build/mod.rs
    rc=0   files_scanned = 24   doc_blocks = 300   findings under build/ = 6
```

⇒ **静默少扫 3 个文件 / 28 个文档块 / 6 条 finding，而退出码是 0** ——
「绿 ≠ 有效」（LESSONS-2026-10-07 L8）。

### 4.2 改法（沿用本文件既有风格与自有扩展名集 `SOURCE_SUFFIXES`）

- `SKIP_DIRS` 拆成 `HARD_SKIP_DIRS`（worktrees/产物/依赖，任何情况不进）与
  `SOFT_SKIP_DIRS = {"build"}`；
- 新增 `_dir_has_source()`：目录**直接**含 `SOURCE_SUFFIXES` 文件 ⇒ 不是生成物；
  `OSError` ⇒ 返回 True（读不了就保守收录）；
- `iter_source_files()` 里 `rglob` 无法剪枝，故改为**按文件判定父目录**。

### 4.3 前后行为 + 证据

| 口径 | 修前 | 修后 |
|---|---|---|
| 默认全量 `files_scanned` | 2695 | **2698**（+3） |
| 默认全量 `doc_blocks` | 31913 | **31941**（+28） |
| 默认全量 `error` / `warn` | 8 / 0 | **8 / 0**（无新增判错） |
| 默认全量 `info` / `skip` | 1383 / 3244 | 1387 / 3246（+4 / +2） |
| 退出码 | 1（8 个既有 error） | **1（未变）** |

新进入统计的 6 条（此前**从未**被看见）：

```
[info] absolute_qualifier  …/mind_modules/build/gasp.rs:3, :4, :81, :121
[skip] declared_gap        …/mind_modules/build/gasp.rs:36, :37
```

**为什么这一门可以照搬、而 §3 那一门不能**：它的 `DEFAULT_ROOTS` 是
`neotrix-core/src` + `crates/*/src` ⇒ **从不遍历仓库根** ⇒
`huggingface-candle/`（200 个 .rs/.ts）根本不在扫描面内。软跳过在此**无副作用**。

### 4.4 门的自检状态

| 门 | 状态 | 说明 |
|---|---|---|
| `nt_docclaims.py --self-test` | ✅ **37/37 PASS，rc=0** | 含变异注入（D1/D2/D3 改坏一侧必须翻红、改回必须变绿）与 8 条反误报断言 |
| `nt_docclaims.py`（默认全量） | ⚠️ **rc=1，error=8** | **改前就是 8，改后仍是 8** —— 既有状态，非本次引入 |
| `nt_scan_surface.py --self` | ⚠️ **rc=1，7 MISSING** | 既有状态（`src-tauri/*`、`thirdparty`、`tests`、`neobot-desktop` 已消失），**与本次无关，未改** |
| `nt_dead_flag.py` 整跑 | ⏳ **未完成** | `main()` 对每个零读点字段重走全树（`locate_macro_arg_reads`），实测 >3 min 未结束 ⇒ 改用其自身单趟原语 `scan_once()` 出证（§3），结论不依赖整跑 |
| `nt_security_wiring.py` | 未跑 `--strict` | 本窗**未改**该脚本，无需跑 |

---

## 5. 顺带发现（**不在本次范围，未改，仅记录**）

`668cd15b8` 的软跳过一共新下探 4 个目录，其中 **2 个在未跟踪的 `huggingface-candle/` 里**：

```
huggingface-candle/candle-pyo3/py_src/candle/models            ->   2 个源文件
huggingface-candle/candle-transformers/src/models              -> 201 个源文件
neotrix-core/src/l2_perception/nt_world/asset_map/models       ->   1 个源文件   ← 目标
neotrix-core/src/l5_cognition/nt_mind/mind_modules/build       ->   3 个源文件   ← 目标
```

即 **207 个「回收」里 203 个（98%）是未跟踪的三方代码**。落到
`CODE-TOPOLOGY.md` 上：`huggingface-candle` 提及数 **33 → 77（本次 +45）**。
⛔ **归因要准确**：33 条**在 `668cd15b8` 之前就已存在**（`candle-core` 等不在
`build`/`models` 下的目录早被收录），该提交只是**把污染扩进了 `models/` 子目录**，
没有制造这个问题。是否把未跟踪 vendored 根整体挡在 codemap 之外，是独立决策。

---

## 6. 沉淀

- **按名字的启发式不能当事实**；但**也不能一见同名就照抄修法** ——
  §3 与 §4 的名单长得几乎一样，结论却相反（净负 vs 净正）。
- **改判据前先量副作用**：§3 若照搬，会用 98 条假「新增」换 1 个活字段。
- **门可以「绿着漏」**：`nt_docclaims` 少扫 3 个文件、6 条 finding，`rc` 仍为 0。
- **否定结论也要落纸**：§2 两次「不必改」的证据，比一次改动更省下一个 agent 的时间。
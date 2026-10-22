# GATE-RED-SET-A — 5 道「当前是红的门」逐条裁决（2026-10-22）

> 范围：`plugins/scripts/ops/nt_gate_ledger_gate.py` 对账表里 21 道「登记了但没人跑」的门，
> 主代理逐条跑 `--strict` 后判定其中 5 道当前为红。本文件对这 5 道做**逐条分类 + 处置 + 复跑取证**。
>
> 分类口径：
> - **A 类（快照/口径漂移）**：判据本身没错，是基线/快照/锚点过期 ⇒ 本轮**修掉**（只动基线、快照、判据取数口径，不动产品语义）。
> - **B 类（真缺陷）**：判据抓到了产品代码的真实问题 ⇒ 要改产品代码，但产品代码在他窗在途 ⇒ **不动手**，只留 file:line 与修法。
> - **C 类（需裁决）**：判据口径本身有争议 ⇒ **不动**，写清争议点与两个选项。
>
> 本轮**没有**为了让门变绿而放宽任何判据：改的都是「快照过期」或「判据锚点指错」，
> 每处都配了变异证据（摘掉修复即回红）。凡涉及产品语义的一律只记录不动手。

## 结论速览

| 门 | 红点 | 分类 | 处置 | 处置后 `--strict` |
|---|---|---|---|---|
| `check-plugin-manifest.sh` | C5：manifest `count_top_level` 74→实测 75；`gate_count` 70→实测 73 | **A** | 改 `config/plugin-manifest.toml` 两处快照 | **rc=0** |
| `check-dead-config-flag.sh` | 6 条「基线外新增」 | **A**（4 条是扫描面污染）+ **A**（2 条按既有盲区记账） | 改 `plugins/scripts/ops/nt_dead_flag.py` 的 `SKIP_DIRS`；改 `plugins/scripts/dead-flag-baseline.txt` 记 2 条 | **rc=0** |
| `check-fake-signal.sh` | 3 条 R4 新发现（`dns_ok`/`http_ok`/`fofa_ok`） | **C**（且红点由他窗在途改动触发） | 不动。裁决点写在下文 | rc=1（他窗在途） |
| `check-arch-rules.sh` | R2：权威门 5 个层名在 Rust `REAL_DIRS` 里查不到 | **A** | 改 `plugins/scripts/check-arch-rules.sh`：判据锚点改为**发现**真源 | **rc=0** |
| `check-crystal-plugins.sh` | G1 内核回指 `plugins::`；G3 `nt_data_cell` 缺兼容路径 | **B** | 不动产品代码 | rc=1（B 类待修） |

---

## 1. `plugins/scripts/check-plugin-manifest.sh` — A 类（快照漂移）

### 门在判什么

`plugins/scripts/ops/check_plugin_manifest.py` 的 C5 判据：`config/plugin-manifest.toml` 里
`count_*` 快照必须与磁盘实测一致（`COUNT_SPECS`，5 个族/键）。

### 红点与真实原因

```
C5: crystal_kernel_plugins.count_top_level 快照漂移 → manifest 写 74，实测 75
C5: scripts.gate_count 快照漂移 → manifest 写 70，实测 73
```

判据没错，是**快照过期**：manifest 的两条实测值停在 2026-10-21，之后仓里正常新增了
1 个晶体插件（`plugins/nt_pet_presence.rs`，提交 `ded14f212` 之后的插件面）与
3 道新门（`check-isolated-verify.sh` / `check-commit-attribution.sh` / clippy 棘轮门，
均在 2026-10-21 提交）。

独立复算（与门同口径）：

```
$ ls plugins/scripts/check-*.sh | wc -l                                    → 73
$ ls .../nt_crystal_core/plugins/*.rs | grep -v '/mod.rs$' | wc -l         → 75
$ ls .../nt_crystal_core/plugins/modules/*.rs | grep -v '/mod.rs$' | wc -l → 6   （与 manifest 一致）
```

### 我做了什么

只改快照文件 `config/plugin-manifest.toml`（产品语义零改动）：

- `config/plugin-manifest.toml:27` —— `count_top_level = 74` → `75`，并把日期游标推进到 2026-10-22。
- `config/plugin-manifest.toml:119` —— `gate_count = 70` → `73`，同样推进日期游标。

`generated = "2026-10-13"` 未动（无门消费该字段，改它属超范围）。

### 复跑与变异证据

```
$ bash plugins/scripts/check-plugin-manifest.sh --strict
  ok count crystal_kernel_plugins.count_top_level = 75
  ok count crystal_kernel_plugins.count_modules = 6
  ok count opencode_agents.count = 4
  ok count skills.count = 71
  ok count scripts.gate_count = 73
check-plugin-manifest: PASS 0 finding (checked 31 records)
RC=0
```

变异（把 `gate_count` 改回 70 ⇒ 必须回红；改完立即还原并校验）：

```
变异后： C5: scripts.gate_count 快照漂移 → manifest 写 70，实测 73     RC=1
还原后： PASS 0 finding                                                  RC=0
还原校验：git diff 仅 2 行（上面那两处）
```

门自带自证也过（证明判据仍能红）：

```
$ bash plugins/scripts/check-plugin-manifest.sh --selftest
夹具A/C2 判红、夹具B/C3 判红、夹具C/C4 判红、夹具D/C5 判红、夹具E/C6 判红
PASS：5 类违规均被判红 ⇒ 门可失败，可上线
```

### 剩下的缺口

- 快照是**点时值**，任何新增门/插件都会再次漂移。这不是缺陷，是该族的既定形态（manifest 里已有日期游标）。
- `skills.count = 71` 与 `opencode_agents.count = 4` 本轮未漂移，未动。

---

## 2. `plugins/scripts/check-dead-config-flag.sh` — A 类（扫描面污染 + 2 条既有债记账）

### 门在判什么

`plugins/scripts/ops/nt_dead_flag.py`：收集全仓 `pub <name>: bool` 字段，剥离注释与字符串后
按**声明所在文件**统计读点（`<接收者>.<name>` 的出现）；零读点 ⇒ 上报「疑似死开关」。
账本 `plugins/scripts/dead-flag-baseline.txt`（格式 `<字段名> | <分类>`，**按字段名索引**，
`load_baseline` 只取 `|` 前的名字）承载已裁决的存量；`--strict` 只拦账本外新增。

### 红点与真实原因

初始实测「新增 6」：

```
· 新增 docs/notes/absorption-desktop-pet-2026-10-21/harness/src/main.rs:33  pub c0
· 新增 docs/notes/absorption-desktop-pet-2026-10-21/harness/src/main.rs:38  pub c5
· 新增 neotrix-core/.../nt_game/nt_generator/mod.rs:127                  pub purity_passed
· 新增 neotrix-core/.../nt_crystal_core/nt_activation.rs:977              pub sealed
· 新增 neotrix-core/.../nt_io_neocodex/agent/nt_agent_types.rs:28         pub thinking_enabled
· 新增 docs/notes/absorption-ts-2026-10-21/w4-backup/nt_agent_types.rs:28 pub thinking_enabled
```

逐条查证后是**两种成因**：

**(a) 4 条是扫描面污染（不是债）** —— `docs/notes/` 是 gitignore 的本地笔记草稿树
（`.gitignore:23`；`git ls-files docs/notes/` 实测 0 条 ⇒ 全部未入库），他窗在里面放了
**产品文件的整树备份**（`absorption-ts-2026-10-21/w4-backup/nt_agent_types.rs` 等）。
后果正是本门 docstring 里已记的 `.backup/` 那条盲区：
备份副本与真身**同名同概念** ⇒ 触发「同名多声明 ⇒ 只认本文件读点」⇒
**真身的活字段被误判成死的**：`thinking_enabled` 的真读点在
`neotrix-core/src/l1_action/nt_io/nt_io_neocodex/agent/nt_agent_exec.rs:707`（`self.config.thinking_enabled = phi_avg > 0.3;`）
与 `:1362`（`thinking_budget: if self.config.thinking_enabled { Some(2048) } else { None }`），
只因副本存在而报死。`c0`/`c5` 同理（真身在 `l0_substrate/nt_core_consciousness_types.rs:16/21`
与 `l5_cognition/consciousness_core/core.rs:90/95`，各有本文件内读点；
隔离台的影子类型在 `docs/notes/.../harness/src/main.rs:33/38` 把同名声明数翻倍）。

**(b) 2 条是既有债**，性质不同，分别记账：

- `sealed`（`nt_activation.rs:977`，`NtSelfReport.sealed`）：全仓 3 处同名声明**是同一概念**
  「是否处于意识封存态」（`consciousness.rs:242` / `crystal_state.rs:119` / `nt_activation.rs:977`）。
  它的**真读点在声明文件之外**：`consciousness.rs:369` 写入（`sealed: cc.state.sealed`），
  **真的被消费**在 `neotrix-core/src/bin/nt_train_export.rs:275`（`"sealed": r.sealed`，进 heartbeat 的 JSON 输出）。
  ⇒ 这是本门 docstring 记的**盲区②**（同名同概念 ⇒ 只认本文件读点 ⇒ 假阳性），
    本仓账本里已有该类目的先例（`measured | same-concept-sibling-read`）。
- `purity_passed`（`nt_generator/mod.rs:127`，`GenerationReport.purity_passed`）：写点 `:141`
  （`purity_passed: game.purity.passed()`）值是真的，Rust 侧零读点（字段名全仓唯一 ⇒ 跨文件读点已计入 ⇒ 确为 0）。

### 我做了什么

**改 1：扫描面（判据语义未动，只把非源码移出扫描面）**
`plugins/scripts/ops/nt_dead_flag.py:51-77` —— `SKIP_DIRS` 增 `"notes"`，
并把理由写进代码注释（与 2026-10-19 处理 `.backup/` 同类同治）。
只排 `notes` 这一个**目录名**（实测全仓仅 `docs/notes` 一处叫 notes，见 `find . -type d -name notes`），
**不扩大到 `docs/` 整体**；`docs/other/` 之类目录照扫。

**改 2：账本记 2 条**
`plugins/scripts/dead-flag-baseline.txt` 末尾新增一段带裁决依据的登记块（账本 695 → 697）：

- `sealed | same-concept-sibling-read` —— 依据：真读点 `nt_train_export.rs:275`。
- `purity_passed | behavioral` —— 依据：结果 DTO 布尔量，与既有先例 `passed` / `success` / `ok` / `done` 同类
  （`serde-mirror` 在本仓一贯用于**配置数值旋钮**，不是结果维度）。
  **登记块里明写了未闭合的部分**：`GenerationReport` 这个 DTO 目前**没有生产消费方**
  （唯一引用是单测 `nt_generator/mod.rs:196`；真正对外的 MCP 面
  `nt_game/mcp.rs:463-491` 的 `game_generate` 出的是 `game.purity.to_json()`，不含 `purity_passed`），
  产品侧二选一：接进 MCP 输出，或删掉这个未接线的 DTO。**记账 ≠ 还债。**

### 复跑与变异证据

```
$ bash plugins/scripts/check-dead-config-flag.sh --strict
dead-flag[bool] 字段 1606 个；零读点 536 个（…）；基线已裁决 697；新增 0
RC=0
```

变异证据（在 `/tmp` 的隔离临时根上做，不碰工作树）：

```
变异A：临时根里一个真死字段（不在 notes 下）      → 新增 1，RC=1   （判据仍会咬人）
变异B：同一字段名进账本                          → 新增 0，RC=0   （账本机制仍生效）
变异C：同款死字段放 docs/notes/ 与 docs/other/   → 只报 docs/other 那条（作用域修复精确到位）
```

仓库自带的探针（门登记表指定）也过：

```
$ bash plugins/scripts/probes/check-dead-config-flag.sh
PASS: 门指名报出 neotrix-core/src/l6_meta/nt_probe_deadflag.rs
```

门自带 selftest：`L1 smoke / L2 semantic / L3 corpus / L4 macro-index` 四段全过（rc=0）。

### 剩下的缺口

- `purity_passed` 的 DTO 未接线这件事**仍然开着**（记账不等于还债），需产品侧裁决。
- `docs/notes/` 是 gitignore 目录 ⇒ 本轮扫描面修正对**干净检出**同样有效（那里本来就没有该目录），
  对共享工作树则是必需（否则他窗随手放个备份就让门恒红）。

---

## 3. `plugins/scripts/check-fake-signal.sh` — C 类（需裁决），且红点由他窗在途改动触发

### 门在判什么

`plugins/scripts/check-fake-signal.sh` 的 R4 判据：对名字像「测量/节律」的布尔字段
（`MEAS = _((ok|stall|cadence|drift|lag|skew|healthy))$`），若该字段的**赋值右值全是布尔字面量**
⇒ 判「本仓无对应测量变量 ⇒ 该维度是恒定假信号」。存量走账本 `plugins/scripts/fake-signal-baseline.txt`
（键 = `<路径>\t<RULE>\t<内容锚点>`，不含行号），`--strict` 只挡账本外新增。

### 红点与真实原因

```
NEW findings: 3
  + neotrix-core/src/l2_perception/nt_world/osint/mod.rs  R4  fn fmt :: pub dns_ok: bool,
  + neotrix-core/src/l2_perception/nt_world/osint/mod.rs  R4  fn fmt :: pub http_ok: bool,
  + neotrix-core/src/l2_perception/nt_world/osint/mod.rs  R4  fn fmt :: pub fofa_ok: bool,
```

**这三个字段不是假信号**：`doctor_osint`（`osint/mod.rs:1212`）里它们由真实探测驱动 ——
`if dns_router.probe_and_select(&target, &client).await.is_ok() { dns_ok = true }`（当前工作树版），
值会随探测结果变。而且它在 `Display` 里被读（`:1153/:1159/:1165`）。

**红点的真正触发源是他窗在途的改动**。隔离复现（同一份门脚本 + 同一份账本，只换 `osint/mod.rs` 的版本）：

```
变体 1：HEAD 版 osint/mod.rs（干净检出）  → fake-signal findings: 0   RC=0
变体 2：他窗在途的工作树版 osint/mod.rs  → fake-signal findings: 3   RC=1
```

机制：HEAD 里赋值与 `if` 同行 —— `...is_ok() { dns_ok = true }` ⇒ R4 取右值得到 `"true }"`
⇒ 不在字面量表里 ⇒ 判「有真实测量」⇒ 不报。他窗把花括号展开成三行后，
右值变成 `"true"` ⇒ 判「只有字面量」⇒ 报。

**合成探针证明这是判据对格式敏感、与语义无关**（同一门、同一字段名、语义完全相同）：

```
探针 A（三行写法）：findings 1   + probe.rs  R4  pub probe_ok: bool,      ← 报
探针 B（同行写法）：findings 0   PASS: 0 new finding(s)                  ← 不报
```

同一探针里 R1 **两条写法都不报** ⇒ **R1 与 R4 对同一个字段口径不一致**：
R1 有「字段被赋过 ≥2 种布尔字面量 ⇒ 它是可正可负的状态 ⇒ 不是恒定结论」的豁免（第八轮修正），
R4 没有。仓里已有这条不一致被「记账接受」的先例：
`plugins/scripts/fake-signal-baseline.txt` 里 `provider_swap.rs` 的 `is_healthy` **只有 R4 记录、没有 R1 记录**。

### 争议点与两个选项（不裁决，不动手）

争议：**R4 是否该豁免「赋值是布尔字面量、但赋值被真实测量守卫」的字段？**

- **选项 A（推荐）：R4 补上守卫感知** —— 若该字段的某次字面量赋值处在
  一个**含真实测量表达式**（调用/比较/await）的 `if`/`while` 守卫之下 ⇒ 它的值由测量决定 ⇒ 不是恒定假信号 ⇒ 豁免。
  - 好处：R4 与 R1 口径一致；`dns_ok` 这类「真探测 + 字面量赋值」的字段不再被误伤；
    现有账本条目不受影响（`is_healthy` 的赋值**无守卫**，仍会报 ⇒ 账本不用动）。
  - 代价：判据变复杂（本门是纯行级掩码扫描，没有块结构 ⇒ 守卫判定只能是启发式），
    且有「制造假阴性」的风险（守卫条件本身若是常量 ⇒ 仍应报）。
  - 需要配 selftest + 变异证据（合成「守卫里是常量」的字段必须仍被报）。
- **选项 B：维持现状，把这 3 条按「他窗在途改动」处理** —— 等他窗那笔重构落地后，
  若代码形态变回同行写法则自动转绿；若保持三行写法，则该字段仍会被报，
  此时按 R1 的口径把「可正可负的状态」也写进 R4 的豁免（会让 `is_healthy` 那条账本失效，需要同步下调账本）。

本轮**不做任何选择**：两个选项都要改判据或账本语义，属于「把裁判改绿」范畴，按纪律归 C 类上报。

### 剩下的缺口

- 该门当前在共享工作树上会红，**但干净检出（HEAD）是绿的** ⇒ 接 CI 腿时 CI 侧不受影响；
  若主代理在共享工作树上复跑仍见红，那是预期的他窗在途噪声。
- 判据对**格式**敏感的缺陷仍在（换行即改判），下次同样的重构会再触发一次。

---

## 4. `plugins/scripts/check-arch-rules.sh` — A 类（判据锚点指错）

### 门在判什么

三条判据：① 规则源 `.neotrix/arch-rules.tsv` 可读非空；② 每条规则三字段齐全（可证伪/有消费者/id 唯一）；
③ 规则与豁免基线 `.neotrix/arch-rules-baseline.txt` **双向**一致；
外加判据⑥「R2：层名只定义一次」—— 权威层序表（`check-layer-deps.sh` 的 `check_layer` 行）里的层名
必须都能在 Rust 的 `ArchLayer::REAL_DIRS` 真源里找到。

### 红点与真实原因

```
FAIL: 权威门声明的层在 Rust REAL_DIRS 里查不到（R2：层名必须只定义一次）:
    l1_action  l2_perception  l3_embodiment  l4_emotion  l5_cognition
```

判据本身没错，**是判据的锚点指错了文件**：门把「Rust 侧真源」硬编码成
`neotrix-core/src/l6_meta/nt_core_self_review/nt_review_types.rs`，但提交 `ee33dac94`
（"层目录名真源下沉到 L0"）已把 `REAL_DIRS` 搬到 `neotrix-core/src/l0_substrate/nt_core_layer.rs:42`，
老文件只剩一行 `pub use` 转发 ⇒ 正则命中 0 条 ⇒ 5 个层名全报「查不到」。
这与门脚本自己在 `:147-150` 记的教训完全同型（"初版指错导致 R2 判据永久判红"）—— 只是这次又搬了一次家。

### 我做了什么

`plugins/scripts/check-arch-rules.sh:146-169` —— 把硬编码路径改成**发现**：

- 全仓找 `REAL_DIRS[[:space:]]*:`（清单**定义处**）的文件，取层名命中数最多的那个；
- 找不到或层名不足 5 个 ⇒ **判红**（判据失效必须显红，不许静默通过）。
- 另加排除：第三份清单判据的排除名单里加上本次发现到的真源（真源若搬回被扫目录，它自己当然含全部层名）。

踩过的坑也写进注释：**不能只按「层名命中最多」选** ——
`nt_core_arch_fitness.rs` 这类**消费者**也会写出 7 个层名（实测 9 处），
取最多会挑中消费者（它的层名子集与真源不同，实测漏 `l4_emotion` ⇒ 判据给出假结论）。
所以判别式必须是「`REAL_DIRS` 后跟冒号」= 定义处。

### 复跑与变异证据

```
$ bash plugins/scripts/check-arch-rules.sh --strict
ok: 规则源 .neotrix/arch-rules.tsv 有 4 条规则
ok: 每条规则的 falsifiable_by / serves 均非空
ok: 规则 id 唯一
ok: 规则与基线双向一致
ok: 每条规则 id 在 neotrix-core/src/l6_meta/coordination/nt_arch_rules.rs 中有实现引用
ok: 权威层序表的 5 个层名全部见于 Rust REAL_DIRS（基座 l0_substrate 无需禁层，权威门不声明它）
ok: 无第三份层名清单（唯一真源 ArchLayer::REAL_DIRS）
ok: 已知违反项清单有 6 条
PASS: 架构规则注册表一致（开集 + 三条准入 + 双向基线）
RC=0
```

变异（三个探针都必须回红；探针用 `/tmp` 副本或临时文件，**用后即撤**）：

```
变异1：把真源发现式改坏（模拟真源再搬家）   → FAIL: 找不到层名清单真源…    RC=1
变异2：权威层序表缺 l5_cognition           → FAIL: l5_cognitionX 查不到    RC=1
变异3：自审目录里塞一个含 3 个层名的文件     → FAIL: 发现第三份层名清单      RC=1
撤除探针后复跑                             → PASS                          RC=0
```

仓库自带探针（门登记表指定）也过：

```
$ bash plugins/scripts/probes/check-arch-rules.sh
PROBE-OK: check-arch-rules(空 falsifiable_by) 注入违规后 exit=1（正确变红）
PROBE-OK: check-arch-rules(基线腐化) 注入违规后 exit=1（正确变红）
PROBE-OK: check-arch-rules(第三份层名清单) 注入违规后 exit=1（正确变红）
PROBE-OK: 清理后门恢复绿（探针可复现且非破坏性）
```

格式债未增加：`shfmt -l -i 2 -ci`（本门口径）下该文件**改前改后都在冻结基线里**
（`plugins/scripts/shfmt-baseline.txt:4`），`check-shfmt.sh` 实测「分叉文件 84（基线 84）｜新增 0」。

### 剩下的缺口

- 门脚本里 `neotrix-core/src/l6_meta/coordination/nt_arch_rules.rs:85` 的文档注释仍写着旧路径
  `crate::l6_meta::nt_core_self_review::nt_review_types::ArchLayer::REAL_DIRS`（真源已搬到 L0）。
  这是**产品代码里的过期指针**，本轮不动（见 §5 纪律），请主代理或对应窗口顺手更正。
- 判据⑥的「第三份清单」扫描范围仍只覆盖 `neotrix-core/src/l6_meta/nt_core_self_review/`
  （真源现在在 L0，所以没被扫到）。本轮未扩大范围（扩大范围属改判据口径，需另议）。

---

## 5. `plugins/scripts/check-crystal-plugins.sh` — B 类（真缺陷，改产品代码）

### 门在判什么

内核/插件边界三门（`ROOT = neotrix-core/src/l5_cognition/nt_crystal_core`）：

- **G1**：顶层内核文件（`$ROOT/*.rs`，不含 `mod.rs`）不得出现 `plugins::` 字面量（内核回指插件 ⇒ 破坏方向律）。
- **G2**：`plugins/` 下每个 `.rs` 必须在 `plugins/mod.rs` 里声明。
- **G3**：顶层 `mod.rs` 必须保留全部旧模块路径（`pub use plugins::{…}` 兼容层），且不得残留已搬迁模块的 `pub mod`。

门的定位（脚本头注）：内核 = 有生产构造/调用点或被内核使用（顶层保留）；插件 = 两者皆无。
方向律：内核禁引 `plugins::`，插件可引内核。

### 红点与真实原因

```
VIOLATION(G1): neotrix-core/src/l5_cognition/nt_crystal_core/engine.rs
  8:use super::plugins::nt_ingestion::IngestionEngine;
VIOLATION(G3): 'nt_data_cell' has no compat path left in
  neotrix-core/src/l5_cognition/nt_crystal_core/mod.rs (old paths must keep working)
```

**G1 —— 真缺陷（已入库，不是他窗未提交的东西）**
`neotrix-core/src/l5_cognition/nt_crystal_core/engine.rs:8` 用了 `super::plugins::nt_ingestion::IngestionEngine`。
该行由提交 `fe22e1119`（2026-10-21，"R3 能力带接线 —— 7 个零调用符号接进生产路径（含一处假接线修复）"）引入，
**已在 HEAD 里**（工作树同样如此）。
按门自己的定义，`nt_ingestion` 被内核使用 ⇒ 它**不该待在 `plugins/`**，应被**提升为内核**。
修法（产品代码，本轮不动）：
1. `plugins/nt_ingestion.rs` → `nt_crystal_core/nt_ingestion.rs`（移出插件位）；
2. 顶层 `mod.rs` 增 `pub mod nt_ingestion;` 并把符号级 re-export 从 `pub use plugins::nt_ingestion::{…}`
   改为 `pub use nt_ingestion::{…}`；
3. `plugins/mod.rs` 去掉 `pub mod nt_ingestion;`；
4. `engine.rs:8` 改成 `use super::nt_ingestion::IngestionEngine;`。
兼容层仍需保留 `nt_crystal_core::nt_ingestion` 旧路径（顶层 `pub use plugins::{…}` 块里已有 `nt_ingestion`，
改成 `pub use nt_ingestion;` 后 G3 仍过，因为 G3 判的是「顶层 mod.rs 里能搜到该名字」）。

**G3 —— 真缺陷（已入库）**
`nt_data_cell` 插件由提交 `ded14f212`（2026-10-20）加入 `plugins/`，
`plugins/mod.rs` 已声明（HEAD 第 84 行），但**顶层 `nt_crystal_core/mod.rs` 至今没有它的兼容路径**
⇒ 旧路径 `nt_crystal_core::nt_data_cell` 不存在 ⇒ G3 红。
实测「哪些插件名在顶层 mod.rs 里完全没出现」：**只有 `nt_data_cell` 一个**
（其余 74 个插件都有提及）⇒ 是**单点遗漏**，不是判据过宽。
修法（产品代码，本轮不动）：在 `neotrix-core/src/l5_cognition/nt_crystal_core/mod.rs` 顶层的
`pub use plugins::{ … }` 块里加 `nt_data_cell,`（与 `nt_pet_presence` 等同款写法）。

### 为什么本轮不碰

- 两处修法都在 `neotrix-core/**`（产品代码）——本轮纪律明确不碰，且
  `neotrix-core/src/l5_cognition/nt_crystal_core/mod.rs` 与 `plugins/mod.rs` **当前是 dirty**
  （他窗在途：`nt_pet_presence` 的接线），`engine.rs` 虽是 clean 但同属他窗那条「R3 能力带接线」工作线。
- G3 的修法只有 1 行，但落点文件正被改 ⇒ 同文件并行改会让归属不可判定（AGENTS.md 硬规）。

### 复跑与变异证据（证明门仍然能红，且我确实定位对了修法）

```
$ bash plugins/scripts/check-crystal-plugins.sh --strict
VIOLATION(G1): .../nt_crystal_core/engine.rs
VIOLATION(G3): 'nt_data_cell' has no compat path left in .../nt_crystal_core/mod.rs
FAIL(strict): crystal kernel/plugin boundary violated (see above).
RC=1
```

门自带 selftest（三门都能判红）：`PASS(selftest): all three gates detect their synthetic violation. G1=1 G2=1 G3=1 rc=1`。

定位验证（临时给顶层 mod.rs 加一行兼容路径 ⇒ G3 应立即转绿；加完即撤，字节级还原已校验）：

```
加兼容行后：只剩 VIOLATION(G1)，G3 不再报
还原校验：git diff --stat 与加线前完全一致（5 insertions / 1 deletion，全是他窗的 nt_pet_presence 改动）
```

### 剩下的缺口

1. **G1**：需按上面 4 步把 `nt_ingestion` 提升为内核。涉及 `plugins/nt_ingestion.rs`（7.6 KB）、
   `nt_crystal_core/mod.rs`、`plugins/mod.rs`、`engine.rs` 四个文件（其中两个 dirty）。
2. **G3**：顶层 `mod.rs` 的 `pub use plugins::{…}` 块补 `nt_data_cell,`（1 行，同一 dirty 文件）。

---

## 附：本轮改动清单（全部只动门自身与其基线/快照）

| 文件 | 改了什么 | 类别 |
|---|---|---|
| `config/plugin-manifest.toml:27` | `count_top_level` 74 → 75（+ 日期游标） | A（快照漂移） |
| `config/plugin-manifest.toml:119` | `gate_count` 70 → 73（+ 日期游标） | A（快照漂移） |
| `plugins/scripts/ops/nt_dead_flag.py:51-77` | `SKIP_DIRS` 增 `"notes"`（gitignore 的笔记/备份树，非源码） | A（扫描面污染） |
| `plugins/scripts/dead-flag-baseline.txt`（末段） | 记 2 条：`sealed \| same-concept-sibling-read`、`purity_passed \| behavioral`，各带裁决依据 | A（既有盲区记账） |
| `plugins/scripts/check-arch-rules.sh:146-169` | 判据⑥的 Rust 真源锚点由硬编码路径改为**发现**（定义处 = `REAL_DIRS` 后跟冒号）；第三份清单排除名单加真源 | A（锚点指错） |

未动（按纪律）：`neotrix-core/**`、`crates/**`、`plugins/scripts/gate-registry.tsv`、
`.github/workflows/ci.yml`、`plugins/scripts/ops/gate-ci-exemptions.tsv`、`TODO.yml`；
未做 git add / commit / stash / checkout；未跑 cargo 全量构建。

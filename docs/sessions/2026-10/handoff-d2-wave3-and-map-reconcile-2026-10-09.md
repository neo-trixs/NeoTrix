# handoff — D2 Wave-3 + map-reconcile 修复（2026-10-09 收工）

> 本窗口负责：**D2 Wave-3 逐项裁决** 与 **`check-gate-satisfiable.sh` 未开工**。
> 用户已授权统一收口全部交接；本文档只覆盖本窗口**实际改过**的东西，其余见
> `docs/architecture/FOLLOWUP-TASKS-2026-10-09.md`（统一总账）。

## 1. 本窗口 4 个提交（均已 `git merge-base --is-ancestor HEAD` 核实）

| commit | 内容 |
|---|---|
| `cbc378db` | `always_on` 间隔接回配置 + 删硬编码常量 |
| `e1b9d9a7` | 4 个未接线字段就地标注证据（零删除） |
| `d144b0d2` | `human_oversight` 节点 C2→C1，去虚假 `wiring_evidence` |
| `0cef5427` | `map-reconcile` 加 `needs:` 前置谓词 |

## 2. 三个「先证伪直觉、再动代码」的实例

### 2.1 `always_on_interval_secs` —— 裁决器说 `spec`，真相比「未接线」更糟

裁决器把它判为「有 `handle_always_on` 但字段零读点」。**去 spawn 点看**：

```
run.rs:989  spawn_handler!(ALWAYS_ON_INTERVAL_SECS, "always_on", |h| h.handle_always_on().await);
```

间隔是**硬编码常量** ⇒ 用户把配置改成 600，实际还是 120 秒跑。
`spawn_handler!` 的两条编译期校验（字段名去后缀 == handler 名 / body 里出现
`handle_<名>`）**都要求传字段路径**，字面量分支不做校验 ⇒
「名字对得上却没接上」能一路溜过去。

⛔ 顺带订正 `run.rs:833` 那句注释：它说的是「字段有读点（不是死配置）」，
**本例更隐蔽 —— 字段根本没有读点**。

修法：`spawn_handler!(cfg, always_on_interval_secs, …)` + 删常量（默认值 120
仍在 `BackgroundConfig::default()`，运行语义不变）。
裁决器实测 `spec → wire`，总计 **wire 29→30 / spec 7→6**。

### 2.2 `prediction_interval_secs` —— 是**被遮蔽**，不是「未实现」

真实读点是**另一个字段**：

```
run.rs:974  spawn_handler!(cfg, world_prediction_interval_secs, |h| h.handle_prediction().await);
```

### 2.3 `human_oversight` —— 依据是源码里已写好的指示，不是我的判断

`nt_governance/mod.rs:7-18` 明写「能力节点同步 C2→C1（去掉虚假 wiring_evidence）」，
而节点当时仍是 `c2integrationtest` + 一条指向**已删类型**的 `wiring_evidence`
⇒ 一个声称「有集成测试证据」的节点，唯一的测试 2026-10-07 就删了。

⛔ 刻意**没有**把那段说明塞回 `wiring_evidence`：该字段语义是
「这段能力由哪个 file:line 支撑」，放一句「它没有支撑」进去
= 让下一个读者以为它有。改记 `wiring_note`。

## 3. ⭐ 本窗口最有价值的一条：`needs:` 前置谓词

干净检出跑 `nt_map_reconcile.py` ⇒ `violated=1`，看起来是「地图过期」。
**实测回主树跑同一条命令 rc=0** ⇒ 断言是真的，不是假的。
rc=2 的真实含义是缺 `.project-map/edges-all.jsonl`，而 `.gitignore:341`
明确忽略 `.project-map/` ⇒ **该断言在干净检出里结构上不可能 PASS**。

**与 2026-10-07 那 3 条「报 PASS 却结构上不可能失败」同型，方向相反。**

⇒ 加 `needs:<路径>`；缺前置记 **SKIPPED**，⛔ **不是 HOLDS**，
汇总多打一列 `skipped=N`，退出码 **3**（除非 `--allow-skip`）。

证伪测试（防「skip 分支其实永远走不到」这种新写法）：

| 环境 | rc | 结论 |
|---|---|---|
| 主树（有 edge db） | 0 | holds=35 violated=0 skipped=0 |
| 干净检出（无） | 3 | holds=33 **skipped=2** violated=0 |
| `needs:` 指向不存在文件 | 3 | 同样 skipped=2 ⇒ skip 真被触发 |

⚠️ 补丁自身第一版有个 bug：`'' if row['missing'] is missing else '…NOT PRESENT'`
—— `is` 比的是列表对象，我每处都新建了列表 ⇒ **恒为 False** ⇒
前置**存在**时也误报 `NOT PRESENT`。已按空/非空改。
**教训：谓词类新代码，「存在/不存在」两态都要各跑一次。**

## 4. D2 Wave-3 剩余 5 项：⛔ **本节已被推翻，无需行动**

⚠️ **下面这段是错的，别照做。** 我原先写「接线哪一侧取决于哪个才是正确周期，
需逐个读 handler 签名」—— **根本不存在 handler 签名可读。**

### 实测（逐条 rg，不是推演）

| 字段 | `handle_<x>` 定义 | 读点 | config.rs 已有标注 | DEBT-LEDGER |
|---|---|---|---|---|
| `mine_interval_secs` | **不存在** | 无 | ✅ | ✅:256 |
| `thinking_interval_secs` | **不存在** | 无 | ✅ | ✅:256 |
| `geo_update_interval_hours` | **不存在** | 无 | ✅ | ✅:256 |
| `nt_world_crawl_interval_secs` | **不存在** | 无 | ✅ | ✅:256 |
| `panorama_interval_secs` | **不存在** | 无 | ✅ | ✅:256 |

### 我错在哪：误解了裁决器 `spec` 的语义

`nt_d2_adjudicate.py:176-178`：

```python
elif is_spec and is_interval:
    verdict = "spec"
    why = "interval 类 + 源码自带「不要删」维护指令 ⇒ 规格声明，删掉会抹掉意图"
```

`spec` 的意思是「**这是已登记的待实现规格，别删**」，
**不是**「handler 存在但没读这个字段」。我默认了后者，
于是给下一窗口留了一条**指向不存在代码的死路**。

⇒ 这 5 项的**正确状态就是现在这样**：config.rs 已带
「功能已**声明**但读者未实现。⛔ 不要删」标注，DEBT-LEDGER:256 已登记
numeric SPEC 组。**零行动。**

⭐ 元教训：`i-have-adhd` 那条规则问的是绝对条件，
而我连「绝对条件」是哪个都没查就动手了。
**接裁决器结论前，先读裁决器是怎么得出那个结论的。**

## 5. 干净检出全量门（HEAD，本窗口实测）

| 门 | rc | 结果 |
|---|---|---|
| `check-naming.sh` | 0 | 1612 = baseline（advisory，⛔ PASS ≠ 合规） |
| `check-layer-deps.sh --strict` | 0 | 12 known / **0 new** |
| `check-unwrap.sh --strict` | 0 | 513 = baseline，**0 NEW** |
| `check-truth-surface.sh --strict` | 0 | 28 baseline，offender 全 0 |
| `check-fake-signal.sh` | 0 | 17 = baseline |
| `check-feature-gates.sh --quick` | 0 | PASS |
| `nt_lock_audit.py` ×3 crate | — | 各 **0** |
| `nt-registry-determinism.sh` | 0 | 326 节点 / 43 边零丢失 |
| `nt_map_reconcile.py` | 3 | 35 asserts / 33 holds / **0 violated** / 2 skipped |

测试：neotrix lib **13698 passed**；neobot(wecom+gateway) **718**；bins **9**。

## 6. 未提交 / 未动的

- ⛔ **`check-gate-satisfiable.sh` 仍是 rc=124 超时，本窗口未开工**（见总账 P2-1）。
- ⛔ 继承代码 WIP 仍**未跟踪**，未验证未提交：
  `nt_source_score.rs` / `nt_core_search_miss.rs` / `commit_gate.rs` /
  `nt_quantum_register.rs` / `source_score.rs` / `nt_meta_integration.rs.disabled`。
- 共享主工作树当时被**另一窗口未跟踪**的 `nt_trade_kb/`（mtime 秒级）编译错误挡住
  ⇒ 本窗口所有验证都在隔离干净检出上做（只搬改动文件）。⚠️ 遇到该报错先看
  `git status --porcelain`，不要去「修」不属于自己的文件。
- ⚠️ 本窗口提交期间，另一窗口插入了 `6d561a97 feat(neobot-ui) UI 重写`。
  我的 4 个提交与它的先后已用 `merge-base --is-ancestor` 逐条核实。

## 7. 收工自查

- worktree：`wire` / `final` / `vtest` **全部 `git worktree remove` + `prune` 已收**。
  ⛔ 剩下 5 个 worktree 是**别的窗口的脏树**，按 R-DISK-5 不得手删。
- 本窗口 4 个提交全部落盘且是 HEAD 祖先；无遗留未提交改动。
- `docs/sessions/README.md` 索引：本文档尚未登记（下一窗口补，或你顺手加）。

---

# 第二段（同一窗口续做）：三项遗留收口

## §8 `check-gate-satisfiable.sh` rc=124 —— **已修**

先证伪「零输出 = 环境坏」：`--list`（不碰文件）正常 ⇒ 是中途被 SIGTERM。

三个独立缺陷：

1. **⛔ 最贵的一侧根本没有超时**（主因）。Q2 有 `timeout 120`，
   Q1 的探针是**裸 `eval`**，无上限。19 道 injectable 里含 cargo 探针
   （注释自记「check-test-baseline 单独跑 174s」）⇒ 累加必然超时。
2. **零输出是结构决定的**：所有 print 攒到循环**之后**才输出。
   ⇒ 加逐门**流式进度行**（被杀时唯一还在的证据）。
3. **⛔ 超时被当成「门坏了」的证据**：`timeout` 退出码 124 ≠ 门返回 1，
   但第一版都进 `ALWAYS_RED` ⇒ 跑得慢被当成门坏了，指控错对象。
   现在 `TIMED_OUT` 独立统计。

### ⛔ 副作用审计（先审再跑，R-SCAN-4）

逐个读 `scripts/probes/*.sh`：19 个 injectable 里 **12 个写 tracked 仓库文件**
（`ci.yml`/`AGENTS.md`/`docs/**`/`market.rs`/`nt_arch_rules.rs`…），
靠 `trap cleanup EXIT` 还原。

**实测信号边界**（喂真实信号，不推演）：

| 信号 | EXIT trap | 注入文件 |
|---|---|---|
| SIGTERM（`timeout` 默认） | **会跑** ✅ | 已还原 |
| SIGKILL | **不跑** ⛔ | **原地残留** |

⇒ 强制**干净树前置**（脏则 rc=4 拒绝）：脏树上中途被杀，
「他窗未提交改动」与「探针注入的假工件」事后无法区分。

### 全量实测（干净检出，外层 900s）

**3:22 跑完 rc=0**（修复前：无界 + 零输出 + rc=124）。
25 门 / 已登记 25 / 未登记 0 / opaque 8 / ⛔恒红 6 / ⏱超时 1 / 未获证 3。
⭐ 跑完 `git status --porcelain` = **0 行** ⇒ 17 个注入探针全部正确还原。

### 本次修的两个**自己的** bug

1. `for arg in "$@"` + `shift` 无效 —— `for` 进循环前已展开成固定列表，
   `--only X` 的 `X` 被当独立参数（实测 `unknown arg: X`, RC=2）⇒ 改 `while`。
2. 超时项同时进 `RED_LIST` 与 `TIMED_OUT` ⇒ 被打印在**「⛔ 恒红的门」标题下**，
   而那正是我要消除的错误指控；副作用是**计数 6 / 列表 7 行**自相矛盾。
   **是跑完全量核对「计数 vs 列表」才发现的，grep 抓不到。**

## §9 6 个继承 WIP 文件 —— **已收口进提交**

`69411618`，12 files / **3874 insertions**。它们**从未进过任何提交**，
且 **4 个 `mod.rs` 全是「已修改未提交」** ⇒ 新文件 + 声明是一体的，
一次 `git checkout -- <mod.rs>` 就让 3,000+ 行悬空（2026-09-28 事故同型）。

接手前核查：mtime 3–7h 前无人写 · 0 unwrap/panic · 0 unsafe ·
`cargo check` 0 error · **67 tests passed** · bin 真消费该模块（R-P79）。

两处改名（均因**从未提交过**，无前缀 = 新增违规）：
- `source_score.rs` → `nt_source_score.rs`
- `commit_gate.rs` → `nt_commit_gate.rs` ⛔ **这条是 pre-commit hook 抓到的** ——
  我那轮前缀自查脚本**只打印了 5 个文件里的 1 行**，其余 4 行没进视野。
  **一次失败的循环 = 没跑过的循环。** 牵出 3 个消费者一并更新。

`.disabled` 测试：补记禁用理由（实测 5 个 E0432，测的是 2026-09-28 改造前的老架构）。

## §10 干净检出全量终验（HEAD）

| 项 | 结果 |
|---|---|
| naming | 1612 = baseline（两改名抵消两新增） |
| layer-deps | 12 known / **0 new** |
| unwrap | 513 = baseline / **0 NEW** |
| truth-surface | 28 baseline，offender 全 0 |
| fake-signal | 17 = baseline / 0 new |
| feature-gates | PASS |
| lock-audit ×3 | 各 **0** |
| registry-determinism | 326 节点 / 43 边零丢失 |
| map-reconcile | 35 / 33 holds / **0 violated** / 2 skipped (rc=3) |
| **测试** | neotrix **13765**（较上轮 +67，正是新收编的测试）· neobot 718 |

## §11 本窗口犯的错（记账）

1. **zsh ≠ bash**：`bash scripts/$g`（`$g` 含 `--strict`）在 zsh 下
   **不做词分割** ⇒ 整串成一个不存在的路径 ⇒ rc=127。
   ⇒ 我差点把「3 道门 127」当成「门坏了」。与 §8 的 `shift` bug 同型：
   **shell 语义差异是我这轮的主要错误来源，两次都是「以为跑了其实没跑」。**
2. **裁决器结论不查来源**：§4 整节结论建立在误解 `spec` 语义之上，已在
   `e683d3aa` 推翻。**接工具结论前先读工具怎么得出结论的。**

## §12 收工自查

- 本窗口 worktree（`wire`/`final`/`vtest`/`gate`/`fin`）**全部 remove + prune**。
  ⛔ 剩下 3 个是别的窗口的树，按 R-DISK-5 不手删。
- 5 个提交全部是 HEAD 祖先（`merge-base --is-ancestor` 逐条核实）。

---

# 第三段（统一收口轮次之三：HEAD 修回可编译 + 收尾）

## 1. 本轮新增提交（均为 HEAD 祖先，已逐条 `merge-base` 核实）

| commit | 内容 |
|---|---|
| `856f5caf` | `ci.yml` 删 2 个引用已退役脚本的步骤 + 提交 `check-table-oracle.sh` |
| `6949198c` | 6 处 U+FFFD（7→1，剩 `App.tsx:163` 属他窗在写文件） |
| `b70d1da8` | Chrome CDP 端口动态分配（修「A 门测 B 门界面」元问题，端到端实跑 rc=0） |
| `efca517e` | 统一待办总账 §3.7（100 份 handoff 去重 → 27 项开放） |
| `16577d458` | 19 处 ALLOW 行号锚点改指稳定小节标题（交接说的「8 处、`l1_facade_meta.rs`」**全错**） |
| `70becbb83` | 4 个 neobot 节点 C2→C1（后证实 base 注册表是生成物，见下） |
| `0fdb47a60` | 5 处虚标改记 overlay（正确的持久层） |
| `5beeb8c66` | 记 U13 + JSON 序列化踩坑纪律 |
| `fe317ccf9` | feature-matrix 修两个盲区（不扫 tests/、正则不认 `#![cfg]`），4 个「死 feature」→ 真死 1 个 |
| `26ac601fe` | 移除死依赖 `anyhow`（**但误带入 2 个 `[[bin]]`，见 §2**） |
| `db202dc9f` | U3/U6/U10/U12 按实测更新（推翻交接两处误读） |
| **`e18fa5e3f`** | **撤回误提交的 2 个 `[[bin]]`，HEAD 恢复可编译** |

## 2. ⛔ 本轮最严重的事故：我把 HEAD 弄坏了（已修回）

`26ac601fe` 用 `git commit --only neotrix-core/Cargo.toml` 移除 `anyhow` 时，
把**另一窗口未提交的**两个 `[[bin]]` 声明一并扫了进去。
那两个 `.rs`（`bin/trade_kb_build.rs`、`bin/trade_kb_query.rs`）**从未进过任何提交**，
且它们 `use ...::nt_trade_kb::{…}` —— 那个库模块也未提交 ⇒
**任何 fresh clone / CI 都会在这两个 bin 上直接失败**。

实测症状：`check-feature-gates.sh --quick` 报 **6 个 feature 全红**
（desktop / ios-bridge / onnx / sandbox / simd-vsa / telemetry），
错误是 `can't find bin neotrix-trade-kb-build at path …/src/bin/trade_kb_build.rs`。

修法（`e18fa5e3f`）：撤掉 2 个 `[[bin]]` 块（只删声明，不动别人的文件）。
当时 `[[bin]]` 移除后 `--quick` 从 6 红回到只有 `simd-vsa` 1 红，且
`cargo check -p neotrix --features simd-vsa --lib/--tests` 在干净检出均为 rc=0。

**这是本会话第三次踩「`--only` 只挡路径不挡内容」**（前两次：陈旧注册表副本、
两次 JSON 假 diff）。纪律已记入 commit message 与 TODO 方法论节，不再复述。

## 3. 未竟事项（按优先级，下一窗口接）

### P0-1（最高）：`check-feature-gates.sh --quick` 全量复跑一次
- 现状：修复后只剩 `simd-vsa` 1 项报红，但它是**旧的单次运行结果**；
  后续两次全量复跑尝试均被打断（命令无输出/被 abort）。
- 已知：`--features simd-vsa --lib` 与 `--tests` 在干净检出均 rc=0，
  所以那次报红**可能是**陈旧编译缓存或当时的中间态。
- 下一步：**在干净检出的 HEAD 上完整跑一遍 `--quick`**（约 3–8 分钟），
  不要在共享主树跑（`skill_loader.rs` 曾被他窗改，编译错误会污染结论）。
- 若全绿：门状态回到全绿，TODO §1.1 可更新。若仍红：读真实 error 行再动。

### P0-2：`Cargo.lock` 是否需要同步
- `neotrix-core/Cargo.toml` 移除了 `anyhow` 可选依赖，但 `Cargo.lock`（共享树里 M 状态，
  不确定是谁的改动）未动。cargo 对陈旧 lock 是宽容的（下次构建自动剪枝），
  不构成破坏，但下一窗口可在干净检出跑一次 `cargo check` 确认无告警。

### P1（技术可做）
按 TODO §3.7：U3（`nt_ipc_keys.py` 放错仓）、U8（删 1466 行死 patch）、
U10（`InteractiveAgentCli` 零生产消费方已实证）、U13（`requires` 语义归属：
**不要改 base JSON**，它是生成物，改了会被覆盖——已实测证实两次）。

### ⛔ 不碰（他窗在制品，mtime 秒/分钟级）
- `nt_act_trade/nt_trade_kb/` 7 文件 + `bin/trade_kb_*.rs` 2 文件（另一窗口的 trade_kb 功能；
  命名门 8 新增 + truth-surface 7 offender **全部归它**，不是债）
- `neotrix-core/src/skill_loader.rs`（`requirements` 字段在加，编译曾因此挂 E0063）
- `apps/neobot-desktop/neobot-ui/**`（UI 重写进行中；`App.tsx:163` 的 U+FFFD 留给它）
- `.github/workflows/nt-audit.yml`（2 行未提交改动）

### O1–O13（需 owner 裁决）
见 TODO §3.7「需 owner 裁决」节。新增 U1（`nt_game` 接真策略：`SelfPlayLoop`
抽象完全匹配，但会让 constellation 进阶真的触发，属行为变更）记为 O11。

## 4. 本轮验证过的最终门状态（干净检出 @`e18fa5e3f` 前后）
- naming **1612 = baseline** · layer-deps 12/**0 new** · unwrap 513/**0 NEW**
- truth-surface 干净检出全 0 · fake-signal 17/0 new · registry-determinism PASS
- `neobot-check-emergence` **rc=0**（5 处虚标经 overlay 持久化，重生成后仍存活）
- 测试 neotrix **13765**（+67 系新收编）· neobot 718
- ⛔ 唯一未闭环：`check-feature-gates --quick` 全量（见 §3 P0-1）

## 5. 收工自查
- 本窗口自建 worktree（`wire`/`final`/`vtest`/`gate`/`fin`/`anyhow`/`fx`/`verify`/`final2`/`fin2`）
  **全部 remove + prune**。现存 `nt_p22`/`evo`/`merge-b`/`nt-v2` 均属他窗，按 R-DISK-5 未动。
- 本段文档提交后无遗留未提交改动（共享树其余 M 项均为他窗所有）。
- `docs/sessions/README.md` 索引未更新（100→101，下一窗口顺手加一行即可）。
--- 第三段（追加）---

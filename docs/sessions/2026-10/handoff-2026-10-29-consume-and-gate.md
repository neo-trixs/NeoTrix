# Handoff 2026-10-29：生产核消费方 + target LRU 门 + 下一批选源

## 1. 会话标识

- 窗口：opencode 主窗（承接 `handoff-2026-10-29-prod-kernel.md`）
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 基线 commit：`c5e765174`
- 交接时间：2026-10-29 16:40（`date` 实测）

## 2. 目标（一句话）

把生产核 `ProductionPlan`/`Measurement` 接到既有消费方（`nt_core_plan`、`nt_core_simulate_engine`），
把 huacnlee/cargo 的 target LRU 判据并进 worktree 门，并按「失败方式」选出下一批吸收源。

## 3. 已完成

任务 1 — 消除两套计划类型（代码已改，测试已过）：

- `neotrix-core/src/l5_cognition/nt_core_plan/mod.rs`
  - `E8Plan` 新增 `pub production: ProductionPlan`（`:21`，`#[serde(default)]`）——
    阶段 DAG 的唯一结构真源；`steps` 只留执行状态。
  - `PlanMetrics.estimated_cost: f64` → `pub cost: CostPair`（`:92`）；生成时
    `CostPair::new(Some(steps*0.005), None, false)` ⇒ 估算值，`drift_ratio()` 为 `None`。
  - `production_from_steps`（`:125`）：线性步骤投影为 DAG（第 i 步依赖第 i-1 步），
    `stage_kind_for_action` / `artifact_for_action` 固定映射。
  - `plan_is_valid`（`:300`）走 `topo_order()`；`rerun_closure`（`:305`）直接委托
    `ProductionPlan::invalidated_by`，本模块不再自算闭包。
  - 新增 3 测试：`test_plan_projects_production_dag`、`test_rerun_closure_includes_downstream_steps`、
    `test_metrics_cost_is_estimate_only`。
- `neotrix-core/src/l1_action/nt_core_simulate_engine.rs`
  - `Scenario` 增 `measurement: Option<Measurement>`（`:14`）；`simulate()` 记
    `Measurement::exact("grounding", 1.0)`（`:63`）。
  - `record_measurement`（`:94`，未知 id 记 `failure_count` 并返 `Err`）、
    `last_measurement`（`:108`，None ≠ 测得 0）、`verdict`（`:114`，消费内核 `evaluate`）。
  - 新增 3 测试：`test_simulate_records_exact_measurement`、`test_verdict_consumes_kernel_semantics`
    （含 `Borderline` 分支：观测 0.95 / 阈值 ≤0.94 / ci95=0.02）、`test_record_measurement_unknown_scenario`。
- 生产接线（不是只留 API）：
  - `.../handlers_consciousness/nt_consciousness_tick.rs:3` 导入
    `CheckRule, GoalCheck, Verdict`；Phase 7 用 `verdict == Verdict::Pass` 得出 `sim_grounded`（`:748`）；
    Phase 8 收敛门新增 `("simulate_grounding", sim_grounded)`（`:795`）⇒ 未达标算一个 gap。

验证证据（本窗实跑）：

```
cargo test -p neotrix --lib nt_core_plan            → 19 passed; 0 failed
cargo test -p neotrix --lib nt_core_simulate_engine →  8 passed; 0 failed
cargo check -p neotrix --lib                        → Finished dev profile
python3 plugins/scripts/ops/nt_lock_audit.py        → 扫描 neotrix-core/src — 可疑 0 处
```

任务 2 — target 回收策略并入 worktree 门（不新写脚本）：

- `plugins/scripts/ops/nt_worktree_gate.sh`
  - 新增纯函数 `plan_clean`（读 stdin `路径|mtime|MB`，输出 `clean/keep|...|理由`），
    规则固定顺序：① 近 `NT_WT_HOT_MIN`（60）分钟动过不碰 → ② 闲置 ≥ `NT_WT_IDLE_DAYS`（7）天先清 →
    ③ 其余按 mtime 升序 LRU 压到 `NT_WT_TARGET_CAP_MB`（10240）。
  - `cmd_clean` 改为先收集 rows → `plan_clean` → 逐条 `clean_one`（三守卫不绕过）。
    修了一处实现 bug：LRU 汇总循环把路径读成了数字（`while read -r _p _mb` → `_m _p _mb`）。
  - `check` 的可回收提示带上策略与三个阈值。
  - `selftest` 新增 6 条断言 ⇒ **18 通过 / 0 失败**。
- 变异探针（临时副本，未落工作树）：把 LRU 阈值改成 `999999` ⇒ `策略-LRU清最旧` 见红
  （17 通过 / 1 失败），证明该断言能失败。
- `plugins/scripts/ops/WORKTREE-GATE.md`：新增「target 回收策略」节 + 三个环境变量 +
  熔炼来源补 huacnlee/cargo（MIT OR Apache-2.0，README:93-98）。
- `clean --dry-run` 实跑正常（策略行 + 0M 可回收 + 各 worktree 脏计数）。

任务 3 — 下一批选源（只选源，未落代码）：

- `docs/architecture/absorption/ABSORPTION-2026-10-29-NEXT-BATCH-SELECTION.md`（107 行）
  - P1：`fudan-generative-vision/Remory`（MIT，压缩后丢状态）、
    `crunz-ai/nativePDF-structurer`（Apache-2.0，数字原生 PDF 被 OCR 猜坏）、
    `YOLOW92/pagesift`（AGPL 只取设计，抽取残缺必须声明）。
  - P2：`plimsollmark/plimsoll`（Apache-2.0，沙箱声明可核验）、
    `Danielxu0208/rsi_eval`（Apache-2.0，实验可恢复）。
  - P3：`dominikmartn/harp`（AGPL 只取设计，多 agent 状态可见）。
  - 每项带 README 行号引文 + 本仓落点 file:line；附不选理由与改判条件。
- 方法学结果：`firecrawl/anydoc` 按家族+星数会被再次选中，但它**已在生产**
  （`neotrix-core/Cargo.toml:206`、`nt_file_ability/doc_parse.rs:5`）⇒ 记为「化为已有」，不重复吸收。
- `ABSORPTION-2026-10-29-PRODUCTION-KERNEL.md`：两处「未落地」改为已落地（附 file:line）。
- 证据门：`nt_absorption_evidence_gate.py` → 304 份文档、**新增违规 0**（改文档后复跑仍 0）。

## 4. 正在改的文件

无未完成项。本轮 7 个路径均已改完并验证，去向见 §8.2。

## 5. 下一步（按优先级排序）

1. 落地 P1 三项的**判据级**改动（字段/告警/checkpoint），每项带单测 + 真实输入 dogfood：
   - Remory → `l4_emotion/nt_memory/nt_memory_kb/context_budget.rs`（compaction 必须带 checkpoint 且可回载）
   - nativePDF → `l1_action/nt_file_ability/doc_parse.rs`（文字层优先 + provenance + IR）
   - pagesift → `l2_perception/nt_world/nt_world_scrape.rs`（`ScrapeResult` 增残缺声明字段）
2. 再评估 P2（plimsoll 的 isolation tier 记账、rsi_eval 的快照/恢复边界）。
3. `E8Plan` / `nt_core_planning` 在仓内**无外部消费者**（`git grep E8Plan` 仅模块内 4 处）——
   是否需要外部接线，留待有真实调用方时再判，不提前造消费者。

## 6. 阻塞点

无。

## 7. 给接手会话的话

- 恢复：先读本文件，再 `git status --short` 核对他窗 WIP（见下「风险」）。
- 禁用：⛔ 不要 `cargo check --all-targets`；⛔ 不要推 GitHub（远端只留介绍内容）。
- 风险提示：共享工作树里 **他窗** 正在改 `neotrix-core/src/l5_cognition/nt_crystal_core/mod.rs`、
  `nt_crystal_core/nt_facet_memory.rs`、`nt_crystal_core/nt_browser_stealth.rs`（未跟踪）、
  `docs/architecture/neobot/…`、`plugins/scripts/ops/nt-test-registration-check.py`（已 staged D）、
  `.playwright-mcp/*.yml`。**都不是本窗的，不要提交、不要改**。
- `entry` 模块树只在 bin 目标编译 ⇒ 验证 CLI 用 `cargo test -p neotrix --bin neotrix entry::…`，
  `--lib` 绿是假信号。

## 8. 收工自查

### 8.1 worktree 去向

`sh plugins/scripts/ops/nt_worktree_gate.sh check` 退出码 **4**（有脏 worktree）。输出要点：

```
/private/tmp/nt_final         dba8a759b  HEAD  脏 0  87M  target 0M  近3h no
/private/tmp/nt_head_check    2403642a4  HEAD  脏 0  87M  target 0M  近3h no
/private/tmp/nt_verify2       d5d5ee2e0  HEAD  脏 3  87M  target 0M  近3h no
/private/tmp/nt_verify_head   9d8ff3ec0  HEAD  脏 4  87M  target 0M  近3h no
[worktree-gate] ℹ️ 主树：14 处未提交 | target 10524M（只报告）
[worktree-gate] worktree=4 个 | 合计 348M | target 占 0M
[worktree-gate] ⛔ 2 个 worktree 的未提交改动不在任何提交里：nt_verify2 / nt_verify_head
```

| worktree | 用途 | 去向 |
|---|---|---|
| （本会话未新建任何 worktree） | — | — |

`/private/tmp/nt_*` 四个是**他窗**的验证树（脏 3/4 处），不属本窗，未动。
主树 target 10524M —— 本轮 `clean` 无候选可清（各 worktree target 均 0M），主树按设计只报告。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `neotrix-core/src/l5_cognition/nt_core_plan/mod.rs` | `production`/`CostPair`/`rerun_closure` + 3 测试 | ☑ 已提交 `70fa90f33` |
| `neotrix-core/src/l1_action/nt_core_simulate_engine.rs` | `Measurement`/`verdict` + 3 测试 | ☑ `70fa90f33` |
| `.../handlers_consciousness/nt_consciousness_tick.rs` | Phase 7/8 生产接线 | ☑ `70fa90f33` |
| `plugins/scripts/ops/nt_worktree_gate.sh` | `plan_clean` + `cmd_clean` + 6 断言 | ☑ `70fa90f33` |
| `plugins/scripts/ops/WORKTREE-GATE.md` | 策略节 + 环境变量 + 熔炼来源 | ☑ `70fa90f33` |
| `docs/architecture/absorption/ABSORPTION-2026-10-29-PRODUCTION-KERNEL.md` | 两处「未落地」改已落地 | ☑ `70fa90f33` |
| `docs/architecture/absorption/ABSORPTION-2026-10-29-NEXT-BATCH-SELECTION.md` | 新文件（选源） | ☑ `70fa90f33` |
| `docs/sessions/2026-10/handoff-2026-10-29-consume-and-gate.md` | 本交接件 | ☑ 单独提交（含 `.attest`） |

他窗未提交项（`nt_crystal_core/*`、`docs/architecture/neobot/*`、`nt-test-registration-check.py` D、
`.playwright-mcp/*`）**一律未动**。

### 8.3 门状态

- `nt_worktree_gate.sh check` exit code：**4**（他窗 `nt_verify2`/`nt_verify_head` 有脏文件；非本窗引入）
- 提交前跑过：☑ `cargo check -p neotrix --lib`（rc=0）· ☑ `cargo test --lib` 两个定向过滤（19/8 通过）
- ☑ `nt_lock_audit.py` 重跑（本轮改过 `.rs`）⇒ **可疑 0 处**
- ☑ `sh -n nt_worktree_gate.sh` 通过 · `selftest` 18 通过 / 0 失败 · 变异探针见红
- ☑ `nt_absorption_evidence_gate.py` 新增违规 0
- 分层/命名门未在本轮改判据，未重跑；无本窗引入的新增违规。

### 8.4 记录硬核验

- ☑ 提交后 `git cat-file -t 70fa90f33` → `commit`（不用退出码自证）。
- ☑ 归属门 `check-commit-attribution.sh --commit 70fa90f33 --declared <7 条>` →
  `undeclared=0 missing_lines=0 extra_lines=0`，rc=0。
- ☑ `git log -S` 自查：`pub production: ProductionPlan`、`pub fn rerun_closure`、
  `pub fn verdict`、`plan_clean() {` 四处最新命中均为 `70fa90f33`（唯 `verdict` 另有旧提交，
  属别模块同名符号，非本轮覆盖）。
- ☑ `git show HEAD:…` 复核落盘：`plan_clean` ×4、`ProductionPlan` ×5、`Measurement` ×7。
- ☑ 时间戳用 `date` 现取（2026-10-29 16:40）。
- ☐ 三载体对账（TODO.yml / 工单 / 本件状态表）：本轮三任务均为本轮内闭合，未在 `TODO.yml`
  新开条目 ⇒ 无「已完成滞留」；如后续登记 P1 落地任务，以 `nt_molt.py --check` 校验。
- ☑ 重章：写完即 `nt_handoff_attest.py stamp` + `verify` 得 rc=0（sidecar 为
  `handoff-2026-10-29-consume-and-gate.md.attest`）。

### 8.5 非作者读

| 读件人（窗/子代理） | 日期 | 复核条目 | 裁决 | 证据（命令 + 输出摘录） |
|---|---|---|---|---|
| review 子代理（`ses_e7916f93dffedcfLloc4mUzrF5`，独立上下文、只读） | 2026-10-29 | `70fa90f33` 可解析、只含 7 个声明文件（肯定式） | PASS | `git cat-file -t 70fa90f33` → `commit`；`git show --stat --oneline` → `7 files changed, 443 insertions(+), 15 deletions(-)` |
| 同上 | 2026-10-29 | `E8Plan` 无外部消费者（否证式） | PASS | `git grep -c E8Plan 70fa90f33 -- '*.rs'` → 唯一命中 `neotrix-core/src/l5_cognition/nt_core_plan/mod.rs:4` |
| 同上 | 2026-10-29 | `selftest` 18 断言（该 revision） | PASS | 该 revision 源文件里 `_assert`/`_assert_not` 记号 20 − 定义 2 = 18；HEAD 实跑 20/0（`1290a683f` 新增 2 条） |
| 同上 | 2026-10-29 | §3 的 19/8 测试计数（肯定式） | PASS（按 revision 解读） | 该 revision 上为 19/8；HEAD 为 20/9，因为 `1290a683f` 增了 `test_legacy_metrics_json_without_cost_still_parses` |

> 未核 ≠ 通过。本轮已由子代理复核，无造假；上表 4 条全 PASS。
> 口径提醒：测试计数是 revision-bound 的，引用时必须带提交号，否则下一个窗口会拿
> HEAD 的数字来"证伪"这里的 19/8。

### 8.6 破损归属

| 现象 | 判定方法 | 记账去处 |
|---|---|---|
| 本轮无编译/测试失败 | `cargo check -p neotrix --lib` rc=0；两个定向测试全绿 | 无需登记 |
| HEAD 既有：`nt_crystal_core/*`、`neobot` 文档、`nt-test-registration-check.py` 等改动 | 均属他窗工作树 WIP，**不在 HEAD**；干净检出 @HEAD 不含这些路径 | 不代改、不提交，登记于 §7 风险提示 |

判据：本轮 7 个声明路径在干净检出里原本编译通过；本轮改动后仍 rc=0 ⇒ 本轮未引入破损。
未做 `cargo clean && cargo build` 两遍（本轮无结构性改动、无新增/删除模块、无 Cargo.toml 改动）。

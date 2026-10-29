# Handoff 2026-10-29：执行核心建议（判据可失败 + 主树提示 + 死开关标注）

## 1. 会话标识

- 窗口：opencode 主窗（承接 `handoff-2026-10-29-consume-and-gate.md`）
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 基线：`b12811317`
- 本轮提交：`1290a683f`（9 路径）
- 交接时间：2026-10-29（`date` 现取，见 §8.4）

## 2. 目标（一句话）

把上一轮「结构性完成、行为上零增量」的三件事改成可证伪：让仿真判定能失败、
让主树磁盘压力可见、把 P1 落点从死开关上挪开。

## 3. 已完成

### 3.1 sim_grounded 从常真改成能失败

问题（上一轮遗留）：`simulate()` 成功即写 `Measurement::exact("grounding", 1.0)`，
`AtLeast(1.0)` 恒 Pass ⇒ Phase 8 的 `simulate_grounding` 永不产生 gap。

改动：

- `crates/neotrix-neobot/src/nt_production_kernel.rs`
  - 新增 `Measurement::unmeasured(metric)`（`:164` 区，值 `None` ⇒ 判定恒
    `NotMeasured`，与「测得 0」区分）；`CostPair` 派生 `Default`（供 serde 缺省）。
  - 新增内核测试 `unmeasured_is_not_measured_and_zero_is_measured`。
- `neotrix-core/src/l1_action/nt_core_simulate_engine.rs`
  - `simulate()` **不再伪造测量**：只写结果字符串 `ran:<name>`，并把该场景旧测量
    置 `None`（输入变了，旧证据失效）。
  - 测试改为断言「跑场景 ≠ 有证据」：`test_simulate_does_not_fabricate_measurement`、
    `test_resimulate_invalidates_previous_measurement`。
- `.../handlers_consciousness/nt_consciousness_tick.rs`
  - Phase 7 改为**前提有效性**检查（`:737` 起）：`premise_measurement(report_present,
    degraded)` → 有 `cog_eval` 报告且未退化 ⇒ `exact("premise_ok", 1.0)`；
    退化 ⇒ `0.0`（Fail）；无报告 ⇒ `unmeasured`（NotMeasured）。
  - `COG_DEGRADED_EPS = 0.15` 提为常量（Phase 4c 与 Phase 7 共用一处）。
  - Phase 8 gap 名 `simulate_grounding` → `simulate_premise`（`:803`）。
  - 新增 `fmt_metric`：指标缺失打印 `unmeasured`，不再打印 `0.000`。
  - 新增 3 测试，其中 `simulate_premise_verdict_can_fail` 走 tick 同一条路径
    （`create_scenario → simulate → record_measurement → verdict`）断言
    Pass / Fail / NotMeasured 三态。

边界（写进代码注释）：本仓没有「预测 → 后续观测」闭环，所以这里**不声称 grounded**，
只声称前提有效。要变成真正的 grounding，需要跨 tick 记录预测值再比对。

验证：`nt_core_simulate_engine` 9 passed；`nt_consciousness_tick` 6 passed；
`nt_production_kernel` 17 passed；`cargo check -p neotrix --lib` rc=0。

变异探针（改 premise 恒 1.0）⇒ `simulate_premise_verdict_can_fail` 报
`left: Pass / right: Fail` 失败；还原后文件校验和与改前一致（`5c0a87fb…`）。

### 3.2 主树 target 超 cap 有提示（不自动删）

问题：`clean` 只清非主树，而四个 worktree 的 target 全是 0M ⇒ 上一轮实跑 freed=0M；
真正的 10.5G 在主树，且已超门自己的 cap。

改动：

- `plugins/scripts/ops/nt_worktree_gate.sh`
  - 新增纯函数 `main_target_advice(used_mb, cap_mb)`：≥cap 才输出一行
    `主树 target NM ≥ cap CM（超 XM）`。
  - `cmd_check` 主树段接上：超 cap 时打印该行 + 「clean 不清主树，需要时人工
    cargo clean，先确认无 cargo/rustc」。
  - `selftest` 新增 2 断言（超了要有提示 / 没超不许刷噪声）⇒ **20 通过 / 0 失败**。
- `plugins/scripts/ops/WORKTREE-GATE.md`：target 回收策略节补主树说明。

验证：真实仓 `check` 输出 `主树 target 10655M ≥ cap 10240M（超 415M）`。
变异探针（阈值改成永不触发）⇒ `策略-主树超cap有提示` 见红（19 通过 / 1 失败）。

### 3.3 修掉上一轮引入的序列化断裂

- `PlanMetrics.cost` 加 `#[serde(default)]`（`nt_core_plan/mod.rs:94`）。
- 测试 `test_legacy_metrics_json_without_cost_still_parses`：旧结构（只有
  `estimated_cost`、无 `cost` 键）仍能读入，且 `cost` 读作未测量。
- 变异探针（去掉 `serde(default)`）⇒ 测试报 `missing field 'cost'` 失败；还原后
  校验和一致（`cbac78a4…`）。

### 3.4 P1 落点从死开关上挪开

读码结论（比上一轮的猜测更强）：`PdfParseMode` 是**整套被放弃的设计**，不是
「分支没写」——

- `NoOcr` 只有三处：本提交新增的文档注释、枚举变体、`from_env` 的解析臂；
  没有任何代码读取 `.mode`（`git grep -nE '(\.|_)config\.mode' …` rc=1）；
- `PdfParseConfig` 的构造点**全部**传 `default()`，而 `parse_pdf_*_with_config`
  接到的 config 一律以 `_config` 丢弃（即"传了也不看"）；
- `PdfParseResult`/`PdfParseMetadata` 全仓**零构造点**；
- `parse_pdf_enhanced` / `parse_pdf_bytes_enhanced` / `parse_batch` **全仓零调用方**，
  且它们走 `to_document(bytes, Format::Pdf)` —— 正是本文件 2026-09-29 记录过的
  必错入口（anydoc 对 PDF 只支持 `to_markdown_bytes`）⇒ 真实 PDF 直接 `Err`，
  那个 `"fallback_anydoc"` metadata 永远到不了；
- live PDF 路径只有 `pdf_bytes_to_filemodel`，走 anydoc 文本抽取，**全程不做 OCR**
  ⇒ `NoOcr`/`Fast`/`Balanced` 输出完全相同。

（本节初版引用了改动前的行号且把 `PdfParseConfig` 说成「无构造点」，经非作者读
指出后按函数名改写；见 §8.5。）

处置（不在本轮硬造分支）：在定义处标注未接线（三处文件头注释），并修正吸收文档：
nativePDF 落点改指 `doc_parse.rs:98`，**pagesift 改列本批首落地**（`ScrapeResult`
只有 `error`，无残缺表示，是活的缺口）。

### 3.5 文档口径

- `ABSORPTION-2026-10-29-PRODUCTION-KERNEL.md`：补「`E8Plan` 无外部消费者 ⇒ 记为
  能力储备，不是已产生运行收益」，并把 Phase 7 行号更新到 `:750`。
- 证据门复跑：304 份文档、新增违规 0。

## 4. 正在改的文件

无未完成项。

## 5. 下一步（按优先级排序）

> 已登记进 `TODO.yml`（5 条，`nt_molt.py --check` rc=0）：`pagesift-partial-scrape`
> / `pdf-parse-mode-decide`（blocked）/ `main-tree-target-cap` /
> `tautological-gates-cleanup` / `absorption-exempt-citations`。

1. **pagesift 残缺声明**（本批首落地）：`ScrapeResult` 增显式残缺字段
   （如 `partial: bool` + `omitted: Vec<String>`），落点
   `neotrix-core/src/l2_perception/nt_world/nt_world_scrape.rs:113`。
   验收判据：构造一个被截断的抓取结果，断言字段为真且调用方能区分「完整」与「残缺」。
2. `PdfParseMode` 二选一决策：删除整套死类型（更干净，但属 `pub` API 变更）或
   真接一条分支。**在决策前不要往它上面叠 provenance/IR。**
3. **其余恒真判据同批清理**：`gold_standard` 输入恒为 `vec![0.0; 23]`、
   Phase 8 的 `bbrain` 条目 `health_score >= 0.0` —— 与已修的 `simulate_grounding`
   同形状（见经验档 §7）。
4. 吸收存量 190 份「豁免」文档的补引文（按家族分批，先同族优先）。
5. 若要真正的 grounding：Phase 7 记预测值、下一 tick 比对实际值，再谈 grounded。

经验去处：`docs/architecture/lessons/LESSONS-2026-10-29-verdict-falsifiability-and-literal-grep.md`
（细则）＋ `RUST-STANDARDS.md §17.11` R-GRAN-12/13/14（收工必翻的规则行）。

## 6. 阻塞点

无。`PdfParseMode` 的删除需要明确授权（`pub` API 变更）。

## 7. 给接手会话的话

- 恢复：先读本文件，再 `git status --short`；他窗 WIP 仍在
  （`nt_crystal_core/*`、`docs/architecture/neobot/*`、`nt-test-registration-check.py` D、
  `.playwright-mcp/*`），**不要提交、不要改**。
- 禁用：⛔ 推 GitHub；⛔ `cargo check --all-targets`（本机链接峰值高）。
- 变异探针必须还原并核对校验和；本轮的三个探针都做了 checksum 前后比对。

## 8. 收工自查

### 8.1 worktree 去向

`sh plugins/scripts/ops/nt_worktree_gate.sh check` 退出码 **4**（他窗 `nt_verify2` /
`nt_verify_head` 有脏文件）。本会话**未新建任何 worktree**，未删任何 worktree。

主树 target 10655M（超 cap 415M）—— 门已提示，未自动清理（保留 rebuild 成本判断）。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_production_kernel.rs` | `unmeasured` + `CostPair: Default` + 内核测试 | ☑ `1290a683f` |
| `neotrix-core/src/l1_action/nt_core_simulate_engine.rs` | 不伪造测量 + 2 测试 | ☑ `1290a683f` |
| `neotrix-core/src/l5_cognition/nt_core_plan/mod.rs` | `serde(default)` + 旧 JSON 测试 | ☑ `1290a683f` |
| `.../handlers_consciousness/nt_consciousness_tick.rs` | Phase 7/8 前提判定 + 3 测试 | ☑ `1290a683f` |
| `neotrix-core/src/l1_action/nt_file_ability/doc_parse.rs` | 死开关标注（纯注释） | ☑ `1290a683f` |
| `plugins/scripts/ops/nt_worktree_gate.sh` | `main_target_advice` + 2 断言 | ☑ `1290a683f` |
| `plugins/scripts/ops/WORKTREE-GATE.md` | 主树提示说明 | ☑ `1290a683f` |
| `docs/architecture/absorption/ABSORPTION-2026-10-29-NEXT-BATCH-SELECTION.md` | 落点修正 + 改列首落地 | ☑ `1290a683f` |
| `docs/architecture/absorption/ABSORPTION-2026-10-29-PRODUCTION-KERNEL.md` | 能力储备口径 + 行号 | ☑ `1290a683f` |
| `docs/sessions/2026-10/handoff-2026-10-29-advice-exec.md` | 本交接件 | ☑ 单独提交（含 `.attest`） |
| `docs/sessions/2026-10/handoff-2026-10-29-consume-and-gate.md` | 填 §8.5（重章） | ☑ 单独提交 |

本件与 `doc_parse.rs` 的注释修正（非作者读后改写）、旧交接件 §8.5 的填充
同批提交，位于 `1290a683f` 之后。

他窗项（`nt_crystal_core/*`、`neobot/*`、`nt-test-registration-check.py` D、
`.playwright-mcp/*`）一律未动。

### 8.3 门状态

- `nt_worktree_gate.sh check`：exit **4**（他窗脏 worktree，非本窗引入）
- `cargo check -p neotrix --lib`：rc=0
- 定向测试：`cargo test -p neotrix --lib nt_core_plan` 20 / `… nt_core_simulate_engine` 9
  / `… nt_consciousness_tick` 6；`cargo test -p neotrix-neobot --lib nt_production_kernel`
  17（**注意包名是 `neotrix-neobot`**，用 `-p neotrix` 会得 0）。全 0 failed
- `nt_worktree_gate.sh selftest`：20 通过 / 0 失败（含本轮 2 条新断言）
- `nt_lock_audit.py`（改过 `.rs`，已重跑）：可疑 0 处
- `nt_absorption_evidence_gate.py`：新增违规 0
- 三个变异探针均见红且已还原（checksum 前后一致）

### 8.4 记录硬核验

- ☑ `git cat-file -t 1290a683f` → `commit`
- ☑ 归属门 `--commit 1290a683f --declared <9 条>` → `undeclared=0 missing_lines=0
  extra_lines=0`，rc=0
- ☑ `git log -S`：`premise_measurement`、`pub fn unmeasured`、`main_target_advice() {`
  三处唯一命中 `1290a683f`
- ☑ `git show HEAD:<file> | grep -c` 复核落盘：`premise_ok` ×4、`main_target_advice` ×4
- ☑ 时间戳 `date` 现取
- ☑ 三载体对账：本轮经验已落 `docs/architecture/lessons/LESSONS-2026-10-29-verdict-falsifiability-and-literal-grep.md`
  ＋ `RUST-STANDARDS.md §17.11` 新增 R-GRAN-12/13/14 ＋ `TODO.yml` 5 条未完成项
  （`nt_molt.py --check` rc=0）；已完成项无滞留（`1290a683f` / `9beff6b76` 即证据）
- ☑ 重章：本件写完即 `nt_handoff_attest.py stamp` + `verify` rc=0

### 8.5 非作者读

| 读件人（窗/子代理） | 日期 | 复核条目 | 裁决 | 证据（命令 + 输出摘录） |
|---|---|---|---|---|
| review 子代理（`ses_e7916f93dffedcfLloc4mUzrF5`，独立上下文、只读） | 2026-10-29 | `1290a683f` 可解析且含 9 文件（肯定式） | PASS | `git cat-file -t 1290a683f` → `commit`；`git show --stat --oneline` → `9 files changed, 218 insertions(+), 48 deletions(-)` |
| 同上 | 2026-10-29 | `E8Plan` 无外部消费者（否证式） | PASS | `git grep -c E8Plan 70fa90f33 -- '*.rs'` → 唯一命中 `nt_core_plan/mod.rs:4` |
| 同上 | 2026-10-29 | `NoOcr` 无分支消费（否证式） | PASS | `git grep -nE '(self\.\|config\.\|_config\.\|cfg\.)mode\b' 1290a683f` → rc=1 零命中；`parse_pdf_*_with_config(.., _config)` 形参未用 |
| 同上 | 2026-10-29 | `selftest` 20 通过 / 0 失败，含两条主树断言 | PASS | `sh plugins/scripts/ops/nt_worktree_gate.sh selftest` → `20 通过 / 0 失败`，`策略-主树超cap有提示` 与 `未超cap无提示` 均在 |
| 同上 | 2026-10-29 | `simulate_premise_verdict_can_fail` 实跑通过 | PASS | `cargo test -p neotrix --lib simulate_premise_verdict_can_fail` → `1 passed` |

复核发现 3 处不符，均已按证据改正（本节即改正版）：

1. §3.4 原引用的 `NoOcr` 行号取自改动前的 revision（`:385`/`:406`），已改为函数名引用，不再用行号。
2. 原文称 `PdfParseConfig`「没有任何构造点」过强 —— 实有 3 处构造（全传 `default()`）
   + `parse_batch(paths, config)` 接收外部 config；已改为「构造点全传 default、下游以
   `_config` 丢弃」。结论（死开关）不变。
3. §8.3 原把 `nt_production_kernel 17 passed` 与 `-p neotrix` 并列，命令不可复现；
   已补包名。

另：复核指令里「`.mode` grep 应为空」这一字面期望被判 FAIL —— 实测有 1 条注释命中
（本提交自己写的文档注释）。**实质断言（无代码读取）为真**，是复核表述问题，不是造假。
记在此处以免下一位读者把那条 FAIL 当成事实错误。

> 未核 ≠ 通过。本轮已核。

### 8.6 破损归属

| 现象 | 判定方法 | 记账去处 |
|---|---|---|
| 本轮无编译/测试失败 | `cargo check -p neotrix --lib` rc=0；四个定向测试全绿 | 无需登记 |
| 他窗 WIP（`nt_crystal_core/*`、`neobot/*` 等） | 不在本轮声明路径内，`git status` 可见但未纳入提交 | 不代改，见 §7 |

未做 `cargo clean && cargo build` 两遍：本轮无结构性改动（无新增/删除模块、无
`Cargo.toml` 改动），新增 1 个测试文件内的函数与 2 个纯函数。

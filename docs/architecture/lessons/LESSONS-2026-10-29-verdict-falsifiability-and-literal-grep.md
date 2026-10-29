# LESSONS 2026-10-29 — 判据的可失败性、字面 grep、revision-bound 计数

> 场景：把上一轮「结构性完成、行为上零增量」的三件事改成可证伪（仿真判据 / 主树磁盘 /
> 死开关标注）。过程中发现两类新形状：**接线齐全但判定信息量为零**的判据，
> 以及**非作者读复核自身产生的假 FAIL**。
> 基线 `1290a683f`，改正提交 `9beff6b76`，HEAD 引用时统一按提交号标注。

## 1. 「接线齐全」不等于「判据有信息量」

**现象**：`SimulateEngine::simulate()` 成功即写 `Measurement::exact("grounding", 1.0)`，
后台 loop 用 `GoalCheck::hard(..., CheckRule::AtLeast(1.0))` 判它 ⇒ 恒 Pass。
上一轮「已把 verdict 接进 Phase 8 gap 门」是真的：有消费者、有日志、有 gap 结构；
但**无论发生什么都不会产生 gap**。

**判别式**（两条，缺一不可）：

1. 把判据的输入代进去，问「**存不存在一个输入让它 Fail？**」答不出具体输入 ⇒ 死判据。
   「能跑出 Pass」不构成任何证据。
2. 判据的输入是谁写的？若由**被测函数自己**写入（仿真成功就给自己发 `1.0`），
   那不是测量，是自证。与 R-GRAN-3（工具报 PASS 比报东西更危险）同源，
   但更隐蔽：门本身写对了，坏的是**被测值的来源**。

**修法**（`crates/neotrix-neobot/src/nt_production_kernel.rs` +
`neotrix-core/src/l1_action/nt_core_simulate_engine.rs` +
`.../handlers_consciousness/nt_consciousness_tick.rs`）：

- `simulate()` 不再写测量，并把该场景旧测量置 `None`（输入变了，旧证据失效）；
- 判定改由调用方给**外部信号**：`cog_eval.latest_report()` 是否存在 +
  `has_degraded(COG_DEGRADED_EPS=0.15)`；
- 三态保留：Pass / Fail / **NotMeasured**（缺报告）。未测量不得并入任何一侧 ——
  「测得 0」与「没测」是两件事，`Measurement::value: Option<f64>` 与
  `Verdict::NotMeasured` 就是为此存在的；
- **名字跟着改**：`sim_grounded` → `sim_premise`，Phase 8 gap 名
  `simulate_grounding` → `simulate_premise`。

**改名是结论的一部分**：本仓没有「预测 → 后续观测」的闭环，叫 grounded 就是造假；
叫 premise 才与能提供的证据对齐。要真 grounding，须跨 tick 记预测值再比对（本轮未做）。

**探针**：把 `premise_measurement` 改成恒 `1.0`（旧写法）⇒ 三态测试
`simulate_premise_verdict_can_fail` 见红（`left: Pass / right: Fail`）；
还原后文件 sha1 与改前一致（`5c0a87fb…`）。

## 2. 否定断言的字面 grep 会把正确代码判红，也会把死代码判绿

**现象**：非作者读的复核指令写 `git grep -n '\.mode' <doc_parse.rs>` 应为空。
实测 1 条命中 —— 正是我新写的**「没有任何分支读 `.mode`」的文档注释**。
判据把「正确代码 + 诚实注释」判成 FAIL。

**反向同样坏**：注释里提到某符号即算「有使用」⇒ 死代码被判活。
本仓「导出 ≠ 调用」已错过 3 次，这是同一错误的注释版本。

**判据**：否定断言要写成**语法层面的谓词**，并先证明它对注释不敏感：

```sh
git grep -nE '(self\.|config\.|_config\.|cfg\.)mode\b' -- <dir>
# 期望 rc=1（零命中）；注释行即使含 ".mode" 也不匹配
```

谓词无法排除注释时，改用结构化手段（读函数体，R-GRAN-1），或过滤行首 `//`。
**记录纪律**：复核报告里判 FAIL 的条目，先分清是「事实错」还是「判据错」；
本轮 3 处 FAIL 里 1 处是判据错，已写进交接件 §8.5，防止下一位去「修」正确代码。
这与 AGENTS.md「扫描器告警 ≠ 缺陷」同源，新的一点是：**复核指令本身也会产生假 FAIL**。

## 3. 测试计数是 revision-bound：引用必须带提交号

**现象**：上一轮交接件写「`nt_core_plan` 19 / `nt_core_simulate_engine` 8」，
非作者读在 HEAD 上跑得 20 / 9 ⇒ 看起来像造假，实际是 `1290a683f` 新增了用例。

**判据**：

- 任何 `N passed` 的引用写成 **`<commit> 上 N passed`**；
- 依赖 HEAD 变动的断言写成**不变量**（「新增 1 条后应为 N+1」）而不是绝对值；
- 包名也要写全：`nt_production_kernel` 的测试在 `neotrix-neobot` 包，
  用 `-p neotrix` 会得 0 命中（本仓已踩过一次）。

## 4. 死开关的三种信号：不是「分支没写」，是整套设计被放弃

判定一个 `pub` 枚举/结构是「未接线的能力」还是「被放弃的设计」，看三条：

1. **下划线形参**：`parse_pdf_*_with_config(.., _config: PdfParseConfig)` ——
   「传了也不看」，配置从入口就被丢弃；
2. **零构造点**：`PdfParseResult` / `PdfParseMetadata` 全仓无任何构造 ⇒ 字段永远没有产出；
3. **零调用方 + 必错入口**：`parse_pdf_enhanced` / `parse_pdf_bytes_enhanced` / `parse_batch`
   全仓零调用方，且走 `to_document(bytes, Format::Pdf)`，而 anydoc 对 PDF 只支持
   `to_markdown_bytes`（本文件 2026-09-29 自己记录过）⇒ 真实 PDF 直接 `Err`，
   连带那段 `"fallback_anydoc"` metadata 永远到不了。

**处置只能是二选一**：删除（属 `pub` API 变更，需授权）或真接一条分支。
**不能在上面叠新功能** —— 给死代码加一层看起来在工作的东西，比留着更坏。
本轮据此把 P1 落点从 `PdfParseMode` 挪到 `ScrapeResult`（只有 `error`、无残缺表示，
是活的缺口），并在三处定义写了未接线标注。

## 5. shell 门用纯函数 + 正反双夹具，是「可证伪」的最低成本

`main_target_advice(used_mb, cap_mb)`：≥cap 输出一行，否则空串。

- 夹具必须**两态**：「超了要有提示」+「没超不许刷噪声」。
  只测一侧等于没测 —— 变异探针实测：阈值改成永不触发后，
  「超cap有提示」见红，而「未超cap无提示」仍绿。**单侧夹具在变异下不报警。**
- 只提示不自动删：清主树 target 等于让当前窗口全量重建，这个代价只能人判断。
  写成纯函数而不是内联，正是为了让 selftest 能在不起构建的前提下证伪它。
- 结果：selftest 20 通过 / 0 失败；真实仓输出
  `主树 target 10655M ≥ cap 10240M（超 415M）`（实测时点，数值随时间漂移）。

## 6. 复跑命令（判据现状）

```sh
# 三态判定（前提：能失败）
cargo test -p neotrix --lib simulate_premise_verdict_can_fail      # 期望 1 passed
cargo test -p neotrix --lib nt_core_simulate_engine                # 期望 9 passed
cargo test -p neotrix --lib nt_consciousness_tick                   # 期望 6 passed
cargo test -p neotrix-neobot --lib nt_production_kernel             # 期望 17 passed

# 主树提示（纯函数 + 正反夹具）
sh plugins/scripts/ops/nt_worktree_gate.sh selftest                 # 期望 20 通过 / 0 失败
sh plugins/scripts/ops/nt_worktree_gate.sh check | grep 主树

# 死开关：无代码读取（对注释不敏感）
git grep -nE '(self\.|config\.|_config\.|cfg\.)mode\b' \
  -- neotrix-core/src/l1_action/nt_file_ability/                    # 期望 rc=1
```

以上计数是 `9beff6b76` 上的值（R-GRAN-14）。

## 7. 边界与未做

- 真 grounding（跨 tick 预测值与实际值比对）未做；`premise` 只是前提有效性。
- `PdfParseMode` 的删除未做（`pub` API 变更需授权）。
- pagesift 的残缺声明（`partial` / `omitted`）已定为首落地，未开工。
- 主树 target 仍 ~10.6G，门只提示不删。
- 已知既有缺陷未修：`gold_standard` 的输入是 `vec![0.0; 23]` ⇒ `is_conscious_like` 恒 false；
  Phase 8 的 `bbrain` 条目 `health_score >= 0.0` 同为恒真判据。两者与本轮修掉的
  `simulate_grounding` 是同一形状，下一轮应同批处理。

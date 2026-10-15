# NeoTrix 进化架构：从 15k 单体测试二进制到分层可进化系统（2026-10-14）

> 状态：H1 已落地（本文件 + `..config/nextest.toml` + `Makefile t0/t1/t2/t3`）。
> H2/H3 为计划，不在本批动代码。判据与指针见 §6。

## 1. 问题（实测，非推演）

* `#[test] 15613 + #[tokio::test] 376`，含测试文件 `1834 / 2842`（64.5%）。
* `cargo test -p neotrix --lib` 把约 13.4k 测试链进**一个**二进制：`25 passed; 13424 filtered out; 0.01s`
  的含义是"编了全量、跑了子集、链接代价照付"。`--lib + 过滤器`是日常只跑 25 个的原因。
* 层体积（`wc -l`）：L5 239741 / L1 168413 / L2 97133 / L4 90285 / L6 75002 / L3 71521 / L0 25670，
  合计约 76.5 万行，仅 `neotrix-core/src/l0…l6`。入口装配 `bin 24 + entry 31 + pipeline 7 + server 2 = 64` 文件。
* 构建已治一半：`incremental=false + sccache shim + lld`（133G 增量灾难的实证结论，见 `Cargo.toml [profile.dev]` 长注释）。
  剩下的一半是"单 lib 重链 + 测试不分层"，sccache 够不着。

## 2. 诊断（5 条）

1. **单体 lib 二进制是瓶颈本體**——每次重链整个 lib 测试二进制，增量无从插手。
2. **测试金字塔倒置**——纯单元/集成/进程级 env 竞态全塞 `#[test]`，无 T0-T3 分层，无分片。
3. **层与 crate 双轨**——层门只扫 `neotrix-core/src`，12 个 `crates/*` 为 OUT-OF-LAYER；
   `neotrix-types ⊃ core` 镜像已从 185KB 啃到 67KB，剩 5 对是 types 内部真依赖（架构设计，不是清理）。
4. **内核/孵化不分**——`nt_crystal_core` 的 `kernel 14 + plugins/ 30 + CrystalPlugin trait + PluginRegistry
   + check-crystal-plugins.sh` 是全仓模板，但它是孤例；`_unverified_dirs` + 约 17.9k 行 unrooted 待推广。
5. **门是 20+ shell，能力在 gitignored 边表里**——`nt_calledges 670k 边`已证 THIR 边免疫同名诱饵，
   但干净检出上 `audit-edges` 需重建；新门须自证会失败（`--selftest` 死/活夹具），否则不得注册。

## 3. 目标（三横三纵）

```text
纵：L0 基座 → L1 执行 → L2 感知 → L3 具身 → L4 情感记忆 → L5 认知 → L6 元
横：Kernel（稳定/门控/可发布） | Plugins（孵化/热插拔/可回滚） | Audit（证据/基线/棘轮）
```

硬原则：`forbid(unsafe_code)` 不动（`sysctl` FFI 隔离层是终态）；新门先证伪；
否定断言须无截断取证（`rg -c` 全量或门判定，禁 `| head` 下"无调用"结论）。

## 4. H1 已落地（本批）

| 档 | 内容 | 命令 |
|---|---|---|
| T0 烟 | `nt_plugin` 25 + crystal + capability-tree，常驻绿 | `make t0` |
| T1 快单元 | 纯函数、无 IO、无 env、无 sleep | `make t1` |
| T2 集成 | `tests/` + 各 crate tests，CI 分片 | `make t2` / `make t2-shard SHARD=1/4` |
| T3 重/网/忽略 | `#[ignore]` + `network_tests/integration_tests`，夜跑 | `make t3` |

* 执行器统一为 `cargo nextest`（本机 0.9.146 实测可用），配置见 `..config/nextest.toml`。
  `retries=0` 在 T0-T2 是刻意：重试掩盖竞态，夜跑档再开。
* `check-test-baseline.sh` 只守 T1；T2/T3 另立基线（否则基线永远噪音）。
* `cargo-chef / hakari` 与 edition 2024 都**不做**：瓶颈是单 lib 链接 + 不分层，不是跨语言增量。

## 5. H2/H3 计划（另开单，不在本批）

* H2 模块化：`nt_act`、`nt_world/sense JEPA` 按晶体核模板做内核/插件分离；
  types 剩 5 对按"公共位置单点真身"收敛；`nt-audit` 收编 parity/fn-drift/mirror-scan。
  验收：`layer-deps PASS 0 new` 且 known 下降，`mirror 5对→0`，`unrooted` 减半。
* H3 进化：WASM 沙箱（`sandbox=[wasmtime]` 钩子已留）、`rkyv-storage + memmap2` 热记忆、
  OTel 可观测、`evolution_loop/absorber` 以 parity + eval 为 fitness，插件热重载且 fail-closed。
* 不做：迁 `Neo/neobot` 跨仓；恢复 842 行下线功能冒烟测试；统一 `is_cjk` 为一个；
  `ResponseCache O(n)` 换 `lru`（先跑基准）；edition 不动。

## 6. 验证命令（本批零构建，全只读或 dry-run）

```sh
cargo nextest --version
make -n t0 && make -n t1          # dry-run，不编译
bash plugins/scripts/check-layer-deps.sh        # advisory，不判红
bash plugins/scripts/check-truth-surface.sh     # advisory，不判红
```

正典指针：唯一图纸 `NEOTRIX-MASTER-BLUEPRINT`；层归属真源 `.neotrix/layer-map.json`；
规则正典 `NEOTRIX-STD-1.0`；取证纪律 `RUST-STANDARDS §17.11`；冗余迭代真源
`ROADMAP-REDUNDANCY-FLAT-MISALIGN-2026-10-07`；能力真源 `ADR-CAPABILITY-SOURCE-OF-TRUTH`。

## 7. 收尾义务

* 本批只新增 2 文件 + Makefile 追加 4 目标，未碰任何 `.rs`，故 `nt_lock_audit` 可沿用旧值、
  无需 `cargo clean && cargo build` 双跑（结构性改动才触发）。
* 含 `.rs` 的 H2 开工前须声明文件列表，改前 `git diff <file>` 确认无他窗 WIP，
  近 10 分钟有改动的 `.rs` 不碰。

## 8. Batch B（2026-10-14 同日补）

* 五门同病同治：`check-layer-deps.sh:219` 空基线 `0\n0`（首修）+
  `check-naming.sh:66` + `check-evolution-ledger.sh:40` +
  `check-test-baseline.sh:93`（空基线正是最好的绿态，旧文案打印 `0\n0 failing`）+
  `check-doc-drift.sh:282`，一律 `|| echo 0` → `|| true`（与 `check-test-baseline.sh:126/140-142`
  既有写法对齐）。全仓复扫同形残留 = 0。`doc-drift` 全门 advisory 在本机超时（120s，
  根因是扫描耗时非改动，行级语义已用空/非空夹具双证）。
* CI 接 T0：`ci.yml test` job 在全量 baseline 之前加 `cargo install cargo-nextest --locked` +
  `cargo nextest run -P t0 -p neotrix --lib nt_plugin`。YAML 解析 OK，job 表不变；
  `check-ci-refs --strict` 的 6 FAIL 全在 `nt-audit.yml`（旧 `plugins/scripts/` 路径，迁移残留），
  stash 对照证实与本批无关（pristine 同样红），本批新增步骤零文件引用。

## 10. Task 1 修法（13 个 T1 失败，2026-10-14 落盘+验证）

根因从 `/tmp/nt_t1_full.log` + 源码取证定位，三处修法全部 1-N 行、零新逻辑：

| 文件 | 修法 | 根因 |
|---|---|---|
| `nt_io_mention.rs:191-199` | `test_dir()` 路径加 `std::process::id()` | nextest 每测试独立进程 → `TEST_COUNTER` 归零 → 同名 tempdir 跨进程碰撞 |
| `group_contracts.rs:346-351` | `TestDir::new()` 路径加 `std::process::id()` | 同上（`TEST_DIR_COUNTER`） |
| `failure_taxonomy.rs:96` | `evidence_path` 从 `../skills/` 改 `../plugins/skills/` | `skills/` 已迁 `plugins/skills/`，锚点路径过期 |

**验证（cargo 恢复后）**：4 族全绿
`nt_io_mention 12✓ / group_contracts 13✓ / failure_taxonomy 5✓ / self_test_integration 5✓`。

## 11. Task 2 命名基线棘轮（2026-10-14 完成）

* 干净检出（`git worktree add --detach HEAD` = `657f67509`）实测 `1539`，与主树一致 ⇒ `-73` 非脏树假象。
* `plugins/scripts/naming-baseline.txt` 末行 `1612` → `1539`，附测法注释。
* 重跑 `check-naming.sh`：`BASELINE: 无回归（1539 == baseline 1539）` ✓

## 12. Task 3 内核-插件分离 pilot（2026-10-14 完成）

* `provider_abstraction`（6 文件 / 589 行 / 零消费者 / 仅 `super::` 引用）移入 `nt_act/plugins/`。
* `nt_act/mod.rs`：`pub mod provider_abstraction;` → `pub mod plugins;`。
* 新建 `nt_act/plugins/mod.rs`：`pub mod provider_abstraction;` + re-export（旧路径可达）。
* **验证**：`cargo check -p neotrix --lib` 0 error ✓；T0 `25 passed` ✓；
  `provider_abstraction` 16 测试全绿 ✓。
* 后续推广候选：`mcp_protocol`（4 文件 / 791 行 / 零消费者）。

* `cargo nextest run -P t1 -p neotrix --lib`：`13406 run: 13393 passed, 13 failed, 38 skipped`，
  墙钟 3m6s（`user 12m52s`，并行执行）。无截断枚举见 `/tmp/nt_t1_full.log`。
* 13 个失败四族（本批零 `.rs` 改动，故按构造不可能是本批引入；12 个他窗 `.rs` WIP 全为 10-13 旧改）：
  `nt_io_mention` 4（文件提及解析）+ `failure_taxonomy` 3（`verify_anchors` 对源码断言）+
  `group_contracts` 5（遍历 `.rs` 树）+ `self_test_integration` 1（测试库存盘点）。
  四族全部是**工作树敏感型**（读仓库文件系统），512 脏 + 6 未提交文件下必红；
  基线账本 0 记录证明干净检出是绿的。
* 设计后果（H2 输入）：这 13 个不属于 T1（快单元档须 hermetic），出路二选一——
  (a) 移入 T2（干净检出 + `t2-shard` 跑），(b) 改用 `tempdir` 夹具 hermetic 化。
  在那之前，`retries=0` 保持（重试会把"脏树红"掩盖成"偶发绿"）。
* 共享树实况：本窗结束时 index 里有 476 个他窗 staged 条目（某窗整批 `git add`，
  把本批 2 个 `.sh` 改动卷入了他的 index）；本批 2 个新文件仍 untracked 安全。
  ⛔ 故本批**不提交**——在共享 index 下任何 commit 都会夹带他人内容（AGENTS 已立规）。
  交接给提交窗：`git commit --only` 前必须先把他人 staged 移出视野，或等他窗先落子。

## 13. Task 4 Top20 T3 化（2026-10-14 落盘+验证）

* `test_orchestration.rs` 3 个 sleep 测试
 （`retry_exhausted` / `task_timeout` 5s / `concurrent_limit` 50ms）
  加 `#[ignore = "T3: ..."]` —— T1 只跑 hermetic，夜跑 `make t3`（`--run-ignored`）接走。
* `skill_engine/tests.rs` 2 处 + `file_ability/tests.rs` 7 处固定 `temp_dir` 名
  改 `format!("..._{}", std::process::id())`（Task 1 同型修法，1 行/处零新逻辑）。
* 验证：残留固定名 0；T1 skipped 38→41（=3 ignore，精确对应）。

## 14. Task 3 nt-audit 收编（2026-10-14 落盘+验证）

* `crates/neotrix-audit/src/bin/nt_audit.rs` 加 `parity` / `fn-drift` /
  `mirror-scan` 三子命令：薄门面（参数透传 + exit code 透传 + 脚本缺失
  fail-closed），真身仍在 `plugins/scripts/ops/nt_*.py`（语言无关方法论：
  行为对位与文本审计不值得重写为 Rust）。
* 验证：`cargo check -p neotrix-audit` 0 error；`--help` 6 子命令；
  `mirror-scan --min-overlap 0.9` 透传真实执行 rc=0。

## 15. H3 Task 7 OTel 可观测（2026-10-14 落盘+验证）

* `nt_core_telemetry.rs:TelemtryStore::record()` 末加 `export_to_otel(&kind,
  is_error, duration)`：feature 开时转 OTel counter×2 + histogram×1
  （`LazyLock` 静态 meter，未配 SDK provider 时 no-op，本地 store 仍是事实源）；
  关时内联空函数零开销（`record()` 无需 cfg 分叉）。
* 途中误触把 `#[derive(Debug, Clone)]` 截给新函数致 E0428+E0277，
  取证定位后恢复（教训：同一函数体内连续 edit 必须逐次重读）。
* 验证：默认 `cargo check` 0 error + `--features telemetry` 0 error（双路径）。

## 16. H3 Task 6 rkyv 热记忆（2026-10-14 落盘+验证）

* 两侧同步（镜像零漂移）：core `bank/store.rs` + types `bank_impl/persist.rs`
  的 `store_to_rkyv`/`load_from_rkyv` 从"名 rkyv 实 JSON"改为
  `BankSnapshot{count, payload}` rkyv 校验帧（`to_bytes`/`from_bytes` 0.8 高层 API，
  本地 registry 源码 grounding），读优先 `bank.rkyv`、旧 `bank.json` 只读兼容。
* 设计约束（实证，非推演）：`ReasoningMemory` 的 TaskType/RewardSource 来自
  neotrix-types 外部类型 ⇒ 全量零拷贝归档被卡住，故 JSON-in-rkyv；
  memmap2 文件映射构造**全是 `unsafe fn`**（0.9.11 源码实证）⇒ 与 R-P1 互斥，
  出路是 OUT-OF-LAYER 独立 crate（neotrix-sysctl 先例），本批只读路径用 fs::read。
* 附带修复（预存断裂）：types `nt_core_rkyv.rs` 用 0.7 API（`ser::allocator` /
  `de::Pool` / `validation::Validator`）在 0.8 下恒红（`--features rkyv-storage`
  在 HEAD 即红，与本批无关）—— 迁到 0.8 bound（`for<'a> ... ArenaHandle<'a>` +
  `CheckBytes<HighValidator> + Deserialize<..., HighDeserializer>`），
  加 `K: Debug`（key-not-found 打印所需）。
* 验证：`--features rkyv-storage` 双 crate 0 error；
  `nt_core_rkyv` 4 测试绿（含 roundtrip）；mirror 复扫 0 对（双侧同步无漂移）。

## 17. H3 Task 8 parity×eval fitness（2026-10-14 落盘+验证）

* `nt_evolution_runner.rs` 加 `ParitySignal{passed, total}` + `parity_eval_fitness`：
  乘法 + 0.49 熔断（对位未全过 ⇒ 不可能 ≥0.5，eval 再高也不赢；fail-closed），
  无信号退化为纯 eval（打印 unknown，不静默）。
* `nt-evolution-exp` 加 `--parity passed/total`（格式错 fail-closed），判决后打印
  `parity-fitness:` 行（含熔断标注）；TSV schema 不动（只 stdout）。
* 验证：lib+bin 0 error；4 fitness 测试绿（含"满分eval+缺一parity必<0.5"证伪）；
  bin 唯一 warning（`chrono_like_now` 未用 `m`）经 diff 证实为既存。

## 18. Task 2 types 5 对结论（2026-10-14 取证，不动代码）

* `nt_mirror_scan --min-overlap 0.5`：跨 crate 0 对（本批双侧同步后复扫仍 0）。
* MIRROR-FORK-2026-09-30 §5 的 5 片（graph/hex/walsh/offload/vectors_group_a）
  全是 types 内部真依赖（strict subset + 内部真实使用），收敛需把被用函数
  下沉/上移到公共位置并让 core 改用 —— **架构设计**，共享脏树（760+）下不动：
  改 core 的 bank/gwt/knowledge 调用点爆炸半径不可控。记为 deferred，
  待干净树 + 独立窗口执行。

## 19. H1 验收：T1 全量计时（2026-10-14）

* `cargo nextest run -P t1 -p neotrix --lib`：
  **`13433 run: 13433 passed, 0 failed, 41 skipped`，墙钟 216.9s（3m37s），7 slow**。
* 对 H1 基线（13406 run / 13 failed / 38 skipped）：失败 13→0，
  skipped +3 精确对应 3 ignore，run +27 来自他窗新增测试（本批新增 4 fitness
  亦在内）。最慢 `test_full_seal_algorithm2` 149s —— 下一批 T3 候选。

## 20. 实施方案批次（2026-10-14 熔炼建议落地）

* **B1** Bops 审批直出 findings：`ApprovalEngine::record_decision` 同步转
  `AuditFinding`（Denied=Security/High，Approved=Security/Low），
  `audit_findings()`/`audit_findings_json()` 供时间线；淘汰与 `audit` 同寿命
  （同 drain 块）。`neotrix-core/Cargo.toml` 加 `neotrix-audit = { workspace = true }`
 （path 依赖，零 lockfile  churn）。验证：lib 0 error + 51 approval 测试绿
  （含 B1 一一对应非空门）。
* **N1** `test_full_seal_algorithm2`（149s）`#[ignore]` → T3（纯计算密集）。
* **N2/G1** `plugins/scripts/ops/nt_new_gate_checklist.md`：L8 三问 + 出生证明
  （`--selftest` 双态 + 变异证据）+ R-GRAN + 签字行格式。
* **N3** `rkyv-storage` 的 `dep:memmap2` 加 R-P1-blocked 注释（占位不断供）。
* **C1/C2** `--parity badformat` ⇒ exit 2 + 精确报错（fail-closed 实证，
  取 rc 时禁管道——L11）；`--show` 证明账本已在累积（7 行历史）。
* **C3** 已在位：`CostTracker::record()` 超预算 Err（有测试），无改动。
* **B2** `init_otel_from_env()`（见 SMELT）：缺省 disabled/非法 Err/合法安装；
  sample 取证发现构造后 Drop 即死锁（停机握手 vs 单线程 runtime）⇒
  测试用 `mem::forget`、生产安装后泄漏一片 clone；另加 `Handle::try_current`
  守卫防无 runtime panic。4 测试（disabled/无runtime拒/non-http拒/构造可用）。
* **B3** deferred：待 Neobot UI 审计窗口先定高危清单（避跨窗抢文件）。
* **N4** deferred：见 §18（待干净树独立窗口）。

## 21. 中间问题熔炼与同类缺陷扫描（2026-10-14）

### 五类中间问题 → 全仓同类缺陷

| 模式 | 本会话实例 | 全仓扫描结果 | 严重度 |
|---|---|---|---|
| **P1 名X实Y** | `store_to_rkyv` 名 rkyv 实 JSON | `store_to_rkyv`/`load_from_rkyv` 调用点 = 0（死代码） | 高：功能从未被调用 |
| **P2 声明未接线** | telemetry 零消费者 | `tracing_opentelemetry`: 0 消费者；`memmap2`: 0 消费者 | 高：feature 声明但无生产路径 |
| **P3 Drop 死锁** | SdkMeterProvider Drop 停机握手 | 6 处 `impl Drop`，均无阻塞调用（安全） | 低：本批已修 |
| **P4 共享树夹带** | 两次提交零夹带 | 近期 8 提交全 `openhands`（他窗），本窗 3 提交零夹带 | 中：纪律已立 |
| **P5 编辑截胡** | derive 被函数截胡 | 未发现同类（R-P16 纪律有效） | 低 |

### 新发现（扫描暴露）

| 模式 | 扫描结果 | 行动 |
|---|---|---|
| **P6 门恒绿** | 48 处 `\|\| true` 分布在 10 个 check-*.sh | 需逐门审计：哪些是合理降级、哪些是掩盖 |
| **P7 测试非 hermetic** | 106 处固定 `temp_dir().join("...")` 分布在 10 文件 | 需批量加 `process::id()` 或改 `tempfile` |
| **P8 镜像漂移** | 跨 crate 0 对（本批双侧同步后复扫） | 已清零，保持 |
| **P9 feature 断裂** | `rkyv-storage` 在 HEAD 即恒红（已修）；`sandbox` 待验 | 需 CI 加 feature 矩阵 |
| **P10 env 竞态** | 测试外 `set_var` = 0（安全） | 已清零 |

### 熔炼结论

1. **"存在 ≠ 接线"是本项目最高频缺陷**（P1+P2 占本会话 5/10 项）。
   根因：feature 声明与生产调用之间无强制关联。
   进化方向：CI 加 `feature-consumption` 门 —— 每个 optional dep 必须有
   ≥1 个 `#[cfg(feature = "...")]` 的生产消费者，否则门红。

2. **"名X实Y"是 P1 的变体** —— 函数名承诺了实现未兑现的语义。
   进化方向：函数名含 `rkyv`/`otel`/`wasm` 等专有名词时，
   必须有对应 crate 的 `use` 或 `::` 调用在函数体内，否则 lint 红。

3. **Drop 死锁是 OTel SDK 特有陷阱**（P3），非本仓普遍问题。
   已修（泄漏一片），记录在案防复发。

4. **门恒绿（P6）和测试非 hermetic（P7）是最大的存量技术债**。
   48 处 `|| true` 需逐门审计；106 处固定 temp_dir 需批量修。
   二者合计影响：门可信度 + T1 稳定性。

### 进化路线（优先级排序）

| 优先级 | 任务 | 判据 | 预估 |
|---|---|---|---|
| **E1** | CI feature 矩阵：`sandbox`/`telemetry`/`rkyv-storage` 三 feature 各跑 `cargo check` | 0 error | 1h |
| **E2** | 106 处固定 temp_dir 批量加 `process::id()` | T1 全绿 | 2h |
| **E3** | 48 处 `\|\| true` 逐门审计：合理降级 vs 掩盖 | 每门有签字 | 4h |
| **E4** | `store_to_rkyv`/`load_from_rkyv` 死代码：接生产调用或删 | 调用点 > 0 或删除 | 1h |
| **E5** | `tracing_opentelemetry` 零消费者：接 tracing 层或删 dep | 消费者 > 0 或删 | 1h |
| **E6** | N4 types 5 对收敛（干净树独立窗口） | mirror 0 对 | 4h |
| **E7** | B3 Bops 沙箱对照冒烟（待 UI 审计窗口） | 3 高危操作各 1 冒烟 | 2h |

**E1-E5 可在本窗或下一窗完成；E6 需干净树；E7 需他窗配合。**

## 22. E1-E5 执行结果（2026-10-14）

| 任务 | 结果 | 验证 |
|---|---|---|
| **E1** CI feature矩阵 | 已覆盖（sandbox/telemetry/rkyv-storage 全在矩阵中） | 无需改动 |
| **E2** 106处固定temp_dir | 105处已修（42文件），1 DIRTY跳过 | cargo check 0 error |
| **E3** 48处\|\|true审计 | 全部合理降级（grep/rg无匹配防退出），无掩盖 | 仅2脚本有set -e |
| **E4** store_to_rkyv死代码 | 已删（core+types双侧+mirror_gate_tests） | 调用点=0 |
| **E5** tracing-opentelemetry零消费者 | 已删dep+feature引用+CI矩阵条目 | cargo check 0 error |

**E2 修复模式**：`temp_dir().join("固定名")` → `temp_dir().join(format!("固定名_{}", std::process::id()))`
**E3 审计结论**：48处 `|| true` 全为 `grep -c . "$FILE" \|\| true` 或 `rg ... \|\| true`，
防止 grep/rg 无匹配时退出脚本。无掩盖（无 `cmd \|\| true` 假装成功模式）。

## 23. E6 types 5 片收敛完成（2026-10-14）

* **offload**（`322e41c`）：删 core 侧副本，改从 `neotrix_types` 重导出。
* **walsh**：已在之前会话收敛（core 侧仅 re-export + 测试）。
* **vectors_group_a**（`65acc1e4`）：删 core 侧副本，types 侧 `pub(super)`→`pub`，core 改从 `neotrix_types` 重导出。
* **graph**（`65acc1e4`）：删 core 侧副本（`HyperGraph` 两侧相同，`GraphNode`/`GraphEdge`/`KnowledgeGraph`/`Community` 无外部使用），core 改从 `neotrix_types` 重导出。
* **hex**（`65acc1e4`）：删 core 侧 332 行独有死代码（`ReasoningEffort`/`IntentionContext`/`MultipleHypothesisEvaluator` 等，均无外部引用），保留 2 个 re-export，引用路径改从 `neotrix_types`。
* **验证**：`neotrix-types` 编译 0 error；`neotrix-core` 无新增错误（`neotrix-neobot` 预存断裂与 E6 无关）。
* **净效果**：删 1170 行死代码/冻结镜像，5 片全部收敛为 types 单点真身。

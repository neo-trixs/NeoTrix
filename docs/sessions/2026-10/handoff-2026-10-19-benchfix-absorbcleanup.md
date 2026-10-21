# Handoff — 未决裁决 / 吸收清零复核 / bench 名实修复（2026-10-19 深夜）

## 1. 会话标识

- 窗口：benchfix（主工作树；与 mcp-gate/absorb-cleanup、ui-rel2、p1-hooksnap、p2a-symregex 并行）
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 时间：2026-10-19 23:00–（CST）
- 起点 HEAD：`22815734c`（本窗期间他窗连续推进 `6c94c54a1`→`0e1fb0652`→`22815734c`）

## 2. 目标

按用户指令：**裁决未决 / 给核心建议 / 吸收熔炼 / 清理所有待吸收任务 / 执行核心建议 / 后续并行加速**。

本窗实际接手：① 独立复核他窗「吸收队列清零」是否真成立；② 清退陈旧 TODO；③ 执行 §23.7 核心建议 #3（`performance.yml` bench 名漂移 + 触发恒红）；④ 并行三路只读侦察（C6 / 覆盖度 8 条 / unwrap 97 位点）并落裁决。

## 3. 已完成

### 3.1 吸收队列清零 —— 独立复核（不照抄回执）

`§9.22-B` 勘正指出首轮只查固定文件名，漏了 `~/.neotrix/pending/`。本窗按**模式枚举**复核：

- `~/.neotrix/pending/`：仅 2 个 `*.consumed-2026-10-19`；
- `~/.neotrix/absorb/`：仅 1 个 `*.consumed-2026-10-19`；
- `find ~/.neotrix -maxdepth 3` 名字含 `pending|absorb|session` 的文件逐个看：均为 consumed / 历史 audit / state，`nt_absorb_state.json` 非会话载荷；
- 泛化扫描（同时含 `"session_id"` 与 `"entries"`/`"payload"` 的 json/jsonl）：**hits=0**。

结论：队列为空成立。教训：否定断言必须用模式枚举，固定文件名会漏面（`R-GRAN`）。

### 3.2 TODO 清退：`ci-residual-failures`（16→15）

独立复核（不直接采信子代理）：

- `0e6e489ec` 是 HEAD 祖先，逐点读代码：
  - `neotrix-core/src/l0_substrate/nt_core_cache.rs:260` key tie-break + 删除提前 `break`（注释明确记录 ubuntu 复现）；
  - `neotrix-core/src/l1_action/nt_media/streaming/mod.rs:149` 显式 `sh`；
  - `neotrix-core/src/l1_action/nt_model_cli.rs:980-996` shell 生成 256 KiB（规避 Linux `MAX_ARG_STRLEN`）；
  - `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_sandbox_entry.rs:203-214` 真回退 + `:489-509` 注入不存在的 docker；
  - `neotrix-core/src/l3_embodiment/nt_shield/nt_shield_stealth_net/lan_router.rs:208-277` `ip -o -4 addr`；
  - `nt_re_probe` 两测试改 fake executable。
- 相关文件均 clean（无他窗 WIP）。
- windows 两半：`a11ff7a1d` 10/11 + 余 `proxy_control`/bins 已在 `windows-leg-compile-2of2`；`b6c76efa1` 定位 PyYAML pwsh 疑团。
- TODO.yml 删条、`meta.total_items` 15、context 追加；`nt_molt.py --check` rc=0。

### 3.3 `performance.yml` 名实修复（核心建议 #3）

原缺陷两条，都会导致触发即红：

1. 9 个 bench 名中 6 个无目标（`core_bench`/`vector_ops`/`seal_loop`/`real_tasks`/`capability_c3`/`memory_c3`）；实际是 `memory_bench`，名不副。
2. `schedule` 触发时 `github.event.inputs.sample_size` 为空（`workflow_dispatch` 的 default 不作用于 schedule）⇒ `--sample-size` 缺值，即使名字修好也恒红。

修法（单一事实源）：

- `env.BENCH_TARGETS` = 5 条显式 `[[bench]] harness=false`：`act_c3 memory_bench repair_c3 security_bench shield_c3`；
- Build/Run 循环生成 `--bench`；Run 的 filter 只允许白名单目标；summary 表同源；
- `SAMPLE_SIZE="${SAMPLE_SIZE:-10}"`；
- 新增 `Verify bench targets` preflight：目标文件缺失即 `exit 1`，未列入的 bench 资产给 warning。

取证：

- PyYAML 解析 OK；
- preflight 活态 rc=0（两 warning：`mail_benchmark` stub / `neotrix_benchmarks` 自定义 main，未列入并已注释说明）；注入 `memory_c3` 死态 rc=1（**bash** 复证；zsh 不做无引号分词，首轮本地测试曾误报）；
- `cargo metadata --no-deps --format-version 1` 实核 7 个 bench target，其中 5 个显式声明。

⛔ 验收限制：`cargo bench --no-run` 在共享 target 锁排队 **19m37s**（0% CPU，日志 23:05 后冻结，多窗 cargo 并发）已中止，**未取得 rc**。下一空窗必须重跑并把 rc 补进本条；不得把「名字存在」冒充「bench 编译通过」。

### 3.4 并行侦察裁决（三路，只读）

#### A. C6 `nt_shield` 18 条（`SECURITY-WIRING-TRIAGE-2026-10-19.md`）

判定统计：**7 DELETE / 3 KEEP / 8 KEEP-DESIGN**。要点：

- DELETE：`ApprovalManager` 7 方法（`nt_shield_approval/human_approval.rs:183/201/285/290/295/303/324`；re-export `l6_meta/nt_core_self/mod.rs:68-70`；活审批在 `l6_meta/nt_approval.rs:891`）、`NtSecrets` 3 符号（`shield_core/nt_secrets.rs`，`#[cfg(feature="sandbox")]`，无构造）、`find_secrets`（`redaction.rs:132`，已被 `find_secret_spans` 取代）。
- KEEP：`exec_via_platform`（同文件 `:119` 生产调用）、`NtSecretSource`、`redact_preview`（同文件 4 调用）。
- KEEP-DESIGN：`NtTriggerRule`/`nt_route_trigger`（与 neocode hooks 重复设计）、`try_add_rule`（ITERATION-02 待采纳）、`nt_apply_path_mode`（SIM-58 §P2 待会话图导出）。

本窗曾做后**回滚（未提交）**：`exec_via_platform` 与 `redact_preview` 去 `pub`（仅本文件生产调用；`nt_security_wiring.py` 的 `PUB_ITEM` 不再计入）+ 删基线两行。回滚原因：`cargo check -p neotrix --lib` 在共享 target 锁排队（日志 `Blocking waiting for file lock on build directory`，14m+ 未获锁），按「未验证不提交代码」纪律回滚；改动仅 2 行 `pub` + 2 行基线，锚点已留，下一空窗可直接重做并跑 `cargo check -p neotrix --lib`。

未执行（留裁决，锚点已全）：`ApprovalManager` 整机删除（含 tests）、`NtSecrets` 模块删除（需 `--features sandbox` 验证）、`find_secrets` 删除。**不要**在未跑 `--features sandbox` 前删 `NtSecrets`。

#### B. 覆盖度 8 条（`ci-residual-failures`）

全部已由 `0e6e489ec` 修复（见 §3.2）；无需 `#[ignore]`。唯一残留：`sandbox_entry` 测试未 `#[cfg(unix)]`，Windows 上 `echo.exe` 不保证在 PATH（潜在 latent，非当前红）。

#### C. unwrap 97 位点（`unwrap-97-per-owner-triage`）

基线算术：429→526（+97）→529（+3 supplier locks）→528（−1 net）；HEAD 新可见 **99**。族分布：TradeStore poison-lock 33、API handler 8、crystal short locks 32、CDP 2、bin/CLI 8、API input-shape 5、last-after-push 6、startup 2、其余 3。判定：**约 42 条应现在修（TradeStore 33 + API 8 + screen counter 1）**，其余为内部短锁 / CLI / 设计豁免。

Top 5（未执行，文件 clean 但贸易窗活跃）：
1. `nt_trade_store.rs:294` 加 `fn conn(&self) -> Result<MutexGuard<'_, Connection>, String>`，替换 33 处 `.lock().unwrap()`；
2. `api.rs` 8 处 `map_err(...).unwrap()` → `let Ok(...) else { return 503 }`；
3. `nt_trade_store.rs:1818` + `api.rs:3695-3698` 询价单不存在时的远端 panic + 静默丢报价；
4. `api.rs:6145` 之后 `body.as_object_mut()` 守卫，替换 3 处 unwrap；
5. `crates/neotrix-neobot/src/nt_screen_record.rs:317` `unwrap_or_else(|p| p.into_inner())`。

⛔ 不碰：`desktop-ui/src/main.rs`（M）、`neotrix-core/tests/nt_trade_pg_e2e.rs`（MM）、`crates/neotrix-types/src/core/file_parser/pdf.rs`（M）。

### 3.5 15 条 TODO 裁决台（本窗后状态）

| # | id | 裁决 | 依据 / 下一步 |
|---|---|---|---|
| 1 | cargo-audit-findings-triage | 监控 | 上游卡死，无本地可清项 |
| 2 | security-wiring-zero-consumer-triage | in_progress | C6 18 条已裁；2 条可见性修复待 check；删除项待 sandbox 验证 |
| 3 | unwrap-97-per-owner-triage | 已裁，未执行 | Top 5 见 §3.4C；等贸易窗空窗 |
| 4 | test-action-install-url | 阻塞 | 需 GitHub releases 发布通道 |
| 5 | ci-clippy-1.99-lint-drift | 冻结窗口 | 需 1.99 工具链 + 140 lint |
| 6 | integration-surface-burndown | 专窗 | SIGSEGV 环境 + seal_drive 策略 |
| 7 | rea-headless-ghidra-adapter | 条件启动 | 无消费，勿假接线 |
| 8 | windows-leg-compile-2of2 | 他窗 | `a11ff7a1d` 10/11，余 proxy_control+bins |
| 9 | architecture-constraints-ratchet | 低 | 15 空模块，需逐模块消费者核查 |
| 10 | arch-gates-windows-vacuous-pass | 等 CI | 已修，待下一轮 windows 复核 |
| 11 | ci-fmt-drift-sweep | 冻结窗口 | 共享树 40+ 脏，禁全树 fmt |
| 12 | windows-ledger-42-closure | 他窗 | 15 chronic 归他窗 |
| 13 | neobot-ownerauth-nonmac-unused-pathbuf | 他窗 WIP | `nt_owner_auth.rs` untracked（mtime 16:28），⛔ 勿动 |
| 14 | pdf-font-finder-linux-scan-gap | 他窗 WIP | 脏文件已含 Noto 多路径 + 深扫；提交后一次性退场 |
| 15 | performance-bench-name-drift | 本窗已修 | 名实/ schedule 已修；余 NTS-D05 CI bake（P3） |

## 4. 正在改的文件

| 文件 | 状态 | 可独立提交 |
|---|---|---|
| `.github/workflows/performance.yml` | 已改，YAML/preflight 双态取证；`--no-run` 未取得 rc | 是 |
| `TODO.yml` | 已改，16→15，molt rc=0 | 是 |
| `docs/sessions/2026-10/handoff-2026-10-19-benchfix-absorbcleanup.md` | 本文件 | 是 |

> 可见性修复的 2 个 `.rs` + 基线 2 行已回滚（未提交），见 §3.4A；下一窗重做时四件套同批提交。

## 5. 下一步（按优先级）

1. `cargo check -p neotrix --lib` 通过后，把 rc 补进 §3.3/§3.4A；
2. 空窗重跑 `cargo bench --no-run --bench act_c3 --bench memory_bench --bench repair_c3 --bench security_bench --bench shield_c3`，rc 写回 TODO；
3. 若 C6 删除项获批：先 `cargo check -p neotrix --features sandbox --lib`，再删 `NtSecrets`；`ApprovalManager` 单独提交（含 tests/re-export）；
4. unwrap Top 1/2 等贸易窗空窗后做（33+8 条，收益最大）；
5. P1/P2a 回执到了再复核（见 §7）。

## 6. 阻塞点

- 共享 target 锁：主树同时有 `cargo test -p neotrix --lib`（8479，29m+）、`cargo check --all-targets -p neotrix`（24034，12m+）等；本窗 `cargo bench --no-run` 排队 19m37s 后中止。
- `NtSecrets` 删除需 `--features sandbox` 编译验证，当前锁竞争下不宜起。
- `pdf-font-finder` / `neobot-ownerauth` 归他窗 WIP，不能退场也不能改。

## 7. 给接手会话的话

- 恢复：先读本文件，再 `git status --short` + `git diff --stat`；主树不是地面真相，**提交前先 `git diff <file>` 核对 hunk 归属**。
- 本窗提交必须 `git commit --only <显式路径>`；提交后 `git log -S '<marker>'` 自查归属。
- P1 `8a2cebb19`（p1-hooksnap worktree，1 脏）独立审查结论是 **2 阻塞 + 3 可延，暂不可合入**；P2a worktree 也已推进到 `c4ef90c8e`——都不要在未读 §23.3/§23.4 前 cherry-pick。
- 不要把「吸收队列已清」当成「所有 TODO 已清」；剩余是 CI/基础设施票，按 §3.5 分派。
- 新门/新判据必须先证明会失败；本窗 preflight 已做活/死两态，但 `cargo bench --no-run` 仍是未完成验收。

## 8. 收工自查

### 8.1 worktree 去向

`nt_worktree_gate.sh check`（2026-10-19 深夜实测）rc=4：

- worktree=3 个 / 12208M；带未提交改动 **1 个**（`.worktrees/ui-rel2`）；p1-hooksnap / p2a-symregex 此次已 clean；
- 主树 47 处未提交（含本窗 3 个文件；其余为他窗 WIP）；
- 结论：本窗**未新建** worktree，无需 prune；⛔ ui-rel2 有未提交改动，勿删。

### 8.2 提交与归属

- **本批提交：`988fc36cb`**（4 文件：`.github/workflows/performance.yml` + `TODO.yml` + 本文件 + `.attest`；`git show --stat 988fc36cb` 可核，无他窗文件被卷入）。
- 本窗提交路径（`--only` 同批）：`.github/workflows/performance.yml` · `TODO.yml` · 本文件（+ `.attest`）。
- 提交后自查：`git log -S 'BENCH_TARGETS' -- .github/workflows/performance.yml` 应只命中本批；`git log -S 'ci-residual-failures' -- TODO.yml` 应命中退场批与更早引入批。
- 代码面（2 行可见性 + 2 行基线）已回滚，**不在本批**。

### 8.3 门记录

- `nt_molt.py --check` rc=0（15 条）。
- `check-ci-refs.sh --strict` rc=0（12 workflows，bad refs 0）。
- `cargo check -p neotrix --lib`：**未跑**（代码已回滚；本窗最终零 `.rs` 改动）。
- `cargo bench --no-run`：**未完成**（锁竞争中止；见 §3.3）。
- 本窗最终零 `.rs` 改动；未跑 `nt_lock_audit.py`（无锁相关改动）。

### 8.4 未完成事项

- bench `--no-run` rc；`cargo check` rc；C6 删除项；unwrap Top 5。

## 9. 续窗记录（2026-10-19 深夜→10-20 凌晨 · unwrap42/shield/motion/fmt/吸收四复核）

### 9.1 本续窗交付（5 笔提交，全部本地未 push）

| 提交 | 内容 | 验证 |
|---|---|---|
| `ec5383704` | unwrap Top-42 修毕（4 文件 +132/−123）：TradeStore 33+3 处收敛为单一 helper `conn()`；api.rs 8 处改 match+503（与文件内既有 55 处先例逐字对齐）；neobot ID 计数器 1 处 `into_inner` | unwrap-baseline **528→486**；`--strict` rc=0（0 new/486 known）；`--selftest` 3/3 |
| `c34b84b2c` | shield 可见性重做（3 文件）：两符号去 pub（`nt_shield_sandbox_entry.rs:79` / `nt_shield_secret_collector.rs:42` + security-wiring 基线删 2 行 ⇒ 2153） | C6 删除项（ApprovalManager/NtSecrets/find_secrets）仍待 `--features sandbox` 编译窗口 |
| `1f87796bf` | motion 吸收 top-3 注入（2 文件 +7）：design-audit D7/D10 各 +3（break-ui / animation-performance 死·活判据）；design-core Step 4 组件级余项；源按钉版 raw 1:1 重取（emil @`2d228630`） | doc 门三连 rc=0 |
| `8460db472` | TODO 清账 14→13（unwrap 票退场 + security 二轮回执 + context） | `nt_molt.py --check` rc=0 |
| `902090a1c` | fmt 提交面清偿（3 文件）—— 见 §9.5 | 门复跑：新增仅剩 untracked WIP 1 条 |

### 9.2 验证账

- `cargo test -p neotrix --lib`：**14321 passed / 0 failed / 41 ignored**；neobot lib **1180 passed / 0 failed**；零 error/warning。
- `cargo check -p neotrix --lib` rc=0（58s）；`-p neotrix-neobot --lib` rc=0。
- `nt_lock_audit.py` rc=0 / 0 可疑（fmt 改动后复跑）。
- 归属自查：`git log -S` 四记号（`Result<std::sync::MutexGuard` / `BENCH_TARGETS` / `Component details` / `Top-42`）全部唯一指向本批；blame 定点（`nt_trade_store.rs:315-318`=ec53837041；`api.rs:1501`=ec53837041）；`git show --stat` 四笔无他窗文件卷入。
- ⚠️ 以上均为**本窗提交时点**（2026-10-20 00:0x–00:3x）实测；此后主树被他窗重构改红（见 §9.6/§9.8），**非本窗回归**。

### 9.3 吸收队列第四方复核（真空确认）

- 判据：533 个 JSON/JSONL **模式枚举**（⛔ 非固定文件名）+ 阳性对照证明检测器有牙 ⇒ 队列真空为真结论。
- 已消费文件位置：`~/.neotrix/pending/`（cycle-1044/1096）与 `~/.neotrix/absorb/`（cycle-1143）；仓库侧无 `pending-absorb.json`。
- 孤儿仅 1 条可行动：OpenUI Plan D 台账（`repos.csv:1940` tag 未升 #wired；§6 四文件未提交）⇒ **他窗义务，本窗未动**。

### 9.4 CI run-73 裁决（本续窗新通道：web_fetch → api.github.com 匿名可读）

- **run-73** = `39267412809` @`34347ff85`：completed / **failure**，三腿失败：
  ① `check-fmt-baseline.sh --strict`；② CI reference gate；③ `cargo clippy --no-deps -p neotrix --lib` ×2（ubuntu+macos）。
- 逐腿本地复跑（当前 HEAD）：
  - **CI-ref**：`check-ci-refs.sh --strict` rc=0 ⇒ 已修复（历史红）。
  - **fmt**：提交面 2 文件新增漂移（他窗 `560d93ce7` 带入）⇒ 已由 `902090a1c` 清偿；本地余 1 条 untracked WIP。
  - **clippy**：见 §9.6。
- **run-74** = `39281307383` @`52c48329d`：completed / **failure**（2026-10-19T17:02Z）。他窗已做逐面验收（`handoff-2026-10-17-phase3-consumer-wiring.md` **§9.24**：34 = 25S/8F/1C）——**与本续窗相关的两面均绿**：`fmt ×2` ✅（漂移 2097 / 基线 2098 / 新增 0，干净树实测）、`test(ubuntu)` ✅；余红为他窗/票面：check×3（meta-gate 已由 `10d6dca29` 修至 `METAGATE_RC=0`；windows 腿 choco 503）、test(macos)（T2 分片 KB 锁 flake，同树 lib 14315 全绿）、test(windows)（choco 503）、clippy×2（票 `ci-clippy-1.99-lint-drift`，冻结窗口）、security-wiring（23 new 他窗资产）、desktop（45m timeout）。⛔ 不重复取证。

### 9.5 fmt 提交面清偿（`902090a1c`）+ 版本口径陷阱

- **陷阱**：本机 PATH 是 brew `rustfmt 1.8.0`，门/CI 口径是钉版 rustup `rustfmt 1.9.0-stable`(@1.95.0) ⇒ 判 fmt 前先 `export PATH="$HOME/.cargo/bin:$PATH"`。
- 归因：`nt_prompt_guard.rs`、`nt-jailbreak-detect/src/lib.rs` 的 **committed 版**各 1 hunk（非 WIP 噪音，CI 会红）；worktree 版与 HEAD 版逐文件对比过 hunk 数（零新增属本窗）。
- 处置：钉版 rustfmt 机械重排两文件（--check 复验 0/0）；基线**手动**收缩 1 条（`nt_jailbreak_taxonomy.rs` 已清偿）；⛔ 未用 `--update-baseline` —— 其按当前全树重记，会把 untracked WIP 烘进基线。
- 本地余红 1 条 = `crates/neotrix-neobot/src/nt_owner_auth.rs`（**untracked**，他窗 WIP，CI 提交面不可见）；⚠️ 该文件提交前必须先 rustfmt，否则 CI fmt 腿立即转红。

### 9.6 bench --no-run 与 clippy 腿（收尾时树红，未取得干净 rc）

- `cargo bench --no-run --bench act_c3 --bench memory_bench --bench repair_c3 --bench security_bench --bench shield_c3`：
  - 第 1 次（16:14Z 起）编译途中被**环境重启取消**（非完成，无 rc）；
  - 第 2 次（2026-10-20 07:04 local / 23:04Z）**rc=101** —— 失败根因**不是 bench 名单**：主树当时被他窗**在途重构**改红（`nt_mind_background_loop/handlers_consciousness.rs` 拆目录中：`D` + `??` + `run.rs` mtime 07:06:40 = 尝试同分钟；6 errors E0583/E0599，`handle_second_brain_tick`/`handle_event_bus_event` 未接线）⇒ **他窗编译面阻断，⛔ 未代修**（同文件禁双窗并行）。
  - 结论：名单真实性的既有双证（`cargo metadata` + preflight 活/死两态）不变；**干净树重跑**列为残余验证（已写入票面）。
- clippy（ci.yml:783 同命令）：本地**未跑**（树红，跑无意义）；裁定引 run-74：**clippy ×2 红属预期**，票 `ci-clippy-1.99-lint-drift`（冻结窗口，他窗账；§9.24 §D4「勿代修」）。另有 `8f1130ee3`（2026-10-18）双包 `-D warnings` rc=0 的清理底账可查。

### 9.7 未决/交棒核心建议（下一窗按序）

1. **C6 删除窗口（最高优先）**：空窗跑 `cargo check -p neotrix --features sandbox --lib` ⇒ 删 `NtSecrets`/`ApprovalManager`/`find_secrets`（依据 `SECURITY-WIRING-TRIAGE-2026-10-19.md` §C6 18 条：7 删/3 留/8 设计豁免已裁）。
2. **clippy 腿**：run-74 实红、归票 `ci-clippy-1.99-lint-drift`（冻结窗口，他窗账；⛔ 勿代修）。
3. **performance 票残余**：bench rc 被在途重构阻断（§9.6）—— 待主树复绿后重跑 `cargo bench --no-run`（5 目标）并把 rc 回填票面。
4. **fmt**：`nt_owner_auth.rs` 提交前 rustfmt（他窗）；`ci-fmt-drift-sweep` 全量清理仍需冻结窗口。
5. **run-74 观察**：落地后对照三腿（fmt/clippy/check）判本轮 CI 真实态。
6. motion **次批** 5 条（`ABSORPTION-USER-BATCH-10-2026-10-19.md` §3 回访条件）—— 条件未到，勿抢跑。
7. unwrap 余 **57** 分族保留（内部短锁/CLI/设计豁免），基线头注已记，无动作。
8. 吸收队列保持空；孤儿 OpenUI Plan D 台账归他窗。

### 9.8 收工自查（本续窗）

- **worktree**：`nt_worktree_gate.sh check` rc=4（收尾复跑）—— 2 个带未提交改动、均不在任何提交：`ui-rel2`（他窗，近 3h 活跃）+ `~/.local/share/opencode/worktree/97488a/followups`（opencode 侧）；本续窗**未建** worktree，无需 prune；`target` 2911M 可回收（未动 —— 他窗可能在建）。
- **提交与归属**：5 笔（§9.1），全部 `--only` 显式路径；归属自查见 §9.2；未 push。
- **TODO 现态**：14 条 —— 本窗退场后 13 条，他窗 `173970e44` 批次新增 `install-dialog-null-panel-crash`（不属本窗）。
- **门记录**（2026-10-20 00:0x–00:3x 实测）：`nt_lock_audit` rc=0；`check-ci-refs --strict` rc=0；`check-fmt-baseline --strict`（双口径复跑）rc=1 / 新增=1（全属他窗 WIP）；`nt_molt --check` rc=0；`route-verify` 0 ghost / 141 routes。
- **经验吸收**：`sess_253_benchfix_absorbcleanup` · cycle **253** · **8 条**（rule×2 / pattern×3 / insight×2 / defect×1；域 NT-META×4、NT-REPAIR×2、NT-IO×2）；`list --cycle 253` = 8/8、`route-verify` 0 ghost / 141 routes。
- **主树状态（收尾时）**：HEAD=`dbe80d009`（他窗约 10 笔新提交）；本窗 5 提交全部仍为 HEAD 祖先。⚠️ 收尾瞬间主树**编译红**（他窗 `handlers_consciousness` 拆目录在途，见 §9.6）—— 待其提交后先 `cargo check -p neotrix --lib` 复绿，再跑 bench/clippy 收残余验证。

## §10 第四轮（2026-10-20 07:2x–08:0x）—— 主树复绿后执行核心建议

### 10.1 阻断解除（§9.6/§9.8 的「树红」已过）
- 他窗 `nt_mind_background_loop/handlers_consciousness` 拆目录已提交（`bd8800365` / `12f82ae53` / `1f912493f` 一批），该面工作区清零。
- `cargo check -p neotrix --lib`（钉版 1.95）= **rc=0 / 53s** ⇒ bench/clippy/sandbox 的编译面阻断解除。
- 全树 WIP 6 处（4 M + 1 MM + 1 ??）全为他窗，未触碰。

### 10.2 交接索引门修复（CI 红腿之一，本窗账）
- `nt-handoff-hygiene.sh` 原 rc=1：磁盘 272 份 vs 索引 269 条，缺 3 行（本文件 + 他窗 2 份）。
- `docs/sessions/README.md` 补 3 行（按名排序位）：本文件 / `handoff-neobot-pet-openui-2026-10-19.md` / `handoff-neocode-c1c2-osc-2026-10-19.md` ⇒ 复跑 **rc=0 / PASS**。
- 中间轮 `39294047463` @`8cbe27ad9` 三条红腿：**silent-failure 与 handoff-index 两条现已本地转绿**；security-wiring 仍红（23 new，全他窗，见 §10.4）。

### 10.3 C6 执行结果（核心建议 #1 兑现）
- sandbox 窗口：`cargo check -p neotrix --features sandbox --lib` **rc=0 / 59.56s**；⚠️ **必须钉版 1.95** —— PATH 用 brew rustc 1.94 会直接 rc=101（`wasmtime-internal-wit-bindgen@48.0.6 requires rustc 1.95.0`），与 fmt 的 brew/钉版陷阱同族。
- **已删**：`redaction::find_secrets`（已被 `find_secret_spans` 取代；全仓零引用；基线同步 −1）。验证：默认/sandbox `cargo check` 均 rc=0；`cargo test -p neotrix --lib` **14323 passed / 0 failed**。详见 triage §5.1 处决 3。
- **改判（旧判不删，见 triage §9 勘正 4）**：
  - `NtSecrets`（153 行完整门面 + 测试，非草稿；先例 `verify_update` = 完整未接线 ⇒ 待接线）⇒ 保留待接线；
  - `ApprovalManager` 7 方法 ⇒ 删除会级联 `PermissionMode` 成**新 ZERO 条目（门新增判红）**，且 `seal/mod.rs:229/242` 仍用同文件 `ApprovalRequest`/`ApprovalRequestBuilder` ⇒ 「整机删除」不成立。
- **遗留裁决（新发现，第二轮已改判）**：两套权限模型同名不同问题 —— `human_approval::PermissionMode`(Ask/Auto/Full) 回答「要不要问人」，`perm_chain::PermissionMode`(Plan/AcceptEdits/BypassPermissions) 回答「执行面允不允许」⇒ **正交两层，非重复，无需统一/删除**（见 triage §9 勘正 5）；真实缺口 = 审批层未接线。

### 10.4 验证账（本轮，钉版 1.95）
- `cargo check --lib`：默认 **rc=0** · `--features sandbox` **rc=0**
- `cargo test -p neotrix --lib`：**14323 passed / 0 failed / 41 ignored**（76.32s）
- 门：`nt-handoff-hygiene.sh` **PASS** · `check-silent-failure.sh --strict` **PASS（0 new）** · `nt_security_wiring.py --strict` 基线 **2152** / 当前 **2167** / 新增 **23**（全他窗）
- bench `--no-run`（5 目标）：**三次尝试均未取得 rc** —— ①16:14Z 编译中环境重启取消；②23:04Z **rc=101**（他窗在途重构阻断，非名单缺陷）；③23:39Z 启动，编译 `criterion` 阶段再被环境重启 SIGTERM。⇒ 名单真实性仍由 `cargo metadata` + preflight 活/死两态支撑；「干净树重跑」保留为残余验证（票面已记）。

### 10.5 本批提交（--only）
- `docs/sessions/README.md`（索引 +3 行）· triage（处决 3 + 勘正 4）· `TODO.yml`（security-wiring 票 ④）· `redaction.rs`（−18 行）· `security-wiring-baseline.txt`（−1 行）· 本 handoff + attest。
- 归属自查：`git show --stat` + `git log -S 'find_secret_spans'`（唯一命中本批）。

### 10.6 交棒优先级（覆盖 §9.7 的 1/3 两条）
1. **bench rc 回填**票面（本轮重跑结果；再被打断则如实记「未取得」）。
2. ~~**两套权限模型裁决**（先定统一方向，再动 C6 余项；⛔ 勿直接删 `PermissionMode`）~~ ⇒ **已裁（§10.7）：正交两层，无需统一/删除**；C6 余项 = 审批层接线。
3. ~~`NtSecrets` 待接线（统一入口）~~ ⇒ **已实测不可机械接线（§10.9）**；需先选形态 A（scan-only 构造）或 B（组件访问器）。
4. ~~`nt_owner_auth.rs` 提交前 rustfmt（他窗）~~ ⇒ **已代清（`3df0666ca`，§10.7）**。
5. ~~clippy 归票冻结窗口~~ ⇒ **已归因（§10.8）：126 warnings × CI 的 `-D warnings`（非 1.99 漂移单因）**；security-wiring 23 new 属他窗。
6. ~~run `39340450089` @`c849e66cf` 观察（查询时 in_progress）~~ ⇒ **已终态裁决（§10.7）：29S / 5F**。
7. TODO 现 **13** 条（他窗 `1f912493f` 退场一票）。

### 10.7 第二轮（08:20–09:00）：fmt 代清 + run-75 全面裁决 + 权限模型改判

- **fmt 代清（`3df0666ca`）**：`crates/neotrix-neobot/src/nt_owner_auth.rs`（他窗 `50304f276` 引入，24 行漂移）与 `neotrix-core/tests/architecture_constraints.rs`（他窗 `bd8800365` 引入，11 行漂移）均**已提交、无 WIP、mtime 55 / 75 分钟前** ⇒ 机械 rustfmt（钉版 1.9.0），+11 / −3，零语义。门复跑：漂移 **2097 / 基线 2097 / 新增 0 ⇒ PASS**。
- **run-75 全面裁决**（`39340450089` @`c849e66cf`，completed / failure，**34 = 29S / 5F**）：
  - 红 5：`check (windows-latest)` · `test (windows-latest)`（choco / rg 503 存量基建）· `security-wiring`（23 new，全他窗）· `clippy (ubuntu-latest)` · `clippy (macos-latest)`。
  - 绿 29：fmt ×2 · test ubuntu / macos · coverage（≥73）· feature-matrix ×19 · test-action · capability-truth · desktop 等。
  - 取证法：check-runs API（`filter=latest&per_page=3` ×12 页）—— 响应形如 `URL: …\nText: {json}\nLinks (0): …`，⛔ 整段 `JSON.parse` 必失败；须切 `Text: ` 到 `\nLinks (`。
- **clippy 归因坐实**：`rust-toolchain.toml` 现钉 **1.95.0**（2026-10-19 为 wasmtime 48.0.6 MSRV 显式抬版），落在 1.95–1.99 漂移区间 ⇒ CI clippy 承载 ~140 条新 lint。本地 1.95 复跑：首轮 15 min 超时（load 6.0，他窗两个 `cargo test -p neotrix` 并行，未过依赖编译）；第二轮后台（00:57Z 起，进行中）—— 结果见 §10.8。
- **权限模型改判（自我纠正）**：两套 `PermissionMode` **正交**，非重复 —— 见 triage §9 勘正 5。§10.6 第 2 条作废。
- **TODO 票面留白（他窗 WIP 阻断）**：`TODO.yml` 当前含他窗未提交 hunk（B 批 19/19 收口记 + 新增票 `attachment-native-dialog-same-crash`，未同步 `meta.total_items`）⇒ 本轮**不改 TODO**（`--only` 无法排除同文件他人 hunk）；`nt_molt --check` 因此 **rc=1**（13 vs 实数 14，他窗在途）。clippy 票的 run-75 证据**暂记本节**，待 TODO 干净时回填。
- 提交：`3df0666ca`（fmt 代清，2 文件）；文档 commit（triage 勘正 5 + 本节 + README 尺寸 21K → 25K + attest）。

### 10.8 clippy 归因改判（本轮实测，推翻「1.99 漂移」单一叙事）

- **本地 HEAD 实测（钉版 1.95.0，默认 features）**：`cargo clippy --no-deps -p neotrix --lib` **rc=0 / 126 warnings / 10m00s**（后台，00:57:15Z → 01:07:16Z）。
- **CI 为何红**：`actions-rust-lang/setup-rust-toolchain@v1` **默认 `rustflags: -D warnings`** ⇒ 126 warnings 全变 error。证据：run-75 两条 clippy job 的 check-run annotations（`/check-runs/{id}/annotations`；ubuntu `118360379644` / macos `118360379901`，各 12 条，其中 10 条 `annotation_level=failure`，消息文案即 `consider using sort_by_key` 等 warning 原文）。
- **分布（126）**：`unnecessary_sort_by`「consider using sort_by_key」**83** · `collapsible_match`「can be collapsed into the outer match」**28** · `manual_checked_ops` 3 · `useless_conversion`（into_iter）3 · `unnecessary_cast` 2 · `absurd_extreme_comparisons` 2 · `while_let_loop` 1 · `nonminimal_bool` 1 · `question_mark` 1 · `await_holding_lock` 1。
- **文件面**：**89** 个文件（Top：`l5_cognition/nt_core_context_engine.rs` 7 · `l1_action/nt_file_ability/excel/xlsx_fast.rs` 7 · `l0_substrate/nt_core_telemetry.rs` 4）；**与当前他窗 WIP 重叠 = 0**（`git status` 脏文件交集为空）⇒ 具备整批清的条件。
- **清账路径（交棒，本轮未执行）**：
  1. `cargo clippy --fix --lib -p neotrix -- --no-deps`（warning 摘要自报 **45** 条可自动落）；
  2. 余下 28 条 `collapsible_match` + 少数手工项（`manual_checked_ops` / `await_holding_lock` / `question_mark`）逐条改；⛔ 不用 `#[allow]` 整片遮盖（单点确需则附理由注释）；
  3. **验证口径必须复刻 CI**：`RUSTFLAGS="-D warnings" cargo clippy --no-deps -p neotrix --lib`（⛔ 裸跑 rc=0 是假绿——本轮就是裸跑，126 条 warning 不报错）；
  4. 清完再走 1.99 抬版（票面原方向）。
- **全量清单（可执行件）**：`docs/architecture/misc/audit/CLIPPY-SWEEP-2026-10-20.md` —— 126 条 `file:line` 清单 + 分布表 + 三批顺序 + 验证口径 + 已知坑（含「裸跑假绿」与反向排序 `Reverse` 坑）。
- **票面未回填**：`TODO.yml` 含他窗 WIP（见 §10.7），故本节暂为正典；TODO 干净时把本节结论并入 `ci-clippy-1.99-lint-drift`（其 title 的「钉 1.94.0」已过时，现钉 1.95.0）。

> **⛔ 勘误（2026-10-20 12:1x，写在原判之后，不删原判）**：本节两处数字与全量清单
> `docs/architecture/misc/audit/CLIPPY-SWEEP-2026-10-20.md` 不一致，**以清单为准**：
> - 「**89** 个文件」⇒ **实为 87**（清单 §7 的文件条目数 87，87 个文件的条数合计 = 126；
>   复跑命令：`sed -n '/## 7. 全量清单/,$p' <清单> | rg -c '^### '` ⇒ 87）。
> - 分布里的 `absurd_extreme_comparisons` **2** ⇒ 清单中该 lint **0 命中**；
>   缺的是 `unnecessary_min_or_max` **3**。清单分布（126）：unnecessary_sort_by 83 ·
>   collapsible_match 28 · manual_checked_ops 3 · unnecessary_min_or_max 3 ·
>   useless_conversion 3 · unnecessary_cast 2 · question_mark 1 · nonminimal_bool 1 ·
>   await_holding_lock 1 · while_let_loop 1。
> - 「与当前他窗 WIP 重叠 = 0」**已失效**（12:0x 实测：gateway 14 个文件脏）⇒
>   执行 B1 前必须按清单 §5 重核归属。

### 10.9 `NtSecrets` 接线可行性实测（核心建议 #3 改判：不可机械接线）

- 事实（无截断枚举）：`rg -n 'Vault::new|Vault::with_path|SecretCollector::new|NtSecrets'` 全仓 **16 命中**，其中**生产**仅 2 处 ——
  - `nt_shield_sandbox/mod.rs:501` `attach_default_vault()`：`Vault::new()` → 存 `Option<Arc<Vault>>`，供 `vault_env()` 注入子进程；
  - `nt_mcp_scan_secrets.rs:14`：`SecretCollector::new()`（**非** sandbox 门控的 MCP 扫描工具）。
  其余命中为 `nt_secrets` 自身 + 3 处 `SecretCollector` 测试 + `mod.rs:850` 测试夹具。
- **阻断 1（构造耦合，行为风险）**：`NtSecrets::new()` 同时构造 `Vault` + `Collector` + `Redactor`。扫描路径不需要 vault；若把 `nt_mcp_scan_secrets` 改走门面，会把「读 vault 主密钥/建 vault 文件」引入**只读扫描**路径（无 `NEOTRIX_VAULT_KEY` 时可能失败）⇒ 回归风险。
- **阻断 2（字段类型，非最小改）**：沙盒侧字段是 `Option<Arc<Vault>>`，而 `attach_vault(&mut self, Option<Arc<Vault>>)` 是公开 API；改存 `Arc<NtSecrets>` 需给门面加内层访问器或改签名 + 波及 `mod.rs:850` 测试。
- **裁决（形态待定，本轮不动代码）**：二选一 ——
  - (A) 给 `NtSecrets` 增 **scan-only 构造**（如 `scan_only()`，不建 vault），再挂 `nt_mcp_scan_secrets`；
  - (B) 门面加 `vault()` / `collector()` 访问器，沙盒与扫描各自取用组件（门面退化为聚合器）。
  ⛔ 不建议为「凑消费者」强改 `attach_default_vault`：只增间接层、零行为收益。
- 状态：`nt_secrets` 门面本身 153 行 + 测试齐全，`cargo check --features sandbox --lib` 本轮 **rc=0**；缺的是**形态决策**，不是代码。

### 10.10 审批层接线（C6 余项）实测：全局零生产调用

- **零调用证据（无截断枚举）**：`ApprovalManager` 全仓命中仅两类 —— 定义（`human_approval.rs` 17 处）与**重导出**（`l6_meta/nt_core_self/mod.rs:69`）。排除定义文件后 **生产调用点 = 0**；`resolve_mode` / `submit_request` 亦无外部调用（`self_ref_code.rs` 的 `submit_request` 是另一类型 `MutationRequest`，**非同一符号**）。
- **消费者缺位**：`seal/mod.rs:225` `request_approval_for_iteration()` 只用 `ApprovalRequestBuilder` **造请求并返回**；仓内无人接收后评估（`should_continue_with_approval` 仅 `matches!(Approved)`）。
- **同族命名**：`pub struct ApprovalRequest` 有 **2 个**定义 —— `l6_meta/nt_core_self/nt_human_approval.rs:38` 与 `l3_embodiment/nt_shield/nt_shield_approval/human_approval.rs:11`；`l6 mod.rs` 同时重导出两族（`:69` Manager/Policy/Builder/Decision · `:115` Config/Request/Result/Stats/Status）。
- **接线所需（非机械）**：① **策略源**（`PermissionMode` 从哪来）；② **交互通道**（无 headless 默认时 `Ask` 会阻断）；③ **存储位**（`seal` 的 `&self` 需 `Mutex<ApprovalManager>` 或注入）。⇒ C6「待接线」维持 pending，**形态决策未定前不动代码**。

### 10.11 吸收熔炼（cycle 2062 / 2063：8 条落盘）

- **队列**：`~/.neotrix/pending/` 与 `~/.neotrix/absorb/` 均无待吸收（仅 `.consumed`）。
- **落盘 8 条**（两轮；首轮 4 条被 domain 白名单拒收后改域补投）：
  - cycle **2062**（`sess_1792459027_d338c329`）：fmt 代清判据（NT-REPAIR）· ApprovalManager 零调用 ≠ 死代码（NT-GOVERNANCE）· 共享 TODO 不并改（NT-META）· 改判保留旧判（NT-META）。
  - cycle **2063**（`sess_1792459039_07e769cb`）：CI clippy 真因 `-D warnings`（NT-REPAIR）· check-runs 全腿取数法（NT-REPAIR）· 同名类型不表重复（NT-CORE）· 待接线先测形态（NT-SHIELD）。
- **域白名单实测**：合法域 = `NT-CORE / NT-MIND / NT-MEMORY / NT-WORLD / NT-ACT / NT-IO / NT-SHIELD / NT-META / NT-REPAIR / NT-GOVERNANCE / NT-NEXUS`；⛔ `NT-CI` / `NT-ARCH` 会被整条拒收（打印 `domain must be one of …`）。
- **route-verify**：**0 ghost / 151 routes**（吸收前 141）。
- **副作用（记实）**：absorb 自动触发 distill，向 `.neotrix/capability_registry.json` 写 4 条 iteration goals；该文件**同时含他窗未提交 WIP**（`git diff` +416 行，无法逐 hunk 归属）⇒ 本轮**不提交该文件**，归其所属窗口收口。

### 10.12 收工自查（本轮门账）

- `nt_worktree_gate.sh check`：**rc=4** —— 原因 = **2 个他窗 worktree 带未提交改动**（`/private/tmp/nt_fix75` 6 处 · `~/.local/share/opencode/worktree/97488a/verify1020` 5 处），均近 3h 有 `.rs` 改动且其一正在跑 `cargo test` ⇒ **非本窗创建，未动**（R-DISK-5：删前须 patch 兜底）。主树 `target` 61368M 属报告项（不影响退出码）。
- `nt_lock_audit.py`：**rc=0 / 可疑 0**（本轮动过 `.rs`：`3df0666ca` 的 fmt 代清 2 文件）。
- `check-silent-failure.sh --strict`：**rc=0 / PASS**（OPEN CONTRACTS 0/34）。
- `nt-handoff-hygiene.sh`：**PASS**（每次文档提交前复跑，共 4 次全绿）。
- 本窗提交（本地未 push，共 **10** 笔）：`3df0666ca` fmt 代清 · `819aa26ce` run-75 裁决 + clippy 归因 · `165ebf5c2` §10.9 NtSecrets · `4f89811c5` §10.10 审批层 · `379c1419b` §10.11 吸收 · `3c2c0c3ff` §10.12 门账 · `757165da7` CLIPPY-SWEEP 清单 · `1b04ffdf9` §10.13 勘误 · `c6bd50bd5` clippy 批 1 条数 · `c9318e078` §10.13 二次勘误 + §10.13a。其间他窗提交 `6822706d1`（pj 语料熔炼）插入，非本窗。归属自查：`git show --name-only` 逐笔核对 + `git log -S` 唯一命中。

### 10.13 环境事件：bench 第 4 次在 `neotrix` release 编译阶段 45 分钟近乎零推进

- **现象**：`01:09:34Z` 起，日志停在 `Compiling neotrix v0.23.0`，**45 分钟无新行**。
- **客观测量**（09:55–10:05 CST）：
  - 该次真实 `rustc --crate-name neotrix` 子进程 PID 16042：elapsed **46:08**、**平均 CPU 4.9%**（≈累计 2.3 分钟 CPU）⇒ 不是正常编译形态（同机健康 rustc 实测 27–38%）；
  - 磁盘 `/System/Volumes/Data` 余 **76 GiB**（82% used）、`target/` 60 G ⇒ 排除写满；
  - `sccache` 服务端 PID 36596 存活 14 分 < 我的客户端 46 分 ⇒ **期间被重启过**（事实），因果未证。
- **两次勘误（原判保留）**：
  1. 09:57 写「sccache 服务端 wedge」→ **证伪**：`sccache … rustc` 的 0% CPU 是**包装进程常态**（它在等子进程），不构成证据；
  2. 10:02 写「rustc 子进程 U 态 ⇒ 卡死」→ **过强**：§10.13a 校准显示**健康编译中的 rustc 也在 `R`↔`U` 间摆动**（同刻 27–36% CPU），`U` 只是瞬时 I/O 等待。⇒ **判据不是单次 state 采样，而是「CPU 累计量 + 日志推进」**。
- **新判（可下的结论）**：bench6 的 rustc 46 分钟只累计 ≈2.3 分钟 CPU 且零日志推进 ⇒ **异常停滞**；**根因未定**（不归因 sccache、不归因磁盘）。
- **处置**：只杀本窗 bench6 进程树（`15699/15705/16041/16042/16049/16050`，含 PPID=1 孤儿 rustc；U 态下 SIGTERM 不立即生效）；**未停共享 sccache 服务端**（会连带他窗编译失败）。第 5 次 `RUSTC_WRAPPER= cargo bench --no-run …` 直连重跑 —— 3 分钟内即见两个 rustc 子进程 avg **27–36% CPU**，说明直连路径正常推进（结果见 §10.14）。

### 10.13a 判活校准（可复用）

- 实测（macOS 26 / 本机）：`yes > /dev/null` → `R` / 96% CPU；`sleep 5` → `S` / 0%；**健康编译中的 rustc → `R` 与 `U` 交替 / 27–36% 平均**。
- ⇒ **单次 `ps` state 不能判卡死**（`U` 在正常 I/O/rlib 写入时也出现）；判据 = **avg %CPU 累计 × 日志是否长期零新行 × 同配置健康进程的参照值**。
- 首次判据若只写「U 态=卡死」，会误杀正在 link/写 rlib 的正常编译 —— 本窗已踩一次（§10.13 勘误 2）。

### 10.14 bench 第 5 次：46 分钟 avg ≈2.3% CPU（异常停滞）→ 已终止，五次均未取得 rc

- **命令**：`RUSTC_WRAPPER= cargo bench --no-run --bench act_c3 --bench memory_bench --bench repair_c3 --bench security_bench --bench shield_c3`（直连，绕 sccache）。
- **时间线**：`01:55:44Z` 起，3 分钟内两个 rustc 子进程 avg **27–36%**（§10.13 已记）；到 `02:43:15Z` 终止前，两者累计 CPU 仅 **4:52 / 4:54**（≈ avg **2.3%**），日志自 09:56（本地）起零新行，停在 `Compiling neotrix v0.23.0`。
- **同刻环境**：全机 **8 个** rustc 并发（他窗 `cargo test --lib` / `--bin neocode` 等）；他窗 PID 61475 的 rustc 也在编译 `neotrix` lib（elapsed 42 分钟）、持有 `target/debug/.cargo-lock` ⇒ 本窗并行 `cargo test` 只能 `Blocking waiting for file lock`。**归因**：不是 sccache（已直连）、不是磁盘（§10.13 已排除）；**观测强相关 = 共享工作区并发构建摊薄 CPU**，但按 §10.13a 口径，「根因」仍记为**未定**（无单独复现）。
- **处置**：`kill` 本 bench 树（`48610/49260/49292`），**rc=143**。⇒ **五次尝试均未取得 bench rc**（第 1–4 次见 §10.8/§10.13）。⛔ 不再重试第 6 次：同一环境重放期望收益为零，先让共享工作区空下来。

## §11 对话能力 → 自我循环：全链条审计与断链修复（2026-10-20）

### 11.1 五工具链路表（`entry/nt_mcp_server.rs`；`tools/list` 冻结 5 项）

| 工具 | 派发 | 实现 | 修复前持久化 | 修复后 |
|---|---|---|---|---|
| `consciousness_status` | `tools_call_result` → `consciousness_view("status")` | `entry/consciousness.rs` + CORE 快照 | 只读 | 不变 |
| `consciousness_tick` | 同上，`("tick", cycles)` | CORE 生长 + `persist_snapshot` → KB `consciousness/core` | **直接落盘** | 不变 |
| `web_search` | `tool_dispatch` → `WebSearchTool::search` | `l2_perception/nt_world/nt_world_search.rs` | **零** | `nt_web_observations::ingest` → KB `Source` 节点 |
| `web_fetch` | `web_fetch_text_blocking` | `l1_action/nt_io/nt_web_tools.rs` | **零** | 同上 |
| `web_act` | `web_act_blocking`（CDP 单例） | 同上 | **零** | 同上 |

### 11.2 修复：断在哪、接到哪

- **断点**：`web_*` 的成功结果只作为 `content[0].text` 回给模型，派发不写任何存储 ⇒ 对话期研究对自循环**完全不可见**。（背景环的 web 研究走 `nt_capability_compose::absorb_research_findings`，只在好奇心触发时走，与对话工具是两条路。）
- **接法**（新增 `l4_emotion/nt_memory/nt_web_observations.rs`）：成功的 `tools/call` → `ingest(kind, subject, url, text)` → **原生 `rusqlite::Connection`** 写 `nodes`（+FTS）：`insert_or_get_node(title="web:<kind>:<subject>", NodeType::Source, snippet ≤4096 chars, url, domain="nt_mcp_web")`。
- **入账点在传输边界** `serve_stdio`（不是 `tool_dispatch`）：派发保持纯函数 ⇒ 既有单测（含 `web_act_reset` 成功路径）**零 KB 副作用**。
- **自循环通道**（复用，未加字段）：下一 tick `kb.stats().total_nodes` → `tree.soil.kb_node_count` → `DataFoundation::data_nourishment_factor`（`lifecycle.rs`，KB 项 = `(nodes/1000).min(0.5)`）→ 果实 `quality = base_quality * data_nourishment`。
- **量级诚实**：单条观测 ≈ **+0.001** 养料因子；本接线的价值是「可见」而非「即时增幅」，显著效果需观测累积。
- **去重**：`insert_or_get_node` URL 优先、否则 `(title, type)` 复用 ⇒ 同 query/url 不膨胀。
- **为何不用 `kb.write_memory_entry`**：daemon 长期持有 KB 跨进程 flock 时，`kb_locks::lock_before_write` 有界重试后返回 `KB exclusive lock unavailable`，写入被**静默跳过** ⇒ 观测在真实部署里会永久丢失（本地单进程测试看不出来）。改用**与 CORE 快照落盘同一先例**（`consciousness_core/kb_persistence.rs::open_kb`：原生连接 + `busy_timeout(5s)` + `schema_initialize`），跨进程并发交给 SQLite 自身文件锁串行化。只落主库 `nodes`（+FTS），不走 SVAF/GraphRAG/版本链 —— 观测节点是**证据存根**，不是知识提炼产物。
- **路径单点**：`KnowledgeBase::open(None)` 里内联的 profile 路径规则抽成 `kb_core::default_db_path()`（`NEOTRIX_HOME` 优先，否则 `$HOME/.neotrix`；`open` 与本模块共用）⇒ 不再有第二份拷贝漂移。

### 11.3 审计发现（未修；文件正被他窗占用，见 11.4）

1. **`recent_event_count` 名不符实**：`core.rs` 里恒等于 `mars_system1_activations + mars_bridge_hits`（MARS 事件），不是「最近事件」。
2. **`compliance_execution_count` 名不符实**：恒等于 `governance_constitution_count`（宪法条数），不是「执行次数」。
3. **`wiki_page_count` 是死输入**：生产代码零赋值（全仓仅测试夹具 `nt_core_consciousness_tree.rs` 赋值），`DataFoundation::health()` 因此固定缺 1/4。
4. **后台树果实不流入 SEAL**：`nt_consciousness_tick.rs` 里 `brain._consciousness_fruits = new_fruits;` 被注释，注释理由成立（BMonitor 无该字段，字段在 SEAL `self_iterating` brain 上）⇒ 需要 BMonitor→SEAL 的显式通道（跨模块）。
5. **后台树不落盘**：`persist_snapshot` 只被 CORE 调用（`consciousness_core/core.rs`）；600s 后台树的 phi/趋势不跨进程存活。
6. **`tree.kb` 在树模块零读取**：`lifecycle.rs` 无 `.kb` 命中（grep 全量 0）⇒「树持有 KB」目前只是结构位。
7. **只写键**（测绘结论，子代理只读、本窗未逐键复核）：`gold_standard` / `phi_report` / `trends` / `conversation` / `blind_spots`。

### 11.4 本窗边界（为什么 11.3 的 3–7 不顺手修）

- `consciousness_core/core.rs`、`nt_consciousness_tick.rs`、`entry/consciousness.rs`、`l5_cognition/mod.rs` 在 2026-10-20 上午**正被他窗编辑**（`find -mmin -20` 命中；diff = recursive-harness 内化 51 行）⇒ 按「文件归属约定」不碰。
- 本窗只动 3 个干净文件：`crates/nt-design-tokens/src/nt_color.rs`、`neotrix-core/src/entry/nt_mcp_server.rs`、`l4_emotion/nt_memory/{mod.rs,nt_web_observations.rs}`。

### 11.5 验证（本轮实测）

- `check-token-drift.py`：**PASS / 允许集 94 色 / 生产表面零漂移**（新增 `RAKAZO_EVENT_TAG_COMPUTER #5b8fe0` / `RAKAZO_EVENT_TAG_RECORD #d27a3f`；与 `ALL_PRIMITIVES`、hex↔rgb 表同步，92→94）。
- `check-layer-deps.sh --strict`：**PASS / 0 violations**（新模块只消费同层 `nt_memory_kb`）。
- `nt_lock_audit.py`：**0 可疑**。
- `check_capability_liveness.py`：**rc=0**。
- `check_unwired_spec_ratchet.py`：**190**（基线 191，可收紧 1）。
- `check-silent-failure.sh --strict`：**1 new**，位置 `nt_io_neocodex/provider.rs:274` = **他窗 WIP**（`find -mmin -20` 命中）⇒ 非本窗引入；本窗新增代码零命中。
- 单测：`nt_web_observations` 5 例（截断/标题/首写/去重/domain）+ `nt_mcp_server` 观测解析 4 例（search/fetch/error/空 subject）。**执行结果见 11.6**。

### 11.6 构建/测试结果

**环境**：主工作树含他窗未跟踪文件 `neotrix-core/src/l5_cognition/nt_core_recursive_harness.rs`（自身类型错，`&[String]` vs `&Option<Vec<String>>`）⇒ 主树 lib 不可编译。故验证在**干净 worktree** 做：

```sh
git worktree add --detach $T/nt_verify_wt c49f961aa   # 本窗改动拷入（5 文件 + 1 新增）
CARGO_TARGET_DIR=$T/nt_check cargo check -p neotrix --lib
```

| 项 | 结果 |
|---|---|
| `cargo check -p neotrix --lib`（干净 worktree，含本窗全部改动） | **rc=0**（18m18s，冷 target） |
| `cargo check -p neotrix --bin neotrix` | **rc=0** |
| `cargo test -p neotrix --lib nt_web_observations`（5 例） | **5 passed / 0 failed**（rc=0，11:57:51） |
| `cargo test -p neotrix --bin neotrix observation_of`（4 例） | **4 passed / 0 failed**（rc=0，0.00s） |
| `cargo test -p neotrix --test nt_mcp_server_e2e web_act_success_lands_observation_in_kb` | **1 passed / 0 failed**（rc=0，2.01s） |

**首轮 lib test 曾 rc=101（非代码错）**：`sccache: Compile terminated by signal 9` ——
同时有 3 个他窗 rustc（RSS 0.77/1.16/1.25 GB）在编，16 GB 机器只剩 ~126 MB free
⇒ macOS 杀进程。他窗停下后 8.2 GB free，同命令复跑 **5 passed**。⇒ 判据：
`signal 9` 先查并发编译内存，别当代码缺陷改。

**e2e 断言内容**（真二进制全链条）：stdio 帧 `web_act{"action":"reset"}` →
`isError=false` → `serve_stdio` 观测入账 → 子进程退出后父进程打开同一 KB，
`stats().by_domain` 含 `nt_mcp_web` 且计数 ≥1。

**注意（复跑必读）**：
- 主树 `target/debug/.cargo-lock` 被他窗持有 ⇒ 任何 `cargo test/check` 会 `Blocking waiting for file lock`；必须用**不同 `CARGO_TARGET_DIR`** 或干净 worktree。
- `nt_verify_wt` 与 `$T/nt_check` 是临时物，收工须 `git worktree remove`，禁手删目录。
- `nt_build_lock.sh` 被其他窗口用于串行化主 target，本 worktree 验证**不经过它**（独立 target dir，互不阻塞）。

### 11.7 状态板（实时；最近更新 2026-10-20 12:00）

| 项 | 状态 | 证据 / 位置 |
|---|---|---|
| token 色登记（`RAKAZO_EVENT_TAG_*`） | ✅ 已提交 `33e044e55` | gate PASS / 允许集 94 / `cargo test -p nt-design-tokens` 9 passed |
| MCP 观测入账（代码） | ✅ 已提交 `6e6ca15eb` | 5 文件 +384 −22 |
| MCP 观测入账（验证） | ✅ **全绿**：lib check rc=0 · bin check rc=0 · 5+4 单测 passed · e2e 1 passed | §11.6（首轮 lib test 的 signal 9 是并发 OOM，非代码错） |
| handoff §11 全链条审计 | ✅ 已提交 `a9bc1ac3b` | attest digest `8617c0ed1778`（随后 §11.6/§11.7 回填会重 stamp） |
| 经验吸收 | ✅ cycle **2064** / 6 分支 | `neotrix-experience list --cycle 2064`；route-verify 0 ghost / 173 routes |
| unwired-spec 基线 | ✅ 已收紧 191→190 并提交 `5a4a420c9` | 逐文件证据 + 变异自检（189 ⇒ FAIL rc=1；190 ⇒ PASS rc=0） |
| clippy 126 条清账 | ⛔ 未开始（需专用窗口 + 内存空闲） | `docs/architecture/misc/audit/CLIPPY-SWEEP-2026-10-20.md` |
| `NtSecrets` 接线 | ⛔ 待选形态 A（scan-only 构造）/ B（组件访问器） | §10.9 |
| `ApprovalManager` 接线 | ⛔ 待三前提：策略源 / 交互通道 / 存储位 | §10.10 |
| 11.3 的 3–7（意识树缺陷） | ⛔ 他人文件，未动 | §11.4 |

**副作用留痕（诚实）**：`neotrix-experience absorb` 自动蒸馏时两次各向
`.neotrix/capability_registry.json` 写入 2 条迭代目标（共 4 条；"意识体觉醒 → meta_cognition"）。
该文件**含他窗未提交 WIP（+416 行）** ⇒ 本窗既未提交也未回退（回退会毁他窗 WIP）；
若他窗提交时看到多出的 promote，来源即本条。

### 11.8 收工自查（§11 轮）

**本窗提交（全部 `--only`，均已 `git log -S` 自查归属；未 push）**

| 提交 | 内容 |
|---|---|
| `33e044e55` | token 色登记（允许集 92→94） |
| `6e6ca15eb` | MCP 观测入账（5 文件 +384 −22，含 e2e） |
| `a9bc1ac3b` | handoff §11 全链条审计 |
| `62f92ca22` | §11.7 状态板 + 经验吸收 cycle 2064 |
| `5a4a420c9` | unwired-spec 基线 191→190（逐文件证据 + 变异自检） |
| `1d25b4db7` | §11.6/§11.7 实测回填（验证全绿） |

**清理**
- 验证 worktree `$T/nt_verify_wt` 已 `git worktree remove --force`（删除前逐文件
  `diff` 与主树相同）＋ `git worktree prune`；临时 target `$T/nt_check`（5.0 GB）已删。
- `git worktree list` 仅剩 3 个他窗 worktree（`nt_fix75` / `verify1020` / `d3verify1020`），未动。

**门账（本轮实测，改 `.rs` 后复跑）**
- `check-layer-deps.sh --strict`：PASS / 0 violations
- `nt_lock_audit.py`：可疑 0
- `check-silent-failure.sh --strict`：**PASS**（0 new；此前 1 new 的他窗 WIP 已由他窗修掉）
- `check_tool_entrypoints.py`：rc=0
- `check_unwired_spec_ratchet.py`：190 = 基线 190，rc=0（变异自检：189 ⇒ FAIL rc=1）
- `check-token-drift.py`：PASS / 94 色
- `nt-handoff-hygiene.sh`：**rc=1** —— 他窗 `handoff-harness2-2026-10-20.md`
  未入 `docs/sessions/README.md`（该文件 mtime 1 分钟前仍在写 ⇒ 不代改）
- `nt_worktree_gate.sh check`：**rc=4** —— 3 个他窗 worktree，其中 `d3verify1020`
  带未提交改动且不在任何提交里（禁代删，需其 owner 处理）

**下一窗优先级（未被阻塞的）**
1. clippy 126 条：需专用窗口 + 内存空闲（本轮已实证并发编译会 OOM signal 9）。
2. `wiki_page_count` 死输入：结构在 `types.rs`（clean），但唯一生产填充点在
   `nt_consciousness_tick.rs`（他窗文件）⇒ 解阻条件 = 该文件 owner 停止编辑。
3. `recent_event_count` / `compliance_execution_count` 改名或补真实来源：同上文件。

**本轮教训（已入 KB cycle 2064，7 条）**
KB flock 静默跳过 · 共享树验证法 · `git add -N` · 管道吃退出码 ·
快照字段名不符实 · 同名≠同一符号 · `signal 9` = 并发编译 OOM。

---

## §12 后续任务清单（2026-10-20 12:0x 状态快照 + 完整清单）

**清单正典（新）**：`docs/architecture/misc/roadmap/FOLLOWUP-TASKS-2026-10-20.md`
—— 状态快照（git/门/TODO 17 条/意识树归属）+ **6 组 33 条**后续任务
（A 可立即执行 7 · B 需专用窗口 8 · C 需他窗配合 4 · D 需用户裁决 6 · E 治理 8），
另加 **F 组「他窗声明未做」跨窗登记（5 窗）** 与 **跨窗矛盾登记 4 条（§2.7）**，
每条附「可机检判据 + 证据位置 + 归属/阻塞」。

**⛔ 勘误 §11.8 的「他窗文件」判断（12:0x 复测推翻，保留原判不删）**：
§11.8 写「`wiki_page_count` 唯一生产填充点在 `nt_consciousness_tick.rs`（他窗文件）⇒
解阻条件 = 该文件 owner 停止编辑」——**12:0x 复测该判断已过期**：
下列 7 个文件**全部 clean 且 15 分钟内无改动**（他窗已提交并收手）：

```
consciousness_core/core.rs · consciousness_core/kb_persistence.rs
nt_core_consciousness_tree/{lifecycle.rs,types.rs}
nt_mind_background_loop/handlers_consciousness/nt_consciousness_tick.rs
l5_cognition/mod.rs · entry/consciousness.rs
```

⇒ §11.3 的第 3–7 条（`wiki_page_count` 死输入 / `recent_event_count` 与
`compliance_execution_count` 名不符实 / 后台树不落盘 / BMonitor→SEAL 果实通道 /
`tree.kb` 零读取）**现已可执行**，归入清单 A 组。
（判断依据：`git status --porcelain -- <file>` 全空 + `find <file> -mmin -15` 全 0；
⚠️ 开工前仍须按「文件归属约定」复测，因他窗历史上改过这些文件。）

**门表快照（12:0x 复跑）**：layer-deps PASS · lock-audit 0 · silent-failure PASS ·
entrypoints 0 · unwired 190=基线 · token-drift PASS 94 · capability-liveness 0 ·
plugin-manifest PASS(28) · `nt-handoff-hygiene` **rc=1**（索引缺 2 条，他窗文件仍在写）·
`nt_worktree_gate` **rc=4**（3 个他窗 worktree）· `nt_find --audit` 99 tasks 全存在。

**分支已分叉**：本地 ahead **75** / behind **26**（远端含 Windows 移植根除、meta-gate
修复、run-77 审计等 26 笔）⇒ ⛔ 规则 never push，本窗只提请用户裁决合并策略
（清单 D6/E1）。

> **⛔ 勘误（12:2x 实测推翻上面这句）**：「远端 26 笔」是**陈旧本地追踪 ref**
> `origin/feat/multi-agent-absorb-2026-10-08` 的假象。真实远端
> `git ls-remote --heads origin` **只有** `main`(d06af4d) 与 `gh-pages`(b3971ef)
> —— GitHub 端已按 2026-10-20 用户硬规改为**只保留项目介绍内容**（docs-only 仓），
> 本地分支**只作本地开发、禁止 push**（repo-local `push.default=nothing` +
> 该分支 upstream 已删）⇒ **分叉/合并议题自动消失**，不是待裁决项。原判保留不删。

**TODO.yml 17 条**（唯一任务数据源，正典）已按 id/status/priority 抄入清单 §2 背景；
另发现 **路线文档的 4 条 P0 未收录进 TODO.yml**（`DeadCodeFitness` / `ArchLayer` /
`content_omitted` / 三套层词汇）⇒ 「唯一任务数据源」与路线文档不一致（清单 E2）。

---

## §13 执行轮（2026-10-20 12:2x–12:5x）：A 组落地（A1/A2/A3/A6 + A7 复核）

执行对象 = §12 指向的清单 `docs/architecture/misc/roadmap/FOLLOWUP-TASKS-2026-10-20.md` 的
A 组。本轮 **落地 4 条 + 复核 1 条 + 转出 1 条**。

### 13.1 A1 ✅ `wiki_page_count` 死输入接线

- **缺口**：`DataFoundation::wiki_page_count` 生产零赋值（唯一赋值在测试夹具
  `nt_core_consciousness_tree.rs:853`）⇒ `health()` = (nodes+embeddings+wiki+constitution)/4
  固定上限 **0.75**。
- **接法**：`KnowledgeStats::count_of_type(node_type)` 新方法（`nt_memory_types.rs`）
  → 意识 tick 用 `soil_from_kb_stats()`（**纯函数**）从 `kb.stats().by_type` 取
  `"wiki_page"` 分桶（`NodeType::WikiPage.as_str()`）→ 写 `tree.soil.wiki_page_count`。
- **零新增**：不新增查询、不新增表、不改 KB schema、不新增依赖。
- **顺带修**：`total_nodes/total_edges/crawl_pending` 原来直接 `as u64`（负数会回绕成巨大值）
  ⇒ 改为 `.max(0)` 夹取。
- **测试**：tick 文件新增 3 例（wiki 计数进土壤 / 缺项记 0 / 负数夹取）。

### 13.2 A2/A3 ✅ 三个「名不符实」计数字段：**删而不改名**（含决策依据）

- **事实**：快照里**已有**真值字段 —— `mars_system1_activations` / `mars_system2_iterations` /
  `mars_bridge_hits` / `governance_constitution_count`。而 `recent_event_count`（= S1+桥接）·
  `compliance_execution_count`（= 宪法条数）· `constitution_check_count`（= S2 迭代）
  三个键**既名不符实、又与真值字段完全重复**，且挂在 mislabeled 的 `harness` 块里。
- **决策**：**删除**三个字段（Rust 快照 + MCP 载荷），**不是改名**。依据：
  ①仓内**零消费者**（`rg -n 'recent_event_count|compliance_execution_count|constitution_check_count'`
     无截断枚举 ⇒ 只剩 l0 平行死类型 + 注释）；②真值已在载荷的 `mars` / `governance` 块里
  （`entry/consciousness.rs` status 载荷 148–157 行），删除**不丢信息**；
  ③「改名」会造出第四个重复字段 ⇒ 与「冗余清理」方向相反。
- **载荷变更**：`harness` 块整体删除；`shadow_instance_count`（唯一真值：迷雾>0.8 的分支数）
  提到顶层；`tick` 载荷补 `mars` / `governance` 两块（此前只有 status 有 ⇒ 顺带补齐口径）。
- **兼容性**：三个旧字段都是 `#[serde(default)]`，删除后**旧快照反序列化不受影响**
  （serde 忽略未知键；新键缺省即 0，下个 tick 即恢复）。
- **同步**：`plugins/skills/root/recursive-harness/SKILL.md` 里「`CoreSnapshot.harness` 统计的是
  它的事件数」这句**本身就是假的**（该块装的是 MARS/治理计数）⇒ 已改为勘误说明，
  并保留「⛔ 不要把两个同名 harness 合并」的告诫。

### 13.3 A6 ✅ `tree.kb` 死字段退役

- **事实**：`ConsciousnessTree.kb: Option<Arc<KnowledgeBase>>` 只有一处赋值
  （`lifecycle.rs` 构造器 `kb: None`），**零读点**（`rg -c '\.kb\b'` 在树模块 = 0）；
  它的文档却宣称「when present, the tree loads branch nodes and injects health metrics」
  —— 全仓**不存在** `inject_kb_health` 函数（`rg -n 'inject_kb_health'` 只命中注释）。
- **处置**：删除该字段（含随之无用的 `Arc` / `KnowledgeBase` import 与构造器初始化）；
  `Branch.kb_health` 字段保留但**改注释说实话**（注入器尚不存在，单独填值属自欺）。
- **未做（转记）**：`l0_substrate/nt_core_consciousness_types.rs` 里的**平行死类型**
  `CoreSnapshot` 仍带同样三个说谎字段名 —— 该类型生产零使用（只导出 `IITPhiCalculator`），
  属独立清理项（清单 E 组候选），本窗不半清理。

### 13.4 A7 ✅ 只写键逐键复核（结论 + 方法论勘误）

- **口径**：`kv_set/kv_put` 与 `kv_get/kv_list/kv_scan/scan_values` **全枚举，且先剥注释** ⇒
  **写 47 键 / 读 13 键 / 字面量只写 40 键**。
- **⛔ 方法论勘误（对我在 §11.3 写的「只写键」映射的修正）**：
  - 先前映射把 `conversation` 列为「只写键」—— **是对的**；中途我曾据一次
    「读 1」改判为「不是只写键」，那次读点**来自注释里的 `kv_get`**（`types.rs:64`
    的文档注释）⇒ **假读点**。教训：**grep 计数必须先剥注释**，否则注释里的示例代码
    会伪造读点（与「裸 grep 不构成证据」同族，但更隐蔽）。
  - 第二个警告：**字面量匹配会高估「只写」** —— 全仓有 **96 处动态键**调用
    （键非字面量，如 `kv_get(conn,"consciousness",branch_key)`、`kv_get(&conn,ns,"hub")`），
    它们可能读回上述任意键 ⇒ 「只写」结论**必须逐键核动态读点**后才成立。
- **意识域只写候选 9 个**（转 A8 逐个处置）：`gold_standard`（`nt_awareness.rs:91`）·
  `phi_report`（`:73`）· `trends`（`:102`）· `blind_spots`（`:136`）· `intra_reflection`（`:169`）·
  `conversation`（`:117`）· `write_guard_audit`（`nt_audit.rs:371`）·
  `experience`（`nt_core_rule_memory.rs:1067`）· `rule`（`consciousness_bridge.rs:304`）。
- **处置方向（待定）**：这 5 个 awareness 报告键（phi_report / gold_standard / trends /
  blind_spots / intra_reflection）每 tick 写一次却无 Rust 读点 ⇒ 候选处置 =
  **在 MCP `consciousness_status` 载荷里露出**（让写有读者）或**停写**；二选一需先量
  「写放大」的代价（每 tick 一次 JSON 序列化 + KV 写）。

---

## §14 执行轮 II（2026-10-20 12:4x–13:5x）：核心建议 C6 余项 + A4 落地

执行对象 = 「核心建议」清单（§9.7 #1 / §10.6 #2–#3）+ 任务清单 A4。
本轮落地 **C6 余项 2 条（NtSecrets / ApprovalManager）+ A4**，并重试 **bench（第 6 次）**。

### 14.1 C6 #1a：`NtSecrets` 形态 A + 生产接线（`4b90fec83`）

- **§10.9 的「不可机械接线」正解**：加 `NtSecrets::scan_only()` —— 只装配「检 + 遮」，
  **不建 Vault**（无密钥材料、无文件副作用）；存/取/撤在此形态**明确报错**（⛔ 不静默）。
- **接线对象** = 已存在的生产工具 `scan_secrets`（`nt_shield_mcp_security` 工具面，
  本身不门控）⇒ 门面从「零消费者」变成真实入口（「导出 ≠ 接入」）。
- **解除 `sandbox` 门控**（`shield_core/mod.rs`）：门控在 `sandbox` 时门面在**默认构建**
  里根本不存在 ⇒ 接线无法被 CI 覆盖。依赖代价为零（`vault` 的 aes-gcm/sha2/rand 本就
  **非可选依赖**且同样不门控）。`check-feature-gates.sh --list` rc=0。
- 测试 3 例：无密钥库 / 存取撤报错 / 检+遮仍可用。

### 14.2 C6 #1b：`ApprovalManager` 三前提 + 人类交互通道（`4b90fec83`）

- C6 判定「7 方法待接线且**不可删**」（删则 `PermissionMode` 变新 ZERO 条目、门判红）。
  本轮补齐三前提：

  | 前提 | 实现 |
  |---|---|
  | 策略源 | KB `kv_store("approval","policy")`，缺失/坏 JSON ⇒ 回落 `ApprovalPolicy::default()` |
  | 存储位 | KB `kv_store("approval","state")`（待审 + 已完 + 决策） |
  | 交互通道 | **CLI `neotrix approval request｜list｜approve｜deny｜policy`**（人在终端里提交/查看/裁决） |

- **层归属教训**：适配器首版放在 L3（`nt_shield_approval/approval_store.rs`）⇒ 被
  `check-layer-deps.sh --strict` 判红（L3 不得引用 L4 的 KB）⇒ 按 AGENTS.md
  「改跨层引用的唯一合法通道是**消费方自己那层**的 facade」迁到 `entry/approval_store.rs`
  （entry 只向下消费）⇒ 门复跑 0 violations。
- **时间语义**：`ApprovalRequest` 用 `Instant`（无 epoch 参照）⇒ DTO 存
  `age_ms + timeout_ms`，恢复时反推 ⇒ **超时判定不被重置**（重启不会把陈旧请求
  变成新鲜请求）。
- **不是第二套审批权威**：L6 `ApprovalEngine`（经 L1 facade）仍是动作裁决权威；
  本轮只承载 L3 `human_approval` 那一套「请求生命周期 + watching/grace」语义。
- 测试 3 例：策略往返 / 状态往返 / 复原后仍按原超时判过期。

### 14.3 A4：后台树跨进程存活（`4b90fec83`）

- **缺口**：600s 后台 tick 的 phi/趋势不落盘（`persist_snapshot` 只被 CORE 调用），
  后台树进程重启即从零开始。
- **接法**：独立键 `consciousness/background_tree` —— **不与 CORE 树的
  `consciousness/core` 抢键**（那是**另一棵树**，共键会互相覆盖）；
  tick 生长后落盘；**首次 tick 惰性复原**（构造器不做 KB I/O，避免每个实例碰真库）。
- 与本轮 A7 教训一致：**写必须有读** —— 这里的读侧就是下次 tick 的复原。

### 14.4 bench 第 6 次尝试：**仍未取得 rc**（本轮终止）

- 换用「干净 worktree @ `c79c71ec8` + 独立 `CARGO_TARGET_DIR`（release）」重跑
  `cargo bench --no-run`（5 目标：act_c3 / memory_bench / repair_c3 / security_bench /
  shield_c3）⇒ 编到 582 个 crate 后被**本窗主动终止**（13:02），原因：与本窗验证构建
  并发时机器只剩 **121 MB free**（3 个并发 rustc 已实证 OOM `signal 9`）。
- 终止后内存回到 6.3 GB ⇒ 验证构建随即全绿（**并发编译是本仓 OOM 的主因**）。
- ⇒ **六次均未取得 bench rc**；结论不变：**bench 需独立机器/低优先级专用窗口**，
  不可与本仓其它构建并发。

---

## §17 建议 2 执行：clippy 126 清账（两笔，126 → 3）

按裁决书 **R1**（`ADJUDICATION-2026-10-20.md`）执行，条件全部满足后才动手：
单窗专做 · 提交时 **87/87 文件 clean**（实测；唯一例外是执行中途被他窗接手的
`nt_crystal_core/consciousness.rs`）· 机器可改批与人工批**分两笔提交** ·
验证一律用 `RUSTFLAGS="-D warnings"`（裸跑 rc=0 是假绿）。

| 批次 | 内容 | 提交 |
|---|---|---|
| 机器可改批 | `cargo clippy --fix` ⇒ 43 条（126 → 83），27 文件，+78/−118 | `d32d49aac` |
| 人工批 | 76 降序 `sort_by` → `sort_by_key(Reverse)` ＋ 3 `manual_checked_ops` → `checked_div` ＋ 1 冗余括号 ＋ 1 德摩根 ＋ 1 `while let` ＋ 1 `await_holding_lock`（**单点 allow + 理由**）⇒ 83 → 3 | `7d69e70ef` |

**验证（干净 worktree @HEAD+本批）**：`RUSTFLAGS="-D warnings" cargo clippy --no-deps -p neotrix --lib`
⇒ **rc=0**；`cargo test -p neotrix --lib` ⇒ **14395 passed / 0 failed**（41 ignored，66.39s）
⇒ 76 处排序改动**未破坏任何依赖次序的测试**。

**⛔ 余 3 条**：`nt_crystal_core/consciousness.rs`（三处降序 `sort_by`）—— 执行时该文件
正被他窗 WIP 占用（+347 行「第六意识层」在途）⇒ 不代改、不夹带。
⇒ **CI clippy 腿要真全绿还差这 3 条**，他窗提交后按同一手法补即可。

**⛔ 途中的一次自纠（方法论）**：批量改写脚本首版把 `kb`（b 侧表达式）与 `ka`（a 侧表达式）
直接比较，**漏剥 `a.`/`b.` 前缀** ⇒ 76 处全部被跳过（0 改写）；第二次跑仍错（`kb` 实为
`b.score` 含前缀）⇒ 第三次剥前缀后才命中 71 处。教训：**批量改写必须先做「匹配数自检」**
（本窗：可机械改写 71 / 需人工 5），否则会「静默跳过 0 处」而不报错。

---

## §18 剩余核心建议队列（交棒；2026-10-20 15:1x 实测状态）

裁决书 `ADJUDICATION-2026-10-20.md` 的 9 条建议，已执行 3 条（建议 1 / 2 / 9 的 F9+R8），
余下按「阻塞类型」分列，**每条带落点与判据**（下一窗可直接接）。

| 建议 | 落点 | 判据 | 阻塞 / 波次 |
|---|---|---|---|
| **建议 2 余条** | `neotrix-core/src/l5_cognition/nt_crystal_core/consciousness.rs`（降序 `sort_by`；**行号与处数都会随他窗改动漂移**：15:1x 复测已从 3 处变 7 处 `sort_by`） | `RUSTFLAGS="-D warnings" cargo clippy --no-deps -p neotrix --lib` ⇒ **rc=0**（CI clippy 腿真全绿） | ⛔ 该文件仍被他窗编辑（15:5x mmin15=0 但仍脏）⇒ 不代改、不夹带。⛔⛔ **接手时的陷阱（已实测识别）**：其中 **`partial_cmp` 的两处不能机械改** —— `b.1.partial_cmp(&a.1).unwrap_or(Equal)`（NaN 视为相等）≠ `sort_by_key(Reverse(f64))`（NaN 走 f64 全序、最大）⇒ 须人工选 `total_cmp` 或**带理由的 allow**；其余 `.cmp()` 的降序处可机械改 `sort_by_key(\|b\| Reverse(b.K))` |
| **建议 3** ✅（四格全部有结论） | ①**N3 已做**（`4375994d9`）：子会话门继承父会话档位上限（`Preset::rank`/`narrowed_to` ＋ `NtAgentGate::with_cap`）—— 关掉「父=plan ＋ 子=general ⇒ 子比父宽」的真实提权路径。②**D7 改判不接线**：缺 deny 源（`PermissionSystem::set()` 零调用方；配置用 Claude 名 `Bash`/`Exec` 与 agent 小写名不同名空间）⇒ 只加 retain 是**假接线**（永不命中）⇒ 按本窗「不做清单：零消费者硬接」维持不接线。③**OC-7 改判记账**：画像表**已被读**（子会话 `effective_steps`）⇒ 主会话需 L5 动态 cap（构造期门恒 0，静态接线无效）⇒ 量级 M，降级记账。④**F7 已关**（`1264a0dd9`，12:20）：`nt_crystal_serve.rs::real_main` 已调 `register_all_crystal_plugins()`；`nt_registry_audit.py` PASS（71/71/71/71）⇒ 裁决书该判陈旧 | 判据：N3 的 `Preset::narrowed_to` 单测（2 例，已绿）＋ TUI 回归钉 `child_gate_cannot_widen_beyond_parent_preset`（**已入库未在本窗执行**：lib-test 构建被 8 个并发 rustc 挤占，内存 296MB free ⇒ 主动终止验证链） | ⚠️ 勿并发编译（本窗实证：并发 rustc ⇒ OOM `signal 9`） |
| **建议 4** ✅ | `TODO.yml` 登记 4 条 P0（`DeadCodeFitness` / `ArchLayer` / `content_omitted` / 三套层词汇） | `nt_molt.py --check` rc=0 且 `total_items` 同步 |✅ **已登记**（`3adcae773`）：4 条各带代码面复核证据（rg 命中数/文件数）+ 修法方向 + **勿删理由**；total_items 26 → 30；`nt_molt.py --check` rc=0。⚠️ 该笔同时含他窗未提交的 TODO.yml WIP（+12 条 headroom/trade/github 票，mmin>20 未再改动）⇒ 按 AGENTS「要么移出工作树要么**说明**」取说明路径，其内容**一字未改** |
| **建议 5** ✅ | 新门 `plugins/scripts/ops/check-hooks-consistency.py`（`dde24fb6f`）：E(枚举 33) == W(声明接线 6) + L(留表 27)，四源交叉校验 | 门自测两态（`--selftest` 10 夹具：8 死态判红 / 2 活态判绿）＋ 真仓变异探针（临时副本加 `BrandNewEvent` ⇒ rc=1）＋ ci.yml `check:` job 显式两步接线 | ✅ 已落地并接线（⛔ 不登记 gate-registry.tsv：该表只消费 check-*.sh） |
| **建议 6** | 真机格 T1-2/T1-3/T1-4/T1-5/T2-3/T6 ＋ 桌面 NSOpenPanel 探针（D3/D4） | 逐项贴命令输出（截图不算） | 环境类（需物理终端/鼠标） |
| **建议 7** | bench 5 目标 `--no-run` rc | rc=0 | ⛔ 需独立机器/低优先级专用窗；本机 16 GB 与验证构建并发必 OOM（已实证 6 次） |
| **建议 8** | 贸易上线前 P0 前置（金额整数化/汇率快照/收货原子性/幂等） | 业务链 E2E 绿 ＋ 三缺口闭合 | 贸易窗收敛后**新窗口**接手（`nt_trade_*` 正脏） |

**本轮新增教训（已入 KB cycle 2067 之外的补充，写在这里）**
- **批量改写必须先做「匹配数自检」**：本窗脚本首版漏剥 `a.`/`b.` 前缀 ⇒ 76 处**静默跳过**
  （0 改写、无报错）；第三版才命中 71 处。⇒ 任何脚本化批量改动，先打印
  「可机械改 N / 需人工 M」再动手，N=0 即停。
- **基线是行号键 ⇒ 行号平移会产生假 NEW**：clippy 改写与 `nt-unwired-spec` 标记都动了行号 ⇒
  `check-silent-failure` 把既有站点判成「2 new」；`--update-baseline` 会**清空「勿删理由」**
  ⇒ 必须手工把理由文本补回（理由缺失时门报 `OPEN CONTRACTS 2/34`）。

---

## §16 neocode 成熟度复核 + 后续任务总表（2026-10-20 12:1x–14:2x）

**新正典**：`docs/architecture/neocode/NEOCODE-MATURITY-REFRESH-2026-10-20.md`（233 行）
—— 对 `NEOCODE-MATURITY-AUDIT-2026-10-16.md`（3.7/5）的**代码面复核**，
并把散在 6 份文档的 neocode 待办汇成一张总表。

- **今日评分 ≈ 4.0／5**（10-16 为 3.7）：D1/D3/D4/D5/D6 = 4，D2/D7 = 3。
- **代码面基线**：`nt_io_neocodex` 22 文件/5,422 行/69 测；`nt-neocode-rules` 43 文件/16,676 行/**489 测**；
  bin `nt_neocode.rs` 4,515 行/21 子命令；TUI 宿主 `nt_tui_app.rs` 6,537 行/13 slash；
  **合计 67 文件/33,150 行/558 测**；域内 `nt-unwired-spec` **仅 2 处**（全仓 190）；
  10-14 起 7 天 **108 笔**提交。
- **⛔ 3 条「以为 open 其实已落」的坑（本窗实测）**：①Ask **跨进程** TTL 宿主已落
  （`ab0b3ebdb`，`nt_dialogue_tui.rs` 的 `ApprovalFile`/`sweep_approved`）⇒ 审计 D1/D6 缺口陈述过期；
  ②崩溃终态已落（`bdce2feed`）⇒ D2 缺口陈述过期；③F8 LaTeX 已落（`b72b45d96`）⇒ D4 缺口陈述过期。
- **方法论教训（本窗自纠）**：先用 grep 判「两级求值/external_directory/agent 画像/沙箱矩阵 未见对位」
  ⇒ **四条全错**（都已在 `nt_neocode_permission.rs` / `nt_neocode_agent.rs` 落地：D3/D4/D6/CX-X1）。
  ⇒ **「grep 未见」≠ 缺失**：必须与落账表对账才能下否定断言。
- **与竞品对照**：规则面/门控面/渲染面已与 ClaudeCode·Codex·OpenCode 公开形状**持平或领先**
  （hooks 事件**表 33/33 齐 CC**、Kitty 真发射、画廊、mermaid+LaTeX 文本 tier、14 端终端分级）；
  差距集中在三类**非「加功能」可关**的项：①事件「有表无触发」（hooks 27/33 留表）
  ②架构未决策（daemon/服务形态、消息分支 fork、子会话权限域）③环境与背书（真机格、done 背书门）。
- **总表**：§3.1 真正还开着（按可动手性分 A–F 六组）· §3.2 **已关但文档仍写 open**（防重复修复清单）
  · §3.3 DSH-TUI 取了什么/明示未取。

---

## §15 执行轮 III（2026-10-20 13:5x–）：A5 + A8 落地（任务清单 A 组收尾）

### 15.1 A5 ✅ BMonitor→SEAL 果实通道：**其实不需要"通道"**

- **事实复核（推翻原判）**：`_consciousness_fruits` 字段在 **SEAL 自己的 brain** 上
  （`l5_cognition/nt_mind/nt_mind/seal_core/self_iterating/loop_impl/core.rs:174`，`pub(crate)`），
  而背景环持有的**正是同一个 brain**（`BackgroundLoop::brain: Arc<RwLock<SelfIteratingBrain>>`，
  `nt_mind_background_loop/mod.rs:65`）⇒ **直接写即可，不需要跨模块通道**。
  此前那行被注释的理由（「field not available on BMonitor — using tree.fruits directly」）
  **已过期**：BMonitor ≠ SEAL brain，但背景环手里有后者。
- **落法**：tick 里 `self.brain.try_write()` → `brain._consciousness_fruits.extend(new_fruits)`。
- **失败不丢果实**：注入失败（锁占用）**不推进** `last_consumed_fruit_cycle` ⇒ 下一 tick
  重带这批果实（宁可重复一次，也不静默丢）。
- **消费侧不变**：`pipeline/nt_wrapper_stages.rs:258`
  `ProcessStage::extract_from_consciousness_tree(&brain._consciousness_fruits)` → `:269` `clear()`
  ⇒ 不会无界增长。

### 15.3 本轮验证（干净 worktree `nt_wt_c` @ `b2468cf0c` + 独立 `CARGO_TARGET_DIR`）

| 项 | 结果 |
|---|---|
| `cargo check -p neotrix --lib` | **rc=0** |
| `cargo check -p neotrix --bin neotrix` | **rc=0** |
| `cargo test -p neotrix --lib consciousness_core` | **45 passed / 0 failed** |
| `cargo test -p neotrix --lib soil_projection` | **3 passed / 0 failed** |
| `cargo test -p neotrix --bin neotrix` | **69 passed / 0 failed** |
| `cargo test -p neotrix --test nt_mcp_server_e2e` | **3 passed / 0 failed** |
| 门 | layer-deps **PASS(0 violations)** · lock-audit 0 · silent-failure PASS · entrypoints 0 · unwired 190=基线 · capability-liveness 0 |

### 15.2 A8 ✅「写而值无人读」的 7 键：给它们**真实读者**（不是停写）

- **复核口径（三重）**：去注释后的字面量匹配 + 动态键读点 + **按命名空间的整扫**。
  ⇒ 原候选表有两处误判，已改判：
  - `experience`（`nt_core_rule_memory.rs:1067`）⇒ **不是**只写键：整个 namespace 被
    `kv_list("experience")`（`kb_kv.rs:32`）、`nt_absorb_mapper.rs:221`、`cad_absorb.rs:26` 读。
  - `rule`（`consciousness_bridge.rs:304`）⇒ **不是**只写键：`NS_RULE` 有读者
    （`nt_core_rule_memory.rs:29`）。
  - 真正「**值**无人读」的是 **7 个**：`phi_report` / `gold_standard` / `trends` /
    `blind_spots` / `intra_reflection` / `conversation`（awareness handler 每 tick 写）
    + `write_guard_audit`（audit handler）—— 唯一按命名空间整扫的 `galaxy_hygiene:237`
    **只挑「hub 形状」的值**（`v.get("hub") / v.get("identity")`）⇒ 这些键的值一直没人读。
- **修法（给读者，不是停写）**：`kb_persistence::load_awareness_reports()` 读这 7 键
  → MCP `consciousness_status` 载荷新增 **`awareness` 块** ⇒ 每 tick 的写有了真实消费者
  （与本轮 A4「写必须有读」同一判据）。
- **附带修说谎注释**：`nt_core_consciousness_tree/types.rs` 的
  「对话养料 — background_loop 每 tick 从 KB `kv_get("consciousness","conversation")` 回填」
  **不实**（实际读的是 `kb.get_evolution_history(200)`，另一条 API）⇒ 改为真实口径。

### 14.5 本轮验证（干净 worktree `nt_wt_b` @ `c79c71ec8` + 独立 `CARGO_TARGET_DIR`）

| 项 | 结果 |
|---|---|
| `cargo check -p neotrix --lib` | **rc=0** |
| `cargo check -p neotrix --bin neotrix` | **rc=0** |
| `cargo test -p neotrix --lib nt_secrets`（形态 A 3 例） | **3 passed** |
| `cargo test -p neotrix --lib soil_projection`（A1 3 例） | **3 passed** |
| `cargo test -p neotrix --bin neotrix`（全量 bin 测试） | **69 passed / 0 failed**（含 approval_store 3 例） |
| 门 | layer-deps **PASS(0 violations)** · lock-audit 0 · silent-failure PASS · entrypoints 0 · unwired 190=基线 · capability-liveness 0 · feature-gates rc=0 |

---

## §19 并行执行轮（2026-10-20 16:0x–16:2x）：建议 8 三阻断 + D1 货币类型 + 一个「死用例」自证

### 19.1 建议 8：贸易面**三个上线阻断**（`nt_io_web/server.rs`，clean 文件）

| 阻断 | 修法 | 判据 |
|---|---|---|
| 贸易面未鉴权 | 旧判定只认 `/api/` ⇒ `/v1/trade/*`（109 条路由里的一大片）**完全绕过鉴权**。新增 `/v1/trade/` 分支：**fail-closed** —— 未配置 token ⇒ 503（`trade_api_not_configured`），配了而没带/带错 ⇒ 401 | AUTH-01「无 token 打 `/v1/trade/dashboard` ⇒ 401/503」，须**先红后绿** |
| 生产库内存态 | `TradeStore::open_memory()` 硬编码 ⇒ 改 `NEOTRIX_TRADE_DB` 指向文件时用**持久库**（`TradeStore::open(&Path)`），未配置仍走内存但**日志明说**（「不静默」） | DUR-01 重启后数据在 / DUR-02 迁移幂等 |
| 无限流 | 旧口径只对 `/api/` 计数（全局 300/分）⇒ 贸易面无限流。新增**贸易面独立限流器** `trade_rate_limiter`（`NEOTRIX_TRADE_RATE_LIMIT_PER_MIN`，默认 120/分），429 带 **`Retry-After: 60`** 与 `scope` 字段 | SEC-05 超阈 429 / 阈下不误伤；20 并发正常流量不误伤 |

⛔ **未做（诚实标注）**：store 侧 WAL / `busy_timeout`（`nt_trade_store.rs` 他窗 WIP 中）·
「POST 单独更严的写限额」（现为全贸易面统一 120/分）· 三条阻断的**端到端 HTTP 用例**
（本窗只落实现，用例待机器空闲时补，见 19.4）。

### 19.2 D1 金额整数化的纯逻辑面（新增 `nt_act_trade/nt_trade_money.rs`）

`Money{minor:i64, exponent:u8}` ＋ `MoneyCurrency`（USD/EUR/CNY/JPY/KRW/GBP/Other）：
**十进制字符串逐位解析、half-up 舍入、⛔ 禁 f64×100**（实测反证：`0.07*100=7.000000000000001`、
`0.29*100=28.999999999999996`、`1.005*100=100.49999999999999` ⇒ `round()` 得 100 而非 101；
⚠️ 初版写的 `0.1*100=10.000000000000002` **不成立**（实测恰为 10.0）⇒ 已订正，见 `nt_trade_money.rs` 文件头；

`1.005_f64` 本身已偏）· `to_major_string` 往返 · `checked_add/sub`（溢出 ⇒ Err）·
未知币种**显式可区分**（`is_known`/`try_exponent` + 严格口 Err）· 16 条单测。
命名避让：`Currency` 已被 `unified_types` 占用 ⇒ 用 `MoneyCurrency`。
⛔ **未做**：DDL 双写列（V11，须等 store 干净）· 结构体 `*_minor` 字段（HTTP 契约零变化）·
与既有 f64 金额面的迁移（独立任务）。

### 19.3 ⛔ 本窗自证的一个「死用例」（值得单独记）

N3 的回归钉 `child_gate_cannot_widen_beyond_parent_preset` **入库后 filter 匹配 0 条** ——
原因：插入时用「找下一个 `}`」定位，**把新 fn 插进了另一个测试函数内部**；Rust 允许
嵌套 fn ⇒ **仍能编译**，但嵌套 fn **不会注册进测试清单** ⇒ **用例是死的**（最坏的假门）。
修法：补回外层函数闭合括号，并用 `cargo test --lib -- --list` **核对用例真在清单里**。
⇒ 纪律：**任何「新增测试」都必须用 `--list` 证明它被注册**；「编译过」不等于「会跑」。

### 19.3b ⛔ 跨窗事实（他窗须知）：**当前 HEAD 编译不过**（半提交的 crystal 改造）

本窗在干净 worktree（`nt_wt_c3` @ `ffe451e42`）验本窗改动时，lib 编译报：

```
error[E0609]: no field `care_items` on type `...`
   --> neotrix-core/src/l5_cognition/nt_crystal_core/consciousness.rs:1817
```

**实测事实**（无截断枚举）：
- `consciousness.rs` @ HEAD：`care_items` **10 处**（已提交）；
- `crystal_state.rs` @ HEAD：`care_items` **0 处**；
- 主树（**未提交** WIP）`crystal_state.rs`：`care_items` **4 处**（+9 行，新增该字段）。

⇒ 即：**字段的「加」侧留在工作树未提交，「用」侧已提交** ⇒ HEAD 处于**半提交**状态，
**任何以 HEAD 为基线的干净 worktree 都编译不过**（不止本窗受影响）。
⇒ **本窗的应对**：验证 worktree 改为**镜像主树全部 30 个脏 `.rs`**（含他窗 WIP）
⇒ 验的是「主树当前状态」，**不是纯 HEAD** ⇒ 该口径已如实写进本节 19.7。
⇒ **给该窗的建议**：把 `crystal_state.rs` 那 9 行提交（或回退 `consciousness.rs` 的 10 处），
否则 HEAD 一直红。

### 19.3c ⛔ 第二个「假绿/假红」陷阱：**鉴权层没挂在测试用的那个 router 上**

本窗的三个上线阻断，端到端判据（新增 `neotrix-core/tests/nt_trade_web_launch_gate.rs`）
第一次跑：**2 passed / 2 failed**，且失败得莫名其妙 —— 打 `/v1/trade/dashboard`
拿到的是 **200 + 完整看板 JSON**，不是预期的 503/401。

**根因**：`auth_middleware` **不在 `build_router` 里套用**，而在 `start_server_with`
里、**merge（KB/EWHR 路由）之后**套 `route_layer`（axum 语义：先套再 merge ⇒ merge 进来的路由无鉴权）。
判据测试直接调 `build_router(state)` ⇒ **鉴权层根本没挂上** ⇒ 阻断在「测试视角」里看起来没生效。

⇒ **这正是「假绿」**：中间件逻辑（`trade_auth_decision`）是对的，但**接线点不在同一处**
⇒ 「测的是 A、生产跑的是 B」。

**修法（结构性的，不是绕过）**：把「套鉴权层」抽成公开入口
`server::apply_auth_layer(app, state)`，**生产与判据测试共用同一函数**
⇒ 杜绝「测试自己接线、生产没接」；并把这条写进测试文件头注释。

⇒ **纪律**：
1. 端到端判据**必须走生产的接线点**；若生产接线在别处 ⇒ **抽公共函数**，⛔ 别在测试里重画一遍。
2. 「端到端拿到意外 2xx」的第一嫌疑不是「阻断没实现」，而是**「没挂上」**——
   先查「生产在哪里套这层」，再查「测试起的是不是同一个 router」。

### 19.3d 建议 2 余条：**3 条全可机械改**（前次的「partial_cmp 不能机械改」判断作废）

本窗 clippy 实测（`RUSTFLAGS="-D warnings" cargo clippy --no-deps -p neotrix --lib`）：

| 处 | 原写法 | 处理 |
|---|---|---|
| `consciousness.rs` `reflect()` | `recent.sort_by(|a,b| b.last_accessed.cmp(&a.last_accessed))` | `sort_by_key(|m| Reverse(m.last_accessed))`（`u64: Ord`） |
| `consciousness.rs` `activation_context()` | 同上 | 同上 |
| `consciousness.rs` 关键词排序 | `ranked.sort_by(|a,b| b.1.cmp(&a.1))`（`usize`） | `sort_by_key(|x| Reverse(x.1))` |
| `nt_affect.rs` `window_bytes()` | `count` 手工计数器 | `for (count, ch) in …enumerate()` |

⛔ **前次判断作废**：曾担心 `ranked.sort_by(\|a,b\| b.1.partial_cmp(&a.1)…)`（**f64**）
不能机械改（`partial_cmp`+`Equal` ≠ `Reverse(f64)`，NaN 语义）⇒ **实测 clippy 并不报这一处**
（`partial_cmp` 不触发 `unnecessary_sort_by`）⇒ **该处保持原样**，零风险。
⇒ 教训：**「clippy 会报什么」要实测，不要从 lint 名推**（`unnecessary_sort_by`
只认 `Ord::cmp` 形态，不认 `partial_cmp`）。

### 19.4 ⛔⛔ 本窗最值钱的发现：**一个「编译通过但从不执行」的测试**（N3 回归钉）

**现象**：`cargo test -p neotrix --lib child_gate_cannot_widen` ⇒ **0 passed / 14435 filtered out**
⇒ filter 匹配 0 条 ⇒ 用例**不在测试清单里**。

**根因**：本窗插入该用例时用「找下一个 `}`」定位，**把新 `fn` 插进了另一个测试函数内部**；
Rust **允许函数内嵌套 `fn`** ⇒ **编译通过**（本窗的 `cargo check --lib` rc=0 就是绿的），
但**嵌套 `fn` 不会注册进测试清单** ⇒ **用例是死的**（最坏的假门：看着有保护，实际没有）。

**复活后立刻变红**（`rc_n3=101`，`1 failed`）：
```
assertion `left == right` failed
  left: Some(Standard)
 right: Some(FullAccess)
```
⇒ 红的是**我的断言写错**，不是实现错：档序是 `Plan < Standard < FullAccess`（窄 → 宽），
`Standard` 比 `FullAccess` **更窄** ⇒「只许收窄」规则下必须压到 `Standard`，
我却断言「上限更窄 ⇒ 仍是 FullAccess」。实现是对的，断言反了 ⇒ 改断言（并补「上限比子宽 ⇒ 不放宽」的正例：
子=explore(Plan) + cap=FullAccess ⇒ 仍 Plan）。

**⇒ 纪律（建议写进 `RUST-STANDARDS.md §17.11`）**：
1. **任何新增测试都必须用 `cargo test --lib -- --list` 证明它真被注册**；「编译过」≠「会跑」。
2. 插入到既有测试模块时，**⛔ 禁止用「找下一个 `}`」定位**（会插进函数体内）；
   改用**行锚点**（如 `#[test]
    fn <已知用例名>`）或追加到模块末尾。
3. 「filter 匹配 0 条」是**死用例**的信号，**不是**「用例不存在」——两者都要查。

### 19.5 三个上线阻断 ⇒ 抽成**纯决策函数** ＋ 5 条单测

`nt_io_web/server.rs` 的三个阻断此前只有中间件里的内联判断 ⇒ **不可单测**。
本轮抽成纯函数（中间件只做 HTTP 形状转换）：
`is_protected_path` · `trade_auth_decision`（`Allow`/`Unauthorized`/`NotConfigured`）·
`rate_limit_scope`（`/v1/trade/*` ⇒ 独立窗 `trade`；`/api/*` ⇒ `api`；其余 ⇒ 不限流）·
`trade_db_mode`（`File`/`Memory`）＋ 5 条单测（AUTH-01 未配 token ⇒ fail-closed ·
AUTH-02 错 token ⇒ 401 · 路径判定 · 限流作用域分离 · 库模式）。
⛔ **仍未做**：端到端 HTTP 用例（`AppState` 需 `Box<dyn BrainProvider>` 实现，仓内无通用 mock ⇒ 成本高）；
store 侧 WAL/`busy_timeout`（他窗 WIP 文件）；POST 单独更严的写限额（现为全贸易面统一 120/分）。

### 19.6 建议 2 余条：`consciousness.rs` 已解锁

他窗已提交 ⇒ 文件 clean ⇒ 本窗补 2 处降序 `sort_by` ⇒ `sort_by_key(|m| Reverse(m.last_accessed))`
（`last_accessed: u64` 是 `Ord` ⇒ **可机械改**，语义不变：皆稳定排序、键为纯读取）。
⛔ 第 3 处 `ranked.sort_by(|a,b| b.1.partial_cmp(&a.1).unwrap_or(Equal))` 是 **f64** ⇒
`Reverse(f64)` **不是 `Ord`** ⇒ **不能机械改**（NaN 语义：`partial_cmp`+`Equal` ≠ `total_cmp`）⇒
待 clippy 实测建议后人工选 `total_cmp`（带理由注释）或单点 `allow`。

### 19.7 验证（干净 worktree `nt_wt_c3` + 独立 target；**口径见 19.3b**）

⚠️ **口径**：HEAD 当时处于**半提交**状态（19.3b）⇒ 干净 HEAD 编译不过 ⇒
本窗验证 worktree **镜像主树全部脏 `.rs`**（含他窗 WIP），并**还原 `crates/`**
（他窗 `nt_capability_hub.rs` 的 WIP 破了 `nt-crystal-serve` bin ⇒ 集成测试编不出来）。
⇒ 验的是「主树当前状态」，**不是纯 HEAD** —— 该口径已如实登记，不冒充干净检出。

| 项 | 命令 | 结果 |
|---|---|---|
| lib 编译 | `cargo check -p neotrix --lib` | **rc=0** |
| N3 回归钉 | `cargo test -p neotrix --lib child_gate_cannot_widen` | **1 passed**（此前 0 passed ⇒ 死用例复活） |
| D1 货币类型 | `cargo test -p neotrix --lib nt_trade_money` | **16 passed** |
| web 域（含 5 条新单测） | `cargo test -p neotrix --lib nt_io_web` | **26 passed** |
| 三阻断端到端判据 | `cargo test -p neotrix --test nt_trade_web_launch_gate` | **4 passed** |
| 贸易 e2e 三套（AppState 新字段回归） | `--test nt_trade_dual_e2e --test nt_trade_audit_e2e --test nt_trade_inventory_water_e2e` | **全绿**（2/1 passed） |
| crystal 域（排序语义回归） | `cargo test -p neotrix --lib nt_crystal_core` | **572 passed**（7 ignored） |
| **clippy 全清** | `RUSTFLAGS="-D warnings" cargo clippy --no-deps -p neotrix --lib` | **rc=0** |

### 19.8 提交账（全部本地，⛔ 未 push）

| 提交 | 内容 |
|---|---|
| `f0597e48d` | TTY 伪终端探针（建议 6：8 个真机格降级为「本机可机证」） |
| `f379d1444` | **建议 8 三个上线阻断**（贸易面鉴权 fail-closed + 持久库 + 独立限流）＋ 端到端判据 |
| `4ef20ef04` | **D1 金额整数化的纯逻辑面**（`nt_trade_money.rs`，16 测） |
| `75aabdb88` | **N3 回归钉复活**（死用例 ⇒ 真跑 ⇒ 断言修正） |
| `019a80173` | **clippy 末条**（`nt_affect.rs` 循环计数器） |
| 他窗 `4d0466aae` | 连带带入本窗 `consciousness.rs` 的 3 处 `sort_by_key(Reverse)`（**归属自查已记**） |

⚠️ **归属自查**（`git log -S`）：本窗对 `consciousness.rs` 的 3 处改动**被他窗提交
`4d0466aae` 连带入库**（共享工作树「谁先提交谁带走全部」的已知后果）⇒
⇒ 本窗**未**再单独提交该文件（它已 clean）；下轮若需追溯，看 `4d0466aae` 的 diff。

### 19.9 本窗**未**做（诚实交棒）

- **建议 8 余项**：D1 的 DDL 双写列（V11，须等 `nt_trade_store.rs` 他窗 WIP 收敛）·
  D2 汇率快照（三表落快照；仓内**无外部汇率源** ⇒ rate 只能来自调用方，`fx_source` 记 manual/api）·
  D4 幂等接 HTTP（`event_bus` 的幂等是**进程内内存**不可复用 ⇒ 需落库去重表 + `Idempotency-Key` 头）·
  D5 vendor_invoice（**审计原判 P1 非 P0** ⇒ 可后置）· store 侧 WAL/`busy_timeout` ·
  POST 单独更严的写限额。
- **建议 6 余格**：T6 Kitty 像素渲染（伪终端不发 APC、不栅格化）· 手感三项（物理鼠标/滚轮/剪贴板）·
  T1-3「清输入」臂（需一轮真问答）· T1-2 真实厂商流 · 桌面 NSOpenPanel 探针（D3/D4）。
- **建议 7 bench**：5 目标（`act_c3` / `memory_bench` / `repair_c3` / `security_bench` / `shield_c3`）
  `--no-run` 取 rc —— **本窗 18:30 已起**（独立 release target ＋ `nice -n 19` ＋ 干净 worktree @ HEAD，
  起因＝18:29 实测机器转静：并发 rustc=2、free=5.1 GB）⇒ **⏳ 在飞，尚无 rc**；
  结果回填见 §19.10。前 6 次失败根因是**与验证构建并发 ⇒ OOM `signal 9`**（已实证 6+ 次）。
- **建议 2 余条**：✅ **本窗已全清**（clippy rc=0）。
- **跨窗阻断**：HEAD 半提交（19.3b）⇒ 归属他窗，本窗不代提交。

### 13.5 本轮验证（干净 worktree `nt_wt_a1` @ `1849ee6e8` + 独立 `CARGO_TARGET_DIR`）

| 项 | 结果 |
|---|---|
| `cargo check -p neotrix --lib` | **rc=0** |
| `cargo check -p neotrix --bin neotrix` | **rc=0**（载荷改动后 entry 仍编译） |
| `cargo test -p neotrix --lib soil_projection`（A1 新增 3 例） | **3 passed / 0 failed** |
| `cargo test -p neotrix --bin neotrix`（全量 bin 测试） | **66 passed / 0 failed** |
| `cargo test -p neotrix --lib consciousness_core`（删字段后的快照往返） | **45 passed / 0 failed** |
| `cargo test -p neotrix --test nt_mcp_server_e2e`（真二进制全链路） | **3 passed / 0 failed** |
| 门（改 `.rs` 后复跑） | layer-deps PASS · lock-audit 0 · silent-failure PASS · entrypoints 0 · unwired 190=基线 · token-drift PASS 94 · capability-liveness 0 |

**验证方法**（沿用 §11.6 口径）：主树含他窗未提交文件 ⇒ 只在**干净 worktree**
（`git worktree add --detach` @ `1849ee6e8`）里跑，且用**独立 `CARGO_TARGET_DIR`**，
避免与他窗争抢 `target/debug/.cargo-lock`；本窗 7 个改动文件逐一 `cp` 进 worktree 后
再验（删除前逐文件 `diff` 确认字节一致）。


---

## §19.10 建议 7 bench 的第 7 次尝试（⏳ 在飞，回填在 rc 出来之后）

| 项 | 值 |
|---|---|
| 命令 | `CARGO_TARGET_DIR=<独立> nice -n 19 cargo bench --no-run -p neotrix` |
| worktree | `nt_wt_bench` @ `07a45f7a6`（**干净检出**，含本窗 5 笔提交） |
| 目标 | 5 条 `[[bench]] harness=false`：`act_c3` / `memory_bench` / `repair_c3` / `security_bench` / `shield_c3` |
| 起因 | 18:29 实测机器转静（并发 rustc=2、free=5.1 GB、reclaimable=3.1 GB）⇒ 前 6 次的根因（**与验证构建并发 ⇒ OOM**）此刻不成立 |
| 状态 | ⛔ **第 7 次仍无 rc** —— 18:30 起跑，19:25 **主动终止**（详见下方） |
| 收工 | 本窗 worktree（`nt_wt_c3` / `nt_wt_n3b` / `nt_wt_bench`）已 `git worktree remove` + prune；临时 target（7.6 G + 774 M + bench target）已删 |

**第 7 次的结果（⛔ 无 rc，根因与前 6 次不同）**

| 时点 | 事实 |
|---|---|
| 18:29 起跑 | 机器**确实转静**（并发 rustc=2、free=5.1 GB）⇒ 起跑条件成立 |
| 19:17 | 并发 rustc 涨到 **11**，且 **10 个全在编 `neotrix`**（他窗同期起编译）⇒ free 掉到 **134 MB** |
| 19:24 | 仍 10 个 rustc 全在编 `neotrix` ⇒ 本窗 bench 自己占了 **6 个**（release 模式更重） |
| 19:25 | **主动终止**本窗 bench（`kill -9` 其 6 个 rustc）⇒ 并发 rustc 从 10 降到 4 ⇒ **保护他窗构建** |

⇒ **结论（比「再来一次」更有价值）**：
1. bench 的前置条件不是「起跑时机器静」，而是**「整个过程独占」** ⇒
   本机 16 GB 下 `neotrix` release 编译自身就吃掉数 GB ⇒ **必须**是一个**独占窗口**
   （期间其它窗不许起编译），否则任何时刻他窗一起跑就回到 OOM 边缘。
2. ⛔ **`nice -n 19` 只降 CPU 权重，不降内存占用** ⇒ 对 OOM 无保护作用（实测我的 6 个 rustc 仍占 ~3 GB）。
3. ⇒ 建议 7 的正解：**专用机 / 独占窗口**，不是「找准时机」。
4. ⇒ 顺手得到的可复用判据：**监控 `并发 rustc` 数 + `free` MB**，两者同向恶化且 `free < 200 MB`
   ⇒ 立即终止**自己**的长构建（宁可不达标，不拿他窗的活儿赌）。

---

## §20 第二轮并行：建议 8 的 **D4 幂等接 HTTP** ＋ **D2 汇率快照纯逻辑面**（2026-10-20 19:4x）

### 20.1 D4 幂等接 HTTP（**可完全落地**：全部落在 clean 文件，⛔ 不碰 `nt_trade_store.rs`）

**问题**：贸易面 HTTP **完全没有幂等** —— 同一 `POST /v1/trade/purchase-orders` 重放会**再建一单**。
`event_bus.rs` 里的 `idempotency_key` / `publish_once` 是**进程内内存去重**（不落库、不跨重启）
⇒ **不可复用**于 HTTP（本窗实测确认：它只有内存表 + 「空 key 拒绝」语义）。

**做法（分三层，各层职责单一）**：
1. **存储与裁决层**（新增 `nt_act_trade/nt_trade_idempotency.rs`）：
   落库表 `trade_idempotency_keys(key PK, request_hash, status, response_body, created_at)`
   ＋ `IdempotencyDecision{Proceed | Replay{status,body} | Conflict}` ＋ `request_hash`（SHA-256 hex）。
   ⛔ 空 key / 空 hash ⇒ `Err`（空 key 会让所有无 key 请求互相冲突）。
2. **HTTP 层**（`nt_io_web/server.rs` 新增 `trade_idempotency_middleware`）：
   只对**贸易面 POST** 生效；无 `Idempotency-Key` ⇒ **完全放行**（行为不变）；
   同 key + 同哈希 ⇒ **重放**首次响应（带 `Idempotent-Replay: true`）；
   同 key + 异哈希 ⇒ **409**（不静默覆盖）；存储故障 ⇒ **fail-closed 503**（放行等于允许重复写）。
   **只缓存 2xx**（失败不缓存 ⇒ 重试仍有机会成功）。
3. **接线**：`build_router` 里 `.layer(...)`，层序在**限流之后**（先限流，再判幂等）。
   幂等库路径：`NEOTRIX_TRADE_IDEMPOTENCY_DB` > `<NEOTRIX_TRADE_DB>.idem`（**兄弟文件** ⇒ 生产持久，
   且**不改**贸易库 schema ⇒ 无需等 `nt_trade_store.rs`）> 内存库（**日志明说**不持久）。

**与审计层的关系（刻意分层，不是同一层）**：幂等在**业务写之前**拦截（重放 ⇒ 无新写 ⇒ 也无新审计）；
`audit_or_warn` 在**业务写之后**追加 ⇒ 二者前后相继，⛔ 不合并。

**判据**（`neotrix-core/tests/nt_trade_web_launch_gate.rs` 新增 3 条）：
D4-1 同 key 同体 ⇒ 两次响应体**完全相同**（客户 id 是 uuid ⇒ 若真写了两次必不同）＋ 第二次带重放标记；
D4-2 同 key 异体 ⇒ **409** + `idempotency_key_conflict`；D4-3 无 key ⇒ 行为不变（**不加重放标记**）。

### 20.2 D2 汇率快照的**纯逻辑面**（新增 `nt_act_trade/nt_trade_fx.rs`）

`FxSnapshot{rate_minor: i64(1e-6 微单位), base_currency, quoted_at, source: FxSource{Manual,Api}}`
＋ `capture`（十进制字符串 half-up，⛔ 零 f64）＋ `rate_string`（固定 6 位往返）＋
`convert_minor`（**i128 中间量 + 整数除法 + half-up**，溢出 ⇒ Err）＋ 15 条单测。

⛔ **未做（后续独立任务）**：PO/报价/付款**三表**的快照列（须等 `nt_trade_store.rs` 他窗 WIP 收敛）·
写路径/读路径（结算与退款引用快照而非现查）· `FxSource::Api` 的真实接入（**仓内无外部汇率源**
⇒ 现阶段 rate 只能来自调用方）。

### 20.2b 本轮**第三轮**验证（干净 worktree `nt_wt_d4` @ 当前 HEAD + 独立 target）

| 项 | 命令 | 结果 |
|---|---|---|
| 幂等存储层（含 20 线程并发占位） | `cargo test -p neotrix --lib nt_trade_idempotency` | **21 passed** |
| web 域 | `cargo test -p neotrix --lib nt_io_web` | **28 passed** |
| **端到端判据**（含 D4-4 并发只建一单） | `cargo test -p neotrix --test nt_trade_web_launch_gate` | **8 passed** |
| **clippy** | `RUSTFLAGS="-D warnings" cargo clippy --no-deps -p neotrix --lib` | **rc=0** |

### 20.3 本轮验证（干净 worktree `nt_wt_d4` @ `2ade595ad` + 独立 target）

| 项 | 命令 | 结果 |
|---|---|---|
| D4 存储层 | `cargo test -p neotrix --lib nt_trade_idempotency` | **17 passed** |
| D2 汇率层 | `cargo test -p neotrix --lib nt_trade_fx` | **15 passed** |
| web 域（含 2 条幂等纯函数单测） | `cargo test -p neotrix --lib nt_io_web` | **28 passed** |
| **端到端判据**（含 3 条新 D4） | `cargo test -p neotrix --test nt_trade_web_launch_gate` | **7 passed** |
| 贸易 e2e 三套 | `--test nt_trade_dual_e2e --test nt_trade_audit_e2e --test nt_trade_inventory_water_e2e` | **全绿**（rc=0） |
| **clippy** | `RUSTFLAGS="-D warnings" cargo clippy --no-deps -p neotrix --lib` | **rc=0** |

### 20.3b ⛔ 本窗自查抓到的**并发洞**：幂等只读裁决 + 事后写回 ⇒ 同键并发**会建两单**

施工单子会话读码时指出（X3）：本窗第一版幂等是「**只读** `check` ⇒ 放行 ⇒ 业务写 ⇒ **事后** `remember`」
⇒ ⛔ **两个同键并发请求可同时看到「无记录」⇒ 各建一单** —— 比「崩溃窗口期」更严重
（D4 审计判据明写「20 并发同 key ⇒ 只 1 行，**需 DB 唯一约束，非应用层判重**」）。

⇒ **结构性修法**（`nt_trade_idempotency.rs` + 中间件）：

| API | 语义 |
|---|---|
| `reserve(key, hash)` | **原子占位**：`INSERT OR IGNORE`（UNIQUE 主键）⇒ 插入成功者即持有者 ⇒ `Proceed`；键已存在 ⇒ 同哈希+`COMPLETED` ⇒ `Replay`；同哈希+`PENDING` ⇒ **`InFlight`**（并发中，不得再写）；异哈希 ⇒ `Conflict` |
| `complete(key, hash, status, ct, body)` | 业务写**成功后**把占位更新为 `COMPLETED`（`WHERE key=? AND request_hash=?` ⇒ 不误完成别人的占位） |
| `release(key)` | 业务写**失败**时删掉 `PENDING` 行 ⇒ **重试仍有机会成功**（失败不缓存）；⛔ 只删 `PENDING` ⇒ 不误删已完成的行 |

⇒ 中间件：`InFlight` ⇒ **409 `idempotency_in_flight`**（客户端稍后重试）· 失败路径 ⇒ `release` ·
存储故障 ⇒ 仍 **fail-closed 503**。
⇒ 判据新增 **D4-4**：20 个并发同键 POST ⇒ **恰好 1 次业务写**（`Idempotent-Replay: false` 计数 = 1），
其余必须明确落在「重放」或「并发拒绝」，⛔ 不许静默放过。

⇒ **元教训**：**「只读判重 + 事后写回」不是幂等** ⇒ 幂等的**占位**必须是**原子的**
（DB 唯一约束 ＋ 插入即占位），否则并发一冲就破。

### 20.4 ⛔ 本轮顺手抓到并修掉的**另一条假接线**（C6 的「策略源」只落了读的那一半）

CI 门在编 `bin "neotrix"` 时报两条 dead_code：`approval_store::save_policy` 与
`PolicyDto::from_policy` **never used** ⇒ 追查发现：C6 的「策略源 = KB `approval/policy`」
**只有读路径**（`load_policy`）⇒ 生产里那个键**永远写不进去** ⇒ 读到的**永远是默认策略**
⇒ 「三前提齐备」的说法**只对了一半**（读得到、但读到的永远是默认）。
⇒ 本轮补 `neotrix approval policy set`（写路径 ＋ **回读验证** ⇒ 落账闭环）⇒ dead_code 消失。

⇒ **方法论**：**dead_code 告警不是噪声，是「声明了但没人用」的免费探测器** ——
本仓的 `nt-unwired-spec` 门只扫部分层，`entry/` 不在其中 ⇒ 这条假接线**躲过了那道门**，
却被 `cargo clippy -D warnings` 当场抓住。⇒ 结论：**dead_code 告警要当线索查，不要当噪声消**。

### 20.4b ⛔ 本窗自踩的坑（已修，写下来防复犯）：**写模式打开 + 编码名写错 ⇒ 先清空再报错**

用 python 改任务清单时，把 `open(p, "w", encoding="utf-10")` 的编码名**写错**（应为 `utf-8`）
⇒ `open(..., "w")` **先把文件截空**，随后才抛 `LookupError: unknown encoding: utf-10`
⇒ **异常发生在写入之前，但破坏发生在打开之时** ⇒ 清单被清成 0 行，**并且被我一并提交**（`8f56fb22d`）。

⇒ 修法：已用 `git show HEAD~1:<path>` 还原（208 行）＋ 重放本轮追加 ⇒ 现文件 211 行，
校验（`rg -c`）通过。**原提交 `8f56fb22d` 保留在历史里（不掩盖）**，由本笔修正。

⇒ **纪律（写脚本改仓内文件时）**：
1. ⛔ **禁止在 `open(p, "w")` 时用未经核对的编码名** ⇒ 一律 `encoding="utf-8"`。
2. ⛔ **写模式打开就是「破坏性操作」** ⇒ 先在内存里改好、**校验后再一次性写**，
   或写临时文件 + `os.replace` 原子替换。
3. ⇒ 写完**必须校验行数/关键锚点**（本窗的 `rg -c` 校验立刻抓到 ⇒ 这是唯一没让事故扩大的动作）。
4. ⇒ **提交前必须 `git diff --stat` 看一眼文件规模**（`208 deletions` 一眼可见 ⇒ 本该当场拦住）。

### 20.5 提交账（全部本地，⛔ 未 push）

| 提交 | 内容 |
|---|---|
| `b9f78df3c` | **D2 汇率快照**（`nt_trade_fx.rs`）＋ **D4 幂等存储**（`nt_trade_idempotency.rs`）＋ 两处模块声明 |
| `0cfadf642` | **订正 D1 货币文件头的数值反证**（初版写的 `0.1*100=10.000000000000002` **不成立** ⇒ 换成实测为真的反证） |
| `92af1a84f` | **D4 幂等接 HTTP**（中间件 ＋ 幂等库路径 ＋ 3 条端到端判据） |
| `4f5f2ff48` | **补上审批策略的写路径**（C6 假接线修复，`policy set` ＋ 回读验证） |

⚠️ **归属说明**：`neotrix-core/tests/nt_trade_dual_e2e.rs` 随 `--only` 带入了**他窗** 2 行
emoji 剥离（纯注释）⇒ 按「要么移出工作树要么说明」**说明**之。

### 20.5b 建议 7（bench）：**第 8 次尝试首次取得 rc = 101**（此前 7 次均「无 rc」被 OOM 打断）

**手法（相对第 7 次的关键改进）**：`cargo bench --no-run -j 1 -p neotrix` ＋ `nice -n 19`
＋ 独立 release target ＋ 干净 worktree ⇒ **单作业编译**，内存峰值 ~2.1–3.2 GB
⇒ **不再需要「独占整机」**，可与他窗共存（这是第 7 次失败的直接解药：默认并行会同时起
6–10 个 rustc，全在编 `neotrix` ⇒ free 掉到 134 MB ⇒ OOM）。
⇒ **可复用结论**：⛔ `nice` **不降内存**（只降 CPU 权重）；✅ **`-j 1` 才降**（单 rustc 峰值 ~2–3 GB）。

**结果（诚实）**：**rc = 101** ⇒ 失败点是 **package 的 bin**（不是 bench 目标）：

```
error[E0308]: mismatched types
  --> neotrix-core/src/bin/shanhai_link.rs:32:42
   |   let total_edges = shanhai_edge_count(&conn).unwrap_or(0);
   |                       ------------------ expected `rusqlite::Connection`, found `Connection`
note: there are multiple different versions of crate `rusqlite` in the dependency graph
```

⇒ 事实：**bench 目标本身已编出**（`release/deps` 里 15 个 bench 产物）⇒ 失败发生在**编 bin**这一步。
⇒ ⛔ 该 bin（`neotrix-core/src/bin/shanhai_link.rs` ＋ `nt_memory_shanhai/linking.rs`）**与本窗改动无关**
（本窗只动 `nt_act_trade/*` 与 `nt_io_web/*`）⇒ 归属别的域。
⇒ **下一窗的两步正解**（勿在本窗猜改：根因「为何出现两个 rusqlite 实例」未定位）：
① `cargo bench --no-run --benches`（**只编 bench 目标、跳过 bins**）⇒ 隔离「bench 目标本身能否编过」；
② 单独立一条修 `shanhai_link` bin 的 rusqlite 类型不匹配（登记在 TODO.yml）。
⇒ ⛔ 诚实标注：**建议 7 尚未关闭**（取得 rc 是进展，但 rc≠0）。

### 20.6 本轮**未**做（诚实交棒）

- **建议 8 的落库面**（全部卡在 `nt_trade_store.rs` 他窗 WIP）：D1 的 `*_minor` 列（V11）＋
  `trade_migration_ddl()` 的**逐版本记账**改造（现版只在 `schema_version < 10` 时整段重跑 V1..V10
  ⇒ 重复 `ALTER TABLE` 会报 duplicate column）· D2 的 PO/报价/付款**三表**快照列与读写路径 ·
  D4 的幂等表与业务表**同事务**（消除「写成功、remember 前崩溃」的重放窗口期）· D5（**审计原判 P1 非 P0**）。
- **D2 的 `FxSource::Api` 真实接入**：仓内**无外部汇率源** ⇒ 现阶段 rate 只能来自调用方。
- **建议 6 余格**（需物理硬件）：T6 Kitty 像素 · 手感三项 · 桌面 NSOpenPanel。
  ⚠️ **T1-3「清输入」臂**看似可用本地模型补（本机有 `llama-server` ＋
  `Qwen3.5-9B-…-Q4_K_M.gguf` **5.6 GB**），但 TUI 的 agent 是**真 `opencode` 进程**
  （探针里用的是假 `opencode` 桩）⇒ 要真问答必须改**用户的 opencode provider 配置**
  ⇒ ① 越出本窗授权边界 ② 5.6 GB 模型与构建并发会再逼出 OOM（本窗实测 free 已到 131 MB）
  ⇒ **本窗不做**，留给「专用真机窗口」按「先备好 provider 配置再跑」的顺序处理。
- **建议 7 bench**：**第 8 次尝试**（20:13 起，`-j 1` 单作业 ＋ `nice -n 19`）——
  上一轮教训是「并发 rustc 全在编 neotrix ⇒ free 134MB ⇒ OOM」⇒ 本轮改**单作业**编译，
  内存峰值远低于默认并行 ⇒ **可与其它窗共存**（不再要求独占）。⏳ **在飞，rc 未出前不宣称通过**。
- **KB 经验吸收**：本轮未走 `neotrix-experience`（需重编 CLI，机器内存吃紧）⇒ 教训已落本文档。

---

## §21 neocode 并行修复轮（2026-10-21 08:2x–09:0x）

四路并行：**两条子会话**（写码/写文档，⛔ 不编译以免抢内存）＋ **主窗两条**（单文件改动 ＋ 审计）。

### 21.1 三条已闭（提交 `b7445673e` / `c68118397` / `26b511ef2` / `b34c2f938`）

| 项 | 修法 | 判据 |
|---|---|---|
| **D7 描述过滤**（C 组「有表无消费」） | `visible_tools` 只被 re-export 引用，而工具 schema 由 `nt_agent_exec.rs` **硬编码**组装 ⇒ **被 deny 的工具照样把描述交给模型**（模块头承诺的「模型不尝试」不成立）。⇒ 新增 `visible_tool_schemas`（`(名,描述)` 整条移除）＋ `visible_request_tools()`（按**执行期同一个** `PermissionSystem::check` 判 `Deny` ⇒ 名与描述一起移出） | `cargo test -p nt-neocode-rules --lib` ⇒ **494 passed**；`cargo test -p neotrix --lib nt_tui_app` ⇒ **106 passed** |
| **slash 命令表两份漂移** | TUI 的 `SLASH_COMMANDS`（13 条）与规则侧**测试夹具**的 `UI`（5 条，含 TUI 没有的 `/new` `/compact`）各写一份 ⇒ 表体**迁到** `nt_neocode_rules::UI_COMMANDS`（依赖方向 `neotrix-core` → rules 正确）⇒ TUI 只做**引用** ⇒ 漂移**结构上不可能**再发生；另加不变量测试（形如 `/名` ＋ 无重复） | 同上 ＋ 既有「表↔分发同步钉」仍绿 |
| **E 组文档一致性 8 条** | 审计 §2「差」列 7 格 ＋ D1/D2/D4/D6 缺口列 3 处 ＋ 计划行陈旧 4 处 ＋ neocli 总表过期 5 行 ＋ 悬空指针 H1–H4 ＋ 编号同名不同物 ＋ dsh-TUI 快照数 ＋ 陈旧路径 ⇒ 逐条带 commit/file:line 订正 ＋ 留痕（原陈述保留） | 改后行数 164/259/300（TTY 矩阵 76 未动）⇒ 未截空 |

### 21.2 E5b 收敛到 **1 个真实站点**（新文 `NEOCODE-PERMISSION-COVERAGE-2026-10-21.md`）

- **已覆盖 3 处**：`policy_gate`×2（agent exec 两路径）＋ `interactive_check`×1（流式 CLI）。
- **N/A 2 处**：`mcp_call`/`mcp_list` 是 **MCP registry removed** 后的 stub；ACP `tools/list` 是 **F9 零消费**面 ⇒ 按「不假接」纪律**不接线**。
- **真实缺口 1 处**：**子会话 spawn** —— `dispatch_subagents` → `SubagentDispatch::run_parallel_with_context` 链上 **0 次**权限 consult ⇒ Plan 档下仍可派 `Coder` 子会话（会写代码）⇒ 与 `gate_write`/`gate_exec` 的「Plan 只许读」不一致。
- ⛔ **未落码**：修它需先裁决两件事（`SubagentKind`↔`Risk` 映射；用运行时 tool 级门还是规则层 preset 级门 ⇒ 属**设计新增**）⇒ 不猜改，交棒形态见该文 §5（E5b-1/2/3）。

### 21.3 ⛔ 本窗**新发现**：crate `nt-neocode-rules` **整体从未被 clippy 扫过**（20 条存量欠账）

`RUSTFLAGS="-D warnings" cargo clippy --no-deps -p nt-neocode-rules --lib` ⇒ **rc=101 / 20 条**，
且 **20 条全在本窗未改的文件里** ⇒ 2026-10-20 的 clippy 清账范围是 `-p neotrix --lib`
（只含 neotrix lib）⇒ **该 crate 一次都没被扫过**。⇒ 已登记 TODO `neocode-rules-clippy-debt`
（附逐条 file:line ＋ 修法 ＋ 验收：`clippy … -p nt-neocode-rules --lib` rc=0 ＋ 494 测试仍绿）。
⇒ **本窗改动未引入任何新 lint**（20 条全在未改文件里）。

### 21.3b neocode **进化路线**（新文 `docs/architecture/neocode/NEOCODE-EVOLUTION-ROADMAP-2026-10-21.md`）

把散在 6 份文档的 neocode 待办汇成**一条按波次执行的路线**：6 条线（A 一致性/门 · B 接线闭合 ·
C 渲染/编码器 · D 环境/真机 · E 上游吸收 · F 架构决策）× 4 个波次，**每条给落点/判据/前置/风险**，
并显式保留**不做清单**（已裁 8 类：W5 · skill 家族扩张 · React/Ink · 跨端动作层 · plan 例外口 ·
`effort` 草稿 · D8.7 留表 · OC-7 降级 · Phase 3c/Sixel 条件未达 · 零消费面不假接）。
⇒ **裁决先行**：线 F ＋「子会话 spawn 权限门（E5b-1）」「/doctor 四区规格」「Z-props ×3」三项**必须先出裁决**，
不先写码；⇒ 波次 0（零风险）可任何窗做，波次 1 不需裁决，波次 3 需**专用机器独占**。

### 21.4 教训（接 §2 的 A/D 类）

- **「有表无消费」的判定要落到「描述文本」层**：D7 的 helper 早就存在，但它过滤的是**名字**；
  真正进模型的是**描述** ⇒ 只看名字 ⇒ 模型仍会照描述去调 ⇒ ⇒ 门/判据要问「**哪一段文本会到模型手上**」。
- **同一份事实写在两处 ⇒ 必然漂移**：命令表的两份副本里，测试夹具那 5 条已陈旧（含不存在的 `/new` `/compact`）
  ⇒ **生产没出事纯属侥幸**（TUI 传自己的表）⇒ ⇒ 修法不是「同步两份」，是**迁到单一事实源 ＋ 引用**。

---

## §21 「按推荐执行」轮：统一交互内核·第 1 步（2026-10-21 10:0x–11:4x）

用户 2026-10-21 答复「**按推荐执行**」⇒ 方向类 6 项 ＋ 架构 D1/D2/D3 全部采纳（记录见
`DIRECTION-RECOMMENDATIONS-2026-10-21.md` 附章 ＋ `UNIFIED-INTERACTION-ARCHITECTURE-2026-10-21.md`）。

### 21.1 第 1 步（纯收敛）三项的进度

| 项 | 状态 | 证据 |
|---|---|---|
| ③ **能力重复检测门** | ✅ **本窗交付** | `plugins/scripts/ops/nt_capability_duplication.py`（1046 行）＋ `check-capability-duplication.sh`（18 行薄壳）＋ `gate-registry.tsv` 登记（**只登记薄壳**）· `--selftest` **10 夹具**（死态红 ＋ 活态绿）⇒ **门可失败** · 真实仓库 `SUMMARY rc=1 caps=3 violations=1` ⇒ **rc=1 是预期**（ACP 真有两处实现） |
| ② **提示加固合并成一处** | ✅ **本窗落地** | neobot 侧成唯一实现 ＋ 新增 `harden_system_prompt_if(prompt, enabled)`（保住 `enabled` 开关）＋ 文案取 shield 原版；core 侧 `PropagationGuard::harden_system_prompt` 改为**委托** ⇒ **新门的 `prompt-hardening` 条目由红转绿**（门用判据证明收敛）· `cargo test -p neotrix-neobot --lib nt_prompt_guard` ⇒ **3 passed** · ⏳ core lib 的 `cargo check` 在飞（本机并发编译极慢，rc 未出 ⇒ **不宣称已验证通过**） |
| ① **ACP 薄适配** | ⏳ **待方向前置** | 须先答「**编辑器对哪个协议说话**」⇒ 推荐**只说 neobot 的标准 ACP**（已对齐 `ACP-MAPPING-2026-10-13.md`）⇒ core 的 mini JSON-RPC 面**降级为内部测试面**（F9 规则「不删＝不销毁规格」） |

⇒ **重复三处的收敛进度**：命令表 ✅（上轮）· 提示加固 ✅（本轮）· ACP ⏳（待协议方向）。

⏳ **在飞的验证（下一窗请先读）**：`cargo check -p neotrix --lib`（含本窗提示加固委托）在
干净 worktree `nt_wt_pg` ＋ 独立 target 上跑了 **1 小时 20 分仍未出 rc**（本机并发编译极慢，
他窗同期在编 core；非 OOM、非我方代码问题）⇒ **本窗不宣称「已验证通过」**。
⇒ rc 落地位置：`/tmp/nt_libcheck.txt`（stdout 全文 ＋ `error`/`Finished` 行）⇒
**下一窗开工第一件事：读该文件取 rc**；若仍无 ⇒ 按 T8 纪律在**机器空闲窗口**重跑
（`nice -n 19` ＋ 独立 target ＋ 先跑 `nt_mem_gate.sh`）⇒ 该 worktree 内只有本窗两个文件的副本
（已入库）⇒ 可随时 `git worktree remove` ＋ prune。
⇒ 新门的实时读数即这条进度的**判据**（`prompt-hardening`/`slash-command-table` 合规、`acp-server` 违例）。

### 21.2 本轮的可复用做法

- **「同一能力两处实现」的门化**：登记表（能力名 ⇒ 允许数 ＋ 识别规则）＋「**定义 vs 引用**」判据
  （const 看右侧是不是路径 · fn 看有没有函数体 ＋ 函数体是不是一次路径调用）⇒ 别名引用与 trait 声明**不算**实现
  ⇒ 于是 TUI 的 `SLASH_COMMANDS = nt_neocode_rules::UI_COMMANDS` 与「core 改为委托」都能被正确识别。
- **⛔ 不得为让门变绿而放宽登记**（门红是它在报事）⇒ 登记里写死这条。

---

## §22 「按推荐执行」第二轮：读数门 ＋ D4 施工单（2026-10-21 11:5x–12:2x）

### 22.1 读数门（裁决 A2 落地）：**读数不再手工维护**

- 判据体 `plugins/scripts/ops/nt_neocode_readout.py`（591 行）＋ 薄壳 `check-neocode-readout.sh`（20 行）
  ＋ 基线 `plugins/scripts/neocode-readout-baseline.txt`（逐域一行 `<域键>\t<文件数>\t<行数>\t<测试数>`；
  ⛔ 不用计数，理由同 `unwrap-baseline.txt:5`；**域清单唯一定义处 = 判据体 `DOMAINS`** ⇒ 基线不存路径）。
- **基线取自干净检出 @HEAD**（43/16,860/494 · 22/5,650/78 · 1/4,515/74 · 1/6,611/108）⇒
  ⛔ 仓内规矩「数字只信干净检出」（工作树含他窗未提交 WIP ⇒ 读数随时会动，属预期）。
- **两类漂移都判红、措辞不同**：`DRIFT(+)` 变大＝「有人在加代码，不是错误」· `DRIFT(-)` 变小＝「被删了，更值得看一眼」。
- 文档侧：REFRESH §1.1 改为「**本表不再手工维护**」＋ 指向门/基线/复跑命令，并留一张**标注「以门为准」**的快照表。
- 自证：`--selftest` **8 夹具**（一致⇒绿；变大/变小⇒红且标记相反；基线缺失/缺域/未知域/字段错⇒rc=2）⇒ **门可失败**；
  真实仓库实跑 `rc=1 domains=4 drift=4`（**全 DRIFT(+)**＝他窗未提交 WIP）⇒ 干净检出实跑**逐项一致 ⇒ 绿**。

### 22.2 D4「悬空回收 + 所有权令牌」**施工单**（未落码，理由如实写）

`docs/plans/2026-10-21-trade-idempotency-reclaim-plan.md`（147 行）：①残余缺口形状
（`reserve` 原子占位 ⇒ **不会**重放再建一单；真缺陷＝**悬空 `PENDING` ⇒ 该键永久 409**）
②`owner` 令牌列 ＋ `PRAGMA table_info` 探测给老库补列（先例 `nt_memory_kb/nt_schema.rs:90-116`）
③**原子夺取**的回收 UPDATE ＋ 「命中 1 行才 Proceed」⇒ 绝不两请求同时 Proceed
④⛔ **阈值不可拍脑袋**：必须先量「一次贸易写的耗时上界」，阈值取其 2~3 倍（短了会把正在跑的请求抢走 ⇒ 重复建单）
⑤**残余风险如实写明**：本方案把「永久不可重试」改成「阈值后可重试」，代价是阈值后重试**可能**与原请求已完成的写重复
⇒ 想真正消除仍需 A（store 层同事务，裁决 §3 列为第二阶段）
⑥四条判据**各带变异证据** ⑦**六步顺序**（先做**纯重构**步骤：reserve 返回 owner ＋ complete/release 带条件 ⇒
行为等价 ⇒ 先合它；回收单独一步 ⇒ 风险最低）⑧风险与回滚（阈值**运行时可调** ⇒ 多数风险无需回滚代码）。

⛔ **本窗未落码的理由**：本机 free 仅 132 MB、并发 rustc 4~12 ⇒ 按裁决 T8（**同一时刻只跑一个重型构建**）
⇒ 未验证的 lib 改动会拖垮**所有**窗的构建 ⇒ 故出单待**独占窗口**实施。
⇒ 连带：本窗**终止**了那个跑了 1h20m 未出 rc 的 core lib check（它与他窗抢资源无收益）⇒
⇒ 「本窗提示加固合并」的 **core 侧编译验证仍未取得 rc**（neobot 侧 3 测绿 ＋ 新门该条目由红转绿 ＝ 部分证据）⇒
**下一窗开工第一件事**：在**空闲窗口**跑 `cargo check -p neotrix --lib` 取 rc（路径见上一节登记）。

### 22.3 clippy 逐 crate **清单式棘轮门**（裁决 T2 落地，单文件 bash 形态）

- `plugins/scripts/check-clippy-baseline.sh`（243 行）—— 与仓内 **rustfmt 棘轮同型**（`check-fmt-baseline.sh`）：
  **存量进基线、只拦新增**；基线**逐 crate 一份**（⛔ 不用计数，理由同 `unwrap-baseline.txt:5`），
  每行 `<crate> TAB <file>:<line> TAB <lint名>`；采集走
  `cargo clippy --no-deps -p <crate> --lib --message-format json` ⇒ lint 名取 **`code.code`**（稳定标识）。
- 自证：`--selftest` **6 夹具全绿**（一致⇒放行 · 新增⇒判红 · 已清偿⇒放行 · 基线缺失⇒**rc=2（≠通过）** ·
  采集缺失⇒rc=2 · 阳性对照⇒再判红）⇒ **门可失败**。
- ⛔ **基线尚未生成**（需安静机器跑一次 `--update-baseline`）⇒ 首跑报 **rc=2** ＋ 明确提示 ⇒ **不冒充通过**；
  登记行已写明「本门当前恒 rc=2 ＝ 在报『基线还没生成』，⛔ 不得为让门变绿而放宽判据」。

### 22.4 ⛔ 两条**实现期踩到的 bash 坑**（已修，留作提醒）

1. **`comm` 要求输入按同一 locale 排序** ⇒ `sort` 与 `comm` 必须**都** `LC_ALL=C`
   （混用 locale ⇒ `comm` 拿未排序输入 ⇒ 输出无意义 ⇒ 表现为「与基线一致却判红」）。
2. **bash 会把 `$VAR` 后面的多字节字符吞进变量名** ⇒ `echo "基线 $BASELINE｜…"` 报
   `BASELINE?: unbound variable` ⇒ 一律写 **`${VAR}`**（CJK 标点紧跟变量名时必踩）。
⇒ ⇒ 两坑都由**自证夹具**当场抓住（不是靠肉眼）⇒ 又一次印证「新门先证明自己会失败」的价值。


---

## §23 「按推荐执行」第三轮：clippy 棘轮门成体 ＋ 规则 crate 净身入 CI 硬腿（2026-10-21 14:09）

### 23.1 三笔提交（归属已用 `git show --name-only` ＋ `git log -S` 自查）

| 提交 | 内容 | 关键判据（实测值） |
|---|---|---|
| `6f4e29cb8` | clippy 棘轮门成体（判据体＋壳＋基线）＋ 规则 crate 20 条存量清零 ＋ **两条 CI clippy 腿纳入 `nt-neocode-rules`** ＋ 两份施工单入库 | `cargo clippy --no-deps -p nt-neocode-rules --lib` ⇒ **0 告警**；`cargo test -p nt-neocode-rules --lib` ⇒ **494 passed / 0 failed**；CI 确切命令 `RUSTFLAGS="-D warnings" cargo clippy --no-deps -p nt-neocode-rules --lib` ⇒ **rc=0 / 0 告警**（含 path 依赖 `nt-term-viz` 一并编） |
| `070eea34e` | 裁决书 **B3-1 / B3-3 两条前提勘误**（实测复核，不删原判）＋ TODO 蜕皮（退场 1 条、`total_items` 85→84、`nt_molt.py --check` ⇒ OK） | 见 §23.3 |
| `61201a692` | 读数基线**按干净检出重记** ＋ 成熟度文档 §1.1 同步（含合计行勘误） | 干净检出 @`61201a692`：`check-neocode-readout.sh --strict` ⇒ **rc=0 / 漂移 0**；`check-clippy-baseline.sh --strict` ⇒ **rc=0 / crates=1 / new=0** |

### 23.2 门的三个真缺陷（本轮实测抓到，非推演）

1. **采集路径必崩**：判据体 `nt_clippy_baseline.py` 的 argparse **缺 `--all-targets`**，而采集处读 `args.all_targets`
   ⇒ 真实采集必然 `AttributeError` ⇒ 门只能跑 `--selftest`/`--list` ⇒ **形同虚设**。
   （子会话在并行迭代中自行补上；我一度重复添加触发 argparse 冲突，已撤回自己的那份。）
2. **作用域退化成永绿**：原设计作用域＝**全仓所有 crate** ⇒ 实跑去编 core ⇒ 紧机器上 OOM ⇒ 门跑不动；
   更险的是**位点清零后作用域退化为空 ⇒ 门永绿**（结构上不可能失败）。
   ⇒ 改法：基线新增 `# scope:` 行，把**棘轮范围**与**位点清单**分开记 ⇒ 按 scope 判定；
   **scope 缺失 ⇒ 退出码 2**（不猜、不当绿）⇒ 新增自证两态：「scope 缺失 ⇒ 退 2」
   ＋「空存量基线 + 新增 1 条 ⇒ 仍判红（rc=1，棘轮活着）」⇒ `--selftest` **12 态全绿**。
3. **判据体与装饰纪律**：`nt_clippy_baseline.py` 原有 6 处装饰符号 ⇒ 装饰噪声门会记为**新增**
   （该文件不在存量清单）⇒ 已清（`nt-no-star-noise.sh` 复跑：本窗文件不在 FAIL 名单；
   门整体仍红是**他窗 21 个文件**的既有欠账）。

### 23.3 两条裁决前提的勘误（自己复核后才写回，不采信转述）

| 条目 | 原判 | 实测 | 处理 |
|---|---|---|---|
| **B3-1** | 「复制 `PermissionLevel` 会撞 `ops/nt_topology.py:217 audit_dup_types`」 | `nt_topology.py` 在 `.github/workflows/` 引用数 **0**（**不在 CI**）；`nt_dup_types.py` 只扫 `neotrix-core/src`（:40）⇒ **看不见 `crates/`** ⇒ 复制进 rules crate 连「被测量」都不会发生 | 结论「不复制」**不变**，理由改为：不造第二套 SSOT ＋ 可测重复债（同构组 145→146） |
| **B3-3** | 「表内末胜依赖书写序 ⇒ `deny.sort()` 已使语义漂移」 | `evaluate_slices` 只用 `last_hit(...).is_some()`（`nt_neocode_permission.rs:339-355`）⇒ **表内顺序当前不影响裁决**；「末胜」只存在于函数注释的承诺里 | 结论「不得依赖落盘序」**不变**，理由改为**前瞻性约束**（若将来真按末胜实现，`deny.sort()` 即改语义） |

### 24 在飞与未验证项（交棒清单）

1. ⛔ **core lib 编译验证仍无 rc**：`cargo check -p neotrix --lib` 在干净 worktree 跑了 1h20m 未出
   ⇒ 「提示加固合并」的 **core 侧**只有部分证据（neobot 3 测绿 ＋ 重复门条目转绿）
   ⇒ ⇒ **不宣称已验证通过**。复跑命令：`cargo check -p neotrix --lib`（**须独占窗口**）。
2. **其余 15 个 workspace crate 的 clippy 净身入腿**（16 个里已完成 1 个）：顺序＝**先净身再入腿**；
   门的采集口径仍 `--lib`（`--all-targets` 已可用但未启用 ⇒ `bin/nt_neocode.rs` 4000+ 行仍无人看）。
3. **dsh 批次 1**：施工单已入库（`docs/plans/2026-10-21-dsh-tui-batch1-construction-sheet.md`）⇒
   今日可接 **#6 / #16-17 / #20**（有真实生产臂）；**#134** 缺上游同面（只能熔炼为帮助文案分段）；
   **#196/199/200/202 建议整条推迟**（仓内无交互式轨迹场景，且该模块既有 4 个零消费函数 ⇒ 先落纯函数只会再添 F9 债务）。
   ⇒ 接线位置在 core 侧（TUI 按键处理分支）⇒ 须**独占窗口**。
4. **deny 源合一（B3）**：施工单已入库（`docs/plans/2026-10-21-neocode-deny-source-merge-plan.md`，539 行）
   ⇒ 六步里步 1（枚举下沉）与步 4/5（core 侧接线）都要动 core ⇒ 须**独占窗口**；
   ⛔ 施工单列出的风险点要照做：映射漏项 ⇒ **不放行**；`Ask` 暴露面照旧暴露、执行期问。
5. **SSRF 最小闭环**：`neotrix-core/src/l1_action/nt_io/nt_io_provider/gateway/` 9 个文件他窗 WIP ⇒ 不代改
   （TODO `neocode-provider-ssrf-guard`）。
6. **贸易落库面**：`nt_trade_store.rs` / `nt_trade_pipeline.rs` 仍他窗 WIP ⇒ 等 clean（施工单已备：
   `docs/plans/2026-10-20-trade-persistence-layer-plan.md`）。

### §25 收工自查

**25.1 worktree 去向**

```
$ sh plugins/scripts/ops/nt_worktree_gate.sh check     # rc=4
[worktree-gate] worktree=5 个 | 合计 6740M | target 占 32M
[worktree-gate] 带未提交改动: 3 个 | 近3h有改动: 4 个
[worktree-gate] ⛔ 3 个 worktree 的未提交改动不在任何提交里：
[worktree-gate]      ⛔ /private/var/.../T/nt_p1_verify
[worktree-gate]      ⛔ /private/var/.../T/opencode/nt_pet_verify
[worktree-gate]      ⛔ /private/var/.../T/opencode/nt_v3_verify
[worktree-gate] 💾 兜底 patch 存量：20 个 / 26M
```

本窗新建的 worktree **两个，均已定向回收**（用 `prune-one`，不碰他窗）：

| worktree | 用途 | 去向 |
|---|---|---|
| `.worktrees/meta-gate-2026-10-21` | 干净检出上跑元门 `check-gate-satisfiable.sh` | 已 `prune-one --now` 移除（dirty=0） |
| `.worktrees/readout-2026-10-21` | 干净检出上重记读数基线 ＋ 复验两道门 | 收工前 `prune-one --now` 移除 |

⇒ ⛔ 那 3 个带未提交改动的 worktree **不是本窗开的** ⇒ 不动（门要求先 patch 兜底，归属窗自决）。

**25.2 未提交改动的去向**

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `crates/nt-neocode-rules/src/*.rs`（15 个） | 20 条 clippy 存量清零 | ☐ 已提交（`6f4e29cb8`） |
| `plugins/scripts/ops/nt_clippy_baseline.py` ＋ `check-clippy-baseline.sh` ＋ `clippy-baseline.txt` | 棘轮门成体（含作用域机制） | ☐ 已提交（`6f4e29cb8`） |
| `.github/workflows/lint.yml` ＋ `ci.yml` | 两条 clippy 腿纳入规则 crate | ☐ 已提交（`6f4e29cb8`） |
| `docs/plans/2026-10-21-dsh-tui-batch1-construction-sheet.md` ＋ `docs/plans/2026-10-21-neocode-deny-source-merge-plan.md` | 两份施工单 | ☐ 已提交（`6f4e29cb8`） |
| `docs/architecture/neocode/NEOCODE-ADJUDICATION-2026-10-21.md` | B3-1/B3-3 勘误 | ☐ 已提交（`070eea34e`） |
| `TODO.yml` | 退场 1 条 ＋ 更新 1 条 ＋ `total_items` 85→84 | ☐ 已提交（`070eea34e`） |
| `plugins/scripts/neocode-readout-baseline.txt` ＋ `docs/architecture/neocode/NEOCODE-MATURITY-REFRESH-2026-10-20.md` | 基线重记 ＋ §1.1 同步 ＋ 合计行勘误 | ☐ 已提交（`61201a692`） |
| `crates/nt-neocode-rules/src/nt_neocode_markdown.rs` | 他窗 emoji 剥离 WIP | ☐ **明确不动**（非本窗改动 ⇒ 未纳入任何提交） |

**25.3 门状态**

- `nt_worktree_gate.sh check` 的 exit code：**4**（他窗 3 个 worktree 带未提交改动 ＋ 主树 318 处未提交 ⇒ 非本窗引入）。
- 本窗改过 `.rs` ⇒ `nt_lock_audit.py` **已重跑**：`[lock-audit] 扫描 neotrix-core/src — 可疑 0 处`（rc=0）。
- 本窗**未**跑 `cargo xl` / `cargo check -p neotrix --lib`（机器紧：实测同时有 6 个 cargo/rustc 在跑；
  `nt_mem_gate.sh` 报 OPEN 但 avail≈3GB）⇒ ⇒ **core 侧无编译验证**，见 §24 第 1 条。
- 本窗自跑且绿的门（干净检出 @`61201a692` 实测）：`check-clippy-baseline.sh --strict` rc=0 ·
  `check-neocode-readout.sh --strict` rc=0 · `check-gate-satisfiable.sh` 中我的门 **Q2=0 Q1=0**（Q1/Q2 语义＝
  「当前是否绿」＋「登记表 selftest 是否绿」⇒ 两项皆 0 即**绿被证**）·
  `nt-no-star-noise.sh` 本窗文件不在 FAIL 名单 · `nt_molt.py --check` OK（84 条在账）。
- 元门 `check-gate-satisfiable.sh` 整轮**未跑完**（280s 超时，脚本逐门流式输出）⇒ 只能证明**我的门那一行**。

**25.4 记录硬核验**

- ☐ 关键动作当轮硬验：三个提交号均用 `git show --name-only` 核对过文件清单（`6f4e29cb8` 22 个、
  `070eea34e` 2 个、`61201a692` 2 个 ⇒ 全部等于我声明的清单）⇒ 另用 `git log -S` 核对改动归属。
- ☐ 时间戳实测：本节标题时间取自 `date "+%Y-%m-%d %H:%M"`（不凭印象）。
- ☐ 三载体对账：TODO.yml（`nt_molt.py --check` ⇒ 84 条）· session 工单（§24 六项）· 本交接件状态表 ⇒ 无「已完成滞留」。
- ☐ 重章：本件写完即 `python3 plugins/scripts/ops/nt_handoff_attest.py stamp` ⇒ `verify` 得 rc=0。

### 25.5 跨窗文件演化（交接时点的实况，防下一窗误判「谁写的」）

`plugins/scripts/ops/nt_clippy_baseline.py` 在本窗提交（`6f4e29cb8`）**之后**被另一窗继续扩写
⇒ 提交后 `git status` 显示该文件 M ⇒ **不是本窗漏提交**，是他窗的续作。实测核实：

- 他的版本**保留**本窗的作用域机制（`format_baseline(sites, version, scope=None)` ＋ `# scope:` 首行
  ＋ `baseline_scope()` ＋ scope 缺失⇒退出码 2）⇒ 是**在我版本之上的扩写**，不是替换。
- 自证从本窗的 **12 态扩到 13 态**（新增「JSONL 逐行解析 ⇒ 采到 2 条位点」回归钉）
  ⇒ `python3 plugins/scripts/ops/nt_clippy_baseline.py --selftest` ⇒ rc=0（ALL PASS）。
- 装饰符号 0 处（本窗清的 6 处未被重新引入）。
- **兼容性实测**：本窗提交的基线文件（首行 `# scope: nt-neocode-rules`）能被他的版本正常读取
  ⇒ `check-clippy-baseline.sh --strict` ⇒ rc=0（crates=1 / new=0）⇒ **两版基线互通**。

⇒ ⇒ 故本窗**不争抢该文件**（AGENTS.md「同文件不要两个窗口并行改」）⇒ 待他窗提交后，
基线与门仍一致 ⇒ 无需返工。⚠️ 若后续两窗同时改同一判据体 ⇒ 以**自证态数更多**且
`--strict` 在干净检出上 rc=0 者为准。

## §26 「按推荐执行」第四轮：clippy 净身批量入腿 ＋ 门审计 F2/F3/F4/F5/F7/F8 落地（2026-10-21 14:1x–14:4x）

### 26.1 四笔提交（归属已用 `git show --name-only` ＋ `git log -S` 自查）

| 提交 | 内容 | 文件数 |
|---|---|---|
| `25e4c59d4` | 5 个 crate 的 11 条 clippy 存量清零 | 6 |
| `754e6134d` | clippy 棘轮门：堵假绿通道 F4 ＋ 棘轮只向下 F5（强制）＋ 基线作用域扩到 10 crate ＋ 登记表两条陈旧 note 更正 | 3 |
| `9dcf0076f` | 再纳入 9 个 crate 进两条 CI clippy 腿 ＋ lint.yml 工具链钉回仓库钉版 | 2 |
| `6f9134b98` | 门审计 F2/F3/F7/F8 四条判据缺陷修复（子代理产出，主代理复核后提交） | 3 |

### 26.2 本轮**推翻自己上一轮推荐**的一条事实：本地「0 告警」不迁移到 CI

上一轮的推荐是「净身再入腿」。执行前复核 CI 现状时实测到：

- `rust-toolchain.toml` 钉 **1.95.0**（2026-10-19 立，run-66 定性产物）；
- 但 `.github/workflows/lint.yml` 用 `dtolnay/rust-toolchain@stable` ⇒ 装「最新 stable」
  ⇒ **覆盖**了仓库的钉版 ⇒ CI 实际跑 rustc 1.99.1（run-66 实测）；
- 仓内已记录后果：run-65/66 两条 clippy 腿**累积 142 条 deny 而双红**
  （TODO `ci-clippy-1.99-lint-drift` 的原始证据）。

⇒ ⇒ 若按原推荐直接「把净身好的 crate 加进 CI 腿」，本地 1.95 的 0 告警在 CI 的 1.99 上
**不成立** ⇒ 加进去的是**假门**。⇒ 故本轮先修工具链口径，再入腿。

- 修法：`lint.yml` 的 fmt/clippy 两腿改成 `dtolnay/rust-toolchain@master` ＋ `toolchain: 1.95.0`。
  为什么不用版本 ref：实测 `refs/tags/1.95.0` 与 `refs/tags/1.85.0` **均 404**
  ⇒ dtolnay/rust-toolchain 只有 stable/beta/nightly/master 四个 ref。
- `ci.yml` 的 `setup-rust-toolchain@v1` 未给 toolchain 输入 ⇒ 按动作文档读仓库的
  `rust-toolchain.toml` ⇒ 已是 1.95.0 ⇒ **本次不动其动作**。
- 副作用（已知代价，写明以便复审）：版本号现在写在**两处**（toml ＋ lint.yml）⇒ 已登记
  TODO `ci-toolchain-pin-consistency`（要一道机器门把两者钉在一起，防同类漂移复发）。

### 26.3 门审计 10 条发现的处置（本轮 6 条落地、1 条决策、3 条转 TODO）

| 编号 | 状态 | 证据 |
|---|---|---|
| F2 cap-dup 漏判 `pub(crate)/pub(in)/const/unsafe` 形态 | 已修 | 抽出 `_VIS`/`_FN_QUAL`/`_CONST_KW` 单一口径，def 规则与判据体共用；实测 15 种 fn 形态 × 两口径 0 不一致 |
| F3 selftest 不打真登记表 ＋ allow 无上限 | 已修 | `ALLOW_MAX=1`（超限须 note 同时含「allow>1」与「exempt:」）；selftest 新增打真 `DEFAULT_CAPS` 两态 |
| F4 clippy 门「采集全废＋基线为空 ⇒ 恒绿」 | 已修 | `parse_clippy_json` 回传解析对象数；只剩 1 个对象 ⇒ rc=2；`success=false` ⇒ rc=2。**该通道当时是开的**（基线为空） |
| F5 `--update-baseline` 可把棘轮推高 | 已修 | 旧作用域内出现基线里没有的 lint ⇒ rc=2 且基线不被改写；新 crate 入棘轮允许但打印 NOTE |
| F7 死用例门 `scanned==0` 假绿 | 已修 | `decide_rc`：`scanned==0 ⇒ rc=2`；输出加「扫描范围：N 个文件｜测试属性 M 处」 |
| F8 读数门 `--update-baseline` 吸收他窗 WIP | 已修 | 写基线前查四域 `git status --porcelain`（目录域给目录、单文件域给该文件）⇒ 非空即 rc=2 并列出挡路文件 |
| F1 4 门未接 CI ⇒ 元门 ALWAYS_RED 增 1 | **决策转 TODO** | 见 26.6；两条路径：(a) 接进 ci.yml ＋ `nt_affected_gates.py`（他窗在动，须先复核归属）；(b) 先把 acp-server 收敛成薄适配 |
| F6 死用例门不抓「mod 未挂进模块树」 | 转 TODO（不重复实现） | 与 `check-truth-surface.sh` 的 UNDECLARED 判据重叠 ⇒ 只需在门头注明分工 |
| F9 登记 note 陈旧（2 条） | 已修 | clippy 行「基线尚未生成／本门恒红」→ 现为基线已生成、rc=0；readout 行 → 已按干净检出重记 |
| F10 clippy 作用域只覆盖 16 crate 中的 1 个 | **本轮已解** | 作用域扩到 **10 个 crate**（存量 0 条 ⇒ `SUMMARY crates=10 new=0 fixed=0`，`--strict` rc=0） |

### 26.4 本窗自踩的坑（写下来防复犯）：**自证用例「通过」但不具备区分力**

⑭ 号用例（格式漂移 ⇒ rc=2）首版**判绿但拦不住东西**：它靠「基线非空」判红，
而不是靠新加的漂移判据 ⇒ 摘掉漂移判据后它照样绿 ⇒ **报 PASS 却结构上不可能失败**。
发现方式：变异探针（摘掉漂移判据 ⇒ 期望变红，实测仍 rc=0）。
⇒ 修法：用**空基线**夹具重做（没有漂移判据时它会走「两侧皆空 ⇒ 绿」⇒ 区分力成立），
复测变异探针 ⇒ rc=1、`FAIL(14)`。
⇒ **教训**：自证用例的「判红路径」必须与被测判据**同一条路径**，否则它测的是别的东西；
每次新增判据都要问「去掉判据 ⇒ 本用例会红吗」。

### 26.5 门自证与实测（全部主代理亲自复跑，不采信转述）

- `nt_clippy_baseline.py --selftest`：**17 态全过 rc=0**（13⇒17，新增 ⑭⑮⑯⑰）。
  变异证据（探针在临时目录，未进工作树）：摘掉漂移判据 ⇒ `FAIL(14)` rc=1；
  摘掉棘轮判据 ⇒ `FAIL(16)` rc=1。
- `nt_capability_duplication.py --selftest`：**25 态 rc=0**；真仓 rc=1（acp-server 2 处实现＝真缺陷，未放宽登记）。
- `nt_test_registration_check.py --selftest`：**10 态 rc=0**；真仓 rc=0（3025 文件／18626 处测试属性）。
- `nt_neocode_readout.py --selftest`：**11 态 rc=0**；真仓 rc=1（3 项漂移全部来自他窗未提交改动）。
- `nt_lock_audit.py` rc=0 · `nt_molt.py --check` OK（**85 条**在账，无重复 id）· YAML 独立解析通过。
- clippy 净身实测：`cargo clippy --no-deps -p <5 crate> --lib` 合计 **0 条**；
  CI 确切命令 `RUSTFLAGS="-D warnings" cargo clippy --no-deps`（10 crate 合并一次）**rc=0**；
  `cargo test --lib` 5 crate 合计 **262 测试全绿**。

### 26.6 在飞与未验证项（交棒清单，诚实写）

1. **子代理 B/C 仍在跑**（`neotrix-types` 11 条、`neotrix-gateway` 14 条、`neotrix-reasoning` 7 条）
   ⇒ 本窗**未**把它们入腿、**未**提交其改动；等它们回来后复核再入腿。
2. **`nt-core-capability-tree` 36 条** ⇒ 6 个文件他窗有未提交改动 ⇒ 本窗不动 ⇒ TODO `capability-tree-clippy-debt`。
3. **F1（4 门未接 CI）** ⇒ 未决。裁决倾向：先做 (b) 收敛 acp-server（真缺陷，且能让 cap-dup 转绿），
   再做 (a) 接线；禁止为了元门少一条 ALWAYS_RED 而放宽登记。
4. **lint.yml 工具链改动**只能在 CI 上验 ⇒ 本地无法证明 CI 会绿（本地是 1.95，CI 改后也是 1.95，
   但 runner 镜像/缓存差异未验）⇒ 待 CI 首跑观察。
5. **`--all-targets` 扩面**（裁决 A1 ③）未做 ⇒ 本轮入腿仍是 `--lib`。
6. **core lib 编译验证仍无 rc**（上轮 `cargo check -p neotrix --lib` 1h20m 未出）⇒ 本窗**不**宣称 core 侧已验证通过。

### 26.7 跨窗文件演化（防下一窗误判「谁写的」）

- `plugins/scripts/ops/nt_clippy_baseline.py` 与 `plugins/scripts/gate-registry.tsv` 在本窗提交前
  含**他窗未提交**的改动（selftest ⑬ JSONL 回归钉、登记表 clippy 行的夹具清单补一句）
  ⇒ 随本窗 `754e6134d` 一并落盘（`--only` 取的是工作树内容）⇒ **已在该提交信息里写明**，
  并实测其自证态全绿。
- `TODO.yml` 同样含他窗未提交的新增条目（他窗的「域轴取值集融合」1 条）⇒ 随本窗提交落盘
  ⇒ 已在提交信息里写明。⇒ 内容不丢（两窗内容都在账上，85 条、无重复 id），只有归属被混在一起。

### §26.8 收工自查（模板 §8 逐项）

- ☐ 关键动作当轮硬验：四个提交号均用 `git show --stat` 核对过文件清单（6/3/2/3 个，全部等于我声明的清单）
  ⇒ 另用 `git log -S` 核对改动归属。
- ☐ 时间戳实测：本节标题时间取自 `date "+%Y-%m-%d %H:%M"`（14:48）。
- ☐ 三载体对账：TODO.yml（`nt_molt.py --check` ⇒ 85 条）· 本节 26.6 六项在飞 · 本窗状态表 ⇒ 无「已完成滞留」。
- ☐ 门记录带核实时间戳：26.5 各条均为本轮实跑（工具链钉版实测 14:2x–14:4x）。
- ☐ 重章：本件写完即 `python3 plugins/scripts/ops/nt_handoff_attest.py stamp` ⇒ `verify` 得 rc=0。

### 26.9 补记（F1 的另一半：两道门接进 CI，2026-10-21 15:0x）

§26.3 把 F1 记成「决策转 TODO」后，本窗继续把**可做的那一半**做掉了：

- **接进 CI 的两道**（纯 Python、平台无关、秒级；按仓内惯例先探针后门）：
  `check-neocode-readout.sh`（探针 ＋ `--strict`）、`check-test-registration.sh`（探针 ＋ `--strict`）
  ⇒ 进入 `.github/workflows/ci.yml` 的 `check` job（该 job 现有 53 步）。
  接前实测：**干净检出 @HEAD** 两门均 rc=0（drift=0；3025 文件／18608 处测试属性／0 发现）⇒ CI 上是绿的。
- **刻意不接的两道**（理由已写进 ci.yml 注释，防下一窗误判「漏了」）：
  `check-clippy-baseline.sh` —— 12 个已入腿 crate 存量为 0 ⇒ CI 的 `cargo clippy -D warnings`
  硬腿比棘轮门**更严** ⇒ 边际价值小；且本门在 CI 要真跑 cargo（慢），基线又是在 macOS 上录的
  ⇒ 跨平台 lint 集合差异会让它假红 ⇒ 待有 crate 带存量 lint 时再接。
  `check-capability-duplication.sh` —— 真仓 rc=1（acp-server 两处实现＝**真缺陷**）⇒ 接线即 CI 常红
  ⇒ 先收敛再接（TODO `cap-dup-acp-server-converge`）。
- **触发路径登记**：`nt_affected_gates.py` 新增 `neocode` 规则（读数门四个域）＋ 把死用例门挂进
  `core`/`crate` 两条。**新规则刻意排在 `core` 之前** —— 该文件顺序即优先级（先命中先生效）
  ⇒ 排在 `core` 之后时，core 里的 neocode 改动会先命中 `core` 规则 ⇒ 这道门**永远不被触发**。
  规则命中实测 6/6 符合期望（四域 ⇒ neocode；core 其它路径 ⇒ core；crates/* ⇒ crate）。
- 门登记表两条 note 随之更正（此前写「本窗只立门 + 登记，未改 ci.yml」已不成立）。

⇒ **F1 现状**：4 门里 2 门已接 CI ＋ 2 门有明确不接的理由与复审条件；剩余的
「cap-dup 常红」与「clippy 棘轮门接线」两个尾巴都挂在 TODO 上，不是遗漏。

### 26.10 子代理两路落地（2026-10-21 15:2x–15:5x）＋ 本窗独立复核

两路子代理（`neotrix-types` 11 条；`neotrix-gateway` 14 条 + `neotrix-reasoning` 7 条）跑完后，
**主代理逐条读了 diff 并自己实跑判据**（不采信转述）：

| crate | 存量 | 现状（我实跑） | 测试 |
|---|---|---|---|
| neotrix-types | 11（另 5 条在测试代码） | `--lib` 0 条、**`--all-targets` 0 条** | 431 passed |
| neotrix-gateway | 14 | 0 条 | 35 passed |
| neotrix-reasoning | 7 | 0 条 | 13 passed |

- CI 确切命令（`RUSTFLAGS="-D warnings"`）三 crate 合并跑 **rc=0**。
- `neotrix-types` 带 `#![deny(warnings)]` ⇒ 另核 **`cargo build` / `cargo check` rc=0**
  （重点核 `#[expect]` 未兑现会不会变成构建错误：实测 `unfulfilled` 命中 **0** ⇒
  rustc 不检查未激活工具 lint 的期望 ⇒ 安全）。
- 我额外核了两处等价性前提：`reasoning/kron.rs` 的 `angles` 长度 == `dim / DEFAULT_BLOCK_SIZE`
  由构造函数保证且 `dim` 构造后不再改；`types` 的 `needless_range_loop` 里索引 `i` 仍被用作
  `module_costs` 下标 ⇒ 语义未变。

**本轮最有价值的一条不是 lint，是语义**：gateway 裁决链存在**真 fail-open** ——
`DebiasConfig.self_preference_penalty` 是外部可写的 f64 ⇒ NaN 进入 `median`/`agreement` ⇒
「NaN < 阈值」恒为 false ⇒ 裁决从 Review 翻成 **Pass（放行方向）**。
修法＝`clamp_unit_score(v)`（NaN 落 0，保留旧 `v.max(0.0).min(1.0)` 语义）＋ 两条回归钉。
⇒ **教训**：把 `max/min` 机械换成 `clamp` 时，**NaN 语义变化可能翻转安全裁决**；
本仓的 lint 修复必须带「这个值从哪来、能不能是 NaN」的取证，不能只看类型。

**元门（门可满足性）在干净检出 @HEAD 上的实测**（共享工作树脏 ⇒ 门 exit 4 拒跑 ⇒ 改用
`git archive HEAD` 造干净树）：

```
check-clippy-baseline.sh        Q2=0  Q1=0   ← 绿且被证
check-neocode-readout.sh        Q2=0  Q1=0
check-test-registration.sh      Q2=0  Q1=0
check-capability-duplication.sh Q2=1  Q1=0   ← Q2=1 是真缺陷（acp-server 两处实现），不是门坏了
```

（整门 rc=1：全仓 14 道恒红 ＋ 4 道探针失败 ⇒ **仓级既存状态，非本窗引入**。）

**本窗最终口径**：

- **CI clippy 硬腿：16 个 workspace crate 里 15 个已入腿**（余 `nt-core-capability-tree`：
  36 条存量且 6 个文件有他窗未提交改动 ⇒ 本窗不动 ⇒ TODO `capability-tree-clippy-debt`）。
- **clippy 棘轮门基线作用域：13 个 crate**（存量 0 条 ⇒ `--strict` rc=0，
  `SUMMARY crates=13 new=0 fixed=0`）。
  口径对照：硬腿 15 个（含 `neotrix` 与 `neotrix-neobot`）／棘轮作用域 13 个（不含那两个）
  ⇒ **不矛盾**：那两个的存量是 0 且已被更严的 `-D warnings` 硬腿覆盖 ⇒
  棘轮作用域只收「带存量、需要豁免」的 crate。
- 本窗共 **12 笔提交**（含 2 笔子代理产出、2 笔门判据修复、2 笔 CI 接线、2 笔文档），
  全部 `--only` 提交并用 `git show --stat` ＋ `git log -S` 自查归属。

### 26.11 收尾时抓到的**他窗在飞改动**（不是本窗引入，但会挡本地门跑）

本窗最后复验时，clippy 棘轮门（13 crate 作用域）突然从 rc=0 变成 **rc=2**，
报 `could not compile nt_core_capability_tree (lib)`。按「扫出告警先读现场证实/证伪再动代码」，
逐层取证：

1. 错误本体：`crates/nt-core-capability-tree/src/fusion.rs:55` 的 match **非穷尽**
   （`Domain::Physical` / `Domain::Feel` / `Domain::FileAbility` 等 4 个变体未覆盖）。
2. 变体定义在 `crates/nt-core-capability-tree/src/node.rs` ⇒ 该文件**在他窗未提交改动**里。
3. 关键取证：`git show HEAD:…/node.rs | grep -E 'Physical|Feel|FileAbility'` ⇒ **HEAD 里没有**
   这几个变体 ⇒ 它们只存在于工作树 ⇒ **已提交状态可编译**（CI 不受影响）。
4. 旁证：`fusion.rs` **不在**他窗改动名单里 ⇒ 他们改了枚举却还没更新穷尽匹配 ⇒
   编译失败是**在飞**状态，不是提交事故。

⇒ ⇒ 结论：**不是本窗引入**（capability-tree 不依赖 neotrix-types ⇒ 本窗的 types 改动
不可能影响它；且 HEAD 可编译）。⇒ 本窗**不动**那 6 个文件（归属纪律：他窗在改）。
⇒ 但它给出一条**门操作纪律**：本地门被**依赖 crate 的编译失败**挡住时，
必须先判「被挡的是谁」再判「我的门坏了没有」——门返回 rc=2 是**正确**行为
（判据拒绝在依赖编不过时给绿），不是门失灵。
⇒ 权威口径仍取**干净检出 @HEAD**（CI 口径），见 §26.10 的元门结果与本节末记。

### 26.12 收尾复验（干净检出 @HEAD ＝ CI 口径）

| 判据 | 结果 |
|---|---|
| `check-clippy-baseline.sh --strict`（13 crate 作用域） | **rc=0**（`SUMMARY crates=13 new=0 fixed=0`） |
| `nt_clippy_baseline.py --selftest` | rc=0（**17 态**） |
| `nt_capability_duplication.py --selftest` | rc=0（**25 态**）；真仓 rc=1（真缺陷） |
| `nt_test_registration_check.py --selftest` | rc=0（**10 态**）；真仓 rc=0（3025 文件／18626 属性） |
| `nt_neocode_readout.py --selftest` | rc=0（**11 态**）；真仓 rc=1（3 项漂移全来自他窗 WIP） |
| `nt_molt.py --check` | OK（**87 条**在账，无重复 id） |
| `nt_lock_audit.py` | rc=0（可疑 0 处） |
| `nt_ci_wiring.py` | rc=1 ＝ **既存**（改动前同样红；缺陷在「Reflex-mechanism gate 设了 continue-on-error」⇒ 失败不红，非本窗引入） |
| `check-ci-refs.sh --strict` | rc=0（12 workflow、bad refs 0）⇒ 我新接的门不是幻影门 |
| 装饰符号 | 本窗文件不在 `nt-no-star-noise.sh` 的 FAIL 名单 |

**Windows 腿的前置核对**：读数门靠「行数」判定，而 Windows runner 上 git 默认 CRLF 转换 ⇒
若按字节数算行会漂 ⇒ 实测该门用 `path.read_text().splitlines()`（Python 通用换行 ⇒ CRLF 与 LF
同行数）⇒ **CRLF 安全** ⇒ Windows 腿不会假红。

⇒ ⇒ 本窗结论：**16 个 workspace crate 里 15 个进了 CI 的 `-D warnings` 硬腿**（余
`nt-core-capability-tree`，36 条存量受阻于他窗在飞改动）；**clippy 棘轮门作用域 13 个 crate、
存量 0、干净检出 rc=0**；**四道新门中两道已接 CI ＋ 两道有明确不接理由与条件触发点**；
**门审计 F2–F9 共 8 条缺陷全部落地**（F1/F10 见表内状态）。

## §27 「按推荐执行」第五轮：capability-tree 净身（只碰干净文件）＋ 两道结构性门（2026-10-21 15:2x–16:3x）

### 27.1 本轮四笔提交

| 提交 | 内容 | 文件数 |
|---|---|---|
| `3432ec578` | nt-core-capability-tree 的 28 条 clippy 存量（**只改 6 个干净文件**，8 条留给他窗） | 6 |
| `c8c70c9b8` | 把剩下 3 处 `dtolnay/rust-toolchain@stable` 钉回仓库通道（1.95.0） | 3 |
| `4959cf453` | 建两道结构性门（clippy 覆盖 ＋ 工具链钉版一致性）＋ 登记 ＋ 接线 | 7 |
| 本轮末笔 | TODO 蜕皮（钉版门条目退场）＋ 交接件 §27 | 2 |

### 27.2 capability-tree：按**归属纪律**只修干净文件（36 → 余 8）

该 crate 有 8 个文件在他窗未提交改动里（`dispatch.rs` / `market.rs` / `fusion.rs` / `node.rs` /
`nt_verdict.rs` / `planner.rs` / `spine.rs` / `tests/spine_planner_e2e.rs`，其中 `node.rs` 与
`fusion.rs` 在我开工前 10 分钟内还在被改）⇒ ⇒ **本窗一个字节都不碰那 8 个文件**，
只改 6 个干净文件 ⇒ 把 36 条存量里的 **28 条**清掉，余 8 条连**精确位点**写进 TODO
（`dispatch.rs` 4 条 / `fusion.rs` 1 条 / `market.rs` 3 条）。

两条值得记的改法：

- **17 条 `result_large_err`**：根因＝`TermError` 的 `TypeMismatch` 变体带 4 个 String ＋
  一个 `Option<HoleHint>` ⇒ 整个枚举约 184 字节 ⇒ 本文件 17 处 `Result<_, TermError>` 全触发。
  ⇒ 修法＝**只把最大变体的载荷装箱**（新增 `pub struct TypeMismatchDetail`，变体改成
  `TypeMismatch(Box<TypeMismatchDetail>)`）⇒ 枚举降到约 56 字节 ⇒
  **所有函数签名不变**（错误类型仍是 `TermError`，不是 `Box<TermError>`）。
  兼容面已核：`TermError` **仓外 0 处引用**（实测）。
- **`unnecessary_sort_by` 用 `sort_by_cached_key` 而不是 clippy 建议的 `sort_by_key`**：
  本仓 `sort_key` 每次调用都 `term.render()` 分配一个 String，而 `sort_by_key` 会对每个元素
  **多次**调用键函数 ⇒ 分配次数从 O(n) 涨到 O(n log n)；
  `sort_by_cached_key` 每元素算一次 ⇒ 分配次数与原 `sort_by` 相同，且两者都是**稳定排序**
  ⇒ 排序结果一致。⇒ **工具建议 ≠ 最佳改法**。

### 27.3 两道结构性门（子代理撞限流未成 ⇒ 本窗自建）

| 门 | 判据 | 自证 | 真仓 |
|---|---|---|---|
| `check-clippy-coverage.sh` | 真源＝根 `Cargo.toml` 的 `[workspace] members`（逐成员读 `[package] name` ⇒ **目录名 ≠ 包名**）⇒ 每个包名都要出现在某条 `cargo clippy ... -p <包名>` 里（**注释行不算覆盖**） | 6 态 | rc=1，如实报出 `nt_core_capability_tree` 未进腿 |
| `check-toolchain-pin.sh` | 真源＝`rust-toolchain.toml` 的 channel ⇒ 每个 workflow 的工具链动作必须服从它（`@stable/beta/nightly` ⇒ 违例；`@master` 须给输入且相等；`setup-rust-toolchain` 不给输入 ⇒ 合规） | 6 态 | **立门当日抓到 3 处真缺口** ⇒ 修完 violations=0 |

两道的退出码口径统一：`0` 通过 / `1` 违例（`--strict`）/ `2` **判据无法判定**
（读不到真源、目录为空、members 为空 ⇒ 宁可 rc=2 也不许假绿）。

**门抓到了我上一轮自己的漏修**：上一轮我只把 `lint.yml` 的 fmt/clippy 两条腿钉回仓库通道，
**漏了它的 test 腿**，另有 `performance.yml` / `bench.yml` 两处 ⇒ 共 3 处仍用 `@stable`
⇒ 本轮由门抓出并修掉（`c8c70c9b8`）⇒ **门的价值当场兑现**（不是「立了没人跑」）。

⇒ 接线：`toolchain-pin` 用 `--strict`（现在绿 ⇒ 硬门）；**`clippy-coverage` 刻意用 advisory**
（不带 `--strict`）—— 它当前报出的缺口是**待清债**（capability-tree）⇒ 让它在 CI 日志里可见，
但**不因此把 CI 判红** ⇒ 待该 crate 入腿后改 `--strict`（已写进登记 note 与 TODO）。

### 27.4 本窗发现的**既存**失败（干净检出 @HEAD 上就是红的）

`git archive HEAD` 造干净树后跑 `cargo test -p nt_core_capability_tree --lib`
⇒ rc=101，**240 passed / 1 failed** ⇒ `market::two_manifest_tests::json清单是编译期清单的超集`
（断言「NT-MEMORY::trade::trade_product_spec executability 漂移」）。
⇒ **已提交状态就红** ⇒ CI 该 crate 现在是红的 ⇒ 与本窗的 clippy 改动**无关**
（本窗改的 6 个文件都不在该断言的依赖路径上）⇒ 已登记 TODO `capability-tree-market-manifest-drift`。

### 27.5 ⛔ 一次**提交夹带**（按 AGENTS.md「说明」路径处理）

`4959cf453` 的 `ci.yml` 里**带进了他窗未提交的 `neobot-cli-e2e` job**（约 28 行）
⇒ 原因＝`git commit --only` 取的是**工作树内容**（已知副作用，AGENTS.md 已记）。
⇒ 处置：**内容完整无损**（该 job 在 HEAD 里完整存在、`ci.yml` 解析 OK、jobs 11 个），
但**归属被混在一起** ⇒ 按 AGENTS.md「要么移出工作树要么说明」取**说明**路径（本节即说明）。
⇒ 下一窗若要追这笔的归属，请注意 `git log -S 'neobot-cli-e2e:'` 的首次出现是 `4959cf453`（我的提交）。

### 27.6 在飞与未验证项（交棒清单）

1. **acp-server 两处实现的收敛**（子代理在跑，产出未到）⇒ 目标＝让能力重复门转绿 ⇒
   那道门才谈得上接进 CI（现在真仓 rc=1 ⇒ 接线即 CI 常红）。
2. **capability-tree 余 8 条**（在他窗 3 个 dirty 文件里）⇒ 清零 ⇒ 该 crate 入腿 ⇒
   **并把 `clippy-coverage` 从 advisory 改成 `--strict`**。
3. **`market` 清单漂移**（既存失败，§27.4）⇒ 需核 `config/market-manifest.json` 与
   `market.rs` 编译期清单是否同源。
4. **`cargo clippy --all-targets` 扩面**（裁决 A1 ③）仍未做 ⇒ 两条腿仍是 `--lib`。
5. **本窗未跑 core lib 的完整验证**（`cargo test -p neotrix --lib` 由子代理跑过：14722 passed /
   **2 failed**，两条失败他归因于他窗提交 `5033d7ab9`/`a10209f41`/`26ed8fbe3` ⇒ 本窗**未独立复核**，
   交棒时按「未核实」记）。

### 27.7 补记：acp-server 收敛落地 ⇒ **F1 全线闭合**（子代理产出 ＋ 主代理独立复核）

子代理把「acp-server」的两处实现收敛为一处：ACP 方法表 ＋ stdio 入口 ＋ 进程级共享 agent
只留在 `crates/neotrix-neobot/src/nt_acp.rs`；core 侧 `nt_io_neocodex/acp.rs` 改成**薄适配**
（只做形状搬运：请求 → JSON-RPC 行 → 真实现 → 响应帧），**公开面冻结**（签名/可见性/类型/
导出符号名一个都没改 ⇒ 因为 `nt_io_neocodex/mod.rs` 是他窗在飞文件）。
依赖方向 core → neobot 本就成立（`neotrix-core/Cargo.toml` 已依赖 `neotrix-neobot`）⇒ 无新增依赖。

**主代理独立复核**（干净检出 @HEAD ＋ 打该补丁）：

| 判据 | 结果 |
|---|---|
| `nt_capability_duplication.py` | **rc=0**（acp-server 记 1 个实现文件；另两条能力各 1 处 ⇒ 全绿） |
| 同门 `--selftest` | rc=0（25 态） |
| `cargo check -p neotrix-neobot --lib` | rc=0 |
| `cargo check -p neotrix --lib` | **rc=0**（3m44s） |

⇒ 能力重复门从「恒红」转绿 ⇒ 下一笔把它接进 CI（`--strict` 硬门）⇒ **F1 全线闭合**。

**2026-10-21 新立的六道门，现在的接线状态**：

| 门 | CI 形态 | 备注 |
|---|---|---|
| check-neocode-readout.sh | `--strict` 硬门 | 干净检出 @HEAD rc=0 |
| check-test-registration.sh | `--strict` 硬门 | 干净检出 @HEAD rc=0 |
| check-toolchain-pin.sh | `--strict` 硬门 | 立门当日抓到 3 处真缺口 ⇒ 修完 violations=0 |
| check-capability-duplication.sh | `--strict` 硬门 | 收敛后 rc=0 |
| check-clippy-coverage.sh | **advisory**（不带 `--strict`） | 如实报出 capability-tree 未进腿 ⇒ 待其入腿后改硬门 |
| check-clippy-baseline.sh | 暂不接 | 12 个已入腿 crate 存量为 0 ⇒ CI 的 `-D warnings` 硬腿比它更严 ⇒ 边际价值小；且要真跑 cargo、基线在 macOS 上录 ⇒ 跨平台 lint 集合差异会让它假红 |

### 27.8 ⛔ 第二次**提交夹带**（同一机制，第二次复现）

`3227f2671`（能力重复门接 CI）用 `git commit --only` 提交 `ci.yml` 时，**再次**夹带了
他窗未提交的 `Discipline-marker integrity gate` 步。
⇒ 与 §27.5 同机制（`--only` 取工作树内容 ＋ `ci.yml` 是共享热文件），
⇒ 两次**内容都完整无损**（他窗的改动仍在 HEAD 里、`ci.yml` 解析 OK、jobs 数正确），
只是**归属被混在一起** ⇒ 同样按 AGENTS.md 取**说明**路径。
⇒ 两条活样本已补进 TODO `commit-attribution-gate` 的证据（那正是治这个病的门，另一窗登记）。
⇒ **给下一窗的提醒**：`ci.yml` 是共享热文件 ⇒ 改它之前先 `git diff` 看有没有他窗的未提交改动；
若有 ⇒ 要么把自己的 hunk 做成补丁只入索引，要么在提交信息里写明夹带了什么。

### 27.9 收尾自查（模板 §8 逐项）

- ☐ 关键动作当轮硬验：本窗 7 笔提交（`3432ec578` / `c8c70c9b8` / `4959cf453` / `d20e5c1a9` /
  `385ba4605` / `3227f2671` / `bd34e32c0`）逐笔用 `git show --stat` 核对文件清单；
  去重后本窗触及 **21 个文件**（全是本窗声明范围内的）。
- ☐ 时间戳实测：本节时间取自 `date "+%Y-%m-%d %H:%M"`（16:0x）。
- ☐ 三载体对账：TODO.yml（`nt_molt.py --check` ⇒ 94 条在账、无重复 id、YAML 可解析）·
  本节 27.6 在飞清单 · 交接件状态表 ⇒ 无「已完成滞留」。
- ☐ 门记录带核实时间戳：§27.7 的复核表全部为 16:0x 实跑（干净检出 @HEAD ＋ 补丁）。
- ☐ 门自证态数（全部本窗亲自复跑）：clippy-coverage 6 · toolchain-pin 6 ·
  clippy-baseline 17 · capability-duplication 25 ⇒ 全 rc=0。
- ☐ 干净检出口径复验：`check-clippy-baseline.sh --strict` 在 `git archive HEAD` 造的干净树上
  ⇒ **rc=0**（crates=13 new=0 fixed=0）；`check-gate-satisfiable.sh` 元门在干净树上
  本轮 4 门 Q2/Q1 ＝ 0/0 · 0/0 · 0/0 · 1/0（cap-dup 的 1 是当时的真缺陷，本轮已收敛 ⇒ 现 0/0）。
- ☐ `nt_lock_audit.py` rc=0 · `nt_molt.py --check` rc=0 · 装饰符号门：我的文件不在 FAIL 名单。
- ☐ 重章：本件写完即 `nt_handoff_attest.py stamp` ⇒ `verify` 得 rc=0。

⚠️ **另需说明**：`TODO.yml` 是**共享追加台账**（各窗都往里写）⇒ 本窗用 `--only` 提交它时，
**他窗同期新增的条目**（本窗期间从 89 涨到 94 条）随工作树内容一并落盘 ⇒ 内容不丢、
条目都在账上，只是**归属被混在一起** ⇒ 同属 AGENTS.md 已记的 `--only` 取工作树内容的副作用。
⇒ TODO 的这类「共享追加」与 ci.yml 的「共享改写」不同：前者是**设计上的共享台账**，
后者是**同文件并行改**（风险更高，见 §27.5/§27.8）。

---

## §28 「按推荐执行」第六轮：--all-targets 扩面落地 ＋ 提交归属门 ＋ neobot 净身 60 条（2026-10-21 16:4x–17:39）

### 28.1 本轮五笔提交

| 提交 | 内容 | 文件数 |
|---|---|---|
| `1d54d3165` | 13 个小 crate 的 `--all-targets` 存量 20 条清零 ＋ **修掉他窗留下的已提交损坏**（neotrix-types 的 `Layer` 改名残留） | 12 |
| `c47fd319f` | 提交归属门（判据体 ＋ 薄壳）＋ AGENTS.md 接线 | 3 |
| `d17f6986b` | 13 个 crate 的 clippy 腿从 `--lib` 扩到 `--all-targets`（裁决 A1 ③ 落地） | 2 |
| `9df8854d2` | neobot 的 `--all-targets` 存量清掉 **60** 条（余 14 条全在他窗 WIP 文件里） | 19 |
| `828294db6` | 提交归属门登记进 gate-registry（opaque 类） | 1 |

### 28.2 顺手修掉的**已提交损坏**：neotrix-types 在 HEAD 上编不过

`git archive HEAD` 造的干净检出上 `cargo check -p neotrix-types --lib` ⇒ **E0432 x3**
（`core/nt_core_gwt/mod.rs:36` / `core/mod.rs:128` / `lib.rs:99`）。

根因＝**他窗**提交 `b825ecac4`（「域轴/层轴按裁决落地」）把 `pub struct Layer` 改名成
`LayerDescriptor`，但 3 处 `pub use` 没跟着改 ⇒ **已提交状态编不过 ⇒ CI 该 crate 是红的**。

本窗只改这 3 个**干净**文件（无人编辑）⇒ 仓外无人依赖 `neotrix_types::Layer`
（同名 `Layer` 是 `l0_substrate::nt_core_capability_types` 的另一个类型，实测 4 处引用
都在 core 内部且指的是后者）⇒ 改名不波及下游。判据：`clippy -D warnings --all-targets
-p neotrix-types` ⇒ rc=0。

⇒ **方法论**：这不是「他窗的锅」，是**已提交状态的锅** ⇒ 谁先看见谁修，别等作者回头。

### 28.3 裁决 A1 ③：clippy 腿从 `--lib` 扩到 `--all-targets`

此前两条腿都是 `--lib` ⇒ **tests / benches / bin 目标从来没人 lint**。今天实测：
13 个 crate 在 `--all-targets` 下有 **20 条**存量（`field_reassign_with_default` x12、
`assertions_on_constants` x4、`double_comparisons` / `manual_range_contains` /
`useless_vec` / `manual_repeat_n` 各 x1），**全在测试代码里** ⇒ 清零后扩面。

改法里两处值得记：

- **`assertions_on_constants`**：采纳 clippy 建议把断言挪进 `const { .. }` ⇒ 断言改在
  **编译期**成立（比运行时 `assert!` 更早暴露），不是「换个写法骗过 lint」。
- **`double_comparisons` 的一处恒真断言**：`assert!(bill.fog_domains > 0 || bill.fog_domains == 0)`
  而 `fog_domains: usize` ⇒ 该断言**对任何取值恒真、从未失败过** ⇒ 改写成 `>= 0` 会撞上
  `absurd_extreme_comparisons` ⇒ 正确处置是**删掉**（它本就没断言任何东西 ⇒ 不损失覆盖），
  并在原地写下「为何删」的理由 ⇒ 不在原地另造断言（凭空加断言会让测试因无关理由变红）。

判据（干净检出 ＋ 补丁，工具链 1.95.0）：
- `cargo clippy --no-deps --all-targets` 对 13 crate ⇒ **0 条**
- CI 确切命令 `RUSTFLAGS="-D warnings" cargo clippy --no-deps -p nt-neocode-rules --all-targets` ⇒ **rc=0**
- 同上 12 crate 合并一次跑 ⇒ **rc=0**
- `cargo test` 同 4 个受影响 crate ⇒ **698 passed / 0 failed**
- 门：`check-clippy-coverage` rc=0（仍如实报 capability-tree 未入腿）· `check-toolchain-pin --strict`
  rc=0（workflows=12 channel=1.95.0 violations=0）· 两门 `--selftest` rc=0 · 两个 workflow YAML 可解析

**跨平台无假红面**（这是扩面能不能进 CI 的前置判据）：这 13 个 crate 的
tests/benches/bin 目标里**零**平台 cfg（`neotrix-sysctl` 的 2 处
`cfg(target_os = "macos")` 在 **lib** 目标内，已被原腿覆盖）⇒ macOS 上未编译的
Linux-only 代码不存在 ⇒ 迁移无差异；且 CI 不带 `--all-features` ⇒ 编译面与本地一致。

**边界（不扩的 2 个）**：`neotrix` 与 `neotrix-neobot` 的腿**保持 `--lib`**，实测依据：
- neobot 在 `--all-targets` 下 **73 条**存量（完整采集，`build-finished success=true`）
- core 在该口径下**已见 3 条**（`nt_elf_layout_tests.rs` / `nt_io_provider/gateway/mod.rs`），
  全量条数未测完（core 的 14k 测试目标编译代价过高，本窗机器负载 11+ 未强行重跑）

⇒ 二者进不了 `-D warnings` 硬腿 ⇒ 债务记账于 §28.7。

### 28.4 提交归属门（治 `--only` 夹带的复发）

治的病：`git commit --only` 取的是**工作树内容**（无视 index）⇒ 共享工作树里会把他窗
未提交的改动一起提交。本仓实测复发两次（`4959cf453` 夹带别窗 `neobot-cli-e2e` job、
`3227f2671` 夹带 `Discipline-marker` gate），另有他窗反向夹带本窗 `TODO.yml` 改动。

判据（`plugins/scripts/ops/nt_commit_attribution.py` ＋ 薄壳 `plugins/scripts/check-commit-attribution.sh`）：
- 核心：**commit 的文件集 ⊆ 本窗声明的路径集**，差集非空即逐个点名
- 补丁模式：给 `--patch` 时，commit 的 diff 必须含该补丁全部改动行；超出部分逐行点名
  （默认只报告，`--extra-fatal` 才判红）—— 夹带**允许存在但必须被点名**
- 退出码：`0` 通过 / `1` 夹带 / `2` **判据没生效**（声明集空、commit 不存在或为合并提交、
  声明文件读不出）⇒ 不许「没声明就当全声明」的空转绿

可失败性证据（**本窗亲自复跑**，不是转述）：
- `--selftest` **16 态 rc=0**（活态 6 / 判红 3 / rc=2 死态 7，两态都在输出里）
- 真仓活态：`1d54d3165` ＋ 正确声明 12 条 ⇒ **rc=0**（undeclared=0）
- 真仓死态：同一提交只声明 2 条 ⇒ **rc=1**，逐条点名 10 个未声明文件
- 变异：把 `⊆` 比较改成恒真 ⇒ selftest 死态转红（14 通过 / 2 失败）

接线：`AGENTS.md` 的「提交用 `--only`」条目下加了机械版自查命令与 rc=2 语义
（该文件本窗开工时干净 ⇒ 无夹带）。登记：gate-registry.tsv 追加一行，**opaque 类**
——理由是本门需调用时提供声明集，无参数调用按纪律返回 rc=2 ⇒ 元门的 Q2 恒红检测会把它
误记为恒红 ⇒ 不登记成 injectable。元门口径（干净检出 ＋ 补丁）⇒ rc=0、未登记 0、
opaque 10、恒红 15（与登记前同数，**名单不含本门**）。

已知边界：**同文件内**他窗 hunk 混进已声明文件时，文件级判据看不见（需 `--patch` 逐行对账）。

### 28.5 neobot 净身 60 条（只碰干净文件）

73 条存量里 **59 条在干净文件**，本窗清掉 59 条 ＋ 另 1 条（`op_ref`，首轮脚本漏改，
补后复测才归零）＝ **60 条**；余 14 条**全在他窗在途的 `nt_agent.rs`（11）与 `nt_web.rs`（3）**里。

判据（干净检出 ＋ 补丁）：
- `cargo clippy --no-deps --all-targets -p neotrix-neobot` ⇒ rc=0，**剩余 14 条**且逐条可归到那 2 个文件
- `cargo test -p neotrix-neobot` ⇒ rc=0，**1328 passed / 0 failed**

四处改法值得记：
- **`too_many_arguments`**（`pet_plan_move` 12/10 参数）⇒ **标注豁免并写明理由**：该参数表是
  **刻意与上游契约逐项对齐**的（其 doc 自述 `_h` 仅为占位对齐）⇒ 改成结构体传参会破坏
  「与上游同签名」这条对齐关系 ⇒ 这是**有理由的豁免**，不是躲 lint。
- **`items_after_test_module`** ⇒ 只把 `mod tests` 之后的两个小 item（`trait ReplyOf` ＋
  impl，共 15 行）前移，**不搬整块测试模块**（否则是 1700 行噪音 diff，且共享树里必撞行）。
- **`while_let_loop` ×2**（`nt_tool_exec` / `nt_workspace`）⇒ 循环头那个 `let ... else`
  本就是 while-let 的形状 ⇒ 改写等价（`'bfs` 标签的 `break 'bfs` 语义不变）。
- **`type_complexity`** ⇒ 引入具名别名 `Summarizer` 压低复合度（**不改公开签名**）。

**故意没提交的一处**：`nt_http_engine.rs` 的 `len_zero` 1 行（描述非空断言改 `is_empty`）——
该文件在本窗改完后落进他窗 **299 行**的出网守卫 WIP（`nt_base_url_guard` /
`nt_redirect_guard`）⇒ 混提会把他的在途代码卷进本窗提交 ⇒ 只留工作树，等他提交时随之落地
⇒ **已提交状态里 neobot 的 `--all-targets` 存量是 15 条**（他 14 ＋ 这 1 条），
neobot 因此**仍不进** `--all-targets` 硬腿。

### 28.6 market 清单漂移：取证明白，但修法在别人手里

`capability-tree-market-manifest-drift`（干净检出 @HEAD 就红的既存失败）已由子代理取证到底：

- **真实状态＝可执行**：`nt_trade_product_spec.rs:902` 有真执行器 `:944` `ensure_product_spec_dispatcher()`
  → `:948-950` `register_dispatcher`，且 `:19` 的生产入口在调
- **`config/market-manifest.json` 是运行期真源且正确**（`executability: executable`），
  `market.rs:146` 的编译期兜底（`DeclaredOnly`）是**陈旧的** ⇒ 错的是 `market.rs`
- **全部漂移项**（不止一条）：`trade_product_spec`::executability ·
  `trade_production_logistics`::executability · `trade_production_logistics`::input_schema
  · 运行期独有 `trade_product_queue` · `trade_product_customers`
- 唯一不撒谎的修法在 `market.rs`（他窗在飞 ⇒ 不碰），且须**原子落地 4 个文件**：
  ① `market.rs` 改 2 个能力的 executability ＋ 补 JSON 那份 op schema（`input_schema_json`
  留 `None` 才与 JSON 的 `null` 一致）② `.neotrix/capability-blocking.json` 删这 2 条
  （reason 已过时）③ `plugins/scripts/probes/check-executor-registry.sh:23` 改注入目标
  ④ `plugins/scripts/check-executor-registry.sh` 判据 (b) 扩抽取范围（两个 id 是各层自注册）
  ⇒ 单改任一个都会把当前绿的门弄红

### 28.7 未做与阻塞（带位点，便于下一窗直接接手）

| 事项 | 阻塞原因 | 位点 / 处方 |
|---|---|---|
| capability-tree 余 8 条 clippy | 他窗在途改动占 2 个含 lint 的文件 | `dispatch.rs:104/212/407/537`（4 条）· `fusion.rs:207`（1 条）· `market.rs:226/234/235`（3 条）⇒ 净身后即可 16/16 入腿，且 `check-clippy-coverage` 可从 advisory 改 `--strict` |
| neobot 余 14 条 `--all-targets` 存量 | 他窗在途 | `nt_agent.rs:2362/4719-4722/5640/5938/7570/7982`（11 条）· `nt_web.rs:145/968`（3 条） |
| neobot 的 `len_zero` 1 行 | 同上文件有他窗 299 行 WIP ⇒ 未提交 | `nt_http_engine.rs:3418`（工作树里已改好，等他提交时落地） |
| core 的 `--all-targets` 全量条数 | 14k 测试目标编译代价过高，本窗机器负载 11+ | 已见 3 条（`nt_elf_layout_tests.rs:2113` ×2 · `nt_io_provider/gateway/mod.rs:1984` ×1）⇒ 需专项测量窗口 |
| market 清单漂移 | 修法在他窗在飞文件 | 见 §28.6 的 4 文件原子处方 |
| `TODO.yml` 补记本轮新债 | 该文件本窗全程含他窗在途改动（46 增 41 删）⇒ 不混提 | 本节 §28.3/§28.5/§28.7 即待入账条目：`neobot-all-targets-debt`（14 条 + 1 条待落地）· `core-all-targets-debt`（已见 3 条）· `clippy-leg-all-targets`（已落地 13/16）· `capability-tree-clippy-debt`（余 8 条，位点已更新） |
| 提交归属门登记 | 本窗已补（`828294db6`）⇒ 已解除 | 后续：CI 侧接不了（CI 不知道声明集）⇒ 该门是**本地纪律门**，靠 AGENTS.md 接线 |

### 28.8 收工自查

- 关键动作当轮硬验：本窗 5 笔提交（`1d54d3165` / `c47fd319f` / `d17f6986b` / `9df8854d2` /
  `828294db6`）逐笔 `git show --name-only` 核对文件清单 ⇒ 每笔都等于本窗声明的文件集
- 否定断言无截断：余 14 条 neobot 存量逐条归到 2 个文件；core 存量只写「已见 3 条」
  （**未写总量**）⇒ 不把「测到 3 条」说成「共 3 条」
- 门记录带核实时间戳：§28.3 的命令与退出码全部为 17:0x–17:3x 在**干净检出**上实跑
- 门自证态数（本窗亲自复跑）：commit-attribution 16 · clippy-coverage 6 · toolchain-pin 6
  ⇒ 全 rc=0；元门（干净树）rc=0 且未登记 0、恒红名单不含本门
- `nt_lock_audit.py` rc=0（改过 `.rs` ⇒ 已重跑，不是沿用旧值）
- 装饰符号门：本窗新写的注释与文档未引入装饰符号（`AGENTS.md` 那一处初稿写了 `⚠️`，
  已被本窗自己改掉 ⇒ 说明门在跑、纪律在生效）
- 重章：本节写完即 `nt_handoff_attest.py stamp` ⇒ `verify` 得 rc=0

---

## §29 「按推荐执行」第七轮：neocode 两套 deny 源合并 ＋ 隔离验证器 ＋ 两处已提交损坏修复（2026-10-21 18:0x–18:4x）

### 29.1 本轮提交

| 提交 | 内容 | 文件数 |
|---|---|---|
| `8189fba8d` | 隔离验证器（判据体 ＋ 薄壳 ＋ 登记） | 3 |
| `9754118a5` | 隔离验证器的注释修正 | 1 |
| `9b6cc56c7` | 修「改了门却没有复验它自己」：`SELF` 分支恒为空串 | 1 |
| `74a22ac85` | 修**已提交状态上就红**的执行器登记制门 ＋ 换掉失效的探针注入形态 | 3 |
| `37c0192fb` | TODO 退场 `verify-isolated-clean-tree`（工具已建成） | 1 |

⇒ 本轮起改用他窗新立的 `nt_commit_safe.sh` 提交（**临时索引** ⇒ 共享 index 不动）：
实测他窗的 24 个暂存条目全程原样；并发移动 HEAD 时它**安全中止**（不留半提交）。

### 29.2 neocode 两套 deny 源未合并（真缺陷，本轮修掉）

**根因比 TODO 记的更大**：规则层（config `[rules]`）原先**只对 CLI 的 `exec`/`run` 生效**
（`gate_exec` / `gate_run` 的调用点全在 `bin/nt_neocode.rs`）⇒ **agent 路径**（模型发起的
工具调用，TUI／桌面）**两道面都没接规则**：
- 暴露面：`visible_request_tools()` 只按运行时 `PermissionSystem::check` 判 Deny
  ⇒ 被 config 规则 deny 的工具，**名字与描述仍进模型请求**（模型会照着描述去试）
- 执行面：agent 的工具执行只过 `policy_gate`（模式门控）⇒ **config 规则完全没参与**

⇒ 所以「执行期会被拦、只是模型看得见」这句描述**只对 CLI 成立**，agent 路径是**两头都没接**。

**修法（暴露面与执行面同源判定）**：

1. 规则层加两个谓词（`nt_neocode_permission.rs`）：
   - `rule_denies_call(deny, call)` —— **执行面**，与 `evaluate_slices` 的 deny 分支
     **同一个真身**（`last_hit` ＋ `rule_matches`）⇒ 不会与执行期漂移
   - `rule_denies_tool(deny, tool)` —— **暴露面**，判「该工具是否被**完全**拒绝」
2. core 新增 `nt_io_neocodex/config_loader.rs`：默认路径装载（`~/.config/neotrix/neocode.toml`
   → 旧名 `neocli.toml`，**与二进制同约定**）；规则 crate 明确不做路径解析（其模块头写明
   「调用方算好」）⇒ 装载归调用方。**失败可见**：解析失败 ⇒ `(默认配置, Some(说明))`
   ⇒ 不静默当空表。
3. agent 带 `config_deny_rules` ＋ `with_config_deny_rules`；两道面都接上；
   生产构造点 `NeoCodexUI::new` 装载并挂上（⇒ TUI／桌面路径从此刻起认 config 规则）。

**一处语义坑（我首版写错过，被自己的用例顶回来）**：deny 表里**任何**命中都产出 Deny
⇒ 表内末胜（OC-1）在 deny 表内**不改变结论** ⇒ 「完全拒绝」的正确判据是
**存在一条纯名字规则**（精确名或 `*`），而**不是**「最后一条命中的是纯名字规则」。
⇒ 首版按后者写 ⇒ 用例 `暴露面带spec的deny不隐藏整个工具` 变红 ⇒ 改实现 ＋ 改用例。
⇒ 另一边界：只有 **spec 限定**的规则（`shell(git*)`）⇒ 执行期只拒部分调用 ⇒
工具**仍须暴露**（不把「部分拒绝」放大成「整个工具消失」）。

**判据**：规则层 `cargo test -p nt-neocode-rules --lib` ⇒ **499 passed / 0 failed**
（原 494 ＋ 新增 5 个用例：纯名字 deny / spec 限定 / 通配 / 两面同判 / 与求值核同判）；
`cargo clippy -D warnings --all-targets -p nt-neocode-rules` ⇒ rc=0（CI 口径干净）；
core 侧 4 个暴露面用例（正反两例 ＋ spec 限定 ＋ 既有那条）⇒ 见 §29.6。

**边界（如实记）**：只并 **deny**（ask 规则的语义是「执行时问一次」，与 agent 自己的
`PermissionLevel::Ask` 是两套东西，合并要另开一轮）⇒ 记在 TODO；
二进制侧（`bin/nt_neocode.rs`）**不碰**（他窗在飞）⇒ 二进制与 agent 现在各有一份装载器
（路径约定一致，装载逻辑重复）⇒ 待二进制那窗落地时统一。

### 29.3 隔离验证器（`verify-isolated-clean-tree` 落地）

治的病：**脏树结论不可信** —— 共享工作树里跑门/测试，失败可能来自别人在途的 WIP
⇒ 本仓已有 3 次误判实录（变异探针被脏树的编译错误伪装 / 门的红绿分不清责任 /
手工搭干净树 3 次）。

判据（`plugins/scripts/ops/nt_isolated_verify.py` ＋ 薄壳 `check-isolated-verify.sh`）：
隔离树＝`git archive <commit>`（只读 git，**不建 worktree** ⇒ 不写 `.git/worktrees`）
＋ 只注入「本窗声明的路径」的补丁（工作树 diff 或给定 patch）⇒ 补丁越出声明集 ⇒ rc=2
⇒ 命令在树内执行（`CARGO_TARGET_DIR` 指向临时目录 ⇒ 不污染共享 `target/`）
⇒ 裁决 JSON（命令/退出码/耗时/输出尾部/verdict）。

**可失败性证据（本窗亲自复跑）**：`--selftest` **9 态 rc=0**（活态 3 / 死态 6）；
真仓实跑：声明 7 个路径 ⇒ `applied_files` **恰为 7**（未跟踪的新文件也被拷进树）、
两条命令在树内得到预期结果；**变异证据**：把「补丁路径 ⊆ 声明集」判据改成恒真
⇒ 死态 `s07-patch-outside-declared` 变红、selftest rc=1（变异只在副本上做）。

**手工做隔离树的坑（我自己踩了，工具已覆盖）**：`git diff` **不含未跟踪的新文件** ⇒
手工造的干净树会缺新模块 ⇒ 编译报 `E0583: file not found for module ...` ⇒
而这正是「隔离树结论不可信」的另一种形态（缺件 ⇒ 假红）。⇒ 工具用
`git diff --no-index --binary -- /dev/null <path>` 把未跟踪文件合成**新增补丁**
（未跟踪的二进制走直拷）⇒ 手工复刻时必须补这一步。

**已知边界（工具自陈）**：隔离树**不是 git 仓库** ⇒ 依赖 git 上下文的门在树内会失败；
submodule 只导出 gitlink；rename 呈现为删+增；未跟踪二进制新文件走直拷。

**本轮实战**：用它跑 core 的暴露面用例 ⇒ 第一次跑出 `neotrix-neobot` 缺 `FileChangeView`
⇒ 取证发现是**他窗已修**（`e9cde3c61`）而我的树快照更早 ⇒ **不是**当前损坏 ⇒ 重跑。

### 29.4 「改了门就要重验它自己」**结构上不可能发生**（本轮修掉）

`nt_affected_gates.py` 的 `gatescript` 规则带 `SELF`（改了门就重验它自己），
但实现是 `out.append(path if path.startswith("scripts/") else "")`
⇒ 而规则里的路径都是**仓库根相对**（`plugins/scripts/...`）⇒ **恒返空串**
⇒ 实测：改判据体 `ops/nt_clippy_baseline.py`、改薄壳 `check-clippy-baseline.sh`
⇒ 复验集里**都没有那道门自己**（只有 `check-ci-refs.sh`）⇒ **全部门都中招**
（不只新门）⇒ 门可以悄悄腐化而不被察觉。

修法（`self_gates_for`）：改薄壳 ⇒ 它自己；改判据体 ⇒ 它的薄壳（名字映射**逐个试存在性**，
不猜：`nt_clippy_baseline.py` ⇒ `check-clippy-baseline.sh`；
`nt_test_registration_check.py` ⇒ 去掉尾部 `_check` ⇒ `check-test-registration.sh`）
＋ 它自己（仅当它在某条规则里被**直呼** ⇒ 那才是可跑的复验对象）；
非门文件 ⇒ **不硬塞**（不许拿「什么都复验」当修法）。
自证补 L2 断言（修前**恒不成立**）；变异证据：把 `SELF` 改回恒空 ⇒ 断言变红。
实测 8 条路径全部按预期解析。

### 29.5 执行器登记制门在**已提交状态**上就红（本轮修掉）

干净检出 @HEAD 实测 `check-executor-registry.sh` ⇒ **rc=1**：
三条贸易能力「声称 Executable 但**未在派发表注册**」。根因＝**门的口径过窄**（不是代码错）：
他窗 `ec19be9f0` 把编译期清单对齐成 Executable（对齐本身是对的）⇒ 这三条由各自模块
**自注册**（`dispatch::register_dispatcher(<id>, ...)`），**不在** `tree_dispatch.rs` 的
pairs 里 ⇒ 原口径只看 pairs ⇒ 把真注册的能力判成未注册。

三处修：① 注册抽取扩到「pairs ＋ 全 core 的 `register_dispatcher(<id|CONST>, ...)`」，
常量按**同文件**解析，仍守原纪律（去行注释 ＋ 去 `#[cfg(test)]` 块 ⇒ 不把字符串命中当证据）
② 阻塞表删掉 3 条**已过期**条目（其 `unblocked_when` 写的条件已满足 ⇒ 账本腐烂）
③ **探针的注入形态失效**：旧形态是「把某条 DeclaredOnly 改成 Executable」⇒ 而清单里
现在**没有** DeclaredOnly 条目了（7 条＝6 Executable ＋ 1 Scaffold 且都真注册）
⇒ 谎报已有 id 不再是违规 ⇒ 门不会红 ⇒ 探针会误判「门是空的」⇒ 改成**注入一条没有任何
注册的假 id**。

判据（干净检出 ＋ 补丁）：门 ⇒ rc=0（7 条全部对账一致）；探针 ⇒ PROBE-OK（门变红 exit=1
且**指名**被注入的 id ⇒ 门非空）；探针跑完 manifest 已还原（diff 无差异）。

### 29.6 本轮其余（记账与口径）

- **market 清单漂移**：他窗 `ec19be9f0` 已把编译期清单对齐（JSON 是运行期真源且正确）
  ⇒ 复刻该测试的判定（逐条比对编译期清单 vs JSON：字段漂移**清零**）⇒ 该测试应已转绿
  ⇒ 我的 `capability-tree-market-manifest-drift` 条目已过时 ⇒ 待实跑确认后即可退场。
- **另一处已提交损坏**（`neotrix-types` 的 `Layer` ⇒ `LayerDescriptor` 改名残留）本轮已修
  （§28.2）；本轮又发现**第三处**已提交损坏（neobot 缺 `FileChangeView` 导入）⇒ 他窗已修
  ⇒ **教训同款**：已提交状态的锅，谁先看见谁修，别等作者回头。
- **TODO 记账**（本轮）：退场 `verify-isolated-clean-tree`（工具已建成）与
  `commit-attribution-gate`（§28 已建成）⇒ 新增 `neobot-all-targets-debt`（余 15 条，
  带精确位点）与 `core-all-targets-debt`（**只写「已见 3 条」**，不写总量）⇒
  更新 `ci-clippy-leg-not-gating`（两条腿已从 `--lib` 扩到 `--all-targets`）与
  `capability-tree-market-manifest-drift`（取证结论 ＋ 4 文件原子处方）。
  ⇒ 100 条在账，`nt_molt.py --check` 通过。

### 29.7 第三处**已提交损坏**：core 的**测试目标**在 HEAD 上编不过（`super::` 少一层）

`neotrix-core/src/l1_action/nt_act/nt_act_trade/tree_dispatch.rs` 的测试模块里：

```rust
fn 本层自注册的能力登记后可派发() {
    super::production_logistics::ensure_production_logistics_dispatcher();   // ← 少一层
    super::finance_compliance::ensure_finance_compliance_dispatcher();
```

本函数在 `mod tests`（:376 起）里 ⇒ `super` ＝ **tree_dispatch**（不是 `nt_act_trade`）
⇒ 而 `production_logistics` 在 `nt_act_trade` 下（`mod.rs:48`）⇒ ⇒
`E0433: could not find 'production_logistics' in 'super'` ⇒ ⇒ **core 的测试目标编不过**。

**为什么 CI 之前没红**：`cargo clippy --no-deps -p neotrix --lib` 绿（**lib 目标**不编测试）
⇒ 只有跑测试才炸 ⇒ ⇒ 属「clippy 腿看不见的损坏」这一类。

⇒ 该文件本窗开工时**干净** ⇒ 本窗直接修（`super::super::`，与同目录 `nt_trade_store.rs`
测试模块里的既有用法一致）⇒ 这是今天第三处「已提交状态的锅」：
`neotrix-types` 的 `Layer` 改名残留（§28.2，已修）· `neotrix-neobot` 缺 `FileChangeView`
导入（他窗 `e9cde3c61` 已修）· 本处（core 测试目标）。

⇒ **一条可推广的判据**：凡「lib 绿、测试炸」的损坏，clippy 腿（`--lib`）**结构上看不见**
⇒ 门要盖住这一类，得让至少一条腿编测试目标（`--all-targets`）—— 这正是本轮把
13 个 crate 的腿扩到 `--all-targets` 的另一层理由（§28.3）。

### 29.8 一条**陈旧**的 TODO：`neocode-tool-list-single-source`（前提已不成立）

原条目说「ACP 的 tools/list 返回静态 6 项，生产 `execute_tool` 是 7 臂 ⇒ plan 可列出
不可执行」⇒ **实测该前提已不成立**（2026-10-21 晚复核）：

- 生产 `execute_tool` 实为 **8 臂**：read / search / code_context / write / edit / shell /
  mcp_call / mcp_list（`nt_agent_exec.rs:1419` 起）
- **暴露面** `builtin_tool_table` 是**同样 8 个**（同一文件）⇒ ⇒ 两面天然一致
- 那张「6 项」表在**测试模块**里（`nt_agent_exec.rs:1967` / `:2065`）⇒ 不是生产静态表
- ACP（已收敛到 neobot，见 `385ba4605`）**没有** tools/list ⇒ 无从对照

⇒ ⇒ 该条按「前提不成立」退场（证据在提交与本节）；真要管「工具清单单一真源」，
应盯的是**暴露面 8 与执行面 8 是否仍逐项一致**（现在一致，但**无门钉住**）——
⇒ 这条另记为「缺一道一致性门」⇒ 门应比「清单项数相等」，比「逐项名字相等」。

### 29.9 收工自查

- 本轮 5 笔提交（`8189fba8d` / `9754118a5` / `9b6cc56c7` / `74a22ac85` / `37c0192fb`）
  ＋ 登记表 note 补记（`61db24e4c`）逐笔用 `git show --stat` 核对文件清单 ⇒ 全部等于声明集
- 提交方式换了：本轮起走他窗新立的 `nt_commit_safe.sh`（**临时索引**）⇒ 实测
  ① 共享 index 里他窗的 24 个暂存条目全程原样 ② 并发移动 HEAD 时它**安全中止**
  （报 `cannot lock ref 'HEAD'` 且不留半提交）⇒ 重跑即成功
- 台账生存检查（AGENTS 新规 ③）：每笔动 `TODO.yml` / `gate-registry.tsv` 的提交后，
  逐条 `git show HEAD:<file> | rg -c '<条目 id>'` 验「我新增的条目仍在 HEAD」⇒
  实测 `neobot-all-targets-debt` / `core-all-targets-debt` / 隔离验证器登记行 /
  我补的 note 全部在 HEAD（各 1–3 次命中，且**活条目行数**为 0 ⇒ 只是文本引用）
- 门自证态数（本窗亲自复跑）：隔离验证器 **9**（活 3 / 死 6）· 受影响门 SELF **4** 条 L2
  断言 · 规则层新增用例 **5** ⇒ 全 rc=0；两处**变异证据**（隔离验证器的 ⊆ 判据、
  SELF 解析）都在**副本**上做 ⇒ 共享树文件零改动
- 否定断言无截断：neobot 余 14 条逐条归到 2 个文件；core 存量只写「**已见 3 条**」
  ⇒ 不把「测到 3 条」说成「共 3 条」；市场清单漂移的复刻判定给的是**字段漂移清零**
  ＋ JSON 多出 2 条（超集方向允许）⇒ 不含糊
- **工作树**：本轮在共享树里只碰 7 个声明文件（deny 合并）＋ 5 个门/台账文件；
  另 3 棵临时验证树（`nt_exp_verify` / `nt_game_clean` / `nt_v3_verify`）含**他窗在途内容**
  （与 HEAD 差 6–1599 行，含未跟踪新模块）⇒ **一律不收**（门的拒判是对的）；
  第 4 棵 `nt_lead_verify` 收前复核发现**有 11 行差异**（他窗的 `nt_tool_exec.rs`）
  ⇒ 复核拦住了「零丢失」的误判 ⇒ **也不收** ⇒ 4 棵全部留给他窗
- `nt_lock_audit.py` rc=0（改过 `.rs` ⇒ 已重跑，不是沿用旧值）
- 装饰符号门：本窗新写的注释/文档未引入装饰符号（`AGENTS.md` 那一处初稿写了 `⚠️`，
  已被本窗自己改掉 ⇒ 说明门在跑、纪律在生效）
- 重章：本节写完即 `nt_handoff_attest.py stamp` ⇒ `verify` 得 rc=0

## §30 「按推荐执行」第八轮（收尾轮）：deny 合并落地 ＋ HEAD 编译红的三处修复 ＋ 台账收束（2026-10-21 晚）

### 30.1 本轮提交

- 提交 1（代码 ＋ 台账）`18fe561bb`：**14 个文件**（＝声明清单，归属门 rc=0）
  —— neocode deny 合并（规则层 2 ＋ core 侧 6）＋ `tree_dispatch` 的 `super::super::` 修复
  ＋ nt_shield 三处悬空 doc 块（纯删 18 行）＋ entry 两处路径/类型修复（1 行各）
  ＋ `TODO.yml` 记账（新增 2 条、更新 4 条、头数字 126 → 128）
- 提交 2（本节 ＋ 交接模板 ＋ 台账补记）

**一个被 pre-commit 命名门拦下的细节**：新文件原名 `config_loader.rs` ⇒ 命名门判
「新增文件必须 `nt_` 前缀」⇒ 改名 `nt_config_loader.rs` ＋ 同步 3 处引用
（`mod.rs` 的 `pub mod` ＋ `tui.rs` 的调用路径 ＋ 一处文档提及）⇒
全仓旧名残留 0 处（grep 实测）。⇒ **门有效**：它挡住了一个会在 review 时被要求返工的命名。

### 30.2 neocode 两套 deny 源合并落地（§29.2 的实现，本轮入库）

**规则层**（`crates/nt-neocode-rules/src/nt_neocode_permission.rs`）新增两个**同源谓词**：

- `rule_denies_call(deny, call)` —— 执行面：这条调用是否被 deny 表拒绝
- `rule_denies_tool(deny, tool)` —— 暴露面：这个工具名是否被 deny 表**完全**拒绝

两者与 `evaluate_slices` 的 deny 分支**共用同一个真身**（`last_hit` ＋ `rule_matches`）
⇒ 暴露面与执行面**不会漂移**（这是本项的核心诉求：模型看得见、点得着，却在执行期被拦）。

**一条被自己的用例顶回来的裁决**：暴露面「完全拒绝」的判据，我首版写成
「**最后一条**命中是纯名字规则」⇒ 被新用例顶回（deny 表内**表内末胜**不改变结论：
表里**任何**命中都产出 Deny）⇒ 改成「**存在**一条纯名字规则（精确名或 `*`）」。
spec 限定的规则（如 `shell(git*)`）只拒**部分**调用 ⇒ 工具**仍须暴露**
（否则把「部分拒绝」放大成「整个工具消失」）。规则层 **499 passed / 0 failed**
（原 494 ＋ 新增 5 例）＋ `cargo clippy -D warnings --all-targets -p nt-neocode-rules` rc=0。

**core 侧**（6 个文件）：新增 `nt_io_neocodex/config_loader.rs`（装载器：路径约定与 CLI 一致，
`~/.config/neotrix/neocode.toml` → 旧名 `neocli.toml`；解析失败**不静默当空表**）＋
agent 两道面接上（`denied_tool_names` ＋ `policy_gate`）＋ `NeoCodexUI::new` 装载 ＋
`mod.rs` 导出 ＋ 新增 **3 个 core 侧用例**（config 规则 deny 的工具不进可见工具表 /
未提及的仍在 / spec 限定时仍暴露）。

**验证边界（诚实记账）**：
- core 侧 3 个用例**还没跑过**（core 的 lib 测试二进制**链接期**是本机已知瓶颈 ⇒ 峰值易被 SIGKILL）
  ⇒ TODO `neocode-deny-source-merge` **保留 pending**，退场条件写进条目：
  ① 3 个用例在干净检出上绿 ② 干净检出 `cargo check -p neotrix --tests` rc=0。
- 编译级判定**已拿到**（干净树 ＝ `git archive HEAD` ＋ 只拷入声明路径的文件）：
  `neotrix` **lib test 目标 0 error**（14 warning）⇒ 6 个 core 文件 ＋ `tree_dispatch` 修复
  ＋ nt_shield 三处修复**编译通过**；我的文件在整份日志里**零诊断**
  （`nt_io_neocodex` / `tree_dispatch` / `nt_neocode_permission` / `nt_shield_approval` /
  `http_intercept` / `http_client` 各 0 次命中）。

### 30.3 第四、五、六处**已提交损坏**（本轮修掉）：HEAD 的 core 编译是红的

这三处都是**干净检出 @HEAD 上就红**的 ⇒ CI 在 HEAD 就是红的 ⇒ 本窗前几次
「core 编译验证跑不完」其实是被它们挡住的（不是环境问题）。

**(a) nt_shield 三处悬空 doc 注释 ⇒ rustc `expected item after doc comment` ×3**
（`nt_shield_approval/confirmation_gate/mod.rs` / `http_intercept/mod.rs` /
`nt_shield_stealth_net/http_client/mod.rs`）

根因：提交 `546f7dcdf`（订正「下划线 = 私有」误判）把
「未接线规格（2026-10-21 处置）：全仓零消费者 ⇒ 保留并登记，不删」这行批注
**插进 impl 块尾部** ⇒ doc 行后面没有 item、紧跟一个孤立的 `}` ⇒ 语法错。
**方法体本来就在原位**（`set_approval_callback` 在 confirmation_gate/mod.rs:140 ·
`request_confirmation` 在 :148 · `respond_confirmation` 在 :193 ·
`clear_sessions` 在 http_intercept/mod.rs:419）⇒ ⇒ **没有任何生产代码丢失**
⇒ 本窗只删了 18 行悬空块（纯删除）⇒ 全仓复查：**悬空 doc 块 0 处**
（python 扫全仓 .rs，判据＝连续 doc 行后紧跟孤立 `}`；另 2 处命中是字符串里的 `file:///`
误报 ⇒ 判据要排除字符串内含 `///` 的行）。

**(b) `entry/wiki.rs:349` 的 `crate::l0_substrate::...` ⇒ E0433**

`neotrix-core/src/main.rs:8` 是 `mod entry;` ⇒ `entry/` 整个目录属于**二进制 crate**
（bin `neotrix`）⇒ 同一份源码里 `crate::` 指向 bin，而 lib 层模块要用 `neotrix::`。
**仓库里已有明文规则**：`entry/social.rs:16-17`「路径前缀是 `neotrix::` 而非 `crate::`：
本文件位于**二进制 crate 根**下（`src/main.rs` 与 `src/lib.rs` 是两个 crate）」。
⇒ 本窗改一行（`crate::` → `neotrix::`），路径可达性已核
（lib.rs:70 · l0_substrate/mod.rs:5 · nt_core_layer.rs:18）。

**(c) `entry/nt_mcp_server.rs:258` 的 `registry.execute(name, args)` ⇒ E0308**

签名要 `Value`（`nt_game/mcp.rs:600`），给的是 `&Value` ⇒ 加 `.clone()`（一行）。

### 30.4 为什么门没拦住（可复用的教训，本轮最值钱的产出）

那 18 行批注**不带机器标记** `nt-unwired-spec`（实测：那 18 行里 0 个标记）
⇒ 棘轮 `plugins/scripts/ops/check_unwired_spec_ratchet.py` 只数带标记的行
⇒ **195 == 195（rc=0）** ⇒ **「门全绿 ＋ HEAD 编译红」同时成立**。

⇒ **核心建议（交给下一窗，也是本轮最该被记住的一条）**：
**人工可读的批注不算账**。要算账就两样齐全：
① **机器可数**（带 `nt-unwired-spec` 之类标记，否则棘轮数不到）② **机器可验**（挂在真实 item 上，
不能落在 impl 块尾部）。只满足「人看得懂」⇒ 门是绿的，事实是坏的。

⇒ 已登记新条目 `unwired-spec-annotation-must-attach-to-item`（待做：批注挂载判据 ＋ 机器标记
＋ 一道**悬空 doc 注释扫描门**，rc=1 命中 / rc=0 无命中 / rc=2 判据不可判定）。

### 30.5 clippy 存量复测（干净检出 @HEAD，工具链 1.95.0）

- `neotrix-neobot --all-targets`：**15 条**（nt_agent.rs 11 · nt_web.rs 3 · nt_http_engine.rs 1）
  ⇒ 条目 `neobot-all-targets-debt` 的证据**仍有效**（未过期）。
- `nt-core-capability-tree --all-targets`：**35 条**（dispatch.rs 11 · market.rs 7 ·
  nt_term.rs 7 · nt_rollback.rs 3 · nt_hub.rs 3 · fusion.rs 2 · cli.rs 2）
  ⇒ **18 条在他窗在途文件**（dispatch 11 ＋ market 7）⇒ 按归属纪律不碰；
  ⇒ **17 条在干净文件**（nt_term 7 · nt_rollback 3 · nt_hub 3 · fusion 2 · cli 2）⇒ **可清**
  ⇒ 条目 `capability-tree-clippy-debt` 的标题与证据已改写（原写「余 8 条」是 **--lib** 口径的旧数，
  已被 --all-targets 复测取代；头部数字不许撒谎）。

### 30.6 本机环境与验证姿势（诚实记账 ＋ 我自己的教训）

- 本机同机并发 cargo **6 个**（ps 实测：`cargo test --lib approval_barrier` ·
  `--lib nt_crystal_core` · `--lib nt_act_cleanup` · `--lib agentloop_approval_fingerprint` ·
  `cargo build --bin nt-crystal-serve` ＋ 另一窗的 `cargo check --lib --tests`）
  ⇒ load 3.5–8 ⇒ 本窗那轮 `cargo check -p neotrix --tests` 跑了 **55 分钟**
  （单条 rustc 53 分钟）⇒ **「跑不动」多数时候不是代码问题，是机器被占满**。
  ⇒ **核心建议**：判「我的改动编不过」之前，先 `ps` 数一遍并发 cargo ＋ 看目标目录写入是否在动
  （我曾把「0% CPU ＋ 目标目录 2 分钟无写入」误读成「编译慢」⇒ 实际是**等文件锁**）。
- 隔离验证姿势（不污染 worktree 门）：`git archive HEAD`（**不**建 worktree）→ 只拷入**声明路径**的
  文件 → `CARGO_TARGET_DIR=<热缓存目录>`（本轮 2.1G 复用）⇒ 编译级判定落在「HEAD ＋ 我的补丁」上。
- **我自己的教训（两条）**：
  ① 第一版隔离树用 `git diff` 生成补丁 ⇒ **未跟踪的新文件不在 diff 里** ⇒ `config_loader.rs` 丢失
  ⇒ E0583 ⇒ 隔离树要**拷文件**，不能只打补丁（或补 `git diff --no-index --binary -- /dev/null <path>`）。
  ② 改写脚本里**写死锚点文本** ⇒ 文件被别人改过就错位 ⇒ 我那版 lint 改写脚本断言失败、
  **未落盘**（无半成品）⇒ 教训：**改文件前先复核归属与真实文本**，别拿上一轮的锚点去改这一轮的文件。
- zsh 不做变量分词 ⇒ `git diff -- $FILES` 会当**单个** pathspec ⇒ 须显式列路径。

### 30.7 后续任务（交接给下一窗，按优先级）

1. `neocode-deny-source-merge` ⇒ core 侧 3 个用例要跑绿 ＋ 干净检出 `cargo check -p neotrix --tests`
   rc=0 ⇒ 才能退场（现在只是**结构上**同源，不是**证明上**同源）。
2. `head-compile-broken-tree-dispatch` ⇒ 本窗把 `super::super::` 修复入库了
   ⇒ 退场条件＝干净检出 rc=0（lib test 目标已 0 error ⇒ 只差 bin 目标复核）。
3. `unwired-spec-annotation-must-attach-to-item`（新）⇒ 批注挂载判据 ＋ 机器标记 ＋ 悬空 doc 扫描门。
4. `entry-crate-path-prefix-confusion`（新）⇒ `entry/` 下不得出现 `crate::l[0-9]_*` / `crate::nt_*`
   （注释里的禁令文本要排除，否则 `brain.rs:190` 这类说明会误报）。
5. `neocode-config-loader-unify` ⇒ **ACP 路径仍未接**：ACP 构造 agent 但 core 已依赖 neobot
   ⇒ 方向反了 ⇒ 真解二选一（装载器下沉独立 crate ／ neobot 另写一份 ＋ 一致性门）
   ⇒ **属依赖方向裁决**，留给裁决窗；本窗只提供实测事实与两个选项。
6. `neocode-tool-arms-consistency-gate` ⇒ 暴露面 8 与执行面 8 现在**逐项**一致，但**无门钉住**
   ⇒ core 内一个单测即可（两面同文件 ⇒ 可直接比对名字集合）。
7. `capability-tree-clippy-debt` ⇒ 17 条在干净文件（nt_term 7 · nt_rollback 3 · nt_hub 3 ·
   fusion 2 · cli 2）⇒ 清完才能进 `--all-targets` 硬腿。
8. `neobot-all-targets-debt` ⇒ 11 条在干净文件 `nt_agent.rs`，改法已想清
   （manual_flatten→迭代器 flatten · byte_char_slices→`b"IHDR"` ·
   needless_borrows_for_generic_args→去 `&` · manual_range_contains→`(1..=7200).contains(&raw)` ·
   unnecessary_cast→去 `as i64` · cloned_ref_to_slice_refs→`std::slice::from_ref(&p)` ·
   bool_assert_comparison→`assert!` · manual_repeat_n→`std::iter::repeat_n` ·
   unnecessary_sort_by→`sort_by_key(|x| Reverse(x.1))` ·
   non_snake_case→`#[allow(non_snake_case)] // 中文测试名（拉丁大写词触发 lint；可读性优先）` ·
   doc 列表续行按仓内惯例 `/// - ` ＋ `///   `）
   ⇒ **但我那版脚本断言失败未落盘** ⇒ 下一窗按**文件当前真实文本**重取锚点再跑。

### 30.8 本轮共享工作树里的归属纪律（实测）

- 共享树脏文件 **302 个**（他窗在途）⇒ 本窗只碰**声明清单**里的文件。
- 特别记一笔：`nt_io_neocodex/agent/mod.rs`（模块声明**字母序重排** 6 行）与
  `agent/nt_agent_tests.rs`（**去缩进** 484/436）**不是本窗的** ⇒ 本窗提交**不含**这两文件
  （用 `nt_commit_safe.sh --declared` 显式列路径 ＋ 提交后跑归属门自查）。
- 本窗主动**收回**一处无关改动：`nt_io_neocodex/mod.rs` 里 `pub use session_store::*;` 的重排
  ⇒ 改回原位 ⇒ 该文件 diff 只剩 1 行新增（`pub mod config_loader;`）。

### 30.9 收工自查

**8.1 worktree 去向**
- `bash plugins/scripts/ops/nt_worktree_gate.sh check` ⇒ **rc=0**；门列出 4 棵带未提交改动的树
  （`nt_cache_verify` · `nt_r3_verify2` · `nt_barrier_wt` · `nt_r3_fp`）⇒ **全是���窗的**
  ⇒ **一律不 prune**（门也提示「近 3h 有改动 ⇒ 勿删」）。
- 本窗**没有**新建 git worktree ⇒ 用 `git archive HEAD` 起的隔离树 `$T/clean_deny` 只是**目录副本**
  （不是 worktree ⇒ 不进门的账）⇒ 收工时删掉即可（里面只有 HEAD ＋ 本窗补丁，补丁已入库）。

**8.2 未提交改动的去向**
| 文件 | 改动内容 | 去向 |
|---|---|---|
| `docs/sessions/2026-10/handoff-2026-10-19-benchfix-absorbcleanup.md` | §29 ＋ §30（含 §30.10 最终验证） | 提交 2 ＋ 提交 3（补记）＋ `.attest` 章 |
| `docs/sessions/HANDOFF-TEMPLATE.md` | §8.6「破损归属」判据 | 提交 2 |
| `TODO.yml` | 新增 2 条 · 更新 5 条 · 退场 1 条 · 头数字 126 → 128 → 127 | 提交 1 ＋ 提交 2 ＋ 提交 3（退场） |
| `nt_io_neocodex/agent/mod.rs`（模块序重排 6 行） | **不是本窗的** | 留在他窗工作树，未进本窗任何提交 |
| `nt_io_neocodex/agent/nt_agent_tests.rs`（去缩进 484/436） | **不是本窗的** | 同上 |

**8.3 门状态（全部本窗亲自复跑，不是沿用旧值）**
- `nt_lock_audit.py` ⇒ 「可疑 0 处」（改过 `.rs` ⇒ 已重跑）
- `nt-no-star-noise.sh` ⇒ **rc=1**（**更正**：本窗初稿写「rc=0」是**管道假绿** ——
  我用 `门 | tail` 后读 `$?` ⇒ 拿到的是 `tail` 的 0；单独跑则是 rc=1）
  ⇒ 实情：全仓 **34 个文件**带装饰符号（⚠ ⛔ ✅ ★ 等），**全是既有债**
  （他窗的 nt_neobot / capability-tree / ci.yml 等）⇒ **本窗自己的 4 个文件
  （TODO.yml / 本交接件 / RUST-STANDARDS.md / HANDOFF-TEMPLATE.md）新增行命中 0 处**
  ⇒ 既有债已登记为 `decor-noise-r6-stock-debt`（该条按**干净检出**口径记 116 个文件）
  ⇒ 本窗**不代改**（他窗在途文件，批量清会把他们的在途编辑卷进来）
- `nt_molt.py --check` ⇒ OK，**128 条在账，无违规**（头数字＝实数）
- `check-commit-attribution.sh --commit 18fe561bb --declared <14 条>` ⇒ **rc=0**
  （`declared=14 commit_files=14 undeclared=0 missing_lines=0 extra_lines=0`）
- `nt_worktree_gate.sh check` ⇒ **rc=4**（**更正**：本窗初稿写「rc=0」同样是**管道假绿**；
  单独跑的 rc=4）。该门退出码定义（`nt_worktree_gate.sh:12`）＝
  **0 无可回收 / 3 有可回收 target / 4 有脏 worktree** ⇒ rc=4 是**如实反映共享树现状**：
  4 棵带未提交改动的 worktree（`nt_cache_verify` · `nt_r3_verify2` · `nt_barrier_wt` ·
  `nt_r3_fp`）**全是���窗的** ⇒ 按纪律**不 prune** ⇒ **rc=4 属预期值**，不是本窗引入。
  本窗**没有**新建 git worktree（隔离树用 `git archive` ⇒ 只是目录副本 ⇒ 不进门的账，已删）
- 提交方式：`nt_commit_safe.sh --declared`（临时索引 ⇒ 共享 index 不被扰动；提交后脚本把**我声明的**
  文件在共享 index 里的条目复位到 HEAD ⇒ 别窗扫进来的「我的旧副本」被踢出，别窗条目不动）

**8.4 记录硬核验（逐条给命令与计数，否证式那条也给 0 证据）**
| 断言 | 证据 | 判定 |
|---|---|---|
| HEAD 的 core 编不过（3 处语法错） | 隔离树 `git archive HEAD` ＋ `cargo check -p neotrix --tests` ⇒ `error: expected item after doc comment` ×3（`nt_shield_approval/confirmation_gate/mod.rs:81` · `http_intercept/mod.rs:59` · `nt_shield_stealth_net/http_client/mod.rs:74`） | PASS（是「HEAD 既有」而非本窗引入） |
| 本窗 lib 侧编译通过 | 同一轮：**lib test 目标 0 error**（`warning: neotrix (lib test) generated 14 warnings`），无 `could not compile neotrix (lib)` 行 | PASS |
| 我的文件零诊断 | 整份日志里 `nt_io_neocodex` / `tree_dispatch` / `nt_neocode_permission` / `nt_shield_approval` / `http_intercept` / `http_client` 各 **0 次**命中 | PASS（否证式：0 命中） |
| 全仓无悬空 doc 块 | python 扫全仓 `.rs`（判据：连续 doc 行后紧跟孤立 `}`）⇒ 命中 **0**（另 2 处是字符串 `file:///` 误报） | PASS |
| 批注无机器标记 ⇒ 棘轮看不见 | 删掉的 18 行里 `nt-unwired-spec` 命中 **0**；`check_unwired_spec_ratchet.py` ⇒ 「标记总数 195（基线 195）｜真实欠债 175」rc=0 | PASS（「门绿 ＋ HEAD 编译红」同时成立） |
| 改名后无旧名残留 | 全仓 `--include="*.rs"` 搜 `config_loader`（排除 `nt_config_loader`）⇒ **0** | PASS（否证式：0 命中） |
| 提交只含声明路径 | 归属门 rc=0（14/14，`undeclared=0`） | PASS |
| 台账条目在 HEAD | `git show HEAD:TODO.yml` ⇒ `unwired-spec-annotation-must-attach-to-item` 1 次 · `entry-crate-path-prefix-confusion` 1 次 · `total_items: 128` | PASS |

**8.5 非作者读**：留空（下一窗开工前填）。

**8.6 验证边界（不夸大）**
- **core 侧 3 个新用例还没跑过**（core 的 lib 测试二进制**链接期**是本机已知瓶颈 ⇒ 峰值易被 SIGKILL）
  ⇒ TODO `neocode-deny-source-merge` **保留 pending** ⇒ 现在只是**结构上**同源，不是**证明上**同源。
- bin 测试目标的复核（`entry` 两处 1 行修复 ＋ 文件改名）**已出终态** ⇒ 三轮覆盖关系见 **§30.10**
  ⇒ 合计：`--tests` 全部目标零错误 ⇒ `head-compile-broken-tree-dispatch` 已退场（§30.11）。
- 仍**未跑**的只有：core 侧 3 个新用例（链接期瓶颈）⇒ `neocode-deny-source-merge` 保留 pending。
- 本机同机并发 cargo **6 个**（ps 实测）⇒ 任何「跑不动」先分清是**机器被占满**还是**代码有问题**。

### 30.10 最终验证（干净检出 ＋ 本窗补丁）—— 三轮复核的覆盖关系

隔离树 ＝ `git archive HEAD`（不含任何他窗在途内容）＋ **只拷入本窗声明路径的文件**；
热缓存 `CARGO_TARGET_DIR=$T/nt_core_target`。三轮命令与结果：

| 轮次 | 命令 | 文件集 | 结果 | 覆盖目标 |
|---|---|---|---|---|
| deny2 | `cargo check -p neotrix --tests -j 3` | HEAD ＋ 8 文件（deny 合并 ＋ tree_dispatch）＋ nt_shield 3 处修复 | **3 error**：`E0433 l0_substrate`（entry/wiki.rs）＋ `E0308`（entry/nt_mcp_server.rs）＋ 1 行 `could not compile` | lib test 目标 **0 error**（14 warning）⇒ 覆盖 deny 合并 ＋ tree_dispatch 修复；bin test 目标红（HEAD 既有，两处） |
| deny4 | `cargo check -p neotrix --tests -j 2` | ＋ entry 两处修复 ＋ 文件改名 | **0 error**，`Finished dev profile in 49m39s` | bin test 目标（改名后的文件集）**0 error**（2 warning） |
| deny5 | `cargo check -p neotrix --lib -j 2` | 同上 | **0 error**，`Finished dev profile in 18m23s` | lib 目标（改名后的文件集）**0 error** ⇒ **改名被编译验证** |

⇒ **合计**：`--tests` 的全部目标（lib · lib test · bin · bin test）在「干净检出 ＋ 本窗补丁」上
**零错误** ⇒ HEAD 原本红的三处（nt_shield 悬空 doc ×3 · entry/wiki.rs · entry/nt_mcp_server.rs）
与 tree_dispatch 的 E0433 **全部关闭** ⇒ TODO `head-compile-broken-tree-dispatch` **本轮退场**
（证据在本节 ＋ 交接模板 §8.6 的判据 ＋ 提交 `18fe561bb`）。

**过程中踩到的一个取证漏洞（值得留给下一窗）**：
deny4 那一轮，我**在它运行途中**把改名后的文件同步进了隔离树 ⇒
**cargo 的指纹是在启动时算的** ⇒ 中途改文件不会让已算好的指纹失效 ⇒
**lib test 目标被当作「与 deny2 相同 ⇒ 新鲜 ⇒ 跳过」** ⇒
**改名从未被编译**（deny4 显示 0 error，但它根本没编 lib test 目标）⇒
⇒ 结论：① 隔离树在**运行期间不得改动**（要么停掉再改，要么改完重新起一轮）；
② 否定断言（「我的代码没报错」）要确认**该目标真的被编了**（看有没有该目标的
`generated N warnings` / `Checking` 行），不能只看「没有 error」；
③ deny5 是为补这一格专门起的一轮（`--lib` ＋ 与工作树逐文件 sha256 一致后才起）。

⇒ **核心建议（补进本轮的清单）**：**「没报错」与「被检查过」是两件事**。
取证时要说清「哪个目标、哪一轮、被编了没有」。

### 30.11 本轮退场与新增（台账对账）

- **退场 1 条**：`head-compile-broken-tree-dispatch`（HEAD 自身编译红 ⇒ 本窗修完并验证 ⇒ 退场）
- **新增 2 条**：`unwired-spec-annotation-must-attach-to-item`（批注挂载 ＋ 机器标记 ＋ 悬空 doc 扫描门）
  · `entry-crate-path-prefix-confusion`（entry/ 下的 lib 层路径前缀门）
- **更新 5 条**：`neocode-deny-source-merge`（实现完成、core 侧用例未跑 ⇒ 退场条件写明）·
  `capability-tree-clippy-debt`（改 `--all-targets` 口径 35 条）· `neocode-config-loader-unify`（补 ACP 路径）
  · `neobot-all-targets-debt`（复测确认 15 条未过期）· `head-compile-broken-tree-dispatch`（已退场）
- 头数字：**126 → 128 → 127**（新增 2 ＋ 退场 1 ⇒ 净 +1；每步都用 `nt_molt.py --check` 核过）

### 30.12 经验吸收：三条教训沉到「必翻的那一份」（`RUST-STANDARDS.md §17.11`）

本轮踩到的三条，按 AGENTS「纪律散在 12 档 LESSONS 里拦不住人 ⇒ 收工时会翻的规则放在 §17.11」
⇒ 全部写进 `RUST-STANDARDS.md §17.11`，并各自配了自查清单条目：

| 教训 | 落点 | 本轮实证（一句话） |
|---|---|---|
| **R-GRAN-10**「**没报错** ≠ **被检查过**」 | §17.11 新规则 ＋ 自查清单 2 条 | 隔离树在 `cargo check` 运行途中被改 ⇒ cargo 指纹在启动时算 ⇒ 某目标被当作「新鲜」**跳过** ⇒ 该目标从未被编译 ⇒ 日志 0 error 而「改名」根本没进过编译器 |
| **R-GRAN-11**「**人工可读的批注不算账**」 | §17.11 新规则 ＋ 自查清单 1 条 | 「未接线规格…」人读批注插在 impl 块尾部 ⇒ 悬空 doc ⇒ rustc ×3 ⇒ HEAD 编译红；而它**不带机器标记** ⇒ 棘轮 195==195（rc=0）⇒ **门全绿 ＋ HEAD 编译红同时成立** |
| **门退出码不得从管道取** | §17.11 自查清单 1 条 | 本窗把装饰门（真 rc=1）与 worktree 门（真 rc=4）用管道读成了「rc=0」⇒ **假绿** ⇒ 已在 §30.9 **原处书面更正**（不删原判）⇒ 对应 `LESSONS-2026-10-08-cli-plugin-and-shared-index.md` **L11**（我复踩了它） |

**门状态的真值（单独跑取 rc，不经管道）**：
`lock-audit` rc=0（可疑 0 处）· `molt --check` rc=0（132 条在账，无违规）·
`check-commit-attribution` rc=0（三笔提交分别 14/14 · 3/3 · 3/3，undeclared=0）·
`handoff-attest verify` rc=0（OK）· `nt-no-star-noise.sh` **rc=1**（既有债 34 文件，我方 0）·
`nt_worktree_gate.sh check` **rc=4**（他窗的 4 棵脏 worktree ⇒ 预期）。

### 30.13 核心建议 → 落点表（下一窗从哪儿接）

| 建议 | 落点（可直接点开） |
|---|---|
| 人工可读的批注不算账（要机器可数 ＋ 机器可验） | TODO `unwired-spec-annotation-must-attach-to-item`（含「悬空 doc 扫描门」的判据与 rc 约定） |
| `entry/` 下的 lib 层路径必须写 `neotrix::` | TODO `entry-crate-path-prefix-confusion`（含合法用法 `crate::entry::…` 的排除项） |
| 「没报错」≠「被检查过」⇒ 验证要写明目标/轮次/被编没有 | `RUST-STANDARDS.md §17.11` **R-GRAN-10** ＋ TODO `isolated-verify-postrun-guard`（把「跑完不核对树」「不记录被编目标」两条补进隔离验证器） |
| 门退出码不得从管道取 | `RUST-STANDARDS.md §17.11` 自查清单 ＋ 本节 §30.12 |
| 共享工作树里「我的改动编不过」有相当比例不是我的 | `docs/sessions/HANDOFF-TEMPLATE.md` **§8.6「破损归属」** ＋ TODO `entry-crate-path-prefix-confusion`（该条是本轮三处 HEAD 既有损坏的同源类） |
| 裁决类问题留给裁决窗（本窗只给实测事实 ＋ 两个选项 ＋ 成本/后果） | TODO `neocode-config-loader-unify`（ACP 路径：装载器下沉独立 crate ／ neobot 另写一份 ＋ 一致性门 ⇒ 依赖方向属裁决题） |
| 「跑不动」先分清是机器被占满还是代码有问题 | §30.6（并发 cargo 数 ＋ 「0% CPU ＋ 目标目录无写入 ＝ 等文件锁」的判别） |

### 30.14 后续任务总入口（全部在 `TODO.yml`，132 条在账）

**本窗新增 3 条**：`unwired-spec-annotation-must-attach-to-item`（批注挂载 ＋ 机器标记 ＋ 悬空 doc 门）·
`entry-crate-path-prefix-confusion`（entry 路径前缀门）· `isolated-verify-postrun-guard`
（隔离验证器两道闸）**本窗退场 1 条**：`head-compile-broken-tree-dispatch`（HEAD 编译红已修并验证）。

**其余后续（原样在账，未动）**：
① `neocode-deny-source-merge` —— core 侧 3 个用例**还没跑**（链接期瓶颈）⇒ 退场条件在条目里
② `capability-tree-clippy-debt` —— 17 条在干净文件可清（清完才进 `--all-targets` 硬腿）
③ `neobot-all-targets-debt` —— 11 条在干净文件 `nt_agent.rs`，改法清单在交接件 §30.7 第 8 条
④ `neocode-tool-arms-consistency-gate` —— 暴露面 8 与执行面 8 逐项一致但**无门钉住** ⇒ core 内一个单测即可
⑤ `neocode-config-loader-unify` —— ACP 路径的装载器归属（**依赖方向裁决题**）
⑥ `core-all-targets-debt` —— core 的 `--all-targets` 存量
⑦ `decor-noise-r6-stock-debt` —— 装饰符号存量（116 文件，干净检出口径）⇒ **不能批量清**（他窗在途）

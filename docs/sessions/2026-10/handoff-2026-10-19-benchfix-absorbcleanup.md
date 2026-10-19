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

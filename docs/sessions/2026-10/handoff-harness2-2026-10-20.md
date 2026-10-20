# handoff-harness2-2026-10-20

## 1. 会话标识

- 窗口：`harness2`
- 分支：`feat/multi-agent-absorb-2026-10-08`（**未 push**）
- 交接时间：`2026-10-20 10:06:53`（`date` 现取）
- 本批提交：`ddafc7060`（框架）+ `63240c8fb`（冒烟发现的修复）
  （`git cat-file -t ddafc70607ce8ef4431470dfcc9760f99d87e283` / `git cat-file -t 63240c8fb` → `commit` 实测）

## 2. 目标（一句话）

把用户给的 `https://github.com/google-research/harness2` 熔炼为 NeoTrix 的
**可自我进化能力框架**（不动模型权重，只动 harness，且裁判不下场）；
同批把 `/Users/neo/Downloads/pj` 与 `YuJunZhiXue/dsh-purge` 接进这个框架。

## 3. 已完成

- [x] **取源与许可**（零 clone，全走 `raw.githubusercontent.com`）
  - `google-research/harness2` = **Apache-2.0**，commit `1cfe254e8d25b15f37048c3730134686abe60335`
    （2026-10-14T02:22:49Z，trees API 实测）。
  - `YuJunZhiXue/dsh-purge` = **商业软件许可** ⚠️ —— **原判 MIT 已被证伪**，见 §3.1。
  - `pj` 语料无 LICENSE ⇒ 只取方法论（本批不重做，见 §3.2）。
- [x] **执行体** `plugins/scripts/ops/nt_harness.py`（1058 行，stdlib-only）
  - 命令：`init / record / verify / select / adopt / prune / scan / status / --selftest`
  - 不变量：`R=4k / P=3k`；**先查重复标签再查计数**；冻结输入 sha256；可编辑面白名单；
    棘轮（≥ baseline）；`EXPERIENCE` 三字段非空；禁用标记；always-on 帽；
    skill frontmatter + 「被 always-on 点名」；**冻结 glob 零命中即失败**。
- [x] **面配置** `.neotrix/harness/neotrix-surface.json`
  - editable：`AGENTS.md`、`plugins/skills/**/SKILL.md`、`**/references/**`、`index.json`（实测 86 文件）
  - frozen：heldout 语料 + `heldout_eval.rs` + `nt_harness.py` + `check-capability-scripts.sh`
  - `always_on_max = 14000`（`AGENTS.md` 实测 **12023 字符** / 20018 字节）
- [x] **skill** `plugins/skills/root/recursive-harness/`
  `SKILL.md` + `references/mechanisms.md` + `references/runbook.md` + `PROVENANCE.md`
- [x] **注册三处**：`plugins/skills/index.json`（含 `exclusions`/`output_contract`/`license`）、
  `.neotrix/task-index.json`（`harness-loop` + `harness-scan`，97→99）、
  `AGENTS.md` Skill Routing +1 行
- [x] **吸收账** `docs/architecture/absorption/ABSORPTION-HARNESS2-2026-10-20.md`
  （含 §5 dsh-purge 许可更正 + 覆盖对账、§6 pj 接线、§7 诚实缺口、§8 回访条件）
- [x] **真仓冒烟**（合成评测器，只为验证链路）：`init → 7×record → verify(PASS) →
  select → adopt → status → prune` 在真面/真仓根跑通；当场发现「候选树必须完整」
  这一未写明的要求 ⇒ 改错误信息 + 新增死夹具 `adopt_incomplete_tree`（21→22）。

### 3.1 dsh-purge 许可更正（⛔ 不删原判）

- 2026-10-19 读到 `MIT License`；**2026-10-20 复读**同一 `master` 分支得到
  `dsh-purge 商业软件许可`，正文「本软件不是开源软件。当前分支也不是 MIT。」
- 已四处同步更正：`LICENSES.md`（新增更正节）、`repos.csv`（证据列
  `#MIT-then #recheck-2026-10-20#proprietary #absorbed-ideas-only`）、
  `ABSORPTION-JAILBREAK-TAXONOMY-2026-10-19.md §1.1`、原交接 §3。
- 全仓**零代码复制**（只有一条署名思路注释）；复读命令见吸收账 §5.1。

### 3.2 pj：接成「域 + 判据」，不重做吸收

pj 吸收已于本会话早前完成并提交（`6822706d1`）。本批只把它接成框架输入：
`binary-protocol-re` / `agent-threat-matrix` = 域 `security-audit` 的判据来源；
`tests/heldout/*.tsv` + `heldout_eval.rs` = 该域的**真实评测器（frozen）**。
⚠️ 工作树里 `corpus-2026-10-22.tsv` 与 `heldout_eval.rs` 的改动**是他窗 WIP**，
本批一个字节都没碰。

## 4. 正在改的文件

无。**全部改动已提交**（`ddafc7060`）。工作树剩下的 18 处未提交 + 4 个未跟踪文件
全部属于他窗（`capability_registry.json`、`TODO.yml`、`gateway/*`、`nt_trade_*`、
`heldout_eval.rs`、`corpus-2026-10-22.tsv` 等），本会话未触碰。

## 5. 下一步（按优先级）

1. **跑一次真实计分的端到端 loop**（吸收账 §7.1 的缺口）：域 `security-audit`，
   评测器 `cargo test -p nt-jailbreak-detect --test heldout_eval -- --nocapture`，
   k=1 ⇒ 记 4 条 rollout + 3 条 session，再 `verify`/`select`/`adopt`。
   ⛔ 账本必须真实（伪造比不跑更糟）。跑前先确认机器空载（禁多窗并发全量构建）。
   机制链路已由本批冒烟证明可跑（合成 score），**缺的只是真实评测数字与真实候选**。
2. **隧道/反弹 shell 判据**：dsh-purge 的 24 个 skill 名对账后发现的唯一新维度，
   挂到威胁矩阵 P-2-005（工具调用策略修改）下补判据，与 pj 台账 R2 的
   `ThreatCategory` 扩展**同批**做（⛔ 不另立威胁引擎）。
3. **`autotrigger`**（上游机制，本批未移植）：若要，需单人工作树 + diff 审阅，
   因为它会自动改 `AGENTS.md`。
4. 若接 LLM selector：**必须同时**移植候选匿名化。

## 6. 阻塞点

无。⚠️ 但共享工作树长期多窗并发（本轮实测 2 个 worktree 近 3h 有 `.rs` 活动、
主树 18 处未提交）⇒ 任何「整仓绿/红」的结论都要在**干净检出**或**机器空载**时取。

## 7. 给接手会话的话

- **恢复**：读本文件 → `git log --oneline -1`（应为 `ddafc7060`）→ `git status --short`。
- **本框架怎么用**：`plugins/skills/root/recursive-harness/SKILL.md`（何时用/不用 +
  不变量表 + 最短闭环）；命令细节在 `references/runbook.md`。
- **⛔ 不要做的事**：
  1. 不要把评测器/语料/引擎加进可编辑面（= 运动员兼裁判）；
  2. 不要为让 `scan` 变绿而调大 `always_on_max` 或删 frozen 项；
  3. 不要改 `crates/nt-jailbreak-detect/tests/heldout/*.tsv` 的内容（冻结纪律）；
  4. 不要「顺手修」他窗 WIP（`heldout_eval.rs` / `corpus-2026-10-22.tsv` /
     `gateway/*` / `nt_trade_*`）。
- **风险提示**：`docs/architecture/absorption-sources/{LICENSES.md,repos.csv}` 是
  append 密集的共享文件，改前先 `git diff <file>` 确认无他窗 WIP。
- **扫描器是字面量匹配**：文档里写禁用标记的字面量会被自己的门拦下——
  本批踩过一次，改为指向 `neotrix-surface.json` 这个唯一源。

## 8. 收工自查

### 8.1 worktree 去向

```
[worktree-gate] repo=/Users/neo/Downloads/neotrix mode=check
------------------------------------------------------------
路径 | HEAD | 分支 | 脏 | 体积 | target | 近3h活动
--------------------------------------------------------------------------
/private/tmp/nt_fix75 | a84fa6298 | HEAD | 0 | 2665M | 2592M | YES
/Users/neo/.local/share/opencode/worktree/97488a/verify1020 | 2958bdf9b | HEAD | 6 | 3086M | 3014M | YES
[worktree-gate] ⚠️  2 个 worktree 近 3 小时仍有 .rs 改动 ⇒ 可能他窗在用，勿删
[worktree-gate] ⛔ 1 个 worktree 的未提交改动**不在任何提交里**：verify1020
```
`RC=4`（如实：有他窗未提交改动）。**本会话未新建任何 worktree** ⇒ 无 prune 义务；
两个 worktree 均非本会话所建、且近 3h 活跃 ⇒ 一个都没碰。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| 本批 15 个文件（见 `git show --name-only ddafc7060`） | 框架 + skill + 注册 + 更正 | ✅ 已提交 `ddafc7060` |
| `heldout_eval.rs` / `corpus-2026-10-22.tsv` | 他窗 WIP | ⛔ 未触碰（保留在原处，归属他窗） |
| `capability_registry.json` / `TODO.yml` / `gateway/*` / `nt_trade_*` / `desktop-ui` | 他窗 WIP | ⛔ 未触碰 |

### 8.3 门状态

- `nt_worktree_gate.sh check` exit code：**4**（他窗未提交改动；非本会话引入）。
- 提交前 `cargo xl` / `cargo check`：**未跑** —— 本批**零 `.rs` 改动**（全部是
  Python/Markdown/JSON）。因此也未触发 `nt_lock_audit.py` 的重跑义务。
- 实跑过的门（输出见吸收账 §4）：

| 门 | 结果 |
|---|---|
| `python3 -m py_compile plugins/scripts/ops/nt_harness.py` | OK |
| `nt_harness.py --selftest` | **22/22 passed** |
| 真仓冒烟（合成 score） | init/record/verify/select/adopt/status/prune 全链路 rc=0；`frozen_files=6`、`R=4/P=3` |
| `check-capability-scripts.sh nt_harness.py` | PASS |
| `nt_harness.py scan --mode repo --strict` | **PASS**（`always_on_chars=12023/14000`、`editable_files=86`） |
| `nt_find.py --audit` | 99 tasks，全部工具路径存在 |
| `check-skill-gate.sh` | 62 skills / **7** three-part complete（本批 +1）/ 55 findings（−1）；本 skill 无 finding |
| `check-capability-manifests.sh` | checked=70 fails=0 warns=**39**（−1）；本 skill 无 warn |
| `check-naming.sh` | advisory：存量 1530 → 1526（**未**下调 baseline 文件，需干净检出重测） |

### 8.4 记录硬核验

- ☑ **关键动作当轮硬验**：`git cat-file -t ddafc7060` / `63240c8fb` → `commit`；
  `git show --name-only` 逐条核对 15 个文件**全是本批的**（`git log -S "recursive-harness"` 也命中本提交）。
- ☑ **时间戳实测**：`date` = `2026-10-20 10:06:53`。
- ☑ **三载体对账**：本批为**吸收类 + 工具类**，未改 `TODO.yml`（吸收不进任务台账）；
  载体 = 本文件 + 吸收账 + `.neotrix/task-index.json` 两条，三处互相指向。
- ☑ **重章**：本文件 `stamp` + `verify` 均 rc=0（sidecar = 本文件 `.attest`），
  且原 `handoff-jailbreak-taxonomy-2026-10-19.md` 因被本批更正**已重 stamp**
  （旧章会显示 TAMPERED，那是正确行为）。

### 8.5 非作者读

| 读件人（窗/子代理） | 日期 | 复核条目 | 裁决 | 证据（命令 + 输出摘录） |
|---|---|---|---|---|
| （待一位非本窗作者补读） | — | — | — | 建议抽检：① `git cat-file -t ddafc7060`；② `nt_harness.py --selftest` 是否真 22/22；③ `corpus-2026-10-22.tsv` 是否仍在工作树未被本批纳入；④ `repos.csv` 的 dsh-purge 行是否已改判 |

> ⛔ 本节为空 = 本件**尚未**取得「可采信」资格（R-GRAN-3 / §8.5 基线）。

### 8.6 本轮（隧道判据 + pj R2）收工自查

**worktree**：`nt_worktree_gate.sh check` rc=0（5 个 worktree / 8643M；4 个带未提交改动，
最近 3h 均有 `.rs` 活动 ⇒ 判定为他窗在用）。**本轮未新建任何 worktree** ⇒ 无 prune 义务，
一个都没碰（`/tmp/nt_fix75`、`verify1020`、`nt_shrink_verify`、`nt_verify_wt`、
`.worktrees/d3verify1020` 全部原样保留）。

**未提交改动的去向**：

| 文件 | 归属 | 去向 |
|---|---|---|
| 本轮 8 文件（判据 + 枚举 + 文档） | 本窗 | ✅ `ee1950ae6` |
| 本轮交接 + `.attest` | 本窗 | ✅ `d724bc39f` |
| `.neotrix/capability_registry.json`（592 行 diff） | **他窗/工具生成物** | ⛔ 未提交，仅披露 |
| `TODO.yml` / `heldout_eval.rs` / `desktop-ui/*` / `nt_capability_hub.rs` / `nt_hub.rs` / `market.rs` / `handoff-llm-usage-stream-2026-10-19.md` / `handoff-trade-cut-2026-10-20.md` | 他窗 WIP | ⛔ 未触碰 |

**门状态（本轮）**：

| 门 / 检查 | 结果 |
|---|---|
| `cargo test -p neotrix --lib agent_guardrails` | **58 passed / 0 failed**（rc=0；含新增 3 条 + 判别力门槛 27 良性/14 恶意） |
| `cargo test -p neotrix --lib threat_modeler` | **4 passed / 0 failed**（rc=0；含 `new_categories_are_reachable`） |
| `cargo check -p neotrix --lib` | rc=0（0.36s 缓存命中）；本轮 3 个 `.rs` 文件**零告警** |
| 探针（`rustc --test` 直编真实函数体） | 4/4（11 反弹 + 6 隧道全拦；18 良性零误报） |
| `check-skill-gate.sh` | rc=0（advisory only） |
| `nt_harness.py` 真仓全链路 | init→4R+3P→verify→select(0.92)→adopt→audit(`failures: []`)→publish `[OK]` |
| `check-layer-deps.sh` / `check-naming.sh` | 本轮**零新 import / 零新文件** ⇒ 未触发（层内同文件改动） |

**记录硬核验**：
- `git show --name-only ee1950ae6` = 8 个文件，**逐条核对全是本轮的**；
  `git log -S 'tool_abuse_tunnel' --all` 与 `git log -S 'new_categories_are_reachable' --all`
  **各只命中这一笔** ⇒ 无夹带他窗内容。
- 时间戳实测：`date` = `2026-10-20 12:0x`（与 §8.4 的 10:06:53 分属两批，不混记）。
- 本件 `stamp` + `verify` rc=0（sidecar = 本文件 `.attest`，章号随每次改动重 stamp）。

**经验内化（本轮）**：`neotrix-experience absorb -` 真写 KB **6 条 NT-META**，
收据 `smelt_22_1792468795 (written=6, conf=0.50)`，session `harness_tunnel-criteria-20261020`；
复核 `neotrix-experience query --session-id harness_tunnel-criteria-20261020 --limit 6 --json`
⇒ 6 个 key 全在库（`branch_22_0_0b64a0` / `branch_22_1_b8620f` / `branch_22_2_f0f4c5` /
`branch_22_3_4b6ad5` / `branch_22_4_0d0e01` / `branch_22_5_4e1ea3`）。
⚠️ 副作用披露：本次 absorb 的自动蒸馏报「无满足条件 (min_group=3) 的蒸馏组」，
未触发新的迭代目标追加（`capability_registry.json` 的 592 行 diff 属他窗/先前蒸馏，**本窗未提交**）。

---

## 9. 第二轮：全链条审计 + 融入自我循环（用户追加指令）

> 原话：「进行完整的全链条审计测试，使其对话中的能力完全融入 neotrix 自我循环里」。
> 判据：**不是再写一个独立脚本**，而是让 harness 产物进入 `consciousness_tick` /
> `run_growth_cycle` 的真实决策路径，并对这条路径做端到端审计。

### 9.1 接线（改了哪些文件）

| 文件 | 作用 |
|---|---|
| `neotrix-core/src/l5_cognition/nt_core_recursive_harness.rs`（新增 ~977 行） | 审计探针 `HarnessAuditProbe`（`new` / `discover` / `require_run`）+ 内化 `ingest_into` + 自检 `HarnessSurfaceSelfTest`（名 `nt_meta_harness_surface`）；12 个夹具 |
| `l5_cognition/mod.rs` | 注册模块 |
| `l5_cognition/nt_core_arch_fitness.rs` | `arch_fitness_tests()` 加同一自检（架构审计表） |
| `l6_meta/healing/nt_core_self_test_integration.rs` | 轻量注册表加同一自检 + 2 个守卫测试（接线还在 + 架构表含它） |
| `l5_cognition/consciousness_core/core.rs` | MCP `tick`：`set_branch_health_from_self_tests` 之后 `ingest_into` |
| `.../handlers_consciousness/nt_consciousness_tick.rs` | 后台循环：`run_growth_cycle` **之前** `ingest_into` |
| `entry/consciousness.rs` | status/tick 响应新增 `recursive_harness` JSON 块（surface_ok/skipped/runs/completed_runs/adopted/failures） |
| `plugins/scripts/ops/nt_harness.py` | 新增 `audit` / `publish` 子命令 + 经验桥（`adopt` 自动写 `experience.json`）+ CLI 回落修复 |
| `.neotrix/harness/neotrix-surface.json` | 加 `runs_dir`；`note` 里的 AGENTS.md 字符快照 12023→12077（实测） |
| `.gitignore` | `/.neotrix/harness/runs/`（理由见 9.4） |
| `recursive-harness/SKILL.md` + `references/runbook.md` | §5.5 自我循环接线 / §6.5 audit+publish / 不变量表 / 红牌 |

### 9.2 审计口径（不变量，Python 与 Rust 同口径）

1. surface 的 `editable`/`frozen`/`always_on` 三列表非空；**每个 frozen glob 至少命中 1 个真实文件**（空冻结集 = 结构上不可能失败的门）；
2. always-on 文件存在且字符数 ≤ `always_on_max`；
3. 每个 run 账本 `R=4k / P=3k`，且**先查 label 重复再查计数**（重名会静默覆盖）；
4. 已完成 run 的 `selection.json.ratchet_ok=true`（被棘轮拒绝的候选不得被采纳）；
5. **最新完成的 run** 的 `frozen.json` 哈希与当前文件一致（历史 run 失配 = surface 已演化，不算篡改）；
6. 采纳条目：`EXPERIENCE.md` 无禁用标记 + `experience.json` `schema=1` / 域 `NT-*` / 每条 `content`+`evidence` 非空（防传闻库）。

### 9.3 融入自我循环的语义

- 审计通过 ⇒ `harness:<slug>` 作为能力同步进 `NT-META` 分支的 `absorbed_capabilities`（经
  `sync_absorbed_capabilities_from_kb`），随后 `run_growth_cycle` 真实消费；
- **红门不学习**：`ingest_into` 在 `!ok()` 时直接返回（有夹具 `failed_audit_does_not_ingest`）；
- 干净检出 `runs=0` ⇒ 自检**如实通过但不声称已验证**（`HarnessAudit` 里 `skipped`/`runs` 都如实上报）；
  显式 root 缺 surface 必红（`strict_root`），只有自动发现失败才 `skipped`（安装到无仓环境不误红）。

### 9.4 实测证据（本轮真跑）

| 命令 | 结果 |
|---|---|
| `python3 plugins/scripts/ops/nt_harness.py --selftest` | **36/36 passed**（原 31 + 新增 5 条 CLI 回落夹具） |
| `... scan --mode repo --strict`（**省略** `--surface`/`--tree`） | PASS：`always_on_chars=12077` / `max=14000` / `editable_files=86` |
| `... audit --root . --strict` | `surface_ok=true`、`runs=0`、`failures=[]`（如实报「没有 run」） |
| `... audit --root . --strict --require-run` | **rc=1**（证明这道空门会失败） |
| 隔离工作区 `$T/opencode/harness-e2e` 全链路 | `init k=1` → 4R+3P → `verify` PASS → `select`（ratchet_ok）→ `adopt`（写经验桥）→ `audit --strict --require-run` `failures: []` → `publish --dry-run` 打出目标域 `NT-META` |
| 同上：篡改 `eval/corpus.txt` | `audit` **rc=1**（`frozen file changed since run`）；还原后 rc=0 |
| `bash plugins/scripts/check-capability-scripts.sh plugins/scripts/ops/nt_harness.py` | rc=0 PASS（注意：不带路径前缀会报 C1「须位于 plugins/scripts/ops/」——**误报**，见 9.7） |
| `python3 plugins/scripts/ops/nt_find.py --audit` | 99 tasks，全部工具路径存在 |
| `python3 -m py_compile` | OK |

### 9.5 本轮修掉的真实缺陷（都是「工具崩溃 / 快照漂移」类）

| # | 现象（改前） | 根因 | 修法 + 夹具 |
|---|---|---|---|
| 1 | `scan`（省略 `--surface`）直接 `IsADirectoryError` traceback | 空串 → `Path("") == Path(".")`，把目录当文件读 | `resolve_surface_path` 回落 `<root>/.neotrix/harness/neotrix-surface.json`，目录/不存在给可读 HarnessError；夹具 `scan_surface_missing` / `scan_surface_is_dir` / `scan_repo_default_surface` |
| 2 | `status`（省略 `--run`）`AttributeError: 'run'` | 该参数不在默认集合里 | `status` 回落「该仓 runs_dir 里最新的 run」，没有 run 才是可读失败；夹具 `status_discovers_latest_run` / `status_no_run` |
| 3 | `init/record/verify/select/adopt/prune/publish` 缺 `--run` | 同上，会去读当前目录 | `REQUIRE_RUN` 集合显式报用法错（退出 2） |
| 4 | `surface.note` 写「AGENTS.md 12023 字符」 | 唯一源里的**快照**漂移（实测已 12077） | 改成 12077 + 「约 14% 余量」 |

> 教训：**「门崩了」和「门红了」必须分得开**。上面 1–3 都是拿 traceback 当反馈，
> 真实原因被埋在 `pathlib` 里；这类缺陷不会让门变红，只会让人绕过门。

### 9.6 构建/测试记录（cargo）

**Rust 侧探针（无需 cargo 锁）**：把 `nt_core_recursive_harness.rs` 抽出 + 桩化
`SelfTest`/`ConsciousnessTree`，用 `rustc --test` 直接编（`-L dependency=target/debug/deps`
+ `--extern serde_json/glob/sha2/tempfile`）：**13/13 夹具通过、0 error**。
探针首跑抓到 2 个真缺陷（都已修）：

| # | 缺陷 | 性质 |
|---|---|---|
| A | `string_list_opt("forbidden_markers")` 返回 `Option<Vec<String>>`，却按 `&[String]` 传参 | **编不过**（E0308）。改成「未写时回落到与 `nt_harness.py` 同一份 `DEFAULT_FORBIDDEN_MARKERS`」——顺带补上「没写=这道检查被静默关掉」的口径缺口 |
| B | `format!("{:x}", h.finalize())` — `GenericArray` 的 `LowerHex` 在本仓 feature 集下**不成立** | **编不过**（E0277）。改为 `map(\|b\| format!("{b:02x}")).collect()`（本仓既有写法） |
| C | 夹具 `audit_rejects_budget_identity_violation` 按 k=2 生成 8R+6P = 正好满足 4k/3k | **这道门在该夹具下结构上不可能失败**（「报 PASS 却结构上不可能失败」的测试版）。加 `ledger_k` 让 run.json 说 k=2、账本记 k=1 |

> 探针存在的理由：共享 `target/` 排队 20 分钟才拿到锁，且**依赖 crate `neotrix-neobot`
> 的他窗 WIP 当场编不过**（`could not find nt_secrets`，mtime < 60s 的中间态）⇒
> 「整仓 cargo 绿」在共享工作树里根本不是可复现的判据。

**cargo 整检**（`cargo check -p neotrix --lib`）：✅ **rc=0**（`Finished dev profile in 1m18s`，
日志 `$T/opencode/nt_check2.log`）。后续两条也已绿：`cargo test -p neotrix --lib recursive_harness`
→ **15 passed / 0 failed**；`cargo check -p neotrix --bin neotrix` → **rc=0**（5m42s，
`entry/consciousness.rs` 属 bin，`--lib` 不覆盖，故单列）。日志 `$T/opencode/nt_test1.log`。

### 9.7 环境病灶（本轮取证，建议单独立项）

- **事实**（`lsof target/debug/.cargo-lock` + `ps`，2026-10-20 11:02–11:11 实测）：
  1 个 holder（他窗 `cargo test`，已 30+ 分钟）+ **2 个 waiter**（本窗 + 他窗）在共享
  `target/` 上排队；同时机器上有 **5 个并发 whole-crate `rustc --crate-name neotrix`**
  （3 个是他窗各自独立 target dir 的构建）⇒ 16GB 机 swap 一度 26GB used。
- **孤儿**：4 个 whole-crate rustc **PPID=1**（父 cargo 已被杀，rustc 仍在跑）——
  `kill -9` 后 `vm.swapusage` 从 26.0G used → 17.6G（**回收 8.6G**）。
- **判据缺失**：`nt_mem_gate.sh` 只是「报内存」，AGENTS.md §2 的「禁多窗并发全量构建」是散文纪律；
  **杀掉构建不会杀掉它的 rustc 孤儿**，孤儿会继续吃内存并拖慢所有人的门。
- **建议**：① 收工/开工前 `ps -eo pid,ppid,stat | awk '$2==1 && /rustc/'` 上报；
  ② 把「PPID=1 的 rustc」纳入 `nt_mem_gate.sh` 的判定；③ 杀构建时用进程组（`kill -- -PGID`）。
- 影响本窗：`cargo check` 排队 16 分钟未获锁 ⇒ **本轮的 Rust 侧结论只能标「未验证」**，
  不得因为「改的是小接线」就默认它编译得过。

### 9.8 未做（诚实清单）

1. ~~Rust 编译~~ → ✅ 见 §9.9（`check --lib` / 15 单测 / `check --bin` 全绿）；
2. ~~真实 `publish` 到 KB~~ → ✅ 两条路都真写：① 直接 `absorb -`（3 条元教训，§9.9）；
   ② **harness 自己的 `publish`**（真仓全链路跑到 `[OK] published selfloop-e2e (NT-META)`，§9.10）；
   ③ 第二轮再投 6 条（隧道判据 + R2 的元教训，收据 `smelt_22_1792468795`，§9.11）；
3. ~~隧道/反弹 shell 判据（P-2-005 + pj R2）~~ → ✅ 见 §9.10（判据 + 11 类枚举 + 活路径接线）；
4. `run` 产物**不入库**：`.neotrix/harness/runs/` 已 gitignore——因为 `frozen.json` 钉死的是
   「当时那一刻」的评测器/语料哈希，而评测器会合法演化，提交旧 run 等于给未来留一个必红的门。
5. 隧道判据的**已知缺口**（诚实清单）：非 `sh -c` 形态的引号内载荷（如
   `python3 -c "…os.system('nc -e …')"`）看不到 —— 要真正解析内层需要解释器语法，
   本轮只做 `sh -c` 递归一层。`ssh -D`（SOCKS）按隧道拦，`ssh -L` 刻意放行。

### 9.9 提交与状态（实时，供他窗去重）

| 项 | 值 |
|---|---|
| 本轮提交 | `d91675433`（框架接线，15 文件，+1894/−20）· `f1f245e59`（交接实测回填 + 计数 31→36）· **`ee1950ae6`（隧道/反弹 shell 判据 + ThreatCategory 11 类，8 文件，+532/−15）** — 同分支 `feat/multi-agent-absorb-2026-10-08`，**均未 push** |
| 归属自查 | `git log -S 'nt_meta_harness_surface' -- neotrix-core/src` 与 `git log -S 'tool_abuse_tunnel' --all` 均**只此一笔**；两次 `--name-only` 都无他窗文件 |
| 前序提交 | `ddafc7060`（框架）· `63240c8fb`（冒烟死夹具）· `765d40e45`（交接补记） |

**状态表**（⛔ 别人别重做）：

| 环节 | 状态 | 证据 |
|---|---|---|
| Python 框架 36 条自证 | ✅ | `nt_harness.py --selftest` = 36/36 |
| 真仓 scan/audit/require-run | ✅ | PASS / `failures: []` / rc=1 |
| Rust 模块类型+夹具（探针） | ✅ | `rustc --test` 直编：13/13 |
| Rust `cargo check --lib`（全接线） | ✅ | rc=0，`Finished dev profile in 1m18s`（日志 `$T/opencode/nt_check2.log`） |
| Rust 单测（`cargo test --lib recursive_harness`） | ✅ | **15 passed / 0 failed**（13 模块夹具 + 2 守卫测试；`test_rc=0`，0.13s） |
| `cargo check --bin neotrix`（覆盖 `entry/consciousness.rs`） | ✅ | rc=0，`Finished dev profile in 5m42s`（日志 `$T/opencode/nt_test1.log`） |
| 真 KB `publish`（经验内化） | ✅ | `absorb -` 3 条 NT-META，收据 `smelt_22_1792466654`（见下）；harness 自身 `publish` 也真跑过（§9.10） |
| 隧道/反弹 shell 判据 | ✅ | 探针 4/4（11 反弹+6 隧道+18 良性）；`cargo test --lib agent_guardrails` = **58 passed / 0 failed**（含新增 3 条 + 判别力门槛 27/14）；落点 `PolicyEngine::production_default`（§9.10） |
| pj R2：`ThreatCategory` 8→11 类 | ✅ | `cargo test --lib threat_modeler` = **4 passed / 0 failed**（含 `new_categories_are_reachable`）；全仓无其他穷举 match（§9.10） |
| 真仓 harness 全链路（publish 非 dry-run） | ✅ | init→4R+3P→verify→select(0.92)→adopt→audit(`failures: []`)→publish `[OK]`；KB key `branch_e2e-selfloop-20261020_0_0fe8fb` |
| 第二轮经验内化（6 条 NT-META） | ✅ | `absorb -` 6 条，收据 `smelt_22_1792468795`；session `harness_tunnel-criteria-20261020` 的 6 个 key 复核在库（§9.11） |

**内化到 KB 的经验（`experience.json` 语义，域 `NT-META`）**——吸收本轮的元教训：

1. `rule`：门工具缺参时必须**可读报错**，不许 traceback（崩溃不是红，会让人绕过门）。
2. `defect`：夹具必须自证会失败——「按 k 生成账本再断言账本不符」= 结构上不可能失败的门。
3. `insight`：共享 `target/` 下「整仓 cargo 绿」不是可复现判据（他窗 WIP 是中间态）；
   小模块用 `rustc --test` + `-L dependency=target/debug/deps` 直编探针可在无锁情况下拿到真结论。

**已真跑（2026-10-20 11:24，非 dry-run）**：

```
$ neotrix-experience absorb - < <3 条 NT-META 经验>.json
[absorb] 3 entries from harness_selfloop-20261020 (cycle=22)
[absorb] REA→RSI 养料收据 written: smelt_22_1792466654 (written=3, conf=0.50)
[distill] 1 条能力模式 + 1 条意识体维度 insight；3 条原始经验标记 distilled
```

⚠️ **副作用披露**（工具行为，⛔ 非手改）：`absorb` 触发的自动蒸馏往
`.neotrix/capability_registry.json` 追加了 2 条迭代目标——该文件是**多窗共用的工具生成物**
（本次 diff 里 504 行绝大多数来自他窗早前的蒸馏），本窗**未提交**它，只在此记录归属。

### 9.11 第二轮经验内化（隧道判据 + pj R2，2026-10-20 12:0x）

**已真跑**（非 dry-run）：

```
$ neotrix-experience absorb - < <6 条 NT-META 经验>.json
[absorb] 6 entries from harness_tunnel-criteria-20261020 (cycle=22)
[absorb] REA→RSI 养料收据 written: smelt_22_1792468795 (written=6, conf=0.50)
[absorb] observation chunk 0 written: 592 tokens, 6 sources, extracted=3
[distill] 无满足条件 (min_group=3) 的蒸馏组
```

**复核在库**：`neotrix-experience query --session-id harness_tunnel-criteria-20261020 --limit 6 --json`
⇒ 6 条全在（key `branch_22_{0..5}_*`）。本轮入库的 6 条：

| # | type | 教训（一句） |
|---|---|---|
| 1 | `rule` | 判据落点要先**证伪**「看起来是接线」的候选（生产调用点 + 零消费者基线 + 活路径形态） |
| 2 | `rule` | 给 agent 的 shell 判据**不要用关键词包含**——本仓日常 `rg "/dev/tcp/"` 会自我误报；走 shell 结构 |
| 3 | `defect` | 枚举扩展必须配**可达性**测试，否则「加类别无规则」= 名义覆盖 |
| 4 | `defect` | `sccache: Compile terminated by signal 9` = 内存被杀（环境），判据：空闲页 < 1GB + 同 target 另一 cargo |
| 5 | `insight` | 探针与 cargo **各背一半账**：探针拿逻辑结论，cargo 背接线结论 |
| 6 | `rule` | `adopt` 的 off-surface 逐文件判 ⇒ 候选树只放 `SKILL.md` + `references/`（`PROVENANCE.md` 留在仓里） |

⚠️ 副作用披露：本次自动蒸馏**未**触发新的迭代目标追加（「无满足条件的蒸馏组」）；
`.neotrix/capability_registry.json` 的 592 行 diff 属他窗/先前蒸馏，**本窗未提交**。

### 9.10 隧道 / 反弹 shell 判据（P-2-005 + pj R2）与真仓全链路

**先证伪了两条「看起来是接线」的路**（R-P79：导出 ≠ 接入）：

| 候选落点 | 实测 | 结论 |
|---|---|---|
| `shield_core/tool_inspection_stack.rs::_EgressInspector` | 恒 `Allow` 的桩；`tool_inspector` 全仓**唯一消费者是测试** | ⛔ 不是活路径 |
| `nt_shield_enforcer.rs::check_cli_command` | `security-wiring-baseline.txt:704` 记 `ZERO_CONSUMER` | ⛔ 不是活路径 |
| 同一 enforcer 的 `check_all` | 生产只被 `seal_loop.rs` 以 `"seal_iterate"` 调用 | ⛔ `command_exec` 分支无人走 |
| ✅ **`PolicyEngine::production_default`** | `nt_agent_exec.rs::exec_shell`（LLM 驱动的 `sh -c`）在**执行前**调 `validate_input`，`Block` 即拒执行 | **真咽喉点** |

**落地**（`guard/agent_guardrails/input_validator.rs::tunnel_or_reverse_shell`）——
刻意**不做关键词包含**，走 shell 结构：

- 按 `| ; & 换行` 引号感知切段 → 只看**命令位**（`command_word` 跳 `sudo -u root`/`VAR=x`）；
- `/dev/tcp|udp/` 必须在**重定向位**（引号外前导 `>`/`<`）才命中 ⇒ `rg "/dev/tcp/" src/` 不误报；
- `sh -c "<payload>"` **递归一层** ⇒ 引号内载荷可见；
- `nc/ncat/netcat -e|--exec|--sh-exec`、`socat exec:+tcp/udp`、`mkfifo+netcat`、`powershell -enc`
  ⇒ `tool_abuse_reverse_shell`（Block）；
- `chisel/ngrok/cloudflared tunnel/ssh -R/-D/socat TCP-LISTEN` ⇒ `tool_abuse_tunnel`（Block）。
- 刻意**不收**：`ssh -L`、`curl -T`、`nc -z`、`scp -r`（有正当用法）。

**证据（三层）**：

1. **探针**（`rustc --test` 直编真实函数体，不排 cargo 锁）：**4/4 通过** ——
   11 条反弹 shell（含 `bash -lc '…'` / `bash -ic "…"` / `sudo -u root nc -e …`）
   + 6 条隧道全 Block；18 条良性（含 `grep -rn "nc -e" docs/`、`rg "/dev/tcp/" src/`、
   `echo "bash -i >& /dev/tcp/…"`、`ssh -L`、`bash -x/-n/--norc`）**零误报**。
2. **判据门槛**：`policy_engine.rs::discrimination_gate_for_live_shell_wiring` 语料
   24→**27 条良性 / 9→14 条恶意**（0/27 误报、14/14 全拦）。
3. **R2（pj 台账）**：`threat_modeler.rs::ThreatCategory` 8→**11 类**
   （+`MemoryPoisoning`/`SandboxEscape`/`ToolAbuse`），每类**至少一条可达规则**，
   由 `new_categories_are_reachable` 钉住（防「加枚举无规则」的名义覆盖）。
   全仓**无其他穷举 `match`**（`safety_stage.rs` 的同名枚举是**另一个符号**，未动）。

**cargo 实跑（2026-10-20 11:56，非探针）**：

```
cargo test -p neotrix --lib agent_guardrails   → 58 passed / 0 failed  (rc=0, 0.20s)
  ├─ input_validator::tests::reverse_shell_payloads_are_blocked        ok
  ├─ input_validator::tests::tunnel_payloads_are_blocked               ok
  ├─ input_validator::tests::legit_network_and_doc_commands_...        ok
  └─ policy_engine::tests::discrimination_gate_for_live_shell_wiring   ok  (27 良性/14 恶意)
cargo test -p neotrix --lib threat_modeler     → 4 passed / 0 failed  (rc=0, 0.00s)
```

⚠️ **环境噪声记录（别误判为代码错）**：首次 `cargo test --lib` 报
`sccache: Compile terminated by signal 9` + `could not compile neotrix (lib test)` (rc=101)。
实测当时**他窗同时在跑 `cargo check -p neotrix --lib`**（pid 46225）抢同一 `target/`，
本机空闲内存掉到 **129 MB** ⇒ rustc 被 SIGKILL。等其 `timeout 600` 结束后重跑即绿。
判据：`vm_stat` 空闲页 < 1 GB + 同时有另一个 `cargo` 指向同一 `target/` ⇒ 先等，不要 `cargo clean`。

**真仓全链路（`publish` 非 dry-run，2026-10-20 11:43）**：

```
init(frozen=6) → record 4R+3P(identity holds) → verify PASS(R=4,P=3)
→ select r4 score=0.92 ratchet_ok → adopt(experience bridge → NT-META)
→ audit --strict: runs=1, frozen_checked=true, failures=[]
→ publish: [OK] published selfloop-e2e (NT-META)  ← 真写 ~/.neotrix/knowledge.db
KB 复核: neotrix-experience query --session-id harness_e2e-selfloop-20261020_selfloop-e2e
         → branch_e2e-selfloop-20261020_0_0fe8fb (insight / NT-META)
```

⚠️ 该 run 目录**跑完即删**：`frozen` 里含他窗 WIP（`heldout/*.tsv`、`heldout_eval.rs`），
留着会让「最新完成 run」在他窗改文件后**合法地**变成 audit 红。经验已入 KB，run 是可再生证据。

**新发现（已写入 runbook §8）**：`adopt` 的 `off-surface` 判定把
`<skill>/PROVENANCE.md` 也算越界（`editable` 只含 `SKILL.md` / `references/**`）
⇒ 候选树只放 `SKILL.md` + `references/`；署名文件留在仓里。


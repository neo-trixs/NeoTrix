# 交接 — game-gen-web-lab（生成式游戏的产物面 + 进化闭环）

## 1. 会话标识

- 窗口：`game-gen-web-lab`（会话主题名；本机 tty 名未记录）
- 分支：`feat/multi-agent-absorb-2026-10-08`（本地分支，按 AGENTS.md 硬规**不推远端**）
- 交接时间：2026-10-26 16:31（`date` 现取）
- 本轮提交：`0750969dd`（`git cat-file -t 0750969dd` → `commit`，已硬验）

## 2. 目标（一句话）

把 NeoTrix 的「游戏生成能力」从「能 route 出规格」补到「产物可玩 + 版本可进化 +
跨运行时可比对」，并把 penguin-harness 的 RSI 契约与 ohmygame 的「呈现/状态分家」
按 NTS-B10 熔炼进 `nt_game/nt_generator`。

## 3. 已完成

- `nt_web.rs`（新，460 行）：`export_web(&spec, seed) -> WebArtifact { html, bytes, sha256 }`
  纯函数（不写盘）；`parity_fingerprint` 定义跨运行时状态指纹协议；单遍占位符替换。
  7 条单测，含 `</script>` 逃逸与「用户文本里的 `{{RULES}}` 不被当模板替换」。
- `nt_web_engine.js`（新，541 行）：`nt_synth.rs` 的手工镜像；SplitMix64 用 BigInt 做
  64 位环绕；`viewFor` 不透私有手牌；UI 面板用 `publicFingerprint`（不剧透）。
- `nt_web_template.html`（新，303 行）：自包含 UI，`window.NT_GAME` 暴露
  `state/legalActions/viewFor/step/reset/fingerprint/publicFingerprint/text/seed`。
- `nt_lab.rs`（新，560 行）：`FROZEN_CASES`（9 例 = 3 策略 × 3 种子）+ 进化实验台
  （Reference / 每轮一个有界候选 / 严格更高才接受 / 版本只增不回收 /
  拒绝项不进记分板 / 达目标提前停）。8 条单测。
- `fixtures/web_parity.json`（新）+ `plugins/scripts/ops/nt_game_web_parity.mjs`（新）：
  跨运行时对账门，**自带 `--selftest` 与 3 个变异锚点**。实测
  `PASS：3 个用例、33 个状态与 Rust 逐字节一致`，3 变异全判红。
- `mcp.rs`：`game_generate` 接 `evolve`（0..=20，产物用 `lab.best_spec`）与
  `export=web`（显式才回 HTML 本体；`runtime=web` 时只回 `bytes/sha256/engine_version`）。
  新增 4 条工具级测试。
- `entry/nt_mcp_server.rs` + `config/mcp-tools-snapshot.json`：schema 同步；
  `cargo test -p neotrix --bin neotrix tools_list_matches_committed_snapshot` 绿。
- 吸收记录 `docs/architecture/absorption/ABSORPTION-PENGUIN-RSI-2026-10-26.md`
  （逐条上游 file:line + 许可 + 我方落点 + `togg53192-cmd/jailbreaks` 拒收记录）。
- 域插件方案 `docs/architecture/game/GAME-DOMAIN-PLUGIN-PLAN-2026-10-26.md`
  追加 §11 实施记录（本轮只做 P4，P1/P2/P3/P5 未动）。

### 追加（同日第二段）：9 条市场清单的熔炼与去重复

起点事实（`nt_registry_audit.py` 原样输出）：`market: json=9 compiled=7 runtime_only=2`
⇒ `trade_product_queue` / `trade_product_customers` **只存在于 JSON**（`git log -S` 无编译期历史），
而 `runtime_manifest_entries()` 在找不到/读坏 JSON 时回退编译期常量 ⇒ 这两条能力
**静默消失**，且回退路径不打日志。

| 改动 | 文件 | 判据 |
|---|---|---|
| 编译期补 2 条（schema 与 JSON 逐字等价，含 `"required":[]`） | `crates/nt-core-capability-tree/src/market.rs` | `json清单是编译期清单的超集` 绿 |
| 清单 doc「5 条」→ 实际 8 条 + 补 `trade_kb` / 两条产品能力的 id→实现表 | 同上 | 与 const 条数一致 |
| `find_runtime_manifest()` 返回 `None` 时 `eprintln` 告警（与「读坏」分支对齐） | 同上 | 回退不再静默 |
| 5 个贸易 id 从 **4 处手抄** 收敛成模块级 `ID_*` + `TRADE_CAPABILITY_IDS`（金丝雀登记 / bootstrap 条数判据 / 两个测试共用） | `neotrix-core/src/l5_cognition/nt_core_consciousness/consciousness_runtime.rs` | `capability_` 146 个测试绿 |
| 两个复制粘贴派发器 → `dispatch_product_read(endpoint, canary_id, label)` + 两个薄包装（**保留原函数名**：`nt_trade_plugin_wiring.py` T6 按名断言） | `neotrix-core/src/l1_action/nt_act/nt_act_trade/tree_dispatch.rs` | `tree_dispatch` 11 个测试绿；wiring T6 绿 |
| 门输出纠谎：原本**无条件**印「与编译期不同 = 兜底落后」，两侧补齐后仍在说「不同」 | `plugins/scripts/ops/nt_trade_plugin_wiring.py` | 现在真比较；`--selftest` 7/7 |
| 台账证据串「TRADE_MANIFEST 5 条」→ 8 + OFFICE 1，注明 JSON 为运行期真源 | `config/capability_systems.toml` | — |

门实测（本窗，2026-10-26）：

- `check-executor-registry.sh`：`9 条 / 声称可执行 8 / 阻塞 1`，`PASS`，rc=0。
- `nt_registry_audit.py`：`market: json=9 compiled=9 runtime_only=0`；其余 2 个 FAIL
  （`NtIngestionPlugin` 重复 impl、72≠71）是他窗 crystal_plugins 领域，既有。
- `nt_trade_plugin_wiring.py`：`PASS`；`--selftest` 7/7。
- `cargo test -p nt_core_capability_tree --lib` 241 绿；`-p neotrix --lib` 的
  `nt_trade` 247 / `capability_` 146 / `tree_dispatch` 11 绿。
- `nt-registry-determinism.sh`：**首次 FAIL**（`target/debug/neotrix-capability` 是 15:26 的旧二进制），
  `NT_REGISTRY_REBUILD=1` 重建后 `PASS：5 次逐字节一致、326 节点 / 43 边零丢失`
  ⇒ 该红是陈旧产物，不是源码回归（结论按「重建后再判」记）。

未动（刻意）：9 个 id **不合并** —— 它们对应不同数据源/操作（`trade_kb` 的
`customers` 读本地 SQLite，`trade_product_customers` 读产品 HTTP `/v1/customers`），
合并 id 就是谎报。`foreign_trade_full_cycle` 仍是唯一 `Scaffold`（阻塞记录 1 条）。
`consciousness_runtime.rs` 里那段被历史编辑拆成两截的 `bootstrap` 文档（两处
「按拓扑序…」摘要 + 两处 `# Errors`）**仍是重复的**，本轮只修代码面，未删散文。

### 顺带修掉的 HEAD 既有破损（与本轮功能无关，但阻塞验证）

| 现象 | 归属判定 | 修法 |
|---|---|---|
| `agent_loop/auditor.rs` 测试模块 4 处用 `StepOutput` 却无导入 ⇒ HEAD 的 `--lib` 编不过 | **HEAD 既有**（提交前 `git status` 对该文件为空；`git show HEAD:<file>` 同样只有 4 处使用、零导入） | 测试模块内局部 `use`（2 行） |
| `render/save.rs::temp_save_dir` 只用纳秒时间戳会撞车 | **HEAD 既有 flaky**（本机 8 线程 4 万次取时钟实测 **31546 次重复**） | 加 `AtomicU64` 序号 |
| `nt-model-download` 无 `--concurrency`，默认 16 路并发下大文件反复在第 12 块被 `network error` 打断 | 能力缺口（原实现在一个临时 worktree 里未合并） | 增 `--concurrency 1..=64`（缺省 16）+ 1 条边界测试 |

## 4. 正在改的文件（逐个列）

### 4.1 第一段（P4 产物面）

无。本轮声明清单 15 个路径全部已进 `0750969dd`，归属门实测
`declared=15 commit_files=15 undeclared=0`。

### 4.2 第二段（清单熔炼）

无未提交改动。声明清单 5 个路径全部已进 **`ce9eaf03a`**：

```
config/capability_systems.toml
crates/nt-core-capability-tree/src/market.rs
neotrix-core/src/l1_action/nt_act/nt_act_trade/tree_dispatch.rs
neotrix-core/src/l5_cognition/nt_core_consciousness/consciousness_runtime.rs
plugins/scripts/ops/nt_trade_plugin_wiring.py
```

归属门实测 `declared=5 commit_files=5 undeclared=0`。

### 4.3 第三段（建议 1/2 落地）

本条提交的声明清单（5 个路径）：

```
crates/nt-core-capability-tree/src/market.rs
plugins/scripts/ops/nt_registry_audit.py
docs/architecture/adrs/ADR-LIGHT-KERNEL-CAPABILITY-MAGIC-SQUARE-2026-10-20.md
docs/sessions/2026-10/handoff-game-gen-web-lab-2026-10-26.md
docs/sessions/2026-10/handoff-game-gen-web-lab-2026-10-26.md.attest
```

**唯一刻意未提交的文件**：

| 文件 | 为什么没进 commit | 现状 |
|---|---|---|
| `neotrix-core/src/l6_meta/nt_auto_orchestrator.rs` | 含**他窗** 1 行 WIP（从顶层 `use` 里删掉 `PersonaProfile`），按 AGENTS.md「共享工作树」规矩不得随我提交 | 我另加了 2 行（测试模块局部导入）使共享工作树能编过。**这 2 行未提交**，他窗提交时会一并带走 |

## 5. 下一步（按优先级排序）

1. **P1 清真面**（0.5 天）：删 `mcp.rs` 里 7 个死工具（`game_list`/`game_create`/
   `game_step`/`game_observe`/`game_legal_actions`/`game_train`/`game_metrics`）与
   `McpTrainingMetrics`；`test_registry_tool_count` 9 → 2；改 `mcp.rs` 顶部模块文档。
   验收：`cargo test -p neotrix --lib nt_game` 绿 且 `tool_count() == 2`
   且 `config/mcp-tools-snapshot.json` **不变**（生产面本来只有 2 个）。
   ⛔ 不要在 P2 之前把死工具登记成能力。
2. **P2 域插件登记**（1 天）：`config/market-manifest.json` 加
   `NT-MIND::game::generate` / `NT-MIND::game::play`（`domain: "mind"`），
   `entry/domain_plugins.rs` 装载，五关（见方案 §3.1 D4/§4 P2）。
   ⚠️ 2026-10-26 18:4x 现查纠正：`entry/domain_plugins.rs` 与
   `nt_game/domain_dispatch.rs` **都还不存在** —— 方案 §4 明确写「新增」，
   它们本身就是交付物，别当成「已有装载点，接上线即可」。同批**必须**改
   `crates/nt-core-capability-tree/src/market.rs` 的 `TRADE_MANIFEST` 字面数组：
   `runtime_only` 已改判红（`612b70da0`），只改 JSON 会当场红。
3. **P3 单一启动点**（0.5 天）：迁移 5 处 `GameToolRegistry` 调用点到统一入口。
   ⚠️ 2026-10-26 18:4x 现查纠正：`GameToolRegistry::new()` 生产侧只有 **2 处**
   （`entry/nt_mcp_server.rs:53` 与 `:259`），另 12 处在 `nt_game/mcp.rs` 的
   测试模块。方案里的「5 处」指 **`nt_game` 的 5 个跨 crate 消费者**，不是
   注册表调用点；P3 真正要替换的是 `ensure_*` 调用点
   （`entry/nt_capabilities.rs` 4 处 / `entry/dialog.rs` 1 处 /
   `bin/nt_crystal_serve.rs` 12 处出现）。按实测数字做，别照抄「5 处」。
4. **P5 neobot 工具面**（1 天，可后置）：时机待用户裁定。
5. 产物落盘目录（`artifacts/games/` vs 调用方指定）**仍未裁定**；L5 目前零 I/O，
   `export=web` 只把 HTML 放回执。要落盘就在入口层做「写文件 + 回 sha256」。

## 6. 阻塞点

- 无硬阻塞。
- 待用户裁定 2 项（方案 §10）：产物落盘目录；`game_train` 是否要做成跨进程能力
  （本轮结论：不建议，`Lab` 是纯函数，长任务语义与 MCP 无状态回执不匹配；
  要做就做成 `evolve` 这种「一次调用跑完 N 轮」的形态）。

## 7. 给接手会话的话

- 恢复：先读本文件，再 `git show --stat 0750969dd`、`git status --short` 核对。
- 夹具重生成（改了 `nt_synth.rs` 规则后**必做**）：
  ```sh
  cargo test -p neotrix --lib emit_web_parity_fixture -- --ignored --nocapture
  ```
  把 `---FIXTURE-BEGIN---` / `---FIXTURE-END---` 之间的内容写进
  `nt_generator/fixtures/web_parity.json`，再跑 `node plugins/scripts/ops/nt_game_web_parity.mjs`。
  指纹字段顺序**即协议**：改格式须同时递增 `nt_web.rs::ENGINE_VERSION`、重生成夹具、
  让 JS 门绿（Rust 测试会先拦 `assert_eq!(file.engine_version, ENGINE_VERSION)`）。
- 新增内核**必须同批加 fixture case**，否则 `parity_fixture_matches_rust_engine` 的
  `assert_eq!(file.cases.len(), 3)` 会拦。
- ⛔ 本机 `cargo check --all-targets -p neotrix` 当前**红**，4 个 error 全在
  `neotrix-core/src/bin/nt_neocode.rs`（他窗 WIP，16:31 时该文件 mtime 15:44，
  疑似把换行写成了字面 `\n`：`error: unknown start of token: \` 及
  `expected ':', found '{'`）。**不是本轮引入**，别去「修」它，先 `git status`
  确认归属再决定。验证本轮改动用 `cargo check -p neotrix --lib` +
  `cargo test -p neotrix --bin neotrix tools_list_matches_committed_snapshot`。
- 共享工作树：`desktop-ui/*`、`crates/neotrix-neobot/src/lib.rs`、`docs/architecture/absorption/`
  下多份 `ABSORPTION-BATCH-2[78]-*.md` / `ABSORPTION-HASHCAT-*.md` 是他窗未提交改动，勿碰。
- 外部吸收纪律：本轮只在**仓内** `docs/architecture/absorption/` 写引文，未留 `docs/notes/`
  底稿（依据：2026-10-21 立规，`notes/` 被清理时引文不可复原）。

## 8. 收工自查

### 8.1 worktree 去向

`bash plugins/scripts/ops/nt_worktree_gate.sh check` 输出（2026-10-26 17:17 现取，第二段提交后）：

```
[worktree-gate] ℹ️  **主树**：63 处未提交 | target 12685M（**只报告，不影响退出码**）
[worktree-gate] worktree=0 个 | 合计 0M | target 占 0M
[worktree-gate] 带未提交改动: 0 个 | 近3h有改动: 0 个
[worktree-gate] 💾 兜底 patch 存量：31 个 / 26M（超7天未认领 18 个，认领后自行删除）
```

（16:31 首测为 74 处 / target 12534M；两段提交后降到 63 处。剩下的都不是本窗的。）

本会话新建的 worktree：

| worktree | 用途 | 去向 |
|---|---|---|
| `/Users/neo/Downloads/neotrix-dlbuild` | 构建 `nt-model-download` 下载 HF `scenario-labs/3d-collection` | 已 `prune --force` 移除（内建双闸通过 + 4K patch 兜底）；其 `--concurrency` WIP 已并入主树并提交 |

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `neotrix-core/src/l6_meta/nt_auto_orchestrator.rs` | 我在测试模块加的 2 行局部导入（修他窗 WIP 造成的编译断裂） | ☑ 留工作树（他窗提交时带走）— 因同文件含他窗代码改动，按规矩不进我的 commit |
| `neotrix-core/src/bin/nt_neocode.rs` | 字面 `\n` 语法错误 | ☑ 他窗 WIP，明确不碰（已在本件 §7 记录） |
| `desktop-ui/*`、`crates/neotrix-neobot/src/lib.rs`、多份他窗 absorption 文档 | 他窗未提交改动 | ☑ 不动 |

### 8.3 门状态

- `nt_worktree_gate.sh check` exit code：`0`
- 提交前跑过：`cargo check -p neotrix --lib`（绿）、`cargo test -p neotrix --lib nt_game`
  （**535 passed / 0 failed / 1 ignored**）、`cargo test -p neotrix --bin neotrix
  tools_list_matches_committed_snapshot`（绿）、`cargo test -p neotrix --bin
  nt-model-download`（6 passed）、`node plugins/scripts/ops/nt_game_web_parity.mjs`
  （PASS，33 状态）、`--selftest`（3 变异全判红）、`nt_lock_audit.py`（**可疑 0**，
  提交后重跑）、`check-commit-attribution.sh`（`undeclared=0`）。
- 门红与归属：
  - `cargo check --all-targets -p neotrix` → **红，4 error，全在
    `bin/nt_neocode.rs`（他窗 WIP，非本轮）**。
  - `nt_absorption_evidence_gate.py` → **rc=1，3 份新增违规，全是他窗 16:06/16:18
    新建的文件**（`ABSORPTION-BATCH-27-*` / `ABSORPTION-BATCH-28-*` /
    `ABSORPTION-HASHCAT-*`，均为 `??` 未跟踪）。我新增的
    `ABSORPTION-PENGUIN-RSI-2026-10-26.md` **不在违规列表内**。

### 8.4 记录硬核验

- ☑ 关键动作当轮硬验：`git cat-file -t 0750969dd` → `commit`；
  `git show --stat 0750969dd` → 15 文件 / 3389 insertions / 15 deletions；
  `check-commit-attribution.sh` → `declared=15 commit_files=15 undeclared=0`；
  `git cat-file -t ce9eaf03a` → `commit`；`git show --stat ce9eaf03a` →
  5 文件 / 144 insertions / 71 deletions；归属门 → `declared=5 commit_files=5 undeclared=0`；
  数据集用 `find` 计数 7401 文件、`du -sh` 36G、校验器输出
  `files expected: 3699 / ok: 3699 / missing: 0 / size mismatch: 0`，
  字节数 `38680167995` 两侧**逐字节相等**。
- ☑ 时间戳实测：全部时间由 `date` 现取，未凭印象写。
- ☑ 三载体对账：本轮**未改** `TODO.yml`（既未增删条目，故 `nt_molt.py --check`
  的「已完成滞留」不适用）；方案文档 §11 与 §5 下一步一致；
  本件 §3/§4 与 `git show --stat 0750969dd` 一致。
- ☑ 重章：本件已 `nt_handoff_attest.py stamp`。

### 8.5 非作者读

未做（本窗为唯一作者）。接手方开工前应按下表复核 ≥2 条硬断言，其中 ≥1 条否证式：

| 读件人 | 日期 | 复核条目 | 裁决 | 证据（命令 + 输出摘录） |
|---|---|---|---|---|
| （待填） | | `0750969dd` 可解析且文件数 15 | | `git cat-file -t 0750969dd` / `git show --stat` |
| （待填） | | 否证式：`bin/nt_neocode.rs` 的 4 个 error **不在** `0750969dd` 的文件集里 | | `git show --name-only 0750969dd \| rg nt_neocode` → 0 行 |

### 8.6 破损归属

| 现象 | 判定方法 | 记账去处 |
|---|---|---|
| `auditor.rs` 缺 `StepOutput` 导入 ⇒ `--lib` 编不过 | 干净 HEAD（`git show HEAD:<file>`）已有 4 处使用、零导入；提交前 `git status` 该文件为空 ⇒ HEAD 既有 | 本轮**代修**，已在 §3 标注「HEAD 既有」，原记录未删 |
| `render/save.rs` 临时目录撞车 | `SystemTime` 重复率探针（独立 `rustc -O` 小程序，8 线程 4 万次）实测 31546 重复 ⇒ HEAD 既有 flaky | 本轮代修，已标注 |
| `cargo check --all-targets` 的 4 个 error | 全部指向 `bin/nt_neocode.rs`，该文件不在 `0750969dd` 文件集内且 mtime 15:44（他窗） | **他窗**，默认不代改（该文件含大量他窗 WIP，代改会夹带） |
| absorption 证据门 3 份违规 | 三份均为 `??` 未跟踪、mtime 16:06/16:18（他窗），我那份不在列表 | **他窗**，不动 |

### 8.7 第二段（清单熔炼）复跑的门

改 `.rs` 后按「门记录纪律」全部重跑（2026-10-26 17:0x-17:1x 现取）：

| 门 | 结果 |
|---|---|
| `cargo test -p nt_core_capability_tree --lib` | 241 passed（含 `json清单是编译期清单的超集`） |
| `cargo test -p neotrix --lib nt_trade` / `capability_` / `tree_dispatch` | 247 / 146 / 11 passed |
| `cargo check -p neotrix --lib` | Finished（0 error） |
| `check-executor-registry.sh` | 9 条 / 声称可执行 8 / 阻塞 1，`PASS`，rc=0 |
| `nt_registry_audit.py` | `market: json=9 compiled=9 runtime_only=0`；另 2 个 FAIL 属他窗 `crystal_plugins`（`NtIngestionPlugin` 重复 impl / 72≠71），**既有** |
| `nt_registry_audit.py --selftest` | 9 dead red + 1 alive green |
| `nt_trade_plugin_wiring.py` | `PASS`；`--selftest` 7/7 |
| `nt_lock_audit.py` | 可疑 **0**（改 `.rs` 后重跑） |
| `nt-no-star-noise.sh` | 仍有红，但**我改的 4 个文件都不在列表**（命中在他窗脚本） |
| `nt-registry-determinism.sh` | 重建二进制后 `PASS`（5 次逐字节一致 / 326 节点 / 43 边）；首测 FAIL 系 15:26 陈旧二进制 |

`cargo check --all-targets -p neotrix` **仍未跑绿**，原因同 §8.3（他窗
`bin/nt_neocode.rs` 语法错），本轮不代改。

### 8.8 第三段（建议 1/2 落地，同日）

两条核心建议落地，均先证明会失败，再判真：

| 建议 | 落点 | 会失败的证据 |
|---|---|---|
| 1. 双向断言 | `market.rs` 新增 `运行期清单与编译期的id集合相等` | 变异 A（JSON 插 `NT-ACT::ghost::drift`）判红并打印「运行期清单有编译期没有」；变异 B（`TRADE_MANIFEST` 插 `NT-ACT::ghost::compiled`）判红并打印「编译期清单有运行期没有」。两次都是备份→插入→跑单测→立即还原，`shasum -a 256` 与探针前逐字节相同，`grep` 残留 0 |
| 2. `runtime_only` 判红 | `nt_registry_audit.py::_parse_market` 非 0 即 `_fail`；selftest 新增 `market-runtime-only` | 在 `/tmp` 副本上把守卫改成 `if False and runtime_only` ⇒ 该夹具变 GREEN、`--selftest` rc=1；工作树零改动。原脚本 `--selftest` 为 10 dead red + 1 alive green |

复跑的门（2026-10-26 17:3x 现取）：

| 门 | 结果 |
|---|---|
| `cargo test -p nt_core_capability_tree --lib` | **242** passed（较上一段 241 多 1） |
| `nt_registry_audit.py --strict` | `market: json=9 compiled=9 runtime_only=0`；FAIL 仍是既有 2 条（`NtIngestionPlugin` 重复 impl / 72≠71），本轮无新增 |
| `nt_registry_audit.py --selftest` | **10 dead red + 1 alive green**，rc=0 |
| `nt_lock_audit.py` | 可疑 **0** |
| `python3 -m py_compile nt_registry_audit.py` | ok |

口径说明：反方向断言选「相等」而不是「允许 JSON 领先」——只在 JSON 出现的
id 没有 Rust 侧 `register_dispatcher` / `pairs` 登记，事实上不可执行；B5 的
收益仍保留在 description / tags / input_schema / executability，只有 id
增删要求两侧同时动。ADR 里「9 类死夹具」的旧快照已加括号更新为 10 类。

### 8.9 第三段之后的现查（2026-10-26 18:2x-18:4x）

| 事实 | 取证 | 影响 |
|---|---|---|
| `cargo check --all-targets -p neotrix` **已转绿** | `cargo check: 0 errors, 20 warnings`（连跑两次） | §8.3/§8.7 记的 `bin/nt_neocode.rs` 红已被他窗修掉，不再是「他窗红」 |
| `crates/neotrix-neobot/src/nt_attention.rs` 曾报 `E0425 approval_breaker_items` | 18:24 报错行 `:157` 调用、`:223` 已有定义；18:30 mtime 更新后同命令 0 error | **他窗写盘瞬间的瞬时态，不是缺陷**。禁止写进交接当既有红，否则下个窗口去代修不存在的 bug |
| 7 个 game 死工具在 `nt_game/` 外**零消费者** | 逐个工具名 `rg` 排除 `nt_game/mcp.rs` 后 0 文件命中 | P1 可安全删除；`test_registry_tool_count` 的 `9` 是唯一锚点，删完改 2 |
| 生产面 game 工具只有 2 个 | `config/mcp-tools-snapshot.json` `tools[2]`/`tools[3]`；`nt_mcp_server.rs:191` 只派发 `game_generate|game_play` | P4 的产物面已上生产，P2 的「能力面上架」仍缺位 |
| game 在能力面**完全不可见** | `config/market-manifest.json` 9 条无 game；`capability_systems.toml` 无 game 行；`[family.game_domain]` 不存在；`check-game-plugin-wiring.sh` 不存在 | `spine::dispatch("NT-MIND::game::generate")` 现在返回 `Ok(None)`；MCP 面能跑是因为走 `nt_mcp_server.rs` 自己的 `game_dispatch`，与能力平面无关 |
| `test_registry_tool_count` 断言 9 | `mcp.rs:863` | 死工具不删，方案 T8「工具数 == 派发数」永远是 9 vs 2 ⇒ 只能靠放宽判据收场 |

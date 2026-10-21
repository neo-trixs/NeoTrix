# FOLLOWUP-TASKS-2026-10-20 —— 后续任务清单（项目状态快照 + 分组任务）

> **本文件是 2026-10-20 12:0x 的项目状态快照 + 后续任务清单**，由「对话能力→自循环」窗产出。
> 任务数据源正典仍是 `TODO.yml`（17 条未完成项）；本文件**不替代**它，而是补上
> 「本窗实测发现但 TODO.yml 未收录」的缺口（见 §2.3 与 E2）。
> **写法约定**：每条给出「判据（可机检）」「证据」「归属/阻塞」，避免只有标题无法验收的条目。
> **纪律**：改 `.rs` 后必须复跑门并更新门账；否定断言须无截断枚举（`rg -c` 计数 + 复跑命令）；
> 提交一律 `git commit --only` + 提交后 `git log -S` 自查归属；⛔ 永不 push。

---

## 1. 快照（2026-10-20 12:0x，实测）

### 1.1 git 状态

| 项 | 值 | 判读 |
|---|---|---|
| 分支 | `feat/multi-agent-absorb-2026-10-08` | **本地开发分支，不推**（2026-10-20 用户硬规：GitHub 端只保留 docs-only 内容）。远端实况 `git ls-remote --heads origin` = `main`(d06af4d) + `gh-pages`(b3971ef)；`origin/feat/...` 是**陈旧本地追踪 ref**（远端分支已删）⇒ 勿据它谈「分叉合并」 |
| 工作树未提交 | **48** 处 | 分布：desktop-ui 15 · gateway 14 · nt_act_trade+neocodex+其他 l1_action 3 · capability-tree 3 · jailbreak 2 · neobot 2 · 其余单文件 ⇒ **全部属他窗**（gateway / trade / desktop / neobot / capability-tree / jailbreak 窗） |
| worktree | 3 个他窗（`nt_fix75` / `verify1020` / `d3verify1020`） | 本窗验证 worktree 已 `git worktree remove` + prune |
| 本窗提交 | `33e044e55` `6e6ca15eb` `a9bc1ac3b` `62f92ca22` `5a4a420c9` `1d25b4db7` `2dc0b40e1` | 全部 `--only`，未 push |

### 1.2 门表（12:0x 复跑）

| 门 | rc | 结论 |
|---|---|---|
| `check-layer-deps.sh --strict` | 0 | PASS / 0 violations |
| `nt_lock_audit.py` | 0 | 可疑 0 |
| `check-silent-failure.sh --strict` | 0 | PASS / 0 new |
| `check_tool_entrypoints.py` | 0 | rc=0 |
| `check_unwired_spec_ratchet.py` | 0 | 190 = 基线 190（变异自检 189 ⇒ FAIL 已证） |
| `check-token-drift.py` | 0 | PASS / 允许集 94 色 |
| `check_capability_liveness.py` | 0 | rc=0 |
| `check_plugin_manifest.py --strict` | 0 | PASS 0 finding（28 records） |
| `nt-handoff-hygiene.sh` | **1** | 磁盘 274 篇 ≠ 索引 272；缺 `handoff-harness2-2026-10-20.md`、`handoff-trade-cut-2026-10-20.md`（两文件仍在被写） |
| `nt_worktree_gate.sh check` | **4** | 3 个他窗 worktree；`d3verify1020` 带未提交改动且不在任何提交里 |
| `nt_find.py --audit` | 0 | 99 tasks，路径全存在 |
| `nt_molt.py --check`（TODO 蜕皮制） | 0 | OK —— TODO.yml 17 条在账，无违规（advisory 0）；但 `TODO.yml` 本身含他窗未提交改动（+55 行） |

### 1.3 意识树 7 条发现：文件归属已解阻（重要）

§11.3 记录时（11:2x）以下文件被他窗编辑；**12:0x 复测全部 clean 且 15 分钟内无改动**：

```
clean  consciousness_core/core.rs            clean  nt_core_consciousness_tree/types.rs
clean  consciousness_core/kb_persistence.rs  clean  nt_mind_background_loop/.../nt_consciousness_tick.rs
clean  nt_core_consciousness_tree/lifecycle.rs  clean  l5_cognition/mod.rs   clean  entry/consciousness.rs
```

⇒ A 组（§2.1）的 5 条意识树缺陷**现在可执行**（开工前仍须按「文件归属约定」复测
`git status` + `find -mmin -10`）。

---

## 2. 后续任务清单

> **🖊️ 2026-10-20 自助裁决**：本节原「需用户裁决 / 需他窗 / 需冻结窗口」的开放项已由
> `docs/architecture/misc/governance/ADJUDICATION-2026-10-20.md` **逐条裁决**（R1–R8 仓库级、
> N1–N7 neocode 架构级、F1–F10 特性级）⇒ 本节各行**原判保留**，但**执行以裁决书为准**。

### 2.1 A 组｜可立即执行（文件干净、无需裁决、无需他窗）

> **执行状态（2026-10-20 12:2x 更新）**：A1 / A2 / A3 / A6 已实施（提交见 §5）；A7 已完成**复核**，
> 结论转为 A8；A4 / A5 未动（见各条）。

| # | 任务 | 判据（可机检） | 证据 |
|---|---|---|---|
| **A1** ✅ | `wiki_page_count` 死输入接线：意识树 `DataFoundation::wiki_page_count` 生产零赋值 ⇒ `health()` 固定上限 0.75 | ①`rg -c 'wiki_page_count\s*[:=]' neotrix-core/src` 命中生产赋值点（当前仅测试夹具 `nt_core_consciousness_tree.rs:853`）；②新增单测断言 `health()` 四项全可非零 | 结构 `nt_core_consciousness_tree/types.rs:61`；`health()` 四项平均 `types.rs:1049-1058`；唯一生产填充点 `nt_consciousness_tick.rs:75`（只填 kb_node/edge/crawl/embedding）。**数据源已找到**：`KnowledgeStats.by_type: Vec<(String,i64)>`（`nt_memory_types.rs:117`）里 `"wiki_page"` 计数（`NodeType::WikiPage.as_str()=="wiki_page"`，`crates/neotrix-types/src/knowledge_access.rs`）⇒ 在 tick 取 `kb.stats().by_type` 即可。**同名陷阱**：`nt_core_second_brain.rs:15` 的 `BrainSnapshot.wiki_page_count` 有真赋值，但不是同一个类型 |
| **A2** ✅ | `recent_event_count` 名不符实：恒等于 `mars_system1_activations + mars_bridge_hits` | 字段名与赋值表达式语义一致（改名或补真实来源），并在 `consciousness_status` 输出侧标注口径 | `consciousness_core/core.rs:441` |
| **A3** ✅ | `compliance_execution_count` 名不符实：恒等于 `governance_constitution_count`（宪法**条数**，非执行次数） | 同上 | `consciousness_core/core.rs:443` |
| **A4** ✅ | 后台树不落盘：`persist_snapshot` 仅 CORE 调用 ⇒ 600s 后台树的 phi/趋势不跨进程存活 | ①`rg -n 'persist_snapshot' neotrix-core/src` 出现后台 tick 调用点；②重启进程后 phi 从落盘值恢复（e2e：写 → 重启 → 读） | ✅ 已落地（`4b90fec83`）：独立键 `consciousness/background_tree`（**不与 CORE 树的 `consciousness/core` 抢键** —— 那是另一棵树）+ 首次 tick 惰性复原（构造器不做 KB I/O） |
| **A5** ✅ | BMonitor→SEAL 果实通道缺失：tick 里 `brain._consciousness_fruits = new_fruits;` 被注释（BMonitor 无该字段，字段在 SEAL `self_iterating` brain 上） | tick 后 SEAL 果实计数增长（单测断言前后差） | `nt_mind_background_loop/handlers_consciousness/nt_consciousness_tick.rs` |
| **A6** ✅ | `tree.kb` 零读取：「树持有 KB」目前只是结构位 | ①`rg -c '\.kb\b' nt_core_consciousness_tree/lifecycle.rs` 命中 > 0（接线）或字段退役（记 API break） | `lifecycle.rs`（实测 0 命中，rg 退出码 1） |
| **A7** ✅（复核完成） | 五个「只写键」逐键复核：`gold_standard` / `phi_report` / `trends` / `conversation` / `blind_spots` | 每键给出**读点计数**（`rg -c` 无截断）+ 结论：有读点 ⇒ 记接线位置；无读点 ⇒ 标注只写或退役 | 复核口径（**必须先剥注释**）：`kv_set/kv_put` vs `kv_get/kv_list/kv_scan/scan_values` 全枚举 ⇒ **写 47 键 / 读 13 键 / 只写 40 键**；先前的「conversation 有读点」是**注释里的 kv_get** 造成的假读点 ⇒ 原始映射对 conversation 的判断是对的 |
| **A8** ✅（复核+接线） | **只写键逐个处置**（写而无人读 ⇒ 要么接读点、要么停写、要么标注）。意识域候选：`gold_standard`（`nt_awareness.rs:91`）· `phi_report`（`:73`）· `trends`（`:102`）· `blind_spots`（`:136`）· `intra_reflection`（`:169`）· `write_guard_audit`（`nt_audit.rs:371`）· `experience`（`nt_core_rule_memory.rs:1067`）· `rule`（`consciousness_bridge.rs:304`）· `conversation`（`:117`） | 每键一条结论文档化（接线位置 / 停写 / 只读标注） | ⚠️ **判据警告**：字面量匹配会**高估**「只写」——全仓有 **96 处动态键**调用（键非字面量，如 `kv_get(conn,"consciousness",branch_key)`、`kv_get(&conn,ns,"hub")`），它们可能读回上述任意键 ⇒ **下结论前必须逐键核动态读点**，否则就是「用字面量 grep 下整体断言」。✅ 已落地：`experience` / `rule` **改判不是只写键**（namespace 整体有读者）；真正值无人读的是 **7 个**（phi_report · gold_standard · trends · blind_spots · intra_reflection · conversation · write_guard_audit）⇒ 已由 MCP `consciousness_status` 的 **`awareness` 块**消费（给读者，不是停写） |

### 2.2 B 组｜需专用窗口 / 专用资源（本窗资源不足或不应并行）

| # | 任务 | 判据 | 阻塞原因 |
|---|---|---|---|
| **B1** ✅ | clippy 126 条清账（87 文件） | `RUSTFLAGS="-D warnings" cargo clippy --no-deps -p neotrix --lib` ⇒ rc=0（**裸跑 clippy rc=0 是假绿**，CI action 默认 `rustflags: -D warnings`） | **已执行**（`d32d49aac` 机器批 + `7d69e70ef` 人工批）：126 → **3**；lib 14395 passed； 余 3 条在 `nt_crystal_core/consciousness.rs`（他窗 WIP ⇒ 不代改）。⛔ 接手陷阱：其中 **`partial_cmp` 的两处不能机械改**（`partial_cmp+Equal` 的 NaN 语义 ≠ `Reverse(f64)` 的全序）⇒ 人工选 `total_cmp` 或带理由 allow |
| **B2** | 全树 fmt 存量清理（2098 文件 / 17334 hunk @1.95.0 钉版） | `check-fmt-baseline.sh --strict` 只拦新增；存量需冻结窗口大扫 | 需冻结窗口（他窗在改 48 处） |
| **B3** | windows 腿编译验收 2/2 | CI windows job 全绿 | 需 CI 环境 |
| **B4** | windows ledger 42 条修复收口（他窗遗留 15 条） | ledger 逐条闭合 | 需 windows 复验 |
| **B5** | integration 红面收敛（16 bin / 32 测试：A 类 10 / B 类真漂移 19 / C 类 flake 3 / D 类 SIGSEGV+慢例） | 逐类归零 | 需专用窗口 |
| **B6** ⏳ | bench 取得真实 rc | bench 进程 rc=0 | **第 8 次（20:13–22:40）首次取得 rc=101**（此前 7 次均无 rc）⇒ 手法改成 `cargo bench --no-run -j 1` ＋ `nice -n 19` ＋ 独立 release target ＋ 干净 worktree ⇒ **单作业编译、内存峰值 ~2–3 GB ⇒ 不再需要独占整机**（第 7 次失败根因＝默认并行同时起 6–10 个 rustc 全在编 neotrix ⇒ free 134 MB ⇒ OOM）。⛔ **失败点是 package 的 bin**（`neotrix-shanhai-link`：`shanhai_edge_count(&conn)` 期望 `rusqlite::Connection` 实得 `Connection`，rustc 提示依赖图有多个 rusqlite 实例）⇒ **bench 目标本身已编出**（release/deps 15 个 bench 产物）⇒ 与本窗改动无关。**下一步**：`cargo bench --no-run --benches`（只编 bench 目标、跳过 bins）＋ 单独立一条修该 bin。⇒ ⛔ 建议 7 **尚未关闭**（取得 rc 是进展，rc≠0） **第 7 次（18:30–19:25，干净 worktree + 独立 release target + `nice -n 19`）仍无 rc**：起跑时机器确实静（free 5.1 GB），但 19:17 起他窗同期起编译 ⇒ 并发 rustc=11（**十个全在编 neotrix**）⇒ free 掉到 134 MB ⇒ 19:25 **主动终止**（并发 10→4，保护他窗）。**⇒ 根因是「需全程独占」不是「需择时」**；⛔ `nice -n 19` 只降 CPU 权重、**不降内存** ⇒ 对 OOM 无保护。**正解：专用机 / 独占窗口**（期间其它窗不起编译）。
> ⛔ 第 6 次（12:4x，干净 worktree + 独立 release target）仍未取得**：编到 582 crate 后被**主动终止**（与验证构建并发时机器仅剩 121 MB free，已实证 3 并发 rustc ⇒ OOM `signal 9`；终止后内存回 6.3 GB、验证构建随即全绿）⇒ **六次均无 rc**；需独立机器/低优先级专用窗口，且**不可与其它构建并发** |
| **B7** | security-wiring zero-consumer triage 余 235 条（nt_shield 18 高优先） | 每条有 zone 裁决 | 大批量，需专用窗口 |
| **B8** | `ci-clippy-1.99-lint-drift` 1.99 升级演练 140 条 | 演练后 CI 绿 | **与 B1 口径不同**（B1 = 本地 1.95 的 126 条；B8 = CI 钉版 1.94→1.99 的 140 条） |

### 2.3 C 组｜需他窗配合（文件归属 / 索引）

| # | 任务 | 判据 | 阻塞条件 |
|---|---|---|---|
| **C1** | `docs/sessions/README.md` 补 2 条交接索引（`handoff-harness2-2026-10-20.md`、`handoff-trade-cut-2026-10-20.md`） | `nt-handoff-hygiene.sh` rc=0 | 两文件仍在被写（mtime 持续变化）⇒ 等其 owner 提交后再补行，避免索引指向半成品 |
| **C2** | 他窗 worktree 收口（`d3verify1020` 带未提交改动且不在任何提交里；另 2 个近 3h 有 `.rs` 改动） | `nt_worktree_gate.sh check` rc=0 | 属他窗；⛔ 禁手删/代删（须 `prune` 且先 patch 兜底） |
| **C3** ◑◑ | 贸易面 P0（金额整数化 / 汇率快照 / 收货原子性 / 幂等；贸易面未鉴权 / 生产库内存态 / 无限流 + E2E 与探活） | **本窗（16:1x–16:4x）**：①**三个上线阻断已实装**（`nt_io_web/server.rs`，clean 文件）—— 贸易面鉴权 **fail-closed**（未配 token ⇒ 503，token 错 ⇒ 401；旧口径只认 `/api/` ⇒ `/v1/trade/*` 曾完全裸奔）· 贸易库改 `NEOTRIX_TRADE_DB` 文件库（未配仍内存但**日志明说**）· 贸易面**独立限流器**（默认 120/分，429 带 `Retry-After: 60`）；②**D1 纯逻辑面已落地**（新增 `nt_act_trade/nt_trade_money.rs`：`Money{minor:i64,exponent:u8}` ＋ 十进制字符串 half-up 解析、⛔禁 f64×100、16 条单测）。**仍 open**：D1 的 DDL 双写列（V11，须等 store 干净）· D2 汇率快照（三表落快照）· D4 幂等接 HTTP（`Idempotency-Key` 头＋落库去重表；`event_bus` 的幂等是**进程内内存**不可复用）· D5 vendor_invoice（**审计原判 P1 非 P0**，可后置）· 三个阻断的**端到端 HTTP 用例** · store 侧 WAL/busy_timeout | 业务链 E2E 绿 + 三阻断各一条「先红后绿」用例 | ⛔ `nt_trade_store.rs` / `nt_trade_pipeline.rs` 仍被贸易窗改（其 WIP 含 D3/D7/D8）⇒ 涉 store 的部分等其提交 | **2026-10-20 15:5x 复核：贸易窗已自己关掉 3 条** —— **D3 收货原子性**（`receive_purchase_order` 改 `BEGIN IMMEDIATE` 包读-改-写、失败整体 ROLLBACK，并抽 `upsert_purchase_order_conn` 免重复加锁）· **D7 库存水位**（`reorder_point` 写路径＋端点）· **D8 days_in_stage**（`pipeline_view_at(now)` 注入时钟可单测） ⇒ **仍 open**：D1 金额整数化（金额仍 f64/REAL）· D2 汇率快照（`fx_rate` 字段在但 PO 不落快照）· D4 幂等接 HTTP（`idempotency_key` 类型在 `event_bus.rs` 但未接 HTTP 路径）· D5 vendor_invoice（零命中） ＋ 三个上线阻断；`nt_act_trade/{nt_trade_pipeline,nt_trade_store}.rs`、`tests/nt_trade_pg_e2e.rs` 正被贸易窗改（其 WIP 含 D3/D7/D8）⇒ **等其提交后**由新窗口接手余下 D1/D2/D4/D5（勿重做 D3/D7/D8） |
| **C4** | gateway 窗的 `nt_io_provider/gateway/*` 14 个未提交文件 | — | 同上，不代改 |

### 2.4 D 组｜需用户 / 产品裁决（工程侧无法自行决定）

| # | 任务 | 需要谁裁决 | 现状 |
|---|---|---|---|
| **D1** ✅ | `NtSecrets` 接线形态：A（scan-only 构造）/ B（组件访问器） | 用户 | ✅ **已选 A 并落地**（`4b90fec83`）：`NtSecrets::scan_only()` + 接到生产 `scan_secrets` 工具 + 解除 `sandbox` 门控（默认构建即可用、CI 可覆盖） |
| **D2** ✅ | `ApprovalManager` 接线三前提：策略源 / 交互通道 / 存储位 | 用户 | ✅ **三前提齐备并落地**（`4b90fec83`）：策略源 = KB `approval/policy` · 存储位 = KB `approval/state` · 交互通道 = CLI `neotrix approval request｜list｜approve｜deny｜policy`（L6 ApprovalEngine 仍是动作裁决权威，不是第二套） |
| **D3** | 附件「+」原生 `NSOpenPanel` 崩溃（与 install-dialog 同源调用面） | 产品 | TODO `attachment-native-dialog-same-crash`（medium），未真机复现 |
| **D4** | install-dialog 真机探针复跑（选项 a 已实施＝面板内路径输入） | 产品/测试 | TODO `install-dialog-null-panel-crash`（medium），余真机探针 |
| **D5** | REA headless Ghidra 适配器 | 用户 | TODO `rea-headless-ghidra-adapter`（low，条件启动） |
| **D6** | ⛔ **本地分支只作本地开发（2026-10-20 用户硬规：禁止向 GitHub 推源码）** —— 远端仅 `main`(d06af4d) 与 `gh-pages`(b3971ef)（docs-only 仓）；本地 `feat/multi-agent-absorb-2026-10-08` 历史含完整源码 ⇒ **不推** | `git ls-remote --heads origin` 只含 `main`/`gh-pages`；`push.default=nothing`；该分支无 upstream | 已在 12:2x 实测落地（repo-local `push.default=nothing` + 已删 upstream）；`origin/feat/...` 是**陈旧本地追踪 ref**（远端分支已删），勿据它谈「分叉合并」 |

### 2.5 E 组｜治理 / 流程（不改功能，但影响判定可信度）

| # | 任务 | 判据 | 说明 |
|---|---|---|---|
| **E1** | ~~分支分叉合并策略~~ ⇒ **已作废（12:2x 实测）**：远端实况只有 `main`/`gh-pages`（docs-only 仓，`git ls-remote --heads origin`）；`origin/feat/multi-agent-absorb-2026-10-08` 是**陈旧本地追踪 ref**，不是真实远端分支；本地分支按新硬规**只作本地开发、不推** ⇒ 合并/推送议题自动消失 | `git ls-remote --heads origin` 仅两条 refs；`push.default=nothing` | 2026-10-20 用户硬规：GitHub 端只保留项目介绍内容，⛔ 禁止推送源码 |
| **E2** | **TODO.yml 未收录路线文档的 P0**：`ROADMAP-REDUNDANCY-FLAT-MISALIGN-2026-10-07.md` 的 T0-1 `DeadCodeFitness`（结构上无法失败）/ T0-2 `ArchLayer` 恒 PASS / T0-3 `content_omitted` 零读点+假 UI 承诺 / T0-4 三套层词汇并存 —— 4 条均**未进 TODO.yml** ⇒ 「唯一任务数据源」与路线文档不一致 | ①`rg -c 'DeadCodeFitness\|ArchLayer\|content_omitted' neotrix-core/src crates` 逐项确认仍在；②把 4 条登记进 TODO.yml 或显式裁决关闭 | ✅ **2026-10-20 已执行并复核**：4 条已登记（`3adcae773`），本窗再按**变异探针 + 实测**复核 ⇒ **T0-1 / T0-2 已修**（`82fc2c11d` / `d539e8d3e` + `235cacce8`；探针注入合成违规 ⇒ 专测真转红）⇒ **两条已退场**（35→33，`nt_molt.py --check` rc=0）；**T0-3 / T0-4 仍开**（T0-3 前提已变：UI 树 2026-10-18 整体删除；T0-4 影响面实测 2480 个 .rs，比路线文档记的 1071 大）⇒ 证据已刷新 |
| **E3** | `cargo-audit-findings-triage` 余量 | 版本锁或显式接受风险 | 余量全为上游卡死（agent-sandbox / zip-anydoc / zim / tun-rs / ttf-parser）⇒ 仅监控 |
| **E4** | `test-action-install-url` 发布通道 | 用户/运维 | GitHub releases + 安装脚本就绪后恢复 test-action 端到端 |
| **E5** | `exp-distill-cjk-verify` | — | CJK 二元字修复未经真二进制验证（此前用旧 bin ⇒ 蒸馏 0 组） |
| **E6** | `orphan-dir-gate-path-attr-blindspot` | 门能识别 `#[path]` 收编目录 | `check-orphan-dirs.sh` 把已编译的意识 tick 处理器误报为「从未编译」 |
| **E7** | `performance-bench-name-drift` 余 NTS-D05 | CI bake | 名单已对齐 5/5；余 gh-pages bake |
| **E8** | `arch-gates-windows-vacuous-pass` windows 侧复核 | windows CI 非真空 | 本窗已修（纯 Rust 遍历 + 空列表守卫 + rg fail-loud + 守卫自证），余 CI 复核 |

### 2.6 F 组｜他窗声明「未做」（跨窗汇总，认领前先与该窗对齐）

> 来源：6 篇最新 handoff 的「未做」条目（12:0x 读）。**这些是别窗的活**，本清单只做登记，
> 目的是让下一窗**不重复认领**、也不误以为「没人做」。

| 归属 | 未做条目（摘要） | 可接性 |
|---|---|---|
| **llm-usage-stream 窗** | P2 necessity enforce（裁决=保持 shadow，实现未做）· 影子数据采集（环境阻塞）· 报表发现性（未改 task-index/TODO）· neobot TokenUsage 缓存列 · GenerationClassifier/InferenceRouter 启用 · P4 引擎分档+sticky 路由 · §12.6 六项（retrieve 工具注入 / sqlite 持久化 / 代码压缩器 / CacheAligner / 对话主路径出口账 / 真实流量验证） | gateway 域，与本窗 A 组不重叠；接手须与该窗对齐 |
| **trade-cut 窗** | Docker/Compose 实跑 · live TLS/ACME · restore 演练（本机无 Docker）· 身份层 users/OIDC+token CRUD · 产品纵深 contacts→RFQ→quote→contract→PO · TODO.yml/旧 trade handoff 冻结标记（三载体对账勾选框**未打勾**）· `d3verify1020` 未 prune | 独立仓 `/Users/neo/Downloads/nt-trade`；本窗不代做 |
| **harness2 窗** | **真实计分端到端 loop**（域 security-audit，机制已冒烟但缺真实数字与候选）· `autotrigger` 未移植 · LLM selector 须同批移植候选匿名化 · 隧道判据只递归一层 `sh -c` · §8.5 非作者读为空 ⇒ **该件未取得「可采信」资格** | 需真实语料/候选，A 组无法替代 |
| **trade-procurement-p2 窗** | §24.4 干净沙箱 `cargo test` 结果**待回填** · D3 变异探针待绿 · §24.7 新 exp bin CJK 复验 · §24.8 探针二进制待填 · **P0 三项（贸易面未鉴权 / 生产库内存态 / 无限流）只规划未修 ⇒ 该窗结论「当前不具备上线条件」** · D1/D2/D4–D7 未修 · D3/D8 两个 `.rs` 未提交 | 贸易域（`nt_act_trade/*` 正脏）⇒ 归属冲突 |
| **jailbreak 窗** | 下一窗须新建 `corpus-<新日期>.tsv` 再校准 · 刻意保留 3 项（pos-frag-split 只到 High / pos-leet 仍 Safe / 代码夹具仍 High） | `crates/nt-jailbreak-detect/tests/heldout/*` 正脏 |

### 2.6b ⛔ 跨窗阻断登记（2026-10-20 17:2x 实测）：**HEAD 编译不过**

`consciousness.rs` @ HEAD 用 `care_items`（10 处）但 `crystal_state.rs` @ HEAD **无该字段**（0 处），
主树未提交 WIP 里才有（4 处）⇒ **「加」侧未提交、「用」侧已提交 ⇒ HEAD 半提交**。
⇒ 任何以 HEAD 为基线的干净 worktree 都编译不过 ⇒ **本窗验证改为镜像主树全部脏 `.rs`**。
⇒ 归属：他窗（crystal 域）。⛔ 本窗**不代提交**（文件归属约定）。

### 2.7 跨窗矛盾登记（4 条；书面对齐用，不删原判）

| # | 矛盾 | 证据 | 处置 |
|---|---|---|---|
| **M1** | `handoff-llm-usage-stream-2026-10-19.md` 的 **attest 章 TAMPERED**：章 `5016514bd4a5` vs 今 `351ba34878c3` | 该窗 §12 回填改动（+13/−3）后未重 stamp | **该窗收工前重 stamp**；本窗 handoff verify OK（`0cc7718bbabc`→见 §12 后最新章） |
| **M2** | llm handoff §11.2 裁决「死路由器接线 → **不接**」与现状矛盾 | gateway 14 文件 **+467/−172** 未提交，含新符号 `register_from_unified_pool` / `provider_status` | 交接件未更新；**别按「不接」重复裁决** |
| **M3** | jailbreak handoff §11.13 日期超前：标「2026-10-21 补记四」 | 对应提交 `8bc334ece` 时间戳 2026-10-20 08:29、文件 mtime 10:02 | 日期勘误（该窗） |
| **M4** | 本窗 handoff §10.8 的 clippy 数字与全量清单不一致（「89 个文件」实为 87；分布把 `absurd_extreme_comparisons 2` 写成清单中 0 命中的 lint，缺 `unnecessary_min_or_max 3`） | 清单 §7：文件条目 87、条数合计 126 | **已在本窗 handoff §10.8 写勘误**（原判保留） |

> 附：`git worktree list` 的权威读数在 12:05 = 3 个他窗 worktree
> （`nt_fix75` / `verify1020` / `.worktrees/d3verify1020`）；本窗验证 worktree `nt_verify_wt`
> 已于 12:0x `git worktree remove` + prune。

---

### 2.8 本轮执行状态（2026-10-20 13:5x 更新）

| # | 状态 | 提交 |
|---|---|---|
| A1 / A2 / A3 / A6 | ✅ 已落地并验证 | `1036387de` |
| A4 | ✅ 已落地并验证 | `4b90fec83` |
| A7 | ✅ 复核完成（结论转 A8） | — |
| D1（NtSecrets 形态） | ✅ 已选 A 并接线 | `4b90fec83` |
| D2（ApprovalManager 三前提） | ✅ 已补齐（含 CLI 通道） | `4b90fec83` |
| A5 | ✅ 已落地并验证 | `624f8459c`（果实真进 SEAL brain；注入失败不推进游标） |
| A8 | ✅ 复核 + 接线（7 键给读者） | `624f8459c`（MCP 载荷新增 `awareness` 块） |
| B1 / B2 / B3–B5 / B7 / B8 | ⛔ **明令「勿代修/需冻结窗口」**（§9.7 #2/#4、§9.7 #6 条件未到） | — |
| E2 | ✅ 已解除（2026-10-20：TODO.yml 干净 ⇒ 登记完成 + 复核两条退场） | — |
| B6（bench rc） | ⏳ 第 6 次未取得（见 §2.2） | — |

### 2.10 状态快照 ＋ 缺陷总结 ＋ 进化路线（2026-10-21 08:0x）

⛔ **本窗（2026-10-20 16:0x–23:2x 两轮并行）已把 9 条建议推进到下述状态**；
**缺陷总结（15 条）与下一窗进化路线（R1–R6）见新交接件**：
`docs/sessions/2026-10/handoff-2026-10-21-defect-digest-and-route.md`。

| 建议 | 最终状态 |
|---|---|
| 1 治理清账 · 3 建议落地 · 4 TODO · 5 hooks 门 · 9 无消费普查 | ✅ 全闭 |
| 2 clippy 126 条 | ✅ **全清**（`cargo clippy -D warnings` rc=0） |
| 6 真机格 | ◑ 8 格降级为「本机可机证」（`nt_tty_pseudo_probe.py`）· 余 T6/手感/NSOpenPanel 需物理硬件 |
| 7 bench rc | ◑ **首次取得 rc=101**（`-j 1` 单作业 ⇒ 不再需独占整机）· 失败点＝bin `neotrix-shanhai-link`（TODO 已登记） |
| 8 贸易 P0 | ◑◑ 三个上线阻断 ✅ ＋ D4 幂等接 HTTP ✅（含原子占位修并发洞）＋ D1/D2 纯逻辑面 ✅ · ⛔ 落库面等 store（TODO 3 条 ＋ 施工单） |
| **方向类建议（白话版）** | ✅ **已出**：`docs/architecture/misc/governance/DIRECTION-RECOMMENDATIONS-2026-10-21.md` —— 4 项方向类 ＋ 1 项资源分配，**每项含「我的推荐」** ⇒ 默认路径＝按推荐执行（SSRF 最小闭环**做** · 定时调度**不做** · 常驻 daemon **不做**（先接真实客户端）· 真机格次序＝**桌面选文件(已知崩溃)→Kitty 像素→手感** · 上游吸收**先出清单再接** · 资源 **60/30/10**） |
| **neocode 技术裁决** | ✅ **已出**：`docs/architecture/neocode/NEOCODE-ADJUDICATION-2026-10-21.md`（F1–F5 架构形态 ＋ B1–B8 接线 ＋ A1–A4 门体系 ＋ 四支柱长期路线 ＋ 复审触发器总表）⇒ **方向类仍待用户定**（SSRF/scheduling · 要不要做 daemon · 真机格优先级） |

**本窗关闭的 15 条缺陷**（A 类假绿/假红 3 · B 类功能 3 · C 类真实性 2 · D 类流程事故 5 · E 类判断错误 3；已改判留痕）
⇒ **仍未关闭的是「未做的活」不是缺陷**：贸易落库面 3 条 · `neotrix-shanhai-link` bin · 建议 6 真机格 · 建议 7。

---

### 2.9 并行执行轮状态（2026-10-20 16:0x–18:3x 更新）

| # | 状态 | 提交 / 证据 |
|---|---|---|
| **建议 2 余条**（clippy 末 3 条） | ✅ **全清**（`RUSTFLAGS="-D warnings" cargo clippy --no-deps -p neotrix --lib` ⇒ **rc=0**） | `019a80173`（`nt_affect.rs`）＋ 他窗 `4d0466aae` 连带带入 `consciousness.rs` 3 处 |
| **建议 3 / N3 回归钉** | ✅ **真跑绿**（原为**死用例**：嵌在别的 fn 里 ⇒ 从不执行 ⇒ 复活后红的是**断言**，已修正） | `75aabdb88`（`cargo test --lib child_gate_cannot_widen` ⇒ 1 passed） |
| **建议 6 真机格** | ◑ **多数格降级为「本机可机证」**：新增 `plugins/scripts/ops/nt_tty_pseudo_probe.py`（pty 定序喂键，8 探针 ≈26s，`--selftest` 9 夹具全绿） | `f0597e48d` |
| **建议 8 三阻断** | ✅ **已闭**（贸易面鉴权 fail-closed 503/401 + `NEOTRIX_TRADE_DB` 持久库 + 贸易面独立限流 429/`Retry-After`）＋ **端到端判据 4 passed** | `f379d1444` |
| **建议 8 / D1 金额整数化** | ◑ **纯逻辑面已落地**（`Money{minor:i64,exponent:u8}`，字符串 half-up、⛔零 f64，16 测） | `4ef20ef04` |
| **建议 8 / D2·D4·D5** | ⛔ open：D2 汇率快照（仓内无外部汇率源）· D4 幂等（`event_bus` 幂等是进程内内存 ⇒ 需落库）· D5（**审计原判 P1 非 P0**，可后置） | — |
| **建议 8 / D4 幂等接 HTTP** | ✅ **已闭**（落库幂等表 ＋ HTTP 中间件：同键同体重放 / 异体 409 / 无键行为不变 / 存储故障 fail-closed 503 / 只缓存 2xx / `Content-Type` 原样带回）＋ 3 条端到端判据 | `b9f78df3c`（存储层）＋ `92af1a84f`（HTTP 层） |
| **建议 8 / D2 汇率快照** | ◑ **纯逻辑面已落地**（`FxSnapshot` ＋ 零 f64 解析 ＋ i128 换算 half-up，15 测）；⛔ 三表落列与读写路径仍卡 `nt_trade_store.rs` | `b9f78df3c` |
| **C6 假接线修复** | ✅ 审批策略**只落读路径**（`save_policy`/`from_policy` 仅被测试调用 ⇒ 生产永远读默认策略）⇒ 补 `neotrix approval policy set`（写路径 ＋ 回读验证）⇒ dead_code 消失 | `4f5f2ff48` |
| ⛔ **跨窗阻断** | **HEAD 半提交**：`consciousness.rs` @ HEAD 用 `care_items`（10 处）但 `crystal_state.rs` @ HEAD 无该字段（0 处），主树未提交 WIP 里才有 ⇒ **任何以 HEAD 为基线的干净 worktree 都编译不过** | 归属他窗（crystal 域），本窗**不代提交**；本窗验证改为**镜像主树脏 `.rs`** |

---

## 3. 建议执行顺序（波次）

- **波次 1（无依赖，可立刻起）**：A1 A2 A3 A6 A7 —— 全在 clean 文件，单窗可连做；
  A1/A2/A3 顺带把「名不符实」类缺陷清零（与本窗 §11.3 记录一一对应）。
- **波次 2（需一点设计）**：A4（后台树落盘，复用 `persist_snapshot_to_conn`）→ A5（BMonitor→SEAL 通道）。
- **波次 3（专用窗口）**：B1 clippy 126 → B7 security-wiring 235 → B5 integration。
- **波次 4（他窗解阻后）**：C1 C2 C3 C4；A 组里 A1 若要动 `nt_consciousness_tick.rs`，
  开工前必须复测归属（他窗历史上改过该文件）。
- **波次 5（裁决）**：D1 D2 D3 D4 D6 —— 需用户拍板，工程侧不自行决定。
- **贯穿（随时）**：~~E2 先补登记~~ ✅ **2026-10-20 已完成**（TODO.yml 当时干净 ⇒
  4 条已登记 + 按变异探针复核 ⇒ T0-1/T0-2 已修并退场，T0-3/T0-4 仍开且证据已刷新）。

---

## 4. 反重复规则（本清单的使用方式）

1. 开工前先在本文件「A/B/C/D/E/F 组」里 grep 任务关键词，确认**没有别的窗口正在做**
   （行首加 `▶` 标记进行中，写明 owner 与起始 commit）。
2. 发现别的窗口在做 ⇒ 不并行；改为在其交接件里追加「已完成/未做」，
   **不删原判**（AGENTS.md 归因被证伪须书面纠正）。
3. 任何「已完成」必须带**可复跑命令 + 实测输出**，禁止只写结论。

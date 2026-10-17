# Handoff — trendshift 吸收 + 能力真源 S1–S4 收敛（2026-10-09）

## 1. 会话标识

- 窗口：space-bunny-free
- 分支：`feat/capability-absorb-20260828`
- 交接时间：2026-10-09

## 2. 目标

两件事：（a）抓 trendshift.io 三榜 + 用户给的 43 仓 URL 列表，零克隆深度分析，
熔炼为 NeoTrix 能力增强；（b）按 `CAPABILITY-SOURCE-OF-TRUTH-TODO-2026-10-09.md`
把 S2 派发面收尾、S4 删表。

## 3. 已完成

### 3.1 吸收接线（全落既有节点，R-P79）

| 位置 | 内容 | 来源 |
|---|---|---|
| `l1_action/nt_infra_scatter_gather.rs` | `decide_parallelism()` + `gather_gated()`，6 字段裁决账目 | arXiv:2610.08647 |
| `l1_action/nt_infra_integration.rs` | 新增 `scatter_gather_gated()` 消费者 | 同上 |
| `l5_cognition/nt_core_model_gateway.rs` | `ProviderAvailability` 四态 + `availability_state()` + `first_acquirable()` | freellmapi |
| `l2_perception/nt_web_perception/fetcher.rs` | `FetcherCapability` + `preflight()` + `FetchError`；**移除 `fetch()` 假成功** | moli + Agent-Reach |

### 3.2 能力真源 S2 → S4

- **S2 派发面 2 处**迁到 `spine::dispatch`（`nt_agent.rs:2090`、`nt_crystal_serve.rs:565`）
- **P0**：`register_dispatcher` 脊柱登记失败可观测（`spine_sync_failure_count()` / `spine_sync_failure_ids()`，零依赖）
- **P1**：新建 `scripts/check-table-oracle.sh` + 基线，挂 `.github/workflows/nt-audit.yml`
- **P2/S4**：**影子派发表 `Table` 已整个删除**；`sync_node_into_spine` 改从脊柱 `as_fn_ptr()` 取 fn 指针
- 删表后语义**更诚实**：`register_dispatcher` 脊柱写失败**返 `Err`**（单存储无部分成功）；
  带状态执行器**脊柱原生可派发、不丢状态**

### 3.3 Grounding（重要）

子代理 12 条 `UNVERIFIED` 断言逐条开源码核实，**1 条证伪**：
「未知模型静默落默认价」—— 我方 `nt_act/resource_budget.rs:330` 早已 `return None`。
按 R-SCAN-1 **未接线**（本仓此处本就正确）。

### 3.4 落账

`repos.csv` 541→624、`trendshift-boards.csv` 437→602；
`ABSORPTION-TRENDSHIFT-2026-10-09.md`。
⛔ 自查修正 7 条：`NO-LICENSE` → `LICENSE-UNVERIFIED-API-RATELIMIT`（是**没查到**不是**没有**）。

## 4. 本窗口的改动文件（提交时只提这些）

```
.github/workflows/nt-audit.yml
crates/neotrix-neobot/src/nt_agent.rs
crates/nt-core-capability-tree/src/dispatch.rs
crates/nt-core-capability-tree/src/spine.rs
neotrix-core/src/bin/nt_crystal_serve.rs
neotrix-core/src/l1_action/nt_act/nt_act_trade/tree_dispatch.rs
neotrix-core/src/l1_action/nt_infra_integration.rs
neotrix-core/src/l1_action/nt_infra_scatter_gather.rs
neotrix-core/src/l2_perception/nt_web_perception/fetcher.rs
neotrix-core/src/l5_cognition/nt_core_model_gateway.rs
neotrix-core/src/l5_cognition/nt_mind/nt_mind/infrastructure/code_graph.rs
neotrix-core/src/skill_loader.rs
neotrix-core/src/l2_perception/nt_code_graph.rs          (消费者补齐:AbsenceProof/SymbolLookup)
neotrix-core/src/l5_cognition/nt_core_search_miss.rs     (消费者: classify_code_search)
scripts/check-table-oracle.sh              (新增)
scripts/table-oracle-baseline.txt          (新增)
docs/architecture/ABSORPTION-TRENDSHIFT-2026-10-09.md      (新增)
docs/architecture/CAPABILITY-SOURCE-OF-TRUTH-TODO-2026-10-09.md
docs/architecture/absorption-sources/repos.csv
docs/architecture/absorption-sources/trendshift-boards.csv
docs/sessions/2026-10/handoff-trendshift-absorb-2026-10-09.md          (新增)
```

⛔ **他窗改动，勿一起提交**：`crates/nt-core-capability-tree/src/evolution.rs`、
`neotrix-core/src/l5_cognition/mod.rs`、`nt_core_gate/nt_judge.rs`、`kb_search.rs`、
`nt_act_trade/mod.rs`、`apps/neobot-desktop/**`、`scripts/ops/*`、
`neotrix-core/Cargo.toml`、`entry/headless.rs`、`.neotrix/*.json`、`CODE-TOPOLOGY.md`、
`ABSORPTION-EXTERNAL-2026-09-27.md`，以及 `neotrix-core/src/bin/nt_source_score.rs`。

⛔ 提交必须 `git commit --only <上表文件...>`（共享 index 下暂存区核对与提交不原子）。

## 5. ⛔ 接手第一件事（两条，按优先级）

### 5.1 待他窗 `nt_crystal_core/plugins/` 搬迁落定后修路径（阻塞全树回归）

他窗 2026-10-09 21:54 把 38 个文件搬进 `nt_crystal_core/plugins/`（路径深度 +1），
导致两处相对路径失效：

| 位置 | 现状 | 应为 |
|---|---|---|
| `nt_crystal_core/plugins/nt_jev_calibration.rs:484` | `include_str!("../../../../models/training/jev_platts.json")` → 落到 `neotrix-core/models/...`（不存在） | **5 层** `../../../../../models/...` |
| `nt_crystal_core/plugins/modules/mod.rs:16` | `super::super::super::consciousness` | 层数 +1 |

实测：4 层 ⇒ `neotrix-core/models/…` 不存在；5 层 ⇒ 仓库根 `models/…` **存在**。
⚠️ `models/` 是 **gitignored**（`.gitignore:41,47`）⇒ git 保护不到，别删。

修完复跑：
```sh
cargo test -p neotrix --lib        # 期望 13853 passed（13843 + 本次 10）
cargo test -p neotrix-neobot --lib # 期望 687 passed
```

### 5.2 待他窗 `.neotrix/capability_registry.json` 落定后复核

`nt_core_capability_tree --lib` 有 1 条失败（`requires` 29 条不可解析），
⛔ **非本会话回归**（`cli.rs` 的 `git diff` 为空，`dispatch.rs` 里 `requires` 出现 0 次）。
根因：他窗改写的 gitignored registry 里 `requires` 写了树外 id。
处置（测试自己给的建议）：树外依赖改写进 `external_requires`。

### 5.3 本会话已验证通过的（无需重做）

| 项 | 结果 |
|---|---|
| `cargo test -p neotrix --lib`（他窗重构前） | **13843 passed / 0 failed** |
| 本次新增 10 条测试 | `code_search_classification` 5 绿、`absence_proof` 5 绿，**2 次变异自证能红** |
| `cargo test -p neotrix-neobot --lib` | **687 passed / 0 failed** |
| `cargo test -p nt_core_capability_tree --lib` | 112 passed（+1 条他窗所致） |
| `check-table-oracle.sh` | RC=0，且已证明能红（3/3 植入） |
| 锁审计 / 层依赖门 | 0 处 / PASS 12 known |

## 6. 吸收完成度（2026-10-09 收尾）

### ✅ 已完成深度分析并落账：全部 15 仓

| 产物 | 组 | 仓数 | 接线 |
|---|---|---|---|
| `absorption-2026-09-…-ts-G1.md` … `-ts-G4.md` `-ts-H1.md` | G1–G4/H1 | 22 | scatter_gather 并行门 / Provider 三态 / fetcher 能力门 |
| `absorption-2026-10-09-UA.md` | UA | 1 | `ChangeLevel` 三档分级 → `nt_mind/…/code_graph.rs` |
| `absorption-2026-10-09-ts-H2.md` (1977 行) | H2 | 4 | `SkillEntry.requirements` + `meets_requirements()` |
| `absorption-2026-10-09-ts-H3.md` (1070 行) | H3 | 5 | 无（仅设计） |
| `absorption-2026-10-09-ts-H4.md` (620 行) | H4-rutis | 1 | 无（仅设计） |
| `absorption-2026-10-09-ts-H4b.md` | H4b | 4 | 同 H2 |

登记表 `repos.csv` 624 行，14 行已补 `#analyzed` + `#artifact:` + 判定标记。

### ⭐ 会话末补齐消费者（「已建成但无消费者」是四份取证的一致结论）

`nt_code_graph.rs` 原为**全仓零消费者**。会话末补上，且顺带落地了
Understand-Anything 那条先前因「无挂载点」而搁置的「缺失需举证」：

- `nt_code_graph.rs`：`AbsenceProof::Inconclusive`（**恒**不可证，刻意不给
  `Exhaustive` 出口）+ `SymbolLookup::{Found{truncated}, NotIndexed{proof}}`
  ⇒ 消除旧 `callers()` 的二义性（「无调用者」与「符号不存在」返回同形空 vec）
- `nt_core_search_miss.rs`：**消费方** `classify_code_search()` —
  ⛔ 缺席**不可证**时**不得**记 `MissReason::Gap`（`Gap` 的下游语义是
  「该接入这个能力」⇒ 假缺席 = 错误投入的直通车）
- 测试 10 条 + 2 次变异（不可证记 Gap / 自称穷尽）**均能红**

### ⭐ 四组独立取证指向同一结论

H2 / H3 / H4b 三个子代理 + 主 agent 自做 Understand-Anything，**独立得出同一句话**：

> **当前瓶颈是「已建成但无消费者」，不是「缺机制」。**

- H3：3/5 源交付了**无读者的指标**（`tool_stats`/`skill_stats` 写而不读）
- UA：`l2/nt_code_graph.rs` **全仓零消费者**
- H4b：`license` 字段存在但 17 个 skill 全空；`triggers` 仅 4/17

⇒ 15 个仓里**真正可直接接线的只有 2 条**（`ChangeLevel` 三档、`requirements` 前置条件）。
其余全部卡在没有挂载点 —— 强接只会制造新的零读点（本仓反复治的病）。

### ⛔ 登记表 schema 缺陷（如实记账，勿当它不存在）

`repos.csv` 表头只有 5 列 `repo,source,stars,language,boards`，
但**第 5 列 `boards` 实际承载的是许可/判定标记**。
⛔ 该滥用**先于本会话存在**（`TencentCloud/Octop` 行即如此），
非我引入，但本会话沿用了它以免破坏既有解析。
⇒ 若要修，须先确认无下游依赖该列语义。

## 7. 阻塞点

- **本会话自身无阻塞。**
- ⛔ 外部阻塞两处，均为**他窗在制品**，本会话按并发公约**未接手**：
  ① `nt_crystal_core/plugins/` 搬迁（38 文件）导致两处相对路径失效；
  ② gitignored `.neotrix/capability_registry.json` 含 29 条树外 `requires`。
- 子代理派发曾两次网络故障（证书错误 + 连接重置）；主 agent 直接分析可绕过。

## 8. 收工自查

- [x] `nt_worktree_gate.sh check` → RC=0。本窗口**未开 worktree**。
      ⚠️ 门另报：2 个 worktree（`merge-b` / `wire`）未提交改动不在任何提交里
      ⇒ 若要删必须先 patch 兜底；`target` 累计 4777M 可零风险 `clean`。
- [x] 未提交改动去向：§4 逐个列出，均为本窗口产出，可独立提交；
      他窗改动已在 §4 显式标注「勿一起提交」。
- [x] 批次记录 + 本 handoff 已落盘并重读确认。
- [x] **经验已回写** `skills/external-absorption/SKILL.md`（新增 7 条启发式，
      全部来自本会话实证：门必须先证明能红 / 子代理说「你缺 X」须开码核实 /
      API 限流≠无许可 / bash 3.2 三坑 / 并发回归不可信 / 判「缺失」先验读取路径 /
      子代理未接线项多半没挂载点）—— 经验不滞后于实现（R-P79 延伸）。
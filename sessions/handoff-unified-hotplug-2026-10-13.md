# Handoff — 统一热插拔收尾（2026-10-13 本窗）

- 窗口：主工作树（muse-spark）· 分支 `feat/multi-agent-absorb-2026-10-08`
- 上手：交接 prompt（44218e614 已提交 + 4 文件待验证提交）· 按"重排后 R1→R6"执行
- 结论：**验证做完、文档做完、提交没做（BLOCKED，有证据）**。冒烟是本窗唯一新增的硬证据。

## 1. 本窗实测（命令皆有出处，只写结果）

| # | 动作 | 结果 |
|---|---|---|
| R1 | `cargo build -p neotrix --bin nt-crystal-serve` | EXIT 0（1m40s；12 warnings 皆他处，4 文件 0 警告） |
| R1 | 端到端冒烟（hermetic config，`token=smoke`，与本机真密钥隔离） | 全绿：caps 含 `plugin::echo` + dispatchable + plugin_endpoints → invoke `ok:true executed:true` → unregister 后空 → reload 后恢复。**接线真通第一份证据** |
| R2 | 4 文件归属 | diff 内容与交接描述逐字相符；提交前复检静默（最活跃 21min+）；`nt_capability_hub.rs`（已提交文件）的提交后改动归他窗，排除；`Cargo.lock` +8（`sha1_smol`）来源不明，排除 |
| R3 | `cargo test -p nt_core_capability_tree` | 133 passed（127+3+3）/ 0 failed（交接写 125，实测 127，差值如实记） |
| R3 | neobot 定向（`nt_core::` / `nt_http_engine`） | BLOCKED：`nt_agent.rs:2860/2875` E0425（`dsh_api_base` 不存在，测试码引用幻影函数；rg 全仓无定义；文件他窗脏，不碰） |
| R3 | `cargo check -p neotrix-neobot --lib` | BLOCKED：`cli.rs` E0592（`parse_constellation` 重复定义；他窗当时正在写，mtime 13s，+83 行 MatureCandidates；不碰） |
| R4 | ADR + systems 登记 + README 索引 | 完成：`ADR-HUB-UNIFIED-HOTPLUG-2026-10-13.md`（新）+ `plugin_spine_adapter` 条目（门 0 findings）+ README 挂载 |
| R4 | `capability_inventory_gate.py` | FAIL（EXIT 1）**归因 pre-existing**：判据④ requires 不可解析 ×29（memory.kv_store/act.orchestrator…），我的条目 0 findings，体系数 19（18+1 被计数接受） |
| R5 | 提交 | **CANCELLED**，见 §2 |
| R6 | worktree gate | EXIT 0；3 worktree 干净无活动（皆非本窗）；主树 125 未提交（他窗为主） |

## 2. 提交为什么停（双重证据，缺一即停，两条全中）

1. **`44218e614` 自带红**：同提交的 `nt_capability_hub.rs` 含 13 处 `nt_core_capability_tree::hub::`
   引用，但 `hub.rs` 不存在（模块 only `nt_hub`，`nt_hub.rs` 亦生于同提交；双边 `lib.rs` 无别名）。
   ⇒ 提交态编不过；工作树能编全靠他窗未提交的 sed 修复。4 文件现在落地，CI 在干净检出上是红的。
   交接称"check/test 全绿"与提交内容对不上（B10.4 级记录-事实 gap，已当面记入 ADR §6）。
2. **修它的文件是他窗的**：`nt_capability_hub.rs` + `cli.rs` + `nt_agent.rs` 全在他窗手里；
   把 sed 残留/修复搭进我的提交 = 夹带（禁令级）。且 `nt_http_engine.rs` 等 4 文件提交后仍会被红树连累归因。

⇒ 解锁条件（任一）：他窗提交改名修复且树绿 → 我提交 4 文件；或两窗协调一个联合修复提交（我不经手他窗文件）。

## 3. 未做（诚实清单）

- 全量 `cargo test -p neotrix --lib`：两次被中止（本窗 1 次）+ 脏树 118 项 ⇒ 未跑，不补数字。
- `check-feature-gates.sh --quick`、`check-truth-surface.sh`、`check-doc-drift.sh`、
  `cargo check --all-targets`：脏树下结论不可信 ⇒ 未跑（truth-surface 交接自己也承认本地红≠CI红）。
- 交接方"变异 14/14"：无本窗复跑（探针禁留工作树；且当前 lib-test profile 编不过，他窗原因）。
- Office（genoffice）重接：未做（P-未决原样转交）。
- `nt_http_engine` 插件并表断言：未补（mock store 成本，交接原话转交）。

## 4. 本窗新增文件（未提交，归属本窗）

- `docs/architecture/ADR-HUB-UNIFIED-HOTPLUG-2026-10-13.md`（新）
- `docs/architecture/README.md`（+1 行索引）
- `config/capability_systems.toml`（+1 条目，门 0 findings）
- `notes/p0-impl-draft.md`（他任务草稿，notes/ gitignored）
- `/tmp` 冒烟副产物：`h1-*.log`、`ntplug/`（收工清理见 §5）

## 5. 接手步骤

1. `ps` 确认槽空 → 看他窗是否已提交 hub 改名修复（`git log --oneline -3 -- crates/neotrix-neobot/src/nt_capability_hub.rs`）。
2. 若树绿：重跑 R2 静默门 → 提交 4 文件（显式路径 + `--only` + `show --name-only` 自查）→ 本 handoff 归档。
3. 若仍红：继续等，不碰他窗文件；P0（approval/patch）与本任务无关，可并行推进（文件不重叠）。
4. 清理：`rm -rf /tmp/ntplug /tmp/h1-*.log`（本窗未清，留给接手者复核后再清）。

## 8. 收工自查

- worktree：本窗未新建 ⇒ 无需 prune ✅
- 未提交去向：§4 四项留工作树（ADR+2 编辑是交接任务产物；p0 草稿是他任务）；他窗 120+ 项未碰 ✅
- 门：bin 构建 0 ✅ / 冒烟全绿 ✅ / capability-tree 133 ✅ / inventory 门 FAIL 已归因 ✅ / worktree gate 0 ✅
- 自记纪律：R-GRAN-2（`hub` 不存在用双边 `git show` 证实，非推断）；L11（门退出码永不接管道，`GATE_EXIT` 取自 `echo $?` 紧随）；记录-事实 gap 当场写入 ADR §6 而非只记 handoff。

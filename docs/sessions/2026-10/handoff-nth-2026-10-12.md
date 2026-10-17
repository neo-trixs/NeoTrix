# Handoff — NTH 架构四阶段落地（收尾窗口）

## 1. 会话标识

- 窗口：opencode 主开发代理会话（NTH 收尾窗口，续接 `handoff` 快照「NTH Phase 2 进行中」）
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 交接时间：2026-10-12 08:45 CST（最终；初稿 08:05 后续有提交与干净检出验证）

## 2. 目标（一句话）

按既定 10 项 todo 依次完成 NTH 架构剩余实施：修阻塞编译错误 → 权威证据缓冲与 loop 接线 →
装配审计补齐 ChannelAudit 与生产接线 → core 侧 evidence_ledger 拉取登记 → 双库验证与收工。

## 3. 已完成

- [ ] **阻塞修复**: 3 处 `ToolOutcome` 缺 `authority` 字段 —— `nt_agent.rs`（plugin 臂走 `.into()`、
      qwen 臂、`execute_read_image` 臂补诚实默认 `Undeclared`，注释写明由脊柱覆盖）
- [ ] **Phase 4a**: 新建 `crates/neotrix-neobot/src/nt_tool_evidence.rs` —— 有界环形缓冲
      （`CAPACITY=256`，溢出丢最旧，drain 语义 `take_recent`，锁中毒只 `log::warn` 不断轮），7 测试含变异 2
- [ ] **Phase 4a 接线**: `nt_agent.rs:914` loop 调 `record_tool_evidence`（`nt_agent.rs:1480`，Ok 臂取
      `ToolOutcome.authority` / Err 臂 `DispatchSpine::annotate_only` 补查权威表）；
      dry-run 与被拒调用**不记录**（没执行 ≠ 观察）；`nt_agent.rs` 新增 2 测试
- [ ] **Phase 3 补齐**: `nt_assembly_audit.rs` 新增 `ChannelAudit`（store 启用行 vs
      `nt_channel_serve::registry()`，store 读失败 fail-closed）+ `AssemblyAudit::run(store, data_dir)`
      签名改造 + `is_complete`/`summary` 纳入 channels 维度；测试 7→11（含变异 3）
- [ ] **Phase 3 生产接线 (R-P79)**: `bin/neobot.rs:1001` `cmd_run` 启动期四维缺口报告
      （与既有 `init_and_audit` 同律：打日志、不杀 run）
- [ ] **Phase 4b pull 模型**: `evidence_ledger/mod.rs:949` 新增 `entries()` 只读访问器；
      `experience_tree/mod.rs:559` `tool_evidence_grade` 权威格映射 + `:620` 会话结束
      `take_recent()` 拉取登记（`Undeclared → (Unknown, Inferred)` 唯一收窄）；1 集成测试覆盖
      基线/映射/drain
- [ ] **文档**: `docs/architecture/NTH-ARCHITECTURE-2026-10-11.md` 新增 §3.5 实施状态与勘误
      （E1 依赖方向 / E2 字段落点 / E3 接线点 / E4 刻意不做）+ §5 追加 policy-hook 行 + 门记录段
- [ ] **门（主工作树快照 08:04）**: neobot lib **773/0**、core lib **13267/0**（38 ignored）、
      `nt_lock_audit.py` core 与 neotrix-neobot/src 双路径 **0 可疑（真退出码 0）**、
      `check-layer-deps.sh --strict` **PASS**、`cargo check --all-targets` 双 crate 无 error
- [ ] **提交（用户指示「执行建议」后，`--only` 三批中前两批）**:
      ① `bdc44c817` 修 `f4bfa1444` 断链 —— 入库 `nt_assembly_audit.rs`+`nt_tool_evidence.rs`+lib 导出+spine import 修复（4 文件 +801/-2）
      ② `06a91ef63` core —— ManifestBinding 全量 + `entries()` + pull 模型（2 文件 +531/-1）
      每批后 `git log -S` 归属自查通过（`ChannelAudit`/`ManifestBinding` 均落本批）
- [ ] **干净检出验证（权威数字，`.worktrees/nth-verify-1012` @ `06a91ef63`，已 prune 收掉）**:
      `cargo check --all-targets -p neotrix-neobot` **RC=0**（断链修复实证）·
      neobot lib **771/0/1 ignored** · core lib **13259/0/38 ignored**（RC 均 0）
      —— 差值甄别：773−771=**2**（本窗 nt_agent 权威证据测试未提交）·
      13267−13259=**8**（他窗 rsi_exam 未提交测试，08:04 快照时 8 条、现 diff 已 12 条，他仍在加）
- [ ] **上一段遗留**: `nt_plugins.rs::collect_unrecognized` 误把 `properties` 属性名当未知关键词
      （`audit_does_not_flag_fully_supported_schema` 红）已修 —— 该修复已随 `ac97fdc8e` 入库

## 4. 正在改的文件（关键！逐个列）

| 文件完整路径 | 改到什么程度 | 去向 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_tool_evidence.rs` | 完成 | ✅ 已提交 `bdc44c817` |
| `crates/neotrix-neobot/src/nt_assembly_audit.rs` | 完成 | ✅ 已提交 `bdc44c817` |
| `crates/neotrix-neobot/src/lib.rs` | 模块/导出注册 | ✅ 已提交 `bdc44c817` |
| `crates/neotrix-neobot/src/nt_dispatch_spine.rs` | 去 unused import | ✅ 已提交 `bdc44c817` |
| `neotrix-core/src/l4_emotion/nt_memory/evidence_ledger/mod.rs` | ManifestBinding（上窗）+ `entries()` | ✅ 已提交 `06a91ef63` |
| `neotrix-core/.../experience_tree/mod.rs` | pull 模型 + 映射 + 测试 | ✅ 已提交 `06a91ef63` |
| `crates/neotrix-neobot/src/bin/neobot.rs` | cmd_run 装配审计接线 | ✅ 已入库 —— 但被**他窗 `f4bfa1444` 扫入**（L9 实录，非本窗提交） |
| `crates/neotrix-neobot/src/nt_agent.rs` | authority 字段+loop 接线+2 测试（本线 +104/-1）+ 他窗装载契约 doc —— 文件已定格 | ✅ 已入库 —— 被**他窗 `4aeb464d3` 整文件扫入**（L9 第三次；本线内容完好，`record_tool_evidence`/2 测试 HEAD 实测在） |
| `docs/architecture/NTH-ARCHITECTURE-2026-10-11.md` | 设计+§3.5 勘误 | ☑ 随本交接文档入批 3 |

**非本窗产物、本窗未动（他窗并行活跃）**：`entry/dialog.rs`、`l1_action/nt_capability_bridge.rs`、
`mind_modules/other/rsi_exam.rs`（08:24 仍在编辑）、`nt_mind_background_loop/handlers_maintenance.rs`、
`bin/experience/exp_absorb.rs`、`nt_channel_dispatch.rs`、`nt_channel_serve.rs`、`nt_core.rs`、
`nt_routine.rs`、`scripts/ops/check_tool_entrypoints.py` + untracked 的
`LaurentMazare-ocaml-torch/`、`huggingface-transformers/`、`langchain-ai-langchain/`、
`sonos-tract/`、`main.go`、他的 `docs/sessions/2026-10/handoff-rsi-rea-cycle-2026-10-12.md`。

## 5. 下一步（按优先级排序）

1. ~~`nt_agent.rs` 归属裁决~~ **已自行闭合（L9 第三次）**：批 3 提交前他窗落
   `4aeb464d3`（08:32），把混合中的 `nt_agent.rs` 整文件扫入 —— 本线 `record_tool_evidence`、
   authority 字段、2 测试**全部在 HEAD**（`git log -S 'record_tool_evidence' → 4aeb464d3` +
   `HEAD 含 2 测试` 实测）。归属记录：本线内容在**他的 hash 下**，patch 中 08:14 快照
   仅作历史对账，无需重放。**教训留档：他窗正在编辑的文件，等他提交即自然闭合，不要抢提。**
2. （可选，NTH 剩余面）桌面壳/`nt_channel_serve` 等其它入口同样接 `AssemblyAudit`；`contract_gap`
   从 `DispatchOutcome` 落账（目前只记录不持久化）。
3. ~~提交决定权~~ **已完成**：批 1 `bdc44c817`、批 2 `06a91ef63`、批 3（本交接+NTH 文档）
   （用户指示「执行建议」）。~~干净检出复核~~ **已完成**（见 §3，权威数字锚定 `06a91ef63`：
   13259/771；其后他窗又落 `4aeb464d3`/`f1815d66e`，**新 HEAD 的数字由他窗自证**，本窗不代答）。

## 6. 阻塞点

- 无。原 §5.1 的 nt_agent 归属问题已被他窗 `4aeb464d3` 扫入自然闭合。

## 7. 给接手会话的话

- 恢复命令：先读本文件，再 `git status --short` / `git diff --stat` 核对；测试基线用**干净检出权威值**
  `cargo test -p neotrix-neobot --lib`（**771**/0）+ `cargo test -p neotrix --lib`（**13259**/0，
  编译 ~2.5min）；主工作树快照 773/13267 含双窗未提交改动，仅作参考。
- 禁止事项：⛔ 不要动他窗文件（§4 列表，活跃中）；⛔ 不要「修」`rsi_exam.rs` 的编译错（曾现中间态错，他窗已自修）；
  ⛔ 改 `.rs` 后锁审计须带路径跑：`python3 scripts/ops/nt_lock_audit.py`（默认只扫 `neotrix-core/src`）**且不接管道**（L11）。
- **L9 实录（本窗三次镜像）**：① 前段成果被他窗 `a23618de8`/`ac97fdc8e` 扫入；② 本窗 `bin/neobot.rs`
  的 cmd_run 接线被他窗 `f4bfa1444` 扫入 —— 且该提交把 `pub mod nt_assembly_audit;` 带进 lib 却带不走
  untracked 模块文件 ⇒ **HEAD 断链**，由本窗 `bdc44c817` 修复；③ 混合编辑中的 `nt_agent.rs`
  （本线权威传播 + 他窗装载契约 doc）被他窗 `4aeb464d3` 整文件扫入（本线内容完好）。
  任何提交后必 `git log -S '<标识符>'` 自查归属；`--only` 挡不住别人把**你**扫进**他**的 commit。
- 风险提示：`evidence_ledger` 的 +399 是上窗 ManifestBinding 全量（已随 `06a91ef63` 入库，
  别再当未提交重复造）；patch 兜底的 nt_agent hunk 是 08:14 快照，与当前混合工作树做
  `--reverse --check` 会失败 —— **属预期**，不是 patch 损坏。

## 8. 收工自查（必填）

### 8.1 worktree 去向

- `sh scripts/ops/nt_worktree_gate.sh check` 输出（**收工终跑 08:5x**，exit 0）：

```
[worktree-gate] repo=/Users/neo/Downloads/neotrix mode=check
路径 | HEAD | 分支 | 脏 | 体积 | target | 近3h活动
.worktrees/evo      | d524e2786 | HEAD | 0 | 83M | 0M | no
.worktrees/merge-b   | a15fe15cf | HEAD | 0 | 66M | 0M | no
.worktrees/nt-v2     | 6b57fe08b | HEAD | 0 | 81M | 0M | no
[worktree-gate] ℹ️ 主树：12 处未提交 | target 5236M（只报告，不影响退出码）
[worktree-gate] worktree=3 个 | 合计 230M | 带未提交改动: 0 个 | 近3h有改动: 0 个
```

（12 处 = 他窗 core 4 M + 8 untracked —— 后者含本窗批 3 的两份文档、他窗 5 个外来
clone/main.go、他窗交接 1 份。终跑时本窗 `nt_agent.rs` 已被他窗 `4aeb464d3` 扫入，不再计入。）

- 本会话**新建**的 worktree：`.worktrees/nth-verify-1012`（干净检出验证用 @ `06a91ef63`）
  —— 已走 `nt_worktree_gate.sh prune --force` 收掉（双闸通过：干净 + HEAD 含于分支；
  `WORKTREE_GONE` 实测），未手删。他窗 3 个（evo/merge-b/nt-v2）因 HEAD 未含于分支被脚本正确跳过，未动。

### 8.2 未提交改动的去向

**本窗产物去向（提交两批 + patch + 批 3）**：

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_assembly_audit.rs` | 新：四维装配审计 | ☑ `bdc44c817` |
| `crates/neotrix-neobot/src/nt_tool_evidence.rs` | 新：权威证据缓冲 | ☑ `bdc44c817` |
| `crates/neotrix-neobot/src/lib.rs` | 模块/导出注册 | ☑ `bdc44c817` |
| `crates/neotrix-neobot/src/nt_dispatch_spine.rs` | 去 unused import | ☑ `bdc44c817` |
| `neotrix-core/.../evidence_ledger/mod.rs` | ManifestBinding（上窗）+ `entries()` | ☑ `06a91ef63` |
| `neotrix-core/.../experience_tree/mod.rs` | pull 模型 + 测试 | ☑ `06a91ef63` |
| `crates/neotrix-neobot/src/bin/neobot.rs` | cmd_run 装配审计接线 | ☑ 已入库（**他窗 `f4bfa1444` 扫入**，L9） |
| `crates/neotrix-neobot/src/nt_agent.rs` | authority + loop 接线 + 2 测试 + 他窗装载契约 doc（混合定格） | ✅ 已入库（**他窗 `4aeb464d3` 扫入**，L9 第三次；`git log -S 'record_tool_evidence'` 归属实证） |
| `docs/architecture/NTH-ARCHITECTURE-2026-10-11.md` | 设计+§3.5 勘误 | ☑ 随本交接入批 3 |
| `docs/sessions/2026-10/handoff-nth-2026-10-12.md` | 本交接（§8 必填已全填） | ☑ 批 3 自身 |
| `.neotrix/patches/2026-10-12-nth-architecture.patch`（2183 行） | 上表快照 | 磁盘兜底（`.neotrix/patches/` 在 `.gitignore:100`，**不入库**）；08:16 reverse-check OK，nt_agent 部分因他窗后续编辑现已预期失效（§7） |

**他窗产物（本窗不动、不代答去向）**：`entry/dialog.rs`、`l1_action/nt_capability_bridge.rs`、
`mind_modules/other/rsi_exam.rs`、`nt_mind_background_loop/handlers_maintenance.rs`、
`bin/experience/exp_absorb.rs`、`nt_channel_dispatch.rs`、`nt_channel_serve.rs`、`nt_core.rs`、
`nt_routine.rs`（均 M）+ untracked 五个外来目录/文件 + `check_tool_entrypoints.py` +
他的 `handoff-rsi-rea-cycle-2026-10-12.md` —— 归属见 §4，去向由该窗自答。

### 8.3 门状态

- `sh scripts/ops/nt_worktree_gate.sh check` exit code：**0**；`prune --force` exit **0**（本窗验证
  worktree 已收，他窗 3 个正确跳过）；`nt_mem_gate.sh`：**OPEN**（RC=0）后才起构建
- 提交前是否跑过 `cargo xl` / `cargo check -p neotrix --lib`：☑ 是（主树 08:04：**13267/0**、**773/0**）
- **干净检出权威值（`06a91ef63` @ nth-verify-1012，收工前复跑）**：
  `cargo check --all-targets -p neotrix-neobot` **RC=0** · neobot lib **771 passed / 0 failed / 1 ignored** ·
  core lib **13259 passed / 0 failed / 38 ignored** —— 两 RC 均 0；差值甄别见 §3（+2/+8 全部归因他窗与
  本窗未提交项，非失败）
- 其余门：`nt_lock_audit.py` 双路径 0 可疑（真退出码 0）、`check-layer-deps.sh --strict` PASS；
  两次提交 pre-commit 命名门均 0 违规
- 若有门红：本轮无门红。曾现 core 编译红 1 条（`rsi_exam.rs` 生命周期）—— 已取证为
  **他窗 WIP 中间态**（mtime 08:01、`M` 标记、非本窗文件），其后复跑已消失，非本会话引入。

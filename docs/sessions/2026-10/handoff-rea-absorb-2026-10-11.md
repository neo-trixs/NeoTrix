# Handoff — morluto/rea 吸收会话（2026-10-11）

## 1. 会话标识

- 窗口：主工作树（openocode/step-5-preview-free agent）
- 分支：`feat/multi-agent-absorb-2026-10-08`（HEAD `b985d7611`）
- 交接时间：2026-10-11

## 2. 目标（一句话）

> 用户给一条裸 URL `https://github.com/morluto/rea`，按 NTS-B10 / `skills/external-absorption/SKILL.md`
> 的 URL-only 熔炼模式把它吸收进 NeoTrix 能力，**且同 session 完成生产接线**（R-P79）。

## 3. 已完成

- [x] **信号初筛 + 零克隆取源**：`morluto/rea`（TypeScript，85,119★ / 18,469 fork，MIT，
      pushed 2026-10-11 当日活跃）。许可双路证实（API + `raw.githubusercontent.com` 主路径）。
- [x] **机制提取**（4 份实现 + 4 份 docs，全部 raw 取得）：权威格（9 值 ProofAuthority 单调表）、
      观察级 + verifier 必须枚举声明、状态格（`out-of-scope > blocked > contradicted >
      unknown > unowned > verified`）、依赖传播、fail-closed 完成度、canonical sha256 digest、
      inline limitations。
- [x] **NeoTrix 侧 grounding（读函数体）**：`l4_emotion/nt_memory/evidence_ledger/mod.rs`
      （活消费者 `nt_mind::experience_tree::SessionEndHook`）、`nt_memory_historian/nt_evidence_credibility.rs`、
      `crates/nt-core-capability-tree/src/epistemic.rs`、`l5_cognition/nt_core_gate/nt_provenance.rs`。
- [x] **吸收落地**（零新建平行模块，全部注入既有 `evidence_ledger`，+1,027 行）：
      `ProofAuthority` / `EvidenceAuthority` / `EvidenceConfidence` / `Disposition` /
      `VerificationRecord` / `CompletionSummary` 六类型 + `Claim` 七字段 +
      `evaluate_one`/`evaluate_closure`/`completion`/`ledger_digest`/`to_json`。
- [x] **R-P79 生产接线**（`experience_tree/mod.rs`，+147 行）：G3 `SessionEndHook` 改为调用
      纯函数 `build_session_end_ledger`，账本以 `evidence_ledger` 块内联进
      `~/.neotrix/pending-absorb.json`；fail-closed 结论恒为未闭合并 `log::warn!` 留痕。
      修复原注释自述缺陷「SessionLedger 从未被序列化」。
- [x] **消费方兼容性实证**（非推断）：`bin/experience/exp_absorb.rs:138-207` `cmd_absorb` 用
      `serde_json::Value` 按键取值、无 `deny_unknown_fields` ⇒ 新增顶层键安全。
- [x] **验证**：`cargo check -p neotrix --lib` RC=0；`cargo test -p neotrix --lib` **13,250 passed /
      0 failed / 38 ignored**；模块单测 21 passed；`experience_tree` 29 passed；
      `nt_lock_audit.py` **可疑 0 处**（改 `.rs` 后重跑）。
- [x] **变异测试**（门先证明自己能红）：3 处植入全部见红后还原（A `NativeAbi=>true` 1 failed；
      B `complete=true` 4 failed；C `counts_as_verified` 放宽 8 failed），还原后复跑 21/21 绿。
- [x] **落账**：`docs/architecture/ABSORPTION-REA-2026-10-11.md`（代码注释已引用，防 deadlink）
      + `notes/absorption-rea-2026-10-11.md`（取证实录 + §5 未接线项理由）。

## 4. 正在改的文件（关键！逐个列）

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| `neotrix-core/src/l4_emotion/nt_memory/evidence_ledger/mod.rs` | 吸收完成，编译 + 21 单测 + 变异测试全绿 | ✅ 可独立提交 |
| `neotrix-core/src/l5_cognition/nt_mind/nt_mind/experience_tree/mod.rs` | G3 接线完成，29 单测全绿 | ✅ 可独立提交 |
| `docs/architecture/ABSORPTION-REA-2026-10-11.md` | 新增吸收记录（untracked） | ✅ 随同上 |
| `notes/absorption-rea-2026-10-11.md` | 取证实录（notes/ 被 gitignore，只在磁盘） | ➖ 不入库 |

⚠️ **本会话只碰上述 4 个文件。** 主树另有两个改动**不是本会话的**：
`crates/neotrix-neobot/src/nt_store/nt_store_messages.rs`（M）与根目录 5 个
KnowledgeMiner clone 产物（`langchain-ai-langchain/`、`sonos-tract/`、`huggingface-transformers/`、
`LaurentMazare-ocaml-torch/`、`main.go`）—— 属他窗，**未动、未提交、未删**。

## 5. 下一步（按优先级排序）

1. **提交**：用户已在交接后明确要求提交 ⇒ 已执行（`0a3e80678`）。
   `git add` 本会话 4 个入库文件（2 .rs + 吸收记录 + 本 handoff）→ `git commit --only` 同 4 个路径
   （AGENTS.md：共享 index 下禁 `-A`）。提交后 `git log -S` 自查归属通过：
   `ProofAuthority`/`build_session_end_ledger` 只落本提交；他窗文件（`nt_store_messages.rs`、
   clone 目录）未被扫入。命名门 0 违规。
2. 他窗 clone 产物（`*.go`/5 个 clone 目录）归属由他窗处理，**不要**代删。
3. 可选：`Epistemic` 与 `evidence_ledger` 的 limitations 面是否要收敛成同一 abstention 类型
   ——本会话**故意降级**（避免第三个平行类型），见吸收记录 §4。

## 6. 阻塞点

- 无（编译/测试/门全绿）。
- 已知非阻塞：`cargo check` 期间他窗进程在仓库根 git clone，导致首次 `cargo test` 输出交错超时；
  重跑（输出落文件、不接管道）后正常。**不是缺陷，是并发。**

## 7. 给接手会话的话

- 恢复命令：读本文件 → `git status --short` → `git diff --stat` 核对 3 个文件。
- 禁止事项：⛔ 不要对 `evidence_ledger` 的三处不变量「简化」：① `accepts_proof` 的格表是 rea 的
  数据不是分支；② `counts_as_verified` 只认 `Verified`；③ `ledger_digest` 的 canonical 化
  **不能**改用 `serde_json::to_string`（本仓 `Cargo.toml:31` 开了 `preserve_order` ⇒ Map 是插入序）。
- 风险提示：无同文件冲突；他窗在写 `crates/neotrix-neobot/src/nt_store/` 与仓库根 clone。

## 8. 收工自查（必填）

### 8.1 worktree 去向

`sh scripts/ops/nt_worktree_gate.sh check` 输出（**实测节选**）：

```
[worktree-gate] ℹ️  **主树**：9 处未提交 | target 5088M（**只报告，不影响退出码**）
[worktree-gate]    ⛔ 主树未提交改动**不在任何提交里**（AGENTS.md §1 收工义务）
[worktree-gate]    提交：git add <显式路径> && git commit --only <同一批>（⛔ 共享 index 下禁 -A）
------------------------------------------------------------
[worktree-gate] worktree=4 个 | 合计 2053M | target 占 1753M
[worktree-gate] 带未提交改动: 0 个 | 近3h有改动: 0 个
[worktree-gate] ♻️  target 累计 1753M ≥ 1024M ⇒ 零风险可回收：sh scripts/ops/nt_worktree_gate.sh clean
```

| worktree | 用途 | 去向 |
|---|---|---|
| （无） | — | **本会话未新建任何 worktree**（全程在主工作区）⇒ 无需 prune |

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `neotrix-core/src/l4_emotion/nt_memory/evidence_ledger/mod.rs` | 吸收 rea 保守闭合语义（+1,027） | ☑ 已提交（`0a3e80678`） |
| `neotrix-core/src/l5_cognition/nt_mind/nt_mind/experience_tree/mod.rs` | G3 生产接线（+147） | ☑ 已提交（`0a3e80678`） |
| `docs/architecture/ABSORPTION-REA-2026-10-11.md` | 吸收记录 | ☑ 已提交（`0a3e80678`） |
| `docs/sessions/2026-10/handoff-rea-absorb-2026-10-11.md` | 本交接 | ☑ 已提交（`0a3e80678`），本轮更新随跟进提交走 |
| `crates/neotrix-neobot/src/nt_store/nt_store_messages.rs` | **非本会话改动** | 他窗负责，本会话未碰 |
| 根目录 5 个 clone 产物 + `main.go` | **非本会话改动** | 他窗 KnowledgeMiner，本会话未碰 |

> 说明：用户在交接后明确要求提交 ⇒ 4 个文件已入 `0a3e80678`（§8.2 表格已更新为事实）；
> 提交后 `git status --porcelain` 只剩他窗 5 个 clone 目录（本会话零残留未提交）。

### 8.3 门状态

- `nt_worktree_gate.sh check` exit code：**3**（实测 `WTG_EXIT=3`，**不是 0** —— 本节首版凭印象写了 0，实测后改正）。
  归因：主树 9 处未提交改动里 **7 项是他窗 WIP**（`crates/neotrix-neobot/src/nt_store/nt_store_messages.rs`
  + 根目录 5 个 KnowledgeMiner clone 产物 + `main.go`），本会话 3 个文件**尚未提交**（§5.1）
  ⇒ 彼时属「他窗 WIP + 本会话待提交」混合态；本会话部分随后已入 `0a3e80678`。
  截止本轮更新：`git status --porcelain` 只剩他窗 5 个 clone 目录 + `main.go`
  （`nt_store_messages.rs` 他窗已自提交 `79555d132`）⇒ 本会话**零残留未提交**。
- `cargo xl`（`cargo test -p neotrix --lib`）：☑ **是**，13,250 passed / 0 failed
- `cargo check -p neotrix --lib`：☑ **是**，RC=0
- `nt_lock_audit.py`（改 `.rs` 后重跑）：☑ **是**，可疑 0 处
- 门红归属：**无本会话引入的编译/测试/锁门红**。唯一异常输出（他窗 clone 导致 cargo 输出交错超时）已在 §6 定为并发噪声，非缺陷；已通过「输出落文件 + 不接管道」复跑证伪。
- ⚠️ 自记纪律：依据 `RUST-STANDARDS.md §17.11` R-GRAN-3「自研判据首版不得采信」——本节首版把 gate 退出码写成 `0`（凭印象），实测为 `3` 后已改正。

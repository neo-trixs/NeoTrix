# Handoff：neocode→neobot 评审熔断融合（2026-10-26）

## 1. 会话标识
- 窗口：s000（当前 tty session）
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 提交：`1d194ea6e`（3 文件，归属门 rc=0）

## 2. 目标（一句话）

把 neocode 侧已落地的 `NtBreaker`（评审熔断）接进 neobot 的审批面 ——
这是「把 neocode 融入 neobot」的第二块融合（第一块是 doom-loop，`56c6abc89`）。

## 3. 已验证

| 证据 | 结果 |
|---|---|
| `cargo test -p neotrix-neobot --lib`（**干净检出** `git worktree add --detach HEAD`） | **1553 passed, 0 failed, 1 ignored** |
| 本窗新增 5 条单测 | ✅ 全过（含 `breaker_item_reaches_the_brief` 的渲染层断言） |
| 变异探针 ①：桶键 `convo` → `finding_id` | ❌ 红（2 条测试 FAILED）⇒ 判据是活的 |
| 变异探针 ②：去掉「批准清零」（`all_rejected` 恒 true） | ❌ 红（`one_approval_resets_streak` FAILED） |
| `cargo build --release -p neotrix-neobot --bin neobot` | ✅ 6.3M |
| `neobot --version` / `init` / `run` | ✅ `0.23.0` / `ok` / `status=done` |
| `nt_lock_audit.py` | ✅ 可疑 0 处 |
| `nt_ui_contract.py --check --strict` | ✅ PASS（未动 UI 面） |
| `nt_absorption_evidence_gate.py --strict` | ✅ 256 份：合规 66 ｜存量豁免 190 ｜**新增违规 0** |
| `check-commit-attribution.sh --commit HEAD` | ✅ declared=3 commit_files=3 undeclared=0 |
| `git log -S 'approval_breaker_items'` | ✅ 落在 `1d194ea6e` |
| `cargo clippy -p neotrix-neobot --lib` | ✅ 本窗两文件 0 warning |

## 4. 落点（3 文件）

| 文件 | 改动 |
|---|---|
| `crates/neotrix-neobot/src/nt_store/nt_store_ledger.rs` | 新增 `approval_decisions_recent(limit)`（按到达序读决议序列）+ `approval_finding_convo(finding_id)`（finding detail 取 convo） |
| `crates/neotrix-neobot/src/nt_attention.rs` | 新增 `AttentionKind::ApprovalBreaker` + `approval_breaker_items(store)`；`brief()` 在 ②③ 之间接线；5 条新单测 |
| `docs/architecture/absorption/ABSORPTION-NEOBOT-NECODE-BREAKER-2026-10-26.md` | 吸收账（含 2 条变异实证表） |

## 5. 踩过的坑（后人省时）

1. **主工作树不可信（第 N 次实证）**：本窗跑全量测试时撞到**他窗 WIP** ——
   `nt_agent.rs` 里 `forced_final_notice_for_loop` 的半成品（先缺函数、
   后 `Some(steps)` 类型错）。3 条失败**全在他窗文件**，与本窗无关。
   ⇒ 取证改用 `git worktree add --detach HEAD` + 拷入本窗两文件，拿到
   **1553 passed / 0 failed** 的干净结果。**主工作树的红不等于你的红。**
2. **`nt_agent.rs` 在 10 分钟内被改过**（`find -mmin -10` 命中）⇒ 按 AGENTS.md
   「同文件不并行改」约定，本窗**没有**去动它（包括不修他窗的类型错）。
3. **`review decide` 没有 deny 语义**（`ReviewDecision` 只有
   Accepted/Stale/NoSuchOption/PanelInvalid/NotPending）⇒ 想用 `review`
   喂 breaker 是走不通的。真正的拒来自 **approvals** 路径
   （`bin/neobot.rs:1717` 与 `desktop-ui/src/main.rs:1461` 都调
   `store.record_approval_decision`）⇒ 我的单测直接喂那两个 store API，
   **覆盖了两个生产入口**。
4. **想跑 e2e 但 echo 引擎不产工具调用** ⇒ `NEOBOT_POLICY=plan` 下也造不出
   Plan finding（没有 plan_draft）。这是 harness 限制不是接线缺口；
   已用「测试直接喂 CLI 同款 store API」补足证据。

## 6. 下一步（接手者）

1. **继续 neocode→neobot 融合**（此前 neobot 对 `nt-neocode-rules` 零引用；
   现已接 2 块）。候选：
   - `nt_neocode_retention`（有界历史留存 cap 1000 + 脏行容错）→ neobot 的
     `nt_compaction` / 消息表裁剪；
   - `nt_neocode_truncate`（中部截断）→ 窄终端与前端呈现面。
2. **他窗 `nt_agent.rs` 的 WIP 需收口**：`forced_final_notice_for_loop` 一族
   （测试 + 调用点）还没提交，且它已让
   `exhaustion_becomes_waiting_with_nudge` 变红（新的强制收束提示改了
   nudge 文案/时机）。接手前先跑全量看那 3 条是否仍红。
3. 每块融合照本窗同法：干净检出取证 + 变异探针 + 吸收引文门 + 归属门。

## 7. 阻塞点

无。本窗全部门绿；他窗 WIP 只影响**主工作树**的全量测试，不影响本窗结论
（已用干净检出绕开）。

## 8. 收工自查

- worktree：本窗临时建的 `/tmp/nt-verify-breaker2` 已 `git worktree remove` 收掉
  （`git worktree list` 只剩主工作树）。
- 未动 `TODO.yml`，无台账生存检查需求。
- 提交走 `nt_commit_safe.sh --declared`（临时索引），共享 index 未被扰动。
- 未向 GitHub 推送任何源码（硬规）。

# Handoff：neocode→neobot doom-loop 融合（2026-10-26）

## 1. 会话标识
- 窗口：s000（当前 tty session）
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 提交：`56c6abc89`（3 文件，归属门 rc=0）

## 2. 目标（一句话）

审计 neobot、把 neocode 融进去：本窗做的是**第一块真融合**——把 neocode 侧已落地的
OpenCode `doom_loop` 检测接进 neobot 的 agent loop 主执行面。

## 3. 已验证

| 证据 | 结果 |
|---|---|
| `cargo test -p neotrix-neobot --lib` | **1548 passed, 1 ignored**（基线 1547 passed；新增 1 条 doom 单测） |
| `cargo test -p nt-neocode-rules --lib` | 518 passed |
| `cargo build --release -p neotrix-neobot --bin neobot` | ✅ 6.3M 二进制 |
| `neobot --version` / `doctor` | ✅ `neobot 0.23.0` / `ok` |
| `neobot init` → `run` → `task list` / `ledger` / `facts engines` | ✅ `status=done`，任务落库，engine 归因 `echo` 1 轮 |
| `nt_lock_audit.py` | ✅ 可疑 0 处 |
| `nt_ui_contract.py --check --strict` | ✅ PASS（未动 UI 面，持平） |
| `nt_absorption_evidence_gate.py --strict` | ✅ 254 份：合规 64 ｜存量豁免 190 ｜**新增违规 0** |
| `check-commit-attribution.sh --commit HEAD` | ✅ declared=3 commit_files=3 undeclared=0 |
| `git log -S 'DoomWatch::new' -- nt_agent.rs` | ✅ 落在 `56c6abc89` |
| `nt_mem_gate.sh` | ✅ OPEN（avail=402395 > 100000） |

## 4. 落点（3 文件）

| 文件 | 改动 |
|---|---|
| `crates/neotrix-neobot/Cargo.toml` | 新增 `nt-neocode-rules = { workspace = true }`（此前 neobot 对该 crate **零引用**） |
| `crates/neotrix-neobot/src/nt_agent.rs` | `run_loop` 内 `DoomWatch::new()` + 工具派发口 `observe` 短路；触发落 `tool="doom-loop"` 审计 + outbox；新增单测 `doom_loop_trips_on_repeated_identical_call` |
| `docs/architecture/absorption/ABSORPTION-NEOBOT-NECODE-DOOM-LOOP-2026-10-26.md` | 吸收账（引文/落点/取舍三段，过引文门） |

## 5. 踩过的坑（后人省时）

1. **第一版写错语义**：把 doom 触发转成 `PolicyDecision::Ask`。headless 下
   `Enforce`/`Auto` 的 `PolicyMode::executes` 把 `Ask` 当拒 ⇒ 整轮 `Blocked`，
   直接撞红 3 条既有测试（`exhaustion_becomes_waiting_with_nudge` /
   `grade_loop_effects_manual_accept_bypass` / `stop_flag_is_cleared_at_turn_entry`）。
   **正确语义是「只提示不阻断」**——上游 TUI（`nt_tui_app.rs`）的 `DoomWatch`
   本就是纯观测。改回 advisory 后全绿。
2. **审计行 `tool` 列不能写被提醒的工具名**：写了 `bash` 就让「bash 被审计几次」
   多出一条非执行记录 ⇒ `exhaustion` 测试 4≠3。须写合成标签 `doom-loop`
   （与 `CANCELLED_TOOL_STEPS` / `antibody` 同范式）。
3. **吸收引文门的「可核条目」要 file:line 或 URL**：只写文件名（无 `:行号`）
   不算 ⇒ 报「证据段可核条目 2 条 < 下限 3 条」。写落点时带行号。

## 6. 下一步（接手者）

1. **继续 neocode→neobot 融合**（本仓最大结构性缺口，此前 neobot 对
   `nt-neocode-rules` 零引用）。候选（按价值排序）：
   - `NtBreaker`（评审熔断，连 3 拒跳闸）→ neobot `nt_review` 的审批队列出口；
   - `nt_neocode_retention`（有界历史留存，cap 1000 / 脏行容错）→ neobot 的
     `nt_compaction` / 消息表裁剪；
   - `nt_neocode_doom` 之外的 `nt_neocode_truncate`（中部截断）→ 窄终端/前端
     呈现面。
2. **别重造平行模块**：判定都在叶子 crate，neobot 只做接线（NTS-B10）。
3. 每块融合按本窗同法：接完立刻跑 `cargo test -p neotrix-neobot --lib` 对照基线
   （当前基线 **1547 passed, 1 ignored**，见 §3）+ 吸收引文门 + 归属门。

## 7. 阻塞点

无。全部门绿，二进制可跑。

## 8. 收工自查

- worktree：未新建，用主工作树；`nt_worktree_gate.sh check` ✅
  （告示「1 个 worktree 近 3h 有 .rs 改动 ⇒ 可能他窗在用，勿删」——那是
  `/private/tmp/ntprobe-x`，非本窗所建）。
- 上一窗遗留的 `/tmp/neotrix-verify-agentloop-20261026` **已不存在**（已清理）。
- 本窗未动 `TODO.yml`，无台账生存检查需求。
- 提交走 `nt_commit_safe.sh --declared`（临时索引），共享 index 未被扰动。

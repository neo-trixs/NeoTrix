# Handoff — neobot Session Core 执行面接线（2026-10-27）

## 1. 会话标识

- 窗口：neobot-session-core-wiring（接续 neobot-final 窗口）
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 交接时间：2026-10-27 09:24（`date` 现取）
- 本次提交：`518c88601`

## 2. 目标（一句话）

吸收 opencode Session Core 的执行面语义，把 neobot 里「只打日志不落库」的空壳方法
接到生产可用；同时修复 HEAD 上一处会让功能**永不触发**的回归。

## 3. 已完成

- [x] **Session Core 三方法从空壳改为真写库**
      `crates/neotrix-neobot/src/nt_neocode_session_core.rs`（新文件，含 6 条单测）
      - `claim_before_write` → `audit(tool="session-claim")`
      - `inbox_put` → 复用规则层 `try_admit_prompt`（唯一键单真源）后写 `audit(tool="session-inbox")`
      - `next_engine_step` → 一次 `run_turn` + `audit(tool="session-step")`
      - 空会话键一律 `Err(NtBotError::Invalid)`（空键 claim 事后无法归因）
- [x] **例行生产路径接线**：`crates/neotrix-neobot/src/nt_routine.rs` 的
      `run_routine_turn` 接 claim + inbox（**每步一次引擎调用刻意不接**，理由见 §6）
- [x] **修复 HEAD 回归**（`97efe29db` 引入）：`crates/neotrix-neobot/src/nt_agent.rs`
      的 `forced_final_step` 把旧判据 `!history.is_empty()` 错写成
      「`history` 里有 `User` 角色」，而 `run_loop` 的**首条 prompt 从不进 history**
      （作为 `prompt` 参数单独传引擎）⇒ 判据恒 false ⇒ 收束提示永不注入。
      已改回 `!history.is_empty()` 并新增接线门
      `forced_final_is_actually_wired_into_run_loop`。
- [x] **登记两个已失效门**到 `plugins/scripts/ops/RETIRED-2026-10-09.md`：
      `nt_check_ui_calls.mjs` / `nt_neobot_ui_wiring.py` —— 主体
      `apps/neobot-desktop/` 整树已不存在（实测 `ls -d apps` ⇒ No such file），
      门在启动处崩。缺口由 `nt_ui_contract.py` 的 J1/J9 承接。
- [x] **吸收证据文档**：`docs/architecture/absorption/ABSORPTION-SESSION-CORE-WIRING-2026-10-27.md`
      （`nt_absorption_evidence_gate.py` ⇒ 新增违规 0）

## 4. 正在改的文件

无。本次声明的 6 个路径已全部提交（`518c88601`，归属门 `undeclared=0`）。

## 5. 下一步（按优先级排序）

1. **`nt_store_routines.rs` 的硬编码退化**（⛔ 不在本次提交内，属他窗 WIP）：
   `failures >= crate::nt_routine::FATIGUE_LIMIT` 被改成 `failures >= 10`。
   `FATIGUE_LIMIT` 常量仍存在于 `nt_routine.rs:41` ⇒ 失去单一真源。
   判据：改回常量引用后 `cargo test -p neotrix-neobot --lib nt_routine` 仍 20 passed。
2. **desktop-ui 产物漂移**：`desktop-ui/parts/02-main-css.html`（14232→44069 字节）与
   `05-main-panel.html`（+112 行）是**他窗实时 WIP**（09:04 mtime），
   故 `nt_ui_contract.py --check` 现报红（rc=1）。他窗提交后跑
   `bash desktop-ui/parts/build-prototype.sh && python3 plugins/scripts/ops/nt_ui_contract.py --update`
   即复位。⛔ 不要在此刻 `--update`（会把别人半成品的中间态写进契约基线）。
3. **桌面 app 构建阻塞**：`desktop-ui` 的 `cargo build --bin neobot` 失败，
   根因在 `neotrix-core/src/l5_cognition/nt_crystal_core/{engine.rs,crystal_state.rs}`
   的他窗 WIP（`regulation_verdict` 未定义、`PresentState` 缺 `regulation` 字段、
   `NtPriors` 缺 `novelty_weight` 等 6 类错误）。他窗收尾后重试即可。
4. **inbox 脱敏边界**（§2.4 of 吸收文档）：prompt 命中脱敏关键词时整行变
   `[redacted]` ⇒ 该 inbox_id 的重复准入可能不再被拒。要根治得给 inbox 单独一张表，
   或让脱敏跳过结构化前缀。**何时回访**：实测出现「重复准入落两行」时。

## 6. 阻塞点与取舍

- **`next_engine_step` 未接到例行路径（刻意）**：例行走 `run_local_turn_as`
  的多跳 agent loop，步记账已由该循环写进 `steps` 表（实测 `routine fire` 后
  `steps` 有 `reply` 行，`audit` 里 `session-step` 为 0）。再调
  `next_engine_step` 会**多跑一次引擎**（重复计费 + 双份回复）。
  ⇒ 三项在不同入口各有落点，不是「全接在一个函数里」。这条是本次最重要的
  自我纠正：初版注释写「三项都接」，被实测推翻后按 R-GRAN 改口。

## 7. 给接手会话的话

- 恢复命令：先读本文件，再 `git status --short` / `git diff --stat` 核对。
- ⛔ **不要碰** `desktop-ui/parts/02-main-css.html` / `05-main-panel.html`
  （他窗实时 WIP）与 `neotrix-core/src/l5_cognition/nt_crystal_core/*`（同上）。
- ⛔ 不要跑 `cargo check --all-targets`（AGENTS.md：本机链接期易 SIGKILL）。
- 日常档：`cargo test -p neotrix-neobot --lib`（本次 1574 passed）。

## 8. 收工自查

### 8.1 worktree 去向

`bash plugins/scripts/ops/nt_worktree_gate.sh check` 输出（rc=0）：

```
[worktree-gate] ℹ️  **主树**：65 处未提交 | target 12178M（只报告，不影响退出码）
[worktree-gate] worktree=0 个 | 合计 0M | target 占 0M
[worktree-gate] 带未提交改动: 0 个 | 近3h有改动: 0 个
[worktree-gate] 💾 兜底 patch 存量：31 个 / 26M（超7天未认领 18 个）
```

本会话**未新建**任何 worktree。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `crates/neotrix-neobot/src/nt_agent.rs` | forced_final 接线修复 + 回归门 | ✅ 已提交 `518c88601` |
| `crates/neotrix-neobot/src/nt_routine.rs` | claim + inbox 生产接线 + 端到端门 | ✅ 已提交 `518c88601` |
| `crates/neotrix-neobot/src/nt_neocode_session_core.rs` | 三方法真落库（新文件） | ✅ 已提交 `518c88601` |
| `crates/neotrix-neobot/src/lib.rs` | `pub mod nt_neocode_session_core;` | ✅ 已提交 `518c88601` |
| `plugins/scripts/ops/RETIRED-2026-10-09.md` | 两个失效门登记 | ✅ 已提交 `518c88601` |
| `docs/architecture/absorption/ABSORPTION-SESSION-CORE-WIRING-2026-10-27.md` | 吸收证据文档 | ✅ 已提交 `518c88601` |
| `desktop-ui/prototype/index.html` | 产物重拼装（补回 parts 已含的 30 行） | ⏸ **未提交**：它与 §5.2 的他窗 WIP 同源，等其提交后一并处理 |
| `desktop-ui/prototype/index.html.bak.20261027_082124` | 旧产物备份（前窗遗留） | ⏸ **未提交**：前窗遗留文件，非本会话产物 |
| `neotrix-core/.../crystal_state.rs` / `engine.rs` / `nt_self_regulation.rs` | 他窗 G4 自我调节 WIP（编译不过） | ⛔ **非本会话改动**，不处置 |
| `crates/neotrix-neobot/src/nt_store/nt_store_routines.rs` | 他窗把 `FATIGUE_LIMIT` 改成字面量 10 | ⛔ **非本会话改动**，见 §5.1 |

### 8.3 门状态

- `nt_worktree_gate.sh check` exit code：**0**
- 提交前跑过：✅ `cargo test -p neotrix-neobot --lib`（1574 passed）、
  ✅ `cargo check -p neotrix-neobot --bins`（0 errors）、
  ✅ `nt_lock_audit.py`（可疑 0）、
  ✅ `nt_absorption_evidence_gate.py`（新增违规 0）
- 门红说明：
  - `nt_ui_contract.py --check` **rc=1** —— **他窗 WIP 引入**（parts 两文件实时改动），
    非本会话。判据见 §5.2。
  - `desktop-ui` 构建失败 —— **他窗 WIP 引入**（crystal_core 三文件），非本会话。
  - `nt_genui_js_test.mjs` 20/20 PASS、`nt_genui_routing_check.py` 9/9 PASS
    （这两个门读 `parts/`，与他窗 WIP 无冲突的部分全绿）。

### 8.4 记录硬核验

- ☑ **关键动作当轮硬验**：
  - 提交后 `git cat-file -t 518c88601` ⇒ `commit`（对象库确认，非仅退出码）；
  - 真实 app 路径 `sqlite3` 查到 `session-claim` / `session-inbox` 两行（不是单测）；
  - 归属门 `check-commit-attribution.sh` ⇒ `rc=0 undeclared=0 missing_lines=0`。
- ☑ **时间戳实测**：`date` 现取为 `2026-10-27 09:24`。
- ☑ **三载体对账**：TODO.yml 中 `absorb-opencode` 条目的「剩余执行面」现已部分完成
  （claim / inbox 已接；step 有明确不接理由）—— 见 §5 后续动作，本窗口不改 TODO
  （避免与他窗整文件提交冲突，AGENTS.md「同文件不并行改」）。
- ☑ **重章**：见 `.attest` sidecar。

## 9. 方法论收获（供后人抄结论）

1. **「调了方法」≠「语义成立」**。初版我在 `run_routine_turn` 里调了三个方法就写
   「三项全接」，实测 `audit` 里只有两行 —— 第三项根本没走那条路。
   ⇒ 语义成立要看**下游账本里有没有对应的行**，不看调用点存在与否。
2. **门的主体消失后，门崩 ≠ 门有结论**。`apps/` 整树删掉后两个门直接 ENOENT，
   而 ENOENT 在流水线里长得像「跑了但没过」。⇒ 退役判据是「主体是否存在」。
3. **共享工作树里，`parts/` 与 `prototype/` 是两个真源**。`parts/` 被改但
   `prototype/` 未重拼 ⇒ 产物落后 30 行，而**两边各自的测试都能过**
   （契约门读 parts，桌面壳读 prototype）。⇒ 单源拼装的仓库要有一条
   「产物 == 拼装(parts)」的门，本仓当前没有（已记入 §5.2）。

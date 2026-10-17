# Handoff 交接 — neocode C-1/C-2/A-1b/B-3 bin 侧 + C-2 lib 协作

> 会话窗口：neocode-c1-c2-bin（2026-10-17）
> 分支：`feat/multi-agent-absorb-2026-10-08`
> 交接时间：2026-10-17

## 1. 会话标识

- 窗口：neocode-c1-c2-bin
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 交接时间：2026-10-17

## 2. 目标（一句话）

执行 `NEOCODE-UNIFIED-EVOLUTION-PLAN-2026-10-17.md` 剩余波次：C-1 崩溃终态提交、A-1b 用量账本 bin 侧实喂、B-3 测试去重、C-2 park 持久化 bin 侧接线，按 R-P79 把外部技术接到生产消费者。

## 3. 已完成（附 commit）

| commit | 内容 |
|---|---|
| `bdce2feed` | C-1 崩溃终态（dialogue + smelter + ntcode 退出码 5） |
| `3d7f12de1` | build fix：nt_behavior_recipe 去重复 derive（HEAD E0119） |
| `4b9b18231` | build fix：nt_neocode 尾部游离 `}`（bin neocode 语法红）+ B-3 测试副本去重 |
| `262fbd671` | A-1b 用量账本 bin 侧实喂：ntcode `usage_line` + nt_neocode 假账本行删除 |
| `0ed31f130` | C-2 bin 侧：park 旗透传 + validators + tests（dialogue.rs lib 侧由 co-window `d046c7e99` 先行） |

验证证据：
- `cargo check -p neotrix --lib`：0 error（32 warnings）
- `cargo check -p neotrix --bin ntcode` / `--bin neocode`：Finished
- `cargo test -p neotrix --lib nt_crystal_dialogue`：34/0（含 `test_parked_loop_serde_roundtrip`、`test_drive_crash_records_crashed_status`）
- `cargo test -p neotrix --bin ntcode`：9/0（含 `usage_line_carries_real_counts`、`park_flags_parse`）
- `cargo test -p neotrix --bin neocode`：62/0（含 `run_argv_passes_park_flags`、`validate_resume_park_exists_ok_and_missing_err`、`validate_park_backend_bare_only`、img/migrate/evidence gate）
- `nt_lock_audit.py`：可疑 0 处

## 4. 正在改的文件（已提交，无 WIP）

本会话所有 .rs 编辑已提交。未提交改动仅以下 5 项，**全部是他窗 WIP，本会话未碰**：

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `DOCUMENTATION-MAP.md` | doc 迁移 | 他窗 WIP，未碰 |
| `docs/sessions/2026-10/handoff-cdp-wiring-2026-10-17.md.attest` | attest 生成 | 他窗 WIP，未碰 |
| `spike-ui/index.html` | UI spike | 他窗 WIP，未碰 |
| `src-tauri/Cargo.toml` | tauri 配置 | 他窗 WIP，未碰 |
| `src-tauri/tauri.conf.json` | tauri 配置 | 他窗 WIP，未碰 |

## 5. 下一步（按优先级）

1. C-3（plan 输出例外口）：仅记账，宿主未定，不硬接（R-P79 反向）。
2. Wave D 环境事实（真机 TTY/Sixel）：需硬件，非代码缺口。
3. AGENTS.md / RUST-STANDARDS.md / TODO.md 大迁移（他窗 WIP）收尾后跑 `check-layer-deps.sh --strict` + `check-feature-gates.sh`。
4. `nt_trade_supplier_onboarding.rs` E0502 已确认为缓存假阳性（revert 后 check 仍绿）——无需改动。

## 6. 阻塞点

无。所有代码任务完成；剩余为环境/架构决策项（非代码缺口）。

## 7. 给接手会话的话

- 恢复命令：先读本文件，再跑 `git status --short` / `git diff --stat` 核对；本会话已提交 5 个 commit，主树 .rs 全绿。
- 禁止事项：不要跑 `cargo check --all-targets` 全量（共享树）；用 `cargo check -p neotrix --lib` / `--bin`。
- 风险提示：dialogue.rs 由 co-window `d046c7e99` 先行提交 lib 侧 C-2；本会话 bin 侧 `0ed31f130` 依赖其 `ParkedLoop::persist/load` 与 `parked` 字段——已验证 green。attributed to me via `git log -S "validate_resume_park_exists_ok_and_missing_err"` / `park_flags_parse`。

## 7.5 经验吸收（本会话）

1. **并发编辑碰撞**：dialogue.rs 被两窗同时编辑；`--only` 提交取工作树内容，attributed to 先提交者。lib C-2 由 co-window `d046c7e99` 先行，本会话 bin 侧 `0ed31f130` 依赖其 API。教训：文件归属约定（`-mmin -10`）需在开工前声明。
2. **缓存假阳性**：`nt_trade_supplier_onboarding.rs` E0502 在 revert 后 check 仍绿 —— 是缓存失效 artifact，非真 bug。教训：门记录必须带核实时间戳，改 .rs 必须重跑。
3. **测试 misplaced**：ntcode.rs park_flags_parse 测试最初被追加到 mod tests 外（top-level），`parse_ok` 不可达。教训：追加测试必须确认在 mod tests 内。
4. **并发 duplicate**：nt_neocode.rs 测试被追加两次（mod tests 内 + top-level），导致 E0428。教训：追加前先 grep 同名 fn。
5. **`--only` 提交后必须 `git log -S` 自查归属**：本会话所有提交均做了自查，C-2 attributions 全部指向本会话 commit（除 dialogue.rs lib 侧被 co-window 先行）。

## 8. 收工自查

### 8.1 worktree 去向

- `sh plugins/scripts/ops/nt_worktree_gate.sh check` 输出：

```
[worktree-gate] repo=/Users/neo/Downloads/neotrix mode=check
[worktree-gate] ℹ️  **主树**：5 处未提交 | target 6369M（只报告，不影响退出码）
[worktree-gate] worktree=0 个 | 合计 0M | target 占 0M
[worktree-gate] 带未提交改动: 0 个 | 近3h有改动: 0 个
[worktree-gate] 💾 兜底 patch 存量：18 个 / 26M
```

- 本会话新建 worktree：无（全部在主树 `--only` 提交）。
- worktree gate exit code：0。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `DOCUMENTATION-MAP.md` | doc 迁移 | ☐ 他窗 WIP，未碰 |
| `docs/sessions/2026-10/handoff-cdp-wiring-2026-10-17.md.attest` | attest 生成 | ☐ 他窗 WIP，未碰 |
| `spike-ui/index.html` | UI spike | ☐ 他窗 WIP，未碰 |
| `src-tauri/Cargo.toml` | tauri 配置 | ☐ 他窗 WIP，未碰 |
| `src-tauri/tauri.conf.json` | tauri 配置 | ☐ 他窗 WIP，未碰 |

### 8.3 门状态

- `nt_worktree_gate.sh check` exit code：0
- 提交前是否跑过 `cargo xl` / `cargo check -p neotrix --lib`：是（`cargo check -p neotrix --lib` 0 error；`cargo test -p neotrix --lib nt_crystal_dialogue` 34/0；bin 套件 ntcode 9/0、neocode 62/0）
- 门红：无本会话引入。分层门/feature 门未跑（共享树，按 AGENTS.md 约定仅在干净检出跑；他窗 WIP 未动）。
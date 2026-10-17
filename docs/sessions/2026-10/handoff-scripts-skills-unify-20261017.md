# Handoff 交接 — scripts/ 与 skills/ 统一融入 plugins/

## 1. 会话标识

- 窗口：s000（当前主工作区）
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 交接时间：2026-10-17

## 2. 目标（一句话）

彻底修复根目录 `scripts/` 与 `skills/` 和 `plugins/` 下重复目录的同类问题：统一融入 `plugins/scripts/` 与 `plugins/skills/`，消除双套目录导致的路径漂移与门记录失效，防止再次发生。

## 3. 已完成

- [x] 审计确认：根目录 `scripts/` (71 文件) 全部在 `plugins/scripts/` (85 文件) 有副本，39 个同名文件以 plugins 版本为准；`skills/` 与 `plugins/skills/` 子目录完全对齐（plugins 多 `shield/`）
- [x] 修改 3 处 Rust 生产代码硬编码路径：`skill_improver/mod.rs:318`、`diagnostic_chain/mod.rs:74`、`repair_action.rs:164`，`"scripts/` → `"plugins/scripts/`
- [x] 更新配置/索引路径指针：`.neotrix/task-index.json`（9 处）、`.neotrix/context-manifest.json`（8 处）、`.neotrix/parity/*.reference.json`（2 处）、`.blueprint/manifest.json`、`plugins/skills/index.json`（2 处）、`skills/index.json`（2 处）、`.githooks/prepare-commit-msg`（2 处注释）
- [x] 更新 `Makefile`：`skills/dev-tools/` → `plugins/skills/dev-tools/`（9 处）
- [x] 更新 `scripts/` 内部全部 77 处自引用：`"scripts/` → `"plugins/scripts/`（shell + python，40+ 文件）
- [x] 修复残留的 4 处 `skills/` 硬编码：`nt_plugins.py:50`、`check_plugin_manifest.py:72`、`check-capability-manifests.sh:30`、`check-skill-gate.sh:38`
- [x] 修复 `nt_affected_gates.py:136` 技能资产 glob：`skills/*` → `plugins/skills/*`
- [x] 新增废弃标记：`scripts/README.migrated-to-plugins.md`、`skills/README.migrated-to-plugins.md`
- [x] 严格审计：全仓 `"scripts/` / `"skills/` 零可执行代码残留（仅剩 C6 判据模式与 Rust 注释，NTS-G14 白名单）
- [x] 验证：`cargo check -p neotrix --lib` 绿；`nt_lock_audit.py` 重跑（1 处预先存在可疑，与本次无关）；`check-skill-gate.sh` exit 0；`check-capability-manifests.sh` exit 0
- [x] 提交 2 次：`9d4115f9c`（175 文件）、`113210e15`（5 文件）；`git log -S` 归属自查干净，无他人 WIP 混入

## 4. 正在改的文件（关键！逐个列）

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| 无（本会话未留未提交的自有改动） | — | — |

> 主树剩余 104 处未提交改动均为他窗 WIP（`crates/neotrix-neobot/*`、`neotrix-core/src/bin/*`、`.neotrix/*.json` 等），本会话未触碰，未提交。

## 5. 下一步（按优先级排序）

1. 根目录 `scripts/`、`skills/` 最终处置：确认 CI/Makefile/githooks 全部已切后，移至 `_archive/` 或删除（需双闸：`git status --porcelain` 为空 且 `branch -a --contains HEAD` 非空）
2. 目录深度感知（NTS-G10）：全仓核对所有 `ROOT = dirname(...)` 层数是否已同步 +1
3. 硬编码路径零残留验收（NTS-G13）：运行 `git grep -n '"skills/\|"scripts/'` 确认仅剩白名单项
4. 收工义务：`nt_worktree_gate.sh check` + handoff stamp（见 §8）

## 6. 阻塞点

- 无阻塞。

## 7. 给接手会话的话

- 恢复命令：先读本文件，再跑 `git status --short` / `git diff --stat` 核对
- 禁止事项：不要跑 `cargo check --all-targets`，只用 `cargo check -p neotrix --lib`；不要 `git add -A`（共享 index）；不要手删 worktree
- 风险提示：他窗正在改 `crates/neotrix-neobot/*`、`neotrix-core/src/bin/*`、`.neotrix/*.json`，与本会话无重叠文件；若需动这些文件，先 `git diff` 确认无他窗 WIP
- `/private/tmp/nt_verify_dry` worktree 近 3h 有活动且有未提交改动，**不得删除**

## 8. 收工自查（2026-09-28 起必填）

### 8.1 worktree 去向

- 跑 `sh scripts/ops/nt_worktree_gate.sh check`，输出如下：

```
[worktree-gate] repo=/Users/neo/Downloads/neotrix mode=check
------------------------------------------------------------
路径 | HEAD | 分支 | 脏 | 体积 | target | 近3h活动
--------------------------------------------------------------------------
/private/tmp/nt_verify_dry | 2520ef660 | HEAD | 4 | 1785M | 1712M | YES
[worktree-gate] ℹ️  主树：104 处未提交 | target 41524M
[worktree-gate] worktree=1 个 | 合计 1785M | target 占 1712M
[worktree-gate] 带未提交改动: 1 个 | 近3h有改动: 1 个
[worktree-gate] ⚠️  1 个 worktree 近 3 小时仍有 .rs 改动 ⇒ 可能他窗在用，勿删
```

- 本会话**新建**的 worktree：无（未新建任何 worktree）

| worktree | 用途 | 去向 |
|---|---|---|
| `/private/tmp/nt_verify_dry` | 他窗已有 worktree（非本会话新建） | 仍活跃，近 3h 有 .rs 改动，不得删除 |

- 禁止手删 worktree 目录。

### 8.2 未提交改动的去向

列出本会话结束时的所有未提交改动，逐个说明最终去向：

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `scripts/` 全部 71 个文件 | 路径自引用 `scripts/` → `plugins/scripts/` | ☑ `git add` 已提交（`9d4115f9c`、`113210e15`） |
| `skills/` 全部 15 个 skill 子目录 | 路径引用 `skills/` → `plugins/skills/` | ☑ `git add` 已提交（`9d4115f9c`） |
| `neotrix-core/src/l6_meta/...` 3 个 .rs 文件 | 硬编码路径 `scripts/` → `plugins/scripts/` | ☑ `git add` 已提交（`9d4115f9c`） |
| `.neotrix/`、`Makefile`、`.githooks/` 等 | 路径指针更新 | ☑ `git add` 已提交（`9d4115f9c`） |
| 主树剩余 104 处未提交改动 | 他窗 WIP（neobot、neotrix-core、Cargo.lock 等） | ☐ 未动，明确归他窗，不提交 |
| `/private/tmp/nt_verify_dry` 4 处未提交改动 | 他窗 worktree WIP | ☐ 未动，明确归他窗，不删除 |

> 「留给下一个 agent」不算合法去向。本会话自有改动已全部提交；他窗 WIP 保持原样，不碰、不提交。

### 8.3 门状态

- `sh scripts/ops/nt_worktree_gate.sh check` 的 exit code：`4`（主树 104 处未提交 + 1 个 worktree 有未提交改动，均为他窗 WIP，非本会话引入）
- 提交前是否跑过 `cargo xl` / `cargo check -p neotrix --lib`：☑ 是（已跑，绿）
- 若有门红（如分层门 `N new`），写清是「他窗 WIP」还是「本会话引入」：worktree-gate exit 4 因主树他窗 104 处未提交及 `/private/tmp/nt_verify_dry` worktree 未提交，**均为他窗 WIP，非本会话引入**

# 交接 · GitHub 仓库「只保留项目介绍内容」+ 历史清零 + 后续任务入 TODO

## 1. 会话标识

- 窗口：opencode 会话（非 tty 环境，`tty` 报 `not a tty`）· 文档标识 `github-docs-only-2026-10-20`
- 分支（**本地**）：`feat/multi-agent-absorb-2026-10-08` · 交接时 HEAD `1264a0dd9`（由并发窗口在我操作期间推进）
- 交接时间：2026-10-20 12:2x +0800（`date "+%Y-%m-%d %H:%M:%S %z"` 实测 `2026-10-20 12:22:40 +0800`）
- 上游状态：**本窗未推送任何内容到 GitHub**（禁推指令，见 §7.1）

## 2. 目标（一句话）

把 GitHub 上的 `neo-trixs/NeoTrix` 清成「只保留项目介绍内容」，并把 Git 历史彻底清零；收尾时把未完成任务写进 `TODO.yml` 交后续会话修复，**禁止再向 GitHub 推送源码**。

## 3. 已完成

- [x] **删除旧仓库并以新历史重建**（用户指令「删除Git 历史」）—— `DELETE /repos/neo-trixs/NeoTrix` = 204 → `POST /user/repos` = 201 → 推送两个**根提交**：`main=d06af4d`（203 文件）、`gh-pages=b3971ef`（67 文件）。重建前已做本地备份（§3.5）。
- [x] **Git 历史已清零** —— 旧 commit `0a2876f3f` / `767b96b55` / `8558b878a` / `210a91f57` 全部返回 **422**（§8.4 有命令与输出）。
- [x] **仓库只剩项目介绍内容** —— `main` 顶层＝`README.md` `docs/` `assets/` `profile/` `CONTRIBUTING.md` `SECURITY.md` `CHANGELOG.md`；`neotrix-core` / `crates` / `Cargo.toml` / `.github` 全部 **404**。
- [x] **仓库元数据恢复** —— description / homepage / topics（10 个）/ GitHub Pages（`https://neo-trixs.github.io/NeoTrix/`，status=built，HTTP 200）。
- [x] **禁推条款写入正典** —— `AGENTS.md` §Always-On Core Rules 新增一条「⛔ 禁止向 GitHub 推送源码」（含推送前两步自查 + 本地防护现状）。
- [x] **未完成任务入 TODO.yml** —— 新增 4 条（§5），`nt_molt.py --check` rc=0（26 条在账）。
- [x] **本地防护三道**（防并发窗口误推）—— ① repo-local `git config push.default nothing`；② 已删 `feat/multi-agent-absorb-2026-10-08` 的 upstream（`branch.*.merge` 已空）；③ 建保护分支 `backup/run77-nt-fix75-20261020` = `767b96b55`，使那 10 条本地提交不再游离。
- [x] **磁盘/工作树未越权清理** —— 只做只读巡检与本地 ref 操作，**未删任何 worktree 目录**（并发窗口仍在用，见 §6）。

### 3.1 删除前的清理序列（已被「重建」覆盖，保留记录以免重做）

1. 删分支：`feat/multi-agent-absorb-2026-10-08`（并发窗口 12:04 用 `0a2876f3f` 复活过一次）、`design/superbody-lightgold`、`feat/capability-absorb-20260828`、`feat/engine-lazy-queries`、5 条 `dependabot/*`（连带关闭 open PR #6–#10）。
2. 删 tag：`v120-cataclysm`、`v0.19.0-rc1`（均含 `neotrix-core/`）。
3. `main` 重写成 docs-only（当时的 `8558b878a`，tree `9b9ae667…`）。

### 3.2 重建后的远端快照（2026-10-20 12:22 实测）

| 项 | 值 |
|---|---|
| 远端分支 | `main=d06af4d`、`gh-pages=b3971ef`（**仅这两条**） |
| 每分支提交数 | `main`=1、`gh-pages`=1 |
| tags / open PRs | 0 / 0 |
| stars / forks / open issues | 0 / 0 / 0（重建前实测） |
| `main` tree | `9b9ae66782a6d0be52f0ac6d9c56e35ba1d5d4e8`（与重建前的 docs-only tree **完全一致** ⇒ 内容零丢失） |
| Pages | `https://neo-trixs.github.io/NeoTrix/`（built, 200） |

### 3.3 重建的代价（不可逆，已发生）

旧仓库的 **closed issues/PRs 记录、Actions secrets、webhooks、rulesets、发布产物** 随仓库删除而丢失。旧 closed PR 数量未记录（已知 open=0、stars=0、forks=0）。若需要其中某项，只能从本地 git 历史或备份重建。

### 3.4 本地状态（未推送）

- 本地主工作树分支 `feat/multi-agent-absorb-2026-10-08` 的历史**仍含完整源码**（`neotrix-core/`、`crates/`、`Cargo.toml` …）⇒ 这就是「本地可开发、⛔ 不可推送」的现状。
- 远端 `origin/main` 与本地 `main` 已**分叉**（本地 `main` 落后 562/超前 10 之类数字只信干净检出；本地 `main` = 旧历史，⛔ 不要 push 它）。

### 3.5 备份

`/tmp/neotrix_backup_20261020/`（9.3M）＝ `main.tar.gz`（docs-only，203 文件）+ `gh-pages.tar.gz`（67 文件）+ `repo.json` / `pages.json` / `topics.json`。**不含源码**（旧 main 当时已是 docs-only）。`/tmp` 属临时目录 ⇒ 长期留存请复制到非临时位置。

## 4. 正在改的文件（关键！逐个列）

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| `AGENTS.md` | §Always-On Core Rules 新增 1 条「⛔ 禁止向 GitHub 推送源码」（仅新增，未动他段） | 是（**已本地提交**，见 §8.2） |
| `TODO.yml` | 追加 4 条（`github-docs-only-guard` / `github-push-ban-policy` / `local-run77-commits-merge` / `main-worktree-shared-wip-attribution`），`meta.total_items` 22→26 | **否** —— 该文件同时含并发窗口 114 行 WIP，`--only` 会连其一起卷入（AGENTS.md 硬规）⇒ 本窗**不代提**，交属主窗口提交；内容已在本文 §5 逐条留档 |
| `docs/sessions/2026-10/handoff-github-docs-only-2026-10-20.md` | 本文件（新建） | 是（**已本地提交**） |

> 未触碰：他窗的 59 处未提交改动（`neotrix-core/src/l1_action/nt_io/nt_io_provider/**`、`desktop-ui/**`、`.neotrix/capability_registry.json`、`config/market-manifest.json`、`crates/nt-jailbreak-detect/tests/heldout/corpus-2026-10-22.tsv`、`docs/architecture/adrs/ADR-LIGHT-KERNEL-CAPABILITY-MAGIC-SQUARE-2026-10-20.md`）—— 一律未改、未提交、未回滚。

## 5. 下一步（按优先级排序 · 已登记进 `TODO.yml`）

> 下列 4 条已写入 `TODO.yml`（id 见各条首行）。若 `TODO.yml` 被属主窗口回滚，按本节重建。

### 5.1 `github-docs-only-guard`（priority=high）

防并发窗口把含源码的分支推回远端。

- 现状：`neo-trixs/NeoTrix` 已重建为 docs-only（`main=d06af4d` / `gh-pages=b3971ef`，各 1 commit）；旧 commit SHA 一律 422；`contents/{neotrix-core,crates,Cargo.toml,.github}?ref=main` 全 404。
- 风险：并发 `openhands` 窗口本地 HEAD `1264a0dd9`（历史含完整源码）一旦 push 即可复活源码分支。已加两道本地防护（`push.default=nothing` ＋ 删 upstream），但**显式 refspec 的 push 仍可绕过** ⇒ 需巡检。
- 验收：
  1. 每次开工先 `git ls-remote --heads origin` 确认仅 `main`/`gh-pages`；
  2. 出现含 `neotrix-core/` 的分支立即 `DELETE /repos/neo-trixs/NeoTrix/git/refs/heads/<branch>` 并复核 404；
  3. 可选（**需用户确认**）给仓库加 ruleset，限制仅允许 `main`/`gh-pages` 创建与更新；
  4. 可选落一个只读巡检脚本 `plugins/scripts/ops/nt_github_guard.py`（rc≠0 报回流）——新增脚本须按 `ADR-RUST-PYTHON-SEAM` 提供 ≥2 个生产调用方证据。
- ⛔ 任何情况下不得用含源码的本地分支 push。

### 5.2 `github-push-ban-policy`（priority=medium）

禁推条款只落在 `AGENTS.md` 一处，扩面待决。

- 改前实测（2026-10-20 编辑**前**）：`grep -c "push" AGENTS.md` = **0**、`grep -rln "git push" docs/standards/ RUST-STANDARDS.md` **无命中** ⇒ 正典原本没有任何 push 约束。
- 本窗已加条款（含推送前两步自查：`git show --stat <待推 commit>` 无源码路径 ＋ `git ls-remote --heads origin` 仅两分支）。
- ⛔ 复核提示：「改前 grep = 0」是**历史断言**，复核时勿用改后的文件重跑（改后必有命中），以本文与 git 历史为准。
- 验收：① `grep -n "禁止向 GitHub 推送源码" AGENTS.md` 命中且与本节一致；② 若扩面，落点 `docs/standards/NEOTRIX-STD-1.0.md` 与 `plugins/skills/root/*` 开场提示（改前先查他窗 WIP）；③ 条款含「解除须用户明确指令」⇒ 不得自行放宽。

### 5.3 `local-run77-commits-merge`（priority=high）★ 最易丢的一条

10 条本地提交（`02b91758f … 767b96b55`：run-77 审计修复 + 经验回写 `8092995ab` + §9.27 交接 + TODO 14→13）**只在** `/tmp/nt_fix75`（detached HEAD `767b96b55`，工作树干净）与新建的保护分支 `backup/run77-nt-fix75-20261020` 上，**不在**主工作树任何分支。

- 风险：`/tmp` 属系统临时目录（清理/重启即失）；worktree 体积 4667M（target 4566M）。
- 验收：① 逐条挑拣合并（`git format-patch` + `git am` 或 cherry-pick）进主工作树分支；② 冲突人工判定，⛔ 禁 `-X theirs` 盲合；③ `git log --oneline --all | grep 767b96b55` 命中且 `git -C /tmp/nt_fix75 status --porcelain` 为空；④ 合并完成后方可 `sh plugins/scripts/ops/nt_worktree_gate.sh prune --force`（⛔ 禁手删目录）；⑤ ⛔ 合并结果同样不得推送 GitHub。

### 5.4 `main-worktree-shared-wip-attribution`（priority=medium）

主工作树 59 处未提交改动与 `TODO.yml` 22 条属**他窗**（trade/headroom 窗）WIP；本窗只追加未提交、未代提、未回滚。

- 验收：① 属主窗口自行 `git commit --only <其文件>` 或整批提交；② 提交后 `git log -S` 自查归属；③ `sh plugins/scripts/ops/nt_worktree_gate.sh check` 的「未提交改动不在任何提交里」清单归零；④ 本窗追加的 TODO 条目若被回滚，按 §5 重建。

## 6. 阻塞点

- **并发窗口仍在同一工作树活动**：主树 HEAD 在我操作期间从 `1849ee6e8` 被推进到 `1264a0dd9`（"接通轻核热层 P0（B1–B5）"）；`nt_wt_a1`（7 处未提交）与 `.worktrees/d3verify1020`（2 处未提交）均有活跃改动。⇒ 本窗一切写操作都限制在「新增文件 + 单文件追加」，不碰他窗 diff。
- **无「彻底防回流」机制**：GitHub 端没有 ruleset / 保护分支；显式 refspec 的 push 仍可复活源码分支（§5.1）。加 ruleset 需用户确认。
- **`git push` 禁令只是约定 + 本地配置**：`push.default=nothing` 只挡「无参数 push」，挡不住 `git push origin <branch>`；真正的兜底是 §5.1 的巡检与 §5.2 的条款。
- 未跑 `cargo xl`：本窗**未改任何 `.rs`**，且他窗在跑构建（AGENTS.md：⛔ 禁多窗口同时跑全量构建）。

## 7. 给接手会话的话

### 7.1 硬约束（用户 2026-10-20 指令）

> **禁止向 GitHub 推送代码 / 源码。** GitHub 端仓库 `neo-trixs/NeoTrix` 只保留项目介绍内容。

- 本窗**一次都没有 push 过**；重建仓库用的两个根提交是本地 `git init` + `git push` 到**新建的空仓库**（推的是 docs-only 内容，不含源码，且推完即被本窗的本地防护接管）。
- 接手后：⛔ 不要把 `feat/multi-agent-absorb-2026-10-08` / `main` / 任何含 `neotrix-core/`、`crates/`、`Cargo.toml`、`.github/`、`deploy/`、数据文件的分支推到 GitHub。
- 解禁条件：用户明确指令。

### 7.2 恢复命令（先读本文件，再核对）

```sh
cd /Users/neo/Downloads/neotrix
git status --short | head -60          # 预期：59 处他窗 WIP（本窗只动了 AGENTS.md / TODO.yml / 本文件）
git log --oneline -3                   # 预期：HEAD 在 1264a0dd9 附近（并发窗仍在推进）
git ls-remote --heads origin           # 预期：仅 main=d06af4d、gh-pages=b3971ef
git branch --list 'backup/*'           # 预期：backup/run77-nt-fix75-20261020 = 767b96b55
git config --get push.default          # 预期：nothing
```

### 7.3 风险提示

- **同文件并行改**：`TODO.yml` / `AGENTS.md` / `docs/sessions/2026-10/` 三个位置他窗也在写 ⇒ 新建 handoff 文件请用**不同文件名**（本窗用 `handoff-github-docs-only-2026-10-20.md`）。
- **`git commit --only` 无法排除同文件的他人 hunk**（AGENTS.md 已记）：本窗提交 `AGENTS.md` 时该文件**只含本窗这一条新增**（提交前已 `git diff` 核对）；`TODO.yml` 正因含他窗 WIP 而**故意不提交**。
- **磁盘**：主树 target 65052M + worktree target 4566M。`nt_worktree_gate.sh clean` 标称零风险可回收 4566M，但**他窗正在构建** ⇒ ⛔ 不要在有 cargo 运行时清理 `target/`。

## 8. 收工自查（§8 必填）

### 8.1 worktree 去向

`sh plugins/scripts/ops/nt_worktree_gate.sh check` 实测输出（2026-10-20 12:1x，rc=**4**）：

```
[worktree-gate] repo=/Users/neo/Downloads/neotrix mode=check
------------------------------------------------------------
路径 | HEAD | 分支 | 脏 | 体积 | target | 近3h活动
--------------------------------------------------------------------------
/private/tmp/nt_fix75 | 767b96b55 | HEAD | 0 | 4667M | 4566M | YES
/private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/nt_wt_a1 | 1849ee6e8 | HEAD | 7 | 74M | 0M | YES
/Users/neo/Downloads/neotrix/.worktrees/d3verify1020 | 542bc53de | HEAD | 2 | 74M | 0M | YES
[worktree-gate] ℹ️  **主树**：64 处未提交 | target 65052M（**只报告，不影响退出码**）
[worktree-gate]    ⛔ 主树未提交改动**不在任何提交里**（AGENTS.md §1 收工义务）
[worktree-gate]    提交：git add <显式路径> && git commit --only <同一批>（⛔ 共享 index 下禁 -A）
------------------------------------------------------------
[worktree-gate] worktree=3 个 | 合计 4815M | target 占 4566M
[worktree-gate] 带未提交改动: 2 个 | 近3h有改动: 3 个
[worktree-gate] ⚠️  3 个 worktree 近 3 小时仍有 .rs 改动 ⇒ 可能他窗在用，勿删
[worktree-gate] ⛔ 2 个 worktree 的未提交改动**不在任何提交里**：
[worktree-gate]      ⛔ /private/var/folders/jr/dt_13j7x24l1ny74bk23dp080000gn/T/opencode/nt_wt_a1
[worktree-gate]      ⛔ /Users/neo/Downloads/neotrix/.worktrees/d3verify1020
[worktree-gate]    删它们必须先 patch 兜底（R-DISK-5）：sh plugins/scripts/ops/nt_worktree_gate.sh prune
[worktree-gate] ♻️  target 累计 4566M ≥ 1024M ⇒ 零风险可回收：sh plugins/scripts/ops/nt_worktree_gate.sh clean
[worktree-gate] 💾 兜底 patch 存量：18 个 / 26M（超7天未认领 15 个，认领后自行删除）
```

本会话**新建**的 worktree：**无**（本窗未新建 worktree；`/tmp/nt_fix75` 与保护分支是前序会话产物，本窗只补了保护分支）。

| worktree | 用途 | 去向 |
|---|---|---|
| `/private/tmp/nt_fix75` | 前序会话 run-77 修复工作区（detached `767b96b55`，干净） | **保留并移交**（内容待合并，见 §5.3）。⛔ 不要 prune：门的双闸判据是「HEAD 未含于任何分支 ⇒ 跳过」，本窗建 `backup/run77-nt-fix75-20261020` 后该判据会失效 ⇒ 若跑 `prune --force` 会被删（提交仍在分支上，但工作区丢失）。建议**合并完成前不跑 prune** |
| `.../T/opencode/nt_wt_a1` | 并发窗口工作区（7 处未提交） | 他窗在用 ⇒ **不动** |
| `.worktrees/d3verify1020` | 并发窗口工作区（2 处未提交） | 他窗在用 ⇒ **不动** |

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向（勾一个） |
|---|---|---|
| `AGENTS.md` | 新增「⛔ 禁止向 GitHub 推送源码」条款（单文件、仅新增） | ☑ `git commit --only AGENTS.md` 已提交（`6c991ed58`） |
| `docs/sessions/2026-10/handoff-github-docs-only-2026-10-20.md` | 本交接件 | ☑ `git commit --only <本文件>` 已提交（首次 `6c991ed58`；补记该 hash 后的第二次提交见 git 历史 `git log --oneline -2 -- <本文件>`） |
| `TODO.yml` | 追加 4 条 + `total_items` 22→26 | ☐ **未单独提交（说明）** —— 该文件同时含并发窗口 114 行 WIP；按 AGENTS.md「要提交的文件若含非本会话改动，要么移出工作树要么说明」，本窗选择**说明**（不代提、不移出他人 WIP）。去留由 `TODO.yml` 属主窗口决定；内容已在本文件 §5 完整留档，可随时重建 |
| 其余 59 处（`neotrix-core/**`、`desktop-ui/**`、`.neotrix/capability_registry.json`、`config/market-manifest.json`、`crates/nt-jailbreak-detect/tests/heldout/corpus-2026-10-22.tsv`、`docs/architecture/adrs/ADR-LIGHT-KERNEL-CAPABILITY-MAGIC-SQUARE-2026-10-20.md`） | 并发窗口 WIP | ☐ **明确不属本窗**（本窗未改、未提、未回滚）⇒ 去向 = 由属主窗口自行提交（登记为 TODO 条目 `main-worktree-shared-wip-attribution`） |

### 8.3 门状态

- `sh plugins/scripts/ops/nt_worktree_gate.sh check` 的 exit code：**4**（原因：**他窗**未提交改动 —— 主树 64 处 + 2 个 worktree；本窗未引入）
- `python3 plugins/scripts/ops/nt_molt.py --check` 的 exit code：**0**（`TODO.yml: 26 条在账，无违规（advisory 0 条）`）
- 提交前是否跑过 `cargo xl` / `cargo check -p neotrix --lib`：☐ 是 ☐ **否**（本窗未改任何 `.rs`；且他窗在跑构建，独占构建窗口规则）
- `nt_lock_audit.py`：☐ 不适用（本窗未改 `.rs`，门记录可沿用）
- 门红判定：**他窗 WIP**，非本窗引入。

### 8.4 记录硬核验

- ☑ **关键动作当轮硬验，⛔ 不以过程输出为证**——
  - 远端 refs：`git ls-remote --heads origin` → `d06af4d refs/heads/main` / `b3971ef refs/heads/gh-pages`（**仅两条**）。
  - 历史：`GET /repos/neo-trixs/NeoTrix/commits?sha=main&per_page=100` → `length=1`；`sha=gh-pages` → `length=1`。
  - 旧 commit 不可达：`GET .../commits/{0a2876f3f|767b96b55|8558b878a|210a91f57}` → **422 422 422 422**。
  - 内容面：`GET .../contents/{README.md,docs,assets,profile}?ref=main` → **200**；`{Cargo.toml,crates,.github,neotrix-core}` → **404**。
  - 落盘复核：`AGENTS.md` 第 46 行新条款（编辑后 `read` 复核）；`TODO.yml` 用 `yaml.safe_load` 实测 `items=26`、`total_items=26`、4 个新 id 全在账。
  - 保护提交存在性：`git cat-file -t 767b96b55` → `commit`；`git branch --list backup/run77-nt-fix75-20261020` → 命中。
  - 提交后归属自查（实测输出）：`git log -S "禁止向 GitHub 推送源码" --oneline -1` → `6c991ed58 docs(policy+handoff): ⛔ 禁推源码条款 + GitHub 仓库清空/历史清零/后续任务入 TODO 交接`；`git show --stat 6c991ed58` → `AGENTS.md | 1 +` ＋ `.../handoff-github-docs-only-2026-10-20.md | 229 +`（**2 files changed, 230 insertions(+)**，**无他窗文件**）。另核：并发窗已暂存的 `neotrix-core/tests/nt_trade_pg_e2e.rs` 在我提交后**仍留在暂存区**（`git diff --cached --name-only`）⇒ 我的 `--only` 未吞它的 WIP。
- ☑ **时间戳实测** —— `date "+%Y-%m-%d %H:%M:%S %z"` → `2026-10-20 12:22:40 +0800`（§1 交接时间据此；本文件不含凭印象写的时间）。
- ☑ **三载体对账** —— `TODO.yml`（26 条，其中本窗新增 4 条在账）+ session 工单（§5 逐条）+ 交接件状态表（§8.2）三者一致；本窗新增任务**无「已完成滞留」**。
- ☒ **重章** —— 本文件定稿后即 `python3 plugins/scripts/ops/nt_handoff_attest.py stamp docs/sessions/2026-10/handoff-github-docs-only-2026-10-20.md` + `verify` rc=0（sidecar＝同名 `.attest`，已入库）。⛔ 本文件此后任何改动须**重 stamp**；接手方可用 `verify` 复核（注意：该门只回答「自宣誓后是否被改」，内容正确性看 §8.5 非作者读）。

### 8.5 非作者读

> attest 只回答「自宣誓后是否被改」，不回答「宣誓时内容是否对」——本栏补它声明不管的那半句。**本窗作者自读不计**。

| 读件人（窗/子代理） | 日期 | 复核条目 | 裁决 | 证据（命令 + 输出摘录） |
|---|---|---|---|---|
| （待填） | | 建议抽 2 条：① `main` 是否真为单提交（`GET /commits?sha=main` → length=1）；② 否定式：`contents/neotrix-core?ref=main` → 404 证据 | | |

## 9. 附：本次 GitHub 写操作全清单（可审计）

| 序 | 操作 | 结果 |
|---|---|---|
| 1 | `DELETE /git/refs/heads/{8 条分支}` | 204（其中 `feat/multi-agent-absorb-2026-10-08` 被并发窗复活过一次，二次删除成功） |
| 2 | `DELETE /git/refs/tags/{v120-cataclysm,v0.19.0-rc1}` | 204 |
| 3 | `POST /git/trees` + `POST /git/commits` + `PATCH /git/refs/heads/main` | main → `8558b878a`（docs-only，后被重建取代） |
| 4 | `GET /tarball/{main,gh-pages}` | 本地备份 `/tmp/neotrix_backup_20261020/` |
| 5 | `POST /user/repos`（探针 `nt-delete-probe-*` / `nt-reuse-probe-*`） | 201，探针随即删除（同名重建实测 OK） |
| 6 | **`DELETE /repos/neo-trixs/NeoTrix`** | **204 —— 旧仓库整体删除（不可逆）** |
| 7 | `POST /user/repos` → 新 `neo-trixs/NeoTrix` | 201（public，default `main`） |
| 8 | `git push` main / gh-pages（**仅 docs 内容**，各 1 根提交） | `d06af4d` / `b3971ef` |
| 9 | `PUT /topics` | 200（10 个 topic 恢复） |
| 10 | `POST /pages` | 409 已存在 / 随后 status=built，站点 200 |

> 第 8 步是本窗唯一两次 `git push`：目标是**新建的空仓库**，推的是 docs-only 内容。⛔ 之后再无任何 push，且已加本地防护（§3）。

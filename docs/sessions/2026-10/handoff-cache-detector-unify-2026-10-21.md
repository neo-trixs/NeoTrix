# 交接：缓存检测器复用 L1 清理子系统的计量口径（重复实现收口）

## 1. 会话标识

- 窗口：子代理（由「磁盘清理口径统一」那个窗派出的收口任务）
- 分支：`feat/multi-agent-absorb-2026-10-08`
- 交接时间：2026-10-21 22:40 CST

## 2. 目标（一句话）

把 `l2_perception/nt_world/explore/cache_detector.rs` 里那份**同名私有** `calculate_directory_size` /
`count_files` 副本删掉，改调 `l1_action/nt_act/nt_act_cleanup/shared.rs` 的单一事实源
（经 L2 自己那层的 facade 转出），避免两套口径再次漂移。

## 3. 已完成

- [x] 删掉 `neotrix-core/src/l2_perception/nt_world/explore/cache_detector.rs` 里私有的
      `calculate_directory_size` / `count_files`（旧口径：跟随符号链接 + `len()`），
      改为 `use super::super::l1_facade::{calculate_directory_size, count_files};`
      （`neotrix-core/src/l2_perception/nt_world/explore/cache_detector.rs:11`）。
- [x] 在 L2 自己的 facade `neotrix-core/src/l2_perception/nt_world/l1_facade.rs:64-68`
      加一条 `pub use crate::l1_action::nt_act::nt_act_cleanup::shared::{calculate_directory_size, count_files};`。
      走的是「消费方自己那层的 facade」（AGENTS.md §4.2），没有直引 `crate::l1_action::...`，
      也没有去 L1 的 facade 里找。
- [x] 口径**未改语义**：目录大小仍是表观长度、仍不跟随符号链接（统一口径以 `shared.rs` 为准）；
      文件计数返回 `usize`，`CacheInfo.file_count` 字段类型保持 `u64`（调用点加 `as u64`）。
- [x] 补一条消费点回归守卫：`test_measurement_uses_unified_symlink_policy`
      （`cache_detector.rs:128`）—— 若有人把本地副本放回来（跟随链接的旧口径），该用例会红。
- [x] 提交：`82077db71`（由主窗在我改动后提交；文件集 = 我声明的 2 个文件，归属门 rc=0）。

## 4. 正在改的文件（关键！逐个列）

| 文件完整路径 | 改到什么程度 | 是否可独立提交 |
|---|---|---|
| `neotrix-core/src/l2_perception/nt_world/explore/cache_detector.rs` | 完成（删副本 + 改走 facade + 加一条用例） | 是，已在 `82077db71` |
| `neotrix-core/src/l2_perception/nt_world/l1_facade.rs` | 完成（加一条 `pub use` 转出） | 是，已在 `82077db71` |

## 5. 下一步（按优先级排序）

1. 无需后续动作：本次改动已提交并通过定向测试。
2. （可选）`cache_detector.rs` 的 `CacheInfo` / `CacheType` 仍与 `shared.rs` 的同名类型重复
   （两套 `CacheInfo`、两套 `CacheType`）。**本窗刻意未动**：那是另一个重复族，
   改动面超出「删同名私有函数」这一最小口径，需单独裁决。

## 6. 阻塞点

- 无阻塞。
- 遗留环境事实（**不是本改动引入**）：`HEAD` 在本窗开工时**编不过**，红在别窗的提交
  `546f7dcdf`（19:37 落库，早于本窗提交 `82077db71` 的 20:04）：
  ① 3 个文件里留下悬空 doc 注释（`l3_embodiment/nt_shield/nt_shield_approval/confirmation_gate/mod.rs:81`、
  `l3_embodiment/nt_shield/http_intercept/mod.rs:59`、
  `l3_embodiment/nt_shield/nt_shield_stealth_net/http_client/mod.rs:74`）⇒ `error: expected item after doc comment`；
  ② `l1_action/nt_act/nt_act_trade/tree_dispatch.rs:738-739` 的测试里 `super::` 少一层
  ⇒ `error[E0433]: cannot find production_logistics / finance_compliance in super`。
  这 4 处**主窗工作树里已有在途修复**（未提交）；本窗在一次性 worktree 里**本地临时修掉**
  （只改 worktree，未入库、未回灌主树）才跑得动测试。

## 7. 给接手会话的话

- 恢复命令：先读本文件，再跑 `git status --short` / `git show 82077db71 --stat` 核对。
- 禁止事项：不要在主工作树跑重型构建（主树有他窗 WIP，且同机并发 cargo 多时链接期会被 SIGKILL）。
  本机跑测试用 `bash plugins/scripts/ops/nt_test_lib.sh`（定向档 / 分片档）。
- 风险提示：本窗只碰 `cache_detector.rs` 与 `nt_world/l1_facade.rs` 两个文件，
  两者在 `82077db71` 之前无他窗未提交改动（`find <file> -mmin -30` 实测为空）。

## 8. 收工自查（必填）

### 8.1 worktree 去向

`bash plugins/scripts/ops/nt_worktree_gate.sh check` 输出（本窗 worktree 已回收后复跑）：

```
[worktree-gate] repo=/Users/neo/Downloads/neotrix mode=check
[worktree-gate] worktree=3 个 | 合计 242M | target 占 0M
[worktree-gate] 主树：302 处未提交 | target 65123M（只报告，不影响退出码）
```

- 本会话**新建**的 worktree：

| worktree | 用途 | 去向 |
|---|---|---|
| `…/T/opencode/nt_cache_verify` | 隔离验证（第一次；被别窗 prune 连带删掉） | 已被外部删除，本窗无未提交内容可丢 |
| `…/T/nt_cache_verify` | 隔离验证（第二次；跑通两条测试） | `nt_worktree_gate.sh prune-one --now` 收掉（见 8.2） |

- **禁止手删 worktree 目录** —— 本窗遵守：只用 `prune-one`。

### 8.2 未提交改动的去向

| 文件 | 改动内容 | 去向 |
|---|---|---|
| `neotrix-core/src/l2_perception/nt_world/explore/cache_detector.rs` | 删私有副本 + 改走 facade + 加一条用例 | 已提交（`82077db71`） |
| `neotrix-core/src/l2_perception/nt_world/l1_facade.rs` | 加一条 `pub use` 转出 | 已提交（`82077db71`） |
| `docs/sessions/2026-10/handoff-cache-detector-unify-2026-10-21.md` | 本交接件 | 已提交（本窗提交，见下） |

一次性 worktree 里的**本地临时修复**（别窗的 4 处编译错）只在 worktree 内，未入库、未回灌主树 ⇒ 无需保留。

### 8.3 门状态

- `bash plugins/scripts/check-layer-deps.sh --strict`（干净检出 `…/T/nt_cache_verify` 内跑）exit code：`0`
  ⇒ `PASS: no layer violations detected.`（violation sites: 0 / baseline entries: 0）
- `bash plugins/scripts/check-commit-attribution.sh --commit 82077db71 --declared <2 路径清单> --strict`
  exit code：`0` ⇒ `SUMMARY rc=0 commit=82077db71 declared=2 commit_files=2 undeclared=0 missing_lines=0 extra_lines=0`
- `bash plugins/scripts/ops/nt-no-star-noise.sh`：仓内**存量红**（121 个文件，含他窗 WIP）；
  本窗两个文件**不在红名单里**（`rg 'cache_detector|l1_facade'` 零命中）。
- 定向测试（干净检出 + 本地临时修掉别窗 4 处编译错）：
  `cargo test -p neotrix --lib cache_detector` ⇒ `test result: ok. 3 passed; 0 failed`
  （含新增 `test_measurement_uses_unified_symlink_policy ... ok`）
  `cargo test -p neotrix --lib nt_act_cleanup` ⇒ `test result: ok. 56 passed; 0 failed`
  （含统一口径的 `test_disk_usage_does_not_follow_symlinks` / `test_disk_usage_counts_hardlink_once` /
  `test_calculate_directory_size` / `test_count_files`）

### 8.4 记录硬核验

- [x] 关键动作当轮硬验：`git cat-file -t 82077db71` ⇒ `commit`；`git show --name-only 82077db71`
      ⇒ 恰 2 个文件（= 声明清单）；测试输出取自落盘的 `nt_cache_cache_detector.out` /
      `nt_cache_nt_act_cleanup.out`（非过程输出）。
- [x] 时间戳实测：交接时间取自 `date`（2026-10-21 22:40:01 CST），未凭印象写。
- [x] 三载体对账：本次**未动** `TODO.yml`（无新增条目 ⇒ 无「已提交但不在 HEAD」风险面）。
- [x] 重章：本文写完即 `python3 plugins/scripts/ops/nt_handoff_attest.py stamp`。

### 8.5 非作者读

| 读件人（窗/子代理） | 日期 | 复核条目 | 裁决 | 证据（命令 + 输出摘录） |
|---|---|---|---|---|
| （待接手窗填） | | | | |

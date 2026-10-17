# NeoTrix 任务清单索引

> **任务数据唯一来源**：`TODO.yml`（由 `neotrix todo sync` 生成，**禁止手改**，被 `git_hook.rs` + 两道 `git-hook.sh` pre-commit 钩子消费）。
> 本文件仅作人类可读的索引与导航，不再承载任务条目。

## 1. 怎么读任务

| 我想做的 | 去哪里看 |
|----------|----------|
| 查看全部待办任务（机器可读） | `TODO.yml`（`status: pending` 项） |
| 同步任务到 `TODO.yml` | `neotrix todo sync` |
| 当前权威状态表 | `docs/architecture/misc/roadmap/ROADMAP-REDUNDANCY-FLAT-MISALIGN-2026-10-07.md` |
| 当前权威吸收迭代入口 | `docs/architecture/absorption/ABSORPTION-TASKLIST-2026-10-08.md` |
| 当前权威能力真源入口 | `docs/architecture/misc/misc/CAPABILITY-SOURCE-OF-TRUTH-TODO-2026-10-09.md` |

## 2. 历史摘要（已停用，2026-10-08）

本文件顶部的历史摘要已于 2026-10-08 停用。期间多个窗口各自回填了状态，顶部与正文条目互相矛盾。任何仅以本文件为依据的「待办」判断都**必须**先在代码里复现一次。

判据（AGENTS.md §6.2）：证据的粒度决定结论的粒度。

## 3. 门禁消费

本文件被以下门/脚本消费（作为 `ROOTDOCS` 成员，不作为任务数据源）：
- `plugins/scripts/check-doc-drift.sh`
- `plugins/scripts/check-path-rewrite-safety.sh`
- `plugins/scripts/check-markdownlint.sh`
- `plugins/scripts/check-doc-claims.sh`（探针）

## 4. 钩子行为

`pre-commit` 钩子（`git_hook.rs`、`plugins/skills/dev-tools/git-hook/git-hook.sh`、`neotrix-core/src/l3_embodiment/nt_shield/safety_tools/git-hook.sh`）：
- 若 `TODO.md` 与 `TODO.yml` 同时被修改，校验两者是否同步
- `TODO.md` 不再承载 `[ ]` 任务条目，故不再产生 `todo_count > 0` 的误报

---

MIT · v0.23.0 · 仅供索引，任务数据以 `TODO.yml` 为准
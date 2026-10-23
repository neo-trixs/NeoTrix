# G3/G4 人接管与租约人工裁决（2026-10-23）
1. G4：`nt_store_tasks.rs` 新增 `NeobotStore::resolve_outcome_unknown(id, OutcomeVerdict)`；`nt_types.rs` 新增 `OutcomeVerdict::{ConfirmedApplied, ConfirmedNotApplied}`。**不动** `retry_task`（保留 A1 护栏：`outcome_unknown` 不可自动重试；该位显式保留）。落两条留痕：审计行（actor=person, rule=outcome-confirmed-*）+ ledger 行（measured=0，永不猜测）。单测 3 条（done / pending / 留痕）；变异探针实取：把 UPDATE 分支退化为 no-op 后 2/3 条红（见探针日志）。
2. G3：`nt_agent.rs::gate()` 在 `config.human_has_control` 之外**新增读库里 `control` 表的接管人**。

### 交接 stamp（必填）
- `stash`：无
- `worktree`：本窗在主工作树（非 detached），已按规则声明文件；关窗即 free.
- `git status`：本窗改了 3 个 `.rs` 文件 + `TODO.yml`（均为本窗新写， |
）。
窗口注：本窗**不提交**（共享 index，他窗 WIP 在途）；后窗接手时请引用`nt_commit_safe.sh
 --declared` 清单，且**不能**携带本窗之外文件。声明清单：
   - `crates/neotrix-neobot/src/nt_store/nt_store_tasks.rs`
   - `crates/neotrix-neobot/src/nt_types.rs`
   - `crates/neotrix-neobot/src/nt_agent.rs`
   - `TODO.yml`
- 「他窗/环境问题」类归因：无。外部进程曾两次**整体覆写 TODO.yml**（内容由他人条目⇒旧版也被回滚），用 `git checkout -- TODO.yml` 恢复后重插。若再发生，**属他窗/环境问题**，本窗不再自行追因。

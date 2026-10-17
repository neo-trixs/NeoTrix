# LESSONS-2026-10-17-plugins-migration-and-shared-branch

> 主题：目录迁移后脚本 ROOT 推导失效 + 共享分支 `git commit --amend` 危险。
> 来源：2026-10-17 docs/sessions 熔炼 fallout 收口会话。

## L1 ⭐⭐ 共享分支上 `git commit --amend` 会卷入他窗提交

**事故**：分支被 he 窗 forward 后，误用 `git commit --amend --only <file>`，导致我的 1 行改动被卷进了他窗的提交 `f2437d3b1`。他窗已在此基础上继续提交，无法干净拆分。

**根因**：`--amend` 基于**当前 HEAD**，而共享分支上 HEAD 随时可能被 he 窗 forward。amend 前未确认 HEAD 归属。

**教训**：
- 共享分支上 **避免 `--amend`**；若必须用，先 `git log --oneline -1` 确认 HEAD 是自己的提交。
- 提交后必须 `git log -S` 自查归属（AGENTS.md 已有此律）。
- 若已卷入，**不做 git 重写**（reset/rebase 会更糟），仅书面披露。

## L2 ⭐⭐ 目录迁移后脚本 ROOT 推导失效（假绿/空转）

**事故**：2026-10-13 脚本从 `scripts/ops/` 迁入 `plugins/scripts/ops/`（深一层），但 17 个脚本的根目录推导仍用 `dirname/../..`（2 级），落到 `plugins/` 而非仓库根。导致 4 个门假绿/空转：
- `nt-no-star-noise.sh`：cwd 错判"无 .rs 改动"（实际有 11 个）
- `check_tool_entrypoints.py`：报 0 个跑轮点（实际有）
- `check_adr_landing.py`：报"未发现 ADR 文件"（实际有 6 篇）
- `check_capability_liveness.py`：报"受盯模块均有生产调用方"（实际有 2 个零调用）

**根因**：`Path(__file__).resolve().parents[2]` 在 `plugins/scripts/ops/` 下 = `plugins/`，不是仓库根。需要 `parents[3]` 或 `../../..`。

**教训**：
- 目录迁移后，**所有**基于 `dirname/../..` 的脚本 ROOT 推导都要重新验证。
- 验证方法：`python3 -c "from pathlib import Path; print(Path('plugins/scripts/ops/x.py').resolve().parents[2])"` → 应指向仓库根。
- 门修复后**必须实跑**，确认从"假绿"变"真判"。

## L3 Python 字符串转义导致反引号损坏

**事故**：Python `f'| \`{fname}\` | ...'` 中 `\`` 不是有效转义序列，输出 `` \` `` 而非 `` ` ``，导致 README 行格式错误、卫生门无法统计。

**根因**：Python 字符串里 `\`` 保留反斜杠（`SyntaxWarning: "\`" is an invalid escape sequence`）。

**教训**：需要字面反引号时用 raw string（`r'...'`）或 `\\``；写入后立即用 `grep` 验证格式。

## L4 卫生门 listed 统计机制

**机制**：`grep -oE '^\| \`[A-Za-z0-9_.-]+\.md\`'` 提取**所有表**（主题表 + 全量清单表）的行，`sort -u` 按文件名去重。

**教训**：新增交接文件后**必须**同步在 README 加索引行，否则 hygiene 门判红（`仅在磁盘上`）。主题表是精选子集，大部分文件也在全量清单表里，`sort -u` 去重后 listed 应等于磁盘文件数。

## L5 共享工作树并发

**现象**：本会话期间 he 窗持续提交、新建/删除 untracked 文件，导致门状态随时变化。

**教训**：门 red 先确认差异是否来自他窗文件（`comm` 差异定位）；只提交/修复自己的文件；`git status` 是唯一真相。

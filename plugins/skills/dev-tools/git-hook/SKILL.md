---
name: git-hook
description: 安装/卸载 NeoTrix 的 git hooks（pre-commit 等）
when_to_use: 新克隆仓库后需要装上钩子，或排查钩子为何未生效时
tools:
  - dev-tools/git-hook/git-hook.sh
  - dev-tools/git-hook/no-main-direct.sh
# 注意（2026-10-17 更新）：Rust 侧 `nt_act_dev_tools/git_hook.rs` 的 install()
# 把 pre-commit 指向 `plugins/scripts/pre-commit-naming-check.sh`（含蜕皮门），
# pre-push 指向 no-main-direct.sh —— 改这些文件会同时影响两条路径。
---

# Git Hook

## Purpose
Git 钩子管理：TODO.yml 蜕皮门（pre-commit；正典门 `plugins/scripts/ops/nt_molt.py`）+ 分支保护

## Trigger Words
- git hook
- pre-commit
- pre-push
- git hooks
- 安装钩子

## Workflow

### Install Hooks
```bash
# 本仓活链路（推荐；含命名门 + 蜕皮门）：
ln -sf ../../plugins/scripts/pre-commit-naming-check.sh .git/hooks/pre-commit
```
`git-hook.sh`（本目录）是等价功能的**独立薄封装**，供未走命名门链路的机器单独安装为
pre-commit —— 其判据全部委托正典门 `nt_molt.py`，自身不复刻逻辑。

### Hook Logic
1. 本次提交包含 `TODO.yml` 时，校验**将要入库的 index 版本**过 `nt_molt.py --check`
   （只存未完成项：done 残留即红；头数字与条目数一致；id 唯一；日期合法）
2. 违规 ⇒ 拒绝提交并给出 `--apply` 修法（⛔ 不自动改写）
3. 分支保护（no-main-direct.sh）

> 2026-10-17 修的旧病：旧版检查「TODO.md 与 TODO.yml 同步」并运行 `neotrix todo sync` ——
> **两者都已不存在**（TODO.md 已删；sync 随 kanban 移除），属「谎称自己不存在的机制」。

## Branch Protection
`no-main-direct.sh` 实现:
- 禁止直接提交到 main/master
- 强制创建 feature 分支
- 检查 commit message 格式

## Makefile Integration
```makefile
install-hook:
	@chmod +x plugins/scripts/pre-commit-naming-check.sh
	@ln -sf ../../plugins/scripts/pre-commit-naming-check.sh .git/hooks/pre-commit
```

## Rust Implementation
`nt_act_dev_tools/git_hook.rs` 提供等效功能（pre-commit = 蜕皮门薄封装，调用同一正典门）

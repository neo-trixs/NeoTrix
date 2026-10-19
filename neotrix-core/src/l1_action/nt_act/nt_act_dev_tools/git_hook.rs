//! Git Hook — Git 钩子工具
//!
//! 移植自 skills/dev-tools/git-hook/git-hook.sh（2026-10-17 与正典门对齐）。
//!
//! pre-commit 语义 = **TODO.yml 蜕皮门**：本次提交包含 TODO.yml 时，校验
//! **将要入库的 index 版本**必须过 `plugins/scripts/ops/nt_molt.py --check`
//! （只存未完成项；done 残留即红；头数字与条目数一致；id 唯一；日期合法）。
//! ⛔ 旧实现的 `neotrix todo sync` 已随 kanban 删除（`entry/todo.rs` 实测返回 Err），
//! 且「TODO.md 与 TODO.yml 同步」的前提已不存在（TODO.md 已于 2026-10-17 删除）
//! —— 属「谎称自己不存在的机制」，已修。
//! 协议：`DOCUMENTATION-MAP.md` §四「时态模型」。

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Git 钩子
pub struct GitHook {
    root: PathBuf,
}

impl GitHook {
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
        }
    }

    /// 执行 pre-commit 钩子：TODO.yml 蜕皮门（本次提交不含 TODO.yml 时跳过）
    ///
    /// 判据逻辑**不在此复刻** —— 单一真源是 `nt_molt.py`，本函数只是薄封装
    /// （与 `plugins/scripts/pre-commit-naming-check.sh` 内的蜕皮段同语义）。
    pub fn pre_commit(&self) -> Result<String, String> {
        // 1) 本次提交是否包含 TODO.yml？（`--only` 流程下钩子看到的是临时 index）
        let staged = Command::new("git")
            .args([
                "diff",
                "--cached",
                "--name-only",
                "--diff-filter=ACM",
                "--",
                "TODO.yml",
            ])
            .current_dir(&self.root)
            .output()
            .map_err(|e| format!("Failed to run git diff: {}", e))?;
        if !staged.status.success() {
            return Err("Failed to run git diff".to_string());
        }
        if String::from_utf8_lossy(&staged.stdout).trim().is_empty() {
            return Ok("无 TODO.yml 变更，蜕皮门跳过".to_string());
        }

        // 2) 导出将要入库的内容（index 版本）到临时文件
        let show = Command::new("git")
            .args(["show", ":TODO.yml"])
            .current_dir(&self.root)
            .output()
            .map_err(|e| format!("Failed to run git show: {}", e))?;
        if !show.status.success() {
            return Ok("TODO.yml 不在 index（或为删除），蜕皮门跳过".to_string());
        }
        let tmp = std::env::temp_dir().join(format!("nt_molt_rust_{}.yml", std::process::id()));
        fs::write(&tmp, &show.stdout).map_err(|e| format!("Failed to write temp: {}", e))?;

        // 3) 调用唯一正典门
        let check = Command::new("python3")
            .arg("plugins/scripts/ops/nt_molt.py")
            .args(["--check", "--file"])
            .arg(&tmp)
            .current_dir(&self.root)
            .output();
        let result = match check {
            Ok(out) if out.status.success() => Ok("蜕皮门通过".to_string()),
            Ok(out) => Err(format!(
                "TODO.yml 蜕皮门未过（完成条目须退场，⛔ 不写 done 状态）：\n{}",
                String::from_utf8_lossy(&out.stderr)
            )),
            Err(e) => Err(format!("Failed to run nt_molt.py: {}", e)),
        };
        let _ = fs::remove_file(&tmp);
        result
    }

    /// 安装 git 钩子
    ///
    /// 2026-10-17 修：pre-commit 此前指向 `no-main-direct.sh` ⇒ 运行 install()
    /// 会**覆盖掉真正的活链路**（命名门 + 蜕皮门）。现在 pre-commit 装正典链路，
    /// 分支保护保留在 pre-push。
    pub fn install(&self) -> Result<String, String> {
        let hooks_dir = self.root.join(".git/hooks");
        if !hooks_dir.exists() {
            return Err("Git hooks directory not found".to_string());
        }

        let pre_commit_target = self
            .root
            .join("plugins/scripts/pre-commit-naming-check.sh");
        if !pre_commit_target.exists() {
            return Err("pre-commit-naming-check.sh not found".to_string());
        }
        let pre_commit = hooks_dir.join("pre-commit");
        if pre_commit.exists() {
            fs::remove_file(&pre_commit)
                .map_err(|e| format!("Failed to remove existing pre-commit: {}", e))?;
        }
        // 2026-10-19（run-67 windows 编译实证）：unix symlink 在 windows 不存在。
        #[cfg(unix)]
        std::os::unix::fs::symlink(&pre_commit_target, &pre_commit)
            .map_err(|e| format!("Failed to create pre-commit symlink: {}", e))?;
        // windows 回退：复制 hook 文件（Git for Windows 依 shebang 用自带 sh 执行）。
        #[cfg(windows)]
        std::fs::copy(&pre_commit_target, &pre_commit)
            .map_err(|e| format!("Failed to copy pre-commit hook: {}", e))?;

        let hook_script = self
            .root
            .join("plugins/skills/dev-tools/git-hook/no-main-direct.sh");
        if !hook_script.exists() {
            return Err("no-main-direct.sh not found".to_string());
        }
        let pre_push = hooks_dir.join("pre-push");
        if pre_push.exists() {
            fs::remove_file(&pre_push)
                .map_err(|e| format!("Failed to remove existing pre-push: {}", e))?;
        }
        #[cfg(unix)]
        std::os::unix::fs::symlink(&hook_script, &pre_push)
            .map_err(|e| format!("Failed to create pre-push symlink: {}", e))?;
        #[cfg(windows)]
        std::fs::copy(&hook_script, &pre_push)
            .map_err(|e| format!("Failed to copy pre-push hook: {}", e))?;

        Ok("Git hooks installed（pre-commit=命名+蜕皮门；pre-push=分支保护）".to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn test_git_hook_new() {
        let hook = GitHook::new(&PathBuf::from("."));
        assert_eq!(hook.root, PathBuf::from("."));
    }
}

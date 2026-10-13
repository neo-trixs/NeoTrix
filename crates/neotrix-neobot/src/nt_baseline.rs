//! `nt_baseline` —— 基线快照对照（H-D 前件 B）：`git stash create` 前后沿.
//!
//! 与前件 A 解耦：A 答"这轮干了什么"，本模块答"这轮前后工作树变了什么".
//! `git stash create` 只建悬空提交对象、不动工作树/索引（与 `git stash`
//! 入栈不同 —— 基线快照永不碰用户现场，这是选它不选 `stash push` 的理由）.
//! 非 git 目录即 Err（不猜）；干净树即 `None`（无变化即无基线）。
//!
//! ⛔ 诚实边界：`stash create` 只收**已跟踪**文件的变化（untracked 不在快照里 ——
//! 与 `git stash` 默认行为一致）。轮内新建文件要进对照，先 `git add`（或由调用方
//! 另行清单）；本函数不替调用方 add —— 快照永不动现场是本模块的不变量。

use std::path::Path;
use std::process::Command;

use crate::nt_error::NtBotError;

/// run 前/后各调一次，拿悬空提交 hash（干净树即 `None`）。
pub fn create_baseline(repo: &Path) -> Result<Option<String>, NtBotError> {
    let output = Command::new("git")
        .arg("stash")
        .arg("create")
        .current_dir(repo)
        .output()
        .map_err(|e| NtBotError::Store(format!("baseline: git stash create 起不来：{e}")))?;
    if !output.status.success() {
        return Err(NtBotError::Store(format!(
            "baseline: git stash create 退出 {}：{}",
            output.status.code().unwrap_or(-1),
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    let hash = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    if hash.is_empty() {
        Ok(None)
    } else {
        Ok(Some(hash))
    }
}

/// 两基线之间变了哪些文件（`--name-only` 原文序；两端 None 即空集 ——
/// 干净轮无对照不是错）。
pub fn changed_files(
    repo: &Path,
    before: Option<&str>,
    after: Option<&str>,
) -> Result<Vec<String>, NtBotError> {
    let (Some(before), Some(after)) = (before, after) else {
        return Ok(Vec::new());
    };
    if before == after {
        return Ok(Vec::new());
    }
    let output = Command::new("git")
        .arg("diff")
        .arg("--name-only")
        .arg(before)
        .arg(after)
        .current_dir(repo)
        .output()
        .map_err(|e| NtBotError::Store(format!("baseline: git diff 起不来：{e}")))?;
    if !output.status.success() {
        return Err(NtBotError::Store(format!(
            "baseline: git diff 退出 {}",
            output.status.code().unwrap_or(-1)
        )));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .lines()
        .map(|line| line.trim().to_owned())
        .filter(|line| !line.is_empty())
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn git_in(dir: &std::path::Path, args: &[&str]) {
        let status = Command::new("git")
            .args(args)
            .current_dir(dir)
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_AUTHOR_NAME", "t")
            .env("GIT_AUTHOR_EMAIL", "t@t")
            .env("GIT_COMMITTER_NAME", "t")
            .env("GIT_COMMITTER_EMAIL", "t@t")
            .status()
            .expect("git 起不来 ⇒ 本用例零区分力");
        assert!(status.success(), "git {args:?} 失败");
    }

    fn fixture_repo(tag: &str) -> std::path::PathBuf {
        let dir = crate::nt_testutil::temp_dir(tag);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        git_in(&dir, &["init", "-q"]);
        std::fs::write(dir.join("a.txt"), "v1\n").expect("write");
        git_in(&dir, &["add", "."]);
        git_in(&dir, &["commit", "-qm", "init"]);
        dir
    }

    /// H-D 基线守门：干净 ⇒ None；改后 ⇒ Some；两快照 diff 点名改动文件。
    #[test]
    fn baseline_before_after_names_changed_file() {
        let dir = fixture_repo("baseline-snap");
        assert_eq!(create_baseline(&dir).expect("clean"), None);
        std::fs::write(dir.join("a.txt"), "v2\n").expect("modify");
        let before = create_baseline(&dir).expect("dirty").expect("应有快照");
        std::fs::write(dir.join("b.txt"), "new\n").expect("add");
        git_in(&dir, &["add", "b.txt"]);
        let after = create_baseline(&dir).expect("dirty2").expect("应有快照");
        assert_ne!(before, after);
        let changed = changed_files(&dir, Some(&before), Some(&after)).expect("diff");
        assert_eq!(changed, vec!["b.txt".to_owned()], "只多了 b：{changed:?}");
        // 同 hash / 任一 None 即空集（干净轮无对照）。
        assert!(changed_files(&dir, Some(&before), Some(&before)).expect("same").is_empty());
        assert!(changed_files(&dir, None, Some(&after)).expect("none").is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 非 git 目录即 Err（不猜、不吞）。
    #[test]
    fn baseline_outside_repo_is_error() {
        let dir = crate::nt_testutil::temp_dir("baseline-norepo");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        assert!(create_baseline(&dir).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

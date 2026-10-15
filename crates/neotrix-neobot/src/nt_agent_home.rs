//! `nt_agent_home` — 「一个 agent = 一个目录」的持久化对照（A8 吸收，
//! 源：openhanako「Agent 就是文件夹」+ row-bot「local-first sovereignty」）。
//!
//! 约定目录形状：
//! ```text
//! <agent_dir>/
//!   AGENTS.md          # 人格/规则（必须存在，否则拒 export）
//!   memory/            # 会话记忆（可空目录）
//!   skills/            # 技能包（可空目录）
//! ```
//! `export` 把该目录完整拷到目标路径；`import` 从备份拷回。
//! 纯 fs 操作（无网络、无时钟依赖，时间戳由调用方注入）。

use std::path::{Path, PathBuf};

use crate::nt_error::NtBotError;

/// 一个 agent 的目录主页。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentHome {
    pub root: PathBuf,
}

impl AgentHome {
    /// 以目录路径构造；不校验结构（校验交给 `validate`）。
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// 校验目录形状：AGENTS.md 必须存在且非空。
    pub fn validate(&self) -> Result<(), NtBotError> {
        let agents = self.root.join("AGENTS.md");
        let meta = std::fs::metadata(&agents)
            .map_err(|_| NtBotError::Invalid(format!("missing {}", agents.display())))?;
        if meta.len() == 0 {
            return Err(NtBotError::Invalid("AGENTS.md is empty".into()));
        }
        Ok(())
    }

    /// 相对路径清单（已排序）—— export/import 的对账面。
    pub fn file_manifest(&self) -> Vec<String> {
        let mut out = Vec::new();
        fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) {
            if let Ok(rd) = std::fs::read_dir(dir) {
                for e in rd.flatten() {
                    let p = e.path();
                    if p.is_dir() {
                        walk(base, &p, out);
                    } else if let Ok(rel) = p.strip_prefix(base) {
                        out.push(rel.to_string_lossy().replace('\\', "/"));
                    }
                }
            }
        }
        walk(&self.root, &self.root, &mut out);
        out.sort();
        out
    }

    /// export：递归拷贝整棵目录到 `dest`（目标必须不存在或为空目录）。
    pub fn export_to(&self, dest: &Path) -> Result<(), NtBotError> {
        self.validate()?;
        copy_dir_recursive(&self.root, dest)
    }

    /// 作用域内只读（Obsidian 白名单 R/O 熔炼）：`scoped_join` 越狱检查 +
    /// 文件读取。目录 ⇒ Err（只读文件）；白名单判定由调用方
    /// （`nt_workspace::allow_prefix` 同源谓词）先行。
    pub fn read_scoped_text(&self, rel: &str) -> Result<String, NtBotError> {
        let p = self.scoped_join(rel)?;
        std::fs::read_to_string(&p)
            .map_err(|e| NtBotError::Io(format!("read {}: {e}", p.display())))
    }

    /// 作用域内拼接：`rel` 必须相对且不出 root（`..` 越狱/绝对路径 ⇒ `Err`，fail-closed）。
    /// WorkSpace 隔离（PilotDeck/fastclaw 熔炼）的最小执行件：一切 home 内寻址走这里。
    pub fn scoped_join(&self, rel: &str) -> Result<PathBuf, NtBotError> {
        use std::path::Component;
        let p = Path::new(rel);
        if p.is_absolute() {
            return Err(NtBotError::Invalid(
                "absolute path outside agent home".into(),
            ));
        }
        let mut depth: i32 = 0;
        for c in p.components() {
            match c {
                Component::ParentDir => {
                    depth -= 1;
                    if depth < 0 {
                        return Err(NtBotError::Invalid("path escapes agent home".into()));
                    }
                }
                Component::Normal(_) => depth += 1,
                _ => {}
            }
        }
        Ok(self.root.join(p))
    }

    /// import：从 `src` 拷贝回本目录根（覆盖同名文件）。
    pub fn import_from(&self, src: &Path) -> Result<(), NtBotError> {
        copy_dir_recursive(src, &self.root)
    }
}

fn copy_dir_recursive(src: &Path, dst: &Path) -> Result<(), NtBotError> {
    std::fs::create_dir_all(dst)
        .map_err(|e| NtBotError::Io(format!("mkdir {}: {e}", dst.display())))?;
    for entry in std::fs::read_dir(src)
        .map_err(|e| NtBotError::Io(format!("read_dir {}: {e}", src.display())))?
        .flatten()
    {
        let s = entry.path();
        let d = dst.join(entry.file_name());
        if s.is_dir() {
            copy_dir_recursive(&s, &d)?;
        } else {
            std::fs::copy(&s, &d)
                .map_err(|e| NtBotError::Io(format!("copy {}: {e}", s.display())))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_agent_dir(base: &Path) -> PathBuf {
        let root = base.join("agent1");
        std::fs::create_dir_all(root.join("memory")).unwrap();
        std::fs::create_dir_all(root.join("skills")).unwrap();
        std::fs::write(root.join("AGENTS.md"), "# agent rules\n").unwrap();
        std::fs::write(root.join("memory").join("note.md"), "hi\n").unwrap();
        root
    }

    #[test]
    fn validate_requires_agents_md() {
        let tmp = std::env::temp_dir().join(format!("agent_home_{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let bad = AgentHome::new(&tmp);
        assert!(bad.validate().is_err());
        let root = make_agent_dir(&tmp);
        assert!(AgentHome::new(&root).validate().is_ok());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn export_import_roundtrip_preserves_manifest() {
        let tmp = std::env::temp_dir().join(format!("agent_home_rt_{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let src = make_agent_dir(&tmp);
        let home = AgentHome::new(&src);
        let backup = tmp.join("backup");
        home.export_to(&backup).unwrap();
        let relocated = tmp.join("agent2");
        std::fs::create_dir_all(&relocated).unwrap();
        AgentHome::new(&relocated).import_from(&backup).unwrap();
        assert_eq!(
            AgentHome::new(&src).file_manifest(),
            AgentHome::new(&relocated).file_manifest()
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn scoped_join_blocks_escape() {
        let tmp = std::env::temp_dir().join(format!("agent_home_sc_{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let root = make_agent_dir(&tmp);
        let home = AgentHome::new(&root);
        assert_eq!(
            home.scoped_join("memory/note.md").unwrap(),
            root.join("memory/note.md")
        );
        assert!(home.scoped_join("../evil").is_err(), "越狱必须拒");
        assert!(home.scoped_join("a/../../evil").is_err());
        assert!(home.scoped_join("/abs").is_err(), "绝对路径必须拒");
        assert!(
            home.scoped_join("memory/../memory/note.md").is_ok(),
            "合法回绕放行"
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn read_scoped_text_reads_inside_and_refuses_outside() {
        let tmp = std::env::temp_dir().join(format!("agent_home_rd_{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let root = make_agent_dir(&tmp);
        let home = AgentHome::new(&root);
        assert_eq!(
            home.read_scoped_text("memory/note.md").unwrap(),
            "hi\n"
        );
        assert!(home.read_scoped_text("../evil").is_err());
        assert!(home.read_scoped_text("memory").is_err(), "目录不可读");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

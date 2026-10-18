//! `nt_obsidian_vault` — 知识库只读访问（Obsidian 白名单熔炼）。
//!
//! 只读两件套：`.md` 清单枚举 + 白名单门控读取（`AgentHome::scoped_join`
//! 越狱检查 + 调用方供给允许前缀）。写操作不存在 —— 本模块无写 API。
//! 纯 fs 操作（无网络）。

use std::path::Path;

use crate::nt_error::NtBotError;

/// 递归枚举 `.md` 文件（相对路径，已排序；大小写敏感后缀）。
/// vault 根不存在 ⇒ `Err`（源不可达即失败，不假装空库）。
pub fn vault_list_md(vault: &Path) -> Result<Vec<String>, NtBotError> {
    if !vault.is_dir() {
        return Err(NtBotError::Invalid(format!("vault not a dir: {}", vault.display())));
    }
    let mut out = Vec::new();
    fn walk(base: &Path, dir: &Path, out: &mut Vec<String>) {
        let entries = match std::fs::read_dir(dir) {
            Ok(rd) => rd,
            Err(_) => return,
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                walk(base, &p, out);
            } else if p.extension().map(|x| x == "md").unwrap_or(false) {
                if let Ok(rel) = p.strip_prefix(base) {
                    out.push(rel.to_string_lossy().replace('\\', "/"));
                }
            }
        }
    }
    walk(vault, vault, &mut out);
    out.sort();
    Ok(out)
}

/// 白名单门控读取：`rel` 经越狱检查 + 命中任一允许前缀才读。
/// 空表 ⇒ 全拒（默认拒绝）。返回 `(正文, 行数)`（行引用即行号，调用方自算）。
pub fn vault_read_checked(
    vault: &Path,
    rel: &str,
    allowed_prefixes: &[&str],
) -> Result<String, NtBotError> {
    use std::path::Component;
    let p = Path::new(rel);
    if p.is_absolute() {
        return Err(NtBotError::Invalid("path escapes vault".into()));
    }
    // 词法深度核算（与 `AgentHome::scoped_join` 同口径）：`..` 逃出即拒。
    let mut depth: i32 = 0;
    for c in p.components() {
        match c {
            Component::ParentDir => {
                depth -= 1;
                if depth < 0 {
                    return Err(NtBotError::Invalid("path escapes vault".into()));
                }
            }
            Component::Normal(_) => depth += 1,
            _ => {}
        }
    }
    if rel.is_empty() {
        return Err(NtBotError::Invalid("empty path".into()));
    }
    let hit = allowed_prefixes.iter().any(|p| {
        !p.is_empty() && (*rel == **p || rel.starts_with(&format!("{p}/")) || p == &"*")
    });
    if !hit {
        return Err(NtBotError::Invalid("not in allowlist".into()));
    }
    let full = vault.join(rel);
    std::fs::read_to_string(&full).map_err(|e| NtBotError::Io(format!("read {}: {e}", full.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_vault(base: &Path) -> std::path::PathBuf {
        let v = base.join("vault1");
        std::fs::create_dir_all(v.join("sub")).unwrap();
        std::fs::write(v.join("a.md"), "# A\nline2\n").unwrap();
        std::fs::write(v.join("sub").join("b.md"), "B\n").unwrap();
        std::fs::write(v.join("img.png"), "bin").unwrap();
        v
    }

    #[test]
    fn vault_lists_md_only_sorted() {
        let tmp = std::env::temp_dir().join(format!("vault_t_{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let v = make_vault(&tmp);
        assert_eq!(vault_list_md(&v).unwrap(), vec!["a.md".to_string(), "sub/b.md".to_string()]);
        assert!(vault_list_md(&tmp.join("ghost")).is_err());
        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn vault_read_gated_by_allowlist() {
        let tmp = std::env::temp_dir().join(format!("vault_r_{}", std::process::id()));
        std::fs::create_dir_all(&tmp).unwrap();
        let v = make_vault(&tmp);
        let text = vault_read_checked(&v, "a.md", &["a.md", "sub"]).unwrap();
        assert!(text.contains("# A"));
        assert!(vault_read_checked(&v, "a.md", &[]).is_err(), "空表全拒");
        assert!(vault_read_checked(&v, "../evil", &["*"]).is_err(), "越狱永拒（`*` 也不放行路径穿越）");
        assert!(vault_read_checked(&v, "a/../../evil", &["*"]).is_err(), "嵌套穿越亦拒");
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

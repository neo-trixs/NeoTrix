//! `nt_skillify` — 把本会话的可重复流程固化成 SKILL.md（指令参考，非能力扩展）。
//!
//! 吸收 claude-code skillify 的设计判据，落到 neobot 技能下沉（nt_skills）上：
//! 技能只给模型提供指令参考，不扩展能力面（模型仍只能调网关后的 6 个工具）。
//!
//! 采访流程：读取会话 memory + user messages，在终端与用户轮询确定
//! 名称/目标/步骤/成功标准，最后写入 `<data_dir>/skills/<name>/SKILL.md`。
//!
//! 守边界：本模块不读模型密钥、不发网络、不新增工具，只做 fs 写入 +
//! 终端交互（AskUserQuestion 风格，用 `dialoguer`-style 提示降级为 stdin/stdout）。
//!
//! 与 nt_skills 分界：nt_skills 负责“索引 + 安装 + 显示”；本模块负责“生成新包”。

use std::path::{Path, PathBuf};

use crate::nt_error::NtBotError;

/// 技能包的 SKILL.md frontmatter（name/description 顶格键，值可带引号）。
#[derive(Debug, Clone, Default)]
pub struct SkillDraft {
    pub name: String,
    pub description: String,
    /// 采访阶段：用户描述的过程（可选，作为 "user description block"）。
    pub user_description: String,
    /// 采访阶段：步骤清单（每条 "标题 — 描述"）。
    pub steps: Vec<String>,
    /// 采访阶段：每条步骤的成功标准。
    pub success_criteria: Vec<String>,
    /// 采访阶段：触发短语（when_to_use）。
    pub when_to_use: String,
    /// 采访阶段：运行方式 inline / fork（缺省 inline）。
    pub context: SkillContext,
}

/// 技能运行方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SkillContext {
    #[default]
    Inline,
    Fork,
}

/// 技能包路径（<data_dir>/skills/<name>/SKILL.md）。
pub fn skill_sk_path(data_dir: &Path, name: &str) -> PathBuf {
    data_dir.join("skills").join(name).join("SKILL.md")
}

/// 技能包目录。
pub fn skill_dir(data_dir: &Path, name: &str) -> PathBuf {
    data_dir.join("skills").join(name)
}

/// 把采访草稿写成 SKILL.md（原子：tmp + rename，失败不留残片）。
pub fn write_skill_draft(data_dir: &Path, draft: &SkillDraft) -> Result<PathBuf, NtBotError> {
    let dir = skill_dir(data_dir, &draft.name);
    if dir.exists() {
        return Err(NtBotError::Store(format!(
            "skill '{}' already installed",
            draft.name
        )));
    }
    std::fs::create_dir_all(&dir)?;
    let sk = skill_sk_path(data_dir, &draft.name);
    let content = render_skill(draft);
    let tmp = dir.join(".SKILL.md.tmp");
    std::fs::write(&tmp, content)
        .map_err(|e| NtBotError::Io(format!("write skill tmp: {e}")))?;
    std::fs::rename(&tmp, &sk)
        .map_err(|e| NtBotError::Io(format!("rename skill: {e}")))?;
    Ok(sk)
}

/// 把 draft 渲染为 SKILL.md 正文（含 frontmatter）。
fn render_skill(draft: &SkillDraft) -> String {
    // 直接返回完整的 SKILL.md 内容：frontmatter + body + rules。
    // frontmatter 部分（只写存在的 key，不调用 replace，避免键名冲突）。
    let mut fm = String::new();
    fm.push_str("---\n");
    fm.push_str(&format!("name: {}\n", draft.name));
    fm.push_str(&format!("description: {}\n", draft.description));
    fm.push_str(&format!("when_to_use: {}\n", draft.when_to_use));
    let ctx_str = match draft.context {
        SkillContext::Inline => "inline",
        SkillContext::Fork => "fork",
    };
    fm.push_str(&format!("context: {}\n", ctx_str));
    fm.push_str("---");
    fm.push('\n');
    // body
    let mut body = String::new();
    body.push_str(&format!("# {}\n", draft.name));
    body.push_str(&draft.description);
    body.push_str("\n\n## Goal\n");
    if draft.user_description.is_empty() {
        body.push_str("用户未提供过程描述，按 SKILL.md 步骤执行。\n");
    } else {
        body.push_str(&draft.user_description);
    }
    body.push_str("\n\n## Steps\n");
    for (i, s) in draft.steps.iter().enumerate() {
        body.push_str(&format!("\n### {}. {}\n", i + 1, s));
        if let Some(c) = draft.success_criteria.get(i) {
            body.push_str(&format!("**Success criteria**: {}\n", c));
        }
    }
    body.push_str(
        "\n## Rules\n- 技能只提供指令参考，不扩展能力面；模型能调的仍是网关后的 6 个工具。\n- 每条步骤必须带 **Success criteria**，否则模型无从判断「做完了没」。\n- 易破坏性操作（合并、发送消息、删除）前加 [human] 检查点。\n",
    );
    fm + &body
}

/// 把 draft 读取为已安装包（用于“看已有技能再改写”）。
#[cfg(test)]
mod tests {
    use super::*;
    use crate::nt_testutil::temp_dir;

    #[test]
    fn write_skill_draft_atomic_and_readable() {
        let root = temp_dir("skillify-write");
        let data = root.join("data");
        std::fs::create_dir_all(&data).expect("mkdir");
        let draft = SkillDraft {
            name: "alpha".to_owned(),
            description: "Does A.".to_owned(),
            when_to_use: "Use when the user wants to do A".to_owned(),
            context: SkillContext::Inline,
            steps: vec!["Step one".to_owned(), "Step two".to_owned()],
            success_criteria: vec!["A done".to_owned(), "B verified".to_owned()],
            ..Default::default()
        };
        let path = write_skill_draft(&data, &draft).expect("write");
        assert!(path.exists());
        let text = std::fs::read_to_string(&path).expect("read");
        assert!(text.contains("name: alpha"));
        assert!(text.contains("Does A."));
        assert!(text.contains("Step one"));
        assert!(text.contains("**Success criteria**: A done"));
        // 原子性：不留 .tmp
        let tmp = data.join("skills").join("alpha").join(".SKILL.md.tmp");
        assert!(!tmp.exists());
    }

    #[test]
    fn duplicate_name_refused() {
        let root = temp_dir("skillify-dup");
        let data = root.join("data");
        std::fs::create_dir_all(&data).expect("mkdir");
        let draft = SkillDraft {
            name: "beta".to_owned(),
            description: "Does B.".to_owned(),
            when_to_use: "x".to_owned(),
            context: SkillContext::Inline,
            ..Default::default()
        };
        write_skill_draft(&data, &draft).expect("first write");
        assert!(write_skill_draft(&data, &draft).is_err());
    }

    #[test]
    fn context_default_inline() {
        let draft = SkillDraft::default();
        assert_eq!(draft.context, SkillContext::Inline);
    }

    #[test]
    fn render_skill_includes_all_fields() {
        let draft = SkillDraft {
            name: "g".to_owned(),
            description: "desc".to_owned(),
            when_to_use: "w".to_owned(),
            context: SkillContext::Fork,
            steps: vec!["s1".to_owned()],
            success_criteria: vec!["c1".to_owned()],
            ..Default::default()
        };
        let text = render_skill(&draft);
        assert!(text.contains("context: fork"));
        assert!(text.contains("### 1. s1"));
        assert!(text.contains("**Success criteria**: c1"));
    }
}

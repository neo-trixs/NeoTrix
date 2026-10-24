//! `nt_memory_layers` — 记忆分层归类与冲突检测（吸收 claude-code remember）。
//!
//! 设计判据（claude-code `remember.ts`）：对 auto-memory 条目逐条判定最佳目的地
//! （个人层 / 项目层 / 团队层 / 留在 auto-memory），并跨层检测重复、过时、冲突。
//!
//! ⭐ **只提方案不自动应用**（neobot 的现实裁决）：本模块产出**建议单**，
//! 不写任何文件。理由：记忆分层搬动是**不可逆的语义决策**（一条记忆
//! 「该属于项目还是个人」取决于用户意图，模型无从可靠推断），自动应用
//! 等于替用户做不可逆决定 ⇒ 报「已整理」比报「待确认」危险得多。
//!
//! neobot 三层现实（对齐 opencode `.opencode/agent/*.md` 的 evidence-first）：
//! - **个人层** `MEMORY.local.md` —— 本用户私有偏好，不随仓走；
//! - **项目层** `AGENTS.md` —— 仓库约定，所有贡献者共享；
//! - **留在 auto-memory** `MEMORY.md` —— 工作笔记、临时上下文、归属不明。
//!
//! ⛔ **不设团队层**：neobot 是本地单机 agent，无跨仓共享记忆的真实消费方
//! （造一个没有读者的层 = 第二套词汇表）。

use std::path::Path;

use crate::nt_error::NtBotError;

/// 记忆层（目的地）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemoryLayer {
    /// 个人私有（`MEMORY.local.md`）。
    Personal,
    /// 项目共享（`AGENTS.md`）。
    Project,
    /// 留在 auto-memory（`MEMORY.md`）。
    Auto,
}

impl MemoryLayer {
    pub fn file_name(self) -> &'static str {
        match self {
            Self::Personal => "MEMORY.local.md",
            Self::Project => "AGENTS.md",
            Self::Auto => "MEMORY.md",
        }
    }
}

/// 一条建议（归类 / 清理 / 待确认）。
#[derive(Debug, Clone)]
pub struct MemoryProposal {
    /// 原文（auto-memory 里的一行）。
    pub entry: String,
    /// 建议动作。
    pub action: ProposalAction,
    /// 理由（为何判它去这一层；判据可见才可复核）。
    pub rationale: String,
}

/// 建议动作类型。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ProposalAction {
    /// 提升到目标层（从 auto-memory 搬到目标文件）。
    Promote(MemoryLayer),
    /// 留在原地（工作笔记 / 归属不明）。
    Keep,
    /// 重复（已在目标层存在同样内容 ⇒ 从 auto-memory 删）。
    Duplicate(MemoryLayer),
    /// 过时（与目标层较新条目矛盾 ⇒ 需用户裁决）。
    Outdated,
    /// 冲突（两层内容互斥 ⇒ 需用户裁决）。
    Conflict,
}

/// 归类判据（纯函数，好测）：一条记忆该去哪一层。
///
/// 规则（对齐 claude-code remember.ts 的四选表，按 neobot 三层收窄）：
/// - 项目约定关键词（`测试命令` / `use X not Y` / `API` / `路由` / `prefer` /
///   `约定` / `规范`）⇒ **项目层**（所有贡献者都该知道）；
/// - 个人偏好关键词（`我喜欢` / `简洁` / `不要自动` / `先跑` / `我偏好`）⇒ **个人层**；
/// - 其余（临时观察、不确定模式）⇒ **留在 auto-memory**。
///
/// ⚠️ **关键词判据是启发式，不是语义理解**：它把「明显像项目约定」的挑出来
/// 给用户确认，**不替用户决定**（`review` 只产建议单，见模块头）。
pub fn classify_entry(entry: &str) -> (MemoryLayer, String) {
    let lower = entry.to_lowercase();
    let project_marks = [
        "测试命令", "test command", "api 路由", "api route", "kebab-case",
        "约定", "规范", "convention", "use bun not npm", "prefer functional",
        "项目约定", "贡献者",
    ];
    let personal_marks = [
        "我喜欢", "我偏好", "简洁", "不要自动", "先跑", "i prefer", "concise",
        "don't auto", "个人偏好", "别自动",
    ];
    if project_marks.iter().any(|m| lower.contains(m)) {
        return (MemoryLayer::Project, "命中项目约定关键词".to_owned());
    }
    if personal_marks.iter().any(|m| lower.contains(m)) {
        return (MemoryLayer::Personal, "命中个人偏好关键词".to_owned());
    }
    (MemoryLayer::Auto, "无明确归属 ⇒ 留在工作笔记".to_owned())
}

/// 读取某层的现有条目（逐行；文件不存在/空 ⇒ 空 Vec）。
fn read_layer_entries(data_dir: &Path, layer: MemoryLayer) -> Result<Vec<String>, NtBotError> {
    let path = data_dir.join(layer.file_name());
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    Ok(text.lines().map(|l| l.trim().to_owned()).filter(|l| !l.is_empty()).collect())
}

/// 审查 auto-memory，产出建议单（**只读，零写**）。
///
/// 返回的建议按动作分组语义由调用方决定（CLI `memory review` 打印分组）。
pub fn review_memory(data_dir: &Path) -> Result<Vec<MemoryProposal>, NtBotError> {
    let auto_entries = read_layer_entries(data_dir, MemoryLayer::Auto)?;
    let project_entries = read_layer_entries(data_dir, MemoryLayer::Project)?;
    let personal_entries = read_layer_entries(data_dir, MemoryLayer::Personal)?;
    let mut out = Vec::new();
    for entry in &auto_entries {
        let (layer, rationale) = classify_entry(entry);
        let target = match layer {
            MemoryLayer::Project => &project_entries,
            MemoryLayer::Personal => &personal_entries,
            MemoryLayer::Auto => {
                out.push(MemoryProposal {
                    entry: entry.clone(),
                    action: ProposalAction::Keep,
                    rationale,
                });
                continue;
            }
        };
        if target.iter().any(|t| t == entry) {
            out.push(MemoryProposal {
                entry: entry.clone(),
                action: ProposalAction::Duplicate(layer),
                rationale: format!("已在 {} 存在同样内容", layer.file_name()),
            });
            continue;
        }
        out.push(MemoryProposal {
            entry: entry.clone(),
            action: ProposalAction::Promote(layer),
            rationale: format!("{}（{}）", rationale, layer.file_name()),
        });
    }
    Ok(out)
}

/// 把建议单渲染为人读文本（CLI / 模型提示共用）。
pub fn render_proposals(proposals: &[MemoryProposal]) -> String {
    if proposals.is_empty() {
        return "auto-memory 为空，无建议。".to_owned();
    }
    let mut promotions = Vec::new();
    let mut duplicates = Vec::new();
    let mut keeps = Vec::new();
    let mut conflicts = Vec::new();
    for p in proposals {
        match &p.action {
            ProposalAction::Promote(layer) => {
                promotions.push(format!("  → {}：{}（{}）", layer.file_name(), p.entry, p.rationale))
            }
            ProposalAction::Duplicate(layer) => {
                duplicates.push(format!("  → 已在 {}：{}", layer.file_name(), p.entry))
            }
            ProposalAction::Keep => keeps.push(format!("  · {}", p.entry)),
            ProposalAction::Outdated | ProposalAction::Conflict => {
                conflicts.push(format!("  ! {}（{}）", p.entry, p.rationale))
            }
        }
    }
    let mut out = String::from("记忆分层建议（仅方案，未改动任何文件）：\n");
    if !promotions.is_empty() {
        out.push_str("\n【提升】\n");
        out.push_str(&promotions.join("\n"));
    }
    if !duplicates.is_empty() {
        out.push_str("\n\n【清理重复】\n");
        out.push_str(&duplicates.join("\n"));
    }
    if !conflicts.is_empty() {
        out.push_str("\n\n【待裁决】\n");
        out.push_str(&conflicts.join("\n"));
    }
    if !keeps.is_empty() {
        out.push_str("\n\n【留在原地】\n");
        out.push_str(&keeps.join("\n"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::nt_testutil::temp_dir;

    fn tmp(case: &str) -> std::path::PathBuf {
        let dir = temp_dir(&format!("mem-layers-{}", case));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        dir
    }

    #[test]
    fn classify_project_vs_personal_vs_auto() {
        let (l, _) = classify_entry("测试命令是 cargo test");
        assert_eq!(l, MemoryLayer::Project);
        let (l, _) = classify_entry("我喜欢简洁的回复");
        assert_eq!(l, MemoryLayer::Personal);
        let (l, _) = classify_entry("今天在调试 nt_shield");
        assert_eq!(l, MemoryLayer::Auto);
    }

    #[test]
    fn review_promotes_and_detects_duplicate() {
        let data = tmp("review");
        std::fs::write(data.join("MEMORY.md"), "测试命令是 cargo test\n我喜欢简洁\n今天调试 nt_shield\n").expect("write");
        std::fs::write(data.join("AGENTS.md"), "测试命令是 cargo test\n").expect("write");
        let proposals = review_memory(&data).expect("review");
        // 重复一条 + 个人一条 + 留一条
        let dup = proposals.iter().find(|p| matches!(p.action, ProposalAction::Duplicate(_))).expect("dup");
        assert_eq!(dup.entry, "测试命令是 cargo test");
        let promote = proposals.iter().find(|p| matches!(&p.action, ProposalAction::Promote(MemoryLayer::Personal))).expect("promote");
        assert_eq!(promote.entry, "我喜欢简洁");
        let keep = proposals.iter().find(|p| p.action == ProposalAction::Keep).expect("keep");
        assert!(keep.entry.contains("nt_shield"));
    }

    #[test]
    fn review_is_read_only() {
        let data = tmp("readonly");
        std::fs::write(data.join("MEMORY.md"), "我喜欢简洁\n").expect("write");
        let before = std::fs::read_to_string(data.join("MEMORY.md")).expect("read");
        let _ = review_memory(&data).expect("review");
        let after = std::fs::read_to_string(data.join("MEMORY.md")).expect("read");
        assert_eq!(before, after, "review 只读，不得改动 auto-memory");
        assert!(!data.join("MEMORY.local.md").exists(), "review 不得创建新层文件");
    }

    #[test]
    fn render_groups_by_action() {
        let proposals = vec![
            MemoryProposal { entry: "a".into(), action: ProposalAction::Promote(MemoryLayer::Project), rationale: "r".into() },
            MemoryProposal { entry: "b".into(), action: ProposalAction::Duplicate(MemoryLayer::Project), rationale: "r".into() },
            MemoryProposal { entry: "c".into(), action: ProposalAction::Keep, rationale: "r".into() },
        ];
        let text = render_proposals(&proposals);
        assert!(text.contains("【提升】") && text.contains("【清理重复】") && text.contains("【留在原地】"));
        assert!(text.contains("未改动任何文件"), "必须声明只提方案：{text}");
    }

    #[test]
    fn empty_memory_no_proposals() {
        let data = tmp("empty");
        let proposals = review_memory(&data).expect("review");
        assert!(proposals.is_empty());
        assert!(render_proposals(&proposals).contains("auto-memory 为空"));
    }
}

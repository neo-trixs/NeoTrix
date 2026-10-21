//! `nt_skills` — 技能下沉（技能 = 指令参考，非能力扩展）。
//!
//! 技能 = `<data_dir>/skills/<name>/SKILL.md` 目录。技能只给模型提供
//! 指令参考（prompt 上下文），**不扩展能力面**：模型能调的依然只有
//! 网关后的 6 个工具。安装只做三件事：目录校验 → 拷贝 → 索引行。
//!
//! `SKILL.md` 头两行约定：`# <name>` 标题行 + 首个非空正文段为描述。
//! 解析失败（无标题/空文件）→ 整包拒绝，不猜名字。
//!
//! 两形状都吃 frontmatter：`name:` / `description:` 认顶格键，值可带引号，
//! 也可写成 YAML 块标量（`>` / `>-` / `|` / `|-`，内容是其后所有缩进行）。
//!
//! 正文不进索引：常驻上下文只留 name/description，正文按需从
//! `skill_body(dir, max_lines)` 取（CLI 出口 `neobot skill show <名> --body`）。

use std::path::{Path, PathBuf};

use crate::nt_error::NtBotError;

/// 一条技能索引.
#[derive(Debug, Clone)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub path: PathBuf,
}

/// 技能根目录.
pub fn skills_dir(data_dir: &Path) -> PathBuf {
    data_dir.join("skills")
}

/// 扫描全部技能（坏包跳过并计数，调用方按需告警；坏包不炸列表）。
pub fn scan_skills(data_dir: &Path) -> (Vec<Skill>, usize) {
    let mut out = Vec::new();
    let mut skipped = 0usize;
    let root = skills_dir(data_dir);
    let Ok(entries) = std::fs::read_dir(&root) else {
        return (out, skipped);
    };
    let mut names: Vec<PathBuf> = entries
        .filter_map(|entry| entry.ok().map(|e| e.path()))
        .filter(|path| path.is_dir())
        .collect();
    names.sort();
    for dir in names {
        match read_skill(&dir) {
            Ok(skill) => out.push(skill),
            Err(_) => skipped += 1,
        }
    }
    (out, skipped)
}

/// 读单个技能包.
///
/// 两形状（Claude Skills 互通优先）。一是 frontmatter
/// （`---` 包裹的 `name:` / `description:`，仅取这两 key，无 yaml 依赖）；
/// 二是回落 `# <name>` 标题加首个正文段（旧包兼容）。
/// 名字含 `/`、`\`、`..` 一律拒绝（防目录越狱）。
pub fn read_skill(dir: &Path) -> Result<Skill, NtBotError> {
    let file = dir.join("SKILL.md");
    let text = std::fs::read_to_string(&file).map_err(|err| {
        NtBotError::Invalid(format!("skill '{}' has no SKILL.md: {err}", dir_lossy(dir)))
    })?;
    let (name, description) = match parse_frontmatter(&text) {
        Some((name, description)) => (name, description),
        None => parse_title_body(&text).ok_or_else(|| {
            NtBotError::Invalid(format!(
                "skill '{}' SKILL.md needs frontmatter (name/description) or '# <name>' title",
                dir_lossy(dir)
            ))
        })?,
    };
    if name.contains('/') || name.contains('\\') || name.contains("..") {
        return Err(NtBotError::Invalid(format!("bad skill name '{name}'")));
    }
    Ok(Skill {
        name,
        description,
        path: dir.to_owned(),
    })
}

/// frontmatter 解析（无依赖手写：只认顶格 `name:`/`description:`，值去引号截 500）。
///
/// 块标量：`description: >` / `>-` / `|` / `|-` 的值不是字面量，
/// 内容是其后所有缩进行（到下一个顶格行为止）。折叠（`>`）把行间换行折成
/// 空格、空行折成换行；字面（`|`）保换行；`-` 结尾去掉末尾换行。
fn parse_frontmatter(text: &str) -> Option<(String, String)> {
    let mut lines = text.lines();
    if lines.next()?.trim() != "---" {
        return None;
    }
    let all: Vec<&str> = lines.collect();
    let mut name: Option<String> = None;
    let mut description: Option<String> = None;
    let mut idx = 0usize;
    while idx < all.len() {
        let line = all[idx];
        idx += 1;
        if line.trim() == "---" {
            break;
        }
        // 缩进项（Claude frontmatter 偶有嵌套）直接跳过，只认顶格。
        if line.starts_with([' ', '\t']) {
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        let value = value.trim();
        // 块标量：内容在后续缩进行里，不在这里取字面值。
        if let Some(kind) = block_kind(value) {
            let (block, consumed) = take_block(&all[idx..]);
            idx += consumed;
            let value = render_block(&block, kind);
            match key.trim() {
                "name" if !value.is_empty() => name = Some(value),
                "description" if !value.is_empty() => description = Some(value),
                _ => {}
            }
            continue;
        }
        let value = value
            .trim_matches(|c| c == '"' || c == '\'')
            .trim()
            .to_owned();
        match key.trim() {
            "name" if !value.is_empty() => name = Some(value),
            "description" if !value.is_empty() => description = Some(value),
            _ => {}
        }
    }
    let name = name?;
    let description = if description.as_deref().unwrap_or("").is_empty() {
        "(no description)".to_owned()
    } else {
        description.unwrap_or_default()
    };
    Some((name, description))
}

/// 块标量形态：`>` 折叠、`|` 字面；`-` 结尾表示去掉末尾换行。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BlockKind {
    Folded,
    FoldedStrip,
    Literal,
    LiteralStrip,
}

/// 值是不是块标量头（只认 `>` / `>-` / `|` / `|-` 四种；别的写法当普通值）。
fn block_kind(value: &str) -> Option<BlockKind> {
    match value {
        ">" => Some(BlockKind::Folded),
        ">-" => Some(BlockKind::FoldedStrip),
        "|" => Some(BlockKind::Literal),
        "|-" => Some(BlockKind::LiteralStrip),
        _ => None,
    }
}

/// 取块标量的内容行：其后所有缩进行与空行，直到下一个顶格行为止。
///
/// 返回内容行与已消费的行数（调用方据此继续扫顶格键）。
fn take_block(rest: &[&str]) -> (Vec<String>, usize) {
    let mut out = Vec::new();
    let mut consumed = 0usize;
    for line in rest {
        if line.trim().is_empty() || line.starts_with([' ', '\t']) {
            out.push((*line).to_owned());
            consumed += 1;
            continue;
        }
        break;
    }
    (out, consumed)
}

/// 去掉块内容行的公共缩进（缩进量取首个非空行；比它更深的缩进保留）。
fn strip_block_indent(lines: &[String]) -> Vec<String> {
    let indent = lines
        .iter()
        .find(|line| !line.trim().is_empty())
        .map(|line| line.chars().take_while(|c| *c == ' ' || *c == '\t').count())
        .unwrap_or(0);
    lines
        .iter()
        .map(|line| strip_prefix_ws(line, indent))
        .collect()
}

/// 去掉行首至多 `count` 个空白字符。
fn strip_prefix_ws(line: &str, count: usize) -> String {
    let mut rest = line;
    let mut removed = 0usize;
    while removed < count {
        if let Some(next) = rest.strip_prefix(' ') {
            rest = next;
        } else if let Some(next) = rest.strip_prefix('\t') {
            rest = next;
        } else {
            break;
        }
        removed += 1;
    }
    rest.to_owned()
}

/// 块标量内容渲染：折叠/字面两种接法，再按有没有 `-` 决定末尾换行。
fn render_block(lines: &[String], kind: BlockKind) -> String {
    let stripped = strip_block_indent(lines);
    let mut out = String::new();
    match kind {
        BlockKind::Literal | BlockKind::LiteralStrip => {
            // 字面：行间一律换行。
            for (i, line) in stripped.iter().enumerate() {
                if i > 0 {
                    out.push('\n');
                }
                out.push_str(line.trim_end());
            }
        }
        BlockKind::Folded | BlockKind::FoldedStrip => {
            // 折叠：相邻非空行折成空格，空行折成换行。
            let mut breaks = 0usize;
            for line in stripped.iter() {
                if line.trim().is_empty() {
                    breaks += 1;
                    continue;
                }
                if breaks > 0 {
                    for _ in 0..breaks {
                        out.push('\n');
                    }
                    breaks = 0;
                } else if !out.is_empty() {
                    out.push(' ');
                }
                out.push_str(line.trim_end());
            }
        }
    }
    match kind {
        // 无 `-`：留一个末尾换行；带 `-`：去掉末尾换行。
        BlockKind::Folded | BlockKind::Literal => {
            if !out.ends_with('\n') {
                out.push('\n');
            }
        }
        BlockKind::FoldedStrip | BlockKind::LiteralStrip => {
            while out.ends_with('\n') {
                out.pop();
            }
        }
    }
    out
}

/// 旧形状：`# <name>` 首行 + 首个非空正文段。
fn parse_title_body(text: &str) -> Option<(String, String)> {
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    let title = lines.next()?;
    let name = title
        .strip_prefix('#')
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())?;
    let description = lines.next().unwrap_or("(no description)").to_owned();
    Some((name, description))
}

/// 正文出口：SKILL.md 去掉 frontmatter 之后的部分。
///
/// 无 frontmatter 时取首个 `# 标题` 行之后的部分（与 `read_skill` 的回落
/// 逻辑同口径）。正文**不进** `Skill` 结构：常驻索引只留 name/description，
/// 细则按需现取（模型侧经 bash `neobot skill show <名> --body`）。
///
/// 超出 `max_lines` 行时截断，末尾注明总行数与「已截断」。
pub fn skill_body(dir: &Path, max_lines: usize) -> Result<String, NtBotError> {
    let file = dir.join("SKILL.md");
    let text = std::fs::read_to_string(&file).map_err(|err| {
        NtBotError::Invalid(format!("skill '{}' has no SKILL.md: {err}", dir_lossy(dir)))
    })?;
    Ok(body_text(&text, max_lines))
}

/// 正文取用 + 截断（纯函数，好测）。
fn body_text(text: &str, max_lines: usize) -> String {
    let body = match split_frontmatter_body(text) {
        Some(rest) => rest,
        None => strip_title_line(text),
    };
    truncate_body(body, max_lines)
}

/// 切掉 frontmatter 围栏，返回围栏之后的正文。
///
/// 无 `---` 开头 ⇒ None（不是 frontmatter 形状）。
/// 围栏未闭合 ⇒ 整份都当 frontmatter，正文为空（与 `parse_frontmatter` 同口径）。
fn split_frontmatter_body(text: &str) -> Option<&str> {
    let mut lines = text.split_inclusive('\n');
    let first = lines.next()?;
    if first.trim() != "---" {
        return None;
    }
    let mut offset = first.len();
    for line in lines {
        if line.trim() == "---" {
            // 围栏行本身不属于正文 ⇒ 偏移要跳过这一行（否则正文里多出 "---"）。
            return Some(text[offset + line.len()..].trim_start_matches(['\n', '\r']));
        }
        offset += line.len();
    }
    Some("")
}

/// 去掉首个 `# 标题` 行之后的部分（无 frontmatter 的旧形状）。
///
/// 首行不是标题时不动正文（不猜）。
fn strip_title_line(text: &str) -> &str {
    let mut offset = 0usize;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            offset += line.len();
            continue;
        }
        if trimmed.starts_with('#') {
            return text[offset + line.len()..].trim_start_matches(['\n', '\r']);
        }
        return text;
    }
    text
}

/// 正文按行截断；超出时末尾注明总行数与「已截断」。
fn truncate_body(body: &str, max_lines: usize) -> String {
    let lines: Vec<&str> = body.lines().collect();
    let total = lines.len();
    if total <= max_lines {
        return body.trim_end().to_owned();
    }
    let mut out = lines[..max_lines].join("\n");
    out.push_str(&format!(
        "\n\n（正文共 {total} 行，已截断：只显示前 {max_lines} 行）"
    ));
    out
}

/// 安装：本地目录 → skills 根。拒绝：源无 SKILL.md、同名已存在、
/// 源在 skills 根内部（自己装自己）。
pub fn install_skill(data_dir: &Path, src: &Path) -> Result<Skill, NtBotError> {
    if !src.is_dir() {
        return Err(NtBotError::Invalid(format!(
            "skill source '{}' is not a directory",
            dir_lossy(src)
        )));
    }
    let probe = read_skill(src)?;
    let root = skills_dir(data_dir);
    if src.starts_with(&root) {
        return Err(NtBotError::Invalid(
            "skill source is already inside skills dir".to_owned(),
        ));
    }
    let dest = root.join(&probe.name);
    if dest.exists() {
        return Err(NtBotError::Store(format!(
            "skill '{}' already installed",
            probe.name
        )));
    }
    std::fs::create_dir_all(&root)?;
    copy_dir(src, &dest)?;
    read_skill(&dest)
}

///  prompt 注入行（HTTP 系统提示用；echo/CLI 不用）。
///  skills=指令非能力：只列名字 + 一句话，不贴全文（省上下文）。
pub fn skills_context_line(skills: &[Skill]) -> Option<String> {
    if skills.is_empty() {
        return None;
    }
    let mut names: Vec<String> = skills
        .iter()
        .map(|s| format!("{}（{}）", s.name, s.description))
        .collect();
    names.sort();
    Some(format!("可用技能（仅指令参考，不扩展能力）：{}", names.join("；")))
}

/// 配置数据目录的技能行（引擎装配用；一行调用。`memory_for_config` 同构）。
/// 空（无技能）⇒ None，调用方不拼接。细则取用途径写进行内：模型读不到
/// data_dir（workspace jail），只能经 bash `neobot skill show <名> --body`
/// 按需取 —— 这是 jail 决定的，不是文案选择。
pub fn skills_for_config(cfg: &crate::nt_config::NeobotConfig) -> Option<String> {
    let (skills, _) = scan_skills(&cfg.data_dir);
    let line = skills_context_line(&skills)?;
    Some(format!(
        "{line}。细则用 bash 跑 `neobot skill show <名> --body` 取，不要臆造用法。"
    ))
}

fn dir_lossy(path: &Path) -> String {
    path.to_string_lossy().into_owned()
}

fn copy_dir(src: &Path, dest: &Path) -> Result<(), NtBotError> {
    std::fs::create_dir_all(dest)?;
    let entries = std::fs::read_dir(src)?;
    for entry in entries {
        let entry = entry?;
        let from = entry.path();
        let to = dest.join(entry.file_name());
        let file_type = entry.file_type()?;
        if file_type.is_dir() {
            copy_dir(&from, &to)?;
        } else if file_type.is_file() {
            std::fs::copy(&from, &to)?;
        }
        // 符号链接/特殊文件跳过（防越狱，不报错）。
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{install_skill, read_skill, scan_skills, skill_body, skills_context_line};

    fn tmp_root(case: &str) -> std::path::PathBuf {
        let dir = crate::nt_testutil::temp_dir(&format!("neobot-skill-test-{}", case));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        dir
    }

    fn write_pkg(root: &std::path::Path, name: &str, md: &str) -> std::path::PathBuf {
        let dir = root.join(name);
        std::fs::create_dir_all(&dir).expect("mkdir");
        std::fs::write(dir.join("SKILL.md"), md).expect("write");
        dir
    }

    #[test]
    fn scan_lists_good_and_skips_broken() {
        let root = tmp_root("scan");
        write_pkg(&root, "src-a", "# alpha\n\nDoes A.\n");
        write_pkg(&root, "src-bad", "no title here\n");
        let data = root.join("data");
        std::fs::create_dir_all(&data).expect("mkdir");
        // 安装好包 + 手工放一个坏包进 skills 根
        let installed = install_skill(&data, &root.join("src-a")).expect("install");
        assert_eq!(installed.name, "alpha");
        assert!(install_skill(&data, &root.join("src-a")).is_err());
        assert!(install_skill(&data, &root.join("src-bad")).is_err());
        std::fs::create_dir_all(data.join("skills").join("broken")).expect("mkdir");
        let (skills, skipped) = scan_skills(&data);
        assert_eq!(skills.len(), 1);
        assert_eq!(skipped, 1);
        let line = skills_context_line(&skills).expect("line");
        assert!(line.contains("alpha") && line.contains("Does A."));
        assert!(read_skill(&data.join("skills").join("alpha")).is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn frontmatter_beats_title_and_rejects_jailbreak() {
        let root = tmp_root("fm");
        // Claude 式 frontmatter（含引号 + 缩进噪音行）
        let fm = write_pkg(
            &root,
            "src-fm",
            "---\nname: beta\n  nested: ignore me\ndescription: \"Does B.\"\n---\n\nBody here.\n",
        );
        let skill = read_skill(&fm).expect("frontmatter");
        assert_eq!(skill.name, "beta");
        assert_eq!(skill.description, "Does B.");
        // 旧形状仍兼容
        let legacy = write_pkg(&root, "src-old", "# gamma\n\nDoes G.\n");
        assert_eq!(read_skill(&legacy).expect("legacy").name, "gamma");
        // frontmatter 无 name → 回落标题（此处无标题 → 拒）
        let bad = write_pkg(&root, "src-noname", "---\ndescription: x\n---\n");
        assert!(read_skill(&bad).is_err());
        // 名字越狱拒绝（两种形状都拦）
        let evil = write_pkg(&root, "src-evil", "# ../evil\n\nx\n");
        assert!(read_skill(&evil).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 块标量：`description: >-` 要读成内容，不是字面量 `">-"`。
    ///
    /// 变异点（自证用）：把 `parse_frontmatter` 里的块标量分支摘掉，
    /// 即让 `block_kind(value)` 恒返回 None（本文件 `block_kind` 函数
    /// 体改成 `_ => None` 之外的四个分支全部去掉），本用例必须红。
    #[test]
    fn frontmatter_block_scalar_reads_content_not_literal_marker() {
        let root = tmp_root("block");
        // 折叠 + 去末尾换行：行间折成空格。
        let folded = write_pkg(
            &root,
            "src-fold",
            "---\nname: x\ndescription: >-\n  第一行\n  第二行\n---\n",
        );
        assert_eq!(
            read_skill(&folded).expect("folded").description,
            "第一行 第二行"
        );
        // 折叠（无 `-`）：留一个末尾换行。
        let folded_clip = write_pkg(
            &root,
            "src-fold-clip",
            "---\nname: x\ndescription: >\n  第一行\n  第二行\n---\n",
        );
        assert_eq!(
            read_skill(&folded_clip).expect("folded clip").description,
            "第一行 第二行\n"
        );
        // 字面：行间保留换行。
        let literal = write_pkg(
            &root,
            "src-lit",
            "---\nname: x\ndescription: |\n  第一行\n  第二行\n---\n",
        );
        assert_eq!(
            read_skill(&literal).expect("literal").description,
            "第一行\n第二行\n"
        );
        // 字面 + 去末尾换行。
        let literal_strip = write_pkg(
            &root,
            "src-lit-strip",
            "---\nname: x\ndescription: |-\n  第一行\n  第二行\n---\n",
        );
        assert_eq!(
            read_skill(&literal_strip).expect("literal strip").description,
            "第一行\n第二行"
        );
        // 块只吃缩进行：块后面的顶格键照常解析，块前的缩进噪音行照常跳过。
        let mixed = write_pkg(
            &root,
            "src-mixed",
            "---\nname: x\n  nested: ignore me\ndescription: >-\n  内容\nauthor: someone\n---\n",
        );
        let skill = read_skill(&mixed).expect("mixed");
        assert_eq!(skill.name, "x");
        assert_eq!(skill.description, "内容");
        // 折叠里的空行折成换行（不是空格）。
        let blank = write_pkg(
            &root,
            "src-blank",
            "---\nname: x\ndescription: >-\n  第一行\n\n  第二行\n---\n",
        );
        assert_eq!(
            read_skill(&blank).expect("blank").description,
            "第一行\n第二行"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 正文出口：frontmatter 之后的部分是正文（frontmatter 不算正文）。
    #[test]
    fn skill_body_reads_body_after_frontmatter() {
        let root = tmp_root("body-fm");
        let dir = write_pkg(
            &root,
            "src-fm",
            "---\nname: y\ndescription: d\n---\n\n正文甲\n正文乙\n",
        );
        let body = skill_body(&dir, 200).expect("body");
        assert_eq!(body, "正文甲\n正文乙");
        assert!(!body.contains("description"), "frontmatter 不算正文：{body}");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 正文出口：旧形状（无 frontmatter）去掉首个 `# 标题` 行。
    #[test]
    fn skill_body_legacy_shape_drops_title_line() {
        let root = tmp_root("body-legacy");
        let dir = write_pkg(&root, "src-legacy", "# gamma\n\n正文甲\n正文乙\n");
        let body = skill_body(&dir, 200).expect("body");
        assert_eq!(body, "正文甲\n正文乙");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// 正文出口：300 行正文 ⇒ 取前 200 行，末尾注明总行数与「已截断」。
    #[test]
    fn skill_body_truncates_and_marks_total_lines() {
        let root = tmp_root("body-big");
        let mut md = String::from("---\nname: big\ndescription: 长技能\n---\n\n");
        for i in 1..=300 {
            md.push_str(&format!("正文第{i}行 MARKER\n"));
        }
        let dir = write_pkg(&root, "src-big", &md);
        let body = skill_body(&dir, 200).expect("body");
        assert!(body.contains("正文第1行 MARKER"), "取到首行：{body}");
        assert!(body.contains("正文第200行 MARKER"), "取到第 200 行：{body}");
        assert!(!body.contains("正文第201行 MARKER"), "第 201 行起截断：{body}");
        assert!(body.contains("300"), "注明总行数：{body}");
        assert!(body.contains("已截断"), "注明已截断：{body}");
        // 不截断时：行数正确，且没有截断标记。
        let small = write_pkg(
            &root,
            "src-small",
            "---\nname: small\ndescription: d\n---\n\n第一行\n第二行\n",
        );
        let body = skill_body(&small, 200).expect("body");
        assert_eq!(body.lines().count(), 2);
        assert!(!body.contains("已截断"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn empty_dir_scans_empty() {
        let root = tmp_root("empty");
        let (skills, skipped) = scan_skills(&root);
        assert!(skills.is_empty() && skipped == 0);
        assert!(skills_context_line(&skills).is_none());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// skills_for_config：空即 None；有包即索引行（含名 + 描述 + 按需取用途径）。
    #[test]
    fn skills_for_config_empty_none_and_index() {
        use super::skills_for_config;
        let mkcfg = |data_dir: std::path::PathBuf| crate::nt_config::NeobotConfig {
            dsh_api_url: String::new(),
            data_dir: data_dir.clone(),
            workspace_dir: data_dir.join("workspace"),
            policy_mode: crate::nt_config::PolicyMode::Enforce,
            human_has_control: false,
            max_steps: 4,
            engine: crate::nt_config::EngineKind::Echo,
            computer_allow: Vec::new(),
            computer_hosts: Vec::new(),
            extra_deny: Vec::new(),
            write_budget: crate::nt_config::default_write_budget(),
            trade_api_url: String::new(),
            ui_mode: crate::nt_config::UIMode::default(),
        };
        let empty = tmp_root("cfg-empty");
        assert!(skills_for_config(&mkcfg(empty.clone())).is_none(), "无技能不拼接");
        let data = tmp_root("cfg-full");
        write_pkg(&data.join("skills"), "alpha", "# alpha\n\nDoes A.\n");
        let line = skills_for_config(&mkcfg(data.clone())).expect("有包即行");
        assert!(line.contains("alpha") && line.contains("Does A."), "名+描述：{line}");
        assert!(line.contains("neobot skill show"), "按需取用途径：{line}");
        let _ = std::fs::remove_dir_all(&empty);
        let _ = std::fs::remove_dir_all(&data);
    }
}

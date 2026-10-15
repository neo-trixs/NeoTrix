//! `nt_dsh_report` — R3-b dry-run 报告器（零写库清单）。
//!
//! 输入：调用方给定的 harness 根（`<userData>/harness` 实形，
//! `sessions/<ws-slug>/<uuid>/session.v4.jsonl.zstd`）；
//! 输出：[`DryRunReport`]（会话清单 + 事件数 + 未知 type 聚合 + 预估行数 + 坏项点名）。
//!
//! ## 三条铁律（票据 R3-b）
//!
//! 1. **零写库**：只 `read_dir` + 读文件 + [`crate::nt_dsh_session`] 解析，
//!    不建表不落库（本模块禁 `rusqlite` —— 结构上写不了库，测试再数文件双验）。
//! 2. **坏项点名不炸整单**：单个会话坏压缩/坏行/缺文件 ⇒ 记 `errors` 条目，
//!    整单继续（一个坏会话挡住全库清单是错的；静默跳过坏会话更是错的）。
//! 3. **不猜家目录**：harness 根由调用方传入；`sessions/` 缺失 ⇒ 显错
//!    （空报告会让人误以为“无会话可迁”，必须区分“无”与“路错”）。
//!
//! R3-c（导入器）只消费本报告中**无 error 的子集**；R3-d（抽样回放）
//! 用本报告的 `entries` 做三层抽的候选集。

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use crate::nt_dsh_session::parse_session_file;
use crate::nt_error::NtBotError;

/// 会话文件精确名（实测形；其它文件名不是会话，不认 —— 认了才是误报）。
pub(crate) const SESSION_FILE_NAME: &str = "session.v4.jsonl.zstd";

/// 单会话条目（好/坏同表，坏的带 `error`，两边都不丢）。
#[derive(Debug, Clone)]
pub struct SessionEntry {
    /// workspace slug（`sessions/` 下一级目录名）。
    pub workspace: String,
    /// 会话 id（头事件 `id`；缺头/空 id ⇒ 回落目录名，`id_from_dir == true`）。
    pub session_id: String,
    /// id 是否来自目录名回落（回落的会话 R3-c 建映射表时以此 id 为准，需显式标出）。
    pub id_from_dir: bool,
    /// 会话文件全路径。
    pub path: PathBuf,
    /// 已知事件数（坏项 ⇒ 0）。
    pub known_events: usize,
    /// 未知 type 聚合（坏项 ⇒ 空）。
    pub unknown_counts: HashMap<String, usize>,
    /// 物理行数（坏项 ⇒ 0；解析半途炸的行数不认 —— 认了就是编数）。
    pub total_lines: usize,
    /// 坏因（好项 ⇒ `None`）。
    pub error: Option<String>,
}

impl SessionEntry {
    /// 是否可导入（R3-c 准入：无 error 即准，别的条件 R3-c 自己再判）。
    pub fn importable(&self) -> bool {
        self.error.is_none()
    }

    /// 未知事件总数。
    pub fn unknown_total(&self) -> usize {
        self.unknown_counts.values().sum()
    }
}

/// dry-run 总报告（R3-b 输出；R3-c/d 的唯一输入）。
#[derive(Debug, Clone)]
pub struct DryRunReport {
    /// 扫描的 harness 根（原样回显，防“报告与扫的不是同一处”）。
    pub harness_root: PathBuf,
    /// 全部条目（好 + 坏，不丢项）。
    pub entries: Vec<SessionEntry>,
    /// 全库未知 type 聚合（只计好项；坏项连行都读不全，聚合了就是编数）。
    pub unknown_aggregate: HashMap<String, usize>,
}

impl DryRunReport {
    /// 条目总数（含坏项）。
    pub fn session_count(&self) -> usize {
        self.entries.len()
    }

    /// 可导入数（R3-c 候选集大小；同时也是 `conversations` 预估行数）。
    pub fn ok_count(&self) -> usize {
        self.entries.iter().filter(|e| e.importable()).count()
    }

    /// 坏项数。
    pub fn error_count(&self) -> usize {
        self.entries.iter().filter(|e| !e.importable()).count()
    }

    /// 已知事件总数（好项之和）。
    pub fn total_known_events(&self) -> usize {
        self.entries.iter().map(|e| e.known_events).sum()
    }

    /// 未知事件总数（好项之和）。
    pub fn total_unknown(&self) -> usize {
        self.unknown_aggregate.values().sum()
    }

    /// 坏项点名（路径 + 原因；人工处置清单）。
    pub fn errors(&self) -> Vec<(&Path, &str)> {
        self.entries
            .iter()
            .filter_map(|e| e.error.as_deref().map(|msg| (e.path.as_path(), msg)))
            .collect()
    }
}

/// 扫描 harness 根 → [`DryRunReport`]（只读，不写任何文件）。
pub fn scan_harness(harness_root: &Path) -> Result<DryRunReport, NtBotError> {
    if !harness_root.is_dir() {
        return Err(NtBotError::Io(format!(
            "dsh-report: harness 根不是目录：{}",
            harness_root.display()
        )));
    }
    let sessions = harness_root.join("sessions");
    if !sessions.is_dir() {
        return Err(NtBotError::Invalid(format!(
            "dsh-report: 不是 harness 根（缺 sessions/）：{}",
            harness_root.display()
        )));
    }

    let mut entries = Vec::new();
    let mut ws_dirs = read_dirs_sorted(&sessions)?;
    ws_dirs.sort();
    for ws in ws_dirs {
        let workspace = ws
            .file_name()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let mut sess_dirs = read_dirs_sorted(&ws)?;
        sess_dirs.sort();
        for sess in sess_dirs {
            let dir_name = sess
                .file_name()
                .map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default();
            let file = sess.join(SESSION_FILE_NAME);
            if !file.is_file() {
                entries.push(SessionEntry {
                    workspace: workspace.clone(),
                    session_id: dir_name,
                    id_from_dir: true,
                    path: file,
                    known_events: 0,
                    unknown_counts: HashMap::new(),
                    total_lines: 0,
                    error: Some("缺会话文件 session.v4.jsonl.zstd".to_owned()),
                });
                continue;
            }
            match parse_session_file(&file) {
                Ok(parsed) => {
                    let (session_id, id_from_dir) = match &parsed.header {
                        Some(h) if !h.id.is_empty() => (h.id.clone(), false),
                        _ => (dir_name.clone(), true),
                    };
                    entries.push(SessionEntry {
                        workspace: workspace.clone(),
                        session_id,
                        id_from_dir,
                        path: file,
                        known_events: parsed.event_count(),
                        unknown_counts: parsed.unknown_counts,
                        total_lines: parsed.total_lines,
                        error: None,
                    });
                }
                Err(e) => entries.push(SessionEntry {
                    workspace: workspace.clone(),
                    session_id: dir_name,
                    id_from_dir: true,
                    path: file,
                    known_events: 0,
                    unknown_counts: HashMap::new(),
                    total_lines: 0,
                    error: Some(e.to_string()),
                }),
            }
        }
    }

    let mut unknown_aggregate: HashMap<String, usize> = HashMap::new();
    for e in &entries {
        if !e.importable() {
            continue;
        }
        for (k, v) in &e.unknown_counts {
            *unknown_aggregate.entry(k.clone()).or_insert(0) += v;
        }
    }

    Ok(DryRunReport {
        harness_root: harness_root.to_owned(),
        entries,
        unknown_aggregate,
    })
}

/// 列直属子目录（文件跳过；读目录失败显错 —— 权限坏了当空处理是错的）。
fn read_dirs_sorted(dir: &Path) -> Result<Vec<PathBuf>, NtBotError> {
    let rd = std::fs::read_dir(dir)
        .map_err(|e| NtBotError::Io(format!("dsh-report: 读目录失败 {}: {e}", dir.display())))?;
    let mut out = Vec::new();
    for ent in rd {
        let ent = ent
            .map_err(|e| NtBotError::Io(format!("dsh-report: 读目录项失败 {}: {e}", dir.display())))?;
        let p = ent.path();
        if p.is_dir() {
            out.push(p);
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::{SESSION_FILE_NAME, scan_harness};
    use std::path::{Path, PathBuf};

    /// 真样本形（字段与 R3-a 夹具同形；id/时间用占位值）。
    const SESS_ONE: &str = concat!(
        "{\"type\":\"session\",\"version\":4,\"id\":\"sess-one\",\"createdAt\":100,\"cwd\":\"/w\",\"agentPreset\":\"standard\"}\n",
        "{\"type\":\"permission/preset\",\"seq\":0,\"time\":101,\"data\":{\"preset\":\"workspace-write\"}}\n",
        "{\"type\":\"sandbox/mode\",\"seq\":1,\"time\":102,\"data\":{\"mode\":\"workspace-write\"}}\n",
        "{\"type\":\"approval/policy\",\"seq\":2,\"time\":103,\"data\":{\"policy\":\"ask\"}}\n",
        "{\"type\":\"model/selection\",\"seq\":3,\"time\":104,\"data\":{\"provider\":\"deepseek-official\",\"model\":\"deepseek-flash\"}}\n",
    );

    const SESS_TWO: &str = concat!(
        "{\"type\":\"session\",\"version\":4,\"id\":\"sess-two\",\"createdAt\":200,\"cwd\":\"/w2\"}\n",
        "{\"type\":\"approval/policy\",\"seq\":0,\"time\":201,\"data\":{\"policy\":\"ask\"}}\n",
        "{\"type\":\"message/user\",\"seq\":1,\"time\":202,\"data\":{\"text\":\"hi\"}}\n",
        "{\"type\":\"message/user\",\"seq\":2,\"time\":203,\"data\":{\"text\":\"again\"}}\n",
        "{\"type\":\"tool/call\",\"seq\":3,\"time\":204,\"data\":{}}\n",
    );

    fn write_session(dir: &Path, ws: &str, sess: &str, jsonl: &str) -> PathBuf {
        let d = dir.join("sessions").join(ws).join(sess);
        std::fs::create_dir_all(&d).expect("建会话目录");
        let bytes = zstd::encode_all(jsonl.as_bytes(), 0).expect("测试内压缩");
        let f = d.join(SESSION_FILE_NAME);
        std::fs::write(&f, bytes).expect("写会话文件");
        f
    }

    fn file_list(root: &Path) -> Vec<PathBuf> {
        let mut out = Vec::new();
        let mut stack = vec![root.to_owned()];
        while let Some(d) = stack.pop() {
            let rd = std::fs::read_dir(&d).expect("读目录");
            for ent in rd {
                let p = ent.expect("目录项").path();
                if p.is_dir() {
                    stack.push(p);
                } else {
                    out.push(p);
                }
            }
        }
        out.sort();
        out
    }

    #[test]
    fn 样本库报告与手工数一致_坏项点名() {
        let root = crate::nt_testutil::temp_dir("dsh-report");
        write_session(&root, "ws-a", "sess-one", SESS_ONE);
        write_session(&root, "ws-a", "sess-two", SESS_TWO);
        // 坏压缩。
        let bad_dir = root.join("sessions").join("ws-b").join("bad-sess");
        std::fs::create_dir_all(&bad_dir).expect("建坏会话目录");
        std::fs::write(bad_dir.join(SESSION_FILE_NAME), b"not-zstd....")
            .expect("写坏文件");
        // 缺文件（空会话目录）。
        std::fs::create_dir_all(root.join("sessions").join("ws-b").join("empty-sess"))
            .expect("建空会话目录");

        let before = file_list(&root);
        let report = scan_harness(&root).expect("样本库应扫出报告");
        let after = file_list(&root);

        assert_eq!(report.session_count(), 4, "2 好 + 1 坏压缩 + 1 缺文件");
        assert_eq!(report.ok_count(), 2, "可导入 2");
        assert_eq!(report.error_count(), 2, "坏项 2，必须点名不能丢");
        assert_eq!(report.total_known_events(), 7, "5 + 2 已知");
        assert_eq!(report.total_unknown(), 3, "2 message + 1 tool");
        assert_eq!(report.unknown_aggregate.get("message/user"), Some(&2));
        assert_eq!(report.unknown_aggregate.get("tool/call"), Some(&1));
        // 好项 id 来自头事件，坏项回落目录名。
        let one = report
            .entries
            .iter()
            .find(|e| e.session_id == "sess-one")
            .expect("sess-one 在");
        assert!(!one.id_from_dir, "有头 id 不回落");
        assert_eq!(one.workspace, "ws-a");
        assert!(one.importable());
        assert_eq!(report.errors().len(), 2, "坏项点名 2 条");
        // 零写库：扫描前后文件集合一字不差（无 .db 无新文件）。
        assert_eq!(before, after, "扫描必须零写文件");
        assert!(
            after.iter().all(|p| p.extension().map(|x| x != "db").unwrap_or(true)),
            "不得有 .db 文件"
        );
    }

    #[test]
    fn 缺sessions显错_不报空单() {
        let root = crate::nt_testutil::temp_dir("dsh-report-no-sessions");
        std::fs::create_dir_all(&root).expect("建空根");
        let err = scan_harness(&root).expect_err("缺 sessions/ 必须显错");
        assert!(
            err.to_string().contains("sessions"),
            "错误串必须点名缺什么：{err}"
        );
    }

    #[test]
    fn 非目录根显错() {
        let root = crate::nt_testutil::temp_dir("dsh-report-not-dir");
        let err = scan_harness(&root.join("no-such-dir"))
            .expect_err("不存在的根必须显错");
        assert!(!err.to_string().is_empty());
    }
}

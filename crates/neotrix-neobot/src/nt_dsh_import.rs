//! `nt_dsh_import` — R3-c 导入器（dry-run 清单 → `conversations`/`messages` 落库）。
//!
//! 输入：[`crate::nt_dsh_report::SessionEntry`]（R3-b 清单，給路径）；
//! 输出：[`ImportReport`]（逐会话状态 + 配平计数 + 跳过计数）。
//!
//! ## 落库范围（诚实边界，见票据映射草表 + store 实测）
//!
//! * 建 `conversations` 行（title 取首条 user 文，80 字截断；
//!   无 user 文 ⇒ cwd 尾段 ⇒ dsh id；kind 恒 `dm`，成员空）。
//! * 追 `messages` 行（spliced `inserted[]` 中 role 为 user/assistant 的，
//!   按文件序写入 —— **写入序即原始 seq 序**）。
//! * `command/run+done` 配平只**计数**进报告（`tool_calls` 表要 `task_id`，
//!   为迁移造任务行是编造领域对象，不干；孤儿结果记 `orphan_dones`，不编调用）。
//! * `approval/policy` 流与 `model/selection` 只**计数/记录**进报告
//!   （`audit` 表是安全审计 append-only，迁移注记写进去是污染审计；
//!   conversations 表无 model 列，无处可放 ⇒ 放报告，不硬塞）。
//!
//! ## 两个不变量
//!
//! 1. **先验后写**：全文解析 + 全部校验（标题非空、角色合法、文本非空）
//!    通过后才动库；写阶段只剩 SQLite IO 会炸。store 层是既定零事务设计
//!    （双进程共库 + `messages` 零 DELETE 不变量），本模块不造事务 ——
//!    票据“失败整会话回滚”在此修正为：**写失败记 `Failed{convo_id}` 残缺上报，
//!    不删残留**（删 messages 会破坏 rowid 永不回收不变量）。
//! 2. **边车幂等**：`dsh id → convo_id` 映射存在调用方给的 sidecar JSON
//!    （不碰 store schema，他窗零 contention）；重跑前验映射行会话仍在
//!    （`get_conversation`），被删 ⇒ 重导；map 文件坏 ⇒ 显错停机
//!    （静默重建等于宣布“全没导过”⇒ 翻倍，fail-closed）。
//!
//! ## 时间戳诚实注记
//!
//! nth `messages.created_at` 是**导入时刻**（表无源时间列）；原始顺序由
//! 写入序（= DSH seq 序）保留，`rowid` 游标可读。回放核对（R3-d）以
//! 文本 + 顺序为准，不以时间为准。

#![forbid(unsafe_code)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::nt_dsh_report::SessionEntry;
use crate::nt_dsh_session::{pair_commands, parse_session_file, spliced_messages};
use crate::nt_error::NtBotError;
use crate::nt_store::NeobotStore;

/// 边车映射文件名（调用方给目录，本模块只拼名不猜家）。
pub const IMPORT_MAP_FILE_NAME: &str = "dsh-import-map.json";

/// 单条映射（dsh 会话 → nth 会话）。
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MapEntry {
    pub convo_id: String,
    pub imported_at: String,
    pub source_path: String,
}

/// 边车映射（dsh id → [`MapEntry`]）。
#[derive(Debug, Default, Serialize, Deserialize)]
struct ImportMap {
    version: u32,
    entries: HashMap<String, MapEntry>,
}

impl ImportMap {
    /// 读映射（文件缺 ⇒ 首跑空表；文件坏 ⇒ 显错停机，不静默重建）。
    fn load(path: &Path) -> Result<Self, NtBotError> {
        if !path.exists() {
            return Ok(Self {
                version: 1,
                entries: HashMap::new(),
            });
        }
        let raw = std::fs::read(path)
            .map_err(|e| NtBotError::Io(format!("dsh-import: 读映射失败: {e}")))?;
        serde_json::from_slice(&raw).map_err(|e| {
            NtBotError::Codec(format!(
                "dsh-import: 映射文件损坏（不清零重建，防翻倍导入）：{e}"
            ))
        })
    }

    /// 原子存（tmp + rename；坏了调用方下次 load 即显错）。
    fn save(&self, path: &Path) -> Result<(), NtBotError> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| NtBotError::Io(format!("dsh-import: 建映射目录失败: {e}")))?;
        }
        let raw = serde_json::to_vec_pretty(self)
            .map_err(|e| NtBotError::Codec(format!("dsh-import: 映射序列化失败: {e}")))?;
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, raw)
            .map_err(|e| NtBotError::Io(format!("dsh-import: 写映射 tmp 失败: {e}")))?;
        std::fs::rename(&tmp, path)
            .map_err(|e| NtBotError::Io(format!("dsh-import: 映射落盘失败: {e}")))?;
        Ok(())
    }
}

/// 边车映射的一行只读视图（R3-d `verify` 直驱：不跑导入也能复核）。
#[derive(Debug, Clone)]
pub struct MappedSession {
    pub dsh_id: String,
    pub convo_id: String,
    pub source_path: PathBuf,
}

/// 只读边车映射（不写、不建；文件缺 ⇒ 空集 —— 没导过就没什么可核的，
/// 不是错；文件坏 ⇒ 显错，与导入同律）。
pub fn load_mapped(map_path: &Path) -> Result<Vec<MappedSession>, NtBotError> {
    if !map_path.exists() {
        return Ok(Vec::new());
    }
    let map = ImportMap::load(map_path)?;
    let mut out: Vec<MappedSession> = map
        .entries
        .into_iter()
        .map(|(dsh_id, e)| MappedSession {
            dsh_id,
            convo_id: e.convo_id,
            source_path: PathBuf::from(e.source_path),
        })
        .collect();
    out.sort_by(|a, b| a.dsh_id.cmp(&b.dsh_id));
    Ok(out)
}

/// 单会话导入状态。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionStatus {
    /// 已落库（含新建 convo_id）。
    Imported,
    /// 映射命中且会话仍在（重跑跳过，不翻倍）。
    SkippedAlready,
    /// 未执行（dry-run 清单里的坏项，原样透传原因）。
    SkippedError,
    /// 执行失败（含残缺 convo_id —— 残留上报，不删）。
    Failed,
}

/// 单会话导入明细。
#[derive(Debug, Clone)]
pub struct SessionImport {
    pub dsh_id: String,
    pub status: SessionStatus,
    pub convo_id: Option<String>,
    /// 源会话文件（R3-d 复核重读源用；`failed()` 构造的也带 —— 调用处给）。
    pub source_path: Option<PathBuf>,
    pub reason: Option<String>,
    pub messages: usize,
    pub skipped_empty: usize,
    pub skipped_roles: usize,
    pub commands_paired: usize,
    pub commands_orphan_run: usize,
    pub commands_orphan_done: usize,
    pub policies: usize,
    pub model: Option<String>,
}

/// R3-c 输出：逐会话明细 + 合计（R3-d 抽样以此为候选集）。
#[derive(Debug, Clone)]
pub struct ImportReport {
    pub sessions: Vec<SessionImport>,
}

impl ImportReport {
    pub fn imported_count(&self) -> usize {
        self.sessions
            .iter()
            .filter(|s| s.status == SessionStatus::Imported)
            .count()
    }

    pub fn total_messages(&self) -> usize {
        self.sessions.iter().map(|s| s.messages).sum()
    }
}

/// 导入给定清单（只取 `importable` 项；写库 + 边车映射落盘）。
///
/// `map_path` 为边车文件全路径（调用方定；测试给临时目录）。
pub fn import_sessions(
    entries: &[SessionEntry],
    store: &NeobotStore,
    map_path: &Path,
) -> Result<ImportReport, NtBotError> {
    let mut map = ImportMap::load(map_path)?;
    let mut sessions = Vec::new();

    for entry in entries {
        if !entry.importable() {
            sessions.push(SessionImport {
                dsh_id: entry.session_id.clone(),
                status: SessionStatus::SkippedError,
                convo_id: None,
                source_path: Some(entry.path.clone()),
                reason: entry.error.clone(),
                messages: 0,
                skipped_empty: 0,
                skipped_roles: 0,
                commands_paired: 0,
                commands_orphan_run: 0,
                commands_orphan_done: 0,
                policies: 0,
                model: None,
            });
            continue;
        }
        sessions.push(import_one(entry, store, &mut map, map_path)?);
    }

    Ok(ImportReport { sessions })
}

/// 单会话：验映射 → 解析验证 → 写库 → 记映射（一步一状态，无静默）。
fn import_one(
    entry: &SessionEntry,
    store: &NeobotStore,
    map: &mut ImportMap,
    map_path: &Path,
) -> Result<SessionImport, NtBotError> {
    let parsed = match parse_session_file(&entry.path) {
        Ok(p) => p,
        Err(e) => {
            return Ok(SessionImport {
                dsh_id: entry.session_id.clone(),
                status: SessionStatus::Failed,
                convo_id: None,
                source_path: Some(entry.path.clone()),
                reason: Some(format!("重解析失败: {e}")),
                messages: 0,
                skipped_empty: 0,
                skipped_roles: 0,
                commands_paired: 0,
                commands_orphan_run: 0,
                commands_orphan_done: 0,
                policies: 0,
                model: None,
            });
        }
    };
    let dsh_id = match &parsed.header {
        Some(h) if !h.id.is_empty() => h.id.clone(),
        _ => entry.session_id.clone(),
    };

    // 幂等：映射命中 + 会话仍在 ⇒ 跳过（会话被删 ⇒ 视为未导过，重导）。
    if let Some(m) = map.entries.get(&dsh_id) {
        if store.get_conversation(&m.convo_id)?.is_some() {
            return Ok(SessionImport {
                dsh_id,
                status: SessionStatus::SkippedAlready,
                convo_id: Some(m.convo_id.clone()),
                source_path: Some(entry.path.clone()),
                reason: None,
                messages: 0,
                skipped_empty: 0,
                skipped_roles: 0,
                commands_paired: 0,
                commands_orphan_run: 0,
                commands_orphan_done: 0,
                policies: 0,
                model: None,
            });
        }
    }

    // ── 验证收集（纯内存；此后写阶段只剩 IO 会炸） ──
    let (pending, skipped_empty, skipped_roles) = expected_messages(&parsed);
    let pairing = pair_commands(&parsed.events);
    let policies = parsed
        .events
        .iter()
        .filter(|e| e.etype == "approval/policy")
        .count();
    let model = parsed
        .events
        .iter()
        .rev()
        .find(|e| e.etype == "model/selection")
        .and_then(|e| {
            let provider = e.data.get("provider").and_then(|v| v.as_str())?;
            let model = e.data.get("model").and_then(|v| v.as_str())?;
            Some(format!("{provider}/{model}"))
        });

    // 标题：首条 user 文（80 字截断，字符边界）→ cwd 尾段 → dsh id。
    let title = first_user_text(&pending)
        .map(|t| truncate_chars(&t, 80))
        .filter(|t| !t.trim().is_empty())
        .or_else(|| {
            parsed
                .header
                .as_ref()
                .and_then(|h| h.cwd.clone())
                .and_then(|cwd| {
                    cwd.rsplit('/').next().map(str::to_owned).filter(|s| !s.trim().is_empty())
                })
        })
        .unwrap_or_else(|| dsh_id.clone());
    if title.trim().is_empty() {
        return Ok(failed(&dsh_id, "标题为空（无文本/cwd/id，全空会话）", &entry.path));
    }

    // ── 写库 ──
    let convo_id = match store.create_conversation("dm", &title, &[]) {
        Ok(id) => id,
        Err(e) => return Ok(failed(&dsh_id, &format!("建会话失败: {e}"), &entry.path)),
    };
    let mut wrote = 0usize;
    for (role, text) in &pending {
        if let Err(e) = store.append_message(&convo_id, role, text) {
            return Ok(SessionImport {
                dsh_id,
                status: SessionStatus::Failed,
                convo_id: Some(convo_id),
                source_path: Some(entry.path.clone()),
                reason: Some(format!("写第 {wrote} 条消息失败（残缺上报，不删残留）: {e}")),
                messages: wrote,
                skipped_empty,
                skipped_roles,
                commands_paired: pairing.pairs.len(),
                commands_orphan_run: pairing.orphan_runs.len(),
                commands_orphan_done: pairing.orphan_dones.len(),
                policies,
                model,
            });
        }
        wrote += 1;
    }

    map.entries.insert(
        dsh_id.clone(),
        MapEntry {
            convo_id: convo_id.clone(),
            imported_at: chrono::Utc::now().to_rfc3339(),
            source_path: entry.path.to_string_lossy().into_owned(),
        },
    );
    map.save(map_path)?;

    Ok(SessionImport {
        dsh_id,
        status: SessionStatus::Imported,
        convo_id: Some(convo_id),
        source_path: Some(entry.path.clone()),
        reason: None,
        messages: wrote,
        skipped_empty,
        skipped_roles,
        commands_paired: pairing.pairs.len(),
        commands_orphan_run: pairing.orphan_runs.len(),
        commands_orphan_done: pairing.orphan_dones.len(),
        policies,
        model,
    })
}

/// 期望消息（R3-c 与 R3-d 的唯一共同源 —— 过滤口径改一处两边同变，
/// 防“导入与复核各算各的”式 drift）。
///
/// 返回（(role,text) 按文件序，跳过的空文本数，跳过的非法角色数）。
pub(crate) fn expected_messages(
    parsed: &crate::nt_dsh_session::ParsedSession,
) -> (Vec<(String, String)>, usize, usize) {
    let mut pending = Vec::new();
    let mut skipped_empty = 0usize;
    let mut skipped_roles = 0usize;
    for ev in &parsed.events {
        for msg in spliced_messages(ev) {
            if msg.role != "user" && msg.role != "assistant" {
                skipped_roles += 1;
                continue;
            }
            if msg.text.trim().is_empty() {
                skipped_empty += 1;
                continue;
            }
            pending.push((msg.role, msg.text));
        }
    }
    (pending, skipped_empty, skipped_roles)
}

/// 首条 user 文（标题源；无 user 文 ⇒ `None` 走回落链）。
fn first_user_text(pending: &[(String, String)]) -> Option<String> {
    pending
        .iter()
        .find(|(role, _)| role == "user")
        .map(|(_, text)| text.clone())
}

/// 按字符数截断（不劈开 UTF-8 边界；`title` 列限 80 字）。
fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_owned();
    }
    s.chars().take(max).collect()
}

fn failed(dsh_id: &str, reason: &str, source: &Path) -> SessionImport {
    SessionImport {
        dsh_id: dsh_id.to_owned(),
        status: SessionStatus::Failed,
        convo_id: None,
        source_path: Some(source.to_owned()),
        reason: Some(reason.to_owned()),
        messages: 0,
        skipped_empty: 0,
        skipped_roles: 0,
        commands_paired: 0,
        commands_orphan_run: 0,
        commands_orphan_done: 0,
        policies: 0,
        model: None,
    }
}

#[cfg(test)]
mod tests {
    use super::{IMPORT_MAP_FILE_NAME, SessionStatus, import_sessions};
    use crate::nt_dsh_report::{SESSION_FILE_NAME, scan_harness};
    use crate::nt_store::NeobotStore;
    use std::path::{Path, PathBuf};

    const SESS_A: &str = concat!(
        "{\"type\":\"session\",\"version\":4,\"id\":\"sess-a\",\"createdAt\":100,\"cwd\":\"/w/alpha\",\"agentPreset\":\"standard\"}\n",
        "{\"type\":\"permission/preset\",\"seq\":0,\"time\":101,\"data\":{\"preset\":\"workspace-write\"}}\n",
        "{\"type\":\"agent/inbox/spliced\",\"seq\":1,\"time\":102,\"data\":{\"inserted\":[{\"role\":\"user\",\"id\":\"m1\",\"content\":[{\"type\":\"text\",\"text\":\"hello dsh\"}]}]}}\n",
        "{\"type\":\"agent/inbox/spliced\",\"seq\":2,\"time\":103,\"data\":{\"inserted\":[{\"role\":\"assistant\",\"id\":\"m2\",\"content\":[{\"type\":\"text\",\"text\":\"hi there\"}]}]}}\n",
        "{\"type\":\"command/run\",\"seq\":3,\"time\":104,\"data\":{\"commandId\":\"c1\",\"name\":\"permission\",\"args\":\" x\"}}\n",
        "{\"type\":\"command/done\",\"seq\":4,\"time\":105,\"data\":{\"commandId\":\"c1\",\"kind\":\"success\",\"text\":\"ok\"}}\n",
        "{\"type\":\"approval/policy\",\"seq\":5,\"time\":106,\"data\":{\"policy\":\"ask\"}}\n",
        "{\"type\":\"model/selection\",\"seq\":6,\"time\":107,\"data\":{\"provider\":\"deepseek-official\",\"model\":\"deepseek-flash\"}}\n",
    );

    // B：孤儿 done + 空文本 + 非法角色 + 超长首文（标题截断门）。
    const SESS_B: &str = concat!(
        "{\"type\":\"session\",\"version\":4,\"id\":\"sess-b\",\"createdAt\":200,\"cwd\":\"/w/beta\"}\n",
        "{\"type\":\"command/done\",\"seq\":0,\"time\":201,\"data\":{\"commandId\":\"ghost\",\"kind\":\"success\",\"text\":\"no run\"}}\n",
        "{\"type\":\"agent/inbox/spliced\",\"seq\":1,\"time\":202,\"data\":{\"inserted\":[{\"role\":\"user\",\"id\":\"m1\",\"content\":[{\"type\":\"text\",\"text\":\"\"}]}]}}\n",
        "{\"type\":\"agent/inbox/spliced\",\"seq\":2,\"time\":203,\"data\":{\"inserted\":[{\"role\":\"system\",\"id\":\"m2\",\"content\":[{\"type\":\"text\",\"text\":\"sys note\"}]}]}}\n",
    );

    fn write_session(dir: &Path, ws: &str, sess: &str, jsonl: &str) {
        let d = dir.join("sessions").join(ws).join(sess);
        std::fs::create_dir_all(&d).expect("建会话目录");
        let bytes = zstd::encode_all(jsonl.as_bytes(), 0).expect("测试内压缩");
        std::fs::write(d.join(SESSION_FILE_NAME), bytes).expect("写会话文件");
    }

    fn setup_two() -> (PathBuf, NeobotStore, PathBuf) {
        let root = crate::nt_testutil::temp_dir("dsh-import");
        write_session(&root, "ws", "sess-a", SESS_A);
        write_session(&root, "ws", "sess-b", SESS_B);
        let bad = root.join("sessions").join("ws").join("bad");
        std::fs::create_dir_all(&bad).expect("建坏目录");
        std::fs::write(bad.join(SESSION_FILE_NAME), b"not-zstd").expect("写坏文件");
        let store = NeobotStore::open(":memory:").expect("内存库");
        let map = root.join(IMPORT_MAP_FILE_NAME);
        (root, store, map)
    }

    #[test]
    fn 导入样本库_消息落库对得上_坏项不挡路() {
        let (root, store, map) = setup_two();
        let report = scan_harness(&root).expect("先出清单");
        assert_eq!(report.session_count(), 3);
        let imp = import_sessions(&report.entries, &store, &map).expect("导入");
        assert_eq!(imp.sessions.len(), 3, "坏项也在明细里（SkippedError）");

        let a = imp.sessions.iter().find(|s| s.dsh_id == "sess-a").expect("A 在");
        assert_eq!(a.status, SessionStatus::Imported);
        assert_eq!(a.messages, 2, "user + assistant 各一条");
        assert_eq!(a.commands_paired, 1, "c1 成对计数");
        assert_eq!(a.policies, 1);
        assert_eq!(
            a.model.as_deref(),
            Some("deepseek-official/deepseek-flash")
        );
        let cid = a.convo_id.clone().expect("A 有会话");
        let msgs = store.list_messages(&cid).expect("读回消息");
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[0].role, "user");
        assert_eq!(msgs[0].text, "hello dsh");
        assert_eq!(msgs[1].role, "assistant");
        let convos = store.list_all_conversations().expect("会话列表");
        assert!(convos.iter().any(|c| c.id == cid && c.title == "hello dsh"));

        let b = imp.sessions.iter().find(|s| s.dsh_id == "sess-b").expect("B 在");
        assert_eq!(b.status, SessionStatus::Imported, "B 仍建会话（标题回落）");
        assert_eq!(b.messages, 0, "空文本 + 非法角色全跳过");
        assert_eq!(b.skipped_empty, 1);
        assert_eq!(b.skipped_roles, 1);
        assert_eq!(b.commands_orphan_done, 1, "孤儿 done 计数不编造调用");
        let bconv = store
            .list_all_conversations()
            .expect("列表")
            .into_iter()
            .find(|c| Some(&c.id) == b.convo_id.as_ref())
            .expect("B 会话在");
        assert_eq!(bconv.title, "beta", "无 user 文 ⇒ cwd 尾段回落");

        let bad = imp.sessions.iter().find(|s| s.dsh_id == "bad").expect("坏项在");
        assert_eq!(bad.status, SessionStatus::SkippedError, "坏项点名不炸整批");

        // tool_calls 表零行（配平只计数，从不落 tool 行 —— 无 task 伪造）。
        assert_eq!(imp.total_messages(), 2);
        assert_eq!(imp.imported_count(), 2);
    }

    #[test]
    fn 幂等_重跑不翻倍() {
        let (root, store, map) = setup_two();
        let report = scan_harness(&root).expect("清单");
        let first = import_sessions(&report.entries, &store, &map).expect("首导");
        assert_eq!(first.imported_count(), 2);
        let n_msgs: usize = store
            .list_all_conversations()
            .expect("列表")
            .iter()
            .map(|c| store.list_messages(&c.id).expect("读消息").len())
            .sum();
        let second = import_sessions(&report.entries, &store, &map).expect("重跑");
        let rerun_imported = second
            .sessions
            .iter()
            .filter(|s| s.status == SessionStatus::Imported)
            .count();
        assert_eq!(rerun_imported, 0, "重跑零新建");
        assert_eq!(
            second
                .sessions
                .iter()
                .filter(|s| s.status == SessionStatus::SkippedAlready)
                .count(),
            2,
            "两好会话全命中映射"
        );
        let n_msgs2: usize = store
            .list_all_conversations()
            .expect("列表2")
            .iter()
            .map(|c| store.list_messages(&c.id).expect("读消息2").len())
            .sum();
        assert_eq!(n_msgs, n_msgs2, "消息数一字不变");
    }

    #[test]
    fn 映射在会话被删后重导_不静默丢() {
        let (root, store, map) = setup_two();
        let report = scan_harness(&root).expect("清单");
        let first = import_sessions(&report.entries, &store, &map).expect("首导");
        let cid = first.sessions.iter().find(|s| s.dsh_id == "sess-a").expect("A").convo_id.clone().expect("cid");
        store.delete_conversation(&cid).expect("删 A 会话");
        let second = import_sessions(&report.entries, &store, &map).expect("重跑");
        let a2 = second.sessions.iter().find(|s| s.dsh_id == "sess-a").expect("A2");
        assert_eq!(
            a2.status,
            SessionStatus::Imported,
            "映射命中但会话已无 ⇒ 重导（不静默丢）"
        );
        assert_ne!(a2.convo_id.as_deref(), Some(cid.as_str()), "新会话新 id");
    }

    #[test]
    fn 坏映射文件显错停机_不清零() {
        let (root, store, map) = setup_two();
        std::fs::write(&map, b"{broken json").expect("写坏映射");
        let report = scan_harness(&root).expect("清单");
        let err = import_sessions(&report.entries, &store, &map).expect_err("坏映射必须停机");
        assert!(
            err.to_string().contains("映射"),
            "错误串点名映射：{err}"
        );
        assert_eq!(
            store.list_all_conversations().expect("列表").len(),
            0,
            "停机前零写入（先读映射再动库）"
        );
    }

    #[test]
    fn 超长首文标题截断80字() {
        let root = crate::nt_testutil::temp_dir("dsh-import-long");
        let long = "字".repeat(100);
        let jsonl = format!(
            "{{\"type\":\"session\",\"version\":4,\"id\":\"sess-long\",\"createdAt\":1}}\n{{\"type\":\"agent/inbox/spliced\",\"seq\":0,\"data\":{{\"inserted\":[{{\"role\":\"user\",\"id\":\"m\",\"content\":[{{\"type\":\"text\",\"text\":\"{long}\"}}]}}]}}}}\n"
        );
        write_session(&root, "ws", "sess-long", &jsonl);
        let store = NeobotStore::open(":memory:").expect("内存库");
        let map = root.join(IMPORT_MAP_FILE_NAME);
        let report = scan_harness(&root).expect("清单");
        let imp = import_sessions(&report.entries, &store, &map).expect("导入");
        let s = &imp.sessions[0];
        assert_eq!(s.status, SessionStatus::Imported);
        let cid = s.convo_id.clone().expect("cid");
        let title = store.get_convo_title(&cid).expect("标题").expect("有标题");
        assert_eq!(title.chars().count(), 80, "80 字截断（字符边界）");
    }
}

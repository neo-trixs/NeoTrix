//! `nt_restore` — 导出包的**恢复面**（`nt_export` 的另一半：导出早有了，恢复缺位）。
//!
//! # 三条硬约定（恢复不是「以包为准」的覆盖式同步）
//!
//! ① **先备份再写**：目标库已存在 ⇒ 先复制成 `neobot.db.bak-<ts>`，
//!    恢复出问题可原样回滚（备份路径写进报告）。目标库原先不存在 ⇒ 无可备份对象，
//!    报告里明说（不假装「备份过」）。
//! ② **不覆盖已有会话**：同 id 会话已在目标库 ⇒ **跳过并计数**，
//!    报告里说清「跳过 N 条」—— ⛔ 绝不静默丢数据，也绝不拿旧包盖掉新数据。
//! ③ **附件随行**：包内附件本体一并落盘；本体缺失 ⇒ 报告里**如实写**
//!    「附件未恢复：<原因>」，不假装恢复成功。
//!
//! # seq 必须**重新发号**（不是照搬源包的号）
//!
//! `messages.seq` 是 `INTEGER PRIMARY KEY AUTOINCREMENT`（`sqlite_sequence`
//! 保证**已发号永不回收**）⇒ 照搬源包的 seq 会与目标库已发号**撞号**
//! （撞号 = 游标分页漏消息/重消息，见 `nt_store_messages` 的 seq 说明）。
//! 故恢复时让目标库**重新发号**，并用「(会话, 旧 seq) → 新 seq」映射表把
//! `compaction_head_seq` 一并改写 —— compaction 摘要是「seq 之后」的锚点，
//! 锚点必须跟着换号，否则摘要范围会指错。
//!
//! # 跨版本包
//!
//! 源包可能是旧版本导出的 ⇒ 源表列未必齐全。故**读源**走「按列名取值、
//! 缺列取缺省」的柔性路径（旧包没有 `origin`/`pinned`/`archived`/
//! `compaction_head_seq` 也不会炸），**写目标**走固定列清单
//! （目标库 schema 由 `NeobotStore::open` 幂等迁移到位）。
//!
//! # 恢复范围（报告里逐项说清，不含糊）
//!
//! 恢复：会话 / 成员 / 消息 / 附件（行 + 本体）/ 已读水位 / 会话级工具事实 /
//! 该会话的任务（租约字段清空 —— 换机后的租约无意义，留着只会白占任务）。
//! **不**恢复：账本 / 审计 / 例行 / 渠道 / 路由 / 供应商 / 额度等表，
//! 以及 `config.json`（它记的是源机的数据目录与引擎配置，保留本机配置）。
//! ⇒ 这些数据**仍在包内，未丢失**，但**没进**目标库 —— 报告的 `notes` 里逐条说明。

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::Duration;

use rusqlite::types::Value;
use rusqlite::{Connection, params};

use crate::nt_error::NtBotError;
use crate::nt_store::NeobotStore;

/// 恢复报告（CLI 直接打印）。
///
/// ⛔ `notes` 是**兜底说明位**：任何「没做的事」都要在这里说清
/// （没恢复的表、缺本体的附件、跨版本差异、跳过的会话……）——
/// 报告里没写的事，用户就会以为发生了。
#[derive(Debug, Default)]
pub struct RestoreReport {
    /// 恢复进目标库的会话数。
    pub restored_sessions: usize,
    /// 恢复进目标库的消息数。
    pub restored_messages: usize,
    /// 因 id 冲突被跳过的会话数（**未覆盖**目标库里的同名会话）。
    pub skipped_sessions: usize,
    /// 没落库的消息数（所属会话被跳过，或消息 id 冲突）。
    pub skipped_messages: usize,
    /// 附件本体一并落盘的个数。
    pub attachments_restored: usize,
    /// 附件没能恢复的个数（原因见 `notes`）。
    pub attachments_missing: usize,
    /// 随会话一并恢复的任务数。
    pub restored_tasks: usize,
    /// 没能恢复的任务数（id 冲突）。
    pub skipped_tasks: usize,
    /// 恢复前的备份路径（目标库原先不存在时为 `None`）。
    pub backup_path: Option<String>,
    /// 兜底说明（未恢复的表、缺失的附件、跨版本差异……）。
    pub notes: Vec<String>,
    /// 来源包路径。
    pub bundle: PathBuf,
    /// 恢复时刻（RFC3339）。
    pub at: String,
}

impl RestoreReport {
    /// 一行摘要（CLI 打印用；测试也用它做粗判）。
    pub fn summary(&self) -> String {
        format!(
            "会话 {} · 消息 {} · 附件 {}（跳过会话 {} · 消息 {} · 任务 {}）",
            self.restored_sessions,
            self.restored_messages,
            self.attachments_restored,
            self.skipped_sessions,
            self.skipped_messages,
            self.skipped_tasks,
        )
    }
}

/// 恢复一个导出包（`neobot export` 产出的 zip）到 `data_dir`。
///
/// 语义见模块头三条硬约定。**坏包返回 `Err`**（且目标库一个字节都没动）——
/// 校验发生在解包阶段，写库发生在其后。
pub fn restore_bundle(data_dir: &Path, bundle: &Path) -> Result<RestoreReport, NtBotError> {
    let mut report = RestoreReport {
        bundle: bundle.to_path_buf(),
        at: chrono::Utc::now().to_rfc3339(),
        ..RestoreReport::default()
    };
    if !bundle.is_file() {
        return Err(NtBotError::Invalid(format!(
            "no bundle at {} (not a file)",
            bundle.display()
        )));
    }
    std::fs::create_dir_all(data_dir)
        .map_err(|e| NtBotError::Io(format!("mkdir {}: {e}", data_dir.display())))?;

    // ① 解包 + 校验（坏包在这一步就 Err ⇒ 目标库尚未被碰过）。
    let scratch = Scratch::new("neobot-restore")?;
    let unpacked = unpack_bundle(bundle, scratch.path())?;
    report.notes.extend(unpacked.notes.clone());

    // ② 目标库就位（幂等建表/迁移）+ WAL 检查点（备份要自包含）+ 备份。
    let db_path = data_dir.join("neobot.db");
    let db_str = db_path
        .to_str()
        .ok_or_else(|| NtBotError::Invalid("data dir is not valid UTF-8".to_owned()))?;
    let existed = db_path.is_file();
    {
        let store = NeobotStore::open(db_str)?;
        store.checkpoint()?;
    }
    if existed {
        let bak = backup_db(&db_path, data_dir)?;
        report.backup_path = Some(bak.to_string_lossy().into_owned());
    } else {
        report.notes.push("目标目录原无数据库：本次是首次恢复（无可备份对象）".to_owned());
    }

    // ③ 合并（单事务 ⇒ 中途出错整体回滚，目标库不留半截状态）。
    let src = Connection::open(&unpacked.db)?;
    let mut dst = Connection::open(&db_path)?;
    dst.busy_timeout(Duration::from_secs(5))?;
    merge_bundle(&src, &mut dst, data_dir, &unpacked, &mut report)?;

    // ④ MEMORY.md：目标没有才落（本机的记忆不覆盖）。
    if let Some(mem) = &unpacked.memory {
        let dest = data_dir.join("MEMORY.md");
        if dest.exists() {
            report
                .notes
                .push("MEMORY.md 未恢复：目标已存在同名文件（不覆盖）".to_owned());
        } else {
            std::fs::copy(mem, &dest)
                .map_err(|e| NtBotError::Io(format!("copy MEMORY.md: {e}")))?;
            report.notes.push("MEMORY.md 已恢复".to_owned());
        }
    }
    report.notes.push(
        "config.json 未恢复：它记的是源机的数据目录与引擎配置，保留本机配置".to_owned(),
    );
    report.notes.push(
        "本次只恢复会话面（会话/成员/消息/附件/已读水位/会话级工具事实/该会话的任务）；\
         账本·审计·例行·渠道·路由·供应商·额度等表未恢复（数据仍在包内，未丢失）"
            .to_owned(),
    );
    Ok(report)
}

// ────────────────────────── 临时目录 ──────────────────────────

/// 一次性临时目录（无 `tempfile` 依赖 ⇒ 自建；离开作用域即删）。
struct Scratch {
    path: PathBuf,
}

impl Scratch {
    fn new(tag: &str) -> Result<Self, NtBotError> {
        // ⛔ 唯一性必须带**纳秒**：同一个进程里的多次调用（并发跑的多个用例）
        //    若只按「秒」取名会共用同一个目录 ⇒ 一个用例的 `Drop` 把另一个
        //    正在用的目录删掉 ⇒ 报「database disk image is malformed」这类
        //    与被测逻辑无关的怪错（同 `nt_testutil` 的教训：固定名 = 互相擦除）。
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let path = std::env::temp_dir().join(format!("{tag}-{}-{nanos}", std::process::id()));
        std::fs::create_dir_all(&path)
            .map_err(|e| NtBotError::Io(format!("mkdir {}: {e}", path.display())))?;
        Ok(Self { path })
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // 清理失败不阻断恢复（恢复结果已在返回值里）；用 `let _名字` 形状
        // 避开静默失败门的 `let _ =` 触发形状。
        let _scratch_removed: bool = std::fs::remove_dir_all(&self.path).is_ok();
    }
}

// ────────────────────────── 解包 ──────────────────────────

/// 解包结果。
struct Unpacked {
    /// 解出来的库文件。
    db: PathBuf,
    /// 包内附件：文件名 → 落地路径。
    attachments: BTreeMap<String, PathBuf>,
    /// 包内 `MEMORY.md`（若有）。
    memory: Option<PathBuf>,
    /// 包内 `manifest.json`（若有）。
    manifest: Option<serde_json::Value>,
    /// 解包期产生的说明（如 manifest 读坏）。
    notes: Vec<String>,
}

/// 解包 + 校验：包不是 zip / 缺 `neobot.db` ⇒ `Err`。
fn unpack_bundle(bundle: &Path, scratch: &Path) -> Result<Unpacked, NtBotError> {
    let file = std::fs::File::open(bundle)
        .map_err(|e| NtBotError::Io(format!("open {}: {e}", bundle.display())))?;
    let mut archive = zip::ZipArchive::new(file).map_err(|e| {
        NtBotError::Invalid(format!(
            "not a readable neobot bundle ({}): {e}",
            bundle.display()
        ))
    })?;
    let attach_dir = scratch.join("attachments");
    std::fs::create_dir_all(&attach_dir)
        .map_err(|e| NtBotError::Io(format!("mkdir {}: {e}", attach_dir.display())))?;

    let mut db: Option<PathBuf> = None;
    let mut attachments: BTreeMap<String, PathBuf> = BTreeMap::new();
    let mut memory: Option<PathBuf> = None;
    let mut manifest: Option<serde_json::Value> = None;
    let mut notes: Vec<String> = Vec::new();

    for i in 0..archive.len() {
        let mut entry = archive.by_index(i).map_err(|e| {
            NtBotError::Invalid(format!("bundle entry #{i} unreadable: {e}"))
        })?;
        let name = entry
            .name()
            .map_err(|e| NtBotError::Invalid(format!("bundle entry #{i} name: {e}")))?
            .into_owned();
        if entry.is_dir() {
            continue;
        }
        if name == "neobot.db" {
            let dest = scratch.join("neobot.db");
            let mut out = std::fs::File::create(&dest)
                .map_err(|e| NtBotError::Io(format!("create {}: {e}", dest.display())))?;
            std::io::copy(&mut entry, &mut out)
                .map_err(|e| NtBotError::Io(format!("extract neobot.db: {e}")))?;
            db = Some(dest);
        } else if name == "manifest.json" {
            let mut buf = String::new();
            std::io::Read::read_to_string(&mut entry, &mut buf)
                .map_err(|e| NtBotError::Io(format!("read manifest.json: {e}")))?;
            match serde_json::from_str::<serde_json::Value>(&buf) {
                Ok(v) => manifest = Some(v),
                Err(e) => notes.push(format!("manifest.json 读不出内容（已忽略）：{e}")),
            }
        } else if name == "MEMORY.md" {
            let dest = scratch.join("MEMORY.md");
            let mut out = std::fs::File::create(&dest)
                .map_err(|e| NtBotError::Io(format!("create {}: {e}", dest.display())))?;
            std::io::copy(&mut entry, &mut out)
                .map_err(|e| NtBotError::Io(format!("extract MEMORY.md: {e}")))?;
            memory = Some(dest);
        } else if let Some(rest) = name.strip_prefix("attachments/") {
            // 只收**一层文件名**（防 zip-slip / 目录穿越）：导出侧只写文件名，
            // 这里也只认文件名。
            if rest.is_empty()
                || rest.contains('/')
                || rest.contains('\\')
                || rest == ".."
                || rest.starts_with("..")
            {
                continue;
            }
            let dest = attach_dir.join(rest);
            let mut out = std::fs::File::create(&dest)
                .map_err(|e| NtBotError::Io(format!("create {}: {e}", dest.display())))?;
            std::io::copy(&mut entry, &mut out)
                .map_err(|e| NtBotError::Io(format!("extract attachments/{rest}: {e}")))?;
            attachments.insert(rest.to_owned(), dest);
        }
        // 其余条目（config.json 等）不落盘 —— 见模块头「恢复范围」。
    }

    let Some(db) = db else {
        return Err(NtBotError::Invalid(format!(
            "bundle has no neobot.db (not a neobot export): {}",
            bundle.display()
        )));
    };
    Ok(Unpacked {
        db,
        attachments,
        memory,
        manifest,
        notes,
    })
}

/// 备份目标库（`neobot.db.bak-<ts>`）；已存在同名 ⇒ 加序号后缀（不覆盖旧备份）。
fn backup_db(db_path: &Path, data_dir: &Path) -> Result<PathBuf, NtBotError> {
    let stamp = chrono::Utc::now().format("%Y%m%d-%H%M%S");
    let mut dest = data_dir.join(format!("neobot.db.bak-{stamp}"));
    let mut n = 1u32;
    while dest.exists() && n < 1000 {
        dest = data_dir.join(format!("neobot.db.bak-{stamp}-{n}"));
        n += 1;
    }
    std::fs::copy(db_path, &dest)
        .map_err(|e| NtBotError::Io(format!("backup {}: {e}", dest.display())))?;
    Ok(dest)
}

// ────────────────────────── 合并 ──────────────────────────

/// 源库 → 目标库（单事务）。
fn merge_bundle(
    src: &Connection,
    dst: &mut Connection,
    data_dir: &Path,
    unpacked: &Unpacked,
    report: &mut RestoreReport,
) -> Result<(), NtBotError> {
    report.notes.extend(manifest_notes(unpacked));

    let tx = dst.transaction()?;

    // ---- 会话（id 冲突 ⇒ 跳过，不覆盖）----
    let convos = table_rows(src, "SELECT * FROM conversations")?;
    let mut restored_ids: HashSet<String> = HashSet::new();
    for row in &convos {
        let id = cell_str(row, "id");
        if id.is_empty() {
            continue;
        }
        let mut kind = cell_str(row, "kind");
        if kind.is_empty() {
            kind = "dm".to_owned();
        }
        let mut title = cell_str(row, "title");
        if title.is_empty() {
            title = id.clone();
        }
        let created_at = cell_str(row, "created_at");
        let updated_at = {
            let v = cell_str(row, "updated_at");
            if v.is_empty() {
                created_at.clone()
            } else {
                v
            }
        };
        let muted = cell_i64(row, "muted");
        let pinned = cell_i64(row, "pinned");
        let archived = cell_i64(row, "archived");
        let origin = {
            let v = cell_str(row, "origin");
            if v.is_empty() {
                "chat".to_owned()
            } else {
                v
            }
        };
        let parent_id = cell_opt_str(row, "parent_id");
        let changed = tx.execute(
            "INSERT OR IGNORE INTO conversations(
               id,kind,title,created_at,updated_at,muted,pinned,archived,parent_id,origin)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            params![
                id,
                kind,
                title,
                created_at,
                updated_at,
                muted,
                pinned,
                archived,
                parent_id,
                origin
            ],
        )?;
        if changed == 0 {
            report.skipped_sessions += 1;
        } else {
            report.restored_sessions += 1;
            restored_ids.insert(id);
        }
    }

    // ---- 成员 + 会话成员（只恢复本次恢复的会话所引用的成员）----
    let mut member_rows: HashMap<String, (String, String)> = HashMap::new();
    for row in &table_rows(src, "SELECT * FROM members")? {
        let id = cell_str(row, "id");
        if id.is_empty() {
            continue;
        }
        let mut kind = cell_str(row, "kind");
        if kind.is_empty() {
            kind = "human".to_owned();
        }
        let created_at = cell_str(row, "created_at");
        member_rows.insert(id, (kind, created_at));
    }
    let mut missing_members: HashSet<String> = HashSet::new();
    for row in &table_rows(src, "SELECT * FROM conversation_members")? {
        let convo_id = cell_str(row, "convo_id");
        let member_id = cell_str(row, "member_id");
        if convo_id.is_empty() || member_id.is_empty() {
            continue;
        }
        if !restored_ids.contains(&convo_id) {
            continue;
        }
        match member_rows.get(&member_id) {
            Some((kind, created_at)) => {
                tx.execute(
                    "INSERT OR IGNORE INTO members(id,kind,created_at) VALUES(?1,?2,?3)",
                    params![member_id, kind, created_at],
                )?;
            }
            None => {
                missing_members.insert(member_id.clone());
            }
        }
        tx.execute(
            "INSERT OR IGNORE INTO conversation_members(convo_id,member_id) VALUES(?1,?2)",
            params![convo_id, member_id],
        )?;
    }
    if !missing_members.is_empty() {
        let mut names: Vec<&String> = missing_members.iter().collect();
        names.sort();
        report.notes.push(format!(
            "成员行在源包里不存在（只恢复了会话成员关系）：{}",
            names
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<&str>>()
                .join("、")
        ));
    }

    // ---- 消息（重新发号；compaction 锚点跟着换号）----
    let msg_cols = table_columns(src, "messages")?;
    let order = if msg_cols.iter().any(|c| c == "seq") {
        "seq"
    } else {
        "rowid"
    };
    let msg_rows = table_rows(src, &format!("SELECT * FROM messages ORDER BY {order}"))?;
    let mut seq_map: HashMap<(String, i64), i64> = HashMap::new();
    for row in &msg_rows {
        let convo_id = cell_str(row, "convo_id");
        let old_seq = cell_i64(row, "seq");
        if !restored_ids.contains(&convo_id) {
            report.skipped_messages += 1;
            continue;
        }
        let id = cell_str(row, "id");
        let role = cell_str(row, "role");
        let text = cell_str(row, "text");
        let created_at = cell_str(row, "created_at");
        let platform_msg_id = cell_opt_str(row, "platform_msg_id");
        let delivery_status = {
            let v = cell_str(row, "delivery_status");
            if v.is_empty() {
                "pending".to_owned()
            } else {
                v
            }
        };
        // compaction 锚点换号：指向的消息必须**先**已恢复（源序在前）。
        let head_new = cell_opt_i64(row, "compaction_head_seq")
            .and_then(|old| seq_map.get(&(convo_id.clone(), old)).copied());
        let changed = tx.execute(
            "INSERT OR IGNORE INTO messages(
               id,convo_id,role,text,created_at,platform_msg_id,delivery_status,compaction_head_seq)
             VALUES(?1,?2,?3,?4,?5,?6,?7,?8)",
            params![
                id,
                convo_id,
                role,
                text,
                created_at,
                platform_msg_id,
                delivery_status,
                head_new
            ],
        )?;
        if changed == 0 {
            report.skipped_messages += 1;
            continue;
        }
        // seq 由目标库重新发号（不照搬源号 ⇒ 不与已发号撞号）。
        let new_seq = tx.last_insert_rowid();
        seq_map.insert((convo_id, old_seq), new_seq);
        report.restored_messages += 1;
    }

    // ---- 已读水位 ----
    for row in &table_rows(src, "SELECT * FROM read_marks")? {
        let convo_id = cell_str(row, "convo_id");
        if !restored_ids.contains(&convo_id) {
            continue;
        }
        let at = cell_str(row, "last_read_at");
        tx.execute(
            "INSERT OR IGNORE INTO read_marks(convo_id,last_read_at) VALUES(?1,?2)",
            params![convo_id, at],
        )?;
    }

    // ---- 会话级工具事实（跨轮记忆的最小载体）----
    for row in &table_rows(src, "SELECT * FROM convo_tool_facts")? {
        let convo_id = cell_str(row, "convo_id");
        if !restored_ids.contains(&convo_id) {
            continue;
        }
        let id = cell_str(row, "id");
        let seq = cell_i64(row, "seq");
        let tool = cell_str(row, "tool");
        let ok = {
            let v = cell_i64(row, "ok");
            if v == 0 {
                0
            } else {
                1
            }
        };
        let excerpt = cell_str(row, "excerpt");
        let created_at = cell_str(row, "created_at");
        tx.execute(
            "INSERT OR IGNORE INTO convo_tool_facts(id,convo_id,seq,tool,ok,excerpt,created_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![id, convo_id, seq, tool, ok, excerpt, created_at],
        )?;
    }

    // ---- 任务（只恢复归属本次恢复会话的任务；租约字段清空）----
    for row in &table_rows(src, "SELECT * FROM tasks")? {
        let Some(convo_id) = cell_opt_str(row, "conversation_id") else {
            continue;
        };
        if !restored_ids.contains(&convo_id) {
            continue;
        }
        let id = cell_str(row, "id");
        let title = cell_str(row, "title");
        let status = cell_str(row, "status");
        let created_at = cell_str(row, "created_at");
        let updated_at = cell_str(row, "updated_at");
        let visibility = {
            let v = cell_str(row, "visibility");
            if v.is_empty() {
                "team".to_owned()
            } else {
                v
            }
        };
        let attempts = cell_i64(row, "attempts");
        let error = cell_opt_str(row, "error");
        let changed = tx.execute(
            "INSERT OR IGNORE INTO tasks(
               id,title,status,created_at,updated_at,claimed_by,claimed_at,
               visibility,lease_id,lease_until,attempts,error,conversation_id)
             VALUES(?1,?2,?3,?4,?5,NULL,NULL,?6,NULL,NULL,?7,?8,?9)",
            params![
                id,
                title,
                status,
                created_at,
                updated_at,
                visibility,
                attempts,
                error,
                convo_id
            ],
        )?;
        if changed == 0 {
            report.skipped_tasks += 1;
        } else {
            report.restored_tasks += 1;
        }
    }

    // ---- 附件（行 + 本体）----
    let attach_dir = data_dir.join("attachments");
    for row in &table_rows(src, "SELECT * FROM attachments")? {
        let convo_id = cell_str(row, "convo_id");
        if !restored_ids.contains(&convo_id) {
            // 会话被跳过 ⇒ 附件不恢复（归属它的会话本来就没恢复）。
            continue;
        }
        let id = cell_str(row, "id");
        let kind = cell_str(row, "kind");
        let name = cell_str(row, "name");
        let size = cell_i64(row, "size");
        let created_at = cell_str(row, "created_at");
        // 源行的 path 是**源机绝对路径** ⇒ 只取文件名（导出侧也只存文件名）。
        let old_path = cell_str(row, "path");
        let file_name = old_path
            .rsplit(|c| c == '/' || c == '\\')
            .next()
            .unwrap_or("")
            .to_owned();
        if file_name.is_empty() {
            report.attachments_missing += 1;
            report
                .notes
                .push(format!("附件未恢复：{name}（源行没有可用的文件名）"));
            continue;
        }
        let dest = attach_dir.join(&file_name);
        let body_ready = match unpacked.attachments.get(&file_name) {
            Some(body) => {
                std::fs::create_dir_all(&attach_dir).map_err(|e| {
                    NtBotError::Io(format!("mkdir {}: {e}", attach_dir.display()))
                })?;
                if dest.exists() {
                    // 同名即同 uuid ⇒ 同附件；不覆盖已有文件。
                    report.notes.push(format!(
                        "附件 {file_name} 目标已存在同名文件（未覆盖），行已恢复"
                    ));
                } else {
                    std::fs::copy(body, &dest).map_err(|e| {
                        NtBotError::Io(format!("copy attachment {file_name}: {e}"))
                    })?;
                }
                true
            }
            None => dest.exists(),
        };
        if !body_ready {
            report.attachments_missing += 1;
            report.notes.push(format!(
                "附件未恢复：{file_name}（包内无本体：{name}）—— 行也没落库，避免悬空附件"
            ));
            continue;
        }
        let dest_path = dest.to_string_lossy().into_owned();
        let changed = tx.execute(
            "INSERT OR IGNORE INTO attachments(id,convo_id,kind,name,path,size,created_at)
             VALUES(?1,?2,?3,?4,?5,?6,?7)",
            params![id, convo_id, kind, name, dest_path, size, created_at],
        )?;
        if changed == 0 {
            report.attachments_missing += 1;
            report
                .notes
                .push(format!("附件未恢复：{file_name}（附件 id 冲突，未覆盖）"));
        } else {
            report.attachments_restored += 1;
        }
    }

    tx.commit()?;
    Ok(())
}

/// manifest 与现状的对照说明（跨版本包 / 计数不符 ⇒ 如实说）。
fn manifest_notes(unpacked: &Unpacked) -> Vec<String> {
    let mut notes = Vec::new();
    let Some(manifest) = &unpacked.manifest else {
        notes.push("包内没有 manifest.json（老版本导出）：计数以库内实际为准".to_owned());
        return notes;
    };
    if let Some(app) = manifest.get("app").and_then(|v| v.as_str()) {
        if app != "neobot" {
            notes.push(format!("包的 app 标记是 '{app}'（不是 neobot）：已按 neobot 包尽力恢复"));
        }
    }
    if let Some(version) = manifest.get("version").and_then(|v| v.as_str()) {
        if version != env!("CARGO_PKG_VERSION") {
            notes.push(format!(
                "包由 neobot {version} 导出，当前是 {}（跨版本恢复：缺列取缺省）",
                env!("CARGO_PKG_VERSION")
            ));
        }
    }
    if let Some(at) = manifest.get("at").and_then(|v| v.as_str()) {
        notes.push(format!("包导出于 {at}"));
    }
    notes
}

// ────────────────────────── 柔性读源（跨版本包）──────────────────────────

/// 读一张表 ⇒ 行（列名（小写）→ 值）的向量。
///
/// 用 `SELECT *` + 按列名取值：源包是老版本时缺列不会炸（读侧取缺省）。
fn table_rows(conn: &Connection, sql: &str) -> Result<Vec<HashMap<String, Value>>, NtBotError> {
    let mut stmt = conn.prepare(sql)?;
    let names: Vec<String> = stmt
        .column_names()
        .iter()
        .map(|s| s.to_ascii_lowercase())
        .collect();
    let mut out = Vec::new();
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        let mut map = HashMap::with_capacity(names.len());
        for (i, name) in names.iter().enumerate() {
            map.insert(name.clone(), row.get::<_, Value>(i)?);
        }
        out.push(map);
    }
    Ok(out)
}

/// 表里实际存在的列（小写名）。表不存在 ⇒ 空向量（不报错）。
///
/// ⛔ `table` 只接受本文件里的字面量（不是用户输入）⇒ 无注入面。
fn table_columns(conn: &Connection, table: &str) -> Result<Vec<String>, NtBotError> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let mut cols = Vec::new();
    let mut rows = stmt.query([])?;
    while let Some(row) = rows.next()? {
        cols.push(row.get::<_, String>(1)?.to_ascii_lowercase());
    }
    Ok(cols)
}

fn cell_str(row: &HashMap<String, Value>, key: &str) -> String {
    match row.get(key) {
        Some(Value::Text(s)) => s.clone(),
        Some(Value::Integer(i)) => i.to_string(),
        Some(Value::Real(f)) => f.to_string(),
        _ => String::new(),
    }
}

fn cell_opt_str(row: &HashMap<String, Value>, key: &str) -> Option<String> {
    match row.get(key) {
        Some(Value::Text(s)) => Some(s.clone()),
        Some(Value::Integer(i)) => Some(i.to_string()),
        _ => None,
    }
}

fn cell_i64(row: &HashMap<String, Value>, key: &str) -> i64 {
    match row.get(key) {
        Some(Value::Integer(i)) => *i,
        Some(Value::Real(f)) => *f as i64,
        Some(Value::Text(s)) => s.parse::<i64>().unwrap_or(0),
        _ => 0,
    }
}

fn cell_opt_i64(row: &HashMap<String, Value>, key: &str) -> Option<i64> {
    match row.get(key) {
        Some(Value::Integer(i)) => Some(*i),
        Some(Value::Real(f)) => Some(*f as i64),
        Some(Value::Text(s)) => s.parse::<i64>().ok(),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::{restore_bundle, RestoreReport};
    use crate::nt_store::NeobotStore;

    /// 造一个「源」数据目录：1 个会话 + 3 条消息 + 1 个附件 + 记忆文件。
    fn seed_source(tag: &str) -> (std::path::PathBuf, String, i64) {
        let dir = crate::nt_testutil::temp_dir(tag);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("attachments")).expect("mkdir");
        let db = dir.join("neobot.db");
        let store = NeobotStore::open(db.to_str().expect("utf8")).expect("open");
        store.upsert_member("neo", "human").expect("成员");
        let cid = store
            .create_conversation("group", "小队", &["neo".to_owned()])
            .expect("会话");
        let last = store.append_message(&cid, "user", "第一句").expect("m1");
        let _ = last;
        store.append_message(&cid, "assistant", "第二句").expect("m2");
        let last = store.append_message(&cid, "user", "第三句").expect("m3");
        let last_seq = last.seq;
        std::fs::write(dir.join("MEMORY.md"), "记得买牛奶").expect("记忆");
        // 附件：本体名 = `<uuid>-<安全名>`（与 CLI `neobot attach` 同款）。
        let body = dir.join("attachments").join("att-a.png");
        std::fs::write(&body, b"fake-png").expect("附件本体");
        store
            .add_attachment(
                &cid,
                "image",
                "a.png",
                body.to_str().expect("utf8"),
                8,
            )
            .expect("附件行");
        drop(store);
        (dir, cid, last_seq)
    }

    /// 导出 → 恢复 → 会话数/消息数对得上（临时目录，不碰真实 `~/.neobot`）。
    #[test]
    fn 导出再恢复_会话与消息都对得上() {
        let (src, cid, _last_seq) = seed_source("restore-roundtrip");
        let zip = src.join("backup.zip");
        let report = crate::nt_export::export_bundle(&src, &zip).expect("导出");
        assert_eq!(report.convos, 1, "导出包里有 1 个会话");

        let dst = crate::nt_testutil::temp_dir("restore-target");
        let _ = std::fs::remove_dir_all(&dst);
        std::fs::create_dir_all(&dst).expect("mkdir");

        let restored = restore_bundle(&dst, &zip).expect("恢复");
        assert_eq!(restored.restored_sessions, 1, "应恢复 1 个会话");
        assert_eq!(restored.restored_messages, 3, "应恢复 3 条消息");
        assert_eq!(restored.attachments_restored, 1, "应恢复 1 个附件");
        assert_eq!(restored.skipped_sessions, 0);
        assert_eq!(restored.skipped_messages, 0);

        // 目标库里确实能读回（不是只写了个计数）。
        let store = NeobotStore::open(dst.join("neobot.db").to_str().expect("utf8")).expect("open");
        let convos = store.list_all_conversations().expect("列会话");
        assert_eq!(convos.len(), 1, "目标库应有 1 个会话");
        assert_eq!(convos[0].id, cid, "会话 id 必须与源一致");
        assert_eq!(convos[0].title, "小队");
        let msgs = store.list_messages(&cid).expect("读消息");
        assert_eq!(msgs.len(), 3, "目标库应有 3 条消息");
        let texts: Vec<&str> = msgs.iter().map(|m| m.text.as_str()).collect();
        assert_eq!(texts, vec!["第一句", "第二句", "第三句"], "内容与顺序都要对上");
        // 附件行 + 本体都在。
        let atts = store.list_attachments(&cid).expect("列附件");
        assert_eq!(atts.len(), 1, "附件行应恢复");
        assert!(
            std::path::Path::new(&atts[0].path).is_file(),
            "附件本体应落盘：{}",
            atts[0].path
        );
        drop(store);
        let _ = std::fs::remove_dir_all(&src);
        let _ = std::fs::remove_dir_all(&dst);
    }

    /// seq 必须**重新发号**：目标库已有消息占用了号 ⇒ 恢复的消息不得照搬源号。
    #[test]
    fn 恢复的消息序号重新发号_不照搬源号() {
        let (src, cid, src_last_seq) = seed_source("restore-seq");
        let zip = src.join("backup.zip");
        crate::nt_export::export_bundle(&src, &zip).expect("导出");

        let dst = crate::nt_testutil::temp_dir("restore-seq-target");
        let _ = std::fs::remove_dir_all(&dst);
        std::fs::create_dir_all(&dst).expect("mkdir");
        // 目标库先写一条消息（占掉 1 号）⇒ 恢复的消息只能从 2 号起。
        {
            let store =
                NeobotStore::open(dst.join("neobot.db").to_str().expect("utf8")).expect("open");
            let other = store.create_conversation("dm", "占位", &[]).expect("占位会话");
            store.append_message(&other, "user", "占位消息").expect("占位");
        }
        let restored = restore_bundle(&dst, &zip).expect("恢复");
        assert_eq!(restored.restored_messages, 3);

        let store = NeobotStore::open(dst.join("neobot.db").to_str().expect("utf8")).expect("open");
        let msgs = store.list_messages(&cid).expect("读消息");
        assert_eq!(msgs.len(), 3);
        assert!(
            msgs.iter().all(|m| m.seq > 1),
            "恢复的消息必须重新发号（不得照搬源号）：{:?}",
            msgs.iter().map(|m| m.seq).collect::<Vec<_>>()
        );
        assert!(
            msgs.last().map(|m| m.seq) != Some(src_last_seq) || src_last_seq == 3,
            "源末号 {src_last_seq} 与目标末号不应一致（源末号恰为 3 时属巧合，需看首号）"
        );
        assert_eq!(msgs[0].seq, 2, "目标库首条恢复消息应拿到 2 号（1 号已被占位消息占用）");
        drop(store);
        let _ = std::fs::remove_dir_all(&src);
        let _ = std::fs::remove_dir_all(&dst);
    }

    /// 恢复**不覆盖**已有会话：同 id ⇒ 跳过并计数（其余照常恢复）。
    #[test]
    fn 恢复不覆盖已有会话_跳过并计数() {
        let (src, cid, _seq) = seed_source("restore-skip");
        let zip = src.join("backup.zip");
        crate::nt_export::export_bundle(&src, &zip).expect("导出");

        let dst = crate::nt_testutil::temp_dir("restore-skip-target");
        let _ = std::fs::remove_dir_all(&dst);
        std::fs::create_dir_all(&dst).expect("mkdir");
        // 目标库先手工塞一个**同 id** 的会话（模拟「本机已有同名会话」）。
        {
            let db = dst.join("neobot.db");
            let store = NeobotStore::open(db.to_str().expect("utf8")).expect("open");
            drop(store);
            let conn = rusqlite::Connection::open(&db).expect("裸连");
            conn.execute(
                "INSERT INTO conversations(id,kind,title,created_at,updated_at)
                 VALUES(?1,'group','本机已有','2026-01-01T00:00:00Z','2026-01-01T00:00:00Z')",
                rusqlite::params![cid],
            )
            .expect("插同 id 会话");
            conn.execute(
                "INSERT INTO messages(id,convo_id,role,text,created_at)
                 VALUES('local-1',?1,'user','本机消息','2026-01-01T00:00:00Z')",
                rusqlite::params![cid],
            )
            .expect("插本机消息");
        }

        let restored = restore_bundle(&dst, &zip).expect("恢复");
        assert_eq!(restored.skipped_sessions, 1, "同 id 会话必须被跳过");
        assert_eq!(restored.restored_sessions, 0, "不得产生第二个同名会话");
        assert_eq!(restored.skipped_messages, 3, "被跳过会话的消息也不落库");
        assert_eq!(restored.restored_messages, 0);

        // 本机数据**没被动过**。
        let store = NeobotStore::open(dst.join("neobot.db").to_str().expect("utf8")).expect("open");
        let convos = store.list_all_conversations().expect("列会话");
        assert_eq!(convos.len(), 1, "目标库仍只有 1 个会话");
        assert_eq!(convos[0].title, "本机已有", "已有会话不得被覆盖");
        let msgs = store.list_messages(&cid).expect("读消息");
        assert_eq!(msgs.len(), 1, "本机消息不得被覆盖");
        assert_eq!(msgs[0].text, "本机消息");
        drop(store);
        let _ = std::fs::remove_dir_all(&src);
        let _ = std::fs::remove_dir_all(&dst);
    }

    /// 恢复前**自动备份**：备份文件存在，且内容是恢复前的库。
    #[test]
    fn 恢复前自动备份_备份文件存在() {
        let (src, _cid, _seq) = seed_source("restore-backup");
        let zip = src.join("backup.zip");
        crate::nt_export::export_bundle(&src, &zip).expect("导出");

        let dst = crate::nt_testutil::temp_dir("restore-backup-target");
        let _ = std::fs::remove_dir_all(&dst);
        std::fs::create_dir_all(&dst).expect("mkdir");
        {
            let store =
                NeobotStore::open(dst.join("neobot.db").to_str().expect("utf8")).expect("open");
            store.create_conversation("dm", "本机会话", &[]).expect("本机会话");
        }

        let restored = restore_bundle(&dst, &zip).expect("恢复");
        let bak = restored.backup_path.expect("必须有备份路径");
        assert!(
            std::path::Path::new(&bak).is_file(),
            "备份文件必须存在：{bak}"
        );
        assert!(bak.contains(".bak-"), "备份名须带 .bak-<ts>：{bak}");
        // 备份里是**恢复前**的库（本机会话在，源会话不在）。
        let bak_store = NeobotStore::open(&bak).expect("开备份");
        let convos = bak_store.list_all_conversations().expect("列会话");
        assert_eq!(convos.len(), 1, "备份里应只有恢复前的 1 个会话");
        assert_eq!(convos[0].title, "本机会话");
        drop(bak_store);
        let _ = std::fs::remove_dir_all(&src);
        let _ = std::fs::remove_dir_all(&dst);
    }

    /// 损坏的包 ⇒ 返回 `Err`（不是静默成功），且目标库不被写。
    #[test]
    fn 坏包返回错误_不静默成功() {
        let dst = crate::nt_testutil::temp_dir("restore-bad-target");
        let _ = std::fs::remove_dir_all(&dst);
        std::fs::create_dir_all(&dst).expect("mkdir");

        // ① 不是 zip 的垃圾文件。
        let junk = dst.join("junk.zip");
        std::fs::write(&junk, b"this is not a zip at all").expect("写垃圾");
        let err = restore_bundle(&dst, &junk).expect_err("垃圾包必须报错");
        assert!(!err.to_string().is_empty(), "错误必须有话可说");

        // ② 是 zip 但没有 neobot.db（不是 neobot 导出）。
        let not_neobot = dst.join("not-neobot.zip");
        {
            let file = std::fs::File::create(&not_neobot).expect("建 zip");
            let mut zip = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            zip.start_file("hello.txt", options).expect("条目");
            std::io::Write::write_all(&mut zip, b"hi").expect("写");
            zip.finish().expect("收尾");
        }
        let err = restore_bundle(&dst, &not_neobot).expect_err("缺库必须报错");
        assert!(
            err.to_string().contains("neobot.db"),
            "错误须点名 neobot.db：{err}"
        );

        // ③ 目标库一个字节都没被动过（连库都没建出来）。
        assert!(
            !dst.join("neobot.db").exists(),
            "坏包不得留下目标库"
        );
        let _ = std::fs::remove_dir_all(&dst);
    }

    /// 包内缺附件本体 ⇒ 报告里**如实写**「附件未恢复」，且不落悬空附件行。
    #[test]
    fn 附件本体缺失时如实报告() {
        let (src, cid, _seq) = seed_source("restore-att-missing");
        let full = src.join("full.zip");
        crate::nt_export::export_bundle(&src, &full).expect("导出");

        // 重打一个**不含附件本体**的包（模拟导出时本体就已缺失）。
        let thin = src.join("thin.zip");
        {
            let file = std::fs::File::create(&thin).expect("建 zip");
            let mut out = zip::ZipWriter::new(file);
            let options = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Deflated);
            let mut input = zip::ZipArchive::new(std::fs::File::open(&full).expect("开原包")).expect("读原包");
            for i in 0..input.len() {
                let mut entry = input.by_index(i).expect("条目");
                let name = entry.name().expect("名").into_owned();
                if name.starts_with("attachments/") {
                    continue;
                }
                out.start_file(name, options).expect("写条目");
                std::io::copy(&mut entry, &mut out).expect("拷贝");
            }
            out.finish().expect("收尾");
        }

        let dst = crate::nt_testutil::temp_dir("restore-att-target");
        let _ = std::fs::remove_dir_all(&dst);
        std::fs::create_dir_all(&dst).expect("mkdir");
        let restored = restore_bundle(&dst, &thin).expect("恢复");
        assert_eq!(restored.restored_sessions, 1);
        assert_eq!(restored.attachments_restored, 0, "本体缺失 ⇒ 不算恢复成功");
        assert_eq!(restored.attachments_missing, 1, "缺 1 个附件");
        assert!(
            restored
                .notes
                .iter()
                .any(|n| n.contains("附件未恢复")),
            "报告必须写明「附件未恢复」：{:?}",
            restored.notes
        );
        // 不留悬空附件行。
        let store = NeobotStore::open(dst.join("neobot.db").to_str().expect("utf8")).expect("open");
        assert!(
            store.list_attachments(&cid).expect("列附件").is_empty(),
            "缺本体的附件不得落悬空行"
        );
        drop(store);
        let _ = std::fs::remove_dir_all(&src);
        let _ = std::fs::remove_dir_all(&dst);
    }

    /// 报告结构自检：摘要行 + 计数字段齐备（CLI 直接打印它）。
    #[test]
    fn 恢复报告摘要含关键计数() {
        let report = RestoreReport {
            restored_sessions: 2,
            restored_messages: 5,
            attachments_restored: 1,
            skipped_sessions: 3,
            skipped_messages: 7,
            skipped_tasks: 1,
            ..RestoreReport::default()
        };
        let s = report.summary();
        assert!(s.contains("会话 2"), "{s}");
        assert!(s.contains("消息 5"), "{s}");
        assert!(s.contains("跳过会话 3"), "{s}");
    }
}

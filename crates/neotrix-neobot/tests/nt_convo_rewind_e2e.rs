//! `neobot convo rewind` 的进程级 e2e（本地 rewind，对标 Antigravity `/rewind`、Celeste `/undo`+`/rewind`）。
//!
//! 背景：`docs/architecture/misc/benchmark/MAINSTREAM-AGENT-BENCHMARK-2026-10-22.md` §三
//! 点名「回退/rewind」是 neobot 的能力缺口（主流 CLI 都有、我方无）。
//!
//! 判据（端到端 oracle：进程外可验证，非单测）：
//! ① 造一个会话 → 种 5 条消息（user/assistant 交替）
//! ② `neobot convo rewind <id> --to-seq 3` ⇒ stdout 报 deleted 数 + 退出码 0
//! ③ **DB 复核**：seq ≤ 3 的消息仍在，seq > 3 的**一条不剩**
//! ④ 缺省（不给 --to-seq）⇒ 只撤最后一条
//! ⑤ 跨会话隔离：另一个会话的消息**一条不受影响**

use neotrix_neobot::NeobotStore;

const BIN: &str = env!("CARGO_BIN_EXE_neobot");

/// 造一个独立数据目录（进程级隔离，不碰真实 ~/.neobot）。
fn isolated_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("neobot_rewind_{}_{}", name, std::process::id()));
    // 先用 `rm -rf` 而非 remove_dir_all：前一跑可能留下文件（含 WAL）。
    let _ = std::process::Command::new("rm").args(["-rf"]).arg(&dir).status();
    std::fs::create_dir_all(&dir).expect("应能建隔离目录");
    dir
}

/// 在隔离 data_dir 里建库 + 建会话 + 种消息，返回 (db_path, convo_id, seqs)。
fn seed(dir: &std::path::Path, title: &str, texts: &[(&str, &str)]) -> (String, String, Vec<i64>) {
    let db = dir.join("neobot.db");
    let store = NeobotStore::open(db.to_str().expect("db path utf8")).expect("应能开库");
    let convo = store
        .create_conversation("group", title, &[])
        .expect("应能建会话");
    let mut seqs = Vec::new();
    for (role, text) in texts {
        let m = store.append_message(&convo, role, text).expect("应能种消息");
        seqs.push(m.seq);
    }
    drop(store);
    (db.to_str().expect("utf8").to_owned(), convo, seqs)
}

/// 跑 `neobot --data <dir> convo rewind <id>`（env 隔离；stdout+stderr 合并，rc 分离）。
#[derive(Debug)]
struct Out {
    rc: i32,
    text: String,
}

fn run_rewind(dir: &std::path::Path, id: &str, to_seq: Option<i64>) -> Out {
    let mut args = vec![
        "convo".to_owned(),
        "rewind".to_owned(),
        id.to_owned(),
    ];
    if let Some(s) = to_seq {
        args.push("--to-seq".to_owned());
        args.push(s.to_string());
    }
    // E0716 防护：`Command::new(BIN).args(&args)` 返回临时值，不能在它上面再 `.env()`。
    let mut cmd = std::process::Command::new(BIN);
    cmd.args(&args).env("NEOBOT_DATA_DIR", dir);
    let p = cmd.output().expect("应能跑 neobot");
    Out {
        rc: p.status.code().unwrap_or(-1),
        text: String::from_utf8_lossy(&p.stdout).into_owned()
            + &String::from_utf8_lossy(&p.stderr),
    }
}

fn open_db(db: &str) -> NeobotStore {
    NeobotStore::open(db).expect("应能重开库")
}

/// ①③ 删到指定 seq：其后一条不剩，其前一条不少。
#[test]
fn 指定_seq_删除其后消息且保留其前消息() {
    let dir = isolated_dir("to_seq");
    let (db, convo, seqs) = seed(
        &dir,
        "rw-a",
        &[("user", "一"), ("assistant", "一答"), ("user", "二"), ("assistant", "二答"), ("user", "三")],
    );
    let target = seqs[2];
    let out = run_rewind(&dir, &convo, Some(target));
    assert_eq!(out.rc, 0, "rewind 应成功：{out:?}");
    assert!(out.text.contains("deleted 2"), "应报删 2 条：{out:?}");

    let store = open_db(&db);
    let rows = store.list_messages(&convo).expect("应能读回消息");
    assert_eq!(rows.len(), 3, "应剩 seq≤{target} 的 3 条");
    assert_eq!(rows.last().map(|m| m.seq), Some(target), "最后一条就是 target");
    assert!(rows.iter().all(|m| m.seq <= target), "不得残留更晚的消息");
    assert_eq!(rows[0].text, "一", "最早那条要原样在");
    // 另一会话不受影响：隔离目录里只有这一个会话，用「不存在」的会话复核删除面被圈住
    assert!(store.list_messages("00000000-0000-0000-0000-000000000000").is_err(),
        "读不存在的会话必须 Err（删除面没被扩大到全表）");
}

/// ② 缺省撤最后一条（to_seq = last.seq - 1 ⇒ 只删最后一条）。
#[test]
fn 缺省只撤最后一条() {
    let dir = isolated_dir("default_last");
    let (db, convo, _seqs) = seed(
        &dir,
        "rw-b",
        &[("user", "a"), ("assistant", "b"), ("assistant", "c")],
    );
    let out = run_rewind(&dir, &convo, None);
    assert_eq!(out.rc, 0, "缺省 rewind 应成功：{out:?}");
    assert!(out.text.contains("deleted 1"), "缺省应只删 1 条：{out:?}");

    let store = open_db(&db);
    let rows = store.list_messages(&convo).expect("应能读回");
    assert_eq!(rows.len(), 2, "应剩 2 条");
    assert_eq!(rows.last().map(|m| m.text.as_str()), Some("b"), "删掉的应是 c");
}

/// ⑤ 跨会话隔离：删 A 会话，B 会话一条不动。
#[test]
fn 跨会话不受影响() {
    let dir = isolated_dir("cross");
    let db = dir.join("neobot.db");
    let store = NeobotStore::open(db.to_str().expect("utf8")).expect("开库");
    let a = store.create_conversation("group", "A", &[]).expect("A");
    let b = store.create_conversation("group", "B", &[]).expect("B");
    for (role, text) in [("user", "a1"), ("assistant", "a2"), ("user", "a3")] {
        store.append_message(&a, role, text).expect("A 消息");
    }
    for (role, text) in [("user", "b1"), ("assistant", "b2")] {
        store.append_message(&b, role, text).expect("B 消息");
    }
    let a_msgs = store.list_messages(&a).expect("A 读");
    drop(store);
    let db_s = db.to_str().expect("utf8").to_owned();

    let out = run_rewind(&dir, &a, Some(a_msgs[0].seq));
    assert_eq!(out.rc, 0, "rewind 应成功：{out:?}");
    assert!(out.text.contains("deleted 2"), "A 会话应删 2 条：{out:?}");

    let store = open_db(&db_s);
    assert_eq!(store.list_messages(&a).expect("A 读回").len(), 1, "A 只剩 1 条");
    assert_eq!(store.list_messages(&b).expect("B 读回").len(), 2, "B 两条一条不动");
}

/// 边界：空会话给 --to-seq 应删 0 条而成功（不是 Err，「无历史」不等于「出故障」）。
#[test]
fn 空会话指定_seq_是空操作() {
    let dir = isolated_dir("empty_to_seq");
    let (db, convo, _) = seed(&dir, "rw-c", &[]);
    let out = run_rewind(&dir, &convo, Some(5));
    assert_eq!(out.rc, 0, "空会话 rewind 到绝对 seq 不应失败：{out:?}");
    assert!(out.text.contains("deleted 0"), "应报删 0 条：{out:?}");
    let store = open_db(&db);
    assert_eq!(store.list_messages(&convo).expect("读").len(), 0);
}

/// 边界：空会话 + 缺省 to_seq ⇒ 诚实 Err（无可撤，不猜）。
#[test]
fn 空会话缺省_拒绝_不猜() {
    let dir = isolated_dir("empty_default");
    let (_db, convo, _) = seed(&dir, "rw-d", &[]);
    let out = run_rewind(&dir, &convo, None);
    assert_ne!(out.rc, 0, "空会话缺省 rewind 应 Err");
    assert!(out.text.contains("no messages to rewind"), "{out:?}");
}

    use super::exp_absorb::*;
    use super::exp_concept::*;
    use super::exp_distill::*;
    use super::exp_query::*;
    use super::exp_store::*;
    use super::exp_topo::*;
    use super::exp_util::*;
    use super::{NS, DAY, VERIFY_DEFAULT_DAYS};
    use neotrix::l1_action::nt_memory::nt_memory_kb::nt_memory_schema;
    use rusqlite::{params, Connection};
    use serde_json::{json, Value};

    #[test]
    fn test_value_roundtrip() {
        let long = "x".repeat(2000);
        let encoded = value_encode(&long);
        assert!(encoded.len() >= 4 && &encoded[..4] == VALUE_MAGIC);
        assert_eq!(value_decode(&encoded).unwrap(), long);
        let short = "abc";
        assert_eq!(value_encode(short), short.as_bytes());
    }

    #[test]
    fn test_concept_hash_stable() {
        assert_eq!(concept_hash("neotrix"), concept_hash("neotrix"));
        assert_eq!(concept_hash("hebb").len(), 16);
        assert_ne!(concept_hash("a"), concept_hash("b"));
    }

    #[test]
    fn test_extract_concepts_en() {
        let s = "DelegateEngine wired to E8 with area and note and this and check";
        let c = extract_concepts(s);
        assert!(c.contains("DelegateEngine"));
        assert!(!c.contains("area"));
        assert!(!c.contains("this"));
        assert!(!c.contains("check"));
    }

    #[test]
    fn test_extract_concepts_cn() {
        let c = extract_concepts("神经网络化 是 关键一步");
        assert!(c.contains("神经网络化"));
    }

    #[test]
    fn test_extract_concepts_long_cn_window() {
        let c = extract_concepts("这是一个非常长的中文概念短语用于测试滑窗切词行为");
        // 至少应切出一些 3-4 字窗口且不含纯停用字
        assert!(c.iter().any(|t| t.chars().count() == 3 || t.chars().count() == 4));
    }

    #[test]
    fn test_cycle_sort_key() {
        assert_eq!(cycle_sort_key("160d"), (160, "d".to_string()));
        assert_eq!(cycle_sort_key("201"), (201, "201".to_string()));
        assert!(cycle_sort_key("201b") < cycle_sort_key("201c"));
    }

    #[test]
    fn test_is_stale_and_norm() {
        let ts = now_ts();
        let v = json!({"verify_by": ts - 100});
        assert!(is_stale(v.get("verify_by"), ts));
        let v2 = json!({"verify_by": ts + 100});
        assert!(!is_stale(v2.get("verify_by"), ts));
        let v3 = json!({"verify_by": "not-a-date"});
        assert!(!is_stale(v3.get("verify_by"), ts));
        let e = json!({"verify_by": Value::Null});
        assert_eq!(
            norm_verify_by(&e, ts),
            Some(ts + VERIFY_DEFAULT_DAYS * DAY)
        );
    }

    #[test]
    fn test_scan_values_handles_text_and_blob() {
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE kv_store (namespace TEXT, key TEXT, value BLOB, updated_at INTEGER)",
        )
        .unwrap();
        conn.execute(
            "INSERT INTO kv_store VALUES ('experience','concept_a','plain text',1)",
            [],
        )
        .unwrap();
        let encoded = value_encode("compressed content here");
        conn.execute(
            "INSERT INTO kv_store (namespace,key,value,updated_at) VALUES ('experience','concept_b',?1,1)",
            params![encoded],
        )
        .unwrap();
        let rows = scan_values(&conn, "concept_");
        assert_eq!(rows.len(), 2, "scan must read both TEXT and BLOB rows");
        assert!(rows.iter().any(|(k, v)| k == "concept_a" && v == "plain text"));
        assert!(
            rows.iter()
                .any(|(k, v)| k == "concept_b" && v == "compressed content here")
        );
        assert_eq!(kv_get(&conn, NS, "concept_a").as_deref(), Some("plain text"));
        assert_eq!(
            kv_get(&conn, NS, "concept_b").as_deref(),
            Some("compressed content here")
        );
    }

    // ─── R-P97: absorb-node 测试 ──────────────────────────────
    /// [根因 a] 82d06141 起 cmd_absorb_node 经 KnowledgeBase::open(None) 写
    /// $HOME/.neotrix/knowledge.db (不再直写传入 conn) — 旧 node_test_db() 内存库
    /// 恒空且写路径污染生产 KB (失败日志: fresh 库上报 "duplicate ... hub=true")。
    /// 正确语义: HOME 重定向到每测试独立临时目录, 断言 conn 打开同一 KB 文件。
    /// 本 bin 仅本组测试触碰 HOME: 本地锁串行化防 set_var 进程级竞态
    /// (lib 的 TEST_ENV_LOCK 为 #[cfg(test)], bin 测试不可见; 跨测试进程 env 不共享)。
    fn with_isolated_kb_home(name: &str, f: impl FnOnce(&Connection)) {
        static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
        let _g = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let home = std::env::temp_dir().join(format!(
            "nt-experience-node-test-{}-{}",
            name,
            std::process::id()
        ));
        std::fs::create_dir_all(home.join(".neotrix")).expect("create temp home");
        std::env::set_var("HOME", &home);
        let conn = Connection::open(home.join(".neotrix").join("knowledge.db"))
            .expect("open isolated kb file");
        nt_memory_schema::initialize(&conn).expect("init isolated schema");
        f(&conn);
        drop(conn);
        std::fs::remove_dir_all(&home).ok();
    }

    #[test]
    fn test_absorb_node_insert_and_fts() {
        with_isolated_kb_home("insert_and_fts", |conn| {
            let node = json!({
                "url": "https://example.github.io/demo/",
                "title": "Demo Page",
                "summary": "A test article",
                "content": "This is a test article body with enough length to be meaningful for the FTS index.",
                "node_type": "article",
                "language": "en",
                "domain": "example.github.io",
                "importance": 0.7,
            });
            // 写临时文件 (cmd_absorb_node 读文件)
            let path = std::env::temp_dir().join(format!("nt_test_node_{}.json", std::process::id()));
            std::fs::write(&path, node.to_string()).unwrap();
            let dry_run = false;
            let apply_cap = false;
            cmd_absorb_node(conn, path.to_str().unwrap(), dry_run, apply_cap);
            // 节点已写入 (按 title 定域: ensure_hub 的 KB-<DOMAIN> 枢纽同表落盘)
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM nodes WHERE title='Demo Page'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(count, 1, "node inserted");
            // FTS 已同步 (防 PA011 desync; title 定域隔离枢纽行)
            let fts_count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM nodes_fts WHERE title='Demo Page'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(fts_count, 1, "FTS row inserted");
            // [根因 b] id 由管道 uuid::new_v4 派生 (batch_ 前缀为旧裸 SQL 方案, 82d06141 移除)
            let id: String = conn
                .query_row("SELECT id FROM nodes WHERE title='Demo Page'", [], |r| r.get(0))
                .unwrap();
            assert!(!id.is_empty(), "pipeline-derived node id must be non-empty");
            std::fs::remove_file(&path).ok();
        });
    }

    #[test]
    fn test_absorb_node_duplicate_dedup() {
        with_isolated_kb_home("duplicate_dedup", |conn| {
            let node = json!({
                "url": "https://example.github.io/demo/",
                "title": "Demo Page",
                "content": "Same URL must be deduplicated.",
                "node_type": "article",
            });
            let path = std::env::temp_dir().join(format!("nt_test_node2_{}.json", std::process::id()));
            std::fs::write(&path, node.to_string()).unwrap();
            cmd_absorb_node(conn, path.to_str().unwrap(), false, false);
            cmd_absorb_node(conn, path.to_str().unwrap(), false, false);
            // title 定域: 隔离 ensure_hub 枢纽行, 只计内容节点
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM nodes WHERE title='Demo Page'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(count, 1, "duplicate URL must not double-insert");
            let fts_count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM nodes_fts WHERE title='Demo Page'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(fts_count, 1, "FTS also deduplicated");
            std::fs::remove_file(&path).ok();
        });
    }

    /// 2026-10-19 (F9 吸收批): dry-run 曾早退于去重检查之前 (exp_absorb.rs 旧序)
    /// ⇒ 恒报 would_insert、duplicated 恒 0 —— 试跑预测是谎报。
    /// 实测: 同一 payload, dry-run「11 inserted, 0 duplicated」vs 实跑「10 inserted, 1 duplicated」。
    /// 变异证明: 把 dry-run 分支还原为无条件 `would_insert; inserted += 1; continue`
    /// ⇒ 本测试红 (① rep.inserted=1, rep.duplicated=0)。
    #[test]
    fn test_absorb_node_dry_run_reports_duplicate_faithfully() {
        with_isolated_kb_home("dry_run_duplicate", |conn| {
            // ① 库中已有该 URL: dry-run 必须判 duplicate (与实跑同一判据 url_exists)
            let node = json!({
                "url": "https://example.github.io/drydup/",
                "title": "Dry Dup Page",
                "content": "Dry-run fidelity test node with sufficient content length.",
                "node_type": "article",
            });
            let path = std::env::temp_dir().join(format!("nt_test_drydup_{}.json", std::process::id()));
            std::fs::write(&path, node.to_string()).unwrap();
            cmd_absorb_node(conn, path.to_str().unwrap(), false, false); // 实插
            let rep = cmd_absorb_node(conn, path.to_str().unwrap(), true, false);
            assert_eq!(rep.inserted, 0, "dry-run on existing URL must not claim would_insert");
            assert_eq!(rep.duplicated, 1, "dry-run must report would_duplicate");
            assert_eq!(rep.mapped, 0, "dry-run maps nothing");

            // ② 批内重复 URL (库中不存在): 第一份 would_insert, 第二份 would_duplicate
            //    —— 与实跑语义一致 (实跑第一份入 DB, 第二份查到行)
            let node_b = json!({
                "url": "https://example.github.io/drybatch/",
                "title": "Dry Batch Page",
                "content": "Batch-internal duplicate must be caught by dry-run too.",
                "node_type": "article",
            });
            let bpath = std::env::temp_dir().join(format!("nt_test_drybatch_{}.json", std::process::id()));
            std::fs::write(&bpath, Value::Array(vec![node_b.clone(), node_b]).to_string()).unwrap();
            let rep_dry = cmd_absorb_node(conn, bpath.to_str().unwrap(), true, false);
            assert_eq!(
                (rep_dry.inserted, rep_dry.duplicated),
                (1, 1),
                "dry-run must predict intra-batch duplicates like the real run"
            );
            let rep_real = cmd_absorb_node(conn, bpath.to_str().unwrap(), false, false);
            assert_eq!(
                (rep_real.inserted, rep_real.duplicated),
                (1, 1),
                "real run agrees with the dry-run prediction"
            );
            let bcount: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM nodes WHERE url='https://example.github.io/drybatch'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(bcount, 1, "exactly one node for the duplicated URL");
            std::fs::remove_file(&path).ok();
            std::fs::remove_file(&bpath).ok();
        });
    }

    /// 2026-10-12: 节点/仓库吸收路径的 REA→RSI 养料收据。
    ///
    /// 缺口背景: `kv_set(…, "rea_smelt", …)` 原本**只在 `cmd_absorb` 一处**,
    /// 而「熔炼万物」(外部仓库 → KB 节点) 走 `absorb-node` ⇒ 从不产养料
    /// ⇒ URL 吸收这条主干在 RSI 侧是断的。本测试钉住接线 + 三条 fail-closed。
    ///
    /// 重点是第 ③ 条: **重复吸收不产养料**。没有它,反复重跑同一批 URL
    ///    就能把 RSI 养料无限刷高 (自喂料),迁移门再严也会被喂饱。
    #[test]
    fn test_absorb_node_writes_rea_smelt_receipt_fail_closed() {
        let smelt_rows = |conn: &Connection| -> i64 {
            conn.query_row(
                "SELECT COUNT(*) FROM kv_store WHERE namespace='rea_smelt' AND key LIKE 'smelt_node_%'",
                [],
                |r| r.get(0),
            )
            .unwrap()
        };
        with_isolated_kb_home("rea_smelt_receipt", |conn| {
            let node = json!({
                "url": "https://example.com/melted-repo",
                "title": "Melted Repo Node",
                "content": "A node standing in for a melted external repository.",
                "node_type": "repository",
                "importance": 0.7,
            });
            let path = std::env::temp_dir().join(format!("nt_test_smelt_{}.json", std::process::id()));
            std::fs::write(&path, node.to_string()).unwrap();
            let p = path.to_str().unwrap();

            // ① dry-run 不写收据 —— 试跑不是熔炼
            cmd_absorb_node(conn, p, true, false);
            assert_eq!(smelt_rows(conn), 0, "dry-run must not write a smelt receipt");

            // ② 真写入 ⇒ 产出收据, 且字段满足读取端契约
            cmd_absorb_node(conn, p, false, false);
            assert_eq!(smelt_rows(conn), 1, "real insert must write exactly one smelt receipt");
            let (key, raw): (String, Vec<u8>) = conn
                .query_row(
                    "SELECT key, value FROM kv_store WHERE namespace='rea_smelt' AND key LIKE 'smelt_node_%'",
                    [],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .unwrap();
            let decoded = value_decode(&raw).expect("receipt decodes");
            let v: Value = serde_json::from_str(&decoded).expect("receipt is JSON");
            assert_eq!(v["written"], 1, "written must equal inserted count");
            assert_eq!(v["session_id"], "absorb-node");
            assert!((v["avg_confidence"].as_f64().unwrap() - 0.7).abs() < 1e-6,
                    "avg_confidence must be the mean importance of written nodes");
            assert!(key.starts_with("smelt_node_"), "key prefix: {key}");

            // 端到端: 读取端能把它变成 RSI 养料 (证明字段契约真的兼容, 不是自说自话)
            let u = neotrix::l5_cognition::nt_mind::mind_modules::other::rsi_exam::nourishment_from_rea_smelt_kv(&key, &decoded)
                .expect("RSI reader must accept the receipt");
            assert_eq!(u.source_ref, format!("kv:rea_smelt/{key}"));

            // ③ 重复吸收 (URL 已存在 ⇒ inserted=0) 不产养料 —— 防自喂料
            cmd_absorb_node(conn, p, false, false);
            assert_eq!(smelt_rows(conn), 1,
                "re-absorbing the same node must NOT produce another receipt (anti self-feeding)");

            std::fs::remove_file(&path).ok();
        });
    }

    #[test]
    fn test_absorb_node_dry_run_and_capability() {
        with_isolated_kb_home("dry_run_capability", |conn| {
            let node = json!({
                "url": "https://example.github.io/cap/",
                "title": "Cap Page",
                "content": "Capability mapping test node with sufficient content length.",
                "node_type": "article",
                "capability": {"branch": "NT-MIND", "capability": "generate", "evidence": "test"},
            });
            let path = std::env::temp_dir().join(format!("nt_test_node3_{}.json", std::process::id()));
            std::fs::write(&path, node.to_string()).unwrap();
            // dry-run: 不写入
            cmd_absorb_node(conn, path.to_str().unwrap(), true, false);
            let count: i64 = conn
                .query_row(
                    "SELECT COUNT(*) FROM nodes WHERE title='Cap Page'",
                    [],
                    |r| r.get(0),
                )
                .unwrap();
            assert_eq!(count, 0, "dry-run must not insert");
            // 实际写入 + capability (url 为 normalize_url 归一形: 去尾斜杠)
            cmd_absorb_node(conn, path.to_str().unwrap(), false, true);
            let meta: String = conn
                .query_row("SELECT metadata FROM nodes WHERE url='https://example.github.io/cap'",
                           [], |r| r.get(0))
                .unwrap();
            let m: Value = serde_json::from_str(&meta).unwrap();
            assert_eq!(m["absorbed_capability"]["branch"], "NT-MIND");
            assert_eq!(m["absorbed_capability"]["capability"], "generate");
            assert_eq!(m["absorbed_capability"]["evidence"], "test");
            std::fs::remove_file(&path).ok();
        });
    }

    #[test]
    fn test_update_node_metadata_merge_and_dry_run() {
        with_isolated_kb_home("update_metadata", |conn| {
            // 先插入一个带初始 metadata 的节点
            let node = json!({
                "url": "https://example.github.io/meta/",
                "title": "Meta Page",
                "content": "Metadata update test node with sufficient content length.",
                "node_type": "article",
                "meta": {"existing": "keep-me"},
            });
            let path = std::env::temp_dir().join(format!("nt_test_meta_node_{}.json", std::process::id()));
            std::fs::write(&path, node.to_string()).unwrap();
            cmd_absorb_node(conn, path.to_str().unwrap(), false, false);
            // [根因 b] title 定域取内容节点 id — LIMIT 1 可能命中后插入的枢纽行
            let nid: String = conn
                .query_row("SELECT id FROM nodes WHERE title='Meta Page'", [], |r| r.get(0))
                .unwrap();
            std::fs::remove_file(&path).ok();

            // dry-run: 不写入
            let updates = json!([{
                "node_id": nid,
                "patch": {"absorbed_capability": {"branch": "NT-ACT", "capability": "execute"}}
            }]);
            let up = std::env::temp_dir().join(format!("nt_test_update_{}.json", std::process::id()));
            std::fs::write(&up, updates.to_string()).unwrap();
            cmd_update_node_metadata(conn, up.to_str().unwrap(), true);
            let meta: String = conn
                .query_row("SELECT metadata FROM nodes WHERE id=?1", params![nid], |r| r.get(0))
                .unwrap();
            let m: Value = serde_json::from_str(&meta).unwrap();
            assert_eq!(m["existing"], "keep-me", "dry-run must not modify metadata");
            assert!(m.get("absorbed_capability").is_none(), "dry-run must not add capability");

            // 实际写入: 合并 patch, 保留既有字段
            cmd_update_node_metadata(conn, up.to_str().unwrap(), false);
            let meta: String = conn
                .query_row("SELECT metadata FROM nodes WHERE id=?1", params![nid], |r| r.get(0))
                .unwrap();
            let m: Value = serde_json::from_str(&meta).unwrap();
            assert_eq!(m["existing"], "keep-me", "existing metadata preserved");
            assert_eq!(m["absorbed_capability"]["branch"], "NT-ACT");
            assert_eq!(m["absorbed_capability"]["capability"], "execute");
            std::fs::remove_file(&up).ok();
        });
    }

    #[test]
    fn test_high_signal_words() {
        let ws = high_signal_words("the neural network training on GPU failed");
        // 停用词 the/on 剔除, 数字剔除, 短词剔除
        assert!(!ws.contains(&"the".to_string()));
        assert!(!ws.contains(&"on".to_string()));
        assert!(ws.contains(&"neural".to_string()));
        assert!(ws.contains(&"training".to_string()));
        // 去重
        let ws2 = high_signal_words("error error error retry");
        assert_eq!(ws2.iter().filter(|w| *w == "error").count(), 1);
        assert!(ws2.contains(&"retry".to_string()));
    }

    #[test]
    fn test_high_signal_words_cjk_shared_keywords() {
        // 回归（2026-10-20）：中文条目曾因「整段短语=唯一 token」而词集交集恒为 0
        // ⇒ cmd_distill 的 shared>=3 判据永远不成立（793 条蒸出 0 组）。
        let a = high_signal_words("真窗探针必须先过锁屏前置门，否则点击会被吞掉");
        let b = high_signal_words("锁屏前置门不通过时，真窗探针的点击会被系统吞掉");
        let shared = a.iter().filter(|w| b.contains(w)).count();
        assert!(
            shared >= 3,
            "中文条目须能共享 ≥3 关键词，实际 {shared}: {a:?} vs {b:?}"
        );
    }

    #[test]
    fn test_high_signal_words_cjk_bigrams_deterministic() {
        let s = "吸收熔炼必须同会话接到生产可用";
        assert_eq!(high_signal_words(s), high_signal_words(s));
        // 超长中文段受上界约束，不会无限膨胀
        let long = "经验".repeat(200);
        assert!(high_signal_words(&long).len() <= CJK_GRAM_CAP + 1);
    }

    #[test]
    fn test_high_signal_words_ascii_no_bigrams() {
        // ASCII 段不展开 bigram（避免 ne/eu 类噪声）；≥3 字节门槛保持原样
        let ws = high_signal_words("neural network training on GPU");
        assert!(ws.contains(&"neural".to_string()));
        assert!(!ws.iter().any(|w| w.is_ascii() && w.chars().count() == 2));
    }

    #[test]
    fn test_distill_pattern_aggregates() {
        let contents = vec![
            "neural network training failed on GPU memory".to_string(),
            "neural network training needs more GPU memory".to_string(),
            "neural network training error GPU memory overflow".to_string(),
        ];
        let p = distill_pattern("NT-CORE", &contents);
        assert!(p.starts_with("[蒸馏-NT-CORE]"));
        assert!(p.contains("聚合 3 条经验"));
        // 高频词 neural/network/training 应出现在关键词区
        assert!(p.contains("neural"));
        assert!(p.contains("training"));
    }

    #[test]
    fn test_cmd_distill_dry_run_marks_nothing() {
        let mut conn = Connection::open_in_memory().unwrap();
        nt_memory_schema::initialize(&conn).unwrap();
        let now = now_ts();
        // 插入 3 条同主题经验 (NT-CORE)
        for i in 0..3 {
            let key = format!("branch_test_{}", i);
            let v = json!({
                "schema_version": 1, "type": "insight", "session_id": "t",
                "cycle": "1", "ts": now, "domain": "NT-CORE",
                "content": format!("neural network training error GPU memory case {}", i),
                "evidence": "file.rs:1", "source": "test",
                "verify_by": now + VERIFY_DEFAULT_DAYS * DAY,
            });
            conn.execute(
                "INSERT INTO kv_store (namespace, key, value, updated_at) VALUES (?1, ?2, ?3, ?4)",
                params![NS, key, value_encode(&v.to_string()), now],
            )
            .unwrap();
        }
        // dry-run: 不落盘蒸馏, 不标记
        cmd_distill(&mut conn, Some("NT-CORE"), 3, true);
        let cnt: i64 = conn
            .query_row("SELECT COUNT(*) FROM kv_store WHERE namespace=?1", params![NS], |r| r.get(0))
            .unwrap();
        assert_eq!(cnt, 3, "dry-run must not add distilled pattern");
        let marked: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM kv_store WHERE namespace=?1 AND value LIKE '%distilled%'",
                params![NS],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(marked, 0, "dry-run must not mark distilled");
    }

    #[test]
    fn test_cmd_distill_creates_pattern_and_marks() {
        let mut conn = Connection::open_in_memory().unwrap();
        nt_memory_schema::initialize(&conn).unwrap();
        let now = now_ts();
        for i in 0..3 {
            let key = format!("branch_test_{}", i);
            let v = json!({
                "schema_version": 1, "type": "insight", "session_id": "t",
                "cycle": "1", "ts": now, "domain": "NT-CORE",
                "content": format!("neural network training error GPU memory case {}", i),
                "evidence": "file.rs:1", "verify_by": now + VERIFY_DEFAULT_DAYS * DAY,
            });
            conn.execute(
                "INSERT INTO kv_store (namespace, key, value, updated_at) VALUES (?1, ?2, ?3, ?4)",
                params![NS, key, value_encode(&v.to_string()), now],
            )
            .unwrap();
        }
        cmd_distill(&mut conn, Some("NT-CORE"), 3, false);
        // 新增 1 条蒸馏 pattern (key 前缀 branch_distill_)
        let patterns: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM kv_store WHERE namespace=?1 AND key LIKE 'branch_distill_%'",
                params![NS],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(patterns, 1, "应生成 1 条蒸馏模式");
        // 3 条原始经验标记 distilled (解码后检查)
        let mut marked = 0;
        for (_, value) in scan_values(&conn, "branch_test_") {
            let j: Value = serde_json::from_str(&value).unwrap();
            if j.get("distilled").and_then(|x| x.as_bool()).unwrap_or(false) {
                marked += 1;
            }
        }
        assert_eq!(marked, 3, "3 条原始经验应标记 distilled");
    }

    #[test]
    fn test_cmd_distill_generates_consciousness_entry() {
        let mut conn = Connection::open_in_memory().unwrap();
        nt_memory_schema::initialize(&conn).unwrap();
        let now = now_ts();
        for i in 0..3 {
            let key = format!("branch_test_{}", i);
            let v = json!({
                "schema_version": 1, "type": "insight", "session_id": "t",
                "cycle": "1", "ts": now, "domain": "NT-CORE",
                "content": format!("neural network training error GPU memory case {}", i),
                "evidence": "file.rs:1", "verify_by": now + VERIFY_DEFAULT_DAYS * DAY,
            });
            conn.execute(
                "INSERT INTO kv_store (namespace, key, value, updated_at) VALUES (?1, ?2, ?3, ?4)",
                params![NS, key, value_encode(&v.to_string()), now],
            )
            .unwrap();
        }
        cmd_distill(&mut conn, Some("NT-CORE"), 3, false);
        // 意识体维度条目生成
        let ckey: String = conn
            .query_row(
                "SELECT key FROM kv_store WHERE namespace=?1 AND key LIKE 'branch_consciousness_%'",
                params![NS],
                |r| r.get(0),
            )
            .unwrap();
        let (_, cvalue) = scan_values(&conn, "branch_consciousness_")
            .into_iter()
            .next()
            .unwrap();
        let c: Value = serde_json::from_str(&cvalue).unwrap();
        assert_eq!(c["dimension"], "consciousness");
        assert_eq!(c["type"], "insight");
        assert!(c["content"].as_str().unwrap().contains("意识体蒸馏"));
        assert!(c["distilled_from"].as_array().unwrap().len() >= 3);
        let _ = ckey;
    }

    #[test]
    fn test_query_filters_distilled_by_default() {
        let conn = Connection::open_in_memory().unwrap();
        nt_memory_schema::initialize(&conn).unwrap();
        let now = now_ts();
        // 2 条普通 + 1 条 distilled
        let mut entries = vec![
            ("branch_a_1", json!({
                "schema_version": 1, "type": "insight", "session_id": "t",
                "cycle": "1", "ts": now, "domain": "NT-CORE",
                "content": "neural network training tip one", "evidence": "f:1",
                "verify_by": now + VERIFY_DEFAULT_DAYS * DAY,
            })),
            ("branch_a_2", json!({
                "schema_version": 1, "type": "insight", "session_id": "t",
                "cycle": "1", "ts": now, "domain": "NT-CORE",
                "content": "neural network training tip two", "evidence": "f:2",
                "verify_by": now + VERIFY_DEFAULT_DAYS * DAY,
            })),
            ("branch_a_3", json!({
                "schema_version": 1, "type": "insight", "session_id": "t",
                "cycle": "1", "ts": now, "domain": "NT-CORE",
                "content": "neural network training distilled old", "evidence": "f:3",
                "distilled": true, "verify_by": now + VERIFY_DEFAULT_DAYS * DAY,
            })),
        ];
        for (k, v) in entries.drain(..) {
            conn.execute(
                "INSERT INTO kv_store (namespace, key, value, updated_at) VALUES (?1, ?2, ?3, ?4)",
                params![NS, k, value_encode(&v.to_string()), now],
            )
            .unwrap();
        }
        // 默认过滤 distilled → 2 条
        let res = cmd_query(&conn, "neural", None, None, 10, false, false, false, false, None);
        assert_eq!(res, 2, "默认应过滤 distilled 条目, 得到 {}", res);
        // include_distilled → 3 条
        let res2 = cmd_query(&conn, "neural", None, None, 10, false, false, false, true, None);
        assert_eq!(res2, 3, "include_distilled 应含原始条目");
    }

    #[test]
    fn test_session_scope_query_isolation() {
        // T5: 两 session 同键 (同 kw → 同概念神经元) 互不可见; 无 session 全库视图 (与今兼容)。
        // 覆盖两条查询路径 (synapse / 全扫回退) — 二者读同一 cache 闸门。
        let conn = Connection::open_in_memory().unwrap();
        nt_memory_schema::initialize(&conn).unwrap();
        let now = now_ts();
        for (k, sid) in [
            ("branch_t5_0_aaaaaa", "sess_A"),
            ("branch_t5_1_bbbbbb", "sess_B"),
        ] {
            let v = json!({
                "schema_version": 1, "type": "insight", "session_id": sid,
                "cycle": "t5", "ts": now, "domain": "NT-TEST",
                "content": "shared_token 共享键经验", "evidence": "f:t5",
                "verify_by": now + VERIFY_DEFAULT_DAYS * DAY,
            });
            conn.execute(
                "INSERT INTO kv_store (namespace, key, value, updated_at) VALUES (?1, ?2, ?3, ?4)",
                params![NS, k, value_encode(&v.to_string()), now],
            )
            .unwrap();
        }
        // 路径① 全扫回退 (无概念神经元): 无 session 全库见 2; 有 session 各见 1。
        let all = cmd_query(&conn, "shared_token", None, None, 10, false, false, false, false, None);
        assert_eq!(all, 2, "无 session 应全库可见 (与今兼容), got {}", all);
        let a = cmd_query(&conn, "shared_token", None, None, 10, false, false, false, false, Some("sess_A"));
        assert_eq!(a, 1, "sess_A 作用域互不可见, got {}", a);
        // 路径② synapse (播种同一概念键挂两分支): 隔离必须同样生效。
        concept_from_branch(&conn, "shared_token", "branch_t5_0_aaaaaa", "NT-TEST");
        concept_from_branch(&conn, "shared_token", "branch_t5_1_bbbbbb", "NT-TEST");
        let all2 = cmd_query(&conn, "shared_token", None, None, 10, false, false, false, false, None);
        assert_eq!(all2, 2, "synapse 路径无 session 仍全库, got {}", all2);
        let b2 = cmd_query(&conn, "shared_token", None, None, 10, false, false, false, false, Some("sess_B"));
        assert_eq!(b2, 1, "synapse 路径 sess_B 只见自身, got {}", b2);
    }

    #[test]
    fn test_field_stage_tick_kv_get_equivalence() {
        // W4 场账本写路径: 追加型经验写入 stage→tick 后, 下游 kv_get 读回必须与
        // 直写 kv_set 完全等价 (ns/key/value 三元组不变), 且未 tick 前不可见。
        let conn = Connection::open_in_memory().unwrap();
        nt_memory_schema::initialize(&conn).unwrap();

        let branch = json!({
            "schema_version": 1, "type": "insight", "session_id": "sess_w4",
            "cycle": "1200", "ts": 1, "domain": "NT-MEMORY",
            "content": "field ledger roundtrip", "evidence": "tests.rs"
        });
        let audit = json!({"idx": 0, "decision": "written", "session_id": "sess_w4"});

        // 暂存阶段: 不入正式状态 — kv_get 不可见
        kv_stage(&conn, NS, "branch_1200_0_w4aabb", &branch.to_string());
        kv_stage(&conn, "audit", "audit_1200_sess_w4_0", &audit.to_string());
        assert_eq!(kv_get(&conn, NS, "branch_1200_0_w4aabb"), None);
        assert_eq!(kv_get(&conn, "audit", "audit_1200_sess_w4_0"), None);

        // 一批一解: 统一求解下一版本
        let r = neotrix::l1_action::nt_memory::nt_memory_kb::nt_field_ledger::field_tick(&conn).unwrap().expect("receipt");
        assert_eq!(r.drained, 2, "两条暂存都参与合并");
        assert_eq!(r.applied, 2, "新键无冲突, 全部落账");
        assert_eq!(r.version, 1);

        // 读回等价: 与直写 kv_set 的可见结果一致
        assert_eq!(
            kv_get(&conn, NS, "branch_1200_0_w4aabb").as_deref(),
            Some(branch.to_string().as_str())
        );
        assert_eq!(
            kv_get(&conn, "audit", "audit_1200_sess_w4_0").as_deref(),
            Some(audit.to_string().as_str())
        );

        // 空集 tick 幂等 + 哈希链完整
        assert!(neotrix::l1_action::nt_memory::nt_memory_kb::nt_field_ledger::field_tick(&conn).unwrap().is_none());
        assert!(neotrix::l1_action::nt_memory::nt_memory_kb::nt_field_ledger::field_verify_chain(&conn).unwrap());
    }

    #[test]
    fn test_cmd_rune_set_and_get() {
        let conn = Connection::open_in_memory().unwrap();
        nt_memory_schema::initialize(&conn).unwrap();
        // set crimson
        cmd_rune(&conn, "set", Some("crimson"), Some("NT-MEMORY"));
        let val = kv_get(&conn, NS, "rune:NT-MEMORY:crimson");
        assert!(val.is_some(), "rune should be stored");
        let v: Value = serde_json::from_str(&val.unwrap()).unwrap();
        assert_eq!(v["color"], "crimson");
        assert_eq!(v["module"], "NT-MEMORY");
        // get should not panic (count query)
        cmd_rune(&conn, "get", None, Some("NT-MEMORY"));
        // invalid color should not insert
        cmd_rune(&conn, "set", Some("invalid"), Some("NT-MEMORY"));
        let invalid = kv_get(&conn, NS, "rune:NT-MEMORY:invalid");
        assert!(invalid.is_none(), "invalid color must not be stored");
    }

    #[test]
    fn test_cmd_constellation_audit_and_mature() {
        let conn = Connection::open_in_memory().unwrap();
        nt_memory_schema::initialize(&conn).unwrap();
        // insert a maturity record
        conn.execute(
            "INSERT INTO kv_store (namespace, key, value, updated_at) VALUES (?1, ?2, ?3, ?4)",
            params![NS, "maturity:NT-CORE", "4", now_ts()],
        )
        .unwrap();
        // audit should not panic (covers both target=all and specific)
        cmd_constellation(&conn, "audit", None);
        cmd_constellation(&conn, "audit", Some("NT-CORE"));
        cmd_constellation(&conn, "mature", None);
        cmd_constellation(&conn, "mature", Some("NT-CORE"));
        // empty domain case already covered by audit with C0
    }


    /// 吸收摘要行**必须点名被拒条目**（2026-10-21 改）。
    ///
    /// 背景：本窗实测「写了 9 条只落 8 条」而摘要行只报成功数，被拒条目只在更早的
    /// 独立行里出现 ⇒ 输出被截断时看不见，缺口就这么漏了过去。
    ///
    /// 变异证据：把 `absorb_summary_line` 改回旧格式（只报成功数）⇒ 本测试红。
    #[test]
    fn test_absorb_summary_names_rejected_entries() {
        let log = vec![
            json!({"idx": 0, "decision": "invalid", "reason": "domain must be one of ..."}),
            json!({"idx": 1, "decision": "written", "key": "branch_ok"}),
            json!({"idx": 2, "decision": "redundant", "reason": "sim=0.91"}),
            json!({"idx": 3, "decision": "quality_gate", "reason": "confidence=0.20"}),
        ];
        let line = absorb_summary_line(1, "sess_demo", "cycle_demo", &log);
        assert!(line.contains("1 entries"), "摘要须报成功数: {line}");
        for kind in ["invalid", "redundant", "quality_gate"] {
            assert!(line.contains(kind), "摘要须点名被拒类别 {kind}: {line}");
        }
        assert!(line.contains("entry #0"), "摘要须点名被拒条目号: {line}");
        assert!(line.contains("entry #2"), "摘要须点名被拒条目号: {line}");
        assert!(
            line.contains("未落盘 3 条"),
            "摘要须报未落盘总条数（3 类各 1 条）: {line}"
        );
        // 全成功时不得提「未落盘」
        let ok = absorb_summary_line(
            2,
            "sess_demo",
            "cycle_demo",
            &[json!({"idx": 0, "decision": "written"})],
        );
        assert!(!ok.contains("未落盘"), "全部落盘时摘要不得提未落盘: {ok}");
    }


    /// 渐进披露第一层: 索引层 content 摘要长度被钉住 (<= 40 字符 + 省略标记)。
    ///
    /// 机制来源: claude-mem (Apache-2.0) 三层渐进披露 —— search 只给索引行,
    /// 全文按 ID 再取, 避免全文塞进上下文导致 token 爆炸。
    #[test]
    fn test_index_summary_length_capped() {
        // 短文本原样返回 (不追加省略标记)
        let short = "short content";
        assert_eq!(index_summary(short), short);
        // 恰好 40 字符: 原样返回
        let exact = "a".repeat(INDEX_SUMMARY_MAX);
        assert_eq!(index_summary(&exact), exact);
        // 超过 40 字符: 截到 40 + 省略标记, 总长 41
        let long = "b".repeat(INDEX_SUMMARY_MAX + 50);
        let got = index_summary(&long);
        assert_eq!(got.chars().count(), INDEX_SUMMARY_MAX + 1, "索引层须 <= 40 字符 + 1 省略标记");
        assert!(got.ends_with('\u{2026}'), "超出上限须带省略标记: {got}");
        // 断言上限常量本身 (防止被悄悄放宽)
        assert_eq!(INDEX_SUMMARY_MAX, 40);
    }

    /// 渐进披露第二层: cmd_get 取回的是**完整** content (比索引层长)。
    #[test]
    fn test_cmd_get_returns_full_content_longer_than_index_layer() {
        let conn = Connection::open_in_memory().unwrap();
        nt_memory_schema::initialize(&conn).unwrap();
        let now = now_ts();
        let key = "gradual_key";
        let long_content =
            "This is a very long content that must NOT be truncated by cmd_get, it spans many words              to prove the second layer of progressive disclosure returns the full text verbatim              rather than the short index summary.";
        let v = json!({
            "schema_version": 1, "type": "insight", "session_id": "t",
            "cycle": "42", "ts": now, "domain": "NT-MEMORY",
            "content": long_content,
            "evidence": "tests.rs:1",
            "verify_by": now + VERIFY_DEFAULT_DAYS * DAY,
        });
        conn.execute(
            "INSERT INTO kv_store (namespace, key, value, updated_at) VALUES (?1, ?2, ?3, ?4)",
            params![NS, format!("branch_{}", key), value_encode(&v.to_string()), now],
        )
        .unwrap();

        // 第二层: 全文逐字取回
        let full = get_observation(&conn, key).expect("key must exist");
        let full_content = full.get("content").and_then(|c| c.as_str()).unwrap_or("");
        assert_eq!(full_content, long_content, "cmd_get 必须取回完整 content (不截断)");
        assert!(
            full_content.chars().count() > INDEX_SUMMARY_MAX,
            "全文长度须超过索引层上限, 否则对比无意义"
        );

        // 第一层: 索引层摘要确实更短
        let summary = index_summary(full_content);
        assert!(
            summary.chars().count() < full_content.chars().count(),
            "索引层摘要须短于全文"
        );
        assert!(summary.chars().count() <= INDEX_SUMMARY_MAX + 1);
    }

    /// cmd_get: key 不存在时不 panic 且返回非 0 计数。
    #[test]
    fn test_cmd_get_missing_key_returns_nonzero() {
        let conn = Connection::open_in_memory().unwrap();
        nt_memory_schema::initialize(&conn).unwrap();
        // 库中无任何条目
        assert!(get_observation(&conn, "absent_key").is_none());
        // 不 panic, 返回非 0
        let res = cmd_get(&conn, "absent_key", false);
        assert_ne!(res, 0, "key 不存在须返回非 0 计数");
        assert_eq!(res, GET_MISSING, "key 不存在的计数须是 GET_MISSING");
        let res_json = cmd_get(&conn, "absent_key", true);
        assert_ne!(res_json, 0, "json 模式 key 不存在须返回非 0 计数");
        assert_eq!(res_json, GET_MISSING, "json 模式 key 不存在的计数须是 GET_MISSING");
        // 计数约定自检: 命中与缺失必须可区分 (否则"非 0"无判别力)
        assert_ne!(GET_HIT, GET_MISSING, "命中与缺失计数须可区分");
        assert_ne!(GET_HIT, 0, "命中计数须非 0");
    }

    /// cmd_get: 命中时返回计数 1 (无论 json 与否), 且 json 模式字段齐备。
    #[test]
    fn test_cmd_get_hit_returns_one_and_json_fields() {
        let conn = Connection::open_in_memory().unwrap();
        nt_memory_schema::initialize(&conn).unwrap();
        let now = now_ts();
        let key = "hit_key";
        let v = json!({
            "schema_version": 1, "type": "pattern", "session_id": "t",
            "cycle": "7", "ts": now, "domain": "NT-CORE",
            "content": "pattern body for hit test",
            "evidence": "file.rs:42",
            "verify_by": now + VERIFY_DEFAULT_DAYS * DAY,
        });
        conn.execute(
            "INSERT INTO kv_store (namespace, key, value, updated_at) VALUES (?1, ?2, ?3, ?4)",
            params![NS, format!("branch_{}", key), value_encode(&v.to_string()), now],
        )
        .unwrap();
        assert_eq!(cmd_get(&conn, key, false), GET_HIT, "命中须返回计数 GET_HIT");
        assert_eq!(cmd_get(&conn, key, true), GET_HIT, "json 模式命中须返回计数 GET_HIT");
        // json 字段契约
        let v2 = get_observation(&conn, key).expect("must exist");
        assert_eq!(v2.get("type").and_then(|x| x.as_str()), Some("pattern"));
        assert_eq!(v2.get("domain").and_then(|x| x.as_str()), Some("NT-CORE"));
        assert_eq!(v2.get("evidence").and_then(|x| x.as_str()), Some("file.rs:42"));
    }

//! nt_rsi_cycle.rs — 运行一次 RsiCycle 并把报告落 KB `rsi_exam` (播种/生产两用)。
//!
//! 与后台循环 handlers_maintenance §3.6 同语义:
//!   KB (meta_rsi/rea_smelt/trendshift) → NourishmentUnit → 经验注入 →
//!   evaluator 恢复 → run_cycle → epoch 推进 → evaluator+报告落盘。
//!
//! ⛔ 本 bin 只做编排: 迁移门、EvidenceTier 封顶、epoch 冻结/修订全部走库函数
//!    调用, 不复述判定条件。尾部 ExperienceRouter 路由是后台循环职责, 本 bin
//!    不做 —— 报告 + evaluator 落盘即 cycle 语义完整 (趋势审计只消费这两样)。
//!
//! 用法:
//!   neotrix-rsi-cycle                  # 全养料跑一轮并落盘
//!   neotrix-rsi-cycle --mix binary     # 仅 REA 收据 (播种变异)
//!   neotrix-rsi-cycle --mix trend      # 仅趋势观测 (播种变异)
//!   neotrix-rsi-cycle --dry-run        # 只打印报告, 不写 KB
//!
//! kept=true 时另打印回流指令 (与 §3.6 tail 一致的 Strengthen+Mature
//! 对应生产命令) —— 本 bin 不直写 registry (并发归属), 由 operator 执行。

use neotrix::l5_cognition::nt_mind::mind_modules::other::rsi_exam::{
    nourishment_from_meta_rsi_kv, nourishment_from_rea_smelt_kv,
    nourishment_from_trendshift_kv, EvaluatorCoevolution, NourishmentKind, NourishmentUnit,
    RsiCycle,
};
use rusqlite::Connection;

fn open_kb() -> Result<Connection, String> {
    let home = std::env::var("HOME").map_err(|e| format!("HOME 未设置: {e}"))?;
    let db_path = format!("{home}/.neotrix/knowledge.db");
    if !std::path::Path::new(&db_path).exists() {
        return Err(format!("KB 不存在: {db_path}"));
    }
    Connection::open(&db_path).map_err(|e| format!("打开 KB: {e}"))
}

fn kv_list(conn: &Connection, ns: &str) -> Vec<(String, String)> {
    // ⛔ 逐行容错: 曾实测整列因 1 个 BLOB value 全灭 (row.get::<String> 在 BLOB
    //    上失败 ⇒ collect 短路 ⇒ 整个 namespace 回空 ⇒ rea_smelt 34 条变 0 条)。
    //    坏行单独跳过, 好行不受影响; 全坏则回空 Vec (调用方拒绝空跑)。
    let mut out = Vec::new();
    let Ok(mut st) = conn.prepare("SELECT key, value FROM kv_store WHERE namespace = ?1") else {
        return out;
    };
    let Ok(rows) = st.query_map([ns], |row| {
        let k: String = row.get::<_, String>(0).or_else(|_: rusqlite::Error| {
            let b: Vec<u8> = row.get(0)?;
            Ok::<String, rusqlite::Error>(String::from_utf8_lossy(&b).into_owned())
        })?;
        let v: String = row.get::<_, String>(1).or_else(|_: rusqlite::Error| {
            let b: Vec<u8> = row.get(1)?;
            Ok::<String, rusqlite::Error>(String::from_utf8_lossy(&b).into_owned())
        })?;
        Ok((k, v))
    }) else {
        return out;
    };
    for r in rows.flatten() {
        out.push(r);
    }
    out
}

fn kv_set(conn: &Connection, ns: &str, key: &str, value: &str) -> Result<(), String> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    conn.execute(
        "INSERT INTO kv_store (namespace, key, value, updated_at) VALUES (?1, ?2, ?3, ?4) \
         ON CONFLICT(namespace, key) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at",
        rusqlite::params![ns, key, value, now as i64],
    )
    .map(|_| ())
    .map_err(|e| format!("写 KB {ns}/{key}: {e}"))
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let dry_run = args.iter().any(|a| a == "--dry-run");
    let mix = args
        .iter()
        .position(|a| a == "--mix")
        .and_then(|i| args.get(i + 1).map(|s| s.as_str()))
        .unwrap_or("all");

    let conn = match open_kb() {
        Ok(c) => c,
        Err(e) => {
            eprintln!("[rsi-cycle] {e}");
            std::process::exit(1);
        }
    };

    // ── 1. 读养料 (与 §3.6 同三个来源, 同解析函数) ──
    let mut units: Vec<NourishmentUnit> = kv_list(&conn, "meta_rsi")
        .iter()
        .filter_map(|(k, v)| nourishment_from_meta_rsi_kv(k, v))
        .collect();
    units.extend(
        kv_list(&conn, "rea_smelt")
            .iter()
            .filter_map(|(k, v)| nourishment_from_rea_smelt_kv(k, v)),
    );
    units.extend(
        kv_list(&conn, "trendshift")
            .iter()
            .filter_map(|(k, v)| nourishment_from_trendshift_kv(k, v)),
    );
    let total_before_mix = units.len();
    units.retain(|u| match mix {
        "binary" => matches!(u.kind, NourishmentKind::ReaSmelt),
        "trend" => matches!(u.kind, NourishmentKind::TrendObservation),
        "meta" => matches!(u.kind, NourishmentKind::MetaRsiOperator),
        _ => true,
    });
    if units.is_empty() {
        eprintln!("[rsi-cycle] mix={mix} 下无养料 (读到 {total_before_mix} 条, 过滤后 0) —— 拒绝空跑");
        std::process::exit(2);
    }

    // ── 2. 经验注入: 上一轮 kept 报告 → 回原始 KV 重读 (与 §3.6 同, 防置信度直通) ──
    let mut cycle = RsiCycle::default();
    let mut injected: Vec<NourishmentUnit> = Vec::new();
    let mut best: Option<(u64, Vec<String>)> = None;
    for (k, v) in kv_list(&conn, "rsi_exam").iter() {
        if !k.starts_with("cycle_") {
            continue;
        }
        let Ok(rep) = serde_json::from_str::<serde_json::Value>(v) else {
            continue;
        };
        if rep.get("kept").and_then(|b| b.as_bool()) != Some(true) {
            continue;
        }
        let ts: u64 = k.trim_start_matches("cycle_").parse().unwrap_or(0);
        let ids: Vec<String> = rep
            .get("kept_ids")
            .and_then(|a| a.as_array())
            .map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect())
            .unwrap_or_default();
        if ids.is_empty() {
            continue;
        }
        if best.as_ref().map(|(bt, _)| ts > *bt).unwrap_or(true) {
            best = Some((ts, ids));
        }
    }
    if let Some((ts, ids)) = best {
        let want: std::collections::HashSet<&str> = ids.iter().map(|s| s.as_str()).collect();
        for ns in ["rea_smelt", "trendshift"] {
            for (k, v) in kv_list(&conn, ns).iter() {
                if !want.contains(k.as_str()) {
                    continue;
                }
                let unit = if ns == "rea_smelt" {
                    nourishment_from_rea_smelt_kv(k, v)
                } else {
                    nourishment_from_trendshift_kv(k, v)
                };
                if let Some(u) = unit {
                    injected.push(u);
                }
            }
        }
        eprintln!("[rsi-cycle] 经验注入 — 上一轮 kept 报告 cycle_{ts} 命中 {} 条 (上限 {})", injected.len(), cycle.max_injected);
    }
    injected.sort_by(|a, b| {
        b.confidence
            .partial_cmp(&a.confidence)
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    injected.truncate(cycle.max_injected);
    cycle.injected_experience = injected;

    // ── 3. evaluator 恢复 (跨 cycle 门限状态, 与 §3.6 同) ──
    let mut evaluator_restored = false;
    for (k, v) in kv_list(&conn, "rsi_exam").iter() {
        if k != "evaluator" {
            continue;
        }
        if let Ok(j) = serde_json::from_str::<serde_json::Value>(v) {
            if let Some(ev) = EvaluatorCoevolution::from_json_opt(&j) {
                cycle.evaluator = ev;
                evaluator_restored = true;
            }
        }
    }
    if !evaluator_restored {
        eprintln!(
            "[rsi-cycle] evaluator state absent — epoch {} threshold {:.3}",
            cycle.evaluator.epoch,
            cycle.evaluator.frozen_threshold()
        );
    }

    // ── 4. 跑 cycle ──
    let report = cycle.run_cycle(&units);
    println!(
        "[rsi-cycle] mix={mix} nourishment={} kept={} transfer={:.3} visible={:.3} hidden={:?} discard={:?}",
        units.len(),
        report.kept,
        report.transfer_ratio,
        report.visible_score,
        report.hidden_score,
        report.discard_reason,
    );

    // ── 5. epoch 推进 (非 deferred 才推进, 与 §3.6 同条件) ──
    let deferred = report
        .discard_reason
        .as_deref()
        .map(|r| r.starts_with("deferred"))
        .unwrap_or(false);
    let mut epoch_reason: Option<String> = None;
    if !deferred {
        let (v, h, s) = cycle.split_with_sentinel(&units);
        let _ = (v, h);
        let verdict = cycle.audit_evaluator(&s, &report.kept_ids);
        epoch_reason = Some(cycle.evaluator.advance_epoch(&verdict));
    }
    if dry_run {
        println!("[rsi-cycle] --dry-run: 未写 KB");
        if report.kept {
            print_reflux_instructions(report.transfer_ratio);
        }
        return;
    }

    // ── 6. 落盘: evaluator (若推进) + 报告 ──
    if let Some(reason) = epoch_reason {
        let ev_json = cycle.evaluator.to_json();
        if !ev_json.is_null() {
            if let Err(e) = kv_set(&conn, "rsi_exam", "evaluator", &ev_json.to_string()) {
                eprintln!("[rsi-cycle] persist evaluator failed: {e}");
            } else {
                eprintln!("[rsi-cycle] epoch {} advanced — {}", cycle.evaluator.epoch, reason);
            }
        }
    }
    let report_json = report.to_json();
    if report_json.is_null() {
        eprintln!("[rsi-cycle] 报告序列化为空, 拒绝写盘");
        std::process::exit(3);
    }
    // 播种元数据 (加法字段, 不进 RsiCycleReport 结构、不参与门判定):
    // trend 脚本靠它区分 base 养料子集, 否则 --mix trend 跑出来的全 bin kept_ids 会被误读。
    let mut report_obj = report_json.as_object().cloned().unwrap_or_default();
    report_obj.insert("seed_mix".to_string(), serde_json::Value::String(mix.to_string()));
    report_obj.insert(
        "injected_count".to_string(),
        serde_json::Value::Number(serde_json::Number::from(cycle.injected_experience.len())),
    );
    let report_json = serde_json::Value::Object(report_obj);
    let ts = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    // key 防碰撞: 同秒重复跑则加后缀 (handler 用裸秒, 本 bin 播种会连跑)。
    let mut key = format!("cycle_{ts}");
    let existing: std::collections::HashSet<String> =
        kv_list(&conn, "rsi_exam").into_iter().map(|(k, _)| k).collect();
    let mut n = 2u32;
    while existing.contains(&key) {
        key = format!("cycle_{ts}_{n}");
        n += 1;
    }
    match kv_set(&conn, "rsi_exam", &key, &report_json.to_string()) {
        Ok(()) => println!("[rsi-cycle] → 写入 rsi_exam 收据: {key} (kept={}, mix={mix})", report.kept),
        Err(e) => {
            eprintln!("[rsi-cycle] 写报告失败: {e}");
            std::process::exit(4);
        }
    }
    // ── 7. kept→tree 回流指令 (§9.3 缺口闭环: 本 bin 此前止于报告落盘,
    //    与 §3.6 tail 的 Strengthen+Mature 不对等, 且生产 0 执行) ──
    //    本 bin 不直写 registry (共享文件并发写竞态, 归属他窗): 打印与 §3.6
    //    tail 逐字段一致的 plan 对应命令, 由 operator 经既有生产命令执行。
    //    Plan 对应 (handlers_maintenance.rs §3.6):
    //      Strengthen{nt_mind::rsi_exam, "RSI↔REA cycle kept (transfer=X)"}
    //      Mature{nt_mind::rsi_exam} (门自裁 C0→C1/C1→C2; C1→C2 需 metadata wiring,
    //        缺时加 --wiring '<file:line>' —— D16)。
    if report.kept {
        print_reflux_instructions(report.transfer_ratio);
    }
}

/// 打印回流指令 (dry-run 与实跑共用; 与 §3.6 tail 逐字段一致)。
fn print_reflux_instructions(transfer_ratio: f64) {
    println!(
        "[rsi-cycle] 回流指令 (与 §3.6 tail 一致, 请经生产命令执行):\n\
         \u{0020} neotrix-capability strengthen --id nt_mind::rsi_exam --note \"RSI↔REA cycle kept (transfer={:.3})\"\n\
         \u{0020} neotrix-capability mature --id nt_mind::rsi_exam",
        transfer_ratio
    );
}

//! `nt_dsh_verify` — R3-d 抽样复核（源 ↔ nth 字节比对，零写库）。
//!
//! 票据原话是“三层抽 + 首轮重跑”。诚实切分：
//! **抽样与比对现在做；真重跑（调 turn 引擎 + 模型跑首轮 prompt）是 R4 的事**
//! —— R3 手里没有可用的重跑执行器，硬写“重跑”只能是 mock 演戏，
//! 演戏的绿比红更危险。比对以**文本 + 顺序**为准（`created_at` 是导入时刻，
//! 见 `nt_dsh_import` 时间戳注记，不比）。
//!
//! ## 抽样层（路线图 §5 三层，口径如实调整）
//!
//! 票据的“最近 N”按文件 mtime 取 —— mtime 只是“新”，与迁移正确性无关，
//! 真正的风险排序键是**未知事件密度**（读不透的地方最可能丢东西）。
//! 故三层为：**最长 N**（`total_lines` 最大）+ **风险最高 N**
//! （`unknown_total` 最大）+ **随机 N**（种子固定，可复现）。
//! 层间重叠去重（同一会话只核一次，多标 stratum）。
//!
//! ## 三条铁律
//!
//! 1. **零写库**：只调 `list/get` 读口 + 读源文件；测试数“复核前后行数”双验。
//! 2. **不符即红项**：数对不上/文本对不上/会话没了/源读不出来 ⇒ 记
//!    [`Mismatch`]，不清零、不跳过（跳过等于宣布“没抽过”）。
//! 3. **口径同源**：期望消息走 [`crate::nt_dsh_import::expected_messages`]，
//!    与导入同一函数 —— 复核与导入各算各的，复核本身就是摆设。

#![forbid(unsafe_code)]

use std::collections::HashSet;
use std::path::PathBuf;

use rand::SeedableRng;
use rand::seq::SliceRandom;

use crate::nt_dsh_import::{ImportReport, SessionStatus, expected_messages};
use crate::nt_dsh_report::SessionEntry;
use crate::nt_dsh_session::parse_session_file;
use crate::nt_error::NtBotError;
use crate::nt_store::NeobotStore;

/// 抽样计划（各层 N；`seed` 固定则随机层可复现）。
#[derive(Debug, Clone)]
pub struct SamplePlan {
    pub n_longest: usize,
    pub n_risky: usize,
    pub n_random: usize,
    pub seed: u64,
}

impl Default for SamplePlan {
    fn default() -> Self {
        Self {
            n_longest: 2,
            n_risky: 2,
            n_random: 2,
            seed: 0x5233,
        }
    }
}

/// 被抽中的复核项（`strata` 记它中了哪几层）。
#[derive(Debug, Clone)]
pub struct Sampled {
    pub dsh_id: String,
    pub convo_id: String,
    pub source_path: PathBuf,
    pub strata: Vec<&'static str>,
}

/// 采样候选（采样只看这四元组 —— 来源可以是报告+清单，也可以是边车
/// 映射重读源文件自算，两条路同一函数，防“两套采样各抽各的”）。
#[derive(Debug, Clone)]
pub struct VerifyCandidate {
    pub dsh_id: String,
    pub convo_id: String,
    pub source_path: PathBuf,
    pub total_lines: usize,
    pub unknown_total: usize,
}

/// 按候选三层抽样（`sample_for_verify` 的内核；返回按 dsh_id 排序，确定性）。
pub fn sample_candidates(cands: &[VerifyCandidate], plan: &SamplePlan) -> Vec<Sampled> {
    let mut sorted = cands.to_vec();
    sorted.sort_by(|a, b| a.dsh_id.cmp(&b.dsh_id));

    let mut picked: Vec<Sampled> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut take = |idx: usize, stratum: &'static str, list: &[VerifyCandidate]| {
        let c = &list[idx];
        let dsh = c.dsh_id.clone();
        if seen.insert(dsh.clone()) {
            picked.push(Sampled {
                dsh_id: dsh,
                convo_id: c.convo_id.clone(),
                source_path: c.source_path.clone(),
                strata: vec![stratum],
            });
        } else if let Some(p) = picked.iter_mut().find(|p| p.dsh_id == dsh) {
            if !p.strata.contains(&stratum) {
                p.strata.push(stratum);
            }
        }
    };

    // 最长层。
    let mut by_len = sorted.clone();
    by_len.sort_by(|a, b| b.total_lines.cmp(&a.total_lines).then(a.dsh_id.cmp(&b.dsh_id)));
    for i in 0..plan.n_longest.min(by_len.len()) {
        take(i, "longest", &by_len);
    }
    // 风险层（未知最多）。
    let mut by_risk = sorted.clone();
    by_risk.sort_by(|a, b| b.unknown_total.cmp(&a.unknown_total).then(a.dsh_id.cmp(&b.dsh_id)));
    for i in 0..plan.n_risky.min(by_risk.len()) {
        take(i, "risky", &by_risk);
    }
    // 随机层（种子固定）。
    let mut rng = rand::rngs::StdRng::seed_from_u64(plan.seed);
    let mut order_rand = sorted;
    order_rand.shuffle(&mut rng);
    for i in 0..plan.n_random.min(order_rand.len()) {
        take(i, "random", &order_rand);
    }

    picked.sort_by(|a, b| a.dsh_id.cmp(&b.dsh_id));
    picked
}

/// 三层抽样（候选 = 报告中 `Imported` 且有源路径的；返回按 dsh_id 排序，确定性）。
pub fn sample_for_verify(
    entries: &[SessionEntry],
    report: &ImportReport,
    plan: &SamplePlan,
) -> Vec<Sampled> {
    let cands: Vec<VerifyCandidate> = report
        .sessions
        .iter()
        .filter(|s| s.status == SessionStatus::Imported && s.convo_id.is_some())
        .filter_map(|s| {
            entries
                .iter()
                .find(|e| e.session_id == s.dsh_id)
                .map(|e| VerifyCandidate {
                    dsh_id: s.dsh_id.clone(),
                    convo_id: s.convo_id.clone().unwrap_or_default(),
                    source_path: s.source_path.clone().unwrap_or_else(|| PathBuf::from("")),
                    total_lines: e.total_lines,
                    unknown_total: e.unknown_counts.values().sum(),
                })
        })
        .collect();
    sample_candidates(&cands, plan)
}

/// 不符项种类（机器可读；展示串只讲“哪类对不上”，不贴全文 —— 全文进 detail 调查用）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MismatchKind {
    /// 映射的会话在库里没了。
    ConvoMissing,
    /// 源文件读/解析失败（`detail` 带原因）。
    SourceUnreadable,
    /// 消息数对不上（`detail` 记 期望数≠实际数）。
    CountDiff,
    /// 第 i 条角色/文本对不上（`detail` 记下标 + 双方摘要）。
    ContentDiff,
}

/// 单项不符。
#[derive(Debug, Clone)]
pub struct Mismatch {
    pub dsh_id: String,
    pub kind: MismatchKind,
    pub detail: String,
}

/// 复核报告（`mismatches` 空 ⇒ 本批抽样与源一字不差）。
#[derive(Debug, Clone)]
pub struct VerifyReport {
    pub checked: usize,
    pub mismatches: Vec<Mismatch>,
}

impl VerifyReport {
    pub fn clean(&self) -> bool {
        self.mismatches.is_empty()
    }
}

/// 复核抽样（源重读 → 期望消息 → 与库中 `list_messages` 逐条比；只读不写）。
pub fn verify_sample(
    sampled: &[Sampled],
    store: &NeobotStore,
) -> Result<VerifyReport, NtBotError> {
    let mut mismatches = Vec::new();
    for s in sampled {
        // 源重读。
        let parsed = match parse_session_file(&s.source_path) {
            Ok(p) => p,
            Err(e) => {
                mismatches.push(Mismatch {
                    dsh_id: s.dsh_id.clone(),
                    kind: MismatchKind::SourceUnreadable,
                    detail: format!("源重读失败: {e}"),
                });
                continue;
            }
        };
        let (expected, _, _) = expected_messages(&parsed);
        // 库中行。
        let got = match store.list_messages(&s.convo_id) {
            Ok(v) => v,
            Err(e) => {
                mismatches.push(Mismatch {
                    dsh_id: s.dsh_id.clone(),
                    kind: MismatchKind::ConvoMissing,
                    detail: format!("库中会话不可读: {e}"),
                });
                continue;
            }
        };
        if got.len() != expected.len() {
            mismatches.push(Mismatch {
                dsh_id: s.dsh_id.clone(),
                kind: MismatchKind::CountDiff,
                detail: format!("消息数 期望 {} ≠ 库中 {}", expected.len(), got.len()),
            });
            continue;
        }
        for (i, ((er, et), g)) in expected.iter().zip(got.iter()).enumerate() {
            if &g.role != er || &g.text != et {
                mismatches.push(Mismatch {
                    dsh_id: s.dsh_id.clone(),
                    kind: MismatchKind::ContentDiff,
                    detail: format!(
                        "第 {i} 条对不上（期望 {er}:{}字 ≠ 库中 {}:{}字）",
                        et.chars().count(),
                        g.role,
                        g.text.chars().count()
                    ),
                });
                break;
            }
        }
    }
    Ok(VerifyReport {
        checked: sampled.len(),
        mismatches,
    })
}

#[cfg(test)]
mod tests {
    use super::{SamplePlan, sample_for_verify, verify_sample};
    use crate::nt_dsh_import::{IMPORT_MAP_FILE_NAME, import_sessions};
    use crate::nt_dsh_report::{SESSION_FILE_NAME, scan_harness};
    use crate::nt_store::NeobotStore;
    use std::path::Path;

    fn msg(role: &str, id: &str, text: &str) -> String {
        format!(
            "{{\"type\":\"agent/inbox/spliced\",\"seq\":0,\"data\":{{\"inserted\":[{{\"role\":\"{role}\",\"id\":\"{id}\",\"content\":[{{\"type\":\"text\",\"text\":\"{text}\"}}]}}]}}}}"
        )
    }

    fn head(id: &str) -> String {
        format!("{{\"type\":\"session\",\"version\":4,\"id\":\"{id}\",\"createdAt\":1}}\n")
    }

    fn write_session(dir: &Path, ws: &str, sess: &str, lines: &[String]) {
        let d = dir.join("sessions").join(ws).join(sess);
        std::fs::create_dir_all(&d).expect("建目录");
        let text = lines.join("\n") + "\n";
        let bytes = zstd::encode_all(text.as_bytes(), 0).expect("压缩");
        std::fs::write(d.join(SESSION_FILE_NAME), bytes).expect("写文件");
    }

    /// 三会话：short（1 条）/ long（5 条，最长）/ risky（含 3 未知，风险最高）。
    fn setup_three() -> (std::path::PathBuf, NeobotStore, std::path::PathBuf) {
        let root = crate::nt_testutil::temp_dir("dsh-verify");
        write_session(&root, "ws", "s-short", &[head("s-short"), msg("user", "m1", "hi")]);
        let mut long = vec![head("s-long")];
        for i in 0..5 {
            long.push(msg(if i % 2 == 0 { "user" } else { "assistant" }, &format!("m{i}"), &format!("text-{i}")));
        }
        write_session(&root, "ws", "s-long", &long);
        let mut risky = vec![head("s-risky"), msg("user", "m1", "q")];
        for i in 0..3 {
            risky.push(format!("{{\"type\":\"future/thing-{i}\",\"seq\":{i},\"data\":{{}}}}"));
        }
        write_session(&root, "ws", "s-risky", &risky);
        let store = NeobotStore::open(":memory:").expect("内存库");
        let map = root.join(IMPORT_MAP_FILE_NAME);
        (root, store, map)
    }

    #[test]
    fn 三层抽全绿_层覆盖对得上() {
        let (root, store, map) = setup_three();
        let scan = scan_harness(&root).expect("清单");
        let entries = &scan.entries;
        let imp = import_sessions(&entries, &store, &map).expect("导入");
        assert_eq!(imp.imported_count(), 3);
        let plan = SamplePlan { n_longest: 1, n_risky: 1, n_random: 0, ..SamplePlan::default() };
        let sampled = sample_for_verify(&entries, &imp, &plan);
        let ids: Vec<&str> = sampled.iter().map(|s| s.dsh_id.as_str()).collect();
        assert!(ids.contains(&"s-long"), "最长层命中 s-long：{ids:?}");
        assert!(ids.contains(&"s-risky"), "风险层命中 s-risky：{ids:?}");
        assert_eq!(sampled.len(), 2, "层去重后 2 项");
        let rep = verify_sample(&sampled, &store).expect("复核");
        assert_eq!(rep.checked, 2);
        assert!(rep.clean(), "干净导入 ⇒ 零不符：{:?}", rep.mismatches);
    }

    #[test]
    fn 篡改检出_多一条即红且点名() {
        let (root, store, map) = setup_three();
        let scan = scan_harness(&root).expect("清单");
        let entries = &scan.entries;
        let imp = import_sessions(&entries, &store, &map).expect("导入");
        let plan = SamplePlan { n_longest: 3, n_risky: 0, n_random: 0, ..SamplePlan::default() };
        let sampled = sample_for_verify(&entries, &imp, &plan);
        assert_eq!(sampled.len(), 3);
        // 篡改：给 s-long 追加一条（模拟库中多写 / 源少读）。
        let long_cid = sampled.iter().find(|s| s.dsh_id == "s-long").expect("s-long").convo_id.clone();
        store.append_message(&long_cid, "user", "tamper-extra").expect("篡改写入");
        let rep = verify_sample(&sampled, &store).expect("复核");
        assert!(!rep.clean(), "篡改必须红");
        assert_eq!(rep.mismatches.len(), 1, "只红被篡改的一项");
        assert_eq!(rep.mismatches[0].dsh_id, "s-long", "点名到会话");
        assert!(matches!(rep.mismatches[0].kind, super::MismatchKind::CountDiff));
    }

    #[test]
    fn 源损坏后复核显错_不绿不炸() {
        let (root, store, map) = setup_three();
        let scan = scan_harness(&root).expect("清单");
        let entries = &scan.entries;
        let imp = import_sessions(&entries, &store, &map).expect("导入");
        let plan = SamplePlan { n_longest: 1, n_risky: 0, n_random: 0, ..SamplePlan::default() };
        let sampled = sample_for_verify(&entries, &imp, &plan);
        // 导入后源文件被破坏（磁盘坏 / 被他物覆盖）。
        std::fs::write(&sampled[0].source_path, b"garbage-now").expect("破坏源");
        let rep = verify_sample(&sampled, &store).expect("复核本身不炸");
        assert_eq!(rep.mismatches.len(), 1);
        assert!(matches!(rep.mismatches[0].kind, super::MismatchKind::SourceUnreadable));
    }

    #[test]
    fn 复核零写库_行数前后一致() {
        let (root, store, map) = setup_three();
        let scan = scan_harness(&root).expect("清单");
        let entries = &scan.entries;
        let imp = import_sessions(&entries, &store, &map).expect("导入");
        let count_rows = || {
            store
                .list_all_conversations()
                .expect("列表")
                .iter()
                .map(|c| store.list_messages(&c.id).expect("读").len())
                .sum::<usize>()
        };
        let before = (store.list_all_conversations().expect("c").len(), count_rows());
        let plan = SamplePlan::default();
        let sampled = sample_for_verify(&entries, &imp, &plan);
        let _ = verify_sample(&sampled, &store).expect("复核");
        let after = (store.list_all_conversations().expect("c2").len(), count_rows());
        assert_eq!(before, after, "复核必须零写（会话数+消息数不变）");
    }
}

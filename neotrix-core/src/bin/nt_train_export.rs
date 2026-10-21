//! NT-TRAIN-EXPORT — 从 cocoons.json 导出 MiniMind JSONL 训练数据
//!
//! 用法：
//! - 全量：`cargo run -p neotrix --bin nt-train-export`
//! - 增量：`cargo run -p neotrix --bin nt-train-export -- --incremental`
//!   （读水位文件，只导新记忆并 append，完事更新水位；cron 可直接调）
//! - 定点：`... -- --since-ts 1758000000 --append`
//! - 修号：`... -- --repair-ids`（清理**跨茧重号**；重号会让检索结果随 HashMap
//!   迭代顺序跳变 —— 2026-10-21 独立复核实测命中数在 3/4/5/7 之间跳）
//! - 精华：`... -- --essence <essence.jsonl>`
//!   （**只**吸收蒸馏后的精华：机制 + 原文引句 + 出处 + 情感 + 意义/细节；
//!    原始转写会被 `NtEssence::validate` 拒绝 ⇒ 素材进不来，知识进得来）
//! - 入库：`... -- --ingest models/training/repo_cards.jsonl`
//!   （crawl_queue 格式 {url,title,content,domain} → 记忆灌入 cocoons，加法合并）
//! - 熔炼：`cargo run -p neotrix --bin nt-train-export -- --refine`
//!   （knowledge.db experience → 晶体 episodes → evolve → crystal.json + cocoons 落盘；
//!   opencode 蒸馏行入库后跑此模式即完成“蒸馏到晶体核心”）
//! - 心跳：`cargo run -p neotrix --bin nt-train-export -- --heartbeat`
//!   （**空闲时的底层安全巡检**：讲义「就算她沉浸发呆，底层还有安全机制默默守护」；
//!   只读不落盘，建议 cron/launchd 周期调用）
//! - 情绪轨迹：`cargo run -p neotrix --bin nt-train-export -- --timeline`
//!   （打印晶体「每个时间点」的情绪状态：valence / arousal / 摄入条数 / 来源）
//! - 检索：`cargo run -p neotrix --bin nt-train-export -- --search "意识 激活得分"`
//!   （**本地自由文本检索**晶体记忆：不联网、不依赖任何外部 app；
//!   输出 JSONL，每行一个命中，便于脚本消费）
//!
//! 产出到 `models/training/`：
//! - pretrain.jsonl（全部记忆 → {"text": ...}）
//! - sft.jsonl（推理链 → 对话格式，需 archive_train 后才有内容）
//! - think.jsonl（推理链 → <think> 痕迹，需 archive_train 后才有内容）
//! - dpo.jsonl（成功 vs 失败配对，需 experience 数据）

use neotrix::l5_cognition::nt_crystal_core::cocoons::CocoonStore;
use neotrix::l5_cognition::nt_crystal_core::consciousness::CrystalConsciousness;
use neotrix::l5_cognition::nt_crystal_core::{AwakenBudget, CrystalCore, CrystalEngine, NtTrainExport};
use std::path::PathBuf;

/// 缺陷 #8 修复：增量水位文件（上次导出的最大 created_at）
const STATE_FILE: &str = ".export_state";

fn read_state(dir: &std::path::Path) -> u64 {
    std::fs::read_to_string(dir.join(STATE_FILE))
        .ok()
        .and_then(|s| s.trim().parse().ok())
        .unwrap_or(0)
}

fn write_state(dir: &std::path::Path, ts: u64) {
    let _ = std::fs::write(dir.join(STATE_FILE), ts.to_string());
}

/// 入库：crawl_queue 格式 JSONL → 新记忆 → 加法合并进 cocoons。
/// 每行 {url, title, content, domain}；content 为空则用 title 兜底；
/// 去重靠 sync（同 id 跳过）+ 内容哈希（同 content 不同源跳过）。
fn ingest_file(path: &std::path::Path) {
    use neotrix::l5_cognition::nt_crystal_core::consciousness::MemoryType;
    use std::collections::HashSet;

    let data = std::fs::read_to_string(path).expect("read ingest jsonl");
    // 现有内容指纹（防重复入库）
    let store = CocoonStore::load();
    let mut seen: HashSet<String> = HashSet::new();
    for cocoon in store.cocoons.values() {
        for m in &cocoon.memories {
            seen.insert(content_hash(&m.content));
        }
    }
    eprintln!("[ingest] existing fingerprints: {}", seen.len());

    let mut consciousness = CrystalConsciousness::new("SmeltIngest");
    let mut n_new = 0usize;
    let mut n_dup = 0usize;
    for line in data.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let v: serde_json::Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let title = v.get("title").and_then(|x| x.as_str()).unwrap_or("").trim();
        let content = v.get("content").and_then(|x| x.as_str()).unwrap_or("").trim();
        let domain = v.get("domain").and_then(|x| x.as_str()).unwrap_or("smelt").trim();
        let url = v.get("url").and_then(|x| x.as_str()).unwrap_or("");
        let body = if content.is_empty() { title } else { content };
        if body.is_empty() {
            continue;
        }
        let tagged = if url.is_empty() {
            body.to_string()
        } else {
            format!("[ingest:{url}] {body}")
        };
        if !seen.insert(content_hash(&tagged)) {
            n_dup += 1;
            continue;
        }
        consciousness.remember(tagged, MemoryType::Fact, domain, 0.6);
        n_new += 1;
    }
    eprintln!("[ingest] new={n_new} dup-skipped={n_dup}");

    if n_new > 0 {
        let mut store = CocoonStore::load();
        store.sync_from_consciousness(&consciousness);
        store.save().expect("save cocoons");
        eprintln!("[ingest] cocoons merged + saved");
    }
}

/// 内容指纹（与 store 比对用；稳定哈希，非密码学）
fn content_hash(s: &str) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    format!("{:016x}", h.finish())
}

/// 精华摄入：把**蒸馏后的精华**（机制+情感+出处）落进晶体。
///
/// ⛔ 与 `--ingest` 的区别是**硬约束**：
/// - `--ingest` 吃**原始行**（`{url,title,content,domain}`）⇒ 整块原文进晶体；
/// - `--essence` 只吃**精华记录**（`NtEssence`）⇒ 必须有机制、原文引句、出处、
///   情感标注、意义/细节；且正文长度受限 ⇒ **原始转写进不来**。
///   ⇒ 「吸收到晶体的只能是蒸馏后的精华」由 `NtEssence::validate` 强制。
fn ingest_essence(path: &std::path::Path) {
    use neotrix::l5_cognition::nt_crystal_core::nt_essence::NtEssence;

    let data = std::fs::read_to_string(path).expect("read essence jsonl");
    let store = CocoonStore::load();
    let mut consciousness = CrystalConsciousness::new("Essence");
    store.sync_to_consciousness(&mut consciousness);

    let mut ok = 0usize;
    let mut rejected = 0usize;
    for (i, line) in data.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let essence: NtEssence = match serde_json::from_str(line) {
            Ok(e) => e,
            Err(e) => {
                eprintln!("[essence] 行 {} 解析失败: {}", i + 1, e);
                rejected += 1;
                continue;
            }
        };
        match consciousness.absorb_essence(&essence) {
            Ok(_) => ok += 1,
            Err(e) => {
                eprintln!("[essence] 拒绝《{}》: {}", essence.title, e);
                rejected += 1;
            }
        }
    }
    eprintln!("[essence] 吸收 {ok} 条 / 拒绝 {rejected} 条");
    if ok > 0 {
        let mut store = CocoonStore::load();
        store.sync_from_consciousness(&consciousness);
        store.save().expect("save cocoons");
        eprintln!("[essence] 茧已落盘");
    }
}

/// 熔炼：knowledge.db → 晶体核心全链路（觉醒→镜像→进化→巩固→双落盘）。
/// 经验预算提到 20000，确保蒸馏新行（rowid 尾部）能被 mirror 到；
/// mirror 按 (title, action) 去重，可重复跑。
fn refine_crystal() {
    use neotrix::l5_cognition::nt_crystal_core::consciousness::CrystalConsciousness;
    let db_path = dirs::home_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join(".neotrix")
        .join("knowledge.db");
    let mut core = CrystalCore::load().unwrap_or_else(|_| CrystalCore::new("Refine"));
    let before = core.experience.stats().total_episodes;
    let mut consciousness = CrystalConsciousness::new("Refine");
    let budget = AwakenBudget {
        experience: 20000,
        verbose: true,
        ..AwakenBudget::default()
    };
    match CrystalEngine::full_refine(&mut core, &mut consciousness, &db_path, &budget) {
        Ok(rep) => {
            let after = core.experience.stats().total_episodes;
            eprintln!("[refine] report: {rep:?}");
            eprintln!("[refine] episodes before={before} after={after} (mirrored this run={})", rep.mirrored);
        }
        Err(e) => {
            eprintln!("[refine] FAILED: {e}");
            std::process::exit(1);
        }
    }
}

/// 检索模式：本地自由文本检索晶体记忆（**不联网、不依赖任何外部 app**）。
///
/// 语料 = 落盘的 cocoons（`sync_to_consciousness`）⇒ 检索面 = 晶体**自己知道的全部**，
/// 而不是某次外部采集的快照。
/// 输出 JSONL（每行一个命中）⇒ 可直接被脚本/`jq` 消费。
fn search_crystal(query: &str, limit: usize) {
    let cocoons = CocoonStore::load();
    let mut consciousness = CrystalConsciousness::new("Search");
    cocoons.sync_to_consciousness(&mut consciousness);
    eprintln!(
        "[search] corpus={} memories  query={:?}  limit={}",
        consciousness.memories.len(),
        query,
        limit
    );
    let hits = consciousness.search(query, limit);
    for h in &hits {
        let line = serde_json::json!({
            "id": h.id,
            "domain": h.domain,
            "score": h.score,
            "strength": h.strength,
            "depth": h.depth.as_str(),
            "memory_type": format!("{:?}", h.memory_type),
            "content": h.content,
        });
        println!("{}", line);
    }
    eprintln!("[search] {} hits", hits.len());
}

/// 情绪轨迹模式：打印晶体「每个时间点」的情绪状态。
///
/// 讲义：情绪不是静态值，是**时间序列**（Deep Pattern 闭环 ⇒ 过去塑造现在）。
/// ⇒ 晶体每次摄入一批内容就落一个点，这里按时间升序打印。
fn timeline_crystal(limit: usize) {
    let cocoons = CocoonStore::load();
    let mut consciousness = CrystalConsciousness::new("Timeline");
    cocoons.sync_to_consciousness(&mut consciousness);
    let trail = consciousness.affect_trail();
    eprintln!(
        "[timeline] {} points (cap {})",
        trail.len(),
        neotrix::l5_cognition::nt_crystal_core::AFFECT_TRAIL_CAP
    );
    let start = trail.len().saturating_sub(limit);
    for p in &trail[start..] {
        println!(
            "{}  valence={:+.3}  arousal={:.3}  items={}  source={}",
            p.ts, p.valence, p.arousal, p.items, p.source
        );
    }
    let r = consciousness.self_report();
    eprintln!(
        "[timeline] now: valence={:+.3} arousal={:.3} memories={}",
        r.valence, r.arousal, r.memory_count
    );
}

/// **心跳**模式：空闲时的底层安全巡检。
///
/// 讲义（2026-10-20 全量 ASR 转写，#心光）：
/// > 「就算她沉浸发呆，底层还有安全机制默默守护。」
///
/// ⇒ 晶体**不被投喂时**也必须能察觉危险。
/// 本命令加载晶体 ⇒ 跑一轮 `update_present()`（含威胁扫描 / 保护 / 封存判定）
/// ⇒ 打印当刻状态。**只读 + 不落盘**：心跳不该改动晶体，只该观察它。
/// 建议交给 cron / launchd 周期调用（如每 5 分钟一次）。
fn heartbeat_crystal() {
    let cocoons = CocoonStore::load();
    let mut consciousness = CrystalConsciousness::new("Heartbeat");
    cocoons.sync_to_consciousness(&mut consciousness);
    let action = consciousness.update_present();
    let r = consciousness.self_report();
    let out = serde_json::json!({
        "action": action.kind.as_str(),
        "reason": action.reason,
        "sealed": r.sealed,
        "awareness": r.awareness,
        "valence": r.valence,
        "arousal": r.arousal,
        "control_level": r.control_level,
        "attention": r.attention,
        "workspace": r.workspace.admitted.len(),
        "workspace_rejected": r.workspace.rejected,
        "workspace_expired": r.workspace.expired,
        "care_items": r.care_items,
        "memories": r.memory_count,
    });
    println!("{}", out);
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    // 熔炼模式优先：蒸馏行入库后，一键炼入晶体核心（不碰导出逻辑）
    if args.iter().any(|a| a == "--refine") {
        refine_crystal();
        return;
    }
    // 检索模式优先：本地自由文本检索（不联网）
    if let Some(pos) = args.iter().position(|a| a == "--search") {
        let query = args.get(pos + 1).cloned().unwrap_or_default();
        if query.is_empty() {
            eprintln!("[search] usage: --search <query> [--limit N]");
            std::process::exit(2);
        }
        let limit = args
            .windows(2)
            .find(|w| w[0] == "--limit")
            .and_then(|w| w[1].parse().ok())
            .unwrap_or(10usize);
        search_crystal(&query, limit);
        return;
    }
    // 心跳模式：空闲时的底层安全巡检（只读，不落盘）
    if args.iter().any(|a| a == "--heartbeat") {
        heartbeat_crystal();
        return;
    }
    // 情绪轨迹模式：打印「每个时间点」的情绪状态
    if args.iter().any(|a| a == "--timeline") {
        let limit = args
            .windows(2)
            .find(|w| w[0] == "--limit")
            .and_then(|w| w[1].parse().ok())
            .unwrap_or(50usize);
        timeline_crystal(limit);
        return;
    }
    // 修复模式：清理跨茧重号（否则检索结果随迭代顺序跳变）
    if args.iter().any(|a| a == "--repair-ids") {
        let mut store = CocoonStore::load();
        let n = store.rekey_duplicate_ids();
        store.save().expect("save cocoons");
        eprintln!("[repair-ids] 重键 {n} 条跨茧重号");
        return;
    }
    // 精华摄入模式优先：只吃蒸馏后的精华（原始素材进不来）
    if let Some(pos) = args.iter().position(|a| a == "--essence") {
        let file = args.get(pos + 1).cloned().unwrap_or_default();
        if file.is_empty() {
            eprintln!("[essence] usage: --essence <essence.jsonl>");
            std::process::exit(2);
        }
        ingest_essence(&std::path::PathBuf::from(file));
        return;
    }
    // 入库模式优先：不碰导出逻辑
    if let Some(pos) = args.iter().position(|a| a == "--ingest") {
        let file = args.get(pos + 1).cloned().unwrap_or_default();
        if file.is_empty() {
            eprintln!("[ingest] usage: --ingest <jsonl>");
            std::process::exit(2);
        }
        ingest_file(&std::path::PathBuf::from(file));
        return;
    }
    let incremental = args.iter().any(|a| a == "--incremental");
    let append = incremental || args.iter().any(|a| a == "--append");
    let since_ts = args
        .windows(2)
        .find(|w| w[0] == "--since-ts")
        .and_then(|w| w[1].parse().ok());

    let out_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .join("models")
        .join("training");
    std::fs::create_dir_all(&out_dir).expect("create training dir");

    // 1. 加载 cocoons → consciousness
    eprintln!("[export] loading cocoons...");
    let cocoons = CocoonStore::load();
    let stats = cocoons.stats();
    eprintln!(
        "[export] {} domains, {} memories",
        stats.cocoon_count, stats.total_memories
    );

    let mut consciousness = CrystalConsciousness::new("Export");
    cocoons.sync_to_consciousness(&mut consciousness);
    eprintln!("[export] consciousness: {} memories", consciousness.memories.len());

    // 2. 加载 crystal core（经验数据）
    let core = CrystalCore::load().unwrap_or_else(|_| CrystalCore::new("Export"));

    // 3. 水位：--incremental 读 state；--since-ts 定点；缺省全量
    let since = if incremental {
        read_state(&out_dir)
    } else {
        since_ts.unwrap_or(0)
    };
    eprintln!("[export] mode: {} since_ts={since}", if append { "append" } else { "overwrite" });

    let emit = |path: PathBuf, lines: &[String], label: &str| {
        let n = if append {
            NtTrainExport::append_jsonl(&path, lines).expect("append jsonl")
        } else {
            NtTrainExport::write_jsonl(&path, lines).expect("write jsonl")
        };
        eprintln!("[export] {label}: {n} lines");
        n
    };

    // 4. 导出（增量按时间戳过滤；dpo 无时间戳，全量语义保持 overwrite/append 原样）
    eprintln!("[export] generating pretrain lines...");
    let pretrain = if since > 0 {
        NtTrainExport::pretrain_lines_since(&consciousness, since)
    } else {
        NtTrainExport::pretrain_lines(&consciousness)
    };
    emit(out_dir.join("pretrain.jsonl"), &pretrain, "pretrain.jsonl");

    eprintln!("[export] generating sft lines...");
    let sft = if since > 0 {
        NtTrainExport::sft_lines_since(&consciousness, since)
    } else {
        NtTrainExport::sft_lines(&consciousness)
    };
    emit(out_dir.join("sft.jsonl"), &sft, "sft.jsonl");

    eprintln!("[export] generating think lines...");
    let think = if since > 0 {
        NtTrainExport::think_lines_since(&consciousness, since)
    } else {
        NtTrainExport::think_lines(&consciousness)
    };
    emit(out_dir.join("think.jsonl"), &think, "think.jsonl");

    eprintln!("[export] generating dpo lines...");
    let dpo = NtTrainExport::dpo_lines(&core);
    emit(out_dir.join("dpo.jsonl"), &dpo, "dpo.jsonl");

    // 5. 增量水位前移
    if incremental {
        let high = NtTrainExport::max_created_at(&consciousness);
        write_state(&out_dir, high);
        eprintln!("[export] state watermark -> {high}");
    }

    eprintln!("[export] done. files in {}", out_dir.display());
}

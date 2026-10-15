//! # nt-crystal-smelter — 不停拉取 × 不停对话 × 熔炼晶体 (R-P79 生产接线)
//!
//! ```text
//! nt-crystal-smelter [--model m] [--batch 4] [--cycles 0] [--interval-secs 30]
//! ```
//!
//! - 外部源：`~/.neotrix/crawl_queue.jsonl` + `kb_pattern.jsonl` +
//!   `kb_theory.jsonl` + `pending-absorb.json`（四源全读，无一偏废；缺文件即跳过）。
//! - 大模型对话：`NtModelCliAsk`（`--model` / `NEOTRIX_DIALOGUE_MODEL` / 兜底免费档，
//!   与 `ntcode` 同口径，不自造第二个模型选择器）。
//! - 熔炼：`NtSmelter::run_once`（内核纯函数）→ `NtInnerLoop::persist` 落盘。
//! - 不停：`--cycles 0` 即无限（Ctrl-C 停），每轮间隔 `--interval-secs`；
//!   空转（回流与四源全空/全已见）即收口退出（有限模式）或休眠等新料（无限模式）。
//! - 回流：每轮 `follow_ups`（薄弱场景需求清单）有界入队，下轮优先于外部源
//!   消费 —— 具身闭环第 5→6→1 步（失败分析→薄弱需求→回炉），三重有界防发散。
//! - 漫游：回流与四源皆空时，按晶体自身缺口（未裁决矛盾/弱记忆）自主补料，
//!   永不因无料空转；去重集保证有界终止。弱记忆漫游只在健康轮次后开（失败轮
//!   不清算弱残渣，防全失败自激振荡）。⛔ 不取能力分缺口（空晶体基线全低，
//!   取了则失停机性）。真机外网漫游是后续接线点（crawl 队列表单已预留）。
//! - 人：无人值守用自动批准（空文批准＝关闭需求单，不注入噪声）；如需人工值守
//!   请用 `ntcode`（本 bin 只做连续熔炼，不做交互）。
//! - 代码校验（E3-P3 生产接线）：`--verify` 注入 `CliCodeVerifier`（白名单
//!   rust/python 编译器 ＋ 隔离 tempdir ＋ 超时 kill，只查语法/类型**不执行**
//!   用户代码）。默认关（行为零变更）；开时校验失败的子任务记 `failed` 回流重试。
//!
//! 退出码：0 全收敛或空转收口 / 2 末轮有人挂起或打满轮次 / 1 参数错误。

use neotrix::l1_action::nt_model_cli::NtModelCliAsk;
use neotrix::l1_action::nt_crystal_verifier::{CliCodeVerifier, VerifierConfig};
use neotrix::l5_cognition::nt_crystal_core::NtCodeVerify;
use neotrix::l5_cognition::nt_crystal_core::{
    CrystalCore, NtDemand, NtExternalFetch, NtExternalItem, NtHumanChannel, NtHumanReply,
    NtInnerLoop, NtSmelter, NtSmelterConfig, NtTaskLoopConfig, NtTrainExport,
};
use std::collections::{HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::time::Duration;

/// 兜底免费模型（与 `ntcode` 同值同理由，见该文件头注；漂移复核跑
/// `opencode models | grep mimo` 对比本常量）。
const FALLBACK_FREE_MODEL: &str = "opencode/mimo-v2.6-flash-free";

struct Args {
    model: Option<String>,
    batch: usize,
    cycles: usize,
    interval_secs: u64,
    max_rounds: usize,
    timeout_secs: u64,
    molt_floor: f64,
    /// 代码校验（E3-P3）：true 时注入 `CliCodeVerifier`。
    verify: bool,
    /// 单次编译超时秒数（E3-P3）。
    verify_timeout_secs: u64,
    /// 蜕皮执行（P1 缺口关闭）：true 时把 dry-run 候选里最弱的前 N 个真删。
    /// 默认关（行为零变更：只报不删）。N 由 molt_max 给。
    molt_apply: bool,
    /// 单轮执行上限（1..=32，缺省 8；内核侧另有 32 硬顶，双保险）。
    molt_max: usize,
    /// 全自主运行声明（autopilot Phase 1）：true = 操作员显式声明本轮无人值守。
    /// 默认关。只做 provenance（启动声明＋报告/Episode 标记），不改变收敛/重试/
    /// 校验/删除任一行为 —— 今天默认就是自动批准跑，不传本 flag 跑得一模一样，
    /// 区别仅在于账本记不记"这次是声明过的无人值守"。
    autopilot: bool,
}

fn usage() -> &'static str {
    "用法: nt-crystal-smelter [--model provider/model] [--batch N] [--cycles N] [--interval-secs N] [--max-rounds N] [--timeout-secs N] [--molt-floor F] [--verify] [--verify-timeout-secs N] [--molt-apply] [--molt-max N] [--autopilot]\n\
     --batch 缺省 4（1..=32）；--cycles 缺省 1，0=无限（Ctrl-C 停）；--interval-secs 缺省 30；\n\
     --max-rounds 缺省 3；--molt-floor 缺省 0.30（dry-run 只报不删）。\n\
     --verify 开代码校验（白名单 rust/python，只查语法/类型不执行；默认关）。\n\
     --molt-apply 把最弱的前 --molt-max（缺省 8）个候选真删（默认关；删前先打 dry-run 数）。\n\
     --autopilot 声明本轮无人值守（默认关；只做标记：启动声明＋报告/Episode 落盘标记，不改变任何行为）。"
}

fn parse_args(argv: &[String]) -> Result<Args, String> {
    let mut model: Option<String> = std::env::var("NEOTRIX_DIALOGUE_MODEL").ok();
    let mut batch = 4usize;
    let mut cycles = 1usize;
    let mut interval_secs = 30u64;
    let mut max_rounds = 3usize;
    let mut timeout_secs = 300u64;
    let mut molt_floor = 0.3f64;
    let mut verify = false;
    let mut verify_timeout_secs = 30u64;
    let mut molt_apply = false;
    let mut molt_max = 8usize;
    let mut autopilot = false;
    let mut i = 1;
    while i < argv.len() {
        match argv[i].as_str() {
            "--help" | "-h" => return Err(usage().to_string()),
            "--model" => {
                i += 1;
                model = Some(
                    argv.get(i)
                        .ok_or_else(|| "--model 缺参数".to_string())?
                        .clone(),
                );
            }
            "--batch" => {
                i += 1;
                batch = argv
                    .get(i)
                    .ok_or_else(|| "--batch 缺参数".to_string())?
                    .parse::<usize>()
                    .map_err(|_| "--batch 不是数字".to_string())?
                    .clamp(1, 32);
            }
            "--cycles" => {
                i += 1;
                cycles = argv
                    .get(i)
                    .ok_or_else(|| "--cycles 缺参数".to_string())?
                    .parse::<usize>()
                    .map_err(|_| "--cycles 不是数字".to_string())?;
            }
            "--interval-secs" => {
                i += 1;
                interval_secs = argv
                    .get(i)
                    .ok_or_else(|| "--interval-secs 缺参数".to_string())?
                    .parse::<u64>()
                    .map_err(|_| "--interval-secs 不是数字".to_string())?
                    .max(1);
            }
            "--max-rounds" => {
                i += 1;
                max_rounds = argv
                    .get(i)
                    .ok_or_else(|| "--max-rounds 缺参数".to_string())?
                    .parse::<usize>()
                    .map_err(|_| "--max-rounds 不是数字".to_string())?
                    .clamp(1, 10);
            }
            "--timeout-secs" => {
                i += 1;
                timeout_secs = argv
                    .get(i)
                    .ok_or_else(|| "--timeout-secs 缺参数".to_string())?
                    .parse::<u64>()
                    .map_err(|_| "--timeout-secs 不是数字".to_string())?
                    .max(10);
            }
            "--molt-floor" => {
                i += 1;
                molt_floor = argv
                    .get(i)
                    .ok_or_else(|| "--molt-floor 缺参数".to_string())?
                    .parse::<f64>()
                    .map_err(|_| "--molt-floor 不是数字".to_string())?
                    .clamp(0.0, 1.0);
            }
            "--molt-apply" => {
                molt_apply = true;
            }
            "--molt-max" => {
                i += 1;
                molt_max = argv
                    .get(i)
                    .ok_or_else(|| "--molt-max 缺参数".to_string())?
                    .parse::<usize>()
                    .map_err(|_| "--molt-max 不是数字".to_string())?
                    .clamp(1, 32);
            }
            "--autopilot" => {
                autopilot = true;
            }
            "--verify" => {
                verify = true;
            }
            "--verify-timeout-secs" => {
                i += 1;
                verify_timeout_secs = argv
                    .get(i)
                    .ok_or_else(|| "--verify-timeout-secs 缺参数".to_string())?
                    .parse::<u64>()
                    .map_err(|_| "--verify-timeout-secs 不是数字".to_string())?
                    .clamp(5, 120);
            }
            other if other.starts_with('-') => {
                return Err(format!("未知参数 {other}\n{usage}", usage = usage()));
            }
            positional => {
                return Err(format!("多余位置参数 {positional}\n{usage}", usage = usage()));
            }
        }
        i += 1;
    }
    Ok(Args {
        model,
        batch,
        cycles,
        interval_secs,
        max_rounds,
        timeout_secs,
        molt_floor,
        verify,
        verify_timeout_secs,
        molt_apply,
        molt_max,
        autopilot,
    })
}

// ============================================================================
// 四源文件拉取（bin 侧 IO，内核只认 NtExternalItem）
// ============================================================================

fn home_neotrix() -> std::path::PathBuf {
    dirs::home_dir()
        .unwrap_or_else(|| std::path::PathBuf::from("."))
        .join(".neotrix")
}

fn hash8(s: &str) -> String {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    s.hash(&mut h);
    format!("{:08x}", h.finish() & 0xffff_ffff)
}

/// 队行去重 id：`crawl-{url哈希}-{正文哈希}`。
/// 双哈希的理由（2026-10-14 实测）：HF 桥逐行同 url（`hf-dataset://owner/name`），
/// 裸 url 哈希会把整库合并成 1 条（3 行 pilot 只吃了 1 行）。正文哈希保证行级唯一，
/// url 哈希保留来源分组可读性。seen 集只活进程内存，无跨跑迁移问题。
fn crawl_id(url: &str, body: &str) -> String {
    if url.trim().is_empty() {
        return format!("crawl-{}", hash8(body));
    }
    format!("crawl-{}-{}", hash8(url), hash8(body))
}

fn read_crawl_items(root: &std::path::Path) -> Vec<NtExternalItem> {
    let path = root.join("crawl_queue.jsonl");
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    if text.trim().is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for line in text.lines() {
        let v: serde_json::Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let url = v.get("url").and_then(|x| x.as_str()).unwrap_or("");
        let title = v.get("title").and_then(|x| x.as_str()).unwrap_or("");
        let content = v.get("content").and_then(|x| x.as_str()).unwrap_or("");
        let domain = v
            .get("domain")
            .and_then(|x| x.as_str())
            .unwrap_or("external");
        let body = if content.trim().is_empty() {
            title.to_string()
        } else if title.trim().is_empty() {
            content.to_string()
        } else {
            format!("{title}\n{content}")
        };
        if body.trim().is_empty() {
            continue;
        }
        let id = crawl_id(url, &body);
        out.push(NtExternalItem::new(id, "crawl_queue", domain, body));
    }
    out
}

fn read_kb_jsonl_items(root: &std::path::Path, file: &str, source: &str) -> Vec<NtExternalItem> {
    let path = root.join(file);
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    if text.trim().is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    for line in text.lines() {
        let v: serde_json::Value = match serde_json::from_str(line) {
            Ok(v) => v,
            Err(_) => continue,
        };
        let body = v
            .get("content")
            .or_else(|| v.get("claim"))
            .or_else(|| v.get("name"))
            .and_then(|x| x.as_str())
            .unwrap_or("")
            .to_string();
        if body.trim().is_empty() {
            continue;
        }
        let domain = v
            .get("domain")
            .and_then(|x| x.as_str())
            .unwrap_or(source)
            .to_string();
        out.push(NtExternalItem::new(
            format!("{}-{}", source, hash8(&body)),
            source,
            domain,
            body,
        ));
    }
    out
}

fn read_pending_items(root: &std::path::Path) -> Vec<NtExternalItem> {
    let path = root.join("pending-absorb.json");
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    if text.trim().is_empty() {
        return Vec::new();
    }
    let items = match neotrix::l5_cognition::nt_crystal_core::engine::CrystalEngine::parse_pending_absorb(
        &text,
    ) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };
    items
        .into_iter()
        .map(|it| {
            let body = format!("{}：{} → {}（{}）", it.context, it.action, it.result, it.reflection);
            NtExternalItem::new(
                format!("pending-{}", hash8(&body)),
                "pending",
                it.domain,
                body,
            )
        })
        .collect()
}

/// 四源文件拉取器：每次重读磁盘（新料下轮即见），内存 `seen` 守幂等
/// （ack 只记 seen、不删源文件，⛔ 不碰他窗正在写的队尾）。
pub struct NtFileFetch {
    seen: std::sync::Mutex<HashSet<String>>,
}

impl NtFileFetch {
    pub fn new() -> Self {
        Self {
            seen: std::sync::Mutex::new(HashSet::new()),
        }
    }

    fn all_unseen(&self) -> Vec<NtExternalItem> {
        let root = home_neotrix();
        let mut all = Vec::new();
        all.extend(read_crawl_items(&root));
        all.extend(read_kb_jsonl_items(&root, "kb_pattern.jsonl", "kb_pattern"));
        all.extend(read_kb_jsonl_items(&root, "kb_theory.jsonl", "kb_theory"));
        all.extend(read_pending_items(&root));
        // 同 id 去重（四源间撞 id 只留第一条，确定性按来源序）。
        let mut dedup: HashMap<String, NtExternalItem> = HashMap::new();
        for it in all {
            dedup.entry(it.id.clone()).or_insert(it);
        }
        let seen = self.seen.lock().unwrap_or_else(|e| e.into_inner());
        let mut out: Vec<NtExternalItem> = dedup
            .into_values()
            .filter(|it| !seen.contains(&it.id))
            .collect();
        out.sort_by(|a, b| a.id.cmp(&b.id));
        out
    }
}

impl Default for NtFileFetch {
    fn default() -> Self {
        Self::new()
    }
}

impl NtExternalFetch for NtFileFetch {
    fn fetch(&self, budget: usize) -> Vec<NtExternalItem> {
        let mut all = self.all_unseen();
        all.truncate(budget.clamp(1, 32));
        all
    }
    fn ack(&self, ids: &[String]) {
        if let Ok(mut seen) = self.seen.lock() {
            for id in ids {
                seen.insert(id.clone());
            }
        }
    }
}

/// 无人值守人类通道：全部需求单空文批准（关闭需求单，不注入噪声）。
/// 需要人工复核请用 `ntcode`（本 bin 只做连续熔炼）。
pub struct NtAutoApproveHuman;

/// 组装层适配器：把 L1 执行面（`CliCodeVerifier`）挂到晶体内核的 `NtCodeVerify`
/// trait 上（R-P79 同会话接线）。
///
/// ⛔ 为什么适配器住在 bin 而不是 L1 模块：层门禁止 L1 引用 L5
/// （`check-layer-deps.sh` 实测红：L1 不得 reference l5_cognition），
/// 而 bin 是组装层，不受层间方向约束。内核（L5）只认 trait，执行面（L1）
/// 只认编译器——两者在本文件相遇，这是唯一合法的接线点。
struct NtVerifierAdapter(CliCodeVerifier);

impl NtCodeVerify for NtVerifierAdapter {
    fn check(&self, lang: &str, code: &str) -> Result<(), String> {
        self.0.check(lang, code)
    }
}

impl NtHumanChannel for NtAutoApproveHuman {
    fn prompt(&self, _window: &str, demands: &[NtDemand]) -> Vec<NtHumanReply> {
        demands
            .iter()
            .map(|d| NtHumanReply {
                demand_id: Some(d.id.clone()),
                text: String::new(),
                approved: true,
            })
            .collect()
    }
}

fn main() {
    let argv: Vec<String> = std::env::args().collect();
    if argv.iter().any(|a| a == "--help" || a == "-h") {
        println!("{}", usage());
        std::process::exit(0);
    }
    let args = match parse_args(&argv) {
        Ok(a) => a,
        Err(e) => {
            eprintln!("{e}");
            std::process::exit(1);
        }
    };

    let mut core = match CrystalCore::load() {
        Ok(c) => {
            println!("已载入晶体记忆。");
            c
        }
        Err(_) => {
            println!("无晶体记忆文件，从空晶体启动。");
            CrystalCore::new("nt-smelter")
        }
    };

    let model_name = args
        .model
        .clone()
        .unwrap_or_else(|| FALLBACK_FREE_MODEL.to_string());
    let llm = NtModelCliAsk::new()
        .with_model(model_name.clone())
        .with_timeout(Duration::from_secs(args.timeout_secs));
    println!("大模型对话通道：{model_name}");
    if args.autopilot {
        // autopilot 声明（Phase 1）：只声明、不改变行为。今天默认就是自动批准跑，
        // 本 flag 的唯一作用是让账本记下"这次是声明过的无人值守"（报告＋Episode 标记）。
        println!("运行模式：autopilot（操作员显式声明无人值守；行为与默认一致，仅做标记）");
    }
    let human = NtAutoApproveHuman;
    let fetch = NtFileFetch::new();

    let mut smelter = NtSmelter::new(NtSmelterConfig {
        task: NtTaskLoopConfig {
            star_guidance: true,
            ..NtTaskLoopConfig::default()
        },
        max_rounds: args.max_rounds,
        batch_limit: args.batch,
        molt_floor: args.molt_floor,
        ..NtSmelterConfig::default()
    })
    .with_autopilot(args.autopilot);
    if args.verify {
        // P3 生产接线：注入白名单编译器校验器（只查语法/类型，不执行用户代码）。
        let v = std::sync::Arc::new(NtVerifierAdapter(CliCodeVerifier::new(VerifierConfig {
            timeout_secs: args.verify_timeout_secs,
            ..VerifierConfig::default()
        })));
        smelter = smelter.with_verifier(v);
        println!(
            "代码校验：开（白名单 rust/python，超时 {}s）",
            args.verify_timeout_secs
        );
    }

    let infinite = args.cycles == 0;
    let mut cycle_no = 0usize;
    // 尾态（loop 体必先赋值后 break；初始 None 在空循环理论可读，实际 loop 至少跑一轮）。
    // 初始赋值的 never-read 告警为编译器保守误报（与 loop 必执行一次的事实不一致），此处允许。
    #[allow(unused_assignments)]
    let mut tail: Option<(usize, usize)> = None;
    loop {
        cycle_no += 1;
        let r = smelter.run_once(&mut core, &fetch, &llm, &human);
        println!(
            "[轮{}] 拉取{} 处理{}(回流{}) 收敛{} 挂起{} 超轮{} ＋模式{} ＋矛盾{} 蜕皮{}({}) 新生{} 漂移{}({}) 回流+{}/待{} 漫游{} DPO对{}{}{}{}{}",
            r.cycle,
            r.fetched,
            r.processed,
            r.refluxed,
            r.converged,
            r.stalled,
            r.max_rounds_hit,
            r.added_patterns,
            r.added_contradictions,
            r.molt_candidates,
            if r.molt_top.is_empty() {
                "无"
            } else {
                r.molt_top.as_str()
            },
            r.newborn_admits,
            match r.quant_level {
                neotrix::l5_cognition::nt_crystal_core::nt_crystal_renew::QuantLevel::Q0 => "Q0静息",
                neotrix::l5_cognition::nt_crystal_core::nt_crystal_renew::QuantLevel::Q1 => "Q1微澜",
                neotrix::l5_cognition::nt_crystal_core::nt_crystal_renew::QuantLevel::Q2 => "Q2漂移",
                neotrix::l5_cognition::nt_crystal_core::nt_crystal_renew::QuantLevel::Q3 => "Q3显著",
                neotrix::l5_cognition::nt_crystal_core::nt_crystal_renew::QuantLevel::Q4 => "Q4剧变",
            },
            if r.drift_flipped { "翻转" } else { "稳" },
            r.reflux_queued,
            r.reflux_pending,
            r.roamed,
            r.dpo_pairs,
            if r.autopilot { " 自主" } else { "" },
            if r.dpo_pairs > 0 {
                format!("(同任{})", r.dpo_same_goal)
            } else {
                String::new()
            },
            if r.hollow_converged > 0 {
                format!(" 空心{}", r.hollow_converged)
            } else {
                String::new()
            },
            if r.idle { " 空转" } else { "" },
        );
        // 蜕皮执行（P1 缺口关闭）：--molt-apply 开时，把 dry-run 候选里
        // 最弱的前 molt_max 个真删。默认关（行为零变更）。
        // 批准语义 = 操作员显式传 flag（无人值守也必须显式开，不存在"默认删"）。
        // 删后落盘（persist 在后），删前打 dry-run 数以便审计。
        if args.molt_apply {
            use neotrix::l5_cognition::nt_crystal_core::nt_crystal_renew::{
                MoltApply, MoltScan,
            };
            let cands = MoltScan::scan(
                &core.experience.episodes,
                &core.knowledge.theories,
                args.molt_floor,
            );
            let n = cands.len().min(args.molt_max);
            let rep = MoltApply::apply(
                &mut core.experience.episodes,
                &mut core.knowledge.theories,
                &cands[..n],
            );
            println!(
                "蜕皮执行：候选{} 批准{} 删Episode{} 删Theory{} 未命中{}。",
                cands.len(),
                n,
                rep.removed_episodes,
                rep.removed_theories,
                rep.kept_candidates
            );
        }
        match NtInnerLoop::persist(&core) {
            Ok(()) => println!("晶体记忆已落盘。"),
            Err(e) => eprintln!("晶体记忆落盘失败：{e}"),
        }
        // DPO 增量落盘（E4-D）：本轮新增对 append 到 dpo_pairs.jsonl。
        // 幂等/去重由内核侧 `seen_dpo` 保证（跨轮不清零则重复写）；
        // 空轮 `append_jsonl` 直接返回 Ok(0)，此处不分支。
        // 路径与 crystal.json 同根（`crystal_root`），与 bin 的 HOME 隔离一致。
        if !r.dpo_samples.is_empty() {
            let rows: Vec<String> = r
                .dpo_samples
                .iter()
                .map(|(d, c, j, p)| NtTrainExport::dpo_row(d, c, j, p))
                .collect();
            match NtTrainExport::append_jsonl(
                &neotrix::l5_cognition::nt_crystal_core::crystal_root().join("dpo_pairs.jsonl"),
                &rows,
            ) {
                Ok(n) => println!("DPO 增量落盘：{n} 对。"),
                Err(e) => eprintln!("DPO 落盘失败：{e}"),
            }
        }
        tail = Some((r.stalled, r.max_rounds_hit));

        if r.idle && !infinite {
            println!("四源无新料，收口。");
            break;
        }
        if !infinite && cycle_no >= args.cycles {
            break;
        }
        if infinite && r.idle {
            std::thread::sleep(Duration::from_secs(args.interval_secs));
            continue;
        }
        if infinite || cycle_no < args.cycles {
            // 有限多轮之间也留节拍（给外部源落料时间；单轮 --cycles 1 不睡）。
            let more = if infinite { true } else { cycle_no + 1 <= args.cycles };
            if more && !(r.idle && !infinite) {
                std::thread::sleep(Duration::from_secs(args.interval_secs));
            }
        }
    }

    let (last_stalled, last_maxed) = tail.unwrap_or((0, 0));
    std::process::exit(if last_stalled > 0 || last_maxed > 0 {
        2
    } else {
        0
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn argv_of(items: &[&str]) -> Vec<String> {
        std::iter::once("nt-crystal-smelter")
            .chain(items.iter().copied())
            .map(|s| s.to_string())
            .collect()
    }

    #[test]
    fn test_parse_defaults() {
        // 环境变量会注入 model 默认值 ⇒ 只断言本层解析的字段，不碰 model。
        let a = parse_args(&argv_of(&[])).unwrap();
        assert_eq!(a.batch, 4);
        assert_eq!(a.cycles, 1);
        assert_eq!(a.max_rounds, 3);
    }

    #[test]
    fn test_parse_all_flags() {
        let a = parse_args(&argv_of(&[
            "--batch",
            "2",
            "--cycles",
            "5",
            "--interval-secs",
            "7",
            "--max-rounds",
            "4",
            "--molt-floor",
            "0.5",
            "--molt-apply",
            "--molt-max",
            "3",
        ]))
        .unwrap();
        assert_eq!(a.batch, 2);
        assert_eq!(a.cycles, 5);
        assert_eq!(a.interval_secs, 7);
        assert_eq!(a.max_rounds, 4);
        assert!((a.molt_floor - 0.5).abs() < f64::EPSILON);
        assert!(a.molt_apply);
        assert_eq!(a.molt_max, 3);
    }

    #[test]
    fn test_parse_molt_defaults_off() {
        // 默认关：不传 flag ⇒ 不删任何东西（行为零变更锁）。
        let a = parse_args(&argv_of(&[])).unwrap();
        assert!(!a.molt_apply);
        assert_eq!(a.molt_max, 8);
        // 越界钳制（双保险：bin 侧 1..=32，内核侧 32 硬顶）。
        let b = parse_args(&argv_of(&["--molt-max", "999"])).unwrap();
        assert_eq!(b.molt_max, 32);
    }

    #[test]
    fn test_parse_autopilot_defaults_off() {
        // 默认关：不传 flag ⇒ 非 autopilot（行为与今天逐字一致，区别仅无标记）。
        let a = parse_args(&argv_of(&[])).unwrap();
        assert!(!a.autopilot);
        let b = parse_args(&argv_of(&["--autopilot"])).unwrap();
        assert!(b.autopilot);
    }

    #[test]
    fn test_parse_rejects_unknown_and_bad_number() {
        assert!(parse_args(&argv_of(&["--nope"])).is_err());
        assert!(parse_args(&argv_of(&["--batch"])).is_err());
        assert!(parse_args(&argv_of(&["--batch", "x"])).is_err());
        assert!(parse_args(&argv_of(&["多余位置"])).is_err());
    }

    #[test]
    fn test_auto_approve_closes_all_demands() {
        let h = NtAutoApproveHuman;
        let ds = vec![
            NtDemand {
                id: "review-1".to_string(),
                kind: neotrix::l5_cognition::nt_crystal_core::NtDemandKind::ReviewFusion,
                text: "t".to_string(),
            },
            NtDemand {
                id: "retry-2".to_string(),
                kind: neotrix::l5_cognition::nt_crystal_core::NtDemandKind::RetryFailed,
                text: "t".to_string(),
            },
        ];
        let rs = h.prompt("w", &ds);
        assert_eq!(rs.len(), 2);
        assert!(rs.iter().all(|r| r.approved && r.text.is_empty()));
    }

    #[test]
    fn test_crawl_line_missing_file_yields_empty() {
        // 缺文件即跳过（不建假数据）：指一个必不存在的根。
        let root = std::path::PathBuf::from("/tmp/nt-smelter-no-such-dir-xyz");
        assert!(read_crawl_items(&root).is_empty());
        assert!(read_kb_jsonl_items(&root, "kb_pattern.jsonl", "kb_pattern").is_empty());
        assert!(read_pending_items(&root).is_empty());
    }

    #[test]
    fn test_crawl_id_row_level_unique() {
        // 回归：HF 桥逐行同 url，裸 url 哈希会把整库合并成 1 条（2026-10-14 实测 3 行只吃 1 行）。
        let a = crawl_id("hf-dataset://o/n", "甲内容足够长");
        let b = crawl_id("hf-dataset://o/n", "乙内容足够长");
        assert_ne!(a, b);
        assert_eq!(a, crawl_id("hf-dataset://o/n", "甲内容足够长"));
        // 空 url 回退正文哈希（与旧语义一致）。
        assert_eq!(crawl_id("", "甲内容足够长"), crawl_id("  ", "甲内容足够长"));
    }

    #[test]
    fn test_verifier_adapter_delegates_to_inner() {
        // 组装层最后一毫米：适配器必须把调用透传给内部校验器。
        // 若某天有人把 `self.0.check` 改成 `Ok(())`（恒过），本条变红 ——
        // 否则 --verify 开了也形同虚设（R-P79 导出≠接入的 bin 侧形态）。
        // 用白名单外语言：不依赖本机编译器，确定性 SKIP。
        let a = NtVerifierAdapter(CliCodeVerifier::new(VerifierConfig::default()));
        let r = NtCodeVerify::check(&a, "brainfuck", "+[->+]");
        assert!(r.is_err());
        let msg = r.unwrap_err();
        assert!(
            msg.contains("SKIP"),
            "白名单外必须 SKIP 语义，实际：{msg}"
        );
    }
}

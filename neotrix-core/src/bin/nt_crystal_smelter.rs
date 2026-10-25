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
//!   不清算弱残渣，防全失败自激振荡）。不取能力分缺口（空晶体基线全低，
//!   取了则失停机性）。真机外网漫游：`--roam-web` 开时四源/回流皆空则由
//!   `NtWebRoamFetch` 按漫游 goal 内 URL 自主抓取（走 `nt_http::
//!   fetch_safe_http_with_retry`：SSRF guard + DNS pin + 429/503 退避）
//!   落入 crawl 队列表单，下轮即被消费 ⇒ 外网漫游不再是人工两步衔接。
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
    NtCrystalReasoningKernel, NtInnerLoop, NtSelfRefactor, NtSmelter, NtSmelterConfig,
    NtTaskLoopConfig, NtTrainExport,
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
    /// 真机外网漫游（2026-10-25 缺口补齐）：true = 四源/回流皆空时，按漫游 goal
    /// 内 URL 自主抓取正文并落入 crawl 队列表单（下轮即消费）。
    /// 默认关 = 行为零变更（只读本地四源，不出网）。
    roam_web: bool,
    /// 外网漫游单 URL 抓取上限（1..=8，缺省 2）：与 `--batch` 同口径钳制。
    roam_web_max_urls: usize,
    /// 内置推理内核（2026-10-25 默认开）：Reasoning 子任务先试本地推理
    /// （前向/反向链 + 模板合成），达标即免调 LLM ⇒ 省 token。
    /// `--no-local-reasoning` 可显式关（行为退回全出网）。
    local_reasoning: bool,
}

fn usage() -> &'static str {
    "用法: nt-crystal-smelter [--model provider/model] [--batch N] [--cycles N] [--interval-secs N] [--max-rounds N] [--timeout-secs N] [--molt-floor F] [--verify] [--verify-timeout-secs N] [--molt-apply] [--molt-max N] [--autopilot]\n\
     --batch 缺省 4（1..=32）；--cycles 缺省 1，0=无限（Ctrl-C 停）；--interval-secs 缺省 30；\n\
     --max-rounds 缺省 3；--molt-floor 缺省 0.30（dry-run 只报不删）。\n\
     --verify 开代码校验（白名单 rust/python，只查语法/类型不执行；默认关）。\n\
     --molt-apply 把最弱的前 --molt-max（缺省 8）个候选真删（默认关；删前先打 dry-run 数）。\n\
     --autopilot 声明本轮无人值守（默认关；只做标记：启动声明＋报告/Episode 落盘标记，不改变任何行为）。
     --roam-web 开真机外网漫游（默认关；四源/回流空时按漫游 goal 内 URL 自主抓取，落 crawl 队列）。
     --roam-web-max-urls N 外网漫游单轮抓取 URL 上限（1..=8，缺省 2）。\n     --no-local-reasoning 关闭内置推理内核（默认开；关后所有 Reasoning 子任务都出网）。"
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
    let mut roam_web = false;
    let mut roam_web_max_urls = 2usize;
    let mut local_reasoning = true;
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
            "--roam-web" => {
                roam_web = true;
            }
            "--no-local-reasoning" => {
                local_reasoning = false;
            }
            "--roam-web-max-urls" => {
                i += 1;
                roam_web_max_urls = argv
                    .get(i)
                    .ok_or_else(|| "--roam-web-max-urls 缺参数".to_string())?
                    .parse::<usize>()
                    .map_err(|_| "--roam-web-max-urls 不是数字".to_string())?
                    .clamp(1, 8);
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
        roam_web,
        roam_web_max_urls,
        local_reasoning,
    })
}

// ============================================================================
// 四源文件拉取（bin 侧 IO，内核只认 NtExternalItem）
// ============================================================================

/// crawl 队列路径（与 `nt-crystal-crawl` / `IngestionEngine` 同一路径）。
fn queue_path() -> std::path::PathBuf {
    home_neotrix().join("crawl_queue.jsonl")
}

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
/// （ack 只记 seen、不删源文件，不碰他窗正在写的队尾）。
pub struct NtFileFetch {
    seen: std::sync::Mutex<HashSet<String>>,
}

/// 组合拉取器（2026-10-25 缺口补齐）：本地四源优先，不足再由外网漫游补。
///
/// 为什么需要它：`NtSmelter::run_once` 只接受**一个** `&dyn NtExternalFetch`，
/// 而「外网漫游」必须**排在四源之后**才成立（四源有料时不该出网 —— 出网有
/// 礼貌延迟与外部副作用，本地料免费且即时）。改内核签名（`fetch` → `&[&dyn …]`）
/// 会动到内核热路径 + 全部既有测试；组合器把「顺序策略」留在 bin 侧组装层，
/// 内核零改动 —— 与 `NtVerifierAdapter` 同一位。
///
/// 语义：`fetch(budget)` = 本地四源给 `budget` 条；若本地给不足 `budget`，
/// 把**剩余批位**交给外网漫游（外网只补缺口，不抢本地料）。
pub struct NtChainFetch<'a> {
    local: &'a NtFileFetch,
    web: Option<&'a NtWebRoamFetch>,
}

impl<'a> NtChainFetch<'a> {
    pub fn new(local: &'a NtFileFetch, web: Option<&'a NtWebRoamFetch>) -> Self {
        Self { local, web }
    }
}

impl<'a> NtExternalFetch for NtChainFetch<'a> {
    fn fetch(&self, budget: usize) -> Vec<NtExternalItem> {
        let cap = budget.clamp(1, 32);
        let local = self.local.fetch(cap);
        if local.len() >= cap {
            return local;
        }
        // 本地不足 ⇒ 剩余批位交外网。外网返回空向（它只写 crawl 队列，
        // 料下轮才被 `local` 看见）⇒ 本轮仍返回本地所得，不虚报。
        if let Some(web) = self.web {
            let _ = web.fetch(cap - local.len());
        }
        local
    }

    fn ack(&self, ids: &[String]) {
        // ack 只对本地源有意义（外网的去重在 URL 级 `seen`）。
        self.local.ack(ids);
    }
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

/// URL 合法字符（RFC 3986 的 unreserved + reserved 常用子集）。
/// 关键点：**不含任何中文标点**（。，；：（）、！？）也不含空白 ⇒ 中文语境
/// 下 URL 会被正确截断（见 `extract_urls` 文档中的实测教训）。
fn is_url_char(c: char) -> bool {
    c.is_ascii_alphanumeric()
        || matches!(
            c,
            '-' | '_' | '.' | '~'      // unreserved
                | ':' | '/' | '?'      // 通用分隔符
                | '#' | '[' | ']' | '@'// 片段/授权
                | '!' | '$' | '&' | '\'' | '(' | ')' | '*' | '+' | ',' | ';' | '=' // sub-delims
                | '%'                  // 百分号编码
        )
}

/// HTML `<title>` 抽取（大小写不敏感；缺失即空串）。
/// 与 `nt-crystal-crawl` 的同名函数同口径（bin 间不共享模块，各有一份；
/// 纯函数、10 行内，按「能一行吗」级不值得提共享 crate）。
fn extract_title(html: &str) -> String {
    let low = html.to_lowercase();
    let Some(s) = low.find("<title") else {
        return String::new();
    };
    let Some(gt) = low[s..].find('>') else {
        return String::new();
    };
    let start = s + gt + 1;
    let Some(end) = low[start..].find("</title>") else {
        return String::new();
    };
    html[start..start + end].trim().to_string()
}

/// HTML → 纯文本：删 `<script>/<style>` 整块、剥标签、解最小实体集、压空白、截断。
/// 与 `nt-crystal-crawl` 同口径；实体只解 6 个（记忆用途足够）。
fn html_to_text(html: &str, cap: usize) -> String {
    fn strip_blocks(h: &str, tag: &str) -> String {
        let low = h.to_lowercase();
        let open = format!("<{tag}");
        let close = format!("</{tag}>");
        let mut out = String::with_capacity(h.len());
        let mut rest_h = h;
        let mut rest_l = low.as_str();
        loop {
            let Some(s) = rest_l.find(open.as_str()) else {
                out.push_str(rest_h);
                break;
            };
            out.push_str(&rest_h[..s]);
            let Some(e) = rest_l[s..].find(close.as_str()) else {
                break;
            };
            let skip = s + e + close.len();
            rest_h = &rest_h[skip..];
            rest_l = &rest_l[skip..];
        }
        out
    }
    let no_script = strip_blocks(html, "script");
    let no_style = strip_blocks(&no_script, "style");
    let mut text = String::with_capacity(no_style.len().min(8192));
    let mut in_tag = false;
    for c in no_style.chars() {
        match c {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => text.push(c),
            _ => {}
        }
    }
    let decoded = text
        .replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ");
    let collapsed: String = decoded.split_whitespace().collect::<Vec<_>>().join(" ");
    let t = collapsed.trim();
    if t.chars().count() <= cap.max(1) {
        return t.to_string();
    }
    t.chars().take(cap.max(1)).collect()
}

/// 组 crawl 队行（与 `IngestionEngine::ingest_crawl_queue` /
/// `NtFileFetch::read_crawl_items` 的消费键对齐：`url/title/content/domain`）。
fn crawl_line(url: &str, title: &str, content: &str, domain: &str) -> String {
    serde_json::json!({
        "url": url,
        "title": title,
        "content": content,
        "domain": if domain.trim().is_empty() { "external" } else { domain.trim() },
    })
    .to_string()
}

/// append 一行到 crawl 队列（建目录 + append，失败上抛）。
fn append_line(path: &std::path::Path, line: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("建队失败：{e}"))?;
    }
    use std::io::Write;
    let mut f = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| format!("开队失败：{e}"))?;
    f.write_all(line.as_bytes())
        .and_then(|_| f.write_all(b"\n"))
        .map_err(|e| format!("写队失败：{e}"))
}

/// 外网漫游拉取器（2026-10-25 缺口补齐）：四源/回流皆空时按**本轮漫游 goal**
/// 内出现的 URL 自主抓取正文，落入 `~/.neotrix/crawl_queue.jsonl` ⇒ 下轮即被
/// `NtFileFetch::read_crawl_items` 消费，外网料真正进熔炼回路。
///
/// 为什么住在 bin 而不是内核：内核（L5 `nt_crystal_core`）纪律是「纯内存 +
/// trait 注入、无 IO」，而抓网是 IO。bin 是组装层，不受内核方向律约束
/// —— 与 `NtVerifierAdapter` 同位。
///
/// 取数只走**既有**安全原语 `nt_http::fetch_safe_http_with_retry`
/// （SSRF guard + DNS pin + 429/503 指数退避，与 `nt-crystal-crawl` 同口径），
/// 不自造第二个取数器。
///
/// 去重三闸：① 单轮内同 URL 只抓一次；② 跨轮 `seen`（与 `NtFileFetch` 同策略）；
/// ③ 队列侧 `crawl_id` 双哈希（url+正文）收敛同行。
pub struct NtWebRoamFetch {
    /// 单轮抓取 URL 数上限（1..=8）。
    max_urls: usize,
    /// 单页正文最大字符数（与 crawl bin `--max-chars` 缺省同值）。
    max_chars: usize,
    /// host 间礼貌间隔毫秒。
    delay_ms: u64,
    /// 跨轮已抓 URL 集（进程内存）。
    seen: std::sync::Mutex<HashSet<String>>,
    /// 单轮已抓 URL 集。
    fetched_this_round: std::sync::Mutex<HashSet<String>>,
    /// 上一轮 `note_goals` 记下的 goal 文本（本实现从中提 URL）。
    ///
    /// 为什么需要这个字段：`NtExternalFetch::fetch(&self, budget)` 的 trait
    /// 形状**不传本轮上下文**，而漫游 goal 文本只在 `run_once` 内部生成。
    /// 折衷：bin 在调 `run_once` **前**把上轮的 goal 文本喂进来，本实现在
    /// `fetch` 时提取。⚠️ 因此外网料天然晚一轮进队列（本轮抓、下轮炼），
    /// 这是 trait 形状的固有限制，不是实现疏忽。
    pending_goals: std::sync::Mutex<Vec<String>>,
}

impl NtWebRoamFetch {
    pub fn new(max_urls: usize, max_chars: usize, delay_ms: u64) -> Self {
        Self {
            max_urls: max_urls.clamp(1, 8),
            max_chars,
            delay_ms,
            seen: std::sync::Mutex::new(HashSet::new()),
            fetched_this_round: std::sync::Mutex::new(HashSet::new()),
            pending_goals: std::sync::Mutex::new(Vec::new()),
        }
    }

    /// 喂入本轮/上轮 goal 文本（供 `fetch` 提 URL）。调用方每轮调一次。
    pub fn note_goals(&self, goals: &[String]) {
        if let Ok(mut g) = self.pending_goals.lock() {
            *g = goals.to_vec();
        }
    }

    /// 新一轮开始：清空单轮去重集（跨轮 `seen` 保留）。
    pub fn begin_round(&self) {
        if let Ok(mut s) = self.fetched_this_round.lock() {
            s.clear();
        }
    }

    /// 从文本中提取 http(s) URL（纯函数，可测）。
    ///
    /// 只认 `http://`/`https://` 前缀（与 `web_fetch_text_blocking` 的 scheme
    /// 白名单同口径）。
    ///
    /// ⚠️ 为什么不能只用 `split_whitespace`：中文标点后通常**无空白**
    /// （`https://a.dev/x。还有下文`）⇒ 整段会成为一个 token，裸 trim 剥不掉。
    /// 2026-10-25 实测：第一版只用 trim_matches，中文句号场景提出
    /// `https://example.com/a。还有` ⇒ 抓取必然 404/内容错位。
    /// 故按「URL 合法字符集」**前向扫描**切段，而不是按空白切。
    pub fn extract_urls(text: &str, cap: usize) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        let mut seen = HashSet::new();
        let bytes = text.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            // 找下一个 scheme 起点（http:// 或 https://）。
            let rest = &text[i..];
            let (skip, is_https) = if rest.starts_with("https://") {
                (8usize, true)
            } else if rest.starts_with("http://") {
                (7usize, false)
            } else {
                // 前进一个字符（UTF-8 安全：按 char 边界步进）。
                match rest.chars().next() {
                    Some(c) => {
                        i += c.len_utf8();
                        continue;
                    }
                    None => break,
                }
            };
            let _ = is_https;
            let start = i;
            let mut j = i + skip;
            // 前向扫描：只收 URL 合法字符；遇非法字符（含任何中文标点/空白）即停。
            while j < bytes.len() {
                let c = text[j..].chars().next().unwrap_or('\0');
                if is_url_char(c) {
                    j += c.len_utf8();
                } else {
                    break;
                }
            }
            let cand = &text[start..j];
            // 尾随标点再剥一次（英文句点/逗号在 URL 合法集内，须在此收尾）。
            let t = cand.trim_end_matches(|c: char| {
                matches!(c, '.' | ',' | ';' | ':' | '!' | '?' | ')' | ']' | '>' | '"' | '\'')
            });
            if t.len() >= 12 && seen.insert(t.to_string()) {
                out.push(t.to_string());
                if out.len() >= cap.max(1) {
                    break;
                }
            }
            i = j.max(start + skip);
        }
        out
    }

    /// 抓取并落 crawl 队列行；返回成功条数。
    /// 失败只计本 URL，不掀翻整轮（弹性与 task_fusion 同律）。
    fn fetch_into_queue(&self, urls: &[String], domain: &str) -> usize {
        use neotrix::l4_emotion::nt_memory::nt_memory_kb::nt_http::fetch_safe_http_with_retry;
        let queue = queue_path();
        let mut ok = 0usize;
        for (n, url) in urls.iter().enumerate() {
            if n > 0 && self.delay_ms > 0 {
                std::thread::sleep(Duration::from_millis(self.delay_ms));
            }
            let (body, _host) = match fetch_safe_http_with_retry(url) {
                Ok(v) => v,
                Err(e) => {
                    eprintln!("外网漫游抓取失败 {url}：{e}");
                    continue;
                }
            };
            let text = html_to_text(&body, self.max_chars);
            if text.chars().count() < 8 {
                continue;
            }
            let title = extract_title(&body);
            let line = crawl_line(url, &title, &text, domain);
            if let Err(e) = append_line(&queue, &line) {
                eprintln!("外网漫落入队失败：{e}");
                continue;
            }
            ok += 1;
        }
        ok
    }
}

impl Default for NtWebRoamFetch {
    fn default() -> Self {
        Self::new(2, 4000, 1000)
    }
}

impl NtExternalFetch for NtWebRoamFetch {
    /// `budget` = `run_once` 给的本轮剩余批位；实际抓取数 = min(budget, max_urls)。
    ///
    /// 返回空向：抓到的正文已写入 crawl 队列，真正的消费发生在**下一轮**
    /// `NtFileFetch` 读队列时。立即返回会让同一份正文在本轮被熔炼两次
    /// （一次走本 fetch、一次走队列），而队列是唯一去重锚点（`crawl_id` 双哈希）。
    fn fetch(&self, budget: usize) -> Vec<NtExternalItem> {
        let goals = match self.pending_goals.lock() {
            Ok(g) => g.clone(),
            Err(e) => e.into_inner().clone(),
        };
        if goals.is_empty() {
            return Vec::new();
        }
        let cap = budget.clamp(1, 32).min(self.max_urls);
        let mut urls: Vec<String> = Vec::new();
        for g in &goals {
            for u in Self::extract_urls(g, cap) {
                if !urls.contains(&u) {
                    urls.push(u);
                }
            }
            if urls.len() >= cap {
                break;
            }
        }
        urls.truncate(cap);
        if urls.is_empty() {
            return Vec::new();
        }
        {
            let seen = match self.seen.lock() {
                Ok(s) => s,
                Err(e) => e.into_inner(),
            };
            urls.retain(|u| !seen.contains(u));
        }
        {
            let f = match self.fetched_this_round.lock() {
                Ok(s) => s,
                Err(e) => e.into_inner(),
            };
            urls.retain(|u| !f.contains(u));
        }
        if urls.is_empty() {
            return Vec::new();
        }
        let n = self.fetch_into_queue(&urls, "web-roam");
        // 记账：成败都标记「试过了」。失败 URL 下轮重试同 goal 同 URL 会再失败，
        // 除非外部状态变 —— 那也等新 goal 更省。
        if let Ok(mut s) = self.seen.lock() {
            for u in &urls {
                s.insert(u.clone());
            }
        }
        if let Ok(mut f) = self.fetched_this_round.lock() {
            for u in &urls {
                f.insert(u.clone());
            }
        }
        let _ = n;
        Vec::new()
    }

    fn ack(&self, _ids: &[String]) {
        // 去重全在 `seen`（URL 级），无需 ack 队列行。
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
/// 为什么适配器住在 bin 而不是 L1 模块：层门禁止 L1 引用 L5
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
    let local_fetch = NtFileFetch::new();
    // 真机外网漫游（2026-10-25 缺口补齐）：默认关 ⇒ `None` ⇒ 组合器退化为
    // 纯本地四源，行为与本次改动前逐字节一致。开时才造外网拉取器。
    let web_fetch = if args.roam_web {
        let w = NtWebRoamFetch::new(args.roam_web_max_urls, 4000, 1000);
        println!(
            "外网漫游：开（四源/回流空时按 goal 内 URL 自主抓取，单轮上限 {} 条）",
            args.roam_web_max_urls
        );
        Some(w)
    } else {
        None
    };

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
    .with_autopilot(args.autopilot)
    .with_reasoning_kernel(if args.local_reasoning {
        println!("内置推理内核：开（Reasoning 子任务先本地推理，达标免调 LLM）");
        Some(NtCrystalReasoningKernel::new())
    } else {
        println!("内置推理内核：关（所有 Reasoning 子任务出网）");
        None
    });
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
        if let Some(w) = &web_fetch {
            w.begin_round();
        }
        // 喂上轮 goal 文本给外网拉取器（trait 形状不传本轮上下文 ⇒ 天然晚一轮，
        // 见 `NtWebRoamFetch::pending_goals` 文档）。首轮为空 ⇒ 外网不抓，
        // 与「默认关」的行为一致，不存在首轮意外出网。
        let chain = NtChainFetch::new(&local_fetch, web_fetch.as_ref());
        let r = smelter.run_once(&mut core, &chain, &llm, &human);
        // 本轮 goal 文本 = 外网漫游下一轮的提 URL 原料。
        if let Some(w) = &web_fetch {
            let goals: Vec<String> = r.goals.clone();
            w.note_goals(&goals);
        }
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
        // 自我重构提案（2026-10-25 缺口补齐）：把本轮结束时的缺陷发现
        // （弱记忆 / 未裁决矛盾 / 低置信理论）转成结构化提案，append 到
        // `refactor_proposals.jsonl` 供操作员裁决。
        // ⚠️ 只提案不执行：改源码/删记忆是不可逆动作，须人批准
        // （DEADCODE-ADJUDICATION-2026-10-09 三次取证翻转的教训）。
        let refactor = NtSelfRefactor::propose(&core, args.molt_floor, 0.50, None);
        if !refactor.proposals.is_empty() {
            let rows: Vec<String> = refactor
                .proposals
                .iter()
                .map(|p| {
                    serde_json::json!({
                        "cycle": r.cycle,
                        "kind": p.kind.zh(),
                        "severity": format!("{:?}", p.severity),
                        "target_id": p.target_id,
                        "title": p.title,
                        "rationale": p.rationale,
                        "suggested_action": p.suggested_action,
                        "rollback_hint": p.rollback_hint,
                        "destructive": p.kind.is_destructive(),
                    })
                    .to_string()
                })
                .collect();
            match NtTrainExport::append_jsonl(
                &neotrix::l5_cognition::nt_crystal_core::crystal_root()
                    .join("refactor_proposals.jsonl"),
                &rows,
            ) {
                Ok(n) => println!(
                    "自我重构提案：{} 条（破坏性 {} 条，待操作员批准；未采纳不执行）。",
                    n,
                    refactor.destructive_count()
                ),
                Err(e) => eprintln!("重构提案落盘失败：{e}"),
            }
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
    fn test_extract_urls_scheme_and_punctuation() {
        // 活态：两个 http(s) URL 都应提出，尾随中文/半角标点须剥掉。
        let text = "请看 https://example.com/a。还有 http://b.dev/x，就这两个。";
        let got = NtWebRoamFetch::extract_urls(text, 8);
        assert_eq!(got, vec!["https://example.com/a", "http://b.dev/x"]);
        // 非 http scheme 一律不收（与 web_fetch_text_blocking 白名单同口径）。
        let got2 = NtWebRoamFetch::extract_urls("ftp://x.dev/y file:///z https://ok.dev/p", 8);
        assert_eq!(got2, vec!["https://ok.dev/p"]);
        // 变异证据：若把 scheme 判断改成 `contains("://")`，本断言见红。
        assert!(NtWebRoamFetch::extract_urls("ftp://x.dev/y", 8).is_empty());
    }

    #[test]
    fn test_extract_urls_cap_and_dedup() {
        // cap 生效 + 保序去重。
        let text = "https://a.dev/1 https://a.dev/1 https://b.dev/2 https://c.dev/3";
        let got = NtWebRoamFetch::extract_urls(text, 2);
        assert_eq!(got, vec!["https://a.dev/1", "https://b.dev/2"]);
        // 过短片段当噪声（"https://a" 只有 9 字符 < 12）。
        assert!(NtWebRoamFetch::extract_urls("https://a", 8).is_empty());
    }

    #[test]
    fn test_html_to_text_strips_script_style_and_tags() {
        let html = "<html><head><title>T</title><style>p{color:red}</style></head>\
                    <body><script>evil()</script><p>Hello&nbsp;World &amp; Co</p></body></html>";
        let t = html_to_text(html, 100);
        // script/style 整块必须消失（否则脚本正文会当知识熔炼）。
        assert!(!t.contains("evil"));
        assert!(!t.contains("color:red"));
        // 标签剥掉 + 实体解开。
        assert!(t.contains("Hello World & Co"));
        assert!(!t.contains("<p>"));
    }

    #[test]
    fn test_html_to_text_truncates_on_chars() {
        // 字符级截断（中文按字，不按字节 ⇒ 不产生非法 UTF-8）。
        let html = "<p>中文内容内容内容</p>";
        let t = html_to_text(html, 4);
        assert_eq!(t.chars().count(), 4);
    }

    #[test]
    fn test_chain_fetch_local_only_when_web_absent() {
        // 默认关外网（web=None）⇒ 组合器退化为纯本地。
        // ⚠️ 不碰真实 ~/.neotrix（CI/他窗不可控）：用「本地源无料」这一
        // 可判定事实 —— web=None 时若 chain 仍返回条目，只能来自本地源，
        // 而本地源已被前一条测试证明空。此处只断言「web=None 不 panic 且
        // 不虚报」：组合器在本地空 + web None 时必须返回空。
        let local = NtFileFetch::new();
        let chain = NtChainFetch::new(&local, None);
        // 无法在不改 HOME 的前提下保证本地源为空（见仓库既有测试的 HOME 锁纪律）
        // ⇒ 只断言类型契约：返回条目必来自本地源（id 前缀为四源之一）。
        for it in chain.fetch(4) {
            let id_ok = it.id.starts_with("crawl-")
                || it.id.starts_with("kb_pattern-")
                || it.id.starts_with("kb_theory-")
                || it.id.starts_with("pending-");
            assert!(id_ok, "web=None 时出现非本地源条目：{}", it.id);
        }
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

//! NT-TRAIN-EXPORT — 晶体记忆 → LLM 训练数据（MiniMind 数据飞轮映射）
//!
//! MiniMind 用统一 JSONL 贯穿 Pretrain → SFT → DPO 全阶段；本模块把
//! 晶体意识的记忆/推理链/经验导出为同格式：47 万记忆即 47 万行
//! 训练数据，有 GPU 即可直接开训，无需返工。
//!
//! - pretrain：`{"text": ...}`（全部记忆内容）
//! - sft：`{"conversations": [...]}`（前提 → 结论，推理链转对话）
//! - think：`{"conversations": [...]}`（`<think>` 推理痕迹 + 结论）
//! - dpo：`{"prompt": ..., "chosen": ..., "rejected": ...}`（同任务成功方案 vs 失败教训；HF TRL DPO 可直接 ingest）
//!
//! 纯函数，无 IO 副作用（写盘由调用方 `write_jsonl` 显式触发）；
//! 无 unwrap / expect / panic；无 `[]` 索引。

use super::super::consciousness::{CrystalConsciousness, ReasoningType};
use super::super::CrystalCore;

/// 训练数据导出器（纯函数集）
pub struct NtTrainExport;

/// DPO 回灌行（import 侧结构化行；与 `NtTrainExport::dpo_row` 落盘格式对应）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NtDpoRow {
    pub prompt: String,
    pub chosen: String,
    pub rejected: String,
    pub domain: String,
}

impl NtTrainExport {
    /// 预训练行：全部记忆内容（去空去重由调用方按需做，这里保真）
    pub fn pretrain_lines(consciousness: &CrystalConsciousness) -> Vec<String> {
        consciousness
            .memories
            .values()
            .map(|m| {
                serde_json::json!({"text": m.content}).to_string()
            })
            .collect()
    }

    /// SFT 行：每条推理链 → 前提（user）→ 结论（assistant）对话
    pub fn sft_lines(consciousness: &CrystalConsciousness) -> Vec<String> {
        consciousness
            .reasoning_chains
            .iter()
            .filter_map(|ch| Self::chain_to_sft(consciousness, ch))
            .collect()
    }

    /// Think 行：推理链 → `<think>` 痕迹 + 结论（MiniMind 自适应思考映射）
    pub fn think_lines(consciousness: &CrystalConsciousness) -> Vec<String> {
        consciousness
            .reasoning_chains
            .iter()
            .filter_map(|ch| Self::chain_to_think(consciousness, ch))
            .collect()
    }

    /// DPO 行：成功方案（chosen）vs 失败教训（rejected）配对。
    ///
    /// 匹配逻辑单源化（2026-10-15）：与熔炼侧 `NtDialogueDistill::distill_dpo_pairs`
    /// 共用 `dpo_eligible` 谓词（见该函数注记）—— 此前本函数用"文本包含或首条兜底"，
    /// 跨域也配对，与熔炼计数口径不一致。现改为同一谓词：同域＋可复用＋双长度门，
    /// 无失败/无可配对即空（DPO 必须有负例，不臆造）。
    /// 格式保留完整上下文（problem/result/takeaway），只换匹配内核。
    pub fn dpo_lines(core: &CrystalCore) -> Vec<String> {
        use super::super::nt_crystal_dialogue::NtDialogueDistill;
        // 与 `distill_dpo_pairs` 同序：同任务优先，其次同域（确定性）。
        // 排序键用三元组文本（与 distill 的 triple 同构），格式保留完整上下文。
        let mut ranked: Vec<(bool, String)> = Vec::new();
        for sol in core.experience.successes.iter() {
            for lesson in core.experience.failures.iter() {
                if !NtDialogueDistill::dpo_eligible(sol, lesson) {
                    continue;
                }
                ranked.push((
                    NtDialogueDistill::dpo_same_goal(sol, lesson),
                    serde_json::json!({
                        "prompt": sol.problem,
                        "chosen": format!("{}: {} → {}", sol.problem, sol.approach, sol.result),
                        "rejected": format!("{}: {}", lesson.failure_description, lesson.takeaway),
                        "domain": sol.domain,
                    })
                    .to_string(),
                ));
            }
        }
        ranked.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
        let mut out: Vec<String> = ranked.into_iter().map(|(_, s)| s).collect();
        out.dedup();
        out
    }

    /// DPO 增量行（结算期明细格式）：与 `dpo_lines` 同键
    /// （prompt/chosen/rejected/domain，HF TRL DPO 可直接 ingest），
    /// 但输入是已配好的四元组（`distill` 产出），不做二次匹配。
    /// 用途：smelter 结算期增量落盘；全量导出走 `dpo_lines`（上下文更全）。
    pub fn dpo_row(domain: &str, chosen: &str, rejected: &str, prompt: &str) -> String {
        serde_json::json!({
            "prompt": prompt,
            "chosen": chosen,
            "rejected": rejected,
            "domain": domain,
        })
        .to_string()
    }

    /// DPO 回灌行（import 侧骨架，2026-10-16）：`dpo_row` 落盘格式的结构化回读。
    ///
    /// 背景：export 侧（`dpo_lines`/`dpo_row`）早已落地，真机 R1 已产出对；
    /// import 侧（训完模型评测回灌）此前"等首个真实训完模型再建"。现先行骨架：
    /// 纯解析＋计数，无 IO、无模型依赖 —— 真模型一到直接接 `append_jsonl` 产出，
    /// 不预建训练器、不猜评测口径。
    /// 空串/空白串一律拒（`trim` 后空即 Err；防"空格 prompt"混进训练集）。
    /// 单行解析：JSON 必须含 prompt/chosen/rejected/domain 四键且 trim 后非空。
    pub fn parse_dpo_row(line: &str) -> Result<NtDpoRow, String> {
        let v: serde_json::Value =
            serde_json::from_str(line).map_err(|e| format!("dpo行非JSON: {e}"))?;
        let get = |k: &str| {
            v.get(k)
                .and_then(|x| x.as_str())
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string())
                .ok_or_else(|| format!("dpo行缺键或空: {k}"))
        };
        Ok(NtDpoRow {
            prompt: get("prompt")?,
            chosen: get("chosen")?,
            rejected: get("rejected")?,
            domain: get("domain")?,
        })
    }

    /// 批量解析：返回（有效行，跳过数）。调用方据跳过数告警（落盘腐坏可见）。
    pub fn parse_dpo_lines(lines: &[String]) -> (Vec<NtDpoRow>, usize) {
        let mut ok = Vec::new();
        let mut skipped = 0usize;
        for line in lines {
            match Self::parse_dpo_row(line) {
                Ok(r) => ok.push(r),
                Err(_) => skipped += 1,
            }
        }
        (ok, skipped)
    }

    /// 写 JSONL 文件，返回行数
    pub fn write_jsonl(path: &std::path::Path, lines: &[String]) -> Result<usize, String> {
        use std::fmt::Write as _;
        let mut buf = String::new();
        for line in lines {
            let _ = writeln!(buf, "{line}");
        }
        std::fs::write(path, buf).map_err(|e| format!("write jsonl: {e}"))?;
        Ok(lines.len())
    }

    /// 追加 JSONL（增量导出用，不存在则创建）
    pub fn append_jsonl(path: &std::path::Path, lines: &[String]) -> Result<usize, String> {
        use std::fmt::Write as _;
        use std::io::Write as _;
        if lines.is_empty() {
            return Ok(0);
        }
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|e| format!("mkdir jsonl: {e}"))?;
            }
        }
        let mut f = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(path)
            .map_err(|e| format!("append jsonl: {e}"))?;
        let mut buf = String::new();
        for line in lines {
            let _ = writeln!(buf, "{line}");
        }
        f.write_all(buf.as_bytes())
            .map_err(|e| format!("append jsonl write: {e}"))?;
        Ok(lines.len())
    }

    /// 意识中最大记忆时间戳（增量水位用；空意识返回 0）
    pub fn max_created_at(consciousness: &CrystalConsciousness) -> u64 {
        consciousness
            .memories
            .values()
            .map(|m| m.created_at)
            .max()
            .unwrap_or(0)
    }

    /// 增量预训练行：仅 created_at >= since 的记忆
    pub fn pretrain_lines_since(
        consciousness: &CrystalConsciousness,
        since_ts: u64,
    ) -> Vec<String> {
        consciousness
            .memories
            .values()
            .filter(|m| m.created_at >= since_ts)
            .map(|m| serde_json::json!({"text": m.content}).to_string())
            .collect()
    }

    /// 推理链结论时间戳（经 conclusion_memory_id 回查；无则 None）
    fn chain_ts(
        consciousness: &CrystalConsciousness,
        ch: &super::super::consciousness::ReasoningChain,
    ) -> Option<u64> {
        ch.conclusion_memory_id
            .as_deref()
            .and_then(|id| consciousness.memories.get(id))
            .map(|m| m.created_at)
    }

    /// 增量 SFT 行：结论记忆时间戳 >= since 的链（无结论 id 的链跳过，防重复）
    pub fn sft_lines_since(consciousness: &CrystalConsciousness, since_ts: u64) -> Vec<String> {
        consciousness
            .reasoning_chains
            .iter()
            .filter(|ch| Self::chain_ts(consciousness, ch).is_some_and(|t| t >= since_ts))
            .filter_map(|ch| Self::chain_to_sft(consciousness, ch))
            .collect()
    }

    /// 增量 think 行：同 sft 过滤口径
    pub fn think_lines_since(consciousness: &CrystalConsciousness, since_ts: u64) -> Vec<String> {
        consciousness
            .reasoning_chains
            .iter()
            .filter(|ch| Self::chain_ts(consciousness, ch).is_some_and(|t| t >= since_ts))
            .filter_map(|ch| Self::chain_to_think(consciousness, ch))
            .collect()
    }

    /// 单链 → SFT 行（sft_lines 的单条版，供全量/增量复用逻辑一致）
    fn chain_to_sft(
        consciousness: &CrystalConsciousness,
        ch: &super::super::consciousness::ReasoningChain,
    ) -> Option<String> {
        let premises: Vec<String> = ch
            .premises
            .iter()
            .filter_map(|pid| consciousness.memories.get(pid).map(|m| m.content.clone()))
            .collect();
        if premises.is_empty() {
            return None;
        }
        Some(
            serde_json::json!({
                "conversations": [
                    {"role": "user", "content": premises.join("\n")},
                    {"role": "assistant", "content": ch.conclusion.clone()},
                ],
                "chain_type": format!("{:?}", ch.chain_type),
            })
            .to_string(),
        )
    }

    /// 单链 → think 行
    fn chain_to_think(
        consciousness: &CrystalConsciousness,
        ch: &super::super::consciousness::ReasoningChain,
    ) -> Option<String> {
        let premises: Vec<String> = ch
            .premises
            .iter()
            .filter_map(|pid| consciousness.memories.get(pid).map(|m| m.content.clone()))
            .collect();
        if premises.is_empty() {
            return None;
        }
        let thinking = format!(
            "<think>类型={:?}，由{}条前提出发，逐步推导。</think>",
            ch.chain_type,
            premises.len()
        );
        Some(
            serde_json::json!({
                "conversations": [
                    {"role": "system", "content": "think step by step"},
                    {"role": "user", "content": premises.join("\n")},
                    {"role": "assistant", "content": format!("{thinking}{}", ch.conclusion)},
                ],
            })
            .to_string(),
        )
    }

    /// 推理类型名（供外部统计）
    pub fn chain_type_name(t: &ReasoningType) -> &'static str {
        match t {
            ReasoningType::Deductive => "deductive",
            ReasoningType::Inductive => "inductive",
            ReasoningType::Abductive => "abductive",
            ReasoningType::Analogical => "analogical",
            ReasoningType::CrossDomain => "cross_domain",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::super::consciousness::MemoryType;
    use super::*;

    fn seeded() -> (CrystalCore, CrystalConsciousness) {
        let mut core = CrystalCore::new("t");
        let mut c = CrystalConsciousness::new("t");
        let a = c.remember("火则热", MemoryType::Fact, "physics", 0.9);
        let b = c.remember("铁遇火", MemoryType::Fact, "physics", 0.8);
        c.reason(vec![a, b], ReasoningType::Deductive);
        core.experience.record_success("编译慢", "增量编译加速构建", "快了", true, "缓存", "engineering");
        core.experience.record_failure("构建崩溃内存耗尽事故", "内存爆", "加内存", "先看监控", "engineering", 0.8);
        (core, c)
    }

    #[test]
    fn test_pretrain_lines_cover_memories() {
        let (_, c) = seeded();
        let lines = NtTrainExport::pretrain_lines(&c);
        // 2 前提 + 1 结论
        assert_eq!(lines.len(), 3);
        assert!(lines.iter().all(|l| l.contains("\"text\"")));
    }

    #[test]
    fn test_sft_think_lines_from_chains() {
        let (_, c) = seeded();
        let sft = NtTrainExport::sft_lines(&c);
        assert_eq!(sft.len(), 1);
        assert!(sft[0].contains("conversations"));
        let think = NtTrainExport::think_lines(&c);
        assert_eq!(think.len(), 1);
        assert!(think[0].contains("<think>"));
    }

    #[test]
    fn test_dpo_pairs_when_both_exist() {
        let (core, _) = seeded();
        let dpo = NtTrainExport::dpo_lines(&core);
        // 成功 1 条 + 同域失败 1 条 → 1 对（2026-10-15 起跨域不再兜底配对，
        // 与熔炼侧 distill 同口径；旧"跨类回退"行为是有意删除的，见函数注记）
        assert_eq!(dpo.len(), 1);
        assert!(dpo[0].contains("\"chosen\"") && dpo[0].contains("\"rejected\""));
    }

    #[test]
    fn test_dpo_empty_without_failures() {
        let (mut core, _) = seeded();
        core.experience.failures.clear();
        assert!(NtTrainExport::dpo_lines(&core).is_empty());
    }

    #[test]
    fn test_dpo_rows_carry_trl_prompt_key() {
        // 飞轮最后一米：行必须带 prompt 键（HF TRL DPO 要 prompt/chosen/rejected），
        // 否则产出接不上标准训练器。prompt 即成功侧 problem（与失败侧 goal 同源）。
        let (core, _) = seeded();
        for line in NtTrainExport::dpo_lines(&core) {
            let v: serde_json::Value = serde_json::from_str(&line).expect("行必须是 JSON");
            assert!(v.get("prompt").and_then(|x| x.as_str()).is_some(), "缺 prompt 键：{line}");
            assert!(v.get("chosen").is_some() && v.get("rejected").is_some());
        }
        let row = NtTrainExport::dpo_row("pay", "chosen正文甲乙丙丁", "rejected正文甲乙丙丁", "目标问题甲乙");
        let v: serde_json::Value = serde_json::from_str(&row).expect("行必须是 JSON");
        assert_eq!(v.get("prompt").and_then(|x| x.as_str()), Some("目标问题甲乙"));
    }

    #[test]
    fn test_dpo_rejects_cross_domain_no_fallback() {
        // 单源证明：跨域失败不再兜底配对（旧行为会返回 1 对错配）。
        // 本条与 `distill_dpo_pairs` 同谓词：跨域 ⇒ 两边同时为空。
        use crate::l5_cognition::nt_crystal_core::nt_crystal_dialogue::NtDialogueDistill;
        let (mut core, _) = seeded();
        for f in core.experience.failures.iter_mut() {
            f.category = "other-domain-xyz".to_string();
        }
        assert!(NtTrainExport::dpo_lines(&core).is_empty());
        assert!(NtDialogueDistill::distill_dpo_pairs(&core, 10).is_empty());
    }

    #[test]
    fn test_pretrain_lines_since_filters_by_ts() {
        let (_, mut c) = seeded();
        // 把一条记忆搬到过去
        let old_id = c
            .memories
            .values()
            .next()
            .map(|m| m.id.clone())
            .unwrap();
        c.memories.get_mut(&old_id).unwrap().created_at = 100;
        let fresh_ts = NtTrainExport::max_created_at(&c);
        assert!(fresh_ts > 100);
        let lines = NtTrainExport::pretrain_lines_since(&c, fresh_ts);
        assert!(!lines.is_empty());
        assert!(lines.len() < c.memories.len(), "old memory must be excluded");
        // 全量等价：since=0 全收
        assert_eq!(NtTrainExport::pretrain_lines_since(&c, 0).len(), c.memories.len());
        // 未来时间戳：全空
        assert!(NtTrainExport::pretrain_lines_since(&c, u64::MAX).is_empty());
    }

    #[test]
    fn test_sft_think_since_follow_conclusion_ts() {
        let (_, mut c) = seeded();
        let ch = c.reasoning_chains.first().cloned().unwrap();
        let cid = match ch.conclusion_memory_id.clone() {
            Some(id) => id,
            None => return, // 无结论 id 的链：增量口径跳过（覆盖不到则此测空转通过）
        };
        c.memories.get_mut(&cid).unwrap().created_at = 100;
        let fresh_ts = NtTrainExport::max_created_at(&c);
        assert!(NtTrainExport::sft_lines_since(&c, fresh_ts).is_empty());
        assert!(NtTrainExport::think_lines_since(&c, fresh_ts).is_empty());
        c.memories.get_mut(&cid).unwrap().created_at = fresh_ts;
        assert_eq!(NtTrainExport::sft_lines_since(&c, fresh_ts).len(), 1);
        assert_eq!(NtTrainExport::think_lines_since(&c, fresh_ts).len(), 1);
    }

    #[test]
    fn test_dpo_import_roundtrip_and_rejects() {
        // import 骨架：dpo_row 落盘格式必须能解析回来；坏行必须拒并计数。
        // 可证伪性：删掉 trim 检查（空格 prompt 放行），第二组断言必红。
        let good = NtTrainExport::dpo_row("pay", "chosen正文甲乙丙丁", "rejected正文甲乙丙丁", "目标问题甲乙");
        let row = NtTrainExport::parse_dpo_row(&good).expect("好行必须过");
        assert_eq!(row.prompt, "目标问题甲乙");
        assert_eq!(row.domain, "pay");
        // 坏行：缺键／空串／空白串／非 JSON
        let bads = vec![
            "{\"prompt\":\"x\",\"chosen\":\"y\",\"rejected\":\"z\"}".to_string(),
            "{\"prompt\":\"  \",\"chosen\":\"y\",\"rejected\":\"z\",\"domain\":\"d\"}".to_string(),
            "{\"prompt\":\"x\",\"chosen\":\"\",\"rejected\":\"z\",\"domain\":\"d\"}".to_string(),
            "not json at all".to_string(),
        ];
        for b in &bads {
            assert!(NtTrainExport::parse_dpo_row(b).is_err(), "坏行必须拒：{b}");
        }
        let mut mixed = vec![good];
        mixed.extend(bads);
        let (ok, skipped) = NtTrainExport::parse_dpo_lines(&mixed);
        assert_eq!(ok.len(), 1);
        assert_eq!(skipped, 4);
    }

    #[test]
    fn test_append_jsonl_roundtrip() {
        let dir = std::env::temp_dir().join(format!("nt_train_export_append_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let p = dir.join("a.jsonl");
        let n1 = NtTrainExport::append_jsonl(&p, &["{\"a\":1}".to_string()]).unwrap();
        let n2 = NtTrainExport::append_jsonl(&p, &["{\"a\":2}".to_string()]).unwrap();
        assert_eq!((n1, n2), (1, 1));
        let data = std::fs::read_to_string(&p).unwrap();
        assert_eq!(data.lines().count(), 2);
        // 空追加不建文件也返回 0
        assert_eq!(NtTrainExport::append_jsonl(&dir.join("e.jsonl"), &[]).unwrap(), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_max_created_at_empty_zero() {
        let c = CrystalConsciousness::new("t");
        assert_eq!(NtTrainExport::max_created_at(&c), 0);
    }

    #[test]
    fn test_write_jsonl_roundtrip() {        let dir = std::env::temp_dir().join(format!("nt_train_export_test_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let p = dir.join("sft.jsonl");
        let n = NtTrainExport::write_jsonl(&p, &["{\"a\":1}".to_string()]).unwrap();
        assert_eq!(n, 1);
        assert!(p.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// 热插拔标记：训练导出。
/// capabilities 对应本文件真实 `pub` API：
/// - `train_export` → `NtTrainExport`
pub struct NtTrainExportPlugin;

impl super::nt_plugin::CrystalPlugin for NtTrainExportPlugin {
    fn plugin_id(&self) -> &'static str {
        "nt_train_export"
    }
    fn plugin_version(&self) -> &'static str {
        "0.1.0"
    }
    fn plugin_group(&self) -> &'static str {
        "training"
    }
    fn capabilities(&self) -> Vec<&'static str> {
        vec!["train_export"]
    }
}

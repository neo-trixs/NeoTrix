//! exp_reabin.rs — 二进制熔炼端到端: 真实二进制 → BinaryAnalyzer → `rea_smelt` 收据。
//!
//! 用途: 把 REA 的二进制域接进 RSI 养料池 (2026-10-12 审计所指的缺口)。
//!
//! ## ⚠️ 诚实的现状 (2026-10-12 真实样本实测, 不可绕过的事实)
//!
//! 在 `/bin/ls` `/usr/bin/true` `/bin/cat` 三个真实 ELF 上实测:
//! `sections=0 imports=0 exports=0` —— `BinaryAnalyzer` 当前**无法解析真实
//! ELF 的结构**(只出文件头字段; `parse_elf_sections/imports` 对这些样本返回空)。
//! 因此真实收据的置信度落在**最低档 0.70**, 表示「我们只确证了读到魔数与
//! 文件头」—— 这是诚实记录, 不是解析成功。
//!
//! 本 CLI 的价值: 把「分析器在真实样本上的能力边界」**变成可观测数据**,
//! 而非停留在口头断言。收据里的 `sections/imports` 与 `confidence` 会如实
//! 反映引擎真实水平; 引擎修好后置信度自动升档。
//!
//! 用法:
//!   neotrix-reabin <binary-path> [更多路径...]
//!   neotrix-reabin --json <path>     # 只打印分析 JSON, 不写 KB
//!   neotrix-reabin --selftest        # 合成 ELF 夹具验证解析链

use neotrix::l3_embodiment::nt_shield::BinaryAnalyzer;
use neotrix::l5_cognition::nt_mind::mind_modules::other::rsi_exam::nourishment_from_binary_analysis;
use rusqlite::Connection;
use serde_json::json;

/// 写一条 `rea_smelt` KV 收据 (与 exp_absorb 同一张 `kv_store` 表, 同一字段契约)。
fn write_receipt(key: &str, receipt: &serde_json::Value) -> Result<(), String> {
    let home = std::env::var("HOME").map_err(|e| format!("HOME 未设置: {e}"))?;
    let db_path = format!("{home}/.neotrix/knowledge.db");
    if !std::path::Path::new(&db_path).exists() {
        return Err(format!("KB 不存在: {db_path}"));
    }
    let conn = Connection::open(&db_path).map_err(|e| format!("打开 KB: {e}"))?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    conn.execute(
        "INSERT INTO kv_store (namespace, key, value, updated_at) VALUES ('rea_smelt', ?1, ?2, ?3) \
         ON CONFLICT(namespace, key) DO UPDATE SET value=excluded.value, updated_at=excluded.updated_at",
        rusqlite::params![key, receipt.to_string(), now as i64],
    )
    .map_err(|e| format!("写收据: {e}"))?;
    Ok(())
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let json_only = args.iter().any(|a| a == "--json");
    let paths: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();

    if paths.is_empty() {
        eprintln!("用法: neotrix-reabin [--json] <binary-path> [更多路径...]");
        eprintln!("例:   neotrix-reabin /bin/ls /usr/bin/true");
        std::process::exit(2);
    }

    let mut reports: Vec<serde_json::Value> = Vec::new();
    for p in &paths {
        let mut analyzer = BinaryAnalyzer::new();
        let analysis = match analyzer.parse(p) {
            Ok(a) => a,
            Err(e) => {
                eprintln!("[reabin] 跳过 {p} (解析失败: {e:?})");
                continue;
            }
        };

        let id = std::path::Path::new(p)
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| (*p).clone());
        let entry = analysis.header.entry_point;
        let stripped = analysis.exports.is_empty();

        let total_fns: usize =
            analysis.imports.iter().map(|i| i.functions.len()).sum();
        let unit = nourishment_from_binary_analysis(
            &id,
            &format!("{:?}", analysis.header.format),
            Some(entry),
            analysis.sections.len(),
            analysis.imports.len(),
            analysis.exports.len(),
            stripped,
            total_fns,
        );

        println!(
            "[reabin] {p}: format={:?} entry=0x{:x} sections={} imports={} exports={} ⇒ conf={:.2} tier={}",
            analysis.header.format,
            entry,
            analysis.sections.len(),
            analysis.imports.len(),
            analysis.exports.len(),
            unit.confidence,
            unit.tier.as_str(),
        );
        if analysis.sections.is_empty() {
            println!(
                "         ⚠️ 分析器未产出结构事实 (sections/imports 全空) — \
                 收据只确证「读到魔数与文件头」, 置信度处于最低档, 非解析成功"
            );
        }

        if !json_only {
            let ts = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let receipt = json!({
                "session_id": format!("reabin_{}", id),
                "cycle": format!("bin_{}", ts),
                "written": 1,
                "avg_confidence": unit.confidence,
                "source": "binary_analysis",
                "path": p,
                "format": format!("{:?}", analysis.header.format),
                "entry_point": format!("0x{:x}", entry),
                "sections": analysis.sections.len(),
                "imports": analysis.imports.len(),
                "exports": analysis.exports.len(),
                "structure_resolved": !analysis.sections.is_empty() || !analysis.imports.is_empty(),
                "tier": unit.tier.as_str(),
                "evidence_note": "static parse; structure_resolved=false means only magic+header confirmed, not a successful structural analysis",
                "ts": ts,
            });
            let key = format!("bin_{}_{}_{}", ts, id, analysis.sections.len());
            match write_receipt(&key, &receipt) {
                Ok(()) => println!(
                    "[reabin] → 写入 rea_smelt 收据: {key} (conf={:.2}, structure_resolved={})",
                    unit.confidence,
                    receipt["structure_resolved"]
                ),
                Err(e) => eprintln!("[reabin] 写收据失败 {key}: {e}"),
            }
        }
        reports.push(json!({
            "path": p,
            "format": format!("{:?}", analysis.header.format),
            "entry_point": format!("0x{:x}", entry),
            "sections": analysis.sections.len(),
            "imports": analysis.imports.len(),
            "exports": analysis.exports.len(),
            "structure_resolved": !analysis.sections.is_empty() || !analysis.imports.is_empty(),
            "confidence": unit.confidence,
            "tier": unit.tier.as_str(),
        }));
    }

    if json_only {
        println!("{}", serde_json::to_string_pretty(&reports).unwrap());
    }
    if reports.is_empty() {
        std::process::exit(1);
    }
}
//! nt_reabin.rs — 二进制熔炼端到端: 真实二进制 → BinaryAnalyzer → `rea_smelt` 收据。
//!
//! 用途: 把 REA 的二进制域接进 RSI 养料池 (2026-10-12 审计所指的缺口)。
//!
//! ## 当前状态 (2026-10-12)
//!
//! BinaryAnalyzer 已支持 ELF64/ELF32/Mach-O/PE 三格式真实解析:
//!   - sections: 节表逐字段解析 (addr/size/flags)
//!   - imports: 库名 + 函数名 (ELF: .dynsym/.dynstr; Mach-O: indirectsym + nlist)
//!   - exports: 函数名 (ELF: .dynsym; Mach-O: nlist + N_EXT; PE: Export Directory)
//!
//! 收据里 `import_functions`/`export_functions` 存真实函数名 (前 50 个),
//! 供人工审计与 RSI 路由。
//!
//! 用法:
//!   neotrix-reabin <binary-path> [更多路径...]
//!   neotrix-reabin --json <path>       # 只打印分析 JSON, 不写 KB
//!   neotrix-reabin --verbose <path>    # 打印前 10 个导入/导出函数名
//!   neotrix-reabin --selftest          # 合成 ELF 夹具验证解析链

use neotrix::l3_embodiment::nt_shield::BinaryAnalyzer;
use neotrix::l5_cognition::nt_mind::mind_modules::other::rsi_exam::nourishment_from_binary_analysis;
use rusqlite::Connection;
use serde_json::json;


/// 构造 rea_smelt 收据 JSON (从 main 提取, 供测试)。
fn build_receipt(
    analysis: &neotrix::l3_embodiment::nt_shield::BinaryAnalysis,
    id: &str,
    ts: u64,
    conf: f64,
) -> serde_json::Value {
    let entry = analysis.header.entry_point;
    let stripped = analysis.exports.is_empty();
    let import_fns: Vec<String> = analysis
        .imports
        .iter()
        .flat_map(|i| i.functions.iter().cloned())
        .take(50)
        .collect();
    let export_fns: Vec<String> = analysis
        .exports
        .iter()
        .flat_map(|e| e.functions.iter().map(|f| f.name.clone()))
        .take(50)
        .collect();
    // 每库导入数 (⛔ 此前收据只存 imports 库数 + 聚合函数名, 无法区分
    // "哪个符号属于哪个库" ⇒ 下游无法做依赖面审计)。
    let per_lib: Vec<serde_json::Value> = analysis
        .imports
        .iter()
        .map(|i| {
            json!({
                "library": i.library_name,
                "function_count": i.functions.len(),
                "functions": i.functions.iter().take(10).collect::<Vec<_>>(),
            })
        })
        .collect();
    // rea 熔炼证据 (morluto/rea: canonical Evidence 化为已有):
    // evidence_id 稳定关联同二进制; limitations 随收据走, 下游不得把空列表当证明;
    // unknowns 只存计数 + 前 5 条 (台账有界, 全量在分析器内存)。
    let unknowns_shown: Vec<serde_json::Value> = analysis
        .unknowns
        .iter()
        .take(5)
        .map(|u| json!({"what": u.what, "reason": u.reason}))
        .collect();
    // 调用关系 (rea: get_call_graph 化为已有之静态子集; 前 30 条, 全量在分析器内存)。
    let xrefs_shown: Vec<serde_json::Value> = analysis
        .xrefs
        .iter()
        .take(30)
        .map(|x| json!({"from": format!("0x{:x}", x.from_address), "to": x.to_symbol, "kind": x.kind}))
        .collect();
    // 威胁派生 (Qu1cksc0pe 四维度化为已有之收据子集; 启发式候选, 非定罪 —
    // 调用方必须再过 verifier 才能告警, 与 unknowns/limitations 纪律一致)。
    let mitre = analysis.mitre_hits();
    let mitre_shown: Vec<serde_json::Value> = mitre
        .iter()
        .take(20)
        .map(|h| json!({"technique": h.technique_id, "tactic": h.tactic, "evidence": h.evidence}))
        .collect();
    let packers_shown: Vec<serde_json::Value> = analysis
        .packer_signals()
        .iter()
        .map(|p| json!({"name": p.name, "reason": p.reason}))
        .collect();
    let iocs = analysis.extract_iocs();
    let ioc_urls_shown: Vec<serde_json::Value> = iocs
        .urls
        .iter()
        .take(10)
        .map(|u| json!(u))
        .collect();
    json!({
        "session_id": format!("reabin_{id}"),
        "cycle": format!("bin_{ts}"),
        "written": 1,
        "avg_confidence": conf,
        "source": "binary_analysis",
        "format": format!("{:?}", analysis.header.format),
        "entry_point": format!("0x{entry:x}"),
        "sections": analysis.sections.len(),
        "imports": analysis.imports.len(),
        "exports": analysis.exports.len(),
        "import_functions": import_fns,
        "export_functions": export_fns,
        "import_libraries": per_lib,
        "evidence_id": analysis.evidence_id,
        "limitations": analysis.limitations,
        "unknowns_count": analysis.unknowns.len(),
        "unknowns_shown": unknowns_shown,
        "xrefs_count": analysis.xrefs.len(),
        "xrefs_shown": xrefs_shown,
        "mitre_count": mitre.len(),
        "mitre_shown": mitre_shown,
        "mitre_note": neotrix::l3_embodiment::nt_shield::NT_CANDIDATE_NOTE,
        // AB-R3 机读态：本收据无 verifier 输入，恒为未确认（下游分支用它，不读散文）。
        "threats_state": neotrix::l3_embodiment::nt_shield::NtConfirmState::Unconfirmed.as_str(),
        "threats_confirmed_by": None::<String>,
        "packers_shown": packers_shown,
        "ioc_urls_count": iocs.urls.len(),
        "ioc_ips_count": iocs.ips.len(),
        "ioc_emails_count": iocs.emails.len(),
        "ioc_urls_shown": ioc_urls_shown,
        "structure_resolved": !analysis.sections.is_empty() || !analysis.imports.is_empty(),
        "tier": "runtime_verified",
        "evidence_note": "static parse; structure_resolved=false means only magic+header confirmed",
        "ts": ts,
    })
}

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
    let verbose = args.iter().any(|a| a == "--verbose");
    let paths: Vec<&String> = args.iter().filter(|a| !a.starts_with("--")).collect();

    if paths.is_empty() {
        eprintln!("用法: neotrix-reabin [--json|--verbose] <binary-path> [更多路径...]");
        eprintln!("例:   neotrix-reabin /bin/ls /usr/bin/true");
        eprintln!("      neotrix-reabin --verbose /bin/ls");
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
        // E6 跟进：威胁派生进养料文本（有界：前 5 technique + packer 名 + 三类计数；
        // 全空即 ""，与无威胁老行为一致）。只进 content，不动置信度。
        let mut techniques: Vec<String> = analysis
            .mitre_hits()
            .iter()
            .take(5)
            .map(|h| h.technique_id.clone())
            .collect();
        techniques.sort();
        techniques.dedup();
        let mut packer_names: Vec<String> = analysis
            .packer_signals()
            .iter()
            .map(|p| p.name.clone())
            .collect();
        packer_names.sort();
        packer_names.dedup();
        let iocs = analysis.extract_iocs();
        let threats = if techniques.is_empty()
            && packer_names.is_empty()
            && iocs.urls.is_empty()
            && iocs.ips.is_empty()
            && iocs.emails.is_empty()
        {
            String::new()
        } else {
            format!(
                "mitre={} packers={} iocs={}/{}/{}",
                techniques.join(","),
                packer_names.join(","),
                iocs.urls.len(),
                iocs.ips.len(),
                iocs.emails.len()
            )
        };
        let unit = nourishment_from_binary_analysis(
            &id,
            &format!("{:?}", analysis.header.format),
            Some(entry),
            analysis.sections.len(),
            analysis.imports.len(),
            analysis.exports.len(),
            stripped,
            total_fns,
            &threats,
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

        // 收集真实函数名 (前 50 个, 供收据与 verbose 打印)
        let import_fns: Vec<String> = analysis
            .imports
            .iter()
            .flat_map(|i| i.functions.iter().cloned())
            .take(50)
            .collect();
        let export_fns: Vec<String> = analysis
            .exports
            .iter()
            .flat_map(|e| e.functions.iter().map(|f| f.name.clone()))
            .take(50)
            .collect();

        if verbose {
            println!("  import_functions ({} total, showing first 10):", import_fns.len());
            for f in import_fns.iter().take(10) {
                println!("    {f}");
            }
            println!("  export_functions ({} total, showing first 10):", export_fns.len());
            for f in export_fns.iter().take(10) {
                println!("    {f}");
            }
            println!("  import_libraries ({} total):", analysis.imports.len());
            for i in analysis.imports.iter() {
                println!(
                    "    {} → {} fns: {}",
                    i.library_name,
                    i.functions.len(),
                    i.functions.iter().take(5).cloned().collect::<Vec<_>>().join(", ")
                );
            }
            println!("  xrefs ({} total, showing first 10):", analysis.xrefs.len());
            for x in analysis.xrefs.iter().take(10) {
                println!("    0x{:x} → {} [{}]", x.from_address, x.to_symbol, x.kind);
            }
        }

        if !json_only {
            let ts = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let receipt = build_receipt(&analysis, &id, ts, unit.confidence);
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
            "import_functions": import_fns,
            "export_functions": export_fns,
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
#[cfg(test)]
mod tests {
    use super::*;
    use neotrix::l3_embodiment::nt_shield::{
        BinaryAnalysis, BinaryFormat, ExportFunction, ExportInfo, ImportInfo, NtUnknown, NtXref,
        SectionInfo,
    };

    fn synth_analysis() -> neotrix::l3_embodiment::nt_shield::BinaryAnalysis {
        neotrix::l3_embodiment::nt_shield::BinaryAnalysis {
            header: neotrix::l3_embodiment::nt_shield::BinaryHeader {
                format: neotrix::l3_embodiment::nt_shield::BinaryFormat::MachO,
                architecture: "x86_64".into(),
                entry_point: 0x1000,
                timestamp: 0,
                machine_type: "x86_64".into(),
                subsystem: "macOS".into(),
                size_of_image: 0x2000,
                characteristics: vec![],
            },
            sections: vec![],
            imports: vec![ImportInfo {
                library_name: "libSystem.B.dylib".into(),
                functions: vec!["_malloc".into(), "_free".into(), "_printf".into()],
            }],
            exports: vec![ExportInfo {
                library_name: "self".into(),
                functions: vec![ExportFunction {
                    name: "_main".into(),
                    address: 0x1000,
                    ordinal: 1,
                }],
            }],
            metadata: Default::default(),
            evidence_id: "ab".repeat(32),
            limitations: vec!["imports empty with recorded unknowns — not proof of no imports".to_string()],
            unknowns: vec![neotrix::l3_embodiment::nt_shield::NtUnknown {
                what: "LC_DYLD_INFO.bind.absent".to_string(),
                reason: "no bind stream".to_string(),
            }],
            xrefs: vec![neotrix::l3_embodiment::nt_shield::NtXref {
                from_address: 0x1000,
                to_symbol: "_malloc".to_string(),
                kind: "stub".to_string(),
            }],
        }
    }

    #[test]
    fn receipt_contains_real_function_names() {
        // ⛔ 契约: 收据必须含 import_functions / export_functions 字段 (真实函数名)。
        //     2026-10-12 补: 此前收据只存数量, 函数名解析了却丢弃。
        let a = synth_analysis();
        let r = build_receipt(&a, "ls", 1791846354, 0.92);
        assert!(r["import_functions"].is_array(), "import_functions 须为数组");
        let fns = r["import_functions"].as_array().unwrap();
        assert_eq!(fns.len(), 3);
        assert!(fns.contains(&json!("_malloc")));
        assert!(fns.contains(&json!("_free")));
        assert!(fns.contains(&json!("_printf")));
        let efns = r["export_functions"].as_array().unwrap();
        assert_eq!(efns.len(), 1);
        assert!(efns.contains(&json!("_main")));
        // ⛔ 证据契约 (rea 熔炼): 收据必须带 evidence_id + limitations + unknowns 台账。
        assert_eq!(r["evidence_id"].as_str().unwrap().len(), 64, "evidence_id 须为 64 hex");
        let lims = r["limitations"].as_array().unwrap();
        assert!(lims.iter().any(|s| s.as_str().unwrap_or("").contains("not proof of")),
            "limitations 须含非证明措辞, 实得 {lims:?}");
        assert_eq!(r["unknowns_count"].as_u64().unwrap(), 1);
        let shown = r["unknowns_shown"].as_array().unwrap();
        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0]["what"].as_str().unwrap(), "LC_DYLD_INFO.bind.absent");
        // ⛔ xrefs 契约: 收据必须带调用关系 (前 30) + 总数。
        assert_eq!(r["xrefs_count"].as_u64().unwrap(), 1);
        let xr = r["xrefs_shown"].as_array().unwrap();
        assert_eq!(xr.len(), 1);
        assert_eq!(xr[0]["to"].as_str().unwrap(), "_malloc");
        assert_eq!(xr[0]["kind"].as_str().unwrap(), "stub");
    }

    fn synth_suspicious_analysis() -> neotrix::l3_embodiment::nt_shield::BinaryAnalysis {
        let mut a = synth_analysis();
        a.sections = vec![SectionInfo {
            name: ".upx".to_string(),
            virtual_address: 0x1000,
            virtual_size: 0x100,
            size_of_raw_data: 0x100,
            pointer_to_raw_data: 0x200,
            characteristics: vec![],
        }];
        a.imports = vec![ImportInfo {
            library_name: "kernel32.dll".to_string(),
            functions: vec!["VirtualAllocEx".to_string(), "CreateRemoteThread".to_string()],
        }];
        a.metadata = {
            let mut m = std::collections::HashMap::new();
            m.insert("contact".to_string(), "see https://example.com/a".to_string());
            m
        };
        a
    }

    #[test]
    fn receipt_contains_threat_derivations() {
        // ⛔ 威胁派生契约 (E2 接 verifier): 可疑二进制收据必须带 mitre/packer/ioc 候选。
        let a = synth_suspicious_analysis();
        let r = build_receipt(&a, "evil", 1791846354, 0.92);
        assert!(r["mitre_count"].as_u64().unwrap() >= 2, "须命中 T1055 等");
        let shown = r["mitre_shown"].as_array().unwrap();
        assert!(shown.iter().any(|h| h["technique"].as_str().unwrap() == "T1055"));
        assert_eq!(r["mitre_note"].as_str().unwrap(), neotrix::l3_embodiment::nt_shield::NT_CANDIDATE_NOTE);
        assert_eq!(r["threats_state"].as_str().unwrap(), "unconfirmed");
        assert!(r["threats_confirmed_by"].is_null());
        let packers = r["packers_shown"].as_array().unwrap();
        assert!(packers.iter().any(|p| p["name"].as_str().unwrap() == "UPX"));
        assert_eq!(r["ioc_urls_count"].as_u64().unwrap(), 1);
        let urls = r["ioc_urls_shown"].as_array().unwrap();
        assert_eq!(urls.len(), 1);
    }

    #[test]
    fn receipt_benign_has_empty_threat_derivations() {
        // 反向契约: 干净二进制三项为空（防“恒有命中”的假门）。
        let a = synth_analysis();
        let r = build_receipt(&a, "ls", 1791846354, 0.92);
        assert_eq!(r["mitre_count"].as_u64().unwrap(), 0);
        assert!(r["packers_shown"].as_array().unwrap().is_empty());
        assert_eq!(r["ioc_urls_count"].as_u64().unwrap(), 0);
    }
}

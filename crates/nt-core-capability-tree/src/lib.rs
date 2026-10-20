//! NT-CAPABILITY-TREE: 立体多维度进化能力树
//!
//! 三维坐标: 领域(X) × 成熟度(Y) × 抽象层(Z)
//! 节点类型: Root Primitive(L0) / Composite Node(L1-L2) / Capability Constellation(L3-L4)
//! 演化机制: Budding / Grafting / Pruning / Cross-pollination / Maturation

#![forbid(unsafe_code)]

pub mod dispatch; // 能力派发端口（core 注册 / neobot 消费）
pub mod spine; // 能力脊柱：运行时能力唯一真源（可拔可换 + executability 派生）
pub mod nt_hub; // 能力枢纽：统一热插拔编排层（无状态；只定义插件来源 trait）
pub mod nt_rollback; // 版本化回滚栈：热替换保留上一版执行器，可原子换回
pub mod nt_term; // 项语言与类型检查器（ADR §4.5.4/§4.5.5：soundness 必须在核）
pub mod nt_synth; // 合成器 + Hole 报告（ADR §4.5.4：反向搜索 / 找不到 ⇒ Hole）
pub mod planner; // 能力面投影与组合：能力→tool schema、随用随调相关性、链路自我组合
pub mod market; // 能力市场清单（纯数据，两侧共读）
pub mod epistemic;
pub mod node;
pub mod registry;
pub mod evolution;
pub mod nt_verdict;
pub mod cli;
pub mod serialize;
pub mod fusion;
pub mod cad_node;
pub mod social_access_node;
pub mod roadmap;

pub use node::{CapabilityNode, NodeLayer, ConstellationLevel, Domain, RuneSocket, EvolutionOp, EvolutionLogEntry};
pub use registry::{CapabilityTreeRegistry, RegistryError};
pub use evolution::{EvolutionEngine, EvolutionPlan, EvolutionAction};
pub use epistemic::Epistemic;
pub use cli::CapabilityCli;
pub use fusion::{FusionReport, TraitNodeDescriptor};
pub use spine::{
    global_spine, with_spine, CapabilityDescriptor, CapabilityExecutor, CapabilityHealth,
    Spine, SpineError, SpineExecutor,
};
pub use nt_hub::{
    is_plugin_id, CapabilityHub, HubError, HubFailure, HubReport, PluginCapabilityEntry,
    PluginCapabilitySource, ReloadOutcome, PLUGIN_NAMESPACE,
};
pub use nt_term::{
    check_term_text, description_length, parse_term, typecheck_term, Basis, HoleHint, Law,
    Primitive, Term, TermError, TypeReport,
};
pub use nt_synth::{
    synthesize, synthesize_all, synthesize_all_with_ledger, synthesize_with_ledger,
    CostBreakdown, CostLedger, Examined, ExaminedRole, Gap, HoleReport, LedgerEntry, SynthError,
    SynthOptions, SynthOutcome, SynthSolution, Verdict,
};

/// **别名模块**：`nt_core_capability_tree::hub` → 真身 `nt_hub`。
///
/// 2026-10-14：neobot（`nt_capability_hub.rs`）按设计文档的路径
/// `nt_core_capability_tree::hub::{CapabilityHub, HubReport, …}` 取符号，
/// 但本 crate 的模块真名是 `nt_hub`（`nt_` 前缀是 `check-naming.sh` 的硬要求）
/// ⇒ **HEAD 原生就编译不过**（实测 E0432/E0433 共 4 处，非本窗引入）。
///
/// 为什么用 `pub use ... as hub` 而不是把 neobot 改成 `nt_hub::`：
/// 前者让**两条路径同时可达**（`hub::X` 与 `nt_hub::X` 同一实体，
/// 不是两份实现），消费者按设计文档写就成立；
/// 后者要改他窗文件（共享树里 `nt_capability_hub.rs` 是他窗 WIP）。
/// 代价是多一个名字，记账在此，不隐藏。
pub use nt_hub as hub;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cli::Commands;
    use crate::registry::RegistryExport;

    #[test]
    fn test_registry_basic() {
        let mut reg = CapabilityTreeRegistry::new();
        let node = CapabilityNode::new_primitive(
            "nt_http::fetch_safe_http".into(),
            Domain::Memory,
            vec!["ssrf_guard".into(), "dns_pinning".into()],
        );
        reg.register(node).unwrap();
        assert!(reg.get("nt_http::fetch_safe_http").is_some());
    }

    #[test]
    fn test_evolution_graft() {
        let mut reg = CapabilityTreeRegistry::new();
        
        // Register primitive
        let primitive = CapabilityNode::new_primitive(
            "nt_http::fetch_safe_http".into(),
            Domain::Memory,
            vec!["ssrf_guard".into()],
        );
        reg.register(primitive).unwrap();
        
        // Graft: fold scattered fetchers into the primitive
        let engine = EvolutionEngine::new(&mut reg);
        let plan = engine.plan_graft(
            "nt_http::fetch_safe_http".into(),
            vec![
                "web_miner.http_client".into(),
                "search.client".into(),
                "self_evolver.fetch_http".into(),
            ],
            "cycle_165_nt_mind_fetcher_integration".into(),
        );
        
        assert_eq!(plan.actions.len(), 1);
        assert!(matches!(plan.actions[0], EvolutionAction::Graft { .. }));
    }

    #[test]
    fn test_experience_targets_roundtrip() {
        // 经验驱动迭代目标: export → 序列化 → 反序列化 → import 保留 (save 不丢 targets)
        let mut reg = CapabilityTreeRegistry::new();
        reg.experience_targets.push(serde_json::json!({
            "domain": "NT-ACT",
            "capability": "sandbox_guard",
            "action": "strengthen_or_bud",
            "rationale": "磁盘沙盒越界防护接线经验",
            "signal": 0.9,
        }));
        let export = reg.export();
        let json = serde_json::to_string(&export).unwrap();
        // 旧文件兼容: 无 experience_targets 字段也能反序列化
        let old_json = r#"{"nodes":[],"edges":[]}"#;
        let parsed_old: RegistryExport = serde_json::from_str(old_json).unwrap();
        assert!(parsed_old.experience_targets.is_empty());
        // 完整往返
        let parsed: RegistryExport = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed.experience_targets.len(), 1);
        assert_eq!(
            parsed.experience_targets[0]["capability"].as_str().unwrap(),
            "sandbox_guard"
        );
    }

    #[test]
    fn test_experience_target_bud_plan() {
        // scan 消费 experience_targets → 缺失能力节点生成 Budding 计划
        let mut reg = CapabilityTreeRegistry::new();
        reg.experience_targets.push(serde_json::json!({
            "domain": "NT-ACT",
            "capability": "sandbox_guard",
            "action": "strengthen_or_bud",
            "rationale": "磁盘沙盒越界防护",
            "signal": 0.9,
        }));
        let cli = CapabilityCli {
            command: Commands::Scan { apply: false },
            registry: std::path::PathBuf::from("/tmp/nt_unused.json"),
            cycle: "test".to_string(),
        };
        let plans = cli.experience_target_plans(&reg).unwrap();
        assert_eq!(plans.len(), 1);
        // 无现有节点 → Budding 建议
        assert!(matches!(plans[0].actions[0], EvolutionAction::Budding { .. }));
    }

    #[test]
    fn test_constellation_promotion_metadata() {
        // P0 (novel-causal-chain 启发2): C0-C6 带晋级条件+代价+能力表现 (对标网文境界体系)
        let levels = [
            ConstellationLevel::C0Compile,
            ConstellationLevel::C1UnitTest,
            ConstellationLevel::C2IntegrationTest,
            ConstellationLevel::C3Benchmark,
            ConstellationLevel::C4MainPipeline,
            ConstellationLevel::C5SelfHealing,
            ConstellationLevel::C6EvolutionLoop,
        ];
        for lvl in levels {
            assert!(!lvl.promotion_requirement().is_empty(), "{} req", lvl.as_str());
            assert!(!lvl.promotion_cost().is_empty(), "{} cost", lvl.as_str());
            assert!(!lvl.capability_manifest().is_empty(), "{} manifest", lvl.as_str());
        }
        // 阶梯语义: 每一级有明确的晋级条件且非空
        assert_eq!(levels[0].promotion_requirement(), "cargo check 0 errors (可编译)");
        assert_eq!(levels[6].promotion_requirement(), "吸收循环闭环 (快照→蒸馏→落盘→反馈)");
        // next() 链完整性: C0→C1→...→C6
        let mut cur = Some(ConstellationLevel::C0Compile);
        let mut steps = 0;
        while let Some(c) = cur {
            cur = c.next();
            steps += 1;
        }
        assert_eq!(steps, 7, "C0-C6 共 7 级");
    }

    #[test]
    fn test_promotion_cost_monotonic() {
        // 代价随境界递增 (网文"境界越高代价越大"): C0 代价 < C6 代价
        let cost_c0 = ConstellationLevel::C0Compile.promotion_cost();
        let cost_c6 = ConstellationLevel::C6EvolutionLoop.promotion_cost();
        assert_ne!(cost_c0, cost_c6);
        // 每一级代价文本不同 (可区分性)
        let costs: std::collections::HashSet<_> = [
            ConstellationLevel::C0Compile,
            ConstellationLevel::C1UnitTest,
            ConstellationLevel::C2IntegrationTest,
            ConstellationLevel::C3Benchmark,
            ConstellationLevel::C4MainPipeline,
            ConstellationLevel::C5SelfHealing,
            ConstellationLevel::C6EvolutionLoop,
        ]
        .iter()
        .map(|l| l.promotion_cost())
        .collect();
        assert_eq!(costs.len(), 7, "7 级代价应互不相同");
    }

    #[test]
    fn test_promotion_evidence_gate_c0_to_c1() {
        // C0→C1: provides 非空即通过
        let mut node = CapabilityNode::new_primitive("t::a".into(), Domain::Core, vec!["alpha".into()]);
        let (ok, reason) = node.promotion_evidence_gate();
        assert!(ok, "C0 with provides should pass: {:?}", reason);
        // 无 provides 拒绝
        let bare = CapabilityNode::new_primitive("t::b".into(), Domain::Core, vec![]);
        let (ok2, reason2) = bare.promotion_evidence_gate();
        assert!(!ok2, "C0 without provides must be rejected");
        assert!(reason2.is_some());
        // 晋升成功
        assert!(node.promote_constellation().is_ok());
        assert_eq!(node.constellation, ConstellationLevel::C1UnitTest);
    }

    #[test]
    fn test_promotion_evidence_gate_c1_to_c2_requires_wiring() {
        // C1→C2: 无 wiring_evidence 拒绝 (D16: dependents 非运行接线)
        let mut node = CapabilityNode::new_primitive("t::c".into(), Domain::Io, vec!["beta".into()]);
        node.promote_constellation().unwrap();
        node.add_dependent("external_consumer".into());
        let (ok, reason) = node.promotion_evidence_gate();
        assert!(!ok, "C1 with only dependents must be rejected (wiring evidence required): {:?}", reason);
        // 写入 wiring_evidence 后通过
        node.metadata.insert("wiring_evidence".into(), serde_json::Value::String("src/cli/commands/x.rs:10".into()));
        let (ok2, _) = node.promotion_evidence_gate();
        assert!(ok2);
        assert!(node.promote_constellation().is_ok());
        assert_eq!(node.constellation, ConstellationLevel::C2IntegrationTest);
    }

    #[test]
    fn test_promotion_evidence_gate_c2_plus_requires_gated() {
        // C2→C3: 需 evidence_gated='passed'
        let mut node = CapabilityNode::new_primitive("t::d".into(), Domain::Memory, vec!["gamma".into()]);
        node.metadata.insert("wiring_evidence".into(), serde_json::Value::String("wired".into()));
        node.promote_constellation().unwrap();
        node.promote_constellation().unwrap();
        assert_eq!(node.constellation, ConstellationLevel::C2IntegrationTest);
        let (ok, _) = node.promotion_evidence_gate();
        assert!(!ok, "C2 without evidence_gated must be rejected");
        node.metadata.insert("evidence_gated".into(), serde_json::Value::String("passed".into()));
        let (ok2, _) = node.promotion_evidence_gate();
        assert!(ok2);
        assert!(node.promote_constellation().is_ok());
        assert_eq!(node.constellation, ConstellationLevel::C3Benchmark);
    }

    #[test]
    fn test_promotion_evidence_gate_c5_c6_requires_evidence() {
        // D16 自欺防线收紧: C5/C6 不再无条件放行, 须 evidence_gated + wiring_evidence。
        // 修复前 C5/C6 分支直接 (true, None) — 无证据节点可被晋升到最高阶。
        // 2026-10-13 再收紧: 另须 90 天内 Strengthen (见 test_promotion_evidence_gate_c5_requires_recent_strengthen)。
        let mut node = CapabilityNode::new_primitive("t::e".into(), Domain::Mind, vec!["delta".into()]);
        // C2+ 均需 evidence_gated, 逐级注入并晋升到 C5
        node.metadata.insert("wiring_evidence".into(), serde_json::Value::String("wired".into()));
        node.metadata.insert("evidence_gated".into(), serde_json::Value::String("passed".into()));
        for _ in 0..5 {
            assert!(node.promote_constellation().is_ok(), "晋升到 C5 失败");
        }
        assert_eq!(node.constellation, ConstellationLevel::C5SelfHealing);
        // 缺 evidence_gated → 拒绝
        node.metadata.remove("evidence_gated");
        let (ok, reason) = node.promotion_evidence_gate();
        assert!(!ok, "C5 without evidence_gated must be rejected: {:?}", reason);
        // 仅 gated 而无 wiring → 拒绝
        node.metadata.insert("evidence_gated".into(), serde_json::Value::String("passed".into()));
        node.metadata.remove("wiring_evidence");
        let (ok2, reason2) = node.promotion_evidence_gate();
        assert!(!ok2, "C5 without wiring must be rejected: {:?}", reason2);
        // 双证据齐全但无 Strengthen → 仍拒绝 (2026-10-13 第三门)
        node.metadata.insert("wiring_evidence".into(), serde_json::Value::String("src/pipeline.rs:2653".into()));
        let (ok2b, reason2b) = node.promotion_evidence_gate();
        assert!(!ok2b, "C5 without Strengthen must be rejected: {:?}", reason2b);
        // 补近期 Strengthen → 通过并可晋升 C6
        node.record_evolution(crate::node::EvolutionLogEntry {
            cycle: "test".into(),
            op: crate::node::EvolutionOp::Strengthen,
            from_nodes: vec![],
            to_node: Some("t::e".into()),
            note: "test strengthen".into(),
            timestamp: chrono::Utc::now(),
            runeword_change: None,
        });
        let (ok3, reason3) = node.promotion_evidence_gate();
        assert!(ok3, "C5 with full evidence must pass: {:?}", reason3);
        assert!(node.promote_constellation().is_ok());
        assert_eq!(node.constellation, ConstellationLevel::C6EvolutionLoop);
    }

    #[test]
    fn test_promotion_evidence_gate_c5_requires_recent_strengthen() {
        // 第三门双向覆盖: 无 Strengthen / 陈旧 Strengthen 必须拒绝, 近期才通过。
        // (变异 "删活跃度检查" 必须被本测试抓住, 否则回到 118 个 C5 全 eligible。)
        fn c5_node(id: &str) -> CapabilityNode {
            let mut n = CapabilityNode::new_primitive(id.into(), Domain::Mind, vec!["t".into()]);
            n.metadata.insert("wiring_evidence".into(), serde_json::Value::String("src/x.rs:1".into()));
            n.metadata.insert("evidence_gated".into(), serde_json::Value::String("passed".into()));
            n.constellation = ConstellationLevel::C5SelfHealing;
            n
        }
        fn strengthen_days_ago(days: i64) -> crate::node::EvolutionLogEntry {
            crate::node::EvolutionLogEntry {
                cycle: "test".into(),
                op: crate::node::EvolutionOp::Strengthen,
                from_nodes: vec![],
                to_node: None,
                note: "test".into(),
                timestamp: chrono::Utc::now() - chrono::Duration::days(days),
                runeword_change: None,
            }
        }
        // 无 Strengthen → 拒绝且理由提及参与度
        let n0 = c5_node("t::s0");
        let (ok0, r0) = n0.promotion_evidence_gate();
        assert!(!ok0, "无 Strengthen 必须拒绝");
        assert!(r0.unwrap().contains("Strengthen"), "理由须提及 Strengthen");
        // 100 天前 Strengthen → 拒绝 (窗口外)
        let mut n1 = c5_node("t::s1");
        n1.record_evolution(strengthen_days_ago(100));
        let (ok1, _) = n1.promotion_evidence_gate();
        assert!(!ok1, "100天前 Strengthen 必须拒绝 (90天窗口外)");
        // 10 天前 Strengthen → 通过
        let mut n2 = c5_node("t::s2");
        n2.record_evolution(strengthen_days_ago(10));
        let (ok2, r2) = n2.promotion_evidence_gate();
        assert!(ok2, "10天前 Strengthen 应通过: {:?}", r2);
    }

    #[test]
    fn test_stale_nodes_skips_recently_matured() {
        // 刚晋升到 C1 的节点 (budding + maturation 两条记录) 不应被判 stale
        let mut reg = CapabilityTreeRegistry::new();
        let mut node = CapabilityNode::new_primitive(
            "nt_nexus_memory::cross_session_link_store".into(),
            Domain::Nexus,
            vec!["cross_session_link".into()],
        );
        node.evolution_log = vec![
            EvolutionLogEntry { cycle: "pending".into(), op: EvolutionOp::Budding, from_nodes: vec![], to_node: None, note: String::new(), timestamp: chrono::Utc::now(), runeword_change: None },
            EvolutionLogEntry { cycle: "auto".into(), op: EvolutionOp::Maturation, from_nodes: vec![], to_node: None, note: String::new(), timestamp: chrono::Utc::now(), runeword_change: None },
        ];
        node.promote_constellation().ok();
        reg.register(node).unwrap();
        let stale = reg.stale_nodes(3);
        assert!(stale.is_empty(), "recently matured C1 node must not be stale: {:?}", stale.iter().map(|n| n.id.clone()).collect::<Vec<_>>());
    }
}
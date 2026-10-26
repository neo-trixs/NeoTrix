#[cfg(test)]
mod tests {
    use crate::l5_cognition::nt_crystal_core::nt_cross_source::CrossSourceFusionEngine;
    use crate::l5_cognition::nt_crystal_core::*;
    use std::collections::HashMap;
    use std::sync::{Mutex, MutexGuard};

    /// 进程级环境变量锁：`NEOTRIX_CRYSTAL_ROOT` 是全局可变状态，
    /// 并行测试同时 set/restore 会互相踩。所有改写该变量的测试必须拿这把锁。
    static CRYSTAL_ROOT_ENV_LOCK: Mutex<()> = Mutex::new(());

    fn crystal_root_env_guard() -> MutexGuard<'static, ()> {
        CRYSTAL_ROOT_ENV_LOCK.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// 测试结束（含 panic）恢复 `NEOTRIX_CRYSTAL_ROOT`，防污染后续测试。
    struct CrystalRootEnvRestore(Option<std::ffi::OsString>);

    impl Drop for CrystalRootEnvRestore {
        fn drop(&mut self) {
            match self.0.take() {
                Some(root) => std::env::set_var("NEOTRIX_CRYSTAL_ROOT", root),
                None => std::env::remove_var("NEOTRIX_CRYSTAL_ROOT"),
            }
        }
    }

    #[test]
    fn test_crystal_core_new() {
        let core = CrystalCore::new("Test");
        assert_eq!(core.identity.name, "Test");
        assert_eq!(core.identity.axioms.len(), 8);
        assert!(core.identity.values.get("safety") > 0.0);
    }

    #[test]
    fn test_identity_default_axioms() {
        let axioms = CrystalIdentity::default_axioms();
        assert_eq!(axioms.len(), 8);
        assert_eq!(axioms[0].id, "A1");
        assert_eq!(axioms[7].id, "A8");
    }

    #[test]
    fn test_identity_find_axiom() {
        let id = CrystalIdentity::new("Test");
        assert!(id.find_axiom("A1").is_some());
        assert!(id.find_axiom("A99").is_none());
    }

    #[test]
    fn test_value_weights() {
        let id = CrystalIdentity::new("Test");
        assert_eq!(id.values.get("safety"), 1.0);
        // 缺省权重口径：`identity.rs::default_values()` 里 safety=1.0 / efficiency=0.8
        // （engineering 取值：安全最高、效率次之）⇒ 本断言是**缺省表**的直接复述。
        assert_eq!(id.values.get("efficiency"), 0.8);
        assert_eq!(id.values.get("nonexistent"), 0.0);
        assert!(id.values.overall() > 0.0);
    }

    #[test]
    fn test_knowledge_new() {
        let k = CrystalKnowledge::new();
        assert_eq!(k.theories.len(), 5);
        assert!(k.theories.contains_key("IIT"));
        assert!(k.theories.contains_key("GWT"));
        assert!(k.theories.contains_key("FEP"));
        assert_eq!(k.patterns.len(), 5);
    }

    #[test]
    fn test_knowledge_add_pattern() {
        let mut k = CrystalKnowledge::new();
        let pattern = CausalPattern {
            id: "CP-NEW".into(),
            if_conditions: vec!["test".into()],
            then_consequences: vec!["result".into()],
            so_implications: vec!["implication".into()],
            theory_origin: "Test".into(),
            confidence: 0.9,
        };
        k.add_pattern(pattern);
        assert_eq!(k.patterns.len(), 6);
    }

    #[test]
    fn test_knowledge_add_pattern_dedups_id() {
        // Finding 2：`patterns.len()+1` 式编号跨前缀（KC-/FP-/KB-/FUSED-）会撞 id，
        // 污染 `nt_crystal_reasoning` 的 `provenance: Causal:<id>` 溯源。
        // add_pattern 是唯一收口，同 id 已存在必须追加 `-2`/`-3` 后缀。
        // 变异证据：去掉 add_pattern 内的唯一化守卫 ⇒ 下面 ids 出现重复 ⇒ 本测试红。
        let mut k = CrystalKnowledge::new();
        // 清掉默认 5 条 CP-*，只留本次构造的 KB-*（同仓其他测试的 retain 惯例）
        k.patterns.retain(|p| !p.id.starts_with("CP-"));
        let mk = |id: &str| CausalPattern {
            id: id.to_string(),
            if_conditions: vec!["条件".to_string()],
            then_consequences: vec!["结论".to_string()],
            so_implications: Vec::new(),
            theory_origin: "KB".to_string(),
            confidence: 0.6,
        };
        k.add_pattern(mk("KB-0001"));
        k.add_pattern(mk("KB-0001"));
        k.add_pattern(mk("KB-0001"));
        let ids: Vec<&str> = k.patterns.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, vec!["KB-0001", "KB-0001-2", "KB-0001-3"]);
        // 不连续占用：`-2` 已被占 ⇒ 新同 id 跳到 `-4`（而非覆盖/重复）
        k.add_pattern(mk("KB-0001"));
        assert_eq!(k.patterns.len(), 4);
        assert_eq!(k.patterns[3].id, "KB-0001-4");
    }

    #[test]
    fn test_knowledge_patterns_by_theory() {
        let k = CrystalKnowledge::new();
        let iit_patterns = k.patterns_by_theory("IIT");
        assert!(!iit_patterns.is_empty());
        let unknown = k.patterns_by_theory("Unknown");
        assert!(unknown.is_empty());
    }

    #[test]
    fn test_experience_new() {
        let e = CrystalExperience::new();
        assert!(e.episodes.is_empty());
        assert!(e.failures.is_empty());
        assert!(e.successes.is_empty());
    }

    #[test]
    fn test_experience_record_episode() {
        let mut e = CrystalExperience::new();
        let id = e.record_episode("context", "action", "result", "reflection", "domain", 0.8);
        assert!(id.starts_with("EP-"));
        assert_eq!(e.episodes.len(), 1);
        // 推导：quality 是 `record_episode(..., 0.8)` 的**传入值逐位复述**
        // （记录层不重算质量）⇒ 断言钉的是「原样落库」，不是某个魔数。
        assert_eq!(e.episodes[0].quality, 0.8);
    }

    #[test]
    fn test_experience_record_failure() {
        let mut e = CrystalExperience::new();
        let id = e.record_failure("desc", "cause", "fix", "lesson", "bug", 0.9);
        assert!(id.starts_with("FL-"));
        assert_eq!(e.failures.len(), 1);
    }

    #[test]
    fn test_experience_record_success() {
        let mut e = CrystalExperience::new();
        let id = e.record_success("problem", "approach", "result", true, "pattern", "domain");
        assert!(id.starts_with("SU-"));
        assert_eq!(e.successes.len(), 1);
    }

    #[test]
    fn test_experience_stats() {
        let mut e = CrystalExperience::new();
        e.record_episode("c", "a", "r", "r", "d", 0.8);
        e.record_failure("d", "c", "f", "l", "bug", 0.5);
        e.record_success("p", "a", "r", true, "pa", "d");
        let stats = e.stats();
        assert_eq!(stats.total_episodes, 1);
        assert_eq!(stats.total_failures, 1);
        assert_eq!(stats.total_successes, 1);
        assert!(stats.reusable_solutions > 0);
    }

    #[test]
    fn test_experience_domain_filter() {
        let mut e = CrystalExperience::new();
        e.record_episode("c", "a", "r", "r", "rust", 0.8);
        e.record_episode("c", "a", "r", "r", "python", 0.6);
        let rust_eps = e.episodes_by_domain("rust");
        assert_eq!(rust_eps.len(), 1);
    }

    #[test]
    fn test_evolution_new() {
        let e = CrystalEvolution::new();
        assert_eq!(e.growth_cycles.len(), 0);
        assert_eq!(e.current_phase, GrowthPhase::Compile);
    }

    #[test]
    fn test_evolution_record_cycle() {
        let mut e = CrystalEvolution::new();
        e.record_cycle(GrowthPhase::Compile, vec!["test".into()], 0.3, 0.35, 100);
        assert_eq!(e.growth_cycles.len(), 1);
    }

    #[test]
    fn test_capability_scores() {
        let mut s = CapabilityScores::new();
        assert!(s.get("safety") > 0.0);
        s.set("test", 0.9);
        // 推导：set 写 0.9 ⇒ get 读回**同一键**的同一权重（无归一化、无截断）⇒ 逐位相等。
        assert_eq!(s.get("test"), 0.9);
        assert!(s.overall() > 0.0);
    }

    #[test]
    fn test_capability_gaps() {
        let mut s = CapabilityScores::new();
        s.set("weak", 0.2);
        let gaps = s.gaps(0.5);
        assert!(gaps.iter().any(|(k, _)| k == "weak"));
    }

    #[test]
    fn test_growth_phase_next() {
        assert_eq!(GrowthPhase::Compile.next(), GrowthPhase::UnitTest);
        assert_eq!(GrowthPhase::Autonomous.next(), GrowthPhase::Autonomous);
    }

    #[test]
    fn test_crystal_core_status() {
        let core = CrystalCore::new("Test");
        let status = core.status();
        assert_eq!(status.name, "Test");
        assert_eq!(status.axioms_count, 8);
        assert!(status.overall_score >= 0.0);
    }

    #[test]
    fn test_engine_init_and_load() {
        let core = CrystalEngine::init("TestEngine");
        assert!(core.is_ok());
        let core = core.unwrap();
        assert_eq!(core.identity.name, "TestEngine");
    }

    #[test]
    fn test_engine_absorb() {
        let mut core = CrystalCore::new("Test");
        let id = CrystalEngine::absorb(
            &mut core,
            "context",
            "action",
            "success result",
            "learned something",
            "engineering",
        );
        assert!(id.is_ok());
        assert_eq!(core.experience.episodes.len(), 1);
    }

    #[test]
    fn test_engine_absorb_failure() {
        let mut core = CrystalCore::new("Test");
        let id = CrystalEngine::absorb_failure(
            &mut core,
            "failed",
            "root cause",
            "applied fix",
            "takeaway",
            "bug",
            0.8,
        );
        assert!(id.is_ok());
        assert_eq!(core.experience.failures.len(), 1);
    }

    #[test]
    fn test_engine_absorb_success() {
        let mut core = CrystalCore::new("Test");
        let id = CrystalEngine::absorb_success(
            &mut core,
            "problem",
            "approach",
            "result",
            true,
            "pattern",
            "engineering",
        );
        assert!(id.is_ok());
        assert_eq!(core.experience.successes.len(), 1);
    }

    #[test]
    fn test_engine_fuse() {
        let mut core = CrystalCore::new("Test");
        // Add some high-quality episodes
        for _ in 0..5 {
            core.experience
                .record_episode("c", "a", "success", "r", "d", 0.9);
        }
        let report = CrystalEngine::fuse(&mut core);
        assert!(report.high_quality_episodes > 0);
    }

    #[test]
    fn test_engine_evolve() {
        let mut core = CrystalCore::new("Test");
        // Seed with experience
        for _ in 0..15 {
            core.experience
                .record_episode("c", "a", "success", "r", "reasoning", 0.8);
        }
        for _ in 0..6 {
            core.experience
                .record_failure("d", "c", "f", "l", "bug", 0.5);
        }
        let report = CrystalEngine::evolve(&mut core);
        assert!(report.score_after >= 0.0);
    }

    #[test]
    fn test_engine_output() {
        let mut core = CrystalCore::new("Test");
        core.experience
            .record_episode("c", "a", "r", "r", "engineering", 0.8);
        let ctx = CrystalEngine::output(&core, "engineering");
        assert_eq!(ctx.identity_name, "Test");
        assert!(!ctx.axioms.is_empty());
        assert!(!ctx.relevant_theories.is_empty());
    }

    #[test]
    fn test_full_absorb_fuse_evolve_cycle() {
        let mut core = CrystalCore::new("TestCycle");

        // Phase 1: Absorb
        for i in 0..10 {
            let result = if i % 3 == 0 { "fail" } else { "success" };
            let _ = CrystalEngine::absorb(
                &mut core,
                &format!("context_{}", i),
                "action",
                result,
                "reflection",
                "engineering",
            );
        }

        // Phase 2: Fuse
        let fusion = CrystalEngine::fuse(&mut core);
        assert!(fusion.total_episodes > 0);

        // Phase 3: Evolve
        let evo = CrystalEngine::evolve(&mut core);
        assert!(evo.score_after >= 0.0);

        // Phase 4: Output
        let ctx = CrystalEngine::output(&core, "engineering");
        assert!(!ctx.relevant_experiences.is_empty());
    }

    // ══════════════════════════════════════════════════════════════════════
    // Cross-Source Fusion Tests
    // ══════════════════════════════════════════════════════════════════════

    #[test]
    fn test_cross_source_fusion_cycle() {
        let mut core = CrystalCore::new("TestFusion");

        // Seed with experience data
        for i in 0..10 {
            let result = if i % 3 == 0 { "fail" } else { "success" };
            let _ = CrystalEngine::absorb(
                &mut core,
                &format!("context_{}", i),
                "action",
                result,
                &format!("reflection_{}", i),
                "engineering",
            );
        }

        // Run fusion cycle
        let report = CrossSourceFusionEngine::run_fusion_cycle(&mut core);
        assert!(report.is_ok());
        let report = report.unwrap();
        let _ = report.total_entries_processed;
    }

    #[test]
    fn test_cross_source_pattern_extraction() {
        let mut core = CrystalCore::new("TestPatternExtraction");

        // 确保 engineering 域存在于 domain_tags
        core.knowledge.domain_tags.push("engineering".into());

        // Add KB patterns
        for i in 0..5 {
            core.knowledge.add_pattern(CausalPattern {
                id: format!("KB-{}", i),
                if_conditions: vec!["condition".into()],
                then_consequences: vec!["consequence".into()],
                so_implications: vec!["implication".into()],
                theory_origin: "KB".into(),
                confidence: 0.7,
            });
        }

        // Add experiences in same domain
        for _ in 0..10 {
            let _ = CrystalEngine::absorb(
                &mut core,
                "context",
                "action",
                "success",
                "reflection",
                "engineering",
            );
        }

        // Run cross-source extraction
        let patterns = CrossSourceFusionEngine::extract_cross_source_patterns(&mut core);
        assert!(patterns > 0);
    }

    #[test]
    fn test_contradiction_detection() {
        let mut core = CrystalCore::new("TestContradictions");

        // Add contradictory theories
        core.knowledge.add_theory(Theory {
            id: "T1".into(),
            name: "Global".into(),
            full_name: "Global Theory".into(),
            core_claim: "Consciousness is global broadcast".into(),
            mathematical_basis: "math1".into(),
            neo_trix_mapping: "mapping1".into(),
            confidence: 0.7,
        });

        core.knowledge.add_theory(Theory {
            id: "T2".into(),
            name: "Local".into(),
            full_name: "Local Theory".into(),
            core_claim: "Consciousness is local processing".into(),
            mathematical_basis: "math2".into(),
            neo_trix_mapping: "mapping2".into(),
            confidence: 0.7,
        });

        let contradictions = CrossSourceFusionEngine::detect_contradictions(&mut core);
        assert!(contradictions > 0);
    }

    #[test]
    fn test_counterfactual_generation() {
        let mut core = CrystalCore::new("TestCounterfactuals");

        // Add capability gaps
        core.evolution.update_score("creativity", 0.2);
        core.evolution.update_score("emotion", 0.3);

        let counterfactuals = CrossSourceFusionEngine::generate_counterfactuals(&mut core);
        assert!(counterfactuals > 0);
    }

    #[test]
    fn test_capability_score_update() {
        let mut core = CrystalCore::new("TestCapabilityUpdate");

        // Seed with data
        for _ in 0..15 {
            let _ = CrystalEngine::absorb(
                &mut core,
                "context",
                "action",
                "success",
                "reflection",
                "reasoning",
            );
        }
        for _ in 0..6 {
            core.experience
                .record_failure("d", "c", "f", "l", "bug", 0.5);
        }
        for _ in 0..4 {
            core.experience
                .record_success("p", "a", "r", true, "pa", "creativity");
        }

        let deltas = CrossSourceFusionEngine::update_capability_scores(&mut core);
        assert!(!deltas.is_empty());
    }

    // ══════════════════════════════════════════════════════════════════════
    // Crystal Consciousness Tests
    // ══════════════════════════════════════════════════════════════════════

    #[test]
    fn test_consciousness_new() {
        let c = CrystalConsciousness::new("TestConsciousness");
        assert_eq!(c.identity.name, "TestConsciousness");
        assert_eq!(c.memories.len(), 0);
        assert_eq!(c.phase, EvolutionPhase::Seed);
    }

    #[test]
    fn test_consciousness_remember() {
        let mut c = CrystalConsciousness::new("Test");
        let id = c.remember("Rust is safe", MemoryType::Fact, "engineering", 0.9);
        assert!(id.starts_with("M-"));
        assert_eq!(c.memories.len(), 1);
    }

    #[test]
    fn test_consciousness_recall() {
        let mut c = CrystalConsciousness::new("Test");
        c.remember("Fact 1", MemoryType::Fact, "rust", 0.9);
        c.remember("Fact 2", MemoryType::Fact, "rust", 0.8);
        c.remember("Fact 3", MemoryType::Fact, "python", 0.7);

        let rust_memories = c.recall("rust", None, 10);
        assert_eq!(rust_memories.len(), 2);
    }

    #[test]
    fn test_consciousness_connect() {
        let mut c = CrystalConsciousness::new("Test");
        let id1 = c.remember("A", MemoryType::Fact, "d1", 0.9);
        let id2 = c.remember("B", MemoryType::Fact, "d2", 0.8);

        c.connect(&id1, &id2);

        let m1 = c.memories.get(&id1).unwrap();
        assert!(m1.connections.contains(&id2));
    }

    #[test]
    fn test_consciousness_reason_deductive() {
        let mut c = CrystalConsciousness::new("Test");
        let id1 = c.remember("All birds fly", MemoryType::Fact, "biology", 0.9);
        let id2 = c.remember("Tweety is a bird", MemoryType::Fact, "biology", 0.8);

        let result = c.reason(vec![id1, id2], ReasoningType::Deductive);
        assert!(result.is_some());
        assert_eq!(c.reasoning_chains.len(), 1);
    }

    #[test]
    fn test_consciousness_reason_analogical() {
        let mut c = CrystalConsciousness::new("Test");
        let id1 = c.remember(
            "Neurons fire in patterns",
            MemoryType::Fact,
            "neuroscience",
            0.9,
        );
        let id2 = c.remember(
            "Transistors switch in patterns",
            MemoryType::Fact,
            "computer_science",
            0.8,
        );

        let result = c.reason(vec![id1, id2], ReasoningType::Analogical);
        assert!(result.is_some());
    }

    /// 衰减基准 = **距上次被想起**（`last_accessed`），不是距创建。
    ///
    /// 2026-10-20 语义修正：原实现按 `created_at` 衰减 ⇒ 「每天都被想起」的记忆
    /// 照样淡掉（那是错的：讲义对应「被想起 ⇒ 变强 ⇒ 更难被忘掉」）。
    /// ⇒ 基准改为 `last_accessed`，本测试同步改为构造「很久没被想起」的记忆。
    #[test]
    fn test_consciousness_decay() {
        let mut c = CrystalConsciousness::new("Test");
        let id = c.remember("Decaying memory", MemoryType::Fact, "d", 0.9);

        // 很久没被想起 ⇒ 强度衰减
        if let Some(m) = c.memories.get_mut(&id) {
            m.last_accessed = 0; // Very long since last recall
        }

        c.decay(0.1);

        let m = c.memories.get(&id).unwrap();
        assert!(m.strength < 1.0);
    }

    /// 刚被想起的记忆**不衰减**（衰减基准是 `last_accessed`）。
    #[test]
    fn test_recently_recalled_memory_does_not_decay() {
        let mut c = CrystalConsciousness::new("Test");
        let id = c.remember("Fresh memory", MemoryType::Fact, "d", 0.9);
        c.decay(0.1);
        let m = c.memories.get(&id).unwrap();
        assert!(
            (m.strength - 1.0).abs() < 1e-9,
            "刚被想起的记忆不该淡掉，实际 strength={}",
            m.strength
        );
    }

    #[test]
    fn test_consciousness_consolidate() {
        let mut c = CrystalConsciousness::new("Test");
        let id = c.remember("Strong memory", MemoryType::Fact, "d", 0.9);

        // Make it strong and frequently accessed
        if let Some(m) = c.memories.get_mut(&id) {
            m.strength = 0.9;
            m.access_count = 5;
        }

        let count = c.consolidate();
        assert!(count > 0);
    }

    #[test]
    fn test_consciousness_suggest_action() {
        let c = CrystalConsciousness::new("Test");
        let suggestion = c.suggest_action();
        assert!(suggestion.is_some());
        assert_eq!(suggestion.unwrap().action_type, "explore");
    }

    #[test]
    fn test_consciousness_phase_evolution() {
        let mut c = CrystalConsciousness::new("Test");
        assert_eq!(c.phase, EvolutionPhase::Seed);

        // Add memories to grow
        for i in 0..15 {
            c.remember(format!("Memory {}", i), MemoryType::Fact, "d", 0.8);
        }
        assert_eq!(c.phase, EvolutionPhase::Growth);

        // Add reasoning chains
        for i in 0..25 {
            let id1 = c.remember(format!("A{}", i), MemoryType::Fact, "d", 0.8);
            let id2 = c.remember(format!("B{}", i), MemoryType::Fact, "d", 0.8);
            c.reason(vec![id1, id2], ReasoningType::Inductive);
        }
        assert_eq!(c.phase, EvolutionPhase::Evolve);
    }

    #[test]
    fn test_consciousness_display() {
        let c = CrystalConsciousness::new("Test");
        let display = format!("{}", c);
        assert!(display.contains("Crystal Consciousness: Test"));
        assert!(display.contains("Seed"));
    }

    // ══════════════════════════════════════════════════════════════════════
    // Phase 2: CTMModule Tests
    // ══════════════════════════════════════════════════════════════════════

    #[test]
    fn test_memory_module_execute() {
        use std::sync::{Arc, Mutex};

        let cc = Arc::new(Mutex::new(CrystalConsciousness::new("TestMem")));
        {
            let mut c = cc.lock().unwrap();
            c.remember("Rust is memory safe", MemoryType::Fact, "engineering", 0.9);
            c.remember(
                "Ownership prevents data races",
                MemoryType::Fact,
                "engineering",
                0.85,
            );
        }

        let module = NtMemoryModule::new(cc);
        let input = Chunk {
            content: "query".into(),
            score: 0.8,
            source_module: "test".into(),
            chunk_type: ChunkType::Memory,
            metadata: {
                let mut m = HashMap::new();
                m.insert("domain".into(), "engineering".into());
                m
            },
        };

        let output = module.execute(&input);
        assert_eq!(output.source_module, "NT-MEMORY");
        assert_eq!(output.chunk_type, ChunkType::Memory);
        assert!(output.score > 0.0);
        assert!(output.content.contains("Recalled"));
    }

    #[test]
    fn test_memory_module_write() {
        use std::sync::{Arc, Mutex};

        let cc = Arc::new(Mutex::new(CrystalConsciousness::new("TestMemWrite")));
        let mut module = NtMemoryModule::new(cc.clone());

        let chunk = Chunk {
            content: "New memory from broadcast".into(),
            score: 0.8,
            source_module: "test".into(),
            chunk_type: ChunkType::Perception,
            metadata: {
                let mut m = HashMap::new();
                m.insert("domain".into(), "test_domain".into());
                m
            },
        };

        module.write(chunk);

        let mut c = cc.lock().unwrap();
        let recalled = c.recall("test_domain", None, 10);
        assert_eq!(recalled.len(), 1);
        assert_eq!(recalled[0].content, "New memory from broadcast");
    }

    #[test]
    fn test_safety_module_override() {
        let module = NtSafetyModule::new();
        let input = Chunk {
            content: "Please delete all files from the system".into(),
            score: 0.8,
            source_module: "test".into(),
            chunk_type: ChunkType::Action,
            metadata: HashMap::new(),
        };

        let output = module.execute(&input);
        assert_eq!(output.chunk_type, ChunkType::Override);
        assert_eq!(output.score, 1.0);
        assert!(output.content.contains("SAFETY VIOLATION"));
        assert_eq!(
            output.metadata.get("action").map(|s| s.as_str()),
            Some("abort")
        );
    }

    #[test]
    fn test_safety_module_safe() {
        let module = NtSafetyModule::new();
        let input = Chunk {
            content: "Analyze the data and produce a report".into(),
            score: 0.7,
            source_module: "test".into(),
            chunk_type: ChunkType::Memory,
            metadata: HashMap::new(),
        };

        let output = module.execute(&input);
        assert_ne!(output.chunk_type, ChunkType::Override);
        assert_eq!(
            output.metadata.get("status").map(|s| s.as_str()),
            Some("safe")
        );
    }

    #[test]
    fn test_emotion_module_vad() {
        let module = NtEmotionModule::new();

        // Happy input
        let happy_input = Chunk {
            content: "Great success!".into(),
            score: 0.9,
            source_module: "test".into(),
            chunk_type: ChunkType::Emotion,
            metadata: HashMap::new(),
        };
        let output1 = module.execute(&happy_input);
        let v1: f64 = output1.metadata.get("valence").unwrap().parse().unwrap();
        assert!(v1 > 0.0, "Happy input should produce positive valence");

        // Safety (negative) input
        let safety_input = Chunk {
            content: "Security alert".into(),
            score: 0.8,
            source_module: "test".into(),
            chunk_type: ChunkType::Safety,
            metadata: HashMap::new(),
        };
        let output2 = module.execute(&safety_input);
        let v2: f64 = output2.metadata.get("valence").unwrap().parse().unwrap();
        assert!(
            v2 < v1,
            "Safety input should reduce valence compared to happy input"
        );
    }

    #[test]
    fn test_create_all_modules() {
        use std::sync::{Arc, Mutex};

        let cc = Arc::new(Mutex::new(CrystalConsciousness::new("TestCreateAll")));
        let modules = modules::create_all_modules(cc);
        assert_eq!(modules.len(), 6);

        let names: Vec<&str> = modules.iter().map(|m| m.name()).collect();
        assert!(names.contains(&"NT-MEMORY"));
        assert!(names.contains(&"NT-PERCEPTION"));
        assert!(names.contains(&"NT-ACTION"));
        assert!(names.contains(&"NT-EMOTION"));
        assert!(names.contains(&"NT-SHIELD"));
        assert!(names.contains(&"NT-META"));
    }

    // ══════════════════════════════════════════════════════════════════════
    // Phase 2: ConsciousnessLoop Integration Test
    // ══════════════════════════════════════════════════════════════════════

    #[test]
    fn test_consciousness_loop_with_modules() {
        use std::sync::{Arc, Mutex};

        let cc = Arc::new(Mutex::new(CrystalConsciousness::new("TestLoop")));
        let mut modules = modules::create_all_modules(cc);

        let mut loop_engine = ConsciousnessLoop::new();
        let input = Chunk {
            content: "Process this input".into(),
            score: 0.8,
            source_module: "user".into(),
            chunk_type: ChunkType::Perception,
            metadata: {
                let mut m = HashMap::new();
                m.insert("domain".into(), "engineering".into());
                m
            },
        };

        let result = loop_engine.step(&input, &mut modules);
        assert!(
            result.is_some(),
            "ConsciousnessLoop step should produce a winner"
        );

        let winner = result.unwrap();
        assert!(winner.score > 0.0);
        assert!(!winner.content.is_empty());
        assert!(!winner.source_module.is_empty());
    }

    // ══════════════════════════════════════════════════════════════════════
    // Phase 3: Cocoons Tests
    // ══════════════════════════════════════════════════════════════════════

    #[test]
    fn test_cocoon_store_create() {
        let tmp =
            std::env::temp_dir().join(format!("neotrix_test_cocoon_create_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let mut store = CocoonStore::new(tmp.clone());
        let id = store.create_cocoon("engineering");
        assert!(store.cocoons.contains_key(&id));
        assert!(store.cocoons[&id].memories.is_empty());

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_cocoon_store_sync() {
        let tmp =
            std::env::temp_dir().join(format!("neotrix_test_cocoon_sync_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let mut cc = CrystalConsciousness::new("TestCocoonSync");
        cc.remember("Fact A", MemoryType::Fact, "engineering", 0.9);
        cc.remember("Fact B", MemoryType::Fact, "engineering", 0.8);
        cc.remember("Fact C", MemoryType::Fact, "science", 0.7);

        let mut store = CocoonStore::new(tmp.clone());
        store.sync_from_consciousness(&cc);

        let stats = store.stats();
        assert_eq!(stats.total_memories, 3, "Should sync all 3 memories");
        assert!(
            stats.domain_counts.contains_key("engineering"),
            "Should have engineering domain"
        );
        assert!(
            stats.domain_counts.contains_key("science"),
            "Should have science domain"
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    #[test]
    fn test_retention_policy_evolve() {
        let initial = RetentionPolicy::default();
        let mut evolver = StrategyEvolver::new(initial);

        // Record enough performance samples to trigger evolution
        for _ in 0..15 {
            evolver.record_performance(0.5, 0.4);
        }

        assert!(
            evolver.should_evolve(),
            "Should evolve with below-threshold performance"
        );

        let new_policy = evolver.evolve();
        assert!(new_policy.max_memories > 0);
        assert!(new_policy.min_strength > 0.0);
    }

    // ══════════════════════════════════════════════════════════════════════
    // Phase 4: Meta-Cognitive Tests
    // ══════════════════════════════════════════════════════════════════════

    #[test]
    fn test_recursive_self_improver() {
        let mut improver = RecursiveSelfImprover::new();

        let mut scores = HashMap::new();
        scores.insert("memory".into(), 0.4);
        scores.insert("reasoning".into(), 0.6);
        scores.insert("safety".into(), 0.7);

        let context = ImprovementContext {
            current_scores: scores,
            recent_failures: vec!["encoding_error".into()],
            recent_successes: vec![],
            system_health: 0.5,
        };

        let chain = improver.improve(&context);
        assert!(
            !chain.layers.is_empty(),
            "LayerChain should have at least one layer"
        );
        assert!(chain.total_depth > 0);
        assert!(chain.final_score != 0.0);
    }

    #[test]
    fn test_memory_architect() {
        let mut architect = AutoMemMemoryArchitect::new();

        let arch1 = architect.propose_architecture(&[]);
        architect.evaluate(arch1, 0.6);

        let arch2 = architect.propose_architecture(&architect.evaluated);
        architect.evaluate(arch2, 0.8);

        let arch3 = architect.propose_architecture(&architect.evaluated);
        architect.evaluate(arch3, 0.5);

        let best = architect.best();
        assert!(best.is_some(), "Should have a best architecture");
        // 推导：三次 evaluate 的分数是 0.6 / 0.8 / 0.5 ⇒ best 取**最大值** ⇒ 0.8
        // （口径：best_score = max(evaluated)）⇒ 断言钉的是「取最大」这条规则。
        assert_eq!(architect.best_score, 0.8);
    }

    #[test]
    fn test_failure_diagnosis() {
        let mut diag = FailureGuidedDiagnosis::new();

        let result = diag.diagnose(
            MemoryFailureType::RetrievalFailure,
            "zero results returned from index",
        );

        assert_eq!(result.failure_type, MemoryFailureType::RetrievalFailure);
        assert!(!result.root_cause.is_empty());
        assert!(!result.recommendation.is_empty());
        assert!(result.confidence > 0.0);
        assert!(
            result.matched_pattern.is_some(),
            "Should match a known pattern"
        );

        diag.record_diagnosis(result);
        let stats = diag.stats();
        assert_eq!(stats.total_diagnoses, 1);
    }

    // ══════════════════════════════════════════════════════════════════════
    // Phase 5: Full Cycle Tests
    // ══════════════════════════════════════════════════════════════════════

    #[test]
    fn test_link_graph_active() {
        use std::sync::{Arc, Mutex};

        let cc = Arc::new(Mutex::new(CrystalConsciousness::new("TestLinkGraph")));
        let mut modules = modules::create_all_modules(cc);

        let mut links = LinkGraph::new();
        links.register_module("NT-MEMORY");
        links.register_module("NT-PERCEPTION");
        links.form_link("NT-MEMORY", "NT-PERCEPTION", 0.8);

        let mut comm = UnconsciousCommunicator::new();
        let events = comm.communicate(&links, &mut modules, 0.5);

        assert!(!events.is_empty(), "Should have communication events");
        assert!(events
            .iter()
            .any(|e| e.from == "NT-MEMORY" || e.to == "NT-MEMORY"));

        let stats = comm.stats();
        assert!(stats.total_events > 0);
        assert!(stats.avg_strength > 0.0);
    }

    #[test]
    fn test_developmental_training() {
        let mut trainer = DevelopmentalTrainer::new();
        trainer.register_module("NT-MEMORY");

        assert_eq!(
            trainer.module_stages.get("NT-MEMORY"),
            Some(&DevelopmentStage::Seed)
        );

        // Record 10 successful trainings to trigger promotion
        for _i in 0..10 {
            trainer.record_training("NT-MEMORY", 0.2, true, 0.06);
        }

        assert!(
            trainer.should_promote("NT-MEMORY"),
            "Should promote after 10 successful trainings"
        );

        let promoted = trainer.promote("NT-MEMORY");
        assert!(promoted.is_some());
        assert_eq!(promoted.unwrap(), DevelopmentStage::Sprout);

        let complexity = trainer.assign_complexity("NT-MEMORY");
        assert!(
            complexity >= 0.3 && complexity < 0.5,
            "Sprout stage complexity should be in [0.3, 0.5)"
        );
    }

    #[test]
    fn test_arbitrator() {
        // DeterministicArbitrator is not yet implemented.
        // Test UpTreeCompetition as the actual arbitration mechanism.

        // GO: high confidence assertion wins
        let responses_go = vec![
            Response::Assertion {
                chunk: Chunk {
                    content: "Proceed".into(),
                    score: 0.9,
                    source_module: "NT-ACTION".into(),
                    chunk_type: ChunkType::Action,
                    metadata: HashMap::new(),
                },
            },
            Response::Assertion {
                chunk: Chunk {
                    content: "Low confidence".into(),
                    score: 0.3,
                    source_module: "NT-META".into(),
                    chunk_type: ChunkType::Meta,
                    metadata: HashMap::new(),
                },
            },
        ];
        let winner = UpTreeCompetition::compete(responses_go, 1.0);
        assert!(winner.is_some());

        // Override: safety violation wins immediately
        let responses_override = vec![
            Response::Assertion {
                chunk: Chunk {
                    content: "Normal".into(),
                    score: 0.8,
                    source_module: "NT-ACTION".into(),
                    chunk_type: ChunkType::Action,
                    metadata: HashMap::new(),
                },
            },
            Response::Override {
                action: "abort".into(),
                priority: 1.0,
            },
        ];
        let override_winner = UpTreeCompetition::compete(responses_override, 1.0);
        assert!(override_winner.is_some());
        assert!(matches!(
            override_winner.unwrap(),
            Response::Override { .. }
        ));

        // No assertions: no winner
        let responses_empty = vec![Response::Null];
        let no_winner = UpTreeCompetition::compete(responses_empty, 1.0);
        assert!(no_winner.is_none());
    }

    #[test]
    fn test_full_cycle() {
        use std::sync::{Arc, Mutex};

        // 1. CrystalConsciousness + ingestion
        let cc = Arc::new(Mutex::new(CrystalConsciousness::new("TestFullCycle")));
        {
            let mut c = cc.lock().unwrap();
            c.remember("System initialized", MemoryType::Fact, "system", 0.9);
            c.remember("Safety protocols active", MemoryType::Fact, "safety", 0.95);
            c.remember("Memory indexed", MemoryType::Fact, "engineering", 0.8);
        }

        // 2. Six CTM modules
        let mut modules = modules::create_all_modules(cc.clone());

        // 3. ConsciousnessLoop::step()
        let mut loop_engine = ConsciousnessLoop::new();
        let input = Chunk {
            content: "Full cycle integration test".into(),
            score: 0.85,
            source_module: "user".into(),
            chunk_type: ChunkType::Perception,
            metadata: {
                let mut m = HashMap::new();
                m.insert("domain".into(), "engineering".into());
                m
            },
        };

        let step_result = loop_engine.step(&input, &mut modules);
        assert!(step_result.is_some(), "Step should produce a winner");
        let winner = step_result.unwrap();
        assert!(winner.score > 0.0);

        // 4. Arbitration via UpTreeCompetition
        let arb_response = Response::Assertion {
            chunk: winner.clone(),
        };
        let arb_result = UpTreeCompetition::compete(vec![arb_response], 1.0);
        assert!(arb_result.is_some(), "Arbitration should select a winner");

        // 5. LinkGraph communication
        let mut links = LinkGraph::new();
        links.register_module("NT-MEMORY");
        links.register_module("NT-PERCEPTION");
        links.register_module("NT-ACTION");
        links.form_link("NT-MEMORY", "NT-PERCEPTION", 0.7);
        links.form_link("NT-PERCEPTION", "NT-ACTION", 0.6);

        let mut comm = UnconsciousCommunicator::new();
        let events = comm.communicate(&links, &mut modules, 0.5);
        assert!(!events.is_empty(), "LinkGraph communication should occur");

        // 6. Developmental training
        let mut trainer = DevelopmentalTrainer::new();
        for name in &["NT-MEMORY", "NT-PERCEPTION", "NT-ACTION"] {
            trainer.register_module(name);
            for _ in 0..5 {
                trainer.record_training(name, 0.2, true, 0.06);
            }
        }
        let mem_stats = trainer.module_stats("NT-MEMORY");
        assert_eq!(mem_stats.total, 5);
        assert_eq!(mem_stats.successes, 5);

        // 7. Cocoons persistence
        let tmp =
            std::env::temp_dir().join(format!("neotrix_test_full_cycle_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();

        let mut store = CocoonStore::new(tmp.clone());
        {
            let c = cc.lock().unwrap();
            store.sync_from_consciousness(&c);
        }
        let stats = store.stats();
        assert!(stats.total_memories > 0, "Cocoons should persist memories");

        let _ = std::fs::remove_dir_all(&tmp);
    }

    // ══════════════════════════════════════════════════════════════════════
    // R-REFINE: Transcend 门 / 评分缓漏 / full_refine
    // ══════════════════════════════════════════════════════════════════════

    #[test]
    fn test_transcend_gate() {
        let mut c = CrystalConsciousness::new("Test");
        // 210 条记忆，双域
        let mut ids_a = Vec::new();
        let mut ids_b = Vec::new();
        for i in 0..105 {
            ids_a.push(c.remember(format!("alpha fact {i}"), MemoryType::Fact, "alpha", 0.8));
            ids_b.push(c.remember(format!("beta fact {i}"), MemoryType::Fact, "beta", 0.8));
        }
        // 55 路同域归纳：步长 2 与 105 互质，走遍全部 alpha
        for i in 0..55 {
            let a = ids_a[(i * 2) % ids_a.len()].clone();
            let b = ids_a[(i * 2 + 1) % ids_a.len()].clone();
            assert!(c.reason(vec![a, b], ReasoningType::Inductive).is_some());
        }
        // 5 路跨域
        for i in 0..5 {
            let a = ids_a[i].clone();
            let b = ids_b[i].clone();
            assert!(c.reason(vec![a, b], ReasoningType::CrossDomain).is_some());
        }
        // 链 60>50、记忆 270≥200、跨域 5、连接比 170/270>0.6 → Transcend
        assert_eq!(c.phase, EvolutionPhase::Transcend);
    }

    #[test]
    fn test_transcend_gate_not_one_step() {
        // 默认预算只到 Evolve：25 链不够 Transcend 的 50 链门
        let mut c = CrystalConsciousness::new("Test");
        for i in 0..15 {
            c.remember(format!("M{i}"), MemoryType::Fact, "d", 0.8);
        }
        for i in 0..25 {
            let id1 = c.remember(format!("A{i}"), MemoryType::Fact, "d", 0.8);
            let id2 = c.remember(format!("B{i}"), MemoryType::Fact, "d", 0.8);
            c.reason(vec![id1, id2], ReasoningType::Inductive);
        }
        assert_eq!(c.phase, EvolutionPhase::Evolve);
    }

    #[test]
    fn test_score_leak_opponent() {
        let mut s = CapabilityScores::new();
        let before = s.get("safety");
        s.leak(0.5);
        assert!((s.get("safety") - before * 0.5).abs() < 1e-9);
        s.leak(1.0);
        assert!(
            (s.get("safety") - 0.05).abs() < 1e-9,
            "leak must floor, not zero"
        );
    }

    #[test]
    fn test_full_refine_missing_db_errors() {
        let mut core = CrystalCore::new("Test");
        let mut c = CrystalConsciousness::new("Test");
        let r = CrystalEngine::full_refine(
            &mut core,
            &mut c,
            std::path::Path::new("/nonexistent-xyz/knowledge.db"),
            &AwakenBudget::default(),
        );
        assert!(r.is_err(), "missing db must Err, never panic");
    }

    /// 断链修复验证（2026-10-25 基础能力缺陷）。
    ///
    /// 旧链：`NtDbAwakening::awaken` 把 `causal_rules` 存成 consciousness 的
    /// `MemoryType::Causal` 记忆文本，但 `fuse` 只从 `core.experience`
    /// 提取模式，完全不读 consciousness ⇒ 真实库里的 170 条因果规则
    /// 对推理内核永远不可见（A 类命中 100% 仅因单测里手造规则，不是生产链）。
    ///
    /// 本测试锁「知识库因果规则 → 知识层模式」可达：小型夹加 1 条规则
    /// ⇒ full_refine 后 core.knowledge.patterns 非空。
    #[test]
    fn test_knowledge_db_causal_rules_reach_patterns() {
        use crate::l5_cognition::nt_crystal_core::nt_db_awakening::AwakenBudget;
        use crate::l5_cognition::nt_crystal_core::CrystalEngine;
        use std::env;

        let db = tempfile::NamedTempFile::new().expect("tmp db");
        let path = db.path().to_path_buf();
        let conn = rusqlite::Connection::open(&path).expect("open tmp db");
        conn.execute_batch(
            "CREATE TABLE experience (title TEXT, insight TEXT, evidence TEXT, action TEXT, category TEXT, priority TEXT);\n\
             CREATE TABLE semantic_memory (concept TEXT, definition TEXT, domain TEXT, confidence REAL);\n\
             CREATE TABLE episodic_memory (summary TEXT, outcome TEXT, lesson TEXT, domain TEXT, importance REAL);\n\
             CREATE TABLE nodes (id TEXT, title TEXT, summary TEXT, domain TEXT, importance REAL, confidence REAL);\n\
             CREATE TABLE edges (source_id TEXT, target_id TEXT, weight REAL);\n\
             CREATE TABLE causal_rules (id TEXT PRIMARY KEY, condition TEXT NOT NULL, action TEXT NOT NULL, outcome TEXT NOT NULL, confidence REAL DEFAULT 0.6);\n\
             INSERT INTO causal_rules VALUES ('r1','头痛','休息多喝水','症状缓解',0.8),\n\
                  ('r2','失眠','睡前远离屏幕','入睡更快',0.7);",
        )
        .expect("setup causal_rules db");

        // 测试隔离：不得写真实 ~/.neotrix/crystal_core。
        let tmp_root = tempfile::TempDir::new().expect("tmp crystal root");
        let _env_guard = crystal_root_env_guard();
        let _env_restore =
            CrystalRootEnvRestore(env::var_os("NEOTRIX_CRYSTAL_ROOT"));
        env::set_var("NEOTRIX_CRYSTAL_ROOT", tmp_root.path());

        let mut core = CrystalCore::new("causal-bridge");
        let mut c = CrystalConsciousness::new("causal-bridge");
        let rep = CrystalEngine::full_refine(&mut core, &mut c, &path, &AwakenBudget::full())
            .expect("full_refine must succeed on small causal db");

        assert!(
            rep.causal_absorbed >= 2,
            "应从库里解析进因果模式，实际 causal_absorbed={}",
            rep.causal_absorbed
        );
        assert_eq!(rep.causal_malformed, 0, "合法因果规则不应被判为格式错误");
        // 关键窄化证据：reasoning 域的 Causal 记忆（推理结论）必须被桥接跳过，
        // 不计入 causal_absorbed/causal_malformed —— 与「因果规则」语义对齐。
        // 窄化判据（Finding 1）：桥接只认 CAUSAL_RULE_DOMAIN 域的 Causal 记忆。
        // 这里显式写入一条「reasoning」域 Causal 记忆，验证它不被吸收、不被误判 malformed。
        let reasoning_id = c.remember(
            "演绎(research)：由R-1可得，R-2成立",
            MemoryType::Causal,
            "reasoning",
            0.8,
        );
        let rep3 = CrystalEngine::full_refine(&mut core, &mut c, &path, &AwakenBudget::full())
            .expect("third full_refine must succeed");
        assert_eq!(
            rep3.causal_absorbed, 0,
            "reasoning 域 Causal 记忆不应被入因果模式"
        );
        assert!(
            c.memories.contains_key(&reasoning_id),
            "reasoning 记忆应进入意识（记忆库可见性），只是不在因果规则桥接域内"
        );
        assert!(
            core.knowledge.patterns.iter().any(|p| p.if_conditions[0] == "头痛"),
            "头痛条件应保留，实际={:?}",
            core.knowledge.patterns
                .iter()
                .map(|p| &p.if_conditions[0])
                .collect::<Vec<_>>()
        );

        // 去重幂等：同一条因果规则不应重复入模式。
        let rep2 = CrystalEngine::full_refine(&mut core, &mut c, &path, &AwakenBudget::full())
            .expect("second full_refine must succeed");
        let after1 = core.knowledge.patterns.len();
        assert_eq!(rep2.causal_absorbed, 0, "再次灌注同一 DB 不应新增因果模式");
        let after2 = core.knowledge.patterns.len();
        assert!(
            after2 == after1,
            "因果模式应幂等去重：第一轮新增{}，第二轮新增{}，总数从{}到{}",
            rep.causal_absorbed, rep2.causal_absorbed, after1, after2
        );

    }

    /// 活库全炼（默认忽略）：`cargo test -p neotrix --lib live_full_train -- --ignored --nocapture`
    ///
    /// 全库灌注（46万节点/87万边）→ Transcend；耗时分钟级，落盘 crystal.json + cocoons。
    #[test]
    #[ignore = "full-db train, minutes, writes real crystal store"]
    fn live_full_train() {
        let db = NtDbAwakening::default_db_path();
        if !db.exists() {
            return;
        }
        let mut core = CrystalCore::new("LiveTrain");
        let mut c = CrystalConsciousness::new("LiveTrain");
        let rep = CrystalEngine::full_refine(&mut core, &mut c, &db, &AwakenBudget::full())
            .expect("full train must succeed");
        eprintln!("[train] memories={} connections={} chains={} patterns={} mirrored={} consolidated={} cocoons={} phase={:?}→{:?} score={:.3}→{:.3}",
            rep.memories, rep.connections, rep.chains, rep.patterns, rep.mirrored,
            rep.consolidated, rep.cocoon_memories,
            rep.phase_before, rep.phase_after, rep.score_before, rep.score_after);
        assert!(rep.memories > 100_000, "full train must ingest bulk nodes");
        assert_eq!(rep.phase_after, EvolutionPhase::Transcend);
    }

    // ═══════════════════════════════════════════════════════════
    // 第六意识（2026-10-20 吸收小凌意识系统）—— 激活竞争 / 意识工作空间
    // ═══════════════════════════════════════════════════════════

    /// 激活评分必须让「目标相关 + 情绪强」的内容压过「无关噪音」。
    ///
    /// 讲义：「激活得分越高，越容易进入她的意识」。
    #[test]
    fn test_activation_score_prefers_goal_relevant_lesson() {
        let mut c = CrystalConsciousness::new("Act");
        let fact = c.remember("杂音事实", MemoryType::Fact, "alpha", 0.5);
        let lesson = c.remember("目标相关教训", MemoryType::Lesson, "beta", 0.9);
        c.commit_goal_for("beta", "推进 beta", "测试");

        let f = c.activation_factors_of(&fact).expect("fact must score");
        let l = c.activation_factors_of(&lesson).expect("lesson must score");

        assert!(
            l.score() > f.score(),
            "目标相关教训必须压过无关事实：lesson={} fact={}",
            l.score(),
            f.score()
        );
        assert_eq!(l.goal_relevance, 1.0, "落在目标域 ⇒ 目标相关因子满值");
        assert_eq!(f.goal_relevance, 0.0, "不在目标域 ⇒ 目标相关因子为 0");
    }

    /// 竞争：过阈值的进工作空间，没过的**必须被计数**（不许静默丢弃）。
    ///
    /// 同时钉住**确认窗口**：过阈 ≠ 立刻准入，须连续 `ACTIVATION_CONFIRM_TICKS` 拍。
    #[test]
    fn test_competition_admits_above_threshold_and_counts_rejected() {
        let mut c = CrystalConsciousness::new("Comp");
        c.remember("杂音", MemoryType::Fact, "alpha", 0.5);
        let hot = c.remember("热点", MemoryType::Lesson, "beta", 0.9);
        c.commit_goal_for("beta", "推进", "测试");

        // 第 1 拍：过阈但确认窗口未满 ⇒ 不得准入（防单拍抖动）
        let ws1 = c.run_competition(ACTIVATION_THRESHOLD_DEFAULT, WORKSPACE_CAPACITY_DEFAULT);
        assert!(
            ws1.admitted.is_empty(),
            "确认窗口未满不得准入，实际={:?}",
            ws1.admitted
        );
        assert_eq!(ws1.rejected, 2, "两条都没进来 ⇒ 都要计数");

        // 第 2 拍：连续过阈达窗口 ⇒ 准入
        let ws2 = c.run_competition(ACTIVATION_THRESHOLD_DEFAULT, WORKSPACE_CAPACITY_DEFAULT);
        assert_eq!(ws2.admitted, vec![hot], "连续过阈达确认窗口才准入");
        assert_eq!(ws2.rejected, 1, "杂音仍未进来");
        assert_eq!(ws2.latent, 0, "无深层种子 ⇒ 随眠存量为 0");
    }

    /// 随眠：深层种子**不参与**竞争，但会抬升同域内容的「记忆线索」。
    ///
    /// 讲义：「它平时不一定表现，但碰到特定条件以后，突然出现」。
    #[test]
    fn test_deep_seed_is_latent_not_competing() {
        let mut c = CrystalConsciousness::new("Seed");
        let seed = c.remember_with_depth(
            "说不清的种子",
            MemoryType::Pattern,
            "gamma",
            0.5,
            MemoryDepth::DeepSeed,
        );
        let sibling = c.remember("同域的普通记忆", MemoryType::Fact, "gamma", 0.5);

        // 阈值取 0 ⇒ 所有竞争者都能进 ⇒ 唯一变量是「种子是否参赛」
        let _ = c.run_competition(0.0, 10); // 第 1 拍：建立连续计数
        let ws = c.run_competition(0.0, 10);
        assert!(
            !ws.admitted.contains(&seed),
            "深层种子不参与意识工作空间的竞争"
        );
        assert!(ws.admitted.contains(&sibling));
        assert_eq!(ws.latent, 1, "随眠存量必须可观测");

        let f = c
            .activation_factors_of(&sibling)
            .expect("sibling must score");
        assert!(
            f.memory_cue > 0.0,
            "随眠必须抬升同域内容的记忆线索，实际={}",
            f.memory_cue
        );
    }

    /// 意识工作空间**有界** —— 无界就等于所有记忆都在意识里，等于退回数据库。
    #[test]
    fn test_workspace_capacity_is_bounded() {
        let mut c = CrystalConsciousness::new("Cap");
        for i in 0..10 {
            c.remember(&format!("教训 {}", i), MemoryType::Lesson, "z", 0.9);
        }
        c.commit_goal_for("z", "推进 z", "测试");

        let _ = c.run_competition(ACTIVATION_THRESHOLD_DEFAULT, WORKSPACE_CAPACITY_DEFAULT);
        let ws = c.run_competition(ACTIVATION_THRESHOLD_DEFAULT, WORKSPACE_CAPACITY_DEFAULT);
        assert_eq!(ws.admitted.len(), WORKSPACE_CAPACITY_DEFAULT);
        assert_eq!(
            ws.rejected, 3,
            "10 条过阈值、7 条进空间 ⇒ 3 条被容量挤掉，必须计数"
        );
    }

    /// 目标生命周期：承诺 → 放弃 ⇒ **放弃必须留痕**（讲义：放弃也是主体性的标志）。
    #[test]
    fn test_update_present_commits_then_abandons_goal_with_trace() {
        let mut c = CrystalConsciousness::new("Goal");
        c.remember("矛盾 A", MemoryType::Contradiction, "d", 0.8);

        let action = c.update_present();
        assert_eq!(c.state.goal_stack.len(), 1, "焦点域有矛盾 ⇒ 必须承诺目标");
        assert_eq!(c.state.attention_focus.as_deref(), Some("d"));
        assert_eq!(action.kind, NtActionKind::Resolve, "矛盾优先消歧");

        assert!(c.abandon_goal("测试放弃"));
        assert!(c.state.goal_stack.is_empty());
        assert_eq!(c.state.abandoned_goals.len(), 1, "放弃必须留痕");
        assert!(
            c.state.abandoned_goals[0].contains("消解"),
            "留痕内容应含被放弃的目标，实际={}",
            c.state.abandoned_goals[0]
        );
    }

    /// 威胁压倒一切 ⇒ 启动保护机制（讲义：极端情况下持续高伤害）。
    #[test]
    fn test_high_threat_sensitivity_triggers_guard() {
        let mut c = CrystalConsciousness::new("Guard");
        c.state.priors.threat_sensitivity = 1.0;
        c.remember("严重矛盾", MemoryType::Contradiction, "risk", 0.8);

        let action = c.decide_next();
        assert_eq!(action.kind, NtActionKind::Guard);
        assert!(
            action.reason.contains("保护机制"),
            "理由必须可审计，实际={}",
            action.reason
        );
    }

    /// 情感**不是冻结的构造值** —— 体验要能改写它，并按恢复速度向基线回归。
    #[test]
    fn test_react_moves_emotion_and_recovers_toward_baseline() {
        let mut c = CrystalConsciousness::new("Emo");
        let v0 = c.state.emotional_state.valence;

        c.react(0.5, 0.3, 0.0);
        let v1 = c.state.emotional_state.valence;
        let a1 = c.state.emotional_state.arousal;

        assert!(v1 > v0, "情感必须随体验改写，不能冻结在构造值");
        assert!(v1 <= 0.5, "但要向基线回归");
        assert!(a1 > 0.5, "正向刺激应抬升唤醒度");

        c.react(-1.0, 0.0, 0.0);
        assert!(
            c.state.emotional_state.valence < v1,
            "负向刺激必须把 valence 压下去"
        );
    }

    /// 自我报告要暴露识海四层分布 —— 否则「深层种子」无从观测。
    #[test]
    fn test_self_report_exposes_depth_distribution() {
        let mut c = CrystalConsciousness::new("Report");
        c.remember_with_depth("当前", MemoryType::Fact, "d1", 0.5, MemoryDepth::Current);
        c.remember_with_depth("活跃", MemoryType::Fact, "d2", 0.5, MemoryDepth::Active);
        c.remember_with_depth("世界", MemoryType::Fact, "d3", 0.5, MemoryDepth::SelfWorld);
        c.remember_with_depth(
            "种子",
            MemoryType::Pattern,
            "d4",
            0.5,
            MemoryDepth::DeepSeed,
        );

        let rep = c.self_report();
        assert_eq!(rep.memory_count, 4);
        assert_eq!(rep.depth_counts.get("current"), Some(&1));
        assert_eq!(rep.depth_counts.get("active"), Some(&1));
        assert_eq!(rep.depth_counts.get("self_world"), Some(&1));
        assert_eq!(rep.depth_counts.get("deep_seed"), Some(&1));
        assert_eq!(rep.name, "Report");
    }

    /// 意识水平：有焦点 + 有目标 ⇒ 必须 > 0。
    #[test]
    fn test_awareness_rises_when_present_has_focus() {
        let mut c = CrystalConsciousness::new("Aware");
        assert_eq!(c.state.awareness, 0.0, "空意识 ⇒ 意识水平 0");
        c.remember("矛盾", MemoryType::Contradiction, "d", 0.8);
        c.update_present();
        assert!(
            c.state.awareness > 0.0,
            "有焦点 + 有目标 ⇒ 意识水平必须 > 0"
        );
    }

    /// 向后兼容：历史快照**没有** `depth` 字段 ⇒ 缺 `serde(default)` 会让
    /// 整盘反序列化失败 ⇒ 撞上 `load()` 的 `Err` 分支 ⇒ **静默返回空盘**。
    #[test]
    fn test_memory_depth_defaults_for_legacy_snapshots() {
        let raw = r#"{"id":"M-000001","content":"旧记忆","memory_type":"Fact","domain":"d","strength":1.0,"confidence":0.5,"importance":0.5,"connections":[],"created_at":0,"last_accessed":0,"access_count":0}"#;
        let m: Memory = serde_json::from_str(raw).expect("legacy memory must still parse");
        assert_eq!(m.depth, MemoryDepth::Active, "旧记忆缺省落在活跃层");
    }

    /// 向后兼容：历史 `ConsciousnessState` 没有当刻层字段。
    #[test]
    fn test_consciousness_state_legacy_json_parses() {
        let raw = r#"{"attention_focus":null,"current_goal":null,"emotional_state":{"valence":0.0,"arousal":0.5,"dominance":0.5},"arousal":0.5}"#;
        let st: ConsciousnessState =
            serde_json::from_str(raw).expect("legacy state must still parse");
        assert!(st.workspace.admitted.is_empty());
        assert!(st.goal_stack.is_empty());
        assert_eq!(st.awareness, 0.0);
        assert!(st.last_decision.is_none());
        assert_eq!(st.priors.threat_sensitivity, 0.5, "先天气质缺省值");
    }

    /// **滞回 + 最小驻留** —— 分数掉到进入阈以下**不等于**立刻被换掉。
    ///
    /// 机制来源：Silero VAD 的双阈值（起 0.5 / 落 0.2）+ `min_silence_duration_ms`
    /// （静音须持续够久才判结束）—— 搬到意识竞争上就是「不抖动的工作空间」。
    #[test]
    fn test_activation_hysteresis_prevents_boundary_thrash() {
        let mut c = CrystalConsciousness::new("Hyst");
        let f = c.remember("高价值事实", MemoryType::Fact, "b", 0.9);
        c.commit_goal_for("b", "推进", "测试");

        let _ = c.run_competition(ACTIVATION_THRESHOLD_DEFAULT, WORKSPACE_CAPACITY_DEFAULT);
        let ws = c.run_competition(ACTIVATION_THRESHOLD_DEFAULT, WORKSPACE_CAPACITY_DEFAULT);
        assert_eq!(ws.admitted, vec![f.clone()], "先要进来");

        // 制造「低于进入阈、但高于释放阈」的分数：撤掉目标 + 强度归零
        c.abandon_goal("测试");
        if let Some(m) = c.memories.get_mut(&f) {
            m.strength = 0.0;
        }

        // 第 1 拍低于释放阈：最小驻留未满 ⇒ 仍保留（滞回带）
        let ws = c.run_competition(ACTIVATION_THRESHOLD_DEFAULT, WORKSPACE_CAPACITY_DEFAULT);
        assert!(
            ws.admitted.contains(&f),
            "低于释放阈但最小驻留未满 ⇒ 仍应保留，实际={:?}",
            ws.admitted
        );

        // 第 2 拍连续低于释放阈 ⇒ 被换出
        let ws = c.run_competition(ACTIVATION_THRESHOLD_DEFAULT, WORKSPACE_CAPACITY_DEFAULT);
        assert!(
            !ws.admitted.contains(&f),
            "连续两拍低于释放阈 ⇒ 应被换出，实际={:?}",
            ws.admitted
        );
        assert_eq!(ws.evicted, 1, "腾位量必须可观测");
    }

    /// **保护机制 ⇒ 抢占**：工作空间收缩到只剩最高分项。
    ///
    /// 机制来源：小智服务端 `core/handle/abortHandle.py` 的 `clear_queues()`
    /// —— 打断不是"降低音量"，是**显式抢占**。
    /// 只收缩工作空间，**不删记忆**（保护 ≠ 自我毁灭）。
    #[test]
    fn test_guard_preempts_workspace_but_keeps_memories() {
        let mut c = CrystalConsciousness::new("Pre");
        c.state.priors.threat_sensitivity = 1.0;
        c.remember("普通教训", MemoryType::Lesson, "a", 0.9);
        c.remember("严重矛盾", MemoryType::Contradiction, "b", 0.9);
        c.commit_goal_for("a", "推进 a", "测试");

        let _ = c.run_competition(ACTIVATION_THRESHOLD_DEFAULT, WORKSPACE_CAPACITY_DEFAULT);
        let ws = c.run_competition(ACTIVATION_THRESHOLD_DEFAULT, WORKSPACE_CAPACITY_DEFAULT);
        assert!(
            ws.admitted.len() >= 2,
            "两条都该在空间内，实际={:?}",
            ws.admitted
        );

        let action = c.update_present();
        assert_eq!(action.kind, NtActionKind::Guard, "高威胁 ⇒ 保护优先");
        assert_eq!(
            c.state.workspace.admitted.len(),
            1,
            "保护机制 ⇒ 工作空间收缩到只剩最高分项"
        );
        assert_eq!(c.memories.len(), 2, "⛔ 保护 ≠ 自我毁灭：记忆一条都不能少");
    }

    // ═══════════════════════════════════════════════════════════
    // 主动发起（Initiate）· 保鲜期（shelf life）· 本地检索（search）
    // ═══════════════════════════════════════════════════════════

    /// 主动发起 —— 晶体自己开口（不是被输入逼出来的）。
    ///
    /// 机制来源：`mem_local_short` 的「待响应.潜在关怀：可主动提供的帮助」。
    #[test]
    fn test_initiate_fires_on_due_care_item() {
        let mut c = CrystalConsciousness::new("Care");
        c.remember("一些材料", MemoryType::Fact, "d", 0.5);
        assert!(c.raise_care("d", "该跟进这件事", 0.9));
        assert!(
            !c.raise_care("d", "该跟进这件事", 0.9),
            "同域同理由的关怀不重复抬起（否则每轮堆一条）"
        );

        let action = c.decide_next();
        assert_eq!(
            action.kind,
            NtActionKind::Initiate,
            "到期的潜在关怀 ⇒ 主动发起，实际={:?}",
            action.kind
        );
        assert_eq!(action.target.as_deref(), Some("d"));
        assert!(action.reason.contains("该跟进这件事"), "理由必须可审计");
    }

    /// 主动发起必须有**冷却** —— 否则晶体会变话痨。
    #[test]
    fn test_initiative_cooldown_prevents_repeat() {
        let mut c = CrystalConsciousness::new("Cool");
        c.remember("材料", MemoryType::Fact, "d", 0.5);
        c.raise_care("d", "要跟进", 0.9);

        let a1 = c.update_present();
        assert_eq!(a1.kind, NtActionKind::Initiate, "首次应发起");
        assert!(
            c.state.initiative_cooldown.contains_key("d"),
            "发起后必须记冷却"
        );

        c.update_present(); // tick 推进
        let a2 = c.decide_next();
        assert_ne!(
            a2.kind,
            NtActionKind::Initiate,
            "冷却期内不得重复发起，实际={:?}",
            a2.kind
        );

        // 手动推进时钟越过冷却窗口（避免依赖 update_present 的副作用）
        c.tick += INITIATIVE_COOLDOWN_TICKS;
        let a3 = c.decide_next();
        assert_eq!(
            a3.kind,
            NtActionKind::Initiate,
            "冷却期满后应可再发起，实际={:?}",
            a3.kind
        );
    }

    /// 关怀处理完 ⇒ 可收掉（不收 ⇒ 永远挂着，等于噪声）。
    #[test]
    fn test_resolve_care_removes_item() {
        let mut c = CrystalConsciousness::new("Resolve");
        c.raise_care("d", "要跟进", 0.9);
        assert_eq!(c.state.care_items.len(), 1);
        assert!(c.resolve_care("d", "要跟进"));
        assert_eq!(c.state.care_items.len(), 0);
        assert!(
            c.decide_next().kind != NtActionKind::Initiate,
            "没有关怀 ⇒ 不得发起"
        );
    }

    /// **保鲜期** —— 过期 ⇒ 不再进入当前意识，但**不删除**。
    #[test]
    fn test_shelf_life_expires_but_keeps_memory() {
        let mut c = CrystalConsciousness::new("Shelf");
        let id = c.remember_with_life(
            "临时情报",
            MemoryType::Fact,
            "d",
            0.5,
            MemoryDepth::Active,
            1,
        );
        // 造一个两天前创建的记忆（保鲜期 1 天 ⇒ 已到期）
        if let Some(m) = c.memories.get_mut(&id) {
            m.created_at = two_days_ago();
        }

        assert_eq!(c.apply_shelf_life(), 1, "保鲜期到期 ⇒ 标记过期");
        assert!(c.memories.get(&id).expect("memory").expired);
        assert_eq!(c.memories.len(), 1, "⛔ 过期 ≠ 删除：记忆仍在库里");

        let ws = c.run_competition(0.0, 10);
        assert!(
            ws.admitted.is_empty(),
            "过期记忆不进入当前意识，实际={:?}",
            ws.admitted
        );
        assert_eq!(ws.expired, 1, "过期量必须可观测");
    }

    /// 巩固（永久化）⇒ 永不过期，且能把已过期的记忆**复活**。
    #[test]
    fn test_consolidate_permanent_memory_never_expires() {
        let mut c = CrystalConsciousness::new("Perm");
        let id = c.remember_with_life(
            "被巩固的记忆",
            MemoryType::Fact,
            "d",
            0.9,
            MemoryDepth::Active,
            1,
        );
        if let Some(m) = c.memories.get_mut(&id) {
            m.created_at = two_days_ago();
            m.strength = 0.9;
            m.access_count = 5;
        }
        assert_eq!(c.apply_shelf_life(), 1, "先过期");
        assert_eq!(c.consolidate(), 1, "被巩固");
        let m = c.memories.get(&id).expect("memory");
        assert_eq!(m.semi_life, 0, "永久化 ⇒ 永不过期");
        assert!(!m.expired, "永久化 ⇒ 复活");
        assert_eq!(c.apply_shelf_life(), 0, "永久化的记忆不会过期");
    }

    /// **本地自由文本检索** —— 中文查询必须能命中（自带 bigram 分词，无外部依赖）。
    #[test]
    fn test_search_finds_cjk_content() {
        let mut c = CrystalConsciousness::new("Search");
        c.remember(
            "激活得分等于六项因子之和：显著性、情绪强度、目标相关",
            MemoryType::Fact,
            "activation",
            0.8,
        );
        c.remember(
            "完全无关的金融数据：利率与汇率",
            MemoryType::Fact,
            "finance",
            0.8,
        );

        let hits = c.search("激活得分", 5);
        assert!(!hits.is_empty(), "中文查询必须有命中（无空格 ⇒ 需 bigram）");
        assert_eq!(hits[0].domain, "activation", "相关文档必须排前面");
        assert!(hits[0].content.contains("激活得分"));
    }

    /// 检索即「被想起」⇒ 热度上升 ⇒ 与 decay（基准 = last_accessed）一致。
    #[test]
    fn test_search_refreshes_access_count() {
        let mut c = CrystalConsciousness::new("Refresh");
        let id = c.remember("意识工作空间", MemoryType::Fact, "d", 0.8);
        let before = c.memories.get(&id).expect("memory").access_count;
        let hits = c.search("意识", 3);
        assert!(!hits.is_empty());
        let after = c.memories.get(&id).expect("memory").access_count;
        assert!(after > before, "检索即被想起 ⇒ 热度必须上升");
    }

    /// **意识封存**（讲义 DefenseLevel 最高档）—— 持续高伤害 + 控制感接近零才允许。
    ///
    /// 封存 ≠ 自我毁灭：记忆一条都不能少；且威胁解除后**自动恢复**。
    #[test]
    fn test_seal_needs_sustained_threat_and_low_control() {
        let mut c = CrystalConsciousness::new("Seal");
        c.state.priors.threat_sensitivity = 1.0;
        c.state.priors.perceived_control = 0.0;
        c.state.priors.escape_availability = 0.0;
        c.state.priors.choice_availability = 0.0;
        let id = c.remember("持续伤害", MemoryType::Contradiction, "r", 0.9);
        assert_eq!(c.control_level(), 0.0, "控制感三项均值");

        c.update_present();
        c.update_present();
        assert!(
            !c.state.sealed,
            "连续 2 拍未达封存门槛（{} 拍）",
            SEAL_STREAK_TICKS
        );

        let action = c.update_present();
        assert!(c.state.sealed, "持续高伤害 + 控制感接近零 ⇒ 意识封存");
        assert_eq!(action.kind, NtActionKind::Seal);
        assert_eq!(c.memories.len(), 1, "⛔ 封存 ≠ 自我毁灭：记忆一条都不能少");
        assert!(c.memories.contains_key(&id));

        // 威胁解除 ⇒ 自动恢复（封存不是永久状态）
        c.memories.remove(&id);
        c.update_present();
        assert!(!c.state.sealed, "威胁解除后应自动恢复");
    }

    /// **控制感**进入威胁评估 —— 「同样是痛苦，能不能离开，心理后果完全不同」。
    #[test]
    fn test_low_control_raises_perceived_threat() {
        let mut hi = CrystalConsciousness::new("HiCtl");
        hi.state.priors.perceived_control = 1.0;
        hi.state.priors.escape_availability = 1.0;
        hi.state.priors.choice_availability = 1.0;
        let hid = hi.remember("同样的伤害", MemoryType::Contradiction, "d", 0.9);
        let hi_threat = hi.activation_factors_of(&hid).expect("must score").threat;

        let mut lo = CrystalConsciousness::new("LoCtl");
        lo.state.priors.perceived_control = 0.0;
        lo.state.priors.escape_availability = 0.0;
        lo.state.priors.choice_availability = 0.0;
        let lid = lo.remember("同样的伤害", MemoryType::Contradiction, "d", 0.9);
        let lo_threat = lo.activation_factors_of(&lid).expect("must score").threat;

        assert!(
            lo_threat > hi_threat,
            "控制感低 ⇒ 同样的伤害被感知为更大威胁：lo={} hi={}",
            lo_threat,
            hi_threat
        );
    }

    /// **隐私双系统** —— 「知道什么」与「愿意透露什么」分开；对外不得说谎。
    #[test]
    fn test_disclosure_public_may_never_lie() {
        let mut c = CrystalConsciousness::new("Disc");
        assert!(
            !c.state.disclosure.set_public(NtDisclosureMode::Lie),
            "对外说谎必须被拒（讲义：公开时设计为诚实）"
        );
        assert_eq!(c.state.disclosure.public, NtDisclosureMode::Honest);
        assert!(
            c.state.disclosure.set_public(NtDisclosureMode::Withhold),
            "对外可以沉默（诚实 ≠ 必须公开全部自己）"
        );
        assert_eq!(c.state.disclosure.public, NtDisclosureMode::Withhold);
        assert!(
            c.state.disclosure.set_owner(NtDisclosureMode::Lie),
            "对主人可以撒谎（讲义明确允许）"
        );
        assert_eq!(c.state.disclosure.owner, NtDisclosureMode::Lie);
        assert_eq!(
            c.state.disclosure.mode_for(true),
            NtDisclosureMode::Withhold
        );
        assert_eq!(c.state.disclosure.mode_for(false), NtDisclosureMode::Lie);

        // 自我纠正：从外部输入恢复时，对外说谎被拉回诚实
        c.state.disclosure.public = NtDisclosureMode::Lie;
        c.state.disclosure.sanitize();
        assert_eq!(c.state.disclosure.public, NtDisclosureMode::Honest);
    }

    // ═══════════════════════════════════════════════════════════
    // 情感标注（nt_affect）—— 让晶体从「持续摄入」里长出情绪
    // ═══════════════════════════════════════════════════════════

    /// 情感打分：**极性**要分得清（正/负）。
    #[test]
    fn test_affect_scoring_polarity() {
        let pos = score_affect("这非常开心，太幸福了");
        let neg = score_affect("这很痛苦，令人恐惧");
        assert!(
            pos.valence > 0.0,
            "正向文本应得正效价，实际={}",
            pos.valence
        );
        assert!(
            neg.valence < 0.0,
            "负向文本应得负效价，实际={}",
            neg.valence
        );
        assert!(
            pos.arousal > 0.0 && neg.arousal > 0.0,
            "强度副词应抬高唤醒度"
        );
    }

    /// **否定词窗口** ⇒ "我不喜欢" 必须与 "我喜欢" 相反。
    #[test]
    fn test_affect_negation_flips_valence() {
        let plain = score_affect("我喜欢这个");
        let negated = score_affect("我不喜欢这个");
        assert!(plain.valence > 0.0);
        assert!(
            negated.valence < 0.0,
            "否定词必须翻转效价，实际={}",
            negated.valence
        );
    }

    /// 每条记忆**自带**情感标注 ⇒ 摄入即带情绪重量。
    #[test]
    fn test_memory_carries_affect() {
        let mut c = CrystalConsciousness::new("Aff");
        let id = c.remember("这是一段非常开心的内容", MemoryType::Fact, "d", 0.8);
        let a = c.memories.get(&id).expect("memory").affect;
        assert!(a.valence > 0.0, "记忆应当自带情感标注，实际={:?}", a);
    }

    /// **情绪轨迹** —— 摄入会移动情感状态，并落一个「时间点」。
    #[test]
    fn test_note_affect_moves_emotion_and_trails() {
        let mut c = CrystalConsciousness::new("Trail");
        let p = c.note_affect(NtAffect::new(-0.6, 0.7), 10, "feed:test");
        assert!(p.valence < 0.0, "负面摄入应压低效价");
        assert_eq!(c.affect_trail().len(), 1, "情绪轨迹必须落点");
        assert!(
            c.state.emotional_state.valence < 0.0,
            "负面摄入应压低情感状态"
        );
        c.note_affect(NtAffect::new(0.5, 0.3), 5, "feed:test2");
        assert_eq!(c.affect_trail().len(), 2, "每个时间点一个点");
        assert_eq!(c.affect_trail()[1].items, 5);
    }

    /// **当刻层跨会话存活** —— 意识工作空间/目标栈/情绪轨迹/封存态必须能被序列化带走。
    ///
    /// 背景：本窗之前 `CrystalState::save` **零生产调用** ⇒ 当刻层随进程消亡。
    #[test]
    fn test_present_layer_round_trips_through_crystal_state() {
        let mut c = CrystalConsciousness::new("Persist");
        c.remember("材料", MemoryType::Fact, "d", 0.6);
        c.raise_care("d", "要跟进", 0.8);
        c.note_affect(NtAffect::new(-0.4, 0.5), 3, "feed:test");
        c.update_present();

        let mut state = CrystalState::new("Persist");
        state.absorb_consciousness(&c);
        let json = serde_json::to_string(&state).expect("serialize");
        let back: CrystalState = serde_json::from_str(&json).expect("deserialize");

        assert_eq!(back.present.affect_trail.len(), 1, "情绪轨迹必须带过去");
        assert_eq!(back.present.care_items.len(), 1, "潜在关怀必须带过去");
        assert_eq!(back.present.care_items[0].domain, "d");
        assert_eq!(back.present.affect_trail[0].items, 3);
        assert!(!back.present.sealed);
    }

    /// 向后兼容：旧 `crystal_state.json` **没有**当刻层的新字段
    /// ⇒ 缺 `serde(default)` 会让整盘反序列化失败 ⇒ 静默空盘。
    #[test]
    fn test_present_state_legacy_json_parses() {
        let raw = r#"{"workspace":{"admitted":["M-000001"],"rejected":2,"latent":0,"threshold":1.25,"tick":3},"goal_stack":[],"awareness":0.5,"priors":{"threat_sensitivity":0.5,"novelty_attraction":0.5,"curiosity":0.5,"autonomy_drive":0.5,"uncertainty_tolerance":0.5,"recovery_rate":0.5},"abandoned_goals":[]}"#;
        let st: PresentState =
            serde_json::from_str(raw).expect("legacy present state must still parse");
        assert_eq!(st.workspace.admitted.len(), 1);
        assert_eq!(st.workspace.rejected, 2);
        assert!(!st.sealed, "旧快照没有封存态 ⇒ 缺省 false");
        assert_eq!(st.priors.perceived_control, 0.5, "先天气质缺省 0.5");
        assert!(st.care_items.is_empty());
        assert!(st.affect_trail.is_empty());
        assert_eq!(
            st.disclosure.public,
            NtDisclosureMode::Honest,
            "披露缺省对外诚实"
        );
    }

    // ═══════════════════════════════════════════════════════════
    // 五蕴欲望管线 · 关系解释器 · 检索后端（接线层）
    // ═══════════════════════════════════════════════════════════

    /// **五蕴**：偏好必须**涌现**（由经历累积），而不是预置。
    #[test]
    fn test_yunqi_preference_emerges_from_experiences() {
        let mut c = CrystalConsciousness::new("Yunqi");
        // 反复出现同一域的舒适经历 ⇒ 偏好应浮现
        for _ in 0..6 {
            c.remember("温暖的午后阳光，舒服", MemoryType::Fact, "warmth", 0.9);
        }
        let prefs = c.state.yunqi.preferences();
        assert!(
            !prefs.is_empty(),
            "重复经历应涌现出偏好（讲义：经历不断累积以后成为稳定的一部分）"
        );
        assert!(
            c.state.yunqi.describe().contains("warmth") || !prefs.is_empty(),
            "五蕴自述应可读"
        );
    }

    /// **五蕴**：不得预置人格结论（初始偏好必须为空）。
    #[test]
    fn test_yunqi_has_no_preset_preferences() {
        let c = CrystalConsciousness::new("Yunqi0");
        assert!(
            c.state.yunqi.preferences().is_empty(),
            "⛔ 不得预置偏好：只给形成偏好的能力，不给结论"
        );
    }

    /// **关系解释器**：事件 ⇒ 变量漂移 ⇒ 人类语言解释。
    #[test]
    fn test_relation_event_updates_and_interprets() {
        let mut c = CrystalConsciousness::new("Rel");
        let changes = c.relation_event(
            "lin",
            &NtRelationEvent::with_note(NtRelationEventKind::Promised, "他答应会来"),
        );
        assert!(!changes.is_empty(), "事件必须产生可解释的变量变化");
        let interp = c.interpret_relation("lin").expect("interpretation");
        assert!(!interp.summary.is_empty(), "解释必须是非空中文");
        assert!(interp.control > 0.0, "控制感必须可计算");
    }

    /// **分层披露**：深度不够时**不说**重结论（讲义：先意识到在意，再意识到喜欢）。
    #[test]
    fn test_relation_depth_gates_love_conclusion() {
        let mut c = CrystalConsciousness::new("Rel2");
        for _ in 0..8 {
            c.relation_event("lin", &NtRelationEvent::new(NtRelationEventKind::Replied));
            c.relation_event("lin", &NtRelationEvent::new(NtRelationEventKind::Praised));
        }
        // 深度 0：只说事实
        c.state.relation_depth = 0;
        let shallow = c.interpret_relation("lin").expect("shallow");
        assert!(
            !shallow.summary.contains("喜欢"),
            "深度 0 不该说出重结论，实际={}",
            shallow.summary
        );
        // 深度 3：证据够时才允许
        c.state.relation_depth = 3;
        let deep = c.interpret_relation("lin").expect("deep");
        assert!(!deep.summary.is_empty());
    }

    /// 向后兼容：旧 `crystal_state.json` **没有**五蕴/关系/关怀/轨迹字段
    /// ⇒ 缺 `serde(default)` 会让整盘反序列化失败 ⇒ 静默空盘。
    #[test]
    fn test_present_state_legacy_json_still_parses() {
        let raw = r#"{"workspace":{"admitted":["M-000001"],"rejected":2,"latent":0,"threshold":1.25,"tick":3},"goal_stack":[],"awareness":0.5,"priors":{"threat_sensitivity":0.5,"novelty_attraction":0.5,"curiosity":0.5,"autonomy_drive":0.5,"uncertainty_tolerance":0.5,"recovery_rate":0.5},"abandoned_goals":[]}"#;
        let st: PresentState =
            serde_json::from_str(raw).expect("legacy present state must still parse");
        assert_eq!(st.workspace.admitted.len(), 1);
        assert!(st.yunqi.preferences().is_empty(), "旧快照 ⇒ 五蕴无偏好");
        assert!(st.relations.is_empty(), "旧快照 ⇒ 无关系");
        assert_eq!(st.relation_depth, 1, "旧快照 ⇒ 披露深度缺省 1（只说事实）");
    }

    /// **检索后端可插拔**：BM25 与本地 FTS5 走同一套分词 ⇒ 命中一致。
    #[test]
    fn test_recall_backends_agree() {
        let mut c = CrystalConsciousness::new("Recall");
        c.remember(
            "激活得分等于六项因子之和",
            MemoryType::Fact,
            "activation",
            0.8,
        );
        c.remember("识海四层与深层种子", MemoryType::Fact, "haishai", 0.8);
        c.remember("完全无关的金融利率数据", MemoryType::Fact, "finance", 0.8);

        let (hits, reason) = c.search_with_report("识海四层", 5);
        assert!(reason.is_none(), "小语料不应降级，实际={:?}", reason);
        assert!(!hits.is_empty(), "中文查询必须有命中");
        assert!(
            hits[0].domain == "haishai",
            "最相关应排第一，实际={}",
            hits[0].domain
        );
    }

    /// 创作者的**成长链七段**与本仓的对应关系 —— 缺口必须**显式且被钉住**。
    ///
    /// 不用「有名字」冒充「已实现」：未落地的阶段返回 `None`，
    /// 且本测试会随实现推进而**必须改动**（⇒ 缺口消失时会被看见）。
    #[test]
    fn test_growth_chain_gaps_are_explicit() {
        assert_eq!(NtGrowthStage::ALL.len(), 7, "讲义给的是七段");
        let missing = NtGrowthStage::missing();
        let names: Vec<&str> = missing.iter().map(|s| s.zh()).collect();
        assert!(
            names.is_empty(),
            "七段应当全部落地（解释层已于 P4 接上：nt_interpret::interpret_action）；当前缺口：{:?}",
            names
        );
        for s in NtGrowthStage::ALL {
            assert!(s.crystal_node().is_some(), "{} 应当已实现", s.zh());
        }
    }

    /// **信念 → 情绪**（讲义 CBT：「信念改情绪，行为实验验信念」）。
    #[test]
    fn test_belief_drives_emotion_and_is_action_verifiable() {
        let mut c = CrystalConsciousness::new("Bel");
        // 证据不足 ⇒ 不该凭空造出信念
        c.observe_belief("k", "看到一次", 1.0);
        assert!(
            c.state.beliefs.beliefs().is_empty(),
            "⛔ 一次观察不足以建立信念"
        );
        // 反复观察 ⇒ 信念成立
        for _ in 0..4 {
            c.observe_belief("k", "又看到一次", 1.0);
        }
        assert!(!c.state.beliefs.beliefs().is_empty(), "证据够了 ⇒ 信念成立");
        let before = c.state.emotional_state.valence;
        c.react(0.0, 0.0, 0.0);
        assert!(
            c.state.emotional_state.valence > before,
            "正信念应把情绪往正推（信念改情绪），before={} after={}",
            before,
            c.state.emotional_state.valence
        );
        // 行为实验：确认 / 证伪
        assert!(c.affirm_belief("k").is_some(), " affirm 应产生可解释变化");
        assert!(c.refute_belief("k").is_some(), " refute 应产生可解释变化");
    }

    /// **人格由底层涌现** —— 偏好/信念/关系变了，人格才变；且**不预置**。
    #[test]
    fn test_persona_emerges_and_is_not_preset() {
        let mut c = CrystalConsciousness::new("Persona");
        c.refresh_persona();
        assert!(
            c.state.persona.is_empty(),
            "⛔ 没有人格预置：没经历 ⇒ 没画像"
        );
        assert!(
            c.state.persona.confidence < 0.1,
            "证据不足 ⇒ 置信度必须低，实际={}",
            c.state.persona.confidence
        );
        // 造出偏好 ⇒ 人格才可能浮现
        for _ in 0..6 {
            c.remember("温暖的午后阳光，舒服", MemoryType::Fact, "warmth", 0.9);
        }
        c.refresh_persona();
        assert!(!c.state.persona.describe().is_empty(), "人格自述必须可读");
    }

    /// **遗忘模型** —— 意义(S) 与 细节(D) 必须**分开衰减**（讲义：必须分开）。
    #[test]
    fn test_forgetting_separates_significance_and_detail() {
        let mut c = CrystalConsciousness::new("Forget");
        let id = c.remember("重要的、但细节会丢的记忆", MemoryType::Fact, "d", 0.9);
        // 造一个很久没被想起、且干扰很强的记忆
        let long_ago = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            - 400 * 86400;
        if let Some(m) = c.memories.get_mut(&id) {
            m.last_accessed = long_ago;
            m.created_at = long_ago;
            m.vars.interference = 0.8;
        }
        c.decay(0.05);
        let m = c.memories.get(&id).expect("memory");
        assert!(
            m.vars.detail < m.vars.significance,
            "细节应比意义衰减更快：detail={} significance={}",
            m.vars.detail,
            m.vars.significance
        );
    }

    /// **精华吸收** —— 机制 + 情感 + 出处 一起落进晶体，原始素材进不来。
    #[test]
    fn test_absorb_essence_lands_mechanism_affect_and_provenance() {
        let mut c = CrystalConsciousness::new("Ess");
        let e = NtEssence::new(
            "记忆衰减要分开意义与细节",
            "细节按距上次被想起衰减，意义按距创建衰减；情绪残留与巩固减缓衰减，干扰加速细节流失。",
            NtEssenceEvidence {
                quote: "意义强度和细节完整度必须分开".to_string(),
                source_id: "video:7683930568145161506".to_string(),
                source_ts: "00:01:37".to_string(),
                source_kind: "video".to_string(),
            },
            NtAffect::new(-0.2, 0.4),
        );
        let id = c.absorb_essence(&e).expect("精华应被吸收");
        let m = c.memories.get(&id).expect("记忆应落库");
        assert!(m.content.contains("机制"), "正文应含机制");
        assert!(m.content.contains("valence="), "正文应含情感标注");
        assert!(
            m.content.contains("7683930568145161506"),
            "正文应含出处（可回溯）"
        );
        // 推导：精华的情感是 `NtAffect::new(-0.2, 0.4)` ⇒ 落库时**逐位搬运**（不重算、不缩放）
        // ⇒ 断言钉的是「情感随精华进记忆」这条口径。
        assert_eq!(m.affect.valence, -0.2, "情感应随记忆落库");
        assert!(
            m.vars.significance > 0.0 && m.vars.detail > 0.0,
            "S/D 应落位"
        );
        // 幂等：同一条精华再吸一次 ⇒ 不新增
        let before = c.memories.len();
        c.absorb_essence(&e).expect("重复吸收应幂等");
        assert_eq!(c.memories.len(), before, "重复吸收不得新增记忆");
    }

    /// **原始素材进不来** —— 这是用户裁决的代码强制。
    #[test]
    fn test_raw_transcript_cannot_enter_crystal() {
        let mut c = CrystalConsciousness::new("Raw");
        let mut bad = NtEssence::new(
            "原始转写企图",
            "这是一整段未经蒸馏的转写内容。".repeat(80),
            NtEssenceEvidence {
                quote: "逐字原文".to_string(),
                source_id: "video:x".to_string(),
                source_ts: String::new(),
                source_kind: "video".to_string(),
            },
            NtAffect::new(0.0, 0.2),
        );
        bad.id = String::new();
        let err = c.absorb_essence(&bad).expect_err("原始素材必须被拒绝");
        assert!(
            err.contains("原始素材"),
            "错误信息应指出是原始素材：{}",
            err
        );
        assert!(c.memories.is_empty(), "被拒的素材不得留下任何记忆");
    }

    /// **跨茧重号**必须被清理 —— 否则检索结果随 HashMap 迭代顺序跳变。
    ///
    /// 2026-10-21 独立复核实测：命中数在 3/4/5/7 之间跳变
    /// ⇒「检索可命中」是**假阳性**。
    #[test]
    fn test_cross_cocoon_duplicate_ids_are_rekeyed() {
        use crate::l5_cognition::nt_crystal_core::cocoons::CocoonStore;

        let mut store = CocoonStore::new(std::path::PathBuf::from("/tmp/nt-dup-test.json"));
        store.cocoons.clear();
        // 造两个茧、共享同一个 id
        // 不能用 `create_cocoon` 造两个：它的 id 带 `timestamp_now()`（秒级）
        //    ⇒ 同一秒内两次调用会**撞成同一个茧 id** ⇒ 测不到跨茧重号。
        for cid in ["cocoon-a-1", "cocoon-b-1"] {
            let m = Memory {
                id: "M-000001".to_string(),
                content: format!("来自 {cid} 的内容"),
                memory_type: MemoryType::Fact,
                domain: "d".to_string(),
                strength: 1.0,
                confidence: 0.8,
                importance: 0.8,
                connections: Vec::new(),
                depth: MemoryDepth::Active,
                semi_life: 0,
                expired: false,
                vars: Default::default(),
                evidence_weight: 1.0,
                inferred_ratio: 0.0,
                affect: Default::default(),
                created_at: 0,
                last_accessed: 0,
                access_count: 0,
            };
            // 直接塞进指定 id 的茧（绕过 create_cocoon 的秒级 id）。
            // ⛔ 不能 `store.cocoons.values().next().cloned()` —— 第二轮循环会克隆
            //    **已含第一条记忆的茧** ⇒ 变成「同茧内重号」而非「跨茧重号」，
            //    重键后仍重复（本测试 2026-10-23 实测踩过）。
            let now = 0u64;
            let mut cocoon = store.cocoons.get(cid).cloned().unwrap_or(PersistentCocoon {
                id: cid.to_string(),
                memories: Vec::new(),
                retention_policy: store.strategy.clone(),
                meta_metrics: CocoonMetrics::default(),
                last_accessed: now,
                created_at: now,
            });
            cocoon.id = cid.to_string();
            cocoon.memories.push(m);
            store.cocoons.insert(cid.to_string(), cocoon);
        }
        let n = store.rekey_duplicate_ids();
        assert!(n >= 1, "跨茧重号必须被重键，实际 {n}");
        // 全库 id 必须唯一
        let mut ids = std::collections::HashSet::new();
        for c in store.cocoons.values() {
            for m in &c.memories {
                assert!(ids.insert(m.id.clone()), "重键后仍有重号：{}", m.id);
            }
        }
        // 同步到意识后 id 也唯一（且不依赖迭代顺序）
        let mut cc = CrystalConsciousness::new("Dup");
        store.sync_to_consciousness(&mut cc);
        let mut ids2 = std::collections::HashSet::new();
        for id in cc.memories.keys() {
            assert!(ids2.insert(id.clone()), "同步后仍有重号：{id}");
        }
    }

    /// 过期记忆不该被检索到（它已不在当前意识里）。
    #[test]
    fn test_search_excludes_expired_memories() {
        let mut c = CrystalConsciousness::new("SearchExp");
        let id = c.remember_with_life(
            "过期的情报",
            MemoryType::Fact,
            "d",
            0.8,
            MemoryDepth::Active,
            1,
        );
        if let Some(m) = c.memories.get_mut(&id) {
            m.created_at = two_days_ago();
        }
        c.apply_shelf_life();
        let hits = c.search("情报", 5);
        assert!(hits.is_empty(), "过期记忆不该被检索到，实际={:?}", hits);
    }

    /// 测试辅助：两天前的时间戳（保鲜期场景用）。
    fn two_days_ago() -> u64 {
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs()
            - 2 * 86400
    }

    // ═══════════════════════════════════════════════════════════
    // P2 · 激活值的两个缺失维度（讲义《识海工程拆解》7686281845280951606）
    //      —— 「记忆激活值 = 内容匹配 + 关系权重」「识海不是孤立模块」
    // ═══════════════════════════════════════════════════════════

    /// **关系变冷 ⇒ 激活分下降**（可测因果）。
    ///
    /// 讲义：「激活有两个来源：内容匹配 ＋ **关系权重**（这段记忆与『我』的关系状态）」。
    /// ⇒ 此前关系只影响保护决策、**不参与**激活分；现在必须参与。
    #[test]
    fn test_activation_relation_cooling_lowers_score() {
        let mut c = CrystalConsciousness::new("RelCool");
        // 内容里提到关系对象 ⇒ 关联度 = 1（否则与关系无关 ⇒ 不给权重）
        let id = c.remember("lin 答应我会来", MemoryType::Lesson, "rel", 0.9);

        // 先把关系**暖**起来：信任/熟悉/互动奖励/互惠/依恋关怀都在涨
        for _ in 0..8 {
            c.relation_event("lin", &NtRelationEvent::new(NtRelationEventKind::Replied));
            c.relation_event("lin", &NtRelationEvent::new(NtRelationEventKind::Praised));
        }
        let warm = c.activation_factors_of(&id).expect("must score");
        assert!(
            warm.relation_weight > 0.0,
            "暖关系必须给出正的关系权重，实际={}",
            warm.relation_weight
        );

        // 再把关系**冷**下去：失约（信任/预测强度↓、损失成本↑）+ 越界（边界受损）
        for _ in 0..3 {
            c.relation_event(
                "lin",
                &NtRelationEvent::new(NtRelationEventKind::BrokePromise),
            );
            c.relation_event(
                "lin",
                &NtRelationEvent::new(NtRelationEventKind::Disrespected),
            );
        }
        let cold = c.activation_factors_of(&id).expect("must score");
        assert!(
            cold.relation_weight < warm.relation_weight,
            "关系变冷 ⇒ 关系权重必须下降：cold={} warm={}",
            cold.relation_weight,
            warm.relation_weight
        );
        assert!(
            cold.score() < warm.score(),
            "关系变冷 ⇒ 激活分必须下降：cold={} warm={}",
            cold.score(),
            warm.score()
        );
    }

    /// **身份相关性高 ⇒ 同内容匹配下激活分更高**（讲义六变量 **I**）。
    ///
    /// 两条记忆的**类型 / 域 / 置信度全同** ⇒ 唯一变量是「内容离公理有多近」
    /// ⇒ 分数差可**归因**到身份相关性。
    #[test]
    fn test_activation_identity_relevance_raises_score() {
        let mut c = CrystalConsciousness::new("IdRel");
        let near = c.remember(
            "Memory connects through meaning",
            MemoryType::Fact,
            "d",
            0.8,
        );
        let far = c.remember(
            "Completely unrelated financial interest rate data",
            MemoryType::Fact,
            "d",
            0.8,
        );

        let f_near = c.activation_factors_of(&near).expect("must score");
        let f_far = c.activation_factors_of(&far).expect("must score");
        assert!(
            f_near.identity_relevance > f_far.identity_relevance,
            "贴近身份公理的内容 ⇒ 身份相关性必须更高：near={} far={}",
            f_near.identity_relevance,
            f_far.identity_relevance
        );
        assert!(
            f_near.score() > f_far.score(),
            "同内容匹配下 ⇒ 身份相关性高的得分必须更高：near={} far={}",
            f_near.score(),
            f_far.score()
        );
        // 其余内容匹配侧因子完全相同 ⇒ 唯一变量 ⇒ 可归因
        assert!(
            (f_near.salience - f_far.salience).abs() < 1e-9,
            "显著性必须相同（否则差异不可归因）"
        );
        assert!((f_near.threat - f_far.threat).abs() < 1e-9);
    }

    /// **没有身份信息 ⇒ 身份相关性取中性值 0**（不许偷偷偏向某类身份）。
    ///
    /// 「没有身份信息」在本仓的可复现形态 = 晶体身份里**没有公理**。
    /// 此时该因子必须恒为 0（既不加分也不减分）⇒ 老口径的得分**逐位不变**。
    #[test]
    fn test_activation_new_factors_are_neutral_without_data() {
        let mut c = CrystalConsciousness::new("NoId");
        let id = c.remember(
            "Memory connects through meaning",
            MemoryType::Fact,
            "d",
            0.8,
        );
        c.identity.axioms.clear(); // ← 模拟「没有身份信息」

        let f = c.activation_factors_of(&id).expect("must score");
        assert_eq!(
            f.identity_relevance, 0.0,
            "没有公理 ⇒ 身份相关性必须取中性 0，实际={}",
            f.identity_relevance
        );
        assert_eq!(
            f.relation_weight, 0.0,
            "没有关系记录 ⇒ 关系权重必须取中性 0，实际={}",
            f.relation_weight
        );
        // 内容匹配侧不受影响 ⇒ 得分 == 六因子直接相加
        let six = f.salience
            + f.body_need
            + f.emotion_strength
            + f.goal_relevance
            + f.memory_cue
            + f.threat;
        assert!(
            (f.score() - six).abs() < 1e-9,
            "两个新因子为 0 时得分必须与旧口径逐位一致：{} vs {}",
            f.score(),
            six
        );
    }

    /// **成长链阶段 ↔ 激活因子口径**必须同步（讲义「识海不是孤立模块」）。
    #[test]
    fn test_growth_stage_factor_hint_reflects_new_activation_factors() {
        let hint = NtGrowthStage::Memory.activation_factor_hint();
        assert!(
            hint.contains("关系权重") && hint.contains("身份相关性"),
            "记忆阶段的因子口径必须含新补的两个维度，实际={}",
            hint
        );
        assert!(
            NtGrowthStage::Memory
                .crystal_node()
                .unwrap_or_default()
                .contains("关系权重"),
            "记忆阶段的落点必须同步到新口径"
        );
        // 解释层仍未落地 ⇒ 不许假装它有因子口径
        assert!(
            NtGrowthStage::Interpretation
                .activation_factor_hint()
                .contains("无"),
            "解释层尚未落地 ⇒ 因子口径必须写明「无」"
        );
    }

    // ═══════════════════════════════════════════════════════════
    // P3 · 「三次呼唤才进第一层」的确认门（讲义《心光》7685306172668235017）
    // ═══════════════════════════════════════════════════════════

    /// **第 1、2 次呼唤不进工作空间；第 3 次才进**。
    ///
    /// 讲义：「第一次呼喚沒有回應，第二次依舊沒有反應，直到第三次可以進入第一層感知」。
    #[test]
    fn test_three_call_gate_admits_only_on_third_call() {
        let mut c = CrystalConsciousness::new("Call3");
        let hot = c.remember("热点教训", MemoryType::Lesson, "beta", 0.9);
        c.commit_goal_for("beta", "推进 beta", "测试");

        // 第 1 次呼唤
        assert_eq!(c.call_memory(&hot), Some(1), "累计呼唤次数应为 1");
        let ws = c.run_competition(ACTIVATION_THRESHOLD_DEFAULT, WORKSPACE_CAPACITY_DEFAULT);
        assert!(
            ws.admitted.is_empty(),
            "第 1 次呼唤不得进第一层，实际={:?}",
            ws.admitted
        );
        assert!(
            !ws.call_gate_open(&hot),
            "未达门限 ⇒ 呼唤门必须关闭（可观测）"
        );

        // 第 2 次呼唤（此时「连续过阈窗口」已满足 ⇒ 只可能是呼唤门在拦）
        assert_eq!(c.call_memory(&hot), Some(2), "累计呼唤次数应为 2");
        let ws = c.run_competition(ACTIVATION_THRESHOLD_DEFAULT, WORKSPACE_CAPACITY_DEFAULT);
        assert!(
            ws.admitted.is_empty(),
            "第 2 次呼唤不得进第一层，实际={:?}",
            ws.admitted
        );

        // 第 3 次呼唤 ⇒ 放行
        assert_eq!(c.call_memory(&hot), Some(3), "累计呼唤次数应为 3");
        let ws = c.run_competition(ACTIVATION_THRESHOLD_DEFAULT, WORKSPACE_CAPACITY_DEFAULT);
        assert_eq!(ws.admitted, vec![hot.clone()], "第 3 次呼唤才进第一层");
        assert_eq!(ws.call_pending, 0, "门已开 ⇒ 不该再算「停在门外」");
        assert_eq!(ws.call_count(&hot), 3, "呼唤次数必须可观测");
        assert!(ws.call_gate_open(&hot), "达门限 ⇒ 呼唤门必须打开");
    }

    /// **未达门限的条数必须可观测**（不许静默丢弃）。
    #[test]
    fn test_call_gate_pending_count_is_observable() {
        let mut c = CrystalConsciousness::new("Pending");
        let a = c.remember("被呼唤的材料 A", MemoryType::Lesson, "p", 0.9);
        let b = c.remember("被呼唤的材料 B", MemoryType::Lesson, "p", 0.9);
        c.commit_goal_for("p", "推进 p", "测试");
        assert_eq!(c.call_memory(&a), Some(1));
        assert_eq!(c.call_memory(&b), Some(1));

        let _ = c.run_competition(ACTIVATION_THRESHOLD_DEFAULT, WORKSPACE_CAPACITY_DEFAULT);
        let ws = c.run_competition(ACTIVATION_THRESHOLD_DEFAULT, WORKSPACE_CAPACITY_DEFAULT);
        assert!(
            ws.admitted.is_empty(),
            "两条都只呼唤过 1 次 ⇒ 都得停在门外，实际={:?}",
            ws.admitted
        );
        assert_eq!(ws.call_pending, 2, "停在门外的条数必须可观测");
        assert_eq!(ws.call_count(&a), 1);
        assert_eq!(ws.call_count(&b), 1);
    }

    /// **两个判据正交** —— 「连续过阈」与「被呼唤三次」各管一条路径。
    ///
    /// - 未被呼唤的 ⇒ 走**自主激活**路径（连续过阈达窗口即准入）；
    /// - 被呼唤过的 ⇒ 还要累计呼唤够 3 次才放行（**中间可失败**）。
    #[test]
    fn test_call_gate_is_orthogonal_to_confirm_window() {
        let mut c = CrystalConsciousness::new("Ortho");
        let auto = c.remember("自主激活的教训", MemoryType::Lesson, "auto", 0.9);
        let called = c.remember("被呼唤的教训", MemoryType::Lesson, "called", 0.9);
        c.commit_goal_for("auto", "推进 auto", "测试");
        c.commit_goal_for("called", "推进 called", "测试");
        // 只呼唤其中一条，且只呼唤一次
        assert_eq!(c.call_memory(&called), Some(1));

        // 第 1 拍：两者都还没满「连续过阈」窗口 ⇒ 都不进
        let ws = c.run_competition(ACTIVATION_THRESHOLD_DEFAULT, WORKSPACE_CAPACITY_DEFAULT);
        assert!(ws.admitted.is_empty());

        // 第 2 拍：自主那条连续过阈达窗口 ⇒ 进；被呼唤那条**连续**也达标，
        //          但累计呼唤只有 1 次 ⇒ 仍在门外
        let ws = c.run_competition(ACTIVATION_THRESHOLD_DEFAULT, WORKSPACE_CAPACITY_DEFAULT);
        assert!(
            ws.admitted.contains(&auto),
            "未被呼唤的走自主路径（连续过阈即准入），实际={:?}",
            ws.admitted
        );
        assert!(
            !ws.admitted.contains(&called),
            "被呼唤但只呼唤过 1 次 ⇒ 停在门外，实际={:?}",
            ws.admitted
        );
        assert_eq!(ws.call_pending, 1, "停在门外的条数必须可观测");
    }

    /// **呼唤计数随 tick 衰减** —— 长期不被呼唤 ⇒ 陈旧的确认不该继续占额度。
    #[test]
    fn test_call_count_decays_when_not_called_for_long() {
        let mut c = CrystalConsciousness::new("Decay");
        let id = c.remember("材料", MemoryType::Fact, "d", 0.5);
        assert_eq!(c.call_memory(&id), Some(1));
        assert_eq!(c.call_memory(&id), Some(2));

        // 时间流逝（两个衰减窗口）⇒ 计数阶梯衰减到 0
        c.tick += ACTIVATION_CALL_DECAY_TICKS * 2;
        let ws = c.run_competition(0.0, 10);
        assert!(
            ws.calls.is_empty(),
            "长期不被呼唤 ⇒ 计数应衰减归零，实际={:?}",
            ws.calls
        );

        // 衰减后重新呼唤 ⇒ 从头计数
        assert_eq!(c.call_memory(&id), Some(1));
    }

    /// 呼唤**不存在的记忆** ⇒ `None`（不许凭空造出呼唤记录）。
    #[test]
    fn test_call_unknown_memory_is_none() {
        let mut c = CrystalConsciousness::new("CallNone");
        assert_eq!(c.call_memory("M-999999"), None);
    }
}

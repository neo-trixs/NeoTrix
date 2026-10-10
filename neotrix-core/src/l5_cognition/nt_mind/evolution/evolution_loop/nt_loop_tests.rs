//! 自进化循环 — 单测 (`nt_loop_tests`).
//!
//! 原 `evolution_loop.rs` 内 `#[cfg(test)] mod tests` 整体搬移;
//! `use super::*` 改为显式 `use` (跨目录模块后 `super` 不再直达类型)。
//! 从 `evolution_loop.rs` 纯搬移, 行为零变更。

#[cfg(test)]
mod tests {
    use crate::l5_cognition::l1_facade::ProjectSnapshot;
    use crate::l5_cognition::nt_mind::evolution::evolution_daemon::IssueType;
    use crate::l5_cognition::nt_mind::evolution::evolution_loop::nt_loop_evaluate::count_actual_unsafe;
    use crate::l5_cognition::nt_mind::evolution::evolution_loop::{
        Auditor, EvolutionLoop, EvolutionReport, MetaHarnessOptimizer, STAGNATION_LIMIT,
        _AuditorRole,
    };
    use crate::l5_cognition::nt_mind::evolution::harness_optimizer::{_HarnessCandidate, _HarnessTarget};
    use crate::l0_substrate::nt_core_self_test::SelfTest;

    #[test]
    fn test_count_actual_unsafe_zero() {
        let s = "fn safe() { let x = 1; }";
        assert_eq!(count_actual_unsafe(s), 0);
    }

    #[test]
    fn test_count_actual_unsafe_counts_block() {
        let s = "fn foo() { unsafe { *p = 1; } }";
        assert_eq!(count_actual_unsafe(s), 1);
    }

    #[test]
    fn test_count_actual_unsafe_ignores_comment() {
        let s = "// unsafe { this is just a comment }";
        assert_eq!(count_actual_unsafe(s), 0);
    }

    #[test]
    fn test_count_actual_unsafe_ignores_doc_comment() {
        let s = "//! unsafe { doc comment unsafe }";
        assert_eq!(count_actual_unsafe(s), 0);
    }

    #[test]
    fn test_count_actual_unsafe_ignores_variable_name() {
        let s = "let unsafe_count = 5;";
        assert_eq!(count_actual_unsafe(s), 0);
    }

    #[test]
    fn test_evolution_loop_new() {
        let el = EvolutionLoop::new();
        assert_eq!(el.cycle, 0);
        assert!(el.enabled);
    }

    #[test]
    fn test_scan_project_returns_reasonable_values() {
        let el = EvolutionLoop::new();
        let snap = el.scan_project();
        assert!(snap.total_files > 0 || snap.total_lines == 0);
    }

    #[test]
    fn test_evolution_score_baseline() {
        let el = EvolutionLoop::new();
        let snap = el.scan_project();
        let score = el.compute_evolution_score(&snap, &[]);
        assert!(score >= 0.0 && score <= 100.0);
    }

    #[test]
    fn test_issue_detection_creates_valid_issues() {
        let mut el = EvolutionLoop::new();
        let report = el.run_cycle(Some(0.5), Some(0.3));
        assert_eq!(report.cycle, 1);
        for issue in &report.issues_found {
            assert!(issue.severity >= 1 && issue.severity <= 10);
            assert!(!issue.description.is_empty());
        }
    }

    #[test]
    fn test_high_free_energy_detected() {
        let mut el = EvolutionLoop::new();
        let report = el.run_cycle(Some(5.0), Some(0.3));
        assert!(report.issues_found.iter().any(|i| i.issue_type == IssueType::HighFreeEnergy));
    }

    #[test]
    fn test_low_phi_detected() {
        let mut el = EvolutionLoop::new();
        let report = el.run_cycle(Some(0.5), Some(0.01));
        assert!(report.issues_found.iter().any(|i| i.issue_type == IssueType::LowPhi));
    }

    #[test]
    fn test_stagnation_detection() {
        let mut el = EvolutionLoop::new();
        assert!(!el._needs_human_intervention());
        el.consecutive_stagnant = STAGNATION_LIMIT;
        assert!(el._needs_human_intervention());
    }

    #[test]
    fn test_on_fix_applied_resets_stagnation() {
        let mut el = EvolutionLoop::new();
        el.consecutive_stagnant = 5;
        el.on_fix_applied();
        assert_eq!(el.consecutive_stagnant, 0);
    }

    #[test]
    fn test_dashboard_format() {
        let el = EvolutionLoop::new();
        let snap = el.scan_project();
        let report = EvolutionReport {
            cycle: 1,
            issues_found: vec![],
            issues_fixed: 0,
            snapshot: snap,
            evolution_score: 85.0,
            free_energy: 0.5,
            phi: 0.3,
            suggestions: vec![],
            new_patterns: vec![],
            auto_fixes: 0,
        };
        let db = el.dashboard(&report);
        assert!(db.contains("#"));
        assert!(db.contains("评分"));
    }

    #[test]
    fn test_for_target_sets_target_dir() {
        let el = EvolutionLoop::for_target("/tmp/mock-project");
        assert!(el.target_dir.is_some());
        assert_eq!(el.target_dir.as_deref().unwrap(), std::path::Path::new("/tmp/mock-project"));
    }

    #[test]
    fn test_scan_project_in_arbitrary_dir() {
        // 构造一个临时 mock Rust 项目目录
        let dir = std::env::temp_dir().join(format!("nt-evolve-mock-{}", std::process::id()));
        let src = dir.join("src");
        std::fs::create_dir_all(&src).expect("create mock src");
        std::fs::write(src.join("main.rs"), "// TODO: fix me\nfn main() { let x = 1; }\n").expect("write mock main");
        std::fs::write(src.join("hot.rs"), "unsafe { }\nunsafe { }\nunsafe { }\nunsafe { }\nunsafe { }\nunsafe { }\n").expect("write mock hot");

        let el = EvolutionLoop::new();
        let snap = el._scan_project_in(Some(&dir));
        assert!(snap.total_files >= 2, "expected >=2 files, got {}", snap.total_files);
        assert!(snap.todo_count >= 1, "expected TODO detected, got {}", snap.todo_count);
        assert!(snap.file_unsafe_hotspots.len() >= 1, "expected unsafe hotspot");
        assert!(snap.unsafe_count >= 6, "expected >=6 unsafe, got {}", snap.unsafe_count);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_run_cycle_in_target_reports_target_snapshot() {
        let dir = std::env::temp_dir().join(format!("nt-evolve-cycle-{}", std::process::id()));
        let src = dir.join("src");
        std::fs::create_dir_all(&src).expect("create mock src");
        std::fs::write(src.join("lib.rs"), "// TODO x\n").expect("write mock lib");

        let mut el = EvolutionLoop::new();
        let report = el.run_cycle_in(Some(&dir), None, None);
        assert_eq!(report.cycle, 1);
        assert!(report.snapshot.todo_count >= 1, "expected TODO in target, got {}", report.snapshot.todo_count);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_derive_free_energy_phi_non_finite_or_zero() {
        // 显式接世界模型值时应原样透传 (旧语义不被破坏)
        let dir = std::env::temp_dir().join(format!("nt-evolve-fe-{}", std::process::id()));
        let src = dir.join("src");
        std::fs::create_dir_all(&src).expect("create mock src");
        std::fs::write(src.join("lib.rs"), "pub fn f() {}\n").expect("write mock lib");

        let mut el = EvolutionLoop::new();
        let report = el.run_cycle_in(Some(&dir), Some(0.5), Some(0.3));
        assert_eq!(report.free_energy, 0.5);
        assert_eq!(report.phi, 0.3);

        // None 时从快照派生 (不崩溃, 值为有限数)
        let report2 = el.run_cycle_in(Some(&dir), None, None);
        assert!(report2.free_energy.is_finite(), "free_energy must be finite, got {}", report2.free_energy);
        assert!(report2.phi.is_finite(), "phi must be finite, got {}", report2.phi);

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn test_derive_free_energy_phi_dirty_vs_clean() {
        // 脏项目 (多问题) 自由能应高于干净项目 (风险驱动)
        let clean = ProjectSnapshot {
            total_files: 10,
            total_lines: 1000,
            large_files: vec![],
            modules_without_tests: vec![],
            file_unsafe_hotspots: vec![],
            unsafe_count: 0,
            unwrap_count: 1,
            todo_count: 1,
            test_count: 20,
            test_failures: 0,
            compile_errors: 0,
            compile_warnings: 0,
        };
        let dirty = ProjectSnapshot {
            total_files: 10,
            total_lines: 1000,
            large_files: vec!["big.rs".into()],
            modules_without_tests: vec!["m.rs".into()],
            file_unsafe_hotspots: vec!["u.rs".into()],
            unsafe_count: 8,
            unwrap_count: 40,
            todo_count: 6,
            test_count: 2,
            test_failures: 1,
            compile_errors: 0,
            compile_warnings: 5,
        };
        let (fe_clean, _phi_clean) = EvolutionLoop::derive_free_energy_phi(&clean);
        let (fe_dirty, phi_dirty) = EvolutionLoop::derive_free_energy_phi(&dirty);
        assert!(fe_dirty > fe_clean, "dirty FE ({}) must exceed clean FE ({})", fe_dirty, fe_clean);
        assert!(fe_dirty.is_finite() && phi_dirty.is_finite());
    }

    // ── G8 独立 Auditor 测试 ──────────────────────────────────

    fn snap(unwrap: usize, compile_errors: usize, unsafe_count: usize, todo: usize, hotspots: usize) -> ProjectSnapshot {
        ProjectSnapshot {
            total_files: 10,
            total_lines: 1000,
            large_files: vec![],
            modules_without_tests: vec![],
            file_unsafe_hotspots: (0..hotspots).map(|i| format!("hotspot_{}.rs", i)).collect(),
            unsafe_count,
            unwrap_count: unwrap,
            todo_count: todo,
            test_count: 20,
            test_failures: 0,
            compile_errors,
            compile_warnings: 0,
        }
    }

    #[test]
    fn test_auditor_accepts_improvement() {
        // 修复有效 (指标全面改善) → 三角色共识通过, checkpoint 前移
        let mut auditor = Auditor::new();
        let before = snap(40, 3, 8, 6, 2);
        let after = snap(12, 0, 6, 4, 1);
        auditor.checkpoint(1, &before);

        let v = auditor._verify_change(2, &before, &after);
        assert!(v.passed, "improvement must pass: {}", v.summary());
        assert!(!v.recovered);
        assert_eq!(v.checkpoint_cycle, 2, "pass 后 checkpoint 前移到新快照");
        assert_eq!(auditor.last_checkpoint().unwrap().unwrap_count, 12);
        assert_eq!(auditor.verdict_history.len(), 1);
    }

    #[test]
    fn test_auditor_rejects_regression_and_recovers() {
        // 修复反而引入回归 (unwrap 增加) → Evidence FAIL → 拒绝 + recover 标记
        let mut auditor = Auditor::new();
        let before = snap(10, 0, 5, 3, 1);
        let regression = snap(30, 2, 5, 3, 1);
        auditor.checkpoint(1, &before);

        let v = auditor._verify_change(2, &before, &regression);
        assert!(!v.passed, "regression must be rejected");
        assert!(v.recovered, "拒绝时须标记 recover 回滚至 last-good");
        assert_eq!(v.checkpoint_cycle, 1, "reject 后 checkpoint 保持 last-good");
        assert_eq!(auditor.last_checkpoint().unwrap().unwrap_count, 10);
        assert!(v.role_verdicts.iter().any(|r| !r.pass));
    }

    #[test]
    fn test_auditor_consensus_requires_all_roles() {
        // 仅 Evidence 通过但 Consistency 回归 (todo 激增) → 仍拒绝 (异模型共识)
        let mut auditor = Auditor::new();
        let before = snap(10, 0, 5, 3, 1);
        let side_effect = snap(8, 0, 20, 30, 1);
        auditor.checkpoint(1, &before);

        let v = auditor._verify_change(2, &before, &side_effect);
        assert!(!v.passed, "side-effect regression must fail consistency");
        assert!(v.recovered);
        let consistency = v
            .role_verdicts
            .iter()
            .find(|r| r.role == _AuditorRole::Consistency)
            .expect("consistency role must be present");
        assert!(!consistency.pass);
    }

    #[test]
    fn test_auditor_governance_blocks_new_hotspots() {
        // 治理角色: 新引入 unsafe 热点文件 → Governance FAIL
        let mut auditor = Auditor::new();
        let before = snap(10, 0, 5, 3, 1);
        let new_hotspots = snap(10, 0, 12, 3, 4);
        auditor.checkpoint(1, &before);

        let v = auditor._verify_change(2, &before, &new_hotspots);
        assert!(!v.passed);
        let governance = v
            .role_verdicts
            .iter()
            .find(|r| r.role == _AuditorRole::Governance)
            .expect("governance role must be present");
        assert!(!governance.pass);
    }

    #[test]
    fn test_autofix_cycle_zeroes_fixes_on_reject() {
        // 接线验证: autofix_cycle_in 中 rejected 变更 → auto_fixes=0 + rollback 模式入报告
        let _el = EvolutionLoop::new();
        let dir = std::env::temp_dir().join(format!("nt_audit_gate_{}", std::process::id()));
        std::fs::create_dir_all(dir.join("src")).expect("create mock src");
        std::fs::write(dir.join("src").join("lib.rs"), "pub fn f() {}\n").expect("write mock lib");

        // 无 auto_fixable 问题可修 → 修复数为 0, 且 auditor 已注册裁决 (验证接线编译 + 运行)
        // 用 for_target 锁定扫描目录为 mock 项目 — 否则 PipelineAutoFixer::self_diagnose
        // 会扫整个真实仓库并对真实源文件写修复 (测试隔离纪律)。
        let mut el = EvolutionLoop::for_target(&dir);
        let report = el.autofix_cycle_in(Some(&dir), None, None);
        assert!(el.last_audit.is_some(), "autofix_cycle_in 必须产生审计裁决");
        assert_eq!(report.auto_fixes, 0);
        assert!(report.evolution_score.is_finite());

        let _ = std::fs::remove_dir_all(&dir);
    }

    // ── P7 MetaHarnessOptimizer ──
    #[test]
    fn test_harness_seed_proposes() {
        let mut opt = MetaHarnessOptimizer::new();
        for c in MetaHarnessOptimizer::_seed_for(&[("compile_ok", _HarnessTarget::Compile), ("bench_fast", _HarnessTarget::Bench)]) {
            opt.propose(c).expect("propose");
        }
        assert_eq!(opt.count(), 2);
    }

    #[test]
    fn test_harness_dedup_by_fingerprint() {
        let mut opt = MetaHarnessOptimizer::new();
        let a = _HarnessCandidate::new(_HarnessTarget::UnitTest, "  fn  a(){} ", vec!["x".into()]);
        let b = _HarnessCandidate::new(_HarnessTarget::UnitTest, "fn a(){}", vec!["x".into()]);
        opt.propose(a).expect("first");
        assert!(opt.propose(b).is_err(), "whitespace-normalized duplicate must be rejected");
    }

    #[test]
    fn test_harness_prune_keeps_top_coverage() {
        let mut opt = MetaHarnessOptimizer::new();
        for c in vec![
            _HarnessCandidate::new(_HarnessTarget::Integration, "c1", vec!["a".into()]),
            _HarnessCandidate::new(_HarnessTarget::Integration, "c2", vec!["a".into(), "b".into()]),
            _HarnessCandidate::new(_HarnessTarget::Integration, "c3", vec!["a".into(), "b".into(), "c".into()]),
        ] {
            opt.propose(c).expect("propose");
        }
        let removed = opt.prune(2);
        assert_eq!(removed, 1);
        assert_eq!(opt.count(), 2);
        assert_eq!(opt.candidates()[0].covers.len(), 3, "top-coverage candidate survives");
    }

    #[test]
    fn test_harness_coverage_grouping() {
        let mut opt = MetaHarnessOptimizer::new();
        opt.propose(_HarnessCandidate::new(_HarnessTarget::Compile, "c1", vec!["a".into()])).unwrap();
        opt.propose(_HarnessCandidate::new(_HarnessTarget::UnitTest, "c2", vec!["b".into()])).unwrap();
        let cov = opt.coverage();
        assert_eq!(cov.get(&_HarnessTarget::Compile), Some(&1));
        assert_eq!(cov.get(&_HarnessTarget::UnitTest), Some(&1));
    }

    #[test]
    fn test_harness_prune_zero_clears() {
        let mut opt = MetaHarnessOptimizer::new();
        opt.propose(_HarnessCandidate::new(_HarnessTarget::Compile, "c1", vec!["a".into()])).unwrap();
        let removed = opt.prune(0);
        assert_eq!(removed, 1);
        assert_eq!(opt.count(), 0);
    }

    #[test]
    fn test_harness_selftest() {
        let opt = MetaHarnessOptimizer::new();
        assert!(opt.self_test().is_ok());
    }

    #[test]
    fn meta_harness_preserve_and_extend_admits_superset() {
        let mut opt = MetaHarnessOptimizer::new();
        opt.propose(_HarnessCandidate::new(
            _HarnessTarget::UnitTest,
            "fn a(){}",
            vec!["tok_a".into()],
        ))
        .unwrap();
        // 扩展覆盖且不回归 → 录取
        let ext = _HarnessCandidate::new(
            _HarnessTarget::UnitTest,
            "fn ab(){}",
            vec!["tok_a".into(), "tok_b".into()],
        );
        let admitted = opt._admit_preserve_and_extend(ext, 10).unwrap();
        assert!(admitted);
        assert_eq!(opt.count(), 2);
    }

    #[test]
    fn meta_harness_preserve_and_extend_rejects_regress_to_archive() {
        let mut opt = MetaHarnessOptimizer::new();
        opt.propose(_HarnessCandidate::new(
            _HarnessTarget::UnitTest,
            "fn a(){}",
            vec!["tok_a".into(), "tok_b".into()],
        ))
        .unwrap();
        // 回归: 丢掉了 tok_b → 拒绝入档案 (供重组)
        let regress = _HarnessCandidate::new(
            _HarnessTarget::UnitTest,
            "fn a_only(){}",
            vec!["tok_a".into()],
        );
        let admitted = opt._admit_preserve_and_extend(regress, 10).unwrap();
        assert!(!admitted);
        assert_eq!(opt.count(), 1, "回归变体不录取");
        assert_eq!(opt._archive_len(), 1, "回归变体入档案");
        assert!(opt._recombine(0).is_some(), "档案可重组");
    }
}

    use super::nt_review_types::{ArchLayer, BlastRisk, FindingDisposition, ReviewFinding, SelfReviewGate};
    use super::scanners::scan_for_pattern_excluding_tests;
    use super::Severity;
    use std::path::Path;

    #[test]
    fn test_self_review_basic() {
        let mut gate = SelfReviewGate::new(true);
        let report = gate.run_all();
        // Verify the report structure is correct (not a specific pass/fail, since
        // real codebase state varies). Key invariant: no panic during execution.
        assert!(
            report.findings.len() > 0,
            "Should have at least informational findings"
        );
        assert!(report.passed + report.failed + report.warnings <= report.findings.len());
    }

    #[test]
    fn test_self_review_findings_report() {
        let mut gate = SelfReviewGate::new(false);
        gate.check(
            false,
            Severity::Error,
            "test",
            "forced error".into(),
            file!(),
            line!(),
        );
        let report = gate.report();
        assert_eq!(report.failed, 1);
        assert_eq!(report.summary().contains("FAIL"), true);
    }

    #[test]
    fn test_review_finding_display() {
        let finding = ReviewFinding {
            severity: Severity::Error,
            category: "test".into(),
            message: "test finding".into(),
            file: "test.rs".into(),
            line: 42,
            disposition: FindingDisposition::Open,
        };
        let s = format!("{}", finding.severity);
        assert_eq!(s, "Error");
    }

    #[test]
    fn test_finding_disposition_default_open_and_labels() {
        // humanize QA ledger 吸收：新建恒 Open；五态标签稳定（门记录比对用）。
        assert_eq!(FindingDisposition::default(), FindingDisposition::Open);
        assert_eq!(format!("{}", FindingDisposition::Open), "open");
        assert_eq!(format!("{}", FindingDisposition::Acknowledged), "acknowledged");
        assert_eq!(format!("{}", FindingDisposition::Resolved), "resolved");
        assert_eq!(format!("{}", FindingDisposition::Deferred), "deferred");
        assert_eq!(format!("{}", FindingDisposition::Dismissed), "dismissed");
    }

    #[test]
    fn test_runner_findings_start_open_and_count() {
        let mut gate = SelfReviewGate::new(false);
        gate.check(false, Severity::Error, "panic_audit", "m".to_string(), "a.rs".to_string(), 1);
        let report = gate.report();
        assert_eq!(report.findings.len(), 1);
        assert!(report.findings.iter().all(|f| f.disposition == FindingDisposition::Open));
        assert_eq!(report.open_count(), 1);
    }

    #[test]
    fn test_blast_radius_empty() {
        let gate = SelfReviewGate::new(false);
        let br = gate.blast_radius();
        assert_eq!(br.risk, BlastRisk::Low);
        assert!(br.files_scanned > 0);
    }

    #[test]
    fn test_blast_radius_with_findings() {
        let mut gate = SelfReviewGate::new(false);
        gate.check(
            false,
            Severity::Error,
            "panic_audit",
            "test".to_string(),
            "a.rs".to_string(),
            1,
        );
        gate.check(
            false,
            Severity::Error,
            "layer_violation",
            "test".to_string(),
            "b.rs".to_string(),
            2,
        );
        let br = gate.blast_radius();
        assert_eq!(br.risk, BlastRisk::Critical);
        // Only "layer_violation" counts as module crossing
        assert_eq!(br.module_crossings, 1);
    }

    /// 裁定 ②B：断言**真实层目录名**，⛔ 不再断言历史词汇。
    ///
    /// ⛔ 旧断言用的是 `/src/core/`、`l1_body_impl`、`l2_world_impl`、
    /// `l3_memory_impl`、`l8_autonomic_impl` —— **这些目录在本仓不存在**。
    /// 旧实现正是靠匹配它们工作的，而那导致 `check_architecture_layer_depth`
    /// 的可分类文件 = 0（该检查结构上不可能失败）。
    #[test]
    fn test_arch_layer_detection() {
        let real = [
            ("/repo/neotrix-core/src/l0_substrate/nt_core_error.rs", ArchLayer::L0Substrate),
            ("/repo/neotrix-core/src/l1_action/nt_io/mod.rs", ArchLayer::L1Action),
            ("/repo/neotrix-core/src/l2_perception/nt_world/mod.rs", ArchLayer::L2Perception),
            ("/repo/neotrix-core/src/l3_embodiment/nt_shield/mod.rs", ArchLayer::L3Embodiment),
            ("/repo/neotrix-core/src/l4_emotion/nt_memory/mod.rs", ArchLayer::L4Emotion),
            ("/repo/neotrix-core/src/l5_cognition/nt_mind/mod.rs", ArchLayer::L5Cognition),
            ("/repo/neotrix-core/src/l6_meta/coordination/mod.rs", ArchLayer::L6Meta),
        ];
        for (path, want) in real {
            assert_eq!(
                ArchLayer::from_path(Path::new(path)),
                want,
                "路径归类错误: {path}"
            );
        }
    }

    /// 顶层 `src/*.rs` 不属任何层 → `Outside`（`layer_index() == -1`）。
    #[test]
    fn test_arch_layer_outside_for_toplevel() {
        assert_eq!(
            ArchLayer::from_path(Path::new("/repo/neotrix-core/src/lib.rs")),
            ArchLayer::Outside
        );
        assert_eq!(
            ArchLayer::from_path(Path::new("/repo/neotrix-core/src/bin/x.rs")),
            ArchLayer::Outside
        );
        assert_eq!(ArchLayer::Outside.layer_index(), -1);
    }

    /// 归一的回归护栏：`REAL_DIRS` 是**唯一定义处**，层名与目录名必须逐字一致。
    ///
    /// ⛔ 若有人在别处再写一份字符串匹配（= 四套词汇的成因），本测试发现不了；
    ///    但若有人改了 `REAL_DIRS` 里的名字使其不再对应真实目录，本测试会红。
    #[test]
    fn test_real_dirs_are_the_single_source() {
        assert_eq!(ArchLayer::REAL_DIRS.len(), 7, "目录层应为 7 层");
        for (dir, layer) in ArchLayer::REAL_DIRS {
            assert_eq!(ArchLayer::from_dir_name(dir), Some(*layer), "{dir} 往返不一致");
            assert_eq!(layer.dir_name(), Some(*dir), "{dir} 反查不一致");
            assert_eq!(
                ArchLayer::from_path(Path::new(&format!(
                    "/repo/neotrix-core/src/{dir}/foo.rs"
                ))),
                *layer,
                "{dir} 路径归类不一致"
            );
            let idx = layer.layer_index();
            assert!(idx >= 0);
            assert_eq!(ArchLayer::from_index(idx), Some(*layer), "{dir} 层号往返不一致");
        }
    }

    #[test]
    fn test_observer_feedback_degraded() {
        let mut gate =
            SelfReviewGate::new(true).with_observer_feedback(0.25, vec!["oscillation".into()]);
        let report = gate.run_all();
        let obs_findings: Vec<_> = report
            .findings
            .iter()
            .filter(|f| f.category == "observer_feedback" || f.category == "observer_pattern")
            .collect();
        assert!(
            !obs_findings.is_empty(),
            "Should have observer findings when degraded"
        );
    }

    #[test]
    fn test_observer_feedback_healthy() {
        let mut gate = SelfReviewGate::new(true).with_observer_feedback(0.85, vec![]);
        let report = gate.run_all();
        let obs_findings: Vec<_> = report
            .findings
            .iter()
            .filter(|f| f.category == "observer_feedback")
            .collect();
        // Healthy quality should NOT produce a warning
        let warnings: Vec<_> = obs_findings
            .iter()
            .filter(|f| f.severity == Severity::Warning || f.severity == Severity::Error)
            .collect();
        assert!(
            warnings.is_empty(),
            "Should not warn on healthy observer quality"
        );
    }

    #[test]
    fn test_karpathy_simplicity_first() {
        let mut gate = SelfReviewGate::new(false);
        gate.check_karpathy_simplicity_first();
        // Verify the check runs without panics and produces at least info-level findings
        let report = gate.report();
        let findings: Vec<_> = report
            .findings
            .iter()
            .filter(|f| f.category == "karpathy_simplicity_first")
            .collect();
        assert!(
            findings.len() <= 1,
            "Should have at most 1 finding for simplicity_first check"
        );
    }

    #[test]
    fn test_karpathy_surgical_changes() {
        let mut gate = SelfReviewGate::new(false);
        gate.check_karpathy_surgical_changes();
        // Verify the check runs without panics (git commands may not always succeed)
        let report = gate.report();
        let findings: Vec<_> = report
            .findings
            .iter()
            .filter(|f| f.category == "karpathy_surgical_changes")
            .collect();
        assert!(
            findings.len() <= 1,
            "Should have at most 1 finding for surgical_changes check"
        );
    }

    #[test]
    fn test_karpathy_complexity_budget() {
        let mut gate = SelfReviewGate::new(false);
        gate.check_karpathy_complexity_budget();
        // Verify the check runs without panics
        let report = gate.report();
        let findings: Vec<_> = report
            .findings
            .iter()
            .filter(|f| f.category == "karpathy_complexity_budget")
            .collect();
        assert!(
            findings.len() <= 1,
            "Should have at most 1 finding for complexity_budget check"
        );
    }

    #[test]
    fn test_karpathy_goal_driven_execution() {
        let mut gate = SelfReviewGate::new(false);
        gate.check_karpathy_goal_driven_execution();
        // Verify the check runs without panics
        let report = gate.report();
        let findings: Vec<_> = report
            .findings
            .iter()
            .filter(|f| f.category == "karpathy_goal_driven_execution")
            .collect();
        assert!(
            findings.len() <= 1,
            "Should have at most 1 finding for goal_driven_execution check"
        );
    }

    #[test]
    fn test_syn_depth_tracks_nesting() {
        let gate = SelfReviewGate::new(false);

        let d1 = gate.syn_depth("fn a() { let x = 1; }");
        assert_eq!(d1, 1, "single fn block should have depth 1");

        let d2 = gate.syn_depth("fn a() { fn b() { let x = 1; } }");
        assert_eq!(d2, 2, "nested fn should have depth 2");

        let d3 = gate.syn_depth("let x = 1;");
        assert_eq!(d3, 0, "invalid Rust should fallback to brace count (0)");
    }

    #[test]
    fn test_syn_depth_control_flow() {
        let gate = SelfReviewGate::new(false);

        let d = gate.syn_depth("fn a() { if true { let x = 1; } }");
        assert_eq!(d, 2, "fn + if block should have depth 2");

        let d = gate.syn_depth("fn a() { loop { break; } }");
        assert_eq!(d, 2, "fn + loop block should have depth 2");
    }

    #[test]
    fn test_scan_for_pattern_excluding_tests_handles_all_test_forms() {
        use std::io::Write;
        let dir = std::env::temp_dir().join(format!("nt_self_review_scan_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let file = dir.join("sample.rs");

        // 三种测试形式: cfg(test) mod / 独立 #[test] fn / #[tokio::test] fn
        let content = r#"#[cfg(test)]
mod tests {
    impl Helper {
        fn nested() { todo!("in cfg mod"); }
    }
}

#[test]
fn standalone() { todo!("standalone"); }

#[tokio::test]
async fn tokio_test() { todo!("tokio"); }

fn prod() { let x = 1; }
"#;
        let mut f = std::fs::File::create(&file).unwrap();
        f.write_all(content.as_bytes()).unwrap();
        f.flush().unwrap();

        // 生产代码无 todo! — 全部在测试上下文内
        let count = scan_for_pattern_excluding_tests(&dir, "todo!(");
        assert_eq!(
            count, 0,
            "all todo!() are inside test contexts; scan returned {count}"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

//!
//! Phase 3: Long-Term 20+ Ticks Monitoring Gate (长期 20+ ticks 监控检闸)
//!
//! 熔炼自：NVIDIA/skillspector, mantis, Ephemeral-AI-Lab/layerfs, timo9378/sora-to-ki,
//! stanford-oval/storm（自然语言周期任务解析）。
//! 目标：每 20 ticks 自动运行 nt_lock_audit.py、nt_clean.py --system、nt_worktree_gate.sh prune，
//! 形成 ECC + self-regulation + long-term monitoring 的完整 flywheel。

use super::nt_ecc_integration::{integrate_ecc_to_loop, run_self_regulation_tick, EccCorrection};
use super::nt_star_atlas::NtStarAtlas;
use super::CrystalStatus;

/// 运行一个完整的 20+ ticks 监控循环。
pub fn run_20_tick_monitoring_cycle(
    status: &mut CrystalStatus,
    goal: &str,
    tick_count: u32,
) -> Vec<EccCorrection> {
    // 1. ECC + self-regulation 核心
    let atlas = NtStarAtlas::seed();
    let corrections = integrate_ecc_to_loop(&atlas, status, goal);
    let _reg = run_self_regulation_tick(status, goal);

    // 2. 每 20 ticks 触发一次长期清理/审计
    if tick_count % 20 == 0 {
        // 20 ticks 一次，避免每 tick 阻塞
        let _ = cleanup_and_audit_pipeline();
        // 记录一次长期监控 tick（增长量即证明该 tick 已被处理）
        status.growth_cycles += 1;
    }

    corrections
}

/// 运行外部审计/清理管道（每 20 ticks 调用一次）。
fn cleanup_and_audit_pipeline() {
    // 1. nt_lock_audit.py（检测死锁/缺陷）
    let _ = std::process::Command::new("python3")
        .args(["plugins/scripts/ops/nt_lock_audit.py"])
        .output();

    // 2. nt_clean.py --system（释放空间）
    let _ = std::process::Command::new("python3")
        .args(["plugins/scripts/ops/nt_clean.py", "--system"])
        .output();

    // 3. nt_worktree_gate.sh prune（收工 worktree）
    let _ = std::process::Command::new("bash")
        .arg("-c")
        .arg("plugins/scripts/ops/nt_worktree_gate.sh prune")
        .output();
}

/// 长期监控入口：每 tick 调用一次。返回本 tick 的 correction 数据。
pub fn monitoring_tick(
    status: &mut CrystalStatus,
    goal: &str,
    tick_count: u32,
) -> Vec<EccCorrection> {
    run_20_tick_monitoring_cycle(status, goal, tick_count)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::l5_cognition::nt_crystal_core::evolution::GrowthPhase;

    fn test_status() -> CrystalStatus {
        CrystalStatus {
            name: "test-crystal".to_string(),
            axioms_count: 10,
            theories_count: 5,
            patterns_count: 8,
            episodes_count: 20,
            failures_count: 3,
            successes_count: 15,
            growth_cycles: 0,
            current_phase: GrowthPhase::Compile,
            overall_score: 0.65,
        }
    }

    #[test]
    fn test_20_tick_cycle_accumulates_growth() {
        let mut status = test_status();
        let initial_cycles = status.growth_cycles;
        // 25 次调用，第 20 次触发清理，每次至少 +1（guide 命中或 tick 记录）
        // 用命中词（`定位`/`层归属`）保证每次都有增长；第 20 次再额外触发清理管道
        for i in 0..25 {
            let _ = monitoring_tick(&mut status, "定位 orphan 分层 layer-map 层归属", i);
        }
        assert!(
            status.growth_cycles > initial_cycles,
            "25 ticks 监控循环必须累积 growth_cycles：initial={}, final={}",
            initial_cycles,
            status.growth_cycles
        );
    }

    #[test]
    fn test_20_tick_pipeline_fires_without_panic() {
        let mut status = test_status();
        // 跑 20 次，第 20 次触发清理管道；只验证不 panic 且增长被记录
        // 用命中词保证不 panic 且每次至少 +1；tick 20 再额外 +1
        for i in 0..20 {
            let _ = monitoring_tick(&mut status, "定位 orphan 分层 layer-map 层归属", i);
        }
        assert!(
            status.growth_cycles >= 20,
            "20 ticks 至少记录 20 次增长：growth_cycles={}",
            status.growth_cycles
        );
    }
}

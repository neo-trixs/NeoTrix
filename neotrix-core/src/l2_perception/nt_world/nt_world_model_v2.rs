//! WorldModelV2 — 下一代世界预测引擎
//!
//! 集成 JEPA + E8 + Active Inference + IIT Φ 的统一预测接口。
//!
//! 全链路: JEPA(latent预测) → E8(64卦演化) → ActiveInference(自由能)
//!                                             → IIT(集成信息Φ)
//!
//! 从 nt_world_model.rs 拆分 (Session 30: 880→660行)

use super::nt_world_model::{WorldModel, Context};
use super::nt_world_jepa::JepaWorldModel;
use super::nt_world_e8::E8WorldModel;
use super::nt_world_infer::{ActiveInferenceEngine, FreeEnergyReport};
// Local types — layer-safe (no L5 nt_core_iit_phi dependency)
#[derive(Debug, Clone)]
pub struct PhiReport {
    pub phi: f64,
    pub sigma: f64,
}

#[derive(Debug, Clone)]
pub struct IITPhiCalculator {
    pub sigma: f64,
}

impl IITPhiCalculator {
    pub fn new() -> Self {
        Self { sigma: 0.5 }
    }

    /// Layer-safe phi proxy: L2 must not depend on the L5 IIT engine, so
    /// this reports a normalized variance-based integration signal instead
    /// of a hardcoded constant. 0 for a dead/flat state, rising with
    /// multi-dimensional activation spread.
    fn compute_phi(&self, state: &[f64]) -> f64 {
        if state.len() < 2 {
            return 0.0;
        }
        let mean = state.iter().sum::<f64>() / state.len() as f64;
        let var = state.iter().map(|v| (v - mean) * (v - mean)).sum::<f64>() / state.len() as f64;
        // Normalize: 1.0 for unit-variance activation, saturating above.
        (var.sqrt()).min(1.0)
    }

    pub fn analyze_state(&self, state: &[f64]) -> PhiReport {
        PhiReport {
            phi: self.compute_phi(state),
            sigma: self.sigma,
        }
    }

    pub fn compute_from_state(&self, state: &[f64]) -> PhiReport {
        PhiReport {
            phi: self.compute_phi(state),
            sigma: self.sigma,
        }
    }

    pub fn with_sigma(mut self, sigma: f64) -> Self {
        self.sigma = sigma;
        self
    }
}

impl Default for IITPhiCalculator {
    fn default() -> Self {
        Self::new()
    }
}

/// V2 世界模型: 传统 WorldModel + JEPA + E8 + Active Inference + IIT
pub struct WorldModelV2 {
    pub legacy: WorldModel,
    pub jepa: JepaWorldModel,
    pub e8: E8WorldModel,
    pub nt_world_infer: ActiveInferenceEngine,
    pub iit: IITPhiCalculator,
    pub prediction_cache: Vec<f64>,
    pub last_jepa_energy: f64,
    pub last_e8_energy: f64,
    pub prediction_cycles: u64,
}

impl WorldModelV2 {
    /// `input_dim` 接入晶体 jepa 通路（2026-10-10 JEPA-Anything 吸收）：
    /// 此前忽略（`_input_dim`）且 jepa 恒为未配置桩 ⇒ 每次预测走降级零值；
    /// 现用确定性 OPF 基线（4 因子，`nt_world_jepa::FactoredPredictor`），
    /// 输出为**计算出的基线值**（仍标注 baseline，非训练智能）。
    /// 想要回降级零值语义请显式把 `jepa` 换回 `JepaWorldModel::new()`。
    pub fn new(num_experts: usize, input_dim: usize) -> Self {
        Self {
            legacy: WorldModel::new(num_experts),
            jepa: JepaWorldModel::with_factored(input_dim.max(1), 4),
            e8: E8WorldModel::new(),
            nt_world_infer: ActiveInferenceEngine::new(),
            iit: IITPhiCalculator::new(),
            prediction_cache: Vec::new(),
            last_jepa_energy: 0.0,
            last_e8_energy: 0.0,
            prediction_cycles: 0,
        }
    }

    pub fn predict_all(&self, context_features: &[f64]) -> (f64, f64, f64) {
        let (z_pred, jepa_energy) = match self.jepa.predict(context_features) {
            Ok(v) => v,
            Err(_) => return (0.0, 0.0, 0.0),
        };
        let e8_energy = {
            let mut e8 = self.e8.clone();
            e8.from_jepa_latent(&z_pred);
            e8.evolve_n(3, 1.0);
            e8.energy()
        };
        let ctx = Context::from_task_description("predict");
        let _expert_scores = self.legacy.predict_expert_performance(
            &vec![0.0; 64], &ctx, &[0],
        );
        (jepa_energy, e8_energy, 0.5)
    }

    pub fn run_prediction_cycle(&mut self, context_features: &[f64]) -> (FreeEnergyReport, f64, bool) {
        self.prediction_cycles += 1;
        let (z_pred, jepa_energy) = match self.jepa.predict(context_features) {
            Ok(v) => v,
            Err(_) => return (self.nt_world_infer.compute_free_energy(0.0, 0.0, 0.0), 0.0, false),
        };
        self.last_jepa_energy = jepa_energy;
        self.e8.from_jepa_latent(&z_pred);
        self.e8.evolve_n(3, 1.0);
        let e8_entropy = self.e8.entropy();
        let e8_energy = self.e8.energy();
        let e8_energy_gradient = e8_energy - self.last_e8_energy;
        self.last_e8_energy = e8_energy;
        let fe_report = self.nt_world_infer.compute_free_energy(
            jepa_energy, e8_entropy, e8_energy_gradient,
        );
        let phi_value = self.iit.analyze_state(&self.e8.current_state.vector).phi;
        let anomaly = self.jepa.detect_anomaly(context_features, 2.0).unwrap_or(false);
        self.prediction_cache = z_pred;
        (fe_report, phi_value, anomaly)
    }

    pub fn _train_jepa(&mut self, x: &[f64], y: &[f64]) -> f64 {
        self.jepa.train_step(x, y).map(|(loss, _, _, _)| loss).unwrap_or(0.0)
    }

    pub fn detect_anomaly(&self, features: &[f64], threshold: f64) -> bool {
        self.jepa.detect_anomaly(features, threshold).unwrap_or(false)
    }

    pub fn _free_energy_report(&mut self) -> FreeEnergyReport {
        self.nt_world_infer.compute_free_energy(
            self.last_jepa_energy, 0.0, 0.0,
        )
    }

    pub fn phi_report(&self) -> PhiReport {
        self.iit.compute_from_state(&self.e8.current_state.vector)
    }

    pub fn with_precision(mut self, precision: f64) -> Self {
        self.nt_world_infer.nt_world_sense_precision = precision;
        self
    }

    pub fn with_temperature(mut self, temperature: f64) -> Self {
        self.nt_world_infer.temperature = temperature;
        self
    }

    pub fn _with_phi_sigma(mut self, sigma: f64) -> Self {
        self.iit = self.iit.with_sigma(sigma);
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_nt_world_model_v2_new() {
        let wm = WorldModelV2::new(4, 64);
        assert_eq!(wm.prediction_cycles, 0);
    }

    #[test]
    fn test_predict_all_returns_valid() {
        let wm = WorldModelV2::new(4, 64);
        let features = (0..64).map(|i| (i as f64) / 64.0).collect::<Vec<_>>();
        let (jepa_energy, e8_energy, _) = wm.predict_all(&features);
        assert!(jepa_energy >= 0.0);
        assert!(e8_energy >= 0.0);
    }

    #[test]
    fn test_prediction_cycle_runs() {
        let mut wm = WorldModelV2::new(4, 64);
        let features = (0..64).map(|i| (i as f64) / 64.0).collect::<Vec<_>>();
        let (fe, phi, anomaly) = wm.run_prediction_cycle(&features);
        assert!(fe.variational_fe.is_finite());
        assert!(phi >= 0.0);
        assert_eq!(wm.prediction_cycles, 1);
        // anomaly could be true or false, just check no panic
        let _ = anomaly;
    }

    #[test]
    fn test_configure_methods() {
        let wm = WorldModelV2::new(4, 64)
            .with_precision(2.0)
            .with_temperature(1.0)
            ._with_phi_sigma(0.2);
        assert!((wm.nt_world_infer.nt_world_sense_precision - 2.0).abs() < 1e-10);
        assert!((wm.nt_world_infer.temperature - 1.0).abs() < 1e-10);
        assert!((wm.iit.sigma - 0.2).abs() < 1e-10);
    }
}

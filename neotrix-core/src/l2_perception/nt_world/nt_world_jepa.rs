//! JEPA World Model — JepaWorldModel
//!
//! 本文件两种预测器分工（2026-10-10 定，勿合并）：
//! - `JepaPredictor`（echo 基线，f32）：horizon rollout / 不确定性路径
//!   （panorama_pipeline encode、全脑 cortex uncertainty、prepare_call confidence），
//!   三处活路依赖其 f32 回放语义，改动即改行为。
//! - `FactoredPredictor`（OPF 因子基线，f64）：daemon 能量路径
//!   （`WorldModelV2`），因子级能量可定位。
//!
//! 数值类型与不确定性模型不同，统一实现即引入静默精度/行为漂移；
//! 真统一发生在训练权重到位时（两者同换），不在基线期。
//! 方法来源：JEPA-Anything（Gen-Verse，Apache-2.0 —— **只取其 README 与
//! 所引论文已发表的方法思想（OPF：latent 状态 → 正交互补因子 → 各自预测
//! 通路 → 重组），不复制其任何代码**）。
//!
//! 两档语义（泾渭分明）：
//! - `new()` ＝ 未配置（dim 0）：`predict`/`encode` 照旧返回 `Err`
//!   （历史行为 preserved；显式"没配好"不断言任何事）。
//! - `with_factored(d, k)` ＝ 确定性 OPF 基线：可计算值，但**不是训练出的智能**，
//!   处处标注 baseline。训练权重一到即整体替换（见各函数文档）。///
///   Error returned when JEPA model is not integrated.
const JEPA_NOT_WIRED: &str =
    "JEPA world model not wired: requires Joint Embedding Predictive Architecture model integration";

/// OPF 因子描述：半开坐标区间 + 本因子通路的仿射参数。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FactorSpec {
    /// 因子覆盖的起始坐标（含）。
    pub start: usize,
    /// 因子覆盖的结束坐标（不含）。
    pub end: usize,
    /// 每坐标权重（与区间等长）+ 偏置。
    pub weights: Vec<f64>,
    /// 偏置。
    pub bias: f64,
}

/// OPF 启发的因子化预测器（确定性基线，非训练）。
///
/// 结构映射（JEPA-Anything OPF → 本实现的无训练实例化）：
/// - 正交互补因子 → **不交坐标划分**（不交子空间天然正交；学习型投影需训练，此处诚实声明不用）。
/// - 各自预测通路 → 每因子独立仿射 + tanh（只读本因子坐标 = 通路隔离）。
/// - 重组 → 按坐标拼接（恒等重组，显式保留结构位）。
/// - 权重 → 下标纯函数（可复现、无随机源；训练值一到即替换整块）。
///
/// 与单体 echo 基线（`JepaPredictor`）的区别：因子级能量使异常可定位到因子，
/// 且每因子是独立参数块（未来训练可逐因子替换而不改结构）。
#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct FactoredPredictor {
    /// 隐空间总维数。
    pub latent_dim: usize,
    /// 因子表（覆盖 `[0, latent_dim)`，互不重叠）。
    pub factors: Vec<FactorSpec>,
}

impl FactoredPredictor {
    /// 确定性权重：下标纯函数，值域 `[-0.5, 0.5)`，无随机源、可复现。
    /// 这是**未训练占位**，不是学到的 —— 训练后整块替换。
    fn weight(factor_idx: usize, coord_idx: usize) -> f64 {
        let h = factor_idx
            .wrapping_mul(0x9E3779B9)
            .wrapping_add(coord_idx.wrapping_mul(0x85EBCA6B))
            % 1000;
        (h as f64) / 1000.0 - 0.5
    }

    /// 构造：`latent_dim` 按 `n_factors` 连续划分（前 `rem` 个因子多一坐标）。
    /// `n_factors` 钳到 `[1, max(latent_dim, 1)]`；`latent_dim == 0` ⇒ 空表。
    pub fn new(latent_dim: usize, n_factors: usize) -> Self {
        if latent_dim == 0 {
            return Self { latent_dim: 0, factors: Vec::new() };
        }
        let k = n_factors.clamp(1, latent_dim);
        let base = latent_dim / k;
        let rem = latent_dim % k;
        let mut factors = Vec::with_capacity(k);
        let mut start = 0;
        for fi in 0..k {
            let len = base + usize::from(fi < rem);
            let end = start + len;
            let weights = (start..end).map(|ci| Self::weight(fi, ci)).collect();
            factors.push(FactorSpec {
                start,
                end,
                weights,
                bias: Self::weight(fi, usize::MAX / 2),
            });
            start = end;
        }
        Self { latent_dim, factors }
    }

    /// 因子数。
    pub fn n_factors(&self) -> usize {
        self.factors.len()
    }

    /// 预测：每因子独立仿射 + tanh 后按坐标拼接（输出长 == `latent_dim`）。
    /// 缺失坐标按 0.0 补（文档化兜底，不静默；调用方应给满维输入）。
    pub fn predict(&self, input: &[f64]) -> Vec<f64> {
        let mut out = vec![0.0; self.latent_dim];
        for f in self.factors.iter() {
            let mut sum = f.bias;
            for (j, ci) in (f.start..f.end).enumerate() {
                // `weights` 长度理论上恒等于区间长；仍用 get 兜底
                // （FactorSpec 字段是 pub 的，防手构错位 panic）。
                sum += f.weights.get(j).copied().unwrap_or(0.0)
                    * input.get(ci).copied().unwrap_or(0.0);
            }
            let y = sum.tanh();
            for ci in f.start..f.end {
                // 同一因子内坐标共享通路输出（结构性选择：因子是预测原子，
                // 不是坐标；要坐标级分辨率请增大因子数）。
                if let Some(slot) = out.get_mut(ci) {
                    *slot = y;
                }
            }
        }
        out
    }

    /// 因子级能量：各因子输出的均方（**激活能量**，不是 JEPA 预测误差能量 ——
    /// 后者需要目标编码，此处无目标可对；用于因子间异常比较）。
    pub fn factor_energies(&self, pred: &[f64]) -> Vec<f64> {
        self.factors
            .iter()
            .map(|f| {
                let n = (f.end - f.start).max(1) as f64;
                let s: f64 = (f.start..f.end)
                    .map(|ci| pred.get(ci).copied().unwrap_or(0.0))
                    .map(|v| v * v)
                    .sum();
                s / n
            })
            .collect()
    }

    /// 总能量：全向量均方（== 因子能量按宽度加权平均；单调、可比）。
    pub fn total_energy(&self, pred: &[f64]) -> f64 {
        if self.latent_dim == 0 {
            return 0.0;
        }
        let s: f64 = pred.iter().take(self.latent_dim).map(|v| v * v).sum();
        s / self.latent_dim as f64
    }

    /// 不确定性估计（与 echo 版 `predict_with_uncertainty` 同形，便于未来互换）。
    ///
    /// 区别是诚实的：echo 版返回**固定**方差 0.01（占位常量）；
    /// 本版返回**实测**因子能量（每坐标取其所属因子的能量）。
    /// 均值与 `predict` 一致。
    pub fn predict_with_uncertainty(&self, input: &[f64]) -> (Vec<f64>, Vec<f64>) {
        let mean = self.predict(input);
        let energies = self.factor_energies(&mean);
        let mut var = vec![0.0; self.latent_dim];
        for (fi, f) in self.factors.iter().enumerate() {
            let e = energies.get(fi).copied().unwrap_or(0.0);
            for ci in f.start..f.end {
                if let Some(slot) = var.get_mut(ci) {
                    *slot = e;
                }
            }
        }
        (mean, var)
    }

    /// 带校准置信的预测（与 echo 版 `predict_with_confidence` 同形）。
    ///
    /// `confidence = 1/(1+energy)`（单调有界；**未校准基线**，真校准需数据）、
    /// `uncertainty = total_energy`。调用方拿到三元组即可替换 echo 版调用
    /// （类型均为 `Vec<f64>/f64/f64`），但**活路迁移需另行评审**
    /// （会改变 cortex 循环的实际 dynamics，行为不可知测试覆盖不到）。
    pub fn predict_with_confidence(&self, input: &[f64]) -> (Vec<f64>, f64, f64) {
        let mean = self.predict(input);
        let energy = self.total_energy(&mean);
        (mean, 1.0 / (1.0 + energy), energy)
    }
}

#[derive(Clone)]
pub struct JepaWorldModel {
    /// 为空（dim 0）时保持历史行为：`predict`/`encode` 返回 `Err`。
    predictor: FactoredPredictor,
}

impl Default for JepaWorldModel {
    fn default() -> Self {
        Self::new()
    }
}

impl JepaWorldModel {
    /// Create a new JEPA world model placeholder (dim 0).
    ///
    /// 历史行为 preserved：此构造体的 `predict`/`encode` 返回 `Err`
    /// （显式"没配好"不断言任何事）。
    pub fn new() -> Self {
        Self { predictor: FactoredPredictor::new(0, 0) }
    }

    /// 带确定性 OPF 基线的构造：`predict`/`encode` 返回计算值（仍标注 baseline）。
    pub fn with_factored(latent_dim: usize, n_factors: usize) -> Self {
        Self { predictor: FactoredPredictor::new(latent_dim, n_factors) }
    }

    /// Predict world state from input features.
    ///
    /// 未配置（dim 0）→ `Err`（历史行为）；已配置 → OPF 基线 `(预测, 能量)`。
    pub fn predict(&self, input: &[f64]) -> Result<(Vec<f64>, f64), String> {
        if self.predictor.latent_dim == 0 {
            return Err(JEPA_NOT_WIRED.into());
        }
        let pred = self.predictor.predict(input);
        let energy = self.predictor.total_energy(&pred);
        Ok((pred, energy))
    }

    /// Encode features into latent representation.
    ///
    /// 诚实坍缩声明：无训练编码器时，encode ≡ 因子投影（与 predict 同一变换）。
    /// 训练编码器一到，此函数即改走编码器（predict 保持因子通路）。
    /// 未配置 → `Err`（历史行为）。
    pub fn encode(&self, features: &[f64]) -> Result<Vec<f64>, String> {
        if self.predictor.latent_dim == 0 {
            return Err(JEPA_NOT_WIRED.into());
        }
        Ok(self.predictor.predict(features))
    }

    /// Detect anomalies via energy-based scoring.
    ///
    /// Returns `Err` because anomaly detection is not wired.
    pub fn detect_anomaly(&self, _features: &[f64], _threshold: f64) -> Result<bool, String> {
        Err(JEPA_NOT_WIRED.into())
    }

    /// Run a single contrastive learning training step.
    ///
    /// Returns `Err` because training pipeline is not wired.
    pub fn train_step(&mut self, _x: &[f64], _y: &[f64]) -> Result<(f64, Vec<f64>, Vec<f64>, f64), String> {
        Err(JEPA_NOT_WIRED.into())
    }

    /// Predict with calibrated confidence estimation.
    ///
    /// 未配置（dim 0）→ `Err`（历史行为）；已配置 → OPF 基线三元组
    /// （`confidence = 1/(1+energy)` 未校准基线，真校准需数据）。
    /// 2026-10-10：此前恒返 `Err`，致 `nt_prepare_call` 的 jepa_prior 永空；
    /// 现按 dim 门控接通（`encode` 同门，语义一致）。
    pub fn predict_with_confidence(&self, features: &[f64]) -> Result<(Vec<f64>, f64, f64), String> {
        if self.predictor.latent_dim == 0 {
            return Err(JEPA_NOT_WIRED.into());
        }
        Ok(self.predictor.predict_with_confidence(features))
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct JepaPredictor {
    pub latent_dim: usize,
    pub hidden_dim: usize,
    /// 实预测器槽位：`None` = 历史 echo 基线（均值回放 + 固定方差 0.01）；
    /// `Some` = OPF `FactoredPredictor` 接管（输入相关均值 + 实测因子能量）。
    /// 2026-10-10 活路迁移：`PredictiveCortex::new` 经 `with_factored` 构造，
    /// 其余构造点（sense/测试）保持 echo。
    #[serde(default)]
    pub factored: Option<FactoredPredictor>,
}

impl JepaPredictor {
    /// Create a new JEPA predictor with a deterministic persistence baseline.
    ///
    /// Mean echoes input (truncated/padded to `latent_dim`); variance is a
    /// fixed small constant until a real JEPA predictor is integrated.
    pub fn new(latent_dim: usize, hidden_dim: usize) -> Self {
        Self { latent_dim, hidden_dim, factored: None }
    }

    /// Factored-backed 构造：`factored.latent_dim` 应等于 `latent_dim`
    /// （不等时 `predict` 按本结构体 `latent_dim` 截断/补齐，与 echo 同形）。
    pub fn with_factored(
        latent_dim: usize,
        hidden_dim: usize,
        factored: FactoredPredictor,
    ) -> Self {
        Self { latent_dim, hidden_dim, factored: Some(factored) }
    }

    /// 是否已接管（cortex 循环健康检查用）。
    pub fn is_factored(&self) -> bool {
        self.factored.is_some()
    }

    /// Predict latent state from input features.
    ///
    /// Deterministic persistence baseline: echoes `input` truncated/padded
    /// to `latent_dim` until a real JEPA predictor is integrated. Returns
    /// `Ok` so downstream horizon rollout can produce `horizon` steps.
    pub fn predict(&self, input: &[f32]) -> Result<Vec<f32>, String> {
        if self.latent_dim == 0 {
            return Ok(Vec::new());
        }
        if let Some(ref f) = self.factored {
            let input64: Vec<f64> = input.iter().map(|&x| x as f64).collect();
            let mean = f.predict(&input64);
            let mut out = Vec::with_capacity(self.latent_dim);
            for i in 0..self.latent_dim {
                out.push(mean.get(i).copied().unwrap_or(0.0) as f32);
            }
            return Ok(out);
        }
        let mut out = Vec::with_capacity(self.latent_dim);
        for i in 0..self.latent_dim {
            let v = match input.get(i) {
                Some(&x) => x,
                None => 0.0,
            };
            out.push(v);
        }
        Ok(out)
    }

    /// Predict with uncertainty estimation via MC Dropout or ensemble.
    ///
    /// Deterministic persistence baseline: mean echoes `input`
    /// truncated/padded to `latent_dim`; variance is a fixed small constant
    /// (0.01 → step confidence ≈ 0.905) until a real JEPA predictor with
    /// MC Dropout/ensemble is integrated.
    pub fn predict_with_uncertainty(&self, input: &[f64], _n_samples: usize) -> Result<(Vec<f64>, Vec<f64>), String> {
        if self.latent_dim == 0 {
            return Ok((Vec::new(), Vec::new()));
        }
        if let Some(ref f) = self.factored {
            let (mut mean, mut var) = f.predict_with_uncertainty(input);
            mean.resize(self.latent_dim, 0.0);
            var.resize(self.latent_dim, 0.0);
            mean.truncate(self.latent_dim);
            var.truncate(self.latent_dim);
            return Ok((mean, var));
        }
        let mut mean = Vec::with_capacity(self.latent_dim);
        for i in 0..self.latent_dim {
            let v = match input.get(i) {
                Some(&x) => x,
                None => 0.0,
            };
            mean.push(v);
        }
        let variance = vec![0.01; self.latent_dim];
        Ok((mean, variance))
    }
}

#[cfg(test)]
mod factored_tests {
    use super::*;

    /// 划分覆盖全维且互不重叠（OPF 正交性的无训练实例化）。
    #[test]
    fn partition_covers_dim_disjoint() {
        for (dim, k) in [(64usize, 4usize), (10, 3), (1, 4), (7, 7), (5, 1)] {
            let p = FactoredPredictor::new(dim, k);
            let want_k = k.clamp(1, dim);
            assert_eq!(p.n_factors(), want_k, "dim={dim} k={k}");
            let mut covered = vec![false; dim];
            for f in &p.factors {
                for ci in f.start..f.end {
                    assert!(!covered[ci], "重叠 dim={dim} k={k} ci={ci}");
                    covered[ci] = true;
                }
                assert_eq!(f.weights.len(), f.end - f.start);
            }
            assert!(covered.iter().all(|&c| c), "未覆盖全 dim={dim} k={k}");
        }
    }

    /// 确定性：同输入两次输出逐位一致（无随机源）。
    #[test]
    fn predict_is_deterministic() {
        let p = FactoredPredictor::new(32, 4);
        let x: Vec<f64> = (0..32).map(|i| (i as f64) * 0.1 - 1.0).collect();
        let a = p.predict(&x);
        let b = FactoredPredictor::new(32, 4).predict(&x);
        assert_eq!(a.len(), 32);
        assert_eq!(a, b);
    }

    /// 能量语义：全零输入 → 偏置 tanh 的均方（有限非负）；能量恒非负。
    #[test]
    fn energies_nonnegative_finite() {
        let p = FactoredPredictor::new(16, 4);
        let x = vec![0.0; 16];
        let pred = p.predict(&x);
        let es = p.factor_energies(&pred);
        assert_eq!(es.len(), 4);
        for e in &es {
            assert!(e.is_finite() && *e >= 0.0);
        }
        assert!(p.total_energy(&pred) >= 0.0);
    }

    /// 未配置保持历史行为：dim 0 的 predict/encode 返回 Err。
    #[test]
    fn unconfigured_still_errors() {
        let m = JepaWorldModel::new();
        assert!(m.predict(&[1.0, 2.0]).is_err());
        assert!(m.encode(&[1.0]).is_err());
    }

    /// 已配置输出计算值（基线，非 Err）。
    #[test]
    fn factored_predicts_values() {
        let m = JepaWorldModel::with_factored(16, 4);
        let x: Vec<f64> = (0..16).map(|i| (i as f64) * 0.05).collect();
        let (pred, energy) = m.predict(&x).expect("factored baseline must compute");
        assert_eq!(pred.len(), 16);
        assert!(energy.is_finite() && energy >= 0.0);
        let enc = m.encode(&x).expect("encode must compute");
        assert_eq!(enc.len(), 16);
    }

    /// 不确定性：均值与 predict 一致；方差分量 = 所属因子能量（非常量）。
    #[test]
    fn uncertainty_is_measured_not_constant() {
        let p = FactoredPredictor::new(16, 4);
        let x: Vec<f64> = (0..16).map(|i| (i as f64) * 0.1).collect();
        let (mean, var) = p.predict_with_uncertainty(&x);
        assert_eq!(mean, p.predict(&x));
        assert_eq!(var.len(), 16);
        // 同一因子内方差相等（结构不断言具体值，只断言形状）。
        assert_eq!(var[0], var[3]);
        assert!(var.iter().all(|v| v.is_finite() && *v >= 0.0));
    }

    /// 置信度：单调有界，零输入高置信（能量≈偏置量级小）。
    #[test]
    fn confidence_bounded_monotone() {
        let p = FactoredPredictor::new(16, 4);
        let (_, c0, u0) = p.predict_with_confidence(&vec![0.0; 16]);
        let (_, c1, u1) = p.predict_with_confidence(&vec![10.0; 16]);
        assert!((0.0..=1.0).contains(&c0) && (0.0..=1.0).contains(&c1));
        assert!(u0 >= 0.0 && u1 >= 0.0);
        // 大输入 → 大能量 → 低置信（单调性不断言具体数值）。
        assert!(c1 <= c0);
    }

    /// 活路迁移表征（2026-10-10，供人审 before/after）：
    /// echo（`new`）均值回放输入、方差恒 0.01；
    /// factored（`with_factored`）均值输入相关、方差随输入变化。
    #[test]
    fn with_factored_differs_from_echo() {
        let x: Vec<f64> = (0..32).map(|i| (i as f64) * 0.1 - 1.0).collect();
        let echo = JepaPredictor::new(32, 64);
        let wired =
            JepaPredictor::with_factored(32, 64, FactoredPredictor::new(32, 4));
        assert!(wired.is_factored());
        assert!(!echo.is_factored());
        let (echo_mean, echo_var) = echo.predict_with_uncertainty(&x, 5).expect("echo");
        let (w_mean, w_var) = wired.predict_with_uncertainty(&x, 5).expect("wired");
        // echo 形状：均值==输入回放，方差恒 0.01。
        assert_eq!(echo_mean, x);
        assert!(echo_var.iter().all(|&v| v == 0.01));
        // wired 形状：有限、满维、方差非常量（输入相关）。
        assert_eq!(w_mean.len(), 32);
        assert!(w_mean.iter().all(|v| v.is_finite()));
        assert!(w_var.iter().all(|v| v.is_finite() && *v >= 0.0));
        let first = w_var[0];
        assert!(w_var.iter().any(|&v| v != first), "方差应随因子变化");
        // dim 0 两种构造都保持历史行为。
        let (e0, v0) = JepaPredictor::new(0, 0)
            .predict_with_uncertainty(&[], 5)
            .expect("dim0");
        assert!(e0.is_empty() && v0.is_empty());
    }

    /// `JepaWorldModel::predict_with_confidence` dim 门控：
    /// 未配置 Err（历史），已配置 Ok（此前恒 Err 致 prepare_call 先验永空）。
    #[test]
    fn world_model_confidence_gated_by_dim() {
        assert!(JepaWorldModel::new().predict_with_confidence(&[1.0]).is_err());
        let (pred, conf, unc) = JepaWorldModel::with_factored(8, 2)
            .predict_with_confidence(&[0.5; 8])
            .expect("configured must compute");
        assert_eq!(pred.len(), 8);
        assert!((0.0..=1.0).contains(&conf));
        assert!(unc.is_finite() && unc >= 0.0);
    }
}

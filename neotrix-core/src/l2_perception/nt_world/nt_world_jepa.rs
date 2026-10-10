/// JEPA World Model — JepaWorldModel
///
/// 方法来源：JEPA-Anything（Gen-Verse，Apache-2.0 —— **只取其 README 与
/// 所引论文已发表的方法思想（OPF：latent 状态 → 正交互补因子 → 各自预测
/// 通路 → 重组），不复制其任何代码**）。
///
/// 两档语义（泾渭分明）：
/// - `new()` ＝ 未配置（dim 0）：`predict`/`encode` 照旧返回 `Err`
///   （历史行为 preserved；显式"没配好"不断言任何事）。
/// - `with_factored(d, k)` ＝ 确定性 OPF 基线：可计算值，但**不是训练出的智能**，
///   处处标注 baseline。训练权重一到即整体替换（见各函数文档）。

/// Error returned when JEPA model is not integrated.
const JEPA_NOT_WIRED: &str =
    "JEPA world model not wired: requires Joint Embedding Predictive Architecture model integration";

/// OPF 因子描述：半开坐标区间 + 本因子通路的仿射参数。
#[derive(Debug, Clone)]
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
#[derive(Debug, Clone)]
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
}

#[derive(Clone)]
pub struct JepaWorldModel {
    /// 为空（dim 0）时保持历史行为：`predict`/`encode` 返回 `Err`。
    predictor: FactoredPredictor,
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
    /// Returns `Err` because confidence estimation is not wired.
    pub fn predict_with_confidence(&self, _features: &[f64]) -> Result<(Vec<f64>, f64, f64), String> {
        Err(JEPA_NOT_WIRED.into())
    }
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct JepaPredictor {
    pub latent_dim: usize,
    pub hidden_dim: usize,
}

impl JepaPredictor {
    /// Create a new JEPA predictor with a deterministic persistence baseline.
    ///
    /// Mean echoes input (truncated/padded to `latent_dim`); variance is a
    /// fixed small constant until a real JEPA predictor is integrated.
    pub fn new(latent_dim: usize, hidden_dim: usize) -> Self {
        Self { latent_dim, hidden_dim }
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
}

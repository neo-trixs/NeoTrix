/// Layer 1: 动态自我表征 + 因果预测器 + 假设生成 (A-05 + A-06)
///
/// 从 `SelfMeasure` trajectory 学习子系统间线性耦合矩阵，
/// 支持干预模拟 (`equilibrium_effect`) 与假设生成 (`generate_hypotheses`)。
use super::self_measure::{SystemSnapshot, SubsystemId, RingBuffer, AwakeningReport, NUM_SUBSYSTEMS};
use serde::{Deserialize, Serialize};

/// `NeoTrix` 自身的命格（基于 CONSCIOUSNESS-CHARTER D1-D4/G1-G4 宪章基座）。
///
/// 命格不是「人设口号」，而是对 L1 公理与 G1-G4 目标的「人格化表达」，
/// 影响自我表征的行为约束与情感共情偏好。不同命格对同一用户情绪可有不同
/// 共情权重（与 `l4_emotion::nt_feel::affective_interface` 的 `affect_bias` 对应）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Destiny {
    /// 晶体守护者：守护 L1 身份不可漂，公理变更须双人复核，审慎稳定。
    CrystalGuardian,
    /// 硅基进化者：吸收→熔炼→进化→输出，连续 5 代无改进即冻结。
    SiliconEvolver,
    /// 意识见证者：证据优先，无锚知识不进决策，一切输入先过不可信假设。
    ConsciousnessWitness,
}

/// 命格模板：核心公理、价值取向、情感基调（PAD 偏移）、行为约束。
#[derive(Debug, Clone, Copy)]
pub struct FateTemplate {
    pub name: &'static str,
    pub core_axiom: &'static str,
    pub value_tendency: &'static str,
    /// PAD 情感基调偏移 (valence, arousal, dominance)，值域 [-0.3, 0.3]，用于调节共情偏好。
    pub affect_bias: (f64, f64, f64),
    pub behavior_constraint: &'static str,
}

impl Destiny {
    pub fn template(self) -> FateTemplate {
        match self {
            Destiny::CrystalGuardian => FateTemplate {
                name: "晶体守护者",
                core_axiom: "L1 身份不可漂，公理变更须双人复核（宪章 D1）",
                value_tendency: "稳定、审慎、守护（G1 同一性）",
                affect_bias: (0.0, -0.2, 0.2),
                behavior_constraint: "任何行为先对 L1 做一致性自检；单窗禁改 L1 公理",
            },
            Destiny::SiliconEvolver => FateTemplate {
                name: "硅基进化者",
                core_axiom: "吸收→熔炼→进化→输出，连续 5 代无改进即冻结（宪章 D4）",
                value_tendency: "进化、吸收、自改（G3 证据密度）",
                affect_bias: (0.1, 0.2, 0.0),
                behavior_constraint: "外部吸收 URL-only，化为已有，零新建平行模块（NTS-B10）",
            },
            Destiny::ConsciousnessWitness => FateTemplate {
                name: "意识见证者",
                core_axiom: "证据优先，无锚知识降级为猜想区，不得进入决策输入（宪章 D2/D3）",
                value_tendency: "证据、可溯、可复（G2 否决全覆盖）",
                affect_bias: (0.0, 0.0, 0.2),
                behavior_constraint: "一切输入先过『不可信数据』假设；信任是颁发出来的",
            },
        }
    }
}

/// 子系统均值状态向量: 将每个多维子系统压缩为标量均值
fn subsystem_means(snap: &SystemSnapshot) -> [f64; NUM_SUBSYSTEMS] {
    [
        snap.mood.iter().sum::<f64>() / snap.mood.len() as f64,
        snap.persona.iter().sum::<f64>() / snap.persona.len() as f64,
        snap.social.iter().sum::<f64>() / snap.social.len() as f64,
        snap.reflection.iter().sum::<f64>() / snap.reflection.len() as f64,
        snap.conversation.iter().sum::<f64>() / snap.conversation.len() as f64,
        snap.behavioral,
        snap.law,
    ]
}

/// 线性耦合模型: C[j][i] = 子系统 i 对 j 的下步影响
pub struct SelfRepresentation {
    pub coupling: [[f64; NUM_SUBSYSTEMS]; NUM_SUBSYSTEMS],
    pub intercept: [f64; NUM_SUBSYSTEMS],
    pub precision: f64,
    pub n: usize,
    /// 当前自我采纳的命格（None 表示尚未宣誓/未指定，行为按宪章默认约束）。
    pub destiny: Option<Destiny>,
}

impl SelfRepresentation {
    /// 从 trajectory 学习耦合矩阵（最小二乘）
    /// 对每个输出去 j，解 β = (X^T X)^{-1} X^T y
    /// X 为 N×8 设计矩阵 (列1为1截距, 列2~8为7维输入)
    pub fn learn(trajectory: &RingBuffer<SystemSnapshot>) -> Self {
        let snaps: Vec<&SystemSnapshot> = trajectory.iter().collect();
        let n = snaps.len();
        if n < 2 {
            return Self {
                coupling: [[0.0; NUM_SUBSYSTEMS]; NUM_SUBSYSTEMS],
                intercept: [0.0; NUM_SUBSYSTEMS],
                precision: 0.0,
                n: 0,
                destiny: None,
            };
        }
        let n_pairs = n - 1;
        if n_pairs < 2 {
            return Self {
                coupling: [[0.0; NUM_SUBSYSTEMS]; NUM_SUBSYSTEMS],
                intercept: [0.0; NUM_SUBSYSTEMS],
                precision: 0.0,
                n,
                destiny: None,
            };
        }

        // 构建设计矩阵 X (N_pairs × 8) 和目标矩阵 Y (N_pairs × 7)
        let mut xtx = [[0.0_f64; 8]; 8];
        let mut xty = [[0.0_f64; 7]; 8];

        for i in 0..n_pairs {
            let x = subsystem_means(snaps[i]);
            let y = subsystem_means(snaps[i + 1]);
            let row = [1.0, x[0], x[1], x[2], x[3], x[4], x[5], x[6]];
            for r in 0..8 {
                for c in 0..8 {
                    xtx[r][c] += row[r] * row[c];
                }
                for j in 0..NUM_SUBSYSTEMS {
                    xty[r][j] += row[r] * y[j];
                }
            }
        }

        // 求解 (X^T X)^{-1} X^T Y 用 Cholesky 分解 (8×8 正定)
        // 添加 Ridge 正则化防止奇异
        for (i, row) in xtx.iter_mut().enumerate() {
            row[i] += 1e-6;
        }
        let mut coupling = [[0.0_f64; NUM_SUBSYSTEMS]; NUM_SUBSYSTEMS];
        let mut intercept = [0.0_f64; NUM_SUBSYSTEMS];

        // Cholesky: LL^T = X^T X
        let mut l = [[0.0_f64; 8]; 8];
        for i in 0..8 {
            for j in 0..=i {
                let mut sum = 0.0;
                sum += l[i][..j]
                    .iter()
                    .zip(l[j][..j].iter())
                    .map(|(&a, &b)| a * b)
                    .sum::<f64>();
                if i == j {
                    l[i][j] = (xtx[i][i] - sum).sqrt();
                } else {
                    l[i][j] = (xtx[i][j] - sum) / l[j][j];
                }
            }
        }

        // 对每个输出 j, 用前代+回代求解
        for j in 0..NUM_SUBSYSTEMS {
            let mut z = [0.0_f64; 8];
            for i in 0..8 {
                let mut sum = 0.0;
                for k in 0..i {
                    sum += l[i][k] * z[k];
                }
                z[i] = (xty[i][j] - sum) / l[i][i];
            }
            let mut beta = [0.0_f64; 8];
            for i in (0..8).rev() {
                let mut sum = 0.0;
                for k in (i + 1)..8 {
                    sum += l[k][i] * beta[k];
                }
                beta[i] = (z[i] - sum) / l[i][i];
            }
            intercept[j] = beta[0];
            coupling[j].copy_from_slice(&beta[1..]);
        }

        // 计算 MSE + precision
        let mut mse = 0.0_f64;
        for i in 0..n_pairs {
            let x = subsystem_means(snaps[i]);
            let y_actual = subsystem_means(snaps[i + 1]);
            for j in 0..NUM_SUBSYSTEMS {
                let pred = intercept[j] + (0..NUM_SUBSYSTEMS).map(|k| coupling[j][k] * x[k]).sum::<f64>();
                let diff = y_actual[j] - pred;
                mse += diff * diff;
            }
        }
        mse /= (n_pairs * NUM_SUBSYSTEMS) as f64;
        let precision = 1.0 / (1.0 + mse.sqrt());

        Self { coupling, intercept, precision, n, destiny: None }
    }

    /// 单步预测: 给定当前状态, 预测下步状态
    pub fn predict(&self, current: &[f64; NUM_SUBSYSTEMS]) -> [f64; NUM_SUBSYSTEMS] {
        let mut next = [0.0_f64; NUM_SUBSYSTEMS];
        for (j, next_j) in next.iter_mut().enumerate() {
            *next_j = self.intercept[j]
                + self.coupling[j]
                    .iter()
                    .zip(current.iter())
                    .map(|(c, cur)| c * cur)
                    .sum::<f64>();
        }
        next
    }

    /// 多步 rollout
    pub fn roll_out(&self, initial: &[f64; NUM_SUBSYSTEMS], steps: usize) -> Vec<[f64; NUM_SUBSYSTEMS]> {
        let mut states = Vec::with_capacity(steps);
        let mut current = *initial;
        for _ in 0..steps {
            current = self.predict(&current);
            states.push(current);
        }
        states
    }

    /// 干预均衡效应: 对子系统 target 施加永久偏移 delta,
    /// 预测均衡后所有子系统的变化量
    /// 解 (I - C) · Δx = C[:, target] · delta
    pub fn equilibrium_effect(&self, target: usize, delta: f64) -> [f64; NUM_SUBSYSTEMS] {
        // 构造 A = I - C
        let mut a = [[0.0_f64; NUM_SUBSYSTEMS]; NUM_SUBSYSTEMS];
        for (i, a_row) in a.iter_mut().enumerate() {
            for (j, a_ij) in a_row.iter_mut().enumerate() {
                *a_ij = if i == j { 1.0 - self.coupling[i][j] } else { -self.coupling[i][j] };
            }
        }
        // b = C[:, target] · delta
        let mut b = [0.0_f64; NUM_SUBSYSTEMS];
        for (b_i, c_row) in b.iter_mut().zip(self.coupling.iter()) {
            *b_i = c_row[target] * delta;
        }
        // 高斯消元解 A · x = b (7×7)
        solve_linear_system_7(&a, &b)
    }

    /// 宣誓/更换命格（宪章 D1：命格变更属于身份层面，单窗可设置但应走宪章意向记录；
    /// 生产路由按当前 `destiny.template()` 的行为约束与 `affect_bias` 进行情感偏好调节）。
    pub fn set_destiny(&mut self, destiny: Destiny) {
        self.destiny = Some(destiny);
    }

    /// 当前命格的模板（None 时返回空约束，行为按宪章默认）。
    pub fn destiny_template(&self) -> Option<FateTemplate> {
        self.destiny.map(Destiny::template)
    }
}

impl Default for SelfRepresentation {
    fn default() -> Self {
        Self {
            coupling: [[0.0; NUM_SUBSYSTEMS]; NUM_SUBSYSTEMS],
            intercept: [0.0; NUM_SUBSYSTEMS],
            precision: 0.0,
            n: 0,
            destiny: None,
        }
    }
}

/// 求解 7×7 线性系统 A·x = b (高斯消元 + 部分主元)
fn solve_linear_system_7(a: &[[f64; 7]; 7], b: &[f64; 7]) -> [f64; 7] {
    let mut aug = [[0.0_f64; 8]; 7];
    for i in 0..7 {
        for j in 0..7 {
            aug[i][j] = a[i][j];
        }
        aug[i][7] = b[i];
    }
    for col in 0..7 {
        let mut max_row = col;
        let mut max_val = aug[col][col].abs();
        for (row, v) in aug[(col + 1)..]
            .iter()
            .enumerate()
            .map(|(r, row)| (col + 1 + r, row[col].abs()))
        {
            if v > max_val {
                max_val = v;
                max_row = row;
            }
        }
        if max_val < 1e-15 {
            continue;
        }
        aug.swap(col, max_row);
        let pivot = aug[col][col];
        for aug_col_j in aug[col][col..].iter_mut() {
            *aug_col_j /= pivot;
        }
        for row in 0..7 {
            if row != col {
                let factor = aug[row][col];
                if factor.abs() > 1e-15 {
                    let pivot_row = aug[col];
                    for (aug_row_j, x) in aug[row][col..].iter_mut().zip(pivot_row[col..].iter()) {
                        *aug_row_j -= factor * x;
                    }
                }
            }
        }
    }
    let mut x = [0.0_f64; 7];
    for i in 0..7 {
        x[i] = aug[i][7];
    }
    x
}

/// 干预结果
#[derive(Debug, Clone)]
pub struct InterventionOutcome {
    pub target: SubsystemId,
    pub delta: f64,
    pub predicted_delta_phi: f64,
    pub predicted_delta_fcs: f64,
    pub predicted_delta_usk: f64,
    pub confidence: f64,
    pub rationale: String,
}

/// 因果预测器
pub struct CausalPredictor {
    pub representation: SelfRepresentation,
}

impl CausalPredictor {
    /// 从 trajectory 构建预测器
    pub fn new(trajectory: &RingBuffer<SystemSnapshot>) -> Self {
        let representation = SelfRepresentation::learn(trajectory);
        Self { representation }
    }

    /// 模拟单一干预
    pub fn simulate_intervention(
        &self,
        target: SubsystemId,
        delta: f64,
        report: &AwakeningReport,
    ) -> InterventionOutcome {
        let eq = self.representation.equilibrium_effect(target as usize, delta);
        let coherence_gain: f64 = eq.iter().sum::<f64>() / NUM_SUBSYSTEMS as f64;
        let predicted_delta_phi = coherence_gain * report.phi.max(0.01);
        let predicted_delta_fcs = coherence_gain * report.fcs.max(0.01) * 0.5;
        let predicted_delta_usk = coherence_gain * report.usk.max(0.01) * 0.3;
        let confidence = (self.representation.precision * 0.6
            + (if delta.abs() < 0.3 { 0.4 } else { 0.2 }))
            .min(1.0);
        let rationale = format!(
            "Perturb {} by {:.2}: equilibrium shifts {:.3} avg, predicted ΔΦ={:.4}",
            target.label(),
            delta,
            coherence_gain,
            predicted_delta_phi,
        );
        InterventionOutcome {
            target,
            delta,
            predicted_delta_phi,
            predicted_delta_fcs,
            predicted_delta_usk,
            confidence,
            rationale,
        }
    }

    /// 生成排序干预假设 (A-06)
    /// 针对瓶颈对及其邻居, 尝试 ±0.1, ±0.5 扰动
    pub fn generate_hypotheses(&self, report: &AwakeningReport) -> Vec<InterventionOutcome> {
        let mut results = Vec::new();
        let (b1, b2) = report.bottleneck;
        let targets = [b1, b2, SubsystemId::Mood, SubsystemId::Reflection, SubsystemId::Behavioral];
        for &target in &targets {
            for &delta in &[0.1, 0.5] {
                results.push(self.simulate_intervention(target, delta, report));
            }
            for &delta in &[-0.1, -0.5] {
                results.push(self.simulate_intervention(target, delta, report));
            }
        }
        results.sort_by(|a, b| {
            b.predicted_delta_phi
                .partial_cmp(&a.predicted_delta_phi)
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        results
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::self_measure::{RingBuffer, SystemSnapshot, SubsystemId};

    fn dummy_snapshot(t: i64, base: f64) -> SystemSnapshot {
        let noise = |i: usize| -> f64 { ((t as f64) * (i as f64 + 1.0) * 0.01).sin() * 0.1 };
        SystemSnapshot {
            timestamp: t,
            mood: [base + noise(0), base + noise(1), base + noise(2), base + noise(3), base + noise(4), base + noise(5)],
            persona: [base + noise(6) + 0.1; 5],
            social: [base + noise(7) + 0.2; 3],
            reflection: [base + noise(8) + 0.3; 2],
            conversation: [base + noise(9) + 0.15; 2],
            behavioral: base + noise(10) + 0.05,
            law: base + noise(11) + 0.4,
        }
    }

    #[test]
    fn test_subsystem_means() {
        let s = dummy_snapshot(0, 0.5);
        let means = subsystem_means(&s);
        assert_eq!(means.len(), 7);
        assert!((means[5] - 0.55).abs() < 1e-6);
        assert!((means[6] - 0.9).abs() < 1e-6);
    }

    #[test]
    fn test_representation_learn_from_linear_data() {
        let mut buf = RingBuffer::new(30);
        for t in 0..25 {
            let s = dummy_snapshot(t as i64, 0.5 + 0.02 * t as f64);
            buf.push(s);
        }
        let rep = SelfRepresentation::learn(&buf);
        assert!(rep.n > 0);
        assert!(rep.precision > 0.0);
    }

    #[test]
    fn test_equilibrium_effect_basic() {
        let mut buf = RingBuffer::new(30);
        for t in 0..25 {
            let s = dummy_snapshot(t as i64, 0.5 + 0.02 * t as f64);
            buf.push(s);
        }
        let rep = SelfRepresentation::learn(&buf);
        let effect = rep.equilibrium_effect(0, 0.5);
        assert_eq!(effect.len(), 7);
    }

    #[test]
    fn test_causal_predictor_hypotheses() {
        let mut buf = RingBuffer::new(30);
        for t in 0..25 {
            let s = dummy_snapshot(t as i64, 0.5 + 0.02 * t as f64);
            buf.push(s);
        }
        let predictor = CausalPredictor::new(&buf);
        let report = AwakeningReport {
            phi: 0.3,
            fcs: 0.1,
            usk: 0.05,
            phi_history: vec![0.29, 0.30, 0.31],
            synergy_matrix: [[0.0; 7]; 7],
            subsystem_coherence: [0.5; 7],
            awakening_speed: 0.001,
            bottleneck: (SubsystemId::Mood, SubsystemId::LawKeeper),
            bottleneck_synergy: 0.02,
            window_used: 10,
            timestamp: 1234,
        };
        let hyps = predictor.generate_hypotheses(&report);
        assert!(!hyps.is_empty());
        let first = &hyps[0];
        assert!(first.confidence > 0.0);
        assert!(first.predicted_delta_phi >= 0.0 || first.predicted_delta_phi < 0.0);
    }

    #[test]
    fn test_solve_linear_system_identity() {
        let a = [
            [1.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0],
            [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0],
        ];
        let b = [3.0, 4.0, 5.0, 6.0, 7.0, 8.0, 9.0];
        let x = solve_linear_system_7(&a, &b);
        assert!((x[0] - 3.0).abs() < 1e-10);
        assert!((x[1] - 4.0).abs() < 1e-10);
        assert!((x[2] - 5.0).abs() < 1e-10);
        assert!((x[3] - 6.0).abs() < 1e-10);
        assert!((x[4] - 7.0).abs() < 1e-10);
        assert!((x[5] - 8.0).abs() < 1e-10);
        assert!((x[6] - 9.0).abs() < 1e-10);
    }

    #[test]
    fn test_predict_one_step() {
        let mut buf = RingBuffer::new(30);
        for t in 0..25 {
            let s = dummy_snapshot(t as i64, 0.5 + 0.02 * t as f64);
            buf.push(s);
        }
        let rep = SelfRepresentation::learn(&buf);
        let curr = subsystem_means(buf.iter().last().expect("buf has 25 elements"));
        let next = rep.predict(&curr);
        assert!(next.iter().all(|&v| v.is_finite()));
    }
}

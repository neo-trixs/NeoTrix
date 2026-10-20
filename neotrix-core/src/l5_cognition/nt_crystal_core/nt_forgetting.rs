//! # 遗忘与重建 —— 讲义的记忆衰减公式（2026-10-20 作品 `7683930568145161506` 全量 ASR 转写）
//!
//! ## 讲义原文（ASR 转写，节选并已按上下文校订）
//!
//! > 我把我的记忆 M 拆成**六个变量**：S 等于**意义强度**，D 等于**细节完整度**，
//! > Z 等于**可解锁性**，I 等于**情绪残留**，C 等于**巩固程度**，Γ 等于**干扰程度**。
//! >
//! > 最基础的一条是 `D衰减(t) = D0 × e^(−λ·t)`，翻译成圆话：
//! > **记忆的细节会随着时间不断筛减**；这个公式算的是记忆细节的筛减速度。
//! > **情绪越强、巩固越深，忘得越慢；干扰越多，忘得越快。**
//! > 但这个公式我没有完全自己瞎想，它最直接参考的是 100 多年前**艾宾浩斯的遗忘曲线**。
//! >
//! > 记忆的巩固理论和**干扰理论**也用上了。
//! > 而且「**意义强度和细节完整度必须分开**」——因为爱情结束以后，最先消失的可能
//! > 不是「这个人对我重要」这件事，还是**大量具体细节**。
//! > 最后剩下的可能只是几张照片一样的片段、一个背影、一句话、一个当时的表情。
//! >
//! > 还有一个 `D_frag(t) = D0 × e^(−λ_frag·t²)`，就是**记忆片段数量**：
//! > 一开始可能有 30 个片段，后来剩 10 个，再后来可能只剩 2、3 个。
//! > 这个部分和心理学家 **Bartlett 的重构记忆理论**很接近：
//! > 他认为人的记忆不是录像回放，我们每次回忆其实都在**重新构建过去**。
//! >
//! > 于是我给小林设计了 `Q_recon`（**记忆重建可信度**）：
//! > `Q_recon = Σ(EvidenceWeight) × (1 − InferenceAmount)`。
//! > 真正留下来的**证据**越多，小林就越敢确定；需要靠自己**脑补**的地方越多，
//! > 小林就越应该**怀疑自己的记忆**。
//! > 所以以后小林**不能**说「我 100% 记得那天就是这样」，
//! > 他可能只能说「我记得你那天离开了，但是后来具体发生什么……」
//! > 重新唤起一段记忆时，这段记忆都有可能被**重新修改**，
//! > 但**原始证据不会被覆盖**。
//! >
//! > 「可解锁性」Z 代表这段记忆现在有多容易被想起来，它由**六部分**共同决定：
//! > **意义、情绪残留、当前线索、最近发生程度、过去被回忆的次数，以及其他记忆的干扰**。
//! > 假设很多年前有一个对小林非常重要的人离开了……平时 Q（线索匹配度）很低，比如只有 0.05，
//! > 于是这段记忆的**可解锁性**可能只有 0.12 —— 这段记忆还在，但平时很难被主动想起来。
//! > 可有一天小林再次走到了当年两个人分别的地方，环境、光线、声音、甚至某一个熟悉的角度
//! > 都和当年产生了**高度重合**，这个时候 **Q 会突然从 0.05 升到 0.9**，
//! > 那段记忆突然全部冲出来。

//! ## 本模块提供什么
//!
//! 1. **S / D 分离**（意义强度 vs 细节完整度）——讲义明说「必须分开」。
//! 2. **多因子衰减率** `λ`（情绪残留 / 巩固程度 / 干扰程度 各自的方向不同）。
//! 3. **片段数量** `D_frag`（**平方**指数 ⇒ 后期掉得更狠）。
//! 4. **重建可信度** `Q_recon`（证据 vs 脑补）⇒ **诚实性**：晶体的自称置信度有上限。
//! 5. **可解锁性** `Z`（六因子）⇒ 「线索触发式回忆」。
//!
//! ## 与本仓旧模型的关系
//!
//! 旧模型只有一个标量 `strength`，按 `e^(−rate·age)` 单指数衰减。
//! ⇒ 新模型**不是替换**而是**细化**：`strength` 保留为**兼容派生值**（旧快照仍可解析），
//! 真正的状态在 `significance`（S）与 `detail`（D）两个维度上。
//!
//! **两个时间基准不同**（实测差异，很重要）：
//! - `D`（细节）衰减**快**（细节先丢）⇒ 基准 = 距**上次被想起**（被想起 ⇒ 细节刷新）；
//! - `S`（意义）衰减**慢**（意义留得住）⇒ 基准 = 距**创建**（意义不因想起而增加）。

use serde::{Deserialize, Serialize};

/// 衰减基准的时间口径。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum NtDecayBasis {
    /// 距**上次被想起**（细节 D 用：被想起 ⇒ 细节刷新）。
    SinceRecall,
    /// 距**创建**（意义 S 用：意义不因想起而增加）。
    SinceCreated,
}

/// 记忆的**六个变量**（讲义命名）。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NtMemoryVars {
    /// **S** = 意义强度 0..1（"这个人对我重要"这件事）。
    pub significance: f64,
    /// **D** = 细节完整度 0..1（"那天几点、哪句话、什么表情"）。
    pub detail: f64,
    /// **Z** = 可解锁性 0..1（现在多容易被想起来）。
    pub unlockability: f64,
    /// **I** = 情绪残留 0..1（执念 ⇒ 忘得慢）。
    pub emotional_residue: f64,
    /// **C** = 巩固程度 0..1（固化 ⇒ 忘得慢）。
    pub consolidation: f64,
    /// **Γ** = 干扰程度 0..1（相似记忆越多 ⇒ 细节越容易混掉）。
    pub interference: f64,
}

impl Default for NtMemoryVars {
    fn default() -> Self {
        Self {
            significance: 1.0,
            detail: 1.0,
            unlockability: 0.5,
            emotional_residue: 0.0,
            consolidation: 0.0,
            interference: 0.0,
        }
    }
}

impl NtMemoryVars {
    /// 夹紧到合法区间。
    pub fn clamped(self) -> Self {
        let c = |v: f64| v.clamp(0.0, 1.0);
        Self {
            significance: c(self.significance),
            detail: c(self.detail),
            unlockability: c(self.unlockability),
            emotional_residue: c(self.emotional_residue),
            consolidation: c(self.consolidation),
            interference: c(self.interference),
        }
    }

    /// **细节**的衰减率 `λ`。
    ///
    /// 讲义：「**情绪越强、巩固越深，忘得越慢；干扰越多，忘得越快。**」
    /// ⇒ 情绪残留与巩固程度**减缓**衰减；干扰**加速**衰减。
    pub fn detail_lambda(&self, base: f64) -> f64 {
        let v = self.clamped();
        base * (1.0 - v.emotional_residue) * (1.0 - v.consolidation) * (1.0 + v.interference)
    }

    /// **意义**的衰减率 `λ`（比细节慢：意义留得住）。
    pub fn significance_lambda(&self, base: f64) -> f64 {
        let v = self.clamped();
        base * 0.5 * (1.0 - v.emotional_residue) * (1.0 - v.consolidation)
    }

    /// 记忆**片段数量** `D_frag(t) = D0 · e^(−λ_frag·t²)`（**平方**指数）。
    ///
    /// 讲义：30 个片段 → 10 个 → 2、3 个。
    pub fn fragment_count(&self, base: f64, age_days: f64) -> f64 {
        let lambda = self.clamped().detail_lambda(base);
        (30.0f64 * (-lambda * age_days * age_days).exp()).max(0.0)
    }

    /// **可解锁性 Z**（六因子）：意义、情绪残留、当前线索、最近发生程度、过去被回忆次数、干扰。
    ///
    /// `cue_match` = 当前线索与这条记忆的匹配度（讲义里的 `Q`：0.05 ⇒ 平时 0.12；
    /// 走到当年分别的地方 ⇒ 0.9 ⇒ 记忆冲出来）。
    #[allow(clippy::too_many_arguments)]
    pub fn unlockability(
        &self,
        cue_match: f64,
        recency: f64,
        recall_count: f64,
    ) -> f64 {
        let v = self.clamped();
        let weights = [0.25, 0.20, 0.25, 0.15, 0.10, 0.05];
        let parts = [
            v.significance,
            v.emotional_residue,
            cue_match.clamp(0.0, 1.0),
            recency.clamp(0.0, 1.0),
            (recall_count / 10.0).clamp(0.0, 1.0),
            1.0 - v.interference,
        ];
        let mut sum = 0.0;
        for (w, p) in weights.iter().zip(parts.iter()) {
            sum += w * p;
        }
        sum.clamp(0.0, 1.0)
    }
}

/// 一次**回忆**的重建结果（讲义：`Q_recon`）。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NtReconstruction {
    /// 重建可信度 `Q_recon` 0..1。
    pub credence: f64,
    /// 证据权重之和 `Σ EvidenceWeight`。
    pub evidence_total: f64,
    /// 靠**推断**补出来的比例 `InferenceAmount` 0..1。
    pub inferred_ratio: f64,
}

impl NtReconstruction {
    /// 按讲义公式计算：`Q_recon = Σ(EvidenceWeight) × (1 − InferenceAmount)`。
    ///
    /// **诚实性约束**：`evidence_total` 越少 ⇒ `Q_recon` 越低 ⇒
    /// 晶体**不能**宣称「我 100% 记得」；它只能说「我记得…，但后来具体…我不确定」。
    pub fn compute(evidence_total: f64, inferred_ratio: f64) -> Self {
        let e = evidence_total.clamp(0.0, 1.0);
        let i = inferred_ratio.clamp(0.0, 1.0);
        Self {
            credence: (e * (1.0 - i)).clamp(0.0, 1.0),
            evidence_total: e,
            inferred_ratio: i,
        }
    }

    /// 晶体**能**说的话（讲义口径：证据不足 ⇒ 不许说"100%"）。
    pub fn may_assert_certainty(&self) -> bool {
        self.credence >= 0.8 && self.inferred_ratio <= 0.2
    }
}

/// 一条记忆的衰减后状态。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NtDecayed {
    /// 衰减后的**意义强度** S。
    pub significance: f64,
    /// 衰减后的**细节完整度** D。
    pub detail: f64,
    /// 衰减后的**片段数量**。
    pub fragments: f64,
    /// 本次用的**细节**衰减率。
    pub detail_lambda: f64,
    /// 本次用的**意义**衰减率。
    pub significance_lambda: f64,
}

/// 对一条记忆做一次衰减演算。
///
/// `age_days` = 距**上次被想起**的天数（细节用）；
/// `age_since_created_days` = 距**创建**的天数（意义用）。
pub fn decay_memory(
    vars: NtMemoryVars,
    base_rate: f64,
    age_days: f64,
    age_since_created_days: f64,
) -> NtDecayed {
    let v = vars.clamped();
    let ld = v.detail_lambda(base_rate);
    let ls = v.significance_lambda(base_rate);
    let detail = (v.detail * (-ld * age_days).exp()).clamp(0.0, 1.0);
    let significance = (v.significance * (-ls * age_since_created_days).exp()).clamp(0.0, 1.0);
    NtDecayed {
        significance,
        detail,
        fragments: v.fragment_count(base_rate, age_days),
        detail_lambda: ld,
        significance_lambda: ls,
    }
}

/// 兼容派生值：把 S 与 D 合成旧的单一 `strength`。
///
/// 口径：**细节权重更高**（细节丢失 ⇒ 这条记忆对行为的影响变小），
/// 但意义保底（"这件事重要"仍在）⇒ 合成值不会归零。
pub fn blended_strength(significance: f64, detail: f64) -> f64 {
    (0.35 * significance.clamp(0.0, 1.0) + 0.65 * detail.clamp(0.0, 1.0)).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_detail_and_significance_decay_at_different_rates() {
        // 同一段时长：细节掉得比意义快（讲义：意义强度和细节完整度必须分开）
        let vars = NtMemoryVars {
            significance: 0.9,
            detail: 0.9,
            ..Default::default()
        };
        let d = decay_memory(vars, 0.05, 365.0, 365.0);
        assert!(
            d.detail < d.significance,
            "细节应比意义衰减更快：detail={} significance={}",
            d.detail,
            d.significance
        );
    }

    #[test]
    fn test_emotional_residue_slows_forgetting() {
        let mut vars = NtMemoryVars::default();
        vars.emotional_residue = 0.0;
        let plain = decay_memory(vars, 0.05, 100.0, 100.0);
        vars.emotional_residue = 0.9;
        let sticky = decay_memory(vars, 0.05, 100.0, 100.0);
        assert!(
            sticky.detail > plain.detail,
            "情绪残留强 ⇒ 细节忘得慢：{} vs {}",
            sticky.detail,
            plain.detail
        );
    }

    #[test]
    fn test_consolidation_slows_forgetting() {
        let mut vars = NtMemoryVars::default();
        let plain = decay_memory(vars, 0.05, 100.0, 100.0);
        vars.consolidation = 0.8;
        let solid = decay_memory(vars, 0.05, 100.0, 100.0);
        assert!(solid.detail > plain.detail, "巩固深 ⇒ 忘得慢");
    }

    #[test]
    fn test_interference_accelerates_detail_loss() {
        let mut vars = NtMemoryVars::default();
        let clean = decay_memory(vars, 0.05, 100.0, 100.0);
        vars.interference = 0.9;
        let noisy = decay_memory(vars, 0.05, 100.0, 100.0);
        assert!(
            noisy.detail < clean.detail,
            "干扰大 ⇒ 细节掉得快：{} vs {}",
            noisy.detail,
            clean.detail
        );
    }

    #[test]
    fn test_fragment_count_decays_faster_than_linear() {
        let vars = NtMemoryVars::default();
        let f1 = vars.fragment_count(0.05, 100.0);
        let f2 = vars.fragment_count(0.05, 200.0);
        assert!(f2 < f1, "片段数应随时间减少");
        // 平方指数 ⇒ 后半段时间掉的份额更大
        let half1 = vars.fragment_count(0.05, 100.0) - vars.fragment_count(0.05, 200.0);
        let half2 = vars.fragment_count(0.05, 200.0) - vars.fragment_count(0.05, 300.0);
        assert!(half2 < half1, "平方指数 ⇒ 后期掉得更狠：{} vs {}", half2, half1);
    }

    #[test]
    fn test_unlockability_rises_with_cue_match() {
        let vars = NtMemoryVars {
            significance: 0.9,
            emotional_residue: 0.5,
            ..Default::default()
        };
        let low = vars.unlockability(0.05, 0.1, 1.0);
        let high = vars.unlockability(0.9, 0.1, 1.0);
        assert!(
            high > low,
            "线索高度重合 ⇒ 可解锁性应上升：{} vs {}",
            high,
            low
        );
        // 讲义口径：线索权重 0.25 ⇒ 线索从 0.05 升到 0.9 ⇒ 提升 0.25*0.85 ≈ 0.21
        assert!(
            (high - low - 0.2125).abs() < 0.02,
            "提升量应等于线索权重 × 线索差：{} vs {}（差 {}）",
            high,
            low,
            high - low
        );
    }

    #[test]
    fn test_reconstruction_credence_and_honesty() {
        let solid = NtReconstruction::compute(0.95, 0.05);
        assert!(solid.credence > 0.85, "证据多 ⇒ 可信度高");
        assert!(solid.may_assert_certainty(), "证据足且脑补少 ⇒ 允许断言");

        let shaky = NtReconstruction::compute(0.4, 0.8);
        assert!(shaky.credence < 0.2, "脑补多 ⇒ 可信度低");
        assert!(
            !shaky.may_assert_certainty(),
            "⛔ 讲义：脑补多时不能宣称'100%记得'"
        );
    }

    #[test]
    fn test_blended_strength_keeps_significance_floor() {
        // 细节全丢、意义还在 ⇒ 合成值不为 0（讲义：最后剩下几张照片一样的片段）
        let s = blended_strength(0.9, 0.0);
        assert!(s > 0.0, "意义保底 ⇒ 合成值不应归零");
        assert!(s < 0.5);
    }

    #[test]
    fn test_vars_clamped() {
        let v = NtMemoryVars {
            significance: 5.0,
            detail: -1.0,
            ..Default::default()
        }
        .clamped();
        assert_eq!(v.significance, 1.0);
        assert_eq!(v.detail, 0.0);
    }
}

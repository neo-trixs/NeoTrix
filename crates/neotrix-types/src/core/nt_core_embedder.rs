//! `nt_core_embedder` — 确定性本地文本嵌入核（hash kernel）。
//!
//! # 为什么在这里
//!
//! 这段核原先住在 `neotrix-core` 的 `l4_emotion::…::nt_memory_embed` 里，
//! 于是**两个 crate 都拿不到它**：
//!   · neobot 的 `/v1/embeddings` 只能回 `501`（"no local embedding engine"）；
//!   · 任何想复用同一口径的下游都得**复制一份** hash kernel
//!     ⇒ 第三份向量口径会让「同一段文本在不同地方向量不同」变成可能，
//!     而 cosine 检索会静默劣化（LESSONS：同一「口径」必须有单一事实源）。
//!
//! 下沉到 `neotrix-types`（零外部依赖的纯逻辑层）后：
//!   · `neotrix-core` 保留原函数名做**薄委托**（老调用点零改动）；
//!   · `neotrix-neobot` 直接用同一个核，无新依赖边（已有 `neotrix-types`）。
//!
//! # 机制（与 `scripts/kb-embed-local.py` / MiniLM 的能力对齐）
//!
//!   - 字符 n-gram（2/3/4-gram）特征哈希 → 累加到 `dim` 个桶；
//!   - 双哈希 → `(bucket, sign)`，消掉单向偏置；
//!   - 频次饱和（sqrt 近似）降噪；
//!   - L2 归一化 ⇒ 余弦相似度可直接比较。
//!
//! ⛔ **诚实边界**：语义质量低于真 MiniLM。这是**词法级**嵌入，
//! 保证的是「零外部进程、确定性、任意维度」——不是「语义理解」。
//! 它的用途是让整条 embedding 链路在**没有模型、没有网络**时仍可跑通
//! （R-P79：接线而非死代码），以及作为需要真语义时的降级底座。

/// 兜底维度下限：维度太低会让桶冲突率高到失去区分度。
const MIN_DIM: usize = 16;

/// 批量本地嵌入。对每个 `texts[i]` 产出长度 `dim` 的 L2 归一化向量。
///
/// ⛔ `dim < {MIN_DIM}` 会被夹到 `{MIN_DIM}` —— 静默产出 4 维向量
///    只会在下游 cosine 检索时变成「所有东西都像」，那时已无法归因。
pub fn embed_texts(texts: &[&str], dim: usize) -> Vec<Vec<f32>> {
    let dim = dim.max(MIN_DIM);
    texts.iter().map(|&t| embed_one(t, dim)).collect()
}

/// 单条本地嵌入（薄封装）。
pub fn embed_text(text: &str, dim: usize) -> Vec<f32> {
    embed_one(text, dim.max(MIN_DIM))
}

fn embed_one(text: &str, dim: usize) -> Vec<f32> {
    let lower = text.to_lowercase();
    let chars: Vec<char> = lower.chars().collect();
    let mut acc = vec![0.0f32; dim];

    let mut add_ngram = |lo: usize, hi: usize, salt: u64| {
        for start in 0..=chars.len().saturating_sub(hi - lo) {
            let gram: String = chars[start..start + (hi - lo)].iter().collect();
            let h1 = fnv1a(&gram, salt);
            let h2 = fnv1a(&gram, salt ^ 0x9E37_79B9_7F4A_7C15);
            let bucket = ((h1 % dim as u64) as usize) % dim;
            let sign = if (h2 & 1) == 0 { 1.0f32 } else { -1.0f32 };
            let weight = 1.0 + (h2 % 4) as f32 * 0.25;
            acc[bucket] += sign * weight;
        }
    };
    add_ngram(2, 3, 0x8D5B);
    add_ngram(3, 4, 0x5A9E);
    if chars.len() >= 4 {
        add_ngram(4, 5, 0xC3A1);
    }

    let norm: f32 = acc.iter().map(|x| x * x).sum::<f32>().sqrt();
    if norm > 1e-8 {
        for x in acc.iter_mut() {
            *x /= norm;
        }
    }
    acc
}

fn fnv1a(s: &str, salt: u64) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325 ^ salt;
    for b in s.bytes() {
        h ^= b as u64;
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 维度必须**真的**是请求的维度（网关按此填 OpenAI `embedding` 数组长度）。
    #[test]
    fn 输出维度与请求一致且有下限() {
        assert_eq!(embed_text("hello", 384).len(), 384);
        assert_eq!(embed_text("hello", 64).len(), 64);
        assert_eq!(
            embed_text("hello", 1).len(),
            MIN_DIM,
            "过小维度必须夹到下限，否则下游 cosine 全部退化为 1.0"
        );
    }

    /// 确定性：同文本同维度两次必须逐位相等（否则向量不能落库比对）。
    #[test]
    fn 确定性同输入同输出() {
        assert_eq!(embed_text("neotrix 嵌入", 128), embed_text("neotrix 嵌入", 128));
    }

    /// L2 归一化 ⇒ 可直接点积当余弦，且相近文本应比无关文本更像。
    #[test]
    fn 已归一化且相近文本更相似() {
        let a = embed_text("agent loop compaction", 384);
        let b = embed_text("agent loop compaction budget", 384);
        let c = embed_text("完全无关的煮饭用电饭煲", 384);
        let dot = |x: &[f32], y: &[f32]| x.iter().zip(y).map(|(p, q)| p * q).sum::<f32>();
        let norm = a.iter().map(|x| x * x).sum::<f32>().sqrt();
        assert!((norm - 1.0).abs() < 1e-4, "必须 L2 归一化，实际 {norm}");
        assert!(dot(&a, &b) > dot(&a, &c), "相近文本相似度必须更高");
    }

    /// 批量与逐条必须一致（批量不是另一条路径）。
    #[test]
    fn 批量与逐条一致() {
        let texts = ["a", "b", "c"];
        assert_eq!(
            embed_texts(&texts, 32),
            texts.iter().map(|t| embed_text(t, 32)).collect::<Vec<_>>()
        );
    }
}
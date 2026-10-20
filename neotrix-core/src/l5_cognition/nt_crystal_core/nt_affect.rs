//! # 情感标注层 —— 让晶体从「持续摄入」里长出情绪
//!
//! ## 为什么需要它
//!
//! 讲义（2026-10-20 全量 ASR 转写）把情绪放在**闭环**里：
//! > Deep Pattern 影响评价 → 感受 → 欲望/行为 → 新经历 → 更新 Deep Pattern。
//!
//! 而 NeoTrix 的晶体此前 `emotional_state` **全仓零写入** ⇒ 情感冻结在构造那一刻。
//! 本模块补上**第一段**：给每条记忆打上**情感标注**，让「刷进来的内容」有情绪重量。
//!
//! ## 为什么是「标注」而不是「判断」
//!
//! ⛔ 晶体**不应该**假装理解一篇文章的情绪。
//! 本模块做的是**可解释的词典打分**（带权重、带否定词处理、带唤醒度标记），
//! 输出一个**粗但可审计**的效价/唤醒度；它不是真相，是**信号**。
//! 真实情绪仍由 `CrystalConsciousness::react()`（体验驱动）负责。
//!
//! ## 依赖
//!
//! ⛔ **零第三方依赖**（不引情感分析模型、不引分词器）：
//! - 中文按**词典子串**匹配 + **否定词窗口**（"不喜欢" ⇒ 翻转）；
//! - 英文按**词边界**匹配；
//! - 唤醒度来自**强度副词**与**标点密度**。
//!
//! ⇒ 词典打分永远是"粗"的；**它的价值是零依赖 + 可解释 + 可测**，
//! 不是"准"。要更准 ⇒ 换后端（见 `ADR-CRYSTAL-RECALL-PLUGGABLE` 的同构思路）。

use serde::{Deserialize, Serialize};

/// 一条内容/记忆的**情感标注**。
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct NtAffect {
    /// **效价** valence：-1（极负面）.. +1（极正面）。
    pub valence: f64,
    /// **唤醒度** arousal：0（平静）.. 1（激烈）。
    pub arousal: f64,
}

impl NtAffect {
    /// 构造并夹紧到合法区间。
    pub fn new(valence: f64, arousal: f64) -> Self {
        Self {
            valence: valence.clamp(-1.0, 1.0),
            arousal: arousal.clamp(0.0, 1.0),
        }
    }

    /// 是否为**显著**情绪（|valence| 或 arousal 超过阈值）。
    pub fn is_significant(&self, threshold: f64) -> bool {
        self.valence.abs() >= threshold || self.arousal >= threshold
    }
}

/// 情绪轨迹上的一个点 —— 「每个时间点」的情绪状态。
///
/// 讲义：「过去塑造现在」⇒ 情绪不是静态值，而是**时间序列**。
/// 晶体每摄入一批内容就落一个点 ⇒ 可以回答「我是什么时候、因为什么变好的/变差的」。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NtAffectPoint {
    /// 落点时刻（unix 秒）。
    pub ts: u64,
    /// 落点时的效价。
    pub valence: f64,
    /// 落点时的唤醒度。
    pub arousal: f64,
    /// 本拍摄入的内容条数。
    pub items: usize,
    /// 触发源（如 `feed:xxx` / `refine`）。
    pub source: String,
}

/// 情绪轨迹的最大保留点数（超出丢最旧的）。
pub const AFFECT_TRAIL_CAP: usize = 512;

// ═══════════════════════════════════════════════════════════════
// 词典
// ═══════════════════════════════════════════════════════════════

/// 否定词 —— 出现在情感词**前**的小窗口内 ⇒ 翻转效价。
const NEGATIONS_CN: &[&str] = &["不", "没", "没有", "别", "无", "未", "莫", "勿", "非"];
const NEGATIONS_EN: &[&str] = &["not", "no", "never", "without", "hardly", "barely"];

/// 中文词典：`(词, 效价, 唤醒度)`。
const LEX_CN: &[(&str, f64, f64)] = &[
    // ── 正向 ──
    ("喜欢", 0.6, 0.3), ("开心", 0.8, 0.5), ("高兴", 0.8, 0.5), ("幸福", 0.9, 0.4),
    ("快乐", 0.8, 0.5), ("美好", 0.7, 0.3), ("优秀", 0.6, 0.3), ("成功", 0.7, 0.4),
    ("温暖", 0.6, 0.2), ("感谢", 0.7, 0.3), ("赞美", 0.7, 0.4), ("惊艳", 0.8, 0.7),
    ("厉害", 0.7, 0.6), ("进步", 0.6, 0.3), ("收获", 0.6, 0.3), ("治愈", 0.7, 0.2),
    ("希望", 0.6, 0.3), ("满足", 0.6, 0.2), ("信任", 0.6, 0.2), ("陪伴", 0.6, 0.2),
    ("安心", 0.6, 0.2), ("安全", 0.5, 0.2), ("喜欢", 0.6, 0.3), ("可爱", 0.7, 0.4),
    // ── 负向 ──
    ("难过", -0.7, 0.4), ("伤心", -0.8, 0.5), ("痛苦", -0.9, 0.6), ("失望", -0.8, 0.5),
    ("害怕", -0.7, 0.6), ("恐惧", -0.9, 0.8), ("愤怒", -0.8, 0.8), ("生气", -0.7, 0.7),
    ("讨厌", -0.7, 0.5), ("厌恶", -0.8, 0.6), ("绝望", -0.9, 0.7), ("孤独", -0.7, 0.4),
    ("失败", -0.7, 0.5), ("崩溃", -0.9, 0.9), ("焦虑", -0.7, 0.6), ("抑郁", -0.8, 0.4),
    ("担心", -0.6, 0.4), ("压力", -0.6, 0.5), ("危险", -0.7, 0.7), ("伤害", -0.8, 0.7),
    ("失去", -0.7, 0.5), ("遗憾", -0.6, 0.3), ("后悔", -0.7, 0.4), ("背叛", -0.9, 0.8),
    ("羞耻", -0.8, 0.6), ("痛心", -0.8, 0.5), ("无奈", -0.6, 0.3), ("遗憾", -0.6, 0.3),
    // ── 强度副词（主要贡献唤醒度）──
    ("非常", 0.0, 0.7), ("极其", 0.0, 0.9), ("特别", 0.0, 0.6), ("超", 0.0, 0.6),
    ("太", 0.0, 0.5), ("惊", 0.0, 0.8), ("狂", 0.0, 0.9), ("爆", 0.0, 0.8),
    ("疯", 0.0, 0.9), ("死", 0.0, 0.8), ("立刻", 0.0, 0.7), ("突然", 0.0, 0.7),
    ("震惊", 0.0, 0.9), ("激动", 0.0, 0.8), ("震撼", 0.0, 0.9), ("恐怖", 0.0, 0.9),
    ("!", 0.0, 0.5), ("！", 0.0, 0.5),
];

/// 英文词典：`(词, 效价, 唤醒度)`。
const LEX_EN: &[(&str, f64, f64)] = &[
    ("love", 0.7, 0.4), ("great", 0.7, 0.4), ("good", 0.5, 0.2), ("happy", 0.8, 0.5),
    ("joy", 0.8, 0.6), ("beautiful", 0.7, 0.3), ("amazing", 0.9, 0.8), ("wonderful", 0.8, 0.6),
    ("success", 0.7, 0.5), ("thanks", 0.6, 0.2), ("awesome", 0.8, 0.7), ("perfect", 0.8, 0.6),
    ("hope", 0.6, 0.3), ("trust", 0.6, 0.2), ("safe", 0.5, 0.2), ("warm", 0.6, 0.2),
    ("hate", -0.8, 0.7), ("terrible", -0.8, 0.6), ("awful", -0.8, 0.6), ("sad", -0.7, 0.4),
    ("angry", -0.7, 0.8), ("afraid", -0.7, 0.6), ("fear", -0.8, 0.7), ("hurt", -0.7, 0.6),
    ("pain", -0.8, 0.6), ("fail", -0.7, 0.5), ("broken", -0.7, 0.5), ("crisis", -0.8, 0.7),
    ("danger", -0.7, 0.7), ("lost", -0.6, 0.4), ("alone", -0.7, 0.4), ("regret", -0.6, 0.4),
    ("sorry", -0.4, 0.2), ("disaster", -0.9, 0.9), ("betray", -0.9, 0.8),
    ("very", 0.0, 0.6), ("extremely", 0.0, 0.9), ("insanely", 0.0, 0.9), ("shocking", 0.0, 0.9),
    ("terrifying", 0.0, 0.9), ("crazy", 0.0, 0.9), ("!", 0.0, 0.5),
];

/// 否定词窗口（向前看多少个字符）。
const NEG_WINDOW: usize = 4;

// ═══════════════════════════════════════════════════════════════
// 打分
// ═══════════════════════════════════════════════════════════════

/// 给一段文本打**情感标注**。
///
/// 步骤：
/// 1. 小写化；
/// 2. 中文词典按**子串**匹配，英文按**词边界**匹配；
/// 3. 否定词窗口内 ⇒ 效价翻转；
/// 4. 效价按命中次数**阻尼**（重复不等于更强）；
/// 5. 唤醒度 = 强度标记 + 标点密度。
pub fn score_affect(text: &str) -> NtAffect {
    if text.trim().is_empty() {
        return NtAffect::default();
    }
    let lower = text.to_lowercase();

    let mut sum_v = 0.0f64;
    let mut sum_a = 0.0f64;
    let mut hits = 0usize;

    // ── 中文（子串 + 否定窗口）──
    for (word, v, a) in LEX_CN {
        let mut from = 0usize;
        while let Some(rel) = lower[from..].find(word) {
            let pos = from + rel;
            let negated = negated_before(&lower, pos, NEGATIONS_CN);
            let (vv, aa) = if negated { (-*v, *a) } else { (*v, *a) };
            sum_v += vv;
            sum_a += aa;
            hits += 1;
            from = pos + word.len().max(1);
            if from >= lower.len() {
                break;
            }
        }
    }

    // ── 英文（词边界）──
    let tokens: Vec<&str> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty())
        .collect();
    for (i, tok) in tokens.iter().enumerate() {
        for (word, v, a) in LEX_EN {
            if tok == word {
                let negated = i > 0 && NEGATIONS_EN.contains(&tokens[i - 1]);
                let (vv, aa) = if negated { (-v, *a) } else { (*v, *a) };
                sum_v += vv;
                sum_a += aa;
                hits += 1;
            }
        }
    }

    if hits == 0 {
        return NtAffect::default();
    }

    // 效价：重复命中阻尼（"很好很好很好" 不该是 3 倍强度）
    let damp = 1.0 + 0.2 * (hits as f64 - 1.0);
    let valence = (sum_v / damp).clamp(-1.0, 1.0);

    // 唤醒度：强度标记贡献 + 标点密度
    let exclam = lower.matches('!').count() + lower.matches('！').count();
    let punctuation = (exclam as f64 / (lower.chars().count().max(1) as f64 / 40.0)).min(0.5);
    let arousal = (sum_a / damp + punctuation).clamp(0.0, 1.0);

    NtAffect::new(valence, arousal)
}

/// 命中位置之前是否有否定词。
///
/// ⛔ **必须紧邻**，不能"窗口内包含" —— 否则会误判：
/// 「非常开心」里的「非」是强度副词的一部分，不是否定
/// （**实测踩过**：窗口包含法把「非常开心」判成了负面）。
///
/// 允许中间隔最多两个**填充字**（是/太/很/会/能…）⇒
/// 「不是很喜欢」「并非喜欢」仍算否定。
fn negated_before(text: &str, pos: usize, negations: &[&str]) -> bool {
    const FILLERS: &[char] = &['是', '太', '很', '会', '能', '敢', '真'];
    let start = pos.saturating_sub(window_bytes(text, pos));
    let mut prefix = text[start..pos].trim_end();
    for _ in 0..2 {
        let last = prefix.chars().last();
        match last {
            Some(c) if FILLERS.contains(&c) => {
                prefix = prefix[..prefix.len() - c.len_utf8()].trim_end();
            }
            _ => break,
        }
    }
    negations.iter().any(|n| prefix.ends_with(n))
}

/// 取向前 `n` 个**字符**对应的字节偏移（中文按字符数，勿用字节数切）。
fn window_bytes(text: &str, pos: usize) -> usize {
    let mut idx = pos;
    // clippy::needless_range_loop（2026-10-20 收尾批）：计数器 ⇒ `enumerate()`。
    // 语义不变：原 `count` 从 0 起、逐次 +1、越阈即 break ⇒ `enumerate()` 的序号等价。
    for (count, ch) in text[..pos].chars().rev().enumerate() {
        if count >= NEG_WINDOW {
            break;
        }
        idx -= ch.len_utf8();
    }
    pos - idx
}

/// 记忆的情感标注（与 `Memory` 平行保存，便于按情绪检索）。
pub fn affect_of(content: &str) -> NtAffect {
    score_affect(content)
}

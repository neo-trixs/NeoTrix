//! 层目录名 ⇄ 层号 的**唯一**定义处（L0 基座）。
//!
//! 2026-10-21（T0-4 层词汇融合）：本模块原先住在 L6（`nt_core_self_review`），
//! 但**层目录名是全仓共享的词汇** ⇒ 住在 L6 会让 L5 的代码**无法引用**
//! （跨层依赖门禁止「低层引高层」）⇒ 出现「同一个层名表写三遍」的结构性诱因。
//!
//! ⇒ 提到 **L0 基座**：L1–L6 全都能依赖 L0（L0 不依赖任何人）⇒
//! 一份定义，所有层共用；L6 侧保留 `pub use` 转发 ⇒ 既有调用点**零改动**。
//!
//! ⚠️ 这里**只**定义**目录层轴**（代码在第几层）。
//! 能力抽象轴（`NodeLayer`：`primitive`/`world`/…）与领域轴（`Domain`）是**正交**的两条轴，
//! 各有各的真源，**不得**混进本表。
use std::path::Path;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArchLayer {
    /// `neotrix-core/src/l0_substrate` —— 基座，全仓都依赖它
    L0Substrate,
    /// `neotrix-core/src/l1_action` —— 动作层
    L1Action,
    /// `neotrix-core/src/l2_perception` —— 感知层
    L2Perception,
    /// `neotrix-core/src/l3_embodiment` —— 具体化层（盾 / OSINT / 交通）
    L3Embodiment,
    /// `neotrix-core/src/l4_emotion` —— 情绪/记忆层
    L4Emotion,
    /// `neotrix-core/src/l5_cognition` —— 认知层
    L5Cognition,
    /// `neotrix-core/src/l6_meta` —— 元/治理层
    L6Meta,
    /// 不在任何层目录内（`neotrix-core/src/*.rs`、`bin/`、`examples/` 等）
    Outside,
}

impl ArchLayer {
    /// 目录层真名 ⇄ 枚举的映射表 —— **归一的唯一定义处**。
    ///
    /// 其他地方（`detect_import_layer`、`from_path`、将来的规则注册表）
    /// **必须引用本表**，不得各写一份字符串匹配 —— 那正是"四套词汇"的成因。
    pub const REAL_DIRS: &'static [(&'static str, ArchLayer)] = &[
        ("l0_substrate", ArchLayer::L0Substrate),
        ("l1_action", ArchLayer::L1Action),
        ("l2_perception", ArchLayer::L2Perception),
        ("l3_embodiment", ArchLayer::L3Embodiment),
        ("l4_emotion", ArchLayer::L4Emotion),
        ("l5_cognition", ArchLayer::L5Cognition),
        ("l6_meta", ArchLayer::L6Meta),
    ];

    /// 层目录名 → 枚举。**不含 `Outside`**（Outside 只在 `layer_index` 里表达）。
    pub fn from_dir_name(name: &str) -> Option<Self> {
        Self::REAL_DIRS
            .iter()
            .find(|(d, _)| *d == name)
            .map(|(_, l)| *l)
    }

    /// 枚举 → 层目录名。`Outside` 返回 `None`。
    pub fn dir_name(self) -> Option<&'static str> {
        Self::REAL_DIRS
            .iter()
            .find(|(_, l)| *l == self)
            .map(|(d, _)| *d)
    }

    /// 判定一个源文件属于哪一层 —— **归一后的实现**。
    ///
    /// 旧实现有两处缺陷（均已实测）：
    /// 1. 只认 10 个**本仓不存在**的目录名 ⇒ 可分类文件 = 0
    ///    （配合 `check_architecture_layer_depth` 跳过目录 ⇒ 该检查结构上不可能失败）。
    /// 2. `p.contains("/core/")` 会被 `nt_core_*` 模块路径里的 `/core/` 子串误抓。
    ///
    /// ⇒ 现在只按**真实目录名**判定，且**按路径段**（含 `/` 前缀）而非裸子串。
    pub fn from_path(path: &Path) -> Self {
        // 段匹配统一按 `/`：Windows 原生 `\` 会让全部层判定落空 ⇒ 该检查在
        // Windows 结构上检不到任何文件（run-69 windows ledger 首曝 ×1）。
        let p = path.to_string_lossy().replace('\\', "/");
        // 从后往前找层目录（路径越深越具体，但层目录通常靠前，两种都覆盖）
        for (dir, layer) in Self::REAL_DIRS {
            // 段匹配：`/l5_cognition/` 或 `src/l5_cognition/`
            if p.contains(&format!("/{dir}/")) || p.contains(&format!("/src/{dir}/")) {
                return *layer;
            }
        }
        // 顶层 `neotrix-core/src/*.rs` 不属任何层
        Self::Outside
    }

    /// 层号（0-6）。`Outside` 返回 -1，与旧语义一致（`layer_index() < 0` 表"不可分类"）。
    pub fn layer_index(self) -> i32 {
        match self {
            Self::L0Substrate => 0,
            Self::L1Action => 1,
            Self::L2Perception => 2,
            Self::L3Embodiment => 3,
            Self::L4Emotion => 4,
            Self::L5Cognition => 5,
            Self::L6Meta => 6,
            Self::Outside => -1,
        }
    }

    /// 层号 → 枚举（`layer_index()` 的逆，供映射表使用）。
    pub fn from_index(i: i32) -> Option<Self> {
        Self::REAL_DIRS.get(i as usize).map(|(_, l)| *l)
    }
}

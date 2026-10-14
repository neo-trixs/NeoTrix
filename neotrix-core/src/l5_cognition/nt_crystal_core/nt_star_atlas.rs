//! # 核心晶体星图（nt_star_atlas）
//!
//! 任务按图索引执行：`goal → guide() → 星辰命中（含证据与路径）→ 候选`。
//! 每个星辰 = 一个可控点（id / 标签 / 关键词 / 证据文件 / 工具入口）；
//! 每条边 = 一段可询路径（指引 / 依赖 / 实现）；每次指引 = 确定性排序，
//! 无 LLM、无 IO、无锁（R-P1）。
//!
//! ## 有据可询的落地
//!
//! - 构造期 fail-closed：`build()` 逐条核对 `evidence.file` 在给定仓库根下
//!   真实存在，缺失者记入 `dropped` 并**不**进图；`seed()` 在真实树下
//!   `dropped` 恒空（测试钉死，漂移即红）。
//! - 查询期零 IO：`seed()` / `guide()` 不读盘、不调网；证据是已核验的
//!   仓库相对路径（相对工作区根），调用方凭此直达现场。
//! - 证据双锚：`file`（落点，可打开）＋ `tool`（task-index 任务 id 或门路径，
//!   可执行）。两者缺一的规约不进种子表。
//!
//! ## 方向律注记
//!
//! 本文件在内核层，自包含邻接表，不引用插件子树的图管理器：内核禁回指
//! 插件（`check-crystal-plugins.sh` G1 强制，字面量级）。复用的是图谱
//! 思想（节点/边/邻居/路径）与皇极图谱的种子表形态，不是代码。
//!
//! ## 接线
//!
//! `nt_crystal_task_fusion::NtTaskLoopConfig.star_guidance` 为 true 时，
//! `suggest()` 在经验/理论/情境之后、兜底切分之前插入星辰候选
//! （provenance `Star:<id>`），分数带 `0.15 + 0.45·归一命中`，
//! 低于可复用经验、高于盲切兜底。默认 false，行为零变更。

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// 星辰种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StarKind {
    /// 门禁类任务（可执行，有退出码）。
    Gate,
    /// 地图/索引类（定位面）。
    Map,
    /// 闭环/融合类（执行面）。
    Loop,
    /// 规约/账本类（裁决面）。
    Ledger,
}

/// 证据双锚：落点文件（仓库相对路径）＋ 工具入口（task-index id 或门命令）。
#[derive(Debug, Clone, Copy)]
pub struct StarEvidence {
    pub file: &'static str,
    pub tool: &'static str,
}

/// 星辰规约（全静态，零分配构造）。
#[derive(Debug, Clone, Copy)]
pub struct StarSpec {
    pub id: &'static str,
    pub label: &'static str,
    pub keys: &'static [&'static str],
    pub kind: StarKind,
    pub evidence: StarEvidence,
}

/// 边种类。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StarEdgeKind {
    /// A 的执行指引走向 B（先 A 后 B）。
    Guides,
    /// A 依赖 B 的输出。
    DependsOn,
    /// A 是 B 的代码落点。
    Implements,
}

impl StarEdgeKind {
    pub fn label(self) -> &'static str {
        match self {
            StarEdgeKind::Guides => "指引",
            StarEdgeKind::DependsOn => "依赖",
            StarEdgeKind::Implements => "落点",
        }
    }
}

// ── 种子星表（每条证据已在真树上逐一 `test -e` 核对，见测试） ──

const SEED: &[StarSpec] = &[
    StarSpec {
        id: "star-layer",
        label: "分层依赖审计",
        keys: &["分层", "层依赖", "layer", "跨层", "层归属", "L0", "L6"],
        kind: StarKind::Gate,
        evidence: StarEvidence {
            file: "plugins/scripts/check-layer-deps.sh",
            tool: "check-layer-deps",
        },
    },
    StarSpec {
        id: "star-orphan",
        label: "孤儿目录治理",
        keys: &["孤儿", "orphan", "未挂载", "未编译", "mod 声明"],
        kind: StarKind::Gate,
        evidence: StarEvidence {
            file: "plugins/scripts/check-orphan-dirs.sh",
            tool: "bash plugins/scripts/check-orphan-dirs.sh --strict",
        },
    },
    StarSpec {
        id: "star-codemap",
        label: "全域代码地图重建与校验",
        keys: &["地图", "codemap", "全图", "code map", "星图", "atlas", "拓扑"],
        kind: StarKind::Map,
        evidence: StarEvidence {
            file: "plugins/scripts/ops/nt_mapgen.py",
            tool: "bash plugins/scripts/check-codemap.sh",
        },
    },
    StarSpec {
        id: "star-locate",
        label: "符号定点定位",
        keys: &["定位", "在哪", "定点", "locate", "找文件", "哪个文件"],
        kind: StarKind::Map,
        evidence: StarEvidence {
            file: "plugins/scripts/ops/nt_locate.py",
            tool: "locate",
        },
    },
    StarSpec {
        id: "star-naming",
        label: "命名规范收敛",
        keys: &["命名", "naming", "前缀", "nt_"],
        kind: StarKind::Gate,
        evidence: StarEvidence {
            file: "plugins/scripts/check-naming.sh",
            tool: "check-naming",
        },
    },
    StarSpec {
        id: "star-docdrift",
        label: "文档漂移与死链",
        keys: &["文档漂移", "死链", "deadlink", "模块注释", "drift"],
        kind: StarKind::Gate,
        evidence: StarEvidence {
            file: "plugins/scripts/check-doc-drift.sh",
            tool: "check-doc-drift",
        },
    },
    StarSpec {
        id: "star-archrules",
        label: "架构规则注册表",
        keys: &["架构规则", "arch-rules", "规则注册", "开集", "基线一致"],
        kind: StarKind::Ledger,
        evidence: StarEvidence {
            file: "plugins/scripts/check-arch-rules.sh",
            tool: "bash plugins/scripts/check-arch-rules.sh",
        },
    },
    StarSpec {
        id: "star-truth",
        label: "真值面扫描",
        keys: &["真值", "truth", "空壳", "stub", "假实现", "未声明"],
        kind: StarKind::Gate,
        evidence: StarEvidence {
            file: "plugins/scripts/check-truth-surface.sh",
            tool: "check-truth-surface",
        },
    },
    StarSpec {
        id: "star-taskloop",
        label: "晶体任务闭环",
        keys: &["任务闭环", "拆解", "分发", "融合", "task loop", "follow-up"],
        kind: StarKind::Loop,
        evidence: StarEvidence {
            file: "neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_task_fusion.rs",
            tool: "NtCrystalTaskLoop::run",
        },
    },
    StarSpec {
        id: "star-taskindex",
        label: "任务索引查工具",
        keys: &["任务索引", "跑哪个", "task-index", "工具索引", "门入口"],
        kind: StarKind::Ledger,
        evidence: StarEvidence {
            file: ".neotrix/task-index.json",
            tool: "nt_find",
        },
    },
    StarSpec {
        id: "star-layermap",
        label: "层归属裁决表",
        keys: &["层归属", "layer-map", "裁决表", "ownership", "属于哪层"],
        kind: StarKind::Ledger,
        evidence: StarEvidence {
            file: ".neotrix/layer-map.json",
            tool: "layer-map",
        },
    },
    StarSpec {
        id: "star-molt",
        label: "蜕皮修剪扫描",
        keys: &["蜕皮", "修剪", "molt", "pruning", "弱记忆", "遗忘", "信噪比"],
        kind: StarKind::Loop,
        evidence: StarEvidence {
            file: "neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_renew.rs",
            tool: "MoltScan::scan",
        },
    },
    StarSpec {
        id: "star-newborn",
        label: "新生模式分离",
        keys: &["新生", "newborn", "模式分离", "neurogenesis", "新槽位", "新颖度"],
        kind: StarKind::Loop,
        evidence: StarEvidence {
            file: "neotrix-core/src/l5_cognition/nt_crystal_core/nt_crystal_renew.rs",
            tool: "NewbornGate::admit",
        },
    },
];

/// 种子边（from → to, kind）。
const SEED_EDGES: &[(&str, &str, StarEdgeKind)] = &[
    ("star-codemap", "star-locate", StarEdgeKind::Guides),
    ("star-codemap", "star-orphan", StarEdgeKind::Guides),
    ("star-layer", "star-layermap", StarEdgeKind::DependsOn),
    ("star-layer", "star-orphan", StarEdgeKind::Guides),
    ("star-taskloop", "star-taskindex", StarEdgeKind::DependsOn),
    ("star-taskloop", "star-codemap", StarEdgeKind::DependsOn),
    ("star-archrules", "star-layer", StarEdgeKind::Guides),
    ("star-docdrift", "star-truth", StarEdgeKind::Guides),
    ("star-naming", "star-codemap", StarEdgeKind::Implements),
    ("star-orphan", "star-taskloop", StarEdgeKind::Guides),
    ("star-taskloop", "star-molt", StarEdgeKind::Guides),
    ("star-taskloop", "star-newborn", StarEdgeKind::Guides),
    ("star-molt", "star-newborn", StarEdgeKind::DependsOn),
];

/// 星辰命中：节点 ＋ 分数 ＋ 一跳路径（含边种类标注）＋ 证据。
#[derive(Debug, Clone)]
pub struct StarHit {
    pub id: String,
    pub label: String,
    pub score: f64,
    /// 归一命中 0.0..=1.0（命中 keys / 全部 keys）。
    pub norm: f64,
    /// 如 `["孤儿目录治理 —指引→ 晶体任务闭环"]`，为空即孤立星。
    pub path: Vec<String>,
    pub file: String,
    pub tool: String,
}

/// 核心晶体星图：静态种子 ＋ 自包含邻接。
#[derive(Debug, Clone, Default)]
pub struct NtStarAtlas {
    nodes: Vec<StarSpec>,
    edges: Vec<(String, String, StarEdgeKind)>,
    by_id: HashMap<String, usize>,
}

impl NtStarAtlas {
    /// 工作区根（`neotrix-core` 的父目录；编译期锚定，与 CWD 无关）。
    pub fn workspace_root() -> PathBuf {
        let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
        manifest
            .parent()
            .map(|p| p.to_path_buf())
            .unwrap_or(manifest)
    }

    /// 构造：逐条核对证据文件存在性，缺失者记入返回的 `dropped` 且不进图
    /// （fail-closed；调用方不得把缺证据节点当存在用）。
    pub fn build(specs: &[StarSpec], root: &Path) -> (Self, Vec<String>) {
        let mut atlas = Self {
            nodes: Vec::new(),
            edges: Vec::new(),
            by_id: HashMap::new(),
        };
        let mut dropped = Vec::new();
        for s in specs {
            if root.join(s.evidence.file).is_file() {
                atlas.by_id.insert(s.id.to_string(), atlas.nodes.len());
                atlas.nodes.push(*s);
            } else {
                dropped.push(s.id.to_string());
            }
        }
        for (a, b, k) in SEED_EDGES {
            if atlas.by_id.contains_key(*a) && atlas.by_id.contains_key(*b) {
                atlas
                    .edges
                    .push((a.to_string(), b.to_string(), *k));
            }
        }
        (atlas, dropped)
    }

    /// 种子星图（真实树下 `dropped` 恒空，测试钉死）。
    pub fn seed() -> Self {
        Self::build(SEED, &Self::workspace_root()).0
    }

    pub fn len(&self) -> usize {
        self.nodes.len()
    }

    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    /// 核对当前种子证据（测试与门调用；返回缺失 id）。
    pub fn verify_seed(root: &Path) -> Vec<String> {
        Self::build(SEED, root).1
    }

    fn token_hits(&self, goal_lower: &str, keys: &[&str]) -> usize {
        keys.iter()
            .filter(|k| {
                let kl = k.to_lowercase();
                goal_lower.contains(kl.as_str())
            })
            .count()
    }

    /// 指引：goal → 按（命中数 desc，id asc）确定性排序的星辰，
    /// 每颗附一跳出边路径与证据。`max` 上限（0 视为 1）。
    pub fn guide(&self, goal: &str, max: usize) -> Vec<StarHit> {
        let gl = goal.to_lowercase();
        let mut hits: Vec<StarHit> = Vec::new();
        for s in &self.nodes {
            if s.keys.is_empty() {
                continue;
            }
            let h = self.token_hits(gl.as_str(), s.keys);
            if h == 0 {
                continue;
            }
            let norm = (h as f64) / (s.keys.len() as f64);
            let mut path = Vec::new();
            for (a, b, k) in &self.edges {
                if a == s.id {
                    if let Some(tgt) = self.by_id.get(b.as_str()).and_then(|&i| self.nodes.get(i)) {
                        path.push(format!("{} —{}→ {}", s.label, k.label(), tgt.label));
                    }
                }
            }
            path.sort();
            hits.push(StarHit {
                id: s.id.to_string(),
                label: s.label.to_string(),
                score: h as f64,
                norm,
                path,
                file: s.evidence.file.to_string(),
                tool: s.evidence.tool.to_string(),
            });
        }
        hits.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| a.id.cmp(&b.id))
        });
        hits.truncate(max.max(1));
        hits
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_seed_ids_unique_and_count() {
        let atlas = NtStarAtlas::seed();
        assert_eq!(atlas.len(), SEED.len(), "种子应全量进图");
        let mut ids: Vec<&str> = SEED.iter().map(|s| s.id).collect();
        ids.sort_unstable();
        ids.dedup();
        assert_eq!(ids.len(), SEED.len(), "种子 id 必须唯一");
        assert!(!atlas.is_empty());
        assert!(atlas.edge_count() > 0, "种子边不得为空");
    }

    #[test]
    fn test_seed_evidence_all_grounded_in_real_tree() {
        let dropped = NtStarAtlas::verify_seed(&NtStarAtlas::workspace_root());
        assert!(
            dropped.is_empty(),
            "种子证据缺失即漂移，须先补证据再谈指引：{dropped:?}"
        );
    }

    #[test]
    fn test_guide_hits_orphan_star() {
        let hits = NtStarAtlas::seed().guide("扫描孤儿目录并治理", 3);
        assert!(!hits.is_empty());
        assert_eq!(hits[0].id, "star-orphan");
        assert!(!hits[0].path.is_empty(), "孤儿星应有指引出边");
        assert!(hits[0].file.ends_with("check-orphan-dirs.sh"));
    }

    #[test]
    fn test_guide_hits_layer_and_codemap() {
        let atlas = NtStarAtlas::seed();
        let layer = atlas.guide("跨层引用违规怎么查", 3);
        assert!(layer.iter().any(|h| h.id == "star-layer"));
        let map = atlas.guide("重建全域代码地图 atlas", 3);
        assert!(map.iter().any(|h| h.id == "star-codemap"));
    }

    #[test]
    fn test_guide_empty_and_deterministic() {
        let atlas = NtStarAtlas::seed();
        assert!(atlas.guide("今晚火锅底料微辣", 3).is_empty());
        let a = atlas.guide("孤儿命名分层", 5);
        let b = atlas.guide("孤儿命名分层", 5);
        assert_eq!(
            a.iter().map(|h| &h.id).collect::<Vec<_>>(),
            b.iter().map(|h| &h.id).collect::<Vec<_>>(),
            "同输入必须同输出"
        );
    }

    #[test]
    fn test_build_drops_missing_evidence_fail_closed() {
        let bogus = StarSpec {
            id: "star-ghost",
            label: "幽灵星",
            keys: &["幽灵"],
            kind: StarKind::Gate,
            evidence: StarEvidence {
                file: "plugins/scripts/does-not-exist-xyz.sh",
                tool: "ghost",
            },
        };
        let root = NtStarAtlas::workspace_root();
        let (atlas, dropped) = NtStarAtlas::build(&[bogus], &root);
        assert_eq!(dropped, vec!["star-ghost".to_string()]);
        assert!(atlas.is_empty(), "缺证据节点不得进图");
        assert!(atlas.guide("幽灵", 3).is_empty());
    }
}

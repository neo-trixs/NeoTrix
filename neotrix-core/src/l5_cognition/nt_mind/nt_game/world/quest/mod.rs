pub mod loot;
// 目录+同名模块 = 本仓 facade 约定（外层只做 re-export）：module_inception 有意为之
#[allow(clippy::module_inception)]
pub mod quest;

pub use loot::{LootEntry, LootTable, RollResult};
pub use quest::{ObjectiveType, Quest, QuestObjective, QuestState};

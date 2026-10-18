pub mod dialogue;
// 目录+同名模块 = 本仓 facade 约定（外层只做 re-export）：module_inception 有意为之
#[allow(clippy::module_inception)]
pub mod npc;

pub use dialogue::{DialogueEffect, DialogueNode, DialogueResponse, DialogueTree};
pub use npc::{NpcRole, NpcState, RelationshipLevel, ScheduleEntry};

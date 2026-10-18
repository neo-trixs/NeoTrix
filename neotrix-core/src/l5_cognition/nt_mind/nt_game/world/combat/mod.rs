// 目录+同名模块 = 本仓 facade 约定（外层只做 re-export）：module_inception 有意为之
#[allow(clippy::module_inception)]
pub mod combat;
pub mod equipment;
pub mod inventory;

pub use combat::{CombatAction, CombatResult, CombatState, Combatant, DamageType};
pub use equipment::{
    CraftError, CraftingIngredient, CraftingRecipe, EquipError, EquipSlot, EquipableItem,
    EquipmentLoadout, RecipeBook, StatType,
};
pub use inventory::{Inventory, Item, ItemRarity, ItemStack};

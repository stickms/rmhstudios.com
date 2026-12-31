//! The tables, as `build.rs` wrote them.

use kit::data::{List, Map, Text};
use kit::table;

use super::tables::*;

pub static ENEMIES: List<EnemyDef> = table!("enemies");
pub static UPGRADES: List<UpgradeDef> = table!("upgrades");
pub static BOSSES: List<BossDef> = table!("bosses");
pub static MAPS: List<MapDef> = table!("maps");
pub static CHARACTERS: List<CharacterDef> = table!("characters");
pub static WEAPONS: List<WeaponDef> = table!("weapons");
pub static MODIFIERS: List<ModifierDef> = table!("modifiers");
pub static NODES: List<NodeDef> = table!("nodes");
pub static ABILITIES: List<AbilityDef> = table!("abilities");
pub static DIALOGUE: List<Trigger> = table!("dialogue");
pub static MARKS: List<Mark> = table!("marks");
pub static SPRITES: Sprites = table!("sprites");
pub static ICONS: Map<Text> = table!("icons");

pub fn enemy(kind: EnemyKind) -> &'static EnemyDef {
    ENEMIES.iter().find(|def| def.kind == kind).unwrap_or(&ENEMIES.0[0])
}

pub fn upgrade(id: UpgradeId) -> &'static UpgradeDef {
    UPGRADES.iter().find(|def| def.id == id).unwrap_or(&UPGRADES.0[0])
}

pub fn character(id: CharacterId) -> &'static CharacterDef {
    CHARACTERS.iter().find(|def| def.id == id).unwrap_or(&CHARACTERS.0[0])
}

pub fn weapon(id: WeaponId) -> &'static WeaponDef {
    WEAPONS.iter().find(|def| def.id == id).unwrap_or(&WEAPONS.0[0])
}

pub fn modifier(id: ModifierId) -> &'static ModifierDef {
    MODIFIERS.iter().find(|def| def.id == id).unwrap_or(&MODIFIERS.0[0])
}

pub fn node(id: NodeId) -> &'static NodeDef {
    NODES.iter().find(|def| def.id == id).unwrap_or(&NODES.0[0])
}

pub fn ability(id: AbilityId) -> &'static AbilityDef {
    ABILITIES.iter().find(|def| def.id == id).unwrap_or(&ABILITIES.0[0])
}

pub fn map_for_wave(wave: i32) -> &'static MapDef {
    MAPS.iter().find(|map| wave >= map.start_wave && wave <= map.end_wave).unwrap_or(&MAPS.0[0])
}

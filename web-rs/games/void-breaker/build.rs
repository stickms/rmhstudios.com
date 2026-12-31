//! The tables as Rust (`kit::data`).

use kit::data::{List, Map, build};

#[allow(dead_code)]
#[path = "src/engine/tables.rs"]
mod tables;

fn main() {
    build::<List<tables::EnemyDef>>("enemies");
    build::<List<tables::UpgradeDef>>("upgrades");
    build::<List<tables::BossDef>>("bosses");
    build::<List<tables::MapDef>>("maps");
    build::<List<tables::CharacterDef>>("characters");
    build::<List<tables::WeaponDef>>("weapons");
    build::<List<tables::ModifierDef>>("modifiers");
    build::<List<tables::NodeDef>>("nodes");
    build::<List<tables::AbilityDef>>("abilities");
    build::<List<tables::Trigger>>("dialogue");
    build::<List<tables::Mark>>("marks");
    build::<tables::Sprites>("sprites");
    build::<Map<kit::data::Text>>("icons");
}

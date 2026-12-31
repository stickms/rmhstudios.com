//! The tables as Rust (`kit::data`).

use kit::data::{List, build};

#[allow(dead_code)]
#[path = "src/engine/tables.rs"]
mod tables;

#[allow(dead_code)]
#[path = "src/ui/tables.rs"]
mod screens;

fn main() {
    build::<List<tables::BossDef>>("bosses");
    build::<List<tables::CatalystDef>>("catalysts");
    build::<List<tables::ClassDef>>("classes");
    build::<List<tables::CodexEntry>>("codex");
    build::<List<tables::EnemyDef>>("enemies");
    build::<List<tables::MetaUpgradeDef>>("metaUpgrades");
    build::<List<tables::PassiveDef>>("passives");
    build::<tables::Waves>("waves");
    build::<tables::Weapons>("weapons");
    build::<tables::Sprites>("sprites");
    build::<kit::data::Map<kit::data::Text>>("icons");
    build::<List<screens::PatchVersion>>("patchNotes");
    build::<screens::Shop>("shop");
}

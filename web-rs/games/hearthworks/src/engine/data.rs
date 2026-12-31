//! The tables themselves (`data/*.json`, written from the TypeScript by `pnpm games:tables`), by id.

use kit::data::{List, Map, Text};
use kit::table;

use super::ids::*;
pub use super::tables::*;

pub static BUILDINGS: List<Building> = table!("buildings");
pub static CROPS: List<Crop> = table!("crops");
pub static ITEMS: List<Item> = table!("items");
pub static RECIPES: List<Recipe> = table!("recipes");
pub static WEAPONS: List<Weapon> = table!("weapons");
pub static OFFICERS: List<Officer> = table!("officers");
pub static ZONES: List<Zone> = table!("zones");
pub static UTILITIES: List<Utility> = table!("utilities");
pub static EVENTS: List<CityEvent> = table!("events");
pub static MILESTONES: List<Milestone> = table!("milestones");
pub static SKINS: List<Skin> = table!("skins");
/// The colours, by the names the models use (`art/palette.ts`).
pub static PALETTE: Map<Text> = table!("palette");
// The models turn by a quarter of a circle, as the TypeScript writes it.
#[allow(clippy::approx_constant)]
pub static MODELS: Map<List<Part>> = table!("models");
/// In the order of the skins.
pub static LOOKS: List<Look> = table!("looks");

macro_rules! by_id {
    ($($id:ident => $table:ident: $def:ident),+) => {$(
        impl $id {
            pub fn def(self) -> &'static $def {
                &$table.0[self.index()]
            }
        }
    )+};
}

by_id!(
    BuildingId => BUILDINGS: Building,
    CropId => CROPS: Crop,
    ItemId => ITEMS: Item,
    WeaponId => WEAPONS: Weapon,
    OfficerKind => OFFICERS: Officer,
    ZoneId => ZONES: Zone,
    UtilityId => UTILITIES: Utility,
    CityEventId => EVENTS: CityEvent,
    SkinId => SKINS: Skin
);

impl Crop {
    pub fn yields(&self) -> ItemId {
        // The tables' test holds every word to an id.
        ItemId::of(self.yield_item.0).unwrap_or(ItemId::Wheat)
    }
}
impl Officer {
    pub fn gun(&self) -> WeaponId {
        WeaponId::of(self.weapon.0).unwrap_or(WeaponId::Pistol)
    }
}

pub fn recipe(id: &str) -> Option<&'static Recipe> {
    RECIPES.0.iter().find(|recipe| recipe.id.0 == id)
}
pub fn milestone(id: &str) -> Option<&'static Milestone> {
    MILESTONES.0.iter().find(|milestone| milestone.id.0 == id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_table_is_in_the_ids_order_and_names_only_ids() {
        macro_rules! in_order {
            ($($id:ident $table:ident),+) => {$(
                assert_eq!($table.0.len(), $id::ALL.len());
                for (one, row) in $id::ALL.iter().zip($table.0) {
                    assert_eq!(one.word(), row.id.0);
                }
            )+};
        }
        in_order!(BuildingId BUILDINGS, CropId CROPS, ItemId ITEMS, WeaponId WEAPONS, OfficerKind OFFICERS);
        in_order!(ZoneId ZONES, UtilityId UTILITIES, CityEventId EVENTS, SkinId SKINS);
        assert!(CROPS.0.iter().all(|crop| ItemId::of(crop.yield_item.0).is_some()));
        assert!(OFFICERS.0.iter().all(|officer| WeaponId::of(officer.weapon.0).is_some()));
        for recipe in RECIPES.0 {
            assert!(ItemId::of(recipe.output.0).is_some());
            assert!(recipe.inputs.iter().all(|(item, _)| ItemId::of(item.0).is_some()));
        }
        assert!(MILESTONES.0.iter().filter_map(|m| m.reward_skin).all(|skin| SkinId::of(skin.0).is_some()));
    }
}

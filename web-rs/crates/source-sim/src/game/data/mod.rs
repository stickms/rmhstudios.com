//! `lib/tf2-game/data`: class, weapon, item and building tables and the damage formulas. The tables are
//! generated from the TypeScript (`traces/gen-data.ts`); the formulas are ported. The sound tables are
//! `source-client`'s.

#[rustfmt::skip]
mod rules_tables;
pub use rules_tables::*;

mod damage;
pub use damage::*;

use serde::Deserialize;
use std::collections::BTreeMap;
use std::sync::LazyLock;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeathSounds {
    pub generic: String,
    pub crit: String,
    pub melee: String,
    pub explosion: String,
}

#[derive(Debug, Deserialize)]
pub struct CameraOffset {
    pub forward: f64,
    pub right: f64,
    pub up: f64,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ClassData {
    pub class_index: i32,
    pub name: String,
    pub display_name: String,
    pub script_name: String,
    pub localize_name: String,
    pub model: String,
    pub model_hwm: String,
    pub hands_model: String,
    pub max_health: f64,
    pub max_speed: f64,
    pub max_armor: f64,
    pub view_offset_z: f64,
    /// By ammo type name (`primary`, `secondary`, `metal`, `grenades1` to `grenades3`).
    pub max_ammo: BTreeMap<String, f64>,
    /// Stock item defindex per loadout slot name.
    pub default_loadout: BTreeMap<String, i32>,
    pub script_weapons: Vec<String>,
    pub grenades: Vec<String>,
    pub buildables: Vec<String>,
    pub death_sounds: DeathSounds,
    pub voice_prefix: String,
    pub third_person_camera_offset: CameraOffset,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FireMode {
    pub damage: f64,
    pub range: f64,
    pub bullets_per_shot: f64,
    pub spread: f64,
    pub punch_angle: f64,
    pub time_fire_delay: f64,
    pub time_idle: f64,
    pub time_idle_empty: f64,
    pub time_reload_start: f64,
    pub time_reload: f64,
    pub draw_crosshair: bool,
    pub ammo_per_shot: f64,
    pub use_rapid_fire_crits: bool,
    pub projectile: String,
    pub projectile_speed: f64,
    pub smack_delay: f64,
}

/// A weapon script, stock or an unlock's.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeaponScript {
    pub script_name: String,
    pub weapon_id_name: String,
    pub weapon_id: i32,
    pub print_name: String,
    pub weapon_type: String,
    pub bucket: i32,
    pub bucket_position: i32,
    /// −1 = no clip.
    pub clip_size: f64,
    pub default_clip: f64,
    pub primary_ammo: Option<String>,
    pub secondary_ammo: Option<String>,
    pub melee_weapon: bool,
    pub reloads_singly: bool,
    pub random_crits: String,
    pub damage_type: u32,
    pub built_right_handed: bool,
    pub anim_prefix: String,
    pub primary: FireMode,
    pub secondary: FireMode,
    pub damage_radius: f64,
    pub lower_main_weapon: bool,
    pub has_team_skins_viewmodel: bool,
    pub has_team_skins_worldmodel: bool,
    pub do_instant_eject_brass: bool,
    #[serde(default)]
    pub sounds: BTreeMap<String, String>,
    pub script_view_model: Option<String>,
    pub script_player_model: Option<String>,
    pub muzzle_flash_model: Option<String>,
    pub muzzle_flash_model_duration: Option<f64>,
    pub muzzle_flash_particle: Option<String>,
    pub tracer_effect: Option<String>,
    pub brass_model: Option<String>,
    pub explosion_sound: Option<String>,
    pub explosion_effect: Option<String>,
    pub explosion_player_effect: Option<String>,
    pub explosion_water_effect: Option<String>,
    /// An unlock's: the stock script whose implementation runs it.
    pub base: Option<String>,
    #[serde(default)]
    pub own_class: bool,
    #[serde(default)]
    pub own_sounds: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PerClass {
    pub script_name: String,
    pub slot: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StockWeapon {
    pub defindex: i32,
    pub name: String,
    pub display_name: String,
    pub item_class: String,
    pub per_class: BTreeMap<String, PerClass>,
    pub role: String,
    pub view_model: Option<String>,
    pub attach_to_hands: bool,
    pub world_model: Option<String>,
    pub vm_activities: BTreeMap<String, String>,
    pub sounds: BTreeMap<String, String>,
}

/// An attribute's value: a number, or a string as items_game spells it.
#[derive(Clone, Debug, Deserialize, PartialEq)]
#[serde(untagged)]
pub enum AttributeValue {
    Num(f64),
    Str(String),
}

#[derive(Clone, Debug, Deserialize)]
pub struct ItemAttribute {
    pub name: String,
    pub class: Option<String>,
    pub value: AttributeValue,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StockItem {
    pub defindex: i32,
    pub name: String,
    pub item_name: String,
    pub display_name: String,
    pub item_class: String,
    pub item_slot: String,
    pub used_by_classes: BTreeMap<String, String>,
    pub model_player: Option<String>,
    pub model_world: Option<String>,
    pub attach_to_hands: bool,
    pub anim_slot: Option<String>,
    pub attributes: Vec<ItemAttribute>,
    #[serde(default)]
    pub animation_replacement: BTreeMap<String, String>,
    #[serde(default)]
    pub sound_overrides: BTreeMap<String, String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ObjectInfo {
    pub class_name: String,
    pub status_name: String,
    pub build_time: f64,
    pub max_objects: f64,
    pub cost: f64,
    pub cost_multiplier: f64,
    pub upgrade_cost: f64,
    pub upgrade_duration: f64,
    pub max_upgrade_level: i32,
    pub selection_slot: i32,
    pub selection_position: i32,
    pub build_count: f64,
    pub solid_to_player_movement: bool,
    pub view_model: Option<String>,
    pub player_model: Option<String>,
    pub explode_sound: Option<String>,
    pub explode_effect: Option<String>,
    pub upgrade_sound: Option<String>,
    pub metal_to_drop_in_gibs: f64,
}

#[derive(Debug, Deserialize)]
pub struct MapInfo {
    pub name: String,
    /// `ctf`, `cp`, `cp_ad`, `koth`, `pl` or `arena`.
    pub mode: String,
    pub title: String,
}

#[derive(Debug, Deserialize)]
pub struct MapList {
    pub maps: Vec<MapInfo>,
    pub test: Vec<MapInfo>,
}

macro_rules! table {
    ($name:ident: $type:ty = $file:literal) => {
        pub static $name: LazyLock<$type> =
            LazyLock::new(|| serde_json::from_str(include_str!($file)).expect(concat!($file, " is generated")));
    };
}

table!(CLASS_DATA: BTreeMap<i32, ClassData> = "classes.json");
table!(WEAPON_SCRIPTS: BTreeMap<String, WeaponScript> = "weapon_scripts.json");
table!(UNLOCK_WEAPON_SCRIPTS: BTreeMap<String, WeaponScript> = "unlock_scripts.json");
table!(STOCK_WEAPONS: BTreeMap<i32, StockWeapon> = "stock_weapons.json");
table!(TF_WEAPON_IDS: BTreeMap<String, i32> = "weapon_ids.json");
table!(STOCK_ITEMS: BTreeMap<i32, StockItem> = "stock_items.json");
table!(UPGRADEABLE_STOCK_ALIASES: BTreeMap<i32, i32> = "item_aliases.json");
table!(OBJECT_INFO: BTreeMap<String, ObjectInfo> = "object_info.json");
table!(MAPS: MapList = "maps.json");

/// The script a class spawns for a stock item (shotguns and pistols differ per class).
pub fn weapon_script_for(defindex: i32, class_name: &str) -> Option<&'static WeaponScript> {
    let entry = STOCK_WEAPONS.get(&defindex)?.per_class.get(class_name)?;
    WEAPON_SCRIPTS.get(&entry.script_name)
}

/// Third-person activity suffix for a role.
pub fn player_anim_suffix(role: &str) -> &str {
    if role == "PRIMARY2" { "PRIMARY" } else { role }
}

/// The map's entry, `None` when it is not on the allowlist.
pub fn find_tf2_map(name: &str) -> Option<&'static MapInfo> {
    MAPS.maps.iter().find(|m| m.name == name)
}

/// With the test maps: for a session that runs in the player's own page.
pub fn find_tf2_local_map(name: &str) -> Option<&'static MapInfo> {
    find_tf2_map(name).or_else(|| MAPS.test.iter().find(|m| m.name == name))
}

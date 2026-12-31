//! The shapes of the tables, which `build.rs` reads too. A field of a table that is not here stops the build.
//! `Map` is sorted by name: where the TypeScript's order matters the table is a list of pairs.

use kit::data::{List, Map, Text};
use kit::names;
use serde::Deserialize;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BossAttack {
    pub id: Text,
    pub name: Text,
    pub cooldown: f64,
    pub damage: f64,
    pub description: Text,
    pub params: Map<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BossPhase {
    pub name: Text,
    pub hp_threshold: f64,
    pub attacks: List<BossAttack>,
    pub modifiers: Map<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct BossDef {
    pub id: Text,
    pub name: Text,
    pub title: Text,
    pub spawn_time: f64,
    pub base_hp: f64,
    pub base_speed: f64,
    pub size: f64,
    pub armor: f64,
    pub dps_cap_per_second: f64,
    pub hp_regen_per_second: f64,
    pub enrage_time: f64,
    pub phases: List<BossPhase>,
    pub drop_coins: f64,
    pub drop_chest_coins: (f64, f64),
    pub drop_weapon_upgrades: (f64, f64),
    pub description: Text,
    pub color: Text,
}

names!(CatalystTrigger {
    OnDamageTaken = "on_damage_taken",
    OnAttack = "on_attack",
    OnHit = "on_hit",
    OnKill = "on_kill",
    Periodic = "periodic",
    PassiveAura = "passive_aura",
    OnStationary = "on_stationary",
    OnMiss = "on_miss",
    OnHpThreshold = "on_hp_threshold",
});

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatalystEffect {
    #[serde(rename = "type")]
    pub trigger: CatalystTrigger,
    pub effect_id: Text,
    pub params: Map<List<f64>>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CatalystDef {
    pub id: Text,
    pub name: Text,
    pub max_level: f64,
    pub evolves_weapon_id: Text,
    pub effect: CatalystEffect,
    pub descriptions: List<Text>,
    pub color: Text,
    pub icon_frame: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct AbilityDef {
    pub id: Text,
    pub name: Text,
    pub description: Text,
    pub cooldown: f64,
    pub unlock_level: f64,
    #[serde(rename = "type")]
    pub kind: Text,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ClassDef {
    pub id: Text,
    pub name: Text,
    pub description: Text,
    pub tagline: Text,
    pub difficulty: Text,
    pub unlock_condition: Text,
    pub unlock_cost: f64,
    pub starting_weapon_id: Text,
    pub base_stats: Map<f64>,
    pub ability1: AbilityDef,
    pub ability2: AbilityDef,
    pub color: Text,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CodexEntry {
    pub id: Text,
    pub name: Text,
    /// `enemy` or `boss`.
    pub kind: Text,
    pub color: Text,
    pub lore: Text,
}

names!(Behavior {
    DirectChase = "direct_chase",
    Sinusoidal = "sinusoidal",
    MeleeLunger = "melee_lunger",
    Phaser = "phaser",
    Pouncer = "pouncer",
    RangedKiter = "ranged_kiter",
    Swarm = "swarm",
    SupportCaster = "support_caster",
    TankSlammer = "tank_slammer",
    Stealth = "stealth",
    EliteMelee = "elite_melee",
    EliteRanged = "elite_ranged",
    ZoneDenier = "zone_denier",
    HeavyMelee = "heavy_melee",
    Disabler = "disabler",
    NecroCaster = "necro_caster",
});

names!(Shape {
    Circle = "circle",
    Square = "square",
    Triangle = "triangle",
    Diamond = "diamond",
    Hexagon = "hexagon",
    Star = "star",
    Pentagon = "pentagon",
});

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EnemyDef {
    pub id: Text,
    pub name: Text,
    pub tier: u8,
    pub base_hp: f64,
    pub base_damage: f64,
    pub base_speed: f64,
    pub xp_drop: f64,
    pub threat_cost: f64,
    pub behavior: Behavior,
    pub shape: Shape,
    pub color: Text,
    pub radius: f64,
    pub can_fly: bool,
    pub description: Text,
    pub special_params: Map<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MetaUpgradeDef {
    pub id: Text,
    pub name: Text,
    pub max_level: f64,
    pub costs: List<f64>,
    pub effect_per_level: Map<f64>,
    pub description: Text,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PassiveLevelBonus {
    pub level: f64,
    pub effect_id: Text,
    pub description: Text,
    pub params: Map<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct PassiveDef {
    pub id: Text,
    pub name: Text,
    pub max_level: f64,
    pub stat_bonus_per_level: Map<f64>,
    /// Always null.
    pub evolves_weapon_id: Option<Text>,
    pub description: Text,
    pub color: Text,
    pub icon_frame: u32,
    #[serde(default)]
    pub level_bonuses: Option<List<PassiveLevelBonus>>,
}

names!(WaveSpecial {
    BossSpawn = "boss_spawn",
    PreBossRamp = "pre_boss_ramp",
    PostBossRecovery = "post_boss_recovery",
    CalmBeforeStorm = "calm_before_storm",
    Surge = "surge",
    HordeSurge = "horde_surge",
    EliteGauntlet = "elite_gauntlet",
});

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WaveEvent {
    pub start_time: f64,
    pub end_time: f64,
    pub description: Text,
    pub enemy_composition: List<Text>,
    pub spawn_rate_multiplier: f64,
    #[serde(default)]
    pub special_event: Option<WaveSpecial>,
    #[serde(default)]
    pub boss_id: Option<Text>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct HordeSurge {
    pub time: f64,
    pub total_count: f64,
    pub composition: List<(Text, f64)>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Waves {
    pub threat_costs: List<(Text, f64)>,
    pub timeline: List<WaveEvent>,
    pub horde_surges: List<HordeSurge>,
    pub max_active_enemies: f64,
    pub horde_surge_min_radius: f64,
    pub horde_surge_max_radius: f64,
    pub heat_max: f64,
}

names!(WeaponType {
    MeleeSweep = "melee_sweep",
    Homing = "homing",
    Directional = "directional",
    LobbedAoe = "lobbed_aoe",
    CircularCleave = "circular_cleave",
    Beam = "beam",
    Boomerang = "boomerang",
    Lash = "lash",
    GroundAoe = "ground_aoe",
    MultiProjectile = "multi_projectile",
    AutoStrike = "auto_strike",
    Aura = "aura",
    Orbital = "orbital",
    DirectShot = "direct_shot",
});

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WeaponDef {
    pub id: Text,
    pub name: Text,
    #[serde(rename = "type")]
    pub kind: WeaponType,
    pub base_damage: f64,
    pub base_cooldown: f64,
    pub description: Text,
    pub evolution_catalyst_id: Option<Text>,
    pub evolved_weapon_id: Option<Text>,
    pub color: Text,
    pub icon_frame: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct EvolvedWeaponDef {
    pub id: Text,
    pub name: Text,
    #[serde(rename = "type")]
    pub kind: WeaponType,
    pub base_damage: f64,
    pub base_cooldown: f64,
    pub description: Text,
    pub base_weapon_id: Text,
    pub color: Text,
    pub icon_frame: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Weapons {
    pub weapons: List<WeaponDef>,
    pub evolved: List<EvolvedWeaponDef>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SheetDef {
    pub src: Text,
    pub frame_width: u32,
    pub frame_height: u32,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Sprites {
    pub sheets: List<SheetDef>,
    pub weapon_icons: Text,
    pub passive_icons: Text,
    pub catalyst_icons: Text,
    pub pickup_frames: Map<u32>,
    pub tile_frames: Map<List<u32>>,
    pub all_tile_frames: List<u32>,
    pub prop_frames: Map<u32>,
    pub prop_damaged_frames: Map<u32>,
    pub structure_prop_frames: Map<u32>,
    pub structure_prop_damaged_frames: Map<u32>,
    pub player_scale: f64,
    pub pickup_scale: f64,
    pub prop_scale: f64,
    pub summon_scale: f64,
}

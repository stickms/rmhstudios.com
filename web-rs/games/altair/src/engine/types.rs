//! `engine/types.ts`. Numbers are `f64`, ids are `u32` (from [`GameWorld::create_id`]).
//!
//! What the TypeScript shares by reference is shared by id here:
//! - The boss is one object, in `world.enemies` AND in `bossState.entity`. `BossState::entity_id` names it; see
//!   `boss_system::BossState`.
//! - A multiplayer player's entity is both in `world.players` and, during its pass, `world.player`: it is moved in and
//!   out with `mem::swap` (`multiplayer::player_state`).
//! - Spatial hashes hold copies (`spatial_hash`).
//!
//! Lists keep the TypeScript's array order; `Set`s and `Map`s that are iterated are `Vec`s in insertion order.

use kit::data::Text;
use serde::ser::SerializeMap;
use serde::{Serialize, Serializer};
use std::borrow::Cow;

use super::animation::AnimationState;
use super::rng::Rng;

/// A `Set<number>`, in insertion order. A prop is held under minus its id (`collisions`), which wraps here.
#[derive(Clone, Debug, Default)]
pub struct IdSet(pub Vec<u32>);

/// Written with the TypeScript's signs.
impl Serialize for IdSet {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        to.collect_seq(self.0.iter().map(|id| *id as i32))
    }
}

impl IdSet {
    pub fn has(&self, id: u32) -> bool {
        self.0.contains(&id)
    }
    pub fn add(&mut self, id: u32) {
        if !self.has(id) {
            self.0.push(id);
        }
    }
    pub fn clear(&mut self) {
        self.0.clear();
    }
    pub fn len(&self) -> usize {
        self.0.len()
    }
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

/// A `Record<string, number>` (`aiParams`, `attackTimers`, meta bonuses), its keys in insertion order. A key that is
/// not there is None: write `?? 0` and `=== undefined` as the TypeScript does.
#[derive(Clone, Debug, Default)]
pub struct Rec(pub Vec<(Cow<'static, str>, f64)>);

impl Rec {
    pub fn get(&self, key: &str) -> Option<f64> {
        self.0.iter().find(|(k, _)| k == key).map(|(_, v)| *v)
    }
    pub fn num(&self, key: &str) -> f64 {
        self.get(key).unwrap_or(0.0)
    }
    pub fn set(&mut self, key: impl Into<Cow<'static, str>>, value: f64) {
        let key = key.into();
        match self.0.iter_mut().find(|(k, _)| *k == key) {
            Some(slot) => slot.1 = value,
            None => self.0.push((key, value)),
        }
    }
    pub fn remove(&mut self, key: &str) {
        self.0.retain(|(k, _)| k != key);
    }
}

impl Serialize for Rec {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        let mut map = to.serialize_map(Some(self.0.len()))?;
        for (k, v) in &self.0 {
            map.serialize_entry(k.as_ref(), v)?;
        }
        map.end()
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct HistoryPoint {
    pub x: f64,
    pub y: f64,
    pub hp: f64,
    pub time: f64,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlayerEntity {
    pub id: u32,
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub facing_x: f64,
    pub facing_y: f64,
    pub hp: f64,
    pub max_hp: f64,
    pub i_frames: f64,
    pub shield_hp: f64,
    /// The last 4 seconds at 10 Hz (Chronomancer rewind).
    pub position_history: Vec<HistoryPoint>,
    #[serde(skip)]
    pub anim_state: Option<AnimationState>,
    #[serde(rename = "blockTimer", skip_serializing_if = "Option::is_none")]
    pub block_timer: Option<f64>,
    #[serde(rename = "blockDR", skip_serializing_if = "Option::is_none")]
    pub block_dr: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub windup_slow_timer: Option<f64>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EnemyEntity {
    pub id: u32,
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub def_id: Text,
    pub hp: f64,
    pub max_hp: f64,
    pub damage: f64,
    pub speed: f64,
    pub xp_drop: f64,
    pub flash_timer: f64,
    /// The TypeScript's strings, unchanged.
    pub ai_state: Text,
    pub ai_timer: f64,
    pub ai_timer2: f64,
    pub ai_params: Rec,
    pub status_effects: Vec<StatusEffect>,
    pub is_boss: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boss_id: Option<Text>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub boss_phase: Option<f64>,
    pub armor: f64,
    pub intangible: bool,
    pub can_fly: bool,
    pub opacity: f64,
    pub dash_vx: f64,
    pub dash_vy: f64,
    pub last_move_vx: f64,
    pub last_move_vy: f64,
    #[serde(skip)]
    pub anim_state: Option<AnimationState>,
    pub is_dead: bool,
    pub corpse_timer: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_hit_by: Option<String>,
}

/// Optional booleans of the TypeScript are `false` when absent.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectileEntity {
    pub id: u32,
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub vx: f64,
    pub vy: f64,
    pub damage: f64,
    pub pierce_left: f64,
    pub hit_enemy_ids: IdSet,
    pub lifetime: f64,
    pub is_enemy: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weapon_id: Option<Text>,
    pub color: Cow<'static, str>,
    pub returning: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin_x: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub origin_y: Option<f64>,
    pub homing: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub homing_strength: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aoe_radius: Option<f64>,
    pub is_pool: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pool_damage_per_tick: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pool_tick_interval: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pool_timer: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pool_radius: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pool_slow_pct: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crit_chance: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub crit_multiplier: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub splash_on_kill_radius: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub splash_on_kill_damage_pct: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slow_on_hit_pct: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub slow_on_hit_duration: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub return_damage_bonus: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lifesteal_pct: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_def_id: Option<Text>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pool_tick_step: Option<f64>,
}

kit::names!(PickupType {
    XpSmall = "xp_small",
    XpMedium = "xp_medium",
    XpLarge = "xp_large",
    Coin = "coin",
    Food = "food",
    Magnet = "magnet",
    Vacuum = "vacuum",
    Rosary = "rosary",
    Chest = "chest",
    Clock = "clock",
    ShieldOrb = "shield_orb",
    Bomb = "bomb",
});

#[derive(Clone, Debug, Serialize)]
pub struct PickupEntity {
    pub id: u32,
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    #[serde(rename = "type")]
    pub kind: PickupType,
    pub value: f64,
    pub magnetized: bool,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ParticleEntity {
    pub id: u32,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub life: f64,
    pub max_life: f64,
    pub color: Cow<'static, str>,
    pub radius: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub font_size: Option<f64>,
}

kit::names!(StatusType {
    Poison = "poison",
    Slow = "slow",
    Stun = "stun",
    Freeze = "freeze",
    Curse = "curse",
    Mark = "mark",
    Empower = "empower",
    Intangible = "intangible",
});

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StatusEffect {
    #[serde(rename = "type")]
    pub kind: StatusType,
    pub duration: f64,
    pub magnitude: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub source_id: Option<u32>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MeleeHitbox {
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub angle: f64,
    pub arc: f64,
    pub damage: f64,
    pub lifetime: f64,
    pub max_lifetime: f64,
    pub hit_enemy_ids: IdSet,
    pub weapon_id: Text,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_targets: Option<f64>,
    #[serde(rename = "blockDR", skip_serializing_if = "Option::is_none")]
    pub block_dr: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub block_duration: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner_id: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuraEffect {
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub damage_per_tick: f64,
    pub tick_interval: f64,
    pub timer: f64,
    pub weapon_id: Text,
    pub hit_enemy_ids: IdSet,
    pub tick_hit_enemy_ids: IdSet,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_targets: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub knockback: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inner_radius: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner_id: Option<String>,
}

kit::names!(SummonType { Skeleton = "skeleton" });

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SummonEntity {
    pub id: u32,
    pub x: f64,
    pub y: f64,
    pub radius: f64,
    pub hp: f64,
    pub max_hp: f64,
    pub damage: f64,
    pub attack_speed: f64,
    pub attack_timer: f64,
    pub speed: f64,
    pub lifetime: f64,
    pub target_id: Option<u32>,
    #[serde(rename = "type")]
    pub kind: SummonType,
    #[serde(skip)]
    pub anim_state: Option<AnimationState>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner_id: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Camera {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
    pub shake_x: f64,
    pub shake_y: f64,
    pub shake_intensity: f64,
    pub shake_duration: f64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct InputState {
    pub dx: f64,
    pub dy: f64,
    /// A set of key names (`w`, `arrowup`, …), in insertion order.
    pub keys: Vec<String>,
}

/// `syncStoreToWorld` makes these anew after a pick: what is not copied there is reset, `swing_count` included.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WeaponState {
    pub weapon_id: Text,
    pub level: f64,
    pub evolved: bool,
    pub cooldown_timer: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_timer: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub orbit_angle: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub windup_timer: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub block_timer: Option<f64>,
    /// `weapon-system.ts`'s `WeakMap<WeaponState, {swingCount}>`.
    #[serde(skip)]
    pub swing_count: u32,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PassiveState {
    pub passive_id: Text,
    pub level: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalystState {
    pub catalyst_id: Text,
    pub level: f64,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BossWarning {
    pub boss_id: Text,
    pub timer: f64,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameWorld {
    pub class_id: Text,
    pub player: PlayerEntity,
    pub enemies: Vec<EnemyEntity>,
    pub projectiles: Vec<ProjectileEntity>,
    pub pickups: Vec<PickupEntity>,
    pub particles: Vec<ParticleEntity>,
    pub melee_hitboxes: Vec<MeleeHitbox>,
    pub auras: Vec<AuraEffect>,
    pub summons: Vec<SummonEntity>,
    pub pools: Vec<ProjectileEntity>,
    pub camera: Camera,
    pub input_state: InputState,
    pub weapons: Vec<WeaponState>,
    pub passives: Vec<PassiveState>,
    pub catalysts: Vec<CatalystState>,
    pub time: f64,
    pub time_scale: f64,
    /// Only above Heat 0.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub heat: Option<f64>,
    pub next_id: u32,
    pub boss_active: bool,
    pub boss_warning: Option<BossWarning>,
    pub weapons_disabled: bool,
    pub weapons_disabled_timer: f64,
    /// The simulation's random stream (`rng.rs`). Not part of the TypeScript world.
    #[serde(skip)]
    pub rng: Rng,
    /// Multiplayer only, the TypeScript's `isMultiplayer && players`: where the living players (not downed, dead or
    /// spectating) are, in `players` order. The host sets it before the enemy AI. Empty: enemies go for `player`.
    #[serde(skip)]
    pub target_positions: Vec<(f64, f64)>,
}

impl GameWorld {
    /// `createId(world)`.
    pub fn create_id(&mut self) -> u32 {
        self.next_id += 1;
        self.next_id
    }
}

// ---- Multiplayer ------------------------------------------------------------

pub const PLAYER_SLOT_COLORS: [&str; 4] = ["#4A9EFF", "#FF4A4A", "#4AFF7A", "#FFD84A"];

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MultiplayerPlayerEntity {
    /// The `PlayerEntity` part. Swapped with `world.player` for this player's pass, and stale until swapped back.
    #[serde(flatten)]
    pub base: PlayerEntity,
    pub player_id: String,
    pub class_id: Text,
    pub color: Text,
    pub slot: f64,
    pub is_downed: bool,
    pub down_timer: f64,
    pub revival_progress: f64,
    pub reviver_id: Option<String>,
    pub is_spectating: bool,
    pub is_dead: bool,
    pub weapons: Vec<WeaponState>,
    pub passives: Vec<PassiveState>,
    pub catalysts: Vec<CatalystState>,
    pub ability_state: Rec,
    pub input_state: InputState,
    pub camera: Camera,
    pub threat_score: f64,
    pub damage_dealt: f64,
    pub last_input_time: f64,
    pub is_afk: bool,
    pub invuln_timer: f64,
    pub might_buff: f64,
    pub might_buff_amount: f64,
    pub join_time: f64,
}

#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ScalingState {
    pub target_player_count: f64,
    pub current_player_count: f64,
    pub transition_timer: f64,
    pub transition_duration: f64,
    pub hp_multiplier: f64,
    pub damage_multiplier: f64,
    pub spawn_budget_multiplier: f64,
    pub boss_hp_multiplier: f64,
    pub max_enemies: f64,
    pub coin_drop_rate: f64,
}

/// The TypeScript's `extends GameWorld`: the world is the field `base`, which the sim functions take.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MultiplayerGameWorld {
    #[serde(flatten)]
    pub base: GameWorld,
    /// In the order they joined (`Map` insertion order).
    pub players: Vec<MultiplayerPlayerEntity>,
    pub player_count: f64,
    pub alive_player_count: f64,
    pub scaling_state: ScalingState,
    pub shared_kills: f64,
    pub host_player_id: String,
    pub xp_trickle_accum: Vec<(String, f64)>,
}

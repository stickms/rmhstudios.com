//! `player.ts`: a Counter-Strike player: money, armour and kit, the weapons' slots, and what movement and damage read.
//!
//! As TF2's (`source_sim::game::player`), a player is never taken out of its slot: the functions here take the world
//! and the player's id and borrow the player only briefly, so damage, death and spawning can reach any player.

mod damage;
mod items;
mod net;
mod think;

pub use damage::{commit_suicide, explode, on_take_damage};
pub use items::{
    buy, can_reach_bomb, drop_active, drop_weapon, give_named_weapon, in_buy_zone, pick_up, remove_weapon,
    strip_for_new_match, switch_away_from_empty_slot, switch_to_best, switch_to_slot,
};
pub use net::{Record, restore};
pub use think::{request_class, request_team, run_player, spawn_player};

use crate::combat::AimPunch;
use crate::constants::*;
use crate::entities::any_class;
use crate::movement::{HULL_MAX, HULL_MIN};
use crate::net_schema::NET_CS_PLAYER;
use crate::weapons::{CsWeapon, c4};
use source_sim::constants::*;
use source_sim::game::entity::*;
use source_sim::game::movement::{MoveState, OBS_MODE_NONE};
use source_sim::game::player::PlayerStats;
use source_sim::game::rules::{GR_STATE_PREROUND, GameRules, LIFE_ALIVE, LIFE_DEAD, RulesPlayer};
use source_sim::game::weapon::{SLOT_PDA2, WEAPON_SLOTS};
use source_sim::game::world::World;
use source_sim::net::snapshot::NetValue;
use source_sim::types::{NO_ENTITY, UserCmd};
use source_sim::{QAngle, Vec3};
use std::any::Any;

pub const PLAYERANIMEVENT_ATTACK_PRIMARY: i32 = 0;
pub const PLAYERANIMEVENT_ATTACK_SECONDARY: i32 = 1;
pub const PLAYERANIMEVENT_RELOAD: i32 = 3;

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct CsPlayer {
    pub name: String,
    pub is_bot: bool,
    /// `CS_PLAYER_CLASS` once on a team; there are no classes, but the shared rules count players by theirs.
    pub player_class: i32,
    pub desired_class: i32,
    pub life_state: i32,
    pub death_time: f64,
    pub respawn_at: f64,
    pub respawn_time_override: f64,
    pub observer_mode: i32,
    pub observer_target: i32,
    pub mv: MoveState,
    pub eye_angles: QAngle,
    pub spawn_yaw: f64,
    pub weapons: [Option<CsWeapon>; WEAPON_SLOTS],
    pub active_slot: i32,
    pub last_slot: i32,
    pub stats: PlayerStats,
    pub pending_cmds: Vec<UserCmd>,
    /// No command came for this tick: none runs, not even the last one again (the match host).
    #[serde(skip)]
    pub frozen: bool,
    pub last_cmd: UserCmd,
    /// `buddha`: hurt, but never below 1.
    pub buddha: bool,
    pub buttons: u32,
    pub last_damage_time: f64,
    pub anim_event: i32,
    pub anim_event_seq: i32,
    pub last_spawn_point: i32,
    pub lerp_ticks: f64,
    pub latency: f64,

    pub money: f64,
    /// The start money comes once, with the first side joined.
    start_money_given: bool,
    pub armor: f64,
    pub helmet: bool,
    pub defuser: bool,
    /// The penalty, 0 to `SV_STAMINAMAX`.
    pub stamina: f64,
    /// The stamina's share of a jump, as the command found it.
    jump_scale: f64,
    /// Tagging: 1 is full speed.
    pub velocity_modifier: f64,
    pub aim_punch: AimPunch,
    /// When the flash struck, how long it lasts, and how white it is (0 to 255).
    pub flash_at: f64,
    pub flash_duration: f64,
    pub flash_alpha: f64,
    /// Spawn protection, until this curtime.
    pub immune_until: f64,
    /// The last command's test, for the HUD.
    pub in_buy_zone_now: bool,
    /// Damage taken in this life by attacker, in the order they came.
    pub damage_from: Vec<(i32, f64)>,
    /// What the bots hear.
    pub last_noise_at: f64,
    pub noise_range: f64,
    /// What the record needs of the world, as it was at the last capture (`world::refresh_records`).
    #[serde(skip)]
    pub(crate) net: NetExtras,
}

#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct NetExtras {
    pub defusing: bool,
    pub spawn_protected: bool,
}

impl CsPlayer {
    pub fn new(name: &str, is_bot: bool) -> Self {
        Self {
            name: name.to_string(),
            is_bot,
            player_class: 0,
            desired_class: 0,
            life_state: LIFE_DEAD,
            death_time: -1000.0,
            respawn_at: 0.0,
            respawn_time_override: -1.0,
            observer_mode: OBS_MODE_NONE,
            observer_target: NO_ENTITY,
            mv: MoveState::default(),
            eye_angles: Vec3::ZERO,
            spawn_yaw: 0.0,
            weapons: Default::default(),
            active_slot: -1,
            last_slot: -1,
            stats: PlayerStats::default(),
            pending_cmds: Vec::new(),
            frozen: false,
            last_cmd: UserCmd::default(),
            buddha: false,
            buttons: 0,
            last_damage_time: -1000.0,
            anim_event: 0,
            anim_event_seq: 0,
            last_spawn_point: NO_ENTITY,
            lerp_ticks: 0.0,
            latency: 0.0,
            money: 0.0,
            start_money_given: false,
            armor: 0.0,
            helmet: false,
            defuser: false,
            stamina: 0.0,
            jump_scale: 1.0,
            velocity_modifier: 1.0,
            aim_punch: AimPunch::default(),
            flash_at: -1000.0,
            flash_duration: 0.0,
            flash_alpha: 0.0,
            immune_until: 0.0,
            in_buy_zone_now: false,
            damage_from: Vec::new(),
            last_noise_at: -1000.0,
            noise_range: 0.0,
            net: NetExtras::default(),
        }
    }

    pub fn active_weapon(&self) -> Option<&CsWeapon> {
        self.weapons.get(usize::try_from(self.active_slot).ok()?)?.as_ref()
    }

    pub fn on_ground(&self) -> bool {
        self.mv.flags & FL_ONGROUND != 0
    }

    pub fn planting(&self) -> bool {
        self.active_weapon().is_some_and(CsWeapon::planting)
    }

    pub fn has_c4(&self) -> bool {
        self.weapons[SLOT_PDA2 as usize].as_ref().is_some_and(CsWeapon::is_c4)
    }

    pub fn do_animation_event(&mut self, event: i32) {
        self.anim_event = event;
        self.anim_event_seq = (self.anim_event_seq + 1) & 255;
    }

    /// Firing ends the spawn protection.
    pub fn on_fired_weapon(&mut self) {
        self.immune_until = 0.0;
    }
}

/// The live player with this id.
pub fn cs_player(w: &World, id: i32) -> Option<&CsPlayer> {
    w.entity(id)?;
    w.class(id)
}

pub fn cs_player_mut(w: &mut World, id: i32) -> Option<&mut CsPlayer> {
    w.entity(id)?;
    w.class_mut(id)
}

pub fn eye_position(w: &World, id: i32) -> Vec3 {
    let z = cs_player(w, id).map_or(0.0, |p| p.mv.view_offset_z);
    w.entity(id).map_or(Vec3::ZERO, |e| Vec3::new(e.origin.x, e.origin.y, e.origin.z + z))
}

/// Noise the bots can hear.
pub fn make_noise(w: &mut World, id: i32, range: f64) {
    let now = w.curtime;
    if let Some(p) = cs_player_mut(w, id) {
        p.last_noise_at = now;
        p.noise_range = range;
    }
}

/// Whether this player is defusing the bomb.
pub fn defusing(w: &World, id: i32) -> bool {
    c4::live_bomb(w).is_some_and(|b| b.defuser == id)
}

/// Not in the freeze time, nor while defusing.
pub fn cannot_attack(w: &World, rules: &GameRules, id: i32) -> bool {
    rules.state == GR_STATE_PREROUND || defusing(w, id)
}

impl Class for CsPlayer {
    any_class!();

    fn init(&mut self, core: &mut EntityCore) {
        core.mins = HULL_MIN;
        core.maxs = HULL_MAX;
    }
    fn alive(&self) -> bool {
        self.life_state == LIFE_ALIVE
    }
    fn rules_player(&self, core: &EntityCore) -> Option<RulesPlayer> {
        Some(RulesPlayer {
            id: core.id,
            team: core.team,
            player_class: self.player_class,
            desired_class: self.desired_class,
            life_state: self.life_state,
            death_time: self.death_time,
            respawn_time_override: self.respawn_time_override,
        })
    }
    fn set_life_state(&mut self, life_state: i32) {
        self.life_state = life_state;
    }
    fn player_body(&mut self) -> Option<(&mut MoveState, &mut QAngle)> {
        Some((&mut self.mv, &mut self.eye_angles))
    }
    fn pushed(&mut self) {
        self.mv.game_moved = true;
    }
    fn net_schema(&self, _: &EntityCore) -> Option<u32> {
        Some(NET_CS_PLAYER)
    }
    fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        net::field(self, core, name)
    }
}

//! `sim/player.ts`: CTFPlayer and CTFPlayerShared, server side.
//!
//! A player is never taken out of its slot: the world calls the functions here with its id rather than
//! the class's methods, so the pipeline can read and write any player, itself included, at any depth.
//! `origin`, `velocity` and `base_velocity` are the entity's; `mv` gets them before movement and gives
//! them back after.
//!
//! What items do beyond attribute hooks (rage, stuns, bleeds, on-hit and on-kill effects, meters other than
//! the drink and the charge) is not written: with a stock loadout none of it is reached, except that the
//! end of a phase does not yet stun.

mod damage;
mod restore;
mod spawn;
mod think;

pub(crate) use damage::recent_damager;
pub use damage::{commit_suicide, die, eye_position, ignite, on_take_damage};
pub use restore::{Record, restore};
pub use spawn::{regenerate, request_class, request_team, spawn_player};
pub(crate) use think::{compute_max_speed, max_buffed_health};
pub use think::{run_command, server_think, take_health};

use super::conditions::{Conditions, tf_cond};
use super::entity::*;
use super::items::attributes::{AttributeSet, hook_int};
pub use super::items::effects::UnlockState;
use super::movement::{self as class_speeds, MoveState};
use super::rules::{GameRules, LIFE_ALIVE, LIFE_DEAD, RulesPlayer};
use super::v::js;
use super::weapon::{self, TF_AMMO_COUNT, WEAPON_SLOTS, Weapon};
use super::weapons::spy::{CritTracker, SpyState};
use super::world::World;
use crate::constants::*;
use crate::net::schema::NET_PLAYER;
use crate::net::snapshot::NetValue;
use crate::types::{NO_ENTITY, UserCmd};
use crate::{QAngle, Vec3};
use std::any::Any;
use std::collections::{HashMap, HashSet};

pub const TF_REGEN_TIME: f64 = 1.0;
pub const TF_REGEN_AMOUNT: f64 = 3.0;
pub const TF_BURNING_FREQUENCY: f64 = 0.5;
pub const TF_BURNING_FLAME_LIFE: f64 = 10.0;
pub const TF_BURNING_FLAME_LIFE_PYRO: f64 = 0.25;
pub const TF_BURNING_DMG: f64 = 4.0;
pub const TF_AFTERBURN_MAX_DURATION: f64 = 10.0;
pub const TF_MAX_HEALTH_BOOST: f64 = 1.5;
pub const TF_BOOST_DRAIN_TIME: f64 = 15.0;
pub const TF_KILLS_DOMINATION: u32 = 4;
pub const TF_TIME_ASSIST_KILL: f64 = 3.0;
pub const TF_TIME_SUICIDE_KILL_CREDIT: f64 = 10.0;
pub const TF_DEATH_ANIMATION_TIME: f64 = 2.0;
/// TF_REGENERATE_NEXT_USE_TIME, between two uses of a resupply cabinet.
pub const TF_REGENERATE_NEXT_USE_TIME: f64 = 3.0;
pub const MAX_CMDS_PER_TICK: usize = 8;

pub const PLAYERANIMEVENT_JUMP: i32 = 6;
pub const PLAYERANIMEVENT_DIE: i32 = 8;
pub const PLAYERANIMEVENT_SPAWN: i32 = 17;

pub const TF_DEATH_DOMINATION: u32 = 0x0001;
pub const TF_DEATH_ASSISTER_DOMINATION: u32 = 0x0002;
pub const TF_DEATH_REVENGE: u32 = 0x0004;
pub const TF_DEATH_ASSISTER_REVENGE: u32 = 0x0008;

#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct PlayerStats {
    pub kills: f64,
    pub deaths: f64,
    pub assists: f64,
    pub dominations: f64,
    pub revenges: f64,
    pub captures: f64,
    pub defenses: f64,
    pub destructions: f64,
    pub healing: f64,
    pub damage: f64,
    pub invulns: f64,
    pub teleports: f64,
    pub backstabs: f64,
    pub headshots: f64,
    pub suicides: f64,
    pub bonus_points: f64,
    pub flag_returns: f64,
}

/// SDK: CalcPlayerScore.
pub fn calc_player_score(s: &PlayerStats) -> f64 {
    s.kills
        + s.captures * 2.0
        + s.flag_returns * 4.0
        + s.defenses
        + s.destructions
        + (s.headshots / 2.0).trunc()
        + s.backstabs
        + (s.healing / 600.0).trunc()
        + (s.assists / 2.0).trunc()
        + (s.teleports / 2.0).trunc()
        + s.invulns
        + s.revenges
        + (s.bonus_points / 10.0).trunc()
}

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct Healer {
    pub id: i32,
    /// HP per second.
    pub rate: f64,
    /// Overheal ceiling as a multiple of max health.
    pub overheal_mult: f64,
    pub dispenser: bool,
    pub accum: f64,
}

#[derive(Debug, serde::Serialize, serde::Deserialize)]
pub struct Player {
    pub name: String,
    pub is_bot: bool,
    pub player_class: i32,
    pub desired_class: i32,
    pub life_state: i32,
    pub death_time: f64,
    pub respawn_at: f64,
    pub cap_area: i32,
    pub observer_mode: i32,
    pub observer_target: i32,
    pub mv: MoveState,
    pub eye_angles: QAngle,
    pub spawn_yaw: f64,
    pub ammo: [i32; TF_AMMO_COUNT],
    pub max_ammo: [i32; TF_AMMO_COUNT],
    pub weapons: [Option<Weapon>; WEAPON_SLOTS],
    pub active_slot: i32,
    pub last_slot: i32,
    pub worn_attributes: Vec<AttributeSet>,
    /// The loadout chosen for each class.
    pub loadouts: std::collections::BTreeMap<i32, crate::game::items::schema::Loadout>,
    /// Classes whose loadout was chosen since their items were last given.
    pub loadout_dirty: std::collections::BTreeSet<i32>,
    pub unlock: UnlockState,
    pub items: String,
    pub cond: Conditions,
    pub stats: PlayerStats,
    pub killed_by_unanswered: HashMap<i32, u32>,
    pub dominating: HashSet<i32>,
    pub pending_cmds: Vec<UserCmd>,
    /// The match host has nothing of this player's to run this tick: its commands are not run, not even a repeat.
    pub frozen: bool,
    pub last_cmd: UserCmd,
    pub auto_reload: bool,
    pub buddha: bool,
    pub buttons: u32,
    pub last_damage_time: f64,
    pub(super) last_regen_at: f64,
    pub(super) accumulated_regen: f64,
    pub(super) heal_fraction: f64,
    pub next_regen_time: f64,
    /// Touching func_respawnroom volumes of any team.
    pub respawn_touch_count: i32,
    pub own_respawn_room_count: i32,
    pub afterburn_duration: f64,
    pub(super) flame_burn_time: f64,
    pub burn_attacker: i32,
    pub burn_weapon_id: i32,
    /// The weapon whose afterburn this is, by its owner and defindex.
    pub burn_weapon: Option<(i32, i32)>,
    pub healers: Vec<Healer>,
    pub heal_target: i32,
    pub blast_jump_state: u32,
    pub taken_blast_damage: bool,
    /// (attacker, time), most recent first.
    pub(super) damagers: Vec<(i32, f64)>,
    pub pending_assist: i32,
    pub disguise_team: i32,
    pub disguise_class: i32,
    pub disguise_target: i32,
    pub cloak_meter: f64,
    pub meters: [f64; 4],
    pub carried_flag: i32,
    pub anim_event: i32,
    pub anim_event_seq: i32,
    pub respawn_time_override: f64,
    pub last_spawn_point: i32,
    pub lerp_ticks: f64,
    pub latency: f64,
    /// Charge-turn memory (`unlock.chargeYaw`).
    pub(super) charge_yaw: f64,
    /// The damage-fed crit multiplier.
    pub crit: CritTracker,
    pub spy: SpyState,
}

impl Player {
    /// A new loadout for a class (the caller has validated it): put on at the next respawn or resupply.
    pub fn set_class_loadout(&mut self, class: i32, loadout: Option<crate::game::items::schema::Loadout>) {
        if class <= 0 || class >= TF_CLASS_COUNT {
            return;
        }
        match loadout {
            Some(l) => self.loadouts.insert(class, l),
            None => self.loadouts.remove(&class),
        };
        self.loadout_dirty.insert(class);
    }

    pub fn loadout_pending(&self) -> bool {
        self.loadout_dirty.contains(&self.player_class)
    }

    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_string(),
            is_bot: false,
            player_class: 0,
            desired_class: 0,
            life_state: LIFE_DEAD,
            death_time: -1000.0,
            respawn_at: 0.0,
            cap_area: -1,
            observer_mode: super::movement::OBS_MODE_NONE,
            observer_target: NO_ENTITY,
            mv: MoveState::default(),
            eye_angles: Vec3::ZERO,
            spawn_yaw: 0.0,
            ammo: [0; TF_AMMO_COUNT],
            max_ammo: [0; TF_AMMO_COUNT],
            weapons: Default::default(),
            active_slot: -1,
            last_slot: -1,
            worn_attributes: Vec::new(),
            loadouts: Default::default(),
            loadout_dirty: Default::default(),
            unlock: UnlockState::default(),
            items: String::new(),
            cond: Conditions::default(),
            stats: PlayerStats::default(),
            killed_by_unanswered: HashMap::new(),
            dominating: HashSet::new(),
            pending_cmds: Vec::new(),
            frozen: false,
            last_cmd: UserCmd::default(),
            auto_reload: true,
            buddha: false,
            buttons: 0,
            last_damage_time: -1000.0,
            last_regen_at: 0.0,
            accumulated_regen: 0.0,
            heal_fraction: 0.0,
            next_regen_time: 0.0,
            respawn_touch_count: 0,
            own_respawn_room_count: 0,
            afterburn_duration: 0.0,
            flame_burn_time: 0.0,
            burn_attacker: NO_ENTITY,
            burn_weapon_id: 0,
            burn_weapon: None,
            healers: Vec::new(),
            heal_target: NO_ENTITY,
            blast_jump_state: 0,
            taken_blast_damage: false,
            damagers: Vec::new(),
            pending_assist: NO_ENTITY,
            disguise_team: 0,
            disguise_class: 0,
            disguise_target: 0,
            cloak_meter: 100.0,
            meters: [0.0; 4],
            carried_flag: NO_ENTITY,
            anim_event: 0,
            anim_event_seq: 0,
            respawn_time_override: -1.0,
            last_spawn_point: NO_ENTITY,
            lerp_ticks: 0.0,
            latency: 0.0,
            charge_yaw: 0.0,
            crit: Default::default(),
            spy: Default::default(),
        }
    }

    /// The sound its weapon goes on making; empty for none.
    pub fn weapon_loop(&self) -> &str {
        let weapon = self.active_weapon().filter(|_| self.life_state == LIFE_ALIVE);
        weapon.map_or("", |x| super::weapons::loop_sound(x, &self.ammo))
    }

    pub fn active_weapon(&self) -> Option<&Weapon> {
        usize::try_from(self.active_slot).ok().and_then(|s| self.weapons.get(s)?.as_ref())
    }

    /// CALL_ATTRIB_HOOK on the player: every provider.
    pub fn hook_player(&self, class: &str, mut value: f64) -> f64 {
        for worn in &self.worn_attributes {
            value = worn.apply(class, value);
        }
        for (i, w) in self.weapons.iter().enumerate() {
            let Some(w) = w else { continue };
            if w.attributes.is_empty() || (w.provide_on_active && i as i32 != self.active_slot) {
                continue;
            }
            value = w.attributes.apply(class, value);
        }
        value
    }

    /// CALL_ATTRIB_HOOK inside a weapon: its own attributes, then (`worn`) what its owner wears.
    pub fn hook_weapon(&self, weapon: &Weapon, worn: bool, class: &str, mut value: f64) -> f64 {
        value = weapon.attributes.apply(class, value);
        if worn {
            for a in &self.worn_attributes {
                value = a.apply(class, value);
            }
        }
        value
    }

    /// `hook_weapon` for a weapon that is only remembered: its attributes, then what is worn.
    pub fn hook_attributes(&self, weapon: &AttributeSet, class: &str, value: f64) -> f64 {
        self.worn_attributes.iter().fold(weapon.apply(class, value), |v, a| a.apply(class, v))
    }

    pub fn do_animation_event(&mut self, event: i32) {
        self.anim_event = event;
        self.anim_event_seq = (self.anim_event_seq + 1) & 255;
    }

    pub fn set_blast_jump_state(&mut self, state: u32) {
        self.blast_jump_state |= state;
        self.cond.add(tf_cond::BLASTJUMPING, super::conditions::PERMANENT_CONDITION, NO_ENTITY);
    }

    pub fn clear_blast_jump_state(&mut self) {
        self.blast_jump_state = 0;
        self.cond.remove(tf_cond::BLASTJUMPING);
    }

    /// InAirDueToExplosion.
    pub fn in_air_due_to_explosion(&self) -> bool {
        self.mv.flags & FL_ONGROUND == 0 && self.mv.water_level == 0 && self.blast_jump_state != 0
    }

    pub fn extinguish(&mut self) {
        if !self.cond.has(tf_cond::BURNING) {
            return;
        }
        self.cond.remove(tf_cond::BURNING);
        self.afterburn_duration = 0.0;
        self.burn_attacker = NO_ENTITY;
    }

    pub fn add_healer(&mut self, id: i32, rate: f64, overheal_mult: f64, dispenser: bool) {
        if let Some(h) = self.healers.iter_mut().find(|h| h.id == id) {
            h.rate = rate;
            h.overheal_mult = overheal_mult;
            return;
        }
        self.healers.push(Healer { id, rate, overheal_mult, dispenser, accum: 0.0 });
        self.cond.add(tf_cond::HEALTH_BUFF, super::conditions::PERMANENT_CONDITION, id);
    }

    pub fn remove_healer(&mut self, id: i32) {
        if let Some(i) = self.healers.iter().position(|h| h.id == id) {
            self.healers.remove(i);
        }
        if self.healers.is_empty() {
            self.cond.remove(tf_cond::HEALTH_BUFF);
        }
    }

    pub fn give_ammo(&mut self, count: f64, kind: usize) -> i32 {
        if kind == 0 || kind >= TF_AMMO_COUNT {
            return 0;
        }
        let room = self.max_ammo[kind] - self.ammo[kind];
        let add = js::to_int32(js::max(0.0, js::min(f64::from(room), count.ceil())));
        self.ammo[kind] += add;
        add
    }

    pub fn update_max_ammo(&mut self) {
        let mut m = weapon::class_max_ammo(self.player_class);
        for (i, class) in [(1, "mult_maxammo_primary"), (2, "mult_maxammo_secondary"), (3, "mult_maxammo_metal")] {
            m[i] = js::to_int32(hook_int(self.hook_player(class, f64::from(m[i]))));
        }
        self.max_ammo = m;
    }

    pub fn refill_ammo(&mut self) {
        self.update_max_ammo();
        self.ammo = self.max_ammo;
    }

    pub fn compute_max_health(&self) -> f64 {
        hook_int(self.hook_player("add_maxhealth", class_speeds::class_max_health(self.player_class)))
            + crate::game::items::effects::unlock_max_health_bonus(self)
    }

    /// The `uber` of the net record: the medigun's charge, once there is one.
    fn net_field_of(&self, core: &EntityCore, name: &str) -> NetValue {
        let n = NetValue::Num;
        let b = NetValue::Bool;
        let v = |v: Vec3, axis: &str| match axis {
            "x" => NetValue::Num(v.x),
            "y" => NetValue::Num(v.y),
            _ => NetValue::Num(v.z),
        };
        if let Some(rest) = name.strip_prefix("mv_") {
            let m = &self.mv;
            if let Some((field, axis)) = rest.split_once('_') {
                return match field {
                    "baseVelocity" => v(core.base_velocity, axis),
                    "punchAngle" => v(m.punch_angle, axis),
                    "punchAngleVel" => v(m.punch_angle_vel, axis),
                    "waterJumpVel" => v(m.water_jump_vel, axis),
                    _ => n(0.0),
                };
            }
            return match rest {
                "moveType" => n(f64::from(m.move_type)),
                "observerMode" => n(f64::from(m.observer_mode)),
                "dead" => b(m.dead),
                "viewOffsetZ" => n(m.view_offset_z),
                "flags" => n(f64::from(m.flags)),
                "groundEntity" => n(f64::from(m.ground_entity)),
                "fallVelocity" => n(m.fall_velocity),
                "gravity" => n(m.gravity),
                "surfaceFriction" => n(m.surface_friction),
                "surfaceName" => NetValue::Str(m.surface_name.as_deref().unwrap_or("").into()),
                "maxSpeed" => n(m.max_speed),
                "oldButtons" => n(f64::from(m.old_buttons)),
                "oldForwardMove" => n(m.old_forward_move),
                "ducked" => b(m.ducked),
                "ducking" => b(m.ducking),
                "duckTime" => n(m.duck_time),
                "duckTimer" => n(m.duck_timer),
                "airDucked" => n(f64::from(m.air_ducked)),
                "airDash" => n(f64::from(m.air_dash)),
                "jumping" => b(m.jumping),
                "scoutHype" => n(m.scout_hype),
                "waterLevel" => n(f64::from(m.water_level)),
                "waterType" => n(f64::from(m.water_type)),
                "waterJumpTime" => n(m.water_jump_time),
                "swimSoundTime" => n(m.swim_sound_time),
                "stepSoundTime" => n(m.step_sound_time),
                "stepSkip" => n(f64::from(m.step_skip)),
                "stuckLast" => n(m.stuck_last as f64),
                "passingThroughEnemies" => b(m.passing_through_enemies),
                "conds" => n(f64::from(m.conds)),
                "stunAmount" => n(m.stun_amount),
                "stunForwardOnly" => b(m.stun_forward_only),
                "stunLerpTarget" => n(m.stun_lerp_target),
                "lastMovementStunChange" => n(m.last_movement_stun_change),
                "stunNeedsFadeOut" => b(m.stun_needs_fade_out),
                _ => n(0.0),
            };
        }
        match name {
            "vx" => n(core.velocity.x),
            "vy" => n(core.velocity.y),
            "vz" => n(core.velocity.z),
            "eyePitch" => n(self.eye_angles.x),
            "eyeYaw" => n(self.eye_angles.y),
            "cls" => n(f64::from(self.player_class)),
            "lifeState" => n(f64::from(self.life_state)),
            "health" => n(js::max(-999.0, js::min(32767.0, core.health))),
            "maxHealth" => n(core.max_health),
            "flags" => n(f64::from(self.mv.flags)),
            "ducked" => b(self.mv.ducked),
            "onGround" => b(self.mv.flags & FL_ONGROUND != 0),
            "cond0" => n(f64::from(self.cond.bits[0])),
            "cond1" => n(f64::from(self.cond.bits[1])),
            "cond2" => n(f64::from(self.cond.bits[2])),
            "cond3" => n(f64::from(self.cond.bits[3])),
            "cond4" => n(f64::from(self.cond.bits[4])),
            "activeWeapon" => n(self.active_weapon().map_or(-1.0, |w| f64::from(w.stats.defindex))),
            "activeSlot" => n(f64::from(self.active_slot)),
            "weaponLoop" => NetValue::Str(self.weapon_loop().into()),
            "animEvent" => n(f64::from(self.anim_event)),
            "animEventSeq" => n(f64::from(self.anim_event_seq)),
            "disguiseTeam" => n(f64::from(self.disguise_team)),
            "disguiseClass" => n(f64::from(self.disguise_class)),
            "disguiseTarget" => n(f64::from(self.disguise_target)),
            "cloak" => n(self.cloak_meter),
            "carriedFlag" => n(f64::from(self.carried_flag)),
            "observerMode" => n(f64::from(self.observer_mode)),
            "observerTarget" => n(f64::from(self.observer_target)),
            "uber" => n(self
                .weapons
                .iter()
                .flatten()
                .rfind(|x| x.kind == super::weapons::Kind::Medigun)
                .map_or(0.0, |x| (x.tf.charge_level * 100.0 + 1e-6).floor())),
            "healTarget" => n(f64::from(self.heal_target)),
            "items" => NetValue::Str(self.items.as_str().into()),
            "ammo1" => n(f64::from(self.ammo[1])),
            "ammo2" => n(f64::from(self.ammo[2])),
            "ammo3" => n(f64::from(self.ammo[3])),
            "ammo4" => n(f64::from(self.ammo[4])),
            "ammo5" => n(f64::from(self.ammo[5])),
            "ammo6" => n(f64::from(self.ammo[6])),
            "lastSlot" => n(f64::from(self.last_slot)),
            "respawnAt" => n(self.respawn_at),
            "desiredClass" => n(f64::from(self.desired_class)),
            "nextRegenAt" => n(self.next_regen_time),
            "meter0" => n(self.meters[0]),
            "meter1" => n(self.meters[1]),
            "meter2" => n(self.meters[2]),
            "meter3" => n(self.meters[3]),
            "blastJump" => n(f64::from(self.blast_jump_state)),
            "capArea" => n(f64::from(self.cap_area)),
            "unlockState" => n(f64::from(self.unlock.pack())),
            "loadoutPending" => b(self.loadout_pending()),
            "inSpawnRoom" => b(self.own_respawn_room_count > 0),
            _ => base_net_field(core, name),
        }
    }
}

impl Class for Player {
    fn as_any(&self) -> &dyn Any {
        self
    }
    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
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
    fn net_schema(&self, _core: &EntityCore) -> Option<u32> {
        Some(NET_PLAYER)
    }
    fn net_field(&self, core: &EntityCore, name: &str) -> NetValue {
        self.net_field_of(core, name)
    }
    // Teammates pass through each other and through team rockets.
    fn should_collide(&self, group: i32, mask: u32) -> bool {
        let _ = (group, mask);
        true
    }
}

/// CTFPlayer::ShouldCollide, which needs the team.
pub fn should_collide(team: i32, group: i32, mask: u32) -> bool {
    if group == collision_group::PLAYER_MOVEMENT || group == collision_group::TF_ROCKETS {
        if team == TF_TEAM_RED && mask & CONTENTS_REDTEAM == 0 {
            return false;
        }
        if team == TF_TEAM_BLUE && mask & CONTENTS_BLUETEAM == 0 {
            return false;
        }
    }
    true
}

/// Can't attack: humiliated losers, taunting, phased.
pub fn cannot_attack(w: &World, rules: &GameRules, id: i32) -> bool {
    let (Some(p), Some(e)) = (w.tf_player(id), w.entity(id)) else { return true };
    p.cond.has(tf_cond::TAUNTING)
        || p.cond.has(tf_cond::PHASE)
        || p.unlock.feign_death_ready
        || rules.is_humiliated(e.team)
}

/// SDK: Weapon_Switch.
pub fn switch_to_slot(w: &mut World, rules: &mut GameRules, id: i32, slot: i32) -> bool {
    let Ok(s) = usize::try_from(slot) else { return false };
    let Some(p) = w.tf_player(id) else { return false };
    if s >= WEAPON_SLOTS || slot == p.active_slot {
        return false;
    }
    let ready = p.weapons[s].as_ref().is_some_and(|x| match x.kind {
        super::weapons::Kind::Builder => super::weapons::builder::can_deploy(w, id, x),
        _ => x.can_deploy() && super::weapons::unlock::can_deploy(p, s),
    });
    if !ready {
        return false;
    }
    let Some(p) = w.tf_player_mut(id) else { return false };
    if let Ok(cur) = usize::try_from(p.active_slot)
        && p.weapons[cur].is_some()
    {
        if p.cond.has(tf_cond::CANNOT_SWITCH_FROM_MELEE) || !super::weapons::can_holster(w, id, cur) {
            return false;
        }
        super::weapons::holster(w, rules, id, cur);
    }
    let Some(p) = w.tf_player_mut(id) else { return false };
    p.last_slot = p.active_slot;
    p.active_slot = slot;
    super::weapons::deploy(w, rules, id, s);
    let Some(p) = w.tf_player(id) else { return true };
    if p.weapons.iter().flatten().any(|x| x.provide_on_active) {
        let max = p.compute_max_health();
        if let Some(e) = w.entity_mut(id) {
            e.max_health = max;
        }
    }
    true
}

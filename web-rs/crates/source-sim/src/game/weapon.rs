//! `sim/weapon-api.ts`, `sim/loadout.ts`: the weapon base (CTFWeaponBase over CBaseCombatWeapon) and the
//! stock weapons' numbers. Every weapon is still the TypeScript's `StubWeapon`: it keeps the item's identity
//! and timers and fires a plain bullet. The real weapons are not written.
//!
//! A weapon lives in its owner's slot and the frame functions take (world, rules, owner, slot), so nothing
//! is ever taken out while code that might look for it runs.

use super::data::{self, STOCK_WEAPONS};
use super::hitscan::{FireBullets, fire_bullets};
use super::items::attributes::AttributeSet;
use super::player::{self, Player};
use super::rules::GameRules;
use super::v::js;
use super::weapons::{self, Kind};
use super::world::World;
use crate::Vec3;
use crate::constants::*;
use crate::net::snapshot::NetValue;
use crate::types::{NO_ENTITY, UserCmd};

pub const SLOT_PRIMARY: i32 = 0;
pub const SLOT_SECONDARY: i32 = 1;
pub const SLOT_MELEE: i32 = 2;
pub const SLOT_PDA: i32 = 3;
pub const SLOT_PDA2: i32 = 4;
pub const SLOT_BUILDING: i32 = 5;
pub const WEAPON_SLOTS: usize = 6;

pub const TF_AMMO_DUMMY: usize = 0;
pub const TF_AMMO_PRIMARY: usize = 1;
pub const TF_AMMO_SECONDARY: usize = 2;
pub const TF_AMMO_METAL: usize = 3;
pub const TF_AMMO_GRENADES1: usize = 4;
pub const TF_AMMO_COUNT: usize = 7;

pub const TF_RELOAD_START: i32 = 0;
pub const TF_RELOADING: i32 = 1;
pub const TF_RELOADING_CONTINUE: i32 = 2;
pub const TF_RELOAD_FINISH: i32 = 3;

pub const TF_WEAPON_SWITCH_TIME: f64 = 0.5;

/// What a weapon is built from.
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct WeaponStats {
    pub classname: String,
    pub defindex: i32,
    pub slot: i32,
    pub weapon_id: i32,
    pub ammo_type: usize,
    /// −1 for clipless weapons.
    pub max_clip: f64,
    pub ammo_per_shot: f64,
    pub damage: f64,
    pub bullets_per_shot: f64,
    pub spread: f64,
    pub range: f64,
    pub fire_delay: f64,
    pub time_idle: f64,
    pub reload_time: f64,
    pub reload_start_time: f64,
    pub reloads_singly: bool,
    pub damage_type: u32,
    pub kill_icon: String,
    pub world_model: String,
    pub view_model: String,
    pub deploy_time_mult: f64,
    pub speed_mod: f64,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Weapon {
    pub stats: WeaponStats,
    pub clip: f64,
    pub next_primary_attack: f64,
    pub next_secondary_attack: f64,
    pub time_weapon_idle: f64,
    pub last_fire_time: f64,
    pub deployed_at: f64,
    pub reload_mode: i32,
    pub in_reload: bool,
    pub crit_shots: f64,
    pub(crate) in_attack: bool,
    pub(crate) in_attack2: bool,
    pub attributes: AttributeSet,
    pub provide_on_active: bool,
    /// Which real weapon it is.
    pub kind: Kind,
    /// What the real weapons keep beyond the base.
    pub tf: TfState,
}

/// A sound category's name (an alias, so that serde does not take it to be borrowed from the checkpoint).
pub type Category = &'static str;

/// CTFWeaponBase's state, and each kind's own.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct TfState {
    pub vm_activity: i32,
    pub vm_activity_seq: i32,
    /// Before it only the busy frame runs.
    pub next_attack: f64,
    pub reload_prior_next_fire: f64,
    pub reload_start_clip: f64,
    pub weapon_mode: i32,
    pub current_attack_is_crit: bool,
    pub current_crit_is_random: bool,
    pub crit_bucket: f64,
    pub crit_checks: f64,
    pub crit_requests: f64,
    pub crit_time: f64,
    pub last_crit_check_time: f64,
    pub last_crit_check_tick: i64,
    pub fire_on_empty: bool,
    pub next_empty_sound_time: f64,
    pub effect_bar_regen_time: f64,
    // Melee.
    pub smack_time: f64,
    pub connected: bool,
    pub mini_crit: bool,
    pub broken: bool,
    pub ready_to_backstab: bool,
    pub backstab_victim: i32,
    // The revolver.
    pub last_accuracy_check: f64,
    pub accurate_shot: bool,
    // The Stickybomb Launcher.
    pub charge_begin_time: f64,
    /// Entity ids, oldest first.
    pub pipebombs: Vec<i32>,
    pub pipebomb_count: f64,
    pub last_deny_sound_time: f64,
    pub wants_to_shoot: bool,
    // The minigun.
    pub weapon_state: i32,
    pub started_firing_at: f64,
    pub started_wind_up_at: f64,
    pub crit_shot: bool,
    /// add_onhit_addammo: metal a hit gave, paid after the shot.
    pub ammo_to_add: f64,
    // The unlocks: a jar's throw, a meal's bites, a banner's horn.
    pub toss_time: f64,
    pub taunt_attack_time: f64,
    pub taunt_remove_time: f64,
    pub horn_time: f64,
    pub raise_time: f64,
    /// The Huntsman lowered, waiting for both buttons up; its arrow lit.
    pub no_fire: bool,
    pub arrow_alight: bool,
    /// The Cow Mangler's shot is the charged one.
    pub charged_shot: bool,
    /// When the Manmelter last put somebody out.
    pub last_extinguish_time: f64,
    /// The Loose Cannon's lit fuse, and whom its balls pushed (victim, until when).
    pub detonate_time: f64,
    pub donks: Vec<(i32, f64)>,
    /// The Dragon's Fury's pressure, 0 to 100, and how fast it comes back.
    pub pressure: f64,
    pub recharge_scale: f64,
    /// The Wrangler: when its dot comes, and whether it is out.
    pub dot_time: f64,
    pub deployed: bool,
    /// The lunch box last thrown.
    pub thrown_kit: i32,
    /// The category of the sound last asked for.
    #[serde(with = "crate::game::checkpoint::category")]
    pub sound_cur: Category,
    // The Sniper Rifle.
    pub charged_damage: f64,
    pub unzoom_time: f64,
    pub rezoom_time: f64,
    pub rezoom_after_shot: bool,
    pub zoomed_at: f64,
    /// Its laser dot's entity id.
    pub dot: Option<i32>,
    // The Medi Gun.
    pub heal_target: i32,
    pub charge_level: f64,
    pub charge_release: bool,
    pub release_started_at: f64,
    pub healing: bool,
    pub holstered: bool,
    pub next_target_check_time: f64,
    pub ready_notified: bool,
    pub found_target: bool,
    /// Patients let go during a charge, and when.
    pub detached: [(i32, f64); 8],
    /// The watch's: the owner's health at its last think.
    pub prev_health: f64,
    // The Flame Thrower.
    pub start_firing_time: f64,
    pub min_burst_time: f64,
    pub next_attack_anim: f64,
    pub ammo_remainder: f64,
    pub crit_fire: bool,
    pub fired_both: bool,
    pub fired_secondary: bool,
    pub secondary_anim_time: f64,
    pub reset_burst_effect: f64,
    pub flame_manager: Option<i32>,
    // The builder and the PDAs.
    pub object_type: i32,
    pub object_mode: i32,
    pub build_state: i32,
    pub object_being_built: i32,
    pub next_deny_sound: f64,
    pub last_buttons: u32,
    pub sapper_mode: bool,
}

impl Default for TfState {
    fn default() -> Self {
        Self {
            vm_activity: 0,
            vm_activity_seq: 0,
            next_attack: 0.0,
            reload_prior_next_fire: 0.0,
            reload_start_clip: 0.0,
            weapon_mode: 0,
            current_attack_is_crit: false,
            current_crit_is_random: false,
            crit_bucket: data::crit::bucket::INITIAL,
            crit_checks: 1.0,
            crit_requests: 0.0,
            crit_time: 0.0,
            last_crit_check_time: 0.0,
            last_crit_check_tick: -1,
            fire_on_empty: false,
            next_empty_sound_time: 0.0,
            effect_bar_regen_time: 0.0,
            smack_time: -1.0,
            connected: false,
            mini_crit: false,
            broken: false,
            ready_to_backstab: false,
            backstab_victim: 0,
            last_accuracy_check: 0.0,
            accurate_shot: false,
            charge_begin_time: 0.0,
            pipebombs: Vec::new(),
            pipebomb_count: 0.0,
            last_deny_sound_time: 0.0,
            wants_to_shoot: false,
            weapon_state: 0,
            started_firing_at: -1.0,
            started_wind_up_at: -1.0,
            crit_shot: false,
            ammo_to_add: 0.0,
            toss_time: 0.0,
            taunt_attack_time: 0.0,
            taunt_remove_time: 0.0,
            horn_time: 0.0,
            raise_time: 0.0,
            no_fire: false,
            arrow_alight: false,
            charged_shot: false,
            last_extinguish_time: 0.0,
            detonate_time: 0.0,
            donks: Vec::new(),
            pressure: 100.0,
            recharge_scale: 1.0,
            dot_time: 0.0,
            deployed: false,
            thrown_kit: NO_ENTITY,
            sound_cur: "",
            charged_damage: 0.0,
            unzoom_time: -1.0,
            rezoom_time: -1.0,
            rezoom_after_shot: false,
            zoomed_at: 0.0,
            dot: None,
            heal_target: NO_ENTITY,
            charge_level: 0.0,
            charge_release: false,
            release_started_at: 0.0,
            healing: false,
            holstered: true,
            next_target_check_time: 0.0,
            ready_notified: false,
            found_target: false,
            detached: [(NO_ENTITY, 0.0); 8],
            prev_health: 0.0,
            start_firing_time: 0.0,
            min_burst_time: 0.0,
            next_attack_anim: 0.0,
            ammo_remainder: 0.0,
            crit_fire: false,
            fired_both: false,
            fired_secondary: false,
            secondary_anim_time: 0.0,
            reset_burst_effect: 0.0,
            flame_manager: None,
            object_type: -1,
            object_mode: 0,
            build_state: 0,
            object_being_built: NO_ENTITY,
            next_deny_sound: 0.0,
            last_buttons: 0,
            sapper_mode: false,
        }
    }
}

impl Weapon {
    pub fn new(stats: WeaponStats) -> Self {
        let mut x = Self::base(stats);
        if x.kind == Kind::Builder {
            x.tf.sapper_mode =
                x.stats.classname == "tf_weapon_sapper" || weapons::builder::is_sapper_item(x.stats.defindex);
            if x.tf.sapper_mode {
                x.tf.object_type = super::buildings::OBJ_ATTACHMENT_SAPPER;
            }
        }
        x
    }

    fn base(stats: WeaponStats) -> Self {
        Self {
            clip: stats.max_clip,
            kind: weapons::kind_of(&stats.classname),
            tf: TfState::default(),
            stats,
            next_primary_attack: 0.0,
            next_secondary_attack: 0.0,
            time_weapon_idle: 0.0,
            last_fire_time: 0.0,
            deployed_at: 0.0,
            reload_mode: TF_RELOAD_START,
            in_reload: false,
            crit_shots: 0.0,
            in_attack: false,
            in_attack2: false,
            attributes: AttributeSet::default(),
            provide_on_active: false,
        }
    }

    pub fn uses_clip(&self) -> bool {
        self.stats.max_clip >= 0.0
    }

    pub fn abort_reload(&mut self) {
        self.in_reload = false;
        self.reload_mode = TF_RELOAD_START;
    }

    pub fn refill(&mut self) {
        self.clip = self.stats.max_clip;
        self.abort_reload();
        self.next_primary_attack = 0.0;
        self.next_secondary_attack = 0.0;
    }

    pub fn on_owner_death(&mut self) {
        self.abort_reload();
    }

    pub fn can_deploy(&self) -> bool {
        self.kind != Kind::InvisWatch
    }

    fn reserve_ammo(&self, ammo: &[i32; TF_AMMO_COUNT]) -> f64 {
        if self.stats.ammo_type != TF_AMMO_DUMMY { f64::from(ammo[self.stats.ammo_type]) } else { 0.0 }
    }

    /// The NET_WEAPON record.
    pub fn net_field(&self, owner: i32, name: &str, player: &Player) -> NetValue {
        let n = NetValue::Num;
        if self.kind == Kind::Builder {
            let aux = match name {
                "aux0" => Some(self.tf.object_type),
                "aux1" => Some(self.tf.object_mode),
                "aux2" => Some(self.tf.build_state),
                "aux3" => Some(self.tf.object_being_built),
                _ => None,
            };
            if let Some(v) = aux {
                return n(f64::from(v));
            }
        }
        if !self.kind.is_base()
            && let Some(v) = self.tf_net_field(name, player)
        {
            return v;
        }
        match name {
            "defindex" => n(f64::from(self.stats.defindex)),
            "slot" => n(f64::from(self.stats.slot)),
            "owner" => n(f64::from(owner)),
            "clip" => n(self.clip),
            "nextPrimaryAttack" => n(self.next_primary_attack),
            "nextSecondaryAttack" => n(self.next_secondary_attack),
            "timeWeaponIdle" => n(self.time_weapon_idle),
            "reloadState" => n(f64::from(self.reload_mode)),
            "inReload" => NetValue::Bool(self.in_reload),
            "deployedAt" => n(self.deployed_at),
            "critShots" => n(self.crit_shots),
            "lastFireTime" => n(self.last_fire_time),
            _ => n(0.0),
        }
    }
}

impl Weapon {
    /// The record's fields a real weapon adds.
    fn tf_net_field(&self, name: &str, player: &Player) -> Option<NetValue> {
        let spy = &player.spy;
        let pair = |team: i32, class: i32| f64::from(team * 16 + class);
        let s = &self.tf;
        let flag = |b: bool| f64::from(u8::from(b));
        if name == "aux4" {
            return match self.kind {
                Kind::Sniper => Some(NetValue::Num(s.zoomed_at)),
                Kind::Medigun => Some(NetValue::Num(s.release_started_at)),
                Kind::InvisWatch => Some(NetValue::Num(s.prev_health)),
                Kind::Flamethrower | Kind::DragonsFury => Some(NetValue::Num(s.next_attack_anim)),
                Kind::DisguiseKit => Some(NetValue::Num(f64::from(spy.desired_disguise_target))),
                _ => None,
            };
        }
        match (self.kind, name) {
            (Kind::Bow, "aux0") => return Some(NetValue::Num(s.charge_begin_time)),
            (Kind::Bow, "aux1") => {
                let f = flag(s.no_fire) + 2.0 * flag(s.wants_to_shoot) + 4.0 * flag(s.arrow_alight);
                return Some(NetValue::Num(f));
            }
            (Kind::ParticleCannon | Kind::Manmelter, "aux0") => return Some(NetValue::Num(s.charge_begin_time)),
            (Kind::ParticleCannon, "aux1") => return Some(NetValue::Num(flag(s.charged_shot))),
            (Kind::Manmelter, "aux1") => return Some(NetValue::Num(s.last_extinguish_time)),
            (Kind::Cannon, "aux0") => return Some(NetValue::Num(s.detonate_time)),
            (Kind::Wrangler, "aux0") => return Some(NetValue::Num(s.dot_time)),
            (Kind::Wrangler, "aux1") => return Some(NetValue::Num(flag(s.deployed))),
            (Kind::Jar, "aux0") => return Some(NetValue::Num(s.toss_time)),
            (Kind::Flare, "aux0") => return Some(NetValue::Num(s.charge_begin_time)),
            (Kind::Lunchbox, "aux0") => return Some(NetValue::Num(s.taunt_attack_time)),
            (Kind::Lunchbox, "aux1") => return Some(NetValue::Num(s.taunt_remove_time)),
            (Kind::Lunchbox, "aux2") => return Some(NetValue::Num(flag(s.broken))),
            (Kind::Buff | Kind::Parachute, "aux2") => return Some(NetValue::Num(s.horn_time)),
            (Kind::Buff | Kind::Parachute, "aux3") => return Some(NetValue::Num(s.raise_time)),
            _ => {}
        }
        if name == "aux5" && self.kind == Kind::DisguiseKit {
            return Some(NetValue::Num(pair(spy.last_disguise_team, spy.last_disguise_class)));
        }
        if self.kind == Kind::DragonsFury {
            match name {
                "aux1" => return Some(NetValue::Num(s.pressure)),
                "aux2" => return Some(NetValue::Num(s.recharge_scale)),
                _ => {}
            }
        }
        if matches!(self.kind, Kind::Flamethrower | Kind::DragonsFury) {
            match name {
                "aux5" => return Some(NetValue::Num(flag(s.crit_fire) + 2.0 * flag(s.fired_both))),
                "aux6" => return Some(NetValue::Num(s.secondary_anim_time)),
                "aux7" => return Some(NetValue::Num(s.reset_burst_effect)),
                _ => {}
            }
        }
        let aux: [f64; 4] = match self.kind {
            Kind::Flamethrower | Kind::DragonsFury => {
                [f64::from(s.weapon_state), s.start_firing_time, s.min_burst_time, s.ammo_remainder]
            }
            Kind::InvisWatch => [
                spy.invis_change_complete_time,
                spy.stealth_no_attack_expire,
                spy.stealth_next_change_time,
                spy.last_stealth_expose_time,
            ],
            Kind::DisguiseKit => [
                pair(spy.desired_disguise_team, spy.desired_disguise_class),
                spy.disguise_complete_time,
                spy.disguise_health,
                f64::from(spy.disguise_weapon),
            ],
            Kind::Revolver => [s.last_accuracy_check, 0.0, 0.0, 0.0],
            Kind::Minigun => [
                f64::from(s.weapon_state),
                s.started_firing_at,
                s.started_wind_up_at,
                flag(s.crit_shot) + 2.0 * flag(s.weapon_mode != 0),
            ],
            Kind::Medigun => [
                s.charge_level,
                flag(s.charge_release) + 2.0 * flag(s.healing) + 4.0 * flag(s.holstered) + 8.0 * flag(s.ready_notified),
                f64::from(s.heal_target),
                s.next_target_check_time,
            ],
            Kind::Sniper => [s.charged_damage, s.unzoom_time, s.rezoom_time, flag(s.rezoom_after_shot)],
            Kind::Sticky => [s.charge_begin_time, s.pipebomb_count, s.last_deny_sound_time, flag(s.wants_to_shoot)],
            k if k.is_melee() => {
                let flags = flag(s.current_attack_is_crit)
                    + 2.0 * flag(s.connected)
                    + 4.0 * flag(s.weapon_mode != 0)
                    + 8.0 * flag(s.mini_crit);
                let (c, d) = match k {
                    Kind::Bottle => (flag(s.broken), 0.0),
                    Kind::Knife => (flag(s.ready_to_backstab), f64::from(s.backstab_victim)),
                    _ => (0.0, 0.0),
                };
                [s.smack_time, flags, c, d]
            }
            _ => [0.0; 4],
        };
        Some(NetValue::Num(match name {
            "vmActivity" => f64::from(s.vm_activity),
            "vmActivitySeq" => f64::from(s.vm_activity_seq),
            "nextAttack" => s.next_attack,
            "reloadPriorNextFire" => s.reload_prior_next_fire,
            "critBucket" => s.crit_bucket,
            "critChecks" => s.crit_checks,
            "critRequests" => s.crit_requests,
            "critTime" => s.crit_time,
            "lastCritCheck" => s.last_crit_check_time,
            "critMult" => player.crit.crit_mult_byte,
            "effectBarRegenTime" => s.effect_bar_regen_time,
            "aux0" => aux[0],
            "aux1" => aux[1],
            "aux2" => aux[2],
            "aux3" => aux[3],
            _ => return None,
        }))
    }
}

const AMMO_NAMES: [&str; 6] = ["primary", "secondary", "metal", "grenades1", "grenades2", "grenades3"];

/// The TF_AMMO_* of a script's ammo name.
pub fn ammo_index(name: Option<&str>) -> usize {
    name.and_then(|a| AMMO_NAMES.iter().position(|n| *n == a)).map_or(TF_AMMO_DUMMY, |i| i + 1)
}

/// Reserve ammo caps by TF_AMMO_* for a class.
pub fn class_max_ammo(class_index: i32) -> [i32; TF_AMMO_COUNT] {
    let mut out = [0; TF_AMMO_COUNT];
    if let Some(c) = data::CLASS_DATA.get(&class_index) {
        for (i, name) in AMMO_NAMES.iter().enumerate() {
            out[i + 1] = c.max_ammo.get(*name).map_or(0, |&v| js::to_int32(v));
        }
    }
    out
}

/// The stock path of `weaponSpecFor`: `None` for anything but a stock weapon the class has.
pub fn stock_weapon_stats(defindex: i32, class_index: i32) -> Option<WeaponStats> {
    let name = CLASS_NAMES.get(usize::try_from(class_index).ok()?).filter(|_| class_index > 0)?;
    let item = STOCK_WEAPONS.get(&defindex)?;
    let script = data::weapon_script_for(defindex, name)?;
    let mode = &script.primary;
    let ammo_type = script
        .primary_ammo
        .as_deref()
        .and_then(|a| AMMO_NAMES.iter().position(|n| *n == a))
        .map_or(TF_AMMO_DUMMY, |i| i + 1);
    // The tools take the slots and ids of their classes.
    let (slot, weapon_id) = match weapons::kind_of(&script.script_name) {
        Kind::PdaBuild => (SLOT_PDA, 46),
        Kind::PdaDestroy => (SLOT_PDA2, 47),
        Kind::Builder if weapons::builder::is_sapper_item(defindex) => {
            (super::buildings::object_info(super::buildings::OBJ_ATTACHMENT_SAPPER).selection_slot, 49)
        }
        Kind::Builder => (SLOT_BUILDING, 49),
        _ => (script.bucket, script.weapon_id),
    };
    Some(WeaponStats {
        classname: script.script_name.clone(),
        defindex,
        slot,
        weapon_id,
        ammo_type,
        max_clip: script.clip_size,
        ammo_per_shot: mode.ammo_per_shot,
        damage: mode.damage,
        bullets_per_shot: mode.bullets_per_shot,
        spread: mode.spread,
        range: if mode.range == 0.0 { 8192.0 } else { mode.range },
        fire_delay: mode.time_fire_delay,
        time_idle: mode.time_idle,
        reload_time: mode.time_reload,
        reload_start_time: mode.time_reload_start,
        reloads_singly: script.reloads_singly,
        damage_type: script.damage_type,
        kill_icon: script.script_name.strip_prefix("tf_weapon_").unwrap_or(&script.script_name).to_string(),
        world_model: item.world_model.clone().unwrap_or_default(),
        view_model: item.view_model.clone().unwrap_or_default(),
        deploy_time_mult: 1.0,
        speed_mod: 1.0,
    })
}

// ── The frame logic, on the weapon in `slot` of player `id` ─────────────────

fn parts(w: &mut World, id: i32, slot: usize) -> Option<(&mut player::Player, usize)> {
    let p = w.tf_player_mut(id)?;
    p.weapons[slot].is_some().then_some((p, slot))
}

macro_rules! weapon {
    ($w:expr, $id:expr, $slot:expr) => {
        match $w.tf_player_mut($id).and_then(|p| p.weapons[$slot].as_mut()) {
            Some(x) => x,
            None => return,
        }
    };
}

/// SDK: flDeployTimeMultiplier.
fn deploy_time_multiplier(p: &player::Player, slot: usize, curtime: f64) -> f64 {
    let Some(this) = &p.weapons[slot] else { return 1.0 };
    let mut mult = p.hook_player("mult_deploy_time", this.stats.deploy_time_mult);
    let last = usize::try_from(p.last_slot).ok().filter(|&l| l != slot).and_then(|l| p.weapons[l].as_ref());
    if let Some(last) = last {
        if curtime - last.deployed_at > TF_WEAPON_SWITCH_TIME {
            mult = p.hook_weapon(last, false, "mult_switch_from_wep_deploy_time", mult);
        }
        if p.hook_weapon(last, false, "is_a_sword", 0.0) != 0.0 && this.attributes.apply("is_a_sword", 0.0) == 0.0 {
            mult *= 1.75;
        }
    }
    js::max(mult, 0.00001)
}

/// SDK: Deploy — the next attack waits for the draw.
pub fn deploy(w: &mut World, id: i32, slot: usize) {
    let t = w.curtime;
    let Some((p, slot)) = parts(w, id, slot) else { return };
    let delay = TF_WEAPON_SWITCH_TIME * deploy_time_multiplier(p, slot, t);
    let Some(x) = &mut p.weapons[slot] else { return };
    x.next_primary_attack = js::max(x.next_primary_attack, t + delay);
    x.next_secondary_attack = js::max(x.next_secondary_attack, t + delay);
    x.time_weapon_idle = t + delay;
    x.deployed_at = t;
    x.abort_reload();
}

/// SDK: ItemPostFrame, reduced to the stock flow.
pub fn item_post_frame(w: &mut World, rules: &mut GameRules, id: i32, slot: usize, cmd: &UserCmd) {
    let t = w.curtime;
    let Some((p, slot)) = parts(w, id, slot) else { return };
    let auto_reload = p.auto_reload;
    let ammo = p.ammo;
    let cannot_attack = player::cannot_attack(w, rules, id);
    let mut buttons = cmd.buttons;
    let x = weapon!(w, id, slot);
    let needs_reload = x.uses_clip() && x.clip < x.stats.max_clip && x.reserve_ammo(&ammo) > 0.0;
    if auto_reload && buttons & (IN_ATTACK | IN_ATTACK2) == 0 && needs_reload {
        buttons |= IN_RELOAD;
    }
    if x.in_attack && buttons & IN_ATTACK == 0 {
        x.in_attack = false;
    }
    if x.in_attack2 && buttons & IN_ATTACK2 == 0 {
        x.in_attack2 = false;
    }
    if x.in_reload && !x.stats.reloads_singly && x.next_primary_attack <= t {
        finish_reload(w, id, slot);
        weapon!(w, id, slot).in_reload = false;
    }

    // A finished reload has moved reserve ammo.
    let ammo = w.tf_player(id).map_or(ammo, |p| p.ammo);
    let x = weapon!(w, id, slot);
    if buttons & IN_ATTACK2 != 0 && x.next_secondary_attack <= t {
        if x.kind.is_tool() {
            if let Some(mut cx) = weapons::Cx::new(w, rules, id, slot) {
                weapons::builder::pda_secondary(&mut cx);
                cx.x().in_attack2 = true;
            }
        } else {
            x.next_secondary_attack = t + 0.5;
            x.in_attack2 = true;
        }
    } else if buttons & IN_ATTACK != 0 && x.next_primary_attack <= t && !cannot_attack {
        if x.uses_clip() && x.clip < x.stats.ammo_per_shot && x.stats.ammo_type != TF_AMMO_DUMMY {
            if x.reserve_ammo(&ammo) > 0.0 {
                reload(w, id, slot);
            }
        } else {
            let can = x.stats.ammo_type == TF_AMMO_DUMMY
                || if x.uses_clip() {
                    x.clip >= x.stats.ammo_per_shot
                } else {
                    x.reserve_ammo(&ammo) >= x.stats.ammo_per_shot
                };
            if can {
                if x.stats.reloads_singly {
                    x.abort_reload();
                }
                if weapon!(w, id, slot).kind.is_tool() {
                    if let Some(mut cx) = weapons::Cx::new(w, rules, id, slot) {
                        weapons::builder::pda_primary(&mut cx);
                    }
                } else {
                    primary_attack(w, rules, id, slot, cmd);
                }
                weapon!(w, id, slot).in_attack = true;
            }
        }
    }

    let x = weapon!(w, id, slot);
    if buttons & IN_RELOAD != 0 && x.uses_clip() && !x.in_reload && !(buttons & IN_ATTACK != 0 && x.clip > 0.0) {
        reload(w, id, slot);
    }
    let x = weapon!(w, id, slot);
    if x.stats.reloads_singly && x.reload_mode != TF_RELOAD_START {
        reload_singly_frame(w, id, slot);
    }
}

/// `StubWeapon::primaryAttack`: ammo, a bullet, the timers.
fn primary_attack(w: &mut World, rules: &mut GameRules, id: i32, slot: usize, cmd: &UserCmd) {
    let t = w.curtime;
    let Some(core) = w.entity(id) else { return };
    let origin = core.origin;
    let Some((p, slot)) = parts(w, id, slot) else { return };
    let src = Vec3::new(origin.x, origin.y, origin.z + p.mv.view_offset_z);
    let angles = p.eye_angles;
    let Some(x) = &mut p.weapons[slot] else { return };
    if x.stats.ammo_type != TF_AMMO_DUMMY {
        if x.uses_clip() {
            x.clip = js::max(0.0, x.clip - x.stats.ammo_per_shot);
        } else {
            let a = &mut p.ammo[x.stats.ammo_type];
            *a = js::to_int32(js::max(0.0, f64::from(*a) - x.stats.ammo_per_shot));
        }
    }
    let shot = (x.stats.damage > 0.0).then(|| FireBullets {
        attacker: id,
        weapon_id: x.stats.weapon_id,
        defindex: x.stats.defindex,
        kill_icon: x.stats.kill_icon.clone(),
        src,
        angles,
        spread: x.stats.spread,
        bullets_per_shot: x.stats.bullets_per_shot,
        damage: x.stats.damage,
        damage_type: x.stats.damage_type,
        custom_kill: 0,
        crit_type: 0,
        seed: cmd.random_seed,
        range: x.stats.range,
        last_fire_time: Some(x.last_fire_time),
        first_shot_spread_scale: 0.0,
        tracer_freq: 2,
        cmd_tick: Some(i64::from(cmd.tick_count)),
        headshot: Default::default(),
    });
    if let Some(shot) = shot {
        fire_bullets(w, rules, &shot);
    }
    let Some(x) = w.tf_player_mut(id).and_then(|p| p.weapons[slot].as_mut()) else { return };
    x.last_fire_time = t;
    x.next_primary_attack = t + x.stats.fire_delay;
    x.time_weapon_idle = t + x.stats.time_idle;
}

fn reload(w: &mut World, id: i32, slot: usize) {
    let t = w.curtime;
    let Some((p, slot)) = parts(w, id, slot) else { return };
    let ammo = p.ammo;
    let Some(x) = &mut p.weapons[slot] else { return };
    if !x.uses_clip() || x.clip >= x.stats.max_clip || x.reserve_ammo(&ammo) <= 0.0 {
        return;
    }
    if x.stats.reloads_singly {
        if x.reload_mode == TF_RELOAD_START {
            reload_singly_frame(w, id, slot);
        }
        return;
    }
    if x.in_reload {
        return;
    }
    x.in_reload = true;
    x.next_primary_attack = t + x.stats.reload_time;
    x.next_secondary_attack = t + x.stats.reload_time;
    x.time_weapon_idle = t + x.stats.reload_time;
}

/// Moves reserve ammo into the clip.
fn finish_reload(w: &mut World, id: i32, slot: usize) {
    let Some((p, slot)) = parts(w, id, slot) else { return };
    let Some(x) = &mut p.weapons[slot] else { return };
    let a = &mut p.ammo[x.stats.ammo_type];
    let take = js::min(x.stats.max_clip - x.clip, f64::from(*a));
    x.clip += take;
    *a = js::to_int32(f64::from(*a) - take);
}

/// SDK: ReloadSingly — start, shell after shell, finish.
fn reload_singly_frame(w: &mut World, id: i32, slot: usize) {
    let t = w.curtime;
    let Some((p, slot)) = parts(w, id, slot) else { return };
    let Some(x) = &mut p.weapons[slot] else { return };
    if x.next_primary_attack > t && x.reload_mode == TF_RELOAD_START {
        return;
    }
    match x.reload_mode {
        TF_RELOAD_START => {
            x.time_weapon_idle = t + x.stats.reload_start_time;
            x.reload_mode = TF_RELOADING;
        }
        TF_RELOADING => {
            if x.time_weapon_idle > t {
                return;
            }
            x.time_weapon_idle = t + x.stats.reload_time;
            x.reload_mode = TF_RELOADING_CONTINUE;
        }
        TF_RELOADING_CONTINUE => {
            if x.time_weapon_idle > t {
                return;
            }
            let a = &mut p.ammo[x.stats.ammo_type];
            if *a > 0 && x.clip < x.stats.max_clip {
                x.clip += 1.0;
                *a -= 1;
            }
            x.reload_mode = if x.clip == x.stats.max_clip || *a <= 0 { TF_RELOAD_FINISH } else { TF_RELOADING };
        }
        _ => x.reload_mode = TF_RELOAD_START,
    }
}

//! The unlocks with a class of their own: `sim/weapons/{lunchbox,buff-item,throwables,flaregun}.ts`. Those with more
//! to them have modules of their own beside this one.

use super::tf::{PLAYERANIMEVENT_ATTACK_SECONDARY, act};
use super::{Cx, Kind, gun, tf};
use crate::constants::*;
use crate::game::conditions::tf_cond;
use crate::game::items::effects;
use crate::game::player;
use crate::game::projectiles;
use crate::game::v::{angle_vectors, js};
use crate::types::{NO_ENTITY, UserCmd};
use crate::{Vec3, events::SimEvent};

const HEAVY_EAT_TAUNT_TIME: f64 = 4.033;
const SCOUT_DRINK_TAUNT_TIME: f64 = 0.968;
const HEAVY_BITE_INTERVAL: f64 = 1.0;
const SCOUT_DRINK_DELAY: f64 = 0.9;
const STEAK_DURATION: f64 = 16.0;
const SANDWICH_REGENTIME: f64 = 30.0;
const JAR_RECHARGE_TIME: f64 = 20.1;
const CLEAVER_RECHARGE_TIME: f64 = 5.1;
const JAR_TOSS_DELAY: f64 = 0.1;
const EMPTY_SWITCH_DELAY: f64 = 0.3;
const BUFF_HORN_DELAY: f64 = 0.22;
const VM_SECONDARYATTACK: i32 = 4;
const BUFF_HORN_SEQUENCE: f64 = 80.0 / 30.0;

mod lunchbox {
    pub const STANDARD: i32 = 0;
    pub const CHOCOLATE_BAR: i32 = 1;
    pub const ADDS_MINICRITS: i32 = 2;
    pub const STANDARD_ROBO: i32 = 3;
    pub const ADDS_AMMO: i32 = 5;
    pub const FISHCAKE: i32 = 7;
}

/// The kind of an unlock script with a class of its own.
pub fn own_kind(script: &str) -> Option<Kind> {
    Some(match script {
        "tf_weapon_lunchbox" | "tf_weapon_lunchbox_drink" => Kind::Lunchbox,
        "tf_weapon_buff_item" => Kind::Buff,
        "tf_weapon_parachute_primary" | "tf_weapon_parachute_secondary" => Kind::Parachute,
        "tf_weapon_jar" | "tf_weapon_jar_milk" | "tf_weapon_cleaver" | "tf_weapon_jar_gas" => Kind::Jar,
        "tf_weapon_flaregun" => Kind::Flare,
        "tf_weapon_cannon" => Kind::Cannon,
        "tf_weapon_laser_pointer" => Kind::Wrangler,
        "tf_weapon_mechanical_arm" => Kind::MechanicalArm,
        "tf_weapon_rocketlauncher_fireball" => Kind::DragonsFury,
        "tf_weapon_raygun" | "tf_weapon_drg_pomson" => Kind::Raygun,
        "tf_weapon_particle_cannon" => Kind::ParticleCannon,
        "tf_weapon_flaregun_revenge" => Kind::Manmelter,
        "tf_weapon_compound_bow" => Kind::Bow,
        "tf_weapon_crossbow" | "tf_weapon_shotgun_building_rescue" => Kind::Gun,
        _ => return None,
    })
}

fn is(cx: &mut Cx, classname: &str) -> bool {
    cx.x().stats.classname == classname
}

/// InternalGetEffectBarRechargeTime × effectbar_recharge_rate.
fn recharge_time(cx: &mut Cx) -> f64 {
    let base = match cx.x().stats.classname.as_str() {
        "tf_weapon_lunchbox_drink" => SANDWICH_REGENTIME,
        "tf_weapon_jar" | "tf_weapon_jar_milk" => JAR_RECHARGE_TIME,
        "tf_weapon_cleaver" => CLEAVER_RECHARGE_TIME,
        _ => 0.0,
    };
    cx.hook("effectbar_recharge_rate", base)
}

fn start_effect_bar(cx: &mut Cx) {
    let t = cx.now();
    let kind = cx.x().stats.ammo_type;
    let full = cx.player().is_some_and(|p| p.ammo[kind] + 1 == p.max_ammo[kind]);
    if cx.x().tf.effect_bar_regen_time < t || full {
        let time = recharge_time(cx);
        cx.x().tf.effect_bar_regen_time = t + time;
    }
}

fn take_ammo(cx: &mut Cx, count: i32) {
    let kind = cx.x().stats.ammo_type;
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        p.ammo[kind] = (p.ammo[kind] - count).max(0);
    }
}

/// The last weapon, else the first that will come out.
fn switch_to_next_best(cx: &mut Cx) {
    let own = cx.slot as i32;
    let Some(last) = cx.player().map(|p| p.last_slot) else { return };
    let has = usize::try_from(last).ok().is_some_and(|s| cx.player().is_some_and(|p| p.weapons[s].is_some()));
    if has && last != own && player::switch_to_slot(cx.w, cx.rules, cx.id, last) {
        return;
    }
    for i in 0..crate::game::weapon::WEAPON_SLOTS as i32 {
        if i != own && player::switch_to_slot(cx.w, cx.rules, cx.id, i) {
            return;
        }
    }
}

/// Whether a lunch box or a jar has something to bring out; a parachute never comes out.
pub fn can_deploy(p: &player::Player, slot: usize) -> bool {
    let Some(x) = &p.weapons[slot] else { return false };
    let has = p.ammo[x.stats.ammo_type] > 0 || x.stats.ammo_type == 0;
    match x.kind {
        Kind::Parachute => false,
        Kind::Lunchbox => has,
        Kind::Jar => has || x.tf.toss_time > 0.0,
        _ => true,
    }
}

// ── What the frame calls ────────────────────────────────────────────────────

pub fn item_post_frame(cx: &mut Cx, cmd: &UserCmd) {
    match cx.kind() {
        Kind::Lunchbox => {
            taunt_think(cx);
            tf::item_post_frame(cx, cmd);
        }
        Kind::Buff | Kind::Parachute => {
            let t = cx.now();
            let (horn, raise) = (cx.x().tf.horn_time, cx.x().tf.raise_time);
            if horn > 0.0 && t >= horn {
                blow_horn(cx);
            }
            if raise > 0.0 && t >= raise {
                raise_flag(cx);
                return;
            }
            tf::item_post_frame(cx, cmd);
        }
        Kind::Jar => {
            toss_think(cx);
            tf::item_post_frame(cx, cmd);
            empty_think(cx);
        }
        _ => tf::item_post_frame(cx, cmd),
    }
}

pub fn item_holster_frame(cx: &mut Cx) {
    if cx.kind() == Kind::Jar {
        toss_think(cx);
    }
    tf::item_holster_frame(cx);
}

pub fn refilled(cx: &mut Cx) {
    let tf = &mut cx.x().tf;
    tf.broken = false;
    tf.taunt_attack_time = 0.0;
    tf.taunt_remove_time = 0.0;
    tf.toss_time = 0.0;
    tf.horn_time = 0.0;
    tf.raise_time = 0.0;
    tf.charge_begin_time = 0.0;
}

pub fn primary(cx: &mut Cx, cmd: &UserCmd) {
    match cx.kind() {
        Kind::Lunchbox => eat(cx),
        Kind::Buff | Kind::Parachute => sound_horn(cx),
        Kind::Jar => {
            let under = cx.player().is_some_and(|p| p.mv.water_level == 3);
            if cx.reserve() <= 0.0 || (under && !is(cx, "tf_weapon_cleaver")) {
                return;
            }
            if is(cx, "tf_weapon_jar_gas") && cx.player().is_some_and(|p| p.meters[3] < 100.0) {
                return;
            }
            gun::primary(cx, cmd);
        }
        Kind::Flare => flare_primary(cx, cmd),
        _ => {}
    }
}

/// A flare gun does not fire under water.
pub(super) fn flare_primary(cx: &mut Cx, cmd: &UserCmd) {
    // Not while the Manmelter draws somebody's fire in.
    if cx.x().tf.charge_begin_time > 0.0 {
        return;
    }
    let t = cx.now();
    if cx.player().is_some_and(|p| p.mv.water_level != 3) {
        gun::primary(cx, cmd);
    } else if t > cx.x().tf.last_deny_sound_time {
        cx.weapon_sound("special2");
        cx.x().tf.last_deny_sound_time = t + 1.0;
    }
}

/// True when the unlock has its own secondary.
pub fn secondary(cx: &mut Cx, cmd: &UserCmd) -> bool {
    if super::energy::secondary(cx) {
        return true;
    }
    match cx.kind() {
        Kind::Wrangler => {
            super::engineer::wrangler_secondary(cx);
            true
        }
        Kind::MechanicalArm => {
            super::engineer::arm_secondary(cx);
            true
        }
        Kind::Bow => {
            super::bow::lower(cx);
            true
        }
        Kind::Lunchbox => {
            throw_food(cx);
            true
        }
        Kind::Jar if is(cx, "tf_weapon_cleaver") => {
            primary(cx, cmd);
            true
        }
        // The Detonator.
        Kind::Flare if js::to_int32(cx.hook("set_weapon_mode", 0.0)) == 1 => {
            if cx.can_attack() {
                let flares = cx.x().tf.pipebombs.clone();
                for &id in flares.iter().rev() {
                    projectiles::detonate_flare(cx.w, cx.rules, id, false);
                }
                let w = &*cx.w;
                let left: Vec<i32> = flares.into_iter().filter(|&f| w.entity(f).is_some()).collect();
                cx.x().tf.pipebombs = left;
            }
            true
        }
        _ => false,
    }
}

// ── The lunch box ───────────────────────────────────────────────────────────

fn lunchbox_type(cx: &mut Cx) -> i32 {
    js::to_int32(cx.hook("set_weapon_mode", 0.0))
}

fn eat(cx: &mut Cx) {
    let t = cx.now();
    if cx.reserve() <= 0.0 || cx.x().next_primary_attack > t {
        return;
    }
    let kind = lunchbox_type(cx);
    let Some(p) = cx.player() else { return };
    let scout = p.player_class == TF_CLASS_SCOUT;
    if p.cond.has_any(&[tf_cond::TAUNTING, tf_cond::STUNNED]) {
        return;
    }
    if scout
        && (p.cond.has_any(&[tf_cond::ENERGY_BUFF, tf_cond::PHASE])
            || p.meters[2] < 100.0
            || ((kind == lunchbox::STANDARD || kind == lunchbox::STANDARD_ROBO) && p.carried_flag != NO_ENTITY))
    {
        return;
    }
    let duration = if scout { SCOUT_DRINK_TAUNT_TIME } else { HEAVY_EAT_TAUNT_TIME };
    let id = cx.id;
    if let Some(p) = cx.w.tf_player_mut(id) {
        p.cond.add(tf_cond::TAUNTING, duration, NO_ENTITY);
        p.mv.velocity = Vec3::ZERO;
    }
    if let Some(e) = cx.w.entity_mut(id) {
        e.velocity = Vec3::ZERO;
    }
    let x = cx.x();
    x.tf.taunt_remove_time = t + duration;
    x.tf.taunt_attack_time = t + if scout { SCOUT_DRINK_DELAY } else { HEAVY_BITE_INTERVAL };
    x.next_primary_attack = t + duration + 0.1;
    cx.send_anim(act::VM_PRIMARYATTACK);
    let name = if scout { "Scout.DodgeCanDrinkFast" } else { "Heavy.SandwichEat" };
    cx.w.emit_sound(crate::events::SoundEvent { name: name.into(), entity: id, ..Default::default() });
    drain_ammo(cx, false);
}

/// Uses the food up: the Sandvich meter, or the drink's effect bar.
pub fn drain_ammo(cx: &mut Cx, forced: bool) {
    let kind = lunchbox_type(cx);
    let health = cx.w.entity(cx.id).map_or((0.0, 0.0), |e| (e.health, e.max_health));
    let Some(class) = cx.player().map(|p| p.player_class) else { return };
    if class == TF_CLASS_HEAVYWEAPONS {
        let spent = health.0 < health.1
            || kind == lunchbox::ADDS_MINICRITS
            || kind == lunchbox::CHOCOLATE_BAR
            || kind == lunchbox::FISHCAKE
            || forced;
        // A full-health Heavy can eat a plain Sandvich forever.
        if !spent {
            return;
        }
        if let Some(p) = cx.w.tf_player_mut(cx.id) {
            p.meters[3] = 0.0;
        }
    } else if class == TF_CLASS_SCOUT {
        start_effect_bar(cx);
    }
    take_ammo(cx, 1);
}

fn bite(cx: &mut Cx) {
    cx.x().tf.broken = true;
    let kind = lunchbox_type(cx);
    let id = cx.id;
    let bar = kind == lunchbox::CHOCOLATE_BAR || kind == lunchbox::FISHCAKE;
    if bar {
        effects::set_temporary_max_health_bonus(cx.w, id, 50.0, 30.0);
    } else if kind == lunchbox::ADDS_MINICRITS {
        if let Some(p) = cx.w.tf_player_mut(id) {
            p.cond.add(tf_cond::ENERGY_BUFF, STEAK_DURATION, NO_ENTITY);
            p.cond.add(tf_cond::CANNOT_SWITCH_FROM_MELEE, STEAK_DURATION, NO_ENTITY);
        }
        return;
    }
    let health = cx.w.entity(id).map_or(0.0, |e| e.health);
    let mut heal = if bar { 25.0 } else { 75.0 };
    let over = bar && health < 350.0;
    if over {
        heal = js::min(25.0, 350.0 - health);
    }
    heal = (heal * cx.hook("lunchbox_healing_scale", 1.0)).trunc();
    let healed = player::take_health(cx.w, id, heal, over);
    if healed > 0.0 {
        cx.w.events.push(SimEvent::Healed { patient: id, healer: id, amount: healed });
    }
    if kind == lunchbox::ADDS_AMMO
        && let Some(p) = cx.w.tf_player_mut(id)
    {
        let count = (f64::from(p.max_ammo[1]) * 0.25).trunc();
        p.give_ammo(count, 1);
    }
}

fn taunt_think(cx: &mut Cx) {
    let due = cx.x().tf.taunt_attack_time;
    if due <= 0.0 {
        return;
    }
    let out = cx.player().is_some_and(|p| p.active_slot == cx.slot as i32);
    if !cx.alive() || !cx.has_cond(tf_cond::TAUNTING) || !out {
        cx.x().tf.taunt_attack_time = 0.0;
        return;
    }
    let t = cx.now();
    if t < due {
        return;
    }
    if cx.player().is_none_or(|p| p.player_class != TF_CLASS_SCOUT) {
        bite(cx);
        cx.x().tf.taunt_attack_time = t + HEAVY_BITE_INTERVAL;
        return;
    }
    cx.x().tf.taunt_attack_time = 0.0;
    let mini = lunchbox_type(cx) == lunchbox::ADDS_MINICRITS;
    if let Some(p) = cx.w.tf_player_mut(cx.id)
        && !effects::is_control_stunned(p)
    {
        let dead = 100.0 / effects::ENERGY_DRINK_CONSUME_RATE + 1.0;
        p.cond.add(if mini { tf_cond::ENERGY_BUFF } else { tf_cond::PHASE }, dead, NO_ENTITY);
    }
}

/// A Heavy hit while eating loses a plate that does not heal through it.
pub fn interrupted(cx: &mut Cx) {
    let kind = lunchbox_type(cx);
    if kind != lunchbox::CHOCOLATE_BAR && kind != lunchbox::FISHCAKE {
        drain_ammo(cx, true);
    }
}

const LUNCHBOX_THROW_SPEED: f64 = 500.0;

fn drop_model(kind: i32) -> &'static str {
    match kind {
        2 => "models/workshop/weapons/c_models/c_buffalo_steak/plate_buffalo_steak.mdl",
        3 => "models/items/plate_robo_sandwich.mdl",
        4 => "models/items/plate_sandwich_xmas.mdl",
        1 => "models/workshop/weapons/c_models/c_chocolate/plate_chocolate.mdl",
        6 => "models/items/banana/plate_banana.mdl",
        7 => "models/workshop/weapons/c_models/c_fishcake/plate_fishcake.mdl",
        _ => "models/items/plate.mdl",
    }
}

/// CTFLunchBox::SecondaryAttack: the Heavy's food thrown as a health kit.
fn throw_food(cx: &mut Cx) {
    let drink = is(cx, "tf_weapon_lunchbox_drink");
    if drink || cx.has_cond(tf_cond::TAUNTING) || cx.reserve() <= 0.0 {
        return;
    }
    if cx.w.options.is_server {
        let old = cx.x().tf.thrown_kit;
        if cx.w.entity(old).is_some() {
            cx.w.remove(old);
        }
        let kind = lunchbox_type(cx);
        let small = kind == lunchbox::CHOCOLATE_BAR || kind == 6 || kind == lunchbox::FISHCAKE;
        let (id, team) = (cx.id, cx.team());
        let Some(p) = cx.w.tf_player(id) else { return };
        let eye_angles = p.eye_angles;
        let mut src = gun::eye_position(cx.w, id);
        src.z -= 8.0;
        let (fwd, _, _) = angle_vectors(Vec3::new(eye_angles.x - 10.0, eye_angles.y, 0.0));
        let classname = if small { "tf_dropped_lunchbox_small" } else { "tf_dropped_lunchbox_medium" };
        let kit = cx.w.spawn_entity(cx.rules, classname, |e| {
            e.origin = src;
            e.velocity = fwd * LUNCHBOX_THROW_SPEED;
            e.owner = id;
            e.model = drop_model(kind).into();
            e.skin = if team == TF_TEAM_RED { 0.0 } else { 1.0 };
        });
        cx.x().tf.thrown_kit = if cx.w.entity(kit).is_some() { kit } else { NO_ENTITY };
    }
    let count = cx.x().stats.ammo_per_shot as i32;
    take_ammo(cx, count);
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        p.meters[3] = 0.0;
    }
    switch_to_next_best(cx);
}

// ── The banners ─────────────────────────────────────────────────────────────

fn sound_horn(cx: &mut Cx) {
    let t = cx.now();
    if !cx.can_attack() || cx.player().is_none_or(|p| p.meters[1] < 100.0) || cx.x().tf.raise_time > 0.0 {
        return;
    }
    cx.animate(PLAYERANIMEVENT_ATTACK_SECONDARY);
    cx.send_anim(VM_SECONDARYATTACK);
    let x = cx.x();
    x.tf.horn_time = t + BUFF_HORN_DELAY;
    x.tf.raise_time = t + BUFF_HORN_SEQUENCE;
}

fn blow_horn(cx: &mut Cx) {
    cx.x().tf.horn_time = 0.0;
    if !cx.alive() {
        return;
    }
    let blue = cx.team() == TF_TEAM_BLUE;
    let name = match js::to_int32(cx.hook("set_buff_type", 0.0)) {
        3 => "Samurai.Conch",
        1 if blue => "Weapon_BuffBanner.HornBlue",
        1 => "Weapon_BuffBanner.HornRed",
        2 if blue => "Weapon_BattalionsBackup.HornBlue",
        2 => "Weapon_BattalionsBackup.HornRed",
        _ => return,
    };
    cx.sound(name, crate::events::CHAN_WEAPON);
}

fn raise_flag(cx: &mut Cx) {
    cx.x().tf.raise_time = 0.0;
    if !cx.alive() {
        return;
    }
    let id = cx.id;
    cx.w.emit_sound(crate::events::SoundEvent {
        name: "Weapon_BuffBanner.Flag".into(),
        entity: id,
        ..Default::default()
    });
    let kind = js::to_int32(cx.hook("set_buff_type", 0.0)).max(0) as usize;
    effects::activate_rage_buff(cx.w, id, kind);
    if let Some(last) = cx.player().map(|p| p.last_slot).filter(|&l| l >= 0) {
        player::switch_to_slot(cx.w, cx.rules, id, last);
    }
}

// ── The jars ────────────────────────────────────────────────────────────────

/// FireJar: the throw happens a moment later.
pub fn fire_jar(cx: &mut Cx) {
    let t = cx.now();
    if !is(cx, "tf_weapon_jar_gas") {
        start_effect_bar(cx);
    }
    cx.x().tf.toss_time = t + JAR_TOSS_DELAY;
}

fn toss_think(cx: &mut Cx) {
    let t = cx.now();
    let due = cx.x().tf.toss_time;
    if due <= 0.0 || t < due {
        return;
    }
    cx.x().tf.toss_time = 0.0;
    if !cx.alive() {
        return;
    }
    cx.weapon_sound("single_shot");
    gun::toss_jar(cx);
}

/// What the gas can pays when its can leaves the hand.
pub fn spend_gas(cx: &mut Cx) {
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        p.meters[3] = 0.0;
    }
    let count = cx.x().stats.ammo_per_shot as i32;
    take_ammo(cx, count);
}

fn empty_think(cx: &mut Cx) {
    let t = cx.now();
    let out = cx.player().is_some_and(|p| p.active_slot == cx.slot as i32);
    let x = cx.x();
    if x.tf.toss_time > 0.0 || x.next_primary_attack >= t || x.next_secondary_attack >= t || !out {
        return;
    }
    if cx.reserve() <= 0.0 {
        switch_to_next_best(cx);
        cx.x().next_primary_attack = t + EMPTY_SWITCH_DELAY;
    }
}

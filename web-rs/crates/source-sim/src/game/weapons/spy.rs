//! `sim/weapons/{spy-state,spy,crits}.ts`: what a Spy keeps, the Invisibility Watch, the Disguise Kit, and the
//! damage-fed crit multiplier. The state is kept on the player. Feigning death belongs to the unlocks.

use super::super::conditions::{PERMANENT_CONDITION, tf_cond};
use super::super::data::CLASS_DATA;
use super::super::data::{crit, disguise, invis_watch, remap_val_clamped};
use super::super::player::Player;
use super::super::player::compute_max_speed;
use super::super::v::js;
use super::super::weapon::stock_weapon_stats;
use super::super::world::World;
use super::Cx;
use crate::constants::*;
use crate::types::NO_ENTITY;

/// CTFPlayer::RemoveInvisibility: an attack fades the cloak at half the unstealth time.
const REMOVE_INVIS_FADE_SCALE: f64 = 0.5;
const DISGUISE_WEAROFF_TIME: f64 = 0.5;

#[derive(Clone, Copy, Debug, serde::Serialize, serde::Deserialize)]
pub struct SpyState {
    pub invis_change_complete_time: f64,
    pub stealth_no_attack_expire: f64,
    pub stealth_next_change_time: f64,
    pub last_stealth_expose_time: f64,
    pub desired_disguise_team: i32,
    pub desired_disguise_class: i32,
    pub desired_disguise_target: i32,
    pub disguise_complete_time: f64,
    pub disguise_health: f64,
    pub disguise_weapon: i32,
    pub last_disguise_team: i32,
    pub last_disguise_class: i32,
}

impl Default for SpyState {
    fn default() -> Self {
        Self {
            invis_change_complete_time: 0.0,
            stealth_no_attack_expire: 0.0,
            stealth_next_change_time: 0.0,
            last_stealth_expose_time: -1000.0,
            desired_disguise_team: 0,
            desired_disguise_class: 0,
            desired_disguise_target: 0,
            disguise_complete_time: 0.0,
            disguise_health: 0.0,
            disguise_weapon: -1,
            last_disguise_team: 0,
            last_disguise_class: 0,
        }
    }
}

#[derive(Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct CritTracker {
    /// (tick, damage dealt by then), a ring as long as the window.
    samples: Vec<(i64, f64)>,
    last_tick: i64,
    pub crit_mult_byte: f64,
}

fn ring() -> i64 {
    (crit::crit_mod::MAX_TIME / TICK_INTERVAL).ceil() as i64 + 2
}

impl CritTracker {
    pub fn update(&mut self, tick: i64, is_server: bool, damage: f64) {
        if tick == self.last_tick && !self.samples.is_empty() {
            return;
        }
        self.last_tick = tick;
        if !is_server {
            return;
        }
        let ring = ring();
        if self.samples.is_empty() {
            self.samples = vec![(-1, 0.0); ring as usize];
        }
        self.samples[(tick % ring) as usize] = (tick, damage);
        let recent = self.sample_at(tick - js::round(crit::crit_mod::MIN_TIME / TICK_INTERVAL) as i64);
        let old = self.sample_at(tick - js::round(crit::crit_mod::MAX_TIME / TICK_INTERVAL) as i64);
        let dealt = if recent < 0.0 { 0.0 } else { js::max(0.0, recent - js::max(0.0, old)) };
        self.crit_mult_byte = remap_val_clamped(dealt, 0.0, crit::crit_mod::DAMAGE, 0.0, 255.0).floor();
    }

    pub fn mult(&self) -> f64 {
        remap_val_clamped(self.crit_mult_byte, 0.0, 255.0, 1.0, 4.0)
    }

    /// The sample of a tick, or of the nearest older one of the few before it.
    fn sample_at(&self, tick: i64) -> f64 {
        if tick < 0 {
            return -1.0;
        }
        let ring = ring();
        (0..8)
            .map(|i| tick - i)
            .take_while(|&t| t >= 0)
            .find_map(|t| {
                let s = self.samples[(t % ring) as usize];
                (s.0 == t).then_some(s.1)
            })
            .unwrap_or(-1.0)
    }
}

pub fn cloak_blocks_attack(p: &Player, curtime: f64) -> bool {
    p.cond.has(tf_cond::STEALTHED) || p.spy.stealth_no_attack_expire > curtime
}

pub fn remove_invisibility(p: &mut Player, curtime: f64) {
    if !p.cond.has(tf_cond::STEALTHED) {
        return;
    }
    fade_invis(p, curtime, REMOVE_INVIS_FADE_SCALE);
}

fn fade_invis(p: &mut Player, curtime: f64, scale: f64) {
    p.cond.remove(tf_cond::STEALTHED);
    let fade = scale * invis_watch::UNSTEALTH_TIME;
    // Very short fades don't block attacking.
    if fade >= 0.15 {
        p.spy.stealth_no_attack_expire = curtime + invis_watch::NO_ATTACK_AFTER_UNCLOAK * scale;
    }
    p.spy.invis_change_complete_time = curtime + fade;
}

pub fn remove_disguise(p: &mut Player, team: i32) {
    if !p.cond.has(tf_cond::DISGUISED) && !p.cond.has(tf_cond::DISGUISING) {
        return;
    }
    if p.disguise_team != team {
        p.cond.remove(tf_cond::TELEPORTED);
    }
    p.cond.remove(tf_cond::DISGUISED);
    p.cond.remove(tf_cond::DISGUISING);
    p.cond.add(tf_cond::DISGUISE_WEARINGOFF, DISGUISE_WEAROFF_TIME, NO_ENTITY);
    p.disguise_team = 0;
    p.disguise_class = 0;
    p.disguise_target = 0;
    p.spy.disguise_complete_time = 0.0;
    p.spy.disguise_weapon = -1;
}

// ── The Invisibility Watch ──────────────────────────────────────────────────

const CLOAK_MIN_TO_START: f64 = 8.0;
const STEALTH_TOGGLE_DELAY: f64 = 0.5;
const STEALTH_TOGGLE_DELAY_SHORT: f64 = 0.1;
const SPY_STEALTH_BLINKTIME: f64 = 0.3;
const STEALTH_BLINK_DAMAGE: f64 = 5.0;
const INVIS_FEIGN_DEATH: i32 = 1;
const INVIS_MOTION_CLOAK: i32 = 2;

fn invis_type(cx: &mut Cx) -> i32 {
    js::to_int32(cx.hook("set_weapon_mode", 0.0))
}

fn stealth_sound(cx: &mut Cx, name: &str, to: Option<i32>) {
    let mut sound = crate::events::SoundEvent { name: name.into(), entity: cx.id, ..Default::default() };
    sound.recipients.to = to;
    cx.w.emit_sound(sound);
}

/// The watch's class skill: cloak or decloak.
pub fn activate_watch(cx: &mut Cx) {
    let t = cx.now();
    let Some(p) = cx.player() else { return };
    if p.player_class != TF_CLASS_SPY {
        return;
    }
    let mut did = false;
    let stealthed = p.cond.has(tf_cond::STEALTHED);
    let (meter, flag) = (p.cloak_meter, p.carried_flag);
    if stealthed {
        if let Some(p) = cx.w.tf_player_mut(cx.id) {
            fade_invis(p, t, 1.0);
        }
        stealth_sound(cx, "Player.Spy_UnCloak", None);
    } else if invis_type(cx) == INVIS_FEIGN_DEATH {
        // The Dead Ringer: armed with a full meter, disarmed by pressing again.
        if let Some(p) = cx.w.tf_player_mut(cx.id) {
            if p.unlock.feign_death_ready {
                p.unlock.feign_death_ready = false;
            } else if meter >= invis_watch::METER_MAX {
                p.unlock.feign_death_ready = true;
            }
        }
    } else if flag == -1 && !cx.rules.is_humiliated(cx.team()) && meter > CLOAK_MIN_TO_START {
        let id = cx.id;
        if let Some(p) = cx.w.tf_player_mut(id) {
            p.cond.add(tf_cond::STEALTHED, -1.0, id);
            p.spy.invis_change_complete_time = t + invis_watch::FADE_TIME;
        }
        stealth_sound(cx, "Player.Spy_Cloak", None);
        did = true;
    }
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        p.spy.stealth_next_change_time = t + if did { STEALTH_TOGGLE_DELAY } else { STEALTH_TOGGLE_DELAY_SHORT };
    }
}

/// Whether the Dead Ringer can take a death: not cloaked, and full.
pub fn can_feign_death(w: &World, rules: &crate::game::rules::GameRules, id: i32) -> bool {
    let team = w.entity(id).map_or(0, |e| e.team);
    w.is_alive(id)
        && w.tf_player(id).is_some_and(|p| {
            p.player_class == TF_CLASS_SPY
                && !p.cond.has(tf_cond::STEALTHED)
                && p.carried_flag == -1
                && !rules.is_humiliated(team)
                && p.cloak_meter >= invis_watch::METER_MAX
        })
}

/// The watch's half of a feigned death: the meter drops to 50 and it cloaks at once.
pub fn on_feign_death(w: &mut World, id: i32) {
    let t = w.curtime;
    let Some(p) = w.tf_player_mut(id) else { return };
    p.cloak_meter = 50.0;
    if !p.cond.has(tf_cond::STEALTHED) {
        p.cond.add(tf_cond::STEALTHED, -1.0, id);
        p.spy.invis_change_complete_time = t;
    }
}

fn touching_enemy(cx: &Cx) -> bool {
    let Some(o) = cx.w.entity(cx.id) else { return false };
    (1..=MAX_PLAYERS as i32).any(|i| {
        let Some(p) = cx.w.entity(i) else { return false };
        i != cx.id
            && cx.w.is_player(i)
            && cx.w.is_alive(i)
            && p.team != o.team
            && p.team > 1
            && o.origin.x + o.mins.x <= p.origin.x + p.maxs.x + 1.0
            && o.origin.x + o.maxs.x >= p.origin.x + p.mins.x - 1.0
            && o.origin.y + o.mins.y <= p.origin.y + p.maxs.y + 1.0
            && o.origin.y + o.maxs.y >= p.origin.y + p.mins.y - 1.0
            && o.origin.z + o.mins.z <= p.origin.z + p.maxs.z
            && o.origin.z + o.maxs.z >= p.origin.z + p.mins.z
    })
}

fn consume_rate(p: &Player) -> f64 {
    let mut factor = p.hook_player("mult_cloak_meter_consume_rate", 1.0);
    if factor < 1.0 {
        factor = 1.0 / (2.0 - factor);
    }
    invis_watch::CONSUME_RATE * factor
}

fn regen(cx: &mut Cx) {
    let rate = cx.hook("mult_cloak_meter_regen_rate", invis_watch::REGEN_RATE);
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        p.cloak_meter = js::min(invis_watch::METER_MAX, p.cloak_meter + TICK_INTERVAL * rate);
    }
}

fn expose_if_bumped(cx: &mut Cx) {
    let t = cx.now();
    let health = cx.w.entity(cx.id).map_or(0.0, |e| e.health);
    if touching_enemy(cx) || cx.x().tf.prev_health - health > STEALTH_BLINK_DAMAGE {
        let Some(p) = cx.w.tf_player_mut(cx.id) else { return };
        if p.cond.has(tf_cond::STEALTHED) {
            p.spy.last_stealth_expose_time = t;
            p.cond.add(tf_cond::STEALTHED_BLINK, PERMANENT_CONDITION, NO_ENTITY);
        }
    }
}

pub fn cloak_think(cx: &mut Cx) {
    if !cx.alive() {
        return;
    }
    let t = cx.now();
    let Some(p) = cx.player() else { return };
    let stealthed = p.cond.has(tf_cond::STEALTHED);
    if p.player_class != TF_CLASS_SPY {
        if stealthed && let Some(p) = cx.w.tf_player_mut(cx.id) {
            p.cond.remove(tf_cond::STEALTHED);
        }
        return;
    }
    if stealthed && invis_type(cx) == INVIS_MOTION_CLOAK {
        let v = cx.w.entity(cx.id).map_or(Default::default(), |e| e.velocity);
        let v2 = v.x * v.x + v.y * v.y + v.z * v.z;
        if v2 == 0.0 {
            if cx.player().is_some_and(|p| t - p.spy.last_stealth_expose_time > 1.0) {
                regen(cx);
            }
        } else {
            let max = compute_max_speed(cx.w, cx.rules, cx.id, true);
            let factor = js::min(1.0, if max > 0.0 { v2 / (max * max) } else { 1.0 });
            if let Some(p) = cx.w.tf_player_mut(cx.id) {
                p.cloak_meter = js::max(0.0, p.cloak_meter - TICK_INTERVAL * consume_rate(p) * factor * 1.5);
            }
        }
        expose_if_bumped(cx);
    } else if stealthed {
        let mut empty = false;
        if let Some(p) = cx.w.tf_player_mut(cx.id) {
            p.cloak_meter -= TICK_INTERVAL * consume_rate(p);
            if p.cloak_meter <= 0.0 {
                p.cloak_meter = 0.0;
                fade_invis(p, t, 1.0);
                empty = true;
            }
        }
        if empty {
            stealth_sound(cx, "Player.Spy_UnCloak", None);
        }
        expose_if_bumped(cx);
    } else {
        regen(cx);
    }
    let health = cx.w.entity(cx.id).map_or(0.0, |e| e.health);
    if let Some(p) = cx.w.tf_player_mut(cx.id)
        && p.cond.has(tf_cond::STEALTHED_BLINK)
        && SPY_STEALTH_BLINKTIME < t - p.spy.last_stealth_expose_time
    {
        p.cond.remove(tf_cond::STEALTHED_BLINK);
    }
    cx.x().tf.prev_health = health;
}

pub fn watch_refilled(cx: &mut Cx) {
    cx.x().tf.prev_health = cx.w.entity(cx.id).map_or(0.0, |e| e.health);
}

pub fn watch_owner_died(cx: &mut Cx) {
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        p.spy = SpyState::default();
    }
}

// ── The Disguise Kit ────────────────────────────────────────────────────────

/// `DisguiseKit::disguise`: true when a new disguise has begun.
pub fn disguise_as(cx: &mut Cx, team: i32, class: i32) -> bool {
    let t = cx.now();
    let own_team = cx.team();
    let Some(p) = cx.player() else { return false };
    if !cx.alive() || p.player_class != TF_CLASS_SPY || p.cond.has(tf_cond::TAUNTING) {
        return false;
    }
    if team == own_team && class == p.player_class {
        if let Some(p) = cx.w.tf_player_mut(cx.id) {
            remove_disguise(p, own_team);
        }
        return false;
    }
    if team == p.disguise_team && class == p.disguise_class && p.cond.has(tf_cond::DISGUISED) {
        let weapon = disguise_weapon(p, class, false);
        if let Some(p) = cx.w.tf_player_mut(cx.id) {
            p.spy.disguise_weapon = weapon;
        }
        return false;
    }
    if (team != TF_TEAM_RED && team != TF_TEAM_BLUE) || class <= 0 || class as usize >= CLASS_NAMES.len() {
        return false;
    }
    if p.cond.has(tf_cond::DISGUISING) && team == p.spy.desired_disguise_team && class == p.spy.desired_disguise_class {
        return false;
    }
    let time = if p.cond.has(tf_cond::DISGUISED) { disguise::QUICK_TIME } else { disguise::TIME };
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        p.spy.desired_disguise_target = 0;
        p.spy.desired_disguise_class = class;
        p.spy.desired_disguise_team = team;
        p.cond.add(tf_cond::DISGUISING, PERMANENT_CONDITION, NO_ENTITY);
        p.spy.disguise_complete_time = t + time;
    }
    true
}

/// The defindex shown in the disguised class's hands.
fn disguise_weapon(p: &Player, class: i32, force_primary: bool) -> i32 {
    let Some(data) = CLASS_DATA.get(&class) else { return -1 };
    let loadout: Vec<(i32, i32)> = ["primary", "secondary", "melee", "pda", "pda2", "building"]
        .iter()
        .filter_map(|&key| data.default_loadout.get(key))
        .filter_map(|&def| stock_weapon_stats(def, class).map(|s| (s.slot, def)))
        .collect();
    let Some(&(_, first)) = loadout.first() else { return -1 };
    let mut slot = 0;
    if !force_primary {
        slot = p.active_weapon().map_or(0, |x| x.stats.slot);
        if slot == 3 && p.last_slot >= 0 {
            slot = p.last_slot;
        }
    }
    loadout.iter().find(|s| s.0 == slot).map_or(first, |s| s.1)
}

fn find_disguise_target(cx: &Cx, desired: i32, team: i32, class: i32) -> i32 {
    if cx.w.is_player(desired) && cx.w.entity(desired).is_some_and(|e| e.team == team) {
        return desired;
    }
    let mut fallback = 0;
    for i in 1..=MAX_PLAYERS as i32 {
        let (Some(e), Some(p)) = (cx.w.entity(i), cx.w.tf_player(i)) else { continue };
        if i == cx.id || e.team != team {
            continue;
        }
        if p.player_class == class {
            return i;
        }
        if fallback == 0 {
            fallback = i;
        }
    }
    fallback
}

fn complete_disguise(cx: &mut Cx) {
    let Some(p) = cx.player() else { return };
    let (class, team, desired) =
        (p.spy.desired_disguise_class, p.spy.desired_disguise_team, p.spy.desired_disguise_target);
    let target = find_disguise_target(cx, desired, team, class);
    let max = cx.w.entity(cx.id).map_or(0.0, |e| e.max_health);
    let health = match cx.w.entity(target).filter(|_| target != 0) {
        Some(e) if cx.w.is_alive(target) && e.health > 0.0 => e.health,
        Some(_) => CLASS_DATA.get(&class).map_or(max, |c| c.max_health),
        None => f64::from(cx.w.random.random_int((max / 2.0).floor() as i32, max as i32)),
    };
    let weapon = cx.player().map_or(-1, |p| disguise_weapon(p, class, true));
    let id = cx.id;
    if let Some(p) = cx.w.tf_player_mut(id) {
        p.cond.add(tf_cond::DISGUISED, PERMANENT_CONDITION, NO_ENTITY);
        p.disguise_class = class;
        p.disguise_team = team;
        p.cond.remove(tf_cond::DISGUISING);
        p.disguise_target = target;
        p.spy.desired_disguise_target = 0;
        p.spy.disguise_health = health;
        p.spy.disguise_weapon = weapon;
        p.spy.disguise_complete_time = 0.0;
        p.spy.last_disguise_team = team;
        p.spy.last_disguise_class = class;
    }
    stealth_sound(cx, "Player.Spy_Disguise", Some(id));
}

pub fn disguise_think(cx: &mut Cx) {
    if !cx.alive() {
        return;
    }
    let t = cx.now();
    let due = cx.player().is_some_and(|p| {
        p.cond.has(tf_cond::DISGUISING) && p.spy.disguise_complete_time > 0.0 && t >= p.spy.disguise_complete_time
    });
    if due {
        complete_disguise(cx);
    }
}

pub fn kit_owner_died(cx: &mut Cx) {
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        p.disguise_team = 0;
        p.disguise_class = 0;
        p.disguise_target = 0;
        p.spy = SpyState::default();
    }
}

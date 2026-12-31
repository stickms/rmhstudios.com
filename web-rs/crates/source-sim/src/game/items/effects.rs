//! `sim/items/effects.ts`: the player state and per-tick rules unlock items need: stuns, bleeds, rage and buff
//! pulses, the charge meter and shield charge, drinks and hype, feign death, heads and revenge crits.
//!
//! Meters are the player's `meters`: 0 the charge meter, 1 rage, 2 the energy drink, 3 the item charge meter.

use super::attributes::{AttributeSet, hook_int};
use crate::constants::*;
use crate::events::SoundEvent;
use crate::game::conditions::{PERMANENT_CONDITION, tf_cond};
use crate::game::damage_info::*;
use crate::game::movement::{
    MOVE_COND_CONTROL_STUNNED, MOVE_COND_LOSER_STUNNED, MOVE_COND_PARACHUTE_ACTIVE, MOVE_COND_PARACHUTE_DEPLOYED,
    MOVE_COND_SODAPOPPER_HYPE,
};
use crate::game::player::Player;
use crate::game::rules::{GR_STATE_PREROUND, GameRules};
use crate::game::v::{js, remap_clamped};
use crate::game::weapon::Weapon;
use crate::game::world::World;
use crate::types::NO_ENTITY;

pub const TF_STUN_MOVEMENT: u32 = 1 << 0;
pub const TF_STUN_CONTROLS: u32 = 1 << 1;
pub const TF_STUN_MOVEMENT_FORWARD_ONLY: u32 = 1 << 2;
pub const TF_STUN_SPECIAL_SOUND: u32 = 1 << 3;
pub const TF_STUN_NO_EFFECTS: u32 = 1 << 5;
pub const TF_STUN_LOSER_STATE: u32 = 1 << 6;
pub const TF_STUN_BY_TRIGGER: u32 = 1 << 7;
pub const TF_STUN_SOUND: u32 = 1 << 8;
pub const TF_STUN_BOTH: u32 = TF_STUN_MOVEMENT | TF_STUN_CONTROLS;
pub const CONTROL_STUN_ANIM_TIME: f64 = 1.5;
pub const TF_BLEEDING_FREQUENCY: f64 = 0.5;
pub const TF_BLEEDING_DMG: f64 = 4.0;
pub const MELEE_NOCRIT: i32 = 0;
pub const MELEE_MINICRIT: i32 = 1;
pub const MELEE_CRIT: i32 = 2;
pub const RAGE_ON_DAMAGE_DEALT: u32 = 0x01;
pub const RAGE_ON_DAMAGE_RECEIVED: u32 = 0x02;
pub const RAGE_ON_BURN_DAMAGE_DEALT: u32 = 0x08;
/// `(flags, scale, pulses)` by buff type.
pub const RAGE_BUFF_TYPES: [(u32, f64, f64); 7] = [
    (0, 0.0, 10.0),
    (RAGE_ON_DAMAGE_DEALT, 1.0, 10.0),
    (RAGE_ON_DAMAGE_DEALT, 1.0, 10.0),
    (RAGE_ON_DAMAGE_DEALT, 1.25, 10.0),
    (0x04, 1.0, 10.0),
    (RAGE_ON_BURN_DAMAGE_DEALT, 1.0, 10.0),
    (0x10, 1.0, 10.0),
];
pub const RAGE_BUFF_RADIUS: f64 = 450.0;
pub const RAGE_BUFF_PULSE_DURATION: f64 = 1.2;
pub const PYRO_RAGE_COOLDOWN: f64 = 0.5 + 0.1;
pub const ENERGY_DRINK_CONSUME_RATE: f64 = 12.5;
pub const ENERGY_DRINK_REGEN_RATE: f64 = 3.3;
pub const DEMO_CHARGE_REGEN_RATE: f64 = 8.3;
pub const DEMO_CHARGE_DRAIN_TIME: f64 = 1.5;
pub const DEMO_CHARGE_YAW_CAP: f64 = 0.45;
pub const FEIGN_DEATH_SPEED_DURATION: f64 = 3.0;
pub const FEIGN_DEATH_ACTIVATE_DAMAGE_SCALE: f64 = 0.25;
pub const FEIGN_DEATH_DAMAGE_SCALE: f64 = 0.35;
pub const STEALTH_DAMAGE_REDUCTION: f64 = 0.8;
pub const MAX_DECAPITATIONS: i32 = 4;

const EXPIRES_FAST: [usize; 5] = [tf_cond::BURNING, tf_cond::URINE, tf_cond::BLEEDING, tf_cond::MAD_MILK, tf_cond::GAS];
pub const DEBUFF_CONDS: [usize; 5] = EXPIRES_FAST;

/// Weapon ids the player rules look items up by.
pub mod wid {
    pub const SNIPERRIFLE: i32 = 17;
    pub const MINIGUN: i32 = 18;
    pub const PIPEBOMBLAUNCHER: i32 = 24;
    pub const FLAMETHROWER: i32 = 25;
    pub const MEDIGUN: i32 = 50;
    pub const INVIS: i32 = 57;
    pub const FLAREGUN: i32 = 58;
    pub const LUNCHBOX: i32 = 59;
    pub const JAR: i32 = 60;
    pub const COMPOUND_BOW: i32 = 61;
    pub const BUFF_ITEM: i32 = 62;
    pub const SWORD: i32 = 64;
    pub const SENTRY_REVENGE: i32 = 69;
    pub const SNIPERRIFLE_DECAP: i32 = 77;
    pub const FLAREGUN_REVENGE: i32 = 84;
    pub const PEP_BRAWLER_BLASTER: i32 = 85;
    pub const CANNON: i32 = 91;
    pub const SNIPERRIFLE_CLASSIC: i32 = 99;
    pub const JAR_GAS: i32 = 107;
}

#[derive(Clone, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct StunRecord {
    pub attacker: i32,
    pub duration: f64,
    pub expire_time: f64,
    pub start_fade_time: f64,
    /// 0 to 255.
    pub amount: f64,
    pub flags: u32,
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct BleedRecord {
    pub attacker: i32,
    /// The weapon, by its owner and defindex.
    pub weapon: Option<(i32, i32)>,
    pub next_time: f64,
    pub remove_time: f64,
    pub damage: f64,
    pub permanent: bool,
    pub custom_kill: i32,
}

#[derive(Clone, Copy, Debug, Default, serde::Serialize, serde::Deserialize)]
pub struct RageBuffSlot {
    pub buff_type: usize,
    pub pulse_count: f64,
    pub next_pulse_time: f64,
}

/// What unlock items keep on a player.
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct UnlockState {
    pub stuns: Vec<StunRecord>,
    pub stun_index: i32,
    pub bleeds: Vec<BleedRecord>,
    pub decapitations: i32,
    pub revenge_crits: i32,
    pub next_melee_crit: i32,
    pub melee_crit_clear_time: f64,
    pub post_shield_charge: bool,
    pub charge_end_time: f64,
    pub rage_slots: [RageBuffSlot; 2],
    pub rage_draining: bool,
    pub next_rage_earn_time: f64,
    pub feign_death_ready: bool,
    pub feign_death_end: f64,
    pub marked_target: i32,
    pub pee_attacker: i32,
    pub water_exit_time: f64,
    pub was_in_water: bool,
    pub razorback_broken: bool,
    pub shield_impacted: bool,
    pub phase_damage: f64,
    pub was_phased: bool,
    pub max_health_bonus: f64,
    pub max_health_bonus_end: f64,
}

impl Default for UnlockState {
    fn default() -> Self {
        Self {
            stuns: Vec::new(),
            stun_index: -1,
            bleeds: Vec::new(),
            decapitations: 0,
            revenge_crits: 0,
            next_melee_crit: MELEE_NOCRIT,
            melee_crit_clear_time: 0.0,
            post_shield_charge: false,
            charge_end_time: 0.0,
            rage_slots: Default::default(),
            rage_draining: false,
            next_rage_earn_time: 0.0,
            feign_death_ready: false,
            feign_death_end: 0.0,
            marked_target: NO_ENTITY,
            pee_attacker: NO_ENTITY,
            water_exit_time: 0.0,
            was_in_water: false,
            razorback_broken: false,
            shield_impacted: false,
            phase_damage: 0.0,
            was_phased: false,
            max_health_bonus: 0.0,
            max_health_bonus_end: 0.0,
        }
    }
}

impl UnlockState {
    /// The private record's `unlockState`.
    pub fn pack(&self) -> u32 {
        (self.decapitations.min(255) as u32 & 0xff)
            | ((self.revenge_crits.min(63) as u32 & 0x3f) << 8)
            | ((self.next_melee_crit as u32 & 3) << 14)
            | (u32::from(self.feign_death_ready) << 16)
            | (u32::from(self.razorback_broken) << 17)
            | (u32::from(self.rage_draining) << 18)
    }

    /// The other way round, for a client that predicts.
    pub fn unpack(&mut self, of: u32) {
        self.decapitations = (of & 0xff) as _;
        self.revenge_crits = (of >> 8 & 0x3f) as _;
        self.next_melee_crit = (of >> 14 & 3) as _;
        self.feign_death_ready = of & 1 << 16 != 0;
        self.razorback_broken = of & 1 << 17 != 0;
        self.rage_draining = of & 1 << 18 != 0;
    }

    fn active_stun(&self) -> Option<&StunRecord> {
        usize::try_from(self.stun_index).ok().and_then(|i| self.stuns.get(i))
    }
}

// ── Helpers ─────────────────────────────────────────────────────────────────

/// Weapon_OwnsThisID: the slot it is in.
pub fn owns_weapon_id(p: &Player, id: i32) -> Option<usize> {
    p.weapons.iter().position(|w| w.as_ref().is_some_and(|w| w.stats.weapon_id == id))
}

fn weapon_of(p: &Player, id: i32) -> Option<&Weapon> {
    owns_weapon_id(p, id).and_then(|s| p.weapons[s].as_ref())
}

/// A worn weapon-slot item by item class.
pub fn worn_item<'a>(p: &'a Player, item_class: &str) -> Option<&'a AttributeSet> {
    p.worn_attributes.iter().find(|a| a.item_class == item_class)
}

pub fn has_demo_shield(p: &Player) -> bool {
    worn_item(p, "tf_wearable_demoshield").is_some()
}

// ── Stuns ───────────────────────────────────────────────────────────────────

/// SDK: StunPlayer. `reduction` 0 to 1 slows movement.
pub fn stun_player(w: &mut World, id: i32, time: f64, reduction: f64, flags: u32, attacker: Option<i32>) {
    let t = w.curtime;
    let Some(p) = w.tf_player_mut(id) else { return };
    if p.unlock.stuns.len() + 1 >= 250 {
        return;
    }
    if p.cond.has(tf_cond::PHASE) || p.cond.has(tf_cond::MEGAHEAL) {
        return;
    }
    if p.cond.has(tf_cond::INVULNERABLE_HIDE_UNLESS_DAMAGED) {
        return;
    }
    let amount = remap_clamped(reduction, 0.0, 1.0, 0.0, 255.0);
    let mut stomp = false;
    let cur = p.unlock.active_stun().cloned();
    if p.cond.has(tf_cond::STUNNED) {
        if let Some(cur) = &cur {
            if amount > cur.amount || flags & TF_STUN_CONTROLS != 0 || flags & TF_STUN_LOSER_STATE != 0 {
                stomp = true;
            } else if t + time < cur.expire_time {
                return;
            }
        }
    } else if cur.is_some() {
        // Something removed the condition: start over.
        p.unlock.stuns.clear();
        p.unlock.stun_index = -1;
        return;
    }
    p.unlock.stuns.push(StunRecord {
        attacker: attacker.unwrap_or(NO_ENTITY),
        duration: time,
        expire_time: t + time,
        start_fade_time: t + time,
        amount,
        flags,
    });
    let idx = p.unlock.stuns.len() - 1;
    if !(stomp || cur.is_none()) {
        return;
    }
    let old_amount = cur.map_or(0.0, |c| c.amount);
    p.unlock.stun_index = idx as i32;
    let rec = &mut p.unlock.stuns[idx];
    if old_amount > amount {
        rec.amount = old_amount;
    }
    if rec.flags & TF_STUN_CONTROLS != 0 {
        rec.expire_time += CONTROL_STUN_ANIM_TIME;
    }
    rec.start_fade_time = t + rec.duration;
    let (rflags, by) = (rec.flags, rec.attacker);
    if rflags & (TF_STUN_CONTROLS | TF_STUN_LOSER_STATE) != 0 {
        p.cond.remove(tf_cond::TAUNTING);
        // A control stun ends a shield charge.
        if p.cond.has(tf_cond::SHIELD_CHARGE) {
            p.meters[0] = 0.0;
            p.cond.remove(tf_cond::SHIELD_CHARGE);
        }
    }
    p.cond.add(tf_cond::STUNNED, PERMANENT_CONDITION, by);
    if rflags & (TF_STUN_SOUND | TF_STUN_SPECIAL_SOUND | TF_STUN_CONTROLS | TF_STUN_LOSER_STATE) != 0 {
        let name = if rflags & TF_STUN_SPECIAL_SOUND != 0 { "TFPlayer.StunImpactRange" } else { "TFPlayer.StunImpact" };
        w.emit_sound(SoundEvent { name: name.into(), entity: id, ..Default::default() });
    }
}

/// GetAmountStunned (0 to 1).
pub fn amount_stunned(p: &Player, flags: u32, now: f64) -> f64 {
    match p.unlock.active_stun() {
        Some(s) if p.cond.has(tf_cond::STUNNED) && flags & s.flags != 0 && s.expire_time > now => {
            s.amount.clamp(0.0, 255.0) / 255.0
        }
        _ => 0.0,
    }
}

fn stunned_with(p: &Player, flag: u32) -> bool {
    p.cond.has(tf_cond::STUNNED) && p.unlock.active_stun().is_some_and(|s| s.flags & flag != 0)
}

pub fn is_control_stunned(p: &Player) -> bool {
    stunned_with(p, TF_STUN_CONTROLS)
}

pub fn is_loser_state_stunned(p: &Player) -> bool {
    stunned_with(p, TF_STUN_LOSER_STATE)
}

pub fn is_stunned_by_trigger(p: &Player) -> bool {
    stunned_with(p, TF_STUN_BY_TRIGGER)
}

/// Expires the active stun, then applies the strongest left.
fn stun_think(w: &mut World, id: i32) {
    let t = w.curtime;
    let Some(p) = w.tf_player_mut(id) else { return };
    if !p.cond.has(tf_cond::STUNNED) {
        if !p.unlock.stuns.is_empty() {
            p.unlock.stuns.clear();
            p.unlock.stun_index = -1;
        }
        return;
    }
    let Some(expire) = p.unlock.active_stun().map(|s| s.expire_time) else {
        p.cond.remove(tf_cond::STUNNED);
        return;
    };
    if t <= expire {
        return;
    }
    p.unlock.stuns.remove(p.unlock.stun_index as usize);
    p.unlock.stun_index = -1;
    if p.unlock.stuns.is_empty() {
        p.cond.remove(tf_cond::STUNNED);
        return;
    }
    let mut strongest = 0;
    for i in 1..p.unlock.stuns.len() {
        if p.unlock.stuns[i].amount > p.unlock.stuns[strongest].amount {
            strongest = i;
        }
    }
    p.unlock.stun_index = strongest as i32;
}

// ── Bleeding ────────────────────────────────────────────────────────────────

/// SDK: MakeBleed. `weapon` is its owner and defindex.
#[allow(clippy::too_many_arguments)]
pub fn make_bleed(
    w: &mut World,
    victim: i32,
    attacker: i32,
    weapon: Option<(i32, i32)>,
    time: f64,
    damage: f64,
    permanent: bool,
    custom_kill: i32,
) {
    if !w.is_alive(victim) {
        return;
    }
    let expire = w.curtime + time;
    let Some(p) = w.tf_player_mut(victim) else { return };
    for b in &mut p.unlock.bleeds {
        if b.attacker == attacker && b.weapon == weapon && expire > b.remove_time {
            b.remove_time = expire;
            return;
        }
    }
    // The first tick is at once: the SDK seeds the next one with the duration.
    p.unlock.bleeds.push(BleedRecord {
        attacker,
        weapon,
        next_time: time,
        remove_time: expire,
        damage,
        permanent,
        custom_kill,
    });
    if !p.cond.has(tf_cond::BLEEDING) {
        p.cond.add(tf_cond::BLEEDING, PERMANENT_CONDITION, attacker);
    }
}

fn bleed_think(w: &mut World, rules: &mut GameRules, id: i32) {
    let t = w.curtime;
    let Some(p) = w.tf_player_mut(id) else { return };
    if !p.cond.has(tf_cond::BLEEDING) {
        p.unlock.bleeds.clear();
        return;
    }
    let mut i = p.unlock.bleeds.len() as isize - 1;
    loop {
        let Some(p) = w.tf_player_mut(id) else { return };
        if i < 0 || i as usize >= p.unlock.bleeds.len() {
            break;
        }
        let at = i as usize;
        i -= 1;
        let b = &mut p.unlock.bleeds[at];
        if t >= b.remove_time && !b.permanent {
            p.unlock.bleeds.swap_remove(at);
            continue;
        }
        if t < b.next_time {
            continue;
        }
        b.next_time = t + TF_BLEEDING_FREQUENCY;
        let b = b.clone();
        let weapon = b.weapon.and_then(|(owner, defindex)| {
            let x = w.tf_player(owner)?.weapons.iter().flatten().find(|x| x.stats.defindex == defindex)?;
            Some((x.stats.weapon_id, defindex, x.stats.kill_icon.clone()))
        });
        let Some(position) = w.entity(id).map(|e| e.world_space_center()) else { return };
        let (weapon_id, weapon_def_index, kill_icon) = weapon.unwrap_or((0, -1, "bleed_kill".into()));
        let info = DamageInfo {
            attacker: b.attacker,
            inflictor: b.attacker,
            weapon_id,
            weapon_def_index,
            kill_icon,
            damage: b.damage,
            damage_type: DMG_SLASH,
            custom_kill: b.custom_kill,
            position,
            ..Default::default()
        };
        w.apply_damage(rules, id, &info);
        if !w.is_alive(id) || w.tf_player(id).is_some_and(|p| p.unlock.bleeds.is_empty()) {
            break;
        }
    }
    let alive = w.is_alive(id);
    if let Some(p) = w.tf_player_mut(id)
        && p.unlock.bleeds.is_empty()
        && alive
    {
        p.cond.remove(tf_cond::BLEEDING);
    }
}

const DMG_SLASH: u32 = 1 << 2;

// ── Rage ────────────────────────────────────────────────────────────────────

pub fn rage_buff_type(p: &Player) -> usize {
    hook_int(p.hook_player("set_buff_type", 0.0)).max(0.0) as usize
}

pub fn set_rage_meter(p: &mut Player, val: f64, now: f64) {
    if !p.cond.has(tf_cond::SNIPERCHARGE_RAGE_BUFF) && p.player_class != TF_CLASS_SPY {
        if p.unlock.rage_draining {
            return;
        }
        if val > p.meters[1] && now < p.unlock.next_rage_earn_time {
            return;
        }
    }
    p.meters[1] = js::fround(js::min(val, 100.0));
}

pub fn handle_rage_gain(w: &mut World, id: i32, flags: u32, damage: f64, inverse_scale: f64) {
    let now = w.curtime;
    let alive = w.is_alive(id);
    let Some(p) = w.tf_player_mut(id) else { return };
    if !alive {
        return;
    }
    let item = match p.player_class {
        TF_CLASS_SOLDIER => weapon_of(p, wid::BUFF_ITEM),
        TF_CLASS_PYRO => weapon_of(p, wid::FLAMETHROWER),
        _ => None,
    };
    if let Some(x) = item {
        let kind = hook_int(p.hook_weapon(x, true, "set_buff_type", 0.0));
        if kind > 0.0
            && let Some(&(f, scale, _)) = RAGE_BUFF_TYPES.get(kind as usize)
            && f & flags != 0
        {
            set_rage_meter(p, p.meters[1] + scale * (damage / inverse_scale), now);
        }
    }
    if hook_int(p.hook_player("generate_rage_on_dmg", 0.0)) != 0.0
        && flags & RAGE_ON_DAMAGE_DEALT != 0
        && p.player_class == TF_CLASS_HEAVYWEAPONS
    {
        set_rage_meter(p, p.meters[1] + 0.22 * (damage / inverse_scale), now);
    }
}

/// g_SoldierBuffAttributeIDToConditionMap.
fn buff_cond(kind: usize) -> Option<usize> {
    [
        tf_cond::OFFENSEBUFF,
        tf_cond::DEFENSEBUFF,
        tf_cond::REGENONDAMAGEBUFF,
        tf_cond::NOHEALINGDAMAGEBUFF,
        tf_cond::CRITBOOSTED_RAGE_BUFF,
        tf_cond::SNIPERCHARGE_RAGE_BUFF,
    ]
    .get(kind.checked_sub(1)?)
    .copied()
}

pub fn activate_rage_buff(w: &mut World, id: i32, buff_type: usize) {
    let now = w.curtime;
    let Some(p) = w.tf_player_mut(id) else { return };
    if p.meters[1] < 100.0 && buff_type != 6 {
        return;
    }
    let Some(&(_, _, base)) = RAGE_BUFF_TYPES.get(buff_type).filter(|_| buff_type > 0) else {
        reset_rage_system(p);
        return;
    };
    let mut pulses = p.hook_player("mod_buff_duration", base);
    if buff_type == 6 {
        pulses *= p.meters[1] / 100.0;
    }
    p.unlock.rage_draining = true;
    p.unlock.rage_slots[0] = RageBuffSlot { buff_type, pulse_count: pulses.trunc(), next_pulse_time: now + 1.0 };
    pulse_rage_buff(w, id, buff_type);
}

fn pulse_rage_buff(w: &mut World, id: i32, buff_type: usize) {
    let Some(cond) = buff_cond(buff_type) else { return };
    let (Some(p), Some(e)) = (w.tf_player(id), w.entity(id)) else { return };
    let radius = p.hook_player("mod_soldier_buff_range", RAGE_BUFF_RADIUS);
    let r2 = radius * radius;
    let (team, origin) = (e.team, e.origin);
    let own_only = cond == tf_cond::CRITBOOSTED_RAGE_BUFF || cond == tf_cond::SNIPERCHARGE_RAGE_BUFF;
    for o in w.ids() {
        let Some(oe) = w.entity(o) else { continue };
        let (oteam, oorigin) = (oe.team, oe.origin);
        let alive = w.is_alive(o);
        let Some(t) = w.tf_player_mut(o) else { continue };
        if !alive || oteam != team || (o != id && own_only) {
            continue;
        }
        if t.cond.has(tf_cond::DISGUISED) && t.disguise_team != team {
            continue;
        }
        if t.cond.has(tf_cond::STEALTHED) {
            continue;
        }
        let d = oorigin - origin;
        if d.x * d.x + d.y * d.y + d.z * d.z > r2 {
            continue;
        }
        t.cond.add(cond, RAGE_BUFF_PULSE_DURATION, id);
        // The Concheror's buff carries the speed boost.
        if cond == tf_cond::REGENONDAMAGEBUFF {
            t.cond.add(tf_cond::SPEED_BOOST, RAGE_BUFF_PULSE_DURATION, id);
        }
    }
}

pub fn reset_rage_system(p: &mut Player) {
    p.meters[1] = 0.0;
    p.unlock.rage_draining = false;
    p.unlock.next_rage_earn_time = 0.0;
    p.unlock.rage_slots = Default::default();
}

fn rage_think(w: &mut World, id: i32, dt: f64) {
    let t = w.curtime;
    let Some(p) = w.tf_player_mut(id) else { return };
    if p.unlock.rage_draining {
        let kind = rage_buff_type(p);
        let pulses = RAGE_BUFF_TYPES.get(kind).map_or(0.0, |k| p.hook_player("mod_buff_duration", k.2));
        if pulses > 0.0 {
            p.meters[1] = js::fround(p.meters[1] - dt * (100.0 / pulses));
            if p.meters[1] <= 0.0 {
                p.meters[1] = 0.0;
                p.unlock.rage_draining = false;
                if buff_cond(kind) == Some(tf_cond::CRITBOOSTED_RAGE_BUFF) {
                    p.unlock.next_rage_earn_time = t + PYRO_RAGE_COOLDOWN;
                }
            }
        } else {
            reset_rage_system(p);
        }
    }
    for i in 0..2 {
        let Some(p) = w.tf_player_mut(id) else { return };
        let s = &mut p.unlock.rage_slots[i];
        if t > s.next_pulse_time && s.pulse_count > 0.0 {
            s.next_pulse_time += 1.0;
            s.pulse_count -= 1.0;
            let kind = s.buff_type;
            pulse_rage_buff(w, id, kind);
        }
    }
}

// ── Scout drinks, hype, heads ───────────────────────────────────────────────

pub fn set_temporary_max_health_bonus(w: &mut World, id: i32, amount: f64, duration: f64) {
    let now = w.curtime;
    let Some(p) = w.tf_player_mut(id) else { return };
    p.unlock.max_health_bonus = amount;
    p.unlock.max_health_bonus_end = now + duration;
    recompute_max_health(w, id);
}

pub fn recompute_max_health(w: &mut World, id: i32) {
    let Some(max) = w.tf_player(id).map(Player::compute_max_health) else { return };
    if let Some(e) = w.entity_mut(id) {
        e.max_health = max;
    }
}

pub fn unlock_max_health_bonus(p: &Player) -> f64 {
    p.unlock.max_health_bonus + sword_health_mod(p)
}

fn sword_with_heads(p: &Player) -> Option<&Weapon> {
    if p.player_class != TF_CLASS_DEMOMAN {
        return None;
    }
    let x = weapon_of(p, wid::SWORD)?;
    (hook_int(p.hook_weapon(x, true, "decapitate_type", 0.0)) != 0.0).then_some(x)
}

pub fn sword_health_mod(p: &Player) -> f64 {
    sword_with_heads(p).map_or(0.0, |_| f64::from(p.unlock.decapitations.min(MAX_DECAPITATIONS)) * 15.0)
}

pub fn sword_speed_mod(p: &Player) -> f64 {
    sword_with_heads(p).map_or(1.0, |_| 1.0 + f64::from(p.unlock.decapitations.min(4)) * 0.08)
}

fn phase_think(w: &mut World, id: i32) {
    let alive = w.is_alive(id);
    let Some(p) = w.tf_player_mut(id) else { return };
    let phased = p.cond.has(tf_cond::PHASE);
    let mut slow = 0.0;
    if p.unlock.was_phased && !phased {
        if p.unlock.phase_damage > 0.0 && alive {
            slow = remap_clamped(p.unlock.phase_damage, 10.0, 200.0, 0.25, 0.5);
        }
        p.unlock.phase_damage = 0.0;
    }
    p.unlock.was_phased = phased;
    if slow > 0.0 {
        stun_player(w, id, 5.0, slow, TF_STUN_MOVEMENT | TF_STUN_SOUND, Some(id));
    }
}

pub fn is_hype_buffed(p: &Player) -> bool {
    p.cond.has(tf_cond::SODAPOPPER_HYPE)
}

pub fn activate_soda_popper_hype(p: &mut Player) {
    if !is_hype_buffed(p) && p.mv.scout_hype >= 100.0 {
        p.cond.add(tf_cond::SODAPOPPER_HYPE, PERMANENT_CONDITION, NO_ENTITY);
    }
}

pub fn set_scout_hype_meter(p: &mut Player, val: f64) {
    if !is_hype_buffed(p) {
        p.mv.scout_hype = val.clamp(0.0, 100.0);
    }
}

fn can_have_revenge_crits(p: &Player, x: Option<&Weapon>) -> bool {
    x.is_some_and(|x| {
        x.stats.weapon_id == wid::SENTRY_REVENGE
            || x.stats.weapon_id == wid::FLAREGUN_REVENGE
            || hook_int(p.hook_weapon(x, false, "sapper_kills_collect_crits", 0.0)) != 0.0
    })
}

pub fn set_revenge_crits(p: &mut Player, val: i32) {
    p.unlock.revenge_crits = val.clamp(0, 35);
    if can_have_revenge_crits(p, p.active_weapon()) {
        if p.unlock.revenge_crits > 0 && !p.cond.has(tf_cond::CRITBOOSTED) {
            p.cond.add(tf_cond::CRITBOOSTED, PERMANENT_CONDITION, NO_ENTITY);
        } else if p.unlock.revenge_crits == 0 {
            p.cond.remove(tf_cond::CRITBOOSTED);
        }
    }
}

fn energy_drink_think(p: &mut Player, dt: f64) {
    if p.player_class != TF_CLASS_SCOUT {
        return;
    }
    if is_hype_buffed(p) {
        p.mv.scout_hype -= dt * (ENERGY_DRINK_CONSUME_RATE * 0.75);
        if p.mv.scout_hype <= 0.0 {
            p.mv.scout_hype = 0.0;
            p.cond.remove(tf_cond::SODAPOPPER_HYPE);
        }
    }
    if p.cond.has(tf_cond::PHASE) || p.cond.has(tf_cond::ENERGY_BUFF) {
        p.meters[2] = js::fround(p.meters[2] - dt * ENERGY_DRINK_CONSUME_RATE);
        if p.meters[2] <= 0.0 {
            p.meters[2] = 0.0;
            p.cond.remove(tf_cond::PHASE);
            p.cond.remove(tf_cond::ENERGY_BUFF);
        }
    } else if p.meters[2] < 100.0 {
        p.meters[2] = js::fround(p.meters[2] + dt * ENERGY_DRINK_REGEN_RATE);
        if owns_weapon_id(p, wid::LUNCHBOX).is_some() {
            // A full drink resets the meter when something replenished the grenade.
            if p.meters[2] < 100.0 && p.ammo[5] == p.max_ammo[5] {
                p.meters[2] = 100.0;
            }
        } else if p.meters[2] >= 100.0 {
            p.meters[2] = 100.0;
        }
    }
}

// ── Shield charge ───────────────────────────────────────────────────────────

fn charge_think(p: &mut Player, dt: f64, t: f64) {
    if p.player_class != TF_CLASS_DEMOMAN {
        return;
    }
    if p.cond.has(tf_cond::SHIELD_CHARGE) {
        let drain = p.hook_player("mod_charge_time", DEMO_CHARGE_DRAIN_TIME);
        p.meters[0] = js::fround(p.meters[0] - dt * (100.0 / drain));
        if p.meters[0] <= 0.0 {
            p.meters[0] = 0.0;
            p.cond.remove(tf_cond::SHIELD_CHARGE);
        }
    } else if p.meters[0] < 100.0 {
        let regen = js::max(p.hook_player("charge_recharge_rate", DEMO_CHARGE_REGEN_RATE), 1.0);
        p.meters[0] = js::fround(js::min(100.0, p.meters[0] + dt * regen));
    }
    if p.cond.has(tf_cond::SHIELD_CHARGE) || p.unlock.post_shield_charge {
        if p.unlock.post_shield_charge && t - p.unlock.charge_end_time >= 0.3 {
            p.cond.remove(tf_cond::CRITBOOSTED_DEMO_CHARGE);
            p.unlock.post_shield_charge = false;
        } else if p.cond.has(tf_cond::SHIELD_CHARGE)
            && p.meters[0] < 75.0
            && !p.cond.has(tf_cond::CRITBOOSTED_DEMO_CHARGE)
        {
            p.cond.add(tf_cond::CRITBOOSTED_DEMO_CHARGE, PERMANENT_CONDITION, NO_ENTITY);
        }
    }
    if p.unlock.melee_crit_clear_time > 0.0 && t >= p.unlock.melee_crit_clear_time {
        remove_melee_crit(p);
    }
}

pub fn remove_melee_crit(p: &mut Player) {
    p.unlock.next_melee_crit = MELEE_NOCRIT;
    p.unlock.post_shield_charge = false;
    p.unlock.melee_crit_clear_time = 0.0;
    p.cond.remove(tf_cond::CRITBOOSTED_DEMO_CHARGE);
}

pub fn calc_charge_crit(p: &mut Player, force: bool, now: f64) {
    let meter = p.meters[0];
    let tide_turner = hook_int(p.hook_player("lose_demo_charge_on_damage_when_charging", 0.0)) != 0.0;
    if tide_turner && meter <= 75.0 {
        p.unlock.next_melee_crit = MELEE_MINICRIT;
    } else if meter <= 40.0 || force {
        p.unlock.next_melee_crit = MELEE_CRIT;
    } else if meter <= 75.0 {
        p.unlock.next_melee_crit = MELEE_MINICRIT;
    }
    p.unlock.melee_crit_clear_time = now + 0.3;
}

pub fn try_shield_charge(w: &mut World, rules: &GameRules, id: i32) -> bool {
    let team = w.entity(id).map_or(0, |e| e.team);
    let Some(p) = w.tf_player_mut(id) else { return false };
    if !has_demo_shield(p) || rules.state == GR_STATE_PREROUND || rules.is_humiliated(team) {
        return false;
    }
    if p.cond.has(tf_cond::STUNNED) || p.cond.has(tf_cond::TAUNTING) || p.meters[0] != 100.0 {
        return false;
    }
    let time = p.hook_player("mod_charge_time", DEMO_CHARGE_DRAIN_TIME);
    p.cond.add(tf_cond::SHIELD_CHARGE, time, NO_ENTITY);
    p.charge_yaw = p.eye_angles.y;
    p.unlock.shield_impacted = false;
    for c in DEBUFF_CONDS {
        p.cond.remove(c);
    }
    if !p.cond.has(tf_cond::BURNING) {
        p.afterburn_duration = 0.0;
    }
    w.emit_sound(SoundEvent { name: "DemoCharge.Charging".into(), entity: id, ..Default::default() });
    true
}

/// EndClassSpecialSkill.
pub fn end_class_special_skill(w: &mut World, id: i32) {
    let alive = w.is_alive(id);
    let Some(p) = w.tf_player(id) else { return };
    if !alive || p.player_class != TF_CLASS_DEMOMAN || owns_weapon_id(p, wid::PIPEBOMBLAUNCHER).is_some() {
        return;
    }
    end_shield_charge_by_attack(w, id);
}

pub fn end_shield_charge_by_attack(w: &mut World, id: i32) {
    let now = w.curtime;
    let Some(p) = w.tf_player_mut(id) else { return };
    if !p.cond.has(tf_cond::SHIELD_CHARGE) {
        return;
    }
    if worn_item(p, "tf_wearable_demoshield").is_some_and(|s| s.apply("attack_not_cancel_charge", 0.0) > 0.0) {
        return;
    }
    calc_charge_crit(p, false, now);
    p.meters[0] = 0.0;
    p.cond.remove(tf_cond::SHIELD_CHARGE);
}

pub fn charge_yaw_cap(p: &Player) -> f64 {
    p.hook_player("charge_turn_control", DEMO_CHARGE_YAW_CAP)
        * remap_clamped(TICK_INTERVAL, TICK_INTERVAL * 0.2, TICK_INTERVAL * 2.0, 0.25, 2.0)
}

/// The charge's turn limit on a command's yaw.
pub fn unlock_pre_command(p: &mut Player, yaw: &mut f64) {
    if p.cond.has(tf_cond::SHIELD_CHARGE) {
        let cap = charge_yaw_cap(p);
        let mut d = *yaw - p.charge_yaw;
        d -= 360.0 * js::round(d / 360.0);
        *yaw = p.charge_yaw + d.clamp(-cap, cap);
    }
    p.charge_yaw = *yaw;
}

/// An attack while drinking Crit-a-Cola marks the attacker.
pub fn on_attack(p: &mut Player) {
    if p.cond.has(tf_cond::ENERGY_BUFF) {
        let t = p.hook_player("mod_mark_attacker_for_death", 1.0);
        if t > 1.0 {
            p.cond.add(tf_cond::MARKEDFORDEATH_SILENT, t, NO_ENTITY);
        }
    }
}

// ── Per tick ────────────────────────────────────────────────────────────────

pub fn unlock_think(w: &mut World, rules: &mut GameRules, id: i32, dt: f64) {
    let t = w.curtime;
    let Some(p) = w.tf_player_mut(id) else { return };
    // Healers wash debuffs off faster.
    let healers = p.healers.len() as f64;
    if healers > 0.0 {
        for c in EXPIRES_FAST {
            if c == tf_cond::BURNING || !p.cond.has(c) {
                continue;
            }
            let rem = p.cond.remaining[c];
            if rem < 0.0 {
                continue;
            }
            let extra = if c == tf_cond::URINE { healers * dt } else { healers * dt * 4.0 };
            p.cond.remaining[c] = js::max(rem - extra, 1e-6);
        }
        for b in &mut p.unlock.bleeds {
            b.remove_time -= 2.0 * dt;
        }
    }
    // Water washes off jarate, milk and gas.
    if p.mv.water_level >= WL_WAIST {
        p.cond.remove(tf_cond::URINE);
        p.cond.remove(tf_cond::MAD_MILK);
        p.cond.remove(tf_cond::GAS);
    }
    if p.unlock.was_in_water && p.mv.water_level == 0 {
        p.unlock.water_exit_time = t;
    }
    p.unlock.was_in_water = p.mv.water_level > 0;
    if p.mv.flags & FL_ONGROUND != 0 {
        p.mv.conds &= !(MOVE_COND_PARACHUTE_ACTIVE | MOVE_COND_PARACHUTE_DEPLOYED);
        p.cond.remove(tf_cond::PARACHUTE_ACTIVE);
        p.cond.remove(tf_cond::PARACHUTE_DEPLOYED);
    } else {
        if p.mv.conds & MOVE_COND_PARACHUTE_ACTIVE != 0 {
            p.cond.add(tf_cond::PARACHUTE_ACTIVE, PERMANENT_CONDITION, NO_ENTITY);
        } else {
            p.cond.remove(tf_cond::PARACHUTE_ACTIVE);
        }
        if p.mv.conds & MOVE_COND_PARACHUTE_DEPLOYED != 0 {
            p.cond.add(tf_cond::PARACHUTE_DEPLOYED, PERMANENT_CONDITION, NO_ENTITY);
        }
    }
    if p.cond.has(tf_cond::FEIGN_DEATH) && p.unlock.feign_death_end < t {
        p.cond.remove(tf_cond::FEIGN_DEATH);
    }
    if p.unlock.max_health_bonus != 0.0 && t >= p.unlock.max_health_bonus_end {
        p.unlock.max_health_bonus = 0.0;
        recompute_max_health(w, id);
    }
    phase_think(w, id);
    stun_think(w, id);
    bleed_think(w, rules, id);
    if !w.is_alive(id) {
        return;
    }
    rage_think(w, id, dt);
    if let Some(p) = w.tf_player_mut(id) {
        energy_drink_think(p, dt);
        charge_think(p, dt, t);
    }
    item_charge_meter_think(w, id, dt);
}

fn item_charge_meter_think(w: &mut World, id: i32, dt: f64) {
    let Some(p) = w.tf_player_mut(id) else { return };
    if let Some(razor) = worn_item(p, "tf_wearable_razorback") {
        let kind = hook_int(razor.apply("item_meter_charge_type", 0.0));
        let rate = razor.apply("item_meter_charge_rate", 0.0);
        if (kind == 1.0 || kind == 3.0) && rate != 0.0 && p.meters[3] < 100.0 {
            p.meters[3] = js::fround(js::min(100.0, p.meters[3] + (dt * 100.0) / rate));
            if p.meters[3] >= 100.0 {
                p.unlock.razorback_broken = false;
            }
        }
        return;
    }
    let food = if p.player_class == TF_CLASS_HEAVYWEAPONS { owns_weapon_id(p, wid::LUNCHBOX) } else { None };
    let (slot, gas) = match food {
        Some(s) => (s, false),
        None => match owns_weapon_id(p, wid::JAR_GAS) {
            Some(s) => (s, true),
            None => return,
        },
    };
    let Some(x) = &p.weapons[slot] else { return };
    let kind = hook_int(p.hook_weapon(x, true, "item_meter_charge_type", 0.0));
    let rate = p.hook_weapon(x, true, "item_meter_charge_rate", 0.0);
    if (kind == 1.0 || kind == 3.0) && rate != 0.0 && p.meters[3] < 100.0 {
        let mult = if gas { p.hook_weapon(x, true, "mult_item_meter_charge_rate", 1.0) } else { 1.0 };
        let ammo = x.stats.ammo_type;
        p.meters[3] = js::fround(js::min(100.0, p.meters[3] + (dt * 100.0 * mult) / rate));
        if p.meters[3] >= 100.0 {
            p.give_ammo(1.0, ammo);
        }
    }
}

/// `unlockMoveInputs`: the conditions the items own, and the stun's numbers into the movement state.
pub fn unlock_move_inputs(p: &mut Player, now: f64) -> u32 {
    let mut conds = 0;
    if is_control_stunned(p) {
        conds |= MOVE_COND_CONTROL_STUNNED;
    }
    if is_loser_state_stunned(p) {
        conds |= MOVE_COND_LOSER_STUNNED;
    }
    if p.cond.has(tf_cond::SODAPOPPER_HYPE) {
        conds |= MOVE_COND_SODAPOPPER_HYPE;
    }
    p.mv.stun_amount = amount_stunned(p, TF_STUN_MOVEMENT, now);
    p.mv.stun_forward_only = stunned_with(p, TF_STUN_MOVEMENT_FORWARD_ONLY);
    conds
}

pub fn burn_kill_type(weapon_id: Option<i32>) -> i32 {
    match weapon_id {
        Some(wid::FLAREGUN) => TF_DMG_CUSTOM_BURNING_FLARE,
        Some(wid::COMPOUND_BOW) => TF_DMG_CUSTOM_BURNING_ARROW,
        _ => TF_DMG_CUSTOM_BURNING,
    }
}

// ── Spawn, resupply, death ──────────────────────────────────────────────────

pub fn reset_unlock_meters(p: &mut Player, spawn: bool) {
    p.meters[0] = 100.0;
    p.meters[2] = 100.0;
    let gas = owns_weapon_id(p, wid::JAR_GAS);
    if worn_item(p, "tf_wearable_razorback").is_some() {
        p.meters[3] = 100.0;
    } else if let Some(x) = gas.and_then(|s| p.weapons[s].as_ref()) {
        if spawn || hook_int(p.hook_weapon(x, true, "item_meter_resupply_denied", 0.0)) == 0.0 {
            p.meters[3] = 0.0;
        }
    } else {
        p.meters[3] = 100.0;
    }
    p.unlock.razorback_broken = false;
    if spawn {
        reset_rage_system(p);
        p.mv.scout_hype = 0.0;
        let u = &mut p.unlock;
        u.decapitations = 0;
        u.revenge_crits = 0;
        u.stuns.clear();
        u.stun_index = -1;
        u.bleeds.clear();
        u.next_melee_crit = MELEE_NOCRIT;
        u.melee_crit_clear_time = 0.0;
        u.post_shield_charge = false;
        u.feign_death_ready = false;
        u.feign_death_end = 0.0;
        u.pee_attacker = NO_ENTITY;
        u.phase_damage = 0.0;
        u.was_phased = false;
        u.max_health_bonus = 0.0;
        u.max_health_bonus_end = 0.0;
    }
}

pub fn on_unlock_owner_died(p: &mut Player) {
    reset_rage_system(p);
    let u = &mut p.unlock;
    u.stuns.clear();
    u.stun_index = -1;
    u.bleeds.clear();
    u.next_melee_crit = MELEE_NOCRIT;
    u.melee_crit_clear_time = 0.0;
    u.post_shield_charge = false;
    u.feign_death_ready = false;
    u.decapitations = 0;
    u.revenge_crits = 0;
    u.phase_damage = 0.0;
    u.max_health_bonus = 0.0;
    p.mv.scout_hype = 0.0;
}

pub fn afterburn_immune(p: &Player) -> bool {
    if p.cond.has(tf_cond::AFTERBURN_IMMUNE) {
        return true;
    }
    if p.active_weapon().is_some_and(|x| hook_int(p.hook_weapon(x, false, "afterburn_immunity", 0.0)) != 0.0) {
        return true;
    }
    p.worn_attributes.iter().any(|a| {
        (a.item_class == "tf_wearable_demoshield" || p.player_class == TF_CLASS_SNIPER)
            && hook_int(a.apply("afterburn_immunity", 0.0)) != 0.0
    })
}

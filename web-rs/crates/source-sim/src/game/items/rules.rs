//! `sim/items/damage-rules.ts` and `hooks.ts`: what items do to a hit (forced crits and mini-crits, resists
//! before and after), and after it (bleeds, rage, hype, feign death, the shield bash, on-hit and on-kill
//! attributes, marks and drains).

use super::attributes::hook_int;
use super::effects::{self, wid};
use crate::Vec3;
use crate::collision::CollisionWorld;
use crate::constants::*;
use crate::events::{DeathEvent, EffectEvent, EffectKind, SimEvent, SoundEvent};
use crate::game::conditions::{PERMANENT_CONDITION, tf_cond};
use crate::game::damage::{apply_push_from_damage, damage_weapon};
use crate::game::damage_info::*;
use crate::game::player::{self, Player, TF_MAX_HEALTH_BOOST};
use crate::game::rules::GameRules;
use crate::game::v::{angle_vectors, js, remap_clamped};
use crate::game::weapon::Weapon;
use crate::game::world::{EntityFilter, World};
use crate::types::NO_ENTITY;
use crate::types::TraceResult;

/// condition_to_attribute_translation: or_crit_vs_playercond's bits.
const CRIT_VS_COND: [usize; 21] = [
    tf_cond::BURNING,
    tf_cond::AIMING,
    tf_cond::ZOOMED,
    tf_cond::DISGUISING,
    tf_cond::DISGUISED,
    tf_cond::STEALTHED,
    tf_cond::INVULNERABLE,
    tf_cond::TELEPORTED,
    tf_cond::TAUNTING,
    tf_cond::INVULNERABLE_WEARINGOFF,
    tf_cond::STEALTHED_BLINK,
    tf_cond::SELECTED_TO_TELEPORT,
    tf_cond::CRITBOOSTED,
    tf_cond::TMPDAMAGEBONUS,
    tf_cond::FEIGN_DEATH,
    tf_cond::PHASE,
    tf_cond::STUNNED,
    tf_cond::HEALTH_BUFF,
    tf_cond::HEALTH_OVERHEALED,
    tf_cond::URINE,
    tf_cond::ENERGY_BUFF,
];

pub const MARKED_FOR_DEATH_LIFETIME: f64 = 15.0;
pub const HEALTH_ON_DAMAGE_RECOVER: f64 = 0.35;
/// DMG_IGNORE_MAXHEALTH, as TakeHealth reads it.
const OVER: bool = true;

/// The damage-over-time custom kills.
pub fn is_dot_damage(custom: i32) -> bool {
    matches!(
        custom,
        TF_DMG_CUSTOM_BURNING | TF_DMG_CUSTOM_BURNING_FLARE | TF_DMG_CUSTOM_BURNING_ARROW | TF_DMG_CUSTOM_BLEEDING
    )
}

/// The weapon that dealt a hit, and the hook on it and what its owner wears.
pub(crate) struct Hit {
    pub owner: i32,
    pub slot: usize,
}

impl Hit {
    pub fn of(w: &World, info: &DamageInfo) -> Option<Hit> {
        damage_weapon(w, info).map(|(owner, slot)| Hit { owner, slot })
    }

    pub fn weapon<'a>(&self, w: &'a World) -> Option<&'a Weapon> {
        w.tf_player(self.owner)?.weapons.get(self.slot)?.as_ref()
    }

    pub fn hook(&self, w: &World, class: &str, value: f64) -> f64 {
        let Some(p) = w.tf_player(self.owner) else { return value };
        p.weapons[self.slot].as_ref().map_or(value, |x| p.hook_weapon(x, true, class, value))
    }

    pub fn int(&self, w: &World, class: &str) -> f64 {
        hook_int(self.hook(w, class, 0.0))
    }

    pub fn weapon_id(&self, w: &World) -> i32 {
        self.weapon(w).map_or(0, |x| x.stats.weapon_id)
    }

    /// Whether it is the weapon its owner has out.
    pub fn is_active(&self, w: &World) -> bool {
        w.tf_player(self.owner).is_some_and(|p| p.active_slot == self.slot as i32)
    }
}

pub fn in_air_due_to_explosion(p: &Player) -> bool {
    p.in_air_due_to_explosion()
}

fn origin(w: &World, id: i32) -> Vec3 {
    w.entity(id).map_or(Vec3::ZERO, |e| e.origin)
}

fn distance_sqr(w: &World, a: i32, b: i32) -> f64 {
    let d = origin(w, a) - origin(w, b);
    d.x * d.x + d.y * d.y + d.z * d.z
}

/// Whether the attacker is behind the victim by more than `dot`.
pub fn behind_victim(w: &World, attacker: i32, victim: i32, dot: f64) -> bool {
    let d = origin(w, victim) - origin(w, attacker);
    let (mut x, mut y) = (d.x, d.y);
    let len = x.hypot(y);
    if len > 0.0 {
        x /= len;
        y /= len;
    }
    let Some(v) = w.tf_player(victim) else { return false };
    let yaw = v.eye_angles.y * std::f64::consts::PI / 180.0;
    let pitch = v.eye_angles.x * std::f64::consts::PI / 180.0;
    x * (pitch.cos() * yaw.cos()) + y * (pitch.cos() * yaw.sin()) > dot
}

// ── Before the distance ─────────────────────────────────────────────────────

/// Item-forced crits (or_crit_vs_playercond, crit_vs_wet_players, the Axtinguisher, the Market Gardener).
pub fn forced_crits(w: &World, info: &mut DamageInfo, victim: Option<i32>, attacker: Option<i32>) {
    let Some(hit) = Hit::of(w, info) else { return };
    let mut crit = false;
    if let Some(vid) = victim
        && let Some(v) = w.tf_player(vid)
    {
        let bits = js::to_int32(hit.int(w, "or_crit_vs_playercond"));
        if bits != 0 {
            crit |= CRIT_VS_COND.iter().enumerate().any(|(i, &c)| bits & (1 << i) != 0 && v.cond.has(c));
        }
        if hit.int(w, "crit_vs_wet_players") != 0.0 {
            let exit = v.unlock.water_exit_time;
            crit |= v.cond.has_any(&[tf_cond::URINE, tf_cond::MAD_MILK, tf_cond::GAS])
                || v.mv.water_level > 0
                || (exit > 0.0 && w.curtime - exit < 5.0);
        }
        let not = js::to_int32(hit.int(w, "or_crit_vs_not_playercond"));
        if not != 0 {
            crit |= CRIT_VS_COND.iter().enumerate().any(|(i, &c)| not & (1 << i) != 0 && !v.cond.has(c));
        }
        if let Some(a) = attacker
            && hit.int(w, "axtinguisher_properties") != 0.0
            && v.cond.has(tf_cond::BURNING)
        {
            if behind_victim(w, a, vid, 0.0) {
                crit = true;
            } else {
                // A later forced crit still wins.
                info.crit_type = CRIT_MINI;
            }
        }
    }
    if attacker.and_then(|a| w.tf_player(a)).is_some_and(in_air_due_to_explosion)
        && hit.int(w, "crit_while_airborne") != 0.0
    {
        crit = true;
    }
    if crit {
        info.damage_type |= DMG_CRITICAL;
        info.crit_type = CRIT_FULL;
    }
}

/// Item-forced mini-crits; returns the damage (the Axtinguisher consumes the burn).
pub fn mini_crits(
    w: &mut World,
    info: &mut DamageInfo,
    victim: Option<i32>,
    attacker: Option<i32>,
    mut damage: f64,
) -> f64 {
    let hit = Hit::of(w, info);
    if let (Some(hit), Some(a), Some(v)) = (&hit, attacker, victim)
        && w.tf_player(v).is_some_and(|p| p.cond.has(tf_cond::BURNING))
        && info.damage_type & DMG_MELEE != 0
        && hit.owner == a
        && hit.is_active(w)
        && hit.int(w, "attack_minicrits_and_consumes_burning") != 0.0
        && let Some(p) = w.tf_player_mut(v)
    {
        damage += remap_clamped(p.afterburn_duration, 0.5, 10.0, 20.0, 4.0 * 20.0);
        p.extinguish();
        w.emit_sound(SoundEvent { name: "TFPlayer.FlameOut".into(), entity: v, ..Default::default() });
        if info.crit_type == CRIT_NONE {
            info.crit_type = CRIT_MINI;
        }
        info.custom_kill = TF_DMG_CUSTOM_AXTINGUISHER_BOOSTED;
    }
    if info.crit_type != CRIT_NONE {
        return damage;
    }
    let vp = victim.and_then(|v| w.tf_player(v));
    let ap = attacker.and_then(|a| w.tf_player(a));
    let wid_ = hit.as_ref().map(|h| h.weapon_id(w));
    let burning = vp.is_some_and(|v| v.cond.has(tf_cond::BURNING));
    let burning_flare = info.damage_type & DMG_IGNITE != 0
        && burning
        && info.custom_kill == TF_DMG_CUSTOM_BURNING_FLARE
        && wid_ == Some(wid::FLAREGUN);
    if info.custom_kill == TF_DMG_CUSTOM_PLASMA_CHARGED
        || info.custom_kill == TF_DMG_CUSTOM_CLEAVER_CRIT
        || burning_flare
    {
        info.crit_type = CRIT_MINI;
    } else if ap.is_some() && wid_ == Some(wid::CANNON) && info.damage_type & DMG_BLAST != 0 && vp.is_some() {
        // The double donk.
        if let (Some(h), Some(v)) = (&hit, victim)
            && w.tf_player(h.owner)
                .and_then(|p| p.weapons[h.slot].as_ref())
                .is_some_and(|x| crate::game::weapons::cannon::is_double_donk(x, v, w.curtime))
        {
            info.crit_type = CRIT_MINI;
            damage = js::max(damage, info.max_damage);
        }
    } else if let Some(a) = ap.filter(|a| a.player_class == TF_CLASS_SCOUT && a.mv.flags & FL_ONGROUND == 0) {
        let _ = a;
        if let Some(h) = &hit
            && Some(h.owner) == attacker
            && h.is_active(w)
            && hit_weapon_only(w, h, "air_dash_count") != 0.0
        {
            info.crit_type = CRIT_MINI;
        }
    }
    let Some(hit) = hit else { return damage };
    if info.crit_type == CRIT_NONE
        && hit.int(w, "or_minicrit_vs_playercond_burning") == 1.0
        && burning
        && info.damage_type & DMG_BURN == 0
    {
        info.crit_type = CRIT_MINI;
    }
    if info.crit_type == CRIT_NONE
        && let (Some(a), Some(v)) = (attacker, victim)
        && w.tf_player(a).is_some()
        && w.tf_player(v).is_some()
        && hit.int(w, "closerange_backattack_minicrits") == 1.0
        && distance_sqr(w, v, a) < 512.0 * 512.0
        && behind_victim(w, a, v, 0.259)
    {
        info.crit_type = CRIT_MINI;
    }
    damage
}

/// CALL_ATTRIB_HOOK_INT on the weapon alone.
fn hit_weapon_only(w: &World, h: &Hit, class: &str) -> f64 {
    let Some(p) = w.tf_player(h.owner) else { return 0.0 };
    p.weapons[h.slot].as_ref().map_or(0.0, |x| hook_int(p.hook_weapon(x, false, class, 0.0)))
}

pub fn promote_mini_crit(w: &World, info: &mut DamageInfo) {
    if info.crit_type == CRIT_MINI && Hit::of(w, info).is_some_and(|h| h.int(w, "minicrits_become_crits") == 1.0) {
        info.crit_type = CRIT_FULL;
        info.damage_type |= DMG_CRITICAL;
    }
}

pub fn damage_vs_players(w: &World, info: &mut DamageInfo, victim: i32, attacker: Option<i32>, mut damage: f64) -> f64 {
    let Some(hit) = Hit::of(w, info) else { return damage };
    let Some(v) = w.tf_player(victim) else { return damage };
    let a = attacker.and_then(|a| w.tf_player(a));
    if a.is_some_and(|a| a.player_class == v.player_class) {
        damage = hit.hook(w, "mult_dmg_vs_same_class", damage);
    }
    if !v.cond.has(tf_cond::BURNING) {
        if info.damage_type & DMG_CRITICAL != 0
            && a.is_some_and(|a| !a.cond.crit_boosted())
            && hit.int(w, "set_nocrit_vs_nonburning") != 0.0
        {
            info.damage_type &= !DMG_CRITICAL;
            info.crit_type = CRIT_NONE;
        }
        damage = hit.hook(w, "mult_dmg_vs_nonburning", damage);
    }
    damage
}

/// Turns full crits into mini-crits; returns whether crits fall off with distance.
pub fn pre_distance(w: &World, info: &mut DamageInfo) -> bool {
    let Some(hit) = Hit::of(w, info) else { return false };
    if (info.crit_type == CRIT_FULL || info.damage_type & DMG_CRITICAL != 0)
        && info.crit_type != CRIT_MINI
        && hit.int(w, "crits_become_minicrits") != 0.0
    {
        info.damage_type &= !DMG_CRITICAL;
        info.crit_type = CRIT_MINI;
    }
    hit.int(w, "crit_dmg_falloff") != 0.0
}

pub fn energy_buff_damage_taken(w: &World, victim: i32, info: &DamageInfo, damage: f64) -> f64 {
    match w.tf_player(victim) {
        Some(v) if v.cond.has(tf_cond::ENERGY_BUFF) && info.crit_type == CRIT_NONE => {
            v.hook_player("energy_buff_dmg_taken_multiplier", damage)
        }
        _ => damage,
    }
}

/// After the crit: cloak on hit, the Razorback and jarate_backstabber.
pub fn post_modify(
    w: &mut World,
    rules: &mut GameRules,
    info: &DamageInfo,
    victim: Option<i32>,
    attacker: Option<i32>,
    mut damage: f64,
) -> f64 {
    if let Some(a) = attacker
        && let Some(p) = w.tf_player_mut(a)
        && p.player_class == TF_CLASS_SPY
    {
        let cloak = p.active_weapon().map_or(0.0, |x| hook_int(p.hook_weapon(x, true, "add_cloak_on_hit", 0.0)));
        if cloak > 0.0 {
            p.cloak_meter = js::min(100.0, p.cloak_meter + cloak);
        }
    }
    let Some(v) = victim.filter(|_| info.custom_kill == TF_DMG_CUSTOM_BACKSTAB) else { return damage };
    if let Some(a) = attacker.filter(|&a| w.tf_player(a).is_some())
        && w.tf_player(v).is_some_and(|p| hook_int(p.hook_player("jarate_backstabber", 0.0)) > 0.0)
        && let Some(p) = w.tf_player_mut(a)
    {
        p.cond.add(tf_cond::URINE, 10.0, v);
        p.unlock.pee_attacker = v;
    }
    if check_block_backstab(w, v) {
        damage = 0.0;
        w.emit_sound(SoundEvent { name: "Player.Spy_Shield_Break".into(), entity: v, ..Default::default() });
        let zoomed = w.tf_player(v).filter(|p| p.cond.has(tf_cond::ZOOMED)).map(|p| p.active_slot);
        if let Some(slot) = zoomed.and_then(|s| usize::try_from(s).ok()) {
            crate::game::weapons::zoom_out(w, rules, v, slot);
        }
    }
    damage
}

pub fn check_block_backstab(w: &mut World, victim: i32) -> bool {
    let Some(p) = w.tf_player_mut(victim) else { return false };
    let Some(razor) = effects::worn_item(p, "tf_wearable_razorback") else { return false };
    if hook_int(razor.apply("set_blockbackstab_once", 0.0)) == 0.0 {
        return false;
    }
    let kind = hook_int(razor.apply("item_meter_charge_type", 0.0));
    if kind != 0.0 && p.meters[3] < 100.0 {
        return false;
    }
    p.meters[3] = 0.0;
    p.unlock.razorback_broken = true;
    true
}

// ── The victim's side ───────────────────────────────────────────────────────

/// The end of `aliveDamageModifiers`: hype_on_damage (the Soda Popper).
pub fn hype_on_damage(w: &mut World, attacker: Option<i32>, victim: i32, real: f64) {
    if let Some(a) = attacker.filter(|&a| a != victim)
        && real > 0.0
        && let Some(p) = w.tf_player_mut(a)
        && hook_int(p.hook_player("hype_on_damage", 0.0)) != 0.0
    {
        let hype = remap_clamped(real, 1.0, 200.0, 1.0, 50.0);
        effects::set_scout_hype_meter(p, js::min(100.0, hype + p.mv.scout_hype));
    }
}

// ── After the hit ───────────────────────────────────────────────────────────

fn is_sniper_rifle(id: i32) -> bool {
    id == wid::SNIPERRIFLE || id == wid::SNIPERRIFLE_DECAP || id == wid::SNIPERRIFLE_CLASSIC
}

/// The reactions to a hit.
pub fn on_damaged(
    w: &mut World,
    rules: &mut GameRules,
    victim: i32,
    attacker: Option<i32>,
    info: &DamageInfo,
    removed: f64,
) {
    let attacker = attacker.filter(|&a| w.tf_player(a).is_some());
    let hit = Hit::of(w, info);
    let self_blast = attacker == Some(victim) && info.damage_type & DMG_BLAST != 0;
    if let (Some(a), Some(h)) = (attacker, &hit)
        && a != victim
        && info.custom_kill != TF_DMG_CUSTOM_BLEEDING
        && !self_blast
    {
        let bleed = h.hook(w, "bleeding_duration", 0.0);
        if bleed > 0.0 {
            let weapon = h.weapon(w).map(|x| (h.owner, x.stats.defindex));
            let dmg = effects::TF_BLEEDING_DMG;
            effects::make_bleed(w, victim, a, weapon, bleed, dmg, false, TF_DMG_CUSTOM_BLEEDING);
        }
    }
    let scale = hit.as_ref().map_or(1.0, |h| h.hook(w, "rage_giving_scale", 1.0));
    if let Some(p) = w.tf_player_mut(victim)
        && p.player_class == TF_CLASS_DEMOMAN
        && p.cond.has(tf_cond::SHIELD_CHARGE)
        && attacker != Some(victim)
        && info.damage_type & DMG_FALL == 0
    {
        let penalty = hook_int(p.hook_player("lose_demo_charge_on_damage_when_charging", 0.0));
        if penalty != 0.0 {
            p.meters[0] = js::fround(js::max(p.meters[0] - penalty * info.damage, 0.0));
        }
    }
    if removed > 0.0 && attacker != Some(victim) {
        let dealt = info.damage * scale;
        if let Some(a) = attacker {
            effects::handle_rage_gain(w, a, effects::RAGE_ON_DAMAGE_DEALT, dealt, 6.0);
        }
        if info.damage_type & DMG_FALL == 0 {
            effects::handle_rage_gain(w, victim, effects::RAGE_ON_DAMAGE_RECEIVED, dealt, 3.5);
        }
        if info.damage_type & (DMG_BURN | DMG_PLASMA) != 0
            && let Some(a) = attacker
        {
            effects::handle_rage_gain(w, a, effects::RAGE_ON_BURN_DAMAGE_DEALT, dealt, 3.0);
        }
    }
    // A Heavy hit while eating a plate that does not heal through it loses it.
    if let Some(p) = w.tf_player(victim)
        && p.player_class == TF_CLASS_HEAVYWEAPONS
        && p.cond.has(tf_cond::TAUNTING)
        && let Ok(slot) = usize::try_from(p.active_slot)
        && let Some(mut cx) = crate::game::weapons::Cx::new(w, rules, victim, slot)
        && cx.kind() == crate::game::weapons::Kind::Lunchbox
    {
        crate::game::weapons::unlock::interrupted(&mut cx);
    }
    // The Gas Passer's meter fills with damage.
    if let Some(a) = attacker
        && a != victim
        && removed > 0.0
        && let Some(p) = w.tf_player_mut(a)
        && p.player_class == TF_CLASS_PYRO
        && let Some(slot) = effects::owns_weapon_id(p, wid::JAR_GAS)
        && p.meters[3] < 100.0
        && let Some(x) = &p.weapons[slot]
    {
        let kind = hook_int(p.hook_weapon(x, true, "item_meter_charge_type", 0.0));
        let full = p.hook_weapon(x, true, "item_meter_damage_for_full_charge", 0.0);
        let ammo = x.stats.ammo_type;
        if (kind == 2.0 || kind == 3.0) && full > 0.0 {
            p.meters[3] = js::fround(js::min(100.0, p.meters[3] + (info.damage / full) * 100.0));
            if p.meters[3] >= 100.0 {
                p.give_ammo(1.0, ammo);
            }
        }
    }
    if let Some(p) = w.tf_player_mut(victim)
        && p.player_class == TF_CLASS_SCOUT
    {
        let lose = hook_int(p.hook_player("lose_hype_on_take_damage", 0.0));
        if lose != 0.0 {
            effects::set_scout_hype_meter(p, p.mv.scout_hype - lose * info.damage);
        }
    }
    if info.damage_type & (DMG_BURN | DMG_IGNITE) != 0 {
        fireproof_on_hit(w, victim);
    }
    // TS: the Sydney Sleeper's jarate-on-hit asks the rifle for a jarateTime that no rifle has.
    let _ = hit.as_ref().filter(|h| is_sniper_rifle(h.weapon_id(w)));
    gas_ignite(w, victim, removed);
    let feign = w.tf_player(victim).is_some_and(|p| p.player_class == TF_CLASS_SPY && p.unlock.feign_death_ready);
    if feign
        && w.is_alive(victim)
        && w.entity(victim).is_some_and(|e| e.health > 0.0)
        && info.custom_kill != TF_DMG_CUSTOM_TELEFRAG
        && let Some(p) = w.tf_player_mut(victim)
    {
        p.unlock.feign_death_ready = false;
        if !p.cond.has(tf_cond::TAUNTING) {
            feign_death(w, rules, victim, info);
        }
    }
}

/// become_fireproof_on_hit_by_fire (the Spy-cicle).
fn fireproof_on_hit(w: &mut World, victim: i32) {
    let Some(p) = w.tf_player(victim) else { return };
    let mut found = 0.0;
    for x in p.weapons.iter().flatten() {
        let t = hook_int(p.hook_weapon(x, true, "become_fireproof_on_hit_by_fire", 0.0));
        if t > 0.0 && x.can_deploy() {
            found = t;
            break;
        }
    }
    if found == 0.0 {
        return;
    }
    let mut out = false;
    if let Some(p) = w.tf_player_mut(victim) {
        p.cond.add(tf_cond::FIRE_IMMUNE, 1.0, NO_ENTITY);
        out = p.cond.has(tf_cond::BURNING);
        p.extinguish();
        p.cond.add(tf_cond::AFTERBURN_IMMUNE, found, NO_ENTITY);
    }
    if out {
        w.emit_sound(SoundEvent { name: "TFPlayer.FlameOut".into(), entity: victim, ..Default::default() });
    }
}

/// The next hit on someone covered in gas ignites them.
fn gas_ignite(w: &mut World, victim: i32, removed: f64) {
    if removed <= 0.0 || !w.is_alive(victim) {
        return;
    }
    let Some(p) = w.tf_player(victim) else { return };
    if !p.cond.has(tf_cond::GAS) {
        return;
    }
    let provider = p.cond.get_provider(tf_cond::GAS);
    let tosser = w.tf_player(provider).map(|_| provider);
    let can = tosser.and_then(|t| {
        let p = w.tf_player(t)?;
        let slot = effects::owns_weapon_id(p, wid::JAR_GAS)?;
        Some((t, slot))
    });
    let weapon_id = can.map_or(0, |_| wid::JAR_GAS);
    if let Some(p) = w.tf_player_mut(victim)
        && p.player_class == TF_CLASS_PYRO
    {
        p.cond.add(tf_cond::BURNING_PYRO, 10.0, NO_ENTITY);
    }
    player::ignite(w, victim, tosser.unwrap_or(victim), weapon_id, 10.0, can);
    if let Some(p) = w.tf_player_mut(victim) {
        p.cond.remove(tf_cond::GAS);
    }
}

/// The Dead Ringer: the watch cloaks, a corpse and a death notice go out.
pub fn feign_death(w: &mut World, rules: &GameRules, spy: i32, info: &DamageInfo) {
    let now = w.curtime;
    let Some(p) = w.tf_player(spy) else { return };
    if effects::owns_weapon_id(p, wid::INVIS).is_some() {
        if !crate::game::weapons::spy::can_feign_death(w, rules, spy) {
            return;
        }
        crate::game::weapons::spy::on_feign_death(w, spy);
    }
    let Some(p) = w.tf_player_mut(spy) else { return };
    let time = effects::FEIGN_DEATH_SPEED_DURATION;
    p.cond.add(tf_cond::FEIGN_DEATH, PERMANENT_CONDITION, spy);
    p.cond.add(tf_cond::SPEED_BOOST, time, NO_ENTITY);
    p.cond.add(tf_cond::AFTERBURN_IMMUNE, time, NO_ENTITY);
    p.unlock.feign_death_end = now + time;
    p.extinguish();
    p.cond.remove(tf_cond::BLEEDING);
    p.unlock.bleeds.clear();
    let (class, disguised, dteam, dclass) =
        (p.player_class, p.cond.has(tf_cond::DISGUISED), p.disguise_team, p.disguise_class);
    let killer = w.tf_player(info.attacker).map(|_| info.attacker).filter(|&k| k != spy);
    w.events.push(SimEvent::Death(DeathEvent {
        victim: spy,
        attacker: killer.unwrap_or(0),
        assister: 0,
        inflictor: info.inflictor.max(0),
        weapon: info.kill_icon.clone(),
        weapon_def_index: info.weapon_def_index,
        crit: info.crit_type,
        custom_kill: info.custom_kill,
        damage_type: info.damage_type,
        death_flags: TF_DEATH_FEIGN_DEATH,
        victim_class: class,
        gib: false,
        burning: false,
    }));
    let Some(e) = w.entity(spy) else { return };
    let (pos, team, velocity) = (e.origin, e.team, e.velocity);
    w.emit_effect(EffectEvent {
        kind: EffectKind::Ragdoll,
        pos,
        entity: Some(spy),
        team: Some(if disguised { dteam } else { team }),
        value: Some(f64::from(if disguised { dclass } else { class })),
        start: Some(info.position),
        force: Some(info.force + velocity),
        ..Default::default()
    });
}

// ── The shield charge's impact ──────────────────────────────────────────────

/// The movement's charge ran into something.
pub fn on_charge_end(w: &mut World, rules: &mut GameRules, id: i32) {
    let now = w.curtime;
    let Some(p) = w.tf_player(id) else { return };
    if !p.cond.has(tf_cond::SHIELD_CHARGE) || !w.options.is_server || p.meters[0] >= 90.0 {
        return;
    }
    let meter = p.meters[0];
    shield_bash(w, rules, id, meter);
    if let Some(p) = w.tf_player_mut(id) {
        effects::calc_charge_crit(p, false, now);
        p.cond.set_duration(tf_cond::SHIELD_CHARGE, 1e-6);
    }
}

pub fn shield_bash_damage(p: &Player, meter: f64) -> f64 {
    let mut dmg = remap_clamped(meter, 90.0, 40.0, 15.0, 50.0);
    let heads = p.unlock.decapitations.min(5);
    if heads > 0 {
        dmg *= 1.0 + f64::from(heads) * 0.1;
    }
    p.hook_player("charge_impact_damage", dmg)
}

fn shield_bash(w: &mut World, rules: &mut GameRules, id: i32, meter: f64) {
    let Some(p) = w.tf_player_mut(id) else { return };
    if p.unlock.shield_impacted {
        return;
    }
    p.unlock.shield_impacted = true;
    let angles = p.eye_angles;
    let start = player::eye_position(w, id);
    let end = start + angle_vectors(angles).0 * 48.0;
    let filter = EntityFilter { pass: Some(id), ..Default::default() };
    let (mins, maxs) = (Vec3::new(-24.0, -24.0, -24.0), Vec3::new(24.0, 24.0, 24.0));
    let mut trace = TraceResult::default();
    w.trace_hull(start, end, mins, maxs, MASK_SOLID, Some(&|id, mask| w.should_hit(&filter, id, mask)), &mut trace);
    if trace.fraction >= 1.0 {
        return;
    }
    let hit = w.entity(trace.entity).map_or(0, |e| e.id);
    let flesh = w.tf_player(hit).is_some();
    let name = if flesh { "DemoCharge.HitFleshRange" } else { "DemoCharge.HitWorld" };
    w.emit_sound(SoundEvent { name: name.into(), entity: id, ..Default::default() });
    if !flesh {
        return;
    }
    let (Some(p), Some(e)) = (w.tf_player(id), w.entity(id)) else { return };
    let info = DamageInfo {
        attacker: id,
        inflictor: id,
        damage: shield_bash_damage(p, meter),
        custom_kill: TF_DMG_CUSTOM_CHARGE_IMPACT,
        damage_type: DMG_CLUB,
        kill_icon: "demoshield".into(),
        position: e.world_space_center(),
        ..Default::default()
    };
    w.apply_damage(rules, hit, &info);
}

/// Bonk!'s phase keeps the damage: what was dodged slows the Scout when it wears off.
pub fn phase_dodged(w: &mut World, rules: &GameRules, victim: i32, info: &DamageInfo, pushed: bool, dir: Vec3) {
    if let Some(a) = w.tf_player(info.attacker).map(|_| info.attacker)
        && let Some(e) = w.entity(victim)
    {
        let pos = Vec3::new(e.origin.x, e.origin.y, e.origin.z + e.maxs.z * 0.5 + 32.0);
        let effect = EffectEvent {
            kind: EffectKind::Particle,
            system: Some("miss_text".into()),
            pos,
            recipients: crate::events::Recipients { to: Some(a), ..Default::default() },
            ..Default::default()
        };
        w.emit_effect(effect);
    }
    if pushed {
        apply_push_from_damage(w, rules, victim, info, dir);
    }
    if let Some(p) = w.tf_player_mut(victim) {
        p.unlock.phase_damage += info.damage;
    }
}

// ── On a kill ───────────────────────────────────────────────────────────────

/// Event_KilledOther: restore_health_on_kill, then heal_on_kill.
pub fn apply_on_kill_attributes(w: &mut World, killer: i32, info: &DamageInfo) {
    if !w.is_alive(killer) {
        return;
    }
    let Some(hit) = Hit::of(w, info).filter(|h| h.owner == killer) else { return };
    let restore = hit.int(w, "restore_health_on_kill");
    if restore > 0.0
        && let Some(e) = w.entity(killer)
    {
        let target = ((restore / 100.0) * e.max_health).trunc() + 1.0;
        let cap = (e.max_health * 1.5).trunc();
        let delta = js::max(js::min(e.health + target, cap) - e.health, 0.0);
        player::take_health(w, killer, delta, OVER);
    }
    let heal = hit.int(w, "heal_on_kill");
    if heal != 0.0
        && let Some(e) = w.entity(killer)
    {
        let buffed = player::max_buffed_health(e.health, e.max_health, TF_MAX_HEALTH_BOOST, false);
        let add = js::min(heal, buffed - e.health);
        if add > 0.0 {
            player::take_health(w, killer, add, false);
        }
    }
}

pub fn on_kill(w: &mut World, victim: i32, info: &DamageInfo, scorer: i32) {
    let hit = Hit::of(w, info);
    let own = hit.as_ref().filter(|h| h.owner == scorer);
    if let Some(h) = own {
        let crit = h.int(w, "add_onkill_critboost_time");
        let mini = h.int(w, "add_onkill_minicritboost_time");
        if let Some(p) = w.tf_player_mut(scorer) {
            if crit != 0.0 {
                p.cond.add(tf_cond::CRITBOOSTED_ON_KILL, crit + 1.0, NO_ENTITY);
            }
            if mini != 0.0 {
                p.cond.add(tf_cond::ENERGY_BUFF, mini + 1.0, NO_ENTITY);
            }
        }
    }
    let heads = w.tf_player(victim).map_or(0, |p| p.unlock.decapitations);
    if let Some(h) = own
        && h.weapon_id(w) == wid::SWORD
        && h.int(w, "decapitate_type") != 0.0
        && let Some(p) = w.tf_player_mut(scorer)
        && p.player_class == TF_CLASS_DEMOMAN
    {
        p.unlock.decapitations += 1 + heads;
        effects::recompute_max_health(w, scorer);
        if w.entity(scorer).is_some_and(|e| e.health < e.max_health * 1.5) {
            player::take_health(w, scorer, 15.0, OVER);
        }
        if let Some(p) = w.tf_player_mut(scorer)
            && !p.cond.has(tf_cond::DEMO_BUFF)
        {
            p.cond.add(tf_cond::DEMO_BUFF, PERMANENT_CONDITION, NO_ENTITY);
        }
    }
    let team = |i| w.entity(i).map(|e| e.team);
    let enemies = team(victim) != team(scorer);
    let refill = hit.as_ref().map(|h| h.hook(w, "kill_refills_meter", 0.0));
    let rage = hit.as_ref().map(|h| h.hook(w, "rage_on_kill", 0.0));
    let now = w.curtime;
    let Some(p) = w.tf_player_mut(scorer) else { return };
    if p.player_class == TF_CLASS_DEMOMAN && enemies {
        let refill = refill.unwrap_or_else(|| p.hook_player("kill_refills_meter", 0.0));
        if refill > 0.0 && (info.damage_type & DMG_MELEE != 0 || info.custom_kill == TF_DMG_CUSTOM_CHARGE_IMPACT) {
            p.meters[0] = js::fround(js::min(100.0, p.meters[0] + refill * 100.0));
        }
    }
    if p.player_class == TF_CLASS_SNIPER {
        let rage = rage.unwrap_or(0.0);
        if rage != 0.0 {
            effects::set_rage_meter(p, p.meters[1] + rage, now);
        }
    }
}

// ── On a hit ────────────────────────────────────────────────────────────────

/// Mad Milk, the Concheror, meters, Natascha's slow, drains and marks; returns health to give.
pub fn unlock_on_hit(w: &mut World, attacker: i32, victim: i32, slot: usize, info: &DamageInfo) -> f64 {
    let mut health = 0.0;
    let now = w.curtime;
    let hit = Hit { owner: attacker, slot };
    let ammo = hit.int(w, "add_onhit_addammo");
    let charge = hit.hook(w, "charge_meter_on_hit", 0.0);
    let speed = hit.int(w, "speed_boost_on_hit");
    let rage = hit.int(w, "rage_on_hit");
    let Some(a) = w.tf_player_mut(attacker) else { return 0.0 };
    if ammo > 0.0
        && let Some(x) = a.weapons[slot].as_mut()
    {
        x.tf.ammo_to_add += ((ammo / 100.0) * info.damage).trunc();
    }
    if charge > 0.0 {
        a.meters[0] = js::fround(js::min(100.0, a.meters[0] + charge * 100.0));
    }
    if speed != 0.0 {
        a.cond.add(tf_cond::SPEED_BOOST, speed, NO_ENTITY);
    }
    let regen = a.cond.has(tf_cond::REGENONDAMAGEBUFF);
    if (a.player_class == TF_CLASS_SOLDIER || a.player_class == TF_CLASS_PYRO) && rage != 0.0 {
        effects::set_rage_meter(a, a.meters[1] + rage, now);
    }
    if hook_int(a.hook_player("boost_on_damage", 0.0)) != 0.0 {
        effects::set_scout_hype_meter(a, js::min(99.0, a.mv.scout_hype + js::max(5.0, info.damage) / 1.0));
    }
    let Some(v) = w.tf_player(victim) else { return 0.0 };
    let milk = v.cond.has(tf_cond::MAD_MILK).then(|| v.cond.get_provider(tf_cond::MAD_MILK));
    let buffed = v.cond.has(tf_cond::HEALTH_BUFF);
    if let Some(provider) = milk {
        let amount = (info.damage * 0.6).trunc();
        health += amount;
        if provider != attacker
            && let Some(p) = w.tf_player_mut(provider)
        {
            p.stats.healing += amount;
        }
    }
    if regen {
        health += (info.damage * HEALTH_ON_DAMAGE_RECOVER).trunc();
    }
    if !buffed {
        let slow = hit.hook(w, "mult_onhit_enemyspeed", 0.0);
        if slow != 0.0 && w.random.random_float(0.0, 1.0) < slow {
            let d2 = distance_sqr(w, victim, attacker);
            let amount = remap_clamped(d2, 512.0 * 512.0, 1536.0 * 1536.0, 0.6, 0.0);
            effects::stun_player(w, victim, 0.2, amount, effects::TF_STUN_MOVEMENT, Some(attacker));
        }
        let major = hit.hook(w, "mult_onhit_enemyspeed_major", 0.0);
        if major != 0.0 {
            effects::stun_player(w, victim, major, 0.4, effects::TF_STUN_MOVEMENT, Some(attacker));
        }
    }
    drain_on_hit(w, &hit, attacker, victim);
    if hit.int(w, "mark_for_death") != 0.0 {
        let prev = w.tf_player(attacker).map_or(NO_ENTITY, |p| p.unlock.marked_target);
        if let Some(p) = w.tf_player_mut(prev) {
            p.cond.remove(tf_cond::MARKEDFORDEATH);
        }
        if let Some(v) = w.tf_player_mut(victim) {
            v.cond.add(tf_cond::MARKEDFORDEATH, MARKED_FOR_DEATH_LIFETIME, attacker);
        }
        if let Some(a) = w.tf_player_mut(attacker) {
            a.unlock.marked_target = victim;
        }
    }
    health
}

/// The Pomson's drain of über and cloak.
fn drain_on_hit(w: &mut World, hit: &Hit, attacker: i32, victim: i32) {
    let uber = hit.int(w, "subtract_victim_medigun_charge_onhit");
    let cloak = hit.int(w, "subtract_victim_cloak_on_hit");
    if uber <= 0.0 && cloak <= 0.0 {
        return;
    }
    let d2 = distance_sqr(w, victim, attacker);
    let scale = |n: f64| {
        if d2 > 512.0 * 512.0 { (n * remap_clamped(d2, 512.0 * 512.0, 1536.0 * 1536.0, 1.0, 0.0)).trunc() } else { n }
    };
    let Some(v) = w.tf_player_mut(victim) else { return };
    let mut drained = false;
    if uber > 0.0
        && v.player_class == TF_CLASS_MEDIC
        && let Some(s) = effects::owns_weapon_id(v, wid::MEDIGUN)
        && let Some(gun) = v.weapons[s].as_mut()
        && !(gun.tf.charge_release && !gun.tf.holstered)
    {
        gun.tf.charge_level = js::max(0.0, gun.tf.charge_level - scale(uber) / 100.0);
        drained = true;
    }
    if cloak > 0.0 && v.player_class == TF_CLASS_SPY {
        v.cloak_meter = js::max(0.0, v.cloak_meter - scale(cloak));
        drained = true;
    }
    if drained && !v.cond.has_any(&[tf_cond::DISGUISED, tf_cond::STEALTHED]) {
        let o = origin(w, victim);
        w.emit_effect(EffectEvent {
            kind: EffectKind::Particle,
            system: Some("drg_pomson_impact_drain".into()),
            pos: Vec3::new(o.x, o.y, o.z + 64.0),
            entity: Some(victim),
            attachment: Some("head".into()),
            ..Default::default()
        });
        w.emit_sound(SoundEvent { name: "Weapon_Pomson.DrainedVictim".into(), entity: victim, ..Default::default() });
    }
}

/// add_health_on_radius_damage (the Black Box).
pub fn apply_radius_heal(w: &mut World, attacker: i32, info: &DamageInfo, dealt: f64, base: f64) {
    let Some(hit) = Hit::of(w, info) else { return };
    if dealt <= 0.0 || base <= 0.0 || w.tf_player(attacker).is_none() {
        return;
    }
    // hookWeapon(weapon, attacker): the weapon's own, then what the attacker wears.
    let heal = hit.int(w, "add_health_on_radius_damage");
    let amount = (heal * js::min(1.0, js::max(0.0, dealt / base))).trunc();
    if amount > 0.0 {
        player::take_health(w, attacker, amount, false);
    }
}

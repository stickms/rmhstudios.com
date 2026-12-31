//! `sim/weapons/tf-weapon.ts` (CTFWeaponBase over CBaseCombatWeapon): the frame, crits, reloads, the effect bar
//! and the class skill, with `sim/weapons/constants.ts`'s numbers.

use super::super::conditions::tf_cond;
use super::super::data::{WeaponScript, crit, remap_val_clamped};
use super::super::player::Player;
use super::super::rules::{GR_STATE_TEAM_WIN, LIFE_ALIVE};
use super::super::v::js;
use super::super::weapon::*;
use super::{Cx, Kind, flamethrower, gun, medigun, melee, minigun, sniper, spy, weapon_script};
use crate::constants::*;
use crate::events::CHAN_WEAPON;
use crate::events::SoundEvent;
use crate::game::movement::MOVE_COND_AIR_CURRENT;
use crate::random::{UniformRandomStream, hash_seed};
use crate::types::UserCmd;

/// The view-model activities a weapon sends, by the id that is networked.
pub mod act {
    pub const VM_IDLE: i32 = 0;
    pub const VM_DRAW: i32 = 1;
    pub const VM_PRIMARYATTACK: i32 = 3;
    pub const VM_RELOAD: i32 = 5;
    pub const RELOAD_START: i32 = 6;
    pub const RELOAD_FINISH: i32 = 7;
    pub const VM_DRYFIRE: i32 = 8;
    pub const VM_PULLBACK: i32 = 9;
    pub const VM_HITCENTER: i32 = 10;
    pub const VM_SWINGHARD: i32 = 11;
    pub const BACKSTAB_VM_UP: i32 = 12;
    pub const BACKSTAB_VM_DOWN: i32 = 13;
    pub const BACKSTAB_VM_IDLE: i32 = 14;
    pub const VM_HITLEFT: i32 = 18;
    pub const VM_HITRIGHT: i32 = 19;
}

pub const PLAYERANIMEVENT_ATTACK_PRIMARY: i32 = 0;
pub const PLAYERANIMEVENT_ATTACK_SECONDARY: i32 = 1;
pub const PLAYERANIMEVENT_RELOAD: i32 = 3;
pub const PLAYERANIMEVENT_RELOAD_LOOP: i32 = 4;
pub const PLAYERANIMEVENT_RELOAD_END: i32 = 5;

pub const EMPTY_SOUND_INTERVAL: f64 = 0.5;
pub const DEFAULT_SECONDARY_DELAY: f64 = 0.5;
pub const DEMOMAN_SECONDARY_DELAY: f64 = 0.1;
const TF_WEAPON_SODA_POPPER: i32 = 76;
pub const ENERGY_WEAPON_MAX_CHARGE: f64 = 20.0;

impl Cx<'_> {
    pub fn script(&mut self) -> Option<&'static WeaponScript> {
        weapon_script(&self.x().stats.classname)
    }

    pub fn player(&self) -> Option<&Player> {
        self.w.tf_player(self.id)
    }

    pub fn team(&self) -> i32 {
        self.w.entity(self.id).map_or(0, |e| e.team)
    }

    pub fn alive(&self) -> bool {
        self.player().is_some_and(|p| p.life_state == LIFE_ALIVE)
    }

    pub fn is_bot(&self) -> bool {
        self.player().is_some_and(|p| p.is_bot)
    }

    pub fn has_cond(&self, cond: usize) -> bool {
        self.player().is_some_and(|p| p.cond.has(cond))
    }

    pub fn crit_boosted(&self) -> bool {
        self.player().is_some_and(|p| p.cond.crit_boosted())
    }

    /// CALL_ATTRIB_HOOK on this weapon and its wearer.
    pub fn hook(&mut self, class: &str, value: f64) -> f64 {
        let slot = self.slot;
        match self.w.tf_player(self.id) {
            Some(p) => p.weapons[slot].as_ref().map_or(value, |x| p.hook_weapon(x, true, class, value)),
            None => value,
        }
    }

    pub fn animate(&mut self, event: i32) {
        if let Some(p) = self.w.tf_player_mut(self.id) {
            p.do_animation_event(event);
        }
    }

    pub fn ammo(&self, kind: usize) -> i32 {
        self.player().map_or(0, |p| p.ammo[kind])
    }

    /// What there is to reload from; an energy weapon recharges from nothing.
    pub fn reserve(&mut self) -> f64 {
        // An energy weapon recharges from nothing.
        if self.kind().is_energy() {
            return f64::from(1 << 20);
        }
        let kind = self.x().stats.ammo_type;
        if kind != TF_AMMO_DUMMY { f64::from(self.ammo(kind)) } else { 0.0 }
    }

    /// SendWeaponAnim, with the knife's raised hand over its idle.
    pub fn send_anim(&mut self, activity: i32) {
        let x = self.x();
        let knife = x.kind == Kind::Knife && x.tf.ready_to_backstab && activity == act::VM_IDLE;
        x.send_anim(if knife { act::BACKSTAB_VM_IDLE } else { activity });
    }

    /// WeaponSound: the script's sound for a category, predicted by the owner.
    pub fn weapon_sound(&mut self, category: &str) {
        if let Some(name) = self.x().sound_name(category) {
            self.sound(name, CHAN_WEAPON);
        }
    }

    pub fn sound(&mut self, name: &str, channel: i32) {
        let mut sound = SoundEvent { name: name.into(), entity: self.id, channel, ..Default::default() };
        sound.recipients.not_to = (!self.is_bot()).then_some(self.id);
        self.w.emit_sound(sound);
    }

    /// Stops a sound this weapon started (the server's).
    pub fn stop_sound(&mut self, name: &str) {
        self.stop_sound_on(name, CHAN_WEAPON);
    }

    pub fn stop_sound_on(&mut self, name: &str, channel: i32) {
        if !self.w.options.is_server {
            return;
        }
        let sound = SoundEvent { name: name.into(), entity: self.id, channel, stop: true, ..Default::default() };
        self.w.events.push(crate::events::SimEvent::Sound(sound));
    }

    pub fn can_attack(&mut self) -> bool {
        let t = self.now();
        let team = self.team();
        let Some(p) = self.player() else { return false };
        if p.life_state != LIFE_ALIVE || spy::cloak_blocks_attack(p, t) || p.cond.has(tf_cond::TAUNTING) {
            return false;
        }
        if self.rules.state == GR_STATE_TEAM_WIN && self.rules.winning_team != team {
            return false;
        }
        !super::super::player::cannot_attack(self.w, self.rules, self.id)
    }

    /// Was this button up in the last command?
    pub fn pressed(&self, cmd: &UserCmd, button: u32) -> bool {
        cmd.buttons & button != 0 && self.player().is_some_and(|p| p.last_cmd.buttons & button == 0)
    }

    pub fn released(&self, cmd: &UserCmd, button: u32) -> bool {
        cmd.buttons & button == 0 && self.player().is_some_and(|p| p.last_cmd.buttons & button != 0)
    }

    pub fn idle_time(&mut self) -> f64 {
        let idle = self.script().map_or(0.0, |s| s.primary.time_idle);
        if idle > 0.0 { idle } else { 1.0 }
    }

    // ── The class skill ─────────────────────────────────────────────────────

    /// DoClassSpecialSkill: +attack2 with any weapon: the watch for Spies, detonation or the shield charge for
    /// Demomen. Picking up buildings is the builder's.
    pub fn class_skill(&mut self) {
        let t = self.now();
        let Some(p) = self.player() else { return };
        if p.life_state != LIFE_ALIVE {
            return;
        }
        if p.player_class == TF_CLASS_SPY {
            if p.cond.has(tf_cond::TAUNTING) || p.spy.stealth_next_change_time > t {
                return;
            }
        } else if p.player_class != TF_CLASS_DEMOMAN {
            return;
        }
        let skilled = |k: Kind| matches!(k, Kind::Sticky | Kind::InvisWatch);
        let Some(slot) = p.weapons.iter().position(|x| x.as_ref().is_some_and(|x| skilled(x.kind))) else {
            if p.player_class == TF_CLASS_DEMOMAN {
                crate::game::items::effects::try_shield_charge(self.w, self.rules, self.id);
            }
            return;
        };
        let own = self.slot;
        self.slot = slot;
        if self.kind() == Kind::Sticky {
            gun::sticky_class_skill(self);
        } else {
            spy::activate_watch(self);
        }
        self.slot = own;
    }

    // ── Crits ───────────────────────────────────────────────────────────────

    /// A pseudo entity index for the crit seed masks.
    fn weapon_index(&self) -> i32 {
        MAX_PLAYERS as i32 + 1 + (self.id - 1) * WEAPON_SLOTS as i32 + self.slot as i32
    }

    fn crit_stream(&self, cmd: &UserCmd, melee: bool) -> UniformRandomStream {
        let index = self.weapon_index();
        let mask = if melee { (index << 16) | (self.id << 8) } else { (index << 8) | self.id };
        UniformRandomStream::new(hash_seed(cmd.random_seed ^ mask))
    }

    fn crit_mult(&self) -> f64 {
        self.player().map_or(1.0, |p| p.crit.mult())
    }

    /// CalcIsAttackCritical, once per tick.
    pub fn calc_crit(&mut self, cmd: &UserCmd) {
        let tick = self.w.tick_count;
        let x = self.x();
        if tick == x.tf.last_crit_check_tick {
            return;
        }
        x.tf.last_crit_check_tick = tick;
        x.tf.current_crit_is_random = false;
        let winners = self.rules.state == GR_STATE_TEAM_WIN && self.rules.winning_team == self.team();
        let crit = if winners {
            true
        } else if !self.w.options.random_crits {
            // Only crit boosts.
            (self.kind() == Kind::Knife && self.x().tf.backstab_victim != 0)
                || (self.kind() != Kind::Knife && (self.charge_crit() || self.crit_boosted()))
        } else {
            self.crit_helper(cmd)
        };
        self.x().tf.current_attack_is_crit = crit;
    }

    /// A full shield charge crits the swing after it.
    fn charge_crit(&mut self) -> bool {
        let melee = self.kind().is_melee();
        melee && self.player().is_some_and(|p| p.unlock.next_melee_crit == crate::game::items::effects::MELEE_CRIT)
    }

    fn crit_helper(&mut self, cmd: &UserCmd) -> bool {
        let kind = self.kind();
        // A knife crits only from behind.
        if kind == Kind::Knife {
            return self.x().tf.backstab_victim != 0;
        }
        if kind.is_melee() {
            // A shield charge's full crit comes first.
            return self.charge_crit() || self.melee_crit(cmd);
        }
        if kind == Kind::Sniper || kind == Kind::Bow {
            return self.crit_boosted();
        }
        // The Ambassador never crits at random.
        if kind == Kind::Revolver && js::to_int32(self.hook("set_weapon_mode", 0.0)) == 1 {
            return self.crit_boosted();
        }
        self.ranged_crit(cmd)
    }

    /// CTFWeaponBase::CalcIsAttackCriticalHelper.
    fn ranged_crit(&mut self, cmd: &UserCmd) -> bool {
        let t = self.now();
        let mult = self.crit_mult();
        let boosted = self.crit_boosted();
        let Some(script) = self.script() else { return false };
        if boosted {
            return true;
        }
        let mode = &script.primary;
        let rapid = mode.use_rapid_fire_crits;
        let x = self.x();
        if rapid && x.tf.crit_time > t {
            return true;
        }
        // The bucket is filled with the hooked damage × the hooked pellet count.
        let projectiles = js::max(1.0, x.stats.bullets_per_shot);
        let mut damage = x.stats.damage * projectiles;
        x.add_to_crit_bucket(damage);
        x.tf.current_crit_is_random = true;
        let crit = if rapid {
            if t < x.tf.last_crit_check_time + crit::RAPID_CHECK_INTERVAL {
                return false;
            }
            x.tf.last_crit_check_time = t;
            let total = js::min(0.99, js::max(0.01, crit::CHANCE_RAPID * mult));
            let non_crit = crit::RAPID_DURATION / total - crit::RAPID_DURATION;
            let start = self.hook("mult_crit_chance", 1.0 / non_crit);
            let roll = self.crit_stream(cmd, false).random_int(0, crit::RANDOM_RANGE as i32 - 1);
            f64::from(roll) < start * crit::RANDOM_RANGE
        } else {
            let chance = self.hook("mult_crit_chance", crit::CHANCE * mult);
            let roll = self.crit_stream(cmd, false).random_int(0, crit::RANDOM_RANGE as i32 - 1);
            f64::from(roll) < chance * crit::RANDOM_RANGE
        };
        let x = self.x();
        x.tf.crit_checks = js::min(x.tf.crit_checks + 1.0, 65535.0);
        if !crit {
            return false;
        }
        if rapid {
            // Pay for the whole window up front, never more than the bucket cap.
            damage *= crit::RAPID_DURATION / mode.time_fire_delay;
            if damage * crit::MULTIPLIER > crit::bucket::CAP {
                damage = crit::bucket::CAP / crit::MULTIPLIER;
            }
        }
        let allowed = x.withdraw_from_crit_bucket(damage, script.melee_weapon);
        if allowed && rapid {
            x.tf.crit_time = t + crit::RAPID_DURATION;
        }
        allowed
    }

    /// CTFWeaponBaseMelee::CalcIsAttackCriticalHelper.
    fn melee_crit(&mut self, cmd: &UserCmd) -> bool {
        let Some(script) = self.script() else { return false };
        if self.crit_boosted() {
            return true;
        }
        let base = crit::CHANCE_MELEE * self.crit_mult();
        let chance = self.hook("mult_crit_chance", base);
        let mut stream = self.crit_stream(cmd, true);
        let x = self.x();
        let damage = x.stats.damage;
        x.add_to_crit_bucket(damage);
        x.tf.crit_checks = js::min(x.tf.crit_checks + 1.0, 65535.0);
        let crit = f64::from(stream.random_int(0, crit::RANDOM_RANGE as i32 - 1)) < chance * crit::RANDOM_RANGE;
        crit && x.withdraw_from_crit_bucket(damage, script.melee_weapon)
    }

    // ── Reloading ───────────────────────────────────────────────────────────

    pub fn set_reload_timer(&mut self, time: f64) {
        let t = self.now();
        let x = self.x();
        x.tf.reload_prior_next_fire = x.next_primary_attack;
        let end = t + js::max(time, 0.00001);
        x.tf.next_attack = end;
        x.next_primary_attack = js::max(end, x.tf.reload_prior_next_fire);
        x.time_weapon_idle = end;
    }

    pub fn reload(&mut self) -> bool {
        // The Wrangler has nothing to load.
        if self.kind() == Kind::Wrangler {
            return false;
        }
        // The bow waits for the refire.
        if self.kind() == Kind::Bow {
            return false;
        }
        // Never while a sticky charge is held.
        if self.kind() == Kind::Sticky && self.x().tf.charge_begin_time > 0.0 {
            return false;
        }
        if self.kind() == Kind::Sniper {
            return true;
        }
        let x = self.x();
        if !x.uses_clip() {
            return false;
        }
        if x.reload_mode == TF_RELOAD_START {
            let full = x.clip >= x.stats.max_clip;
            if self.reserve() <= 0.0 || full {
                return false;
            }
        }
        if self.x().stats.reloads_singly { self.reload_singly() } else { self.default_reload() }
    }

    fn default_reload(&mut self) -> bool {
        if self.x().in_reload {
            return false;
        }
        let x = self.x();
        let room = x.clip < x.stats.max_clip;
        if !(room && self.reserve() > 0.0) {
            return false;
        }
        self.weapon_sound("reload");
        self.animate(PLAYERANIMEVENT_RELOAD);
        self.send_anim(act::VM_RELOAD);
        let time = self.x().stats.reload_time;
        self.set_reload_timer(time);
        self.x().in_reload = true;
        true
    }

    fn reload_singly(&mut self) -> bool {
        let t = self.now();
        if self.x().next_primary_attack > t {
            return false;
        }
        match self.x().reload_mode {
            TF_RELOAD_START => {
                self.send_anim(act::RELOAD_START);
                let time = self.x().stats.reload_start_time;
                self.set_reload_timer(time);
                let x = self.x();
                x.reload_mode = TF_RELOADING;
                x.tf.reload_start_clip = x.clip;
                true
            }
            TF_RELOADING => {
                if self.x().time_weapon_idle > t {
                    return false;
                }
                let x = self.x();
                let first = x.clip == x.tf.reload_start_clip;
                self.animate(if first { PLAYERANIMEVENT_RELOAD } else { PLAYERANIMEVENT_RELOAD_LOOP });
                self.send_anim(act::VM_RELOAD);
                let time = self.x().stats.reload_time;
                self.set_reload_timer(time);
                self.weapon_sound("reload");
                self.x().reload_mode = TF_RELOADING_CONTINUE;
                true
            }
            TF_RELOADING_CONTINUE => {
                if self.x().time_weapon_idle > t {
                    return false;
                }
                self.increment_ammo();
                let reserve = self.reserve();
                let x = self.x();
                let done = x.clip == x.stats.max_clip || reserve <= 0.0;
                x.reload_mode = if done { TF_RELOAD_FINISH } else { TF_RELOADING };
                true
            }
            _ => {
                self.send_anim(act::RELOAD_FINISH);
                self.animate(PLAYERANIMEVENT_RELOAD_END);
                self.x().reload_mode = TF_RELOAD_START;
                true
            }
        }
    }

    fn increment_ammo(&mut self) {
        let slot = self.slot;
        let Some(p) = self.w.tf_player_mut(self.id) else { return };
        let Some(x) = &mut p.weapons[slot] else { return };
        if x.kind.is_energy() {
            x.clip = js::min(x.stats.max_clip, x.clip + super::energy::recharge_cost(x.kind));
            return;
        }
        let a = &mut p.ammo[x.stats.ammo_type];
        if *a > 0 && x.clip < x.stats.max_clip {
            x.clip += 1.0;
            *a -= 1;
        }
    }

    /// Uses `amount` from the clip, or from the reserve.
    pub fn consume_ammo(&mut self, amount: f64) {
        let slot = self.slot;
        let Some(p) = self.w.tf_player_mut(self.id) else { return };
        let Some(x) = &mut p.weapons[slot] else { return };
        if x.stats.ammo_type == TF_AMMO_DUMMY {
            return;
        }
        if x.uses_clip() {
            x.clip = js::max(0.0, x.clip - amount);
        } else {
            let a = &mut p.ammo[x.stats.ammo_type];
            *a = js::to_int32(js::max(0.0, f64::from(*a) - amount));
        }
    }

    // ── The effect bar ──────────────────────────────────────────────────────

    /// CheckEffectBarRegen: no weapon written has an effect bar of its own, so a charge only comes back.
    fn check_effect_bar(&mut self) {
        let t = self.now();
        let x = self.x();
        let (due, kind) = (x.tf.effect_bar_regen_time, x.stats.ammo_type);
        if due == 0.0 {
            return;
        }
        let Some(p) = self.player() else { return };
        if p.ammo[kind] == p.max_ammo[kind] {
            self.x().tf.effect_bar_regen_time = 0.0;
        } else if due < t {
            self.x().tf.effect_bar_regen_time = 0.0;
            if let Some(p) = self.w.tf_player_mut(self.id)
                && p.ammo[kind] < p.max_ammo[kind]
            {
                p.give_ammo(1.0, kind);
            }
        }
    }
}

impl Weapon {
    /// The item's sound for a category, else the script's.
    pub fn sound_name(&self, category: &str) -> Option<&'static str> {
        let sounds = match super::super::data::STOCK_WEAPONS.get(&self.stats.defindex) {
            Some(item) if !item.sounds.is_empty() => Some(&item.sounds),
            // An unlock plays its base's sounds, one with a class of its own its own.
            _ => match super::super::data::UNLOCK_WEAPON_SCRIPTS.get(&self.stats.classname) {
                Some(u) if u.own_class => Some(&u.own_sounds),
                Some(u) => u.base.as_deref().and_then(|b| super::super::data::WEAPON_SCRIPTS.get(b)).map(|s| &s.sounds),
                None => weapon_script(&self.stats.classname).map(|s| &s.sounds),
            },
        };
        sounds?.get(category).map(String::as_str).filter(|n| !n.is_empty())
    }

    pub fn send_anim(&mut self, activity: i32) {
        self.tf.vm_activity = activity;
        self.tf.vm_activity_seq = (self.tf.vm_activity_seq + 1) & 255;
    }

    fn add_to_crit_bucket(&mut self, amount: f64) {
        if self.tf.crit_bucket < crit::bucket::CAP {
            self.tf.crit_bucket = js::min(self.tf.crit_bucket + amount, crit::bucket::CAP);
        }
    }

    fn withdraw_from_crit_bucket(&mut self, damage: f64, melee: bool) -> bool {
        self.tf.crit_requests = js::min(self.tf.crit_requests + 1.0, 65535.0);
        let mult = if melee {
            crit::bucket::MELEE_COST_MULT
        } else {
            let ratio = self.tf.crit_requests / self.tf.crit_checks;
            remap_val_clamped(ratio, 0.1, 1.0, 1.0, crit::bucket::RANGED_COST_MULT_MAX)
        };
        let cost = damage * crit::MULTIPLIER * mult;
        if cost > self.tf.crit_bucket {
            return false;
        }
        self.tf.crit_bucket -= cost;
        if self.tf.crit_bucket < crit::bucket::BOTTOM {
            self.tf.crit_bucket = crit::bucket::BOTTOM;
        }
        true
    }
}

// ── The frame ───────────────────────────────────────────────────────────────

fn update_crit_tracker(cx: &mut Cx) {
    let (tick, server) = (cx.w.tick_count, cx.w.options.is_server);
    if let Some(p) = cx.w.tf_player_mut(cx.id) {
        let damage = p.stats.damage;
        p.crit.update(tick, server, damage);
    }
}

/// Airborne conditions end on ground contact.
fn airborne_cond_think(cx: &mut Cx) {
    let Some(p) = cx.w.tf_player_mut(cx.id) else { return };
    if p.mv.flags & FL_ONGROUND == 0 {
        return;
    }
    if p.cond.has(tf_cond::KNOCKED_INTO_AIR) {
        p.cond.remove(tf_cond::KNOCKED_INTO_AIR);
    }
    p.mv.conds &= !MOVE_COND_AIR_CURRENT;
}

pub fn item_post_frame(cx: &mut Cx, cmd: &UserCmd) {
    generic_item_post_frame(cx, cmd);
}

pub(super) fn generic_item_post_frame(cx: &mut Cx, cmd: &UserCmd) {
    if cx.kind().is_melee() {
        melee::self_mark(cx);
    }
    update_crit_tracker(cx);
    airborne_cond_think(cx);
    if cx.x().tf.next_attack > cx.now() {
        item_busy_frame(cx, cmd);
    } else {
        match cx.kind() {
            Kind::Bow => super::bow::item_post_frame(cx, cmd),
            Kind::Cannon => super::cannon::item_post_frame(cx, cmd),
            Kind::DragonsFury => super::dragons_fury::item_post_frame(cx, cmd),
            _ => tf_item_post_frame(cx, cmd),
        }
    }
    super::energy::after_frame(cx, cmd);
    cx.check_effect_bar();
    spy_think(cx);
    if cx.kind() == Kind::DragonsFury {
        super::dragons_fury::update_pressure(cx);
    }
}

/// The watch and the kit think whether they are out or not.
fn spy_think(cx: &mut Cx) {
    match cx.kind() {
        Kind::InvisWatch => spy::cloak_think(cx),
        Kind::DisguiseKit => spy::disguise_think(cx),
        _ => {}
    }
}

pub fn item_holster_frame(cx: &mut Cx) {
    update_crit_tracker(cx);
    cx.check_effect_bar();
    if cx.kind() == Kind::Medigun {
        medigun::charge_think(cx);
    }
    spy_think(cx);
}

/// What `Deploy` adds to the base's.
pub fn deployed(cx: &mut Cx) {
    if cx.kind() == Kind::Medigun {
        medigun::deployed(cx);
    }
    if cx.kind() == Kind::Sticky {
        cx.x().tf.charge_begin_time = 0.0;
    }
    let x = cx.x();
    x.next_secondary_attack = js::max(x.next_secondary_attack, x.next_primary_attack);
    x.tf.next_attack = x.next_primary_attack;
    x.tf.fire_on_empty = false;
    cx.send_anim(act::VM_DRAW);
    cx.weapon_sound("deploy");
}

fn item_busy_frame(cx: &mut Cx, cmd: &UserCmd) {
    busy_frame(cx, cmd);
    if cx.kind() == Kind::Medigun {
        medigun::charge_think(cx);
    }
}

fn busy_frame(cx: &mut Cx, cmd: &UserCmd) {
    // Stickies detonate while busy too.
    if cx.kind() == Kind::Sticky && cmd.buttons & IN_ATTACK2 != 0 {
        secondary_attack(cx, cmd);
    }
    let t = cx.now();
    let buttons = cmd.buttons;
    if buttons & IN_ATTACK2 != 0 && !cx.x().in_attack2 {
        cx.class_skill();
        cx.x().in_attack2 = true;
    } else if buttons & IN_ATTACK2 == 0 && cx.x().in_attack2 {
        cx.x().in_attack2 = false;
    }
    let x = cx.x();
    if buttons & IN_ATTACK != 0 && x.clip > 0.0 {
        let mut abort = false;
        if x.stats.reloads_singly {
            if x.reload_mode != TF_RELOAD_START {
                x.reload_mode = TF_RELOAD_START;
                abort = true;
            }
        } else if x.in_reload && t >= x.tf.reload_prior_next_fire {
            abort = true;
        }
        if abort {
            let idle = cx.idle_time();
            let x = cx.x();
            x.abort_reload();
            x.tf.next_attack = t;
            x.next_primary_attack = js::max(t, x.tf.reload_prior_next_fire);
            x.time_weapon_idle = t + idle;
        }
    }
}

pub(super) fn tf_item_post_frame(cx: &mut Cx, cmd: &UserCmd) {
    let kind = cx.kind();
    if kind == Kind::Sniper {
        sniper::item_post_frame(cx, cmd);
        return;
    }
    if kind == Kind::Flamethrower {
        flamethrower::item_post_frame(cx, cmd);
        return;
    }
    if kind == Kind::Medigun {
        medigun::item_post_frame(cx, cmd);
        return;
    }
    if kind == Kind::Minigun {
        let t = cx.now();
        cx.x().tf.next_empty_sound_time = t + 1.0;
    }
    if kind == Kind::Knife {
        melee::backstab_vm_think(cx, cmd);
    }
    if kind.is_melee() {
        melee::pending_smack(cx, cmd);
    }
    let mut buttons = cmd.buttons;
    let reserve = cx.reserve();
    let auto_reload = cx.player().is_some_and(|p| p.auto_reload);
    let x = cx.x();
    let needs_reload = x.uses_clip() && x.clip < x.stats.max_clip && reserve > 0.0;
    if auto_reload && x.uses_clip() && buttons & (IN_ATTACK | IN_ATTACK2) == 0 && needs_reload {
        buttons |= IN_RELOAD;
    }
    if x.in_attack && buttons & IN_ATTACK == 0 {
        x.in_attack = false;
    }
    if x.in_attack2 && buttons & IN_ATTACK2 == 0 {
        x.in_attack2 = false;
    }
    base_item_post_frame(cx, cmd, buttons);
    if cx.x().stats.reloads_singly {
        reload_singly_post_frame(cx);
    }
    if kind == Kind::Sticky {
        gun::sticky_release(cx, cmd);
    }
    if kind == Kind::Minigun {
        minigun::update_sound(cx);
    }
}

/// CBaseCombatWeapon::ItemPostFrame.
fn base_item_post_frame(cx: &mut Cx, cmd: &UserCmd, buttons: u32) {
    let t = cx.now();
    if cx.x().uses_clip() {
        check_reload(cx);
    }
    if buttons & IN_ATTACK2 != 0 && cx.x().next_secondary_attack <= t {
        secondary_attack(cx, cmd);
    }
    if buttons & IN_ATTACK != 0 && cx.x().next_primary_attack <= t {
        let reserve = cx.reserve();
        // The script's melee weapon: a banner or a lunch box is one too.
        let melee = cx.script().is_some_and(|s| s.melee_weapon);
        let x = cx.x();
        let empty = !melee
            && ((x.uses_clip() && x.clip <= 0.0)
                || (!x.uses_clip() && x.stats.ammo_type != TF_AMMO_DUMMY && reserve <= 0.0));
        if empty {
            fire_on_empty(cx);
        } else {
            if cx.pressed(cmd, IN_ATTACK) || cx.released(cmd, IN_ATTACK2) {
                cx.x().next_primary_attack = t;
            }
            primary_attack(cx, cmd);
            cx.x().in_attack = true;
        }
    }
    if buttons & IN_ATTACK == 0 {
        cx.x().tf.fire_on_empty = false;
    }
    let x = cx.x();
    if buttons & IN_RELOAD != 0 && x.next_primary_attack <= t && x.uses_clip() && !x.in_reload {
        cx.reload();
    }
    let x = cx.x();
    if buttons & (IN_ATTACK | IN_ATTACK2) == 0 && !(x.uses_clip() && buttons & IN_RELOAD != 0) && !x.in_reload {
        weapon_idle(cx, cmd);
    }
}

/// HandleFireOnEmpty: TF2 never switches away, it reloads.
pub fn fire_on_empty(cx: &mut Cx) {
    if cx.kind() == Kind::Minigun {
        minigun::fire_on_empty(cx);
        return;
    }
    let t = cx.now();
    if cx.x().tf.fire_on_empty {
        let reserve = cx.reserve();
        let x = cx.x();
        if x.uses_clip() && x.clip <= 0.0 && reserve > 0.0 && x.next_secondary_attack <= t {
            cx.reload();
        }
        return;
    }
    if cx.x().tf.next_empty_sound_time < t {
        cx.weapon_sound("empty");
        cx.send_anim(act::VM_DRYFIRE);
        cx.x().tf.next_empty_sound_time = t + EMPTY_SOUND_INTERVAL;
    }
    cx.x().tf.fire_on_empty = true;
}

fn check_reload(cx: &mut Cx) {
    let t = cx.now();
    let slot = cx.slot;
    let Some(p) = cx.w.tf_player_mut(cx.id) else { return };
    let Some(x) = &mut p.weapons[slot] else { return };
    if x.stats.reloads_singly || !(x.in_reload && x.next_primary_attack <= t) {
        return;
    }
    let a = &mut p.ammo[x.stats.ammo_type];
    let take = js::min(x.stats.max_clip - x.clip, f64::from(*a));
    x.clip += take;
    *a = js::to_int32(f64::from(*a) - take);
    x.next_primary_attack = t;
    x.next_secondary_attack = t;
    x.in_reload = false;
}

fn reload_singly_post_frame(cx: &mut Cx) {
    let t = cx.now();
    if cx.x().time_weapon_idle > t {
        return;
    }
    if cx.kind().is_energy() {
        if cx.x().clip < cx.x().stats.max_clip {
            cx.reload();
        }
        return;
    }
    let reserve = cx.reserve();
    let x = cx.x();
    if (x.clip == 0.0 && reserve > 0.0) || x.reload_mode != TF_RELOAD_START {
        cx.reload();
    }
}

fn primary_attack(cx: &mut Cx, cmd: &UserCmd) {
    match cx.kind() {
        Kind::Stub | Kind::InvisWatch | Kind::DisguiseKit => {}
        Kind::Bow => super::bow::primary(cx),
        Kind::Wrangler => super::engineer::wrangler_primary(cx),
        Kind::MechanicalArm => super::engineer::arm_primary(cx, cmd),
        Kind::Cannon => super::cannon::primary(cx, cmd),
        Kind::Raygun | Kind::ParticleCannon | Kind::Manmelter => super::energy::primary(cx, cmd),
        Kind::Lunchbox | Kind::Buff | Kind::Parachute | Kind::Jar | Kind::Flare => super::unlock::primary(cx, cmd),
        Kind::Sticky => gun::sticky_primary(cx, cmd),
        Kind::Knife => melee::knife_primary(cx, cmd),
        Kind::Fists => melee::punch(cx, cmd, TF_WEAPON_PRIMARY_MODE),
        k if k.is_melee() => melee::primary(cx, cmd),
        Kind::Revolver => gun::revolver_primary(cx, cmd),
        Kind::Minigun => minigun::shared_attack(cx, cmd),
        _ => gun::primary(cx, cmd),
    }
}

pub const TF_WEAPON_PRIMARY_MODE: i32 = 0;
pub const TF_WEAPON_SECONDARY_MODE: i32 = 1;

fn secondary_attack(cx: &mut Cx, cmd: &UserCmd) {
    let t = cx.now();
    if super::unlock::secondary(cx, cmd) {
        return;
    }
    match cx.kind() {
        Kind::Sticky => gun::sticky_class_skill(cx),
        Kind::Minigun => minigun::shared_attack(cx, cmd),
        Kind::Fists => melee::punch(cx, cmd, TF_WEAPON_SECONDARY_MODE),
        k if k.is_melee() => melee::secondary(cx),
        _ => {
            if cx.x().stats.weapon_id == TF_WEAPON_SODA_POPPER {
                if let Some(p) = cx.w.tf_player_mut(cx.id) {
                    crate::game::items::effects::activate_soda_popper_hype(p);
                }
                return;
            }
            if cx.x().in_attack2 {
                return;
            }
            cx.class_skill();
            let x = cx.x();
            x.in_attack2 = true;
            x.next_secondary_attack = t + DEFAULT_SECONDARY_DELAY;
        }
    }
}

fn weapon_idle(cx: &mut Cx, cmd: &UserCmd) {
    if cx.kind() == Kind::Bow && super::bow::idle(cx, cmd) {
        return;
    }
    if cx.kind() == Kind::Minigun {
        minigun::idle(cx, cmd);
        return;
    }
    if cx.kind() == Kind::Sticky {
        let held = {
            let x = cx.x();
            x.tf.charge_begin_time > 0.0 && x.clip > 0.0
        };
        if held && cx.released(cmd, IN_ATTACK) {
            cx.x().tf.wants_to_shoot = true;
        }
        if cx.x().tf.wants_to_shoot {
            gun::sticky_launch(cx, cmd);
            return;
        }
    }
    base_weapon_idle(cx, cmd);
}

/// CTFWeaponBase::WeaponIdle.
pub fn base_weapon_idle(cx: &mut Cx, _cmd: &UserCmd) {
    let t = cx.now();
    let x = cx.x();
    if x.time_weapon_idle > t {
        return;
    }
    if !(x.stats.reloads_singly && x.reload_mode != TF_RELOAD_START) {
        cx.send_anim(act::VM_IDLE);
        let idle = cx.idle_time();
        cx.x().time_weapon_idle = t + idle;
    }
}

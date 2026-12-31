//! PlayerRunCommand (weapon select, movement, weapon frame) and the per-tick think.

use super::*;
use crate::collision::CollisionWorld;
use crate::events::SoundEvent;
use crate::game::damage_info::*;
use crate::game::damage_push::TF_PLAYER_ENEMY_BLASTED_ME;
use crate::game::movement::*;
use crate::game::v::remap_clamped;
use crate::game::weapon::WEAPON_SLOTS;
use crate::game::weapons;
use crate::game::world::EntityFilter;
use crate::types::WORLD_ENTITY;

/// The MOVE_COND_* bits the game owns.
const GAME_MOVE_CONDS: u32 =
    MOVE_COND_TAUNTING | MOVE_COND_BURNING | MOVE_COND_BLAST_JUMPING | MOVE_COND_SHIELD_CHARGE | MOVE_COND_LOSER;
const UNLOCK_MOVE_CONDS: u32 = MOVE_COND_CONTROL_STUNNED | MOVE_COND_LOSER_STUNNED | MOVE_COND_SODAPOPPER_HYPE;
const DEMO_CHARGE_YAW_CAP: f64 = 0.45;
const DEMO_CHARGE_DRAIN_TIME: f64 = 1.5;
const DEMO_CHARGE_REGEN_RATE: f64 = 8.3;
const ENERGY_DRINK_CONSUME_RATE: f64 = 12.5;

/// TeamFortress_CalculateMaxSpeed. `follow` stops two Medics healing each other going round.
pub(crate) fn compute_max_speed(w: &World, rules: &GameRules, id: i32, follow: bool) -> f64 {
    let (Some(e), Some(p)) = (w.entity(id), w.tf_player(id)) else { return 0.0 };
    let x = p.active_weapon();
    let c = |c: usize| p.cond.has(c);
    let team_win = match rules.state {
        crate::game::rules::GR_STATE_TEAM_WIN if e.team == rules.winning_team => class_speeds::TeamWin::Winner,
        crate::game::rules::GR_STATE_TEAM_WIN => class_speeds::TeamWin::Loser,
        _ => class_speeds::TeamWin::None,
    };
    let mut s = class_speeds::MaxSpeedInput {
        class_index: p.player_class,
        cannot_move: !rules.can_player_move(),
        disguise_class: if c(tf_cond::DISGUISED) { p.disguise_class } else { 0 },
        stealthed: c(tf_cond::STEALTHED),
        aiming: c(tf_cond::AIMING),
        speed_boost: c(tf_cond::SPEED_BOOST),
        team_win,
        weapon_speed_mod: Some(x.map_or(1.0, |x| {
            // Carrying a building slows the Engineer.
            let carrying = x.kind == weapons::Kind::Builder
                && !x.tf.sapper_mode
                && crate::game::buildings::carried_object_of(w, id).is_some();
            if carrying { crate::game::data::building::CARRY_SPEED_MULT } else { x.stats.speed_mod }
        })),
        shield_charging: c(tf_cond::SHIELD_CHARGE),
        move_speed_mult: Some(p.hook_player("mult_player_movespeed", 1.0)),
        active_weapon_speed_mult: Some(x.map_or(1.0, |x| p.hook_weapon(x, false, "mult_player_movespeed_active", 1.0))),
        aiming_speed_mult: Some(p.hook_player("mult_player_aiming_movespeed", 1.0)),
        sword_speed_mod: Some(1.0),
        heavy_energy_buff: p.player_class == TF_CLASS_HEAVYWEAPONS && c(tf_cond::ENERGY_BUFF),
        ..Default::default()
    };
    s.aiming_with_bow = x.is_some_and(|x| x.stats.weapon_id == tf_weapon::COMPOUND_BOW);
    if c(tf_cond::TAUNTING) {
        s.cannot_move = true;
    }
    // Medics match their heal target's speed.
    if follow
        && p.player_class == TF_CLASS_MEDIC
        && x.is_some_and(|x| x.stats.weapon_id == tf_weapon::MEDIGUN)
        && p.heal_target != id
        && w.entity(p.heal_target).is_some()
        && w.tf_player(p.heal_target).is_some()
    {
        s.heal_target_max_speed = Some(compute_max_speed(w, rules, p.heal_target, false));
    }
    class_speeds::calculate_max_speed(&s)
}

/// What movement reads from the game.
fn sync_move_inputs(w: &mut World, rules: &GameRules, id: i32) {
    let Some(team) = w.entity(id).map(|e| e.team) else { return };
    let max_speed = {
        let Some(p) = w.tf_player_mut(id) else { return };
        p.mv.team = team;
        p.mv.class_index = p.player_class;
        p.mv.dead = p.life_state != LIFE_ALIVE;
        if p.life_state == LIFE_ALIVE && p.mv.move_type != MOVETYPE_NOCLIP {
            p.mv.move_type = MOVETYPE_WALK;
        }
        compute_max_speed(w, rules, id, true)
    };
    let Some(p) = w.tf_player_mut(id) else { return };
    p.mv.max_speed = max_speed;
    let mut conds = 0;
    for (cond, bit) in [
        (tf_cond::TAUNTING, MOVE_COND_TAUNTING),
        (tf_cond::BURNING, MOVE_COND_BURNING),
        (tf_cond::BLASTJUMPING, MOVE_COND_BLAST_JUMPING),
        (tf_cond::SHIELD_CHARGE, MOVE_COND_SHIELD_CHARGE),
    ] {
        if p.cond.has(cond) {
            conds |= bit;
        }
    }
    if rules.is_humiliated(team) {
        conds |= MOVE_COND_LOSER;
    }
    // unlockMoveInputs, with no stun.
    if p.cond.has(tf_cond::SODAPOPPER_HYPE) {
        conds |= MOVE_COND_SODAPOPPER_HYPE;
    }
    p.mv.stun_amount = 0.0;
    p.mv.stun_forward_only = false;
    write_move_attributes(p);
    p.mv.conds = (p.mv.conds & !(GAME_MOVE_CONDS | UNLOCK_MOVE_CONDS)) | conds;
    if rules.can_player_move() {
        p.mv.flags &= !FL_FROZEN;
    } else {
        p.mv.flags |= FL_FROZEN;
    }
}

/// Mirrors movement's results onto the entity (flags, ground, hull).
pub(super) fn sync_from_move(w: &mut World, id: i32) {
    let Some(p) = w.tf_player(id) else { return };
    let (flags, ground, ducked, yaw) = (p.mv.flags, p.mv.ground_entity, p.mv.ducked, p.eye_angles.y);
    let Some(e) = w.entity_mut(id) else { return };
    e.flags = (e.flags & !(FL_ONGROUND | FL_DUCKING)) | (flags & (FL_ONGROUND | FL_DUCKING));
    e.ground_entity = ground;
    (e.mins, e.maxs) = if ducked { (VEC_DUCK_HULL_MIN, VEC_DUCK_HULL_MAX) } else { (VEC_HULL_MIN, VEC_HULL_MAX) };
    e.angles.y = yaw;
}

/// The entity's kinematics into the movement state (the TypeScript shares the vectors).
fn to_move(w: &mut World, id: i32) -> Option<MoveState> {
    let e = w.entity(id)?;
    let (o, v, b) = (e.origin, e.velocity, e.base_velocity);
    let p = w.tf_player_mut(id)?;
    p.mv.origin = o;
    p.mv.velocity = v;
    p.mv.base_velocity = b;
    Some(p.mv.clone())
}

fn from_move(w: &mut World, id: i32, state: &MoveState) {
    if let Some(p) = w.tf_player_mut(id) {
        p.mv = state.clone();
    }
    if let Some(e) = w.entity_mut(id) {
        e.origin = state.origin;
        e.velocity = state.velocity;
        e.base_velocity = state.base_velocity;
    }
}

struct Host<'a> {
    w: &'a mut World,
    rules: &'a mut GameRules,
    id: i32,
    filter: EntityFilter,
}

impl Host<'_> {
    /// Runs a game effect in the middle of movement, with the player as movement has it.
    fn during(&mut self, state: &mut MoveState, f: impl FnOnce(&mut World, &mut GameRules, i32)) {
        from_move(self.w, self.id, state);
        f(self.w, self.rules, self.id);
        if let Some(s) = to_move(self.w, self.id) {
            *state = s;
        }
    }
}

impl MoveHost for Host<'_> {
    fn world(&self) -> &dyn CollisionWorld {
        self.w
    }
    fn filter(&self, entity: i32, mask: u32) -> bool {
        self.w.should_hit(&self.filter, entity, mask)
    }
    fn curtime(&self) -> f64 {
        self.w.curtime
    }
    fn entity_index(&self) -> i64 {
        i64::from(self.id)
    }
    fn is_player(&self, entity: i32) -> bool {
        self.w.tf_player(entity).is_some()
    }
    fn entity_velocity(&self, entity: i32) -> Vec3 {
        self.w.entity(entity).map_or(Vec3::ZERO, |e| e.velocity)
    }

    fn on_fall_damage(&mut self, state: &mut MoveState, speed: f64) {
        self.during(state, |w, rules, id| on_fall_damage(w, rules, id, speed));
    }
    fn on_land(&mut self, state: &mut MoveState, _speed: f64) {
        self.during(state, |w, _, id| {
            if let Some(p) = w.tf_player_mut(id)
                && p.blast_jump_state != 0
            {
                p.clear_blast_jump_state();
            }
        });
    }
    fn on_jump(&mut self, _state: &mut MoveState, air_dash: bool) {
        if !air_dash && let Some(p) = self.w.tf_player_mut(self.id) {
            p.do_animation_event(PLAYERANIMEVENT_JUMP);
        }
    }
    fn on_footstep(&mut self, _state: &mut MoveState, surface: &str, volume: f64) {
        let bot = self.w.tf_player(self.id).is_some_and(|p| p.is_bot);
        let mut sound = SoundEvent {
            name: format!("Player.Footstep.{surface}"),
            entity: self.id,
            volume: Some(volume),
            ..Default::default()
        };
        sound.recipients.not_to = (!bot).then_some(self.id);
        self.w.emit_sound(sound);
    }
    fn on_water_level_change(&mut self, _state: &mut MoveState, _old: i32, level: i32, _splash: bool) {
        if level >= WL_WAIST
            && let Some(p) = self.w.tf_player_mut(self.id)
        {
            p.extinguish();
        }
    }
}

fn on_fall_damage(w: &mut World, rules: &mut GameRules, id: i32, speed: f64) {
    let spread = w.random.random_float(0.8, 1.2);
    let Some(e) = w.entity(id) else { return };
    let dmg = class_speeds::tf_fall_damage(speed, e.max_health, spread);
    if dmg <= 0.0 {
        return;
    }
    let info = DamageInfo {
        attacker: WORLD_ENTITY,
        inflictor: WORLD_ENTITY,
        damage: dmg,
        damage_type: DMG_FALL,
        position: e.origin,
        ..Default::default()
    };
    w.apply_damage(rules, id, &info);
    w.emit_sound(SoundEvent { name: "Player.FallDamage".into(), entity: id, ..Default::default() });
}

fn move_player(w: &mut World, rules: &mut GameRules, id: i32, cmd: &UserCmd) {
    let Some(mut state) = to_move(w, id) else { return };
    let filter = EntityFilter { pass: Some(id), group: collision_group::PLAYER_MOVEMENT, ..Default::default() };
    let mut host = Host { w, rules, id, filter };
    player_move(&mut state, cmd, &mut host);
    from_move(w, id, &state);
}

fn alive(w: &World, id: i32) -> bool {
    w.entity(id).is_some() && w.tf_player(id).is_some_and(|p| p.life_state == LIFE_ALIVE)
}

fn charge_yaw_cap() -> f64 {
    DEMO_CHARGE_YAW_CAP * remap_clamped(TICK_INTERVAL, TICK_INTERVAL * 0.2, TICK_INTERVAL * 2.0, 0.25, 2.0)
}

/// CBasePlayer::PlayerRunCommand.
pub fn run_command(w: &mut World, rules: &mut GameRules, id: i32, cmd: &UserCmd) {
    let mut cmd = *cmd;
    let Some(p) = w.tf_player_mut(id) else { return };
    if p.life_state == LIFE_ALIVE {
        // The charge's turn limit (unlockPreCommand).
        if p.cond.has(tf_cond::SHIELD_CHARGE) {
            let cap = p.hook_player("charge_turn_control", 1.0) * charge_yaw_cap();
            let mut d = cmd.view_angles.y - p.charge_yaw;
            d -= 360.0 * js::round(d / 360.0);
            d = d.clamp(-cap, cap);
            cmd.view_angles.y = p.charge_yaw + d;
        }
        p.charge_yaw = cmd.view_angles.y;
    }
    p.eye_angles = cmd.view_angles;
    p.buttons = cmd.buttons;

    if p.life_state != LIFE_ALIVE {
        if p.observer_mode == OBS_MODE_ROAMING {
            p.mv.move_type = MOVETYPE_OBSERVER;
            move_player(w, rules, id, &cmd);
        }
        copy_last_cmd(w, id, &cmd);
        return;
    }

    if cmd.weapon_select > 0 {
        switch_to_slot(w, rules, id, cmd.weapon_select - 1);
    }

    sync_move_inputs(w, rules, id);
    move_player(w, rules, id, &cmd);
    sync_from_move(w, id);
    if !alive(w, id) {
        return;
    }
    let server = w.options.is_server;
    let vz = w.entity(id).map_or(0.0, |e| e.velocity.z);
    if let Some(p) = w.tf_player_mut(id) {
        let grounded = p.mv.flags & FL_ONGROUND != 0;
        if p.taken_blast_damage && grounded {
            p.taken_blast_damage = false;
        } else if server && p.taken_blast_damage && !grounded && vz > 250.0 && !p.in_air_due_to_explosion() {
            p.set_blast_jump_state(TF_PLAYER_ENEMY_BLASTED_ME);
        }
    }

    // Weapons: the active one runs its frame, the others their holster frame.
    let active = w.tf_player(id).and_then(|p| usize::try_from(p.active_slot).ok());
    for slot in 0..WEAPON_SLOTS {
        if Some(slot) != active {
            weapons::item_holster_frame(w, rules, id, slot, &cmd);
        }
    }
    let team = w.entity(id).map_or(0, |e| e.team);
    if let Some(active) = active
        && !(rules.is_humiliated(team) && cmd.buttons & IN_ATTACK != 0)
    {
        weapons::item_post_frame(w, rules, id, active, &cmd);
    }
    if !alive(w, id) {
        return;
    }
    w.touch_triggers(rules, id);
    copy_last_cmd(w, id, &cmd);
}

fn copy_last_cmd(w: &mut World, id: i32, cmd: &UserCmd) {
    if let Some(p) = w.tf_player_mut(id) {
        p.last_cmd = *cmd;
        p.last_cmd.weapon_select = 0;
    }
}

/// SDK: GetMaxBuffedHealth.
pub(crate) fn max_buffed_health(health: f64, max_health: f64, mult: f64, ignore_over: bool) -> f64 {
    let boosted = (max_health * mult / 5.0).floor() * 5.0;
    if ignore_over { boosted } else { js::max(js::max(boosted, max_health), health) }
}

/// TakeHealth; `over` is DMG_IGNORE_MAXHEALTH.
pub fn take_health(w: &mut World, id: i32, amount: f64, over: bool) -> f64 {
    if !w.is_alive(id) {
        return 0.0;
    }
    let Some(e) = w.entity_mut(id) else { return 0.0 };
    let before = e.health;
    if over {
        e.health += amount.floor();
    } else {
        if e.health >= e.max_health {
            return 0.0;
        }
        e.health = js::min(e.max_health, e.health + amount.floor());
    }
    e.health - before
}

/// Healers, overheal decay, afterburn, the condition timers and regeneration.
pub fn server_think(w: &mut World, rules: &mut GameRules, id: i32) {
    if w.tf_player(id).is_none_or(|p| p.life_state != LIFE_ALIVE) {
        return;
    }
    let dt = TICK_INTERVAL;
    let t = w.curtime;

    // Healers.
    let mut decay = true;
    if w.tf_player(id).is_some_and(|p| !p.healers.is_empty()) {
        decay = false;
        let Some(p) = w.tf_player(id) else { return };
        let from_healers = p.hook_player("mult_health_fromhealers", 1.0);
        let from_medics = from_healers * p.hook_player("mult_healing_from_medics", 1.0);
        let mut i = 0;
        while let Some(h) = w.tf_player(id).and_then(|p| p.healers.get(i).copied()) {
            let Some(healer_is_player) = w.entity(h.id).map(|_| w.tf_player(h.id).is_some()) else {
                if let Some(p) = w.tf_player_mut(id) {
                    p.healers.remove(i);
                }
                continue;
            };
            let accum = h.accum + h.rate * dt * if h.dispenser { from_healers } else { from_medics };
            let Some((health, max)) = w.entity(id).map(|e| (e.health, e.max_health)) else { return };
            let cap = max_buffed_health(health, max, h.overheal_mult, false);
            let whole = accum.floor();
            if let Some(p) = w.tf_player_mut(id) {
                p.healers[i].accum = if whole > 0.0 { accum - whole } else { accum };
            }
            if whole > 0.0 {
                let room = js::max(0.0, cap - health);
                let healed = take_health(w, id, js::min(whole, room), true);
                if healed > 0.0
                    && healer_is_player
                    && h.id != id
                    && let Some(m) = w.tf_player_mut(h.id)
                {
                    m.stats.healing += healed;
                }
            }
            i += 1;
        }
        let Some(p) = w.tf_player_mut(id) else { return };
        if p.healers.is_empty() {
            p.cond.remove(tf_cond::HEALTH_BUFF);
        }
        if p.cond.has(tf_cond::BURNING) {
            p.afterburn_duration -= 2.0 * dt;
        }
    }

    // Overheal flag and decay.
    let Some((health, max)) = w.entity(id).map(|e| (e.health, e.max_health)) else { return };
    let Some(p) = w.tf_player_mut(id) else { return };
    if health > max {
        p.cond.add(tf_cond::HEALTH_OVERHEALED, crate::game::conditions::PERMANENT_CONDITION, NO_ENTITY);
    } else {
        p.cond.remove(tf_cond::HEALTH_OVERHEALED);
    }
    if decay && health > max {
        let boost = max_buffed_health(health, max, TF_MAX_HEALTH_BOOST, true) - max;
        p.heal_fraction += dt * (boost / TF_BOOST_DRAIN_TIME);
        let drain = p.heal_fraction.trunc();
        if drain > 0.0 {
            p.heal_fraction -= drain;
            if let Some(e) = w.entity_mut(id) {
                e.health = js::max(max, health - drain);
            }
        }
    } else if !decay {
        p.heal_fraction = 0.0;
    }

    afterburn(w, rules, id, t);
    if !alive(w, id) {
        return;
    }
    condition_think(w, id, dt);
    let Some(p) = w.tf_player_mut(id) else { return };
    p.cond.think(dt);
    regen_think(w, rules, id);
}

fn afterburn(w: &mut World, rules: &mut GameRules, id: i32, t: f64) {
    let Some(p) = w.tf_player_mut(id) else { return };
    if !p.cond.has(tf_cond::BURNING) {
        return;
    }
    if p.afterburn_duration <= 0.0 || p.mv.water_level >= WL_WAIST {
        p.extinguish();
        return;
    }
    if t < p.flame_burn_time {
        return;
    }
    if p.player_class != TF_CLASS_PYRO || p.cond.has(tf_cond::BURNING_PYRO) {
        let weapon = p.burn_weapon.and_then(|(owner, defindex)| {
            let o = w.tf_player(owner)?;
            let x = o.weapons.iter().flatten().find(|x| x.stats.defindex == defindex)?;
            Some((o.hook_weapon(x, true, "mult_wpn_burndmg", TF_BURNING_DMG), x.stats.weapon_id))
        });
        let Some(p) = w.tf_player(id) else { return };
        let info = DamageInfo {
            attacker: p.burn_attacker,
            inflictor: p.burn_attacker,
            weapon_id: p.burn_weapon_id,
            damage: weapon.map_or(TF_BURNING_DMG, |x| x.0),
            damage_type: DMG_BURN | DMG_PREVENT_PHYSICS_FORCE,
            custom_kill: match weapon.map(|x| x.1) {
                Some(tf_weapon::FLAREGUN) => TF_DMG_CUSTOM_BURNING_FLARE,
                Some(tf_weapon::COMPOUND_BOW) => TF_DMG_CUSTOM_BURNING_ARROW,
                _ => TF_DMG_CUSTOM_BURNING,
            },
            kill_icon: "tf_weapon_flamethrower".into(),
            position: super::damage::eye_position(w, id),
            ..Default::default()
        };
        w.apply_damage(rules, id, &info);
        if !alive(w, id) {
            return;
        }
    }
    if let Some(p) = w.tf_player_mut(id) {
        p.flame_burn_time = t + TF_BURNING_FREQUENCY;
        p.afterburn_duration -= TF_BURNING_FREQUENCY;
    }
}

/// The half of `unlockThink` that goes by conditions alone.
fn condition_think(w: &mut World, id: i32, dt: f64) {
    let t = w.curtime;
    let Some(p) = w.tf_player_mut(id) else { return };
    let healers = p.healers.len() as f64;
    if healers > 0.0 {
        for c in [tf_cond::URINE, tf_cond::BLEEDING, tf_cond::MAD_MILK, tf_cond::GAS] {
            if !p.cond.has(c) {
                continue;
            }
            let rem = p.cond.remaining[c];
            if rem < 0.0 {
                continue;
            }
            let extra = if c == tf_cond::URINE { healers * dt } else { healers * dt * 4.0 };
            p.cond.remaining[c] = js::max(rem - extra, 1e-6);
        }
    }
    if p.mv.water_level >= WL_WAIST {
        p.cond.remove(tf_cond::URINE);
        p.cond.remove(tf_cond::MAD_MILK);
        p.cond.remove(tf_cond::GAS);
    }
    if p.was_in_water && p.mv.water_level == 0 {
        p.water_exit_time = t;
    }
    p.was_in_water = p.mv.water_level > 0;
    let permanent = crate::game::conditions::PERMANENT_CONDITION;
    if p.mv.flags & FL_ONGROUND != 0 {
        p.mv.conds &= !(MOVE_COND_PARACHUTE_ACTIVE | MOVE_COND_PARACHUTE_DEPLOYED);
        p.cond.remove(tf_cond::PARACHUTE_ACTIVE);
        p.cond.remove(tf_cond::PARACHUTE_DEPLOYED);
    } else {
        if p.mv.conds & MOVE_COND_PARACHUTE_ACTIVE != 0 {
            p.cond.add(tf_cond::PARACHUTE_ACTIVE, permanent, NO_ENTITY);
        } else {
            p.cond.remove(tf_cond::PARACHUTE_ACTIVE);
        }
        if p.mv.conds & MOVE_COND_PARACHUTE_DEPLOYED != 0 {
            p.cond.add(tf_cond::PARACHUTE_DEPLOYED, permanent, NO_ENTITY);
        }
    }
    if p.player_class == TF_CLASS_SCOUT {
        if p.cond.has(tf_cond::SODAPOPPER_HYPE) {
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
            p.meters[2] = js::min(100.0, js::fround(p.meters[2] + dt * 3.3));
        }
    }
    if p.player_class == TF_CLASS_DEMOMAN {
        if p.cond.has(tf_cond::SHIELD_CHARGE) {
            p.meters[0] =
                js::fround(p.meters[0] - dt * (100.0 / p.hook_player("mod_charge_time", DEMO_CHARGE_DRAIN_TIME)));
            if p.meters[0] <= 0.0 {
                p.meters[0] = 0.0;
                p.cond.remove(tf_cond::SHIELD_CHARGE);
            }
        } else if p.meters[0] < 100.0 {
            let regen = js::max(p.hook_player("charge_recharge_rate", DEMO_CHARGE_REGEN_RATE), 1.0);
            p.meters[0] = js::fround(js::min(100.0, p.meters[0] + dt * regen));
        }
        if p.cond.has(tf_cond::SHIELD_CHARGE) && p.meters[0] < 75.0 && !p.cond.has(tf_cond::CRITBOOSTED_DEMO_CHARGE) {
            p.cond.add(tf_cond::CRITBOOSTED_DEMO_CHARGE, permanent, NO_ENTITY);
        }
    }
}

/// SDK: RegenThink.
fn regen_think(w: &mut World, rules: &mut GameRules, id: i32) {
    let t = w.curtime;
    let Some(p) = w.tf_player(id) else { return };
    if p.last_regen_at + TF_REGEN_TIME > t {
        return;
    }
    let mut add = 0.0;
    if p.player_class == TF_CLASS_MEDIC {
        let scale = remap_clamped(t - p.last_damage_time, 5.0, 10.0, 1.0, 2.0);
        let mut amt = TF_REGEN_AMOUNT;
        let hurt = w.tf_player(p.heal_target).and(w.entity(p.heal_target)).is_some_and(|e| e.health < e.max_health);
        if hurt {
            amt += TF_REGEN_AMOUNT;
        }
        add = amt * scale;
    }
    let mut regen = p.hook_player("add_health_regen", 0.0);
    if regen != 0.0 {
        let since = t - p.last_damage_time;
        regen *= if since < 5.0 { 0.25 } else { remap_clamped(since, 5.0, 10.0, 0.5, 1.0) };
    }
    let Some(p) = w.tf_player_mut(id) else { return };
    p.last_regen_at = t;
    // Two additions, as the TypeScript makes them.
    p.accumulated_regen += add;
    p.accumulated_regen += regen;
    let mut heal = 0.0;
    if p.accumulated_regen >= 1.0 {
        heal = p.accumulated_regen.floor();
        if w.entity(id).is_some_and(|e| e.health < e.max_health) {
            take_health(w, id, heal, false);
        }
    } else if p.accumulated_regen < -1.0 {
        heal = p.accumulated_regen.ceil();
        let Some(e) = w.entity(id) else { return };
        let info = DamageInfo {
            attacker: id,
            inflictor: id,
            damage: -heal,
            damage_type: DMG_GENERIC,
            position: e.world_space_center(),
            ..Default::default()
        };
        w.apply_damage(rules, id, &info);
    }
    if let Some(p) = w.tf_player_mut(id) {
        p.accumulated_regen -= heal;
    }
}

fn write_move_attributes(p: &mut Player) {
    let x = p.active_weapon();
    let on = |class: &str, v: f64| x.map_or(v, |x| p.hook_weapon(x, false, class, v));
    let jump = p.hook_player("mod_jump_height", 1.0) * on("mod_jump_height_from_weapon", 1.0);
    let air = p.hook_player("mod_air_control", 1.0);
    let blast_air = p.hook_player("mod_air_control_blast_jump", 1.0);
    let dashes = 1.0 + hook_int(on("air_dash_count", 0.0));
    let dash_disabled = hook_int(p.hook_player("set_scout_doublejump_disabled", 0.0)) != 0.0;
    let a = &mut p.mv.attrs;
    a.jump_height_mod = jump;
    a.air_control_mod = air;
    a.blast_jump_air_control_mod = blast_air;
    a.air_dash_count = js::to_int32(dashes);
    a.air_dash_disabled = dash_disabled;
    let flag = |class: &str| hook_int(p.hook_player(class, 0.0)) != 0.0;
    let (no_jump, no_duck, parachute, parachute_disabled) =
        (flag("no_jump"), flag("no_duck"), flag("parachute_attribute"), flag("parachute_disabled"));
    let resets = p.hook_player("hype_resets_on_jump", 0.0);
    let a = &mut p.mv.attrs;
    a.no_jump = no_jump;
    a.no_duck = no_duck;
    a.hype_resets_on_jump = resets;
    a.parachute = parachute;
    a.parachute_disabled = parachute_disabled;
}

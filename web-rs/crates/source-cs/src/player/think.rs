//! The command (use, weapon select, movement, weapon frame), spawning, and joining a side.

use super::*;
use crate::movement::*;
use crate::weapons;
use crate::weapons::grenades::cycle;
use crate::world::{cs, select_spawn_point};
use source_sim::collision::CollisionWorld;
use source_sim::events::{SimEvent, SoundEvent};
use source_sim::game::damage_info::{DMG_FALL, DamageInfo};
use source_sim::game::movement::{MoveHost, MoveParams, OBS_MODE_ROAMING, player_move};
use source_sim::game::player::{
    MAX_CMDS_PER_TICK, PLAYERANIMEVENT_JUMP, PLAYERANIMEVENT_SPAWN, TF_DEATH_ANIMATION_TIME,
};
use source_sim::game::rules::{LIFE_DYING, RulesWorld};
use source_sim::game::spawn::drop_to_ground;
use source_sim::game::v::js;
use source_sim::game::weapon::SLOT_PDA;
use source_sim::game::world::EntityFilter;
use source_sim::types::WORLD_ENTITY;

/// One tick: the queued commands, the newest when a burst arrives, or the last one again.
pub fn run_player(w: &mut World, rules: &mut GameRules, id: i32) {
    let Some(p) = cs_player_mut(w, id) else { return };
    let mut cmds = std::mem::take(&mut p.pending_cmds);
    if cmds.is_empty() {
        cmds.push(UserCmd { weapon_select: 0, ..p.last_cmd });
    }
    let start = if p.frozen { cmds.len() } else { cmds.len().saturating_sub(MAX_CMDS_PER_TICK) };
    for cmd in &cmds[start..] {
        run_command(w, rules, id, cmd);
    }
    let now = w.curtime;
    if let Some(e) = w.entity_mut(id) {
        e.flags &= !FL_BASEVELOCITY;
        e.base_velocity = Vec3::ZERO;
    }
    if let Some(p) = cs_player_mut(w, id)
        && p.life_state == LIFE_DYING
        && now >= p.death_time + TF_DEATH_ANIMATION_TIME
    {
        p.life_state = LIFE_DEAD;
    }
}

fn run_command(w: &mut World, rules: &mut GameRules, id: i32, cmd: &UserCmd) {
    let t = w.curtime;
    let Some(p) = cs_player_mut(w, id) else { return };
    if p.life_state == LIFE_ALIVE {
        p.stamina = stamina_recover(p.stamina, TICK_INTERVAL);
        p.velocity_modifier = js::min(1.0, p.velocity_modifier + VELOCITY_MODIFIER_RECOVERY * TICK_INTERVAL);
        p.aim_punch.decay(TICK_INTERVAL);
        // `slot4` again with the grenades out: the next kind.
        if cmd.weapon_select - 1 == SLOT_PDA
            && p.active_slot == SLOT_PDA
            && let Some(x) = &mut p.weapons[SLOT_PDA as usize]
        {
            cycle(x, t);
        }
        items::use_frame(w, rules, id, cmd);
    }
    player_command(w, rules, id, cmd);
    if cs_player(w, id).is_some_and(|p| p.life_state == LIFE_ALIVE) {
        let inside = in_buy_zone(w, id);
        if let Some(p) = cs_player_mut(w, id) {
            p.in_buy_zone_now = inside;
        }
    }
}

/// CBasePlayer::PlayerRunCommand (`Player.runCommand`).
fn player_command(w: &mut World, rules: &mut GameRules, id: i32, cmd: &UserCmd) {
    let Some(p) = cs_player_mut(w, id) else { return };
    p.eye_angles = cmd.view_angles;
    p.buttons = cmd.buttons;
    if p.life_state != LIFE_ALIVE {
        if p.observer_mode == OBS_MODE_ROAMING {
            p.mv.move_type = MOVETYPE_OBSERVER;
            move_player(w, rules, id, cmd);
        }
        copy_last_cmd(w, id, cmd);
        return;
    }
    if cmd.weapon_select > 0 {
        switch_to_slot(w, id, cmd.weapon_select - 1);
    }
    sync_move_inputs(w, rules, id);
    move_player(w, rules, id, cmd);
    sync_from_move(w, id);
    let alive = |w: &World| cs_player(w, id).is_some_and(|p| p.life_state == LIFE_ALIVE);
    if !alive(w) {
        return;
    }
    if let Some(slot) = cs_player(w, id).and_then(|p| usize::try_from(p.active_slot).ok()) {
        weapons::item_post_frame(w, rules, id, slot, cmd);
    }
    if !alive(w) {
        return;
    }
    w.touch_triggers(rules, id);
    copy_last_cmd(w, id, cmd);
}

fn copy_last_cmd(w: &mut World, id: i32, cmd: &UserCmd) {
    if let Some(p) = cs_player_mut(w, id) {
        p.last_cmd = UserCmd { weapon_select: 0, ..*cmd };
    }
}

/// What movement reads of the game.
fn sync_move_inputs(w: &mut World, rules: &GameRules, id: i32) {
    let Some(team) = w.entity(id).map(|e| e.team) else { return };
    let held = defusing(w, id);
    let Some(p) = cs_player_mut(w, id) else { return };
    let weapon_speed = p.active_weapon().map_or(250.0, CsWeapon::max_speed);
    let speed = max_speed(weapon_speed, p.buttons & IN_SPEED != 0, p.velocity_modifier, p.stamina);
    let planting = p.planting();
    p.jump_scale = stamina_scale(p.stamina);
    let m = &mut p.mv;
    m.team = team;
    m.class_index = p.player_class;
    m.dead = p.life_state != LIFE_ALIVE;
    if !m.dead && m.move_type != MOVETYPE_NOCLIP {
        m.move_type = MOVETYPE_WALK;
    }
    m.max_speed = speed;
    m.conds = 0;
    // Still in the freeze time, and while planting or defusing.
    if !rules.can_player_move() || planting || held {
        m.flags |= FL_FROZEN;
    } else {
        m.flags &= !FL_FROZEN;
    }
}

/// Mirrors movement's results onto the entity (flags, ground, hull).
pub(super) fn sync_from_move(w: &mut World, id: i32) {
    let Some(p) = cs_player(w, id) else { return };
    let (flags, ground, ducked, yaw) = (p.mv.flags, p.mv.ground_entity, p.mv.ducked, p.eye_angles.y);
    let Some(e) = w.entity_mut(id) else { return };
    e.flags = (e.flags & !(FL_ONGROUND | FL_DUCKING)) | (flags & (FL_ONGROUND | FL_DUCKING));
    e.ground_entity = ground;
    (e.mins, e.maxs) = if ducked { (DUCK_HULL_MIN, DUCK_HULL_MAX) } else { (HULL_MIN, HULL_MAX) };
    e.angles.y = yaw;
}

// ── Movement ─────────────────────────────────────────────────────────────

/// The entity's kinematics into the movement state (the TypeScript shares the vectors).
fn to_move(w: &mut World, id: i32) -> Option<MoveState> {
    let e = w.entity(id)?;
    let (o, v, b) = (e.origin, e.velocity, e.base_velocity);
    let p = cs_player_mut(w, id)?;
    p.mv.origin = o;
    p.mv.velocity = v;
    p.mv.base_velocity = b;
    Some(p.mv.clone())
}

fn from_move(w: &mut World, id: i32, state: &MoveState) {
    if let Some(p) = cs_player_mut(w, id) {
        p.mv = state.clone();
    }
    if let Some(e) = w.entity_mut(id) {
        e.origin = state.origin;
        e.velocity = state.velocity;
        e.base_velocity = state.base_velocity;
    }
}

fn move_player(w: &mut World, rules: &mut GameRules, id: i32, cmd: &UserCmd) {
    let Some(mut state) = to_move(w, id) else { return };
    let filter = EntityFilter { pass: Some(id), group: collision_group::PLAYER_MOVEMENT, ..Default::default() };
    let mut host = Host { w, rules, id, filter };
    player_move(&mut state, cmd, &mut host);
    from_move(w, id, &state);
}

struct Host<'a> {
    w: &'a mut World,
    rules: &'a mut GameRules,
    id: i32,
    filter: EntityFilter,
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
    fn params(&self) -> MoveParams {
        cs(self.w).move_params
    }
    fn jump_impulse_scale(&self) -> f64 {
        cs_player(self.w, self.id).map_or(1.0, |p| p.jump_scale)
    }
    fn entity_index(&self) -> i64 {
        i64::from(self.id)
    }
    fn is_player(&self, entity: i32) -> bool {
        self.w.is_player(entity)
    }
    fn entity_velocity(&self, entity: i32) -> Vec3 {
        self.w.entity(entity).map_or(Vec3::ZERO, |e| e.velocity)
    }

    fn on_fall_damage(&mut self, state: &mut MoveState, speed: f64) {
        from_move(self.w, self.id, state);
        take_fall_damage(self.w, self.rules, self.id, speed);
        if let Some(s) = to_move(self.w, self.id) {
            *state = s;
        }
    }
    fn on_land(&mut self, _: &mut MoveState, speed: f64) {
        let Some(p) = cs_player_mut(self.w, self.id) else { return };
        p.stamina = stamina_after_land(p.stamina, speed);
        if let Some(x) = usize::try_from(p.active_slot).ok().and_then(|s| p.weapons[s].as_mut())
            && x.is_gun()
        {
            x.accuracy_penalty += x.info.inaccuracy.land * speed * LANDING_INACCURACY_SCALE;
        }
    }
    fn on_jump(&mut self, _: &mut MoveState, air_dash: bool) {
        if !air_dash && let Some(p) = cs_player_mut(self.w, self.id) {
            p.stamina = stamina_after_jump(p.stamina, CS_JUMP_IMPULSE);
            p.do_animation_event(PLAYERANIMEVENT_JUMP);
        }
    }
    /// Shift-walking and crouch-walking are silent.
    fn on_footstep(&mut self, state: &mut MoveState, surface: &str, volume: f64) {
        let Some(p) = cs_player(self.w, self.id) else { return };
        if p.buttons & IN_SPEED != 0 || state.ducked {
            return;
        }
        let bot = p.is_bot;
        let team = self.w.entity(self.id).map_or(0, |e| e.team);
        if self.w.options.is_server {
            make_noise(self.w, self.id, FOOTSTEP_NOISE_RANGE);
        }
        let side = if team == CS_TEAM_T { "T" } else { "CT" };
        let surface = capitalize(if surface.is_empty() { "default" } else { surface });
        let name = format!("{side}_{surface}.StepLeft");
        let mut sound = SoundEvent { name, entity: self.id, volume: Some(volume), ..Default::default() };
        sound.recipients.not_to = (!bot).then_some(self.id);
        self.w.emit_sound(sound);
    }
}

fn capitalize(s: &str) -> String {
    let mut chars = s.chars();
    chars.next().map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

fn take_fall_damage(w: &mut World, rules: &mut GameRules, id: i32, speed: f64) {
    let damage = fall_damage(speed);
    if damage <= 0.0 || !w.options.is_server {
        return;
    }
    let position = w.entity(id).map_or(Vec3::ZERO, |e| e.origin);
    let info = DamageInfo {
        attacker: WORLD_ENTITY,
        inflictor: WORLD_ENTITY,
        damage,
        damage_type: DMG_FALL,
        position,
        ..Default::default()
    };
    w.apply_damage(rules, id, &info);
    w.emit_sound(SoundEvent { name: "Player.FallDamage".into(), entity: id, ..Default::default() });
}

// ── Spawning and joining ─────────────────────────────────────────────────

/// False when there is no spawn point: the player stays dead.
pub fn spawn_player(w: &mut World, rules: &mut GameRules, id: i32) -> bool {
    let Some(team) = w.entity(id).map(|e| e.team) else { return false };
    let Some(p) = cs_player_mut(w, id) else { return false };
    if p.player_class <= 0 || p.desired_class <= 0 {
        p.player_class = CS_PLAYER_CLASS;
        p.desired_class = CS_PLAYER_CLASS;
    }
    p.stamina = 0.0;
    p.velocity_modifier = 1.0;
    p.aim_punch = AimPunch::default();
    p.flash_at = -1000.0;
    p.flash_duration = 0.0;
    p.flash_alpha = 0.0;
    p.immune_until = 0.0;
    p.damage_from.clear();
    if team != CS_TEAM_T && team != CS_TEAM_CT {
        return false;
    }
    if p.desired_class != p.player_class {
        p.player_class = p.desired_class;
        p.weapons = Default::default();
    }
    let class = p.player_class;
    let Some(spot) = select_spawn_point(w, id) else { return false };
    let Some((origin, angles)) = w.entity(spot).map(|s| (s.origin, s.angles)) else { return false };

    let Some(p) = cs_player_mut(w, id) else { return false };
    p.mv = MoveState::new(class, team);
    p.mv.view_offset_z = CS_VIEW_Z;
    if let Some(e) = w.entity_mut(id) {
        e.origin = origin;
        e.velocity = Vec3::ZERO;
        e.base_velocity = Vec3::ZERO;
    }
    sync_from_move(w, id);
    drop_to_ground(w, id);
    let Some(p) = cs_player_mut(w, id) else { return false };
    p.eye_angles = Vec3::new(0.0, angles.y, 0.0);
    p.spawn_yaw = angles.y;
    p.life_state = LIFE_ALIVE;
    p.mv.dead = false;
    p.mv.move_type = MOVETYPE_WALK;
    p.observer_mode = OBS_MODE_NONE;
    p.last_damage_time = -1000.0;
    p.respawn_at = 0.0;
    let bare = p.weapons.iter().all(Option::is_none);
    if let Some(e) = w.entity_mut(id) {
        e.angles = angles;
        e.move_type = MOVETYPE_WALK;
        e.solid = SOLID_BBOX;
        e.solid_flags &= !FSOLID_NOT_SOLID;
        e.take_damage = DAMAGE_YES;
        e.effects &= !EF_NODRAW;
        e.effects |= EF_NOINTERP;
        e.mins = HULL_MIN;
        e.maxs = HULL_MAX;
        e.max_health = CS_MAX_HEALTH;
        e.health = CS_MAX_HEALTH;
    }
    // Survivors keep what they carry.
    if bare {
        items::give_default_items(w, id);
    }
    let Some(p) = cs_player_mut(w, id) else { return false };
    p.active_slot = -1;
    if let Some(first) = p.weapons.iter().position(Option::is_some) {
        switch_to_slot(w, id, first as i32);
    }
    let Some(p) = cs_player_mut(w, id) else { return false };
    p.last_slot = -1;
    p.do_animation_event(PLAYERANIMEVENT_SPAWN);
    w.lagcomp.reset(id as usize);
    w.touch_triggers(rules, id);
    w.events.push(SimEvent::Spawn { player: id, team, class });
    w.events.push(SimEvent::Teleport { player: id, yaw: Some(angles.y) });
    rules.on_player_spawned(w, id);
    true
}

/// Counter-Strike has no classes: whichever is asked for, the player gets the one there is.
pub fn request_class(w: &mut World, rules: &mut GameRules, id: i32) {
    let Some(p) = cs_player_mut(w, id) else { return };
    p.desired_class = CS_PLAYER_CLASS;
    if p.life_state == LIFE_ALIVE {
        return;
    }
    let none = p.player_class == 0;
    if none || crate::rules::can_spawn_instantly(w, rules) {
        rules.respawn_now(w, id, false);
    }
}

/// The living die (no credit), then wait. The first side joined brings the start money.
pub fn request_team(w: &mut World, rules: &mut GameRules, id: i32, team: i32) {
    let start_money = cs(w).settings.start_money;
    let server = w.options.is_server;
    let Some(old) = w.entity(id).map(|e| e.team) else { return };
    let Some(p) = cs_player_mut(w, id) else { return };
    if server && !p.start_money_given && (team == CS_TEAM_T || team == CS_TEAM_CT) {
        p.start_money_given = true;
        p.money = start_money;
    }
    if team == old {
        return;
    }
    if p.life_state == LIFE_ALIVE {
        commit_suicide(w, rules, id);
    }
    if let Some(e) = w.entity_mut(id) {
        e.team = team;
    }
    if let Some(p) = cs_player_mut(w, id) {
        p.mv.team = team;
    }
    w.events.push(SimEvent::Team { player: id, team, old_team: old });
    let spectates = team == TEAM_SPECTATOR || team == TEAM_UNASSIGNED;
    let at = if spectates { 0.0 } else { RulesWorld::player(w, id).map_or(0.0, |r| rules.next_respawn_time(w, &r)) };
    if let Some(p) = cs_player_mut(w, id) {
        if spectates {
            p.observer_mode = OBS_MODE_ROAMING;
        }
        p.respawn_at = at;
    }
}

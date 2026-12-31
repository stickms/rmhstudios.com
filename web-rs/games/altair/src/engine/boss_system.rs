//! `engine/boss-system.ts`.

use std::borrow::Cow;
use std::f64::consts::PI;

use kit::data::{Map, Text};

use super::data::{BOSSES, BossDef, get_damage_scale, get_hp_scale, get_speed_scale, heat_modifiers};
use super::dmath::{datan2, dcos, dsin, jround};
use super::status_effects::apply_empower;
use super::types::{EnemyEntity, GameWorld, ProjectileEntity, Rec};

/// The TypeScript's `entity` is the object that is also in `world.enemies`. Here the list holds it and this names it.
/// Whoever takes that enemy out of the list (corpses, despawning) moves it into `detached`; the TypeScript goes on
/// reading the object.
#[derive(Clone, Debug, Default)]
pub struct BossState {
    pub boss_id: Text,
    pub entity_id: u32,
    pub detached: Option<Box<EnemyEntity>>,
    pub def_index: usize,
    pub current_phase: usize,
    pub attack_timers: Rec,
    pub phase_state: Rec,
    pub death_march_active: bool,
    pub consume_active: bool,
    pub swoop_active: bool,
    pub teleport_fading: bool,
    pub staggered: bool,
    pub orbit_angle: Option<f64>,
    pub soul_storm_angle: Option<f64>,
    pub hp_snapshot: f64,
    pub damage_taken_this_second: f64,
    pub damage_window_timer: f64,
    pub time_since_spawn: f64,
    pub enraged: bool,
}

impl BossState {
    pub fn entity<'a>(&'a self, world: &'a GameWorld) -> Option<&'a EnemyEntity> {
        world.enemies.iter().find(|e| e.id == self.entity_id).or(self.detached.as_deref())
    }
    pub fn entity_mut<'a>(&'a mut self, world: &'a mut GameWorld) -> Option<&'a mut EnemyEntity> {
        match world.enemies.iter_mut().find(|e| e.id == self.entity_id) {
            Some(e) => Some(e),
            None => self.detached.as_deref_mut(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct BossSpawned {
    pub boss_id: Text,
    pub name: Text,
    pub title: Text,
    pub color: Text,
    pub max_hp: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct MinionSpawn {
    pub def_id: Text,
    pub x: f64,
    pub y: f64,
    pub hp_mul: f64,
}

#[derive(Clone, Debug, Default)]
pub struct BossSystemEvents {
    pub boss_spawned: Option<BossSpawned>,
    pub boss_defeated: Option<Text>,
    /// phase, name
    pub boss_phase_changed: Option<(f64, Text)>,
    pub boss_projectiles: Vec<ProjectileEntity>,
    pub boss_spawn_enemies: Vec<MinionSpawn>,
    /// 0 is falsy in the TypeScript: test `Some(x) if x != 0.0`.
    pub screen_shake: Option<f64>,
    pub weapons_disabled: Option<f64>,
    /// force_x, force_y
    pub player_pull: Option<(f64, f64)>,
}

#[derive(Clone, Copy, Debug)]
pub enum Phylactery {
    Inner,
    Middle,
    Outer,
}

#[derive(Clone, Copy, Debug)]
pub struct PhylacteryPosition {
    pub x: f64,
    pub y: f64,
    pub hp: f64,
}

// ---- Helpers ----------------------------------------------------------------

/// `distBetween`: (dx, dy, dist), the distance never 0.
fn dist_between(ax: f64, ay: f64, bx: f64, by: f64) -> (f64, f64, f64) {
    let dx = bx - ax;
    let dy = by - ay;
    let d = (dx * dx + dy * dy).sqrt();
    let dist = if d == 0.0 || d.is_nan() { 1.0 } else { d };
    (dx, dy, dist)
}

/// `params.x ?? fallback`.
fn or(map: &Map<f64>, key: &str, fallback: f64) -> f64 {
    map.get(key).copied().unwrap_or(fallback)
}

/// `makeProjectile`; what the TypeScript passes as `extra` is set on the result.
#[allow(clippy::too_many_arguments)]
fn make_projectile(
    world: &mut GameWorld,
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    damage: f64,
    radius: f64,
    lifetime: f64,
    color: &'static str,
) -> ProjectileEntity {
    ProjectileEntity {
        id: world.create_id(),
        x,
        y,
        vx,
        vy,
        damage,
        radius,
        lifetime,
        pierce_left: 999.0,
        is_enemy: true,
        color: Cow::Borrowed(color),
        ..Default::default()
    }
}

// ---- Spawn ------------------------------------------------------------------

/// Every lesser enemy collapses, with no drops and no kill credit.
pub fn seal_arena_for_boss(world: &mut GameWorld) {
    for e in &mut world.enemies {
        if e.is_boss || e.is_dead {
            continue;
        }
        e.is_dead = true;
        e.corpse_timer = 0.4;
    }
}

/// Does not push the entity: the caller does (`sim_step::step_world_post`), so it is returned beside the state.
pub fn spawn_boss(world: &mut GameWorld, boss_id: &str) -> Option<(BossState, EnemyEntity)> {
    let def_index = BOSSES.iter().position(|b| b.id.0 == boss_id)?;
    let def: &'static BossDef = &BOSSES.0[def_index];
    let time_minutes = world.time / 60.0;

    // Scale stats
    let hp_scale = get_hp_scale(time_minutes);
    let dmg_scale = get_damage_scale(time_minutes);
    let spd_scale = get_speed_scale(time_minutes);

    let heat = heat_modifiers(world.heat.unwrap_or(0.0));
    let scaled_hp = jround(def.base_hp * hp_scale * heat.boss_hp);
    let scaled_speed = def.base_speed * spd_scale;
    let boss_radius = 12.0 * def.size;

    // Position 500px from player in a random direction
    let angle = world.rng.rand() * PI * 2.0;
    let spawn_x = world.player.x + dcos(angle) * 500.0;
    let spawn_y = world.player.y + dsin(angle) * 500.0;

    let mut ai_params = Rec::default();
    ai_params.set("damageScale", dmg_scale * heat.damage);
    ai_params.set("speedScale", spd_scale);

    let entity = EnemyEntity {
        id: world.create_id(),
        x: spawn_x,
        y: spawn_y,
        radius: boss_radius,
        def_id: def.id,
        hp: scaled_hp,
        max_hp: scaled_hp,
        damage: jround(def.phases[0].attacks.first().map_or(30.0 * dmg_scale, |a| a.damage)),
        speed: scaled_speed,
        xp_drop: 0.0,
        ai_state: Text("boss"),
        ai_params,
        is_boss: true,
        boss_id: Some(def.id),
        boss_phase: Some(0.0),
        armor: def.armor,
        opacity: 1.0,
        ..Default::default()
    };

    // Attack timers start at half their cooldowns
    let mut attack_timers = Rec::default();
    for phase in def.phases.iter() {
        for attack in phase.attacks.iter() {
            attack_timers.set(attack.id.0, attack.cooldown * 0.5);
        }
    }

    let mut phase_state = Rec::default();
    match def.id.0 {
        "crimson_countess" => {
            let shield_hp = or(&def.phases[0].modifiers, "shieldHp", 100.0);
            phase_state.set("shieldHp", shield_hp);
            phase_state.set("shieldMaxHp", shield_hp);
            phase_state.set("shieldLastHitTimer", 0.0);
        }
        "elder_lich_malachar" => {
            let phyl_hp = or(&def.phases[0].modifiers, "phylacteryHp", 200.0);
            phase_state.set("innerPhylacteryHp", phyl_hp);
            phase_state.set("middlePhylacteryHp", phyl_hp);
            phase_state.set("outerPhylacteryHp", phyl_hp);
            phase_state.set("phylacteryOrbitAngle", 0.0);
            phase_state.set("middleGravityWellTimer", 5.0);
            phase_state.set("outerRingTimer", 4.0);
            phase_state.set("innerBeamAccum", 0.0);
        }
        "terminus" => {
            phase_state.set("spawnedAmalgamations", 0.0);
            phase_state.set("adaptiveResistTimer", 10.0);
            phase_state.set("adaptiveWeaponId", 0.0);
            phase_state.set("orbitTimer", 0.0);
            phase_state.set("finalConsumeTriggered", 0.0);
            phase_state.set("finalConsumeTimer", 0.0);
            phase_state.set("staggerTimer", 0.0);
        }
        _ => {}
    }

    let state = BossState {
        boss_id: def.id,
        entity_id: entity.id,
        def_index,
        attack_timers,
        phase_state,
        orbit_angle: Some(0.0),
        soul_storm_angle: Some(0.0),
        ..Default::default()
    };

    Some((state, entity))
}

// ---- Update -----------------------------------------------------------------

/// The boss is lent out of `world.enemies` (or `detached`) for the update, so that the world can be changed beside it.
/// The placeholder left in the list has no hp, so nothing here picks it.
pub fn update_boss(world: &mut GameWorld, state: &mut BossState, delta: f64) -> BossSystemEvents {
    if let Some(at) = world.enemies.iter().position(|e| e.id == state.entity_id) {
        let mut entity = std::mem::take(&mut world.enemies[at]);
        let events = update_entity(world, state, &mut entity, delta);
        world.enemies[at] = entity;
        events
    } else if let Some(mut entity) = state.detached.take() {
        let events = update_entity(world, state, &mut entity, delta);
        state.detached = Some(entity);
        events
    } else {
        BossSystemEvents::default()
    }
}

fn update_entity(
    world: &mut GameWorld,
    state: &mut BossState,
    entity: &mut EnemyEntity,
    delta: f64,
) -> BossSystemEvents {
    let mut events = BossSystemEvents::default();
    let def: &'static BossDef = &BOSSES.0[state.def_index];
    let dmg_scale = entity.ai_params.get("damageScale").unwrap_or(1.0);

    // HP regeneration
    if def.hp_regen_per_second > 0.0 && entity.hp > 0.0 {
        entity.hp = entity.max_hp.min(entity.hp + def.hp_regen_per_second * delta);
    }

    // Defeat
    if entity.hp <= 0.0 {
        events.boss_defeated = Some(state.boss_id);
        return events;
    }

    // Enrage timer
    state.time_since_spawn += delta;
    if def.enrage_time > 0.0 && state.time_since_spawn >= def.enrage_time && !state.enraged {
        state.enraged = true;
        events.screen_shake = Some(10.0);

        match state.boss_id.0 {
            "hollow_king" => {
                entity.speed *= 1.5;
                for (key, cap) in [("hk_cleave", 2.0_f64), ("hk_cleave_p2", 2.0), ("hk_bone_spikes", 4.0)] {
                    let v = state.attack_timers.get(key).unwrap_or(cap).min(cap);
                    state.attack_timers.set(key, v);
                }
            }
            "crimson_countess" => {
                entity.speed *= 1.3;
            }
            "elder_lich_malachar" => {
                if let Some(at) = def.phases.iter().position(|p| p.name.0 == "Enrage") {
                    state.current_phase = at;
                    entity.boss_phase = Some(at as f64);
                    events.boss_phase_changed = Some((at as f64, def.phases[at].name));
                    let res_hp = or(&def.phases[at].modifiers, "resurrectedPhylacteryHp", 100.0);
                    state.phase_state.set("innerPhylacteryHp", res_hp);
                    state.phase_state.set("middlePhylacteryHp", res_hp);
                    state.phase_state.set("outerPhylacteryHp", res_hp);
                }
            }
            _ => {}
        }
    }

    // Phase transition
    let hp_percent = entity.hp / entity.max_hp;
    let mut new_phase = state.current_phase;
    for i in (0..def.phases.len()).rev() {
        if hp_percent <= def.phases[i].hp_threshold {
            new_phase = i;
        }
    }
    for i in (1..def.phases.len()).rev() {
        if hp_percent <= def.phases[i].hp_threshold {
            new_phase = i;
            break;
        }
    }

    if new_phase != state.current_phase {
        state.current_phase = new_phase;
        entity.boss_phase = Some(new_phase as f64);
        events.boss_phase_changed = Some((new_phase as f64, def.phases[new_phase].name));
        events.screen_shake = Some(8.0);
    }

    match state.boss_id.0 {
        "hollow_king" => update_hollow_king(world, state, entity, def, delta, &mut events, dmg_scale),
        "crimson_countess" => update_crimson_countess(world, state, entity, def, delta, &mut events, dmg_scale),
        "elder_lich_malachar" => update_elder_lich(world, state, entity, def, delta, &mut events, dmg_scale),
        "terminus" => update_terminus(world, state, entity, def, delta, &mut events, dmg_scale),
        _ => {}
    }

    // Flash timer
    if entity.flash_timer > 0.0 {
        entity.flash_timer -= delta;
        if entity.flash_timer < 0.0 {
            entity.flash_timer = 0.0;
        }
    }

    events
}

/// `state.attackTimers[id] = (state.attackTimers[id] ?? 0) - delta`, and what it now is.
fn count_down(state: &mut BossState, id: &'static str, delta: f64) -> f64 {
    let left = state.attack_timers.num(id) - delta;
    state.attack_timers.set(id, left);
    left
}

// ---- Boss 1: The Hollow King ------------------------------------------------

fn update_hollow_king(
    world: &mut GameWorld,
    state: &mut BossState,
    entity: &mut EnemyEntity,
    def: &'static BossDef,
    delta: f64,
    events: &mut BossSystemEvents,
    dmg_scale: f64,
) {
    let phase = &def.phases.0[state.current_phase];
    let (dx, dy, dist) = dist_between(entity.x, entity.y, world.player.x, world.player.y);

    let mut speed_mul = 1.0;
    if state.current_phase >= 1 {
        let speed_boost = or(&phase.modifiers, "speedBoost", 0.0);
        speed_mul = 1.0 + speed_boost;

        let all_enemy_boost = or(&phase.modifiers, "allEnemySpeedBoost", 0.0);
        if all_enemy_boost > 0.0 {
            for enemy in &mut world.enemies {
                if !enemy.is_boss && enemy.hp > 0.0 {
                    apply_empower(&mut enemy.status_effects, all_enemy_boost, 1.0, None);
                }
            }
        }
    }

    // Death March
    if state.death_march_active {
        let march_dist = state.phase_state.num("marchDistRemaining");
        if march_dist > 0.0 {
            let march_speed = 250.0;
            let step = march_speed * delta;
            let march_dx = state.phase_state.num("marchDx");
            let march_dy = state.phase_state.num("marchDy");
            entity.x += march_dx * step;
            entity.y += march_dy * step;
            state.phase_state.set("marchDistRemaining", march_dist - step);

            let trail = state.phase_state.num("trailTimer") - delta;
            state.phase_state.set("trailTimer", trail);
            if trail <= 0.0 {
                state.phase_state.set("trailTimer", 0.15);
                let mut p =
                    make_projectile(world, entity.x, entity.y, 0.0, 0.0, 15.0 * dmg_scale, 30.0, 3.0, "#2D5A27");
                p.is_pool = true;
                p.pool_damage_per_tick = Some(15.0 * dmg_scale);
                p.pool_tick_interval = Some(0.5);
                p.pool_timer = Some(0.0);
                p.pool_radius = Some(30.0);
                events.boss_projectiles.push(p);
            }
        } else {
            state.death_march_active = false;
            entity.dash_vx = 0.0;
            entity.dash_vy = 0.0;
        }
        return;
    }

    // Chase
    let chase_speed = entity.speed * speed_mul;
    entity.x += (dx / dist) * chase_speed * delta;
    entity.y += (dy / dist) * chase_speed * delta;

    for attack in phase.attacks.iter() {
        let id = attack.id.0;
        if count_down(state, id, delta) > 0.0 {
            continue;
        }

        match id {
            "hk_cleave" | "hk_cleave_p2" => {
                state.attack_timers.set(id, if state.enraged { 2.0 } else { attack.cooldown });
                let range = or(&attack.params, "range", 150.0);
                if dist <= range {
                    let angle = datan2(dy, dx);
                    let mut p = make_projectile(
                        world,
                        entity.x + dcos(angle) * 40.0,
                        entity.y + dsin(angle) * 40.0,
                        0.0,
                        0.0,
                        attack.damage * dmg_scale,
                        range,
                        0.2,
                        "#2D5A27",
                    );
                    p.aoe_radius = Some(range);
                    events.boss_projectiles.push(p);
                    events.screen_shake = Some(if id == "hk_cleave" { 3.0 } else { 4.0 });
                }
            }

            "hk_summon_shambler" => {
                state.attack_timers.set(id, attack.cooldown);
                let count = or(&attack.params, "summonCount", 8.0);
                let mut i = 0.0;
                while i < count {
                    let a = (PI * 2.0 * i) / count;
                    let spawn_dist = 80.0;
                    events.boss_spawn_enemies.push(MinionSpawn {
                        def_id: Text("shambler"),
                        x: entity.x + dcos(a) * spawn_dist,
                        y: entity.y + dsin(a) * spawn_dist,
                        hp_mul: 1.0,
                    });
                    i += 1.0;
                }
            }

            "hk_bone_spikes" => {
                state.attack_timers.set(id, if state.enraged { 4.0 } else { attack.cooldown });
                let spike_count = or(&attack.params, "spikeCount", 5.0);
                let spacing = or(&attack.params, "spikeSpacing", 40.0);
                let ndx = dx / dist;
                let ndy = dy / dist;
                let mut i = 0.0;
                while i < spike_count {
                    let offset = spacing * (i + 1.0);
                    let p = make_projectile(
                        world,
                        entity.x + ndx * offset,
                        entity.y + ndy * offset,
                        0.0,
                        0.0,
                        attack.damage * dmg_scale,
                        20.0,
                        1.5,
                        "#2D5A27",
                    );
                    events.boss_projectiles.push(p);
                    i += 1.0;
                }
            }

            "hk_death_march" => {
                state.attack_timers.set(id, attack.cooldown);
                let charge_distance = or(&attack.params, "chargeDistance", 400.0);
                state.death_march_active = true;
                state.phase_state.set("marchDistRemaining", charge_distance);
                state.phase_state.set("marchDx", dx / dist);
                state.phase_state.set("marchDy", dy / dist);
                state.phase_state.set("trailTimer", 0.0);
                events.screen_shake = Some(5.0);
            }
            _ => {}
        }
    }
}

// ---- Boss 2: The Crimson Countess -------------------------------------------

fn update_crimson_countess(
    world: &mut GameWorld,
    state: &mut BossState,
    entity: &mut EnemyEntity,
    def: &'static BossDef,
    delta: f64,
    events: &mut BossSystemEvents,
    dmg_scale: f64,
) {
    let phase = &def.phases.0[state.current_phase];
    let (dx, dy, dist) = dist_between(entity.x, entity.y, world.player.x, world.player.y);

    // Shield
    if or(&phase.modifiers, "shieldRemoved", 0.0) > 0.0 {
        state.phase_state.set("shieldHp", 0.0);
    } else {
        let regen_delay = or(&phase.modifiers, "shieldRegenDelay", 3.0);
        let regen_rate = or(&phase.modifiers, "shieldRegenPerSecond", 10.0);
        let since = state.phase_state.num("shieldLastHitTimer") + delta;
        state.phase_state.set("shieldLastHitTimer", since);
        let max = state.phase_state.get("shieldMaxHp").unwrap_or(100.0);
        if since >= regen_delay && state.phase_state.get("shieldHp").is_some_and(|hp| hp < max) {
            let hp = max.min(state.phase_state.num("shieldHp") + regen_rate * delta);
            state.phase_state.set("shieldHp", hp);
        }
    }

    let speed_mul = 1.0 + or(&phase.modifiers, "speedBoost", 0.0);

    // Swoop (Crimson Fury)
    if state.swoop_active {
        let swoop_timer = state.phase_state.num("swoopTimer");
        if swoop_timer > 0.0 {
            entity.x += entity.dash_vx * delta;
            entity.y += entity.dash_vy * delta;
            state.phase_state.set("swoopTimer", swoop_timer - delta);
        } else {
            state.swoop_active = false;
            entity.dash_vx = 0.0;
            entity.dash_vy = 0.0;
        }
    }

    // Chase
    if !state.swoop_active {
        let chase_speed = entity.speed * speed_mul;
        entity.x += (dx / dist) * chase_speed * delta;
        entity.y += (dy / dist) * chase_speed * delta;
    }

    for attack in phase.attacks.iter() {
        let id = attack.id.0;
        if count_down(state, id, delta) > 0.0 {
            continue;
        }

        match id {
            "cc_blood_lance" => {
                state.attack_timers.set(id, attack.cooldown);
                let speed = or(&attack.params, "projectileSpeed", 280.0);
                let ndx = dx / dist;
                let ndy = dy / dist;
                let p = make_projectile(
                    world,
                    entity.x,
                    entity.y,
                    ndx * speed,
                    ndy * speed,
                    attack.damage * dmg_scale,
                    10.0,
                    3.0,
                    "#8B0000",
                );
                events.boss_projectiles.push(p);
            }

            "cc_bat_cloud" => {
                state.attack_timers.set(id, attack.cooldown);
                let bat_count = or(&attack.params, "batCount", 12.0);
                let mut i = 0.0;
                while i < bat_count {
                    let a = (PI * 2.0 * i) / bat_count;
                    let spawn_dist = 40.0 + i * 8.0;
                    events.boss_spawn_enemies.push(MinionSpawn {
                        def_id: Text("bat"),
                        x: entity.x + dcos(a) * spawn_dist,
                        y: entity.y + dsin(a) * spawn_dist,
                        hp_mul: 0.3,
                    });
                    i += 1.0;
                }
            }

            "cc_blood_lance_p2" => {
                state.attack_timers.set(id, attack.cooldown);
                let speed = or(&attack.params, "projectileSpeed", 280.0);
                let count = or(&attack.params, "projectileCount", 3.0);
                let spread_rad = (or(&attack.params, "spreadAngle", 30.0) * PI) / 180.0;
                let base_angle = datan2(dy, dx);
                let start_angle = base_angle - spread_rad / 2.0;

                let mut i = 0.0;
                while i < count {
                    let a = if count == 1.0 { base_angle } else { start_angle + (spread_rad * i) / (count - 1.0) };
                    let p = make_projectile(
                        world,
                        entity.x,
                        entity.y,
                        dcos(a) * speed,
                        dsin(a) * speed,
                        attack.damage * dmg_scale,
                        10.0,
                        3.0,
                        "#8B0000",
                    );
                    events.boss_projectiles.push(p);
                    i += 1.0;
                }
            }

            "cc_blood_rain" => {
                state.attack_timers.set(id, attack.cooldown);
                let radius = or(&attack.params, "radius", 300.0);
                let drops = or(&attack.params, "dropletCount", 15.0);
                blood_rain(world, events, radius, drops, attack.damage * dmg_scale);
                events.screen_shake = Some(2.0);
            }

            "cc_crimson_fury" => {
                state.attack_timers.set(id, if state.enraged { 1.5 } else { attack.cooldown });
                let swoop_dist = or(&attack.params, "swoopDistance", 300.0);
                let swoop_duration = or(&attack.params, "swoopDuration", 0.5);
                let swoop_speed = swoop_dist / swoop_duration;
                state.swoop_active = true;
                state.phase_state.set("swoopTimer", swoop_duration);
                entity.dash_vx = (dx / dist) * swoop_speed;
                entity.dash_vy = (dy / dist) * swoop_speed;
            }

            "cc_blood_rain_constant" => {
                state.attack_timers.set(id, if state.enraged { 1.0 } else { attack.cooldown });
                let radius = or(&attack.params, "radius", 200.0);
                let drops = or(&attack.params, "dropletCount", 5.0);
                blood_rain(world, events, radius, drops, 10.0 * dmg_scale);
            }
            _ => {}
        }
    }
}

/// Droplets around the player's current position.
fn blood_rain(world: &mut GameWorld, events: &mut BossSystemEvents, radius: f64, drops: f64, damage: f64) {
    let mut i = 0.0;
    while i < drops {
        let a = world.rng.rand() * PI * 2.0;
        let r = world.rng.rand() * radius;
        let (x, y) = (world.player.x + dcos(a) * r, world.player.y + dsin(a) * r);
        let p = make_projectile(world, x, y, 0.0, 0.0, damage, 15.0, 1.0, "#DC143C");
        events.boss_projectiles.push(p);
        i += 1.0;
    }
}

/// Damage goes to the shield first. Returns the hp damage.
pub fn process_crimson_countess_damage(state: &mut BossState, damage: f64) -> f64 {
    if state.boss_id.0 != "crimson_countess" {
        return damage;
    }
    let shield_hp = state.phase_state.num("shieldHp");
    if shield_hp > 0.0 {
        state.phase_state.set("shieldLastHitTimer", 0.0);
        let absorbed = shield_hp.min(damage);
        state.phase_state.set("shieldHp", shield_hp - absorbed);
        return damage - absorbed;
    }
    damage
}

// ---- Boss 3: Elder Lich Malachar --------------------------------------------

fn update_elder_lich(
    world: &mut GameWorld,
    state: &mut BossState,
    entity: &mut EnemyEntity,
    def: &'static BossDef,
    delta: f64,
    events: &mut BossSystemEvents,
    dmg_scale: f64,
) {
    let phase = &def.phases.0[state.current_phase];
    let (dx, dy, dist) = dist_between(entity.x, entity.y, world.player.x, world.player.y);
    let mods = &def.phases.0[0].modifiers;

    // Teleport fade
    if state.teleport_fading {
        entity.opacity = (entity.opacity - delta * 2.0).max(0.1);
        if entity.opacity <= 0.1 {
            let min_range = 300.0;
            let max_range = 500.0;
            let teleport_dist = min_range + world.rng.rand() * (max_range - min_range);
            let teleport_angle = world.rng.rand() * PI * 2.0;
            let mut p = make_projectile(world, entity.x, entity.y, 0.0, 0.0, 15.0 * dmg_scale, 100.0, 0.3, "#483D8B");
            p.aoe_radius = Some(100.0);
            events.boss_projectiles.push(p);
            events.screen_shake = Some(3.0);

            entity.x = world.player.x + dcos(teleport_angle) * teleport_dist;
            entity.y = world.player.y + dsin(teleport_angle) * teleport_dist;
            state.teleport_fading = false;
            entity.opacity = 1.0;
        }
        return;
    }

    // Keeps its distance
    let preferred_range = 350.0;
    let move_speed = entity.speed;
    let margin = 30.0;
    if dist < preferred_range - margin {
        entity.x -= (dx / dist) * move_speed * delta;
        entity.y -= (dy / dist) * move_speed * delta;
    } else if dist > preferred_range + margin {
        entity.x += (dx / dist) * move_speed * delta;
        entity.y += (dy / dist) * move_speed * delta;
    }

    // Phylacteries
    let inner_alive = state.phase_state.num("innerPhylacteryHp") > 0.0;
    let middle_alive = state.phase_state.num("middlePhylacteryHp") > 0.0;
    let outer_alive = state.phase_state.num("outerPhylacteryHp") > 0.0;

    let orbit_angle = state.phase_state.num("phylacteryOrbitAngle") + delta * 1.5;
    state.phase_state.set("phylacteryOrbitAngle", orbit_angle);

    // Inner: a beam toward the player
    if inner_alive {
        let orbit_r = or(mods, "innerPhylacteryOrbitRadius", 150.0);
        let inner_x = entity.x + dcos(orbit_angle) * orbit_r;
        let inner_y = entity.y + dsin(orbit_angle) * orbit_r;
        let beam_range = or(mods, "innerBeamRange", 200.0);
        let beam_dps = or(mods, "innerBeamDps", 32.0);
        let (_, _, player_dist) = dist_between(inner_x, inner_y, world.player.x, world.player.y);

        if player_dist <= beam_range {
            let accum = state.phase_state.num("innerBeamAccum") + delta;
            state.phase_state.set("innerBeamAccum", accum);
            if accum >= 0.25 {
                state.phase_state.set("innerBeamAccum", 0.0);
                let beam_damage = beam_dps * 0.25;
                let (bdx, bdy, bdist) = dist_between(inner_x, inner_y, world.player.x, world.player.y);
                let p = make_projectile(
                    world,
                    inner_x,
                    inner_y,
                    (bdx / bdist) * 500.0,
                    (bdy / bdist) * 500.0,
                    beam_damage * dmg_scale,
                    8.0,
                    0.5,
                    "#7B68EE",
                );
                events.boss_projectiles.push(p);
            }
        }
    }

    // Middle: a gravity well
    if middle_alive {
        let cooldown = or(mods, "middleGravityWellCooldown", 5.0);
        let left = state.phase_state.get("middleGravityWellTimer").unwrap_or(cooldown) - delta;
        state.phase_state.set("middleGravityWellTimer", left);
        if left <= 0.0 {
            state.phase_state.set("middleGravityWellTimer", cooldown);
            let pull_force = or(mods, "middleGravityWellPullForce", 60.0);
            let orbit_r = or(mods, "middlePhylacteryOrbitRadius", 250.0);
            let middle_angle = orbit_angle + (PI * 2.0) / 3.0;
            let middle_x = entity.x + dcos(middle_angle) * orbit_r;
            let middle_y = entity.y + dsin(middle_angle) * orbit_r;
            let (pdx, pdy, pdist) = dist_between(world.player.x, world.player.y, middle_x, middle_y);
            events.player_pull = Some(((pdx / pdist) * pull_force, (pdy / pdist) * pull_force));
        }
    }

    // Outer: a ring of projectiles
    if outer_alive {
        let cooldown = or(mods, "outerRingCooldown", 4.0);
        let left = state.phase_state.get("outerRingTimer").unwrap_or(cooldown) - delta;
        state.phase_state.set("outerRingTimer", left);
        if left <= 0.0 {
            state.phase_state.set("outerRingTimer", cooldown);
            let ring_count = or(mods, "outerRingProjectiles", 8.0);
            let ring_damage = or(mods, "outerRingDamage", 12.0);
            let ring_speed = or(mods, "outerRingProjectileSpeed", 160.0);
            let orbit_r = or(mods, "outerPhylacteryOrbitRadius", 350.0);
            let outer_angle = orbit_angle + ((PI * 2.0) * 2.0) / 3.0;
            let outer_x = entity.x + dcos(outer_angle) * orbit_r;
            let outer_y = entity.y + dsin(outer_angle) * orbit_r;

            let mut i = 0.0;
            while i < ring_count {
                let a = (PI * 2.0 * i) / ring_count;
                let p = make_projectile(
                    world,
                    outer_x,
                    outer_y,
                    dcos(a) * ring_speed,
                    dsin(a) * ring_speed,
                    ring_damage * dmg_scale,
                    8.0,
                    3.0,
                    "#9370DB",
                );
                events.boss_projectiles.push(p);
                i += 1.0;
            }
        }
    }

    for attack in phase.attacks.iter() {
        let id = attack.id.0;
        if count_down(state, id, delta) > 0.0 {
            continue;
        }

        match id {
            "elm_teleport" | "elm_teleport_enrage" => {
                state.attack_timers.set(id, attack.cooldown);
                state.teleport_fading = true;
            }

            "elm_soul_barrage" | "elm_soul_barrage_enrage" => {
                state.attack_timers.set(id, attack.cooldown);
                let orb_count = or(&attack.params, "orbCount", 3.0);
                let orb_speed = or(&attack.params, "orbSpeed", 150.0);
                let track = or(&attack.params, "orbTrackDuration", 4.0);
                let ndx = dx / dist;
                let ndy = dy / dist;

                let mut i = 0.0;
                while i < orb_count {
                    let spread = datan2(ndy, ndx) + ((i - (orb_count - 1.0) / 2.0) * 0.3);
                    let mut p = make_projectile(
                        world,
                        entity.x,
                        entity.y,
                        dcos(spread) * orb_speed,
                        dsin(spread) * orb_speed,
                        attack.damage * dmg_scale,
                        12.0,
                        track,
                        "#483D8B",
                    );
                    p.homing = true;
                    p.homing_strength = Some(2.5);
                    events.boss_projectiles.push(p);
                    i += 1.0;
                }
            }

            "elm_mass_resurrection" | "elm_mass_resurrection_enrage" => {
                state.attack_timers.set(id, attack.cooldown);
                let max_res = or(&attack.params, "maxResurrect", 15.0);
                let mut i = 0.0;
                while i < max_res {
                    let a = (PI * 2.0 * i) / max_res;
                    let spawn_dist = 60.0 + world.rng.rand() * 100.0;
                    events.boss_spawn_enemies.push(MinionSpawn {
                        def_id: Text("shambler"),
                        x: entity.x + dcos(a) * spawn_dist,
                        y: entity.y + dsin(a) * spawn_dist,
                        hp_mul: or(&attack.params, "resurrectedHpPercent", 0.3),
                    });
                    i += 1.0;
                }
                events.screen_shake = Some(4.0);
            }
            _ => {}
        }
    }
}

/// Half damage while a phylactery stands.
pub fn process_elder_lich_damage(state: &mut BossState, damage: f64) -> f64 {
    if state.boss_id.0 != "elder_lich_malachar" {
        return damage;
    }
    let any_alive = state.phase_state.num("innerPhylacteryHp") > 0.0
        || state.phase_state.num("middlePhylacteryHp") > 0.0
        || state.phase_state.num("outerPhylacteryHp") > 0.0;
    if any_alive { damage * 0.5 } else { damage }
}

/// True if this blow destroyed it.
pub fn damage_phylactery(state: &mut BossState, phylactery: Phylactery, damage: f64) -> bool {
    if state.boss_id.0 != "elder_lich_malachar" {
        return false;
    }
    let key = match phylactery {
        Phylactery::Inner => "innerPhylacteryHp",
        Phylactery::Middle => "middlePhylacteryHp",
        Phylactery::Outer => "outerPhylacteryHp",
    };
    let current = state.phase_state.num(key);
    if current <= 0.0 {
        return false;
    }
    let left = (current - damage).max(0.0);
    state.phase_state.set(key, left);
    left <= 0.0
}

// ---- Boss 4: Terminus, The Undying ------------------------------------------

fn update_terminus(
    world: &mut GameWorld,
    state: &mut BossState,
    entity: &mut EnemyEntity,
    def: &'static BossDef,
    delta: f64,
    events: &mut BossSystemEvents,
    dmg_scale: f64,
) {
    let (dx, dy, dist) = dist_between(entity.x, entity.y, world.player.x, world.player.y);

    // Stagger
    if state.staggered {
        let left = state.phase_state.num("staggerTimer") - delta;
        state.phase_state.set("staggerTimer", left);
        if left <= 0.0 {
            state.staggered = false;
        }
        if state.current_phase >= 2 {
            update_soul_storm(world, state, entity, delta, events, dmg_scale);
        }
        return;
    }

    // Final Consume (phase 3, 10% hp)
    if state.current_phase >= 2
        && state.phase_state.get("finalConsumeTriggered") == Some(0.0)
        && entity.hp / entity.max_hp <= 0.1
    {
        state.phase_state.set("finalConsumeTriggered", 1.0);
        state.consume_active = true;
        state.phase_state.set("finalConsumeTimer", 3.0);
        events.screen_shake = Some(10.0);
    }

    if state.consume_active && state.phase_state.get("finalConsumeTriggered") == Some(1.0) {
        let left = state.phase_state.num("finalConsumeTimer") - delta;
        state.phase_state.set("finalConsumeTimer", left);
        if left > 0.0 {
            pull_to_boss(world, entity, events, 200.0);
        }
        if left <= 0.0 {
            state.consume_active = false;
            state.staggered = true;
            state.phase_state.set("staggerTimer", 5.0);
            events.screen_shake = Some(6.0);
        }
        update_soul_storm(world, state, entity, delta, events, dmg_scale);
        return;
    }

    match state.current_phase {
        0 => terminus_phase1(world, state, entity, def, delta, events, (dx, dy, dist)),
        1 => terminus_phase2(world, state, entity, def, delta, events, dmg_scale, (dx, dy, dist)),
        2 => terminus_phase3(world, state, entity, delta, events, dmg_scale),
        _ => {}
    }
}

fn pull_to_boss(world: &GameWorld, entity: &EnemyEntity, events: &mut BossSystemEvents, force: f64) {
    let (pdx, pdy, pdist) = dist_between(world.player.x, world.player.y, entity.x, entity.y);
    events.player_pull = Some(((pdx / pdist) * force, (pdy / pdist) * force));
}

/// The inhale that both first phases tick.
fn tick_consume(
    world: &GameWorld,
    state: &mut BossState,
    entity: &EnemyEntity,
    delta: f64,
    events: &mut BossSystemEvents,
) {
    if state.consume_active && state.phase_state.get("finalConsumeTriggered") != Some(1.0) {
        let left = state.phase_state.num("consumeTimer") - delta;
        state.phase_state.set("consumeTimer", left);
        if left > 0.0 {
            pull_to_boss(world, entity, events, 120.0);
        } else {
            state.consume_active = false;
        }
    }
}

// Phase 1: The Maw
fn terminus_phase1(
    world: &mut GameWorld,
    state: &mut BossState,
    entity: &mut EnemyEntity,
    def: &'static BossDef,
    delta: f64,
    events: &mut BossSystemEvents,
    (dx, dy, dist): (f64, f64, f64),
) {
    let phase = &def.phases.0[0];

    let move_speed = entity.speed;
    entity.x += (dx / dist) * move_speed * delta;
    entity.y += (dy / dist) * move_speed * delta;

    for attack in phase.attacks.iter() {
        let id = attack.id.0;
        match id {
            "term_consume" => {
                if count_down(state, id, delta) > 0.0 {
                    continue;
                }
                state.attack_timers.set(id, attack.cooldown);
                state.consume_active = true;
                state.phase_state.set("consumeTimer", or(&attack.params, "inhaleDuration", 2.0));
            }

            "term_spawn_amalgamation" => {
                if count_down(state, id, delta) > 0.0 {
                    continue;
                }
                let max_spawned = or(&attack.params, "maxSpawned", 5.0);
                if state.phase_state.num("spawnedAmalgamations") < max_spawned {
                    state.attack_timers.set(id, attack.cooldown);
                    let spawned = state.phase_state.num("spawnedAmalgamations") + 1.0;
                    state.phase_state.set("spawnedAmalgamations", spawned);

                    let tier34 = ["werewolf", "cultist", "witch", "bone_golem", "shadow"];
                    let enemy = tier34[(world.rng.rand() * tier34.len() as f64).floor() as usize];
                    let angle = world.rng.rand() * PI * 2.0;
                    let spawn_dist = 60.0;
                    events.boss_spawn_enemies.push(MinionSpawn {
                        def_id: Text(enemy),
                        x: entity.x + dcos(angle) * spawn_dist,
                        y: entity.y + dsin(angle) * spawn_dist,
                        hp_mul: 1.0,
                    });
                }
            }
            _ => {}
        }
    }

    tick_consume(world, state, entity, delta, events);
}

// Phase 2: The Storm
#[allow(clippy::too_many_arguments)]
fn terminus_phase2(
    world: &mut GameWorld,
    state: &mut BossState,
    entity: &mut EnemyEntity,
    def: &'static BossDef,
    delta: f64,
    events: &mut BossSystemEvents,
    dmg_scale: f64,
    (dx, dy, dist): (f64, f64, f64),
) {
    let phase = &def.phases.0[1];

    let move_speed = entity.speed;
    entity.x += (dx / dist) * move_speed * delta;
    entity.y += (dy / dist) * move_speed * delta;

    // Adaptive resistance timer
    let interval = or(&phase.modifiers, "adaptiveResistanceInterval", 10.0);
    let left = state.phase_state.get("adaptiveResistTimer").unwrap_or(interval) - delta;
    state.phase_state.set("adaptiveResistTimer", left);
    if left <= 0.0 {
        state.phase_state.set("adaptiveResistTimer", interval);
    }

    for attack in phase.attacks.iter() {
        let id = attack.id.0;
        if count_down(state, id, delta) > 0.0 {
            continue;
        }

        match id {
            "term_void_zones" => {
                state.attack_timers.set(id, attack.cooldown);
                let zone_count = or(&attack.params, "zoneCount", 3.0);
                let zone_radius = or(&attack.params, "zoneRadius", 100.0);
                let zone_dps = or(&attack.params, "zoneDps", 15.0);
                let zone_duration = or(&attack.params, "zoneDuration", 8.0);
                let spawn_range = or(&attack.params, "spawnRange", 400.0);

                let mut i = 0.0;
                while i < zone_count {
                    let a = world.rng.rand() * PI * 2.0;
                    let r = world.rng.rand() * spawn_range;
                    let (x, y) = (world.player.x + dcos(a) * r, world.player.y + dsin(a) * r);
                    let mut p = make_projectile(
                        world,
                        x,
                        y,
                        0.0,
                        0.0,
                        0.0,
                        zone_radius,
                        zone_duration,
                        "rgba(26, 26, 26, 0.5)",
                    );
                    p.is_pool = true;
                    p.pool_damage_per_tick = Some(zone_dps * 0.5 * dmg_scale);
                    p.pool_tick_interval = Some(0.5);
                    p.pool_timer = Some(0.0);
                    p.pool_radius = Some(zone_radius);
                    events.boss_projectiles.push(p);
                    i += 1.0;
                }
                events.screen_shake = Some(5.0);
            }

            "term_tendril_sweep" => {
                state.attack_timers.set(id, attack.cooldown);
                let count = or(&attack.params, "tendrilCount", 4.0);
                let length = or(&attack.params, "tendrilLength", 300.0);

                let mut i = 0.0;
                while i < count {
                    let a = (PI * 2.0 * i) / count;
                    let mut p = make_projectile(
                        world,
                        entity.x + dcos(a) * length * 0.5,
                        entity.y + dsin(a) * length * 0.5,
                        0.0,
                        0.0,
                        25.0 * dmg_scale,
                        30.0,
                        1.0,
                        "#1A1A1A",
                    );
                    p.aoe_radius = Some(length * 0.3);
                    events.boss_projectiles.push(p);
                    i += 1.0;
                }
                events.screen_shake = Some(4.0);
            }
            _ => {}
        }
    }

    // Phase 1's consume goes on
    if let Some(consume) = def.phases[0].attacks.iter().find(|a| a.id.0 == "term_consume") {
        let id = consume.id.0;
        if count_down(state, id, delta) <= 0.0 {
            state.attack_timers.set(id, consume.cooldown);
            state.consume_active = true;
            state.phase_state.set("consumeTimer", or(&consume.params, "inhaleDuration", 2.0));
        }
    }

    tick_consume(world, state, entity, delta, events);
}

// Phase 3: The End
fn terminus_phase3(
    world: &mut GameWorld,
    state: &mut BossState,
    entity: &mut EnemyEntity,
    delta: f64,
    events: &mut BossSystemEvents,
    dmg_scale: f64,
) {
    // Death spiral
    let start_radius = 200.0;
    let end_radius = 100.0;
    let close_duration = 20.0;

    let orbit_timer = state.phase_state.num("orbitTimer") + delta;
    state.phase_state.set("orbitTimer", orbit_timer);
    let progress = (orbit_timer / close_duration).min(1.0);
    let radius: f64 = start_radius + (end_radius - start_radius) * progress;

    let orbit_speed = (2.5 * start_radius) / radius.max(50.0);
    let angle = state.orbit_angle.unwrap_or(0.0) + orbit_speed * delta;
    state.orbit_angle = Some(angle);

    entity.x = world.player.x + dcos(angle) * radius;
    entity.y = world.player.y + dsin(angle) * radius;

    update_soul_storm(world, state, entity, delta, events, dmg_scale);
}

/// 12 projectiles orbiting Terminus at 250px.
fn update_soul_storm(
    world: &mut GameWorld,
    state: &mut BossState,
    entity: &EnemyEntity,
    delta: f64,
    events: &mut BossSystemEvents,
    dmg_scale: f64,
) {
    let rotation_speed = (180.0 * PI) / 180.0;
    let angle = state.soul_storm_angle.unwrap_or(0.0) + rotation_speed * delta;
    state.soul_storm_angle = Some(angle);

    let left = state.phase_state.num("soulStormEmitTimer") - delta;
    state.phase_state.set("soulStormEmitTimer", left);
    if left <= 0.0 {
        state.phase_state.set("soulStormEmitTimer", 0.5);

        let count = 12;
        let orbit_radius = 250.0;
        for i in 0..count {
            let a = angle + (PI * 2.0 * f64::from(i)) / f64::from(count);
            let px = entity.x + dcos(a) * orbit_radius;
            let py = entity.y + dsin(a) * orbit_radius;
            let p = make_projectile(world, px, py, 0.0, 0.0, 15.0 * dmg_scale, 15.0, 0.6, "#1A1A1A");
            events.boss_projectiles.push(p);
        }
    }
}

/// Stagger doubles; from phase 2 the adapted weapon does half.
pub fn process_terminus_damage(state: &mut BossState, damage: f64, weapon_id: Option<&str>) -> f64 {
    if state.boss_id.0 != "terminus" {
        return damage;
    }
    if state.staggered {
        return damage * 2.0;
    }
    if state.current_phase >= 1 {
        let resist = state.phase_state.num("adaptiveWeaponId");
        // The stored number is a hash, always whole, so this is `String(number)`.
        if resist != 0.0 && weapon_id.is_some_and(|w| !w.is_empty() && (resist as i64).to_string() == w) {
            return damage * 0.5;
        }
    }
    damage
}

pub fn set_terminus_adaptive_resistance(state: &mut BossState, weapon_id: &str) {
    if state.boss_id.0 != "terminus" {
        return;
    }
    state.phase_state.set("adaptiveWeaponId", f64::from(hash_string(weapon_id)));
}

fn hash_string(s: &str) -> i32 {
    s.encode_utf16().fold(0i32, |hash, c| hash.wrapping_shl(5).wrapping_sub(hash).wrapping_add(i32::from(c)))
}

// ---- Damage, the DPS cap, phylactery places ---------------------------------

/// Shields, phylacteries, resistance and stagger. Returns the hp damage.
pub fn process_boss_damage(state: &mut BossState, damage: f64, weapon_id: Option<&str>) -> f64 {
    match state.boss_id.0 {
        "crimson_countess" => process_crimson_countess_damage(state, damage),
        "elder_lich_malachar" => process_elder_lich_damage(state, damage),
        "terminus" => process_terminus_damage(state, damage, weapon_id),
        _ => damage,
    }
}

/// The TypeScript writes the entity's hp in these two, so they take the world.
pub fn snapshot_boss_hp(state: &mut BossState, world: &GameWorld) {
    if let Some(hp) = state.entity(world).map(|e| e.hp) {
        state.hp_snapshot = hp;
    }
}

/// After collisions: what a 1-second window took beyond the cap is given back.
pub fn enforce_boss_dps_cap(state: &mut BossState, world: &mut GameWorld, delta: f64) {
    let Some(def) = BOSSES.0.get(state.def_index) else { return };
    let Some(hp) = state.entity(world).map(|e| e.hp) else { return };

    let frame_damage = (state.hp_snapshot - hp).max(0.0);
    state.damage_taken_this_second += frame_damage;

    state.damage_window_timer += delta;
    if state.damage_window_timer >= 1.0 {
        state.damage_window_timer -= 1.0;
        state.damage_taken_this_second = 0.0;
    }

    if def.dps_cap_per_second > 0.0 && state.damage_taken_this_second > def.dps_cap_per_second {
        let excess = state.damage_taken_this_second - def.dps_cap_per_second;
        if let Some(entity) = state.entity_mut(world) {
            entity.hp += excess;
            entity.hp = entity.hp.min(entity.max_hp);
        }
        state.damage_taken_this_second = def.dps_cap_per_second;
    }
}

/// inner, middle, outer
pub fn get_phylactery_positions(state: &BossState, world: &GameWorld) -> Option<[PhylacteryPosition; 3]> {
    if state.boss_id.0 != "elder_lich_malachar" {
        return None;
    }
    let entity = state.entity(world)?;
    let angle = state.phase_state.num("phylacteryOrbitAngle");
    let at = |a: f64, r: f64, key: &str| PhylacteryPosition {
        x: entity.x + dcos(a) * r,
        y: entity.y + dsin(a) * r,
        hp: state.phase_state.num(key),
    };
    Some([
        at(angle, 150.0, "innerPhylacteryHp"),
        at(angle + (PI * 2.0) / 3.0, 250.0, "middlePhylacteryHp"),
        at(angle + ((PI * 2.0) * 2.0) / 3.0, 350.0, "outerPhylacteryHp"),
    ])
}

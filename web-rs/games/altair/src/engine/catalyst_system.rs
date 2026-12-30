//! `engine/catalyst-system.ts`.
// The negated comparisons keep what the TypeScript does with NaN.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

use std::borrow::Cow;
use std::f64::consts::PI;

use kit::data::Text;

use super::data::{self, CatalystDef};
use super::dmath::{dcos, dsin, jround};
use super::status_effects::{apply_mark, apply_poison, apply_slow, apply_stun};
use super::store::PlayerStats;
use super::types::{CatalystState, GameWorld, IdSet, ParticleEntity, PickupEntity, PickupType, ProjectileEntity, Rec};

#[derive(Clone, Debug, Default)]
pub struct CatalystRuntimeState {
    pub catalyst_id: Text,
    /// From 0.
    pub level: f64,
    pub timer: f64,
    pub accumulator: f64,
    pub charges: f64,
    pub cooldown_timer: f64,
    pub active: bool,
    pub extra_state: Rec,
}

#[derive(Clone, Copy, Debug)]
pub struct HitContext {
    pub enemy_id: u32,
    pub damage: f64,
    pub weapon_id: Text,
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct KillContext {
    pub enemy_id: u32,
    pub x: f64,
    pub y: f64,
    pub was_poisoned: bool,
    pub enemy_tier: f64,
}

/// 0 for a param the catalyst has not; past the last level, the last.
fn get_param(def: &CatalystDef, key: &str, level: f64) -> f64 {
    let Some(values) = def.effect.params.get(key) else {
        return 0.0;
    };
    let at = f64::min(level, values.len() as f64 - 1.0);
    // Outside the array the TypeScript reads `undefined`.
    if at >= 0.0 && at.fract() == 0.0 { values[at as usize] } else { f64::NAN }
}

fn dist_sq(x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    let dx = x2 - x1;
    let dy = y2 - y1;
    dx * dx + dy * dy
}

fn dist(x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    dist_sq(x1, y1, x2, y2).sqrt()
}

/// An index into `world.enemies`, of the living only.
fn find_nearest_enemy(world: &GameWorld, x: f64, y: f64, max_range: f64, exclude: Option<&IdSet>) -> Option<usize> {
    let mut best = None;
    let mut best_d = max_range * max_range;
    for (i, e) in world.enemies.iter().enumerate() {
        if e.hp <= 0.0 {
            continue;
        }
        if exclude.is_some_and(|set| set.has(e.id)) {
            continue;
        }
        let d = dist_sq(x, y, e.x, e.y);
        if d < best_d {
            best_d = d;
            best = Some(i);
        }
    }
    best
}

/// No cap on the particles here, as in the TypeScript.
fn spawn_particle(world: &mut GameWorld, x: f64, y: f64, color: &'static str, count: u32) {
    for _ in 0..count {
        let angle = world.rng.rand() * PI * 2.0;
        let speed = 20.0 + world.rng.rand() * 40.0;
        let p = ParticleEntity {
            id: world.create_id(),
            x,
            y,
            vx: dcos(angle) * speed,
            vy: dsin(angle) * speed,
            life: 0.4 + world.rng.rand() * 0.3,
            max_life: 0.6,
            color: Cow::Borrowed(color),
            radius: 2.0 + world.rng.rand() * 2.0,
            ..Default::default()
        };
        world.particles.push(p);
    }
}

fn spawn_damage_number(world: &mut GameWorld, x: f64, y: f64, damage: f64, color: &'static str) {
    let rounded = jround(damage);
    let p = ParticleEntity {
        id: world.create_id(),
        x,
        y: y - 10.0,
        vx: (world.rng.rand() - 0.5) * 20.0,
        vy: -40.0,
        life: 0.8,
        max_life: 0.8,
        color: Cow::Borrowed(color),
        radius: 0.0,
        // `-0` is written "0".
        text: Some(if rounded == 0.0 { "0".to_string() } else { rounded.to_string() }),
        font_size: Some(12.0),
    };
    world.particles.push(p);
}

pub fn create_catalyst_runtime_states(catalysts: &[CatalystState]) -> Vec<CatalystRuntimeState> {
    catalysts
        .iter()
        .map(|c| CatalystRuntimeState { catalyst_id: c.catalyst_id, level: c.level - 1.0, ..Default::default() })
        .collect()
}

pub fn update_catalysts(world: &mut GameWorld, stats: PlayerStats, states: &mut [CatalystRuntimeState], delta: f64) {
    for rs in states {
        let Some(def) = data::catalyst(&rs.catalyst_id) else {
            continue;
        };

        if rs.cooldown_timer > 0.0 {
            rs.cooldown_timer = f64::max(0.0, rs.cooldown_timer - delta);
        }

        match rs.catalyst_id.0 {
            "wardens_crest" => tick_wardens_crest(rs, delta),
            "berserkers_brand" => tick_berserkers_brand(rs, delta),
            "paradox_gear" => tick_paradox_gear(rs, def, world, stats, delta),
            "sanguine_heart" => tick_sanguine_heart(rs, def, world, stats),
            "consecrated_water" => tick_consecrated_water(rs, def, world, stats, delta),
            "celestial_compass" => tick_celestial_compass(rs, def, world, delta),
            "phylactery_shard" => tick_phylactery_shard(rs, def, world, delta),
            // The others are event-driven.
            _ => {}
        }
    }
}

/// `timer` is the shield's time, `charges` its HP.
fn tick_wardens_crest(rs: &mut CatalystRuntimeState, delta: f64) {
    if rs.charges > 0.0 {
        rs.timer -= delta;
        if rs.timer <= 0.0 {
            rs.charges = 0.0;
            rs.timer = 0.0;
            rs.active = false;
        }
    }
}

fn tick_berserkers_brand(rs: &mut CatalystRuntimeState, delta: f64) {
    if rs.active {
        rs.timer -= delta;
        if rs.timer <= 0.0 {
            rs.active = false;
            rs.timer = 0.0;
        }
    }
}

fn tick_paradox_gear(
    rs: &mut CatalystRuntimeState,
    def: &CatalystDef,
    world: &mut GameWorld,
    stats: PlayerStats,
    delta: f64,
) {
    let interval = get_param(def, "intervalS", rs.level);
    let echo_duration = get_param(def, "echoDurationS", rs.level);
    let echo_damage_pct = get_param(def, "echoDmgPercent", rs.level) / 100.0;

    rs.timer += delta;

    if rs.timer >= interval {
        rs.timer -= interval;
        rs.active = true;
        rs.accumulator = echo_duration; // the echo's time left

        let (x, y) = (world.player.x, world.player.y);
        spawn_particle(world, x, y, "#EAB308", 6);
    }

    if !rs.active {
        return;
    }
    rs.accumulator -= delta;
    if rs.accumulator <= 0.0 {
        rs.active = false;
        rs.accumulator = 0.0;
        return;
    }

    let slow_pct = get_param(def, "slowPercent", rs.level);
    let slow_duration = get_param(def, "slowDurationS", rs.level);

    // A ghost shot about every half second.
    let prev_bucket = ((rs.accumulator + delta) / 0.5).floor();
    let cur_bucket = (rs.accumulator / 0.5).floor();
    if cur_bucket == prev_bucket {
        return;
    }
    let Some(at) = find_nearest_enemy(world, world.player.x, world.player.y, 300.0, None) else {
        return;
    };
    let dx = world.enemies[at].x - world.player.x;
    let dy = world.enemies[at].y - world.player.y;
    let mut d = (dx * dx + dy * dy).sqrt();
    if d == 0.0 || d.is_nan() {
        d = 1.0;
    }
    let speed = 250.0;

    let mut proj = ProjectileEntity {
        id: world.create_id(),
        x: world.player.x,
        y: world.player.y,
        radius: 5.0,
        vx: (dx / d) * speed,
        vy: (dy / d) * speed,
        damage: 10.0 * echo_damage_pct * stats.might,
        pierce_left: 1.0,
        lifetime: 1.5,
        is_enemy: false,
        weapon_id: Some(Text("paradox_echo")),
        color: Cow::Borrowed("#EAB30880"),
        ..Default::default()
    };

    if slow_pct > 0.0 {
        proj.slow_on_hit_pct = Some(slow_pct / 100.0);
        proj.slow_on_hit_duration = Some(slow_duration);
    }

    world.projectiles.push(proj);
}

/// A blood pulse when HP is low.
fn tick_sanguine_heart(rs: &mut CatalystRuntimeState, def: &CatalystDef, world: &mut GameWorld, stats: PlayerStats) {
    if rs.cooldown_timer > 0.0 {
        return;
    }

    let threshold_pct = get_param(def, "hpThresholdPercent", rs.level) / 100.0;
    let current_pct = world.player.hp / world.player.max_hp;
    if !(current_pct <= threshold_pct) {
        return;
    }

    let pulse_damage = get_param(def, "pulseDamage", rs.level) * stats.might;
    let pulse_radius = get_param(def, "pulseRadiusPx", rs.level);
    let cooldown = get_param(def, "cooldownS", rs.level);
    let heal_hp = get_param(def, "healHp", rs.level);
    let slow_pct = get_param(def, "slowPercent", rs.level);
    let slow_duration = get_param(def, "slowDurationS", rs.level);

    rs.cooldown_timer = cooldown;

    for i in 0..world.enemies.len() {
        let (px, py) = (world.player.x, world.player.y);
        let enemy = &mut world.enemies[i];
        if enemy.hp <= 0.0 {
            continue;
        }
        if dist(px, py, enemy.x, enemy.y) <= pulse_radius {
            enemy.hp -= pulse_damage;
            enemy.flash_timer = 0.15;
            let (x, y) = (enemy.x, enemy.y);
            spawn_damage_number(world, x, y, pulse_damage, "#DC2626");

            if slow_pct > 0.0 && slow_duration > 0.0 {
                apply_slow(&mut world.enemies[i].status_effects, slow_pct / 100.0, slow_duration, None);
            }
        }
    }

    if heal_hp > 0.0 {
        world.player.hp = f64::min(world.player.max_hp, world.player.hp + heal_hp);
    }

    let (x, y) = (world.player.x, world.player.y);
    spawn_particle(world, x, y, "#DC2626", 10);
}

/// Standing still for long enough hallows the ground there.
fn tick_consecrated_water(
    rs: &mut CatalystRuntimeState,
    def: &CatalystDef,
    world: &mut GameWorld,
    stats: PlayerStats,
    delta: f64,
) {
    let activation_time = get_param(def, "activationTimeS", rs.level);
    let zone_radius = get_param(def, "zoneRadiusPx", rs.level);
    let damage_per_tick = get_param(def, "dmgPerTick", rs.level);
    let tick_interval = get_param(def, "tickIntervalS", rs.level);
    let self_heal = get_param(def, "selfHealPerS", rs.level);

    let stationary = world.input_state.dx.abs() < 0.1 && world.input_state.dy.abs() < 0.1;

    if stationary {
        rs.timer += delta;
    } else {
        rs.timer = 0.0;
        rs.active = false;
    }

    if rs.timer >= activation_time && !rs.active {
        rs.active = true;
        rs.extra_state.set("zoneX", world.player.x);
        rs.extra_state.set("zoneY", world.player.y);
        rs.extra_state.set("tickTimer", 0.0);

        let (x, y) = (world.player.x, world.player.y);
        spawn_particle(world, x, y, "#38BDF8", 8);
    }

    if !rs.active {
        return;
    }
    let mut tick_timer = rs.extra_state.num("tickTimer") + delta;
    rs.extra_state.set("tickTimer", tick_timer);
    if !(tick_timer >= tick_interval) {
        return;
    }
    tick_timer -= tick_interval;
    rs.extra_state.set("tickTimer", tick_timer);

    let zx = rs.extra_state.get("zoneX").unwrap_or(world.player.x);
    let zy = rs.extra_state.get("zoneY").unwrap_or(world.player.y);

    for enemy in &mut world.enemies {
        if enemy.hp <= 0.0 {
            continue;
        }
        if dist(zx, zy, enemy.x, enemy.y) <= zone_radius {
            enemy.hp -= damage_per_tick * stats.might;
            enemy.flash_timer = 0.05;
        }
    }

    // Level 3 heals in the zone.
    if self_heal > 0.0 && dist(zx, zy, world.player.x, world.player.y) <= zone_radius {
        world.player.hp = f64::min(world.player.max_hp, world.player.hp + self_heal * tick_interval);
    }
}

/// A pulse that marks all in range.
fn tick_celestial_compass(rs: &mut CatalystRuntimeState, def: &CatalystDef, world: &mut GameWorld, delta: f64) {
    let interval = get_param(def, "intervalS", rs.level);
    let pulse_range = get_param(def, "pulseRangePx", rs.level);
    let reveal_duration = get_param(def, "revealDurationS", rs.level);
    let damage_bonus_pct = get_param(def, "dmgBonusPercent", rs.level) / 100.0;

    rs.timer += delta;

    if rs.timer >= interval {
        rs.timer -= interval;

        let (px, py) = (world.player.x, world.player.y);
        for enemy in &mut world.enemies {
            if enemy.hp <= 0.0 {
                continue;
            }
            if dist(px, py, enemy.x, enemy.y) <= pulse_range {
                apply_mark(&mut enemy.status_effects, damage_bonus_pct, reveal_duration, None);
            }
        }

        spawn_particle(world, px, py, "#818CF8", 8);
    }
}

fn wisp_key(i: u32) -> String {
    format!("wisp_{i}_life")
}

/// Wisps orbit, burn what they touch, and at level 3 heal.
fn tick_phylactery_shard(rs: &mut CatalystRuntimeState, def: &CatalystDef, world: &mut GameWorld, delta: f64) {
    let heal_per_wisp = get_param(def, "healPerWispPerS", rs.level);

    let mut active_wisps = 0.0;
    for i in 0..4u32 {
        let key = wisp_key(i);
        let Some(life) = rs.extra_state.get(&key).filter(|l| *l > 0.0) else {
            continue;
        };
        let left = life - delta;
        if left <= 0.0 {
            rs.extra_state.set(key, 0.0);
            continue;
        }
        rs.extra_state.set(key, left);
        active_wisps += 1.0;

        let wisp_dps = get_param(def, "wispDps", rs.level);
        let orbit_radius = get_param(def, "orbitRadiusPx", rs.level);
        let angle = (world.time * 2.0 + (f64::from(i) * PI * 2.0) / 4.0) % (PI * 2.0);
        let wx = world.player.x + dcos(angle) * orbit_radius;
        let wy = world.player.y + dsin(angle) * orbit_radius;

        for enemy in &mut world.enemies {
            if enemy.hp <= 0.0 {
                continue;
            }
            if dist(wx, wy, enemy.x, enemy.y) <= 30.0 {
                enemy.hp -= wisp_dps * delta;
                enemy.flash_timer = f64::max(enemy.flash_timer, 0.05);
            }
        }
    }

    rs.charges = active_wisps;

    if heal_per_wisp > 0.0 && active_wisps > 0.0 {
        world.player.hp = f64::min(world.player.max_hp, world.player.hp + heal_per_wisp * active_wisps * delta);
    }
}

// ---- On hit -----------------------------------------------------------------

pub fn on_catalyst_hit(
    states: &mut [CatalystRuntimeState],
    world: &mut GameWorld,
    stats: PlayerStats,
    context: HitContext,
) {
    for rs in states {
        let Some(def) = data::catalyst(&rs.catalyst_id) else {
            continue;
        };
        match rs.catalyst_id.0 {
            "hawk_talon" => handle_hawk_talon_hit(rs, def, world, context),
            "storm_conduit" => handle_storm_conduit_hit(rs, def, world, stats, context),
            _ => {}
        }
    }
}

/// Focus stacks on each enemy.
fn handle_hawk_talon_hit(rs: &mut CatalystRuntimeState, def: &CatalystDef, world: &mut GameWorld, context: HitContext) {
    let max_stacks = get_param(def, "maxStacks", rs.level);
    let damage_per_stack = get_param(def, "dmgPerStackPercent", rs.level) / 100.0;
    let stack_timeout = get_param(def, "stackTimeoutS", rs.level);
    let pierce_at_max = get_param(def, "pierceAtMax", rs.level);

    let stack_key = format!("enemy_{}", context.enemy_id);
    let timer_key = format!("enemy_{}_timer", context.enemy_id);

    let new_stacks = f64::min(rs.extra_state.num(&stack_key) + 1.0, max_stacks);
    rs.extra_state.set(stack_key, new_stacks);
    rs.extra_state.set(timer_key, stack_timeout);

    let Some(at) = world.enemies.iter().position(|e| e.id == context.enemy_id) else {
        return;
    };
    if !(world.enemies[at].hp > 0.0) {
        return;
    }
    let bonus = context.damage * damage_per_stack * new_stacks;
    world.enemies[at].hp -= bonus;
    if bonus >= 1.0 {
        let (x, y) = (world.enemies[at].x, world.enemies[at].y);
        spawn_damage_number(world, x, y, bonus, "#78716C");
    }

    // A small mark flags the pierce at full stacks.
    if new_stacks >= max_stacks && pierce_at_max > 0.0 {
        apply_mark(&mut world.enemies[at].status_effects, 0.01, stack_timeout, None);
    }
}

/// A chance of a static discharge off a wounded enemy.
fn handle_storm_conduit_hit(
    rs: &mut CatalystRuntimeState,
    def: &CatalystDef,
    world: &mut GameWorld,
    stats: PlayerStats,
    context: HitContext,
) {
    let proc_chance = get_param(def, "procChancePercent", rs.level) / 100.0;
    let discharge_damage = get_param(def, "dischargeDamage", rs.level);
    let discharge_aoe = get_param(def, "dischargeAoePx", rs.level);
    let chain_count = get_param(def, "chainCount", rs.level);
    let chain_range = get_param(def, "chainRangePx", rs.level);
    let chain_damage_pct = get_param(def, "chainDmgPercent", rs.level) / 100.0;
    let stun_duration = get_param(def, "stunDurationS", rs.level);

    let Some(at) = world.enemies.iter().position(|e| e.id == context.enemy_id) else {
        return;
    };
    if world.enemies[at].hp <= 0.0 || world.enemies[at].hp >= world.enemies[at].max_hp {
        return;
    }

    if world.rng.rand() > proc_chance {
        return;
    }

    let mut hit = IdSet::default();
    for i in 0..world.enemies.len() {
        let e = &mut world.enemies[i];
        if e.hp <= 0.0 {
            continue;
        }
        if dist(context.x, context.y, e.x, e.y) <= discharge_aoe {
            e.hp -= discharge_damage * stats.might;
            e.flash_timer = 0.15;
            hit.add(e.id);
            let (x, y) = (e.x, e.y);
            spawn_damage_number(world, x, y, discharge_damage * stats.might, "#FACC15");
        }
    }

    // Level 3 stuns the first target.
    if stun_duration > 0.0 && world.enemies[at].hp > 0.0 {
        apply_stun(&mut world.enemies[at].status_effects, stun_duration, None);
    }

    if chain_count > 0.0 {
        let mut chain_x = context.x;
        let mut chain_y = context.y;
        let mut c = 0.0;
        while c < chain_count {
            let Some(next) = find_nearest_enemy(world, chain_x, chain_y, chain_range, Some(&hit)) else {
                break;
            };

            let chain_damage = discharge_damage * chain_damage_pct * stats.might;
            let target = &mut world.enemies[next];
            target.hp -= chain_damage;
            target.flash_timer = 0.1;
            hit.add(target.id);
            let (x, y) = (target.x, target.y);
            spawn_damage_number(world, x, y, chain_damage, "#FACC15");
            spawn_particle(world, x, y, "#FACC15", 3);

            chain_x = x;
            chain_y = y;
            c += 1.0;
        }
    }

    spawn_particle(world, context.x, context.y, "#FACC15", 5);
}

// ---- On kill ----------------------------------------------------------------

pub fn on_catalyst_kill(
    states: &mut [CatalystRuntimeState],
    world: &mut GameWorld,
    stats: PlayerStats,
    context: KillContext,
) {
    for rs in states {
        let Some(def) = data::catalyst(&rs.catalyst_id) else {
            continue;
        };
        match rs.catalyst_id.0 {
            "blighted_venom" => handle_blighted_venom_kill(rs, def, world, stats, context),
            "phylactery_shard" => handle_phylactery_shard_kill(rs, def, world, context),
            "moonpetal_wreath" => handle_moonpetal_wreath_kill(rs, def, world, context),
            "cinder_core" => handle_cinder_core_kill(rs, def, world, context),
            _ => {}
        }

        if rs.catalyst_id.0 == "hawk_talon" {
            rs.extra_state.remove(&format!("enemy_{}", context.enemy_id));
            rs.extra_state.remove(&format!("enemy_{}_timer", context.enemy_id));
        }
    }
}

/// A poisoned enemy leaves a toxic pool (in `world.pools`).
fn handle_blighted_venom_kill(
    rs: &mut CatalystRuntimeState,
    def: &CatalystDef,
    world: &mut GameWorld,
    stats: PlayerStats,
    context: KillContext,
) {
    if !context.was_poisoned {
        return;
    }

    let corpse_damage = get_param(def, "corpseDamage", rs.level);
    let corpse_duration = get_param(def, "corpseDurationS", rs.level);
    let poison_dps = get_param(def, "poisonDps", rs.level);
    let poison_duration = get_param(def, "poisonDurationS", rs.level);
    let slow_pct = get_param(def, "slowPercent", rs.level);
    let elite_size_bonus = get_param(def, "eliteCorpseSizeBonus", rs.level);

    let base_radius = 30.0;
    let elite = context.enemy_tier >= 4.0;
    let radius = if elite { base_radius * (1.0 + elite_size_bonus / 100.0) } else { base_radius };

    let mut pool = ProjectileEntity {
        id: world.create_id(),
        x: context.x,
        y: context.y,
        radius,
        vx: 0.0,
        vy: 0.0,
        damage: 0.0,
        pierce_left: 999.0,
        lifetime: corpse_duration,
        is_enemy: false,
        weapon_id: Some(Text("blighted_corpse")),
        color: Cow::Borrowed("#22C55E40"),
        is_pool: true,
        pool_damage_per_tick: Some(corpse_damage * stats.might),
        pool_tick_interval: Some(0.5),
        pool_timer: Some(0.0),
        pool_radius: Some(radius),
        ..Default::default()
    };
    if slow_pct > 0.0 {
        pool.pool_slow_pct = Some(slow_pct / 100.0);
    }
    world.pools.push(pool);

    for enemy in &mut world.enemies {
        if enemy.hp <= 0.0 {
            continue;
        }
        if dist(context.x, context.y, enemy.x, enemy.y) <= radius {
            apply_poison(&mut enemy.status_effects, poison_dps, poison_duration, None);
            if slow_pct > 0.0 {
                apply_slow(&mut enemy.status_effects, slow_pct / 100.0, 2.0, None);
            }
        }
    }

    spawn_particle(world, context.x, context.y, "#22C55E", 5);
}

/// A near kill may leave a soul wisp.
fn handle_phylactery_shard_kill(
    rs: &mut CatalystRuntimeState,
    def: &CatalystDef,
    world: &mut GameWorld,
    context: KillContext,
) {
    let proc_chance = get_param(def, "procChancePercent", rs.level) / 100.0;
    let wisp_duration = get_param(def, "wispDurationS", rs.level);
    let max_wisps = get_param(def, "maxWisps", rs.level);
    let kill_proximity = get_param(def, "killProximityPx", rs.level);

    if dist(world.player.x, world.player.y, context.x, context.y) > kill_proximity {
        return;
    }
    if rs.charges >= max_wisps {
        return;
    }
    if world.rng.rand() > proc_chance {
        return;
    }

    let mut i = 0u32;
    while f64::from(i) < max_wisps {
        let key = wisp_key(i);
        if rs.extra_state.num(&key) <= 0.0 {
            rs.extra_state.set(key, wisp_duration);
            rs.charges += 1.0;
            break;
        }
        i += 1;
    }

    spawn_particle(world, context.x, context.y, "#6B21A8", 4);
}

/// A near kill leaves a life mote, up to a number in the run.
fn handle_moonpetal_wreath_kill(
    rs: &mut CatalystRuntimeState,
    def: &CatalystDef,
    world: &mut GameWorld,
    context: KillContext,
) {
    let kill_proximity = get_param(def, "killProximityPx", rs.level);
    let heal_hp = get_param(def, "healHp", rs.level);
    let mote_duration = get_param(def, "moteDurationS", rs.level);
    let max_motes = get_param(def, "maxMotes", rs.level);

    if dist(world.player.x, world.player.y, context.x, context.y) > kill_proximity {
        return;
    }

    let mote_count = rs.extra_state.num("moteCount");
    if mote_count >= max_motes {
        return;
    }

    let id = world.create_id();
    world.pickups.push(PickupEntity {
        id,
        x: context.x,
        y: context.y,
        radius: 8.0,
        kind: PickupType::Food,
        value: heal_hp,
        magnetized: false,
    });

    rs.extra_state.set("moteCount", mote_count + 1.0);

    // The TypeScript takes an id for this name, so one is taken here too.
    let timer_id = world.create_id();
    rs.extra_state.set(format!("mote_{timer_id}_timer"), mote_duration);

    spawn_particle(world, context.x, context.y, "#FDE68A", 3);
}

/// A chance that the kill spreads fire.
fn handle_cinder_core_kill(
    rs: &mut CatalystRuntimeState,
    def: &CatalystDef,
    world: &mut GameWorld,
    context: KillContext,
) {
    let ignite_chance = get_param(def, "igniteChancePercent", rs.level) / 100.0;
    let burn_dps = get_param(def, "burnDps", rs.level);
    let burn_duration = get_param(def, "burnDurationS", rs.level);
    let spread_radius = get_param(def, "spreadRadiusPx", rs.level);
    let armor_reduction = get_param(def, "armorReductionPercent", rs.level);

    if world.rng.rand() > ignite_chance {
        return;
    }

    for enemy in &mut world.enemies {
        if enemy.hp <= 0.0 {
            continue;
        }
        if dist(context.x, context.y, enemy.x, enemy.y) <= spread_radius {
            // The burn is a poison.
            apply_poison(&mut enemy.status_effects, burn_dps, burn_duration, None);
            if armor_reduction > 0.0 {
                apply_mark(&mut enemy.status_effects, armor_reduction / 100.0, burn_duration, None);
            }
        }
    }

    spawn_particle(world, context.x, context.y, "#F97316", 6);
}

// ---- On damage taken --------------------------------------------------------

pub fn on_catalyst_damage_taken(
    states: &mut [CatalystRuntimeState],
    world: &mut GameWorld,
    stats: PlayerStats,
    damage: f64,
) {
    for rs in states {
        let Some(def) = data::catalyst(&rs.catalyst_id) else {
            continue;
        };
        match rs.catalyst_id.0 {
            "wardens_crest" => handle_wardens_crest_damage(rs, def, damage),
            "berserkers_brand" => handle_berserkers_brand_damage(rs, def, world, stats),
            _ => {}
        }
    }
}

fn handle_wardens_crest_damage(rs: &mut CatalystRuntimeState, def: &CatalystDef, damage: f64) {
    let shield_pct = get_param(def, "shieldPercent", rs.level) / 100.0;
    let shield_duration = get_param(def, "shieldDurationS", rs.level);
    let min_shield = get_param(def, "minShieldHp", rs.level);
    let melee_damage_bonus = get_param(def, "meleeDmgBonusWhileShielded", rs.level);

    rs.charges = f64::max(min_shield, damage * shield_pct);
    rs.timer = shield_duration;
    rs.active = true;

    if melee_damage_bonus > 0.0 {
        rs.extra_state.set("meleeBonusPct", melee_damage_bonus);
        rs.extra_state.set("meleeBonusReady", 1.0);
    }
}

fn handle_berserkers_brand_damage(
    rs: &mut CatalystRuntimeState,
    def: &CatalystDef,
    world: &mut GameWorld,
    stats: PlayerStats,
) {
    let damage_bonus = get_param(def, "dmgBonusPercent", rs.level);
    let buff_window = get_param(def, "buffWindowS", rs.level);
    let shockwave = get_param(def, "shockwave", rs.level);
    let shockwave_radius = get_param(def, "shockwaveRadiusPx", rs.level);
    let shockwave_damage = get_param(def, "shockwaveDamage", rs.level);
    let shockwave_cooldown = get_param(def, "shockwaveCooldownS", rs.level);

    rs.active = true;
    rs.timer = buff_window;
    rs.extra_state.set("dmgBonusPct", damage_bonus);

    let area_bonus = get_param(def, "areaBonusPercent", rs.level);
    if area_bonus > 0.0 {
        rs.extra_state.set("areaBonusPct", area_bonus);
    }

    if shockwave > 0.0 && rs.cooldown_timer <= 0.0 {
        rs.cooldown_timer = shockwave_cooldown;

        for i in 0..world.enemies.len() {
            let (px, py) = (world.player.x, world.player.y);
            let enemy = &mut world.enemies[i];
            if enemy.hp <= 0.0 {
                continue;
            }
            if dist(px, py, enemy.x, enemy.y) <= shockwave_radius {
                enemy.hp -= shockwave_damage * stats.might;
                enemy.flash_timer = 0.15;
                let (x, y) = (enemy.x, enemy.y);
                spawn_damage_number(world, x, y, shockwave_damage * stats.might, "#B91C1C");
            }
        }

        let (x, y) = (world.player.x, world.player.y);
        spawn_particle(world, x, y, "#B91C1C", 8);
    }
}

// ---- On attack --------------------------------------------------------------

pub fn on_catalyst_attack(
    states: &mut [CatalystRuntimeState],
    world: &mut GameWorld,
    stats: PlayerStats,
    _weapon_id: Text,
) {
    for rs in states {
        let Some(def) = data::catalyst(&rs.catalyst_id) else {
            continue;
        };
        if rs.catalyst_id.0 == "astral_focus" {
            handle_astral_focus_attack(rs, def, world, stats);
        }
    }
}

/// A homing spark every Nth attack.
fn handle_astral_focus_attack(
    rs: &mut CatalystRuntimeState,
    def: &CatalystDef,
    world: &mut GameWorld,
    stats: PlayerStats,
) {
    let attacks_per_spark = get_param(def, "attacksPerSpark", rs.level);
    let spark_damage = get_param(def, "sparkDamage", rs.level);
    let spark_pierce = get_param(def, "sparkPierce", rs.level);
    let final_aoe = get_param(def, "finalAoePx", rs.level);
    let homing_range = get_param(def, "homingRangePx", rs.level);

    rs.accumulator += 1.0;
    if !(rs.accumulator >= attacks_per_spark) {
        return;
    }
    rs.accumulator = 0.0;

    let Some(at) = find_nearest_enemy(world, world.player.x, world.player.y, homing_range, None) else {
        return;
    };
    let dx = world.enemies[at].x - world.player.x;
    let dy = world.enemies[at].y - world.player.y;
    let mut d = (dx * dx + dy * dy).sqrt();
    if d == 0.0 || d.is_nan() {
        d = 1.0;
    }
    let speed = 300.0;

    let mut spark = ProjectileEntity {
        id: world.create_id(),
        x: world.player.x,
        y: world.player.y,
        radius: 6.0,
        vx: (dx / d) * speed,
        vy: (dy / d) * speed,
        damage: spark_damage * stats.might,
        pierce_left: spark_pierce,
        lifetime: 2.0,
        is_enemy: false,
        weapon_id: Some(Text("arcane_spark")),
        color: Cow::Borrowed("#A855F7"),
        homing: true,
        homing_strength: Some(5.0),
        ..Default::default()
    };
    if final_aoe > 0.0 {
        spark.aoe_radius = Some(final_aoe);
    }
    world.projectiles.push(spark);

    let (x, y) = (world.player.x, world.player.y);
    spawn_particle(world, x, y, "#A855F7", 3);
}

// ---- On projectile miss (Whetstone) -----------------------------------------

/// `expired` is a copy, not an element of `world.projectiles`.
pub fn on_catalyst_projectile_miss(
    states: &mut [CatalystRuntimeState],
    world: &mut GameWorld,
    _stats: PlayerStats,
    expired: &ProjectileEntity,
) -> Option<ProjectileEntity> {
    for rs in states {
        if rs.catalyst_id.0 != "whetstone" {
            continue;
        }
        let Some(def) = data::catalyst(&rs.catalyst_id) else {
            continue;
        };

        let chance = get_param(def, "ricochetChancePercent", rs.level) / 100.0;
        let damage_pct = get_param(def, "ricochetDmgPercent", rs.level) / 100.0;
        let range = get_param(def, "ricochetRangePx", rs.level);
        let pierce = get_param(def, "ricochetPierce", rs.level);

        if world.rng.rand() > chance {
            return None;
        }

        let at = find_nearest_enemy(world, expired.x, expired.y, range, None)?;
        let dx = world.enemies[at].x - expired.x;
        let dy = world.enemies[at].y - expired.y;
        let mut d = (dx * dx + dy * dy).sqrt();
        if d == 0.0 || d.is_nan() {
            d = 1.0;
        }
        let mut speed = (expired.vx * expired.vx + expired.vy * expired.vy).sqrt();
        if speed == 0.0 || speed.is_nan() {
            speed = 200.0;
        }

        let ricochet = ProjectileEntity {
            id: world.create_id(),
            x: expired.x,
            y: expired.y,
            radius: expired.radius,
            vx: (dx / d) * speed,
            vy: (dy / d) * speed,
            damage: expired.damage * damage_pct,
            pierce_left: pierce,
            lifetime: 1.5,
            is_enemy: false,
            weapon_id: expired.weapon_id,
            color: Cow::Borrowed("#9CA3AF"),
            ..Default::default()
        };

        spawn_particle(world, expired.x, expired.y, "#9CA3AF", 3);

        return Some(ricochet);
    }

    None
}

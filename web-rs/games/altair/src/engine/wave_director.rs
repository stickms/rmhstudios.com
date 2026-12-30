//! `engine/wave-director.ts`.

use std::f64::consts::PI;

use kit::data::Text;

use super::data::{
    self, EnemyDef, WAVES, get_damage_scale, get_hp_scale, get_speed_scale, get_xp_scale, heat_modifiers,
};
use super::dmath::{dcos, dsin, jround};
use super::tables::{Behavior, WaveSpecial};
use super::types::{EnemyEntity, GameWorld, Rec};

/// Seconds after a boss's time during which it may still spawn (held back while another boss lives).
const BOSS_SPAWN_WINDOW: f64 = 30.0;

#[derive(Clone, Debug, Default)]
pub struct WaveDirectorState {
    pub budget_accumulator: f64,
    pub last_spawn_time: f64,
    /// A `Set`.
    pub boss_spawned: Vec<Text>,
    pub surge_timer: f64,
    pub next_surge_index: usize,
}

#[derive(Clone, Debug, Default)]
pub struct WaveDirectorEvents {
    pub boss_spawn: Option<Text>,
    pub calm_before_storm: bool,
    pub victory: bool,
    pub spawned: Vec<Text>,
}

pub fn create_wave_director_state() -> WaveDirectorState {
    WaveDirectorState::default()
}

/// Whether no more may spawn: the living (not the corpses) are at the cap.
fn at_cap(world: &GameWorld) -> bool {
    alive_enemy_count(world) >= WAVES.max_active_enemies
}

fn alive_enemy_count(world: &GameWorld) -> f64 {
    world.enemies.iter().filter(|e| !e.is_dead).count() as f64
}

/// JavaScript's `value || fallback` on a number that may not be there.
fn or(value: Option<f64>, fallback: f64) -> f64 {
    value.filter(|v| *v != 0.0 && !v.is_nan()).unwrap_or(fallback)
}

fn param(def: &EnemyDef, name: &str) -> Option<f64> {
    def.special_params.get(name).copied()
}

fn threat_cost(id: &str) -> f64 {
    or(WAVES.threat_costs.iter().find(|(name, _)| name.0 == id).map(|(_, cost)| *cost), 1.0)
}

fn get_random_spawn_position(world: &mut GameWorld, min_dist: f64, max_dist: f64) -> (f64, f64) {
    let angle = world.rng.rand() * PI * 2.0;
    let dist = min_dist + world.rng.rand() * (max_dist - min_dist);
    (world.player.x + dcos(angle) * dist, world.player.y + dsin(angle) * dist)
}

fn spawn_enemy(world: &mut GameWorld, def_id: &str, x: f64, y: f64, hp_multiplier: f64) -> Option<EnemyEntity> {
    let def = data::enemy(def_id)?;

    let time_min = world.time / 60.0;
    let hp_scale = get_hp_scale(time_min);
    let dmg_scale = get_damage_scale(time_min);
    let spd_scale = get_speed_scale(time_min);

    // Heat 0 multiplies by exactly 1.
    let heat = heat_modifiers(world.heat.unwrap_or(0.0));
    let base_hp = def.base_hp * hp_scale * hp_multiplier * heat.hp;
    let base_dmg = def.base_damage * dmg_scale * heat.damage;
    let base_spd = def.base_speed * spd_scale * heat.speed;

    // Speed variance for swarm rats
    let mut speed_mod = 1.0;
    if def.behavior == Behavior::Swarm {
        let variance = or(param(def, "speedVariance"), 0.2);
        speed_mod = 1.0 + (world.rng.rand() * 2.0 - 1.0) * variance;
    }

    let mut enemy = EnemyEntity {
        id: world.create_id(),
        x,
        y,
        radius: def.radius,
        def_id: def.id,
        hp: base_hp,
        max_hp: base_hp,
        damage: base_dmg,
        speed: base_spd * speed_mod,
        xp_drop: jround(def.xp_drop * get_xp_scale(time_min)),
        flash_timer: 0.0,
        ai_state: Text("chase"),
        ai_timer: 0.0,
        ai_timer2: 0.0,
        ai_params: Rec::default(),
        status_effects: Vec::new(),
        is_boss: false,
        armor: or(param(def, "armor"), 0.0),
        intangible: false,
        can_fly: def.can_fly,
        opacity: 1.0,
        dash_vx: 0.0,
        dash_vy: 0.0,
        last_move_vx: 0.0,
        last_move_vy: 0.0,
        is_dead: false,
        corpse_timer: 0.0,
        ..Default::default()
    };

    // The first AI state, by behaviour
    match def.behavior {
        Behavior::Stealth => {
            enemy.ai_state = Text("invisible");
            enemy.opacity = 0.1;
            enemy.intangible = true;
        }
        Behavior::Phaser => enemy.ai_timer = or(param(def, "phaseCooldown"), 4.0),
        Behavior::Pouncer => enemy.ai_timer = 2.0,
        Behavior::RangedKiter | Behavior::SupportCaster | Behavior::EliteRanged | Behavior::NecroCaster => {
            let first =
                or(param(def, "fireCooldown"), or(param(def, "laserCooldown"), or(param(def, "volleyCooldown"), 3.0)));
            let second = or(param(def, "empowerCooldown"), or(param(def, "resurrectCooldown"), 10.0));
            enemy.ai_timer = first * 0.5;
            enemy.ai_timer2 = second * 0.5;
        }
        Behavior::TankSlammer => enemy.ai_timer = or(param(def, "slamCooldown"), 5.0),
        Behavior::HeavyMelee => {
            enemy.ai_timer = or(param(def, "meleeCooldown"), 2.0);
            enemy.ai_timer2 = or(param(def, "shockwaveCooldown"), 6.0);
        }
        Behavior::Disabler => enemy.ai_timer = or(param(def, "screamCooldown"), 7.0) * 0.5,
        Behavior::EliteMelee => enemy.ai_timer2 = or(param(def, "batSummonCooldown"), 8.0),
        Behavior::MeleeLunger => enemy.ai_timer = or(param(def, "attackInterval"), 1.5),
        Behavior::ZoneDenier => enemy.ai_timer = 0.5,
        Behavior::DirectChase | Behavior::Sinusoidal | Behavior::Swarm => {}
    }

    // Lich phylactery
    if def.behavior == Behavior::NecroCaster {
        enemy.ai_params.set("phylacteryHp", or(param(def, "phylacteryHp"), 30.0));
    }

    Some(enemy)
}

/// `spawnEnemy` with `events.spawned`, pushed onto the world.
fn spawn_into(world: &mut GameWorld, def_id: &str, x: f64, y: f64, spawned: &mut Vec<Text>) {
    if let Some(enemy) = spawn_enemy(world, def_id, x, y, 1.0) {
        spawned.push(enemy.def_id);
        world.enemies.push(enemy);
    }
}

/// One of a composition, at a place in the ring: swarm rats come in packs.
fn spawn_group(world: &mut GameWorld, def_id: &str, spawned: &mut Vec<Text>) {
    let (x, y) = get_random_spawn_position(world, 450.0, 750.0);
    if def_id != "swarm_rat" {
        spawn_into(world, def_id, x, y, spawned);
        return;
    }
    let def = data::enemy("swarm_rat");
    let pack_min = or(def.and_then(|d| param(d, "packSizeMin")), 8.0);
    let pack_max = or(def.and_then(|d| param(d, "packSizeMax")), 12.0);
    let pack_size = pack_min + (world.rng.rand() * (pack_max - pack_min + 1.0)).floor();
    let mut j = 0.0;
    while j < pack_size {
        if at_cap(world) {
            break;
        }
        let offset_x = (world.rng.rand() - 0.5) * 60.0;
        let offset_y = (world.rng.rand() - 0.5) * 60.0;
        spawn_into(world, "swarm_rat", x + offset_x, y + offset_y, spawned);
        j += 1.0;
    }
}

/// Removes off-screen Tier 1 enemies, farthest first, when well over the cap.
fn despawn_excess(world: &mut GameWorld) {
    // A soft overflow is allowed.
    let soft_cap = WAVES.max_active_enemies + 50.0;
    let alive = alive_enemy_count(world);
    if alive <= soft_cap {
        return;
    }

    let screen_half_w = 480.0;
    let screen_half_h = 320.0;
    // (index, distance squared)
    let mut tier1: Vec<(usize, f64)> = Vec::new();
    for (i, e) in world.enemies.iter().enumerate() {
        if e.is_dead {
            continue;
        }
        if e.def_id.0 == "shambler" || e.def_id.0 == "bat" {
            let dx = e.x - world.player.x;
            let dy = e.y - world.player.y;
            if dx.abs() < screen_half_w && dy.abs() < screen_half_h {
                continue;
            }
            tier1.push((i, dx * dx + dy * dy));
        }
    }

    tier1.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));

    let to_remove = (alive - WAVES.max_active_enemies) as usize;
    let mut remove = vec![false; world.enemies.len()];
    for &(index, _) in tier1.iter().take(to_remove) {
        remove[index] = true;
    }

    let mut flags = remove.into_iter();
    world.enemies.retain(|_| !flags.next().unwrap_or(false));
}

pub fn update_wave_director(world: &mut GameWorld, state: &mut WaveDirectorState, delta: f64) -> WaveDirectorEvents {
    let mut events = WaveDirectorEvents::default();
    let time_seconds = world.time;
    let time_minutes = time_seconds / 60.0;

    let timeline = &WAVES.timeline;
    let mut current_wave = &timeline.0[0];
    for wave in timeline {
        if time_seconds >= wave.start_time && (time_seconds < wave.end_time || wave.start_time == wave.end_time) {
            current_wave = wave;
        }
    }

    // Boss spawns. Each boss wave has no length and a recovery wave begins at the same instant, so the boss entries
    // are scanned by themselves. A boss comes within a short window after its time and never while another lives.
    for wave in timeline {
        let (Some(WaveSpecial::BossSpawn), Some(boss_id)) = (wave.special_event, wave.boss_id) else { continue };
        if boss_id.0.is_empty() || state.boss_spawned.contains(&boss_id) {
            continue;
        }
        if time_seconds < wave.start_time || time_seconds >= wave.start_time + BOSS_SPAWN_WINDOW {
            continue;
        }
        if world.boss_active {
            continue;
        }
        state.boss_spawned.push(boss_id);
        events.boss_spawn = Some(boss_id);
        break;
    }

    if current_wave.special_event == Some(WaveSpecial::CalmBeforeStorm) {
        events.calm_before_storm = true;
        return events;
    }

    // Victory: all bosses dead and past 20:00
    if time_seconds > 1200.0 && !world.boss_active && state.boss_spawned.iter().any(|id| id.0 == "terminus") {
        events.victory = true;
        return events;
    }

    if current_wave.enemy_composition.is_empty() || current_wave.spawn_rate_multiplier == 0.0 {
        return events;
    }

    let base_budget = 2.0 + time_minutes * 1.5 + time_minutes * time_minutes * 0.15;
    let effective_budget = base_budget * current_wave.spawn_rate_multiplier;

    let boss_modifier = if world.boss_active { 0.5 } else { 1.0 };

    let spawn_rate = effective_budget * boss_modifier * heat_modifiers(world.heat.unwrap_or(0.0)).spawn;
    state.budget_accumulator += spawn_rate * delta;
    // The bank holds at most about 3 s of spawning.
    state.budget_accumulator = state.budget_accumulator.min((spawn_rate * 3.0).max(8.0));

    // Surge spawning
    if current_wave.special_event == Some(WaveSpecial::Surge) {
        state.surge_timer -= delta;
        if state.surge_timer <= 0.0 {
            state.surge_timer = 10.0;
            // A burst of 30 Tier 1 and 3-5 high tier enemies
            for _ in 0..30 {
                if at_cap(world) {
                    break;
                }
                let (x, y) = get_random_spawn_position(world, 400.0, 700.0);
                let kind = if world.rng.rand() < 0.5 { "shambler" } else { "bat" };
                spawn_into(world, kind, x, y, &mut events.spawned);
            }
            let high_tier = ["vampire_noble", "arcane_construct", "death_knight", "bone_golem", "witch"];
            let high_tier_count = 3.0 + (world.rng.rand() * 3.0).floor();
            let mut i = 0.0;
            while i < high_tier_count {
                if at_cap(world) {
                    break;
                }
                let (x, y) = get_random_spawn_position(world, 400.0, 700.0);
                let kind = high_tier[(world.rng.rand() * high_tier.len() as f64).floor() as usize];
                spawn_into(world, kind, x, y, &mut events.spawned);
                i += 1.0;
            }
        }
    }

    // Spend the budget
    while state.budget_accumulator >= 1.0 && !at_cap(world) {
        let composition = current_wave.enemy_composition;
        let enemy_id = composition[(world.rng.rand() * composition.len() as f64).floor() as usize];
        let cost = threat_cost(enemy_id.0);

        if state.budget_accumulator < cost {
            // Too dear: the first of the composition that can be afforded.
            let Some(cheap) = composition.iter().find(|id| threat_cost(id.0) <= state.budget_accumulator) else {
                break;
            };
            state.budget_accumulator -= threat_cost(cheap.0);
            spawn_group(world, cheap.0, &mut events.spawned);
            continue;
        }

        state.budget_accumulator -= cost;
        spawn_group(world, enemy_id.0, &mut events.spawned);
    }

    state.budget_accumulator = state.budget_accumulator.min(50.0);

    // Horde surges: beside the budget, within the cap
    while let Some(surge) = WAVES.horde_surges.0.get(state.next_surge_index) {
        if time_seconds < surge.time {
            break;
        }

        for (enemy_id, count) in &surge.composition {
            let mut i = 0.0;
            while i < *count {
                if at_cap(world) {
                    break;
                }
                let (x, y) =
                    get_random_spawn_position(world, WAVES.horde_surge_min_radius, WAVES.horde_surge_max_radius);
                spawn_into(world, enemy_id.0, x, y, &mut events.spawned);
                i += 1.0;
            }
        }

        state.next_surge_index += 1;
    }

    despawn_excess(world);

    events
}

/// Pushes onto `world.enemies`; returns a copy of what was pushed. `hp_multiplier` defaults to 1.
pub fn spawn_enemy_at(world: &mut GameWorld, def_id: &str, x: f64, y: f64, hp_multiplier: f64) -> Option<EnemyEntity> {
    if at_cap(world) {
        return None;
    }
    let enemy = spawn_enemy(world, def_id, x, y, hp_multiplier)?;
    world.enemies.push(enemy.clone());
    Some(enemy)
}

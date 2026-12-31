//! `engine/sim-step.ts`: the fixed step, in its phases. A change here is a change there.

use kit::data::Text;

use super::animation::{update_enemy_animation, update_player_animation, update_summon_animation};
use super::boss_system::{enforce_boss_dps_cap, seal_arena_for_boss, snapshot_boss_hp, spawn_boss, update_boss};
use super::catalyst_system::{create_catalyst_runtime_states, on_catalyst_attack, update_catalysts};
use super::collisions::{CollisionOptions, circle_vs_prop_aabb, handle_collisions};
use super::enemy_system::update_enemy_ai;
use super::particle_system::{spawn_death_burst, update_particles};
use super::pickup_system::{spawn_boss_drops, spawn_pickup, update_pickups};
use super::player_system::{
    compute_effective_stats, get_berserker_bonuses, get_knight_speed_bonus, process_sanguine_feast,
    update_class_abilities, update_player,
};
use super::sim_runtime::{CORPSE_DURATION, GameLoopCallbacks, MAX_PARTICLES, MAX_PROJECTILES, SimRuntime};
use super::store::PlayerStats;
use super::tile_generator::TileGenerator;
use super::types::GameWorld;
use super::wave_director::{spawn_enemy_at, update_wave_director};
use super::weapon_system::{fire_weapons, update_boomerangs};

pub fn recompute_stats(world: &GameWorld, rt: &SimRuntime) -> PlayerStats {
    // The level lives in the run store: the sim computes at level 1.
    let mut stats = compute_effective_stats(world.class_id, 1.0, &world.weapons, &world.passives, &rt.meta_bonuses);
    if &*world.class_id == "berserker" {
        let (might, attack_speed) = get_berserker_bonuses(world.player.hp, world.player.max_hp);
        stats.might += might;
        stats.attack_speed *= 1.0 + attack_speed;
    }
    if &*world.class_id == "knight" {
        stats.move_speed *= get_knight_speed_bonus(&rt.ability_state);
    }
    stats
}

/// Re-makes the catalyst states and the stats when the inventory changed.
pub fn refresh_inventory_stats(world: &mut GameWorld, rt: &mut SimRuntime) {
    let needs = rt.effective_stats.is_none()
        || world.weapons.len() != rt.last_stats_weapon_count
        || world.passives.len() != rt.last_stats_passive_count;

    if world.catalysts.len() != rt.last_stats_catalyst_count {
        rt.catalyst_states = create_catalyst_runtime_states(&world.catalysts);
        rt.last_stats_catalyst_count = world.catalysts.len();
    }

    if needs {
        let stats = recompute_stats(world, rt);
        rt.effective_stats = Some(stats);
        rt.last_stats_weapon_count = world.weapons.len();
        rt.last_stats_passive_count = world.passives.len();

        let old = world.player.max_hp;
        world.player.max_hp = stats.max_hp;
        if stats.max_hp > old {
            world.player.hp += stats.max_hp - old;
        }
    }
}

/// Steps 1, 1b: the weapon-disable timer and the prop hashes.
pub fn step_world_prep(world: &mut GameWorld, rt: &mut SimRuntime, tile_gen: &mut TileGenerator, scaled_dt: f64) {
    if world.weapons_disabled {
        world.weapons_disabled_timer -= scaled_dt;
        if world.weapons_disabled_timer <= 0.0 {
            world.weapons_disabled = false;
            world.weapons_disabled_timer = 0.0;
        }
    }

    let revision = tile_gen.props_revision();
    if rt.prop_hash_source != Some(tile_gen.serial) || rt.prop_hash_revision != revision {
        rt.prop_hash.clear();
        rt.damageable_prop_hash.clear();
        for prop in tile_gen.get_props() {
            rt.prop_hash.insert(prop, prop.x, prop.y, prop.radius);
        }
        for prop in tile_gen.get_damageable_props() {
            rt.damageable_prop_hash.insert(prop, prop.x, prop.y, prop.radius);
        }
        rt.prop_hash_source = Some(tile_gen.serial);
        rt.prop_hash_revision = revision;
    }
}

/// Steps 2-4: movement, prop push-out, class abilities, catalysts, weapons.
pub fn step_player_actions(world: &mut GameWorld, rt: &mut SimRuntime, stats: PlayerStats, scaled_dt: f64) {
    update_player(world, world.class_id, stats, scaled_dt, &mut rt.position_history_accum);

    let near = rt.prop_hash.query(world.player.x, world.player.y, world.player.radius + 20.0);
    for prop in &near {
        if let Some((x, y)) = circle_vs_prop_aabb(world.player.x, world.player.y, world.player.radius, prop) {
            world.player.x += x;
            world.player.y += y;
        }
    }

    update_class_abilities(world, world.class_id, stats, 1.0, scaled_dt, &mut rt.ability_state);
    update_catalysts(world, stats, &mut rt.catalyst_states, scaled_dt);

    let before: Vec<f64> = world.weapons.iter().map(|w| w.cooldown_timer).collect();
    fire_weapons(world, stats, scaled_dt);
    for (i, before) in before.into_iter().enumerate() {
        let Some(weapon) = world.weapons.get(i) else { continue };
        if before <= scaled_dt && weapon.cooldown_timer > before {
            let id = weapon.weapon_id;
            on_catalyst_attack(&mut rt.catalyst_states, world, stats, id);
        }
    }
    update_boomerangs(world, scaled_dt);
}

/// Steps 5-6c: enemy AI, prop push-back, the boss warning and the boss.
pub fn step_enemies_and_boss(
    world: &mut GameWorld,
    rt: &mut SimRuntime,
    callbacks: &mut dyn GameLoopCallbacks,
    scaled_dt: f64,
) {
    let mut events = update_enemy_ai(world, &rt.prop_hash, &mut rt.nav, scaled_dt);
    if !events.enemy_projectiles.is_empty() && world.projectiles.len() < MAX_PROJECTILES {
        world.projectiles.append(&mut events.enemy_projectiles);
    }
    if !events.split_spawns.is_empty() {
        let ids: Vec<Text> = events.split_spawns.iter().map(|e| e.def_id).collect();
        world.enemies.append(&mut events.split_spawns);
        callbacks.on_enemy_spawns(world, &ids);
    }
    if let Some(duration) = events.weapons_disabled {
        world.weapons_disabled = true;
        world.weapons_disabled_timer = duration;
        callbacks.on_weapon_disable(world, duration);
    }

    for enemy in &mut world.enemies {
        if enemy.intangible || enemy.can_fly || enemy.is_dead {
            continue;
        }
        for prop in &rt.prop_hash.query(enemy.x, enemy.y, enemy.radius + 20.0) {
            if let Some((x, y)) = circle_vs_prop_aabb(enemy.x, enemy.y, enemy.radius, prop) {
                enemy.x += x;
                enemy.y += y;
            }
        }
    }

    if let Some(warning) = &mut world.boss_warning {
        warning.timer -= scaled_dt;
        if warning.timer <= 0.0 {
            world.boss_warning = None;
        }
    }

    let mut defeated_state = false;
    if let Some(boss) = &mut rt.boss_state {
        let before = boss.entity(world).map(|e| (e.x, e.y));
        let mut events = update_boss(world, boss, scaled_dt);

        if !events.boss_projectiles.is_empty() && world.projectiles.len() < MAX_PROJECTILES {
            for projectile in &mut events.boss_projectiles {
                projectile.source_def_id = Some(boss.boss_id);
            }
            world.projectiles.append(&mut events.boss_projectiles);
        }

        if !events.boss_spawn_enemies.is_empty() {
            let mut minions = Vec::new();
            for spawn in &events.boss_spawn_enemies {
                if spawn_enemy_at(world, &spawn.def_id, spawn.x, spawn.y, spawn.hp_mul).is_some() {
                    minions.push(spawn.def_id);
                }
            }
            if !minions.is_empty() {
                callbacks.on_enemy_spawns(world, &minions);
            }
        }

        if let Some(shake) = events.screen_shake
            && shake != 0.0
        {
            world.camera.shake_intensity = shake;
            world.camera.shake_duration = 0.3;
        }
        if let Some(duration) = events.weapons_disabled
            && duration != 0.0
        {
            world.weapons_disabled = true;
            world.weapons_disabled_timer = duration;
            callbacks.on_weapon_disable(world, duration);
        }
        if let Some((x, y)) = events.player_pull {
            world.player.x += x * scaled_dt;
            world.player.y += y * scaled_dt;
        }
        if let Some((phase, _)) = events.boss_phase_changed
            && let Some(entity) = boss.entity_mut(world)
        {
            entity.boss_phase = Some(phase);
        }

        if scaled_dt > 0.0
            && let Some((px, py)) = before
            && let Some(entity) = boss.entity_mut(world)
        {
            let vx = (entity.x - px) / scaled_dt;
            let vy = (entity.y - py) / scaled_dt;
            if vx.abs() > 0.1 || vy.abs() > 0.1 {
                entity.last_move_vx = vx;
                entity.last_move_vy = vy;
            }
        }

        if let Some(id) = events.boss_defeated {
            callbacks.on_kill(world, id);
            callbacks.on_boss_kill(world, id);
            world.boss_active = false;
            if let Some((x, y)) = boss.entity(world).map(|e| (e.x, e.y)) {
                spawn_boss_drops(world, x, y, 15.0, 30.0);
                spawn_death_burst(world, x, y, "#ff4444", 8);
            }
            if let Some(entity) = boss.entity_mut(world) {
                entity.is_dead = true;
                entity.corpse_timer = CORPSE_DURATION * 2.0;
            }
            defeated_state = true;
        }
    }
    if defeated_state {
        rt.boss_state = None;
    }

    // The boss's HP before the collisions, for the cap on damage.
    if let Some(boss) = &mut rt.boss_state {
        snapshot_boss_hp(boss, world);
    }
}

/// Steps 7, 7b: collisions and deaths. The damage dealt.
pub fn step_collisions(
    world: &mut GameWorld,
    rt: &mut SimRuntime,
    stats: PlayerStats,
    callbacks: &mut dyn GameLoopCallbacks,
    tile_gen: &mut TileGenerator,
    scaled_dt: f64,
) -> f64 {
    let dealt = handle_collisions(
        world,
        stats,
        scaled_dt,
        &mut rt.ability_state,
        callbacks,
        tile_gen,
        &rt.prop_hash,
        &rt.damageable_prop_hash,
        &mut rt.catalyst_states,
        &CollisionOptions::default(),
    );
    if let Some(boss) = &mut rt.boss_state {
        enforce_boss_dps_cap(boss, world, scaled_dt);
    }
    dealt
}

/// Steps 8-9: lifesteal and pickups.
pub fn step_player_post(
    world: &mut GameWorld,
    rt: &mut SimRuntime,
    stats: PlayerStats,
    callbacks: &mut dyn GameLoopCallbacks,
    scaled_dt: f64,
    damage_dealt: f64,
) {
    let state = &mut rt.ability_state;
    if &*world.class_id == "hemomancer" && damage_dealt > 0.0 {
        process_sanguine_feast(state, damage_dealt, world.player.hp, world.player.max_hp);
    }
    if let Some(accum) = state.lifesteal_accum
        && accum > 0.0
    {
        let heal = accum.min(8.0 * scaled_dt);
        world.player.hp = world.player.max_hp.min(world.player.hp + heal);
        state.lifesteal_accum = Some(accum - heal);
    }
    if let Some(accum) = state.blood_nova_kill_heal_accum
        && accum > 0.0
    {
        world.player.hp = world.player.max_hp.min(world.player.hp + accum);
        state.blood_nova_kill_heal_accum = Some(0.0);
    }

    let events = update_pickups(world, &mut rt.pickup_merge_timer, stats, scaled_dt);
    if events.xp_gained > 0.0 {
        callbacks.on_xp_gain(world, events.xp_gained);
    }
    if events.coins_gained > 0.0 {
        callbacks.on_coin_gain(world, events.coins_gained);
    }
    if events.healed > 0.0 {
        callbacks.on_player_heal(world, events.healed);
    }
}

/// Steps 10-12: particles, the wave director (which spawns bosses), animations. `wave_delta` is `scaled_dt` in
/// single-player.
pub fn step_world_post(
    world: &mut GameWorld,
    rt: &mut SimRuntime,
    callbacks: &mut dyn GameLoopCallbacks,
    scaled_dt: f64,
    animate_player: bool,
    wave_delta: f64,
) {
    update_particles(&mut world.particles, scaled_dt);
    if world.particles.len() > MAX_PARTICLES {
        let over = world.particles.len() - MAX_PARTICLES;
        world.particles.drain(..over);
    }

    let events = update_wave_director(world, &mut rt.wave_state, wave_delta);
    if let Some(id) = events.boss_spawn {
        callbacks.on_boss_spawn(world, id);
        world.boss_active = true;
        world.boss_warning = Some(super::types::BossWarning { boss_id: id, timer: 3.0 });
        if let Some((state, entity)) = spawn_boss(world, &id) {
            seal_arena_for_boss(world);
            rt.boss_state = Some(state);
            world.enemies.push(entity);
        }
    }
    if !events.spawned.is_empty() {
        callbacks.on_enemy_spawns(world, &events.spawned);
    }
    if events.victory {
        callbacks.on_victory(world);
    }

    if animate_player {
        update_player_animation(world, scaled_dt);
    }
    for enemy in &mut world.enemies {
        if !enemy.is_dead {
            update_enemy_animation(enemy, scaled_dt);
        }
    }
    for summon in &mut world.summons {
        let (mut vx, mut vy) = (0.0, 0.0);
        let mut nearest = f64::INFINITY;
        for enemy in &world.enemies {
            if enemy.is_dead {
                continue;
            }
            let dx = enemy.x - summon.x;
            let dy = enemy.y - summon.y;
            let d = dx * dx + dy * dy;
            if d < nearest {
                nearest = d;
                vx = dx;
                vy = dy;
            }
        }
        update_summon_animation(summon, vx, vy, scaled_dt);
    }
}

/// One fixed step of the single-player world. `refresh_inventory_stats` comes first.
pub fn step_simulation(
    world: &mut GameWorld,
    rt: &mut SimRuntime,
    tile_gen: &mut TileGenerator,
    callbacks: &mut dyn GameLoopCallbacks,
    fixed_dt: f64,
) {
    // Berserker stats change with HP.
    if &*world.class_id == "berserker" {
        rt.effective_stats = Some(recompute_stats(world, rt));
    }
    let stats = match rt.effective_stats {
        Some(stats) => stats,
        None => recompute_stats(world, rt),
    };
    let scaled_dt = fixed_dt * world.time_scale;
    world.time += scaled_dt;

    step_world_prep(world, rt, tile_gen, scaled_dt);
    step_player_actions(world, rt, stats, scaled_dt);
    step_enemies_and_boss(world, rt, callbacks, scaled_dt);
    let dealt = step_collisions(world, rt, stats, callbacks, tile_gen, scaled_dt);
    step_player_post(world, rt, stats, callbacks, scaled_dt, dealt);
    step_world_post(world, rt, callbacks, scaled_dt, true, scaled_dt);
}

/// Spawns the structure pickups the tile generator queued.
pub fn drain_tile_pickups(world: &mut GameWorld, tile_gen: &mut TileGenerator) {
    for p in tile_gen.drain_pending_pickups() {
        spawn_pickup(world, p.x, p.y, p.kind, p.value);
    }
}

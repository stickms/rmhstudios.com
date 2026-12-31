//! `engine/weapon-system.ts`. The `WeakMap` of swing counts is `WeaponState::swing_count`.

use std::borrow::Cow;
use std::f64::consts::PI;

use kit::data::Text;

use super::data::{self, WeaponType};
use super::dmath::{datan2, dcos, dpow, dsin};
use super::status_effects::{apply_freeze, apply_poison, apply_slow, apply_stun};
use super::store::PlayerStats;
use super::types::{
    AuraEffect, EnemyEntity, GameWorld, IdSet, MeleeHitbox, ParticleEntity, ProjectileEntity, WeaponState,
};

/// What the base and the evolved definitions share.
#[derive(Clone, Copy)]
struct Def {
    kind: WeaponType,
    base_damage: f64,
    base_cooldown: f64,
    color: Text,
}

fn resolve_weapon_def(ws: &WeaponState) -> Option<Def> {
    if ws.evolved {
        data::evolved_weapon(&ws.weapon_id).map(|d| Def {
            kind: d.kind,
            base_damage: d.base_damage,
            base_cooldown: d.base_cooldown,
            color: d.color,
        })
    } else {
        data::weapon(&ws.weapon_id).map(|d| Def {
            kind: d.kind,
            base_damage: d.base_damage,
            base_cooldown: d.base_cooldown,
            color: d.color,
        })
    }
}

/// +10% per level.
fn level_damage(base_damage: f64, level: f64, might: f64) -> f64 {
    base_damage * dpow(1.10, level - 1.0) * might
}

fn effective_cooldown(base_cooldown: f64, stats: PlayerStats) -> f64 {
    base_cooldown * stats.cdr / stats.attack_speed
}

/// Levels 2 and 5 each give one.
fn level_bonus_count(level: f64) -> f64 {
    let mut bonus = 0.0;
    if level >= 2.0 {
        bonus += 1.0;
    }
    if level >= 5.0 {
        bonus += 1.0;
    }
    bonus
}

fn dist(x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    let dx = x2 - x1;
    let dy = y2 - y1;
    (dx * dx + dy * dy).sqrt()
}

/// An index into `enemies`.
fn find_nearest_enemy(enemies: &[EnemyEntity], x: f64, y: f64, max_range: f64) -> Option<usize> {
    let mut best = None;
    let mut best_dist = max_range;
    for (i, e) in enemies.iter().enumerate() {
        let d = dist(x, y, e.x, e.y);
        if d < best_dist {
            best_dist = d;
            best = Some(i);
        }
    }
    best
}

fn find_random_enemy_in_range(world: &mut GameWorld, range: f64) -> Option<usize> {
    let (x, y) = (world.player.x, world.player.y);
    let in_range: Vec<usize> =
        world.enemies.iter().enumerate().filter(|(_, e)| dist(x, y, e.x, e.y) <= range).map(|(i, _)| i).collect();
    if in_range.is_empty() {
        return None;
    }
    Some(in_range[(world.rng.rand() * in_range.len() as f64).floor() as usize])
}

/// Indices into `enemies`, nearest first. `count` is truncated, as `slice` does.
fn find_nearest_enemies(
    enemies: &[EnemyEntity],
    x: f64,
    y: f64,
    count: f64,
    max_range: f64,
    exclude: Option<&IdSet>,
) -> Vec<usize> {
    let mut candidates: Vec<(usize, f64)> = enemies
        .iter()
        .enumerate()
        .filter(|(_, e)| {
            if exclude.is_some_and(|set| set.has(e.id)) {
                return false;
            }
            !(max_range != 0.0 && dist(x, y, e.x, e.y) > max_range)
        })
        .map(|(i, e)| (i, dist(x, y, e.x, e.y)))
        .collect();
    candidates.sort_by(|a, b| a.1.partial_cmp(&b.1).unwrap_or(std::cmp::Ordering::Equal));
    candidates.into_iter().take(count as usize).map(|(i, _)| i).collect()
}

/// The place of the enemy in range with the most neighbours within `cluster_radius`.
fn find_densest_cluster(
    enemies: &[EnemyEntity],
    x: f64,
    y: f64,
    search_range: f64,
    cluster_radius: f64,
) -> Option<(f64, f64)> {
    let mut best_x = 0.0;
    let mut best_y = 0.0;
    let mut best_count = 0;

    for enemy in enemies {
        let d = dist(x, y, enemy.x, enemy.y);
        if d > search_range {
            continue;
        }

        let mut count = 0;
        for other in enemies {
            if dist(enemy.x, enemy.y, other.x, other.y) <= cluster_radius {
                count += 1;
            }
        }
        if count > best_count {
            best_count = count;
            best_x = enemy.x;
            best_y = enemy.y;
        }
    }

    (best_count > 0).then_some((best_x, best_y))
}

/// (1, 0) for a zero vector.
fn normalize(x: f64, y: f64) -> (f64, f64) {
    let len = (x * x + y * y).sqrt();
    if len == 0.0 {
        return (1.0, 0.0);
    }
    (x / len, y / len)
}

fn facing_angle(world: &GameWorld) -> f64 {
    datan2(world.player.facing_y, world.player.facing_x)
}

#[allow(clippy::too_many_arguments)]
fn create_projectile(
    world: &mut GameWorld,
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    damage: f64,
    pierce_left: f64,
    lifetime: f64,
    color: Text,
    weapon_id: Text,
) -> ProjectileEntity {
    ProjectileEntity {
        id: world.create_id(),
        x,
        y,
        radius: 6.0,
        vx,
        vy,
        damage,
        pierce_left,
        lifetime,
        is_enemy: false,
        weapon_id: Some(weapon_id),
        color: Cow::Borrowed(color.0),
        ..Default::default()
    }
}

/// A damaging patch on the ground, pushed to `world.projectiles`.
#[allow(clippy::too_many_arguments)]
fn push_pool(
    world: &mut GameWorld,
    (x, y): (f64, f64),
    (vx, vy): (f64, f64),
    radius: f64,
    lifetime: f64,
    weapon_id: Text,
    color: &'static str,
    damage_per_tick: f64,
    tick_interval: f64,
    slow_pct: Option<f64>,
) {
    let pool = ProjectileEntity {
        id: world.create_id(),
        x,
        y,
        radius,
        vx,
        vy,
        damage: 0.0,
        pierce_left: 999.0,
        lifetime,
        is_enemy: false,
        weapon_id: Some(weapon_id),
        color: Cow::Borrowed(color),
        is_pool: true,
        pool_damage_per_tick: Some(damage_per_tick),
        pool_tick_interval: Some(tick_interval),
        pool_timer: Some(0.0),
        pool_radius: Some(radius),
        pool_slow_pct: slow_pct,
        ..Default::default()
    };
    world.projectiles.push(pool);
}

// ---- 1. Broad Sword / Radiant Claymore (melee_sweep) ------------------------

fn fire_melee_sweep(world: &mut GameWorld, ws: &mut WeaponState, def: Def, stats: PlayerStats) {
    let damage = level_damage(def.base_damage, ws.level, stats.might);

    let mut base_radius = 95.0;
    if !ws.evolved && ws.level >= 5.0 {
        base_radius = 100.0;
    }
    let radius = base_radius * stats.area;

    let angle = facing_angle(world);

    let mut arc_deg = 110.0;
    if ws.evolved {
        arc_deg = 150.0;
    } else if ws.level >= 5.0 {
        arc_deg = 120.0;
    }
    let arc = (arc_deg * PI) / 180.0;

    let mut block_dr = 0.25;
    let mut block_duration = 0.1;
    if ws.evolved {
        block_dr = 0.30;
        block_duration = 0.15;
    } else if ws.level >= 2.0 {
        block_dr = 0.30;
    }

    let hitbox = MeleeHitbox {
        x: world.player.x,
        y: world.player.y,
        radius,
        angle,
        arc,
        damage,
        lifetime: 0.2,
        max_lifetime: 0.2,
        weapon_id: ws.weapon_id,
        block_dr: Some(block_dr),
        block_duration: Some(block_duration),
        ..Default::default()
    };
    world.melee_hitboxes.push(hitbox);

    // Radiant Claymore: every 3rd swing emits a shockwave.
    if ws.evolved {
        ws.swing_count += 1;
        if ws.swing_count >= 3 {
            ws.swing_count = 0;
            let dir = normalize(world.player.facing_x, world.player.facing_y);
            let speed = 300.0 * stats.proj_speed;
            let (x, y) = (world.player.x, world.player.y);
            let mut proj = create_projectile(
                world,
                x,
                y,
                dir.0 * speed,
                dir.1 * speed,
                damage * 0.5,
                999.0,
                1.5,
                def.color,
                ws.weapon_id,
            );
            proj.aoe_radius = Some(130.0 * stats.area);
            world.projectiles.push(proj);
        }
    }
}

// ---- 2. Arcane Bolt / Arcane Barrage (homing) -------------------------------

fn fire_homing(world: &mut GameWorld, ws: &WeaponState, def: Def, stats: PlayerStats) {
    let damage = level_damage(def.base_damage, ws.level, stats.might);
    let speed = 250.0 * stats.proj_speed;
    let lifetime = 3.0 * stats.duration;

    let mut bolt_count;
    if ws.evolved {
        bolt_count = 3.0 + stats.proj_count;
    } else {
        bolt_count = 1.0 + stats.proj_count;
        if ws.level >= 5.0 {
            bolt_count += 1.0;
        }
    }

    let mut splash_radius = 40.0;
    let mut splash_damage_pct = 0.40;
    if ws.level >= 2.0 {
        splash_radius = 50.0;
    }
    if ws.level >= 5.0 {
        splash_damage_pct = 0.55;
    }

    // Nothing below moves an enemy, so the indices stay good.
    let targets = find_nearest_enemies(&world.enemies, world.player.x, world.player.y, bolt_count, 350.0, None);

    let mut i = 0usize;
    while (i as f64) < bolt_count {
        let (vx, vy);
        if let Some(&at) = targets.get(i % targets.len().max(1)) {
            let target = &world.enemies[at];
            let dir = normalize(target.x - world.player.x, target.y - world.player.y);
            vx = dir.0 * speed;
            vy = dir.1 * speed;
        } else {
            let a = world.rng.rand() * PI * 2.0;
            vx = dcos(a) * speed;
            vy = dsin(a) * speed;
        }

        let (x, y) = (world.player.x, world.player.y);
        let mut proj = create_projectile(world, x, y, vx, vy, damage, 1.0, lifetime, def.color, ws.weapon_id);
        proj.homing = true;
        proj.homing_strength = Some(3.85); // 220 degrees a second
        proj.splash_on_kill_radius = Some(splash_radius * stats.area);
        proj.splash_on_kill_damage_pct = Some(splash_damage_pct);
        if ws.evolved {
            proj.aoe_radius = Some(55.0 * stats.area);
        }

        world.projectiles.push(proj);
        i += 1;
    }
}

// ---- 3. Iron Shortbow / Storm Bow (directional) ----------------------------

fn fire_directional(world: &mut GameWorld, ws: &WeaponState, def: Def, stats: PlayerStats) {
    let damage = level_damage(def.base_damage, ws.level, stats.might);
    let speed = 400.0 * stats.proj_speed;
    let base_angle = facing_angle(world);
    let spread_angle = (15.0 * PI) / 180.0;

    let mut pierce;
    if ws.evolved {
        pierce = 5.0;
    } else {
        pierce = 2.0 + stats.pierce;
        if ws.level >= 2.0 {
            pierce += 1.0;
        }
    }

    let mut arrow_count = 1.0 + stats.proj_count;
    if !ws.evolved && ws.level >= 5.0 {
        arrow_count += 1.0;
    }
    if ws.evolved {
        arrow_count = (arrow_count * 1.5_f64).ceil();
    }

    let mut crit_chance = 0.08;
    let mut crit_multiplier = 1.5;
    if !ws.evolved && ws.level >= 5.0 {
        crit_chance = 0.10;
    }
    if ws.evolved {
        crit_chance = 0.13;
        crit_multiplier = 1.75;
    }
    crit_chance *= stats.luck;

    let mut i = 0.0;
    while i < arrow_count {
        let angle = if arrow_count == 1.0 {
            base_angle
        } else {
            let offset = (i - (arrow_count - 1.0) / 2.0) * spread_angle;
            base_angle + offset
        };

        let vx = dcos(angle) * speed;
        let vy = dsin(angle) * speed;

        // 450px of range, and a little extra.
        let lifetime = 450.0 / (speed / stats.proj_speed) + 0.5;

        let (x, y) = (world.player.x, world.player.y);
        let mut proj = create_projectile(world, x, y, vx, vy, damage, pierce, lifetime, def.color, ws.weapon_id);
        proj.radius = 5.0;
        proj.crit_chance = Some(crit_chance);
        proj.crit_multiplier = Some(crit_multiplier);
        world.projectiles.push(proj);
        i += 1.0;
    }
}

// ---- 4. Toxic Flask / Plague Bomb (lobbed_aoe) -----------------------------

fn fire_lobbed(world: &mut GameWorld, ws: &WeaponState, def: Def, stats: PlayerStats) {
    let damage = level_damage(def.base_damage, ws.level, stats.might);

    let mut base_pool_radius = 70.0;
    if !ws.evolved && ws.level >= 5.0 {
        base_pool_radius = 85.0;
    }
    let pool_radius = base_pool_radius * stats.area * (if ws.evolved { 1.5 } else { 1.0 });

    let duration = 2.0 * stats.duration;

    let mut pool_slow_pct = 0.20;
    if !ws.evolved && ws.level >= 5.0 {
        pool_slow_pct = 0.25;
    }

    let mut flask_count = 1;
    if !ws.evolved && ws.level >= 2.0 {
        flask_count = 2;
    }
    if ws.evolved {
        flask_count = 1;
    }

    let lob_range = 200.0;

    for f in 0..flask_count {
        // Aim at the densest cluster in range.
        let (target_x, target_y);
        let cluster = find_densest_cluster(&world.enemies, world.player.x, world.player.y, lob_range, pool_radius);
        if let Some((cx, cy)) = cluster {
            target_x = cx + (if f > 0 { (world.rng.rand() - 0.5) * 60.0 } else { 0.0 });
            target_y = cy + (if f > 0 { (world.rng.rand() - 0.5) * 60.0 } else { 0.0 });
        } else {
            let a = world.rng.rand() * PI * 2.0;
            let r = 80.0 + world.rng.rand() * 120.0;
            target_x = world.player.x + dcos(a) * r;
            target_y = world.player.y + dsin(a) * r;
        }

        push_pool(
            world,
            (target_x, target_y),
            (0.0, 0.0),
            pool_radius,
            duration,
            ws.weapon_id,
            def.color.0,
            damage,
            0.5,
            Some(pool_slow_pct),
        );
    }
}

// ---- 5. War Axe / Cataclysm Axe (circular_cleave) -------------------------

fn fire_circular_cleave(world: &mut GameWorld, ws: &WeaponState, def: Def, stats: PlayerStats) {
    let damage = level_damage(def.base_damage, ws.level, stats.might);

    // The evolved axe has the same level steps.
    let mut base_radius = 70.0;
    if ws.level >= 2.0 {
        base_radius = 80.0;
    }
    if ws.level >= 5.0 {
        base_radius = 90.0;
    }
    let radius = base_radius * stats.area;

    let hitbox = MeleeHitbox {
        x: world.player.x,
        y: world.player.y,
        radius,
        angle: 0.0,
        arc: PI * 2.0,
        damage,
        lifetime: 0.25,
        max_lifetime: 0.25,
        weapon_id: ws.weapon_id,
        max_targets: Some(6.0),
        ..Default::default()
    };
    world.melee_hitboxes.push(hitbox);

    if ws.evolved {
        // Pull enemies inward.
        let (px, py) = (world.player.x, world.player.y);
        for enemy in &mut world.enemies {
            let d = dist(px, py, enemy.x, enemy.y);
            if d <= radius && d > 0.0 {
                let pull = f64::min(20.0, d);
                let dir = normalize(px - enemy.x, py - enemy.y);
                enemy.x += dir.0 * pull;
                enemy.y += dir.1 * pull;
            }
        }

        // Fire trail at the player.
        let trail_damage = 3.0;
        push_pool(
            world,
            (px, py),
            (0.0, 0.0),
            25.0 * stats.area,
            1.5,
            ws.weapon_id,
            "#EF4444",
            trail_damage * stats.might,
            0.5,
            None,
        );
    }
}

// ---- 6. Soul Siphon / Death Ray (beam) -------------------------------------

fn update_beam(world: &mut GameWorld, ws: &WeaponState, def: Def, stats: PlayerStats, delta: f64) {
    let tick_rate = 5.0;
    let dps = level_damage(def.base_damage, ws.level, stats.might) * tick_rate;
    let damage_this_frame = dps * delta;
    let base_range = if ws.evolved { 200.0 } else { 100.0 };
    let range = base_range * stats.area;

    let Some(at) = find_nearest_enemy(&world.enemies, world.player.x, world.player.y, range) else {
        return;
    };

    let target = &mut world.enemies[at];
    target.hp -= damage_this_frame;
    target.flash_timer = f64::max(target.flash_timer, 0.05);
    apply_slow(&mut target.status_effects, 0.15, delta + 0.1, None);

    // Death Ray: chain to 2 more, and lifesteal.
    if ws.evolved {
        let target = &world.enemies[at];
        let exclude = IdSet(vec![target.id]);
        let chain_targets = find_nearest_enemies(&world.enemies, target.x, target.y, 2.0, range, Some(&exclude));

        let mut total_damage_dealt = damage_this_frame;

        for i in chain_targets {
            let chain = &mut world.enemies[i];
            let chain_damage = damage_this_frame * 0.7;
            chain.hp -= chain_damage;
            chain.flash_timer = f64::max(chain.flash_timer, 0.05);
            total_damage_dealt += chain_damage;
            apply_slow(&mut chain.status_effects, 0.15, delta + 0.1, None);
        }

        let heal = total_damage_dealt * 0.10;
        world.player.hp = f64::min(world.player.max_hp, world.player.hp + heal);
    }
}

// ---- 7. Temporal Shard / Eternity Loop (boomerang) -------------------------

fn fire_boomerang(world: &mut GameWorld, ws: &WeaponState, def: Def, stats: PlayerStats) {
    let damage = level_damage(def.base_damage, ws.level, stats.might);
    let speed = 200.0 * stats.proj_speed;
    let count = if ws.evolved { 3.0 + stats.proj_count } else { 1.0 + stats.proj_count };

    let slow_pct = 0.10;
    let mut slow_duration = 1.5;
    if !ws.evolved && ws.level >= 5.0 {
        slow_duration = 2.0;
    }

    let mut return_bonus = 0.25;
    if !ws.evolved && ws.level >= 5.0 {
        return_bonus = 0.40;
    }

    let mut i = 0.0;
    while i < count {
        let angle = if count == 1.0 { facing_angle(world) } else { (PI * 2.0 * i) / count };

        let vx = dcos(angle) * speed;
        let vy = dsin(angle) * speed;

        let (x, y) = (world.player.x, world.player.y);
        let mut proj =
            create_projectile(world, x, y, vx, vy, damage, 999.0, 4.0 * stats.duration, def.color, ws.weapon_id);
        proj.returning = false;
        proj.origin_x = Some(world.player.x);
        proj.origin_y = Some(world.player.y);
        proj.slow_on_hit_pct = Some(slow_pct);
        proj.slow_on_hit_duration = Some(slow_duration);
        proj.return_damage_bonus = Some(return_bonus);
        world.projectiles.push(proj);
        i += 1.0;
    }
}

// ---- 8. Crimson Whip / Sanguine Scourge (lash) ----------------------------

fn fire_lash(world: &mut GameWorld, ws: &WeaponState, def: Def, stats: PlayerStats) {
    let damage = level_damage(def.base_damage, ws.level, stats.might);
    let range = 140.0 * stats.area;

    // Width as an arc.
    let base_width = if ws.evolved { 60.0 } else { 55.0 };
    let arc = 2.0 * datan2(base_width / 2.0, range);

    let lash = |world: &GameWorld, angle: f64| MeleeHitbox {
        x: world.player.x,
        y: world.player.y,
        radius: range,
        angle,
        arc,
        damage,
        lifetime: 0.15,
        max_lifetime: 0.15,
        weapon_id: ws.weapon_id,
        ..Default::default()
    };

    if ws.evolved {
        for dir in [0.0, PI / 2.0, PI, (3.0 * PI) / 2.0] {
            let hitbox = lash(world, dir);
            world.melee_hitboxes.push(hitbox);
        }
    } else {
        let hitbox = lash(world, facing_angle(world));
        world.melee_hitboxes.push(hitbox);
    }
}

/// 0 for a weapon that is not a whip.
pub fn get_whip_lifesteal(weapon_id: &str) -> f64 {
    match weapon_id {
        "sanguine_scourge" => 0.03,
        "crimson_whip" => 0.02,
        _ => 0.0,
    }
}

// ---- 9. Holy Water / Divine Deluge (ground_aoe) ----------------------------

fn fire_ground_aoe(world: &mut GameWorld, ws: &WeaponState, def: Def, stats: PlayerStats) {
    let damage = level_damage(def.base_damage, ws.level, stats.might);
    let pool_radius = 60.0 * stats.area;
    let duration = 2.5 * stats.duration + level_bonus_count(ws.level) * 0.5;

    let pool_count = if ws.evolved { 4 } else { 1 };

    for i in 0..pool_count {
        let (px, py);
        if ws.evolved && i > 0 {
            if let Some(at) = find_random_enemy_in_range(world, 400.0) {
                px = world.enemies[at].x;
                py = world.enemies[at].y;
            } else {
                let a = world.rng.rand() * PI * 2.0;
                let r = 80.0 + world.rng.rand() * 200.0;
                px = world.player.x + dcos(a) * r;
                py = world.player.y + dsin(a) * r;
            }
        } else {
            px = world.player.x;
            py = world.player.y;
        }

        push_pool(world, (px, py), (0.0, 0.0), pool_radius, duration, ws.weapon_id, def.color.0, damage, 0.5, None);
    }
}

// ---- 10. Throwing Daggers / Knife Storm (multi_projectile) -----------------

fn fire_multi_projectile(world: &mut GameWorld, ws: &WeaponState, def: Def, stats: PlayerStats) {
    let damage = level_damage(def.base_damage, ws.level, stats.might);
    let speed = 350.0 * stats.proj_speed;
    let spread_angle = (30.0 * PI) / 180.0;

    let dagger_count = 3.0 + level_bonus_count(ws.level) + stats.proj_count;
    let base_angle = facing_angle(world);

    let pierce = if ws.evolved { 1.0 } else { 1.0 + stats.pierce };

    let mut i = 0.0;
    while i < dagger_count {
        // Knife Storm bursts all round; the base spreads at random about the facing.
        let angle = if ws.evolved {
            (PI * 2.0 * i) / dagger_count
        } else {
            let offset = (world.rng.rand() - 0.5) * 2.0 * spread_angle;
            base_angle + offset
        };
        let vx = dcos(angle) * speed;
        let vy = dsin(angle) * speed;

        let (x, y) = (world.player.x, world.player.y);
        let mut proj = create_projectile(world, x, y, vx, vy, damage, pierce, 1.5, def.color, ws.weapon_id);
        proj.radius = 4.0;
        world.projectiles.push(proj);
        i += 1.0;
    }
}

// ---- 11. Lightning Ring / Thunderstorm (auto_strike) -----------------------

fn push_strike(world: &mut GameWorld, at: usize, life: f64, color: Text, radius: f64) {
    let id = world.create_id();
    let (x, y) = (world.enemies[at].x, world.enemies[at].y);
    world.particles.push(ParticleEntity {
        id,
        x,
        y,
        life,
        max_life: life,
        color: Cow::Borrowed(color.0),
        radius,
        ..Default::default()
    });
}

fn fire_auto_strike(world: &mut GameWorld, ws: &WeaponState, def: Def, stats: PlayerStats) {
    let damage = level_damage(def.base_damage, ws.level, stats.might);
    let range = 400.0 * stats.area;
    let bolt_count = if ws.evolved { 3 } else { 1 };

    let mut hit_targets = IdSet::default();

    for _ in 0..bolt_count {
        let Some(at) = find_random_enemy_in_range(world, range) else {
            continue;
        };

        let target = &mut world.enemies[at];
        target.hp -= damage;
        target.flash_timer = f64::max(target.flash_timer, 0.1);
        hit_targets.add(target.id);

        push_strike(world, at, 0.3, def.color, 20.0 * stats.area);

        // Thunderstorm: stun, and chain to 2 nearby.
        if ws.evolved {
            apply_stun(&mut world.enemies[at].status_effects, 0.5, None);

            let (x, y) = (world.enemies[at].x, world.enemies[at].y);
            let chain_targets = find_nearest_enemies(&world.enemies, x, y, 2.0, 200.0, Some(&hit_targets));

            for i in chain_targets {
                let chain = &mut world.enemies[i];
                chain.hp -= damage * 0.7;
                chain.flash_timer = f64::max(chain.flash_timer, 0.1);
                apply_stun(&mut chain.status_effects, 0.5, None);
                hit_targets.add(chain.id);

                push_strike(world, i, 0.2, def.color, 14.0 * stats.area);
            }
        }
    }
}

// ---- 12. Garlic / Soul Eater (aura) ----------------------------------------

fn update_aura(world: &mut GameWorld, ws: &WeaponState, def: Def, stats: PlayerStats) {
    let damage = level_damage(def.base_damage, ws.level, stats.might);

    let mut base_radius;
    if ws.evolved {
        base_radius = 100.0;
    } else {
        base_radius = 60.0;
        if ws.level >= 5.0 {
            base_radius = 75.0;
        }
    }
    let radius = base_radius * stats.area;

    let tick_interval = 1.0;
    let max_targets = if ws.evolved { 15.0 } else { 10.0 };
    let knockback = if ws.evolved { 10.0 } else { 8.0 };
    // Half damage outside this.
    let inner_radius = if ws.evolved { radius * 0.5 } else { 30.0 * stats.area };

    let at = match world.auras.iter().position(|a| a.weapon_id == ws.weapon_id) {
        Some(at) => at,
        None => {
            world.auras.push(AuraEffect { weapon_id: ws.weapon_id, ..Default::default() });
            world.auras.len() - 1
        }
    };

    let (x, y) = (world.player.x, world.player.y);
    let aura = &mut world.auras[at];
    aura.x = x;
    aura.y = y;
    aura.radius = radius;
    aura.damage_per_tick = damage;
    aura.tick_interval = tick_interval;
    aura.max_targets = Some(max_targets);
    aura.knockback = Some(knockback);
    aura.inner_radius = Some(inner_radius);
}

// ---- 13. Runic Orbs / Celestial Guard (orbital) ----------------------------

fn update_orbitals(world: &mut GameWorld, ws: &mut WeaponState, def: Def, stats: PlayerStats, delta: f64) {
    let damage = level_damage(def.base_damage, ws.level, stats.might);
    let orbit_radius = 80.0 * stats.area;

    let orb_count = if ws.evolved { 5.0 } else { 2.0 + level_bonus_count(ws.level) };

    let base_orbit_speed = 2.0;
    let orbit_speed = if ws.evolved { base_orbit_speed * 2.0 } else { base_orbit_speed };
    let mut orbit_angle = ws.orbit_angle.unwrap_or(0.0) + orbit_speed * delta;
    if orbit_angle >= PI * 2.0 {
        orbit_angle -= PI * 2.0;
    }
    ws.orbit_angle = Some(orbit_angle);

    let weapon_id = ws.weapon_id;
    let is_orb = |p: &ProjectileEntity| p.weapon_id == Some(weapon_id) && !p.is_enemy && !p.is_pool;
    let existing: Vec<usize> =
        world.projectiles.iter().enumerate().filter(|(_, p)| is_orb(p)).map(|(i, _)| i).collect();

    if existing.len() as f64 == orb_count {
        for (i, &at) in existing.iter().enumerate() {
            let angle = orbit_angle + (PI * 2.0 * i as f64) / orb_count;
            let (x, y) = (world.player.x, world.player.y);
            let orb = &mut world.projectiles[at];
            orb.x = x + dcos(angle) * orbit_radius;
            orb.y = y + dsin(angle) * orbit_radius;
            orb.damage = damage;
            orb.lifetime = 999.0;
            orb.hit_enemy_ids.clear();
        }
    } else {
        world.projectiles.retain(|p| !is_orb(p));

        let mut i = 0.0;
        while i < orb_count {
            let angle = orbit_angle + (PI * 2.0 * i) / orb_count;
            let ox = world.player.x + dcos(angle) * orbit_radius;
            let oy = world.player.y + dsin(angle) * orbit_radius;

            let mut orb = create_projectile(world, ox, oy, 0.0, 0.0, damage, 999.0, 999.0, def.color, weapon_id);
            orb.radius = 10.0;
            world.projectiles.push(orb);
            i += 1.0;
        }
    }
}

// ---- 14. Fire Wand / Inferno Staff (direct_shot) ---------------------------

fn fire_direct_shot(world: &mut GameWorld, ws: &WeaponState, def: Def, stats: PlayerStats) {
    let damage = level_damage(def.base_damage, ws.level, stats.might);
    let speed = 200.0 * stats.proj_speed;
    let count = 1.0 + stats.proj_count;

    let mut i = 0.0;
    while i < count {
        let angle = world.rng.rand() * PI * 2.0;
        let vx = dcos(angle) * speed;
        let vy = dsin(angle) * speed;

        let (x, y) = (world.player.x, world.player.y);
        let mut proj = create_projectile(world, x, y, vx, vy, damage, 1.0, 3.0, def.color, ws.weapon_id);
        proj.radius = 8.0;
        if ws.evolved {
            proj.aoe_radius = Some(40.0 * stats.area);
        }

        world.projectiles.push(proj);
        i += 1.0;
    }
}

/// The embers of an Inferno Staff fireball's impact.
pub fn spawn_inferno_embers(world: &mut GameWorld, x: f64, y: f64, stats: PlayerStats, level: f64) {
    let base_damage = 30.0;
    let damage = level_damage(base_damage, level, stats.might) * 0.3;
    let ember_count = 6;

    for i in 0..ember_count {
        let angle = (PI * 2.0 * f64::from(i)) / f64::from(ember_count);
        let speed = 120.0 * stats.proj_speed;

        push_pool(
            world,
            (x + dcos(angle) * 20.0, y + dsin(angle) * 20.0),
            (dcos(angle) * speed, dsin(angle) * speed),
            20.0 * stats.area,
            1.5 * stats.duration,
            Text("inferno_staff"),
            "#FB923C",
            damage,
            0.3,
            None,
        );
    }
}

/// Cooldowns, firing, the War Axe's windup, and the weapons that work every frame (beam, aura, orbital).
pub fn fire_weapons(world: &mut GameWorld, stats: PlayerStats, delta: f64) {
    if world.weapons_disabled {
        return;
    }

    if let Some(timer) = world.player.block_timer.filter(|t| *t > 0.0) {
        let mut timer = timer - delta;
        if timer <= 0.0 {
            timer = 0.0;
            world.player.block_dr = Some(0.0);
        }
        world.player.block_timer = Some(timer);
    }

    if let Some(timer) = world.player.windup_slow_timer.filter(|t| *t > 0.0) {
        let mut timer = timer - delta;
        if timer <= 0.0 {
            timer = 0.0;
        }
        world.player.windup_slow_timer = Some(timer);
    }

    // No behaviour reads or changes `world.weapons`, so each works on a copy that is put back.
    for i in 0..world.weapons.len() {
        let mut ws = world.weapons[i].clone();
        fire_weapon(world, &mut ws, stats, delta);
        world.weapons[i] = ws;
    }
}

fn fire_weapon(world: &mut GameWorld, ws: &mut WeaponState, stats: PlayerStats, delta: f64) {
    let Some(def) = resolve_weapon_def(ws) else {
        return;
    };

    match def.kind {
        WeaponType::Beam => return update_beam(world, ws, def, stats, delta),
        WeaponType::Aura => return update_aura(world, ws, def, stats),
        WeaponType::Orbital => return update_orbitals(world, ws, def, stats, delta),
        _ => {}
    }

    if def.kind == WeaponType::CircularCleave
        && let Some(timer) = ws.windup_timer.filter(|t| *t > 0.0)
    {
        let timer = timer - delta;
        ws.windup_timer = Some(timer);
        if timer <= 0.0 {
            ws.windup_timer = Some(0.0);
            fire_circular_cleave(world, ws, def, stats);
        }
        return;
    }

    ws.cooldown_timer -= delta;
    if ws.cooldown_timer > 0.0 {
        return;
    }
    ws.cooldown_timer = effective_cooldown(def.base_cooldown, stats);

    // The War Axe winds up first, and slows its holder while it does.
    if def.kind == WeaponType::CircularCleave {
        let mut windup = 0.25;
        if ws.evolved || ws.level >= 5.0 {
            windup = 0.20;
        }
        ws.windup_timer = Some(windup);
        world.player.windup_slow_timer = Some(windup);
        return;
    }

    match def.kind {
        WeaponType::MeleeSweep => fire_melee_sweep(world, ws, def, stats),
        WeaponType::Homing => fire_homing(world, ws, def, stats),
        WeaponType::Directional => fire_directional(world, ws, def, stats),
        WeaponType::LobbedAoe => fire_lobbed(world, ws, def, stats),
        WeaponType::Boomerang => fire_boomerang(world, ws, def, stats),
        WeaponType::Lash => fire_lash(world, ws, def, stats),
        WeaponType::GroundAoe => fire_ground_aoe(world, ws, def, stats),
        WeaponType::MultiProjectile => fire_multi_projectile(world, ws, def, stats),
        WeaponType::AutoStrike => fire_auto_strike(world, ws, def, stats),
        WeaponType::DirectShot => fire_direct_shot(world, ws, def, stats),
        WeaponType::CircularCleave | WeaponType::Beam | WeaponType::Aura | WeaponType::Orbital => {}
    }
}

/// The turn home of a boomerang, past 280px: faster to hit on the way back, and gone when it arrives.
pub fn update_boomerangs(world: &mut GameWorld, _delta: f64) {
    let (px, py) = (world.player.x, world.player.y);
    for i in (0..world.projectiles.len()).rev() {
        let p = &mut world.projectiles[i];
        let (Some(origin_x), Some(origin_y)) = (p.origin_x, p.origin_y) else {
            continue;
        };
        if p.is_enemy {
            continue;
        }

        let from_origin = dist(p.x, p.y, origin_x, origin_y);

        if !p.returning && from_origin >= 280.0 {
            p.returning = true;
            if let Some(bonus) = p.return_damage_bonus.filter(|b| *b != 0.0 && !b.is_nan()) {
                p.damage *= 1.0 + bonus;
            }
            // The way back may hit them again.
            p.hit_enemy_ids.clear();
        }

        if p.returning {
            let dir = normalize(px - p.x, py - p.y);
            let speed = (p.vx * p.vx + p.vy * p.vy).sqrt();
            p.vx = dir.0 * speed;
            p.vy = dir.1 * speed;

            if dist(p.x, p.y, px, py) < 20.0 {
                world.projectiles.remove(i);
            }
        }
    }
}

pub fn apply_eternity_loop_freeze(enemy: &mut EnemyEntity, weapon_id: &str) {
    if weapon_id == "eternity_loop" {
        apply_freeze(&mut enemy.status_effects, 0.3, None);
    }
}

/// Poison carried out of a Plague Bomb pool.
pub fn apply_plague_bomb_poison(enemy: &mut EnemyEntity, weapon_id: &str, damage: f64) {
    if weapon_id == "plague_bomb" {
        apply_poison(&mut enemy.status_effects, damage * 0.5, 6.0, None);
        apply_slow(&mut enemy.status_effects, 0.15, 3.0, None);
    }
}

pub fn get_windup_speed_multiplier(world: &GameWorld) -> f64 {
    if world.player.windup_slow_timer.is_some_and(|t| t > 0.0) { 0.6 } else { 1.0 }
}

/// The multiplier on damage taken: below 1 while blocking.
pub fn get_block_dr(world: &GameWorld) -> f64 {
    match world.player.block_dr {
        Some(dr) if world.player.block_timer.is_some_and(|t| t > 0.0) && dr != 0.0 && !dr.is_nan() => 1.0 - dr,
        _ => 1.0,
    }
}

/// `hitbox` is a copy.
pub fn activate_block(world: &mut GameWorld, hitbox: &MeleeHitbox) {
    let truthy = |v: &f64| *v != 0.0 && !v.is_nan();
    if let (Some(dr), Some(duration)) = (hitbox.block_dr.filter(truthy), hitbox.block_duration.filter(truthy)) {
        world.player.block_timer = Some(duration);
        world.player.block_dr = Some(dr);
    }
}

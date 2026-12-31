//! `engine/collisions.ts`.

use std::f64::consts::PI;

use kit::data::Text;

use super::catalyst_system::{
    CatalystRuntimeState, HitContext, KillContext, on_catalyst_damage_taken, on_catalyst_hit, on_catalyst_kill,
};
use super::dmath::{datan2, dsq, jround};
use super::particle_system::{spawn_damage_number, spawn_death_burst};
use super::pickup_system::{spawn_enemy_drops, spawn_prop_drops};
use super::player_system::{ClassAbilityState, report_blood_nova_kill, try_raise_dead, try_transfer_hunters_mark};
use super::sim_runtime::{CORPSE_DURATION, GameLoopCallbacks};
use super::spatial_hash::SpatialHash;
use super::status_effects::{apply_slow, get_mark_multiplier, has_effect};
use super::store::PlayerStats;
use super::tile_generator::{DestructibleProp, PROP_COLLISION_OFFSET_Y, TileGenerator};
use super::types::{EnemyEntity, GameWorld, StatusType};
use super::weapon_system::{activate_block, get_block_dr, get_whip_lifesteal};

#[derive(Clone, Debug, Default)]
pub struct CollisionOptions {
    pub owner_id: Option<String>,
    /// The TypeScript's default when absent: look before writing `unwrap_or`.
    pub advance_shared: Option<bool>,
    pub step_id: Option<f64>,
    pub skip_deaths: bool,
}

/// The circle against the prop's box, whose centre is `PROP_COLLISION_OFFSET_Y` above it: (push_x, push_y).
pub fn circle_vs_prop_aabb(cx: f64, cy: f64, cr: f64, prop: &DestructibleProp) -> Option<(f64, f64)> {
    let box_cx = prop.x;
    let box_cy = prop.y + PROP_COLLISION_OFFSET_Y;

    let closest_x = (box_cx - prop.half_w).max(cx.min(box_cx + prop.half_w));
    let closest_y = (box_cy - prop.half_h).max(cy.min(box_cy + prop.half_h));

    let dx = cx - closest_x;
    let dy = cy - closest_y;
    let dist_sq = dx * dx + dy * dy;

    if dist_sq >= cr * cr {
        return None;
    }

    let dist = dist_sq.sqrt();
    if dist < 0.01 {
        // The centre is inside the box: push out along the shortest axis
        let overlap_x = prop.half_w + cr - (cx - box_cx).abs();
        let overlap_y = prop.half_h + cr - (cy - box_cy).abs();
        return Some(if overlap_x < overlap_y {
            (if cx >= box_cx { overlap_x } else { -overlap_x }, 0.0)
        } else {
            (0.0, if cy >= box_cy { overlap_y } else { -overlap_y })
        });
    }

    let overlap = cr - dist;
    Some(((dx / dist) * overlap, (dy / dist) * overlap))
}

/// Above this many enemies hit at once, each takes less.
const AOE_DR_THRESHOLD: f64 = 12.0;
fn aoe_diminishing_factor(enemies_hit: usize) -> f64 {
    let hit = enemies_hit as f64;
    if hit <= AOE_DR_THRESHOLD { 1.0 } else { AOE_DR_THRESHOLD / hit }
}

/// The number where script takes it for true.
fn truthy(value: Option<f64>) -> Option<f64> {
    value.filter(|v| *v != 0.0 && !v.is_nan())
}

/// `value || fallback`.
fn or_else(value: Option<f64>, fallback: f64) -> f64 {
    truthy(value).unwrap_or(fallback)
}

/// A prop's key in a `hitEnemyIds`: the TypeScript's `-id`.
fn prop_hit_id(prop_id: u32) -> u32 {
    prop_id.wrapping_neg()
}

/// Whether the angle of (dx, dy) lies within the arc.
fn in_arc(dx: f64, dy: f64, facing: f64, arc: f64) -> bool {
    let mut diff = datan2(dy, dx) - facing;
    while diff > PI {
        diff -= PI * 2.0;
    }
    while diff < -PI {
        diff += PI * 2.0;
    }
    diff.abs() <= arc / 2.0
}

/// The `max` closest to (x, y), as indices into `enemies`; all of them, in their order, if there are no more.
fn closest(targets: &mut Vec<usize>, enemies: &[EnemyEntity], x: f64, y: f64, max: Option<f64>) {
    let Some(max) = truthy(max) else { return };
    if targets.len() as f64 > max {
        let far = |at: usize| dsq(enemies[at].x - x) + dsq(enemies[at].y - y);
        targets.sort_by(|&a, &b| far(a).partial_cmp(&far(b)).unwrap_or(std::cmp::Ordering::Equal));
        // `slice(0, max)`: a negative count is from the end.
        let max = max.trunc();
        let keep = if max < 0.0 { (targets.len() as f64 + max).max(0.0) } else { max };
        targets.truncate(keep as usize);
    }
}

fn hurt_player(
    world: &mut GameWorld,
    stats: PlayerStats,
    callbacks: &mut dyn GameLoopCallbacks,
    catalyst_states: &mut [CatalystRuntimeState],
    dmg: f64,
    i_frames: f64,
    source: Option<Text>,
) {
    world.player.hp -= dmg;
    world.player.i_frames = i_frames;
    callbacks.on_player_damage(world, dmg, source);
    on_catalyst_damage_taken(catalyst_states, world, stats, dmg);
}

/// Block and then the shield take their share of a blow: what is left.
fn after_block_and_shield(world: &mut GameWorld, damage: f64) -> f64 {
    let mut dmg = jround(damage * get_block_dr(world));
    if world.player.shield_hp > 0.0 {
        let absorbed = world.player.shield_hp.min(dmg);
        world.player.shield_hp -= absorbed;
        dmg -= absorbed;
    }
    dmg
}

/// The player's projectiles move and hit enemies.
fn player_projectiles(
    world: &mut GameWorld,
    stats: PlayerStats,
    delta: f64,
    catalyst_states: &mut [CatalystRuntimeState],
    owner: Option<&str>,
) -> f64 {
    let mut total = 0.0;
    let mut pi = world.projectiles.len();
    while pi > 0 {
        pi -= 1;
        let GameWorld { projectiles, enemies, .. } = world;
        let Some(proj) = projectiles.get_mut(pi) else { continue };
        if proj.is_enemy || proj.is_pool {
            continue;
        }
        if owner.is_some_and(|o| proj.owner_id.as_deref() != Some(o)) {
            continue;
        }

        proj.x += proj.vx * delta;
        proj.y += proj.vy * delta;

        // Homing
        if proj.homing {
            let mut best: Option<(f64, f64, f64)> = None;
            for e in enemies.iter() {
                if e.intangible || e.is_dead || e.hp <= 0.0 {
                    continue;
                }
                let dx = e.x - proj.x;
                let dy = e.y - proj.y;
                let d = dx * dx + dy * dy;
                if best.is_none_or(|(had, ..)| d < had) {
                    best = Some((d, e.x, e.y));
                }
            }
            if let Some((_, ex, ey)) = best {
                let dx = ex - proj.x;
                let dy = ey - proj.y;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist > 1.0 {
                    let strength = or_else(proj.homing_strength, 3.0);
                    proj.vx += (dx / dist) * strength * delta * 60.0;
                    proj.vy += (dy / dist) * strength * delta * 60.0;
                }
            }
        }

        // Boomerang return
        if proj.returning
            && let (Some(ox), Some(oy)) = (proj.origin_x, proj.origin_y)
        {
            let dx = ox - proj.x;
            let dy = oy - proj.y;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist > 1.0 {
                let return_speed = 400.0;
                proj.vx = (dx / dist) * return_speed;
                proj.vy = (dy / dist) * return_speed;
            }
            if dist < 20.0 {
                projectiles.remove(pi);
                continue;
            }
        }

        proj.lifetime -= delta;
        if proj.lifetime <= 0.0 {
            projectiles.remove(pi);
            continue;
        }

        // Enemies. A catalyst's hit may add projectiles (at the end) but removes none.
        let mut ei = 0;
        while ei < world.enemies.len() {
            let at = ei;
            ei += 1;
            let GameWorld { projectiles, enemies, .. } = world;
            let proj = &mut projectiles[pi];
            let e = &mut enemies[at];
            if e.intangible || e.hp <= 0.0 {
                continue;
            }

            let dx = e.x - proj.x;
            let dy = e.y - proj.y;
            let dist_sq = dx * dx + dy * dy;
            let combined = e.radius + proj.radius;

            if !(dist_sq <= combined * combined && !proj.hit_enemy_ids.has(e.id)) {
                continue;
            }
            proj.hit_enemy_ids.add(e.id);

            let mark_mul = get_mark_multiplier(&e.status_effects, e.is_boss);

            let mut crit_mul = 1.0;
            let crit = truthy(proj.crit_chance).zip(truthy(proj.crit_multiplier));
            let (base, lifesteal) = (proj.damage, proj.lifesteal_pct);
            let slow = truthy(proj.slow_on_hit_pct).zip(truthy(proj.slow_on_hit_duration));
            let weapon_id = proj.weapon_id.unwrap_or(Text(""));
            if let Some((chance, multiplier)) = crit
                && world.rng.rand() < chance
            {
                crit_mul = multiplier;
            }

            let e = &mut world.enemies[at];
            let effective = (base * mark_mul * crit_mul - e.armor).max(1.0);
            e.hp -= effective;
            e.flash_timer = 0.1;
            total += effective;

            let (id, x, y, radius) = (e.id, e.x, e.y, e.radius);
            spawn_damage_number(world, x, y - radius, effective, false);

            if let Some((pct, duration)) = slow {
                apply_slow(&mut world.enemies[at].status_effects, pct, duration, None);
            }

            if let Some(pct) = lifesteal.filter(|p| *p > 0.0) {
                let heal = effective * pct;
                if heal > 0.0 {
                    world.player.hp = (world.player.hp + heal).min(world.player.max_hp);
                }
            }

            on_catalyst_hit(
                catalyst_states,
                world,
                stats,
                HitContext { enemy_id: id, damage: effective, weapon_id, x, y },
            );

            let GameWorld { projectiles, enemies, .. } = world;
            let proj = &mut projectiles[pi];
            let (hp, ex, ey) = (enemies[at].hp, enemies[at].x, enemies[at].y);

            // Splash when this hit killed
            if hp <= 0.0
                && let Some((splash_r, pct)) =
                    truthy(proj.splash_on_kill_radius).zip(truthy(proj.splash_on_kill_damage_pct))
            {
                for ae in enemies.iter_mut() {
                    if ae.id == id || ae.intangible || ae.hp <= 0.0 {
                        continue;
                    }
                    let adx = ae.x - ex;
                    let ady = ae.y - ey;
                    if adx * adx + ady * ady <= splash_r * splash_r {
                        let splash = (proj.damage * pct - ae.armor).max(1.0);
                        ae.hp -= splash;
                        ae.flash_timer = 0.05;
                        total += splash;
                    }
                }
            }

            // Pierce
            proj.pierce_left -= 1.0;
            if proj.pierce_left <= 0.0 {
                if let Some(aoe) = proj.aoe_radius.filter(|r| *r > 0.0) {
                    let targets: Vec<usize> = enemies
                        .iter()
                        .enumerate()
                        .filter(|(_, ae)| {
                            if ae.id == id || ae.intangible || ae.hp <= 0.0 {
                                return false;
                            }
                            let adx = ae.x - proj.x;
                            let ady = ae.y - proj.y;
                            adx * adx + ady * ady <= aoe * aoe
                        })
                        .map(|(i, _)| i)
                        .collect();
                    let factor = aoe_diminishing_factor(targets.len());
                    for i in targets {
                        let ae = &mut enemies[i];
                        let dmg = (proj.damage * 0.6 * factor - ae.armor).max(1.0);
                        ae.hp -= dmg;
                        ae.flash_timer = 0.05;
                        total += dmg;
                    }
                }
                projectiles.remove(pi);
                break;
            }
        }
    }
    total
}

/// Returns the damage dealt.
#[allow(clippy::too_many_arguments)]
pub fn handle_collisions(
    world: &mut GameWorld,
    stats: PlayerStats,
    delta: f64,
    ability_state: &mut ClassAbilityState,
    callbacks: &mut dyn GameLoopCallbacks,
    tile_gen: &mut TileGenerator,
    _prop_hash: &SpatialHash<DestructibleProp>,
    damageable_prop_hash: &SpatialHash<DestructibleProp>,
    catalyst_states: &mut [CatalystRuntimeState],
    opts: &CollisionOptions,
) -> f64 {
    let owner = opts.owner_id.as_deref();
    let others = |had: &Option<String>| owner.is_some_and(|o| had.as_deref() != Some(o));
    let advance = opts.advance_shared != Some(false);
    let step_id = opts.step_id;

    // -- Player projectiles vs enemies
    let mut total = player_projectiles(world, stats, delta, catalyst_states, owner);

    // -- Player projectiles vs props
    let mut pi = world.projectiles.len();
    while pi > 0 {
        pi -= 1;
        let proj = &world.projectiles[pi];
        if proj.is_enemy || proj.is_pool || others(&proj.owner_id) {
            continue;
        }

        // A prop destroyed this step is still in the hash, and still stops a shot.
        for prop in damageable_prop_hash.query(proj.x, proj.y, proj.radius + 20.0) {
            let hit_id = prop_hit_id(prop.id);
            let proj = &mut world.projectiles[pi];
            if proj.hit_enemy_ids.has(hit_id) {
                continue;
            }
            if circle_vs_prop_aabb(proj.x, proj.y, proj.radius, &prop).is_none() {
                continue;
            }
            proj.hit_enemy_ids.add(hit_id);

            if tile_gen.damage_prop(prop.id, 1.0) {
                spawn_prop_drops(world, prop.x, prop.y);
            }

            let proj = &mut world.projectiles[pi];
            proj.pierce_left -= 1.0;
            if proj.pierce_left <= 0.0 {
                world.projectiles.remove(pi);
                break;
            }
        }
    }

    // -- Enemy projectiles vs player
    // A revive removes projectiles from under the loop: an index past the end is passed over.
    let mut pi = world.projectiles.len();
    while pi > 0 {
        pi -= 1;
        let Some(proj) = world.projectiles.get_mut(pi) else { continue };
        if !proj.is_enemy {
            continue;
        }
        if proj.is_pool {
            let (id, mut lifetime) = (proj.id, proj.lifetime);
            if let (Some(timer), Some(interval)) = (proj.pool_timer, proj.pool_tick_interval) {
                let mut ticked = false;
                if advance {
                    let mut left = timer - delta;
                    if left <= 0.0 {
                        left += interval;
                        ticked = true;
                        proj.pool_tick_step = step_id;
                    }
                    proj.pool_timer = Some(left);
                } else {
                    ticked = step_id.is_some() && proj.pool_tick_step == step_id;
                }
                if ticked {
                    let pdx = world.player.x - proj.x;
                    let pdy = world.player.y - proj.y;
                    let pool_r = or_else(proj.pool_radius, proj.radius);
                    let reach = pool_r + world.player.radius;
                    if pdx * pdx + pdy * pdy <= reach * reach && world.player.i_frames <= 0.0 {
                        let dmg = or_else(proj.pool_damage_per_tick, proj.damage);
                        let source = proj.source_def_id;
                        let dmg = jround(dmg * get_block_dr(world));
                        hurt_player(world, stats, callbacks, catalyst_states, dmg, 0.2, source);
                    }
                }
            }
            if advance {
                lifetime -= delta;
                if let Some(proj) = world.projectiles.iter_mut().find(|p| p.id == id) {
                    proj.lifetime = lifetime;
                }
                if lifetime <= 0.0 && pi < world.projectiles.len() {
                    world.projectiles.remove(pi);
                }
            }
            continue;
        }

        if advance {
            proj.x += proj.vx * delta;
            proj.y += proj.vy * delta;
            proj.lifetime -= delta;

            if proj.lifetime <= 0.0 {
                world.projectiles.remove(pi);
                continue;
            }
        }

        // Hit player?
        if world.player.i_frames <= 0.0 {
            let dx = world.player.x - proj.x;
            let dy = world.player.y - proj.y;
            let dist_sq = dx * dx + dy * dy;
            let combined = world.player.radius + proj.radius;

            if dist_sq <= combined * combined {
                let (damage, source) = (proj.damage, proj.source_def_id);
                let dmg = after_block_and_shield(world, damage);
                if dmg > 0.0 {
                    hurt_player(world, stats, callbacks, catalyst_states, dmg, 0.5, source);
                }
                if pi < world.projectiles.len() {
                    world.projectiles.remove(pi);
                }
            }
        }
    }

    // -- Friendly pool ticks vs enemies
    {
        let GameWorld { projectiles, enemies, .. } = world;
        for proj in projectiles.iter_mut() {
            if !proj.is_pool || proj.is_enemy || others(&proj.owner_id) {
                continue;
            }
            if let (Some(timer), Some(interval)) = (proj.pool_timer, proj.pool_tick_interval) {
                let mut left = timer - delta;
                if left <= 0.0 {
                    left += interval;
                    let pool_r = or_else(proj.pool_radius, proj.radius);

                    let targets: Vec<usize> = enemies
                        .iter()
                        .enumerate()
                        .filter(|(_, e)| {
                            if e.intangible || e.is_dead || e.hp <= 0.0 {
                                return false;
                            }
                            let dx = e.x - proj.x;
                            let dy = e.y - proj.y;
                            dx * dx + dy * dy <= (pool_r + e.radius) * (pool_r + e.radius)
                        })
                        .map(|(i, _)| i)
                        .collect();
                    let factor = aoe_diminishing_factor(targets.len());
                    for i in targets {
                        let e = &mut enemies[i];
                        let dmg = or_else(proj.pool_damage_per_tick, proj.damage);
                        let effective = (dmg * factor - e.armor).max(1.0);
                        e.hp -= effective;
                        e.flash_timer = 0.05;
                        total += effective;

                        if let Some(pct) = proj.pool_slow_pct.filter(|p| *p > 0.0) {
                            apply_slow(&mut e.status_effects, pct, interval * 1.5, None);
                        }
                    }
                }
                proj.pool_timer = Some(left);
            }
            proj.lifetime -= delta;
        }
    }

    // Expired pools
    world.projectiles.retain(|p| !(p.is_pool && p.lifetime <= 0.0));

    // -- Enemy bodies vs player
    if world.player.i_frames <= 0.0 {
        let pl = &world.player;
        let touching = world.enemies.iter().find(|e| {
            if e.intangible || e.hp <= 0.0 {
                return false;
            }
            let dx = pl.x - e.x;
            let dy = pl.y - e.y;
            let combined = pl.radius + e.radius;
            dx * dx + dy * dy <= combined * combined
        });
        if let Some((damage, source)) = touching.map(|e| (e.damage, e.def_id)) {
            let dmg = after_block_and_shield(world, damage);
            if dmg > 0.0 {
                hurt_player(world, stats, callbacks, catalyst_states, dmg, 0.8, Some(source));
            }
        }
    }

    // -- Melee hitboxes vs enemies
    let mut hi = world.melee_hitboxes.len();
    while hi > 0 {
        hi -= 1;
        let (px, py) = (world.player.x, world.player.y);
        let hb = &mut world.melee_hitboxes[hi];
        if others(&hb.owner_id) {
            continue;
        }
        hb.lifetime -= delta;
        hb.x = px;
        hb.y = py;

        if hb.lifetime <= 0.0 {
            world.melee_hitboxes.remove(hi);
            continue;
        }

        let mut targets: Vec<usize> = Vec::new();
        for (i, e) in world.enemies.iter().enumerate() {
            if e.intangible || e.hp <= 0.0 || hb.hit_enemy_ids.has(e.id) {
                continue;
            }
            let dx = e.x - hb.x;
            let dy = e.y - hb.y;
            let dist = (dx * dx + dy * dy).sqrt();
            if dist <= hb.radius + e.radius && in_arc(dx, dy, hb.angle, hb.arc) {
                targets.push(i);
            }
        }

        closest(&mut targets, &world.enemies, hb.x, hb.y, hb.max_targets);

        let hitbox = hb.clone();
        let factor = aoe_diminishing_factor(targets.len());
        let mut hit_any = false;
        for i in targets {
            let e = &mut world.enemies[i];
            world.melee_hitboxes[hi].hit_enemy_ids.add(e.id);
            let mark_mul = get_mark_multiplier(&e.status_effects, e.is_boss);
            let effective = (hitbox.damage * mark_mul * factor - e.armor).max(1.0);
            e.hp -= effective;
            e.flash_timer = 0.1;
            total += effective;
            hit_any = true;
            let (x, y, radius) = (e.x, e.y, e.radius);
            spawn_damage_number(world, x, y - radius, effective, false);

            let whip = get_whip_lifesteal(&hitbox.weapon_id);
            if whip > 0.0 {
                let heal = effective * whip;
                if heal > 0.0 {
                    world.player.hp = (world.player.hp + heal).min(world.player.max_hp);
                }
            }
        }

        if hit_any {
            activate_block(world, &hitbox);
        }
    }

    // -- Melee hitboxes vs props
    for hi in 0..world.melee_hitboxes.len() {
        let hb = &world.melee_hitboxes[hi];
        if hb.lifetime <= 0.0 || others(&hb.owner_id) {
            continue;
        }
        let (x, y, radius, angle, arc) = (hb.x, hb.y, hb.radius, hb.angle, hb.arc);
        for prop in damageable_prop_hash.query(x, y, radius + 20.0) {
            let hit_id = prop_hit_id(prop.id);
            if world.melee_hitboxes[hi].hit_enemy_ids.has(hit_id) {
                continue;
            }
            let pdx = prop.x - x;
            let pdy = (prop.y + PROP_COLLISION_OFFSET_Y) - y;
            let dist = (pdx * pdx + pdy * pdy).sqrt();

            if dist <= radius + prop.radius && in_arc(pdx, pdy, angle, arc) {
                world.melee_hitboxes[hi].hit_enemy_ids.add(hit_id);
                if tile_gen.damage_prop(prop.id, 1.0) {
                    spawn_prop_drops(world, prop.x, prop.y);
                }
            }
        }
    }

    // -- Aura ticks
    {
        let GameWorld { auras, enemies, player, .. } = world;
        for aura in auras.iter_mut() {
            if others(&aura.owner_id) {
                continue;
            }
            aura.x = player.x;
            aura.y = player.y;
            aura.timer -= delta;
            if aura.timer > 0.0 {
                continue;
            }
            aura.timer += aura.tick_interval;
            aura.tick_hit_enemy_ids.clear();

            let mut targets: Vec<usize> = Vec::new();
            for (i, e) in enemies.iter().enumerate() {
                if e.intangible || e.hp <= 0.0 {
                    continue;
                }
                let dx = e.x - aura.x;
                let dy = e.y - aura.y;
                if dx * dx + dy * dy <= (aura.radius + e.radius) * (aura.radius + e.radius) {
                    targets.push(i);
                }
            }
            closest(&mut targets, enemies, aura.x, aura.y, aura.max_targets);

            let factor = aoe_diminishing_factor(targets.len());
            for i in targets {
                let e = &mut enemies[i];
                // The outer ring does half
                let mut falloff = 1.0;
                if let Some(inner) = truthy(aura.inner_radius)
                    && (dsq(e.x - aura.x) + dsq(e.y - aura.y)).sqrt() > inner
                {
                    falloff = 0.5;
                }

                let effective = (aura.damage_per_tick * factor * falloff - e.armor).max(1.0);
                e.hp -= effective;
                e.flash_timer = 0.05;
                aura.tick_hit_enemy_ids.add(e.id);
                total += effective;

                if let Some(knockback) = aura.knockback.filter(|k| *k > 0.0) {
                    let kx = e.x - aura.x;
                    let ky = e.y - aura.y;
                    let dist = (kx * kx + ky * ky).sqrt();
                    if dist > 0.1 {
                        e.x += (kx / dist) * knockback;
                        e.y += (ky / dist) * knockback;
                    }
                }
            }
        }
    }

    // -- Summon attacks
    {
        let GameWorld { summons, enemies, .. } = world;
        for s in summons.iter_mut() {
            if others(&s.owner_id) {
                continue;
            }
            s.lifetime -= delta;
            s.attack_timer -= delta;

            let mut nearest: Option<usize> = None;
            let mut nearest_dist = f64::INFINITY;
            for (i, e) in enemies.iter().enumerate() {
                if e.intangible || e.hp <= 0.0 {
                    continue;
                }
                let dx = e.x - s.x;
                let dy = e.y - s.y;
                let d = dx * dx + dy * dy;
                if d < nearest_dist {
                    nearest_dist = d;
                    nearest = Some(i);
                }
            }

            if let Some(i) = nearest {
                let e = &mut enemies[i];
                let dx = e.x - s.x;
                let dy = e.y - s.y;
                let dist = (dx * dx + dy * dy).sqrt();
                if dist > s.radius + e.radius {
                    s.x += (dx / dist) * s.speed * delta;
                    s.y += (dy / dist) * s.speed * delta;
                } else if s.attack_timer <= 0.0 {
                    let effective = (s.damage - e.armor).max(1.0);
                    e.hp -= effective;
                    e.flash_timer = 0.1;
                    total += effective;
                    s.attack_timer = 1.0 / s.attack_speed;
                }
            }
        }
    }

    // Dead summons
    world.summons.retain(|s| !(s.hp <= 0.0 || s.lifetime <= 0.0));

    if !opts.skip_deaths {
        process_enemy_deaths(world, stats, ability_state, callbacks, catalyst_states, None);
        tick_corpses(world, delta);
    }

    total
}

/// Newly dead enemies become corpses, with their drops and on-kill hooks. `filter` picks one player's kills.
pub fn process_enemy_deaths(
    world: &mut GameWorld,
    stats: PlayerStats,
    ability_state: &mut ClassAbilityState,
    callbacks: &mut dyn GameLoopCallbacks,
    catalyst_states: &mut [CatalystRuntimeState],
    filter: Option<&dyn Fn(&EnemyEntity) -> bool>,
) {
    let mut i = 0;
    while i < world.enemies.len() {
        let at = i;
        i += 1;
        let e = &mut world.enemies[at];
        if !(e.hp <= 0.0 && !e.is_dead) {
            continue;
        }
        if filter.is_some_and(|f| !f(e)) {
            continue;
        }
        // Bosses are the boss system's
        if e.is_boss {
            continue;
        }

        e.is_dead = true;
        e.corpse_timer = if e.status_effects.is_empty() { 0.15 } else { CORPSE_DURATION };

        let (def_id, x, y) = (e.def_id, e.x, e.y);
        callbacks.on_kill(world, def_id);
        spawn_death_burst(world, x, y, "#888", 8);

        let dead = world.enemies[at].clone();
        spawn_enemy_drops(world, &dead, stats.luck);

        if world.class_id.0 == "ranger" {
            try_transfer_hunters_mark(world, &dead);
        }
        if world.class_id.0 == "necromancer" {
            try_raise_dead(world, dead.x, dead.y, stats, 1.0);
        }
        if world.class_id.0 == "hemomancer" {
            report_blood_nova_kill(ability_state);
        }

        let was_poisoned = has_effect(&dead.status_effects, StatusType::Poison);
        on_catalyst_kill(
            catalyst_states,
            world,
            stats,
            KillContext { enemy_id: dead.id, x: dead.x, y: dead.y, was_poisoned, enemy_tier: 1.0 },
        );
    }
}

/// Corpse timers, and expired corpses go.
pub fn tick_corpses(world: &mut GameWorld, delta: f64) {
    world.enemies.retain_mut(|e| {
        if e.is_dead {
            e.corpse_timer -= delta;
            if e.corpse_timer <= 0.0 {
                return false;
            }
        }
        true
    });
}

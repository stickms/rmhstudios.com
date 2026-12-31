//! `engine/player-system.ts`. `positionHistoryAccum` is `SimRuntime::position_history_accum`.

use std::f64::consts::PI;

use kit::data::Text;

use super::data::{self, ClassDef};
use super::dmath::{dcos, dsin, jround};
use super::input::get_movement_vector;
use super::status_effects::{apply_freeze, apply_mark, apply_slow, apply_stun, has_effect};
use super::store::{GLOBAL_BASE_STATS, PlayerStats, STAT_HARD_CAPS, STAT_SOFT_CAPS};
use super::types::{
    EnemyEntity, GameWorld, HistoryPoint, IdSet, MeleeHitbox, PassiveState, ProjectileEntity, Rec, StatusType,
    SummonEntity, SummonType, WeaponState,
};

/// An optional number of the TypeScript that `createClassAbilityState` sets is `Some`.
#[derive(Clone, Debug, Default)]
pub struct ClassAbilityState {
    pub ability1_timer: f64,
    pub ability2_timer: f64,
    pub shield_timer: Option<f64>,
    pub rally_cry_speed_timer: Option<f64>,
    pub mana_surge_charges: Option<f64>,
    pub miasma_trail_timer: Option<f64>,
    pub pandemic_chain_count: Option<f64>,
    pub pandemic_chain_timer: Option<f64>,
    pub savage_slam_active: bool,
    pub savage_slam_timer: Option<f64>,
    pub time_dilation_applied: bool,
    pub lifesteal_accum: Option<f64>,
    pub blood_nova_kill_heal_accum: Option<f64>,
}

pub fn create_class_ability_state() -> ClassAbilityState {
    ClassAbilityState {
        ability1_timer: 0.0,
        ability2_timer: 0.0,
        shield_timer: Some(0.0),
        rally_cry_speed_timer: Some(0.0),
        mana_surge_charges: Some(0.0),
        miasma_trail_timer: Some(0.0),
        pandemic_chain_count: Some(0.0),
        pandemic_chain_timer: Some(0.0),
        savage_slam_active: false,
        savage_slam_timer: Some(0.0),
        time_dilation_applied: false,
        lifesteal_accum: Some(0.0),
        blood_nova_kill_heal_accum: Some(0.0),
    }
}

fn dist(x1: f64, y1: f64, x2: f64, y2: f64) -> f64 {
    let dx = x2 - x1;
    let dy = y2 - y1;
    (dx * dx + dy * dy).sqrt()
}

const POSITION_HISTORY_INTERVAL: f64 = 0.1;
const POSITION_HISTORY_DURATION: f64 = 4.0;
/// `ceil(4.0 / 0.1)`.
const POSITION_HISTORY_MAX: usize = 40;

pub fn update_player(world: &mut GameWorld, _class_id: Text, stats: PlayerStats, delta: f64, history_accum: &mut f64) {
    let time = world.time;
    let (dx, dy) = get_movement_vector(&world.input_state);
    let player = &mut world.player;

    // The War Axe's windup slows.
    let mut move_speed_mul = 1.0;
    if player.windup_slow_timer.is_some_and(|t| t > 0.0) {
        move_speed_mul = 0.6;
    }
    let speed = stats.move_speed * move_speed_mul * delta;

    let mut mx = dx;
    let mut my = dy;
    let len = (mx * mx + my * my).sqrt();
    if len > 1.0 {
        mx /= len;
        my /= len;
    }

    player.x += mx * speed;
    player.y += my * speed;

    if mx != 0.0 || my != 0.0 {
        player.facing_x = mx;
        player.facing_y = my;
    }

    if player.i_frames > 0.0 {
        player.i_frames = (player.i_frames - delta).max(0.0);
    }

    if stats.hp_regen != 0.0 {
        player.hp = player.max_hp.min(player.hp + stats.hp_regen * delta);
        // Negative regen drains, but does not kill.
        if stats.hp_regen < 0.0 {
            player.hp = player.hp.max(1.0);
        }
    }

    *history_accum += delta;
    if *history_accum >= POSITION_HISTORY_INTERVAL {
        *history_accum -= POSITION_HISTORY_INTERVAL;
        player.position_history.push(HistoryPoint { x: player.x, y: player.y, hp: player.hp, time });
        while player.position_history.len() > POSITION_HISTORY_MAX {
            player.position_history.remove(0);
        }
    }

    player.max_hp = stats.max_hp;
}

pub fn compute_effective_stats(
    class_id: Text,
    _level: f64,
    _weapons: &[WeaponState],
    passives: &[PassiveState],
    meta_bonuses: &Rec,
) -> PlayerStats {
    let mut s = GLOBAL_BASE_STATS;

    if let Some(class) = data::class(&class_id) {
        // `cb.revival` and the rest: any stat the class names replaces the base one.
        for (key, value) in class.base_stats.0 {
            if let Some(slot) = s.get_mut(key) {
                *slot = *value;
            }
        }
    }

    let (mut flat_armor, mut flat_proj_count, mut flat_max_hp) = (0.0, 0.0, 0.0);
    let (mut flat_hp_regen, mut flat_pickup_range, mut flat_pierce) = (0.0, 0.0, 0.0);
    let (mut pct_might, mut pct_area, mut pct_move_speed, mut pct_proj_speed, mut pct_duration) =
        (0.0, 0.0, 0.0, 0.0, 0.0);
    let (mut pct_cdr, mut pct_max_hp, mut pct_luck, mut pct_attack_speed, mut pct_growth) = (0.0, 0.0, 0.0, 0.0, 0.0);

    for held in passives {
        let Some(def) = data::passive(&held.passive_id) else { continue };
        for (key, per_level) in def.stat_bonus_per_level.0 {
            let total = per_level * held.level;
            let sum = match &**key {
                "armor" => &mut flat_armor,
                "projCount" => &mut flat_proj_count,
                "maxHp" => &mut flat_max_hp,
                "hpRegen" => &mut flat_hp_regen,
                "pickupRange" => &mut flat_pickup_range,
                "pierce" => &mut flat_pierce,
                "mightPercent" => &mut pct_might,
                "areaPercent" => &mut pct_area,
                "moveSpeedPercent" => &mut pct_move_speed,
                "projSpeedPercent" => &mut pct_proj_speed,
                "durationPercent" => &mut pct_duration,
                "cdrPercent" => &mut pct_cdr,
                "maxHpPercent" => &mut pct_max_hp,
                "luckPercent" => &mut pct_luck,
                "attackSpeedPercent" => &mut pct_attack_speed,
                "growthPercent" => &mut pct_growth,
                _ => continue,
            };
            *sum += total;
        }
    }

    s.armor += flat_armor;
    s.proj_count += flat_proj_count;
    s.max_hp += flat_max_hp;
    s.hp_regen += flat_hp_regen;
    s.pickup_range += flat_pickup_range;
    s.pierce += flat_pierce;

    s.might *= 1.0 + pct_might / 100.0;
    s.area *= 1.0 + pct_area / 100.0;
    s.move_speed *= 1.0 + pct_move_speed / 100.0;
    s.proj_speed *= 1.0 + pct_proj_speed / 100.0;
    s.duration *= 1.0 + pct_duration / 100.0;
    s.cdr *= 1.0 - pct_cdr / 100.0;
    s.max_hp *= 1.0 + pct_max_hp / 100.0;
    s.luck *= 1.0 + pct_luck / 100.0;
    s.attack_speed *= 1.0 + pct_attack_speed / 100.0;
    s.growth *= 1.0 + pct_growth / 100.0;

    if s.growth > 1.5 {
        s.growth = 1.5 + (s.growth - 1.5) * 0.4;
    }
    s.max_hp = s.max_hp.floor();

    for (key, value) in &meta_bonuses.0 {
        let value = *value;
        match key.as_ref() {
            "armor" => s.armor += value,
            "projCount" => s.proj_count += value,
            "maxHp" => s.max_hp += value,
            "hpRegen" => s.hp_regen += value,
            "pickupRange" => s.pickup_range += value,
            "revival" => s.revival += value,
            "pierce" => s.pierce += value,
            "mightPercent" => s.might *= 1.0 + value / 100.0,
            "areaPercent" => s.area *= 1.0 + value / 100.0,
            "moveSpeedPercent" => s.move_speed *= 1.0 + value / 100.0,
            "projSpeedPercent" => s.proj_speed *= 1.0 + value / 100.0,
            "durationPercent" => s.duration *= 1.0 + value / 100.0,
            "cdrPercent" => s.cdr *= 1.0 - value / 100.0,
            "maxHpPercent" => s.max_hp = (s.max_hp * (1.0 + value / 100.0)).floor(),
            "luckPercent" => s.luck *= 1.0 + value / 100.0,
            "attackSpeedPercent" => s.attack_speed *= 1.0 + value / 100.0,
            "growthPercent" => s.growth *= 1.0 + value / 100.0,
            _ => {}
        }
    }

    if s.growth > 1.5 {
        s.growth = 1.5 + (s.growth - 1.5) * 0.4;
    }

    apply_caps(&mut s);
    s.proj_count = jround(s.proj_count);
    s
}

/// Half past a soft cap, nothing past a hard one. For `cdr` and `attackSpeed` the soft cap is a floor (so it raises an
/// attack speed below it), and for `cdr` the hard one too.
fn apply_caps(s: &mut PlayerStats) {
    for (key, cap) in STAT_SOFT_CAPS {
        let Some(stat) = s.get_mut(key) else { continue };
        if key == "cdr" || key == "attackSpeed" {
            if *stat < cap {
                *stat = cap - (cap - *stat) * 0.5;
            }
        } else if *stat > cap {
            *stat = cap + (*stat - cap) * 0.5;
        }
    }
    for (key, cap) in STAT_HARD_CAPS {
        let Some(stat) = s.get_mut(key) else { continue };
        *stat = if key == "cdr" { stat.max(cap) } else { stat.min(cap) };
    }
}

/// Changes `state` in place (the TypeScript returns it).
pub fn update_class_abilities(
    world: &mut GameWorld,
    class_id: Text,
    stats: PlayerStats,
    level: f64,
    delta: f64,
    state: &mut ClassAbilityState,
) {
    let Some(class) = data::class(&class_id) else { return };
    if state.ability1_timer > 0.0 {
        state.ability1_timer -= delta;
    }
    if state.ability2_timer > 0.0 {
        state.ability2_timer -= delta;
    }
    match &*class_id {
        "knight" => knight(world, stats, level, delta, state, class),
        "arcanist" => arcanist(world, stats, level, state, class),
        "ranger" => ranger(world, stats, level, state, class),
        "plague_doctor" => plague_doctor(world, stats, level, delta, state, class),
        "berserker" => berserker(world, stats, level, delta, state, class),
        "necromancer" => necromancer(world, stats, level, state, class),
        "chronomancer" => chronomancer(world, stats, level, delta, state, class),
        "hemomancer" => hemomancer(world, stats, level, delta, state, class),
        _ => {}
    }
}

fn knight(
    world: &mut GameWorld,
    stats: PlayerStats,
    level: f64,
    delta: f64,
    state: &mut ClassAbilityState,
    class: &ClassDef,
) {
    // Shield Wall.
    if state.ability1_timer <= 0.0 {
        world.player.shield_hp = 30.0 + 10.0 * (level / 10.0).floor();
        state.shield_timer = Some(8.0);
        state.ability1_timer = class.ability1.cooldown * stats.cdr;
    }
    if let Some(timer) = state.shield_timer
        && timer > 0.0
    {
        let mut left = timer - delta;
        if left <= 0.0 {
            world.player.shield_hp = 0.0;
            left = 0.0;
        }
        state.shield_timer = Some(left);
    }

    // Rally Cry.
    if level >= 10.0 && state.ability2_timer <= 0.0 {
        let radius = 250.0 * stats.area;
        let damage = 50.0 * stats.might;
        let (px, py) = (world.player.x, world.player.y);
        for enemy in &mut world.enemies {
            if dist(px, py, enemy.x, enemy.y) <= radius {
                apply_stun(&mut enemy.status_effects, 1.5, None);
                enemy.hp -= damage;
                enemy.flash_timer = enemy.flash_timer.max(0.1);
            }
        }
        state.rally_cry_speed_timer = Some(5.0);
        state.ability2_timer = class.ability2.cooldown * stats.cdr;
    }
    if let Some(timer) = state.rally_cry_speed_timer
        && timer > 0.0
    {
        let left = timer - delta;
        state.rally_cry_speed_timer = Some(if left <= 0.0 { 0.0 } else { left });
    }
}

pub fn get_knight_speed_bonus(state: &ClassAbilityState) -> f64 {
    if state.rally_cry_speed_timer.is_some_and(|t| t > 0.0) { 1.15 } else { 1.0 }
}

/// A full circle of damage round the player (Arcane Nova, Blood Nova).
fn nova(world: &mut GameWorld, radius: f64, damage: f64, weapon_id: &'static str) {
    world.melee_hitboxes.push(MeleeHitbox {
        x: world.player.x,
        y: world.player.y,
        radius,
        angle: 0.0,
        arc: 2.0 * PI,
        damage,
        lifetime: 0.3,
        max_lifetime: 0.3,
        hit_enemy_ids: IdSet::default(),
        weapon_id: Text(weapon_id),
        ..MeleeHitbox::default()
    });
}

fn arcanist(world: &mut GameWorld, stats: PlayerStats, level: f64, state: &mut ClassAbilityState, class: &ClassDef) {
    // Mana Surge.
    if state.ability1_timer <= 0.0 && state.mana_surge_charges.unwrap_or(0.0) <= 0.0 {
        state.mana_surge_charges = Some(3.0);
        state.ability1_timer = class.ability1.cooldown * stats.cdr;
    }
    // Arcane Nova.
    if level >= 10.0 && state.ability2_timer <= 0.0 {
        let radius = 400.0 * stats.area;
        nova(world, radius, 80.0 * stats.might, "arcane_nova");
        let (px, py) = (world.player.x, world.player.y);
        for enemy in &mut world.enemies {
            if dist(px, py, enemy.x, enemy.y) <= radius {
                apply_slow(&mut enemy.status_effects, 0.3, 3.0, None);
            }
        }
        state.ability2_timer = class.ability2.cooldown * stats.cdr;
    }
}

/// (damage_mul, area_mul)
pub fn consume_mana_surge_charge(state: &mut ClassAbilityState) -> Option<(f64, f64)> {
    match state.mana_surge_charges {
        Some(charges) if charges > 0.0 => {
            state.mana_surge_charges = Some(charges - 1.0);
            Some((2.0, 1.5))
        }
        _ => None,
    }
}

pub fn has_mana_surge_charges(state: &ClassAbilityState) -> bool {
    state.mana_surge_charges.unwrap_or(0.0) > 0.0
}

/// A pool the player leaves, as the class abilities make them.
#[allow(clippy::too_many_arguments)]
fn ability_pool(
    world: &mut GameWorld,
    (x, y): (f64, f64),
    radius: f64,
    damage: f64,
    lifetime: f64,
    tick: (f64, f64),
    pool_radius: f64,
    weapon_id: &'static str,
    color: &'static str,
) {
    let id = world.create_id();
    world.projectiles.push(ProjectileEntity {
        id,
        x,
        y,
        radius,
        damage,
        pierce_left: 9999.0,
        lifetime,
        weapon_id: Some(Text(weapon_id)),
        color: color.into(),
        is_pool: true,
        pool_damage_per_tick: Some(tick.0),
        pool_tick_interval: Some(tick.1),
        pool_timer: Some(0.0),
        pool_radius: Some(pool_radius),
        ..ProjectileEntity::default()
    });
}

fn ranger(world: &mut GameWorld, stats: PlayerStats, level: f64, state: &mut ClassAbilityState, class: &ClassDef) {
    // Evasion Roll.
    if state.ability1_timer <= 0.0 {
        let (px, py) = (world.player.x, world.player.y);
        let mut closest: Option<(f64, f64)> = None;
        let mut closest_dist = f64::INFINITY;
        for enemy in &world.enemies {
            let d = dist(px, py, enemy.x, enemy.y);
            if d < closest_dist {
                closest_dist = d;
                closest = Some((enemy.x, enemy.y));
            }
        }
        if closest_dist <= 60.0
            && let Some((ex, ey)) = closest
        {
            let (mx, my) = get_movement_vector(&world.input_state);
            let (dash_dx, dash_dy) = if mx != 0.0 || my != 0.0 {
                (mx, my)
            } else {
                let away_x = px - ex;
                let away_y = py - ey;
                let away_len = (away_x * away_x + away_y * away_y).sqrt();
                if away_len > 0.0 { (away_x / away_len, away_y / away_len) } else { (1.0, 0.0) }
            };
            let dash = 170.0;
            world.player.x += dash_dx * dash;
            world.player.y += dash_dy * dash;
            world.player.i_frames = 0.5;
            // The trail it leaves.
            let at = ((px + world.player.x) / 2.0, (py + world.player.y) / 2.0);
            let damage = 8.0 * stats.might;
            ability_pool(world, at, 20.0, 0.0, 1.0, (damage, 0.25), 50.0, "evasion_roll_trail", "#22C55E");
            state.ability1_timer = class.ability1.cooldown * stats.cdr;
        }
    }

    // Hunter's Mark: the toughest enemy on screen.
    if level >= 10.0 && state.ability2_timer <= 0.0 {
        let cam = world.camera;
        let half_w = cam.width / 2.0;
        let half_h = cam.height / 2.0;
        let mut best: Option<usize> = None;
        let mut best_hp = -1.0;
        for (i, enemy) in world.enemies.iter().enumerate() {
            if (enemy.x - cam.x).abs() <= half_w + enemy.radius
                && (enemy.y - cam.y).abs() <= half_h + enemy.radius
                && enemy.hp > best_hp
            {
                best_hp = enemy.hp;
                best = Some(i);
            }
        }
        if let Some(i) = best {
            let enemy = &mut world.enemies[i];
            let magnitude = if enemy.is_boss { 0.15 } else { 0.30 };
            apply_mark(&mut enemy.status_effects, magnitude, 8.0, None);
            state.ability2_timer = class.ability2.cooldown * stats.cdr;
        }
    }
}

/// Moves a dead enemy's Hunter's Mark to the nearest one, twice at most (counted in `source_id`).
pub fn try_transfer_hunters_mark(world: &mut GameWorld, dead: &EnemyEntity) -> bool {
    let Some(mark) = dead.status_effects.iter().find(|e| e.kind == StatusType::Mark) else { return false };
    if mark.duration <= 0.0 {
        return false;
    }
    let transfers = mark.source_id.unwrap_or(0);
    if transfers >= 2 {
        return false;
    }
    let duration = mark.duration;

    let mut nearest: Option<usize> = None;
    let mut nearest_dist = f64::INFINITY;
    for (i, enemy) in world.enemies.iter().enumerate() {
        if enemy.id == dead.id || enemy.hp <= 0.0 {
            continue;
        }
        let d = dist(dead.x, dead.y, enemy.x, enemy.y);
        if d < nearest_dist {
            nearest_dist = d;
            nearest = Some(i);
        }
    }

    match nearest {
        Some(i) if nearest_dist < 400.0 => {
            let enemy = &mut world.enemies[i];
            let magnitude = if enemy.is_boss { 0.15 } else { 0.30 };
            apply_mark(&mut enemy.status_effects, magnitude, duration, None);
            if let Some(new) = enemy.status_effects.iter_mut().find(|e| e.kind == StatusType::Mark) {
                new.source_id = Some(transfers + 1);
            }
            true
        }
        _ => false,
    }
}

fn plague_doctor(
    world: &mut GameWorld,
    stats: PlayerStats,
    level: f64,
    delta: f64,
    state: &mut ClassAbilityState,
    class: &ClassDef,
) {
    // Miasma Trail.
    let mut trail = state.miasma_trail_timer.unwrap_or(0.0) + delta;
    if trail >= 0.3 {
        trail -= 0.3;
        let radius = 15.0 * stats.area;
        let lifetime = 2.0 * stats.duration;
        let damage = 5.0 * stats.might;
        let at = (world.player.x, world.player.y);
        ability_pool(world, at, radius, damage, lifetime, (damage, 0.5), radius, "miasma_trail", "#10B981");
    }
    state.miasma_trail_timer = Some(trail);

    // Pandemic.
    if level >= 10.0
        && state.ability2_timer <= 0.0
        && world.enemies.iter().any(|e| has_effect(&e.status_effects, StatusType::Poison))
    {
        pandemic_burst(world, stats);
        state.pandemic_chain_count = Some(1.0);
        state.pandemic_chain_timer = Some(0.3);
        state.ability2_timer = class.ability2.cooldown * stats.cdr;
    }

    // The bursts that follow.
    if let Some(mut count) = state.pandemic_chain_count
        && count > 0.0
        && count < 3.0
        && let Some(timer) = state.pandemic_chain_timer
    {
        let mut timer = timer - delta;
        if timer <= 0.0 {
            pandemic_burst(world, stats);
            count += 1.0;
            timer = 0.3;
            if count >= 3.0 {
                count = 0.0;
                timer = 0.0;
            }
        }
        state.pandemic_chain_count = Some(count);
        state.pandemic_chain_timer = Some(timer);
    }
}

fn pandemic_burst(world: &mut GameWorld, stats: PlayerStats) {
    let radius = 100.0 * stats.area;
    for i in 0..world.enemies.len() {
        let enemy = &world.enemies[i];
        let Some(poison) = enemy.status_effects.iter().find(|e| e.kind == StatusType::Poison) else { continue };
        // 40% of the poison still to come, at once.
        let burst = poison.magnitude * poison.duration * 0.4;
        let (x, y) = (enemy.x, enemy.y);
        for target in &mut world.enemies {
            if dist(x, y, target.x, target.y) <= radius {
                target.hp -= burst;
                target.flash_timer = target.flash_timer.max(0.1);
            }
        }
    }
}

fn berserker(
    world: &mut GameWorld,
    stats: PlayerStats,
    level: f64,
    delta: f64,
    state: &mut ClassAbilityState,
    class: &ClassDef,
) {
    // A slam in the air: no other until it lands.
    if state.savage_slam_active
        && let Some(timer) = state.savage_slam_timer
    {
        let mut left = timer - delta;
        if left <= 0.0 {
            state.savage_slam_active = false;
            left = 0.0;
        }
        state.savage_slam_timer = Some(left);
        return;
    }

    if level >= 10.0 && state.ability2_timer <= 0.0 {
        let (px, py) = (world.player.x, world.player.y);
        let mut best = (px, py);
        let mut best_count = 0;
        let slam_radius = 180.0 * stats.area;
        for enemy in &world.enemies {
            if dist(px, py, enemy.x, enemy.y) > 300.0 {
                continue;
            }
            let count = world.enemies.iter().filter(|o| dist(enemy.x, enemy.y, o.x, o.y) <= slam_radius).count();
            if count > best_count {
                best_count = count;
                best = (enemy.x, enemy.y);
            }
        }
        if best_count > 0 {
            let (bx, by) = best;
            world.player.x = bx;
            world.player.y = by;
            world.player.i_frames = 0.4;
            state.savage_slam_active = true;
            state.savage_slam_timer = Some(0.4);
            let damage = 120.0 * stats.might;
            let inner = 60.0 * stats.area;
            for enemy in &mut world.enemies {
                let d = dist(bx, by, enemy.x, enemy.y);
                if d <= slam_radius {
                    enemy.hp -= damage;
                    enemy.flash_timer = enemy.flash_timer.max(0.15);
                    if d <= inner {
                        apply_stun(&mut enemy.status_effects, 1.0, None);
                        let dx = enemy.x - bx;
                        let dy = enemy.y - by;
                        let len = (dx * dx + dy * dy).sqrt();
                        if len > 0.0 {
                            enemy.x += (dx / len) * 100.0;
                            enemy.y += (dy / len) * 100.0;
                        }
                    }
                }
            }
            state.ability2_timer = class.ability2.cooldown * stats.cdr;
        }
    }
}

/// (bonus_might, bonus_attack_speed): Blood Rage.
pub fn get_berserker_bonuses(hp: f64, max_hp: f64) -> (f64, f64) {
    let ratio = if max_hp > 0.0 { hp / max_hp } else { 1.0 };
    (0.6 * (1.0 - ratio), 0.0)
}

fn necromancer(world: &mut GameWorld, stats: PlayerStats, level: f64, state: &mut ClassAbilityState, class: &ClassDef) {
    // Army of Darkness.
    if level >= 10.0 && state.ability2_timer <= 0.0 {
        let ring = 200.0 * stats.area;
        let lifetime = 6.0 * stats.duration;
        let damage = 25.0 * stats.might;
        for i in 0..12 {
            let angle = (2.0 * PI * f64::from(i)) / 12.0;
            let at = (world.player.x + dcos(angle) * ring, world.player.y + dsin(angle) * ring);
            ability_pool(world, at, 20.0, damage, lifetime, (damage, 0.5), 20.0, "army_of_darkness", "#6B21A8");
        }
        state.ability2_timer = class.ability2.cooldown * stats.cdr;
    }
}

/// Raise Dead: a skeleton where an enemy died, one time in four, scaled by luck.
pub fn try_raise_dead(world: &mut GameWorld, x: f64, y: f64, stats: PlayerStats, level: f64) {
    let max = if level >= 25.0 {
        12
    } else if level >= 15.0 {
        10
    } else {
        8
    };
    if world.summons.len() >= max {
        return;
    }
    if world.rng.rand() >= 0.25 * stats.luck {
        return;
    }
    let id = world.create_id();
    world.summons.push(SummonEntity {
        id,
        x,
        y,
        radius: 12.0,
        hp: 30.0,
        max_hp: 30.0,
        damage: 15.0 * stats.might,
        attack_speed: 1.0,
        attack_timer: 0.0,
        speed: 180.0,
        lifetime: 12.0 * stats.duration,
        target_id: None,
        kind: SummonType::Skeleton,
        anim_state: None,
        owner_id: None,
    });
}

fn chronomancer(
    world: &mut GameWorld,
    stats: PlayerStats,
    level: f64,
    delta: f64,
    state: &mut ClassAbilityState,
    class: &ClassDef,
) {
    // Time Dilation Field: a slow refreshed every step.
    let radius = 150.0 * stats.area;
    let (px, py) = (world.player.x, world.player.y);
    for enemy in &mut world.enemies {
        if dist(px, py, enemy.x, enemy.y) <= radius {
            apply_slow(&mut enemy.status_effects, 0.3, delta + 0.05, None);
        }
    }

    // Temporal Rewind.
    if level >= 10.0 && state.ability2_timer <= 0.0 && !world.player.position_history.is_empty() {
        let target = world.time - POSITION_HISTORY_DURATION;
        let history = &world.player.position_history;
        let mut best = history[0];
        let mut best_diff = f64::INFINITY;
        for entry in history {
            let diff = (entry.time - target).abs();
            if diff < best_diff {
                best_diff = diff;
                best = *entry;
            }
        }
        for enemy in &mut world.enemies {
            if dist(px, py, enemy.x, enemy.y) <= 200.0 {
                apply_freeze(&mut enemy.status_effects, 2.5, None);
            }
        }
        let player = &mut world.player;
        player.x = best.x;
        player.y = best.y;
        player.hp = player.hp.max(best.hp);
        player.i_frames = 0.3;
        state.ability2_timer = class.ability2.cooldown * stats.cdr;
    }
}

fn hemomancer(
    world: &mut GameWorld,
    stats: PlayerStats,
    level: f64,
    delta: f64,
    state: &mut ClassAbilityState,
    class: &ClassDef,
) {
    // Sanguine Feast: the lifesteal banked by `process_sanguine_feast`, at most 8 HP a second.
    if let Some(mut accum) = state.lifesteal_accum
        && accum > 0.0
    {
        let heal = accum.min(8.0 * delta);
        world.player.hp = world.player.max_hp.min(world.player.hp + heal);
        accum -= heal;
        if accum > 8.0 {
            accum = 8.0;
        }
        state.lifesteal_accum = Some(accum);
    }

    // Blood Nova.
    if level >= 10.0 && state.ability2_timer <= 0.0 {
        let sacrifice = world.player.hp * 0.15;
        world.player.hp -= sacrifice;
        if world.player.hp < 1.0 {
            world.player.hp = 1.0;
        }
        nova(world, 250.0 * stats.area, 3.0 * sacrifice + 60.0 * stats.might, "blood_nova");
        state.blood_nova_kill_heal_accum = Some(0.0);
        state.ability2_timer = class.ability2.cooldown * stats.cdr;
    }

    if let Some(heal) = state.blood_nova_kill_heal_accum
        && heal > 0.0
    {
        world.player.hp = world.player.max_hp.min(world.player.hp + heal);
        state.blood_nova_kill_heal_accum = Some(0.0);
    }
}

pub fn process_sanguine_feast(state: &mut ClassAbilityState, damage_dealt: f64, hp: f64, max_hp: f64) {
    let ratio = if max_hp > 0.0 { hp / max_hp } else { 1.0 };
    let rate = if ratio < 0.5 { 0.08 } else { 0.05 };
    state.lifesteal_accum = Some(state.lifesteal_accum.unwrap_or(0.0) + damage_dealt * rate);
}

/// Each kill of a Blood Nova heals 5 HP.
pub fn report_blood_nova_kill(state: &mut ClassAbilityState) {
    state.blood_nova_kill_heal_accum = Some(state.blood_nova_kill_heal_accum.unwrap_or(0.0) + 5.0);
}

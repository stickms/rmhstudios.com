//! `engine/pickup-system.ts`. `mergeTimer` is `SimRuntime::pickup_merge_timer`.

use std::f64::consts::PI;

use super::dmath::{dcos, dsin};
use super::store::PlayerStats;
use super::types::{EnemyEntity, GameWorld, PickupEntity, PickupType, StatusEffect, StatusType};

#[derive(Clone, Copy, Debug, Default)]
pub struct PickupEvents {
    pub xp_gained: f64,
    pub coins_gained: f64,
    pub healed: f64,
    pub magnet_activated: bool,
    pub vacuum_activated: bool,
    pub rosary_activated: bool,
    pub chest_opened: bool,
    pub clock_activated: bool,
    pub shield_orb_collected: bool,
    pub bomb_activated: bool,
}

const XP_SMALL_VALUE: f64 = 1.0;
const XP_MEDIUM_VALUE: f64 = 5.0;
const XP_LARGE_VALUE: f64 = 25.0;
const FOOD_HEAL_PERCENT: f64 = 0.2;
const MAGNET_SPEED: f64 = 400.0;
const COIN_DROP_CHANCE: f64 = 0.03;
const FOOD_DROP_CHANCE: f64 = 0.02;
const MAGNET_DROP_CHANCE: f64 = 0.005;
const VACUUM_DROP_CHANCE: f64 = 0.002;
const ROSARY_DROP_CHANCE: f64 = 0.001;
const CHEST_DROP_CHANCE: f64 = 0.001;
const CLOCK_DROP_CHANCE: f64 = 0.003;
const SHIELD_ORB_DROP_CHANCE: f64 = 0.002;
const BOMB_DROP_CHANCE: f64 = 0.002;
const CLOCK_SLOW_DURATION: f64 = 5.0;
const SHIELD_ORB_AMOUNT: f64 = 30.0;
const BOMB_RADIUS: f64 = 200.0;
const BOMB_DAMAGE: f64 = 50.0;
const XP_MERGE_RADIUS: f64 = 25.0;
const XP_MERGE_INTERVAL: f64 = 0.5;

/// A pickup within `spread` of (x, y): x is drawn first.
fn scatter(world: &mut GameWorld, x: f64, y: f64, spread: f64, kind: PickupType, value: f64) {
    let px = x + (world.rng.rand() - 0.5) * spread;
    let py = y + (world.rng.rand() - 0.5) * spread;
    spawn_pickup(world, px, py, kind, value);
}

pub fn spawn_enemy_drops(world: &mut GameWorld, enemy: &EnemyEntity, luck: f64) {
    let x = enemy.x;
    let y = enemy.y;
    let xp_value = enemy.xp_drop;

    if xp_value >= 25.0 {
        spawn_pickup(world, x, y, PickupType::XpLarge, XP_LARGE_VALUE);
        let remainder = xp_value - 25.0;
        if remainder >= 5.0 {
            scatter(world, x, y, 20.0, PickupType::XpMedium, XP_MEDIUM_VALUE);
        }
    } else if xp_value >= 5.0 {
        spawn_pickup(world, x, y, PickupType::XpMedium, XP_MEDIUM_VALUE);
        let remainder = xp_value - 5.0;
        let mut i = 0.0;
        while i < f64::min(remainder, 4.0) {
            scatter(world, x, y, 30.0, PickupType::XpSmall, XP_SMALL_VALUE);
            i += 1.0;
        }
    } else {
        let mut i = 0.0;
        while i < xp_value {
            scatter(world, x, y, 20.0, PickupType::XpSmall, XP_SMALL_VALUE);
            i += 1.0;
        }
    }

    if world.rng.rand() < COIN_DROP_CHANCE * luck {
        scatter(world, x, y, 15.0, PickupType::Coin, 1.0);
    }

    if world.rng.rand() < FOOD_DROP_CHANCE * luck {
        scatter(world, x, y, 15.0, PickupType::Food, 0.0);
    }

    // Death Knights always drop food.
    if enemy.def_id.0 == "death_knight" {
        spawn_pickup(world, x, y + 15.0, PickupType::Food, 0.0);
    }

    for (chance, kind) in [
        (MAGNET_DROP_CHANCE, PickupType::Magnet),
        (VACUUM_DROP_CHANCE, PickupType::Vacuum),
        (ROSARY_DROP_CHANCE, PickupType::Rosary),
        (CHEST_DROP_CHANCE, PickupType::Chest),
        (CLOCK_DROP_CHANCE, PickupType::Clock),
        (SHIELD_ORB_DROP_CHANCE, PickupType::ShieldOrb),
        (BOMB_DROP_CHANCE, PickupType::Bomb),
    ] {
        if world.rng.rand() < chance * luck {
            spawn_pickup(world, x, y, kind, 0.0);
        }
    }
}

/// A destroyed prop: 1-2 XP gems and a 15% coin chance.
pub fn spawn_prop_drops(world: &mut GameWorld, x: f64, y: f64) {
    let gem_count = 1 + u32::from(world.rng.rand() < 0.5);
    for _ in 0..gem_count {
        scatter(world, x, y, 16.0, PickupType::XpSmall, XP_SMALL_VALUE);
    }
    if world.rng.rand() < 0.15 {
        scatter(world, x, y, 10.0, PickupType::Coin, 1.0);
    }
}

pub fn spawn_boss_drops(world: &mut GameWorld, x: f64, y: f64, coin_min: f64, coin_max: f64) {
    let coin_count = coin_min + (world.rng.rand() * (coin_max - coin_min + 1.0)).floor();
    let mut i = 0.0;
    while i < coin_count {
        let angle = (i / coin_count) * PI * 2.0;
        let dist = 30.0 + world.rng.rand() * 40.0;
        spawn_pickup(world, x + dcos(angle) * dist, y + dsin(angle) * dist, PickupType::Coin, 1.0);
        i += 1.0;
    }

    spawn_pickup(world, x, y, PickupType::Chest, 0.0);
    spawn_pickup(world, x, y + 20.0, PickupType::XpLarge, XP_LARGE_VALUE);
}

pub fn spawn_pickup(world: &mut GameWorld, x: f64, y: f64, kind: PickupType, value: f64) {
    let radius = match kind {
        PickupType::XpSmall => 4.0,
        PickupType::XpMedium => 6.0,
        PickupType::XpLarge => 8.0,
        PickupType::Coin => 5.0,
        _ => 7.0,
    };
    let id = world.create_id();
    world.pickups.push(PickupEntity { id, x, y, radius, kind, value, magnetized: false });
}

fn is_xp_orb(p: &PickupEntity) -> bool {
    matches!(p.kind, PickupType::XpSmall | PickupType::XpMedium | PickupType::XpLarge)
}

fn xp_type(value: f64) -> PickupType {
    if value >= 25.0 {
        PickupType::XpLarge
    } else if value >= 5.0 {
        PickupType::XpMedium
    } else {
        PickupType::XpSmall
    }
}

fn xp_radius(value: f64) -> f64 {
    if value >= 25.0 {
        8.0
    } else if value >= 5.0 {
        6.0
    } else {
        4.0
    }
}

/// Merges nearby non-magnetized XP orbs into one of higher value.
fn merge_nearby_xp_orbs(world: &mut GameWorld) {
    let pickups = &mut world.pickups;
    let mut removed = vec![false; pickups.len()];
    let mut any = false;

    for i in 0..pickups.len() {
        if removed[i] || !is_xp_orb(&pickups[i]) || pickups[i].magnetized {
            continue;
        }
        for j in i + 1..pickups.len() {
            if removed[j] || !is_xp_orb(&pickups[j]) || pickups[j].magnetized {
                continue;
            }
            let dx = pickups[i].x - pickups[j].x;
            let dy = pickups[i].y - pickups[j].y;
            if dx * dx + dy * dy <= XP_MERGE_RADIUS * XP_MERGE_RADIUS {
                let value = pickups[i].value + pickups[j].value;
                let a = &mut pickups[i];
                a.value = value;
                a.kind = xp_type(value);
                a.radius = xp_radius(value);
                removed[j] = true;
                any = true;
            }
        }
    }

    if any {
        let mut gone = removed.iter();
        pickups.retain(|_| !gone.next().is_some_and(|&g| g));
    }
}

/// Magnetization and collection.
pub fn update_pickups(world: &mut GameWorld, merge_timer: &mut f64, stats: PlayerStats, delta: f64) -> PickupEvents {
    let mut events = PickupEvents::default();

    *merge_timer -= delta;
    if *merge_timer <= 0.0 {
        *merge_timer = XP_MERGE_INTERVAL;
        merge_nearby_xp_orbs(world);
    }

    let pickup_range = stats.pickup_range;
    let collect_radius = world.player.radius + 10.0;

    for i in (0..world.pickups.len()).rev() {
        let (player_x, player_y) = (world.player.x, world.player.y);
        let pk = &mut world.pickups[i];

        let dx = player_x - pk.x;
        let dy = player_y - pk.y;
        let dist_sq = dx * dx + dy * dy;

        if !pk.magnetized && dist_sq <= pickup_range * pickup_range {
            pk.magnetized = true;
        }

        if pk.magnetized {
            let dist = dist_sq.sqrt();
            if dist > 1.0 {
                pk.x += (dx / dist) * MAGNET_SPEED * delta;
                pk.y += (dy / dist) * MAGNET_SPEED * delta;
            }
        }

        if dist_sq <= collect_radius * collect_radius {
            let (kind, value) = (pk.kind, pk.value);
            match kind {
                PickupType::XpSmall | PickupType::XpMedium | PickupType::XpLarge => events.xp_gained += value,
                PickupType::Coin => events.coins_gained += value,
                PickupType::Food => {
                    let pl = &mut world.player;
                    let heal = (pl.max_hp * FOOD_HEAL_PERCENT).floor();
                    pl.hp = f64::min(pl.max_hp, pl.hp + heal);
                    events.healed += heal;
                }
                PickupType::Magnet | PickupType::Vacuum => {
                    for other in &mut world.pickups {
                        other.magnetized = true;
                    }
                    if kind == PickupType::Magnet {
                        events.magnet_activated = true;
                    } else {
                        events.vacuum_activated = true;
                    }
                }
                PickupType::Rosary => {
                    for e in &mut world.enemies {
                        if !e.is_boss {
                            e.hp = 0.0;
                        }
                    }
                    events.rosary_activated = true;
                }
                PickupType::Chest => {
                    events.coins_gained += 10.0 + (world.time / 60.0).floor() * 2.0;
                    events.xp_gained += 25.0;
                    events.chest_opened = true;
                }
                PickupType::Clock => {
                    for e in &mut world.enemies {
                        // Pushed, not merged, as in the TypeScript.
                        e.status_effects.push(StatusEffect {
                            kind: StatusType::Slow,
                            duration: CLOCK_SLOW_DURATION,
                            magnitude: 0.5,
                            source_id: None,
                        });
                    }
                    events.clock_activated = true;
                }
                PickupType::ShieldOrb => {
                    world.player.shield_hp = f64::max(world.player.shield_hp, SHIELD_ORB_AMOUNT);
                    events.shield_orb_collected = true;
                }
                PickupType::Bomb => {
                    let (bx, by) = (world.player.x, world.player.y);
                    for e in &mut world.enemies {
                        let edx = e.x - bx;
                        let edy = e.y - by;
                        if edx * edx + edy * edy <= BOMB_RADIUS * BOMB_RADIUS {
                            e.hp -= BOMB_DAMAGE;
                        }
                    }
                    events.bomb_activated = true;
                }
            }

            world.pickups.remove(i);
        }
    }

    events
}

//! `engine/multiplayer/player-helpers.ts`. Players are lent as `world.players`, so an enemy of the same world may be
//! changed beside them.

use crate::engine::dmath::{dcos, dsin};
use crate::engine::rng::Rng;
use crate::engine::types::{EnemyEntity, MultiplayerPlayerEntity};

fn alive(p: &MultiplayerPlayerEntity) -> bool {
    !p.is_downed && !p.is_dead && !p.is_spectating
}

pub fn get_alive_players(players: &[MultiplayerPlayerEntity]) -> Vec<&MultiplayerPlayerEntity> {
    players.iter().filter(|p| alive(p)).collect()
}

/// The first alive player with the least `score` below infinity.
fn least(
    players: &[MultiplayerPlayerEntity],
    score: impl Fn(&MultiplayerPlayerEntity) -> f64,
) -> Option<&MultiplayerPlayerEntity> {
    let mut best = None;
    let mut low = f64::INFINITY;
    for p in players.iter().filter(|p| alive(p)) {
        let s = score(p);
        if s < low {
            low = s;
            best = Some(p);
        }
    }
    best
}

pub fn get_nearest_player(players: &[MultiplayerPlayerEntity], x: f64, y: f64) -> Option<&MultiplayerPlayerEntity> {
    least(players, |p| {
        let (dx, dy) = (p.base.x - x, p.base.y - y);
        dx * dx + dy * dy
    })
}

pub fn get_highest_threat_player(players: &[MultiplayerPlayerEntity]) -> Option<&MultiplayerPlayerEntity> {
    let mut best = None;
    let mut high = -1.0;
    for p in players.iter().filter(|p| alive(p)) {
        if p.threat_score > high {
            high = p.threat_score;
            best = Some(p);
        }
    }
    best
}

pub fn get_lowest_dps_player(players: &[MultiplayerPlayerEntity]) -> Option<&MultiplayerPlayerEntity> {
    least(players, |p| p.threat_score)
}

pub fn get_most_stationary_player(players: &[MultiplayerPlayerEntity]) -> Option<&MultiplayerPlayerEntity> {
    least(players, |p| p.last_input_time)
}

/// (dx, dy, dist) from the enemy to a point.
fn toward(enemy: &EnemyEntity, x: f64, y: f64) -> (f64, f64, f64) {
    let dx = x - enemy.x;
    let dy = y - enemy.y;
    let dist = (dx * dx + dy * dy).sqrt();
    (dx, dy, if dist == 0.0 || dist.is_nan() { 1.0 } else { dist })
}

/// (dx, dy, dist). `fallback` is `world.player`, for when no one is alive.
pub fn dist_to_nearest_player(
    enemy: &EnemyEntity,
    players: &[MultiplayerPlayerEntity],
    fallback: (f64, f64),
) -> (f64, f64, f64) {
    let (x, y) = get_nearest_player(players, enemy.x, enemy.y).map_or(fallback, |p| (p.base.x, p.base.y));
    toward(enemy, x, y)
}

pub fn move_toward_nearest_player(
    enemy: &mut EnemyEntity,
    players: &[MultiplayerPlayerEntity],
    fallback: (f64, f64),
    delta: f64,
    speed: f64,
) {
    let (dx, dy, dist) = dist_to_nearest_player(enemy, players, fallback);
    let vx = (dx / dist) * speed;
    let vy = (dy / dist) * speed;
    enemy.x += vx * delta;
    enemy.y += vy * delta;
    enemy.last_move_vx = vx;
    enemy.last_move_vy = vy;
}

pub fn maintain_range_from_nearest_player(
    enemy: &mut EnemyEntity,
    players: &[MultiplayerPlayerEntity],
    fallback: (f64, f64),
    delta: f64,
    preferred_range: f64,
    speed: f64,
) {
    let (dx, dy, dist) = dist_to_nearest_player(enemy, players, fallback);
    let margin = 20.0;
    let mut vx = 0.0;
    let mut vy = 0.0;
    if dist < preferred_range - margin {
        vx = -(dx / dist) * speed;
        vy = -(dy / dist) * speed;
    } else if dist > preferred_range + margin {
        vx = (dx / dist) * speed;
        vy = (dy / dist) * speed;
    }
    enemy.x += vx * delta;
    enemy.y += vy * delta;
    if vx != 0.0 || vy != 0.0 {
        enemy.last_move_vx = vx;
        enemy.last_move_vy = vy;
    }
}

/// A point 600 to 900 from (x, y).
fn off_screen(rng: &mut Rng, x: f64, y: f64) -> (f64, f64) {
    let angle = rng.rand() * std::f64::consts::PI * 2.0;
    let dist = 600.0 + rng.rand() * 300.0;
    (x + dcos(angle) * dist, y + dsin(angle) * dist)
}

pub fn get_spawn_position_around_player(rng: &mut Rng, player: &MultiplayerPlayerEntity) -> (f64, f64) {
    off_screen(rng, player.base.x, player.base.y)
}

/// `fallback` is `world.player`.
pub fn get_equidistant_position(
    rng: &mut Rng,
    players: &[MultiplayerPlayerEntity],
    fallback: (f64, f64),
) -> (f64, f64) {
    let alive = get_alive_players(players);
    if alive.is_empty() {
        return fallback;
    }
    let (mut cx, mut cy) = (0.0, 0.0);
    for p in &alive {
        cx += p.base.x;
        cy += p.base.y;
    }
    cx /= alive.len() as f64;
    cy /= alive.len() as f64;
    off_screen(rng, cx, cy)
}

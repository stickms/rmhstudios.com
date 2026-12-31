//! `multiplayer/snapshot.ts`.

use kit::data::Text;

use super::types::{
    ENEMY_FLAG_BOSS, ENEMY_FLAG_DEAD, ENEMY_STRIDE, GameStateSnapshot, PICKUP_STRIDE, POS_Q, PROJECTILE_STRIDE,
    PlayerStateSnapshot, SnapshotBossWarning,
};
use crate::engine::data::{BOSSES, ENEMIES};
use crate::engine::dmath::jround;
use crate::engine::types::{BossWarning, EnemyEntity, PickupEntity, PickupType, ProjectileEntity};

pub const INTEREST_RADIUS: f64 = 1100.0;
pub const MAX_SNAPSHOT_ENEMIES: usize = 300;
pub const MAX_SNAPSHOT_PROJECTILES: usize = 400;
pub const MAX_SNAPSHOT_PICKUPS: usize = 300;

/// The wire's pickup index.
pub const PICKUP_TYPES: [PickupType; 12] = [
    PickupType::XpSmall,
    PickupType::XpMedium,
    PickupType::XpLarge,
    PickupType::Coin,
    PickupType::Food,
    PickupType::Magnet,
    PickupType::Vacuum,
    PickupType::Rosary,
    PickupType::Chest,
    PickupType::Clock,
    PickupType::ShieldOrb,
    PickupType::Bomb,
];

/// `DEF_IDS`: the enemies, then the bosses.
pub fn def_ids() -> Vec<Text> {
    ENEMIES.0.iter().map(|e| e.id).chain(BOSSES.0.iter().map(|b| b.id)).collect()
}

pub struct SnapshotSource<'a> {
    pub tick: f64,
    pub time: f64,
    pub shared_kills: f64,
    pub boss_active: bool,
    pub boss_warning: Option<&'a BossWarning>,
    pub players: Vec<PlayerStateSnapshot>,
    pub enemies: &'a [EnemyEntity],
    pub projectiles: &'a [ProjectileEntity],
    pub pickups: &'a [PickupEntity],
}

#[derive(Clone, Debug)]
pub struct DecodedPlayer {
    pub player_id: String,
    pub x: f64,
    pub y: f64,
    pub hp: f64,
    pub max_hp: f64,
    pub facing_x: f64,
    pub facing_y: f64,
    pub state: u8,
    pub down_timer: f64,
    pub revive: f64,
    pub invuln: bool,
    pub class_id: String,
    pub slot: f64,
    pub level: f64,
    pub kills: f64,
    pub coins: f64,
    pub level_up_pending: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct DecodedEnemy {
    pub id: u32,
    pub def_id: Text,
    pub x: f64,
    pub y: f64,
    pub hp_frac: f64,
    pub is_boss: bool,
    pub is_dead: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct DecodedProjectile {
    pub id: u32,
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub radius: f64,
    pub is_enemy: bool,
    pub color: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct DecodedPickup {
    pub id: u32,
    pub kind: PickupType,
    pub x: f64,
    pub y: f64,
    pub value: f64,
}

#[derive(Clone, Debug)]
pub struct DecodedSnapshot {
    pub tick: f64,
    pub time: f64,
    pub shared_kills: f64,
    pub boss_active: bool,
    pub boss_warning: Option<SnapshotBossWarning>,
    pub players: Vec<DecodedPlayer>,
    pub enemies: Vec<DecodedEnemy>,
    pub projectiles: Vec<DecodedProjectile>,
    pub pickups: Vec<DecodedPickup>,
}

pub fn quantise(v: f64) -> f64 {
    jround(v * POS_Q)
}

/// `#rrggbb`; anything else is white. As `parseInt`, the digits are read as far as they go.
fn parse_rgb(color: &str) -> u32 {
    match color.strip_prefix('#') {
        Some(hex) if color.len() == 7 => {
            let end = hex.find(|c: char| !c.is_ascii_hexdigit()).unwrap_or(hex.len());
            u32::from_str_radix(&hex[..end], 16).unwrap_or(0xff_ffff)
        }
        _ => 0xff_ffff,
    }
}

/// Keeps what is within `INTEREST_RADIUS` of a point of `near` (the living players; bosses always).
pub fn encode_snapshot(src: &SnapshotSource<'_>, near: &[(f64, f64)]) -> GameStateSnapshot {
    let r2 = INTEREST_RADIUS * INTEREST_RADIUS;
    let in_range = |x: f64, y: f64| {
        near.iter().any(|&(nx, ny)| {
            let (dx, dy) = (x - nx, y - ny);
            dx * dx + dy * dy <= r2
        })
    };
    let ids = def_ids();

    let mut enemies = Vec::new();
    for e in src.enemies {
        if enemies.len() >= MAX_SNAPSHOT_ENEMIES * ENEMY_STRIDE {
            break;
        }
        if !e.is_boss && !in_range(e.x, e.y) {
            continue;
        }
        let Some(def) = ids.iter().position(|id| *id == e.def_id) else { continue };
        let frac = if e.max_hp > 0.0 { (e.hp / e.max_hp).clamp(0.0, 1.0) } else { 0.0 };
        let flags = (if e.is_boss { ENEMY_FLAG_BOSS } else { 0 }) | (if e.is_dead { ENEMY_FLAG_DEAD } else { 0 });
        enemies.extend([
            f64::from(e.id),
            def as f64,
            quantise(e.x),
            quantise(e.y),
            jround(frac * 1000.0),
            f64::from(flags),
        ]);
    }

    let mut projectiles = Vec::new();
    for p in src.projectiles {
        if projectiles.len() >= MAX_SNAPSHOT_PROJECTILES * PROJECTILE_STRIDE {
            break;
        }
        if !in_range(p.x, p.y) {
            continue;
        }
        let radius = jround(if p.is_pool { p.pool_radius.unwrap_or(p.radius) } else { p.radius }).min(255.0);
        projectiles.extend([
            f64::from(p.id),
            quantise(p.x),
            quantise(p.y),
            jround(p.vx),
            jround(p.vy),
            (if p.is_enemy { 1.0 } else { 0.0 }) + 2.0 * radius + 512.0 * f64::from(parse_rgb(&p.color)),
        ]);
    }

    let mut pickups = Vec::new();
    for p in src.pickups {
        if pickups.len() >= MAX_SNAPSHOT_PICKUPS * PICKUP_STRIDE {
            break;
        }
        if !in_range(p.x, p.y) {
            continue;
        }
        let Some(kind) = PICKUP_TYPES.iter().position(|t| *t == p.kind) else { continue };
        pickups.extend([f64::from(p.id), kind as f64, quantise(p.x), quantise(p.y), jround(p.value)]);
    }

    GameStateSnapshot {
        tick: src.tick,
        time: jround(src.time * 100.0) / 100.0,
        shared_kills: src.shared_kills,
        boss_active: src.boss_active,
        boss_warning: src.boss_warning.map(|w| SnapshotBossWarning { boss_id: w.boss_id.to_string(), timer: w.timer }),
        players: src.players.clone(),
        enemies,
        projectiles,
        pickups,
    }
}

/// An element of a table by the wire's number, None for one it has not.
fn at<T: Copy>(table: &[T], index: f64) -> Option<T> {
    (index >= 0.0 && index.fract() == 0.0).then(|| table.get(index as usize).copied()).flatten()
}

/// Takes what `kit::json::read` made of the hub's message; None where the TypeScript refuses it. Where the TypeScript
/// tests the shape (`unknown`), that reading has done part of it.
pub fn decode_snapshot(s: &GameStateSnapshot) -> Option<DecodedSnapshot> {
    if !s.enemies.len().is_multiple_of(ENEMY_STRIDE)
        || !s.projectiles.len().is_multiple_of(PROJECTILE_STRIDE)
        || !s.pickups.len().is_multiple_of(PICKUP_STRIDE)
    {
        return None;
    }

    let players = s
        .players
        .iter()
        .map(|p| DecodedPlayer {
            player_id: p.player_id.clone(),
            x: p.x / POS_Q,
            y: p.y / POS_Q,
            hp: p.hp,
            max_hp: p.max_hp,
            facing_x: p.fx / 100.0,
            facing_y: p.fy / 100.0,
            state: p.state,
            down_timer: p.down_timer,
            revive: p.revive / 100.0,
            invuln: p.invuln,
            class_id: p.class_id.clone(),
            slot: p.slot,
            level: p.level,
            kills: p.kills,
            coins: p.coins,
            level_up_pending: p.level_up_pending,
        })
        .collect();

    let ids = def_ids();
    let enemies = s
        .enemies
        .as_chunks::<ENEMY_STRIDE>()
        .0
        .iter()
        .filter_map(|e| {
            let flags = e[5] as i64 as u32;
            Some(DecodedEnemy {
                id: e[0] as u32,
                def_id: at(&ids, e[1])?,
                x: e[2] / POS_Q,
                y: e[3] / POS_Q,
                hp_frac: e[4] / 1000.0,
                is_boss: flags & ENEMY_FLAG_BOSS != 0,
                is_dead: flags & ENEMY_FLAG_DEAD != 0,
            })
        })
        .collect();

    let projectiles = s
        .projectiles
        .as_chunks::<PROJECTILE_STRIDE>()
        .0
        .iter()
        .map(|p| {
            let rgb = (p[5] / 512.0).floor();
            let low = p[5] - rgb * 512.0;
            DecodedProjectile {
                id: p[0] as u32,
                x: p[1] / POS_Q,
                y: p[2] / POS_Q,
                vx: p[3],
                vy: p[4],
                radius: (low / 2.0).floor(),
                is_enemy: (low as i64) & 1 == 1,
                color: rgb as u32,
            }
        })
        .collect();

    let pickups = s
        .pickups
        .as_chunks::<PICKUP_STRIDE>()
        .0
        .iter()
        .filter_map(|p| {
            Some(DecodedPickup {
                id: p[0] as u32,
                kind: at(&PICKUP_TYPES, p[1])?,
                x: p[2] / POS_Q,
                y: p[3] / POS_Q,
                value: p[4],
            })
        })
        .collect();

    Some(DecodedSnapshot {
        tick: s.tick,
        time: s.time,
        shared_kills: s.shared_kills,
        boss_active: s.boss_active,
        boss_warning: s.boss_warning.clone(),
        players,
        enemies,
        projectiles,
        pickups,
    })
}

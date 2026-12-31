//! `engine/constants.ts`.

pub const CANVAS_WIDTH: f64 = 1280.0;
pub const CANVAS_HEIGHT: f64 = 720.0;
pub const MAX_WAVE: i32 = 40;
pub const ARENA_W: f64 = 1600.0;
pub const ARENA_H: f64 = 1000.0;
pub const ARENA_HW: f64 = ARENA_W / 2.0;
pub const ARENA_HH: f64 = ARENA_H / 2.0;

pub const PLAYER_RADIUS: f64 = 12.0;
pub const PLAYER_SPEED: f64 = 220.0;
pub const PLAYER_HP: f64 = 3.0;
pub const INVINCIBILITY_MS: f64 = 1500.0;

pub const DASH_SPEED: f64 = 650.0;
pub const DASH_DURATION: f64 = 0.2;
pub const DASH_COOLDOWN: f64 = 2.0;

pub const FOCUS_DURATION: f64 = 2.5;
pub const FOCUS_COOLDOWN: f64 = 12.0;
pub const FOCUS_WORLD_SLOW: f64 = 0.3;
pub const FOCUS_PLAYER_SLOW: f64 = 0.6;
pub const FOCUS_COMBO_REDUCE: f64 = 0.5;

pub const SHARD_MAGNET_RANGE: f64 = 90.0;
pub const SHARD_PULL_SPEED: f64 = 320.0;
pub const SHARD_ORBIT_BASE: f64 = 25.0;
pub const SHARD_ORBIT_PER: f64 = 0.8;
pub const MAX_SHARDS: i32 = 40;
pub const SHARD_MULT_PER: f64 = 0.1;
pub const SHARD_POINTS: f64 = 5.0;

pub const DET_MIN_SHARDS: i32 = 5;
pub const DET_BASE_RADIUS: f64 = 120.0;
pub const DET_RADIUS_PER_SHARD: f64 = 6.0;
pub const DET_COOLDOWN: f64 = 0.5;
pub const DET_DAMAGE: f64 = 3.0;
pub const DET_DMG_PER_SHARD: f64 = 0.2;
pub const SURGE_DURATION: f64 = 6.0;

pub const COMBO_WINDOW: f64 = 2.0;
pub const COMBO_MULT_PER: f64 = 0.15;
pub const COMBO_MAX_MULT: f64 = 3.0;

pub const WAVE_BONUS_PER: f64 = 100.0;
pub const WAVE_BREAK_S: f64 = 2.0;
pub const COUNTDOWN_S: f64 = 3.0;

pub const MAX_ENEMIES: usize = 80;
pub const MAX_PROJECTILES: usize = 200;
pub const MAX_SHARDS_POOL: usize = 80;
pub const MAX_PARTICLES: usize = 300;

pub const BOSS_WAVE_INTERVAL: i32 = 5;
pub const BOSS_BASE_HP: f64 = 25.0;
pub const BOSS_HP_PER_TIER: f64 = 15.0;
pub const BOSS_RADIUS: f64 = 30.0;
pub const BOSS_SPEED: f64 = 50.0;
pub const BOSS_VALUE: f64 = 500.0;
pub const BOSS_SHARD_DROP: u32 = 10;
pub const BOSS_ATTACK_INTERVAL: f64 = 2.0;
pub const BOSS_SUMMON_INTERVAL: f64 = 5.0;
pub const BOSS_PROJ_SPEED: f64 = 180.0;

pub const WING_LEVELS: [i32; 5] = [0, 8, 18, 30, 40];

pub const VOID_PULSE_RADIUS: f64 = 180.0;
pub const VOID_PULSE_DAMAGE: f64 = 2.0;
pub const ALLY_PROJ_SPEED: f64 = 420.0;
pub const ALLY_PROJ_DAMAGE: f64 = 1.0;

pub const SPAWN_ANIM_TIME: f64 = 0.35;
pub const DEATH_ANIM_TIME: f64 = 0.3;

pub const DROP_HEART_CHANCE: f64 = 0.08;
pub const HEART_PICKUP_LIFETIME: f64 = 12.0;
pub const HEART_HEAL_AMOUNT: f64 = 1.0;
pub const MAX_HEART_PICKUPS: usize = 10;
pub const HEART_MAGNET_RANGE: f64 = 60.0;
pub const HEART_PULL_SPEED: f64 = 200.0;

pub const SHIELD_HALF_ARC: f64 = 1.25;
pub const SHIELD_TURN_RATE: f64 = 2.2;

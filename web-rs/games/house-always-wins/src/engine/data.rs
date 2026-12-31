//! The rooms and the words, compiled in, and the numbers of `constants.ts`.

use kit::data::{List, Map, Text};

use super::tables::{Answer, Art, Door, Ending, Entity, Npc, Objective, Room, Said, Talk, Words};

pub static ROOMS: List<Room> = kit::table!("rooms");
pub static WORDS: Words = kit::table!("words");
pub static DIALOGUES: Map<Talk> = kit::table!("dialogues");

pub static ART: Art = kit::table!("art");

pub fn room(id: &str) -> Option<&'static Room> {
    ROOMS.0.iter().find(|room| &*room.id == id)
}

pub const TILE: f64 = 16.0;
pub const CANVAS_W: f64 = 400.0;
pub const CANVAS_H: f64 = 256.0;

pub const GRAVITY: f64 = 980.0;
pub const RUN_SPEED: f64 = 128.0;
pub const ACCEL: f64 = 1400.0;
pub const AIR_ACCEL: f64 = 900.0;
pub const FRICTION: f64 = 1500.0;
pub const JUMP_VELOCITY: f64 = -298.0;
pub const JUMP_HOLD_GRAVITY_MULT: f64 = 0.46;
pub const MAX_FALL_SPEED: f64 = 420.0;
pub const COYOTE_TIME: f64 = 0.1;
pub const JUMP_BUFFER_TIME: f64 = 0.12;
pub const PLAYER_W: f64 = 10.0;
pub const PLAYER_H: f64 = 14.0;
pub const DOUBLE_JUMP_VELOCITY: f64 = -268.0;
pub const DASH_SPEED: f64 = 300.0;
pub const DASH_TIME: f64 = 0.16;
pub const DASH_COOLDOWN: f64 = 0.3;
pub const WALL_SLIDE_SPEED: f64 = 56.0;
pub const WALL_JUMP_VX: f64 = 176.0;
pub const WALL_JUMP_VY: f64 = -288.0;
pub const WALL_STICK_TIME: f64 = 0.18;
pub const MAX_DT: f64 = 0.04;
pub const KILL_PLANE_OFFSET: f64 = 96.0;

/// `COLORS` of `constants.ts`, those that are used.
pub mod color {
    pub const BG: &str = "#070608";
    pub const SOLID: &str = "#262030";
    pub const SOLID_TOP: &str = "#3d3149";
    pub const SOLID_EDGE: &str = "#181221";
    pub const FELT: &str = "#16402e";
    pub const FELT_DARK: &str = "#0e2a1f";
    pub const GOLD: &str = "#d4a054";
    pub const GOLD_DIM: &str = "#8b6914";
    pub const GOLD_BRIGHT: &str = "#f3cd7a";
    pub const SKIN: &str = "#caa886";
    pub const SKIN_DARK: &str = "#9c7d5f";
    pub const SUIT: &str = "#2b2638";
    pub const SUIT_DARK: &str = "#1c1926";
    pub const TIE: &str = "#9c2b2b";
    pub const NEON_RED: &str = "#c0392b";
    pub const NEON_GREEN: &str = "#3fae6b";
    pub const NEON_CYAN: &str = "#39b0c0";
    pub const NEON_PURPLE: &str = "#9b6cf0";
    pub const NEON_GOLD: &str = "#f0c674";
    pub const HAZARD: &str = "#7e1f1f";
    pub const HAZARD_GLOW: &str = "#e0503b";
    pub const CHIP: &str = "#e7c95a";
    pub const CHIP_RIM: &str = "#b8902f";
    pub const TEXT: &str = "#cabba0";
    pub const TEXT_DIM: &str = "#6b6155";
    pub const LASER: &str = "#ff3b5c";
    pub const DOOR: &str = "#4a3a52";
    pub const DOOR_LOCKED: &str = "#7e1f1f";
    pub const SAVE: &str = "#5fd2a0";
}

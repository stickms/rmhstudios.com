//! The game itself (lib/tf2-game/sim, data): movement, classes, weapons, projectiles, conditions, objectives, round
//! rules and the game world. It traces through [`crate::collision::MapWorld`] and reports in [`crate::events`].
//! Module names follow the TypeScript file names, and each is held to it by recorded traces (`tests/`).
//!
//! Written so far: movement and classes, conditions, the damage record and knockback, the round rules. Weapons,
//! projectiles, buildings, items, map entities, game modes and the world that holds them are not.

pub mod conditions;
pub mod damage_info;
pub mod damage_push;
pub mod data;
pub mod entities;
pub mod entity;
pub mod hitboxes;
pub mod io;
pub mod lagcomp;
pub mod movement;
pub mod physics;
pub mod rules;
pub mod testworld;
pub mod text;
pub mod v;
pub mod world;

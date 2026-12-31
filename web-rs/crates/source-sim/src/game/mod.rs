//! The game itself (lib/tf2-game/sim, data): movement, classes, weapons, projectiles, conditions, objectives, round
//! rules and the game world. It traces through [`crate::collision::MapWorld`] and reports in [`crate::events`].
//! Module names follow the TypeScript file names, and each is held to it by recorded traces (`tests/`).
//!
//! What is and is not written is listed in docs/rust-source.md.

pub mod buildings;
pub mod checkpoint;
pub mod conditions;
pub mod damage;
pub mod damage_info;
pub mod damage_push;
pub mod data;
pub mod entities;
pub mod entity;
pub mod flags;
pub mod hitboxes;
pub mod hitscan;
pub mod io;
pub mod items;
pub mod lagcomp;
pub mod modes;
pub mod movement;
pub mod objectives;
pub mod physics;
pub mod pickups;
pub mod player;
pub mod projectiles;
pub mod projectiles_arrow;
pub mod projectiles_energy;
pub mod projectiles_fireball;
pub mod projectiles_orb;
pub mod projectiles_unlock;
pub mod rules;
pub mod spawn;
pub mod testworld;
pub mod text;
pub mod touch;
pub mod train;
pub mod triggers;
pub mod v;
pub mod weapon;
pub mod weapons;
pub mod world;

//! The single-player engine of Half-Life 2 and Portal (`lib/sp-game`), equal to the TypeScript's.
//!
//! It has a world of its own ([`world::SpWorld`]): the shared `source_sim` world is Team Fortress 2's, whose
//! player and rules are in its fields and in every method an entity has, and the TypeScript's subclass puts
//! another player, rigid bodies and portals in their place. What is shared is what lies under that world: maps
//! and their collision, the player's movement, the record every entity has, outputs and the event queue, damage
//! records and the random stream, all from `source_sim`.
//!
//! Rigid bodies are Rapier's, the same release as the npm package the TypeScript uses ([`physics`]).
//!
//! `traces/` records the TypeScript and `tests/` holds this crate to it.

pub mod ai;
pub mod assets;
pub mod console;
pub mod constants;
pub mod entities;
pub mod formats;
pub mod level;
pub mod math;
pub mod physics;
pub mod player;
pub mod portal;
pub mod save;
pub mod world;

//! The single-player engine of Half-Life 2 and Portal (`lib/sp-game`), equal to the TypeScript's.
//!
//! ```no_run
//! # use {source_sp::{assets::FsAssets, constants::SpGame, player::SpUserCmd, world::*}, std::{rc::Rc, sync::Arc}};
//! # fn play(bsp: Arc<source_formats::bsp::BspFile>, files: Arc<dyn source_formats::fs::AssetSource>, eye: source_formats::Vec3, sun: source_formats::Vec3) {
//! let assets = Rc::new(FsAssets::new(SpGame::Portal, files, Some(&bsp)));
//! // A new game; `transition: Some(…)` arrives from another map, `SpWorldInit::from_save` goes on from a save.
//! let mut world = SpWorld::new(SpWorldInit::new(SpGame::Portal, "testchmb_a_00", bsp, assets));
//! loop {
//!     world.step(Some(SpUserCmd::default())); // one tick of 0.015 s; `None` repeats the last command
//!     for event in world.drain_events() { /* sounds, captions, fades, ChangeLevel, … */ }
//!     let frame = world.snapshot(); // the player, the camera, every entity to draw, the portals
//!     let lit = world.trace_map(eye, sun, 0x1).fraction == 1.0;
//! }
//! # }
//! ```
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

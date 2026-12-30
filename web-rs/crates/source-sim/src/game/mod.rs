//! The game itself (lib/tf2-game/sim, data): movement, classes, weapons, projectiles, conditions, objectives, round
//! rules and the game world. It traces through [`crate::collision::MapWorld`] and reports in [`crate::events`].
//! Module names follow the TypeScript file names, and each is held to it by recorded traces (`tests/`).

pub mod movement;
pub mod testworld;
pub mod v;

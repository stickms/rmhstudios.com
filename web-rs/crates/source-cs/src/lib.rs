//! Counter-Strike: Global Offensive's rules on the shared Source engine (lib/csgo-game): bomb defusal and deathmatch,
//! the weapons, the bomb, money and buying. See docs/rust-source.md.
//!
//! The world is the shared one (`source_sim::game::world::World`), with its movement, collision, entities, I/O, lag
//! compensation, random stream and round machine. Counter-Strike adds to it, through the places the engine leaves for
//! another game: its players are a `Class` of their own ([`player::CsPlayer`]), which the world runs, hurts and spawns
//! through a `PlayerGame`; the match's state ([`world::CsState`]) lies on the world, where rules, weapons and entities
//! all reach it; the two modes are `GameMode`s; its events cross the wire as they are. [`world::CsWorld`] puts it
//! together.
//!
//! The numbers are generated from the TypeScript (`traces/gen-data.ts`), and what is done with them is held to it by
//! recordings (`tests/`, made by `traces/`). [`host::CsMatchHost`] runs a match for players over a network, on the
//! shared host. Not here: the bots, which stand on the navigation mesh; the host's bots stand still.

mod checkpoint;
pub mod combat;
pub mod console;
pub mod constants;
pub mod data;
pub mod economy;
pub mod entities;
pub mod events;
pub mod host;
pub mod math;
pub mod movement;
pub mod net_schema;
mod net_tables;
pub mod player;
pub mod props;
pub mod rules;
pub mod server_console;
pub mod tables;
pub mod weapons;
pub mod world;

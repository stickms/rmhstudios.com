//! `lib/tf2-game/console`: the developer console of the Source games. [`core`] is the engine (registry, buffer,
//! aliases, cfgs, completion), [`game`] puts the games' commands on it and reaches the running game through
//! [`host::ConsoleHost`], and [`server`] is the table of what the server runs, which both ends check by.

pub mod binds;
pub mod core;
pub mod cvar;
pub mod entity_complete;
pub mod files;
pub mod game;
pub mod host;
pub mod net_graph;
pub mod server;
pub mod settings_cvars;
pub mod tokenize;

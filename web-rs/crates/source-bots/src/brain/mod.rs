//! TFBot: what it sees, whom it fights, where it goes and which keys it presses. [`TfBotBrain::think`] gives one
//! [`UserCmd`](source_sim::types::UserCmd) a tick, as a player's client would, so that bots move and shoot by the
//! same rules as people.
//!
//! What all bots of a world share is in one [`BotManager`]: the mesh, the pathfinder, what each class is wanted for.
//! The game is seen through [`BotWorld`], and what a bot does beside its keys (another class, a disguise, a building to
//! place, a word to say) goes through it too.

mod bot;
mod difficulty;
mod fight;
mod jobs;
mod manager;
pub mod objective;
mod view;

pub use bot::{BotStats, TfBotBrain};
pub use difficulty::{BotDifficulty, BotSkill};
pub use manager::{BotManager, NAV_GEN_TRACES_PER_TICK, PATH_SEARCHES_PER_TICK};
pub use view::*;

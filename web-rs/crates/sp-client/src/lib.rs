//! Half-Life 2 and Portal in a page (`lib/sp-game/client`): one [`source_sp::world::SpWorld`], stepped at the engine's
//! tick inside the page's one frame, drawn, heard, and told to the HUD. It is a [`source_play::Client`]:
//!
//! ```ignore
//! use sp_client::{Options, SpClient};
//! use source_play::{Client, HudCommand, Phase};
//!
//! let mut options = Options::new(SpGame::Hl2, "d1_trainstation_01", settings);
//! if let Some(save) = sp_client::saved(SpGame::Hl2) { options = options.from_save(&save) } // "Continue"
//! let mut client = SpClient::new(options);
//! client.start();
//! // `Game::frame`: client.frame(cx.now); `Game::draw`: client.draw(on); `Game::moving`: true
//! // `Game::view`: client.phase(), client.progress(), client.hud().hl2 or .portal, .captions, .fade
//! // `Game::update`: client.command(HudCommand::Pause(true)), and after: for event in client.events() { … }
//! ```
//!
//! `Phase::Ended` is the end of what is published: the last level, or the credits. The map is saved by itself when it
//! begins and at each checkpoint; a death goes back to the checkpoint inside the world.

mod client;
pub mod files;
pub mod portal_view;

pub use client::{Options, SpClient, game_of, saved};
pub use source_sp::constants::SpGame;
pub use source_sp::save::{SaveStorage, SpSave};

//! What runs the Source-engine games in a page (`lib/tf2-game/client/{game-client,loop,view}.ts` and
//! `lib/tf2-game/assets`): TF2, Half-Life 2, Portal and CS:GO alike. A game's page holds one [`Client`] and calls it
//! from the kit's `Game`:
//!
//! ```ignore
//! use source_play::{Client, ClientEvent, HudCommand, Phase};
//! use sp_client::{Options, SpClient};
//!
//! // `new`: `Options` has the settings, the map and, for "Continue", the save.
//! let mut client = SpClient::new(Options::new(SpGame::Portal, "testchmb_a_00", settings));
//! client.start();
//! // `frame` (with `moving` true) and `draw`. The view has `canvas data-canvas`; the client listens on it by itself.
//! client.frame(cx.now);
//! for event in client.events() { /* the menu key, the pointer lock, "leave" */ }
//! client.draw(on);
//! // `view` reads `client.phase()`, `client.progress()`, `client.error()` and `client.hud()`.
//! // `update`: what the HUD's buttons and menus ask for.
//! client.command(HudCommand::Pause(true));
//! client.stop(); // leaving; dropping it does the same
//! ```
//!
//! The rest is what a client is made of, and natively testable but for `browser`:
//!
//! - [`files`]: the addresses of a game's published files, its maps, and who fetches ([`files::Fetch`]);
//! - [`package`]: a map's package, from the index to its collision;
//! - [`stage`]: what draws a level and what plays its sound, as the client sees them;
//! - [`clock`]: a frame's time and the ticks in it; [`view`]: the camera; [`runtime`]: input and the picture's quality.

pub mod client;
pub mod clock;
pub mod files;
pub mod online;
pub mod package;
pub mod rtc;
pub mod runtime;
pub mod stage;
pub mod view;

#[cfg(target_arch = "wasm32")]
pub mod browser;

pub use client::{Client, ClientEvent, Connection, HudCommand, PrintLevel, Stats};
pub use source_formats::math::Vec3;
pub use tf2_client::Game;
pub use tf2_client::hud::State as HudState;
pub use tf2_client::input::{Action, Input};
pub use tf2_client::settings::Settings;
pub use tf2_net::load::{ClientError, Phase, Progress, Stage as LoadStage, StageState, Trouble};
